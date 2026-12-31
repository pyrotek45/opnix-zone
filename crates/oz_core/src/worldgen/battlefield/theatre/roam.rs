//! The maps an extraction squad roams: half as wide again as the small wild ones, each with
//! three landing pads that the ways lead to. A drowned holiday, a city the forest has taken back,
//! and a crater where the mushrooms are taller than houses.

use super::{maps::*, small::{NOWHERE_OPEN, frayed, lumps, path, track}, wild::Sight, *};

pub(super) static ALL: [(Layout, &Design); 3] = [(Layout::LostResort, &LOST_RESORT), (Layout::Greenfall, &GREENFALL), (Layout::GlowcapDeep, &GLOWCAP_DEEP)];

/// A map for a squad with a long way to go: a walk of three minutes from end to end.
static ROAM: Scale = Scale {
    half_extent: 225.0,
    arena: 176.0,
    cell: 1.5,
    battle: false,
    survey: 5.0,
    grade: 0.34,
    easy: 0.2,
    even: 4,
    road_shore: (7.0, 6.0),
    house_shore: (11.0, 10.0),
    bridge: 3.0,
    run_up: 3.0,
    same: 14.0,
    apart: 19.0,
    sights: 31.0,
};

// ---------------------------------------------------------------------------------------------
// Lost Resort: two green isles with a lagoon between them, joined by a bar of sand and a bridge.
// Villas and a light on the one, a hotel and a fairground still lit on the other.
// ---------------------------------------------------------------------------------------------

const RESORT_SEED: u64 = 0x105_7e50;
const RESORT_LAND: [(f32, f32, f32); 14] = [
    (-138.0, 26.0, 44.0), (-112.0, -28.0, 54.0), (-88.0, 52.0, 42.0), (-74.0, -76.0, 38.0),
    (58.0, -66.0, 50.0), (110.0, -24.0, 58.0), (128.0, 50.0, 48.0), (80.0, 74.0, 42.0), (134.0, -76.0, 40.0),
    (-46.0, 68.0, 20.0), (-18.0, 78.0, 17.0), (10.0, 86.0, 24.0), (40.0, 82.0, 20.0), (-6.0, -8.0, 21.0),
];

static LOST_RESORT: Design = Design {
    seed: RESORT_SEED,
    scale: &ROAM,
    biome: Biome::IronShoals,
    look: Look { floor: Floor::Jungle, stone: Paint::Cobble, wall: Paint::Cream, track: Paint::Sandstone, leaves: &[[Paint::LeafLight, Paint::Leaf], [Paint::Coral, Paint::Moss], [Paint::LeafLight, Paint::Moss], [Paint::Blossom, Paint::Leaf]], noon: 4300.0, air: [0.96, 0.78, 0.66] },
    palette: Palette {
        turf: [rgb(112, 164, 78), rgb(86, 142, 66)],
        mud: rgb(144, 116, 78),
        track: rgb(224, 196, 152),
        bank: rgb(166, 152, 104),
        rock: rgb(134, 122, 112),
        bluff: rgb(168, 146, 126),
        sand: [rgb(250, 226, 178), rgb(236, 206, 156)],
        shingle: rgb(198, 180, 152),
    },
    places: &[
        place("drop", "", Kind::Camp(0), (-148.0, 30.0), -FRAC_PI_2 - 0.2),
        // (In the order the helicopters come.)
        place("pad1", "SANDBAR PAD", Kind::Pad, (12.0, 88.0), 0.3),
        place("pad2", "HEADLAND PAD", Kind::Pad, (140.0, -80.0), 0.6),
        place("pad3", "POINT PAD", Kind::Pad, (146.0, 58.0), 1.2),
        place("hotel", "GRAND HOTEL", Kind::Hotel, (92.0, 44.0), 1.15),
        place("fair", "FAIRGROUND", Kind::Fair, (68.0, -62.0), 2.5),
        place("quay", "MARINA", Kind::Quay, (-62.0, -14.0), -FRAC_PI_2 + 0.1),
        place("light", "THE LIGHT", Kind::KeepersHouse, (-84.0, -78.0), 2.8),
        place("villas", "VILLAS", Kind::Square, (-94.0, 44.0), 0.3),
        place("bar", "", Kind::Colonnade, (-6.0, -8.0), 0.4),
        place("huts", "", Kind::Stilts, (118.0, -14.0), 1.0),
    ],
    towns: &[Town { key: "villas", reach: 52.0, streets: 4, houses: 11, style: Style::Tropic }, Town { key: "huts", reach: 44.0, streets: 3, houses: 8, style: Style::Tropic }],
    links: &[
        track("drop", "villas"), track("villas", "pad1"), track("pad1", "hotel"), track("quay", "drop"), track("quay", "light"), track("hotel", "pad3"), track("hotel", "huts"), track("huts", "fair"), track("fair", "pad2"),
        path("quay", "bar"), path("bar", "fair"), path("huts", "pad2"), path("villas", "quay"), path("light", "drop"),
    ],
    leaps: &[],
    relief: |p| {
        let s = RESORT_SEED;
        let inland = shore::outline(p, &RESORT_LAND, 10.0).max(0.0);
        let rise = smooth(inland / 30.0);
        let peaks = 21.0 * hill(p, (-122.0, -34.0), 58.0) + 24.0 * hill(p, (124.0, -16.0), 60.0) + 9.0 * hill(p, (70.0, -30.0), 40.0);
        let crag = crests(s, p, 60.0);
        1.7 + rise * (2.6 + peaks * (0.7 + 0.45 * crag)) + lumps(s, p, 2.8) * rise
    },
    shore: |p| shore::outline(p, &RESORT_LAND, 10.0) + 0.6 * frayed(RESORT_SEED, p),
    // (The lagoon is waded; round the outside it falls away.)
    deep: |p| smooth((p.x.abs() - 62.0) / 40.0).max(smooth((p.y.abs() - 104.0) / 26.0)),
    tint: |_, _, _, c| c,
    open: NOWHERE_OPEN,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[],
    green: Green { pines: 0.0, palms: 0.56, cactus: 0.0, caps: 0.0, dead: 0.02, rocks: 50 },
    woods: 0.8,
    litter: rgb(104, 104, 58),
    farms: 0.0,
    sights: &[Sight::Loungers, Sight::Boat, Sight::Garden, Sight::Loungers, Sight::Camp, Sight::Ruin, Sight::Crates],
};

// ---------------------------------------------------------------------------------------------
// Greenfall: a city nobody lives in. A river runs down what was its avenue, trees stand in the
// streets, and the towers that have not fallen are green to the top.
// ---------------------------------------------------------------------------------------------

const GREENFALL_SEED: u64 = 0x64ee_fa11;
const GREENFALL_LAND: [(f32, f32, f32); 9] = [(-60.0, 0.0, 120.0), (66.0, 6.0, 120.0), (-140.0, 10.0, 48.0), (140.0, 60.0, 50.0), (134.0, -80.0, 52.0), (-20.0, 128.0, 50.0), (24.0, -122.0, 48.0), (-120.0, -84.0, 42.0), (-112.0, 92.0, 42.0)];
const AVENUE: [(f32, f32); 8] = [(-70.0, -230.0), (-40.0, -140.0), (-14.0, -84.0), (-26.0, -34.0), (6.0, 18.0), (4.0, 70.0), (40.0, 128.0), (50.0, 230.0)];

static GREENFALL: Design = Design {
    seed: GREENFALL_SEED,
    scale: &ROAM,
    biome: Biome::SunkenReach,
    look: Look { floor: Floor::Meadow, stone: Paint::Concrete, wall: Paint::Concrete, track: Paint::Slate, leaves: &[[Paint::LeafLight, Paint::Leaf], [Paint::Moss, Paint::Leaf], [Paint::Moss, Paint::Scrub], [Paint::LeafLight, Paint::Moss]], noon: 5200.0, air: [0.70, 0.82, 0.70] },
    palette: Palette {
        turf: [rgb(88, 138, 66), rgb(66, 114, 58)],
        mud: rgb(98, 90, 74),
        track: rgb(116, 116, 112),
        bank: rgb(96, 108, 70),
        rock: rgb(130, 130, 126),
        bluff: rgb(142, 142, 136),
        sand: [rgb(178, 172, 140), rgb(150, 146, 118)],
        shingle: rgb(132, 132, 126),
    },
    places: &[
        place("drop", "", Kind::Camp(0), (-154.0, 8.0), -FRAC_PI_2),
        place("pad1", "PARK PAD", Kind::Pad, (-22.0, 132.0), 0.4),
        place("pad2", "NORTH PAD", Kind::Pad, (140.0, -88.0), 0.7),
        place("pad3", "EAST PAD", Kind::Pad, (150.0, 64.0), 1.3),
        place("arches", "TWIN TOWERS", Kind::Towers, (-78.0, -52.0), 0.45),
        place("spire", "THE LEANING TOWER", Kind::Towers, (72.0, 56.0), 2.7),
        place("fly1", "BROKEN FLYOVER", Kind::Flyover, (-72.0, 44.0), -0.5),
        place("fly2", "THE UNDERPASS", Kind::Flyover, (54.0, -44.0), 0.75),
        place("square", "OLD SQUARE", Kind::Square, (96.0, 0.0), 0.35),
        place("market", "", Kind::Square, (-104.0, 84.0), 0.8),
        place("hall", "", Kind::Colonnade, (26.0, -118.0), 0.2),
        place("tank", "", Kind::Lookout, (-120.0, -84.0), 0.4),
    ],
    towns: &[Town { key: "square", reach: 58.0, streets: 5, houses: 14, style: Style::Overgrown }, Town { key: "market", reach: 46.0, streets: 3, houses: 8, style: Style::Overgrown }, Town { key: "hall", reach: 42.0, streets: 3, houses: 7, style: Style::Overgrown }],
    links: &[
        road("drop", "fly1", 5.0), road("fly1", "pad1", 5.0), road("drop", "arches", 5.0), road("arches", "fly2", 5.0), road("fly2", "square", 5.0), road("square", "pad3", 5.0), road("fly2", "pad2", 5.0),
        track("spire", "square"), track("spire", "pad1"), track("hall", "fly2"), track("market", "fly1"), track("tank", "arches"), track("hall", "arches"), path("fly1", "spire"), path("spire", "pad3"), path("square", "pad2"),
    ],
    leaps: &[],
    relief: |p| {
        let s = GREENFALL_SEED;
        let d = off(p, &AVENUE) + 6.0 * noise::fbm(s ^ 3, p.x * 0.024, p.y * 0.024, 3);
        let bank = smooth((d - 8.0) / 26.0);
        // Two hills with streets on them, and heaps of what came down, grown over.
        let heights = 13.0 * hill(p, (-112.0, 78.0), 74.0) + 15.0 * hill(p, (110.0, -52.0), 86.0) + 10.0 * hill(p, (-120.0, -92.0), 64.0);
        let heaps = 6.5 * smooth((noise::fbm(s ^ 5, p.x * 0.026, p.y * 0.026, 2) - 0.2) / 0.16);
        mix(1.2, 5.6 + heights + heaps + lumps(s, p, 3.0), bank)
    },
    shore: |p| shore::outline(p, &GREENFALL_LAND, 16.0) + frayed(GREENFALL_SEED, p),
    deep: open_sea,
    tint: |p, y, up, c| {
        // Old asphalt between the weeds.
        let paved = smooth((noise::fbm(GREENFALL_SEED ^ 21, p.x * 0.032, p.y * 0.032, 3) - 0.08) / 0.14) * smooth((up - 0.93) / 0.05) * smooth((y - 2.0) / 1.5);
        c.lerp(Vec3::from(rgb(104, 106, 102)), 0.6 * paved)
    },
    open: NOWHERE_OPEN,
    rocky: NO_ROCK,
    rivers: &[Stream { line: &[(-70.0, -230.0, 0.0), (-40.0, -140.0, 0.0), (-14.0, -84.0, 0.0), (-26.0, -34.0, 0.0), (6.0, 18.0, 0.0), (4.0, 70.0, 0.0), (40.0, 128.0, 0.0), (50.0, 230.0, 0.0)], half: 4.6 }],
    melts: &[],
    green: Green { pines: 0.08, palms: 0.0, cactus: 0.0, caps: 0.0, dead: 0.05, rocks: 40 },
    woods: 0.74,
    litter: rgb(76, 92, 48),
    farms: 0.0,
    sights: &[Sight::Cars, Sight::Ruin, Sight::Cars, Sight::Camp, Sight::Ruin, Sight::Garden, Sight::Crates],
};

// ---------------------------------------------------------------------------------------------
// Glowcap Deep: a crater the sun hardly gets into. Mushrooms stand in it like a forest, and give
// it what light it has; something round came down in the middle, long ago.
// ---------------------------------------------------------------------------------------------

const GLOWCAP_SEED: u64 = 0x610_3cab;
const GLOWCAP_LAND: [(f32, f32, f32); 6] = [(0.0, 0.0, 158.0), (-138.0, 30.0, 58.0), (132.0, 70.0, 58.0), (120.0, -96.0, 56.0), (-90.0, -110.0, 50.0), (-60.0, 122.0, 52.0)];
/// Where the crater's wall is broken down.
const BREACHES: [(f32, f32, f32); 4] = [(-134.0, 6.0, 62.0), (138.0, 62.0, 46.0), (116.0, -72.0, 62.0), (-8.0, 132.0, 46.0)];

/// How deep in a pool a spot is (below 0: on dry land).
fn pool(p: Vec2) -> f32 {
    let wet = noise::fbm(GLOWCAP_SEED ^ 9, p.x * 0.021, p.y * 0.021, 2);
    (wet - 0.2) * smooth((104.0 - p.length()) / 14.0)
}

static GLOWCAP_DEEP: Design = Design {
    seed: GLOWCAP_SEED,
    scale: &ROAM,
    biome: Biome::BlackwaterCaldera,
    look: Look { floor: Floor::Glow, stone: Paint::Slate, wall: Paint::Slate, track: Paint::Planks, leaves: &[[Paint::Purple, Paint::Navy], [Paint::Teal, Paint::Navy]], noon: 7800.0, air: [0.30, 0.26, 0.56] },
    palette: Palette {
        turf: [rgb(62, 88, 104), rgb(52, 66, 96)],
        mud: rgb(64, 52, 78),
        track: rgb(116, 104, 124),
        bank: rgb(58, 82, 92),
        rock: rgb(74, 70, 100),
        bluff: rgb(82, 76, 112),
        sand: [rgb(108, 108, 140), rgb(84, 86, 118)],
        shingle: rgb(84, 82, 110),
    },
    places: &[
        place("drop", "", Kind::Camp(0), (-156.0, 14.0), -FRAC_PI_2),
        place("pad1", "SPORE PAD", Kind::Pad, (-8.0, 134.0), 0.2),
        place("pad2", "RIM PAD", Kind::Pad, (136.0, -92.0), 0.7),
        place("pad3", "EAST PAD", Kind::Pad, (150.0, 70.0), 1.2),
        place("ship", "THE FALLEN SHIP", Kind::Ship, (14.0, 12.0), 0.5),
        place("eye", "OBSERVATORY", Kind::Observatory, (34.0, -112.0), 2.8),
        place("shards", "CRYSTAL GARDEN", Kind::Crystals, (-70.0, -58.0), 0.4),
        place("roots", "THE ROOTS", Kind::Crystals, (84.0, 54.0), 2.2),
        place("camp", "", Kind::Stilts, (-64.0, 68.0), 2.4),
        place("dig", "THE DIG", Kind::StoneWorks, (84.0, -34.0), 1.9),
    ],
    towns: &[Town { key: "camp", reach: 42.0, streets: 3, houses: 8, style: Style::Miners }],
    links: &[
        track("drop", "shards"), track("drop", "camp"), track("camp", "pad1"), track("shards", "eye"), track("eye", "dig"), track("dig", "pad2"), track("ship", "dig"), track("roots", "pad3"),
        path("ship", "camp"), path("ship", "shards"), path("ship", "roots"), path("roots", "pad1"), path("dig", "roots"), path("drop", "ship"),
    ],
    leaps: &[],
    relief: |p| {
        let s = GLOWCAP_SEED;
        let r = p.length() + 14.0 * noise::fbm(s, p.x * 0.014, p.y * 0.014, 2);
        let breach = BREACHES.iter().map(|(x, z, w)| hill(p, (*x, *z), *w)).fold(0.0, f32::max);
        let crag = crests(s, p, 70.0);
        let wall = smooth((r - 106.0) / 20.0) * (1.0 - 0.45 * smooth((r - 140.0) / 34.0)) * (17.0 + 15.0 * crag) * (1.0 - 0.8 * smooth(breach * 1.6));
        // Shelves within, each with an edge to look down from.
        let lie = 2.4 + 2.6 * noise::fbm(s ^ 2, p.x * 0.017, p.y * 0.017, 2);
        let shelf = (lie.floor() + smooth((lie.fract() - 0.5) / 0.3)) * 3.2;
        let ledge = 15.0 * hill(p, (34.0, -112.0), 54.0);
        let dry = 1.0 - smooth(pool(p) / 0.09);
        mix(-0.9, 2.2 + shelf.max(0.0) + lumps(s, p, 1.8), dry) + wall.max(ledge)
    },
    shore: |p| shore::outline(p, &GLOWCAP_LAND, 16.0) + frayed(GLOWCAP_SEED, p),
    deep: open_sea,
    tint: |p, y, _, c| {
        // Light in the pools, and threads of it running through the ground.
        let thread = 1.0 - smooth((noise::fbm(GLOWCAP_SEED ^ 11, p.x * 0.05, p.y * 0.05, 3).abs() - 0.006) / 0.018);
        let violet = smooth(2.0 * noise::fbm(GLOWCAP_SEED ^ 12, p.x * 0.018, p.y * 0.018, 2) + 0.5);
        let glow = Vec3::from(rgb(70, 226, 220)).lerp(Vec3::from(rgb(186, 112, 250)), violet);
        let bed = smooth((0.5 - y) / 0.8) * smooth((120.0 - p.length()) / 10.0);
        c.lerp(glow, (0.55 * thread).max(0.85 * bed))
    },
    open: NOWHERE_OPEN,
    rocky: NO_ROCK,
    rivers: &[],
    melts: &[],
    green: Green { pines: 0.0, palms: 0.0, cactus: 0.0, caps: 0.86, dead: 0.10, rocks: 90 },
    woods: 0.6,
    litter: rgb(66, 54, 92),
    farms: 0.0,
    sights: &[Sight::Caps, Sight::Crates, Sight::Caps, Sight::Columns, Sight::Caps, Sight::Camp, Sight::Cairn],
};
