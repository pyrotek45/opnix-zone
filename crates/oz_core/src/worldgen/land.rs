//! Horde maps as places rather than grids. Buildings are square, as buildings are, but each is
//! put up on its own drawing board (where its walls, doors and furniture line up with the axes)
//! and then set down somewhere on the map, turned however the ground suits it ([`Pose`]).
//! Between them lies open country cut into the land ([`Land`]): yards, ravines, clearings and
//! winding paths, each a chain of round-ended strokes ([`Stroke`]) with ragged edges. Wherever
//! nothing was cut, the ground climbs away in cliffs too steep to walk, wooded or bare on top,
//! and falls off to the sea, the fen or the dunes further out.

use super::zombie_maps::{HordeLayout, HordeMachine};
use super::World;
use crate::collide::turned;
use crate::noise;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// Where something drawn at `from` on the drawing board stands, and how far it is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub from: Vec2,
    pub to: Vec2,
    pub yaw: f32,
}

impl Pose {
    pub fn world(&self, p: Vec2) -> Vec2 {
        self.to + turned(p - self.from, self.yaw)
    }

    pub fn plan(&self, p: Vec2) -> Vec2 {
        self.from + turned(p - self.to, -self.yaw)
    }

    fn lift(&self, p: Vec3) -> Vec3 {
        let q = self.world(p.xz());
        Vec3::new(q.x, p.y, q.y)
    }
}

/// A stroke of open ground from `a` to `b`, `r` to either side at `a` and `s` at `b` (a round
/// clearing when they meet).
#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    pub a: Vec2,
    pub b: Vec2,
    pub r: f32,
    pub s: f32,
}

impl Stroke {
    /// How far outside it `p` is (negative inside).
    pub fn distance(&self, p: Vec2) -> f32 {
        let along = self.b - self.a;
        let t = if along == Vec2::ZERO { 0.0 } else { ((p - self.a).dot(along) / along.length_squared()).clamp(0.0, 1.0) };
        p.distance(self.a + along * t) - (self.r + (self.s - self.r) * t)
    }
}

/// Ground that runs down into the water from `a` to `b`: a beach, a slipway, a reed bed.
#[derive(Clone, Copy, Debug)]
pub struct Shore {
    pub a: Vec2,
    pub b: Vec2,
    pub r: f32,
}

/// What the land comes to past its outer cliffs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Beyond {
    #[default]
    Sea,
    Fen,
    Dunes,
    Hills,
}

/// The shape of a horde map's ground (see the module's notes).
#[derive(Clone, Debug, Default)]
pub struct Land {
    pub ground: f32,
    /// How high the cliffs stand, and how thick the land is round everything cut into it.
    pub cliff: f32,
    pub thick: f32,
    pub beyond: Beyond,
    /// Raggedness of the edges, in metres.
    pub rough: f32,
    /// Open ground, and how high it rolls.
    pub open: Vec<Stroke>,
    pub humps: f32,
    /// Where husks wait and walk in, behind the windows.
    pub pockets: Vec<Stroke>,
    pub shores: Vec<Shore>,
    /// Footprints of buildings: (rectangle on the board, pose).
    pub sites: Vec<((f32, f32, f32, f32), Pose)>,
    /// Kept level: whatever stands in the open, (where, how far round it).
    pub level: Vec<(Vec2, f32)>,
    /// Crags and hills on top of the cliffs, (where, how far they spread, how high).
    pub peaks: Vec<(Vec2, f32, f32)>,
    /// Gullies through the cliffs under the bridges, (where, how high the ground may be).
    pub gullies: Vec<(Stroke, f32)>,
    /// Trodden paths.
    pub trails: Vec<Stroke>,
    /// Colours (sRGB): open ground, trodden paths, bare rock, what grows on top, the shore.
    pub colors: [[f32; 3]; 5],
}

/// How far round a building the ground is level before the cliffs begin.
const FOOTING: f32 = 0.6;
/// How far into the rock (metres) is as far as anybody gets.
const FOOT: f32 = 0.2;

pub(super) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far outside a rectangle `p` is (negative inside).
pub(super) fn outside(rect: (f32, f32, f32, f32), p: Vec2) -> f32 {
    let d = Vec2::new((rect.0 - p.x).max(p.x - rect.1), (rect.2 - p.y).max(p.y - rect.3));
    d.max(Vec2::ZERO).length() + d.x.max(d.y).min(0.0)
}

/// The ragged edge of cut ground: how much further out (or in) it is there.
pub fn ragged(seed: u64, p: Vec2, rough: f32) -> f32 {
    rough * (0.75 * noise::value(seed ^ 0x3a6, p.x * 0.17, p.y * 0.17) + 0.4 * noise::value(seed ^ 0x3a7, p.x * 0.43, p.y * 0.43))
}

impl Land {
    /// How far into the rock `p` is: 0 or less on open ground.
    pub fn depth(&self, seed: u64, p: Vec2) -> f32 {
        let wobble = ragged(seed, p, self.rough);
        // However ragged its sides, a path is never pinched shut.
        let open = self.open.iter().map(|s| s.distance(p) + wobble.min((s.r.min(s.s) - 1.9).max(0.0))).fold(f32::MAX, f32::min);
        let pocket = self.pockets.iter().map(|s| s.distance(p)).fold(f32::MAX, f32::min);
        let site = self.sites.iter().map(|(rect, pose)| outside(*rect, pose.plan(p)) - FOOTING).fold(f32::MAX, f32::min);
        open.min(pocket).min(site)
    }

    /// What the ground looks like at `p`, `y` up with its normal's upward part `up`.
    pub fn color(&self, depth: f32, p: Vec2, y: f32, up: f32, water: f32) -> [f32; 3] {
        let [ground, path, rock, top, shore] = self.colors;
        if y < water + 0.7 {
            shore
        } else if up < 0.78 {
            rock
        } else if depth > 0.6 {
            top
        } else if self.trails.iter().any(|t| t.distance(p) < 0.0) {
            path
        } else {
            ground
        }
    }

    pub fn height(&self, seed: u64, water: f32, p: Vec2) -> f32 {
        let d = self.depth(seed, p);
        self.height_at(seed, water, p, d)
    }

    fn height_at(&self, seed: u64, water: f32, p: Vec2, d: f32) -> f32 {
        let g = self.ground;
        // Inland: level near the edges and wherever something stands, rolling in the middle.
        let mut h = if d <= 0.0 {
            let mut lift = 0.0f32;
            let deep = if self.humps > 0.0 { self.open.iter().map(|s| -s.distance(p)).fold(0.0, f32::max) - 0.6 } else { 0.0 };
            if deep > 0.0 {
                let roll = noise::fbm(seed ^ 0x2e11, p.x * 0.09, p.y * 0.09, 2) * 0.9 + 0.5;
                lift = self.humps * smooth(deep / 3.0) * smooth(roll);
            }
            if lift > 0.0 {
                for (at, r) in &self.level {
                    lift *= smooth((p.distance(*at) - r) / 3.0);
                }
                for (rect, pose) in &self.sites {
                    lift *= smooth((outside(*rect, pose.plan(p)) - 1.5) / 3.0);
                }
            }
            g + lift
        } else {
            let crag = 0.75 + 0.5 * (noise::fbm(seed ^ 0xc11f, p.x * 0.11, p.y * 0.11, 3) * 0.5 + 0.5);
            let hills = (noise::fbm(seed ^ 0x4111, p.x * 0.035, p.y * 0.035, 3) * 0.5 + 0.5) * 0.9 * (d - 2.0).max(0.0).min(9.0);
            let peak: f32 = self.peaks.iter().map(|(at, r, h)| h * smooth(1.0 - p.distance(*at) / r)).sum();
            let top = self.cliff * crag * smooth(d / 1.9 + 0.1) + hills + peak * smooth(d / 3.5);
            // Out past the rim it falls away again.
            let edge = self.thick * (1.0 + 0.55 * noise::fbm(seed ^ 0xc0a5, p.x * 0.03, p.y * 0.03, 3));
            let fall = smooth((d - edge) / 7.0);
            let far = match self.beyond {
                Beyond::Sea => -4.5,
                Beyond::Fen => water - g - 0.9 + 1.5 * noise::fbm(seed ^ 0xfe7, p.x * 0.05, p.y * 0.05, 3),
                Beyond::Dunes => 2.0 + 5.0 * (noise::fbm(seed ^ 0xd00e, p.x * 0.03, p.y * 0.045, 3) * 0.5 + 0.5),
                Beyond::Hills => 4.0 + 7.0 * (noise::fbm(seed ^ 0xc1d, p.x * 0.035, p.y * 0.035, 3) * 0.5 + 0.5),
            };
            g + top + (far - top) * fall
        };
        for (under, most) in &self.gullies {
            let off = under.distance(p).max(0.0);
            h = h.min(most + off * 1.6);
        }
        for shore in &self.shores {
            let along = shore.b - shore.a;
            let long = along.length().max(0.1);
            let dir = along / long;
            let t = (p - shore.a).dot(dir);
            let side = ((p - shore.a).perp_dot(dir)).abs() + ragged(seed ^ 9, p, 1.5);
            let on = smooth((shore.r - side) / 2.5) * smooth(t / 2.0);
            if on > 0.0 {
                let slope = g - (g - water + 2.4) * (t / long).clamp(0.0, 1.0);
                h += (slope.min(h) - h) * on;
            }
        }
        h
    }
}

/// How much of everything there was at some moment (see [`World::set_down`]).
pub(super) struct Mark {
    pub blocks: usize,
    dressing: usize,
    roofs: usize,
    props: usize,
    lights: usize,
    flames: usize,
    flags: usize,
    grass: usize,
    doors: usize,
    windows: usize,
    pub buys: usize,
    perks: usize,
    crates: usize,
    traps: usize,
    relays: usize,
    single: [bool; 6],
}

impl Mark {
    /// The machines put down since.
    pub fn new_machines<'a>(&self, lay: &'a HordeLayout) -> Vec<&'a HordeMachine> {
        let mut out: Vec<&HordeMachine> = lay.perks[self.perks..].iter().chain(&lay.crates[self.crates..]).chain(&lay.relays[self.relays..]).chain(lay.traps[self.traps..].iter().map(|t| &t.panel)).collect();
        for (one, had) in [&lay.forge, &lay.bench, &lay.mod_bench, &lay.power, &lay.altar].into_iter().zip(self.single) {
            if !had {
                out.extend(one);
            }
        }
        out
    }
}

fn singles(lay: &mut HordeLayout) -> [&mut Option<HordeMachine>; 5] {
    [&mut lay.forge, &mut lay.bench, &mut lay.mod_bench, &mut lay.power, &mut lay.altar]
}

impl World {
    pub(super) fn mark(&self, lay: &HordeLayout) -> Mark {
        Mark {
            blocks: self.blocks.len(),
            dressing: self.dressing.len(),
            roofs: self.roofs.len(),
            props: self.props.len(),
            lights: self.lights.len(),
            flames: self.flames.len(),
            flags: self.flags.len(),
            grass: self.grass.len(),
            doors: lay.doors.len(),
            windows: lay.windows.len(),
            buys: lay.buys.len(),
            perks: lay.perks.len(),
            crates: lay.crates.len(),
            traps: lay.traps.len(),
            relays: lay.relays.len(),
            single: [lay.forge.is_some(), lay.bench.is_some(), lay.mod_bench.is_some(), lay.power.is_some(), lay.altar.is_some(), lay.beacon.is_some()],
        }
    }

    /// Takes everything put on the drawing board since `m` and stands it on the map as `pose`
    /// says, turned as one.
    pub(super) fn set_down(&mut self, lay: &mut HordeLayout, m: Mark, pose: Pose) {
        let spin = Quat::from_rotation_y(pose.yaw);
        for b in &mut self.blocks[m.blocks..] {
            b.aabb.center = pose.lift(b.aabb.center);
            b.aabb.yaw += pose.yaw;
        }
        for part in &mut self.dressing[m.dressing..] {
            part.pos = pose.lift(part.pos);
            part.rot = spin * part.rot;
        }
        for p in self.roofs[m.roofs..].iter_mut().flat_map(|h| &mut h.points) {
            *p = pose.lift(*p);
        }
        for prop in &mut self.props[m.props..] {
            prop.pos = pose.lift(prop.pos);
            prop.yaw += pose.yaw;
        }
        for light in &mut self.lights[m.lights..] {
            light.at = pose.lift(light.at);
        }
        for p in self.flames[m.flames..].iter_mut().chain(&mut self.flags[m.flags..]).chain(&mut self.grass[m.grass..]) {
            *p = pose.lift(*p);
        }
        for door in &mut lay.doors[m.doors..] {
            door.aabb.center = pose.lift(door.aabb.center);
            door.aabb.yaw += pose.yaw;
        }
        for w in &mut lay.windows[m.windows..] {
            for p in [&mut w.center, &mut w.inside, &mut w.outside] {
                *p = pose.lift(*p);
            }
            w.out = turned(w.out, pose.yaw);
            w.yaw += pose.yaw;
        }
        for buy in &mut lay.buys[m.buys..] {
            buy.pos = pose.lift(buy.pos);
            buy.normal = turned(buy.normal, pose.yaw);
        }
        let turn = |machine: &mut HordeMachine| {
            machine.pos = pose.lift(machine.pos);
            machine.facing = turned(machine.facing, pose.yaw);
        };
        lay.perks[m.perks..].iter_mut().for_each(turn);
        lay.crates[m.crates..].iter_mut().for_each(turn);
        lay.relays[m.relays..].iter_mut().for_each(turn);
        for (one, had) in singles(lay).into_iter().zip(m.single) {
            if !had {
                one.iter_mut().for_each(turn);
            }
        }
        if let (Some(beacon), false) = (&mut lay.beacon, m.single[5]) {
            *beacon = pose.lift(*beacon);
        }
        for trap in &mut lay.traps[m.traps..] {
            turn(&mut trap.panel);
            let (x0, x1, z0, z1) = trap.floor;
            let c = pose.world(Vec2::new(x0 + x1, z0 + z1) * 0.5);
            let half = Vec2::new(x1 - x0, z1 - z0) * 0.5;
            trap.floor = (c.x - half.x, c.x + half.x, c.y - half.y, c.y + half.y);
            trap.yaw += pose.yaw;
        }
    }

    /// How far into the rock `p` is on a map cut into the land (0 or less on open ground, and
    /// everywhere on the other maps).
    pub fn rock(&self, p: Vec2) -> f32 {
        // (Every square cut the same way: cut along the slope, a thin wall of rock gets gaps.)
        if self.rock.is_empty() { 0.0 } else { self.lerp(&self.rock, p.x, p.y, |_, _| false) }
    }

    /// Is `p` up in the cliffs, where nobody walks?
    pub fn cut_off(&self, p: Vec2) -> bool {
        self.rock(p) > FOOT
    }

    /// Is somebody with their feet at `feet` up in the cliffs (and not on a bridge over them)?
    pub fn in_cliff(&self, feet: Vec3) -> bool {
        self.cut_off(Vec2::new(feet.x, feet.z)) && self.height(feet.x, feet.z) > feet.y - 1.5
    }

    /// Does a cliff stop somebody (feet at `feet`) going from `from` to `to`? Never on the way
    /// out of the rock, nor high above it on a rooftop.
    pub fn cliff_stops(&self, from: Vec2, to: Vec2, feet: f32) -> bool {
        !self.rock.is_empty() && {
            let d = self.rock(to);
            d > FOOT && d >= self.rock(from) && self.height(to.x, to.y) > feet - 1.5
        }
    }

    /// Straight out of the rock at `p`.
    pub fn out_of_rock(&self, p: Vec2) -> Vec2 {
        let e = 0.4;
        -Vec2::new(self.rock(p + Vec2::X * e) - self.rock(p - Vec2::X * e), self.rock(p + Vec2::Y * e) - self.rock(p - Vec2::Y * e)).normalize_or_zero()
    }

    /// What is left of `step` along the foot of the cliff that stops it, if one does.
    pub fn along_cliff(&self, from: Vec2, step: Vec2, feet: f32) -> Option<Vec2> {
        if !self.cliff_stops(from, from + step, feet) {
            return None;
        }
        let out = self.out_of_rock(from + step);
        let along = step - out * step.dot(out).min(0.0);
        [along, along + out * step.length() * 0.35].into_iter().find(|s| !self.cliff_stops(from, from + *s, feet))
    }

    /// Shapes the ground from the map's [`Land`].
    pub(super) fn cut_land(&mut self) {
        let Some(land) = self.land.take() else { return };
        let (cell, half, side, seed) = (self.recipe.cell, self.recipe.half_extent, self.side, self.recipe.seed);
        let at = |i: usize| Vec2::new((i % side) as f32 * cell - half, (i / side) as f32 * cell - half);
        self.rock = (0..side * side).map(|i| land.depth(seed, at(i))).collect();
        self.heights = (0..side * side).map(|i| land.height_at(seed, self.water, at(i), self.rock[i])).collect();
        // Far from anywhere a player goes, squares of [`COARSE`] cells are drawn as one: level
        // them to just that.
        let blocks = (side - 1) / COARSE;
        self.coarse = vec![1; blocks * blocks];
        for bz in 0..blocks {
            for bx in 0..blocks {
                let point = |dx: usize, dz: usize| (bz * COARSE + dz) * side + bx * COARSE + dx;
                let corners = [point(0, 0), point(COARSE, 0), point(0, COARSE), point(COARSE, COARSE)];
                if corners.iter().any(|c| self.rock[*c] < 12.0) {
                    continue;
                }
                self.coarse[bz * blocks + bx] = COARSE as u8;
                let [a, b, c, d] = corners.map(|i| self.heights[i]);
                for dz in 0..=COARSE {
                    for dx in 0..=COARSE {
                        let (u, v) = (dx as f32 / COARSE as f32, dz as f32 / COARSE as f32);
                        self.heights[point(dx, dz)] = if u + v <= 1.0 { a + (b - a) * u + (c - a) * v } else { d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v) };
                    }
                }
            }
        }
        self.land = Some(land);
    }
}

/// Cells a side of the squares distant ground is drawn in (divides every chunk).
pub(super) const COARSE: usize = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poses_undo_and_strokes_measure() {
        let pose = Pose { from: Vec2::new(3.0, -2.0), to: Vec2::new(-20.0, 40.0), yaw: 0.7 };
        let p = Vec2::new(5.0, 9.0);
        assert!(pose.plan(pose.world(p)).distance(p) < 1e-4);
        let s = Stroke { a: Vec2::ZERO, b: Vec2::X * 10.0, r: 2.0, s: 2.0 };
        assert!((s.distance(Vec2::new(5.0, 3.0)) - 1.0).abs() < 1e-5 && s.distance(Vec2::new(11.0, 0.0)) < 0.0);
        assert!((outside((0.0, 4.0, 0.0, 4.0), Vec2::new(7.0, 8.0)) - 5.0).abs() < 1e-5);
        assert!((outside((0.0, 4.0, 0.0, 4.0), Vec2::new(1.0, 2.0)) + 1.0).abs() < 1e-5);
    }
}
