//! The great battlefields themselves: how each lies, what is on it and what it is made of.
//! Each has an outline, a colour and a landmark of its own, so that a picture of it no bigger
//! than a stamp says which it is.

use super::{wild::Sight, *};

pub(super) const ALL: [(Layout, &Design); 5] = [
    (Layout::WhiteRidge, &WHITE_RIDGE),
    (Layout::DustBasin, &DUST_BASIN),
    (Layout::CinderBay, &CINDER_BAY),
    (Layout::CoralRing, &CORAL_RING),
    (Layout::TwinCities, &TWIN_CITIES),
];

/// No bare rock but on the slopes.
pub(super) const NO_ROCK: fn(Vec2) -> f32 = |_| 0.0;

pub(super) const fn place(key: &'static str, name: &'static str, kind: Kind, at: (f32, f32), yaw: f32) -> Place {
    Place { key, name, kind, at, yaw, level: None }
}

pub(super) const fn town(key: &'static str, reach: f32, streets: usize, houses: usize, style: Style) -> Town {
    Town { key, reach, streets, houses, style }
}

/// A road over land and bridges; one along a bank through the shallows.
pub(super) const fn road(a: &'static str, b: &'static str, width: f32) -> Link {
    Link(a, b, width, false)
}
pub(super) const fn bank(a: &'static str, b: &'static str, width: f32) -> Link {
    Link(a, b, width, true)
}

/// The leaves of an autumn wood.
pub(super) const AUTUMN: [[Paint; 2]; 4] = [[Paint::Amber, Paint::LeafLight], [Paint::Maple, Paint::Amber], [Paint::Maple, Paint::Maple], [Paint::LeafLight, Paint::Moss]];

/// Colours are written as they are seen.
pub(super) const fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// 1 at `at`, falling to 0 at `reach` from it.
pub(super) fn hill(p: Vec2, at: (f32, f32), reach: f32) -> f32 {
    smooth(1.0 - p.distance(Vec2::new(at.0, at.1)) / reach)
}

/// Crests of rock: 0 to 1, sharp at the top.
pub(super) fn crests(seed: u64, p: Vec2, size: f32) -> f32 {
    let one = |s: u64, k: f32| 1.0 - (2.2 * noise::fbm(seed ^ s, p.x * k / size, p.y * k / size, 2)).abs().min(1.0);
    0.62 * one(1, 1.0) + 0.27 * one(2, 2.7) + 0.11 * one(3, 7.9)
}

/// A chain of mountains along a line of (x, z, height, how far its foot is).
pub(super) fn chain(p: Vec2, line: &[(f32, f32, f32, f32)]) -> f32 {
    line.windows(2).map(|w| {
        let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        let (tall, wide) = (mix(w[0].2, w[1].2, smooth(t)), mix(w[0].3, w[1].3, t));
        let near = (1.0 - p.distance(a.lerp(b, t)) / wide).max(0.0);
        tall * near.powf(1.35)
    }).fold(0.0, f32::max)
}

/// How far a spot is from a winding line of (x, z).
pub(super) fn off(p: Vec2, line: &[(f32, f32)]) -> f32 {
    line.windows(2).map(|w| segment(p, Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1))).fold(f32::MAX, f32::min)
}

/// The land `h`, gentle and `level` high about a place that needs room.
pub(super) fn eased(h: f32, p: Vec2, at: (f32, f32), room: f32, level: f32) -> f32 {
    mix(h, level + (h - level) * 0.12, hill(p, at, room * 1.7).powf(0.6))
}

/// A coast's raggedness, in metres: great bights and small ones.
pub(super) fn ragged(seed: u64, p: Vec2, great: f32, small: f32) -> f32 {
    great * noise::fbm(seed ^ 0xc0, p.x * 0.0036, p.y * 0.0036, 3) + small * noise::fbm(seed ^ 0xc1, p.x * 0.017, p.y * 0.017, 2)
}

pub(super) fn open_sea(_: Vec2) -> f32 {
    1.0
}

// ---------------------------------------------------------------------------------------------
// White Ridge: a snowbound island split by mountains from end to end. Three passes lead over
// them, an old fort in the middle one, and fjords cut in from both ends.
// ---------------------------------------------------------------------------------------------

const RIDGE_SEED: u64 = 0x5e0_71d6e;
const RIDGE_LAND: [(f32, f32, f32); 17] = [
    (-820.0, 180.0, 700.0), (820.0, -180.0, 700.0), (0.0, 0.0, 900.0), (-560.0, -760.0, 560.0), (560.0, 780.0, 560.0),
    (-700.0, 860.0, 420.0), (720.0, -860.0, 430.0), (-1230.0, 380.0, 420.0), (1230.0, -360.0, 420.0), (-250.0, -1330.0, 330.0), (240.0, 1330.0, 330.0),
    (-1080.0, -900.0, 190.0), (1040.0, 960.0, 210.0), (-1290.0, -1080.0, 110.0), (1190.0, 1220.0, 90.0), (-980.0, 1280.0, 120.0), (1060.0, -1300.0, 130.0),
];
/// The fjords, from the sea to their heads.
const FJORDS: [&[(f32, f32)]; 3] = [
    &[(330.0, -1960.0), (260.0, -1500.0), (330.0, -1180.0), (230.0, -900.0)],
    &[(-300.0, 1960.0), (-250.0, 1480.0), (-330.0, 1160.0), (-240.0, 880.0)],
    &[(-1960.0, -420.0), (-1560.0, -480.0), (-1300.0, -420.0), (-1130.0, -500.0)],
];
const SPINE: [(f32, f32, f32, f32); 10] = [
    (-330.0, -1500.0, 80.0, 250.0), (-420.0, -1130.0, 150.0, 350.0), (-330.0, -840.0, 40.0, 300.0), (-190.0, -560.0, 165.0, 370.0), (-130.0, -250.0, 135.0, 330.0),
    (0.0, 0.0, 40.0, 330.0), (150.0, 270.0, 145.0, 340.0), (240.0, 580.0, 170.0, 380.0), (330.0, 850.0, 38.0, 300.0), (360.0, 1420.0, 125.0, 350.0),
];
const ICE: [((f32, f32), f32); 2] = [((-560.0, 60.0), 215.0), ((640.0, -640.0), 130.0)];

/// How far outside the ice of a lake a spot is.
fn off_ice(p: Vec2) -> f32 {
    ICE.iter().map(|(c, r)| p.distance(Vec2::new(c.0, c.1)) - r).fold(f32::MAX, f32::min) + 46.0 * noise::fbm(RIDGE_SEED ^ 9, p.x * 0.008, p.y * 0.008, 2)
}

const WHITE_RIDGE: Design = Design {
    seed: RIDGE_SEED,
    scale: &GREAT,
    biome: Biome::FrostbiteStation,
    look: Look { floor: Floor::Snow, stone: Paint::Rock, wall: Paint::Cobble, track: Paint::Cobble, leaves: &[[Paint::LeafLight, Paint::Leaf]], noon: 7600.0, air: [0.80, 0.87, 0.95] },
    palette: Palette {
        turf: [rgb(214, 232, 255), rgb(182, 206, 238)],
        mud: rgb(128, 128, 136),
        track: rgb(122, 118, 120),
        bank: rgb(168, 186, 200),
        rock: rgb(84, 92, 108),
        bluff: rgb(98, 106, 122),
        sand: [rgb(176, 184, 194), rgb(150, 160, 172)],
        shingle: rgb(112, 120, 132),
    },
    places: &[
        place("west", "", Kind::Headquarters(0), (-1230.0, 390.0), 0.22),
        place("east", "", Kind::Headquarters(1), (1230.0, -370.0), 0.3),
        place("frostholm", "FROSTHOLM", Kind::Square, (-760.0, -330.0), 0.4),
        place("sawmill", "SAWMILL", Kind::Factory, (-760.0, -1000.0), -0.5),
        place("north", "NORTH PASS", Kind::Radio, (-330.0, -840.0), 0.7),
        place("lodge", "HIGH LODGE", Kind::Lodge, (-560.0, 650.0), 2.6),
        place("crash", "CRASH ON THE ICE", Kind::Crash, (-560.0, 70.0), 0.9),
        place("fort", "THE PASS", Kind::Fort, (0.0, 0.0), 0.5),
        place("south", "SOUTH PASS", Kind::Lodge, (330.0, 850.0), -0.6),
        place("abbey", "OLD ABBEY", Kind::Abbey, (560.0, -330.0), 2.2),
        place("mine", "SILVER MINE", Kind::Mine, (820.0, 860.0), 2.5),
        place("eastham", "KESTREL", Kind::Square, (740.0, 330.0), -0.3),
        place("light1", "", Kind::Lighthouse, (-1270.0, -1070.0), 0.0),
        place("light2", "", Kind::Lighthouse, (1130.0, 1130.0), 0.0),
        place("look1", "", Kind::Lookout, (-210.0, -190.0), 0.3),
        place("look2", "", Kind::Lookout, (230.0, 160.0), 0.8),
        place("guns1", "", Kind::Guns, (-930.0, 130.0), 0.0),
        place("guns2", "", Kind::Guns, (960.0, -60.0), PI),
    ],
    towns: &[town("frostholm", 210.0, 11, 60, Style::Alpine), town("eastham", 220.0, 12, 64, Style::Alpine), town("lodge", 120.0, 4, 12, Style::Alpine), town("mine", 150.0, 5, 18, Style::Miners)],
    links: &[
        road("west", "frostholm", 7.0), road("west", "lodge", 6.0), road("east", "eastham", 7.0), road("east", "abbey", 6.0),
        road("frostholm", "crash", 6.0), road("crash", "fort", 6.0), road("fort", "abbey", 6.0), road("fort", "eastham", 6.0),
        road("frostholm", "sawmill", 6.0), road("sawmill", "north", 6.0), road("north", "abbey", 6.0),
        road("lodge", "south", 6.0), road("south", "mine", 6.0), road("mine", "eastham", 6.0), road("lodge", "crash", 5.0), road("frostholm", "north", 5.0), road("south", "eastham", 5.0),
        road("light1", "sawmill", 5.0), road("light2", "mine", 5.0), road("look1", "fort", 4.5), road("look2", "fort", 4.5), road("guns1", "west", 5.0), road("guns2", "east", 5.0),
    ],
    leaps: &[],
    relief: |p| {
        let s = RIDGE_SEED;
        let rolls = 9.0 + 13.0 * noise::fbm(s, p.x * 0.0034, p.y * 0.0034, 3) + 1.4 * noise::fbm(s ^ 3, p.x * 0.03, p.y * 0.03, 2);
        let peaks = chain(p + 60.0 * Vec2::new(noise::fbm(s ^ 5, p.x * 0.004, p.y * 0.004, 2), noise::fbm(s ^ 6, p.x * 0.004, p.y * 0.004, 2)), &SPINE);
        let outliers = 70.0 * hill(p, (-1010.0, -180.0), 220.0) + 66.0 * hill(p, (1000.0, 250.0), 240.0) + 58.0 * hill(p, (-860.0, 880.0), 250.0) + 62.0 * hill(p, (850.0, -960.0), 270.0) + 48.0 * hill(p, (560.0, 1180.0), 210.0);
        let tall = peaks.max(outliers);
        let mut h = rolls.max(3.4) + tall * (0.62 + 0.5 * crests(s, p, 210.0));
        // (The passes lie open.)
        for at in [(-330.0, -840.0), (0.0, 0.0), (330.0, 850.0)] {
            h = eased(h, p, at, 75.0, 30.0);
        }
        for at in [(-1230.0, 390.0), (1230.0, -370.0)] {
            h = eased(h, p, at, 250.0, 9.0);
        }
        for at in [(-760.0, -330.0), (740.0, 330.0)] {
            h = eased(h, p, at, 170.0, 11.0);
        }
        // The lakes, frozen over.
        let ice = off_ice(p);
        mix(4.6, h, smooth(ice / 90.0))
    },
    shore: |p| {
        let land = shore::outline(p, &RIDGE_LAND, 40.0) + ragged(RIDGE_SEED, p, 95.0, 13.0);
        FJORDS.iter().map(|f| off(p, f) - 62.0 + 22.0 * noise::fbm(RIDGE_SEED ^ 0xf, p.x * 0.012, p.y * 0.012, 2)).fold(land, f32::min)
    },
    deep: open_sea,
    tint: |p, y, up, c| {
        // Blue ice, cracked; and bare rock where it is too steep for snow, high up.
        let ice = 1.0 - smooth((off_ice(p) + 6.0) / 22.0);
        let crack = 1.0 - smooth((noise::fbm(RIDGE_SEED ^ 8, p.x * 0.03, p.y * 0.03, 2)).abs() / 0.04);
        let ice_colour = Vec3::from(rgb(120, 178, 214)).lerp(Vec3::from(rgb(214, 236, 248)), 0.75 * crack);
        let c = c.lerp(Vec3::from(rgb(92, 98, 114)), smooth((0.84 - up) / 0.1) * smooth((y - 14.0) / 20.0));
        if y < 7.0 { c.lerp(ice_colour, ice * smooth((up - 0.95) / 0.04)) } else { c }
    },
    open: |p| off_ice(p) < 5.0,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[],
    green: Green { pines: 0.95, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.06, rocks: 520 },
    woods: 0.42,
    litter: rgb(168, 178, 196),
    farms: 0.0,
    sights: &[Sight::Camp, Sight::Logs, Sight::Cairn, Sight::Ruin, Sight::Crates, Sight::Hide, Sight::Sled],
};

// ---------------------------------------------------------------------------------------------
// Dust Basin: a desert island about a great ring of red table mountains, with a white salt pan
// inside it. Whoever holds the gaps holds the basin.
// ---------------------------------------------------------------------------------------------

const DUST_SEED: u64 = 0xd057_ba51;
const DUST_LAND: [(f32, f32, f32); 14] = [
    (0.0, 0.0, 1060.0), (-1000.0, -300.0, 560.0), (1010.0, 280.0, 560.0), (-560.0, 860.0, 470.0), (600.0, -840.0, 480.0), (80.0, 1130.0, 330.0), (-160.0, -1130.0, 340.0),
    (-1130.0, 480.0, 260.0), (1120.0, -480.0, 250.0), (-1360.0, 760.0, 120.0), (1380.0, -830.0, 110.0), (430.0, 1480.0, 130.0), (-620.0, -1420.0, 120.0), (900.0, 1130.0, 170.0),
];
const PAN: (f32, f32) = (30.0, -20.0);
/// The gaps in the ring: which way each is from the middle, in radians.
const GAPS: [f32; 5] = [0.42, 1.75, 2.85, 4.05, 5.35];

/// How much of a table mountain stands here, 0 to 1: steep at its edge and flat on top.
fn table(p: Vec2) -> f32 {
    let q = p - Vec2::new(PAN.0, PAN.1);
    let round = q.to_angle();
    let far = 660.0 + 110.0 * noise::fbm(DUST_SEED ^ 4, round.cos() * 1.6, round.sin() * 1.6, 2);
    let ring = 118.0 + 34.0 * noise::fbm(DUST_SEED ^ 6, round.cos() * 3.0, round.sin() * 3.0, 2) - (q.length() - far).abs();
    let gap = GAPS.iter().map(|a| { let d = (round - a + 3.0 * PI).rem_euclid(TAU) - PI; d.abs() * q.length() - 72.0 }).fold(f32::MAX, f32::min);
    let ring = ring.min(gap);
    let others = [((-820.0, -620.0), 150.0), ((-1130.0, 330.0), 120.0), ((-420.0, 1030.0), 140.0), ((830.0, 760.0), 160.0), ((1160.0, -200.0), 110.0), ((340.0, -1140.0), 150.0), ((-300.0, -1190.0), 90.0)];
    let lone = others.iter().map(|((x, z), r)| r - p.distance(Vec2::new(*x, *z))).fold(f32::MIN, f32::max);
    let edge = ring.max(lone) + 34.0 * noise::fbm(DUST_SEED ^ 5, p.x * 0.011, p.y * 0.011, 3);
    // (A slope of scree, then the cliff.)
    0.3 * smooth((edge + 52.0) / 60.0) + 0.7 * smooth(edge / 24.0)
}

const DUST_BASIN: Design = Design {
    seed: DUST_SEED,
    scale: &GREAT,
    biome: Biome::EmberAtoll,
    look: Look { floor: Floor::Desert, stone: Paint::RedRock, wall: Paint::Adobe, track: Paint::Sand, leaves: &[[Paint::Scrub, Paint::Moss]], noon: 4600.0, air: [0.93, 0.76, 0.55] },
    palette: Palette {
        turf: [rgb(214, 146, 86), rgb(196, 122, 68)],
        mud: rgb(150, 96, 62),
        track: rgb(176, 132, 92),
        bank: rgb(150, 128, 78),
        rock: rgb(158, 74, 46),
        bluff: rgb(176, 92, 56),
        sand: [rgb(238, 200, 140), rgb(222, 178, 118)],
        shingle: rgb(164, 122, 90),
    },
    places: &[
        place("west", "", Kind::Headquarters(0), (-1220.0, -250.0), -0.35),
        place("east", "", Kind::Headquarters(1), (1230.0, 240.0), -0.25),
        place("drywell", "DRYWELL", Kind::Square, (-840.0, 130.0), 0.3),
        place("depot", "FUEL DEPOT", Kind::FuelDepot, (-760.0, -280.0), 0.9),
        place("ruins", "SUNKEN RUINS", Kind::Abbey, (-70.0, 1000.0), 0.8),
        place("oasis", "OASIS", Kind::Square, (-170.0, 270.0), 0.6),
        place("derricks", "SALT DERRICKS", Kind::Derricks, (40.0, -60.0), 0.5),
        place("fort", "RED FORT", Kind::DesertFort, (-330.0, -690.0), 0.65),
        place("radio", "TABLE TOP", Kind::Radio, (560.0, -420.0), 0.8),
        place("crash", "CRASH SITE", Kind::Crash, (640.0, -900.0), -0.6),
        place("refinery", "REFINERY", Kind::Factory, (330.0, 420.0), 0.7),
        place("caravan", "CARAVAN GATE", Kind::Square, (880.0, 330.0), -0.4),
        place("light1", "", Kind::Lighthouse, (-1370.0, 740.0), 0.0),
        place("light2", "", Kind::Lighthouse, (400.0, 1430.0), 0.0),
        place("look1", "", Kind::Lookout, (-690.0, 20.0), 0.6),
        place("look2", "", Kind::Lookout, (690.0, 180.0), 0.2),
        place("guns1", "", Kind::Guns, (-900.0, -90.0), 0.0),
        place("guns2", "", Kind::Guns, (960.0, 80.0), PI),
        place("mill1", "", Kind::Turbine, (-560.0, 640.0), 0.4),
        place("mill2", "", Kind::Turbine, (-620.0, 760.0), 0.4),
        place("mill3", "", Kind::Turbine, (-540.0, 860.0), 0.4),
        place("mill4", "", Kind::Turbine, (480.0, 860.0), 0.4),
        place("mill5", "", Kind::Turbine, (560.0, 1000.0), 0.4),
    ],
    towns: &[town("drywell", 210.0, 13, 84, Style::Adobe), town("caravan", 220.0, 13, 88, Style::Adobe), town("oasis", 105.0, 6, 26, Style::Adobe), town("ruins", 130.0, 4, 14, Style::Adobe)],
    links: &[
        road("west", "drywell", 7.0), road("west", "depot", 6.0), road("east", "caravan", 7.0), road("east", "crash", 6.0),
        road("drywell", "oasis", 6.0), road("oasis", "derricks", 6.0), road("derricks", "refinery", 6.0), road("refinery", "caravan", 6.0),
        road("depot", "fort", 6.0), road("fort", "derricks", 5.0), road("fort", "crash", 6.0), road("crash", "radio", 5.0), road("radio", "derricks", 5.0),
        road("drywell", "ruins", 6.0), road("ruins", "caravan", 6.0), road("ruins", "refinery", 5.0), road("depot", "drywell", 5.0),
        road("light1", "drywell", 5.0), road("light2", "ruins", 5.0), road("look1", "drywell", 4.5), road("look2", "caravan", 4.5), road("guns1", "west", 5.0), road("guns2", "east", 5.0),
    ],
    leaps: &[],
    relief: |p| {
        let s = DUST_SEED;
        let q = p.distance(Vec2::new(PAN.0, PAN.1));
        // Dunes outside the ring, their crests across the wind; dead flat salt inside.
        let across = p.dot(Vec2::from_angle(0.5)) + 70.0 * noise::fbm(s ^ 1, p.x * 0.004, p.y * 0.004, 2);
        let dune = (across * TAU / 118.0).sin() * 0.5 + 0.5;
        let dunes = 9.0 * dune.powi(2) * smooth(0.5 + 2.4 * noise::fbm(s ^ 2, p.x * 0.0025, p.y * 0.0025, 2));
        let inside = 1.0 - smooth((q - 380.0) / 170.0);
        let land = 8.0 + 9.0 * noise::fbm(s, p.x * 0.003, p.y * 0.003, 3) + dunes;
        let mut h = mix(land.max(3.4), 4.4 + 0.3 * noise::fbm(s ^ 7, p.x * 0.02, p.y * 0.02, 2), inside);
        for (at, room) in [((-1220.0, -250.0), 250.0), ((1230.0, 240.0), 250.0), ((-840.0, 130.0), 170.0), ((880.0, 330.0), 180.0)] {
            h = eased(h, p, at, room, 8.0);
        }
        let t = table(p);
        h + t * (60.0 + 18.0 * noise::fbm(s ^ 8, p.x * 0.0022, p.y * 0.0022, 2)) + 1.2 * t * noise::fbm(s ^ 9, p.x * 0.04, p.y * 0.04, 2)
    },
    shore: |p| shore::outline(p, &DUST_LAND, 60.0) + ragged(DUST_SEED, p, 70.0, 10.0),
    deep: open_sea,
    tint: |p, y, up, c| {
        let q = p.distance(Vec2::new(PAN.0, PAN.1));
        let salt = (1.0 - smooth((q + 90.0 * noise::fbm(DUST_SEED ^ 11, p.x * 0.007, p.y * 0.007, 3) - 360.0) / 130.0)) * smooth((9.0 - y) / 5.0);
        let seam = 1.0 - smooth(noise::fbm(DUST_SEED ^ 12, p.x * 0.05, p.y * 0.05, 2).abs() / 0.05);
        let white = Vec3::from(rgb(240, 234, 222)).lerp(Vec3::from(rgb(206, 190, 168)), 0.6 * seam);
        // The cliffs are banded, red and cream.
        let band = noise::value(DUST_SEED ^ 13, y * 0.42, 0.5) * 0.5 + 0.5;
        let cliff = Vec3::from(rgb(148, 62, 38)).lerp(Vec3::from(rgb(214, 142, 92)), band);
        c.lerp(white, salt * smooth((up - 0.94) / 0.04)).lerp(cliff, smooth((0.88 - up) / 0.1) * smooth((y - 8.0) / 5.0))
    },
    open: |p| p.distance(Vec2::new(PAN.0, PAN.1)) < 400.0,
    rocky: NO_ROCK,
    rivers: &[Stream { line: &[(-255.0, 318.0, 0.0), (-240.0, 345.0, 0.0), (-205.0, 352.0, 0.0)], half: 17.0 }],
    melts: &[],
    green: Green { pines: 0.0, palms: 0.16, cactus: 0.62, caps: 0.0, dead: 0.22, rocks: 760 },
    woods: 0.10,
    litter: rgb(168, 112, 62),
    farms: 0.0,
    sights: &[Sight::Camp, Sight::Ruin, Sight::Bones, Sight::Well, Sight::Crates, Sight::Arch, Sight::Shrine],
};

// ---------------------------------------------------------------------------------------------
// Cinder Bay: a horseshoe of black rock round a bay. At its head a volcano, its lake of fire
// running down into the sea and cutting the only short road across.
// ---------------------------------------------------------------------------------------------

const CINDER_SEED: u64 = 0xc1d3_ba40;
const PEAK: (f32, f32) = (0.0, -850.0);
const CINDER_LAND: [(f32, f32, f32); 21] = [
    (0.0, -900.0, 640.0), (-520.0, -720.0, 480.0), (520.0, -720.0, 480.0), (-900.0, -330.0, 430.0), (900.0, -330.0, 430.0),
    (-1130.0, 180.0, 410.0), (1130.0, 180.0, 410.0), (-1190.0, 600.0, 380.0), (1190.0, 600.0, 380.0), (-1010.0, 1010.0, 200.0), (980.0, 1040.0, 180.0), (-800.0, 1210.0, 100.0), (760.0, 1180.0, 90.0),
    // The islands in the bay.
    (40.0, 380.0, 210.0), (-80.0, 300.0, 130.0), (-430.0, 700.0, 170.0), (-350.0, 790.0, 110.0), (430.0, 800.0, 170.0), (500.0, 700.0, 100.0), (30.0, 1120.0, 80.0), (-20.0, 1010.0, 60.0),
];

const CINDER_BAY: Design = Design {
    seed: CINDER_SEED,
    scale: &GREAT,
    biome: Biome::BlackwaterCaldera,
    look: Look { floor: Floor::Ash, stone: Paint::Basalt, wall: Paint::Cobble, track: Paint::Basalt, leaves: &[[Paint::Scrub, Paint::Moss]], noon: 4000.0, air: [0.50, 0.38, 0.36] },
    palette: Palette {
        turf: [rgb(40, 40, 47), rgb(60, 57, 63)],
        mud: rgb(34, 32, 36),
        track: rgb(104, 92, 86),
        bank: rgb(66, 62, 62),
        rock: rgb(30, 29, 34),
        bluff: rgb(36, 34, 40),
        sand: [rgb(66, 64, 70), rgb(50, 48, 54)],
        shingle: rgb(58, 56, 60),
    },
    places: &[
        place("west", "", Kind::Headquarters(0), (-1200.0, 560.0), 0.1),
        place("east", "", Kind::Headquarters(1), (1200.0, 560.0), -0.1),
        place("haven", "BLACKHAVEN", Kind::Square, (-960.0, -130.0), 0.5),
        place("plant", "STEAM PLANT", Kind::Factory, (-620.0, -690.0), 0.5),
        place("camp", "ASH CAMP", Kind::FuelDepot, (40.0, -1400.0), 0.2),
        place("wells", "SULPHUR WELLS", Kind::Derricks, (-190.0, -390.0), 0.3),
        place("rim", "FIRE WATCH", Kind::Radio, (330.0, -640.0), -0.9),
        place("mine", "OBSIDIAN MINE", Kind::Mine, (690.0, -760.0), -0.5),
        place("anvil", "ANVIL", Kind::Square, (960.0, -130.0), -0.4),
        place("fort", "BAY FORT", Kind::Fort, (40.0, 380.0), 0.4),
        place("wreck", "WRECK ISLE", Kind::Crash, (-420.0, 700.0), 1.1),
        place("isle", "FISHER ISLE", Kind::Village, (430.0, 780.0), -0.6),
        place("light1", "", Kind::Lighthouse, (-810.0, 1190.0), 0.0),
        place("light2", "", Kind::Lighthouse, (30.0, 1110.0), 0.0),
        place("look1", "", Kind::Lookout, (-780.0, -420.0), 0.3),
        place("look2", "", Kind::Lookout, (800.0, -430.0), 0.2),
        place("guns1", "", Kind::Guns, (-890.0, 300.0), 0.0),
        place("guns2", "", Kind::Guns, (890.0, 300.0), PI),
    ],
    towns: &[town("haven", 220.0, 12, 72, Style::Miners), town("anvil", 220.0, 12, 72, Style::Miners), town("isle", 120.0, 4, 14, Style::Miners)],
    links: &[
        road("west", "haven", 7.0), road("east", "anvil", 7.0), road("haven", "plant", 6.0), road("anvil", "mine", 6.0),
        road("plant", "camp", 6.0), road("camp", "mine", 6.0), road("plant", "wells", 6.0), road("wells", "rim", 6.0), road("rim", "mine", 6.0),
        road("haven", "wells", 5.0), road("anvil", "rim", 5.0),
        road("west", "wreck", 6.0), road("wreck", "fort", 6.0), road("fort", "isle", 6.0), road("isle", "east", 6.0), road("fort", "wells", 6.0),
        road("light1", "west", 5.0), road("light2", "fort", 5.0), road("look1", "haven", 4.5), road("look2", "anvil", 4.5), road("guns1", "west", 5.0), road("guns2", "east", 5.0),
    ],
    leaps: &[],
    relief: |p| {
        let s = CINDER_SEED;
        let q = p - Vec2::new(PEAK.0, PEAK.1);
        let round = q.to_angle();
        // The cone, furrowed all round, its top fallen in.
        let far = q.length() * (1.0 + 0.09 * noise::fbm(s ^ 1, round.cos() * 5.0, round.sin() * 5.0, 2));
        let cone = 168.0 * (1.0 - far / 560.0).max(0.0).powf(1.5);
        let cone = if far < 105.0 { cone.min(mix(98.0, 126.0, smooth((far - 62.0) / 42.0))) } else { cone };
        let rolls = 9.0 + 12.0 * noise::fbm(s, p.x * 0.004, p.y * 0.004, 3) + 1.8 * noise::fbm(s ^ 2, p.x * 0.035, p.y * 0.035, 2);
        // Old flows: long ridges down the arms, and smaller cones.
        let teeth = 62.0 * crests(s, p, 240.0).powi(3) * (hill(p, (-1000.0, 60.0), 420.0) + hill(p, (1000.0, 60.0), 420.0) + hill(p, (-560.0, -960.0), 330.0) + hill(p, (560.0, -1010.0), 330.0)).min(1.0);
        let vents: f32 = [((-1210.0, 40.0), 48.0, 190.0), ((1230.0, 60.0), 44.0, 190.0), ((-560.0, -1010.0), 40.0, 170.0), ((720.0, -1000.0), 42.0, 190.0), ((130.0, 470.0), 26.0, 120.0), ((-480.0, 770.0), 22.0, 110.0), ((500.0, 880.0), 20.0, 100.0)]
            .iter().map(|(at, tall, r)| tall * hill(p, *at, *r).powf(1.2)).sum();
        let mut h = rolls.max(3.4) + cone + teeth + vents;
        for (at, room, level) in [((-1200.0, 560.0), 250.0, 9.0), ((1200.0, 560.0), 250.0, 9.0), ((-960.0, -130.0), 170.0, 10.0), ((960.0, -130.0), 170.0, 10.0), ((40.0, 380.0), 60.0, 11.0), ((-190.0, -390.0), 70.0, 9.0)] {
            h = eased(h, p, at, room, level);
        }
        h
    },
    shore: |p| shore::outline(p, &CINDER_LAND, 26.0) + ragged(CINDER_SEED, p, 60.0, 14.0),
    deep: |p| 0.45 + 0.55 * smooth((p.length() - 900.0) / 400.0),
    tint: |p, y, up, c| {
        // Rust-red cinders on the heights, grey ash in drifts, a little moss low down.
        let red = smooth((y - 26.0) / 26.0) * smooth(0.5 + 2.2 * noise::fbm(CINDER_SEED ^ 21, p.x * 0.009, p.y * 0.009, 3));
        let ash = smooth(2.6 * noise::fbm(CINDER_SEED ^ 22, p.x * 0.006, p.y * 0.006, 3) - 0.25) * smooth((up - 0.9) / 0.06);
        let moss = smooth((13.0 - y) / 6.0) * smooth(2.4 * noise::fbm(CINDER_SEED ^ 23, p.x * 0.008, p.y * 0.008, 3) - 0.2) * smooth((y - 2.4) / 1.0);
        c.lerp(Vec3::from(rgb(104, 46, 36)), 0.8 * red).lerp(Vec3::from(rgb(128, 124, 124)), 0.55 * ash).lerp(Vec3::from(rgb(78, 88, 48)), 0.5 * moss)
    },
    open: |_| false,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[
        Stream { line: &[(0.0, -850.0, 104.0)], half: 58.0 },
        Stream { line: &[(10.0, -800.0, 104.0), (18.0, -740.0, 92.0), (50.0, -640.0, 56.0), (20.0, -540.0, 28.0), (70.0, -440.0, 12.0), (50.0, -350.0, 6.0), (60.0, -270.0, 1.6), (60.0, -210.0, 0.6)], half: 15.0 },
        Stream { line: &[(-140.0, -1130.0, 34.0), (-110.0, -1180.0, 27.0), (-150.0, -1240.0, 19.0)], half: 15.0 },
    ],
    green: Green { pines: 0.25, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.75, rocks: 1100 },
    woods: 0.20,
    litter: rgb(44, 40, 36),
    farms: 0.0,
    sights: &[Sight::Vent, Sight::Columns, Sight::Cairn, Sight::Ruin, Sight::Crates, Sight::Camp, Sight::Vent],
};

// ---------------------------------------------------------------------------------------------
// Coral Ring: a wreath of white beaches and palms round a turquoise lagoon, and out of the
// middle of it a green peak, sheer on every side but two.
// ---------------------------------------------------------------------------------------------

const CORAL_SEED: u64 = 0xc04a_1219;
const CORAL_LAND: [(f32, f32, f32); 34] = [
    // The mountain.
    (0.0, 0.0, 330.0), (-170.0, 190.0, 210.0), (190.0, -170.0, 210.0),
    // The two great islands of the ring.
    (-1240.0, 60.0, 310.0), (-1200.0, -210.0, 260.0), (-1170.0, 330.0, 260.0), (1240.0, -60.0, 310.0), (1200.0, 210.0, 260.0), (1170.0, -330.0, 260.0),
    // North, from west to east.
    (-930.0, -740.0, 190.0), (-840.0, -860.0, 150.0), (-560.0, -1060.0, 170.0), (-420.0, -1120.0, 150.0), (-60.0, -1230.0, 200.0), (110.0, -1220.0, 170.0), (480.0, -1130.0, 150.0), (590.0, -1060.0, 130.0), (880.0, -820.0, 190.0), (960.0, -720.0, 140.0),
    // South, from east to west.
    (930.0, 740.0, 190.0), (840.0, 860.0, 150.0), (560.0, 1060.0, 170.0), (420.0, 1120.0, 150.0), (60.0, 1230.0, 200.0), (-110.0, 1220.0, 170.0), (-480.0, 1130.0, 150.0), (-590.0, 1060.0, 130.0), (-880.0, 820.0, 190.0), (-960.0, 720.0, 140.0),
    // Sand in the lagoon.
    (-600.0, -170.0, 95.0), (-640.0, -90.0, 70.0), (610.0, 180.0, 95.0), (640.0, 100.0, 70.0), (300.0, -640.0, 80.0),
];

const CORAL_RING: Design = Design {
    seed: CORAL_SEED,
    scale: &GREAT,
    biome: Biome::EmberAtoll,
    look: Look { floor: Floor::Jungle, stone: Paint::Cobble, wall: Paint::Cobble, track: Paint::Sand, leaves: &[[Paint::LeafLight, Paint::Moss]], noon: 5600.0, air: [0.62, 0.86, 0.95] },
    palette: Palette {
        turf: [rgb(74, 148, 62), rgb(128, 176, 78)],
        mud: rgb(140, 116, 78),
        track: rgb(214, 190, 142),
        bank: rgb(206, 186, 132),
        rock: rgb(96, 104, 92),
        bluff: rgb(186, 172, 140),
        sand: [rgb(250, 238, 206), rgb(240, 222, 180)],
        shingle: rgb(214, 200, 170),
    },
    places: &[
        place("west", "", Kind::Headquarters(0), (-1230.0, 60.0), 0.0),
        place("east", "", Kind::Headquarters(1), (1230.0, -60.0), 0.0),
        place("palm", "PALM VILLAGE", Kind::Square, (-890.0, -780.0), 0.7),
        place("reef", "REEF BATTERY", Kind::Fort, (-490.0, -1090.0), 0.4),
        place("north", "NORTH HARBOUR", Kind::Square, (10.0, -1230.0), 0.1),
        place("strip", "CRASH BEACH", Kind::Crash, (900.0, -790.0), -0.7),
        place("temple", "SUNKEN TEMPLE", Kind::Abbey, (-190.0, 200.0), 0.8),
        place("peak", "GREEN PEAK", Kind::Radio, (190.0, -170.0), 0.7),
        place("lagoon", "LAGOON", Kind::Square, (890.0, 790.0), 0.8),
        place("tanks", "FUEL ISLE", Kind::FuelDepot, (500.0, 1080.0), 0.4),
        place("cove", "SOUTH COVE", Kind::Square, (-20.0, 1230.0), 0.0),
        place("wreck", "BOATYARD", Kind::Factory, (-900.0, 790.0), -0.7),
        place("sand1", "", Kind::Lookout, (-620.0, -140.0), 0.0),
        place("sand2", "", Kind::Lookout, (620.0, 150.0), 0.0),
        place("light1", "", Kind::Lighthouse, (300.0, -640.0), 0.0),
        place("light2", "", Kind::Lighthouse, (-540.0, 1100.0), 0.0),
        place("guns1", "", Kind::Guns, (-1090.0, -330.0), 0.0),
        place("guns2", "", Kind::Guns, (1090.0, 330.0), PI),
    ],
    towns: &[town("palm", 150.0, 7, 36, Style::Tropic), town("north", 170.0, 8, 42, Style::Tropic), town("lagoon", 150.0, 7, 36, Style::Tropic), town("cove", 170.0, 8, 42, Style::Tropic), town("temple", 90.0, 3, 10, Style::Tropic)],
    links: &[
        road("west", "palm", 6.0), bank("palm", "reef", 6.0), bank("reef", "north", 6.0), bank("north", "strip", 6.0), road("strip", "east", 6.0),
        road("east", "lagoon", 6.0), bank("lagoon", "tanks", 6.0), bank("tanks", "cove", 6.0), bank("cove", "wreck", 6.0), road("wreck", "west", 6.0),
        bank("west", "sand1", 6.0), road("sand1", "temple", 6.0), road("temple", "peak", 6.0), road("peak", "sand2", 6.0), bank("sand2", "east", 6.0),
        bank("north", "light1", 5.0), road("light1", "peak", 5.0), bank("cove", "temple", 6.0), road("light2", "wreck", 5.0), road("guns1", "west", 5.0), road("guns2", "east", 5.0),
    ],
    leaps: &[],
    relief: |p| {
        let s = CORAL_SEED;
        let far = p.length();
        // Low sandy islands, a little higher in the middle of the big ones.
        let low = 4.4 + 2.6 * noise::fbm(s, p.x * 0.008, p.y * 0.008, 3)
            + 22.0 * hill(p, (-1330.0, 330.0), 190.0) + 20.0 * hill(p, (1330.0, -330.0), 190.0) + 15.0 * hill(p, (-830.0, -900.0), 120.0) + 15.0 * hill(p, (830.0, 900.0), 120.0) + 16.0 * hill(p, (150.0, -1290.0), 130.0) + 14.0 * hill(p, (-170.0, 1290.0), 120.0);
        // The peak: a blade of rock from north-west to south-east, forests on its skirts.
        let along = Vec2::from_angle(0.75);
        let (u, v) = (p.dot(along), p.dot(along.perp()));
        let blade = (1.0 - ((u / 290.0).powi(2) + (v / 210.0).powi(2)).sqrt()).max(0.0);
        let mut h = low.max(3.0) + (22.0 * smooth((400.0 - far) / 330.0)) + 150.0 * blade.powf(1.35) * (0.6 + 0.5 * crests(s, p, 130.0));
        for (at, level) in [((-190.0, 200.0), 14.0), ((190.0, -170.0), 42.0)] {
            h = eased(h, p, at, 52.0, level);
        }
        for at in [(-1230.0, 60.0), (1230.0, -60.0)] {
            h = eased(h, p, at, 240.0, 5.4);
        }
        h
    },
    shore: |p| shore::outline(p, &CORAL_LAND, 20.0) + ragged(CORAL_SEED, p, 34.0, 10.0),
    deep: |p| smooth((p.length() + 90.0 * noise::fbm(CORAL_SEED ^ 3, p.x * 0.004, p.y * 0.004, 2) - 1480.0) / 170.0),
    tint: |p, y, up, c| {
        // Coral heads show through the shallows; the peak's rock is dark and hung with green.
        let coral = smooth(3.0 * noise::fbm(CORAL_SEED ^ 31, p.x * 0.02, p.y * 0.02, 3) - 0.5) * smooth((-0.9 - y) / 0.5);
        let jungle = smooth((y - 9.0) / 8.0) * smooth((up - 0.6) / 0.15);
        c.lerp(Vec3::from(rgb(206, 120, 104)), 0.6 * coral).lerp(Vec3::from(rgb(38, 104, 52)), 0.75 * jungle)
    },
    open: |_| false,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[],
    green: Green { pines: 0.0, palms: 0.66, cactus: 0.0, caps: 0.0, dead: 0.0, rocks: 330 },
    woods: 0.55,
    litter: rgb(74, 92, 44),
    farms: 150.0,
    sights: &[Sight::Camp, Sight::Boat, Sight::Idol, Sight::Hide, Sight::Logs, Sight::Ruin, Sight::Garden],
};

// ---------------------------------------------------------------------------------------------
// Twin Cities: autumn woods, and two cities that face each other over a winding channel: the
// west one up on its bluffs, the east one down on its flats.
// ---------------------------------------------------------------------------------------------

const TWIN_SEED: u64 = 0x7e1c_c171;
const TWIN_LAND: [(f32, f32, f32); 15] = [
    (-660.0, -60.0, 760.0), (660.0, 100.0, 760.0), (-1180.0, 330.0, 480.0), (1180.0, -330.0, 480.0), (-560.0, -860.0, 480.0), (600.0, 880.0, 480.0), (-520.0, 900.0, 400.0), (560.0, -880.0, 400.0),
    (-190.0, -1330.0, 270.0), (270.0, 1360.0, 260.0), (-1040.0, -720.0, 300.0), (1070.0, 660.0, 300.0), (-1400.0, -960.0, 100.0), (1420.0, 940.0, 110.0), (-800.0, 1330.0, 120.0),
];
/// The channel: middle line, and how wide it is to either side there.
const CHANNEL: [(f32, f32, f32); 11] = [
    (330.0, -1980.0, 210.0), (190.0, -1560.0, 130.0), (120.0, -1180.0, 82.0), (-60.0, -860.0, 70.0), (-110.0, -560.0, 84.0), (60.0, -260.0, 150.0), (20.0, 40.0, 205.0), (-90.0, 330.0, 120.0), (40.0, 720.0, 70.0), (-20.0, 1180.0, 84.0), (-230.0, 1980.0, 230.0),
];
/// The old island in the middle of it.
const EYOT: [(f32, f32, f32); 3] = [(50.0, -130.0, 60.0), (30.0, 10.0, 88.0), (-20.0, 150.0, 62.0)];

const TWIN_CITIES: Design = Design {
    seed: TWIN_SEED,
    scale: &GREAT,
    biome: Biome::IronShoals,
    look: Look { floor: Floor::Autumn, stone: Paint::Rock, wall: Paint::Cobble, track: Paint::Cobble, leaves: &AUTUMN, noon: 3900.0, air: [0.86, 0.80, 0.70] },
    palette: Palette {
        turf: [rgb(168, 134, 60), rgb(134, 124, 66)],
        mud: rgb(98, 80, 62),
        track: rgb(134, 126, 118),
        bank: rgb(128, 116, 90),
        rock: rgb(122, 116, 112),
        bluff: rgb(142, 132, 122),
        sand: [rgb(196, 180, 146), rgb(172, 158, 128)],
        shingle: rgb(124, 120, 114),
    },
    places: &[
        place("west", "", Kind::Headquarters(0), (-1250.0, 330.0), 0.3),
        place("east", "", Kind::Headquarters(1), (1250.0, -320.0), 0.2),
        place("high", "HIGHTOWN", Kind::Square, (-600.0, -90.0), 0.35),
        place("terraces", "THE TERRACES", Kind::Square, (-470.0, 400.0), 0.9),
        place("abbey", "HILL ABBEY", Kind::Abbey, (-700.0, -800.0), 0.4),
        place("yards", "NORTH YARDS", Kind::Factory, (430.0, -780.0), 0.5),
        place("eyot", "OLD ISLAND", Kind::Village, (30.0, 10.0), 1.45),
        place("low", "LOWTOWN", Kind::Square, (610.0, 120.0), -0.3),
        place("market", "RIVER MARKET", Kind::Square, (420.0, 520.0), 0.4),
        place("farm", "ORCHARD FARM", Kind::Farm, (820.0, 860.0), -0.8),
        place("radio", "RADIO HILL", Kind::Radio, (-560.0, 960.0), 2.7),
        place("light1", "", Kind::Lighthouse, (-1390.0, -940.0), 0.0),
        place("light2", "", Kind::Lighthouse, (1400.0, 920.0), 0.0),
        place("look1", "", Kind::Lookout, (-250.0, -640.0), 0.3),
        place("look2", "", Kind::Lookout, (240.0, 800.0), 0.2),
        place("guns1", "", Kind::Guns, (-960.0, 60.0), 0.0),
        place("guns2", "", Kind::Guns, (980.0, -60.0), PI),
        place("mill1", "", Kind::Turbine, (-980.0, -640.0), 0.4),
        place("mill2", "", Kind::Turbine, (-1080.0, -730.0), 0.4),
        place("mill3", "", Kind::Turbine, (1020.0, 540.0), 0.4),
        place("mill4", "", Kind::Turbine, (1120.0, 620.0), 0.4),
    ],
    towns: &[town("high", 330.0, 56, 230, Style::City), town("low", 340.0, 56, 230, Style::City), town("terraces", 170.0, 8, 44, Style::Hill), town("market", 170.0, 8, 44, Style::Hill), town("radio", 120.0, 4, 14, Style::Hill), town("abbey", 120.0, 4, 14, Style::Hill)],
    links: &[
        road("west", "high", 8.0), road("east", "low", 8.0), road("high", "eyot", 8.0), road("eyot", "low", 8.0),
        road("west", "terraces", 6.0), road("terraces", "high", 7.0), road("terraces", "market", 7.0), road("market", "low", 7.0),
        road("high", "abbey", 6.0), road("abbey", "yards", 7.0), road("yards", "low", 7.0), road("yards", "east", 6.0),
        road("market", "farm", 6.0), road("farm", "east", 6.0), road("radio", "terraces", 6.0), road("radio", "farm", 7.0), road("radio", "west", 6.0), road("abbey", "west", 6.0),
        road("light1", "abbey", 5.0), road("light2", "farm", 5.0), road("look1", "high", 5.0), road("look2", "market", 5.0), road("guns1", "west", 5.0), road("guns2", "east", 5.0),
    ],
    leaps: &[],
    relief: |p| {
        let s = TWIN_SEED;
        let line = CHANNEL.windows(2).map(|w| {
            let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            (p.distance(a.lerp(b, t)), p.x - a.lerp(b, t).x)
        }).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_default();
        let west = smooth(0.5 - line.1 / 90.0);
        // Up on the bluffs, down on the flats; hills behind both.
        let high = 27.0 + 18.0 * noise::fbm(s, p.x * 0.0036, p.y * 0.0036, 3) + 62.0 * hill(p, (-700.0, -800.0), 330.0) + 54.0 * hill(p, (-560.0, 960.0), 300.0) + 50.0 * hill(p, (-1130.0, -620.0), 260.0) + 16.0 * hill(p, (-560.0, 430.0), 180.0);
        let low = 6.0 + 4.0 * noise::fbm(s ^ 1, p.x * 0.004, p.y * 0.004, 3) + 66.0 * hill(p, (1060.0, 560.0), 340.0) + 48.0 * hill(p, (860.0, -900.0), 270.0) + 22.0 * hill(p, (240.0, 1290.0), 230.0) + 17.0 * hill(p, (420.0, 520.0), 150.0);
        let mut h = mix(low.max(3.2), high, west);
        // Ravines down to where the bridges are.
        for (at, reach, level) in [((-190.0, 20.0), 170.0, 6.5), ((-190.0, -760.0), 170.0, 6.5), ((-190.0, 470.0), 170.0, 6.5), ((-110.0, 1000.0), 170.0, 6.5), ((30.0, 10.0), 160.0, 4.2)] {
            h = mix(h, h.min(level), hill(p, at, reach).powf(0.5));
        }
        for (at, level) in [((-1250.0, 330.0), 12.0), ((1250.0, -320.0), 8.0)] {
            h = eased(h, p, at, 250.0, level);
        }
        for (at, room, level) in [((-600.0, -90.0), 230.0, 27.0), ((610.0, 120.0), 230.0, 6.0)] {
            h = eased(h, p, at, room, level);
        }
        h + 0.8 * noise::fbm(s ^ 4, p.x * 0.035, p.y * 0.035, 2)
    },
    shore: |p| {
        let land = shore::outline(p, &TWIN_LAND, 60.0) + ragged(TWIN_SEED, p, 80.0, 10.0);
        let banks = CHANNEL.windows(2).map(|w| {
            let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            p.distance(a.lerp(b, t)) - mix(w[0].2, w[1].2, t)
        }).fold(f32::MAX, f32::min) + 14.0 * noise::fbm(TWIN_SEED ^ 0xb, p.x * 0.012, p.y * 0.012, 2);
        land.min(banks).max(shore::outline(p, &EYOT, 16.0) + 7.0 * noise::fbm(TWIN_SEED ^ 0xe, p.x * 0.02, p.y * 0.02, 2))
    },
    deep: |p| 0.35 + 0.65 * smooth((p.length() - 1300.0) / 300.0),
    tint: |p, _, up, c| {
        // Paved grey through the cities, red leaves under the woods.
        let city = [(-600.0, -90.0, 330.0), (610.0, 120.0, 340.0)].iter().map(|(x, z, r)| 1.0 - smooth((p.distance(Vec2::new(*x, *z)) + 90.0 * noise::fbm(TWIN_SEED ^ 41, p.x * 0.01, p.y * 0.01, 2) - r * 0.72) / 190.0)).fold(0.0, f32::max);
        let leaves = smooth(2.4 * noise::fbm(TWIN_SEED ^ 42, p.x * 0.008, p.y * 0.008, 3) - 0.1) * smooth((up - 0.8) / 0.1);
        c.lerp(Vec3::from(rgb(178, 84, 38)), 0.6 * leaves * (1.0 - city)).lerp(Vec3::from(rgb(134, 134, 132)), 0.8 * city * smooth((up - 0.85) / 0.08))
    },
    open: |_| false,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[],
    green: Green { pines: 0.22, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.05, rocks: 420 },
    woods: 0.46,
    litter: rgb(140, 82, 40),
    farms: 330.0,
    sights: &[Sight::Hay, Sight::Logs, Sight::Ruin, Sight::Well, Sight::Camp, Sight::Garden, Sight::Shrine, Sight::Crates],
};
