//! The place a battle is fought in: ground and cliffs made from the map, what glows in the fault,
//! the air of each mood, and the dark over what nobody of ours sees.

use crate::{
    land::{Land, Lay, Mood, Prop, middle},
    world::World as Battle,
};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use oz_arcade::{
    easel::{Air, Surface, around},
    prelude::*,
    sparks::Spark,
};
use oz_core::noise::{fbm, value};
use std::{f32::consts::TAU, sync::Arc};

/// How far below the lowest walkable ground the fault's bottom is.
const DEEP: f32 = 3.4;
/// And how high what glows stands in it.
const GLOW_AT: f32 = -1.5;
/// Drawn finer than the rules see it, for softer edges.
const FINE: usize = 2;
/// Tiles of glowing plain around a map.
const BEYOND: f32 = 70.0;
/// Where flyers fly, above the ground below them.
pub const FLIGHT: f32 = 3.2;

struct Look {
    ground: [Vec3; 4],
    /// What grows or lies on it in patches.
    moss: Vec3,
    cliff: Vec3,
    glow: Vec3,
    crust: Vec3,
    lamp: Vec3,
    air: fn() -> Air,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn look(m: Mood) -> Look {
    match m {
        Mood::Dusk => Look { ground: [v(0.25, 0.22, 0.24), v(0.45, 0.32, 0.20), v(0.19, 0.17, 0.20), v(0.30, 0.29, 0.31)], moss: v(0.17, 0.21, 0.15), cliff: v(0.24, 0.16, 0.16), glow: v(1.0, 0.30, 0.06), crust: v(0.10, 0.02, 0.01), lamp: v(1.0, 0.65, 0.3), air: || Air { name: "faultline dusk".into(), sky: |d| sky(d, v(0.16, 0.10, 0.22), v(0.95, 0.42, 0.18), v(0.05, 0.025, 0.03)), sun_from: v(-0.55, 0.62, -0.42), sun: v(1.0, 0.72, 0.48), lux: 8600.0, fill: 2.6, fog: v(0.20, 0.10, 0.11), fog_far: 190.0, shadow_far: 95.0 } },
        Mood::Jungle => Look { ground: [v(0.13, 0.22, 0.15), v(0.18, 0.29, 0.15), v(0.16, 0.17, 0.13), v(0.22, 0.24, 0.24)], moss: v(0.10, 0.24, 0.25), cliff: v(0.13, 0.17, 0.16), glow: v(0.15, 0.95, 0.65), crust: v(0.0, 0.07, 0.06), lamp: v(0.4, 1.0, 0.75), air: || Air { name: "faultline jungle".into(), sky: |d| sky(d, v(0.03, 0.07, 0.15), v(0.12, 0.42, 0.42), v(0.01, 0.03, 0.03)), sun_from: v(0.45, 0.75, -0.35), sun: v(0.62, 0.82, 1.0), lux: 5600.0, fill: 2.8, fog: v(0.03, 0.12, 0.13), fog_far: 170.0, shadow_far: 95.0 } },
        Mood::Frost => Look { ground: [v(0.52, 0.58, 0.66), v(0.66, 0.71, 0.77), v(0.34, 0.40, 0.48), v(0.36, 0.39, 0.44)], moss: v(0.30, 0.40, 0.50), cliff: v(0.25, 0.31, 0.41), glow: v(0.12, 0.5, 1.0), crust: v(0.01, 0.04, 0.12), lamp: v(1.0, 0.75, 0.42), air: || Air { name: "faultline frost".into(), sky: |d| sky(d, v(0.16, 0.26, 0.46), v(0.75, 0.62, 0.72), v(0.05, 0.08, 0.13)), sun_from: v(-0.6, 0.55, 0.35), sun: v(1.0, 0.86, 0.72), lux: 6000.0, fill: 2.2, fog: v(0.26, 0.34, 0.48), fog_far: 180.0, shadow_far: 95.0 } },
        Mood::Ember => Look { ground: [v(0.17, 0.15, 0.16), v(0.23, 0.19, 0.18), v(0.12, 0.10, 0.11), v(0.24, 0.22, 0.22)], moss: v(0.24, 0.13, 0.09), cliff: v(0.12, 0.10, 0.11), glow: v(1.0, 0.40, 0.05), crust: v(0.09, 0.01, 0.0), lamp: v(1.0, 0.45, 0.15), air: || Air { name: "faultline ember".into(), sky: |d| sky(d, v(0.07, 0.04, 0.06), v(0.70, 0.20, 0.06), v(0.10, 0.02, 0.01)), sun_from: v(0.5, 0.7, 0.35), sun: v(1.0, 0.58, 0.38), lux: 6400.0, fill: 3.0, fog: v(0.15, 0.05, 0.035), fog_far: 150.0, shadow_far: 95.0 } },
    }
}

/// From overhead to the edge of the world and below it.
fn sky(d: Vec3, top: Vec3, edge: Vec3, below: Vec3) -> Vec3 {
    let up = d.y;
    let cloud = fbm(5, d.x * 3.0 / (up.abs() + 0.25) + 9.0, d.z * 3.0 / (up.abs() + 0.25), 4) * 0.5 + 0.5;
    if up < 0.0 { edge.lerp(below, (-up * 4.0).min(1.0)) } else { edge.lerp(top, (up * 1.7).min(1.0).powf(0.6)) * (0.75 + cloud * 0.5) }
}

/// The ground as it is seen.
#[derive(Resource, Default)]
pub struct Stage {
    pub land: Option<Arc<Land>>,
    pub lay: Lay,
    /// Heights as drawn, `FINE` to a tile.
    heights: Vec<f32>,
    fog: Option<Handle<Image>>,
    /// What each tile of the dark is now, on its way to what it should be: how dark, how grown.
    shade: Vec<[f32; 2]>,
    stands: Option<Arc<Land>>,
    glows: Vec<Vec3>,
    clock: f32,
    pub again: bool,
}

#[derive(Component)]
pub struct Veil;

impl Stage {
    /// Height of what is seen at a place.
    pub fn height(&self, p: Vec2) -> f32 {
        if self.heights.is_empty() {
            return 0.0;
        }
        let across = self.lay.wide * FINE + 1;
        let down = self.lay.tall * FINE + 1;
        let q = (p * FINE as f32).clamp(Vec2::ZERO, Vec2::new(across as f32 - 1.001, down as f32 - 1.001));
        let (x, y) = (q.x as usize, q.y as usize);
        let (fx, fy) = (q.x.fract(), q.y.fract());
        let h = |x: usize, y: usize| self.heights[y * across + x];
        (h(x, y) * (1.0 - fx) + h(x + 1, y) * fx) * (1.0 - fy) + (h(x, y + 1) * (1.0 - fx) + h(x + 1, y + 1) * fx) * fy
    }
    pub fn at(&self, p: Vec2) -> Vec3 {
        Vec3::new(p.x, self.height(p), p.y)
    }
    /// How dark it is there, 0 to 1.
    pub fn dark(&self, p: Vec2) -> f32 {
        if self.shade.is_empty() { 0.0 } else { self.shade[self.lay.tile(p)][0] }
    }
    /// Other things stand about, but the ground is the same: nothing is built again.
    pub fn things(&mut self, land: Arc<Land>) {
        self.stands = Some(land.clone());
        self.land = Some(land);
    }
    /// Where a line of sight meets the ground.
    pub fn hit(&self, from: Vec3, way: Vec3) -> Vec2 {
        let mut at = from;
        // Down to a little above the highest ground at once, then in short steps.
        if way.y < -0.05 && from.y > 9.0 {
            at += way * ((from.y - 9.0) / -way.y);
        }
        for _ in 0..160 {
            let h = self.height(Vec2::new(at.x, at.z));
            if at.y <= h || way.y >= -0.01 {
                break;
            }
            at += way * ((at.y - h) * 0.5).max(0.04);
        }
        Vec2::new(at.x, at.z)
    }
}

/// Heights and colors of the drawn ground.
fn surface(land: &Land, lay: &Lay, look: &Look) -> (Vec<f32>, Vec<Vec3>, Vec<bool>) {
    let (across, down) = (lay.wide * FINE + 1, lay.tall * FINE + 1);
    // Corners that belong only to the fault go all the way down.
    let deep: Vec<f32> = lay.corners.iter().map(|h| if *h < 0.01 { -DEEP } else { *h }).collect();
    let mut heights = Vec::with_capacity(across * down);
    let (mut colors, mut steep) = (Vec::with_capacity(across * down), Vec::with_capacity(across * down));
    for y in 0..down {
        for x in 0..across {
            let (tx, ty) = ((x / FINE).min(lay.wide - 1), (y / FINE).min(lay.tall - 1));
            let (fx, fy) = ((x - tx * FINE) as f32 / FINE as f32, (y - ty * FINE) as f32 / FINE as f32);
            let i = ty * (lay.wide + 1) + tx;
            let c = [deep[i], deep[i + 1], deep[i + lay.wide + 1], deep[i + lay.wide + 2]];
            let (lo, hi) = (c.iter().copied().fold(f32::MAX, f32::min), c.iter().copied().fold(f32::MIN, f32::max));
            let tile = ty * lay.wide + tx;
            let ramp = land.ramp[tile];
            let cliff = hi - lo > 1.2 && !ramp;
            let (px, py) = (x as f32 / FINE as f32, y as f32 / FINE as f32);
            let mut h = (c[0] * (1.0 - fx) + c[1] * fx) * (1.0 - fy) + (c[2] * (1.0 - fx) + c[3] * fx) * fy;
            let rough = fbm(3, px * 0.9, py * 0.9, 3);
            // Steep where it is steep: steps in the rock instead of a slide.
            if cliff {
                let k = ((h - lo) / (hi - lo)).clamp(0.0, 1.0);
                let k = oz_core::noise::smooth(((k - 0.5) * 1.7 + 0.5 + rough * 0.12).clamp(0.0, 1.0));
                h = lo + (hi - lo) * k + rough * 0.22 * (4.0 * k * (1.0 - k)).min(1.0);
            } else {
                h += rough * 0.05;
            }
            let broad = fbm(8, px * 0.07, py * 0.07, 4);
            let fleck = value(21, px * 2.3, py * 2.3) * 0.5 + 0.5;
            let mut color = match land.skin[tile] {
                1 => look.ground[1],
                2 => look.ground[2],
                3 => look.ground[3],
                _ => look.ground[0].lerp(look.ground[1], (broad * 0.9 + 0.35).clamp(0.0, 1.0)),
            };
            let patch = fbm(33, px * 0.19 + 40.0, py * 0.19, 3) * 1.5 + 0.35;
            color = color.lerp(look.moss, (patch.clamp(0.0, 1.0) * (0.45 + fleck * 0.6)).min(0.85));
            color *= 0.72 + fleck * 0.3 + broad * 0.18;
            // Higher ground is a little paler, which tells the levels apart at a glance.
            color *= 0.86 + (h / 6.0).clamp(0.0, 1.0) * 0.38;
            if ramp {
                color = color.lerp(look.ground[1] * 1.15, 0.45);
            }
            if cliff || h < 0.5 {
                color = look.cliff * (0.65 + fleck * 0.5 + (h * 2.6 + rough * 2.0).sin() * 0.14);
                color = color.lerp(look.glow * 0.55, ((0.9 - h) / 2.4).clamp(0.0, 0.8));
            }
            heights.push(h);
            colors.push(color);
            steep.push(cliff);
        }
    }
    (heights, colors, steep)
}

fn mesh(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, indices: Vec<u32>) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// Tiles in one piece of ground, so that what is out of sight costs nothing.
const PIECE: usize = 32;

fn raise(easel: &mut Easel, stage: &mut Stage, land: &Arc<Land>) {
    let look = look(land.mood);
    let lay = Lay::of(land);
    let (heights, colors, steep) = surface(land, &lay, &look);
    let (across, down) = (lay.wide * FINE + 1, lay.tall * FINE + 1);
    let at = |x: usize, y: usize| heights[y.min(down - 1) * across + x.min(across - 1)];
    easel.clear();
    let size = PIECE * FINE;
    for py in (0..down - 1).step_by(size) {
        for px in (0..across - 1).step_by(size) {
            let mut s = Sculpt::new();
            // Rock on what is steep, earth on the rest: two sets of triangles over the same points.
            for rock in [false, true] {
                let (mut p, mut n, mut c, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                let (w, h) = ((across - 1 - px).min(size) + 1, (down - 1 - py).min(size) + 1);
                for y in py..py + h {
                    for x in px..px + w {
                        let step = 1.0 / FINE as f32;
                        p.push([x as f32 * step, at(x, y), y as f32 * step]);
                        let slope = Vec3::new(at(x.saturating_sub(1), y) - at(x + 1, y), 2.0 * step, at(x, y.saturating_sub(1)) - at(x, y + 1));
                        n.push(slope.normalize().to_array());
                        let k = colors[y * across + x];
                        c.push([k.x, k.y, k.z, 1.0]);
                    }
                }
                for y in 0..h - 1 {
                    for x in 0..w - 1 {
                        if steep[(py + y) * across + px + x] != rock {
                            continue;
                        }
                        let i = (y * w + x) as u32;
                        let w = w as u32;
                        idx.extend([i, i + w, i + 1, i + 1, i + w, i + w + 1]);
                    }
                }
                if !idx.is_empty() {
                    s.of(if rock { Surface::Stone } else { Surface::Soil }).add(mesh(p, n, c, idx), Transform::IDENTITY, Vec3::ONE);
                }
            }
            easel.build(s);
        }
    }
    easel.build(fire(&lay, &look));
    // Light rises from the fault here and there, near ground that is walked on.
    stage.glows.clear();
    for y in (2..lay.tall).step_by(5) {
        for x in (2..lay.wide).step_by(5) {
            if land.level[y * lay.wide + x] == 0 && (1..6).any(|r| [(r, 0), (-r, 0), (0, r), (0, -r)].iter().any(|(a, b)| land.index(x as i32 + a, y as i32 + b).is_some_and(|i| land.level[i] > 0))) {
                stage.glows.push(Vec3::new(x as f32, 0.6, y as f32));
            }
        }
    }
    easel.air = Some((look.air)());
    (stage.heights, stage.lay) = (heights, lay);
}

/// What glows at the bottom, out past the edges of the map: crust with light in its cracks.
fn fire(lay: &Lay, look: &Look) -> Sculpt {
    let (step, from) = (1.4f32, -BEYOND);
    let (w, h) = (((lay.wide as f32 + BEYOND * 2.0) / step) as usize, ((lay.tall as f32 + BEYOND * 2.0) / step) as usize);
    let (mut p, mut n, mut c, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for y in 0..=h {
        for x in 0..=w {
            let (px, py) = (from + x as f32 * step, from + y as f32 * step);
            let crack = (1.0 - (fbm(31, px * 0.11, py * 0.11, 3) * 5.0).abs()).max(0.0).powi(2);
            let pool = (fbm(77, px * 0.045, py * 0.045, 2) * 2.4 - 0.35).clamp(0.0, 1.0);
            // Out there it is only dark.
            let out = Vec2::new((-px).max(px - lay.wide as f32), (-py).max(py - lay.tall as f32)).max_element().max(0.0) / BEYOND;
            let hot = (crack * 0.8 + pool * 0.8).min(1.4) * (1.0 - out * 1.15).clamp(0.0, 1.0);
            let color = look.crust * (1.0 - out).max(0.1) + look.glow * hot * 1.7;
            p.push([px, GLOW_AT + fbm(9, px * 0.2, py * 0.2, 2) * 0.25, py]);
            n.push([0.0, 1.0, 0.0]);
            c.push([color.x, color.y, color.z, 1.0]);
        }
    }
    for y in 0..h {
        for x in 0..w {
            let (i, w) = ((y * (w + 1) + x) as u32, w as u32 + 1);
            idx.extend([i, i + w, i + 1, i + 1, i + w, i + w + 1]);
        }
    }
    let mut s = Sculpt::new();
    s.glow(1.0).add(mesh(p, n, c, idx), Transform::IDENTITY, Vec3::ONE);
    s
}

/// The dark, laid over the ground as a thin sheet.
fn sheet(stage: &Stage) -> Mesh {
    let (lay, across) = (&stage.lay, stage.lay.wide * FINE + 1);
    let (mut p, mut n, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for y in 0..=lay.tall * FINE {
        for x in 0..=lay.wide * FINE {
            let (px, py) = (x as f32 / FINE as f32, y as f32 / FINE as f32);
            p.push([px, stage.heights[y * across + x].max(GLOW_AT) + 0.045, py]);
            n.push([0.0f32, 1.0, 0.0]);
            uv.push([px / lay.wide as f32, py / lay.tall as f32]);
        }
    }
    for y in 0..lay.tall * FINE {
        for x in 0..lay.wide * FINE {
            let (i, w) = ((y * across + x) as u32, across as u32);
            idx.extend([i, i + w, i + 1, i + 1, i + w, i + w + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_indices(Indices::U32(idx))
}

/// Builds what is not built yet, once the map is known.
#[allow(clippy::too_many_arguments)]
pub fn build(mut commands: Commands, mut easel: ResMut<Easel>, mut stage: ResMut<Stage>, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, veils: Query<Entity, With<Veil>>, mut had: Local<bool>) {
    if !*had {
        *had = true;
        props(&mut easel);
        crate::models::shapes(&mut easel);
    }
    let Some(land) = stage.land.clone() else { return };
    if stage.stands.as_ref().is_some_and(|s| Arc::ptr_eq(s, &land)) && !stage.again {
        return;
    }
    stage.again = false;
    stage.stands = Some(land.clone());
    raise(&mut easel, &mut stage, &land);
    for e in &veils {
        commands.entity(e).despawn();
    }
    let n = stage.lay.wide * stage.lay.tall;
    stage.shade = vec![[1.0, 0.0]; n];
    let size = Extent3d { width: stage.lay.wide as u32, height: stage.lay.tall as u32, depth_or_array_layers: 1 };
    let mut image = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 0], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::linear();
    let fog = images.add(image);
    let material = materials.add(StandardMaterial { base_color_texture: Some(fog.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.95, reflectance: 0.05, fog_enabled: false, depth_bias: 20.0, ..default() });
    commands.spawn((Veil, Mesh3d(meshes.add(sheet(&stage))), MeshMaterial3d(material), Transform::default(), NotShadowCaster));
    stage.fog = Some(fog);
}

const NEVER_SEEN: f32 = 0.86;
const SEEN_BEFORE: f32 = 0.52;

/// Draws the dark back where someone of ours stands, and closes it behind them.
pub fn veil(stage: &mut Stage, images: &mut Assets<Image>, w: Option<&Battle>, team: Option<u8>, dt: f32) {
    let Some(fog) = &stage.fog else { return };
    let Some(mut image) = images.get_mut(fog) else { return };
    let Some(data) = &mut image.data else { return };
    let (wide, k) = (stage.lay.wide, (dt * 7.0).min(1.0));
    for (i, s) in stage.shade.iter_mut().enumerate() {
        let (dark, grown) = match w {
            None => (0.0, 0.0),
            Some(w) => {
                let seen = team.map_or(2, |t| w.sight.get(t as usize).map_or(2, |s| s[i]));
                (if w.open { 0.0 } else { match seen { 0 => NEVER_SEEN, 1 => SEEN_BEFORE, _ => 0.0 } }, if team.map_or(w.growth[i] > 0, |t| w.knows_growth(t, i)) && seen > 0 { 1.0 } else { 0.0 })
            }
        };
        s[0] += (dark - s[0]) * k;
        s[1] += (grown - s[1]) * k * 0.4;
        let (x, y) = ((i % wide) as f32, (i / wide) as f32);
        let growth = if s[1] < 0.01 { 0.0 } else { s[1] * (0.70 + 0.2 * fbm(6, x * 0.23, y * 0.23, 2)) };
        let vein = if growth > 0.0 { (0.5 + fbm(41, x * 0.17, y * 0.17, 2) * 1.4).clamp(0.0, 1.0) } else { 0.0 };
        let all = 1.0 - (1.0 - growth) * (1.0 - s[0]);
        let part = if all > 0.001 { growth * (1.0 - s[0]) / all } else { 0.0 };
        let c = Vec3::new(0.27 + vein * 0.17, 0.12 + vein * 0.05, 0.28 + vein * 0.05) * part;
        data[i * 4..i * 4 + 4].copy_from_slice(&[(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8, (all * 255.0) as u8]);
    }
}

/// Shapes of what stands about, one set for each mood.
fn props(easel: &mut Easel) {
    for m in Mood::ALL {
        let l = look(m);
        let mut shape = |p: Prop, f: &dyn Fn(&mut Sculpt)| {
            let mut s = Sculpt::new();
            f(&mut s);
            easel.shape(format!("{}{}", p.name(), m as u8), s);
        };
        let rock = l.cliff * 1.35;
        shape(Prop::Rock, &|s| {
            s.of(Surface::Stone).ball(v(0.0, 0.2, 0.0), v(0.46, 0.42, 0.4), rock).ball(v(0.22, 0.1, 0.2), v(0.26, 0.24, 0.24), rock * 0.85).gem(v(-0.2, 0.3, 0.1), v(0.24, 0.4, 0.26), rock * 1.1);
        });
        shape(Prop::Boulder, &|s| {
            s.of(Surface::Stone).ball(v(0.0, 0.5, 0.0), v(0.98, 0.9, 0.88), rock).ball(v(0.6, 0.3, 0.4), v(0.5, 0.55, 0.5), rock * 0.85).gem(v(-0.4, 0.9, -0.1), v(0.6, 0.95, 0.55), rock * 1.1).ball(v(-0.5, 0.2, 0.6), v(0.4, 0.32, 0.4), rock * 0.9);
        });
        shape(Prop::Spike, &|s| {
            for (x, z, h, r) in [(0.0, 0.0, 2.7, 0.3), (0.26, 0.12, 1.5, 0.2), (-0.2, 0.22, 1.1, 0.18)] {
                s.of(Surface::Stone).rod(v(x, -0.1, z), v(x * 1.5 + 0.1, h * 0.6, z * 1.4), r, r * 0.6, rock).rod(v(x * 1.5 + 0.1, h * 0.6, z * 1.4), v(x * 2.0 - 0.05, h, z * 1.6), r * 0.6, 0.02, rock * 1.2);
            }
            s.glow(1.4).gem(v(0.05, 0.25, -0.26), v(0.1, 0.26, 0.1), l.glow);
        });
        shape(Prop::Tree, &|s| match m {
            Mood::Jungle => {
                let bark = v(0.2, 0.17, 0.15);
                s.of(Surface::Planks).rod(v(0.0, -0.1, 0.0), v(0.12, 1.8, 0.05), 0.2, 0.11, bark);
                s.of(Surface::Foliage).ball(v(0.12, 1.95, 0.05), v(1.0, 0.36, 1.0), v(0.10, 0.34, 0.28)).ball(v(0.1, 2.35, 0.0), v(0.62, 0.3, 0.62), v(0.13, 0.42, 0.32));
                for (_, w) in around(6) {
                    s.glow(1.5).ball(v(0.12, 1.78, 0.05) + w * 0.72, v(0.09, 0.06, 0.09), v(0.3, 1.0, 0.8));
                }
            }
            Mood::Frost => {
                s.of(Surface::Planks).rod(v(0.0, -0.1, 0.0), v(0.0, 2.4, 0.0), 0.14, 0.05, v(0.2, 0.16, 0.15)).of(Surface::Foliage);
                for i in 0..4 {
                    let k = i as f32;
                    s.rod(v(0.0, 0.5 + k * 0.52, 0.0), v(0.0, 1.25 + k * 0.52, 0.0), 0.8 - k * 0.17, 0.06, v(0.14, 0.24, 0.26).lerp(v(0.72, 0.8, 0.88), 0.18 + k * 0.16));
                }
            }
            _ => {
                let bark = if m == Mood::Ember { v(0.06, 0.05, 0.05) } else { v(0.22, 0.15, 0.12) };
                s.of(Surface::Planks).rod(v(0.0, -0.1, 0.0), v(0.1, 1.2, 0.05), 0.17, 0.1, bark);
                for (i, (a, w)) in around(5).enumerate() {
                    let up = 1.5 + (a * 2.3).sin() * 0.45;
                    s.rod(v(0.1, 0.9 + i as f32 * 0.08, 0.05), w * 0.55 + v(0.1, up, 0.05), 0.07, 0.04, bark).rod(w * 0.55 + v(0.1, up, 0.05), w * 0.85 + v(0.1, up + 0.55, 0.05), 0.04, 0.01, bark);
                }
                if m == Mood::Ember {
                    s.glow(1.6).ball(v(0.1, 1.0, -0.08), v(0.05, 0.24, 0.05), l.glow);
                } else {
                    s.of(Surface::Foliage).ball(v(0.5, 1.95, 0.1), v(0.42, 0.2, 0.36), v(0.42, 0.2, 0.10)).ball(v(-0.35, 2.05, -0.2), v(0.36, 0.18, 0.36), v(0.36, 0.18, 0.10));
                }
            }
        });
        shape(Prop::Lamp, &|s| {
            s.of(Surface::Grime).rod(Vec3::ZERO, v(0.0, 0.22, 0.0), 0.26, 0.2, v(0.16, 0.16, 0.17)).rod(v(0.0, 0.2, 0.0), v(0.0, 2.1, 0.0), 0.06, 0.05, v(0.16, 0.16, 0.17)).rod(v(0.0, 2.05, 0.0), v(0.0, 2.2, -0.45), 0.05, 0.04, v(0.16, 0.16, 0.17)).rod(v(0.0, 2.2, -0.45), v(0.0, 2.06, -0.45), 0.2, 0.24, v(0.2, 0.19, 0.18));
            s.glow(3.2).ball(v(0.0, 2.04, -0.45), v(0.15, 0.09, 0.15), l.lamp);
        });
        shape(Prop::Ruin, &|s| {
            let stone = v(0.34, 0.32, 0.31);
            s.of(Surface::Concrete).block(v(0.0, 0.12, 0.0), v(1.9, 0.26, 1.9), stone * 0.7).block(v(-0.8, 0.95, -0.2), v(0.26, 1.7, 1.3), stone).block(v(0.1, 0.55, -0.82), v(1.6, 0.9, 0.24), stone * 0.9).block_at(Transform::from_xyz(0.5, 0.35, 0.5).with_rotation(Quat::from_euler(EulerRot::XYZ, 0.3, 0.6, 0.4)), v(0.7, 0.24, 0.4), stone);
            s.of(Surface::Corroded).rod(v(-0.7, 1.7, 0.3), v(-0.55, 2.3, 0.4), 0.03, 0.03, v(0.4, 0.2, 0.12));
        });
    }
}

/// Each frame: props in sight, light out of the fault, and what drifts in the air.
pub fn dress(stage: &mut Stage, easel: &mut Easel, sparks: &mut Sparks, focus: Vec2, reach: f32, dt: f32) {
    let Some(land) = stage.land.clone() else { return };
    let l = look(land.mood);
    stage.clock += dt;
    for (i, (p, at)) in land.props.iter().enumerate() {
        let mid = if p.size() == 2 { Vec2::new(at.0 as f32 + 1.0, at.1 as f32 + 1.0) } else { middle(*at) };
        if mid.distance_squared(focus) > reach * reach {
            continue;
        }
        let a = (i as f32 * 2.399) % TAU;
        let size = 0.88 + (i * 37 % 17) as f32 * 0.018;
        let lit = 1.0 - stage.dark(mid) * 0.95;
        let turn = if *p == Prop::Lamp || *p == Prop::Ruin { (i % 4) as f32 * TAU / 4.0 } else { a };
        let tint = if *p == Prop::Tree { Vec3::new(1.0, 0.95 + (i % 5) as f32 * 0.025, 1.0) } else { Vec3::ONE };
        easel.put(&format!("{}{}", p.name(), land.mood as u8), Transform::from_translation(stage.at(mid)).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size)), Paint::Tint(tint * (lit * 6.0).round() / 6.0));
        if *p == Prop::Lamp && lit > 0.4 {
            easel.lamp(stage.at(mid) + Quat::from_rotation_y(turn) * Vec3::new(0.0, 1.9, -0.45), l.lamp, 90.0, 9.0);
        }
    }
    for (i, g) in stage.glows.iter().enumerate() {
        if Vec2::new(g.x, g.z).distance_squared(focus) < reach * reach * 0.6 {
            let beat = 1.0 + 0.2 * (stage.clock * 1.3 + i as f32 * 1.7).sin();
            easel.lamp(*g, l.glow, 46.0 * beat, 8.0);
        }
    }
    // What the air is full of.
    let n = (dt * 26.0 + sparks.rng.unit()) as usize;
    for _ in 0..n {
        let p = focus + Vec2::new(sparks.rng.range(-1.0, 1.0), sparks.rng.range(-0.8, 0.6)) * reach * 0.7;
        let low = land.index(p.x as i32, p.y as i32).is_none_or(|i| land.level[i] == 0);
        let up = stage.height(p).max(GLOW_AT);
        let r = sparks.rng.range(0.6, 1.4);
        let s = match land.mood {
            Mood::Frost => Spark { at: Vec3::new(p.x, up + 7.0, p.y), vel: Vec3::new(-0.9, -1.4 * r, 0.4), color: Vec3::splat(0.55), size: 0.045 * r, life: 4.5, fall: 0.0, drag: 0.0, ..default() },
            Mood::Jungle => Spark { at: Vec3::new(p.x, up + r, p.y), vel: Vec3::new(0.2, 0.12, 0.1) * r, color: l.glow * 0.55, size: 0.05 * r, life: 3.5, fall: 0.0, drag: 0.0, ..default() },
            _ if low => Spark { at: Vec3::new(p.x, up, p.y), vel: Vec3::new(0.3, 1.1, 0.0) * r, color: l.glow * 1.4, size: 0.05 * r, life: 3.0, fall: -0.2, drag: 0.1, ..default() },
            _ => Spark { at: Vec3::new(p.x, up + 1.5 * r, p.y), vel: Vec3::new(1.0, 0.05, 0.3) * r, color: Vec3::new(0.24, 0.16, 0.12), size: 0.05, life: 2.5, fall: 0.0, drag: 0.0, ..default() },
        };
        sparks.add(s);
    }
}
