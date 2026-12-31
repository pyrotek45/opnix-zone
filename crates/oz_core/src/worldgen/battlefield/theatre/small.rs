//! The small wild maps: for a dozen people on foot, made with the great battlefields' tools.
//! Each has a shape, a colour and a landmark of its own, high ground and low, and at least two
//! ways from anywhere to anywhere.

use super::{maps::*, wild::Sight, *};

pub(super) static ALL: [(Layout, &Design); 8] = [
    (Layout::RedGorge, &RED_GORGE),
    (Layout::GullCove, &GULL_COVE),
    (Layout::OldQuarry, &OLD_QUARRY),
    (Layout::CloudAbbey, &CLOUD_ABBEY),
    (Layout::FrostHollow, &FROST_HOLLOW),
    (Layout::SunkenTemple, &SUNKEN_TEMPLE),
    (Layout::MillersDowns, &MILLERS_DOWNS),
    (Layout::EmberHollow, &EMBER_HOLLOW),
];

/// A small coast's raggedness, in metres.
pub(super) fn frayed(seed: u64, p: Vec2) -> f32 {
    9.0 * noise::fbm(seed ^ 0xc0, p.x * 0.017, p.y * 0.017, 3) + 2.5 * noise::fbm(seed ^ 0xc1, p.x * 0.07, p.y * 0.07, 2)
}

/// Lumps and hollows a person can hide behind.
pub(super) fn lumps(seed: u64, p: Vec2, tall: f32) -> f32 {
    tall * noise::fbm(seed ^ 0x1a, p.x * 0.026, p.y * 0.026, 3)
}

/// A path for people; a track for carts.
pub(super) const fn path(a: &'static str, b: &'static str) -> Link {
    road(a, b, 2.4)
}
pub(super) const fn track(a: &'static str, b: &'static str) -> Link {
    road(a, b, 3.6)
}

pub(super) const NOWHERE_OPEN: fn(Vec2) -> bool = |_| false;

// ---------------------------------------------------------------------------------------------
// Red Gorge: a river has cut a red plateau in two. Bridges join the rims; ramps at both ends lead
// down to the water, where there is another way across.
// ---------------------------------------------------------------------------------------------

const GORGE_SEED: u64 = 0x6e0_46e1;
const GORGE_LAND: [(f32, f32, f32); 6] = [(-62.0, 8.0, 74.0), (62.0, -8.0, 74.0), (-20.0, -66.0, 58.0), (22.0, 66.0, 58.0), (-84.0, -52.0, 34.0), (86.0, 50.0, 34.0)];
const GORGE: [(f32, f32); 7] = [(-34.0, -170.0), (-12.0, -108.0), (-22.0, -62.0), (4.0, -18.0), (-6.0, 26.0), (22.0, 72.0), (16.0, 170.0)];
/// Where the walls lie back far enough to walk down.
const GORGE_RAMPS: [(f32, f32); 4] = [(-44.0, 34.0), (38.0, -40.0), (-46.0, -92.0), (48.0, 92.0)];

static RED_GORGE: Design = Design {
    seed: GORGE_SEED,
    scale: &SMALL,
    biome: Biome::EmberAtoll,
    look: Look { floor: Floor::Desert, stone: Paint::RedRock, wall: Paint::Adobe, track: Paint::Sand, leaves: &[[Paint::Scrub, Paint::Moss], [Paint::Moss, Paint::Scrub]], noon: 4400.0, air: [0.95, 0.72, 0.50] },
    palette: Palette {
        turf: [rgb(214, 142, 84), rgb(190, 116, 68)],
        mud: rgb(150, 92, 62),
        track: rgb(204, 156, 108),
        bank: rgb(152, 128, 80),
        rock: rgb(170, 78, 50),
        bluff: rgb(186, 88, 54),
        sand: [rgb(226, 172, 118), rgb(206, 148, 98)],
        shingle: rgb(160, 92, 66),
    },
    places: &[
        place("west", "", Kind::Camp(0), (-98.0, 10.0), -FRAC_PI_2),
        place("east", "", Kind::Camp(1), (98.0, -10.0), FRAC_PI_2),
        place("cliff", "CLIFF HOUSES", Kind::CliffHouses, (-52.0, -22.0), -FRAC_PI_2 - 0.2),
        place("ford", "THE FORD", Kind::Colonnade, (18.0, 12.0), 0.3),
        place("fort", "MESA FORT", Kind::DesertFort, (60.0, 30.0), 0.4),
        place("look", "", Kind::Stilts, (-56.0, 62.0), 2.6),
        place("post", "", Kind::Stilts, (52.0, -74.0), -0.6),
    ],
    towns: &[Town { key: "look", reach: 34.0, streets: 2, houses: 5, style: Style::Adobe }, Town { key: "post", reach: 34.0, streets: 2, houses: 5, style: Style::Adobe }],
    links: &[
        // (Over the high bridges first, before there is any other way.)
        track("cliff", "post"), track("look", "fort"),
        track("west", "cliff"), track("east", "fort"), track("west", "look"), track("east", "post"),
        path("cliff", "ford"), path("ford", "fort"), path("look", "ford"), path("post", "ford"), path("look", "cliff"), path("post", "fort"),
    ],
    // (The high bridges.)
    leaps: &[((-46.0, -58.0), (6.0, -60.0)), ((-10.0, 62.0), (46.0, 58.0))],
    relief: |p| {
        let s = GORGE_SEED;
        let d = off(p, &GORGE) + 5.0 * noise::fbm(s ^ 3, p.x * 0.03, p.y * 0.03, 3);
        let lie = GORGE_RAMPS.iter().map(|at| hill(p, *at, 46.0)).fold(0.0, f32::max);
        // Down in two great steps, with a ledge between them.
        let sharp = mix(5.0, 24.0, lie);
        let wall = 0.52 * smooth((d - 15.0) / sharp) + 0.48 * smooth((d - 25.0 - 3.0 * lie) / sharp);
        // Buttes left standing on the plateau.
        let buttes = 9.0 * smooth((noise::fbm(s ^ 5, p.x * 0.021, p.y * 0.021, 2) - 0.24) / 0.09) * smooth((d - 40.0) / 12.0) * smooth((96.0 - p.x.abs()) / 8.0);
        let top = 14.5 + 2.6 * noise::fbm(s, p.x * 0.017, p.y * 0.017, 2) + buttes;
        mix(1.3 + lumps(s, p, 1.0), top, wall) + 0.3 * noise::fbm(s ^ 7, p.x * 0.09, p.y * 0.09, 2)
    },
    shore: |p| shore::outline(p, &GORGE_LAND, 14.0) + frayed(GORGE_SEED, p),
    deep: open_sea,
    tint: |p, y, up, c| {
        // Bands of rust, rose and cream down every face; pale dust on the flat.
        let bands = [rgb(186, 84, 50), rgb(222, 146, 98), rgb(158, 66, 46), rgb(206, 112, 70), rgb(232, 178, 130)];
        let at = (y * 0.95 + 1.6 * noise::fbm(GORGE_SEED ^ 21, p.x * 0.03, p.y * 0.03, 2)).max(0.0);
        let k = at as usize;
        let band = Vec3::from(bands[k % 5]).lerp(Vec3::from(bands[(k + 1) % 5]), smooth((at.fract() - 0.75) / 0.25));
        c.lerp(band, smooth((0.88 - up) / 0.12) * smooth((y - 0.4) / 0.8))
    },
    open: NOWHERE_OPEN,
    rocky: NO_ROCK,
    rivers: &[Stream { line: &[(-34.0, -170.0, 0.0), (-12.0, -108.0, 0.0), (-22.0, -62.0, 0.0), (4.0, -18.0, 0.0), (-6.0, 26.0, 0.0), (22.0, 72.0, 0.0), (16.0, 170.0, 0.0)], half: 3.4 }],
    melts: &[],
    green: Green { pines: 0.0, palms: 0.12, cactus: 0.52, caps: 0.0, dead: 0.14, rocks: 60 },
    woods: 0.36,
    litter: rgb(150, 132, 74),
    farms: 0.0,
    sights: &[Sight::Bones, Sight::Arch, Sight::Cairn, Sight::Camp, Sight::Ruin, Sight::Crates],
};

// ---------------------------------------------------------------------------------------------
// Gull Cove: a horseshoe of green hills round a bay, a village on its inner shore, and an islet
// with boardwalks to it in the middle.
// ---------------------------------------------------------------------------------------------

const COVE_SEED: u64 = 0x6011_c0e5;
const COVE_LAND: [(f32, f32, f32); 9] = [(-84.0, 38.0, 36.0), (-86.0, -8.0, 40.0), (-64.0, -56.0, 44.0), (-18.0, -78.0, 44.0), (30.0, -78.0, 44.0), (70.0, -52.0, 42.0), (88.0, -4.0, 40.0), (84.0, 42.0, 34.0), (64.0, 76.0, 24.0)];
const COVE_ISLE: [(f32, f32, f32); 3] = [(-8.0, 26.0, 19.0), (10.0, 34.0, 20.0), (4.0, 12.0, 14.0)];

static GULL_COVE: Design = Design {
    seed: COVE_SEED,
    scale: &SMALL,
    biome: Biome::IronShoals,
    look: Look { floor: Floor::Meadow, stone: Paint::Cobble, wall: Paint::Cobble, track: Paint::Sand, leaves: &[[Paint::LeafLight, Paint::Leaf], [Paint::Moss, Paint::Leaf]], noon: 5400.0, air: [0.70, 0.84, 0.94] },
    palette: Palette {
        turf: [rgb(110, 154, 78), rgb(88, 134, 70)],
        mud: rgb(120, 96, 70),
        track: rgb(178, 156, 116),
        bank: rgb(150, 142, 104),
        rock: rgb(128, 128, 126),
        bluff: rgb(210, 206, 192),
        sand: [rgb(236, 218, 172), rgb(216, 194, 146)],
        shingle: rgb(166, 160, 148),
    },
    places: &[
        place("west", "", Kind::Camp(0), (-86.0, 38.0), -FRAC_PI_2 - 0.9),
        place("east", "", Kind::Camp(1), (88.0, 10.0), FRAC_PI_2 + 0.9),
        place("boats", "BOATYARD", Kind::Quay, (-52.0, -34.0), PI - 0.85),
        place("light", "GULL LIGHT", Kind::KeepersHouse, (0.0, 24.0), 0.2),
        place("fish", "FISH MARKET", Kind::Quay, (48.0, -38.0), PI + 0.7),
        place("square", "", Kind::Square, (-2.0, -76.0), 0.15),
        place("mill", "", Kind::Mill, (-92.0, -18.0), 0.6),
        place("ruin", "", Kind::Colonnade, (70.0, 74.0), 0.2),
    ],
    towns: &[Town { key: "square", reach: 62.0, streets: 5, houses: 16, style: Style::Hill }],
    links: &[track("west", "boats"), track("boats", "square"), track("square", "fish"), track("fish", "east"), path("west", "light"), path("light", "east"), path("mill", "west"), path("mill", "square"), path("ruin", "east"), path("ruin", "light"), path("boats", "light"), path("fish", "light")],
    leaps: &[],
    relief: |p| {
        let s = COVE_SEED;
        // Low along the bay, high along the outside, broken off at the sea.
        let out = shore::outline(p, &COVE_LAND, 12.0).max(0.0);
        let bay = p.distance(Vec2::new(0.0, 22.0));
        let back = smooth((bay - 66.0) / 42.0);
        let h = 2.0 + 13.5 * back * smooth(out / 26.0) + lumps(s, p, 3.6 * back + 0.8);
        let isle = 5.4 * hill(p, (-1.0, 26.0), 27.0);
        h + isle * (1.0 - back)
    },
    shore: |p| (shore::outline(p, &COVE_LAND, 12.0) + frayed(COVE_SEED, p)).max(shore::outline(p, &COVE_ISLE, 8.0) + 3.0 * noise::fbm(COVE_SEED ^ 9, p.x * 0.05, p.y * 0.05, 2)),
    // (The bay is waded, the sea is not.)
    deep: |p| smooth((p.distance(Vec2::new(0.0, 6.0)) - 76.0) / 22.0) * if p.y > 40.0 || p.length() > 100.0 { 1.0 } else { 0.0 },
    tint: |_, _, _, c| c,
    open: NOWHERE_OPEN,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[],
    green: Green { pines: 0.22, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.03, rocks: 40 },
    woods: 0.46,
    litter: rgb(96, 104, 58),
    farms: 0.0,
    sights: &[Sight::Boat, Sight::Garden, Sight::Boat, Sight::Shrine, Sight::Logs, Sight::Well, Sight::Hay],
};

// ---------------------------------------------------------------------------------------------
// Old Quarry: a hill of white marble with a hole in it. Two ledges wind down round the hole like
// the thread of a screw, to a pool at the bottom; short cuts drop from ledge to ledge.
// ---------------------------------------------------------------------------------------------

const QUARRY_SEED: u64 = 0x0a_44b1e;
const QUARRY_LAND: [(f32, f32, f32); 6] = [(0.0, 0.0, 104.0), (-82.0, 20.0, 46.0), (84.0, -16.0, 46.0), (-46.0, -84.0, 42.0), (50.0, 84.0, 42.0), (70.0, -78.0, 30.0)];
/// The middle of the pit, how wide its floor is, and how far it is from ledge to ledge.
const PIT: (Vec2, f32, f32) = (Vec2::new(2.0, 4.0), 19.0, 11.5);
/// How far down each ledge is, and how many there are.
const LEDGE: f32 = 4.3;
const LEDGES: f32 = 4.0;
/// Where the ledges are worn down into slopes.
const SHORT_CUTS: [(f32, f32); 6] = [(38.0, 22.0), (-34.0, -14.0), (-18.0, 46.0), (22.0, -38.0), (52.0, -22.0), (-50.0, 28.0)];

/// Whether a spot is cut out of the hill (1) or grown over (0).
fn in_the_pit(p: Vec2) -> f32 {
    1.0 - smooth((p.distance(PIT.0) - 62.0 - 9.0 * noise::fbm(QUARRY_SEED ^ 8, p.x * 0.05, p.y * 0.05, 2)) / 12.0)
}

static OLD_QUARRY: Design = Design {
    seed: QUARRY_SEED,
    scale: &SMALL,
    biome: Biome::IronShoals,
    look: Look { floor: Floor::Stone, stone: Paint::Marble, wall: Paint::Marble, track: Paint::Bone, leaves: &[[Paint::Scrub, Paint::Moss], [Paint::Moss, Paint::Leaf]], noon: 5900.0, air: [0.84, 0.88, 0.90] },
    palette: Palette {
        turf: [rgb(150, 154, 96), rgb(128, 136, 82)],
        mud: rgb(168, 158, 140),
        track: rgb(222, 214, 198),
        bank: rgb(206, 208, 194),
        rock: rgb(228, 226, 220),
        bluff: rgb(222, 218, 208),
        sand: [rgb(236, 230, 214), rgb(214, 206, 188)],
        shingle: rgb(196, 192, 184),
    },
    places: &[
        place("west", "", Kind::Camp(0), (-96.0, 20.0), -FRAC_PI_2 + 0.1),
        place("east", "", Kind::Camp(1), (98.0, -18.0), FRAC_PI_2 + 0.1),
        place("works", "STONE WORKS", Kind::StoneWorks, (-34.0, -72.0), 2.9),
        Place { key: "pool", name: "THE POOL", kind: Kind::Colonnade, at: (-6.0, 0.0), yaw: 0.4, level: Some(2.7) },
        place("yard", "LOADING YARD", Kind::FuelDepot, (40.0, 76.0), 0.2),
        place("tower", "", Kind::Lookout, (66.0, -66.0), 0.6),
        place("shrine", "", Kind::Colonnade, (-55.0, 52.0), 0.0),
    ],
    towns: &[Town { key: "shrine", reach: 34.0, streets: 2, houses: 5, style: Style::Hill }, Town { key: "tower", reach: 34.0, streets: 2, houses: 5, style: Style::Hill }],
    links: &[track("west", "works"), track("east", "yard"), path("west", "shrine"), path("east", "tower"), path("shrine", "yard"), path("tower", "works"), track("west", "pool"), track("east", "pool"), path("works", "pool"), path("yard", "pool")],
    leaps: &[],
    relief: |p| {
        let s = QUARRY_SEED;
        let rim = 1.9 + LEDGE * LEDGES + 3.0 * noise::fbm(s, p.x * 0.016, p.y * 0.016, 2);
        let from = p - PIT.0;
        let r = from.length() * (1.0 + 0.14 * noise::fbm(s ^ 2, p.x * 0.02, p.y * 0.02, 2));
        // (Two threads: each climbs two ledges on its way round, and so do those who walk on it.)
        let round = from.to_angle() / PI;
        let t = (r - PIT.1) / PIT.2 + round;
        let stepped = (t.floor() + smooth((t - t.floor() - 0.72) / 0.28) - round) * LEDGE;
        let plain = (t - round) * LEDGE * 0.96;
        let worn = SHORT_CUTS.iter().map(|at| hill(p, *at, 21.0)).fold(0.0, f32::max);
        let pit = 1.9 + mix(stepped, plain, (worn * 1.7).min(1.0)).max(0.0) * smooth((r - PIT.1 + 3.0) / 8.0);
        let far = 1.0 - smooth((p.length() - 78.0) / 48.0);
        let outside = mix(6.0, rim, far) + lumps(s, p, 2.4);
        // Spoil heaps beyond the rim.
        let heaps = 5.0 * smooth((noise::fbm(s ^ 6, p.x * 0.035, p.y * 0.035, 2) - 0.2) / 0.14) * smooth((r - 74.0) / 8.0) * far;
        pit.min(outside) + if pit >= outside { heaps } else { 0.0 }
    },
    shore: |p| shore::outline(p, &QUARRY_LAND, 13.0) + frayed(QUARRY_SEED, p),
    deep: open_sea,
    tint: |p, y, up, c| {
        // Bare white stone everywhere in the pit, veined with grey; the beds of the pool turquoise.
        let within = in_the_pit(p);
        let vein = smooth((noise::fbm(QUARRY_SEED ^ 9, p.x * 0.05 + y * 0.3, p.y * 0.05, 3).abs() - 0.02) / 0.1);
        let white = Vec3::from(rgb(176, 178, 180)).lerp(Vec3::from(rgb(236, 233, 226)), vein) * mix(0.86, 1.0, smooth((up - 0.7) / 0.25));
        let c = c.lerp(white, within * 0.94);
        c.lerp(Vec3::from(rgb(74, 206, 204)), smooth((-0.1 - y) / 0.5) * within)
    },
    open: |p| p.distance(PIT.0) < 24.0,
    rocky: in_the_pit,
    // (The pool.)
    rivers: &[Stream { line: &[(12.0, 12.0, 0.0), (16.0, 6.0, 0.0), (14.0, -4.0, 0.0)], half: 6.0 }],
    melts: &[],
    green: Green { pines: 0.45, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.08, rocks: 70 },
    woods: 0.42,
    litter: rgb(140, 126, 84),
    farms: 0.0,
    sights: &[Sight::Crates, Sight::Cairn, Sight::Ruin, Sight::Logs, Sight::Shrine, Sight::Camp],
};

// ---------------------------------------------------------------------------------------------
// Cloud Abbey: one green peak out of the mist, terraced below, a monastery on its head. High
// ground worth having, and four ways up to it.
// ---------------------------------------------------------------------------------------------

const CLOUD_SEED: u64 = 0xc10_0dab;
const CLOUD_LAND: [(f32, f32, f32); 7] = [(0.0, 0.0, 92.0), (-84.0, -26.0, 44.0), (86.0, 28.0, 44.0), (-30.0, 82.0, 44.0), (36.0, -84.0, 44.0), (-76.0, 62.0, 26.0), (80.0, -60.0, 26.0)];
/// How high the peak stands over the lowlands, and how wide its level head is.
const PEAK: (f32, f32) = (27.0, 25.0);

static CLOUD_ABBEY: Design = Design {
    seed: CLOUD_SEED,
    scale: &SMALL,
    biome: Biome::SunkenReach,
    look: Look { floor: Floor::Jungle, stone: Paint::Cobble, wall: Paint::Cobble, track: Paint::Cobble, leaves: &[[Paint::Blossom, Paint::Blossom], [Paint::LeafLight, Paint::Moss], [Paint::Moss, Paint::Leaf]], noon: 4700.0, air: [0.88, 0.86, 0.88] },
    palette: Palette {
        turf: [rgb(104, 148, 78), rgb(78, 124, 70)],
        mud: rgb(116, 94, 70),
        track: rgb(168, 160, 146),
        bank: rgb(118, 126, 92),
        rock: rgb(110, 116, 116),
        bluff: rgb(120, 124, 122),
        sand: [rgb(206, 198, 170), rgb(180, 172, 146)],
        shingle: rgb(130, 134, 130),
    },
    places: &[
        place("west", "", Kind::Camp(0), (-94.0, -30.0), -FRAC_PI_2 - 0.3),
        place("east", "", Kind::Camp(1), (94.0, 32.0), FRAC_PI_2 - 0.3),
        place("low", "TEA TERRACE", Kind::Colonnade, (-42.0, 62.0), 0.5),
        place("abbey", "THE MONASTERY", Kind::Monastery, (0.0, 0.0), 0.25),
        place("high", "BAMBOO GATE", Kind::Colonnade, (44.0, -62.0), 0.5),
        place("watch", "", Kind::Stilts, (-46.0, -60.0), 0.7),
        place("hut", "", Kind::Stilts, (48.0, 66.0), 3.8),
    ],
    towns: &[Town { key: "low", reach: 44.0, streets: 3, houses: 7, style: Style::Tropic }, Town { key: "high", reach: 44.0, streets: 3, houses: 7, style: Style::Tropic }],
    links: &[track("west", "low"), track("east", "high"), track("west", "watch"), track("east", "hut"), track("low", "hut"), track("high", "watch"), path("west", "abbey"), path("east", "abbey"), path("low", "abbey"), path("high", "abbey"), path("watch", "abbey"), path("hut", "abbey")],
    leaps: &[],
    relief: |p| {
        let s = CLOUD_SEED;
        let r = p.length() + 9.0 * noise::fbm(s, p.x * 0.022, p.y * 0.022, 2);
        let cone = PEAK.0 * (1.0 - smooth((r - PEAK.1) / 52.0));
        // Rice terraces on the lower slopes, banks between them.
        let step = 3.9;
        let t = cone / step;
        let terraced = (t.floor() + smooth((t.fract() - 0.55) / 0.45)) * step;
        let low = smooth((r - 34.0) / 14.0) * (1.0 - 0.6 * hill(p, (0.0, 0.0), 34.0));
        4.0 + mix(cone, terraced, low * 0.85) + lumps(s, p, 1.8) * smooth((r - 28.0) / 14.0)
    },
    shore: |p| shore::outline(p, &CLOUD_LAND, 13.0) + frayed(CLOUD_SEED, p),
    deep: open_sea,
    tint: |p, y, up, c| {
        // Tea in rows on the treads of the terraces; petals under the trees.
        let r = p.length();
        let tread = smooth((up - 0.93) / 0.05) * smooth((r - 34.0) / 8.0) * (1.0 - smooth((r - 78.0) / 10.0));
        let row = smooth(((y * 3.0 + p.to_angle() * 46.0).sin() - 0.1) / 0.5);
        let petals = smooth(2.6 * noise::fbm(CLOUD_SEED ^ 17, p.x * 0.05, p.y * 0.05, 3) - 0.3);
        c.lerp(Vec3::from(rgb(150, 178, 74)).lerp(Vec3::from(rgb(66, 108, 54)), row), 0.62 * tread).lerp(Vec3::from(rgb(226, 170, 178)), 0.55 * petals * smooth((up - 0.8) / 0.1))
    },
    open: NOWHERE_OPEN,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[],
    green: Green { pines: 0.30, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.0, rocks: 50 },
    woods: 0.50,
    litter: rgb(150, 122, 96),
    farms: 0.0,
    sights: &[Sight::Shrine, Sight::Garden, Sight::Cairn, Sight::Shrine, Sight::Well, Sight::Idol],
};

// ---------------------------------------------------------------------------------------------
// Frost Hollow: a frozen lake in a bowl of snow, a research station out on the ice, and pine
// ridges all round that look down on it.
// ---------------------------------------------------------------------------------------------

const FROST_SEED: u64 = 0xf0_5710;
const FROST_LAND: [(f32, f32, f32); 7] = [(0.0, 0.0, 108.0), (-88.0, -10.0, 42.0), (88.0, 12.0, 42.0), (-30.0, -90.0, 40.0), (34.0, 88.0, 40.0), (74.0, -72.0, 26.0), (-74.0, 70.0, 28.0)];

/// How far outside the ice of its lake a spot is.
fn off_lake(p: Vec2) -> f32 {
    let q = turned(p, -0.5) * Vec2::new(0.86, 1.18);
    q.length() - 43.0 + 11.0 * noise::fbm(FROST_SEED ^ 9, p.x * 0.03, p.y * 0.03, 2)
}

static FROST_HOLLOW: Design = Design {
    seed: FROST_SEED,
    scale: &SMALL,
    biome: Biome::FrostbiteStation,
    look: Look { floor: Floor::Snow, stone: Paint::Rock, wall: Paint::Logs, track: Paint::Cobble, leaves: &[[Paint::LeafLight, Paint::Leaf]], noon: 7400.0, air: [0.78, 0.86, 0.96] },
    palette: Palette {
        turf: [rgb(222, 236, 255), rgb(190, 212, 242)],
        mud: rgb(132, 132, 140),
        track: rgb(134, 130, 132),
        bank: rgb(176, 194, 210),
        rock: rgb(88, 96, 114),
        bluff: rgb(98, 108, 126),
        sand: [rgb(180, 190, 202), rgb(154, 166, 180)],
        shingle: rgb(116, 124, 138),
    },
    places: &[
        place("west", "", Kind::Camp(0), (-98.0, -8.0), -FRAC_PI_2),
        place("east", "", Kind::Camp(1), (98.0, 10.0), FRAC_PI_2),
        place("pines", "PINE LODGE", Kind::Lodge, (-26.0, -78.0), 3.0),
        Place { key: "station", name: "ICE STATION", kind: Kind::Station, at: (0.0, 0.0), yaw: 0.5, level: Some(2.8) },
        place("wreck", "THE WRECK", Kind::Crash, (30.0, 76.0), 0.4),
        place("tower", "", Kind::Lookout, (62.0, -58.0), 0.7),
        place("cabin", "", Kind::Stilts, (-62.0, 58.0), 3.6),
    ],
    towns: &[Town { key: "tower", reach: 40.0, streets: 3, houses: 6, style: Style::Alpine }, Town { key: "cabin", reach: 40.0, streets: 3, houses: 6, style: Style::Alpine }],
    links: &[track("west", "pines"), track("east", "wreck"), track("west", "cabin"), track("east", "tower"), track("cabin", "wreck"), track("tower", "pines"), track("west", "station"), track("east", "station"), path("pines", "station"), path("wreck", "station")],
    leaps: &[],
    relief: |p| {
        let s = FROST_SEED;
        let ice = off_lake(p);
        let ring = smooth(ice / 30.0) * (1.0 - 0.62 * smooth((p.length() - 78.0) / 34.0));
        // Gaps in the ridge where the ways come in.
        let gap = [(-66.0, -4.0), (66.0, 6.0)].map(|at| hill(p, at, 30.0)).into_iter().fold(0.0, f32::max);
        let crag = crests(s, p, 58.0);
        let h = 1.9 + ring * (10.0 + 12.0 * crag * crag) * (1.0 - 0.62 * gap) + lumps(s, p, 1.6) * smooth(ice / 14.0);
        // (Ice is level, drifts lie on it here and there.)
        h + 0.5 * smooth((noise::fbm(s ^ 4, p.x * 0.06, p.y * 0.06, 2) - 0.25) / 0.2) * (1.0 - smooth(ice / 8.0))
    },
    shore: |p| shore::outline(p, &FROST_LAND, 13.0) + frayed(FROST_SEED, p),
    deep: open_sea,
    tint: |p, _, up, c| {
        // Blue ice, white cracks through it, snow blown over its edge.
        let ice = 1.0 - smooth((off_lake(p) + 2.0) / 4.0);
        let crack = 1.0 - smooth((noise::fbm(FROST_SEED ^ 11, p.x * 0.06, p.y * 0.06, 3).abs() - 0.008) / 0.02);
        let deep = 0.5 + noise::fbm(FROST_SEED ^ 12, p.x * 0.03, p.y * 0.03, 2);
        let blue = Vec3::from(rgb(98, 166, 210)).lerp(Vec3::from(rgb(158, 208, 234)), deep).lerp(Vec3::from(rgb(232, 244, 252)), 0.8 * crack);
        c.lerp(blue, ice * 0.92 * smooth((up - 0.9) / 0.06))
    },
    open: |p| off_lake(p) < 1.0,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[],
    green: Green { pines: 0.92, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.08, rocks: 60 },
    woods: 0.62,
    litter: rgb(186, 200, 216),
    farms: 0.0,
    sights: &[Sight::Sled, Sight::Logs, Sight::Cairn, Sight::Hide, Sight::Camp, Sight::Crates],
};

// ---------------------------------------------------------------------------------------------
// Sunken Temple: the jungle has the city and the water has the jungle. A stepped temple stands in
// the flood; causeways run dry, everything between them is waded.
// ---------------------------------------------------------------------------------------------

const TEMPLE_SEED: u64 = 0x7e3_91e5;
const TEMPLE_LAND: [(f32, f32, f32); 7] = [(0.0, 0.0, 100.0), (-88.0, 24.0, 42.0), (88.0, -24.0, 42.0), (-20.0, -92.0, 38.0), (24.0, 92.0, 38.0), (-78.0, -56.0, 30.0), (78.0, 58.0, 30.0)];
/// Dry ground in the flood.
const HUMMOCKS: [(f32, f32, f32); 6] = [(-44.0, -34.0, 20.0), (46.0, 36.0, 20.0), (-36.0, 40.0, 17.0), (38.0, -40.0, 17.0), (-8.0, 56.0, 13.0), (10.0, -58.0, 13.0)];

static SUNKEN_TEMPLE: Design = Design {
    seed: TEMPLE_SEED,
    scale: &SMALL,
    biome: Biome::SunkenReach,
    look: Look { floor: Floor::Jungle, stone: Paint::Cobble, wall: Paint::Cobble, track: Paint::Cobble, leaves: &[[Paint::LeafLight, Paint::Moss], [Paint::Leaf, Paint::Moss], [Paint::Moss, Paint::Scrub]], noon: 5000.0, air: [0.60, 0.80, 0.66] },
    palette: Palette {
        turf: [rgb(74, 126, 58), rgb(54, 104, 52)],
        mud: rgb(92, 82, 54),
        track: rgb(140, 136, 116),
        bank: rgb(86, 96, 56),
        rock: rgb(98, 108, 90),
        bluff: rgb(92, 104, 84),
        sand: [rgb(178, 170, 118), rgb(146, 144, 98)],
        shingle: rgb(104, 112, 90),
    },
    places: &[
        place("west", "", Kind::Camp(0), (-98.0, 24.0), -FRAC_PI_2 + 0.1),
        place("east", "", Kind::Camp(1), (98.0, -24.0), FRAC_PI_2 + 0.1),
        place("north", "NORTH SHRINE", Kind::Colonnade, (-44.0, -40.0), 0.3),
        Place { key: "temple", name: "THE TEMPLE", kind: Kind::Temple, at: (0.0, 0.0), yaw: 0.62, level: Some(2.6) },
        place("south", "SOUTH SHRINE", Kind::Colonnade, (44.0, 40.0), 0.3),
        place("tree1", "", Kind::Stilts, (-56.0, 62.0), 2.4),
        place("tree2", "", Kind::Stilts, (56.0, -62.0), -0.7),
        place("crash", "", Kind::Crash, (-10.0, 80.0), 0.1),
    ],
    towns: &[Town { key: "tree1", reach: 34.0, streets: 2, houses: 5, style: Style::Tropic }, Town { key: "tree2", reach: 34.0, streets: 2, houses: 5, style: Style::Tropic }],
    links: &[bank("west", "north", 3.0), bank("east", "south", 3.0), bank("north", "temple", 3.0), bank("south", "temple", 3.0), bank("west", "tree1", 2.6), bank("east", "tree2", 2.6), bank("tree1", "temple", 2.6), bank("tree2", "temple", 2.6), bank("tree1", "crash", 2.6), bank("crash", "south", 2.6), bank("tree2", "north", 2.6)],
    leaps: &[],
    relief: |p| {
        let s = TEMPLE_SEED;
        let r = p.length() + 10.0 * noise::fbm(s, p.x * 0.02, p.y * 0.02, 2);
        let rim = smooth((r - 70.0) / 26.0);
        let dry = HUMMOCKS.iter().map(|(x, z, w)| hill(p, (*x, *z), *w)).fold(0.0, f32::max);
        let marsh = -0.85 + 0.8 * noise::fbm(s ^ 3, p.x * 0.05, p.y * 0.05, 2);
        let hills = 7.0 + 8.0 * smooth(noise::fbm(s ^ 5, p.x * 0.024, p.y * 0.024, 2) * 2.0 + 0.4);
        mix(marsh.max(3.0 * dry - 0.6), hills, rim) + lumps(s, p, 1.3) * rim
    },
    shore: |p| shore::outline(p, &TEMPLE_LAND, 13.0) + frayed(TEMPLE_SEED, p),
    deep: open_sea,
    tint: |p, y, _, c| {
        // Green water plants on the bed, black mud where it shelves.
        let weed = smooth(2.2 * noise::fbm(TEMPLE_SEED ^ 23, p.x * 0.06, p.y * 0.06, 3) + 0.4);
        c.lerp(Vec3::from(rgb(52, 92, 50)).lerp(Vec3::from(rgb(66, 62, 40)), 1.0 - weed), smooth((0.1 - y) / 0.4) * (1.0 - smooth((p.length() - 88.0) / 12.0)))
    },
    open: NOWHERE_OPEN,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[],
    green: Green { pines: 0.0, palms: 0.42, cactus: 0.0, caps: 0.0, dead: 0.03, rocks: 40 },
    woods: 0.78,
    litter: rgb(70, 88, 42),
    farms: 0.0,
    sights: &[Sight::Idol, Sight::Ruin, Sight::Idol, Sight::Camp, Sight::Ruin, Sight::Hide],
};

// ---------------------------------------------------------------------------------------------
// Miller's Downs: rolling chalk hills in high summer, a mill on each of the three tallest,
// lavender and wheat between the hedges, a village and a brook in the dip.
// ---------------------------------------------------------------------------------------------

const DOWNS_SEED: u64 = 0xd0_3115;
const DOWNS_LAND: [(f32, f32, f32); 6] = [(-44.0, 0.0, 84.0), (46.0, 0.0, 84.0), (-82.0, 52.0, 42.0), (84.0, -50.0, 42.0), (-6.0, -78.0, 42.0), (10.0, 80.0, 42.0)];
const MILL_HILLS: [(f32, f32, f32, f32); 3] = [(-48.0, -58.0, 12.0, 50.0), (2.0, 18.0, 10.0, 40.0), (52.0, 60.0, 12.0, 50.0)];

static MILLERS_DOWNS: Design = Design {
    seed: DOWNS_SEED,
    scale: &SMALL,
    biome: Biome::EmberAtoll,
    look: Look { floor: Floor::Meadow, stone: Paint::Cobble, wall: Paint::Cobble, track: Paint::Sand, leaves: &[[Paint::LeafLight, Paint::Leaf], [Paint::Moss, Paint::Leaf], [Paint::LeafLight, Paint::Moss]], noon: 4900.0, air: [0.86, 0.86, 0.80] },
    palette: Palette {
        turf: [rgb(132, 172, 72), rgb(106, 150, 64)],
        mud: rgb(140, 112, 78),
        track: rgb(216, 200, 162),
        bank: rgb(128, 140, 80),
        rock: rgb(222, 218, 204),
        bluff: rgb(236, 232, 220),
        sand: [rgb(232, 216, 170), rgb(210, 192, 148)],
        shingle: rgb(206, 200, 186),
    },
    places: &[
        place("west", "", Kind::Camp(0), (-98.0, 34.0), -FRAC_PI_2 + 0.3),
        place("east", "", Kind::Camp(1), (100.0, -34.0), FRAC_PI_2 + 0.3),
        place("north", "NORTH MILL", Kind::Mill, (-48.0, -58.0), -0.7),
        place("middle", "OLD MILL", Kind::Mill, (2.0, 18.0), 0.3),
        place("south", "SOUTH MILL", Kind::Mill, (52.0, 60.0), 2.5),
        place("village", "", Kind::Square, (32.0, -44.0), 0.35),
        place("barns", "", Kind::Square, (-36.0, 56.0), 0.2),
    ],
    towns: &[Town { key: "village", reach: 46.0, streets: 4, houses: 11, style: Style::Hill }, Town { key: "barns", reach: 40.0, streets: 3, houses: 7, style: Style::Hill }],
    links: &[track("west", "barns"), track("barns", "middle"), track("middle", "village"), track("village", "east"), path("west", "north"), path("north", "village"), path("east", "south"), path("south", "barns"), path("north", "middle"), path("south", "middle")],
    leaps: &[],
    relief: |p| {
        let s = DOWNS_SEED;
        let hills = MILL_HILLS.iter().map(|(x, z, tall, reach)| tall * hill(p, (*x, *z), *reach)).fold(0.0, f32::max);
        let roll = 6.2 + 5.6 * noise::fbm(s, p.x * 0.014, p.y * 0.014, 2);
        let brook = 1.0 - smooth((off(p, &BROOK) - 6.0) / 26.0);
        mix(roll + hills, 1.4, brook * (1.0 - hill(p, (2.0, 18.0), 30.0))) + 0.5 * noise::fbm(s ^ 2, p.x * 0.05, p.y * 0.05, 2)
    },
    shore: |p| shore::outline(p, &DOWNS_LAND, 14.0) + frayed(DOWNS_SEED, p),
    deep: open_sea,
    tint: |p, _, up, c| {
        // Poppies through the grass.
        let poppies = smooth((noise::fbm(DOWNS_SEED ^ 31, p.x * 0.07, p.y * 0.07, 3) - 0.22) / 0.12) * smooth((up - 0.9) / 0.06);
        c.lerp(Vec3::from(rgb(206, 84, 58)), 0.4 * poppies)
    },
    open: NOWHERE_OPEN,
    rocky: NO_ROCK,
    rivers: &[Stream { line: &[(-24.0, -170.0, 0.0), (-10.0, -100.0, 0.0), (-20.0, -46.0, 0.0), (-26.0, 0.0, 0.0), (-6.0, 48.0, 0.0), (6.0, 96.0, 0.0), (-10.0, 170.0, 0.0)], half: 2.8 }],
    melts: &[],
    green: Green { pines: 0.06, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.02, rocks: 14 },
    woods: 0.36,
    litter: rgb(104, 112, 56),
    farms: 80.0,
    sights: &[Sight::Hay, Sight::Well, Sight::Garden, Sight::Hay, Sight::Logs, Sight::Shrine],
};
const BROOK: [(f32, f32); 7] = [(-24.0, -170.0), (-10.0, -100.0), (-20.0, -46.0), (-26.0, 0.0), (-6.0, 48.0), (6.0, 96.0), (-10.0, 170.0)];

// ---------------------------------------------------------------------------------------------
// Ember Hollow: black country with fire in its cracks. Two streams of lava run down from a crater
// past a works that lives on their heat; bridges cross them.
// ---------------------------------------------------------------------------------------------

const EMBER_SEED: u64 = 0xe3b_e401;
const EMBER_LAND: [(f32, f32, f32); 7] = [(0.0, 4.0, 98.0), (-88.0, 26.0, 42.0), (90.0, 22.0, 42.0), (0.0, -88.0, 46.0), (-52.0, 78.0, 40.0), (54.0, 78.0, 40.0), (-70.0, -60.0, 32.0)];
const CRATER: (f32, f32) = (2.0, -74.0);

static EMBER_HOLLOW: Design = Design {
    seed: EMBER_SEED,
    scale: &SMALL,
    biome: Biome::BlackwaterCaldera,
    look: Look { floor: Floor::Ash, stone: Paint::Basalt, wall: Paint::Basalt, track: Paint::Basalt, leaves: &[[Paint::Maple, Paint::Maple], [Paint::Scrub, Paint::Maple]], noon: 3700.0, air: [0.46, 0.32, 0.32] },
    palette: Palette {
        turf: [rgb(74, 66, 68), rgb(56, 50, 54)],
        mud: rgb(52, 44, 44),
        track: rgb(92, 84, 84),
        bank: rgb(70, 62, 56),
        rock: rgb(40, 38, 44),
        bluff: rgb(46, 42, 48),
        sand: [rgb(54, 50, 56), rgb(42, 38, 44)],
        shingle: rgb(62, 56, 60),
    },
    places: &[
        place("west", "", Kind::Camp(0), (-98.0, 26.0), -FRAC_PI_2 + 0.1),
        place("east", "", Kind::Camp(1), (100.0, 24.0), FRAC_PI_2 - 0.1),
        place("tanks", "FUEL TANKS", Kind::FuelDepot, (-62.0, -34.0), 2.4),
        place("works", "POWER WORKS", Kind::PowerWorks, (0.0, 20.0), 0.1),
        place("mine", "THE DIGGINGS", Kind::StoneWorks, (64.0, -30.0), 3.7),
        place("look1", "", Kind::Lookout, (-44.0, 78.0), 0.2),
        place("look2", "", Kind::Lookout, (50.0, 78.0), -0.2),
    ],
    towns: &[Town { key: "look1", reach: 36.0, streets: 2, houses: 5, style: Style::Miners }, Town { key: "look2", reach: 36.0, streets: 2, houses: 5, style: Style::Miners }],
    links: &[track("west", "tanks"), track("east", "mine"), track("west", "look1"), track("east", "look2"), track("look1", "look2"), track("west", "works"), track("east", "works"), path("tanks", "works"), path("mine", "works"), path("look1", "works"), path("look2", "works")],
    leaps: &[],
    relief: |p| {
        let s = EMBER_SEED;
        let from = p.distance(Vec2::new(CRATER.0, CRATER.1)) * (1.0 + 0.12 * noise::fbm(s, p.x * 0.03, p.y * 0.03, 2));
        // The cone, its head blown off.
        let cone = 23.0 * (1.0 - smooth((from - 8.0) / 46.0)) - 9.0 * (1.0 - smooth((from - 3.0) / 11.0));
        let crag = crests(s ^ 2, p, 44.0);
        let ridges = 6.0 * crag * crag * smooth((p.distance(Vec2::new(0.0, 20.0)) - 24.0) / 26.0);
        5.0 + cone + ridges + lumps(s, p, 1.4)
    },
    shore: |p| shore::outline(p, &EMBER_LAND, 13.0) + frayed(EMBER_SEED, p),
    deep: open_sea,
    tint: |p, y, _, c| {
        // Rust and sulphur round the crater, embers in the cracks.
        let near = 1.0 - smooth((p.distance(Vec2::new(CRATER.0, CRATER.1)) - 12.0) / 30.0);
        let rust = smooth(2.0 * noise::fbm(EMBER_SEED ^ 13, p.x * 0.04, p.y * 0.04, 3) + 0.1);
        let sulphur = smooth((noise::fbm(EMBER_SEED ^ 14, p.x * 0.06, p.y * 0.06, 2) - 0.12) / 0.2);
        let seam = 1.0 - smooth((noise::fbm(EMBER_SEED ^ 15, p.x * 0.045, p.y * 0.045, 3).abs() - 0.006) / 0.014);
        c.lerp(Vec3::from(rgb(120, 58, 40)), 0.55 * rust * (0.35 + near)).lerp(Vec3::from(rgb(190, 164, 66)), 0.6 * sulphur * near).lerp(Vec3::from(rgb(226, 82, 24)), 0.65 * seam * smooth((y - 1.5) / 1.0))
    },
    open: |p| p.distance(Vec2::new(CRATER.0, CRATER.1)) < 14.0,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[
        Stream { line: &[(2.0, -72.0, 15.0), (-14.0, -58.0, 13.5), (-28.0, -30.0, 7.0), (-34.0, 6.0, 4.6), (-26.0, 40.0, 3.6), (-14.0, 74.0, 2.4), (-14.0, 128.0, -0.6)], half: 3.4 },
        Stream { line: &[(2.0, -72.0, 15.0), (18.0, -56.0, 13.0), (30.0, -28.0, 6.6), (35.0, 8.0, 4.6), (42.0, 40.0, 3.4), (86.0, 62.0, 1.8), (132.0, 78.0, -0.6)], half: 3.4 },
    ],
    green: Green { pines: 0.0, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.72, rocks: 90 },
    woods: 0.30,
    litter: rgb(62, 50, 46),
    farms: 0.0,
    sights: &[Sight::Vent, Sight::Columns, Sight::Crates, Sight::Columns, Sight::Bones, Sight::Vent],
};
