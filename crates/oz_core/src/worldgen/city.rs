//! Extraction's neon city ([`super::Layout::Metropolis`]): a street grid of towers with neon
//! running up their corners, every one of them open inside and climbable floor by floor,
//! mid-rise blocks, shops to rob at street level, parks, pocket plazas, car parks and three
//! landing pads for the pickups. Every building can be walked into.
//!
//! The squad is set down at the west end (team 0's base at x = -104); the pads are on the
//! far side of the city from there: the early pickup about halfway across, the main one in a
//! far corner, the last chance on the east end's open apron.

use super::{Area, AreaKind, Clutter, ClutterKind, MapLight, Prop, PropKind, World, shapes::{Furnish, Plan, Roof}};
use std::f32::consts::TAU;
use crate::{collide::Aabb, model::Paint, rng::Rng};
use glam::{Vec2, Vec3};

/// The street grid's pitch: a lot and a street.
const PITCH: f32 = 28.0;
/// Half the side of a landing pad.
pub const PAD_HALF: f32 = 9.0;

/// The neon colours a tower may wear.
const NEON: [Paint; 5] = [Paint::Violet, Paint::Blue, Paint::Aether, Paint::Red, Paint::Glow];

impl World {
    pub(super) fn metropolis(&mut self, rng: &mut Rng) {
        // Streets between the lots: the avenues down the middle each way are wider.
        for k in -3..=4 {
            let at = (k as f32 - 0.5) * PITCH;
            let width = if k == 0 || k == 1 { 8.0 } else { 6.5 };
            self.road(Vec2::new(-112.0, at), Vec2::new(112.0, at), width, Paint::Dark, true);
            self.road(Vec2::new(at, -112.0), Vec2::new(at, 112.0), width, Paint::Dark, true);
        }
        // The pads: the early pickup in the middle third, north or south; the main one in a
        // far corner on the other side; the last chance on the east apron (team 1's base).
        let north = rng.chance(0.5);
        let s = if north { 1.0 } else { -1.0 };
        let early = (rng.below(2) as i32, 3 * s as i32);
        let main = (3, -2 * s as i32 - if rng.chance(0.5) { s as i32 } else { 0 });
        let pads = [early, main];
        // Every building in the city can be walked into: the towers floor by floor to the top,
        // the mid-rise blocks, the shops. The middle crowds with the tallest towers; the edges
        // thin out to blocks, shops, parks and plazas.
        let (mut tall, mut climbable, mut parks) = (0, 0, 0);
        for gx in -3i32..=3 {
            for gz in -3i32..=3 {
                let c = Vec2::new(gx as f32 * PITCH, gz as f32 * PITCH);
                if (gx, gz) == (0, 0) {
                    self.monument(rng, c);
                    continue;
                }
                if pads.contains(&(gx, gz)) {
                    let at = self.landing_pad(c);
                    self.landing_zones.push(at);
                    continue;
                }
                if !self.base_clear(c, 10.0) {
                    continue;
                }
                let middle = 1.0 - (gx.abs().max(gz.abs()) as f32 / 3.0) * 0.45;
                let roll = rng.unit();
                if roll < 0.3 * middle + 0.06 && tall < 7 {
                    tall += 1;
                    self.tower(rng, c, true);
                } else if roll < 0.44 && climbable < 6 || climbable == 0 && gx.abs() <= 1 && gz.abs() <= 1 {
                    climbable += 1;
                    self.tower(rng, c, false);
                } else if roll < 0.58 {
                    let half = Vec2::new(rng.range(5.0, 7.2), rng.range(4.8, 7.0));
                    let floors = 2 + rng.below(2) as u32;
                    let at = c + Vec2::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
                    self.building(rng, at, half, floors);
                    self.neon_trim(rng, at, half, floors as f32 * super::STOREY + 0.6);
                } else if roll < 0.74 {
                    // Two shops with a lane between them: tills to rob.
                    for side in [-1.0, 1.0] {
                        let half = Vec2::new(rng.range(4.0, 6.0), rng.range(2.9, 3.4));
                        let at = c + Vec2::new(rng.range(-0.8, 0.8), side * 4.6);
                        let plan = Plan { furnish: Furnish::Plain, ladder: false, ..Plan::default() };
                        let (floor, _) = self.building_plan(rng, at, half, 1, &plan);
                        self.neon_trim(rng, at, half, super::STOREY + 0.6);
                        self.shops.push(super::Shop { lo: at - half, hi: at + half, floor });
                    }
                } else if roll < 0.86 || parks < 2 && gx.abs() + gz.abs() >= 2 {
                    parks += 1;
                    self.city_park(rng, c);
                } else if roll < 0.93 {
                    self.pocket_plaza(rng, c);
                } else {
                    self.car_park(rng, c);
                }
            }
        }
        // The last chance: the open apron at the east end.
        let east = Vec2::new(self.arena - 3.0, 0.0);
        let g = self.ground_at(east);
        self.landing_zones.push(Vec3::new(east.x, g, east.y));
        self.pad_marks(east, g);
    }

    /// Nothing loose stands on a landing pad: no crates, cars or street furniture.
    pub(super) fn clear_pads(&mut self) {
        if self.landing_zones.is_empty() {
            return;
        }
        let pads: Vec<Vec2> = self.landing_zones.iter().map(|p| Vec2::new(p.x, p.z)).collect();
        let on_pad = |p: Vec2, margin: f32| pads.iter().any(|c| (p.x - c.x).abs() < PAD_HALF + margin && (p.y - c.y).abs() < PAD_HALF + margin);
        self.props.retain(|prop| !on_pad(Vec2::new(prop.pos.x, prop.pos.z), 1.5));
        self.clutter.retain(|c| !on_pad(Vec2::new(c.pos.x, c.pos.z), 2.5));
        self.street_items.retain(|(_, p, r)| !on_pad(*p, *r + 1.0));
    }

    /// A tower you can climb: a building with a floor every storey, stairs up through them all,
    /// offices and stores on every floor, glass and neon outside. `tall` ones are the city's
    /// skyscrapers (eight to eleven floors, a mast on the roof); the rest five to seven.
    fn tower(&mut self, rng: &mut Rng, c: Vec2, tall: bool) {
        let c = c + Vec2::new(rng.range(-0.8, 0.8), rng.range(-0.8, 0.8));
        let half = if tall { Vec2::new(rng.range(7.6, 8.6), rng.range(7.2, 8.4)) } else { Vec2::new(rng.range(6.6, 7.6), rng.range(6.0, 7.0)) };
        let floors = if tall { 8 + rng.below(4) as u32 } else { 5 + rng.below(3) as u32 };
        let wall = *rng.pick(&[Paint::Steel, Paint::Slate, Paint::Concrete, Paint::Navy, Paint::Iron]).unwrap_or(&Paint::Steel);
        let plan = Plan { walls: Some(wall), roof: Roof::Flat, ladder: false, furnish: Furnish::Plain, ..Plan::default() };
        let (g, roof) = self.building_plan(rng, c, half, floors, &plan);
        let neon = NEON[rng.below(NEON.len())];
        // Neon up the four corners, and a lit band over the lobby.
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let p = c + Vec2::new(sx * (half.x + 0.08), sz * (half.y + 0.08));
            self.decor(Aabb::span(Vec3::new(p.x - 0.12, g, p.y - 0.12), Vec3::new(p.x + 0.12, roof, p.y + 0.12)), neon);
        }
        self.neon_trim(rng, c, half, floors as f32 * super::STOREY + 0.6);
        for (along_x, side) in [(true, -1.0), (true, 1.0), (false, -1.0), (false, 1.0)] {
            let (lo, hi) = face(c, half, along_x, side, 0.06, 0.4);
            let y = g + super::STOREY - 0.45;
            self.decor(Aabb::span(Vec3::new(lo.x, y, lo.y), Vec3::new(hi.x, y + 0.2, hi.y)), neon);
        }
        if tall {
            // A plant room and a mast with a red light on the roof.
            self.decor(Aabb::span(Vec3::new(c.x - 1.6, roof, c.y - 1.2), Vec3::new(c.x + 1.6, roof + 2.4, c.y + 1.2)), Paint::Iron);
            let mast = rng.range(6.0, 14.0);
            self.decor(Aabb::span(Vec3::new(c.x - 0.12, roof + 2.4, c.y - 0.12), Vec3::new(c.x + 0.12, roof + 2.4 + mast, c.y + 0.12)), Paint::Metal);
            self.decor(Aabb::span(Vec3::new(c.x - 0.25, roof + 2.4 + mast, c.y - 0.25), Vec3::new(c.x + 0.25, roof + 2.9 + mast, c.y + 0.25)), Paint::Red);
        }
        let corner = c + Vec2::new(half.x + 0.8, half.y + 0.8) * if rng.chance(0.5) { 1.0 } else { -1.0 };
        self.lights.push(MapLight { at: Vec3::new(corner.x, g + 3.6, corner.y), paint: neon, intensity: 60_000.0, range: 13.0, dusk: true, ..Default::default() });
        self.towers.push(super::Tower { lo: c - half, hi: c + half, floor: g, floors });
    }

    /// A park: a lawn crossed by paths, trees, hedges, benches along the paths, a pond.
    fn city_park(&mut self, rng: &mut Rng, c: Vec2) {
        const R: f32 = 11.0;
        self.ground_paint(c.x - R, c.x + R, c.y - R, c.y + R, Paint::LeafLight);
        self.areas.push(Area { lo: c - Vec2::splat(R), hi: c + Vec2::splat(R), kind: AreaKind::Plaza });
        // Two paths crossing in the middle.
        self.ground_paint(c.x - R, c.x + R, c.y - 1.1, c.y + 1.1, Paint::Sand);
        self.ground_paint(c.x - 1.1, c.x + 1.1, c.y - R, c.y + R, Paint::Sand);
        let g = self.ground_at(c);
        // A pond in one quarter, with a low kerb round it.
        let q = Vec2::new(if rng.chance(0.5) { 1.0 } else { -1.0 }, if rng.chance(0.5) { 1.0 } else { -1.0 });
        let pond = c + q * 5.6;
        self.ground_paint(pond.x - 2.6, pond.x + 2.6, pond.y - 2.6, pond.y + 2.6, Paint::Blue);
        for (lo, hi) in [(Vec2::new(-2.8, -2.8), Vec2::new(2.8, -2.6)), (Vec2::new(-2.8, 2.6), Vec2::new(2.8, 2.8)), (Vec2::new(-2.8, -2.6), Vec2::new(-2.6, 2.6)), (Vec2::new(2.6, -2.6), Vec2::new(2.8, 2.6))] {
            self.decor(Aabb::span(Vec3::new(pond.x + lo.x, g - 0.1, pond.y + lo.y), Vec3::new(pond.x + hi.x, g + 0.3, pond.y + hi.y)), Paint::Concrete);
        }
        // Trees in the other quarters, off the paths.
        for _ in 0..9 {
            let p = c + Vec2::new(rng.range(-R + 1.5, R - 1.5), rng.range(-R + 1.5, R - 1.5));
            let rel = p - c;
            if rel.x.abs() < 2.4 || rel.y.abs() < 2.4 || p.distance(pond) < 4.0 || self.occupied(p, 2.0) {
                continue;
            }
            self.props.push(Prop { kind: PropKind::Tree, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), yaw: rng.range(0.0, TAU), scale: rng.range(3.4, 5.0) });
        }
        // Benches facing the paths, and a few bushes.
        for (dx, dz, turned) in [(-6.0, 1.9, false), (6.0, -1.9, false), (1.9, -6.0, true), (-1.9, 6.0, true)] {
            let p = c + Vec2::new(dx, dz);
            if p.distance(pond) > 3.4 && !self.occupied(p, 1.0) {
                self.clutter.push(Clutter { kind: ClutterKind::Bench, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), turned });
            }
        }
        for _ in 0..5 {
            let p = c + Vec2::new(rng.range(-R + 1.0, R - 1.0), rng.range(-R + 1.0, R - 1.0));
            let rel = p - c;
            if rel.x.abs() < 2.0 || rel.y.abs() < 2.0 || p.distance(pond) < 3.6 || self.occupied(p, 1.2) {
                continue;
            }
            self.props.push(Prop { kind: PropKind::Bush, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), yaw: rng.range(0.0, TAU), scale: rng.range(0.9, 1.3) });
        }
        for _ in 0..140 {
            let p = c + Vec2::new(rng.range(-R, R), rng.range(-R, R));
            let rel = p - c;
            if rel.x.abs() < 1.3 || rel.y.abs() < 1.3 || p.distance(pond) < 3.0 || self.occupied(p, 0.3) {
                continue;
            }
            self.grass.push(Vec3::new(p.x, self.height(p.x, p.y), p.y));
        }
        self.lights.push(MapLight { at: Vec3::new(c.x, g + 4.0, c.y), paint: Paint::Glow, intensity: 30_000.0, range: 12.0, dusk: true, ..Default::default() });
        self.parks.push(c);
    }

    /// Neon along the top of a building's walls, and a light at street level.
    fn neon_trim(&mut self, rng: &mut Rng, c: Vec2, half: Vec2, height: f32) {
        let neon = NEON[rng.below(NEON.len())];
        let g = self.highest(c, half);
        let y = g + height;
        for (along_x, side) in [(true, -1.0), (true, 1.0), (false, -1.0), (false, 1.0)] {
            let (lo, hi) = face(c, half, along_x, side, 0.08, 0.2);
            self.decor(Aabb::span(Vec3::new(lo.x, y - 0.4, lo.y), Vec3::new(hi.x, y - 0.22, hi.y)), neon);
        }
        if rng.chance(0.6) {
            let p = c + Vec2::new(0.0, -half.y - 1.2);
            self.lights.push(MapLight { at: Vec3::new(p.x, g + 3.2, p.y), paint: neon, intensity: 45_000.0, range: 10.0, dusk: true, ..Default::default() });
        }
    }

    /// The square in the middle: a plinth with a hologram ring turning over it.
    fn monument(&mut self, rng: &mut Rng, c: Vec2) {
        self.ground_paint(c.x - 11.0, c.x + 11.0, c.y - 11.0, c.y + 11.0, Paint::Slate);
        self.areas.push(Area { lo: c - Vec2::splat(11.0), hi: c + Vec2::splat(11.0), kind: AreaKind::Plaza });
        let g = self.ground_at(c);
        self.solid(Aabb::span(Vec3::new(c.x - 2.2, g - 0.2, c.y - 2.2), Vec3::new(c.x + 2.2, g + 1.1, c.y + 2.2)), Paint::Iron);
        self.solid(Aabb::span(Vec3::new(c.x - 0.5, g + 1.1, c.y - 0.5), Vec3::new(c.x + 0.5, g + 5.5, c.y + 0.5)), Paint::Steel);
        let neon = NEON[rng.below(NEON.len())];
        for (r, y) in [(2.6, 6.2), (1.8, 7.4), (1.0, 8.4)] {
            for (dx, dz, ax) in [(0.0, -r, true), (0.0, r, true), (-r, 0.0, false), (r, 0.0, false)] {
                let half = if ax { Vec3::new(r, 0.06, 0.06) } else { Vec3::new(0.06, 0.06, r) };
                let at = Vec3::new(c.x + dx, g + y, c.y + dz);
                self.decor(Aabb::span(at - half, at + half), neon);
            }
        }
        self.lights.push(MapLight { at: Vec3::new(c.x, g + 7.0, c.y), paint: neon, intensity: 90_000.0, range: 16.0, ..Default::default() });
        // Low planters round it to fight from.
        for (dx, dz) in [(-7.0, -7.0), (7.0, -7.0), (-7.0, 7.0), (7.0, 7.0)] {
            let p = c + Vec2::new(dx, dz);
            self.solid(Aabb::span(Vec3::new(p.x - 1.4, g - 0.2, p.y - 0.6), Vec3::new(p.x + 1.4, g + super::COVER_HEIGHT - 0.2, p.y + 0.6)), Paint::Concrete);
        }
    }

    /// A pocket plaza: paving, a water feature, planters and a kiosk.
    fn pocket_plaza(&mut self, rng: &mut Rng, c: Vec2) {
        self.ground_paint(c.x - 10.0, c.x + 10.0, c.y - 10.0, c.y + 10.0, Paint::Slate);
        self.areas.push(Area { lo: c - Vec2::splat(10.0), hi: c + Vec2::splat(10.0), kind: AreaKind::Plaza });
        let g = self.ground_at(c);
        for _ in 0..4 {
            let p = c + Vec2::new(rng.range(-7.0, 7.0), rng.range(-7.0, 7.0));
            if self.occupied(p, 2.0) {
                continue;
            }
            let along = rng.chance(0.5);
            let half = if along { Vec2::new(1.6, 0.6) } else { Vec2::new(0.6, 1.6) };
            self.solid(Aabb::span(Vec3::new(p.x - half.x, g - 0.2, p.y - half.y), Vec3::new(p.x + half.x, g + super::COVER_HEIGHT - 0.1, p.y + half.y)), Paint::Concrete);
            self.decor(Aabb::span(Vec3::new(p.x - half.x + 0.15, g + super::COVER_HEIGHT - 0.1, p.y - half.y + 0.15), Vec3::new(p.x + half.x - 0.15, g + super::COVER_HEIGHT, p.y + half.y - 0.15)), Paint::Leaf);
        }
        // A kiosk with a lit screen.
        let k = c + Vec2::new(rng.range(-3.0, 3.0), rng.range(-3.0, 3.0));
        if !self.occupied(k, 1.6) {
            self.solid(Aabb::span(Vec3::new(k.x - 0.7, g - 0.2, k.y - 0.4), Vec3::new(k.x + 0.7, g + 2.3, k.y + 0.4)), Paint::Steel);
            self.decor(Aabb::span(Vec3::new(k.x - 0.55, g + 0.8, k.y - 0.43), Vec3::new(k.x + 0.55, g + 2.0, k.y - 0.4)), NEON[rng.below(NEON.len())]);
        }
    }

    /// A car park: marked bays and a row of parked cars each side.
    fn car_park(&mut self, rng: &mut Rng, c: Vec2) {
        self.ground_paint(c.x - 10.0, c.x + 10.0, c.y - 9.0, c.y + 9.0, Paint::Steel);
        self.areas.push(Area { lo: c - Vec2::new(10.0, 9.0), hi: c + Vec2::new(10.0, 9.0), kind: AreaKind::Parking });
        for i in 0..6 {
            for row in [-4.5, 4.5] {
                if rng.chance(0.5) {
                    let p = c + Vec2::new(-8.0 + i as f32 * 3.2, row);
                    self.clutter.push(super::Clutter { kind: super::ClutterKind::Car, pos: Vec3::new(p.x, self.ground_at(p), p.y), turned: false });
                }
            }
        }
    }

    /// A landing pad on a lot: returns the middle of the pad.
    fn landing_pad(&mut self, c: Vec2) -> Vec3 {
        let g = self.ground_at(c);
        self.pad_marks(c, g);
        // Low blast walls at two corners: somewhere to hold the pad from.
        for (dx, dz) in [(-PAD_HALF - 1.2, -PAD_HALF + 2.0), (PAD_HALF + 1.2, PAD_HALF - 2.0)] {
            let p = c + Vec2::new(dx, dz);
            self.solid(Aabb::span(Vec3::new(p.x - 0.4, g - 0.2, p.y - 2.2), Vec3::new(p.x + 0.4, g + super::COVER_HEIGHT, p.y + 2.2)), Paint::Concrete);
        }
        Vec3::new(c.x, g, c.y)
    }

    /// A pad's paint: a square with a ring and an H, lights at the corners.
    fn pad_marks(&mut self, c: Vec2, g: f32) {
        self.ground_paint(c.x - PAD_HALF, c.x + PAD_HALF, c.y - PAD_HALF, c.y + PAD_HALF, Paint::Steel);
        self.areas.push(Area { lo: c - Vec2::splat(PAD_HALF), hi: c + Vec2::splat(PAD_HALF), kind: AreaKind::Plaza });
        let y = g + 0.03;
        let flat = |x0: f32, x1: f32, z0: f32, z1: f32| Aabb::span(Vec3::new(c.x + x0, y, c.y + z0), Vec3::new(c.x + x1, y + 0.02, c.y + z1));
        // The H.
        for b in [flat(-2.6, -1.8, -3.2, 3.2), flat(1.8, 2.6, -3.2, 3.2), flat(-1.8, 1.8, -0.4, 0.4)] {
            self.decor(b, Paint::Cream);
        }
        // The ring, as four bars.
        let r = 6.2;
        for b in [flat(-r, r, -r - 0.3, -r), flat(-r, r, r, r + 0.3), flat(-r - 0.3, -r, -r, r), flat(r, r + 0.3, -r, r)] {
            self.decor(b, Paint::Mustard);
        }
        for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let p = c + Vec2::new(dx, dz) * (PAD_HALF - 0.4);
            self.decor(Aabb::span(Vec3::new(p.x - 0.2, g, p.y - 0.2), Vec3::new(p.x + 0.2, g + 0.3, p.y + 0.2)), Paint::Green);
        }
        self.lights.push(MapLight { at: Vec3::new(c.x, g + 4.0, c.y), paint: Paint::Green, intensity: 50_000.0, range: 14.0, dusk: true, ..Default::default() });
    }
}

/// The face of a box on one side: its two ends, pushed out `out` and trimmed `inset` at the ends.
fn face(c: Vec2, half: Vec2, along_x: bool, side: f32, out: f32, inset: f32) -> (Vec2, Vec2) {
    if along_x {
        let z = c.y + side * (half.y + out);
        (Vec2::new(c.x - half.x + inset, z - 0.02), Vec2::new(c.x + half.x - inset, z + 0.02))
    } else {
        let x = c.x + side * (half.x + out);
        (Vec2::new(x - 0.02, c.y - half.y + inset), Vec2::new(x + 0.02, c.y + half.y - inset))
    }
}
