//! Iron Valley: the battlefield. One fixed map, an island 600 m across, made for big teams and vehicles.
//!
//! A river runs down the middle and splits round a hill with a ruined fort on it. The two
//! headquarters are at the west and east ends of the main road, which crosses the river on two
//! bridges and climbs over the hill through the fort. Four more objectives lie half way out:
//! the farm and the village on the west side, the factory and the radio station on the east,
//! each side's pair mirroring the other's (turn the map half round about its middle and the
//! distances come out the same). Between them: trench lines, shell craters, wire, wrecks,
//! watchtowers, a crashed transport in the north and an old abbey in the south. It is an
//! island: beaches, bluffs, rocks and the open sea are where it ends (see [`shore`]).
//!
//! The ground is worked out by [`Ground`], everything on it by [`World::battlefield`].

use super::{
    Floor,
    Area, AreaKind, COVER_HEIGHT, Layout, Clutter, ClutterKind, DOOR_WIDTH, MapLight, Prop, PropKind, World,
    shapes::{Furnish, Plan, Roof},
};
use crate::{collide::Aabb, model::{Hull, Paint, Shape}, noise, rng::Rng};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::{f32::consts::{FRAC_PI_2, PI, TAU}, sync::OnceLock};

pub mod coast;
pub mod picture;
mod shore;
pub use theatre::wild::{Sprout, SproutKind};
pub mod theatre;

pub const HALF_EXTENT: f32 = 400.0;
/// Half of how far the valley's own places reach.
const PLOT: f32 = 300.0;
pub const ARENA: f32 = 272.0;
pub const CELL: f32 = 1.25;
/// How near an objective's flag you must be to take it.
pub const POINT_REACH: f32 = 14.0;
/// The objectives, A to E.
pub const POINTS: [(&str, Vec2); 5] =
    [("FARM", Vec2::new(-150.0, -104.0)), ("VILLAGE", Vec2::new(-90.0, 104.0)), ("THE FORT", Vec2::new(0.0, 2.0)), ("FACTORY", Vec2::new(90.0, -104.0)), ("RADIO STATION", Vec2::new(150.0, 104.0))];
const SEED: u64 = 0xBA77_1EF1;
/// The headquarters: x of their middles (west negative).
const BASE_X: f32 = 246.0;
/// Bridge decks and the road at either end of them.
const DECK: f32 = 2.2;
/// How far below a bridge's deck the ground under it stays, and how far to the sides that goes.
const HEADWAY: f32 = 0.7;
const UNDER_BRIDGE: f32 = 9.0;
const TRENCH_DEPTH: f32 = 1.5;
const FORT_TOP: f32 = 9.0;

/// What a vehicle parked on the map is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum VehicleKind {
    /// Four seats, a machine gun on a ring, quick.
    Jeep,
    /// A driver-gunner's cannon and a machine gunner; slow, armoured.
    Tank,
    /// A troop carrier: room for a squad behind armour, autocannon.
    Carrier,
    /// Helicopters: a small quick one, a gunship and a big one for a whole squad.
    Scout,
    Gunship,
    Transport,
    /// A jump jet.
    Jet,
}

#[derive(Clone, Copy, Debug)]
pub struct VehiclePad {
    pub kind: VehicleKind,
    pub at: Vec2,
    pub yaw: f32,
    pub team: u8,
    /// Which objective it goes with (its index), if any: whoever holds that has it.
    pub post: Option<u8>,
}

/// A great map's bridge: from and to, how wide, and how high its deck lies.
#[derive(Clone, Copy, Debug)]
pub struct Bridge {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
    pub deck: f32,
}

impl Bridge {
    /// Where on its middle line somebody at `p` is and how far to the side of it, if they are on
    /// it or within `slack` metres of either end.
    pub fn along(&self, p: Vec2, slack: f32) -> Option<(Vec2, f32)> {
        let long = self.a.distance(self.b);
        let way = (self.b - self.a) / long.max(1e-3);
        let (on, aside) = ((p - self.a).dot(way), (p - self.a).perp_dot(way).abs());
        ((-slack..=long + slack).contains(&on) && aside < self.width * 0.5).then(|| (self.a + way * on, aside))
    }
}

/// What a battle is fought over and with.
#[derive(Clone, Debug, Default)]
pub struct WarLayout {
    /// Objectives in order (A..E): name and flag.
    pub points: Vec<(&'static str, Vec2)>,
    /// Where each team's vehicles stand.
    pub pads: Vec<VehiclePad>,
    /// The great maps' bridges.
    pub bridges: Vec<Bridge>,
}

/// Something known of every spot on a map.
type Field = Box<dyn Fn(Vec2) -> f32 + Send + Sync>;
/// A bare or paved yard at a spot: its colour, and how much of it shows.
type Yard = Box<dyn Fn(Vec2) -> Option<([f32; 3], f32)> + Send + Sync>;

/// What a battlefield's ground is made of (sRGB). Each map has its own, so that a picture of it
/// no bigger than a stamp says which it is.
#[derive(Clone, Copy, Debug)]
struct Palette {
    /// Open ground, from the one to the other in patches.
    turf: [[f32; 3]; 2],
    mud: [f32; 3],
    track: [f32; 3],
    /// Wet ground by a river.
    bank: [f32; 3],
    /// What shows on a steep slope inland, and on the face of a bluff.
    rock: [f32; 3],
    bluff: [f32; 3],
    /// Dry beach, light and dark, and the shingle under the bluffs.
    sand: [[f32; 3]; 2],
    shingle: [f32; 3],
}

impl Palette {
    /// Meadows, brown earth and yellow beaches.
    const MEADOW: Self = Self {
        turf: [[0.33, 0.44, 0.22], [0.50, 0.50, 0.27]],
        mud: [0.35, 0.28, 0.20],
        track: [0.47, 0.39, 0.27],
        bank: [0.52, 0.47, 0.36],
        rock: [0.45, 0.44, 0.42],
        bluff: [0.52, 0.48, 0.42],
        sand: [[0.80, 0.71, 0.52], [0.70, 0.61, 0.44]],
        shingle: [0.50, 0.47, 0.42],
    };
}

/// How deep molten rock is, on the maps that have any.
const LAVA_DEPTH: f32 = 2.4;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// A level site: middle, half size, height, and how far its edges take to blend out.
struct Site(Vec2, Vec2, f32, f32);

struct Crater {
    at: Vec2,
    r: f32,
    depth: f32,
}

/// The shape of one battlefield's land, worked out once.
struct Ground {
    seed: u64,
    sites: Vec<Site>,
    trenches: Vec<Vec<Vec2>>,
    craters: Vec<Crater>,
    /// Which stretches of trench and track, and which craters, are anywhere near a spot.
    trench_near: Near,
    track_near: Near,
    crater_near: Near,
    /// How far inside the coastline a spot is (below zero out at sea), and the rocks standing off it.
    shore: Field,
    /// How much of the open sea's depth there is off the shore, 0 (a lagoon) to 1.
    deep: Field,
    stacks: Vec<shore::Stack>,
    /// Distance from the middle of the nearest water.
    river: Field,
    /// Distance from the edge of the nearest molten rock (below zero in it), and how high that is.
    lava: Box<dyn Fn(Vec2) -> (f32, f32) + Send + Sync>,
    /// Where the great maps' bridges come ashore: as high as their decks, whatever the coast does.
    landings: Vec<theatre::Level>,
    bridges: Vec<Bridge>,
    /// Level ground at any angle: a great battlefield's places, houses and bridgeheads.
    levels: theatre::Levels,
    /// Where nothing grows at all: ice, salt.
    open: fn(Vec2) -> bool,
    /// Where the bare rock lies open whatever the slope, 0 to 1.
    rocky: fn(Vec2) -> f32,
    /// How thick the woods stand, 0 (open) to 1.
    wood: Field,
    /// The colour of the ground under them, and how much of it shows at the thickest.
    litter: ([f32; 3], f32),
    /// The field a spot is in, if anybody farms it.
    plot: Box<dyn Fn(Vec2) -> Option<theatre::wild::Plot> + Send + Sync>,
    /// What only this map has painted on its ground (see [`theatre::Design::tint`]).
    tint: fn(Vec2, f32, f32, Vec3) -> Vec3,
    /// Paved, cindered or bare yards: their colour, and how much of it shows.
    yard: Yard,
    palette: Palette,
    /// Whether the river's banks lie back where the land is high (1), or are all alike (0).
    gentle: f32,
    /// How far from the river its banks begin to rise, and how far they take to.
    banks: (f32, f32),
    /// How many times faster than on the great islands its beaches rise out of the sea.
    brisk: f32,
    /// The lie of the land before anything is dug into it.
    base: Field,
    /// How fought-over the turf is, 0 to 1.
    front: Field,
    /// How bare the steep slopes are, 0 to 1.
    bare: Field,
    fields: Vec<Strip>,
    /// Towns with ground and greenery of their own: middle, how far they reach, and more.
    towns: Vec<(Vec2, f32, f32)>,
    /// Metalled roads that go where the land lets them, cut and banked into it.
    lanes: Vec<Lane>,
    lane_near: Near,
    /// Which lane each piece in `lane_near` is of, and which stretch of it.
    lane_piece: Vec<(u16, u16)>,
}

/// The banks of a river boats go on (see [`Ground::banks`]), in metres.
const RIVER_BANKS: (f32, f32) = (3.5, 9.5);
/// And of a brook.
const BROOK_BANKS: (f32, f32) = (0.8, 5.0);

/// A winding road: its middle line, how high it runs at each point of it, and how wide it is.
struct Lane {
    line: Vec<Vec2>,
    level: Vec<f32>,
    width: f32,
}

/// What lies within `reach` of each square of the map, so that asking about one spot
/// does not go through everything there is.
#[derive(Default)]
struct Near {
    side: usize,
    half: f32,
    /// Indices of the pieces, and what they are: from, to.
    squares: Vec<Vec<u32>>,
    pieces: Vec<(Vec2, Vec2)>,
}

impl Near {
    const SQUARE: f32 = 16.0;
    const REACH: f32 = 10.0;

    fn new(half: f32, pieces: Vec<(Vec2, Vec2)>) -> Self {
        Self::reaching(half, pieces, Self::REACH)
    }

    /// The same, good for further off.
    fn reaching(half: f32, pieces: Vec<(Vec2, Vec2)>, reach: f32) -> Self {
        let side = (2.0 * half / Self::SQUARE).ceil() as usize + 1;
        let mut squares = vec![Vec::new(); side * side];
        for (i, (a, b)) in pieces.iter().enumerate() {
            let cell = |v: f32| (((v + half) / Self::SQUARE).max(0.0) as usize).min(side - 1);
            let (lo, hi) = (a.min(*b) - reach, a.max(*b) + reach);
            for z in cell(lo.y)..=cell(hi.y) {
                for x in cell(lo.x)..=cell(hi.x) {
                    squares[z * side + x].push(i as u32);
                }
            }
        }
        Self { side, half, squares, pieces }
    }

    fn along(half: f32, lines: &[Vec<Vec2>]) -> Self {
        Self::new(half, lines.iter().flat_map(|l| l.windows(2)).map(|w| (w[0], w[1])).collect())
    }

    fn at(&self, p: Vec2) -> &[u32] {
        let cell = |v: f32| (((v + self.half) / Self::SQUARE).max(0.0) as usize).min(self.side.max(1) - 1);
        self.squares.get(cell(p.y) * self.side + cell(p.x)).map_or(&[], |v| v)
    }

    /// Distance to the nearest piece, if any is within reach ([`f32::MAX`] otherwise).
    fn distance(&self, p: Vec2) -> f32 {
        self.at(p).iter().map(|i| segment(p, self.pieces[*i as usize].0, self.pieces[*i as usize].1)).fold(f32::MAX, f32::min)
    }
}

/// The river's middle line at `z` (it runs north to south), and how far each arm stands off it.
fn river(z: f32) -> (f32, f32) {
    (18.0 * (z / 70.0).sin(), 62.0 * (-(z / 75.0).powi(2)).exp())
}

/// Distance from the water's middle line.
fn river_distance(p: Vec2) -> f32 {
    let (m, a) = river(p.y);
    // (Roughly: the arms lean where they part, so the slant is taken off.)
    let lean = 1.0 / (1.0 + (2.0 * p.y * a / 5625.0).powi(2)).sqrt();
    if (p.x - m).abs() < a.min(9.0) && a < 9.0 {
        return 0.0;
    }
    (((p.x - m).abs() - a).abs()) * lean
}

/// The roads: (from, to, width).
/// The middle of an airfield, out from the middle of the map and along from headquarters.
const AIR_X: f32 = 245.0;
const AIR_Z: f32 = 74.0;

fn roads() -> Vec<(Vec2, Vec2, f32)> {
    let v = Vec2::new;
    let mut out = Vec::new();
    for s in [-1.0, 1.0f32] {
        out.extend([
            // The main road, headquarters to the fort's gate (a bridge between).
            (v(s * 236.0, 0.0), v(s * 76.0, 0.0), 7.0),
            (v(s * 48.0, 0.0), v(s * 17.5, 0.0), 6.0),
            // Up to the farm (or the radio station) and round behind it.
            (v(s * 150.0, 0.0), v(s * 150.0, s * 110.0), 6.0),
            (v(s * 212.0, 0.0), v(s * 212.0, s * 110.0), 5.0),
            (v(s * 212.0, s * 110.0), v(s * 40.0, s * 110.0), 6.0),
            // On over the river to the factory (or the village).
            (v(s * -4.0, s * 110.0), v(s * -180.0, s * 110.0), 6.0),
            (v(s * -90.0, s * 110.0), v(s * -90.0, 0.0), 6.0),
            (v(s * -180.0, s * 110.0), v(s * -180.0, 0.0), 5.0),
        ]);
    }
    out
}

/// The valley before anything is dug into it.
fn valley(p: Vec2) -> f32 {
    let (x, z) = (p.x, p.y);
    let mut h = 2.9 + 2.4 * noise::fbm(SEED, x * 0.011, z * 0.011, 3) + 0.35 * noise::fbm(SEED ^ 1, x * 0.05, z * 0.05, 2);
    // Rolling country away from the middle: a rise on each flank, and hills in the corners.
    for s in [-1.0, 1.0f32] {
        for (c, r, up) in [((-128.0, -4.0), 34.0, 2.6), ((-70.0, -62.0), 26.0, 3.4), ((-196.0, 60.0), 36.0, 5.0), ((-60.0, 205.0), 40.0, 7.0), ((-120.0, -215.0), 42.0, 8.0)] {
            h += up * (-(p.distance_squared(Vec2::new(c.0, c.1) * s)) / (r * r)).exp();
        }
    }
    h
}

/// The land of the island. The first dozen carry everything there is on it; the rest are capes
/// and islets, no two alike.
const COAST: [(f32, f32, f32); 27] = [
    (0.0, 0.0, 236.0),
    // Both headquarters and their airfields.
    (-216.0, -36.0, 82.0), (-222.0, 72.0, 74.0), (216.0, 36.0, 82.0), (222.0, -72.0, 74.0),
    // The four corners, and round the crash and the abbey.
    (-168.0, -150.0, 84.0), (168.0, 150.0, 84.0), (-168.0, 166.0, 80.0), (168.0, -166.0, 80.0),
    (44.0, -192.0, 86.0), (-44.0, 192.0, 86.0), (0.0, 0.0, 200.0),
    // A long cape to the north-west, and a stub beside it.
    (-226.0, -222.0, 40.0), (-266.0, -258.0, 28.0), (-300.0, -272.0, 17.0), (-78.0, -250.0, 36.0),
    // North: a blunt head. East: a hook round a bay.
    (92.0, -276.0, 40.0), (112.0, -318.0, 24.0), (236.0, 206.0, 40.0), (286.0, 196.0, 26.0), (312.0, 162.0, 17.0),
    // South: a tongue of land bent to the east; and islets.
    (52.0, 262.0, 44.0), (82.0, 304.0, 28.0), (120.0, 326.0, 17.0), (-262.0, 226.0, 24.0), (296.0, -196.0, 25.0), (-150.0, 306.0, 20.0),
];

/// How far inside the island's coastline a spot is: ragged, but well clear of the headquarters
/// and their airfields.
fn valley_shore(p: Vec2) -> f32 {
    let calm = smooth((p.y.abs() - 100.0) / 60.0).max(smooth((230.0 - p.x.abs()) / 40.0));
    shore::outline(p, &COAST, 13.0) + (17.0 * noise::fbm(SEED ^ 2, p.x * 0.015, p.y * 0.015, 3) + 6.0 * noise::fbm(SEED ^ 3, p.x * 0.05, p.y * 0.05, 2)) * (0.3 + 0.7 * calm)
}

/// No man's land: worn thin between the lines.
fn valley_front(p: Vec2) -> f32 {
    smooth((100.0 - p.x.abs()) / 40.0) * smooth((175.0 - p.y.abs()) / 60.0)
}

/// How far out at sea `p` is (metres; 0 ashore).
pub(super) fn offshore(layout: Layout, p: Vec2) -> f32 {
    (-(land(layout).shore)(p)).max(0.0)
}

/// The surface of the lava at `p` on this map, if there is any.
pub(super) fn molten(layout: super::Layout, p: Vec2) -> Option<f32> {
    if !layout.is_great() && !layout.is_wild() {
        return None;
    }
    let (outside, top) = (theatre::ground(layout).lava)(p);
    (outside < 0.0).then_some(top)
}

fn ground() -> &'static Ground {
    static GROUND: OnceLock<Ground> = OnceLock::new();
    GROUND.get_or_init(Ground::plan)
}

impl Ground {
    fn plan() -> Self {
        let v = Vec2::new;
        let mut sites = vec![
            Site(v(0.0, 0.0), v(20.0, 18.0), FORT_TOP, 20.0),
            Site(v(-150.0, -110.0), v(32.0, 27.0), 3.2, 20.0),
            Site(v(-90.0, 114.0), v(36.0, 30.0), 2.8, 18.0),
            Site(v(90.0, -114.0), v(36.0, 30.0), 2.8, 18.0),
            Site(v(150.0, 112.0), v(26.0, 24.0), 8.5, 30.0),
            // The crash and the abbey.
            Site(v(60.0, -210.0), v(26.0, 17.0), 7.0, 24.0),
            Site(v(-60.0, 210.0), v(26.0, 19.0), 8.0, 24.0),
        ];
        for s in [-1.0, 1.0f32] {
            sites.push(Site(v(s * BASE_X, 0.0), v(24.0, 40.0), 4.2, 22.0));
            // The airfield beside it.
            sites.push(Site(v(s * AIR_X, s * -AIR_Z), v(25.0, 27.0), 4.2, 20.0));
            // Where the bridges land.
            sites.push(Site(v(s * 82.0, 0.0), v(7.0, 6.0), DECK, 16.0));
            sites.push(Site(v(s * 45.0, 0.0), v(4.0, 6.0), DECK, 7.0));
            sites.push(Site(v(s * 46.0, s * 110.0), v(7.0, 6.0), DECK, 14.0));
            sites.push(Site(v(s * -10.0, s * 110.0), v(7.0, 6.0), DECK, 14.0));
            // Gun pits behind the lines, and the watchtowers' knolls.
            sites.push(Site(v(s * 196.0, s * 48.0), v(9.0, 9.0), 4.6, 10.0));
            sites.push(Site(v(s * 62.0, s * 64.0), v(4.0, 4.0), 5.2, 14.0));
            sites.push(Site(v(s * 200.0, s * -190.0), v(6.0, 6.0), 9.0, 34.0));
        }
        // West's trenches; the east's are the same turned half round.
        let west: Vec<Vec<Vec2>> = vec![
            // The fire trench across the front, a gap for the road.
            vec![v(-117.0, -78.0), v(-108.0, -62.0), v(-118.0, -46.0), v(-109.0, -30.0), v(-116.0, -10.0)],
            vec![v(-116.0, 10.0), v(-108.0, 26.0), v(-118.0, 42.0), v(-109.0, 58.0), v(-114.0, 74.0)],
            // Back to the support line.
            vec![v(-118.0, -46.0), v(-132.0, -50.0), v(-138.0, -38.0), v(-139.0, -10.0)],
            vec![v(-118.0, 42.0), v(-133.0, 38.0), v(-139.0, 26.0), v(-139.0, 10.0)],
            // In front of the farm.
            vec![v(-100.0, -128.0), v(-108.0, -140.0), v(-102.0, -152.0), v(-112.0, -164.0)],
            vec![v(-101.0, -118.0), v(-106.0, -96.0), v(-117.0, -78.0)],
            // Before the village's bridge.
            vec![v(-34.0, 126.0), v(-44.0, 134.0), v(-40.0, 148.0), v(-52.0, 158.0)],
            vec![v(-30.0, 102.0), v(-40.0, 92.0), v(-36.0, 78.0), v(-48.0, 68.0)],
            // Round the fort's hill, below the walls.
            vec![v(-31.0, -7.0), v(-29.0, -20.0), v(-18.0, -30.0), v(-4.0, -33.0)],
            vec![v(-31.0, 7.0), v(-29.0, 20.0), v(-18.0, 30.0), v(-4.0, 33.0)],
        ];
        let turned: Vec<Vec<Vec2>> = west.iter().map(|line| line.iter().map(|p| -*p).collect()).collect();
        let trenches: Vec<Vec<Vec2>> = west.into_iter().chain(turned).collect();
        let mut rng = Rng::new(SEED ^ 0xc4a7);
        let mut craters: Vec<Crater> = Vec::new();
        let roads = roads();
        let mut tries = 0;
        while craters.len() < 120 && tries < 6000 {
            tries += 1;
            let far = craters.len() > 85;
            let p = if far { v(rng.range(-230.0, 230.0), rng.range(-240.0, 240.0)) } else { v(rng.range(-108.0, 108.0), rng.range(-170.0, 170.0)) };
            let r = rng.range(2.2, 5.2);
            if roads.iter().any(|(a, b, w)| segment(p, *a, *b) < w * 0.5 + r + 1.0)
                || river_distance(p) < 14.0 + r
                || sites.iter().any(|s| ((p - s.0).abs() - s.1).max_element() < r + 3.0)
                || trenches.iter().any(|line| line.windows(2).any(|w| segment(p, w[0], w[1]) < r + 4.0))
                || craters.iter().any(|c| c.at.distance(p) < c.r + r + 0.5)
            {
                continue;
            }
            craters.push(Crater { at: p, r, depth: r * rng.range(0.26, 0.36) });
        }
        let west: [&[(f32, f32)]; 4] = [
            // Headquarters round the north to the watchtower, the crash and on down to the factory.
            &[(-232.0, -30.0), (-228.0, -90.0), (-214.0, -150.0), (-190.0, -186.0), (-150.0, -196.0), (-104.0, -186.0), (-62.0, -196.0), (-30.0, -176.0), (-34.0, -140.0), (-48.0, -112.0)],
            // Farm to the front, along behind the trenches.
            &[(-150.0, -60.0), (-126.0, -72.0), (-96.0, -88.0), (-72.0, -78.0), (-66.0, -40.0), (-84.0, -4.0)],
            // Village to the abbey, and back to headquarters.
            &[(-90.0, 110.0), (-98.0, 128.0), (-96.0, 160.0), (-78.0, 188.0), (-92.0, 214.0), (-140.0, 204.0), (-186.0, 170.0), (-206.0, 120.0), (-216.0, 60.0), (-228.0, 20.0)],
            &[(-90.0, 40.0), (-70.0, 48.0), (-58.0, 72.0), (-52.0, 110.0)],
        ];
        let curve = |line: &[(f32, f32)], turn: f32| {
            let p = |i: isize| {
                let (x, z) = line[i.clamp(0, line.len() as isize - 1) as usize];
                v(x, z) * turn
            };
            let mut out = Vec::new();
            for i in 0..line.len() as isize - 1 {
                let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
                out.extend((0..8).map(|k| {
                    let t = k as f32 / 8.0;
                    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
                }));
            }
            out.push(p(line.len() as isize - 1));
            out
        };
        let tracks: Vec<Vec<Vec2>> = [1.0, -1.0].iter().flat_map(|s| west.iter().map(move |line| (line, *s))).map(|(line, s)| curve(line, s)).collect();
        let on_track = |p: Vec2, r: f32| tracks.iter().any(|t| t.windows(2).any(|w| segment(p, w[0], w[1]) < r));
        craters.retain(|c| !on_track(c.at, c.r + 1.5));
        Self { seed: SEED, river: Box::new(river_distance), base: Box::new(valley), front: Box::new(valley_front), bare: Box::new(|p| smooth((36.0 - valley_shore(p)) / 14.0)), fields: FIELDS.to_vec(), shore: Box::new(valley_shore), stacks: shore::stacks(SEED, &valley_shore, 26, HALF_EXTENT), ..Self::laid(HALF_EXTENT, sites, trenches, craters, tracks) }
    }

    /// With everything where it can be found again.
    fn laid(half: f32, sites: Vec<Site>, trenches: Vec<Vec<Vec2>>, craters: Vec<Crater>, tracks: Vec<Vec<Vec2>>) -> Self {
        Self {
            seed: SEED,
            trench_near: Near::along(half, &trenches),
            track_near: Near::along(half, &tracks),
            crater_near: Near::new(half, craters.iter().map(|c| (c.at, c.at)).collect()),
            sites,
            trenches,
            craters,
            shore: Box::new(|_| f32::MAX),
            deep: Box::new(|_| 1.0),
            stacks: Vec::new(),
            river: Box::new(|_| f32::MAX),
            landings: Vec::new(),
            bridges: Vec::new(),
            lava: Box::new(|_| (f32::MAX, 0.0)),
            open: |_| false,
            rocky: |_| 0.0,
            wood: Box::new(|_| 0.0),
            litter: ([0.0; 3], 0.0),
            plot: Box::new(|_| None),
            levels: Default::default(),
            tint: |_, _, _, c| c,
            gentle: 0.0,
            banks: RIVER_BANKS,
            brisk: 1.0,
            yard: Box::new(|_| None),
            palette: Palette::MEADOW,
            base: Box::new(|_| 3.0),
            front: Box::new(|_| 0.0),
            bare: Box::new(|_| 1.0),
            fields: Vec::new(),
            towns: Vec::new(),
            lanes: Vec::new(),
            lane_near: Near::default(),
            lane_piece: Vec::new(),
        }
    }

    /// Distance to the nearest trench, when it is within ten metres.
    fn trench(&self, p: Vec2) -> f32 {
        self.trench_near.distance(p)
    }

    /// The nearest winding road, if there is one close by: how far off, how high, how wide.
    fn lane(&self, p: Vec2) -> Option<(f32, f32, f32)> {
        let mut best: Option<(f32, f32, f32)> = None;
        // The nearest bit of each road here: how far off its edge is, and how high it runs.
        let mut each: [(u16, f32, f32); 4] = [(u16::MAX, f32::MAX, 0.0); 4];
        for i in self.lane_near.at(p) {
            let (k, n) = self.lane_piece[*i as usize];
            let (lane, n) = (&self.lanes[k as usize], n as usize);
            let (a, b) = (lane.line[n], lane.line[n + 1]);
            let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
            let d = p.distance(a.lerp(b, t));
            let (edge, level) = (d - lane.width * 0.5, mix(lane.level[n], lane.level[n + 1], t));
            if let Some(slot) = each.iter_mut().find(|e| e.0 == k || e.0 == u16::MAX)
                && edge < slot.1
            {
                *slot = (k, edge, level);
            }
            if best.is_none_or(|b| d - lane.width * 0.5 < b.0 - b.2 * 0.5) {
                best = Some((d, level, lane.width));
            }
        }
        // Where roads come together the ground goes from the one's height to the other's by degrees.
        if each[1].0 != u16::MAX {
            let pull = |edge: f32| (8.5 - edge).max(0.02).powi(2);
            let (sum, all) = each.iter().filter(|e| e.0 != u16::MAX).fold((0.0, 0.0), |(s, a), e| (s + e.2 * pull(e.1), a + pull(e.1)));
            best = best.map(|(d, _, width)| (d, sum / all, width));
        }
        best
    }

    fn craters(&self, p: Vec2) -> impl Iterator<Item = &Crater> {
        self.crater_near.at(p).iter().map(|i| &self.craters[*i as usize])
    }

    fn in_field(&self, p: Vec2) -> bool {
        self.fields.iter().any(|f| p.x > f.0.0 && p.x < f.1.0 && p.y > f.0.1 && p.y < f.1.1)
    }

    fn height(&self, p: Vec2) -> f32 {
        let (x, z) = (p.x, p.y);
        let mut h = (self.base)(p);
        for Site(c, half, level, margin) in &self.sites {
            let d = ((p - *c).abs() - *half).max(Vec2::ZERO).length();
            if d < *margin {
                h = mix(*level + 0.05 * noise::value(self.seed ^ 4, x * 0.2, z * 0.2), h, smooth(d / margin));
            }
        }
        h = self.levels.over(p, h);
        // Roads, level from side to side.
        if let Some((d, level, width)) = self.lane(p) {
            h = mix(level, h, smooth((d - width * 0.5 - 0.9) / 7.0));
        }
        // Banks and bed.
        let bank = (self.river)(p);
        if bank < 30.0 {
            // In high country the banks lie back far enough to climb out up (but for where a
            // road comes down to its bridge).
            let open = self.lane(p).map_or(1.0, |(d, _, width)| smooth((d - width * 0.5 - 1.5) / 6.0));
            let (foot, wide) = self.banks;
            let run = wide + ((h + 0.85) * 3.0 - wide).clamp(0.0, 17.0) * open * self.gentle;
            h = mix(-0.85, h, smooth((bank - foot) / run));
        }
        let (melt, molten) = (self.lava)(p);
        if melt < 30.0 {
            // Steep banks of old crust, thrown up a little along the edge.
            let bank = h.max(molten + 0.9 * (1.0 - smooth(melt / 18.0)));
            h = mix(molten - LAVA_DEPTH, bank, smooth((melt + 1.0) / 5.0));
        }
        for c in self.craters(p) {
            let d = p.distance(c.at) / c.r;
            if d < 1.5 {
                h += if d < 1.0 { -c.depth * (1.0 - d * d) } else { 0.0 } + 0.28 * c.depth * (1.0 - ((d - 1.05) / 0.45).abs()).max(0.0);
            }
        }
        let t = self.trench(p);
        if t < 5.0 {
            h -= TRENCH_DEPTH * (1.0 - smooth((t - 1.15) / 1.7));
            // Spoil thrown up along the lip.
            h += 0.3 * (1.0 - ((t - 3.6) / 1.1).abs()).max(0.0);
        }
        // (A bluff does not rise under a road, nor under what stands on level ground.)
        let shore = (self.shore)(p);
        let bluff = if self.levels.all.is_empty() || shore * self.brisk > shore::BLUFFS {
            1.0
        } else {
            let road = self.lane(p).map_or(f32::MAX, |(d, _, width)| d - width * 0.5);
            smooth((road.min(self.levels.outside(p)) - 2.0) / 22.0)
        };
        let y = shore::fall(self.seed, p, shore * self.brisk, h, (self.deep)(p), &self.stacks, bluff);
        let y = self.landings.iter().fold(y, |y, l| {
            let out = l.outside(p);
            if out < l.margin { mix(l.height, y, smooth(out / l.margin)) } else { y }
        });
        // Nothing comes up through a bridge.
        self.bridges.iter().fold(y, |y, b| match (Bridge { width: b.width + 2.0 * UNDER_BRIDGE, ..*b }).along(p, -0.5) {
            Some((_, aside)) => y.min(mix(b.deck - HEADWAY, y, smooth((aside - b.width * 0.5) / UNDER_BRIDGE))),
            None => y,
        })
    }

    fn track(&self, p: Vec2) -> f32 {
        self.track_near.distance(p)
    }

    /// How churned up the ground is, 0 (turf) to 1 (mud).
    fn mud(&self, p: Vec2) -> f32 {
        let trench = 1.0 - smooth((self.trench(p) - 2.4) / 2.6);
        let crater = self.craters(p).map(|c| 1.0 - smooth((p.distance(c.at) / c.r - 0.8) / 0.8)).fold(0.0, f32::max);
        // Worn thin between the lines, patchily.
        let front = (self.front)(p);
        let worn = front * smooth((noise::fbm(self.seed ^ 9, p.x * 0.035, p.y * 0.035, 3) + 0.12) * 2.6) * 0.8;
        trench.max(crater).max(worn)
    }
}

/// The ground of a battlefield layout.
fn land(layout: Layout) -> &'static Ground {
    match layout {
        Layout::BrokenCoast => coast::ground(),
        layout if theatre::design(layout).is_some() => theatre::ground(layout),
        _ => ground(),
    }
}

pub(super) fn height(layout: Layout, x: f32, z: f32) -> f32 {
    land(layout).height(Vec2::new(x, z))
}

/// See [`World::surf`].
pub(super) fn surf(layout: Layout, p: Vec2) -> f32 {
    let g = land(layout);
    // (Ponds and lagoons inland of a drawn coast lie still too.)
    if (g.shore)(p) > 6.0 && ((g.river)(p) < 20.0 || theatre::design(layout).is_some()) {
        0.0
    } else if layout == Layout::BrokenCoast && (g.shore)(p) > 0.0 {
        mix(1.0, 0.6, smooth((coast::out_to_sea(p) - 6.0) / 10.0))
    } else {
        1.0
    }
}

/// What lies on a spot of open country, each 0 to 1 (see [`super::cover`]).
pub(super) struct Underfoot {
    /// Dug, ploughed, driven or burnt bare.
    pub worn: f32,
    /// Under the trees.
    pub litter: f32,
    pub beach: f32,
    pub rock: f32,
    pub ice: f32,
    /// Whether what lies in patches here is blown sand, which keeps to level ground.
    pub dunes: bool,
}

/// See [`Underfoot`]: `y` over the water, on a slope of normal `up`.
pub(super) fn underfoot(layout: Layout, p: Vec2, y: f32, up: f32) -> Underfoot {
    let g = land(layout);
    let inside = (g.shore)(p) * g.brisk;
    let ragged = noise::fbm(g.seed ^ 0x54, p.x * 0.09, p.y * 0.09, 2);
    let plot = (g.plot)(p).map_or(0.0, |plot| 0.85 * smooth((plot.edge - 0.5) / 5.0));
    let field = if g.in_field(p) { 0.9 } else { 0.0 };
    let track = 0.8 * (1.0 - smooth((g.track(p) - 1.6) / 1.2));
    let burnt = 1.0 - smooth((g.lava)(p).0 / 12.0);
    let yard = (g.yard)(p).map_or(0.0, |(_, much)| much);
    let bed = smooth((0.7 - y) / 0.6);
    let floor = layout.floor();
    let still = floor == Floor::Snow && (g.open)(p);
    Underfoot {
        worn: [g.mud(p), plot, field, track, burnt, yard, bed].into_iter().fold(0.0, f32::max),
        litter: smooth(((g.wood)(p) + 0.3 * ragged - 0.3) / 0.45) * if matches!(floor, Floor::Snow | Floor::Ash) { 0.35 } else { 0.9 },
        beach: if inside > 0.0 { 1.0 - smooth((inside + 7.0 * ragged - 14.0) / 6.0) } else { 1.0 - smooth((y - 1.5 + ragged) / 0.7) },
        rock: (smooth((0.86 - up) / 0.12) * smooth((y - 0.2) / 0.8)).max((g.rocky)(p)),
        ice: if still { smooth((up - 0.9) / 0.06) } else { 0.0 },
        dunes: floor == Floor::Desert,
    }
}

/// Whether the coastline runs by here.
pub(super) fn near_shore(layout: Layout, p: Vec2) -> bool {
    ((land(layout).shore)(p) - 8.0).abs() < 38.0
}

/// The ground's colour (sRGB) at `p`, `y` up, on a slope of normal `up`.
pub(super) fn color(layout: Layout, p: Vec2, y: f32, up: f32, water: f32) -> [f32; 3] {
    let g = land(layout);
    let blotch = noise::fbm(g.seed ^ 5, p.x * 0.02, p.y * 0.02, 3);
    let of = &g.palette;
    let mut c = Vec3::from(of.turf[0]).lerp(Vec3::from(of.turf[1]), smooth(blotch * 1.4 + 0.45));
    // Ploughland and stubble round the farm, in strips.
    for (lo, hi, along_x, a, b) in g.fields.iter().copied() {
        if p.x > lo.0 && p.x < hi.0 && p.y > lo.1 && p.y < hi.1 {
            let u = if along_x { p.y } else { p.x };
            c = if (u / 1.25).rem_euclid(2.0) < 1.0 { Vec3::from(a) } else { Vec3::from(b) };
        }
    }
    if g.litter.1 > 0.0 {
        c = c.lerp(Vec3::from(g.litter.0), g.litter.1 * (g.wood)(p));
    }
    if let Some(plot) = (g.plot)(p) {
        // (Into the hedge and out of it by degrees.)
        c = c.lerp(plot.crop.soil(), 0.85 * smooth((plot.edge - 0.5) / 5.0));
    }
    c = c.lerp(Vec3::from(of.mud), g.mud(p));
    let track = g.track(p);
    if track < 3.0 {
        // Two wheel ruts, grass between them.
        let rut = 1.0 - smooth(((track - 1.1).abs() - 0.45) / 0.7);
        c = c.lerp(Vec3::from(of.track), rut.max(0.45 * (1.0 - smooth((track - 1.6) / 1.2))));
    }
    if let Some((yard, much)) = (g.yard)(p) {
        // Hard standing worn into the grass at its edges, with weeds through it here and there.
        let grain = noise::value(g.seed ^ 12, p.x * 0.9, p.y * 0.9) * 0.05;
        let worn = smooth(noise::fbm(g.seed ^ 11, p.x * 0.06, p.y * 0.06, 3) * 1.6 + 0.9);
        c = c.lerp(Vec3::from(yard) + grain, much * worn);
    }
    if y < water + 0.7 {
        c = c.lerp(Vec3::from(of.bank), smooth((water + 0.7 - y) / 0.6));
    }
    // Scorched black where the ground is molten.
    let melt = (g.lava)(p).0;
    if melt < 12.0 {
        c = c.lerp(Vec3::splat(0.07), 1.0 - smooth(melt / 12.0));
    }
    let inside = (g.shore)(p) * g.brisk;
    if inside < 40.0 {
        c = shore::color(g.seed, of, p, inside, y - water, up, c);
    }
    let rock = smooth((0.80 - up) / 0.14) * (g.bare)(p);
    (g.tint)(p, y, up, c.lerp(Vec3::from(of.rock), rock)).to_array()
}

type Strip = ((f32, f32), (f32, f32), bool, [f32; 3], [f32; 3]);
/// Fields: corners, which way they are ploughed, and the furrow's two colours.
const FIELDS: [Strip; 5] = [
    ((-208.0, -172.0), (-158.0, -142.0), true, [0.62, 0.53, 0.26], [0.54, 0.45, 0.22]),
    ((-150.0, -176.0), (-116.0, -142.0), false, [0.36, 0.28, 0.19], [0.43, 0.34, 0.23]),
    ((-206.0, -70.0), (-160.0, -22.0), false, [0.60, 0.55, 0.28], [0.50, 0.47, 0.24]),
    ((-172.0, 128.0), (-130.0, 172.0), true, [0.38, 0.45, 0.20], [0.34, 0.29, 0.19]),
    ((160.0, 22.0), (204.0, 70.0), true, [0.38, 0.45, 0.20], [0.35, 0.29, 0.19]),
];

/// The two sides: west as laid out, east the same turned half round.
const SIDES: [f32; 2] = [1.0, -1.0];

impl World {
    pub(super) fn battlefield(&mut self, rng: &mut Rng) {
        for (a, b, w) in roads() {
            self.road(a, b, w, if w >= 6.0 { Paint::Slate } else { Paint::Sand }, w >= 7.0);
        }
        self.war = Some(Box::new(WarLayout {
            points: POINTS.to_vec(),
            pads: Vec::new(), bridges: Vec::new(),
        }));
        for &(_, p) in &self.war.as_ref().expect("just set").points.clone() {
            self.areas.push(Area { lo: p - Vec2::splat(6.0), hi: p + Vec2::splat(6.0), kind: AreaKind::Plaza });
        }
        for s in SIDES {
            self.war_bridges(s);
            self.headquarters(rng, s);
            self.airfield(rng, s);
            self.trench_works(rng, s);
            self.gun_pit(Vec2::new(-196.0, -48.0) * s);
            self.watchtower(rng, Vec2::new(-62.0, -64.0) * s, 3);
            self.watchtower(rng, Vec2::new(-200.0, 190.0) * s, 4);
        }
        self.old_fort(rng);
        self.war_farm(rng);
        self.farm_fields(rng);
        self.war_village(rng);
        self.war_factory(rng);
        self.radio_station(rng);
        self.crash_site(rng);
        self.abbey(rng);
        self.no_mans_land(rng);
        self.dress_shore(rng);
        self.valley_green(rng);
    }

    fn at(&self, p: Vec2) -> Vec3 {
        Vec3::new(p.x, self.height(p.x, p.y), p.y)
    }

    /// Headquarters: a command bunker, tents, stores, a motor pool, a watchtower and a wall of
    /// sandbags to the front. `s` is 1 in the west, -1 in the east.
    fn headquarters(&mut self, rng: &mut Rng, s: f32) {
        let team = if s > 0.0 { 0 } else { 1 };
        let p = |x: f32, z: f32| Vec2::new(-x, z) * s;
        let paint = if team == 0 { Paint::Navy } else { Paint::Rust };
        self.areas.push(Area { lo: Vec2::new(-BASE_X * s - 22.0, -36.0), hi: Vec2::new(-BASE_X * s + 22.0, 36.0), kind: AreaKind::Base });
        let c = p(BASE_X, 0.0);
        self.ground_paint(c.x - 12.0, c.x + 12.0, -30.0, 30.0, Paint::Sand);
        // Sixteen places to come in, behind the wall.
        self.team_spawns[team] = (0..16).map(|i| p(BASE_X + 1.0 + (i % 2) as f32 * 3.0, -24.0 + (i / 2) as f32 * 6.4 + (i % 2) as f32 * 1.5)).collect();
        if team == 0 {
            self.spawn = self.team_spawns[0][8];
        }
        // The command bunker, dug in at the back.
        let hq = p(262.0, -14.0);
        let mut plan = Plan { walls: Some(Paint::Concrete), trim: Some(Paint::Olive), roof: Roof::Flat, furnish: Furnish::Plain, random_doors: false, floor_paint: Paint::Slate, ..Plan::default() };
        plan.doors[if s > 0.0 { 2 } else { 1 }] = Some((hq.y, DOOR_WIDTH));
        self.building_plan(rng, hq, Vec2::new(5.0, 6.0), 1, &plan);
        for (x, z) in [(262.0, 6.0), (262.0, 14.0), (262.0, 22.0), (255.0, 32.0)] {
            self.army_tent(p(x, z), if (z as i32) % 4 == 2 { Paint::Olive } else { Paint::Tan });
        }
        // Stores.
        self.container(rng, p(258.0, -31.0), true, 2);
        self.container(rng, p(250.0, -34.0), true, 1);
        for (x, z) in [(245.0, -33.0), (244.0, 34.0), (263.0, -24.0)] {
            self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(p(x, z)), turned: false, yaw: 0.0 });
        }
        for z in [-29.0, 29.0] {
            self.floodlight(p(238.0, z), 7.0);
        }
        // Front wall: sandbags with gaps for the road and either side of it.
        for (a, b) in [(-34.0, -23.0), (-19.0, -8.0), (8.0, 19.0), (23.0, 34.0)] {
            self.sandbag_wall(p(226.0, a), p(226.0, b));
        }
        for z in [-7.0, 7.0] {
            self.hedgehog(p(220.0, z), z);
        }
        self.watchtower(rng, p(232.0, -40.0), 3);
        // Flags.
        for z in [-6.5, 6.5] {
            let foot = self.at(p(229.0, z));
            self.pole(foot, 7.0, Paint::Metal);
            self.flags.push(foot + Vec3::Y * 7.0);
        }
        let front = self.at(c + Vec2::new(s * 16.0, 0.0));
        let _ = front;
        self.trim_at(self.at(hq) + Vec3::new(s * 5.05, 2.6, 4.0), Vec3::new(0.03, 0.5, 1.2), paint);
        // The motor pool.
        let yaw = if s > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        let war = self.war.as_mut().expect("the battlefield has one");
        for (kind, x, z) in [(VehicleKind::Tank, 236.0, 14.0), (VehicleKind::Carrier, 236.0, -13.0), (VehicleKind::Jeep, 236.0, 21.5), (VehicleKind::Jeep, 236.0, -21.0)] {
            war.pads.push(VehiclePad { kind, at: p(x, z), yaw, team: team as u8, post: None });
        }
        for (x, z) in [(236.0, 14.0), (236.0, -13.0), (236.0, 21.5), (236.0, -21.0)] {
            let q = p(x, z);
            self.ground_paint(q.x - 4.6, q.x + 4.6, q.y - 2.9, q.y + 2.9, Paint::Concrete);
        }
    }

    /// Beside every objective, on the nearest level ground there is room on: vehicles for
    /// whoever holds it.
    pub(super) fn motor_pools(&mut self) {
        /// The ground one takes, from its middle, and what is kept clear round it to drive off.
        const HALF: Vec2 = Vec2::new(9.6, 6.0);
        const ROUND: f32 = 2.6;
        /// How far from the flag to look, and how uneven it may be, in metres.
        const NEAR: f32 = 20.0;
        const FAR: f32 = 240.0;
        const LOOKS: usize = 3600;
        const UNEVEN: f32 = 0.9;
        /// Where the vehicles stand, from the middle, and how big a slab each stands on.
        const BAY: f32 = 4.8;
        const SLAB: f32 = 3.6;
        let points = self.war.as_ref().map(|w| w.points.clone()).unwrap_or_default();
        for (i, (_, flag)) in points.into_iter().enumerate() {
            let near: Vec<Aabb> = self.solids().filter(|b| b.center.xz().distance(flag) < FAR + 60.0).collect();
            let free = |c: Vec2| {
                let own = Aabb::new(Vec3::new(c.x, 0.0, c.y), Vec3::new(HALF.x + ROUND, 500.0, HALF.y + ROUND));
                let spots = (0..35).map(|k| c + Vec2::new((k % 7) as f32 / 3.0 - 1.0, (k / 7) as f32 / 2.0 - 1.0) * (HALF + ROUND));
                let (mut low, mut high) = (f32::MAX, f32::MIN);
                for p in spots {
                    let y = self.height(p.x, p.y);
                    (low, high) = (low.min(y), high.max(y));
                    if self.in_area(p, 0.0) || self.lanes().iter().any(|l| l.covers(p, 0.5, 0.0)) {
                        return false;
                    }
                }
                high - low < UNEVEN && low > self.water + 0.8 && !near.iter().any(|b| b.overlaps(&own))
            };
            // Round the flag and outward, from the side away from the middle of the map, so both
            // armies find theirs alike.
            let first = if flag.x.abs() > 20.0 { flag.y.atan2(flag.x) } else { FRAC_PI_2 };
            let spot = (0..LOOKS).map(|k| flag + Vec2::from_angle(first + k as f32 * 2.4) * (NEAR + (FAR - NEAR) * (k as f32 / LOOKS as f32).sqrt())).find(|c| free(*c));
            let Some(c) = spot else { continue };
            self.props.retain(|p| ((p.pos.xz() - c).abs() - HALF - 1.0).max_element() > 0.0);
            self.grass.retain(|p| ((p.xz() - c).abs() - HALF).max_element() > 0.0);
            self.ground_worn(c, HALF, Paint::Slate);
            let big = if i % 2 == 0 { VehicleKind::Carrier } else { VehicleKind::Tank };
            for (kind, x) in [(VehicleKind::Jeep, -BAY), (big, BAY)] {
                let at = c + Vec2::X * x;
                self.ground_paint(at.x - SLAB, at.x + SLAB, at.y - SLAB, at.y + SLAB, Paint::Concrete);
                self.war.as_mut().expect("the battlefield has one").pads.push(VehiclePad { kind, at, yaw: if c.y > flag.y { 0.0 } else { PI }, team: 0, post: Some(i as u8) });
            }
            let foot = Vec3::new(c.x, self.height(c.x, c.y), c.y);
            self.pole(foot, 5.0, Paint::Metal);
            self.flags.push(foot + Vec3::Y * 5.0);
            self.areas.push(Area { lo: c - HALF, hi: c + HALF, kind: AreaKind::Base });
        }
    }

    /// Beside headquarters: a marked pad for each helicopter, one for the jet, a control hut,
    /// fuel, a windsock and lamps round the edge.
    fn airfield(&mut self, rng: &mut Rng, s: f32) {
        let team = if s > 0.0 { 0 } else { 1 };
        let p = |x: f32, z: f32| Vec2::new(-x, z) * s;
        let c = p(AIR_X, AIR_Z);
        self.areas.push(Area { lo: c - Vec2::new(23.0, 27.0), hi: c + Vec2::new(23.0, 27.0), kind: AreaKind::Base });
        self.ground_paint(c.x - 21.0, c.x + 21.0, c.y - 25.0, c.y + 25.0, Paint::Slate);
        let yaw = if s > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        let pads = [(VehicleKind::Scout, 236.0, 54.5, 5.2), (VehicleKind::Gunship, 236.0, 71.0, 6.6), (VehicleKind::Transport, 236.0, 90.0, 7.8), (VehicleKind::Jet, 256.0, 71.0, 6.6)];
        for (kind, x, z, half) in pads {
            let q = p(x, z);
            self.war.as_mut().expect("the battlefield has one").pads.push(VehiclePad { kind, at: q, yaw, team: team as u8, post: None });
            self.ground_paint(q.x - half, q.x + half, q.y - half, q.y + half, Paint::Concrete);
            // The markings lie just over whatever is painted under them.
            let y = self.height(q.x, q.y) + 0.035;
            let mut line = |a: Vec2, b: Vec2, paint: Paint| {
                let (lo, hi) = (a.min(b), a.max(b));
                self.trim(Vec3::new(q.x + lo.x, y - 0.01, q.y + lo.y), Vec3::new(q.x + hi.x, y, q.y + hi.y), paint);
            };
            let e = half - 0.5;
            for k in [-1.0, 1.0f32] {
                line(Vec2::new(-e, k * e - 0.12), Vec2::new(e, k * e + 0.12), Paint::Mustard);
                line(Vec2::new(k * e - 0.12, 0.13 - e), Vec2::new(k * e + 0.12, e - 0.13), Paint::Mustard);
                if kind == VehicleKind::Jet {
                    // A line to line it up on.
                    line(Vec2::new(k * 1.6, -0.14), Vec2::new(k * (e - 0.4), 0.14), Paint::Cream);
                } else {
                    line(Vec2::new(-half * 0.4, k * half * 0.26 - 0.22), Vec2::new(half * 0.4, k * half * 0.26 + 0.22), Paint::Cream);
                }
            }
            if kind != VehicleKind::Jet {
                line(Vec2::new(-0.22, 0.225 - half * 0.26), Vec2::new(0.22, half * 0.26 - 0.225), Paint::Cream);
            }
            // Lamps at the corners.
            for (a, b) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0f32)] {
                let at = Vec3::new(q.x + a * e, y, q.y + b * e);
                self.trim_at(at + Vec3::Y * 0.05, Vec3::new(0.12, 0.06, 0.12), Paint::Dark);
                self.trim_at(at + Vec3::Y * 0.13, Vec3::splat(0.05), Paint::Green);
            }
        }
        // The control hut, its aerial and a windsock.
        let hut = p(262.0, 91.0);
        let mut plan = Plan { walls: Some(Paint::Concrete), trim: Some(Paint::Olive), roof: Roof::Flat, furnish: Furnish::Plain, random_doors: false, floor_paint: Paint::Slate, ..Plan::default() };
        plan.doors[if s > 0.0 { 2 } else { 1 }] = Some((hut.y, DOOR_WIDTH));
        self.building_plan(rng, hut, Vec2::new(3.6, 4.2), 1, &plan);
        self.army_tent(p(261.0, 55.0), Paint::Olive);
        let mast = self.at(p(252.0, 97.5));
        self.pole(mast, 6.5, Paint::Metal);
        for k in 0..4 {
            let (a, b) = (k as f32 * 0.55, (k + 1) as f32 * 0.55 - 0.02);
            let top = mast + Vec3::Y * 6.2;
            let way = Vec3::new(0.8, -0.18, 0.55).normalize();
            self.trim_bar(top + way * (0.12 + a), top + way * (0.12 + b), 0.5 - k as f32 * 0.08, if k % 2 == 0 { Paint::Coral } else { Paint::Cream });
        }
        // Fuel, behind sandbags, and what else an airfield has standing about.
        for i in 0..3 {
            let at = self.at(p(263.5, 72.0 + i as f32 * 2.6));
            self.solid(Aabb::new(at + Vec3::Y * 0.75, Vec3::new(1.7, 0.75, 0.95)), if i == 1 { Paint::Tan } else { Paint::Olive });
            self.trim_at(at + Vec3::Y * 1.56, Vec3::new(0.25, 0.06, 0.25), Paint::Dark);
        }
        self.sandbag_wall(p(224.0, 58.0), p(224.0, 68.0));
        self.sandbag_wall(p(224.0, 76.0), p(224.0, 86.0));
        for (x, z) in [(247.0, 98.0), (262.0, 63.0)] {
            self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(p(x, z)), turned: false, yaw: 0.0 });
        }
        for (x, z) in [(226.0, 50.0), (226.0, 98.0), (265.0, 98.0)] {
            self.floodlight(p(x, z), 7.0);
        }
    }

    /// The two bridges on this side: the main road's to the fort and the back road's.
    fn war_bridges(&mut self, s: f32) {
        self.war_bridge(Vec2::new(-77.5, 0.0) * s, Vec2::new(-46.5, 0.0) * s, 8.0);
        self.war_bridge(Vec2::new(-42.0, -110.0) * s, Vec2::new(6.0, -110.0) * s, 7.0);
    }

    /// A girder bridge along x from `a` to `b`: a deck on stone piers, cover-high parapets you
    /// can fire over, and trusses above them.
    fn war_bridge(&mut self, a: Vec2, b: Vec2, width: f32) {
        let (x0, x1, z) = (a.x.min(b.x), a.x.max(b.x), a.y);
        let w = width * 0.5;
        self.areas.push(Area { lo: Vec2::new(x0, z - w), hi: Vec2::new(x1, z + w), kind: AreaKind::Steps });
        self.solid(Aabb::span(Vec3::new(x0, DECK - 0.45, z - w), Vec3::new(x1, DECK + 0.04, z + w)), Paint::Concrete);
        self.trim(Vec3::new(x0, DECK + 0.04, z - w + 0.9), Vec3::new(x1, DECK + 0.055, z + w - 0.9), Paint::Slate);
        let n = ((x1 - x0) / 10.0).round().max(1.0) as usize;
        for i in 1..n {
            let x = mix(x0, x1, i as f32 / n as f32);
            self.solid(Aabb::span(Vec3::new(x - 0.7, -2.0, z - w - 0.4), Vec3::new(x + 0.7, DECK - 0.45, z + w + 0.4)), Paint::Rock);
        }
        for side in [-1.0, 1.0f32] {
            let zs = z + side * (w - 0.25);
            // Parapets in runs, the odd one shot away.
            let bays = ((x1 - x0) / 4.0).round() as usize;
            for i in 0..bays {
                let (p, q) = (mix(x0, x1, i as f32 / bays as f32), mix(x0, x1, (i + 1) as f32 / bays as f32));
                if (i * 7 + if side > 0.0 { 3 } else { 0 }) % 9 != 4 {
                    self.solid(Aabb::span(Vec3::new(p, DECK, zs - 0.22), Vec3::new(q, DECK + 1.0, zs + 0.22)), Paint::Concrete);
                }
                // Trusses.
                let top = DECK + 3.4;
                let o = zs + side * 0.35;
                self.trim_bar(Vec3::new(p, DECK - 0.2, o), Vec3::new((p + q) * 0.5, top, o), 0.16, Paint::Iron);
                self.trim_bar(Vec3::new((p + q) * 0.5, top, o), Vec3::new(q, DECK - 0.2, o), 0.16, Paint::Iron);
                if i + 1 < bays {
                    self.trim_bar(Vec3::new((p + q) * 0.5, top, o), Vec3::new((p + q) * 0.5 + (q - p), top, o), 0.2, Paint::Rust);
                }
            }
        }
    }

    /// The fort on the hill: a wall with a gate to each side for the road, breaches north and
    /// south, corner towers, a keep, and guns looking down on both bridges.
    fn old_fort(&mut self, rng: &mut Rng) {
        let (hx, hz) = (18.0, 16.0);
        let g = FORT_TOP;
        // Curtain walls, shot down here and there, with a walk to fire from behind them.
        let mut heights = rng.fork();
        let mut wall = |w: &mut World, a: Vec2, b: Vec2, inward: Vec2| {
            let n = ((b - a).length() / 2.0).round().max(1.0) as usize;
            for i in 0..n {
                let (p, q) = (a.lerp(b, i as f32 / n as f32), a.lerp(b, (i + 1) as f32 / n as f32));
                let end = i == 0 || i + 1 == n;
                let h = if end { 3.4 } else { *heights.pick(&[2.7, 3.0, 3.3, 3.3, 3.4, 2.2]).unwrap_or(&3.0) };
                let out = -inward * 0.55;
                let (lo, hi) = ((p.min(q)).min(p + out).min(q + out).min(p + inward * 0.45).min(q + inward * 0.45), (p.max(q)).max(p + out).max(q + out).max(p + inward * 0.45).max(q + inward * 0.45));
                let base = w.lowest((lo + hi) * 0.5, (hi - lo) * 0.5).min(g) - 0.5;
                w.solid(Aabb::span(Vec3::new(lo.x, base, lo.y), Vec3::new(hi.x, g + h, hi.y)), if i % 3 == 0 { Paint::Rock } else { Paint::Brick });
            }
        };
        for s in [-1.0, 1.0f32] {
            // West and east walls: a gate six and a half metres wide for the road.
            wall(self, Vec2::new(s * hx, -hz), Vec2::new(s * hx, -3.4), Vec2::new(-s, 0.0));
            wall(self, Vec2::new(s * hx, 3.4), Vec2::new(s * hx, hz), Vec2::new(-s, 0.0));
            // North and south: a breach in the middle.
            wall(self, Vec2::new(-hx, s * hz), Vec2::new(-2.4, s * hz), Vec2::new(0.0, -s));
            wall(self, Vec2::new(2.4, s * hz), Vec2::new(hx, s * hz), Vec2::new(0.0, -s));
            self.rubble(rng, Vec2::new(0.0, s * (hz + 1.0)), 3.0, 8);
            for x in [-1.0, 1.0f32] {
                // Fire steps, and steps up to them.
                let (x0, x1) = (x * 5.0, x * (hx - 2.6));
                let z = s * (hz - 1.0);
                self.solid(Aabb::span(Vec3::new(x0.min(x1), g - 0.4, z.min(z - s * 1.4)), Vec3::new(x0.max(x1), g + 1.6, z.max(z - s * 1.4))), Paint::Planks);
                for k in 0..4 {
                    let q = x * (4.6 - k as f32 * 0.42);
                    let r = q + x * 0.42;
                    self.solid(Aabb::span(Vec3::new(q.min(r), g - 0.4, z.min(z - s * 1.4)), Vec3::new(q.max(r), g + 1.6 - (k + 1) as f32 * 0.32, z.max(z - s * 1.4))), Paint::Wood);
                }
                // Corner towers, a ladder up the inside.
                let c = Vec2::new(x * hx, s * hz);
                let base = self.lowest(c, Vec2::splat(2.4)).min(g) - 0.5;
                self.solid(Aabb::span(Vec3::new(c.x - 2.2, base, c.y - 2.2), Vec3::new(c.x + 2.2, g + 5.0, c.y + 2.2)), Paint::Rock);
                for side in 0..4 {
                    let out = super::shapes::side_out(side);
                    // (Low on the two sides you climb in from.)
                    if out.x * x < 0.0 {
                        continue;
                    }
                    let along = Vec2::new(out.y.abs(), out.x.abs());
                    let m = c + out * 2.0;
                    let half = along * 2.2 + out.abs() * 0.2;
                    self.solid(Aabb::span(Vec3::new(m.x - half.x, g + 5.0, m.y - half.y), Vec3::new(m.x + half.x, g + 5.95, m.y + half.y)), Paint::Brick);
                }
                self.ladder_up(Vec2::new(c.x - x * 2.2, c.y - s * 1.3), Vec2::new(-x, 0.0), g + 5.0);
            }
            // Broken gate towers beside the road.
            for z in [-3.9, 3.9] {
                let c = Vec2::new(s * hx, z);
                self.solid(Aabb::span(Vec3::new(c.x - 0.9, g - 1.0, c.y - 0.6), Vec3::new(c.x + 0.9, g + 4.6, c.y + 0.6)), Paint::Rock);
            }
            self.trim(Vec3::new(s * hx - 0.7, g + 4.3, -4.0), Vec3::new(s * hx + 0.7, g + 4.9, 4.0), Paint::Rock);
        }
        // The keep, north of the yard; stores and cover south of it.
        let mut plan = Plan { walls: Some(Paint::Brick), trim: Some(Paint::Rock), roof: Roof::Flat, furnish: Furnish::Plain, random_doors: false, ..Plan::default() };
        plan.doors[3] = Some((2.0, DOOR_WIDTH));
        plan.doors[1] = Some((-9.0, DOOR_WIDTH));
        self.building_plan(rng, Vec2::new(0.0, -9.5), Vec2::new(5.6, 4.2), 3, &plan);
        for (x, z, along) in [(-9.0, 7.0, true), (8.0, 8.5, false), (11.0, -6.0, true)] {
            self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(Vec2::new(x, z)), turned: along, yaw: 0.0 });
        }
        self.sandbags(Vec2::new(-7.5, 1.5), Vec2::new(1.5, 1.6), 2);
        self.sandbags(Vec2::new(7.5, 1.5), Vec2::new(1.5, 1.6), 1);
        self.ruin(rng, Vec2::new(-10.5, -9.0), Vec2::new(2.8, 2.6), 2.6, Paint::Brick);
        // Pillboxes on the shoulders of the hill, looking at the bridges.
        for s in SIDES {
            self.pillbox(Vec2::new(-34.0, -13.0) * s, if s > 0.0 { 1 } else { 2 });
            self.pillbox(Vec2::new(-34.0, 13.0) * s, if s > 0.0 { 1 } else { 2 });
        }
        let foot = self.at(Vec2::new(3.8, -12.0)) + Vec3::Y * (3.0 * super::STOREY);
        self.pole(foot, 5.0, Paint::Metal);
        self.flags.push(foot + Vec3::Y * 5.0);
    }

    /// The farm: barn, farmhouse, silos, windmill, sheds, fields with fences and bales.
    fn war_farm(&mut self, rng: &mut Rng) {
        self.barn(rng, Vec2::new(-168.0, -122.0), Vec2::new(9.0, 6.0));
        self.house(rng, Vec2::new(-131.0, -124.0), Vec2::new(6.4, 5.4), 2, 3);
        self.l_house(rng, Vec2::new(-133.0, -91.0), Vec2::new(5.4, 4.6), 2, 0, true);
        self.garage(rng, Vec2::new(-172.0, -92.0), 2);
        self.silo(Vec2::new(-156.0, -130.0), 2.4, 13.0, Paint::Steel, Some(Vec2::Y));
        self.silo(Vec2::new(-150.5, -131.0), 2.1, 11.0, Paint::Bone, None);
        self.windmill(Vec2::new(-187.0, -128.0), Paint::Bone);
        self.water_tower(Vec2::new(-116.5, -92.0), 7.0, Paint::Rust);
        for (x, z, along) in [(-160.0, -98.0, true), (-141.0, -100.0, false), (-146.0, -116.5, true), (-158.0, -114.5, false)] {
            self.hay_stack(Vec2::new(x, z), along, None);
        }
        self.clutter.push(Clutter { kind: ClutterKind::Car, pos: self.at(Vec2::new(-164.5, -91.0)), turned: false, yaw: 0.0 });
        self.sandbag_wall(Vec2::new(-118.0, -106.0), Vec2::new(-118.0, -99.0));
        self.sandbag_wall(Vec2::new(-157.0, -84.0), Vec2::new(-153.5, -84.0));
    }

    /// Round the farm: bales in the stubble, fences, and tall maize to creep through.
    fn farm_fields(&mut self, rng: &mut Rng) {
        for i in 0..16 {
            let p = if i < 8 { Vec2::new(rng.range(-205.0, -161.0), rng.range(-169.0, -145.0)) } else { Vec2::new(rng.range(-203.0, -163.0), rng.range(-67.0, -25.0)) };
            if !self.occupied(p, 2.0) && !self.near_road(p, 1.5) {
                self.hay_stack(p, rng.chance(0.5), None);
            }
        }
        self.fence(Vec2::new(-208.0, -140.0), Vec2::new(-176.0, -140.0), &[16.0], Paint::Wood);
        self.fence(Vec2::new(-158.0, -74.0), Vec2::new(-158.0, -22.0), &[12.0, 40.0], Paint::Wood);
        self.fence(Vec2::new(-206.0, -20.0), Vec2::new(-160.0, -20.0), &[10.0, 36.0], Paint::Wood);
        for row in 0..9 {
            for k in 0..14 {
                let p = Vec2::new(-147.0 + row as f32 * 3.4, -174.0 + k as f32 * 2.3 + rng.range(-0.3, 0.3));
                if !self.near_road(p, 1.0) {
                    self.props.push(Prop { kind: PropKind::Bush, pos: self.at(p), yaw: rng.range(0.0, TAU), scale: rng.range(1.0, 1.35) });
                }
            }
        }
    }

    /// The village: a street of houses, half of them shelled, a church with a tall tower.
    fn war_village(&mut self, rng: &mut Rng) {
        // The square round the flag.
        self.ground_paint(-101.0, -79.0, 95.0, 106.9, Paint::Slate);
        // The church and its tower.
        let church = Vec2::new(-66.0, 126.0);
        let mut plan = Plan { walls: Some(Paint::Bone), trim: Some(Paint::Slate), roof: Roof::Gable(Paint::Slate), furnish: Furnish::Plain, random_doors: false, ladder: false, ..Plan::default() };
        plan.doors[0] = Some((church.x, DOOR_WIDTH));
        plan.doors[1] = Some((church.y, DOOR_WIDTH));
        self.building_plan(rng, church, Vec2::new(5.4, 8.5), 2, &plan);
        let mut tower = Plan { walls: Some(Paint::Bone), trim: Some(Paint::Slate), roof: Roof::Flat, furnish: Furnish::Bare, random_doors: false, ..Plan::default() };
        tower.doors[0] = Some((church.x + 10.2, DOOR_WIDTH));
        self.building_plan(rng, church + Vec2::new(9.6, -4.5), Vec2::new(3.8, 3.2), 5, &tower);
        // Whole houses.
        for (x, z, hx, hz, floors, front) in [(-108.0, 121.0, 6.4, 5.4, 2, 0), (-90.0, 122.5, 5.6, 5.0, 3, 0), (-112.0, 97.0, 5.0, 5.6, 2, 2), (-70.0, 97.5, 6.2, 5.2, 2, 3), (-125.0, 98.0, 4.8, 4.6, 1, 3)] {
            self.house(rng, Vec2::new(x, z), Vec2::new(hx, hz), floors, front);
        }
        // Shelled ones.
        for (x, z, hx, hz, h) in [(-124.0, 122.0, 5.0, 4.6, 5.2), (-76.0, 82.0, 4.6, 4.2, 4.4), (-104.0, 82.0, 5.2, 4.4, 5.6), (-108.0, 137.0, 4.8, 4.4, 3.8), (-88.0, 138.0, 5.2, 4.2, 5.0)] {
            self.ruin(rng, Vec2::new(x, z), Vec2::new(hx, hz), h, if h > 5.0 { Paint::Brick } else { Paint::Bone });
        }
        for (x, z, turned) in [(-97.0, 113.6, true), (-80.0, 106.0, true), (-118.0, 106.3, true)] {
            self.clutter.push(Clutter { kind: ClutterKind::Car, pos: self.at(Vec2::new(x, z)), turned, yaw: 0.0 });
        }
        self.low_wall(Vec2::new(-58.0, 100.0), Vec2::new(-58.0, 106.0), COVER_HEIGHT, 0.4, Paint::Rock);
        self.low_wall(Vec2::new(-58.0, 114.0), Vec2::new(-58.0, 117.0), COVER_HEIGHT, 0.4, Paint::Rock);
        self.barricade(rng, Vec2::new(-86.0, 88.0), true);
        self.barricade(rng, Vec2::new(-132.0, 107.5), false);
        // The orchard behind.
        for i in 0..5 {
            for j in 0..4 {
                let p = Vec2::new(-118.0 + i as f32 * 7.0, 146.0 + j as f32 * 7.0) + Vec2::new(rng.range(-0.8, 0.8), rng.range(-0.8, 0.8));
                if !self.occupied(p, 2.0) {
                    self.props.push(Prop { kind: PropKind::Tree, pos: self.at(p), yaw: rng.range(0.0, TAU), scale: rng.range(3.2, 3.9) });
                }
            }
        }
    }

    /// The factory: two halls, an office block, a chimney and silos, a rail siding with wagons
    /// and stacks of containers.
    fn war_factory(&mut self, rng: &mut Rng) {
        self.ground_paint(60.0, 122.0, -106.9, -90.0, Paint::Concrete);
        self.warehouse(rng, Vec2::new(70.0, -125.0), Vec2::new(12.0, 8.0), 3);
        self.warehouse(rng, Vec2::new(105.0, -126.0), Vec2::new(11.0, 9.0), 3);
        let mut plan = Plan { walls: Some(Paint::Brick), trim: Some(Paint::Steel), roof: Roof::Flat, furnish: Furnish::Plain, random_doors: false, ..Plan::default() };
        plan.doors[0] = Some((74.0, DOOR_WIDTH));
        plan.doors[2] = Some((-87.0, DOOR_WIDTH));
        self.building_plan(rng, Vec2::new(71.0, -86.0), Vec2::new(7.4, 5.2), 5, &plan);
        // The chimney, seen from everywhere.
        let c = Vec2::new(88.0, -130.0);
        let g = self.lowest(c, Vec2::splat(2.6)) - 0.3;
        self.round_core(c, 2.1, g, g + 32.0, Paint::Brick);
        self.lathe(c, &[(2.6, g), (2.5, g + 3.0), (1.6, g + 30.0), (1.9, g + 31.0), (1.9, g + 32.0)], Paint::Brick, 20);
        self.hoops(c, 2.05, g + 14.0, g + 28.0, 6.5, Paint::Bone);
        self.silo(Vec2::new(121.0, -136.0), 2.6, 12.0, Paint::Metal, Some(Vec2::NEG_X));
        self.silo(Vec2::new(121.0, -129.5), 2.6, 12.0, Paint::Metal, None);
        // Containers: lanes to fight through.
        for (x, z, along, n) in [(106.0, -91.0, true, 2), (113.5, -91.0, true, 1), (118.0, -97.5, false, 2), (104.0, -84.0, true, 1), (97.0, -88.0, false, 2), (112.0, -84.0, true, 2), (84.0, -92.5, true, 1), (56.5, -100.0, false, 1), (125.0, -104.0, true, 1)] {
            self.container(rng, Vec2::new(x, z), along, n);
        }
        // The siding: sleepers and rails with wagons standing on them.
        let z = -141.0;
        let mut x = 44.0;
        while x < 150.0 {
            let y = self.height(x, z);
            self.trim_at(Vec3::new(x, y + 0.03, z), Vec3::new(0.14, 0.06, 1.3), Paint::Wood);
            x += 0.9;
        }
        for rail in [-0.75, 0.75] {
            let mut x = 44.0;
            while x < 150.0 {
                let (a, b) = (self.height(x, z + rail), self.height(x + 4.0, z + rail));
                self.trim_bar(Vec3::new(x, a + 0.14, z + rail), Vec3::new(x + 4.0, b + 0.14, z + rail), 0.1, Paint::Iron);
                x += 4.0;
            }
        }
        for (x, paint, open) in [(62.0, Paint::Rust, false), (72.5, Paint::Olive, true), (101.0, Paint::Rust, false), (111.5, Paint::Teal, true)] {
            self.wagon(Vec2::new(x, z), paint, open);
        }
        for (x, z) in [(92.0, -118.0), (81.5, -115.0), (99.0, -96.0), (125.0, -117.0)] {
            self.clutter.push(Clutter { kind: ClutterKind::Barrel, pos: self.at(Vec2::new(x, z)), turned: false, yaw: 0.0 });
            self.clutter.push(Clutter { kind: ClutterKind::Barrel, pos: self.at(Vec2::new(x + 0.8, z + 0.2)), turned: false, yaw: 0.0 });
        }
        self.sandbags(Vec2::new(82.0, -101.0), Vec2::new(1.6, 1.6), 2);
        self.floodlight(Vec2::new(58.0, -92.0), 8.0);
        self.floodlight(Vec2::new(121.0, -112.0), 8.0);
    }

    /// The radio station on its hill: a blockhouse, a mast you can see from both ends, a dish.
    fn radio_station(&mut self, rng: &mut Rng) {
        self.ground_paint(138.0, 162.0, 96.0, 106.9, Paint::Concrete);
        let mut plan = Plan { walls: Some(Paint::Concrete), trim: Some(Paint::Olive), roof: Roof::Flat, furnish: Furnish::Plain, random_doors: false, ..Plan::default() };
        plan.doors[0] = Some((158.0, DOOR_WIDTH));
        plan.doors[1] = Some((126.0, DOOR_WIDTH));
        self.building_plan(rng, Vec2::new(157.0, 125.0), Vec2::new(8.6, 6.2), 2, &plan);
        let mut hut = Plan { walls: Some(Paint::Steel), roof: Roof::Flat, furnish: Furnish::Plain, random_doors: false, ..Plan::default() };
        hut.doors[2] = Some((97.0, DOOR_WIDTH));
        self.building_plan(rng, Vec2::new(131.5, 97.0), Vec2::new(3.8, 4.4), 1, &hut);
        // The mast: a lattice of steel, guyed, a red lamp on top.
        let c = Vec2::new(136.0, 124.0);
        let g = self.height(c.x, c.y);
        let top = g + 44.0;
        for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)] {
            let q = c + Vec2::new(dx, dz) * 1.5;
            self.solid(Aabb::span(Vec3::new(q.x - 0.35, g - 0.4, q.y - 0.35), Vec3::new(q.x + 0.35, g + 0.9, q.y + 0.35)), Paint::Concrete);
            self.trim_bar(Vec3::new(q.x, g, q.y), Vec3::new(c.x + dx * 0.3, top, c.y + dz * 0.3), 0.16, Paint::Coral);
            self.trim_rod(Vec3::new(c.x, g + 32.0, c.y), self.at(c + Vec2::new(dx, dz) * 15.0), 0.03, Paint::Dark);
        }
        for i in 0..14 {
            let y0 = g + 1.0 + i as f32 * 3.0;
            let r = |y: f32| mix(1.5, 0.3, (y - g) / 44.0);
            for (a, b) in [((-1.0, -1.0), (1.0, -1.0)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0f32, -1.0f32))] {
                let (ra, rb) = (r(y0), r(y0 + 3.0));
                let p = |o: (f32, f32), r: f32, y: f32| Vec3::new(c.x + o.0 * r, y, c.y + o.1 * r);
                self.trim_bar(p(a, ra, y0), p(b, rb, y0 + 3.0), 0.08, if i % 2 == 0 { Paint::Bone } else { Paint::Coral });
            }
        }
        self.trim_at(Vec3::new(c.x, top + 0.2, c.y), Vec3::splat(0.22), Paint::Red);
        self.lights.push(MapLight { at: Vec3::new(c.x, top + 0.4, c.y), paint: Paint::Red, intensity: 40_000.0, range: 18.0, ..Default::default() });
        // The dish.
        let d = Vec2::new(168.0, 101.0);
        let dg = self.height(d.x, d.y);
        self.column(d, 0.9, dg - 0.3, dg + 2.6, Paint::Concrete);
        let tilt = Quat::from_euler(glam::EulerRot::YXZ, 0.7, 0.9, 0.0);
        let mut points = Vec::new();
        for (r, y) in [(0.6, 0.0), (2.2, 0.5), (3.5, 1.4), (3.4, 1.5)] {
            points.extend((0..18).map(|i| Vec3::new(d.x, dg + 3.4, d.y) + tilt * Vec3::new((i as f32 * TAU / 18.0).cos() * r, y, (i as f32 * TAU / 18.0).sin() * r)));
        }
        self.roofs.push(Hull { paint: Paint::Porcelain, points, anim: crate::model::Anim::None });
        for (x, z, along) in [(140.0, 116.5, true), (170.5, 112.5, false)] {
            self.container(rng, Vec2::new(x, z), along, 1);
        }
        self.sandbag_wall(Vec2::new(126.0, 104.0), Vec2::new(126.0, 112.0));
        self.sandbag_wall(Vec2::new(144.0, 90.0), Vec2::new(147.0, 90.0));
        self.sandbag_wall(Vec2::new(153.5, 90.0), Vec2::new(158.0, 90.0));
        self.pillbox(Vec2::new(122.0, 95.0), 1);
        self.pillbox(Vec2::new(165.0, 87.5), 0);
        self.clutter.push(Clutter { kind: ClutterKind::Car, pos: self.at(Vec2::new(164.0, 113.8)), turned: true, yaw: 0.0 });
    }

    /// A transport down in the north: the hull broken in two, a wing sheared off, its cargo about.
    fn crash_site(&mut self, rng: &mut Rng) {
        let c = Vec2::new(62.0, -211.0);
        let g = self.height(c.x, c.y);
        // Two lengths of fuselage you can walk through, not quite in line.
        for (x0, x1, dz) in [(-20.0, -3.0, 0.0), (2.5, 14.0, 2.2f32)] {
            let (a, b, z) = (c.x + x0, c.x + x1, c.y + dz);
            for side in [-1.0, 1.0f32] {
                let mut x = a;
                while x < b - 0.1 {
                    // A window's gap every third frame.
                    let gap = ((x - a) / 1.7) as i32 % 3 == 1;
                    let e = (x + 1.7).min(b);
                    let zs = z + side * 2.0;
                    self.solid(Aabb::span(Vec3::new(x, g - 0.3, zs - 0.14), Vec3::new(e, g + if gap { 1.15 } else { 2.9 }, zs + 0.14)), Paint::Steel);
                    if gap {
                        self.solid(Aabb::span(Vec3::new(x, g + 1.95, zs - 0.14), Vec3::new(e, g + 2.9, zs + 0.14)), Paint::Steel);
                    }
                    self.trim(Vec3::new(x - 0.06, g, zs - 0.19), Vec3::new(x + 0.06, g + 2.9, zs + 0.19), Paint::Iron);
                    x = e;
                }
            }
            self.solid(Aabb::span(Vec3::new(a, g + 2.9, z - 1.9), Vec3::new(b, g + 3.15, z + 1.9)), Paint::Steel);
            // The rounded back of the hull.
            let mut points = Vec::new();
            for x in [a, b] {
                points.extend((0..9).map(|i| {
                    let t = i as f32 / 8.0 * std::f32::consts::PI;
                    Vec3::new(x, g + 2.95 + t.sin() * 1.1, z - t.cos() * 2.15)
                }));
            }
            self.roofs.push(Hull { paint: Paint::Metal, points, anim: crate::model::Anim::None });
            self.trim(Vec3::new(a, g + 1.6, z - 2.17), Vec3::new(b, g + 1.72, z + 2.17), Paint::Red);
        }
        // Nose, tail fin, and the wing lying off to one side.
        self.trim_part(Shape::Shard, Paint::Metal, Vec3::new(c.x + 16.4, g + 1.3, c.y + 2.4), Vec3::new(5.2, 3.6, 4.0), Quat::from_rotation_z(-0.18));
        self.solid(Aabb::span(Vec3::new(c.x + 14.6, g - 0.3, c.y + 0.9), Vec3::new(c.x + 17.8, g + 2.2, c.y + 3.9)), Paint::Metal);
        self.solid(Aabb::span(Vec3::new(c.x - 21.5, g - 0.3, c.y - 0.25), Vec3::new(c.x - 17.5, g + 6.6, c.y + 0.25)), Paint::Teal);
        let from = self.blocks.len();
        self.solid(Aabb::new(Vec3::new(c.x - 4.0, g + 0.6, c.y + 11.0), Vec3::new(8.5, 0.75, 1.7)).turned(0.35), Paint::Steel);
        let _ = from;
        self.trim_part(Shape::Cylinder, Paint::Iron, Vec3::new(c.x - 6.5, g + 1.2, c.y + 12.6), Vec3::new(1.7, 3.2, 1.7), Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_z(0.35));
        for (x, z) in [(-12.0, 8.0), (3.0, -6.0), (9.0, 7.5), (-2.0, -9.0), (18.0, -4.0), (-16.0, -6.5)] {
            self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(c + Vec2::new(x, z)), turned: rng.chance(0.5), yaw: 0.0 });
        }
        self.wreck_fire(c + Vec2::new(-0.3, 1.0));
        self.wreck_fire(c + Vec2::new(-6.6, 13.6));
        self.rubble(rng, c + Vec2::new(0.0, 0.5), 5.0, 14);
    }

    /// The abbey in the south: a roofless nave with standing piers, a cloister wall, graves.
    fn abbey(&mut self, rng: &mut Rng) {
        let c = Vec2::new(-64.0, 210.0);
        self.ruin(rng, c, Vec2::new(12.0, 6.0), 6.5, Paint::Sandstone);
        let g = self.height(c.x, c.y);
        for i in 0..5 {
            for z in [-2.6, 2.6] {
                let q = c + Vec2::new(-8.4 + i as f32 * 4.2, z);
                let h = *rng.pick(&[2.0, 4.6, 5.4, 6.0]).unwrap_or(&4.0);
                self.column(q, 0.5, g - 0.3, g + h, Paint::Sandstone);
            }
        }
        // The bell tower still stands.
        let tower = c + Vec2::new(17.0, 0.0);
        let mut plan = Plan { walls: Some(Paint::Sandstone), trim: Some(Paint::Rock), roof: Roof::Flat, furnish: Furnish::Bare, random_doors: false, ..Plan::default() };
        plan.doors[0] = Some((tower.x + 0.6, DOOR_WIDTH));
        self.building_plan(rng, tower, Vec2::new(3.8, 3.4), 4, &plan);
        for i in 0..22 {
            let q = c + Vec2::new(-19.0 + (i % 11) as f32 * 2.6, if i < 11 { 12.0 } else { 15.5 }) + Vec2::new(rng.range(-0.2, 0.2), rng.range(-0.2, 0.2));
            if !self.occupied(q, 0.8) && i % 7 != 3 {
                let y = self.height(q.x, q.y);
                self.solid(Aabb::span(Vec3::new(q.x - 0.4, y - 0.2, q.y - 0.1), Vec3::new(q.x + 0.4, y + 1.0, q.y + 0.1)), Paint::Rock);
            }
        }
        self.low_wall(c + Vec2::new(-22.0, 18.5), c + Vec2::new(12.0, 18.5), COVER_HEIGHT, 0.5, Paint::Rock);
        self.low_wall(c + Vec2::new(-22.0, -8.0), c + Vec2::new(-22.0, 8.0), COVER_HEIGHT, 0.5, Paint::Rock);
    }

    /// Revetments, duckboards, parapets, wire and dugouts along this side's trenches.
    fn trench_works(&mut self, rng: &mut Rng, s: f32) {
        let half = ground().trenches.len() / 2;
        let lines: Vec<Vec<Vec2>> = ground().trenches.iter().skip(if s > 0.0 { 0 } else { half }).take(half).cloned().collect();
        self.dress_trenches(rng, &lines, s, |k| (k < 2 || k >= 4, k < 2));
        for (x, z, open) in [(-124.0, -64.0, 2), (-124.0, 64.0, 2)] {
            self.pillbox(Vec2::new(x + 10.0, z + if z < 0.0 { -3.0 } else { 2.0 }) * s, if s > 0.0 { open } else { 1 });
        }
        // The support line's dugouts: roofed shelters of logs and earth.
        for z in [-25.0, 18.0] {
            self.dugout(Vec2::new(-147.0, z) * s, s);
        }
    }

    /// Boards, revetments, sandbags and wire along trenches facing east (`s` 1) or west (-1).
    /// `with` says whether the k-th has sandbags along its lip, and wire out in front.
    fn dress_trenches(&mut self, rng: &mut Rng, lines: &[Vec<Vec2>], s: f32, with: impl Fn(usize) -> (bool, bool)) {
        for (k, line) in lines.iter().enumerate() {
            let (bags, wire) = with(k);
            for w in line.windows(2) {
                let (a, b) = (w[0], w[1]);
                let length = a.distance(b);
                let dir = (b - a) / length;
                let side = Vec2::new(-dir.y, dir.x);
                let yaw = f32::atan2(-dir.y, dir.x);
                let turn = Quat::from_rotation_y(yaw);
                let mut t = 0.8;
                while t < length - 0.4 {
                    let p = a + dir * t;
                    let y = self.height(p.x, p.y);
                    // Duckboards.
                    self.trim_part(Shape::Cube, Paint::Planks, Vec3::new(p.x, y + 0.05, p.y), Vec3::new(0.16, 0.05, 1.3), turn);
                    if ((t / 0.42) as i32) % 5 == 0 {
                        // Posts and boards holding the sides up.
                        for q in [-1.0, 1.0f32] {
                            let e = p + side * q * 1.75;
                            let ey = self.height(e.x, e.y);
                            let lean = turn * Quat::from_rotation_x(-q * 0.62);
                            self.trim_part(Shape::Cube, Paint::Wood, Vec3::new(e.x, ey + 0.1, e.y), Vec3::new(0.12, 1.9, 0.12), lean);
                            for h in [-0.45, -0.05, 0.35] {
                                self.trim_part(Shape::Cube, if h == -0.05 { Paint::Oak } else { Paint::Wood }, Vec3::new(e.x, ey + 0.06, e.y) + lean * Vec3::new(1.0, h * 1.5, -q * 0.04), Vec3::new(2.1, 0.3, 0.05), lean);
                            }
                        }
                    }
                    t += 0.42;
                }
                // Sandbags along the lip facing the enemy (and here and there behind).
                let front = if (side.x * s) > 0.0 { side } else { -side };
                if bags {
                    let mut t = 1.5;
                    while t < length - 2.0 {
                        if rng.chance(0.62) {
                            let p = a + dir * (t + 0.9) + front * 3.5;
                            self.bags(p, yaw, 1.3, 0.62);
                        }
                        t += 3.1;
                    }
                }
                // Wire, well out in front of the fire trench.
                if wire {
                    self.barbed(a + dir * 1.0 + front * 13.0, b - dir * 3.5 + front * 13.0);
                }
            }
        }
    }

    /// A row of sandbags, `half` long each way, turned `yaw`, `height` high: rests on the ground.
    fn bags(&mut self, p: Vec2, yaw: f32, half: f32, height: f32) {
        let y = self.height(p.x, p.y);
        self.blocks.push(super::Block { aabb: Aabb::new(Vec3::new(p.x, y + height * 0.5 - 0.35, p.y), Vec3::new(half, height * 0.5 + 0.35, 0.34)).turned(yaw), paint: Paint::Sand, solid: true, hidden: true });
        let turn = Quat::from_rotation_y(yaw);
        let rows = (height / 0.24).round().max(1.0) as usize;
        let mut look = self.detail_rng(p, 0xba6);
        for row in 0..rows {
            let n = (half * 2.0 / 0.62).round() as usize - usize::from(row % 2 == 1);
            for i in 0..n {
                let x = (i as f32 - (n as f32 - 1.0) * 0.5) * 0.62;
                for z in [-0.17, 0.17] {
                    let o = turn * Vec3::new(x + look.range(-0.03, 0.03), 0.12 + row as f32 * 0.235, z);
                    self.trim_part(Shape::Cylinder, if look.chance(0.3) { Paint::Tan } else { Paint::Sand }, Vec3::new(p.x, y, p.y) + o, Vec3::new(0.35, 0.66, 0.44), turn * Quat::from_rotation_z(FRAC_PI_2 + look.range(-0.05, 0.05)));
                }
            }
        }
    }

    /// A chest-high wall of sandbags from `a` to `b`.
    fn sandbag_wall(&mut self, a: Vec2, b: Vec2) {
        let length = a.distance(b);
        let dir = (b - a) / length.max(0.1);
        let yaw = f32::atan2(-dir.y, dir.x);
        let n = (length / 2.48).round().max(1.0) as usize;
        for i in 0..n {
            self.bags(a.lerp(b, (i as f32 + 0.5) / n as f32), yaw, length / n as f32 * 0.5, COVER_HEIGHT);
        }
    }

    /// Barbed wire on crossed stakes: it hides nothing and stops nothing.
    fn barbed(&mut self, a: Vec2, b: Vec2) {
        let length = a.distance(b);
        if length < 3.0 {
            return;
        }
        let n = (length / 2.6).ceil() as usize;
        let dir = (b - a) / length;
        let side = Vec3::new(-dir.y, 0.0, dir.x);
        let mut last: Option<Vec3> = None;
        for i in 0..=n {
            let p = a.lerp(b, i as f32 / n as f32);
            if self.near_road(p, 1.5) || (land(self.recipe.layout).river)(p) < 8.0 || self.occupied(p, 0.4) {
                last = None;
                continue;
            }
            let g = self.at(p);
            for q in [-1.0, 1.0f32] {
                self.trim_bar(g + side * 0.4 * q, g - side * 0.4 * q + Vec3::Y * 1.05, 0.06, Paint::Rust);
            }
            if let Some(from) = last {
                for (o, h) in [(-0.35, 0.95), (0.35, 0.95), (0.0, 0.55), (-0.3, 0.25), (0.3, 0.25)] {
                    self.trim_bar(from + side * o + Vec3::Y * h, g + side * -o + Vec3::Y * (h - 0.08), 0.025, Paint::Iron);
                }
            }
            last = Some(g);
        }
    }

    /// A concrete pillbox: a firing slit on three sides, the door on the `back`'s opposite...
    /// `front` is the side it looks out of; you go in behind.
    fn pillbox(&mut self, c: Vec2, front: usize) {
        let half = Vec2::new(2.5, 2.5);
        let g = self.highest(c, half) + 0.02;
        let low = self.lowest(c, half) - 0.4;
        self.solid(Aabb::span(Vec3::new(c.x - half.x, low, c.y - half.y), Vec3::new(c.x + half.x, g, c.y + half.y)), Paint::Concrete);
        let back = 3 - front;
        for side in 0..4 {
            let out = super::shapes::side_out(side);
            let along = Vec2::new(out.y.abs(), out.x.abs());
            let m = c + out * (half.x - 0.22);
            let piece = |w: &mut World, u0: f32, u1: f32, y0: f32, y1: f32| {
                let (p, q) = (m + along * u0 - out.abs() * 0.22, m + along * u1 + out.abs() * 0.22);
                w.solid(Aabb::span(Vec3::new(p.x, g + y0, p.y), Vec3::new(q.x, g + y1, q.y)), Paint::Concrete);
            };
            let end = half.x - if along.x > 0.5 { 0.44 } else { 0.0 };
            if side == back {
                piece(self, -end, -0.85, 0.0, 2.3);
                piece(self, 0.85, end, 0.0, 2.3);
            } else {
                piece(self, -end, end, 0.0, 1.2);
                piece(self, -end, end, 1.72, 2.3);
                piece(self, -end, -end + 0.5, 1.2, 1.72);
                piece(self, end - 0.5, end, 1.2, 1.72);
            }
        }
        self.solid(Aabb::span(Vec3::new(c.x - half.x - 0.2, g + 2.3, c.y - half.y - 0.2), Vec3::new(c.x + half.x + 0.2, g + 2.72, c.y + half.y + 0.2)), Paint::Concrete);
        // Steps up to the door if the ground falls away.
        let out = super::shapes::side_out(back);
        let face = c + out * half.x;
        let drop = g - self.height(face.x + out.x * 0.8, face.y + out.y * 0.8);
        if drop > 0.3 {
            let n = (drop / 0.28).ceil() as usize;
            for i in 1..n {
                let q = face + out * (i as f32 * 0.4 - 0.2);
                let along = Vec2::new(out.y.abs(), out.x.abs());
                let h = along * 0.9 + out.abs() * 0.2;
                self.solid(Aabb::span(Vec3::new(q.x - h.x, low - 1.0, q.y - h.y), Vec3::new(q.x + h.x, g - i as f32 * drop / n as f32, q.y + h.y)), Paint::Concrete);
            }
        }
        // Turf thrown over the top, and camouflage.
        let mut look = self.detail_rng(c, 0x9b0);
        for _ in 0..5 {
            let p = Vec3::new(c.x + look.range(-1.8, 1.8), g + 2.72, c.y + look.range(-1.8, 1.8));
            self.trim_part(Shape::Shard, if look.chance(0.5) { Paint::Olive } else { Paint::Leaf }, p, Vec3::new(look.range(0.8, 1.8), look.range(0.2, 0.5), look.range(0.8, 1.8)), Quat::from_rotation_y(look.range(0.0, TAU)));
        }
    }

    /// A shelter of logs and earth behind the lines, open to the front.
    fn dugout(&mut self, c: Vec2, s: f32) {
        let half = Vec2::new(2.6, 3.4);
        let g = self.highest(c, half) + 0.02;
        let low = self.lowest(c, half) - 0.4;
        self.solid(Aabb::span(Vec3::new(c.x - half.x, low, c.y - half.y), Vec3::new(c.x + half.x, g, c.y + half.y)), Paint::Planks);
        let back = c.x - s * half.x;
        self.solid(Aabb::span(Vec3::new(back - 0.3, low, c.y - half.y), Vec3::new(back + 0.3, g + 2.2, c.y + half.y)), Paint::Wood);
        for z in [-half.y, half.y] {
            self.solid(Aabb::span(Vec3::new(c.x - half.x, low, c.y + z - 0.3), Vec3::new(c.x + half.x, g + 2.2, c.y + z + 0.3)), Paint::Wood);
        }
        self.solid(Aabb::span(Vec3::new(c.x - half.x - 0.4, g + 2.2, c.y - half.y - 0.5), Vec3::new(c.x + half.x + 0.4, g + 2.5, c.y + half.y + 0.5)), Paint::Wood);
        self.lathe(c, &[(4.6, g + 2.5), (3.4, g + 3.1), (0.0, g + 3.4)], Paint::Olive, 14);
        self.solid(Aabb::span(Vec3::new(c.x - 0.8, g, c.y - 0.5), Vec3::new(c.x + 0.3, g + 0.85, c.y + 0.5)), Paint::Oak);
        self.trim(Vec3::new(c.x - 0.6, g + 0.85, c.y - 0.35), Vec3::new(c.x + 0.1, g + 0.87, c.y + 0.35), Paint::Cream);
        self.trim_at(Vec3::new(c.x, g + 1.9, c.y), Vec3::splat(0.08), Paint::Spark);
        self.lights.push(MapLight { at: Vec3::new(c.x, g + 1.8, c.y), paint: Paint::Spark, intensity: 22_000.0, range: 7.0, ..Default::default() });
    }

    /// An army tent: an A of canvas, open at both ends, cots inside.
    fn army_tent(&mut self, c: Vec2, paint: Paint) {
        let g = self.height(c.x, c.y);
        let (w, l, h) = (2.3, 3.0, 2.7);
        for side in [-1.0, 1.0f32] {
            let mut points = Vec::new();
            for x in [-l, l] {
                points.extend([Vec3::new(c.x + x, g, c.y + side * w), Vec3::new(c.x + x, g + 0.1, c.y + side * (w + 0.08)), Vec3::new(c.x + x, g + h, c.y - side * 0.03), Vec3::new(c.x + x, g + h - 0.1, c.y - side * 0.03)]);
            }
            self.roofs.push(Hull { paint, points, anim: crate::model::Anim::None });
            self.solid(Aabb::span(Vec3::new(c.x - 1.0, g - 0.1, c.y + side * 1.45 - 0.4), Vec3::new(c.x + 1.0, g + 0.45, c.y + side * 1.45 + 0.4)), Paint::Linen);
            for x in [-l, l] {
                self.trim_rod(Vec3::new(c.x + x, g + h, c.y), Vec3::new(c.x + x * 1.45, g, c.y + side * 0.8), 0.02, Paint::Bone);
            }
        }
        for x in [-l + 0.1, l - 0.1] {
            self.pole(Vec3::new(c.x + x, g, c.y), h, Paint::Wood);
        }
    }

    /// Howitzers in a ring of sandbags, shells stacked beside them (scenery: they are spent).
    fn gun_pit(&mut self, c: Vec2) {
        let toward = -c.x.signum();
        for (i, z) in [-4.5, 4.5].into_iter().enumerate() {
            let p = c + Vec2::new(0.0, z);
            let y = self.height(p.x, p.y);
            for a in 0..6 {
                let angle = (a as f32 + 0.5) * TAU / 8.0 + if toward > 0.0 { -TAU * 3.0 / 8.0 } else { TAU / 8.0 };
                let q = p + Vec2::from_angle(angle) * 3.7;
                self.bags(q, FRAC_PI_2 - angle, 1.3, 0.95);
            }
            self.solid(Aabb::span(Vec3::new(p.x - 0.7, y - 0.2, p.y - 1.0), Vec3::new(p.x + 0.7, y + 1.2, p.y + 1.0)), Paint::Olive);
            for w in [-1.1, 1.1] {
                self.trim_part(Shape::Cylinder, Paint::Polymer, Vec3::new(p.x, y + 0.62, p.y + w), Vec3::new(1.24, 0.22, 1.24), Quat::from_rotation_x(FRAC_PI_2));
            }
            self.trim_bar(Vec3::new(p.x, y + 1.3, p.y), Vec3::new(p.x + toward * 4.4, y + 3.2, p.y), 0.24, Paint::Gunmetal);
            self.trim_at(Vec3::new(p.x + toward * 0.75, y + 1.3, p.y), Vec3::new(0.05, 0.7, 1.1), Paint::Olive);
            self.trim_bar(Vec3::new(p.x - toward * 0.4, y + 0.6, p.y - 0.3), Vec3::new(p.x - toward * 2.9, y + 0.1, p.y - 0.9), 0.18, Paint::Olive);
            self.trim_bar(Vec3::new(p.x - toward * 0.4, y + 0.6, p.y + 0.3), Vec3::new(p.x - toward * 2.9, y + 0.1, p.y + 0.9), 0.18, Paint::Olive);
            for k in 0..5 {
                self.trim_part(Shape::Cylinder, Paint::Gold, Vec3::new(p.x - toward * (1.6 + k as f32 * 0.22), y + 0.35, p.y + if i == 0 { -2.2 } else { 2.2 }), Vec3::new(0.18, 0.7, 0.18), Quat::IDENTITY);
            }
        }
    }

    /// A timber lookout, `floors` high.
    fn watchtower(&mut self, rng: &mut Rng, c: Vec2, floors: u32) {
        self.building_plan(rng, c, Vec2::new(3.8, 3.2), floors, &Plan { walls: Some(Paint::Wood), trim: Some(Paint::Dark), roof: Roof::Flat, furnish: Furnish::Bare, ..Plan::default() });
    }

    /// A shelled house: its walls broken off at every height, gaps to get in by, rubble inside.
    fn ruin(&mut self, rng: &mut Rng, c: Vec2, half: Vec2, tall: f32, paint: Paint) {
        let g = self.lowest(c, half) - 0.3;
        let floor = self.height(c.x, c.y);
        let corner = rng.below(4);
        for side in 0..4usize {
            let out = super::shapes::side_out(side);
            let along = Vec2::new(out.y.abs(), out.x.abs());
            let (reach, span) = (half.dot(out.abs()), half.dot(along));
            let n = (span * 2.0 / 1.1).round() as usize;
            let door = 1 + rng.below(n - 2);
            let mut h = tall * 0.6;
            for i in 0..n {
                let u = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let p = c + out * (reach - 0.17) + along * u * span;
                // Highest at the corner that still stands.
                let far = [Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::ONE][corner];
                let near = 1.0 - ((p - c) / half).distance(far) / 2.9;
                h = mix(h, tall * (0.12 + near * 0.95), 0.55) + rng.range(-0.55, 0.45);
                if i == door {
                    continue;
                }
                let top = h.clamp(0.5, tall);
                let w = along * (span / n as f32 + 0.004) + out.abs() * 0.17;
                let window = i % 3 == 1 && top > 2.6 && i.abs_diff(door) > 1;
                if window {
                    self.solid(Aabb::span(Vec3::new(p.x - w.x, g, p.y - w.y), Vec3::new(p.x + w.x, floor + 1.1, p.y + w.y)), paint);
                    self.solid(Aabb::span(Vec3::new(p.x - w.x, floor + 2.2, p.y - w.y), Vec3::new(p.x + w.x, floor + top, p.y + w.y)), paint);
                } else {
                    self.solid(Aabb::span(Vec3::new(p.x - w.x, g, p.y - w.y), Vec3::new(p.x + w.x, floor + top, p.y + w.y)), paint);
                }
            }
        }
        self.ground_paint(c.x - half.x + 0.3, c.x + half.x - 0.3, c.y - half.y + 0.3, c.y + half.y - 0.3, Paint::Slate);
        let heap = c + Vec2::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
        self.rubble(rng, heap, half.min_element() * 0.7, 9);
        // Fallen beams.
        for _ in 0..3 {
            let p = c + Vec2::new(rng.range(-0.6, 0.6) * half.x, rng.range(-0.6, 0.6) * half.y);
            let a = Vec3::new(p.x, floor + 0.1, p.y);
            let d = Vec2::from_angle(rng.range(0.0, TAU)) * 2.0;
            self.trim_bar(a, a + Vec3::new(d.x, rng.range(0.4, 1.8), d.y), 0.2, Paint::Walnut);
        }
    }

    /// Broken masonry: stones of every size heaped round `c` (to step over, not to hide behind).
    fn rubble(&mut self, rng: &mut Rng, c: Vec2, r: f32, n: usize) {
        for _ in 0..n {
            let p = c + Vec2::from_angle(rng.range(0.0, TAU)) * r * rng.unit().sqrt();
            let size = rng.range(0.35, 1.0);
            let paint = *rng.pick(&[Paint::Brick, Paint::Rock, Paint::Concrete, Paint::Slate]).unwrap_or(&Paint::Rock);
            let at = self.at(p) + Vec3::Y * size * 0.12;
            let turn = Quat::from_euler(glam::EulerRot::YXZ, rng.range(0.0, TAU), rng.range(-0.4, 0.4), rng.range(-0.4, 0.4));
            self.trim_part(if rng.chance(0.5) { Shape::Cube } else { Shape::Shard }, paint, at, Vec3::new(size, size * 0.5, size * 0.75), turn);
        }
    }

    /// A street barricade: crates, bags and a cart across the way, a gap to squeeze through.
    fn barricade(&mut self, rng: &mut Rng, c: Vec2, along_x: bool) {
        let dir = if along_x { Vec2::X } else { Vec2::Y };
        self.sandbag_wall(c - dir * 1.0, c + dir * 2.6);
        let p = c - dir * 3.6;
        self.boxed(p, Vec2::splat(0.6), 1.2, Paint::Oak);
        self.rubble(rng, c, 2.5, 5);
    }

    /// A tank trap: three steel beams crossed.
    fn hedgehog(&mut self, p: Vec2, turn: f32) {
        let g = self.at(p);
        self.blocks.push(super::Block { aabb: Aabb::new(g + Vec3::Y * 0.5, Vec3::new(0.5, 0.55, 0.5)), paint: Paint::Iron, solid: true, hidden: true });
        let c = g + Vec3::Y * 0.62;
        let spin = Quat::from_rotation_y(turn);
        for d in [Vec3::new(1.0, 0.75, 0.3), Vec3::new(-0.8, 0.75, 0.6), Vec3::new(0.1, 0.75, -1.0)] {
            let d = spin * d.normalize() * 1.05;
            self.trim_bar(c - d, c + d, 0.17, Paint::Rust);
        }
    }

    fn floodlight(&mut self, p: Vec2, height: f32) {
        let g = self.at(p);
        self.pole(g, height, Paint::Iron);
        self.trim_at(g + Vec3::Y * height, Vec3::new(0.7, 0.3, 0.15), Paint::Dark);
        self.trim_at(g + Vec3::new(0.0, height - 0.32, 0.0), Vec3::new(0.6, 0.04, 0.13), Paint::Spark);
        self.lights.push(MapLight { at: g + Vec3::Y * (height - 0.6), paint: Paint::Spark, intensity: 160_000.0, range: 20.0, dusk: true, ..Default::default() });
    }

    /// A goods wagon on the rails (along x), covered or open-topped.
    fn wagon(&mut self, c: Vec2, paint: Paint, open: bool) {
        let g = self.highest(c, Vec2::new(4.0, 1.4));
        for x in [-2.8, 2.8] {
            for z in [-0.75, 0.75] {
                for k in [-0.55, 0.55] {
                    self.trim_part(Shape::Cylinder, Paint::Iron, Vec3::new(c.x + x + k, g + 0.55, c.y + z), Vec3::new(0.85, 0.14, 0.85), Quat::from_rotation_x(FRAC_PI_2));
                }
            }
        }
        self.solid(Aabb::span(Vec3::new(c.x - 4.4, g - 0.2, c.y - 1.4), Vec3::new(c.x + 4.4, g + 1.2, c.y + 1.4)), Paint::Dark);
        let h = if open { 1.3 } else { 2.9 };
        self.solid(Aabb::span(Vec3::new(c.x - 4.5, g + 1.2, c.y - 1.5), Vec3::new(c.x + 4.5, g + 1.2 + h, c.y + 1.5)), paint);
        for i in 0..8 {
            let x = c.x - 4.2 + i as f32 * 1.2;
            self.trim(Vec3::new(x - 0.05, g + 1.25, c.y - 1.55), Vec3::new(x + 0.05, g + 1.15 + h, c.y + 1.55), Paint::Iron);
        }
        if open {
            let mut rng = self.detail_rng(c, 0xc0a1);
            for _ in 0..12 {
                let at = Vec3::new(c.x + rng.range(-3.8, 3.8), g + 2.5, c.y + rng.range(-1.0, 1.0));
                self.trim_part(Shape::Shard, Paint::Dark, at, Vec3::splat(rng.range(0.6, 1.3)), Quat::from_rotation_y(rng.range(0.0, TAU)));
            }
        } else {
            self.trim(Vec3::new(c.x - 1.1, g + 1.4, c.y - 1.58), Vec3::new(c.x + 1.1, g + 3.8, c.y + 1.58), Paint::Walnut);
        }
    }

    /// A tank that did not make it: burnt out, its turret askew, solid cover.
    fn dead_tank(&mut self, p: Vec2, yaw: f32, burning: bool) {
        let g = self.at(p);
        let turn = Quat::from_rotation_y(yaw);
        let mut hull = |c: Vec3, half: Vec3, extra: f32, paint: Paint| {
            self.solid(Aabb::new(g + turn * c, half).turned(yaw + extra), paint);
        };
        hull(Vec3::new(0.0, 0.75, 0.0), Vec3::new(1.15, 0.55, 3.0), 0.0, Paint::Iron);
        hull(Vec3::new(-1.45, 0.45, 0.0), Vec3::new(0.36, 0.6, 3.2), 0.0, Paint::Polymer);
        hull(Vec3::new(1.45, 0.45, 0.0), Vec3::new(0.36, 0.6, 3.2), 0.0, Paint::Polymer);
        hull(Vec3::new(0.3, 1.75, 0.3), Vec3::new(1.05, 0.45, 1.3), 0.5, Paint::Rust);
        let barrel = g + turn * Vec3::new(0.3, 1.7, 0.3);
        self.trim_bar(barrel, barrel + turn * (Quat::from_rotation_y(0.5) * Vec3::new(0.0, -0.35, -4.2)), 0.2, Paint::Iron);
        for side in [-1.45, 1.45f32] {
            for k in 0..6 {
                let c = g + turn * Vec3::new(side + side.signum() * 0.34, 0.5, -2.5 + k as f32);
                self.trim_part(Shape::Cylinder, Paint::Rust, c, Vec3::new(0.75, 0.1, 0.75), turn * Quat::from_rotation_z(FRAC_PI_2));
            }
        }
        if burning {
            self.wreck_fire(p);
        }
    }

    fn wreck_fire(&mut self, p: Vec2) {
        let g = self.at(p);
        let top = self.blocks.iter().filter(|b| b.solid && b.aabb.touches(p.x, p.y, 0.1)).map(|b| b.aabb.top()).fold(g.y, f32::max);
        let at = Vec3::new(p.x, top + 0.1, p.y);
        self.flames.push(at);
        self.lights.push(MapLight { at: at + Vec3::Y * 0.8, paint: Paint::Spark, intensity: 60_000.0, range: 13.0, flicker: crate::lighting::Flicker::Fire, ..Default::default() });
    }

    /// A tree with its top blown off.
    fn dead_tree(&mut self, rng: &mut Rng, p: Vec2) {
        let g = self.at(p) - Vec3::Y * 0.2;
        let h = rng.range(2.6, 6.5);
        self.blocks.push(super::Block { aabb: Aabb::span(g + Vec3::new(-0.24, 0.0, -0.24), g + Vec3::new(0.24, h, 0.24)), paint: Paint::Walnut, solid: true, hidden: true });
        let lean = Vec3::new(rng.range(-0.4, 0.4), h, rng.range(-0.4, 0.4));
        self.trim_bar(g, g + lean, 0.42, Paint::Walnut);
        for _ in 0..3 {
            let t = rng.range(0.45, 0.95);
            let a = g + lean * t;
            let d = Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(0.7, 1.7);
            self.trim_bar(a, a + Vec3::new(d.x, rng.range(0.2, 1.1), d.y), 0.13, Paint::Walnut);
        }
    }

    /// Between the lines: wrecks, traps, shattered trees, rocks.
    fn no_mans_land(&mut self, rng: &mut Rng) {
        for s in SIDES {
            for (x, z, yaw, burning) in [(-96.0, 12.0, 1.1, true), (-84.0, -34.0, -0.7, false), (-58.0, 40.0, 2.3, true), (-30.0, -72.0, 0.4, false), (-122.0, 90.0, 1.9, false), (-68.0, -112.5, -1.45, false)] {
                self.dead_tank(Vec2::new(x, z) * s, yaw + if s > 0.0 { 0.0 } else { 2.6 }, burning);
            }
            for i in 0..14 {
                let p = Vec2::new(-101.0 + (i % 2) as f32 * 3.0, -66.0 + i as f32 * 10.0) * s;
                if !self.near_road(p, 1.0) && !self.occupied(p, 1.0) {
                    self.hedgehog(p, i as f32);
                }
            }
        }
        let mut placed = 0;
        for _ in 0..900 {
            if placed >= 80 {
                break;
            }
            let p = Vec2::new(rng.range(-110.0, 110.0), rng.range(-170.0, 170.0));
            if self.clear_ground(p, 1.6) {
                self.dead_tree(rng, p);
                placed += 1;
            }
        }
        let mut placed = 0;
        for _ in 0..600 {
            if placed >= 34 {
                break;
            }
            let p = Vec2::new(rng.range(-225.0, 225.0), rng.range(-250.0, 250.0));
            if self.clear_ground(p, 4.0) {
                let size = rng.range(1.5, 3.0);
                self.outcrop(rng, p, size);
                placed += 1;
            }
        }
    }

    /// Open ground with nothing on it, off the roads, out of the river, trenches and sites.
    fn clear_ground(&self, p: Vec2, margin: f32) -> bool {
        let g = land(self.recipe.layout);
        (g.river)(p) > 10.0
            && (g.shore)(p) > 11.0 + margin
            && !g.towns.iter().any(|t| (p - t.0).abs().max_element() < t.1 + margin)
            && !self.near_road(p, margin + 0.6)
            && g.trench(p) > 3.4 + margin
            && g.track(p) > 1.4 + margin
            && !self.in_area(p, margin + 1.0)
            && !self.occupied(p, margin)
    }

    /// Woods in the corners and along the flanks, hedgerows, scrub and grass.
    fn valley_green(&mut self, rng: &mut Rng) {
        let wood = |p: Vec2| noise::fbm(SEED ^ 0x77, p.x * 0.014, p.y * 0.014, 2) + smooth((p.length() - 170.0) / 90.0) * 0.55 - if p.x.abs() < 105.0 && p.y.abs() < 175.0 { 0.55 } else { 0.0 };
        let field = |p: Vec2| ground().in_field(p);
        let base = |p: Vec2| p.x.abs() > 212.0 && (-46.0..108.0).contains(&(-p.x.signum() * p.y));
        let mut trees: Vec<Vec2> = Vec::new();
        for _ in 0..12_000 {
            if trees.len() >= 620 {
                break;
            }
            let p = Vec2::new(rng.range(-335.0, 335.0), rng.range(-335.0, 335.0));
            if wood(p) < 0.16 || field(p) || base(p) || trees.iter().any(|t| t.distance_squared(p) < 13.0) || !self.clear_ground(p, 2.2) {
                continue;
            }
            trees.push(p);
            // (Pines behind the beaches.)
            if (valley_shore(p) < 34.0 || trees.len() % 3 == 0) && self.pine(p, rng.range(7.5, 12.0)) {
                continue;
            }
            self.props.push(Prop { kind: PropKind::Tree, pos: self.at(p), yaw: rng.range(0.0, TAU), scale: rng.range(3.8, 6.2) });
        }
        // Hedgerows along the lanes and fields.
        for s in SIDES {
            for (a, b) in [((-205.0, 8.0), (-160.0, 8.0)), ((-207.5, -100.0), (-207.5, -30.0)), ((-185.0, 30.0), (-185.0, 98.0)), ((-145.0, -80.0), (-145.0, -48.0)), ((-128.0, 176.0), (-172.0, 176.0))] {
                let from = self.props.len();
                self.hedge(Vec2::new(a.0, a.1) * s, Vec2::new(b.0, b.1) * s, rng);
                let row = self.props.split_off(from);
                self.props.extend(row.into_iter().filter(|h| !self.near_road(Vec2::new(h.pos.x, h.pos.z), 1.0)).collect::<Vec<_>>());
            }
        }
        let mut bushes = 0;
        for _ in 0..3000 {
            if bushes >= 260 {
                break;
            }
            let p = Vec2::new(rng.range(-300.0, 300.0), rng.range(-300.0, 300.0));
            if (wood(p) < 0.05 && !rng.chance(0.18)) || field(p) || base(p) || !self.clear_ground(p, 0.9) {
                continue;
            }
            self.props.push(Prop { kind: PropKind::Bush, pos: self.at(p), yaw: rng.range(0.0, TAU), scale: rng.range(0.8, 1.4) });
            bushes += 1;
        }
        let mut wild = self.detail_rng(Vec2::new(3.0, 7.0), 0xf10);
        for _ in 0..700 {
            let p = Vec2::new(wild.range(-255.0, 255.0), wild.range(-255.0, 255.0));
            if ground().mud(p) < 0.2 && !field(p) && self.clear_ground(p, 0.4) {
                self.flowers(p, &mut wild);
            }
        }
        // Reeds by the water and grass on the turf.
        for i in 0..31_000 {
            let p = if i % 6 == 0 {
                let z = rng.range(-262.0, 262.0);
                let (m, a) = river(z);
                Vec2::new(m + if rng.chance(0.5) { a } else { -a } + rng.range(5.5, 10.0) * if rng.chance(0.5) { 1.0 } else { -1.0 }, z)
            } else {
                Vec2::new(rng.range(-325.0, 325.0), rng.range(-325.0, 325.0))
            };
            let h = self.height(p.x, p.y);
            if h < self.water + 0.25 || valley_shore(p) < 12.0 || ground().mud(p) > 0.35 || ground().track(p) < 1.8 || field(p) || self.near_road(p, 0.0) || self.in_area(p, 0.0) {
                continue;
            }
            self.grass.push(Vec3::new(p.x, h, p.y));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::{Biome, Weather, WorldRecipe};

    /// Whoever takes an objective has something to drive off in, on the older two as well.
    #[test]
    fn every_objective_has_a_motor_pool() {
        for layout in [Layout::Battlefield, Layout::BrokenCoast] {
            let w = World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear));
            let war = w.war.as_ref().unwrap();
            for (i, (name, flag)) in war.points.iter().enumerate() {
                let near: Vec<_> = war.pads.iter().filter(|p| p.post == Some(i as u8)).map(|p| p.at.distance(*flag)).collect();
                println!("{layout:?} {name}: {near:.0?}");
                assert_eq!(near.len(), 2, "{layout:?}: no motor pool at {name}");
            }
        }
    }
}
