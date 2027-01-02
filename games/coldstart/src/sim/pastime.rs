//! What there is to do besides staying alive, alone or with everybody: races, a range, masts to hold,
//! magnets on a rope, what is buried, doors that want two, dice, and three things for each day. The one
//! who keeps the world runs all of it, and everybody sees the same.

use super::{
    body::xz,
    deeds::Doing,
    foe::Mood,
    chunk::Station,
    game::{Ask, Game, News, Tell, Who},
    loot::{Loot, thing},
    make,
    together::{Known, Place},
    world::{CHUNK, HIGHWAY, World, chunk_of, chunk_seed, level_at},
};
use crate::data::{
    cues::Cue,
    foes::Kind,
    skills::Skill,
    stuff::{Rare, Stuff, heap},
};
use glam::{IVec2, Vec2, Vec3};
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// What can be going on. There is one at a time, for all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sport {
    /// Through rings of light, along the roads and back.
    Race,
    /// Whatever pops up is shot at, unless it is somebody's grandmother.
    Range,
    /// A mast is woken, and everything hears it.
    Mast,
    // What the loudspeakers ask for: see [`super::speaker`].
    Siege, Hill, Parcel, Hunt, Scramble, Escort, Pins, Statues,
}

/// One of those who take part.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entrant {
    pub who: Who,
    /// Rings passed, or what was hit.
    pub score: i16,
    /// Seconds it took them, once they are done.
    pub time: Option<f32>,
    /// They had wheels under them on the way.
    pub wheels: bool,
}

/// What is going on, as everybody is told.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pastime {
    pub what: Sport,
    /// Where it was begun.
    pub at: Vec3,
    /// Seconds since it began; less than nothing before that.
    pub t: f32,
    pub entrants: Vec<Entrant>,
    /// Which targets lie flat.
    pub flat: u64,
    /// What a game at a loudspeaker has besides.
    pub round: super::speaker::Round,
}

/// Seconds to get ready.
const READY: f32 = 5.0;
/// Whoever is this near when it begins takes part.
const JOINS: f32 = 26.0;
/// How near the middle of a ring counts as through it, on foot and on wheels.
pub const RING_WIDE: f32 = 6.0;
/// Seconds after which a race is over for whoever is still out there.
const RACE_ENDS: f32 = 210.0;
/// Metres a second for gold, silver and bronze: on foot, and on wheels.
const PACES: [[f32; 3]; 2] = [[6.2, 5.2, 4.2], [13.0, 10.0, 7.0]];
/// How many targets come up, seconds from one to the next, and how long each stays up.
pub const TARGETS: u8 = 32;
const TARGET_EVERY: f32 = 1.3;
const TARGET_UP: f32 = 2.7;
/// Hits of all of them together for gold, silver and bronze.
const HITS: [i16; 3] = [22, 15, 8];
/// Seconds a mast needs to wake.
pub const MAST_SECONDS: f32 = 75.0;
/// How near it one has to stay, and from where it is given up.
const MAST_NEAR: f32 = 24.0;
const MAST_LEFT: f32 = 45.0;
/// Seconds from one lot of them to the next.
const MAST_WAVES: f32 = 13.0;
/// Chunks round a mast that it shows on the map.
const MAST_SEES: i32 = 11;
/// What a vault and a mast are in the list of what was opened in their chunk: no chest is that far along.
pub const VAULT: u16 = 60_001;
pub const MAST: u16 = 60_002;
/// Seconds one wheel of a vault stays turned: with somebody at the other, and alone.
const WHEEL_TOGETHER: f32 = 2.5;
pub const WHEEL_ALONE: f32 = 8.0;
/// What goes into the pot at the dice, and seconds until they are thrown: alone, and with friends near.
pub const STAKE: u16 = 10;
const DICE_WAIT: [f32; 2] = [2.0, 7.0];
/// Throws of the magnet in one place and day, for each of them.
const CASTS: u8 = 4;
/// Things that are buried and known of at once.
pub const MOST_HOARDS: usize = 3;
/// Metres to them.
const HOARD_FAR: (f32, f32) = (130.0, 330.0);
/// The kinds of things [`Game::did_today`] counts beyond the [`Sport`]s.
const CAST: u8 = EACH - 1;
/// Places in that list for each player.
pub(super) const EACH: u8 = 16;

/// A round at the dice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pot {
    pub at: Vec3,
    pub left: f32,
    pub who: Vec<Who>,
}

/// What fell: whose throw, both dice. Nobody is the dealer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rolled {
    pub at: Vec3,
    pub throws: Vec<(Option<Who>, [u8; 2])>,
    pub winner: Option<Who>,
    pub pot: u16,
}

/// What a day asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deed { Fell, Open, Board, Find, Errand, Dig, Vault, Mast, Race, Shoot, Fish, Goal, Dice, Game, Great }

impl Deed {
    /// What is written on the list.
    pub fn words(self, many: u16) -> String {
        match self {
            Deed::Fell => format!("TAKE {many} OF THEM APART"),
            Deed::Open => format!("SEARCH {many} THINGS"),
            Deed::Board => format!("PUT UP {many} BOARDS"),
            Deed::Find => format!("FIND {many} NEW PLACES"),
            Deed::Errand => "FINISH AN ERRAND".into(),
            Deed::Dig => "DIG UP WHAT IS BURIED".into(),
            Deed::Vault => "OPEN A VAULT".into(),
            Deed::Mast => "WAKE A MAST".into(),
            Deed::Race => "GET A MEDAL IN A RACE".into(),
            Deed::Shoot => "GET A MEDAL AT A RANGE".into(),
            Deed::Fish => format!("PULL UP {many} THINGS BY MAGNET"),
            Deed::Goal => format!("SCORE {many} GOALS AT THE FAIR"),
            Deed::Game => "GET A MEDAL AT A LOUDSPEAKER".into(),
            Deed::Great => if many > 1 { format!("BRING DOWN {many} OF THE GREAT ONES") } else { "BRING DOWN A GREAT ONE".into() },
            Deed::Dice => format!("THROW THE DICE {many} TIMES"),
        }
    }
}

/// How far they are with the list of a day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Today {
    /// The day it is of, counted from 1: 0 is none yet.
    pub day: u32,
    pub done: [u16; 3],
    /// Days in a row on which all of it was done.
    pub streak: u16,
}

/// What a day wants: something to fight or gather, somewhere to go, and something to play.
pub fn wants(seed: u64, day: u32) -> [(Deed, u16); 3] {
    let mut rng = Rng::new(seed ^ 0x70da ^ u64::from(day) << 24);
    let mut one = |of: &[(Deed, u16)]| *rng.pick(of).unwrap_or(&of[0]);
    let far: &[(Deed, u16)] = if day < 2 { &[(Deed::Find, 2), (Deed::Errand, 1)] } else { &[(Deed::Find, 2), (Deed::Find, 3), (Deed::Errand, 1), (Deed::Dig, 1), (Deed::Vault, 1), (Deed::Mast, 1)] };
    [one(&[(Deed::Fell, 15), (Deed::Fell, 25), (Deed::Open, 12), (Deed::Open, 20), (Deed::Board, 6)]), one(far), one(&[(Deed::Race, 1), (Deed::Shoot, 1), (Deed::Fish, 3), (Deed::Goal, 3), (Deed::Dice, 3), (Deed::Game, 1), (Deed::Game, 1)])]
}

// ---- Races ----

/// Whether a road runs from this crossing to the next one: east, or south.
fn road(world: &World, n: IVec2, east: bool) -> bool {
    let (line, beside) = if east { (n.y, IVec2::Y) } else { (n.x, IVec2::X) };
    line.rem_euclid(HIGHWAY) == 0 || world.land(n).urban() || world.land(n - beside).urban()
}
fn joined(world: &World, a: IVec2, b: IVec2) -> bool {
    let d = b - a;
    if d == IVec2::X { road(world, a, true) } else if d == IVec2::NEG_X { road(world, b, true) } else if d == IVec2::Y { road(world, a, false) } else { road(world, b, false) }
}
/// Where on the road somebody is who is so far from one crossing to the next.
fn on_road(world: &World, a: IVec2, b: IVec2, t: f32) -> Vec3 {
    let p = a.as_vec2().lerp(b.as_vec2(), t) * CHUNK;
    let along_z = a.x == b.x;
    let line = if along_z { a.x } else { a.y };
    let off = if line.rem_euclid(HIGHWAY) == 0 { world.wander(line, along_z, if along_z { p.y } else { p.x }) } else { 0.0 };
    if along_z { Vec3::new(p.x + off, 0.0, p.y) } else { Vec3::new(p.x, 0.0, p.y + off) }
}

/// How many streets a race goes where there is only the one road.
const STRAIGHT_ON: usize = 7;
/// The rings of a race that begins at a crossing: round some blocks and back again, or along the road where there is
/// only one. They stand on one smooth way.
pub fn course(world: &World, from: IVec2) -> Vec<Vec3> {
    let mut best: Vec<IVec2> = Vec::new();
    for (w, h) in [(2, 2), (3, 1), (1, 3), (2, 1), (1, 2)] {
        for (sx, sz) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
            let corners = [IVec2::new(w * sx, 0), IVec2::new(w * sx, h * sz), IVec2::new(0, h * sz), IVec2::ZERO];
            let mut all = vec![from];
            for c in corners {
                let to = from + c;
                while let Some(&n) = all.last() && n != to { all.push(n + (to - n).signum() * if n.x == to.x { IVec2::Y } else { IVec2::X }) }
            }
            if all.windows(2).all(|p| joined(world, p[0], p[1])) && all.len() > best.len() { best = all }
        }
        if best.len() >= 7 { break }
    }
    if best.is_empty() {
        // Straight on, as far as it goes: nobody turns round at a ring.
        for d in [IVec2::Y, IVec2::X, IVec2::NEG_Y, IVec2::NEG_X] {
            let mut out = vec![from];
            while out.len() <= STRAIGHT_ON && joined(world, out[out.len() - 1], out[out.len() - 1] + d) { out.push(out[out.len() - 1] + d) }
            if out.len() > best.len() { best = out }
        }
    }
    evened(&best.windows(2).flat_map(|p| (0..PARTS).map(|n| on_road(world, p[0], p[1], n as f32 / PARTS as f32)).collect::<Vec<_>>()).chain(best.windows(2).last().map(|p| on_road(world, p[0], p[1], 1.0))).collect::<Vec<_>>())
}

/// Into how many parts a street is taken from one crossing to the next, how many of these to either side a corner is
/// rounded over, and how far apart the rings stand on the way that comes of it (m).
const PARTS: usize = 32;
const ROUNDED: usize = 7;
const RINGS_APART: f32 = 21.0;

/// Rings along a way as somebody drives it: its corners cut in one sweep, and all of them equally far apart.
fn evened(way: &[Vec3]) -> Vec<Vec3> {
    // Twice the middle of what is round each place: a right angle becomes a bend that is nowhere sharp.
    let round = |way: &[Vec3]| (0..way.len()).map(|n| { let r = ROUNDED.min(n).min(way.len() - 1 - n); way[n - r..=n + r].iter().sum::<Vec3>() / (2 * r + 1) as f32 }).collect::<Vec<_>>();
    let way = round(&round(way));
    let long: f32 = way.windows(2).map(|p| p[0].distance(p[1])).sum();
    let many = (long / RINGS_APART).round().max(1.0);
    let apart = long / many;
    let (mut rings, mut gone) = (Vec::new(), 0.0);
    for p in way.windows(2) {
        let d = p[0].distance(p[1]);
        let next = (rings.len() + 1) as f32 * apart;
        if gone + d >= next { rings.push(p[0].lerp(p[1], (next - gone) / d.max(0.001))) }
        gone += d;
    }
    // The last one stands at the very end.
    if let Some(end) = way.last() { if rings.len() < many as usize { rings.push(*end) } else if let Some(l) = rings.last_mut() { *l = *end } }
    rings
}
/// How long that is, in metres.
pub fn length(from: IVec2, rings: &[Vec3]) -> f32 {
    let start = from.as_vec2() * CHUNK;
    std::iter::once(Vec3::new(start.x, 0.0, start.y)).chain(rings.iter().copied()).collect::<Vec<_>>().windows(2).map(|p| p[0].distance(p[1])).sum()
}
/// The crossing a post in this chunk stands at.
pub fn crossing(post: Vec3) -> IVec2 {
    chunk_of(post)
}
/// Metres from the next ring at which somebody has given up: nobody waits for them.
const LEFT_RACE: f32 = 160.0;
/// 3 is gold, 0 is nothing.
fn medal_for(pace: f32, wheels: bool) -> u8 {
    PACES[usize::from(wheels)].iter().filter(|p| pace >= **p).count() as u8
}
/// What a medal is called.
pub fn medal(n: u8) -> &'static str {
    ["NO MEDAL", "BRONZE", "SILVER", "GOLD"][usize::from(n.min(3))]
}

// ---- The range ----

/// Where a target is while it is up, how far up it has come, and whether it is somebody who should not
/// be shot. The range lies north of whoever stands at `at`.
pub fn target(at: Vec3, n: u8, t: f32) -> Option<(Vec3, f32, bool)> {
    let since = t - f32::from(n) * TARGET_EVERY;
    if !(0.0..TARGET_UP).contains(&since) { return None }
    let mut rng = Rng::new(chunk_seed(0x7a26 + u64::from(n), chunk_of(at)));
    let friend = n % 6 == 4;
    let (x, z) = (rng.range(-6.5, 6.5), -rng.range(6.0, 14.5));
    // Every third of them runs along its rail.
    let slides = if n % 3 == 2 { (since * 1.7).sin() * 2.2 } else { 0.0 };
    let up = (since * 5.0).min((TARGET_UP - since) * 5.0).clamp(0.0, 1.0);
    Some((at + Vec3::new((x + slides).clamp(-7.0, 7.0), TARGET_UP_THERE - 1.2 * (1.0 - up), z), up, friend))
}
/// How far the middle of one is over the button that begins it, once it is up.
const TARGET_UP_THERE: f32 = 0.45;
/// How wide one is, from its middle.
pub const TARGET_WIDE: f32 = 0.42;

impl Game {
    /// Today's number of whatever is counted for a place.
    pub fn did_today(&self, at: Vec3, kind: u8) -> u8 {
        let c = chunk_of(at);
        self.did.iter().find(|d| d.0 == (c.x, c.y, kind)).map_or(0, |d| d.1)
    }
    pub(super) fn set_today(&mut self, at: Vec3, kind: u8, n: u8) {
        let c = chunk_of(at);
        self.did.retain(|d| d.0 != (c.x, c.y, kind));
        self.did.push(((c.x, c.y, kind), n));
        self.tell(Tell::Did(self.did.clone()));
    }

    /// The list of today, how much each of it takes, and how much is done.
    pub fn todays(&self) -> [(Deed, u16, u16); 3] {
        let day = self.day();
        let done = if self.today.day == day + 1 { self.today.done } else { [0; 3] };
        let w = wants(self.places.world.seed, day);
        std::array::from_fn(|n| (w[n].0, w[n].1, done[n].min(w[n].1)))
    }

    /// The day has changed: a list that was not finished ends the row of days.
    pub(super) fn turns_over(&mut self) {
        let day = self.day() + 1;
        if self.today.day == day { return }
        let w = wants(self.places.world.seed, self.today.day.saturating_sub(1));
        let whole = self.today.day + 1 == day && self.today.done.iter().zip(w).all(|(d, w)| *d >= w.1);
        self.today = Today { day, done: [0; 3], streak: if whole { self.today.streak } else { 0 } };
        self.did.clear();
        self.tell(Tell::Today(self.today));
        self.tell(Tell::Did(Vec::new()));
    }

    /// Somebody did something that may be on the list.
    pub(super) fn did_deed(&mut self, what: Deed, many: u16) {
        if !self.keeps { return }
        self.turns_over();
        self.job_goes_on(what, many);
        let w = wants(self.places.world.seed, self.day());
        let Some(n) = w.iter().position(|w| w.0 == what) else { return };
        if self.today.done[n] >= w[n].1 { return }
        self.today.done[n] = self.today.done[n].saturating_add(many).min(w[n].1);
        let level = self.party_level();
        if self.today.done[n] >= w[n].1 {
            let whole = self.today.done.iter().zip(w).all(|(d, w)| *d >= w.1);
            self.tell(Tell::Paid { tokens: 20 + 3 * u16::from(level), learned: 50.0 + 10.0 * f32::from(level), words: format!("TODAY: {}", what.words(w[n].1)) });
            if whole {
                self.today.streak = self.today.streak.saturating_add(1);
                let least = if self.today.streak >= 3 { Rare::Great } else { Rare::Fine };
                let mut rng = self.rng.fork();
                let all: Vec<Who> = std::iter::once(self.me).chain(self.mates.iter().map(|m| m.id)).collect();
                for who in all { let t = thing(&mut rng, level, 2.0, least, None); self.tell_one(who, Tell::Give(Loot::Item(t))) }
                self.tell(Tell::Toast(if self.today.streak > 1 { format!("ALL THREE DONE, {} DAYS IN A ROW", self.today.streak) } else { "ALL THREE DONE. COME BACK TOMORROW FOR MORE.".into() }));
                let up: Vec<Vec3> = self.everybody().collect();
                for p in up { self.tell(Tell::Firework { at: p + Vec3::Y * 14.0 }) }
            }
        }
        self.tell(Tell::Today(self.today));
    }

    /// The same, for the tests.
    #[doc(hidden)]
    pub fn did_deed_for_test(&mut self, what: Deed) {
        self.did_deed(what, 1);
    }

    /// Somebody wants to begin something.
    pub fn begins(&mut self, what: Sport, at: Vec3) {
        if let Some(p) = &self.pastime { let w = match p.what { Sport::Race => "THERE IS A RACE ON", Sport::Range => "THE RANGE IS BUSY", Sport::Mast => "THERE IS A MAST TO HOLD FIRST", _ => "ONE GAME AT A TIME" }; self.tell(Tell::Toast(w.into())); return }
        let Some(at) = self.station_at(at, match what { Sport::Race => Station::Race, Sport::Range => Station::Range, Sport::Mast => Station::Mast, _ => Station::Speaker }) else { return };
        if what == Sport::Mast && self.opened(chunk_of(at), MAST) { return }
        let spoken = super::speaker::facts(what);
        // It is the loudspeaker that says what is played.
        if spoken.is_some() && self.asks(at) != what { return }
        let near: Vec<Who> = std::iter::once((self.me, self.hero.at)).chain(self.mates.iter().map(|m| (m.id, m.at))).filter(|w| w.1.distance(at) < JOINS).map(|w| w.0).collect();
        if near.is_empty() { return }
        let mut p = Pastime { what, at, t: -READY, entrants: near.into_iter().map(|who| Entrant { who, score: 0, time: None, wheels: false }).collect(), flat: 0, round: Default::default() };
        if let Some(f) = spoken {
            if !self.sets_up(&mut p) { self.tell(Tell::Toast("IT ONLY CRACKLES. TRY AGAIN.".into())); return }
            self.tell(Tell::Toast(format!("{}: {}", f.name, f.how)));
        }
        self.pastime = Some(p);
        self.mast_wave = MAST_WAVES * 0.4;
        if spoken.is_none() { self.tell(Tell::Toast(match what { Sport::Race => "FOLLOW THE ARROWS THROUGH THE RINGS. BY FOOT, CAR OR BIKE.", Sport::Range => "THE HOUSE PAYS FOR THE ROUNDS. DO NOT SHOOT GRANDMOTHER.", Sport::Mast => "IT WAKES. THEY WILL ALL HEAR IT. STAY CLOSE.", _ => "" }.into())); }
        self.tell(Tell::Cue { cue: if what == Sport::Mast { Cue::Start } else { Cue::Whistle }, at });
        self.show_pastime();
    }
    pub(super) fn show_pastime(&mut self) {
        self.tell(Tell::Pastime(self.pastime.clone()));
    }
    /// The one of its kind that is meant by somebody who stands beside it.
    pub(super) fn station_at(&mut self, at: Vec3, what: Station) -> Option<Vec3> {
        if !at.is_finite() || at.abs().max_element() > 1.0e6 { return None }
        if what == Station::Speaker && let Some(own) = self.own_speaker(at) { return Some(own) }
        self.places.chunk(chunk_of(at)).stations.iter().filter(|s| s.0 == what && s.1.distance(at) < 4.0).map(|s| s.1).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
    }
    /// A vault or a mast is open or awake.
    pub fn opened(&self, c: IVec2, what: u16) -> bool {
        if what == MAST { self.places.changed.get(&c).is_some_and(|k| k.opened.contains_key(&MAST)) } else { !self.can_open(c, what) }
    }
    /// The next ring for the one who plays here.
    pub fn next_ring(&self) -> Option<Vec3> {
        let p = self.pastime.as_ref().filter(|p| p.what == Sport::Race)?;
        let e = p.entrants.iter().find(|e| e.who == self.me && e.time.is_none())?;
        self.ring(e.score.max(0) as usize).map(|r| r.0)
    }
    /// One of the rings, on the ground there, and which way one goes through it.
    pub fn ring(&self, n: usize) -> Option<(Vec3, Vec2)> {
        let at = *self.rings.get(n)?;
        let from = if n == 0 { self.pastime.as_ref().map_or(at, |p| p.at) } else { self.rings[n - 1] };
        let to = self.rings.get(n + 1).copied().unwrap_or(at);
        // As the way runs there: from the one before it toward the one after. The first only looks ahead.
        let way = if n == 0 && to != at { xz(to - at) } else { xz(to - from) };
        Some((at.with_y(self.places.ground(at.x, at.z)), way.normalize_or(Vec2::Y)))
    }
    /// Rounds are free, for they are the house's.
    pub(super) fn on_the_house(&self) -> bool {
        self.pastime.as_ref().is_some_and(|p| p.what == Sport::Range && p.t > 0.0 && p.at.distance(self.hero.at) < 6.0)
    }
    /// A shot went that way: whether one of the targets was in it.
    pub(super) fn shoots_targets(&mut self, ends: &[(Vec3, Vec3)]) {
        let Some(p) = self.pastime.as_ref().filter(|p| p.what == Sport::Range && p.t > 0.0) else { return };
        let hit = (0..TARGETS).filter(|n| p.flat & 1 << n == 0).filter_map(|n| target(p.at, n, p.t).map(|t| (n, t.0))).find(|(_, at)| ends.iter().any(|(a, b)| { let d = *b - *a; let t = ((*at - *a).dot(d) / d.length_squared().max(1e-4)).clamp(0.0, 1.0); (*a + d * t).distance(*at) < TARGET_WIDE }));
        if let Some((n, _)) = hit { self.ask(Ask::Target { n }) }
    }
    pub(super) fn target_hit(&mut self, who: Who, n: u8) {
        let Some(p) = self.pastime.as_mut().filter(|p| p.what == Sport::Range && n < TARGETS && p.flat & 1 << n == 0) else { return };
        let Some((at, _, friend)) = target(p.at, n, p.t) else { return };
        let Some(e) = p.entrants.iter_mut().find(|e| e.who == who) else { return };
        p.flat |= 1 << n;
        e.score += if friend { -3 } else { 1 };
        self.tell(Tell::Target { at, friend, who });
        self.show_pastime();
    }

    pub(super) fn pastimes_step(&mut self, dt: f32) {
        if let Some((_, t)) = &mut self.rolled { *t += dt; if *t > 5.0 { self.rolled = None } }
        self.wheels.retain_mut(|w| { w.1 -= dt; w.1 > 0.0 });
        if let Some(p) = &mut self.pot { p.left -= dt }
        self.hoard_glint += dt;
        if let Some(p) = &mut self.pastime {
            // The clock runs by itself where it is watched; only what changes is told.
            let was = p.t;
            if p.what != Sport::Mast || p.t < 0.0 || self.mast_held { p.t += dt }
            let (now, at) = (p.t, p.at);
            if now < 0.0 && was.ceil() != now.ceil() || was < 0.0 && now >= 0.0 { self.news.push(News::CueAt(if now >= 0.0 { Cue::Whistle } else { Cue::Beep }, at)) }
        }
        self.plays_along(dt);
        if !self.keeps { return }
        if self.steps.is_multiple_of(60) { self.turns_over(); self.speakers_call(dt * 60.0) }
        if self.pot.as_ref().is_some_and(|p| p.left <= 0.0) { self.dice_fall() }
        if self.steps.is_multiple_of(6) { self.runs_pastime(dt * 6.0) }
    }

    fn runs_pastime(&mut self, dt: f32) {
        let Some(mut p) = self.pastime.clone() else { return };
        // Whoever has gone home takes no part any more.
        let here: Vec<Who> = std::iter::once(self.me).chain(self.mates.iter().map(|m| m.id)).collect();
        p.entrants.retain(|e| here.contains(&e.who));
        if p.t < 0.0 { return }
        match p.what {
            Sport::Race => {
                let mut news = false;
                for e in &mut p.entrants {
                    let at = self.of(e.who);
                    let wheels = if e.who == self.me { self.hero.seat.is_some() } else { self.mates.iter().any(|m| m.id == e.who && m.pose.seat.is_some()) };
                    e.wheels |= wheels;
                    if e.time.is_some() { continue }
                    if self.rings.get(e.score as usize).is_some_and(|r| xz(*r).distance(xz(at)) < RING_WIDE + if wheels { 1.5 } else { 0.0 }) {
                        e.score += 1;
                        news = true;
                        if e.score as usize >= self.rings.len() { e.time = Some(p.t) }
                    }
                }
                let over = p.t > RACE_ENDS || p.entrants.iter().all(|e| e.time.is_some() || self.rings.get(e.score as usize).is_none_or(|r| xz(*r).distance(xz(self.of(e.who))) > LEFT_RACE));
                self.pastime = Some(p.clone());
                if over { self.race_over(&p) } else if news { self.show_pastime() }
            }
            Sport::Range => {
                let over = p.t > f32::from(TARGETS) * TARGET_EVERY + TARGET_UP || p.entrants.iter().all(|e| self.of(e.who).distance(p.at) > 40.0);
                self.pastime = Some(p.clone());
                if over { self.range_over(&p) }
            }
            Sport::Mast => self.holds_mast(p, dt),
            _ => self.runs_round(p, dt),
        }
    }

    pub(super) fn ends_pastime(&mut self) {
        self.pastime = None;
        self.show_pastime();
    }

    /// Pays for a medal what is more than the one they had here today already.
    pub(super) fn pays_medal(&mut self, who: Who, at: Vec3, what: Sport, got: u8, words: String) {
        let key = what as u8 + EACH * (who + 1);
        let had = self.did_today(at, key);
        let level = f32::from(level_at(xz(at)));
        let worth = |n: u8| [0.0, 15.0, 32.0, 60.0][usize::from(n)] * (1.0 + 0.06 * level);
        let more = (worth(got) - worth(had)).max(0.0);
        if got > had {
            self.set_today(at, key, got);
            self.tell_one(who, Tell::Paid { tokens: more as u16, learned: more * 1.5, words });
            if got == 3 { let mut rng = self.rng.fork(); let t = thing(&mut rng, (level as u8).max(1), 1.5, Rare::Good, None); self.tell_one(who, Tell::Give(Loot::Item(t))) }
        } else { self.tell_one(who, Tell::Toast(words)) }
    }

    fn race_over(&mut self, p: &Pastime) {
        let long = length(crossing(p.at), &self.rings);
        let mut order: Vec<Entrant> = p.entrants.clone();
        order.sort_by(|a, b| a.time.unwrap_or(f32::MAX).total_cmp(&b.time.unwrap_or(f32::MAX)));
        let mut any = false;
        for (n, e) in order.iter().enumerate() {
            let Some(t) = e.time else { self.tell_one(e.who, Tell::Toast("OUT OF TIME".into())); continue };
            let got = medal_for(long / t.max(1.0), e.wheels);
            any |= got > 0;
            let place = if order.len() > 1 { format!("{}. ", n + 1) } else { String::new() };
            self.pays_medal(e.who, p.at, Sport::Race, got, format!("{place}{} IN {t:.1} SECONDS", medal(got)));
        }
        if order.len() > 1 && let Some(w) = order.first().filter(|w| w.time.is_some()) { let name = self.name_of(w.who); self.tell(Tell::Toast(format!("{name} WINS"))) }
        self.tell(Tell::Cue { cue: if any { Cue::Cheer } else { Cue::Whistle }, at: p.at });
        if any { self.did_deed(Deed::Race, 1); self.tell(Tell::Firework { at: p.at + Vec3::Y * 15.0 }) }
        self.ends_pastime();
    }

    fn range_over(&mut self, p: &Pastime) {
        let hits: i16 = p.entrants.iter().map(|e| e.score).sum();
        let got = HITS.iter().filter(|h| hits >= **h).count() as u8;
        for e in &p.entrants { self.pays_medal(e.who, p.at, Sport::Range, got, format!("{}: {hits} HITS{}", medal(got), if p.entrants.len() > 1 { format!(", {} OF THEM YOURS", e.score) } else { String::new() })) }
        self.tell(Tell::Cue { cue: if got > 0 { Cue::Cheer } else { Cue::Whistle }, at: p.at });
        if got > 0 { self.did_deed(Deed::Shoot, 1) }
        self.ends_pastime();
    }

    fn holds_mast(&mut self, p: Pastime, dt: f32) {
        let stands = |r: f32, g: &Game| std::iter::once((g.hero.at, g.hero.down.is_some())).chain(g.mates.iter().map(|m| (m.at, m.down))).filter(|(at, down)| !down && at.distance(p.at) < r).count();
        let near = stands(MAST_NEAR, self);
        if stands(MAST_LEFT, self) == 0 { self.tell(Tell::Toast("THE MAST GOES QUIET AGAIN".into())); self.ends_pastime(); return }
        let held = near > 0;
        if held != self.mast_held { self.mast_held = held; self.tell(Tell::Held(held)); self.show_pastime() }
        self.mast_wave -= dt;
        if self.mast_wave <= 0.0 {
            self.mast_wave = MAST_WAVES;
            let many = 2 + near + (p.t / 30.0) as usize;
            let before = self.foes.len();
            self.wave(p.at, many, 24.0, 44.0);
            // They came for the noise, and carry nothing.
            for f in self.foes.iter_mut().skip(before) { (f.mood, f.mind.goal) = (Mood::Hunt, Some(p.at)) }
            self.tell(Tell::Cue { cue: Cue::Horn, at: p.at + Vec3::Y * 12.0 });
        }
        self.pastime = Some(p.clone());
        if p.t < MAST_SECONDS { return }
        let c = chunk_of(p.at);
        let day = self.day();
        self.change(c, |k| { k.opened.insert(MAST, day); });
        let (chunks, found) = self.mast_shows(c);
        let many = found.len();
        self.tell(Tell::Seen { chunks, found });
        self.reward(p.at, 1 + self.players(), Rare::Fine);
        let level = f32::from(level_at(xz(p.at)));
        self.tell(Tell::Paid { tokens: 30, learned: 90.0 + 14.0 * level, words: format!("THE MAST SPEAKS: {many} PLACES") });
        self.tell(Tell::Cue { cue: Cue::Good, at: p.at });
        self.tell(Tell::Firework { at: p.at + Vec3::Y * 26.0 });
        self.did_deed(Deed::Mast, 1);
        self.ends_pastime();
    }

    /// What can be heard of from up there: the land round about, and what is on it.
    pub fn mast_shows(&self, c: IVec2) -> (Vec<IVec2>, Vec<Known>) {
        let world = self.places.world;
        let mut chunks = Vec::new();
        let mut found = Vec::new();
        for x in -MAST_SEES..=MAST_SEES { for z in -MAST_SEES..=MAST_SEES {
            if x * x + z * z > MAST_SEES * MAST_SEES { continue }
            let at = c + IVec2::new(x, z);
            chunks.push(at);
            if self.known.iter().any(|k| k.at == at) { continue }
            if let Some((name, what)) = make::hearsay(&world, at) { let m = super::world::middle_of(at); found.push(Known { at, name, what, spot: Vec3::new(m.x, 0.0, m.y) }) }
        } }
        (chunks, found)
    }

    // ---- A magnet on a rope ----

    /// Whether anything is left down there today.
    pub fn casts_left(&self, at: Vec3) -> u8 {
        (CASTS * self.players() as u8).saturating_sub(self.did_today(at, CAST))
    }
    pub(super) fn casts(&mut self, _who: Who, at: Vec3, well: f32) {
        let Some(at) = self.station_at(at, Station::Magnet) else { return };
        if self.casts_left(at) == 0 { return }
        let n = self.did_today(at, CAST) + 1;
        self.set_today(at, CAST, n);
        self.did_deed(Deed::Fish, 1);
        self.tell(Tell::Cue { cue: Cue::Splash, at });
        let level = level_at(xz(at)).max(1);
        let mut rng = self.rng.fork();
        let up = at + Vec3::Y * 0.3;
        let chance = rng.unit() + 0.12 * (well - 0.6);
        let what = match chance {
            c if c < 0.06 => {
                // It was not letting go because it was holding on.
                let from = at + Vec3::new(1.2, 0.0, 1.2);
                let f = self.comes_by(super::arrive::Comes::Out, Kind::Tick, level, from);
                (f.mood, f.mind.goal) = (Mood::Hunt, Some(at));
                self.tell(Tell::Toast("SOMETHING HOLDS ON TO THE OTHER END".into()));
                return;
            }
            c if c < 0.14 => { self.tell(Tell::Toast("A BOOT. THERE IS A FOOT IN IT.".into())); Loot::Heap(heap(Stuff::Cloth, 1)) }
            c if c < 0.44 => Loot::Heap(heap(*rng.pick(&[Stuff::Scrap, Stuff::Wire, Stuff::Parts]).unwrap_or(&Stuff::Scrap), 2 + rng.below(4) as u16)),
            c if c < 0.64 => Loot::Heap(heap(*rng.pick(&[Stuff::Light, Stuff::Heavy, Stuff::Shell]).unwrap_or(&Stuff::Light), 6 + rng.below(9) as u16)),
            c if c < 0.76 => Loot::Heap(heap(Stuff::Token, 8 + rng.below(14) as u16 + u16::from(level))),
            c if c < 0.90 && self.hoards.len() < MOST_HOARDS => { self.finds_map(at); return }
            _ => Loot::Item(thing(&mut rng, level, 1.4, Rare::Plain, None)),
        };
        self.throw(what, up, 1.6);
    }

    // ---- What is buried ----

    /// Somebody has a map: something is buried somewhere.
    pub(super) fn finds_map(&mut self, from: Vec3) {
        if self.hoards.len() >= MOST_HOARDS { return }
        for n in 0..60 {
            let (a, r) = (self.rng.range(0.0, TAU), self.rng.range(HOARD_FAR.0, HOARD_FAR.1));
            let p = Vec2::new(from.x + a.cos() * r, from.z + a.sin() * r);
            let c = chunk_of(Vec3::new(p.x, 0.0, p.y));
            let world = self.places.world;
            // Out of town if it can be, and nowhere people live.
            if world.land(c).urban() && n < 45 || Self::in_sanctuary(Vec3::new(p.x, 0.0, p.y)) || c == super::fairground::AT || c == super::pit::AT { continue }
            if world.roads_near(p).iter().any(|d| *d < 8.0) || world.rail(c) { continue }
            let k = self.places.chunk(c);
            let at = Vec3::new(p.x, self.places.ground(p.x, p.y), p.y);
            if at.y < -2.0 || k.home(at + Vec3::Y * 0.5).is_some() || k.people.len() > 2 || self.places.blocked(at + Vec3::Y * 0.1, 0.9, 1.6).is_some() { continue }
            self.hoards.push(at);
            self.tell(Tell::Hoards(self.hoards.clone()));
            self.tell(Tell::Rises { at: from, good: true });
            self.tell(Tell::Toast("A MAP! SOMETHING IS BURIED. LOOK FOR THE CROSS.".into()));
            self.tell(Tell::Cue { cue: Cue::Page, at: from });
            return;
        }
    }
    pub(super) fn digs_up(&mut self, _who: Who, at: Vec3) {
        let Some(n) = self.hoards.iter().position(|h| h.distance(at) < 3.0) else { return };
        let at = self.hoards.remove(n);
        self.tell(Tell::Hoards(self.hoards.clone()));
        self.tell(Tell::Cue { cue: Cue::Chest, at });
        self.reward(at, 1 + self.players(), Rare::Fine);
        self.did_deed(Deed::Dig, 1);
        self.tell(Tell::Rises { at, good: true });
        if self.rng.chance(0.35) {
            self.tell(Tell::Toast("IT WAS NOT ONLY YOUR MAP".into()));
            self.wave(at, 2 + self.players(), 22.0, 40.0);
        }
    }

    // ---- Doors that want two ----

    pub(super) fn turns_wheel(&mut self, who: Who, at: Vec3) {
        let Some(at) = self.station_at(at, Station::Wheel) else { return };
        let c = chunk_of(at);
        if self.opened(c, VAULT) { return }
        let together = self.everybody().filter(|p| p.distance(at) < 40.0).count() > 1;
        self.tell(Tell::Cue { cue: Cue::Rack, at });
        let other = self.wheels.iter().find(|w| w.0.distance(at) > 1.0 && chunk_of(w.0) == c && (!together || w.2 != who)).map(|w| w.0);
        let Some(other) = other else {
            self.wheels.retain(|w| w.0.distance(at) > 1.0);
            self.tell(Tell::Wheel { at, left: if together { WHEEL_TOGETHER } else { WHEEL_ALONE }, who });
            return;
        };
        let day = self.day();
        self.change(c, |k| { k.opened.insert(VAULT, day); });
        let door = (at + other) / 2.0;
        self.tell(Tell::Cue { cue: Cue::Vault, at: door });
        self.reward(door + Vec3::Z * 1.6, 2 + self.players(), Rare::Fine);
        let level = f32::from(level_at(xz(at)));
        self.tell(Tell::Paid { tokens: 0, learned: 70.0 + 10.0 * level, words: "THE VAULT IS OPEN".into() });
        self.did_deed(Deed::Vault, 1);
    }

    // ---- Dice ----

    pub(super) fn stakes(&mut self, who: Who, at: Vec3) {
        let stake = vec![heap(Stuff::Token, STAKE)];
        let Some(at) = self.station_at(at, Station::Dice) else { self.tell_one(who, Tell::Refund(stake)); return };
        let friends = self.everybody().filter(|p| p.distance(at) < 12.0).count() > 1;
        let p = self.pot.get_or_insert(Pot { at, left: DICE_WAIT[usize::from(friends)], who: Vec::new() });
        if p.who.contains(&who) || p.at.distance(at) > 1.0 { self.tell_one(who, Tell::Refund(stake)); return }
        p.who.push(who);
        // Nobody else to wait for.
        if p.who.len() > self.mates.len() { p.left = p.left.min(DICE_WAIT[0]) }
        let p = self.pot.clone();
        self.tell(Tell::Pot(p));
        self.tell(Tell::Cue { cue: Cue::Coin, at });
    }
    fn dice_fall(&mut self) {
        let Some(p) = self.pot.take() else { return };
        self.tell(Tell::Pot(None));
        let mut in_it: Vec<Option<Who>> = p.who.iter().map(|w| Some(*w)).collect();
        if in_it.len() < 2 { in_it.push(None) }
        let pot = STAKE * in_it.len() as u16;
        // Thrown again until somebody has more than everybody else.
        let (throws, winner) = loop {
            let throws: Vec<(Option<Who>, [u8; 2])> = in_it.iter().map(|w| (*w, [1 + self.rng.below(6) as u8, 1 + self.rng.below(6) as u8])).collect();
            let most = throws.iter().map(|t| t.1[0] + t.1[1]).max().unwrap_or(0);
            let mut best = throws.iter().filter(|t| t.1[0] + t.1[1] == most);
            if let (Some(w), None) = (best.next(), best.next()) { let w = w.0; break (throws, w) }
        };
        self.did_deed(Deed::Dice, 1);
        self.tell(Tell::Rolled(Rolled { at: p.at, throws, winner, pot }));
    }

    /// What is told of all this.
    pub(super) fn hears_pastime(&mut self, tell: Tell) {
        match tell {
            Tell::Pastime(p) => {
                let new = self.pastime.is_none() || self.rings.is_empty();
                if let Some(p) = &p {
                    if new && (p.what == Sport::Race || super::speaker::facts(p.what).is_some_and(|f| f.streets)) { self.rings = course(&self.places.world, crossing(p.at)); }
                    let score = |q: &Pastime| q.entrants.iter().find(|e| e.who == self.me).map_or(0, |e| e.score);
                    if p.what == Sport::Race && score(p) > 0 && self.pastime.as_ref().is_some_and(|w| score(w) < score(p)) && let Some((at, _)) = self.ring(score(p) as usize - 1) { self.news.push(News::Through(at + Vec3::Y * 2.0)) }
                    // On the machine that keeps it, it is there already.
                } else { self.rings.clear() }
                if let (Some(p), true) = (&p, new) && !self.keeps { self.mast_held = p.what == Sport::Mast }
                self.pastime = p;
            }
            Tell::Held(h) => self.mast_held = h,
            Tell::Target { at, friend, who } => self.news.push(News::Target { at, friend, mine: who == self.me }),
            Tell::Firework { at } => self.news.push(News::Firework(at)),
            Tell::Hoards(h) => self.hoards = h,
            Tell::Wheel { at, left, who } => {
                self.wheels.retain(|w| w.0.distance(at) > 1.0);
                self.wheels.push((at, left, who));
                if self.hero.at.distance(at) < 40.0 { self.toast(if self.mates.is_empty() { "NOW THE OTHER ONE. RUN!" } else { "ONE WHEEL HOLDS. THE OTHER, NOW!" }) }
            }
            Tell::Pot(p) => self.pot = p,
            Tell::Rolled(r) => {
                if r.winner == Some(self.me) { self.pockets(&[heap(Stuff::Token, r.pot)]) }
                self.news.push(News::CueAt(Cue::Rolls, r.at));
                self.news.push(News::Rolled { won: r.throws.iter().any(|t| t.0 == Some(self.me)).then_some(r.winner == Some(self.me)), pot: r.pot, at: r.at });
                self.rolled = Some((r, 0.0));
            }
            Tell::Today(t) => { if t != self.today && self.today.day == t.day { self.news.push(News::Today) } self.today = t }
            Tell::Did(d) => self.did = d,
            _ => {}
        }
    }
    /// All of it, for somebody who has just come.
    pub(super) fn pastimes_now(&self) -> Vec<Tell> {
        let mut all = vec![Tell::Hoards(self.hoards.clone()), Tell::Today(self.today), Tell::Did(self.did.clone()), Tell::Pot(self.pot.clone()), Tell::Ball(self.ball)];
        if self.pastime.is_some() { all.push(Tell::Pastime(self.pastime.clone())) }
        all
    }

    /// Something of this is begun or done by the one who stands there.
    pub(super) fn at_pastime(&mut self, s: Station, at: Vec3) {
        match s {
            Station::Race => self.ask(Ask::Begin { what: Sport::Race, at }),
            Station::Range => self.ask(Ask::Begin { what: Sport::Range, at }),
            Station::Mast => self.ask(Ask::Begin { what: Sport::Mast, at }),
            Station::Halt => { if let Some((_, rows)) = self.timetable() { self.toast(rows.join(".  ")) } self.cue(Cue::Page) }
            Station::Speaker => { let what = self.asks(at); self.ask(Ask::Begin { what, at }) }
            Station::Magnet => if self.casts_left(at) > 0 { self.cue(Cue::Splash); self.begin(Doing::Fish(at)) } else { self.toast("NOTHING LEFT DOWN THERE TODAY"); self.cue(Cue::Deny) },
            Station::Wheel => { self.hero.shake = self.hero.shake.max(0.1); self.ask(Ask::Wheel { at }) }
            Station::Dice => {
                let stake = [heap(Stuff::Token, STAKE)];
                if self.pot.as_ref().is_some_and(|p| p.who.contains(&self.me)) { return }
                if self.hero.life.bag.pay(&stake) { self.ask(Ask::Dice { at }) } else { self.lack(&stake) }
            }
            Station::Ride => self.boards(),
            Station::Firework => {
                let cost = [heap(Stuff::Token, super::fairground::FIREWORK)];
                if self.hero.life.bag.pay(&cost) { self.ask(Ask::Firework { at }) } else { self.lack(&cost) }
            }
            _ => {}
        }
    }
    /// What the button would do there.
    pub(super) fn pastime_words(&self, s: Station, at: Vec3) -> Option<String> {
        let c = chunk_of(at);
        Some(match s {
            Station::Race | Station::Range | Station::Mast | Station::Speaker if self.pastime.is_some() => return None,
            Station::Halt => "READ THE TIMES".into(),
            Station::Race => "START THE RACE".into(),
            Station::Speaker => format!("PLAY {}", super::speaker::facts(self.asks(at))?.name),
            Station::Range => "START THE TARGETS".into(),
            Station::Mast => if self.opened(c, MAST) { return None } else { "WAKE THE MAST. THEY WILL COME.".into() },
            Station::Magnet => match self.casts_left(at) { 0 => "NOTHING LEFT TODAY".into(), n => format!("THROW THE MAGNET IN ({n} LEFT)") },
            Station::Wheel => if self.opened(c, VAULT) || self.wheels.iter().any(|w| w.0.distance(at) < 1.0) { return None } else { "TURN THE WHEEL".into() },
            Station::Dice => match &self.pot { Some(p) if p.who.contains(&self.me) => return None, _ => format!("THROW THE DICE. {STAKE} TOKENS") },
            Station::Ride => "TAKE A SEAT".into(),
            Station::Firework => format!("LIGHT ONE. {} TOKENS", super::fairground::FIREWORK),
            _ => return None,
        })
    }
    /// The steady hand is done with it.
    pub(super) fn pastime_done(&mut self, job: Doing, well: f32) {
        match job {
            Doing::Fish(at) => { self.learn(Skill::Scavenging, 6.0); self.ask(Ask::Fish { at, well }) }
            Doing::Dig(at) => { self.learn(Skill::Scavenging, 14.0); self.ask(Ask::Dig { at }) }
            _ => {}
        }
    }
    /// The place on the map a chunk is because of what there is to do in it.
    pub(super) fn worth_a_visit(&self, c: IVec2) -> Option<(String, Place, Vec3)> {
        let k = self.places.made.get(&c)?;
        k.stations.iter().find_map(|(s, at)| Some(match s {
            Station::Race => ("A RACE".into(), Place::Race, *at),
            Station::Halt => (super::train::halt_name(&self.places.world, c), Place::Halt, super::train::platform(c, true)),
            Station::Speaker => ("A LOUDSPEAKER".into(), Place::Speaker, *at),
            Station::Range => ("SHOOTING RANGE".into(), Place::Range, *at),
            Station::Mast => ("RADIO MAST".into(), Place::Mast, *at),
            Station::Wheel => ("A VAULT".into(), Place::Vault, *at),
            _ => return None,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_has_three_things_and_they_differ() {
        let mut seen = std::collections::HashSet::new();
        for day in 0..60 {
            let w = wants(9, day);
            assert_eq!(w, wants(9, day));
            assert!(w.iter().all(|w| w.1 > 0 && w.0.words(w.1).len() < 40));
            for x in w { seen.insert(x.0 as u8); }
        }
        assert_eq!(seen.len(), 14);
    }

    #[test]
    fn a_race_goes_along_one_smooth_way() {
        for seed in [1, 5, 9] {
            let w = World::new(seed);
            for from in [super::super::fairground::AT, IVec2::new(16, 3), IVec2::new(16, 8), IVec2::new(-24, 5)] {
                let r = course(&w, from);
                assert!((4..=40).contains(&r.len()), "{from}: {}", r.len());
                // From one to the next nobody has to turn farther than a car does in that time, and none is off the road.
                let ways: Vec<Vec2> = r.windows(2).map(|p| xz(p[1] - p[0]).normalize()).collect();
                let sharpest = ways.windows(2).map(|w| w[0].angle_to(w[1]).abs()).fold(0.0, f32::max);
                assert!(sharpest < 1.1, "{from}: a turn of {sharpest}");
                for p in &r { // Streets of a town run between its squares, highways wind.
                    let street = |v: f32| (v / CHUNK - (v / CHUNK).round()).abs() * CHUNK;
                    let off = w.roads_near(xz(*p)).into_iter().chain([street(p.x), street(p.z)]).fold(f32::MAX, f32::min); assert!(off < super::super::world::ROAD_HALF + 1.0, "{from}: a ring {off} m from the middle of a road") }
                let apart: Vec<f32> = r.windows(2).map(|p| p[0].distance(p[1])).collect();
                assert!(apart.iter().all(|d| (13.0..25.0).contains(d)), "{from}: {apart:?}");
                let long = length(from, &r);
                assert!((120.0..900.0).contains(&long), "{from}: {long}");
            }
        }
    }

    #[test]
    fn targets_come_up_one_after_the_other() {
        let at = Vec3::new(10.0, 0.0, 10.0);
        for n in 0..TARGETS {
            let t = f32::from(n) * TARGET_EVERY;
            assert!(target(at, n, t - 0.1).is_none());
            let (p, up, _) = target(at, n, t + 1.0).unwrap();
            assert!(up == 1.0 && p.z < at.z - 5.0 && (p.x - at.x).abs() <= 7.0);
        }
        let friends = (0..TARGETS).filter(|n| n % 6 == 4).count() as i16;
        assert!(HITS[0] <= i16::from(TARGETS) - friends, "gold can be had");
    }
}
