//! The places of the maps an extraction squad roams: landing pads, a hotel and its pool, a
//! fairground, a broken flyover, towers gone green, an observatory, a fallen ship and crystals.
//! Each on a board of its own with its front to the south (-Z).

use super::*;
use crate::{
    collide::Ramp,
    worldgen::{
        Block,
        shapes::{Furnish, Plan, Roof},
    },
};

/// Coloured bulbs of a fairground, in turn.
const BULBS: [Paint; 4] = [Paint::Glow, Paint::Red, Paint::Aether, Paint::Violet];

impl World {
    /// A block nobody sees, inside something that is drawn some other way.
    fn core(&mut self, lo: Vec3, hi: Vec3, paint: Paint) {
        self.blocks.push(Block { aabb: Aabb::span(lo, hi), paint, solid: true, hidden: true });
    }

    /// A smooth slope from `a` up to `b` (both on its middle line, along x), walked and driven up.
    fn slope(&mut self, a: Vec3, b: Vec3, width: f32, paint: Paint) {
        const STEP_LONG: f32 = 0.7;
        const THICK: f32 = 0.5;
        let half = width * 0.5;
        let n = ((b.x - a.x).abs() / STEP_LONG).ceil() as usize;
        for k in 0..n {
            let (s, t) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
            let (p, q) = (a.lerp(b, s), a.lerp(b, t));
            let top = p.y.min(q.y);
            self.core(Vec3::new(p.x, top - 1.4, a.z - half), Vec3::new(q.x, top, a.z + half), paint);
        }
        let grade = (b.y - a.y) / (b.x - a.x);
        self.ramps.push(Ramp { min: Vec2::new(a.x.min(b.x), a.z - half), max: Vec2::new(a.x.max(b.x), a.z + half), bottom: a.y - 0.6, top: b.y, planes: vec![Vec3::new(grade, 0.0, a.y - grade * a.x)], yaw: 0.0 });
        let along = b - a;
        let turn = Quat::from_rotation_arc(Vec3::X * along.x.signum(), along.normalize());
        self.trim_part(Shape::Cube, paint, (a + b) * 0.5 - turn * Vec3::Y * THICK * 0.5, Vec3::new(along.length(), THICK, width), turn);
    }

    /// Greenery hanging down a wall: `foot` is the middle of its lower edge, `side` runs along the
    /// wall and `out` away from it.
    fn ivy(&mut self, rng: &mut Rng, foot: Vec3, side: Vec3, out: Vec3, wide: f32, tall: f32) {
        let n = (wide * tall / 3.2).ceil() as usize;
        for _ in 0..n {
            // (Thick at the top, where it grows from, and thinning out on its way down.)
            let up = 1.0 - rng.unit().powi(2);
            let at = foot + side * rng.range(-0.5, 0.5) * wide * (0.45 + 0.55 * up) + Vec3::Y * up * tall + out * 0.1;
            let size = Vec3::new(rng.range(0.9, 1.9), rng.range(1.1, 2.6), rng.range(0.9, 1.9)) * (0.6 + 0.4 * up);
            // (Flat against the wall whichever way that faces.)
            let flat = Vec3::ONE - out.abs() * 0.78;
            self.trim_part(Shape::Shard, *rng.pick(&[Paint::Moss, Paint::Leaf, Paint::LeafLight, Paint::Moss]).unwrap_or(&Paint::Moss), at, size * flat, Quat::from_axis_angle(out, rng.range(0.0, TAU)));
        }
    }

    /// Ivy down the walls of a house that is `half` from its middle to its walls, from the eaves
    /// to over head height, thickest on one side.
    pub(super) fn overgrow(&mut self, rng: &mut Rng, half: Vec2, floors: u32) {
        /// Doors stay clear.
        const OVER_DOORS: f32 = 2.7;
        let eaves = floors as f32 * crate::worldgen::STOREY + 0.2;
        let g = self.at(Vec2::ZERO).y;
        for (side, out, reach, along) in [(Vec3::X, Vec3::Z, half.y, half.x), (Vec3::X, -Vec3::Z, half.y, half.x), (Vec3::Z, Vec3::X, half.x, half.y), (Vec3::Z, -Vec3::X, half.x, half.y)] {
            for _ in 0..1 + rng.below(3) {
                let (at, wide, tall) = (rng.range(-0.8, 0.8) * along, rng.range(1.6, 5.0), rng.range(1.6, 5.4).min(eaves - OVER_DOORS));
                let top = Vec3::new(0.0, g + eaves, 0.0) + out * (reach + 0.15) + side * at;
                self.ivy(rng, top - Vec3::Y * tall, side, out, wide.min(2.0 * (along - at.abs())).max(1.0), tall);
            }
        }
    }

    /// A landing pad: a round apron with a ring of lights, an H, low walls to hold it from and a
    /// windsock.
    pub(super) fn landing_ground(&mut self) {
        const R: f32 = 8.6;
        self.ground_worn(Vec2::ZERO, Vec2::splat(R + 1.2), Paint::Slate);
        self.areas.push(Area { lo: Vec2::splat(-R), hi: Vec2::splat(R), kind: AreaKind::Plaza });
        let g = self.at(Vec2::ZERO).y;
        self.landing_zones.push(self.at(Vec2::ZERO));
        let y = g + 0.07;
        for (lo, hi) in [((-2.5, -3.2), (-1.7, 3.2)), ((1.7, -3.2), (2.5, 3.2)), ((-1.7, -0.4), (1.7, 0.4))] {
            self.trim(Vec3::new(lo.0, y - 0.02, lo.1), Vec3::new(hi.0, y, hi.1), Paint::Cream);
        }
        const DASHES: usize = 20;
        for k in 0..DASHES {
            let turn = k as f32 * TAU / DASHES as f32;
            let at = Vec2::from_angle(turn) * 6.4;
            self.trim_part(Shape::Cube, Paint::Mustard, Vec3::new(at.x, y - 0.01, at.y), Vec3::new(0.3, 0.02, 1.5), Quat::from_rotation_y(-turn));
            if k % 2 == 0 {
                let p = Vec2::from_angle(turn) * R;
                self.trim_part(Shape::Cylinder, Paint::Iron, Vec3::new(p.x, g + 0.08, p.y), Vec3::new(0.34, 0.16, 0.34), Quat::IDENTITY);
                self.trim_part(Shape::Cylinder, Paint::Green, Vec3::new(p.x, g + 0.2, p.y), Vec3::new(0.2, 0.1, 0.2), Quat::IDENTITY);
            }
        }
        self.lights.push(MapLight { at: Vec3::new(0.0, g + 4.0, 0.0), paint: Paint::Green, intensity: 60_000.0, range: 15.0, dusk: true, ..Default::default() });
        for (a, b) in [((-10.4, -5.0), (-10.4, 0.6)), ((10.4, -0.6), (10.4, 5.0)), ((-2.6, 10.4), (3.2, 10.4))] {
            self.low_wall(Vec2::from(a), Vec2::from(b), 1.15, 0.5, Paint::Concrete);
        }
        // The windsock, blowing.
        let foot = self.at(Vec2::new(8.8, 8.8));
        self.pole(foot, 5.6, Paint::Cream);
        let mut at = foot + Vec3::Y * 5.5;
        for k in 0..5 {
            let next = at + Vec3::new(0.52, -0.08 - 0.05 * k as f32, 0.2);
            self.trim_bar(at, next, 0.42 - 0.05 * k as f32, if k % 2 == 0 { Paint::Coral } else { Paint::Cream });
            at = next;
        }
        for (x, z) in [(-8.6, 8.2), (-7.8, 8.9), (-9.1, 7.2)] {
            self.clutter.push(Clutter { kind: ClutterKind::Barrel, pos: self.at(Vec2::new(x, z)), turned: false, yaw: 0.0 });
        }
    }

    /// A hotel of four floors, balconies all along its front, and its pool lit from below with
    /// loungers and parasols round it.
    pub(super) fn hotel(&mut self, rng: &mut Rng) {
        const FLOORS: u32 = 4;
        let (c, half) = (Vec2::new(0.0, 9.0), Vec2::new(12.0, 5.6));
        self.building_plan(rng, c, half, FLOORS, &Plan { walls: Some(Paint::Cream), trim: Some(Paint::Teal), roof: Roof::Flat, furnish: Furnish::Home, ..Plan::default() });
        let g = self.at(c).y;
        let front = c.y - half.y - 0.2;
        for floor in 1..FLOORS {
            let y = g + floor as f32 * crate::worldgen::STOREY;
            for x in [-9.0, -3.0, 3.0, 9.0] {
                self.trim(Vec3::new(x - 1.9, y - 0.06, front - 1.1), Vec3::new(x + 1.9, y + 0.08, front), Paint::Bone);
                self.trim(Vec3::new(x - 1.9, y + 0.08, front - 1.1), Vec3::new(x + 1.9, y + 0.86, front - 1.02), if (floor + (x > 0.0) as u32).is_multiple_of(2) { Paint::Teal } else { Paint::Coral });
                self.trim_bar(Vec3::new(x - 1.9, y + 0.92, front - 1.06), Vec3::new(x + 1.9, y + 0.92, front - 1.06), 0.07, Paint::Bone);
            }
        }
        // A sun over the door, in neon, half its rays gone out.
        let sun = Vec3::new(0.0, g + FLOORS as f32 * crate::worldgen::STOREY + 2.7, front + 0.6);
        for k in 0..14 {
            let ray = |r: f32, k: i32| sun + Quat::from_rotation_z(k as f32 * TAU / 14.0) * Vec3::X * r;
            self.trim_rod(ray(1.1, k), ray(1.1, k + 1), 0.06, Paint::Glow);
            self.trim_rod(ray(1.4, k), ray(1.95, k), 0.05, if k % 3 == 1 { Paint::Iron } else { Paint::Red });
        }
        for x in [-0.8, 0.8] {
            self.trim_rod(sun + Vec3::new(x, -2.6, 0.1), sun + Vec3::new(x * 0.8, -0.8, 0.1), 0.05, Paint::Iron);
        }
        self.lights.push(MapLight { at: sun + Vec3::new(0.0, -1.0, -1.6), paint: Paint::Glow, intensity: 90_000.0, range: 16.0, dusk: true, flicker: crate::lighting::Flicker::Failing, ..Default::default() });
        // The pool: two rounds run together.
        self.ground_worn(Vec2::new(0.0, -7.0), Vec2::new(14.0, 8.0), Paint::Sandstone);
        for (x, z, r, up) in [(-3.4, -7.6, 4.6, 0.0), (3.6, -6.4, 3.9, 0.012)] {
            let p = Vec2::new(x, z);
            let g = self.at(p).y;
            self.lathe(p, &[(r + 0.1, g - 0.3), (r, g + 0.3), (r - 0.5, g + 0.3)], Paint::Tile, 26);
            self.round_core(p, r - 0.1, g - 0.3, g + 0.28, Paint::Tile);
            self.trim_part(Shape::Cylinder, Paint::Aether, Vec3::new(x, g + 0.31 + up, z), Vec3::new((r - 0.6) * 2.0, 0.05, (r - 0.6) * 2.0), Quat::IDENTITY);
            self.lights.push(MapLight { at: Vec3::new(x, g + 1.4, z), paint: Paint::Aether, intensity: 70_000.0, range: 12.0, dusk: true, ..Default::default() });
        }
        for (k, (x, z)) in [(-10.4, -4.6), (-10.9, -8.8), (-6.4, -13.2), (1.2, -12.4), (6.2, -11.6), (10.2, -8.2), (10.6, -3.6)].into_iter().enumerate() {
            let foot = self.at(Vec2::new(x, z));
            let turn = Quat::from_rotation_y(f32::atan2(-x, -(z + 7.0)));
            let cloth = [Paint::Coral, Paint::Cream, Paint::Teal, Paint::Mustard][k % 4];
            self.solid(Aabb::new(foot + Vec3::Y * 0.2, Vec3::splat(0.32)), Paint::Bone);
            self.trim_part(Shape::Cube, cloth, foot + turn * Vec3::new(0.0, 0.42, 0.3), Vec3::new(0.72, 0.1, 1.3), turn);
            self.trim_part(Shape::Cube, cloth, foot + turn * Vec3::new(0.0, 0.66, -0.6), Vec3::new(0.72, 0.1, 0.9), turn * Quat::from_rotation_x(0.7));
            if k % 2 == 0 {
                let p = foot + turn * Vec3::new(0.95, 0.0, -0.3);
                self.solid(Aabb::new(p + Vec3::Y * 1.2, Vec3::new(0.05, 1.3, 0.05)), Paint::Bone);
                self.trim_part(Shape::Cone, cloth, p + Vec3::Y * 2.6, Vec3::new(2.6, 0.62, 2.6), Quat::from_rotation_z(0.08));
            }
        }
    }

    /// A Ferris wheel standing in the plane across the board, `r` to the seats.
    pub(in crate::worldgen) fn ferris_wheel(&mut self, c: Vec2, r: f32) {
        /// How many cabins hang on it, and pieces of rim between one and the next.
        const CABINS: usize = 12;
        const RIM: usize = 3;
        /// How far apart its two rims are, from the middle.
        const APART: f32 = 0.85;
        let g = self.at(c).y;
        let hub = Vec3::new(c.x, g + r + 2.3, c.y);
        let turn = |k: f32| Quat::from_rotation_z(k * TAU / (CABINS * RIM) as f32 + 0.12) * Vec3::X;
        for s in [-APART, APART] {
            let side = Vec3::Z * s;
            for k in 0..CABINS * RIM {
                let (a, b) = (turn(k as f32), turn(k as f32 + 1.0));
                self.trim_rod(hub + a * r + side, hub + b * r + side, 0.1, Paint::Coral);
                self.trim_rod(hub + a * r * 0.55 + side, hub + b * r * 0.55 + side, 0.06, Paint::Cream);
                self.trim_part(Shape::Shard, BULBS[k % BULBS.len()], hub + a * (r + 0.12) + side * 1.15, Vec3::splat(0.26), Quat::IDENTITY);
                if k % RIM == 0 {
                    self.trim_rod(hub + side, hub + a * r + side, 0.07, Paint::Cream);
                }
            }
        }
        for k in 0..CABINS {
            let hang = hub + turn((k * RIM) as f32) * r;
            let paint = [Paint::Teal, Paint::Mustard, Paint::Coral, Paint::Purple][k % 4];
            self.trim_rod(hang - Vec3::Z * APART, hang + Vec3::Z * APART, 0.06, Paint::Iron);
            self.trim(hang + Vec3::new(-0.7, -1.75, -0.62), hang + Vec3::new(0.7, -1.0, 0.62), paint);
            self.trim_part(Shape::Cone, paint, hang + Vec3::Y * 0.02, Vec3::new(1.9, 0.5, 1.7), Quat::IDENTITY);
            for (x, z) in [(-0.62, -0.55), (0.62, -0.55), (-0.62, 0.55), (0.62, 0.55)] {
                self.trim_bar(hang + Vec3::new(x, -1.0, z), hang + Vec3::new(x, -0.1, z), 0.06, Paint::Cream);
            }
        }
        // Two pairs of legs, and the axle between them.
        self.trim_rod(hub - Vec3::Z * 2.4, hub + Vec3::Z * 2.4, 0.34, Paint::Steel);
        for s in [-2.1, 2.1f32] {
            for x in [-1.0, 1.0f32] {
                let foot = Vec3::new(c.x + x * r * 0.46, g, c.y + s * 1.25);
                self.trim_bar(foot - Vec3::Y * 0.3, hub + Vec3::Z * s, 0.4, Paint::Cream);
                // (A block of concrete each leg stands in.)
                self.solid(Aabb::new(foot + Vec3::Y * 0.4, Vec3::new(0.7, 0.7, 0.55)), Paint::Concrete);
            }
            self.trim_part(Shape::Shard, Paint::Glow, hub + Vec3::Z * (s * 1.2), Vec3::splat(0.9), Quat::IDENTITY);
        }
        // Where people got on.
        self.solid(Aabb::span(Vec3::new(c.x - 2.4, g - 0.4, c.y - 1.7), Vec3::new(c.x + 2.4, g + 0.36, c.y + 1.7)), Paint::Planks);
        self.lights.push(MapLight { at: hub - Vec3::Z * 3.6, paint: Paint::Glow, intensity: 260_000.0, range: 30.0, dusk: true, flicker: crate::lighting::Flicker::Failing, ..Default::default() });
    }

    /// A roundabout: a round floor, a striped roof on brass poles, and horses.
    pub(in crate::worldgen) fn carousel(&mut self, c: Vec2) {
        const R: f32 = 4.3;
        const HORSES: usize = 8;
        let g = self.at(c).y;
        self.lathe(c, &[(R, g - 0.3), (R, g + 0.3), (R - 0.1, g + 0.34)], Paint::Oak, 24);
        self.round_core(c, R - 0.05, g - 0.3, g + 0.33, Paint::Oak);
        self.round_core(c, 0.85, g + 0.33, g + 3.5, Paint::Cream);
        self.lathe(c, &[(0.95, g + 0.3), (0.8, g + 0.8), (0.8, g + 3.3), (1.2, g + 3.6)], Paint::Cream, 12);
        // The roof, in slices.
        const SLICES: usize = 12;
        for k in 0..SLICES {
            let rim = |k: usize, r: f32, y: f32| { let p = c + Vec2::from_angle(k as f32 * TAU / SLICES as f32) * r; Vec3::new(p.x, g + y, p.y) };
            let paint = if k % 2 == 0 { Paint::Coral } else { Paint::Cream };
            let top = Vec3::new(c.x, g + 5.3, c.y);
            self.roofs.push(Hull { paint, points: vec![rim(k, R + 0.4, 3.35), rim(k + 1, R + 0.4, 3.35), rim(k, R + 0.4, 3.7), rim(k + 1, R + 0.4, 3.7), rim(k, 0.4, 3.4), rim(k + 1, 0.4, 3.4), top], anim: crate::model::Anim::None });
            self.trim_part(Shape::Shard, BULBS[k % BULBS.len()], rim(k, R + 0.45, 3.52), Vec3::splat(0.24), Quat::IDENTITY);
        }
        self.trim_part(Shape::Shard, Paint::Gold, Vec3::new(c.x, g + 5.6, c.y), Vec3::new(0.4, 0.8, 0.4), Quat::IDENTITY);
        for k in 0..HORSES {
            let way = Vec2::from_angle(k as f32 * TAU / HORSES as f32 + 0.2);
            let p = c + way * (R - 1.1);
            let lift = if k % 2 == 0 { 0.25 } else { 0.0 };
            let foot = Vec3::new(p.x, g + 0.34, p.y);
            // (Its nose the way the floor goes round.)
            let turn = Quat::from_rotation_y(f32::atan2(-way.y, way.x) + PI);
            let part = |v: Vec3| foot + Vec3::Y * lift + turn * v;
            let coat = [Paint::Cream, Paint::Walnut, Paint::Bone, Paint::Slate][k % 4];
            self.trim_rod(foot, foot + Vec3::Y * 3.1, 0.05, Paint::Gold);
            self.solid(Aabb::new(foot + Vec3::Y * 0.7, Vec3::new(0.06, 0.8, 0.06)), Paint::Gold);
            self.trim_part(Shape::Shard, coat, part(Vec3::new(0.0, 1.0, 0.0)), Vec3::new(0.5, 0.6, 1.35), turn);
            self.trim_bar(part(Vec3::new(0.0, 1.1, 0.42)), part(Vec3::new(0.0, 1.62, 0.72)), 0.24, coat);
            self.trim_bar(part(Vec3::new(0.0, 1.66, 0.62)), part(Vec3::new(0.0, 1.48, 1.08)), 0.2, coat);
            self.trim(part(Vec3::new(0.0, 1.24, -0.02)) - Vec3::new(0.2, 0.08, 0.2), part(Vec3::new(0.0, 1.24, -0.02)) + Vec3::new(0.2, 0.06, 0.2), Paint::Coral);
            for (x, z, bend) in [(-0.14, 0.42, 0.3), (0.14, 0.42, -0.1), (-0.14, -0.42, -0.3), (0.14, -0.42, 0.1)] {
                self.trim_bar(part(Vec3::new(x, 0.85, z)), part(Vec3::new(x, 0.3, z + bend)), 0.11, coat);
            }
            self.trim_bar(part(Vec3::new(0.0, 1.1, -0.6)), part(Vec3::new(0.0, 0.6, -0.85)), 0.12, Paint::Dark);
        }
        self.lights.push(MapLight { at: Vec3::new(c.x, g + 3.0, c.y) + Vec3::new(0.0, 0.0, -1.6), paint: Paint::Cream, intensity: 90_000.0, range: 13.0, dusk: true, ..Default::default() });
    }

    /// A tower with a slide wound round it.
    pub(in crate::worldgen) fn helter_skelter(&mut self, c: Vec2) {
        const TALL: f32 = 9.0;
        const WIND: f32 = 2.6;
        const PIECES: usize = 52;
        let g = self.at(c).y;
        let wide = |t: f32| 2.1 - 0.75 * t;
        self.round_core(c, 1.7, g - 0.3, g + TALL, Paint::Cream);
        for k in 0..7 {
            let (a, b) = (k as f32 / 7.0, (k + 1) as f32 / 7.0);
            self.lathe(c, &[(wide(a), g + TALL * a - if k == 0 { 0.3 } else { 0.0 }), (wide(b), g + TALL * b)], if k % 2 == 0 { Paint::Mustard } else { Paint::Coral }, 18);
        }
        let on = |t: f32, out: f32| { let p = c + Vec2::from_angle(t * WIND * TAU) * (wide(t * 0.86) + out); Vec3::new(p.x, g + 0.35 + t * TALL * 0.86, p.y) };
        for k in 0..PIECES {
            let (s, t) = (k as f32 / PIECES as f32, (k + 1) as f32 / PIECES as f32);
            self.trim_bar(on(s, 0.45), on(t, 0.45), 0.5, Paint::Oak);
            self.trim_bar(on(s, 0.78) + Vec3::Y * 0.28, on(t, 0.78) + Vec3::Y * 0.28, 0.16, Paint::Teal);
        }
        // Bottom of the slide: something to stand behind.
        self.solid(Aabb::new(on(0.0, 0.5), Vec3::new(0.35, 0.5, 0.35)), Paint::Oak);
        let top = Vec3::new(c.x, g + TALL, c.y);
        for k in 0..6 {
            let p = Quat::from_rotation_y(k as f32 * TAU / 6.0) * Vec3::X * 1.2;
            self.trim_rod(top + p, top + p + Vec3::Y * 1.7, 0.07, Paint::Cream);
            self.trim_part(Shape::Shard, BULBS[k % BULBS.len()], top + p * 1.4 + Vec3::Y * 1.75, Vec3::splat(0.24), Quat::IDENTITY);
        }
        self.trim_part(Shape::Cone, Paint::Coral, top + Vec3::Y * 2.5, Vec3::new(3.7, 1.8, 3.7), Quat::IDENTITY);
        self.trim_part(Shape::Cube, Paint::Mustard, top + Vec3::new(0.3, 3.8, 0.0), Vec3::new(0.7, 0.36, 0.03), Quat::IDENTITY);
        self.trim_rod(top + Vec3::Y * 3.2, top + Vec3::Y * 4.0, 0.03, Paint::Iron);
        self.lights.push(MapLight { at: top + Vec3::Y * 1.2, paint: Paint::Red, intensity: 60_000.0, range: 14.0, dusk: true, ..Default::default() });
    }

    /// Strings of bulbs from post to post along `line`.
    pub(in crate::worldgen) fn fairy_lights(&mut self, line: &[(f32, f32)]) {
        const TALL: f32 = 3.6;
        let posts: Vec<Vec3> = line.iter().map(|p| self.at(Vec2::from(*p))).collect();
        for (i, foot) in posts.iter().enumerate() {
            self.solid(Aabb::new(*foot + Vec3::Y * (TALL * 0.5 - 0.1), Vec3::new(0.08, TALL * 0.5 + 0.1, 0.08)), Paint::Wood);
            let Some(next) = posts.get(i + 1) else { continue };
            let (a, b) = (*foot + Vec3::Y * TALL, *next + Vec3::Y * TALL);
            let n = (a.distance(b) / 0.9).ceil() as usize;
            let at = |k: usize| { let t = k as f32 / n as f32; a.lerp(b, t) - Vec3::Y * 0.7 * (1.0 - (2.0 * t - 1.0).powi(2)) };
            for k in 0..n {
                self.trim_rod(at(k), at(k + 1), 0.015, Paint::Dark);
                if k > 0 {
                    self.trim_part(Shape::Shard, BULBS[(k + i) % BULBS.len()], at(k) - Vec3::Y * 0.12, Vec3::splat(0.17), Quat::IDENTITY);
                }
            }
            self.lights.push(MapLight { at: at(n / 2) - Vec3::Y * 0.2, paint: Paint::Cream, intensity: 22_000.0, range: 9.0, dusk: true, ..Default::default() });
        }
    }

    /// The fairground: a big wheel, a roundabout, a helter skelter, stalls and strings of lights.
    pub(super) fn fairground(&mut self, rng: &mut Rng) {
        self.ground_worn(Vec2::new(0.0, -1.0), Vec2::new(18.0, 13.0), Paint::Sandstone);
        self.ferris_wheel(Vec2::new(0.0, 9.0), 9.6);
        self.carousel(Vec2::new(-10.6, -3.0));
        self.helter_skelter(Vec2::new(12.4, 1.6));
        for (x, z, face) in [(-3.0, -11.0, Vec2::Y), (3.0, -11.4, Vec2::Y), (12.0, -8.6, Vec2::NEG_X), (-15.6, 6.0, Vec2::X)] {
            self.market_stall(Vec2::new(x, z), face, rng);
        }
        self.fairy_lights(&[(-14.4, -10.6), (-6.4, -7.0), (0.0, -5.4), (6.6, -7.4), (15.6, -11.4)]);
        for (x, z, turned) in [(-3.6, -3.0, false), (4.2, -2.0, true), (6.4, 5.0, false)] {
            self.clutter.push(Clutter { kind: ClutterKind::Bench, pos: self.at(Vec2::new(x, z)), turned, yaw: 0.0 });
        }
        for (x, z) in [(7.8, -5.0), (-6.2, 3.8)] {
            self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(Vec2::new(x, z)), turned: false, yaw: 0.3 });
        }
    }

    /// A piece of a flyover: up a ramp, along on its pillars to where it broke off, and the piece
    /// that fell leaning on the end of it. Cars were on it.
    pub(super) fn flyover(&mut self, rng: &mut Rng) {
        const WIDE: f32 = 8.4;
        const HIGH: f32 = 5.4;
        let g = self.at(Vec2::ZERO).y;
        let deck = g + HIGH;
        let road = Paint::Slate;
        let foot = self.at(Vec2::new(-24.0, 0.0)).y.max(g - 1.0);
        self.slope(Vec3::new(-24.0, foot, 0.0), Vec3::new(-6.0, deck, 0.0), WIDE, road);
        self.solid(Aabb::span(Vec3::new(-6.0, deck - 0.9, -WIDE * 0.5), Vec3::new(13.0, deck, WIDE * 0.5)), road);
        for z in [-WIDE * 0.5, WIDE * 0.5 - 0.3] {
            for (x0, x1) in [(-5.8, 0.8), (3.0, 9.4)] {
                self.solid(Aabb::span(Vec3::new(x0, deck, z), Vec3::new(x1, deck + 0.95, z + 0.3)), Paint::Bone);
            }
        }
        for k in 0..6 {
            self.trim(Vec3::new(-5.0 + 3.0 * k as f32, deck, -0.1), Vec3::new(-3.4 + 3.0 * k as f32, deck + 0.012, 0.1), Paint::Cream);
        }
        for x in [-4.4, 8.6] {
            for z in [-2.3, 2.3] {
                let p = Vec2::new(x, z);
                self.round_core(p, 0.72, g - 0.6, deck - 0.9, Paint::Bone);
                self.lathe(p, &[(0.75, g - 0.5), (0.75, deck - 1.8), (1.25, deck - 0.9)], Paint::Bone, 14);
            }
            self.trim(Vec3::new(x - 0.7, deck - 1.4, -WIDE * 0.5 + 0.5), Vec3::new(x + 0.7, deck - 0.9, WIDE * 0.5 - 0.5), Paint::Bone);
        }
        // Torn off: slabs tipping over the edge, and the iron that was in it.
        for k in 0..5 {
            let z = -3.4 + 1.7 * k as f32;
            let out = rng.range(0.2, 1.3);
            self.trim_part(Shape::Cube, road, Vec3::new(13.0 + out * 0.5, deck - 0.5 - out * 0.12, z), Vec3::new(out + 0.6, rng.range(0.5, 0.8), 1.6), Quat::from_rotation_z(-0.22 * out) * Quat::from_rotation_x(rng.range(-0.1, 0.1)));
            for _ in 0..3 {
                let from = Vec3::new(13.0 + out, deck - rng.range(0.2, 0.7), z + rng.range(-0.7, 0.7));
                self.trim_rod(from, from + Vec3::new(rng.range(0.4, 1.1), rng.range(-0.6, 0.3), rng.range(-0.2, 0.2)), 0.025, Paint::Rust);
            }
        }
        self.slope(Vec3::new(23.6, g, 0.8), Vec3::new(14.8, g + 3.4, 0.8), WIDE * 0.86, road);
        self.rubble(rng, Vec2::new(16.0, -4.6), 2.6, 9);
        self.rubble(rng, Vec2::new(12.0, 5.8), 2.2, 7);
        for (x, z, yaw) in [(-1.6, 1.9, 1.5), (5.4, -1.7, 1.72)] {
            self.clutter.push(Clutter { kind: ClutterKind::Car, pos: Vec3::new(x, deck, z), turned: false, yaw });
        }
        for s in [-1.0, 1.0f32] {
            for x in [-9.0, -2.0, 4.0, 11.0] {
                let (wide, tall) = (rng.range(2.4, 5.0), rng.range(2.6, 4.8));
                self.ivy(rng, Vec3::new(x, deck + 0.4 - tall, s * WIDE * 0.5), Vec3::X, Vec3::Z * s, wide, tall);
            }
        }
        self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(Vec2::new(2.0, 0.6)), turned: false, yaw: 0.5 });
        self.shelter_under(Vec2::new(2.2, -1.0), deck - 0.9);
    }

    /// Somebody lives under here: a drum with a fire in it and a lamp hung up.
    fn shelter_under(&mut self, p: Vec2, roof: f32) {
        let foot = self.at(p);
        self.round_core(p, 0.4, foot.y - 0.1, foot.y + 0.85, Paint::Rust);
        self.lathe(p, &[(0.42, foot.y - 0.1), (0.42, foot.y + 0.85), (0.34, foot.y + 0.86)], Paint::Rust, 12);
        self.trim_part(Shape::Cylinder, Paint::Ember, foot + Vec3::Y * 0.88, Vec3::new(0.6, 0.04, 0.6), Quat::IDENTITY);
        self.flames.push(foot + Vec3::Y * 0.95);
        self.lights.push(MapLight { at: foot + Vec3::Y * 1.5, paint: Paint::Ember, intensity: 80_000.0, range: 12.0, flicker: crate::lighting::Flicker::Fire, ..Default::default() });
        let hook = Vec3::new(p.x + 3.0, roof, p.y + 1.4);
        self.trim_rod(hook, hook - Vec3::Y * 1.2, 0.02, Paint::Dark);
        self.trim_part(Shape::Cube, Paint::Glow, hook - Vec3::Y * 1.35, Vec3::splat(0.26), Quat::IDENTITY);
    }

    /// Two towers the forest has taken: one still climbed floor by floor to its roof, the other
    /// leaning against nothing, all glass gone and green to the top.
    pub(super) fn green_towers(&mut self, rng: &mut Rng) {
        const FLOORS: u32 = 5;
        let (c, half) = (Vec2::new(-10.0, 3.0), Vec2::new(6.6, 6.0));
        self.building_plan(rng, c, half, FLOORS, &Plan { walls: Some(Paint::Bone), trim: Some(Paint::Slate), roof: Roof::Flat, furnish: Furnish::Plain, ..Plan::default() });
        let g = self.at(c).y;
        let top = g + FLOORS as f32 * crate::worldgen::STOREY;
        for (side, out, reach) in [(Vec3::X, Vec3::NEG_Z, half.y), (Vec3::X, Vec3::Z, half.y), (Vec3::Z, Vec3::NEG_X, half.x), (Vec3::Z, Vec3::X, half.x)] {
            for _ in 0..3 {
                let tall = rng.range(4.0, top - g - 2.8);
                let (along, wide) = (rng.range(-4.4, 4.4), rng.range(1.4, 3.6));
                self.ivy(rng, Vec3::new(c.x, top + 0.6 - tall, c.y) + out * (reach + 0.22) + side * along, side, out, wide, tall);
            }
        }
        // The leaning one: storeys of slab and dark, all tipped together about its foot.
        let c = Vec2::new(10.2, 3.6);
        let foot = self.at(c) - Vec3::Y * 0.6;
        let lean = Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(0.05);
        const STOREYS: usize = 11;
        const HIGH: f32 = 3.1;
        let (w, d) = (9.6, 8.4);
        for k in 0..STOREYS {
            let y = k as f32 * HIGH;
            let at = |v: Vec3| foot + lean * v;
            self.trim_part(Shape::Cube, Paint::Bone, at(Vec3::Y * (y + 0.4)), Vec3::new(w, 0.8, d), lean);
            let gone = k + 2 >= STOREYS && k % 2 == 0;
            if !gone {
                self.trim_part(Shape::Cube, Paint::Dark, at(Vec3::Y * (y + 0.8 + (HIGH - 0.8) * 0.5)), Vec3::new(w - 1.0, HIGH - 0.8, d - 1.0), lean);
            }
            for x in 0..5 {
                for z in [-1.0, 1.0f32] {
                    let v = Vec3::new((x as f32 / 4.0 - 0.5) * (w - 0.5), y + HIGH * 0.5, z * (d * 0.5 - 0.22));
                    if !gone || rng.chance(0.4) {
                        self.trim_part(Shape::Cube, Paint::Slate, at(v), Vec3::new(0.42, HIGH, 0.42), lean);
                    }
                }
            }
            // (What is bumped into: a stack that leans with it, a step to each storey.)
            let middle = at(Vec3::Y * (y + HIGH * 0.5));
            self.core(middle - Vec3::new(w * 0.5, HIGH * 0.5 + 0.1, d * 0.5), middle + Vec3::new(w * 0.5, HIGH * 0.5, d * 0.5), Paint::Bone);
            let green = [(Vec3::X, Vec3::NEG_Z, d), (Vec3::X, Vec3::Z, d), (Vec3::Z, Vec3::NEG_X, w), (Vec3::Z, Vec3::X, w)][rng.below(4)];
            let (side, out, deep) = green;
            let (along, wide, tall) = (rng.range(-2.4, 2.4), rng.range(2.6, 6.0), rng.range(3.0, 5.6));
            self.ivy(rng, at(out * (deep * 0.5 + 0.1) + side * along + Vec3::Y * (y - 1.6)), side, out, wide, tall);
        }
        // What grows on its broken head.
        for _ in 0..9 {
            let v = Vec3::new(rng.range(-3.6, 3.6), STOREYS as f32 * HIGH + rng.range(-0.4, 0.9), rng.range(-3.0, 3.0));
            self.trim_part(Shape::Shard, *rng.pick(&[Paint::Moss, Paint::Leaf, Paint::LeafLight]).unwrap_or(&Paint::Moss), foot + lean * v, Vec3::new(rng.range(1.6, 3.4), rng.range(1.2, 2.6), rng.range(1.6, 3.2)), Quat::from_rotation_y(rng.range(0.0, TAU)));
        }
        self.rubble(rng, Vec2::new(3.6, -5.6), 2.6, 10);
        self.rubble(rng, Vec2::new(15.6, -4.4), 2.4, 8);
        for (x, z, yaw) in [(-3.0, -7.6, 0.5), (6.6, -9.2, 1.9)] {
            self.clutter.push(Clutter { kind: ClutterKind::Car, pos: self.at(Vec2::new(x, z)), turned: false, yaw });
        }
        self.post_lamp(Vec2::new(-1.8, -3.4), Paint::Iron, Paint::Mustard);
    }

    /// An observatory: a round hall under a dome, its telescope out through the slit.
    pub(super) fn observatory(&mut self, rng: &mut Rng) {
        const R: f32 = 7.4;
        const WALL: f32 = 4.4;
        const PANELS: usize = 18;
        let g = self.at(Vec2::ZERO).y;
        self.lathe(Vec2::ZERO, &[(R + 0.8, g - 1.6), (R + 0.8, g + 0.12)], Paint::Cobble, 30);
        self.round_core(Vec2::ZERO, R + 0.7, g - 1.6, g + 0.12, Paint::Cobble);
        let wide = TAU * R / PANELS as f32;
        for k in 0..PANELS {
            let way = Vec2::from_angle((k as f32 + 0.5) * TAU / PANELS as f32 - FRAC_PI_2);
            // Three ways in: the front, and one to each side toward the back.
            if [0, 6, 12].contains(&k) || [PANELS - 1].contains(&k) {
                let top = Aabb::new(Vec3::new(way.x * R, g + (WALL + 2.9) * 0.5, way.y * R), Vec3::new(wide * 0.52, (WALL - 2.9) * 0.5, 0.2));
                self.solid(top.turned(-way.to_angle() - FRAC_PI_2), Paint::Bone);
                continue;
            }
            let window = k % 3 == 1;
            let pieces: &[(f32, f32)] = if window { &[(-0.4, 1.1), (2.3, WALL)] } else { &[(-0.4, WALL)] };
            for (lo, hi) in pieces {
                let b = Aabb::new(Vec3::new(way.x * R, g + (lo + hi) * 0.5, way.y * R), Vec3::new(wide * 0.52, (hi - lo) * 0.5, 0.2));
                self.solid(b.turned(-way.to_angle() - FRAC_PI_2), Paint::Bone);
            }
        }
        // The dome, and what holds anyone who climbs it.
        let dome = |t: f32| ((R + 0.3) * (t * FRAC_PI_2).cos(), g + WALL + (R - 0.6) * (t * FRAC_PI_2).sin());
        self.lathe(Vec2::ZERO, &[(R + 0.45, g + WALL), (R + 0.45, g + WALL + 0.4)], Paint::Copper, 30);
        self.lathe(Vec2::ZERO, &(0..=8).map(|k| { let (r, y) = dome(k as f32 / 8.0); (r, y + 0.3) }).collect::<Vec<_>>(), Paint::Teal, 30);
        for k in 0..5 {
            let ((r, y), (_, up)) = (dome(k as f32 / 5.0), dome((k + 1) as f32 / 5.0));
            self.round_core(Vec2::ZERO, r * 0.94, y, up, Paint::Teal);
        }
        // The slit, and the telescope in it.
        for k in 1..8 {
            let ((r, y), (q, up)) = (dome(k as f32 / 8.0), dome((k + 1) as f32 / 8.0));
            self.trim_bar(Vec3::new(0.0, y + 0.36, -r), Vec3::new(0.0, up + 0.36, -q), 1.3, Paint::Dark);
        }
        let aim = Vec3::new(0.0, 0.78, -0.62).normalize();
        let eye = Vec3::new(0.0, g + WALL + 1.6, -0.6);
        self.trim_rod(eye, eye + aim * 8.6, 0.62, Paint::Gold);
        self.trim_rod(eye + aim * 8.2, eye + aim * 9.2, 0.8, Paint::Copper);
        self.trim_part(Shape::Cylinder, Paint::Aether, eye + aim * 9.22, Vec3::new(1.4, 0.05, 1.4), Quat::from_rotation_arc(Vec3::Y, aim));
        // Within: desks of dials round a table with the sky on it.
        self.round_core(Vec2::ZERO, 1.5, g, g + 1.0, Paint::Walnut);
        self.lathe(Vec2::ZERO, &[(0.9, g + 0.1), (0.7, g + 0.6), (1.55, g + 0.9), (1.55, g + 1.02)], Paint::Walnut, 18);
        self.trim_part(Shape::Cylinder, Paint::Blue, Vec3::new(0.0, g + 1.05, 0.0), Vec3::new(2.6, 0.04, 2.6), Quat::IDENTITY);
        for (x, z) in [(-4.4, 2.0), (4.4, 2.0)] {
            self.solid(Aabb::new(Vec3::new(x, g + 0.55, z), Vec3::new(0.5, 0.55, 1.4)), Paint::Steel);
            self.trim(Vec3::new(x - 0.4, g + 1.1, z - 1.1), Vec3::new(x + 0.4, g + 1.13, z + 1.1), Paint::Screen);
            for k in 0..4 {
                self.trim_part(Shape::Cube, BULBS[(k + 1) % BULBS.len()], Vec3::new(x, g + 1.16, z - 0.8 + 0.5 * k as f32), Vec3::new(0.12, 0.06, 0.12), Quat::IDENTITY);
            }
        }
        self.lights.push(MapLight { at: Vec3::new(0.0, g + 3.4, 0.0), paint: Paint::Blue, intensity: 120_000.0, range: 13.0, flicker: crate::lighting::Flicker::Pulse, ..Default::default() });
        // A small dish outside, listening.
        let p = Vec2::new(11.4, 4.0);
        let foot = self.at(p);
        self.round_core(p, 0.5, foot.y - 0.3, foot.y + 2.2, Paint::Steel);
        self.lathe(p, &[(0.7, foot.y - 0.2), (0.3, foot.y + 0.6), (0.24, foot.y + 2.4)], Paint::Steel, 10);
        let look = Vec3::new(0.35, 0.8, -0.45).normalize();
        let turn = Quat::from_rotation_arc(Vec3::Y, look);
        let ring = |r: f32, up: f32| (0..16).map(move |k| foot + Vec3::Y * 2.6 + turn * (Quat::from_rotation_y(k as f32 * TAU / 16.0) * Vec3::X * r + Vec3::Y * up)).collect::<Vec<_>>();
        self.roofs.push(Hull { paint: Paint::Bone, points: [ring(0.4, 0.0), ring(1.4, 0.35), ring(2.1, 0.9)].concat(), anim: crate::model::Anim::None });
        self.trim_rod(foot + Vec3::Y * 2.6 + look * 0.8, foot + Vec3::Y * 2.6 + look * 2.4, 0.05, Paint::Iron);
        self.trim_part(Shape::Shard, Paint::Red, foot + Vec3::Y * 2.6 + look * 2.45, Vec3::splat(0.24), Quat::IDENTITY);
        self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(Vec2::new(-10.2, 2.0)), turned: false, yaw: rng.range(0.0, 1.0) });
    }

    /// A round ship from somewhere else, come down at a slant and half in the ground: up on to it
    /// from its low side.
    pub(super) fn fallen_ship(&mut self, rng: &mut Rng) {
        const R: f32 = 12.4;
        /// How far it is tipped (rise over run), toward +x.
        const TIP: f32 = 0.16;
        /// The squares it is walked on in.
        const CELL: f32 = 1.55;
        let g = self.at(Vec2::ZERO).y;
        let middle = Vec3::new(0.0, g + 0.9, 0.0);
        let turn = Quat::from_rotation_z(TIP.atan());
        const SIDES: usize = 30;
        let ring = |r: f32, up: f32| (0..SIDES).map(move |k| middle + turn * (Quat::from_rotation_y(k as f32 * TAU / SIDES as f32) * Vec3::X * r + Vec3::Y * up)).collect::<Vec<_>>();
        let hull = |paint, points: Vec<Vec<Vec3>>| Hull { paint, points: points.concat(), anim: crate::model::Anim::None };
        self.roofs.push(hull(Paint::Gunmetal, vec![ring(5.0, -2.6), ring(R, -0.5), ring(R, 0.0)]));
        self.roofs.push(hull(Paint::Steel, vec![ring(R - 0.35, 0.0), ring(R - 0.8, 0.45), ring(4.6, 1.5)]));
        self.roofs.push(hull(Paint::Iron, vec![ring(4.5, 1.4), ring(4.1, 1.9)]));
        self.roofs.push(hull(Paint::Teal, vec![ring(3.9, 1.8), ring(3.4, 3.0), ring(1.9, 3.9), ring(0.3, 4.2)]));
        let top = |r: f32| if r < 4.4 { 1.9 } else { 1.5 - (r - 4.4) * 1.05 / (R - 5.2) };
        let n = (R / CELL).ceil() as i32;
        for z in -n..=n {
            for x in -n..=n {
                let p = Vec2::new(x as f32, z as f32) * CELL;
                if p.length() > R - 0.5 {
                    continue;
                }
                let y = middle.y + p.x * TIP + top(p.length());
                let low = self.at(p).y - 0.4;
                if y > low + 0.5 {
                    self.core(Vec3::new(p.x - CELL * 0.5, low, p.y - CELL * 0.5), Vec3::new(p.x + CELL * 0.5, y, p.y + CELL * 0.5), Paint::Steel);
                }
            }
        }
        self.core(middle + Vec3::new(-2.9, 1.0, -2.9), middle + Vec3::new(3.1, 3.7, 2.9), Paint::Teal);
        for k in 0..SIDES {
            let way = Quat::from_rotation_y((k as f32 + 0.5) * TAU / SIDES as f32);
            // (Some of its lights still burn.)
            let paint = if k % 5 == 3 { Paint::Dark } else { Paint::Aether };
            self.trim_part(Shape::Cube, paint, middle + turn * (way * Vec3::X * (R + 0.02) - Vec3::Y * 0.22), Vec3::new(0.12, 0.2, 1.3), turn * way);
            if k % 3 == 0 {
                self.trim_bar(middle + turn * (way * Vec3::X * 4.7 + Vec3::Y * 1.52), middle + turn * (way * Vec3::X * (R - 0.9) + Vec3::Y * 0.46), 0.12, Paint::Iron);
            }
        }
        for (x, z) in [(-9.0, -9.6), (9.6, -9.0), (0.0, 13.6)] {
            let at = self.at(Vec2::new(x, z)) + Vec3::Y * 1.6;
            self.lights.push(MapLight { at, paint: Paint::Aether, intensity: 130_000.0, range: 16.0, flicker: crate::lighting::Flicker::Pulse, ..Default::default() });
        }
        // The furrow it ploughed: plates and earth thrown up to both sides.
        for k in 0..12 {
            let s = if k % 2 == 0 { 1.0 } else { -1.0 };
            let p = Vec2::new(-R - 1.0 - k as f32 * 0.35, s * rng.range(3.6, 8.6));
            let foot = self.at(p);
            self.trim_part(Shape::Shard, if k % 3 == 0 { Paint::Steel } else { Paint::Mud }, foot + Vec3::Y * 0.15, Vec3::new(rng.range(1.0, 2.4), rng.range(0.5, 1.4), rng.range(0.9, 2.0)), Quat::from_euler(glam::EulerRot::YXZ, rng.range(0.0, TAU), rng.range(-0.4, 0.4), 0.0));
        }
        for (x, z) in [(-13.2, -10.4), (12.4, 10.8)] {
            self.low_wall(Vec2::new(x - 1.6, z), Vec2::new(x + 1.6, z), 1.1, 0.5, Paint::Steel);
        }
    }

    /// Crystals taller than houses, leaning every way out of one root, with light in them.
    pub(super) fn crystal_garden(&mut self, rng: &mut Rng) {
        // (Where, how thick and tall, and what colour the light by it is.)
        let big: [(f32, f32, f32, f32, Paint, Paint); 6] = [
            (0.0, 1.0, 2.3, 13.0, Paint::Purple, Paint::Violet),
            (-3.4, 2.4, 1.6, 8.4, Paint::Ice, Paint::Aether),
            (3.4, 2.8, 1.7, 9.6, Paint::Ice, Paint::Blue),
            (6.6, -3.4, 1.2, 5.4, Paint::Purple, Paint::Violet),
            (-6.8, -2.2, 1.3, 6.2, Paint::Purple, Paint::Violet),
            (1.6, 7.2, 1.2, 5.0, Paint::Ice, Paint::Aether),
        ];
        for (k, (x, z, r, tall, paint, light)) in big.into_iter().enumerate() {
            let p = Vec2::new(x, z);
            let foot = self.at(p) - Vec3::Y * 0.5;
            let out = Vec3::new(x, 0.0, z - 1.0) * 0.045;
            let way = (Vec3::Y + out).normalize();
            let turn = Quat::from_rotation_arc(Vec3::Y, way) * Quat::from_rotation_y(k as f32 * 0.7);
            let ring = |r: f32, up: f32| (0..6).map(move |j| foot + turn * (Quat::from_rotation_y(j as f32 * TAU / 6.0) * Vec3::X * r + Vec3::Y * up)).collect::<Vec<_>>();
            self.roofs.push(Hull { paint, points: [ring(r * 0.72, 0.0), ring(r, tall * 0.4), ring(r * 0.86, tall * 0.78), vec![foot + turn * Vec3::Y * tall]].concat(), anim: crate::model::Anim::None });
            for j in 0..6 {
                // A bright edge up each corner.
                let at = |r: f32, up: f32| foot + turn * (Quat::from_rotation_y(j as f32 * TAU / 6.0) * Vec3::X * (r + 0.01) + Vec3::Y * up);
                self.trim_rod(at(r * 0.72, 0.0), at(r, tall * 0.4), 0.035, light);
                self.trim_rod(at(r, tall * 0.4), at(r * 0.86, tall * 0.78), 0.035, light);
            }
            // (A stack of blocks that leans with it.)
            let n = (tall / 2.0).ceil() as usize;
            for j in 0..n {
                let (a, b) = (j as f32 / n as f32 * tall * 0.86, (j + 1) as f32 / n as f32 * tall * 0.86);
                let c = foot + way * (a + b) * 0.5;
                self.core(Vec3::new(c.x - r * 0.72, foot.y + a - 0.1, c.z - r * 0.72), Vec3::new(c.x + r * 0.72, foot.y + b, c.z + r * 0.72), paint);
            }
            self.lights.push(MapLight { at: foot + Vec3::new(0.0, 2.2, -r - 1.0), paint: light, intensity: 26_000.0 * tall, range: 7.0 + tall, flicker: crate::lighting::Flicker::Pulse, ..Default::default() });
        }
        for _ in 0..26 {
            let p = Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(2.6, 11.0);
            let foot = self.at(p);
            let turn = Quat::from_euler(glam::EulerRot::YXZ, rng.range(0.0, TAU), rng.range(-0.5, 0.5), 0.0);
            let s = rng.range(0.3, 1.1);
            self.trim_part(Shape::Shard, *rng.pick(&[Paint::Violet, Paint::Purple, Paint::Ice, Paint::Aether]).unwrap_or(&Paint::Violet), foot + Vec3::Y * s * 0.5, Vec3::new(s * 0.42, s * 2.0, s * 0.42), turn);
        }
    }
}
