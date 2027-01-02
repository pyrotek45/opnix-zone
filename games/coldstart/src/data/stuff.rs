//! What comes in heaps: what is burned, built with, shot, eaten and thrown.

use oz_core::model::Paint;
use serde::{Deserialize, Serialize};

/// Everything that is counted rather than looked at one by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Stuff {
    Scrap, Wood, Cloth, Wire, Chems, Parts, Battery, Fuel,
    Light, Heavy, Shell, Cell, Rocket,
    Tin, Shroom, Grain, Syrup,
    Stew, Bread, Cocoa, Skewer,
    Patch, Surge, Flare, Firebomb, Pipebomb, MusicBox,
    Token,
    Ember,
    Ticket, Thermos, Fuse,
}

/// How many kinds of [`Stuff`] there are.
pub const KINDS: usize = 32;

/// What sort of thing it is, which is what it can be used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// Things are made of it.
    Material,
    Ammo,
    /// Cooked from, and hardly worth eating as it is.
    Raw,
    Meal,
    /// Mends the one who uses it.
    Aid,
    Thrown,
    Money,
    /// Nobody buys it, and it goes into no chest.
    Sun,
    /// Takes whoever has it somewhere.
    Ride,
}

/// What it does to whoever eats it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Eaten {
    pub charge: f32,
    pub warmth: f32,
    pub health: f32,
    /// Seconds of steadier hands and quicker breath afterwards.
    pub cheer_seconds: f32,
}

/// All there is to know of one kind.
pub struct Facts {
    pub name: &'static str,
    pub about: &'static str,
    pub sort: Sort,
    pub kilograms: f32,
    pub worth: u32,
    pub paint: Paint,
    pub eaten: Eaten,
}

const NOTHING: Eaten = Eaten { charge: 0.0, warmth: 0.0, health: 0.0, cheer_seconds: 0.0 };

const fn of(name: &'static str, about: &'static str, sort: Sort, kilograms: f32, worth: u32, paint: Paint) -> Facts {
    Facts { name, about, sort, kilograms, worth, paint, eaten: NOTHING }
}

const fn food(name: &'static str, about: &'static str, sort: Sort, worth: u32, paint: Paint, eaten: Eaten) -> Facts {
    Facts { name, about, sort, kilograms: 0.15, worth, paint, eaten }
}

use Sort::*;

static FACTS: [Facts; KINDS] = [
    of("SCRAP", "PLATE AND BOLTS. HALF OF EVERYTHING IS MADE OF IT.", Material, 0.1, 1, Paint::Rust),
    of("BOARDS", "FOR WINDOWS, WALLS AND FIRES. ANY TREE HAS MORE: HIT IT.", Material, 0.2, 1, Paint::Wood),
    of("CLOTH", "CURTAINS, COATS, SEAT COVERS.", Material, 0.05, 1, Paint::Linen),
    of("WIRE", "PULLED OUT OF WALLS.", Material, 0.05, 2, Paint::Copper),
    of("CHEMICALS", "WHATEVER WAS UNDER THE SINK.", Material, 0.1, 2, Paint::Teal),
    of("CAR PARTS", "BELTS, PLUGS, HOSES. A CAR EATS THEM.", Material, 0.4, 5, Paint::Metal),
    of("BATTERY", "STILL HOLDS SOMETHING. FEEDS YOU, A LAMP OR AN ENGINE.", Material, 0.25, 6, Paint::Mustard),
    of("FUEL", "A LITRE OF IT. SMELLS OF SUMMER.", Material, 0.35, 4, Paint::Red),
    of("LIGHT ROUNDS", "PISTOLS AND SMALL GUNS.", Ammo, 0.005, 1, Paint::Gold),
    of("HEAVY ROUNDS", "RIFLES AND WHAT IS LARGER.", Ammo, 0.01, 2, Paint::Copper),
    of("SHELLS", "SHOTGUNS.", Ammo, 0.015, 3, Paint::Red),
    of("ENERGY CELLS", "WHAT MERIDIAN GUNS DRINK.", Ammo, 0.01, 2, Paint::Aether),
    of("ROCKETS", "ONE EACH. THINK FIRST.", Ammo, 0.3, 14, Paint::Olive),
    food("CANNED FOOD", "NO LABEL. THAT IS HALF THE FUN. GOOD COLD, BETTER IN A STEW.", Raw, 3, Paint::Metal, Eaten { charge: 24.0, health: 4.0, ..NOTHING }),
    food("MUSHROOMS", "THEY LIKE IT WITHOUT A SUN.", Raw, 2, Paint::Bone, Eaten { charge: 6.0, ..NOTHING }),
    food("FLOUR", "FROM THE LAST HARVEST ANYBODY HAD.", Raw, 2, Paint::Sand, Eaten { charge: 4.0, ..NOTHING }),
    food("CHOCOLATE", "SWEET, BLACK, AND IT NEVER WENT OFF.", Raw, 3, Paint::Walnut, Eaten { charge: 16.0, ..NOTHING }),
    food("STEW", "NOBODY KNOWS WHY THEY LEFT YOU A TONGUE. THIS IS WHY.", Meal, 12, Paint::Rust, Eaten { charge: 45.0, warmth: 40.0, health: 20.0, cheer_seconds: 240.0 }),
    food("BREAD", "THE SMELL ALONE.", Meal, 9, Paint::Ochre, Eaten { charge: 40.0, warmth: 15.0, health: 8.0, cheer_seconds: 180.0 }),
    food("HOT CHOCOLATE", "HOLD IT IN BOTH HANDS FIRST.", Meal, 7, Paint::Oak, Eaten { charge: 12.0, warmth: 65.0, health: 5.0, cheer_seconds: 200.0 }),
    food("MUSHROOM SKEWER", "BURNED ON ONE SIDE, AS IT SHOULD BE.", Meal, 6, Paint::Coral, Eaten { charge: 28.0, warmth: 22.0, health: 8.0, cheer_seconds: 90.0 }),
    of("PATCH KIT", "TAPE, SOLDER, A STEADY HAND. MENDS YOU SLOWLY.", Aid, 0.15, 8, Paint::White),
    of("SURGE", "STRAIGHT INTO THE COLLAR. MENDS YOU AT ONCE.", Aid, 0.1, 18, Paint::Coral),
    of("FLARE", "LIGHT, AND EVERYTHING LOOKS AT IT INSTEAD OF YOU.", Thrown, 0.1, 5, Paint::Red),
    of("FIREBOMB", "A BOTTLE, A RAG. THE FLOOR BURNS.", Thrown, 0.2, 9, Paint::Spark),
    of("PIPE BOMB", "SHORT FUSE.", Thrown, 0.25, 11, Paint::Iron),
    of("MUSIC BOX", "WIND IT AND THROW IT. THEY ALL REMEMBER THE TUNE.", Thrown, 0.2, 12, Paint::Gold),
    of("TOKENS", "TRAM TOKENS. EVERYBODY STILL TAKES THEM.", Money, 0.0, 1, Paint::Gold),
    of("EMBER", "A PIECE OF THE SUN FOR THE GREAT FIRE. EVERYTHING SEES YOU.", Sun, 1.5, 0, Paint::Spark),
    of("NIGHT TRAM TICKET", "ONE RIDE TO A FRIEND OR A KNOWN PLACE. TAKES WHO IS CLOSE ALONG.", Ride, 0.01, 26, Paint::Teal),
    of("BIG THERMOS", "SOUP FOR EVERYBODY NEAR YOU. ALL OF YOU ARE AS GOOD AS NEW.", Aid, 0.5, 30, Paint::Mustard),
    of("SPARE FUSE", "GETS EVERY FALLEN FRIEND UP. ALONE IT GETS YOU UP, ONCE.", Aid, 0.1, 34, Paint::Aether),
];

impl Stuff {
    #[rustfmt::skip]
    pub const ALL: [Stuff; KINDS] = [
        Self::Scrap, Self::Wood, Self::Cloth, Self::Wire, Self::Chems, Self::Parts, Self::Battery, Self::Fuel,
        Self::Light, Self::Heavy, Self::Shell, Self::Cell, Self::Rocket,
        Self::Tin, Self::Shroom, Self::Grain, Self::Syrup,
        Self::Stew, Self::Bread, Self::Cocoa, Self::Skewer,
        Self::Patch, Self::Surge, Self::Flare, Self::Firebomb, Self::Pipebomb, Self::MusicBox,
        Self::Token, Self::Ember, Self::Ticket, Self::Thermos, Self::Fuse,
    ];

    pub fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.facts().name
    }
    /// What the item button can be set to: everything used straight from the belt.
    pub fn handy(self) -> bool {
        matches!(self.facts().sort, Sort::Aid | Sort::Thrown | Sort::Meal) || matches!(self, Self::Tin | Self::Syrup)
    }
}

/// So much of something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heap {
    pub what: Stuff,
    pub many: u16,
}

/// Shorthand for the tables.
pub const fn heap(what: Stuff, many: u16) -> Heap {
    Heap { what, many }
}

/// How rare a thing is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rare {
    #[default]
    Plain,
    Good,
    Fine,
    Great,
    /// There is one of it, and it has a name.
    Storied,
    /// These three nobody simply finds: what is great leaves them, and what is hard to do pays with them.
    Mythic,
    Starfallen,
    Impossible,
}

impl Rare {
    pub const ALL: [Rare; 8] = [Rare::Plain, Rare::Good, Rare::Fine, Rare::Great, Rare::Storied, Rare::Mythic, Rare::Starfallen, Rare::Impossible];

    pub fn name(self) -> &'static str {
        ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY", "MYTHIC", "STARFALLEN", "IMPOSSIBLE"][self as usize]
    }
    /// How much more it does than a plain one.
    pub fn times(self) -> f32 {
        [1.0, 1.14, 1.32, 1.55, 1.85, 2.2, 2.65, 3.2][self as usize]
    }
    /// How much larger the magazine is of a gun that nobody simply finds, and how much quicker and steadier it is.
    pub fn grace(self) -> f32 {
        match self { Rare::Mythic => 1.12, Rare::Starfallen => 1.25, Rare::Impossible => 1.4, _ => 1.0 }
    }
    /// Its color on the screen and in the light over it (sRGB, 0 to 255).
    pub fn ink(self) -> [u8; 3] {
        [[208, 202, 190], [112, 210, 120], [92, 160, 250], [192, 112, 250], [255, 172, 56], [255, 84, 100], [110, 245, 232], [255, 120, 236]][self as usize]
    }
    pub fn paint(self) -> Paint {
        [Paint::White, Paint::Green, Paint::Blue, Paint::Violet, Paint::Glow, Paint::Red, Paint::Aether, Paint::White][self as usize]
    }
    /// What something great leaves, or something hard pays: from EPIC on. `hard` is 1 for the least of them, and goes up.
    pub fn spoils(chance: f32, hard: f32) -> Self {
        // How often each is there at 1, beside the one before; each is so much more often there the harder it was.
        let all = [(Rare::Great, 1.0), (Rare::Storied, 0.5), (Rare::Mythic, 0.16), (Rare::Starfallen, 0.035), (Rare::Impossible, 0.006)];
        let share = |n: usize| all[n].1 * hard.max(0.5).powi(n as i32);
        let mut left = chance * (0..all.len()).map(share).sum::<f32>();
        for (n, (rare, _)) in all.iter().enumerate() { left -= share(n); if left <= 0.0 { return *rare } }
        Rare::Impossible
    }
    /// Rolls one. `luck` begins at 1 and goes up with how far out it is found and with skill.
    pub fn roll(chance: f32, luck: f32) -> Self {
        // Shares of all that is found, rarest first.
        let shares = [(Rare::Storied, 0.006), (Rare::Great, 0.035), (Rare::Fine, 0.12), (Rare::Good, 0.34)];
        let mut from = 0.0;
        for (rare, share) in shares {
            from += (share * luck.max(0.1)).min(0.45);
            if chance < from {
                return rare;
            }
        }
        Rare::Plain
    }
}

/// What a hit leaves behind besides the hole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Element {
    #[default]
    None,
    /// Burns on.
    Fire,
    /// Jumps to the next one, and stops them short.
    Shock,
    /// Eats plate.
    Acid,
    /// Slows, and what is slow enough shatters.
    Frost,
}

impl Element {
    pub const REAL: [Element; 4] = [Element::Fire, Element::Shock, Element::Acid, Element::Frost];

    pub fn name(self) -> &'static str {
        ["", "FIRE", "SHOCK", "ACID", "FROST"][self as usize]
    }
    pub fn rgb(self) -> [f32; 3] {
        [[1.0, 0.86, 0.6], [1.0, 0.46, 0.12], [0.45, 0.72, 1.0], [0.55, 1.0, 0.25], [0.70, 0.95, 1.0]][self as usize]
    }
    pub fn paint(self) -> Paint {
        [Paint::Glow, Paint::Spark, Paint::Blue, Paint::Green, Paint::Aether][self as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_where_it_says_it_is() {
        for (i, s) in Stuff::ALL.iter().enumerate() {
            assert_eq!(*s as usize, i);
        }
        assert_eq!(Stuff::Token.name(), "TOKENS");
        assert_eq!(Stuff::Stew.facts().sort, Sort::Meal);
    }

    #[test]
    fn rare_things_are_rare_and_luck_helps() {
        let count = |luck: f32| (0..1000).filter(|i| Rare::roll(*i as f32 / 1000.0, luck) >= Rare::Fine).count();
        assert!(count(1.0) > 100 && count(1.0) < 220);
        assert!(count(2.0) > count(1.0));
    }
}
