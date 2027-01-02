//! The 9:40: two tracks side by side on every line, one for going south and one for going north, and trains on them
//! that stop wherever there is a halt. One walks in through an open door, sits down, climbs about on the roof, and
//! jumps off whenever one dares. Where a train is comes from the clock alone, so it is the same for everybody.

use super::{
    body::xz,
    chunk::{Chunk, Lamp, Station},
    game::{Game, News},
    world::{CHUNK, RAILS, RAIL_AT, World, chunk_of, chunk_seed},
};
use crate::data::{cues::Cue, names};
use glam::{IVec2, Vec2, Vec3};
use oz_core::{model::{BlockModel, Paint}, rng::Rng};
use std::f32::consts::{FRAC_PI_2, PI};

/// Metres from one halt to the next, and how many blocks that is.
pub const LEG: f32 = 1024.0;
pub const HALTS: i32 = (LEG / CHUNK) as i32;
/// Metres from one train to the next on the same track: every second halt has one.
pub const APART: f32 = LEG * 2.0;
/// Metres a second between two halts, how quickly it gets there and stops again (m/s²), and seconds it waits.
pub const FAST: f32 = 30.0;
const GATHERS: f32 = 2.2;
pub const WAITS: f32 = 16.0;
/// How many wagons there are, half the size of one, metres from one to the next, and how high the middle of it is.
pub const WAGONS: usize = 5;
pub const WAGON: Vec3 = Vec3::new(1.8, 1.95, 8.0);
pub const GAP: f32 = 17.0;
pub const MIDDLE: f32 = 2.5;
/// How high its floor is, and with it a platform.
pub const FLOOR: f32 = 0.92;
/// Metres from the middle of the line to the middle of a track, and as far as a passing train needs.
pub const TRACK: f32 = 2.9;
pub const CLEAR: f32 = 5.4;
/// Where its doors are along a wagon, and half of how wide.
pub const DOORS: [f32; 2] = [-4.5, 4.5];
const DOOR: f32 = 0.8;
/// Half of how wide the floor is without the steps, and how thick a wall.
const AISLE: f32 = 1.35;
const WALL: f32 = 0.12;
/// Half of how wide the way from one wagon into the next is.
const BETWEEN: f32 = 0.6;
/// From what difference in speed on (m/s) it is a blow, and nobody gets in.
const BLOW: f32 = 6.0;
/// Seconds a northbound train is behind a southbound one, and the trains of one line behind those of the last.
const NORTH_LATER: f64 = 23.0;
const LINE_LATER: f64 = 71.0;

/// Seconds from one halt to the next with the wait, and metres until it is as fast as it gets.
fn leg() -> f64 { f64::from(WAITS + 2.0 * FAST / GATHERS + (LEG - 2.0 * gathers()) / FAST) }
const fn gathers() -> f32 { FAST * FAST / GATHERS / 2.0 }

/// How far from the halt it last stood at after so many seconds, and how fast.
fn since(t: f32) -> (f32, f32) {
    let t = t - WAITS;
    let (up, even) = (FAST / GATHERS, (LEG - 2.0 * gathers()) / FAST);
    if t <= 0.0 { (0.0, 0.0) }
    else if t < up { (GATHERS * t * t / 2.0, GATHERS * t) }
    else if t < up + even { (gathers() + (t - up) * FAST, FAST) }
    else { let left = (2.0 * up + even - t).max(0.0); (LEG - GATHERS * left * left / 2.0, GATHERS * left) }
}

/// Which leg the trains of a track are on, and seconds into it.
fn runs(line: i32, south: bool, seconds: f64) -> (i64, f32) {
    let t = seconds + f64::from(line) * LINE_LATER + if south { 0.0 } else { NORTH_LATER };
    ((t / leg()).floor() as i64, t.rem_euclid(leg()) as f32)
}

/// The line nearest to a place, and where its middle is.
pub fn line_at(x: f32) -> (i32, f32) {
    let line = ((x / CHUNK - RAIL_AT as f32 - 0.5) / RAILS as f32).round() as i32;
    (line, ((line * RAILS + RAIL_AT) as f32 + 0.5) * CHUNK)
}
/// The middle of the train nearest to a place on one track of a line, and how fast it goes toward +z.
fn middle(line: i32, south: bool, z: f32, seconds: f64) -> (f32, f32) {
    let (whole, rest) = runs(line, south, seconds);
    let (gone, pace) = since(rest);
    let on = whole.rem_euclid(2) as f32 * LEG + gone;
    let (at, pace) = if south { (on, pace) } else { (-on, -pace) };
    let at = at + CHUNK / 2.0;
    (at + ((z - at) / APART).round() * APART, pace)
}

/// The middles of the wagons near a place, and how fast they go toward +z: first those of the southbound train with its
/// front first, then those of the northbound one.
pub fn near(at: Vec3, seconds: f64) -> impl Iterator<Item = (Vec3, f32)> {
    let (line, x) = line_at(at.x);
    [true, false].into_iter().flat_map(move |south| {
        let way = if south { 1.0 } else { -1.0 };
        let (mid, pace) = middle(line, south, at.z, seconds);
        let front = mid + way * (WAGONS - 1) as f32 / 2.0 * GAP;
        // On the right, as one goes.
        (0..WAGONS).map(move |i| (Vec3::new(x - way * TRACK, MIDDLE, front - way * i as f32 * GAP), pace))
    })
}

/// A box of a wagon, seen from its middle.
type Part = (Vec3, Vec3);
/// What of a wagon is hard to whoever walks in it. The first of a train has a closed front, which is toward `way`.
fn hard(first: bool, way: f32) -> impl Iterator<Item = Part> {
    let (w, h, l) = (WAGON.x, WAGON.y, WAGON.z);
    let floor = FLOOR - MIDDLE;
    let b = |a: [f32; 3], b: [f32; 3]| (Vec3::from(a), Vec3::from(b));
    let spans = [(-l, DOORS[0] - DOOR), (DOORS[0] + DOOR, DOORS[1] - DOOR), (DOORS[1] + DOOR, l)];
    let mut all = vec![b([-AISLE, -h, -l], [AISLE, floor, l]), b([-w, h - 0.25, -l], [w, h, l]), b([-BETWEEN, floor - 0.17, -GAP / 2.0], [BETWEEN, floor, GAP / 2.0])];
    for s in [-1.0_f32, 1.0] {
        let side = |near: f32, far: f32| if s < 0.0 { (-far, -near) } else { (near, far) };
        let (e0, e1) = side(AISLE, w);
        let (w0, w1) = side(w - WALL, w);
        for (z0, z1) in spans { all.push(b([e0, -h, z0], [e1, floor, z1])); all.push(b([w0, floor, z0], [w1, h - 0.25, z1])) }
        // A step in each door, for where there is no platform.
        for d in DOORS { all.push(b([e0, -h - 0.2, d - DOOR], [e1, 0.46 - MIDDLE, d + DOOR])) }
        let (s0, s1) = side(0.98, w - WALL);
        all.push(b([s0, floor, -3.2], [s1, floor + 0.46, 3.2]));
        let (g0, g1) = side(BETWEEN, w);
        for end in [-1.0_f32, 1.0] { all.push(b([g0, floor, (end * l).min(end * (l - WALL))], [g1, h - 0.25, (end * l).max(end * (l - WALL))])) }
    }
    if first { all.push(b([-BETWEEN, floor, (way * l).min(way * (l - WALL))], [BETWEEN, h - 0.25, (way * l).max(way * (l - WALL))])) }
    all.into_iter()
}
/// What of it stops a shot and a look: not its windows.
pub fn solid(first: bool, way: f32) -> impl Iterator<Item = Part> {
    let (low, high) = (FLOOR - MIDDLE + 0.95, WAGON.y - 0.95);
    hard(first, way).flat_map(move |(a, b)| {
        // The long walls and the ends are glass from there to there, between posts.
        let wall = b.y - a.y > 2.0;
        let parts: Vec<Part> = if wall { vec![(a, b.with_y(low)), (a.with_y(high), b)] } else { vec![(a, b)] };
        parts
    })
}

/// What a train does with whoever is at it: where they stand, how fast that goes, and whether they were struck.
pub(super) struct Met { pub on: Option<(f32, f32)>, pub hit: Option<Vec3> }

/// Out of the walls of a train, and onto its floor or its roof.
pub(super) fn meets(at: &mut Vec3, wide: f32, tall: f32, borne: Vec2, seconds: f64) -> Met {
    let mut met = Met { on: None, hit: None };
    for (i, (mid, pace)) in near(*at, seconds).enumerate() {
        let half = Vec3::new(WAGON.x + wide, WAGON.y, GAP / 2.0 + wide);
        let d = *at - mid;
        if d.x.abs() >= half.x || d.z.abs() >= half.z || at.y > mid.y + half.y + 0.35 || at.y + tall < mid.y - half.y - 0.3 { continue }
        let (first, way) = (i % WAGONS == 0, if i < WAGONS { 1.0 } else { -1.0 });
        if (borne.y - pace).abs() > BLOW && d.y < half.y - 0.5 {
            // It goes by: whoever is before it is struck, and whoever is beside it stays there.
            if first && d.z * way > WAGON.z - 1.2 { met.hit = Some(mid) }
            at.x = mid.x + half.x.copysign(d.x);
            continue;
        }
        for (lo, hi) in hard(first, way) {
            let d = *at - mid;
            let (lo2, hi2) = (lo - Vec3::new(wide, 0.0, wide), hi + Vec3::new(wide, 0.0, wide));
            if d.x <= lo2.x || d.x >= hi2.x || d.z <= lo2.z || d.z >= hi2.z { continue }
            if d.y > hi.y - 0.5 { if d.y < hi.y + 0.35 && met.on.is_none_or(|o| o.0 < mid.y + hi.y) { met.on = Some((mid.y + hi.y, pace)) } continue }
            if d.y + tall <= lo.y { continue }
            // A roof over one's head presses nobody through a wall.
            if lo.y > d.y + 1.0 { at.y = mid.y + lo.y - tall; continue }
            let ways = [(d.x - lo2.x, Vec3::X * (lo2.x - d.x)), (hi2.x - d.x, Vec3::X * (hi2.x - d.x)), (d.z - lo2.z, Vec3::Z * (lo2.z - d.z)), (hi2.z - d.z, Vec3::Z * (hi2.z - d.z))];
            if let Some((_, by)) = ways.iter().min_by(|a, b| a.0.total_cmp(&b.0)) { *at += *by }
        }
    }
    met
}

// ---- Halts ----

/// Whether there is a halt in a chunk.
pub fn halt(world: &World, c: IVec2) -> bool { world.rail(c) && c.y.rem_euclid(HALTS) == 0 }

/// What the halt in a chunk is called.
pub fn halt_name(world: &World, c: IVec2) -> String {
    if c == IVec2::new(RAIL_AT, 0) { return "KINDLING HALT".into() }
    let mut rng = Rng::new(chunk_seed(world.seed ^ 0x0940, c));
    let place = loop { let p = names::place(&mut rng); if !p.contains("HALT") { break p } };
    format!("{place} {}", if rng.chance(0.5) { "HALT" } else { "ROAD" })
}

/// Seconds until the next train of a track stands at a halt, or none if one does: then how long it still waits.
pub fn due(c: IVec2, south: bool, seconds: f64) -> Result<f32, f32> {
    let line = (c.x - RAIL_AT).div_euclid(RAILS);
    let (whole, rest) = runs(line, south, seconds);
    let here = i64::from(c.y.div_euclid(HALTS));
    let odd = (if south { here - whole } else { here + whole }).rem_euclid(2) == 1;
    if !odd && rest < WAITS { return Err(WAITS - rest) }
    Ok(if odd { leg() as f32 - rest } else { 2.0 * leg() as f32 - rest })
}
/// The halt after this one on a track.
pub fn next_halt(c: IVec2, south: bool) -> IVec2 { c + IVec2::Y * if south { HALTS } else { -HALTS } }

/// A moment as a clock has it.
pub fn clock(seconds: f32) -> String { let s = seconds.max(0.0).ceil() as u32; format!("{}:{:02}", s / 60, s % 60) }

/// Seats on one bench, metres from one to the next, and how far off the aisle one sits.
const SEATS: u8 = 6;
const SEAT: f32 = 1.05;
const SITS_ASIDE: f32 = 1.2;
/// Somebody on a bench of a train: of which, on which side of it, how far from its middle, and for how long.
#[derive(Clone, Copy, Debug)]
pub struct Seated { pub south: bool, pub side: f32, pub off: f32, pub t: f32 }
/// Where the middle of a seat is, seen from the middle of its wagon.
fn seat(n: u8) -> Vec3 {
    let side = if n < SEATS { -1.0 } else { 1.0 };
    Vec3::new(side * 1.33, FLOOR - MIDDLE + 0.55, (f32::from(n % SEATS) - f32::from(SEATS - 1) / 2.0) * SEAT)
}

/// Whoever is in a train, or on it: which way it goes, and how far they are from its middle.
pub type Aboard = (bool, f32);

impl Game {
    /// Whether somebody who goes along so fast is in a train there, or on it.
    pub fn aboard(&self, at: Vec3, borne: Vec2) -> Option<Aboard> {
        if !self.places.world.rail(chunk_of(at)) || at.y < 0.4 { return None }
        let (line, x) = line_at(at.x);
        [true, false].into_iter().find_map(|south| {
            let (mid, pace) = middle(line, south, at.z, self.clock);
            let track = x - if south { TRACK } else { -TRACK };
            ((at.x - track).abs() < WAGON.x + 0.1 && (at.z - mid).abs() < (WAGONS as f32 * GAP) / 2.0 && (borne.y - pace).abs() < 2.0).then_some((south, at.z - mid))
        })
    }
    /// The one who plays here, if they are in one.
    pub fn rides_train(&self) -> Option<Aboard> { self.aboard(self.hero.at, self.hero.borne).filter(|_| self.hero.seat.is_none()) }
    /// Where somebody in a train is now, by the clock here.
    pub(super) fn in_train(&self, at: Vec3, (south, off): Aboard) -> Vec3 { at.with_z(middle(line_at(at.x).0, south, at.z, self.clock).0 + off) }
    /// The pace of the train somebody is in.
    pub(super) fn train_pace(&self, at: Vec3, south: bool) -> f32 { middle(line_at(at.x).0, south, at.z, self.clock).1 }

    /// Every seat within reach: in which wagon, which, and where it is.
    pub(super) fn seats_near(&self, eye: Vec3, reach: f32) -> Vec<(u8, u8, Vec3)> {
        if self.rides_train().is_none() { return Vec::new() }
        near(self.hero.at, self.clock).enumerate().filter(|(_, w)| (w.0 - eye).abs().cmplt(WAGON + reach).all())
            .flat_map(|(i, (mid, _))| (0..SEATS * 2).map(move |n| (i as u8, n, mid + seat(n)))).filter(|s| s.2.distance(eye) < reach + 1.0).collect()
    }
    /// Whether nobody else sits there.
    pub(super) fn seat_is_free(&self, wagon: u8, n: u8) -> bool {
        near(self.hero.at, self.clock).nth(usize::from(wagon)).is_some_and(|w| { let s = w.0 + seat(n); !self.mates.iter().any(|m| xz(m.at - s).length() < SEAT * 0.6) })
    }
    /// Sits down by the window.
    pub(super) fn takes_seat(&mut self, wagon: u8, n: u8) {
        if !self.seat_is_free(wagon, n) { return }
        let Some((mid, _)) = near(self.hero.at, self.clock).nth(usize::from(wagon)) else { return };
        let (south, s) = (usize::from(wagon) < WAGONS, seat(n));
        let off = mid.z + s.z - middle(line_at(mid.x).0, south, mid.z, self.clock).0;
        let h = &mut self.hero;
        h.bench = Some(Seated { south, side: s.x.signum(), off, t: 0.0 });
        // Across the aisle and out of the window over there; the one behind is a turn of the head away.
        (h.yaw, h.pitch, h.vel, h.emote, h.run, h.crouch) = (s.x.signum() * FRAC_PI_2, 0.0, Vec3::ZERO, None, false, false);
        self.cue(Cue::Creak);
    }
    /// Sits and looks out, and says whether that was all there is to do this step.
    pub(super) fn sits_in_train(&mut self, input: &super::body::Input, dt: f32) -> bool {
        let Some(mut b) = self.hero.bench else { return false };
        b.t += dt;
        let (line, x) = line_at(self.hero.at.x);
        let (mid, pace) = middle(line, b.south, self.hero.at.z, self.clock);
        let track = x - if b.south { TRACK } else { -TRACK };
        let leaves = input.go.length() > 0.4 || input.jump || input.dodge || input.melee || input.fire || self.hero.since_hurt < 0.1;
        let h = &mut self.hero;
        (h.bench, h.at, h.borne) = (Some(b), Vec3::new(track + b.side * SITS_ASIDE, FLOOR, mid + b.off), Vec2::Y * pace);
        (h.vel, h.on_ground, h.crouch, h.run) = (Vec3::ZERO, true, false, false);
        if leaves && b.t > 0.3 || h.down.is_some() { self.leaves_seat() }
        true
    }
    /// Gets up, into the aisle.
    pub(super) fn leaves_seat(&mut self) {
        if let Some(b) = self.hero.bench.take() { self.hero.at.x -= b.side * SITS_ASIDE; self.cue(Cue::Creak) }
    }
    /// How somebody holds themself who sits there: with their back to their own window.
    pub(super) fn bench_emote(&self) -> Option<super::game::Emote> {
        self.hero.bench.map(|b| super::game::Emote { what: super::game::RIDES, t: b.t, yaw: b.side * FRAC_PI_2, met: false })
    }

    /// What the board at a halt says, or the lamp in a wagon.
    pub fn timetable(&self) -> Option<(String, Vec<String>)> {
        let world = &self.places.world;
        let at = self.hero.at;
        let c = chunk_of(at);
        if let Some((south, _)) = self.rides_train() {
            let (row, way) = (c.y.div_euclid(HALTS), if south { "SOUTH" } else { "NORTH" });
            // The halt it stands at, or the one that comes.
            let all = if south { [row, row + 1] } else { [row + 1, row] };
            let here = all.iter().map(|r| IVec2::new(c.x, r * HALTS)).find(|h| (at.z - super::world::middle_of(*h).y).abs() < WAGONS as f32 * GAP / 2.0 + 2.0 && due(*h, south, self.clock).is_err());
            if let Some(h) = here { let left = due(h, south, self.clock).err().unwrap_or(0.0); return Some((halt_name(world, h), vec![format!("GOES ON {way} IN {}", clock(left)), format!("NEXT: {}", halt_name(world, next_halt(h, south)))])) }
            let next = all.iter().map(|r| IVec2::new(c.x, r * HALTS)).filter(|h| { let d = super::world::middle_of(*h).y - at.z; if south { d > -50.0 } else { d < 50.0 } }).min_by(|a, b| { let d = |h: &IVec2| (super::world::middle_of(*h).y - at.z).abs(); d(a).total_cmp(&d(b)) })?;
            return Some((format!("THE 9:40 {way}"), vec![format!("NEXT: {}", halt_name(world, next)), format!("THERE IN {}", clock(due(next, south, self.clock).unwrap_or(0.0)))]));
        }
        if !halt(world, c) || (at.x - super::world::middle_of(c).x).abs() > 16.0 { return None }
        let row = |south: bool| { let to = halt_name(world, next_halt(c, south)); match due(c, south, self.clock) { Ok(t) => format!("{} {}  TO {to}", if south { "SOUTH" } else { "NORTH" }, clock(t)), Err(t) => format!("{} IS HERE. {}", if south { "SOUTH" } else { "NORTH" }, clock(t)) } };
        Some((halt_name(world, c), vec![row(true), row(false)]))
    }

    /// Its whistle before it goes, and what is called out on the way.
    pub(super) fn trains_sound(&mut self, dt: f32) {
        let at = self.hero.at;
        let (line, x) = line_at(at.x);
        if (at.x - x).abs() > WHISTLES { return }
        for south in [true, false] {
            let (mid, pace) = middle(line, south, at.z, self.clock);
            let (_, was) = middle(line, south, at.z, self.clock - f64::from(dt));
            let track = Vec3::new(x - if south { TRACK } else { -TRACK }, MIDDLE, mid);
            if (mid - at.z).abs() > WHISTLES { continue }
            if was == 0.0 && pace != 0.0 { self.news.push(News::CueAt(Cue::TrainHorn, track)) }
            if was != 0.0 && pace == 0.0 {
                self.news.push(News::CueAt(Cue::Chime, track));
                if self.rides_train().is_some() {
                    let c = chunk_of(Vec3::new(x, 0.0, mid));
                    let name = halt_name(&self.places.world, c);
                    self.toast(format!("{name}. MIND THE GAP."));
                    // Whoever has been there knows it.
                    if !self.known.iter().any(|k| k.at == c) { let spot = platform(c, south); self.ask(super::game::Ask::Seen { chunks: vec![c], found: Some(super::together::Known { at: c, name, what: super::together::Place::Halt, spot }) }) }
                }
            }
        }
    }
}
/// Metres from which its whistle is heard.
const WHISTLES: f32 = 90.0;

/// Half of how long a platform is, and how wide.
const LONG: f32 = 27.0;
const WIDE: f32 = 3.6;
/// From the middle of the line to where a platform begins: a hand's breadth from a wagon.
const EDGE: f32 = TRACK + WAGON.x + 0.16;
/// Where somebody stands who waits for a train.
pub fn platform(c: IVec2, south: bool) -> Vec3 {
    let m = super::world::middle_of(c);
    Vec3::new(m.x - (EDGE + 1.6) * if south { 1.0 } else { -1.0 }, FLOOR, m.y + 3.0)
}

/// Builds the halt of a chunk: a platform on either side with a roof, lamps, benches, its name, and a board.
pub(super) fn build(world: &World, c: &mut Chunk) {
    let (w, mid) = (c.corner(), CHUNK / 2.0);
    let name = halt_name(world, c.at);
    for s in [-1.0_f32, 1.0] {
        let x = |near: f32, far: f32| { let (a, b) = (mid + s * near, mid + s * far); (a.min(b), a.max(b)) };
        let (x0, x1) = x(EDGE, EDGE + WIDE);
        c.block(0, Paint::Concrete, Vec3::new(x0, -0.3, mid - LONG), Vec3::new(x1, FLOOR, mid + LONG));
        // The line one stays behind.
        let (l0, l1) = x(EDGE + 0.35, EDGE + 0.5);
        c.seen(0, Paint::Mustard, Vec3::new(l0, FLOOR, mid - LONG + 0.1), Vec3::new(l1, FLOOR + 0.016, mid + LONG - 0.1));
        // A step up at both ends and along the back.
        for e in [-1.0_f32, 1.0] { let (a, b) = (mid + e * LONG, mid + e * (LONG + 0.7)); c.block(0, Paint::Slate, Vec3::new(x0, -0.3, a.min(b)), Vec3::new(x1, 0.46, a.max(b))) }
        let (b0, b1) = x(EDGE + WIDE, EDGE + WIDE + 0.7);
        for z in [-16.0, 0.0, 16.0] { c.block(0, Paint::Slate, Vec3::new(b0, -0.3, mid + z - 2.0), Vec3::new(b1, 0.46, mid + z + 2.0)) }
        // The roof on its posts.
        let (r0, r1) = x(EDGE + 0.7, EDGE + WIDE + 0.5);
        let top = FLOOR + 3.5;
        c.block(0, Paint::Iron, Vec3::new(r0, top, mid - 14.0), Vec3::new(r1, top + 0.16, mid + 14.0));
        c.seen(0, Paint::Coral, Vec3::new(r0 - 0.04, top - 0.14, mid - 14.04), Vec3::new(r1 + 0.04, top - 0.005, mid + 14.04));
        for z in [-12.0, -4.0, 4.0, 12.0] {
            let p = mid + s * (EDGE + WIDE - 0.5);
            c.block(0, Paint::Iron, Vec3::new(p - 0.09, FLOOR, mid + z - 0.09), Vec3::new(p + 0.09, top - 0.14, mid + z + 0.09));
        }
        for (n, z) in [-8.0_f32, 8.0].into_iter().enumerate() {
            let p = Vec3::new(mid + s * (EDGE + WIDE - 1.0), FLOOR, mid + z);
            let bench = BlockModel::new().cube(Paint::Oak, [0.0, 0.44, 0.0], [2.2, 0.08, 0.5]).cube(Paint::Oak, [0.0, 0.8, 0.26], [2.2, 0.4, 0.06]).cube(Paint::Iron, [-0.9, 0.2, 0.0], [0.08, 0.4, 0.44]).cube(Paint::Iron, [0.9, 0.2, 0.0], [0.08, 0.4, 0.44]);
            c.put(0, &bench, p, s * FRAC_PI_2);
            c.solid(w + p - Vec3::new(0.3, 0.0, 1.1), w + p + Vec3::new(0.3, 0.48, 1.1), 0);
            let lamp = p + Vec3::new(-s * 0.6, 3.16, 0.0);
            c.seen(0, if n == 0 || s > 0.0 { Paint::Glow } else { Paint::Dark }, lamp - Vec3::new(0.16, 0.05, 0.5), lamp + Vec3::new(0.16, 0.05, 0.5));
            if n == 0 || s > 0.0 { c.lamps.push(Lamp { at: w + lamp - Vec3::Y * 0.3, rgb: [1.0, 0.72, 0.40], power: 1.2, reach: 15.0, flickers: n == 1 }) }
        }
        // Its name, to be read from the train and from behind, and which way one goes from here.
        let way = if s < 0.0 { "SOUTH" } else { "NORTH" };
        let sign = Vec3::new(mid + s * (EDGE + WIDE - 0.5), FLOOR + 2.5, mid);
        c.seen(0, Paint::Navy, sign - Vec3::new(0.05, 0.36, 3.1), sign + Vec3::new(0.05, 0.36, 3.1));
        for (out, words, y, high) in [(-s, name.as_str(), 0.05, 0.34), (s, name.as_str(), 0.05, 0.34)] {
            c.put(0, &super::tableaux::letters(words, Paint::Cream, high, high * 0.17), sign + Vec3::new(out * 0.075, y - high / 2.0, 0.0), out * FRAC_PI_2);
        }
        let small = Vec3::new(mid + s * (EDGE + 0.9), FLOOR + 3.0, mid - 10.0);
        c.seen(0, Paint::Navy, small - Vec3::new(0.8, 0.22, 0.05), small + Vec3::new(0.8, 0.22, 0.05));
        for (yaw, off) in [(0.0, 0.075), (PI, -0.075)] { c.put(0, &super::tableaux::letters(way, Paint::Cream, 0.26, 0.045), small + Vec3::new(0.0, -0.13, off), yaw) }
        // The board with the times, and a small clock over it.
        let board = Vec3::new(mid + s * (EDGE + WIDE - 0.5), FLOOR + 1.35, mid + 4.0);
        let m = BlockModel::new().cube(Paint::Dark, [0.0, 0.0, 0.0], [1.3, 0.9, 0.08]).cube(Paint::Cream, [0.0, 0.0, -0.045], [1.16, 0.76, 0.02]).cube(Paint::Coral, [0.0, 0.28, -0.06], [1.0, 0.08, 0.02]).cube(Paint::Dark, [-0.1, 0.1, -0.06], [0.8, 0.04, 0.02]).cube(Paint::Dark, [-0.16, 0.0, -0.06], [0.68, 0.04, 0.02]).cube(Paint::Dark, [-0.06, -0.1, -0.06], [0.88, 0.04, 0.02]).cube(Paint::Dark, [-0.2, -0.2, -0.06], [0.6, 0.04, 0.02]);
        c.put(0, &m, board - Vec3::X * s * 0.16, s * FRAC_PI_2);
        c.stations.push((Station::Halt, w + board - Vec3::X * s * 0.3));
    }
}

/// How far the land is flat beside the rails, at a halt and elsewhere (m).
pub(super) fn flat_to(at: Vec2) -> f32 {
    let row = (at.y / CHUNK).rem_euclid(HALTS as f32);
    // Metres past the halt along the line.
    let past = (row.min(HALTS as f32 - row + 1.0) - 1.0).max(0.0) * CHUNK;
    6.2 + 8.0 * (1.0 - past / 30.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stops_at_every_halt_and_goes_on() {
        for south in [true, false] {
            let (mut was, mut stood, mut fastest) = (middle(0, south, 32.0, 0.0), 0, 0.0_f32);
            for n in 1..60 * 60 * 5 {
                let now = middle(0, south, was.0, f64::from(n) / 60.0);
                let by = (now.0 - was.0) * if south { 1.0 } else { -1.0 };
                assert!((-0.001..=FAST / 60.0 + 0.01).contains(&by) || by.abs() > APART - 2.0, "it jumps {by}");
                assert!((now.1 - was.1).abs() < 0.1);
                if now.1 == 0.0 && was.1 != 0.0 { stood += 1; assert!((now.0 - 32.0).rem_euclid(LEG).min(LEG - (now.0 - 32.0).rem_euclid(LEG)) < 0.1, "{}", now.0) }
                fastest = fastest.max(now.1.abs());
                was = now;
            }
            assert!(stood >= 4 && fastest > FAST - 0.1, "{stood} {fastest}");
        }
    }
    #[test]
    fn the_board_tells_the_truth() {
        for (south, row) in [(true, 0), (true, 3), (false, 0), (false, -2)] {
            let c = IVec2::new(RAIL_AT, row * HALTS);
            for t in [0.0, 17.0, 80.0, 500.0] {
                let wait = due(c, south, t).unwrap_or(0.0);
                let m = super::super::world::middle_of(c);
                let (at, _) = middle(0, south, m.y, t + f64::from(wait) + 0.5);
                assert!((at - m.y).abs() < 0.5, "{south} {row} {t}: {at}");
            }
        }
    }
    #[test]
    fn two_trains_pass_each_other_and_leave_room_for_who_waits() {
        const { assert!(TRACK > WAGON.x + 0.3 && EDGE > TRACK + WAGON.x) };
        assert!(platform(IVec2::new(RAIL_AT, 0), true).x < 288.0 && platform(IVec2::new(RAIL_AT, 0), false).x > 288.0);
    }
}
