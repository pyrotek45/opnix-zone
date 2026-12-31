//! How the things nobody points at are found: what has to be done, in which order, when and by whom. What
//! they say is in [`crate::data::secrets`], where they are is in [`super::furnish`]. Whoever keeps the
//! world decides; everybody near gets what is in it, and it is given once.

use super::{
    body::flat,
    game::{EMOTES_FROM, Game, News, Phase, Tell, Who},
    loot::{Loot, thing},
    touch::{How, RECORD, SITTING, Spot, State, Touch},
    world::{chunk_seed, level_at},
};
use crate::data::{cues::Cue, secrets::{Prize, Secret}, stuff::{Stuff, heap}, touch::Touchy};
use glam::{IVec2, Vec3};
use std::collections::HashMap;

/// How far a few of them have got: forgotten when the game is left, which harms nobody.
#[derive(Clone, Debug, Default)]
pub struct Clues {
    /// How often, and when last.
    counts: HashMap<(IVec2, u8), (u8, f64)>,
    /// What was played, by whom and when.
    runs: HashMap<(IVec2, u8), Vec<(u8, Who, f64)>>,
}

/// Metres within which whoever is there has found it too.
const NEAR: f32 = 40.0;
/// Chunks the safe is from the radio, toward +x.
pub const STREETS: i32 = 3;
/// Seconds the four bells may take, the second knock after the first, and the quiet after it.
const BREATH: f64 = 8.0;
const KNOCKS: f64 = 5.0;
const QUIET: f64 = 6.0;
/// Seconds one waits at the red light, and how near.
const GREEN: f64 = 9.0;
const AT_LIGHT: f32 = 4.5;
/// Days the plant is watered.
const CUPS: u8 = 3;
/// How often each is done that is done more than once.
const FLUSHES: u8 = 3;
const DUCKS: u8 = 5;
const CANDLES: u8 = 5;
const SHARDS: u8 = 9;
/// What the salute is among the gestures, and how near the statue.
const SALUTE: u8 = 6;
const BEFORE: f32 = 7.0;
/// How straight the scarecrow has to look, as a cosine.
const LOOKS: f32 = 0.6;
/// Seconds whoever found the thirteenth floor stands still in the lift.
pub const PLATFORM_TWO: u16 = 940;
/// The notes, as they are written: up, left, right and down.
const NOTE_NAMES: [&str; 4] = ["UP", "LEFT", "RIGHT", "DOWN"];
const SONG: usize = 6;

/// A number of its own for each place and each secret.
fn lot(seed: u64, s: Secret, c: IVec2) -> u64 { chunk_seed(seed ^ (0x5ec4 + ((s as u64) << 17)), c) >> 7 }

/// What the lady reads, for a safe in that chunk.
pub fn safe_code(seed: u64, safe: IVec2) -> u16 { (lot(seed, Secret::NumbersOnAir, safe) % 900 + 100) as u16 }
/// The number on the poster: the same all over town.
pub fn pizza(seed: u64) -> u16 { (lot(seed, Secret::StillDelivers, IVec2::ZERO) % 8000 + 1000) as u16 }
/// Which of the four lamps burn.
pub fn lamps(seed: u64, c: IVec2) -> u8 { (lot(seed, Secret::FourSisters, c) % 14 + 1) as u8 }
/// The song that lies on the stand.
pub fn song(seed: u64, c: IVec2) -> [u8; SONG] {
    let n = lot(seed, Secret::LostSong, c);
    std::array::from_fn(|i| ((n >> (i * 2)) & 3) as u8)
}

impl Game {
    /// It has been found, here in this world.
    pub fn is_found(&self, s: Secret) -> bool { self.kept.shared.found.iter().any(|f| f.0 == s as u8) }
    /// All that have been, with the day of it.
    pub fn found(&self) -> impl Iterator<Item = (Secret, u32)> + '_ { self.kept.shared.found.iter().filter_map(|f| Some((Secret::nth(f.0)?, f.1))) }

    /// What is told near it, with its numbers.
    pub fn hint_of(&self, s: Secret, c: IVec2) -> String {
        let seed = self.places.world.seed;
        let figures = |n: u16, many: usize| format!("{n:0many$}").chars().map(String::from).collect::<Vec<_>>().join(" ");
        let with = match s {
            Secret::NumbersOnAir => figures(safe_code(seed, c + IVec2::X * STREETS), 3),
            Secret::StillDelivers => figures(pizza(seed), 4),
            Secret::FourSisters => { let p = lamps(seed, c); (0..4).map(|i| if p >> i & 1 == 1 { "LIT" } else { "DARK" }).collect::<Vec<_>>().join(", ") }
            Secret::LostSong => song(seed, c).iter().map(|n| NOTE_NAMES[usize::from(*n)]).collect::<Vec<_>>().join(", "),
            _ => String::new(),
        };
        s.tale().hint.replace('#', &with)
    }

    /// Counts how often something was done here; whether it is enough.
    pub(super) fn hints_at(&mut self, c: IVec2, s: Secret, _who: Who, enough: u8) -> bool {
        let n = self.clues.counts.entry((c, s as u8)).or_default();
        *n = (n.0 + 1, self.clock);
        let done = n.0 >= enough;
        if done { self.clues.counts.remove(&(c, s as u8)); }
        done
    }

    /// Somebody has done something with something: is that it?
    pub(super) fn puzzles(&mut self, who: Who, spot: Spot, t: &Touch, how: How, s: &State) {
        let at = t.aim();
        if t.what == Touchy::Arcade && let How::Score(n) = how && n > RECORD[t.look as usize % 2].1 { self.finds(Secret::HighScore, who, at) }
        if t.what == Touchy::WriteWall { self.wall_answers(who, spot, t, how) }
        let Some((secret, n)) = t.part else { return };
        if n == HINT_PART { return }
        let c = spot.0;
        let seed = self.places.world.seed;
        let done = match secret {
            Secret::HollowWall => how == How::Struck && s.broken,
            Secret::RedBook => how == How::Tap && s.on,
            Secret::StepsToNowhere => how == How::Tap,
            Secret::KeyUnderMat => {
                if t.what == Touchy::Mat && how == How::Tap { self.say_at(at, "A KEY. OF COURSE IT IS. IT ALWAYS IS."); self.clues.counts.insert((c, secret as u8), (1, self.clock)); }
                let has = self.clues.counts.contains_key(&(c, secret as u8));
                t.what == Touchy::KeyBox && how == How::Tap && has
            }
            Secret::ThirdGnome => n == 2 && how == How::Tap,
            Secret::DoorAtDusk => how == How::Tap && self.phase() == Phase::Siren,
            Secret::FourSisters => {
                let is = self.parts_of(c, secret).iter().filter(|(k, _)| self.touch_state(*k).on).fold(0, |m, (_, p)| m | 1 << p);
                is == lamps(seed, c)
            }
            Secret::YourGrave => how == How::Other,
            Secret::LostSong => if let How::Note(note) = how {
                let run = self.clues.runs.entry((c, secret as u8)).or_default();
                run.push((note, who, 0.0));
                if run.len() > SONG { run.remove(0); }
                run.len() == SONG && run.iter().zip(song(seed, c)).all(|(a, b)| a.0 == b)
            } else { false },
            Secret::DuckTrail => how == How::Tap && {
                // Any of them, and then the last one.
                let run = self.clues.runs.entry((c, secret as u8)).or_default();
                if !run.iter().any(|r| r.0 == n) { run.push((n, who, 0.0)) }
                let all = run.len() == usize::from(DUCKS);
                if n == DUCKS - 1 && !all { let left = usize::from(DUCKS) - run.len(); self.say_at(at, format!("QUACK. IT LOOKS PAST YOU. {left} MORE HAVE NOT BEEN ASKED.")) }
                all && n == DUCKS - 1
            },
            Secret::FourBells => how == How::Tap && {
                let now = self.clock;
                let run = self.clues.runs.entry((c, secret as u8)).or_default();
                let next = run.last().is_none_or(|l| l.1 != who && l.0 + 1 == n) && (!run.is_empty() || n == 0);
                if !next || run.first().is_some_and(|f| now - f.2 > BREATH) { run.clear() }
                if run.is_empty() && n != 0 { false } else { run.push((n, who, now)); run.len() == 4 }
            },
            // However often it was turned: one that looked at the house from the beginning is turned all the way round.
            Secret::Scarecrow => how == How::Tap && {
                let way = flat(t.yaw + std::f32::consts::PI + f32::from(s.turn) * std::f32::consts::FRAC_PI_2);
                self.places.made.get(&c).and_then(|k| k.homes.first().map(|h| (h.min + h.max) / 2.0)).is_some_and(|h| super::body::xz(h - t.foot).normalize_or_zero().dot(way) > LOOKS)
            },
            Secret::OwesYou => how == How::Other && s.broken,
            Secret::KnockTwice => {
                let k = (c, secret as u8);
                // Ringing wakes it: from the beginning.
                if how == How::Tap { self.clues.runs.remove(&k); }
                if how == How::Other { let now = self.clock; let run = self.clues.runs.entry(k).or_default(); if run.len() >= 2 || run.last().is_some_and(|l| now - l.2 > KNOCKS) { run.clear() } run.push((n, who, now)); }
                false
            }
            Secret::FortyOne => how == How::Sat(SITTING),
            Secret::ShyMirror => how == How::Tap && !self.lamp_of(who),
            Secret::OneCupADay => {
                let day = self.day();
                how == How::Other && {
                    let k = (c, secret as u8);
                    let i = self.kept.marks.iter().position(|m| m.0 == k).unwrap_or_else(|| { self.kept.marks.push((k, 0, u32::MAX)); self.kept.marks.len() - 1 });
                    let m = &mut self.kept.marks[i];
                    if m.2 != day { *m = (k, m.1 + 1, day) }
                    let cups = m.1;
                    if cups < CUPS { self.say_at(at, format!("CUP {cups} OF {CUPS}. SHE THINKS ABOUT IT UNTIL TOMORROW.")) }
                    cups >= CUPS
                }
            }
            Secret::FiveCandles => s.on && self.parts_of(c, secret).iter().filter(|(k, _)| self.touch_state(*k).on).count() >= usize::from(CANDLES),
            Secret::GreenMan => { if how == How::Tap { self.clues.counts.insert((c, secret as u8), (who, self.clock)); } false }
            Secret::GlassSong => matches!(how, How::Tap | How::Struck) && {
                let run = self.clues.runs.entry((c, secret as u8)).or_default();
                // The same one twice is no mistake: a hand trembles.
                if run.last().is_some_and(|l| l.0 == n) { return }
                if run.len() != usize::from(n) { run.clear() }
                if run.len() == usize::from(n) { run.push((n, who, 0.0)) }
                run.len() == usize::from(SHARDS)
            },
            Secret::LonelySeat => how == How::Other && self.hints_at(c, secret, who, FLUSHES),
            Secret::Thirteen if n == 1 => { if matches!(how, How::Tap | How::Number(_)) { self.lifts(who, c, 0) } false }
            // Dialled, or kept by [`Self::secrets_step`].
            Secret::NumbersOnAir | Secret::StillDelivers | Secret::Thirteen | Secret::NineForty | Secret::OneSalute | Secret::HighScore | Secret::WallAnswers => false,
        };
        if done { self.finds(secret, who, at) }
    }
    /// The same part of that secret in a chunk: which, and which part.
    fn parts_of(&self, c: IVec2, s: Secret) -> Vec<(Spot, u8)> {
        self.places.made.get(&c).map_or(Vec::new(), |k| k.touches.iter().enumerate().filter_map(|(n, t)| t.part.filter(|p| p.0 == s && p.1 != HINT_PART).map(|p| ((c, n as u16), p.1))).collect())
    }
    fn lamp_of(&self, who: Who) -> bool { if who == self.me { self.hero.lamp } else { self.mates.iter().any(|m| m.id == who && m.pose.lamp) } }
    fn say_at(&mut self, at: Vec3, words: impl Into<String>) { self.tell(Tell::Speech { at: at + Vec3::Y * 0.7, words: words.into() }) }
    /// The wall sleeps on it, and answers.
    fn wall_answers(&mut self, who: Who, spot: Spot, t: &Touch, how: How) {
        let k = (spot.0, Secret::WallAnswers as u8);
        let day = self.day();
        match how {
            How::Words(_) => { self.kept.marks.retain(|m| m.0 != k); self.kept.marks.push((k, 1, day)) }
            How::Tap if self.kept.marks.iter().any(|m| m.0 == k && m.2 < day) => { self.kept.marks.retain(|m| m.0 != k); self.finds(Secret::WallAnswers, who, t.aim()) }
            _ => {}
        }
    }

    /// A number was dialled or set: what comes of it, if it is one of those.
    pub(super) fn dialled(&mut self, who: Who, spot: Spot, t: &Touch, n: u16) -> Option<String> {
        let seed = self.places.world.seed;
        let at = t.aim();
        match t.what {
            Touchy::Telephone | Touchy::PhoneBox => {
                let s = if n == pizza(seed) { Secret::StillDelivers } else if n == PLATFORM_TWO { Secret::NineForty } else { return None };
                let again = self.is_found(s);
                self.finds(s, who, at);
                Some(if again { "YOU AGAIN, SAYS THE VOICE, WARMLY. NOT TODAY." } else { "IT RINGS ONCE. SOMEBODY WAS WAITING." }.into())
            }
            Touchy::Combination if t.part.is_some() => (n == safe_code(seed, spot.0)).then(|| { self.finds(Secret::NumbersOnAir, who, at); "CLICK. CLICK. CLUNK.".into() }),
            Touchy::Lift => match t.part {
                Some((Secret::Thirteen, 1)) => { self.lifts(who, spot.0, 0); Some("DOWN.".into()) }
                Some((Secret::Thirteen, 0)) if n == 13 => { self.lifts(who, spot.0, 1); self.finds(Secret::Thirteen, who, at); Some("THE BUTTON WAS NEVER THERE. IT LIGHTS UP.".into()) }
                _ => None,
            },
            _ => None,
        }
    }
    /// Up or down with it, to where the other end is.
    fn lifts(&mut self, who: Who, c: IVec2, to: u8) {
        let Some(k) = self.places.made.get(&c) else { return };
        let Some(t) = k.touches.iter().find(|t| t.what == Touchy::Lift && t.part == Some((Secret::Thirteen, to))) else { return };
        let at = t.out(Vec3::new(0.0, 0.05, 0.9));
        self.tell_one(who, Tell::Lifted { at });
    }

    /// What wants waiting for.
    pub(super) fn secrets_step(&mut self) {
        if !self.keeps { return }
        let now = self.clock;
        let mut found: Vec<(Secret, Who, Vec3)> = Vec::new();
        // Two knocks, and nothing more.
        let quiet: Vec<_> = self.clues.runs.iter().filter(|(k, r)| k.1 == Secret::KnockTwice as u8 && r.len() == 2 && now - r[1].2 > QUIET).map(|(k, r)| (*k, r[1].1)).collect();
        for (k, who) in quiet { self.clues.runs.remove(&k); if let Some(at) = self.aim_of(k.0, Secret::KnockTwice) { found.push((Secret::KnockTwice, who, at)) } }
        // At the red light.
        let waits: Vec<_> = self.clues.counts.iter().filter(|(k, _)| k.1 == Secret::GreenMan as u8).map(|(k, v)| (*k, *v)).collect();
        for (k, (who, since)) in waits {
            let (Some(at), Some(p)) = (self.aim_of(k.0, Secret::GreenMan), self.stands_at(who)) else { self.clues.counts.remove(&k); continue };
            if p.distance(at) > AT_LIGHT { self.clues.counts.remove(&k); self.say_at(at, "HE STAYS RED. HE SAW THAT."); }
            else if now - since > GREEN { self.clues.counts.remove(&k); found.push((Secret::GreenMan, who, at)) }
        }
        // A salute, to somebody who cannot see it.
        let salutes: Vec<(Who, Vec3)> = self.hero.emote.filter(|e| e.what == SALUTE && e.t > 1.0).map(|_| (self.me, self.hero.at)).into_iter().chain(self.mates.iter().filter(|m| m.pose.doing == EMOTES_FROM + SALUTE && m.pose.t > 1.0).map(|m| (m.id, m.at))).collect();
        if !salutes.is_empty() && !self.is_found(Secret::OneSalute) {
            for (who, p) in salutes { if let Some((_, t)) = self.touches_near(p, BEFORE).into_iter().find(|(_, t)| t.what == Touchy::Statue) { found.push((Secret::OneSalute, who, t.aim())) } }
        }
        for (s, who, at) in found { self.finds(s, who, at) }
    }
    fn aim_of(&self, c: IVec2, s: Secret) -> Option<Vec3> { self.places.made.get(&c)?.touches.iter().find(|t| t.part.is_some_and(|p| p.0 == s && p.1 != HINT_PART)).map(Touch::aim) }
    fn stands_at(&self, who: Who) -> Option<Vec3> { if who == self.me { Some(self.hero.at) } else { self.mates.iter().find(|m| m.id == who).map(|m| m.at) } }

    /// That was it. Once in every world.
    fn finds(&mut self, s: Secret, who: Who, at: Vec3) {
        if self.is_found(s) { return }
        let day = self.day();
        self.kept.shared.found.push((s as u8, day));
        self.shares();
        let near = self.everybody().filter(|p| p.distance(at) < NEAR).count();
        self.tell(Tell::Secret { n: s as u8, who, at });
        // What lies there is for all of them, and so is there once for each.
        match s.tale().prize {
            Prize::Thing(least) => {
                let level = level_at(super::body::xz(at)).max(1);
                for _ in 0..near.max(1) { let mut rng = self.rng.fork(); let one = thing(&mut rng, level, 2.0, least, None); self.throw(Loot::Item(one), at, 0.8) }
            }
            Prize::Chest => for _ in 0..near.max(1) {
                for h in [heap(Stuff::Token, 30), heap(Stuff::Light, 24), heap(Stuff::Patch, 1)] { self.throw(Loot::Heap(h), at, 0.9) }
            },
            Prize::Feast => for _ in 0..near.max(1) { for h in [heap(Stuff::Stew, 1), heap(Stuff::Bread, 1), heap(Stuff::Cocoa, 1)] { self.throw(Loot::Heap(h), at, 0.8) } },
            Prize::Floats | Prize::Laugh => {}
        }
    }
    /// Everybody hears of it; those who are there more than that.
    pub(super) fn hears_secret(&mut self, n: u8, who: Who, at: Vec3) {
        /// Seconds one is of good cheer, and light.
        const GLAD: f32 = 420.0;
        const LIGHT: f32 = 20.0;
        let Some(s) = Secret::nth(n) else { return };
        let t = s.tale();
        let day = self.day();
        // Those who do not keep the world hear the list right after; this keeps it right till then.
        if !self.is_found(s) { self.kept.shared.found.push((n, day)) }
        let near = who == self.me || self.hero.at.distance(at) < NEAR;
        self.news.push(News::Secret { what: s, at, near });
        if !near { let name = self.name_of(who); self.toast(format!("{name} FOUND A SECRET")); return }
        self.news.push(News::Tale { title: t.name, words: t.story, radio: false });
        self.toast(format!("SECRET FOUND. SOME CALL YOU {} NOW", t.title));
        self.cue(Cue::Secret);
        self.hero.life.cheer = self.hero.life.cheer.max(GLAD);
        if t.prize == Prize::Floats { self.hero.floats = self.hero.floats.max(LIGHT) }
    }
    /// What this one may be called, for what they have found.
    pub fn styled(&self) -> Option<&'static str> { self.kept.shared.found.last().and_then(|f| Secret::nth(f.0)).map(|s| s.tale().title) }
}

const HINT_PART: u8 = super::touch::HINT;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_the_same_every_time_and_can_be_set() {
        for seed in [1, 44, 9001] {
            for x in -8..8 {
                let c = IVec2::new(x, 3);
                assert_eq!(safe_code(seed, c), safe_code(seed, c));
                assert!((100..1000).contains(&safe_code(seed, c)) && (1..15).contains(&lamps(seed, c)) && song(seed, c).iter().all(|n| *n < 4));
            }
            assert!((1000..9000).contains(&pizza(seed)) && pizza(seed) != PLATFORM_TWO);
        }
    }
}
