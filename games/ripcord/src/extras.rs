//! What is not a part and still changes a top: stamps struck into a part at the workbench, duets
//! that wake when two parts meet that belong together, and boons, which last as long as a descent.

use crate::{
    parts::{self, Id, STATS},
    rules::{Effect::{self, *}, Rare, Rule, Trigger::{self, *}, Twist::{self, *}},
};
use std::sync::LazyLock;

#[derive(Debug)]
pub struct Extra {
    pub name: &'static str,
    pub rare: Rare,
    /// Attack, guard, speed, stamina, weight.
    pub stats: [i8; STATS],
    pub rules: &'static [Rule],
    pub twists: &'static [Twist],
}

impl Extra {
    /// What it does, a line for each thing.
    pub fn told(&self) -> Vec<String> {
        let stats: Vec<String> = self.stats.iter().zip(parts::STAT_NAMES).filter(|(s, _)| **s != 0).map(|(s, name)| format!("{name} {s:+}")).collect();
        let mut out = if stats.is_empty() { Vec::new() } else { vec![stats.join("   ")] };
        out.extend(self.rules.iter().map(Rule::told));
        out.extend(self.twists.iter().map(|t| t.told().to_string()));
        out
    }
}

macro_rules! extras {
    ($($name:literal $rare:ident [$($s:expr),*] [$($on:expr => $then:expr, $wait:expr);*] [$($twist:expr),*])*) => {
        &[$(Extra { name: $name, rare: Rare::$rare, stats: [$($s),*], rules: &[$(Rule { on: $on, then: $then, wait: $wait }),*], twists: &[$($twist),*] }),*]
    };
}
const _: Option<(Trigger, Effect)> = None;

// ---- Stamps ------------------------------------------------------------------------------------------

/// Struck into a part, one each. (In a build 0 is none, 1 the first of these.)
pub static STAMPS: &[Extra] = extras! {
    "SHARP" Common [2, 0, 0, 0, 0] [] []
    "THICK" Common [0, 2, 0, 0, 0] [] []
    "OILED" Common [0, 0, 2, 0, 0] [] []
    "BALANCED" Common [0, 0, 0, 2, 0] [] []
    "LEADEN" Common [0, 0, -1, 0, 3] [] []
    "SPITEFUL" Uncommon [0, 0, 0, 0, 0] [Hurt => Charge(4.0), 1.0] []
    "LUCKY" Uncommon [0, 0, 0, 0, 0] [Pickup => Gamble(5.0), 0.0] []
    "THIRSTY" Uncommon [0, 0, 0, 0, 0] [Smash => Leech(2.0), 1.5] []
    "CROOKED" Uncommon [0, 0, 0, 0, 0] [Smash => Rattle(3.0), 1.5] []
    "WINDED" Uncommon [0, 0, 0, 0, 0] [Smash => Tax(12.0), 1.5] []
    "GREEN" Uncommon [0, 0, 0, 0, 0] [Calm => Bloom(3.0), 5.0] []
    "SINGING" Rare [0, 0, 0, 0, 0] [Combo => Toll(7.0), 3.0] []
    "SPARKING" Rare [0, 0, 0, 0, 0] [Dodge => Bolt(6.0), 1.5] []
    "SMOKING" Rare [0, 0, 0, 0, 0] [Dash => Fire(2.5), 2.5] []
    "ROOTED" Rare [0, 1, 0, 0, 1] [Guard => Mend(3.0), 1.5] []
    "HAUNTED" Rare [0, 0, 0, 0, 0] [Low => Ghost(1.2), 0.0; Low => Spin(4.0), 0.0] []
    "PROUD" Epic [1, 1, 0, 0, 0] [Perfect => Might(35.0), 0.0; Perfect => Shield(1.0), 0.0] []
    "STUBBORN" Epic [0, 0, 0, 1, 0] [Behind => Spin(10.0), 0.0; Behind => Charge(30.0), 0.0] []
};

impl Extra {
    /// Scrap it takes to strike this stamp.
    pub fn scrap(&self) -> i64 {
        [30, 70, 160, 320, 600, 900][self.rare as usize]
    }
}

pub fn stamp(n: u8) -> Option<&'static Extra> {
    STAMPS.get((n as usize).checked_sub(1)?)
}

// ---- Duets --------------------------------------------------------------------------------------------

/// Two parts that wake something in each other.
#[derive(Debug)]
pub struct Duet {
    pub parts: [&'static str; 2],
    pub wakes: Extra,
}

macro_rules! duets {
    ($($name:literal: $a:literal + $b:literal [$($on:expr => $then:expr, $wait:expr);*] [$($twist:expr),*])*) => {
        &[$(Duet { parts: [$a, $b], wakes: Extra { name: $name, rare: Rare::Epic, stats: [0; STATS], rules: &[$(Rule { on: $on, then: $then, wait: $wait }),*], twists: &[$($twist),*] } }),*]
    };
}

pub static DUETS: &[Duet] = duets! {
    "HOUSE ON FIRE": "MATCHSTICK" + "FUSE" [Launch => Fire(5.0), 0.0] [Arsonist]
    "COLD FEET": "ICE CUBE" + "SKATE" [Dash => Ice(2.5), 2.0] [IceBorn]
    "NEIGHBOURHOOD WATCH": "GARDEN GNOME" + "MANHOLE COVER" [Plate => Nova(9.0), 1.0] []
    "FLIGHT SCHOOL": "PAPER FAN" + "PAPER PLANE" [Dodge => Might(30.0), 1.0] [LightFeet]
    "PETTY CASH": "PICKPOCKET" + "BLOOD BANK" [Smash => Drain(6.0), 1.0] [Greedy]
    "SMITHY": "BLACKSMITH" + "ANVIL" [Slam => Echo(12.0), 1.0] [Locksmith]
    "LAUGHTER IN THE DARK": "TWO FACES" + "ECLIPSE" [Low => Decoy(6.0), 0.0; Low => Ghost(1.0), 0.0] []
    "GRAVE BUSINESS": "DEBT COLLECTOR" + "UNDERTOW" [Low => Leech(10.0), 0.0] [Executioner]
    "THE COURT IS SITTING": "JUDGE" + "WRATH" [Parry => Storm(2.0), 2.0] [Stormcaller]
    "LONG WINTER": "WINTER KING" + "HEAT DEATH" [Guard => Chill(3.0), 1.0; Every(8.0) => Ice(6.0), 0.0] []
    "HOARD": "DRAGON EYE" + "DETONATOR" [Smash => Burn(3.0), 1.0] [Berserk]
    "THE MOUNTAIN SITS": "MOUNTAIN HEART" + "TORTOISE" [Guard => Shield(1.0), 4.0] [Patient]
    "NO HAIR": "EVENT HORIZON" + "BLACK SUN" [Every(7.0) => Hook(6.0), 0.0] [Opportunist]
    "MORNING": "FIRST LIGHT" + "THOUSAND SWORDS" [Full => Haste(3.0), 4.0] [QuickCharge]
    "SMALL MERCIES": "SHELTER" + "PEBBLE" [Plate => Mend(12.0), 0.5] []
    "ARACHNE": "SPIDER LEGS" + "ICICLE CHAIN" [Hit => Rust(2.0), 2.0] []
    // What the two below bring.
    "SPRING CLEANING": "DAISY CHAIN" + "WATERING CAN" [Every(4.0) => Bloom(4.0), 0.0] [Gardener]
    "BEEKEEPER": "BUMBLEBEE" + "HONEY POT" [Smash => Bloom(4.0), 1.5] [Gardener]
    "OVERGROWN": "IVY LEAGUE" + "TAPROOT" [Calm => Hedge(5.0), 4.0] [DeepRoots]
    "NIGHT GARDEN": "MOON FLOWER" + "FIREFLY JAR" [Every(5.0) => Turret(4.0), 0.0] []
    "VENUS": "FLYTRAP" + "BRAMBLE" [Guard => Hook(5.0), 2.0; Guard => Rust(4.0), 2.0] [Thorns]
    "OLD GROWTH": "THE LAST TREE" + "THOUSAND RINGS" [Low => Bloom(14.0), 0.0] [Evergreen]
    "PUNCTUAL": "ALARM CLOCK" + "MAINSPRING" [Perfect => Stop(1.0), 0.0] [Metronome]
    "CHAMBER MUSIC": "TUNING FORK" + "MUSIC BOX" [Combo => Charge(18.0), 1.0] [Metronome]
    "SUNDAY BELLS": "CHURCH MOUSE" + "BELL METAL" [Slam => Toll(10.0), 1.0] []
    "BORROWED TIME": "HOURGLASS" + "SECOND HAND" [Low => Rewind, 0.0; Low => Stop(1.2), 0.0] []
    "FULL ORCHESTRA": "THE MAESTRO" + "GRAND FINALE" [Combo => Storm(3.0), 1.5] [Encore]
    "MIDNIGHT": "TWELFTH STROKE" + "THE HOUR HAND" [Every(12.0) => Stop(1.5), 0.0; Every(12.0) => Toll(20.0), 0.0] []
    // Across the tribes.
    "WEATHER REPORT": "WEATHER VANE" + "WASHING LINE" [Dodge => Gamble(8.0), 1.0] []
    "GREENHOUSE": "GREENHOUSE GLASS" + "SUNFLOWER" [Every(5.0) => Bloom(4.0), 0.0] [Sapling]
    "PIRATE RADIO": "ANTENNA" + "TRAM WIRE" [Every(6.0) => Bolt(10.0), 0.0] [Stormcaller]
    "BULL IN A SHOP": "BULL HORN" + "GLASS SLIPPER" [Smash => Nova(8.0), 1.5] [Bulldozer]
    "LAST ORDERS": "BAR STOOL" + "COLA CAP" [Behind => Gamble(20.0), 0.0] []
    "GHOST TRAM": "LAST TRAM" + "NIGHT TICKET" [Dash => Ghost(0.25), 0.5] [Drift]
    "SCRAPYARD DOG": "JUNKYARD DOG" + "CHOKE CHAIN" [Smash => Hook(4.0), 1.0] [Opportunist]
    "PAPERWORK": "RED TAPE" + "RUBBER STAMP" [Hit => Tax(10.0), 1.0; Guard => Tax(20.0), 1.0] []
};

/// The same as places in the tables. (A test sees to it that every name is one.)
static PAIRS: LazyLock<Vec<[Id; 2]>> = LazyLock::new(|| DUETS.iter().map(|d| d.parts.map(|n| named(n).unwrap_or_default())).collect());

/// The part of this name.
pub fn named(name: &str) -> Option<Id> {
    parts::all().find(|id| id.part().name == name)
}
pub fn pair(n: usize) -> [Id; 2] {
    PAIRS[n % PAIRS.len()]
}
/// Which duets sound in these parts.
pub fn sounding(parts: &[Id]) -> impl Iterator<Item = usize> + '_ {
    PAIRS.iter().enumerate().filter(|(_, p)| p[0] != p[1] && p.iter().all(|id| parts.contains(id))).map(|(n, _)| n)
}

// ---- Boons --------------------------------------------------------------------------------------------

/// Found on the way down. (On a card 0 is none, 1 the first of these.)
pub static BOONS: &[Extra] = extras! {
    "KEEN EDGE" Common [5, 0, 0, 0, 0] [] []
    "THICK PLATE" Common [0, 5, 0, 0, 0] [] []
    "LIGHT OIL" Common [0, 0, 5, 0, 0] [] []
    "LONG SPRING" Common [0, 0, 0, 6, 0] [] []
    "BALLAST" Common [1, 1, 0, 0, 5] [] []
    "SHARP TONGUE" Common [2, 0, 0, 0, 0] [Smash => Burn(2.0), 2.0] []
    "FIRST AID" Common [0, 1, 0, 0, 0] [Hurt => Mend(6.0), 1.5] []
    "WARM START" Common [0, 0, 0, 0, 0] [Launch => Charge(35.0), 0.0] []
    "WELCOME MAT" Common [0, 0, 0, 0, 0] [Launch => Mine(14.0), 0.0; Hurt => Mine(8.0), 4.0] []
    "GOOD LUNGS" Common [0, 0, 1, 0, 0] [Smash => Wind(15.0), 0.5] []
    "SPARE PLATES" Uncommon [0, 0, 0, 0, 0] [Launch => Shield(2.0), 0.0] []
    "STATIC" Uncommon [0, 0, 0, 0, 0] [Hit => Bolt(5.0), 2.0] []
    "FLOWER BED" Uncommon [0, 0, 0, 1, 0] [Every(5.0) => Bloom(5.0), 0.0] []
    "TIN CHOIR" Uncommon [0, 0, 0, 0, 0] [Combo => Toll(12.0), 1.0] []
    "FROST LINE" Uncommon [0, 0, 0, 0, 0] [Dash => Ice(3.0), 2.0; Dash => Chill(1.0), 2.0] []
    "GAMBLER" Uncommon [0, 0, 0, 0, 0] [Every(6.0) => Gamble(8.0), 0.0] []
    "RUST BELT" Uncommon [0, 0, 0, 0, 0] [Smash => Rust(5.0), 1.0] []
    "HOT WHEELS" Uncommon [1, 0, 1, 0, 0] [Dash => Fire(4.0), 1.5] []
    "BODYGUARD" Uncommon [0, 0, 0, 0, 0] [Every(9.0) => Decoy(4.0), 0.0] []
    "SECOND BREATH" Uncommon [0, 0, 0, 0, 0] [Low => Spin(25.0), 0.0] []
    "THORNY" Rare [0, 3, 0, 0, 0] [Guard => Nova(8.0), 1.5] [Thorns]
    "TWO LEFT FEET" Rare [0, 0, 2, 2, 0] [Hit => Leech(3.0), 1.0] [LeftSpin]
    "CONDUCTOR" Rare [0, 0, 0, 0, 0] [Every(4.0) => Bolt(9.0), 0.0] [Stormcaller]
    "PYROMANIAC" Rare [2, 0, 0, 0, 0] [Every(4.0) => Fire(5.0), 0.0] [Arsonist, FireEater]
    "GREEN FINGERS" Rare [0, 0, 0, 2, 0] [Every(7.0) => Turret(5.0), 0.0] [Gardener]
    "BATTERING RAM" Rare [3, 0, 0, 0, 3] [] [Bulldozer]
    "LOCK PICKS" Rare [2, 0, 1, 0, 0] [Smash => Rattle(6.0), 1.0] [Locksmith]
    "HAIR TRIGGER" Rare [0, 0, 2, 0, 0] [Dodge => Charge(25.0), 0.5] [QuickCharge]
    "HEADSMAN" Rare [3, 0, 0, 0, 0] [] [Executioner]
    "ENDLESS" Epic [0, 0, 0, 5, 0] [] [Perpetual, Evergreen]
    "GIANT STEPS" Epic [2, 2, 0, 0, 4] [Slam => Nova(16.0), 1.0] [Giant, HighJumper]
    "BLOOD MOON" Epic [3, 0, 0, 0, 0] [Smash => Leech(5.0), 0.8] [Vampire]
    "SWARM" Epic [0, 0, 0, 0, 0] [Launch => Shards(5.0), 0.0; Smash => Shards(2.0), 1.0] []
    "NINE LIVES" Epic [0, 0, 0, 0, 0] [Low => Ghost(2.0), 0.0] [Phoenix]
    "ENCORE" Epic [0, 0, 0, 0, 0] [Power => Spin(8.0), 0.0] [Encore, Overcharged]
    "STOPPED CLOCK" Legendary [0, 0, 2, 0, 0] [Every(8.0) => Stop(1.0), 0.0] [Metronome]
    "SINGULARITY" Legendary [2, 2, 0, 2, 0] [Every(6.0) => Well(1.5), 0.0; Every(6.0) => Nova(12.0), 0.0] []
    "CROWN OF STORMS" Legendary [3, 0, 3, 0, 0] [Smash => Storm(2.0), 1.5] [Stormcaller]
    "OLD KING" Legendary [4, 4, 0, 4, 4] [Launch => Shield(3.0), 0.0] [DeepRoots]
    "THE LAST WORD" Mythic [4, 0, 2, 4, 0] [Low => Spin(40.0), 0.0; Low => Might(100.0), 0.0; Low => Nova(25.0), 0.0] [Berserk, Phoenix]
};
/// So many can be carried at once.
pub const CARRIED: usize = 12;

pub fn boon(n: u8) -> Option<&'static Extra> {
    BOONS.get((n as usize).checked_sub(1)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn duets_are_of_two_parts_that_exist_and_fit_together() {
        let mut seen = HashSet::new();
        for d in DUETS {
            let ids = d.parts.map(|n| named(n).unwrap_or_else(|| panic!("no part is called {n}")));
            assert!(ids[0].slot() != ids[1].slot(), "{} can never sound", d.wakes.name);
            assert!(seen.insert(d.wakes.name) && !(d.wakes.rules.is_empty() && d.wakes.twists.is_empty()));
            assert_eq!(sounding(&ids).count(), 1);
        }
    }

    #[test]
    fn every_extra_does_something() {
        let mut names = HashSet::new();
        for e in STAMPS.iter().chain(BOONS) {
            assert!(!e.told().is_empty() && names.insert(e.name), "{}", e.name);
        }
    }
}
