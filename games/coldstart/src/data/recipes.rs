//! What can be made: at hand, at a bench, over a fire. And what can be put up.

use super::{skills::Skill, stuff::{Heap, Stuff::*, heap}};
use oz_core::model::Paint;
use serde::{Deserialize, Serialize};

/// Where it can be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Anywhere,
    Bench,
    Fire,
}

/// What comes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Heap(Heap),
    /// A gun of your level, better the better you are at it.
    Gun,
    Blade,
    Plate,
    /// A part for a gun, that goes on one of yours.
    Fit,
}

/// One thing to be made.
pub struct Recipe {
    pub name: &'static str,
    pub place: Place,
    pub skill: Skill,
    pub level: u8,
    pub takes: &'static [Heap],
    pub gives: Made,
}

const fn r(name: &'static str, place: Place, skill: Skill, level: u8, takes: &'static [Heap], gives: Made) -> Recipe {
    Recipe { name, place, skill, level, takes, gives }
}

use Place::*;
use Skill::{Cooking, Craft};

/// All of them, in the order they are listed.
pub static RECIPES: [Recipe; 26] = [
    r("PATCH KIT", Anywhere, Craft, 0, &[heap(Cloth, 2), heap(Wire, 1)], Made::Heap(heap(Patch, 1))),
    r("FLARE", Anywhere, Craft, 0, &[heap(Chems, 1), heap(Cloth, 1)], Made::Heap(heap(Flare, 2))),
    r("FIREBOMB", Anywhere, Craft, 1, &[heap(Fuel, 1), heap(Cloth, 1)], Made::Heap(heap(Firebomb, 1))),
    r("LIGHT ROUNDS", Anywhere, Craft, 0, &[heap(Scrap, 5)], Made::Heap(heap(Light, 24))),
    r("SHELLS", Anywhere, Craft, 0, &[heap(Scrap, 5), heap(Cloth, 1)], Made::Heap(heap(Shell, 10))),
    r("HEAVY ROUNDS", Anywhere, Craft, 0, &[heap(Scrap, 5), heap(Chems, 1)], Made::Heap(heap(Heavy, 18))),
    r("ENERGY CELLS", Anywhere, Craft, 0, &[heap(Battery, 1), heap(Scrap, 3)], Made::Heap(heap(Cell, 30))),
    r("PIPE BOMB", Bench, Craft, 1, &[heap(Scrap, 3), heap(Chems, 1), heap(Wire, 1)], Made::Heap(heap(Pipebomb, 1))),
    r("ROCKET", Bench, Craft, 3, &[heap(Scrap, 6), heap(Chems, 3), heap(Wire, 2)], Made::Heap(heap(Rocket, 1))),
    r("MUSIC BOX", Bench, Craft, 1, &[heap(Scrap, 2), heap(Wire, 2)], Made::Heap(heap(MusicBox, 1))),
    r("SURGE", Bench, Craft, 1, &[heap(Battery, 1), heap(Chems, 2)], Made::Heap(heap(Surge, 1))),
    r("BATTERY", Bench, Craft, 0, &[heap(Scrap, 3), heap(Chems, 1), heap(Wire, 1)], Made::Heap(heap(Battery, 1))),
    r("CAR PARTS", Bench, Skill::Engines, 0, &[heap(Scrap, 6), heap(Wire, 1)], Made::Heap(heap(Parts, 2))),
    r("BOARDS FROM SCRAP", Anywhere, Craft, 0, &[heap(Scrap, 3)], Made::Heap(heap(Wood, 3))),
    r("MELEE WEAPON", Bench, Craft, 0, &[heap(Scrap, 10), heap(Cloth, 2)], Made::Blade),
    r("ARMOR", Bench, Craft, 0, &[heap(Scrap, 12), heap(Cloth, 6)], Made::Plate),
    r("GUN ATTACHMENT", Bench, Craft, 1, &[heap(Scrap, 8), heap(Wire, 2), heap(Parts, 1)], Made::Fit),
    r("A GUN OF YOUR OWN", Bench, Craft, 2, &[heap(Scrap, 20), heap(Wire, 4), heap(Parts, 2)], Made::Gun),
    r("MUSHROOM SKEWER", Fire, Cooking, 0, &[heap(Shroom, 2)], Made::Heap(heap(Skewer, 1))),
    r("HOT CHOCOLATE", Fire, Cooking, 0, &[heap(Syrup, 1)], Made::Heap(heap(Cocoa, 1))),
    r("STEW", Fire, Cooking, 0, &[heap(Tin, 1), heap(Shroom, 1)], Made::Heap(heap(Stew, 1))),
    r("STEW FOR EVERYONE", Fire, Cooking, 2, &[heap(Tin, 2), heap(Shroom, 2), heap(Grain, 1)], Made::Heap(heap(Stew, 4))),
    r("BREAD", Fire, Cooking, 0, &[heap(Grain, 3)], Made::Heap(heap(Bread, 1))),
    r("CHOCOLATE BREAD", Fire, Cooking, 2, &[heap(Grain, 3), heap(Syrup, 1)], Made::Heap(heap(Bread, 3))),
    r("BIG THERMOS", Fire, Cooking, 1, &[heap(Tin, 2), heap(Shroom, 2), heap(Syrup, 1)], Made::Heap(heap(Thermos, 1))),
    r("SPARE FUSE", Bench, Craft, 2, &[heap(Battery, 2), heap(Wire, 2), heap(Chems, 1)], Made::Heap(heap(Fuse, 1))),
];

/// What can be put up, anywhere there is room for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Works {
    Wall, Doorway, Window, Floor, Steps, Roof, Fence,
    Fire, Bench, Cot, Chest, Lamp, Generator, Dummy, Guitar, Spikes, Turret, Radio, Rug, Planter,
    Stall, Speaker,
}

/// All there is to know of one.
pub struct WorksFacts {
    pub name: &'static str,
    pub about: &'static str,
    pub takes: &'static [Heap],
    pub health: f32,
    pub paint: Paint,
    /// Half its size, facing north.
    pub half: [f32; 3],
    /// It is walked through, or on.
    pub solid: bool,
}

const fn w(name: &'static str, about: &'static str, takes: &'static [Heap], health: f32, paint: Paint, half: [f32; 3], solid: bool) -> WorksFacts {
    WorksFacts { name, about, takes, health, paint, half, solid }
}

static WORKS: [WorksFacts; 22] = [
    w("WALL", "TWO METRES OF IT.", &[heap(Wood, 4)], 260.0, Paint::Wood, [1.0, 1.4, 0.1], true),
    w("DOORWAY", "A WALL WITH A DOOR IN IT. IT OPENS FOR YOU AND NOT FOR THEM.", &[heap(Wood, 5), heap(Scrap, 1)], 200.0, Paint::Oak, [1.0, 1.4, 0.1], true),
    w("WINDOW WALL", "SHOOT OUT OF IT.", &[heap(Wood, 3), heap(Scrap, 1)], 180.0, Paint::Wood, [1.0, 0.5, 0.1], true),
    w("FLOOR", "TWO METRES SQUARE. OR A ROOF, IF YOU ARE UNDER IT.", &[heap(Wood, 3)], 200.0, Paint::Planks, [1.0, 0.08, 1.0], true),
    w("STEPS", "UP.", &[heap(Wood, 5)], 200.0, Paint::Wood, [1.0, 1.4, 1.0], true),
    w("ROOF", "KEEPS THE SKY OFF.", &[heap(Scrap, 4)], 200.0, Paint::Metal, [1.0, 0.06, 1.0], true),
    w("FENCE", "SLOWS THEM DOWN.", &[heap(Wood, 2)], 120.0, Paint::Wood, [1.0, 0.55, 0.06], true),
    w("CAMPFIRE", "WARMTH, LIGHT, SUPPER, AND EVERYTHING KNOWS WHERE YOU ARE.", &[heap(Wood, 2)], 60.0, Paint::Burnt, [0.45, 0.2, 0.45], false),
    w("WORKBENCH", "FOR MAKING, MENDING AND TAKING APART.", &[heap(Wood, 4), heap(Scrap, 4)], 160.0, Paint::Oak, [0.9, 0.5, 0.4], true),
    w("COT", "SLEEP UNTIL THE BLACK HAS GONE BY. WAKE UP HERE IF YOU DO NOT.", &[heap(Wood, 3), heap(Cloth, 4)], 100.0, Paint::Canvas, [0.45, 0.25, 0.95], true),
    w("CHEST", "WHAT IS IN IT IS EVERYBODY'S.", &[heap(Wood, 4), heap(Scrap, 2)], 160.0, Paint::Walnut, [0.5, 0.35, 0.35], true),
    w("LAMP", "PUT IT OUT BEFORE THE SIREN.", &[heap(Scrap, 2), heap(Wire, 1)], 40.0, Paint::Glow, [0.12, 0.8, 0.12], false),
    w("GENERATOR", "KEEPS A PLACE WARM, FEEDS YOU, AND CAN BE HEARD.", &[heap(Scrap, 10), heap(Parts, 3), heap(Wire, 3)], 160.0, Paint::Mustard, [0.55, 0.45, 0.35], true),
    w("PRACTICE DUMMY", "HIT IT. YOU GET BETTER, AND IT DOES NOT MIND.", &[heap(Wood, 2), heap(Cloth, 3)], 9999.0, Paint::Canvas, [0.3, 0.9, 0.3], false),
    w("GUITAR ON A STAND", "FOUR STRINGS OF SIX. EVERYBODY WHO HEARS IT FEELS BETTER.", &[heap(Wood, 3), heap(Wire, 3)], 40.0, Paint::Oak, [0.25, 0.6, 0.2], false),
    w("SPIKES", "THEY WALK STRAIGHT ONTO THEM.", &[heap(Scrap, 5)], 140.0, Paint::Rust, [0.9, 0.2, 0.9], false),
    w("TURRET", "EATS LIGHT ROUNDS FROM THE NEAREST CHEST.", &[heap(Scrap, 16), heap(Parts, 3), heap(Wire, 5)], 160.0, Paint::Gunmetal, [0.35, 0.6, 0.35], true),
    w("RADIO", "SOMEBODY IS STILL OUT THERE. ASK IT WHERE.", &[heap(Scrap, 5), heap(Wire, 4), heap(Battery, 1)], 60.0, Paint::Walnut, [0.35, 0.3, 0.25], true),
    w("RUG", "IT PULLS THE ROOM TOGETHER.", &[heap(Cloth, 4)], 30.0, Paint::Rose, [1.0, 0.02, 0.7], false),
    w("PLANTER", "MUSHROOMS, EVERY MORNING.", &[heap(Wood, 3), heap(Grain, 1)], 60.0, Paint::Mud, [0.7, 0.25, 0.4], true),
    w("STALL", "SELLS WHILE YOU ARE OUT. A GOOD HOME ROUND IT SELLS MORE.", &[heap(Wood, 8), heap(Cloth, 4), heap(Parts, 1)], 160.0, Paint::Coral, [1.0, 0.5, 0.45], true),
    w("LOUDSPEAKER", "CALL THEM TO YOUR OWN WALLS. HOLD FIVE WAVES FOR A PRIZE.", &[heap(Scrap, 8), heap(Wire, 4), heap(Battery, 2)], 400.0, Paint::Iron, [0.2, 1.3, 0.2], true),
];

impl Works {
    #[rustfmt::skip]
    pub const ALL: [Works; 22] = [
        Self::Wall, Self::Doorway, Self::Window, Self::Floor, Self::Steps, Self::Roof, Self::Fence,
        Self::Fire, Self::Bench, Self::Cot, Self::Chest, Self::Lamp, Self::Generator, Self::Dummy, Self::Guitar, Self::Spikes, Self::Turret, Self::Radio, Self::Rug, Self::Planter,
        Self::Stall, Self::Speaker,
    ];
    /// It makes a place a home: one of each counts.
    pub fn cosy(self) -> bool {
        matches!(self, Self::Fire | Self::Bench | Self::Cot | Self::Chest | Self::Lamp | Self::Generator | Self::Dummy | Self::Guitar | Self::Radio | Self::Rug | Self::Planter)
    }
    pub fn facts(self) -> &'static WorksFacts {
        &WORKS[self as usize]
    }
}

/// What one board over a door or a window takes: a board. A night's shelter has to be easy to come by.
pub const BOARD_PRICE: Heap = heap(Wood, 1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_costs_something_and_is_in_order() {
        for (i, w) in Works::ALL.iter().enumerate() {
            assert_eq!(*w as usize, i);
            assert!(!w.facts().takes.is_empty());
        }
        assert!(RECIPES.iter().all(|r| !r.takes.is_empty()));
    }
}
