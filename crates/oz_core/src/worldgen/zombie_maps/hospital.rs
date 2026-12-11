//! Hollowmere Hospital: a derelict hospital on a fog-bound hill, three storeys of it.
//!
//! You start in the reception hall. Round it on the ground floor sit the west ward, the
//! emergency room, the morgue and the boiler room; in the middle a grand staircase climbs a
//! double-height hall to a landing. Upstairs are surgery, the children's ward, the isolation
//! cells, the records office and the chapel over reception. A caged stair in the records
//! office climbs to the roof, where the reforge stands by a wrecked helicopter on the helipad.
//! Two more stairs behind buyable doors (in the morgue and the boiler room) make loops
//! between the floors, so a squad always has a way round.
//!
//! Husks only come in through the ground floor's windows; upstairs they come up the stairs.

use super::{Cut, DOORWAY, EVERY_LEVEL, HordeLayout, HordeZone, T, perk_id};
use crate::{collide::Aabb, kit::gun, model::Paint, rng::Rng, worldgen::World};
use glam::{Vec2, Vec3};

/// Ground height of the hospital grounds.
pub(super) const HOSPITAL_GROUND: f32 = 0.5;
/// Floor of the upper storey and of the roof, above the ground.
const UP: f32 = 4.0;
const ROOF: f32 = 8.0;
/// Underside of each floor slab, above the floor below.
const CEILING: f32 = 3.75;

impl World {
    pub(in crate::worldgen) fn hospital(&mut self, rng: &mut Rng) {
        let g = HOSPITAL_GROUND;
        let (f2, roof) = (g + UP, g + ROOF);
        let mut lay = HordeLayout { name: "HOLLOWMERE HOSPITAL", ground: g, ..Default::default() };
        use Cut::{Door, Window};
        let v = Vec2::new;
        let ground_floor = (f32::MIN, g + 3.0);
        let upstairs = (g + 3.0, g + 7.0);
        lay.zones = vec![
            HordeZone { name: "RECEPTION", rect: (-12.0, 12.0, -24.0, -8.0), levels: ground_floor },
            HordeZone { name: "WEST WARD", rect: (-36.0, -12.0, -24.0, 0.0), levels: ground_floor },
            HordeZone { name: "EMERGENCY", rect: (12.0, 36.0, -24.0, 0.0), levels: ground_floor },
            HordeZone { name: "MORGUE", rect: (-36.0, -12.0, 0.0, 24.0), levels: ground_floor },
            HordeZone { name: "BOILER ROOM", rect: (12.0, 36.0, 0.0, 24.0), levels: ground_floor },
            HordeZone { name: "GRAND STAIRCASE", rect: (-12.0, 12.0, -8.0, 24.0), levels: (f32::MIN, g + 7.0) },
            HordeZone { name: "SURGERY", rect: (-36.0, -12.0, -24.0, 0.0), levels: upstairs },
            HordeZone { name: "CHILDREN'S WARD", rect: (12.0, 36.0, -24.0, 0.0), levels: upstairs },
            HordeZone { name: "ISOLATION", rect: (-36.0, -12.0, 0.0, 24.0), levels: upstairs },
            HordeZone { name: "RECORDS", rect: (12.0, 36.0, 0.0, 24.0), levels: upstairs },
            HordeZone { name: "CHAPEL", rect: (-12.0, 12.0, -24.0, -8.0), levels: upstairs },
            HordeZone { name: "ROOFTOP", rect: (-36.0, 36.0, -24.0, 24.0), levels: (g + 7.0, f32::MAX) },
        ];
        debug_assert!(lay.zones.iter().all(|z| z.levels != EVERY_LEVEL));

        // Floors: grimy tiles and linoleum downstairs, carpet in the chapel, tar on the roof.
        let downstairs = [Paint::Tile, Paint::Lino, Paint::Tile, Paint::Slate, Paint::Concrete, Paint::Tile];
        for (zone, paint) in lay.zones[..6].iter().zip(downstairs) {
            let (x0, x1, z0, z1) = zone.rect;
            self.flat(x0, x1, z0, z1, g + 0.002, paint);
        }
        for (rect, paint) in [((-36.0, -12.0, -24.0, 24.0), Paint::Lino), ((12.0, 36.0, -24.0, 24.0), Paint::Tile), ((-12.0, 12.0, -24.0, -8.0), Paint::Carpet), ((-12.0, 12.0, 18.0, 24.0), Paint::Planks)] {
            let (x0, x1, z0, z1) = rect;
            self.flat(x0, x1, z0, z1, f2 + 0.002, paint);
        }

        // The shell: outer walls up past the roof (its parapet), windows on the ground floor
        // only. Outside is the positive side on the north and east.
        let outer = ROOF + 1.1;
        let shell = Paint::Concrete;
        self.zline(&mut lay, v(-36.0, -24.0), v(36.0, -24.0), outer, &[Window(-32.0, 1, -1.0), Window(-24.0, 1, -1.0), Window(-16.0, 1, -1.0), Window(-9.0, 0, -1.0), Window(-3.0, 0, -1.0), Window(3.0, 0, -1.0), Window(9.0, 0, -1.0), Window(16.0, 2, -1.0), Window(24.0, 2, -1.0), Window(32.0, 2, -1.0)], shell);
        self.zline(&mut lay, v(-36.0, 24.0), v(36.0, 24.0), outer, &[Window(-32.0, 3, 1.0), Window(-24.0, 3, 1.0), Window(-16.0, 3, 1.0), Window(-9.0, 5, 1.0), Window(-3.0, 5, 1.0), Window(3.0, 5, 1.0), Window(9.0, 5, 1.0), Window(16.0, 4, 1.0), Window(24.0, 4, 1.0), Window(32.0, 4, 1.0)], shell);
        self.zline(&mut lay, v(-36.0, -24.0), v(-36.0, 24.0), outer, &[Window(-20.0, 1, -1.0), Window(-12.0, 1, -1.0), Window(-4.0, 1, -1.0), Window(4.0, 3, -1.0), Window(9.0, 3, -1.0), Window(21.0, 3, -1.0)], shell);
        self.zline(&mut lay, v(36.0, -24.0), v(36.0, 24.0), outer, &[Window(-20.0, 2, 1.0), Window(-12.0, 2, 1.0), Window(-4.0, 2, 1.0), Window(4.0, 4, 1.0), Window(9.0, 4, 1.0), Window(21.0, 4, 1.0)], shell);
        self.hospital_facade(g);

        // Ground-floor walls, up to the slab.
        let plaster = Paint::Cream;
        self.zline(&mut lay, v(-12.0, -24.0), v(-12.0, 24.0), CEILING, &[Door(-16.0, 2.4), Door(12.0, 2.4)], plaster);
        self.zline(&mut lay, v(12.0, -24.0), v(12.0, 24.0), CEILING, &[Door(-16.0, 2.4), Door(12.0, 2.4)], plaster);
        self.zline(&mut lay, v(-36.0, 0.0), v(-12.0, 0.0), CEILING, &[Door(-24.0, 2.4)], plaster);
        self.zline(&mut lay, v(12.0, 0.0), v(36.0, 0.0), CEILING, &[Door(24.0, 2.4)], plaster);
        self.zline(&mut lay, v(-12.0, -8.0), v(12.0, -8.0), CEILING, &[Door(0.0, 2.4)], plaster);

        // The upper storey's floor: one slab with the hall's void and three stairwells cut out
        // of it.
        let slab = |w: &mut World, x0: f32, x1: f32, z0: f32, z1: f32, y: f32| {
            w.solid(Aabb::span(Vec3::new(x0, y - 0.25, z0), Vec3::new(x1, y, z1)), Paint::Concrete);
        };
        for (x0, x1, z0, z1) in [
            (-36.0, 36.0, -24.0, -8.0),
            (-36.0, -12.0, -8.0, 12.0),
            (12.0, 36.0, -8.0, 12.0),
            (-36.0, -35.4, 12.0, 18.0),
            (-33.0, -12.0, 12.0, 18.0),
            (12.0, 33.0, 12.0, 18.0),
            (35.4, 36.0, 12.0, 18.0),
            (-36.0, -12.0, 18.0, 24.0),
            (12.0, 36.0, 18.0, 24.0),
            (-12.0, 12.0, 18.0, 24.0),
        ] {
            slab(self, x0, x1, z0, z1, f2);
        }
        // The roof, with the holes the two roof stairs come up through.
        for (x0, x1, z0, z1) in [(-36.0, -16.8, -24.0, 24.0), (-13.6, 13.6, -24.0, 24.0), (16.8, 36.0, -24.0, 24.0), (-16.8, -13.6, -24.0, 6.0), (-16.8, -13.6, 11.6, 24.0), (13.6, 16.8, -24.0, 6.0), (13.6, 16.8, 11.6, 24.0)] {
            slab(self, x0, x1, z0, z1, roof);
        }
        self.flat(-35.8, 35.8, -23.8, 23.8, roof + 0.002, Paint::Dark);

        // Upstairs walls.
        self.on_floor(&mut lay, f2, |w, lay| {
            w.zline(lay, v(-12.0, -24.0), v(-12.0, 24.0), CEILING, &[Door(-16.0, 2.4), Door(21.0, 2.4)], plaster);
            w.zline(lay, v(12.0, -24.0), v(12.0, 24.0), CEILING, &[Door(-16.0, 2.4), Door(21.0, 2.4)], plaster);
            w.zline(lay, v(-36.0, 0.0), v(-12.0, 0.0), CEILING, &[Door(-24.0, 2.4)], plaster);
            w.zline(lay, v(12.0, 0.0), v(36.0, 0.0), CEILING, &[Door(24.0, 2.4)], plaster);
            // The chapel's back wall looks over the hall through tall arched lights.
            w.zline(lay, v(-12.0, -8.0), v(12.0, -8.0), CEILING, &[], plaster);
        });
        for x in [-8.0, -4.0, 4.0, 8.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.6, f2 + 0.9, -8.23), Vec3::new(x + 0.6, f2 + 3.1, -7.77)), if x < 0.0 { Paint::Violet } else { Paint::Red });
            self.decor(Aabb::span(Vec3::new(x - 0.7, f2 + 3.1, -8.25), Vec3::new(x + 0.7, f2 + 3.25, -7.75)), Paint::Dark);
        }

        // Stairs: the grand stair to the landing, a stair behind a door in the morgue and in
        // the boiler room, and caged stairs from records and from isolation to the roof.
        self.steps_z(-3.0, 3.0, 18.0, -1.0, g, f2, (Paint::Slate, Paint::Carpet), Paint::Gold);
        self.stairs_z(-35.4, -33.0, 12.0, 1.0, g, f2);
        self.stairs_z(33.0, 35.4, 12.0, 1.0, g, f2);
        self.stairs_z(14.0, 16.4, 6.0, 1.0, f2, roof);
        self.stairs_z(-16.4, -14.0, 6.0, 1.0, f2, roof);
        // The landing's balustrade (both sides of the stair head), and the newel lamps.
        for (x0, x1) in [(-11.8, -3.0), (3.0, 11.8)] {
            self.solid(Aabb::span(Vec3::new(x0, f2, 17.96), Vec3::new(x1, f2 + 1.0, 18.04)), Paint::Wood);
            self.decor(Aabb::span(Vec3::new(x0, f2 + 0.95, 17.9), Vec3::new(x1, f2 + 1.05, 18.1)), Paint::Dark);
        }
        for x in [-3.2, 3.2] {
            self.solid(Aabb::span(Vec3::new(x - 0.2, g, 12.4), Vec3::new(x + 0.2, g + 1.3, 12.8)), Paint::Wood);
            self.decor(Aabb::new(Vec3::new(x, g + 1.45, 12.6), Vec3::splat(0.14)), Paint::Glow);
        }
        // The side stairwells: a cage wall on the room side and a door at the foot; on the
        // floor above, a tall guard round the hole (too tall to vault: you take the stairs).
        for side in [-1.0f32, 1.0] {
            let cage = side * 32.8;
            self.solid(Aabb::span(Vec3::new(cage - T * 0.5, g, 12.0), Vec3::new(cage + T * 0.5, g + CEILING, 18.2)), plaster);
            self.solid(Aabb::span(Vec3::new(side * 35.8 - if side < 0.0 { 0.0 } else { 0.4 }, g, 17.8), Vec3::new(side * 35.8 + if side < 0.0 { 0.4 } else { 0.0 }, g + CEILING, 18.2)), plaster);
            self.solid(Aabb::span(Vec3::new(side * 35.4 - if side < 0.0 { 0.0 } else { 2.4 }, g + DOORWAY, 17.8), Vec3::new(side * 35.4 + if side < 0.0 { 2.4 } else { 0.0 }, g + CEILING, 18.2)), plaster);
            self.solid(Aabb::span(Vec3::new(cage - 0.05, f2, 12.0), Vec3::new(cage + 0.05, f2 + 1.6, 18.0)), Paint::Steel);
            self.solid(Aabb::span(Vec3::new(side.min(0.0) * 35.8 + side.max(0.0) * 33.0, f2, 17.95), Vec3::new(side.min(0.0) * 33.0 + side.max(0.0) * 35.8, f2 + 1.6, 18.05)), Paint::Steel);
        }
        // Each roof stair's cage, with its door at the foot, and the hut over it on the roof.
        for side in [-1.0f32, 1.0] {
            let (a, b) = (side * 13.6, side * 16.8);
            let (lo, hi) = (a.min(b), a.max(b));
            for x in [lo, hi] {
                self.solid(Aabb::span(Vec3::new(x - T * 0.5, f2, 5.8), Vec3::new(x + T * 0.5, f2 + CEILING, 11.8)), plaster);
                self.solid(Aabb::span(Vec3::new(x - T * 0.5, roof, 5.8), Vec3::new(x + T * 0.5, roof + 2.9, 11.8)), Paint::Brick);
            }
            self.solid(Aabb::span(Vec3::new(lo - 0.2, f2, 5.6), Vec3::new(hi + 0.2, f2 + CEILING, 6.0)), plaster);
            self.solid(Aabb::span(Vec3::new(lo - 0.2, roof, 11.6), Vec3::new(hi + 0.2, roof + 2.9, 12.0)), Paint::Brick);
            self.decor(Aabb::span(Vec3::new(lo - 0.4, roof + 2.9, 5.6), Vec3::new(hi + 0.4, roof + 3.15, 12.2)), Paint::Dark);
            self.solid(Aabb::span(Vec3::new(lo + 0.2, f2 + DOORWAY, 11.6), Vec3::new(hi - 0.2, f2 + CEILING, 12.0)), plaster);
            self.decor(Aabb::new(Vec3::new(side * 15.2, roof + 2.6, 5.75), Vec3::new(0.35, 0.12, 0.05)), Paint::Green);
        }

        let doors = [
            (v(-12.0, -16.0), false, (0, 1), 750, false, g),
            (v(12.0, -16.0), false, (0, 2), 750, true, g),
            (v(0.0, -8.0), true, (0, 5), 1000, false, g),
            (v(-24.0, 0.0), true, (1, 3), 1000, true, g),
            (v(24.0, 0.0), true, (2, 4), 1000, false, g),
            (v(-12.0, 12.0), false, (3, 5), 1250, false, g),
            (v(12.0, 12.0), false, (4, 5), 1250, true, g),
            (v(-12.0, 21.0), false, (5, 8), 1250, false, f2),
            (v(12.0, 21.0), false, (5, 9), 1250, false, f2),
            (v(-34.2, 18.0), true, (3, 8), 1500, false, g),
            (v(34.2, 18.0), true, (4, 9), 1500, false, g),
            (v(-24.0, 0.0), true, (8, 6), 1500, true, f2),
            (v(24.0, 0.0), true, (9, 7), 1500, false, f2),
            (v(-12.0, -16.0), false, (6, 10), 2000, false, f2),
            (v(12.0, -16.0), false, (7, 10), 2000, true, f2),
            (v(15.2, 11.8), true, (9, 11), 2500, false, f2),
            (v(-15.2, 11.8), true, (8, 11), 2500, false, f2),
        ];
        for (at, along_x, zones, price, debris, floor) in doors {
            self.on_floor(&mut lay, floor, |w, lay| w.buy_door(lay, at, along_x, 2.4, zones, price, debris));
        }

        self.hospital_reception(&mut lay);
        self.hospital_ward(&mut lay, rng);
        self.hospital_emergency(&mut lay, rng);
        self.hospital_morgue(&mut lay);
        self.hospital_boiler(&mut lay);
        self.hospital_hall(&mut lay);
        self.hospital_surgery(&mut lay, f2);
        self.hospital_children(&mut lay, f2, rng);
        self.hospital_isolation(&mut lay, f2);
        self.hospital_records(&mut lay, f2, rng);
        self.hospital_chapel(&mut lay, f2);
        self.hospital_roof(&mut lay, roof);
        self.hospital_grounds(rng);

        self.spawn = Vec2::new(0.0, -19.0);
        self.waypoints_over(g, (-11.0, 11.0, -23.0, -9.0), 4.0);
        // The Lazarus Engine: its parts are in the morgue, the children's ward and the isolation
        // cells; it comes together on the chapel altar.
        self.wonder_parts(&mut lay, [(Vec2::new(-24.0, 14.0), 3), (Vec2::new(24.0, -14.0), 7), (Vec2::new(-24.0, 10.0), 8)], (Vec2::new(0.0, -8.2), 10, Some(Vec2::NEG_Y)));
        self.finish_horde(lay);
    }

    /// The outside of the shell: a plinth, floor bands, dark upstairs windows (a few lit),
    /// and the red cross over the front doors.
    fn hospital_facade(&mut self, g: f32) {
        let ring = |w: &mut World, y0: f32, y1: f32, out: f32, paint: Paint| w.ring(-36.2, 36.2, -24.2, 24.2, y0, y1, out, paint, [false; 4]);
        ring(self, g, g + 0.6, 0.12, Paint::Slate);
        ring(self, g + UP - 0.35, g + UP + 0.05, 0.1, Paint::Cream);
        ring(self, g + ROOF + 0.9, g + ROOF + 1.15, 0.12, Paint::Cream);
        // Upstairs windows on all four faces: dark glass with frames, one in five dimly lit.
        let mut k = 0;
        let mut pane = |w: &mut World, c: Vec3, along_x: bool| {
            k += 1;
            let glass = if k % 5 == 2 { Paint::Glow } else { Paint::Screen };
            let (half, frame) = if along_x { (Vec3::new(0.75, 0.75, 0.04), Vec3::new(0.85, 0.85, 0.03)) } else { (Vec3::new(0.04, 0.75, 0.75), Vec3::new(0.03, 0.85, 0.85)) };
            w.decor(Aabb::new(c, frame + Vec3::new(0.0, 0.0, 0.0)), Paint::Dark);
            w.decor(Aabb::new(c, half + if along_x { Vec3::Z * 0.02 } else { Vec3::X * 0.02 }), glass);
        };
        for i in 0..12 {
            let x = -33.0 + i as f32 * 6.0;
            for (z, s) in [(-24.0, -1.0), (24.0, 1.0)] {
                pane(self, Vec3::new(x, g + UP + 1.6, z + s * (T * 0.5 + 0.03)), true);
                pane(self, Vec3::new(x, g + UP + 1.6, z - s * (T * 0.5 + 0.03)), true);
            }
        }
        for i in 0..8 {
            let z = -21.0 + i as f32 * 6.0;
            for (x, s) in [(-36.0, -1.0), (36.0, 1.0)] {
                pane(self, Vec3::new(x + s * (T * 0.5 + 0.03), g + UP + 1.6, z), false);
                pane(self, Vec3::new(x - s * (T * 0.5 + 0.03), g + UP + 1.6, z), false);
            }
        }
        // The red cross over the entrance, and a canopy on posts.
        let face = -24.0 - T * 0.5 - 0.06;
        self.decor(Aabb::new(Vec3::new(0.0, g + 6.0, face), Vec3::new(1.4, 0.4, 0.05)), Paint::Red);
        self.decor(Aabb::new(Vec3::new(0.0, g + 6.0, face), Vec3::new(0.4, 1.4, 0.05)), Paint::Red);
        self.decor(Aabb::new(Vec3::new(0.0, g + 6.0, face + 0.02), Vec3::new(1.7, 1.7, 0.03)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(-11.0, g + 3.1, -29.0), Vec3::new(11.0, g + 3.35, -24.2)), Paint::Steel);
        for x in [-10.5, 10.5] {
            self.decor(Aabb::span(Vec3::new(x - 0.1, g, -28.8), Vec3::new(x + 0.1, g + 3.1, -28.6)), Paint::Dark);
        }
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(0.0, g + 6.5, -26.0), paint: Paint::Red, intensity: 40_000.0, range: 12.0, ..Default::default() });
    }

    /// A hospital bed: a frame, a stained mattress and a pillow, along x or z.
    fn hospital_bed(&mut self, c: Vec2, along_x: bool, floor: f32, sheet: Paint) {
        let (hx, hz) = if along_x { (1.0, 0.45) } else { (0.45, 1.0) };
        self.solid(Aabb::span(Vec3::new(c.x - hx, floor, c.y - hz), Vec3::new(c.x + hx, floor + 0.6, c.y + hz)), Paint::Steel);
        self.decor(Aabb::span(Vec3::new(c.x - hx + 0.05, floor + 0.6, c.y - hz + 0.05), Vec3::new(c.x + hx - 0.05, floor + 0.72, c.y + hz - 0.05)), sheet);
        let head = if along_x { Vec2::new(c.x - hx + 0.25, c.y) } else { Vec2::new(c.x, c.y - hz + 0.25) };
        self.decor(Aabb::new(Vec3::new(head.x, floor + 0.78, head.y), Vec3::new(if along_x { 0.15 } else { 0.3 }, 0.06, if along_x { 0.3 } else { 0.15 })), Paint::Cream);
        // The head rail, starting from the head-end corner either way.
        let rail = Vec3::new(c.x - hx, floor, c.y - hz);
        self.decor(Aabb::span(rail, rail + if along_x { Vec3::new(0.06, 1.0, hz * 2.0) } else { Vec3::new(hx * 2.0, 1.0, 0.06) }), Paint::Steel);
    }

    /// A drip stand: a pole on a foot with a bag hanging off it.
    fn drip(&mut self, p: Vec2, floor: f32) {
        self.decor(Aabb::span(Vec3::new(p.x - 0.03, floor, p.y - 0.03), Vec3::new(p.x + 0.03, floor + 1.9, p.y + 0.03)), Paint::Steel);
        self.decor(Aabb::span(Vec3::new(p.x - 0.25, floor, p.y - 0.25), Vec3::new(p.x + 0.25, floor + 0.04, p.y + 0.25)), Paint::Dark);
        self.decor(Aabb::new(Vec3::new(p.x + 0.12, floor + 1.7, p.y), Vec3::new(0.07, 0.12, 0.03)), Paint::Red);
    }

    /// A strip light on a ceiling at `y`, some dead and some lit.
    fn tube(&mut self, p: Vec2, y: f32, lit: bool) {
        self.decor(Aabb::span(Vec3::new(p.x - 0.7, y - 0.1, p.y - 0.12), Vec3::new(p.x + 0.7, y, p.y + 0.12)), Paint::Steel);
        self.decor(Aabb::span(Vec3::new(p.x - 0.62, y - 0.13, p.y - 0.06), Vec3::new(p.x + 0.62, y - 0.1, p.y + 0.06)), if lit { Paint::White } else { Paint::Dark });
    }

    /// A row of curtain rails and drawn curtains (half-open privacy screens) between beds.
    fn curtain(&mut self, a: Vec2, b: Vec2, floor: f32, paint: Paint) {
        let lo = a.min(b) - Vec2::splat(0.02);
        let hi = a.max(b) + Vec2::splat(0.02);
        self.decor(Aabb::span(Vec3::new(lo.x, floor + 2.4, lo.y), Vec3::new(hi.x, floor + 2.45, hi.y)), Paint::Steel);
        self.decor(Aabb::span(Vec3::new(lo.x, floor + 0.35, lo.y), Vec3::new(hi.x, floor + 2.35, hi.y)), paint);
    }

    fn hospital_reception(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // The front desk, a waiting area of chairs, a dead plant, a vending machine.
        self.solid(Aabb::span(Vec3::new(-4.0, g, -13.8), Vec3::new(4.0, g + 1.1, -12.8)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(-4.1, g + 1.1, -13.9), Vec3::new(4.1, g + 1.16, -12.7)), Paint::Cream);
        self.decor(Aabb::span(Vec3::new(-2.6, g + 1.16, -13.4), Vec3::new(-1.8, g + 1.7, -13.0)), Paint::Screen);
        self.decor(Aabb::span(Vec3::new(1.5, g + 1.16, -13.5), Vec3::new(2.3, g + 1.22, -13.0)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(-4.0, g + 2.5, -13.4), Vec3::new(4.0, g + 2.9, -13.3)), Paint::Navy);
        for row in 0..2 {
            let z = -20.5 + row as f32 * 2.2;
            for k in 0..6 {
                let x = -10.0 + k as f32 * 0.75;
                self.decor(Aabb::span(Vec3::new(x - 0.3, g + 0.42, z - 0.3), Vec3::new(x + 0.3, g + 0.5, z + 0.3)), Paint::Teal);
                self.decor(Aabb::span(Vec3::new(x - 0.3, g + 0.5, z + 0.22), Vec3::new(x + 0.3, g + 1.0, z + 0.3)), Paint::Teal);
            }
            self.solid(Aabb::span(Vec3::new(-10.35, g, z - 0.3), Vec3::new(-5.85, g + 0.42, z + 0.3)), Paint::Steel);
        }
        self.decor(Aabb::span(Vec3::new(9.0, g, -22.6), Vec3::new(9.6, g + 0.6, -22.0)), Paint::Rust);
        self.decor(Aabb::span(Vec3::new(9.1, g + 0.6, -22.5), Vec3::new(9.5, g + 1.3, -22.1)), Paint::Dark);
        for (x, lit) in [(-6.0, true), (0.0, false), (6.0, true)] {
            self.tube(Vec2::new(x, -16.0), g + CEILING, lit);
        }
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(0.0, g + 3.3, -16.0), paint: Paint::White, intensity: 26_000.0, range: 10.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(-11.8, -20.0), Vec2::X, gun::MACHINE_PISTOL, 600, 0);
        Self::wall_buy(lay, Vec2::new(11.8, -12.0), Vec2::NEG_X, gun::DMR, 500, 0);
        let m = self.machine(lay, Vec2::new(11.8, -20.5), Vec2::NEG_X, 0, perk_id::PATCH_UP, 2.2);
        lay.perks.push(m);
        lay.bench = Some(self.machine(lay, Vec2::new(-6.5, -8.2), Vec2::NEG_Y, 0, 0, 1.0));
        lay.mod_bench = Some(self.machine(lay, Vec2::new(6.5, -8.2), Vec2::NEG_Y, 0, 0, 1.0));
    }

    fn hospital_ward(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Two rows of beds facing each other down the ward, curtains between, drip stands.
        for k in 0..5 {
            let x = -32.0 + k as f32 * 3.6;
            if (x + 24.0).abs() < 1.5 {
                continue;
            }
            let sheet = if rng.below(4) == 0 { Paint::Coral } else { Paint::Cream };
            self.hospital_bed(Vec2::new(x, -21.5), false, g, sheet);
            if x < -20.0 {
                self.hospital_bed(Vec2::new(x, -3.0), false, g, Paint::Cream);
            }
            self.drip(Vec2::new(x + 0.9, -22.3), g);
            if k % 2 == 0 {
                self.curtain(Vec2::new(x + 1.6, -23.6), Vec2::new(x + 1.6, -19.8), g, Paint::Teal);
            }
        }
        for (x, lit) in [(-30.0, false), (-24.0, true), (-18.0, false)] {
            self.tube(Vec2::new(x, -12.0), g + CEILING, lit);
        }
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(-24.0, g + 3.3, -12.0), paint: Paint::White, intensity: 18_000.0, range: 9.0, ..Default::default() });
        self.horde_trap(lay, (-25.0, -15.0, -14.0, -9.5), Vec2::new(-12.2, -6.0), Vec2::NEG_X, 1);
        Self::wall_buy(lay, Vec2::new(-33.0, -0.2), Vec2::NEG_Y, gun::SMG, 1000, 1);
        Self::wall_buy(lay, Vec2::new(-35.8, -8.0), Vec2::X, gun::BREACHER, 1500, 1);
        let m = self.machine(lay, Vec2::new(-12.2, -2.0), Vec2::NEG_X, 1, perk_id::QUICKFIX, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-18.0, -0.2), Vec2::NEG_Y, 1, 0, 0.0);
        lay.crates.push(c);
    }

    fn hospital_emergency(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Triage bays behind curtains, gurneys left where they stood, a crash cart, the
        // nurses' station.
        for k in 0..4 {
            let z = -21.0 + k as f32 * 4.5;
            self.hospital_bed(Vec2::new(30.5, z), true, g, if k == 2 { Paint::Coral } else { Paint::Cream });
            self.curtain(Vec2::new(28.4, z - 2.0), Vec2::new(32.6, z - 2.0), g, Paint::Lino);
        }
        for (x, z) in [(20.0, -18.0), (25.0, -9.0)] {
            let gx = x + rng.range(-0.5, 0.5);
            self.solid(Aabb::span(Vec3::new(gx - 1.0, g, z - 0.35), Vec3::new(gx + 1.0, g + 0.85, z + 0.35)), Paint::Steel);
            self.decor(Aabb::span(Vec3::new(gx - 0.95, g + 0.85, z - 0.32), Vec3::new(gx + 0.95, g + 0.95, z + 0.32)), Paint::Coral);
        }
        // A supply crate dumped in the middle of the bay, red cross stencilled on its lid.
        self.solid(Aabb::span(Vec3::new(20.9, g, -14.6), Vec3::new(22.1, g + 1.0, -13.4)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(21.3, g + 1.0, -14.1), Vec3::new(21.7, g + 1.02, -13.9)), Paint::Red);
        self.decor(Aabb::span(Vec3::new(21.4, g + 1.0, -14.3), Vec3::new(21.6, g + 1.02, -13.7)), Paint::Red);
        self.solid(Aabb::span(Vec3::new(14.0, g, -6.5), Vec3::new(20.0, g + 1.1, -5.5)), Paint::Cream);
        self.decor(Aabb::span(Vec3::new(15.0, g + 1.1, -6.2), Vec3::new(15.8, g + 1.6, -5.8)), Paint::Screen);
        self.decor(Aabb::span(Vec3::new(22.5, g, -2.2), Vec3::new(23.3, g + 1.0, -1.4)), Paint::Red);
        self.decor(Aabb::span(Vec3::new(22.6, g + 1.0, -2.1), Vec3::new(23.2, g + 1.25, -1.5)), Paint::Screen);
        for (x, lit) in [(18.0, true), (24.0, false), (30.0, true)] {
            self.tube(Vec2::new(x, -12.0), g + CEILING, lit);
        }
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(24.0, g + 3.3, -12.0), paint: Paint::Red, intensity: 16_000.0, range: 10.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(30.0, -0.2), Vec2::NEG_Y, gun::CARBINE, 1200, 2);
        Self::wall_buy(lay, Vec2::new(35.8, -8.0), Vec2::NEG_X, gun::BURST, 1100, 2);
        let m = self.machine(lay, Vec2::new(12.2, -3.0), Vec2::X, 2, perk_id::HAIR_TRIGGER, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(18.0, -23.8), Vec2::Y, 2, 0, 0.0);
        lay.crates.push(c);
    }

    fn hospital_morgue(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // A wall of cold drawers (a few hanging open), steel tables with sheeted shapes, a
        // floor drain and green light.
        for col in 0..8 {
            for row in 0..3 {
                let x = -35.0 + col as f32 * 0.95;
                let y = g + 0.3 + row as f32 * 0.85;
                let open = (col * 3 + row) % 7 == 3;
                self.decor(Aabb::span(Vec3::new(x, y, 0.2), Vec3::new(x + 0.9, y + 0.8, if open { 1.3 } else { 0.45 })), Paint::Steel);
                self.decor(Aabb::span(Vec3::new(x + 0.35, y + 0.35, if open { 1.3 } else { 0.45 }), Vec3::new(x + 0.55, y + 0.45, if open { 1.36 } else { 0.5 })), Paint::Dark);
            }
        }
        self.solid(Aabb::span(Vec3::new(-35.1, g, 0.2), Vec3::new(-27.3, g + 0.3, 0.5)), Paint::Steel);
        for (x, z) in [(-28.0, 8.0), (-22.0, 8.0), (-28.0, 16.0)] {
            self.solid(Aabb::span(Vec3::new(x - 1.1, g, z - 0.5), Vec3::new(x + 1.1, g + 0.9, z + 0.5)), Paint::Steel);
            self.decor(Aabb::span(Vec3::new(x - 0.9, g + 0.9, z - 0.32), Vec3::new(x + 0.9, g + 1.12, z + 0.32)), Paint::Cream);
            self.decor(Aabb::new(Vec3::new(x - 0.75, g + 1.18, z), Vec3::new(0.16, 0.1, 0.2)), Paint::Cream);
        }
        self.flat(-26.0, -24.0, 11.0, 13.0, g + 0.006, Paint::Dark);
        self.tube(Vec2::new(-24.0, 8.0), g + CEILING, true);
        self.tube(Vec2::new(-24.0, 18.0), g + CEILING, false);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(-24.0, g + 3.3, 10.0), paint: Paint::Green, intensity: 16_000.0, range: 10.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(-12.2, 4.0), Vec2::NEG_X, gun::LEVER, 1000, 3);
        let m = self.machine(lay, Vec2::new(-20.0, 23.8), Vec2::NEG_Y, 3, perk_id::FLEETFOOT, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-16.0, 0.2), Vec2::Y, 3, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(-12.2, 7.5), Vec2::NEG_X, 3, g);
    }

    fn hospital_boiler(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // Two big boilers with their flues, pipe runs under the ceiling, laundry machines.
        for (x, z) in [(26.0, 18.0), (20.0, 18.0)] {
            self.solid(Aabb::span(Vec3::new(x - 1.3, g, z - 1.3), Vec3::new(x + 1.3, g + 2.6, z + 1.3)), Paint::Rust);
            self.decor(Aabb::span(Vec3::new(x - 1.35, g + 0.6, z - 1.35), Vec3::new(x + 1.35, g + 0.75, z + 1.35)), Paint::Copper);
            self.decor(Aabb::span(Vec3::new(x - 0.35, g + 2.6, z - 0.35), Vec3::new(x + 0.35, g + CEILING, z + 0.35)), Paint::Dark);
            self.decor(Aabb::span(Vec3::new(x - 0.4, g + 0.35, z - 1.36), Vec3::new(x + 0.4, g + 0.75, z - 1.3)), Paint::Glow);
        }
        for z in [3.0, 6.0] {
            self.decor(Aabb::span(Vec3::new(12.2, g + 3.2, z - 0.15), Vec3::new(35.8, g + 3.5, z + 0.15)), Paint::Copper);
        }
        for k in 0..4 {
            let z = 15.0 + k as f32 * 1.4;
            self.solid(Aabb::span(Vec3::new(12.2, g, z - 0.6), Vec3::new(13.4, g + 1.1, z + 0.6)), Paint::Cream);
            self.decor(Aabb::new(Vec3::new(13.42, g + 0.62, z), Vec3::new(0.02, 0.3, 0.3)), Paint::Screen);
        }
        self.flames.push(Vec3::new(26.0, g + 0.55, 16.6));
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(23.0, g + 2.0, 15.0), paint: Paint::Glow, intensity: 40_000.0, range: 12.0, ..Default::default() });
        self.horde_trap(lay, (16.0, 24.0, 7.0, 12.0), Vec2::new(12.2, 9.5), Vec2::X, 4);
        Self::wall_buy(lay, Vec2::new(12.2, 4.0), Vec2::X, gun::SHOTGUN, 900, 4);
        let m = self.machine(lay, Vec2::new(28.0, 23.8), Vec2::NEG_Y, 4, perk_id::SCRAP_MAGNET, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(18.0, 0.2), Vec2::Y, 4, 0, 0.0);
        lay.crates.push(c);
        lay.power = Some(self.machine(lay, Vec2::new(30.0, 0.2), Vec2::Y, 4, 0, 1.6));
    }

    fn hospital_hall(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // The double-height hall: a fallen chandelier, a weeping statue on a plinth, benches
        // along the walls, and a skylight's cold light.
        self.solid(Aabb::span(Vec3::new(-1.4, g, 3.6), Vec3::new(1.4, g + 0.35, 6.4)), Paint::Gold);
        for k in 0..6 {
            let a = k as f32 * std::f32::consts::TAU / 6.0;
            self.decor(Aabb::new(Vec3::new(a.cos() * 1.2, g + 0.5, 5.0 + a.sin() * 1.2), Vec3::new(0.08, 0.2, 0.08)), Paint::White);
        }
        self.solid(Aabb::span(Vec3::new(-0.8, g, -3.8), Vec3::new(0.8, g + 1.0, -2.2)), Paint::Slate);
        self.decor(Aabb::span(Vec3::new(-0.3, g + 1.0, -3.3), Vec3::new(0.3, g + 2.3, -2.7)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(-0.22, g + 2.3, -3.25), Vec3::new(0.22, g + 2.7, -2.85)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(-0.9, g + 1.7, -3.2), Vec3::new(-0.3, g + 2.4, -3.0)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(0.3, g + 1.7, -3.2), Vec3::new(0.9, g + 2.4, -3.0)), Paint::Bone);
        for (x, z) in [(-10.5, 3.5), (10.5, 3.0), (-10.5, 9.0), (10.5, 9.5)] {
            self.solid(Aabb::span(Vec3::new(x - 0.35, g, z - 1.0), Vec3::new(x + 0.35, g + 0.45, z + 1.0)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(-6.0, g + ROOF - 0.3, 2.0), Vec3::new(6.0, g + ROOF - 0.26, 14.0)), Paint::Screen);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(0.0, g + 6.5, 6.0), paint: Paint::Aether, intensity: 50_000.0, range: 16.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(-11.8, 0.0), Vec2::X, gun::BULLPUP, 1500, 5);
        Self::wall_buy(lay, Vec2::new(11.8, 6.0), Vec2::NEG_X, gun::CQB, 1300, 5);
        let m = self.machine(lay, Vec2::new(11.8, 0.0), Vec2::NEG_X, 5, perk_id::IRON_HIDE, 2.2);
        lay.perks.push(m);
        let f2 = lay.ground + UP;
        let c = self.machine_on(lay, Vec2::new(-7.0, 23.8), Vec2::NEG_Y, 5, 0, 0.0, f2);
        lay.crates.push(c);
    }

    fn hospital_surgery(&mut self, lay: &mut HordeLayout, f: f32) {
        // Operating tables under big theatre lamps, instrument trolleys, a viewing window.
        for (x, z) in [(-30.0, -14.0), (-20.0, -14.0)] {
            self.solid(Aabb::span(Vec3::new(x - 1.0, f, z - 0.4), Vec3::new(x + 1.0, f + 0.95, z + 0.4)), Paint::Steel);
            self.decor(Aabb::span(Vec3::new(x - 0.9, f + 0.95, z - 0.35), Vec3::new(x + 0.9, f + 1.05, z + 0.35)), Paint::Teal);
            self.decor(Aabb::span(Vec3::new(x - 0.05, f + 2.3, z - 0.05), Vec3::new(x + 0.05, f + CEILING, z + 0.05)), Paint::Steel);
            self.decor(Aabb::span(Vec3::new(x - 0.6, f + 2.2, z - 0.6), Vec3::new(x + 0.6, f + 2.35, z + 0.6)), Paint::Steel);
            self.decor(Aabb::span(Vec3::new(x - 0.5, f + 2.17, z - 0.5), Vec3::new(x + 0.5, f + 2.2, z + 0.5)), Paint::White);
            self.decor(Aabb::span(Vec3::new(x + 1.3, f, z + 0.6), Vec3::new(x + 2.0, f + 0.9, z + 1.1)), Paint::Steel);
            self.decor(Aabb::span(Vec3::new(x + 1.35, f + 0.9, z + 0.65), Vec3::new(x + 1.95, f + 0.93, z + 1.05)), Paint::Red);
        }
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(-25.0, f + 2.0, -14.0), paint: Paint::White, intensity: 30_000.0, range: 10.0, ..Default::default() });
        Self::wall_buy_on(lay, Vec2::new(-35.8, -6.0), Vec2::X, gun::BATTLE_RIFLE, 1700, 6, f);
        let m = self.machine_on(lay, Vec2::new(-24.0, -23.8), Vec2::Y, 6, perk_id::SPARE_SOCKET, 2.2, f);
        lay.perks.push(m);
        let c = self.machine_on(lay, Vec2::new(-12.2, -6.0), Vec2::NEG_X, 6, 0, 0.0, f);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(-35.8, -16.0), Vec2::X, 6, f);
    }

    fn hospital_children(&mut self, lay: &mut HordeLayout, f: f32, rng: &mut Rng) {
        // Little beds in a row, toy blocks scattered, a rocking horse, faded murals.
        for k in 0..6 {
            let x = 15.0 + k as f32 * 3.4;
            self.solid(Aabb::span(Vec3::new(x - 0.4, f, -23.6), Vec3::new(x + 0.4, f + 0.45, -22.0)), Paint::Steel);
            self.decor(Aabb::span(Vec3::new(x - 0.35, f + 0.45, -23.5), Vec3::new(x + 0.35, f + 0.55, -22.1)), [Paint::Coral, Paint::Mustard, Paint::Teal][k % 3]);
        }
        for _ in 0..14 {
            let p = Vec2::new(rng.range(15.0, 33.0), rng.range(-19.0, -6.0));
            let s = rng.range(0.08, 0.16);
            self.decor(Aabb::new(Vec3::new(p.x, f + s, p.y), Vec3::splat(s)), [Paint::Red, Paint::Blue, Paint::Mustard, Paint::Green][rng.below(4)]);
        }
        self.decor(Aabb::span(Vec3::new(28.0, f, -12.3), Vec3::new(29.4, f + 0.1, -11.7)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(28.2, f + 0.1, -12.15), Vec3::new(29.2, f + 0.75, -11.85)), Paint::Coral);
        self.decor(Aabb::span(Vec3::new(29.0, f + 0.75, -12.1), Vec3::new(29.4, f + 1.05, -11.9)), Paint::Coral);
        for (x, paint) in [(18.0, Paint::Mustard), (24.0, Paint::Teal), (30.0, Paint::Coral)] {
            self.decor(Aabb::span(Vec3::new(x - 1.5, f + 1.0, -0.25), Vec3::new(x + 1.5, f + 2.6, -0.22)), paint);
        }
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(24.0, f + 2.8, -12.0), paint: Paint::Violet, intensity: 14_000.0, range: 10.0, ..Default::default() });
        Self::wall_buy_on(lay, Vec2::new(35.8, -12.0), Vec2::NEG_X, gun::PDW, 1200, 7, f);
        self.relay(lay, Vec2::new(18.0, -0.2), Vec2::NEG_Y, 7, f);
    }

    fn hospital_isolation(&mut self, lay: &mut HordeLayout, f: f32) {
        // Padded cells along the west wall, their doors hanging open, a corridor of flickering
        // light, scratch marks.
        for k in 0..4 {
            let z = 3.0 + k as f32 * 4.4;
            if z > 11.0 && z < 19.0 {
                continue;
            }
            self.solid(Aabb::span(Vec3::new(-31.5, f, z - 0.1), Vec3::new(-27.0, f + 2.6, z + 0.1)), Paint::Cream);
            self.solid(Aabb::span(Vec3::new(-31.5, f, z + 3.0), Vec3::new(-27.0, f + 2.6, z + 3.2)), Paint::Cream);
            self.decor(Aabb::span(Vec3::new(-35.7, f + 0.1, z + 0.15), Vec3::new(-35.6, f + 2.4, z + 2.95)), Paint::Bone);
            self.decor(Aabb::span(Vec3::new(-27.0, f, z + 0.1), Vec3::new(-26.9, f + 2.4, z + 1.2)), Paint::Steel);
        }
        self.decor(Aabb::span(Vec3::new(-35.75, f + 1.2, 4.0), Vec3::new(-35.7, f + 1.9, 5.4)), Paint::Red);
        self.tube(Vec2::new(-24.0, 6.0), f + CEILING, true);
        self.tube(Vec2::new(-24.0, 20.0), f + CEILING, false);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(-22.0, f + 3.0, 10.0), paint: Paint::Aether, intensity: 14_000.0, range: 10.0, ..Default::default() });
        Self::wall_buy_on(lay, Vec2::new(-12.2, 16.0), Vec2::NEG_X, gun::DRUM_SMG, 1500, 8, f);
    }

    fn hospital_records(&mut self, lay: &mut HordeLayout, f: f32, rng: &mut Rng) {
        // Rows of tall filing cabinets, drawers pulled out, paper everywhere, a desk with a
        // typewriter and a lamp still on.
        for row in 0..3 {
            let z = 14.0 + row as f32 * 3.0;
            self.solid(Aabb::span(Vec3::new(19.0, f, z - 0.35), Vec3::new(30.0, f + 2.1, z + 0.35)), Paint::Steel);
            for k in 0..10 {
                if rng.below(3) == 0 {
                    let x = 19.5 + k as f32 * 1.1;
                    self.decor(Aabb::span(Vec3::new(x - 0.35, f + 0.9, z + 0.35), Vec3::new(x + 0.35, f + 1.3, z + 0.9)), Paint::Steel);
                }
            }
        }
        for _ in 0..20 {
            let p = Vec2::new(rng.range(17.0, 34.0), rng.range(2.0, 10.0));
            self.decor(Aabb::new(Vec3::new(p.x, f + 0.008, p.y), Vec3::new(0.15, 0.004, 0.2)), Paint::Cream);
        }
        self.solid(Aabb::span(Vec3::new(30.0, f, 3.0), Vec3::new(33.0, f + 0.8, 4.4)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(30.4, f + 0.8, 3.5), Vec3::new(31.2, f + 1.0, 4.0)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(32.2, f + 0.8, 3.4), Vec3::new(32.5, f + 1.3, 3.7)), Paint::Glow);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(32.4, f + 1.5, 3.6), paint: Paint::Glow, intensity: 8_000.0, range: 6.0, ..Default::default() });
        Self::wall_buy_on(lay, Vec2::new(35.8, 8.0), Vec2::NEG_X, gun::SNIPER, 1500, 9, f);
        self.relay(lay, Vec2::new(26.0, 23.8), Vec2::NEG_Y, 9, f);
    }

    fn hospital_chapel(&mut self, lay: &mut HordeLayout, f: f32) {
        // Pews facing the altar, stained glass on the outer wall, candles burning.
        for row in 0..4 {
            let z = -20.5 + row as f32 * 2.2;
            for (x0, x1) in [(-9.0, -2.0), (2.0, 9.0)] {
                self.solid(Aabb::span(Vec3::new(x0, f, z - 0.3), Vec3::new(x1, f + 0.45, z + 0.3)), Paint::Wood);
                self.decor(Aabb::span(Vec3::new(x0, f + 0.45, z - 0.3), Vec3::new(x1, f + 1.0, z - 0.22)), Paint::Wood);
            }
        }
        for x in [-9.0, -5.0, 5.0, 9.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.6, f + 1.0, -23.77), Vec3::new(x + 0.6, f + 3.0, -23.74)), [Paint::Blue, Paint::Red, Paint::Violet, Paint::Green][((x + 9.0) as i32 / 4) as usize % 4]);
        }
        for (x, z) in [(-2.5, -9.4), (2.5, -9.4), (-4.0, -9.0), (4.0, -9.0)] {
            self.decor(Aabb::span(Vec3::new(x - 0.06, f, z - 0.06), Vec3::new(x + 0.06, f + 1.1, z + 0.06)), Paint::Gold);
            self.flames.push(Vec3::new(x, f + 1.2, z));
        }
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(0.0, f + 2.0, -10.0), paint: Paint::Glow, intensity: 18_000.0, range: 10.0, ..Default::default() });
        Self::wall_buy_on(lay, Vec2::new(-11.8, -11.0), Vec2::X, gun::HAND_CANNON, 1400, 10, f);
    }

    fn hospital_roof(&mut self, lay: &mut HordeLayout, r: f32) {
        // The helipad with a wrecked helicopter on it, a water tower, vents and flues, and the
        // reforge humming by the north parapet.
        self.flat(-30.0, -18.0, -20.0, -8.0, r + 0.006, Paint::Concrete);
        self.flat(-25.0, -24.4, -17.0, -11.0, r + 0.01, Paint::Mustard);
        self.flat(-23.6, -23.0, -17.0, -11.0, r + 0.01, Paint::Mustard);
        self.flat(-24.4, -23.6, -14.3, -13.7, r + 0.01, Paint::Mustard);
        self.solid(Aabb::span(Vec3::new(-28.0, r, -15.5), Vec3::new(-23.0, r + 1.7, -12.5)), Paint::Navy);
        self.decor(Aabb::span(Vec3::new(-27.6, r + 0.9, -15.55), Vec3::new(-25.8, r + 1.6, -12.45)), Paint::Screen);
        self.decor(Aabb::span(Vec3::new(-23.0, r + 0.9, -14.4), Vec3::new(-17.0, r + 1.3, -13.6)), Paint::Navy);
        self.decor(Aabb::span(Vec3::new(-17.4, r + 0.9, -14.2), Vec3::new(-17.1, r + 2.0, -13.8)), Paint::Navy);
        self.decor(Aabb::span(Vec3::new(-29.5, r + 1.85, -14.15), Vec3::new(-21.5, r + 1.95, -13.85)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(-25.65, r + 1.85, -18.0), Vec3::new(-25.35, r + 1.95, -10.0)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(-28.2, r, -15.8), Vec3::new(-22.8, r + 0.12, -15.6)), Paint::Steel);
        self.decor(Aabb::span(Vec3::new(-28.2, r, -12.4), Vec3::new(-22.8, r + 0.12, -12.2)), Paint::Steel);
        self.flames.push(Vec3::new(-23.5, r + 1.9, -14.0));
        // Water tower on legs.
        for (x, z) in [(26.0, -18.0), (30.0, -18.0), (26.0, -14.0), (30.0, -14.0)] {
            self.solid(Aabb::span(Vec3::new(x - 0.15, r, z - 0.15), Vec3::new(x + 0.15, r + 3.0, z + 0.15)), Paint::Rust);
        }
        self.decor(Aabb::span(Vec3::new(25.6, r + 3.0, -18.4), Vec3::new(30.4, r + 6.0, -13.6)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(25.4, r + 6.0, -18.6), Vec3::new(30.6, r + 6.4, -13.4)), Paint::Dark);
        for (x, z) in [(-8.0, -18.0), (6.0, -20.0), (-30.0, 6.0), (30.0, 10.0)] {
            self.solid(Aabb::span(Vec3::new(x - 0.9, r, z - 0.9), Vec3::new(x + 0.9, r + 1.2, z + 0.9)), Paint::Steel);
            self.decor(Aabb::span(Vec3::new(x - 0.6, r + 1.2, z - 0.6), Vec3::new(x + 0.6, r + 1.3, z + 0.6)), Paint::Dark);
        }
        // The skylight over the hall, glowing faintly from below.
        self.solid(Aabb::span(Vec3::new(-6.2, r, 1.8), Vec3::new(6.2, r + 1.1, 14.2)), Paint::Steel);
        self.decor(Aabb::span(Vec3::new(-6.0, r + 1.1, 2.0), Vec3::new(6.0, r + 1.16, 14.0)), Paint::Aether);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(-24.0, r + 3.0, -14.0), paint: Paint::Glow, intensity: 30_000.0, range: 12.0, ..Default::default() });
        let forge = self.machine_on(lay, Vec2::new(-20.0, 23.8), Vec2::NEG_Y, 11, 0, 1.6, r);
        lay.forge = Some(forge);
        Self::wall_buy_on(lay, Vec2::new(13.4, 9.0), Vec2::NEG_X, gun::ROTARY, 3000, 11, r);
        let c = self.machine_on(lay, Vec2::new(35.8, -6.0), Vec2::NEG_X, 11, 0, 0.0, r);
        lay.crates.push(c);
    }

    /// The grounds: dead lawns, a dry fountain out front, wrecked ambulances, a little
    /// cemetery to the east and an iron fence round it all, far enough out to leave the husks'
    /// lanes to the windows clear.
    fn hospital_grounds(&mut self, rng: &mut Rng) {
        let g = HOSPITAL_GROUND;
        for (x, z, turned) in [(-24.0, -50.0, false), (22.0, -52.0, true)] {
            let (hx, hz) = if turned { (1.1, 2.6) } else { (2.6, 1.1) };
            self.solid(Aabb::span(Vec3::new(x - hx, g, z - hz), Vec3::new(x + hx, g + 2.4, z + hz)), Paint::Cream);
            self.decor(Aabb::span(Vec3::new(x - hx - 0.02, g + 1.2, z - hz - 0.02), Vec3::new(x + hx + 0.02, g + 1.5, z + hz + 0.02)), Paint::Red);
            self.decor(Aabb::new(Vec3::new(x, g + 2.5, z), Vec3::new(0.5, 0.1, 0.25)), Paint::Blue);
        }
        self.solid(Aabb::span(Vec3::new(-3.0, g, -48.0), Vec3::new(3.0, g + 0.6, -42.0)), Paint::Concrete);
        self.decor(Aabb::span(Vec3::new(-0.4, g + 0.6, -45.4), Vec3::new(0.4, g + 2.2, -44.6)), Paint::Bone);
        for _ in 0..40 {
            let p = Vec2::new(rng.range(58.0, 76.0), rng.range(-30.0, 30.0));
            let h = rng.range(0.6, 1.2);
            self.solid(Aabb::span(Vec3::new(p.x - 0.12, g, p.y - 0.4), Vec3::new(p.x + 0.12, g + h, p.y + 0.4)), Paint::Slate);
            if rng.below(3) == 0 {
                self.decor(Aabb::span(Vec3::new(p.x - 0.1, g + h, p.y - 0.05), Vec3::new(p.x + 0.1, g + h + 0.5, p.y + 0.05)), Paint::Slate);
            }
        }
        for _ in 0..26 {
            let p = Vec2::new(rng.range(-82.0, 82.0), rng.range(-70.0, 70.0));
            if p.x.abs() < 60.0 && p.y.abs() < 48.0 {
                continue;
            }
            self.props.push(crate::worldgen::Prop { kind: crate::worldgen::PropKind::Tree, pos: Vec3::new(p.x, self.height(p.x, p.y) - 0.2, p.y), yaw: rng.range(0.0, std::f32::consts::TAU), scale: rng.range(0.9, 1.5) });
        }
        // The fence: posts and rails on a square well outside the lanes.
        let (fx, fz) = (60.0, 48.0);
        let post = |w: &mut World, x: f32, z: f32| w.decor(Aabb::span(Vec3::new(x - 0.05, g, z - 0.05), Vec3::new(x + 0.05, g + 2.2, z + 0.05)), Paint::Dark);
        let mut x = -fx;
        while x <= fx {
            post(self, x, -fz);
            post(self, x, fz);
            x += 2.0;
        }
        let mut z = -fz;
        while z <= fz {
            post(self, -fx, z);
            post(self, fx, z);
            z += 2.0;
        }
        for (a, b) in [(Vec2::new(-fx, -fz), Vec2::new(fx, -fz)), (Vec2::new(-fx, fz), Vec2::new(fx, fz)), (Vec2::new(-fx, -fz), Vec2::new(-fx, fz)), (Vec2::new(fx, -fz), Vec2::new(fx, fz))] {
            for y in [g + 0.3, g + 1.9] {
                self.decor(Aabb::span(Vec3::new(a.x.min(b.x) - 0.03, y, a.y.min(b.y) - 0.03), Vec3::new(a.x.max(b.x) + 0.03, y + 0.06, a.y.max(b.y) + 0.03)), Paint::Dark);
            }
        }
        for p in [Vec2::new(-46.0, -40.0), Vec2::new(46.0, -40.0), Vec2::new(-46.0, 40.0), Vec2::new(46.0, 40.0)] {
            self.lamp(p);
        }
    }
}
