//! Light that stays where it belongs.
//!
//! A lamp that hangs on a wall does not move, so what it lights can be worked out once: a
//! grid of small boxes over the part of the floor around the eye, each knowing how much
//! light of which colour comes at it from the six sides. Rays are drawn from every box to
//! every lamp near it, and rock and shut doors stop them; what arrives is handed on a
//! little further round corners. The renderer reads the grid for everything it draws, at
//! the price of three looks into a texture, however many lamps there are. It is worked out
//! on another thread, and when a door opens the light comes through it over a moment.

use super::{Play, eye::Eye, options::{Options, Set}, scene::{Lamp, Stage, across, fails, high, v3}, };
use crate::sim::map::{CELL, Floor, Placed, Prop, Tile};
use bevy::{
    light::{IrradianceVolume, LightProbe},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use oz_core::noise::value3;
use oz_engine::volume::{self, SIDES, Six};

/// Boxes to a cell, cells to the grid's side, boxes on each side, and layers from the ground up.
const FINE: i32 = 4;
const SPAN: i32 = 36;
const WIDE: usize = (SPAN * FINE) as usize;
const TALL: usize = 5;
const STEP: f32 = CELL / FINE as f32;
const LOW: f32 = -0.6;
/// How far the eye may go from the middle before the grid comes after it, in cells.
const LEASH: i32 = 5;
/// How many pictures a change is spread over, and how long each stays.
const PARTS: usize = 5;
const PART: f32 = 0.05;
/// A lamp of power 1, as the renderer counts light.
const LAMP: f32 = 520_000.0 / (4.0 * std::f32::consts::PI * std::f32::consts::PI);
/// What a lamp that is nearly done gives without fail. The rest is a light of its own.
const SURE: f32 = 0.45;

/// What stands in the way, box by box.
struct Block {
    from: Vec2,
    top: f32,
    solid: Vec<bool>,
    /// A shut door between this box and the next along x, and along z.
    cut_x: Vec<bool>,
    cut_z: Vec<bool>,
    round: Vec<(Vec2, f32)>,
    lamps: Vec<Lamp>,
}

impl Block {
    fn new(floor: &Floor, corner: IVec2, lamps: Vec<Lamp>) -> Self {
        let many = WIDE * WIDE;
        let from = corner.as_vec2() * CELL;
        let mut b = Self { from, top: high(floor) + 0.3, solid: vec![false; many], cut_x: vec![false; many], cut_z: vec![false; many], round: Vec::new(), lamps };
        for i in 0..SPAN * SPAN {
            let own = IVec2::new(i % SPAN, i / SPAN);
            let c = corner + own;
            let tile = floor.tile(c);
            let rock = matches!(tile, Tile::Rock | Tile::Hidden | Tile::House);
            let shut = matches!(tile, Tile::Door | Tile::Locked).then(|| across(floor, c) != 0.0);
            if let Some(r) = tile.round() {
                b.round.push((Floor::middle(c), r * 0.62));
            }
            for j in 0..FINE * FINE {
                let k = IVec2::new(j % FINE, j / FINE);
                let at = ((own.y * FINE + k.y) * WIDE as i32 + own.x * FINE + k.x) as usize;
                b.solid[at] = rock;
                b.cut_x[at] = shut == Some(true) && k.x == FINE / 2 - 1;
                b.cut_z[at] = shut == Some(false) && k.y == FINE / 2 - 1;
            }
        }
        b
    }

    fn middle(&self, x: usize, y: usize) -> Vec2 {
        self.from + (Vec2::new(x as f32, y as f32) + 0.5) * STEP
    }

    /// How much of a lamp can be seen from here: 0 or 1 for a ray, and a few make an edge soft.
    fn sees(&self, at: Vec2, lamp: Vec2, round: &[(Vec2, f32)]) -> bool {
        let way = lamp - at;
        let far = way.length();
        if far < 0.01 {
            return true;
        }
        for (c, r) in round {
            // The nearest the ray comes to the middle of what is round.
            let t = ((*c - at).dot(way) / (far * far)).clamp(0.0, 1.0);
            if (at + way * t).distance_squared(*c) < r * r && at.distance_squared(*c) > r * r && lamp.distance_squared(*c) > r * r {
                return false;
            }
        }
        // From box to box along the ray.
        let p = (at - self.from) / STEP;
        let d = way / STEP;
        let mut c = p.floor().as_ivec2();
        let end = ((lamp - self.from) / STEP).floor().as_ivec2();
        let go = IVec2::new(if d.x > 0.0 { 1 } else { -1 }, if d.y > 0.0 { 1 } else { -1 });
        let next = |p: f32, c: i32, d: f32| if d.abs() < 1e-6 { f32::MAX } else { ((if d > 0.0 { c as f32 + 1.0 } else { c as f32 }) - p) / d };
        let mut t = Vec2::new(next(p.x, c.x, d.x), next(p.y, c.y, d.y));
        let dt = Vec2::new(if d.x.abs() < 1e-6 { f32::MAX } else { 1.0 / d.x.abs() }, if d.y.abs() < 1e-6 { f32::MAX } else { 1.0 / d.y.abs() });
        for _ in 0..200 {
            if c == end || t.min_element() > 1.0 {
                return true;
            }
            let along_x = t.x < t.y;
            let was = c;
            if along_x {
                c.x += go.x;
                t.x += dt.x;
            } else {
                c.y += go.y;
                t.y += dt.y;
            }
            let Some(i) = index(c) else { return false };
            let low = index(if along_x { IVec2::new(was.x.min(c.x), c.y) } else { IVec2::new(c.x, was.y.min(c.y)) });
            let Some(low) = low else { return false };
            if if along_x { self.cut_x[low] } else { self.cut_z[low] } {
                return false;
            }
            // A lamp may hang inside the wall that holds it.
            if self.solid[i] && (c - end).abs().max_element() > 1 {
                return false;
            }
        }
        false
    }

    /// All the light there is.
    fn bake(&self) -> Vec<Six> {
        let mut out = vec![[Vec3::ZERO; 6]; WIDE * WIDE * TALL];
        let tall = (self.top - LOW) / TALL as f32;
        for l in &self.lamps {
            let flat = l.at.xz();
            let low = ((flat - l.reach - self.from) / STEP).floor().as_ivec2().max(IVec2::ZERO);
            let hi = ((flat + l.reach - self.from) / STEP).ceil().as_ivec2().min(IVec2::splat(WIDE as i32));
            let round: Vec<_> = self.round.iter().filter(|(c, _)| c.distance(flat) < l.reach + 1.0).copied().collect();
            let color = Color::srgb(l.color[0], l.color[1], l.color[2]).to_linear().to_vec3() * l.power * LAMP;
            for y in low.y..hi.y {
                for x in low.x..hi.x {
                    let (x, y) = (x as usize, y as usize);
                    let i = y * WIDE + x;
                    let at = self.middle(x, y);
                    let way = flat - at;
                    if self.solid[i] || way.length() > l.reach {
                        continue;
                    }
                    let side = way.perp().normalize_or_zero() * 0.28;
                    let seen = [Vec2::ZERO, side, -side].iter().filter(|s| self.sees(at, flat + **s, &round)).count() as f32 / 3.0;
                    if seen == 0.0 {
                        continue;
                    }
                    for h in 0..TALL {
                        let to = l.at - v3(at, LOW + (h as f32 + 0.5) * tall);
                        let d2 = to.length_squared();
                        let edge = (1.0 - (d2 / (l.reach * l.reach)).powi(2)).max(0.0);
                        let e = color * (seen * edge * edge / d2.max(0.30));
                        let to = to.normalize_or(Vec3::Y);
                        let cell = &mut out[h * WIDE * WIDE + i];
                        for (s, way) in cell.iter_mut().zip(SIDES) {
                            // Light has a little width: what is edge on to it is not black.
                            *s += e * ((to.dot(way) + 0.12) / 1.12).max(0.0);
                        }
                    }
                }
            }
        }
        self.pass_on(&mut out);
        self.behind(&mut out);
        out
    }

    /// What a wall is lit by, it gives some of to the rest: so light goes round a corner.
    fn pass_on(&self, out: &mut [Six]) {
        let many = WIDE * WIDE;
        let own: Vec<Vec3> = (0..many).map(|i| (0..TALL).map(|h| out[h * many + i].iter().sum::<Vec3>()).sum::<Vec3>() / (6 * TALL) as f32).collect();
        let mut now = own.clone();
        for _ in 0..90 {
            let was = now.clone();
            for y in 1..WIDE - 1 {
                for x in 1..WIDE - 1 {
                    let i = y * WIDE + x;
                    if self.solid[i] {
                        continue;
                    }
                    let near = [(i - 1, self.cut_x[i - 1]), (i + 1, self.cut_x[i]), (i - WIDE, self.cut_z[i - WIDE]), (i + WIDE, self.cut_z[i])];
                    let (mut sum, mut n) = (Vec3::ZERO, 0.0);
                    for (j, cut) in near {
                        // Rock keeps some of what falls on it, and gives none.
                        n += 1.0;
                        if !cut && !self.solid[j] {
                            sum += was[j];
                        } else {
                            sum += was[i] * 0.9;
                        }
                    }
                    now[i] = own[i] * 0.025 + sum / n * 0.975;
                }
            }
        }
        for h in 0..TALL {
            for i in 0..many {
                for s in &mut out[h * many + i] {
                    *s += now[i] * 0.80;
                }
            }
        }
    }

    /// The renderer looks between boxes, and beside a wall half of what it finds is inside
    /// the wall. So rock knows what falls on its faces, and so does the back of a door.
    fn behind(&self, out: &mut [Six]) {
        let many = WIDE * WIDE;
        let inside = |x: i32, y: i32| index(IVec2::new(x, y));
        let within = |i: usize| self.solid[i] || self.round.iter().any(|(c, r)| self.middle(i % WIDE, i / WIDE).distance_squared(*c) < (r + 0.08).powi(2));
        let full: Vec<bool> = (0..many).map(within).collect();
        let was = out.to_vec();
        for y in 0..WIDE as i32 {
            for x in 0..WIDE as i32 {
                let i = (y * WIDE as i32 + x) as usize;
                if full[i] {
                    // Whoever is nearest, for what looks up, down, or along the wall.
                    let near = (1..=2i32).find_map(|r| {
                        let all: Vec<usize> = (-r..=r).flat_map(|b| (-r..=r).map(move |a| (a, b))).filter(|(a, b)| a.abs().max(b.abs()) == r).filter_map(|(a, b)| inside(x + a, y + b)).filter(|j| !full[*j]).collect();
                        (!all.is_empty()).then_some(all)
                    });
                    for (s, way) in SIDES.iter().enumerate() {
                        let front = (way.y == 0.0).then(|| (1..=3).find_map(|k| inside(x + way.x as i32 * k, y + way.z as i32 * k).filter(|j| !full[*j]))).flatten();
                        for h in 0..TALL {
                            out[h * many + i][s] = match (front, &near) {
                                (Some(j), _) => was[h * many + j][s],
                                (None, Some(all)) => all.iter().map(|j| was[h * many + j][s]).sum::<Vec3>() / all.len() as f32,
                                _ => Vec3::ZERO,
                            };
                        }
                    }
                    continue;
                }
                for (cut, j, plus, minus) in [(self.cut_x[i], i + 1, 0, 1), (self.cut_z[i], i + WIDE, 4, 5)] {
                    if cut && j < many {
                        for h in 0..TALL {
                            let (a, b) = (h * many + i, h * many + j);
                            out[a][plus] = was[b][plus];
                            out[b][minus] = was[a][minus];
                        }
                    }
                }
            }
        }
    }
}

fn index(c: IVec2) -> Option<usize> {
    (c.x >= 0 && c.y >= 0 && c.x < WIDE as i32 && c.y < WIDE as i32).then(|| (c.y * WIDE as i32 + c.x) as usize)
}

/// The grid as the renderer keeps it, on its way from what was there before.
fn picture(grid: &[Six], was: Option<&[Six]>, k: f32) -> Vec<u8> {
    // (Kept here floor by floor.)
    let own = |i: usize| (i / WIDE % TALL * WIDE + i / (WIDE * TALL)) * WIDE + i % WIDE;
    volume::picture([WIDE, TALL, WIDE], |i, s| was.map_or(grid[own(i)][s], |w| w[own(i)][s].lerp(grid[own(i)][s], k)))
}

struct Done {
    corner: IVec2,
    top: f32,
    grid: Vec<Six>,
    pictures: Vec<Vec<u8>>,
}

#[derive(Resource, Default)]
pub struct Rays {
    at: Option<Entity>,
    image: Handle<Image>,
    corner: IVec2,
    was: Vec<Tile>,
    tapers: usize,
    grid: Vec<Six>,
    making: Option<Task<Done>>,
    /// Something changed while the last was being made.
    again: bool,
    show: Vec<Vec<u8>>,
    wait: f32,
}

/// The light of what somebody has set fire to: a candle, or a bowl in a guardian's hall.
fn kindled(p: &Placed) -> Option<Lamp> {
    let (high, color, power, reach) = match p.prop {
        Prop::Taper => (1.15, [1.0, 0.66, 0.30], 0.75, 8.0),
        Prop::Brazier => (2.0, [1.0, 0.56, 0.22], 1.5, 13.0),
        _ => return None,
    };
    p.used.then(|| Lamp { at: v3(p.at, high), color, power, reach })
}

/// Works the light out again whenever a door, a lamp or the eye has moved far enough.
#[allow(clippy::too_many_arguments)]
pub fn fall(
    mut commands: Commands, play: Res<Play>, stage: Res<Stage>, eye: Res<Eye>, o: Res<Options>, time: Res<Time>, mut rays: ResMut<Rays>, mut images: ResMut<Assets<Image>>, mut volumes: Query<(&mut IrradianceVolume, &mut Transform)>,
) {
    let Some(floor) = play.floor() else { return };
    let r = &mut *rays;
    let here = Floor::cell(eye.at.xz());
    let whole = play.fx.contains(&crate::sim::Fx::Enter) || r.at.is_none();
    let tapers = floor.props.iter().filter_map(kindled).count();
    let moved = (here - (r.corner + SPAN / 2)).abs().max_element() > LEASH;
    let changed = r.was != floor.tiles || r.tapers != tapers;
    if whole || moved || changed || r.again {
        if whole {
            r.making = None;
        }
        r.again = r.making.is_some();
        if !r.again {
            let corner = if whole || moved { here - SPAN / 2 } else { r.corner };
            r.was.clone_from(&floor.tiles);
            r.tapers = tapers;
            let from = corner.as_vec2() * CELL;
            let lit = floor.props.iter().filter_map(kindled);
            let lamps = stage.lamps.iter().copied().chain(lit).filter(|l| l.at.xz().cmpge(from - l.reach).all() && l.at.xz().cmple(from + SPAN as f32 * CELL + l.reach).all());
            let lamps = lamps.map(|mut l| {
                if fails(&l) {
                    l.power *= SURE;
                }
                l
            }).collect();
            let block = Block::new(floor, corner, lamps);
            let was = (!whole && corner == r.corner && !r.grid.is_empty()).then(|| r.grid.clone());
            let work = move || {
                let grid = block.bake();
                let pictures = match &was {
                    Some(was) => (1..=PARTS).map(|i| picture(&grid, Some(was), i as f32 / PARTS as f32)).collect(),
                    None => vec![picture(&grid, None, 1.0)],
                };
                Done { corner, top: block.top, grid, pictures }
            };
            // Nobody sees the first one being made: it is black until they are in.
            r.making = Some(if whole { let done = work(); AsyncComputeTaskPool::get().spawn(async move { done }) } else { AsyncComputeTaskPool::get().spawn(async move { work() }) });
        }
    }
    if let Some(task) = &mut r.making
        && let Some(done) = if whole { Some(block_on(task)) } else { block_on(poll_once(task)) }
    {
        r.making = None;
        r.corner = done.corner;
        r.grid = done.grid;
        r.show = done.pictures;
        r.show.reverse();
        r.wait = 0.0;
        let size = Vec3::new(SPAN as f32 * CELL, done.top - LOW, SPAN as f32 * CELL);
        let place = Transform::from_translation(v3(done.corner.as_vec2() * CELL, LOW) + size / 2.0).with_scale(size);
        if let Some((_, mut t)) = r.at.and_then(|e| volumes.get_mut(e).ok()) {
            *t = place;
        } else {
            r.image = images.add(volume::image([WIDE, TALL, WIDE], r.show.pop().unwrap_or_default()));
            r.at = Some(commands.spawn((LightProbe::default(), IrradianceVolume { voxels: r.image.clone(), intensity: 1.0, ..default() }, place)).id());
        }
    }
    r.wait -= time.delta_secs();
    if r.wait <= 0.0 && let Some(next) = r.show.pop() {
        r.wait = PART;
        let _ = images.insert(&r.image, volume::image([WIDE, TALL, WIDE], next));
    }
    // Every flame in the place breathes a little, together.
    if let Some((mut v, _)) = r.at.and_then(|e| volumes.get_mut(e).ok()) {
        let now = time.elapsed_secs();
        v.intensity = if o.on(Set::Flash) { 1.0 + 0.10 * value3(Vec3::new(now * 2.6, 0.0, 3.0)) + 0.05 * value3(Vec3::new(now * 9.0, 7.0, 0.0)) } else { 1.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rooms, a wall between them, and a door in it.
    fn rooms(door: Tile) -> Floor {
        let mut f = Floor { number: 1, region: 0, w: SPAN, h: SPAN, tiles: vec![Tile::Rock; (SPAN * SPAN) as usize], props: Vec::new(), foes: Vec::new(), start: Vec2::ZERO, start_yaw: 0.0, hall: None, left: Vec::new() };
        for y in 10..16 {
            for x in 10..21 {
                if x != 15 {
                    f.set(IVec2::new(x, y), Tile::Floor);
                }
            }
        }
        f.set(IVec2::new(15, 12), door);
        f
    }

    fn light(door: Tile) -> impl Fn(f32, f32, usize) -> f32 {
        let lamp = Lamp { at: v3(Floor::middle(IVec2::new(13, 12)), 1.7), color: [1.0; 3], power: 1.0, reach: 16.0 };
        let grid = Block::new(&rooms(door), IVec2::ZERO, vec![lamp]).bake();
        move |x, y, s| {
            let c = (Vec2::new(x, y) * FINE as f32).floor().as_ivec2();
            grid[WIDE * WIDE + index(c).unwrap()][s].x
        }
    }

    #[test]
    fn a_shut_door_keeps_the_light_in() {
        let (shut, open) = (light(Tile::Door), light(Tile::Open));
        assert!(open(16.5, 12.5, 1) > 50.0, "{}", open(16.5, 12.5, 1));
        for (x, y) in [(15.8, 12.5), (16.5, 12.5), (17.5, 14.5), (16.1, 10.2)] {
            for s in 0..6 {
                assert!(shut(x, y, s) < 0.01, "{} at {x} {y} {s}", shut(x, y, s));
            }
        }
        // The door itself is lit in front, right up to the middle of its cell.
        assert!(shut(15.6, 12.5, 1) > 100.0);
        assert!(shut(15.4, 12.5, 0) < 0.01);
        // Round the corner it is dim, and not black.
        let corner = open(16.2, 15.8, 1);
        assert!(corner > 0.15 && corner < open(16.5, 12.5, 1) * 0.3, "{corner}");
    }

    #[test]
    fn a_wall_knows_what_falls_on_it() {
        let l = light(Tile::Rock);
        assert!((l(15.1, 12.5, 1) - l(14.9, 12.5, 1)).abs() < 1e-3);
        assert!(l(15.9, 12.5, 0) < 0.01, "the far side is dark");
    }
}
