//! From six parts, a level and what its owner has learned to one top ready to fight.

use crate::{
    extras::{self, CARRIED, Extra},
    parts::{Id, SLOTS, STATS, Slot},
    rules::{Effect, Rule, Tribe, Trigger, Twist, TWISTS},
};
use serde::{Deserialize, Serialize};

/// Six parts, how far each has been built up (1 to [`MOST_LEVEL`]), and what is stamped into it (0 for
/// nothing).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    pub parts: [Id; SLOTS],
    pub levels: [u8; SLOTS],
    pub stamps: [u8; SLOTS],
}

pub const MOST_LEVEL: u8 = 5;
/// What each step up adds to a part.
const STEP: f32 = 0.12;

impl Build {
    pub fn of(places: [usize; SLOTS]) -> Self {
        Self { parts: std::array::from_fn(|i| Id::new(Slot::ALL[i], places[i])), levels: [1; SLOTS], stamps: [0; SLOTS] }
    }
    pub fn part(&self, slot: Slot) -> Id {
        self.parts[slot as usize]
    }
    /// How many parts of a tribe are in it.
    pub fn tribe(&self, tribe: Tribe) -> usize {
        self.parts.iter().filter(|p| p.part().tribe == tribe).count()
    }
    /// The one it has most of.
    pub fn main_tribe(&self) -> Tribe {
        Tribe::ALL.into_iter().max_by_key(|t| (self.tribe(*t), self.part(Slot::Blade).part().tribe == *t)).unwrap_or(Tribe::Stone)
    }
    pub fn stats(&self) -> [f32; STATS] {
        let mut out = [0.0; STATS];
        for (id, level) in self.parts.iter().zip(self.levels) {
            for (o, s) in out.iter_mut().zip(id.part().stats) {
                *o += s as f32 * if s > 0 { grown(level) } else { 1.0 };
            }
        }
        for s in self.stamps.iter().filter_map(|s| extras::stamp(*s)) {
            for (o, s) in out.iter_mut().zip(s.stats) {
                *o += s as f32;
            }
        }
        out
    }
    /// The duets that sound in it.
    pub fn duets(&self) -> impl Iterator<Item = usize> + '_ {
        extras::sounding(&self.parts)
    }
    /// Nothing in it that this version does not know, every part in its own slot.
    pub fn real(&self) -> bool {
        self.parts.iter().enumerate().all(|(i, p)| p.real() && p.slot() as usize == i) && self.levels.iter().all(|l| (1..=MOST_LEVEL).contains(l)) && self.stamps.iter().all(|s| *s as usize <= extras::STAMPS.len())
    }
}

pub fn grown(level: u8) -> f32 {
    1.0 + (level.max(1) - 1) as f32 * STEP
}

/// Something learned with a level, up to three times.
pub struct Talent {
    pub name: &'static str,
    pub about: &'static str,
}

pub const TALENTS: usize = 12;
pub const RANKS: u8 = 3;
pub static TALENT_LIST: [Talent; TALENTS] = [
    Talent { name: "HEAVY HAND", about: "+2 ATTACK" },
    Talent { name: "THICK SKIN", about: "+2 GUARD" },
    Talent { name: "FAST FEET", about: "+2 SPEED" },
    Talent { name: "DEEP SPIN", about: "+2 STAMINA" },
    Talent { name: "LONG BREATH", about: "WIND COMES BACK 12% FASTER" },
    Talent { name: "STEADY WRIST", about: "THE GOLDEN MOMENT AT THE LAUNCH IS LONGER" },
    Talent { name: "QUICK HANDS", about: "15% LONGER TO PARRY" },
    Talent { name: "HOT START", about: "AT THE LAUNCH: +12 CHARGE" },
    Talent { name: "SPITE", about: "WHEN SMASHED: +5 CHARGE" },
    Talent { name: "SCAVENGER", about: "ON A PICKUP: +4 SPIN" },
    Talent { name: "SECOND WIND", about: "WHEN SPIN IS LOW: +7 SPIN" },
    Talent { name: "SHOWMAN", about: "+12% COINS FROM EVERY BATTLE" },
];
pub const SHOWMAN: usize = 11;

/// A small move of one's own, whatever top is in the dish. Costs charge.
pub struct Trick {
    pub name: &'static str,
    /// The level it is learned at.
    pub level: u8,
    pub cost: f32,
    pub does: &'static [Effect],
}

pub static TRICKS: [Trick; 8] = [
    Trick { name: "SIDESTEP", level: 1, cost: 25.0, does: &[Effect::Ghost(0.5), Effect::Haste(1.0)] },
    Trick { name: "BULWARK", level: 3, cost: 35.0, does: &[Effect::Shield(2.0)] },
    Trick { name: "TRIP WIRE", level: 6, cost: 30.0, does: &[Effect::Mine(14.0)] },
    Trick { name: "SPIN UP", level: 9, cost: 45.0, does: &[Effect::Spin(10.0), Effect::Purge] },
    Trick { name: "BODY DOUBLE", level: 12, cost: 35.0, does: &[Effect::Decoy(5.0), Effect::Ghost(0.3)] },
    Trick { name: "GUST", level: 16, cost: 35.0, does: &[Effect::Nova(11.0)] },
    Trick { name: "DIG IN", level: 20, cost: 30.0, does: &[Effect::Anchor(5.0), Effect::Mend(20.0)] },
    Trick { name: "ECHO STEP", level: 25, cost: 45.0, does: &[Effect::Blink, Effect::Might(50.0)] },
];

/// Everything about a player (or a trainer) that comes with them into the dish.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub build: Build,
    pub level: u8,
    pub talents: [u8; TALENTS],
    pub trick: u8,
    /// What was found on the way down, 0 for nothing. It counts only there.
    pub boons: [u8; CARRIED],
}

impl Card {
    /// The same without what was found below, as it is for every other battle.
    pub fn plain(self) -> Self {
        Self { boons: [0; CARRIED], ..self }
    }
    pub fn trick(&self) -> &'static Trick {
        &TRICKS[self.trick as usize % TRICKS.len()]
    }
    /// What came over the wire is no better than what the game allows.
    pub fn honest(mut self) -> Option<Self> {
        self.level = self.level.clamp(1, crate::purse::TOP_LEVEL);
        let mut left = self.level - 1;
        for t in &mut self.talents {
            *t = (*t).min(RANKS).min(left);
            left -= *t;
        }
        if self.trick().level > self.level {
            self.trick = 0;
        }
        for b in &mut self.boons {
            if *b as usize > extras::BOONS.len() {
                *b = 0;
            }
        }
        self.build.real().then_some(self)
    }
}

/// The numbers a battle works with.
#[derive(Clone, Debug)]
#[derive(PartialEq)]
pub struct Kit {
    pub card: Card,
    pub attack: f32,
    /// Damage taken is divided by it.
    pub guard: f32,
    /// How hard it can push itself along, m/s2.
    pub push: f32,
    pub drag: f32,
    /// Spin lost each second.
    pub decay: f32,
    pub spin: f32,
    pub mass: f32,
    pub radius: f32,
    pub breath: f32,
    pub parry: f32,
    /// 0..1: how much of the needle's way is golden.
    pub golden: f32,
    pub full: f32,
    pub rules: Vec<Rule>,
    twists: u64,
}

/// Metres, for a top of no particular size.
pub const RADIUS: f32 = 0.34;
/// How long before a blow a guard has to go up to turn it back, in seconds.
pub const PARRY: f32 = 0.20;

impl Kit {
    pub fn of(card: &Card) -> Self {
        let mut twists = 0u64;
        let mut rules = Vec::new();
        for (id, level) in card.build.parts.iter().zip(card.build.levels) {
            let part = id.part();
            part.twists.iter().for_each(|t| twists |= 1 << *t as u64);
            rules.extend(part.rules.iter().map(|r| Rule { then: r.then.times(grown(level)), ..*r }));
        }
        let duets: Vec<&Extra> = card.build.duets().map(|n| &extras::DUETS[n].wakes).collect();
        let boons: Vec<&Extra> = card.boons.iter().filter_map(|b| extras::boon(*b)).collect();
        for e in card.build.stamps.iter().filter_map(|s| extras::stamp(*s)).chain(duets).chain(boons.iter().copied()) {
            rules.extend_from_slice(e.rules);
            e.twists.iter().for_each(|t| twists |= 1 << *t as u64);
        }
        for tribe in Tribe::ALL {
            let n = card.build.tribe(tribe);
            rules.extend(tribe.gifts().into_iter().take((n >= 3) as usize + (n >= 5) as usize));
        }
        let has = |t: Twist| twists >> t as u32 & 1 == 1;
        let rank = |n: usize| card.talents[n] as f32;
        for (n, on, then) in [(7, Trigger::Launch, Effect::Charge(12.0)), (8, Trigger::Hurt, Effect::Charge(5.0)), (9, Trigger::Pickup, Effect::Spin(4.0)), (10, Trigger::Low, Effect::Spin(7.0))] {
            if card.talents[n] > 0 {
                rules.push(Rule::new(on, then.times(rank(n)), 0.5));
            }
        }
        let mut s = card.build.stats();
        for b in &boons {
            for (s, b) in s.iter_mut().zip(b.stats) {
                *s += b as f32;
            }
        }
        for (i, n) in [0, 1, 2, 3].into_iter().enumerate() {
            s[i] += rank(n) * 2.0;
        }
        // (A level by itself is worth little: parts and hands decide.)
        let level = 1.0 + (card.level.max(1) - 1) as f32 * 0.006;
        // The higher a number is already, the less the next point brings.
        let worth = |v: f32, k: f32| if v >= 0.0 { 1.0 + k * v / (1.0 + v * 0.018) } else { 1.0 / (1.0 - k * v) };
        let rubber = has(Twist::Rubber);
        Self {
            card: *card,
            attack: worth(s[0], 0.028) * level,
            guard: worth(s[1], 0.028) * level,
            push: 6.2 * worth(s[2], 0.022) * if rubber { 1.45 } else { 1.0 },
            drag: if has(Twist::Drift) { 1.0 } else if rubber { 3.0 } else { 2.0 },
            decay: 1.35 / worth(s[3], 0.035) * if rubber { 1.25 } else { 1.0 },
            spin: 100.0 + s[3].max(0.0) * 0.8,
            mass: worth(s[4], 0.04),
            radius: RADIUS * if has(Twist::Giant) { 1.25 } else if has(Twist::Tiny) { 0.8 } else { 1.0 },
            breath: 24.0 * (1.0 + rank(4) * 0.12),
            parry: PARRY * if has(Twist::WideParry) { 2.0 } else { 1.0 } * (1.0 + rank(6) * 0.15),
            golden: 0.07 + rank(5) * 0.02 + card.build.part(Slot::Cord).part().rare as usize as f32 * 0.008,
            full: if has(Twist::Overcharged) { 70.0 } else { 100.0 },
            rules,
            twists,
        }
    }
    pub fn has(&self, twist: Twist) -> bool {
        self.twists >> twist as u64 & 1 == 1
    }
}

const _: () = assert!(TWISTS <= 64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_wake_their_gifts() {
        let build = Build { parts: std::array::from_fn(|i| crate::parts::of_slot(Slot::ALL[i]).find(|p| p.part().tribe == Tribe::Volt).unwrap()), levels: [1; SLOTS], stamps: [0; SLOTS] };
        let card = Card { build, level: 1, talents: [0; TALENTS], trick: 0, boons: [0; CARRIED] };
        let kit = Kit::of(&card);
        assert!(Tribe::Volt.gifts().iter().all(|g| kit.rules.contains(g)));
        assert_eq!(build.main_tribe(), Tribe::Volt);
    }

    #[test]
    fn a_made_up_card_is_cut_down() {
        let mut card = Card { build: Build::of([0; SLOTS]), level: 200, talents: [9; TALENTS], trick: 7, boons: [200; CARRIED] };
        let ok = card.honest().unwrap();
        assert!(ok.talents.iter().map(|t| *t as u32).sum::<u32>() < ok.level as u32 && ok.talents.iter().all(|t| *t <= RANKS));
        card.level = 1;
        assert_eq!(card.honest().unwrap().trick, 0);
        card.build.parts[0] = Id(64_000);
        assert!(card.honest().is_none());
    }
}
