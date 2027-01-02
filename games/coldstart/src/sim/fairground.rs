//! The last fair, two streets south of home: a wheel that still turns, a range, a pitch, dice, a pond
//! with things in it, and fireworks. Nobody has switched it off.

use super::{
    chunk::{CarKind, CarSpot, Chunk, Job, Lamp, Station},
    game::{Emote, Game, News, Tell},
    make::{person, slots},
    tableaux::letters,
};
use crate::data::{bodies, cues::Cue};
use glam::{IVec2, Quat, Vec2, Vec3};
use oz_core::{model::{BlockModel, Paint}, rng::Rng};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Which chunk it is in, and where that begins.
pub const AT: IVec2 = IVec2::new(0, 2);
pub const CORNER: Vec3 = Vec3::new(0.0, 0.0, 128.0);
/// The middle of the big wheel, how far out its cabins hang, how many there are, and seconds for a turn.
pub const HUB: Vec3 = Vec3::new(18.0, 11.4, 145.0);
pub const ARM: f32 = 9.2;
pub const CABINS: usize = 8;
const TURN_SECONDS: f64 = 48.0;
/// Where one gets on and off.
const STEP_OFF: Vec3 = Vec3::new(18.0, 0.1, 149.0);
/// How low a cabin has to be to get out of it.
const LOW: f32 = 4.2;
/// Seconds up there after which one feels better.
const LIFTS: f32 = 20.0;
/// What a rocket costs.
pub const FIREWORK: u16 = 5;
/// Metres from which they are heard.
const FIREWORK_HEARD: f32 = 70.0;

/// How far round the wheel is.
pub fn turned(clock: f64) -> f32 {
    ((clock / TURN_SECONDS).fract() * std::f64::consts::TAU) as f32
}
/// Where a cabin hangs: the point it hangs from.
pub fn cabin(n: usize, clock: f64) -> Vec3 {
    let a = turned(clock) + n as f32 / CABINS as f32 * TAU;
    HUB + Vec3::new(a.sin(), -a.cos(), 0.0) * ARM
}
/// How far below that its floor is.
pub const FLOOR: f32 = 2.0;

impl Game {
    /// Takes the cabin that is lowest.
    pub(super) fn boards(&mut self) {
        let n = (0..CABINS).min_by(|a, b| cabin(*a, self.clock).y.total_cmp(&cabin(*b, self.clock).y)).unwrap_or(0);
        self.hero.rides = Some((n as u8, 0.0));
        self.hero.emote = None;
        self.cue(Cue::CarDoor);
        self.toast("HOLD ON TO YOUR HAT");
    }
    /// Sits in it, and says whether that was all there is to do this step.
    pub(super) fn rides_wheel(&mut self, wants_out: bool, dt: f32) -> bool {
        let Some((n, t)) = self.hero.rides else { return false };
        if n == super::finds::ROPE { return self.rides_rope(wants_out, dt) }
        let at = cabin(usize::from(n), self.clock);
        if (wants_out && at.y - FLOOR < LOW) || self.hero.down.is_some() || at.distance(self.hero.at) > 40.0 {
            self.hero.rides = None;
            self.hero.at = STEP_OFF + Vec3::X * f32::from(self.me) * 0.9;
            self.hero.vel = Vec3::ZERO;
            self.cue(Cue::CarDoor);
            return true;
        }
        if wants_out { self.toast("NOT FROM UP HERE") }
        if t < LIFTS && t + dt >= LIFTS { self.hero.life.cheer = self.hero.life.cheer.max(240.0); self.toast("FOR A MOMENT EVERYTHING IS FAR DOWN THERE"); self.cue(Cue::Good) }
        // Two abreast, looking the way the lights are.
        let side = if self.me.is_multiple_of(2) { -0.42 } else { 0.42 };
        self.hero.rides = Some((n, t + dt));
        self.hero.at = at + Vec3::new(side, 0.1 - FLOOR, 0.0);
        (self.hero.vel, self.hero.on_ground, self.hero.crouch, self.hero.run) = (Vec3::ZERO, true, false, false);
        true
    }
    /// How somebody up there holds themself.
    pub(super) fn ride_emote(&self) -> Option<Emote> {
        self.hero.rides.map(|r| Emote { what: super::game::RIDES, t: r.1, yaw: self.hero.yaw, met: false })
    }
    pub(super) fn lights_firework(&mut self, at: Vec3) {
        let Some(at) = self.station_at(at, Station::Firework) else { return };
        let up = at + Vec3::new(self.rng.range(-7.0, 7.0), self.rng.range(17.0, 25.0), self.rng.range(-7.0, 7.0));
        self.tell(Tell::Cue { cue: Cue::Lob, at });
        self.tell(Tell::Firework { at: up });
        self.heard(at, FIREWORK_HEARD);
    }
    /// Everybody close by feels better for it.
    pub(super) fn cheers(&mut self, at: Vec3, metres: f32, seconds: f32) {
        if self.hero.at.distance(at) < metres { self.hero.life.cheer = self.hero.life.cheer.max(seconds); self.news.push(News::CueAt(Cue::Cheer, at)) }
    }
}

const AMBER: [f32; 3] = [1.0, 0.64, 0.28];
const ICE: [f32; 3] = [0.5, 0.78, 1.0];
const PINK: [f32; 3] = [1.0, 0.36, 0.58];

fn b() -> BlockModel { BlockModel::new() }

/// A line of bulbs that hangs between two posts.
fn bulbs(c: &mut Chunk, from: Vec3, to: Vec3) {
    let many = (from.distance(to) / 1.1) as usize;
    let mut m = b();
    let at = |t: f32| (to - from) * t - Vec3::Y * (1.0 - (2.0 * t - 1.0).powi(2)) * 0.9;
    for i in 0..many {
        let (p, q) = (at(i as f32 / many as f32), at((i + 1) as f32 / many as f32));
        m = m.segment(Paint::Dark, p.into(), q.into(), 0.03);
        m = m.shard([Paint::Glow, Paint::Glow, Paint::Red, Paint::Glow, Paint::Aether][i % 5], [q.x, q.y - 0.09, q.z], [0.11, 0.15, 0.11]);
    }
    c.put(0, &m, from, 0.0);
}

/// A bulb under a shade at a place in the world, on so much of a wire. Its light is not with it.
pub(super) fn bulb(c: &mut Chunk, at: Vec3, wire: f32) {
    let m = b().cylinder(Paint::Dark, [0.0, 0.1 + wire / 2.0, 0.0], [0.03, wire, 0.03]).cone(Paint::Mustard, [0.0, 0.1, 0.0], [0.36, 0.16, 0.36]).cylinder(Paint::Glow, [0.0, 0.01, 0.0], [0.13, 0.06, 0.13]);
    c.put(0, &m, at - c.corner(), 0.0);
}

fn post(c: &mut Chunk, x: f32, z: f32, tall: f32) -> Vec3 {
    let w = c.corner();
    c.put(0, &b().cylinder(Paint::Carpet, [0.0, tall / 2.0, 0.0], [0.14, tall, 0.14]).cylinder(Paint::Cream, [0.0, tall * 0.3, 0.0], [0.15, 0.5, 0.15]).cylinder(Paint::Cream, [0.0, tall * 0.7, 0.0], [0.15, 0.5, 0.15]).shard(Paint::Glow, [0.0, tall + 0.1, 0.0], [0.24, 0.24, 0.24]), Vec3::new(x, 0.0, z), 0.0);
    c.solid(w + Vec3::new(x - 0.1, 0.0, z - 0.1), w + Vec3::new(x + 0.1, tall, z + 0.1), 0);
    Vec3::new(x, tall - 0.1, z)
}

/// A tent with stripes, open to one side.
fn booth(c: &mut Chunk, at: Vec3, yaw: f32, paint: Paint) {
    let mut m = b().cube(Paint::Oak, [0.0, 0.5, -0.9], [3.0, 1.0, 0.5]).cube(Paint::Cream, [0.0, 1.02, -0.9], [3.2, 0.06, 0.7]).cube(paint, [0.0, 1.3, 1.1], [3.0, 2.6, 0.08]);
    for x in [-1.5, 1.5] { m = m.cube(Paint::Wood, [x, 1.3, -1.1], [0.09, 2.6, 0.09]) }
    for i in 0..7 {
        let x = -1.5 + i as f32 * 0.5;
        let p = if i % 2 == 0 { paint } else { Paint::Cream };
        m = m.segment(p, [x, 2.5, -1.4], [x, 3.1, 1.2], 0.26).cube(p, [x, 2.36, -1.42], [0.5, 0.3, 0.05]);
    }
    c.put(0, &m, at, yaw);
    let p = c.corner() + at;
    // The counter and the cloth behind: between them somebody stands.
    let turn = Quat::from_rotation_y(yaw);
    for (z, deep, tall) in [(-0.9, 0.3, 1.05), (1.1, 0.06, 2.6)] { c.turned(p + turn * Vec3::new(0.0, 0.0, z), Vec2::new(1.55, deep), tall, yaw) }
}

/// Puts the whole fair up.
pub fn build(c: &mut Chunk, rng: &mut Rng) {
    c.name = Some("THE LAST FAIR".into());
    let w = c.corner();
    c.seen(0, Paint::Ochre, Vec3::new(8.6, -0.05, 8.6), Vec3::new(55.4, 0.03, 55.4));
    for _ in 0..46 {
        // Straw, tickets and paper cups.
        let (x, z, a) = (rng.range(9.5, 54.5), rng.range(9.5, 54.5), rng.range(0.0, 180.0));
        c.put(0, &b().cube(*rng.pick(&[Paint::Sand, Paint::Sand, Paint::Cream, Paint::Coral]).unwrap_or(&Paint::Sand), [0.0, 0.0, 0.0], [rng.range(0.1, 0.7), 0.012, rng.range(0.06, 0.24)]).rotated([0.0, a, 0.0]), Vec3::new(x, 0.04, z), 0.0);
    }

    // The way in, with its name over it, toward home.
    let mut arch = b().cube(Paint::Carpet, [-4.6, 2.7, 0.0], [0.5, 5.4, 0.5]).cube(Paint::Carpet, [4.6, 2.7, 0.0], [0.5, 5.4, 0.5]).cube(Paint::Navy, [0.0, 5.3, 0.0], [10.2, 1.5, 0.24]).cube(Paint::Gold, [0.0, 6.1, 0.0], [10.5, 0.14, 0.34]).cube(Paint::Gold, [0.0, 4.5, 0.0], [10.5, 0.14, 0.34]);
    for i in 0..19 { let x = -4.95 + i as f32 * 0.55; arch = arch.shard(if i % 2 == 0 { Paint::Glow } else { Paint::Red }, [x, 6.26, -0.1], [0.16, 0.16, 0.16]).shard(if i % 2 == 0 { Paint::Red } else { Paint::Glow }, [x, 4.36, -0.1], [0.16, 0.16, 0.16]) }
    for (z, yaw) in [(9.05, PI), (9.35, 0.0)] { c.put(0, &letters("THE LAST FAIR", Paint::Glow, 0.86, 0.12), Vec3::new(32.0, 5.3, z), yaw) }
    c.put(0, &arch, Vec3::new(32.0, 0.0, 9.2), 0.0);
    for x in [27.4, 36.6] { c.solid(w + Vec3::new(x - 0.25, 0.0, 8.95), w + Vec3::new(x + 0.25, 5.4, 9.45), 0) }
    c.lamps.push(Lamp { at: w + Vec3::new(32.0, 4.0, 8.2), rgb: AMBER, power: 1.0, reach: 15.0, flickers: false });

    // What the wheel stands on. The rest of it turns, and is drawn where it is.
    let hub = HUB - CORNER;
    for z in [-1.5, 1.5] {
        c.put(0, &b().segment(Paint::Iron, [-5.0, 0.0, z], [0.0, hub.y, z * 0.7], 0.34).segment(Paint::Iron, [5.0, 0.0, z], [0.0, hub.y, z * 0.7], 0.34).segment(Paint::Iron, [-2.6, hub.y * 0.48, z * 0.85], [2.6, hub.y * 0.48, z * 0.85], 0.16).cube(Paint::Concrete, [-5.0, 0.2, z], [1.2, 0.5, 0.8]).cube(Paint::Concrete, [5.0, 0.2, z], [1.2, 0.5, 0.8]), Vec3::new(hub.x, 0.0, hub.z), 0.0);
        for x in [-5.0, 5.0] { c.solid(w + Vec3::new(hub.x + x - 0.6, 0.0, hub.z + z - 0.4), w + Vec3::new(hub.x + x + 0.6, 2.2, hub.z + z + 0.4), 0) }
    }
    c.put(0, &b().cube(Paint::Planks, [0.0, 0.06, 0.0], [4.0, 0.12, 2.4]).cube(Paint::Red, [-1.7, 0.6, 0.5], [0.4, 1.2, 0.4]).cylinder(Paint::Glow, [-1.7, 1.26, 0.5], [0.22, 0.1, 0.22]).segment(Paint::Iron, [-1.7, 1.1, 0.5], [-1.3, 1.5, 0.5], 0.05), Vec3::new(hub.x, 0.0, hub.z + 3.4), 0.0);
    c.stations.push((Station::Ride, w + Vec3::new(hub.x - 1.7, 1.2, hub.z + 3.9)));
    c.lamps.push(Lamp { at: w + Vec3::new(hub.x, 4.0, hub.z + 4.6), rgb: PINK, power: 0.9, reach: 14.0, flickers: false });

    // The range: a counter, lanes, and a wall that has taken a lot.
    range(c, Vec3::new(45.0, 0.0, 27.4));

    // The pitch.
    super::ball::pitch(c);

    // Dice, under a tent.
    let dice = Vec3::new(13.6, 0.0, 29.0);
    dice_table(c, dice);
    booth(c, dice + Vec3::new(-2.6, 0.0, 0.0), FRAC_PI_2 * 3.0, Paint::Purple);
    person(c, rng, dice + Vec3::new(-2.75, 0.05, 0.0), -FRAC_PI_2, Job::Resident);
    if let Some(p) = c.people.last_mut() { p.name = "THE DEALER".into() }

    // The pond, where ducks used to be hooked.
    let pond = Vec3::new(15.5, 0.0, 41.5);
    let mut m = b();
    for i in 0..16 { let a = i as f32 / 16.0 * TAU; m = m.cube(if i % 2 == 0 { Paint::Red } else { Paint::Cream }, [a.cos() * 3.0, 0.32, a.sin() * 3.0], [0.3, 0.64, 1.22]).rotated([0.0, -a.to_degrees(), 0.0]) }
    m = m.cylinder(Paint::Petrol, [0.0, 0.42, 0.0], [5.8, 0.04, 5.8]).cylinder(Paint::Aether, [0.4, 0.445, -0.3], [1.6, 0.02, 1.6]);
    for (x, z) in [(-1.2, 0.8), (1.5, 1.1), (0.4, -1.7), (-1.6, -0.9)] { m = m.shard(Paint::Mustard, [x, 0.52, z], [0.34, 0.24, 0.26]).shard(Paint::Mustard, [x + 0.12, 0.7, z], [0.18, 0.18, 0.18]).cube(Paint::Coral, [x + 0.24, 0.68, z], [0.1, 0.04, 0.07]) }
    c.put(0, &m, pond, 0.0);
    c.solid(w + pond - Vec3::new(2.4, 0.0, 2.4), w + pond + Vec3::new(2.4, 0.62, 2.4), 0);
    crane(c, pond + Vec3::new(3.5, 0.0, 0.0), -FRAC_PI_2);
    c.lamps.push(Lamp { at: w + pond + Vec3::new(0.0, 1.7, 0.0), rgb: [0.3, 0.9, 0.85], power: 0.8, reach: 10.0, flickers: false });

    // Somebody still sells something hot.
    booth(c, Vec3::new(26.0, 0.0, 26.5), 0.0, Paint::Coral);
    person(c, rng, Vec3::new(26.0, 0.05, 26.8), 0.0, Job::Cook);
    if let Some(p) = c.people.last_mut() { p.name = "SUGAR ANNIE".into() }
    bulb(c, w + Vec3::new(26.0, 2.1, 25.35), 0.45);
    c.lamps.push(Lamp { at: w + Vec3::new(26.0, 2.05, 25.3), rgb: AMBER, power: 0.9, reach: 10.0, flickers: false });
    slots(c, Vec3::new(21.4, 0.0, 26.4), PI);

    // Rockets, on a cart, away from everything.
    c.put(0, &b().cube(Paint::Oak, [0.0, 0.6, 0.0], [1.7, 0.12, 0.9]).cylinder(Paint::Walnut, [-0.86, 0.45, 0.0], [0.08, 0.9, 0.9]).cylinder(Paint::Walnut, [0.86, 0.45, 0.0], [0.08, 0.9, 0.9]).cylinder(Paint::Red, [-0.5, 1.0, 0.0], [0.2, 0.7, 0.2]).cone(Paint::Gold, [-0.5, 1.45, 0.0], [0.26, 0.24, 0.26]).cylinder(Paint::Navy, [0.0, 1.05, 0.1], [0.2, 0.8, 0.2]).cone(Paint::Gold, [0.0, 1.56, 0.1], [0.26, 0.24, 0.26]).cylinder(Paint::Teal, [0.5, 0.95, -0.05], [0.2, 0.6, 0.2]).cone(Paint::Gold, [0.5, 1.36, -0.05], [0.26, 0.24, 0.26]), Vec3::new(24.5, 0.0, 52.4), 0.3);
    c.solid(w + Vec3::new(23.6, 0.0, 51.8), w + Vec3::new(25.4, 1.2, 53.0), 0);
    c.stations.push((Station::Firework, w + Vec3::new(24.5, 1.2, 52.4)));

    // A piano somebody tuned, and those who came for it.
    c.put(0, &b().cube(Paint::Planks, [0.0, 0.1, 0.0], [5.4, 0.2, 3.2]).cube(Paint::Walnut, [0.6, 0.85, 0.7], [1.5, 1.3, 0.6]).cube(Paint::Porcelain, [0.6, 0.95, 0.3], [1.3, 0.06, 0.24]).cube(Paint::Dark, [0.6, 0.99, 0.34], [1.2, 0.03, 0.1]).cube(Paint::Navy, [0.0, 1.9, 1.5], [5.4, 3.6, 0.1]).cube(Paint::Gold, [0.0, 3.7, 1.5], [5.6, 0.14, 0.16]), Vec3::new(13.0, 0.0, 51.6), 0.0);
    c.solid(w + Vec3::new(12.8, 0.0, 52.0), w + Vec3::new(14.4, 1.5, 52.7), 0);
    c.stations.push((Station::Piano, w + Vec3::new(13.6, 1.0, 51.9)));
    // Lamps along the edge of the stage.
    c.put(0, &b().cube(Paint::Gunmetal, [0.0, 0.24, 0.0], [3.2, 0.1, 0.16]).cube(Paint::Aether, [0.0, 0.3, 0.02], [3.0, 0.05, 0.1]), Vec3::new(12.2, 0.0, 50.15), 0.0);
    c.lamps.push(Lamp { at: w + Vec3::new(12.6, 1.3, 49.9), rgb: ICE, power: 0.9, reach: 11.0, flickers: false });
    for (x, z, yaw, sits) in [(11.0, 47.4, PI, true), (12.6, 47.0, PI, true), (15.4, 47.6, PI + 0.3, false)] {
        let who = bodies::person(rng.below(8) as u8, rng.below(7) as u32).still(&if sits { bodies::sits() } else { bodies::dances() });
        c.put(0, &who, Vec3::new(x, 0.05, z), yaw);
        if sits { c.put(0, &b().cube(Paint::Oak, [0.0, 0.42, 0.1], [0.5, 0.08, 0.5]).cube(Paint::Oak, [0.0, 0.2, 0.1], [0.1, 0.4, 0.1]), Vec3::new(x, 0.0, z), yaw) }
    }

    // The race begins at the corner of the street, and here is something to win it with.
    race_post(c, Vec3::new(9.6, 0.0, 10.2));
    speaker(c, Vec3::new(14.6, 0.0, 10.2));
    for (x, z, yaw) in [(24.0, 6.0, FRAC_PI_2), (20.6, 6.2, FRAC_PI_2)] { c.cars.push(CarSpot { at: w + Vec3::new(x, 0.04, z), yaw, kind: CarKind::Bike, state: 0.8 }) }

    // Lights from post to post, all the way round.
    let posts: Vec<Vec3> = [(24.6, 11.0), (24.6, 22.0), (34.0, 30.6), (22.0, 34.0), (22.0, 46.0), (28.0, 54.6)].into_iter().map(|(x, z)| post(c, x, z, 4.8)).collect();
    for p in posts.windows(2) { bulbs(c, p[0], p[1]) }
    bulbs(c, Vec3::new(27.6, 4.3, 9.6), posts[0]);
    for (x, z, rgb) in [(24.6, 16.0, AMBER), (28.0, 32.3, AMBER)] { c.lamps.push(Lamp { at: w + Vec3::new(x, 3.5, z), rgb, power: 0.8, reach: 13.0, flickers: false }) }
    for (x, z) in [(30.0, 20.0), (32.0, 33.0), (24.0, 40.0), (20.0, 32.0)] { let yaw = rng.range(0.0, TAU); person(c, rng, Vec3::new(x, 0.05, z), yaw, Job::Resident) }
}

/// A post one starts a race at: a flag, and lamps that count down.
pub fn race_post(c: &mut Chunk, at: Vec3) {
    let mut m = b().cylinder(Paint::Iron, [0.0, 1.6, 0.0], [0.12, 3.2, 0.12]).cube(Paint::Gunmetal, [0.0, 1.35, -0.12], [0.36, 0.9, 0.2]).cylinder(Paint::Concrete, [0.0, 0.12, 0.0], [0.8, 0.24, 0.8]);
    for (i, p) in [Paint::Red, Paint::Spark, Paint::Green].into_iter().enumerate() { m = m.cube(p, [0.0, 1.63 - i as f32 * 0.28, -0.235], [0.18, 0.18, 0.04]) }
    // The flag, black and white.
    for i in 0..6 { for j in 0..4 { m = m.cube(if (i + j) % 2 == 0 { Paint::Dark } else { Paint::Porcelain }, [0.18 + i as f32 * 0.2, 3.05 - j as f32 * 0.2, (i as f32 * 0.9).sin() * 0.06], [0.2, 0.2, 0.03]) } }
    c.put(0, &m, at, 0.0);
    let p = c.corner() + at;
    c.solid(p - Vec3::new(0.25, 0.0, 0.25), p + Vec3::new(0.25, 3.0, 0.25), 0);
    c.stations.push((Station::Race, p + Vec3::Y * 1.35));
    c.lamps.push(Lamp { at: p + Vec3::new(0.0, 1.9, -0.6), rgb: [0.45, 1.0, 0.5], power: 0.55, reach: 8.0, flickers: false });
}

/// A loudspeaker on a pole, with a button under it: what it asks for is in [`super::speaker`].
pub fn speaker(c: &mut Chunk, at: Vec3) {
    let mut m = b().cylinder(Paint::Iron, [0.0, 1.9, 0.0], [0.13, 3.8, 0.13]).cylinder(Paint::Concrete, [0.0, 0.11, 0.0], [0.9, 0.22, 0.9]).cube(Paint::Coral, [0.0, 1.25, -0.14], [0.42, 0.56, 0.2]).cylinder(Paint::Spark, [0.0, 1.27, -0.25], [0.2, 0.06, 0.2]).cube(Paint::Cream, [0.0, 1.66, -0.16], [0.72, 0.22, 0.06]);
    // Two horns, each looking its own way, and a small lamp that says it is awake.
    for (turn, paint) in [(25.0, Paint::Coral), (205.0, Paint::Mustard)] {
        let (s, k) = f32::to_radians(turn).sin_cos();
        for (from, to, r) in [(0.06, 0.26, 0.2), (0.26, 0.42, 0.34), (0.42, 0.58, 0.52), (0.58, 0.68, 0.7)] { m = m.segment(if r > 0.6 { Paint::Cream } else { paint }, [s * from, 3.45, k * from], [s * to, 3.45 + to * 0.05, k * to], r) }
    }
    m = m.shard(Paint::Red, [0.0, 3.95, 0.0], [0.16, 0.24, 0.16]);
    c.put(0, &m, at, 0.0);
    let p = c.corner() + at;
    c.solid(p - Vec3::new(0.25, 0.0, 0.25), p + Vec3::new(0.25, 3.6, 0.25), 0);
    c.stations.push((Station::Speaker, p + Vec3::Y * 1.27));
    c.lamps.push(Lamp { at: p + Vec3::new(0.0, 2.3, -0.8), rgb: [1.0, 0.55, 0.3], power: 0.6, reach: 9.0, flickers: false });
}

/// A place to shoot at things that do not mind. They stand north of the counter.
pub fn range(c: &mut Chunk, at: Vec3) {
    let w = c.corner();
    let mut m = b().cube(Paint::Oak, [0.0, 0.55, -1.0], [15.0, 1.1, 0.4]).cube(Paint::Walnut, [0.0, 1.13, -1.0], [15.2, 0.08, 0.7]);
    for x in [-7.5, 7.5] { m = m.cube(Paint::Wood, [x, 1.6, -0.6], [0.16, 3.2, 0.16]) }
    for i in 0..15 { let x = -7.0 + i as f32; let p = if i % 2 == 0 { Paint::Navy } else { Paint::Cream }; m = m.segment(p, [x, 3.0, -1.6], [x, 3.5, 0.6], 0.5).cube(p, [x, 2.86, -1.62], [1.0, 0.34, 0.06]) }
    // The beam it lies on, and a lamp on a pole at each side of the lanes.
    m = m.cube(Paint::Wood, [0.0, 3.16, -0.6], [15.2, 0.12, 0.12]);
    for s in [-1.0_f32, 1.0] { m = m.cube(Paint::Iron, [s * 7.7, 1.75, -12.0], [0.14, 3.5, 0.14]).cube(Paint::Iron, [s * 7.0, 3.44, -12.0], [1.5, 0.08, 0.08]).cube(Paint::Gunmetal, [s * 6.3, 3.36, -12.0], [0.5, 0.12, 0.3]).cube(Paint::Glow, [s * 6.3, 3.28, -12.0], [0.42, 0.05, 0.24]) }
    // Rails the targets run on, and the wall.
    for z in [-6.0, -9.0, -12.0, -14.6] { m = m.cube(Paint::Iron, [0.0, 0.05, z], [14.6, 0.1, 0.16]).cube(Paint::Burnt, [0.0, 0.2, z + 0.24], [14.6, 0.4, 0.06]) }
    m = m.cube(Paint::Brick, [0.0, 1.8, -17.2], [16.0, 3.6, 0.4]).cube(Paint::Glow, [0.0, 3.66, -16.95], [15.6, 0.06, 0.06]);
    for (i, x) in [-6.0_f32, -3.6, -1.0, 1.7, 4.2, 6.6].into_iter().enumerate() { m = m.shard(Paint::Dark, [x, 0.9 + (i % 3) as f32 * 0.6, -16.99], [0.3, 0.24, 0.05]) }
    c.put(0, &m, at, 0.0);
    let p = w + at;
    c.solid(p + Vec3::new(-7.5, 0.0, -1.3), p + Vec3::new(7.5, 1.12, -0.7), 0);
    c.solid(p + Vec3::new(-8.0, 0.0, -17.4), p + Vec3::new(8.0, 3.6, -17.0), 0);
    c.put(0, &b().cube(Paint::Carpet, [0.0, 0.05, 0.0], [0.24, 0.1, 0.24]).cylinder(Paint::Spark, [0.0, 0.12, 0.0], [0.13, 0.05, 0.13]), at + Vec3::new(0.0, 1.17, -1.0), 0.0);
    c.stations.push((Station::Range, p + Vec3::new(0.0, 1.3, -1.0)));
    bulb(c, p + Vec3::new(0.0, 2.5, -0.6), 0.55);
    c.lamps.push(Lamp { at: p + Vec3::new(0.0, 2.4, -0.55), rgb: AMBER, power: 0.45, reach: 9.0, flickers: false });
    c.lamps.push(Lamp { at: p + Vec3::new(-6.0, 3.1, -12.0), rgb: [1.0, 0.86, 0.66], power: 1.5, reach: 14.0, flickers: false });
    c.lamps.push(Lamp { at: p + Vec3::new(6.0, 3.1, -12.0), rgb: [1.0, 0.86, 0.66], power: 1.5, reach: 13.0, flickers: false });
}

/// A round table with green cloth and a lamp low over it.
pub fn dice_table(c: &mut Chunk, at: Vec3) {
    c.put(0, &b().cylinder(Paint::Walnut, [0.0, 0.4, 0.0], [0.3, 0.8, 0.3]).cylinder(Paint::Oak, [0.0, 0.82, 0.0], [1.6, 0.1, 1.6]).cylinder(Paint::Leaf, [0.0, 0.88, 0.0], [1.4, 0.03, 1.4]).cylinder(Paint::Gold, [0.62, 0.92, 0.2], [0.12, 0.06, 0.12]).cylinder(Paint::Gold, [0.5, 0.92, 0.38], [0.12, 0.05, 0.12]).cube(Paint::Porcelain, [-0.2, 0.93, 0.1], [0.08, 0.08, 0.08]).cube(Paint::Porcelain, [-0.05, 0.93, -0.12], [0.08, 0.08, 0.08]).cylinder(Paint::Dark, [0.0, 2.8, 0.0], [0.03, 1.2, 0.03]).cube(Paint::Iron, [0.0, 1.7, 1.05], [0.08, 3.4, 0.08]).cube(Paint::Iron, [0.0, 3.4, 0.5], [0.07, 0.07, 1.14]).cone(Paint::Purple, [0.0, 2.2, 0.0], [0.9, 0.36, 0.9]).cylinder(Paint::Glow, [0.0, 2.02, 0.0], [0.3, 0.05, 0.3]), at, 0.0);
    let p = c.corner() + at;
    c.solid(p - Vec3::new(0.7, 0.0, 0.7), p + Vec3::new(0.7, 0.9, 0.7), 0);
    c.stations.push((Station::Dice, p + Vec3::Y * 1.0));
    c.lamps.push(Lamp { at: p + Vec3::Y * 1.9, rgb: [1.0, 0.72, 0.42], power: 0.8, reach: 7.0, flickers: false });
}

/// Three legs, a rope and a magnet. It stands beside water, toward `yaw`.
pub fn crane(c: &mut Chunk, at: Vec3, yaw: f32) {
    let m = b().segment(Paint::Oak, [-0.6, 0.0, 0.4], [0.0, 1.9, -0.5], 0.09).segment(Paint::Oak, [0.6, 0.0, 0.4], [0.0, 1.9, -0.5], 0.09).segment(Paint::Oak, [0.0, 0.0, 0.9], [0.0, 1.9, -0.5], 0.09).cylinder(Paint::Iron, [0.0, 1.0, 0.36], [0.3, 0.26, 0.3]).segment(Paint::Sand, [0.0, 1.9, -0.5], [0.0, 1.0, 0.36], 0.03).segment(Paint::Sand, [0.0, 1.9, -0.5], [0.0, 1.05, -0.6], 0.03).cube(Paint::Coral, [0.0, 0.96, -0.6], [0.3, 0.2, 0.16]).cube(Paint::Metal, [-0.1, 0.82, -0.6], [0.09, 0.12, 0.16]).cube(Paint::Metal, [0.1, 0.82, -0.6], [0.09, 0.12, 0.16]);
    c.put(0, &m, at, yaw);
    let p = c.corner() + at;
    c.stations.push((Station::Magnet, p + Quat::from_rotation_y(yaw) * Vec3::new(0.0, 1.1, 0.0)));
}

/// A well with one of those over it.
pub fn well(c: &mut Chunk, at: Vec3) {
    let mut m = b().cylinder(Paint::Petrol, [0.0, 0.3, 0.0], [1.2, 0.04, 1.2]).cylinder(Paint::Aether, [0.1, 0.33, 0.1], [0.5, 0.02, 0.5]);
    for i in 0..10 { let a = i as f32 / 10.0 * TAU; m = m.cube(if i % 3 == 0 { Paint::Concrete } else { Paint::Rock }, [a.cos() * 0.75, 0.36, a.sin() * 0.75], [0.26, 0.74, 0.5]).rotated([0.0, -a.to_degrees(), 0.0]) }
    c.put(0, &m, at, 0.0);
    let p = c.corner() + at;
    c.solid(p - Vec3::new(0.75, 0.2, 0.75), p + Vec3::new(0.75, 0.74, 0.75), 0);
    crane(c, at + Vec3::new(0.0, 0.0, 1.35), 0.0);
    c.lamps.push(Lamp { at: p + Vec3::Y * 1.2, rgb: [0.3, 0.9, 0.8], power: 0.5, reach: 7.0, flickers: false });
}

/// A door into the ground with a wheel on either side, too far apart for one pair of arms.
pub fn vault(c: &mut Chunk, at: Vec3) {
    let w = c.corner() + at;
    let mut m = b().cube(Paint::Concrete, [0.0, 2.0, -1.6], [17.0, 4.0, 2.2]).cube(Paint::Slate, [0.0, 4.15, -1.6], [17.6, 0.34, 2.8]).cube(Paint::Dark, [0.0, 1.7, -0.48], [3.6, 3.4, 0.06]).cube(Paint::Leaf, [0.0, 4.36, -1.8], [14.0, 0.14, 2.0]);
    for i in 0..9 { m = m.cube(if i % 2 == 0 { Paint::Mustard } else { Paint::Dark }, [-2.2 + i as f32 * 0.55, 3.62, -0.44], [0.55, 0.22, 0.06]) }
    for x in [-6.4, 6.4] { m = m.cube(Paint::Gunmetal, [x, 1.2, -0.4], [1.2, 1.5, 0.24]).cube(Paint::Iron, [x, 0.2, -0.3], [1.4, 0.4, 0.5]).cube(Paint::Red, [x, 2.2, -0.42], [0.34, 0.14, 0.14]) }
    m = m.cube(Paint::Glow, [0.0, 3.93, -0.36], [1.6, 0.08, 0.14]);
    m = m.merged(&letters("TWO HANDS ARE NOT ENOUGH", Paint::Cream, 0.22, 0.03), [0.0, 3.2, -0.42]);
    c.put(0, &m, at, 0.0);
    c.solid(w + Vec3::new(-8.5, 0.0, -2.7), w + Vec3::new(8.5, 4.3, -0.5), 0);
    for x in [-6.4, 6.4] { c.stations.push((Station::Wheel, w + Vec3::new(x, 1.25, -0.1))) }
    c.lamps.push(Lamp { at: w + Vec3::new(0.0, 3.7, 0.7), rgb: [1.0, 0.72, 0.3], power: 0.9, reach: 13.0, flickers: true });
    for x in [-6.4, 6.4] { c.lamps.push(Lamp { at: w + Vec3::new(x, 2.4, 0.5), rgb: [1.0, 0.25, 0.14], power: 0.5, reach: 6.0, flickers: false }) }
}

