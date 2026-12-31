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
        Mood::Dusk => Look { ground: [v(0.25, 0.22, 0.24), v(0.45, 0.32, 0.20), v(0.19, 0.17, 0.20), v(0.30, 0.29, 0.31)], moss: v(0.17, 0.21, 0.15), cliff: v(0.24, 0.16, 0.16), glow: v(1.0, 0.30, 0.06), crust: v(0.10, 0.02, 0.01), lamp: v(1.0, 0.65, 0.3), air: || Air { name: "faultline-dusk".into(), sky: Arc::new(|d| sky(d, v(0.16, 0.10, 0.22), v(0.95, 0.42, 0.18), v(0.05, 0.025, 0.03))), sun_from: v(-0.55, 0.62, -0.42), sun: v(1.0, 0.72, 0.48), lux: 8600.0, fill: 2.6, fog: v(0.20, 0.10, 0.11), fog_far: 190.0, shadow_far: 95.0 } },
        Mood::Jungle => Look { ground: [v(0.13, 0.22, 0.15), v(0.18, 0.29, 0.15), v(0.16, 0.17, 0.13), v(0.22, 0.24, 0.24)], moss: v(0.12, 0.29, 0.27), cliff: v(0.13, 0.17, 0.16), glow: v(0.15, 0.95, 0.65), crust: v(0.0, 0.07, 0.06), lamp: v(0.4, 1.0, 0.75), air: || Air { name: "faultline-jungle".into(), sky: Arc::new(|d| sky(d, v(0.03, 0.07, 0.15), v(0.12, 0.42, 0.42), v(0.01, 0.03, 0.03))), sun_from: v(0.45, 0.75, -0.35), sun: v(0.62, 0.82, 1.0), lux: 9200.0, fill: 4.4, fog: v(0.03, 0.12, 0.13), fog_far: 170.0, shadow_far: 95.0 } },
        Mood::Frost => Look { ground: [v(0.52, 0.58, 0.66), v(0.66, 0.71, 0.77), v(0.34, 0.40, 0.48), v(0.36, 0.39, 0.44)], moss: v(0.30, 0.40, 0.50), cliff: v(0.25, 0.31, 0.41), glow: v(0.12, 0.5, 1.0), crust: v(0.01, 0.04, 0.12), lamp: v(1.0, 0.75, 0.42), air: || Air { name: "faultline-frost".into(), sky: Arc::new(|d| sky(d, v(0.16, 0.26, 0.46), v(0.75, 0.62, 0.72), v(0.05, 0.08, 0.13))), sun_from: v(-0.6, 0.55, 0.35), sun: v(1.0, 0.86, 0.72), lux: 6000.0, fill: 2.2, fog: v(0.26, 0.34, 0.48), fog_far: 180.0, shadow_far: 95.0 } },
        Mood::Ember => Look { ground: [v(0.21, 0.19, 0.20), v(0.29, 0.24, 0.22), v(0.16, 0.14, 0.15), v(0.24, 0.22, 0.22)], moss: v(0.24, 0.13, 0.09), cliff: v(0.12, 0.10, 0.11), glow: v(1.0, 0.40, 0.05), crust: v(0.09, 0.01, 0.0), lamp: v(1.0, 0.45, 0.15), air: || Air { name: "faultline-ember".into(), sky: Arc::new(|d| sky(d, v(0.07, 0.04, 0.06), v(0.70, 0.20, 0.06), v(0.10, 0.02, 0.01))), sun_from: v(0.5, 0.7, 0.35), sun: v(1.0, 0.68, 0.50), lux: 10200.0, fill: 4.6, fog: v(0.15, 0.05, 0.035), fog_far: 150.0, shadow_far: 95.0 } },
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
    /// What the dark is made of. Living ground is laid on with it and needs the light; the dark alone
    /// does not, and is a whole screen of work less without.
    cloth: Option<Handle<StandardMaterial>>,
    living: bool,
    /// What each tile of the dark is now, on its way to what it should be: how dark, how grown.
    shade: Vec<[f32; 2]>,
    /// The same as points of the picture that is laid over the ground.
    ink: Vec<u8>,
    /// Which pieces of the dark have any of it to show.
    covers: Vec<bool>,
    stands: Option<Arc<Land>>,
    glows: Vec<Vec3>,
    /// Small things that lie and grow about, only to be looked at.
    litter: Vec<Litter>,
    /// Every so many of them are drawn; none at zero. What weak machines can do without.
    every: usize,
    clock: f32,
    pub again: bool,
}

/// A handful of small things in one place.
struct Litter {
    /// Which of the mood's.
    sort: usize,
    at: Vec2,
    turn: f32,
    size: f32,
}

/// One piece of the dark, and which.
#[derive(Component)]
pub struct Veil(usize);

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

/// The ground as it is seen, with nothing drawn: to point at in tests.
#[cfg(test)]
pub fn plain(land: &Land, lay: &Lay) -> Stage {
    Stage { heights: surface(land, lay, &look(land.mood)).0, lay: lay.clone(), ..Default::default() }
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
const PIECE: usize = 16;
/// Tiles in one piece of the dark: where nothing is dark the piece is not drawn at all.
const CLOTH: usize = 8;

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
            let mut s = Sculpt::coarse();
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
    easel.build(far_off(land, &lay, &look));
    stage.litter = strew(land, &lay);
    easel.air = Some((look.air)());
    (stage.heights, stage.lay) = (heights, lay);
}

/// Different handfuls each mood has.
const LITTERS: usize = 7;
/// Tiles from one to the next, and what is kept free around the first bases.
const LITTER_APART: f32 = 1.9;
const LITTER_FREE: f32 = 5.0;

/// How often a place has something somebody left, and how far these are from each other.
const FINDS: f32 = 0.2;
const FINDS_APART: f32 = 7.0;

/// Of a mood's handfuls: those that grow or lie in drifts, and those that are found once.
fn growing(m: Mood) -> (&'static [usize], &'static [usize]) {
    match m {
        Mood::Dusk => (&[0, 1, 6], &[2, 3, 4, 5]),
        Mood::Jungle => (&[0, 2, 1, 5, 3, 6], &[4]),
        Mood::Frost => (&[1, 0, 2, 6], &[3, 4, 5]),
        Mood::Ember => (&[0, 3, 5, 1, 6], &[2, 4]),
    }
}

/// Where small things lie: in drifts, on level ground, and never where somebody means to build first.
fn strew(land: &Land, lay: &Lay) -> Vec<Litter> {
    let mut out = Vec::new();
    let mut rng = oz_core::rng::Rng::new(land.wide as u64 * 977 + land.mood as u64 * 31 + land.tall as u64);
    let (across, down) = ((lay.wide as f32 / LITTER_APART) as usize, (lay.tall as f32 / LITTER_APART) as usize);
    for y in 1..down {
        for x in 1..across {
            let at = Vec2::new(x as f32 + rng.range(-0.4, 0.4), y as f32 + rng.range(-0.4, 0.4)) * LITTER_APART;
            let (thick, turn, size) = (fbm(91, at.x * 0.13, at.y * 0.13, 3) + rng.range(-0.25, 0.25), rng.range(0.0, TAU), rng.range(0.75, 1.2));
            let level = |p: Vec2| land.index(p.x as i32, p.y as i32).filter(|i| !land.ramp[*i]).map_or(0, |i| land.level[i]);
            let here = level(at);
            let flat = here > 0 && (0..6).all(|i| level(at + Vec2::from_angle(i as f32) * 1.5) == here);
            let taken = land.starts.iter().any(|s| middle(*s).distance(at) < LITTER_FREE) || land.ores.iter().any(|o| middle(o.0).distance(at) < 1.6) || land.vents.iter().any(|s| middle(*s).distance(at) < 2.4) || land.props.iter().any(|p| middle(p.1).distance(at) < 1.1);
            if thick < -0.05 || !flat || taken {
                continue;
            }
            // (What grows keeps together; what somebody left lies by itself, and seldom.)
            let (grows, left) = growing(land.mood);
            let find = rng.chance(FINDS) && out.iter().all(|g: &Litter| !left.contains(&g.sort) || g.at.distance(at) > FINDS_APART);
            let patch = (value(17, at.x * 0.09 + 3.0, at.y * 0.09) * 0.5 + 0.5) * grows.len() as f32 + rng.range(-0.6, 0.6);
            let sort = if find { left[rng.range(0.0, left.len() as f32) as usize % left.len()] } else { grows[patch.max(0.0) as usize % grows.len()] };
            out.push(Litter { sort, at, turn, size });
        }
    }
    out
}

/// What stands past the edge of the map, so that the world does not end with it, and needles of
/// rock down in the fault.
fn far_off(land: &Land, lay: &Lay, look: &Look) -> Sculpt {
    let mood = land.mood;
    let mut s = Sculpt::coarse();
    let mut rng = oz_core::rng::Rng::new(lay.wide as u64 * 7919 + mood as u64);
    let (wide, tall) = (lay.wide as f32, lay.tall as f32);
    let rock = look.cliff * 0.9;
    let mesa = |s: &mut Sculpt, at: Vec3, r: f32, h: f32, k: f32| {
        s.of(Surface::Stone).rod(at - Vec3::Y * 3.0, at + Vec3::Y * h * 0.55, r * 1.25, r, rock * k).rod(at + Vec3::Y * h * 0.55, at + Vec3::Y * h, r * 1.06, r * 0.86, rock * k * 1.2).ball(at + v(r * 0.8, h * 0.2, r * 0.3), v(r * 0.7, h * 0.4, r * 0.6), rock * k * 0.85);
    };
    for i in 0..64 {
        // Around the map, one after the other, nearer and farther.
        let along = (i as f32 + rng.range(-0.3, 0.3)) / 64.0 * 4.0;
        let out = rng.range(4.0, 34.0);
        let (side, k) = (along.max(0.0) as usize % 4, along.max(0.0).fract());
        let at = match side {
            0 => v(k * wide, 0.0, -out),
            1 => v(wide + out, 0.0, k * tall),
            2 => v((1.0 - k) * wide, 0.0, tall + out),
            _ => v(-out, 0.0, (1.0 - k) * tall),
        };
        // (Low in front, where the eye looks over it.)
        let h = rng.range(0.4, 1.5) + if side == 2 { 0.0 } else { out * 0.09 };
        let r = rng.range(1.2, 3.4);
        mesa(&mut s, at, r, h, 1.0);
        let top = at + Vec3::Y * h;
        match (mood, i % 4) {
            (Mood::Dusk, 0) => {
                // A derrick, long still; its lamp is not.
                let iron = v(0.2, 0.13, 0.11);
                for (x, z) in [(-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)] {
                    s.of(Surface::Corroded).rod(top + v(x, 0.0, z), top + v(x * 0.2, 4.6, z * 0.2), 0.09, 0.05, iron);
                }
                for k in [1.2, 2.4, 3.6] {
                    let w = 0.7 * (1.0 - k / 5.8);
                    s.of(Surface::Corroded).block(top + v(0.0, k, 0.0), v(w * 2.0, 0.07, w * 2.0), iron);
                }
                s.glow(3.0).ball(top + v(0.0, 4.75, 0.0), Vec3::splat(0.13), v(1.0, 0.25, 0.1));
            }
            (Mood::Dusk | Mood::Ember, 1) => {
                let stone = v(0.25, 0.22, 0.22);
                s.of(Surface::Concrete).block(top + v(0.0, 1.5, 0.0), v(1.5, 3.2, 1.5), stone).block_at(Transform::from_translation(top + v(0.3, 3.3, 0.1)).with_rotation(Quat::from_rotation_z(0.3)), v(1.0, 0.8, 1.2), stone * 0.9);
                for k in [0.9, 1.7, 2.5] {
                    s.glow(1.6).block(top + v(0.0, k, 0.77), v(0.26, 0.34, 0.03), look.lamp);
                }
            }
            (Mood::Ember, _) => {
                s.glow(1.9).rod(top + v(0.0, -0.1, 0.0), top + v(0.0, 0.06, 0.0), r * 0.5, r * 0.45, look.glow);
                s.glow(1.5).rod(top + v(r * 0.4, 0.0, r * 0.7), at + v(r * 0.7, -1.4, r * 1.1), 0.16, 0.3, look.glow);
            }
            (Mood::Jungle, 0..=2) => {
                let (h, w) = (rng.range(2.4, 5.0), rng.range(1.2, 2.2));
                s.of(Surface::Planks).rod(top - Vec3::Y * 0.3, top + v(0.3, h, 0.1), 0.34, 0.2, v(0.2, 0.18, 0.17));
                s.of(Surface::Foliage).ball(top + v(0.3, h, 0.1), v(w, w * 0.32, w), v(0.08, 0.28, 0.25)).ball(top + v(0.3, h + w * 0.3, 0.1), v(w * 0.6, w * 0.3, w * 0.6), v(0.12, 0.38, 0.3));
                for (_, q) in around(7) {
                    s.glow(1.5).ball(top + v(0.3, h - w * 0.13, 0.1) + q * w * 0.7, v(0.13, 0.08, 0.13), v(0.3, 1.0, 0.8));
                }
            }
            (Mood::Frost, 0 | 2) => {
                for (_, q) in around(4) {
                    let h = rng.range(1.5, 4.5);
                    s.of(Surface::Stone).gem(top + q * 0.7 + Vec3::Y * h * 0.35, v(0.55, h, 0.5), v(0.42, 0.62, 0.86));
                }
                s.glow(0.9).gem(top + Vec3::Y * 0.7, v(0.3, 1.6, 0.3), look.glow);
            }
            (Mood::Frost, _) => {
                s.of(Surface::Soil).ball(top, v(r * 0.95, 0.35, r * 0.95), v(0.7, 0.75, 0.82));
            }
            _ => {}
        }
    }
    // The ground breaks off into the fault: rock along every edge of it, some of it loose.
    let step = |x: i32, y: i32| (x >= 0 && y >= 0).then(|| land.index(x, y)).flatten().map_or(0, |i| if land.ramp[i] { 9 } else { land.level[i] });
    for y in 0..lay.tall as i32 {
        for x in 0..lay.wide as i32 {
            let here = step(x, y);
            if here == 0 || here == 9 {
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if step(x + dx, y + dy) != 0 || rng.chance(0.25) {
                    continue;
                }
                let away = v(dx as f32, 0.0, dy as f32);
                let edge = v(x as f32 + 0.5, 0.0, y as f32 + 0.5) + away * 0.5 + away.cross(Vec3::Y) * rng.range(-0.4, 0.4);
                let top = lay.corners[y as usize * (lay.wide + 1) + x as usize].max(lay.corners[(y as usize + 1) * (lay.wide + 1) + x as usize + 1]);
                let (r, c) = (rng.range(0.4, 0.85), rock * rng.range(0.8, 1.2));
                let mid = edge + away * rng.range(0.15, 0.5);
// Broken slabs, each leaning its own way, the lower ones farther out.
                for k in 0..3 {
                    let lean = Quat::from_euler(EulerRot::YXZ, rng.range(0.0, 3.0), rng.range(-0.32, 0.32), rng.range(-0.32, 0.32));
                    let at = mid + away * k as f32 * 0.16 + Vec3::Y * (top - 0.45 - k as f32 * 0.75 - rng.range(0.0, 0.35));
                    s.of(Surface::Stone).block_at(Transform::from_translation(at).with_rotation(lean), v(r * rng.range(1.1, 1.9), rng.range(0.5, 1.1), r * rng.range(1.0, 1.6)), c * (1.1 - k as f32 * 0.16));
                }
                if rng.chance(0.35) {
                    let r = rng.range(0.16, 0.36);
                    s.ball(edge - away * r * 0.6 + Vec3::Y * (top + r * 0.15), v(r, r * 0.75, r * 0.9), c * 1.25);
                }
            }
        }
    }
    // Needles, where the fault is wide enough to look down into.
    for y in (1..lay.tall).step_by(3) {
        for x in (1..lay.wide).step_by(3) {
            let at = Vec2::new(x as f32 + rng.range(-1.0, 1.0), y as f32 + rng.range(-1.0, 1.0));
            let low = |p: Vec2| p.x > 0.0 && p.y > 0.0 && p.x < wide && p.y < tall && lay.corners[p.y as usize * (lay.wide + 1) + p.x as usize] < 0.01;
            if rng.chance(0.45) && (0..8).all(|i| low(at + Vec2::from_angle(i as f32 * TAU / 8.0) * 1.7)) {
                let (h, r) = (rng.range(0.5, 1.5), rng.range(0.25, 0.65));
                let foot = v(at.x, GLOW_AT - 0.3, at.y);
                s.of(Surface::Stone).rod(foot, foot + v(0.1, h, 0.05), r, r * 0.35, look.cliff * 0.7).ball(foot + v(r * 0.8, 0.2, 0.2), v(r * 0.7, 0.4, r * 0.7), look.cliff * 0.55);
            }
        }
    }
    s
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
    let mut s = Sculpt::coarse();
    s.glow(1.0).add(mesh(p, n, c, idx), Transform::IDENTITY, Vec3::ONE);
    s
}

/// Pieces of the dark from one side of a map to the other.
fn cloths(lay: &Lay) -> usize {
    lay.wide.div_ceil(CLOTH)
}

/// The dark, laid over the ground as a thin sheet: the piece that begins at this tile.
fn sheet(stage: &Stage, left: usize, top: usize) -> Mesh {
    let (lay, across) = (&stage.lay, stage.lay.wide * FINE + 1);
    let (w, h) = ((lay.wide - left).min(CLOTH) * FINE, (lay.tall - top).min(CLOTH) * FINE);
    let (mut p, mut n, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for y in top * FINE..=top * FINE + h {
        for x in left * FINE..=left * FINE + w {
            let (px, py) = (x as f32 / FINE as f32, y as f32 / FINE as f32);
            p.push([px, stage.heights[y * across + x].max(GLOW_AT) + 0.045, py]);
            n.push([0.0f32, 1.0, 0.0]);
            uv.push([px / lay.wide as f32, py / lay.tall as f32]);
        }
    }
    for y in 0..h {
        for x in 0..w {
            let (i, w) = ((y * (w + 1) + x) as u32, w as u32 + 1);
            idx.extend([i, i + w, i + 1, i + 1, i + w, i + w + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_indices(Indices::U32(idx))
}

/// Takes away the pieces of the dark that have nothing to show: they would cost as much as those
/// that do.
pub fn lift(stage: Res<Stage>, mut veils: Query<(&Veil, &mut Visibility)>) {
    for (v, mut seen) in &mut veils {
        seen.set_if_neq(if stage.covers.get(v.0) == Some(&true) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Builds what is not built yet, once the map is known.
#[allow(clippy::too_many_arguments)]
pub fn build(mut commands: Commands, mut easel: ResMut<Easel>, mut stage: ResMut<Stage>, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, veils: Query<Entity, With<Veil>>, mut had: Local<bool>) {
    if !*had {
        *had = true;
        props(&mut easel);
        crate::models::shapes(&mut easel);
    }
    if let Some(m) = &stage.cloth
        && materials.get(m).is_some_and(|m| m.unlit == stage.living)
        && let Some(mut m) = materials.get_mut(m)
    {
        m.unlit = !stage.living;
    }
    let Some(land) = stage.land.clone() else { return };
    if stage.stands.as_ref().is_some_and(|s| Arc::ptr_eq(s, &land)) && !stage.again {
        return;
    }
    stage.again = false;
    stage.stands = Some(land.clone());
    easel.aloof = true;
    raise(&mut easel, &mut stage, &land);
    for e in &veils {
        commands.entity(e).despawn();
    }
    let n = stage.lay.wide * stage.lay.tall;
    stage.shade = vec![[1.0, 0.0]; n];
    stage.ink = vec![0; n * 4];
    stage.covers = vec![false; cloths(&stage.lay) * stage.lay.tall.div_ceil(CLOTH)];
    let size = Extent3d { width: stage.lay.wide as u32, height: stage.lay.tall as u32, depth_or_array_layers: 1 };
    let mut image = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 0], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::linear();
    let fog = images.add(image);
    let material = materials.add(StandardMaterial { base_color_texture: Some(fog.clone()), alpha_mode: AlphaMode::Blend, unlit: true, perceptual_roughness: 0.95, reflectance: 0.05, fog_enabled: false, depth_bias: 20.0, ..default() });
    stage.cloth = Some(material.clone());
    for top in (0..stage.lay.tall).step_by(CLOTH) {
        for left in (0..stage.lay.wide).step_by(CLOTH) {
            let no = top / CLOTH * cloths(&stage.lay) + left / CLOTH;
            commands.spawn((Veil(no), Mesh3d(meshes.add(sheet(&stage, left, top))), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
        }
    }
    stage.fog = Some(fog);
}

const NEVER_SEEN: f32 = 0.86;
const SEEN_BEFORE: f32 = 0.52;

/// Draws the dark back where someone of ours stands, and closes it behind them.
pub fn veil(stage: &mut Stage, images: &mut Assets<Image>, w: Option<&Battle>, team: Option<u8>, dt: f32) {
    /// So near to what it should be, it is there.
    const THERE: f32 = 0.002;
    let near = |from: f32, to: f32, k: f32| if (to - from).abs() < THERE { to } else { from + (to - from) * k };
    let Stage { fog: Some(fog), shade, ink, covers, living, lay, .. } = stage else { return };
    let (wide, k) = (lay.wide, (dt * 7.0).min(1.0));
    *living = shade.iter().any(|s| s[1] > 0.01);
    let mut changed = false;
    for (i, s) in shade.iter_mut().enumerate() {
        let (dark, grown) = match w {
            None => (0.0, 0.0),
            Some(w) => {
                let seen = team.map_or(2, |t| w.sight.get(t as usize).map_or(2, |s| s[i]));
                (if w.open { 0.0 } else { match seen { 0 => NEVER_SEEN, 1 => SEEN_BEFORE, _ => 0.0 } }, if team.map_or(w.growth[i] > 0, |t| w.knows_growth(t, i)) && seen > 0 { 1.0 } else { 0.0 })
            }
        };
        *s = [near(s[0], dark, k), near(s[1], grown, k * 0.4)];
        let (x, y) = ((i % wide) as f32, (i / wide) as f32);
        let growth = if s[1] < 0.01 { 0.0 } else { s[1] * (0.70 + 0.2 * fbm(6, x * 0.23, y * 0.23, 2)) };
        let vein = if growth > 0.0 { (0.5 + fbm(41, x * 0.17, y * 0.17, 2) * 1.4).clamp(0.0, 1.0) } else { 0.0 };
        let all = 1.0 - (1.0 - growth) * (1.0 - s[0]);
        let part = if all > 0.001 { growth * (1.0 - s[0]) / all } else { 0.0 };
        let c = Vec3::new(0.27 + vein * 0.17, 0.12 + vein * 0.05, 0.28 + vein * 0.05) * part;
        let new = [(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8, (all * 255.0) as u8];
        if ink[i * 4..i * 4 + 4] != new {
            ink[i * 4..i * 4 + 4].copy_from_slice(&new);
            changed = true;
        }
    }
    // (Touching the picture sends it to the graphics card again: only when there is a reason.)
    if !changed {
        return;
    }
    covers.fill(false);
    let across = cloths(lay);
    for (i, _) in ink.iter().skip(3).step_by(4).enumerate().filter(|(_, a)| **a > 0) {
        // (Its edge runs out over the tiles beside it.)
        let (x, y) = (i % wide, i / wide);
        for ty in y.saturating_sub(1)..=(y + 1).min(lay.tall - 1) {
            for tx in x.saturating_sub(1)..=(x + 1).min(wide - 1) {
                covers[ty / CLOTH * across + tx / CLOTH] = true;
            }
        }
    }
    if let Some(mut image) = images.get_mut(&*fog)
        && let Some(data) = &mut image.data
    {
        data.copy_from_slice(ink);
    }
}

/// Shapes of what stands about, one set for each mood.
fn props(easel: &mut Easel) {
    for m in Mood::ALL {
        let l = look(m);
        let mut shape = |p: Prop, f: &dyn Fn(&mut Sculpt)| {
            let mut s = Sculpt::coarse();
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
        drop(shape);
        for sort in 0..LITTERS {
            let mut s = Sculpt::coarse();
            litter(&mut s, m, &l, sort);
            easel.shape(format!("litter{}{sort}", m as u8), s);
        }
        let mut shape = |p: Prop, f: &dyn Fn(&mut Sculpt)| {
            let mut s = Sculpt::coarse();
            f(&mut s);
            easel.shape(format!("{}{}", p.name(), m as u8), s);
        };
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

/// One handful of small things: grass, stones, bones, scrap, by the mood of the place.
fn litter(s: &mut Sculpt, m: Mood, l: &Look, sort: usize) {
    let mut rng = oz_core::rng::Rng::new(m as u64 * 100 + sort as u64 + 5);
    // Somewhere within so many tiles of the middle.
    let mut spots = |n: usize, far: f32| -> Vec<(Vec3, f32)> { (0..n).map(|i| { let (a, k) = (i as f32 * 2.399 + rng.range(-0.4, 0.4), ((i as f32 + 0.5) / n as f32).sqrt()); (v(a.cos(), 0.0, a.sin()) * k * far, rng.unit()) }).collect() };
    // Blades that lean away from each other.
    let tuft = |s: &mut Sculpt, at: Vec3, n: usize, high: f32, c: Vec3| {
        for (i, (_, w)) in around(n).enumerate() {
            let h = high * (0.7 + (i * 5 % 4) as f32 * 0.13);
            s.of(Surface::Foliage).rod(at + w * 0.03, at + w * (0.12 + h * 0.22) + Vec3::Y * h, 0.028, 0.004, c * (0.8 + (i % 3) as f32 * 0.2));
        }
    };
    let stones = |s: &mut Sculpt, all: Vec<(Vec3, f32)>, size: f32, c: Vec3| {
        for (p, k) in all {
            let r = size * (0.5 + k);
            s.of(Surface::Stone).ball(p + Vec3::Y * r * 0.25, v(r, r * 0.65, r * 0.85), c * (0.8 + k * 0.4));
        }
    };
    let rib = |s: &mut Sculpt, at: Vec3, high: f32, c: Vec3| {
        s.of(Surface::Enamel).rod(at + v(-0.5, 0.05, 0.0), at + v(0.5, 0.07, 0.0), 0.045, 0.03, c);
        for i in 0..5 {
            let x = -0.4 + i as f32 * 0.18;
            for z in [-1.0, 1.0] {
                let h = high * (1.0 - (i as f32 - 2.0).abs() * 0.18);
                s.rod(at + v(x, 0.05, 0.0), at + v(x, h * 0.75, z * h * 0.7), 0.025, 0.02, c).rod(at + v(x, h * 0.75, z * h * 0.7), at + v(x, h, z * h * 0.35), 0.02, 0.008, c);
            }
        }
    };
    let bone = v(0.62, 0.56, 0.46);
    let rust = v(0.36, 0.19, 0.11);
    match (m, sort) {
        (Mood::Dusk, 0) => spots(7, 0.95).into_iter().for_each(|(p, k)| tuft(s, p, 6, 0.24 + k * 0.2, v(0.44, 0.34, 0.16))),
        (Mood::Dusk, 1) => {
            spots(5, 0.9).into_iter().for_each(|(p, k)| tuft(s, p, 5, 0.18 + k * 0.14, v(0.3, 0.32, 0.17)));
            for (p, k) in spots(6, 0.8) {
                s.of(Surface::Foliage).rod(p, p + Vec3::Y * (0.2 + k * 0.12), 0.012, 0.01, v(0.2, 0.26, 0.12)).ball(p + Vec3::Y * (0.22 + k * 0.12), v(0.055, 0.04, 0.055), v(0.75, 0.16, 0.1));
            }
        }
        (Mood::Dusk, 2) | (Mood::Ember, 2) => rib(s, Vec3::ZERO, 0.42, if m == Mood::Ember { bone * 0.5 } else { bone }),
        (Mood::Dusk, 3) => {
            // Something with a wheel, long ago.
            s.of(Surface::Corroded).ring(v(0.1, 0.16, 0.0), v(0.35, 1.0, 0.2).normalize(), 0.4, 0.045, rust);
            for (_, w) in around(5) {
                s.rod(v(0.1, 0.16, 0.0), v(0.1, 0.16, 0.0) + (Quat::from_rotation_arc(Vec3::Y, v(0.35, 1.0, 0.2).normalize()) * w) * 0.38, 0.025, 0.02, rust);
            }
            s.block_at(Transform::from_xyz(-0.55, 0.08, 0.35).with_rotation(Quat::from_euler(EulerRot::XYZ, 0.2, 0.7, 0.12)), v(0.5, 0.06, 0.3), rust * 0.8);
        }
        (Mood::Dusk, 4) => {
            // A piece of road nobody uses.
            for (i, (x, z)) in [(-0.5, -0.4), (0.15, -0.45), (-0.4, 0.25), (0.3, 0.2), (0.75, -0.2)].into_iter().enumerate() {
                s.of(Surface::Concrete).block_at(Transform::from_xyz(x, 0.02, z).with_rotation(Quat::from_euler(EulerRot::XYZ, 0.05 * (i as f32 - 2.0), i as f32 * 0.09, 0.03)), v(0.56, 0.09, 0.52), v(0.3, 0.28, 0.27) * (0.85 + (i % 3) as f32 * 0.12));
            }
            tuft(s, v(-0.08, 0.0, -0.08), 6, 0.24, v(0.36, 0.32, 0.16));
        }
        (Mood::Dusk, 5) => {
            for x in [-0.8, 0.0, 0.75] {
                s.of(Surface::Planks).rod(v(x, -0.05, 0.0), v(x + 0.06, 0.55, 0.03), 0.045, 0.04, v(0.22, 0.16, 0.12));
            }
            s.rod(v(-0.85, 0.4, 0.0), v(0.05, 0.36, 0.02), 0.03, 0.03, v(0.26, 0.18, 0.13)).rod(v(-0.02, 0.42, 0.0), v(0.7, 0.08, 0.2), 0.03, 0.03, v(0.24, 0.17, 0.12));
        }
        (Mood::Jungle, 0 | 1) => {
            // Ferns.
            for (p, k) in spots(3 + sort, 0.85) {
                for (_, w) in around(7) {
                    let (mid, end) = (p + w * 0.2 + Vec3::Y * (0.24 + k * 0.1), p + w * (0.42 + k * 0.12) + Vec3::Y * 0.12);
                    s.of(Surface::Foliage).rod(p, mid, 0.03, 0.05, v(0.09, 0.27, 0.12)).rod(mid, end, 0.05, 0.006, v(0.13, 0.36, 0.15));
                }
            }
        }
        (Mood::Jungle, 2 | 3) => {
            for (p, k) in spots(8, 0.85) {
                let h = 0.1 + k * 0.26;
                s.of(Surface::Enamel).rod(p, p + v(0.02, h, 0.0), 0.03, 0.02, v(0.6, 0.62, 0.55));
                let c = if sort == 2 { v(0.2, 0.95, 0.75) } else { v(0.65, 0.35, 1.0) };
                s.of(Surface::Foliage).ball(p + v(0.02, h, 0.0), v(0.09 + k * 0.06, 0.05, 0.09 + k * 0.06), c * 0.4);
                s.glow(1.1).ball(p + v(0.02, h - 0.025, 0.0), v(0.07 + k * 0.05, 0.022, 0.07 + k * 0.05), c);
            }
        }
        (Mood::Jungle, 4) => {
            for i in 0..4 {
                let z = i as f32 * 0.35 - 0.55;
                let mut last = v(-0.95, 0.0, z);
                for j in 1..=6 {
                    let k = j as f32 / 6.0;
                    let next = v(-0.95 + k * 1.9, (k * TAU * 1.5 + i as f32).sin().max(-0.2) * 0.14 + 0.03, z + (k * 5.0 + i as f32 * 2.0).sin() * 0.16);
                    s.of(Surface::Planks).rod(last, next, 0.05, 0.045, v(0.16, 0.13, 0.11));
                    last = next;
                }
            }
        }
        (Mood::Jungle, 5) => {
            for (p, k) in spots(5, 0.8) {
                for (_, w) in around(5) {
                    s.of(Surface::Foliage).ball(p + w * 0.14 + Vec3::Y * (0.07 + k * 0.05), v(0.13, 0.025, 0.13), v(0.1, 0.32, 0.2));
                }
                s.glow(1.3).ball(p + Vec3::Y * (0.16 + k * 0.05), v(0.045, 0.06, 0.045), v(1.0, 0.45, 0.65));
            }
        }
        (Mood::Frost, 0) => {
            for (p, k) in spots(6, 0.8) {
                let h = 0.2 + k * 0.45;
                s.of(Surface::Enamel).gem(p + Vec3::Y * h * 0.4, v(0.1 + k * 0.05, h, 0.1), v(0.45, 0.66, 0.9));
            }
            s.glow(0.7).gem(v(0.1, 0.1, 0.05), v(0.08, 0.3, 0.08), l.glow);
        }
        (Mood::Frost, 1 | 2) => {
            // Stones with snow on them.
            for (p, k) in spots(3, 0.7) {
                let r = 0.09 + k * 0.13;
                s.of(Surface::Stone).ball(p + Vec3::Y * r * 0.2, v(r, r * 0.7, r * 0.85), v(0.2, 0.23, 0.29)).of(Surface::Soil).ball(p + Vec3::Y * r * 0.55, v(r * 0.86, r * 0.45, r * 0.72), v(0.66, 0.72, 0.8));
            }
            spots(4, 0.9).into_iter().for_each(|(p, k)| tuft(s, p, 5, 0.2 + k * 0.14, v(0.5, 0.56, 0.55)));
        }
        (Mood::Frost, 3) => {
            // A pipe that froze and burst.
            s.of(Surface::Grime).rod(v(-0.9, 0.1, -0.1), v(-0.05, 0.13, 0.05), 0.13, 0.13, v(0.26, 0.28, 0.31)).rod(v(0.3, 0.1, 0.12), v(0.95, 0.09, 0.25), 0.13, 0.13, v(0.26, 0.28, 0.31)).rod(v(-0.12, 0.13, 0.04), v(-0.02, 0.13, 0.055), 0.17, 0.17, v(0.32, 0.33, 0.36));
            for (p, k) in spots(4, 0.22) {
                s.of(Surface::Enamel).gem(p + v(0.12, 0.12, 0.08), v(0.1, 0.25 + k * 0.2, 0.1), v(0.5, 0.7, 0.9));
            }
        }
        (Mood::Frost, 4) => {
            stones(s, spots(5, 0.8), 0.22, l.cliff * 1.15);
            for (p, k) in spots(5, 0.8) {
                s.of(Surface::Soil).ball(p + Vec3::Y * (0.13 + k * 0.1), v(0.16, 0.05, 0.14), v(0.78, 0.82, 0.88));
            }
        }
        (Mood::Frost, 5) => rib(s, Vec3::ZERO, 0.5, v(0.68, 0.7, 0.7)),
        (Mood::Ember, 0) => {
            for (p, k) in spots(7, 0.9) {
                let r = 0.09 + k * 0.13;
                s.of(Surface::Stone).ball(p + Vec3::Y * r * 0.3, v(r, r * 0.7, r), v(0.09, 0.075, 0.08));
                if k > 0.5 {
                    s.glow(1.5).ball(p + v(0.02, r * 0.55, 0.05), v(r * 0.45, r * 0.45, r * 0.4), l.glow);
                }
            }
        }
        (Mood::Ember, 1) => {
            for (p, k) in spots(3, 0.7) {
                s.of(Surface::Planks).rod(p - Vec3::Y * 0.05, p + v(0.05, 0.25 + k * 0.35, 0.0), 0.12, 0.06, v(0.06, 0.05, 0.05));
                s.glow(1.4).ball(p + v(0.05, 0.25 + k * 0.35, 0.0), v(0.045, 0.02, 0.045), l.glow);
            }
        }
        (Mood::Ember, 3) => {
            for (p, k) in spots(6, 0.8) {
                s.of(Surface::Enamel).gem(p + Vec3::Y * 0.1, v(0.13, 0.25 + k * 0.4, 0.09), v(0.09, 0.07, 0.1));
            }
        }
        (Mood::Ember, 4) => {
            // Links of something that held something.
            for i in 0..7 {
                let x = i as f32 * 0.26 - 0.8;
                s.of(Surface::Corroded).ring(v(x, 0.09, (x * 3.0).sin() * 0.2), if i % 2 == 0 { v(0.1, 1.0, 0.1) } else { v(0.2, 0.35, 1.0) }.normalize(), 0.14, 0.035, v(0.2, 0.13, 0.1));
            }
        }
        (Mood::Ember, 5) => {
            for (p, k) in spots(3, 0.6) {
                s.of(Surface::Soil).ball(p, v(0.6 + k * 0.3, 0.045 + k * 0.03, 0.42), v(0.17, 0.15, 0.155));
            }
            spots(3, 0.8).into_iter().for_each(|(p, _)| tuft(s, p, 4, 0.2, v(0.12, 0.09, 0.08)));
        }
        _ => {
            stones(s, spots(6, 0.95), 0.12, l.cliff * 1.15);
            spots(2, 0.9).into_iter().for_each(|(p, _)| tuft(s, p, 5, 0.2, l.moss * 1.3));
        }
    }
}

/// Seconds from one flight of birds to the next, and how long one takes to cross.
const FLOCK_EVERY: f32 = 23.0;
const FLOCK_CROSSES: f32 = 9.0;

/// Birds, bats, or whatever it is that flies there: a loose wedge of them, now and then.
fn flock(easel: &mut Easel, mood: Mood, focus: Vec2, reach: f32, clock: f32) {
    let (no, into) = ((clock / FLOCK_EVERY).floor(), clock % FLOCK_EVERY / FLOCK_CROSSES);
    if into >= 1.0 {
        return;
    }
    let way = Vec2::from_angle(no * 2.4 + 0.5);
    let mid = focus + way * (into - 0.5) * reach * 2.4 + way.perp() * (no * 1.7).sin() * reach * 0.3;
    let c = match mood { Mood::Jungle => v(0.1, 0.4, 0.4), Mood::Frost => v(0.75, 0.78, 0.82), _ => v(0.05, 0.04, 0.05) };
    let turn = Quat::from_rotation_y((-way.x).atan2(-way.y));
    for i in 0..7 {
        let (rank, side) = ((i + 1) / 2, if i % 2 == 0 { 1.0 } else { -1.0 });
        let p = mid - way * rank as f32 * 0.9 + way.perp() * side * rank as f32 * 0.75;
        let at = v(p.x, 6.2 + (clock * 1.3 + i as f32).sin() * 0.25, p.y);
        let beat = (clock * 9.0 + i as f32 * 1.3).sin() * 0.7;
        for s in [-1.0, 1.0] {
            let wing = turn * Quat::from_rotation_z(s * beat);
            easel.put_light("ball", Transform::from_translation(at + wing * v(s * 0.17, 0.0, 0.0)).with_rotation(wing).with_scale(v(0.19, 0.012, 0.075)), Paint::Tint(c));
        }
    }
}

impl Stage {
    /// How much lies about, by the QUALITY of the settings: none, half, or all of it.
    pub fn clear_up(&mut self, quality: usize) {
        self.every = match quality {
            0 => 0,
            1 => 2,
            _ => 1,
        };
    }
}

/// Each frame: props in sight, light out of the fault, and what drifts in the air.
pub fn dress(stage: &mut Stage, easel: &mut Easel, sparks: &mut Sparks, w: Option<&Battle>, focus: Vec2, reach: f32, dt: f32) {
    let Some(land) = stage.land.clone() else { return };
    let l = look(land.mood);
    stage.clock += dt;
    for (i, (p, at)) in land.props.iter().enumerate() {
        let mid = if p.size() == 2 { Vec2::new(at.0 as f32 + 1.0, at.1 as f32 + 1.0) } else { middle(*at) };
        if mid.distance_squared(focus) > reach * reach || !easel.seen(stage.at(mid), 4.0) {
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
    // Small things, but for where a house stands on them.
    let houses: Vec<(Vec2, f32)> = w.map_or(Vec::new(), |w| w.bodies.iter().filter(|b| b.solid() && b.alive()).map(|b| (b.at, b.size() as f32 * 0.5 + 0.9)).collect());
    for g in stage.litter.iter().step_by(stage.every.max(1)).filter(|g| stage.every > 0 && g.at.distance_squared(focus) < reach * reach) {
        if !easel.seen(stage.at(g.at), 1.2) {
            continue;
        }
        let lit = 1.0 - stage.dark(g.at) * 0.95;
        if houses.iter().any(|(at, r)| at.distance_squared(g.at) < r * r) {
            continue;
        }
        easel.put_light(&format!("litter{}{}", land.mood as u8, g.sort), Transform::from_translation(stage.at(g.at)).with_rotation(Quat::from_rotation_y(g.turn)).with_scale(Vec3::splat(g.size)), Paint::Tint(Vec3::splat((lit * 6.0).round() / 6.0)));
    }
    flock(easel, land.mood, focus, reach, stage.clock);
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
