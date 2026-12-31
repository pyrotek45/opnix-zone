//! How they come into the world. Nobody is simply there from one moment to the next: whoever comes
//! where it could be seen climbs out of the ground, comes down out of the dark or jumps out of
//! something, and everybody else begins where nobody is looking.

use super::{
    body::{look, xz},
    foe::Foe,
    game::{Game, Tell},
};
use crate::data::{cues::Cue, foes::{Build, Kind}};
use glam::Vec3;
use oz_core::noise::smooth;
use serde::{Deserialize, Serialize};

/// The way one of them came.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Comes {
    /// It was there before anybody looked.
    #[default]
    Before,
    /// Out of the ground, hands first.
    Ground,
    /// Down out of the dark, for those who fly.
    Above,
    /// Out of something, or out of somebody.
    Out,
}

/// Seconds one as tall as a man takes to climb out, and the least and the most for all others.
const CLIMBS: f32 = 1.25;
const CLIMBS_LEAST: f32 = 0.8;
const CLIMBS_MOST: f32 = 2.6;
/// Seconds it takes to come down, and from how many metres up.
const SWOOPS: f32 = 1.7;
const FROM_ABOVE: f32 = 26.0;
/// Seconds one that jumps out of something takes to unfold, and how small it begins.
const UNFOLDS: f32 = 0.4;
const FOLDED: f32 = 0.3;
/// The fog has to end before the land that is drawn does (`client::scene::DRAWS`), or what comes into the picture is seen coming.
/// Metres one sees at curfew, and how many more in full grey: beyond them the fog has everything.
const SEES_AT_NIGHT: f32 = 54.0;
const SEES_BY_DAY: f32 = 36.0;
/// What counts as in front of somebody: the cosine of half of what they see, and a little more for
/// a head that turns.
const IN_FRONT: f32 = 0.3;
/// Nearer than this a noise behind somebody makes them look at once.
const AT_ONES_BACK: f32 = 7.0;
/// A place is looked at this high; and of one that is taller, this far below the top of it as well.
const LOOKED_AT: f32 = 1.2;
const BELOW_TOP: f32 = 0.2;
/// Of the way to where nothing is seen any more, how much is far enough for a dark thing in the dark.
const FOG_HIDES: f32 = 0.85;
/// How often another place near by is tried before one climbs out of the ground after all.
const TRIES: usize = 10;

/// Metres to where the fog has everything, for how light it is and how clear a night.
pub fn sees_to(grey: f32, clear: f32) -> f32 {
    (SEES_AT_NIGHT + SEES_BY_DAY * grey) * clear
}

impl Foe {
    /// How far it has come, from 0 to 1, for as long as it is still coming.
    pub fn coming(&self) -> Option<f32> {
        let long = match self.comes {
            Comes::Before => return None,
            Comes::Ground => (CLIMBS * (self.kind.facts().tall / 1.8).sqrt()).clamp(CLIMBS_LEAST, CLIMBS_MOST),
            Comes::Above => SWOOPS,
            Comes::Out => UNFOLDS,
        };
        (self.age < long).then(|| (self.age / long).clamp(0.0, 1.0))
    }
    /// It can do nothing yet but come.
    pub fn climbs(&self) -> bool {
        matches!(self.comes, Comes::Ground | Comes::Above) && self.coming().is_some()
    }
    /// Metres it is over where it will stand, or under it.
    pub fn lift(&self) -> f32 {
        let Some(k) = self.coming() else { return 0.0 };
        match self.comes {
            // The arms first, then a pull, then the rest.
            Comes::Ground => -self.deep() * (1.0 - 0.35 * smooth((k * 2.4).min(1.0)) - 0.65 * smooth(((k - 0.4) / 0.6).clamp(0.0, 1.0))),
            Comes::Above => FROM_ABOVE * (1.0 - k).powi(2),
            _ => 0.0,
        }
    }
    /// How large it is, of what it will be.
    pub fn grown(&self) -> f32 {
        match (self.comes, self.coming()) {
            (Comes::Out, Some(k)) => FOLDED + (1.0 - FOLDED) * smooth(k),
            _ => 1.0,
        }
    }
    fn deep(&self) -> f32 {
        let f = self.kind.facts();
        f.tall * if f.build == Build::Tripod { 1.0 } else { 1.12 }
    }
}

impl Game {
    /// Metres to which anybody can see now.
    pub fn sight(&self) -> f32 {
        sees_to(self.grey(), self.omen().map_or(1.0, |n| n.facts().clear))
    }

    /// Whether somebody would see it if a thing changed there: near enough, in front of them, and
    /// with nothing in between.
    pub fn witnessed(&self, at: Vec3) -> bool {
        self.sees_it(at, AT_ONES_BACK)
    }
    /// Whether anybody has it before their eyes: what stands right behind them is not seen.
    pub(super) fn looked_at(&self, at: Vec3) -> bool {
        self.sees_it(at, 0.0)
    }
    /// Whether anybody sees something there, or has it this near (m) behind them.
    fn sees_it(&self, at: Vec3, back: f32) -> bool {
        let far = self.sight();
        let sees = |eye: Vec3, yaw: f32, pitch: f32| {
            let d = at + Vec3::Y * LOOKED_AT - eye;
            let long = xz(d).length();
            long < far && (long < back || xz(look(yaw, pitch)).normalize_or_zero().dot(xz(d) / long) > IN_FRONT) && self.places.sees(eye, at + Vec3::Y * LOOKED_AT)
        };
        sees(self.hero.eye(), self.hero.yaw, 0.0) || self.mates.iter().any(|m| sees(m.at + Vec3::Y * 1.6, m.pose.yaw, 0.0))
    }

    /// Whether anybody would see it, whichever way they turned: nothing is in between, and it is not lost in the fog.
    pub fn could_see(&self, at: Vec3) -> bool {
        let far = self.sight() * FOG_HIDES;
        self.everybody().any(|p| xz(p - at).length() < far && self.places.sees(p + Vec3::Y * 1.6, at + Vec3::Y * LOOKED_AT))
    }

    /// A place on open ground near this one that nobody is looking at.
    pub(super) fn unseen_near(&mut self, at: Vec3, reach: f32) -> Option<Vec3> {
        if !self.witnessed(at) { return Some(at) }
        for n in 0..TRIES {
            let (a, r) = (self.rng.range(0.0, std::f32::consts::TAU), reach * (0.3 + 0.7 * n as f32 / TRIES as f32));
            let p = Vec3::new(at.x + a.sin() * r, 0.0, at.z + a.cos() * r);
            let p = Vec3::new(p.x, self.places.ground(p.x, p.z) + 0.05, p.z);
            if self.places.at(p).is_none_or(|k| k.home(p + Vec3::Y * 0.5).is_some()) || Self::in_sanctuary(p) || self.places.blocked(p, 0.4, 1.8).is_some() { continue }
            if !self.witnessed(p) { return Some(p) }
        }
        None
    }

    /// One that comes now. If nobody sees the place it is there; if somebody does they see it come.
    pub fn comes_in(&mut self, kind: Kind, level: u8, at: Vec3) -> &mut Foe {
        // A tall one, or one in the air, is seen over what hides the ground it comes to.
        let top = kind.aloft() + kind.facts().tall - BELOW_TOP - LOOKED_AT;
        let seen = self.witnessed(at) || top > 0.5 && self.witnessed(at + Vec3::Y * top);
        let how = if !seen { Comes::Before } else if kind.aloft() > 0.0 { Comes::Above } else { Comes::Ground };
        self.comes_by(how, kind, level, at)
    }

    /// The same, in a way of one's choice.
    pub fn comes_by(&mut self, how: Comes, kind: Kind, level: u8, at: Vec3) -> &mut Foe {
        match how {
            Comes::Ground => self.tell(Tell::Cue { cue: Cue::Dig, at }),
            Comes::Above => self.tell(Tell::Cue { cue: Cue::WhooshBig, at: at + Vec3::Y * 4.0 }),
            Comes::Before | Comes::Out => {}
        }
        let f = self.spawn(kind, level, at);
        f.comes = how;
        f
    }
}
