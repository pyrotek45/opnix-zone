//! Playing together over a line, in words: what a guest says about themselves, and what the one who
//! keeps the world says about it. Everybody moves their own hero and answers for it, so nothing one
//! does ever waits for the line. How the words get there is [`crate::net`]'s business.
//!
//! What comes from elsewhere is never shown when it happens to come, but as it was in one moment of the
//! other machine, a little while ago: where everybody is, what they are at, and what is told of that same
//! moment. So two screens may be a tenth of a second apart, but they show the same.

use super::{
    body::Life,
    car::Car,
    foe::{Foe, Heel, Side, turn},
    game::{Ask, Game, Keep, MOST_PLAYERS, Named, Pose, STEP, Tell, Who},
    help::Help,
    line::{Between, Line},
    places::Changed,
};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

/// Steps between one telling and the next: twenty a second.
pub(super) const EVERY: u64 = 3;
/// Metres within which somebody is told of what moves.
const TELLS: f32 = 150.0;
/// And of cars, which are seen from further off.
const TELLS_CARS: f32 = 240.0;
/// Metres somebody goes from one telling to the next that are a leap: they are not seen on the way.
const LEAPS: f32 = 4.5;
/// Steps after which something told is told, whether its moment has come or not.
const WAITS_MOST: u64 = 90;
/// Steps for which a car one has got out of goes on by itself, until it is told of; and how fast what it is
/// off by then goes away, a second.
const COASTS: u64 = 60;
const SETTLES: f32 = 6.0;
/// How many times farther off than [`TELLS_CARS`] a car is forgotten: whoever stands right at the edge
/// is not told of it again and again.
const FORGETS_CARS: f32 = 1.15;
/// Metres under the ice from which a car is through it.
const THROUGH: f32 = 0.05;

/// How a car moves: all of it that changes from one moment to the next.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Moves {
    id: u32,
    at: Vec3,
    turns: [f32; 3],
    vel: Vec2,
    rise: f32,
    fuel: f32,
    parts: [f32; 4],
    steer: f32,
    skids: f32,
    lamps: bool,
    honks: bool,
}

impl Moves {
    fn of(c: &Car) -> Self {
        Self { id: c.id, at: c.at, turns: [c.yaw, c.pitch, c.roll], vel: c.vel, rise: c.rise, fuel: c.fuel, parts: c.parts, steer: c.steer, skids: c.skids, lamps: c.lamps, honks: c.honks }
    }
    fn sound(&self) -> bool {
        self.at.is_finite() && self.vel.is_finite() && self.turns.iter().chain(&self.parts).all(|v| v.is_finite()) && self.fuel.is_finite() && self.rise.is_finite() && self.steer.is_finite()
    }
    /// Somewhere between this and what came next.
    fn toward(&self, o: &Self, k: f32) -> Self {
        if self.at.distance(o.at) > LEAPS * 2.0 { return *self }
        let l = |a: f32, b: f32| a + (b - a) * k;
        let mut m = *self;
        (m.at, m.vel, m.rise, m.steer, m.skids) = (self.at.lerp(o.at, k), self.vel.lerp(o.vel, k), l(self.rise, o.rise), l(self.steer, o.steer), l(self.skids, o.skids));
        for i in 0..3 { m.turns[i] += turn(self.turns[i], o.turns[i]) * k }
        m
    }
    /// The same so many seconds later, if nothing changes.
    fn later(mut self, seconds: f32) -> Self {
        self.at += Vec3::new(self.vel.x, 0.0, self.vel.y) * seconds;
        self
    }
    fn to(self, c: &mut Car) {
        (c.at, c.vel, c.rise, c.fuel, c.parts, c.steer, c.skids, c.lamps, c.honks) = (self.at, self.vel, self.rise, self.fuel, self.parts, self.steer, self.skids, self.lamps, self.honks);
        [c.yaw, c.pitch, c.roll] = self.turns;
    }
}

/// What a guest says.
#[derive(Serialize, Deserialize)]
pub enum Up {
    /// Only the newest matters.
    Here { step: u64, pose: Pose, level: u8, paint: u8, car: Option<Moves> },
    /// These all do.
    Asks { step: u64, all: Vec<Ask> },
}

/// What the one who keeps the world says.
#[derive(Serialize, Deserialize)]
pub enum Word {
    /// Only the newest matters.
    Now { step: u64, now: Now },
    /// These all do.
    Tells { step: u64, all: Vec<Tell> },
}

/// How everything that moves is, in one step of the one who keeps the world.
#[derive(Clone, Serialize, Deserialize)]
pub struct Now {
    clock: f64,
    who: Vec<(Who, Pose)>,
    foes: Vec<Foe>,
    cars: Vec<Moves>,
    helps: Vec<Help>,
}

/// It belongs to what is seen: it is told when its moment is shown, and not before. All else is so from
/// when it is known.
fn is_seen(t: &Tell) -> bool {
    matches!(t, Tell::Drop(_) | Tell::Gone(_) | Tell::Shot(_) | Tell::Patch(_) | Tell::Blast { .. } | Tell::Cue { .. } | Tell::Judge { .. } | Tell::Died { .. } | Tell::Speech { .. } | Tell::Rises { .. } | Tell::Fired { .. } | Tell::Shows { .. } | Tell::Raised { .. } | Tell::Shoved { .. } | Tell::Firework { .. } | Tell::Wet { .. } | Tell::Say { .. })
}
/// The same for what a guest asks: what they did a moment ago is seen of them a moment later.
fn is_shown(a: &Ask) -> bool {
    matches!(a, Ask::Fired { .. } | Ask::Shows(_) | Ask::Launch(_) | Ask::Blasted { .. } | Ask::Patch(_))
}

/// What has come over the line and not been shown yet, and how far one is with it.
#[derive(Default)]
pub struct Lines {
    /// Of the one who keeps the world.
    world: Line<Now>,
    /// Which of its steps the others were last made after.
    made: Option<u64>,
    tells: VecDeque<(u64, u64, Tell)>,
    /// Of every guest, for the one who keeps the world.
    guests: HashMap<Who, Line<(Pose, Option<Moves>)>>,
    asks: VecDeque<(Who, u64, u64, Ask)>,
    /// The car one drove last, and up to when it goes on by itself.
    drove: Option<(u32, u64)>,
    /// How far off a car is from where it is said to be, while it gets there.
    off: HashMap<u32, Vec3>,
}
impl Lines {
    /// What time it is there, as far as that is shown.
    pub(super) fn clock(&self) -> Option<f64> {
        self.world.between().map(|b| match b.next { Some(n) => b.was.clock + (n.clock - b.was.clock) * f64::from(b.k), None => b.was.clock + f64::from(b.past * STEP) })
    }
    /// Which step of the one who keeps the world is shown.
    pub fn shown(&self) -> Option<f64> {
        self.world.shown()
    }
    /// Which step of one of the guests is shown where the world is kept.
    pub fn shown_of(&self, who: Who) -> Option<f64> {
        self.guests.get(&who).and_then(Line::shown)
    }
    /// The last place one of the guests told of, which is not shown yet.
    pub(super) fn newest_of(&self, who: Who) -> Option<Vec3> {
        self.guests.get(&who).and_then(Line::newest).map(|n| n.0.at)
    }
    /// The car one has just got out of still comes to where the others have it.
    pub fn settles(&self, car: u32) -> bool {
        self.off.contains_key(&car) || self.drove.is_some_and(|d| d.0 == car)
    }
    pub(super) fn tells_of(&self, car: u32) -> bool {
        self.world.newest().is_some_and(|n| n.cars.iter().any(|c| c.id == car))
    }
}

impl Pose {
    fn between(b: &Between<(Pose, Option<Moves>)>) -> Pose {
        b.was.0.toward(b.next.map(|n| &n.0), b.k, b.past)
    }
    /// How somebody is between two tellings, or for a moment after the last.
    fn toward(&self, next: Option<&Pose>, k: f32, past: f32) -> Pose {
        let mut p = *self;
        let seconds = past * STEP;
        // Nothing changes from one to the other but how far they are with it.
        let on = |p: &mut Pose| if p.doing != 0 { p.t += seconds };
        let Some(n) = next else { if p.seat.is_none() { p.at += p.vel * seconds } on(&mut p); return p };
        if self.at.distance(n.at) < LEAPS && self.seat == n.seat {
            let l = |a: f32, b: f32| a + (b - a) * k;
            (p.at, p.vel, p.yaw, p.pitch) = (self.at.lerp(n.at, k), self.vel.lerp(n.vel, k), self.yaw + turn(self.yaw, n.yaw) * k, l(self.pitch, n.pitch));
            (p.health, p.aim, p.seen, p.noise) = (l(self.health, n.health), l(self.aim, n.aim), l(self.seen, n.seen), l(self.noise, n.noise));
        }
        if self.doing == n.doing && self.blow == n.blow && n.t >= self.t { p.t += (n.t - self.t) * k } else { on(&mut p) }
        p
    }
}

fn sound(p: &Pose) -> bool {
    p.at.is_finite() && p.vel.is_finite() && [p.yaw, p.pitch, p.health, p.aim, p.t, p.seen, p.noise].iter().all(|v| v.is_finite()) && p.at.abs().max_element() < 1.0e6 && p.board.is_none_or(|b| b.k.is_finite() && b.yaw.is_finite() && b.spot.is_finite())
}

/// What is known of one of the guests.
struct Seat {
    who: Who,
    step: u64,
    cars: HashSet<u32>,
    out: Vec<Tell>,
}

/// The world's side of it.
#[derive(Default)]
pub struct Hosting {
    seats: Vec<Seat>,
    roster: Vec<Named>,
}

fn roster(game: &Game) -> Vec<Named> {
    let l = &game.hero.life;
    std::iter::once(Named { id: game.me, name: l.name.clone(), paint: l.paint, level: l.level }).chain(game.mates.iter().map(|m| Named { id: m.id, name: m.name.clone(), paint: m.paint, level: m.level })).collect()
}

impl Hosting {
    /// Somebody comes in: gives them a number, if there is room.
    pub fn welcome(&mut self, game: &mut Game, life: &Life) -> Option<Who> {
        if game.players() >= MOST_PLAYERS { return None }
        let who = (1..MOST_PLAYERS as Who).find(|n| game.mates.iter().all(|m| m.id != *n))?;
        // Two of one name are told apart.
        let taken = |n: &str| game.hero.life.name == n || game.mates.iter().any(|m| m.name == n);
        let name = if taken(&life.name) { format!("{} {}", life.name, who + 1) } else { life.name.clone() };
        let mut all = roster(game);
        all.push(Named { id: who, name, paint: life.paint, level: life.level });
        game.hear(Tell::Roster(all.clone()));
        // Everything that is not as it was made.
        for s in &mut self.seats { s.out.push(Tell::Roster(all.clone())) }
        let mut out = vec![Tell::Roster(all)];
        out.extend(game.places.changed.iter().filter(|(_, c)| **c != Changed::default()).map(|(c, k)| Tell::Chunk(*c, k.clone())));
        out.extend(game.drops.iter().map(|d| Tell::Drop(*d)));
        out.extend(game.patches.iter().map(|p| Tell::Patch(*p)));
        out.push(game.chart());
        out.push(Tell::Quests(game.quests.clone(), game.chapter));
        out.push(Tell::Events(game.events.clone()));
        out.extend(game.places.lifts.iter().map(|(k, l)| Tell::Cab { chunk: k.0, n: k.1, lift: *l }));
        out.extend(game.places.climbs.iter().map(|(c, k)| Tell::Climb { chunk: *c, climb: Some(*k) }));
        out.push(Tell::Encounters(game.encounters.clone()));
        out.push(Tell::Hearth(game.embers));
        out.push(Tell::Bout { now: game.bout, best: game.best_round });
        out.append(&mut game.pastimes_now());
        out.push(Tell::Shared(game.kept.shared.clone()));
        out.extend(game.touches.iter().map(|(k, s)| Tell::Touched { chunk: k.0, n: k.1, how: super::touch::How::Rests, state: *s, words: String::new() }));
        out.push(Tell::Marks(game.marks.clone()));
        out.push(Tell::Notes(game.notes.clone()));
        out.push(Tell::Keep(Keep::Stash, game.stash.0.clone(), game.stash.1.clone()));
        game.lines.guests.remove(&who);
        self.seats.push(Seat { who, step: 0, cars: HashSet::new(), out });
        self.roster = roster(game);
        Some(who)
    }

    pub fn part(&mut self, game: &mut Game, who: Who) {
        self.seats.retain(|s| s.who != who);
        game.lines.guests.remove(&who);
        game.lines.asks.retain(|a| a.0 != who);
        let name = game.name_of(who);
        game.leaves_us(who);
        game.tell(Tell::Toast(format!("{name} WENT HOME")));
        let all = roster(game);
        game.tell(Tell::Roster(all.clone()));
        game.tell(Tell::Marks(game.marks.clone()));
        self.roster = all;
    }

    /// Takes in what one of them said.
    pub fn hear(&mut self, game: &mut Game, who: Who, up: Up) {
        let Some(s) = self.seats.iter_mut().find(|s| s.who == who) else { return };
        match up {
            Up::Here { step, pose, level, paint, car } => {
                if step <= s.step || !sound(&pose) { return }
                s.step = step;
                let now = game.steps;
                let first = !game.lines.guests.contains_key(&who);
                game.lines.guests.entry(who).or_default().hear(step, now, (pose, car.filter(Moves::sound)));
                if first { game.posed(who, pose) }
                if let Some(m) = game.mates.iter_mut().find(|m| m.id == who) { (m.level, m.paint, m.since) = (level.clamp(1, super::fair::LEVEL_MOST), paint, 0.0) }
            }
            Up::Asks { step, all } => for a in all.into_iter().take(super::fair::ASKS) {
                if is_shown(&a) && game.lines.guests.get(&who).is_some_and(|l| !l.is_empty()) { let now = game.steps; game.lines.asks.push_back((who, step, now, a)) } else { game.is_asked(who, a) }
            },
        }
    }

    /// What there is to say after a step, to whom, and whether only the newest matters.
    pub fn after(&mut self, game: &mut Game) -> Vec<(Who, Word, bool)> {
        for (to, tell) in std::mem::take(&mut game.told) {
            for s in self.seats.iter_mut().filter(|s| to.is_none_or(|t| t == s.who)) {
                if let Tell::Car(c) = &tell { s.cars.insert(c.id); }
                s.out.push(tell.clone());
            }
        }
        let mut all = Vec::new();
        if game.steps.is_multiple_of(EVERY) {
            let now = roster(game);
            if now != self.roster {
                for s in &mut self.seats { s.out.push(Tell::Roster(now.clone())) }
                self.roster = now;
            }
            let own = game.pose();
            for s in &mut self.seats {
                let at = game.of(s.who);
                // Cars are told of once in full, and from then on only how they move.
                // Wherever somebody sits in one it is told of: they are where it is.
                let sat_in = |c: &Car| c.seats.iter().any(Option::is_some);
                let near: Vec<&Car> = game.cars.iter().filter(|c| c.at.distance(at) < TELLS_CARS || sat_in(c)).collect();
                for c in &near { if s.cars.insert(c.id) { s.out.push(Tell::Car(Box::new((*c).clone()))) } }
                // One that is far off, nobody tells them of any more: it would stand there for ever as it stood.
                let gone: Vec<u32> = s.cars.iter().filter(|id| !game.cars.iter().any(|c| c.id == **id && (c.at.distance(at) < TELLS_CARS * FORGETS_CARS || sat_in(c)))).copied().collect();
                for id in gone { s.cars.remove(&id); s.out.push(Tell::CarGone(id)) }
                let cars = near.iter().filter(|c| c.used && c.seats[0] != Some(s.who)).map(|c| Moves::of(c)).collect();
                let who = std::iter::once((game.me, own)).chain(game.mates.iter().filter(|m| m.id != s.who).map(|m| (m.id, Pose { at: m.at, ..m.pose }))).collect();
                let foes = game.foes.iter().filter(|f| f.at.distance(at) < TELLS || f.side == Side::Friend).cloned().collect();
                all.push((s.who, Word::Now { step: game.steps, now: Now { clock: game.clock, who, foes, cars, helps: game.helps.clone() } }, true));
            }
        }
        for s in &mut self.seats {
            if !s.out.is_empty() { all.push((s.who, Word::Tells { step: game.steps, all: std::mem::take(&mut s.out) }, false)) }
        }
        all
    }
}

/// A guest's side of it.
#[derive(Default)]
pub struct Visiting {}

impl Visiting {
    pub fn hear(&mut self, game: &mut Game, word: Word) {
        let now = game.steps;
        match word {
            Word::Tells { step, all } => for t in all {
                if is_seen(&t) && !game.lines.world.is_empty() { game.lines.tells.push_back((step, now, t)) } else { game.hear(t) }
            },
            Word::Now { step, now: all } => {
                game.lines.world.hear(step, now, all);
                if game.lines.made.is_none() { game.line_step() }
            }
        }
    }

    /// What there is to say after a step.
    pub fn after(&mut self, game: &mut Game) -> Vec<(Up, bool)> {
        let mut all = Vec::new();
        if !game.asked.is_empty() { all.push((Up::Asks { step: game.steps, all: std::mem::take(&mut game.asked) }, false)) }
        if game.steps.is_multiple_of(EVERY) {
            let car = game.hero.seat.filter(|s| s.1 == 0).and_then(|_| game.my_car()).map(Moves::of);
            all.push((Up::Here { step: game.steps, pose: game.pose(), level: game.hero.life.level, paint: game.hero.life.paint, car }, true));
        }
        all
    }
}

impl Game {
    /// Somebody has gone: out of their seat, and off the map.
    pub fn leaves_us(&mut self, who: Who) {
        self.rise(who);
        self.mates.retain(|m| m.id != who);
        self.marks.retain(|m| m.0 != who);
        self.leaves_table(who);
        self.told.retain(|t| t.0 != Some(who));
        // Whoever went along with them asks nobody else: they wait to be asked.
        for f in self.foes.iter_mut().filter(|f| f.side == Side::Friend && f.mind.leader == who) { f.heel = Heel::Waits }
        self.helps.retain(|h| h.by != who && h.who != who);
    }

    /// Something one of the guests asks for, as far as it can be.
    fn is_asked(&mut self, who: Who, a: Ask) {
        self.shares_news();
        let held = super::fair::held_out(&a);
        if let Some(a) = self.fair(who, a) { self.settle(who, a) } else { self.gives_back(who, held) }
        self.all_know();
    }

    /// One step further in what came over the line: everybody and everything there as it was in one moment.
    pub(super) fn line_step(&mut self) {
        let now = self.steps;
        let mut lines = std::mem::take(&mut self.lines);
        if self.keeps { self.guests_are(&mut lines, now) } else { self.world_is(&mut lines, now) }
        self.lines = lines;
        self.mates_ride();
    }

    /// Where the world is kept: how the guests are, and what they did in that moment.
    fn guests_are(&mut self, lines: &mut Lines, now: u64) {
        for (who, line) in &mut lines.guests {
            line.go_on(now);
            let Some(b) = line.between() else { continue };
            self.posed(*who, Pose::between(&b));
            let Some(c) = b.was.1 else { continue };
            let c = match b.next.and_then(|n| n.1.as_ref()) { Some(n) if n.id == c.id => c.toward(n, b.k), _ => c.later(b.past * STEP) };
            let Some(o) = self.cars.iter_mut().find(|o| o.id == c.id && o.seats[0] == Some(*who)) else { continue };
            c.to(o);
            // Whoever else is near is told of it from now on, also once they have got out.
            o.used = true;
            // Once it is through the ice it goes down, whoever still sits in it.
            if c.parts[0] == 0.0 && self.places.ice(c.at) && c.at.y < self.places.ground(c.at.x, c.at.z) - THROUGH { self.director.ice.insert(c.id, 1.0); }
        }
        let due = |lines: &Lines, a: &(Who, u64, u64, Ask)| a.2 + WAITS_MOST < now || lines.guests.get(&a.0).and_then(Line::shown).is_none_or(|s| s >= a.1 as f64);
        let (ready, waits): (VecDeque<_>, VecDeque<_>) = std::mem::take(&mut lines.asks).into_iter().partition(|a| due(lines, a));
        lines.asks = waits;
        for (who, _, _, a) in ready { self.is_asked(who, a) }
    }

    /// Everywhere else: how the world is.
    fn world_is(&mut self, lines: &mut Lines, now: u64) {
        lines.world.go_on(now);
        let mine = self.hero.seat.filter(|s| s.1 == 0).map(|s| s.0);
        if let Some(id) = mine { lines.drove = Some((id, now + COASTS)); lines.off.remove(&id); }
        if let Some(b) = lines.world.between() {
            for (id, p) in &b.was.who { self.posed(*id, p.toward(b.next.and_then(|n| n.who.iter().find(|o| o.0 == *id)).map(|o| &o.1), b.k, b.past)) }
            // Who is there, and what they are at, is as it was last; only where they are lies between.
            if lines.made != Some(b.step) { self.foes = b.was.foes.clone(); lines.made = Some(b.step) }
            for f in &mut self.foes {
                let Some(was) = b.was.foes.iter().find(|o| o.id == f.id) else { continue };
                f.is_between(was, b.next.and_then(|n| n.foes.iter().find(|o| o.id == was.id)), b.k, b.past);
            }
            self.helps = b.was.helps.iter().map(|h| { let n = b.next.and_then(|n| n.helps.iter().find(|o| (o.by, o.who) == (h.by, h.who))); Help { k: n.map_or(h.k, |n| h.k + (n.k - h.k) * b.k), ..*h } }).collect();
            for c in b.was.cars.iter().filter(|c| mine != Some(c.id)) {
                let Some(o) = self.cars.iter_mut().find(|o| o.id == c.id) else { continue };
                let c = match b.next.and_then(|n| n.cars.iter().find(|n| n.id == c.id)) { Some(n) => c.toward(n, b.k), None => c.later(b.past * STEP) };
                // One's own, a moment ago: it goes from where it is to where it is said to be, and is not simply there.
                if lines.drove.is_some_and(|d| d.0 == c.id) { lines.drove = None; if o.at.distance(c.at) < LEAPS { lines.off.insert(c.id, o.at - c.at); } }
                c.to(o);
                if let Some(off) = lines.off.get_mut(&c.id) { *off *= (-SETTLES * STEP).exp(); o.at += *off; if off.length_squared() < 1e-6 { lines.off.remove(&c.id); } }
            }
        }
        // The car one drives oneself is a moment ahead of whoever comes for it: they are at its side, not in it.
        if mine.is_some() { self.out_of_cars(mine) }
        // So is the one they have just let go of, until it is where the others have it.
        let own: Vec<u32> = lines.off.keys().copied().chain(lines.drove.map(|d| d.0)).collect();
        for id in own { self.out_of_cars(Some(id)) }
        // It rolls on until somebody says where to.
        if let Some((id, until)) = lines.drove && mine != Some(id) {
            if until < now { lines.drove = None } else if let Some(c) = self.cars.iter_mut().find(|c| c.id == id) { c.at += Vec3::new(c.vel.x, 0.0, c.vel.y) * STEP }
        }
        while lines.tells.front().is_some_and(|t| t.1 + WAITS_MOST < now || lines.world.shown().is_none_or(|s| s >= t.0 as f64)) {
            if let Some((_, _, t)) = lines.tells.pop_front() { self.hear(t) }
        }
    }

    /// Whoever sits in a car is where its seat is, on every screen, however the car got there.
    pub(super) fn mates_ride(&mut self) {
        // A train has gone on since they said where they are.
        for n in 0..self.mates.len() { if let Some(r) = self.mates[n].pose.rail { self.mates[n].at = self.in_train(self.mates[n].at, r) } }
        for m in &mut self.mates {
            if let Some((id, seat)) = m.pose.seat && let Some(c) = self.cars.iter().find(|c| c.id == id) { m.at = c.rides_at(seat, m.pose.board) }
        }
        for f in &mut self.foes {
            if let Some((id, seat)) = f.rides && let Some(c) = self.cars.iter().find(|c| c.id == id) { (f.at, f.yaw) = (c.sits_at(seat), c.yaw) }
        }
    }
}

impl Foe {
    /// How it is between two tellings, or for a moment after the last.
    fn is_between(&mut self, was: &Foe, next: Option<&Foe>, k: f32, past: f32) {
        let seconds = past * STEP;
        // It may have fallen since: then it lies from that moment on.
        let same = self.mood == was.mood;
        match next {
            Some(n) if was.at.distance(n.at) < LEAPS => (self.at, self.yaw, self.aim) = (was.at.lerp(n.at, k), was.yaw + turn(was.yaw, n.yaw) * k, was.aim.lerp(n.aim, k)),
            _ => {}
        }
        if !same { self.t += STEP; return }
        (self.t, self.age) = match next {
            Some(n) if n.mood == was.mood && n.attack == was.attack && n.t >= was.t => (was.t + (n.t - was.t) * k, was.age + (n.age - was.age) * k),
            _ => (was.t + seconds, was.age + seconds),
        };
    }
}

/// What a guest needs to begin with.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Begin {
    pub who: Who,
    pub seed: u64,
    pub clock: f64,
    /// Where the one who keeps the world is.
    pub at: Vec3,
}

