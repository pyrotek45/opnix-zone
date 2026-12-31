//! What there is to do in the city besides battles for parts: cups, the way down into THE DEEP,
//! lost springs, parcels, and fishing with a magnet. Here are the rules and what each pays; all
//! that is kept is numbers in the [`Profile`].

use crate::{
    battle::{BOSS_EVERY, boss},
    city::{self, CITY},
    extras::{BOONS, CARRIED},
    folk,
    kit::Card,
    parts::{Id, SLOTS, Slot},
    purse::{self, TOP_LEVEL},
    rules::{Rare, Tribe},
};
use bevy::prelude::*;
use oz_arcade::prelude::Profile;
use oz_core::rng::Rng;

// ---- Cups --------------------------------------------------------------------------------------------

/// A cup: three in a row, and only winners go on.
pub struct Trophy {
    pub name: &'static str,
    pub about: &'static str,
    /// At which of the three greens.
    pub green: usize,
    /// How good the first of the three is; each after it is better.
    pub level: u8,
    pub tribe: Option<Tribe>,
    pub arena: u8,
    pub rank: usize,
    pub fee: i64,
    pub coins: i64,
    pub pack: usize,
    pub metal: Vec3,
}
/// The dish of the first green.
pub const GREENS: usize = 7;
/// Battles to a cup, and how much better each of them is than the one before.
pub const ROUNDS: u8 = 3;
const HARDER: u8 = 2;
const TIN: Vec3 = Vec3::new(0.62, 0.68, 0.72);
const COPPER: Vec3 = Vec3::new(1.0, 0.52, 0.28);
const GOLD: Vec3 = Vec3::new(1.0, 0.80, 0.25);

pub static TROPHIES: [Trophy; 9] = [
    Trophy { name: "THE TIN CUP", about: "FOR BEGINNERS. IT DENTS IF YOU LOOK AT IT.", green: 0, level: 5, tribe: None, arena: 0, rank: 1, fee: 60, coins: 350, pack: 0, metal: TIN },
    Trophy { name: "THE COPPER KETTLE", about: "HOT TOPS ONLY. IT STILL WHISTLES.", green: 0, level: 14, tribe: Some(Tribe::Ember), arena: 4, rank: 2, fee: 180, coins: 900, pack: 1, metal: COPPER },
    Trophy { name: "THE GOLDEN GOOSE", about: "NOBODY REMEMBERS WHY A GOOSE.", green: 0, level: 27, tribe: None, arena: 9, rank: 4, fee: 500, coins: 2_600, pack: 3, metal: GOLD },
    Trophy { name: "THE WINDSOCK", about: "FAST ONES. IT IS OVER BEFORE YOU SIT DOWN.", green: 1, level: 8, tribe: Some(Tribe::Gale), arena: 2, rank: 1, fee: 90, coins: 480, pack: 0, metal: TIN },
    Trophy { name: "THE LIGHTNING ROD", about: "HOLD IT BY THE WOODEN PART.", green: 1, level: 18, tribe: Some(Tribe::Volt), arena: 7, rank: 3, fee: 260, coins: 1_300, pack: 2, metal: COPPER },
    Trophy { name: "THE GOLDEN SPOOL", about: "THE OLDEST CUP THERE IS. EVERY NAME ON IT BECAME A STREET.", green: 1, level: 30, tribe: None, arena: 11, rank: 5, fee: 700, coins: 3_600, pack: 3, metal: GOLD },
    Trophy { name: "THE ICE BUCKET", about: "SLOW AND SLIPPERY. BRING GLOVES.", green: 2, level: 11, tribe: Some(Tribe::Frost), arena: 5, rank: 2, fee: 130, coins: 650, pack: 1, metal: TIN },
    Trophy { name: "THE BLACK MIRROR", about: "THEY TAKE YOUR SPIN AND THANK YOU FOR IT.", green: 2, level: 23, tribe: Some(Tribe::Void), arena: 13, rank: 4, fee: 380, coins: 1_900, pack: 2, metal: COPPER },
    Trophy { name: "THE CROWN OF WIRE", about: "ONLY THE BEST ARE ASKED. IT ITCHES.", green: 2, level: 33, tribe: None, arena: 16, rank: 5, fee: 1_000, coins: 5_500, pack: 4, metal: GOLD },
];
/// A cup won before pays only this share again.
const AGAIN: f32 = 0.5;

/// Those played for at this dish.
pub fn cups_at(site: usize) -> impl Iterator<Item = (usize, &'static Trophy)> {
    TROPHIES.iter().enumerate().filter(move |(_, t)| t.green + GREENS == site)
}
/// The cup being played for, and its round from 0.
pub fn cup(p: &Profile) -> Option<(usize, u8)> {
    let n = p.get("cup_on");
    (1..=TROPHIES.len() as i64).contains(&n).then(|| (n as usize - 1, p.get("cup_round").clamp(0, ROUNDS as i64 - 1) as u8))
}
pub fn trophies(p: &Profile) -> i64 {
    (0..TROPHIES.len()).filter(|n| won(p, *n) > 0).count() as i64
}
pub fn won(p: &Profile, n: usize) -> i64 {
    p.get(&format!("trophy{n}"))
}
/// Pays the fee and is in.
pub fn enter(p: &mut Profile, n: usize) -> bool {
    let Some(t) = TROPHIES.get(n) else { return false };
    let ok = purse::rank(p) >= t.rank && cup(p).is_none() && purse::pay(p, t.fee);
    if ok {
        p.set("cup_on", n as i64 + 1);
        p.set("cup_round", 0);
    }
    ok
}
/// After a round. What the cup paid, if that was the last.
pub fn cup_round(p: &mut Profile, win: bool) -> Option<i64> {
    let (n, round) = cup(p)?;
    if win && round + 1 < ROUNDS {
        p.set("cup_round", round as i64 + 1);
        return None;
    }
    p.set("cup_on", 0);
    if !win {
        return None;
    }
    let t = &TROPHIES[n];
    let coins = (t.coins as f32 * if won(p, n) > 0 { AGAIN } else { 1.0 }) as i64;
    purse::earn(p, coins);
    if won(p, n) == 0 {
        give_pack(p, t.pack);
    }
    p.set(&format!("trophy{n}"), won(p, n) + 1);
    Some(coins)
}
/// Whoever waits in this round of a cup.
pub fn cup_foe(n: u8, round: u8, seed: u64) -> Card {
    let t = &TROPHIES[n as usize % TROPHIES.len()];
    let level = (t.level + round.min(ROUNDS) * HARDER).min(TOP_LEVEL);
    let tribe = t.tribe.unwrap_or(Tribe::ALL[(seed % 8) as usize]);
    folk::card_like(level, tribe, seed, round + 1 >= ROUNDS)
}

fn give_pack(p: &mut Profile, k: usize) {
    p.set(&format!("pack{k}"), purse::free_packs(p, k) + 1);
}

// ---- The Deep ----------------------------------------------------------------------------------------

/// How often one may lose on the way down.
pub const LIVES: i64 = 3;
/// Of so many gifts one is chosen on each floor.
pub const OFFERS: usize = 3;
/// The floor nobody numbers: the first of all tops itself.
pub const FIRST_FLOOR: u8 = 200;
const FIRST_LEVEL: u8 = 15;
/// A pack every so many floors.
const PACK_EVERY: u8 = 5;

/// The floor to be played next; none if one is not on the way down.
pub fn floor(p: &Profile) -> Option<u8> {
    let n = p.get("deep_floor");
    (1..FIRST_FLOOR as i64).contains(&n).then_some(n as u8)
}
pub fn lives(p: &Profile) -> i64 {
    p.get("deep_lives")
}
pub fn deepest(p: &Profile) -> i64 {
    p.get("deep_best")
}
/// What was gathered on the way.
pub fn boons(p: &Profile) -> [u8; CARRIED] {
    if floor(p).is_none() {
        return [0; CARRIED];
    }
    std::array::from_fn(|i| p.get(&format!("deep_boon{i}")).clamp(0, BOONS.len() as i64) as u8)
}
/// One has to choose before going on.
pub fn choosing(p: &Profile) -> bool {
    floor(p).is_some() && p.get("deep_pick") > 0
}
/// Three that one does not carry yet: better ones farther down.
pub fn offers(p: &Profile) -> [u8; OFFERS] {
    let have = boons(p);
    let at = floor(p).unwrap_or(1);
    let mut rng = Rng::new(p.get("deep_seed") as u64 ^ (at as u64) << 32);
    let mut out = [0; OFFERS];
    for i in 0..OFFERS {
        for _ in 0..200 {
            let n = rng.below(BOONS.len()) as u8 + 1;
            let rare = BOONS[n as usize - 1].rare;
            let likely = match rare { Rare::Common => 0.9 - at as f32 * 0.02, Rare::Uncommon => 0.8, Rare::Rare => 0.35 + at as f32 * 0.02, Rare::Epic => 0.14 + at as f32 * 0.015, _ => 0.05 + at as f32 * 0.01 };
            if !have.contains(&n) && !out.contains(&n) && rng.chance(likely.max(0.1)) {
                out[i] = n;
                break;
            }
        }
    }
    out
}
/// Where one may begin: at the top, or below each guardian already beaten.
pub fn starts(p: &Profile) -> Vec<u8> {
    let last = (deepest(p) / BOSS_EVERY as i64).clamp(0, 15) as u8;
    (0..=last).map(|k| k * BOSS_EVERY + 1).collect()
}
pub fn descend(p: &mut Profile, from: u8, seed: u64) {
    if floor(p).is_some() || !starts(p).contains(&from) {
        return;
    }
    p.set("deep_floor", from as i64);
    p.set("deep_lives", LIVES);
    p.set("deep_seed", (seed >> 16) as i64 & 0xffff_ffff);
    (0..CARRIED).for_each(|i| p.set(&format!("deep_boon{i}"), 0));
    p.set("deep_pick", 1);
    // Whoever begins farther down is given some of what lies above.
    let mut rng = Rng::new(seed);
    for i in 0..((from - 1) / 2).min(CARRIED as u8 - 1) as usize {
        let have = boons(p);
        let n = (0..100).map(|_| rng.below(BOONS.len()) as u8 + 1).find(|n| !have.contains(n)).unwrap_or(1);
        p.set(&format!("deep_boon{i}"), n as i64);
    }
}
pub fn choose(p: &mut Profile, k: usize) -> bool {
    let Some(n) = offers(p).get(k).copied().filter(|n| *n > 0 && choosing(p)) else { return false };
    let mut have = boons(p);
    match have.iter().position(|b| *b == 0) {
        Some(i) => have[i] = n,
        // The bag is full: what was found first goes.
        None => {
            have.rotate_left(1);
            have[CARRIED - 1] = n;
        }
    }
    have.iter().enumerate().for_each(|(i, b)| p.set(&format!("deep_boon{i}"), *b as i64));
    p.set("deep_pick", 0);
    true
}
/// What a floor did: coins and a pack for it, or the end of the way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Went {
    pub coins: i64,
    pub pack: Option<usize>,
    pub record: bool,
    pub over: bool,
}
pub fn went(p: &mut Profile, win: bool) -> Went {
    let Some(at) = floor(p) else { return Went::default() };
    let mut out = Went::default();
    if !win {
        p.set("deep_lives", lives(p) - 1);
        if lives(p) <= 0 {
            p.set("deep_floor", 0);
            out.over = true;
        }
        return out;
    }
    out.coins = 20 + at as i64 * 9;
    if at.is_multiple_of(PACK_EVERY) {
        out.pack = Some(match at { a if boss(a) && a >= 30 => 4, a if boss(a) && a >= 20 => 3, a if boss(a) => 2, a if a > 20 => 2, _ => 1 });
    }
    if boss(at) {
        p.set("deep_lives", (lives(p) + 1).min(LIVES));
    }
    out.record = at as i64 > deepest(p);
    p.set("deep_best", deepest(p).max(at as i64));
    purse::earn(p, out.coins);
    if let Some(k) = out.pack {
        give_pack(p, k);
    }
    p.set("deep_floor", at as i64 + 1);
    p.set("deep_pick", 1);
    out
}
pub fn give_up(p: &mut Profile) {
    p.set("deep_floor", 0);
}
/// Whoever holds a floor.
pub fn floor_foe(floor: u8, seed: u64) -> Card {
    let k = floor as f32;
    // (The first top is old: its size and weight do the work, not its parts.)
    let level = if floor == FIRST_FLOOR { FIRST_LEVEL } else { (3.0 + k * 1.05 + if boss(floor) { 3.0 } else { 0.0 }) as u8 };
    let mut rng = Rng::new(seed);
    let mut card = folk::card_like(level.clamp(1, TOP_LEVEL), Tribe::ALL[(floor as usize / 3 + rng.below(3)) % 8], seed, boss(floor));
    // Farther down they have picked things up too.
    let has = if floor == FIRST_FLOOR { 1 } else { (floor.saturating_sub(6) / 5) as usize };
    for b in card.boons.iter_mut().take(has) {
        *b = rng.below(BOONS.len()) as u8 + 1;
    }
    card
}

// ---- Lost springs --------------------------------------------------------------------------------------

/// How near one has to come.
pub const SPRING_REACH: f32 = 1.15;
const SPRING_COINS: i64 = 30;
/// Every so many bring a pack, and the last of all the best there is.
const SPRING_PACK: i64 = 10;

pub fn springs(p: &Profile) -> i64 {
    p.get("springs")
}
pub fn sprung(p: &Profile, n: usize) -> bool {
    p.get(&format!("spring{n}")) > 0
}
/// Picks one up: its coins, and a pack now and then.
pub fn spring(p: &mut Profile, n: usize) -> Option<(i64, Option<usize>)> {
    if sprung(p, n) || n >= city::SPRINGS {
        return None;
    }
    p.set(&format!("spring{n}"), 1);
    let all = springs(p) + 1;
    p.set("springs", all);
    purse::earn(p, SPRING_COINS);
    let pack = (all % SPRING_PACK == 0).then_some(if all as usize >= city::SPRINGS { 4 } else if all >= 40 { 3 } else if all >= 20 { 2 } else { 1 });
    if let Some(k) = pack {
        give_pack(p, k);
    }
    Some((SPRING_COINS, pack))
}

// ---- Parcels -------------------------------------------------------------------------------------------

/// Something warm that has to be somewhere soon.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub to: Vec2,
    pub what: &'static str,
    /// Whom it is for.
    pub who: u8,
    pub left: f32,
    pub time: f32,
    pub pays: i64,
}
const GOODS: [&str; 8] = ["HOT SOUP", "A CAKE, THIS SIDE UP", "SOMEBODYS SPARE HAND", "A VERY LOUD CLOCK", "TWELVE COFFEES", "A CAT, ASLEEP", "ICE", "A LOVE LETTER"];
/// How fast one has to be, in metres a second as the crow flies.
const HURRY: f32 = 4.1;
pub const JOB_REACH: f32 = 3.4;

/// The next parcel from here: to somebody neither near nor at the other end.
pub fn parcel(p: &Profile, from: Vec2, seed: u64) -> Job {
    let mut rng = Rng::new(seed);
    let below = crate::below::is(from);
    let mut who = 0;
    for _ in 0..300 {
        who = rng.below(folk::FOLK) as u8;
        let far = city::home(who).distance(from);
        if crate::below::is(city::home(who)) == below && (if below { 22.0..90.0 } else { 55.0..150.0 }).contains(&far) {
            break;
        }
    }
    let to = city::home(who);
    let far = to.distance(from);
    let time = 9.0 + far / HURRY;
    Job { to, what: GOODS[rng.below(GOODS.len())], who, left: time, time, pays: 40 + (far * 0.9) as i64 + purse::level(p).0 as i64 * 4 }
}
/// What bringing it paid: the quicker the more.
pub fn delivered(p: &mut Profile, job: &Job) -> i64 {
    let pays = job.pays + (job.pays as f32 * 0.8 * (job.left / job.time).clamp(0.0, 1.0)) as i64;
    purse::earn(p, pays);
    p.set("xp", p.get("xp") + 20 + pays / 4);
    p.set("rep", purse::rep(p) + 2);
    p.set("jobs", p.get("jobs") + 1);
    pays
}

// ---- Fishing ------------------------------------------------------------------------------------------

/// A magnet on a cord, in the canal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub at: Vec2,
    /// Seconds until something bites, then since it did.
    pub t: f32,
    pub bites: bool,
    /// How often it was pulled well, and how often not.
    pub good: u8,
    pub bad: u8,
    /// Where the good part of the scale is, from 0 to 1.
    pub zone: f32,
    pub seed: u64,
}
/// Good pulls to land it; more bad ones than this and it is gone.
pub const PULLS: u8 = 3;
pub const SLIPS: u8 = 2;
/// How long nothing bites, at least and at most.
const WAIT: (f32, f32) = (0.8, 2.6);
/// Half as wide as the good part, and how much smaller it gets with each pull.
const ZONE: f32 = 0.15;

impl Line {
    pub fn cast(at: Vec2, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self { at, t: rng.range(WAIT.0, WAIT.1), bites: false, good: 0, bad: 0, zone: rng.range(0.25, 0.8), seed }
    }
    pub fn wide(&self) -> f32 {
        ZONE - self.good as f32 * 0.028
    }
    /// Where the needle is, from 0 to 1.
    pub fn needle(&self) -> f32 {
        0.5 - 0.5 * (self.t * (2.6 + self.good as f32 * 0.7)).cos()
    }
    /// True when something bites just now.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.bites {
            self.t += dt;
            return false;
        }
        self.t -= dt;
        self.bites = self.t <= 0.0;
        if self.bites {
            self.t = 0.0;
        }
        self.bites
    }
    /// Pulls: whether it was well done.
    pub fn pull(&mut self) -> bool {
        let ok = self.bites && (self.needle() - self.zone).abs() < self.wide();
        if ok {
            self.good += 1;
            self.zone = Rng::new(self.seed + self.good as u64 * 31).range(0.2, 0.85);
        } else {
            self.bad += 1;
        }
        ok
    }
}

/// What hung on the magnet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Catch {
    Junk(&'static str, i64),
    Scrap(i64),
    Part(Id, bool),
    Pack(usize),
}
const JUNK: [(&str, i64); 8] = [("AN OLD BOOT", 5), ("HALF A TRAM BELL", 18), ("A TEASPOON, BENT", 8), ("THE MAYORS KEYS", 35), ("A BICYCLE. ALL OF IT", 40), ("SOMEBODY ELSES MAGNET", 15), ("A HORSESHOE. FROM A ROBOT HORSE", 25), ("A SAFE. EMPTY", 12)];

pub fn landed(p: &mut Profile, seed: u64) -> Catch {
    let mut rng = Rng::new(seed ^ 0x5eed);
    let n = p.get("catches") + 1;
    p.set("catches", n);
    // (Every twelfth is sure to be worth it.)
    if n % 12 == 0 || rng.chance(0.04) {
        give_pack(p, (n % 36 == 0) as usize + 1);
        Catch::Pack((n % 36 == 0) as usize + 1)
    } else if rng.chance(0.22) {
        let rare = [Rare::Common, Rare::Uncommon, Rare::Uncommon, Rare::Rare, Rare::Rare, Rare::Epic][rng.below(6)];
        let id = folk::part_like(Slot::ALL[rng.below(SLOTS)], rare, None, &mut rng);
        Catch::Part(id, purse::gain(p, id))
    } else if rng.chance(0.35) {
        let k = 2 + rng.below(6) as i64;
        p.set("scrap", purse::scrap(p) + k);
        Catch::Scrap(k)
    } else {
        let (what, coins) = JUNK[rng.below(JUNK.len())];
        purse::earn(p, coins);
        Catch::Junk(what, coins)
    }
}
/// Whether one stands at the water with room to throw.
pub fn at_water(p: Vec2) -> bool {
    !crate::below::is(p) && city::close(&CITY.canal.points, p) < city::CANAL + 1.5
}

// ---- The forge ----------------------------------------------------------------------------------------

/// So many spare parts of one rarity become one of the next.
pub const MELTS: usize = 3;
pub fn spares_of(p: &Profile, rare: Rare) -> i64 {
    crate::parts::all().filter(|id| id.part().rare == rare).map(|id| purse::spare(p, id)).sum()
}
pub fn forge(p: &mut Profile, rare: Rare, rng: &mut Rng) -> Option<(Id, bool)> {
    let next = Rare::ALL.into_iter().find(|r| *r > rare)?;
    if spares_of(p, rare) < MELTS as i64 {
        return None;
    }
    let mut left = MELTS as i64;
    for id in crate::parts::all().filter(|id| id.part().rare == rare) {
        let k = purse::spare(p, id).min(left);
        p.set(&format!("part{}", id.0), purse::has(p, id) - k);
        left -= k;
    }
    p.set("forged", p.get("forged") + 1);
    let id = folk::part_like(Slot::ALL[rng.below(SLOTS)], next, None, rng);
    Some((id, purse::gain(p, id)))
}

// ---- Duets ------------------------------------------------------------------------------------------------

const DUET_COINS: i64 = 60;
pub fn duet(p: &Profile, n: usize) -> bool {
    p.get(&format!("duet{n}")) > 0
}
pub fn duets(p: &Profile) -> i64 {
    (0..crate::extras::DUETS.len()).filter(|n| duet(p, *n)).count() as i64
}
/// Notes those that sound in the top one has; the first new one, if there is one.
pub fn listen(p: &mut Profile) -> Option<usize> {
    let new = crate::extras::sounding(&purse::build(p).parts).find(|n| !duet(p, *n))?;
    p.set(&format!("duet{new}"), 1);
    purse::earn(p, DUET_COINS);
    Some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rich() -> Profile {
        let mut p = Profile::default();
        purse::begin(&mut p, 0);
        purse::earn(&mut p, 100_000);
        p.set("rep", 1000);
        p
    }

    #[test]
    fn a_cup_is_three_in_a_row() {
        let mut p = rich();
        for n in 0..TROPHIES.len() {
            assert!((TROPHIES[n].arena as usize) < crate::arenas::OWNABLE && TROPHIES[n].coins > TROPHIES[n].fee * 3);
            assert!(enter(&mut p, n) && !enter(&mut p, 0));
            assert_eq!(cup_round(&mut p, true), None);
            assert_eq!(cup_round(&mut p, true), None);
            assert_eq!(cup_round(&mut p, true), Some(TROPHIES[n].coins));
        }
        assert_eq!(trophies(&p), 9);
        assert!(enter(&mut p, 0) && cup_round(&mut p, false).is_none() && cup(&p).is_none());
        assert_eq!(cups_at(GREENS).count(), 3);
    }

    #[test]
    fn the_way_down_ends_after_three_falls() {
        let mut p = rich();
        assert_eq!(starts(&p), [1]);
        descend(&mut p, 1, 99 << 16);
        for at in 1..=23u8 {
            assert_eq!(floor(&p), Some(at));
            let three = offers(&p);
            assert!(three.iter().all(|n| *n > 0 && !boons(&p).contains(n)), "{three:?}");
            assert!(choose(&mut p, 1) && !choose(&mut p, 1));
            assert!(floor_foe(at, at as u64).honest().is_some());
            assert_eq!(went(&mut p, true).pack.is_some(), at % 5 == 0);
        }
        assert!(boons(&p).iter().all(|b| *b > 0));
        assert_eq!(starts(&p), [1, 11, 21]);
        assert!(!went(&mut p, false).over && !went(&mut p, false).over && went(&mut p, false).over);
        assert!(floor(&p).is_none() && boons(&p) == [0; CARRIED] && deepest(&p) == 23);
        descend(&mut p, 21, 7);
        assert_eq!(boons(&p).iter().filter(|b| **b > 0).count(), 10);
    }

    #[test]
    fn every_spring_counts_once() {
        let mut p = rich();
        let packs: usize = (0..city::SPRINGS).filter_map(|n| spring(&mut p, n)).filter(|s| s.1.is_some()).count();
        assert_eq!((packs, springs(&p), spring(&mut p, 0)), (6, 60, None));
    }

    #[test]
    fn whoever_runs_is_in_time() {
        let mut p = rich();
        for seed in 0..60 {
            let from = CITY.shops[seed % CITY.shops.len()].door;
            let job = parcel(&p, from, seed as u64);
            let far = job.to.distance(from);
            // (Streets wind: half as far again, at a run.)
            assert!(far > 20.0 && far * 1.5 / 9.8 < job.time, "{far} in {}", job.time);
            assert!(delivered(&mut p, &job) >= job.pays);
        }
    }

    #[test]
    fn something_bites_and_can_be_landed() {
        let mut p = rich();
        for seed in 0..40 {
            let mut line = Line::cast(Vec2::ZERO, seed);
            let mut t = 0.0;
            while line.good < PULLS && t < 60.0 {
                line.step(1.0 / 60.0);
                t += 1.0 / 60.0;
                if line.bites && (line.needle() - line.zone).abs() < line.wide() * 0.7 {
                    assert!(line.pull());
                }
            }
            assert!(t < 25.0, "{t}");
            landed(&mut p, seed);
        }
        assert_eq!(p.get("catches"), 40);
    }

    #[test]
    fn three_make_one_better() {
        let mut p = rich();
        let id = purse::build(&p).parts[0];
        let rare = id.part().rare;
        assert!(forge(&mut p, rare, &mut Rng::new(1)).is_none());
        (0..3).for_each(|_| { purse::gain(&mut p, id); });
        let (made, _) = forge(&mut p, rare, &mut Rng::new(1)).unwrap();
        assert!(made.part().rare > rare && purse::has(&p, id) == 1);
    }
}
