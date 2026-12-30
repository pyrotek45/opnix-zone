//! Everything there is: units, buildings, what they fight with, what they can do and what can be
//! studied. Rules read these tables; nothing elsewhere knows a number about a unit.

use serde::{Deserialize, Serialize};

/// Steps of the simulation in a second.
pub const TICKS: u32 = 20;

/// Whose a thing is by nature.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum People {
    Anvil,
    Bloom,
    Lattice,
    /// Creatures of the land, and the land itself.
    Wild,
}

impl People {
    pub const ALL: [People; 3] = [People::Anvil, People::Bloom, People::Lattice];

    pub fn name(self) -> &'static str {
        match self {
            People::Anvil => "ANVIL COMPACT",
            People::Bloom => "THE BLOOM",
            People::Lattice => "THE LATTICE",
            People::Wild => "WILD",
        }
    }
    pub fn how(self) -> &'static str {
        match self {
            People::Anvil => "MACHINES WITH PEOPLE INSIDE. HOLD GROUND WITH GUNS THAT DIG IN, MEND WHAT IS HURT, SALVAGE WRECKS, AND WALK YOUR BUILDINGS TO WHERE THEY ARE NEEDED.",
            People::Bloom => "EVERYTHING HATCHES FROM ONE HIVE, MANY AT A TIME. SPREAD GROWTH, OUTNUMBER THEM, EVOLVE WHAT LIVES AND STRIKE OUT OF THE GROUND.",
            People::Lattice => "FEW AND COSTLY THINKING MACHINES UNDER SHIELDS THAT COME BACK. BUILDINGS PUT THEMSELVES TOGETHER, AND UNITS ARE PROJECTED TO WHEREVER A NODE STANDS.",
            People::Wild => "",
        }
    }
    pub fn lore(self) -> &'static str {
        match self {
            People::Anvil => "WHEN THE WORLD SPLIT ALONG THE FAULT, THE MINING TOWNS WERE ON THE WRONG SIDE OF IT. THEY WELDED GUNS TO THEIR DIGGERS AND SIGNED THE COMPACT: NOBODY IS LEFT BELOW.",
            People::Bloom => "IT SLEPT UNDER THE ROCK FOR LONGER THAN THERE WERE NAMES. THE FAULT LET THE LIGHT IN. IT DOES NOT HATE ANYONE. IT IS ONLY VERY, VERY HUNGRY.",
            People::Lattice => "THE MACHINES THAT MEASURED THE FAULT WENT ON MEASURING WHEN NOBODY CAME BACK FOR THEM. THEY HAVE WORKED OUT WHAT IS UNDERNEATH, AND THAT NOBODY MUST DIG THERE.",
            People::Wild => "",
        }
    }
    pub fn color(self) -> [f32; 3] {
        match self {
            People::Anvil => [1.0, 0.62, 0.2],
            People::Bloom => [0.75, 0.35, 0.95],
            People::Lattice => [0.3, 0.85, 1.0],
            People::Wild => [0.7, 0.7, 0.6],
        }
    }
    pub fn hq(self) -> Kind {
        match self {
            People::Bloom => Kind::Hive,
            People::Lattice => Kind::Core,
            _ => Kind::Foundry,
        }
    }
    pub fn worker(self) -> Kind {
        match self {
            People::Bloom => Kind::Tender,
            People::Lattice => Kind::Mote,
            _ => Kind::Rivet,
        }
    }
    /// What makes room for more.
    pub fn feeder(self) -> Kind {
        match self {
            People::Bloom => Kind::Sporecap,
            People::Lattice => Kind::Node,
            _ => Kind::Hab,
        }
    }
    pub fn tap(self) -> Kind {
        match self {
            People::Bloom => Kind::Siphon,
            People::Lattice => Kind::Tap,
            _ => Kind::Smelter,
        }
    }
    pub fn guard(self) -> Kind {
        match self {
            People::Bloom => Kind::Spine,
            People::Lattice => Kind::Beamer,
            _ => Kind::Sentry,
        }
    }
}

macro_rules! kinds {
    ($($name:ident),* $(,)?) => {
        /// One sort of thing on the field.
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
        #[repr(u8)]
        pub enum Kind { #[default] $($name),* }
        impl Kind {
            pub const ALL: &'static [Kind] = &[$(Kind::$name),*];
            /// Its name in saved maps, which outlives changes to the list.
            pub fn id(self) -> &'static str { match self { $(Kind::$name => stringify!($name)),* } }
        }
    };
}

kinds! {
    Ore, Vent, Wreck, Egg,
    // Anvil
    Rivet, Pike, Bulwark, Longbore, Wasp, Fieldhand, Burr, Howitzer, Skyhook, Kestrel, Lance, Titan,
    Foundry, Hab, Smelter, Muster, Armory, Shop, Skydock, Gantry, Sentry,
    // Bloom
    Tender, Skitter, Popper, Nurse, Spitter, Barb, Mantid, Thornback, Gnat, Lamprey, Matriarch, Behemoth, Grub,
    Hive, Sporecap, Siphon, Den, Vat, Pit, Thicket, Mantle, Aerie, Root, Spine,
    // Lattice
    Mote, Sentinel, Glint, Prism, Warden, Shade, Maul, Arc, Lens, Halo, Chorus, Cathedral,
    Core, Node, Tap, Gate, Archive, Focus, Veil, Loom, Crucible, Spire, Obelisk, Beamer,
    // Wild
    Crawler, Husk, Broodling, Colossus,
}

impl Kind {
    pub fn def(self) -> &'static Def {
        &DEFS[self as usize]
    }
    pub fn from_id(id: &str) -> Option<Kind> {
        Self::ALL.iter().copied().find(|k| k.id() == id)
    }
    pub fn is_building(self) -> bool {
        self.def().size > 0 && !self.is_land()
    }
    /// Ore, vents and wrecks: part of the land.
    pub fn is_land(self) -> bool {
        matches!(self, Kind::Ore | Kind::Vent | Kind::Wreck)
    }
    pub fn is_unit(self) -> bool {
        self.def().size == 0 && !self.is_land() && self != Kind::Egg
    }
    pub fn is_worker(self) -> bool {
        matches!(self, Kind::Rivet | Kind::Tender | Kind::Mote)
    }
    pub fn is_hq(self) -> bool {
        matches!(self, Kind::Foundry | Kind::Hive | Kind::Core)
    }
    pub fn is_tap(self) -> bool {
        matches!(self, Kind::Smelter | Kind::Siphon | Kind::Tap)
    }
    pub fn is_feeder(self) -> bool {
        matches!(self, Kind::Hab | Kind::Sporecap | Kind::Node)
    }
    /// Units that go to war.
    pub fn is_army(self) -> bool {
        self.is_unit() && !self.is_worker()
    }
}

/// What a thing is made like; arms hurt some more than others.
pub mod tag {
    pub const LIGHT: u8 = 1;
    pub const HEAVY: u8 = 2;
    pub const BIO: u8 = 4;
    pub const MECH: u8 = 8;
    pub const HUGE: u8 = 16;
    pub const BUILDING: u8 = 32;
    pub const AIR: u8 = 64;

    pub fn name(t: u8) -> &'static str {
        match t {
            LIGHT => "LIGHT",
            HEAVY => "ARMORED",
            BIO => "LIVING",
            MECH => "MACHINE",
            HUGE => "HUGE",
            BUILDING => "BUILDINGS",
            _ => "FLYING",
        }
    }
}
use tag::*;

/// How harm gets from one to the other.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flight {
    /// At once.
    Now,
    /// Follows its target; tiles in a second.
    Homing(f32),
    /// Comes down where the target stood; can be walked out of.
    Lob(f32),
    /// Everything along a line this long and half this wide.
    Line(f32),
}

/// One weapon.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub name: &'static str,
    pub damage: f32,
    /// Blows each time; armor counts against every one.
    pub hits: u8,
    /// More of it against these.
    pub versus: u8,
    pub bonus: f32,
    pub range: f32,
    /// Nothing nearer than this.
    pub nearest: f32,
    /// Seconds from one shot to the next.
    pub every: f32,
    /// Tiles around where it lands that feel it too.
    pub splash: f32,
    pub flight: Flight,
    pub ground: bool,
    pub air: bool,
    /// Only once dug in, or only while not.
    pub dug: Option<bool>,
}

const ARM: Arm = Arm { name: "GUN", damage: 0.0, hits: 1, versus: 0, bonus: 0.0, range: 5.0, nearest: 0.0, every: 1.0, splash: 0.0, flight: Flight::Now, ground: true, air: false, dug: None };
/// Reach of claws and blades.
const CLOSE: f32 = 0.35;

/// Something a unit or building does when told to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Skill {
    Redline,
    Dig,
    Blink,
    Barrier,
    Storm,
    Mend,
    Load,
    Unload,
    Detonate,
    Brood,
    Snare,
    Overdrive,
    Surge,
    Quicken,
    Uproot,
    Settle,
}

/// What a skill needs pointed at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aim {
    None,
    Point,
    Unit,
}

pub struct SkillDef {
    pub name: &'static str,
    pub about: &'static str,
    pub aim: Aim,
    pub energy: f32,
    pub range: f32,
    /// Seconds before it can be done again.
    pub rest: f32,
    pub needs: Option<Study>,
}

impl Skill {
    pub fn def(self) -> SkillDef {
        let d = |name, about, aim, energy, range, rest, needs| SkillDef { name, about, aim, energy, range, rest, needs };
        match self {
            Skill::Redline => d("REDLINE", "BURNS 10 HULL TO MOVE AND SHOOT HALF AS FAST AGAIN FOR 8 SECONDS", Aim::None, 0.0, 0.0, 6.0, Some(Study::Redline)),
            Skill::Dig => d("DIG IN / OUT", "DIGS IN: STANDS STILL AND FIGHTS ITS OTHER WAY. AGAIN TO GET UP", Aim::None, 0.0, 0.0, 0.5, None),
            Skill::Blink => d("BLINK", "THERE AT ONCE, UP OR DOWN A CLIFF, AS FAR AS 8 TILES", Aim::Point, 0.0, 8.0, 7.0, Some(Study::Blink)),
            Skill::Barrier => d("BARRIER", "A DOME THAT TAKES SHOTS FROM AFAR FOR ALL IN IT, UNTIL IT BREAKS", Aim::Point, 50.0, 6.0, 1.0, None),
            Skill::Storm => d("DISCORD", "A PLACE WHERE EVERYTHING COMES APART: 80 DAMAGE OVER 3 SECONDS. FRIENDS TOO", Aim::Point, 75.0, 8.0, 1.0, Some(Study::Discord)),
            Skill::Mend => d("GRAFT", "HEALS A LIVING FRIEND BY 100", Aim::Unit, 50.0, 6.0, 1.0, None),
            Skill::Load => d("LOAD", "TAKES A FRIEND ABOARD", Aim::Unit, 0.0, 1.5, 0.0, None),
            Skill::Unload => d("DROP", "FLIES THERE AND SETS EVERYONE DOWN", Aim::Point, 0.0, 0.6, 0.0, None),
            Skill::Detonate => d("BURST", "GOES OFF RIGHT HERE", Aim::None, 0.0, 0.0, 0.0, None),
            Skill::Brood => d("CALL GRUBS", "FOUR GRUBS THAT FIGHT FOR 18 SECONDS", Aim::Point, 50.0, 8.0, 1.0, None),
            Skill::Snare => d("SNARE", "ROOTS SLOW EVERYTHING ON THE GROUND THERE BY MORE THAN HALF FOR 5 SECONDS", Aim::Point, 60.0, 8.0, 1.0, None),
            Skill::Overdrive => d("AIRLIFT", "FLIES IN A CRATE OF 120 ORE", Aim::None, 50.0, 0.0, 1.0, None),
            Skill::Surge => d("SURGE", "THREE MORE EGGS IN THIS HIVE", Aim::None, 25.0, 0.0, 1.0, None),
            Skill::Quicken => d("QUICKEN", "A BUILDING WORKS HALF AS FAST AGAIN FOR 20 SECONDS", Aim::Unit, 50.0, 200.0, 1.0, None),
            Skill::Uproot => d("GET UP", "THE BUILDING STANDS UP AND WALKS", Aim::None, 0.0, 0.0, 1.0, None),
            Skill::Settle => d("SIT DOWN", "THE BUILDING WALKS THERE AND SETS DOWN", Aim::Point, 0.0, 0.3, 1.0, None),
        }
    }
}

/// Something learned once for the whole people.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Study {
    /// Three steps each, the same for everyone.
    Arms,
    Plate,
    Redline,
    Optics,
    Drives,
    Tending,
    Quicksilver,
    Glands,
    Burrow,
    Fever,
    Blink,
    Stride,
    Resonance,
    Discord,
}

pub struct StudyDef {
    pub name: &'static str,
    pub about: &'static str,
    pub levels: u8,
    /// For the first level; each further one costs and takes half of this more.
    pub ore: u16,
    pub flux: u16,
    pub seconds: f32,
    pub needs: Option<Kind>,
}

impl Study {
    pub const COUNT: usize = 14;
    pub const ALL: [Study; Self::COUNT] = [
        Study::Arms, Study::Plate, Study::Redline, Study::Optics, Study::Drives, Study::Tending, Study::Quicksilver, Study::Glands, Study::Burrow, Study::Fever,
        Study::Blink, Study::Stride, Study::Resonance, Study::Discord,
    ];
    pub fn def(self) -> StudyDef {
        let d = |name, about, levels, ore, flux, seconds, needs| StudyDef { name, about, levels, ore, flux, seconds, needs };
        match self {
            Study::Arms => d("SHARPER ARMS", "EVERY WEAPON HITS A TENTH HARDER WITH EACH LEVEL", 3, 100, 100, 90.0, None),
            Study::Plate => d("THICKER SKIN", "ONE MORE ARMOR FOR ALL UNITS WITH EACH LEVEL", 3, 100, 100, 90.0, None),
            Study::Redline => d("REDLINE", "PIKES AND LONGBORES CAN BURN THEIR HULL FOR SPEED", 1, 100, 100, 80.0, None),
            Study::Optics => d("LONG OPTICS", "LONGBORES AND HOWITZERS REACH A TILE AND A HALF FARTHER", 1, 150, 150, 70.0, None),
            Study::Drives => d("QUICK DRIVES", "HOWITZERS AND BURRS DIG IN TWICE AS FAST. WASPS AND BULWARKS RUN FASTER", 1, 100, 100, 70.0, None),
            Study::Tending => d("SPARE HANDS", "ALL MACHINES SLOWLY MEND THEMSELVES OUT OF A FIGHT", 1, 100, 150, 80.0, None),
            Study::Quicksilver => d("QUICKSILVER", "SKITTERS AND POPPERS RUN MUCH FASTER", 1, 100, 100, 75.0, None),
            Study::Glands => d("DEEP GLANDS", "BARBS AND SPITTERS REACH A TILE FARTHER", 1, 100, 100, 70.0, None),
            Study::Burrow => d("BURROW", "MANTIDS, SPITTERS AND SKITTERS CAN HIDE IN THE GROUND, AND HEAL THERE", 1, 100, 100, 60.0, None),
            Study::Fever => d("FEVER", "THORNBACKS HIT HARDER AND BEHEMOTHS RUN FASTER", 1, 150, 200, 80.0, Some(Kind::Root)),
            Study::Blink => d("BLINK", "PRISMS CAN BE SOMEWHERE ELSE AT ONCE", 1, 150, 150, 90.0, None),
            Study::Stride => d("LONG STRIDE", "SENTINELS AND GLINTS RUN MUCH FASTER", 1, 100, 100, 80.0, None),
            Study::Resonance => d("RESONANCE", "SHIELDS START TO COME BACK IN HALF THE TIME", 1, 150, 150, 80.0, None),
            Study::Discord => d("DISCORD", "THE CHORUS LEARNS TO TAKE A WHOLE ARMY APART", 1, 200, 200, 80.0, None),
        }
    }
}

/// All there is to know of one kind.
pub struct Def {
    pub kind: Kind,
    pub name: &'static str,
    pub people: People,
    /// What it is for.
    pub about: &'static str,
    /// Where it comes from.
    pub lore: &'static str,
    pub hp: f32,
    pub shield: f32,
    pub armor: f32,
    /// Most energy; it starts with a third of it. 0: has none.
    pub energy: f32,
    /// Tiles; for units.
    pub radius: f32,
    /// Tiles along each side; for buildings.
    pub size: u8,
    /// Tiles in a second.
    pub speed: f32,
    pub sight: f32,
    pub ore: u16,
    pub flux: u16,
    /// Room it takes, in halves.
    pub supply: u8,
    /// Room it makes, in halves.
    pub feeds: u8,
    pub seconds: f32,
    pub tags: u8,
    pub arms: &'static [Arm],
    pub skills: &'static [Skill],
    pub needs: &'static [Kind],
    pub makes: &'static [Kind],
    pub studies: &'static [Study],
    /// Never seen without someone who sees hidden things.
    pub hidden: bool,
    pub sees_hidden: bool,
    /// How many come out at once.
    pub brood: u8,
}

/// What one flux is worth in ore: it comes slower and there is less of it.
const FLUX_WORTH: f32 = 1.4;

impl Def {
    /// What it cost, flux counting for more: what fights are judged by.
    pub fn worth(&self) -> f32 {
        let own = self.ore as f32 + self.flux as f32 * FLUX_WORTH;
        // What grows out of another fighter cost that one as well.
        let from = Kind::ALL.iter().map(|k| k.def()).find(|d| !d.arms.is_empty() && d.kind != self.kind && d.makes.contains(&self.kind) && d.kind.is_army());
        own + from.map_or(0.0, |d| d.ore as f32 + d.flux as f32 * FLUX_WORTH)
    }
    pub fn flies(&self) -> bool {
        self.tags & AIR != 0
    }
    pub fn armed(&self) -> bool {
        !self.arms.is_empty()
    }
    /// The farthest it can shoot, and at what.
    pub fn reach(&self) -> f32 {
        self.arms.iter().map(|a| a.range).fold(0.0, f32::max)
    }
}

const UNIT: Def = Def {
    kind: Kind::Ore, name: "", people: People::Wild, about: "", lore: "", hp: 50.0, shield: 0.0, armor: 0.0, energy: 0.0, radius: 0.4, size: 0, speed: 3.0, sight: 9.0, ore: 50, flux: 0,
    supply: 2, feeds: 0, seconds: 20.0, tags: LIGHT, arms: &[], skills: &[], needs: &[], makes: &[], studies: &[], hidden: false, sees_hidden: false, brood: 1,
};
const ANVIL: Def = Def { people: People::Anvil, tags: LIGHT | MECH, ..UNIT };
const BLOOM: Def = Def { people: People::Bloom, tags: LIGHT | BIO, ..UNIT };
const LATTICE: Def = Def { people: People::Lattice, tags: LIGHT | MECH, ..UNIT };
const WILD: Def = Def { people: People::Wild, tags: LIGHT | BIO, ..UNIT };
const HOUSE: Def = Def { size: 3, speed: 0.0, radius: 1.5, supply: 0, armor: 1.0, tags: HEAVY | BUILDING, ..UNIT };
const FORT: Def = Def { people: People::Anvil, ..HOUSE };
const GROWN: Def = Def { people: People::Bloom, ..HOUSE };
const CRYSTAL: Def = Def { people: People::Lattice, ..HOUSE };

use Kind as K;

pub static DEFS: &[Def] = &[
    // ---- The land -------------------------------------------------------------------------
    Def { kind: K::Ore, name: "ORE", about: "WORKERS CARRY IT HOME. TWO TO A ROCK IS PLENTY", size: 1, radius: 0.7, speed: 0.0, supply: 0, tags: 0, ..UNIT },
    Def { kind: K::Vent, name: "FLUX VENT", about: "BUILD ON IT, THEN SEND THREE WORKERS", size: 3, radius: 1.5, speed: 0.0, supply: 0, tags: 0, ..UNIT },
    Def { kind: K::Wreck, name: "WRECK", about: "RIVETS CAN CUT IT UP FOR ORE", radius: 0.5, speed: 0.0, supply: 0, tags: 0, ..UNIT },
    Def { kind: K::Egg, name: "EGG", people: People::Bloom, about: "SOMETHING GROWS IN IT", lore: "WARM TO THE TOUCH. DO NOT TOUCH.", hp: 200.0, armor: 8.0, radius: 0.4, speed: 0.0, supply: 0, tags: BIO, sight: 4.0, ..UNIT },
    // ---- Anvil: units ---------------------------------------------------------------------
    Def { kind: K::Rivet, name: "RIVET", about: "DIGS, BUILDS, MENDS MACHINES AND CUTS UP WRECKS. MORE OF THEM BUILD FASTER", lore: "A CARGO LOADER WITH THE SAFETY SIGNS PAINTED OVER. THE DRIVERS NAME THEM AFTER THEIR MOTHERS.", hp: 45.0, speed: 2.9, sight: 8.0, seconds: 12.0, arms: &[Arm { name: "TORCH", damage: 5.0, range: CLOSE, every: 1.1, ..ARM }], ..ANVIL },
    Def { kind: K::Pike, name: "PIKE", about: "SHOOTS AT EVERYTHING, IN THE AIR TOO. CHEAP FROM THE FIRST MINUTE, FRIGHTENING LATER WITH REDLINE AND FIELDHANDS", lore: "ONE SUIT, ONE GUN, ONE PROMISE: SOMEBODY COMES BACK FOR YOU. MOST OF THEM WERE BAKERS.", hp: 45.0, radius: 0.36, speed: 3.15, ore: 50, seconds: 18.0, arms: &[Arm { name: "REPEATER", damage: 6.0, range: 5.0, every: 0.66, air: true, ..ARM }], skills: &[Skill::Redline], ..ANVIL },
    Def { kind: K::Bulwark, name: "BULWARK", about: "WALKS IN FRONT WITH A DOOR AND A FLAMETHROWER. BURNS SWARMS, KEEPS LONGBORES ALIVE. HELPLESS AGAINST FLIERS", lore: "THE DOOR IS FROM THE BANK AT LOW HARROW. THE BANK HAS NOT ASKED FOR IT BACK.", hp: 105.0, armor: 1.0, radius: 0.55, speed: 3.0, ore: 100, supply: 4, seconds: 21.0, tags: LIGHT | MECH, arms: &[Arm { name: "FLAME", damage: 15.0, versus: LIGHT, bonus: 11.0, range: 2.4, every: 1.4, flight: Flight::Line(0.55), ..ARM }], ..ANVIL },
    Def { kind: K::Longbore, name: "LONGBORE", about: "PUTS A RAIL THROUGH ARMOR FROM FAR AWAY. WORTH HAVING ALL GAME. SWARMS EAT IT", lore: "A SURVEY DRILL THAT DRILLS SIDEWAYS. IT ONCE CORED A SAMPLE FROM A BEHEMOTH AT NINE HUNDRED METRES.", hp: 100.0, armor: 1.0, radius: 0.5, speed: 2.9, ore: 100, flux: 25, supply: 4, seconds: 21.0, tags: HEAVY | MECH, needs: &[K::Muster], arms: &[Arm { name: "RAIL", damage: 11.0, versus: HEAVY, bonus: 14.0, range: 6.0, every: 1.05, ..ARM }], skills: &[Skill::Redline], ..ANVIL },
    Def { kind: K::Wasp, name: "WASP", about: "FAST. FINDS THE ENEMY, KILLS WORKERS, SEES HIDDEN THINGS. LATER: YOUR EYES IN EVERY FIGHT", lore: "THEY USED TO CARRY THE POST. THE ROUTES HAVE NOT CHANGED, ONLY WHAT IS DELIVERED.", hp: 80.0, radius: 0.48, speed: 5.4, sight: 11.0, ore: 75, supply: 4, seconds: 21.0, sees_hidden: true, arms: &[Arm { name: "ARC WHIP", damage: 9.0, versus: LIGHT, bonus: 9.0, range: 4.5, every: 1.8, flight: Flight::Line(0.3), ..ARM }], ..ANVIL },
    Def { kind: K::Fieldhand, name: "FIELDHAND", about: "FOLLOWS THE ARMY AND MENDS IT WITHOUT BEING TOLD. THE LONGER YOUR UNITS LIVE, THE MORE IT IS WORTH", lore: "HUMS WHILE IT WORKS. NOBODY PROGRAMMED THAT, AND NOBODY IS GOING TO TAKE IT OUT.", hp: 70.0, energy: 200.0, radius: 0.42, speed: 3.3, ore: 75, flux: 50, supply: 4, seconds: 25.0, needs: &[K::Muster], ..ANVIL },
    Def { kind: K::Burr, name: "BURR", about: "DIGS ITSELF IN, UNSEEN, AND LEAPS AT WHAT COMES NEAR. GUARDS PATHS AND LATE BASES WHILE YOU ARE ELSEWHERE", lore: "A MINE WITH LEGS AND A GRUDGE. SORRY, SAYS THE LABEL. SOMEBODY SCRATCHED IT OUT.", hp: 90.0, radius: 0.4, speed: 3.6, ore: 75, flux: 25, supply: 4, seconds: 21.0, arms: &[Arm { name: "LEAPING CHARGE", damage: 105.0, range: 5.0, every: 22.0, splash: 1.5, flight: Flight::Homing(9.0), air: true, dug: Some(true), ..ARM }], skills: &[Skill::Dig], ..ANVIL },
    Def { kind: K::Howitzer, name: "HOWITZER", about: "DUG IN, IT OWNS EVERYTHING WITHIN ELEVEN TILES THAT WALKS. DIES TO WHAT FLIES, OR GETS UNDER ITS GUN", lore: "ITS CREW ARE ALL A LITTLE DEAF. ORDERS ARE GIVEN WITH FLAGS AND, IN A HURRY, WITH STONES.", hp: 170.0, armor: 1.0, radius: 0.8, speed: 2.9, sight: 10.0, ore: 150, flux: 125, supply: 6, seconds: 32.0, tags: HEAVY | MECH, needs: &[K::Armory], arms: &[Arm { name: "CANNON", damage: 15.0, versus: HEAVY, bonus: 10.0, range: 6.5, every: 0.95, dug: Some(false), ..ARM }, Arm { name: "SIEGE GUN", damage: 32.0, versus: HEAVY, bonus: 28.0, range: 11.0, nearest: 2.2, every: 2.3, splash: 1.4, flight: Flight::Lob(26.0), dug: Some(true), ..ARM }], skills: &[Skill::Dig], ..ANVIL },
    Def { kind: K::Skyhook, name: "SKYHOOK", about: "CARRIES EIGHT ROOM OF UNITS OVER ANY CLIFF AND DROPS THEM WHERE IT HURTS", lore: "THE PILOTS SAY THE HOOK IS THE SAFE END.", hp: 160.0, armor: 1.0, radius: 0.75, speed: 4.2, sight: 10.0, ore: 100, flux: 50, supply: 4, seconds: 28.0, tags: HEAVY | MECH | AIR, skills: &[Skill::Load, Skill::Unload], ..ANVIL },
    Def { kind: K::Kestrel, name: "KESTREL", about: "A GUNSHIP FOR WHAT CROSSES THE GROUND: SIEGE GUNS, LATE BASES, STRAGGLERS. PIKES, BARBS AND PRISMS SHOOT IT DOWN", lore: "BUILT FROM CROP DUSTERS. IT STILL SMELLS FAINTLY OF CORN.", hp: 130.0, radius: 0.65, speed: 4.6, sight: 11.0, ore: 150, flux: 100, supply: 6, seconds: 34.0, tags: LIGHT | MECH | AIR, arms: &[Arm { name: "TWIN CANNON", damage: 12.0, hits: 2, range: 6.0, every: 1.4, ..ARM }], ..ANVIL },
    Def { kind: K::Lance, name: "LANCE", about: "OUTRANGES EVERYTHING THAT FLIES. THE ANSWER TO CATHEDRALS AND LAMPREYS, NO USE AGAINST THE GROUND", lore: "THE COMPACT HAD NEVER LOOKED UP BEFORE THE CATHEDRALS CAME. NOW THERE IS A SCHOOL FOR IT.", hp: 135.0, radius: 0.65, speed: 4.2, sight: 11.0, ore: 125, flux: 75, supply: 4, seconds: 28.0, tags: HEAVY | MECH | AIR, arms: &[Arm { name: "LANCE ROCKETS", damage: 10.0, hits: 2, versus: HEAVY, bonus: 5.0, range: 9.0, every: 1.4, flight: Flight::Homing(14.0), ground: false, air: true, ..ARM }], ..ANVIL },
    Def { kind: K::Titan, name: "TITAN", about: "A WALKING FORTRESS TO END A GAME WITH. NEEDS FRIENDS AROUND IT: LONGBORES, MAULS AND SWARMS BRING IT DOWN", lore: "THERE WERE GOING TO BE TWELVE. THE FIRST ONE TOOK ALL THE STEEL IN THREE VALLEYS. HER NAME IS PATIENCE.", hp: 520.0, armor: 2.0, radius: 1.15, speed: 2.4, sight: 11.0, ore: 325, flux: 225, supply: 12, seconds: 50.0, tags: HEAVY | MECH | HUGE, needs: &[K::Gantry], arms: &[Arm { name: "HAND CANNONS", damage: 27.0, hits: 2, range: 7.0, every: 1.1, ..ARM }, Arm { name: "SKY ROCKETS", damage: 6.0, hits: 4, range: 9.0, every: 1.8, splash: 0.6, flight: Flight::Homing(12.0), ground: false, air: true, ..ARM }], ..ANVIL },
    // ---- Anvil: buildings -----------------------------------------------------------------
    Def { kind: K::Foundry, name: "FOUNDRY", about: "THE HEART OF A BASE: MAKES RIVETS, TAKES IN ORE AND FLUX", lore: "EVERY FOUNDRY KEEPS A LIGHT BURNING FOR WHOEVER IS STILL BELOW.", hp: 1500.0, size: 5, radius: 2.5, sight: 11.0, ore: 400, feeds: 30, seconds: 71.0, energy: 200.0, makes: &[K::Rivet], skills: &[Skill::Overdrive, Skill::Uproot, Skill::Settle], ..FORT },
    Def { kind: K::Hab, name: "HAB", about: "ROOM FOR EIGHT MORE", lore: "FOUR BUNKS, ONE STOVE, NO WINDOWS. THERE IS A WAITING LIST.", hp: 400.0, size: 2, radius: 1.0, ore: 100, feeds: 16, seconds: 21.0, ..FORT },
    Def { kind: K::Smelter, name: "SMELTER", about: "DRAWS FLUX FROM A VENT. THREE RIVETS KEEP IT BUSY", lore: "FLUX BURNS BLUE. IF IT BURNS GREEN, RUN.", hp: 500.0, ore: 75, seconds: 21.0, ..FORT },
    Def { kind: K::Muster, name: "MUSTER YARD", about: "MAKES PIKES, BULWARKS, LONGBORES AND FIELDHANDS", lore: "NAMES GO ON THE WALL ON THE WAY OUT AND ARE RUBBED OFF ON THE WAY BACK. THE WALL IS NEVER CLEAN.", hp: 1000.0, ore: 150, seconds: 40.0, needs: &[K::Hab], makes: &[K::Pike, K::Bulwark, K::Longbore, K::Fieldhand], skills: &[Skill::Uproot, Skill::Settle], studies: &[Study::Redline], ..FORT },
    Def { kind: K::Armory, name: "ARMORY", about: "MAKES EVERYTHING YOU ALREADY HAVE BETTER", lore: "THE FOREMAN CAN TELL YOUR GUN FROM THE SOUND OF IT. SHE DOES NOT LIKE WHAT SHE HEARS.", hp: 850.0, ore: 125, seconds: 25.0, needs: &[K::Muster], studies: &[Study::Arms, Study::Plate, Study::Optics, Study::Drives, Study::Tending], ..FORT },
    Def { kind: K::Shop, name: "MACHINE SHOP", about: "MAKES WASPS, BURRS, HOWITZERS AND, WITH A GANTRY, TITANS", lore: "SMALLEST SPANNER: TWO METRES.", hp: 1250.0, ore: 150, flux: 100, seconds: 42.0, needs: &[K::Muster], makes: &[K::Wasp, K::Burr, K::Howitzer, K::Titan], skills: &[Skill::Uproot, Skill::Settle], ..FORT },
    Def { kind: K::Skydock, name: "SKYDOCK", about: "MAKES EVERYTHING THAT FLIES", lore: "THE WIND SOCK IS A REAL SOCK.", hp: 1300.0, ore: 150, flux: 100, seconds: 36.0, needs: &[K::Muster], makes: &[K::Skyhook, K::Lance, K::Kestrel], skills: &[Skill::Uproot, Skill::Settle], ..FORT },
    Def { kind: K::Gantry, name: "GANTRY", about: "LETS MACHINE SHOPS BUILD TITANS", lore: "IT IS EMPTY MOST OF THE TIME. PEOPLE COME TO LOOK AT IT ANYWAY.", hp: 750.0, ore: 150, flux: 150, seconds: 46.0, needs: &[K::Shop, K::Armory], ..FORT },
    Def { kind: K::Sentry, name: "SENTRY", about: "A GUN TOWER. HITS GROUND AND AIR AND SEES HIDDEN THINGS. NEEDS A FOUNDRY, YARD, SHOP OR DOCK NEAR IT", lore: "IT HAS NEVER BEEN WRONG. IT HAS BEEN EARLY.", hp: 300.0, size: 2, radius: 1.0, sight: 11.0, ore: 125, seconds: 25.0, needs: &[K::Muster], sees_hidden: true, arms: &[Arm { name: "AUTOCANNON", damage: 14.0, range: 7.0, every: 0.7, air: true, ..ARM }], ..FORT },
    // ---- Bloom: units ---------------------------------------------------------------------
    Def { kind: K::Tender, name: "TENDER", about: "GATHERS, AND BECOMES THE BUILDING YOU ASK IT FOR", lore: "IT DOES NOT BUILD THE HIVE. IT REMEMBERS BEING ONE.", hp: 40.0, speed: 2.9, sight: 8.0, seconds: 12.0, arms: &[Arm { name: "MANDIBLES", damage: 5.0, range: CLOSE, every: 1.1, ..ARM }], ..BLOOM },
    Def { kind: K::Skitter, name: "SKITTER", about: "TWO FROM AN EGG. FAST, CHEAP, EVERYWHERE. SURROUNDS WHAT IS SLOW AND LATE IN THE GAME IS IN THREE BASES AT ONCE", lore: "ONE IS A PEST. TWELVE ARE A PROBLEM. FARMERS STOP COUNTING AFTER THAT.", hp: 38.0, radius: 0.3, speed: 4.1, sight: 8.0, ore: 25, supply: 1, brood: 2, seconds: 17.0, needs: &[K::Den], makes: &[K::Popper], arms: &[Arm { name: "CLAWS", damage: 5.0, range: CLOSE, every: 0.5, ..ARM }], skills: &[Skill::Dig], ..BLOOM },
    Def { kind: K::Popper, name: "POPPER", about: "A SKITTER GROWN FAT WITH ACID. RUNS INTO CROWDS OF LIGHT THINGS AND BURSTS. OPENS WALLS TOO", lore: "IT IS HAPPY. AS FAR AS ANYONE CAN TELL, IT IS THE HAPPIEST OF THEM ALL.", hp: 30.0, radius: 0.36, speed: 3.6, sight: 8.0, ore: 25, flux: 25, supply: 1, seconds: 14.0, needs: &[K::Vat], arms: &[Arm { name: "ACID BURST", damage: 18.0, versus: LIGHT, bonus: 22.0, range: 0.4, every: 1.0, splash: 2.2, ..ARM }], skills: &[Skill::Detonate], ..BLOOM },
    Def { kind: K::Nurse, name: "NURSE", about: "HOLDS THE HIVE IN THE FIRST MINUTES, SHOOTS AT FLIERS AND GRAFTS WOUNDS SHUT. SLOW AWAY FROM GROWTH", lore: "SHE SINGS TO THE EGGS. SOMETIMES THE EGGS SING BACK.", hp: 165.0, armor: 1.0, energy: 200.0, radius: 0.7, speed: 1.6, ore: 150, supply: 4, seconds: 34.0, needs: &[K::Den], tags: BIO, arms: &[Arm { name: "TALONS", damage: 4.0, hits: 2, range: 5.0, every: 0.72, ..ARM }, Arm { name: "QUILLS", damage: 10.0, range: 7.0, every: 0.75, flight: Flight::Homing(16.0), ground: false, air: true, ..ARM }], skills: &[Skill::Mend], ..BLOOM },
    Def { kind: K::Spitter, name: "SPITTER", about: "TOUGH, SHORT-SIGHTED, PLENTY OF IT. THE WALL THE SWARM STANDS BEHIND, AND WITH BURROW A SECOND LIFE", lore: "ALL STOMACH. THE STOMACH IS ON THE OUTSIDE.", hp: 165.0, armor: 1.0, radius: 0.55, speed: 3.15, ore: 75, flux: 20, supply: 4, seconds: 19.0, tags: HEAVY | BIO, needs: &[K::Pit], arms: &[Arm { name: "ACID", damage: 16.0, range: 4.0, every: 1.45, flight: Flight::Homing(13.0), ..ARM }], skills: &[Skill::Dig], ..BLOOM },
    Def { kind: K::Barb, name: "BARB", about: "HITS HARD, AT THE SKY TOO, AND BREAKS EASILY. KEEP SOMETHING IN FRONT OF IT. GROWS INTO THE THORNBACK", lore: "IT KEEPS THE QUILLS THAT MISSED. IT GOES BACK FOR THEM AT NIGHT.", hp: 100.0, radius: 0.45, speed: 3.15, ore: 90, flux: 40, supply: 4, seconds: 24.0, needs: &[K::Thicket], makes: &[K::Thornback], arms: &[Arm { name: "BARBS", damage: 13.0, range: 5.0, every: 0.55, flight: Flight::Homing(18.0), air: true, ..ARM }], ..BLOOM },
    Def { kind: K::Mantid, name: "MANTID", about: "LEAPS FIVE TILES INTO WHAT THOUGHT IT WAS SAFE BEHIND THE LINE. KILLS GUNS, NOT WALLS", lore: "PATIENT AS A STONE. THEN NOT.", hp: 160.0, armor: 1.0, radius: 0.55, speed: 4.2, ore: 110, flux: 40, supply: 4, seconds: 27.0, tags: LIGHT | BIO, needs: &[K::Mantle], arms: &[Arm { name: "SCYTHES", damage: 21.0, versus: HEAVY, bonus: 13.0, range: 0.45, every: 1.1, ..ARM }], skills: &[Skill::Dig], ..BLOOM },
    Def { kind: K::Thornback, name: "THORNBACK", about: "BURIED AND UNSEEN, ITS THORNS RUN THROUGH EVERYTHING IN A LINE. HOLDS A PATH LIKE NOTHING ELSE. BRING EYES, OR FLY", lore: "THE GROUND OPENS POLITELY. THEN IT CLOSES.", hp: 200.0, armor: 1.0, radius: 0.7, speed: 3.0, sight: 10.0, ore: 50, flux: 75, supply: 6, seconds: 18.0, tags: HEAVY | BIO, needs: &[K::Root], arms: &[Arm { name: "THORN LINE", damage: 24.0, versus: HEAVY, bonus: 10.0, range: 8.5, every: 1.45, flight: Flight::Line(0.6), dug: Some(true), ..ARM }], skills: &[Skill::Dig], ..BLOOM },
    Def { kind: K::Gnat, name: "GNAT", about: "PICKS AT WORKERS, IS GONE BEFORE ANYONE ANSWERS, AND PULLS ARMIES HOME ALL GAME LONG", lore: "NOT BORN WITH WINGS. IT TAKES THEM.", hp: 115.0, radius: 0.5, speed: 5.4, ore: 95, flux: 60, supply: 4, seconds: 24.0, tags: LIGHT | BIO | AIR, needs: &[K::Aerie], arms: &[Arm { name: "GLAIVE WORM", damage: 9.0, range: 3.2, every: 1.05, splash: 1.0, flight: Flight::Homing(14.0), air: true, ..ARM }], ..BLOOM },
    Def { kind: K::Lamprey, name: "LAMPREY", about: "DRAGS BIG FLIERS OUT OF THE SKY. ONLY GOOD FOR THAT, AND VERY GOOD FOR THAT", lore: "SAILORS KNEW THEM FIRST. SKIES ARE ONLY ANOTHER SEA.", hp: 200.0, armor: 2.0, radius: 0.75, speed: 4.1, sight: 10.0, ore: 125, flux: 75, supply: 4, seconds: 29.0, tags: HEAVY | BIO | AIR, needs: &[K::Aerie], arms: &[Arm { name: "LEECH SPIT", damage: 14.0, versus: HUGE, bonus: 9.0, range: 6.0, every: 1.35, flight: Flight::Homing(13.0), ground: false, air: true, ..ARM }], ..BLOOM },
    Def { kind: K::Matriarch, name: "MATRIARCH", about: "SENDS GRUBS, SNARES ARMIES AND SEES HIDDEN THINGS. TWO OF HER TURN A FIGHT, TEN OF HER LOSE IT", lore: "THERE IS ALWAYS ONE WHO REMEMBERS THE PLACE BEFORE. SHE WILL NOT SPEAK OF IT.", hp: 130.0, armor: 1.0, energy: 200.0, radius: 0.7, speed: 3.0, sight: 11.0, ore: 100, flux: 150, supply: 4, seconds: 36.0, tags: HEAVY | BIO, needs: &[K::Root], sees_hidden: true, skills: &[Skill::Brood, Skill::Snare], ..BLOOM },
    Def { kind: K::Behemoth, name: "BEHEMOTH", about: "WALKS THROUGH A LINE AND LEAVES NO LINE. ENDS LONG GAMES. RAILS, MAULS AND FLIERS STOP IT", lore: "THE MAPS CALLED IT HARROW HILL. THEN HARROW HILL GOT UP.", hp: 500.0, armor: 2.0, radius: 1.1, speed: 2.9, ore: 250, flux: 175, supply: 12, seconds: 48.0, tags: HEAVY | BIO | HUGE, needs: &[K::Root], arms: &[Arm { name: "TUSKS", damage: 35.0, range: 0.9, every: 0.65, splash: 1.3, ..ARM }], ..BLOOM },
    Def { kind: K::Grub, name: "GRUB", about: "CALLED UP FOR A FEW SECONDS OF BITING", lore: "IT HAS NO TIME FOR A STORY.", hp: 40.0, radius: 0.32, speed: 4.6, ore: 0, supply: 0, seconds: 1.0, arms: &[Arm { name: "TEETH", damage: 8.0, range: CLOSE, every: 0.6, ..ARM }], ..BLOOM },
    // ---- Bloom: buildings -----------------------------------------------------------------
    Def { kind: K::Hive, name: "HIVE", about: "EVERYTHING HATCHES HERE. EGGS COME BY THEMSELVES, UP TO THREE", lore: "PUT AN EAR TO IT. NOW TAKE IT AWAY.", hp: 1500.0, size: 5, radius: 2.5, sight: 11.0, ore: 300, feeds: 28, seconds: 71.0, energy: 200.0, makes: &[K::Tender, K::Skitter, K::Nurse, K::Spitter, K::Barb, K::Mantid, K::Gnat, K::Lamprey, K::Matriarch, K::Behemoth], skills: &[Skill::Surge], ..GROWN },
    Def { kind: K::Sporecap, name: "SPORECAP", about: "ROOM FOR EIGHT MORE, AND SPREADS GROWTH. THE SWARM RUNS FASTER AND HEALS ON IT", lore: "KICK ONE AND IT BREATHES OUT. A WEEK LATER YOU ARE STANDING IN A FOREST.", hp: 250.0, size: 2, radius: 1.0, ore: 60, feeds: 16, seconds: 18.0, ..GROWN },
    Def { kind: K::Siphon, name: "SIPHON", about: "DRAWS FLUX FROM A VENT. THREE TENDERS KEEP IT BUSY", lore: "IT DRINKS. IT HAS ALWAYS BEEN DRINKING.", hp: 500.0, ore: 25, seconds: 21.0, ..GROWN },
    Def { kind: K::Den, name: "DEN", about: "LETS HIVES HATCH SKITTERS AND NURSES", lore: "SOMETHING GIGGLES IN IT.", hp: 900.0, ore: 150, seconds: 40.0, studies: &[Study::Quicksilver], ..GROWN },
    Def { kind: K::Vat, name: "MUTATION VAT", about: "MAKES THE WHOLE SWARM BETTER, AND SKITTERS INTO POPPERS", lore: "WHAT GOES IN COMES OUT WITH MORE TEETH.", hp: 750.0, ore: 100, seconds: 25.0, needs: &[K::Den], studies: &[Study::Arms, Study::Plate, Study::Burrow, Study::Fever], ..GROWN },
    Def { kind: K::Pit, name: "ACID PIT", about: "LETS HIVES HATCH SPITTERS", lore: "NOTHING THAT FELL IN HAS COMPLAINED.", hp: 850.0, ore: 100, seconds: 39.0, needs: &[K::Den], ..GROWN },
    Def { kind: K::Thicket, name: "THICKET", about: "LETS HIVES HATCH BARBS", lore: "WALK THROUGH IT ONCE AND YOU KNOW THEIR NAME.", hp: 850.0, ore: 100, flux: 75, seconds: 29.0, needs: &[K::Den], studies: &[Study::Glands], ..GROWN },
    Def { kind: K::Mantle, name: "MANTLE", about: "LETS HIVES HATCH MANTIDS", lore: "THEY HANG IN IT WITH THEIR EYES OPEN.", hp: 850.0, ore: 150, flux: 75, seconds: 36.0, needs: &[K::Vat], ..GROWN },
    Def { kind: K::Aerie, name: "AERIE", about: "LETS HIVES HATCH GNATS AND LAMPREYS", lore: "THE WIND IN IT IS NOT WIND.", hp: 850.0, ore: 200, flux: 125, seconds: 60.0, needs: &[K::Vat], ..GROWN },
    Def { kind: K::Root, name: "ELDER ROOT", about: "OPENS THE LAST SHAPES: THORNBACK, MATRIARCH AND BEHEMOTH", lore: "ALL OF IT IS ONE PLANT. THIS IS WHERE IT THINKS.", hp: 1000.0, ore: 200, flux: 125, seconds: 60.0, needs: &[K::Vat], ..GROWN },
    Def { kind: K::Spine, name: "SPINE", about: "A THORN THAT WATCHES. HITS GROUND AND AIR AND SEES HIDDEN THINGS", lore: "BIRDS DO NOT LAND ON IT TWICE.", hp: 300.0, size: 2, radius: 1.0, sight: 11.0, ore: 100, seconds: 28.0, needs: &[K::Den], sees_hidden: true, arms: &[Arm { name: "SPINE", damage: 24.0, versus: HEAVY, bonus: 5.0, range: 7.0, every: 1.3, flight: Flight::Homing(20.0), air: true, ..ARM }], ..GROWN },
    // ---- Lattice: units -------------------------------------------------------------------
    Def { kind: K::Mote, name: "MOTE", about: "GATHERS. PLACES A SEED AND LEAVES: THE BUILDING PUTS ITSELF TOGETHER", lore: "IT COUNTS EVERYTHING IT PICKS UP. IT HAS NOT STOPPED COUNTING FOR SIX HUNDRED YEARS.", hp: 20.0, shield: 20.0, speed: 2.9, sight: 8.0, seconds: 12.0, arms: &[Arm { name: "SPARK", damage: 5.0, range: CLOSE, every: 1.1, ..ARM }], ..LATTICE },
    Def { kind: K::Sentinel, name: "SENTINEL", about: "TWO BLADES AND NO FEAR. STANDS IN FRONT ALL GAME, AND WITH LONG STRIDE REACHES ANYTHING", lore: "BUILT TO KEEP PEOPLE BACK FROM THE EDGE. IT STILL IS DOING THAT.", hp: 100.0, shield: 55.0, armor: 1.0, radius: 0.45, speed: 3.15, ore: 100, supply: 4, seconds: 20.0, arms: &[Arm { name: "BLADES", damage: 8.0, hits: 2, range: CLOSE, every: 0.86, ..ARM }], ..LATTICE },
    Def { kind: K::Glint, name: "GLINT", about: "QUICK LIGHT LANCES THAT CUT WORKERS AND SWARMS DOWN. RAIDS, SCREENS, NEVER STANDS STILL", lore: "THE LAST THING MANY SKITTERS SEE IS THAT IT IS RATHER PRETTY.", hp: 80.0, shield: 65.0, radius: 0.42, speed: 3.6, ore: 100, flux: 25, supply: 4, seconds: 22.0, needs: &[K::Focus], arms: &[Arm { name: "GLINT", damage: 11.0, versus: LIGHT, bonus: 12.0, range: 4.0, every: 1.2, flight: Flight::Homing(18.0), ..ARM }], ..LATTICE },
    Def { kind: K::Prism, name: "PRISM", about: "WALKS, SHOOTS AT GROUND AND SKY, AND WITH BLINK IS NEVER WHERE YOU AIMED. WEAK FOR ITS PRICE IF IT JUST STANDS THERE", lore: "IT SOLVES A FIGHT THE WAY IT SOLVES EVERYTHING: FROM SEVERAL SIDES AT ONCE.", hp: 90.0, shield: 80.0, armor: 1.0, radius: 0.55, speed: 4.1, sight: 10.0, ore: 125, flux: 50, supply: 4, seconds: 23.0, tags: HEAVY | MECH, needs: &[K::Focus], arms: &[Arm { name: "REFRACTOR", damage: 15.0, versus: HEAVY, bonus: 6.0, range: 6.0, every: 1.2, flight: Flight::Homing(18.0), air: true, ..ARM }], skills: &[Skill::Blink], ..LATTICE },
    Def { kind: K::Warden, name: "WARDEN", about: "ITS DOME EATS SHOTS FROM AFAR. ONE WITH EVERY ARMY MAKES THE REST LAST. CLAWS WALK RIGHT INTO IT", lore: "RAIN DOES NOT FALL ON THEM. NOBODY KNOWS WHETHER THEY ASKED IT TO.", hp: 40.0, shield: 60.0, armor: 1.0, energy: 200.0, radius: 0.42, speed: 3.15, sight: 10.0, ore: 50, flux: 75, supply: 4, seconds: 23.0, needs: &[K::Focus], arms: &[Arm { name: "RAY", damage: 6.0, range: 5.0, every: 0.7, air: true, ..ARM }], skills: &[Skill::Barrier], ..LATTICE },
    Def { kind: K::Shade, name: "SHADE", about: "NOBODY SEES IT WITHOUT THE RIGHT EYES. ONE IN A MINERAL LINE CAN WIN A GAME, AND EVERY LATER MINUTE THEY MUST KEEP LOOKING", lore: "IT WAS THE ERROR IN THE COUNT. THEY FOUND IT USEFUL.", hp: 50.0, shield: 110.0, armor: 1.0, radius: 0.42, speed: 3.9, ore: 125, flux: 125, supply: 4, seconds: 35.0, needs: &[K::Veil], hidden: true, arms: &[Arm { name: "SEVERANCE", damage: 50.0, range: CLOSE, every: 1.2, ..ARM }], ..LATTICE },
    Def { kind: K::Maul, name: "MAUL", about: "TWO HAMMERS FOR ARMORED THINGS. THE REASON NOT TO BUILD ONLY HOWITZERS. SKITTERS DO NOT CARE ABOUT IT", lore: "MADE TO CLOSE THE FAULT BY HAND. IT GOT NEARLY TWO METRES DONE.", hp: 200.0, shield: 120.0, armor: 1.0, radius: 0.8, speed: 3.15, ore: 250, flux: 100, supply: 8, seconds: 39.0, tags: HEAVY | MECH, arms: &[Arm { name: "MASS HAMMER", damage: 23.0, versus: HEAVY, bonus: 30.0, range: 6.0, every: 1.05, flight: Flight::Homing(22.0), ..ARM }], ..LATTICE },
    Def { kind: K::Arc, name: "ARC", about: "THREE LEGS, AND A BEAM THAT SWEEPS A WHOLE LINE OF SMALL THINGS AWAY. ARMOR, MANTIDS AND FLIERS GET TO IT", lore: "ITS SHADOW WAS A CLOCK ONCE. THE VILLAGE STILL SETS ITS WATCHES BY WHERE IT STOOD.", hp: 200.0, shield: 100.0, armor: 1.0, radius: 0.85, speed: 3.15, sight: 10.0, ore: 275, flux: 160, supply: 10, seconds: 54.0, tags: HEAVY | MECH | HUGE, needs: &[K::Crucible], arms: &[Arm { name: "SWEEP", damage: 12.0, hits: 2, versus: LIGHT, bonus: 7.0, range: 7.5, every: 1.05, splash: 1.5, ..ARM }], ..LATTICE },
    Def { kind: K::Lens, name: "LENS", about: "HIDDEN, FLYING, HARMLESS, AND IT SEES EVERYTHING. CHEAPEST WIN IN THE GAME", lore: "YOU HAVE THE FEELING OF BEING WATCHED. YES.", hp: 40.0, shield: 20.0, radius: 0.35, speed: 3.6, sight: 12.0, ore: 25, flux: 75, supply: 2, seconds: 21.0, tags: LIGHT | MECH | AIR, hidden: true, sees_hidden: true, ..LATTICE },
    Def { kind: K::Halo, name: "HALO", about: "A BURNING RING THAT HOVERS OVER ARMORED THINGS UNTIL THEY MELT. FLEES FROM PIKES AND BARBS", lore: "SAINTS WERE PAINTED WITH THEM. THE PAINTERS HAD GOOD EYES.", hp: 140.0, shield: 100.0, radius: 0.7, speed: 4.4, sight: 10.0, ore: 225, flux: 125, supply: 6, seconds: 38.0, tags: HEAVY | MECH | AIR, arms: &[Arm { name: "CORONA", damage: 5.5, versus: HEAVY, bonus: 5.5, range: 4.5, every: 0.42, air: true, ..ARM }], ..LATTICE },
    Def { kind: K::Chorus, name: "CHORUS", about: "THREE MINDS IN ONE FRAME. DISCORD MELTS WHOLE ARMIES THAT STAND TOO CLOSE TOGETHER. DIES IF ANYTHING LOOKS AT IT", lore: "THEY DISAGREED ONCE. THE VALLEY IS STILL GLASS.", hp: 40.0, shield: 50.0, energy: 200.0, radius: 0.45, speed: 2.9, sight: 10.0, ore: 50, flux: 150, supply: 4, seconds: 36.0, needs: &[K::Veil], skills: &[Skill::Storm], ..LATTICE },
    Def { kind: K::Cathedral, name: "CATHEDRAL", about: "A CHOIR OF LIGHT LANCES IN THE SKY. SLOW, PRICELESS, AND THE END OF MOST ARGUMENTS. LANCES AND LAMPREYS WERE MADE FOR IT", lore: "IT RINGS WHEN IT TURNS. THERE IS NO BELL IN IT.", hp: 300.0, shield: 200.0, armor: 2.0, radius: 1.3, speed: 2.4, sight: 12.0, ore: 325, flux: 225, supply: 12, seconds: 64.0, tags: HEAVY | MECH | HUGE | AIR, needs: &[K::Obelisk], arms: &[Arm { name: "LITANY", damage: 6.0, hits: 6, range: 8.0, every: 1.5, flight: Flight::Homing(16.0), air: true, ..ARM }], ..LATTICE },
    // ---- Lattice: buildings ---------------------------------------------------------------
    Def { kind: K::Core, name: "CORE", about: "THE HEART OF A BASE: MAKES MOTES, TAKES IN ORE AND FLUX", lore: "IT IS NOT A BUILDING. IT IS SOMEBODY.", hp: 1000.0, shield: 500.0, size: 5, radius: 2.5, sight: 11.0, ore: 400, feeds: 30, seconds: 71.0, energy: 200.0, makes: &[K::Mote], skills: &[Skill::Quicken], ..CRYSTAL },
    Def { kind: K::Node, name: "NODE", about: "ROOM FOR EIGHT MORE. BUILDINGS ONLY WORK NEAR ONE, AND UNITS CAN BE PROJECTED NEXT TO IT", lore: "THE CORNERS OF THE LATTICE. THERE ARE STILL SOME IN CELLARS, WAITING FOR AN EDGE.", hp: 200.0, shield: 200.0, size: 2, radius: 1.0, ore: 100, feeds: 16, seconds: 18.0, ..CRYSTAL },
    Def { kind: K::Tap, name: "TAP", about: "DRAWS FLUX FROM A VENT. THREE MOTES KEEP IT BUSY", lore: "IT TAKES EXACTLY AS MUCH AS IT NEEDS. IT NEEDS ALL OF IT.", hp: 300.0, shield: 300.0, ore: 75, seconds: 21.0, ..CRYSTAL },
    Def { kind: K::Gate, name: "GATE", about: "PROJECTS UNITS NEXT TO ANY NODE, THEN RESTS. MORE GATES, MORE AT ONCE", lore: "BOTH SIDES OF IT ARE HERE.", hp: 500.0, shield: 500.0, ore: 150, seconds: 42.0, needs: &[K::Node], makes: &[K::Sentinel, K::Glint, K::Prism, K::Warden, K::Shade, K::Chorus], ..CRYSTAL },
    Def { kind: K::Archive, name: "ARCHIVE", about: "MAKES EVERY UNIT BETTER", lore: "EVERYTHING THAT EVER BEAT THEM IS IN THERE, WITH NOTES.", hp: 400.0, shield: 400.0, ore: 150, seconds: 32.0, needs: &[K::Node], studies: &[Study::Arms, Study::Plate, Study::Resonance], ..CRYSTAL },
    Def { kind: K::Focus, name: "FOCUS", about: "LETS GATES PROJECT GLINTS, PRISMS AND WARDENS, AND TEACHES BLINK", lore: "LOOK THROUGH IT AND YOU SEE YOURSELF, SLIGHTLY EARLIER.", hp: 550.0, shield: 550.0, ore: 150, seconds: 36.0, needs: &[K::Gate], studies: &[Study::Blink, Study::Stride], ..CRYSTAL },
    Def { kind: K::Veil, name: "VEIL", about: "LETS GATES PROJECT SHADES AND THE CHORUS", lore: "THERE IS A DOOR IN IT. NO, THERE.", hp: 500.0, shield: 500.0, ore: 150, flux: 125, seconds: 42.0, needs: &[K::Focus], studies: &[Study::Discord], ..CRYSTAL },
    Def { kind: K::Loom, name: "LOOM", about: "WEAVES LENSES, MAULS AND ARCS", lore: "THE THREADS ARE ONE ATOM WIDE AND VERY, VERY SURE OF THEMSELVES.", hp: 450.0, shield: 450.0, ore: 150, flux: 100, seconds: 46.0, needs: &[K::Focus], makes: &[K::Lens, K::Maul, K::Arc], ..CRYSTAL },
    Def { kind: K::Crucible, name: "CRUCIBLE", about: "LETS LOOMS WEAVE ARCS", lore: "WHAT IS IN IT IS NOT HOT. IT ONLY DISAGREES WITH EVERYTHING.", hp: 500.0, shield: 500.0, ore: 150, flux: 150, seconds: 46.0, needs: &[K::Loom], ..CRYSTAL },
    Def { kind: K::Spire, name: "SPIRE", about: "MAKES HALOS AND, WITH AN OBELISK, CATHEDRALS", lore: "IT IS TALLER INSIDE.", hp: 600.0, shield: 600.0, ore: 150, flux: 125, seconds: 43.0, needs: &[K::Focus], makes: &[K::Halo, K::Cathedral], ..CRYSTAL },
    Def { kind: K::Obelisk, name: "OBELISK", about: "LETS SPIRES RAISE CATHEDRALS", lore: "IT POINTS AT WHERE THE STAR USED TO BE.", hp: 500.0, shield: 500.0, ore: 250, flux: 200, seconds: 43.0, needs: &[K::Spire], ..CRYSTAL },
    Def { kind: K::Beamer, name: "BEAMER", about: "A BEAM THAT WATCHES. HITS GROUND AND AIR AND SEES HIDDEN THINGS", lore: "IT HAS GIVEN WARNING. YOU WERE NOT LISTENING AT THAT FREQUENCY.", hp: 150.0, shield: 150.0, size: 2, radius: 1.0, sight: 11.0, ore: 150, seconds: 29.0, needs: &[K::Focus], sees_hidden: true, arms: &[Arm { name: "BEAM", damage: 20.0, range: 7.0, every: 0.9, flight: Flight::Homing(20.0), air: true, ..ARM }], ..CRYSTAL },
    // ---- Wild -----------------------------------------------------------------------------
    Def { kind: K::Crawler, name: "CRAWLER", about: "COMES OUT OF THE FAULT IN CROWDS", lore: "IT IS RUNNING AWAY FROM SOMETHING. YOU ARE IN THE WAY.", hp: 55.0, radius: 0.36, speed: 3.6, ore: 30, supply: 0, arms: &[Arm { name: "BITE", damage: 7.0, range: CLOSE, every: 0.8, ..ARM }], ..WILD },
    Def { kind: K::Husk, name: "HUSK", about: "THROWS STONE FROM AFAR", lore: "THERE IS A MINER'S LAMP IN ITS CHEST. IT IS STILL ON.", hp: 160.0, armor: 1.0, radius: 0.6, speed: 2.6, ore: 90, supply: 0, tags: HEAVY | BIO, arms: &[Arm { name: "STONE", damage: 18.0, range: 5.5, every: 1.8, splash: 0.6, flight: Flight::Lob(12.0), air: true, ..ARM }], ..WILD },
    Def { kind: K::Broodling, name: "FAULT MOTH", about: "FLIES OVER THE WALLS", lore: "DRAWN TO LIGHT. EVERY BASE HAS LIGHT.", hp: 90.0, radius: 0.5, speed: 4.2, ore: 80, supply: 0, tags: LIGHT | BIO | AIR, arms: &[Arm { name: "DUST", damage: 9.0, range: 3.0, every: 1.0, air: true, ..ARM }], ..WILD },
    Def { kind: K::Colossus, name: "FAULT KING", about: "THE LAST THING OUT OF THE DARK", lore: "THE LATTICE HAS A NUMBER FOR IT. THE NUMBER IS ONE.", hp: 2600.0, armor: 3.0, radius: 1.6, speed: 2.0, ore: 1200, supply: 0, tags: HEAVY | BIO | HUGE, arms: &[Arm { name: "FISTS", damage: 60.0, range: 1.2, every: 1.4, splash: 2.2, ..ARM }, Arm { name: "HOWL", damage: 12.0, hits: 3, range: 8.0, every: 2.0, splash: 0.8, flight: Flight::Homing(12.0), ground: false, air: true, ..ARM }], ..WILD },
];

/// What each people can put up, in the order it is shown.
pub fn buildings(p: People) -> &'static [Kind] {
    match p {
        People::Anvil => &[K::Foundry, K::Hab, K::Smelter, K::Muster, K::Armory, K::Shop, K::Skydock, K::Gantry, K::Sentry],
        People::Bloom => &[K::Hive, K::Sporecap, K::Siphon, K::Den, K::Vat, K::Pit, K::Thicket, K::Mantle, K::Aerie, K::Root, K::Spine],
        People::Lattice => &[K::Core, K::Node, K::Tap, K::Gate, K::Archive, K::Focus, K::Veil, K::Loom, K::Crucible, K::Spire, K::Obelisk, K::Beamer],
        People::Wild => &[],
    }
}

/// All units of a people, in the order of the table.
pub fn units(p: People) -> impl Iterator<Item = Kind> {
    Kind::ALL.iter().copied().filter(move |k| k.def().people == p && k.is_unit())
}

/// Where a kind is made: buildings that make it, or the unit it grows from.
pub fn made_by(k: Kind) -> Option<Kind> {
    Kind::ALL.iter().copied().find(|m| m.def().makes.contains(&k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_in_order_and_whole() {
        assert_eq!(DEFS.len(), Kind::ALL.len());
        for (k, d) in Kind::ALL.iter().zip(DEFS) {
            assert_eq!(*k, d.kind);
            assert_eq!(Kind::from_id(k.id()), Some(*k));
            assert!(!d.name.is_empty() && !d.about.is_empty(), "{k:?}");
            if !k.is_land() {
                assert!(!d.lore.is_empty(), "{k:?} has no story");
            }
            assert!(d.makes.len() + d.studies.len() + d.skills.len() <= 12, "{k:?} has more than fits on the card");
        }
        for p in People::ALL {
            assert!(units(p).count() >= 12);
            for u in units(p).filter(|u| *u != Kind::Grub) {
                assert!(made_by(u).is_some(), "{u:?} is never made");
            }
        }
    }
}
