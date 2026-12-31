//! The people of the town: who they are, where they stand, what they say, and what they play with.

use crate::{
    city,
    kit::{Build, Card, TALENTS, TRICKS},
    parts::{self, Id, Slot},
    rules::{Rare, Tribe},
};
use bevy::prelude::*;
use std::{f32::consts::PI, sync::LazyLock};
use oz_core::rng::Rng;

/// Trainers in each of the six districts; the last of them is its champion.
pub const EACH: usize = 8;
pub const DISTRICTS: usize = 6;
/// And the one on the plaza whom nobody has beaten.
pub const LAST: u8 = (EACH * DISTRICTS) as u8;
/// Courts no map shows, with two people each who play for more than parts.
pub const ALLEYS: usize = 5;
/// OVERWIND's people: five before the tower, three on the greens.
pub const CORPOS: usize = 8;
/// The first of those who live below the town: two peoples of [`EACH`], with a champion each.
pub const FIRST_BELOW: usize = LAST as usize + 1 + ALLEYS * 2 + CORPOS;
pub const FOLK: usize = FIRST_BELOW + EACH * 2;
/// All who have a champion: the districts, and the two peoples below.
pub const PEOPLES: usize = DISTRICTS + 2;
/// The champion of one of them, and the others by number.
pub fn chief(people: usize) -> u8 {
    one_of(people, EACH - 1)
}
pub fn one_of(people: usize, k: usize) -> u8 {
    (if people < DISTRICTS { people * EACH } else { FIRST_BELOW + (people - DISTRICTS) * EACH } + k) as u8
}

/// Whom somebody belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Street,
    Alley,
    Corpo,
    /// The CORDMASTER belongs to nobody.
    Cord,
    /// From the town below.
    Below,
}
pub fn side(n: u8) -> Side {
    match n as usize {
        k if k < LAST as usize => Side::Street,
        k if k == LAST as usize => Side::Cord,
        k if k >= FIRST_BELOW => Side::Below,
        k if k <= LAST as usize + ALLEYS * 2 => Side::Alley,
        _ => Side::Corpo,
    }
}
/// Who comes along when somebody is asked for two against two: a neighbour.
pub fn partner(n: u8) -> u8 {
    match side(n) {
        Side::Street => n ^ 1,
        Side::Below => FIRST_BELOW as u8 + ((n - FIRST_BELOW as u8) ^ 1),
        Side::Cord => LAST - 1,
        Side::Alley => LAST + 1 + ((n - LAST - 1) ^ 1),
        Side::Corpo => {
            let first = (FIRST_BELOW - CORPOS) as u8;
            first + ((n - first) ^ 1)
        }
    }
}
/// The tribe they swear by.
pub fn tribe(n: u8) -> Tribe {
    match side(n) {
        Side::Street | Side::Cord | Side::Below => HOMES[district(n)],
        Side::Alley => HOMES[(n as usize * 5 + 2) % DISTRICTS],
        Side::Corpo => HOMES[(n as usize * 7 + 1) % DISTRICTS],
    }
}
pub const COURTS: [&str; ALLEYS] = ["THE DRIP", "LAUNDRY COURT", "RAT YARD", "THE FUSE BOX", "LAST LIGHT"];

pub struct Person {
    pub name: &'static str,
    pub says: &'static str,
}

const fn who(name: &'static str, says: &'static str) -> Person {
    Person { name, says }
}

pub static PEOPLE: [Person; FOLK] = [
    who("COGSWORTH", "NEW HERE? EVERYBODY LOSES THE FIRST ONE. NOT ME, THOUGH."),
    who("PIP", "MY MUM SAYS I MAY PLAY UNTIL THE LAMPS COME ON."),
    who("RUSTY", "I FOUND THIS TOP IN A DRAIN. IT IS A GOOD TOP."),
    who("TIN TAM", "I GUARD UNTIL YOU ARE BORED. THEN I DO NOT."),
    who("MARROW", "EVERY SCRATCH ON THIS BLADE HAS A NAME."),
    who("OLD DUTCH", "I PLAYED THIS WHEN THE DISHES WERE REAL DISHES."),
    who("BRICKS", "THE GROUND AND I HAVE AN UNDERSTANDING."),
    who("GRANITE GRETA", "THE YARD IS MINE. SO IS THE BADGE. COME AND PUSH."),
    who("BREEZE", "YOU WILL NOT HIT ME. NOBODY HITS ME."),
    who("LARK", "UP HERE THE AIR IS FASTER."),
    who("TUMBLE", "I FALL A LOT. MOSTLY ON OTHER PEOPLE."),
    who("QUILL", "WATCH MY TOP, NOT ME. EVERYBODY WATCHES ME."),
    who("SWIFT SADIE", "THREE DASHES. THAT IS ALL IT TAKES."),
    who("KITE", "THE WALL IS A ROAD, IF YOU ARE QUICK."),
    who("FLUTTER", "I DODGE THINGS THAT HAVE NOT HAPPENED YET."),
    who("GALE FORCE GUS", "THE WIND BLOWS WHERE I TELL IT TO."),
    who("SHIVER", "C-C-CAREFUL. IT IS S-SLIPPERY."),
    who("NUMB NORA", "I DO NOT FEEL YOUR SMASHES. OR MUCH ELSE."),
    who("SLEET", "SLOW IS SMOOTH. YOU WILL BE VERY SMOOTH."),
    who("PENGUIN PETE", "IT IS NOT A COSTUME."),
    who("FROSTINE", "COLD HANDS, COLD TOP, WARM TROPHY SHELF."),
    who("GLACIER", "WAIT. WAIT. WAIT. NOW."),
    who("HAIL MARY", "I ONLY PLAY WHEN I AM LOSING."),
    who("PROFESSOR ZERO", "YOUR MOVEMENT IS A PROBLEM. I HAVE SOLVED IT."),
    who("FLICKER", "MIND THE CABLES. AND THE LIGHTNING."),
    who("OHM", "RESISTANCE IS USEFUL, ACTUALLY."),
    who("SOCKETS", "I HAVE NOT SLEPT SINCE TUESDAY!"),
    who("ZIGGY", "LEFT, RIGHT, LEFT, BOOM."),
    who("AMPERE ANN", "CHARGE FIRST, ASK LATER."),
    who("BUZZ", "THE CROWD LOVES A STORM."),
    who("NEON NELL", "I PAY MY LIGHT BILL WITH OTHER PEOPLES PARTS."),
    who("THE CONDUCTOR", "I LIFT ONE HAND, AND THE SKY COMES DOWN."),
    who("CINDER", "IT IS SUPPOSED TO SMOKE."),
    who("ASHLEY", "I BURNT DOWN ONE DISH. ONE!"),
    who("SCORCH", "STAND STILL FOR A SECOND, WILL YOU?"),
    who("PEPPER", "HOT ENOUGH FOR YOU?"),
    who("BLAZE BO", "WHO NEEDS A GUARD WHEN THEY HAVE NO TOP LEFT?"),
    who("KINDLE", "SLOW TO START. YOU SHOULD HOPE IT ENDS SOON."),
    who("SMELTER", "I MAKE THESE. I ALSO UNMAKE THEM."),
    who("MADAME FURNACE", "DARLING, THE KITCHEN IS ALWAYS THIS WARM."),
    who("HUSH-HUSH", "YOU DID NOT SEE ME. LET US PLAY."),
    who("ECHO", "PLAY? PLAY? PLAY?"),
    who("DUSK", "WHAT I TAKE, I KEEP."),
    who("MISTER NOBODY", "I HAVE ALWAYS BEEN STANDING HERE."),
    who("HOLLOW", "YOUR SPIN LOOKS HEAVY. LET ME CARRY SOME."),
    who("LULLABY", "SLEEP NOW, LITTLE TOP."),
    who("MOTHWING", "I LIKE THE LAMP. I LIKE YOUR PARTS."),
    who("THE LANDLORD", "EVERYTHING FALLS TO ME IN THE END."),
    who("THE CORDMASTER", "SIX BADGES. GOOD. NOW FORGET ALL YOU LEARNED FOR THEM."),
    // Behind the houses.
    who("SLIM SHIM", "NO NAMES. EXCEPT MINE. MINE IS SLIM."),
    who("MAMA RATCHET", "EAT SOMETHING FIRST. THEN LOSE."),
    who("KNUCKLES", "RULES ARE FOR PLACES WITH DOORS."),
    who("NO-NAME NED", "YOU OWE ME A PART ALREADY. YOU JUST DO NOT KNOW IT."),
    who("WHISPER", "...COME CLOSER. ...CLOSER. ...GOT YOU."),
    who("CUTTER", "I SHARPEN THEM MYSELF. LISTEN TO THAT."),
    who("DICE", "HEADS I WIN. TAILS YOU BURST."),
    who("GRANDMA SAW", "BE GENTLE WITH AN OLD LADY, DEAR. I WILL NOT BE."),
    who("THE DRAIN", "IT ALL COMES DOWN TO ME."),
    who("BLACKOUT", "THE LAMPS GO OUT WHEN I PULL."),
    // OVERWIND.
    who("INTERN 44", "I AM NOT PAID ENOUGH FOR THIS. I AM NOT PAID."),
    who("MR LEDGER", "I HAVE CALCULATED YOUR DEFEAT. PLEASE SIGN HERE."),
    who("MS SYNERGY", "LET US CIRCLE BACK TO THE PART WHERE YOU LOSE."),
    who("HEAD OF SPIN", "THIS IS A MARKET LEADING TOP. YOURS IS A HOBBY."),
    who("THE CHAIRWOMAN", "I BUY THINGS. IT IS QUICKER THAN WINNING THEM. BUT VERY WELL."),
    who("SURVEYOR KLINE", "FOUR POINT TWO METRES. AND ALL OF THEM OURS."),
    who("THE COLLECTOR", "WHAT A LOVELY TOP. IT WILL LOOK WELL IN THE CASE."),
    who("VP OF OPTIONS", "YOU HAVE TWO OPTIONS. BOTH ARE MINE."),
    // Below: those who grow things.
    who("SPROUT", "YOU CAME DOWN! NOBODY COMES DOWN! DO YOU HAVE A SKY WITH YOU?"),
    who("OLD MOSS", "SIT STILL FOR A YEAR OR TWO. THEN WE CAN PLAY."),
    who("BRIAR ROSE", "PRETTY, IS IT NOT? NOW TRY TO TOUCH IT."),
    who("TOADSTOOL TED", "THIS IS NOT A HAT."),
    who("NETTLE NAN", "IT ONLY STINGS IF YOU PUSH. SO PUSH."),
    who("DOCTOR HUMUS", "EVERYTHING FEEDS SOMETHING. TODAY, YOU FEED ME."),
    who("CREEPER", "YOU HAVE STOOD THERE TOO LONG. I HAVE YOUR FOOT."),
    who("MOTHER BLOOM", "I WATERED THIS HALL WITH LOST BATTLES. YOURS WILL DO NICELY."),
    // And those who keep time.
    who("TOCK", "YOU ARE FOUR SECONDS LATE."),
    who("PENDULA", "BACK AND FORTH, BACK AND FORTH. AND BACK."),
    who("DING", "I HIT THINGS. THEY RING. IT IS A GOOD LIFE."),
    who("QUARTER PAST", "I USED TO BE HALF PAST. LONG STORY."),
    who("SISTER CARILLON", "EVERY TOP HAS A NOTE. LET ME FIND YOURS."),
    who("OVERDUE", "I SHOULD HAVE WON THIS YEARS AGO."),
    who("THE UNWINDER", "THREE. TWO. ONE. OH, YOU ARE STILL HERE."),
    who("GRANDFATHER HOUR", "I HAVE COUNTED EVERY TURN IT EVER MADE. IT HAS ONE LEFT."),
];

/// The tribe of each district, easiest first.
pub const HOMES: [Tribe; PEOPLES] = [Tribe::Stone, Tribe::Gale, Tribe::Frost, Tribe::Volt, Tribe::Ember, Tribe::Void, Tribe::Bloom, Tribe::Chime];

pub fn district(n: u8) -> usize {
    if n as usize >= FIRST_BELOW { DISTRICTS + (n as usize - FIRST_BELOW) / EACH } else { (n as usize / EACH).min(DISTRICTS - 1) }
}
pub fn champion(n: u8) -> bool {
    (n < LAST && n as usize % EACH == EACH - 1) || n == LAST || (0..2).any(|k| n == chief(DISTRICTS + k))
}
pub fn person(n: u8) -> &'static Person {
    &PEOPLE[n as usize % FOLK]
}

/// How good they are, after losing to this player so many times: they learn too.
pub fn level(n: u8, beaten: i64) -> u8 {
    let base = if side(n) == Side::Below { let k = n - FIRST_BELOW as u8; 14 + k / EACH as u8 * 8 + k % EACH as u8 * 7 / 5 + champion(n) as u8 * 3 } else if n == LAST { 36 } else if side(n) == Side::Alley { 5 + (n - LAST - 1) * 3 } else if side(n) == Side::Corpo { [14, 18, 23, 28, 34, 7, 16, 20][(n as usize - LAST as usize - 1 - ALLEYS * 2) % CORPOS] } else { 1 + district(n) as u8 * 5 + (n as usize % EACH) as u8 * 5 / 7 + champion(n) as u8 * 2 };
    (base as i64 + beaten.clamp(0, 8) * 2).min(crate::purse::TOP_LEVEL as i64) as u8
}
pub fn skill(level: u8) -> f32 {
    (0.04 + level as f32 / 36.0).min(1.0)
}

/// The best rarity somebody of this level could have, and how likely each is.
fn rarity(level: u8, rng: &mut Rng) -> Rare {
    let k = level as f32 / 36.0 + rng.range(-0.16, 0.16);
    match k {
        k if k < 0.17 => Rare::Common,
        k if k < 0.36 => Rare::Uncommon,
        k if k < 0.58 => Rare::Rare,
        k if k < 0.80 => Rare::Epic,
        k if k < 1.0 => Rare::Legendary,
        _ => Rare::Mythic,
    }
}

pub fn part_like(slot: Slot, rare: Rare, tribe: Option<Tribe>, rng: &mut Rng) -> Id {
    let all: Vec<Id> = parts::of_slot(slot).filter(|p| p.part().rare == rare).collect();
    let own: Vec<Id> = all.iter().copied().filter(|p| Some(p.part().tribe) == tribe).collect();
    *rng.pick(&own).or_else(|| rng.pick(&all)).unwrap_or(&all[0])
}

/// What a trainer plays with: always the same at the same level, so what one sees can be won.
pub fn card(n: u8, beaten: i64) -> Card {
    let level = level(n, beaten);
    card_like(level, tribe(n), n as u64 * 977 + beaten.clamp(0, 8) as u64 * 31 + 5, champion(n))
}

pub fn card_like(level: u8, tribe: Tribe, seed: u64, best: bool) -> Card {
    let mut rng = Rng::new(seed);
    let up = 1 + (level / 12).min(3);
    let build = Build {
        parts: Slot::ALL.map(|slot| {
            let rare = rarity(level + best as u8 * 3, &mut rng);
            let tribe = rng.chance(if best { 0.9 } else { 0.55 }).then_some(tribe);
            part_like(slot, rare, tribe, &mut rng)
        }),
        levels: [up; parts::SLOTS],
        // Whoever is good has been to a workbench.
        stamps: std::array::from_fn(|_| if level >= 10 && rng.chance(level as f32 / 60.0) { 1 + rng.below(crate::extras::STAMPS.len()) as u8 } else { 0 }),
    };
    let mut talents = [0u8; TALENTS];
    for _ in 1..level {
        let t = &mut talents[rng.below(TALENTS)];
        *t = (*t + 1).min(crate::kit::RANKS);
    }
    let known = TRICKS.iter().filter(|t| t.level <= level).count();
    Card { build, level, talents, trick: rng.below(known) as u8, boons: [0; crate::extras::CARRIED] }
}

/// Where somebody is at this moment, which way they look, and how fast they walk. The same on
/// every machine, so nobody has to be told.
pub fn stroll(n: u8, t: f32) -> (Vec2, f32, f32) {
    let (home, to) = city::CITY.beats[n as usize % FOLK];
    let mid = city::CITY.dishes[city::site_of(n)];
    if home == to {
        return (home, city::heading(mid - home), 0.0);
    }
    // Between two places near home, with a rest at each end.
    let mut rng = Rng::new(n as u64 * 31 + 7);
    const PACE: f32 = 1.3;
    let (walk, rest) = (home.distance(to) / PACE, rng.range(6.0, 14.0));
    let k = (t + rng.range(0.0, 60.0)).rem_euclid(2.0 * (walk + rest));
    let (there, back) = (city::heading(to - home), city::heading(home - to));
    // (Resting they look at what goes on in the dish.)
    let idle = |at: Vec2| city::heading(mid - at) + (k * 0.5).sin() * 0.5;
    if k < rest {
        (home, idle(home), 0.0)
    } else if k < rest + walk {
        (home.lerp(to, (k - rest) / walk), there, PACE)
    } else if k < 2.0 * rest + walk {
        (to, idle(to), 0.0)
    } else {
        (to.lerp(home, (k - 2.0 * rest - walk) / walk), back, PACE)
    }
}

/// How long somebody stays in the mood for a battle.
const MOOD: f32 = 80.0;
/// Whether they are itching to play right now: then it pays more.
pub fn eager(n: u8, t: f32) -> bool {
    n != LAST && Rng::new(((t / MOOD + n as f32 * 0.37) as u64) << 8 | n as u64).below(4) == 0
}

// ---- Those who only live here ------------------------------------------------------------------------

/// Passers-by: they have no name and no top, but somewhere to be.
pub const PASSERS: usize = 84;

pub struct Passer {
    pub at: Vec2,
    pub yaw: f32,
    pub pace: f32,
    pub stride: f32,
}

/// The way somebody walks, over and over.
struct Round {
    street: usize,
    /// Between these places of it.
    from: f32,
    to: f32,
    pace: f32,
    /// How far from its middle, as a share of its half.
    side: f32,
    start: f32,
    walk: f32,
    rest: f32,
    /// Dishes in the way: where along the street, how far beside it, and on which side to pass
    /// (0 for one's own).
    dishes: Vec<(f32, f32, f32)>,
}

/// Room to walk around a dish.
const ROUND_DISH: f32 = city::DISH_ROOM + 1.0;

static ROUNDS: LazyLock<Vec<Round>> = LazyLock::new(|| {
    let city = &*city::CITY;
    // (Long streets have more of them; alleys have none.)
    let open: Vec<usize> = (0..city.streets.len()).filter(|n| city.streets[*n].half > 2.0).collect();
    let whole: f32 = open.iter().map(|n| city.streets[*n].long()).sum();
    (0..PASSERS)
        .map(|n| {
            let mut rng = Rng::new(n as u64 * 131 + 17);
            let mut pick = rng.unit() * whole;
            let street = *open.iter().find(|n| { pick -= city.streets[**n].long(); pick <= 0.0 }).unwrap_or(&open[0]);
            let s = &city.streets[street];
            // They turn before a dish the street ends at.
            let free = |k: f32| city.dishes.iter().all(|d| d.distance(s.along(k).0) > ROUND_DISH + 0.5);
            let (mut from, mut to) = (0.5, s.long() - 0.5);
            while !free(from) && from < to - 4.0 { from += 0.5 }
            while !free(to) && from < to - 4.0 { to -= 0.5 }
            let dishes = city.dishes.iter().filter_map(|d| {
                let k = (0..(s.long() * 2.0) as i32).map(|k| k as f32 * 0.5).min_by(|a, b| s.along(*a).0.distance(*d).total_cmp(&s.along(*b).0.distance(*d)))?;
                let (mid, way) = s.along(k);
                let aside = (*d - mid).dot(way.perp());
                (mid.distance(*d) < ROUND_DISH + s.half && k > from && k < to).then_some((k, aside, if aside.abs() < 2.5 { 0.0 } else { -aside.signum() }))
            }).collect();
            Round { dishes, street, from, to, pace: rng.range(0.9, 1.9), side: rng.range(0.22, 0.66), start: rng.range(0.0, 500.0), walk: rng.range(12.0, 30.0), rest: rng.range(2.0, 7.0) }
        })
        .collect()
});

/// Where a passer-by is, the same on every machine.
pub fn passer(n: usize, t: f32) -> Passer {
    let city = &*city::CITY;
    let r = &ROUNDS[n % PASSERS];
    let street = &city.streets[r.street];
    // They walk for a while, and stop for a word or to look at something.
    let t = t + r.start;
    let whole = r.walk + r.rest;
    let s = ((t / whole).floor() * r.walk + (t % whole).min(r.walk)) * r.pace;
    let there = |s: f32| {
        let long = r.to - r.from;
        let k = s.rem_euclid(long * 2.0);
        let back = k > long;
        let k = if back { long * 2.0 - k } else { k };
        let (mid, way) = street.along(r.from + k);
        let own = if back { -1.0 } else { 1.0 };
        // On the right, but across the middle where they turn around.
        let mut off = own * street.half * r.side * (k.min(long - k) / 3.0).min(1.0);
        for (at, aside, side) in &r.dishes {
            // Around a dish in good time, in one bow.
            let bow = ((r.from + k - at) / (ROUND_DISH + 6.0)).clamp(-1.0, 1.0) * PI * 0.5;
            let side = if *side == 0.0 { own } else { *side };
            let clear = aside + side * (ROUND_DISH + 0.6);
            off += ((off * side).max(clear * side) * side - off) * (bow.cos().powi(2) * 1.25).min(1.0);
        }
        let p = mid + way.perp() * off;
        // (Small things are stepped around.)
        let clear = city.bump(p, 0.0);
        if clear.distance(p) < 0.5 { clear } else { p }
    };
    let (at, next) = (there(s), there(s + 0.8));
    let moving = t % whole < r.walk;
    let yaw = city::heading(next - at) + if moving { 0.0 } else { 1.3 * if n.is_multiple_of(2) { 1.0 } else { -1.0 } };
    Passer { at, yaw, pace: if moving { r.pace } else { 0.0 }, stride: s * 2.1 }
}

/// What one hears in passing.
pub static CHATTER: [&str; 34] = [
    "MY TOP HAS A COLD.", "THE LAST TRAM WAS LATE AGAIN.", "OVERWIND BOUGHT THE BAKERY.", "DID YOU SEE THAT BURST?", "RENT IS DUE. I PRACTISE.", "SHE PARRIED IT. TWICE!", "TWO SUGARS, NO BOLTS.",
    "MIND THE PUDDLE.", "I ONCE SPUN FOR AN HOUR.", "THE GROUND HUMS AT NIGHT.", "NOBODY GOES BEHIND THE LAUNDRY.", "THAT TOWER LEANS. I SWEAR.", "MY CAT EATS TIPS.", "LEFT SPIN? IN THIS ECONOMY?",
    "I KNOW A COURT WITH GREEN LAMPS.", "THE CORDMASTER NEVER SMILES.", "FRESH BUNS! OLD GEARS!", "THEY DUG UNDER MY CELLAR.", "I LOST MY HAT IN A DISH.", "GRETA PUSHED A CAR ONCE.", "YOU SMELL LIKE WARM METAL.",
    "ANOTHER CORPO. LOOK AT THOSE SHOES.", "MY GRANDSON HAS A MYTHIC. HE SAYS.", "IT RAINED OIL ON TUESDAY.", "THE BIG ONE TURNED OVER LAST NIGHT.", "TWO COINS SAYS THE BLUE ONE WINS.", "KEEP YOUR GUARD SHORT.", "I PREFER THE OLD DISHES.",
    "PIGEONS KNOW THINGS.", "HAVE YOU TRIED JUMPING ON THEM?", "THE COFFEE HERE STARTS ENGINES.", "LISTEN. HEAR THAT WHIRR?", "WHO PAINTED THE CANAL?", "CRATES. ALWAYS IN THE BACK STREETS.",
];
/// What this one says now, if anything.
pub fn chat(n: usize, t: f32) -> Option<&'static str> {
    let k = t / 6.5 + n as f32 * 0.61;
    let mut rng = Rng::new((k as u64) << 9 | n as u64);
    (k.fract() < 0.7 && rng.below(5) == 0).then(|| CHATTER[rng.below(CHATTER.len())])
}

/// The color they wear.
pub fn coat(n: u8) -> Vec3 {
    if n == LAST {
        return Vec3::new(1.0, 0.72, 0.2);
    }
    let own = tribe(n).color();
    let mut rng = Rng::new(n as u64 + 400);
    match side(n) {
        // Suits, all of them alike.
        Side::Corpo => return Vec3::new(0.10, 0.16, 0.20),
        Side::Alley => return own * 0.35 + Vec3::splat(rng.range(0.03, 0.10)),
        _ => {}
    }
    if champion(n) { own } else { own.lerp(Vec3::new(rng.unit(), rng.unit(), rng.unit()), 0.45) * 0.8 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passers_by_stay_on_their_feet() {
        for n in 0..PASSERS {
            for t in 0..40 {
                let (a, b) = (passer(n, t as f32 * 3.0), passer(n, t as f32 * 3.0 + 0.1));
                assert!(city::CITY.dishes.iter().all(|d| d.distance(a.at) > city::DISH_ROOM - 0.3), "{n} walks through a dish");
                assert!(a.at.is_finite() && a.at.length() < city::EDGE + 0.1);
                assert!(a.at.distance(b.at) < 2.2, "{n} jumps from {} to {}", a.at, b.at);
            }
        }
        assert!((0..FOLK as u8).filter(|n| eager(*n, 100.0)).count() > 5);
    }

    #[test]
    fn they_get_better_across_the_town() {
        for n in 0..FOLK as u8 {
            let c = card(n, 0);
            assert!(c.honest() == Some(c) || c.build.real(), "{}", person(n).name);
            assert_eq!(c, card(n, 0), "the same every time");
            assert!(person(n).name.len() <= 16);
            assert!(c.level >= 1);
        }
        assert!(level(0, 0) <= 1 && level(LAST, 0) > level(LAST - 1, 0));
        let worth = |n: u8| card(n, 0).build.parts.iter().map(|p| p.part().rare as usize).sum::<usize>();
        assert!(worth(0) <= 2 && worth(LAST) >= 18, "{} {}", worth(0), worth(LAST));
    }
}
