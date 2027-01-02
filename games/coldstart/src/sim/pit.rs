//! The Pit, a street away from home: ring the bell, and they come out of the gates, one round after the
//! other, until nobody of yours stands. It pays by the round. And the machine beside it, which mostly
//! does not.

use super::{
    arrive::Comes,
    body::xz,
    foe::Mood,
    game::{Game, News, Tell, Who},
    loot::Loot,
};
use crate::data::{
    cues::Cue,
    foes::{Kind, who_walks},
    stuff::{Rare, Stuff, heap},
};
use glam::{IVec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Which chunk it is in, its middle, and how wide the ring is.
pub const AT: IVec2 = IVec2::new(2, 0);
pub const MIDDLE: Vec3 = Vec3::new(160.0, 0.0, 32.0);
pub const RING: f32 = 17.0;
/// Whoever is further from the middle than this has left.
const LEFT_IT: f32 = 24.0;
/// Seconds between two rounds, and before the first.
const BREATHER: f32 = 7.0;
/// Every so many rounds somebody with a name comes.
const CHAMPION_EVERY: u16 = 5;
/// Seconds until the gates are tried again when there was no room for anybody.
const AGAIN: f32 = 3.0;
/// Metres from the middle at which one of them has run off, and is not waited for.
const STRAYED: f32 = 70.0;
/// Tokens for the first round.
const PAYS: f32 = 10.0;
/// Seconds after which whoever is left of a round knows where everybody is.
const HURRIES: f32 = 3.0;

/// How it stands, as everybody is told.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bout {
    pub round: u16,
    pub left: u16,
    /// Seconds until the next one. Nothing while they fight.
    pub wait: f32,
}

impl Bout {
    /// How many rounds were won: between two of them the last one counts as well.
    pub fn held(&self) -> u16 {
        if self.wait > 0.0 { self.round } else { self.round.saturating_sub(1) }
    }
}

/// What a pull costs, and what the machine shows: how often of ten thousand pulls, and what it pays.
pub const PULL: u16 = 10;
pub const PAYS_OUT: [(u16, u16); 5] = [(30, 500), (150, 120), (700, 35), (1600, 15), (1400, 10)];
/// The pictures on the reels, in the order of what three of them pay.
pub const REELS: [&str; 6] = ["SUN", "7", "BELL", "CUP", "BOLT", "RUST"];

impl Game {
    /// Rings the bell.
    pub(super) fn ring_bell(&mut self, _who: Who) {
        if self.bout.is_some() { return }
        if self.phase() != super::game::Phase::Grey { self.tell(Tell::Toast("NOT IN THE BLACK. EVEN THE PIT HAS RULES.".into())); return }
        self.bout = Some(Bout { round: 0, left: 0, wait: BREATHER });
        self.tell(Tell::Cue { cue: Cue::Bell, at: MIDDLE + Vec3::Y * 3.0 });
        self.tell(Tell::Bout { now: self.bout, best: self.best_round });
        self.tell(Tell::Toast("THE GATES OPEN. STAY IN THE RING.".into()));
    }

    pub(super) fn pit_step(&mut self, dt: f32) {
        if !self.steps.is_multiple_of(6) { return }
        let dt = dt * 6.0;
        let Some(mut b) = self.bout else { return };
        let was = b;
        let stands = std::iter::once((self.hero.at, self.hero.down.is_some())).chain(self.mates.iter().map(|m| (m.at, m.down))).filter(|(p, down)| !down && xz(*p - MIDDLE).length() < LEFT_IT).count();
        if stands == 0 { self.ends(b); return }
        if b.wait > 0.0 {
            b.wait -= dt;
            if b.wait <= 0.0 { b.round += 1; b.wait = 0.0; b.left = self.gates_open(b.round, stands); self.pit_hurries = HURRIES; if b.left == 0 { (b.round, b.wait) = (b.round - 1, AGAIN) } }
        } else {
            self.foes.retain(|f| !f.mind.pit || !f.alive() || xz(f.at - MIDDLE).length() < STRAYED);
            b.left = self.foes.iter().filter(|f| f.alive() && f.mind.pit).count() as u16;
            self.pit_hurries -= dt;
            if self.pit_hurries <= 0.0 {
                self.pit_hurries = HURRIES;
                for f in self.foes.iter_mut().filter(|f| f.alive() && f.mind.pit && !f.hunts()) { (f.mood, f.mind.goal) = (Mood::Hunt, Some(MIDDLE)) }
            }
            if b.left == 0 { self.round_won(b.round); b.wait = BREATHER }
        }
        self.bout = Some(b);
        // The clock runs by itself where it is watched; only what changes is told.
        if b.left != was.left || b.round != was.round || (b.wait > 0.0) != (was.wait > 0.0) { self.tell(Tell::Bout { now: Some(b), best: self.best_round }) }
    }

    /// How strong they are: as strong as those who stand there, and a little more each time.
    fn pit_level(&self, round: u16) -> u8 {
        (u16::from(self.party_level()) + round.saturating_sub(1) * 2 / 3).min(90) as u8
    }

    fn gates_open(&mut self, round: u16, stands: usize) -> u16 {
        let level = self.pit_level(round);
        let mut all: Vec<Kind> = Vec::new();
        if round.is_multiple_of(CHAMPION_EVERY) { all.push(Kind::Champion) }
        let many = 2 + usize::from(round.min(12)) * 2 / 3 + (stands - 1) * 2;
        for _ in 0..many.saturating_sub(all.len() * 3) {
            // Nobody who only stands about, or who would never come down.
            let k = loop { let k = who_walks((round * 2).min(14) as u8, false, self.rng.unit()); if k.fits() && !k.poses() && !k.has(crate::data::foes::Habit::WantsEyes) && k != Kind::Boiler { break k } };
            all.push(k);
        }
        let mut came = 0;
        for (i, k) in all.into_iter().enumerate() {
            if self.foes.len() >= super::director::MOST_FOES && !self.makes_room() { break }
            // Out of one of the four gates.
            let a = (i % 4) as f32 * TAU / 4.0 + TAU / 8.0 + (i / 4) as f32 * 0.16;
            let at = MIDDLE + Vec3::new(a.cos(), 0.0, a.sin()) * (RING - 2.0) + Vec3::Y * 0.1;
            // The floor there opens, and something climbs up into the light.
            let how = if k.aloft() > 0.0 { Comes::Above } else { Comes::Ground };
            let f = self.comes_by(how, k, level, at);
            (f.mood, f.mind.goal, f.mind.pit) = (Mood::Hunt, Some(MIDDLE), true);
            // What they carry is the house's: it is paid out by the round.
            f.mind.raised = true;
            came += 1;
        }
        self.tell(Tell::Cue { cue: Cue::Horn, at: MIDDLE });
        came
    }

    fn round_won(&mut self, round: u16) {
        self.best_round = self.best_round.max(round);
        let up = MIDDLE + Vec3::Y * 6.0;
        let level = f32::from(self.party_level());
        for _ in 0..self.players() {
            let pays = PAYS * (1.0 + 0.35 * f32::from(round)) * (1.0 + 0.08 * level);
            self.throw(Loot::Heap(heap(Stuff::Token, pays as u16)), up, 3.0);
            for (what, n) in [(Stuff::Light, 14), (Stuff::Heavy, 8), (Stuff::Shell, 5)] { self.throw(Loot::Heap(heap(what, n)), up, 3.0) }
            if round.is_multiple_of(2) { self.throw(Loot::Heap(heap(Stuff::Patch, 1)), up, 3.0) }
        }
        if round.is_multiple_of(CHAMPION_EVERY) {
            let mut rng = self.rng.fork();
            let level = self.pit_level(round);
            for _ in 0..self.players() { let t = { let least = Rare::spoils(rng.unit(), 1.2 + 0.08 * f32::from(round)); super::loot::thing(&mut rng, level, 2.5, least, None) }; self.throw(Loot::Item(t), up, 3.0) }
            // One a day: it does not grow back overnight.
            if self.pit_ember != self.day() + 1 { self.pit_ember = self.day() + 1; self.leaves_ember(up) }
        }
        self.tell(Tell::Cue { cue: Cue::Good, at: MIDDLE });
    }

    /// Everybody is down, or gone.
    fn ends(&mut self, b: Bout) {
        self.foes.retain(|f| !f.mind.pit);
        self.bout = None;
        self.tell(Tell::Bout { now: None, best: self.best_round });
        self.tell(Tell::Toast(format!("THE PIT CLOSES. {} ROUNDS HELD. THE BEST IS {}.", b.held(), self.best_round)));
    }

    // ---- The machine ----

    pub(super) fn pull(&mut self) {
        let cost = [heap(Stuff::Token, PULL)];
        if self.reels.is_some_and(|r| r.1 < 1.2) { return }
        if !self.pay(&cost) { self.lack_beside(&cost); return }
        let chance = self.rng.below(10_000) as u16;
        let mut under = 0;
        let hit = PAYS_OUT.iter().position(|(often, _)| { under += often; chance < under });
        let show = if let Some(n) = hit { [n as u8; 3] } else {
            // Never three of a kind, and now and then very nearly.
            let a = self.rng.below(REELS.len()) as u8;
            let b = if self.rng.chance(0.4) { a } else { self.rng.below(REELS.len()) as u8 };
            let mut c = self.rng.below(REELS.len()) as u8;
            if a == b && b == c { c = (c + 1) % REELS.len() as u8 }
            [a, b, c]
        };
        let won = hit.map_or(0, |n| PAYS_OUT[n].1);
        self.pockets(&[heap(Stuff::Token, won)]);
        self.reels = Some((show, 0.0, won));
        self.cue(Cue::Coin);
    }

    /// The reels stop one after the other. What was won is only said once they have.
    pub(super) fn reels_step(&mut self, dt: f32) {
        let Some((show, t, won)) = self.reels else { return };
        let now = t + dt;
        for stop in REEL_STOPS { if t < stop && now >= stop { self.cue(Cue::Click) } }
        if t < REEL_STOPS[2] && now >= REEL_STOPS[2] {
            self.cue(if won > PULL { Cue::Rare } else if won > 0 { Cue::Coin } else { Cue::Miss });
            self.news.push(News::Reels(won));
        }
        self.reels = (now < 4.0).then_some((show, now, won));
    }
}

/// Seconds at which each of the reels stands still.
pub const REEL_STOPS: [f32; 3] = [0.5, 0.8, 1.15];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_that_was_won_counts_in_the_pause_after_it() {
        assert_eq!(Bout { round: 0, left: 0, wait: BREATHER }.held(), 0);
        assert_eq!(Bout { round: 3, left: 4, wait: 0.0 }.held(), 2);
        assert_eq!(Bout { round: 3, left: 0, wait: 1.0 }.held(), 3);
    }

    #[test]
    fn the_house_wins_but_not_by_much() {
        let back: f32 = PAYS_OUT.iter().map(|(often, pays)| f32::from(*often) / 10_000.0 * f32::from(*pays)).sum::<f32>() / f32::from(PULL);
        assert!((0.75..0.97).contains(&back), "{back}");
    }
}
