//! The language parts are written in: when something happens, something else follows. What a part
//! does is told to the player in words made from the same rules, so the two never disagree.

use bevy::prelude::Vec3;
use serde::{Deserialize, Serialize};

/// What sets a rule off.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Trigger {
    /// A round begins.
    Launch,
    /// The cord was pulled in the golden moment.
    Perfect,
    /// It touched another top while faster than it.
    Hit,
    /// A dash struck home.
    Smash,
    /// A dash was turned back just in time.
    Parry,
    /// It came down on somebody.
    Slam,
    /// A blow landed on its guard.
    Guard,
    /// A blow landed and nothing stopped it.
    Hurt,
    /// It struck the wall.
    Rim,
    Dash,
    /// A dash went past by a hair.
    Dodge,
    /// Its spin fell under [`LOW`]; once a round.
    Low,
    /// Again and again, so many seconds apart.
    Every(f32),
    /// The core lets go.
    Power,
    /// The trick is used.
    Trick,
    /// It rolled over something lying in the dish.
    Pickup,
    /// The third blow that lands within [`COMBO_SECONDS`].
    Combo,
    /// Its charge is full.
    Full,
    /// A round begins, and it is behind on points.
    Behind,
    /// One of its plates broke.
    Plate,
    /// Nobody touched it for [`CALM_SECONDS`].
    Calm,
}

/// Three blows have to land within this for a combo.
pub const COMBO_SECONDS: f32 = 5.0;
/// Untouched for so long, a top is calm.
pub const CALM_SECONDS: f32 = 3.0;

/// Under this share of its spin a top is low.
pub const LOW: f32 = 0.35;

impl Trigger {
    pub fn told(self) -> String {
        match self {
            Trigger::Launch => "AT THE LAUNCH".into(),
            Trigger::Perfect => "PERFECT RIP".into(),
            Trigger::Hit => "ON A TOUCH".into(),
            Trigger::Smash => "ON A SMASH".into(),
            Trigger::Parry => "ON A PARRY".into(),
            Trigger::Slam => "ON A SLAM".into(),
            Trigger::Guard => "WHEN GUARDING".into(),
            Trigger::Hurt => "WHEN SMASHED".into(),
            Trigger::Rim => "OFF THE WALL".into(),
            Trigger::Dash => "ON A DASH".into(),
            Trigger::Dodge => "ON A DODGE".into(),
            Trigger::Low => "WHEN SPIN IS LOW".into(),
            Trigger::Every(s) => format!("EVERY {s:.0} S"),
            Trigger::Power => "SPECIAL".into(),
            Trigger::Trick => "ON A TRICK".into(),
            Trigger::Pickup => "ON A PICKUP".into(),
            Trigger::Combo => "THIRD BLOW IN A ROW".into(),
            Trigger::Full => "WHEN CHARGE IS FULL".into(),
            Trigger::Behind => "LAUNCHED WHILE BEHIND".into(),
            Trigger::Plate => "WHEN A PLATE BREAKS".into(),
            Trigger::Calm => "UNTOUCHED FOR 3 S".into(),
        }
    }
}

/// What a rule does. Damage is in points of spin (a fresh top has about a hundred), times in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    Spin(f32),
    Charge(f32),
    Wind(f32),
    /// The lock that holds it together, tightened.
    Mend(f32),
    /// Plates that each stop one blow.
    Shield(f32),
    /// The next blow is this many percent harder.
    Might(f32),
    Haste(f32),
    /// Nothing touches it.
    Ghost(f32),
    /// Three times its weight.
    Heavy(f32),
    /// Half as large again.
    Big(f32),
    /// It cannot leave the dish.
    Anchor(f32),
    /// Burning, chill and the like are gone.
    Purge,
    /// Everybody near is hurt and thrown back.
    Nova(f32),
    /// Lightning to the nearest.
    Bolt(f32),
    /// So many bolts, one after another.
    Storm(f32),
    /// A burning patch where it is.
    Fire(f32),
    /// An icy patch where it is.
    Ice(f32),
    Mine(f32),
    /// So many shards going round it, each good for one blow.
    Shards(f32),
    /// A saw that runs along the wall.
    Saw(f32),
    /// Pulls everybody else to where it was, for so long.
    Well(f32),
    /// A false one that others go for.
    Decoy(f32),
    /// A blade of air, straight ahead.
    Wave(f32),
    Burn(f32),
    Chill(f32),
    Stun(f32),
    /// Spin from the other to itself.
    Leech(f32),
    /// The same place is struck again a moment later.
    Echo(f32),
    /// The other's lock comes looser.
    Rattle(f32),
    /// Behind the nearest, at once.
    Blink,
    /// So many dashes at the nearest, by itself.
    Rush(f32),
    /// Up, and down on the nearest.
    Leap(f32),
    /// Back to where and how it was three seconds ago.
    Rewind,
    /// Trades places with the nearest.
    Swap,
    /// A flower that gives spin to whoever planted it and rolls over it.
    Bloom(f32),
    /// Stands where it is planted and spits at the nearest.
    Turret(f32),
    /// A hedge others bounce off, for so long.
    Hedge(f32),
    /// Everybody else stands still.
    Stop(f32),
    /// Drags the nearest here.
    Hook(f32),
    /// A ring that widens and strikes whatever it passes.
    Toll(f32),
    /// Their lock comes looser by itself, for so long.
    Rust(f32),
    /// Takes their wind.
    Tax(f32),
    /// Takes their charge.
    Drain(f32),
    /// Something good, nobody knows what.
    Gamble(f32),
}

impl Effect {
    pub fn told(self) -> String {
        use Effect::*;
        match self {
            Spin(n) => format!("+{n:.0} SPIN"),
            Charge(n) => format!("+{n:.0} CHARGE"),
            Wind(n) => format!("+{n:.0} WIND"),
            Mend(n) => format!("LOCK TIGHTENS BY {n:.0}"),
            Shield(n) => format!("{n:.0} PLATE{} THAT STOP{} A BLOW", if n > 1.5 { "S" } else { "" }, if n > 1.5 { "" } else { "S" }),
            Might(n) => format!("NEXT BLOW +{n:.0}%"),
            Haste(s) => format!("FASTER FOR {s:.1} S"),
            Ghost(s) => format!("UNTOUCHABLE FOR {s:.1} S"),
            Heavy(s) => format!("THREE TIMES AS HEAVY FOR {s:.1} S"),
            Big(s) => format!("GROWS FOR {s:.0} S"),
            Anchor(s) => format!("CANNOT LEAVE THE DISH FOR {s:.0} S"),
            Purge => "SHAKES OFF FIRE, ICE AND DAZE".into(),
            Nova(n) => format!("BLAST AROUND IT ({n:.0})"),
            Bolt(n) => format!("LIGHTNING ({n:.0})"),
            Storm(n) => format!("STORM OF {n:.0} BOLTS"),
            Fire(n) => format!("LEAVES FIRE ({n:.0} A SECOND)"),
            Ice(s) => format!("LEAVES ICE FOR {s:.0} S"),
            Mine(n) => format!("LAYS A MINE ({n:.0})"),
            Shards(n) => format!("{n:.0} SHARD{} CIRCLE IT", if n > 1.5 { "S" } else { "" }),
            Saw(n) => format!("A SAW RUNS THE WALL ({n:.0})"),
            Well(s) => format!("A WELL PULLS THEM IN FOR {s:.1} S"),
            Decoy(s) => format!("A FALSE TOP FOR {s:.0} S"),
            Wave(n) => format!("A BLADE OF AIR AHEAD ({n:.0})"),
            Burn(s) => format!("SETS THEM ON FIRE FOR {s:.0} S"),
            Chill(s) => format!("CHILLS THEM FOR {s:.1} S"),
            Stun(s) => format!("DAZES THEM FOR {s:.1} S"),
            Leech(n) => format!("STEALS {n:.0} SPIN"),
            Echo(n) => format!("STRIKES THERE AGAIN ({n:.0})"),
            Rattle(n) => format!("LOOSENS THEIR LOCK BY {n:.0}"),
            Blink => "JUMPS BEHIND THEM".into(),
            Rush(n) => format!("{n:.0} DASHES AT THEM IN A ROW"),
            Leap(n) => format!("LEAPS ON THEM ({n:.0})"),
            Rewind => "BACK TO HOW IT WAS 3 S AGO".into(),
            Swap => "TRADES PLACES WITH THEM".into(),
            Bloom(n) => format!("A FLOWER GROWS: ROLL OVER IT FOR {n:.0} SPIN"),
            Turret(n) => format!("PLANTS A POD THAT SPITS AT THEM ({n:.0})"),
            Hedge(s) => format!("A HEDGE STANDS THERE FOR {s:.0} S"),
            Stop(s) => format!("TIME STOPS FOR THEM ({s:.1} S)"),
            Hook(n) => format!("DRAGS THEM HERE ({n:.0})"),
            Toll(n) => format!("A RING OF SOUND STRIKES ALL IT PASSES ({n:.0})"),
            Rust(s) => format!("THEIR LOCK RUSTS FOR {s:.0} S"),
            Tax(n) => format!("TAKES {n:.0} OF THEIR WIND"),
            Drain(n) => format!("TAKES {n:.0} OF THEIR CHARGE"),
            Gamble(n) => format!("SOMETHING GOOD, NOBODY KNOWS WHAT ({n:.0})"),
        }
    }

    /// The same, this much stronger. (Lasting ones and those that are yes or no grow slower or not at all.)
    pub fn times(self, k: f32) -> Self {
        use Effect::*;
        let soft = 1.0 + (k - 1.0) * 0.6;
        match self {
            Spin(n) => Spin(n * k),
            Charge(n) => Charge(n * k),
            Wind(n) => Wind(n * k),
            Mend(n) => Mend(n * k),
            Might(n) => Might(n * k),
            Haste(s) => Haste(s * soft),
            Ghost(s) => Ghost(s * soft),
            Heavy(s) => Heavy(s * soft),
            Big(s) => Big(s * soft),
            Anchor(s) => Anchor(s * soft),
            Nova(n) => Nova(n * k),
            Bolt(n) => Bolt(n * k),
            Fire(n) => Fire(n * k),
            Ice(s) => Ice(s * soft),
            Mine(n) => Mine(n * k),
            Saw(n) => Saw(n * k),
            Well(s) => Well(s * soft),
            Decoy(s) => Decoy(s * soft),
            Wave(n) => Wave(n * k),
            Burn(s) => Burn(s * soft),
            Chill(s) => Chill(s * soft),
            Stun(s) => Stun(s * soft),
            Leech(n) => Leech(n * k),
            Echo(n) => Echo(n * k),
            Rattle(n) => Rattle(n * k),
            Leap(n) => Leap(n * k),
            Bloom(n) => Bloom(n * k),
            Turret(n) => Turret(n * k),
            Hedge(s) => Hedge(s * soft),
            Stop(s) => Stop(s * soft),
            Hook(n) => Hook(n * k),
            Toll(n) => Toll(n * k),
            Rust(s) => Rust(s * soft),
            Tax(n) => Tax(n * k),
            Drain(n) => Drain(n * k),
            Gamble(n) => Gamble(n * k),
            other => other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub on: Trigger,
    pub then: Effect,
    /// Not again for so many seconds.
    pub wait: f32,
}

impl Rule {
    pub const fn new(on: Trigger, then: Effect, wait: f32) -> Self {
        Self { on, then, wait }
    }
    pub fn told(&self) -> String {
        format!("{}: {}", self.on.told(), self.then.told())
    }
}

/// How a part changes the way a top behaves, for as long as it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Twist {
    /// Spins the other way: every touch takes a little of their spin.
    LeftSpin,
    /// Slides on and on.
    Drift,
    /// Bites into the dish: turns at once, tires sooner.
    Rubber,
    LightFeet,
    /// Walls do not hurt it and throw it on.
    RimRider,
    Magnet,
    Giant,
    Tiny,
    /// Whoever strikes its guard is hurt.
    Thorns,
    /// Comes back together once a match.
    Phoenix,
    /// Hard to push out.
    DeepRoots,
    WideParry,
    Berserk,
    Glass,
    Vampire,
    /// Hardly slows while it has most of its spin.
    Perpetual,
    Overcharged,
    /// Harder with every second of the round.
    SlowBurner,
    /// Burning does it good.
    FireEater,
    IceBorn,
    HighJumper,
    /// Its guard costs no wind.
    Patient,
    /// Pickups come twice as good.
    Greedy,
    /// Blows go through half of a guard.
    Piercing,
    /// Every [`BEAT`] seconds there is a moment when it hits half as hard again.
    Metronome,
    /// Its lock tightens by itself.
    Evergreen,
    /// Heavier and larger with every second of the round.
    Sapling,
    Stormcaller,
    Arsonist,
    /// What it plants lasts twice as long.
    Gardener,
    Locksmith,
    /// Harder against whoever has little spin left.
    Executioner,
    /// Harder against the dazed.
    Opportunist,
    Bulldozer,
    /// The special goes off again a moment later.
    Encore,
    QuickCharge,
}

pub const TWISTS: usize = 36;
/// Seconds from one beat to the next, and how long each lasts.
pub const BEAT: f32 = 1.6;
pub const ON_BEAT: f32 = 0.42;

impl Twist {
    pub fn told(self) -> &'static str {
        match self {
            Twist::LeftSpin => "SPINS LEFT: EVERY TOUCH STEALS SPIN",
            Twist::Drift => "SLIDES ON AND ON",
            Twist::Rubber => "GRIPS: TURNS AT ONCE, TIRES SOONER",
            Twist::LightFeet => "A DASH COSTS HALF THE WIND",
            Twist::RimRider => "WALLS THROW IT ON INSTEAD OF HURTING",
            Twist::Magnet => "PULLED TOWARDS THE NEAREST ONE",
            Twist::Giant => "A QUARTER LARGER",
            Twist::Tiny => "A FIFTH SMALLER, HARDER TO HIT",
            Twist::Thorns => "WHOEVER STRIKES ITS GUARD IS HURT",
            Twist::Phoenix => "ONCE A MATCH IT COMES BACK FROM A BURST",
            Twist::DeepRoots => "MUCH HARDER TO PUSH OUT",
            Twist::WideParry => "TWICE AS LONG TO PARRY",
            Twist::Berserk => "HITS HARDER THE LESS SPIN IT HAS",
            Twist::Glass => "DEALS AND TAKES A THIRD MORE",
            Twist::Vampire => "A FIFTH OF ALL DAMAGE COMES BACK AS SPIN",
            Twist::Perpetual => "HARDLY SLOWS WHILE ABOVE HALF SPIN",
            Twist::Overcharged => "THE SPECIAL IS READY AT 70 CHARGE",
            Twist::SlowBurner => "HITS HARDER THE LONGER A ROUND LASTS",
            Twist::FireEater => "FIRE GIVES IT SPIN",
            Twist::IceBorn => "ICE MAKES IT FASTER",
            Twist::HighJumper => "SLAMS HIT WIDER AND COST HALF",
            Twist::Patient => "GUARDING COSTS NO WIND",
            Twist::Greedy => "PICKUPS ARE TWICE AS GOOD",
            Twist::Piercing => "BLOWS GO THROUGH HALF OF A GUARD",
            Twist::Metronome => "GLOWS ON THE BEAT: BLOWS LANDED THEN ARE HALF AS HARD AGAIN",
            Twist::Evergreen => "ITS LOCK TIGHTENS BY ITSELF",
            Twist::Sapling => "GROWS HEAVIER THE LONGER A ROUND LASTS",
            Twist::Stormcaller => "LIGHTNING IS HALF AS STRONG AGAIN",
            Twist::Arsonist => "FIRE IS HALF AS STRONG AGAIN",
            Twist::Gardener => "WHAT IT PLANTS LASTS TWICE AS LONG",
            Twist::Locksmith => "LOOSENS LOCKS A THIRD FASTER",
            Twist::Executioner => "HITS MUCH HARDER WHOEVER IS LOW ON SPIN",
            Twist::Opportunist => "HITS HALF AS HARD AGAIN WHOEVER IS DAZED",
            Twist::Bulldozer => "BLOWS PUSH HALF AS FAR AGAIN",
            Twist::Encore => "THE SPECIAL GOES OFF AGAIN, AT HALF STRENGTH",
            Twist::QuickCharge => "CHARGE COMES A THIRD FASTER",
        }
    }
}

/// Families of parts. Three of one in a top wake something, five wake more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tribe {
    Ember,
    Frost,
    Volt,
    Stone,
    Gale,
    Void,
    /// What grows below the town.
    Bloom,
    /// Bells, clocks and the time between two ticks.
    Chime,
}

impl Tribe {
    pub const ALL: [Tribe; 8] = [Tribe::Ember, Tribe::Frost, Tribe::Volt, Tribe::Stone, Tribe::Gale, Tribe::Void, Tribe::Bloom, Tribe::Chime];

    pub fn name(self) -> &'static str {
        ["EMBER", "FROST", "VOLT", "STONE", "GALE", "VOID", "BLOOM", "CHIME"][self as usize]
    }
    /// Its light, linear.
    pub fn color(self) -> Vec3 {
        [Vec3::new(1.0, 0.28, 0.06), Vec3::new(0.25, 0.75, 1.0), Vec3::new(1.0, 0.85, 0.15), Vec3::new(0.62, 0.45, 0.26), Vec3::new(0.3, 1.0, 0.5), Vec3::new(0.62, 0.22, 1.0), Vec3::new(1.0, 0.32, 0.62), Vec3::new(0.85, 0.95, 0.75)][self as usize]
    }
    /// With three of its parts, and with five.
    pub fn gifts(self) -> [Rule; 2] {
        use Effect::*;
        use Trigger::*;
        match self {
            Tribe::Ember => [Rule::new(Smash, Burn(2.0), 2.0), Rule::new(Every(5.0), Fire(4.0), 0.0)],
            Tribe::Frost => [Rule::new(Guard, Chill(2.0), 2.0), Rule::new(Parry, Ice(6.0), 1.0)],
            Tribe::Volt => [Rule::new(Dash, Charge(3.0), 0.5), Rule::new(Smash, Bolt(9.0), 2.0)],
            Tribe::Stone => [Rule::new(Launch, Shield(1.0), 0.0), Rule::new(Slam, Nova(12.0), 1.5)],
            Tribe::Gale => [Rule::new(Dodge, Haste(1.5), 1.0), Rule::new(Dash, Wave(7.0), 1.8)],
            Tribe::Void => [Rule::new(Hit, Leech(2.0), 1.5), Rule::new(Parry, Well(1.5), 4.0)],
            Tribe::Bloom => [Rule::new(Every(6.0), Bloom(3.5), 0.0), Rule::new(Calm, Turret(3.5), 6.0)],
            Tribe::Chime => [Rule::new(Combo, Toll(9.0), 2.0), Rule::new(Parry, Stop(0.7), 5.0)],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Rare {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Mythic,
}

impl Rare {
    pub const ALL: [Rare; 6] = [Rare::Common, Rare::Uncommon, Rare::Rare, Rare::Epic, Rare::Legendary, Rare::Mythic];

    pub fn name(self) -> &'static str {
        ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY", "MYTHIC"][self as usize]
    }
    pub fn color(self) -> Vec3 {
        [Vec3::new(0.62, 0.66, 0.7), Vec3::new(0.3, 0.9, 0.35), Vec3::new(0.2, 0.5, 1.0), Vec3::new(0.7, 0.25, 1.0), Vec3::new(1.0, 0.6, 0.1), Vec3::new(1.0, 0.15, 0.35)][self as usize]
    }
    /// What it costs in a shop.
    pub fn price(self) -> i64 {
        [80, 200, 480, 1_100, 2_600, 6_500][self as usize]
    }
    /// What a spare one gives as scrap.
    pub fn scrap(self) -> i64 {
        [4, 10, 25, 60, 150, 400][self as usize]
    }
}
