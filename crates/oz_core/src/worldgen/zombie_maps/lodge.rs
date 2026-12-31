//! Whiteout Lodge: a mountain hotel the snow has cut off. You start where the cable car stops;
//! from there it is the ski school or the garage, round a frozen lake with the lodge's lights at
//! the far end of it. A chapel, a bath house, the boilers that keep it all from freezing, a
//! kitchen, a sledge run and a cave of ice lie on the way round.

use super::*;

pub(super) const LODGE_GROUND: f32 = 1.0;

impl World {
    pub(in crate::worldgen) fn whiteout_lodge(&mut self, rng: &mut Rng) {
        let g = LODGE_GROUND;
        let mut lay = HordeLayout { name: "WHITEOUT LODGE", ground: g, ..Default::default() };
        use Cut::{Door, Pass, Window};
        let v = Vec2::new;
        lay.zones = Self::zones(&["CABLE STATION", "SKI SCHOOL", "GREAT HALL", "KITCHEN", "FROZEN LAKE", "BOILER HOUSE", "CHAPEL", "SLEDGE RUN", "ICE CAVE", "GARAGE", "BATH HOUSE"].map(|n| (n, None)));
        self.land = Some(Box::new(Land {
            ground: g,
            cliff: 6.6,
            thick: 18.0,
            beyond: Beyond::Hills,
            rough: 2.0,
            humps: 0.4,
            colors: [[0.86, 0.90, 0.96], [0.70, 0.74, 0.82], [0.46, 0.50, 0.58], [0.93, 0.96, 1.0], [0.74, 0.80, 0.88]],
            peaks: vec![(v(-92.0, -44.0), 34.0, 18.0), (v(94.0, -64.0), 32.0, 20.0), (v(96.0, 66.0), 34.0, 22.0), (v(-98.0, 40.0), 28.0, 15.0), (v(4.0, 104.0), 38.0, 20.0), (v(-24.0, -30.0), 10.0, 3.0), (v(28.0, 30.0), 10.0, 3.0)],
            ..Default::default()
        }));
        let hall = |x: f32, z: f32, yaw: f32| Pose { from: Vec2::ZERO, to: v(x, z), yaw };
        let station = hall(4.0, -72.0, -0.1);
        let school = hall(-44.0, -52.0, 0.34);
        let garage = hall(52.0, -46.0, -0.3);
        let chapel = hall(-62.0, -4.0, 0.14);
        let baths = hall(-54.0, 44.0, -0.3);
        let great = hall(2.0, 54.0, 0.08);
        let kitchen = hall(52.0, 56.0, -0.2);
        let boiler = hall(66.0, 12.0, 0.2);
        const LAKE: Vec2 = Vec2::new(-2.0, -2.0);

        let halls: [(u8, Pose, (f32, f32, f32, f32), f32, Paint, Paint, Sides, &[Way]); 7] = [
            (1, school, (-12.0, 12.0, -8.0, 8.0), 4.0, Paint::Logs, Paint::Planks,
                Sides { south: &[Window(-7.0, 1, 0.0), Window(1.0, 1, 0.0), Window(8.0, 1, 0.0)], north: &[Pass(-5.0, 2.4)], west: &[Window(0.0, 1, 0.0)], east: &[Door(-1.0, 2.4)], ..Default::default() },
                &[(v(12.0, -1.0), false, (0, 1), 750, false)]),
            (9, garage, (-13.0, 13.0, -9.0, 9.0), 5.4, Paint::Steel, Paint::Concrete,
                Sides { south: &[Window(-6.0, 9, 0.0), Window(3.0, 9, 0.0)], north: &[Door(-6.0, 2.4)], west: &[Door(-2.0, 2.4)], east: &[Door(3.0, 2.4), Window(-4.0, 9, 0.0)], ..Default::default() },
                &[(v(-13.0, -2.0), false, (0, 9), 750, false), (v(-6.0, 9.0), true, (4, 9), 1000, true), (v(13.0, 3.0), false, (7, 9), 1000, false)]),
            (6, chapel, (-7.5, 7.5, -14.0, 14.0), 4.6, Paint::Cobble, Paint::Slate,
                Sides { south: &[Door(1.0, 2.4)], north: &[Door(-2.0, 2.4)], west: &[Window(-8.0, 6, 0.0), Window(0.0, 6, 0.0), Window(8.0, 6, 0.0)], east: &[Door(2.0, 2.4)], ..Default::default() },
                &[(v(1.0, -14.0), true, (1, 6), 1000, false), (v(-2.0, 14.0), true, (10, 6), 1250, false), (v(7.5, 2.0), false, (4, 6), 1000, false)]),
            (10, baths, (-13.0, 13.0, -9.0, 9.0), 4.2, Paint::Oak, Paint::Tile,
                Sides { south: &[Pass(-4.0, 2.4)], north: &[Door(4.0, 2.4), Window(-6.0, 10, 0.0)], west: &[Window(-4.0, 10, 0.0), Window(4.0, 10, 0.0)], east: &[Door(-3.0, 2.4)], ..Default::default() },
                &[(v(4.0, 9.0), true, (8, 10), 1250, true), (v(13.0, -3.0), false, (4, 10), 1250, false)]),
            (2, great, (-17.0, 17.0, -11.0, 11.0), 6.4, Paint::Logs, Paint::Oak,
                Sides { south: &[Window(-11.0, 2, 0.0), Door(0.0, 2.4), Window(11.0, 2, 0.0)], north: &[Window(-12.0, 2, 0.0), Window(12.0, 2, 0.0)], west: &[Door(-3.0, 2.4)], east: &[Door(-3.0, 2.4)], ..Default::default() },
                &[(v(0.0, -11.0), true, (4, 2), 1500, false), (v(-17.0, -3.0), false, (8, 2), 1500, false), (v(17.0, -3.0), false, (3, 2), 1500, false)]),
            (3, kitchen, (-11.0, 11.0, -8.0, 8.0), 4.0, Paint::Cream, Paint::Tile,
                Sides { south: &[Door(5.0, 2.4)], north: &[Window(-5.0, 3, 0.0), Window(4.0, 3, 0.0)], west: &[Pass(-2.0, 2.4)], east: &[Window(-3.0, 3, 0.0), Window(3.5, 3, 0.0)], ..Default::default() },
                &[(v(5.0, -8.0), true, (5, 3), 1250, false)]),
            (5, boiler, (-9.0, 9.0, -11.0, 11.0), 5.2, Paint::Brick, Paint::Concrete,
                Sides { south: &[Door(2.0, 2.4)], north: &[Pass(-2.0, 2.4)], west: &[Door(0.0, 2.4)], east: &[Window(-6.0, 5, 0.0), Window(1.0, 5, 0.0), Window(7.5, 5, 0.0)], ..Default::default() },
                &[(v(2.0, -11.0), true, (7, 5), 1000, false), (v(-9.0, 0.0), false, (4, 5), 1250, false)]),
        ];
        for (zone, pose, rect, h, wall, floor, sides, ways) in halls {
            let m = self.mark(&lay);
            self.shell(&mut lay, rect, h, (wall, floor), sides, ways);
            let rise = if zone == 6 { 6.0 } else { (rect.1 - rect.0).min(rect.3 - rect.2) * 0.26 };
            self.gable(rect, g + h, rise, (Paint::Frost, if matches!(zone, 5 | 9) { Paint::Iron } else { Paint::Walnut }));
            match zone {
                1 => self.lodge_school(&mut lay),
                2 => self.lodge_great_hall(&mut lay),
                3 => self.lodge_kitchen(&mut lay),
                5 => self.lodge_boilers(&mut lay),
                6 => self.lodge_chapel(&mut lay, h),
                9 => self.lodge_garage(&mut lay),
                _ => self.lodge_baths(&mut lay),
            }
            // Lamplight, for it is dark and cold outside: two pools of it down the length of the hall.
            let (wide, deep) = (rect.1 - rect.0, rect.3 - rect.2);
            for s in [-0.27f32, 0.27] {
                let at = if wide > deep { Vec3::new(wide * s, g + h - 0.9, 0.0) } else { Vec3::new(0.0, g + h - 0.9, deep * s) };
                let strong = if zone == 6 { 90_000.0 } else { 190_000.0 };
                self.lights.push(crate::worldgen::MapLight { at, paint: if zone == 9 { Paint::Spark } else { Paint::Glow }, intensity: strong, range: 17.0, ..Default::default() });
            }
            self.erect(&mut lay, m, &[zone], rect, pose);
        }

        // ---- Out in the snow.
        let m = self.mark(&lay);
        self.lodge_station(&mut lay);
        self.back_up(&lay, &m, Paint::Logs);
        self.set_down(&mut lay, m, station);
        self.lodge_lake(LAKE);
        for (x, z, face) in [(78.0, -30.0, 0.6), (88.0, -13.5, 3.6), (14.0, -66.5, 2.4), (-15.0, 9.0, 0.9), (-46.0, 80.5, 5.0)] {
            self.snowman(v(x, z), face);
        }
        self.slalom(&[(80.0, -37.0), (85.0, -31.0), (81.0, -26.0), (87.5, -19.0), (82.0, -14.0), (78.5, -8.5)]);
        self.fairy_lights(&[(77.0, -38.5), (76.0, -28.5), (77.5, -14.5), (74.5, -8.0)]);
        for (zone, pose) in [(4u8, Pose { from: Vec2::ZERO, to: LAKE, yaw: 0.5 }), (7, hall(84.0, -22.0, 0.5)), (8, hall(-34.0, 86.0, -0.1))] {
            let m = self.mark(&lay);
            let (at, face) = match zone { 4 => (v(-17.4, -5.0), Vec2::X), 7 => (v(7.0, -2.0), Vec2::NEG_X), _ => (v(0.0, 6.4), Vec2::NEG_Y) };
            let side = v(-face.y, face.x);
            let c = self.machine(&mut lay, at, face, zone, 0, 0.0);
            lay.crates.push(c);
            Self::wall_buy(&mut lay, at + side * 3.6, face, [gun::LEVER, gun::BURST, gun::SNIPER][(zone as usize / 2) % 3], [1000, 1200, 1750][(zone as usize / 2) % 3], zone);
            self.relay(&mut lay, at - side * 3.2, face, zone, g);
            self.back_up(&lay, &m, if zone == 8 { Paint::Ice } else { Paint::Logs });
            self.set_down(&mut lay, m, pose);
        }

        self.clearing(&mut lay, 0, &[(-6.0, -72.0, 13.5), (14.0, -73.0, 13.5)]);
        self.clearing(&mut lay, 4, &[(-8.0, -3.0, 19.0), (8.0, 0.0, 18.5)]);
        self.clearing(&mut lay, 7, &[(82.0, -34.0, 8.5), (86.0, -22.0, 9.5), (80.0, -12.0, 7.5)]);
        self.clearing(&mut lay, 8, &[(-52.0, 76.0, 7.5), (-34.0, 86.0, 9.5), (-18.0, 78.0, 7.5)]);

        // ---- The ways between.
        let out = |pose: Pose, x: f32, z: f32| pose.world(v(x, z));
        self.trail(&mut lay, 0, &[v(-16.0, -70.0), v(-24.0, -64.0), out(school, 12.5, -1.0)], 2.9);
        self.trail(&mut lay, 0, &[v(24.0, -70.0), v(32.0, -60.0), out(garage, -13.5, -2.0)], 2.9);
        self.trail(&mut lay, 1, &[out(school, -5.0, 8.5), v(-52.0, -36.0), v(-62.0, -30.0), out(chapel, 1.0, -14.5)], 2.8);
        self.trail(&mut lay, 4, &[v(-24.0, -2.0), v(-36.0, -4.0), v(-46.0, 1.0), out(chapel, 8.0, 2.0)], 2.9);
        self.trail(&mut lay, 4, &[v(20.0, -12.0), v(30.0, -20.0), v(42.0, -28.0), out(garage, -6.0, 9.5)], 2.9);
        self.trail(&mut lay, 7, &[v(80.0, -34.0), v(72.0, -38.0), out(garage, 13.5, 3.0)], 2.8);
        self.trail(&mut lay, 7, &[v(76.0, -10.0), v(70.0, -6.0), out(boiler, 2.0, -11.5)], 2.9);
        self.trail(&mut lay, 4, &[v(24.0, 4.0), v(36.0, 8.0), v(46.0, 14.0), out(boiler, -9.5, 0.0)], 2.9);
        self.trail(&mut lay, 5, &[out(boiler, -2.0, 11.5), v(62.0, 32.0), v(56.0, 38.0), out(kitchen, 5.0, -8.5)], 2.8);
        self.trail(&mut lay, 3, &[out(kitchen, -11.5, -2.0), v(34.0, 54.0), v(28.0, 48.0), out(great, 17.5, -3.0)], 2.8);
        self.trail(&mut lay, 4, &[v(4.0, 16.0), v(-4.0, 26.0), v(4.0, 34.0), out(great, 0.0, -11.5)], 3.0);
        self.trail(&mut lay, 8, &[v(-20.0, 74.0), v(-18.0, 64.0), v(-22.0, 56.0), out(great, -17.5, -3.0)], 2.8);
        self.trail(&mut lay, 8, &[v(-54.0, 72.0), v(-54.0, 64.0), out(baths, 4.0, 9.5)], 2.8);
        self.trail(&mut lay, 10, &[out(baths, -4.0, -9.5), v(-60.0, 26.0), v(-66.0, 18.0), out(chapel, -2.0, 14.5)], 2.8);
        self.trail(&mut lay, 4, &[v(-20.0, 10.0), v(-30.0, 20.0), v(-34.0, 32.0), out(baths, 13.5, -3.0)], 2.9);
        self.gated(&mut lay, &[v(4.0, -62.0), v(8.0, -56.0), v(2.0, -42.0), v(-2.0, -34.0), v(-2.0, -20.0)], 2.9, 1, (0, 4), 1000, false, Paint::Logs);
        self.gated(&mut lay, &[v(24.0, -5.0), v(42.0, -9.0), v(58.0, -14.0), v(76.0, -18.0)], 2.9, 1, (4, 7), 1000, true, Paint::Logs);

        // ---- Down from the snowfields.
        for (zone, from, to) in [
            (0u8, v(-10.0, -78.0), v(-16.0, -96.0)),
            (0, v(4.0, -80.0), v(6.0, -98.0)),
            (0, v(20.0, -78.0), v(30.0, -94.0)),
            (4, v(-18.0, -14.0), v(-32.0, -20.0)),
            (4, v(16.0, 12.0), v(28.0, 22.0)),
            (7, v(90.0, -22.0), v(105.0, -18.0)),
            (7, v(86.0, -38.0), v(98.0, -47.0)),
            (8, v(-56.0, 78.0), v(-72.0, 84.0)),
            (8, v(-14.0, 80.0), v(0.0, 88.0)),
            (8, v(-40.0, 88.0), v(-46.0, 105.0)),
        ] {
            self.breach(&mut lay, zone, from, to, Paint::Logs);
        }
        let cave: Vec<Stroke> = lay.zones[8].open.iter().take(2).copied().collect();
        self.cave_roof(rng, &cave, g + 5.4);
        self.cave_ice(rng, &[v(-59.0, 71.0), v(-47.0, 88.0), v(-41.0, 78.0), v(-25.0, 90.0), v(-24.0, 76.5), v(-12.0, 73.0)]);

        self.spawn = out(station, 0.0, 0.0);
        lay.crates.sort_by_key(|c| c.zone != 1);
        self.wonder_parts(&mut lay, [(out(chapel, 0.0, -4.0), 6), (out(kitchen, 0.0, 2.0), 3), (v(84.0, -26.0), 7)]);
        self.finish_horde(lay);
        self.wilds(rng, &[(PropKind::Pine, 4.4, 8.6), (PropKind::Pine, 3.0, 6.0), (PropKind::Pine, 5.0, 9.4), (PropKind::Bare, 2.6, 4.2)], 640, 22);
        self.cable_car(station.world(v(0.0, 9.0)), v(90.0, -108.0));
    }

    /// A snowman, with a hat, a scarf and coals that still glow. Something to stand behind.
    fn snowman(&mut self, p: Vec2, yaw: f32) {
        use crate::model::Shape;
        let foot = Vec3::new(p.x, LODGE_GROUND, p.y);
        let turn = glam::Quat::from_rotation_y(yaw);
        // (Not of snow: solid snow is drawn as a drift.)
        self.round_core(p, 0.42, foot.y - 0.1, foot.y + 1.9, Paint::Marble);
        for (y, wide) in [(0.5, 1.35), (1.3, 0.9), (1.92, 0.6)] {
            self.trim_part(Shape::Shard, Paint::Frost, foot + Vec3::Y * y, Vec3::splat(wide), turn);
        }
        self.trim_part(Shape::Cylinder, Paint::Coral, foot + Vec3::Y * 1.66, Vec3::new(0.86, 0.2, 0.86), turn);
        self.trim_part(Shape::Cylinder, Paint::Dark, foot + Vec3::Y * 2.2, Vec3::new(0.95, 0.07, 0.95), turn);
        self.trim_part(Shape::Cylinder, Paint::Dark, foot + Vec3::Y * 2.45, Vec3::new(0.6, 0.5, 0.6), turn);
        self.trim_bar(foot + turn * Vec3::new(0.0, 1.94, -0.2), foot + turn * Vec3::new(0.0, 1.88, -0.85), 0.11, Paint::Burnt);
        for s in [-1.0f32, 1.0] {
            self.trim_part(Shape::Shard, Paint::Ember, foot + turn * Vec3::new(s * 0.14, 2.08, -0.33), Vec3::splat(0.13), turn);
            self.trim_bar(foot + turn * Vec3::new(s * 0.35, 1.4, 0.0), foot + turn * Vec3::new(s * 1.15, 1.95, -0.1), 0.08, Paint::Walnut);
        }
    }

    /// Flags to steer between, red and blue in turn, and a sledge left at every other one.
    fn slalom(&mut self, at: &[(f32, f32)]) {
        let g = LODGE_GROUND;
        for (k, &(x, z)) in at.iter().enumerate() {
            let paint = if k % 2 == 0 { Paint::Coral } else { Paint::Teal };
            for s in [-0.6f32, 0.6] {
                self.trim_rod(Vec3::new(x + s, g - 0.2, z), Vec3::new(x + s, g + 1.7, z), 0.035, Paint::White);
            }
            self.decor(Aabb::new(Vec3::new(x, g + 1.35, z), Vec3::new(0.6, 0.3, 0.015)), paint);
            if k % 2 == 1 {
                continue;
            }
            let (c, turn) = (Vec3::new(x + 1.9, g, z + 1.2), glam::Quat::from_rotation_y(k as f32 * 0.9 + 0.4));
            for s in [-0.28f32, 0.28] {
                self.trim_bar(c + turn * Vec3::new(s, 0.06, -0.8), c + turn * Vec3::new(s, 0.06, 0.6), 0.06, Paint::Steel);
                self.trim_bar(c + turn * Vec3::new(s, 0.06, 0.6), c + turn * Vec3::new(s, 0.4, 0.9), 0.06, Paint::Steel);
            }
            self.trim_part(crate::model::Shape::Cube, Paint::Oak, c + Vec3::Y * 0.26, Vec3::new(0.7, 0.06, 1.4), turn);
        }
    }

    /// Ice that grew in the cave: fans of long blue splinters with a cold light in the heart of each.
    fn cave_ice(&mut self, rng: &mut Rng, at: &[Vec2]) {
        for (k, p) in at.iter().enumerate() {
            let foot = Vec3::new(p.x, LODGE_GROUND - 0.3, p.y);
            for n in 0..7 {
                let tall = if n == 0 { 3.4 } else { rng.range(1.2, 2.6) };
                let lean = if n == 0 { 0.0 } else { rng.range(0.25, 0.8) };
                let turn = glam::Quat::from_rotation_y(rng.range(0.0, TAU)) * glam::Quat::from_rotation_z(lean);
                let paint = if n % 3 == 1 { Paint::Aether } else { Paint::Ice };
                self.trim_part(crate::model::Shape::Shard, paint, foot + turn * Vec3::Y * tall * 0.4, Vec3::new(0.55, tall, 0.55), turn);
            }
            let paint = if k % 2 == 0 { Paint::Aether } else { Paint::Violet };
            self.lights.push(crate::worldgen::MapLight { at: foot + Vec3::Y * 2.2, paint, intensity: 150_000.0, range: 15.0, ..Default::default() });
        }
    }

    /// The cable: up over the snowfields on its towers, a cabin hanging still where the storm caught
    /// it, its lamp still lit.
    fn cable_car(&mut self, from: Vec2, to: Vec2) {
        let way = (to - from).normalize_or(Vec2::X);
        let (start, end) = (Vec3::new(from.x, LODGE_GROUND + 6.0, from.y), Vec3::new(to.x, LODGE_GROUND + 34.0, to.y));
        let side = Vec3::new(-way.y, 0.0, way.x) * 0.5;
        let on = |t: f32| start.lerp(end, t) - Vec3::Y * 4.0 * (4.0 * t * (1.0 - t));
        const PIECES: usize = 24;
        for s in [-1.0f32, 1.0] {
            for k in 0..PIECES {
                self.trim_rod(on(k as f32 / PIECES as f32) + side * s, on((k + 1) as f32 / PIECES as f32) + side * s, 0.05, Paint::Dark);
            }
        }
        let hang = on(0.42);
        self.trim_bar(hang - side * 1.6, hang + side * 1.6, 0.24, Paint::Steel);
        self.trim_bar(hang, hang - Vec3::Y * 1.9, 0.18, Paint::Steel);
        let turn = glam::Quat::from_rotation_y(f32::atan2(-way.y, way.x));
        for (y, tall, paint) in [(-3.5, 1.1, Paint::Coral), (-2.5, 0.9, Paint::Glow), (-1.95, 0.24, Paint::Frost)] {
            self.trim_part(crate::model::Shape::Cube, paint, hang + Vec3::Y * y, Vec3::new(3.4, tall, 2.1), turn);
        }
        self.lights.push(crate::worldgen::MapLight { at: hang - Vec3::Y * 5.0, paint: Paint::Glow, intensity: 220_000.0, range: 26.0, ..Default::default() });
    }

    /// The platform: the big wheel the cable goes round, a shelter, sledges, and what one starts with.
    fn lodge_station(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        use crate::model::Shape;
        // The bull wheel on its four legs.
        for (x, z) in [(-2.4, 7.2), (2.4, 7.2), (-2.4, 10.8), (2.4, 10.8)] {
            self.solid(Aabb::span(Vec3::new(x - 0.2, g - 0.3, z - 0.2), Vec3::new(x + 0.2, g + 6.4, z + 0.2)), Paint::Coral);
        }
        let hub = Vec3::new(0.0, g + 6.0, 9.0);
        self.trim_part(Shape::Cylinder, Paint::Steel, hub, Vec3::new(4.2, 0.3, 4.2), glam::Quat::IDENTITY);
        self.trim_part(Shape::Cylinder, Paint::Dark, hub, Vec3::new(3.6, 0.36, 3.6), glam::Quat::IDENTITY);
        self.trim_part(Shape::Cylinder, Paint::Gold, hub, Vec3::new(0.9, 0.7, 0.9), glam::Quat::IDENTITY);
        self.trim(Vec3::new(-3.4, g + 6.4, 6.2), Vec3::new(3.4, g + 6.7, 11.8), Paint::Frost);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(0.0, g + 5.0, 6.0), paint: Paint::Glow, intensity: 170_000.0, range: 20.0, ..Default::default() });
        // Skis stood in the snow, and luggage nobody came for.
        for k in 0..5 {
            let x = -9.0 + k as f32 * 0.55;
            self.trim_bar(Vec3::new(x, g - 0.2, 8.4), Vec3::new(x + 0.12, g + 1.8, 8.6), 0.11, [Paint::Coral, Paint::Teal, Paint::Mustard][k % 3]);
        }
        for (x, z, h, paint) in [(6.6, 6.0, 0.8, Paint::Walnut), (7.8, 6.4, 1.2, Paint::Coral), (-6.0, -5.2, 0.9, Paint::Teal)] {
            self.solid(Aabb::span(Vec3::new(x - 0.5, g - 0.1, z - 0.35), Vec3::new(x + 0.5, g + h, z + 0.35)), paint);
        }
        self.crates(Vec2::new(5.8, -5.8), true);
        self.lamp(Vec2::new(10.6, 7.6));
        self.lamp(Vec2::new(-11.0, 3.0));
        Self::wall_buy(lay, Vec2::new(-3.4, -9.4), Vec2::Y, gun::PISTOL, 0, 0);
        Self::wall_buy(lay, Vec2::new(0.4, -9.4), Vec2::Y, gun::DMR, 500, 0);
        Self::wall_buy(lay, Vec2::new(13.8, 2.6), Vec2::NEG_X, gun::MACHINE_PISTOL, 600, 0);
        lay.altar = Some(self.machine(lay, Vec2::new(13.8, -1.6), Vec2::NEG_X, 0, 0, 0.0));
        let m = self.machine(lay, Vec2::new(-13.8, -1.0), Vec2::X, 0, perk_id::PATCH_UP, 2.2);
        lay.perks.push(m);
        lay.bench = Some(self.machine(lay, Vec2::new(-13.8, -4.6), Vec2::X, 0, 0, 1.0));
        lay.mod_bench = Some(self.machine(lay, Vec2::new(-13.8, -8.0), Vec2::X, 0, 0, 1.0));
    }

    /// The lake: ice from bank to bank, cracks in it, a fir lit up in the middle, a hut to fish from.
    fn lodge_lake(&mut self, c: Vec2) {
        let g = LODGE_GROUND;
        use crate::model::Shape;
        if let Some(land) = &mut self.land {
            land.level.extend([(c - Vec2::X * 5.0, 15.5), (c + Vec2::X * 7.0, 14.5)]);
        }
        for (k, (x, r)) in [(-5.0, 14.6), (6.5, 13.4)].into_iter().enumerate() {
            self.trim_part(Shape::Cylinder, Paint::Ice, Vec3::new(c.x + x, g + 0.012 + 0.004 * k as f32, c.y), Vec3::new(r * 2.0, 0.04, r * 2.0), glam::Quat::IDENTITY);
        }
        let mut rng = Rng::new(0x1ce);
        for _ in 0..9 {
            let mut at = c + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(3.0, 11.0);
            let mut way = rng.range(0.0, TAU);
            for _ in 0..5 {
                let next = at + Vec2::from_angle(way) * rng.range(0.7, 1.9);
                self.trim_bar(Vec3::new(at.x, g + 0.03, at.y), Vec3::new(next.x, g + 0.03, next.y), 0.05, Paint::Frost);
                at = next;
                way += rng.range(-0.8, 0.8);
            }
        }
        // The fir, hung with lights.
        self.round_core(c, 0.4, g - 0.2, g + 7.0, Paint::Walnut);
        for (y, r, tall) in [(1.2, 2.6, 2.8), (3.0, 2.0, 2.6), (4.8, 1.4, 2.4), (6.4, 0.8, 1.9)] {
            self.trim_part(Shape::Cone, Paint::Moss, Vec3::new(c.x, g + y + tall * 0.5, c.y), Vec3::new(r * 2.0, tall, r * 2.0), glam::Quat::IDENTITY);
            self.trim_part(Shape::Cone, Paint::Frost, Vec3::new(c.x, g + y + tall * 0.68, c.y), Vec3::new(r * 1.4, tall * 0.7, r * 1.4), glam::Quat::IDENTITY);
            for k in 0..(r * 4.0) as usize + 2 {
                let a = Vec2::from_angle(k as f32 * TAU / ((r * 4.0) as usize + 2) as f32 + y) * r * 0.94;
                self.trim_part(Shape::Shard, [Paint::Red, Paint::Glow, Paint::Green, Paint::Aether][k % 4], Vec3::new(c.x + a.x, g + y + 0.16, c.y + a.y), Vec3::splat(0.22), glam::Quat::IDENTITY);
            }
        }
        self.trim_part(Shape::Shard, Paint::Glow, Vec3::new(c.x, g + 8.6, c.y), Vec3::splat(0.7), glam::Quat::IDENTITY);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(c.x - 3.4, g + 2.6, c.y - 1.0), paint: Paint::Glow, intensity: 260_000.0, range: 26.0, ..Default::default() });
        // A hut on the ice, and the hole beside it.
        let h = c + Vec2::new(12.0, 6.0);
        self.solid(Aabb::span(Vec3::new(h.x - 1.2, g, h.y - 1.0), Vec3::new(h.x + 1.2, g + 2.2, h.y + 1.0)), Paint::Planks);
        self.trim_part(Shape::Cube, Paint::Frost, Vec3::new(h.x, g + 2.3, h.y), Vec3::new(2.9, 0.24, 2.5), glam::Quat::from_rotation_z(0.06));
        self.trim_part(Shape::Cylinder, Paint::Navy, Vec3::new(h.x - 2.6, g + 0.03, h.y - 1.4), Vec3::new(1.1, 0.04, 1.1), glam::Quat::IDENTITY);
        self.solid(Aabb::span(Vec3::new(h.x - 2.2, g, h.y - 0.4), Vec3::new(h.x - 1.6, g + 0.8, h.y + 0.2)), Paint::Teal);
    }

    /// The ski school: racks of skis, benches, a stove.
    fn lodge_school(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for (x, z) in [(-7.0, -2.0), (0.0, -1.6), (5.4, 3.0)] {
            self.solid(Aabb::span(Vec3::new(x - 1.6, g, z - 0.4), Vec3::new(x + 1.6, g + 0.9, z + 0.4)), Paint::Oak);
            for k in 0..6 {
                self.trim_bar(Vec3::new(x - 1.4 + k as f32 * 0.55, g + 0.2, z - 0.44), Vec3::new(x - 1.4 + k as f32 * 0.55, g + 2.1, z), 0.1, [Paint::Coral, Paint::Teal, Paint::Mustard, Paint::Purple][k % 4]);
            }
        }
        self.column(Vec2::new(9.6, 5.8), 0.5, g, g + 1.3, Paint::Iron);
        self.column(Vec2::new(9.6, 5.8), 0.14, g + 1.3, g + 4.0, Paint::Iron);
        self.decor(Aabb::span(Vec3::new(9.3, g + 0.4, 5.26), Vec3::new(9.9, g + 0.8, 5.32)), Paint::Ember);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(9.0, g + 1.2, 4.4), paint: Paint::Ember, intensity: 70_000.0, range: 11.0, flicker: crate::lighting::Flicker::Fire, ..Default::default() });
        for x in [-6.0, 4.0] {
            self.hanging_light(Vec2::new(x, 0.6), g + 4.0, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(0.0, 7.8), Vec2::NEG_Y, gun::SMG, 1000, 1);
        let m = self.machine(lay, Vec2::new(-11.8, 4.4), Vec2::X, 1, perk_id::QUICKFIX, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(4.0, 7.8), Vec2::NEG_Y, 1, 0, 0.0);
        lay.crates.push(c);
    }

    /// The great hall: a hearth in the middle that you can walk round, antlers and long tables, and
    /// a gallery over the north end.
    fn lodge_great_hall(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        use crate::model::Shape;
        let top = g + 3.2;
        self.deck(-13.0, 13.0, 6.0, 10.8, g, top, 6.0, (-11.0, 11.0), &[-6.0, 0.0, 6.0]);
        self.stairs_z(-13.0, -11.0, 6.0, -1.0, g, top);
        self.stairs_z(11.0, 13.0, 6.0, -1.0, g, top);
        // The hearth: a round kerb, logs, fire, and a copper hood on its chimney.
        self.column(Vec2::new(0.0, -2.0), 1.7, g, g + 0.5, Paint::Cobble);
        for k in 0..5 {
            let a = Vec2::from_angle(k as f32 * TAU / 5.0) * 0.8;
            self.trim_rod(Vec3::new(a.x, g + 0.5, a.y - 2.0), Vec3::new(-a.x * 0.2, g + 1.2, -a.y * 0.2 - 2.0), 0.14, Paint::Walnut);
        }
        for (k, (x, tall)) in [(0.0, 1.0), (0.28, 0.7), (-0.26, 0.75), (0.05, 0.6)].into_iter().enumerate() {
            let paint = if k == 0 { Paint::Glow } else { Paint::Ember };
            self.trim_part(Shape::Cone, paint, Vec3::new(x, g + 0.5 + tall * 0.5, -2.0 + (k as f32 * 2.1).sin() * 0.3), Vec3::new(0.55, tall, 0.55), glam::Quat::IDENTITY);
        }
        self.flames.push(Vec3::new(0.0, g + 0.7, -2.0));
        self.trim_part(Shape::Cone, Paint::Copper, Vec3::new(0.0, g + 3.9, -2.0), Vec3::new(4.2, 1.9, 4.2), glam::Quat::IDENTITY);
        self.trim_rod(Vec3::new(0.0, g + 4.4, -2.0), Vec3::new(0.0, g + 12.4, -2.0), 0.4, Paint::Copper);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(0.0, g + 1.9, -2.0), paint: Paint::Ember, intensity: 330_000.0, range: 22.0, flicker: crate::lighting::Flicker::Fire, ..Default::default() });
        for (x, z) in [(-8.0, -6.6), (8.0, -6.6)] {
            self.solid(Aabb::span(Vec3::new(x - 2.8, g, z - 0.6), Vec3::new(x + 2.8, g + 0.9, z + 0.6)), Paint::Walnut);
            for k in [-1.6f32, 0.4, 1.9] {
                self.decor(Aabb::span(Vec3::new(x + k - 0.06, g + 0.9, z - 0.06), Vec3::new(x + k + 0.06, g + 1.16, z + 0.06)), Paint::Glow);
            }
        }
        // Antlers on the walls between the lamps.
        for x in [-6.0, 6.0] {
            let at = Vec3::new(x, g + 3.6, -10.7);
            self.trim_part(Shape::Shard, Paint::Walnut, at, Vec3::new(0.5, 0.6, 0.5), glam::Quat::IDENTITY);
            for s in [-1.0f32, 1.0] {
                self.trim_bar(at + Vec3::new(s * 0.12, 0.2, 0.0), at + Vec3::new(s * 0.7, 0.8, 0.1), 0.08, Paint::Bone);
                self.trim_bar(at + Vec3::new(s * 0.45, 0.55, 0.05), at + Vec3::new(s * 0.35, 1.05, 0.1), 0.06, Paint::Bone);
                self.trim_bar(at + Vec3::new(s * 0.7, 0.8, 0.1), at + Vec3::new(s * 0.8, 1.25, 0.1), 0.06, Paint::Bone);
            }
        }
        for x in [-11.0, 11.0] {
            self.hanging_light(Vec2::new(x, -3.0), g + 6.4, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(-6.0, -10.8), Vec2::Y, gun::MINIGUN, 2500, 2);
        Self::wall_buy(lay, Vec2::new(16.8, 2.2), Vec2::NEG_X, gun::CARBINE, 1400, 2);
        let m = self.machine(lay, Vec2::new(-16.8, 1.6), Vec2::X, 2, perk_id::SPARE_SOCKET, 2.2);
        lay.perks.push(m);
        lay.forge = Some(self.machine_on(lay, Vec2::new(0.0, 10.8), Vec2::NEG_Y, 2, 0, 1.6, top));
        self.relay(lay, Vec2::new(6.5, 10.8), Vec2::NEG_Y, 2, top);
    }

    fn lodge_kitchen(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // An island of ovens, sides of something hanging up, sacks.
        self.solid(Aabb::span(Vec3::new(-4.0, g, -1.0), Vec3::new(2.6, g + 1.0, 1.0)), Paint::Steel);
        for x in [-3.0, -1.0, 1.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.35, g + 0.3, -1.03), Vec3::new(x + 0.35, g + 0.7, -1.0)), Paint::Ember);
            self.trim_part(crate::model::Shape::Cylinder, Paint::Copper, Vec3::new(x, g + 1.16, 0.0), Vec3::new(0.6, 0.34, 0.6), glam::Quat::IDENTITY);
        }
        for (x, z) in [(-9.6, 5.8), (9.4, 6.2), (8.0, -6.6)] {
            self.solid(Aabb::span(Vec3::new(x - 0.7, g, z - 0.5), Vec3::new(x + 0.7, g + 1.0, z + 0.5)), Paint::Oak);
        }
        for k in 0..5 {
            let at = Vec3::new(-3.4 + k as f32 * 1.3, g + 2.6, 3.6);
            self.trim_rod(at + Vec3::Y * 1.5, at, 0.02, Paint::Iron);
            self.trim_part(crate::model::Shape::Shard, Paint::Coral, at - Vec3::Y * 0.3, Vec3::new(0.4, 0.9, 0.4), glam::Quat::IDENTITY);
        }
        for x in [-6.0, 5.0] {
            self.hanging_light(Vec2::new(x, 0.0), g + 4.0, Paint::White);
        }
        Self::wall_buy(lay, Vec2::new(-4.0, -7.8), Vec2::Y, gun::SHOTGUN, 1200, 3);
        let m = self.machine(lay, Vec2::new(-0.6, 7.8), Vec2::NEG_Y, 3, perk_id::IRON_HIDE, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-10.8, 2.0), Vec2::X, 3, 0, 0.0);
        lay.crates.push(c);
        self.horde_trap(lay, (4.0, 9.4, -4.4, -1.4), Vec2::new(0.4, -7.8), Vec2::Y, 3);
    }

    fn lodge_boilers(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for z in [-6.0, 6.0] {
            self.solid(Aabb::span(Vec3::new(1.0, g, z - 1.5), Vec3::new(6.4, g + 2.6, z + 1.5)), Paint::Iron);
            self.trim_part(crate::model::Shape::Cylinder, Paint::Rust, Vec3::new(3.7, g + 2.5, z), Vec3::new(3.0, 5.4, 1.6), glam::Quat::from_rotation_z(TAU * 0.25));
            self.trim_part(crate::model::Shape::Cylinder, Paint::Ember, Vec3::new(0.97, g + 1.2, z), Vec3::new(1.0, 0.1, 1.0), glam::Quat::from_rotation_z(TAU * 0.25));
            self.lights.push(crate::worldgen::MapLight { at: Vec3::new(-0.6, g + 1.5, z), paint: Paint::Ember, intensity: 110_000.0, range: 12.0, flicker: crate::lighting::Flicker::Fire, ..Default::default() });
            self.column(Vec2::new(5.4, z), 0.3, g + 3.2, g + 10.5, Paint::Rust);
        }
        for x in [-8.4, 8.4] {
            self.decor(Aabb::span(Vec3::new(x - 0.12, g + 3.4, -10.6), Vec3::new(x + 0.12, g + 3.7, 10.6)), Paint::Copper);
        }
        self.crates(Vec2::new(-7.4, -9.0), true);
        self.crates(Vec2::new(-3.6, 5.0), false);
        self.hanging_light(Vec2::new(-4.0, 0.0), g + 5.2, Paint::Spark);
        Self::wall_buy(lay, Vec2::new(-8.8, 5.0), Vec2::X, gun::BATTLE_RIFLE, 1600, 5);
        lay.power = Some(self.machine(lay, Vec2::new(-3.0, -10.8), Vec2::Y, 5, 0, 0.0));
        let c = self.machine(lay, Vec2::new(-8.8, -4.4), Vec2::X, 5, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(3.6, 10.8), Vec2::NEG_Y, 5, g);
    }

    /// The chapel: pews, candles, a round window lit from behind and a bell on the roof.
    fn lodge_chapel(&mut self, lay: &mut HordeLayout, h: f32) {
        let g = lay.ground;
        for z in [-8.4, -4.6, 6.0] {
            for x in [-4.0, 4.0] {
                self.solid(Aabb::span(Vec3::new(x - 1.6, g, z - 0.3), Vec3::new(x + 1.6, g + 0.8, z + 0.3)), Paint::Walnut);
            }
        }
        self.solid(Aabb::span(Vec3::new(2.4, g, 10.4), Vec3::new(5.2, g + 1.0, 11.6)), Paint::Marble);
        for k in 0..6 {
            let at = Vec3::new(2.6 + k as f32 * 0.48, g + 1.0, 11.0);
            self.decor(Aabb::span(at - Vec3::new(0.05, 0.0, 0.05), at + Vec3::new(0.05, 0.2 + 0.08 * (k % 3) as f32, 0.05)), Paint::Glow);
        }
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(3.6, g + 2.0, 9.6), paint: Paint::Glow, intensity: 90_000.0, range: 12.0, flicker: crate::lighting::Flicker::Gutter, ..Default::default() });
        let rose = Vec3::new(0.0, g + 6.3, 13.8);
        for (k, paint) in [Paint::Red, Paint::Violet, Paint::Aether, Paint::Glow, Paint::Red, Paint::Violet, Paint::Aether, Paint::Glow].into_iter().enumerate() {
            let a = Vec2::from_angle(k as f32 * TAU / 8.0) * 0.9;
            self.trim_part(crate::model::Shape::Shard, paint, rose + Vec3::new(a.x, a.y, 0.0), Vec3::new(0.7, 0.7, 0.14), glam::Quat::IDENTITY);
        }
        self.lights.push(crate::worldgen::MapLight { at: rose - Vec3::Z * 2.0, paint: Paint::Violet, intensity: 90_000.0, range: 15.0, ..Default::default() });
        // The bell turret, on the ridge.
        let ridge = g + h + 6.0;
        for (x, z) in [(-0.8, -12.0), (0.8, -12.0), (-0.8, -10.4), (0.8, -10.4)] {
            self.trim_bar(Vec3::new(x, ridge - 1.4, z), Vec3::new(x, ridge + 2.0, z), 0.2, Paint::Walnut);
        }
        self.trim_part(crate::model::Shape::Cone, Paint::Frost, Vec3::new(0.0, ridge + 3.0, -11.2), Vec3::new(3.0, 2.2, 3.0), glam::Quat::IDENTITY);
        self.trim_part(crate::model::Shape::Cone, Paint::Gold, Vec3::new(0.0, ridge + 1.0, -11.2), Vec3::new(1.0, 1.1, 1.0), glam::Quat::IDENTITY);
        Self::wall_buy(lay, Vec2::new(7.3, -5.0), Vec2::NEG_X, gun::BULLPUP, 1400, 6);
        let m = self.machine(lay, Vec2::new(-7.3, 4.0), Vec2::X, 6, perk_id::HAIR_TRIGGER, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(7.3, 7.6), Vec2::NEG_X, 6, 0, 0.0);
        lay.crates.push(c);
    }

    /// The garage: a snow groomer with its lamps on, fuel, tools.
    fn lodge_garage(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        /// Where its middle stands, off to one side of the way through.
        const GROOMER: f32 = 3.8;
        for z in [GROOMER - 1.9, GROOMER + 1.9] {
            self.solid(Aabb::span(Vec3::new(-3.6, g, z - 0.55), Vec3::new(3.6, g + 0.9, z + 0.55)), Paint::Rubber);
        }
        self.solid(Aabb::span(Vec3::new(-3.2, g + 0.5, GROOMER - 1.4), Vec3::new(3.0, g + 1.5, GROOMER + 1.4)), Paint::Coral);
        self.solid(Aabb::span(Vec3::new(-0.4, g + 1.5, GROOMER - 1.3), Vec3::new(2.4, g + 2.8, GROOMER + 1.3)), Paint::Coral);
        self.decor(Aabb::span(Vec3::new(-0.44, g + 1.8, GROOMER - 1.1), Vec3::new(-0.4, g + 2.6, GROOMER + 1.1)), Paint::Ice);
        self.solid(Aabb::span(Vec3::new(-4.7, g + 0.1, GROOMER - 2.6), Vec3::new(-4.3, g + 1.2, GROOMER + 2.6)), Paint::Mustard);
        for z in [GROOMER - 1.0, GROOMER + 1.0] {
            self.trim_part(crate::model::Shape::Cylinder, Paint::White, Vec3::new(-0.5, g + 2.95, z), Vec3::new(0.34, 0.14, 0.34), glam::Quat::from_rotation_z(TAU * 0.25));
        }
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(-3.4, g + 2.8, GROOMER), paint: Paint::White, intensity: 110_000.0, range: 14.0, ..Default::default() });
        for (x, z) in [(-10.6, 6.6), (-9.2, 7.4), (10.6, -7.0)] {
            self.column(Vec2::new(x, z), 0.42, g, g + 1.1, Paint::Rust);
        }
        self.crates(Vec2::new(9.4, 7.0), true);
        for (x, z) in [(-8.0, -4.0), (7.0, -4.0)] {
            self.hanging_light(Vec2::new(x, z), g + 5.4, Paint::Spark);
        }
        Self::wall_buy(lay, Vec2::new(8.0, -8.8), Vec2::Y, gun::BREACHER, 1500, 9);
        Self::wall_buy(lay, Vec2::new(0.0, 8.8), Vec2::NEG_Y, gun::DRUM_SMG, 1300, 9);
        let m = self.machine(lay, Vec2::new(12.8, -1.0), Vec2::NEG_X, 9, perk_id::SCRAP_MAGNET, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(4.4, 8.8), Vec2::NEG_Y, 9, 0, 0.0);
        lay.crates.push(c);
    }

    /// The bath house: two hot pools glowing in the dark, steam, benches.
    fn lodge_baths(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for (x, z, r) in [(-6.6, 1.0, 3.0), (2.4, 0.8, 2.6)] {
            self.column(Vec2::new(x, z), r, g, g + 0.55, Paint::Marble);
            self.trim_part(crate::model::Shape::Cylinder, Paint::Aether, Vec3::new(x, g + 0.57, z), Vec3::new((r - 0.35) * 2.0, 0.05, (r - 0.35) * 2.0), glam::Quat::IDENTITY);
            self.lights.push(crate::worldgen::MapLight { at: Vec3::new(x, g + 1.5, z), paint: Paint::Aether, intensity: 120_000.0, range: 13.0, ..Default::default() });
        }
        for (x, z, w) in [(9.6, 3.0, 0.45), (-1.8, -7.0, 0.7), (9.4, -7.0, 0.6)] {
            self.solid(Aabb::span(Vec3::new(x - w, g, z - 0.45), Vec3::new(x + w, g + 0.85, z + 0.45)), Paint::Bamboo);
        }
        self.hanging_light(Vec2::new(8.4, 0.0), g + 4.2, Paint::Glow);
        Self::wall_buy(lay, Vec2::new(4.0, -8.8), Vec2::Y, gun::CQB, 1200, 10);
        Self::wall_buy(lay, Vec2::new(-1.0, 8.8), Vec2::NEG_Y, gun::PDW, 1100, 10);
        let m = self.machine(lay, Vec2::new(12.8, 5.6), Vec2::NEG_X, 10, perk_id::FLEETFOOT, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-10.0, 8.8), Vec2::NEG_Y, 10, 0, 0.0);
        lay.crates.push(c);
        self.horde_trap(lay, (6.2, 11.8, -4.6, -1.6), Vec2::new(7.4, -8.8), Vec2::Y, 10);
    }
}
