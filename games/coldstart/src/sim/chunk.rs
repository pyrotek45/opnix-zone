//! One chunk as it is made: what it looks like, what it is hard against, and what there is to do.
//! Nothing in here ever changes; what players do to a place is kept beside it (see
//! [`super::places`]).

use super::world::{CELL, CHUNK, Land, SIDE};
use crate::data::stuff::Rare;
use glam::{IVec2, Quat, Vec2, Vec3};
use oz_core::model::{Anim, BlockModel, Paint, Part, Shape};
use serde::{Deserialize, Serialize};

/// Something hard, square with the world.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub min: Vec3,
    pub max: Vec3,
    /// 0, or one more than the number of the opening it closes.
    pub gate: u16,
    /// 0, or one more than the number of the thing to touch it is: what is broken is no longer in the way.
    pub thing: u16,
}

/// A door or a window that can be opened, broken and boarded up.
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub mid: Vec3,
    pub half: Vec3,
    pub door: bool,
    /// Out of the house.
    pub out: Vec3,
    pub home: u16,
}

/// What things are kept in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Holds { Fridge, Cupboard, Drawers, Wardrobe, Shelf, Locker, Crate, Register, Toolbox, Cabinet, Safe, Bin, Trunk, Rack, Prize, Bag, Pump, GunSafe, PartsRack, Engine, Vending, Suitcase, Mailbox }


impl Holds {
    /// Every one of them.
    pub const ALL: [Holds; 23] = [Holds::Fridge, Holds::Cupboard, Holds::Drawers, Holds::Wardrobe, Holds::Shelf, Holds::Locker, Holds::Crate, Holds::Register, Holds::Toolbox, Holds::Cabinet, Holds::Safe, Holds::Bin, Holds::Trunk, Holds::Rack, Holds::Prize, Holds::Bag, Holds::Pump, Holds::GunSafe, Holds::PartsRack, Holds::Engine, Holds::Vending, Holds::Suitcase, Holds::Mailbox];
    pub fn name(self) -> &'static str {
        ["FRIDGE", "CUPBOARD", "DRAWERS", "WARDROBE", "SHELF", "LOCKER", "CRATE", "TILL", "TOOLBOX", "MEDICINE CABINET", "SAFE", "BIN", "BOOT", "GUN RACK", "THE GOOD CHEST", "BAG", "PUMP", "GUN SAFE", "CAR PARTS", "ENGINE", "VENDING MACHINE", "SUITCASE", "MAILBOX"][self as usize]
    }
}

/// Something to look into.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub at: Vec3,
    pub kind: Holds,
    pub locked: bool,
    /// The least that is in it.
    pub least: Rare,
}

/// Something to do something at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Station { Bench, Stove, Bed, Fire, Stash, Radio, Quests, Guitar, Dummy, Piano, Tap, Window, Slots, Bell, Race, Range, Mast, Magnet, Wheel, Dice, Ride, Firework, Speaker, Halt,
}

/// Somebody who lives here, and what they do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Job { Trader, Mechanic, Cook, Teacher, Keeper, Friend, Resident }

/// Somebody.
#[derive(Clone, Debug)]
pub struct Person {
    pub at: Vec3,
    pub yaw: f32,
    pub name: String,
    pub job: Job,
    pub seed: u32,
}

/// A light somebody left on.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: Vec3,
    pub rgb: [f32; 3],
    pub power: f32,
    pub reach: f32,
    pub flickers: bool,
}

/// What a car is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum CarKind { Hatch, Pickup, Van, Truck, Bike }

/// A car that might still go.
#[derive(Clone, Copy, Debug)]
pub struct CarSpot {
    pub at: Vec3,
    pub yaw: f32,
    pub kind: CarKind,
    /// How good a state it is in, from 0 to 1.
    pub state: f32,
}

/// A house, for saying where one is.
#[derive(Clone, Debug)]
pub struct Home {
    pub min: Vec3,
    pub max: Vec3,
    pub name: String,
    pub floors: u8,
    pub tower: bool,
    /// What it is.
    pub sort: super::build::Sort,
}

/// Part of what a chunk looks like, shown from so near.
#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub model: BlockModel,
    /// Metres; 0 is from as far as anything is.
    pub reach: f32,
    pub middle: Vec3,
}

/// A strip along the ground: roads, trails, rails.
#[derive(Clone, Debug)]
pub struct Ribbon {
    pub points: Vec<Vec3>,
    pub half: f32,
    pub paint: Paint,
    pub lift: f32,
    /// A broken line down the middle.
    pub line: bool,
}

/// Something that is everywhere, drawn from a few shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[rustfmt::skip]
pub enum Scenery { Pine, Birch, DeadTree, Stump, Rock, Boulder, Bush, Grass, Shard, Reed, Crop, Snag }

/// One of those.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub what: Scenery,
    pub at: Vec3,
    pub yaw: f32,
    pub size: f32,
}

/// A whole chunk.
#[derive(Clone, Debug)]
pub struct Chunk {
    pub at: IVec2,
    pub land: Land,
    pub level: u8,
    pub heights: Vec<f32>,
    pub ground: Vec<Paint>,
    pub layers: Vec<Layer>,
    pub ribbons: Vec<Ribbon>,
    pub scenery: Vec<Stand>,
    pub solids: Vec<Solid>,
    /// Which solids are in which square and storey: `kept[starts[n]..starts[n + 1]]` for the n-th.
    starts: Vec<u32>,
    kept: Vec<u16>,
    /// How low the lowest storey begins, and how many there are.
    low: f32,
    storeys: usize,
    pub gates: Vec<Gate>,
    pub holds: Vec<Hold>,
    /// The shafts of its elevators.
    pub shafts: Vec<super::lift::Shaft>,
    /// The feet of the stairs of its towers.
    pub feet: Vec<super::garrison::Foot>,
    pub stations: Vec<(Station, Vec3)>,
    pub people: Vec<Person>,
    pub lamps: Vec<Lamp>,
    pub cars: Vec<CarSpot>,
    pub homes: Vec<Home>,
    /// Heaps of rubbish that can be cleared away.
    pub mess: Vec<Vec3>,
    /// What else a hand can be laid on, and the rooms they stand in.
    pub touches: Vec<super::touch::Touch>,
    pub spaces: Vec<super::furnish::Space>,
    /// Pages to be read, and which.
    pub pages: Vec<(Vec3, u16)>,
    /// Where things that hunt may be found standing: indoors, and out.
    pub lairs: Vec<Vec3>,
    pub open: Vec<Vec3>,
    /// Where the worst of the building waits, at the top of it.
    pub throne: Option<Vec3>,
    /// What the place is called, when it has a name.
    pub name: Option<String>,
    /// What is to be come across here.
    pub finds: Vec<super::finds::Found>,
    /// Each thing that was put down whole, and the boxes of what can be used.
    pub stood: Vec<super::contact::Stood>,
    pub lies: super::contact::Lies,
}

/// Metres a solid may reach over the edge of its chunk: a boulder does, and an eave.
pub const OVER: f32 = 3.0;
/// Metres: what is turned is hard in pieces of this size, so that there is no wall of air round it.
const PIECE: f32 = 0.4;

/// Metres along one square of the grid solids are kept in.
const SQUARE: f32 = 4.0;
const SQUARES: usize = 16;
/// How high one storey of them is, and how many there are at most: what is higher is in the highest. A tower has all its floors
/// over each other, and whoever walks on one of them has nothing to do with the others.
const STOREY: f32 = 4.0;
const STOREYS: usize = 24;

impl Chunk {
    pub fn new(at: IVec2, land: Land, level: u8) -> Self {
        Self {
            at, land, level, heights: vec![0.0; SIDE * SIDE], ground: vec![Paint::Mud; (SIDE - 1) * (SIDE - 1)], layers: vec![Layer::default()], ribbons: Vec::new(), scenery: Vec::new(), solids: Vec::new(), starts: Vec::new(), kept: Vec::new(), low: 0.0, storeys: 0,
            gates: Vec::new(), holds: Vec::new(), shafts: Vec::new(), feet: Vec::new(), stations: Vec::new(), people: Vec::new(), lamps: Vec::new(), cars: Vec::new(), homes: Vec::new(), mess: Vec::new(), touches: Vec::new(), spaces: Vec::new(), pages: Vec::new(), lairs: Vec::new(), open: Vec::new(), throne: None, name: None, finds: Vec::new(), stood: Vec::new(), lies: super::contact::Lies::default(),
        }
    }

    /// Its corner.
    pub fn corner(&self) -> Vec3 {
        Vec3::new(self.at.x as f32 * CHUNK, 0.0, self.at.y as f32 * CHUNK)
    }

    /// The height of the ground, on the very triangles that are drawn.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let c = self.corner();
        let (fx, fz) = (((x - c.x) / CELL).clamp(0.0, 31.999), ((z - c.z) / CELL).clamp(0.0, 31.999));
        let (i, k) = (fx as usize, fz as usize);
        let (u, v) = (fx - i as f32, fz - k as f32);
        let h = |i: usize, k: usize| self.heights[k * SIDE + i];
        let (a, b, c, d) = (h(i, k), h(i + 1, k), h(i, k + 1), h(i + 1, k + 1));
        if u + v <= 1.0 { a + (b - a) * u + (c - a) * v } else { d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v) }
    }

    pub fn solid(&mut self, min: Vec3, max: Vec3, gate: u16) {
        self.solids.push(Solid { min, max, gate, thing: 0 });
    }

    /// Something hard that is turned. `foot` is the middle of its underside, in the world.
    pub fn turned(&mut self, foot: Vec3, half: Vec2, tall: f32, yaw: f32) {
        let (s, k) = yaw.sin_cos();
        let square = (s * k).abs() < 0.02;
        let many = if square { Vec2::ONE } else { (half * 2.0 / PIECE).ceil().max(Vec2::ONE) };
        let part = half * 2.0 / many;
        let reach = Vec3::new(k.abs() * part.x + s.abs() * part.y, 0.0, s.abs() * part.x + k.abs() * part.y) / 2.0;
        for i in 0..many.x as usize {
            for j in 0..many.y as usize {
                let p = (Vec2::new(i as f32, j as f32) + 0.5) * part - half;
                let mid = foot + Quat::from_rotation_y(yaw) * Vec3::new(p.x, 0.0, p.y);
                self.solid(mid - reach, mid + reach + Vec3::Y * tall, 0);
            }
        }
    }

    /// A block that is both seen and hard, in the chunk's own metres.
    pub fn block(&mut self, layer: usize, paint: Paint, min: Vec3, max: Vec3) {
        self.seen(layer, paint, min, max);
        let c = self.corner();
        self.solid(min + c, max + c, 0);
    }
    /// One that is only seen.
    pub fn seen(&mut self, layer: usize, paint: Paint, min: Vec3, max: Vec3) {
        self.layers[layer].model.parts.push(Part { shape: Shape::Cube, paint, pos: (min + max) / 2.0, size: (max - min).max(Vec3::splat(0.004)), rot: Quat::IDENTITY, anim: Anim::None });
    }
    /// A model put down somewhere, turned.
    pub fn put(&mut self, layer: usize, model: &BlockModel, at: Vec3, yaw: f32) {
        let turn = Quat::from_rotation_y(yaw);
        let from = self.layers[layer].model.parts.len();
        if let Some((lo, hi)) = model.bounds() {
            let section = super::contact::Section::new(self.corner() + at + turn * ((lo + hi) / 2.0), turn, (hi - lo) / 2.0);
            self.stood.push(super::contact::Stood { layer: layer as u32, from: from as u32, to: (from + model.parts.len()) as u32, section });
        }
        self.layers[layer].model.parts.extend(model.parts.iter().map(|p| Part { pos: at + turn * p.pos, rot: turn * p.rot, ..*p }));
        self.layers[layer].model.hulls.extend(model.hulls.iter().map(|h| oz_core::model::Hull { points: h.points.iter().map(|p| at + turn * *p).collect(), ..h.clone() }));
    }

    /// The storeys that lie between two heights.
    fn storeys_of(&self, lo: f32, hi: f32) -> std::ops::RangeInclusive<usize> {
        let storey = |y: f32| (((y - self.low) / STOREY).floor().max(0.0) as usize).min(self.storeys.saturating_sub(1));
        storey(lo)..=storey(hi)
    }

    /// Sorts the solids into their squares. Once, when all of them are there.
    pub fn sort(&mut self) {
        let c = self.corner();
        let square = |v: f32| ((v / SQUARE).floor().max(0.0) as usize).min(SQUARES - 1);
        let (low, high) = self.solids.iter().fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s.min.y), b.max(s.max.y)));
        if self.solids.is_empty() { return }
        (self.low, self.storeys) = (low, (((high - low) / STOREY).ceil() as usize).clamp(1, STOREYS));
        let places = |s: &Solid| {
            let (is, ks) = (square(s.min.x - c.x)..=square(s.max.x - c.x), square(s.min.z - c.z)..=square(s.max.z - c.z));
            self.storeys_of(s.min.y, s.max.y).flat_map(move |y| { let is = is.clone(); ks.clone().flat_map(move |k| is.clone().map(move |i| (y * SQUARES + k) * SQUARES + i)) })
        };
        // First how many there are in each, and then what they are.
        let mut starts = vec![0u32; self.storeys * SQUARES * SQUARES + 1];
        for s in &self.solids { for n in places(s) { starts[n + 1] += 1 } }
        for n in 1..starts.len() { starts[n] += starts[n - 1] }
        let mut next = starts.clone();
        let mut kept = vec![0u16; *starts.last().unwrap_or(&0) as usize];
        for (m, s) in self.solids.iter().enumerate() { for n in places(s) { kept[next[n] as usize] = m as u16; next[n] += 1 } }
        (self.starts, self.kept) = (starts, kept);
    }

    /// Everything hard that may touch a box, by square and storey: some may come twice.
    pub fn near(&self, min: Vec3, max: Vec3) -> impl Iterator<Item = &Solid> {
        let c = self.corner();
        let square = |v: f32| ((v / SQUARE).floor().max(0.0) as usize).min(SQUARES - 1);
        let (lo, hi) = (min - c, max - c);
        // What reaches over the edge is in the squares along it.
        let away = hi.x < -OVER || hi.z < -OVER || lo.x > CHUNK + OVER || lo.z > CHUNK + OVER || self.storeys == 0;
        let (is, ks) = (square(lo.x)..=square(hi.x), square(lo.z)..=square(hi.z));
        let all = if away { None } else { Some(self.storeys_of(min.y, max.y)) };
        all.into_iter().flatten().flat_map(move |y| { let is = is.clone(); ks.clone().flat_map(move |k| is.clone().map(move |i| (y * SQUARES + k) * SQUARES + i)) })
            .flat_map(|n| self.kept[self.starts[n] as usize..self.starts[n + 1] as usize].iter()).map(|n| &self.solids[*n as usize])
    }

    /// The house a place is in.
    pub fn home(&self, at: Vec3) -> Option<(usize, &Home)> {
        self.homes.iter().enumerate().find(|(_, h)| at.cmpge(h.min).all() && at.cmple(h.max).all())
    }
}
