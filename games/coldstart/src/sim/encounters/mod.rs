//! What comes one's way and has rules of its own. Here is what all of them share: how they begin, go
//! on, are told to the others, and end, always, by themselves. The rules of each are in the files
//! beside this one, one function for each: what it does in a step, what when somebody uses something
//! of it, and what when somebody shoots past it. Only the machine that keeps the world does any of
//! it; the others are told, and go on with what moves until they hear more.

mod games;
mod late;
mod people;
mod small;
mod struck;
mod wonders;

pub use games::{STROKE, Swap, bell_of, liar_says, swaps};
pub use late::{Owed, why};

/// Half of how wide the light of the tower is, in radians, and how many metres it reaches.
pub fn light_half() -> (f32, f32) {
    (wonders::LIGHT_WIDE, wonders::LIGHT_REACH)
}
/// Seconds the ball is shown before the cups move, and seconds two of them take to change places.
pub fn shows_ball_for() -> f32 {
    games::SHOWN
}
pub fn swap_seconds() -> f32 {
    games::SWAP
}

use super::{
    arrive::Comes,
    body::{toward, xz},
    foe::{Foe, Mood, Target},
    game::{Ask, Game, Tell, Who},
    world::{chunk_of, level_at},
};
use crate::data::{
    cues::Cue,
    encounters::{Facts, Later, Meeting, When, Where},
    foes::Kind,
    stuff::{Heap, Rare, Stuff},
};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Metres from which somebody can use something of it, for whoever keeps the world: with a line that lags.
const USES: f32 = 9.0;
/// Metres from everybody at which one that waits has been passed by, and at which any is given up.
const PASSED: f32 = 130.0;
/// Seconds one waits for anybody, and the longest anything of it may take.
const WAITS_FOR: f32 = 260.0;
const ACT_MOST: f32 = 150.0;
/// Seconds after which it is over however often it has begun anew.
const AGE_MOST: f32 = WAITS_FOR + 2.0 * ACT_MOST;
/// Metres one of them keeps from whatever else goes on.
const APART: f32 = 16.0;
/// Steps between two looks at whether it still is the hour for one that waits.
const HOUR_EVERY: u64 = 60;
/// Seconds what is left of it stands there afterwards, at least, and at most when nobody looks away.
const LINGERS: f32 = 5.0;
const LINGERS_MOST: f32 = 40.0;
/// Seconds between two times it calls, for as long as it waits.
const CALLS_EVERY: f32 = 11.0;
/// Steps between two tellings of where things are that move.
const TELL_EVERY: u64 = 20;
/// Metres up to which a shot goes for something that flies.
const SHOT_FAR: f32 = 160.0;
/// The most tokens anything of it asks for: no more is ever given back.
pub const ASKS_MOST: u16 = 600;
/// How far it begins from where it comes past, how near that is, and how high over the ground.
const PAST_FROM: std::ops::Range<i32> = 24..96;
/// Metres it needs before it on the other side.
const PAST_ON: f32 = 26.0;
/// Half as wide as the way it needs.
const PAST_WIDE: f32 = 1.1;
/// What is said further off than this is heard from here.
const VOICE: f32 = 26.0;
const PAST_NEAR: f32 = 7.0;
const OVERHEAD: f32 = 11.0;
/// Places tried before there is none.
const TRIES: usize = 24;

/// Seconds of getting nowhere after which one of them on foot looks for a way round, and between two looks;
/// at how many places it looks; how near a corner is passed, and how far a goal may move (m) before the way
/// to it is another.
const STROLL_STUCK: f32 = 0.35;
const STROLL_THINKS: f32 = 1.2;
const STROLL_LOOKS: usize = 1500;
const STROLL_NEAR: f32 = 0.5;
const STROLL_MOVED: f32 = 3.0;
/// Metres it walks without getting nearer before it is content with where it is.
const STROLL_IN_VAIN: f32 = 60.0;

/// The way one of them on foot has in mind. Only the machine that keeps the world has any.
#[derive(Clone, Debug)]
pub(super) struct Stroll {
    way: Vec<Vec3>,
    to: Vec3,
    age: f32,
    stuck: f32,
    /// Where it wants to be, how near it has been (m), and how far it has walked since.
    aim: Vec3,
    best: f32,
    since: f32,
}
impl Default for Stroll {
    fn default() -> Self {
        Self { way: Vec::new(), to: Vec3::ZERO, age: STROLL_THINKS, stuck: 0.0, aim: Vec3::MAX, best: f32::MAX, since: 0.0 }
    }
}

/// How far one of them has got. What each of these means is said where its rules are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    /// Nothing has happened yet.
    Waits,
    Begun,
    Turns,
    Ends,
    /// It is done, and there for a moment yet.
    Over,
}

/// One of them, as everybody is told.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Encounter {
    pub id: u32,
    pub what: Meeting,
    /// Which of its ends it will take.
    pub fate: u8,
    pub act: Act,
    /// Seconds of this act, and of all of it.
    pub t: f32,
    pub age: f32,
    pub at: Vec3,
    pub yaw: f32,
    /// It goes on like this until something else is said.
    pub vel: Vec3,
    /// Other places that belong to it.
    pub spots: Vec<Vec3>,
    /// Counts of its own; what they count is said where its rules are.
    pub n: [i16; 4],
    /// Whom it has to do with.
    pub who: Option<Who>,
    /// A name, where somebody has one.
    pub name: String,
    /// Those of [`Game::foes`] that belong to it.
    pub foes: Vec<u32>,
}

impl Encounter {
    /// How far what cannot be walked through reaches (m) to the sides, and to the front and the back.
    pub fn hard(&self) -> Option<(f32, f32)> {
        Some(match self.what {
            Meeting::NightBus => (1.45, 4.6),
            Meeting::MovingVan => (1.25, 2.8),
            Meeting::WalkingHouse => (1.9, 1.9),
            Meeting::Giant => (1.5, 3.6),
            Meeting::Searchlight => (0.9, 0.9),
            Meeting::TwoPlates if self.act != Act::Over => (0.9, 0.9),
            _ => return None,
        })
    }
    pub fn facts(&self) -> &'static Facts {
        self.what.facts()
    }
    pub fn over(&self) -> bool {
        self.act == Act::Over
    }
    /// A number of its own from 0 to `below`, the same on every machine.
    pub fn odd(&self, salt: u32, below: u32) -> u32 {
        let mut h = u64::from(self.id).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(salt).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        h = (h ^ (h >> 31)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        ((h ^ (h >> 29)) % u64::from(below.max(1))) as u32
    }
    fn spot(&self, n: usize) -> Vec3 {
        self.spots.get(n).copied().unwrap_or(self.at)
    }
}

/// Something of it that can be used.
#[derive(Clone, Debug, PartialEq)]
pub struct Handle {
    pub n: u8,
    pub at: Vec3,
    pub verb: String,
    pub asks: Option<Heap>,
}

/// What happens to one of them.
#[derive(Clone, Copy, Debug)]
pub enum Deal {
    /// A step goes by: seconds.
    Step(f32),
    /// Somebody uses one of its handles.
    Used(Who, u8),
    /// Somebody shoots: from where, which way, and how far it goes.
    Shot(Who, Vec3, Vec3, f32),
}

/// One of the players, as far as any of this wants to know.
#[derive(Clone, Copy, Debug)]
pub struct One {
    pub who: Who,
    pub at: Vec3,
    pub vel: Vec3,
    pub noise: f32,
    pub lamp: bool,
    pub crouch: bool,
    pub down: bool,
    pub rides: bool,
}
impl One {
    /// Metres a second over the ground.
    fn pace(&self) -> f32 {
        xz(self.vel).length()
    }
}

/// How far a line passes from a place, and how far along it.
fn passes(from: Vec3, dir: Vec3, far: f32, at: Vec3) -> (f32, f32) {
    let t = (at - from).dot(dir).clamp(0.0, far);
    ((from + dir * t).distance(at), t)
}

/// A place on a circle.
fn round(at: Vec3, a: f32, r: f32) -> Vec3 {
    at + Vec3::new(a.sin(), 0.0, a.cos()) * r
}

impl Game {
    // ---- What the rules are written with ----

    /// Everybody who plays.
    pub fn ones(&self) -> Vec<One> {
        let h = &self.hero;
        std::iter::once(One { who: self.me, at: h.at, vel: h.vel, noise: h.noise, lamp: h.lamp, crouch: h.crouch, down: h.down.is_some(), rides: h.seat.is_some() })
            .chain(self.mates.iter().map(|m| One { who: m.id, at: m.at, vel: m.pose.vel, noise: m.pose.noise, lamp: m.pose.lamp, crouch: m.pose.crouch, down: m.down, rides: m.pose.seat.is_some() }))
            .collect()
    }
    /// Whoever is nearest, and how far off.
    pub(super) fn nearest(&self, at: Vec3) -> (One, f32) {
        let all = self.ones();
        let far = |o: &One| xz(o.at - at).length() + if o.down { PASSED } else { 0.0 };
        let mut best = all[0];
        for o in &all[1..] { if far(o) < far(&best) { best = *o } }
        (best, far(&best))
    }
    /// How far off the nearest of them is, whether they stand or lie.
    fn anybody(&self, at: Vec3) -> f32 {
        self.ones().iter().map(|o| xz(o.at - at).length()).fold(f32::MAX, f32::min)
    }
    /// Whom it has to do with, if they are still about: whoever is nearest when they have left.
    fn led_by(&self, e: &Encounter) -> Who {
        e.who.filter(|w| self.ones().iter().any(|o| o.who == *w)).unwrap_or_else(|| self.nearest(e.at).0.who)
    }
    fn says_at(&mut self, at: Vec3, words: impl Into<String>) {
        self.tell(Tell::Speech { at, words: words.into() });
    }
    /// Said by whoever stands in the middle of it.
    fn says(&mut self, e: &Encounter, words: impl Into<String>) {
        self.says_at(e.at + Vec3::Y * 2.0, words);
    }
    fn sounds(&mut self, cue: Cue, at: Vec3) {
        self.tell(Tell::Cue { cue, at });
    }
    /// On to another act.
    fn goes_to(&mut self, e: &mut Encounter, act: Act) {
        (e.act, e.t) = (act, 0.0);
        self.meets_changed = true;
        self.worth_telling(e.at);
    }
    /// The end of it, with these last words.
    fn closes(&mut self, e: &mut Encounter, words: &str) {
        if !words.is_empty() { self.says(e, words) }
        e.vel = Vec3::ZERO;
        self.goes_to(e, Act::Over);
    }
    /// It pays: so many things, the first at least so rare, and something is learned.
    fn pays(&mut self, at: Vec3, things: usize, least: Rare, learned: f32) {
        self.reward(at, things, least);
        self.sounds(Cue::Good, at);
        self.thank(at, learned);
    }
    /// So much of something jumps out.
    fn spills(&mut self, at: Vec3, what: Stuff, many: u16) {
        self.throw(super::loot::Loot::Heap(Heap { what, many }), at + Vec3::Y, 1.4);
    }
    /// Somebody hostile who was in it, or behind it, and wants whoever is named.
    fn lets_out(&mut self, e: &mut Encounter, kind: Kind, more: u8, at: Vec3, after: Who) -> &mut Foe {
        let level = level_at(xz(at)).max(1) + more;
        let f = self.comes_by(Comes::Out, kind, level, at);
        (f.mood, f.mind.goal, f.mind.target) = (Mood::Hunt, Some(at), Some(Target::Hero(after)));
        e.foes.push(f.id);
        f
    }
    /// So many of them come from where nobody looks.
    fn comes_running(&mut self, kind: Kind, many: usize, to: Vec3, after: Who) {
        let level = level_at(xz(to)).max(1);
        for _ in 0..many {
            if self.foes.len() >= super::director::MOST_FOES { return }
            let Some(at) = self.out_of_sight(to, 34.0, 60.0) else { continue };
            let name = (kind == Kind::Rustler).then(|| crate::data::names::someone(&mut self.rng.fork()));
            let f = self.comes_in(kind, level, at);
            (f.mood, f.mind.goal, f.mind.target, f.name) = (Mood::Hunt, Some(to), Some(Target::Hero(after)), name);
        }
    }
    /// A mimic of whatever sort lives this far out.
    fn no_person(&mut self, at: Vec3) -> Kind {
        crate::data::happenings::not_people(level_at(xz(at)).max(1), self.rng.unit())
    }
    /// On foot toward a place, round what stands in the way. True once it is there.
    fn walks_to(&mut self, e: &mut Encounter, to: Vec3, pace: f32, dt: f32) -> bool {
        const THERE: f32 = 0.8;
        if xz(to - e.at).length() < THERE { e.vel = Vec3::ZERO; self.strolls.remove(&e.id); return true }
        let mut s = self.strolls.remove(&e.id).unwrap_or_default();
        s.age += dt;
        let left = xz(to - e.at).length();
        if s.aim.distance(to) > STROLL_MOVED { (s.aim, s.best, s.since) = (to, left, 0.0) }
        if left < s.best - 1.0 { (s.best, s.since) = (left, 0.0) } else { s.since += pace * dt }
        // There is no way there, or none that it finds: then it was going here.
        if s.since > STROLL_IN_VAIN { e.vel = Vec3::ZERO; return true }
        // Whoever gets nowhere looks for a way, and keeps to it for as long as it leads there.
        if s.to.distance(to) > STROLL_MOVED { s.way.clear() }
        if s.stuck > STROLL_STUCK && s.age > STROLL_THINKS {
            let looks = super::path::Looks { most: STROLL_LOOKS, windows: false };
            s = Stroll { way: super::path::find_far(&self.places, e.at, to, 0.32, 1.7, false, looks).points, to, age: 0.0, stuck: 0.0, ..s };
        }
        while s.way.first().is_some_and(|p| xz(*p - e.at).length() < STROLL_NEAR) { s.way.remove(0); }
        let next = s.way.first().copied().unwrap_or(to);
        // Round whatever is in the way, and always to the same side.
        let side = if e.id.is_multiple_of(2) { 1.0 } else { -1.0 };
        let straight = xz(next - e.at).normalize_or_zero();
        let mut best = (e.at, straight, -1.0_f32);
        for turn in [0.0, 0.6, 1.2, 1.9, -0.6, -1.2] {
            let way = Vec2::from_angle(turn * side).rotate(straight);
            let (at, _) = self.places.walk(e.at, way * pace * dt, 0.3, 1.7, 0.5);
            let gone = xz(at - e.at).length();
            let worth = gone * (1.0 - 0.08 * f32::abs(turn));
            if worth > best.2 { best = (at, way, worth) }
            if gone > pace * dt * 0.8 { break }
        }
        let was = e.vel;
        e.vel = Vec3::new(best.1.x, 0.0, best.1.y) * pace;
        // Told at once when it turns, for the others go on straight.
        if was.distance(e.vel) > 1.5 { self.meets_changed = true }
        let nearer = xz(next - e.at).length() - xz(next - best.0).length();
        s.stuck = if nearer < pace * dt * 0.3 { s.stuck + dt } else { (s.stuck - dt).max(0.0) };
        self.strolls.insert(e.id, s);
        e.at = Vec3::new(best.0.x, self.places.support(best.0 + Vec3::Y * 0.4, 0.25, 0.7), best.0.z);
        e.yaw = toward(best.1);
        false
    }
    /// Free ground near a place: nothing on it, and no roof over it.
    fn free_ground(&mut self, at: Vec3, reach: f32) -> Option<Vec3> {
        for n in 0..TRIES {
            let r = reach * (n as f32 / TRIES as f32);
            let p = round(at, n as f32 * 2.4, r);
            self.places.chunk(chunk_of(p));
            let p = Vec3::new(p.x, self.places.ground(p.x, p.z), p.z);
            // Not under a roof either: a garage has no door, and is none the less somebody's.
            if self.stands_free(p, 0.5) && !self.places.roofed(p) { return Some(p) }
        }
        None
    }
    fn stands_free(&self, p: Vec3, wide: f32) -> bool {
        self.places.at(p).is_some_and(|k| k.home(p + Vec3::Y * 0.5).is_none() && k.people.len() <= 3) && !Self::in_sanctuary(p) && !self.is_taken(p, APART) && self.places.blocked(p + Vec3::Y * 0.4, wide, 1.6).is_none()
    }
    /// Free ground a good way off, in any direction.
    fn far_ground(&mut self, at: Vec3, near: f32, far: f32) -> Vec3 {
        for _ in 0..TRIES {
            let (a, r) = (self.rng.range(0.0, TAU), self.rng.range(near, far));
            if let Some(p) = self.free_ground(round(at, a, r), 4.0) && self.can_walk(at, p) { return p }
        }
        at
    }

    // ---- How they begin ----

    /// Whether one of them has its hour now.
    fn in_season(&self, when: When) -> bool {
        const LIGHT: f32 = 0.5;
        const SECONDS_BEFORE: f64 = 240.0;
        match when {
            When::Always => true,
            When::Light => self.grey() > LIGHT,
            When::Dark => self.grey() < LIGHT,
            When::BeforeTheSiren => !self.phase().curfew() && self.until() < SECONDS_BEFORE,
        }
    }

    /// One that can be here and now, that was not here lately. Picks by weight.
    pub(super) fn meeting_for(&mut self, small: bool, ice: bool, fits: impl Fn(Meeting) -> bool) -> Option<Meeting> {
        let here: Vec<(Meeting, f32)> = Meeting::ALL.into_iter().filter(|m| {
            let f = m.facts();
            f.weight > 0.0 && f.small == small && self.in_season(f.when) && (f.place != Where::Ice || ice) && fits(*m) && self.encounters.iter().all(|e| e.what != *m) && !(*m == Meeting::Rival && self.owed.iter().any(|o| o.why == Later::Rival)) && !(*m == Meeting::Lender && self.owed.iter().any(|o| o.why == Later::Loan))
        }).map(|m| (m, m.facts().weight)).collect();
        let mut left = self.rng.unit() * here.iter().map(|h| h.1).sum::<f32>();
        here.iter().find(|h| { left -= h.1; left < 0.0 }).or(here.last()).map(|h| h.0)
    }

    /// Finds one of them a place near somebody who goes this way, and begins it. False when there is none.
    pub(super) fn meet_near(&mut self, what: Meeting, at: Vec3, vel: Vec3) -> bool {
        let ahead = xz(vel);
        let pace = ahead.length();
        let base = if pace > 1.0 { ahead / pace } else { Vec2::from_angle(self.rng.range(0.0, TAU)) };
        let place = what.facts().place;
        match place {
            Where::Here => { self.begin_encounter(what, at + Vec3::new(base.x, 0.0, base.y) * 6.0, None); true }
            Where::Past | Where::Over => {
                // Across the way, a little ahead: from the first corner, or the fog, behind which nobody sees it.
                let across = Vec2::new(-base.y, base.x) * if self.rng.chance(0.5) { 1.0 } else { -1.0 };
                let mid = xz(at) + base * (PAST_NEAR + pace * 2.5);
                for turn in [0.0_f32, 0.35, -0.35, 0.8, -0.8, 1.2, -1.2] {
                    let way = Vec2::from_angle(turn).rotate(across);
                    let (forth, back) = if place == Where::Over { (90.0, 90.0) } else { (self.clear_way(mid, way), self.clear_way(mid, -way)) };
                    if forth < PAST_ON { continue }
                    let to = mid + way * forth;
                    for far in PAST_FROM.step_by(8).map(|f| f as f32).take_while(|f| *f <= back) {
                        let p = mid - way * far;
                        let p = Vec3::new(p.x, self.places.ground(p.x, p.y), p.y);
                        let hidden = if place == Where::Over { far > 80.0 || far > 50.0 && !self.witnessed(p + Vec3::Y * OVERHEAD) } else { self.stands_free(p, 0.6) && !self.witnessed(p) };
                        if hidden { self.begin_encounter(what, p, Some((to, None))); return true }
                    }
                }
                false
            }
            Where::Behind => {
                for n in 0..TRIES {
                    let turn = self.rng.range(-0.9, 0.9);
                    let way = Vec2::from_angle(turn).rotate(-base);
                    let p = xz(at) + way * self.rng.range(12.0, 20.0 + n as f32);
                    let p = Vec3::new(p.x, self.places.ground(p.x, p.y), p.y);
                    if self.stands_free(p, 0.4) && !self.witnessed(p) && self.can_walk(p, at) { self.begin_encounter(what, p, None); return true }
                }
                false
            }
            Where::Ahead(_) | Where::Road(_) | Where::Ice => {
                let clear = if let Where::Ahead(m) | Where::Road(m) = place { m } else { 0.6 };
                let fog = self.sight();
                for n in 0..TRIES {
                    let share = n as f32 / TRIES as f32;
                    let turn = self.rng.range(-0.7, 0.7) * (1.0 + 2.2 * share);
                    let way = Vec2::from_angle(turn).rotate(base);
                    let far = if share > 0.8 { fog + 3.0 } else { self.rng.range(20.0, 36.0) + clear + pace * 2.6 + 16.0 * share };
                    let p = xz(at) + way * far;
                    if matches!(place, Where::Road(_)) && share < 0.6 && self.places.world.roads_near(p).iter().all(|d| *d > 11.0) { continue }
                    let p = Vec3::new(p.x, self.places.ground(p.x, p.y), p.y);
                    if place == Where::Ice && !self.places.ice(p) { continue }
                    if !self.stands_free(p, 0.6) || self.witnessed(p) { continue }
                    // Room for all of it, and hardly any slope.
                    let round_it = (0..6).map(|i| round(p, i as f32 * TAU / 6.0, clear)).all(|q| { let y = self.places.ground(q.x, q.z); (y - p.y).abs() < 0.5 + clear * 0.25 && self.stands_free(Vec3::new(q.x, y, q.z), 0.35) });
                    if clear > 0.9 && !round_it || !self.can_walk(p, at) { continue }
                    self.begin_encounter(what, p, None);
                    return true;
                }
                false
            }
        }
    }

    /// Metres one can go this way from here before there is a wall, or land nobody has made yet.
    fn clear_way(&self, from: Vec2, way: Vec2) -> f32 {
        const MOST: f32 = 92.0;
        const EVERY: f32 = 4.0;
        let side = Vec2::new(-way.y, way.x) * PAST_WIDE;
        let free = |p: Vec2| { let g = Vec3::new(p.x, self.places.ground(p.x, p.y), p.y); self.places.at(g).is_some() && !Self::in_sanctuary(g) && self.places.blocked(g + Vec3::Y * 0.6, PAST_WIDE, 1.8).is_none() };
        let mut far = 0.0;
        while far < MOST {
            let (a, b) = (from + way * far, from + way * (far + EVERY));
            let up = |p: Vec2| Vec3::new(p.x, self.places.ground(p.x, p.y) + 0.8, p.y);
            if !free(b) || [side, -side].iter().any(|s| !self.places.sees(up(a + *s), up(b + *s))) { break }
            far += EVERY;
        }
        far
    }

    /// Begins a certain one near whoever plays here, where it would begin by itself, and with this fate if
    /// it is to have a certain one. Which it is, if there was room for it.
    pub fn comes_ones_way(&mut self, what: Meeting, fate: Option<u8>) -> Option<u32> {
        let (at, vel) = (self.hero.at, self.hero.vel);
        if !self.meet_near(what, at, vel) { return None }
        let e = self.encounters.last_mut()?;
        if let Some(f) = fate { e.fate = f % e.facts().fates.max(1) }
        Some(e.id)
    }

    /// Begins one of them at a place: on its way to another, and with this fate, if it is to have a certain one.
    pub fn begin_encounter(&mut self, what: Meeting, at: Vec3, more: Option<(Vec2, Option<u8>)>) -> u32 {
        let f = what.facts();
        let id = self.new_id();
        let fate = more.and_then(|m| m.1).unwrap_or(self.rng.below(usize::from(f.fates)) as u8);
        let to = more.map(|m| m.0).filter(|m| m.is_finite());
        let at = Vec3::new(at.x, self.places.support(at + Vec3::Y * 0.5, 0.3, 0.6), at.z);
        let name = crate::data::names::someone(&mut self.rng.fork());
        let mut e = Encounter { id, what, fate: fate % f.fates.max(1), act: Act::Waits, t: 0.0, age: 0.0, at, yaw: toward(xz(self.nearest(at).0.at - at)), vel: Vec3::ZERO, spots: Vec::new(), n: [0; 4], who: None, name, foes: Vec::new() };
        if let Some(to) = to && matches!(f.place, Where::Past | Where::Over) { e.spots.push(Vec3::new(to.x, self.places.ground(to.x, to.y), to.y)); e.yaw = toward(to - xz(at)) }
        self.sets_out(&mut e);
        let call = f.calls[self.rng.below(f.calls.len())];
        // From far off it is heard rather than seen: on this side of the fog.
        let (ear, far) = self.nearest(e.at);
        let mouth = e.at + Vec3::Y * 2.0;
        let mouth = if far > VOICE { ear.at + (mouth - ear.at).normalize_or(Vec3::X) * VOICE + Vec3::Y * 2.0 } else { mouth };
        self.says_at(mouth, call);
        self.worth_telling(e.at);
        self.encounters.push(e);
        self.meets_changed = true;
        id
    }

    /// Everything that belongs to it, where it belongs.
    fn sets_out(&mut self, e: &mut Encounter) {
        let ahead = super::body::flat(e.yaw);
        let (ahead, right) = (Vec3::new(ahead.x, 0.0, ahead.y), Vec3::new(-ahead.y, 0.0, ahead.x));
        let down = |g: &Self, p: Vec3| Vec3::new(p.x, g.places.support(p + Vec3::Y * 0.8, 0.2, 0.8), p.z);
        let beside = |g: &Self, all: &[(f32, f32)]| all.iter().map(|(r, f)| down(g, e.at + right * *r + ahead * *f)).collect::<Vec<_>>();
        let ring = |g: &Self, many: usize, r: f32| (0..many).map(|i| down(g, round(e.at, i as f32 * TAU / many as f32 + 0.4, r))).collect::<Vec<_>>();
        match e.what {
            Meeting::HideAndSeek => {
                for n in 0..games::HIDEOUTS { let a = n as f32 * TAU / games::HIDEOUTS as f32 + 0.5; let r = self.rng.range(7.0, 12.0); let p = self.free_ground(round(e.at, a, r), 4.0); e.spots.extend(p) }
            }
            Meeting::LampAhead => { let to = self.far_ground(e.at, 60.0, 95.0); e.spots = vec![to] }
            Meeting::LanternWalk => { let to = self.far_ground(e.at, 50.0, 80.0); e.spots = vec![to] }
            Meeting::Wedding => { let him = self.far_ground(e.at, 34.0, 56.0); e.spots = vec![him, e.at] }
            Meeting::Lender | Meeting::Parcel | Meeting::YourFace => e.spots = beside(self, &[(0.8, 0.0)]),
            Meeting::TwoVoices => e.spots = beside(self, &[(-5.5, 0.0), (5.5, 0.0)]),
            Meeting::Wires => e.spots = beside(self, &[(-0.5, 0.45), (0.0, 0.5), (0.5, 0.45)]),
            Meeting::TwoPlates => e.spots = beside(self, &[(-6.5, 0.0), (6.5, 0.0)]),
            Meeting::Bells => e.spots = beside(self, &[(-2.4, 0.8), (-0.8, 0.0), (0.8, 0.0), (2.4, 0.8)]),
            Meeting::Cups => e.spots = beside(self, &[(-0.55, 0.4), (0.0, 0.4), (0.55, 0.4), (0.3, -0.9)]),
            Meeting::Giant => e.spots = beside(self, &[(-1.6, 2.4), (1.8, 2.4)]),
            Meeting::Auction => e.spots = beside(self, &[(1.6, 0.3), (-2.0, 4.6), (1.4, 5.0)]),
            Meeting::Searchlight => e.spots = beside(self, &[(2.4, 4.6)]),
            Meeting::Liars => e.spots = beside(self, &[(-3.2, 0.7), (0.0, 0.0), (3.2, 0.7)]),
            Meeting::Sleepers => e.spots = ring(self, 7, 3.0),
            Meeting::Chairs => e.spots = ring(self, games::CHAIR_ROUNDS as usize + 1, 1.9),
            Meeting::BalloonMan | Meeting::AirMail => e.at.y = (e.at.y + OVERHEAD).max(self.places.support(e.at, 2.0, 60.0) + 4.0),
            _ => {}
        }
    }

    // ---- How they go on ----

    /// A step of all of them. Everywhere they move; only where the world is kept do they do anything.
    pub(super) fn encounters_step(&mut self, dt: f32) {
        let mut all = std::mem::take(&mut self.encounters);
        for e in &mut all {
            e.t += dt;
            e.age += dt;
            if e.what == Meeting::Searchlight && !e.over() && e.n[1] == 0 { e.yaw = (e.yaw + wonders::LIGHT_TURNS * dt).rem_euclid(TAU) }
            if !self.keeps && e.vel != Vec3::ZERO {
                e.at += e.vel * dt;
                if e.vel.y == 0.0 && e.what.facts().place != Where::Over { e.at.y = self.places.support(e.at + Vec3::Y * 0.4, 0.25, 0.7) }
            }
        }
        self.keeps_out_of(&all);
        if !self.keeps { self.encounters = all; return }
        all.retain_mut(|e| {
            self.deals(e, Deal::Step(dt));
            let near = self.anybody(e.at);
            if e.act == Act::Waits && e.what.facts().place != Where::Over && !e.what.facts().small && near < 48.0 && (e.t / CALLS_EVERY).floor() > ((e.t - dt) / CALLS_EVERY).floor() && e.t < CALLS_EVERY * 4.0 {
                let c = e.facts().calls;
                let words = c[(e.t / CALLS_EVERY) as usize % c.len()];
                self.says(e, words);
            }
            if e.act != Act::Over && (e.age > WAITS_FOR && e.act == Act::Waits || e.t > ACT_MOST && e.act != Act::Waits || e.age > AGE_MOST) { self.gives_up(e) }
            let looked_at = self.witnessed(e.at);
            // Its hour is over: it goes when nobody looks.
            if e.act == Act::Waits && self.steps.is_multiple_of(HOUR_EVERY) && !looked_at && matches!(e.facts().when, When::Light | When::Dark) && !self.in_season(e.facts().when) { self.goes_to(e, Act::Over) }
            let gone = near > PASSED || e.over() && (e.t > LINGERS && !looked_at || e.t > LINGERS_MOST);
            // What flew by goes on until nobody sees it, and so does whoever runs.
            if e.over() && e.vel != Vec3::ZERO { if e.what.facts().place == Where::Over { e.at += e.vel * dt } else { let v = e.vel; self.walks_to(e, e.at + v, xz(v).length(), dt); } }
            if gone { self.strolls.remove(&e.id); self.meets_changed = true; if !e.over() { self.breaks_off(e) } }
            !gone
        });
        all.append(&mut self.encounters);
        self.encounters = all;
        let moves = self.steps.is_multiple_of(TELL_EVERY) && self.encounters.iter().any(|e| e.vel != Vec3::ZERO);
        if (std::mem::take(&mut self.meets_changed) || moves) && !self.mates.is_empty() { let all = self.encounters.clone(); self.told.push((None, Tell::Encounters(all))) }
    }

    /// What is still open when it ends in the middle: a promise is kept for another day, a bid comes back,
    /// and whoever was fought with goes.
    fn breaks_off(&mut self, e: &mut Encounter) {
        if let Some(o) = self.unmet(e) { self.is_owed(o) }
        match e.what {
            Meeting::Auction => self.bid_back(e),
            Meeting::Rival => for f in self.foes.iter_mut().filter(|f| e.foes.contains(&f.id)) { (f.mind.flees, f.mood, f.mind.target) = (true, Mood::Walk, None) },
            _ => {}
        }
    }
    /// It has gone on long enough. Whoever is near is told why it ends.
    fn gives_up(&mut self, e: &mut Encounter) {
        self.breaks_off(e);
        let waited = e.act == Act::Waits;
        let words = match e.what {
            _ if e.facts().small || e.facts().place == Where::Over => "",
            Meeting::LampAhead => "THE LIGHT GOES OUT. NOBODY FOLLOWED IT.",
            Meeting::LanternWalk if !waited => "SHE GOES ON ALONE. THE FLAME GOES WITH HER.",
            Meeting::TwoPlates => "BOTH PLATES COME UP. IT STAYS SHUT.",
            Meeting::Wedding if !waited => "HE SITS DOWN IN THE ROAD. SHE WILL HAVE TO COME HERSELF.",
            Meeting::Searchlight => "THE LAMP BURNS OUT BY ITSELF.",
            Meeting::Funeral => "THEY SET IT DOWN HERE. IT IS AS GOOD A PLACE AS ANY.",
            Meeting::Rival if !waited => "THIS TAKES TOO LONG! ANOTHER DAY!",
            Meeting::Giant => "IT HAS STOPPED GROANING.",
            _ if waited => "NOBODY CAME. IT HAS WAITED LONG ENOUGH.",
            _ => "NOTHING MORE COMES OF IT.",
        };
        self.closes(e, words);
    }

    /// Nobody walks through a house because it has legs.
    fn keeps_out_of(&mut self, all: &[Encounter]) {
        const HIGH: f32 = 3.0;
        if self.hero.seat.is_some() || self.hero.down.is_some() { return }
        for e in all {
            let Some((wide, long)) = e.hard() else { continue };
            let at = self.hero.at;
            if (at.y - e.at.y).abs() > HIGH { continue }
            let f = super::body::flat(e.yaw);
            let s = Vec2::new(-f.y, f.x);
            let d = xz(at - e.at);
            let (x, z) = (d.dot(s), d.dot(f));
            const BODY: f32 = 0.35;
            let (in_x, in_z) = (wide + BODY - x.abs(), long + BODY - z.abs());
            if in_x <= 0.0 || in_z <= 0.0 { continue }
            // Out by the shortest way.
            let by = if in_x < in_z { s * in_x.copysign(x) } else { f * in_z.copysign(z) };
            let (to, _) = self.places.walk(at, by, BODY, 1.7, 0.5);
            self.hero.at = to;
        }
    }

    /// Somebody uses something of one of them. What they gave for it comes back when it was too late.
    pub(super) fn meets_used(&mut self, who: Who, id: u32, n: u8, paid: Option<Heap>) {
        let from = self.of(who);
        let there = self.encounters.iter().position(|e| e.id == id && !e.over() && self.handles(e).iter().any(|h| h.n == n && h.asks == paid && h.at.distance(from) < USES));
        let Some(k) = there else {
            if let Some(h) = paid { self.tell_one(who, Tell::Refund(vec![h])) }
            return;
        };
        let mut e = self.encounters.remove(k);
        self.deals(&mut e, Deal::Used(who, n));
        self.encounters.push(e);
        self.worth_telling(from);
        self.meets_changed = true;
    }

    /// Somebody has shot: whatever of it could be hit is asked.
    pub(super) fn shot_past(&mut self, who: Who, from: Vec3, to: Vec3) {
        let mut all = std::mem::take(&mut self.encounters);
        let dir = (to - from).normalize_or(Vec3::NEG_Y);
        let far = self.places.ray(from, dir, SHOT_FAR).map_or(SHOT_FAR, |w| w.far);
        for e in all.iter_mut().filter(|e| !e.over() && e.at.distance(from) < SHOT_FAR) { self.deals(e, Deal::Shot(who, from, dir, far)) }
        all.append(&mut self.encounters);
        self.encounters = all;
        self.shot_strikes(who, from, to);
    }

    /// Everybody within so many metres is pushed and hurt: each machine answers for its own hero.
    fn shoves(&mut self, at: Vec3, reach: f32, harm: f32, push: Vec3) {
        self.tell(Tell::Shoved { at, reach, harm: harm * Foe::strength(level_at(xz(at))), push, away: 0.0 });
        let near: Vec<u32> = self.foes.iter().filter(|f| f.alive() && f.wild() && f.at.distance(at) < reach + 0.5).map(|f| f.id).collect();
        for id in near { self.struck_by(super::game::Whose::Foe(0), &super::game::Blow { foe: id, harm: harm * 5.0, shake: 9.0, element: crate::data::stuff::Element::None, takes: false, push: xz(push), head: false, at, blade: false }) }
    }
    /// What this machine's hero feels of it.
    pub(super) fn feels_shove(&mut self, at: Vec3, reach: f32, harm: f32, push: Vec3, away: f32) {
        const HIGH: f32 = 2.4;
        let h = &mut self.hero;
        if h.down.is_some() || h.seat.is_some() || xz(h.at - at).length() > reach || (h.at.y - at.y).abs() > HIGH { return }
        let out = xz(h.at - at).normalize_or(Vec2::X) * away;
        h.vel += push + Vec3::new(out.x, 0.0, out.y);
        h.shake = h.shake.max(0.5);
        if harm > 0.0 { self.taken(None, harm, crate::data::stuff::Element::None, false, at) }
    }

    // ---- Which rules are whose ----

    fn deals(&mut self, e: &mut Encounter, d: Deal) {
        match e.what {
            Meeting::Runaway => self.runaway(e, d),
            Meeting::HideAndSeek => self.hide_and_seek(e, d),
            Meeting::LampAhead => self.lamp_ahead(e, d),
            Meeting::RedLight => self.red_light(e, d),
            Meeting::NightBus => self.night_bus(e, d),
            Meeting::Lender => self.lender(e, d),
            Meeting::Parcel => self.parcel(e, d),
            Meeting::TwoVoices => self.two_voices(e, d),
            Meeting::Wires => self.wires(e, d),
            Meeting::TwoPlates => self.two_plates(e, d),
            Meeting::LanternWalk => self.lantern_walk(e, d),
            Meeting::TenPaces => self.ten_paces(e, d),
            Meeting::Stampede => self.stampede(e, d),
            Meeting::Auction => self.auction(e, d),
            Meeting::BehindYou => self.behind_you(e, d),
            Meeting::LooseSky => self.loose_sky(e, d),
            Meeting::WalkingHouse => self.walking_house(e, d),
            Meeting::Bells => self.bells(e, d),
            Meeting::Cups => self.cups(e, d),
            Meeting::Funeral => self.funeral(e, d),
            Meeting::Giant => self.giant(e, d),
            Meeting::MovingVan => self.moving_van(e, d),
            Meeting::Wedding => self.wedding(e, d),
            Meeting::Sleepers => self.sleepers(e, d),
            Meeting::Chairs => self.chairs(e, d),
            Meeting::BalloonMan => self.balloon_man(e, d),
            Meeting::AirMail => self.air_mail(e, d),
            Meeting::Searchlight => self.searchlight(e, d),
            Meeting::Shelter => self.before_the_siren(e, d),
            Meeting::Liars => self.liars(e, d),
            Meeting::Rival => self.rival(e, d),
            Meeting::UnderIce => self.under_ice(e, d),
            Meeting::YourFace => self.your_face(e, d),
            Meeting::CallsAgain => self.calls_again(e, d),
            Meeting::Blown => self.blown(e, d),
            Meeting::PasserBy => self.passer_by(e, d),
            Meeting::Trail => self.trail(e, d),
            Meeting::Falling => self.falling(e, d),
            Meeting::Cat => self.cat(e, d),
        }
    }

    /// What of it can be used now, and what for. The same on every machine.
    pub fn handles(&self, e: &Encounter) -> Vec<Handle> {
        let h = |n: u8, at: Vec3, verb: &str| Handle { n, at: at + Vec3::Y, verb: verb.into(), asks: None };
        let costs = |n: u8, at: Vec3, verb: &str, what: Stuff, many: u16| Handle { n, at: at + Vec3::Y, verb: verb.into(), asks: Some(Heap { what, many }) };
        use Act::{Begun, Ends, Turns, Waits};
        match (e.what, e.act) {
            (Meeting::Runaway, Waits | Begun) => vec![h(0, e.at, "CATCH IT")],
            (Meeting::HideAndSeek, Waits) => vec![h(0, e.at, "PLAY")],
            (Meeting::HideAndSeek, Turns) => (0..e.spots.len()).filter(|n| e.n[2] & (1 << n) == 0).map(|n| h(n as u8 + 1, e.spots[n], "LOOK BEHIND IT")).collect(),
            (Meeting::RedLight, Waits | Begun) => vec![h(0, e.at, "TAP HER ON THE SHOULDER")],
            (Meeting::NightBus, Turns) => vec![h(0, e.spot(1), "TAKE A SEAT FOR A MINUTE")],
            (Meeting::Lender, Waits) => vec![h(0, e.at, "TAKE 60 TOKENS"), h(1, e.spot(0), "TAKE 150 TOKENS")],
            (Meeting::Parcel, Waits) => vec![h(0, e.at, "KEEP IT SHUT UNTIL TOMORROW"), h(1, e.spot(0), "OPEN IT NOW")],
            (Meeting::TwoVoices, Waits | Begun) => (0..2).filter(|n| e.n[0] & (1 << n) == 0).map(|n| h(n as u8, e.spot(n), "LIFT IT OFF")).collect(),
            (Meeting::Wires, Waits | Begun) => ["CUT THE RED ONE", "CUT THE BLUE ONE", "CUT THE YELLOW ONE"].iter().enumerate().map(|(n, v)| h(n as u8, e.spot(n), v)).collect(),
            (Meeting::LanternWalk, Waits) => vec![h(0, e.at, "WALK WITH HER")],
            (Meeting::TenPaces, Waits) => vec![h(0, e.at, "ACCEPT")],
            (Meeting::Auction, Begun) => vec![costs(0, e.at, &format!("BID {}", late::next_bid(e)), Stuff::Token, late::next_bid(e))],
            (Meeting::BehindYou, Begun) => vec![h(0, e.at, "ASK WHAT IT WANTS")],
            (Meeting::LooseSky, Waits | Begun) => vec![h(0, e.at, "PULL THE LEVER")],
            (Meeting::WalkingHouse, Turns) => vec![h(0, e.at, "KNOCK")],
            (Meeting::Bells, Waits | Turns) => (0..4).map(|n| h(n as u8, e.spot(n), "RING IT")).collect(),
            (Meeting::Cups, Waits | Ends) if e.n[2] < games::CUP_ROUNDS => vec![costs(0, e.at, "PLAY FOR 20 TOKENS", Stuff::Token, games::CUP_STAKE)],
            (Meeting::Cups, Turns) => (0..3).map(|n| h(n as u8 + 1, e.spot(n), "THIS ONE")).chain([h(4, e.spot(3), "GRAB HIS SLEEVE")]).collect(),
            (Meeting::Giant, Waits) => vec![costs(0, e.spot(0), "MEND IT", Stuff::Patch, 2), h(1, e.spot(1), "FINISH IT")],
            (Meeting::Wedding, Waits) => vec![h(0, e.spot(0), "COME ALONG. SHE IS WAITING")],
            (Meeting::Wedding, Turns) => vec![h(0, e.at, "BRING HIM BACK")],
            (Meeting::Sleepers, Waits) => vec![h(0, e.at, "TAKE THE BAG")],
            (Meeting::Chairs, Waits) => vec![h(9, e.at, "JOIN THE GAME")],
            (Meeting::Chairs, Turns) => (0..e.spots.len()).filter(|n| e.n[1] & (1 << n) == 0).map(|n| h(n as u8, e.spots[n], "SIT!")).collect(),
            (Meeting::Searchlight, Waits | Begun) => [h(1, e.spot(0), "TAKE WHAT IS IN IT")].into_iter().chain((e.n[1] == 0).then(|| h(0, e.at, "PULL THE PLUG"))).collect(),
            (Meeting::Shelter, Waits) => vec![h(0, e.at, "COME ALONG")],
            (Meeting::Liars, Waits) => (0..3).map(|n| h(n as u8, e.spot(n), "DIG HERE")).collect(),
            (Meeting::UnderIce, Begun) => vec![h(0, e.at, "BREAK THE ICE")],
            (Meeting::YourFace, Waits) => vec![h(0, e.at, "TEAR IT DOWN"), h(1, e.spot(0), "SIGN IT")],
            (Meeting::CallsAgain, Turns) => self.again_handles(e),
            (Meeting::Blown, Waits) => vec![h(0, e.at - Vec3::Y * 0.6, "CATCH IT")],
            (Meeting::PasserBy, Waits) => vec![h(0, e.at, "GOOD EVENING")],
            (Meeting::Cat, Waits | Begun) => vec![h(0, e.at - Vec3::Y * 0.6, "STROKE IT")],
            _ => Vec::new(),
        }
    }

    /// Two lines for the corner of the screen while one of them is on: what it is, and what to do.
    pub fn encounter_lines(&self, e: &Encounter) -> Option<(String, String)> {
        let left = |all: f32| format!("{} {:.0}", e.facts().name, (all - e.t).max(0.0).ceil());
        use Act::{Begun, Turns};
        Some(match (e.what, e.act) {
            (Meeting::Runaway, Begun) => (left(games::ROLLS_FOR), "RUN. CATCH IT".into()),
            (Meeting::HideAndSeek, Begun) => (left(games::COUNTS_FOR), "NO PEEKING".into()),
            (Meeting::HideAndSeek, Turns) => (left(games::SEEKS_FOR), "LOOK BEHIND THINGS. LISTEN".into()),
            (Meeting::HideAndSeek, Act::Ends) => (left(games::HIDES_FOR), "YOUR TURN. GET OUT OF SIGHT".into()),
            (Meeting::LampAhead, Begun) => (e.facts().name.into(), "FOLLOW IT".into()),
            (Meeting::RedLight, Begun) => (if e.n[0] == 1 { "RED".into() } else { "GREEN".into() }, if e.n[0] == 1 { "DO NOT MOVE".into() } else { "GO. REACH HER".into() }),
            (Meeting::TwoVoices, Begun) => (left(people::BEAMS_HOLD), "ONE OF THEM. OR BE QUICK, TOGETHER".into()),
            (Meeting::Wires, Begun) => (left(games::FUSE), "TWO OF THEM SPARK. CUT THE THIRD".into()),
            (Meeting::TwoPlates, Begun) => (e.facts().name.into(), "BOTH PLATES. THEY RISE SLOWLY".into()),
            (Meeting::LanternWalk, Begun) => (format!("THE FLAME: {}", e.n[0]), "STAY WITH HER. KEEP THEM OFF".into()),
            (Meeting::TenPaces, Begun) => (e.facts().name.into(), if e.n[0] == 0 { "WALK AWAY FROM HIM".into() } else { "WAIT FOR THE BELL".into() }),
            (Meeting::TenPaces, Turns) => ("NOW".into(), "SHOOT".into()),
            (Meeting::Auction, Begun) => (format!("BID: {}", e.n[0]), if e.n[0] == 0 { "NOBODY HAS SAID ANYTHING YET".into() } else if e.who.is_some() { format!("IT IS {}'S", self.name_of(e.who.unwrap_or(0))) } else { "IT IS SOMEBODY ELSE'S".into() }),
            (Meeting::LooseSky, Begun) => (left(wonders::STORMS_FOR), "STAY OUT OF THE RINGS".into()),
            (Meeting::Bells, Begun) => (e.facts().name.into(), "LISTEN".into()),
            (Meeting::Bells, Turns) => (e.facts().name.into(), format!("GIVE IT BACK: {} OF {}", e.n[1], e.n[2])),
            (Meeting::Cups, Begun) => (e.facts().name.into(), "WATCH THE BALL".into()),
            (Meeting::Cups, Turns) => (e.facts().name.into(), "WHERE IS IT?".into()),
            (Meeting::Funeral, Begun) => (e.facts().name.into(), if e.n[0] > 0 { format!("WALK WITH THEM. LAMP OUT: {}", e.n[0]) } else { "WALK WITH THEM. LAMP OUT".into() }),
            (Meeting::Sleepers, Act::Waits) if e.n[0] > 0 => (format!("THEY STIR: {}", e.n[0]), "CROUCH".into()),
            (Meeting::Wedding, Begun) => (e.facts().name.into(), format!("BRING HIM TO HER: {:.0} M", xz(e.at - e.spot(1)).length())),
            (Meeting::Wedding, Turns) => (left(people::BOLTS_FOR), "HE HAS CHANGED HIS MIND".into()),
            (Meeting::Chairs, Begun) => (format!("ROUND {} OF {}", e.n[0] + 1, games::CHAIR_ROUNDS), "KEEP WALKING. LISTEN".into()),
            (Meeting::Chairs, Turns) => ("IT HAS STOPPED".into(), "SIT!".into()),
            (Meeting::Searchlight, Begun) => (e.facts().name.into(), "KEEP OUT OF THE LIGHT".into()),
            (Meeting::Shelter, Begun) => (left(people::ROOF_WITHIN), "A ROOF. ANY ROOF".into()),
            _ => return None,
        })
    }

    /// What of theirs is in front of the hero, for [`Game::prompt`].
    pub(super) fn meet_prompts(&self) -> Vec<(u32, Handle)> {
        const SEEN_FROM: f32 = 6.0;
        self.encounters.iter().filter(|e| !e.over()).flat_map(|e| self.handles(e).into_iter().map(move |h| (e.id, h))).filter(|(_, h)| h.at.distance(self.hero.at) < SEEN_FROM).collect()
    }
    /// The hero uses it.
    pub(super) fn uses_meeting(&mut self, id: u32, n: u8) {
        if self.encounters.iter().any(|e| e.id == id && e.what == Meeting::Auction && e.who == Some(self.me)) { self.toast("THE BID IS YOURS ALREADY"); return }
        let asks = self.encounters.iter().find(|e| e.id == id).and_then(|e| self.handles(e).into_iter().find(|h| h.n == n)).and_then(|h| h.asks);
        if let Some(h) = asks && !self.hero.life.bag.pay(&[h]) { self.lack(&[h]); return }
        self.ask(Ask::Meet { id, n, paid: asks });
    }
}
