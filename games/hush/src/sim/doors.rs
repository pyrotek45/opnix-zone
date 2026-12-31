//! Three doors at the foot of a stair, and one of them is taken. What is behind it is worse
//! or better ([`crate::data::doors`]), and it pays when they are dead. Here too gold turns into
//! the next fight: a wager that nobody goes down, and a round for everybody.
//!
//! The host's machine keeps count; guests are told by [`Ways`]. On an endless vigil a door is
//! chosen in every camp but those above a guardian; on the stair of the story, between any two
//! floors of the same region, from the second on.

use super::{
    foe::State,
    game::{Fx, Game, Loot, Snd},
    menu::Page,
    omen::Strange,
};
use crate::data::{
    doors::{self, DOORS, Door, HELD_OPEN, If, Odd},
    gear::Use,
    regions,
};
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};

/// The first floor of the story that lies behind a door.
const FROM_FLOOR: u16 = 3;
/// What of those on a floor of the story has to be dead for its door to pay.
const ENOUGH: f32 = 0.7;
/// What the plain door of the story pays: gold, and gold for every level the floor is.
const PAYS: f32 = 30.0;
const PAYS_A_LEVEL: f32 = 12.0;
/// Seconds there are behind a door that closes: to begin with, and for each of them; and how
/// many more on the stair, where they have to be looked for.
const TIME: f32 = 30.0;
const TIME_EACH: f32 = 6.0;
const LOOKED_FOR: f32 = 2.0;
/// What can be put on a wager. It comes back doubled.
pub const WAGERS: [u32; 5] = [0, 50, 100, 250, 500];
/// A round for everybody: gold, gold for every level, and how much harder it makes them hit
/// until the next stair.
const ROUND: f32 = 40.0;
const ROUND_A_LEVEL: f32 = 10.0;
pub const ROUND_MIGHT: f32 = 1.15;
/// Nobody is handed anything while one of them is up and this near, in metres.
const NEAR: f32 = 14.0;

/// What is behind the door they went through, and how it goes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Way {
    /// Which of [`DOORS`], if there was one.
    pub door: Option<u8>,
    /// How many have to be dead, and are.
    pub need: u16,
    pub felled: u16,
    /// It has paid, or will not any more.
    pub done: bool,
    /// Somebody went down.
    pub fallen: bool,
    /// The longest streak behind it.
    pub streak: u32,
    /// Whole seconds since the first of them fell, and how many there are if it closes.
    pub secs: u16,
    pub time: u16,
    /// Who has wagered how much.
    pub stakes: Vec<(u8, u32)>,
    /// Somebody bought a round.
    pub round: bool,
}

/// The way they are on, and what has been settled about the next.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ways {
    pub now: Way,
    pub next: Way,
}

impl Way {
    fn facts(&self) -> Option<&'static Door> {
        self.door.map(doors::door)
    }
    /// Whether what it asks for can still be had.
    fn can_pay(&self) -> bool {
        match self.facts().map_or(If::Always, |d| d.pays_if) {
            If::Always | If::Streak(_) => true,
            If::NobodyFalls => !self.fallen,
            If::InTime => self.secs <= self.time,
        }
    }
    fn is_met(&self) -> bool {
        self.can_pay() && !matches!(self.facts().map(|d| d.pays_if), Some(If::Streak(n)) if self.streak < n)
    }
    pub fn stake_of(&self, who: u8) -> u32 {
        self.stakes.iter().find(|s| s.0 == who).map_or(0, |s| s.1)
    }
    pub(super) fn many(&self) -> f32 {
        self.facts().map_or(1.0, |d| d.many)
    }
    pub(super) fn greats(&self) -> usize {
        self.facts().map_or(0, |d| d.greats)
    }
    /// The life and the harm of whoever is behind it, as shares of the usual.
    pub(super) fn heft(&self) -> (f32, f32) {
        self.facts().map_or((1.0, 1.0), |d| (d.life, d.harm))
    }
    pub(super) fn gold(&self) -> f32 {
        if self.is_met() { self.facts().map_or(1.0, |d| d.gold) } else { 1.0 }
    }
    pub(super) fn strange(&self) -> Option<Strange> {
        self.facts()?.odd.map(|odd| match odd {
            Odd::Dark => Strange::Blackout,
            Odd::Red => Strange::RedHour,
            Odd::Bell => Strange::Toll,
        })
    }
}

impl Game {
    /// The floor a stair here goes to, if there are doors at the foot of it.
    pub(super) fn forks(&self) -> Option<u16> {
        let next = regions::after(self.floor.number);
        let plain = !regions::is_lords(next) && regions::is_aside(self.floor.number).is_none() && !self.in_town() && !self.is_gathering();
        let there = if self.vigil.is_some() { self.in_camp() } else { next >= FROM_FLOOR && regions::nth(next) > 0 };
        (plain && there).then_some(next)
    }

    /// The doors that are held open there: always the same ones, however often they are looked at.
    pub(super) fn held_open(&self, next: u16) -> [u8; HELD_OPEN] {
        let run = self.vigil.as_ref().map_or(self.save.nights, |v| v.run);
        let mut rng = Rng::new(self.save.seed ^ u64::from(next) << 40 ^ u64::from(run).wrapping_mul(0x9E37_79B9) ^ 0xD0_0125);
        let mut all: Vec<u8> = (1..DOORS.len() as u8).filter(|d| !doors::door(*d).friends || !self.others.is_empty()).collect();
        std::array::from_fn(|i| if i == 0 { 0 } else { all.swap_remove(rng.below(all.len())) })
    }

    /// What a round for everybody costs.
    pub fn round_price(&self) -> u32 {
        (ROUND + ROUND_A_LEVEL * self.level()) as u32
    }

    /// Whoever is in hand puts more on it, or takes it back.
    pub(super) fn wager_more(&mut self) {
        let has = self.ways.next.stake_of(self.me);
        let more = WAGERS.into_iter().find(|w| *w > has && *w <= self.save.gold).unwrap_or(0);
        self.ways.next.stakes.retain(|s| s.0 != self.me);
        if more > 0 {
            self.ways.next.stakes.push((self.me, more));
        }
        self.sound(if more > 0 { Snd::Gold } else { Snd::Back });
    }

    pub(super) fn buy_round(&mut self) {
        let price = self.round_price();
        if self.ways.next.round || self.save.gold < price {
            return self.sound(Snd::Deny);
        }
        self.save.gold -= price;
        self.ways.next.round = true;
        self.sound(Snd::Buy);
        let line = format!("{} BUYS A ROUND. YOU ALL HIT HARDER BEHIND THE NEXT DOOR.", self.save.name);
        self.everyone(|g| {
            g.note(line.clone());
            if g.down.is_none() {
                g.heal(1.0);
                g.body.spirit = g.body.max_spirit;
            }
        });
        self.fx.push(Fx::Saved);
    }

    /// Down through one of them, all together.
    pub(super) fn go_through(&mut self, from: u16, door: u8) {
        let stair = self.floor.find(|p| p == super::map::Prop::Down).map(|i| self.floor.props[i].at);
        let (Some(next), Some(stair)) = (self.forks().filter(|_| self.floor.number == from), stair) else { return self.sound(Snd::Deny) };
        if !self.held_open(next).contains(&door) || !self.gathered(stair, next) {
            return;
        }
        self.sound(Snd::Accept);
        self.fx.push(Fx::Saved);
        self.tell_shares();
        let mut way = std::mem::take(&mut self.ways.next);
        way.door = Some(door);
        // What they put on it is out of their hands now.
        let mut stakes = Vec::new();
        self.everyone(|g| {
            let stake = way.stake_of(g.me).min(g.save.gold);
            if stake > 0 {
                g.save.gold -= stake;
                stakes.push((g.me, stake));
            }
            g.pages.clear();
        });
        way.stakes = stakes;
        self.ways.next = way;
        self.enter(next);
    }

    /// They have come somewhere: what was settled about it holds from now on.
    pub(super) fn take_way(&mut self) {
        let chosen = self.ways.next.door.is_some();
        let next = std::mem::take(&mut self.ways.next);
        self.ways.now = if chosen { next } else { Way::default() };
        self.way_secs = 0.0;
    }

    /// Counts what is behind the door, once it is there. On the stair of the story.
    pub(super) fn count_way(&mut self) {
        let Some(door) = self.ways.now.facts() else { return };
        if let Some(strange) = self.ways.now.strange() {
            self.night_brings(strange);
        }
        let here = self.foes.iter().filter(|f| !f.practice() && !f.hidden && !f.stone).count();
        self.ways.now.need = (here as f32 * ENOUGH).ceil() as u16;
        self.ways.now.time = ((TIME + TIME_EACH * here as f32) * LOOKED_FOR) as u16;
        let ask = door.asks().map_or(String::new(), |a| format!(", {a}"));
        self.banner(door.name, format!("IT PAYS WHEN {} OF THEM ARE DEAD{ask}.", self.ways.now.need));
    }

    /// The same for a level of the vigil, where all of them have to die.
    pub(super) fn time_way(&mut self, many: usize) {
        self.ways.now.time = (TIME + TIME_EACH * many as f32) as u16;
    }

    pub(super) fn way_felled(&mut self) {
        self.ways.now.felled = self.ways.now.felled.saturating_add(1);
        self.way_secs = self.way_secs.max(f32::MIN_POSITIVE);
    }

    pub(super) fn way_step(&mut self, dt: f32) {
        if self.away || self.ways.now.door.is_none() || self.ways.now.done {
            return;
        }
        if self.way_secs > 0.0 {
            self.way_secs += dt;
            self.ways.now.secs = self.way_secs as u16;
        }
        if !self.ways.now.fallen && (self.dying.is_some() || self.down.is_some() || self.others.iter().any(|o| o.down.is_some())) {
            self.ways.now.fallen = true;
        }
        let w = &self.ways.now;
        let calm = || !self.foes.iter().any(|f| f.alive() && f.awake() && !f.tame && !matches!(f.state, State::Dead { .. }) && self.bodies().any(|(_, b, _)| b.at.distance(f.at) < NEAR));
        if self.vigil.is_none() && w.need > 0 && w.felled >= w.need && calm() {
            let gold = ((PAYS + PAYS_A_LEVEL * self.level()) * w.gold()) as u32;
            self.everyone(|g| g.save.earn(gold));
            self.way_pays(&format!("{gold} GOLD FOR EACH OF YOU"));
        }
    }

    /// It is done: everything it owes, on top of the gold. `gold` says how much that was.
    pub(super) fn way_pays(&mut self, gold: &str) {
        let Some(door) = self.ways.now.facts().filter(|_| !self.ways.now.done) else { return };
        self.ways.now.done = true;
        let met = self.ways.now.is_met();
        let at = self.body.at;
        if met {
            if let Some(luck) = door.find {
                self.drop_find(at, luck);
            }
            for _ in 0..door.tonics {
                self.drop_loot(at, Loot::Use(Use::Tonic));
            }
        }
        let (stakes, fallen) = (self.ways.now.stakes.clone(), self.ways.now.fallen);
        self.everyone(|g| {
            let stake = stakes.iter().find(|s| s.0 == g.me).map_or(0, |s| s.1);
            if stake > 0 && !fallen {
                g.save.earn(stake * 2);
                g.note(format!("YOUR WAGER COMES BACK DOUBLED: {} GOLD.", stake * 2));
            } else if stake > 0 {
                g.note(format!("SOMEBODY WENT DOWN. YOUR WAGER OF {stake} IS LOST."));
            }
        });
        self.sound(if met { Snd::Secret } else { Snd::Deny });
        self.fx.push(Fx::Rumble(0.4, 0.4, 0.3));
        self.fx.push(Fx::Saved);
        if self.vigil.is_none() {
            self.banner(door.name, if met { format!("IT PAYS: {gold}.") } else { format!("NOT AS IT ASKED. IT PAYS WHAT IT MUST: {gold}.") });
        } else if !met {
            self.everyone(|g| g.note(format!("{}: NOT AS IT ASKED. IT PAYS NO MORE THAN IT MUST.", door.name)));
        }
    }

    /// How it goes behind the door, in a line for the corner of the view.
    pub fn way_says(&self) -> Option<String> {
        let w = &self.ways.now;
        let door = w.facts().filter(|_| !w.done)?;
        let mut line = format!("{}.", door.name);
        if self.vigil.is_none() {
            line += &format!(" {} MORE OF THEM.", w.need.saturating_sub(w.felled));
        }
        line += &match door.pays_if {
            _ if !w.can_pay() => " TOO LATE FOR THE REST.".into(),
            If::Always => String::new(),
            If::NobodyFalls => " STAY ON YOUR FEET.".into(),
            If::InTime => { let left = w.time.saturating_sub(w.secs); format!(" {}:{:02} LEFT.", left / 60, left % 60) }
            If::Streak(n) if w.streak >= n => " IT HAS SEEN ENOUGH.".into(),
            If::Streak(n) => format!(" A STREAK OF {n}: {} SO FAR.", w.streak),
        };
        Some(line)
    }

    /// Whoever is at the stair is shown the doors.
    pub(super) fn show_doors(&mut self, next: u16) {
        self.sound(Snd::Gate);
        let three = self.held_open(next);
        self.open(Page::Doors { from: self.floor.number, three });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::save::Save;

    /// On the first floor of the story that has doors before it.
    fn before_the_doors(friends: usize) -> (Game, u16) {
        let mut save = Save::new("ANN", 0, 0, 7);
        save.gold = 1000;
        let mut game = Game::new(save);
        for n in 0..friends {
            game.join(Save::new("BEN", 0, 1, 9 + n as u64)).expect("a seat");
        }
        game.pages.clear();
        let from = (2..12).find(|n| {
            game.enter(*n);
            game.forks().is_some()
        });
        assert!(from.is_some(), "there are doors somewhere");
        game.pages.clear();
        let stair = game.floor.find(|p| p == crate::sim::map::Prop::Down).map(|i| game.floor.props[i].at).expect("a stair");
        game.everyone(|g| g.body.at = stair);
        let next = game.forks().expect("there are doors");
        (game, next)
    }

    #[test]
    fn a_door_is_what_it_says_and_pays_once_enough_are_dead() {
        let (mut game, next) = before_the_doors(0);
        let three = game.held_open(next);
        assert_eq!((three[0], three), (0, game.held_open(next)), "the plain one is always there, and they stay as they are");
        game.go_through(game.floor.number, three[1]);
        assert_eq!((game.floor.number, game.ways.now.door, game.ways.next.door), (next, Some(three[1]), None));
        let need = game.ways.now.need;
        assert!(need > 0);
        let gold = game.save.gold;
        (0..need).for_each(|_| game.way_felled());
        game.foes.clear();
        game.ways.now.streak = 99;
        game.way_step(0.1);
        assert!(game.ways.now.done && game.save.gold > gold);
        let gold = game.save.gold;
        game.way_step(0.1);
        assert_eq!(game.save.gold, gold, "it pays once");
        // Behind the next stair nothing of it is left.
        game.enter(next + 1);
        assert_eq!(game.ways, Ways::default());
    }

    #[test]
    fn a_wager_is_doubled_or_lost_and_each_has_their_own() {
        for falls in [false, true] {
            let (mut game, _) = before_the_doors(1);
            let id = game.others[0].id;
            game.others[0].save.gold = 60;
            game.wager_more();
            game.wager_more();
            game.with(id, Game::wager_more);
            assert_eq!((game.ways.next.stake_of(0), game.ways.next.stake_of(id)), (100, 50));
            game.go_through(game.floor.number, 0);
            assert_eq!((game.save.gold, game.others[0].save.gold), (900, 10));
            game.ways.now.fallen = falls;
            game.way_pays("");
            assert_eq!((game.save.gold, game.others[0].save.gold), if falls { (900, 10) } else { (1100, 110) });
        }
    }

    #[test]
    fn one_pays_for_a_round_and_all_of_them_hit_harder() {
        let (mut game, _) = before_the_doors(1);
        let plain = game.might();
        game.buy_round();
        assert_eq!(game.save.gold, 1000 - game.round_price());
        game.buy_round();
        assert_eq!(game.save.gold, 1000 - game.round_price(), "one is enough");
        assert_eq!(game.might(), plain);
        game.go_through(game.floor.number, 0);
        assert!(game.might() > plain * 1.1);
        let id = game.others[0].id;
        assert!(game.with(id, |g| g.ways.now.round));
    }

    #[test]
    fn a_door_that_was_not_there_is_not_gone_through() {
        let (mut game, next) = before_the_doors(0);
        let three = game.held_open(next);
        let other = (0..DOORS.len() as u8).find(|d| !three.contains(d)).expect("another");
        let here = game.floor.number;
        game.go_through(here, other);
        game.go_through(1, 0);
        assert_eq!(game.floor.number, here);
    }
}
