//! What one does is seen and heard by the others as well. Nobody has to think of it where something
//! happens: whatever is news on one machine is looked through here after every step, and what anybody
//! near would see or hear of it is told to them, with its place, and with the step it was in.

use super::{
    body::look,
    game::{Ask, EMOTES_FROM, FIVES, Game, News, Who},
};
use crate::data::{cues::Cue, stuff::Element};
use glam::Vec3;
use oz_core::model::Paint;
use serde::{Deserialize, Serialize};

/// The most of it that is told of one step: more than that nobody makes out.
pub(super) const SHOWS_MOST: usize = 24;
/// Marks on walls that one shot leaves for the others: a load of shot makes many.
const STRUCK_MOST: usize = 4;
/// From how loud on a step is told of.
const STEP_HEARD: f32 = 0.05;
/// Metres before the eyes at which something in one's hands is.
const IN_HAND: f32 = 0.6;
/// Metres from where two hands meet within which it is one's own hand.
const OWN_HAND: f32 = 2.7;

/// Something somebody else did or felt, for eyes and ears.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shows {
    Cue { cue: Cue, at: Vec3 },
    /// One of them was hit: where, which way that went, and how hard, from 0 to 1.
    Hits { foe: u32, at: Vec3, way: Vec3, hard: f32, head: bool, element: Element },
    Struck { at: Vec3, normal: Vec3, paint: Paint },
    Parry { at: Vec3 },
    /// They stepped aside at the last moment.
    Clean { at: Vec3 },
    Step { at: Vec3, paint: Paint, loud: f32 },
    /// The front of a car, and how hard it was.
    Crash { at: Vec3, hard: f32 },
    Ram { at: Vec3, way: Vec3, hard: f32 },
    Ice { at: Vec3, how: f32 },
    Sinks { at: Vec3 },
    Hurt { at: Vec3, from: Vec3 },
    Dummy { at: Vec3 },
    Five { at: Vec3 },
    Speech { at: Vec3, words: String },
    Rises { at: Vec3, good: bool },
    /// A blow that shook the ground.
    Slam { at: Vec3, reach: f32 },
}

impl Shows {
    /// Where it is, and every number in it.
    fn places(&self) -> [Vec3; 2] {
        match self {
            Self::Cue { at, .. } | Self::Parry { at } | Self::Clean { at } | Self::Sinks { at } | Self::Dummy { at } | Self::Five { at } | Self::Speech { at, .. } | Self::Rises { at, .. } => [*at, Vec3::ZERO],
            Self::Hits { at, way, hard, .. } | Self::Ram { at, way, hard } => [*at, *way * if hard.is_finite() { 1.0 } else { f32::NAN }],
            Self::Struck { at, normal, .. } => [*at, *normal],
            Self::Hurt { at, from } => [*at, *from],
            Self::Step { at, loud: n, .. } | Self::Crash { at, hard: n } | Self::Ice { at, how: n } | Self::Slam { at, reach: n } => [*at, Vec3::splat(*n)],
        }
    }
    /// It is something that can be, so near to whoever says so.
    pub(super) fn is_sound(&self, from: Vec3, reach: f32) -> bool {
        let [at, other] = self.places();
        at.is_finite() && other.is_finite() && at.distance(from) < reach && !matches!(self, Self::Speech { words, .. } if words.len() > 200)
    }
}

/// Metres round it a blow on the ground is seen to shake it, at the most.
const SLAM_MOST: f32 = 4.0;

/// Whether others hear it when it sounds from somebody: what hands, feet and engines do, but not what only
/// their own screen says to them.
fn carries(cue: Cue) -> bool {
    use Cue::*;
    matches!(cue, Dry | MagOut | MagIn | Rack | Shell | Swap | Jam | Whoosh | WhooshBig | Clang | Thud | Crunch | Block | Dodge | Land | Jump | Splash | WoodHit | WoodBreak | Hammer | Chest | Locked | Knock | Heal | Eat | Down | Lamp | Craft | Sizzle | Start | Stall | CarDoor | Pluck | Clap | Dig | Vault | Reel | Spray | Dial | Burn | Glass | Bark)
}

impl Game {
    /// What has come up here since this was asked last is shown to the others.
    pub(super) fn shares_news(&mut self) {
        let from = if self.shared_to > self.news.len() { 0 } else { self.shared_to };
        self.shared_to = self.news.len();
        if from == self.shared_to || self.mates.is_empty() { return }
        let mut struck = 0;
        let mut all: Vec<Shows> = Vec::new();
        for n in &self.news[from..] {
            let Some(s) = self.seen_of(n) else { continue };
            if matches!(s, Shows::Struck { .. }) { struck += 1; if struck > STRUCK_MOST { continue } }
            if all.len() < SHOWS_MOST && !all.contains(&s) { all.push(s) }
        }
        if !all.is_empty() { self.ask(Ask::Shows(all)) }
    }
    /// Everything that is news by now is known to the others already, or they find it out by themselves.
    pub(super) fn all_know(&mut self) {
        self.shared_to = self.news.len();
    }
    /// Something every machine finds out by itself.
    pub(super) fn here(&mut self, n: News) {
        self.shares_news();
        self.news.push(n);
        self.all_know();
    }
    /// What there is new, for whoever draws and plays it.
    pub fn take_news(&mut self) -> Vec<News> {
        self.shares_news();
        self.shared_to = 0;
        std::mem::take(&mut self.news)
    }

    fn seen_of(&self, n: &News) -> Option<Shows> {
        let h = &self.hero;
        let hand = h.eye() + look(h.yaw, h.pitch) * IN_HAND - Vec3::Y * 0.3;
        Some(match n {
            News::Cue(c) if carries(*c) => Shows::Cue { cue: *c, at: hand },
            News::CueAt(c, at) if matches!(c, Cue::Clang | Cue::Bark) => Shows::Cue { cue: *c, at: *at },
            News::Harm { at, amount, head, element, foe } if *foe != 0 => Shows::Hits { foe: *foe, at: *at, way: (*at - h.eye()).normalize_or(Vec3::Z), hard: (amount / 40.0).clamp(0.25, 1.0), head: *head, element: *element },
            News::Struck { at, normal, paint } => Shows::Struck { at: *at, normal: *normal, paint: *paint },
            News::Parry { at } => Shows::Parry { at: *at },
            News::Clean => Shows::Clean { at: h.at + Vec3::Y },
            News::Step { surface, loud } if *loud > STEP_HEARD => Shows::Step { at: h.at, paint: *surface, loud: *loud },
            News::Crash(hard) => { let c = self.my_car()?; Shows::Crash { at: c.out(Vec3::new(0.0, 0.6, -c.half().z)), hard: *hard } }
            News::Ram { at, way, hard } => Shows::Ram { at: *at, way: *way, hard: *hard },
            News::Ice { at, how } => Shows::Ice { at: *at, how: *how },
            News::Sinks { at } => Shows::Sinks { at: *at },
            News::Hurt { from, .. } => Shows::Hurt { at: h.at + Vec3::Y, from: *from },
            News::Down => Shows::Cue { cue: Cue::Down, at: h.at },
            News::Dummy(at) => Shows::Dummy { at: *at },
            News::Five(at) => Shows::Five { at: *at },
            News::Speech { at, words } => Shows::Speech { at: *at, words: words.clone() },
            News::Level(_) | News::Hot => Shows::Rises { at: h.at, good: true },
            _ => return None,
        })
    }

    pub(super) fn hears_shows(&mut self, who: Who, all: Vec<Shows>) {
        for s in all {
            self.news.push(match s {
                Shows::Cue { cue, at } => News::CueAt(cue, at),
                Shows::Struck { at, normal, paint } => News::Struck { at, normal, paint },
                Shows::Ice { at, how } => News::Ice { at, how },
                Shows::Sinks { at } => News::Sinks { at },
                Shows::Dummy { at } => News::Dummy(at),
                Shows::Slam { at, reach } => News::Blast { at, reach: reach.clamp(0.0, SLAM_MOST), element: Element::None },
                Shows::Speech { at, words } => News::Speech { at, words },
                Shows::Rises { at, good } => News::Rises { at, good },
                // Both hands have felt that one.
                Shows::Five { at } if at.distance(self.hero.at) < OWN_HAND && self.pose().doing == EMOTES_FROM + FIVES => continue,
                what => News::Others { who, what },
            });
        }
    }
}
