//! What grows and stands about in the open country of the great battlefields, so that there is
//! always something ahead: woods with thick edges, fields with hedges round them, power lines
//! along the roads and small sights to come upon. And, for all battlefields, what grows
//! underfoot ([`World::undergrowth`]), which is worked out only where somebody is.

use super::{super::{Ground, Lane, land, smooth}, Design, Floor, design, ground};
use crate::worldgen::yards::Built;
use crate::{
    collide::{Aabb, turned},
    lighting::Flicker,
    model::{Paint, Shape},
    noise,
    rng::Rng,
    spread,
    worldgen::{Block, Layout, MapLight, Prop, PropKind, World},
};
use glam::{Quat, Vec2, Vec3};
use std::{collections::HashMap, f32::consts::TAU};

/// What stands already, by squares of [`TAKEN`] metres: where, and how much room it takes.
pub(super) type Taken = HashMap<(i32, i32), Vec<(Vec2, f32)>>;
const TAKEN: f32 = 8.0;

fn free(taken: &Taken, p: Vec2, r: f32) -> bool {
    let k = ((p.x / TAKEN).floor() as i32, (p.y / TAKEN).floor() as i32);
    !(-1..=1).any(|z| (-1..=1).any(|x| taken.get(&(k.0 + x, k.1 + z)).is_some_and(|all| all.iter().any(|(q, s)| q.distance(p) < r + s))))
}

/// Random numbers of its own for a square of the map.
pub(in crate::worldgen) fn dice(seed: u64, x: i32, z: i32) -> Rng {
    Rng::new(seed ^ (x as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (z as i64 as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f))
}

/// How thick the woods of a map stand at a spot.
pub(super) fn woods(d: &'static Design) -> Box<dyn Fn(Vec2) -> f32 + Send + Sync> {
    // (The noise is somewhere about zero, seldom past a half.)
    let least = 0.26 - 0.85 * d.woods;
    let grain = if d.scale.battle { 0.0062 } else { 0.017 };
    Box::new(move |p| {
        if (d.open)(p) {
            return 0.0;
        }
        let n = noise::fbm(d.seed ^ 0x77, p.x * grain, p.y * grain, 3) + 0.35 * noise::fbm(d.seed ^ 0x78, p.x * 0.03, p.y * 0.03, 2);
        smooth((n - least) / 0.22)
    })
}

/// What is grown in a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::worldgen) enum Crop {
    Wheat,
    Maize,
    Beet,
    Lavender,
    Fallow,
}

impl Crop {
    /// The colour of such a field from afar.
    pub(in crate::worldgen) fn soil(self) -> Vec3 {
        let [r, g, b] = match self {
            Crop::Wheat => [0.76, 0.62, 0.29],
            Crop::Maize => [0.40, 0.48, 0.20],
            Crop::Beet => [0.31, 0.42, 0.20],
            Crop::Lavender => [0.47, 0.38, 0.56],
            Crop::Fallow => [0.44, 0.33, 0.23],
        };
        Vec3::new(r, g, b)
    }
}

/// A field: what is in it, how far a spot is from its edge, and which way it is ploughed.
#[derive(Clone, Copy, Debug)]
pub(in crate::worldgen) struct Plot {
    pub crop: Crop,
    pub edge: f32,
    pub along: Vec2,
}

/// The fields round the towns: every shape but square, as they were divided up over the years.
pub(super) fn plots(d: &'static Design) -> Box<dyn Fn(Vec2) -> Option<Plot> + Send + Sync> {
    // About how far it is across a field.
    let across = if d.scale.battle { 74.0 } else { 27.0 };
    if d.farms <= 0.0 {
        return Box::new(|_| None);
    }
    let towns: Vec<(Vec2, f32)> = d.towns.iter().filter_map(|t| d.places.iter().find(|p| p.key == t.key).map(|p| (Vec2::new(p.at.0, p.at.1), t.reach))).collect();
    let middle = move |x: i32, z: i32| (Vec2::new(x as f32, z as f32) + Vec2::new(noise::value(d.seed ^ 0xfa, x as f32 * 7.3, z as f32 * 5.1), noise::value(d.seed ^ 0xfb, x as f32 * 4.7, z as f32 * 8.9)) * 0.45) * across;
    let farmed = move |c: Vec2| {
        let steep = ((d.relief)(c + Vec2::X * 24.0) - (d.relief)(c - Vec2::X * 24.0)).abs().max(((d.relief)(c + Vec2::Y * 24.0) - (d.relief)(c - Vec2::Y * 24.0)).abs());
        steep < 5.5 && (d.shore)(c) > d.scale.house_shore.0 * 2.9 && towns.iter().any(|(at, reach)| at.distance(c) > reach * 0.75 && at.distance(c) < reach + d.farms)
    };
    // (Worked out once: a field is asked about for every square metre of it.)
    let far = (d.scale.half_extent / across) as i32 + 2;
    let side = 2 * far + 1;
    let cells: Vec<(Vec2, Option<Crop>)> = (0..side * side)
        .map(|i| {
            let (x, z) = (i % side - far, i / side - far);
            let c = middle(x, z);
            let crop = [Crop::Wheat, Crop::Fallow, Crop::Maize, Crop::Wheat, Crop::Beet, Crop::Lavender][dice(d.seed ^ 0xfc, x, z).below(6)];
            // (Not every one of them: copses and meadows lie between.)
            (c, (farmed(c) && dice(d.seed ^ 0xfe, x, z).chance(0.55)).then_some(crop))
        })
        .collect();
    Box::new(move |p| {
        let (x, z) = ((p.x / across).round() as i32, (p.y / across).round() as i32);
        let mut near = [(f32::MAX, Vec2::ZERO, None); 2];
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (x, z) = (x + dx + far, z + dz + far);
                let Some((c, crop)) = (x >= 0 && z >= 0 && x < side && z < side).then(|| cells[(z * side + x) as usize]) else { continue };
                let gap = c.distance(p);
                if gap < near[0].0 {
                    near = [(gap, c, crop), near[0]];
                } else if gap < near[1].0 {
                    near[1] = (gap, c, crop);
                }
            }
        }
        let crop = near[0].2?;
        let toward = near[1].1 - near[0].1;
        // The hedge runs half way between the two.
        let edge = ((near[0].1 + near[1].1) * 0.5 - p).dot(toward.normalize_or(Vec2::X));
        let turn = noise::value(d.seed ^ 0xfd, near[0].1.x, near[0].1.y) * std::f32::consts::PI;
        Some(Plot { crop, edge, along: Vec2::from_angle(turn) })
    })
}

/// Something small to come upon in the open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::worldgen::battlefield) enum Sight {
    /// A tent by a fire, logs to sit on.
    Camp,
    /// A stack of felled trees, and the stumps they came from.
    Logs,
    /// Stones piled up to show the way.
    Cairn,
    /// What is left of a house: corners of wall, grown over.
    Ruin,
    /// Stores left behind under a net.
    Crates,
    /// A raised hide on legs, with a ladder.
    Hide,
    /// A sledge with its load.
    Sled,
    /// The bones of something very big.
    Bones,
    /// A well with a roof over it.
    Well,
    /// A natural arch of rock.
    Arch,
    /// A small shrine with a lamp in it.
    Shrine,
    /// A crack in the ground with fire in it.
    Vent,
    /// Six-sided pillars of cooled lava.
    Columns,
    /// A boat pulled up out of the way.
    Boat,
    /// A great stone head.
    Idol,
    /// A walled vegetable garden with a scarecrow.
    Garden,
    /// Bales and a cart.
    Hay,
    /// Deck chairs under parasols, nobody in them.
    Loungers,
    /// Cars left in a line, grown over.
    Cars,
    /// Mushrooms in a ring, and light enough to read by.
    Caps,
}

impl World {
    /// Woods, copses, hedges and single trees over all of the map. `taken` is what stands already.
    pub(super) fn grow(&mut self, d: &'static Design, taken: &Taken) {
        /// One tree at most to a square this wide; one shrub to a square of the second.
        const TREE: f32 = 6.0;
        const SHRUB: f32 = 5.0;
        // Room a tree needs beside a road, for what drives there.
        let verge = if d.scale.battle { 3.2 } else { 1.3 };
        let g = ground(self.recipe.layout);
        let half = d.scale.half_extent * 0.93;
        let w = &*self;
        let steep = |p: Vec2| {
            let e = 2.0;
            Vec3::new(w.height(p.x - e, p.y) - w.height(p.x + e, p.y), 2.0 * e, w.height(p.x, p.y - e) - w.height(p.x, p.y + e)).normalize().y
        };
        let rows = (2.0 * half / TREE) as usize;
        let trees = spread::spread(rows, |z| {
            let mut row = Vec::new();
            for x in 0..rows {
                let mut rng = dice(d.seed ^ 0x7ee, x as i32, z as i32);
                let p = Vec2::new(x as f32 + rng.range(0.12, 0.88), z as f32 + rng.range(0.12, 0.88)) * TREE - half;
                let thick = (g.wood)(p) * (1.0 - 0.4 * (g.front)(p));
                let field = (g.plot)(p);
                // A tree here and there in the open and in the hedges too.
                let chance = match field {
                    Some(plot) if plot.edge > 3.0 => 0.0,
                    Some(_) => 0.3,
                    None => (0.8 * thick).max(0.02 + 0.06 * d.woods),
                };
                if !rng.chance(chance) || (d.open)(p) || !w.untouched(g, p, verge) || steep(p) < 0.76 || !free(taken, p, 1.5) {
                    continue;
                }
                let (green, r) = (&d.green, rng.unit());
                let deep = 0.8 + 0.35 * thick;
                let (kind, size) = if r < green.dead {
                    (PropKind::Bare, rng.range(3.0, 7.0))
                } else if r < green.dead + green.cactus {
                    (PropKind::Crate, 0.0)
                } else if r > 1.0 - green.caps {
                    (PropKind::Mushroom, rng.range(3.2, 9.5) * deep * if rng.chance(0.12) { 1.6 } else { 1.0 })
                } else if r < green.dead + green.cactus + green.palms {
                    (PropKind::Palm, rng.range(4.4, 8.2))
                } else if r < green.dead + green.cactus + green.palms + green.pines {
                    (PropKind::Pine, rng.range(7.0, 14.0) * deep)
                } else {
                    (PropKind::Tree, rng.range(4.8, 8.6) * deep)
                };
                row.push(Prop { kind, pos: w.at(p) - Vec3::Y * 0.1, yaw: rng.range(0.0, TAU), scale: size });
            }
            row
        });
        let rows = (2.0 * half / SHRUB) as usize;
        let shrubs = spread::spread(rows, |z| {
            let mut row = Vec::new();
            for x in 0..rows {
                let mut rng = dice(d.seed ^ 0x5b0, x as i32, z as i32);
                let mut p = Vec2::new(x as f32 + rng.unit(), z as f32 + rng.unit()) * SHRUB - half;
                let thick = (g.wood)(p);
                // Thickest where a wood begins, and along the hedges.
                let mut chance = 0.02 + 0.16 * d.woods + 0.55 * d.woods * (thick * (1.0 - thick) * 4.0) + 0.12 * d.woods * thick;
                if let Some(plot) = (g.plot)(p) {
                    chance = if plot.edge < SHRUB * 0.6 { 0.95 } else { 0.0 };
                    // (Drawn in to the line.)
                    if chance > 0.0 {
                        let e = 0.4;
                        let of = |q: Vec2| (g.plot)(q).map_or(0.0, |plot| plot.edge);
                        let out = Vec2::new(of(p - Vec2::X * e) - of(p + Vec2::X * e), of(p - Vec2::Y * e) - of(p + Vec2::Y * e)).normalize_or_zero();
                        p += out * (plot.edge - 0.7).max(0.0);
                    }
                }
                if !rng.chance(chance) || (d.open)(p) || !w.untouched(g, p, 1.2) || steep(p) < 0.72 || !free(taken, p, 1.0) {
                    continue;
                }
                row.push(Prop { kind: PropKind::Bush, pos: w.at(p) - Vec3::Y * 0.05, yaw: rng.range(0.0, TAU), scale: rng.range(0.8, 1.7) });
            }
            row
        });
        let mut spines = Vec::new();
        for prop in trees.into_iter().chain(shrubs).flatten() {
            if prop.kind == PropKind::Crate { spines.push(prop.pos) } else { self.props.push(prop) }
        }
        let mut rng = Rng::new(d.seed ^ 0xcac);
        for at in spines {
            self.cactus(&mut rng, Vec2::new(at.x, at.z));
        }
    }

    /// Power lines along the great roads, and something to come upon every so often.
    pub(super) fn wayside(&mut self, rng: &mut Rng, d: &'static Design) {
        /// How much room each needs.
        const ROOM: f32 = 7.5;
        let every = d.scale.sights;
        let g = ground(self.recipe.layout);
        self.power_lines(&g.lanes);
        let far = (d.scale.half_extent * 0.9 / every) as i32;
        let mut last = 0;
        for z in -far..=far {
            for x in -far..=far {
                let mut dice = dice(d.seed ^ 0x516, x, z);
                // Several tries: most of the map has something in it.
                let spot = (0..6).map(|_| Vec2::new(x as f32 + dice.range(-0.5, 0.5), z as f32 + dice.range(-0.5, 0.5)) * every).find(|p| {
                    let (lo, hi) = (0..8).map(|k| *p + Vec2::from_angle(k as f32 * TAU / 8.0) * ROOM * 0.7).map(|q| self.height(q.x, q.y)).fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
                    hi - lo < 2.0 && !(d.open)(*p) && self.untouched(g, *p, ROOM) && (g.plot)(*p).is_none_or(|plot| plot.edge < 6.0)
                });
                let Some(p) = spot else { continue };
                last = (last + 1 + rng.below(d.sights.len() - 1)) % d.sights.len();
                let sight = d.sights[last];
                // Room for it.
                self.props.retain(|prop| Vec2::new(prop.pos.x, prop.pos.z).distance(p) > ROOM * 0.75 || !matches!(prop.kind, PropKind::Tree | PropKind::Pine | PropKind::Palm | PropKind::Bare | PropKind::Mushroom | PropKind::Bush | PropKind::Rock));
                self.sight(sight, p, dice.range(0.0, TAU), &mut dice);
            }
        }
    }

    /// Poles beside the roads, and the wires from each to the next.
    fn power_lines(&mut self, lanes: &[Lane]) {
        const APART: f32 = 34.0;
        const TALL: f32 = 7.4;
        let g = ground(self.recipe.layout);
        for lane in lanes.iter().filter(|l| l.width >= 6.0) {
            let (mut along, mut last) = (APART, None::<(Vec3, Vec2)>);
            for w in lane.line.windows(2) {
                along += w[0].distance(w[1]);
                if along < APART {
                    continue;
                }
                let way = (w[1] - w[0]).normalize_or(Vec2::X);
                let p = w[0] + way.perp() * (lane.width * 0.5 + 2.6);
                along = 0.0;
                if !self.untouched(g, p, 0.5) {
                    last = None;
                    continue;
                }
                let (foot, yaw) = (self.at(p) - Vec3::Y * 0.3, f32::atan2(-way.x, -way.y));
                self.beam(foot, yaw, Vec3::new(0.0, TALL * 0.5, 0.0), Vec3::new(0.13, TALL * 0.5, 0.13), Paint::Wood);
                let arm = turned(Vec2::X, yaw);
                self.trim_part(Shape::Cube, Paint::Wood, foot + Vec3::Y * (TALL - 0.5), Vec3::new(2.2, 0.16, 0.16), Quat::from_rotation_y(yaw));
                if let Some((from, was)) = last {
                    for s in [-0.95, 0.95] {
                        let (a, b) = (from + Vec3::new(was.x, 0.0, was.y) * s, foot + Vec3::Y * (TALL - 0.4) + Vec3::new(arm.x, 0.0, arm.y) * s);
                        // (Sagging in the middle.)
                        let middle = (a + b) * 0.5 - Vec3::Y * 0.7;
                        self.trim_rod(a, middle, 0.025, Paint::Dark);
                        self.trim_rod(middle, b, 0.025, Paint::Dark);
                    }
                }
                last = Some((foot + Vec3::Y * (TALL - 0.4), arm));
            }
        }
    }

    /// A solid box of something that stands at `foot`, turned by `yaw`.
    fn beam(&mut self, foot: Vec3, yaw: f32, middle: Vec3, half: Vec3, paint: Paint) {
        let across = turned(Vec2::new(middle.x, middle.z), yaw);
        self.solid(Aabb::new(foot + Vec3::new(across.x, middle.y, across.y), half).turned(yaw), paint);
    }

    /// The same, only to look at.
    fn stick(&mut self, foot: Vec3, yaw: f32, a: Vec3, b: Vec3, thick: f32, paint: Paint) {
        let turn = Quat::from_rotation_y(yaw);
        self.trim_rod(foot + turn * a, foot + turn * b, thick, paint);
    }

    pub(in super::super) fn sight(&mut self, sight: Sight, p: Vec2, yaw: f32, rng: &mut Rng) {
        let floor = self.recipe.layout.floor();
        let stone = match self.recipe.layout.stone() {
            Paint::Rock => Paint::Cobble,
            other => other,
        };
        let at = |w: &World, x: f32, z: f32| {
            let q = p + turned(Vec2::new(x, z), yaw);
            Vec3::new(q.x, w.height(q.x, q.y), q.y)
        };
        let foot = at(self, 0.0, 0.0);
        let turn = Quat::from_rotation_y(yaw);
        match sight {
            Sight::Camp => {
                let c = at(self, -2.6, 0.4);
                let cloth = *rng_pick(rng.unit(), &[Paint::Olive, Paint::Tan, Paint::Teal, Paint::Canvas]);
                for s in [-1.0, 1.0f32] {
                    self.trim_part(Shape::Cube, cloth, c + turn * Vec3::new(s * 0.72, 0.85, 0.0), Vec3::new(0.07, 2.25, 3.0), turn * Quat::from_rotation_z(s * 0.7));
                }
                self.blocks.push(Block { aabb: Aabb::new(c + Vec3::Y * 0.6, Vec3::new(0.8, 0.8, 1.4)).turned(yaw), paint: cloth, solid: true, hidden: true });
                let fire = at(self, 1.4, 0.0);
                for k in 0..7 {
                    let a = Vec2::from_angle(k as f32 * TAU / 7.0) * 0.62;
                    self.trim_part(Shape::Shard, stone, fire + Vec3::new(a.x, 0.08, a.y), Vec3::new(0.2, 0.16, 0.2), Quat::from_rotation_y(k as f32));
                }
                self.stick(fire, yaw, Vec3::new(-0.4, 0.06, -0.2), Vec3::new(0.35, 0.2, 0.25), 0.08, Paint::Burnt);
                self.stick(fire, yaw + 1.7, Vec3::new(-0.4, 0.06, -0.1), Vec3::new(0.35, 0.22, 0.15), 0.08, Paint::Burnt);
                self.trim_part(Shape::Shard, Paint::Ember, fire + Vec3::Y * 0.18, Vec3::new(0.22, 0.3, 0.22), turn);
                self.lights.push(MapLight { at: fire + Vec3::Y * 0.9, paint: Paint::Ember, intensity: 60_000.0, range: 12.0, flicker: Flicker::Fire, ..Default::default() });
                for (x, z, t) in [(1.4, 1.9, 0.0), (3.2, -0.3, 1.5)] {
                    let q = at(self, x, z);
                    self.beam(q, yaw + t, Vec3::Y * 0.18, Vec3::new(0.95, 0.24, 0.22), Paint::Logs);
                }
            }
            Sight::Logs => {
                for (row, n) in [(0, 4), (1, 3), (2, 2)] {
                    for k in 0..n {
                        let x = (k as f32 - (n - 1) as f32 * 0.5) * 0.62;
                        self.stick(foot, yaw, Vec3::new(x, 0.3 + row as f32 * 0.52, -2.4), Vec3::new(x, 0.3 + row as f32 * 0.52, 2.4 + 0.2 * (k % 2) as f32), 0.31, Paint::Wood);
                    }
                }
                self.blocks.push(Block { aabb: Aabb::new(foot + Vec3::Y * 0.7, Vec3::new(1.15, 0.85, 2.4)).turned(yaw), paint: Paint::Wood, solid: true, hidden: true });
                for _ in 0..6 {
                    let q = p + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(3.2, 6.5);
                    let y = self.height(q.x, q.y);
                    self.lathe(q, &[(0.42, y - 0.1), (0.3, y + 0.14), (0.27, y + 0.42), (0.0, y + 0.43)], Paint::Wood, 8);
                }
            }
            Sight::Cairn => {
                let mut y = foot.y - 0.1;
                for k in 0..7 {
                    let r = 0.85 - 0.1 * k as f32;
                    self.trim_part(Shape::Shard, stone, Vec3::new(foot.x, y + 0.16, foot.z), Vec3::new(r, 0.24, r * 0.9), Quat::from_rotation_y(k as f32 * 1.3));
                    y += 0.31;
                }
                self.blocks.push(Block { aabb: Aabb::new(foot + Vec3::Y * 0.7, Vec3::new(0.55, 0.8, 0.55)), paint: stone, solid: true, hidden: true });
                self.scree(p, 2.6, 7, stone);
            }
            Sight::Ruin => {
                let half = Vec2::new(rng.range(2.8, 4.4), rng.range(2.4, 3.6));
                let wall = design(self.recipe.layout).map_or(Paint::Cobble, |d| d.look.wall);
                for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
                    // Each corner fallen in its own way, stepping down along both walls.
                    let tall = rng.range(0.9, 3.0);
                    let c = at(self, half.x * x, half.y * z) - Vec3::Y * 0.4;
                    for k in 0..3 {
                        let h = tall * (1.0 - 0.3 * k as f32) * 0.5 + 0.2;
                        self.beam(c, yaw, Vec3::new(-x * (0.45 + 0.9 * k as f32), h, 0.0), Vec3::new(0.45, h, 0.21), wall);
                        if k > 0 {
                            self.beam(c, yaw, Vec3::new(0.0, h * 0.9, -z * (0.21 + 0.9 * k as f32 - 0.45)), Vec3::new(0.21, h * 0.9, 0.45), wall);
                        }
                    }
                }
                self.scree(p, half.x + 1.0, 12, wall);
                for _ in 0..3 {
                    let q = p + turned(Vec2::new(rng.range(-0.8, 0.8) * half.x, rng.range(-0.8, 0.8) * half.y), yaw);
                    if floor != Floor::Ash {
                        self.props.push(Prop { kind: PropKind::Bush, pos: self.at(q), yaw: rng.range(0.0, TAU), scale: rng.range(0.7, 1.2) });
                    }
                }
            }
            Sight::Crates => {
                for (x, z, y, t) in [(-1.0, 0.0, 0.0, 0.1), (0.3, 0.5, 0.0, -0.2), (-0.4, 0.2, 1.1, 0.3), (1.7, -0.8, 0.0, 0.5), (0.2, -1.6, 0.0, 0.0)] {
                    let q = at(self, x, z);
                    self.beam(q, yaw + t, Vec3::Y * (y + 0.5), Vec3::new(0.58, 0.55, 0.55), Paint::Planks);
                }
                self.trim_part(Shape::Shard, Paint::Olive, foot + turn * Vec3::new(-0.3, 1.6, 0.2), Vec3::new(1.5, 0.8, 1.2), turn);
                for k in 0..3 {
                    let q = p + turned(Vec2::new(2.6 + 0.5 * k as f32, 0.9 - 0.7 * k as f32), yaw);
                    let y = self.height(q.x, q.y);
                    self.round_core(q, 0.3, y - 0.05, y + 0.88, Paint::Olive);
                    self.round(q, 0.3, y - 0.05, y + 0.88, Paint::Olive, 12);
                }
            }
            Sight::Hide => {
                for (x, z) in [(-1.1, -1.0), (1.1, -1.0), (1.1, 1.0), (-1.1, 1.0)] {
                    let q = at(self, x, z);
                    // (From under the ground there up to the roof.)
                    let (low, high) = (-0.5, foot.y - q.y + 3.95);
                    self.beam(q, yaw, Vec3::Y * (low + high) * 0.5, Vec3::new(0.09, (high - low) * 0.5, 0.09), Paint::Wood);
                }
                self.beam(foot, yaw, Vec3::Y * 2.0, Vec3::new(1.3, 0.09, 1.2), Paint::Planks);
                for (x, z, hx, hz) in [(-1.25, 0.0, 0.06, 1.2), (1.25, 0.0, 0.06, 1.2), (0.0, -1.15, 1.3, 0.06)] {
                    self.beam(foot, yaw, Vec3::new(x, 2.6, z), Vec3::new(hx, 0.52, hz), Paint::Planks);
                }
                self.beam(foot, yaw, Vec3::Y * 4.0, Vec3::new(1.55, 0.09, 1.45), if floor == Floor::Jungle { Paint::Thatch } else { Paint::Planks });
                // Steps up the open side.
                for k in 0..6 {
                    self.beam(foot, yaw, Vec3::new(0.0, 0.17 + 0.17 * k as f32, 3.1 - 0.33 * k as f32), Vec3::new(0.45, 0.17 + 0.17 * k as f32 + 0.2, 0.17), Paint::Wood);
                }
            }
            Sight::Sled => {
                for s in [-0.5, 0.5] {
                    self.stick(foot, yaw, Vec3::new(s, 0.12, -1.6), Vec3::new(s, 0.12, 1.2), 0.05, Paint::Wood);
                    self.stick(foot, yaw, Vec3::new(s, 0.12, -1.6), Vec3::new(s, 0.7, -2.0), 0.05, Paint::Wood);
                }
                self.beam(foot, yaw, Vec3::Y * 0.4, Vec3::new(0.6, 0.08, 1.35), Paint::Planks);
                self.beam(foot, yaw, Vec3::new(0.0, 0.85, 0.3), Vec3::new(0.5, 0.38, 0.8), Paint::Canvas);
                for (x, h) in [(1.6, 1.7), (1.8, 1.6)] {
                    self.stick(foot, yaw, Vec3::new(x, 0.0, 0.0), Vec3::new(x + 0.1, h, 0.1), 0.03, Paint::Coral);
                }
            }
            Sight::Bones => {
                for k in 0..7 {
                    let z = k as f32 * 0.95 - 3.0;
                    let r = 1.9 - 0.16 * (k as f32 - 2.0).powi(2) * 0.5;
                    for s in [-1.0, 1.0f32] {
                        let q = at(self, 0.0, z);
                        let mut from = Vec3::new(s * r, -0.1, 0.0);
                        for (x, y) in [(1.05, 1.0), (0.8, 1.8), (0.25, 2.25)] {
                            let to = Vec3::new(s * r * x, y * r / 1.8, 0.1);
                            self.stick(q, yaw, from, to, 0.12, Paint::Bone);
                            from = to;
                        }
                    }
                }
                self.stick(foot, yaw, Vec3::new(0.0, 2.3, -3.0), Vec3::new(0.0, 1.5, 3.4), 0.17, Paint::Bone);
                let skull = at(self, 0.3, -4.6);
                self.beam(skull, yaw + 0.3, Vec3::Y * 0.55, Vec3::new(0.7, 0.6, 0.9), Paint::Bone);
                for s in [-0.36, 0.36] {
                    self.trim_part(Shape::Shard, Paint::Dark, skull + Quat::from_rotation_y(yaw + 0.3) * Vec3::new(s, 0.75, -0.86), Vec3::new(0.17, 0.2, 0.12), turn);
                }
            }
            Sight::Well => {
                let y = foot.y;
                self.lathe(p, &[(1.0, y - 0.3), (1.0, y + 0.85), (0.74, y + 0.85), (0.74, y + 0.3)], stone, 14);
                self.trim_part(Shape::Cylinder, Paint::Dark, foot + Vec3::Y * 0.4, Vec3::new(1.5, 0.05, 1.5), turn);
                self.blocks.push(Block { aabb: Aabb::new(foot + Vec3::Y * 0.3, Vec3::new(0.85, 0.55, 0.85)), paint: stone, solid: true, hidden: true });
                for s in [-1.0, 1.0] {
                    self.beam(foot, yaw, Vec3::new(s, 1.25, 0.0), Vec3::new(0.08, 1.25, 0.08), Paint::Wood);
                    self.trim_part(Shape::Cube, Paint::Thatch, foot + turn * Vec3::new(0.0, 2.6, s * 0.5), Vec3::new(2.7, 0.12, 1.3), turn * Quat::from_rotation_x(s * 0.6));
                }
                self.stick(foot, yaw, Vec3::new(-1.0, 1.9, 0.0), Vec3::new(1.2, 1.9, 0.0), 0.07, Paint::Wood);
                self.stick(foot, yaw, Vec3::new(0.0, 1.9, 0.0), Vec3::new(0.0, 1.05, 0.0), 0.02, Paint::Bone);
            }
            Sight::Arch => {
                for (x, h) in [(-2.7, 2.9), (2.7, 2.5)] {
                    let c = at(self, x, 0.0) - Vec3::Y * 0.4;
                    self.beam(c, yaw + 0.1 * x, Vec3::Y * h * 0.5, Vec3::new(0.95, h * 0.5 + 0.3, 1.0), stone);
                    self.beam(c, yaw - 0.2, Vec3::new(-x.signum() * 0.5, h + 0.1, 0.0), Vec3::new(1.05, 0.5, 0.85), stone);
                }
                self.beam(foot, yaw, Vec3::Y * 3.35, Vec3::new(2.3, 0.45, 0.7), stone);
                self.beam(foot, yaw + 0.05, Vec3::new(0.3, 3.95, 0.0), Vec3::new(1.5, 0.3, 0.6), stone);
                self.scree(p, 4.4, 9, stone);
            }
            Sight::Shrine => {
                self.beam(foot, yaw, Vec3::Y * 0.2, Vec3::new(1.1, 0.4, 0.9), stone);
                self.beam(foot, yaw, Vec3::new(0.0, 1.2, 0.35), Vec3::new(0.75, 0.62, 0.2), Paint::Marble);
                for s in [-0.65, 0.65] {
                    self.beam(foot, yaw, Vec3::new(s, 1.2, -0.2), Vec3::new(0.12, 0.62, 0.36), Paint::Marble);
                    self.trim_part(Shape::Cube, Paint::Rust, foot + turn * Vec3::new(s * 0.75, 2.15, 0.0), Vec3::new(1.2, 0.1, 1.3), turn * Quat::from_rotation_z(-s.signum() * 0.6));
                }
                self.trim_part(Shape::Shard, Paint::Glow, foot + turn * Vec3::new(0.0, 0.95, -0.05), Vec3::new(0.1, 0.16, 0.1), turn);
                self.lights.push(MapLight { at: foot + turn * Vec3::new(0.0, 1.2, -0.7), paint: Paint::Mustard, intensity: 22_000.0, range: 7.0, flicker: Flicker::Fire, ..Default::default() });
            }
            Sight::Vent => {
                for k in 0..9 {
                    let a = k as f32 * TAU / 9.0 + rng.range(-0.2, 0.2);
                    let r = rng.range(1.5, 2.1);
                    let h = rng.range(0.5, 1.3);
                    let q = at(self, a.cos() * r, a.sin() * r) - Vec3::Y * 0.2;
                    self.trim_part(Shape::Shard, Paint::Basalt, q + Vec3::Y * h * 0.35, Vec3::new(0.65, h, 0.55), Quat::from_rotation_y(a));
                }
                self.trim_part(Shape::Shard, Paint::Ember, foot + Vec3::Y * 0.05, Vec3::new(1.35, 0.24, 1.35), turn);
                self.trim_part(Shape::Shard, Paint::Glow, foot + Vec3::Y * 0.12, Vec3::new(0.7, 0.24, 0.6), turn);
                self.blocks.push(Block { aabb: Aabb::new(foot + Vec3::Y * 0.2, Vec3::new(1.5, 0.6, 1.5)), paint: Paint::Basalt, solid: true, hidden: true });
                self.lights.push(MapLight { at: foot + Vec3::Y * 1.6, paint: Paint::Ember, intensity: 180_000.0, range: 20.0, flicker: Flicker::Fire, ..Default::default() });
            }
            Sight::Columns => {
                for x in -3..=3i32 {
                    for z in -2..=2i32 {
                        let out = (x as f32).abs() * 0.6 + (z as f32).abs() * 0.8;
                        let h = (3.6 - out * rng.range(0.7, 1.3)).max(0.4);
                        let q = at(self, (x as f32 + 0.5 * (z & 1) as f32) * 0.92, z as f32 * 0.8);
                        let c = Vec2::new(q.x, q.z);
                        self.lathe(c, &[(0.53, q.y - 0.3), (0.53, q.y + h), (0.0, q.y + h + 0.03)], Paint::Basalt, 6);
                        self.blocks.push(Block { aabb: Aabb::new(q + Vec3::Y * (h * 0.5 - 0.1), Vec3::new(0.42, h * 0.5 + 0.1, 0.42)), paint: Paint::Basalt, solid: true, hidden: true });
                    }
                }
            }
            Sight::Boat => {
                let paint = *rng_pick(rng.unit(), &[Paint::Teal, Paint::Coral, Paint::Mustard, Paint::Cream]);
                // (Its keel is in the sand, and on a slope its low side is.)
                let low = [(-0.6, -1.9), (0.6, -1.9), (-0.6, 1.9), (0.6, 1.9)].map(|(x, z)| at(self, x, z).y).into_iter().fold(f32::MAX, f32::min);
                let foot = foot.with_y(foot.y.min(low + 0.9));
                self.beam(foot, yaw, Vec3::Y * -0.14, Vec3::new(0.62, 0.58, 1.9), paint);
                for s in [-1.0, 1.0f32] {
                    self.trim_part(Shape::Cube, paint, foot + turn * Vec3::new(s * 0.78, 0.62, 0.1), Vec3::new(0.08, 0.6, 3.5), turn * Quat::from_rotation_z(-s * 0.3));
                    self.trim_part(Shape::Cube, paint, foot + turn * Vec3::new(s * 0.4, 0.66, -2.15), Vec3::new(0.08, 0.6, 1.3), turn * Quat::from_rotation_y(-s * 0.7));
                }
                self.trim_part(Shape::Cube, Paint::Planks, foot + turn * Vec3::new(0.0, 0.7, 0.4), Vec3::new(1.5, 0.06, 0.3), turn);
                self.stick(foot, yaw + 0.4, Vec3::new(1.2, 0.1, -1.5), Vec3::new(1.4, 0.15, 1.3), 0.04, Paint::Oak);
            }
            Sight::Idol => {
                self.beam(foot, yaw, Vec3::Y * 0.1, Vec3::new(1.5, 0.45, 1.4), stone);
                self.beam(foot, yaw, Vec3::Y * 1.7, Vec3::new(0.95, 1.25, 0.9), stone);
                self.beam(foot, yaw, Vec3::Y * 3.05, Vec3::new(1.12, 0.22, 1.05), stone);
                self.beam(foot, yaw, Vec3::new(0.0, 1.6, -0.95), Vec3::new(0.2, 0.6, 0.18), stone);
                self.beam(foot, yaw, Vec3::new(0.0, 2.35, -0.93), Vec3::new(0.85, 0.16, 0.12), stone);
                for s in [-0.45, 0.45] {
                    self.trim_part(Shape::Cube, Paint::Dark, foot + turn * Vec3::new(s, 2.02, -0.9), Vec3::new(0.36, 0.2, 0.06), turn);
                }
                self.trim_part(Shape::Cube, Paint::Dark, foot + turn * Vec3::new(0.0, 0.86, -0.9), Vec3::new(0.8, 0.14, 0.06), turn);
                self.trim_part(Shape::Shard, Paint::Moss, foot + turn * Vec3::new(0.3, 3.3, 0.1), Vec3::new(0.9, 0.12, 0.8), turn);
            }
            Sight::Garden => {
                for (x, z, hx, hz) in [(0.0, -3.4, 4.0, 0.22), (0.0, 3.4, 4.0, 0.22), (-4.0, 0.0, 0.22, 3.2), (4.0, -1.8, 0.22, 1.5)] {
                    let q = at(self, x, z);
                    self.beam(q, yaw, Vec3::Y * 0.25, Vec3::new(hx, 0.62, hz), stone);
                }
                for row in 0..5 {
                    for k in 0..8 {
                        let q = at(self, k as f32 * 0.85 - 3.0, row as f32 * 1.2 - 2.4);
                        self.trim_part(Shape::Shard, [Paint::LeafLight, Paint::Moss, Paint::Coral, Paint::Leaf, Paint::Mustard][row], q + Vec3::Y * 0.14, Vec3::new(0.24, 0.26, 0.24), Quat::from_rotation_y(k as f32));
                    }
                }
                let s = at(self, 0.4, 0.6);
                self.stick(s, yaw, Vec3::ZERO, Vec3::Y * 1.9, 0.05, Paint::Wood);
                self.stick(s, yaw, Vec3::new(-0.8, 1.35, 0.0), Vec3::new(0.8, 1.4, 0.0), 0.05, Paint::Wood);
                self.trim_part(Shape::Cube, Paint::Rust, s + Vec3::Y * 1.2, Vec3::new(0.6, 0.7, 0.24), turn);
                self.trim_part(Shape::Shard, Paint::Thatch, s + Vec3::Y * 1.85, Vec3::new(0.24, 0.28, 0.24), turn);
            }
            Sight::Hay => {
                for (x, z, y, t) in [(-1.6, 0.0, 0.0, 0.0), (0.1, 0.4, 0.0, 0.3), (-0.8, 0.2, 1.2, 0.1), (2.8, -2.2, 0.0, 1.1), (-3.6, 2.6, 0.0, 0.6)] {
                    let q = at(self, x, z);
                    self.beam(q, yaw + t, Vec3::Y * (y + 0.55), Vec3::new(0.8, 0.62, 0.6), Paint::Thatch);
                }
                let c = at(self, 3.2, 1.6);
                self.beam(c, yaw + 0.4, Vec3::Y * 0.85, Vec3::new(0.85, 0.1, 1.5), Paint::Planks);
                self.beam(c, yaw + 0.4, Vec3::new(0.0, 0.3, 0.2), Vec3::new(0.12, 0.5, 0.12), Paint::Wood);
                for s in [-0.95, 0.95] {
                    let hub = c + Quat::from_rotation_y(yaw + 0.4) * Vec3::new(s, 0.55, 0.2);
                    self.trim_part(Shape::Cylinder, Paint::Wood, hub, Vec3::new(1.15, 0.09, 1.15), Quat::from_rotation_y(yaw + 0.4) * Quat::from_rotation_z(TAU / 4.0));
                }
            }
            Sight::Loungers => {
                let cloth = *rng_pick(rng.unit(), &[Paint::Coral, Paint::Teal, Paint::Mustard, Paint::Cream]);
                for (x, z, t) in [(-1.9, 0.0, 0.12), (1.7, 0.3, -0.2), (4.2, -1.0, 0.5)] {
                    let q = at(self, x, z);
                    let own = Quat::from_rotation_y(yaw + t);
                    self.beam(q, yaw + t, Vec3::Y * 0.12, Vec3::new(0.36, 0.24, 0.8), Paint::Bone);
                    self.trim_part(Shape::Cube, cloth, q + Vec3::Y * 0.4, Vec3::new(0.72, 0.08, 1.6), own);
                    self.trim_part(Shape::Cube, cloth, q + own * Vec3::new(0.0, 0.66, -1.02), Vec3::new(0.72, 0.08, 0.86), own * Quat::from_rotation_x(0.75));
                }
                // The parasols: one up, one blown over.
                let q = at(self, 0.0, -0.4);
                self.beam(q, yaw, Vec3::Y * 1.2, Vec3::new(0.06, 1.3, 0.06), Paint::Bone);
                self.trim_part(Shape::Cone, cloth, q + Vec3::Y * 2.6, Vec3::new(3.0, 0.7, 3.0), turn * Quat::from_rotation_z(0.1));
                self.trim_part(Shape::Cone, Paint::Cream, q + Vec3::Y * 2.86, Vec3::new(1.5, 0.36, 1.5), turn * Quat::from_rotation_z(0.1));
                let q = at(self, -4.2, 2.0);
                self.trim_part(Shape::Cone, cloth, q + Vec3::Y * 0.75, Vec3::new(2.6, 0.6, 2.6), turn * Quat::from_rotation_z(1.25));
                self.stick(q, yaw, Vec3::new(0.0, 0.7, 0.0), Vec3::new(1.9, 0.15, 0.0), 0.05, Paint::Bone);
                // And a ball.
                self.trim_part(Shape::Shard, Paint::Coral, at(self, 2.6, 2.6) + Vec3::Y * 0.24, Vec3::splat(0.5), turn);
            }
            Sight::Cars => {
                for (x, z, t) in [(-2.8, -1.4, 0.1), (0.4, 0.9, -0.25), (3.4, -1.0, 0.4)] {
                    let q = at(self, x, z);
                    let own = Quat::from_rotation_y(yaw + t);
                    let coat = *rng_pick(rng.unit(), &[Paint::Rust, Paint::Teal, Paint::Mustard, Paint::Bone, Paint::Rust]);
                    self.beam(q, yaw + t, Vec3::Y * 0.3, Vec3::new(0.88, 0.52, 2.0), coat);
                    self.beam(q, yaw + t, Vec3::new(0.0, 1.04, -0.15), Vec3::new(0.76, 0.28, 1.05), Paint::Dark);
                    self.trim_part(Shape::Cube, coat, q + own * Vec3::new(0.0, 1.35, -0.15), Vec3::new(1.5, 0.07, 1.9), own);
                    for (wx, wz) in [(-0.84, -1.25), (0.84, -1.25), (-0.84, 1.25), (0.84, 1.25)] {
                        self.trim_part(Shape::Cylinder, Paint::Polymer, q + own * Vec3::new(wx, 0.22, wz), Vec3::new(0.62, 0.2, 0.62), own * Quat::from_rotation_z(TAU / 4.0));
                    }
                    // What has grown over it since.
                    for _ in 0..5 {
                        let v = Vec3::new(rng.range(-0.8, 0.8), rng.range(0.7, 1.4), rng.range(-1.9, 1.9));
                        self.trim_part(Shape::Shard, *rng_pick(rng.unit(), &[Paint::Moss, Paint::Leaf, Paint::LeafLight]), q + own * v, Vec3::new(rng.range(0.4, 1.0), rng.range(0.2, 0.5), rng.range(0.5, 1.1)), own * Quat::from_rotation_y(v.z));
                    }
                }
            }
            Sight::Caps => {
                let light = *rng_pick(rng.unit(), &[Paint::Aether, Paint::Violet]);
                let n = 5 + rng.below(3);
                for k in 0..n {
                    let q = p + Vec2::from_angle(k as f32 * TAU / n as f32 + yaw) * rng.range(2.6, 4.4);
                    self.props.push(Prop { kind: PropKind::Mushroom, pos: self.at(q) - Vec3::Y * 0.1, yaw: rng.range(0.0, TAU), scale: rng.range(1.6, 4.6) });
                }
                self.lights.push(MapLight { at: foot + Vec3::Y * 2.0, paint: light, intensity: 90_000.0, range: 15.0, flicker: Flicker::Pulse, ..Default::default() });
            }
        }
    }
}

/// Something small that grows or lies underfoot (nobody collides with it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SproutKind {
    /// A tuft of short grass; of tall grass gone to seed.
    Grass,
    Tall,
    Fern,
    /// Reeds and bulrushes at the water.
    Reed,
    Flower,
    Stone,
    /// A fallen branch.
    Twig,
    /// A clump of small mushrooms that glow.
    Cap,
    /// A row of what the field grows.
    Wheat,
    Maize,
}

/// One of them: where, turned how, how big, and its two colours.
#[derive(Clone, Copy, Debug)]
pub struct Sprout {
    /// What it is.
    pub kind: SproutKind,
    /// Its foot, on the ground.
    pub at: Vec3,
    /// Which way it is turned, in radians.
    pub yaw: f32,
    /// How big, 1 being usual.
    pub scale: f32,
    /// What most of it is made of, and what the tips or the blossoms are.
    pub paints: [Paint; 2],
}

/// How far apart the small growth is looked for, in metres.
const UNDERFOOT: f32 = 0.78;

impl World {
    /// What grows underfoot in a square of open country (`corner`, `side` metres across), the
    /// same every time it is asked. (In towns and on the horde's maps, see `yards`.)
    pub fn undergrowth(&self, corner: Vec2, side: f32) -> Vec<Sprout> {
        let layout = self.recipe.layout;
        if !layout.is_country() {
            return self.weeds(corner, side);
        }
        let g = land(layout);
        let (from, n) = ((corner / UNDERFOOT).floor(), (side / UNDERFOOT).ceil() as i32);
        let built = Built::near(self, corner, corner + side);
        let mut out = Vec::new();
        for z in 0..n {
            for x in 0..n {
                let (x, z) = (from.x as i32 + x, from.y as i32 + z);
                let mut rng = dice(g.seed ^ 0x9a5, x, z);
                let p = Vec2::new(x as f32 + rng.unit(), z as f32 + rng.unit()) * UNDERFOOT;
                if let Some(sprout) = self.sprout(g, layout, p, &mut rng).filter(|_| built.bare(p)) {
                    out.push(sprout);
                }
            }
        }
        out
    }

    fn sprout(&self, g: &Ground, layout: Layout, p: Vec2, rng: &mut Rng) -> Option<Sprout> {
        let y = self.height(p.x, p.y);
        let water = y - self.water;
        let plot = (g.plot)(p).filter(|plot| plot.edge > 1.6);
        let meadow = 0.5 + 0.9 * noise::fbm(g.seed ^ 0x31, p.x * 0.028, p.y * 0.028, 3);
        let wood = (g.wood)(p);
        // Bare by the roads, on what is built and dug, and where it has been fought over; and it
        // thins out toward all of them.
        let lane = g.lane(p).map_or(9.0, |(d, _, w)| d - w * 0.5 - 0.3);
        let site = g.sites.iter().map(|s| ((p - s.0).abs() - s.1).max(Vec2::ZERO).length()).fold(g.levels.outside(p).min(9.0), f32::min) - 0.4;
        let gone = lane.min(site).min(g.track(p) - 1.6).min(g.trench(p) - 2.4).min((g.lava)(p).0 - 5.0);
        if gone <= 0.0 || g.in_field(p) || (g.open)(p) {
            return None;
        }
        let thin = smooth(gone / 3.5) * (1.0 - 0.9 * g.mud(p));
        if !rng.chance(thin) || water < -0.45 {
            return None;
        }
        let steep = (self.height(p.x + 0.8, p.y) - y).abs().max((self.height(p.x, p.y + 0.8) - y).abs()) / 0.8;
        let inland = (g.shore)(p) * g.brisk;
        let make = |rng: &mut Rng, kind, scale: (f32, f32), paints| Some(Sprout { kind, at: Vec3::new(p.x, y, p.y), yaw: rng.range(0.0, TAU), scale: rng.range(scale.0, scale.1), paints });
        // At the edge of still water.
        if (g.river)(p) < 26.0 / g.brisk.powi(2) && water < 0.5 && inland > 12.0 {
            return if rng.chance(0.5) { make(rng, SproutKind::Reed, (0.8, 1.4), [Paint::Olive, Paint::Wood]) } else { None };
        }
        if water < 0.12 || steep > 1.0 {
            return None;
        }
        if let Some(plot) = plot {
            let row = (p.dot(plot.along.perp()) / 0.95).rem_euclid(1.0);
            return match plot.crop {
                Crop::Wheat if rng.chance(0.85) => make(rng, SproutKind::Wheat, (0.8, 1.15), [Paint::Mustard, Paint::Thatch]),
                Crop::Maize if row < 0.55 => make(rng, SproutKind::Maize, (0.8, 1.2), [Paint::Moss, Paint::Mustard]),
                Crop::Beet if row < 0.55 => make(rng, SproutKind::Fern, (0.35, 0.55), [Paint::LeafLight, Paint::Moss]),
                Crop::Lavender if row < 0.6 => make(rng, SproutKind::Flower, (0.9, 1.3), [Paint::Olive, Paint::Purple]),
                Crop::Fallow if rng.chance(0.5) => make(rng, SproutKind::Tall, (0.4, 0.8), [Paint::Thatch, Paint::Olive]),
                _ => None,
            };
        }
        let floor = layout.floor();
        // The beach.
        if inland < 24.0 && floor != Floor::Snow {
            return if rng.chance(0.03) { make(rng, SproutKind::Stone, (0.5, 1.3), [layout.stone(); 2]) } else if inland > 13.0 && rng.chance(0.25 * meadow) { make(rng, SproutKind::Tall, (0.7, 1.1), [Paint::Olive, Paint::Tan]) } else { None };
        }
        let roll = rng.unit();
        let rock = layout.stone();
        let green = [Paint::Moss, Paint::LeafLight];
        match floor {
            Floor::Glow => match roll {
                r if r < 0.03 => make(rng, SproutKind::Stone, (0.4, 1.7), [rock; 2]),
                r if r < 0.07 + 0.16 * wood => make(rng, SproutKind::Cap, (0.5, 1.6), [Paint::Bone, *rng_pick(roll, &[Paint::Aether, Paint::Violet, Paint::Aether, Paint::Blue])]),
                r if r < 0.12 + 0.3 * wood => make(rng, SproutKind::Fern, (0.6, 1.4), [Paint::Teal, Paint::Purple]),
                r if r < 0.2 + 0.45 * meadow => make(rng, if meadow > 0.6 { SproutKind::Tall } else { SproutKind::Grass }, (0.7, 1.2), [Paint::Navy, Paint::Teal]),
                _ => None,
            },
            Floor::Snow => match roll {
                r if r < 0.03 => make(rng, SproutKind::Stone, (0.4, 1.6), [rock; 2]),
                r if r < 0.03 + 0.16 * wood => make(rng, SproutKind::Twig, (0.6, 1.4), [Paint::Wood; 2]),
                r if r < 0.12 + 0.30 * wood * meadow => make(rng, SproutKind::Fern, (0.5, 0.9), [Paint::Leaf, Paint::Frost]),
                r if r < 0.12 + 0.34 * meadow && (g.wood)(p) < 0.9 && y > self.water + 3.2 => make(rng, SproutKind::Tall, (0.5, 0.95), [Paint::Tan, Paint::Frost]),
                _ => None,
            },
            Floor::Desert => match roll {
                r if r < 0.05 => make(rng, SproutKind::Stone, (0.4, 1.7), [rock; 2]),
                r if r < 0.07 => make(rng, SproutKind::Twig, (0.6, 1.3), [Paint::Bone; 2]),
                r if r < 0.06 + 0.22 * meadow * meadow && p.length() > 1.0 && (g.wood)(p) >= 0.0 => make(rng, SproutKind::Tall, (0.5, 0.95), [Paint::Tan, Paint::Mustard]),
                r if r < 0.12 + 0.3 * wood => make(rng, SproutKind::Fern, (0.5, 0.9), [Paint::Olive, Paint::Moss]),
                _ => None,
            },
            Floor::Ash => match roll {
                r if r < 0.13 => make(rng, SproutKind::Stone, (0.4, 1.9), [rock; 2]),
                r if r < 0.15 + 0.12 * wood => make(rng, SproutKind::Twig, (0.6, 1.6), [Paint::Burnt; 2]),
                r if r < 0.16 + 0.5 * (meadow - 0.35).max(0.0) && y < 16.0 => make(rng, SproutKind::Tall, (0.6, 1.0), [Paint::Olive, Paint::Rust]),
                _ => None,
            },
            Floor::Jungle => match roll {
                r if r < 0.02 => make(rng, SproutKind::Stone, (0.4, 1.2), [rock; 2]),
                r if r < 0.05 => make(rng, SproutKind::Flower, (0.8, 1.4), [Paint::Moss, *rng_pick(roll, &[Paint::Coral, Paint::Mustard, Paint::Purple])]),
                r if r < 0.08 + 0.5 * wood => make(rng, SproutKind::Fern, (0.8, 1.6), green),
                r if r < 0.55 + 0.4 * meadow => make(rng, if meadow > 0.62 { SproutKind::Tall } else { SproutKind::Grass }, (0.8, 1.3), green),
                _ => None,
            },
            Floor::Stone => match roll {
                r if r < 0.07 => make(rng, SproutKind::Stone, (0.4, 1.8), [rock; 2]),
                r if r < 0.10 => make(rng, SproutKind::Flower, (0.6, 1.0), [Paint::Olive, *rng_pick(roll, &[Paint::Purple, Paint::Cream, Paint::Mustard])]),
                r if r < 0.12 + 0.35 * wood => make(rng, SproutKind::Fern, (0.5, 0.9), [Paint::Olive, Paint::Moss]),
                r if r < 0.14 + 0.45 * meadow * meadow => make(rng, SproutKind::Tall, (0.5, 0.9), [Paint::Tan, Paint::Olive]),
                _ => None,
            },
            _ => {
                let autumn = floor == Floor::Autumn;
                match roll {
                    r if r < 0.015 => make(rng, SproutKind::Stone, (0.4, 1.3), [rock; 2]),
                    r if r < 0.02 + 0.05 * wood => make(rng, SproutKind::Twig, (0.6, 1.5), [Paint::Wood; 2]),
                    r if r < 0.05 + 0.03 * (1.0 - wood) => make(rng, SproutKind::Flower, (0.7, 1.2), [Paint::Moss, *rng_pick(roll, &[Paint::Cream, Paint::Mustard, Paint::Purple, Paint::Coral])]),
                    r if r < 0.08 + 0.45 * wood => make(rng, SproutKind::Fern, (0.7, 1.3), if autumn { [Paint::Rust, Paint::Mustard] } else { green }),
                    r if r < 0.5 + 0.45 * meadow => make(rng, if meadow > 0.6 { SproutKind::Tall } else { SproutKind::Grass }, (0.8, 1.3), if autumn { [Paint::Olive, Paint::Mustard] } else { green }),
                    _ => None,
                }
            }
        }
    }
}

/// One of `all`, by the last digits of a number already rolled.
pub(in crate::worldgen) fn rng_pick(roll: f32, all: &[Paint]) -> &Paint {
    &all[(roll * 9973.0) as usize % all.len()]
}
