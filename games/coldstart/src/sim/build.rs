//! Houses, flats, offices and hotels: walls with doors and windows in them, rooms one can always
//! get to, stairs that go all the way up, and what stands in the rooms.

use super::chunk::{Chunk, Gate, Hold, Holds, Home, Lamp, Layer, Station};
use crate::data::stuff::Rare;
use glam::{Quat, Vec2, Vec3};
use oz_core::{model::{Anim, BlockModel, Paint, Part, Shape}, rng::Rng};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI};

/// What a house was for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Sort { House, Cabin, Flats, Shop, Diner, Garage, Warehouse, Barn, Offices, Hotel, Clinic, Home }

impl Sort {
    fn storey(self) -> f32 {
        match self { Sort::Warehouse | Sort::Barn => 5.2, Sort::Garage => 3.8, _ => 3.2 }
    }
    /// Its wooden and has a pitched roof.
    fn pitched(self) -> bool {
        matches!(self, Sort::House | Sort::Cabin | Sort::Barn | Sort::Home)
    }
    pub fn tower(self) -> bool {
        matches!(self, Sort::Offices | Sort::Hotel)
    }
}

/// Where a house goes, and what it is.
pub struct Plan {
    /// Its corners on the ground, in the chunk's own metres.
    pub min: Vec2,
    pub max: Vec2,
    pub base: f32,
    pub floors: u8,
    pub sort: Sort,
    /// Which way its front looks, in quarter turns: 0 is toward -z.
    pub front: u8,
    pub name: String,
}

const WALL: f32 = 0.24;
const INNER: f32 = 0.14;
/// How wide the part of a floor with the stairs in it is, and one flight of them.
const HALL: f32 = 3.4;
const FLIGHT: f32 = 1.5;
/// How far along one flight goes.
pub const RUN: f32 = 5.4;
/// How far up a flight its hole begins: before a head would reach the ceiling.
const HEADROOM: f32 = 0.8;
const DOOR_HALF: f32 = 0.6;
const DOOR_TALL: f32 = 2.25;
const SILL: f32 = 0.95;
const PARAPET: f32 = 0.95;
/// The middle of a door or a window, and how many metres round it nothing stands.
type Way = (Vec2, f32);
/// Metres past the edge of a window to the nearest thing.
const PANE_FREE: f32 = 0.12;
/// Metres from the middle of a door to the nearest thing.
const WAY_FREE: f32 = 1.3;
/// Metres a stair reaches down past the one under it.
const TREAD: f32 = 0.06;
/// How thick the board of a tread is, how wide the side of a stair, and how far that reaches over and under the treads.
const BOARD: f32 = 0.05;
const RAIL: f32 = 0.06;
const SIDE_TALL: f32 = 0.82;
const SIDE_BELOW: f32 = 0.14;
/// What each part of a stair is painted with.
struct StairPaints { tread: Paint, riser: Paint, edge: Paint, panel: Paint, rail: Paint }
impl StairPaints {
    fn of(sort: Sort) -> Self {
        match sort {
            Sort::House | Sort::Home | Sort::Cabin | Sort::Barn => Self { tread: Paint::Oak, riser: Paint::Cream, edge: Paint::Wood, panel: Paint::Ivory, rail: Paint::Walnut },
            Sort::Hotel => Self { tread: Paint::Carpet, riser: Paint::Walnut, edge: Paint::Copper, panel: Paint::Walnut, rail: Paint::Copper },
            _ => Self { tread: Paint::Concrete, riser: Paint::Slate, edge: Paint::Mustard, panel: Paint::Steel, rail: Paint::Dark },
        }
    }
}
/// In how many steps a gable goes up under its roof.
const GABLE_STEPS: usize = 12;
/// How far a pitched roof reaches over its walls, and how high its steps are at most.
const EAVES: f32 = 0.45;
const ROOF_STEP: f32 = 0.38;
/// How far before the foot of a flight, and how far up it, the black grows that shuts one (m): so far that nobody gets over the rail behind it.
const GROWS: (f32, f32) = (0.15, 2.3);
/// Where the first flight begins, from the front.
const FIRST_FLIGHT: f32 = 2.0;

/// A house's own directions: `u` along its front, `v` into it.
struct Frame {
    min: Vec2,
    max: Vec2,
    front: u8,
}

impl Frame {
    fn size(&self) -> Vec2 {
        let s = self.max - self.min;
        if self.front.is_multiple_of(2) { s } else { Vec2::new(s.y, s.x) }
    }
    fn at(&self, p: Vec2) -> Vec2 {
        match self.front {
            0 => self.min + p,
            1 => Vec2::new(self.max.x - p.y, self.min.y + p.x),
            2 => self.max - p,
            _ => Vec2::new(self.min.x + p.y, self.max.y - p.x),
        }
    }
    fn rect(&self, a: Vec2, b: Vec2) -> (Vec2, Vec2) {
        let (p, q) = (self.at(a), self.at(b));
        (p.min(q), p.max(q))
    }
    fn dir(&self, d: Vec2) -> Vec2 {
        self.at(d) - self.at(Vec2::ZERO)
    }
}

impl Thing {
    /// A room has one of it, however large the room is.
    fn single(self) -> bool {
        matches!(self, Thing::Fridge | Thing::Stove | Thing::Till | Thing::Television | Thing::Tub | Thing::Piano | Thing::Toolbox | Thing::Safe | Thing::Rack | Thing::Bench | Thing::GunSafe | Thing::PartsRack | Thing::Engine | Thing::Vending | Thing::Suitcase)
    }
}

/// What a room is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum Room { Kitchen, Bedsit, Canteen, Bedroom, Living, Bath, Office, Shop, Diner, Store, Workshop, Ward, Lobby, Hay }

/// What stands in rooms.
#[derive(Clone, Copy, PartialEq, Eq)]
#[rustfmt::skip]
enum Thing { Fridge, Stove, Counter, Table, Bed, Wardrobe, Drawers, Sofa, Television, Shelf, Tub, Cabinet, Desk, Locker, Till, Crate, Bench, Toolbox, Safe, Piano, Plant, Hay, Rack, Bin, Guitar, Radio, GunSafe, PartsRack, Engine, Tyres, Vending, Suitcase }

struct Facts {
    /// Wide, high and deep.
    size: Vec3,
    holds: Option<Holds>,
    station: Option<Station>,
}

impl Thing {
    /// What of it can be used besides being looked into: a new thing has to say so here.
    fn touched(self) -> Option<super::super::data::touch::Touchy> {
        use super::super::data::touch::Touchy as T;
        match self {
            Thing::Fridge => Some(T::Fridge), Thing::Wardrobe | Thing::Locker | Thing::Rack => Some(T::Wardrobe), Thing::Drawers | Thing::Desk => Some(T::Drawers), Thing::Cabinet => Some(T::Cabinet), Thing::Counter => Some(T::Counter), Thing::Table => Some(T::Table), Thing::Sofa => Some(T::Sofa), Thing::Television => Some(T::Television),
            Thing::Shelf => Some(T::Shelf), Thing::Tub => Some(T::Tub), Thing::Crate | Thing::Toolbox => Some(T::Box), Thing::Till => Some(T::Till), Thing::Plant => Some(T::Plant), Thing::Hay => Some(T::Hay), Thing::Bin => Some(T::Basket),
            Thing::PartsRack => Some(T::Shelf), Thing::Suitcase => Some(T::Box),
            // Cooked on, slept in, worked at, played or cracked: they have a button of their own.
            Thing::Stove | Thing::Bed | Thing::Bench | Thing::Safe | Thing::Piano | Thing::Guitar | Thing::Radio | Thing::GunSafe | Thing::Engine | Thing::Tyres | Thing::Vending => None,
        }
    }
    fn facts(self) -> Facts {
        let f = |w: f32, h: f32, d: f32| Facts { size: Vec3::new(w, h, d), holds: None, station: None };
        let holds = |k: Holds, f: Facts| Facts { holds: Some(k), ..f };
        let does = |s: Station, f: Facts| Facts { station: Some(s), ..f };
        match self {
            Thing::Fridge => holds(Holds::Fridge, f(0.75, 1.8, 0.7)),
            Thing::Stove => does(Station::Stove, f(0.8, 0.95, 0.65)),
            Thing::Counter => holds(Holds::Cupboard, f(1.6, 0.95, 0.6)),
            Thing::Table => f(1.5, 0.78, 0.9),
            Thing::Bed => does(Station::Bed, f(1.4, 0.55, 2.0)),
            Thing::Wardrobe => holds(Holds::Wardrobe, f(1.2, 2.0, 0.6)),
            Thing::Drawers => holds(Holds::Drawers, f(1.0, 0.9, 0.5)),
            Thing::Sofa => f(1.9, 0.8, 0.85),
            Thing::Television => f(1.1, 1.0, 0.45),
            Thing::Shelf => holds(Holds::Shelf, f(1.5, 1.9, 0.4)),
            Thing::Tub => f(0.8, 0.6, 1.7),
            Thing::Cabinet => holds(Holds::Cabinet, f(0.7, 1.7, 0.35)),
            Thing::Desk => holds(Holds::Drawers, f(1.5, 0.76, 0.75)),
            Thing::Locker => holds(Holds::Locker, f(0.9, 1.9, 0.5)),
            Thing::Till => holds(Holds::Register, f(1.8, 1.0, 0.6)),
            Thing::Crate => holds(Holds::Crate, f(1.0, 0.9, 0.9)),
            Thing::Bench => does(Station::Bench, f(1.9, 0.92, 0.75)),
            Thing::Toolbox => holds(Holds::Toolbox, f(0.9, 1.0, 0.5)),
            Thing::Safe => holds(Holds::Safe, f(0.75, 0.9, 0.7)),
            Thing::Piano => does(Station::Piano, f(1.5, 1.25, 0.65)),
            Thing::Plant => f(0.5, 1.2, 0.5),
            Thing::Hay => f(1.6, 1.0, 1.0),
            Thing::Rack => holds(Holds::Rack, f(1.4, 1.7, 0.35)),
            Thing::Bin => holds(Holds::Bin, f(0.6, 0.9, 0.6)),
            Thing::Guitar => does(Station::Guitar, f(0.5, 1.1, 0.4)),
            Thing::Radio => does(Station::Radio, f(0.7, 1.1, 0.4)),
            Thing::GunSafe => holds(Holds::GunSafe, f(0.9, 1.65, 0.65)),
            Thing::PartsRack => holds(Holds::PartsRack, f(1.6, 1.8, 0.5)),
            Thing::Engine => holds(Holds::Engine, f(0.8, 0.95, 0.7)),
            Thing::Tyres => f(0.74, 0.96, 0.74),
            Thing::Vending => holds(Holds::Vending, f(1.0, 1.9, 0.75)),
            Thing::Suitcase => holds(Holds::Suitcase, f(0.75, 0.3, 0.5)),
        }
    }

    /// What it looks like: its back to -z, standing on 0.
    fn model(self, rng: &mut Rng) -> BlockModel {
        let s = self.facts().size;
        let m = BlockModel::new();
        let cloth = *rng.pick(&[Paint::Petrol, Paint::Ochre, Paint::Rose, Paint::Navy, Paint::Carpet]).unwrap_or(&Paint::Petrol);
        let wood = *rng.pick(&[Paint::Oak, Paint::Walnut, Paint::Wood]).unwrap_or(&Paint::Oak);
        let (w, h, d) = (s.x, s.y, s.z);
        let boxes = |mut m: BlockModel, paint: Paint, many: usize, y: f32, rng: &mut Rng| {
            for _ in 0..many {
                let b = rng.range(0.1, 0.24);
                m = m.cube(*rng.pick(&[paint, Paint::Rust, Paint::Cream, Paint::Teal, Paint::Coral]).unwrap_or(&paint), [rng.range(-0.4, 0.4) * w, y + b / 2.0, rng.range(-0.1, 0.1) * d], [b, b, b * 0.8]);
            }
            m
        };
        match self {
            Thing::Fridge => m.cube(Paint::Porcelain, [0.0, h / 2.0, 0.0], [w, h, d]).cube(Paint::Metal, [w * 0.35, 1.25, d / 2.0 + 0.02], [0.04, 0.4, 0.05]).cube(Paint::Iron, [0.0, 0.8, d / 2.0], [w, 0.03, 0.02]).cube(Paint::Rust, [-0.1, 0.4, d / 2.0], [0.4, 0.3, 0.01]),
            Thing::Stove => m.cube(Paint::Porcelain, [0.0, h / 2.0, 0.0], [w, h, d]).cube(Paint::Burnt, [0.0, h, 0.0], [w * 0.9, 0.03, d * 0.85]).cube(Paint::Burnt, [0.0, 0.45, d / 2.0], [w * 0.7, 0.4, 0.03]).cylinder(Paint::Iron, [-0.2, h + 0.03, 0.05], [0.22, 0.03, 0.22]).cylinder(Paint::Copper, [0.2, h + 0.12, 0.0], [0.24, 0.2, 0.24]),
            Thing::Counter => boxes(m.cube(wood, [0.0, h / 2.0 - 0.03, 0.0], [w, h - 0.06, d * 0.94]).cube(Paint::Slate, [0.0, h - 0.02, 0.0], [w, 0.05, d]).cube(Paint::Dark, [0.0, h / 2.0, d / 2.0 - 0.01], [0.02, h * 0.8, 0.03]), Paint::Metal, 2, h, rng),
            Thing::Table => boxes([[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]].into_iter().fold(m.cube(wood, [0.0, h - 0.03, 0.0], [w, 0.06, d]), |m, [x, z]| m.cube(wood, [x * (w / 2.0 - 0.07), h / 2.0 - 0.03, z * (d / 2.0 - 0.07)], [0.07, h - 0.06, 0.07])), Paint::Bone, 3, h, rng),
            Thing::Bed => m.cube(wood, [0.0, 0.18, 0.0], [w, 0.3, d]).cube(Paint::Linen, [0.0, 0.42, 0.0], [w * 0.96, 0.2, d * 0.96]).cube(cloth, [0.03, 0.5, 0.25], [w, 0.1, d * 0.7]).cube(Paint::Cream, [0.0, 0.56, -d * 0.38], [w * 0.7, 0.12, 0.3]).cube(wood, [0.0, 0.5, -d / 2.0], [w, 1.0, 0.07]),
            Thing::Wardrobe => m.cube(wood, [0.0, h / 2.0, 0.0], [w, h, d]).cube(Paint::Dark, [0.0, h / 2.0, d / 2.0], [0.02, h * 0.9, 0.02]).cube(Paint::Gold, [0.08, h / 2.0, d / 2.0 + 0.02], [0.03, 0.12, 0.03]).cube(Paint::Gold, [-0.08, h / 2.0, d / 2.0 + 0.02], [0.03, 0.12, 0.03]),
            Thing::Drawers => boxes((0..3).fold(m.cube(wood, [0.0, h / 2.0, 0.0], [w, h, d]), |m, i| m.cube(Paint::Dark, [0.0, 0.3 + i as f32 * 0.28, d / 2.0], [w * 0.92, 0.015, 0.02]).cube(Paint::Copper, [0.0, 0.17 + i as f32 * 0.28, d / 2.0 + 0.01], [0.14, 0.03, 0.03])), Paint::Gold, 1, h, rng),
            Thing::Sofa => m.cube(cloth, [0.0, 0.25, 0.05], [w, 0.38, d]).cube(cloth, [0.0, 0.58, -d * 0.38], [w, 0.5, 0.22]).cube(cloth, [-w * 0.45, 0.45, 0.05], [0.2, 0.4, d]).cube(cloth, [w * 0.45, 0.45, 0.05], [0.2, 0.4, d]).cube(Paint::Mustard, [0.5, 0.55, 0.0], [0.38, 0.3, 0.14]),
            Thing::Television => m.cube(wood, [0.0, 0.22, 0.0], [w, 0.44, d]).cube(Paint::Walnut, [0.0, 0.72, 0.0], [0.8, 0.56, 0.42]).cube(if rng.chance(0.12) { Paint::Haze } else { Paint::Glass }, [-0.06, 0.72, 0.215], [0.58, 0.44, 0.02]).segment(Paint::Metal, [0.0, 1.0, 0.0], [0.24, 1.4, 0.0], 0.015).segment(Paint::Metal, [0.0, 1.0, 0.0], [-0.24, 1.4, 0.0], 0.015),
            Thing::Shelf | Thing::Rack => {
                let paint = if self == Thing::Rack { Paint::Gunmetal } else { wood };
                let mut m = m.cube(paint, [-w / 2.0, h / 2.0, 0.0], [0.05, h, d]).cube(paint, [w / 2.0, h / 2.0, 0.0], [0.05, h, d]).cube(Paint::Dark, [0.0, h / 2.0, -d / 2.0], [w, h, 0.03]);
                for i in 0..4 {
                    let y = 0.12 + i as f32 * h * 0.3;
                    m = m.cube(paint, [0.0, y, 0.0], [w, 0.04, d]);
                    if i < 3 {
                        m = boxes(m, Paint::Mustard, 2, y + 0.02, rng);
                    }
                }
                m
            }
            // A tall steel box with a dial and a wheel, and feet it is bolted down with.
            Thing::GunSafe => (0..5).fold(m.cube(Paint::Gunmetal, [0.0, h / 2.0 + 0.03, 0.0], [w, h - 0.06, d]).cube(Paint::Dark, [0.0, 0.03, 0.0], [w * 0.9, 0.06, d * 0.9]).cube(Paint::Slate, [0.0, h / 2.0 + 0.03, d / 2.0 + 0.01], [w * 0.86, h * 0.88, 0.05])
                .cylinder(Paint::Gold, [0.16, h * 0.62, d / 2.0 + 0.05], [0.13, 0.04, 0.13]).rotated([90.0, 0.0, 0.0]).cylinder(Paint::Dark, [0.16, h * 0.62, d / 2.0 + 0.075], [0.05, 0.03, 0.05]).rotated([90.0, 0.0, 0.0]).cube(Paint::Gold, [0.0, h * 0.86, d / 2.0 + 0.045], [0.34, 0.07, 0.03]), |m, i| {
                // The wheel has five spokes.
                let a = i as f32 * std::f32::consts::TAU / 5.0;
                m.segment(Paint::Steel, [0.0, h * 0.46, d / 2.0 + 0.07], [a.cos() * 0.13, h * 0.46 + a.sin() * 0.13, d / 2.0 + 0.07], 0.022)
            }),
            Thing::PartsRack => {
                let mut m = m;
                for (x, z) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] { m = m.cube(Paint::Coral, [x * (w / 2.0 - 0.03), h / 2.0, z * (d / 2.0 - 0.03)], [0.06, h, 0.06]) }
                for y in [0.15, 0.72, 1.3] { m = m.cube(Paint::Gunmetal, [0.0, y, 0.0], [w - 0.13, 0.04, d - 0.02]) }
                // From below: canisters and a battery; springs, pistons and a wheel; exhausts and boxes.
                for (x, paint) in [(-0.55, Paint::Red), (-0.25, Paint::Red), (0.05, Paint::Teal)] { m = m.cube(paint, [x, 0.35, 0.02], [0.24, 0.36, 0.3]).cylinder(Paint::Dark, [x + 0.06, 0.56, 0.02], [0.07, 0.06, 0.07]) }
                m = m.cube(Paint::Dark, [0.48, 0.28, 0.02], [0.38, 0.22, 0.26]).cube(Paint::Copper, [0.36, 0.41, 0.02], [0.05, 0.05, 0.05]).cube(Paint::Steel, [0.6, 0.41, 0.02], [0.05, 0.05, 0.05]);
                for i in 0..3 { let x = -0.6 + i as f32 * 0.2; m = m.cylinder(Paint::Steel, [x, 0.83, 0.05], [0.13, 0.18, 0.13]).cylinder(Paint::Iron, [x, 0.97, 0.05], [0.05, 0.12, 0.05]) }
                m = m.cylinder(Paint::Rubber, [0.35, 0.99, 0.0], [0.5, 0.2, 0.5]).rotated([90.0, 0.0, 0.0]).cylinder(Paint::Steel, [0.35, 0.99, 0.02], [0.28, 0.2, 0.28]).rotated([90.0, 0.0, 0.0]);
                m = m.segment(Paint::Metal, [-0.68, 1.38, -0.08], [0.02, 1.38, -0.08], 0.09).segment(Paint::Rust, [-0.68, 1.37, 0.10], [0.1, 1.37, 0.10], 0.07);
                boxes(m, Paint::Mustard, 1, 1.33, rng).cube(Paint::Cream, [0.5, 1.45, 0.0], [0.3, 0.24, 0.28])
            }
            // An engine on a stand.
            Thing::Engine => (0..4).fold([-1.0_f32, 1.0].into_iter().fold(m.cube(Paint::Iron, [0.0, 0.66, 0.0], [0.5, 0.36, 0.52]).cube(Paint::Rust, [0.0, 0.87, 0.0], [0.6, 0.13, 0.58]).cylinder(Paint::Dark, [0.0, 0.62, d / 2.0 - 0.05], [0.26, 0.08, 0.26]).rotated([90.0, 0.0, 0.0]).cylinder(Paint::Steel, [0.0, 0.62, d / 2.0], [0.12, 0.05, 0.12]).rotated([90.0, 0.0, 0.0]),
                |m, s| m.cube(Paint::Coral, [s * 0.33, 0.04, 0.0], [0.07, 0.08, d]).segment(Paint::Coral, [s * 0.33, 0.06, 0.0], [s * 0.22, 0.6, 0.0], 0.06)),
                |m, i| m.segment(Paint::Copper, [0.24, 0.78, -0.2 + i as f32 * 0.13], [0.36, 0.56, -0.2 + i as f32 * 0.13], 0.05)),
            // Four on top of each other, none quite over the one below.
            Thing::Tyres => (0..4).fold(m, |m, i| {
                let (x, z) = (rng.range(-0.04, 0.04), rng.range(-0.04, 0.04));
                let y = 0.12 + i as f32 * 0.24;
                m.cylinder(Paint::Rubber, [x, y, z], [0.66, 0.225, 0.66]).cylinder(Paint::Dark, [x, y, z], [0.38, 0.235, 0.38])
            }),
            // It still glows, a little.
            Thing::Vending => (0..9).fold(m.cube(Paint::Red, [0.0, h / 2.0, 0.0], [w, h, d]).cube(Paint::Dark, [-0.12, 1.12, d / 2.0], [0.62, 1.1, 0.03]).cube(if rng.chance(0.4) { Paint::Glow } else { Paint::Cream }, [0.0, 1.78, d / 2.0], [w * 0.9, 0.14, 0.04]).cube(Paint::Steel, [0.35, 1.15, d / 2.0], [0.16, 0.34, 0.03]).cube(Paint::Dark, [0.35, 1.18, d / 2.0 + 0.02], [0.03, 0.07, 0.01]).cube(Paint::Dark, [-0.12, 0.33, d / 2.0], [0.6, 0.2, 0.03]), |m, i| {
                let paint = [Paint::Teal, Paint::Mustard, Paint::Coral, Paint::Cream][i % 4];
                m.cylinder(paint, [-0.32 + (i % 3) as f32 * 0.2, 0.8 + (i / 3) as f32 * 0.32, d / 2.0 + 0.02], [0.09, 0.18, 0.06])
            }),
            Thing::Suitcase => m.cube(cloth, [0.0, h / 2.0, 0.0], [w, h, d]).cube(Paint::Walnut, [-0.22, h / 2.0, 0.0], [0.06, h + 0.02, d + 0.02]).cube(Paint::Walnut, [0.22, h / 2.0, 0.0], [0.06, h + 0.02, d + 0.02]).cube(Paint::Dark, [0.0, h * 0.55, d / 2.0 + 0.03], [0.18, 0.035, 0.03]),
            Thing::Tub => m.cube(Paint::Porcelain, [0.0, 0.3, 0.0], [w, 0.6, d]).cube(Paint::Slate, [0.0, 0.59, 0.0], [w * 0.78, 0.04, d * 0.86]).cube(Paint::Metal, [0.0, 0.72, -d * 0.44], [0.06, 0.2, 0.06]),
            Thing::Cabinet => m.cube(Paint::Porcelain, [0.0, h / 2.0, 0.0], [w, h, d]).cube(Paint::Red, [0.0, 1.3, d / 2.0 + 0.01], [0.22, 0.06, 0.02]).cube(Paint::Red, [0.0, 1.3, d / 2.0 + 0.01], [0.06, 0.22, 0.02]),
            Thing::Desk => m.cube(wood, [0.0, h - 0.03, 0.0], [w, 0.06, d]).cube(wood, [w * 0.33, h / 2.0, 0.0], [0.4, h - 0.05, d * 0.9]).cube(wood, [-w * 0.47, h / 2.0, 0.0], [0.06, h - 0.05, d * 0.9]).cube(Paint::Polymer, [-0.1, h + 0.2, -0.12], [0.5, 0.36, 0.05]).cube(Paint::Glass, [-0.1, h + 0.2, -0.09], [0.44, 0.3, 0.02]).cube(Paint::Bone, [0.4, h + 0.03, 0.1], [0.22, 0.05, 0.3]),
            Thing::Locker => m.cube(Paint::Teal, [-w / 4.0, h / 2.0, 0.0], [w / 2.0 - 0.01, h, d]).cube(Paint::Teal, [w / 4.0, h / 2.0, 0.0], [w / 2.0 - 0.01, h, d]).cube(Paint::Dark, [-w / 4.0, h * 0.85, d / 2.0], [0.24, 0.14, 0.02]).cube(Paint::Dark, [w / 4.0, h * 0.85, d / 2.0], [0.24, 0.14, 0.02]),
            Thing::Till => m.cube(wood, [0.0, 0.5, 0.0], [w, 1.0, d]).cube(Paint::Slate, [0.0, 1.0, 0.0], [w + 0.06, 0.05, d + 0.06]).cube(Paint::Coral, [0.3, 1.16, 0.0], [0.42, 0.28, 0.36]).cube(Paint::Metal, [0.3, 1.34, -0.1], [0.36, 0.14, 0.05]),
            Thing::Crate => m.cube(Paint::Wood, [0.0, h / 2.0, 0.0], [w, h, d]).cube(Paint::Oak, [0.0, h / 2.0, 0.0], [w + 0.03, 0.1, d + 0.03]).cube(Paint::Oak, [0.0, h - 0.05, 0.0], [w + 0.03, 0.1, d + 0.03]).cube(Paint::Oak, [0.0, 0.05, 0.0], [w + 0.03, 0.1, d + 0.03]),
            Thing::Bench => m.cube(Paint::Oak, [0.0, h - 0.05, 0.0], [w, 0.1, d]).cube(Paint::Iron, [-w * 0.42, h / 2.0, 0.0], [0.1, h - 0.1, d * 0.8]).cube(Paint::Iron, [w * 0.42, h / 2.0, 0.0], [0.1, h - 0.1, d * 0.8]).cube(Paint::Wood, [0.0, 0.25, 0.0], [w * 0.9, 0.05, d * 0.7]).cube(Paint::Red, [0.55, h + 0.09, 0.1], [0.3, 0.18, 0.2]).cube(Paint::Steel, [-0.5, h + 0.1, 0.15], [0.18, 0.2, 0.3]).cube(Paint::Wood, [0.0, h + 0.45, -d / 2.0], [w, 0.92, 0.04]).segment(Paint::Metal, [-0.3, h + 0.3, -0.33], [-0.3, h + 0.7, -0.33], 0.04).segment(Paint::Metal, [0.0, h + 0.35, -0.33], [0.1, h + 0.7, -0.33], 0.04),
            Thing::Toolbox => (0..4).fold(m.cube(Paint::Red, [0.0, h / 2.0, 0.0], [w, h, d]).cube(Paint::Rust, [0.0, h, 0.0], [w, 0.04, d]), |m, i| m.cube(Paint::Metal, [0.0, 0.2 + i as f32 * 0.2, d / 2.0 + 0.01], [w * 0.8, 0.03, 0.03])),
            Thing::Safe => m.cube(Paint::Gunmetal, [0.0, h / 2.0, 0.0], [w, h, d]).cube(Paint::Steel, [0.0, h / 2.0, d / 2.0], [w * 0.86, h * 0.86, 0.04]).cylinder(Paint::Gold, [0.05, h * 0.55, d / 2.0 + 0.05], [0.16, 0.05, 0.16]),
            Thing::Piano => m.cube(Paint::Walnut, [0.0, h / 2.0, -0.1], [w, h, 0.4]).cube(Paint::Walnut, [0.0, 0.68, 0.18], [w, 0.12, 0.3]).cube(Paint::Cream, [0.0, 0.75, 0.2], [w * 0.92, 0.03, 0.2]).cube(Paint::Dark, [0.0, 0.775, 0.15], [w * 0.88, 0.02, 0.1]).cube(Paint::Walnut, [-w * 0.45, 0.33, 0.25], [0.08, 0.66, 0.08]).cube(Paint::Walnut, [w * 0.45, 0.33, 0.25], [0.08, 0.66, 0.08]),
            Thing::Plant => (0..5).fold(m.cylinder(Paint::Rust, [0.0, 0.2, 0.0], [0.36, 0.4, 0.36]), |m, i| { let a = i as f32 * 1.3; m.segment(Paint::Spines, [0.0, 0.4, 0.0], [a.cos() * 0.3, 0.9 + 0.1 * i as f32 % 0.3, a.sin() * 0.3], 0.03) }),
            Thing::Hay => m.cube(Paint::Mustard, [0.0, 0.5, 0.0], [w, 1.0, d]).cube(Paint::Walnut, [-0.35, 0.5, 0.0], [0.04, 1.02, d + 0.02]).cube(Paint::Walnut, [0.35, 0.5, 0.0], [0.04, 1.02, d + 0.02]),
            Thing::Bin => m.cylinder(Paint::Iron, [0.0, 0.42, 0.0], [0.55, 0.84, 0.55]).cylinder(Paint::Metal, [0.05, 0.88, 0.0], [0.6, 0.06, 0.6]),
            // On a small stand.
            Thing::Guitar => m.cube(Paint::Iron, [0.0, 0.08, 0.0], [0.24, 0.16, 0.26]).cube(Paint::Oak, [0.0, 0.34, 0.0], [0.36, 0.4, 0.1]).cube(Paint::Oak, [0.0, 0.6, 0.0], [0.27, 0.24, 0.1]).cylinder(Paint::Dark, [0.0, 0.44, 0.05], [0.12, 0.02, 0.12]).cube(Paint::Walnut, [0.0, 0.94, 0.0], [0.06, 0.6, 0.04]),
            Thing::Radio => m.cube(wood, [0.0, 0.36, 0.0], [0.5, 0.72, 0.36]).cube(Paint::Walnut, [0.0, 0.9, 0.0], [0.6, 0.36, 0.26]).cube(Paint::Glow, [0.12, 0.93, 0.135], [0.2, 0.08, 0.01]).cylinder(Paint::Linen, [-0.14, 0.9, 0.12], [0.2, 0.05, 0.2]),
        }
    }
}

/// A rectangle on a floor.
type Rect = (Vec2, Vec2);

/// How wide a room is at the least (m), and how large one has to be to be made two (m²): there is furniture in it, and people
/// who fight.
const ROOM_LEAST: f32 = 4.2;
/// How thick the walls of a shaft are (m), and how much room there is between it and a flight: to step off one, and to
/// get onto the next.
const SHAFT_WALL: f32 = 0.1;
const STEPS_OFF: f32 = 1.0;
const STEPS_ON: f32 = 0.7;
const ROOM_CUT: f32 = 46.0;

/// Cuts a floor into rooms: the walls between them, each with one way through, and the rooms.
fn rooms(rng: &mut Rng, all: Rect, ways: &mut Vec<Way>) -> (Vec<(Vec2, Vec2, f32)>, Vec<Rect>) {
    let (mut walls, mut done, mut left) = (Vec::new(), Vec::new(), vec![all]);
    while let Some((a, b)) = left.pop() {
        let s = b - a;
        let along_u = s.x > s.y;
        let long = s.max_element();
        if long < ROOM_LEAST * 2.0 || s.x * s.y < ROOM_CUT || (long < 11.0 && rng.chance(0.35)) {
            done.push((a, b));
            continue;
        }
        let mut cut = None;
        for _ in 0..8 {
            let at = rng.range(ROOM_LEAST, long - ROOM_LEAST);
            let (p, q) = if along_u { (Vec2::new(a.x + at, a.y), Vec2::new(a.x + at, b.y)) } else { (Vec2::new(a.x, a.y + at), Vec2::new(b.x, a.y + at)) };
            // Its ends may not close a way through another wall, nor a window.
            if ways.iter().all(|(w, _)| w.distance(p) > 1.25 && w.distance(q) > 1.25) {
                cut = Some((p, q));
                break;
            }
        }
        let Some((p, q)) = cut else {
            done.push((a, b));
            continue;
        };
        let length = p.distance(q);
        let way = rng.range(1.1, length - 1.1);
        ways.push((p + (q - p) / length * way, WAY_FREE));
        walls.push((p, q, way));
        if along_u {
            left.push((a, Vec2::new(p.x, b.y)));
            left.push((Vec2::new(p.x, a.y), b));
        } else {
            left.push((a, Vec2::new(b.x, p.y)));
            left.push((Vec2::new(a.x, p.y), b));
        }
    }
    (walls, done)
}

/// What each room of a floor is for: first whatever a house of its kind cannot do without. The largest
/// is where one lives or is served, the smallest is where one washes.
fn uses(sort: Sort, floor: u8, floors: u8, list: &[Rect], rng: &mut Rng) -> Vec<Room> {
    let area = |r: &Rect| (r.1.x - r.0.x) * (r.1.y - r.0.y);
    let mut order: Vec<usize> = (0..list.len()).collect();
    order.sort_by(|a, b| area(&list[*b]).total_cmp(&area(&list[*a])));
    let many = list.len();
    // The rooms from the largest on, and what the smallest is, if there are enough of them.
    let (large, rest, small): (&[Room], Room, Option<Room>) = match sort {
        Sort::House | Sort::Home | Sort::Flats | Sort::Cabin => {
            let whole = floors == 1 || sort == Sort::Flats;
            match (whole, floor, many) {
                (true, _, 1) => (&[Room::Bedsit], Room::Bedsit, None),
                (true, _, 2) => (&[Room::Bedsit], Room::Bedsit, Some(Room::Bath)),
                (true, _, 3) => (&[Room::Kitchen, Room::Bedroom], Room::Bedroom, Some(Room::Bath)),
                (true, _, _) => (&[Room::Living, Room::Kitchen, Room::Bedroom], Room::Bedroom, Some(Room::Bath)),
                (false, 0, _) => (&[Room::Kitchen, Room::Living], Room::Living, (many > 2).then_some(Room::Bath)),
                (false, _, 1) => (&[Room::Bedroom], Room::Bedroom, None),
                (false, _, _) => (&[Room::Bedroom], Room::Bedroom, Some(Room::Bath)),
            }
        }
        Sort::Shop => (&[Room::Shop], Room::Store, None),
        Sort::Diner => if many == 1 { (&[Room::Canteen], Room::Canteen, None) } else { (&[Room::Diner], Room::Store, Some(Room::Kitchen)) },
        Sort::Garage => (&[Room::Workshop], Room::Workshop, None),
        Sort::Warehouse => (&[Room::Store], Room::Store, None),
        Sort::Barn => (&[Room::Hay], Room::Hay, None),
        Sort::Clinic => (&[Room::Ward], Room::Ward, (many > 1).then_some(Room::Office)),
        Sort::Offices => if floor == 0 { (&[Room::Lobby], Room::Office, None) } else { (&[Room::Office], Room::Office, (many > 3).then_some(Room::Store)) },
        Sort::Hotel => if floor == 0 { (&[Room::Lobby, Room::Diner, Room::Kitchen], Room::Living, None) } else { (&[Room::Bedroom], Room::Bedroom, (many > 1).then_some(Room::Bath)) },
    };
    let mut all = vec![rest; many];
    for (n, i) in order.iter().enumerate() {
        if let Some(r) = large.get(n) { all[*i] = *r }
    }
    if let (Some(r), Some(i)) = (small, order.last()) { all[*i] = r }
    // Somewhere in an office things are kept that are nobody's.
    if sort == Sort::Offices && floor > 0 { for r in &mut all { if *r == Room::Office && rng.chance(0.06) { *r = Room::Store } } }
    all
}

fn things(room: Room) -> &'static [Thing] {
    use Thing::*;
    match room {
        Room::Kitchen => &[Stove, Fridge, Counter, Table, Counter, Bin],
        Room::Bedsit => &[Bed, Stove, Table, Counter, Drawers, Shelf, Sofa],
        Room::Canteen => &[Till, Stove, Table, Fridge, Table, Counter, Table, Vending],
        Room::Bedroom => &[Bed, Wardrobe, Drawers, Television, Suitcase, Plant],
        Room::Living => &[Sofa, Television, Shelf, Table, Plant, Drawers],
        Room::Bath => &[Tub, Cabinet],
        Room::Office => &[Desk, Desk, Shelf, Desk, Plant, Drawers, Desk],
        Room::Shop => &[Till, Shelf, Shelf, Shelf, Vending, Shelf, Crate, Shelf, Bin],
        Room::Diner => &[Till, Table, Table, Table, Fridge, Piano],
        Room::Store => &[Crate, Shelf, Crate, Locker, Crate, Shelf, Toolbox, Crate],
        Room::Workshop => &[Bench, PartsRack, Toolbox, Engine, Tyres, Locker, Shelf, Crate, Bin, Tyres],
        Room::Ward => &[Bed, Cabinet, Bed, Bed, Drawers],
        Room::Lobby => &[Till, Sofa, Vending, Sofa, Plant, Suitcase, Piano, Plant, Bin],
        Room::Hay => &[Hay, Hay, Crate, Hay, Toolbox, Hay, Bench],
    }
}

/// Where the shaft of an elevator is in the hall, if there is room for one: the corners of what is inside its walls.
fn well(size: Vec2, flights: &[f32]) -> Option<Rect> {
    use super::lift::{DEEP, WIDE};
    let from = FIRST_FLIGHT + RUN + STEPS_OFF + SHAFT_WALL;
    let to = from + 2.0 * WIDE;
    let end = flights.get(1).map_or(size.y - WALL, |a| a - STEPS_ON);
    let back = WALL + 0.07;
    (to + SHAFT_WALL <= end).then_some((Vec2::new(back, from), Vec2::new(back + 2.0 * DEEP, to)))
}

/// A piece of a floor without the hole in it.
fn without((a, b): Rect, hole: Option<Rect>) -> Vec<Rect> {
    let Some((lo, hi)) = hole else { return vec![(a, b)] };
    let (lo, hi) = (lo.max(a), hi.min(b));
    if lo.x >= hi.x || lo.y >= hi.y { return vec![(a, b)] }
    vec![(a, Vec2::new(b.x, lo.y)), (Vec2::new(a.x, hi.y), b), (Vec2::new(a.x, lo.y), Vec2::new(lo.x, hi.y)), (Vec2::new(hi.x, lo.y), Vec2::new(b.x, hi.y))]
}

/// What is round an elevator on one floor: its walls, a frame round the way in, a plate with the button, and the number of the floor.
fn shaft_walls(c: &mut Chunk, f: &Frame, layer: usize, (lo, hi): Rect, (y0, y1): (f32, f32), floor: u8) {
    use super::lift::{FRONT, WAY_HALF, WAY_TALL};
    let corner = c.corner();
    let w = SHAFT_WALL;
    let mid = (lo.y + hi.y) / 2.0;
    let wall = |c: &mut Chunk, paint: Paint, a: Vec2, b: Vec2, y: (f32, f32)| { let (p, q) = f.rect(a, b); c.seen(layer, paint, Vec3::new(p.x, y.0, p.y), Vec3::new(q.x, y.1, q.y)) };
    let hard = |c: &mut Chunk, a: Vec2, b: Vec2, y: (f32, f32)| { let (p, q) = f.rect(a, b); c.solid(Vec3::new(p.x, y.0, p.y) + corner, Vec3::new(q.x, y.1, q.y) + corner, 0) };
    let front = hi.x + FRONT;
    let way = (mid - WAY_HALF, mid + WAY_HALF);
    for (a, b) in [(Vec2::new(WALL, lo.y - w), Vec2::new(lo.x, hi.y + w)), (Vec2::new(lo.x, lo.y - w), Vec2::new(front - 0.05, lo.y)), (Vec2::new(lo.x, hi.y), Vec2::new(front - 0.05, hi.y + w))] {
        wall(c, Paint::Concrete, a, b, (y0, y1));
        hard(c, a, b, (y0, y1));
    }
    // The front stands before the leaves of the doors, which go in behind it.
    for (a, b, y) in [(lo.y - w, way.0, (y0, y1)), (way.1, hi.y + w, (y0, y1)), (way.0, way.1, (y0 + WAY_TALL, y1))] {
        wall(c, Paint::Slate, Vec2::new(front - 0.05, a), Vec2::new(front, b), y);
        hard(c, Vec2::new(hi.x, a), Vec2::new(front, b), y);
    }
    for (a, b, y) in [(way.0 - 0.08, way.0, (y0, y0 + WAY_TALL + 0.08)), (way.1, way.1 + 0.08, (y0, y0 + WAY_TALL + 0.08)), (way.0, way.1, (y0 + WAY_TALL, y0 + WAY_TALL + 0.08))] {
        wall(c, Paint::Gold, Vec2::new(front, a), Vec2::new(front + 0.02, b), y);
    }
    let out = f.dir(Vec2::X);
    let yaw = out.x.atan2(out.y);
    let q = f.at(Vec2::new(front, mid));
    let sign = super::tableaux::letters(&(floor + 1).to_string(), Paint::Glow, 0.24, 0.035);
    c.put(layer, &BlockModel::new().cube(Paint::Dark, [0.0, 0.0, 0.015], [0.5, 0.4, 0.03]), Vec3::new(q.x, y0 + WAY_TALL + 0.38, q.y), yaw);
    let q = f.at(Vec2::new(front + 0.035, mid));
    c.put(layer, &sign, Vec3::new(q.x, y0 + WAY_TALL + 0.38, q.y), yaw);
}

/// Puts up a house. Returns its number.
pub fn raise(c: &mut Chunk, plan: Plan, rng: &mut Rng) -> usize {
    let f = Frame { min: plan.min, max: plan.max, front: plan.front };
    let (size, tall, sort) = (f.size(), plan.sort.storey(), plan.sort);
    let floors = plan.floors.max(1);
    let base = plan.base + 0.14;
    let corner = c.corner();
    let stairs = floors > 1 || matches!(sort, Sort::Shop | Sort::Clinic);
    let roof_way = stairs && !sort.pitched();
    let lived_in = sort == Sort::Home;
    let outer = *rng.pick(match sort {
        Sort::House | Sort::Home => &[Paint::Cream, Paint::Sage, Paint::Haze, Paint::Blush, Paint::Ivory, Paint::Brick],
        Sort::Cabin | Sort::Barn => &[Paint::Wood, Paint::Walnut, Paint::Rust],
        Sort::Warehouse | Sort::Garage => &[Paint::Metal, Paint::Rust, Paint::Brick, Paint::Teal],
        Sort::Offices => &[Paint::Slate, Paint::Concrete, Paint::Steel, Paint::Bone],
        Sort::Hotel => &[Paint::Brick, Paint::Bone, Paint::Cream, Paint::Sandstone],
        _ => &[Paint::Brick, Paint::Concrete, Paint::Slate, Paint::Bone, Paint::Mustard, Paint::Teal],
    }).unwrap_or(&Paint::Brick);
    let trim = *rng.pick(&[Paint::Cream, Paint::Slate, Paint::Walnut, Paint::Dark]).unwrap_or(&Paint::Cream);
    let home = c.homes.len() as u16;

    // One layer for what is inside on each floor.
    let first_inside = c.layers.len();
    for n in 0..floors {
        let mid = f.at(size / 2.0);
        c.layers.push(Layer { model: BlockModel::new(), reach: if sort.tower() { 26.0 } else { 34.0 }, middle: Vec3::new(mid.x, base + f32::from(n) * tall + 1.5, mid.y) });
    }
    let block = |c: &mut Chunk, layer: usize, paint: Paint, a: Vec2, b: Vec2, y0: f32, y1: f32| {
        let (lo, hi) = f.rect(a, b);
        if hi.x - lo.x > 0.02 && hi.y - lo.y > 0.02 && y1 - y0 > 0.01 {
            c.block(layer, paint, Vec3::new(lo.x, y0, lo.y), Vec3::new(hi.x, y1, hi.y));
        }
    };

    // The flights: which stretch of the hall each one takes, and whether it can be used.
    let mut flights = vec![FIRST_FLIGHT];
    if sort.tower() && size.y > FIRST_FLIGHT + RUN * 2.0 + 4.2 {
        flights.push(size.y - 1.7 - RUN);
    }

    // An elevator between the stairs and the way round them, where there are many floors.
    let well = (floors > super::lift::WALKS_UP).then(|| well(size, &flights)).flatten();
    if let Some((lo, hi)) = well {
        let (mid, out) = (f.at((lo + hi) / 2.0), f.dir(Vec2::X));
        c.shafts.push(super::lift::Shaft { mid: Vec3::new(mid.x, base, mid.y) + corner, out: Vec3::new(out.x, 0.0, out.y), tall, floors });
    }

    let wall_paints: &[Paint] = if sort.tower() || sort == Sort::Clinic { &[Paint::Ivory, Paint::Haze, Paint::Sage] } else { &[Paint::Ivory, Paint::Sage, Paint::Blush, Paint::Haze, Paint::Cream] };
    for n in 0..floors {
        let (y, inside) = (base + f32::from(n) * tall, first_inside + usize::from(n));
        let paper = *rng.pick(wall_paints).unwrap_or(&Paint::Ivory);
        let floor_paint = match sort { Sort::Warehouse | Sort::Garage => Paint::Slate, Sort::Barn => Paint::Mud, Sort::Offices => Paint::Carpet, Sort::Hotel if n > 0 => Paint::Carpet, Sort::Shop | Sort::Diner | Sort::Clinic => Paint::Lino, _ => Paint::Planks };
        // The floor itself, with holes over the flights that come up through it.
        let slab = |c: &mut Chunk, layer: usize, paint: Paint, top: f32, holes: bool| {
            let low = top - 0.2;
            if !holes {
                block(c, layer, paint, Vec2::ZERO, size, if top <= base { plan.base - 1.2 } else { low }, top);
                return;
            }
            // And with one for the elevator.
            let piece = |c: &mut Chunk, a: Vec2, b: Vec2| for (a, b) in without((a, b), well) { block(c, layer, paint, a, b, low, top) };
            piece(c, Vec2::new(FLIGHT, 0.0), size);
            let mut v = 0.0;
            for a in &flights {
                piece(c, Vec2::new(0.0, v), Vec2::new(FLIGHT, a + HEADROOM));
                v = a + RUN;
            }
            piece(c, Vec2::new(0.0, v), Vec2::new(FLIGHT, size.y));
        };
        slab(c, if n == 0 { 0 } else { inside }, floor_paint, y, n > 0);
        if n > 0 {
            // From outside a floor is a line.
            for (a, b) in [(Vec2::new(-0.05, -0.05), Vec2::new(size.x + 0.05, 0.02)), (Vec2::new(-0.05, size.y - 0.02), Vec2::new(size.x + 0.05, size.y + 0.05)), (Vec2::new(-0.05, 0.0), Vec2::new(0.02, size.y)), (Vec2::new(size.x - 0.02, 0.0), Vec2::new(size.x + 0.05, size.y))] {
                let (lo, hi) = f.rect(a, b);
                c.seen(0, trim, Vec3::new(lo.x, y - 0.22, lo.y), Vec3::new(hi.x, y + 0.02, hi.y));
            }
        }

        // Outer walls. Each is a line with openings in it.
        let mut ways: Vec<Way> = Vec::new();
        let sides = [(Vec2::ZERO, Vec2::X, size.x, Vec2::NEG_Y), (Vec2::new(0.0, size.y), Vec2::X, size.x, Vec2::Y), (Vec2::ZERO, Vec2::Y, size.y, Vec2::NEG_X), (Vec2::new(size.x, 0.0), Vec2::Y, size.y, Vec2::X)];
        for (side, (from, along, length, out)) in sides.into_iter().enumerate() {
            let bays = ((length / 3.1).round() as usize).max(2);
            let bay = length / bays as f32;
            let door_bay = match side { 0 if n == 0 => Some(if stairs { 0 } else { bays / 2 }), 1 if n == 0 && (rng.chance(0.7) || size.y > 14.0) => Some(bays - 1), _ => None };
            let blind = match sort { Sort::Warehouse | Sort::Barn => 0.75, Sort::Offices => 0.06, Sort::Garage => 0.5, _ => 0.28 };
            let mut openings: Vec<(f32, f32, bool)> = Vec::new();
            for b in 0..bays {
                let mid = (b as f32 + 0.5) * bay;
                if door_bay == Some(b) {
                    openings.push((mid - DOOR_HALF, mid + DOOR_HALF, true));
                } else if !rng.chance(blind) {
                    let half = if sort == Sort::Offices { bay * 0.36 } else if matches!(sort, Sort::Shop | Sort::Diner) && side == 0 { bay * 0.38 } else { 0.68 };
                    openings.push((mid - half, mid + half, false));
                }
            }
            let line = |c: &mut Chunk, a: f32, b: f32, y0: f32, y1: f32| {
                let inward = -out * WALL;
                // Two of the four have the corners and the others stand between them: where two walls
                // are in one place, they fight over which is seen.
                let (a1, b1) = (a.max(WALL), b.min(length - WALL));
                let (a0, b0) = if side >= 2 { (a1, b1) } else { (a, b) };
                if b0 > a0 { block(c, 0, outer, from + along * a0, from + along * b0 + inward, y0, y1) }
                // The same wall as it is from inside.
                if b1 > a1 {
                    let (lo, hi) = f.rect(from + along * a1 + inward, from + along * b1 + inward * 1.12);
                    c.seen(inside, paper, Vec3::new(lo.x, y0, lo.y), Vec3::new(hi.x, y1, hi.y));
                }
            };
            line(c, 0.0, length, y + DOOR_TALL, y + tall - 0.2);
            let mut at = 0.0;
            for (a, b, door) in openings {
                line(c, at, a, y, y + DOOR_TALL);
                if !door {
                    line(c, a, b, y, y + SILL);
                }
                at = b;
                let mid = from + along * ((a + b) / 2.0) - out * (WALL / 2.0);
                ways.push((from + along * ((a + b) / 2.0), if door { WAY_FREE } else { (b - a) / 2.0 + PANE_FREE }));
                let across = along * ((b - a) / 2.0) + Vec2::new(along.y, along.x) * 0.05;
                let (lo, hi) = f.rect(mid - across, mid + across);
                let (y0, y1) = (y + if door { 0.0 } else { SILL }, y + DOOR_TALL);
                let (lo, hi) = (Vec3::new(lo.x, y0, lo.y), Vec3::new(hi.x, y1, hi.y));
                if n == 0 {
                    let o = f.dir(out);
                    c.gates.push(Gate { mid: (lo + hi) / 2.0 + corner, half: (hi - lo) / 2.0, door, out: Vec3::new(o.x, 0.0, o.y).normalize(), home });
                    let gate = c.gates.len() as u16;
                    c.solid(lo + corner, hi + corner, gate);
                } else if rng.chance(if sort.tower() { 0.8 } else { 0.7 }) {
                    let lit = rng.chance(if lived_in { 0.6 } else { 0.035 });
                    c.block(0, if lit { Paint::Glow } else { Paint::Glass }, lo, hi);
                }
                // Frames.
                let (a2, b2) = f.rect(from + along * (a - 0.07) + out * 0.04, from + along * (b + 0.07) - out * 0.02);
                c.seen(0, trim, Vec3::new(a2.x, y1, a2.y), Vec3::new(b2.x, y1 + 0.12, b2.y));
                if !door {
                    c.seen(0, trim, Vec3::new(a2.x, y0 - 0.1, a2.y), Vec3::new(b2.x, y0, b2.y));
                }
            }
            line(c, at, length, y, y + DOOR_TALL);
        }

        // Inner walls, and the rooms between them.
        let from_u = if stairs { HALL } else { 0.0 };
        let all = (Vec2::new(from_u, 0.0), size);
        let open_plan = matches!(sort, Sort::Warehouse | Sort::Barn | Sort::Garage | Sort::Cabin) || (sort == Sort::Shop && size.x < 9.0);
        let (mut walls, list) = if open_plan { (Vec::new(), vec![all]) } else { rooms(rng, all, &mut ways) };
        if stairs {
            // The hall's wall: a way into every room that touches it.
            let mut at = 0.0;
            let mut beside: Vec<(f32, f32)> = list.iter().filter(|r| (r.0.x - HALL).abs() < 0.01).map(|r| (r.0.y, r.1.y)).collect();
            beside.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (a, b) in beside {
                debug_assert!((a - at).abs() < 0.01);
                let way = (b - a) / 2.0;
                walls.push((Vec2::new(HALL, a), Vec2::new(HALL, b), way));
                ways.push((Vec2::new(HALL, a + way), WAY_FREE));
                at = b;
            }
        }
        for (p, q, way) in &walls {
            let dir = (*q - *p).normalize();
            let side = Vec2::new(dir.y, dir.x).abs() * INNER / 2.0;
            for (a, b, y0) in [(0.0, way - DOOR_HALF, 0.0), (way + DOOR_HALF, p.distance(*q), 0.0), (way - DOOR_HALF, way + DOOR_HALF, DOOR_TALL)] {
                if b - a > 0.02 {
                    // It ends where the outer wall begins, or its end shows on the outside.
                    let (lo, hi) = ((*p + dir * a - side).max(Vec2::splat(WALL)), (*p + dir * b + side).min(size - WALL));
                    if hi.x > lo.x && hi.y > lo.y { block(c, inside, paper, lo, hi, y + y0, y + tall - 0.2) }
                }
            }
        }

        if let Some((lo, hi)) = well { shaft_walls(c, &f, inside, (lo, hi), (y, y + tall - 0.2), n) }

        // Stairs up from here.
        if stairs && (n + 1 < floors || roof_way) {
            let blocked = if flights.len() > 1 && rng.chance(0.55) { Some(rng.below(2)) } else { None };
            let paints = StairPaints::of(sort);
            for (i, a) in flights.iter().enumerate() {
                let steps = (tall / 0.32).round() as usize;
                for s in 0..steps {
                    let (rise, run) = (tall / steps as f32, RUN / steps as f32);
                    let top = y + rise * (s + 1) as f32;
                    let (from, to, last) = (a + run * s as f32, a + run * (s + 1) as f32, s + 1 == steps);
                    let (lo, hi) = f.rect(Vec2::new(WALL, from), Vec2::new(FLIGHT - RAIL, to + if last { 0.0 } else { 0.02 }));
                    c.solid(Vec3::new(lo.x, top - rise - TREAD, lo.y) + corner, Vec3::new(hi.x, top, hi.y) + corner, 0);
                    // A riser that stands back, a tread that reaches over it, and an edge one can see in the dark.
                    let look = |c: &mut Chunk, paint: Paint, v: (f32, f32), y: (f32, f32), side: f32| {
                        let (lo, hi) = f.rect(Vec2::new(WALL, v.0), Vec2::new(FLIGHT - RAIL - side, v.1));
                        c.seen(inside, paint, Vec3::new(lo.x, y.0, lo.y), Vec3::new(hi.x, y.1, hi.y));
                    };
                    look(c, paints.riser, (from + 0.03, to + if last { -0.01 } else { 0.05 }), (top - rise - TREAD, top - BOARD / 2.0), 0.01);
                    look(c, paints.tread, (from - 0.02, to + if last { 0.0 } else { 0.04 }), (top - BOARD, top), 0.0);
                    look(c, paints.edge, (from - 0.028, from + 0.022), (top - BOARD * 0.8, top + 0.006), 0.006);
                    // The side of it is as hard as it looks.
                    let (lo, hi) = f.rect(Vec2::new(FLIGHT - RAIL, from), Vec2::new(FLIGHT, to));
                    if s > 0 { c.solid(Vec3::new(lo.x, top - rise, lo.y) + corner, Vec3::new(hi.x, top + SIDE_TALL - rise / 2.0, hi.y) + corner, 0) }
                }
                // A panel along the open side with a rail on it, a rail along the wall, and a post at either end.
                let place = |u: f32, v: f32, up: f32| { let q = f.at(Vec2::new(u, v)); Vec3::new(q.x, y + tall * ((v - a) / RUN).clamp(0.0, 1.0) + up, q.y) };
                let along = |c: &mut Chunk, paint: Paint, u: f32, cut: f32, up: f32, wide: f32, high: f32| {
                    let (p, q) = (place(u, a + cut, up), place(u, a + RUN - cut, up));
                    let (side, way) = (f.dir(Vec2::X), (q - p).normalize());
                    let side = Vec3::new(side.x, 0.0, side.y);
                    let rot = Quat::from_mat3(&glam::Mat3::from_cols(side, way.cross(side), way));
                    c.layers[inside].model.parts.push(Part { shape: Shape::Cube, paint, pos: (p + q) / 2.0, size: Vec3::new(wide, high, p.distance(q)), rot, anim: Anim::None });
                };
                let mid = FLIGHT - RAIL / 2.0;
                let level = (tall / RUN).atan().cos();
                along(c, paints.panel, mid, 0.22, (SIDE_TALL - SIDE_BELOW) / 2.0, RAIL - 0.01, (SIDE_TALL + SIDE_BELOW) * level);
                along(c, paints.rail, mid, 0.04, SIDE_TALL + 0.02, RAIL + 0.05, 0.06);
                along(c, paints.rail, WALL + 0.07, 0.3, SIDE_TALL + 0.02, 0.045, 0.05);
                for v in [a + 0.04, a + RUN - 0.06] {
                    let q = place(mid, v, 0.0);
                    c.seen(inside, paints.rail, q - Vec3::new(0.055, 0.1, 0.055), q + Vec3::new(0.055, SIDE_TALL + 0.14, 0.055));
                }
                if sort.tower() {
                    let (lo, hi) = f.rect(Vec2::new(WALL, a - GROWS.0), Vec2::new(FLIGHT + RAIL, a + GROWS.1));
                    c.feet.push(super::garrison::Foot { floor: n, min: Vec3::new(lo.x, y, lo.y) + corner, max: Vec3::new(hi.x, y + tall - 0.3, hi.y) + corner });
                }
                if blocked == Some(i) {
                    // Somebody did not want to be followed.
                    let (lo, hi) = f.rect(Vec2::new(WALL, a - 0.3), Vec2::new(FLIGHT, a + 0.7));
                    c.solid(Vec3::new(lo.x, y, lo.y) + corner, Vec3::new(hi.x, y + tall - 0.3, hi.y) + corner, 0);
                    let mid = (lo + hi) / 2.0;
                    for k in 0..5 {
                        let m = if k % 2 == 0 { Thing::Desk } else { Thing::Crate }.model(rng);
                        c.put(inside, &m, Vec3::new(mid.x + rng.range(-0.15, 0.15), y + 0.55 * k as f32, mid.y + rng.range(-0.3, 0.3)), rng.range(0.0, PI));
                    }
                }
            }
        }

        // What is in the rooms.
        let safe = rng.below(list.len().max(1) * 3);
        let rooms = uses(sort, n, floors, &list, rng);
        // What a house cannot be without and what found no place in its room; and what stands in each.
        let mut left_over: Vec<Thing> = Vec::new();
        let mut stands: Vec<Vec<Stood>> = Vec::new();
        for (i, (a, b)) in list.iter().enumerate() {
            let area = (b.x - a.x) * (b.y - a.y);
            let room = rooms[i];
            let extra = if safe == i && !lived_in { Some(if rng.chance(0.4) || matches!(room, Room::Ward | Room::Bath | Room::Lobby | Room::Diner | Room::Canteen) { Thing::Safe } else if rng.chance(0.55) { Thing::GunSafe } else { Thing::Rack }) } else if lived_in && i == 0 { Some(Thing::Bench) } else if rng.chance(0.06) { Some(if rng.chance(0.5) { Thing::Guitar } else { Thing::Radio }) } else { None };
            let many = ((area / 4.2) as usize).clamp(2, 9);
            let mut taken: Vec<Stood> = Vec::new();
            let first = usize::from(extra.is_some());
            let have = things(room);
            // The second time round only what there can be two of.
            let all = have.iter().copied().chain(have.iter().copied().filter(|t| !t.single()).cycle().take(many)).take(many.max(NEEDED));
            for (k, thing) in extra.into_iter().chain(all).enumerate() {
                if k >= first + NEEDED && rng.chance(if lived_in { 0.0 } else { 0.22 }) {
                    continue;
                }
                if !stand(c, rng, &f, inside, thing, (*a, *b), y, &ways, &mut taken, plan.sort) && k < first + NEEDED && matches!(thing, Thing::Bed | Thing::Stove | Thing::Tub) { left_over.push(thing) }
            }
            let mid = (*a + *b) / 2.0;
            let world = |p: Vec2, up: f32| { let q = f.at(p); Vec3::new(q.x + corner.x, y + up, q.y + corner.z) };
            let (p, q) = (world(*a, 0.0), world(*b, 0.0));
            c.spaces.push(super::furnish::Space { min: p.min(q), max: p.max(q), tall, room, layer: inside, home: usize::from(home), lived_in });
            if !lived_in {
                if rng.chance(0.4) {
                    if let Some(p) = bare(rng, (*a, *b), &taken, MESS_ROOM) { c.mess.push(world(p, 0.0)) }
                }
                c.lairs.push(world(mid, 0.0));
                if rng.chance(0.13) {
                    if let Some(p) = bare(rng, (*a, *b), &taken, PAGE_ROOM) { c.pages.push((world(p, 0.02), super::tableaux::page_in(sort, rng))) }
                }
            }
            let on = if lived_in { 0.9 } else if sort.tower() { 0.16 } else { 0.1 };
            if rng.chance(on) {
                c.lamps.push(Lamp { at: world(mid, tall - 0.65), rgb: if lived_in || rng.chance(0.7) { [1.0, 0.68, 0.36] } else { [0.6, 0.85, 1.0] }, power: if lived_in { 0.075 } else { 0.055 }, reach: 9.0, flickers: !lived_in });
                let q = f.at(mid);
                c.put(inside, &BlockModel::new().cylinder(Paint::Dark, [0.0, tall - 0.32, 0.0], [0.03, 0.3, 0.03]).cone(Paint::Mustard, [0.0, tall - 0.5, 0.0], [0.4, 0.18, 0.4]).cylinder(Paint::Glow, [0.0, tall - 0.6, 0.0], [0.14, 0.06, 0.14]), Vec3::new(q.x, y, q.y), 0.0);
            }
            stands.push(taken);
        }
        for thing in left_over {
            for ((a, b), taken) in list.iter().zip(&mut stands) {
                if stand(c, rng, &f, inside, thing, (*a, *b), y, &ways, taken, plan.sort) {
                    // It stands where rubbish or a page may have lain.
                    if let Some(t) = taken.last() {
                        let (q, r) = (f.at(t.at), t.reach);
                        let under = |m: &Vec3| Vec2::new(m.x - corner.x, m.z - corner.z).distance(q) < r + MESS_ROOM && (m.y - y).abs() < 1.0;
                        c.mess.retain(|m| !under(m));
                        c.pages.retain(|m| !under(&m.0));
                    }
                    break;
                }
            }
        }
    }

    // The roof.
    let top = base + f32::from(floors) * tall;
    if sort.pitched() {
        block(c, first_inside + usize::from(floors) - 1, Paint::Wood, Vec2::splat(0.02), size - 0.02, top - 0.2, top - 0.06);
        let across = size.x / 2.0 + EAVES;
        let slope: f32 = if sort == Sort::Barn { 0.75 } else { 0.62 };
        let (length, mid) = (across / slope.cos(), f.at(size / 2.0));
        let roof = *rng.pick(&[Paint::Slate, Paint::Rust, Paint::Walnut, Paint::Dark]).unwrap_or(&Paint::Slate);
        let peak = across * slope.tan();
        let mut m = BlockModel::new();
        for s in [-1.0_f32, 1.0] {
            m = m.cube(roof, [s * across / 2.0, top + peak / 2.0 - 0.1, 0.0], [length, 0.14, size.y + 0.8]).rotated([0.0, 0.0, -s * slope.to_degrees()]);
        }
        // Gables, in steps.
        for i in 0..GABLE_STEPS {
            let share = 1.0 - (i as f32 + 0.5) / GABLE_STEPS as f32;
            let (w, h) = (size.x * share, (peak - 0.35) / GABLE_STEPS as f32);
            for v in [-1.0, 1.0] {
                m = m.cube(outer, [0.0, top - 0.1 + h * (i as f32 + 0.5), v * (size.y / 2.0 - WALL / 2.0)], [w, h, WALL]);
            }
        }
        if rng.chance(0.6) {
            m = m.cube(Paint::Brick, [size.x * 0.28, top + peak * 0.8, size.y * 0.2], [0.6, 1.6, 0.6]);
        }
        c.put(0, &m, Vec3::new(mid.x, 0.0, mid.y), -FRAC_PI_2 * f32::from(plan.front));
        // Hard in steps, low enough to be walked up.
        let rows = (peak / ROOF_STEP).ceil();
        let half = across / rows / 2.0;
        for i in 0..rows as usize {
            let (u, high) = ((i as f32 * 2.0 + 1.0) * half - EAVES, top + peak * (i as f32 + 0.5) / rows);
            for u in [u, size.x - u] {
                let (lo, hi) = f.rect(Vec2::new(u - half, -0.4), Vec2::new(u + half, size.y + 0.4));
                c.solid(Vec3::new(lo.x, top - 0.1, lo.y) + corner, Vec3::new(hi.x, high, hi.y) + corner, 0);
            }
        }
    } else {
        let low = top - 0.2;
        if roof_way {
            block(c, 0, Paint::Slate, Vec2::new(FLIGHT, 0.0), size, low, top);
            let mut v = 0.0;
            for a in &flights {
                block(c, 0, Paint::Slate, Vec2::new(0.0, v), Vec2::new(FLIGHT, a + HEADROOM), low, top);
                v = a + RUN;
            }
            block(c, 0, Paint::Slate, Vec2::new(0.0, v), Vec2::new(FLIGHT, size.y), low, top);
        } else {
            block(c, 0, Paint::Slate, Vec2::ZERO, size, low, top);
        }
        for (a, b) in [(Vec2::ZERO, Vec2::new(size.x, WALL)), (Vec2::new(0.0, size.y - WALL), size), (Vec2::new(0.0, WALL), Vec2::new(WALL, size.y - WALL)), (Vec2::new(size.x - WALL, WALL), Vec2::new(size.x, size.y - WALL))] {
            block(c, 0, outer, a, b, top, top + PARAPET);
        }
        let world = |p: Vec2, up: f32| { let q = f.at(p); Vec3::new(q.x + corner.x, top + up, q.y + corner.z) };
        if roof_way {
            // What everybody climbs for.
            let at = Vec2::new(size.x - 2.0, size.y / 2.0);
            let q = f.at(at);
            let great = sort.tower();
            let m = BlockModel::new().cube(if great { Paint::Purple } else { Paint::Teal }, [0.0, 0.36, 0.0], [1.3, 0.62, 0.8]).cube(Paint::Gold, [0.0, 0.7, 0.0], [1.34, 0.12, 0.84]).cube(Paint::Gold, [0.0, 0.4, 0.41], [0.2, 0.24, 0.04]).cube(Paint::Glow, [0.0, 0.4, 0.44], [0.07, 0.1, 0.03]);
            c.put(0, &m, Vec3::new(q.x, top, q.y), 0.0);
            c.solid(Vec3::new(q.x - 0.65, top, q.y - 0.42) + corner, Vec3::new(q.x + 0.65, top + 0.76, q.y + 0.42) + corner, 0);
            c.holds.push(Hold { at: world(at, 0.7), kind: if great { Holds::Prize } else { Holds::Crate }, locked: false, least: if great { Rare::Fine } else { Rare::Good } });
            if great {
                c.throne = Some(world(size / 2.0, 0.0));
                c.lamps.push(Lamp { at: world(at, 1.4), rgb: [1.0, 0.7, 0.3], power: 0.8, reach: 14.0, flickers: false });
            }
            // Water tank, vents, and an aerial with a red light on it.
            for _ in 0..3 {
                let p = Vec2::new(rng.range(HALL + 1.0, size.x - 3.4), rng.range(1.2, size.y - 1.2));
                if (p - size / 2.0).length() > 2.6 {
                    let s = rng.range(0.4, 0.8);
                    block(c, 0, Paint::Metal, p - s, p + s, top, top + s * 1.6);
                }
            }
            if floors > 3 {
                let q = f.at(Vec2::new(HALL + 0.8, 0.9));
                c.put(0, &BlockModel::new().cube(Paint::Iron, [0.0, 3.0, 0.0], [0.1, 6.0, 0.1]).cube(Paint::Iron, [0.0, 4.2, 0.0], [1.2, 0.05, 0.05]).cube(Paint::Red, [0.0, 6.1, 0.0], [0.2, 0.2, 0.2]), Vec3::new(q.x, top, q.y), 0.0);
                c.lamps.push(Lamp { at: Vec3::new(q.x, top + 6.1, q.y) + corner, rgb: [1.0, 0.12, 0.08], power: 0.5, reach: 16.0, flickers: true });
            }
        }
    }

    // A sign over the door of what sold something.
    if matches!(sort, Sort::Shop | Sort::Diner | Sort::Hotel | Sort::Garage | Sort::Clinic) {
        let paint = *rng.pick(&[Paint::Red, Paint::Blue, Paint::Green, Paint::Violet, Paint::Glow, Paint::Aether]).unwrap_or(&Paint::Red);
        let on = rng.chance(0.45);
        let wide = (size.x * 0.32).min(3.6);
        let (y, u) = (base + DOOR_TALL + 0.35, size.x / 2.0);
        let (lo, hi) = f.rect(Vec2::new(u - wide, -0.2), Vec2::new(u + wide, -0.02));
        c.seen(0, Paint::Dark, Vec3::new(lo.x, y, lo.y), Vec3::new(hi.x, y + 0.75, hi.y));
        let words: String = plan.name.chars().take(20).collect();
        let out = f.dir(Vec2::NEG_Y);
        let q = f.at(Vec2::new(u, -0.23));
        let high = (wide * 2.0 / (words.len().max(4) as f32 * 0.98)).min(0.42);
        c.put(0, &super::tableaux::letters(&words, if on { paint } else { Paint::Cream }, high, high * 0.17), Vec3::new(q.x, y + 0.37, q.y), out.x.atan2(out.y));
        if on {
            let q = f.at(Vec2::new(u, -1.1));
            c.lamps.push(Lamp { at: Vec3::new(q.x, y + 0.3, q.y) + corner, rgb: paint.rgb(), power: 0.55, reach: 12.0, flickers: rng.chance(0.5) });
            c.offers(super::super::data::touch::Touchy::Neon, Vec3::new(q.x, y + 0.37, q.y) + corner, out.x.atan2(out.y));
        }
    }
    let (lo, hi) = f.rect(Vec2::ZERO, size);
    c.homes.push(Home { min: Vec3::new(lo.x, plan.base - 0.3, lo.y) + corner, max: Vec3::new(hi.x, top + if sort.pitched() { 0.0 } else { 2.5 }, hi.y) + corner, name: plan.name, floors, tower: sort.tower(), sort });
    usize::from(home)
}

/// So many of the things of a room it is never without.
const NEEDED: usize = 2;
/// After so many tries a bed is put along a wall.
const SIDEWAYS: usize = 20;
/// And after so many it may stand nearer to a door.
const CLOSER: usize = 70;
/// Metres round a heap of rubbish and round a page in which nothing stands.
const MESS_ROOM: f32 = 0.45;
const PAGE_ROOM: f32 = 0.2;

/// Somewhere on the floor of a room where nothing stands.
fn bare(rng: &mut Rng, (a, b): Rect, taken: &[Stood], room: f32) -> Option<Vec2> {
    (0..12).map(|_| Vec2::new(rng.range(a.x + 0.9, b.x - 0.9), rng.range(a.y + 0.9, b.y - 0.9))).find(|p| taken.iter().all(|t| t.at.distance(*p) > t.reach + room))
}

/// Something that stands in a room: its middle, half its size, how far it reaches, and where one is who uses it.
struct Stood {
    at: Vec2,
    half: Vec2,
    reach: f32,
    front: Vec2,
}

/// Half the room somebody needs who walks between things.
const BODY: f32 = 0.38;

/// Whether one still gets from every door of a room to every other, to its middle, and to all that stands in it.
fn passes((a, b): Rect, ways: &[Way], taken: &[Stood]) -> bool {
    const CELL: f32 = 0.25;
    // How far off a wall's middle one walks.
    let (lo, hi) = (a + INNER / 2.0 + BODY, b - INNER / 2.0 - BODY);
    let many = ((hi - lo) / CELL).ceil().max(Vec2::ONE).as_uvec2() + 1;
    let (nx, ny) = (many.x as usize, many.y as usize);
    let step = (hi - lo) / Vec2::new((nx - 1) as f32, (ny - 1) as f32);
    let spot = |x: usize, y: usize| lo + step * Vec2::new(x as f32, y as f32);
    let near = |p: Vec2| { let q = ((p.clamp(lo, hi) - lo) / step).round(); q.y as usize * nx + q.x as usize };
    let mut free: Vec<bool> = (0..nx * ny).map(|i| { let p = spot(i % nx, i / nx); taken.iter().all(|t| { let d = (p - t.at).abs() - t.half; d.x > BODY || d.y > BODY }) }).collect();
    let doors = ways.iter().filter(|(p, _)| (p.x > a.x - 0.01 && p.x < b.x + 0.01 && p.y > a.y - 0.01 && p.y < b.y + 0.01) && (p.x - a.x).abs().min((p.x - b.x).abs()).min((p.y - a.y).abs()).min((p.y - b.y).abs()) < 0.01).filter(|w| w.1 == WAY_FREE);
    let to: Vec<usize> = doors.map(|w| near(w.0)).chain(taken.iter().map(|t| near(t.front))).collect();
    let Some(first) = to.first().copied() else { return true };
    if !free[first] { return false }
    let (mut left, mut been) = (vec![first], vec![false; nx * ny]);
    free[first] = false;
    while let Some(i) = left.pop() {
        been[i] = true;
        let (x, y) = (i % nx, i / nx);
        for (ok, o) in [(x > 0, i.wrapping_sub(1)), (x + 1 < nx, i + 1), (y > 0, i.wrapping_sub(nx)), (y + 1 < ny, i + nx)] {
            if ok && free[o] { free[o] = false; left.push(o) }
        }
    }
    // The middle: whoever lives there stands about there.
    const ABOUT: f32 = 1.2;
    let mid = (a + b) / 2.0;
    to.iter().all(|i| been[*i]) && (0..nx * ny).any(|i| been[i] && spot(i % nx, i / nx).distance(mid) < ABOUT)
}

/// Stands a thing against a wall of a room, where it is in nobody's way.
#[allow(clippy::too_many_arguments)]
fn stand(c: &mut Chunk, rng: &mut Rng, f: &Frame, layer: usize, thing: Thing, (a, b): Rect, y: f32, ways: &[Way], taken: &mut Vec<Stood>, sort: Sort) -> bool {
    let facts = thing.facts();
    let (w, d) = (facts.size.x, facts.size.z);
    // What a room is there for gets its place first, and more tries at it.
    for tries in 0..if taken.len() < NEEDED { 110 } else { 9 } {
        let side = rng.below(4);
        // Free-standing ones stand anywhere; tables in the middle.
        // An inner wall is thinner than an outer one, and nothing stands off it.
        let size = f.size();
        let gap = |outer: bool| if outer { WALL * 1.12 + 0.02 } else { INNER / 2.0 + 0.02 };
        // What is longer than it is wide stands along the wall where it does not fit away from it.
        let along = d > w && tries >= SIDEWAYS;
        // Better a little close to a door than not there at all.
        let tight = if tries >= CLOSER { 0.82 } else { 1.0 };
        let (w, d) = if along { (d, w) } else { (w, d) };
        let (at, face) = match side {
            0 if b.x - a.x > w + 0.8 => (Vec2::new(rng.range(a.x + w / 2.0 + 0.3, b.x - w / 2.0 - 0.3), a.y + d / 2.0 + gap(a.y < 0.01)), Vec2::Y),
            1 if b.x - a.x > w + 0.8 => (Vec2::new(rng.range(a.x + w / 2.0 + 0.3, b.x - w / 2.0 - 0.3), b.y - d / 2.0 - gap(b.y > size.y - 0.01)), Vec2::NEG_Y),
            2 if b.y - a.y > w + 0.8 => (Vec2::new(a.x + d / 2.0 + gap(a.x < 0.01), rng.range(a.y + w / 2.0 + 0.3, b.y - w / 2.0 - 0.3)), Vec2::X),
            3 if b.y - a.y > w + 0.8 => (Vec2::new(b.x - d / 2.0 - gap(b.x > size.x - 0.01), rng.range(a.y + w / 2.0 + 0.3, b.y - w / 2.0 - 0.3)), Vec2::NEG_X),
            _ => continue,
        };
        let half = if face.x == 0.0 { Vec2::new(w, d) / 2.0 } else { Vec2::new(d, w) / 2.0 };
        // Nothing in front of a way through: somebody has to fit past.
        let clear = |(p, free): &Way| ((*p - at).abs() - half).max(Vec2::ZERO).length() > *free * tight;
        let reach = half.length();
        if !ways.iter().all(clear) || taken.iter().any(|t| t.at.distance(at) < t.reach + reach * 0.95 + 0.25) {
            continue;
        }
        taken.push(Stood { at, half, reach, front: at + face * (d / 2.0 + BODY + 0.1) });
        if !passes((a, b), ways, taken) { taken.pop(); continue }
        let (q, toward) = (f.at(at), f.dir(face));
        put_down(c, rng, layer, thing, Vec3::new(q.x, y, q.y), toward, along, sort != Sort::Home);
        return true;
    }
    false
}

/// Puts a thing down there, looking that way (or lying along the wall behind it), with all that it is for: what it stops, what is in it and what it does.
#[allow(clippy::too_many_arguments)]
fn put_down(c: &mut Chunk, rng: &mut Rng, layer: usize, thing: Thing, at: Vec3, toward: Vec2, along: bool, holds: bool) {
        let facts = thing.facts();
        let (q, y) = (Vec2::new(at.x, at.z), at.y);
        let (w, d) = if along { (facts.size.z, facts.size.x) } else { (facts.size.x, facts.size.z) };
        let yaw = toward.x.atan2(toward.y) + if along { FRAC_PI_2 } else { 0.0 };
        let model = thing.model(rng);
        c.put(layer, &model, Vec3::new(q.x, y, q.y), yaw);
        let corner = c.corner();
        let turned = if toward.x.abs() > toward.y.abs() { Vec2::new(d, w) } else { Vec2::new(w, d) } / 2.0;
        if facts.size.y > 0.1 {
            c.solid(Vec3::new(q.x - turned.x, y, q.y - turned.y) + corner, Vec3::new(q.x + turned.x, y + facts.size.y, q.y + turned.y) + corner, 0);
        }
        if let Some(what) = thing.touched() {
            let foot = Vec3::new(q.x, y, q.y) + corner;
            if what == super::super::data::touch::Touchy::Sofa {
                // Room for two: each half is a seat.
                let aside = glam::Quat::from_rotation_y(yaw) * Vec3::X * super::touch::HALF_SOFA;
                c.offers(what, foot - aside, yaw);
                c.offers(what, foot + aside, yaw).twin = true;
            } else { c.offers(what, foot, yaw); }
        }
        let front = Vec3::new(q.x, y + facts.size.y.min(1.1), q.y) + corner + Vec3::new(toward.x, 0.0, toward.y) * (d * 0.4);
        if let Some(kind) = facts.holds
            && holds {
                c.holds.push(Hold { at: front, kind, locked: matches!(kind, Holds::Safe | Holds::GunSafe) || (kind == Holds::Rack && rng.chance(0.6)) || (kind == Holds::Locker && rng.chance(0.25)), least: if matches!(kind, Holds::Safe | Holds::GunSafe) { Rare::Good } else { Rare::Plain } });
            }
        if let Some(does) = facts.station {
            c.stations.push((does, front));
        }
}

/// How wide and deep a garage beside a house is, from outside (m), how high to its roof, and how wide the posts beside the gate are.
pub(super) const GARAGE: Vec2 = Vec2::new(6.0, 7.4);
const GARAGE_TALL: f32 = 2.9;
const GARAGE_POST: f32 = 0.55;
/// How often there is a safe with guns in one.
const GARAGE_SAFE: f32 = 0.35;

/// A garage: open to the street, room for a car in the middle, and round it what somebody mended cars with. `mid` is the middle of
/// its gate, and it goes back from there toward `back`, 1 or -1 along z.
pub(super) fn garage(c: &mut Chunk, rng: &mut Rng, mid: Vec2, back: f32) {
    let paint = *rng.pick(&[Paint::Cream, Paint::Brick, Paint::Metal, Paint::Wood]).unwrap_or(&Paint::Cream);
    let (half, deep) = (GARAGE.x / 2.0, GARAGE.y);
    let wall = |c: &mut Chunk, paint: Paint, a: (f32, f32, f32), b: (f32, f32, f32), solid: bool| {
        let (p, q) = (Vec3::new(mid.x + a.0, a.1, mid.y + back * a.2), Vec3::new(mid.x + b.0, b.1, mid.y + back * b.2));
        if solid { c.block(0, paint, p.min(q), p.max(q)) } else { c.seen(0, paint, p.min(q), p.max(q)) }
    };
    // The floor lies a finger over the ground.
    wall(c, Paint::Concrete, (-half + 0.03, -0.3, -0.25), (half - 0.03, 0.05, deep - 0.03), true);
    wall(c, paint, (-half, -0.2, 0.0), (-half + WALL, GARAGE_TALL, deep), true);
    wall(c, paint, (half - WALL, -0.2, 0.0), (half, GARAGE_TALL, deep), true);
    wall(c, paint, (-half + WALL, -0.2, deep - WALL), (half - WALL, GARAGE_TALL, deep), true);
    for s in [-1.0_f32, 1.0] { wall(c, paint, (s * (half - WALL), -0.2, 0.02), (s * (half - GARAGE_POST), GARAGE_TALL, 0.02 + WALL), true) }
    wall(c, paint, (-half + GARAGE_POST, 2.45, 0.02), (half - GARAGE_POST, GARAGE_TALL, 0.02 + WALL), true);
    wall(c, Paint::Slate, (-half - 0.2, GARAGE_TALL, -0.35), (half + 0.2, GARAGE_TALL + 0.16, deep + 0.2), true);
    // The gate is rolled up under the roof; its last slats still hang down.
    let roll = BlockModel::new().cylinder(Paint::Metal, [0.0, 0.0, 0.0], [0.34, GARAGE.x - GARAGE_POST * 2.0, 0.34]).rotated([0.0, 0.0, 90.0]);
    c.put(0, &roll, Vec3::new(mid.x, 2.66, mid.y + back * (WALL + 0.22)), 0.0);
    for i in 0..3 { wall(c, Paint::Metal, (-half + GARAGE_POST, 2.36 - i as f32 * 0.1, 0.1), (half - GARAGE_POST, 2.44 - i as f32 * 0.1, 0.14), false) }
    // Oil on the floor, where the car stood.
    wall(c, Paint::Dark, (-0.45, 0.04, 3.1), (0.5, 0.062, 3.9), false);
    let corner = c.corner();
    let to = |x: f32, z: f32| Vec3::new(mid.x + x, 0.05, mid.y + back * z);
    // One end wall and two sides, and what stands there.
    let (rear, side) = (deep - WALL - 0.03, half - WALL - 0.03);
    let s = if rng.chance(0.5) { 1.0 } else { -1.0 };
    let mut put = |c: &mut Chunk, thing: Thing, on_side: Option<f32>, along: f32| {
        let d = thing.facts().size.z / 2.0;
        match on_side {
            None => put_down(c, rng, 0, thing, to(along, rear - d), Vec2::new(0.0, -back), false, true),
            Some(k) => put_down(c, rng, 0, thing, to(k * (side - d), along), Vec2::new(-k, 0.0), false, true),
        }
    };
    put(c, Thing::Bench, None, -s * 1.35);
    put(c, Thing::PartsRack, None, s * 0.75);
    put(c, Thing::Tyres, None, s * 2.15);
    let odd = |n: u32| (mid.x * 7.3 + mid.y * 3.1 + n as f32 * 0.37).rem_euclid(1.0);
    put(c, if odd(1) < GARAGE_SAFE { Thing::GunSafe } else { Thing::Toolbox }, Some(-s), 4.9);
    put(c, if odd(2) < 0.5 { Thing::Engine } else { Thing::Crate }, Some(-s), 1.4);
    if odd(3) < 0.6 { put(c, if odd(1) < GARAGE_SAFE { Thing::Toolbox } else { Thing::Shelf }, Some(s), 1.7) }
    c.lairs.push(to(0.0, 1.0) + corner);
    if odd(4) < 0.4 {
        c.lamps.push(Lamp { at: to(-s * 1.3, 2.3) + corner + Vec3::Y * 2.2, rgb: [1.0, 0.72, 0.4], power: 0.07, reach: 8.0, flickers: odd(5) < 0.5 });
        let lamp = BlockModel::new().cylinder(Paint::Dark, [0.0, 2.66, 0.0], [0.03, 0.38, 0.03]).cone(Paint::Mustard, [0.0, 2.44, 0.0], [0.4, 0.18, 0.4]).cylinder(Paint::Glow, [0.0, 2.33, 0.0], [0.12, 0.08, 0.12]);
        c.put(0, &lamp, to(-s * 1.3, 2.3), 0.0);
    }
}

/// One of those machines on a pavement, its back to a wall.
pub(super) fn vending(c: &mut Chunk, rng: &mut Rng, at: Vec3, toward: Vec2) { put_down(c, rng, 0, Thing::Vending, at, toward, false, true) }

#[cfg(test)]
mod tests {
    use crate::sim::{make::make, world::World};
    use glam::{IVec2, Vec3};
    use oz_core::model::{Paint, Shape};
    use std::collections::HashMap;

    /// Faces of houses that lie in one plane and look the same way: which is seen changes with every
    /// step. Those one after the other in a list are drawn a hair apart and do not count.
    #[test]
    fn no_wall_fights_with_another_over_which_is_seen() {
        // Metres: what is thinner than this is a line nobody sees.
        const LEAST: f32 = 0.03;
        let (mut worst, mut all) = (HashMap::<String, (usize, String)>::new(), 0);
        for (seed, x, z) in [(44, 0, 0), (44, 1, 0), (44, 0, 1), (44, 4, -2), (44, 3, -2), (44, 4, -1), (1, 1, 1), (1, -1, 0), (7, 5, 3), (7, 2, 2)] {
            let c = make(&World::new(seed), IVec2::new(x, z));
            let boxes: Vec<(usize, usize, Paint, Vec3, Vec3)> = c.layers.iter().enumerate().flat_map(|(l, layer)| layer.model.parts.iter().enumerate().filter(|(_, p)| p.shape == Shape::Cube && p.rot.is_near_identity()).map(move |(i, p)| (l, i, p.paint, p.pos - p.size / 2.0, p.pos + p.size / 2.0))).filter(|b| (b.4 - b.3).max_element() > 1.0).collect();
            let mut planes: HashMap<(usize, bool, i32), Vec<usize>> = HashMap::new();
            for (n, b) in boxes.iter().enumerate() {
                for k in 0..3 { for up in [false, true] { planes.entry((k, up, ((if up { b.4[k] } else { b.3[k] }) * 2000.0).round() as i32)).or_default().push(n) } }
            }
            for ((k, up, _), list) in planes {
                for (n, a) in list.iter().enumerate() {
                    for b in &list[n + 1..] {
                        let (a, b) = (&boxes[*a], &boxes[*b]);
                        if a.0 == b.0 && a.1 % 12 != b.1 % 12 { continue }
                        let (mut lo, mut hi) = (a.3.max(b.3), a.4.min(b.4));
                        if (0..3).any(|i| i != k && hi[i] - lo[i] < LEAST) { continue }
                        let at = if up { a.4[k] } else { a.3[k] };
                        (lo[k], hi[k]) = (at, at);
                        // Under something else nobody sees it, nor from below the ground.
                        let mut out = (lo + hi) / 2.0;
                        out[k] += if up { 0.01 } else { -0.01 };
                        if boxes.iter().any(|b| out.cmpgt(b.3).all() && out.cmplt(b.4).all()) || (k == 1 && !up && at < 0.3) { continue }
                        all += 1;
                        let what = format!("{:?} {:?} {}{}", a.2, b.2, if up { '+' } else { '-' }, ['x', 'y', 'z'][k]);
                        let e = worst.entry(what).or_insert((0, format!("{seed} {x},{z}: {lo} to {hi}, layers {} {}", a.0, b.0)));
                        e.0 += 1;
                    }
                }
            }
        }
        let mut worst: Vec<_> = worst.into_iter().collect();
        worst.sort_by_key(|w| std::cmp::Reverse(w.1.0));
        assert!(all == 0, "{all} of them: {worst:#?}");
    }
}
