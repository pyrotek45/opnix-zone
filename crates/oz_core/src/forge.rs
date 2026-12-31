//! Maps players build themselves: a catalogue of props ([`props`]), a map as a base world
//! with a list of placed objects ([`ForgeMap`]), and how those objects collide and are drawn.
//!
//! Everything about an object is small whole numbers, so a map is cheap to send, compares
//! exactly and is the same on every machine. An object turns in steps of 15 degrees; what it
//! collides with stays axis-aligned boxes like the rest of the world (see [`crate::collide`]):
//! at quarter turns they are exact, in between a box is cut into thin slices that follow it.

pub mod file;
pub mod props;
pub mod starters;

use crate::{
    collide::{Aabb, Ramp, StaticWorld},
    lighting::Flicker,
    material::Material,
    model::{Anim, BlockModel, Hull, Paint, Part},
    worldgen::{Biome, Block, Clutter, ClutterKind, DoorSpec, Ladder, Layout, MapLight, Weather, WindowSpec, World, WorldRecipe, battlefield::VehicleKind},
};
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

pub use props::{catalogue, prop};

/// Most objects one map holds.
pub const MAX_OBJECTS: usize = 1500;
/// What a map may spend on objects (see [`Prop::cost`]).
pub const BUDGET: u32 = 6000;
/// Positions are whole steps of this many metres.
pub const UNIT: f32 = 0.05;
/// Turns in a full circle.
pub const TURNS: u8 = 24;
/// A quarter turn, in turns.
pub const QUARTER: u8 = TURNS / 4;
/// How high above the sea things may be built.
pub const CEILING: f32 = 70.0;
/// The sizes an object comes in.
pub const SIZES: [f32; 9] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];
/// The index of full size in [`SIZES`].
pub const FULL_SIZE: u8 = 3;
/// Channels teleporters pair up on, and the most checkpoints in a race.
pub const CHANNELS: u8 = 10;
/// Longest map name.
pub const NAME_MAX: usize = 20;
/// The team of an object that belongs to nobody.
pub const NEUTRAL: u8 = 2;
/// Seconds before a pad gives again, by its timer setting; 0 = once a round.
pub const TIMERS: [f32; 8] = [10.0, 20.0, 30.0, 45.0, 60.0, 90.0, 120.0, 0.0];
/// How strong a jump pad, cannon or lift is, by its power setting.
pub const POWERS: [f32; 6] = [0.6, 0.8, 1.0, 1.25, 1.6, 2.0];

/// The menu's shelves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Blocks,
    Floors,
    Walls,
    Cover,
    Nature,
    /// What grows and lies low.
    Undergrowth,
    Industry,
    Town,
    Alien,
    Lights,
    Vehicles,
    Gameplay,
}

impl Category {
    pub const ALL: [Category; 12] = [
        Category::Blocks, Category::Floors, Category::Walls, Category::Cover, Category::Nature, Category::Undergrowth,
        Category::Industry, Category::Town, Category::Alien, Category::Lights, Category::Vehicles,
        Category::Gameplay,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::Blocks => "BLOCKS",
            Category::Floors => "FLOORS",
            Category::Walls => "WALLS",
            Category::Cover => "COVER",
            Category::Nature => "NATURE",
            Category::Undergrowth => "UNDERGROWTH",
            Category::Industry => "INDUSTRY",
            Category::Town => "TOWN",
            Category::Alien => "SCI-FI",
            Category::Lights => "LIGHTS",
            Category::Vehicles => "VEHICLES",
            Category::Gameplay => "GAMEPLAY",
        }
    }
}

/// What an object does besides standing there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Scenery,
    /// Where a team starts and comes back (a neutral one is for anybody).
    Spawn,
    /// Where a team's flag stands and is brought home to.
    Flag,
    /// Ground to hold.
    Hill,
    /// Where the hot core appears.
    Core,
    /// A race gate; its channel is its place in the order.
    Checkpoint,
    /// Where a bomb may be planted.
    BombSite,
    /// Gives the weapon in its setting.
    Weapon,
    Ammo,
    Health,
    /// Extra armour.
    Shield,
    /// More damage for a while.
    Power,
    /// More speed for a while.
    Haste,
    Gear,
    /// Throws whoever steps on it straight up.
    JumpPad,
    /// Throws whoever steps on it up and the way it points.
    Cannon,
    /// A column of air that carries up.
    Lift,
    /// Speeds along the way it points.
    Booster,
    /// Goes to the next one on the same channel.
    Teleporter,
    /// Destroys whoever enters.
    Kill,
    /// Where a vehicle stands, and comes back to once it is lost.
    Vehicle(VehicleKind),
}

impl Role {
    /// Whether its team means anything.
    pub fn has_team(self) -> bool {
        matches!(self, Role::Spawn | Role::Flag | Role::Vehicle(_))
    }

    /// Whether its channel pairs it up (teleporters) or orders it (race gates).
    pub fn has_channel(self) -> bool {
        matches!(self, Role::Teleporter | Role::Checkpoint)
    }

    /// Whether it gives something and then needs a while.
    pub fn has_timer(self) -> bool {
        matches!(self, Role::Weapon | Role::Ammo | Role::Health | Role::Shield | Role::Power | Role::Haste | Role::Gear | Role::Vehicle(_))
    }

    pub fn has_power(self) -> bool {
        matches!(self, Role::JumpPad | Role::Cannon | Role::Lift | Role::Booster)
    }
}

/// A slope to walk up, in the prop's own space: a rectangle rising from `low` to `high`
/// toward one of its sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slope {
    pub min: Vec2,
    pub max: Vec2,
    pub low: f32,
    pub high: f32,
    /// The way up, in quarter turns from -Z (as [`turned`] turns them).
    pub up: u8,
}

/// A light a prop carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: Vec3,
    /// `None`: the colour the object is painted.
    pub paint: Option<Paint>,
    pub intensity: f32,
    pub range: f32,
    pub flicker: Flicker,
    /// Burning: flames lick up from here.
    pub flame: bool,
}

/// Something in the shared world systems a prop turns into when the map is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fixture {
    /// (bottom centre, width, height) of a doorway along the prop's X axis.
    Door(Vec3, f32, f32),
    /// The same for a window pane.
    Window(Vec3, f32, f32),
    /// (foot, height, out from the wall)
    Ladder(Vec3, f32, Vec2),
    Clutter(ClutterKind),
}

/// One entry of the catalogue.
#[derive(Clone, Debug)]
pub struct Prop {
    /// Never changes: saved maps name props by it.
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub cost: u8,
    pub role: Role,
    pub model: BlockModel,
    /// Solid boxes in the prop's own space, with what they are made of.
    pub boxes: Vec<(Aabb, Paint)>,
    pub slopes: Vec<Slope>,
    pub lamps: Vec<Lamp>,
    pub fixtures: Vec<Fixture>,
    /// The paint a repaint replaces.
    pub main: Paint,
    /// Turns only a quarter at a time (slopes, doors and the like need square corners).
    pub square: bool,
}

impl Prop {
    /// Does it move or glow by itself, so it is drawn on its own rather than merged in?
    pub fn lively(&self) -> bool {
        self.role != Role::Scenery || self.model.parts.iter().any(|p| p.anim != Anim::None)
    }

    /// The middle and half size of everything it is, in its own space.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (lo, hi) = self.model.bounds().unwrap_or((Vec3::splat(-0.5), Vec3::splat(0.5)));
        ((lo + hi) * 0.5, ((hi - lo) * 0.5).max(Vec3::splat(0.05)))
    }

    /// The model with its main paint swapped for `paint` (0 = as it comes).
    pub fn painted(&self, paint: u8) -> BlockModel {
        let mut model = self.model.clone();
        if let Some(new) = paint_of(paint) {
            for part in model.parts.iter_mut().filter(|p| p.paint == self.main) {
                part.paint = new;
            }
            for hull in model.hulls.iter_mut().filter(|h| h.paint == self.main) {
                hull.paint = new;
            }
        }
        model
    }
}

/// The paint an object's paint setting means (0: the prop's own).
pub fn paint_of(setting: u8) -> Option<Paint> {
    setting.checked_sub(1).and_then(|i| Paint::ALL.get(i as usize)).copied()
}

/// One placed object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ForgeObject {
    /// Unique in its map; it stays the same while the object is moved and changed.
    pub id: u16,
    /// Index into [`catalogue`].
    pub kind: u16,
    /// In steps of [`UNIT`].
    pub at: [i16; 3],
    /// Steps of a [`TURNS`]th of a circle, counter-clockwise from above.
    pub turn: u8,
    /// Index into [`SIZES`].
    pub size: u8,
    /// 0 = as it comes, else one more than an index into [`Paint::ALL`].
    pub paint: u8,
    /// 0 teal, 1 coral, [`NEUTRAL`].
    pub team: u8,
    /// Teleporter channel or race order.
    pub channel: u8,
    /// A weapon (weapon pads) or an index into [`POWERS`].
    pub value: u8,
    /// Index into [`TIMERS`].
    pub timer: u8,
}

/// Turns a point `turn` steps counter-clockwise (seen from above). Quarter turns are exact.
pub fn turned(p: Vec3, turn: u8) -> Vec3 {
    let turn = turn % TURNS;
    match (turn % QUARTER, turn / QUARTER) {
        (0, 0) => p,
        (0, 1) => Vec3::new(p.z, p.y, -p.x),
        (0, 2) => Vec3::new(-p.x, p.y, -p.z),
        (0, _) => Vec3::new(-p.z, p.y, p.x),
        _ => Quat::from_rotation_y(turn as f32 * TAU / TURNS as f32) * p,
    }
}

/// What an object adds to the world's collision.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub boxes: Vec<(Aabb, Paint)>,
    pub ramps: Vec<Ramp>,
}

/// Step height of the hidden stairs under a slope: well under what a walker steps up.
const RISER: f32 = 0.24;
/// Slices a turned box is cut into are about this wide...
const SLICE: f32 = 0.3;
/// ...but never more than this many.
const MAX_SLICES: usize = 28;

impl ForgeObject {
    pub fn new(kind: u16, at: Vec3) -> Self {
        let mut object = Self { id: 0, kind, at: [0; 3], turn: 0, size: FULL_SIZE, paint: 0, team: NEUTRAL, channel: 0, value: 0, timer: 2 };
        object.place(at);
        if object.prop().is_some_and(|p| p.role.has_power()) {
            object.value = 2;
        }
        object
    }

    pub fn prop(&self) -> Option<&'static Prop> {
        catalogue().get(self.kind as usize)
    }

    pub fn position(&self) -> Vec3 {
        Vec3::new(self.at[0] as f32, self.at[1] as f32, self.at[2] as f32) * UNIT
    }

    pub fn place(&mut self, at: Vec3) {
        let step = |v: f32| (v / UNIT).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        self.at = [step(at.x), step(at.y), step(at.z)];
    }

    pub fn scale(&self) -> f32 {
        SIZES.get(self.size as usize).copied().unwrap_or(1.0)
    }

    pub fn yaw(&self) -> f32 {
        self.turn as f32 * TAU / TURNS as f32
    }

    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw())
    }

    /// The way it points: -Z in its own space.
    pub fn forward(&self) -> Vec3 {
        turned(Vec3::NEG_Z, self.turn)
    }

    /// A point in its own space, in the world.
    pub fn out(&self, local: Vec3) -> Vec3 {
        self.position() + turned(local * self.scale(), self.turn)
    }

    /// Puts every setting back in range, so nothing read from a file or the network can
    /// point past the end of a list. `None` for a prop that does not exist.
    pub fn sane(mut self) -> Option<Self> {
        let prop = self.prop()?;
        self.turn %= TURNS;
        if prop.square {
            self.turn = (self.turn + QUARTER / 2) / QUARTER * QUARTER % TURNS;
        }
        if self.size as usize >= SIZES.len() || prop.role != Role::Scenery && prop.role != Role::Hill && prop.role != Role::Kill {
            self.size = FULL_SIZE;
        }
        if prop.fixtures.iter().any(|f| !matches!(f, Fixture::Ladder(..))) {
            self.size = FULL_SIZE;
        }
        if self.paint as usize > Paint::ALL.len() {
            self.paint = 0;
        }
        self.team = self.team.min(NEUTRAL);
        self.channel %= CHANNELS;
        self.timer = self.timer.min(TIMERS.len() as u8 - 1);
        if prop.role.has_power() {
            self.value = self.value.min(POWERS.len() as u8 - 1);
        }
        let limit = (CEILING / UNIT) as i16;
        self.at[1] = self.at[1].clamp((-6.0 / UNIT) as i16, limit);
        Some(self)
    }

    pub fn power(&self) -> f32 {
        POWERS.get(self.value as usize).copied().unwrap_or(1.0)
    }

    /// The box round it as it stands: (middle, half size), square to the world.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let Some(prop) = self.prop() else { return (self.position(), Vec3::splat(0.5)) };
        let (center, half) = prop.bounds();
        let half = half * self.scale();
        let (s, c) = self.yaw().sin_cos();
        let (s, c) = (s.abs(), c.abs());
        (self.out(center), Vec3::new(half.x * c + half.z * s, half.y, half.x * s + half.z * c))
    }

    /// Everything solid about it, in the world.
    pub fn shape(&self) -> Shape {
        let mut shape = Shape::default();
        let Some(prop) = self.prop() else { return shape };
        let paint = |own: Paint| if own == prop.main { paint_of(self.paint).unwrap_or(own) } else { own };
        for (aabb, own) in &prop.boxes {
            self.solid(aabb, paint(*own), &mut shape.boxes);
        }
        for slope in &prop.slopes {
            self.slope(slope, paint(prop.main), &mut shape);
        }
        shape
    }

    /// One box of the prop, turned: exact at quarter turns, else sliced along its longer way.
    fn solid(&self, aabb: &Aabb, paint: Paint, out: &mut Vec<(Aabb, Paint)>) {
        let scale = self.scale();
        let (center, half) = (self.out(aabb.center), aabb.half * scale);
        if self.turn.is_multiple_of(QUARTER) {
            let half = if (self.turn / QUARTER).is_multiple_of(2) { half } else { Vec3::new(half.z, half.y, half.x) };
            out.push((Aabb::new(center, half), paint));
            return;
        }
        // The turned footprint's corners, going round.
        let corner = |x: f32, z: f32| {
            let p = turned(Vec3::new(x * half.x, 0.0, z * half.z), self.turn);
            Vec2::new(p.x, p.z)
        };
        let corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
        let reach = corners.iter().fold(Vec2::ZERO, |m, c| m.max(c.abs()));
        // Slice across the way it is longest, so a thin wall stays thin.
        let along_x = reach.x >= reach.y;
        let axis = |p: Vec2| if along_x { (p.x, p.y) } else { (p.y, p.x) };
        let length = if along_x { reach.x } else { reach.y };
        let slices = ((2.0 * length / SLICE).ceil() as usize).clamp(1, MAX_SLICES);
        let width = 2.0 * length / slices as f32;
        for i in 0..slices {
            let u = -length + (i as f32 + 0.5) * width;
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for k in 0..4 {
                let (a, b) = (axis(corners[k]), axis(corners[(k + 1) % 4]));
                if (a.0 - u) * (b.0 - u) <= 0.0 && (a.0 - b.0).abs() > 1e-5 {
                    let v = a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0);
                    (lo, hi) = (lo.min(v), hi.max(v));
                }
            }
            if hi > lo {
                let (mid, thick) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
                let (offset, half) = if along_x {
                    (Vec3::new(u, 0.0, mid), Vec3::new(width * 0.5, half.y, thick))
                } else {
                    (Vec3::new(mid, 0.0, u), Vec3::new(thick, half.y, width * 0.5))
                };
                out.push((Aabb::new(center + offset, half), paint));
            }
        }
    }

    /// A slope: hidden stairs to bump into and shoot at, and the smooth face to walk on.
    fn slope(&self, slope: &Slope, paint: Paint, shape: &mut Shape) {
        let turn = self.turn / QUARTER * QUARTER;
        let corner = |p: Vec2| {
            let p = self.position() + turned(Vec3::new(p.x, 0.0, p.y) * self.scale(), turn);
            Vec2::new(p.x, p.z)
        };
        let (a, b) = (corner(slope.min), corner(slope.max));
        let (min, max) = (a.min(b), a.max(b));
        let up = turned(Vec3::NEG_Z, turn + slope.up * QUARTER);
        let up = Vec2::new(up.x.round(), up.z.round());
        let base = self.position().y;
        let (low, high) = (base + slope.low * self.scale(), base + slope.high * self.scale());
        // Where the slope starts, on the side away from the way up.
        let start = Vec2::new(if up.x < 0.0 { max.x } else { min.x }, if up.y < 0.0 { max.y } else { min.y });
        let run = ((max - min) * up.abs()).element_sum().max(0.1);
        let grade = (high - low) / run;
        let steps = (((high - low) / RISER).ceil() as usize).max(1);
        for i in 0..steps {
            let (from, to) = (start + up * run * i as f32 / steps as f32, start + up * run * (i + 1) as f32 / steps as f32);
            let across = (max - min) * (Vec2::ONE - up.abs());
            let (lo, hi) = (from.min(to), from.max(to) + across);
            // The step's top never pokes out of the slope: it is as high as its lower edge.
            let top = low + (high - low) * i as f32 / steps as f32;
            if top > base + 0.02 {
                shape.boxes.push((Aabb::span(Vec3::new(lo.x, base, lo.y), Vec3::new(hi.x, top, hi.y)), paint));
            }
        }
        shape.ramps.push(Ramp { min, max, bottom: low.min(base), top: high, planes: vec![Vec3::new(up.x * grade, up.y * grade, low - (start.x * up.x + start.y * up.y) * grade)], yaw: 0.0 });
    }

    /// The lights it carries, in the world.
    pub fn lights(&self) -> impl Iterator<Item = MapLight> + '_ {
        self.prop().into_iter().flat_map(|p| p.lamps.iter().map(move |lamp| (p, lamp))).map(|(prop, lamp)| {
            let paint = lamp.paint.unwrap_or_else(|| paint_of(self.paint).unwrap_or(prop.main));
            MapLight { at: self.out(lamp.at), paint, intensity: lamp.intensity, range: lamp.range * self.scale().max(0.6), flicker: lamp.flicker, key: lamp.intensity >= 60_000.0, dusk: false }
        })
    }
}

/// A player-made map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForgeMap {
    pub name: String,
    /// The world it is built on.
    pub recipe: WorldRecipe,
    pub objects: Vec<ForgeObject>,
}

impl ForgeMap {
    pub fn blank(name: &str, recipe: WorldRecipe) -> Self {
        Self { name: clean_title(name), recipe, objects: Vec::new() }
    }

    /// What its objects cost together.
    pub fn spent(&self) -> u32 {
        self.objects.iter().filter_map(ForgeObject::prop).map(|p| p.cost as u32).sum()
    }

    pub fn has_room(&self, kind: u16) -> bool {
        self.objects.len() < MAX_OBJECTS && catalogue().get(kind as usize).is_some_and(|p| self.spent() + p.cost as u32 <= BUDGET)
    }

    /// An id nothing in the map has. `None` once they have all been used up at once.
    pub fn free_id(&self) -> Option<u16> {
        let top = self.objects.iter().map(|o| o.id).max().unwrap_or(0);
        top.checked_add(1).or_else(|| (1..=u16::MAX).find(|id| self.get(*id).is_none()))
    }

    pub fn get(&self, id: u16) -> Option<&ForgeObject> {
        self.objects.iter().find(|o| o.id == id)
    }

    pub fn get_mut(&mut self, id: u16) -> Option<&mut ForgeObject> {
        self.objects.iter_mut().find(|o| o.id == id)
    }

    /// Objects with a job, in the order they were placed.
    pub fn with_role(&self, role: Role) -> impl Iterator<Item = &ForgeObject> {
        self.objects.iter().filter(move |o| o.prop().is_some_and(|p| p.role == role))
    }

    /// Makes anything read from a file or the network safe to use: unknown props, objects off
    /// the map and those over the budget are dropped, settings are put in range, ids made
    /// unique, and the world is one of the ones a map may be built on.
    pub fn sane(mut self) -> Self {
        self.name = clean_title(&self.name);
        if !base_allowed(self.recipe.layout) {
            self.recipe = canvas(Layout::ProvingField);
        }
        let own = WorldRecipe::preset(self.recipe.layout, self.recipe.biome, self.recipe.weather);
        self.recipe = if self.recipe.layout == Layout::Town || self.recipe.layout.is_grid_town() { WorldRecipe { seed: self.recipe.seed, ..own } } else { own };
        let reach = self.recipe.half_extent - 4.0;
        let mut kept: Vec<ForgeObject> = Vec::new();
        let mut used = std::collections::HashSet::new();
        let mut spent = 0;
        for object in self.objects.into_iter().take(MAX_OBJECTS).filter_map(ForgeObject::sane) {
            let at = object.position();
            let cost = object.prop().map_or(0, |p| p.cost as u32);
            if at.x.abs() > reach || at.z.abs() > reach || spent + cost > BUDGET || !used.insert(object.id) {
                continue;
            }
            spent += cost;
            kept.push(object);
        }
        self.objects = kept;
        self
    }

    /// Adds every object's collision to a world's.
    pub fn add_solids(&self, statics: &mut StaticWorld) {
        let mut ramps = Vec::new();
        for object in &self.objects {
            let shape = object.shape();
            for (aabb, paint) in shape.boxes {
                statics.add_surface(aabb, Material::from_paint(paint));
            }
            ramps.extend(shape.ramps);
        }
        for ramp in ramps {
            statics.add_ramp(ramp);
        }
    }

    /// Builds the map into the world generated from its recipe, so everything that reads a
    /// world - collision, navigation, drawing, doors, lights - finds it there. Objects that
    /// move or do something are left for the client to draw on their own ([`Prop::lively`]).
    pub fn build_into(&self, world: &mut World) {
        // What was worked out for drawing the bare ground no longer holds.
        world.drawn = Default::default();
        let mut spawns: [Vec<Vec3>; 3] = Default::default();
        for object in &self.objects {
            let Some(prop) = object.prop() else { continue };
            let clutter = prop.fixtures.iter().find_map(|f| if let Fixture::Clutter(kind) = f { Some(*kind) } else { None });
            if let Some(kind) = clutter {
                world.clutter.push(Clutter { kind, pos: object.position(), turned: !(object.turn / QUARTER).is_multiple_of(2), yaw: 0.0 });
                continue;
            }
            let shape = object.shape();
            world.blocks.extend(shape.boxes.into_iter().map(|(aabb, paint)| Block { aabb, paint, solid: true, hidden: true }));
            world.ramps.extend(shape.ramps);
            world.lights.extend(object.lights());
            world.flames.extend(prop.lamps.iter().filter(|l| l.flame).map(|l| object.out(l.at)));
            for fixture in &prop.fixtures {
                let along_x = (object.turn / QUARTER).is_multiple_of(2);
                match *fixture {
                    Fixture::Door(at, width, height) => world.doors.push(DoorSpec { center: object.out(at), along_x, width, height, yaw: 0.0 }),
                    Fixture::Window(at, width, height) => world.windows.push(WindowSpec { center: object.out(at), along_x, width, height, vehicle: None, yaw: 0.0 }),
                    Fixture::Ladder(..) => world.ladders.extend(object.ladders()),
                    Fixture::Clutter(_) => {}
                }
            }
            if prop.role == Role::Spawn {
                spawns[(object.team as usize).min(2)].push(object.position());
            }
            if prop.role != Role::Scenery && prop.role != Role::Kill {
                world.waypoints.push(object.position() + Vec3::Y * 0.1);
            }
            if prop.lively() {
                continue;
            }
            let model = prop.painted(object.paint);
            world.dressing.extend(model.parts.iter().map(|part| placed_part(part, object)));
            world.roofs.extend(model.hulls.iter().map(|hull| Hull { points: hull.points.iter().map(|p| object.out(*p)).collect(), ..hull.clone() }));
        }
        // A map with spawns of its own uses only those. A side without any shares the
        // neutral ones; with none of those either it keeps the base world's.
        let [teal, coral, anyone] = spawns;
        for (team, own) in [teal, coral].into_iter().enumerate() {
            let own = if own.is_empty() { &anyone } else { &own };
            if !own.is_empty() {
                world.team_spawns[team] = own.iter().map(|p| Vec2::new(p.x, p.z)).collect();
                world.raised_spawns.extend(own.iter().copied());
            }
        }
        if let Some(first) = world.team_spawns[0].first() {
            world.spawn = *first;
        }
    }

    /// What is missing before every game can be played well on it, worst first.
    pub fn advice(&self) -> Vec<String> {
        let count = |role| self.with_role(role).count();
        let spawns = |team: u8| self.with_role(Role::Spawn).filter(|o| o.team == team || o.team == NEUTRAL).count();
        let flag = |team: u8| self.with_role(Role::Flag).any(|o| o.team == team);
        let mut out = Vec::new();
        let blank = is_canvas(self.recipe.layout);
        if blank && (spawns(0) == 0 || spawns(1) == 0) {
            out.push("NO SPAWN POINTS FOR BOTH TEAMS YET".to_string());
        }
        if flag(0) != flag(1) {
            out.push("ONLY ONE TEAM HAS A FLAG STAND".to_string());
        }
        for channel in 0..CHANNELS {
            if self.with_role(Role::Teleporter).filter(|o| o.channel == channel).count() == 1 {
                out.push(format!("TELEPORTER ON CHANNEL {channel} LEADS NOWHERE"));
            }
        }
        if count(Role::Checkpoint) == 1 {
            out.push("A RACE NEEDS TWO GATES OR MORE".to_string());
        }
        out
    }
}

impl ForgeObject {
    pub fn ladders(&self) -> impl Iterator<Item = Ladder> + '_ {
        self.prop().into_iter().flat_map(|p| p.fixtures.iter()).filter_map(|f| match *f {
            Fixture::Ladder(foot, height, out) => {
                let out = turned(Vec3::new(out.x, 0.0, out.y), self.turn);
                Some(Ladder { foot: self.out(foot), top: self.position().y + (foot.y + height) * self.scale(), out: Vec2::new(out.x, out.z) })
            }
            _ => None,
        })
    }
}

/// A part of a model as it stands in the world.
pub fn placed_part(part: &Part, object: &ForgeObject) -> Part {
    Part { pos: object.out(part.pos), size: part.size * object.scale(), rot: object.rotation() * part.rot, anim: Anim::None, ..*part }
}

/// The empty worlds made for building.
pub const CANVASES: [Layout; 4] = [Layout::ProvingField, Layout::Meadow, Layout::Hangar, Layout::OpenSea];

pub fn is_canvas(layout: Layout) -> bool {
    CANVASES.contains(&layout)
}

/// May a map be built on this layout?
pub fn base_allowed(layout: Layout) -> bool {
    is_canvas(layout) || Layout::VERSUS.contains(&layout)
}

/// An empty world to build on.
pub fn canvas(layout: Layout) -> WorldRecipe {
    let biome = match layout {
        Layout::OpenSea => Biome::SunkenReach,
        Layout::Hangar | Layout::Meadow => Biome::IronShoals,
        _ => Biome::EmberAtoll,
    };
    WorldRecipe::preset(layout, biome, Weather::Clear)
}

/// A map's name as it is kept: capitals, digits and a little punctuation.
pub fn clean_title(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars().map(|c| c.to_ascii_uppercase()) {
        if out.len() >= NAME_MAX {
            break;
        }
        if c.is_ascii_alphanumeric() || "-_.!?'#".contains(c) {
            out.push(c);
        } else if c.is_whitespace() && !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    let out = out.trim_end();
    if out.is_empty() { "UNTITLED".to_string() } else { out.to_string() }
}

#[cfg(test)]
mod tests;
