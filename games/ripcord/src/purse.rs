//! What a player has and has done: parts, coins, badges, bounties. All of it is numbers in the
//! arcade's [`Profile`], and every change to it is made here.

use crate::{
    arenas::{ARENAS, OWNABLE},
    battle::Tally,
    folk::{self, DISTRICTS, EACH, FOLK, LAST, Side},
    kit::{Build, Card, MOST_LEVEL, RANKS as MOST_POINTS, SHOWMAN, TALENTS, TRICKS},
    parts::{self, Id, SLOTS, Slot},
    rules::{Rare, Tribe},
};
use oz_arcade::save::Profile;
use oz_core::rng::Rng;

pub const TOP_LEVEL: u8 = 40;
/// Tops one can have ready.
pub const TOPS: i64 = 3;
/// A pack without anything rare makes the next more likely; after this many there is one for sure.
const PATIENCE: i64 = 8;

// ---- Level -------------------------------------------------------------------------------------

/// What it takes from this level to the next.
pub fn step(level: u8) -> i64 {
    60 + 30 * level as i64
}
/// Level, and how far into it.
pub fn level(p: &Profile) -> (u8, i64) {
    let (mut level, mut xp) = (1u8, p.get("xp"));
    while level < TOP_LEVEL && xp >= step(level) {
        xp -= step(level);
        level += 1;
    }
    (level, xp)
}
pub fn talents(p: &Profile) -> [u8; TALENTS] {
    std::array::from_fn(|i| p.get(&format!("talent{i}")).clamp(0, MOST_POINTS as i64) as u8)
}
pub fn points_left(p: &Profile) -> i64 {
    level(p).0 as i64 - 1 - talents(p).iter().map(|t| *t as i64).sum::<i64>()
}
pub fn learn(p: &mut Profile, n: usize) -> bool {
    let ok = points_left(p) > 0 && talents(p)[n] < MOST_POINTS;
    if ok {
        p.set(&format!("talent{n}"), talents(p)[n] as i64 + 1);
    }
    ok
}
pub fn unlearn(p: &mut Profile) {
    (0..TALENTS).for_each(|i| p.set(&format!("talent{i}"), 0));
}
pub fn trick(p: &Profile) -> u8 {
    let n = p.get("trick").clamp(0, TRICKS.len() as i64 - 1) as u8;
    if TRICKS[n as usize].level <= level(p).0 { n } else { 0 }
}

// ---- Coins and scrap -----------------------------------------------------------------------------

pub fn coins(p: &Profile) -> i64 {
    p.get("coins")
}
pub fn earn(p: &mut Profile, n: i64) {
    p.set("coins", (coins(p) + n).max(0));
}
pub fn pay(p: &mut Profile, n: i64) -> bool {
    let ok = coins(p) >= n;
    if ok {
        p.set("coins", coins(p) - n);
    }
    ok
}
pub fn scrap(p: &Profile) -> i64 {
    p.get("scrap")
}

// ---- Parts ---------------------------------------------------------------------------------------

pub fn has(p: &Profile, id: Id) -> i64 {
    p.get(&format!("part{}", id.0))
}
/// True if it is the first of its kind.
pub fn gain(p: &mut Profile, id: Id) -> bool {
    let n = has(p, id);
    p.set(&format!("part{}", id.0), n + 1);
    p.set(&format!("new{}", id.0), (n == 0) as i64);
    n == 0
}
pub fn known(p: &Profile) -> usize {
    parts::all().filter(|id| has(p, *id) > 0).count()
}
pub fn owned(p: &Profile, slot: Slot) -> Vec<Id> {
    let mut all: Vec<Id> = parts::of_slot(slot).filter(|id| has(p, *id) > 0).collect();
    all.sort_by_key(|id| (std::cmp::Reverse(id.part().rare), id.0));
    all
}
/// How a list of parts is put in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Rarest,
    /// Those not looked at yet first.
    Newest,
    Family,
    /// Built up furthest first.
    Level,
}
impl Order {
    pub const ALL: [Order; 4] = [Order::Rarest, Order::Newest, Order::Family, Order::Level];
    pub fn name(self) -> &'static str {
        ["RAREST FIRST", "NEW ONES FIRST", "BY TRIBE", "BEST BUILT FIRST"][self as usize]
    }
}
pub fn owned_by(p: &Profile, slot: Slot, order: Order) -> Vec<Id> {
    let mut all = owned(p, slot);
    // (Stable: within the same, the rarest stay first.)
    match order {
        Order::Rarest => {}
        Order::Newest => all.sort_by_key(|id| !is_new(p, *id)),
        Order::Family => all.sort_by_key(|id| id.part().tribe as usize),
        Order::Level => all.sort_by_key(|id| std::cmp::Reverse((part_level(p, *id), stamp(p, *id) > 0))),
    }
    all
}
/// Whether this player has not looked at it yet.
pub fn is_new(p: &Profile, id: Id) -> bool {
    p.get(&format!("new{}", id.0)) > 0
}
pub fn seen(p: &mut Profile, id: Id) {
    p.set(&format!("new{}", id.0), 0);
}
/// Whether all of these are kept: never melted or forged, for a friend perhaps.
pub fn kept(p: &Profile, id: Id) -> bool {
    p.get(&format!("keep{}", id.0)) > 0
}
pub fn keep(p: &mut Profile, id: Id, yes: bool) {
    p.set(&format!("keep{}", id.0), yes as i64);
}
/// How many of these can go: all but one, and none of what is kept.
pub fn spare(p: &Profile, id: Id) -> i64 {
    if kept(p, id) { 0 } else { (has(p, id) - 1).max(0) }
}
pub fn part_level(p: &Profile, id: Id) -> u8 {
    p.get(&format!("up{}", id.0)).clamp(1, MOST_LEVEL as i64) as u8
}
/// The stamp struck into a part, 0 for none.
pub fn stamp(p: &Profile, id: Id) -> u8 {
    p.get(&format!("stamp{}", id.0)).clamp(0, crate::extras::STAMPS.len() as i64) as u8
}
/// Strikes this stamp into it, over what was there.
pub fn strike(p: &mut Profile, id: Id, n: u8) -> bool {
    let Some(cost) = crate::extras::stamp(n).map(|s| s.scrap()).filter(|c| has(p, id) > 0 && stamp(p, id) != n && scrap(p) >= *c) else { return false };
    p.set("scrap", scrap(p) - cost);
    p.set(&format!("stamp{}", id.0), n as i64);
    p.set("stamped", p.get("stamped") + 1);
    true
}
/// Scrap for its next step; none if it is as good as it gets.
pub fn upgrade_cost(p: &Profile, id: Id) -> Option<i64> {
    let level = part_level(p, id);
    (level < MOST_LEVEL).then(|| id.part().rare.scrap() * (2 + level as i64 * 2))
}
pub fn upgrade(p: &mut Profile, id: Id) -> bool {
    let Some(cost) = upgrade_cost(p, id).filter(|c| has(p, id) > 0 && scrap(p) >= *c) else { return false };
    p.set("scrap", scrap(p) - cost);
    p.set(&format!("up{}", id.0), part_level(p, id) as i64 + 1);
    true
}
/// What all the spare ones would give.
pub fn spares(p: &Profile) -> i64 {
    parts::all().map(|id| spare(p, id) * id.part().rare.scrap()).sum()
}
pub fn melt(p: &mut Profile) -> i64 {
    let n = spares(p);
    for id in parts::all().filter(|id| spare(p, *id) > 0).collect::<Vec<_>>() {
        p.set(&format!("part{}", id.0), 1);
    }
    p.set("scrap", scrap(p) + n);
    n
}

// ---- The top one plays with ------------------------------------------------------------------------

pub fn chosen(p: &Profile) -> i64 {
    p.get("top").rem_euclid(TOPS)
}
pub fn build(p: &Profile) -> Build {
    let top = chosen(p);
    let parts = std::array::from_fn(|i| {
        let id = Id(p.get(&format!("top{top}.{i}")) as u16);
        let own = |id: Id| id.real() && id.slot() as usize == i && has(p, id) > 0;
        // (A top never put together yet is the first one, or whatever there is.)
        let first = Id(p.get(&format!("top0.{i}")) as u16);
        if own(id) { id } else if own(first) { first } else { Id::new(Slot::ALL[i], 0) }
    });
    Build { parts, levels: parts.map(|id| part_level(p, id)), stamps: parts.map(|id| stamp(p, id)) }
}
pub fn fit(p: &mut Profile, id: Id) {
    if has(p, id) > 0 {
        // The other places first, so nothing changes with them.
        let now = build(p);
        let top = chosen(p);
        for (i, had) in now.parts.iter().enumerate() {
            p.set(&format!("top{top}.{i}"), had.0 as i64);
        }
        p.set(&format!("top{top}.{}", id.slot() as usize), id.0 as i64);
    }
}
pub fn card(p: &Profile) -> Card {
    Card { build: build(p), level: level(p).0, talents: talents(p), trick: trick(p), boons: crate::doings::boons(p) }
}

/// Three to begin with: one that pushes, one that stands, one that lasts.
pub const STARTERS: [(&str, &str, [usize; SLOTS]); 3] = [
    ("THE MATCH", "HITS HARD AND RUNS HOT. DASH FIRST, THINK LATER.", [1, 1, 3, 1, 2, 2]),
    ("THE PEBBLE", "STANDS WHERE IT STANDS. GUARD, WAIT, SLAM.", [4, 2, 1, 6, 3, 6]),
    ("THE NEEDLE", "SPINS AND SPINS. LET THEM TIRE THEMSELVES OUT.", [6, 6, 6, 3, 6, 5]),
];
pub fn begun(p: &Profile) -> bool {
    p.has("begun")
}
pub fn begin(p: &mut Profile, n: usize) {
    if begun(p) {
        return;
    }
    p.set("begun", 1);
    for id in Build::of(STARTERS[n % 3].2).parts {
        gain(p, id);
        fit(p, id);
        p.set(&format!("new{}", id.0), 0);
    }
    earn(p, 150);
    p.set("pack0", 1);
    p.set("arena0", 1);
}

// ---- Dishes --------------------------------------------------------------------------------------

pub fn has_arena(p: &Profile, n: u8) -> bool {
    n == 0 || p.get(&format!("arena{n}")) > 0
}
pub fn arena_price(n: u8) -> i64 {
    ARENAS[n as usize].rare.price() * 3 / 2
}
pub fn my_arena(p: &Profile) -> u8 {
    let n = p.get("arena").clamp(0, OWNABLE as i64 - 1) as u8;
    if has_arena(p, n) { n } else { 0 }
}
pub fn turn_arena(p: &mut Profile, by: i32) {
    let mut n = my_arena(p) as i32;
    loop {
        n = (n + by.signum()).rem_euclid(OWNABLE as i32);
        if has_arena(p, n as u8) {
            break;
        }
    }
    p.set("arena", n as i64);
}

// ---- Packs ---------------------------------------------------------------------------------------

pub struct Pack {
    pub name: &'static str,
    pub about: &'static str,
    pub price: i64,
    pub parts: usize,
    /// In a thousand, common to mythic.
    pub odds: [u32; 6],
}

pub static PACKS: [Pack; 5] = [
    Pack { name: "STREET PACK", about: "THREE PARTS FROM ANYWHERE.", price: 120, parts: 3, odds: [560, 290, 110, 32, 7, 1] },
    Pack { name: "TRIBE PACK", about: "THREE PARTS, ALL OF ONE TRIBE. TURN TO CHOOSE.", price: 260, parts: 3, odds: [380, 360, 180, 64, 14, 2] },
    Pack { name: "CHROME PACK", about: "FOUR PARTS, NONE OF THEM COMMON.", price: 700, parts: 4, odds: [0, 520, 330, 118, 27, 5] },
    Pack { name: "CHAMPIONS CASE", about: "THREE PARTS, RARE OR BETTER.", price: 1_900, parts: 3, odds: [0, 0, 600, 300, 85, 15] },
    Pack { name: "MYTH BOX", about: "ONE PART. EPIC, LEGENDARY OR MYTHIC.", price: 4_500, parts: 1, odds: [0, 0, 0, 550, 350, 100] },
];

pub fn free_packs(p: &Profile, n: usize) -> i64 {
    p.get(&format!("pack{n}"))
}

/// Opens one: paid for, or from those that were won. The best comes last.
pub fn open(p: &mut Profile, n: usize, tribe: Option<Tribe>, rng: &mut Rng) -> Option<Vec<(Id, bool)>> {
    let pack = PACKS.get(n)?;
    if free_packs(p, n) > 0 {
        p.set(&format!("pack{n}"), free_packs(p, n) - 1);
    } else if !pay(p, pack.price) {
        return None;
    }
    let mut out: Vec<Id> = Vec::new();
    for _ in 0..pack.parts {
        let mut left = rng.below(1000) as u32;
        let mut rare = Rare::ALL[pack.odds.iter().position(|o| *o > 0).unwrap_or(0)];
        for (r, odds) in Rare::ALL.into_iter().zip(pack.odds) {
            if left < odds {
                rare = r;
                break;
            }
            left -= odds;
        }
        out.push(crate::folk::part_like(Slot::ALL[rng.below(SLOTS)], rare, tribe.filter(|_| n == 1), rng));
    }
    // Bad luck does not go on for ever.
    if out.iter().all(|id| id.part().rare < Rare::Epic) {
        p.set("dry", p.get("dry") + 1);
        if p.get("dry") >= PATIENCE {
            p.set("dry", 0);
            out[0] = crate::folk::part_like(Slot::ALL[rng.below(SLOTS)], Rare::Epic, tribe.filter(|_| n == 1), rng);
        }
    } else {
        p.set("dry", 0);
    }
    out.sort_by_key(|id| id.part().rare);
    p.set("opened", p.get("opened") + 1);
    Some(out.into_iter().map(|id| (id, gain(p, id))).collect())
}
/// Packs until something epic is certain.
pub fn dry(p: &Profile) -> i64 {
    PATIENCE - p.get("dry").clamp(0, PATIENCE - 1)
}

/// What the parts shop has today: the same for everybody, other things tomorrow.
pub fn wares(day: i64) -> Vec<Id> {
    let mut rng = Rng::new(day as u64 * 7_907 + 3);
    let rares = [Rare::Common, Rare::Uncommon, Rare::Uncommon, Rare::Rare, Rare::Rare, Rare::Epic, Rare::Epic, if rng.chance(0.2) { Rare::Mythic } else { Rare::Legendary }];
    let mut out: Vec<Id> = Vec::new();
    for rare in rares {
        for _ in 0..20 {
            let id = crate::folk::part_like(Slot::ALL[rng.below(SLOTS)], rare, None, &mut rng);
            if !out.contains(&id) {
                out.push(id);
                break;
            }
        }
    }
    out
}
pub fn today() -> i64 {
    crate::city::epoch() * crate::city::CRATE_SECONDS as i64 / 86_400
}
pub fn buy(p: &mut Profile, id: Id) -> bool {
    let ok = pay(p, id.part().rare.price());
    if ok {
        gain(p, id);
    }
    ok
}

// ---- People --------------------------------------------------------------------------------------

pub fn beaten(p: &Profile, n: u8) -> i64 {
    p.get(&format!("beat{n}"))
}
pub fn badges(p: &Profile) -> usize {
    (0..DISTRICTS).filter(|d| has_badge(p, *d)).count()
}
pub fn has_badge(p: &Profile, district: usize) -> bool {
    beaten(p, folk::chief(district)) > 0
}
pub fn beaten_in(p: &Profile, district: usize) -> usize {
    (0..EACH - 1).filter(|k| beaten(p, folk::one_of(district, *k)) > 0).count()
}
/// People of a district one has to beat before its champion takes notice.
pub const FOLLOWERS: usize = 4;

// ---- A name ----------------------------------------------------------------------------------------

/// What people call one, and the reputation it takes.
pub const RANKS: [(&str, i64); 7] = [("NOBODY", 0), ("NEW FACE", 30), ("REGULAR", 90), ("KNOWN", 180), ("RESPECTED", 330), ("FEARED", 540), ("LEGEND", 900)];

pub fn rep(p: &Profile) -> i64 {
    p.get("rep").max(0)
}
pub fn rank(p: &Profile) -> usize {
    RANKS.iter().rposition(|r| rep(p) >= r.1).unwrap_or(0)
}
/// The rank somebody asks of whoever wants to play them.
pub fn asks_for(n: u8) -> usize {
    match folk::side(n) {
        Side::Street => (n as usize / EACH).min(RANKS.len() - 1),
        // Behind the houses they are not so particular.
        Side::Alley => (n - LAST - 1) as usize / 3,
        Side::Corpo => [2, 3, 3, 4, 5, 1, 3, 3][(n as usize - LAST as usize - 1 - folk::ALLEYS * 2) % folk::CORPOS],
        Side::Cord => 5,
        Side::Below => 2 + folk::district(n) - DISTRICTS + (n as usize - folk::FIRST_BELOW) % EACH / 4,
    }
}
/// What a battle did to one's name: how much, and whether there is a new word for it.
pub fn fame(p: &mut Profile, foe: u8, won: bool, eager: bool) -> (i64, bool) {
    let (was, mine, theirs) = (rank(p), level(p).0 as f32, folk::level(foe, beaten(p, foe)) as f32);
    let by = if won {
        // Beating the same one again is no news.
        let old = 1.0 / (1.0 + beaten(p, foe) as f32 * 0.6);
        let bold = 1.0 + ((theirs - mine) * 0.06).clamp(-0.5, 0.8);
        let place = if folk::side(foe) == Side::Alley { 2.2 } else if folk::champion(foe) { 2.0 } else { 1.0 };
        ((7.0 + theirs * 0.7) * old * bold * place * if eager { 1.5 } else { 1.0 } * if sip(p, Cup::Gear) { 1.5 } else { 1.0 }).round().max(1.0) as i64
    } else if theirs <= mine {
        -3
    } else {
        0
    };
    // (A rank once earned stays.)
    p.set("rep", (rep(p) + by).max(RANKS[was].1));
    (by, rank(p) > was)
}

/// Whether one has found this hidden court.
pub fn court(p: &Profile, k: usize) -> bool {
    p.get(&format!("court{k}")) > 0
}

/// What losing costs: only behind the houses.
pub fn wager(p: &Profile, foe: u8) -> i64 {
    if folk::side(foe) == Side::Alley { (15 + folk::level(foe, 0) as i64 * 5).min(coins(p)) } else { 0 }
}
/// How much better somebody pays than others.
pub fn pays(foe: u8, eager: bool) -> f32 {
    (match folk::side(foe) {
        Side::Corpo => 5.0,
        Side::Alley => 1.4,
        Side::Below => 1.6,
        _ => 1.0,
    }) * if eager { 1.5 } else { 1.0 }
}

// ---- The Warm Cup ------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cup {
    Espresso,
    Latte,
    Gear,
    Rumour,
}
pub struct Drink {
    pub cup: Cup,
    pub name: &'static str,
    pub about: &'static str,
    pub price: i64,
    /// Battles it stays warm.
    pub lasts: i64,
}
pub static DRINKS: [Drink; 4] = [
    Drink { cup: Cup::Espresso, name: "DOUBLE ESPRESSO", about: "THIRTY PER CENT MORE EXPERIENCE FROM THE NEXT 3 BATTLES.", price: 40, lasts: 3 },
    Drink { cup: Cup::Latte, name: "OIL LATTE", about: "THIRTY PER CENT MORE COINS FROM THE NEXT 3 BATTLES.", price: 60, lasts: 3 },
    Drink { cup: Cup::Gear, name: "CINNAMON GEAR", about: "PEOPLE NOTICE SOMEBODY WITH CRUMBS. HALF AS MUCH REPUTATION AGAIN FROM THE NEXT 2 WINS.", price: 80, lasts: 2 },
    Drink { cup: Cup::Rumour, name: "TEA, AND A RUMOUR", about: "THE ONE BEHIND THE COUNTER KNOWS A PLACE THAT IS ON NO MAP. AFTER THIS IT IS ON YOURS.", price: 120, lasts: 0 },
];
fn warm(cup: Cup) -> &'static str {
    ["cup_xp", "cup_coins", "cup_rep", "cup_none"][cup as usize]
}
/// Battles a drink still lasts.
pub fn left(p: &Profile, cup: Cup) -> i64 {
    p.get(warm(cup))
}
fn sip(p: &mut Profile, cup: Cup) -> bool {
    let n = left(p, cup);
    p.set(warm(cup), (n - 1).max(0));
    n > 0
}
/// Buys a drink; what was heard over it, if there was something.
pub fn drink(p: &mut Profile, n: usize) -> Option<String> {
    let d = &DRINKS[n % DRINKS.len()];
    let secret = (0..folk::ALLEYS).find(|k| !court(p, *k));
    if (d.cup == Cup::Rumour && secret.is_none()) || (d.lasts > 0 && left(p, d.cup) > 0) || !pay(p, d.price) {
        return None;
    }
    p.set("cups", p.get("cups") + 1);
    p.set(warm(d.cup), d.lasts);
    Some(match secret {
        Some(k) if d.cup == Cup::Rumour => {
            p.set(&format!("court{k}"), 1);
            format!("{} IS ON YOUR MAP", folk::COURTS[k])
        }
        _ => format!("{}: WARM HANDS", d.name),
    })
}

/// Why somebody will not play yet.
pub fn refusal(p: &Profile, n: u8) -> Option<String> {
    let need = asks_for(n);
    if n == LAST && badges(p) < DISTRICTS {
        return Some(format!("BRING ME ALL SIX BADGES. YOU HAVE {}.", badges(p)));
    }
    if rank(p) < need {
        let rank = RANKS[need].0;
        return Some(match folk::side(n) {
            Side::Corpo => format!("SECURITY! WE ONLY MEET PEOPLE WHO ARE AT LEAST {rank}."),
            Side::Alley => format!("NEVER HEARD OF YOU. COME BACK WHEN YOU ARE {rank}."),
            Side::Below => format!("WE HEAR EVERYTHING DOWN HERE. NOT YOUR NAME, THOUGH. BE {rank} FIRST."),
            _ => format!("WHO ARE YOU AGAIN? I PLAY WHOEVER IS AT LEAST {rank}."),
        });
    }
    if folk::champion(n) && n != LAST {
        let have = beaten_in(p, folk::district(n));
        return (have < FOLLOWERS).then(|| format!("BEAT {} MORE OF MY PEOPLE FIRST.", FOLLOWERS - have));
    }
    None
}

// ---- Bounties ------------------------------------------------------------------------------------

pub struct Bounty {
    pub name: &'static str,
    pub need: i64,
    pub coins: i64,
    /// A pack on top.
    pub pack: Option<usize>,
    pub count: fn(&Tally, bool) -> i64,
}

pub static BOUNTIES: [Bounty; 12] = [
    Bounty { name: "WIN 2 BATTLES", need: 2, coins: 120, pack: None, count: |_, won| won as i64 },
    Bounty { name: "TURN BACK 6 DASHES", need: 6, coins: 150, pack: None, count: |t, _| t.parries as i64 },
    Bounty { name: "LAND 20 SMASHES", need: 20, coins: 120, pack: None, count: |t, _| t.smashes as i64 },
    Bounty { name: "PUSH 3 OUT OF THE DISH", need: 3, coins: 160, pack: None, count: |t, _| t.outs as i64 },
    Bounty { name: "PULL 5 PERFECT RIPS", need: 5, coins: 130, pack: None, count: |t, _| t.perfects as i64 },
    Bounty { name: "BURST 3 TOPS", need: 3, coins: 180, pack: None, count: |t, _| t.bursts as i64 },
    Bounty { name: "DODGE 8 DASHES", need: 8, coins: 140, pack: None, count: |t, _| t.dodges as i64 },
    Bounty { name: "LAND 6 SLAMS", need: 6, coins: 150, pack: None, count: |t, _| t.slams as i64 },
    Bounty { name: "WIN 5 BATTLES", need: 5, coins: 200, pack: Some(0), count: |_, won| won as i64 },
    Bounty { name: "USE YOUR SPECIAL 6 TIMES", need: 6, coins: 130, pack: None, count: |t, _| t.powers as i64 },
    Bounty { name: "ROLL OVER 10 PICKUPS", need: 10, coins: 120, pack: None, count: |t, _| t.pickups as i64 },
    Bounty { name: "PLAY 6 BATTLES", need: 6, coins: 160, pack: Some(0), count: |_, _| 1 },
];
pub const BOARD: usize = 3;

/// The three on the board: which, and how far along.
pub fn bounties(p: &Profile) -> [(usize, i64); BOARD] {
    std::array::from_fn(|i| {
        let n = if p.has(&format!("bounty{i}")) { p.get(&format!("bounty{i}")) as usize % BOUNTIES.len() } else { [0, 4, 2][i] };
        (n, p.get(&format!("done{i}")))
    })
}

/// What a battle brought.
#[derive(Clone, Debug, Default)]
pub struct Reward {
    pub coins: i64,
    pub xp: i64,
    pub levels: u8,
    pub bounties: Vec<&'static str>,
    pub packs: Vec<usize>,
    pub rep: i64,
    /// A new word for one, if there is one now.
    pub rank: Option<usize>,
}

/// After a battle: `worth` is how good the other was, in levels; `pay` is for the coins alone.
pub fn settle(p: &mut Profile, won: bool, worth: u8, tally: &Tally, fee: f32, pay: f32) -> Reward {
    let pay = pay * if sip(p, Cup::Latte) { 1.3 } else { 1.0 };
    let learns = fee * if sip(p, Cup::Espresso) { 1.3 } else { 1.0 };
    let before = level(p).0;
    let style = (tally.smashes + tally.parries * 2 + tally.slams * 2 + tally.dodges * 2 + tally.bursts * 5 + tally.outs * 4 + tally.perfects * 3).min(60) as i64;
    let show = 1.0 + talents(p)[SHOWMAN] as f32 * 0.12;
    let base = if won { 45 + worth as i64 * 7 } else { 14 + worth as i64 * 2 };
    let mut out = Reward { coins: ((base + style) as f32 * show * fee * pay) as i64, xp: ((if won { 40 + worth as i64 * 6 } else { 16 + worth as i64 * 2 } + style / 2) as f32 * learns) as i64, ..Default::default() };
    for (i, (n, done)) in bounties(p).into_iter().enumerate() {
        let b = &BOUNTIES[n];
        let done = done + (b.count)(tally, won);
        if done >= b.need {
            out.coins += b.coins;
            out.bounties.push(b.name);
            if let Some(k) = b.pack {
                out.packs.push(k);
            }
            // The next that is not on the board already.
            let mut next = (n + 5) % BOUNTIES.len();
            while bounties(p).iter().any(|x| x.0 == next) {
                next = (next + 1) % BOUNTIES.len();
            }
            p.set(&format!("bounty{i}"), next as i64);
            p.set(&format!("done{i}"), 0);
        } else {
            p.set(&format!("bounty{i}"), n as i64);
            p.set(&format!("done{i}"), done);
        }
    }
    crate::story::note(p, tally);
    p.set("fights", p.get("fights") + 1);
    p.set("wins", p.get("wins") + won as i64);
    p.set("streak", if won { p.get("streak") + 1 } else { 0 });
    let row = p.get("streak");
    p.most("streak_most", row);
    earn(p, out.coins);
    p.set("xp", p.get("xp") + out.xp);
    out.levels = level(p).0 - before;
    // Each level brings a pack, better ones later.
    for l in before + 1..=level(p).0 {
        out.packs.push(if l % 10 == 0 { 3 } else if l % 5 == 0 { 2 } else { 0 });
    }
    for k in &out.packs {
        p.set(&format!("pack{k}"), free_packs(p, *k) + 1);
    }
    out
}

/// A crate in a back street: a few coins, sometimes more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Found {
    Coins(i64),
    Part(Id, bool),
    Pack(usize),
}
pub fn crate_open(p: &mut Profile, spot: usize, epoch: i64, rng: &mut Rng) -> Option<Found> {
    let key = format!("crate{spot}");
    if p.get(&key) == epoch {
        return None;
    }
    p.set(&key, epoch);
    Some(if rng.chance(0.5) {
        let n = 25 + rng.below(6) as i64 * 10;
        earn(p, n);
        Found::Coins(n)
    } else if rng.chance(0.75) {
        let rare = [Rare::Common, Rare::Common, Rare::Uncommon, Rare::Uncommon, Rare::Rare][rng.below(5)];
        let id = crate::folk::part_like(Slot::ALL[rng.below(SLOTS)], rare, None, rng);
        let new = gain(p, id);
        Found::Part(id, new)
    } else {
        p.set("pack0", free_packs(p, 0) + 1);
        Found::Pack(0)
    })
}

/// Of a collection: people beaten at least once.
pub fn people(p: &Profile) -> usize {
    (0..FOLK as u8).filter(|n| beaten(p, *n) > 0).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new() -> Profile {
        let mut p = Profile::default();
        begin(&mut p, 1);
        p
    }

    #[test]
    fn a_beginner_has_a_top_and_a_pack() {
        for n in 0..3 {
            let mut p = Profile::default();
            begin(&mut p, n);
            assert_eq!(build(&p), Build::of(STARTERS[n].2));
            assert!(build(&p).real() && known(&p) == SLOTS && free_packs(&p, 0) == 1);
            begin(&mut p, 0);
            assert_eq!(coins(&p), 150, "only once");
            assert_eq!(open(&mut p, 0, None, &mut Rng::new(1)).unwrap().len(), 3);
            assert_eq!(coins(&p), 150, "that one was free");
            assert!(open(&mut p, 2, None, &mut Rng::new(1)).is_none());
        }
    }

    #[test]
    fn packs_keep_to_their_odds_and_patience_pays() {
        for pack in &PACKS {
            assert_eq!(pack.odds.iter().sum::<u32>(), 1000, "{}", pack.name);
        }
        let mut p = new();
        let mut rng = Rng::new(3);
        earn(&mut p, 10_000_000);
        let (mut epic, mut dry) = (0, 0);
        for _ in 0..3000 {
            let best = open(&mut p, 0, None, &mut rng).unwrap().last().unwrap().0.part().rare;
            dry = if best >= Rare::Epic { 0 } else { dry + 1 };
            epic += (best >= Rare::Epic) as u32;
            assert!(dry < PATIENCE);
        }
        assert!((450..900).contains(&epic), "{epic}");
        assert!(open(&mut p, 1, Some(Tribe::Volt), &mut rng).unwrap().iter().all(|(id, _)| id.part().tribe == Tribe::Volt));
        assert!(open(&mut p, 3, None, &mut rng).unwrap().iter().all(|(id, _)| id.part().rare >= Rare::Rare));
    }

    #[test]
    fn spares_become_scrap_and_scrap_makes_parts_better() {
        let mut p = new();
        let id = build(&p).parts[1];
        for _ in 0..12 {
            gain(&mut p, id);
        }
        assert!(!upgrade(&mut p, id));
        assert_eq!(melt(&mut p), 12 * id.part().rare.scrap());
        assert!(upgrade(&mut p, id) && part_level(&p, id) == 2 && build(&p).levels[1] == 2);
        assert_eq!((has(&p, id), spares(&p)), (1, 0));
    }

    #[test]
    fn each_top_is_its_own() {
        let mut p = new();
        let was = build(&p);
        let id = Id::new(Slot::Tip, 5);
        gain(&mut p, id);
        p.set("top", 1);
        assert_eq!(build(&p), was, "begins like the first");
        fit(&mut p, id);
        assert_eq!(build(&p).part(Slot::Tip), id);
        p.set("top", 0);
        assert_eq!(build(&p), was);
    }

    #[test]
    fn levels_talents_and_bounties() {
        let mut p = new();
        assert_eq!((level(&p).0, points_left(&p)), (1, 0));
        let t = Tally { parries: 7, ..Default::default() };
        p.set("bounty0", 1);
        let r = settle(&mut p, true, 5, &t, 1.0, 1.0);
        assert_eq!(r.bounties, vec![BOUNTIES[1].name]);
        assert_ne!(bounties(&p)[0].0, 1);
        p.set("xp", 1_000);
        assert!(points_left(&p) > 3 && (0..3).all(|_| learn(&mut p, 0)) && !learn(&mut p, 0));
        assert!(card(&p).honest() == Some(card(&p)));
        p.set("xp", i64::MAX / 2);
        assert_eq!(level(&p).0, TOP_LEVEL);
    }

    #[test]
    fn champions_wait_for_their_people() {
        let mut p = new();
        assert!(refusal(&p, 0).is_none() && refusal(&p, 7).is_some() && refusal(&p, LAST).is_some());
        (0..FOLLOWERS as u8).for_each(|n| p.set(&format!("beat{n}"), 1));
        assert!(refusal(&p, 7).is_none());
        assert!(refusal(&p, 8).is_some_and(|s| s.contains("NEW FACE")));
        let (by, up) = fame(&mut p, LAST + 1, true, true);
        assert!(by > 10 && (rank(&p) > 0) == up);
        p.set("rep", RANKS[6].1);
        (0..DISTRICTS).for_each(|d| p.set(&format!("beat{}", d * EACH + EACH - 1), 1));
        assert!(refusal(&p, LAST).is_none());
    }

    #[test]
    fn the_shop_changes_overnight() {
        assert_eq!(wares(5), wares(5));
        assert_ne!(wares(5), wares(6));
        assert_eq!(wares(9).len(), 8);
    }

    #[test]
    fn a_crate_opens_once() {
        let mut p = new();
        assert!(crate_open(&mut p, 3, 90, &mut Rng::new(1)).is_some());
        assert!(crate_open(&mut p, 3, 90, &mut Rng::new(1)).is_none());
        assert!(crate_open(&mut p, 3, 91, &mut Rng::new(1)).is_some());
    }
}
