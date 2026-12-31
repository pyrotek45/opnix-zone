//! The light of the room, worked out once: a grid of small boxes that know what falls on them from
//! the ceiling, the strip, every lamp and every window, past the furniture, and what the walls give
//! back of it. Drawing then asks the grid three times for a spot instead of asking thirty lamps, and
//! needs no shadow pictures. It is worked out again, on other threads, when something is put
//! elsewhere or a lamp goes on.
//!
//! With EVERYTHING the lamps shine by themselves, with sharp shadows, and only what comes back from
//! the walls is taken from here.

use crate::{
    build, outside, reach,
    ink::hex,
    room::{THICK, hole, meet, wall},
    session::Session,
    stage::{self, Quality},
    studio::{Id, Room, Studio},
    things::{COLORS, GLOWS, find},
    tumble::{self, Solid},
};
use bevy::{
    asset::RenderAssetUsages,
    light::{IrradianceVolume, LightProbe},
    prelude::*,
    render::mesh::{Indices, PrimitiveTopology},
    tasks::{AsyncComputeTaskPool, ComputeTaskPool, ParallelSlice, Task, block_on, poll_once},
};
use oz_engine::{lean, lod::AsItIs, volume::{self, SIDES, Six}};
use std::f32::consts::PI;

/// How wide a box is about, in metres, and how many there are at most each way.
const BOX: f32 = 0.27;
const MOST: [usize; 3] = [64, 20, 64];
/// Rays from every box for what the walls give back.
const RAYS: usize = 26;
/// Nothing nearer to a lamp than this gets any brighter.
const NEAR: f32 = 0.2;
/// What the eye makes of a candela to the square metre (Bevy's own, at its usual setting).
const EXPOSURE: f32 = 1.0 / 998.0;

/// Something that shines and does not move.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub at: Vec3,
    /// Candela, for each colour.
    pub power: Vec3,
    pub range: f32,
    /// Where a spot looks, and the cosines at which it is whole and at which there is nothing left.
    pub spot: Option<(Vec3, f32, f32)>,
    /// It is not a point: from the middle to its ends, two ways.
    pub wide: [Vec3; 2],
    /// What it is a part of, and so not in its own way.
    pub id: Id,
}

impl Source {
    /// A light as the engine counts it, in lumens, of this colour.
    pub fn new(at: Vec3, color: Vec3, lumens: f32, range: f32) -> Self {
        Self { at, power: color * lumens / (4.0 * PI), range, spot: None, wide: [Vec3::ZERO; 2], id: 0 }
    }
    pub fn color(&self) -> (Color, f32) {
        let most = self.power.max_element().max(1e-6);
        let c = self.power / most;
        (LinearRgba::rgb(c.x, c.y, c.z).into(), most * 4.0 * PI)
    }
}

/// All the light that belongs to the room itself.
pub fn sources(room: &Room) -> Vec<Source> {
    let [w, h, d] = room.size;
    let mut out = Vec::new();
    if room.light > 0.01 {
        let (nx, nz) = (((w / 7.0).round() as i32).clamp(1, 2), ((d / 7.0).round() as i32).clamp(1, 2));
        for x in 0..nx {
            for z in 0..nz {
                let p = Vec3::new(((x as f32 + 0.5) / nx as f32 - 0.5) * w, h - 0.06, ((z as f32 + 0.5) / nz as f32 - 0.5) * d);
                out.push(Source { spot: Some((Vec3::NEG_Y, 0.7f32.cos(), 1.45f32.cos())), wide: [Vec3::X * 0.5, Vec3::Z * 0.5], ..Source::new(p, Color::srgb(1.0, 0.83, 0.64).to_linear().to_vec3(), room.light * room.light * 60_000.0 * w * d / (nx * nz) as f32, 26.0) });
            }
        }
    }
    let glow = hex(GLOWS[room.strip as usize % GLOWS.len()].1);
    if room.strip_light > 0.02 {
        for n in 0..4 {
            let (place, long) = wall(n, room.size);
            let count = (long / 3.2).round().max(1.0) as i32;
            for k in 0..count {
                let p = place.transform_point(Vec3::new(((k as f32 + 0.5) / count as f32 - 0.5) * long, h - 0.12, 0.3));
                out.push(Source { wide: [place.rotation * Vec3::X * long / count as f32 * 0.12, Vec3::ZERO], ..Source::new(p, glow, room.strip_light * 24_000.0 / glow.element_sum().max(0.3), 6.5) });
            }
        }
    }
    // The sky comes in at every window as soft light of its own colour.
    let view = outside::look(room.outside);
    for n in 0..4 {
        let (place, long) = wall(n, room.size);
        let Some([a, b, lo, hi]) = hole(room.windows[n], long, h) else { continue };
        let m2 = (b - a) * (hi - lo);
        let count = ((b - a) / 3.0).ceil().max(1.0) as i32;
        for k in 0..count {
            let p = Vec3::new(a + (b - a) * (k as f32 + 0.5) / count as f32, (lo + hi) * 0.5, 0.15);
            out.push(Source {
                spot: Some((place.rotation * Vec3::new(0.0, -0.25, 1.0).normalize(), 0.4f32.cos(), 1.5f32.cos())),
                wide: [place.rotation * Vec3::X * (b - a) / count as f32 * 0.5, Vec3::Y * (hi - lo) * 0.5],
                ..Source::new(place.transform_point(p), view.sky, view.spill * m2 / count as f32 * 9000.0, 14.0)
            });
        }
    }
    out
}

/// Every lamp that is on.
fn lamps(studio: &Studio) -> Vec<Source> {
    studio.things.iter().filter(|(_, t)| t.on).filter_map(|(id, t)| {
        let item = find(&t.key).filter(|i| i.light > 0.0)?;
        let g = stage::tones(item, t.color).1;
        let at = reach::place(studio, *id)?.transform_point(build::lamp_at(item));
        Some(Source { id: *id, wide: [Vec3::X * 0.12, Vec3::Y * 0.12], ..Source::new(at, g, stage::lumens(item, g), 5.0 + item.light * 3.0) })
    }).collect()
}

/// All that decides how the light falls.
#[derive(Clone, PartialEq)]
struct Scene {
    size: [f32; 3],
    windows: [u8; 4],
    sources: Vec<Source>,
    solids: Vec<Solid>,
    /// The way to the sun and what it gives, if it shines in.
    sun: Option<(Vec3, Vec3)>,
    /// Walls, floor, ceiling.
    tones: [Vec3; 3],
    /// Only what comes back: the lamps are there themselves.
    second: bool,
}

struct Grid {
    size: [usize; 3],
    from: Vec3,
    step: Vec3,
}

impl Grid {
    fn new(room: [f32; 3]) -> Self {
        // (A little into the walls, for sills and frames.)
        let whole = Vec3::from(room) + Vec3::new(2.0, 0.6, 2.0) * (THICK + 0.06);
        let size: [usize; 3] = std::array::from_fn(|n| ((whole[n] / BOX).ceil() as usize).clamp(4, MOST[n]));
        let step = whole / Vec3::new(size[0] as f32, size[1] as f32, size[2] as f32);
        Self { size, from: Vec3::new(-whole.x * 0.5, -(THICK + 0.06) * 0.3, -whole.z * 0.5), step }
    }
    fn many(&self) -> usize {
        self.size.iter().product()
    }
    fn middle(&self, i: usize) -> Vec3 {
        let [w, h, _] = self.size;
        self.from + (Vec3::new((i % w) as f32, (i / w % h) as f32, (i / (w * h)) as f32) + 0.5) * self.step
    }
    fn at(&self, p: Vec3) -> usize {
        let q = ((p - self.from) / self.step).floor();
        let c: [usize; 3] = std::array::from_fn(|n| (q[n].max(0.0) as usize).min(self.size[n] - 1));
        (c[2] * self.size[1] + c[1]) * self.size[0] + c[0]
    }
}

/// A solid, ready to be asked many times whether a line meets it.
struct Block {
    mid: Vec3,
    half: Vec3,
    back: Mat3,
    round: f32,
    id: Id,
}

impl Block {
    fn new(s: &Solid) -> Self {
        Self { mid: s.mid, half: s.half, back: Mat3::from_quat(s.turn.inverse()), round: s.half.length(), id: s.id }
    }
    /// How far along `dir` it is met first; not from inside of it.
    fn meets(&self, from: Vec3, dir: Vec3, far: f32) -> Option<f32> {
        let to = self.mid - from;
        let along = to.dot(dir);
        if along < -self.round || along > far + self.round || to.length_squared() - along * along > self.round * self.round {
            return None;
        }
        let (o, d) = (self.back * -to, self.back * dir);
        let d = Vec3::select(d.abs().cmplt(Vec3::splat(1e-6)), Vec3::splat(1e-6), d);
        let (a, b) = ((-self.half - o) / d, (self.half - o) / d);
        let (near, end) = (a.min(b).max_element(), a.max(b).min_element());
        (near <= end && near > 0.0 && near < far).then_some(near)
    }
}

fn pull_in(room: [f32; 3], p: Vec3) -> Vec3 {
    p.clamp(Vec3::new(-room[0] * 0.5 + 0.03, 0.03, -room[2] * 0.5 + 0.03), Vec3::new(room[0] * 0.5 - 0.03, room[1] - 0.03, room[2] * 0.5 - 0.03))
}

impl Scene {
    fn new(studio: &Studio, quality: u8) -> Self {
        let room = &studio.room;
        let view = outside::look(room.outside);
        let mut sources = sources(room);
        sources.extend(lamps(studio));
        let paint = hex(COLORS[room.wall_color as usize % COLORS.len()].1);
        let sun = (view.sun_light > 0.0 && room.windows != [0; 4]).then(|| (outside::sun_way(room, view.high), view.sun * view.sun_light));
        Self { size: room.size, windows: room.windows, sources, solids: tumble::world(studio, &[]), sun, tones: [crate::room::painted(room, paint), crate::room::floor_tone(room), Vec3::splat(0.16).lerp(paint, 0.25)], second: quality > 1 }
    }

    fn shut(blocks: &[Block], from: Vec3, to: Vec3, but: Id) -> bool {
        let way = to - from;
        let far = way.length();
        let dir = way / far.max(1e-4);
        blocks.iter().any(|b| (b.id != but || but == 0) && b.meets(from, dir, far - 0.02).is_some())
    }

    /// Whether the sun reaches this spot: out through a window, and nothing before it.
    fn sunny(&self, blocks: &[Block], at: Vec3, way: Vec3) -> bool {
        let Some((far, out)) = meet(self.size, at, way) else { return false };
        let hit = at + way * far;
        let Some(n) = (0..4).find(|n| out.dot(wall(*n, self.size).0.rotation * Vec3::Z) > 0.9) else { return false };
        let (place, long) = wall(n, self.size);
        let q = place.rotation.inverse() * (hit - place.translation);
        hole(self.windows[n], long, self.size[1]).is_some_and(|[a, b, lo, hi]| q.x > a && q.x < b && q.y > lo && q.y < hi) && !blocks.iter().any(|b| b.meets(at, way, far).is_some())
    }

    /// What comes straight from the lamps, on each side of the box round this spot.
    fn first(&self, blocks: &[Block], at: Vec3) -> Six {
        let mut out = [Vec3::ZERO; 6];
        let mut add = |to: Vec3, e: Vec3| {
            for (s, way) in out.iter_mut().zip(SIDES) {
                // Light has a little width: what is edge on to it is not black.
                *s += e * ((to.dot(way) + 0.10) / 1.10).max(0.0);
            }
        };
        for l in &self.sources {
            if at.distance_squared(l.at) > (l.range + l.wide[0].length()).powi(2) {
                continue;
            }
            // From a few spots of it, and the edges of shadows are soft.
            let parts: &[Vec2] = if l.wide[0].length_squared() < 0.03 { &[Vec2::new(-0.7, 0.5), Vec2::new(0.7, -0.5)] } else { &[Vec2::new(-0.75, -0.5), Vec2::new(-0.25, 0.5), Vec2::new(0.25, -0.5), Vec2::new(0.75, 0.5)] };
            for q in parts {
                let from = l.at + l.wide[0] * q.x + l.wide[1] * q.y;
                let to = from - at;
                let d2 = to.length_squared();
                let edge = (1.0 - (d2 / (l.range * l.range)).powi(2)).max(0.0);
                let dir = to / d2.sqrt().max(1e-4);
                let cone = l.spot.map_or(1.0, |(way, whole, none)| ((-dir.dot(way) - none) / (whole - none)).clamp(0.0, 1.0).powi(2));
                let k = edge * edge * cone / d2.max(NEAR * NEAR) / parts.len() as f32 / PI;
                if k * l.power.max_element() > 0.02 && !Self::shut(blocks, at, from, l.id) {
                    add(dir, l.power * k);
                }
            }
        }
        if let Some((way, power)) = self.sun {
            // (Its bright patch on the floor is drawn by itself; this is for whatever stands in it.)
            let some = [Vec3::ZERO, Vec3::new(0.09, 0.05, 0.0), Vec3::new(-0.09, -0.05, 0.04), Vec3::new(0.0, 0.07, -0.09)].iter().filter(|o| self.sunny(blocks, pull_in(self.size, at + **o), way)).count();
            if some > 0 {
                add(way, power * some as f32 / 4.0 / PI);
            }
        }
        out
    }

    /// The sun on the floor, with the shadows of what stands in its way: a fine net, brighter where
    /// more of it gets through.
    fn patch(&self) -> Option<Mesh> {
        const FINE: f32 = 0.05;
        let (way, power) = self.sun.filter(|_| !self.second)?;
        let blocks: Vec<Block> = self.solids.iter().map(Block::new).collect();
        let tone = self.tones[1] * power * way.y / PI * EXPOSURE * 0.6;
        let (mut at, mut color, mut index) = (Vec::new(), Vec::new(), Vec::new());
        for poly in patches(self.size, self.windows, way) {
            let (lo, hi) = poly.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
            let many = ((hi - lo) / FINE).ceil().max(Vec3::ONE);
            let (nx, nz) = (many.x as u32 + 1, many.z as u32 + 1);
            let start = at.len() as u32;
            for i in 0..nx * nz {
                let p = Vec3::new(lo.x + (i % nx) as f32 * FINE, 0.004, lo.z + (i / nx) as f32 * FINE).min(Vec3::new(hi.x, 1.0, hi.z));
                let some = [(0.0, 0.0), (0.02, 0.01), (-0.01, 0.02)].iter().filter(|(x, z)| self.sunny(&blocks, pull_in(self.size, p + Vec3::new(*x, 0.0, *z)), way)).count() as f32 / 3.0;
                let c = tone * some;
                at.push(p.to_array());
                color.push([c.x, c.y, c.z, 1.0]);
            }
            for i in 0..(nx - 1) * (nz - 1) {
                let a = start + i / (nx - 1) * nx + i % (nx - 1);
                if [a, a + 1, a + nx, a + nx + 1].iter().any(|k| color[*k as usize][0] > 0.0) {
                    index.extend([a, a + nx, a + 1, a + 1, a + nx, a + nx + 1]);
                }
            }
        }
        let up = vec![[0.0, 1.0, 0.0]; at.len()];
        (!index.is_empty()).then(|| Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color).with_inserted_indices(Indices::U32(index)))
    }

    fn bake(&self) -> (Grid, Vec<Six>) {
        let grid = Grid::new(self.size);
        let blocks: Vec<Block> = self.solids.iter().map(Block::new).collect();
        let all: Vec<usize> = (0..grid.many()).collect();
        let pool = ComputeTaskPool::get();
        let part = 256;
        let first: Vec<Six> = all.par_chunk_map(pool, part, |_, c| c.iter().map(|i| self.first(&blocks, pull_in(self.size, grid.middle(*i)))).collect::<Vec<_>>()).concat();
        // What every surface gives back: once from ray to ray, and what is left of it after that
        // from everywhere alike.
        let ways: Vec<Vec3> = (0..RAYS).map(|k| { let y = 1.0 - (k as f32 + 0.5) / RAYS as f32 * 2.0; let r = (1.0 - y * y).sqrt(); let a = k as f32 * 2.399_963; Vec3::new(a.cos() * r, y, a.sin() * r) }).collect();
        let second: Vec<Six> = all.par_chunk_map(pool, part, |_, c| {
            c.iter().map(|i| {
                let at = pull_in(self.size, grid.middle(*i));
                let mut got = [Vec3::ZERO; 6];
                for way in &ways {
                    let Some((far, mut out)) = meet(self.size, at, *way) else { continue };
                    let (mut far, mut tone) = (far, if out.y > 0.5 { self.tones[1] } else if out.y < -0.5 { self.tones[2] } else { self.tones[0] });
                    for b in &blocks {
                        if let Some(t) = b.meets(at, *way, far) {
                            (far, out, tone) = (t, -*way, Vec3::splat(0.2));
                        }
                    }
                    let there = &first[grid.at(at + *way * (far - 0.05).max(0.0))];
                    let n2 = out * out;
                    let e = there[usize::from(out.x < 0.0)] * n2.x + there[2 + usize::from(out.y < 0.0)] * n2.y + there[4 + usize::from(out.z < 0.0)] * n2.z;
                    let e = e * tone;
                    for (s, side) in got.iter_mut().zip(SIDES) {
                        *s += e * way.dot(side).max(0.0) * 4.0 / RAYS as f32;
                    }
                }
                got
            }).collect::<Vec<_>>()
        }).concat();
        let rest = second.iter().flatten().sum::<Vec3>() / (second.len() * 6).max(1) as f32 * 0.35;
        let done = first.iter().zip(&second).map(|(a, b)| std::array::from_fn(|s| if self.second { b[s] + rest } else { a[s] + b[s] + rest })).collect();
        (grid, done)
    }
}

struct Done {
    /// Where the sun lies on the floor.
    patch: Option<Mesh>,
    size: [usize; 3],
    place: Transform,
    data: Vec<u8>,
}

#[derive(Resource, Default)]
pub struct Rays {
    at: Option<Entity>,
    image: Handle<Image>,
    of: Option<Scene>,
    patch: Option<Entity>,
    seen: Option<(u32, u8)>,
    making: Option<Task<Done>>,
}

impl Rays {
    /// The light is still being worked out.
    pub fn busy(&self) -> bool {
        self.of.is_none() || self.making.is_some()
    }
}

fn work(scene: &Scene) -> Done {
    let (grid, light) = scene.bake();
    let whole = grid.step * Vec3::new(grid.size[0] as f32, grid.size[1] as f32, grid.size[2] as f32);
    Done { patch: scene.patch(), size: grid.size, place: Transform::from_translation(grid.from + whole * 0.5).with_scale(whole), data: volume::picture(grid.size, |i, s| light[i][s]) }
}

/// Works the light out again whenever something that matters is not as it was.
pub fn fall(mut commands: Commands, session: Res<Session>, quality: Res<Quality>, mut rays: ResMut<Rays>, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut places: Query<&mut Transform, With<IrradianceVolume>>) {
    let r = &mut *rays;
    let now = (session.version, quality.0 as u8);
    if r.making.is_none() && r.seen != Some(now) {
        let scene = Scene::new(&session.studio, quality.0 as u8);
        r.seen = Some(now);
        if r.of.as_ref().is_none_or(|o| *o != scene) {
            r.of = Some(scene.clone());
            r.making = Some(AsyncComputeTaskPool::get().spawn(async move { work(&scene) }));
        }
    }
    let Some(done) = r.making.as_mut().and_then(|t| block_on(poll_once(t))) else { return };
    r.making = None;
    if let Some(e) = r.patch.take() {
        commands.entity(e).despawn();
    }
    if let Some(mesh) = done.patch {
        let look = materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, fog_enabled: false, ..default() });
        r.patch = Some(commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(look), AsItIs)).id());
    }
    let image = volume::image(done.size, done.data);
    if let Some(mut at) = r.at.and_then(|e| places.get_mut(e).ok()) {
        *at = done.place;
        let _ = images.insert(&r.image, image);
    } else {
        r.image = images.add(image);
        r.at = Some(commands.spawn((LightProbe::default(), IrradianceVolume { voxels: r.image.clone(), intensity: 1.0, ..default() }, done.place)).id());
    }
}

/// Lamps are in the grid already: only what is shiny asks them as well, for their highlights.
pub fn hush(quality: Res<Quality>, mut lamps: Query<(Ref<stage::Lamp>, &mut PointLight, &mut Visibility)>) {
    for (lamp, mut light, mut v) in &mut lamps {
        if lamp.is_added() || quality.is_changed() {
            light.radius = if quality.0 == crate::save::Picture::Good && lamp.1 != Id::MAX { lean::GLEAM } else { 0.0 };
            v.set_if_neq(if quality.0 > crate::save::Picture::Light || lamp.1 == Id::MAX { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// How many screens and stage lights shine for real at once, the brightest ones here.
const LIVE: [usize; 3] = [1, 3, 12];

/// Light that moves or flickers.
#[derive(Component)]
pub struct Live;

/// Only the live lights that matter most from here are drawn.
#[allow(clippy::type_complexity)]
pub fn few(quality: Res<Quality>, eyes: Query<&GlobalTransform, With<crate::app::Eye>>, mut turn: Local<u32>, mut all: Query<(Entity, &GlobalTransform, Option<&PointLight>, Option<&SpotLight>, &mut Visibility), With<Live>>) {
    *turn += 1;
    if !turn.is_multiple_of(12) {
        return;
    }
    let eye = eyes.iter().next().map_or(Vec3::ZERO, |e| e.translation());
    let mut best: Vec<(f32, Entity)> = all.iter().map(|(e, at, p, s, _)| (p.map_or(0.0, |p| p.intensity) + s.map_or(0.0, |s| s.intensity * 0.2), at.translation(), e)).filter(|l| l.0 > 1.0).map(|(k, at, e)| (k / (2.0 + at.distance_squared(eye)), e)).collect();
    best.sort_by(|a, b| b.0.total_cmp(&a.0));
    best.truncate(LIVE[quality.0 as usize]);
    for (e, _, _, _, mut v) in &mut all {
        v.set_if_neq(if best.iter().any(|b| b.1 == e) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Where the sun lies on the floor: every pane of glass, thrown along its light, as far as the walls.
fn patches(size: [f32; 3], windows: [u8; 4], sun: Vec3) -> Vec<Vec<Vec3>> {
    let [w, h, d] = size;
    let mut out = Vec::new();
    for n in 0..4 {
        let (place, long) = wall(n, size);
        let Some([a, b, lo, hi]) = hole(windows[n], long, h) else { continue };
        if sun.dot(place.rotation * Vec3::NEG_Z) < 0.05 || sun.y < 0.05 {
            continue;
        }
        let panes = ((b - a) / 1.5).round().max(1.0);
        for k in 0..panes as i32 {
            let (x0, x1) = (a + (b - a) * k as f32 / panes + 0.03, a + (b - a) * (k + 1) as f32 / panes - 0.03);
            let mut poly: Vec<Vec3> = [(x0, lo + 0.03), (x1, lo + 0.03), (x1, hi - 0.03), (x0, hi - 0.03)].iter().map(|(x, y)| { let p = place.transform_point(Vec3::new(*x, *y, -THICK * 0.5)); p - sun * (p.y / sun.y) }).collect();
            // Cut off at the walls.
            for (axis, side, end) in [(0, 1.0, w * 0.5), (0, -1.0, w * 0.5), (2, 1.0, d * 0.5), (2, -1.0, d * 0.5)] {
                let far = |p: &Vec3| p[axis] * side - end;
                poly = (0..poly.len()).flat_map(|i| {
                    let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
                    let (a, b) = (far(&p), far(&q));
                    let mut some = Vec::new();
                    if a <= 0.0 { some.push(p) }
                    if (a > 0.0) != (b > 0.0) { some.push(p.lerp(q, a / (a - b))) }
                    some
                }).collect();
            }
            if poly.len() > 2 {
                out.push(poly);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starts;

    fn pool() {
        ComputeTaskPool::get_or_init(Default::default);
    }

    #[test]
    fn light_stays_where_it_belongs() {
        pool();
        let table = Solid { mid: Vec3::new(0.0, 1.0, 0.0), half: Vec3::new(1.0, 0.05, 1.0), turn: Quat::IDENTITY, id: 5 };
        let lamp = |id| Source { id, ..Source::new(Vec3::new(0.0, 2.6, 0.0), Vec3::new(1.0, 0.5, 0.25), 20_000.0, 12.0) };
        let scene = |solids: Vec<Solid>, id| Scene { size: [6.0, 3.0, 6.0], windows: [0; 4], sources: vec![lamp(id)], solids, sun: None, tones: [Vec3::splat(0.5); 3], second: false };
        let look = |s: &Scene, p: Vec3, side: usize| { let (g, l) = s.bake(); l[g.at(p)][side] };
        let under = Vec3::new(0.0, 0.3, 0.0);
        let (open, shut) = (look(&scene(vec![], 0), under, 2), look(&scene(vec![table], 0), under, 2));
        assert!(open.x > 20.0 && open.x < 1000.0, "{open}");
        assert!(shut.x < open.x * 0.3 && shut.x > 0.05, "under the table it is dim but not black: {shut}");
        assert!((open.y / open.x - 0.5).abs() < 0.01, "of its own colour");
        // Nothing is in the way of its own light.
        assert!(look(&scene(vec![table], 5), under, 2).x > open.x * 0.6);
        // What looks away from it only gets what comes back.
        assert!(look(&scene(vec![], 0), under, 3).x < open.x * 0.35);
        assert!(scene(vec![], 0).bake().1.iter().flatten().all(|c| c.is_finite() && c.min_element() >= 0.0));
    }

    #[test]
    fn the_sun_lies_on_the_floor_inside() {
        let mut room = Room { outside: 9, ..default() };
        room.windows = [2, 1, 3, 0];
        for high in [0.25, 0.7, 1.2] {
            let all = patches(room.size, room.windows, outside::sun_way(&room, high));
            assert!(!all.is_empty());
            for p in all.iter().flatten() {
                assert!(p.y.abs() < 1e-3 && p.x.abs() < room.size[0] * 0.5 + 1e-3 && p.z.abs() < room.size[2] * 0.5 + 1e-3, "{p}");
            }
        }
    }

    /// It has to be done before anybody wonders why the lamp they switched on does nothing.
    #[test]
    fn it_does_not_take_long() {
        pool();
        for (name, make) in starts::ALL.iter().map(|s| (s.0, s.1)) {
            let scene = Scene::new(&make(), 1);
            let from = std::time::Instant::now();
            let done = work(&scene);
            println!("{name}: {:?} boxes, {} lights, {} solids: {:?}", done.size, scene.sources.len(), scene.solids.len(), from.elapsed());
            assert!(from.elapsed().as_secs() < 20);
        }
    }
}
