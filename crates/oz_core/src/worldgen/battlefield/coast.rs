//! The Broken Coast: a battlefield a mile across, six times the size of Iron Valley.
//!
//! It is an island (see [`super::shore`]): long shallows to the north, beaches and high bluffs on
//! the other three sides. A lake in the south
//! feeds two rivers, which run north either side of a city of skyscrapers and out past a
//! harbour. West of them lie a farm and a suburb, east of them a railway yard and a factory,
//! and the radio station looks down on all of it from a hill in the south. The two
//! headquarters, each with a runway, face each other from the west and east ends of the main
//! road. An old fort holds the isthmus between the city and the lake.
//!
//! The big places are whole maps of their own (see [`World::annex`]) or the set pieces of
//! Iron Valley put down somewhere new ([`World::plot`]); the country between them is made here.

use super::*;
use crate::worldgen::{Biome, Theme, Weather, WorldRecipe};

pub const HALF_EXTENT: f32 = 880.0;
pub const ARENA: f32 = 700.0;
const SEED: u64 = 0xC0A5_7A11;
/// The objectives, A to G.
pub const POINTS: [(&str, Vec2); 7] = [
    ("FARM", Vec2::new(-360.0, -284.0)),
    ("SUBURB", Vec2::new(-360.0, 262.0)),
    ("HARBOUR", Vec2::new(-5.0, -459.0)),
    ("THE CITY", Vec2::new(0.0, 14.0)),
    ("RADIO HILL", Vec2::new(0.0, 577.0)),
    ("RAILWAY", Vec2::new(370.0, -266.0)),
    ("FACTORY", Vec2::new(360.0, 256.0)),
];
/// Headquarters: x of their middles.
const BASE_X: f32 = 610.0;
const RUNWAY_X: f32 = 660.0;

/// The two rivers, from the lake to the sea.
const WEST_RIVER: [(f32, f32); 13] = [
    (-52.0, 366.0), (-82.0, 322.0), (-130.0, 250.0), (-178.0, 184.0), (-170.0, 104.0), (-184.0, 34.0), (-184.0, -34.0),
    (-203.0, -124.0), (-174.0, -210.0), (-186.0, -290.0), (-182.0, -380.0), (-208.0, -480.0), (-224.0, -770.0),
];
const EAST_RIVER: [(f32, f32); 13] = [
    (52.0, 366.0), (92.0, 326.0), (130.0, 250.0), (162.0, 196.0), (200.0, 116.0), (184.0, 34.0), (184.0, -34.0),
    (168.0, -120.0), (202.0, -204.0), (186.0, -290.0), (214.0, -372.0), (204.0, -480.0), (240.0, -770.0),
];
const LAKE: (Vec2, f32) = (Vec2::new(0.0, 392.0), 58.0);
/// Hills: middle, how wide, how high. Every one has its reflection.
const HILLS: [(Vec2, f32, f32); 12] = [
    (Vec2::new(-565.0, -345.0), 80.0, 26.0),
    (Vec2::new(-430.0, -110.0), 48.0, 9.0),
    (Vec2::new(-298.0, -190.0), 42.0, 7.0),
    (Vec2::new(-428.0, 78.0), 44.0, 8.0),
    (Vec2::new(-565.0, 330.0), 74.0, 21.0),
    (Vec2::new(-300.0, 415.0), 52.0, 12.0),
    (Vec2::new(-190.0, 575.0), 80.0, 24.0),
    (Vec2::new(-420.0, 590.0), 96.0, 32.0),
    (Vec2::new(-90.0, -215.0), 34.0, 5.0),
    (Vec2::new(-330.0, -420.0), 50.0, 11.0),
    (Vec2::new(-610.0, 580.0), 90.0, 26.0),
    (Vec2::new(-72.0, 178.0), 26.0, 4.0),
];
/// The towns: middle, how far they reach, and where their own ground stops being used.
const TOWNS: [(Vec2, f32, f32); 4] = [
    (Vec2::new(0.0, 0.0), 114.0, 113.0),
    (Vec2::new(-360.0, 250.0), 114.0, 113.0),
    (Vec2::new(0.0, -470.0), 110.0, 106.0),
    (Vec2::new(370.0, -290.0), 112.0, 106.0),
];
/// How far a town's ground takes to run out into the country.
pub(super) const SKIRTS: f32 = 34.0;

const FIELDS: [Strip; 7] = [
    ((-418.0, -352.0), (-368.0, -322.0), true, [0.62, 0.53, 0.26], [0.54, 0.45, 0.22]),
    ((-360.0, -356.0), (-326.0, -322.0), false, [0.36, 0.28, 0.19], [0.43, 0.34, 0.23]),
    ((-416.0, -250.0), (-370.0, -202.0), false, [0.60, 0.55, 0.28], [0.50, 0.47, 0.24]),
    ((-478.0, -270.0), (-424.0, -200.0), true, [0.38, 0.45, 0.20], [0.34, 0.29, 0.19]),
    ((-344.0, -274.0), (-250.0, -240.0), true, [0.38, 0.45, 0.20], [0.35, 0.29, 0.19]),
    ((-452.0, 384.0), (-376.0, 452.0), true, [0.60, 0.55, 0.28], [0.50, 0.47, 0.24]),
    ((374.0, 372.0), (448.0, 446.0), false, [0.36, 0.28, 0.19], [0.43, 0.34, 0.23]),
];

fn mirror(p: Vec2, s: f32) -> Vec2 {
    Vec2::new(p.x * s, p.y)
}

/// Both rivers' middle lines, west and east.
fn rivers() -> &'static [Vec<Vec2>; 2] {
    static RIVERS: OnceLock<[Vec<Vec2>; 2]> = OnceLock::new();
    RIVERS.get_or_init(|| [curve(&WEST_RIVER, 1.0, 5), curve(&EAST_RIVER, 1.0, 5)])
}

fn river_distance(p: Vec2) -> f32 {
    // (Nowhere near either, the exact distance matters to nobody.)
    let stream = if (110.0..290.0).contains(&p.x.abs()) || p.y > 180.0 {
        rivers()[usize::from(p.x > 0.0)].windows(2).filter(|w| (w[0].y - p.y).abs() < 90.0).map(|w| segment(p, w[0], w[1])).fold(60.0, f32::min)
    } else {
        60.0
    };
    // Wider than Iron Valley's, and wider still toward the sea.
    let wide = 2.5 + smooth((-p.y - 200.0) / 260.0) * 7.0;
    (stream - wide).min(p.distance(LAKE.0) - LAKE.1 + 9.0).max(0.0)
}

/// The long cape past the end of the north coast.
fn north_east(p: Vec2) -> f32 {
    260.0 * smooth((p.x - 600.0) / 60.0) * smooth((-p.y - 380.0) / 50.0)
}

/// How far out to sea a spot is (negative on land).
pub(super) fn out_to_sea(p: Vec2) -> f32 {
    // (Straight along the harbour's quays; on either side of it a head runs out, so the harbour
    // lies in a bay, and beyond them it falls back toward the corners.)
    let wild = smooth((p.x.abs() - 125.0) / 70.0);
    let head = |at: f32, wide: f32, far: f32| far * (-((p.x - at) / wide).powi(2)).exp();
    let heads = head(-318.0, 52.0, 168.0) + head(-262.0, 60.0, 50.0) + head(292.0, 74.0, 84.0) + head(404.0, 40.0, 126.0);
    let shore = -486.0 + wild * (22.0 * noise::fbm(SEED ^ 6, p.x * 0.013, p.y * 0.006, 3) - heads) + 58.0 * smooth((p.x.abs() - 470.0) / 130.0);
    // (The long cape in the north-east stands clear of all that.)
    shore - p.y - north_east(p)
}

/// The country before anything is dug into it.
fn country(p: Vec2) -> f32 {
    let (x, z) = (p.x, p.y);
    let mut h = 3.6 + 3.4 * noise::fbm(SEED, x * 0.0065, z * 0.0065, 3) + 0.8 * noise::fbm(SEED ^ 1, x * 0.021, z * 0.021, 2) + 0.25 * noise::fbm(SEED ^ 2, x * 0.06, z * 0.06, 2);
    let q = Vec2::new(-x.abs(), z);
    for (c, r, up) in HILLS {
        // (Not quite reflections: the east's stand a little apart from where they would.)
        let c = if x > 0.0 { Vec2::new(c.x * 0.96 + 14.0, c.y * 1.05 - 12.0) } else { c };
        let d = q.distance_squared(c) / (r * r);
        if d < 9.0 {
            // Broken, not round: spurs and hollows.
            h += up * (-d).exp() * (1.0 + 0.35 * noise::fbm(SEED ^ 3, x * 0.02, z * 0.02, 2));
        }
    }
    h = h.max(1.0 + 0.2 * noise::value(SEED ^ 4, x * 0.1, z * 0.1));
    // Down to the beach, and a long way out in the shallows.
    let sea = out_to_sea(p);
    if sea > -34.0 {
        h = mix(-0.95, h, smooth(-sea / 34.0));
    }
    h
}

/// The land of the island: the big pieces under everything there is on it, then capes and islets.
const COAST: [(f32, f32, f32); 47] = [
    (0.0, 40.0, 500.0),
    // Both headquarters and their runways.
    (-560.0, -112.0, 162.0), (-560.0, 112.0, 162.0), (-592.0, 0.0, 124.0), (560.0, -112.0, 162.0), (560.0, 112.0, 162.0), (592.0, 0.0, 124.0),
    // The north country.
    (-470.0, -310.0, 172.0), (-330.0, -410.0, 140.0), (0.0, -400.0, 260.0), (470.0, -310.0, 172.0), (330.0, -410.0, 140.0),
    // The south: hills, the crash, the radio station, the abbey.
    (-480.0, 380.0, 200.0), (-280.0, 505.0, 138.0), (0.0, 560.0, 128.0), (480.0, 380.0, 200.0), (280.0, 505.0, 138.0),
    // West: the land swells out behind the runway, a cape stands to the north of it.
    (-716.0, 34.0, 74.0), (-762.0, 84.0, 38.0), (-640.0, -404.0, 50.0), (-700.0, -432.0, 30.0),
    // A long arm to the south-west, with an islet off its end.
    (-610.0, 540.0, 66.0), (-668.0, 606.0, 44.0), (-716.0, 668.0, 30.0), (-742.0, 726.0, 22.0), (-776.0, 786.0, 14.0),
    // South: a hook round a cove, and a stub.
    (96.0, 676.0, 54.0), (152.0, 736.0, 38.0), (214.0, 758.0, 26.0), (264.0, 742.0, 17.0), (-330.0, 660.0, 44.0),
    // South-east: a broad head and a narrow one. East: a bulge, then a bay.
    (590.0, 560.0, 74.0), (656.0, 648.0, 46.0), (700.0, 712.0, 24.0), (700.0, 330.0, 50.0), (762.0, 372.0, 30.0), (722.0, -96.0, 58.0), (764.0, -150.0, 34.0),
    // North-east: the longest of them.
    (640.0, -424.0, 56.0), (706.0, -470.0, 40.0), (764.0, -524.0, 28.0), (806.0, -588.0, 18.0),
    // Islets.
    (-190.0, 752.0, 38.0), (-724.0, 384.0, 32.0), (440.0, 720.0, 36.0), (770.0, -330.0, 30.0), (-764.0, -262.0, 26.0),
];

/// How far inside the island's edge a spot is: the coastline to the west, south and east (well
/// clear of the runways), and to the north where the shallows end.
fn coastline(p: Vec2) -> f32 {
    let calm = smooth((p.y.abs() - 200.0) / 80.0).max(smooth((600.0 - p.x.abs()) / 60.0));
    let land = shore::outline(p, &COAST, 24.0) + (30.0 * noise::fbm(SEED ^ 5, p.x * 0.0085, p.y * 0.0085, 3) + 9.0 * noise::fbm(SEED ^ 7, p.x * 0.035, p.y * 0.035, 2)) * (0.25 + 0.75 * calm);
    let shelf = 84.0 - out_to_sea(p) + 16.0 * noise::fbm(SEED ^ 9, p.x * 0.012, 9.1, 3);
    // (Where the two meet the corner is rounded off.)
    let k = (0.5 + 0.5 * (shelf - land) / 70.0).clamp(0.0, 1.0);
    mix(shelf, land, k) - 70.0 * k * (1.0 - k)
}

/// The straight pieces, in and out of towns and on to bridges: (from, to, width).
fn roads() -> Vec<(Vec2, Vec2, f32)> {
    let v = Vec2::new;
    let mut out = Vec::new();
    for s in [-1.0, 1.0f32] {
        out.extend([
            // From the main road's bridge to the city's ring.
            (v(s * 161.0, 0.0), v(s * 119.0, 0.0), 7.0),
            (v(s * 119.0, -45.4), v(s * 119.0, 45.4), 6.0),
            (v(s * 119.0, -42.0), v(s * 112.0, -42.0), 6.5),
            (v(s * 119.0, 42.0), v(s * 112.0, 42.0), 6.5),
            // The runway.
            (v(s * RUNWAY_X, -190.0), v(s * RUNWAY_X, 190.0), 15.0),
            (v(s * 600.0, 0.0), v(s * 634.0, 0.0), 6.5),
        ]);
    }
    out.extend([
        (v(-60.0, 119.0), v(60.0, 119.0), 6.0),
        (v(-14.0, 119.0), v(-14.0, 112.0), 8.0),
        (v(14.0, 119.0), v(14.0, 112.0), 8.0),
        (v(-17.0, -119.0), v(17.0, -119.0), 6.0),
        (v(-14.0, -119.0), v(-14.0, -112.0), 8.0),
        (v(14.0, -119.0), v(14.0, -112.0), 8.0),
    ]);
    out
}

/// The country roads: where they go, and how wide they are.
const LANES: [(&[(f32, f32)], f32); 21] = [
    // The main road from each headquarters to its bridge.
    (&[(-601.0, 0.0), (-556.0, 0.0), (-500.0, 20.0), (-430.0, -10.0), (-360.0, 10.0), (-296.0, -4.0), (-240.0, 2.0), (-207.0, 0.0)], 7.0),
    (&[(601.0, 0.0), (560.0, 0.0), (520.0, -14.0), (430.0, 14.0), (360.0, -14.0), (298.0, 2.0), (250.0, -2.0), (207.0, 0.0)], 7.0),
    // Up and down the front.
    (&[(-228.0, -290.0), (-238.0, -230.0), (-223.0, -160.0), (-236.0, -90.0), (-226.0, 0.0), (-219.0, 60.0), (-238.0, 130.0), (-224.0, 200.0), (-230.0, 250.0)], 6.0),
    (&[(228.0, -290.0), (221.0, -240.0), (232.0, -140.0), (219.0, -70.0), (228.0, 0.0), (240.0, 70.0), (224.0, 160.0), (232.0, 250.0)], 6.0),
    // Round behind the towns, and across the far south.
    (&[(-492.0, -290.0), (-522.0, -200.0), (-476.0, -110.0), (-504.0, -40.0), (-497.0, 18.0), (-514.0, 90.0), (-484.0, 180.0), (-492.0, 250.0), (-518.0, 330.0), (-486.0, 410.0), (-452.0, 470.0), (-380.0, 490.0), (-290.0, 466.0), (-190.0, 484.0), (-100.0, 472.0), (0.0, 480.0)], 6.0),
    (&[(492.0, -290.0), (510.0, -210.0), (466.0, -120.0), (494.0, -40.0), (490.0, -4.0), (468.0, 100.0), (510.0, 180.0), (492.0, 250.0), (466.0, 330.0), (516.0, 420.0), (462.0, 484.0), (380.0, 466.0), (290.0, 492.0), (190.0, 470.0), (90.0, 486.0), (0.0, 480.0)], 6.0),
    // By the farm and over the river to the harbour road.
    (&[(-492.0, -290.0), (-440.0, -282.0), (-396.0, -290.0), (-324.0, -290.0), (-276.0, -297.0), (-228.0, -290.0), (-209.0, -290.0)], 6.0),
    (&[(-163.0, -290.0), (-110.0, -302.0), (-50.0, -282.0), (0.0, -290.0)], 6.0),
    (&[(163.0, -290.0), (120.0, -280.0), (60.0, -304.0), (0.0, -290.0)], 6.0),
    (&[(0.0, -119.0), (-14.0, -170.0), (12.0, -232.0), (0.0, -290.0), (0.0, -330.0), (0.0, -368.0)], 7.0),
    (&[(-360.0, -290.0), (-360.0, -246.0), (-342.0, -170.0), (-374.0, -90.0), (-350.0, -34.0), (-360.0, 10.0)], 6.0),
    // The railway yard's gates.
    (&[(492.0, -290.0), (478.0, -290.0)], 6.0),
    (&[(262.0, -290.0), (228.0, -290.0), (209.0, -290.0)], 6.0),
    (&[(360.0, -178.0), (378.0, -110.0), (348.0, -56.0), (360.0, -14.0)], 6.0),
    // The suburb's avenue, from both ends.
    (&[(-492.0, 250.0), (-472.0, 250.0)], 6.5),
    (&[(-248.0, 250.0), (-230.0, 250.0), (-159.0, 250.0)], 6.5),
    // Through the factory.
    (&[(492.0, 250.0), (420.0, 250.0), (306.0, 250.0), (264.0, 257.0), (232.0, 250.0), (159.0, 250.0)], 6.0),
    (&[(360.0, 250.0), (360.0, 206.0), (342.0, 130.0), (374.0, 60.0), (360.0, -14.0)], 6.0),
    // Through the fort, and up to the city.
    (&[(-101.0, 250.0), (-74.0, 244.0), (-48.0, 250.0), (-17.5, 250.0)], 6.0),
    (&[(101.0, 250.0), (76.0, 256.0), (48.0, 250.0), (17.5, 250.0)], 6.0),
    (&[(0.0, 480.0), (0.0, 520.0), (0.0, 577.0)], 5.0),
];
/// Two more, narrow ones, between the fort and the city.
const PATHS: [(&[(f32, f32)], f32); 2] = [(&[(-57.0, 119.0), (-68.0, 160.0), (-46.0, 206.0), (-66.0, 246.0)], 4.5), (&[(57.0, 119.0), (48.0, 166.0), (72.0, 210.0), (70.0, 254.0)], 4.5)];

/// Every bridge: from, to, width. The east's are these reflected.
const BRIDGES: [(Vec2, Vec2, f32); 3] = [
    (Vec2::new(-208.0, 0.0), Vec2::new(-160.0, 0.0), 8.0),
    (Vec2::new(-210.0, -290.0), Vec2::new(-162.0, -290.0), 7.0),
    (Vec2::new(-160.0, 250.0), Vec2::new(-100.0, 250.0), 7.0),
];

pub(super) fn ground() -> &'static Ground {
    static GROUND: OnceLock<Ground> = OnceLock::new();
    GROUND.get_or_init(plan)
}

pub(super) fn curve(line: &[(f32, f32)], s: f32, fine: usize) -> Vec<Vec2> {
    let p = |i: isize| {
        let (x, z) = line[i.clamp(0, line.len() as isize - 1) as usize];
        Vec2::new(x * s, z)
    };
    let mut out = Vec::new();
    for i in 0..line.len() as isize - 1 {
        let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
        out.extend((0..fine).map(|k| {
            let t = k as f32 / fine as f32;
            0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
        }));
    }
    out.push(p(line.len() as isize - 1));
    out
}

fn plan() -> Ground {
    let v = Vec2::new;
    let mut sites = vec![
        // The farm, the fort, the factory and the radio station.
        Site(v(-360.0, -290.0), v(32.0, 27.0), 3.4, 24.0),
        Site(v(0.0, 248.0), v(20.0, 18.0), FORT_TOP, 22.0),
        Site(v(360.0, 246.0), v(38.0, 31.0), 3.2, 22.0),
        Site(v(0.0, 585.0), v(27.0, 25.0), 24.0, 78.0),
        // The crash, the abbey, the fuel depot and the lighthouse.
        Site(v(-300.0, 545.0), v(26.0, 17.0), 9.0, 30.0),
        Site(v(300.0, 545.0), v(27.0, 19.0), 9.0, 30.0),
        Site(v(296.0, -62.0), v(26.0, 20.0), 3.6, 20.0),
        Site(v(-318.0, -462.0), v(8.0, 8.0), 7.5, 22.0),
        Site(v(318.0, -462.0), v(8.0, 8.0), 7.5, 22.0),
    ];
    for s in [-1.0, 1.0f32] {
        sites.extend([
            // Headquarters, the airfield beside it, the park on its other side and the runway.
            Site(v(s * BASE_X, 0.0), v(24.0, 40.0), 4.4, 26.0),
            Site(v(s * (BASE_X - 1.0), s * -AIR_Z), v(25.0, 29.0), 4.4, 24.0),
            Site(v(s * (BASE_X - 1.0), s * AIR_Z), v(25.0, 29.0), 4.4, 24.0),
            Site(v(s * RUNWAY_X, 0.0), v(11.0, 194.0), 4.4, 22.0),
            // Where the bridges land.
            Site(v(s * 215.0, 0.0), v(8.0, 6.0), DECK, 16.0),
            Site(v(s * 154.0, 0.0), v(7.0, 6.0), DECK, 12.0),
            Site(v(s * 217.0, -290.0), v(8.0, 6.0), DECK, 16.0),
            Site(v(s * 155.0, -290.0), v(8.0, 6.0), DECK, 16.0),
            Site(v(s * 167.0, 250.0), v(8.0, 6.0), DECK, 16.0),
            Site(v(s * 93.0, 250.0), v(8.0, 6.0), DECK, 16.0),
            // Gun pits, lookouts and the hamlets at the crossroads.
            Site(v(s * 420.0, 36.0), v(9.0, 9.0), 7.5, 14.0),
            Site(v(s * 246.0, -205.0), v(5.0, 5.0), 7.0, 14.0),
            Site(v(s * 520.0, 505.0), v(6.0, 6.0), 12.0, 30.0),
            Site(v(s * 110.0, -330.0), v(5.0, 5.0), 4.5, 14.0),
            Site(v(s * 252.0, 22.0), v(16.0, 12.0), 3.4, 14.0),
            Site(v(s * 540.0, -265.0), v(15.0, 17.0), 5.0, 18.0),
        ]);
    }
    // The west's trenches; the east's are these reflected.
    let west: Vec<Vec<Vec2>> = vec![
        // The fire trench across the front, a gap for the road.
        vec![v(-268.0, -150.0), v(-260.0, -122.0), v(-271.0, -96.0), v(-262.0, -70.0), v(-271.0, -44.0), v(-267.0, -14.0)],
        vec![v(-272.0, 48.0), v(-263.0, 74.0), v(-273.0, 100.0), v(-264.0, 128.0)],
        // Back to the support line.
        vec![v(-271.0, -96.0), v(-289.0, -100.0), v(-298.0, -80.0), v(-297.0, -50.0), v(-300.0, -14.0)],
        vec![v(-273.0, 100.0), v(-290.0, 96.0), v(-299.0, 74.0), v(-300.0, 14.0)],
        // Before the farm and above the coast road.
        vec![v(-246.0, -300.0), v(-256.0, -316.0), v(-248.0, -332.0), v(-259.0, -348.0), v(-252.0, -366.0)],
        // Landward of the harbour.
        vec![v(-12.0, -334.0), v(-34.0, -342.0), v(-56.0, -333.0), v(-80.0, -341.0), v(-98.0, -334.0)],
        // Round the fort's hill, and below the radio station.
        vec![v(-31.0, 241.0), v(-29.0, 228.0), v(-18.0, 218.0), v(-4.0, 215.0)],
        vec![v(-31.0, 255.0), v(-29.0, 268.0), v(-18.0, 278.0), v(-4.0, 281.0)],
        vec![v(-18.0, 512.0), v(-34.0, 520.0), v(-52.0, 513.0), v(-74.0, 522.0)],
        // On the bridgehead over the main road's river.
        vec![v(-140.0, 12.0), v(-133.0, 28.0), v(-142.0, 46.0), v(-134.0, 64.0)],
        vec![v(-140.0, -12.0), v(-133.0, -28.0), v(-142.0, -46.0), v(-134.0, -64.0)],
    ];
    let east: Vec<Vec<Vec2>> = west.iter().map(|line| line.iter().map(|p| mirror(*p, -1.0)).collect()).collect();
    let trenches: Vec<Vec<Vec2>> = west.into_iter().chain(east).collect();
    let lanes: [&[(f32, f32)]; 8] = [
        // Headquarters up the north side to the coast and along it.
        &[(-600.0, -40.0), (-575.0, -120.0), (-590.0, -210.0), (-540.0, -300.0), (-470.0, -360.0), (-440.0, -430.0), (-360.0, -446.0), (-290.0, -440.0), (-262.0, -400.0), (-236.0, -330.0), (-228.0, -296.0)],
        // Headquarters down the south side.
        &[(-600.0, 40.0), (-560.0, 130.0), (-590.0, 230.0), (-530.0, 300.0), (-500.0, 380.0), (-540.0, 470.0), (-500.0, 540.0), (-400.0, 520.0), (-300.0, 520.0), (-220.0, 494.0)],
        // Across country between the roads.
        &[(-492.0, -120.0), (-440.0, -150.0), (-400.0, -120.0), (-360.0, -140.0), (-310.0, -130.0), (-290.0, -160.0), (-232.0, -170.0)],
        &[(-492.0, 70.0), (-450.0, 120.0), (-400.0, 118.0), (-330.0, 124.0), (-300.0, 140.0), (-232.0, 160.0)],
        &[(-360.0, 4.0), (-340.0, 50.0), (-330.0, 90.0), (-330.0, 124.0)],
        // By the river, under the city.
        &[(-156.0, 6.0), (-150.0, 70.0), (-140.0, 140.0), (-104.0, 180.0), (-64.0, 200.0)],
        &[(-156.0, -6.0), (-150.0, -80.0), (-140.0, -160.0), (-120.0, -220.0), (-110.0, -286.0)],
        // Round the lake.
        &[(-90.0, 254.0), (-60.0, 290.0), (-100.0, 330.0), (-96.0, 400.0), (-70.0, 450.0), (-60.0, 476.0)],
    ];
    let tracks: Vec<Vec<Vec2>> = [1.0, -1.0].iter().flat_map(|s| lanes.iter().map(move |line| curve(line, *s, 10))).collect();
    let track_near = Near::along(HALF_EXTENT, &tracks);
    let trench_near = Near::along(HALF_EXTENT, &trenches);
    let mut roads = roads();
    let mut lanes: Vec<Lane> = LANES.iter().chain(&PATHS).map(|(line, width)| lay(line, *width, &sites, &country, &TOWNS)).collect();
    level_junctions(&mut lanes);
    let pieces: Vec<(u16, u16)> = lanes.iter().enumerate().flat_map(|(k, l)| (0..l.line.len() - 1).map(move |n| (k as u16, n as u16))).collect();
    let lane_near = Near::new(HALF_EXTENT, pieces.iter().map(|(k, n)| (lanes[*k as usize].line[*n as usize], lanes[*k as usize].line[*n as usize + 1])).collect());
    roads.extend(lanes.iter().flat_map(|l| l.line.windows(2).step_by(3).map(|w| (w[0], w[1], l.width + 7.0))));
    let mut rng = Rng::new(SEED ^ 0xc4a7);
    let mut craters: Vec<Crater> = Vec::new();
    for _ in 0..12_000 {
        if craters.len() >= 330 {
            break;
        }
        // Most of them along the front, the rest anywhere.
        let p = if craters.len() < 210 {
            let s = if rng.chance(0.5) { 1.0 } else { -1.0 };
            v(s * rng.range(120.0, 330.0), rng.range(-330.0, 330.0))
        } else {
            v(rng.range(-560.0, 560.0), rng.range(-440.0, 520.0))
        };
        let r = rng.range(2.2, 6.4);
        if roads.iter().any(|(a, b, w)| segment(p, *a, *b) < w * 0.5 + r + 1.0)
            || river_distance(p) < 14.0 + r
            || out_to_sea(p) > -30.0
            || TOWNS.iter().any(|t| (p - t.0).abs().max_element() < t.1 + 16.0)
            || sites.iter().any(|s| ((p - s.0).abs() - s.1).max_element() < r + 3.0)
            || trench_near.distance(p) < r + 4.0
            || track_near.distance(p) < r + 1.5
            || craters.iter().any(|c| c.at.distance(p) < c.r + r + 0.5)
        {
            continue;
        }
        craters.push(Crater { at: p, r, depth: r * rng.range(0.26, 0.36) });
    }
    Ground {
        seed: SEED,
        river: Box::new(river_distance),
        gentle: 1.0,
        yard: Box::new(yard),
        base: Box::new(country),
        front: Box::new(|p| smooth((330.0 - p.x.abs()) / 60.0) * smooth((p.x.abs() - 150.0) / 50.0) * smooth((230.0 - p.y.abs()) / 80.0)),
        fields: FIELDS.to_vec(),
        towns: TOWNS.to_vec(),
        lanes,
        lane_near,
        lane_piece: pieces,
        shore: Box::new(coastline),
        stacks: shore::stacks(SEED, &coastline, 54, HALF_EXTENT),
        ..Ground::laid(HALF_EXTENT, sites, trenches, craters, tracks)
    }
}

/// The city's concrete, the harbour's hard standing and the railway's cinders. (The suburb keeps
/// its lawns.)
fn yard(p: Vec2) -> Option<([f32; 3], f32)> {
    let within = |at: Vec2, half: Vec2, soft: f32| smooth(1.0 - ((p - at).abs() - half).max_element() / soft);
    [
        (within(TOWNS[0].0, Vec2::splat(106.0), 12.0), [0.40, 0.40, 0.39]),
        (within(TOWNS[2].0, Vec2::new(104.0, 92.0), 20.0), [0.43, 0.41, 0.37]),
        (within(TOWNS[3].0, Vec2::new(104.0, 60.0), 24.0), [0.37, 0.33, 0.29]),
    ]
    .into_iter()
    .find(|(much, _)| *much > 0.0)
    .map(|(much, color)| (color, much))
}

/// A country road: smoothed, in short pieces, and taking the hills gently.
pub(super) fn lay(line: &[(f32, f32)], width: f32, sites: &[Site], country: &dyn Fn(Vec2) -> f32, towns: &[(Vec2, f32, f32)]) -> Lane {
    let rough = curve(line, 1.0, 24);
    let mut out = vec![rough[0]];
    for p in &rough[1..rough.len() - 1] {
        if p.distance(*out.last().expect("it has a first")) > 1.9 {
            out.push(*p);
        }
    }
    let end = *rough.last().expect("it has a last");
    if out.len() > 1 && end.distance(*out.last().expect("just so")) < 1.0 {
        out.pop();
    }
    out.push(end);
    let natural = |p: Vec2| {
        let mut h = country(p);
        for Site(c, half, level, margin) in sites {
            let d = ((p - *c).abs() - *half).max(Vec2::ZERO).length();
            if d < *margin {
                h = mix(*level, h, smooth(d / margin));
            }
        }
        // Into the towns at their own level.
        for (at, reach, _) in towns {
            let d = (p - *at).abs().max_element() - reach;
            h = mix(1.2, h, smooth(d / SKIRTS));
        }
        h
    };
    let raw: Vec<f32> = out.iter().map(|p| natural(*p)).collect();
    let n = raw.len() as isize;
    const EACH_WAY: isize = 9;
    let mut level: Vec<f32> = (0..n)
        .map(|i| {
            // (Less at the ends, which have to meet whatever is there.)
            let reach = EACH_WAY.min(i).min(n - 1 - i);
            (i - reach..=i + reach).map(|k| raw[k as usize]).sum::<f32>() / (2 * reach + 1) as f32
        })
        .collect();
    for l in &mut level {
        *l = l.max(1.0);
    }
    Lane { line: out, level, width }
}

/// Roads that meet or cross do so at one height, each easing up or down to it.
pub(super) fn level_junctions(lanes: &mut [Lane]) {
    const EASE: f32 = 26.0;
    for _ in 0..4 {
        let shifts: Vec<Vec<f32>> = (0..lanes.len())
            .map(|k| {
                let lane = &lanes[k];
                let meets: Vec<(usize, f32)> = (0..lane.line.len())
                    .filter_map(|i| {
                        let p = lane.line[i];
                        let others = lanes.iter().enumerate().filter(|(j, _)| *j != k).flat_map(|(_, l)| l.line.iter().zip(&l.level));
                        let (far, level) = others.map(|(q, y)| (q.distance(p), *y)).min_by(|a, b| a.0.total_cmp(&b.0))?;
                        (far < 2.5).then(|| (i, (level - lane.level[i]) * 0.5))
                    })
                    .collect();
                (0..lane.line.len())
                    .map(|i| {
                        let near = meets.iter().min_by_key(|(m, _)| m.abs_diff(i));
                        near.map_or(0.0, |(m, by)| by * (1.0 - m.abs_diff(i) as f32 / EASE).max(0.0))
                    })
                    .collect()
            })
            .collect();
        for (lane, shift) in lanes.iter_mut().zip(shifts) {
            lane.level.iter_mut().zip(shift).for_each(|(l, s)| *l += s);
        }
    }
}

impl World {
    /// Lays the surface of the winding roads on the ground cut for them.
    pub(super) fn pave_lanes(&mut self) {
        for (k, lane) in land(self.recipe.layout).lanes.iter().enumerate() {
            let paint = if lane.width >= 6.0 { Paint::Slate } else { theatre::design(self.recipe.layout).map_or(Paint::Sand, |d| d.look.track) };
            // (Each a hair higher than the last, where they meet.)
            let lift = 0.034 + (k % 8) as f32 * 0.0025;
            let n = lane.line.len();
            let across: Vec<Vec2> = (0..n)
                .map(|i| {
                    let d = (lane.line[(i + 1).min(n - 1)] - lane.line[i.saturating_sub(1)]).normalize_or(Vec2::X);
                    Vec2::new(-d.y, d.x)
                })
                .collect();
            const STRIPS: usize = 6;
            let at = |w: &World, i: usize, u: f32, lift: f32| {
                let p = lane.line[i] + across[i] * u;
                Vec3::new(p.x, w.height(p.x, p.y) + lift, p.y)
            };
            let quad = |w: &mut World, i: usize, u0: f32, u1: f32, lift: f32, paint: Paint| {
                let (a, b, c, d) = (at(w, i, u0, lift), at(w, i, u1, lift), at(w, i + 1, u0, lift), at(w, i + 1, u1, lift));
                for t in [[a, b, c], [b, d, c]] {
                    let up = (t[1] - t[0]).cross(t[2] - t[0]).y > 0.0;
                    w.paving.push((paint, if up { t } else { [t[0], t[2], t[1]] }));
                }
            };
            for i in 0..n - 1 {
                for s in 0..STRIPS {
                    let u = |s: usize| (s as f32 / STRIPS as f32 - 0.5) * lane.width;
                    quad(self, i, u(s), u(s + 1), lift, paint);
                }
                if lane.width >= 6.0 {
                    // Worn edges, and a broken line down the middle of the big ones.
                    for e in [-1.0, 1.0f32] {
                        let (a, b) = (e * (lane.width * 0.5 - 0.28), e * (lane.width * 0.5 - 0.16));
                        quad(self, i, a.min(b), a.max(b), lift + 0.012, Paint::Bone);
                    }
                    if lane.width >= 7.0 && i % 4 < 2 {
                        quad(self, i, -0.09, 0.09, lift + 0.012, Paint::Bone);
                    }
                }
            }
        }
    }

    /// Builds the towns, and shapes the country's ground to meet theirs.
    pub(in crate::worldgen) fn settle_towns(&mut self) -> Vec<(World, Vec2, f32)> {
        let biome = self.recipe.biome;
        let preset = |layout| WorldRecipe::preset(layout, biome, Weather::Clear);
        // (A suburb with houses either side of the middle, and a city with towers round it.)
        let recipes = [WorldRecipe { seed: 11, ..WorldRecipe::metropolis(11, Weather::Clear) }, WorldRecipe::themed(4, Biome::IronShoals, Theme::Suburbs), preset(Layout::ShipyardLarge), preset(Layout::TrainStationLarge)];
        let mut towns: Vec<World> = std::thread::scope(|scope| {
            let builders: Vec<_> = recipes.map(|r| scope.spawn(move || World::generate(r))).into_iter().collect();
            builders.into_iter().map(|b| b.join().expect("a town builder")).collect()
        });
        // (Tanks come through these.)
        towns.iter_mut().for_each(World::fell_yards);
        // Ladders up the quay, for whoever ends up in the water.
        for x in [-52.0, 12.0, 66.0] {
            let top = towns[2].height(0.0, 0.0);
            towns[2].ladder_up(Vec2::new(x, -9.0), Vec2::NEG_Y, top);
        }
        let (cell, half, side) = (self.recipe.cell, self.recipe.half_extent, self.side);
        for (town, (at, reach, own)) in towns.iter().zip(TOWNS) {
            let square = |v: f32| ((v + half) / cell).clamp(0.0, side as f32 - 1.0) as usize;
            for iz in square(at.y - reach - SKIRTS)..=square(at.y + reach + SKIRTS) {
                for ix in square(at.x - reach - SKIRTS)..=square(at.x + reach + SKIRTS) {
                    let p = Vec2::new(ix as f32 * cell - half, iz as f32 * cell - half) - at;
                    let d = p.abs().max_element() - reach - 1.0;
                    if d < SKIRTS {
                        let q = p.clamp(Vec2::splat(-own), Vec2::splat(own));
                        // (Its edge wanders, so the country does not begin along a straight line.)
                        let d = d + 12.0 * noise::fbm(SEED ^ 8, (p.x + at.x) * 0.03, (p.y + at.y) * 0.03, 2) * (d / 12.0).clamp(0.0, 1.0);
                        let h = &mut self.heights[iz * side + ix];
                        // (Nowhere in the water is too deep to wade out of.)
                        *h = mix(town.height(q.x, q.y).max(-0.95), *h, smooth(d / SKIRTS));
                    }
                }
            }
        }
        let g = ground();
        self.simplify(1.0, |p| {
            if TOWNS.iter().any(|t| (p - t.0).abs().max_element() < t.1 + 8.0) || g.in_field(p) {
                return 1;
            }
            if coastline(p) < -30.0 {
                return 8;
            }
            let dug = g.trench(p) < 9.0 || g.track(p) < 5.0 || g.craters(p).any(|c| c.at.distance(p) < c.r * 1.5 + 3.0) || river_bank(p) || g.lane(p).is_some_and(|(d, _, w)| d < w * 0.5 + 9.0) || g.sites.iter().any(|s| ((p - s.0).abs() - s.1).max_element() < 4.0);
            if dug { 1 } else { 2 }
        });
        towns.into_iter().zip(TOWNS).map(|(town, (at, reach, _))| (town, at, reach)).collect()
    }

    /// Builds one of Iron Valley's set pieces with its `from` at `to`.
    pub(super) fn piece(&mut self, rng: &mut Rng, from: Vec2, to: Vec2, build: impl FnOnce(&mut World, &mut Rng)) {
        // (Whole cells, so the ground under it is exactly this ground.)
        let by = ((to - from) / self.recipe.cell).round() * self.recipe.cell;
        let mut plot = self.plot(Layout::Battlefield, by, super::PLOT);
        build(&mut plot, &mut rng.fork());
        plot.roads.clear();
        self.annex(plot, by, f32::INFINITY);
    }

    pub(in crate::worldgen) fn broken_coast(&mut self, rng: &mut Rng) {
        for (a, b, w) in roads() {
            self.road(a, b, w, Paint::Slate, w >= 7.0);
        }
        self.pave_lanes();
        for lane in &ground().lanes {
            self.roads.extend(lane.line.windows(2).map(|w| (w[0], w[1], lane.width)));
        }
        self.war = Some(Box::new(WarLayout { points: POINTS.to_vec(), pads: Vec::new(), bridges: Vec::new() }));
        self.areas.extend(POINTS.map(|(_, p)| Area { lo: p - Vec2::splat(6.0), hi: p + Vec2::splat(6.0), kind: AreaKind::Plaza }));
        let v = Vec2::new;
        for s in SIDES {
            for (a, b, w) in BRIDGES {
                self.war_bridge(mirror(a, s), mirror(b, s), w);
            }
            self.piece(rng, v(-super::BASE_X * s, 0.0), v(-BASE_X * s, 0.0), |w, rng| {
                w.headquarters(rng, s);
                w.airfield(rng, s);
            });
            self.war_park(s, BASE_X);
            self.runway(s, RUNWAY_X);
        }
        self.spawn = self.team_spawns[0][8];
        self.piece(rng, v(-150.0, -110.0), v(-360.0, -290.0), |w, rng| {
            w.war_farm(rng);
            w.farm_fields(rng);
        });
        self.piece(rng, v(90.0, -110.0), v(360.0, 250.0), |w, rng| w.war_factory(rng));
        self.piece(rng, v(150.0, 110.0), v(0.0, 583.0), |w, rng| w.radio_station(rng));
        self.piece(rng, v(0.0, 0.0), v(0.0, 250.0), |w, rng| w.old_fort(rng));
        self.piece(rng, v(60.0, -210.0), v(-300.0, 545.0), |w, rng| w.crash_site(rng));
        self.piece(rng, v(-60.0, 210.0), v(300.0, 545.0), |w, rng| w.abbey(rng));
        self.coast_trenches(rng);
        self.fuel_depot(rng, v(296.0, -62.0));
        self.lighthouse(v(-318.0, -462.0));
        self.lighthouse(v(318.0, -462.0));
        for (x, z) in [(-566.0, -330.0), (-548.0, -372.0), (-596.0, -380.0), (-562.0, 322.0), (-590.0, 350.0), (-540.0, 356.0)] {
            for s in SIDES {
                self.wind_turbine(rng, v(x * s, z));
            }
        }
        for s in SIDES {
            self.gun_pit(v(s * -420.0, 36.0));
            self.watchtower(rng, v(s * -246.0, -205.0), 3);
            self.watchtower(rng, v(s * -520.0, 505.0), 4);
            self.watchtower(rng, v(s * -110.0, -330.0), 3);
            self.pillbox(v(s * -252.0, -168.0), if s > 0.0 { 2 } else { 1 });
            self.pillbox(v(s * -254.0, 142.0), if s > 0.0 { 2 } else { 1 });
            self.pillbox(v(s * -40.0, 506.0), 3);
            for z in [-34.0, 34.0] {
                self.dugout(v(s * -308.0, z), s);
            }
            // A hamlet that got in the way, at each crossroads.
            for (x, z, hx, hz, h) in [(-244.0, 17.0, 5.0, 4.4, 5.2), (-258.0, 25.0, 4.6, 4.2, 4.0), (-534.0, -266.0, 5.2, 4.4, 5.6), (-547.0, -256.0, 4.4, 4.0, 3.6)] {
                self.ruin(rng, v(s * x, z), v(hx, hz), h, if h > 5.0 { Paint::Brick } else { Paint::Bone });
            }
            self.house(rng, v(s * -538.0, -276.5), v(5.4, 4.8), 2, 0);
            self.barricade(rng, v(s * -236.0, 8.0), true);
            self.power_line(&[v(s * -590.0, 14.0), v(s * -545.0, 14.0), v(s * -500.0, 14.0), v(s * -455.0, 14.0), v(s * -400.0, 14.0), v(s * -345.0, 14.0), v(s * -290.0, 12.0), v(s * -236.0, -12.0), v(s * -140.0, -76.0)]);
        }
        self.coast_no_mans_land(rng);
        self.dress_shore(rng);
        self.coast_green(rng);
    }

    fn coast_trenches(&mut self, rng: &mut Rng) {
        let half = ground().trenches.len() / 2;
        for s in SIDES {
            let lines: Vec<_> = ground().trenches.iter().skip(if s > 0.0 { 0 } else { half }).take(half).cloned().collect();
            self.dress_trenches(rng, &lines, s, |k| (!matches!(k, 2 | 3), matches!(k, 0 | 1 | 4)));
        }
    }

    /// The other side of headquarters from the airfield: a second tank, another jeep and a
    /// second jet and gunship, between blast walls.
    pub(super) fn war_park(&mut self, s: f32, base_x: f32) {
        let team = if s > 0.0 { 0 } else { 1 };
        let p = |x: f32, z: f32| Vec2::new(-(base_x + x), z) * s;
        let c = p(-1.0, -AIR_Z);
        self.areas.push(Area { lo: c - Vec2::new(23.0, 27.0), hi: c + Vec2::new(23.0, 27.0), kind: AreaKind::Base });
        self.ground_paint(c.x - 21.0, c.x + 21.0, c.y - 25.0, c.y + 25.0, Paint::Slate);
        let yaw = if s > 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
        for (kind, x, z, half) in [
            (VehicleKind::Tank, -10.0, -56.0, 4.2),
            (VehicleKind::Jeep, -10.0, -66.0, 3.4),
            (VehicleKind::Carrier, -10.0, -76.0, 4.2),
            (VehicleKind::Gunship, -8.0, -91.0, 6.6),
            (VehicleKind::Jet, 10.0, -58.0, 6.6),
        ] {
            let q = p(x, z);
            self.war.as_mut().expect("the battlefield has one").pads.push(VehiclePad { kind, at: q, yaw, team, post: None });
            self.ground_paint(q.x - half, q.x + half, q.y - half, q.y + half, Paint::Concrete);
            let y = self.height(q.x, q.y) + 0.035;
            for (a, b) in [((-1.0, -1.0), (1.0, -1.0)), ((-1.0, 1.0), (1.0, 1.0)), ((-1.0, -1.0), (-1.0, 1.0)), ((1.0, -1.0), (1.0, 1.0f32))] {
                let e = half - 0.5;
                let (a, b) = (Vec2::new(a.0, a.1) * e - 0.1, Vec2::new(b.0, b.1) * e + 0.1);
                self.trim(Vec3::new(q.x + a.x, y - 0.01 - if a.y == b.y - 0.2 { 0.002 } else { 0.0 }, q.y + a.y), Vec3::new(q.x + b.x, y, q.y + b.y), Paint::Mustard);
            }
        }
        // Blast walls between the bays.
        for z in [-61.0, -71.0, -81.5] {
            self.sandbag_wall(p(-14.0, z), p(-4.0, z));
        }
        for (x, z) in [(16.0, -80.0), (14.0, -92.0), (-20.0, -98.0)] {
            self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(p(x, z)), turned: false, yaw: 0.0 });
        }
        self.army_tent(p(12.0, -86.0), Paint::Olive);
        self.floodlight(p(-22.0, -50.0), 7.0);
        self.floodlight(p(20.0, -99.0), 7.0);
    }

    /// Paint and lamps on the runway, and two hangars at the end of it.
    pub(super) fn runway(&mut self, s: f32, runway_x: f32) {
        let x = -runway_x * s;
        let stripe = |w: &mut World, x0: f32, x1: f32, z0: f32, z1: f32| {
            let y = w.height((x0 + x1) * 0.5, (z0 + z1) * 0.5) + 0.06;
            w.trim(Vec3::new(x0, y - 0.015, z0), Vec3::new(x1, y, z1), Paint::Cream);
        };
        for k in -14..=14 {
            stripe(self, x - 0.22, x + 0.22, k as f32 * 12.0 - 2.6, k as f32 * 12.0 + 2.6);
        }
        for end in [-1.0, 1.0f32] {
            for k in 0..6 {
                let o = (k as f32 - 2.5) * 2.1;
                stripe(self, x + o - 0.55, x + o + 0.55, end * 182.0 - 4.0, end * 182.0 + 4.0);
            }
        }
        for k in -9i32..=9 {
            for side in [-1.0, 1.0f32] {
                let at = self.at(Vec2::new(x + side * 8.4, k as f32 * 20.0));
                self.trim_at(at + Vec3::Y * 0.14, Vec3::new(0.05, 0.14, 0.05), Paint::Dark);
                self.trim_at(at + Vec3::Y * 0.32, Vec3::splat(0.07), if k.abs() == 9 { Paint::Red } else { Paint::Aether });
            }
        }
    }

    /// Round tanks of fuel behind an earth bank, pipes between them.
    pub(super) fn fuel_depot(&mut self, rng: &mut Rng, c: Vec2) {
        self.ground_worn(c, Vec2::new(25.0, 18.0), Paint::Concrete);
        for (i, (x, z)) in [(-14.0, -7.0), (0.0, -7.0), (14.0, -7.0), (-14.0, 8.0), (0.0, 8.0)].into_iter().enumerate() {
            let p = c + Vec2::new(x, z);
            let g = self.lowest(p, Vec2::splat(5.0)) - 0.2;
            let (r, h) = (4.6, 6.4 + (i % 3) as f32 * 1.2);
            self.round_core(p, r, g, g + h, Paint::Bone);
            self.lathe(p, &[(r + 0.05, g), (r + 0.05, g + h), (r * 0.5, g + h + 0.8), (0.0, g + h + 1.0)], if i % 2 == 0 { Paint::Bone } else { Paint::Steel }, 22);
            self.hoops(p, r + 0.05, g + 1.6, g + h - 0.4, 1.8, Paint::Iron);
        }
        let y = self.height(c.x, c.y) + 0.7;
        for z in [-1.2, -0.7, 1.4] {
            self.trim_bar(Vec3::new(c.x - 19.0, y, c.y + z), Vec3::new(c.x + 19.0, y, c.y + z), 0.26, Paint::Rust);
        }
        for i in 0..9 {
            let p = c + Vec2::new(14.0 + rng.range(-3.0, 3.0), 8.0 + rng.range(-3.0, 3.0));
            if !self.occupied(p, 0.5) && self.clutter.iter().all(|c| Vec2::new(c.pos.x, c.pos.z).distance(p) > 0.75) {
                self.clutter.push(Clutter { kind: ClutterKind::Barrel, pos: self.at(p), turned: i % 2 == 0, yaw: 0.0 });
            }
        }
        for (a, b) in [((-25.0, -18.0), (-6.0, -18.0)), ((6.0, -18.0), (25.0, -18.0)), ((-25.0, 18.0), (-6.0, 18.0)), ((6.0, 18.0), (25.0, 18.0))] {
            self.sandbag_wall(c + Vec2::new(a.0, a.1), c + Vec2::new(b.0, b.1));
        }
        self.floodlight(c + Vec2::new(-24.0, 0.0), 8.0);
        self.floodlight(c + Vec2::new(24.0, 0.0), 8.0);
    }

    /// A lighthouse on its headland.
    pub(super) fn lighthouse(&mut self, c: Vec2) {
        let g = self.lowest(c, Vec2::splat(3.0)) - 0.3;
        self.round_core(c, 2.5, g, g + 22.0, Paint::Bone);
        let r = |t: f32| 2.9 - 1.0 * t;
        for i in 0..6 {
            let (a, b) = (i as f32 / 6.0, (i + 1) as f32 / 6.0);
            self.lathe(c, &[(r(a), g + a * 21.0), (r(b), g + b * 21.0)], if i % 2 == 0 { Paint::White } else { Paint::Coral }, 20);
        }
        self.lathe(c, &[(2.9, g + 21.0), (2.9, g + 21.35)], Paint::Iron, 20);
        self.lathe(c, &[(1.3, g + 21.35), (1.3, g + 23.6)], Paint::Spark, 12);
        self.lathe(c, &[(1.8, g + 23.6), (0.0, g + 25.2)], Paint::Coral, 14);
        for i in 0..10 {
            let a = i as f32 * TAU / 10.0;
            let p = Vec3::new(c.x + a.cos() * 2.75, g + 21.35, c.y + a.sin() * 2.75);
            self.trim_rod(p, p + Vec3::Y * 1.0, 0.03, Paint::Iron);
        }
        self.lights.push(MapLight { at: Vec3::new(c.x, g + 22.5, c.y), paint: Paint::Spark, intensity: 400_000.0, range: 40.0, dusk: true, ..Default::default() });
    }

    /// A wind turbine: they stand on the ridges and can be seen from anywhere.
    pub(super) fn wind_turbine(&mut self, rng: &mut Rng, c: Vec2) {
        let g = self.lowest(c, Vec2::splat(1.5)) - 0.3;
        let top = g + 34.0;
        self.round_core(c, 1.1, g, g + 6.0, Paint::White);
        self.lathe(c, &[(1.3, g), (0.7, top)], Paint::White, 14);
        let hub = Vec3::new(c.x, top + 0.4, c.y);
        // All facing the wind off the sea, more or less.
        let turn = Quat::from_rotation_y(rng.range(-0.2, 0.2));
        self.trim_part(Shape::Cube, Paint::White, hub + turn * Vec3::Z * 0.8, Vec3::new(1.5, 1.6, 4.2), turn);
        self.trim_part(Shape::Cylinder, Paint::Steel, hub - turn * Vec3::Z * 1.6, Vec3::new(1.3, 1.0, 1.3), turn * Quat::from_rotation_x(FRAC_PI_2));
        let start = rng.range(0.0, TAU);
        for k in 0..3 {
            let spin = turn * Quat::from_rotation_z(start + k as f32 * TAU / 3.0);
            let at = hub - turn * Vec3::Z * 1.7;
            for (from, to, wide) in [(0.4, 5.0, 1.0), (5.0, 11.0, 0.75), (11.0, 16.5, 0.45)] {
                self.trim_part(Shape::Cube, Paint::White, at + spin * Vec3::Y * (from + to) * 0.5, Vec3::new(wide, to - from + 0.02, 0.16), spin);
            }
        }
        self.trim_at(hub + Vec3::Y * 0.95, Vec3::splat(0.14), Paint::Red);
    }

    /// Steel pylons carrying a power line from each of `at` to the next.
    pub(super) fn power_line(&mut self, at: &[Vec2]) {
        const TALL: f32 = 17.0;
        // Beside the roads, not in them.
        let g = land(self.recipe.layout);
        let clear = |p: Vec2| g.lane(p).is_none_or(|(d, _, w)| d > w * 0.5 + 4.0) && g.trench(p) > 5.0 && !self.occupied(p, 2.6);
        let at: Vec<Vec2> = at.iter().map(|c| (0..60).map(|k| *c + Vec2::from_angle(k as f32 * 2.4) * k as f32 * 0.5).find(|p| clear(*p)).unwrap_or(*c)).collect();
        let mut last: Option<(Vec3, Vec3)> = None;
        for (i, c) in at.iter().enumerate() {
            let dir = (at[(i + 1).min(at.len() - 1)] - at[i.saturating_sub(1)]).normalize();
            let side = Vec3::new(-dir.y, 0.0, dir.x);
            let g = self.at(*c);
            let foot = |k: usize| Vec2::new([-1.0, 1.0, 1.0, -1.0][k], [-1.0, -1.0, 1.0, 1.0][k]);
            let leg = |k: usize, y: f32| {
                let r = mix(1.7, 0.35, (y / TALL).min(1.0));
                g + Vec3::new(foot(k).x * r, y, foot(k).y * r)
            };
            for k in 0..4 {
                let q = *c + foot(k) * 1.7;
                let y = self.height(q.x, q.y);
                self.solid(Aabb::span(Vec3::new(q.x - 0.3, y - 0.4, q.y - 0.3), Vec3::new(q.x + 0.3, g.y.max(y) + 0.5, q.y + 0.3)), Paint::Concrete);
                self.trim_bar(leg(k, 0.0), leg(k, TALL), 0.16, Paint::Steel);
                for n in 0..5 {
                    let (a, b) = (n as f32 * 3.4, (n + 1) as f32 * 3.4);
                    self.trim_bar(leg(k, a), leg((k + 1) % 4, b), 0.07, Paint::Metal);
                    self.trim_bar(leg((k + 1) % 4, a), leg(k, b), 0.07, Paint::Metal);
                }
            }
            for (y, w) in [(12.2, 3.6), (15.6, 2.8)] {
                self.trim_bar(g + Vec3::Y * y - side * w, g + Vec3::Y * y + side * w, 0.18, Paint::Steel);
                for q in [-1.0, 1.0f32] {
                    let hang = g + Vec3::Y * y + side * w * q;
                    self.trim_rod(hang, hang - Vec3::Y * 0.9, 0.08, Paint::Teal);
                    if let Some((was, past)) = last {
                        let from = was + Vec3::Y * (y - 0.9) + past * w * q;
                        let to = hang - Vec3::Y * 0.9;
                        let sag = |t: f32| from.lerp(to, t) - Vec3::Y * 9.0 * t * (1.0 - t) * (from.distance(to) / 50.0);
                        for n in 0..4 {
                            self.trim_rod(sag(n as f32 / 4.0), sag((n + 1) as f32 / 4.0), 0.03, Paint::Dark);
                        }
                    }
                }
            }
            last = Some((g, side));
        }
    }

    /// Wrecks, traps, shattered trees and rocks.
    fn coast_no_mans_land(&mut self, rng: &mut Rng) {
        for s in SIDES {
            for (x, z, yaw, burning) in [
                (-246.0, 36.0, 1.1, true), (-242.0, -60.0, -0.7, false), (-212.0, 52.0, 2.3, true), (-238.0, -118.0, 0.4, false), (-250.0, 176.0, 1.9, false),
                (-148.0, -98.0, -1.4, true), (-146.0, 96.0, 0.6, false), (-90.0, -276.0, 1.3, false), (-52.0, -302.0, -0.5, true), (-318.0, -276.0, 0.9, false),
                (-440.0, 18.0, 1.6, false), (-330.0, 20.0, 1.2, true), (-178.0, 276.0, 2.0, false), (-100.0, 494.0, 1.7, false), (-478.0, -330.0, 0.3, false),
            ] {
                let p = Vec2::new(x * s, z);
                if !self.near_road(p, 1.6) && !self.occupied(p, 2.5) {
                    self.dead_tank(p, yaw * s, burning);
                }
            }
            for i in 0..26 {
                let p = Vec2::new(-246.0 + (i % 2) as f32 * 3.0, -150.0 + i as f32 * 11.0);
                let p = mirror(p, s);
                if !self.near_road(p, 1.0) && !self.occupied(p, 1.0) {
                    self.hedgehog(p, i as f32);
                }
            }
            // Beach obstacles, against anyone coming in from the sea.
            for i in 0..34 {
                let x = -124.0 - i as f32 * 13.0;
                let z = (0..80).map(|k| -520.0 + k as f32).find(|z| self.height(x * s, *z) > self.water + 0.15).unwrap_or(-480.0);
                let p = Vec2::new(x * s, z + (i % 3) as f32 * 2.4);
                if river_distance(p) > 12.0 && !self.occupied(p, 1.0) {
                    self.hedgehog(p, i as f32 * 1.7);
                }
            }
        }
        let mut placed = 0;
        for _ in 0..2600 {
            if placed >= 170 {
                break;
            }
            let s = if rng.chance(0.5) { 1.0 } else { -1.0 };
            let p = Vec2::new(s * rng.range(125.0, 335.0), rng.range(-260.0, 230.0));
            if self.clear_ground(p, 1.6) {
                self.dead_tree(rng, p);
                placed += 1;
            }
        }
        let mut placed = 0;
        for _ in 0..2400 {
            if placed >= 130 {
                break;
            }
            let p = Vec2::new(rng.range(-690.0, 690.0), rng.range(-476.0, 690.0));
            if self.clear_ground(p, 4.0) {
                let size = rng.range(1.5, 4.2);
                self.outcrop(rng, p, size);
                placed += 1;
            }
        }
    }

    /// Forests on the hills, copses, hedgerows, scrub, flowers and grass.
    fn coast_green(&mut self, rng: &mut Rng) {
        let g = ground();
        let base = |p: Vec2| p.x.abs() > BASE_X - 36.0 && p.y.abs() < 110.0 || (p.x.abs() - RUNWAY_X).abs() < 15.0 && p.y.abs() < 204.0;
        // Thick on the high ground, thin in the open, none where the armies met.
        let wood = |w: &World, p: Vec2| {
            let high = smooth((w.height(p.x, p.y) - 7.0) / 12.0) * 0.5;
            noise::fbm(SEED ^ 0x77, p.x * 0.011, p.y * 0.011, 3) + high - (g.front)(p) * 0.6 - 0.04
        };
        // (Trees stand apart: looked for in squares of this.)
        const APART: f32 = 3.8;
        let mut stand = std::collections::HashMap::<(i32, i32), Vec2>::new();
        let mut trees = 0;
        for _ in 0..24_000 {
            if trees >= 1900 {
                break;
            }
            let p = Vec2::new(rng.range(-790.0, 790.0), rng.range(-640.0, 780.0));
            let key = ((p.x / APART).floor() as i32, (p.y / APART).floor() as i32);
            let crowded = (-1..=1).any(|z| (-1..=1).any(|x| stand.get(&(key.0 + x, key.1 + z)).is_some_and(|t| t.distance(p) < APART)));
            if crowded || wood(self, p) < 0.10 || out_to_sea(p) > -12.0 || g.in_field(p) || base(p) || !self.clear_ground(p, 2.2) {
                continue;
            }
            stand.insert(key, p);
            trees += 1;
            let high = self.height(p.x, p.y) > 12.0;
            if (high || trees % 3 == 0) && self.pine(p, rng.range(7.5, 13.0)) {
                continue;
            }
            self.props.push(Prop { kind: PropKind::Tree, pos: self.at(p), yaw: rng.range(0.0, TAU), scale: rng.range(3.8, 6.4) });
        }
        for s in SIDES {
            for (a, b) in [
                ((-486.0, -8.0), (-370.0, -8.0)), ((-350.0, 8.0), (-304.0, 8.0)), ((-497.0, -240.0), (-497.0, -20.0)), ((-487.0, 20.0), (-487.0, 110.0)), ((-366.0, -190.0), (-366.0, -20.0)),
                ((-222.0, -270.0), (-222.0, -170.0)), ((-497.0, 270.0), (-497.0, 460.0)), ((-470.0, 474.0), (-380.0, 474.0)), ((-350.0, 486.0), (-240.0, 486.0)), ((-6.0, -280.0), (-6.0, -140.0)),
            ] {
                let from = self.props.len();
                self.hedge(mirror(Vec2::new(a.0, a.1), s), mirror(Vec2::new(b.0, b.1), s), rng);
                let row = self.props.split_off(from);
                self.props.extend(row.into_iter().filter(|h| !self.near_road(Vec2::new(h.pos.x, h.pos.z), 1.0) && g.track(Vec2::new(h.pos.x, h.pos.z)) > 2.4 && g.trench(Vec2::new(h.pos.x, h.pos.z)) > 3.0).collect::<Vec<_>>());
            }
        }
        let mut bushes = 0;
        for _ in 0..9000 {
            if bushes >= 700 {
                break;
            }
            let p = Vec2::new(rng.range(-694.0, 694.0), rng.range(-480.0, 694.0));
            if (wood(self, p) < 0.02 && !rng.chance(0.18)) || out_to_sea(p) > -10.0 || g.in_field(p) || base(p) || !self.clear_ground(p, 0.9) {
                continue;
            }
            self.props.push(Prop { kind: PropKind::Bush, pos: self.at(p), yaw: rng.range(0.0, TAU), scale: rng.range(0.8, 1.5) });
            bushes += 1;
        }
        let mut wild = self.detail_rng(Vec2::new(3.0, 7.0), 0xf10);
        for _ in 0..2600 {
            let p = Vec2::new(wild.range(-680.0, 680.0), wild.range(-470.0, 680.0));
            if g.mud(p) < 0.2 && !g.in_field(p) && !base(p) && self.clear_ground(p, 0.4) {
                self.flowers(p, &mut wild);
            }
        }
        for i in 0..110_000 {
            let p = if i % 9 == 0 {
                // Reeds along the rivers and round the lake.
                let river = &rivers()[rng.below(2)];
                let k = rng.below(river.len() + 7);
                let at = if k + 1 < river.len() { river[k].lerp(river[k + 1], rng.unit()) } else { LAKE.0 + Vec2::from_angle(rng.range(0.0, TAU)) * (LAKE.1 - 2.0) };
                at + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(7.0, 16.0)
            } else {
                Vec2::new(rng.range(-760.0, 760.0), rng.range(-620.0, 750.0))
            };
            let h = self.height(p.x, p.y);
            if h < self.water + 0.25 || out_to_sea(p) > -16.0 || coastline(p) < 12.0 || in_town(p) || g.mud(p) > 0.35 || g.track(p) < 1.8 || g.in_field(p) || self.near_road(p, 0.0) || self.in_area(p, 0.0) {
                continue;
            }
            self.grass.push(Vec3::new(p.x, h, p.y));
        }
    }
}

fn in_town(p: Vec2) -> bool {
    TOWNS.iter().any(|t| (p - t.0).abs().max_element() < t.1)
}

/// Between a river and the top of its bank.
fn river_bank(p: Vec2) -> bool {
    river_distance(p) < 17.0
}
