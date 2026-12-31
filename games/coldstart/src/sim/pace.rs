//! Never too long without anything. For everybody who plays it is counted how long and how far they have
//! gone since something worth telling happened to them: a fight, a find, a meeting. When that has been
//! long enough something comes: small or large, never the same as lately, never two of one flavour one
//! after the other, and never in the middle of a fight. How long is long enough is drawn anew each time,
//! for quiet has its use too.

use super::{
    body::xz,
    game::{Game, Who},
    world::CHUNK,
};
use crate::data::{
    encounters::{Flavour, Meeting},
    happenings::{HAPPENINGS, Prop},
};
use glam::Vec3;
use std::collections::VecDeque;

/// Seconds on foot after which something comes: after something small, and after something large.
const AFTER_SMALL: std::ops::Range<f32> = 42.0..62.0;
const AFTER_LARGE: std::ops::Range<f32> = 50.0..80.0;
/// Metres after which it does for whoever is fast.
const METRES: std::ops::Range<f32> = 450.0..750.0;
/// How much of the time counts for somebody who stands about, and for somebody under a roof.
const STANDING: f32 = 0.25;
const INDOORS: f32 = 0.5;
/// Slower than this is standing, in metres a second.
const MOVES: f32 = 1.0;
/// A step longer than this is no step: somebody woke up somewhere else.
const JUMPS: f32 = 60.0;
/// Each second, and each metre, in a fight takes away so many of those that went by without anything.
const FIGHT_COUNTS: f32 = 4.0;
/// Metres within which a hunter makes it a fight, and seconds a wound does.
const FIGHT_NEAR: f32 = 32.0;
const FIGHT_FOR: f32 = 5.0;
/// Metres up to which what happens has happened to somebody.
const TELLS_TO: f32 = 75.0;
/// Seconds between two tries when there was no room for anything.
const TRIES_EVERY: f32 = 1.0;
/// Tries after which anything small will do.
const ENOUGH_TRIES: u32 = 3;
/// How many of the last are not to come again, and how many of the small ones, of which there are fewer.
const REMEMBERS: usize = 16;
const REMEMBERS_SMALL: usize = 2;
/// How often it is something small, and how often one of the [`HAPPENINGS`] rather than a meeting.
const SMALL: f32 = 0.2;
const HAPPENS: f32 = 0.4;
/// How often it may be a wonder or a joke. They are the salt: a world of nothing else is only odd.
const ODD: f32 = 0.22;

/// How long it has been, for one of them.
#[derive(Clone, Copy, Debug)]
struct Walked {
    who: Who,
    at: Vec3,
    seconds: f32,
    metres: f32,
}

/// What came: one of the [`HAPPENINGS`], or a [`Meeting`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    Happening(usize),
    Meeting(Meeting),
}

/// What the pace keeps in mind.
pub struct Pace {
    walked: Vec<Walked>,
    /// Seconds and metres until something is due.
    due: (f32, f32),
    /// What came lately, the last one at the end.
    pub came: VecDeque<Came>,
    small: VecDeque<Meeting>,
    last: Option<Flavour>,
    known: usize,
    tries: u32,
    again: f32,
}

impl Default for Pace {
    fn default() -> Self {
        Self { walked: Vec::new(), due: (AFTER_SMALL.start, METRES.start), came: VecDeque::new(), small: VecDeque::new(), last: None, known: 0, tries: 0, again: 0.0 }
    }
}

/// What one of the [`HAPPENINGS`] does for whoever meets it, as far as it can be seen from outside.
pub fn flavour(what: usize) -> Flavour {
    match HAPPENINGS[what % HAPPENINGS.len()].prop {
        Prop::Stranger | Prop::Pinned | Prop::Camper | Prop::Small | Prop::BusStop => Flavour::People,
        Prop::Body | Prop::Phone | Prop::Grave | Prop::Television | Prop::Radio | Prop::Poster => Flavour::Story,
        Prop::Crate | Prop::Parachute | Prop::Vending | Prop::Suitcase | Prop::Bike | Prop::Spilt | Prop::Burning => Flavour::Loot,
        Prop::Gramophone | Prop::Well | Prop::Statue | Prop::Carousel | Prop::Balloon | Prop::Choir | Prop::Door | Prop::Lift | Prop::Mirror => Flavour::Wonder,
        Prop::Cage | Prop::Nest | Prop::Engine | Prop::ScrapMan | Prop::GasBottle => Flavour::Danger,
        Prop::Piano | Prop::Pram | Prop::Feast | Prop::Jukebox | Prop::Drum | Prop::IceCream | Prop::Rockets => Flavour::Humour,
    }
}

impl Game {
    /// Something has happened here that whoever is near will remember: they are left in peace for a while.
    /// For everything in the world that is worth stopping for.
    pub fn worth_telling(&mut self, at: Vec3) {
        for w in &mut self.pace.walked { if xz(w.at - at).length() < TELLS_TO { (w.seconds, w.metres) = (0.0, 0.0) } }
    }

    /// Seconds since something worth telling happened to somebody, as far as they were walking.
    pub fn quiet_for(&self, who: Who) -> f32 {
        self.pace.walked.iter().find(|w| w.who == who).map_or(0.0, |w| w.seconds)
    }

    /// Whether somebody there is in a fight.
    fn fights(&self, who: Who, at: Vec3) -> bool {
        who == self.me && self.hero.since_hurt < FIGHT_FOR || self.foes.iter().any(|f| f.alive() && f.wild() && f.hunts() && !f.mind.flees && f.at.distance(at) < FIGHT_NEAR)
    }

    pub(super) fn pace_step(&mut self, dt: f32) {
        let ones = self.ones();
        self.pace.walked.retain(|w| ones.iter().any(|o| o.who == w.who));
        if self.known.len() > self.pace.known { let at = self.known.last().map(|k| k.at); if let Some(c) = at { let mid = (c.as_vec2() + 0.5) * CHUNK; self.worth_telling(Vec3::new(mid.x, 0.0, mid.y)) } }
        self.pace.known = self.known.len();
        self.finds_are_enough(&ones);
        let mut due = None;
        for o in &ones {
            let calm = !self.fights(o.who, o.at);
            let under = self.places.roofed(o.at);
            let k = self.pace.walked.iter().position(|w| w.who == o.who).unwrap_or_else(|| { self.pace.walked.push(Walked { who: o.who, at: o.at, seconds: 0.0, metres: 0.0 }); self.pace.walked.len() - 1 });
            let (secs, metres) = self.pace.due;
            let w = &mut self.pace.walked[k];
            let gone = xz(o.at - w.at).length();
            w.at = o.at;
            if o.down || Self::in_sanctuary(o.at) { (w.seconds, w.metres) = (0.0, 0.0); continue }
            // A long fight is as good as anything else that comes; one that was only driven past is not.
            if !calm { (w.seconds, w.metres) = ((w.seconds - dt * FIGHT_COUNTS).max(0.0), (w.metres - gone.min(JUMPS) * FIGHT_COUNTS).max(0.0)); continue }
            if gone < JUMPS { w.metres += gone }
            w.seconds += dt * if gone < MOVES * dt { STANDING } else if under && !o.rides { INDOORS } else { 1.0 };
            if w.seconds >= secs || o.rides && w.metres >= metres { due = Some(*o) }
        }
        self.pace.again -= dt;
        let Some(o) = due else { self.pace.tries = 0; return };
        if self.pace.again > 0.0 { return }
        self.pace.again = TRIES_EVERY;
        self.pace.tries += 1;
        if !self.brings_something(o.at, o.vel) { return }
        let small = self.pace.small.back().is_some_and(|m| self.pace.came.back() == Some(&Came::Meeting(*m)));
        self.pace.tries = 0;
        self.pace.due = (if small { self.rng.range(AFTER_SMALL.start, AFTER_SMALL.end) } else { self.rng.range(AFTER_LARGE.start, AFTER_LARGE.end) }, self.rng.range(METRES.start, METRES.end));
    }

    /// One thing or another, near somebody who goes this way. False when there was no room for it.
    fn brings_something(&mut self, at: Vec3, vel: Vec3) -> bool {
        if self.calls_again_near(at, vel) { let what = self.encounters.last().map_or(Meeting::CallsAgain, |e| e.what); self.remember_came(Came::Meeting(what), what.facts().flavour); self.worth_telling(at); return true }
        let last = self.pace.last;
        let came: Vec<Came> = self.pace.came.iter().copied().collect();
        let roll = self.rng.unit();
        let odd_too = self.rng.chance(ODD);
        let suits = |f: Flavour| Some(f) != last && (odd_too || !matches!(f, Flavour::Wonder | Flavour::Humour));
        let small = roll < SMALL || self.pace.tries > ENOUGH_TRIES;
        if !small && roll < SMALL + HAPPENS {
            let Some(what) = self.happen(at, vel, |w| suits(flavour(w)) && !came.contains(&Came::Happening(w))) else { return false };
            self.remember_came(Came::Happening(what), flavour(what));
            self.worth_telling(at);
            return true;
        }
        let lately: Vec<Meeting> = self.pace.small.iter().copied().collect();
        let ice = self.places.ice(at);
        let fits = |m: Meeting| if small { !lately.contains(&m) && suits(m.facts().flavour) } else { suits(m.facts().flavour) && !came.contains(&Came::Meeting(m)) };
        let Some(what) = self.meeting_for(small, ice, fits) else { return false };
        if !self.meet_near(what, at, vel) { return false }
        self.remember_came(Came::Meeting(what), what.facts().flavour);
        self.worth_telling(at);
        true
    }

    fn remember_came(&mut self, came: Came, flavour: Flavour) {
        let p = &mut self.pace;
        p.last = Some(flavour);
        p.came.push_back(came);
        if p.came.len() > REMEMBERS { p.came.pop_front(); }
        if let Came::Meeting(m) = came && m.facts().small { p.small.push_back(m); if p.small.len() > REMEMBERS_SMALL { p.small.pop_front(); } }
    }
}
