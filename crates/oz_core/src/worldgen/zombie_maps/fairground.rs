//! Hollowmoon Fair: a travelling fair that never travelled on, in a hollow of an autumn wood. You
//! start at the ticket gate. The midway leads from there to the roundabout in the middle; round
//! it stand the big top, the hall of mirrors, the ghost train, the big wheel, the prize hall, the
//! generator that ran it all, the wagons people lived in and the barns their animals did.

use super::*;
use super::sites::rounded_tent;

pub(super) const FAIR_GROUND: f32 = 0.6;

impl World {
    pub(in crate::worldgen) fn hollow_fair(&mut self, rng: &mut Rng) {
        let g = FAIR_GROUND;
        let mut lay = HordeLayout { name: "HOLLOWMOON FAIR", ground: g, ..Default::default() };
        use Cut::{Door, Pass, Window};
        let v = Vec2::new;
        lay.zones = Self::zones(&["TICKET GATE", "MIDWAY", "BIG TOP", "HALL OF MIRRORS", "GHOST TRAIN", "ROUNDABOUT", "BIG WHEEL", "ANIMAL BARNS", "SHOW WAGONS", "GENERATOR", "PRIZE HALL"].map(|n| (n, None)));
        self.land = Some(Box::new(Land {
            ground: g,
            cliff: 4.4,
            thick: 15.0,
            beyond: Beyond::Hills,
            rough: 2.0,
            humps: 0.35,
            colors: [[0.36, 0.30, 0.17], [0.42, 0.33, 0.22], [0.27, 0.24, 0.21], [0.45, 0.28, 0.12], [0.30, 0.25, 0.18]],
            peaks: vec![(v(-88.0, 4.0), 24.0, 7.0), (v(86.0, -34.0), 22.0, 6.0), (v(20.0, 20.0), 10.0, 3.0), (v(-16.0, 46.0), 9.0, 2.6)],
            ..Default::default()
        }));
        let hall = |x: f32, z: f32, yaw: f32| Pose { from: Vec2::ZERO, to: v(x, z), yaw };
        let gate = hall(-2.0, -66.0, 0.12);
        let midway = hall(3.0, -24.0, -0.18);
        let top = hall(-41.0, -8.0, 0.42);
        let mirrors = hall(43.0, -44.0, -0.34);
        let ghost = hall(50.0, 6.0, 0.16);
        let barns = hall(-50.0, -54.0, 0.24);
        let wagons = hall(-62.0, 36.0, -0.26);
        let power = hall(-38.0, 76.0, 0.18);
        let prize = hall(8.0, 66.0, -0.1);
        const WHEEL: Vec2 = Vec2::new(54.0, 56.0);
        const ROUNDABOUT: Vec2 = Vec2::new(0.0, 22.0);

        let halls: [(u8, Pose, (f32, f32, f32, f32), f32, Paint, Paint, Sides, &[Way]); 7] = [
            (2, top, (-15.0, 15.0, -13.0, 13.0), 4.4, Paint::Coral, Paint::Adobe,
                Sides { south: &[Window(-9.0, 2, 0.0), Door(1.0, 2.4)], north: &[Pass(-4.0, 2.4), Window(8.0, 2, 0.0)], west: &[Window(-6.0, 2, 0.0), Window(4.0, 2, 0.0)], east: &[Door(-3.0, 2.4), Window(6.0, 2, 0.0)], ..Default::default() },
                &[(v(1.0, -13.0), true, (7, 2), 1000, false), (v(15.0, -3.0), false, (1, 2), 1250, false)]),
            (3, mirrors, (-12.0, 12.0, -8.0, 8.0), 3.8, Paint::Purple, Paint::Slate,
                Sides { south: &[Window(-6.0, 3, 0.0), Window(1.0, 3, 0.0), Window(8.0, 3, 0.0)], north: &[Door(-7.5, 2.4), Pass(4.0, 2.4)], west: &[Door(-1.0, 2.4)], east: &[Window(-3.5, 3, 0.0), Window(3.5, 3, 0.0)], ..Default::default() },
                &[(v(-12.0, -1.0), false, (0, 3), 750, false), (v(-7.5, 8.0), true, (1, 3), 1000, false)]),
            (4, ghost, (-6.0, 6.0, -19.0, 19.0), 4.0, Paint::Navy, Paint::Slate,
                Sides { south: &[Door(0.0, 2.4)], north: &[Door(1.0, 2.4)], west: &[Window(-11.0, 4, 0.0), Door(3.0, 2.4)], east: &[Window(-13.0, 4, 0.0), Window(-5.0, 4, 0.0), Window(4.0, 4, 0.0), Window(12.0, 4, 0.0)], ..Default::default() },
                &[(v(0.0, -19.0), true, (3, 4), 1000, true), (v(1.0, 19.0), true, (6, 4), 1250, false), (v(-6.0, 3.0), false, (5, 4), 1250, false)]),
            (7, barns, (-13.0, 13.0, -7.5, 7.5), 4.2, Paint::Planks, Paint::Thatch,
                Sides { south: &[Window(-8.0, 7, 0.0), Window(0.0, 7, 0.0), Window(8.0, 7, 0.0)], north: &[Pass(3.0, 2.4), Window(-7.0, 7, 0.0)], west: &[Window(0.0, 7, 0.0)], east: &[Door(0.0, 2.4)], ..Default::default() },
                &[(v(13.0, 0.0), false, (0, 7), 750, false)]),
            (8, wagons, (-8.0, 8.0, -13.0, 13.0), 4.0, Paint::Teal, Paint::Oak,
                Sides { south: &[Door(1.0, 2.4)], north: &[Pass(3.0, 2.4)], west: &[Window(-8.0, 8, 0.0), Window(0.0, 8, 0.0), Window(8.0, 8, 0.0)], east: &[Door(-1.0, 2.4)], ..Default::default() },
                &[(v(1.0, -13.0), true, (2, 8), 1000, false), (v(8.0, -1.0), false, (5, 8), 1250, false)]),
            (9, power, (-10.0, 10.0, -7.5, 7.5), 4.6, Paint::Rust, Paint::Concrete,
                Sides { south: &[Door(-4.0, 2.4)], north: &[Window(-5.0, 9, 0.0), Window(5.0, 9, 0.0)], west: &[Window(0.0, 9, 0.0)], east: &[Pass(-1.0, 2.4)], ..Default::default() },
                &[(v(-4.0, -7.5), true, (8, 9), 1000, false)]),
            (10, prize, (-14.0, 14.0, -10.0, 10.0), 7.0, Paint::Mustard, Paint::Tile,
                Sides { south: &[Window(-8.0, 10, 0.0), Door(0.0, 2.4), Window(8.0, 10, 0.0)], north: &[Window(-9.0, 10, 0.0), Window(9.0, 10, 0.0)], west: &[Door(-3.0, 2.4)], east: &[Door(-3.0, 2.4)], ..Default::default() },
                &[(v(0.0, -10.0), true, (5, 10), 1500, false), (v(-14.0, -3.0), false, (9, 10), 1500, true), (v(14.0, -3.0), false, (6, 10), 1500, false)]),
        ];
        for (zone, pose, rect, h, wall, floor, sides, ways) in halls {
            let m = self.mark(&lay);
            if zone == 2 {
                self.shell(&mut lay, rect, h, (wall, floor), sides, ways);
                self.big_top(&mut lay, rect, h);
            } else {
                self.hall(&mut lay, rect, h, (wall, floor, Paint::Gold), sides, ways, false);
            }
            match zone {
                2 => {}
                3 => self.fair_mirrors(&mut lay),
                4 => self.fair_ghost_train(&mut lay),
                7 => self.fair_barns(&mut lay),
                8 => self.fair_wagons(&mut lay),
                9 => self.fair_generator(&mut lay),
                _ => self.fair_prizes(&mut lay),
            }
            self.erect(&mut lay, m, &[zone], rect, pose);
        }

        // ---- Out in the open.
        let m = self.mark(&lay);
        self.fair_gate(&mut lay);
        self.back_up(&lay, &m, Paint::Planks);
        self.set_down(&mut lay, m, gate);
        let m = self.mark(&lay);
        self.fair_midway(&mut lay, rng);
        self.back_up(&lay, &m, Paint::Planks);
        self.set_down(&mut lay, m, midway);
        for (c, zone) in [(ROUNDABOUT, 5u8), (WHEEL, 6)] {
            let m = self.mark(&lay);
            let c2 = self.machine(&mut lay, v(-9.8, -4.0), Vec2::X, zone, 0, 0.0);
            lay.crates.push(c2);
            if zone == 5 {
                Self::wall_buy(&mut lay, v(-9.8, 1.0), Vec2::X, gun::BURST, 1200, zone);
                self.relay(&mut lay, v(-9.8, -8.0), Vec2::X, zone, g);
            } else {
                Self::wall_buy(&mut lay, v(-9.8, 1.0), Vec2::X, gun::LEVER, 1000, zone);
                self.relay(&mut lay, v(-9.8, 5.0), Vec2::X, zone, g);
            }
            self.back_up(&lay, &m, Paint::Planks);
            self.set_down(&mut lay, m, Pose { from: Vec2::ZERO, to: c, yaw: if zone == 5 { 1.2 } else { -2.4 } });
        }
        self.carousel(ROUNDABOUT);
        self.ferris_wheel(WHEEL + v(1.0, 3.0), 10.5);
        self.helter_skelter(v(-10.5, 29.0));
        self.fairy_lights(&[(-9.0, 12.0), (-1.0, 11.0), (8.0, 13.0), (12.5, 21.0), (10.0, 30.0)]);
        self.fairy_lights(&[(41.0, 50.0), (47.0, 46.0), (55.0, 44.5), (63.0, 47.0)]);

        self.clearing(&mut lay, 0, &[(-9.0, -66.0, 14.5), (6.0, -67.0, 14.5)]);
        self.clearing(&mut lay, 1, &[(1.0, -34.0, 10.5), (4.0, -14.0, 10.5)]);
        self.clearing(&mut lay, 5, &[(-6.0, 23.0, 16.5), (4.0, 22.0, 16.0)]);
        self.clearing(&mut lay, 6, &[(50.0, 56.0, 16.0), (60.0, 57.0, 15.0)]);

        // ---- The ways between.
        let out = |pose: Pose, x: f32, z: f32| pose.world(v(x, z));
        self.trail(&mut lay, 0, &[v(-20.0, -64.0), v(-28.0, -60.0), out(barns, 13.5, 0.0)], 2.9);
        self.trail(&mut lay, 0, &[v(16.0, -62.0), v(24.0, -52.0), out(mirrors, -12.5, -1.0)], 2.9);
        self.trail(&mut lay, 7, &[out(barns, 3.0, 8.0), v(-44.0, -38.0), v(-40.0, -30.0), out(top, 1.0, -13.5)], 2.8);
        self.trail(&mut lay, 1, &[v(-2.0, -18.0), v(-14.0, -18.0), out(top, 15.5, -3.0)], 2.8);
        self.trail(&mut lay, 1, &[v(6.0, -30.0), v(20.0, -29.0), v(30.0, -31.0), out(mirrors, -7.5, 8.5)], 2.8);
        self.trail(&mut lay, 3, &[out(mirrors, 4.0, 8.5), v(52.0, -28.0), v(46.0, -20.0), out(ghost, 0.0, -19.5)], 2.8);
        self.trail(&mut lay, 5, &[v(14.0, 20.0), v(26.0, 14.0), v(36.0, 12.0), out(ghost, -6.5, 3.0)], 2.8);
        self.trail(&mut lay, 6, &[v(53.0, 46.0), v(56.0, 36.0), out(ghost, 1.0, 19.5)], 2.9);
        self.trail(&mut lay, 2, &[out(top, -4.0, 13.5), v(-44.0, 12.0), v(-58.0, 14.0), out(wagons, 1.0, -13.5)], 2.8);
        self.trail(&mut lay, 5, &[v(-18.0, 26.0), v(-32.0, 30.0), v(-42.0, 34.0), out(wagons, 8.5, -1.0)], 2.8);
        self.trail(&mut lay, 8, &[out(wagons, 3.0, 13.5), v(-60.0, 58.0), v(-50.0, 62.0), out(power, -4.0, -8.0)], 2.8);
        self.trail(&mut lay, 5, &[v(2.0, 36.0), v(8.0, 44.0), out(prize, 0.0, -10.5)], 2.9);
        self.trail(&mut lay, 9, &[out(power, 10.5, -1.0), v(-20.0, 74.0), v(-14.0, 66.0), out(prize, -14.5, -3.0)], 2.8);
        self.trail(&mut lay, 6, &[v(42.0, 60.0), v(32.0, 64.0), out(prize, 14.5, -3.0)], 2.9);
        self.gated(&mut lay, &[v(0.0, -58.0), v(-3.0, -53.0), v(0.0, -43.0), v(1.0, -36.0)], 2.9, 1, (0, 1), 750, false, Paint::Planks);
        self.gated(&mut lay, &[v(4.0, -10.0), v(6.0, -5.0), v(3.0, 4.0), v(1.0, 12.0)], 2.9, 1, (1, 5), 1000, true, Paint::Planks);

        // ---- Out of the wood they come.
        for (zone, from, to) in [
            (0u8, v(-12.0, -74.0), v(-18.0, -91.0)),
            (0, v(4.0, -76.0), v(6.0, -93.0)),
            (0, v(18.0, -72.0), v(33.0, -82.0)),
            (1, v(10.0, -14.0), v(25.0, -9.0)),
            (5, v(14.0, 30.0), v(27.0, 39.0)),
            (6, v(66.0, 50.0), v(84.0, 45.0)),
            (6, v(66.0, 64.0), v(82.0, 72.0)),
            (6, v(52.0, 66.0), v(49.0, 84.0)),
        ] {
            self.breach(&mut lay, zone, from, to, Paint::Planks);
        }

        self.spawn = out(gate, 0.0, 0.0);
        lay.crates.sort_by_key(|c| c.zone != 7);
        self.wonder_parts(&mut lay, [(out(top, 4.0, 4.0), 2), (out(wagons, 0.0, 4.0), 8), (WHEEL + v(-6.0, -8.0), 6)]);
        self.finish_horde(lay);
        self.wilds(rng, &[(PropKind::Tree, 3.4, 5.8), (PropKind::Tree, 2.6, 4.4), (PropKind::Pine, 4.0, 7.0), (PropKind::Bare, 2.6, 4.2), (PropKind::Bush, 0.9, 1.8), (PropKind::Bush, 0.9, 1.6)], 620, 24);
    }

    /// The gate: an arch of bulbs with a moon on it, a ticket booth, and what a squad starts with.
    fn fair_gate(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // The arch, over the way on.
        const ARCH: usize = 12;
        let on = |k: usize, r: f32| {
            let a = k as f32 * std::f32::consts::PI / ARCH as f32;
            Vec3::new(a.cos() * r, g + 2.6 + a.sin() * r * 0.62, 7.6)
        };
        for s in [-1.0f32, 1.0] {
            self.solid(Aabb::new(Vec3::new(s * 5.0, g + 1.3, 7.6), Vec3::new(0.32, 1.4, 0.32)), Paint::Coral);
        }
        for k in 0..ARCH {
            self.trim_bar(on(k, 5.0), on(k + 1, 5.0), 0.5, if k % 2 == 0 { Paint::Coral } else { Paint::Cream });
            self.trim_part(crate::model::Shape::Shard, [Paint::Glow, Paint::Red, Paint::Aether][k % 3], on(k, 5.4), Vec3::splat(0.26), glam::Quat::IDENTITY);
        }
        // A moon, hollow.
        let moon = Vec3::new(0.0, g + 7.4, 7.6);
        for k in 0..16 {
            let at = |k: usize| moon + glam::Quat::from_rotation_z(k as f32 * TAU / 16.0) * Vec3::X * 1.3;
            self.trim_rod(at(k), at(k + 1), 0.1, if k % 5 == 3 { Paint::Iron } else { Paint::Glow });
        }
        self.lights.push(crate::worldgen::MapLight { at: moon - Vec3::Z * 1.6, paint: Paint::Glow, intensity: 160_000.0, range: 22.0, ..Default::default() });
        // The booth, its window still lit.
        let c = Vec2::new(6.4, 3.4);
        self.solid(Aabb::span(Vec3::new(c.x - 1.1, g, c.y - 1.1), Vec3::new(c.x + 1.1, g + 2.5, c.y + 1.1)), Paint::Teal);
        self.trim_part(crate::model::Shape::Cone, Paint::Coral, Vec3::new(c.x, g + 3.0, c.y), Vec3::new(3.6, 1.1, 3.6), glam::Quat::IDENTITY);
        self.decor(Aabb::span(Vec3::new(c.x - 0.6, g + 1.1, c.y - 1.13), Vec3::new(c.x + 0.6, g + 1.9, c.y - 1.1)), Paint::Glow);
        self.solid(Aabb::span(Vec3::new(c.x - 0.8, g, c.y - 1.5), Vec3::new(c.x + 0.8, g + 1.0, c.y - 1.1)), Paint::Oak);
        self.crates(Vec2::new(-6.5, -7.6), true);
        self.crates(Vec2::new(-5.0, 2.6), false);
        self.lamp(Vec2::new(9.0, -8.6));
        self.lamp(Vec2::new(-9.0, 8.0));
        Self::wall_buy(lay, Vec2::new(2.5, -9.8), Vec2::Y, gun::PISTOL, 0, 0);
        Self::wall_buy(lay, Vec2::new(-1.5, -9.8), Vec2::Y, gun::DMR, 500, 0);
        Self::wall_buy(lay, Vec2::new(-13.8, -3.0), Vec2::X, gun::MACHINE_PISTOL, 600, 0);
        lay.altar = Some(self.machine(lay, Vec2::new(-13.8, 2.0), Vec2::X, 0, 0, 0.0));
        let m = self.machine(lay, Vec2::new(13.8, 0.0), Vec2::NEG_X, 0, perk_id::PATCH_UP, 2.2);
        lay.perks.push(m);
        lay.bench = Some(self.machine(lay, Vec2::new(13.8, -4.0), Vec2::NEG_X, 0, 0, 1.0));
        lay.mod_bench = Some(self.machine(lay, Vec2::new(13.8, -7.5), Vec2::NEG_X, 0, 0, 1.0));
    }

    /// The midway: stalls down both sides under strings of bulbs, a coconut shy, a test of
    /// strength.
    fn fair_midway(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        for (x, z, face) in [(-6.6, -6.0, Vec2::X), (-6.8, 8.6, Vec2::X), (6.8, -1.0, Vec2::NEG_X), (6.6, -11.0, Vec2::NEG_X)] {
            self.market_stall(Vec2::new(x, z), face, rng);
        }
        self.fairy_lights(&[(-4.2, -13.0), (-3.8, -4.0), (-4.2, 5.0), (-3.8, 13.0)]);
        self.fairy_lights(&[(4.2, -14.0), (4.0, -5.0), (4.2, 4.0), (4.0, 12.0)]);
        // The test of strength: a tall scale with a bell on it.
        self.solid(Aabb::span(Vec3::new(5.4, g, 7.0), Vec3::new(6.2, g + 5.2, 7.4)), Paint::Mustard);
        for k in 0..6 {
            self.decor(Aabb::span(Vec3::new(5.5, g + 0.8 + k as f32 * 0.7, 6.97), Vec3::new(6.1, g + 1.2 + k as f32 * 0.7, 7.0)), if k > 3 { Paint::Red } else { Paint::Cream });
        }
        self.trim_part(crate::model::Shape::Shard, Paint::Gold, Vec3::new(5.8, g + 5.5, 7.2), Vec3::splat(0.7), glam::Quat::IDENTITY);
        self.solid(Aabb::span(Vec3::new(5.4, g, 5.4), Vec3::new(6.2, g + 0.45, 6.2)), Paint::Coral);
        Self::wall_buy(lay, Vec2::new(-9.0, 1.5), Vec2::X, gun::SMG, 1000, 1);
        Self::wall_buy(lay, Vec2::new(9.0, 4.0), Vec2::NEG_X, gun::BREACHER, 1500, 1);
        let m = self.machine(lay, Vec2::new(-9.0, -1.8), Vec2::X, 1, perk_id::QUICKFIX, 2.2);
        lay.perks.push(m);
        self.relay(lay, Vec2::new(9.0, -5.6), Vec2::NEG_X, 1, g);
    }

    /// The big top: a striped tent over a ring of sawdust, benches round it, two king poles and
    /// a trapeze.
    fn big_top(&mut self, lay: &mut HordeLayout, rect: (f32, f32, f32, f32), h: f32) {
        let g = lay.ground;
        rounded_tent(self, rect, g + h, 6.6, (Paint::Coral, Paint::Cream));
        // The ring.
        const RING: f32 = 5.4;
        for k in 0..18 {
            // (Three gaps to walk in through.)
            if k % 6 == 0 {
                continue;
            }
            let at = |k: f32| Vec2::from_angle(k * TAU / 18.0) * RING;
            let (a, b) = (at(k as f32), at(k as f32 + 1.0));
            let mut kerb = Aabb::new(Vec3::new((a.x + b.x) * 0.5, g + 0.22, (a.y + b.y) * 0.5), Vec3::new(a.distance(b) * 0.5, 0.24, 0.2));
            kerb.yaw = f32::atan2(-(b.y - a.y), b.x - a.x);
            self.solid(kerb, if k % 2 == 0 { Paint::Coral } else { Paint::Cream });
        }
        for x in [-7.6, 7.6] {
            self.column(Vec2::new(x, 0.0), 0.22, g, g + h + 4.6, Paint::Oak);
            self.trim_part(crate::model::Shape::Shard, Paint::Glow, Vec3::new(x, g + 3.4, 0.0), Vec3::splat(0.5), glam::Quat::IDENTITY);
        }
        // The trapeze, up between them.
        let bar = Vec3::new(0.0, g + 5.4, 0.0);
        for x in [-0.6, 0.6] {
            self.trim_rod(bar + Vec3::X * x, bar + Vec3::new(x, 3.8, 0.0), 0.03, Paint::Bone);
        }
        self.trim_rod(bar - Vec3::X * 0.7, bar + Vec3::X * 0.7, 0.05, Paint::Gold);
        self.trim_rod(Vec3::new(-7.6, g + h + 3.6, 0.0), Vec3::new(7.6, g + h + 3.6, 0.0), 0.04, Paint::Dark);
        // Benches in the corners, and drums to stand things on.
        for (x, z) in [(-11.0, 10.4), (11.0, -10.4)] {
            self.solid(Aabb::span(Vec3::new(x - 2.2, g, z - 0.5), Vec3::new(x + 2.2, g + 0.5, z + 0.5)), Paint::Oak);
        }
        for (x, z) in [(-2.4, 1.8), (2.6, -1.6)] {
            self.column(Vec2::new(x, z), 0.6, g, g + 0.9, Paint::Mustard);
        }
        self.crates(Vec2::new(-13.4, -11.4), true);
        for (x, paint) in [(-4.0, Paint::Glow), (4.0, Paint::Red)] {
            self.lights.push(crate::worldgen::MapLight { at: Vec3::new(x, g + 4.2, 0.0), paint, intensity: 130_000.0, range: 17.0, ..Default::default() });
        }
        Self::wall_buy(lay, Vec2::new(3.0, 12.8), Vec2::NEG_Y, gun::CARBINE, 1400, 2);
        let m = self.machine(lay, Vec2::new(-14.8, 0.0), Vec2::X, 2, perk_id::HAIR_TRIGGER, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-4.5, -12.8), Vec2::Y, 2, 0, 0.0);
        lay.crates.push(c);
    }

    /// The hall of mirrors: panes to lose your way among, each with a lit edge.
    fn fair_mirrors(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for (x, z, long, along_x) in [(-7.6, -3.6, 1.7, false), (-4.4, 2.6, 2.0, true), (-3.0, -3.4, 1.9, true), (0.6, 0.4, 2.0, false), (4.6, -3.4, 1.8, true), (4.4, 2.8, 1.6, false), (8.4, 0.0, 1.8, false)] {
            let half = if along_x { Vec3::new(long, 1.35, 0.1) } else { Vec3::new(0.1, 1.35, long) };
            let c = Vec3::new(x, g + 1.35, z);
            self.solid(Aabb::new(c, half), Paint::Gold);
            let pane = if along_x { Vec3::new(long - 0.14, 1.2, 0.12) } else { Vec3::new(0.12, 1.2, long - 0.14) };
            self.decor(Aabb::new(c, pane), Paint::Ice);
            self.decor(Aabb::new(c + Vec3::Y * 1.4, Vec3::new(half.x + 0.03, 0.05, half.z + 0.03)), Paint::Violet);
        }
        for (x, paint) in [(-8.0, Paint::Violet), (0.0, Paint::Aether), (8.0, Paint::Violet)] {
            self.hanging_light(Vec2::new(x, 0.0), g + 3.8, paint);
        }
        self.crates(Vec2::new(-10.6, 6.6), false);
        Self::wall_buy(lay, Vec2::new(-11.8, -5.2), Vec2::X, gun::PDW, 1100, 3);
        Self::wall_buy(lay, Vec2::new(8.6, 7.8), Vec2::NEG_Y, gun::BULLPUP, 1400, 3);
        let m = self.machine(lay, Vec2::new(11.8, 6.4), Vec2::NEG_X, 3, perk_id::IRON_HIDE, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-1.6, 7.8), Vec2::NEG_Y, 3, 0, 0.0);
        lay.crates.push(c);
    }

    /// The ghost train: rails down the middle, cars stopped where the power failed, tombstones,
    /// and painted ghosts that still glow.
    fn fair_ghost_train(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for x in [-0.6, 0.6] {
            self.flat(x - 0.05, x + 0.05, -18.6, 18.6, g + 0.03, Paint::Steel);
        }
        let mut z = -18.0;
        while z < 18.5 {
            self.flat(-0.9, 0.9, z - 0.12, z + 0.12, g + 0.012, Paint::Wood);
            z += 1.2;
        }
        for (z, paint) in [(-9.0, Paint::Violet), (10.0, Paint::Green)] {
            self.solid(Aabb::span(Vec3::new(-0.8, g + 0.15, z - 1.1), Vec3::new(0.8, g + 0.95, z + 1.1)), Paint::Purple);
            self.solid(Aabb::span(Vec3::new(-0.8, g + 0.95, z + 0.7), Vec3::new(0.8, g + 1.7, z + 1.1)), Paint::Purple);
            // A skull for a figurehead.
            self.trim_part(crate::model::Shape::Shard, Paint::Bone, Vec3::new(0.0, g + 0.9, z - 1.25), Vec3::new(0.7, 0.7, 0.5), glam::Quat::IDENTITY);
            for x in [-0.14, 0.14] {
                self.trim_part(crate::model::Shape::Shard, paint, Vec3::new(x, g + 0.95, z - 1.48), Vec3::splat(0.16), glam::Quat::IDENTITY);
            }
        }
        for (x, z, h) in [(-4.4, -15.0, 1.3), (4.3, -17.0, 1.1), (4.4, 0.0, 1.4), (-4.5, 8.0, 1.2), (3.0, 16.6, 1.3), (-3.4, 16.0, 1.0)] {
            self.solid(Aabb::span(Vec3::new(x - 0.45, g, z - 0.14), Vec3::new(x + 0.45, g + h, z + 0.14)), Paint::Slate);
            self.trim_part(crate::model::Shape::Cylinder, Paint::Slate, Vec3::new(x, g + h, z), Vec3::new(0.9, 0.28, 0.9), glam::Quat::from_rotation_x(TAU * 0.25));
        }
        // Ghosts, high on the walls.
        for (z, paint) in [(-15.0, Paint::Aether), (-2.0, Paint::Green), (13.0, Paint::Aether)] {
            let at = Vec3::new(-5.7, g + 3.1, z);
            self.trim_part(crate::model::Shape::Shard, paint, at + Vec3::Y * 0.2, Vec3::new(0.16, 0.9, 0.8), glam::Quat::IDENTITY);
            self.trim_part(crate::model::Shape::Cone, paint, at - Vec3::Y * 0.35, Vec3::new(0.16, 0.9, 0.9), glam::Quat::IDENTITY);
            for s in [-0.16, 0.16] {
                self.trim_part(crate::model::Shape::Shard, Paint::Dark, at + Vec3::new(0.09, 0.3, s), Vec3::new(0.06, 0.2, 0.14), glam::Quat::IDENTITY);
            }
        }
        for (z, paint) in [(-13.0, Paint::Violet), (-1.0, Paint::Green), (13.0, Paint::Violet)] {
            self.hanging_light(Vec2::new(0.0, z), g + 4.0, paint);
        }
        Self::wall_buy(lay, Vec2::new(-5.8, -6.0), Vec2::X, gun::CQB, 1200, 4);
        self.relay(lay, Vec2::new(5.8, 8.0), Vec2::NEG_X, 4, g);
        self.horde_trap(lay, (-5.4, 5.4, -4.4, -1.4), Vec2::new(-5.8, -8.4), Vec2::X, 4);
    }

    /// The barns: stalls full of straw, a wagon wheel, lanterns.
    fn fair_barns(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for x in [-9.0, -4.5, 4.5] {
            self.solid(Aabb::span(Vec3::new(x - 0.08, g, -7.3), Vec3::new(x + 0.08, g + 1.3, -3.6)), Paint::Oak);
        }
        for (x, z) in [(-11.0, -4.0), (-6.6, 5.6), (6.6, 4.8)] {
            self.solid(Aabb::span(Vec3::new(x - 0.8, g, z - 0.55), Vec3::new(x + 0.8, g + 0.9, z + 0.55)), Paint::Thatch);
        }
        self.solid(Aabb::span(Vec3::new(5.9, g + 0.9, 4.35), Vec3::new(7.3, g + 1.7, 5.25)), Paint::Thatch);
        for x in [-8.0, 1.0, 9.0] {
            self.hanging_light(Vec2::new(x, 0.0), g + 4.2, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(-2.0, 7.3), Vec2::NEG_Y, gun::SHOTGUN, 1200, 7);
        let m = self.machine(lay, Vec2::new(-12.8, 4.4), Vec2::X, 7, perk_id::FLEETFOOT, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(10.4, 7.3), Vec2::NEG_Y, 7, 0, 0.0);
        lay.crates.push(c);
    }

    /// The wagons: under one roof for the winter, bunks and costumes and a mirror with bulbs.
    fn fair_wagons(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for (x, z, paint) in [(-3.0, -7.0, Paint::Coral), (-2.6, 5.0, Paint::Mustard)] {
            self.solid(Aabb::span(Vec3::new(x - 1.2, g + 0.5, z - 2.3), Vec3::new(x + 1.2, g + 2.6, z + 2.3)), paint);
            self.solid(Aabb::span(Vec3::new(x - 1.0, g, z - 1.9), Vec3::new(x + 1.0, g + 0.5, z + 1.9)), Paint::Dark);
            self.trim_part(crate::model::Shape::Cylinder, Paint::Cream, Vec3::new(x, g + 2.55, z), Vec3::new(2.7, 4.9, 1.1), glam::Quat::from_rotation_x(TAU * 0.25));
            for (s, w) in [(-1.24, -1.4), (-1.24, 1.4), (1.24, -1.4), (1.24, 1.4)] {
                self.trim_part(crate::model::Shape::Cylinder, Paint::Gold, Vec3::new(x + s, g + 0.5, z + w), Vec3::new(1.0, 0.12, 1.0), glam::Quat::from_rotation_z(TAU * 0.25));
            }
            self.decor(Aabb::new(Vec3::new(x + 1.22, g + 1.7, z), Vec3::new(0.02, 0.35, 0.5)), Paint::Glow);
        }
        self.solid(Aabb::span(Vec3::new(5.4, g, 6.6), Vec3::new(7.6, g + 1.0, 7.8)), Paint::Oak);
        self.crates(Vec2::new(6.6, -11.4), true);
        for (x, z, paint) in [(3.4, -8.0, Paint::Glow), (3.0, 3.0, Paint::Coral), (2.0, 10.0, Paint::Glow)] {
            self.hanging_light(Vec2::new(x, z), g + 4.0, paint);
        }
        Self::wall_buy(lay, Vec2::new(-3.6, 12.8), Vec2::NEG_Y, gun::DRUM_SMG, 1300, 8);
        let m = self.machine(lay, Vec2::new(-4.0, -12.8), Vec2::Y, 8, perk_id::SCRAP_MAGNET, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(7.8, 10.6), Vec2::NEG_X, 8, 0, 0.0);
        lay.crates.push(c);
        self.horde_trap(lay, (1.6, 6.6, -6.4, -3.4), Vec2::new(7.8, -7.8), Vec2::NEG_X, 8);
    }

    /// The generator: a steam engine off a showman's wagon, all brass, and drums of cable.
    fn fair_generator(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        self.solid(Aabb::span(Vec3::new(-3.0, g, -1.4), Vec3::new(3.6, g + 0.6, 1.4)), Paint::Dark);
        self.solid(Aabb::span(Vec3::new(-2.8, g + 0.6, -0.9), Vec3::new(3.4, g + 2.2, 0.9)), Paint::Moss);
        self.trim_part(crate::model::Shape::Cylinder, Paint::Moss, Vec3::new(0.3, g + 1.6, 0.0), Vec3::new(2.0, 6.0, 2.0), glam::Quat::from_rotation_z(TAU * 0.25));
        for x in [-1.8, 0.2, 2.2] {
            self.trim_part(crate::model::Shape::Cylinder, Paint::Gold, Vec3::new(x, g + 1.6, 0.0), Vec3::new(2.08, 0.16, 2.08), glam::Quat::from_rotation_z(TAU * 0.25));
        }
        self.column(Vec2::new(2.6, 0.0), 0.26, g + 2.2, g + 4.4, Paint::Copper);
        self.trim_part(crate::model::Shape::Cylinder, Paint::Coral, Vec3::new(-1.2, g + 1.5, -1.3), Vec3::new(2.2, 0.2, 2.2), glam::Quat::from_rotation_x(TAU * 0.25));
        for (x, z) in [(-8.4, 5.6), (7.4, 5.4)] {
            self.column(Vec2::new(x, z), 0.75, g, g + 0.95, Paint::Oak);
        }
        for x in [-6.0, 6.0] {
            self.hanging_light(Vec2::new(x, -2.5), g + 4.6, Paint::Spark);
        }
        Self::wall_buy(lay, Vec2::new(4.0, -7.3), Vec2::Y, gun::BATTLE_RIFLE, 1600, 9);
        lay.power = Some(self.machine(lay, Vec2::new(0.0, 7.3), Vec2::NEG_Y, 9, 0, 0.0));
        let c = self.machine(lay, Vec2::new(-9.8, -4.6), Vec2::X, 9, 0, 0.0);
        lay.crates.push(c);
    }

    /// The prize hall: shelves of bears nobody won, and a gallery where the best was kept.
    fn fair_prizes(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        let top = g + 3.2;
        self.deck(-11.0, 11.0, 5.0, 9.8, g, top, 5.0, (-9.0, 9.0), &[-5.0, 0.0, 5.0]);
        self.stairs_z(-11.0, -9.0, 5.0, -1.0, g, top);
        self.stairs_z(9.0, 11.0, 5.0, -1.0, g, top);
        for (x, z) in [(-5.0, -4.0), (5.0, -4.0), (-3.4, 1.4), (3.4, 1.4)] {
            self.solid(Aabb::span(Vec3::new(x - 1.5, g, z - 0.5), Vec3::new(x + 1.5, g + 1.05, z + 0.5)), Paint::Coral);
            self.decor(Aabb::span(Vec3::new(x - 1.6, g + 1.05, z - 0.6), Vec3::new(x + 1.6, g + 1.1, z + 0.6)), Paint::Gold);
            // Bears: a body, a head, two ears.
            for k in 0..3 {
                let (c, fur) = (Vec3::new(x - 1.0 + k as f32, g + 1.1, z), [Paint::Walnut, Paint::Cream, Paint::Purple][(k + x.abs() as usize) % 3]);
                let shard = |w: &mut World, at: Vec3, s: f32| w.trim_part(crate::model::Shape::Shard, fur, c + at, Vec3::splat(s), glam::Quat::IDENTITY);
                shard(self, Vec3::Y * 0.2, 0.46);
                shard(self, Vec3::Y * 0.5, 0.36);
                shard(self, Vec3::new(-0.13, 0.66, 0.0), 0.14);
                shard(self, Vec3::new(0.13, 0.66, 0.0), 0.14);
            }
        }
        for (x, z, paint) in [(-7.0, -5.0, Paint::Glow), (7.0, -5.0, Paint::Glow), (0.0, 0.0, Paint::Red)] {
            self.hanging_light(Vec2::new(x, z), g + 7.0, paint);
        }
        Self::wall_buy(lay, Vec2::new(-13.8, -7.4), Vec2::X, gun::SNIPER, 1750, 10);
        Self::wall_buy(lay, Vec2::new(13.8, 1.6), Vec2::NEG_X, gun::MINIGUN, 2500, 10);
        let m = self.machine(lay, Vec2::new(4.2, -9.8), Vec2::Y, 10, perk_id::SPARE_SOCKET, 2.2);
        lay.perks.push(m);
        lay.forge = Some(self.machine_on(lay, Vec2::new(0.0, 9.8), Vec2::NEG_Y, 10, 0, 1.6, top));
        self.relay(lay, Vec2::new(5.5, 9.8), Vec2::NEG_Y, 10, top);
    }
}
