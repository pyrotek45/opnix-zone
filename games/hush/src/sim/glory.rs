//! What fighting well is worth. One of them felled soon after another makes a *streak*, which
//! is everybody's: it pays more the longer it gets, every tenth rings out and staggers whoever
//! is near, and it is cut short by being hurt. And when a floor is over, those who did most of
//! something are told so before everybody, with a purse.

use super::game::{Fx, Game, Snd};
use crate::data::{arms::Element, foes::Kind};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Seconds until the next has to fall, and what a real wound takes off that.
const LASTS: f32 = 12.0;
const A_WOUND_COSTS: f32 = 4.0;
/// What of a life has to go at once to be a real wound.
const A_WOUND: f32 = 0.05;
/// What the streak is called from so many on. Each step pays another share.
pub const NAMES: [(u32, &str); 5] = [(3, "WARM"), (6, "KEEN"), (10, "FIERCE"), (16, "RINGING"), (25, "UNHEARD OF")];
/// Gold for each that falls, a step of the streak: a share of what one of them carries.
const PAYS: f32 = 0.3;
/// Every so many ring out: how far, and how hard it shakes them.
const RINGS_EVERY: u32 = 10;
const RING_REACH: f32 = 7.0;
const RING_SHAKES: f32 = 3.5;
/// What an honour is worth: gold, and gold for every level the floor is.
const PURSE: f32 = 20.0;
const PURSE_A_LEVEL: f32 = 6.0;

/// The streak they are on, all of them together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Glory {
    pub streak: u32,
    /// Seconds until it is over.
    pub left: f32,
}

impl Glory {
    /// How far up [`NAMES`] it has got: 0 is not yet anywhere.
    pub fn step(&self) -> usize {
        NAMES.iter().take_while(|(n, _)| self.streak >= *n).count()
    }
    pub fn name(&self) -> &'static str {
        self.step().checked_sub(1).map_or("", |i| NAMES[i].1)
    }
    /// How much of its time is left, 0..1.
    pub fn along(&self) -> f32 {
        (self.left / LASTS).clamp(0.0, 1.0)
    }
}

/// One delver's part in a floor, to be told when all of them leave it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Share {
    who: u8,
    felled: u32,
    dealt: f32,
    hardest: f32,
    lifted: u32,
}

impl Game {
    /// Time goes by for the streak. On every machine: a guest counts along.
    pub(super) fn glory_step(&mut self, dt: f32) {
        if self.glory.streak == 0 {
            return;
        }
        if !self.away {
            let now: Vec<(u8, f32)> = self.bodies().map(|(id, b, _)| (id, b.life / b.max_life.max(1.0))).collect();
            let wounds = now.iter().filter(|(id, life)| self.lives.iter().any(|(i, was)| i == id && was - life > A_WOUND)).count();
            self.glory.left -= A_WOUND_COSTS * wounds as f32;
            self.lives = now;
        }
        self.glory.left -= dt;
        if self.glory.left <= 0.0 {
            self.glory = Glory::default();
        }
    }

    /// One of them fell, by whoever is in hand.
    pub(super) fn glory_felled(&mut self, kind: Kind, at: Vec2) {
        let before = self.glory.step();
        self.glory.streak += 1;
        self.glory.left = LASTS;
        self.ways.now.streak = self.ways.now.streak.max(self.glory.streak);
        let step = self.glory.step();
        let level = self.level();
        if step > 0 {
            let gold = (kind.facts().hits * (0.8 + level * 0.32) * PAYS * step as f32).ceil() as u32;
            self.everyone(|g| g.save.earn(gold));
        }
        if step > before {
            self.sound_at(Snd::Ready, at);
            self.fx.push(Fx::Rumble(0.3, 0.5, 0.15));
        }
        if self.glory.streak.is_multiple_of(RINGS_EVERY) {
            self.ring_out(at);
        }
    }

    fn ring_out(&mut self, at: Vec2) {
        self.fx.push(Fx::Wave { at, radius: RING_REACH, element: Element::Light });
        self.fx.push(Fx::Shake(0.4));
        self.sound_at(Snd::HighBell, at);
        for i in self.near_in_sight(at, RING_REACH) {
            if !self.foes[i].kind.is_lord() && self.foes[i].awake() {
                self.foes[i].stance -= RING_SHAKES;
                self.foe_shaken(i);
            }
        }
    }

    // ---- honours -----------------------------------------------------------------------

    fn part_of(&mut self, who: u8) -> &mut Share {
        let shares = &mut self.night.shares;
        let i = shares.iter().position(|s| s.who == who).unwrap_or_else(|| {
            shares.push(Share { who, ..Share::default() });
            shares.len() - 1
        });
        &mut shares[i]
    }

    /// Somebody hurt one of them, or ended it.
    pub(super) fn credit(&mut self, who: u8, dealt: f32, felled: bool) {
        if self.away || self.others.is_empty() {
            return;
        }
        let s = self.part_of(who);
        s.dealt += dealt;
        s.hardest = s.hardest.max(dealt);
        s.felled += u32::from(felled);
    }

    /// Somebody got a friend up.
    pub(super) fn credit_lift(&mut self, who: u8) {
        if !self.away {
            self.part_of(who).lifted += 1;
        }
    }

    /// On the way down, everybody hears who did what, and it is worth something to them.
    pub(super) fn tell_shares(&mut self) {
        let shares = std::mem::take(&mut self.night.shares);
        if shares.len() < 2 {
            return;
        }
        let purse = (PURSE + PURSE_A_LEVEL * self.level()) as u32;
        let best = |by: fn(&Share) -> f32| shares.iter().max_by(|a, b| by(a).total_cmp(&by(b))).map(|s| (s.who, by(s) as u32)).filter(|w| w.1 > 0);
        for (what, who) in [("FELLED THE MOST", best(|s| s.felled as f32)), ("HURT THEM THE MOST", best(|s| s.dealt)), ("THE HARDEST BLOW", best(|s| s.hardest)), ("GOT FRIENDS UP", best(|s| s.lifted as f32))] {
            let Some((who, n)) = who else { continue };
            let line = format!("{what}: {}, {n}. {purse} GOLD.", self.name_of(who));
            self.everyone(|g| {
                g.note(line.clone());
                if g.me == who {
                    g.save.earn(purse);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::save::Save;

    fn fight() -> Game {
        let mut game = Game::new(Save::new("ANN", 0, 0, 7));
        game.pages.clear();
        game.enter(3);
        game.foes.clear();
        game
    }

    #[test]
    fn a_streak_pays_more_the_longer_it_is_and_a_wound_cuts_it_short() {
        let mut game = fight();
        let at = game.body.at;
        let mut paid = Vec::new();
        for _ in 0..NAMES[2].0 {
            let had = game.save.gold;
            game.glory_felled(Kind::Rattlebone, at);
            paid.push(game.save.gold - had);
        }
        assert_eq!(paid[0], 0);
        assert!(paid.windows(2).all(|w| w[0] <= w[1]) && paid[3] < paid[9], "{paid:?}");
        game.glory_step(0.01);
        let left = game.glory.left;
        game.body.life *= 0.5;
        game.glory_step(0.01);
        assert!(left - game.glory.left > A_WOUND_COSTS * 0.99 && game.glory.streak == 10);
        game.glory_step(LASTS);
        assert_eq!(game.glory, Glory::default());
    }

    #[test]
    fn the_tenth_staggers_those_who_stand_about() {
        let mut game = fight();
        let at = game.body.at;
        game.add_foe(Kind::Rattlebone, at + Vec2::new(0.4, 0.0), 1.0);
        game.foes[0].wake();
        let stance = game.foes[0].stance;
        (1..RINGS_EVERY).for_each(|_| game.glory_felled(Kind::Rattlebone, at));
        assert_eq!(game.foes[0].stance, stance);
        game.glory_felled(Kind::Rattlebone, at);
        assert!(game.foes[0].stance < stance);
    }

    #[test]
    fn who_did_most_is_paid_for_it() {
        let mut game = fight();
        game.join(Save::new("BEN", 0, 1, 9)).expect("a seat");
        let had = (game.save.gold, game.others[0].save.gold);
        let id = game.others[0].id;
        game.credit(0, 5.0, false);
        game.credit(id, 50.0, true);
        game.tell_shares();
        assert_eq!(game.save.gold, had.0);
        assert!(game.others[0].save.gold > had.1);
    }
}
