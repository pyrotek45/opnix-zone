//! Every part there is, by slot. A part is kept in a player's save by its slot and its place in
//! the table: new ones go to the end of a table, and none is ever taken out.

use crate::rules::{Effect::*, Rare, Rule, Tribe, Trigger::*, Twist, Twist::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Slot {
    /// The face on top: a habit.
    Crest,
    /// What it strikes with.
    Blade,
    /// What gives it weight.
    Disc,
    /// What it stands on: how it moves.
    Tip,
    /// Its special.
    Core,
    /// What it is launched with.
    Cord,
}

pub const SLOTS: usize = 6;

impl Slot {
    pub const ALL: [Slot; SLOTS] = [Slot::Crest, Slot::Blade, Slot::Disc, Slot::Tip, Slot::Core, Slot::Cord];
    pub fn name(self) -> &'static str {
        ["CREST", "BLADE", "DISC", "TIP", "CORE", "CORD"][self as usize]
    }
    pub fn about(self) -> &'static str {
        ["THE FACE ON TOP: A HABIT", "WHAT IT STRIKES WITH", "WHAT GIVES IT WEIGHT", "WHAT IT STANDS ON: HOW IT MOVES", "ITS SPECIAL", "WHAT YOU LAUNCH IT WITH"][self as usize]
    }
}

pub const STATS: usize = 5;
pub const STAT_NAMES: [&str; STATS] = ["ATTACK", "GUARD", "SPEED", "STAMINA", "WEIGHT"];

#[derive(Debug)]
pub struct Part {
    pub name: &'static str,
    pub tribe: Tribe,
    pub rare: Rare,
    /// Attack, guard, speed, stamina, weight.
    pub stats: [i8; STATS],
    pub rules: &'static [Rule],
    pub twists: &'static [Twist],
}

macro_rules! parts {
    ($($name:literal $tribe:ident $rare:ident [$($s:expr),*] [$($on:expr => $then:expr, $wait:expr);*] [$($twist:expr),*])*) => {
        &[$(Part { name: $name, tribe: Tribe::$tribe, rare: Rare::$rare, stats: [$($s),*], rules: &[$(Rule { on: $on, then: $then, wait: $wait }),*], twists: &[$($twist),*] }),*]
    };
}

/// Which part: its slot, and its place in that slot's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct Id(pub u16);

const PER_SLOT: u16 = 1000;

impl Id {
    pub const fn new(slot: Slot, n: usize) -> Self {
        Self(slot as u16 * PER_SLOT + n as u16)
    }
    pub fn slot(self) -> Slot {
        Slot::ALL[(self.0 / PER_SLOT) as usize % SLOTS]
    }
    /// (An unknown one, from a newer save or a bad packet, is the first of its slot.)
    pub fn part(self) -> &'static Part {
        let table = table(self.slot());
        table.get((self.0 % PER_SLOT) as usize).unwrap_or(&table[0])
    }
    pub fn real(self) -> bool {
        self.0 / PER_SLOT < SLOTS as u16 && ((self.0 % PER_SLOT) as usize) < table(self.slot()).len()
    }
}

pub fn table(slot: Slot) -> &'static [Part] {
    match slot {
        Slot::Crest => CRESTS,
        Slot::Blade => BLADES,
        Slot::Disc => DISCS,
        Slot::Tip => TIPS,
        Slot::Core => CORES,
        Slot::Cord => CORDS,
    }
}

pub fn all() -> impl Iterator<Item = Id> {
    Slot::ALL.into_iter().flat_map(of_slot)
}
pub fn of_slot(slot: Slot) -> impl Iterator<Item = Id> {
    (0..table(slot).len()).map(move |n| Id::new(slot, n))
}
pub fn count() -> usize {
    Slot::ALL.into_iter().map(|s| table(s).len()).sum()
}

static CRESTS: &[Part] = parts! {
    "PLAIN BADGE" Stone Common [1, 1, 0, 1, 1] [] []
    "MATCHSTICK" Ember Common [2, 0, 1, 0, 0] [Smash => Burn(1.5), 3.0] []
    "ICE CUBE" Frost Common [0, 2, 0, 1, 0] [Guard => Chill(1.0), 3.0] []
    "PENNY SPARK" Volt Common [0, 0, 2, 1, 0] [Perfect => Charge(20.0), 0.0] []
    "PEBBLE" Stone Common [0, 1, 0, 0, 2] [Hurt => Mend(4.0), 2.0] []
    "PAPER FAN" Gale Common [0, 0, 3, 0, 0] [Dodge => Wind(15.0), 1.0] []
    "BLACK BUTTON" Void Common [1, 0, 0, 2, 0] [Hit => Leech(1.0), 2.0] []
    "LUCKY CLOVER" Gale Common [0, 1, 1, 1, 0] [Pickup => Spin(4.0), 0.0] []
    "HOT TEMPER" Ember Uncommon [3, -1, 2, 0, 0] [Hurt => Might(35.0), 1.5] []
    "SNOW OWL" Frost Uncommon [0, 2, 1, 2, 0] [Dodge => Chill(2.0), 2.0] []
    "DOORBELL" Volt Uncommon [1, 0, 1, 2, 0] [Parry => Bolt(8.0), 1.0] []
    "GARDEN GNOME" Stone Uncommon [0, 3, -1, 2, 2] [Every(9.0) => Shield(1.0), 0.0] []
    "WEATHER VANE" Gale Uncommon [1, 0, 3, 1, 0] [Rim => Haste(1.2), 1.0] []
    "POCKET MOTH" Void Uncommon [0, 1, 2, 2, 0] [Hurt => Ghost(0.4), 4.0] []
    "OLD COIN" Stone Uncommon [1, 1, 1, 1, 1] [Pickup => Charge(12.0), 0.0] [Greedy]
    "FIRECRACKER" Ember Uncommon [3, 0, 1, 0, 0] [Rim => Nova(7.0), 3.0] []
    "FROSTBITE" Frost Rare [2, 2, 0, 2, 0] [Smash => Chill(2.0), 2.0; Smash => Rattle(5.0), 2.0] []
    "THUNDERHEAD" Volt Rare [2, 0, 2, 2, 0] [Every(7.0) => Bolt(9.0), 0.0] []
    "STUBBORN MULE" Stone Rare [0, 4, -1, 2, 3] [Guard => Charge(8.0), 1.0; Low => Shield(2.0), 0.0] []
    "KITE" Gale Rare [1, 0, 4, 2, 0] [Dash => Wave(5.0), 2.5] []
    "PICKPOCKET" Void Rare [2, 0, 2, 3, 0] [Smash => Leech(5.0), 1.5] []
    "BLACKSMITH" Ember Rare [3, 1, 0, 0, 3] [Smash => Echo(6.0), 1.5] []
    "TWO FACES" Void Rare [1, 1, 2, 2, 0] [Every(10.0) => Decoy(4.0), 0.0] []
    "STATIC CAT" Volt Rare [1, 1, 3, 1, 0] [Dodge => Bolt(10.0), 1.0] []
    "MONK" Frost Rare [0, 3, 0, 4, 0] [Parry => Spin(5.0), 1.0] [WideParry]
    "HORNET NEST" Volt Epic [2, 1, 3, 2, 0] [Hurt => Shards(2.0), 4.0; Dash => Shards(1.0), 4.0] []
    "PHOENIX EGG" Ember Epic [2, 1, 1, 4, 0] [Low => Fire(8.0), 0.0] [Phoenix]
    "COLD SHOULDER" Frost Epic [0, 5, 0, 3, 2] [Guard => Ice(4.0), 4.0; Parry => Stun(0.6), 2.0] []
    "LANDSLIDE" Stone Epic [2, 3, 0, 1, 5] [Rim => Mine(14.0), 3.0; Slam => Mine(14.0), 2.0] []
    "WHIRLWIND" Gale Epic [2, 0, 5, 2, 0] [Dash => Haste(0.8), 0.8; Dodge => Wave(12.0), 1.5] []
    "DEBT COLLECTOR" Void Epic [2, 2, 1, 4, 0] [Low => Leech(20.0), 0.0; Hurt => Leech(3.0), 1.5] []
    "WAR DRUM" Ember Epic [4, 1, 2, 0, 2] [Hit => Might(8.0), 0.4] [SlowBurner]
    "JUDGE" Volt Legendary [3, 3, 2, 2, 1] [Parry => Bolt(16.0), 0.5; Parry => Stun(0.5), 0.5] [WideParry]
    "WINTER KING" Frost Legendary [1, 5, 1, 4, 1] [Every(6.0) => Nova(9.0), 0.0; Every(6.0) => Chill(2.0), 0.0] []
    "DRAGON EYE" Ember Legendary [5, 1, 2, 2, 1] [Smash => Fire(7.0), 1.5; Low => Might(120.0), 0.0] [FireEater]
    "MOUNTAIN HEART" Stone Legendary [1, 5, -1, 3, 5] [Launch => Shield(3.0), 0.0; Low => Shield(3.0), 0.0] [DeepRoots]
    "FOUR WINDS" Gale Legendary [2, 1, 6, 3, 0] [Every(4.0) => Wave(8.0), 0.0; Dodge => Charge(15.0), 1.0] [LightFeet]
    "EVENT HORIZON" Void Mythic [3, 3, 2, 5, 1] [Hurt => Well(1.2), 5.0; Smash => Leech(7.0), 1.0] [Vampire]
    "FIRST LIGHT" Volt Mythic [4, 2, 4, 4, 0] [Perfect => Storm(6.0), 0.0; Power => Storm(4.0), 0.0] [Overcharged]
    "LAST LAUGH" Ember Mythic [5, 2, 3, 3, 1] [Low => Nova(24.0), 0.0; Low => Spin(22.0), 0.0] [Phoenix, Berserk]
    // Of the town below, and what came up with it.
    "DAISY CHAIN" Bloom Common [0, 1, 0, 2, 0] [Calm => Bloom(3.0), 4.0] []
    "BUMBLEBEE" Bloom Common [1, 0, 2, 0, 0] [Pickup => Haste(1.5), 0.0] []
    "ACORN" Bloom Common [0, 1, 0, 1, 1] [Hurt => Mend(3.0), 1.5] []
    "FLYTRAP" Bloom Uncommon [2, 1, 0, 1, 0] [Guard => Hook(4.0), 3.0] []
    "MOON FLOWER" Bloom Uncommon [0, 1, 1, 3, 0] [Low => Bloom(12.0), 0.0] []
    "SCARECROW" Bloom Uncommon [0, 3, 0, 1, 1] [Every(11.0) => Decoy(4.0), 0.0] []
    "IVY LEAGUE" Bloom Rare [1, 3, 0, 3, 0] [Calm => Hedge(4.0), 5.0] []
    "POLLEN COUNT" Bloom Rare [1, 1, 2, 2, 0] [Hit => Tax(8.0), 1.0] []
    "BEETLE BACK" Bloom Rare [2, 4, 0, 1, 1] [Plate => Bloom(6.0), 1.0; Launch => Shield(1.0), 0.0] []
    "QUEEN BEE" Bloom Epic [2, 1, 3, 2, 0] [Every(6.0) => Shards(2.0), 0.0; Smash => Bloom(4.0), 2.0] []
    "STRANGLER FIG" Bloom Epic [2, 3, 0, 3, 1] [Smash => Rust(5.0), 1.5; Guard => Rust(3.0), 1.5] []
    "FAIRY RING" Bloom Epic [0, 2, 2, 5, 0] [Every(7.0) => Bloom(7.0), 0.0] [Gardener]
    "THE LAST TREE" Bloom Legendary [1, 4, 0, 5, 3] [Every(9.0) => Bloom(9.0), 0.0; Low => Hedge(8.0), 0.0] [Evergreen]
    "MOTHER MANTIS" Bloom Legendary [5, 1, 4, 2, 0] [Dodge => Might(70.0), 0.5; Smash => Leech(5.0), 1.0] [Executioner]
    "EDEN" Bloom Mythic [3, 4, 2, 6, 1] [Calm => Turret(6.0), 3.0; Every(6.0) => Bloom(9.0), 0.0] [Gardener, Evergreen]
    "ALARM CLOCK" Chime Common [1, 0, 1, 1, 0] [Launch => Haste(2.0), 0.0] []
    "CUCKOO" Chime Common [1, 1, 1, 0, 0] [Every(12.0) => Might(40.0), 0.0] []
    "BUS STOP" Chime Common [0, 2, 0, 1, 0] [Calm => Charge(10.0), 3.0] []
    "TUNING FORK" Chime Uncommon [2, 0, 1, 1, 0] [Combo => Charge(12.0), 1.0] []
    "CHURCH MOUSE" Chime Uncommon [0, 1, 3, 1, 0] [Dodge => Spin(3.0), 1.0] []
    "KITCHEN TIMER" Chime Uncommon [2, 1, 0, 2, 0] [Every(10.0) => Nova(9.0), 0.0] []
    "HOURGLASS" Chime Rare [0, 2, 1, 4, 0] [Low => Rewind, 0.0] []
    "SNARE" Chime Rare [3, 0, 2, 1, 0] [Combo => Stun(0.5), 3.0] []
    "NIGHT WATCHMAN" Chime Rare [1, 4, 0, 2, 1] [Parry => Toll(9.0), 1.0] []
    "THE MAESTRO" Chime Epic [3, 1, 3, 2, 0] [Combo => Toll(12.0), 1.0; Combo => Haste(2.0), 1.0] [Metronome]
    "DEJA VU" Chime Epic [1, 2, 2, 4, 0] [Hurt => Rewind, 8.0; Parry => Charge(15.0), 1.0] []
    "BELFRY BAT" Chime Epic [2, 1, 5, 1, 0] [Slam => Toll(11.0), 1.0] [HighJumper]
    "TWELFTH STROKE" Chime Legendary [3, 3, 2, 3, 1] [Every(12.0) => Stop(1.6), 0.0; Every(12.0) => Might(120.0), 0.0] [Metronome]
    "WHITE GLOVE" Chime Legendary [3, 1, 4, 4, 0] [Full => Toll(14.0), 3.0; Combo => Charge(20.0), 1.0] [QuickCharge]
    "THE FIRST SECOND" Chime Mythic [4, 3, 5, 4, 0] [Launch => Stop(2.0), 0.0; Hurt => Stop(0.6), 6.0] [Metronome, WideParry]
    "CANDLE END" Ember Common [1, 0, 0, 2, 0] [Low => Fire(4.0), 0.0] []
    "BOILING KETTLE" Ember Rare [3, 1, 0, 2, 0] [Full => Nova(10.0), 4.0] []
    "RINGMASTER" Ember Legendary [4, 2, 3, 2, 0] [Every(5.0) => Fire(7.0), 0.0; Rim => Might(50.0), 1.0] [Arsonist]
    "MITTENS" Frost Uncommon [0, 3, 0, 2, 0] [Plate => Chill(3.0), 1.0; Launch => Shield(1.0), 0.0] []
    "SNOW GLOBE" Frost Epic [1, 4, 1, 3, 0] [Calm => Shield(1.0), 4.0; Plate => Ice(5.0), 1.0] []
    "AVALANCHE DOG" Frost Rare [2, 2, 2, 1, 1] [Slam => Chill(3.0), 1.0; Slam => Rattle(6.0), 1.0] []
    "ANTENNA" Volt Uncommon [1, 0, 2, 2, 0] [Full => Bolt(12.0), 4.0] []
    "PIGGY BANK" Volt Rare [1, 2, 0, 3, 1] [Pickup => Charge(20.0), 0.0; Plate => Charge(15.0), 1.0] [Greedy]
    "BALL LIGHTNING" Volt Epic [3, 0, 4, 1, 0] [Combo => Storm(3.0), 1.0] [Stormcaller]
    "DOOR KNOCKER" Stone Common [1, 1, 0, 0, 2] [Slam => Stun(0.2), 2.0] []
    "BULL HORN" Stone Rare [4, 1, 1, 0, 2] [Smash => Tax(12.0), 1.5] [Bulldozer]
    "STONE LION" Stone Legendary [3, 5, 0, 2, 4] [Parry => Nova(16.0), 1.0; Launch => Heavy(4.0), 0.0] [Thorns]
    "WEATHER HOUSE" Gale Rare [1, 1, 3, 2, 0] [Every(8.0) => Gamble(7.0), 0.0] []
    "SKYLARK" Gale Uncommon [0, 0, 3, 2, 0] [Dodge => Charge(10.0), 1.0] []
    "PETREL" Gale Epic [2, 0, 5, 3, 0] [Dodge => Tax(25.0), 1.0; Dodge => Haste(1.5), 1.0] []
    "NIGHT TICKET" Void Uncommon [1, 1, 2, 1, 0] [Dash => Ghost(0.15), 1.0] []
    "JUNKYARD DOG" Void Rare [3, 1, 2, 1, 0] [Smash => Drain(8.0), 1.0] []
    "RED TAPE" Void Epic [1, 4, 0, 4, 1] [Hit => Tax(12.0), 0.8; Guard => Drain(10.0), 1.0] []
};

static BLADES: &[Part] = parts! {
    "BOTTLE CAP" Stone Common [2, 1, 0, 1, 1] [] []
    "KITCHEN KNIFE" Ember Common [4, 0, 1, -1, 0] [] []
    "BUTTER DISH" Frost Common [0, 4, 0, 1, 0] [] []
    "PAPER PLANE" Gale Common [1, 0, 4, 0, -1] [] []
    "HUBCAP" Stone Common [1, 2, 0, 0, 2] [Rim => Might(15.0), 2.0] []
    "TIN STAR" Volt Common [3, 0, 1, 1, 0] [Smash => Charge(4.0), 1.0] []
    "OLD RECORD" Void Common [0, 1, 0, 4, 0] [] []
    "BISCUIT CUTTER" Ember Common [3, 1, 0, 0, 1] [Smash => Rattle(4.0), 1.5] []
    "HACKSAW" Ember Uncommon [4, 0, 1, 1, 0] [Hit => Burn(1.0), 2.5] []
    "SNOWPLOUGH" Frost Uncommon [2, 3, 0, 0, 2] [Smash => Chill(1.5), 2.0] []
    "TESLA FORK" Volt Uncommon [3, 0, 2, 1, 0] [Smash => Bolt(5.0), 2.5] []
    "DUSTBIN LID" Stone Uncommon [0, 5, -1, 1, 2] [] [Thorns]
    "BOOMERANG" Gale Uncommon [3, 0, 3, 0, 0] [Smash => Wind(12.0), 1.0] []
    "MIRROR SHARD" Void Uncommon [2, 0, 1, 3, 0] [] [LeftSpin]
    "TWIN AXE" Ember Uncommon [5, -1, 1, 0, 1] [Smash => Echo(4.0), 2.0] []
    "SUNFLOWER" Volt Uncommon [1, 1, 1, 4, 0] [Every(8.0) => Spin(3.0), 0.0] []
    "RAZOR CRESCENT" Gale Rare [4, 0, 4, 0, 0] [Dash => Wave(6.0), 2.0] []
    "GLACIER RAM" Frost Rare [3, 3, -1, 1, 3] [Smash => Stun(0.35), 2.5] []
    "SCORPION" Ember Rare [4, 0, 2, 2, 0] [Smash => Burn(3.0), 1.5] [Piercing]
    "PORCUPINE" Stone Rare [1, 5, 0, 1, 2] [Guard => Shards(1.0), 1.5] [Thorns]
    "LIGHTNING ROD" Volt Rare [3, 1, 2, 2, 0] [Hurt => Bolt(8.0), 1.5] []
    "UNDERTOW" Void Rare [2, 1, 1, 4, 0] [Hit => Leech(2.0), 0.8] [LeftSpin]
    "UPPERCUT" Gale Rare [4, 0, 3, 1, 0] [Smash => Stun(0.25), 1.5; Slam => Might(40.0), 1.0] [HighJumper]
    "WRECKING BALL" Stone Rare [4, 1, -1, 0, 5] [Rim => Might(30.0), 1.0] [Giant]
    "DEVILS WHEEL" Ember Epic [6, -1, 3, 1, 0] [Smash => Fire(6.0), 1.5; Dash => Fire(3.0), 1.5] []
    "ICEBREAKER" Frost Epic [4, 3, 0, 1, 3] [Smash => Rattle(9.0), 1.0; Smash => Ice(3.0), 2.5] [Piercing]
    "STORM CROWN" Volt Epic [4, 1, 3, 2, 0] [Smash => Bolt(9.0), 1.2; Slam => Storm(3.0), 3.0] []
    "TORTOISE" Stone Epic [0, 7, -1, 3, 3] [Guard => Mend(5.0), 1.0; Guard => Nova(7.0), 2.0] [Thorns]
    "HUMMINGBIRD" Gale Epic [4, 0, 6, 1, -1] [Smash => Haste(1.0), 1.0; Dodge => Might(50.0), 0.8] [Tiny, LightFeet]
    "LAMPREY" Void Epic [3, 1, 2, 5, 0] [Hit => Leech(3.0), 0.6] [LeftSpin, Vampire]
    "GUILLOTINE" Ember Epic [6, 0, 1, 0, 3] [Slam => Rattle(18.0), 1.0; Slam => Echo(12.0), 1.0] [HighJumper]
    "SAWMILL" Stone Epic [5, 1, 2, 1, 2] [Rim => Saw(10.0), 2.5] [RimRider]
    "SUN EATER" Ember Legendary [7, 0, 3, 2, 1] [Smash => Burn(4.0), 1.0; Smash => Nova(8.0), 2.0] [FireEater]
    "AURORA" Frost Legendary [3, 5, 3, 3, 0] [Smash => Ice(5.0), 1.5; Dash => Haste(0.6), 0.6] [IceBorn]
    "HEAVENS NAIL" Volt Legendary [6, 0, 4, 2, 1] [Smash => Bolt(14.0), 1.0; Smash => Charge(8.0), 0.8] [Piercing]
    "CONTINENT" Stone Legendary [4, 5, -1, 2, 7] [Smash => Nova(12.0), 1.5; Hurt => Heavy(1.5), 3.0] [Giant]
    "HURRICANE EYE" Gale Legendary [5, 1, 6, 2, 0] [Dash => Wave(11.0), 1.2; Rim => Wave(11.0), 1.2] [RimRider]
    "NOTHING AT ALL" Void Mythic [5, 3, 4, 6, 0] [Hit => Leech(4.0), 0.5; Smash => Ghost(0.5), 1.5] [LeftSpin, Vampire]
    "WORLD SPLITTER" Ember Mythic [9, 0, 3, 1, 4] [Smash => Echo(12.0), 1.0; Smash => Rattle(12.0), 1.0] [Glass, Piercing]
    "THOUSAND SWORDS" Volt Mythic [7, 2, 5, 2, 1] [Smash => Shards(2.0), 1.0; Power => Shards(6.0), 0.0] [LightFeet]
    // Of the town below, and what came up with it.
    "BUTTER KNIFE" Bloom Common [2, 1, 0, 1, 0] [] []
    "WATERING CAN" Bloom Common [1, 1, 0, 2, 0] [] []
    "PRUNING SHEARS" Bloom Common [3, 0, 1, 0, 0] [] []
    "BRAMBLE" Bloom Uncommon [2, 3, 0, 1, 0] [Guard => Rattle(4.0), 1.5] []
    "TULIP" Bloom Uncommon [2, 0, 2, 2, 0] [Smash => Bloom(2.5), 2.0] []
    "GARDEN RAKE" Bloom Uncommon [4, 0, 0, 1, 1] [Hurt => Stun(0.25), 4.0] []
    "HONEY POT" Bloom Rare [2, 3, 0, 3, 1] [Hit => Tax(9.0), 1.0; Smash => Chill(1.5), 2.0] []
    "NETTLE" Bloom Rare [4, 1, 2, 1, 0] [Smash => Rust(4.0), 1.5] []
    "LAWN MOWER" Bloom Rare [4, 1, 2, 0, 2] [Smash => Saw(7.0), 4.0] []
    "VENUS CLAW" Bloom Epic [5, 1, 2, 2, 0] [Smash => Hook(5.0), 1.5; Smash => Leech(3.0), 1.5] []
    "WILD ROSE" Bloom Epic [3, 4, 1, 3, 0] [Guard => Bloom(4.0), 2.0; Parry => Rust(6.0), 1.0] [Thorns]
    "SPORE CLOUD" Bloom Epic [3, 1, 3, 3, 0] [Dash => Mine(8.0), 2.0; Smash => Turret(4.0), 4.0] []
    "SCYTHE OF SEASONS" Bloom Legendary [7, 1, 3, 2, 1] [Smash => Bloom(6.0), 1.5; Smash => Leech(4.0), 1.0] [Executioner]
    "THE HEDGE KNIGHT" Bloom Legendary [4, 6, 0, 4, 2] [Guard => Hedge(4.0), 3.0; Parry => Might(80.0), 1.0] [Evergreen]
    "GARDEN BITES BACK" Bloom Mythic [7, 4, 2, 5, 1] [Smash => Turret(6.0), 2.5; Hurt => Bloom(6.0), 1.5] [Thorns, Gardener]
    "TEASPOON" Chime Common [1, 1, 1, 1, 0] [] []
    "TIN DRUM" Chime Common [2, 2, 0, 0, 1] [] []
    "SECOND HAND" Chime Common [2, 0, 2, 1, 0] [] []
    "DINNER GONG" Chime Uncommon [2, 2, 0, 1, 2] [Slam => Toll(7.0), 2.0] []
    "METRO LINE" Chime Uncommon [3, 0, 3, 0, 0] [Combo => Haste(2.0), 1.0] []
    "PENDULUM" Chime Uncommon [3, 1, 1, 1, 1] [Every(6.0) => Might(30.0), 0.0] []
    "MUSIC BOX" Chime Rare [2, 2, 1, 3, 0] [Combo => Spin(6.0), 1.0] [Metronome]
    "CYMBAL" Chime Rare [4, 1, 2, 1, 0] [Smash => Toll(6.0), 2.0] []
    "MINUTE MAN" Chime Rare [3, 2, 2, 2, 0] [Smash => Drain(6.0), 1.0] []
    "ECHO CHAMBER" Chime Epic [4, 2, 1, 3, 0] [Smash => Echo(9.0), 1.0; Combo => Echo(14.0), 1.0] []
    "SPLIT SECOND" Chime Epic [4, 1, 5, 1, 0] [Parry => Stop(1.0), 2.0; Dodge => Stop(0.5), 3.0] []
    "BIG BELL" Chime Epic [3, 4, -1, 2, 4] [Hurt => Toll(8.0), 2.5; Slam => Toll(14.0), 1.0] []
    "THE HOUR HAND" Chime Legendary [6, 2, 2, 4, 2] [Every(6.0) => Might(90.0), 0.0; Smash => Rattle(8.0), 1.0] [Metronome]
    "RUSH HOUR" Chime Legendary [5, 1, 6, 2, 0] [Combo => Rush(3.0), 3.0; Smash => Wind(15.0), 0.5] [QuickCharge]
    "TWO TO MIDNIGHT" Chime Mythic [7, 3, 4, 4, 1] [Combo => Stop(1.0), 2.0; Low => Stop(2.0), 0.0] [Metronome, Executioner]
    "TOAST" Ember Common [2, 0, 0, 1, 1] [] []
    "CHILLI" Ember Rare [5, 0, 2, 0, 0] [Smash => Burn(3.0), 1.5; Combo => Nova(10.0), 1.0] []
    "DRAGONS TOOTH" Ember Epic [6, 1, 2, 1, 0] [Combo => Fire(9.0), 1.0; Smash => Burn(3.0), 2.0] [Arsonist]
    "BUTTERFINGERS" Frost Common [1, 2, 1, 1, 0] [] []
    "ICE PICK" Frost Rare [5, 1, 1, 1, 0] [Smash => Rattle(6.0), 1.2] [Locksmith]
    "POLAR NIGHT" Frost Legendary [4, 5, 1, 4, 1] [Smash => Stop(0.5), 4.0; Smash => Chill(3.0), 1.0] [Opportunist]
    "JUMPER CABLE" Volt Uncommon [3, 0, 2, 1, 0] [Smash => Drain(5.0), 1.0] []
    "BREAKER BAR" Volt Rare [4, 1, 1, 1, 2] [Combo => Bolt(14.0), 1.0] []
    "STORM FRONT" Volt Legendary [5, 1, 5, 2, 0] [Smash => Bolt(9.0), 1.0; Combo => Storm(3.0), 1.5] [Stormcaller]
    "BAR STOOL" Stone Uncommon [3, 2, -1, 0, 3] [Behind => Might(60.0), 0.0] []
    "BUILDERS BALL" Stone Epic [6, 1, -1, 0, 6] [Smash => Nova(8.0), 1.5] [Bulldozer]
    "DOORSTOP" Stone Common [1, 2, 0, 0, 2] [] []
    "COMES BACK" Gale Uncommon [2, 0, 4, 0, 0] [Dodge => Wave(7.0), 1.5] []
    "HANG GLIDER" Gale Rare [2, 1, 4, 2, -1] [Slam => Haste(2.0), 1.0; Slam => Wave(9.0), 1.0] [HighJumper]
    "SEVEN LEAGUES" Gale Legendary [4, 1, 7, 2, 0] [Dash => Wave(7.0), 1.0; Combo => Nova(12.0), 1.0] [LightFeet]
    "STAPLER" Void Common [2, 1, 1, 0, 0] [] []
    "RUBBER STAMP" Void Uncommon [2, 2, 1, 1, 0] [Smash => Tax(10.0), 1.0] []
    "FINE PRINT" Void Epic [3, 3, 2, 3, 0] [Smash => Drain(10.0), 1.0; Hurt => Drain(6.0), 1.0] [LeftSpin]
};

static DISCS: &[Part] = parts! {
    "WASHER" Stone Common [0, 1, 0, 1, 2] [] []
    "BRASS PLATE" Stone Common [0, 1, -1, 1, 4] [] []
    "ALUMINIUM RING" Gale Common [0, 0, 3, 1, -1] [] []
    "STOVE RING" Ember Common [2, 0, 0, 1, 1] [Launch => Might(30.0), 0.0] []
    "HOCKEY PUCK" Frost Common [0, 1, 2, 1, 1] [] [Drift]
    "COPPER COIL" Volt Common [0, 0, 1, 2, 1] [Hurt => Charge(4.0), 1.0] []
    "CAMERA LENS" Void Common [0, 1, 0, 3, 0] [] []
    "BICYCLE WHEEL" Gale Uncommon [0, 0, 3, 3, -1] [] []
    "MANHOLE COVER" Stone Uncommon [1, 2, -2, 0, 6] [] []
    "HOT PLATE" Ember Uncommon [2, 1, 0, 1, 1] [Every(10.0) => Fire(4.0), 0.0] []
    "ICE RINK" Frost Uncommon [0, 1, 2, 3, 0] [Launch => Ice(6.0), 0.0] [IceBorn]
    "DYNAMO" Volt Uncommon [0, 0, 2, 2, 1] [Every(5.0) => Charge(5.0), 0.0] []
    "MOON" Void Uncommon [0, 2, 0, 4, 0] [Low => Spin(8.0), 0.0] []
    "GYROSCOPE" Gale Uncommon [0, 3, 1, 2, 1] [Hurt => Mend(5.0), 1.5] []
    "ANVIL" Stone Rare [2, 3, -2, 0, 7] [Slam => Might(40.0), 1.0; Slam => Stun(0.4), 2.0] []
    "FURNACE" Ember Rare [3, 1, 0, 2, 2] [Hurt => Fire(5.0), 2.5] [SlowBurner]
    "PERMAFROST" Frost Rare [0, 3, 0, 3, 2] [Every(8.0) => Ice(4.0), 0.0] []
    "FLYWHEEL" Volt Rare [0, 1, 1, 5, 2] [] [Perpetual]
    "SATELLITE" Void Rare [1, 2, 1, 4, 0] [Every(6.0) => Shards(1.0), 0.0] []
    "PROPELLER" Gale Rare [1, 0, 5, 2, 0] [Rim => Wind(20.0), 1.0] [RimRider]
    "LODESTONE" Volt Rare [2, 1, 1, 2, 3] [Smash => Mend(4.0), 1.0] [Magnet]
    "MAGMA CHAMBER" Ember Epic [4, 2, 0, 2, 3] [Low => Nova(18.0), 0.0; Every(7.0) => Mine(12.0), 0.0] [FireEater]
    "GLASS WINTER" Frost Epic [0, 5, 0, 5, 1] [Hurt => Shield(1.0), 6.0; Hurt => Chill(1.5), 2.0] []
    "PARTICLE RING" Volt Epic [2, 0, 4, 4, 1] [Dash => Charge(5.0), 0.4] [Overcharged]
    "FORTRESS" Stone Epic [0, 7, -2, 2, 6] [Launch => Shield(2.0), 0.0; Guard => Heavy(1.0), 2.0] [DeepRoots, Patient]
    "JET TURBINE" Gale Epic [3, 0, 6, 1, 1] [Dash => Wave(8.0), 1.5; Launch => Haste(4.0), 0.0] []
    "ECLIPSE" Void Epic [1, 3, 1, 6, 0] [Low => Ghost(1.5), 0.0; Low => Spin(12.0), 0.0] [Perpetual]
    "HEART OF A STAR" Ember Legendary [5, 2, 2, 3, 3] [Every(6.0) => Nova(11.0), 0.0; Hurt => Burn(3.0), 1.5] [SlowBurner]
    "ABSOLUTE ZERO" Frost Legendary [1, 6, 0, 5, 2] [Every(7.0) => Stun(0.5), 0.0; Guard => Chill(2.5), 1.0] [Patient]
    "THE CONTINENTS" Stone Legendary [2, 5, -2, 3, 9] [Rim => Nova(12.0), 2.0; Hurt => Might(40.0), 1.0] [DeepRoots]
    "MACHINE GOD" Volt Legendary [3, 3, 3, 4, 3] [Pickup => Storm(3.0), 0.0; Every(4.0) => Charge(8.0), 0.0] [Greedy]
    "SLIPSTREAM" Gale Legendary [2, 1, 7, 4, 0] [Dodge => Spin(6.0), 0.8; Dash => Ghost(0.18), 1.0] [LightFeet]
    "BLACK SUN" Void Mythic [4, 4, 2, 7, 2] [Every(9.0) => Well(2.0), 0.0; Hit => Leech(3.0), 0.8] [Magnet, Perpetual]
    "TIME ITSELF" Gale Mythic [3, 4, 5, 7, 1] [Low => Rewind, 0.0; Parry => Haste(2.0), 1.0] [Perpetual]
    // Of the town below, and what came up with it.
    "FLOWER POT" Bloom Common [0, 2, 0, 1, 2] [] []
    "WALNUT" Bloom Common [1, 1, 0, 1, 2] [] []
    "LILY PAD" Bloom Common [0, 1, 2, 2, -1] [] []
    "PUMPKIN" Bloom Uncommon [1, 2, -1, 2, 4] [Low => Big(5.0), 0.0] []
    "BIRD NEST" Bloom Uncommon [0, 2, 1, 3, 1] [Pickup => Shield(1.0), 1.0] []
    "COMPOST" Bloom Uncommon [0, 2, 0, 3, 3] [Hurt => Bloom(3.0), 3.0] []
    "GREENHOUSE GLASS" Bloom Rare [1, 1, 1, 5, 0] [Every(8.0) => Bloom(5.0), 0.0] []
    "CARNIVORE" Bloom Rare [3, 2, 0, 2, 2] [Hit => Rust(1.5), 1.5; Hit => Leech(1.5), 1.5] []
    "BAMBOO" Bloom Rare [1, 3, 2, 2, 1] [Calm => Mend(12.0), 3.0] [Sapling]
    "THOUSAND RINGS" Bloom Epic [1, 4, 0, 4, 4] [Hurt => Mend(5.0), 1.0] [Sapling]
    "BEEHIVE" Bloom Epic [2, 2, 1, 3, 2] [Hurt => Shards(2.0), 2.0; Launch => Shards(2.0), 0.0] []
    "POND LIFE" Bloom Epic [1, 3, 2, 5, 1] [Calm => Spin(7.0), 3.0; Calm => Charge(8.0), 3.0] []
    "HANGING GARDENS" Bloom Legendary [2, 4, 1, 7, 2] [Every(6.0) => Bloom(6.0), 0.0; Low => Bloom(15.0), 0.0] [Gardener]
    "MAN EATER" Bloom Legendary [5, 3, 1, 3, 3] [Every(7.0) => Hook(8.0), 0.0; Hit => Leech(2.5), 1.0] [Vampire]
    "WORLD ROOT" Bloom Mythic [3, 6, 1, 7, 5] [Calm => Bloom(10.0), 3.0; Guard => Hedge(4.0), 3.0] [Sapling, Evergreen]
    "BRASS WASHER" Chime Common [0, 1, 0, 2, 1] [] []
    "BICYCLE BELL" Chime Common [0, 0, 2, 2, 0] [] []
    "POCKET WATCH" Chime Common [1, 1, 1, 1, 1] [] []
    "BELL METAL" Chime Uncommon [1, 3, -1, 1, 4] [Plate => Toll(9.0), 1.0; Launch => Shield(1.0), 0.0] []
    "ESCAPEMENT" Chime Uncommon [1, 0, 2, 3, 0] [Combo => Wind(25.0), 1.0] []
    "METRONOME" Chime Uncommon [2, 1, 1, 2, 1] [] [Metronome]
    "GRANDFATHER" Chime Rare [1, 4, -1, 3, 4] [Every(10.0) => Toll(11.0), 0.0] []
    "MAINSPRING" Chime Rare [1, 1, 2, 4, 1] [Full => Spin(9.0), 4.0] [QuickCharge]
    "BONGO" Chime Rare [3, 1, 3, 1, 1] [Hit => Charge(4.0), 0.4] []
    "ASTROLABE" Chime Epic [2, 3, 2, 4, 1] [Every(8.0) => Gamble(12.0), 0.0] [Overcharged]
    "CARILLON" Chime Epic [3, 2, 1, 3, 3] [Combo => Toll(10.0), 0.8; Parry => Toll(10.0), 0.8] []
    "SLEEPING DOG" Chime Epic [0, 5, -1, 5, 3] [Calm => Might(60.0), 3.0; Calm => Shield(1.0), 5.0] []
    "PERPETUAL CALENDAR" Chime Legendary [2, 3, 2, 8, 1] [Every(12.0) => Rewind, 0.0] [Perpetual]
    "DOOMSDAY CLOCK" Chime Legendary [5, 2, 2, 4, 3] [Low => Stop(2.0), 0.0; Low => Toll(25.0), 0.0] [SlowBurner]
    "CLOCKWORK MOON" Chime Mythic [4, 5, 4, 6, 3] [Every(8.0) => Stop(1.0), 0.0; Combo => Spin(9.0), 0.8] [Metronome, Perpetual]
    "HOTPLATE" Ember Uncommon [2, 1, 0, 1, 2] [Guard => Burn(2.0), 1.5] []
    "BLAST DOOR" Ember Rare [2, 4, -2, 1, 5] [Plate => Nova(13.0), 1.0; Launch => Shield(2.0), 0.0] []
    "REACTOR" Ember Legendary [5, 2, 2, 4, 2] [Full => Nova(16.0), 3.0; Full => Haste(3.0), 3.0] [QuickCharge]
    "CURLING STONE" Frost Uncommon [1, 2, 1, 1, 3] [Dash => Ice(2.0), 2.0] [Drift]
    "SNOWDRIFT" Frost Rare [0, 4, 0, 3, 2] [Calm => Ice(5.0), 4.0; Calm => Shield(1.0), 6.0] []
    "DEEP FREEZE" Frost Epic [1, 6, 0, 3, 3] [Hurt => Chill(3.0), 1.5; Plate => Stun(0.6), 2.0] []
    "COLA CAP" Volt Common [1, 0, 2, 1, 0] [] []
    "DYNAMO HUM" Volt Rare [2, 1, 3, 2, 1] [Dash => Charge(5.0), 0.6] [Stormcaller]
    "FARADAY CAGE" Volt Epic [1, 5, 1, 3, 2] [Hurt => Bolt(9.0), 1.5; Plate => Storm(2.0), 1.0] []
    "SOAPSTONE" Stone Uncommon [0, 3, 1, 1, 3] [Guard => Wind(12.0), 1.0] []
    "PAVING SLAB" Stone Rare [2, 4, -2, 0, 7] [Slam => Rattle(10.0), 1.0] [DeepRoots]
    "TECTONIC" Stone Mythic [5, 5, -1, 3, 8] [Slam => Nova(20.0), 1.0; Smash => Nova(9.0), 1.5] [Bulldozer, DeepRoots]
    "PROPELLER HAT" Gale Common [0, 0, 3, 1, 0] [] []
    "KITE STRING" Gale Rare [1, 0, 4, 3, 0] [Calm => Haste(3.0), 3.0] []
    "EYE OF THE STORM" Gale Epic [2, 2, 4, 3, 1] [Calm => Nova(14.0), 3.0] []
    "HOLLOW LOG" Void Common [0, 1, 1, 2, 0] [] []
    "LEDGER" Void Uncommon [1, 2, 0, 3, 1] [Hit => Drain(3.0), 1.0] []
    "PROMISSORY NOTE" Void Legendary [3, 3, 2, 5, 1] [Behind => Leech(20.0), 0.0; Smash => Leech(5.0), 1.0] [LeftSpin]
};

static TIPS: &[Part] = parts! {
    "PENCIL" Stone Common [0, 1, 1, 2, 0] [] []
    "RUBBER FOOT" Ember Common [1, 0, 3, -1, 0] [] [Rubber]
    "MARBLE" Frost Common [0, 2, 0, 2, 0] [] []
    "NEEDLE" Void Common [0, 0, 0, 4, 0] [] []
    "FLAT NAIL" Volt Common [2, 0, 3, -1, 0] [] []
    "SPRING" Gale Common [0, 0, 2, 1, 0] [Slam => Wind(15.0), 0.5] []
    "WOODEN PEG" Stone Common [0, 2, 0, 1, 1] [] []
    "SKATE" Frost Common [0, 0, 3, 1, 0] [] [Drift]
    "HOT WHEEL" Ember Uncommon [2, 0, 3, 0, 0] [Dash => Fire(2.0), 2.0] [Rubber]
    "ICE TONGS" Frost Uncommon [1, 1, 1, 3, 0] [] [IceBorn]
    "BALL BEARING" Stone Uncommon [0, 3, 1, 2, 0] [Hurt => Wind(10.0), 1.0] []
    "GAS PEDAL" Volt Uncommon [2, 0, 4, 0, 0] [Dash => Haste(0.5), 1.0] []
    "FEATHER" Gale Uncommon [0, 0, 4, 2, -1] [Dodge => Spin(3.0), 1.0] []
    "HOLLOW POINT" Void Uncommon [1, 0, 1, 4, 0] [Slam => Leech(6.0), 1.0] []
    "TREE STUMP" Stone Uncommon [0, 4, -2, 2, 2] [] [DeepRoots]
    "POGO" Gale Uncommon [2, 0, 3, 1, 0] [Slam => Haste(1.0), 1.0] [HighJumper]
    "BURNOUT" Ember Rare [3, 0, 5, -1, 0] [Dash => Fire(4.0), 1.2] [Rubber]
    "COMPASS" Volt Rare [2, 1, 3, 2, 0] [Dash => Charge(3.0), 0.5] [Magnet]
    "POLISHED STONE" Frost Rare [1, 2, 2, 1, 3] [Rim => Might(25.0), 1.0] [Drift]
    "SPIDER LEGS" Void Rare [1, 2, 3, 2, 0] [Every(8.0) => Mine(9.0), 0.0] []
    "WALL CLIMBER" Gale Rare [2, 0, 5, 1, 0] [Rim => Charge(6.0), 0.8] [RimRider]
    "STALAGMITE" Stone Rare [0, 4, -1, 3, 3] [Guard => Rattle(6.0), 1.0] [Patient]
    "HAIR TRIGGER" Volt Rare [3, 0, 4, 1, 0] [] [LightFeet]
    "TIPTOE" Void Rare [0, 1, 3, 4, 0] [Dodge => Ghost(0.5), 1.5] [Tiny]
    "COMET TAIL" Ember Epic [3, 0, 6, 1, 0] [Dash => Fire(6.0), 0.8] [LightFeet, FireEater]
    "SNOWSHOE" Frost Epic [1, 4, 2, 4, 0] [Every(5.0) => Ice(5.0), 0.0; Guard => Spin(2.0), 1.0] [IceBorn]
    "PISTON" Volt Epic [4, 1, 4, 0, 2] [Slam => Bolt(12.0), 1.0; Smash => Wind(20.0), 0.8] [HighJumper]
    "BEDROCK" Stone Epic [1, 6, -2, 3, 4] [Hurt => Heavy(1.0), 2.5; Slam => Nova(12.0), 1.5] [DeepRoots]
    "ZEPHYR" Gale Epic [1, 1, 7, 2, 0] [Dodge => Haste(1.5), 0.8; Dash => Wind(8.0), 0.5] [Drift]
    "SHADOW FOOT" Void Epic [2, 1, 4, 4, 0] [Dash => Ghost(0.2), 1.2; Dodge => Blink, 3.0] []
    "VOLCANO VENT" Ember Legendary [5, 1, 5, 1, 1] [Slam => Fire(10.0), 1.0; Slam => Nova(12.0), 1.5] [HighJumper, FireEater]
    "GLASS SLIPPER" Frost Legendary [4, 0, 5, 5, -1] [Perfect => Ghost(3.0), 0.0; Dodge => Might(60.0), 0.6] [Glass]
    "RAILGUN" Volt Legendary [5, 1, 6, 1, 1] [Dash => Bolt(7.0), 1.5; Smash => Haste(1.0), 0.8] [LightFeet]
    "ROOTS OF THE WORLD" Stone Legendary [1, 7, -2, 5, 4] [Every(5.0) => Mend(8.0), 0.0; Every(8.0) => Shield(1.0), 0.0] [DeepRoots, Patient]
    "CYCLONE FOOT" Gale Legendary [3, 1, 7, 3, 0] [Rim => Haste(1.5), 0.8; Rim => Wave(10.0), 1.0] [RimRider, LightFeet]
    "ONE POINT" Void Mythic [2, 3, 3, 9, 0] [Every(3.0) => Spin(2.5), 0.0; Hurt => Ghost(0.6), 3.0] [Perpetual, Tiny]
    "SEVEN LEAGUE" Gale Mythic [5, 2, 9, 2, 0] [Smash => Blink, 1.5; Dash => Haste(0.5), 0.4] [LightFeet, Drift]
    // Of the town below, and what came up with it.
    "RADISH" Bloom Common [0, 1, 1, 1, 0] [] [Tiny]
    "CORK" Bloom Common [0, 1, 1, 2, -1] [Slam => Wind(20.0), 1.0] []
    "MUDDY BOOT" Bloom Common [1, 2, 0, 0, 1] [] [Rubber]
    "SEED DRILL" Bloom Uncommon [1, 0, 1, 3, 0] [Every(9.0) => Bloom(4.0), 0.0] []
    "GRASSHOPPER" Bloom Uncommon [2, 0, 3, 0, 0] [Slam => Bloom(4.0), 1.0] [HighJumper]
    "SNAIL FOOT" Bloom Uncommon [0, 4, -1, 3, 0] [Hurt => Mend(6.0), 1.5] []
    "TAPROOT" Bloom Rare [1, 4, 0, 3, 2] [Guard => Bloom(3.0), 2.5] [DeepRoots]
    "FIREFLY JAR" Bloom Rare [1, 1, 3, 2, 0] [Dodge => Turret(3.0), 4.0] []
    "VINE SWING" Bloom Rare [2, 1, 4, 1, 0] [Rim => Hook(6.0), 2.0] [RimRider]
    "CENTIPEDE" Bloom Epic [3, 1, 4, 2, 0] [Dash => Bloom(2.5), 1.0] [LightFeet]
    "MANGROVE" Bloom Epic [1, 5, 0, 4, 2] [Calm => Hedge(4.0), 4.0; Calm => Mend(15.0), 3.0] [DeepRoots]
    "MOLE CLAWS" Bloom Epic [3, 2, 2, 3, 0] [Slam => Leap(12.0), 3.0; Guard => Ghost(0.4), 3.0] []
    "SPRING ITSELF" Bloom Legendary [3, 2, 4, 6, 0] [Every(5.0) => Bloom(6.0), 0.0; Pickup => Bloom(6.0), 0.5] [Gardener]
    "STAMPEDE" Bloom Legendary [5, 1, 6, 2, 1] [Combo => Rush(2.0), 2.0; Dash => Haste(0.6), 0.6] [Bulldozer]
    "FIRST FOOTPRINTS" Bloom Mythic [4, 3, 5, 6, 0] [Dash => Bloom(4.0), 1.0; Every(6.0) => Turret(5.0), 0.0] [LightFeet, Gardener]
    "SOFT SHOE" Chime Common [0, 0, 2, 2, 0] [Dodge => Charge(5.0), 1.0] []
    "PEDAL" Chime Common [1, 0, 2, 1, 0] [Dash => Wind(5.0), 0.5] []
    "PEG LEG" Chime Common [1, 1, 0, 2, 1] [Slam => Rattle(3.0), 1.0] []
    "TAP SHOE" Chime Uncommon [1, 0, 3, 1, 0] [Combo => Wind(30.0), 1.0] []
    "WIND UP KEY" Chime Uncommon [1, 1, 1, 3, 0] [Every(10.0) => Spin(5.0), 0.0] []
    "METRE STICK" Chime Uncommon [2, 2, 1, 1, 0] [Parry => Wave(9.0), 1.0] []
    "WALTZ" Chime Rare [2, 1, 4, 2, 0] [Every(3.0) => Haste(0.8), 0.0] []
    "SKIPPED BEAT" Chime Rare [2, 0, 4, 1, 0] [Hurt => Blink, 4.0] [Metronome]
    "DOUBLE BASS" Chime Rare [2, 3, 0, 3, 2] [Hit => Toll(4.0), 2.5] []
    "BALLET SLIPPER" Chime Epic [2, 1, 5, 4, -1] [Dodge => Stop(0.4), 3.0; Dodge => Charge(12.0), 1.0] []
    "TICK TOCK" Chime Epic [4, 2, 3, 2, 0] [Every(4.0) => Might(35.0), 0.0] [Metronome]
    "TURNSTILE" Chime Epic [2, 4, 2, 3, 1] [Rim => Stop(0.4), 4.0; Guard => Charge(8.0), 1.0] [RimRider]
    "TIME AND A HALF" Chime Legendary [4, 2, 6, 3, 0] [Combo => Haste(4.0), 1.0; Combo => Stop(0.7), 2.0] [QuickCharge]
    "THE LONG NOTE" Chime Legendary [2, 4, 2, 7, 0] [Calm => Toll(12.0), 3.0; Calm => Spin(8.0), 3.0] [Perpetual]
    "LAST DANCE" Chime Mythic [5, 2, 6, 5, 0] [Low => Stop(2.0), 0.0; Low => Spin(20.0), 0.0; Combo => Charge(20.0), 1.0] [Metronome, LightFeet]
    "EMBER HEEL" Ember Uncommon [2, 0, 3, 0, 0] [Slam => Fire(5.0), 1.0] []
    "COAL WALKER" Ember Rare [3, 1, 2, 2, 0] [Dash => Fire(3.0), 1.5] [FireEater]
    "AFTERBURNER" Ember Epic [4, 0, 6, 0, 0] [Dash => Fire(4.0), 1.2; Full => Rush(2.0), 4.0] [Arsonist]
    "ICE HOCKEY" Frost Rare [3, 1, 4, 0, 0] [Rim => Might(40.0), 1.0; Rim => Ice(3.0), 2.0] [Drift]
    "GLACIAL PACE" Frost Epic [1, 6, -1, 5, 2] [Guard => Stun(0.3), 3.0; Calm => Mend(20.0), 3.0] [Patient]
    "FROST HEAVE" Frost Uncommon [1, 3, 0, 2, 1] [Slam => Ice(4.0), 1.5] []
    "THIRD RAIL" Volt Uncommon [2, 0, 3, 1, 0] [Rim => Bolt(6.0), 1.5] []
    "ROLLER COASTER" Volt Rare [2, 0, 5, 1, 0] [Rim => Charge(12.0), 1.0] [RimRider]
    "SHORT CIRCUIT" Volt Epic [4, 1, 4, 2, 0] [Dash => Bolt(5.0), 1.0; Hurt => Blink, 5.0] []
    "CATS EYE" Stone Common [0, 1, 0, 2, 1] [Guard => Wind(4.0), 1.0] []
    "STILTS" Stone Rare [2, 3, 1, 1, 1] [Slam => Shield(1.0), 2.0] [HighJumper]
    "TANK TRACK" Stone Epic [3, 5, 1, 1, 4] [Guard => Might(30.0), 1.0] [Rubber, DeepRoots]
    "DANDELION" Gale Uncommon [0, 0, 4, 2, -1] [Hurt => Wave(5.0), 2.0] []
    "HOP SCOTCH" Gale Rare [1, 1, 4, 2, 0] [Slam => Wave(9.0), 1.0; Slam => Charge(8.0), 1.0] [HighJumper]
    "SEVENTH HEAVEN" Gale Mythic [4, 2, 8, 4, -1] [Slam => Leap(18.0), 2.0; Dodge => Nova(12.0), 1.0] [HighJumper, LightFeet]
    "SQUEAKY WHEEL" Void Common [1, 0, 2, 1, 0] [Hit => Tax(3.0), 1.0] []
    "LAST TRAM" Void Rare [2, 1, 4, 2, 0] [Every(9.0) => Ghost(0.8), 0.0] []
    "TRAPDOOR" Void Legendary [3, 3, 4, 4, 0] [Hurt => Swap, 5.0; Dash => Ghost(0.2), 0.6] [Opportunist]
};

static CORES: &[Part] = parts! {
    "SECOND BREATH" Stone Common [0, 1, 0, 1, 0] [Power => Spin(14.0), 0.0] []
    "SHOVE" Gale Common [1, 0, 1, 0, 0] [Power => Nova(12.0), 0.0] []
    "HEADLONG" Ember Common [2, 0, 0, 0, 0] [Power => Rush(1.0), 0.0; Power => Might(60.0), 0.0] []
    "SHELTER" Stone Common [0, 2, 0, 0, 0] [Power => Shield(2.0), 0.0] []
    "SPARK PLUG" Volt Common [1, 0, 1, 0, 0] [Power => Bolt(18.0), 0.0] []
    "COLD SNAP" Frost Common [0, 1, 0, 1, 0] [Power => Chill(3.5), 0.0; Power => Nova(7.0), 0.0] []
    "SMOKE BOMB" Void Common [0, 0, 1, 1, 0] [Power => Ghost(1.6), 0.0] []
    "HOPSCOTCH" Gale Common [1, 0, 1, 0, 0] [Power => Leap(17.0), 0.0] []
    "CAMPFIRE" Ember Uncommon [2, 1, 0, 0, 0] [Power => Fire(9.0), 0.0; Power => Spin(8.0), 0.0] []
    "SNOWBALL" Frost Uncommon [1, 1, 1, 0, 0] [Power => Wave(18.0), 0.0; Power => Chill(2.0), 0.0] []
    "TRIPLE A" Volt Uncommon [1, 0, 2, 0, 0] [Power => Storm(3.0), 0.0] []
    "QUICKSAND" Stone Uncommon [0, 1, 0, 1, 1] [Power => Well(2.2), 0.0] []
    "SLINGSHOT" Gale Uncommon [1, 0, 2, 0, 0] [Power => Haste(4.0), 0.0; Power => Rush(1.0), 0.0] []
    "UNDERSTUDY" Void Uncommon [0, 1, 1, 1, 0] [Power => Decoy(7.0), 0.0; Power => Ghost(0.6), 0.0] []
    "TOOLBOX" Volt Uncommon [0, 1, 0, 2, 0] [Power => Mend(50.0), 0.0; Power => Shield(1.0), 0.0] []
    "GROWTH SPURT" Stone Uncommon [1, 1, 0, 0, 1] [Power => Big(6.0), 0.0] []
    "METEOR" Ember Rare [3, 0, 1, 0, 1] [Power => Leap(22.0), 0.0; Power => Fire(9.0), 0.0] []
    "WHITEOUT" Frost Rare [0, 3, 0, 2, 0] [Power => Nova(12.0), 0.0; Power => Ice(8.0), 0.0; Power => Chill(3.0), 0.0] []
    "THUNDERCLAP" Volt Rare [2, 1, 1, 1, 0] [Power => Nova(14.0), 0.0; Power => Stun(0.9), 0.0] []
    "AVALANCHE" Stone Rare [1, 1, 0, 0, 3] [Power => Heavy(5.0), 0.0; Power => Rush(2.0), 0.0] []
    "SCISSORS" Gale Rare [2, 0, 3, 0, 0] [Power => Blink, 0.0; Power => Might(90.0), 0.0; Power => Rush(1.0), 0.0] []
    "BLOOD BANK" Void Rare [1, 1, 0, 3, 0] [Power => Leech(18.0), 0.0] []
    "MINEFIELD" Ember Rare [2, 1, 1, 0, 1] [Power => Mine(16.0), 0.0; Power => Saw(12.0), 0.0; Power => Wave(10.0), 0.0] []
    "BUZZSAW" Stone Rare [2, 0, 1, 1, 1] [Power => Saw(18.0), 0.0; Power => Shards(3.0), 0.0] []
    "TRADING PLACES" Void Rare [1, 1, 2, 1, 0] [Power => Swap, 0.0; Power => Stun(0.7), 0.0; Power => Mine(16.0), 0.0] []
    "DRAGONS BREATH" Ember Epic [4, 0, 2, 1, 0] [Power => Rush(3.0), 0.0; Power => Burn(5.0), 0.0] []
    "ICE AGE" Frost Epic [0, 4, 0, 4, 0] [Power => Stun(1.4), 0.0; Power => Ice(12.0), 0.0; Power => Shield(1.0), 0.0] []
    "WRATH" Volt Epic [3, 0, 3, 1, 0] [Power => Storm(7.0), 0.0] []
    "TITAN" Stone Epic [2, 3, 0, 1, 2] [Power => Big(8.0), 0.0; Power => Heavy(8.0), 0.0; Power => Nova(12.0), 0.0] []
    "HALL OF MIRRORS" Void Epic [1, 1, 3, 3, 0] [Power => Decoy(8.0), 0.0; Power => Decoy(8.0), 0.0; Power => Blink, 0.0; Power => Might(60.0), 0.0] []
    "TAILWIND" Gale Epic [2, 0, 5, 1, 0] [Power => Haste(7.0), 0.0; Power => Wind(100.0), 0.0; Power => Wave(16.0), 0.0] []
    "UNDO" Void Epic [1, 2, 1, 4, 0] [Power => Rewind, 0.0; Power => Nova(14.0), 0.0] []
    "SUPERNOVA" Ember Legendary [5, 1, 1, 2, 1] [Power => Nova(30.0), 0.0; Power => Fire(10.0), 0.0; Power => Burn(4.0), 0.0] []
    "HEAT DEATH" Frost Legendary [1, 4, 1, 5, 0] [Power => Stun(1.8), 0.0; Power => Leech(16.0), 0.0; Power => Chill(5.0), 0.0] []
    "HAMMER OF THE SKY" Volt Legendary [4, 1, 3, 1, 1] [Power => Leap(28.0), 0.0; Power => Storm(6.0), 0.0] []
    "BLADE DANCE" Gale Legendary [4, 0, 5, 1, 0] [Power => Rush(5.0), 0.0; Power => Shards(3.0), 0.0] []
    "WORLD TURTLE" Stone Legendary [1, 6, 0, 3, 3] [Power => Shield(4.0), 0.0; Power => Anchor(8.0), 0.0; Power => Mend(60.0), 0.0] []
    "SINGULARITY" Void Mythic [3, 3, 2, 5, 0] [Power => Well(3.5), 0.0; Power => Leech(14.0), 0.0; Power => Echo(26.0), 0.0] []
    "RAGNAROK" Ember Mythic [6, 1, 3, 1, 2] [Power => Leap(26.0), 0.0; Power => Nova(20.0), 0.0; Power => Storm(5.0), 0.0; Power => Fire(12.0), 0.0] []
    "GOD OF SMALL THINGS" Gale Mythic [3, 3, 5, 3, 0] [Power => Shards(6.0), 0.0; Power => Decoy(8.0), 0.0; Power => Ghost(1.5), 0.0; Power => Spin(16.0), 0.0] []
    // Of the town below, and what came up with it.
    "FLOWER POWER" Bloom Common [0, 1, 0, 1, 0] [Power => Bloom(14.0), 0.0] []
    "FERTILISER" Bloom Common [1, 0, 0, 1, 0] [Power => Big(4.0), 0.0; Power => Spin(5.0), 0.0] []
    "SWAT" Bloom Common [2, 0, 0, 0, 0] [Power => Hook(12.0), 0.0] []
    "PEA SHOOTER" Bloom Uncommon [2, 0, 0, 1, 0] [Power => Turret(6.0), 0.0] []
    "HEDGE MAZE" Bloom Uncommon [0, 2, 0, 1, 0] [Power => Hedge(8.0), 0.0; Power => Shield(1.0), 0.0] []
    "WEED KILLER" Bloom Uncommon [2, 0, 1, 0, 0] [Power => Rust(8.0), 0.0; Power => Wave(10.0), 0.0] []
    "SWARM SEASON" Bloom Rare [2, 0, 2, 1, 0] [Power => Shards(5.0), 0.0; Power => Rust(5.0), 0.0] []
    "PICNIC" Bloom Rare [0, 2, 0, 4, 0] [Power => Bloom(9.0), 0.0; Power => Spin(9.0), 0.0; Power => Decoy(4.0), 0.0] []
    "CARNIVAL OF PLANTS" Bloom Rare [2, 1, 1, 1, 0] [Power => Turret(4.0), 0.0; Power => Hook(10.0), 0.0] []
    "HARVEST FESTIVAL" Bloom Epic [3, 1, 1, 3, 0] [Power => Leech(12.0), 0.0; Power => Bloom(12.0), 0.0] [Gardener]
    "JUNGLE LAW" Bloom Epic [4, 1, 2, 1, 0] [Power => Rush(3.0), 0.0; Power => Rust(8.0), 0.0] [Executioner]
    "SLEEPING BEAUTY" Bloom Epic [0, 4, 0, 4, 0] [Power => Hedge(6.0), 0.0; Power => Mend(60.0), 0.0; Power => Spin(12.0), 0.0] []
    "THE GARDENER RETURNS" Bloom Legendary [2, 3, 1, 5, 0] [Power => Turret(7.0), 0.0; Power => Bloom(16.0), 0.0; Power => Hedge(6.0), 0.0] [Gardener]
    "SWALLOWED WHOLE" Bloom Legendary [5, 2, 1, 3, 1] [Power => Hook(16.0), 0.0; Power => Stun(1.2), 0.0; Power => Leech(14.0), 0.0] []
    "PRIMEVAL" Bloom Mythic [4, 4, 2, 6, 1] [Power => Big(8.0), 0.0; Power => Turret(8.0), 0.0; Power => Bloom(20.0), 0.0; Power => Rust(8.0), 0.0] [Sapling]
    "SNOOZE" Chime Common [0, 1, 0, 1, 0] [Power => Stop(0.9), 0.0] []
    "DING DONG" Chime Common [1, 0, 0, 1, 0] [Power => Toll(13.0), 0.0] []
    "OVERTIME" Chime Common [0, 0, 1, 1, 0] [Power => Spin(7.0), 0.0; Power => Wind(60.0), 0.0] []
    "FREEZE FRAME" Chime Uncommon [1, 1, 1, 0, 0] [Power => Stop(1.3), 0.0; Power => Charge(15.0), 0.0] []
    "DRUM ROLL" Chime Uncommon [2, 0, 1, 0, 0] [Power => Rush(2.0), 0.0; Power => Might(30.0), 0.0] []
    "LAST BELL" Chime Uncommon [1, 1, 0, 1, 1] [Power => Toll(16.0), 0.0; Power => Tax(40.0), 0.0] []
    "REMIX" Chime Rare [2, 1, 1, 2, 0] [Power => Rewind, 0.0; Power => Toll(12.0), 0.0] []
    "ONE MAN BAND" Chime Rare [2, 1, 2, 1, 0] [Power => Gamble(12.0), 0.0; Power => Gamble(12.0), 0.0] []
    "DAYLIGHT SAVING" Chime Rare [1, 2, 1, 2, 0] [Power => Stop(1.2), 0.0; Power => Haste(4.0), 0.0] []
    "GRAND FINALE" Chime Epic [4, 1, 2, 1, 0] [Power => Toll(18.0), 0.0; Power => Storm(3.0), 0.0] [Encore]
    "STOP THE PRESS" Chime Epic [2, 3, 1, 3, 0] [Power => Stop(2.0), 0.0; Power => Drain(60.0), 0.0] []
    "CALL AND RESPONSE" Chime Epic [3, 1, 3, 1, 0] [Power => Wave(16.0), 0.0; Power => Echo(16.0), 0.0] [Encore]
    "ETERNITY AND A DAY" Chime Legendary [2, 3, 2, 6, 0] [Power => Rewind, 0.0; Power => Stop(2.0), 0.0; Power => Mend(50.0), 0.0] [Perpetual]
    "THE BIG TOLL" Chime Legendary [5, 3, 0, 3, 2] [Power => Toll(30.0), 0.0; Power => Tax(80.0), 0.0; Power => Nova(12.0), 0.0] []
    "LATE ON A TUESDAY" Chime Mythic [5, 3, 4, 4, 0] [Power => Stop(2.6), 0.0; Power => Might(120.0), 0.0; Power => Rush(3.0), 0.0] [Encore, Metronome]
    "BIRTHDAY CAKE" Ember Uncommon [1, 0, 0, 2, 0] [Power => Fire(9.0), 0.0; Power => Gamble(8.0), 0.0] []
    "FLASHOVER" Ember Rare [4, 0, 1, 0, 0] [Power => Burn(6.0), 0.0; Power => Rust(5.0), 0.0] [Arsonist]
    "HELL OF A PARTY" Ember Legendary [6, 0, 3, 2, 0] [Power => Fire(12.0), 0.0; Power => Nova(18.0), 0.0; Power => Rush(2.0), 0.0] [Arsonist]
    "BRAIN FREEZE" Frost Common [1, 1, 0, 0, 0] [Power => Chill(4.0), 0.0; Power => Tax(20.0), 0.0] []
    "SNOWED IN" Frost Rare [0, 3, 0, 2, 0] [Power => Ice(10.0), 0.0; Power => Hedge(6.0), 0.0; Power => Shield(1.0), 0.0] []
    "THE LAST DEGREE" Frost Mythic [4, 6, 1, 5, 1] [Power => Stop(2.0), 0.0; Power => Rattle(25.0), 0.0; Power => Ice(12.0), 0.0] [Opportunist]
    "DEFIBRILLATOR" Volt Uncommon [1, 0, 1, 1, 0] [Power => Bolt(12.0), 0.0; Power => Spin(6.0), 0.0] []
    "POWER CUT" Volt Rare [2, 1, 2, 1, 0] [Power => Drain(100.0), 0.0; Power => Tax(50.0), 0.0; Power => Bolt(10.0), 0.0] []
    "NATIONAL GRID" Volt Legendary [4, 1, 4, 3, 0] [Power => Storm(9.0), 0.0; Power => Charge(20.0), 0.0] [Stormcaller]
    "SPEED BUMP" Stone Common [0, 1, 0, 0, 2] [Power => Hedge(5.0), 0.0; Power => Heavy(3.0), 0.0] []
    "DEMOLITION" Stone Rare [3, 1, 0, 0, 3] [Power => Leap(20.0), 0.0; Power => Heavy(3.0), 0.0] [Bulldozer]
    "CONTINENTAL DRIFT" Stone Legendary [3, 5, 0, 2, 5] [Power => Hook(14.0), 0.0; Power => Nova(22.0), 0.0; Power => Shield(2.0), 0.0] []
    "PAPER STORM" Gale Uncommon [1, 0, 3, 0, 0] [Power => Wave(9.0), 0.0; Power => Haste(3.0), 0.0] []
    "TUMBLE DRYER" Gale Rare [2, 1, 3, 1, 0] [Power => Well(1.5), 0.0; Power => Wave(14.0), 0.0] []
    "JET STREAM" Gale Epic [3, 0, 6, 1, 0] [Power => Rush(4.0), 0.0; Power => Haste(4.0), 0.0] []
    "LOST PROPERTY" Void Common [0, 0, 1, 1, 0] [Power => Drain(30.0), 0.0; Power => Leech(5.0), 0.0] []
    "HOSTILE TAKEOVER" Void Epic [3, 2, 2, 3, 0] [Power => Swap, 0.0; Power => Drain(50.0), 0.0; Power => Leech(12.0), 0.0] []
    "FORECLOSURE" Void Legendary [4, 3, 1, 4, 1] [Power => Well(2.5), 0.0; Power => Tax(100.0), 0.0; Power => Leech(16.0), 0.0] [Executioner]
};

static CORDS: &[Part] = parts! {
    "SHOELACE" Stone Common [0, 1, 0, 1, 0] [] []
    "WASHING LINE" Gale Common [0, 0, 2, 0, 0] [] []
    "FUSE" Ember Common [2, 0, 0, 0, 0] [Perfect => Might(40.0), 0.0] []
    "FISHING LINE" Frost Common [0, 1, 1, 1, 0] [Perfect => Spin(5.0), 0.0] []
    "PHONE CABLE" Volt Common [0, 0, 1, 1, 0] [Launch => Charge(10.0), 0.0] []
    "BLACK RIBBON" Void Common [1, 0, 0, 1, 0] [Perfect => Ghost(1.0), 0.0] []
    "TOW ROPE" Stone Common [0, 1, 0, 0, 2] [Perfect => Shield(1.0), 0.0] []
    "WHIP" Ember Uncommon [2, 0, 1, 0, 0] [Launch => Rush(1.0), 0.0] []
    "ICICLE CHAIN" Frost Uncommon [0, 2, 0, 1, 0] [Launch => Chill(2.5), 0.0] []
    "JUMPER CABLES" Volt Uncommon [1, 0, 1, 1, 0] [Perfect => Bolt(12.0), 0.0] []
    "ANCHOR CHAIN" Stone Uncommon [0, 2, -1, 0, 3] [Launch => Anchor(8.0), 0.0] []
    "PARACHUTE CORD" Gale Uncommon [0, 0, 3, 1, 0] [Launch => Haste(3.0), 0.0] []
    "PUPPET STRINGS" Void Uncommon [0, 1, 1, 2, 0] [Launch => Decoy(6.0), 0.0] []
    "BOWSTRING" Gale Rare [2, 0, 3, 0, 0] [Perfect => Leap(12.0), 0.0; Perfect => Haste(2.0), 0.0] []
    "DETONATOR" Ember Rare [3, 0, 1, 0, 1] [Perfect => Nova(14.0), 0.0; Launch => Mine(12.0), 0.0] []
    "DRY ICE" Frost Rare [0, 3, 0, 2, 0] [Launch => Ice(9.0), 0.0; Perfect => Stun(0.6), 0.0] []
    "HIGH VOLTAGE" Volt Rare [1, 0, 2, 2, 0] [Perfect => Charge(45.0), 0.0] []
    "DRAWBRIDGE" Stone Rare [0, 3, 0, 0, 3] [Launch => Shield(1.0), 0.0; Perfect => Shield(1.0), 0.0] []
    "UMBILICAL" Void Rare [0, 1, 1, 4, 0] [Perfect => Spin(12.0), 0.0] []
    "GUNPOWDER TRAIL" Ember Epic [3, 1, 2, 0, 1] [Launch => Fire(7.0), 0.0; Perfect => Burn(5.0), 0.0; Perfect => Might(60.0), 0.0] []
    "AURORA LINE" Frost Epic [1, 3, 1, 3, 0] [Launch => Shield(1.0), 0.0; Perfect => Chill(5.0), 0.0; Perfect => Spin(8.0), 0.0] []
    "OVERHEAD LINE" Volt Epic [2, 0, 3, 2, 0] [Perfect => Storm(4.0), 0.0; Launch => Charge(15.0), 0.0] []
    "SUSPENSION BRIDGE" Stone Epic [0, 4, 0, 1, 4] [Launch => Heavy(6.0), 0.0; Perfect => Anchor(20.0), 0.0] []
    "FAST LANE" Gale Epic [2, 0, 5, 0, 0] [Launch => Haste(6.0), 0.0; Perfect => Wave(16.0), 0.0] []
    "RED THREAD" Void Epic [1, 2, 1, 4, 0] [Launch => Leech(6.0), 0.0; Perfect => Leech(8.0), 0.0] []
    "DRAGONS SINEW" Ember Legendary [5, 1, 2, 1, 1] [Perfect => Rush(3.0), 0.0; Perfect => Might(80.0), 0.0] []
    "FROZEN RIVER" Frost Legendary [1, 4, 2, 4, 0] [Launch => Stun(0.8), 0.0; Perfect => Ice(15.0), 0.0] []
    "LADDER TO THE SUN" Volt Legendary [3, 1, 3, 3, 0] [Perfect => Charge(100.0), 0.0] []
    "THE LONGEST ROPE" Gale Legendary [2, 2, 4, 4, 0] [Launch => Wind(50.0), 0.0; Perfect => Spin(15.0), 0.0; Perfect => Haste(5.0), 0.0] []
    "THREAD OF FATE" Void Mythic [4, 3, 3, 5, 0] [Launch => Decoy(8.0), 0.0; Perfect => Charge(60.0), 0.0; Perfect => Well(2.0), 0.0] []
    "BIG BANG" Ember Mythic [6, 2, 3, 2, 2] [Launch => Nova(16.0), 0.0; Perfect => Nova(20.0), 0.0; Perfect => Storm(4.0), 0.0] []
    // Of the town below, and what came up with it.
    "GREEN TWINE" Bloom Common [0, 0, 0, 2, 0] [Launch => Bloom(4.0), 0.0] []
    "WILLOW SWITCH" Bloom Common [1, 0, 1, 0, 0] [Perfect => Haste(2.0), 0.0] []
    "BEAN STALK" Bloom Common [0, 1, 0, 1, 0] [Perfect => Big(3.0), 0.0] []
    "GARDEN HOSE" Bloom Uncommon [0, 1, 1, 1, 0] [Launch => Tax(20.0), 0.0] []
    "SWEET PEA" Bloom Uncommon [1, 0, 0, 3, 0] [Perfect => Bloom(10.0), 0.0] []
    "THORN WHIP" Bloom Uncommon [3, 0, 0, 0, 0] [Launch => Rust(4.0), 0.0] []
    "CLIMBING ROSE" Bloom Rare [1, 2, 0, 2, 0] [Launch => Hedge(5.0), 0.0; Perfect => Bloom(8.0), 0.0] []
    "SILK WORM" Bloom Rare [1, 1, 3, 1, 0] [Perfect => Hook(8.0), 0.0; Launch => Chill(2.0), 0.0] []
    "GRAPE VINE" Bloom Rare [1, 1, 0, 4, 0] [Behind => Bloom(14.0), 0.0] []
    "LIANA" Bloom Epic [2, 1, 4, 2, 0] [Launch => Turret(4.0), 0.0; Perfect => Might(60.0), 0.0] []
    "ROOT CANAL" Bloom Epic [3, 2, 1, 2, 0] [Launch => Rust(7.0), 0.0; Perfect => Rattle(15.0), 0.0] [Locksmith]
    "DAWN CHORUS" Bloom Epic [1, 2, 2, 4, 0] [Launch => Bloom(6.0), 0.0; Behind => Charge(40.0), 0.0; Perfect => Shards(3.0), 0.0] []
    "JACKS BEANSTALK" Bloom Legendary [3, 3, 1, 4, 2] [Launch => Big(8.0), 0.0; Perfect => Bloom(14.0), 0.0] [Sapling]
    "THE GREEN LANE" Bloom Legendary [2, 2, 5, 4, 0] [Launch => Turret(6.0), 0.0; Perfect => Turret(6.0), 0.0] [Gardener]
    "LIFELINE" Bloom Mythic [3, 4, 3, 6, 0] [Launch => Bloom(12.0), 0.0; Launch => Shield(2.0), 0.0; Perfect => Turret(8.0), 0.0] [Evergreen]
    "ELASTIC BAND" Chime Common [1, 0, 1, 0, 0] [Launch => Wind(20.0), 0.0] []
    "SHOP DOOR BELL" Chime Common [0, 1, 0, 1, 0] [Launch => Toll(5.0), 0.0] []
    "SCHOOL BELL ROPE" Chime Common [1, 1, 0, 0, 0] [Perfect => Toll(8.0), 0.0] []
    "WATCH CHAIN" Chime Uncommon [1, 1, 1, 1, 0] [Perfect => Stop(0.8), 0.0] []
    "DRUMSTICK" Chime Uncommon [3, 0, 1, 0, 0] [Launch => Might(30.0), 0.0] []
    "STARTING PISTOL" Chime Uncommon [1, 0, 3, 0, 0] [Launch => Rush(1.0), 0.0] []
    "CELLO STRING" Chime Rare [1, 2, 1, 2, 0] [Launch => Toll(8.0), 0.0; Perfect => Charge(30.0), 0.0] []
    "STOPWATCH" Chime Rare [2, 1, 3, 0, 0] [Perfect => Stop(1.1), 0.0; Perfect => Haste(2.5), 0.0] []
    "CHOKE CHAIN" Chime Rare [3, 1, 1, 1, 0] [Launch => Hook(5.0), 0.0; Perfect => Stun(0.6), 0.0] []
    "BATON" Chime Epic [3, 1, 3, 2, 0] [Perfect => Storm(3.0), 0.0; Launch => Charge(20.0), 0.0] [QuickCharge]
    "SNOOZE BUTTON" Chime Epic [1, 3, 1, 4, 0] [Launch => Stop(1.0), 0.0; Behind => Stop(1.5), 0.0] []
    "BELL ROPE" Chime Epic [3, 2, 0, 2, 2] [Launch => Toll(12.0), 0.0; Perfect => Toll(16.0), 0.0] []
    "HARP OF HOURS" Chime Legendary [3, 2, 4, 4, 0] [Launch => Stop(1.2), 0.0; Perfect => Charge(60.0), 0.0] [Overcharged]
    "FOUR FOUR TIME" Chime Legendary [5, 1, 4, 2, 0] [Perfect => Rush(3.0), 0.0; Launch => Might(50.0), 0.0] [Metronome]
    "THREAD OF THE FATES" Chime Mythic [4, 4, 4, 4, 0] [Launch => Stop(1.8), 0.0; Perfect => Might(150.0), 0.0; Behind => Spin(20.0), 0.0] [Encore]
    "SHOELACE ON FIRE" Ember Common [1, 0, 1, 0, 0] [Perfect => Fire(5.0), 0.0] []
    "SAUSAGE STRING" Ember Uncommon [1, 0, 0, 2, 1] [Launch => Gamble(8.0), 0.0] []
    "POWDER TRAIL" Ember Epic [5, 0, 2, 1, 0] [Launch => Fire(7.0), 0.0; Perfect => Nova(18.0), 0.0] [Arsonist]
    "SCARF" Frost Common [0, 1, 0, 1, 0] [Launch => Mend(5.0), 0.0; Perfect => Shield(1.0), 0.0] []
    "SLEDGE ROPE" Frost Rare [1, 3, 0, 1, 2] [Launch => Hook(4.0), 0.0; Launch => Heavy(3.0), 0.0] []
    "NORTHERN LINE" Frost Mythic [3, 6, 3, 5, 0] [Launch => Chill(6.0), 0.0; Perfect => Stop(1.5), 0.0; Perfect => Shield(3.0), 0.0] [IceBorn]
    "EXTENSION LEAD" Volt Uncommon [1, 0, 1, 2, 0] [Launch => Charge(18.0), 0.0] []
    "FUSE WIRE" Volt Rare [2, 0, 3, 1, 0] [Launch => Bolt(8.0), 0.0; Behind => Storm(3.0), 0.0] []
    "TRAM WIRE" Volt Epic [3, 0, 4, 2, 0] [Perfect => Charge(60.0), 0.0; Launch => Haste(2.0), 0.0] [Stormcaller]
    "SKIPPING ROPE" Stone Common [0, 1, 1, 0, 1] [Perfect => Wind(30.0), 0.0; Launch => Mend(3.0), 0.0] []
    "CLIMBERS ROPE" Stone Rare [1, 3, 1, 1, 2] [Launch => Anchor(8.0), 0.0; Behind => Shield(2.0), 0.0] []
    "CHAIN OF OFFICE" Stone Legendary [3, 5, 0, 3, 4] [Launch => Shield(2.0), 0.0; Launch => Tax(40.0), 0.0; Perfect => Nova(16.0), 0.0] []
    "BUNTING" Gale Common [0, 0, 2, 0, 0] [Launch => Gamble(4.0), 0.0] []
    "YO YO" Gale Rare [2, 0, 3, 1, 0] [Perfect => Rush(2.0), 0.0] []
    "HIGH WIRE" Gale Epic [2, 1, 5, 2, -1] [Launch => Ghost(1.5), 0.0; Perfect => Wave(15.0), 0.0] [LightFeet]
    "LANYARD" Void Common [0, 0, 1, 1, 0] [Launch => Drain(10.0), 0.0] []
    "PURSE STRINGS" Void Rare [1, 2, 1, 3, 0] [Launch => Leech(5.0), 0.0; Perfect => Drain(40.0), 0.0] []
    "THE LONG ARM" Void Legendary [4, 2, 4, 3, 0] [Launch => Hook(10.0), 0.0; Perfect => Leech(15.0), 0.0] [Piercing]
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Trigger;
    use std::collections::HashSet;

    #[test]
    fn there_are_hundreds_and_each_is_its_own() {
        assert!(count() >= 500, "{} parts", count());
        let mut names = HashSet::new();
        let mut same = HashSet::new();
        for id in all() {
            let p = id.part();
            assert!(id.real() && names.insert(p.name), "{} twice", p.name);
            assert!(p.name.len() <= 20, "{} is too long for a row", p.name);
            assert!(same.insert(format!("{:?}{:?}{:?}{:?}", id.slot(), p.stats, p.rules, p.twists)), "{} is like another", p.name);
            if id.slot() == Slot::Core {
                assert!(p.rules.iter().any(|r| r.on == Trigger::Power), "{} has no special", p.name);
            }
            if p.rare >= Rare::Uncommon {
                assert!(!p.rules.is_empty() || !p.twists.is_empty() || p.stats.iter().any(|s| *s < 0), "{} is only numbers", p.name);
            }
            if p.rare >= Rare::Rare {
                assert!(!p.rules.is_empty() || !p.twists.is_empty(), "{} is only numbers", p.name);
            }
        }
    }

    #[test]
    fn every_slot_has_every_rarity_and_rarer_is_better() {
        for slot in Slot::ALL {
            let mut last = f32::MIN;
            for rare in Rare::ALL {
                let sums: Vec<f32> = table(slot).iter().filter(|p| p.rare == rare).map(|p| p.stats.iter().map(|s| *s as f32).sum()).collect();
                assert!(!sums.is_empty(), "{slot:?} has no {rare:?}");
                let mean = sums.iter().sum::<f32>() / sums.len() as f32;
                assert!(mean > last, "{slot:?} {rare:?} {mean} after {last}");
                last = mean;
            }
            assert!(Tribe::ALL.iter().all(|t| table(slot).iter().any(|p| p.tribe == *t)));
        }
    }
}
