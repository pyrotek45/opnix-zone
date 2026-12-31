//! The nine regions of the stair, and the four places off to the side of it: how each is built, what walks it, what it looks like.

use super::foes::Kind;
use oz_core::model::Paint;

/// How a floor is laid out (see `sim::build`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Small rooms, tight ways between.
    Rooms,
    /// Wide halls, half of them under water.
    Halls,
    /// One half the mirror of the other.
    Mirror,
    /// Winding clearings among trees.
    Wood,
    /// Caves joined to great square shops.
    Foundry,
    /// Streets, and houses to go into.
    Streets,
    /// Long white naves between pillars.
    Naves,
    /// Rings round a shaft, and bridges over it.
    Rings,
    /// Rooms far apart in nothing.
    Islands,
    /// Clearings in deep snow, cabins, and holes in the ice.
    Snow,
    /// Chambers with wet ways between them, and nothing square anywhere.
    Flesh,
    /// Halls full of shelves.
    Stacks,
    /// Tents, lanes and poles with lights strung over them.
    Fair,
}

pub struct Region {
    pub name: &'static str,
    pub about: &'static str,
    pub layout: Layout,
    pub foes: [Kind; 5],
    pub lord: Kind,
    /// Walls, floor, ceiling, and what stands about.
    pub walls: Paint,
    pub floor: Paint,
    pub roof: Paint,
    pub trim: Paint,
    /// The dark between lamps, and the light of the lamps, sRGB.
    pub fog: [f32; 3],
    pub lamp: [f32; 3],
    /// How far one can see (metres), and how much light there is without a lamp.
    pub sight: f32,
    pub glow: f32,
    /// Metres from floor to ceiling, or none under an open dark.
    pub height: Option<f32>,
    /// What the floor's three tablets say.
    pub tablets: [&'static str; 3],
}

pub static REGIONS: [Region; 13] = [
    Region {
        name: "BONE CRYPT", about: "WHERE THE RINGERS ARE KEPT.", layout: Layout::Rooms,
        foes: [Kind::Rattlebone, Kind::BoneArcher, Kind::GraveMoth, Kind::Ghoul, Kind::Handful], lord: Kind::Choirless,
        walls: Paint::Rock, floor: Paint::Slate, roof: Paint::Dark, trim: Paint::Bone,
        fog: [0.030, 0.034, 0.045], lamp: [1.0, 0.72, 0.42], sight: 30.0, glow: 1.0, height: Some(3.4),
        tablets: [
            "HERE LIE THE RINGERS OF LOWMARCH, WHO KEPT THE HOURS. THEY KEEP THEM STILL.",
            "WE CARRIED HER PAST THIS STONE. SHE ASKED US WHAT IT SAID. WE TOLD HER IT SAID NOTHING.",
            "NINE BELLS WERE HUNG BELOW. THE TENTH WAS BROKEN. ASK WHY A TOWN THIS SMALL NEEDS NINE BELLS IT CANNOT HEAR.",
        ],
    },
    Region {
        name: "DROWNED HALLS", about: "THE WATER CAME IN ONE NIGHT. IT WAS LET IN.", layout: Layout::Halls,
        foes: [Kind::Drownling, Kind::EelWisp, Kind::Shellguard, Kind::LampEater, Kind::Veil], lord: Kind::Ferrywife,
        walls: Paint::Slate, floor: Paint::Tile, roof: Paint::Dark, trim: Paint::Shell,
        fog: [0.016, 0.045, 0.052], lamp: [0.62, 0.95, 0.88], sight: 36.0, glow: 1.2, height: Some(5.2),
        tablets: [
            "THE FLOOD WAS NO ACCIDENT. WATER CARRIES SOUND. WE NEEDED IT CARRIED UP.",
            "THE FERRYWIFE ROWED HER ACROSS AND WOULD NOT TAKE THE COIN. THEN SHE WOULD NOT ROW BACK.",
            "A CHILD'S HAND, PRESSED IN THE CLAY. UNDER IT, A NAME. SOMEONE HAS SCRATCHED THE NAME OUT, AND THEN, LATER, TRIED TO SCRATCH IT BACK.",
        ],
    },
    Region {
        name: "VAULT OF STOPPED CLOCKS", about: "EVERY ONE OF THEM STOPPED AT THE SAME MINUTE, BUT ONE.", layout: Layout::Mirror,
        foes: [Kind::CogHound, Kind::BrassSentry, Kind::SparkMite, Kind::Chimer, Kind::LateGuest], lord: Kind::Hourwarden,
        walls: Paint::Copper, floor: Paint::Metal, roof: Paint::Dark, trim: Paint::Gold,
        fog: [0.060, 0.042, 0.022], lamp: [1.0, 0.80, 0.45], sight: 36.0, glow: 1.2, height: Some(5.0),
        tablets: [
            "THE CLOCKWRIGHTS BUILT A WARDEN THAT NEVER SLEEPS, SO THAT SOMEONE ELSE COULD NEVER WAKE.",
            "THE BELL MUST BE STRUCK EACH NIGHT AT NINE. IF IT IS LATE SHE STIRS. IF SHE STIRS SHE CRIES. DO NOT LET IT BE LATE.",
            "MAINTENANCE: OILED THE WARDEN. WOUND THE BELL. HEARD THE CRYING AGAIN. REPORTED IT AS PIPES.",
        ],
    },
    Region {
        name: "MOTHWOOD", about: "A WOOD, UNDER THE GROUND, UNDER A SKY THAT IS NOT ONE.", layout: Layout::Wood,
        foes: [Kind::Bramblewolf, Kind::DustNurse, Kind::OwlKnight, Kind::Rootsnare, Kind::NotADeer], lord: Kind::LanternStag,
        walls: Paint::Leaf, floor: Paint::Shell, roof: Paint::Dark, trim: Paint::Wood,
        fog: [0.022, 0.040, 0.050], lamp: [0.70, 1.0, 0.72], sight: 38.0, glow: 1.5, height: None,
        tablets: [
            "NOBODY PLANTED THIS. SHE DREAMED OF OUTSIDE.",
            "CARVED IN A TREE, AT THE HEIGHT OF A CHILD'S ARM: I CAN SEE THE BIG HOUSE FROM HERE. THEY LEFT THE LAMP ON FOR ME.",
            "THE MOTHS ARE ALL THE LETTERS SHE WOULD HAVE WRITTEN.",
        ],
    },
    Region {
        name: "THE KILNS", about: "WHERE THE BELLS WERE POURED. STILL WARM.", layout: Layout::Foundry,
        foes: [Kind::SlagHulk, Kind::CinderImp, Kind::BellowsMan, Kind::Mouldling, Kind::PouringTick], lord: Kind::Bellfounder,
        walls: Paint::Brick, floor: Paint::Iron, roof: Paint::Dark, trim: Paint::Rust,
        fog: [0.075, 0.026, 0.014], lamp: [1.0, 0.45, 0.20], sight: 34.0, glow: 1.2, height: Some(5.6),
        tablets: [
            "BELL METAL: FOUR PARTS COPPER. ONE PART TIN. ONE THING SHE LOVED.",
            "THE FIRST BELL WE GAVE A DOLL. THE NINTH WE GAVE HER MOTHER'S VOICE. THAT IS WHY THE NINTH IS SO LOW.",
            "THE TENTH CRACKED WHEN WE POURED IT. HE HAD PUT HIS OWN HAND IN. HE SAID, LET IT TAKE FROM ME INSTEAD.",
        ],
    },
    Region {
        name: "LOWMARCH BELOW", about: "YOU KNOW THIS STREET.", layout: Layout::Streets,
        foes: [Kind::Sleepwalker, Kind::Neighbour, Kind::Taxman, Kind::Lamplighter, Kind::LongAunt], lord: Kind::OtherHesk,
        walls: Paint::Cream, floor: Paint::Rock, roof: Paint::Wood, trim: Paint::Wood,
        fog: [0.036, 0.034, 0.060], lamp: [1.0, 0.82, 0.52], sight: 40.0, glow: 1.5, height: None,
        tablets: [
            "THE TOWN AS SHE REMEMBERS IT. THE DOORS ARE TOO TALL. SHE WAS SIX.",
            "NOTICE: THE CHILD WHO LIVED AT THE WARDEN'S HOUSE NEVER LIVED AT THE WARDEN'S HOUSE. BY ORDER.",
            "ON THE BED, A LIST IN HESK'S HAND. THINGS I HAVE FORGOTTEN. IT IS BLANK. IT IS NINE PAGES LONG.",
        ],
    },
    Region {
        name: "SALT CHOIR", about: "THEY SANG SO LONG THEY SET.", layout: Layout::Naves,
        foes: [Kind::SaltNun, Kind::Hymnal, Kind::Choirling, Kind::PillarSaint, Kind::Organist], lord: Kind::Choirmother,
        walls: Paint::Cream, floor: Paint::Tile, roof: Paint::Cream, trim: Paint::Tile,
        fog: [0.150, 0.155, 0.170], lamp: [0.90, 0.95, 1.0], sight: 42.0, glow: 2.4, height: Some(7.5),
        tablets: [
            "THE CHOIR WAS HIRED TO SING SO THAT NO ONE UPSTAIRS WOULD HEAR HER.",
            "VERSE NINE IS NOT TO BE SUNG. VERSE NINE IS HER NAME.",
            "THE CHOIRMOTHER LOST HER VOICE THE DAY SHE LEARNED WHAT IT WAS FOR. SHE SINGS WITH THEIRS.",
        ],
    },
    Region {
        name: "UNRUNG TOWER", about: "A TOWER, UPSIDE DOWN. YOU ARE CLIMBING.", layout: Layout::Rings,
        foes: [Kind::Ropejack, Kind::Gargoyle, Kind::Clapper, Kind::Tongueless, Kind::Spinster], lord: Kind::Mae,
        walls: Paint::Steel, floor: Paint::Planks, roof: Paint::Dark, trim: Paint::Iron,
        fog: [0.020, 0.020, 0.032], lamp: [0.80, 0.74, 1.0], sight: 40.0, glow: 1.1, height: Some(6.5),
        tablets: [
            "IN A HAND YOU KNOW: I CUT THE FIRST TONGUE OUT AND SHE STOPPED CRYING. FOR THE FIRST TIME IN FORTY YEARS SHE STOPPED CRYING. I SAT DOWN ON THE STAIR AND I DID IT FOR HER.",
            "IN A HAND YOU KNOW: HESK SENT ANOTHER ONE. THEY FELL ON THE SECOND FLOOR. I CARRIED THEM UP. THEY WEIGH NOTHING. THEY ALL WEIGH NOTHING.",
            "IN A HAND YOU KNOW: IF YOU ARE READING THIS I DID NOT MANAGE TO KEEP YOU OUT. PLEASE. LET HER SLEEP WITHOUT IT.",
        ],
    },
    Region {
        name: "THE HUSH", about: "", layout: Layout::Islands,
        foes: [Kind::Hushling, Kind::Nothing, Kind::LateShadow, Kind::Hushling, Kind::Everyone], lord: Kind::FirstSleeper,
        walls: Paint::Dark, floor: Paint::Slate, roof: Paint::Dark, trim: Paint::Steel,
        fog: [0.006, 0.006, 0.010], lamp: [0.75, 0.80, 1.0], sight: 46.0, glow: 1.0, height: None,
        tablets: [
            "A BED. A SMALL ONE. THE BLANKET IS TUCKED IN ON ONE SIDE.",
            "WREN.",
            "THE LAMP IN THE BIG HOUSE IS STILL ON.",
        ],
    },
    // Off to the side.
    Region {
        name: "WINTERGLASS", about: "IT HAS BEEN THE SAME NIGHT HERE FOR A LONG WHILE.", layout: Layout::Snow,
        foes: [Kind::RimeWalker, Kind::HarnessDog, Kind::Drifter, Kind::RimeWalker, Kind::NotADeer], lord: Kind::NightNurse,
        walls: Paint::Snow, floor: Paint::Snow, roof: Paint::Dark, trim: Paint::Wood,
        fog: [0.085, 0.110, 0.150], lamp: [1.0, 0.68, 0.36], sight: 46.0, glow: 1.9, height: None,
        tablets: [
            "THE WINTER SHE WAS SICK THEY CARRIED HER TO THE WINDOW TO SEE THE SNOW. SHE WAS NOT LET OUT IN IT.",
            "ON THE GLASS, FROM THE INSIDE, AT THE HEIGHT OF A CHILD'S MOUTH: A BREATH, AND A FACE DRAWN IN IT. IT HAS NOT FADED.",
            "NIGHT LOG. FED THE FIRE AT TWO. FED THE FIRE AT FOUR. CHILD ASLEEP. NO MORE WOOD. DID NOT LIKE TO WAKE ANYONE.",
        ],
    },
    Region {
        name: "THE THROAT", about: "DO NOT TOUCH THE WALLS. THEY LIKE IT.", layout: Layout::Flesh,
        foes: [Kind::Swallowed, Kind::Molar, Kind::BellTongue, Kind::Ghoul, Kind::BellTongue], lord: Kind::SwallowedWord,
        walls: Paint::Flesh, floor: Paint::Flesh, roof: Paint::Flesh, trim: Paint::Bone,
        fog: [0.070, 0.018, 0.020], lamp: [1.0, 0.42, 0.28], sight: 30.0, glow: 1.2, height: Some(4.4),
        tablets: [
            "SET IN THE WALL, LIKE A TOOTH: NINE TONGUES WERE CUT AND THROWN DOWN. SOMETHING HAS TO BE DONE WITH A TONGUE.",
            "SHE WAS TOLD TO SWALLOW IT. SHE WAS A GOOD GIRL. SHE SWALLOWED IT.",
            "IF YOU PUT YOUR EAR TO IT THERE IS ONE WORD, OVER AND OVER, FROM VERY FAR DOWN. IT IS WHAT ONE SAYS WHEN ONE WAKES IN THE DARK AND WANTS SOMEBODY.",
        ],
    },
    Region {
        name: "THE STACKS", about: "EVERYTHING THE TOWN AGREED TO FORGET. IT IS IN ORDER.", layout: Layout::Stacks,
        foes: [Kind::Blot, Kind::Reader, Kind::Bookworm, Kind::Hymnal, Kind::Blot], lord: Kind::KeeperOfNames,
        walls: Paint::Spines, floor: Paint::Planks, roof: Paint::Dark, trim: Paint::Wood,
        fog: [0.040, 0.030, 0.018], lamp: [1.0, 0.80, 0.46], sight: 34.0, glow: 1.2, height: Some(6.4),
        tablets: [
            "A CARD IN A DRAWER. HESK, DAUGHTER OF. THE REST HAS BEEN CUT OUT WITH SMALL SCISSORS, VERY NEATLY, BY SOMEBODY WHO WAS CRYING.",
            "THE MINUTES. MOVED: THAT THERE WAS NEVER A CHILD. SECONDED. ALL IN FAVOUR. ONE CHAIR EMPTY.",
            "A SHELF OF BOOKS FOR SOMEBODY WHO HAS JUST LEARNED TO READ. THEY HAVE ALL BEEN TAKEN OUT NINE THOUSAND TIMES.",
        ],
    },
    Region {
        name: "THE LAST FAIR", about: "IT CAME ONCE A YEAR. SHE COULD HEAR IT FROM HER BED.", layout: Layout::Fair,
        foes: [Kind::Tumbler, Kind::TwinCalf, Kind::BalloonMan, Kind::Tumbler, Kind::Piggyback], lord: Kind::Ringmaster,
        walls: Paint::Awning, floor: Paint::Mud, roof: Paint::Dark, trim: Paint::Planks,
        fog: [0.060, 0.032, 0.052], lamp: [1.0, 0.60, 0.34], sight: 44.0, glow: 1.6, height: None,
        tablets: [
            "ADMIT ONE. THE STUB IS STILL ON IT. SOMEBODY PROMISED, AND BOUGHT IT, AND THEN HAD TO KEEP IT IN A DRAWER.",
            "PAINTED ON THE BACK OF THE SIGN: SHE HAS NEVER SEEN ONE. SHE HAS ONLY HEARD IT THROUGH A WALL. THIS IS WHAT SHE THINKS IT IS.",
            "THE LAST NIGHT OF THE FAIR THE BELLS BEGAN. THE HORSES WENT ON GOING ROUND WITH EVERYBODY ASLEEP ON THEM.",
        ],
    },
];

/// The first of the places off to the side, the number of its first floor less one, and how
/// far apart their numbers are.
const SIDE: u16 = 600;
const APART: u16 = 10;
/// Which floors have a stair to each of them. They are as hard as the floors beside them.
pub const WAYS_ASIDE: [u16; 4] = [4, 10, 16, 22];
/// The hall under the barn.
pub const BARN: u16 = 900;

/// Where the floors of the endless vigil ([`crate::sim::vigil`]) begin. Level `n` of it is
/// `VIGIL + 2n`, and the camp under that level is the floor after; the camp where they gather
/// is the one under level 0.
const VIGIL: u16 = 1000;
/// Every so many levels of it a guardian stands.
pub const VIGIL_LORDS: u16 = 5;
/// How much faster than the stair the vigil goes down: a level `n` is `n + n * n / STEEP` deep.
const STEEP: u32 = 40;

/// The camp where a party gathers before a vigil.
pub const GATHERING: u16 = VIGIL + 1;

/// A level of the vigil, from 1.
pub fn vigil_floor(level: u16) -> u16 {
    VIGIL + level.min((u16::MAX - VIGIL) / 2 - 1) * 2
}

/// Which level of the vigil a floor is; for a camp, the one above it.
pub fn vigil_level(floor: u16) -> Option<u16> {
    (floor >= VIGIL).then(|| (floor - VIGIL) / 2)
}

/// Whether it is one of the camps between the levels of the vigil.
pub fn is_camp(floor: u16) -> bool {
    floor >= VIGIL && !(floor - VIGIL).is_multiple_of(2)
}

/// How deep a level of the vigil is, with nothing to stop it.
fn vigil_depth(level: u16) -> f32 {
    let n = f32::from(level.max(1));
    (n + n * n / STEEP as f32).floor()
}

/// The first floor of one of the places aside.
pub fn aside(which: usize) -> u16 {
    SIDE + which as u16 * APART + 1
}

/// Which of them a floor is in.
pub fn is_aside(floor: u16) -> Option<usize> {
    (SIDE..BARN).contains(&floor).then(|| usize::from((floor - SIDE) / APART).min(WAYS_ASIDE.len() - 1))
}

/// How far down a floor is, for every sum there is.
pub fn depth(floor: u16) -> u16 {
    if let Some(level) = vigil_level(floor) {
        // What a camp sells is for the level below it.
        return vigil_depth(level + u16::from(is_camp(floor))).min(f32::from(SIDE - 1)) as u16;
    }
    match is_aside(floor) {
        Some(k) => WAYS_ASIDE[k] + (floor - SIDE) % APART,
        None if floor == BARN => 12,
        None => floor.max(1),
    }
}

/// Which floor of its region it is, from 0.
pub fn nth(floor: u16) -> u16 {
    if let Some(level) = vigil_level(floor) {
        return level % FLOORS;
    }
    if is_aside(floor).is_some() { ((floor - SIDE) % APART).saturating_sub(1) } else { (floor.max(1) - 1) % FLOORS }
}

/// Where the way down goes. A place aside lets one out on the stair again, a floor farther.
pub fn after(floor: u16) -> u16 {
    if let Some(level) = vigil_level(floor) {
        return if is_camp(floor) { vigil_floor(level + 1) } else { floor + 1 };
    }
    match is_aside(floor) {
        Some(k) if nth(floor) + 1 == FLOORS => WAYS_ASIDE[k] + 1,
        // However deep it goes, it does not run into those.
        _ => if floor < SIDE { (floor + 1).min(SIDE - 1) } else { floor + 1 },
    }
}

/// The floor a region's guardian is on.
pub fn lords_floor(region: usize) -> u16 {
    if region < COUNT { FLOORS * (region as u16 + 1) } else { aside(region - COUNT) + FLOORS - 1 }
}

/// Regions, floors in each, and floors in all before the deep stair.
pub const COUNT: usize = 9;
pub const FLOORS: u16 = 3;
pub const BOTTOM: u16 = COUNT as u16 * FLOORS;

/// Which region a floor (from 1) is in. The deep stair goes round them all again.
pub fn of(floor: u16) -> usize {
    if let Some(k) = is_aside(floor) {
        return COUNT + k;
    }
    // (Which place a level of the vigil is like is for the run to say: `sim::build::arena`.)
    let floor = if floor >= VIGIL { depth(floor) } else { floor };
    let floor = floor.max(1) - 1;
    if floor < BOTTOM { usize::from(floor / FLOORS) } else { usize::from((floor - BOTTOM) / 5 * 4 + floor % 5) % REGIONS.len() }
}

/// Whether a guardian stands on it.
pub fn is_lords(floor: u16) -> bool {
    if let Some(level) = vigil_level(floor) {
        return !is_camp(floor) && level.is_multiple_of(VIGIL_LORDS);
    }
    if is_aside(floor).is_some() {
        return nth(floor) + 1 == FLOORS;
    }
    if floor <= BOTTOM { floor.is_multiple_of(FLOORS) } else { (floor - BOTTOM).is_multiple_of(5) }
}

/// How strong things are on it: the level a delver should be.
pub fn level(floor: u16) -> f32 {
    let depth = vigil_level(floor).map_or_else(|| f32::from(depth(floor)), vigil_depth);
    1.0 + (depth - 1.0) * 1.3
}

/// Things that go through any wall.
pub const WANDERERS: [Kind; 7] = [Kind::Pallbearer, Kind::Candlewight, Kind::HollowSquire, Kind::Stillstone, Kind::HungryChest, Kind::UnmadeBed, Kind::Piggyback];
