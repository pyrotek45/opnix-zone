//! Elevators: where a shaft stands in a tall house, where its cab is just now, and how it goes. Every machine works
//! out the same for itself from what was asked for; only the one who keeps the world says what that is.

use super::{
    arrive::Comes,
    body::xz,
    contact::Section,
    foe::Mood,
    game::{Ask, Game, News, Tell, Who},
    places::Places,
};
use crate::data::{cues::Cue, foes::Kind};
use glam::{IVec2, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// A house with more floors than this has an elevator.
pub const WALKS_UP: u8 = 3;
/// Half as deep and half as wide as the shaft is inside, and how thick the front of it is (m).
pub const DEEP: f32 = 0.745;
pub const WIDE: f32 = 0.8;
pub const FRONT: f32 = 0.15;
/// Half as wide as the way in, and how high that is.
pub const WAY_HALF: f32 = 0.5;
pub const WAY_TALL: f32 = 2.1;
/// How high it is inside the cab, and how thick what is over and under it.
pub const CAB_TALL: f32 = 2.36;
const CAB_THICK: f32 = 0.1;
/// Metres the floor of the cab lies over that of the house, so that the two are never one face.
pub const CAB_OVER: f32 = 0.012;
/// Storeys a second a second it takes up speed with, and storeys a second at the most.
const GAINS: f32 = 0.5;
const FASTEST: f32 = 0.95;
/// Seconds its doors take, and for how long they stand open.
const DOORS_TAKE: f32 = 0.9;
const STANDS_OPEN: f32 = 4.5;
/// Seconds they stay open once more when somebody is between them.
const LETS_BY: f32 = 1.2;
/// From here on, of 1, one gets through.
const IS_OPEN: f32 = 0.55;
/// Seconds of music it has, and how near whoever hears the cab arrive.
const TUNE_SECONDS: f32 = 6.4;
const HEARD_FROM: f32 = 26.0;
/// How often somebody is in it already when it is called for the first time.
const OCCUPIED: f32 = 0.22;
/// Metres to a side between two buttons, and how high up the lowest row of them is.
const KNOB_APART: f32 = 0.15;
const KNOBS_FROM: f32 = 0.95;
/// Half of one button.
pub const KNOB: Vec3 = Vec3::new(0.055, 0.055, 0.02);
/// Where the button beside the way in is: to the side of the middle, and up (m).
const CALL_BESIDE: f32 = 0.68;
const CALL_UP: f32 = 1.2;

/// A shaft, from the ground floor to the top one.
#[derive(Clone, Copy, Debug)]
pub struct Shaft {
    /// The middle of it, on the ground floor.
    pub mid: Vec3,
    /// Which way its doors look.
    pub out: Vec3,
    /// From one floor to the next (m).
    pub tall: f32,
    pub floors: u8,
}

impl Shaft {
    /// How it is turned: its own z is out of the doors.
    pub fn turn(&self) -> Quat { Quat::from_rotation_y(self.out.x.atan2(self.out.z)) }
    /// A place of its own, in the world.
    pub fn place(&self, own: Vec3) -> Vec3 { self.mid + self.turn() * own }
    /// A place in the world, as the shaft has it.
    fn own(&self, at: Vec3) -> Vec3 { self.turn().inverse() * (at - self.mid) }
    /// A box of its own, as corners in the world. It is always square with that.
    fn corners(&self, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
        let (a, b) = (self.place(lo), self.place(hi));
        (a.min(b), a.max(b))
    }
    /// Which floor a height is on.
    pub fn floor_at(&self, y: f32) -> u8 { ((y - self.mid.y + 0.4) / self.tall).floor().clamp(0.0, f32::from(self.floors - 1)) as u8 }
    /// Whether somebody is in the cab, which stands so many storeys up.
    pub fn is_in(&self, at: Vec3, up: f32) -> bool {
        const SLACK: f32 = 0.35;
        let p = self.own(at) - Vec3::Y * up * self.tall;
        p.x.abs() < WIDE && p.z > -DEEP && p.z < DEEP - 0.05 && p.y > -SLACK && p.y < CAB_TALL
    }
    /// Whether somebody is between the doors there.
    fn between(&self, at: Vec3, up: f32) -> bool {
        const BODY: f32 = 0.34;
        let p = self.own(at) - Vec3::Y * up * self.tall;
        p.x.abs() < WAY_HALF + BODY && p.z > DEEP - 0.1 - BODY && p.z < DEEP + FRONT + BODY && p.y.abs() < 1.0
    }
    /// Where the button for a floor is, within the cab: in two rows, beside whoever comes in.
    pub fn knob(&self, floor: u8) -> Vec3 {
        let (col, row) = (f32::from(floor % 2), f32::from(floor / 2));
        Vec3::new(WIDE - 0.05, KNOBS_FROM + row * KNOB_APART, 0.18 - col * KNOB_APART)
    }
    /// Where one calls it on a floor.
    pub fn call(&self, floor: u8) -> Vec3 {
        Vec3::new(CALL_BESIDE, f32::from(floor) * self.tall + CALL_UP, DEEP + FRONT + 0.02)
    }
    /// The box round that button, to be looked at.
    pub fn call_box(&self, floor: u8) -> Section { Section::new(self.place(self.call(floor)), self.turn(), Vec3::new(0.08, 0.12, 0.03)) }
    /// The box round one of those in the cab.
    pub fn knob_box(&self, floor: u8, up: f32) -> Section {
        Section::new(self.place(self.knob(floor) + Vec3::Y * up * self.tall), self.turn() * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2), KNOB)
    }
}

/// How one of them is just now.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lift {
    /// How many storeys up the cab is, and how fast it goes.
    pub up: f32,
    pub pace: f32,
    /// Where it goes, or is.
    pub goal: u8,
    /// How far its doors are open, from 0 to 1, and seconds until they shut.
    pub open: f32,
    pub wait: f32,
    /// A bit for every floor it has been called to.
    pub calls: u32,
    /// Seconds of its music.
    pub tune: f32,
}

impl Lift {
    /// As it was left, years ago: on some floor, shut.
    pub fn found(c: IVec2, n: u8, floors: u8) -> Self {
        let at = (oz_core::noise::hash3(c.x, i32::from(n) + 77, c.y) * f32::from(floors) * 0.999) as u8;
        Self { up: f32::from(at), pace: 0.0, goal: at, open: 0.0, wait: 0.0, calls: 0, tune: 0.0 }
    }
    /// It stands at a floor.
    pub fn stands(&self) -> bool { (self.up - f32::from(self.goal)).abs() < 1e-4 }
    /// Nothing is going on with it.
    pub fn rests(&self) -> bool { self.stands() && self.open <= 0.0 && self.calls == 0 && self.wait <= 0.0 }
    /// One can get in and out on that floor.
    pub fn lets_in(&self, floor: u8) -> bool { self.stands() && self.goal == floor && self.open >= IS_OPEN }
    /// Somebody wants it there.
    pub fn called(&mut self, floor: u8) { self.calls |= 1 << floor }

    /// Goes on for a moment. True when it has just got somewhere.
    pub fn step(&mut self, floors: u8, dt: f32) -> bool {
        if !self.stands() {
            self.tune += dt;
            let left = f32::from(self.goal) - self.up;
            // As fast as it can still stop from.
            self.pace = (self.pace + GAINS * dt).min(FASTEST).min((2.0 * GAINS * left.abs()).sqrt().max(0.06));
            let by = self.pace * dt;
            if by < left.abs() { self.up += by.copysign(left); return false }
            (self.up, self.pace, self.wait) = (f32::from(self.goal), 0.0, STANDS_OPEN);
            self.calls &= !(1 << self.goal);
            return true;
        }
        if self.calls & (1 << self.goal) != 0 {
            self.calls &= !(1 << self.goal);
            self.wait = STANDS_OPEN;
            return self.open <= 0.0;
        }
        if self.wait > 0.0 {
            self.open = (self.open + dt / DOORS_TAKE).min(1.0);
            // Whoever is in a hurry does not stand there with the doors wide open.
            self.wait -= dt * if self.calls != 0 { 2.0 } else { 1.0 };
        } else if self.open > 0.0 {
            self.open = (self.open - dt / DOORS_TAKE).max(0.0);
        } else if let Some(next) = (0..floors).filter(|f| self.calls & (1 << f) != 0).min_by_key(|f| f.abs_diff(self.goal)) {
            (self.goal, self.pace, self.tune) = (next, 0.0, 0.0);
        }
        false
    }

    /// What of it is hard just now, as corners in the world: the cab, and every door it does not stand behind.
    pub fn boxes(&self, s: &Shaft, (low, high): (f32, f32), mut each: impl FnMut(Vec3, Vec3)) {
        let y = self.up * s.tall;
        let mut put = |lo: Vec3, hi: Vec3| { let (a, b) = s.corners(lo, hi); if a.y <= high && b.y >= low { each(a, b) } };
        put(Vec3::new(-WIDE, y - CAB_THICK, -DEEP), Vec3::new(WIDE, y + CAB_OVER, DEEP));
        put(Vec3::new(-WIDE, y + CAB_TALL, -DEEP), Vec3::new(WIDE, y + CAB_TALL + CAB_THICK, DEEP));
        let front = DEEP - 0.06;
        for x in [-1.0, 1.0] { put(Vec3::new(x * WAY_HALF, y + CAB_OVER, front).min(Vec3::new(x * WIDE, y, front)), Vec3::new((x * WAY_HALF).max(x * WIDE), y + CAB_TALL, DEEP)) }
        put(Vec3::new(-WAY_HALF, y + WAY_TALL, front), Vec3::new(WAY_HALF, y + CAB_TALL, DEEP));
        if !self.lets_in(self.goal) { put(Vec3::new(-WAY_HALF, y + CAB_OVER, front), Vec3::new(WAY_HALF, y + WAY_TALL, DEEP)) }
        for f in (0..s.floors).filter(|f| !self.lets_in(*f)) {
            let y = f32::from(f) * s.tall;
            put(Vec3::new(-WAY_HALF, y, DEEP), Vec3::new(WAY_HALF, y + WAY_TALL, DEEP + FRONT));
        }
    }
}

impl Places {
    /// How an elevator is, if there is one.
    pub fn lift(&self, c: IVec2, n: u8) -> Option<(Shaft, Lift)> {
        let s = *self.made.get(&c)?.shafts.get(usize::from(n))?;
        Some((s, self.lifts.get(&(c, n)).copied().unwrap_or_else(|| Lift::found(c, n, s.floors))))
    }
    /// What is hard of all of them in a square of land, as far as it may touch a box.
    pub(super) fn lifts_near(&self, c: IVec2, (min, max): (Vec2, Vec2), high: (f32, f32), mut each: impl FnMut(Vec3, Vec3)) {
        const REACHES: f32 = 1.2;
        let Some(k) = self.made.get(&c) else { return };
        for (n, s) in k.shafts.iter().enumerate() {
            let m = xz(s.mid);
            if m.x + REACHES < min.x || m.x - REACHES > max.x || m.y + REACHES < min.y || m.y - REACHES > max.y { continue }
            if let Some((s, l)) = self.lift(c, n as u8) { l.boxes(&s, high, &mut each) }
        }
    }
}

impl Game {
    /// The elevator somebody is in: which, and what it is like.
    pub fn lift_about(&self, at: Vec3) -> Option<((IVec2, u8), Shaft, Lift)> {
        let c = super::world::chunk_of(at);
        let many = self.places.made.get(&c)?.shafts.len() as u8;
        (0..many).find_map(|n| self.places.lift(c, n).filter(|(s, l)| s.is_in(at, l.up)).map(|(s, l)| ((c, n), s, l)))
    }

    /// Somebody wants one of them on a floor.
    pub(super) fn lift_called(&mut self, who: Who, c: IVec2, n: u8, floor: u8) {
        let Some((s, mut l)) = self.places.lift(c, n) else { return };
        if floor >= s.floors { return }
        // It goes as far up as one has fought, and no further.
        if floor > self.places.lift_goes_to(c) && floor > l.goal {
            self.tell_one(who, Tell::Toast("IT GOES NO HIGHER THAN YOU HAVE CLEARED. TAKE THE STAIRS.".into()));
            self.tell(Tell::Cue { cue: Cue::Locked, at: s.place(Vec3::Y * (l.up * s.tall + 1.0)) });
            return;
        }
        let first = !self.places.lifts.contains_key(&(c, n));
        l.called(floor);
        self.tell(Tell::Cab { chunk: c, n, lift: l });
        // It has stood there for years. Somebody may have been waiting in it for all of them.
        let at = s.place(Vec3::Y * (l.up * s.tall + 0.1));
        if first && !l.stands_at(floor) && self.rng.chance(OCCUPIED) && !self.everybody().any(|p| s.is_in(p, l.up)) && !self.witnessed(at) {
            let level = super::world::level_at(xz(at)).max(1);
            let f = self.comes_by(Comes::Before, Kind::Bellhop, level, at);
            (f.at, f.mood, f.yaw) = (at, Mood::Idle, s.out.x.atan2(-s.out.z));
        }
    }

    /// Takes everybody who stands in one along with it.
    pub(super) fn lifts_step(&mut self, dt: f32) {
        let mut moving: Vec<((IVec2, u8), Lift)> = self.places.lifts.iter().filter(|(_, l)| !l.rests()).map(|(k, l)| (*k, *l)).collect();
        moving.sort_by_key(|(k, _)| (k.0.x, k.0.y, k.1));
        for (k, was) in moving {
            let Some(s) = self.places.made.get(&k.0).and_then(|c| c.shafts.get(usize::from(k.1))).copied() else { continue };
            let mut now = was;
            let there = now.step(s.floors, dt);
            let shuts = now.stands() && now.wait <= 0.0 && now.open > 0.0;
            // It never shuts on anybody. That is for the one to say who sees all of them.
            let held = self.keeps && shuts && (self.everybody().any(|p| s.between(p, now.up)) || self.foes.iter().any(|f| f.alive() && s.between(f.at, now.up)));
            if held { now.wait = LETS_BY }
            let by = (now.up - was.up) * s.tall;
            self.places.lifts.insert(k, now);
            if by != 0.0 {
                let floor = s.mid.y + now.up * s.tall + CAB_OVER;
                if s.is_in(self.hero.at, was.up) {
                    if self.hero.on_ground { self.hero.at.y = floor } else { self.hero.at.y += by }
                }
                if self.keeps { for f in self.foes.iter_mut().filter(|f| s.is_in(f.at, was.up)) { f.at.y += by } }
                for d in self.drops.iter_mut().filter(|d| s.is_in(d.at, was.up)) { d.at.y += by }
            }
            let at = s.place(Vec3::new(0.0, now.up * s.tall + 1.2, DEEP));
            let hears = self.hero.at.distance(at) < HEARD_FROM;
            if !hears { if held { self.tell(Tell::Cab { chunk: k.0, n: k.1, lift: now }) } continue }
            if there { self.news.push(News::CueAt(Cue::Chime, at)) }
            if was.open <= 0.0 && now.open > 0.0 || was.open >= 1.0 && now.open < 1.0 { self.news.push(News::CueAt(Cue::Slides, at)) }
            if !now.stands() && s.is_in(self.hero.at, now.up) && ((was.tune / TUNE_SECONDS).floor() < (now.tune / TUNE_SECONDS).floor() || was.stands()) { self.news.push(News::CueAt(Cue::Muzak, at + Vec3::Y * 0.9)) }
            if held { self.tell(Tell::Cab { chunk: k.0, n: k.1, lift: now }) }
        }
    }

    /// Presses a button of one of them.
    pub(super) fn presses_floor(&mut self, chunk: IVec2, n: u8, floor: u8) {
        self.cue(Cue::Click);
        self.ask(Ask::Lift { chunk, n, floor });
    }

    /// What is written on a button.
    pub(super) fn lift_words(&self, c: IVec2, n: u8, floor: u8) -> Option<String> {
        let (s, l) = self.places.lift(c, n)?;
        if !s.is_in(self.hero.at, l.up) { return (!l.lets_in(floor)).then(|| if l.calls & (1 << floor) != 0 || l.goal == floor && !l.stands() { "IT IS COMING".into() } else { "CALL THE ELEVATOR".to_string() }) }
        Some(if l.stands_at(floor) { "OPEN THE DOORS".into() } else if floor > self.places.lift_goes_to(c) { format!("FLOOR {} IS NOT CLEARED", floor + 1) } else { format!("FLOOR {} OF {}", floor + 1, s.floors) })
    }
}

impl Lift {
    fn stands_at(&self, floor: u8) -> bool { self.stands() && self.goal == floor }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    fn shaft() -> Shaft { Shaft { mid: Vec3::new(8.0, 0.1, 9.0), out: Vec3::X, tall: 3.2, floors: 8 } }

    #[test]
    fn it_goes_where_it_is_called_and_lets_one_out() {
        let mut l = Lift { up: 0.0, pace: 0.0, goal: 0, open: 0.0, wait: 0.0, calls: 0, tune: 0.0 };
        assert!(l.rests());
        l.called(6);
        l.called(2);
        let (mut stops, mut was) = (Vec::new(), l.up);
        for _ in 0..60 * 60 {
            if l.step(8, DT) { stops.push(l.goal) }
            assert!((l.up - was).abs() <= FASTEST * DT + 1e-4, "it jumps");
            assert!(l.stands() || l.open <= 0.0, "it goes with its doors open");
            was = l.up;
        }
        assert_eq!(stops, [2, 6], "the near one first");
        assert!(l.rests() && l.goal == 6);
        // Called to where it is it only opens.
        l.called(6);
        for _ in 0..90 { l.step(8, DT); }
        assert!(l.lets_in(6) && !l.lets_in(5));
    }

    #[test]
    fn every_button_is_in_the_cab_and_none_lies_on_another() {
        let s = Shaft { floors: 12, ..shaft() };
        for f in 0..s.floors {
            let k = s.knob(f);
            assert!(k.x < WIDE && k.z.abs() < DEEP && k.y > 0.6 && k.y < 1.9, "{f}: {k}");
            for o in 0..f { assert!(s.knob(o).distance(k) > KNOB.x * 2.0) }
        }
    }

    #[test]
    fn nobody_falls_down_a_shaft() {
        let s = shaft();
        let l = Lift { up: 3.0, pace: 0.0, goal: 3, open: 1.0, wait: 1.0, calls: 0, tune: 0.0 };
        let meets = |floor: u8| { let p = s.place(Vec3::new(0.0, f32::from(floor) * s.tall + 1.0, DEEP + FRONT / 2.0)); let mut hit = false; l.boxes(&s, (f32::MIN, f32::MAX), |a, b| hit |= p.cmpgt(a).all() && p.cmplt(b).all()); hit };
        for f in 0..s.floors { assert_eq!(meets(f), f != 3, "floor {f}") }
    }
}
