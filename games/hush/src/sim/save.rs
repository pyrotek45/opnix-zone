//! One delver: everything that is kept between floors and between evenings, and the sums
//! that follow from it. Three can be kept side by side.

use crate::data::{
    boons::{self, BOONS},
    foes::Kind,
    gear::{Held, NAMED, Named, Slot, TRAITS, Thing, Trait, Use, What},
    charms::CHARMS,
    leaves,
    magic::{SPELLS, Spell},
    people::{CALLINGS, Calling, PEOPLES, People},
    perks::{Perk, Sum},
    quests::Quest,
    regions,
    vows::{self, Prize, Start},
    skills::{self, SKILLS},
    story::{Act, Ending, Who},
    suits::{self, Suit},
};
use super::wardrobe::Wardrobe;
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Raise it when an old file can no longer be read.
const VERSION: u32 = 7;
/// Until this one there was another tree of skills.
const NEW_TREE: u32 = 6;
pub const SLOTS: usize = 3;
/// How many things fit in the pack.
pub const PACK: usize = 60;

/// What gold gets done once and for all: who by, what they call it, what it does, how often
/// it can be had, and what the first costs. Each costs that much more than the last.
pub const FAVOURS: [(Who, &str, &str, u8, u32); 4] = [
    (Who::Merrin, "SEW ME ANOTHER POCKET", "ROOM FOR 8 MORE THINGS", 5, 120),
    (Who::Olla, "PUT MORE IN IT", "TONICS HEAL 8% MORE", 6, 160),
    (Who::Sister, "LIGHT ONE FOR ME", "4 MORE LIFE", 10, 140),
    (Who::Vale, "SHOW ME THAT AGAIN", "A SKILL POINT", 8, 450),
];
/// The share of life that is left to those with a heart of glass.
const GLASS_LIFE: f32 = 2.0 / 3.0;
pub const CHARMS_WORN: usize = 3;
pub const SPELLS_READY: usize = 4;
/// However much of it was given away.
pub(super) const LEAST_LIFE: u32 = 12;
/// More than anybody will ever come to. A delver that says more is damaged, or lies.
const MOST_LEVEL: u32 = 9_999;
pub const MOST_GOLD: u32 = 999_999_999;
const MOST_GIVEN: i32 = 99_999;
const MOST_TIMES: u32 = 999_999_999;
const MOST_DEEP: u16 = 9_999;

/// A quest that has been taken: which step, and how far along.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Errand {
    pub quest: Quest,
    pub step: u8,
    pub count: u16,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Save {
    pub name: String,
    pub people: u8,
    pub calling: u8,
    pub level: u32,
    pub lesson: u32,
    pub points: u32,
    pub skills: Vec<u8>,
    pub gold: u32,
    pub life: f32,
    pub spirit: f32,
    /// 0..1.
    pub oil: f32,
    pub lamp: bool,
    /// Life given away for good.
    pub given: i32,

    pub pack: Vec<Thing>,
    pub next_id: u32,
    pub hands: [Option<u32>; 2],
    pub hand: u8,
    pub worn: [Option<u32>; Slot::COUNT],
    pub charms: [Option<u32>; CHARMS_WORN],
    pub uses: Vec<u8>,
    pub ready_use: u8,
    pub spells: Vec<Spell>,
    pub ready: Vec<Spell>,
    pub ready_at: u8,

    pub seed: u64,
    /// How many times they have slept: every floor is new after.
    pub nights: u32,
    pub falls: u32,
    /// The deepest floor reached, and guardians beaten (floors).
    pub deepest: u16,
    pub beaten: Vec<u16>,
    pub errands: Vec<Errand>,
    pub bells: Vec<u8>,
    /// Those of the four who were found and told.
    pub freed: Vec<Who>,
    pub heartbell: bool,
    pub knows: bool,
    pub mae_spared: bool,
    pub mae_met: bool,
    pub ending: Option<Ending>,
    pub again: u32,
    pub met: Vec<Who>,
    pub straw_hits: u32,
    pub fifth_beaten: bool,
    pub mire_beaten: bool,
    pub felled: Vec<(Kind, u32)>,
    pub tablets: Vec<(u8, u8)>,
    pub named_found: Vec<u8>,
    pub second_wind: bool,
    pub played: f32,
    // Everything from here on came later. An old file is read with noughts in its place.
    /// What the other hand holds, beside each of the two weapons.
    pub off: [Option<u32>; 2],
    /// Strange things lived through ([`super::omen`]).
    pub deeds: Vec<u8>,
    /// How often the shelves were filled again for gold.
    pub stocked: u32,
    /// What the town has done for them for good, by [`FAVOURS`].
    pub favours: Vec<u8>,
    pub looks: crate::data::looks::Looks,
    /// Which going-down this is. What was held out on another is gone.
    pub dive: u32,
    /// What hands have held out to them since they went down: on which floor, and which of
    /// [`BOONS`]; and on which going-down that was.
    pub boons: Vec<(u16, u8)>,
    pub boons_of: u32,
    /// Leaves of books that were found, and riddles that were answered.
    pub leaves: Vec<u8>,
    pub answered: u32,
    /// The most that was ever carried at once out of those hands.
    pub most_boons: u16,
    pub wardrobe: Wardrobe,
    /// The deepest level of the endless vigil they ever stood on ([`super::vigil`]), for each of
    /// [`vows::NIGHTS`].
    pub best_vigil: [u16; vows::NIGHTS.len()],
    /// Which of [`vows::GOALS`] they have met.
    pub vows: Vec<u8>,
    /// What they have called junk.
    pub junk: Vec<u32>,
}

/// Gold and tonics to begin a vigil with: enough for a first look round the camp.
const VIGIL_GOLD: u32 = 120;
const VIGIL_TONICS: u8 = 4;

impl Save {
    pub fn new(name: &str, people: u8, calling: u8, seed: u64) -> Self {
        let (people, calling) = (people % PEOPLES.len() as u8, calling % CALLINGS.len() as u8);
        let facts = &CALLINGS[usize::from(calling)];
        let mut save = Self {
            name: name.into(), people, calling, level: 1, lesson: 0, points: 1, skills: vec![0; SKILLS.len()], gold: 40,
            life: 1.0, spirit: 1.0, oil: 1.0, lamp: true, given: 0,
            pack: Vec::new(), next_id: 1, hands: [None; 2], hand: 0, worn: [None; Slot::COUNT], charms: [None; 3],
            uses: vec![0; Use::ALL.len()], ready_use: 0, spells: facts.spells.to_vec(), ready: facts.spells.to_vec(), ready_at: 0,
            seed, nights: 0, falls: 0, deepest: 0, beaten: Vec::new(), errands: Vec::new(), bells: Vec::new(), freed: Vec::new(),
            heartbell: false, knows: false, mae_spared: false, mae_met: false, ending: None, again: 0, met: Vec::new(), straw_hits: 0,
            fifth_beaten: false, mire_beaten: false, felled: Vec::new(), tablets: Vec::new(), named_found: Vec::new(), second_wind: true, played: 0.0, off: [None; 2], deeds: Vec::new(), stocked: 0, favours: Vec::new(), looks: Default::default(), dive: 0, boons: Vec::new(), boons_of: 0, leaves: Vec::new(), answered: 0, most_boons: 0, wardrobe: Wardrobe::default(), best_vigil: [0; vows::NIGHTS.len()], vows: Vec::new(), junk: Vec::new(),
        };
        for (hand, weapon) in facts.arms.into_iter().enumerate() {
            let id = save.gain(What::Arm(weapon), 0, Vec::new(), None);
            save.hands[hand] = Some(id);
        }
        let coat = save.gain(What::Worn(Slot::Coat), 0, Vec::new(), None);
        save.worn[Slot::Coat as usize] = Some(coat);
        for slot in [Slot::Shoulders, Slot::Belt] {
            let old = save.gain(What::Piece(facts.suit, slot), 0, Vec::new(), None);
            save.wear(old);
        }
        let off = save.gain(facts.off, 0, Vec::new(), None);
        save.off = [Some(off); 2];
        save.uses[Use::Tonic as usize] = 3;
        save.uses[Use::Oil as usize] = 1;
        save.uses[Use::Portal as usize] = 1;
        for thing in &mut save.pack {
            thing.fresh = false;
        }
        save.skills[skills::first(facts.branch)] = 1;
        let sum = save.sum();
        (save.life, save.spirit) = (save.max_life(&sum), save.max_spirit(&sum));
        save
    }

    /// The same person at the start of a vigil: their name, face and calling, and nothing they
    /// have won in the story. `run` is what makes this run unlike every other.
    pub fn for_the_vigil(&self, run: u32) -> Self {
        let mut save = Self::new(&self.name, self.people, self.calling, self.seed);
        (save.nights, save.dive, save.boons_of) = (run, run, run);
        (save.looks, save.wardrobe.dye, save.best_vigil, save.vows) = (self.looks, self.wardrobe.dye, self.best_vigil, self.vows.clone());
        save.gold = VIGIL_GOLD;
        // Down there she is only another guardian: she has nothing to say.
        save.mae_met = true;
        // There is no town to go to.
        (save.uses[Use::Portal as usize], save.uses[Use::Bellcord as usize]) = (0, 0);
        save.uses[Use::Tonic as usize] = VIGIL_TONICS;
        for goal in self.vows.iter().filter_map(|v| vows::GOALS.get(usize::from(*v))) {
            match goal.gives {
                Prize::Thing(named) => {
                    save.gain(NAMED[usize::from(named)].what, 0, Vec::new(), Some(named));
                }
                Prize::Dye(_) => {}
                Prize::Start(Start::Tonics(n)) => {
                    save.stock(Use::Tonic, n);
                }
                Prize::Start(Start::Firepots(n)) => {
                    save.stock(Use::Firepot, n);
                }
                Prize::Start(Start::Gold(n)) => save.gold += n,
                Prize::Start(Start::Points(n)) => save.points += n,
            }
        }
        save
    }

    /// The delver of the story after a vigil: how deep they came, and what they won. Nothing
    /// else of `run` is theirs.
    pub fn after_the_vigil(&self, run: &Self) -> Self {
        let mut save = self.clone();
        for (best, came) in save.best_vigil.iter_mut().zip(run.best_vigil) {
            *best = came.max(*best);
        }
        for vow in run.vows.iter().filter(|v| usize::from(**v) < vows::GOALS.len()) {
            if save.vows.contains(vow) {
                continue;
            }
            save.vows.push(*vow);
            if let Prize::Thing(named) = vows::GOALS[usize::from(*vow)].gives {
                save.gain(NAMED[usize::from(named)].what, save.tier_of_gifts(), Vec::new(), Some(named));
            }
        }
        save
    }

    /// How strong a thing is that somebody gives them.
    pub(super) fn tier_of_gifts(&self) -> u8 {
        (self.deepest / 3).min(12) as u8 + 1
    }

    /// The deepest they came on any night.
    pub fn best_of_vigils(&self) -> u16 {
        self.best_vigil.into_iter().max().unwrap_or(0)
    }

    /// Whether they can use a dye: most can be had by anybody.
    pub fn has_dye(&self, dye: u8) -> bool {
        vows::goal_of_dye(dye).is_none_or(|goal| self.vows.contains(&goal))
    }

    pub fn people(&self) -> &'static People {
        &PEOPLES[usize::from(self.people) % PEOPLES.len()]
    }

    pub fn calling(&self) -> &'static Calling {
        &CALLINGS[usize::from(self.calling) % CALLINGS.len()]
    }

    /// Swaps the story two saves tell, and nothing of what belongs to the delver.
    pub fn trade_tale(&mut self, other: &mut Self) {
        macro_rules! trade {
            ($($field:ident)*) => { $(std::mem::swap(&mut self.$field, &mut other.$field);)* };
        }
        trade!(seed nights falls deepest beaten errands bells freed heartbell knows mae_spared mae_met ending again met fifth_beaten mire_beaten tablets dive leaves answered most_boons);
    }

    /// Puts a new thing in the pack and says which it is. A full pack still takes it.
    pub fn gain(&mut self, what: What, tier: u8, traits: Vec<Trait>, named: Option<u8>) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        // Put down and taken up again, it is no new find.
        if let Some(named) = named.filter(|n| !self.named_found.contains(n)) {
            self.named_found.push(named);
        }
        self.wardrobe.learn(what);
        self.pack.push(Thing { id, what, tier, plus: 0, traits, named, fresh: true, kept: false });
        id
    }

    pub fn thing(&self, id: u32) -> Option<&Thing> {
        self.pack.iter().find(|t| t.id == id)
    }

    pub fn is_on(&self, id: u32) -> bool {
        self.hands.iter().chain(&self.off).chain(&self.worn).chain(&self.charms).any(|on| *on == Some(id))
    }

    pub fn arm(&self) -> Option<&Thing> {
        self.thing(self.hands[usize::from(self.hand) % 2]?)
    }

    /// What the other hand holds, if it is free to.
    pub fn other(&self) -> Option<&Thing> {
        if let Some(What::Arm(w)) = self.arm().map(|a| a.what) && w.facts().two_hands {
            return None;
        }
        let at = usize::from(self.hand) % 2;
        self.thing(self.off[at]?).filter(|t| t.what.fits_off() && self.hands[at] != Some(t.id))
    }

    /// Puts a thing into one hand of one of the two sets. The hand it leaves gets what was
    /// there, if that fits.
    pub fn hold(&mut self, id: u32, set: usize, off: bool) -> bool {
        let Some(what) = self.thing(id).map(|t| t.what) else { return false };
        if off && !what.fits_off() || !off && !matches!(what, What::Arm(_)) {
            return false;
        }
        let set = set % 2;
        let old = if off { self.off[set] } else { self.hands[set] };
        if matches!(what, What::Arm(_)) {
            // One blade is in one hand. A shield can wait beside either.
            for k in 0..2 {
                if self.hands[k] == Some(id) {
                    // Nobody goes down with nothing to strike with.
                    let Some(other) = old.filter(|o| self.thing(*o).is_some_and(|t| matches!(t.what, What::Arm(_)))) else {
                        if !off && k == set { return true }
                        return false;
                    };
                    self.hands[k] = Some(other);
                }
                if self.off[k] == Some(id) {
                    self.off[k] = old.filter(|o| self.thing(*o).is_some_and(|t| t.what.fits_off()));
                }
            }
        }
        if off { self.off[set] = Some(id) } else { self.hands[set] = Some(id) }
        self.hand = set as u8;
        true
    }

    /// Puts it on, or takes it off if it is on. Weapons take the hand that is not in use
    /// only if the other is empty; charms push the oldest out.
    pub fn wear(&mut self, id: u32) {
        if self.is_on(id) {
            for on in self.worn.iter_mut().chain(&mut self.charms).chain(&mut self.off) {
                if *on == Some(id) {
                    *on = None;
                }
            }
            // A delver never has empty hands: a weapon that is on swaps to the hand in use.
            if let Some(hand) = self.hands.iter().position(|h| *h == Some(id)) {
                self.hand = hand as u8;
            }
            return;
        }
        let Some(what) = self.thing(id).map(|t| t.what) else { return };
        match what {
            What::Arm(_) => {
                let hand = self.hands.iter().position(Option::is_none).unwrap_or(usize::from(self.hand) % 2);
                self.hands[hand] = Some(id);
                self.hand = hand as u8;
            }
            What::Worn(Slot::Shield) | What::Held(_) => self.off[usize::from(self.hand) % 2] = Some(id),
            What::Worn(slot) | What::Piece(_, slot) => self.worn[slot as usize] = Some(id),
            What::Charm(kind) => {
                // Never two of the same.
                if self.charms.iter().flatten().any(|c| self.thing(*c).is_some_and(|t| t.what == What::Charm(kind))) {
                    return;
                }
                if let Some(empty) = self.charms.iter_mut().find(|c| c.is_none()) {
                    *empty = Some(id);
                } else {
                    self.charms.rotate_left(1);
                    self.charms[CHARMS_WORN - 1] = Some(id);
                }
            }
        }
    }

    /// Everything that makes them stronger, added up.
    pub fn sum(&self) -> Sum {
        let mut sum = Sum::default();
        sum.add(self.people().perks);
        sum.add(self.calling().perks);
        for (skill, rank) in SKILLS.iter().zip(&self.skills) {
            for _ in 0..*rank {
                sum.add(skill.perks);
            }
        }
        let on = self.worn.iter().chain(&self.charms).flatten().filter_map(|id| self.thing(*id));
        for thing in on.chain(self.arm()).chain(self.other()) {
            sum.add(&thing.perks());
        }
        self.add_dress(&mut sum);
        for (_, boon) in &self.boons {
            sum.add(BOONS[usize::from(*boon) % BOONS.len()].perks);
        }
        let carried = self.boons.len() as i32;
        sum.add(&[(Perk::Gold, boons::GOLD_EACH * carried), (Perk::Lesson, boons::LESSON_EACH * carried)]);
        sum
    }

    /// What was held out on an earlier going-down stays there. Says whether anything did.
    pub fn let_go_of_old_boons(&mut self) -> bool {
        let old = self.boons_of != self.dive;
        self.boons_of = self.dive;
        old && !std::mem::take(&mut self.boons).is_empty()
    }

    /// How many books have all their leaves again.
    pub fn whole_books(&self) -> usize {
        (0..leaves::BOOKS.len()).filter(|b| self.has_book(*b)).count()
    }

    pub fn has_book(&self, book: usize) -> bool {
        (0..leaves::LEAVES).all(|l| self.leaves.contains(&((book * leaves::LEAVES + l) as u8)))
    }

    /// How often a favour was paid for.
    pub fn favour(&self, which: usize) -> u8 {
        self.favours.get(which).copied().unwrap_or(0)
    }

    /// What it costs the next time, if there is a next time.
    pub fn favour_price(&self, which: usize) -> Option<u32> {
        let (_, _, _, most, first) = FAVOURS[which];
        let had = self.favour(which);
        (had < most).then(|| first * (u32::from(had) + 1))
    }

    /// How much they can carry.
    pub fn room(&self) -> usize {
        PACK + 8 * usize::from(self.favour(0))
    }

    pub fn max_life(&self, sum: &Sum) -> f32 {
        let life = (4 * i32::from(self.favour(2)) + 60 + 5 * self.level as i32 + sum.get(Perk::Life) - self.given).max(LEAST_LIFE as i32) as f32;
        if sum.has(Perk::Glass) { (life * GLASS_LIFE).floor() } else { life }
    }

    pub fn max_spirit(&self, sum: &Sum) -> f32 {
        (12 + self.level as i32 / 2 + sum.get(Perk::Spirit)).max(4) as f32
    }

    pub fn max_breath(&self, sum: &Sum) -> f32 {
        (62 + sum.get(Perk::Breath)).max(30) as f32
    }

    /// What the next level takes.
    pub fn needed(&self) -> u32 {
        needed_at(self.level as f32) as u32
    }

    /// Learns; says how many levels it made.
    pub fn learn(&mut self, lesson: f32) -> u32 {
        self.lesson += lesson.round() as u32;
        let mut levels = 0;
        while self.lesson >= self.needed() {
            self.lesson -= self.needed();
            self.level += 1;
            self.points += 1;
            levels += 1;
        }
        levels
    }

    pub fn learn_skill(&mut self, skill: usize) -> bool {
        let can = self.points > 0 && skills::open(&self.skills, skill);
        if can {
            self.points -= 1;
            self.skills[skill] += 1;
        }
        can
    }

    pub fn count(&self, thing: Use) -> u8 {
        self.uses[thing as usize]
    }

    /// Adds so many, up to what can be carried; says how many fitted.
    pub fn stock(&mut self, thing: Use, many: u8) -> u8 {
        let had = self.uses[thing as usize];
        let now = had.saturating_add(many).min(thing.facts().3);
        self.uses[thing as usize] = now;
        now - had
    }

    pub fn ready_spell(&self) -> Option<Spell> {
        self.ready.get(usize::from(self.ready_at)).or(self.ready.first()).copied()
    }

    pub fn act(&self) -> Act {
        match self.ending {
            Some(ending) => Act::After(ending),
            None if self.knows => Act::Quiet,
            None if self.heartbell => Act::Borrowed,
            None => Act::Stair,
        }
    }

    pub fn errand(&self, quest: Quest) -> Option<&Errand> {
        self.errands.iter().find(|e| e.quest == quest)
    }

    pub fn is_done(&self, quest: Quest) -> bool {
        self.errand(quest).is_some_and(|e| e.done)
    }

    /// The step a quest is on, if it is taken and not finished.
    pub fn step_of(&self, quest: Quest) -> Option<&'static crate::data::quests::Step> {
        let errand = self.errand(quest).filter(|e| !e.done)?;
        quest.facts().steps.get(usize::from(errand.step))
    }

    /// Whether they could sing her awake: all four told, and all nine bells.
    pub fn can_sing(&self) -> bool {
        [Who::Rook, Who::Vex, Who::Orin].iter().all(|w| self.freed.contains(w)) && self.mae_spared && self.bells.len() >= regions::COUNT
    }

    /// What a night down there costs whoever did not walk out of it: half their gold, or all of it
    /// if they woke with nobody left to carry them.
    pub(super) fn pay_for_a_fall(&mut self, carried: bool, alone: bool) {
        self.second_wind = true;
        if !carried {
            self.gold -= if alone { self.gold } else { self.gold / 2 };
        }
    }

    pub fn fell(&mut self, kind: Kind) {
        match self.felled.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => self.felled.push((kind, 1)),
        }
    }

    /// Something to find on this floor. `luck` raises how good it is.
    pub fn roll(&self, rng: &mut Rng, floor: u16, luck: u32) -> (What, u8, Vec<Trait>, Option<u8>) {
        let region = regions::of(floor) as u8 + 1;
        // Things past the ninth region are as strong as the floor is deep.
        let tier = (f32::from(floor.max(1) - 1) / 3.0 + rng.range(-0.2, 0.75)).clamp(0.0, f32::from(crate::data::gear::MOST_TIER)) as u8;
        let luck = luck + self.sum().get(Perk::Find).max(0) as u32;
        let chance = |base: f32| base * (1.0 + luck as f32 * 0.35);
        if rng.chance(chance(0.045).min(0.5)) {
            let new: Vec<u8> = NAMED.iter().enumerate().filter(|(i, n)| n.from.is_some_and(|r| r <= region) && !self.named_found.contains(&(*i as u8))).map(|(i, _)| i as u8).collect();
            if let Some(named) = rng.pick(&new) {
                return (NAMED[usize::from(*named)].what, tier, Vec::new(), Some(*named));
            }
        }
        if rng.chance(chance(0.10).min(0.4)) {
            let has = |c: u8| self.pack.iter().any(|t| t.what == What::Charm(c));
            let new: Vec<u8> = (0..CHARMS.len() as u8).filter(|c| CHARMS[usize::from(*c)].from.is_some_and(|r| r <= region) && !has(*c)).collect();
            if let Some(charm) = rng.pick(&new) {
                return (What::Charm(*charm), 0, Vec::new(), None);
            }
        }
        let what = if rng.chance(0.42) {
            // Half the time something for the hands they have.
            let own = self.hands.iter().flatten().filter_map(|id| self.thing(*id)).map(|t| t.what).collect::<Vec<_>>();
            if rng.chance(0.45) && !own.is_empty() { own[rng.below(own.len())] } else { What::Arm(crate::data::arms::Weapon::ALL[rng.below(crate::data::arms::Weapon::ALL.len())]) }
        } else {
            match rng.below(15) {
                0 | 1 => What::Worn(Slot::Shield),
                2..=4 => What::Held(Held::ALL[rng.below(5)]),
                _ => self.roll_worn(rng, region),
            }
        };
        let mut traits = Vec::new();
        for share in [0.62, 0.34, 0.16] {
            if !rng.chance(chance(share).min(0.95)) {
                break;
            }
            let fits: Vec<u8> = (0..TRAITS.len() as u8)
                .filter(|t| if matches!(what, What::Arm(_)) { TRAITS[usize::from(*t)].on_arms } else { TRAITS[usize::from(*t)].on_worn })
                .filter(|t| !traits.contains(&Trait(*t)))
                .collect();
            traits.extend(rng.pick(&fits).map(|t| Trait(*t)));
        }
        (what, tier, traits, None)
    }

    /// Something to wear: now and then plain clothes, mostly a piece of a suit that is known
    /// this far down. What would go with what they have on comes up more often.
    fn roll_worn(&self, rng: &mut Rng, region: u8) -> What {
        const PLAIN: f32 = 0.16;
        const GOES_WITH: f32 = 0.30;
        if rng.chance(PLAIN) {
            return What::Worn(Slot::PLAIN[rng.below(Slot::PLAIN.len())]);
        }
        let own: Vec<(Suit, u8)> = self.suits_on().into_iter().filter(|(_, n)| *n >= 2).collect();
        if rng.chance(GOES_WITH) && let Some((suit, _)) = rng.pick(&own) {
            // One they have nothing of yet, if there is one.
            let bare: Vec<Slot> = suits::PLACES.into_iter().filter(|s| !self.pack.iter().any(|t| t.what == What::Piece(*suit, *s))).collect();
            return What::Piece(*suit, *rng.pick(&bare).unwrap_or(&suits::PLACES[rng.below(suits::PLACES.len())]));
        }
        let known: Vec<Suit> = Suit::ALL.into_iter().filter(|s| (s.facts().from..=s.facts().until).contains(&region)).collect();
        What::Piece(known[rng.below(known.len())], suits::PLACES[rng.below(suits::PLACES.len())])
    }

    /// A piece of one of the suits of a guardian's own region, which it leaves behind.
    pub fn roll_spoils(&self, rng: &mut Rng, floor: u16) -> (What, u8, Vec<Trait>, Option<u8>) {
        let region = regions::of(floor) as u8 + 1;
        let newest = Suit::ALL.into_iter().map(|s| s.facts().from).filter(|f| *f <= region).max().unwrap_or(1);
        let suits: Vec<Suit> = Suit::ALL.into_iter().filter(|s| s.facts().from == newest).collect();
        let what = What::Piece(suits[rng.below(suits.len())], suits::PLACES[rng.below(suits::PLACES.len())]);
        let (_, tier, ..) = self.roll(rng, floor, 0);
        const TRAITS_ON_IT: usize = 2;
        let mut fits: Vec<Trait> = (0..TRAITS.len() as u8).filter(|t| TRAITS[usize::from(*t)].on_worn).map(Trait).collect();
        let traits = (0..TRAITS_ON_IT).map(|_| fits.swap_remove(rng.below(fits.len()))).collect();
        (what, tier, traits, None)
    }

    pub fn named(index: u8) -> &'static Named {
        &NAMED[usize::from(index) % NAMED.len()]
    }

    /// Begins the story again, as strong as they are.
    pub fn begin_again(&mut self) {
        let keep = self.clone();
        *self = Self {
            deepest: 0, beaten: Vec::new(), errands: Vec::new(), bells: Vec::new(), freed: Vec::new(), heartbell: false, knows: false,
            mae_spared: false, mae_met: false, ending: None, met: Vec::new(), again: keep.again + 1, nights: keep.nights + 1,
            fifth_beaten: false, mire_beaten: false, tablets: Vec::new(), ..keep
        };
    }

    pub fn path(dir: &Path, slot: usize) -> PathBuf {
        dir.join(format!("delver{}.sav", slot + 1))
    }

    /// Writes beside the old file and then over it, so a crash never leaves half a delver.
    pub fn write(&self, dir: &Path, slot: usize) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let mut bytes = VERSION.to_le_bytes().to_vec();
        bytes.extend(bincode::serialize(self).map_err(std::io::Error::other)?);
        let (path, new) = (Self::path(dir, slot), dir.join(format!("delver{}.new", slot + 1)));
        std::fs::write(&new, bytes)?;
        std::fs::rename(new, path)
    }

    pub fn read(dir: &Path, slot: usize) -> Option<Self> {
        let bytes = std::fs::read(Self::path(dir, slot)).ok()?;
        let (version, rest) = bytes.split_at_checked(4)?;
        let version = u32::from_le_bytes(version.try_into().ok()?);
        if !(1..=VERSION).contains(&version) {
            return None;
        }
        // What came after is nought: an empty hand, an empty list, a zero.
        let mut rest = rest.to_vec();
        if version < 4 {
            more_places(&mut rest)?;
        }
        if version < VERSION {
            rest.extend([0; 160]);
        }
        let mut save: Self = bincode::deserialize(&rest).ok()?;
        if version < 2 {
            // The shield was worn. Now it is held, beside either weapon.
            save.off = [save.worn[0].take(); 2];
        }
        save.uses.resize(Use::ALL.len(), 0);
        if version < NEW_TREE {
            // What was learned is there to be spent again.
            save.points += save.skills.iter().map(|n| u32::from(*n)).sum::<u32>();
            save.skills.clear();
        }
        save.skills.resize(SKILLS.len(), 0);
        let save = save.made_sound();
        save.is_whole().then_some(save)
    }

    /// The same delver with nothing about them that cannot be: a file can be damaged, and a
    /// guest's machine can say anything. Whoever is well is not changed by it.
    pub fn made_sound(mut self) -> Self {
        let or = |n: f32, else_: f32| if n.is_finite() { n } else { else_ };
        (self.life, self.spirit, self.oil, self.played) = (or(self.life, 1.0), or(self.spirit, 1.0), or(self.oil, 1.0).clamp(0.0, 1.0), or(self.played, 0.0).max(0.0));
        (self.people, self.calling) = (self.people % PEOPLES.len() as u8, self.calling % CALLINGS.len() as u8);
        self.level = self.level.clamp(1, MOST_LEVEL);
        self.lesson = self.lesson.min(self.needed() - 1);
        self.given = self.given.clamp(0, MOST_GIVEN);
        self.gold = self.gold.min(MOST_GOLD);
        for count in [&mut self.points, &mut self.nights, &mut self.falls, &mut self.stocked, &mut self.answered, &mut self.again, &mut self.straw_hits] {
            *count = (*count).min(MOST_TIMES);
        }
        self.deepest = self.deepest.min(MOST_DEEP);
        for (rank, skill) in self.skills.iter_mut().zip(&SKILLS) {
            *rank = (*rank).min(skill.ranks);
        }
        for (had, favour) in self.favours.iter_mut().zip(&FAVOURS) {
            *had = (*had).min(favour.3);
        }

        // One thing nobody has heard of is no reason to lose the rest.
        self.pack.retain(is_known);
        let mut seen = std::collections::HashSet::new();
        self.pack.retain(|t| t.id <= MOST_TIMES && seen.insert(t.id));
        self.pack = self.pack.into_iter().map(Thing::made_sound).collect();
        self.next_id = self.pack.iter().map(|t| t.id + 1).max().unwrap_or(1).max(self.next_id.min(MOST_TIMES));

        // Nothing is on that is not there, or that does not go there.
        self.hand %= 2;
        let what = |id: Option<u32>| id.and_then(|id| self.pack.iter().find(|t| t.id == id)).map(|t| t.what);
        self.hands = self.hands.map(|on| on.filter(|_| matches!(what(on), Some(What::Arm(_)))));
        self.off = self.off.map(|on| on.filter(|_| what(on).is_some_and(What::fits_off)));
        for slot in Slot::ALL {
            let on = self.worn[slot as usize];
            self.worn[slot as usize] = on.filter(|_| what(on).and_then(What::slot) == Some(slot));
        }
        for n in 0..CHARMS_WORN {
            let kind = what(self.charms[n]);
            let twin = kind.is_some() && self.charms[..n].iter().any(|c| what(*c) == kind);
            self.charms[n] = self.charms[n].filter(|_| !twin && matches!(kind, Some(What::Charm(_))));
        }

        self.uses.resize(Use::ALL.len(), 0);
        for thing in Use::ALL {
            self.uses[thing as usize] = self.count(thing).min(thing.facts().3);
        }
        self.ready_use %= Use::ALL.len() as u8;
        self.spells.retain(|s| usize::from(s.0) < SPELLS.len());
        self.ready.retain(|s| self.spells.contains(s));
        self.ready.truncate(SPELLS_READY);
        self.ready_at = self.ready_at.min((self.ready.len() as u8).saturating_sub(1));

        self.named_found.retain(|n| usize::from(*n) < NAMED.len());
        self.boons.retain(|(_, b)| usize::from(*b) < BOONS.len());
        self.leaves.retain(|l| usize::from(*l) < leaves::ALL);
        self.bells.retain(|b| usize::from(*b) < regions::COUNT);
        self.vows.retain(|v| usize::from(*v) < vows::GOALS.len());
        self
    }

    /// Paid, or found. A purse has a bottom, and a top.
    pub fn earn(&mut self, gold: u32) {
        self.gold = self.gold.saturating_add(gold).min(MOST_GOLD);
    }

    /// Lists the rules walk by place must be as long as the tables, and what is named must
    /// be there: a save can come from another machine.
    pub fn is_whole(&self) -> bool {
        self.skills.len() == SKILLS.len() && self.uses.len() == Use::ALL.len() && self.level > 0 && self.life.is_finite() && self.spirit.is_finite() && self.oil.is_finite() && self.pack.iter().all(is_known)
    }
}

const PLACES_THEN: usize = 5;
/// Everything written before what is worn, and what is worn.
type Before<const PLACES: usize> = ((String, u8, u8, u32, u32, u32, Vec<u8>, u32), (f32, f32, f32, bool, i32), (Vec<Thing>, u32, [Option<u32>; 2], u8, [Option<u32>; PLACES]));

/// Once there were five places to wear something. Room for the rest goes in after them.
fn more_places(bytes: &mut Vec<u8>) -> Option<()> {
    let before: Before<PLACES_THEN> = bincode::deserialize(bytes).ok()?;
    let end = bincode::serialized_size(&before).ok()? as usize;
    bytes.splice(end..end, [0; Slot::COUNT - PLACES_THEN]);
    Some(())
}

fn is_known(t: &Thing) -> bool {
    let known = match t.what {
        What::Charm(c) => usize::from(c) < CHARMS.len(),
        // Suits have no shields.
        What::Piece(_, slot) => slot != Slot::Shield,
        _ => true,
    };
    known && t.named.is_none_or(|n| usize::from(n) < NAMED.len())
}

/// How many lessons somebody of a level needs for the next.
pub fn needed_at(level: f32) -> f32 {
    480.0 + 120.0 * (level - 1.0)
}

/// What a plain hit does to a foe, and all the life one has, at a level: what foes are
/// measured in.
pub fn usual_harm(level: f32) -> f32 {
    10.0 * (1.0 + 0.085 * (level - 1.0))
}
pub fn usual_life(level: f32) -> f32 {
    65.0 + 6.2 * (level - 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::arms::Weapon;

    /// As it was written when there were five places: whatever was on the others is not there.
    fn when_there_were_five(save: &Save) -> Vec<u8> {
        let mut bytes = bincode::serialize(save).unwrap();
        let now: Before<{ Slot::COUNT }> = bincode::deserialize(&bytes).unwrap();
        let end = bincode::serialized_size(&now).unwrap() as usize;
        assert!(save.worn[PLACES_THEN..].iter().all(Option::is_none));
        bytes.drain(end - (Slot::COUNT - PLACES_THEN)..end);
        bytes
    }

    /// Somebody who has never seen a suit of armour.
    fn plainly_dressed(people: u8, calling: u8) -> Save {
        let mut save = Save::new("OLD", people, calling, 9);
        save.pack.retain(|t| !matches!(t.what, What::Piece(..)));
        save.worn[PLACES_THEN..].fill(None);
        save.wardrobe = Wardrobe::default();
        save
    }

    /// One saved before there was a mirror comes back whole, with looks of nobody's choosing.
    #[test]
    fn an_older_file_is_still_somebody() {
        let dir = std::env::temp_dir().join(format!("hush-old-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut save = plainly_dressed(2, 3);
        save.favours = vec![1, 2, 0, 0];
        let now = when_there_were_five(&save);
        // All that came after the favours, the looks first.
        let since = bincode::serialized_size(&(save.looks, save.dive, &save.boons, save.boons_of, &save.leaves, save.answered, save.most_boons, &save.wardrobe, save.best_vigil, &save.vows, &save.junk)).unwrap() as usize;
        let mut old = 2u32.to_le_bytes().to_vec();
        old.extend(&now[..now.len() - since]);
        std::fs::write(Save::path(&dir, 0), old).unwrap();
        // What they had learned of the old tree is theirs to spend again.
        let mut back = save.clone();
        back.points += back.skills.iter().map(|n| u32::from(*n)).sum::<u32>();
        back.skills.fill(0);
        assert_eq!(Save::read(&dir, 0).as_ref(), Some(&back));
        assert!(!save.looks.made);
        save.looks = crate::data::looks::Looks::of_seat(2);
        save.write(&dir, 0).unwrap();
        assert_eq!(Save::read(&dir, 0).unwrap().looks, save.looks);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_delver_survives_the_file() {
        let dir = std::env::temp_dir().join(format!("hush-save-{}", std::process::id()));
        let mut save = Save::new("ROWAN", 2, 3, 77);
        save.learn(5000.0);
        save.gain(What::Charm(4), 0, Vec::new(), None);
        save.write(&dir, 1).unwrap();
        assert_eq!(Save::read(&dir, 1), Some(save));
        assert_eq!(Save::read(&dir, 0), None);
        std::fs::write(Save::path(&dir, 1), b"nonsense").unwrap();
        assert_eq!(Save::read(&dir, 1), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_delver_from_before_the_other_hand_keeps_their_shield() {
        let dir = std::env::temp_dir().join(format!("hush-old-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut save = plainly_dressed(1, 0);
        let shield = save.gain(What::Worn(Slot::Shield), 2, Vec::new(), None);
        (save.worn[0], save.off) = (Some(shield), [None; 2]);
        let mut bytes = 1u32.to_le_bytes().to_vec();
        let all = when_there_were_five(&save);
        // Two empty hands, an empty list and a count: what the old file did not have.
        bytes.extend(&all[..all.len() - 2 - 8 - 4]);
        std::fs::write(Save::path(&dir, 0), bytes).unwrap();
        let read = Save::read(&dir, 0).unwrap();
        assert_eq!((read.off, read.worn[0]), ([Some(shield); 2], None));
        assert_eq!(read.pack, save.pack);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn both_hands_hold_what_fits_them() {
        let mut save = Save::new("A", 0, 0, 1);
        let great = save.gain(What::Arm(Weapon::Greatblade), 0, Vec::new(), None);
        let short = save.gain(What::Arm(Weapon::Shortsword), 0, vec![Trait(0)], None);
        assert!(!save.hold(great, 0, true), "it takes both");
        let might = save.sum().get(Perk::Might);
        assert!(save.hold(short, 0, true));
        assert_eq!(save.other().unwrap().id, short);
        assert!(save.sum().get(Perk::Might) > might, "both hands count");
        // A long weapon keeps the other hand, and what was there waits.
        assert!(save.hold(great, 0, false));
        assert!(save.other().is_none() && save.off[0] == Some(short));
        // To the other set, and back: one blade is never in two hands.
        assert!(save.hold(short, 1, false));
        assert_eq!([save.hands, save.off].concat().iter().filter(|i| **i == Some(short)).count(), 1);
        assert!(save.hands.iter().all(Option::is_some));
        // The only weapon in a hand is not taken from it for nothing.
        let shield = save.off[1].unwrap();
        assert!(!save.hold(shield, 0, false));
        assert!(!save.hold(short, 1, true));
        assert!(save.arm().is_some());
    }

    #[test]
    fn wearing_swaps_and_charms_push_the_oldest_out() {
        let mut save = Save::new("A", 0, 0, 1);
        let coat = save.gain(What::Worn(Slot::Coat), 3, vec![Trait(12)], None);
        let before = save.sum().get(Perk::Life);
        save.wear(coat);
        assert!(save.sum().get(Perk::Life) > before + 11);
        let ids: Vec<u32> = (0..4).map(|c| save.gain(What::Charm(c), 0, Vec::new(), None)).collect();
        for id in &ids {
            save.wear(*id);
        }
        assert_eq!(save.charms, [Some(ids[1]), Some(ids[2]), Some(ids[3])]);
        let twin = save.gain(What::Charm(3), 0, Vec::new(), None);
        save.wear(twin);
        assert!(!save.is_on(twin));
        assert!(save.arm().is_some());
    }

    #[test]
    fn named_things_are_found_once() {
        let mut save = Save::new("A", 0, 0, 1);
        let mut rng = Rng::new(5);
        for _ in 0..3000 {
            let (what, tier, traits, named) = save.roll(&mut rng, 27, 6);
            if named.is_some() {
                save.gain(what, tier, traits, named);
            }
        }
        let mut found = save.named_found.clone();
        found.sort_unstable();
        found.dedup();
        assert_eq!(found.len(), save.named_found.len());
        assert_eq!(found.len(), NAMED.iter().filter(|n| n.from.is_some()).count());
    }
}
