//! Fixed transport maps built from shared OPNIX terrain and collision.

use super::{COVER_HEIGHT, MapLight, MapSize, World};
use crate::{collide::Aabb, model::Paint, rng::Rng};
use glam::{Vec2, Vec3};

impl World {
    pub(super) fn shipyard_height(&self, x: f32, z: f32) -> f32 {
        let land = self.square_land(x, z);
        if z < -8.0 {
            land.min(1.1 + (z + 8.0) * 1.25).max(-1.8)
        } else {
            land
        }
    }

    pub(super) fn shipyard(&mut self, rng: &mut Rng) {
        let quay = self.height(0.0, 0.0);
        let size = self.recipe.layout.size();
        let quay_edge = if size == MapSize::Large { 99.0 } else { 65.0 };
        self.transport_box([-quay_edge, quay - 1.8, -9.0], [quay_edge - 1.0, quay, 5.0], Paint::Concrete);
        for (x, z, width, depth, front) in [(-33.0, 29.0, 12.0, 8.0, 0), (29.0, 39.0, 15.0, 8.0, 0), (37.0, 17.0, 9.0, 5.0, 1)] {
            self.warehouse(rng, Vec2::new(x, z), Vec2::new(width, depth), front);
        }
        for (x, z, along, height) in [
            (-42.0, 8.0, true, 2), (-31.0, 8.0, true, 1), (-15.0, 17.0, false, 2),
            (-15.0, 34.0, false, 1), (0.0, 31.0, false, 2), (13.0, 18.0, false, 1),
            (48.0, 4.0, false, 2), (48.0, 26.0, false, 1), (-8.0, 47.0, true, 1),
        ] {
            self.container(rng, Vec2::new(x, z), along, height);
        }
        let deck = quay + 2.8;
        self.cargo_ship([-39.0, 18.0], -29.0, 7.5, deck, Paint::Teal);
        self.cargo_ship([31.0, 54.0], -25.0, 5.0, deck, Paint::Steel);
        for x in [-29.0, 10.0, 44.0] {
            let end = if x > 30.0 { -20.2 } else { -21.7 };
            self.transport_stairs(x, 1.65, -8.5, end, quay, deck, Paint::Iron);
            let lower = end.min(-8.5);
            for side in [-1.0, 1.0] {
                let rail = x + side * 1.7;
                for i in 1..=8 {
                    let t = (i as f32 - 0.5) / 8.0;
                    let at = -8.5 + (end + 8.5) * t;
                    let height = quay + (deck - quay) * t;
                    self.transport_box([rail - 0.06, height - 0.22, at - 0.09], [rail + 0.06, height + 0.9, at + 0.09], Paint::Metal);
                    self.decor(Aabb::span(Vec3::new(rail - 0.09, height + 0.85, at - (-8.5 - lower) / 16.0), Vec3::new(rail + 0.09, height + 0.93, at + (-8.5 - lower) / 16.0)), Paint::Gold);
                }
            }
        }
        // Two fixed gantries break the sightline along the quay.
        for (x, shift) in [(-17.0, 4.0), (25.0, -3.0)] {
            for dx in [-2.5, 2.5] {
                self.transport_box([x + dx - 0.4, quay - 0.2, -6.0], [x + dx + 0.4, quay + 13.7, -5.2], Paint::Rust);
                self.transport_box([x + dx - 0.4, quay - 0.2, 0.2], [x + dx + 0.4, quay + 13.1, 1.0], Paint::Rust);
                self.transport_box([x + dx - 0.24, quay + 12.4, -18.0], [x + dx + 0.24, quay + 13.2, 1.4], Paint::Gold);
            }
            self.transport_box([x - 2.9, quay + 12.9, -17.0], [x + 2.9, quay + 13.8, -15.6], Paint::Steel);
            self.decor(Aabb::new(Vec3::new(x + shift * 0.15, quay + 9.4, -16.2), Vec3::new(0.04, 3.6, 0.04)), Paint::Dark);
            self.transport_box([x - 0.65, quay + 5.7, -16.7], [x + 0.65, quay + 6.1, -15.7], Paint::Steel);
            let at = Vec3::new(x, quay + 12.6, -16.3);
            self.decor(Aabb::new(at, Vec3::new(1.05, 0.12, 0.42)), Paint::Spark);
            self.lights.push(MapLight { at: at - Vec3::Y * 0.2, paint: Paint::Spark, intensity: 200_000.0, range: 16.0, ..Default::default() });
        }
        if size == MapSize::Large {
            for (x, z, front) in [(-74.0, 27.0, 0), (73.0, 39.0, 1), (-52.0, 64.0, 3)] {
                self.warehouse(rng, Vec2::new(x, z), Vec2::new(11.0, 8.0), front);
            }
            for (x, z, along) in [(-83.0, 4.0, false), (-59.0, 13.0, true), (67.0, 11.0, false), (82.0, 57.0, true)] {
                self.container(rng, Vec2::new(x, z), along, 2);
                self.waypoints.push(self.ground(x + 5.0, z + 5.0));
            }
        }
        // Loading lanes connect the outer warehouses to the main quay.
        for (x, z) in [(-43.0, 46.0), (15.0, 46.0), (39.0, 3.0)] {
            self.freight_pallet(x, z, Paint::Wood);
        }
        if size == MapSize::Large {
            for (x, z) in [(-84.0, 48.0), (-32.0, 68.0), (18.0, 67.0), (60.0, 63.0), (83.0, 31.0)] {
                self.container(rng, Vec2::new(x, z), true, 1);
                self.freight_pallet(x + 8.0, z - 4.0, Paint::Rust);
                self.waypoints.push(self.ground(x, z - 5.0));
            }
            self.warehouse(rng, Vec2::new(15.0, 85.0), Vec2::new(11.0, 6.5), 2);
        }
        let base = match size { MapSize::Small => 55.0, MapSize::Medium => 60.0, MapSize::Large => 101.0 };
        self.team_bases(base, 18.0, Paint::Steel);
        self.waypoints.extend([
            Vec3::new(-34.0, quay, -3.0), Vec3::new(19.0, quay, -3.0),
            Vec3::new(-29.0, deck, -26.0), Vec3::new(10.0, deck, -26.0),
            Vec3::new(42.0, deck, -25.0), self.ground(-5.0, 10.0),
            self.ground(-22.0, 46.0), self.ground(16.0, 28.0), self.ground(43.0, 48.0),
        ]);
    }

    fn cargo_ship(&mut self, [stern, bow]: [f32; 2], z: f32, half_width: f32, deck: f32, paint: Paint) {
        self.transport_box([stern, -2.2, z - half_width], [bow - 4.0, deck, z + half_width], paint);
        self.transport_box([bow - 4.0, -2.0, z - half_width * 0.76], [bow - 1.7, deck, z + half_width * 0.76], paint);
        self.transport_box([bow - 1.7, -1.7, z - half_width * 0.42], [bow, deck, z + half_width * 0.42], paint);
        for [x0, x1] in [[stern + 0.5, stern + 5.0], [stern + 14.0, bow - 17.0], [bow - 4.0, bow - 2.8]] {
            if x1 > x0 {
                self.transport_box([x0, deck, z + half_width - 0.17], [x1, deck + COVER_HEIGHT, z + half_width], Paint::Steel);
            }
        }
        self.transport_box([stern + 2.0, deck, z - half_width + 0.5], [stern + 7.0, deck + 3.3, z - 0.6], Paint::Bone);
        self.transport_box([stern + 3.3, deck + 3.3, z - half_width + 1.1], [stern + 6.0, deck + 4.6, z - 2.4], Paint::Steel);
        for x in [stern + 11.0, bow - 9.0] {
            self.transport_box([x - 2.5, deck, z - half_width + 0.6], [x + 2.5, deck + 2.5, z - half_width + 3.0], Paint::Rust);
        }
        let front = z - half_width + 0.48;
        self.decor(Aabb::span(Vec3::new(stern + 2.2, deck + 2.5, front - 0.04), Vec3::new(stern + 6.5, deck + 2.95, front + 0.02)), Paint::Screen);
    }

    pub(super) fn train_station(&mut self, rng: &mut Rng) {
        let size = self.recipe.layout.size();
        let ground = self.height(0.0, 0.0);
        let platform = ground + 0.75;
        for z in [-7.0, 8.0] {
            self.transport_box([-40.0, ground - 0.5, z - 2.9], [41.0, platform, z + 2.9], Paint::Concrete);
            for edge in [-2.65, 2.65] {
                self.decor(Aabb::new(Vec3::new(0.5, platform + 0.01, z + edge), Vec3::new(40.3, 0.014, 0.14)), Paint::Gold);
            }
            for x in [-40.0f32, 41.0] {
                let outside = x + x.signum() * 4.0;
                for i in 0..4 {
                    let start = outside + (x - outside) * (i as f32 * 0.25);
                    let end = outside + (x - outside) * ((i + 1) as f32 * 0.25);
                    let top = ground + (platform - ground) * ((i + 1) as f32 * 0.25);
                    self.transport_box([start, ground - 0.4, z - 1.6], [end, top, z + 1.6], Paint::Concrete);
                }
            }
        }
        let ties: i32 = if size == MapSize::Large { 73 } else { 44 };
        for z in [-15.0, 0.0, 16.0] {
            for rail in [-0.74, 0.74] {
                self.decor(Aabb::new(Vec3::new(0.0, ground + 0.027, z + rail), Vec3::new(ties as f32 * 1.28 + 1.68, 0.023, 0.06)), Paint::Iron);
            }
            for i in -ties..=ties {
                self.decor(Aabb::new(Vec3::new(i as f32 * 1.28, ground + 0.01, z), Vec3::new(0.16, 0.026, 1.2)), Paint::Wood);
            }
        }
        for (x, z, paint) in [(-25.0, 0.0, Paint::Coral), (-8.0, 0.0, Paint::Metal), (17.0, 0.0, Paint::Coral), (35.0, 16.0, Paint::Teal), (18.0, 16.0, Paint::Metal), (-24.0, -15.0, Paint::Steel)] {
            self.train_car(x, z, ground, paint);
        }
        self.warehouse(rng, Vec2::new(-24.0, 28.0), Vec2::new(16.0, 7.0), 0);
        self.warehouse(rng, Vec2::new(22.0, -29.0), Vec2::new(13.0, 7.0), 3);
        for x in [-38.0, -26.0, -18.0, -10.0] {
            self.transport_box([x - 0.22, ground - 0.3, 18.8], [x + 0.22, ground + 3.7, 19.25], Paint::Steel);
        }
        self.transport_box([-39.9, ground + 3.6, 18.3], [-36.0, ground + 3.92, 22.5], Paint::Steel);
        self.transport_box([-32.0, ground + 3.6, 18.3], [-8.1, ground + 3.92, 22.5], Paint::Steel);
        self.decor(Aabb::new(Vec3::new(-24.0, ground + 3.3, 18.65), Vec3::new(3.1, 0.28, 0.04)), Paint::Blue);
        for x in [-30.0, -24.0, -18.0, -12.0] {
            let at = Vec3::new(x, ground + 3.58, 20.4);
            self.decor(Aabb::new(at, Vec3::new(1.35, 0.04, 0.21)), Paint::White);
            self.lights.push(MapLight { at: at - Vec3::Y * 0.15, paint: Paint::White, intensity: 64_000.0, range: 8.5, ..Default::default() });
        }
        let bridge = ground + 4.65;
        for x in [-34.0, 4.0] {
            let width = 1.45;
            self.transport_box([x - width, bridge - 0.24, -13.0], [x + width, bridge, 13.0], Paint::Iron);
            for side in [-1.0, 1.0] {
                let rail = x + side * (width - 0.12);
                self.transport_box([rail - 0.07, bridge, -13.0], [rail + 0.07, bridge + 0.9, 13.0], Paint::Steel);
            }
            for direction in [-1.0, 1.0] {
                self.transport_stairs(x, width, 22.0 * direction, 13.0 * direction, ground, bridge, Paint::Iron);
            }
        }
        if size == MapSize::Large {
            for (x, z, paint) in [(-70.0, -15.0, Paint::Steel), (-84.0, 16.0, Paint::Teal), (66.0, 0.0, Paint::Coral), (84.0, 16.0, Paint::Metal)] {
                self.train_car(x, z, ground, paint);
                self.waypoints.push(self.ground(x + 1.0, z + 5.0));
            }
            self.warehouse(rng, Vec2::new(-66.0, -33.0), Vec2::new(13.0, 8.0), 3);
            self.warehouse(rng, Vec2::new(76.0, 36.0), Vec2::new(14.0, 8.0), 1);
        }
        // Ticket shelters and benches face the platforms; freight stays on the sidings.
        for (x, z) in [(-20.0, -27.0), (21.0, 28.0)] { self.waiting_shelter(x, z); }
        if size == MapSize::Large {
            for (x, z) in [(-84.0, -46.0), (-43.0, 49.0), (30.0, -44.0), (79.0, -41.0)] {
                self.waiting_shelter(x, z);
                self.freight_pallet(x + 6.0, z + 5.5, Paint::Wood);
                self.waypoints.push(self.ground(x + 2.5, z + 3.5));
            }
            self.warehouse(rng, Vec2::new(2.0, 60.0), Vec2::new(14.0, 6.5), 2);
            self.warehouse(rng, Vec2::new(-26.0, -61.0), Vec2::new(9.0, 6.0), 0);
        }
        let base = match size { MapSize::Small => 53.0, MapSize::Medium => 63.0, MapSize::Large => 101.0 };
        self.team_bases(base, 0.0, Paint::Concrete);
        self.waypoints.extend([
            Vec3::new(-28.0, platform, -7.0), Vec3::new(-10.0, platform, 8.0),
            Vec3::new(12.0, platform, 8.0), Vec3::new(28.0, platform, -7.0),
            Vec3::new(-34.0, bridge, 1.5), Vec3::new(4.0, bridge, -1.0),
            self.ground(-46.0, 10.0), self.ground(42.5, -14.0), self.ground(-23.0, -22.5),
        ]);
    }

    fn train_car(&mut self, x: f32, z: f32, y: f32, paint: Paint) {
        let end = [x - 7.6, x + 7.6];
        let side = [z - 1.35, z + 1.35];
        self.transport_box([end[0], y + 0.03, side[0]], [end[1], y + 0.76, side[1]], Paint::Steel);
        self.transport_box([end[0], y + 3.0, side[0]], [end[1], y + 3.28, side[1]], Paint::Metal);
        for edge in side {
            for [start, finish] in [[end[0], x - 4.1], [x - 2.45, x + 2.4], [x + 4.1, end[1]]] {
                self.transport_box([start, y + 0.77, edge - 0.07], [finish, y + 1.74, edge + 0.07], paint);
                self.transport_box([start, y + 2.55, edge - 0.065], [finish, y + 3.0, edge + 0.065], paint);
                self.decor(Aabb::new(Vec3::new((start + finish) * 0.5, y + 1.62, edge), Vec3::new((finish - start) * 0.5, 0.055, 0.081)), Paint::Gold);
            }
            let outside = (edge - z).signum();
            for gap in [x - 3.25, x + 3.25] {
                self.transport_stairs(gap, 0.8, edge + outside * 1.1, edge - outside * 0.04, y, y + 0.75, Paint::Iron);
            }
        }
        for at in end {
            self.transport_box([at - 0.08, y + 0.76, side[0]], [at + 0.08, y + 3.0, side[1]], paint);
        }
    }

    pub(super) fn freight_pallet(&mut self, x: f32, z: f32, paint: Paint) {
        let y = self.height(x, z);
        self.transport_box([x-1.7,y-0.15,z-0.95], [x+1.7,y+0.16,z+0.95], Paint::Wood);
        for dx in [-0.83, 0.83] {
            self.transport_box([x+dx-0.77,y+0.16,z-0.77], [x+dx+0.77,y+1.17,z+0.77], paint);
            self.decor(Aabb::new(Vec3::new(x+dx,y+0.68,z+0.78), Vec3::new(0.09,0.50,0.018)), Paint::Iron);
        }
        self.transport_box([x-1.48,y+1.17,z-0.67], [x-0.18,y+1.97,z+0.67], paint);
    }

    pub(super) fn waiting_shelter(&mut self, x: f32, z: f32) {
        let y = self.height(x, z);
        for dx in [-2.8, 2.8] {
            self.transport_box([x+dx-0.09,y-0.2,z-0.82], [x+dx+0.09,y+3.15,z-0.64], Paint::Iron);
        }
        self.transport_box([x-3.3,y+3.1,z-1.24], [x+3.3,y+3.27,z+1.18], Paint::Teal);
        self.transport_box([x-2.0,y+0.43,z-0.45], [x+2.0,y+0.57,z+0.18], Paint::Wood);
        for dx in [-1.55, 1.55] {
            self.transport_box([x+dx-0.12,y-0.18,z-0.36], [x+dx+0.12,y+0.44,z+0.08], Paint::Iron);
            self.transport_box([x+dx-0.055,y+0.43,z-0.51], [x+dx+0.055,y+1.06,z-0.41], Paint::Iron);
        }
        self.transport_box([x-2.0,y+0.72,z-0.54], [x+2.0,y+1.16,z-0.42], Paint::Wood);
        for dx in [-0.72, 0.72] {
            self.transport_box([x+dx-0.04,y+2.9,z-0.77], [x+dx+0.04,y+3.13,z-0.69], Paint::Iron);
        }
        self.decor(Aabb::new(Vec3::new(x,y+2.63,z-0.73), Vec3::new(1.04,0.32,0.08)), Paint::Screen);
        self.decor(Aabb::new(Vec3::new(x,y+2.67,z-0.64), Vec3::new(0.68,0.042,0.013)), Paint::Gold);
    }

    fn transport_stairs(&mut self, x: f32, half_width: f32, start: f32, end: f32, bottom: f32, top: f32, paint: Paint) {
        let steps = ((top - bottom) / 0.28).ceil().max(1.0) as usize;
        let rise = (top - bottom) / steps as f32;
        let tread = (end - start) / steps as f32;
        for step in 0..steps {
            let z = start + step as f32 * tread;
            let y = bottom + rise * (step as f32 + 1.0);
            self.transport_box([x - half_width, y - 0.35, z], [x + half_width, y, z + tread], paint);
        }
    }

    fn transport_box(&mut self, min: [f32; 3], max: [f32; 3], paint: Paint) {
        self.solid(Aabb::span(Vec3::from_array(min), Vec3::from_array(max)), paint);
    }
}
