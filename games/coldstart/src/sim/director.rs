//! What is out there tonight: who stands in which room, who comes out of the dark, and what happens on
//! the road. Everything here is only done by the one who keeps the world.

use super::{
    arrive::Comes,
    body::{toward, xz},
    car::Car,
    foe::{Foe, Heel, Mood, Side},
    game::{Ask, Blow, Game, Phase, Shot, ShotKind, Tell, Who, Whose},
    loot::Loot,
    story::{Errand, Quest},
    chunk::CarKind,
    world::{chunk_of, chunk_seed, level_at},
};
use crate::data::{
    cues::Cue,
    foes::{Habit, Kind, Twist, who_walks},
    happenings::{HAPPENINGS, Happening, Prop, Turn, not_people, pick, turned, wanted},
    nights::Night,
    lore::NOTES,
    stuff::{Element, Rare, Stuff, heap},
};
use glam::{IVec2, Vec2, Vec3};
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, f32::consts::TAU};

/// The most that are about at once.
pub const MOST_FOES: usize = 44;
/// Metres from which a parade comes at the most.
const PARADE_FROM: i32 = 70;
/// Squares of land to all sides whose cars are there: as far as anybody sees.
const CARS_FROM: i32 = 2;
/// How often a place for a car is looked for.
const CAR_TRIES: usize = 60;
/// How often a place for something to happen is looked for.
const EVENT_TRIES: usize = 20;
/// How near a chunk has to be for whoever lives in it to be there, and how far off they are let go.
const WAKES: f32 = 62.0;
const LETS_GO: f32 = 150.0;
/// How often one of the [`HAPPENINGS`] is drawn again when it was here lately.
const DRAWS: usize = 14;
/// Steps between one thing falling from the sky and the next.
const RAIN_EVERY: u64 = 40;
/// How many of the falling stars have a piece of the sun in them.
const STAR_EMBER: f32 = 0.02;
/// Days until somebody has moved in again.
const EMPTY_FOR: u32 = 3;
/// The day up to which a place is empty that somebody has cleared: there is none so late.
const FOR_GOOD: u32 = u32::MAX - EMPTY_FOR;
/// Metres from everybody at which somebody who goes along has been left behind and goes home, metres from a car at
/// which they get in, and steps between two looks at it.
const LEFT_BEHIND: f32 = 70.0;
const GETS_IN: f32 = 2.6;
const FRIENDS_EVERY: u64 = 6;
/// How tall one may be to fit in a seat, in metres.
const SITS_TALL: f32 = 2.1;
/// How near somebody on their feet has to stay to what is held out for.
const HOLDS_WITHIN: f32 = 45.0;
/// Seconds outside until one as tall as a house comes by for the first time, and after that; metres from which it comes, how far past
/// somebody it means to go, and how far to the side of them.
const CRIER_FIRST: (f32, f32) = (420.0, 780.0);
const CRIER_AGAIN: (f32, f32) = (900.0, 1500.0);
const CRIER_FROM: (f32, f32) = (85.0, 125.0);
const CRIER_ON: f32 = 45.0;
const CRIER_BESIDE: f32 = 24.0;
/// Seconds something by the road waits for somebody, for as long as they are near, and how it says that it is over.
const EVENT_WAITS: f32 = 260.0;
const WAITED: &str = "NOBODY CAME. IT HAS WAITED LONG ENOUGH.";
/// Metres from everybody at which the nearest and the furthest of those who are called begin; how far off somebody has to
/// be for one to be put into a room; and how many places are tried.
const COMES_FROM: (f32, f32) = (50.0, 85.0);
const ROOMS_FROM: f32 = 32.0;
const LOOKS_FOR_A_PLACE: usize = 32;
/// Metres from the middle of the rails at which nothing waits, and those one thing keeps from the next.
const OFF_THE_RAILS: f32 = 8.5;
const EVENTS_APART: f32 = 16.0;
/// How much higher or lower (m) the ground may be this far to the sides (m) of where something stands.
const LEVEL: (f32, f32) = (0.9, 1.2);
/// Steps between one wail of an alarm and the next: as long as the siren lasts.
const ALARM_EVERY: u64 = 60 * 11 / 2;

/// How many levels whoever sits on top of a tower is above what is round it.
const GREAT_ABOVE: u8 = 2;

/// What the director keeps in mind.
#[derive(Default)]
pub struct Director {
    /// On which day who lives in a chunk was last put there.
    filled: HashMap<IVec2, u32>,
    /// Who sits at the top of a tower: nobody, when they were let go alive and have to come back.
    thrones: HashMap<IVec2, Option<u32>>,
    /// Those who hold the floor of a tower that is fought for now.
    pub(super) garrisons: super::garrison::Garrisons,
    /// Who lives in each chunk and is still to be dealt with: when the last of them has fallen, nobody moves in there again.
    lives: HashMap<IVec2, Vec<u32>>,
    cars: HashMap<IVec2, bool>,
    next_wave: f32,
    /// Called by a scream: where, and how many.
    pub owed: Vec<(Vec3, usize)>,
    pub run_over: Vec<(u32, u64)>,
    /// How far the ice has given way under each car that stands on some: 1 is through.
    pub ice: HashMap<u32, f32>,
    day: Option<u32>,
    /// Those a nurse would see to, this step.
    pub wounded: Vec<(u32, Vec3)>,
    /// Seconds each of [`Game::events`] has waited for somebody.
    waited: HashMap<u32, f32>,
    /// Seconds to the next star, and to the next knock on a quiet night.
    next_star: f32,
    /// Seconds outside, further out, until the Crier comes by again; nought until that is known.
    next_crier: f32,
    /// Which of them it was the last time.
    last_giant: Option<Kind>,
}

/// How far one of them has got.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stage {
    Waits,
    /// Seconds until it goes off, or has to be held out for.
    Runs(f32),
    /// A light somewhere else, and seconds to be there.
    Race(f32),
    Over(f32),
}

/// Something that happens.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Event {
    pub id: u32,
    /// Which of [`HAPPENINGS`], which turn it takes, and which of its calls is heard.
    pub what: u8,
    pub turn: Turn,
    pub call: u8,
    pub at: Vec3,
    pub yaw: f32,
    pub stage: Stage,
    pub goal: Vec3,
}

impl Event {
    pub fn facts(&self) -> &'static Happening {
        &HAPPENINGS[usize::from(self.what) % HAPPENINGS.len()]
    }
    pub fn waits(&self) -> bool {
        self.stage == Stage::Waits
    }
    pub fn calls(&self) -> &'static str {
        let c = self.facts().calls;
        c[usize::from(self.call) % c.len()]
    }
    /// How it makes itself heard while it waits.
    pub fn cue(&self) -> Cue {
        self.facts().cue()
    }
}

impl Game {
    pub(super) fn direct(&mut self, dt: f32) {
        self.events_step(dt);
        self.encounters_step(dt);
        self.dangers_strike();
        if !self.steps.is_multiple_of(20) { return }
        let dt = dt * 20.0;
        if self.director.day != Some(self.day()) {
            if self.director.day.is_some() { self.ripen() }
            self.director.day = Some(self.day());
        }
        self.fill();
        self.garrisons();
        self.bring_cars();
        self.let_go();
        for (at, many) in std::mem::take(&mut self.director.owed) { self.wave(at, many, 26.0, 40.0) }
        self.night(dt);
        self.giant_comes(dt);
        self.pace_step(dt);
    }

    /// Those who live in the places near enough.
    fn fill(&mut self) {
        let day = self.day();
        let near: Vec<IVec2> = self.everybody().flat_map(|p| { let c = chunk_of(p); (-1..=1).flat_map(move |x| (-1..=1).map(move |z| c + IVec2::new(x, z))) }).filter(|c| {
            let lo = c.as_vec2() * 64.0;
            (self.director.filled.get(c) != Some(&day) || self.director.thrones.get(c) == Some(&None)) && self.everybody().any(|p| { let p = xz(p); (p - p.clamp(lo, lo + 64.0)).length() < WAKES - 20.0 })
        }).collect();
        for c in near {
            let first = !self.director.filled.contains_key(&c);
            let only_the_great = self.director.filled.get(&c) == Some(&day);
            self.director.filled.insert(c, day);
            let chunk = self.places.chunk(c);
            if c == super::pit::AT || chunk.land.name() == "KINDLING" || chunk.people.len() > 3 { continue }
            let quiet = self.places.changed.get(&c).and_then(|k| k.quiet).is_some_and(|q| day < q.saturating_add(EMPTY_FOR));
            // Whoever cleared it out is not to do it again.
            if self.is_cleared(c) { continue }
            let mut rng = Rng::new(chunk_seed(self.places.world.seed ^ u64::from(day), c));
            let level = chunk.level;
            let from = self.foes.len();
            let curfew = self.phase().curfew();
            let near_someone = |g: &Self, p: Vec3, r: f32| g.everybody().any(|e| e.distance(p) < r);
            if let Some(t) = chunk.throne && !quiet && self.quests.iter().all(|q| q.at.distance(t) > 12.0) && !near_someone(self, t, 12.0) && !self.sits(c) {
                let kind = if chunk.home(t).is_some_and(|h| h.1.sort == super::build::Sort::Hotel) || rng.chance(0.4) { Kind::Concierge } else { Kind::Foreman };
                let boss = self.comes_in(kind, level + GREAT_ABOVE, t);
                boss.mind.goal = None;
                let id = boss.id;
                self.director.thrones.insert(c, Some(id));
                self.holds_tower(c);
            }
            if only_the_great { self.live_there(c, from); continue }
            let homes = chunk.homes.iter().filter(|h| h.tower).count();
            let share = if quiet { 0.06 } else if first { 0.24 } else { 0.14 } + 0.012 * f32::from(level.min(12));
            for l in &chunk.lairs {
                let tower = chunk.home(*l).is_some_and(|h| h.1.tower);
                if !rng.chance(share * if tower && homes > 0 { 0.8 } else { 1.0 }) || self.foes.len() >= MOST_FOES - 8 || near_someone(self, *l, ROOMS_FROM) || self.witnessed(*l) { continue }
                let kind = loop { let k = who_walks(level, curfew, rng.unit()); if k.fits() { break k } };
                self.put(kind, level, *l, &mut rng);
            }
            for l in &chunk.open {
                if !rng.chance(share * 1.15) || self.foes.len() >= MOST_FOES - 6 || near_someone(self, *l, COMES_FROM.0) { continue }
                let kind = who_walks(level, curfew, rng.unit());
                // Behind something, or not at all: a street that is looked at stays as it is.
                if let Some(l) = Some(*l).filter(|l| !self.could_see(*l)) { self.put(kind, level, l, &mut rng) }
            }
            self.live_there(c, from);
        }
    }

    /// Whether everybody who lived there has fallen.
    pub fn is_cleared(&self, c: IVec2) -> bool {
        self.places.changed.get(&c).and_then(|k| k.quiet) == Some(FOR_GOOD)
    }
    /// All from that one on live there.
    fn live_there(&mut self, c: IVec2, from: usize) {
        let new: Vec<u32> = self.foes[from..].iter().map(|f| f.id).collect();
        if !new.is_empty() { self.director.lives.entry(c).or_default().extend(new) }
    }
    /// One of them has fallen. With the last of those who lived there the place is cleared, and stays so.
    pub(super) fn one_less(&mut self, id: u32) {
        let Some((c, left)) = self.director.lives.iter_mut().find(|(_, all)| all.contains(&id)) else { return };
        let c = *c;
        left.retain(|i| *i != id);
        if !left.is_empty() { return }
        self.director.lives.remove(&c);
        self.change(c, |k| k.quiet = Some(FOR_GOOD));
        let lo = c.as_vec2() * 64.0;
        let name = self.places.at(Vec3::new(lo.x + 32.0, 0.0, lo.y + 32.0)).and_then(|k| k.homes.iter().find(|h| h.tower).or(k.homes.first())).map_or("THIS PLACE".to_string(), |h| h.name.clone());
        self.tell(Tell::Toast(format!("{name} AND ROUND IT: CLEARED. NOBODY COMES BACK HERE.")));
    }

    /// Whether the one from the top of the tower there is still about, wherever they have gone.
    fn sits(&self, c: IVec2) -> bool {
        self.director.thrones.get(&c).copied().flatten().is_some_and(|id| self.foes.iter().any(|f| f.id == id && f.alive()))
    }

    /// One of them, or a few of those that never come alone.
    fn put(&mut self, kind: Kind, level: u8, at: Vec3, rng: &mut Rng) {
        let many = kind.habit(|h| if let Habit::Pack(n) = h { Some(usize::from(*n)) } else { None }).map_or(1, |n| if n > 1 { n + rng.below(2) } else { 1 });
        // A thief that has already been at somebody's.
        let holds = kind.habit(|h| if let Habit::Holds(n) = h { Some(*n) } else { None }).map_or(0, |n| n + n / 10 * 2 * u16::from(level));
        let twist = rng.chance(0.03 + 0.012 * f32::from(level.min(14))).then(|| Twist::ALL[rng.below(Twist::ALL.len())]);
        for i in 0..many {
            let a = i as f32 * 2.1;
            let p = at + Vec3::new(a.cos(), 0.0, a.sin()) * if i == 0 { 0.0 } else { 0.9 };
            if i > 0 && self.places.blocked(p + Vec3::Y * 0.1, 0.3, 0.8).is_some() { continue }
            let f = self.comes_in(kind, level, p);
            let new = f.clone().twisted(if i == 0 { twist } else { None });
            *f = new;
            f.mind.holds = holds;
        }
    }

    fn bring_cars(&mut self) {
        let near: Vec<(IVec2, bool)> = self.everybody().flat_map(|p| { let c = chunk_of(p); (-CARS_FROM..=CARS_FROM).flat_map(move |x| (-CARS_FROM..=CARS_FROM).map(move |z| (c + IVec2::new(x, z), x.abs().max(z.abs()) <= 1))) }).collect();
        for (c, close) in near {
            // Further off only where there is land already: nobody waits for it to be made.
            if self.director.cars.contains_key(&c) || !close && !self.places.made.contains_key(&c) { continue }
            self.director.cars.insert(c, true);
            let chunk = self.places.chunk(c);
            for (n, s) in chunk.cars.iter().enumerate() {
                if self.places.changed.get(&c).is_some_and(|k| k.driven.contains(&(n as u16))) { continue }
                // Counted from where it is, so that nobody has to be told about it.
                let id = 0x4000_0000 | (chunk_seed(n as u64, c) as u32 & 0x3fff_ffff);
                if self.cars.iter().any(|k| k.id == id) { continue }
                let mut car = Car::new(id, s.kind, s.at, s.yaw, s.state);
                car.spot = Some((c, n as u16));
                self.cars.push(car);
                self.show_car(id);
            }
        }
    }

    fn let_go(&mut self) {
        let all: Vec<Vec3> = self.everybody().collect();
        let far = |p: Vec3| all.iter().map(|a| xz(*a - p).length()).fold(f32::MAX, f32::min);
        let day = self.day();
        let seen: Vec<u32> = self.foes.iter().filter(|f| far(f.at) >= LETS_GO * 0.9 && self.witnessed(f.at)).map(|f| f.id).collect();
        let stays = |f: &Foe| seen.contains(&f.id) || f.side == Side::Friend || f.quest.is_some() && far(f.at) < 260.0 || far(f.at) < LETS_GO * if f.awake() { 0.9 } else { 1.0 };
        // Whoever is run away from is not beaten: they sit there again the next time.
        for id in self.director.thrones.values_mut() {
            if id.is_some_and(|id| self.foes.iter().any(|f| f.id == id && f.alive() && !stays(f))) { *id = None }
        }
        self.foes.retain(stays);
        // Who was run away from is still about somewhere: that place is not cleared, and fills again another day.
        let there: std::collections::HashSet<u32> = self.foes.iter().map(|f| f.id).collect();
        self.director.lives.retain(|_, all| all.iter().all(|id| there.contains(id)));
        // Land nobody is near is filled again only when there is a new day, unless it was left at once.
        self.director.filled.retain(|_, d| *d == day || *d + 12 > day);
        let gone: Vec<u32> = self.cars.iter().filter(|c| !c.used && far(c.at) > 260.0).map(|c| c.id).collect();
        if !gone.is_empty() {
            for c in self.cars.iter().filter(|c| gone.contains(&c.id)) { if let Some((k, _)) = c.spot { self.director.cars.remove(&k); } }
            for id in gone { self.tell(Tell::CarGone(id)) }
        }
    }

    /// Some of them, out of sight, on their way here.
    pub fn wave(&mut self, to: Vec3, many: usize, near: f32, far: f32) {
        // Whoever is called has a way to come: they are heard and seen on it.
        let (near, far) = (near.max(COMES_FROM.0), far.max(COMES_FROM.1));
        let level = level_at(xz(to));
        for _ in 0..many {
            if self.foes.len() >= MOST_FOES && !self.makes_room() { return }
            let Some(at) = self.out_of_sight(to, near, far) else { continue };
            let chance = self.rng.unit();
            let kind = who_walks(level, true, chance);
            let kind = match self.omen() { Some(Night::Hounds) if chance < 0.8 => Kind::Hound, Some(Night::Quiet) => Kind::Mannequin, _ => kind };
            let kind = if kind.poses() && self.omen() != Some(Night::Quiet) || kind.facts().great && self.rng.chance(0.6) { Kind::Runner } else { kind };
            // Nobody runs away from you toward you.
            let kind = if kind.has(Habit::Runs) { Kind::Commuter } else { kind };
            let twist = self.rng.chance(0.05).then_some(Twist::Quiet);
            let f = self.comes_in(kind, level, at);
            let new = f.clone().twisted(twist);
            *f = new;
            (f.mood, f.mind.hunter, f.mind.goal) = (Mood::Look, true, Some(to));
        }
    }

    /// Lets every other one of these only go about here instead: past somebody, not at them.
    fn strolls(&mut self, from: usize, past: Vec3) {
        for i in (from..self.foes.len()).step_by(2) {
            let (a, r) = (self.rng.range(0.0, TAU), self.rng.range(12.0, 34.0));
            let to = Vec3::new(past.x + a.cos() * r, 0.0, past.z + a.sin() * r);
            let to = to.with_y(self.places.ground(to.x, to.z));
            let f = &mut self.foes[i];
            (f.mood, f.mind.hunter, f.mind.goal, f.mind.home) = (Mood::Walk, false, Some(to), Some(f.at));
        }
    }

    /// Whoever sleeps furthest from everybody goes, for those who are coming. False when nobody can be spared.
    pub(super) fn makes_room(&mut self) -> bool {
        /// Nearer than this (m) nobody disappears.
        const MISSED: f32 = 34.0;
        let all: Vec<Vec3> = self.everybody().collect();
        let far = |f: &Foe| all.iter().map(|a| a.distance(f.at)).fold(f32::MAX, f32::min);
        let mut can: Vec<(f32, u32)> = self.foes.iter().filter(|f| f.alive() && f.side == Side::Wild && !f.awake() && !f.mind.calm && !f.mind.pit && !f.mind.hunter && f.quest.is_none() && f.name.is_none() && !f.kind.facts().great).map(|f| (far(f), f.id)).filter(|f| f.0 > MISSED).collect();
        can.sort_by(|a, b| b.0.total_cmp(&a.0));
        let Some((_, id)) = can.into_iter().find(|(_, id)| self.foes.iter().find(|f| f.id == *id).is_some_and(|f| !self.witnessed(f.at))) else { return false };
        self.foes.retain(|f| f.id != id);
        true
    }

    /// Somewhere nobody is looking, if there is such a place.
    pub(super) fn out_of_sight(&mut self, to: Vec3, near: f32, far: f32) -> Option<Vec3> {
        for _ in 0..LOOKS_FOR_A_PLACE {
            let (a, r) = (self.rng.range(0.0, TAU), self.rng.range(near, far));
            let p = Vec3::new(to.x + a.cos() * r, 0.0, to.z + a.sin() * r);
            if self.places.at(p).is_none() || Self::in_sanctuary(p) { continue }
            let at = Vec3::new(p.x, self.places.ground(p.x, p.z) + 0.05, p.z);
            let inside = self.places.at(p).is_some_and(|k| k.home(at + Vec3::Y * 0.5).is_some());
            if inside || self.places.blocked(at, 0.4, 1.8).is_some() { continue }
            // Behind somebody is not out of their sight: they turn round, and there it is.
            if !self.could_see(at) { return Some(at) }
        }
        None
    }

    /// The curfew: more and more of them, and they are looking for you.
    fn night(&mut self, dt: f32) {
        if self.everybody().all(|p| self.phase_at(p) != Phase::Curfew) { self.director.next_wave = 6.0; return }
        let Some(first) = self.everybody().find(|p| self.phase_at(*p) == Phase::Curfew) else { return };
        let omen = Night::of(self.places.world.seed, self.which(first));
        self.strange(omen, dt);
        let f = omen.facts();
        self.director.next_wave -= dt * f.many.max(0.45).sqrt();
        if self.director.next_wave > 0.0 { return }
        let through = ((super::black::since(self.clock, first) - super::game::GREY_SECONDS) / super::game::CURFEW_SECONDS) as f32;
        let all: Vec<(Vec3, f32)> = std::iter::once((self.hero.at, self.hero.seen)).chain(self.mates.iter().map(|m| (m.at, m.pose.seen))).filter(|p| !Self::in_sanctuary(p.0) && self.phase_at(p.0) == Phase::Curfew).collect();
        self.director.next_wave = self.rng.range(16.0, 26.0) * (1.2 - 0.5 * (through * std::f32::consts::PI).sin());
        let Some((at, seen)) = self.rng.pick(&all).copied() else { return };
        let hunters = self.foes.iter().filter(|f| f.alive() && f.mind.hunter).count();
        let level = f32::from(level_at(xz(at)));
        let most = (5.0 + level * 0.5 + 3.0 * (self.players() - 1) as f32) * f.many.max(0.4);
        if hunters as f32 >= most { return }
        // Who cannot be seen is not found by many.
        let many = (1.0 + level * 0.14 + 0.8 * (self.players() - 1) as f32) * (0.6 + 1.3 * seen) * f.many;
        let before = self.foes.len();
        self.wave(at, (many.round() as usize).clamp(1, 9), 60.0, 92.0);
        // They know that somebody is about here. Where, the light and the noise say.
        for i in before..self.foes.len() { let to = self.guess(at, seen); self.foes[i].mind.goal = Some(to) }
        self.strolls(before, at);
    }

    /// Now and then, far enough out, one as tall as a house comes by. It is not after anybody until it sees them.
    fn giant_comes(&mut self, dt: f32) {
        let least = Kind::GIANTS.iter().map(|k| k.facts().from_level).min().unwrap_or(1);
        let out: Vec<Vec3> = self.everybody().filter(|p| level_at(xz(*p)) >= least && !Self::in_sanctuary(*p)).collect();
        if out.is_empty() || self.foes.iter().any(|f| f.kind.giant() && f.alive()) { return }
        if self.director.next_crier <= 0.0 { self.director.next_crier = self.rng.range(CRIER_FIRST.0, CRIER_FIRST.1) }
        self.director.next_crier -= dt;
        if self.director.next_crier > 0.0 { return }
        let Some(to) = self.rng.pick(&out).copied() else { return };
        let Some(at) = self.out_of_sight(to, CRIER_FROM.0, CRIER_FROM.1).filter(|at| !self.witnessed(*at)) else { self.director.next_crier = 5.0; return };
        // Another one than the last time, if more than one of them walks this far in.
        let all: Vec<Kind> = Kind::GIANTS.into_iter().filter(|k| k.facts().from_level <= level_at(xz(to))).collect();
        let other: Vec<Kind> = all.iter().copied().filter(|k| Some(*k) != self.director.last_giant).collect();
        let Some(kind) = self.rng.pick(if other.is_empty() { &all } else { &other }).copied() else { return };
        self.director.last_giant = Some(kind);
        self.director.next_crier = self.rng.range(CRIER_AGAIN.0, CRIER_AGAIN.1);
        self.giant_walks(kind, at, to);
    }
    /// It is there, and on its way past somebody.
    pub fn giant_walks(&mut self, kind: Kind, at: Vec3, past: Vec3) {
        let level = level_at(xz(past)).max(kind.facts().from_level) + 1;
        let way = xz(past - at).normalize_or(Vec2::X);
        let to = xz(past) + way * CRIER_ON + way.perp() * if self.rng.chance(0.5) { CRIER_BESIDE } else { -CRIER_BESIDE };
        let to = Vec3::new(to.x, self.places.ground(to.x, to.y), to.y);
        let f = self.comes_by(Comes::Before, kind, level, at);
        (f.mood, f.mind.goal, f.yaw) = (Mood::Walk, Some(to), toward(way));
        self.tell(Tell::Cue { cue: match kind { Kind::Crier => Cue::CrierFar, Kind::Watchman => Cue::Horn, Kind::Outage => Cue::MastHum, _ => Cue::TubeRoar }, at });
        self.tell(Tell::Toast(match kind {
            Kind::Crier => "SOMETHING TALL IS ABOUT. IT WAILS.",
            Kind::Watchman => "A LAMP GOES OVER THE ROOFS. IT LOOKS FOR SOMEBODY.",
            Kind::Outage => "EVERY WIRE HERE BEGINS TO HUM. SOMETHING WALKS UNDER THEM.",
            _ => "SOMEBODY WAVES OVER THE ROOFS. NOBODY IS THAT TALL.",
        }.into()));
    }

    /// What sort of night this day ends in.
    pub fn tonight(&self) -> Night {
        Night::of(self.places.world.seed, self.which(self.hero.at))
    }

    /// The night there is, once it is one.
    pub fn omen(&self) -> Option<Night> {
        self.phase().curfew().then(|| self.tonight())
    }

    /// What some nights have besides.
    fn strange(&mut self, omen: Night, dt: f32) {
        if !matches!(omen, Night::Stars | Night::Quiet) { return }
        self.director.next_star -= dt;
        if self.director.next_star > 0.0 { return }
        let all: Vec<Vec3> = self.everybody().filter(|p| !Self::in_sanctuary(*p) && self.phase_at(*p) == Phase::Curfew).collect();
        let Some(at) = self.rng.pick(&all).copied() else { return };
        if omen == Night::Quiet {
            // Three slow knocks, from where nobody is.
            self.director.next_star = self.rng.range(22.0, 48.0);
            let a = self.rng.range(0.0, TAU);
            self.tell(Tell::Cue { cue: Cue::Knock, at: at + Vec3::new(a.cos(), 0.1, a.sin()) * 7.0 });
            return;
        }
        self.director.next_star = self.rng.range(8.0, 15.0) / self.players() as f32;
        let (a, r) = (self.rng.range(0.0, TAU), self.rng.range(12.0, 34.0));
        self.star(Vec3::new(at.x + a.cos() * r, 0.0, at.z + a.sin() * r));
    }

    /// Lets one fall.
    pub fn star(&mut self, to: Vec3) {
        const SECONDS: f32 = 2.6;
        let to = Vec3::new(to.x, self.places.ground(to.x, to.z), to.z);
        let a = self.rng.range(0.0, TAU);
        let from = to + Vec3::new(a.cos() * 46.0, 88.0, a.sin() * 46.0);
        let level = level_at(xz(to)).max(1);
        let shot = Shot { id: self.new_shot_id(), whose: Whose::Foe(0), at: from, vel: (to - from) / SECONDS, gravity: 0.0, kind: ShotKind::Star, harm: 30.0 * Foe::strength(level), reach: 3.4, element: Element::Shock, left: 6.0, level };
        self.tell(Tell::Shot(shot));
    }

    /// What was in it.
    pub(super) fn star_fell(&mut self, at: Vec3, level: u8) {
        let near: Vec<u32> = self.foes.iter().filter(|f| f.alive() && f.wild() && f.at.distance(at) < 4.0).map(|f| f.id).collect();
        for id in near { self.struck_by(Whose::Foe(0), &Blow { foe: id, harm: 90.0 * Foe::strength(level), shake: 8.0, element: Element::Shock, takes: true, push: Vec2::ZERO, head: false, at, blade: false }) }
        let mut rng = self.rng.fork();
        let up = at + Vec3::Y * 0.5;
        if std::mem::take(&mut self.owes_ember) || rng.chance(STAR_EMBER) { self.leaves_ember(up) }
        if rng.chance(0.34) {
            let least = if rng.chance(0.12) { Rare::Great } else if rng.chance(0.4) { Rare::Fine } else { Rare::Good };
            let item = super::loot::thing(&mut rng, level, 2.0, least, None);
            self.throw(Loot::Item(item), up, 1.6);
        }
        let many = 1 + rng.below(3);
        for _ in 0..many {
            let (what, n) = [(Stuff::Token, 14), (Stuff::Cell, 12), (Stuff::Battery, 1), (Stuff::Scrap, 6), (Stuff::Chems, 3), (Stuff::Wire, 3), (Stuff::Parts, 1)][rng.below(7)];
            self.throw(Loot::Heap(heap(what, n)), up, 1.8);
        }
    }

    // ---- What happens ----

    /// Whether something can stand out there: not in a house, a wall, a car or a sanctuary.
    fn has_room(&self, at: Vec3) -> bool {
        const ASIDE: f32 = 4.0;
        !Self::in_sanctuary(at) && !self.is_taken(at, EVENTS_APART) && self.is_level(at) && self.places.blocked(at + Vec3::Y * 0.4, 0.8, 1.6).is_none() && self.places.at(at).is_some_and(|k| k.home(at + Vec3::Y * 0.5).is_none()) && self.cars.iter().all(|c| c.at.distance(at) > ASIDE)
    }
    /// Whether something else goes on there: the fights of the Pit, a train, or another that waits within so many metres.
    pub(super) fn is_taken(&self, at: Vec3, room: f32) -> bool {
        let c = chunk_of(at);
        let rails = |at: Vec3| self.places.world.rail(c) && (at.x - (c.x as f32 + 0.5) * super::world::CHUNK).abs() < OFF_THE_RAILS;
        c == super::pit::AT || rails(at) || self.events.iter().any(|e| !matches!(e.stage, Stage::Over(_)) && xz(e.at - at).length() < room) || self.encounters.iter().any(|e| !e.over() && xz(e.at - at).length() < room)
    }
    /// Whether what stands there does not hang out over a slope.
    fn is_level(&self, at: Vec3) -> bool {
        [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|d| { let p = xz(at) + *d * LEVEL.1; (self.places.ground(p.x, p.y) - self.places.ground(at.x, at.z)).abs() < LEVEL.0 })
    }
    /// Whether one can get out of there toward somewhere, and is not shut in behind a wall.
    pub(super) fn can_walk(&self, from: Vec3, to: Vec3) -> bool {
        const PART: f32 = 14.0;
        const NEAR: f32 = 2.5;
        let d = xz(to - from);
        let p = xz(from) + d.clamp_length_max(PART);
        let to = if d.length() > PART { Vec3::new(p.x, self.places.ground(p.x, p.y), p.y) } else { to };
        // Whatever stands just there: round it is as good.
        let got = |to: Vec3| { let way = super::path::find_far(&self.places, from, to, 0.35, super::body::TALL, false, super::path::Looks { most: 700, windows: false }); way.points.last().is_some_and(|p| xz(*p - to).length() < NEAR) };
        let side = Vec2::new(-d.y, d.x).normalize_or_zero() * 5.0;
        got(to) || [side, -side].into_iter().any(|s| { let q = xz(to) + s; got(Vec3::new(q.x, self.places.ground(q.x, q.y), q.y)) })
    }

    /// One of the [`HAPPENINGS`] that `fits`, near somebody who goes this way: which, if there was room.
    pub(super) fn happen(&mut self, at: Vec3, vel: Vec3, fits: impl Fn(usize) -> bool) -> Option<usize> {
        let (spot, road) = self.event_spot(at, vel)?;
        let curfew = self.phase_at(at).curfew();
        let what = (0..DRAWS).map(|_| pick(road, self.rng.unit())).find(|w| fits(*w) && (!HAPPENINGS[*w].night || curfew))?;
        self.begin_event(what, spot, None);
        Some(what)
    }

    /// Where something could happen now, near somebody who goes this way and seen by nobody, and whether that is on a road.
    pub fn event_spot(&mut self, at: Vec3, vel: Vec3) -> Option<(Vec3, bool)> {
        // Ahead of where they are going, if they are going anywhere.
        let ahead = xz(vel);
        let fast = ahead.length();
        let base = if fast > 1.0 { ahead / fast } else { Vec2::from_angle(self.rng.range(0.0, TAU)) };
        let fog = self.sight();
        for n in 0..EVENT_TRIES {
            // First round the next corner, then further to all sides, then out where the fog begins.
            let share = n as f32 / EVENT_TRIES as f32;
            let turn = self.rng.range(-0.8, 0.8) * (1.0 + 2.0 * share);
            let way = Vec2::from_angle(turn).rotate(base);
            let far = if share > 0.75 { fog + 4.0 } else { self.rng.range(26.0, 44.0) + fast * 3.0 + 20.0 * share };
            let p = xz(at) + way * far;
            let road = self.places.world.roads_near(p).iter().any(|d| *d < 9.0);
            let y = self.places.ground(p.x, p.y);
            let spot = Vec3::new(p.x, y, p.y);
            if self.places.at(spot).is_none_or(|k| k.people.len() > 3) || !self.has_room(spot) || self.witnessed(spot) || !self.can_walk(spot, at) { continue }
            return Some((spot, road));
        }
        None
    }

    /// Puts one of them somewhere.
    pub fn begin_event(&mut self, what: usize, at: Vec3, turn: Option<Turn>) {
        let f = &HAPPENINGS[what];
        let id = self.new_id();
        let turn = turn.unwrap_or_else(|| f.turns[self.rng.below(f.turns.len())]);
        let e = Event { id, what: what as u8, turn, call: self.rng.below(f.calls.len()) as u8, at, yaw: self.faces_one(at), stage: Stage::Waits, goal: at };
        self.events.push(e);
        self.worth_telling(at);
        self.tell(Tell::Speech { at: at + Vec3::Y * 1.9, words: e.calls().into() });
        self.tell(Tell::Cue { cue: e.cue(), at });
        self.tell_events();
    }

    /// Which way something by the road is turned: more or less toward whoever is nearest. A telephone, a screen or a
    /// machine that shows its back is a box.
    fn faces_one(&mut self, at: Vec3) -> f32 {
        const MORE_OR_LESS: f32 = 0.5;
        let near = self.everybody().min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).unwrap_or(at);
        toward(xz(near - at)) + self.rng.range(-MORE_OR_LESS, MORE_OR_LESS)
    }

    pub(super) fn tell_events(&mut self) {
        if !self.mates.is_empty() { let e = self.events.clone(); self.told.push((None, Tell::Events(e))) }
    }

    fn events_step(&mut self, dt: f32) {
        let all: Vec<Vec3> = self.everybody().collect();
        let up: Vec<Vec3> = std::iter::once((self.hero.at, self.hero.down.is_some())).chain(self.mates.iter().map(|m| (m.at, m.down))).filter(|p| !p.1).map(|p| p.0).collect();
        let mut events = std::mem::take(&mut self.events);
        let mut changed = false;
        let mut after: Vec<(Event, bool)> = Vec::new();
        let mut waited = std::mem::take(&mut self.director.waited);
        waited.retain(|id, _| events.iter().any(|e| e.id == *id && e.waits()));
        events.retain_mut(|e| {
            let near = all.iter().map(|p| xz(*p - e.at).length()).fold(f32::MAX, f32::min);
            match &mut e.stage {
                Stage::Waits => {
                    if near > 130.0 { changed = true; return false }
                    let t = waited.entry(e.id).or_default();
                    *t += dt;
                    if *t > EVENT_WAITS { e.stage = Stage::Over(2.0); after.push((*e, true)); changed = true; return true }
                    // It calls again, now and then.
                    if self.steps.is_multiple_of(60 * 9) && near < 48.0 { after.push((*e, false)) }
                }
                Stage::Runs(t) => {
                    *t -= dt;
                    // What nobody stays with is not held.
                    if e.turn == Turn::Siege && !up.iter().any(|p| xz(*p - e.at).length() < HOLDS_WITHIN) {
                        e.stage = Stage::Over(2.0);
                        after.push((*e, true));
                        changed = true;
                    } else if *t <= 0.0 { after.push((*e, true)); e.stage = Stage::Over(4.0); changed = true }
                }
                Stage::Race(t) => {
                    *t -= dt;
                    let there = up.iter().any(|p| xz(*p - e.goal).length() < 4.0);
                    if there || *t <= 0.0 { let ok = there && *t > 0.0; after.push((Event { stage: Stage::Race(if ok { 1.0 } else { 0.0 }), ..*e }, true)); e.stage = Stage::Over(2.0); changed = true }
                }
                Stage::Over(t) => { *t -= dt; if *t <= 0.0 { changed = true; return false } }
            }
            true
        });
        events.append(&mut self.events);
        self.events = events;
        self.director.waited = waited;
        for (e, end) in after {
            if !end { self.tell(Tell::Speech { at: e.at + Vec3::Y * 1.9, words: e.calls().into() }); self.tell(Tell::Cue { cue: e.cue(), at: e.at }); continue }
            match (e.turn, e.stage) {
                // Only one that waited ends with this much of it left; a siege says it for itself.
                _ if self.director.waited.get(&e.id).is_some_and(|t| *t > EVENT_WAITS) => self.tell(Tell::Speech { at: e.at + Vec3::Y * 1.9, words: WAITED.into() }),
                (Turn::Bang, _) => self.explode(e.at + Vec3::Y * 0.5, 5.5, 46.0 * Foe::strength(level_at(xz(e.at)))),
                (Turn::Siege, Stage::Over(_)) => self.tell(Tell::Toast("NOBODY HELD IT. THEY TOOK IT.".into())),
                (Turn::Siege, _) => { self.tell(Tell::Toast("IT IS DONE. IT IS YOURS.".into())); self.reward(e.at, 2, Rare::Fine); self.thank(e.at, 90.0) }
                (Turn::Race, Stage::Race(ok)) => if ok > 0.0 { self.tell(Tell::Toast("IN TIME!".into())); self.reward(e.goal, 2, Rare::Good); self.thank(e.goal, 70.0) } else { self.tell(Tell::Toast("TOO LATE. THE LIGHT GOES OUT.".into())) },
                (Turn::Alarm, _) => {}
                _ => {}
            }
        }
        if changed { self.tell_events() }
        if self.steps.is_multiple_of(ALARM_EVERY) {
            let wail: Vec<Vec3> = self.events.iter().filter(|e| e.turn == Turn::Alarm && matches!(e.stage, Stage::Runs(_))).map(|e| e.at).collect();
            for at in wail { self.tell(Tell::Cue { cue: Cue::SirenFar, at }) }
        }
        // It rains.
        if self.steps.is_multiple_of(RAIN_EVERY) {
            let falls: Vec<Event> = self.events.iter().filter(|e| e.turn == Turn::Rain && matches!(e.stage, Stage::Runs(t) if t > 0.6)).copied().collect();
            for e in falls { self.rains(e.at) }
        }
        // While something has to be held out for they keep coming.
        if self.steps.is_multiple_of(60 * 7) {
            let held: Vec<Vec3> = self.events.iter().filter(|e| matches!(e.stage, Stage::Runs(t) if t > 6.0) && matches!(e.turn, Turn::Siege | Turn::Alarm)).map(|e| e.at).collect();
            for at in held { let many = 2 + self.players(); self.wave(at, many, 24.0, 40.0) }
        }
    }

    /// One thing out of the sky, beside where it was asked for.
    pub(super) fn rains(&mut self, at: Vec3) {
        let mut rng = self.rng.fork();
        // Not onto a roof: nobody gets it from there.
        let mut from = at + Vec3::Y * 11.0;
        for _ in 0..12 {
            let (a, r) = (rng.range(0.0, TAU), rng.range(1.5, 7.0));
            let p = at + Vec3::new(a.cos() * r, 0.6, a.sin() * r);
            if self.places.roofed(p) || self.places.blocked(p, 0.3, 11.0).is_some() || !self.places.sees(at + Vec3::Y, p) { continue }
            from = p + Vec3::Y * 10.4;
            break;
        }
        if rng.chance(0.2) {
            let item = super::loot::thing(&mut rng, level_at(xz(at)).max(1), 1.6, Rare::Plain, None);
            self.throw(Loot::Item(item), from, 0.6);
        } else {
            let (what, n) = [(Stuff::Token, 8), (Stuff::Light, 12), (Stuff::Heavy, 8), (Stuff::Shell, 5), (Stuff::Scrap, 5), (Stuff::Tin, 1), (Stuff::Cloth, 3), (Stuff::Patch, 1), (Stuff::Wood, 5), (Stuff::Fuel, 2)][rng.below(10)];
            self.throw(Loot::Heap(heap(what, n)), from, 0.6);
        }
    }

    /// A row of them on their way to somewhere, past here. They mind nobody.
    fn parade(&mut self, at: Vec3) {
        const LONG: f32 = 62.0;
        const PACE: i32 = 3;
        // The way on which they have the most room: a street, mostly.
        let begins = self.rng.range(0.0, TAU);
        let free = |a: f32| {
            let way = Vec2::from_angle(a);
            let line = xz(at) + Vec2::new(-way.y, way.x) * 4.5;
            let room = |m: i32| {
                const STEEP: f32 = 1.8;
                let (p, q) = (line + way * (m * PACE) as f32, line + way * ((m + 1) * PACE) as f32);
                let y = self.places.ground(p.x, p.y);
                (self.places.ground(q.x, q.y) - y).abs() < STEEP && self.places.blocked(Vec3::new(p.x, y + 0.5, p.y), 0.6, 1.6).is_none()
            };
            // From them outward, for as far as nothing is in the way.
            [1, -1].into_iter().map(|s| (0..LONG as i32 / PACE).take_while(|m| room(m * s)).count()).min().unwrap_or(0)
        };
        let way = Vec2::from_angle((0..24).map(|n| begins + n as f32 * TAU / 24.0).max_by_key(|a| free(*a)).unwrap_or(begins));
        let side = Vec2::new(-way.y, way.x) * 4.5;
        let on = |g: &Self, along: f32, off: f32| { let p = xz(at) + side * (1.0 + off) + way * along; Vec3::new(p.x, g.places.ground(p.x, p.y) + 0.05, p.y) };
        let level = level_at(xz(at)).max(1);
        let kind = [Kind::Usher, Kind::Husk, Kind::Husk, Kind::Nurse, Kind::Hound][self.rng.below(5)];
        let many = 8.min(MOST_FOES.saturating_sub(self.foes.len()));
        // From behind the next corner, or out of the fog.
        let begins = (20..PARADE_FROM).step_by(6).map(|m| m as f32).find(|m| !self.witnessed(on(self, -m, 0.0))).unwrap_or(PARADE_FROM as f32);
        for i in 0..many {
            // Two by two, and somebody tall in front.
            let kind = if i == 0 && level >= 3 { Kind::Lineman } else { kind };
            let p = on(self, -begins - (i / 2) as f32 * 1.9, (i % 2) as f32 * 0.32);
            let Some(p) = self.places.free_near(p, 0.35, 1.6, 4.5) else { continue };
            let to = on(self, LONG, (i % 2) as f32 * 0.32);
            let f = self.comes_in(kind, level, p);
            (f.mood, f.yaw) = (Mood::Walk, toward(way));
            (f.mind.calm, f.mind.goal) = (true, Some(to));
        }
    }

    pub(super) fn thank(&mut self, at: Vec3, learned: f32) {
        let level = f32::from(level_at(xz(at)));
        self.tell(Tell::Paid { tokens: 0, learned: learned * (1.0 + 0.15 * level), words: String::new() });
    }

    /// Something that hurts everybody goes off.
    pub fn explode(&mut self, at: Vec3, reach: f32, harm: f32) {
        // For those on foot it is something that comes down right here: everybody answers for themselves.
        let shot = Shot { id: self.new_shot_id(), whose: Whose::Foe(0), at: at + Vec3::Y * 0.3, vel: Vec3::NEG_Y * 30.0, gravity: 0.0, kind: ShotKind::Parcel, harm, reach, element: Element::Fire, left: 1.0, level: level_at(xz(at)) };
        self.tell(Tell::Shot(shot));
        self.heard(at, 80.0);
        let who = self.nearest(at).0.who;
        self.blast_strikes(who, at, reach);
        self.blast_touches(who, at, reach);
        let near: Vec<u32> = self.foes.iter().filter(|f| f.alive() && f.at.distance(at) < reach).map(|f| f.id).collect();
        for id in near { self.struck_by(Whose::Foe(0), &Blow { foe: id, harm: harm * 3.0, shake: 9.0, element: Element::Fire, takes: true, push: Vec2::ZERO, head: false, at, blade: false }) }
        self.tell(Tell::Patch(super::game::Patch { at, what: Stuff::Firebomb, left: 3.0, harm, by: None }));
    }

    pub(super) fn answer(&mut self, who: Who, id: u32) {
        let Some(n) = self.events.iter().position(|e| e.id == id) else { return };
        let e = self.events[n];
        if !e.waits() {
            // Two were at it at once, and each has paid.
            if let Some(h) = e.facts().asks { self.tell_one(who, Tell::Refund(vec![h])) }
            return;
        }
        self.worth_telling(e.at);
        let level = level_at(xz(e.at));
        let words = turned(e.turn, e.facts().prop);
        let mut words = words[self.rng.below(words.len())].to_string();
        let mut stage = Stage::Over(5.0);
        let at = e.at;
        let behind = |g: &mut Self, far: f32| { let a = g.rng.range(0.0, TAU); let p = at + Vec3::new(a.cos(), 0.0, a.sin()) * far; Vec3::new(p.x, g.places.ground(p.x, p.z) + 0.05, p.z) };
        match e.turn {
            Turn::Honest => { let more = usize::from(self.rng.chance(0.4)); self.reward(at, 1 + more, Rare::Good); self.thank(at, 60.0) }
            Turn::Empty => { let more = usize::from(self.rng.chance(0.5)); self.reward(at, more, Rare::Plain) }
            Turn::Ambush => {
                let many = 2 + usize::from(level / 5).min(2) + self.players() - 1;
                for i in 0..many {
                    let p = self.out_of_sight(at, 24.0, 46.0).unwrap_or_else(|| behind(self, 30.0));
                    let mut rng = self.rng.fork();
                    let f = self.comes_in(Kind::Rustler, level, p);
                    f.name = Some(crate::data::names::someone(&mut rng));
                    (f.mood, f.mind.goal) = (Mood::Hunt, Some(at));
                    f.mind.target = Some(super::foe::Target::Hero(who));
                    let _ = i;
                }
                stage = Stage::Over(1.0);
            }
            Turn::Mimic => {
                let chance = self.rng.unit();
                let f = self.comes_by(Comes::Out, not_people(level, chance), level + 1, at);
                f.twist = Some(Twist::Quiet);
                (f.mood, f.mind.goal) = (Mood::Hunt, Some(at));
                f.mind.target = Some(super::foe::Target::Hero(who));
                self.tell(Tell::Cue { cue: Cue::Shriek, at });
                stage = Stage::Over(0.1);
            }
            Turn::Tip => {
                if self.quests.len() < super::story::MOST_QUESTS && let Some(q) = self.offer_near(at) {
                    words = format!("{words} {}", q.name);
                    self.settle(who, Ask::Accept { quest: q });
                } else { self.reward(at, 1, Rare::Good) }
            }
            Turn::Memory => { let n = self.rng.below(NOTES.len()) as u16; self.tell(Tell::Note(n)); self.thank(at, 50.0) }
            Turn::Bang => stage = Stage::Runs(2.2),
            Turn::Alarm => { stage = Stage::Runs(20.0); self.heard(at, 110.0); self.tell(Tell::Cue { cue: Cue::SirenFar, at }); self.wave(at, 3, 26.0, 44.0); self.reward(at, 1, Rare::Good) }
            Turn::Siege => { stage = Stage::Runs(45.0); self.wave(at, 3 + self.players(), 26.0, 42.0) }
            Turn::Duel => {
                let mut rng = self.rng.fork();
                let p = at + Vec3::new(0.0, 0.0, 0.1);
                let f = self.comes_by(Comes::Out, Kind::Usher, level + 1, p);
                f.name = Some(crate::data::names::someone(&mut rng));
                f.most *= 1.8;
                f.health = f.most;
                f.twist = Some(Twist::ALL[rng.below(4)]);
                (f.mood, f.mind.goal) = (Mood::Stagger, Some(at));
                f.mind.target = Some(super::foe::Target::Hero(who));
                stage = Stage::Over(0.1);
            }
            Turn::Race => {
                let mut goal = None;
                for _ in 0..20 {
                    let a = self.rng.range(0.0, TAU);
                    let far = self.rng.range(90.0, 130.0);
                    let p = at + Vec3::new(a.cos(), 0.0, a.sin()) * far;
                    self.places.chunk(chunk_of(p));
                    let p = Vec3::new(p.x, self.places.ground(p.x, p.z), p.z);
                    if self.has_room(p) && self.can_walk(p, at) { goal = Some(p); break }
                }
                // No light where nobody could get to it.
                if let Some(goal) = goal { self.events[n].goal = goal; stage = Stage::Race(34.0) } else { words = "THE LIGHT IS OUT ALREADY. YOU STOPPED, THOUGH. HERE.".into(); self.reward(at, 1, Rare::Good) }
            }
            Turn::Follows => {
                // Nobody comes along who was not asked to.
                words = if matches!(e.facts().prop, Prop::Cage) { "IT SHAKES ITSELF, LOOKS AT YOU ONCE, AND TROTS HOME. IT LEFT YOU THIS." } else { "THANK YOU. I KNOW THE WAY HOME FROM HERE. TAKE THIS." }.into();
                self.reward(at, 1, Rare::Fine);
                stage = Stage::Over(0.1);
            }
            Turn::Rain => stage = Stage::Runs(13.0),
            Turn::Thief => {
                let f = self.comes_by(Comes::Out, Kind::Magpie, level + 1, at + Vec3::Y * 0.6);
                f.most *= 2.4;
                f.health = f.most;
                f.mind.holds = 70 + 12 * u16::from(level);
                f.mind.flees = true;
                self.tell(Tell::Cue { cue: Cue::Caw, at });
                stage = Stage::Over(1.0);
            }
            Turn::Parade => { self.parade(at); stage = Stage::Over(8.0) }
            Turn::Feast => { self.tell(Tell::Feast { at }); self.thank(at, 30.0) }
            Turn::Float => { self.tell(Tell::Floats { at, seconds: 50.0 }); self.reward(at, 0, Rare::Plain) }
            Turn::Bounty => {
                let kind = wanted(level, self.rng.unit());
                let mut spot = None;
                for _ in 0..24 {
                    let (a, r) = (self.rng.range(0.0, TAU), self.rng.range(70.0, 120.0));
                    let p = at + Vec3::new(a.cos(), 0.0, a.sin()) * r;
                    self.places.chunk(chunk_of(p));
                    let p = Vec3::new(p.x, self.places.ground(p.x, p.z) + 0.1, p.z);
                    if self.has_room(p) && self.places.blocked(p, 0.9, 2.2).is_none() && self.can_walk(p, at) { spot = Some(p); break }
                }
                let f = kind.facts();
                let pays = (30.0 + 9.0 * f.threat * (1.0 + 0.15 * f32::from(level))) as u16;
                if self.quests.len() >= super::story::MOST_QUESTS { words = "COME BACK WHEN YOU ARE LESS BUSY. TAKE THIS.".into(); self.reward(at, 1, Rare::Good) } else if let Some(at) = spot {
                    words = format!("{words} {pays} TOKENS.");
                    let quest = Quest { id: 0, what: Errand::Slay(kind), name: format!("WANTED: {}", f.name.trim_start_matches("THE ")), about: f.about.into(), at, pays, least: if f.great { Rare::Great } else { Rare::Fine }, left: 1, met: false, chapter: None };
                    self.settle(who, Ask::Accept { quest });
                } else { words = "SOMEBODY GOT IT ALREADY. LOOK WHAT IT HAD.".into(); self.reward(at, 1, Rare::Good) }
            }
            Turn::Vermin | Turn::Strewn | Turn::Guard | Turn::Carries => match self.asked_by_the_road(e.turn, at) {
                Some(quest) => { words = format!("{words} {} TOKENS.", quest.pays); self.settle(who, Ask::Accept { quest }) }
                None => { words = if self.quests.len() >= super::story::MOST_QUESTS { "YOU HAVE ENOUGH TO DO. I CAN SEE IT IN YOUR FACE. TAKE THIS." } else { "NEVER MIND. IT SORTED ITSELF OUT. LOUDLY. TAKE THIS." }.into(); self.reward(at, 1, Rare::Good) }
            },
            Turn::Wheels => {
                let kind = if e.facts().prop == Prop::Bike { CarKind::Bike } else { [CarKind::Hatch, CarKind::Pickup, CarKind::Bike, CarKind::Van][self.rng.below(4)] };
                let id = self.new_id();
                // Where all of it has room, and one can get in.
                let mut fits = None;
                for n in 0..CAR_TRIES {
                    let p = xz(at) + Vec2::from_angle(self.rng.range(0.0, TAU)) * (3.5 + 6.0 * n as f32 / CAR_TRIES as f32);
                    let car = Car::new(id, kind, Vec3::new(p.x, self.places.ground(p.x, p.y) + 0.2, p.y), self.rng.range(0.0, TAU), 0.9);
                    let half = car.half();
                    let clear = self.everybody().chain(self.cars.iter().map(|c| c.at)).chain(self.foes.iter().map(|f| f.at)).all(|o| o.distance(car.at) > half.z + 1.0);
                    let door = car.out(Vec3::new(-half.x - 0.7, 0.3, 0.0));
                    if clear && car.fits(&self.places) && !self.places.ice(car.at) && !self.is_taken(car.at, 0.0) && self.places.blocked(door, 0.35, 1.5).is_none() && self.can_walk(door, at) { fits = Some(car); break }
                }
                if let Some(mut car) = fits {
                    let spot = car.at;
                    (car.fuel, car.used, car.lamps) = (car.kind.facts().tank, true, true);
                    // It drops the last bit, and lies as the ground does.
                    car.rise = -1.0;
                    self.cars.push(car);
                    self.show_car(id);
                    self.tell(Tell::Cue { cue: Cue::CarHorn, at: spot });
                } else { words = "SOMEBODY HAS DRIVEN OFF WITH IT. TAKE THIS.".into(); self.reward(at, 1, Rare::Good) }
            }
            Turn::Gamble => {
                if self.rng.chance(0.47) { words = "WELL, WELL. LOOK AT THAT.".into(); self.throw(Loot::Heap(heap(Stuff::Token, 45)), at + Vec3::Y, 1.4); if self.rng.chance(0.4) { self.reward(at, 1, Rare::Fine) } } else { words = "NOTHING. ROUND AND ROUND, AND NOTHING.".into() }
            }
        }
        self.tell(Tell::Speech { at: at + Vec3::Y * 1.9, words });
        self.events[n].stage = stage;
        self.tell_events();
    }

    /// Somebody comes along.
    pub fn befriend(&mut self, name: String, kind: Kind, level: u8, at: Vec3) {
        let f = self.comes_by(Comes::Out, kind, level, at);
        (f.side, f.name) = (Side::Friend, Some(name.clone()));
        f.most *= 1.6;
        f.health = f.most;
        f.mind.leader = 0;
        self.tell(Tell::Toast(format!("{name} WALKS WITH YOU NOW")));
        self.tell(Tell::Cue { cue: Cue::Quest, at });
    }

    /// One press on somebody who goes along: they wait, or come along again.
    pub(super) fn friend_told(&mut self, who: Who, id: u32) {
        let Some(f) = self.foes.iter_mut().find(|f| f.id == id && f.side == Side::Friend && f.alive()) else { return };
        let dog = f.kind == Kind::Hound;
        let words = if f.heel == Heel::Follows { f.heel = Heel::Waits; if dog { "IT SITS DOWN." } else { "I'LL WAIT HERE. IF YOU DON'T COME BACK, I KNOW THE WAY HOME." } } else { (f.heel, f.mind.leader) = (Heel::Follows, who); if dog { "IT GETS UP." } else { "COMING." } };
        (f.mind.target, f.mind.goal, f.rides) = (None, None, None);
        let at = f.head().0 + Vec3::Y * 0.4;
        if dog { self.tell(Tell::Cue { cue: Cue::Bark, at }) }
        self.tell(Tell::Speech { at, words: words.into() });
    }

    /// Those who go along: into a free seat, out of it again, and home when they were left behind.
    pub(super) fn friends_step(&mut self) {
        if !self.steps.is_multiple_of(FRIENDS_EVERY) { return }
        let mut home = Vec::new();
        for n in 0..self.foes.len() {
            let f = &self.foes[n];
            if f.side != Side::Friend || !f.alive() && f.rides.is_none() { continue }
            let (at, lead, heel) = (f.at, f.mind.leader, f.heel);
            let near = self.everybody().map(|p| p.distance(at)).fold(f32::MAX, f32::min);
            if near > LEFT_BEHIND || heel == Heel::Leaves { if !self.witnessed(at) { home.push(f.id) } else { self.foes[n].heel = Heel::Leaves } continue }
            let seat = if lead == self.me { self.hero.seat } else { self.mates.iter().find(|m| m.id == lead).and_then(|m| m.pose.seat) }.map(|s| s.0).filter(|_| heel == Heel::Follows && f.alive() && f.kind != Kind::Hound && f.kind.facts().tall < SITS_TALL && f.kind.aloft() == 0.0);
            let taken = |g: &Self, id: u32, s: u8| g.cars.iter().any(|c| c.id == id && c.seats[usize::from(s)].is_some()) || g.foes.iter().any(|o| o.id != g.foes[n].id && o.rides == Some((id, s)));
            if let Some((id, s)) = f.rides {
                if seat == Some(id) && !taken(self, id, s) && self.cars.iter().any(|c| c.id == id) { continue }
                // Out at the side of it.
                let kind = f.kind;
                let side = self.cars.iter().find(|c| c.id == id).map_or(at, |c| c.out(Vec3::new((c.half().x + 0.7).copysign(c.kind.facts().seats[usize::from(s)].x), 0.2, 0.0)));
                let to = self.place_near(kind, side);
                let to = Vec3::new(to.x, self.places.support(to + Vec3::Y * 0.4, 0.3, 0.6), to.z);
                (self.foes[n].rides, self.foes[n].at) = (None, to);
                if seat != Some(id) { continue }
            }
            let Some(c) = seat.and_then(|id| self.cars.iter().find(|c| c.id == id)) else { continue };
            if xz(c.at - self.foes[n].at).length() > c.half().z + GETS_IN { continue }
            let id = c.id;
            if let Some(s) = (1..c.kind.facts().seats.len() as u8).rev().find(|s| !taken(self, id, *s)) { self.foes[n].rides = Some((id, s)) }
        }
        for id in home {
            if let Some(name) = self.foes.iter().find(|f| f.id == id).and_then(|f| f.name.clone()) { self.tell(Tell::Toast(format!("{name} WENT HOME"))) }
            self.foes.retain(|f| f.id != id);
        }
    }

    /// Whoever a quest is about, once somebody is near enough to meet them.
    pub(super) fn bring(&mut self, q: &Quest) {
        let level = level_at(xz(q.at)).max(1);
        match q.what {
            Errand::Slay(kind) => { let f = self.comes_in(kind, level + 1, q.at); f.quest = Some(q.id); f.yaw = toward(Vec2::NEG_Y) }
            Errand::Nest(many) => {
                let c = self.places.chunk(chunk_of(q.at));
                // In that very house, and not in the one behind it: whoever is told to clear it has to find them there.
                let house = c.homes.iter().find(|h| q.at.cmpge(h.min - Vec3::splat(0.3)).all() && q.at.cmple(h.max).all());
                let mut spots: Vec<Vec3> = c.lairs.iter().copied().filter(|l| house.map_or(l.distance(q.at) < 30.0, |h| l.cmpge(h.min - Vec3::splat(0.3)).all() && l.cmple(h.max).all() && (l.y - q.at.y).abs() < 14.0)).collect();
                if spots.is_empty() { spots.push(q.at) }
                for i in 0..usize::from(many) {
                    let at = spots.get((i * 7) % spots.len().max(1)).copied().unwrap_or(q.at + Vec3::new((i as f32 * 2.0).cos() * 3.0, 0.1, (i as f32 * 2.0).sin() * 3.0));
                    let kind = [Kind::Husk, Kind::Runner, Kind::Crawler, Kind::Tick, Kind::Husk][i % 5];
                    let f = self.comes_in(kind, level, at);
                    f.quest = Some(q.id);
                }
            }
            _ => {}
        }
    }
}
