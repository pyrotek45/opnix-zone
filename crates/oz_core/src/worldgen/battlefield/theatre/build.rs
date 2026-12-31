//! Building what is planned: every place and house on a plot of its own, at its own angle, many
//! at a time; then the roads, the lava, the works of the front and what grows, on the open land
//! between.

use super::{settle::Form, *};
use crate::worldgen::shapes::Style as Paints;

/// Something built apart, to be set in once the map is done: where, how far turned.
pub(in crate::worldgen) struct Guest {
    plot: World,
    at: Vec2,
    yaw: f32,
    lift: f32,
}

/// How many can come in at one headquarters at once.
pub const STARTS: usize = 64;

/// What to build on one plot.
enum Job<'a> {
    Stand(&'a Stand),
    House(&'a House),
    Bridge(&'a Bridge),
}

impl World {
    /// Every place, house and bridge of the map, built apart (and at the same time).
    pub(in crate::worldgen) fn theatre_guests(&self) -> Vec<Guest> {
        let plan = plan_of(self.recipe.layout);
        let jobs: Vec<Job> = plan.stands.iter().map(Job::Stand).chain(plan.houses.iter().map(Job::House)).chain(plan.bridges.iter().map(Job::Bridge)).collect();
        let hands = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
        std::thread::scope(|scope| {
            let jobs = &jobs;
            let builders: Vec<_> = (0..hands).map(|h| scope.spawn(move || jobs.iter().enumerate().skip(h).step_by(hands).map(|(k, job)| (k, self.guest(k, job))).collect::<Vec<_>>())).collect();
            let mut all: Vec<(usize, Guest)> = builders.into_iter().flat_map(|b| b.join().expect("a builder")).collect();
            all.sort_by_key(|(k, _)| *k);
            all.into_iter().map(|(_, g)| g).collect()
        })
    }

    pub(in crate::worldgen) fn seat(&mut self, guest: Guest) {
        self.set_in(guest.plot, guest.at, guest.yaw, guest.lift);
    }

    fn guest(&self, k: usize, job: &Job) -> Guest {
        let seed = design(self.recipe.layout).map_or(0, |d| d.seed) ^ (k as u64 + 1).wrapping_mul(0x9e37_79b9);
        let mut rng = Rng::new(seed);
        match job {
            Job::Stand(s) => {
                let half = Vec2::new(s.board.from.x.abs(), s.board.from.y.abs()).max_element() + s.reach() + 24.0;
                // (Built round the fort's own height, whatever that is here.)
                let lift = if s.kind == Kind::Fort { s.level - FORT_TOP } else { 0.0 };
                let mut plot = self.plot_at(Layout::Battlefield, s.at - turned(s.board.from, s.yaw), s.yaw, half, seed, lift);
                plot.stand(&mut rng, s, self.recipe.layout);
                plot.finish_plot();
                Guest { plot, at: s.at - turned(s.board.from, s.yaw), yaw: s.yaw, lift }
            }
            Job::House(h) => {
                let mut plot = self.plot_at(Layout::Battlefield, h.level.at, h.level.yaw, h.level.half.max_element() + 9.0, h.seed, 0.0);
                plot.style = h.style.paints();
                plot.town_house(&mut rng, h);
                if h.style == Style::Overgrown {
                    plot.overgrow(&mut rng, h.level.half - 0.6, h.floors);
                }
                plot.finish_plot();
                Guest { plot, at: h.level.at, yaw: h.level.yaw, lift: 0.0 }
            }
            Job::Bridge(b) => {
                let way = b.b - b.a;
                let (at, yaw, half) = ((b.a + b.b) * 0.5, f32::atan2(-way.y, way.x), way.length() * 0.5);
                let lift = b.deck - DECK;
                let mut plot = self.plot_at(Layout::Battlefield, at, yaw, half + 9.0, seed, lift);
                if !self.recipe.layout.is_great() {
                    plot.walkers_bridge(half + 0.4, b.width, lift, self.recipe.layout.floor());
                    plot.areas.clear();
                    return Guest { plot, at, yaw, lift };
                }
                plot.war_bridge(Vec2::new(-half - 0.4, 0.0), Vec2::new(half + 0.4, 0.0), b.width);
                // (High over a gorge it stands on legs.)
                if lift > 2.0 {
                    let n = (half * 2.0 / 14.0).round().max(1.0) as usize;
                    for i in 1..n {
                        let x = mix(-half, half, i as f32 / n as f32);
                        for z in [-1.0, 1.0] {
                            let p = Vec2::new(x, z * b.width * 0.36);
                            let foot = plot.height(p.x, p.y) - 0.5;
                            plot.solid(Aabb::span(Vec3::new(p.x - 0.55, foot, p.y - 0.55), Vec3::new(p.x + 0.55, DECK - 0.4, p.y + 0.55)), Paint::Rock);
                        }
                    }
                }
                plot.areas.clear();
                Guest { plot, at, yaw, lift }
            }
        }
    }

    /// Builds one place on its board.
    fn stand(&mut self, rng: &mut Rng, s: &Stand, of: Layout) {
        let (floor, stone) = (of.floor(), of.stone());
        match s.kind {
            Kind::Headquarters(team) => self.great_headquarters(rng, if team == 0 { 1.0 } else { -1.0 }),
            Kind::Farm => self.war_farm(rng),
            Kind::Village => self.war_village(rng),
            Kind::Factory => self.war_factory(rng),
            Kind::Radio => self.radio_station(rng),
            Kind::Fort => self.old_fort(rng),
            Kind::Crash => self.crash_site(rng),
            Kind::Abbey => self.abbey(rng),
            Kind::FuelDepot => self.fuel_depot(rng, Vec2::ZERO),
            Kind::DesertFort => self.fort(rng, Vec2::ZERO),
            Kind::Lodge => self.mountain_lodge(rng),
            Kind::Derricks => self.derricks(rng),
            Kind::Mine => self.mine(rng),
            Kind::Square => self.town_square(rng),
            Kind::MotorPost => self.motor_post(s.post),
            Kind::Guns => self.gun_pit(s.board.from),
            Kind::Lookout => {
                let floors = 3 + rng.below(2) as u32;
                self.watchtower(rng, Vec2::ZERO, floors);
            }
            Kind::Lighthouse => self.lighthouse(Vec2::ZERO),
            Kind::Turbine => self.wind_turbine(rng, Vec2::ZERO),
            Kind::Camp(team) => self.camp(rng, team, floor),
            Kind::CliffHouses => self.cliff_houses(rng),
            Kind::Quay => self.quay(rng),
            Kind::StoneWorks => self.stone_works(rng),
            Kind::Monastery => self.monastery(rng),
            Kind::Station => self.station(rng),
            Kind::Temple => self.temple(rng),
            Kind::Mill => self.mill(rng),
            Kind::PowerWorks => self.power_works(rng),
            Kind::Colonnade => self.colonnade(rng, if stone == Paint::Rock { Paint::Marble } else { stone }),
            Kind::Pad => self.landing_ground(),
            Kind::Hotel => self.hotel(rng),
            Kind::Fair => self.fairground(rng),
            Kind::Flyover => self.flyover(rng),
            Kind::Towers => self.green_towers(rng),
            Kind::Observatory => self.observatory(rng),
            Kind::Ship => self.fallen_ship(rng),
            Kind::Crystals => self.crystal_garden(rng),
            Kind::Stilts => self.stilts(),
            Kind::KeepersHouse => self.keepers_house(rng),
        }
    }

    /// Everything one side starts with: headquarters, airfield, vehicle park and runway as on the
    /// Broken Coast, two motor yards more, and room for sixty-four to come in.
    fn great_headquarters(&mut self, rng: &mut Rng, s: f32) {
        self.headquarters(rng, s);
        self.airfield(rng, s);
        self.war_park(s, super::super::BASE_X);
        self.runway(s, super::super::BASE_X + 50.0);
        let x = -(super::super::BASE_X + 50.0) * s;
        self.ground_paint(x - 7.5, x + 7.5, -190.0, 190.0, Paint::Slate);
        let team = if s > 0.0 { 0 } else { 1 };
        let p = |x: f32, z: f32| Vec2::new(-x, z) * s;
        let yaw = if s > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        for z in [-128.0, 128.0f32] {
            let c = p(super::super::BASE_X - 2.0, z);
            self.areas.push(Area { lo: c - Vec2::new(20.0, 22.0), hi: c + Vec2::new(20.0, 22.0), kind: AreaKind::Base });
            self.ground_paint(c.x - 18.0, c.x + 18.0, c.y - 21.0, c.y + 21.0, Paint::Slate);
            let row = [(VehicleKind::Tank, -16.0), (VehicleKind::Tank, -8.0), (VehicleKind::Carrier, 0.0), (VehicleKind::Jeep, 7.5), (VehicleKind::Jeep, 14.5)];
            for (kind, along) in row {
                let q = p(super::super::BASE_X - 12.0, z + along);
                self.war.as_mut().expect("a battlefield").pads.push(VehiclePad { kind, at: q, yaw, team, post: None });
                self.ground_paint(q.x - 4.6, q.x + 4.6, q.y - 3.0, q.y + 3.0, Paint::Concrete);
            }
            // A shed for the mechanics, stores, and light to work by.
            let shed = p(super::super::BASE_X + 9.0, z - 8.0 * z.signum());
            self.warehouse(rng, shed, Vec2::new(6.5, 8.0), if s > 0.0 { 2 } else { 1 });
            self.container(rng, p(super::super::BASE_X + 9.0, z + 9.0 * z.signum()), true, 2);
            for along in [-20.0, 20.0] {
                self.floodlight(p(super::super::BASE_X - 19.0, z + along), 7.0);
            }
        }
        // More places to come in: wherever there is room round the tents and the hangars.
        let pads: Vec<Vec2> = self.war.iter().flat_map(|w| w.pads.iter().map(|q| q.at)).collect();
        let indoors: Vec<Aabb> = self.blocks.iter().filter(|b| b.solid && b.aabb.half.x > 2.0 && b.aabb.half.z > 2.0).map(|b| b.aabb).collect();
        let mut starts = std::mem::take(&mut self.team_spawns[usize::from(team)]);
        for i in 0..4000 {
            if starts.len() >= STARTS {
                break;
            }
            // (Row by row, outward from the middle.)
            let (row, k) = (i % 17, i / 17);
            let at = p(super::super::BASE_X - 20.0 + row as f32 * 2.6, (if k % 2 == 0 { 1.0 } else { -1.0 }) * (k / 2) as f32 * 2.8 + 1.4);
            let free = !self.occupied(at, 0.9) && pads.iter().all(|q| q.distance(at) > 7.0) && indoors.iter().all(|b| !b.touches(at.x, at.y, 1.0)) && starts.iter().all(|q| q.distance(at) > 2.2);
            if free {
                starts.push(at);
            }
        }
        self.team_spawns[usize::from(team)] = starts;
    }

    /// Three vehicles for whoever holds the objective next to it.
    fn motor_post(&mut self, post: Option<u8>) {
        self.ground_worn(Vec2::ZERO, Vec2::new(15.0, 7.6), Paint::Slate);
        let n = post.unwrap_or(0);
        let big = [VehicleKind::Tank, VehicleKind::Carrier, VehicleKind::Tank, VehicleKind::Scout][n as usize % 4];
        for (kind, x) in [(VehicleKind::Jeep, -9.5), (big, 0.0), (if n.is_multiple_of(2) { VehicleKind::Jeep } else { VehicleKind::Carrier }, 9.5)] {
            self.ground_paint(x - 3.6, x + 3.6, -4.8, 4.8, Paint::Concrete);
            self.war.as_mut().expect("a battlefield").pads.push(VehiclePad { kind, at: Vec2::new(x, 0.0), yaw: 0.0, team: 0, post });
        }
        for x in [-4.8, 4.8] {
            self.sandbag_wall(Vec2::new(x, 0.0), Vec2::new(x, 5.0));
        }
        self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(Vec2::new(-12.6, 6.6)), turned: false, yaw: 0.0 });
        self.floodlight(Vec2::new(13.6, 6.8), 6.5);
        let foot = self.at(Vec2::new(-13.6, -6.4));
        self.pole(foot, 5.0, Paint::Metal);
        self.flags.push(foot + Vec3::Y * 5.0);
        self.areas.push(Area { lo: Vec2::new(-14.0, -8.0), hi: Vec2::new(14.0, 8.0), kind: AreaKind::Base });
    }

    /// The square in the middle of a town: a fountain with the flag beside it, stalls and benches.
    fn town_square(&mut self, rng: &mut Rng) {
        self.ground_worn(Vec2::ZERO, Vec2::splat(15.5), Paint::Cobble);
        self.plaza_at(rng, Vec2::new(7.0, 7.0));
        for (x, z, face) in [(-9.0, 9.5, Vec2::NEG_Y), (-5.0, 9.5, Vec2::NEG_Y), (-10.0, -9.0, Vec2::X), (9.5, -8.0, Vec2::NEG_X)] {
            self.market_stall(Vec2::new(x, z), face, rng);
        }
        for (x, z, turned) in [(-3.0, -12.0, false), (4.0, -12.0, false), (12.5, 1.0, true)] {
            self.clutter.push(Clutter { kind: ClutterKind::Bench, pos: self.at(Vec2::new(x, z)), turned, yaw: 0.0 });
        }
        self.sandbags(Vec2::new(-4.0, -4.0), Vec2::new(1.6, 1.4), 2);
        self.areas.push(Area { lo: Vec2::splat(-15.0), hi: Vec2::splat(15.0), kind: AreaKind::Plaza });
    }

    /// A lodge under the peaks, cabins round it, and firewood to hide behind.
    fn mountain_lodge(&mut self, rng: &mut Rng) {
        self.lodge(rng, Vec2::new(0.0, 12.0));
        self.cabin(rng, Vec2::new(-17.5, 4.0), 0);
        self.cabin(rng, Vec2::new(17.5, 4.0), 0);
        self.cabin(rng, Vec2::new(-14.0, -18.5), 3);
        for (x, z) in [(9.0, -17.0), (15.0, -18.5), (-6.0, -2.0), (6.5, -3.5)] {
            self.boxed(Vec2::new(x, z), Vec2::new(1.8, 0.6), COVER_HEIGHT, Paint::Wood);
        }
        self.wreck_fire(Vec2::new(4.0, -7.5));
        self.floodlight(Vec2::new(-22.0, -15.0), 6.0);
    }

    /// An oil field: derricks over their wells, pumps nodding between them, pipes to a tank.
    fn derricks(&mut self, rng: &mut Rng) {
        for (x, z) in [(-22.0, -15.0), (4.0, -17.0), (-8.0, 15.0), (23.0, 14.0)] {
            self.derrick(Vec2::new(x, z), rng.range(19.0, 26.0));
        }
        for (x, z) in [(-10.0, -12.0), (-24.0, 12.0), (8.0, 14.0)] {
            self.pump_jack(Vec2::new(x, z), rng.range(-0.35, 0.35));
        }
        let c = Vec2::new(25.0, -15.0);
        let g = self.lowest(c, Vec2::splat(5.0)) - 0.2;
        self.round_core(c, 5.0, g, g + 7.0, Paint::Rust);
        self.lathe(c, &[(5.05, g), (5.05, g + 7.0), (2.6, g + 7.8), (0.0, g + 8.0)], Paint::Rust, 22);
        self.hoops(c, 5.05, g + 1.6, g + 6.6, 1.8, Paint::Iron);
        for z in [-7.0, 8.0] {
            let y = self.height(0.0, z) + 0.6;
            self.trim_bar(Vec3::new(-28.0, y, z), Vec3::new(28.0, y, z), 0.3, Paint::Iron);
            for k in 0..8 {
                let x = -26.0 + k as f32 * 7.4;
                self.solid(Aabb::span(Vec3::new(x - 0.3, y - 1.0, z - 0.35), Vec3::new(x + 0.3, y - 0.12, z + 0.35)), Paint::Concrete);
            }
        }
        self.building_plan(rng, Vec2::new(-32.0, -2.0 - 12.0), Vec2::new(3.6, 3.2), 1, &Plan { walls: Some(Paint::Steel), roof: Roof::Flat, furnish: Furnish::Plain, ..Plan::default() });
        for i in 0..7 {
            let p = Vec2::new(rng.range(12.0, 18.0), rng.range(-10.0, -5.0));
            if !self.occupied(p, 0.6) {
                self.clutter.push(Clutter { kind: ClutterKind::Barrel, pos: self.at(p), turned: i % 2 == 0, yaw: 0.0 });
            }
        }
        self.sandbags(Vec2::new(-3.0, 6.0), Vec2::new(1.6, 1.4), 1);
        self.sandbags(Vec2::new(5.0, -6.0), Vec2::new(1.6, 1.4), 2);
    }

    /// A derrick: a tapering tower of steel over a wellhead, a red lamp on top.
    fn derrick(&mut self, c: Vec2, tall: f32) {
        let g = self.at(c);
        let foot = |k: usize| Vec2::new([-1.0, 1.0, 1.0, -1.0][k], [-1.0, -1.0, 1.0, 1.0][k]);
        let leg = |k: usize, y: f32| {
            let r = mix(3.0, 0.7, y / tall);
            g + Vec3::new(foot(k).x * r, y, foot(k).y * r)
        };
        let n = (tall / 3.4).round() as usize;
        for k in 0..4 {
            let q = c + foot(k) * 3.0;
            self.boxed(q, Vec2::splat(0.45), 0.8, Paint::Concrete);
            self.trim_bar(leg(k, 0.0), leg(k, tall), 0.24, Paint::Rust);
            for i in 0..n {
                let (a, b) = (i as f32 / n as f32 * tall, (i + 1) as f32 / n as f32 * tall);
                self.trim_bar(leg(k, a), leg((k + 1) % 4, b), 0.09, Paint::Iron);
                self.trim_bar(leg(k, b), leg((k + 1) % 4, b), 0.11, Paint::Iron);
            }
        }
        self.solid(Aabb::span(g + Vec3::new(-1.1, -0.2, -1.1), g + Vec3::new(1.1, 1.3, 1.1)), Paint::Iron);
        self.trim_bar(g + Vec3::Y * 1.2, g + Vec3::Y * (tall - 1.0), 0.2, Paint::Steel);
        self.trim_at(g + Vec3::Y * tall, Vec3::new(1.0, 0.3, 1.0), Paint::Dark);
        self.trim_at(g + Vec3::Y * (tall + 0.6), Vec3::splat(0.18), Paint::Red);
        self.lights.push(MapLight { at: g + Vec3::Y * 4.0, paint: Paint::Glow, intensity: 60_000.0, range: 14.0, dusk: true, ..Default::default() });
    }

    /// A pump: a beam on a trestle, horse's head at one end, weights at the other.
    fn pump_jack(&mut self, c: Vec2, tilt: f32) {
        let g = self.at(c);
        self.solid(Aabb::span(g + Vec3::new(-3.4, -0.3, -0.9), g + Vec3::new(3.2, 0.35, 0.9)), Paint::Concrete);
        self.solid(Aabb::span(g + Vec3::new(1.4, 0.35, -0.7), g + Vec3::new(3.0, 1.5, 0.7)), Paint::Iron);
        let top = g + Vec3::Y * 4.2;
        for (x, z) in [(-1.0, -0.7), (1.0, -0.7), (-1.0, 0.7), (1.0, 0.7)] {
            self.trim_bar(g + Vec3::new(x, 0.3, z), top + Vec3::new(0.0, 0.0, z * 0.25), 0.2, Paint::Mustard);
        }
        let turn = Quat::from_rotation_z(tilt);
        self.trim_bar(top + turn * Vec3::X * -3.6, top + turn * Vec3::X * 3.0, 0.34, Paint::Mustard);
        self.trim_part(Shape::Cube, Paint::Mustard, top + turn * Vec3::new(-3.7, -0.35, 0.0), Vec3::new(0.7, 1.7, 0.4), turn);
        self.trim_part(Shape::Cube, Paint::Iron, top + turn * Vec3::new(2.8, -0.5, 0.0), Vec3::new(1.0, 1.1, 0.8), turn);
        self.trim_rod(top + turn * Vec3::new(-4.0, -1.1, 0.0), g + Vec3::new(-4.0, 0.0, 0.0), 0.05, Paint::Steel);
    }

    /// A mine: headframe and winding house, a crusher fed by a sloping belt, heaps, wagons.
    fn mine(&mut self, rng: &mut Rng) {
        self.ground_paint(-28.0, 28.0, -12.0, 12.0, Paint::Concrete);
        self.warehouse(rng, Vec2::new(-19.0, 16.0), Vec2::new(9.0, 6.5), 0);
        self.building_plan(rng, Vec2::new(20.0, 17.0), Vec2::new(6.4, 5.4), 3, &Plan { walls: Some(Paint::Brick), trim: Some(Paint::Steel), roof: Roof::Flat, furnish: Furnish::Plain, ..Plan::default() });
        self.building_plan(rng, Vec2::new(-22.0, -17.0), Vec2::new(5.2, 4.2), 2, &Plan { walls: Some(Paint::Steel), roof: Roof::Flat, furnish: Furnish::Plain, ..Plan::default() });
        // The headframe, with its wheels.
        let c = Vec2::new(2.0, 16.0);
        self.derrick(c, 21.0);
        let top = self.at(c) + Vec3::Y * 19.5;
        for z in [-0.8, 0.8] {
            self.trim_part(Shape::Cylinder, Paint::Iron, top + Vec3::new(0.0, 0.0, z), Vec3::new(3.4, 0.2, 3.4), Quat::from_rotation_x(FRAC_PI_2));
        }
        self.trim_bar(top, self.at(Vec2::new(16.0, 16.0)) + Vec3::Y * 8.0, 0.12, Paint::Dark);
        // The belt up to the crusher.
        let crusher = Vec2::new(22.0, -16.5);
        let g = self.at(crusher);
        for (x, z) in [(-2.4, -2.4), (2.4, -2.4), (-2.4, 2.4), (2.4, 2.4)] {
            self.solid(Aabb::span(g + Vec3::new(x - 0.35, -0.4, z - 0.35), g + Vec3::new(x + 0.35, 5.2, z + 0.35)), Paint::Iron);
        }
        self.solid(Aabb::span(g + Vec3::new(-3.0, 5.2, -3.0), g + Vec3::new(3.0, 9.2, 3.0)), Paint::Rust);
        self.trim_bar(self.at(Vec2::new(4.0, -18.0)) + Vec3::Y * 0.8, g + Vec3::new(-2.5, 8.6, 0.0), 1.0, Paint::Dark);
        for (x, z, r) in [(-6.0, -20.0, 4.2), (4.0, -22.0, 3.4), (-11.0, -22.0, 2.8)] {
            let p = Vec2::new(x, z);
            let g = self.at(p).y;
            self.round_core(p, r * 0.72, g - 0.4, g + r * 0.42, Paint::Rock);
            self.lathe(p, &[(r, g - 0.2), (r * 0.62, g + r * 0.38), (0.0, g + r * 0.72)], Paint::Rock, 11);
        }
        self.wagon(Vec2::new(-14.0, 6.5), Paint::Rust, true);
        self.wagon(Vec2::new(-4.2, 6.5), Paint::Iron, true);
        self.container(rng, Vec2::new(12.0, -7.5), true, 1);
        for x in [-26.0, 26.0] {
            self.floodlight(Vec2::new(x, -11.0), 7.0);
        }
    }

    /// One house of a town, its front to the south of the board.
    fn town_house(&mut self, rng: &mut Rng, h: &House) {
        let half = h.level.half - 0.6;
        let c = Vec2::ZERO;
        match h.form {
            Form::House => {
                self.house(rng, c, half, h.floors, 0);
            }
            Form::Winged => {
                let east = rng.chance(0.5);
                self.l_house(rng, Vec2::new(if east { -1.4 } else { 1.4 }, 0.0), half - Vec2::new(0.8, 0.0), h.floors, 0, east);
            }
            Form::Cabin => self.cabin(rng, c, 0),
            Form::Hut => self.hut(rng, c, half, h.floors, Some(0)),
            Form::Shack => self.shack(rng, c),
            Form::Block => {
                let mut plan = Plan { roof: Roof::Flat, random_doors: true, ..Plan::default() };
                plan.doors[0] = Some((rng.range(-0.3, 0.3) * half.x, DOOR_WIDTH));
                self.building_plan(rng, c, half, h.floors, &plan);
            }
            Form::Tower => self.skyscraper(rng, c),
            Form::Warehouse => self.warehouse(rng, c, half, 0),
            Form::Garage => self.garage(rng, c, 0),
            Form::Ruin => {
                let paint = *rng.pick(&self.style.walls).unwrap_or(&Paint::Brick);
                let tall = rng.range(3.4, 5.6);
                self.ruin(rng, c, half, tall, paint);
            }
        }
    }

    /// Draws the open country in bigger squares wherever that changes next to nothing.
    pub(in crate::worldgen) fn ease_country(&mut self) {
        let g = ground(self.recipe.layout);
        self.simplify(4.0, |p| {
            let inside = (g.shore)(p);
            if inside < -30.0 {
                return 8;
            }
            let worked = g.levels.outside(p) < 5.0
                || g.lane(p).is_some_and(|(d, _, w)| d < w * 0.5 + 8.0)
                || g.trench(p) < 9.0
                || (g.plot)(p).is_some_and(|plot| plot.edge < 4.0)
                || g.craters(p).any(|c| c.at.distance(p) < c.r * 1.5 + 3.0)
                || (g.lava)(p).0 < 16.0
                || (g.river)(p) < 20.0;
            if worked { 1 } else if inside < 20.0 { 2 } else { 4 }
        });
    }

    /// The open country between: roads, lava, the front's works and what grows.
    pub(in crate::worldgen) fn theatre(&mut self, rng: &mut Rng) {
        let layout = self.recipe.layout;
        let Some(d) = design(layout) else { return };
        let (g, plan) = (ground(layout), plan_of(layout));
        self.pave_lanes();
        let points: Vec<(&'static str, Vec2)> = plan.stands.iter().filter(|s| !s.name.is_empty()).map(|s| (s.name, s.flag())).collect();
        if let Some(pad) = plan.stands.iter().rev().find(|s| s.kind == Kind::Pad) {
            // (Only one side starts from a camp here; whoever else there is starts at the last pad.)
            self.team_spawns[1] = (0..places::COMERS).map(|k| pad.at + Vec2::from_angle(k as f32 * TAU / places::COMERS as f32) * 5.0).collect();
        }
        self.areas.extend(points.iter().map(|(_, p)| Area { lo: *p - Vec2::splat(6.0), hi: *p + Vec2::splat(6.0), kind: AreaKind::Plaza }));
        self.war = Some(Box::new(WarLayout { points, pads: Vec::new(), bridges: plan.bridges.clone() }));
        self.spawn = plan.stands.iter().find(|s| s.kind == Kind::Headquarters(0)).map_or(Vec2::ZERO, |s| s.at);
        let hq = [0u8, 1].map(|t| plan.stands.iter().find(|s| s.kind == Kind::Headquarters(t)).map_or(Vec2::ZERO, |s| s.at));
        for line in &g.trenches {
            // (Its bags are on the side of whoever it was dug against.)
            let middle = line[line.len() / 2];
            let toward = if middle.distance(hq[0]) < middle.distance(hq[1]) { hq[1] } else { hq[0] };
            let s = (toward.x - middle.x).signum();
            self.dress_trenches(rng, std::slice::from_ref(line), s, |_| (true, line.len() > 6));
        }
        for m in d.melts {
            self.pour(m);
        }
        self.street_things(rng);
        self.open_country(rng, d);
        self.dress_shore(rng);
    }

    /// Whether nothing is planned or dug within `margin` of a spot on dry land.
    pub(super) fn untouched(&self, g: &Ground, p: Vec2, margin: f32) -> bool {
        (g.shore)(p) > 9.0 + margin && (g.river)(p) > 6.0 + margin && (g.lava)(p).0 > 8.0 + margin && g.levels.outside(p) > margin + 0.8 && g.lane(p).is_none_or(|(d, _, w)| d > w * 0.5 + margin + 0.8) && g.trench(p) > 3.4 + margin
            && g.bridges.iter().all(|b| segment(p, b.a, b.b) > b.width * 0.5 + margin + 2.0)
    }

    /// The face of a stream of lava, glowing, and the light it throws.
    fn pour(&mut self, stream: &Stream) {
        let g = ground(self.recipe.layout);
        let line = if stream.line.len() > 1 {
            coast::curve(&stream.line.iter().map(|p| (p.0, p.1)).collect::<Vec<_>>(), 1.0, 6)
        } else {
            vec![Vec2::new(stream.line[0].0, stream.line[0].1)]
        };
        let small = !self.recipe.layout.is_great();
        // (A patch of its face, how far it is from light to light, and how much they give.)
        let (patch, apart, intensity, range) = if small { (1.2, 24.0, 260_000.0, 26.0) } else { (6.0, 64.0, 900_000.0, 60.0) };
        let reach = stream.half + patch * 1.5;
        let (lo, hi) = line.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let (lo, hi) = (((lo - reach) / patch).floor(), ((hi + reach) / patch).ceil());
        let at = |x: i32, z: i32| {
            let p = Vec2::new(x as f32, z as f32) * patch;
            Vec3::new(p.x, (g.lava)(p).1, p.y)
        };
        let mut last = Vec2::INFINITY;
        for z in lo.y as i32..hi.y as i32 {
            for x in lo.x as i32..hi.x as i32 {
                let middle = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * patch;
                if !line.iter().any(|q| q.distance(middle) < reach + 5.0 * patch) || (g.lava)(middle).0 > patch * 0.9 || (g.shore)(middle) < -patch {
                    continue;
                }
                let (a, b, c, e) = (at(x, z), at(x + 1, z), at(x, z + 1), at(x + 1, z + 1));
                // Crust drifts on it: darker plates, brighter seams.
                for (k, t) in [[a, c, b], [b, c, e]].into_iter().enumerate() {
                    // (Seams wander between the plates, wider where it is deep and runs fast.)
                    let grain = 0.22 / patch;
                    let seam = noise::fbm(0x4ea7, (middle.x + k as f32 * 0.4) * grain, middle.y * grain, 2).abs();
                    let fast = (-(g.lava)(middle).0 / stream.half).clamp(0.0, 1.0);
                    let paint = if seam < 0.02 + 0.05 * fast { Paint::Glow } else if seam < 0.10 + 0.16 * fast { Paint::Ember } else { Paint::Basalt };
                    self.paving.push((paint, t));
                }
                if middle.distance(last) > apart && (g.lava)(middle).0 < -2.0 {
                    last = middle;
                    self.lights.push(MapLight { at: at(x, z) + Vec3::Y * if small { 2.6 } else { 7.0 }, paint: Paint::Ember, intensity, range, flicker: crate::lighting::Flicker::Fire, ..Default::default() });
                }
            }
        }
    }

    /// Lamps, cars and litter along the streets of the towns.
    fn street_things(&mut self, rng: &mut Rng) {
        let (g, plan) = (ground(self.recipe.layout), plan_of(self.recipe.layout));
        let Some(d) = design(self.recipe.layout) else { return };
        let towns: Vec<(Vec2, f32, Style)> = d.towns.iter().filter_map(|t| plan.stands.iter().find(|s| s.key == t.key).map(|s| (s.at, t.reach, t.style))).collect();
        for lane in &g.lanes {
            let mut along = rng.range(4.0, 12.0);
            for w in lane.line.windows(2) {
                along -= w[0].distance(w[1]);
                let Some((_, _, style)) = towns.iter().find(|t| t.0.distance(w[0]) < t.1).filter(|_| along < 0.0) else { continue };
                along = rng.range(9.0, 17.0);
                let way = (w[1] - w[0]).normalize_or(Vec2::X);
                let side = way.perp() * if rng.chance(0.5) { 1.0 } else { -1.0 };
                let edge = w[0] + side * (lane.width * 0.5 + 0.9);
                let r = rng.unit();
                // (Clear of the houses, and of the other streets.)
                let clear = |p: Vec2, r: f32| g.levels.outside(p) > r && g.lane(p).is_none_or(|(d, _, w)| d > w * 0.5 + 0.3);
                if r < 0.45 && clear(edge, 0.5) {
                    self.props.push(Prop { kind: PropKind::Lamp, pos: self.at(edge), yaw: 0.0, scale: 1.0 });
                } else if r < 0.62 && *style != Style::Alpine {
                    let p = w[0] + side * (lane.width * 0.5 - 1.2);
                    if g.levels.outside(p) > 1.6 && !self.clutter.iter().any(|c| Vec2::new(c.pos.x, c.pos.z).distance(p) < 5.0) && (self.height(p.x + way.x * 2.0, p.y + way.y * 2.0) - self.height(p.x - way.x * 2.0, p.y - way.y * 2.0)).abs() < 0.45 {
                        let yaw = f32::atan2(-way.x, -way.y) + rng.range(-0.07, 0.07);
                        self.clutter.push(Clutter { kind: ClutterKind::Car, pos: self.at(p), turned: false, yaw });
                    }
                } else if clear(edge, 1.1) && !self.occupied(edge, 0.7) && !self.clutter.iter().any(|c| Vec2::new(c.pos.x, c.pos.z).distance(edge) < 3.0) {
                    let kind = *rng.pick(&[ClutterKind::Bin, ClutterKind::Barrel, ClutterKind::Crates, ClutterKind::Bench, ClutterKind::Bin]).unwrap_or(&ClutterKind::Bin);
                    self.clutter.push(Clutter { kind, pos: self.at(edge), turned: false, yaw: f32::atan2(side.x, side.y) });
                }
            }
        }
    }

    /// Woods, scrub, rocks, wrecks and grass, wherever nothing else is.
    fn open_country(&mut self, rng: &mut Rng, d: &'static Design) {
        let g = ground(self.recipe.layout);
        let plan = plan_of(self.recipe.layout);
        let far = d.scale.half_extent * 0.93;
        let any = |rng: &mut Rng| Vec2::new(rng.range(-far, far), rng.range(-far, far));
        // What stands already, by squares, so nothing stands in anything else.
        let mut stand = wild::Taken::new();
        let key = |p: Vec2| ((p.x / 8.0).floor() as i32, (p.y / 8.0).floor() as i32);
        let crowded = |stand: &wild::Taken, p: Vec2, r: f32| {
            let k = key(p);
            (-1..=1).any(|z| (-1..=1).any(|x| stand.get(&(k.0 + x, k.1 + z)).is_some_and(|all| all.iter().any(|(q, s)| q.distance(p) < r + s))))
        };
        for c in &self.clutter {
            let p = Vec2::new(c.pos.x, c.pos.z);
            stand.entry(key(p)).or_default().push((p, 2.0));
        }
        let up = |w: &World, p: Vec2| {
            let e = 2.0;
            Vec3::new(w.height(p.x - e, p.y) - w.height(p.x + e, p.y), 2.0 * e, w.height(p.x, p.y - e) - w.height(p.x, p.y + e)).normalize().y
        };
        // Wrecks and tank traps round the objectives.
        let points: Vec<Vec2> = plan.stands.iter().filter(|s| !s.name.is_empty()).map(|s| s.at).collect();
        for p in points.iter().filter(|_| d.scale.battle) {
            for k in 0..14 {
                let q = *p + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(45.0, 190.0);
                if !self.untouched(g, q, 3.6) || up(self, q) < 0.93 || crowded(&stand, q, 4.0) {
                    continue;
                }
                stand.entry(key(q)).or_default().push((q, 3.6));
                if k < 4 {
                    self.dead_tank(q, rng.range(0.0, TAU), k == 0);
                } else {
                    self.hedgehog(q, rng.range(0.0, TAU));
                }
            }
        }
        for _ in 0..d.green.rocks * 3 {
            let p = any(rng);
            let size = rng.range(1.5, 4.4);
            if !(d.open)(p) && self.untouched(g, p, size + 1.0) && up(self, p) > 0.8 && !crowded(&stand, p, size) {
                stand.entry(key(p)).or_default().push((p, size));
                self.outcrop(rng, p, size);
            }
        }
        self.grow(d, &stand);
        self.wayside(rng, d);
    }
}

impl Style {
    pub fn paints(self) -> Paints {
        let (walls, roofs, gable, hip) = match self {
            Style::Alpine => (vec![Paint::Logs, Paint::Logs, Paint::Oak, Paint::Cobble], vec![Paint::Frost, Paint::Frost, Paint::Slate], 0.8, 0.2),
            Style::Adobe => (vec![Paint::Adobe, Paint::Adobe, Paint::Sandstone, Paint::Bone], vec![Paint::Rust], 0.0, 0.0),
            Style::Miners => (vec![Paint::Rust, Paint::Iron, Paint::Steel, Paint::Brick], vec![Paint::Dark, Paint::Rust], 0.4, 0.0),
            Style::Tropic => (vec![Paint::Bamboo, Paint::Cream, Paint::Teal, Paint::Coral, Paint::Bamboo], vec![Paint::Thatch, Paint::Thatch, Paint::Teal], 0.5, 0.5),
            Style::City => (vec![Paint::Brick, Paint::Concrete, Paint::Cream, Paint::Slate, Paint::Sandstone], vec![Paint::Slate, Paint::Dark], 0.4, 0.3),
            Style::Overgrown => (vec![Paint::Concrete, Paint::Concrete, Paint::Brick, Paint::Bone, Paint::Moss], vec![Paint::Moss, Paint::Slate, Paint::Rust], 0.3, 0.2),
            Style::Hill => (vec![Paint::Cream, Paint::Sandstone, Paint::Cobble, Paint::Bone], vec![Paint::Rust, Paint::Coral, Paint::Rust], 0.6, 0.4),
        };
        Paints { walls, roofs, gable, hip }
    }
}
