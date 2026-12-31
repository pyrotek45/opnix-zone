//! Procedural maps.
//!
//! A [`World`] is generated from a [`WorldRecipe`] and is fully deterministic:
//! host and clients only exchange the recipe, never geometry. [`Layout`] picks
//! the generator: archipelagos (one home island, outlying islets joined by
//! sandbars) for co-op, and towns for versus - the random town, which rolls a
//! [`Theme`] from its seed (suburbs, desert outpost, farmland, industrial
//! town, woods park) so everything on the map belongs together, and the fixed
//! maps (Crossroads, Dockyard, Office Tower, Space Station, Mountainside), and
//! the small and medium street-grid towns ([`MapSize`] groups them for the lobby).
//! Every generator fills in the same [`World`] struct to work with the rest of
//! the engine.
//!
//! The pieces live in submodules: `shapes` (building shapes, roofs,
//! silos, towers, fences, furniture), `themes` (the random town per theme),
//! `office`, `station` and `mountain` (the big fixed maps).

mod audit;
pub mod cover;
pub mod battlefield;
mod land;
mod canvas;
mod city;
mod details;
mod interiors;
mod mountain;
mod office;
mod paving;
mod shapes;
mod station;
mod street;
mod themes;
mod transport;
mod turn;
mod yards;
mod zombie_maps;

pub use audit::Finding;
pub use battlefield::theatre::Floor;
pub use land::{Land, Pose, Stroke};
pub use paving::Lane;
pub use themes::Theme;
pub use zombie_maps::{CHALK_FRAME, SILL as HORDE_SILL, HordeDoor, HordeLayout, HordeMachine, HordeTrap, HordeWindow, HordeZone, WallBuy, chalk_fit, perk_id};
use interiors::Lining;
use shapes::{Furnish, Plan, Roof};

use crate::{collide::{Aabb, Ramp, StaticWorld}, economy::Ore, material::Material, model::{Hull, Paint, Part}, noise, rng::Rng};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Biome {
    EmberAtoll,
    BlackwaterCaldera,
    FrostbiteStation,
    IronShoals,
    SunkenReach,
}

/// Colours and flavour for a biome. All colours are sRGB in `0..1`.
#[derive(Clone, Copy, Debug)]
pub struct BiomeLook {
    pub title: &'static str,
    pub blurb: &'static str,
    pub sand: [f32; 3],
    pub grass: [f32; 3],
    pub high: [f32; 3],
    pub horizon: [f32; 3],
    pub zenith: [f32; 3],
    pub water: [f32; 3],
    pub fog: [f32; 3],
    pub palms: usize,
    pub ruins: usize,
}

impl Biome {
    pub const ALL: [Biome; 5] = [Biome::EmberAtoll, Biome::BlackwaterCaldera, Biome::FrostbiteStation, Biome::IronShoals, Biome::SunkenReach];

    pub fn look(self) -> BiomeLook {
        match self {
            Biome::EmberAtoll => BiomeLook {
                title: "EMBER ATOLL",
                blurb: "Warm-water defense perimeter and the first beacon site.",
                sand: [0.89, 0.69, 0.43],
                grass: [0.37, 0.62, 0.43],
                high: [0.39, 0.47, 0.43],
                horizon: [1.0, 0.65, 0.47],
                zenith: [0.16, 0.35, 0.55],
                water: [0.16, 0.49, 0.54],
                fog: [0.65, 0.68, 0.67],
                palms: 90,
                ruins: 6,
            },
            Biome::BlackwaterCaldera => BiomeLook {
                title: "BLACKWATER CALDERA",
                blurb: "Volcanic ridges, dark terrain and glowing industrial markers.",
                sand: [0.42, 0.30, 0.27],
                grass: [0.30, 0.27, 0.26],
                high: [0.24, 0.20, 0.21],
                horizon: [0.85, 0.32, 0.18],
                zenith: [0.16, 0.12, 0.21],
                water: [0.12, 0.17, 0.22],
                fog: [0.45, 0.33, 0.30],
                palms: 0,
                ruins: 14,
            },
            Biome::FrostbiteStation => BiomeLook {
                title: "FROSTBITE STATION",
                blurb: "Frozen terrain, blue sky and biting wind.",
                sand: [0.74, 0.81, 0.86],
                grass: [0.82, 0.90, 0.95],
                high: [0.62, 0.74, 0.84],
                horizon: [0.67, 0.82, 0.92],
                zenith: [0.21, 0.38, 0.63],
                water: [0.20, 0.42, 0.58],
                fog: [0.72, 0.80, 0.86],
                palms: 0,
                ruins: 10,
            },
            Biome::IronShoals => BiomeLook {
                title: "IRON SHOALS",
                blurb: "Industrial reef with taller cover and concrete pylons.",
                sand: [0.60, 0.56, 0.50],
                grass: [0.41, 0.50, 0.50],
                high: [0.40, 0.44, 0.49],
                horizon: [0.83, 0.68, 0.45],
                zenith: [0.18, 0.26, 0.34],
                water: [0.15, 0.37, 0.43],
                fog: [0.60, 0.62, 0.60],
                palms: 8,
                ruins: 22,
            },
            Biome::SunkenReach => BiomeLook {
                title: "SUNKEN REACH",
                blurb: "Low broken shores and flooded ruins near the signal.",
                sand: [0.50, 0.60, 0.50],
                grass: [0.30, 0.56, 0.48],
                high: [0.29, 0.42, 0.45],
                horizon: [0.55, 0.42, 0.68],
                zenith: [0.08, 0.16, 0.33],
                water: [0.10, 0.30, 0.36],
                fog: [0.45, 0.50, 0.58],
                palms: 40,
                ruins: 16,
            },
        }
    }
}

/// Which generator builds the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Layout {
    /// A home island ringed by ore-rich islets joined by sandbars.
    Archipelago,
    /// The random town: a big map (about 220 m across) whose [`Theme`] - suburbs, desert
    /// outpost, farmland, industrial town or woods park - is rolled from the seed and sets the
    /// buildings, colours, cover and street pattern. Different every seed.
    Town,
    /// Fixed map: three lanes between the bases - a tight alley, the main street through
    /// the fountain plaza, and a long market lane watched by a three-storey tower.
    Crossroads,
    /// Fixed map: a container yard - corridors of stacked shipping containers, a big
    /// warehouse in the middle, offices on the flanks.
    Dockyard,
    /// Fixed indoor map: a four-storey office block round an atrium - cubicles, glass-walled
    /// offices, meeting rooms, a lobby - with four stairwells, a roof and a plaza outside.
    OfficeTower,
    /// Fixed indoor map: an enclosed station - a hangar and a cargo bay at the ends, airlocks
    /// and corridors to a ring round a two-level hub, labs, quarters and a reactor.
    SpaceStation,
    /// Fixed map on a slope: terraces joined by a switchback road and stairs, cliffs to hold,
    /// a village in the valley and a lodge and radio station on the summit.
    Mountainside,
    /// Horde map: an abandoned foundry at night - a courtyard, a warehouse, offices with the
    /// generator, a furnace hall and a loading dock (see `zombie_maps`).
    CinderWorks,
    /// Horde map: a swamp research station in thick fog - a landing pad, a boardwalk, a
    /// greenhouse, a specimen lab, a pump house and a cold store.
    Blackfen,
    /// A working quay, cargo ships and crane gantries over a tidal channel.
    Shipyard,
    /// A passenger terminal, railcar interiors and two elevated crossings.
    TrainStation,
    /// The small random town (the original Iron Town map): a 5 x 5 grid of lots round a
    /// fountain plaza on an island about 116 m across. Different every seed.
    SmallTown,
    /// The medium random town: the same street grid at 7 x 7 lots, about 175 m across.
    /// Different every seed.
    MediumTown,
    ShipyardSmall,
    ShipyardLarge,
    TrainStationSmall,
    TrainStationLarge,
    /// Horde map: a stepped pyramid in the desert at dusk - a sunken courtyard of sphinxes,
    /// colonnades and tomb halls round it, terraces climbing its faces and the burial chamber
    /// inside (see `zombie_maps`).
    Necropolis,
    /// Horde map: a derelict three-storey hospital on a fog-bound hill (see
    /// `zombie_maps::hospital`).
    Hospital,
    /// Horde map: a big, fog-bound pirate island - a walled harbour town, a beached ghost
    /// galleon, a fort, a manor, a lighthouse and a cavern (see `zombie_maps::island`).
    Isle,
    /// Extraction: a random neon city of skyscrapers on a street grid, with a few towers you
    /// can climb, landing pads for the pickups and an insertion point (see `themes`).
    /// Different every seed.
    Metropolis,
    /// Iron Valley, the battlefield: one set map 600 m across (see `battlefield`).
    Battlefield,
    /// A battlefield six times the size, by the sea: a city, a harbour, towns and a railway.
    BrokenCoast,
    /// A great battlefield (see `battlefield::theatre`): snowbound, split by mountains with
    /// three passes, fjords cutting in from both ends.
    WhiteRidge,
    /// A great battlefield: desert, a white salt pan in a ring of red table mountains.
    DustBasin,
    /// A great battlefield: a black horseshoe round a bay, a volcano pouring lava into it.
    CinderBay,
    /// A great battlefield: a wreath of palm islands round a lagoon, a green peak in the middle.
    CoralRing,
    /// A great battlefield: two cities in autumn woods, a winding channel between them.
    TwinCities,
    /// Forge: a flat square of grass with nothing on it but two bases.
    ProvingField,
    /// Forge: one enormous empty hall with a steel floor, walls and a roof.
    Hangar,
    /// Forge: a raft in the middle of deep water. Whoever falls in is gone.
    OpenSea,
    /// Forge: a flat green meadow, for villages and woods.
    Meadow,
    /// Wild: a river gorge through a red desert plateau, a cliff village and bridges over it.
    RedGorge,
    /// Wild: a fishing village round a horseshoe bay, a lighthouse on the point.
    GullCove,
    /// Wild: a marble quarry, stepping down round a turquoise pool.
    OldQuarry,
    /// Wild: a monastery on top of a peak in the mist, bamboo and terraces below.
    CloudAbbey,
    /// Wild: a research station on a frozen lake in a bowl of snow.
    FrostHollow,
    /// Wild: a stepped temple in a flooded jungle.
    SunkenTemple,
    /// Wild: windmills on rolling downs, lavender and wheat between hedges.
    MillersDowns,
    /// Wild: a power works among basalt columns and streams of lava.
    EmberHollow,
    /// Extraction: two holiday isles round a lagoon, a hotel and a fairground still lit.
    LostResort,
    /// Extraction: a city the forest has taken back, a river down its avenue.
    Greenfall,
    /// Extraction: a dark crater where giant mushrooms glow, a fallen ship in the middle.
    GlowcapDeep,
    /// Horde: a travelling fair left standing in an autumn wood.
    HollowFair,
    /// Horde: a mountain hotel cut off by the snow, round a frozen lake.
    WhiteoutLodge,
}

/// How big a versus map is: the lobby's MAP SIZE setting picks from the maps of one size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MapSize {
    /// About 116 m of play area: the small town, Crossroads, Dockyard.
    Small,
    /// About 145-175 m: the medium town, Office Tower, Space Station.
    Medium,
    /// About 224 m: the themed random towns and Mountainside.
    Large,
}

impl MapSize {
    pub const ALL: [MapSize; 3] = [MapSize::Small, MapSize::Medium, MapSize::Large];

    pub fn title(self) -> &'static str {
        match self {
            MapSize::Small => "SMALL",
            MapSize::Medium => "MEDIUM",
            MapSize::Large => "LARGE",
        }
    }
}

impl Layout {
    /// Built as a town (flat ground, streets, team bases).
    pub fn is_town(self) -> bool {
        !matches!(self, Layout::Archipelago | Layout::CinderWorks | Layout::Blackfen | Layout::Necropolis | Layout::Hospital | Layout::Isle | Layout::HollowFair | Layout::WhiteoutLodge)
    }

    /// Horde (round survival) maps.
    pub const HORDE: [Layout; 7] = [Layout::CinderWorks, Layout::Blackfen, Layout::Necropolis, Layout::Hospital, Layout::Isle, Layout::HollowFair, Layout::WhiteoutLodge];

    /// The Battlefield mode's maps.
    pub const WAR: [Layout; 7] = [Layout::Battlefield, Layout::BrokenCoast, Layout::WhiteRidge, Layout::DustBasin, Layout::CinderBay, Layout::CoralRing, Layout::TwinCities];

    /// Whether this is one of the Battlefield mode's maps.
    pub fn is_war(self) -> bool {
        Self::WAR.contains(&self)
    }

    /// What loose rocks and crags are made of here.
    pub fn stone(self) -> Paint {
        battlefield::theatre::stone(self).unwrap_or(Paint::Rock)
    }

    /// The leaves of a tree or bush here, light and dark; `roll` (any whole number) picks one of
    /// the kinds that grow together.
    pub fn leaves(self, roll: i32) -> [Paint; 2] {
        /// What turns together in the wood round the fair.
        const AUTUMN: [[Paint; 2]; 4] = [[Paint::Amber, Paint::Maple], [Paint::Maple, Paint::Rust], [Paint::Mustard, Paint::Amber], [Paint::Amber, Paint::Moss]];
        if self == Layout::HollowFair {
            return AUTUMN[roll.rem_euclid(AUTUMN.len() as i32) as usize];
        }
        battlefield::theatre::leaves(self, roll).unwrap_or([Paint::LeafLight, Paint::Leaf])
    }

    /// What is underfoot here, and so what grows.
    pub fn floor(self) -> Floor {
        match self {
            Layout::HollowFair => Floor::Autumn,
            Layout::WhiteoutLodge => Floor::Snow,
            _ => battlefield::theatre::floor(self).unwrap_or(Floor::Meadow),
        }
    }

    /// The small maps made as open country: organic ground, winding paths, woods and undergrowth.
    pub const WILD: [Layout; 8] = [Layout::RedGorge, Layout::GullCove, Layout::OldQuarry, Layout::CloudAbbey, Layout::FrostHollow, Layout::SunkenTemple, Layout::MillersDowns, Layout::EmberHollow];

    /// The open country of Extraction (which has its city besides): wild too, and larger.
    pub const ROAM: [Layout; 3] = [Layout::LostResort, Layout::Greenfall, Layout::GlowcapDeep];

    /// Extraction's maps.
    pub const EXTRACT: [Layout; 4] = [Layout::Metropolis, Layout::LostResort, Layout::Greenfall, Layout::GlowcapDeep];

    /// The most daylight there ever is here (1 is noon): some places are always in the dark.
    pub fn brightest(self) -> f32 {
        if self == Layout::GlowcapDeep { 0.24 } else { 1.0 }
    }

    /// The light the water gives off by itself, where something lives in it.
    pub fn water_glow(self) -> [f32; 3] {
        if self == Layout::GlowcapDeep { [0.012, 0.115, 0.135] } else { [0.0; 3] }
    }

    /// Whether this is one of [`Layout::WILD`] or [`Layout::ROAM`].
    pub fn is_wild(self) -> bool {
        Self::WILD.contains(&self) || Self::ROAM.contains(&self)
    }

    /// Whether the map is open country with a coast, roads that wind and things that grow: the
    /// battlefields and the small wild maps.
    pub fn is_country(self) -> bool {
        self.is_war() || self.is_wild()
    }

    /// The battlefields four kilometres across.
    pub fn is_great(self) -> bool {
        matches!(self, Layout::WhiteRidge | Layout::DustBasin | Layout::CinderBay | Layout::CoralRing | Layout::TwinCities)
    }

    /// Every horde map, or just the one named in `OZ_MAP` (for testing one while working on it).
    pub fn horde_maps() -> impl Iterator<Item = Self> {
        let only = std::env::var("OZ_MAP").ok();
        Self::HORDE.into_iter().filter(move |l| only.as_ref().is_none_or(|name| format!("{l:?}") == *name))
    }

    pub fn is_horde(self) -> bool {
        matches!(self, Layout::CinderWorks | Layout::Blackfen | Layout::Necropolis | Layout::Hospital | Layout::Isle | Layout::HollowFair | Layout::WhiteoutLodge)
    }

    /// Versus map choices: the random town, then the fixed maps, then the smaller random towns.
    pub const VERSUS: [Layout; 22] =
        [Layout::Town, Layout::Crossroads, Layout::Dockyard, Layout::OfficeTower, Layout::SpaceStation, Layout::Mountainside, Layout::SmallTown, Layout::MediumTown, Layout::Shipyard, Layout::TrainStation, Layout::ShipyardSmall, Layout::ShipyardLarge, Layout::TrainStationSmall, Layout::TrainStationLarge, Layout::RedGorge, Layout::GullCove, Layout::OldQuarry, Layout::CloudAbbey, Layout::FrostHollow, Layout::SunkenTemple, Layout::MillersDowns, Layout::EmberHollow];

    pub fn transport_size(self, size: MapSize) -> Option<Self> {
        match self {
            Self::ShipyardSmall | Self::Shipyard | Self::ShipyardLarge => {
                Some([Self::ShipyardSmall, Self::Shipyard, Self::ShipyardLarge][size as usize])
            }
            Self::TrainStationSmall | Self::TrainStation | Self::TrainStationLarge => {
                Some([Self::TrainStationSmall, Self::TrainStation, Self::TrainStationLarge][size as usize])
            }
            _ => None,
        }
    }

    /// The random street-grid towns (a new town every seed, no theme).
    pub fn is_grid_town(self) -> bool {
        matches!(self, Layout::SmallTown | Layout::MediumTown)
    }

    /// Which size class the map belongs to.
    pub fn size(self) -> MapSize {
        match self {
            layout if layout.is_wild() => MapSize::Large,
            Layout::SmallTown | Layout::Crossroads | Layout::Dockyard | Layout::CinderWorks | Layout::Blackfen | Layout::Necropolis | Layout::Hospital | Layout::Isle | Layout::HollowFair | Layout::WhiteoutLodge | Layout::ShipyardSmall | Layout::TrainStationSmall | Layout::ProvingField | Layout::Hangar | Layout::OpenSea | Layout::Meadow => MapSize::Small,
            Layout::MediumTown | Layout::OfficeTower | Layout::SpaceStation | Layout::Shipyard | Layout::TrainStation => MapSize::Medium,
            Layout::Town | Layout::Mountainside | Layout::Archipelago | Layout::ShipyardLarge | Layout::TrainStationLarge | Layout::Metropolis | Layout::Battlefield | Layout::BrokenCoast | Layout::WhiteRidge | Layout::DustBasin | Layout::CinderBay | Layout::CoralRing | Layout::TwinCities => MapSize::Large,
            // (All of them wild, seen to above.)
            _ => MapSize::Large,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Layout::Archipelago => "ARCHIPELAGO",
            Layout::Town => "RANDOM TOWN",
            Layout::Crossroads => "CROSSROADS",
            Layout::Dockyard => "DOCKYARD",
            Layout::OfficeTower => "OFFICE TOWER",
            Layout::SpaceStation => "SPACE STATION",
            Layout::Mountainside => "MOUNTAINSIDE",
            Layout::CinderWorks => "CINDER WORKS",
            Layout::Blackfen => "BLACKFEN STATION",
            Layout::Necropolis => "DUSKFALL PYRAMID",
            Layout::Hospital => "HOLLOWMERE HOSPITAL",
            Layout::Isle => "WRAITHWATER ISLE",
            Layout::HollowFair => "HOLLOWMOON FAIR",
            Layout::WhiteoutLodge => "WHITEOUT LODGE",
            Layout::Metropolis => "NEON CITY",
            Layout::Battlefield => "IRON VALLEY",
            Layout::BrokenCoast => "BROKEN COAST",
            Layout::WhiteRidge => "WHITE RIDGE",
            Layout::DustBasin => "DUST BASIN",
            Layout::CinderBay => "CINDER BAY",
            Layout::CoralRing => "CORAL RING",
            Layout::TwinCities => "TWIN CITIES",
            Layout::RedGorge => "RED GORGE",
            Layout::GullCove => "GULL COVE",
            Layout::OldQuarry => "OLD QUARRY",
            Layout::CloudAbbey => "CLOUD ABBEY",
            Layout::FrostHollow => "FROST HOLLOW",
            Layout::SunkenTemple => "SUNKEN TEMPLE",
            Layout::MillersDowns => "MILLER'S DOWNS",
            Layout::EmberHollow => "EMBER HOLLOW",
            Layout::LostResort => "LOST RESORT",
            Layout::Greenfall => "GREENFALL",
            Layout::GlowcapDeep => "GLOWCAP DEEP",
            Layout::ProvingField => "PROVING FIELD",
            Layout::Meadow => "GREEN MEADOW",
            Layout::Hangar => "THE HANGAR",
            Layout::OpenSea => "OPEN SEA",
            Layout::SmallTown => "SMALL TOWN",
            Layout::MediumTown => "MEDIUM TOWN",
            Layout::Shipyard | Layout::ShipyardSmall | Layout::ShipyardLarge => "SHIPYARD",
            Layout::TrainStation | Layout::TrainStationSmall | Layout::TrainStationLarge => "TRAIN STATION",
        }
    }

    /// What a map is like, in a line, for menus. (Empty where the name says it all.)
    pub fn blurb(self) -> &'static str {
        match self {
            Layout::Battlefield => "600 METRES ACROSS, FIVE POINTS: TRENCHES, FARMS AND A FORT ON THE RIVER.",
            Layout::BrokenCoast => "1.5 KM ACROSS, SEVEN POINTS: A CITY, A HARBOUR, A RAILWAY AND THE HILLS BETWEEN.",
            Layout::WhiteRidge => "4 KM OF SNOW: THREE PASSES THROUGH THE PEAKS, FROZEN LAKES AND FJORDS.",
            Layout::DustBasin => "4 KM OF DESERT: OIL AND MUD TOWNS ON A SALT PAN RINGED BY TABLE MOUNTAINS.",
            Layout::CinderBay => "4 KM OF BLACK ROCK ROUND A BAY, UNDER A VOLCANO POURING LAVA INTO IT.",
            Layout::CoralRing => "4 KM OF PALM ISLANDS ROUND A LAGOON, A GREEN PEAK IN THE MIDDLE.",
            Layout::RedGorge => "A RIVER GORGE THROUGH A RED PLATEAU: FIGHT OVER THE BRIDGES OR UNDER THEM.",
            Layout::GullCove => "A FISHING VILLAGE ROUND A BAY, HILLS BEHIND IT AND A LIGHTHOUSE ON THE POINT.",
            Layout::OldQuarry => "MARBLE STEPS DOWN TO A TURQUOISE POOL. WHOEVER HOLDS THE RIM SEES IT ALL.",
            Layout::CloudAbbey => "A MONASTERY ON A PEAK, AND ONE LONG WAY UP ROUND IT THROUGH THE BAMBOO.",
            Layout::FrostHollow => "A STATION ON A FROZEN LAKE, PINES AND CABINS UP ON THE RIDGES ROUND IT.",
            Layout::SunkenTemple => "A STEPPED TEMPLE IN A FLOODED JUNGLE, WITH CAUSEWAYS TO WADE BESIDE.",
            Layout::MillersDowns => "WINDMILLS ON ROLLING DOWNS, LAVENDER AND WHEAT BETWEEN THE HEDGES.",
            Layout::EmberHollow => "A POWER WORKS AMONG BLACK COLUMNS AND STREAMS OF LAVA.",
            Layout::Metropolis => "SKYSCRAPERS AND NEON, NEW STREETS EVERY TIME.",
            Layout::LostResort => "TWO HOLIDAY ISLES ROUND A LAGOON, THE FAIRGROUND STILL LIT.",
            Layout::Greenfall => "A CITY THE FOREST TOOK BACK: BROKEN FLYOVERS, TOWERS GONE GREEN.",
            Layout::GlowcapDeep => "A DARK CRATER, MUSHROOMS TALLER THAN HOUSES, AND A SHIP THAT FELL.",
            Layout::TwinCities => "TWO CITIES IN AUTUMN WOODS, 4 KM ACROSS, WITH A CHANNEL BETWEEN THEM.",
            _ => "",
        }
    }

    /// Deep water all round that nobody can wade: falling in is the end of you.
    pub fn drowns(self) -> bool {
        self == Layout::OpenSea
    }

    /// Indoor maps: a roof over nearly all of the play area.
    pub fn is_indoor(self) -> bool {
        matches!(self, Layout::OfficeTower | Layout::SpaceStation | Layout::Hangar)
    }
}

/// Sky and air for a map; purely visual.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Weather {
    #[default]
    Clear,
    Overcast,
    Rain,
    Fog,
}

impl Weather {
    pub const ALL: [Weather; 4] = [Weather::Clear, Weather::Overcast, Weather::Rain, Weather::Fog];

    /// A seed's natural weather (mostly clear).
    pub fn from_seed(seed: u64) -> Weather {
        [Weather::Clear, Weather::Clear, Weather::Overcast, Weather::Rain, Weather::Fog, Weather::Clear][(seed % 6) as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            Weather::Clear => "CLEAR",
            Weather::Overcast => "OVERCAST",
            Weather::Rain => "RAIN",
            Weather::Fog => "FOG",
        }
    }
}

/// Everything needed to rebuild a map. This is what travels over the network.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldRecipe {
    pub seed: u64,
    pub biome: Biome,
    /// The map spans `[-half_extent, half_extent]` on X and Z.
    pub half_extent: f32,
    /// Terrain grid resolution in metres.
    pub cell: f32,
    pub main_radius: f32,
    pub islets: usize,
    pub layout: Layout,
    pub weather: Weather,
}

impl WorldRecipe {
    pub fn archipelago(seed: u64, biome: Biome) -> Self {
        Self { seed, biome, half_extent: 160.0, cell: 2.0, main_radius: 46.0, islets: 5, layout: Layout::Archipelago, weather: Weather::from_seed(seed) }
    }

    /// The random town: a big square of land about 230 m across, themed by its seed.
    pub fn town(seed: u64, biome: Biome) -> Self {
        Self { seed, biome, half_extent: 150.0, cell: 2.0, main_radius: 128.0, islets: 0, layout: Layout::Town, weather: Weather::from_seed(seed) }
    }

    /// One of [`Layout::EXTRACT`].
    pub fn extraction(layout: Layout, seed: u64, weather: Weather) -> Self {
        // (The open country is the same every time; only its weather is not.)
        if layout.is_wild() { Self::preset(layout, Biome::IronShoals, weather) } else { Self::metropolis(seed, weather) }
    }

    /// Extraction's neon city: new streets and towers every seed.
    pub fn metropolis(seed: u64, weather: Weather) -> Self {
        Self { layout: Layout::Metropolis, weather, ..Self::town(seed, Biome::IronShoals) }
    }

    /// The random town with a chosen theme: the first seed from `seed` on that rolls it.
    pub fn themed(seed: u64, biome: Biome, theme: Theme) -> Self {
        let seed = (seed..).find(|s| Theme::from_seed(*s) == theme).unwrap_or(seed);
        Self::town(seed, biome)
    }

    /// A random street-grid town of the given layout ([`Layout::SmallTown`] or
    /// [`Layout::MediumTown`]): new streets every seed.
    pub fn grid_town(layout: Layout, seed: u64, biome: Biome) -> Self {
        let layout = if layout.is_grid_town() { layout } else { Layout::SmallTown };
        Self { seed, ..Self::preset(layout, biome, Weather::from_seed(seed)) }
    }

    /// Half the side of the square the fighting happens in (see [`World::arena`]).
    pub fn arena(&self) -> f32 {
        match self.layout {
            Layout::Archipelago => self.main_radius,
            Layout::Battlefield => battlefield::ARENA,
            Layout::BrokenCoast => battlefield::coast::ARENA,
            layout if layout.is_great() || layout.is_wild() => battlefield::theatre::scale(layout).map_or(112.0, |s| s.arena),
            Layout::Crossroads | Layout::Dockyard | Layout::SmallTown => 58.0,
            Layout::MediumTown => 58.0 * MEDIUM_TOWN_SCALE,
            Layout::ProvingField | Layout::OpenSea | Layout::Meadow => 60.0,
            Layout::Hangar => 46.0,
            Layout::OfficeTower => 72.0,
            Layout::SpaceStation => 86.0,
            Layout::Shipyard | Layout::TrainStation => 74.0,
            Layout::ShipyardSmall | Layout::TrainStationSmall => 60.0,
            Layout::CinderWorks | Layout::Blackfen | Layout::Necropolis | Layout::Hospital | Layout::Isle | Layout::HollowFair | Layout::WhiteoutLodge => 110.0,
            _ => 112.0,
        }
    }

    /// The battlefield, always the same ground.
    pub fn battlefield(biome: Biome, weather: Weather) -> Self {
        Self { half_extent: battlefield::HALF_EXTENT, main_radius: battlefield::ARENA, cell: battlefield::CELL, ..Self::preset(Layout::Battlefield, biome, weather) }
    }

    /// One of the [`Layout::WAR`] maps.
    pub fn war(layout: Layout, biome: Biome, weather: Weather) -> Self {
        if layout == Layout::BrokenCoast {
            use battlefield::coast;
            return Self { half_extent: coast::HALF_EXTENT, main_radius: coast::ARENA, cell: battlefield::CELL, ..Self::preset(layout, biome, weather) };
        }
        if layout.is_great() {
            use battlefield::theatre;
            // (Each has a sky and a sea of its own, whatever was asked for.)
            let biome = theatre::biome(layout).unwrap_or(biome);
            return Self { half_extent: theatre::GREAT.half_extent, main_radius: theatre::GREAT.arena, cell: theatre::GREAT.cell, ..Self::preset(layout, biome, weather) };
        }
        Self::battlefield(biome, weather)
    }

    /// A horde map with its own look: the foundry under a low night sky, the fen in fog.
    pub fn horde(layout: Layout) -> Self {
        match layout {
            Layout::Blackfen => Self::preset(layout, Biome::SunkenReach, Weather::Fog),
            Layout::Necropolis => Self::preset(layout, Biome::EmberAtoll, Weather::Clear),
            Layout::Hospital => Self::preset(layout, Biome::IronShoals, Weather::Fog),
            Layout::Isle => Self::preset(layout, Biome::BlackwaterCaldera, Weather::Fog),
            Layout::HollowFair => Self::preset(layout, Biome::IronShoals, Weather::Clear),
            Layout::WhiteoutLodge => Self::preset(layout, Biome::IronShoals, Weather::Overcast),
            _ => Self::preset(Layout::CinderWorks, Biome::BlackwaterCaldera, Weather::Overcast),
        }
    }

    /// A fixed map: the same streets every time (its own seed), in any biome and weather.
    pub fn preset(layout: Layout, biome: Biome, weather: Weather) -> Self {
        if let Some(scale) = battlefield::theatre::scale(layout).filter(|_| layout.is_wild()) {
            // (Each has a sky and a sea of its own.)
            let biome = battlefield::theatre::biome(layout).unwrap_or(biome);
            return Self { layout, weather, half_extent: scale.half_extent, main_radius: scale.arena, cell: scale.cell, ..Self::town(0x3117_0000, biome) };
        }
        let seed = match layout {
            Layout::Crossroads => 0xC055_2045,
            Layout::Dockyard => 0xD0C5_1D0C,
            Layout::OfficeTower => 0x0FF1_CE00,
            Layout::SpaceStation => 0x57A7_1000,
            Layout::Mountainside => 0x3077_7A15,
            Layout::Battlefield => 0xBA77_1E00,
            Layout::BrokenCoast => 0xC0A5_7000,
            layout if layout.is_great() => 0x4EA7_0000,
            Layout::CinderWorks => 0xC1D3_0005,
            Layout::Blackfen => 0xB1AC_F3E0,
            Layout::Necropolis => 0xD05C_FA11,
            Layout::Hospital => 0x4057_1DAE,
            Layout::Isle => 0x151E_DEAD,
            Layout::HollowFair => 0xFA12_3007,
            Layout::WhiteoutLodge => 0x5110_3D6E,
            Layout::ProvingField => 0xF1E1_D000,
            Layout::Meadow => 0x6EAD_0000,
            Layout::Hangar => 0x4A26_A500,
            Layout::OpenSea => 0x5EA5_1DE0,
            Layout::Shipyard | Layout::ShipyardSmall | Layout::ShipyardLarge => 0x5A17_7A2D,
            Layout::TrainStation | Layout::TrainStationSmall | Layout::TrainStationLarge => 0x7AA1_610C,
            _ => 7,
        };
        // The compact maps keep the original island; the others get a square of land.
        let (half_extent, main_radius) = match layout {
            Layout::Crossroads | Layout::Dockyard | Layout::SmallTown => (96.0, 68.0),
            Layout::MediumTown => (96.0 * MEDIUM_TOWN_SCALE, 68.0 * MEDIUM_TOWN_SCALE),
            Layout::OfficeTower => (100.0, 84.0),
            Layout::SpaceStation => (104.0, 96.0),
            Layout::Shipyard | Layout::TrainStation => (94.0, 80.0),
            Layout::ShipyardSmall | Layout::TrainStationSmall => (80.0, 66.0),
            Layout::ShipyardLarge | Layout::TrainStationLarge => (144.0, 120.0),
            // The horde maps are cut into the land, with cliffs and coast all round them.
            Layout::CinderWorks | Layout::Blackfen | Layout::Necropolis | Layout::Hospital | Layout::HollowFair | Layout::WhiteoutLodge => (126.0, 110.0),
            Layout::Isle => (138.0, 110.0),
            Layout::ProvingField | Layout::OpenSea | Layout::Meadow => (92.0, 76.0),
            Layout::Hangar => (72.0, 62.0),
            _ => (150.0, 128.0),
        };
        // Fine ground where it is carved close round the paths and buildings.
        let cell = if layout.is_horde() { 0.75 } else { 2.0 };
        Self { layout, weather, half_extent, main_radius, cell, ..Self::town(seed, biome) }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Island {
    pub center: Vec2,
    pub radius: f32,
    phase: [f32; 2],
    falloff: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropKind {
    Palm,
    Rock,
    Ruin,
    Pylon,
    Crate,
    /// A broadleaf tree: trunk and a blocky crown.
    Tree,
    /// A fir: tiers of boughs, snow on them where it lies.
    Pine,
    /// A tree with nothing left on it.
    Bare,
    /// A mushroom as tall as a tree, light under its cap.
    Mushroom,
    /// Waist-high shrubs: hide in them, they stop nothing.
    Bush,
    /// A lamp post.
    Lamp,
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub kind: PropKind,
    /// Ground position.
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
}

impl Prop {
    /// Axis-aligned collision half-extents, centred at `pos + half.y`. `None` = no collision.
    pub fn solid_half(&self) -> Option<Vec3> {
        let s = self.scale;
        match self.kind {
            PropKind::Palm => Some(Vec3::new(0.26, s * 0.5, 0.26)),
            // Square, so a rock turned a quarter turn keeps the same box.
            PropKind::Rock => Some(Vec3::new(s * 0.75, s * 0.45, s * 0.75)),
            PropKind::Ruin => Some(Vec3::new(1.6 * s, 0.9 * s, 0.35 * s)),
            PropKind::Pylon => Some(Vec3::new(0.7, 1.9 * s, 0.7)),
            PropKind::Crate => Some(Vec3::new(0.62, 0.55, 0.62)),
            PropKind::Tree => Some(Vec3::new(0.3, s * 0.5, 0.3)),
            PropKind::Pine => Some(Vec3::new(0.27, s * 0.42, 0.27)),
            PropKind::Bare => Some(Vec3::new(0.22, s * 0.5, 0.22)),
            PropKind::Mushroom => Some(Vec3::new(s * 0.055, s * 0.4, s * 0.055)),
            PropKind::Bush => None,
            // Too thin to hide behind: walk through it.
            PropKind::Lamp => None,
        }
    }
}

/// A piece of architecture: a wall, floor, stair, railing or trim. Solid blocks
/// are also collision; the rest is decoration. Rendering and collision both
/// come from this one list, so they can never disagree - except under a sloped
/// roof (see [`World::roofs`]).
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub aabb: Aabb,
    pub paint: Paint,
    pub solid: bool,
    /// Not drawn: the stair steps under a sloped roof, which are walked on (and shot, and
    /// hidden behind) but drawn as the smooth roof over them instead.
    pub hidden: bool,
}

impl Block {
    /// The box as drawn: grown by [`draw_margin`], so a trim, plinth, sign or stripe laid
    /// flush on a wall or floor always shows in front of it instead of flickering against
    /// it. Collision uses [`Block::aabb`].
    pub fn drawn(&self) -> Aabb {
        Aabb { half: self.aabb.half + Vec3::splat(draw_margin(self.aabb.half.min_element() * 2.0, self.paint)), ..self.aabb }
    }
}

/// How much a block `thickness` thick is grown when drawn: a few millimetres, the thinner
/// the more, so wherever two faces would lie in one plane the thinner piece (the trim on
/// the wall, the stripe on the floor) is drawn just in front. Thickness picks a 1.5 mm
/// step; paint picks a 0.05 mm notch within it, so two pieces of different paint never
/// end up in one plane again.
pub fn draw_margin(thickness: f32, paint: Paint) -> f32 {
    const STEP: f32 = 0.0015;
    // Paints blocks are built in; the vehicle paints after them never are, and must not shift these notches.
    const NOTCHES: usize = 53;
    let by_thickness = 0.02 * (1.0 - (-0.04 / thickness.max(1e-3)).exp());
    let notch = Paint::ALL.iter().position(|p| *p == paint).unwrap_or(0) as f32 % NOTCHES as f32 * (STEP / NOTCHES as f32);
    0.0005 + (by_thickness / STEP).round() * STEP + notch
}

/// A doorway that holds a door (it can be opened, closed and blown off).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoorSpec {
    /// Bottom centre of the opening.
    pub center: Vec3,
    /// The wall runs along X (else Z).
    pub along_x: bool,
    pub width: f32,
    pub height: f32,
    /// How far the whole building is turned about the vertical (as [`Aabb::yaw`]).
    pub yaw: f32,
}

/// The two ways of a wall that runs along X (or Z) in a building turned by `yaw`: along it and
/// across it.
fn wall_ways(along_x: bool, yaw: f32) -> (Vec3, Vec3) {
    let turn = |v: Vec2| {
        let v = crate::collide::turned(v, yaw);
        Vec3::new(v.x, 0.0, v.y)
    };
    if along_x { (turn(Vec2::X), turn(Vec2::Y)) } else { (turn(Vec2::Y), turn(Vec2::X)) }
}

impl DoorSpec {
    /// Which way the wall runs, and which way leads through the door.
    pub fn ways(&self) -> (Vec3, Vec3) {
        wall_ways(self.along_x, self.yaw)
    }

    /// Where `p` would be if the building stood square to the world, turned about this door.
    pub fn squared(&self, p: Vec3) -> Vec3 {
        about(self.center, p, -self.yaw)
    }

    /// The other way round: from the square building to where it really is.
    pub fn placed(&self, p: Vec3) -> Vec3 {
        about(self.center, p, self.yaw)
    }
}

/// `p` turned about the upright line through `middle`.
fn about(middle: Vec3, p: Vec3, yaw: f32) -> Vec3 {
    if yaw == 0.0 {
        return p;
    }
    let d = crate::collide::turned(Vec2::new(p.x - middle.x, p.z - middle.z), yaw);
    Vec3::new(middle.x + d.x, p.y, middle.z + d.y)
}

/// A glazed window opening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSpec {
    pub center: Vec3,
    pub along_x: bool,
    pub width: f32,
    pub height: f32,
    /// The car (an index into [`World::clutter`]) this is a window of, if it is one.
    pub vehicle: Option<u16>,
    /// How far what it is in is turned about the vertical (as [`Aabb::yaw`]).
    pub yaw: f32,
}

/// A car's windows in its own frame (+Y up, -Z forward, origin at its feet): (bottom centre,
/// runs along X, width, height) - windscreen, rear window, and two each side.
pub const CAR_WINDOWS: [([f32; 3], bool, f32, f32); 6] = [
    ([0.0, 0.88, -0.86], true, 1.46, 0.44),
    ([0.0, 0.88, 1.36], true, 1.46, 0.42),
    ([0.86, 0.9, -0.28], false, 0.98, 0.4),
    ([0.86, 0.9, 0.78], false, 0.86, 0.4),
    ([-0.86, 0.9, -0.28], false, 0.98, 0.4),
    ([-0.86, 0.9, 0.78], false, 0.86, 0.4),
];

impl WindowSpec {
    /// The box a shot must pass through to break this pane: the glass, and for a car's window
    /// everything between the glass and the car's skin on that side (a round that hits the car
    /// over the bonnet goes on into the windscreen).
    /// (Turned about its own middle by [`Self::yaw`].)
    pub fn hit_box(&self, clutter: &[Clutter]) -> (Vec3, Vec3) {
        let (at, half) = self.square_box(clutter);
        (about(self.center, at, self.yaw), half)
    }

    /// Which way the wall runs, and which way leads through the window.
    pub fn ways(&self) -> (Vec3, Vec3) {
        wall_ways(self.along_x, self.yaw)
    }

    fn square_box(&self, clutter: &[Clutter]) -> (Vec3, Vec3) {
        let center = self.center + Vec3::Y * self.height * 0.5;
        let along = if self.along_x { Vec3::new(self.width * 0.5, self.height * 0.5, 0.0) } else { Vec3::new(0.0, self.height * 0.5, self.width * 0.5) };
        let axis = if self.along_x { 2 } else { 0 };
        let Some(car) = self.vehicle.and_then(|i| clutter.get(i as usize)) else {
            let mut half = along;
            half[axis] = 0.2;
            return (center, half);
        };
        let (cc, ch) = (about(self.center, car.center(), -self.yaw), car.half());
        let side = (center[axis] - cc[axis]).signum();
        let edge = cc[axis] + side * (ch[axis] + 0.1);
        let (a, b) = (center[axis] - side * 0.06, edge);
        let mut c = center;
        c[axis] = (a + b) * 0.5;
        let mut half = along;
        half[axis] = (b - a).abs() * 0.5;
        (c, half)
    }
}

/// Street furniture that can be shot up, knocked over or blown apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClutterKind {
    Bin,
    /// Explodes when destroyed.
    Barrel,
    Bench,
    Mailbox,
    /// A parked car: big cover, and it blows up.
    Car,
    Crates,
}

impl ClutterKind {
    /// Collision half-extents along its own axes (unrotated), centred `half.y` above the ground.
    pub fn half(self) -> Vec3 {
        match self {
            ClutterKind::Bin => Vec3::new(0.4, 0.55, 0.35),
            ClutterKind::Barrel => Vec3::new(0.32, 0.5, 0.32),
            ClutterKind::Bench => Vec3::new(0.9, 0.3, 0.3),
            ClutterKind::Mailbox => Vec3::new(0.25, 0.6, 0.25),
            ClutterKind::Car => Vec3::new(1.0, 0.75, 2.1),
            ClutterKind::Crates => Vec3::new(0.6, 0.6, 0.6),
        }
    }

    /// Damage it takes before it breaks.
    pub fn health(self) -> f32 {
        match self {
            ClutterKind::Bin => 45.0,
            ClutterKind::Barrel => 35.0,
            ClutterKind::Bench => 80.0,
            ClutterKind::Mailbox => 55.0,
            ClutterKind::Car => 420.0,
            ClutterKind::Crates => 60.0,
        }
    }

    /// (damage, radius) of the blast when it goes, if it explodes.
    pub fn blast(self) -> Option<(f32, f32)> {
        match self {
            ClutterKind::Barrel => Some((150.0, 7.5)),
            ClutterKind::Car => Some((220.0, 10.0)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clutter {
    pub kind: ClutterKind,
    pub pos: Vec3,
    /// Turned a quarter: its X and Z extents swap.
    pub turned: bool,
    /// Turned besides that about the vertical (as [`Aabb::yaw`]).
    pub yaw: f32,
}

impl Clutter {
    /// Collision half-extents, before [`Self::yaw`].
    pub fn half(&self) -> Vec3 {
        let h = self.kind.half();
        if self.turned { Vec3::new(h.z, h.y, h.x) } else { h }
    }

    pub fn center(&self) -> Vec3 {
        self.pos + Vec3::Y * self.kind.half().y
    }
}

/// A ladder up an outside wall to a roof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladder {
    /// Ground point at its foot.
    pub foot: Vec3,
    /// Height of the roof it reaches.
    pub top: f32,
    /// Horizontal direction from the wall out to the climber.
    pub out: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub struct Deposit {
    pub pos: Vec3,
    pub ore: Ore,
    pub amount: f32,
}

/// A static environmental light placed by a map.
#[derive(Clone, Copy, Debug)]
pub struct MapLight {
    pub at: Vec3,
    pub paint: Paint,
    pub intensity: f32,
    pub range: f32,
    /// What it does over time; a steady light takes the map's [`crate::lighting::mood`].
    pub flicker: crate::lighting::Flicker,
    /// Whether it may cast shadows when it is one of the nearest (key lights only).
    pub key: bool,
    /// A street lamp: it comes on at dusk and is dark by day.
    pub dusk: bool,
}

impl Default for MapLight {
    fn default() -> Self {
        Self { at: Vec3::ZERO, paint: Paint::Spark, intensity: 60_000.0, range: 10.0, flicker: crate::lighting::Flicker::Steady, key: false, dusk: false }
    }
}

/// Flat vertex data for one terrain chunk (non-indexed triangle list, linear RGB colours).
#[derive(Default)]
pub struct TerrainChunk {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    /// What lies on it, and how it goes from one into another (see [`cover::code`]).
    pub covers: Vec<[f32; 2]>,
}

/// What an [`Area`] is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AreaKind {
    /// A square or open court people gather in: roads may end here, furniture may stand here.
    Plaza,
    /// A car park, forecourt or driveway: cars park here (lined up with its long side),
    /// roads end here, furniture keeps off.
    Parking,
    /// The landing at the top or foot of a flight of steps, or a ramp: kept clear.
    Steps,
    /// A team base's pad.
    Base,
}

/// A rectangle of ground set aside for something (see [`AreaKind`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub lo: Vec2,
    pub hi: Vec2,
    pub kind: AreaKind,
}

impl Area {
    pub fn contains(&self, p: Vec2, margin: f32) -> bool {
        p.x > self.lo.x - margin && p.x < self.hi.x + margin && p.y > self.lo.y - margin && p.y < self.hi.y + margin
    }
}

pub struct World {
    pub recipe: WorldRecipe,
    /// What [`World::drawn`] worked out.
    pub(crate) drawn: std::sync::OnceLock<Vec<Part>>,
    pub water: f32,
    pub islands: Vec<Island>,
    pub props: Vec<Prop>,
    /// Which of the props are the thickets of [`World::plant_yards`].
    thickets: std::ops::Range<usize>,
    pub blocks: Vec<Block>,
    /// Sloped roofs and round caps, drawn smooth over the hidden stair steps that carry
    /// their collision (render only; each just covers its steps' outer corners).
    pub roofs: Vec<Hull>,
    /// The same roofs as walked: smooth slopes over their steps (see [`Ramp`]).
    pub ramps: Vec<Ramp>,
    /// Roads, pavements and painted ground: triangles laid on the terrain (render only).
    pub paving: Vec<(Paint, [Vec3; 3])>,
    /// Small render-only detail in world space - rugs, cushions, books, trims, frames, wires,
    /// flowers, lamps, signs: anything too thin or small to collide with or hide behind. Any
    /// primitive at any angle, merged into the static meshes like the blocks.
    pub dressing: Vec<Part>,
    pub deposits: Vec<Deposit>,
    /// Offshore points around the home island where sea creatures surface.
    pub landings: Vec<Vec2>,
    /// Where the objective (beacon core, flag, payload...) sits.
    pub core: Vec2,
    pub spawn: Vec2,
    /// Flat spots around the core for stations and other mode furniture.
    pub pads: Vec<Vec2>,
    /// Spawn points per team for versus modes (empty on co-op maps).
    pub team_spawns: [Vec<Vec2>; 2],
    /// Sealed interiors use authored standing volumes for starts and respawns.
    spawn_volumes: Vec<Aabb>,
    /// Exact spots for team spawns that do not stand on the ground (player-built maps).
    pub raised_spawns: Vec<Vec3>,
    pub lights: Vec<MapLight>,
    pub doors: Vec<DoorSpec>,
    pub windows: Vec<WindowSpec>,
    pub ladders: Vec<Ladder>,
    /// Horde maps: zones, buyable doors, barricaded windows, wall buys and machines.
    pub horde: Option<Box<HordeLayout>>,
    /// The battlefield's objectives and vehicles.
    pub war: Option<Box<battlefield::WarLayout>>,
    /// Tufts of grass (render only).
    pub grass: Vec<Vec3>,
    /// The top of the fountain's spout, if the map has one.
    pub fountain: Option<Vec3>,
    /// Open flames (braziers, torches): the client keeps fire particles licking up off them.
    pub flames: Vec<Vec3>,
    /// Flag pole tops (flags wave in the wind).
    pub flags: Vec<Vec3>,
    /// Breakable street furniture.
    pub clutter: Vec<Clutter>,
    /// Places worth going to on the indoor maps - rooms, corridors, upper floors, the roof -
    /// where bots sweep and hostiles hold posts (empty elsewhere: anywhere in the arena will do).
    pub waypoints: Vec<Vec3>,
    /// What the places worth holding are called and where they are (on the wild maps; the
    /// battlefields' are in [`WarLayout::points`]).
    pub places: Vec<(&'static str, Vec2)>,
    /// The random town's theme (`None` on every other layout).
    pub theme: Option<Theme>,
    /// Extraction: where the helicopters set down, in the order they come (the early pickup,
    /// the main one, the last chance). Empty on every other layout.
    pub landing_zones: Vec<Vec3>,
    /// Open ground with a purpose - squares, car parks, driveways, forecourts, stair landings,
    /// base pads: where a road may end, where cars may park (car parks and driveways), and
    /// what street furniture keeps off (landings, driveways).
    pub areas: Vec<Area>,
    /// Street furniture laid as dressing (lamp posts, hydrants, signs, planters, bikes,
    /// bollards, booths, vending machines, billboards, stalls): kind, ground point, radius.
    pub street_items: Vec<(&'static str, Vec2, f32)>,
    /// Half the side of the square the fighting happens in: bots sweep it, hostiles hold posts
    /// in it, loot lies in it.
    pub arena: f32,
    /// How buildings look on this map (wall and roof paints).
    style: shapes::Style,
    /// Streets and paths laid so far, (from, to, width), for parking cars and lining with trees.
    roads: Vec<(Vec2, Vec2, f32)>,
    /// The same roads, with their looks, until they are paved.
    lanes: Vec<paving::Lane>,
    /// Areas of ground painted so far.
    painted: usize,
    /// Where each building's doorway steps lead, and whether that side was left open.
    thresholds: Vec<(Vec3, bool)>,
    /// Building sites chosen before the ground is shaped, (centre, radius): the ground stays flat there.
    flats: Vec<(Vec2, f32)>,
    /// Indices into `blocks` of indoor furniture (beds, sofas, counters, hay, desks...): the
    /// pieces [`World::clear_doorways`] may take away when they crowd a doorway.
    furniture: Vec<std::ops::Range<usize>>,
    /// Indices into `dressing` laid on that furniture, taken away with it.
    furniture_dressing: Vec<std::ops::Range<usize>>,
    /// Every room's (floor, wall) paints, to keep them telling apart.
    rooms: Vec<(Paint, Paint)>,
    /// Where street furniture already stands (see `street`).
    street_spots: Vec<Vec2>,
    side: usize,
    heights: Vec<f32>,
    /// No ground is higher than this.
    peak: f32,
    /// Maps cut into the land (see `land`): its shape, how far into the rock each ground point
    /// is, and how many cells at a time each square of ground is drawn in (0: one by one).
    pub land: Option<Box<Land>>,
    rock: Vec<f32>,
    coarse: Vec<u8>,
}

pub const WATER_LEVEL: f32 = -0.35;
/// Height of low cover (walls, barriers, parapets): above a crouching robot's head, below a vault.
pub const COVER_HEIGHT: f32 = 1.2;
/// Window sills: crouch below one to hide; vault through it.
pub const WINDOW_SILL: f32 = 1.15;
/// A doorway: wide enough for a robot, and a door that swings in it.
pub const DOOR_WIDTH: f32 = 1.7;
/// Doorway height.
pub const DOOR_HEIGHT: f32 = 2.35;
/// How far out from a doorway, on both sides, furniture is kept clear (see `clear_doorways`).
pub const DOOR_KEEP_DEPTH: f32 = 1.5;
/// How far past each side of a doorway that clear zone reaches.
pub const DOOR_KEEP_SIDE: f32 = 0.35;
/// Storey height of every building: eleven stair steps of 0.29 m.
pub const STOREY: f32 = 3.2;
/// How deep a player may wade before the sea pushes back.
pub const WADE_DEPTH: f32 = 0.65;
/// How deep a swimmer hangs in the water.
pub const SWIM_DEPTH: f32 = 1.15;
const SEABED: f32 = -1.4;
const BASE_RADIUS: f32 = 15.0;
/// The street grid's lot pitch: a lot and half a street either side.
const LOT: f32 = 21.0;
/// The medium town is the small town's island and bases, this much further out.
pub const MEDIUM_TOWN_SCALE: f32 = 1.5;

impl World {
    pub fn generate(recipe: WorldRecipe) -> World {
        let mut rng = Rng::new(recipe.seed);
        let mut islands = vec![Island { center: Vec2::ZERO, radius: recipe.main_radius, phase: [rng.range(0.0, TAU), rng.range(0.0, TAU)], falloff: 11.0 }];
        let start = rng.range(0.0, TAU);
        for i in 0..recipe.islets {
            let angle = start + (i as f32 + rng.range(-0.22, 0.22)) * TAU / recipe.islets as f32;
            let radius = rng.range(15.0, 23.0);
            let distance = recipe.main_radius + radius + rng.range(26.0, 44.0);
            islands.push(Island { center: Vec2::from_angle(angle) * distance, radius, phase: [rng.range(0.0, TAU), rng.range(0.0, TAU)], falloff: 7.0 });
        }

        let side = (2.0 * recipe.half_extent / recipe.cell).round() as usize + 1;
        let mut world = World { islands, side, ..World::bare(recipe) };
        if let Some(theme) = world.theme {
            world.style = theme.style();
            world.flats = world.plan_flats();
        }
        let row = |iz: usize| {
            let world = &world;
            (0..side).map(move |ix| world.raw_height(ix as f32 * recipe.cell - recipe.half_extent, iz as f32 * recipe.cell - recipe.half_extent))
        };
        world.heights = if side > 700 {
            // A very large map: a few rows each to as many hands as there are.
            let hands = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
            let share = side.div_ceil(hands);
            std::thread::scope(|scope| {
                let parts: Vec<_> = (0..hands).map(|h| scope.spawn(move || (h * share..((h + 1) * share).min(side)).flat_map(row).collect::<Vec<f32>>())).collect();
                parts.into_iter().flat_map(|p| p.join().expect("surveyor")).collect()
            })
        } else {
            (0..side).flat_map(row).collect()
        };
        world.peak = world.heights.iter().fold(world.peak, |a, b| a.max(*b));
        if recipe.layout.is_great() {
            world.ease_country();
        }
        // Whole towns set down in the country (built apart, put in once the rest is done).
        let towns = if recipe.layout == Layout::BrokenCoast { world.settle_towns() } else { Vec::new() };

        match recipe.layout {
            Layout::Archipelago => {
                world.pads = (0..6).map(|i| Vec2::from_angle(TAU * (i as f32 + 0.5) / 6.0) * 10.0).collect();
                world.scatter(&mut rng.fork());
            }
            _ => world.build_town(&mut rng.fork()),
        }
        // An empty world stays empty: no roads, no bins, no trees.
        if !crate::forge::is_canvas(recipe.layout) {
            world.pave();
            world.set_pieces();
            world.dress_streets();
            world.tidy_clutter();
            world.settle_street_furniture();
            world.clear_doorways();
            world.check_access();
            world.clear_pads();
            world.glaze_cars();
            world.plant_yards();
        }
        if world.recipe.layout.is_horde() {
            for lamp in world.props.iter().filter(|prop| prop.kind == PropKind::Lamp) {
                let paint = match world.recipe.layout {
                    Layout::Blackfen => Paint::Aether,
                    Layout::Necropolis => Paint::Glow,
                    Layout::Hospital => Paint::White,
                    Layout::Isle => Paint::Green,
                    Layout::HollowFair | Layout::WhiteoutLodge => Paint::Glow,
                    _ => Paint::Spark,
                };
                world.lights.push(MapLight { at: lamp.pos + Vec3::Y * 2.8 * lamp.scale, paint, intensity: 85_000.0, range: 11.0, ..Default::default() });
            }
        } else {
            // Street lamps everywhere else light their pools once the sun is down.
            let lamps: Vec<_> = world.props.iter().filter(|prop| prop.kind == PropKind::Lamp).map(|p| (p.pos, p.scale)).collect();
            for (pos, scale) in lamps {
                world.lights.push(MapLight { at: pos + Vec3::Y * 2.8 * scale, paint: Paint::Spark, intensity: 70_000.0, range: 12.0, dusk: true, ..Default::default() });
            }
        }
        world.settle_lights(&mut rng.fork());
        for (town, at, reach) in towns {
            world.annex(town, at, reach);
        }
        if matches!(recipe.layout, Layout::Battlefield | Layout::BrokenCoast) {
            world.motor_pools();
        }
        if recipe.layout.is_great() || recipe.layout.is_wild() {
            for guest in world.theatre_guests() {
                world.seat(guest);
            }
        }
        if recipe.layout.is_wild() {
            // (Built with a battlefield's tools, but nothing here is one. What lay or grew where
            // something was then built is taken away.)
            let built: Vec<Aabb> = world.blocks.iter().filter(|b| b.solid).map(|b| b.aabb).collect();
            let under = |foot: Vec3, own: Aabb| built.iter().any(|b| b.top() > foot.y + 0.45 && b.overlaps(&own));
            world.props.retain(|p| p.solid_half().is_none_or(|half| !under(p.pos, Aabb::new(p.pos + Vec3::Y * half.y, half - 0.05))));
            world.clutter.retain(|c| !under(c.pos, Aabb::new(c.center(), c.half() - 0.05).turned(c.yaw)));
            world.places = world.war.take().map(|war| war.points).unwrap_or_default();
        }
        world
    }

    /// Nothing at all, not even ground.
    fn bare(recipe: WorldRecipe) -> World {
        World {
            drawn: Default::default(),
            recipe,
            water: WATER_LEVEL,
            islands: Vec::new(),
            props: Vec::new(),
            blocks: Vec::new(),
            roofs: Vec::new(),
            ramps: Vec::new(),
            deposits: Vec::new(),
            landings: Vec::new(),
            core: Vec2::ZERO,
            spawn: Vec2::new(0.0, 6.0),
            pads: Vec::new(),
            team_spawns: [Vec::new(), Vec::new()],
            spawn_volumes: Vec::new(),
            raised_spawns: Vec::new(),
            lights: Vec::new(),
            side: 0,
            heights: Vec::new(),
            peak: 60.0,
            land: None,
            rock: Vec::new(),
            coarse: Vec::new(),
            doors: Vec::new(),
            windows: Vec::new(),
            ladders: Vec::new(),
            horde: None,
            war: None,
            grass: Vec::new(),
            thickets: 0..0,
            fountain: None,
            flames: Vec::new(),
            flags: Vec::new(),
            clutter: Vec::new(),
            waypoints: Vec::new(),
            places: Vec::new(),
            theme: match recipe.layout {
                Layout::Town => Some(Theme::from_seed(recipe.seed)),
                Layout::Metropolis => Some(Theme::Metropolis),
                _ => None,
            },
            landing_zones: Vec::new(),
            areas: Vec::new(),
            street_items: Vec::new(),
            arena: recipe.arena(),
            style: shapes::Style::default(),
            roads: Vec::new(),
            lanes: Vec::new(),
            painted: 0,
            thresholds: Vec::new(),
            paving: Vec::new(),
            flats: Vec::new(),
            furniture: Vec::new(),
            furniture_dressing: Vec::new(),
            rooms: Vec::new(),
            dressing: Vec::new(),
            street_spots: Vec::new(),
        }
    }

    /// Puts everything within `reach` of another map's middle into this one, its middle at `by`.
    /// (The ground under it has to be the same already.)
    fn annex(&mut self, mut other: World, by: Vec2, reach: f32) {
        let d = Vec3::new(by.x, 0.0, by.y);
        let inside = |p: Vec3| p.x.abs() < reach && p.z.abs() < reach;
        let (blocks, dressing) = (self.blocks.len(), self.dressing.len());
        let shift = |b: Aabb| Aabb { center: b.center + d, ..b };
        // (Kept whole when furniture has still to be found again by its place in the list.)
        let whole = reach == f32::INFINITY;
        self.blocks.extend(other.blocks.iter().filter(|b| whole || inside(b.aabb.center)).map(|b| Block { aabb: shift(b.aabb), ..*b }));
        self.dressing.extend(other.dressing.drain(..).filter(|p| whole || inside(p.pos)).map(|p| Part { pos: p.pos + d, ..p }));
        if whole {
            self.furniture.extend(other.furniture.iter().map(|r| r.start + blocks..r.end + blocks));
            self.furniture_dressing.extend(other.furniture_dressing.iter().map(|r| r.start + dressing..r.end + dressing));
        }
        self.props.extend(other.props.iter().filter(|p| inside(p.pos)).map(|p| Prop { pos: p.pos + d, ..*p }));
        self.roofs.extend(other.roofs.drain(..).filter(|h| h.points.iter().all(|p| inside(*p))).map(|mut h| {
            h.points.iter_mut().for_each(|p| *p += d);
            h
        }));
        self.ramps.extend(other.ramps.drain(..).map(|mut r| {
            r.min += by;
            r.max += by;
            r.planes.iter_mut().for_each(|p| p.z -= p.x * by.x + p.y * by.y);
            r
        }));
        self.paving.extend(other.paving.iter().filter(|(_, t)| t.iter().all(|p| inside(*p))).map(|(paint, t)| (*paint, t.map(|p| p + d))));
        self.lights.extend(other.lights.iter().filter(|l| inside(l.at)).map(|l| MapLight { at: l.at + d, ..*l }));
        self.doors.extend(other.doors.iter().map(|x| DoorSpec { center: x.center + d, ..*x }));
        self.ladders.extend(other.ladders.iter().map(|l| Ladder { foot: l.foot + d, ..*l }));
        self.grass.extend(other.grass.iter().filter(|p| inside(**p)).map(|p| *p + d));
        self.flames.extend(other.flames.iter().map(|p| *p + d));
        self.flags.extend(other.flags.iter().map(|p| *p + d));
        self.landing_zones.extend(other.landing_zones.iter().map(|p| *p + d));
        if self.fountain.is_none() {
            self.fountain = other.fountain.map(|p| p + d);
        }
        self.waypoints.extend(other.waypoints.iter().filter(|p| inside(**p)).map(|p| *p + d));
        // A parked car keeps its own windows.
        let mut moved = std::collections::HashMap::new();
        for (i, c) in other.clutter.iter().enumerate().filter(|(_, c)| inside(c.pos)) {
            moved.insert(i as u16, self.clutter.len() as u16);
            self.clutter.push(Clutter { pos: c.pos + d, ..*c });
        }
        self.windows.extend(other.windows.iter().filter_map(|w| {
            let vehicle = match w.vehicle {
                Some(i) => Some(*moved.get(&i)?),
                None => None,
            };
            Some(WindowSpec { center: w.center + d, vehicle, ..*w })
        }));
        self.areas.extend(other.areas.iter().map(|a| Area { lo: a.lo + by, hi: a.hi + by, kind: a.kind }));
        self.street_items.extend(other.street_items.iter().filter(|i| i.1.abs().max_element() < reach).map(|(kind, p, r)| (*kind, *p + by, *r)));
        self.thresholds.extend(other.thresholds.iter().map(|(p, open)| (*p + d, *open)));
        self.rooms.append(&mut other.rooms);
        self.roads.extend(other.roads.iter().map(|(a, b, w)| (*a + by, *b + by, *w)));
        self.lanes.extend(other.lanes.iter().map(|l| paving::Lane { a: l.a + by, b: l.b + by, ..*l }));
        if let (Some(war), Some(more)) = (&mut self.war, other.war.take()) {
            war.pads.extend(more.pads.into_iter().map(|p| battlefield::VehiclePad { at: p.at + by, ..p }));
            war.points.extend(more.points.into_iter().map(|(name, p)| (name, p + by)));
        }
        if whole {
            for (mine, theirs) in self.team_spawns.iter_mut().zip(&other.team_spawns) {
                mine.extend(theirs.iter().map(|p| *p + by));
            }
        }
    }

    /// An empty stretch of this map's ground to build one thing on, with `at` as its middle.
    fn plot(&self, layout: Layout, at: Vec2, half: f32) -> World {
        let recipe = WorldRecipe { layout, half_extent: half, ..self.recipe };
        let side = (2.0 * half / recipe.cell).round() as usize + 1;
        let heights = (0..side * side).map(|i| self.height((i % side) as f32 * recipe.cell - half + at.x, (i / side) as f32 * recipe.cell - half + at.y)).collect();
        World { recipe, side, heights, arena: half, war: self.war.as_ref().map(|_| Default::default()), roads: self.roads.iter().map(|(a, b, w)| (*a - at, *b - at, *w)).collect(), ..World::bare(recipe) }
    }

    /// Draws the open country in bigger squares where nothing is lost by it (`slack`: how many times
    /// what goes unseen may be lost; `plain` says how
    /// many cells at a time a spot may be drawn in), and levels it to just what is drawn.
    fn simplify(&mut self, slack: f32, plain: impl Fn(Vec2) -> u8) {
        const N: usize = land::COARSE;
        let (cell, half, side) = (self.recipe.cell, self.recipe.half_extent, self.side);
        let blocks = (side - 1) / N;
        self.coarse = vec![1; blocks * blocks];
        for step in [4usize, 2] {
            for (bx, bz) in (0..blocks * blocks).map(|i| (i % blocks, i / blocks)) {
                let at = |dx: usize, dz: usize| Vec2::new((bx * N + dx) as f32 * cell - half, (bz * N + dz) as f32 * cell - half);
                let least = [(0, 0), (N, 0), (0, N), (N, N), (N / 2, N / 2)].into_iter().map(|(x, z)| plain(at(x, z))).min().unwrap_or(1);
                if self.coarse[bz * blocks + bx] != 1 || (least as usize) < step {
                    continue;
                }
                let level = |heights: &[f32], dx: usize, dz: usize| {
                    let (qx, qz) = ((dx / step).min(N / step - 1) * step, (dz / step).min(N / step - 1) * step);
                    let h = |x: usize, z: usize| heights[(bz * N + z) * side + bx * N + x];
                    let (a, b, c, d) = (h(qx, qz), h(qx + step, qz), h(qx, qz + step), h(qx + step, qz + step));
                    let (u, v) = ((dx - qx) as f32 / step as f32, (dz - qz) as f32 / step as f32);
                    if u + v <= 1.0 { a + (b - a) * u + (c - a) * v } else { d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v) }
                };
                let spots = || (0..=N).flat_map(|dz| (0..=N).map(move |dx| (dx, dz)));
                let off = spots().map(|(dx, dz)| (level(&self.heights, dx, dz) - self.heights[(bz * N + dz) * side + bx * N + dx]).abs()).fold(0.0, f32::max);
                if off > 0.012 * slack * (step * step) as f32 * if least == 8 { 9.0 } else { 1.0 } {
                    continue;
                }
                self.coarse[bz * blocks + bx] = step as u8;
                for (dx, dz) in spots() {
                    let y = level(&self.heights, dx, dz);
                    self.heights[(bz * N + dz) * side + bx * N + dx] = y;
                }
            }
        }
    }

    /// Gives every light its behaviour: the steady ones take the map's mood, a few street
    /// lamps and office tubes are on their way out, and the strong ones are key lights.
    fn settle_lights(&mut self, rng: &mut Rng) {
        let mood = crate::lighting::mood(self.recipe.layout);
        for light in &mut self.lights {
            if light.flicker == crate::lighting::Flicker::Steady {
                light.flicker = mood;
                if mood == crate::lighting::Flicker::Steady && rng.chance(0.08) {
                    light.flicker = crate::lighting::Flicker::Failing;
                }
            }
            light.key |= light.intensity >= 60_000.0 && light.range >= 8.0;
        }
    }

    /// Every parked car gets its windows: panes like any window's, that shots and blasts shatter.
    fn glaze_cars(&mut self) {
        if self.horde.is_some() {
            return;
        }
        for (index, car) in self.clutter.iter().enumerate().filter(|(_, c)| c.kind == ClutterKind::Car) {
            for (at, along_x, width, height) in CAR_WINDOWS {
                let local = Vec3::from(at);
                // Turned a quarter (as the client turns its model): local x runs along world z.
                let (offset, along_x) = if car.turned { (Vec3::new(local.z, local.y, -local.x), !along_x) } else { (local, along_x) };
                self.windows.push(WindowSpec { center: about(car.pos, car.pos + offset, car.yaw), along_x, width, height, vehicle: Some(index as u16), yaw: car.yaw });
            }
        }
    }

    /// Analytic terrain function; sampled once into the grid.
    fn raw_height(&self, x: f32, z: f32) -> f32 {
        let seed = self.recipe.seed;
        let p = Vec2::new(x, z);
        match self.recipe.layout {
            Layout::Town | Layout::Metropolis => return self.themed_height(x, z),
            Layout::Mountainside => return self.mountain_height(x, z),
            layout if layout.is_country() => return battlefield::height(layout, x, z),
            Layout::ProvingField | Layout::Hangar | Layout::Meadow => return self.canvas_height(x, z),
            Layout::OpenSea => return SEABED,
            Layout::OfficeTower | Layout::SpaceStation | Layout::TrainStation | Layout::TrainStationSmall | Layout::TrainStationLarge => return self.square_land(x, z),
            Layout::Shipyard | Layout::ShipyardSmall | Layout::ShipyardLarge => return self.shipyard_height(x, z),
            Layout::CinderWorks | Layout::Blackfen | Layout::Necropolis | Layout::Hospital | Layout::Isle | Layout::HollowFair | Layout::WhiteoutLodge => return zombie_maps::ground(self.recipe.layout),
            _ => {}
        }
        let mut best = SEABED + 0.25 * noise::fbm(seed ^ 0xbed, x * 0.03, z * 0.03, 2);
        for (index, island) in self.islands.iter().enumerate() {
            let d = p - island.center;
            let (r, theta) = (d.length(), d.y.atan2(d.x));
            let edge = island.radius * (1.0 + 0.085 * (theta * 3.0 + island.phase[0]).sin() + 0.05 * (theta * 5.0 + island.phase[1]).cos());
            let shore = ((edge - r) / island.falloff).clamp(-1.0, 1.0);
            if self.recipe.layout.is_town() {
                // Towns sit on a nearly flat plateau so streets read as streets.
                best = best.max(shore * (1.35 + 0.12 * noise::value(seed ^ 0x70, x * 0.09, z * 0.09)) - 0.15);
                continue;
            }
            let mut relief = 0.55 * noise::fbm(seed ^ 0x51ab, x * 0.07, z * 0.07, 3) + 0.25 * noise::value(seed ^ 0x77, x * 0.21, z * 0.21);
            if index == 0 {
                // One landmark hill, and a flat plateau for the base.
                relief += 3.6 * (-((x + 19.0).powi(2) + (z + 15.0).powi(2)) / 210.0).exp();
                relief *= ((r - BASE_RADIUS + 3.0) / 9.0).clamp(0.0, 1.0);
            } else {
                relief += 1.4 * (-(r * r) / (island.radius * island.radius * 0.3)).exp();
            }
            best = best.max(shore * (1.25 + relief.max(-0.6)) - 0.15);
            if index > 0 {
                // Sandbar back to the home island: walkable at low water.
                let along = island.center.normalize();
                let t = p.dot(along).clamp(0.0, island.center.length());
                let offset = (p - along * t).length() + 1.5 * noise::value(seed ^ 0xca5e, x * 0.11, z * 0.11);
                let ridge = ((4.5 - offset) / 3.5).clamp(0.0, 1.0);
                best = best.max(SEABED + ridge * (-SEABED - 0.38));
            }
        }
        best
    }

    /// Everything of the map as it is drawn: a part per block, in order, then the dressing,
    /// with no two faces of different paint in one plane (see [`crate::flush`]). Worked out
    /// once; the background loader does it before the map is needed.
    pub fn drawn(&self) -> &[Part] {
        self.drawn.get_or_init(|| {
            let mut parts: Vec<Part> = self.drawn_blocks().chain(self.dressing.iter().copied()).collect();
            crate::flush::separate(&mut parts, crate::flush::WORLD_GAP);
            parts
        })
    }

    /// Every block as the box drawn for it, in order. (Hidden ones are there as specks, so
    /// the order holds and nothing makes way for them.)
    fn drawn_blocks(&self) -> impl Iterator<Item = Part> + '_ {
        self.blocks.iter().map(|b| {
            let drawn = b.drawn();
            Part { shape: crate::model::Shape::Cube, paint: b.paint, pos: drawn.center, size: if b.hidden { Vec3::ZERO } else { drawn.half * 2.0 }, rot: if drawn.yaw == 0.0 { glam::Quat::IDENTITY } else { glam::Quat::from_rotation_y(drawn.yaw) }, anim: crate::model::Anim::None }
        })
    }

    /// Every road, path and pavement laid on the map.
    pub fn lanes(&self) -> &[Lane] {
        &self.lanes
    }

    /// Is `p` within `margin` of a set-aside [`Area`]?
    pub(crate) fn in_area(&self, p: Vec2, margin: f32) -> bool {
        self.areas.iter().any(|a| a.contains(p, margin))
    }

    /// Is a disc at `p` (radius `r`) on a road or path (pavements do not count)?
    pub fn on_lane(&self, p: Vec2, r: f32) -> bool {
        self.lanes.iter().any(|l| !l.pavement() && l.covers(p, r, 0.05))
    }

    /// The places worth holding, wherever the map has names for them: what they are called and
    /// where they are.
    pub fn points(&self) -> &[(&'static str, Vec2)] {
        self.war.as_ref().map_or(&self.places, |war| &war.points)
    }

    /// Ground height, interpolated exactly like the rendered triangles.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.lerp(&self.heights, x, z, |ix, iz| self.leans(ix, iz))
    }

    /// Which way the square of ground at this point is cut in two: `false` from its far left to its
    /// near right, `true` the other way. Along the slope, not over it, or every bank that runs
    /// aslant would have teeth like a saw. (Squares levelled with their neighbours are cut alike.)
    fn leans(&self, ix: usize, iz: usize) -> bool {
        /// How much steeper the usual cut has to be before the other is taken (m).
        const ENOUGH: f32 = 0.04;
        let blocks = (self.side - 1) / land::COARSE;
        let (bx, bz) = (ix / land::COARSE, iz / land::COARSE);
        if bx < blocks && bz < blocks && self.coarse.get(bz * blocks + bx).is_some_and(|k| *k != 1) {
            return false;
        }
        let h = |dx: usize, dz: usize| self.heights[(iz + dz) * self.side + ix + dx];
        (h(0, 0) - h(1, 1)).abs() + ENOUGH < (h(1, 0) - h(0, 1)).abs()
    }

    /// A value kept at every ground point, at (x, z); `leans` says how a square is cut in two
    /// (see [`World::leans`]).
    fn lerp(&self, values: &[f32], x: f32, z: f32, leans: impl Fn(usize, usize) -> bool) -> f32 {
        let (cell, half) = (self.recipe.cell, self.recipe.half_extent);
        let max = (self.side - 2) as f32;
        let (gx, gz) = (((x + half) / cell).clamp(0.0, max + 0.9999), ((z + half) / cell).clamp(0.0, max + 0.9999));
        let (ix, iz) = (gx.floor() as usize, gz.floor() as usize);
        let (u, v) = (gx - ix as f32, gz - iz as f32);
        let at = |dx: usize, dz: usize| values[(iz + dz) * self.side + ix + dx];
        let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
        if leans(ix, iz) {
            return if v <= u { a + (b - a) * u + (d - b) * v } else { a + (c - a) * v + (d - c) * u };
        }
        if u + v <= 1.0 { a + (b - a) * u + (c - a) * v } else { d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v) }
    }

    /// Every collision box on the map: solid architecture plus props.
    pub fn solids(&self) -> impl Iterator<Item = Aabb> + '_ {
        self.surfaces().map(|(aabb, _)| aabb)
    }

    pub fn surfaces(&self) -> impl Iterator<Item = (Aabb, Material)> + '_ {
        let architecture = self.blocks.iter().filter(|b| b.solid).map(|b| (b.aabb, Material::from_paint(b.paint)));
        let props = self.props.iter().filter_map(|p| {
            let half = p.solid_half()?;
            let material = match p.kind {
                PropKind::Palm | PropKind::Tree | PropKind::Pine | PropKind::Bare | PropKind::Mushroom | PropKind::Crate => Material::Wood,
                PropKind::Pylon | PropKind::Lamp => Material::Metal,
                PropKind::Bush => Material::Vegetation,
                PropKind::Rock | PropKind::Ruin => Material::Masonry,
            };
            // (Boxes and walls stand as they are turned; round things need no turning.)
            let yaw = if matches!(p.kind, PropKind::Crate | PropKind::Ruin) { p.yaw } else { 0.0 };
            Some((Aabb::new(p.pos + Vec3::Y * half.y, half).turned(yaw), material))
        });
        architecture.chain(props)
    }

    /// Static collision for the whole map: [`Self::solids`] and the roof [`Self::ramps`].
    pub fn statics(&self) -> StaticWorld {
        let mut statics = StaticWorld::new(self.recipe.half_extent);
        for (aabb, material) in self.surfaces() {
            statics.add_surface(aabb, material);
        }
        for ramp in &self.ramps {
            statics.add_ramp(ramp.clone());
        }
        statics
    }

    /// Leaves that hide what is behind them (but stop no bullets): tree crowns and bushes,
    /// as spheres (centre, radius).
    pub fn foliage(&self) -> Vec<(Vec3, f32)> {
        self.props
            .iter()
            .filter_map(|p| match p.kind {
                PropKind::Tree => Some((p.pos + Vec3::Y * p.scale * 0.9, p.scale * 0.42)),
                PropKind::Pine => Some((p.pos + Vec3::Y * p.scale * 0.5, p.scale * 0.2)),
                PropKind::Bush => Some((p.pos + Vec3::Y * 0.45 * p.scale, 0.65 * p.scale)),
                _ => None,
            })
            .collect()
    }

    /// The surface of the lava at `p`, if there is any: whoever is below it burns.
    pub fn molten(&self, p: Vec2) -> Option<f32> {
        battlefield::molten(self.recipe.layout, p)
    }

    pub fn ground(&self, x: f32, z: f32) -> Vec3 {
        Vec3::new(x, self.height(x, z), z)
    }

    pub fn spawn_feet(&self, at: Vec2) -> Vec3 {
        if let Some(own) = self.raised_spawns.iter().find(|p| Vec2::new(p.x, p.z).distance_squared(at) < 1e-3) {
            return *own;
        }
        let floor = self.spawn_volumes.iter().find_map(|volume| {
            let (min, max) = (volume.min(), volume.max());
            (at.cmpge(Vec2::new(min.x, min.z)).all() && at.cmple(Vec2::new(max.x, max.z)).all()).then_some(min.y)
        });
        Vec3::new(at.x, floor.unwrap_or_else(|| self.height(at.x, at.y)), at.y)
    }

    pub fn allows_spawn(&self, feet: Vec3, headroom: f32) -> bool {
        self.in_bounds(feet.x, feet.z) && (self.spawn_volumes.is_empty() || self.spawn_volumes.iter().any(|volume| {
            feet.cmpge(volume.min() - Vec3::Y * 0.02).all() && (feet + Vec3::Y * headroom).cmple(volume.max()).all()
        }))
    }

    /// Which way the nearest shore lies from out in deep water, as the bed of it rises.
    pub fn ashore(&self, p: Vec2) -> Vec2 {
        const FAR: f32 = 5.0;
        // (The great islands have rocks and coves off their shores: straight to the nearest land.)
        if self.offshore(p) > 0.0 {
            const WAYS: usize = 16;
            let dry = |way: Vec2, far: f32| self.offshore(p + way * far) == 0.0;
            // Of the ways that lead ashore, the shortest.
            let land = [3.0, 6.0, 12.0, 24.0, 48.0, 90.0, 160.0, 260.0, 400.0f32].into_iter().find_map(|far| {
                (0..WAYS)
                    .map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / WAYS as f32))
                    .filter(|way| dry(*way, far))
                    .map(|way| {
                        let (mut wet, mut land) = (0.0, far);
                        for _ in 0..5 {
                            let middle = (wet + land) * 0.5;
                            if dry(way, middle) { land = middle } else { wet = middle }
                        }
                        (land, way)
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, way)| way)
            });
            return land.unwrap_or(-p.normalize_or_zero());
        }
        let bed = |d: Vec2| self.height(p.x + d.x, p.y + d.y);
        let rise = Vec2::new(bed(Vec2::X * FAR) - bed(Vec2::NEG_X * FAR), bed(Vec2::Y * FAR) - bed(Vec2::NEG_Y * FAR));
        if rise.length() > 0.12 { rise.normalize() } else { -p.normalize_or_zero() }
    }

    /// How far out from the shore of a great battlefield `p` is (0 ashore, and on other maps).
    pub fn offshore(&self, p: Vec2) -> f32 {
        if self.recipe.layout.is_great() { battlefield::offshore(self.recipe.layout, p) } else { 0.0 }
    }

    /// How much of the open sea's surf reaches the water here: none up a river or on a lake,
    /// little over a harbour's wide shallows.
    pub fn surf(&self, x: f32, z: f32) -> f32 {
        let p = Vec2::new(x, z);
        match self.recipe.layout {
            l if l.is_country() => battlefield::surf(l, p),
            // An atoll's lagoon only laps at its beaches.
            Layout::Archipelago => 0.8,
            // Brooks and ponds, and then the sea round the island.
            _ => ((p.length() - self.recipe.main_radius + 12.0) / 10.0).clamp(0.0, 1.0),
        }
    }

    pub fn in_bounds(&self, x: f32, z: f32) -> bool {
        let limit = self.recipe.half_extent - 4.0;
        x.abs() < limit && z.abs() < limit
    }

    /// Can a walking character stand here? (Sea creatures ignore this.)
    pub fn walkable(&self, x: f32, z: f32) -> bool {
        self.in_bounds(x, z) && self.height(x, z) >= self.water - WADE_DEPTH
    }

    /// Distance along a ray until it dips below the terrain, or `max`.
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32) -> f32 {
        // Fine steps close by, coarser far out (rounds now fly hundreds of metres), and done
        // as soon as a rising ray is above any terrain there could be.
        let mut d = 0.2;
        while d < max {
            let p = origin + dir * d;
            let ground = self.height(p.x, p.z);
            if p.y <= ground {
                return d;
            }
            if dir.y >= 0.0 && p.y > self.peak {
                return max;
            }
            d += (0.3 + d * 0.012).min((p.y - ground).max(0.3));
        }
        max
    }

    fn scatter(&mut self, rng: &mut Rng) {
        let look = self.recipe.biome.look();
        let clear_of_base = |p: Vec2| p.length() > BASE_RADIUS + 3.0;

        // Ore: iron near home, copper further out, aether only on the islets.
        let home = self.islands[0];
        for i in 0..9 {
            let ore = if i < 6 { Ore::Iron } else { Ore::Copper };
            self.place_deposit(rng, home, if ore == Ore::Iron { (19.0, 34.0) } else { (30.0, 40.0) }, ore);
        }
        for index in 1..self.islands.len() {
            let island = self.islands[index];
            for i in 0..4 {
                let ore = match (index + i) % 4 {
                    0 => Ore::Iron,
                    1 | 2 => Ore::Copper,
                    _ => Ore::Aether,
                };
                self.place_deposit(rng, island, (2.0, island.radius * 0.6), ore);
            }
            self.place_deposit(rng, island, (0.0, 4.0), Ore::Aether);
        }

        let islands = self.islands.clone();
        let place = |world: &mut World, rng: &mut Rng, kind: PropKind, count: usize, min_height: f32, scale: (f32, f32)| {
            for _ in 0..count {
                let island = islands[if rng.chance(0.55) { 0 } else { rng.below(islands.len()) }];
                let p = island.center + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(0.0, island.radius * 0.93);
                let y = world.height(p.x, p.y);
                let crowded = world.deposits.iter().any(|d| Vec2::new(d.pos.x, d.pos.z).distance(p) < 3.5);
                if y < min_height || !clear_of_base(p) || crowded || (p.x.abs() < 4.0 && p.y > 0.0 && p.y < 30.0) {
                    continue;
                }
                world.props.push(Prop { kind, pos: Vec3::new(p.x, y, p.y), yaw: rng.range(0.0, TAU), scale: rng.range(scale.0, scale.1) });
            }
        };
        place(self, rng, PropKind::Palm, look.palms, 0.36, (2.8, 5.1));
        place(self, rng, PropKind::Rock, 70, 0.15, (0.4, 1.7));
        place(self, rng, PropKind::Ruin, look.ruins, 0.4, (0.8, 1.3));
        place(self, rng, PropKind::Pylon, look.ruins / 3, 0.4, (0.8, 1.4));
        place(self, rng, PropKind::Crate, 10, 0.4, (1.0, 1.0));

        // Landing points: a ring just off the home island's beach.
        for i in 0..20 {
            let dir = Vec2::from_angle(TAU * i as f32 / 20.0);
            let mut r = home.radius * 0.7;
            while r < home.radius + 30.0 && self.height(dir.x * r, dir.y * r) > self.water - 0.55 {
                r += 1.0;
            }
            self.landings.push(dir * (r + 3.0));
        }
    }

    /// A street grid of enterable buildings, cover in the lanes, and a base on each side.
    fn build_town(&mut self, rng: &mut Rng) {
        match self.recipe.layout {
            Layout::Crossroads => self.crossroads(rng),
            Layout::Dockyard => self.dockyard(rng),
            Layout::SmallTown | Layout::MediumTown => self.random_lots(rng),
            Layout::ProvingField | Layout::Hangar | Layout::OpenSea | Layout::Meadow => return self.canvas(),
            Layout::OfficeTower => return self.office_tower(rng),
            Layout::SpaceStation => return self.space_station(rng),
            Layout::Mountainside => return self.mountainside(rng),
            Layout::Battlefield => return self.battlefield(rng),
            Layout::BrokenCoast => return self.broken_coast(rng),
            layout if layout.is_great() || layout.is_wild() => return self.theatre(rng),
            Layout::CinderWorks => return self.cinder_works(rng),
            Layout::Blackfen => return self.blackfen(rng),
            Layout::Necropolis => return self.necropolis(rng),
            Layout::Hospital => return self.hospital(rng),
            Layout::Isle => return self.isle(rng),
            Layout::HollowFair => return self.hollow_fair(rng),
            Layout::WhiteoutLodge => return self.whiteout_lodge(rng),
            Layout::Shipyard | Layout::ShipyardSmall | Layout::ShipyardLarge => return self.shipyard(rng),
            Layout::TrainStation | Layout::TrainStationSmall | Layout::TrainStationLarge => return self.train_station(rng),
            _ => return self.themed_town(rng),
        }
        self.finish_town(rng);
    }

    /// The street-grid towns: lots [`LOT`] apart, `n` either side of an open plaza in the
    /// middle, and the town's scale (1 for the small town and the compact fixed maps).
    fn grid(&self) -> (i32, f32) {
        if self.recipe.layout == Layout::MediumTown { (3, MEDIUM_TOWN_SCALE) } else { (2, 1.0) }
    }

    /// The random street-grid town: a square of lots round an open plaza - courtyards, pairs
    /// of narrow houses with an alley between, and bigger blocks of up to three storeys.
    fn random_lots(&mut self, rng: &mut Rng) {
        let (n, _) = self.grid();
        for gx in -n..=n {
            for gz in -n..=n {
                if (gx, gz) == (0, 0) {
                    continue; // The plaza stays open.
                }
                let center = Vec2::new(gx as f32 * LOT, gz as f32 * LOT);
                let roll = rng.unit();
                if roll < 0.12 {
                    self.courtyard(rng, center);
                } else if roll < 0.42 {
                    // Two narrow houses with an alley between them.
                    for side in [-1.0, 1.0] {
                        let half = Vec2::new(rng.range(3.6, 6.2), rng.range(2.9, 3.4));
                        let at = center + Vec2::new(rng.range(-0.8, 0.8), side * 4.2);
                        self.building(rng, at, half, 1);
                    }
                } else {
                    let half = Vec2::new(rng.range(4.4, 6.6), rng.range(4.2, 6.6));
                    let floors = if half.x > 5.6 && half.y > 5.0 && rng.chance(0.4) {
                        3
                    } else if rng.chance(0.55) {
                        2
                    } else {
                        1
                    };
                    let at = center + Vec2::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
                    self.building(rng, at, half, floors);
                }
            }
        }
    }

    /// Fixed map: three lanes. North alley (z = 24): two rows of tight two-storey houses.
    /// Main street (z = 0): the plaza and fountain, parked cars. South market (z = -26): open,
    /// low walls, overwatched by a three-storey tower. Cross streets at x = -31, 0, 31.
    fn crossroads(&mut self, rng: &mut Rng) {
        let blocks = [-42.0, -15.5, 15.5, 42.0];
        for (i, x) in blocks.into_iter().enumerate() {
            let inner = i == 1 || i == 2;
            // Between main street and the alley, and on the alley's far side.
            self.building(rng, Vec2::new(x, 10.5), Vec2::new(if inner { 7.5 } else { 6.0 }, 4.2), 2);
            self.building(rng, Vec2::new(x, 32.0), Vec2::new(6.0, 4.0), if inner { 2 } else { 1 });
            // Between main street and the market.
            self.building(rng, Vec2::new(x, -11.0), Vec2::new(if inner { 7.0 } else { 6.0 }, 3.6), 1);
        }
        // The tower over the market, and quieter blocks at the back.
        self.building(rng, Vec2::new(0.0, -38.0), Vec2::new(6.2, 5.6), 3);
        for x in [-40.0, -20.0, 20.0, 40.0] {
            self.building(rng, Vec2::new(x, -44.0), Vec2::new(5.5, 4.5), if x.abs() < 30.0 { 2 } else { 1 });
            self.building(rng, Vec2::new(x, 47.0), Vec2::new(5.5, 4.0), 1);
        }
        // Market stalls: low courtyard walls along the south lane.
        for x in [-36.0, -12.0, 12.0, 36.0] {
            self.courtyard(rng, Vec2::new(x, -26.0));
        }
        for (x, z) in [(-28.0, 54.0), (28.0, 54.0), (-31.0, -51.0), (31.0, -51.0)] {
            self.waiting_shelter(x, z);
        }
        for x in [-11.5, 11.5] {
            let g = self.height(x, -4.6);
            self.decor(Aabb::new(Vec3::new(x, g + 2.2, -4.6), Vec3::new(1.4, 0.42, 0.05)), Paint::Teal);
            self.decor(Aabb::new(Vec3::new(x, g + 1.84, -4.54), Vec3::new(1.3, 0.08, 0.018)), Paint::Gold);
            self.decor(Aabb::new(Vec3::new(x, g + 0.92, -4.6), Vec3::new(0.06, 1.0, 0.06)), Paint::Iron);
        }
    }

    /// Fixed map: a container yard around a warehouse, with offices on the flanks.
    fn dockyard(&mut self, rng: &mut Rng) {
        // The warehouse: a big single hall in the middle.
        self.building(rng, Vec2::new(0.0, 0.0), Vec2::new(11.0, 8.0), 1);
        // Offices for overwatch.
        for (x, z) in [(-34.0, 22.0), (34.0, -22.0), (-34.0, -24.0), (34.0, 24.0)] {
            self.building(rng, Vec2::new(x, z), Vec2::new(6.0, 5.0), 2);
        }
        // Containers: rows that make corridors, some stacked two high.
        let container = |world: &mut World, at: Vec2, along_x: bool, high: bool, rng: &mut Rng| world.container(rng, at, along_x, if high { 2 } else { 1 });
        for (x, z0, z1) in [(-18.0, -40.0, -14.0), (-18.0, 14.0, 40.0), (18.0, -40.0, -14.0), (18.0, 14.0, 40.0)] {
            let mut z = z0;
            while z < z1 {
                let high = rng.chance(0.4);
                container(self, Vec2::new(x, z), false, high, rng);
                z += 6.6 + if rng.chance(0.3) { 3.0 } else { 0.0 };
            }
        }
        for (x0, x1, z) in [(-46.0, -24.0, -34.0), (-46.0, -24.0, 36.0), (24.0, 46.0, -34.0), (24.0, 46.0, 36.0), (-12.0, 12.0, 26.0), (-12.0, 12.0, -26.0)] {
            let mut x = x0;
            while x < x1 {
                let high = rng.chance(0.3);
                container(self, Vec2::new(x, z), true, high, rng);
                x += 6.6 + if rng.chance(0.35) { 3.2 } else { 0.0 };
            }
        }
        // Loose single containers for cover in the open.
        for (x, z, along) in [(-30.0, 6.0, false), (30.0, -6.0, false), (-8.0, 14.0, true), (8.0, -14.0, true)] {
            container(self, Vec2::new(x, z), along, false, rng);
        }
        for x in [-25.0, 25.0] {
            for z in [-9.0, -5.0, -1.0, 3.0, 7.0, 11.0] {
                let g = self.height(x, z);
                self.decor(Aabb::new(Vec3::new(x, g + 0.035, z), Vec3::new(0.12, 0.025, 1.28)), Paint::Gold);
            }
            let g = self.height(x, 12.0);
            self.decor(Aabb::new(Vec3::new(x, g + 1.4, 12.0), Vec3::new(0.09, 1.4, 0.09)), Paint::Steel);
            self.decor(Aabb::new(Vec3::new(x, g + 2.9, 12.0), Vec3::new(0.42, 0.13, 0.18)), Paint::Glow);
            self.lights.push(MapLight { at: Vec3::new(x, g + 2.7, 12.0), paint: Paint::Spark, intensity: 92_000.0, range: 10.0, ..Default::default() });
        }
        for (x, z) in [(-46.0, -49.0), (-26.0, 46.0), (28.0, -47.0), (46.0, 49.0)] {
            self.freight_pallet(x, z, Paint::Rust);
        }
    }

    /// Everything a town needs whatever its layout: cover, the square, clutter, greenery, bases.
    fn finish_town(&mut self, rng: &mut Rng) {
        // Everything below is laid out for the small island; the medium town spreads it out.
        let (_, s) = self.grid();
        let area = (s * s).round() as usize;
        // Cover in the streets and the plaza.
        for i in 0..80 * area {
            let p = Vec2::new(rng.range(-60.0, 60.0), rng.range(-58.0, 58.0)) * s;
            // The plaza's fountain goes in the middle afterwards, and the bases' sandbags.
            let base_front = (p.x.abs() - 50.0 * s).abs() < 2.5 && p.y.abs() < 13.0;
            if self.occupied(p, 1.6) || p.x.abs() > 54.0 * s || base_front || (self.recipe.layout != Layout::Dockyard && p.length() < 6.0) {
                continue;
            }
            let kind = match i % 5 {
                0 | 1 => PropKind::Crate,
                2 => PropKind::Ruin,
                3 => PropKind::Rock,
                _ => PropKind::Pylon,
            };
            let scale = match kind {
                PropKind::Ruin => rng.range(0.6, 0.8),
                PropKind::Rock => rng.range(0.8, 1.3),
                PropKind::Pylon => rng.range(0.7, 1.0),
                _ => 1.0,
            };
            // Boxy cover stays axis-aligned to match its collision box.
            // Rocks turn only in quarter turns so their box still matches what is drawn.
            let yaw = if matches!(kind, PropKind::Rock) { rng.below(4) as f32 * std::f32::consts::FRAC_PI_2 } else { 0.0 };
            self.props.push(Prop { kind, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), yaw, scale });
        }
        // Concrete barriers in the streets: chest-high to a crouching robot, low enough to vault.
        let mut placed = 0;
        for _ in 0..120 * area {
            if placed >= 16 * area {
                break;
            }
            let p = Vec2::new(rng.range(-50.0, 50.0), rng.range(-50.0, 50.0)) * s;
            let along_x = rng.chance(0.5);
            let half = if along_x { Vec2::new(1.3, 0.28) } else { Vec2::new(0.28, 1.3) };
            if self.occupied(p, 2.4) || p.length() < 6.0 {
                continue;
            }
            let g = self.height(p.x, p.y);
            self.solid(Aabb::span(Vec3::new(p.x - half.x, g - 0.1, p.y - half.y), Vec3::new(p.x + half.x, g + COVER_HEIGHT, p.y + half.y)), Paint::Concrete);
            self.decor(
                Aabb::span(Vec3::new(p.x - half.x - 0.02, g + COVER_HEIGHT - 0.12, p.y - half.y - 0.02), Vec3::new(p.x + half.x + 0.02, g + COVER_HEIGHT - 0.04, p.y + half.y + 0.02)),
                Paint::Gold,
            );
            placed += 1;
        }
        if self.recipe.layout != Layout::Dockyard {
            self.plaza(rng);
        }
        self.street_clutter(rng);
        self.greenery(rng);
        let look = self.recipe.biome.look();
        for _ in 0..look.palms / 3 {
            let p = Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(56.0, 64.0) * s;
            if !self.occupied(p, 1.0) && p.x.abs() < 50.0 * s {
                self.props.push(Prop { kind: PropKind::Palm, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), yaw: 0.0, scale: rng.range(2.8, 5.0) });
            }
        }
        for team in 0..2 {
            let x = if team == 0 { -58.0 * s } else { 58.0 * s };
            self.team_spawns[team] = (0..6).map(|i| Vec2::new(x + (i % 2) as f32 * 2.5 * if team == 0 { 1.0 } else { -1.0 }, -12.5 + i as f32 * 5.0)).collect();
            // A little sandbagged cover in front of each base.
            let front = if team == 0 { -50.0 * s } else { 50.0 * s };
            for z in [-9.0, 0.0, 9.0] {
                let y = self.height(front, z);
                self.solid(Aabb::span(Vec3::new(front - 0.4, y - 0.2, z - 1.6), Vec3::new(front + 0.4, y + COVER_HEIGHT, z + 1.6)), Paint::Sand);
            }
        }
        self.spawn = self.team_spawns[0][2];
    }

    fn solid(&mut self, aabb: Aabb, paint: Paint) {
        self.blocks.push(Block { aabb, paint, solid: true, hidden: false });
    }

    fn decor(&mut self, aabb: Aabb, paint: Paint) {
        self.blocks.push(Block { aabb, paint, solid: false, hidden: false });
    }

    /// A band `out` thick around the outside of a footprint (plinths, floor-line trims):
    /// four strips hugging the walls, never a slab through the rooms inside.
    #[allow(clippy::too_many_arguments)]
    /// `skip` leaves sides out (south, west, east, north), where a wing joins on.
    fn ring(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, y0: f32, y1: f32, out: f32, paint: Paint, skip: [bool; 4]) {
        if !skip[0] {
            self.decor(Aabb::span(Vec3::new(x0 - out, y0, z0 - out), Vec3::new(x1 + out, y1, z0)), paint);
        }
        if !skip[3] {
            self.decor(Aabb::span(Vec3::new(x0 - out, y0, z1), Vec3::new(x1 + out, y1, z1 + out)), paint);
        }
        if !skip[1] {
            self.decor(Aabb::span(Vec3::new(x0 - out, y0, z0), Vec3::new(x0, y1, z1)), paint);
        }
        if !skip[2] {
            self.decor(Aabb::span(Vec3::new(x1, y0, z0), Vec3::new(x1 + out, y1, z1)), paint);
        }
    }

    /// Is anything solid within `margin` of this point?
    /// Takes away any car, barrel or crate that ended up inside a wall, hedge or fence
    /// (they are placed by footprint radius, which a long car can outreach).
    fn tidy_clutter(&mut self) {
        let solids: Vec<Aabb> = self.solids().collect();
        self.clutter.retain(|item| {
            let (centre, half) = (item.center(), item.half());
            !solids.iter().any(|b| b.top() > item.pos.y + 0.45 && (0..3).all(|a| (b.center[a] - centre[a]).abs() < b.half[a] + half[a] - 0.05))
        });
    }

    /// Every ladder must be climbable and every door usable: a ladder whose climbing line
    /// runs through something solid, whose foot is boxed in, or that has no roof at the top
    /// is taken away (rails and rungs too); a door with something solid right behind it on
    /// either side is dropped.
    fn check_access(&mut self) {
        let solids: Vec<Aabb> = self.solids().collect();
        let inside = |p: Vec3, r: f32| solids.iter().any(|b| b.touches(p.x, p.z, r) && p.y > b.bottom() + 0.02 && p.y < b.top() - 0.02);
        let mut gone: Vec<Ladder> = Vec::new();
        self.ladders.retain(|l| {
            let out = Vec3::new(l.out.x, 0.0, l.out.y);
            // Where the climber hangs (the sim's standoff), all the way up.
            let line = l.foot + out * 0.45;
            let mut y = l.foot.y + 0.25;
            let mut clear = true;
            while y < l.top - 0.3 {
                if inside(Vec3::new(line.x, y, line.z), 0.2) {
                    clear = false;
                    break;
                }
                y += 0.3;
            }
            // Room to stand at the foot, and a roof to step onto at the top.
            let stand = l.foot + out * 0.9 + Vec3::Y * 0.9;
            let landing = Vec3::new(l.foot.x, l.top, l.foot.z) - out * 0.9;
            let roof = solids.iter().any(|b| b.touches(landing.x, landing.z, 0.05) && (b.top() - (l.top - 0.3)).abs() < 0.45);
            let keep = clear && !inside(stand, 0.25) && roof;
            if !keep {
                gone.push(*l);
            }
            keep
        });
        for l in &gone {
            self.blocks.retain(|b| {
                let rail_or_rung = !b.solid && b.paint == Paint::Iron && Vec2::new(b.aabb.center.x - l.foot.x, b.aabb.center.z - l.foot.z).length() < 0.55 && b.aabb.center.y > l.foot.y - 0.2 && b.aabb.center.y < l.top + 1.2;
                !rail_or_rung
            });
        }
        self.doors.retain(|d| {
            let across = d.ways().1;
            let mid = d.center + Vec3::Y * 1.0;
            !inside(mid + across * 0.75, 0.2) && !inside(mid - across * 0.75, 0.2)
        });
    }

    /// Everything added to `blocks` since index `from` is furniture.
    pub(crate) fn mark_furniture(&mut self, from: usize) {
        if self.blocks.len() > from {
            self.furniture.push(from..self.blocks.len());
        }
    }

    /// Everything added to `dressing` since index `from` lies on furniture (see [`Self::mark_furniture`]).
    pub(crate) fn mark_furniture_dressing(&mut self, from: usize) {
        if self.dressing.len() > from {
            self.furniture_dressing.push(from..self.dressing.len());
        }
    }

    /// Keeps every doorway walkable: furniture inside a keep-out zone in front of a door, on
    /// either side and as wide as the opening plus a body's width, is taken away (with the
    /// rug or cushion drawn on it). Walls, floors, stairs and steps are never touched; a door
    /// still blocked by those is dropped by [`World::check_access`].
    fn clear_doorways(&mut self) {
        if self.furniture.is_empty() {
            return;
        }
        // Keep-out boxes: (min, max) for each door, both sides at once.
        let zones: Vec<(Vec3, Vec3)> = self
            .doors
            .iter()
            .map(|d| {
                let (along, across) = if d.along_x { (Vec3::X, Vec3::Z) } else { (Vec3::Z, Vec3::X) };
                let half = along * (d.width * 0.5 + DOOR_KEEP_SIDE) + across * DOOR_KEEP_DEPTH;
                let lo = d.center - half;
                let hi = d.center + half;
                (Vec3::new(lo.x.min(hi.x), d.center.y + 0.08, lo.z.min(hi.z)), Vec3::new(lo.x.max(hi.x), d.center.y + 2.0, lo.z.max(hi.z)))
            })
            .collect();
        let hits = |b: &Aabb| {
            let (lo, hi) = (b.min(), b.max());
            zones.iter().any(|(zl, zh)| lo.x < zh.x && hi.x > zl.x && lo.y < zh.y && hi.y > zl.y && lo.z < zh.z && hi.z > zl.z)
        };
        let mut gone = vec![false; self.blocks.len()];
        for range in &self.furniture {
            let crowding: Vec<Aabb> = range.clone().filter(|i| self.blocks[*i].solid && hits(&self.blocks[*i].aabb)).map(|i| self.blocks[i].aabb).collect();
            for i in range.clone() {
                let b = &self.blocks[i];
                // The piece itself, and any trim sitting on or in it (a counter top, a mattress).
                let on_it = crowding.iter().any(|c| {
                    let (lo, hi, cl, ch) = (b.aabb.min(), b.aabb.max(), c.min() - Vec3::splat(0.06), c.max() + Vec3::splat(0.06));
                    lo.x >= cl.x && hi.x <= ch.x && lo.z >= cl.z && hi.z <= ch.z && lo.y >= cl.y && hi.y <= ch.y + 0.1
                });
                if (b.solid && hits(&b.aabb)) || (!b.solid && (on_it || hits(&b.aabb) && b.aabb.top() > b.aabb.bottom() + 0.05)) {
                    gone[i] = true;
                }
            }
            // Whatever sat on a piece that went (the top bales of a hay stack) goes with it.
            loop {
                let mut more = false;
                for i in range.clone() {
                    if gone[i] {
                        continue;
                    }
                    let b = self.blocks[i].aabb;
                    let resting = range.clone().filter(|j| gone[*j]).any(|j| {
                        let under = self.blocks[j].aabb;
                        (b.bottom() - under.top()).abs() < 0.08 && (b.center.x - under.center.x).abs() < b.half.x + under.half.x && (b.center.z - under.center.z).abs() < b.half.z + under.half.z
                    });
                    if resting {
                        gone[i] = true;
                        more = true;
                    }
                }
                if !more {
                    break;
                }
            }
        }
        // Dressing laid on furniture: it goes where the keep-out zones are, and with what it lay on.
        let gone_boxes: Vec<Aabb> = (0..self.blocks.len()).filter(|i| gone[*i]).map(|i| self.blocks[i].aabb).collect();
        let mut drop = vec![false; self.dressing.len()];
        for range in &self.furniture_dressing {
            for i in range.clone() {
                let p = self.dressing[i].pos;
                let flat = self.dressing[i].size.y < 0.05;
                let in_zone = !flat && zones.iter().any(|(zl, zh)| p.x > zl.x - 0.1 && p.x < zh.x + 0.1 && p.z > zl.z - 0.1 && p.z < zh.z + 0.1 && p.y > zl.y - 0.2 && p.y < zh.y);
                let on_gone = gone_boxes.iter().any(|b| b.touches(p.x, p.z, 0.12) && p.y > b.bottom() - 0.05 && p.y < b.top() + 0.9);
                drop[i] = in_zone || on_gone;
            }
        }
        if drop.iter().any(|d| *d) {
            let mut i = 0;
            self.dressing.retain(|_| {
                let keep = !drop[i];
                i += 1;
                keep
            });
        }
        self.furniture_dressing.clear();
        if !gone.iter().any(|g| *g) {
            return;
        }
        let mut i = 0;
        self.blocks.retain(|_| {
            let keep = !gone[i];
            i += 1;
            keep
        });
        self.furniture.clear();
    }

    fn occupied(&self, p: Vec2, margin: f32) -> bool {
        self.solids().any(|b| b.touches(p.x, p.y, margin))
    }

    /// A wall along one axis, with openings cut into it.
    /// `fixed` is the wall's extent across its thickness; openings are (start, end, bottom, top) along the wall.
    #[allow(clippy::too_many_arguments)]
    fn wall(&mut self, along_x: bool, fixed: (f32, f32), start: f32, length: f32, base: f32, height: f32, openings: &[(f32, f32, f32, f32)], paint: Paint) {
        for (u0, u1, y0, y1) in wall_pieces(openings, length, height) {
            if u1 - u0 < 0.01 || y1 - y0 < 0.01 {
                continue;
            }
            let (a, b) = (start + u0, start + u1);
            let aabb =
                if along_x { Aabb::span(Vec3::new(a, base + y0, fixed.0), Vec3::new(b, base + y1, fixed.1)) } else { Aabb::span(Vec3::new(fixed.0, base + y0, a), Vec3::new(fixed.1, base + y1, b)) };
            self.solid(aabb, paint);
        }
        // Remember every opening: doors get doors, windows get glass. Openings wider than a
        // doorway (garage mouths, barn doors, archways) stay open.
        for (u0, u1, y0, y1) in openings.iter().copied() {
            let mid = start + (u0 + u1) * 0.5;
            let across = (fixed.0 + fixed.1) * 0.5;
            let center = if along_x { Vec3::new(mid, base + y0, across) } else { Vec3::new(across, base + y0, mid) };
            if y0 <= 0.0 {
                if u1 - u0 <= DOOR_WIDTH + 0.05 {
                    self.doors.push(DoorSpec { center, along_x, width: u1 - u0, height: y1 - y0, yaw: 0.0 });
                }
            } else {
                self.windows.push(WindowSpec { center, along_x, width: u1 - u0, height: y1 - y0, vehicle: None, yaw: 0.0 });
            }
        }
        // Skirting along the foot of every run of wall on both faces: floors meet walls on a line.
        let skirting = if matches!(paint, Paint::Dark | Paint::Steel | Paint::Slate | Paint::Navy | Paint::Wood) { Paint::Cream } else { Paint::Dark };
        for (u0, u1, y0, _) in pieces_at_foot(openings, length) {
            if u1 - u0 < 0.3 || y0 > 0.0 {
                continue;
            }
            let (a, b) = (start + u0, start + u1);
            for (lo, hi) in [(fixed.0 - 0.025, fixed.0), (fixed.1, fixed.1 + 0.025)] {
                if along_x {
                    self.trim(Vec3::new(a, base, lo), Vec3::new(b, base + 0.11, hi), skirting);
                } else {
                    self.trim(Vec3::new(lo, base, a), Vec3::new(hi, base + 0.11, b), skirting);
                }
            }
        }
        // A lintel over each opening, a sill under each window, a frame round it and a glazing bar
        // across it (the bars stay when the glass goes).
        let frame = if matches!(paint, Paint::Bone | Paint::Cream | Paint::Sand | Paint::Concrete) { Paint::Wood } else { Paint::Cream };
        let box_at = |u: (f32, f32), y: (f32, f32), w: (f32, f32)| {
            if along_x { (Vec3::new(start + u.0, base + y.0, w.0), Vec3::new(start + u.1, base + y.1, w.1)) } else { (Vec3::new(w.0, base + y.0, start + u.0), Vec3::new(w.1, base + y.1, start + u.1)) }
        };
        for (u0, u1, _, y1) in openings.iter().copied().filter(|o| o.3 < height - 0.13) {
            let (lo, hi) = box_at((u0 - 0.08, u1 + 0.08), (y1, y1 + 0.12), (fixed.0 - 0.05, fixed.1 + 0.05));
            self.trim(lo, hi, Paint::Dark);
        }
        for (u0, u1, y0, y1) in openings.iter().copied().filter(|o| o.2 > 0.0) {
            let (lo, hi) = box_at((u0 - 0.04, u1 + 0.04), (y0 - 0.07, y0), (fixed.0 - 0.09, fixed.1 + 0.09));
            self.trim(lo, hi, Paint::Dark);
            for (a, b) in [(u0, u0 + 0.06), (u1 - 0.06, u1)] {
                for (w0, w1) in [(fixed.0 - 0.02, fixed.0 + 0.05), (fixed.1 - 0.05, fixed.1 + 0.02)] {
                    let (lo, hi) = box_at((a, b), (y0, y1), (w0, w1));
                    self.trim(lo, hi, frame);
                }
            }
            let mid = (fixed.0 + fixed.1) * 0.5;
            let (lo, hi) = box_at(((u0 + u1) * 0.5 - 0.025, (u0 + u1) * 0.5 + 0.025), (y0, y1), (mid - 0.03, mid + 0.03));
            self.trim(lo, hi, frame);
            let ym = y0 + (y1 - y0) * 0.6;
            let (lo, hi) = box_at((u0, u1), (ym - 0.025, ym + 0.025), (mid - 0.03, mid + 0.03));
            self.trim(lo, hi, frame);
        }
    }

    /// Openings for one side of one storey: maybe a door, and windows wherever they fit.
    fn openings(rng: &mut Rng, length: f32, door: bool, windows: bool) -> Vec<(f32, f32, f32, f32)> {
        let door = door.then(|| (rng.range(1.6, length - 1.6), DOOR_WIDTH));
        Self::openings_at(rng, length, door, windows)
    }

    /// Openings for one side of one storey: a doorway at `door` (centre along the wall, width;
    /// wider than [`DOOR_WIDTH`] is an open gateway), and windows wherever they fit around it.
    pub(crate) fn openings_at(rng: &mut Rng, length: f32, door: Option<(f32, f32)>, windows: bool) -> Vec<(f32, f32, f32, f32)> {
        let mut out = Vec::new();
        let mut taken: Vec<(f32, f32)> = Vec::new();
        if let Some((center, width)) = door {
            let lo = width * 0.5 + 0.35;
            let center = center.clamp(lo, (length - lo).max(lo));
            let top = if width > DOOR_WIDTH + 0.05 { 2.9 } else { DOOR_HEIGHT };
            out.push((center - width * 0.5, center + width * 0.5, 0.0, top));
            taken.push((center - width * 0.5 - 0.45, center + width * 0.5 + 0.45));
        }
        if windows {
            let mut u = 1.0;
            while u + 1.2 < length - 0.8 {
                let clear = taken.iter().all(|(a, b)| u + 1.2 < *a || u > *b);
                // Sills at crouch-cover height: duck below one and you are hidden, jump and you go through.
                if clear && rng.chance(0.75) {
                    out.push((u, u + 1.25, WINDOW_SILL, 2.3));
                }
                u += 2.3;
            }
        }
        out
    }

    /// One building in this map's style, with its doors and roof left to chance.
    fn building(&mut self, rng: &mut Rng, c: Vec2, half: Vec2, floors: u32) {
        self.building_plan(rng, c, half, floors, &Plan::default());
    }

    /// One building: foundation, walls with doors and windows, storeys joined by switchback
    /// stairs, interior rooms and furniture, a flat roof with parapets or a stepped pitched one,
    /// detailing, and sometimes a ladder up to the roof. `plan` fixes what is not left to chance
    /// (paint, roof, doors, sides left open to join a neighbouring wing, a balcony door).
    /// Returns (floor level, roof level).
    pub(crate) fn building_plan(&mut self, rng: &mut Rng, c: Vec2, half: Vec2, floors: u32, plan: &Plan) -> (f32, f32) {
        const T: f32 = 0.3;
        const STEPS: usize = 11;
        const RUN: f32 = 0.42;
        const LANE: f32 = 1.2;
        let (hx, hz) = (half.x, half.y);
        let (x0, x1, z0, z1) = (c.x - hx, c.x + hx, c.y - hz, c.y + hz);
        let g = plan.floor.unwrap_or_else(|| {
            let mut g = f32::MIN;
            for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1), (c.x, c.y)] {
                g = g.max(self.height(x, z));
            }
            g + 0.12
        });
        let paint = plan.walls.unwrap_or_else(|| *rng.pick(&self.style.walls).unwrap_or(&Paint::Concrete));
        let trim = plan.trim.unwrap_or(if matches!(paint, Paint::Bone | Paint::Sand | Paint::Concrete | Paint::White) { Paint::Steel } else { Paint::Bone });
        let roof = match plan.roof {
            Roof::Auto => self.style.roof(rng),
            roof => roof,
        };
        let open = plan.open;
        let roof_y = g + floors as f32 * STOREY;

        // Foundation and floor. The foundation reaches down below the lowest ground under it, so
        // a building on a slope never stands on stilts of air.
        let footing = (g - 2.5).min(self.lowest(c, half) - 0.4);
        self.solid(Aabb::span(Vec3::new(x0, footing, z0), Vec3::new(x1, g, z1)), Paint::Concrete);
        // Inside, the walls of a lived-in building are papered and panelled, floor by floor.
        let lined = matches!(plan.furnish, Furnish::Home | Furnish::Plain);
        let mut taste = self.detail_rng(c, 0xd1);
        let linings: Vec<Lining> = (0..floors).map(|_| Lining::pick(&mut taste, plan.furnish == Furnish::Home)).collect();
        let inside = |floor: u32| if lined { linings[floor as usize].upper } else { paint };
        // Floors by what the rooms are for, always telling apart from the walls (and partitions).
        let auto = plan.floor_paint == Paint::Wood;
        let ground_floor = Self::floor_finish(
            match (auto, plan.furnish) {
                (false, _) => plan.floor_paint,
                (true, Furnish::Home) => Paint::Planks,
                (true, Furnish::Plain) => *self.detail_rng(c, 0xf1).pick(&[Paint::Lino, Paint::Tile, Paint::Slate, Paint::Planks]).unwrap_or(&Paint::Lino),
                (true, _) => Paint::Slate,
            },
            &if lined { vec![inside(0)] } else { vec![paint, trim] },
        );
        let upper_floor = Self::floor_finish(if !auto { plan.floor_paint } else if plan.furnish == Furnish::Home { Paint::Carpet } else { Paint::Planks }, &if lined { linings.iter().map(|l| l.upper).collect() } else { vec![paint, trim] });
        self.decor(Aabb::span(Vec3::new(x0 + T, g, z0 + T), Vec3::new(x1 - T, g + 0.012, z1 - T)), ground_floor);
        self.note_room(ground_floor, inside(0));

        // Doors go on up to two sides; buildings with stairs keep the stair walls (north, and south above two storeys) solid.
        // Sides: 0 south (-z), 1 west (-x), 2 east (+x), 3 north (+z). A door is (centre along the wall, width).
        let mut doors = plan.doors;
        if plan.random_doors {
            for roll in 0..2 {
                if roll == 1 && !rng.chance(0.6) {
                    break;
                }
                let side = rng.below(if floors > 1 { 3 } else { 4 });
                if doors[side].is_none() && !open[side] {
                    let center = if side == 0 || side == 3 { rng.range(x0 + 1.6, x1 - 1.6) } else { rng.range(z0 + T + 1.6, z1 - T - 1.6) };
                    doors[side] = Some((center, DOOR_WIDTH));
                }
            }
        }
        // Where each side's wall starts along its length.
        let start = [x0, z0 + T, z0 + T, x0];
        // A door too near a corner slides along its wall (as `openings_at` would slide it),
        // here, so the steps up to it are built in front of it and not of blank wall.
        let length = [2.0 * hx, 2.0 * hz - 2.0 * T, 2.0 * hz - 2.0 * T, 2.0 * hx];
        for (side, door) in doors.iter_mut().enumerate() {
            if let Some((center, width)) = door {
                let lo = *width * 0.5 + 0.35;
                *center = (*center - start[side]).clamp(lo, (length[side] - lo).max(lo)) + start[side];
            }
        }
        for floor in 0..floors {
            let base = g + floor as f32 * STOREY;
            let ground = floor == 0;
            // The ceiling: the roof slab's underside, or the next floor's.
            let ceiling = if floor + 1 == floors { STOREY } else { STOREY - 0.25 };
            let door_for = |side: usize| -> Option<(f32, f32)> {
                if ground {
                    doors[side].map(|(center, width)| (center - start[side], width))
                } else if plan.balcony && floor == 1 && side == 0 {
                    Some((c.x - x0, DOOR_WIDTH))
                } else {
                    None
                }
            };
            // South (-z) and north (+z) walls run along X and own the corners.
            if !open[0] {
                let south = Self::openings_at(rng, 2.0 * hx, door_for(0), plan.windows);
                self.wall(true, (z0, z0 + T), x0, 2.0 * hx, base, STOREY, &south, paint);
                if lined {
                    self.line_wall(true, z0 + T, 1.0, x0, 2.0 * hx, (x0 + T, x1 - T), base, ceiling, &south, linings[floor as usize]);
                }
            }
            if !open[3] {
                let north = Self::openings_at(rng, 2.0 * hx, door_for(3), plan.windows && (floor > 0 || floors == 1));
                self.wall(true, (z1 - T, z1), x0, 2.0 * hx, base, STOREY, &north, paint);
                if lined {
                    self.line_wall(true, z1 - T, -1.0, x0, 2.0 * hx, (x0 + T, x1 - T), base, ceiling, &north, linings[floor as usize]);
                }
            }
            if !open[1] {
                let west = Self::openings_at(rng, 2.0 * hz - 2.0 * T, door_for(1), plan.windows);
                self.wall(false, (x0, x0 + T), z0 + T, 2.0 * hz - 2.0 * T, base, STOREY, &west, paint);
                if lined {
                    self.line_wall(false, x0 + T, 1.0, z0 + T, 2.0 * hz - 2.0 * T, (z0 + T, z1 - T), base, ceiling, &west, linings[floor as usize]);
                }
            }
            if !open[2] {
                let east = Self::openings_at(rng, 2.0 * hz - 2.0 * T, door_for(2), plan.windows);
                self.wall(false, (x1 - T, x1), z0 + T, 2.0 * hz - 2.0 * T, base, STOREY, &east, paint);
                if lined {
                    self.line_wall(false, x1 - T, -1.0, z0 + T, 2.0 * hz - 2.0 * T, (z0 + T, z1 - T), base, ceiling, &east, linings[floor as usize]);
                }
            }
            // A trim band at each floor line, on the outside of the walls only.
            self.ring(x0, x1, z0, z1, base + STOREY - 0.14, base + STOREY, 0.05, Paint::Dark, open);
            // Bare buildings have a lamp flush with the ceiling; furnished rooms hang their own.
            if lined {
                if floor + 1 == floors {
                    self.decor(Aabb::span(Vec3::new(x0 + T, base + ceiling - 0.014, z0 + T), Vec3::new(x1 - T, base + ceiling, z1 - T)), Paint::Ivory);
                }
                continue;
            }
            self.decor(Aabb::new(Vec3::new(c.x, base + ceiling - 0.03, c.y - hz * 0.3), Vec3::new(0.35, 0.03, 0.35)), Paint::Glow);
        }
        // Steps up to any door that stands above the ground outside it.
        for (side, door) in doors.iter().enumerate() {
            let Some((center, width)) = *door else { continue };
            let (p, out) = match side {
                0 => (Vec2::new(center, z0), Vec2::NEG_Y),
                1 => (Vec2::new(x0, center), Vec2::NEG_X),
                2 => (Vec2::new(x1, center), Vec2::X),
                _ => (Vec2::new(center, z1), Vec2::Y),
            };
            self.stoop(p, out, width + 0.4, g);
            self.thresholds.push((Vec3::new(p.x, g, p.y), open[side]));
            if width <= DOOR_WIDTH + 0.05 && !open[side] {
                self.dress_door(p, out, width, g, plan.furnish, paint);
            }
        }

        // Stairs: flight k climbs from floor k to k+1. Flights alternate between a lane along the
        // north wall (climbing east) and one along the south wall (climbing west), so every floor
        // has a solid landing beside the hole the flight below comes up through.
        let rise = STOREY / STEPS as f32;
        let span = STEPS as f32 * RUN;
        let lane = |k: u32| -> (f32, f32, f32, f32) {
            if k.is_multiple_of(2) {
                let sx = x0 + T + 0.4;
                (sx, sx + span, z1 - T - LANE, z1 - T)
            } else {
                let sx = x1 - T - 0.4;
                (sx - span, sx, z0 + T, z0 + T + LANE)
            }
        };
        for k in 0..floors.saturating_sub(1) {
            let base = g + k as f32 * STOREY;
            let (lx0, lx1, lz0, lz1) = lane(k);
            for i in 0..STEPS {
                let top = base + (i + 1) as f32 * rise;
                let (a, b) = if k % 2 == 0 { (lx0 + i as f32 * RUN, lx0 + (i + 1) as f32 * RUN) } else { (lx1 - (i + 1) as f32 * RUN, lx1 - i as f32 * RUN) };
                let step = Aabb::span(Vec3::new(a, base, lz0), Vec3::new(b, top, lz1));
                self.solid(step, if lined { Paint::Oak } else if i % 2 == 0 { Paint::Wood } else { Paint::Steel });
                if lined {
                    // A nosing on each tread and a runner up the middle.
                    let lip = if k % 2 == 0 { a } else { b };
                    self.trim(Vec3::new(lip - 0.03, top - 0.045, lz0), Vec3::new(lip + 0.03, top + 0.004, lz1), Paint::Walnut);
                    self.trim(Vec3::new(a, top, lz0 + 0.25), Vec3::new(b, top + 0.012, lz1 - 0.25), Paint::Carpet);
                }
            }
            if lined {
                // Banisters up the open side.
                let side = if k % 2 == 0 { lz0 + 0.05 } else { lz1 - 0.05 };
                let foot = |i: usize| Vec3::new(if k % 2 == 0 { lx0 + (i as f32 + 0.5) * RUN } else { lx1 - (i as f32 + 0.5) * RUN }, base + (i + 1) as f32 * rise, side);
                for i in 0..STEPS {
                    self.trim_at(foot(i) + Vec3::Y * 0.42, Vec3::new(0.018, 0.42, 0.018), Paint::Ivory);
                }
                self.trim_bar(foot(0) + Vec3::Y * 0.86, foot(STEPS - 1) + Vec3::Y * 0.86, 0.07, Paint::Walnut);
                self.trim_at(foot(0) + Vec3::Y * 0.4, Vec3::new(0.055, 0.56, 0.055), Paint::Walnut);
            }
        }
        // Floor slabs, each with a hole above the flight that arrives through it.
        for k in 1..floors {
            let top = g + k as f32 * STOREY;
            let (hx0, hx1, hz0, hz1) = lane(k - 1);
            // The hole runs the length of the flight, one step short so the top step meets solid floor.
            let (hx0, hx1) = if (k - 1) % 2 == 0 { (hx0, hx1 - RUN * 0.5) } else { (hx0 + RUN * 0.5, hx1) };
            let pieces = [(x0, x1, z0, hz0 - 0.05), (x0, x1, hz1 + 0.05, z1), (x0, hx0 - 0.05, hz0 - 0.05, hz1 + 0.05), (hx1 + 0.05, x1, hz0 - 0.05, hz1 + 0.05)];
            for (a0, a1, b0, b1) in pieces {
                if a1 - a0 > 0.05 && b1 - b0 > 0.05 {
                    self.solid(Aabb::span(Vec3::new(a0, top - 0.25, b0), Vec3::new(a1, top, b1)), Paint::Concrete);
                    self.decor(Aabb::span(Vec3::new(a0.max(x0 + T), top, b0.max(z0 + T)), Vec3::new(a1.min(x1 - T), top + 0.012, b1.min(z1 - T))), upper_floor);
                    if lined {
                        self.decor(Aabb::span(Vec3::new(a0.max(x0 + T), top - 0.264, b0.max(z0 + T)), Vec3::new(a1.min(x1 - T), top - 0.25, b1.min(z1 - T))), Paint::Ivory);
                    }
                }
            }
            // Railing along the open side of the hole; the high end is left open as the way in.
            let rail_z = if (k - 1) % 2 == 0 { hz0 - 0.08 } else { hz1 + 0.08 };
            let (r0, r1) = if (k - 1) % 2 == 0 { (hx0, hx1 - 1.0) } else { (hx0 + 1.0, hx1) };
            self.solid(Aabb::span(Vec3::new(r0, top, rail_z - 0.04), Vec3::new(r1, top + 0.95, rail_z + 0.04)), if lined { Paint::Ivory } else { Paint::Dark });
            self.decor(Aabb::span(Vec3::new(r0, top + 0.92, rail_z - 0.06), Vec3::new(r1, top + 1.0, rail_z + 0.06)), if lined { Paint::Walnut } else { Paint::Gold });
            self.note_room(upper_floor, inside(k));
            // The rooms up here, between the stair lanes along the north and south walls.
            if plan.furnish != Furnish::Bare {
                // The rolls this floor's furniture always took from the map's stream, so the
                // streets after it come out the same.
                let _ = (rng.range(x0 + 1.5, x1 - 1.5), rng.range(-0.8, 0.8));
                if plan.furnish == Furnish::Home && hz > 3.2 {
                    let _ = rng.chance(0.5);
                }
                let band = interiors::Room { x0: x0 + T, x1: x1 - T, z0: z0 + T + LANE + 0.35, z1: z1 - T - LANE - 0.35, y: top, h: if k + 1 == floors { STOREY } else { STOREY - 0.25 } };
                let mut roll = self.detail_rng(c + Vec2::splat(k as f32), 0xb0);
                match plan.furnish {
                    Furnish::Home if band.x1 - band.x0 > 8.0 && roll.chance(0.6) => {
                        let split = band.x1 - 3.6;
                        self.furnish_room(interiors::RoomKind::Bedroom, interiors::Room { x1: split - 0.2, ..band }, [true, false, true, true]);
                        self.furnish_room(interiors::RoomKind::Bathroom, interiors::Room { x0: split, ..band }, [true, true, false, true]);
                        // A wall between them, open at both ends onto the landings.
                        self.solid(Aabb::span(Vec3::new(split - 0.2, top, band.z0), Vec3::new(split, top + band.h, band.z1)), linings[k as usize].upper);
                        for (face, into) in [(split - 0.2, -1.0), (split, 1.0)] {
                            self.line_wall(false, face, into, band.z0, band.z1 - band.z0, (band.z0, band.z1), top, band.h, &[], linings[k as usize]);
                        }
                    }
                    Furnish::Home => self.furnish_room(interiors::RoomKind::Bedroom, band, [true, false, false, true]),
                    Furnish::Plain => {
                        let kind = if roll.chance(0.6) { interiors::RoomKind::Office } else { interiors::RoomKind::Store };
                        self.furnish_room(kind, band, [true, false, false, true]);
                    }
                    _ => {
                        let p = Vec2::new(rng.range(x0 + 1.5, x1 - 1.5), c.y + rng.range(-0.8, 0.8));
                        let furnished = self.blocks.len();
                        self.solid(Aabb::span(Vec3::new(p.x - 0.55, top, p.y - 0.55), Vec3::new(p.x + 0.55, top + 1.0, p.y + 0.55)), Paint::Wood);
                        self.mark_furniture(furnished);
                    }
                }
            }
        }

        // Ground-floor rooms: a partition with a doorway, clear of the stairs.
        // Never across the south (or north) doorway: slide it along until it clears the door.
        let mut partition = x0 + T + 0.4 + span + 1.3;
        for _ in 0..6 {
            let crosses = [0, 3].iter().any(|side: &usize| doors[*side].is_some_and(|(center, width)| (partition + 0.1 - center).abs() < width * 0.5 + 0.45));
            if !crosses {
                break;
            }
            partition += 0.6;
        }
        let partitioned = floors > 1 && x1 - partition > 2.6 && plan.furnish != Furnish::Bare;
        if partitioned {
            let length = 2.0 * hz - 2.0 * T - LANE - 0.1;
            let door = Self::openings(rng, length, true, false);
            self.wall(false, (partition, partition + 0.2), z0 + T, length, g, STOREY - 0.25, &door, inside(0));
            if lined {
                for (face, into) in [(partition, -1.0), (partition + 0.2, 1.0)] {
                    self.line_wall(false, face, into, z0 + T, length, (z0 + T, z1 - T), g, STOREY - 0.25, &door, linings[0]);
                }
            }
        }

        // Furniture on the ground floor, away from the doors and stairs.
        let room = (x0 + 1.6, x1 - 1.6, z0 + 1.6, z1 - 1.6 - if floors > 1 { 1.4 } else { 0.0 });
        let furnished = self.blocks.len();
        // The ground floor's rooms: with stairs, the stair side (its north strip is the flight)
        // and the room past the partition; without, one room split down the middle.
        let inner = interiors::Room { x0: x0 + T, x1: x1 - T, z0: z0 + T, z1: z1 - T, y: g, h: if floors == 1 { STOREY } else { STOREY - 0.25 } };
        let (west, east, east_skip) = if floors > 1 {
            let stair_side = interiors::Room { x1: if partitioned { partition } else { x1 - T }, z1: z1 - T - LANE - 0.5, ..inner };
            (stair_side, partitioned.then_some(interiors::Room { x0: partition + 0.2, ..inner }), [false; 4])
        } else if hx > 3.6 {
            (interiors::Room { x1: c.x - 0.2, ..inner }, Some(interiors::Room { x0: c.x + 0.2, ..inner }), [false, true, false, false])
        } else {
            (inner, None, [false; 4])
        };
        let west_skip = if floors > 1 { [false, false, partitioned, true] } else { [false, false, east.is_some(), false] };
        let mut roll = self.detail_rng(c, 0xb1);
        // The rolls the ground floor's furniture always took from the map's stream.
        match plan.furnish {
            Furnish::Home if room.1 - room.0 >= 1.5 && room.3 - room.2 >= 1.0 => {
                let _ = rng.range(room.0, room.1);
                let sx = rng.range(room.0, room.1);
                let _ = rng.range(room.2 + 0.6, room.3);
                if floors <= 1 || (sx - partition).abs() > 1.4 {
                    let _ = rng.pick(&[0u8; 4]);
                }
            }
            Furnish::Plain => {
                for _ in 0..2 {
                    let (px, _) = (rng.range(room.0, room.1), rng.range(room.2, room.3));
                    if (px - partition).abs() < 1.2 && floors > 1 {
                        continue;
                    }
                    if rng.chance(0.5) {
                        let _ = rng.range(0.7, 1.4);
                    }
                }
            }
            _ => {}
        }
        match plan.furnish {
            Furnish::Bare => {}
            Furnish::Home => {
                self.furnish_room(interiors::RoomKind::Living, west, west_skip);
                if let Some(east) = east {
                    self.furnish_room(interiors::RoomKind::Kitchen, east, east_skip);
                }
            }
            Furnish::Barn => self.furnish_barn(rng, room, g),
            Furnish::Plain => {
                let main = if roll.chance(0.55) { interiors::RoomKind::Shop } else { interiors::RoomKind::Office };
                match east {
                    Some(east) => {
                        self.furnish_room(interiors::RoomKind::Store, west, west_skip);
                        self.furnish_room(main, east, east_skip);
                    }
                    None => self.furnish_room(main, west, west_skip),
                }
            }
        }
        self.mark_furniture(furnished);

        // Detailing: a dark plinth, corner pilasters, a drainpipe, the odd air-conditioning unit.
        let o = 0.06;
        self.ring(x0, x1, z0, z1, g, g + 0.4, o, Paint::Dark, open);
        // Corner pilasters: solid, and set into the corner so they stand only a few centimetres
        // proud - a robot in cover slides along the wall right up to the corner and peeks round it.
        for (x, z, a, b) in [(x0 + 0.14, z0 + 0.14, 0, 1), (x1 - 0.14, z0 + 0.14, 0, 2), (x0 + 0.14, z1 - 0.14, 3, 1), (x1 - 0.14, z1 - 0.14, 3, 2)] {
            if !open[a] && !open[b] {
                self.solid(Aabb::new(Vec3::new(x, g + (roof_y - g) * 0.5, z), Vec3::new(0.2, (roof_y - g) * 0.5, 0.2)), trim);
            }
        }
        // The drainpipe is too thin to hide behind: walk-through, like every pole and wire.
        if !open[2] {
            self.decor(Aabb::span(Vec3::new(x1 + 0.02, g, z1 - 0.6), Vec3::new(x1 + 0.14, roof_y, z1 - 0.48)), Paint::Steel);
        }
        for floor in 0..floors {
            if rng.chance(0.35) && !open[1] && plan.windows {
                let y = g + floor as f32 * STOREY + 2.4;
                let z = rng.range(z0 + 1.0, z1 - 1.0);
                self.solid(Aabb::span(Vec3::new(x0 - 0.45, y, z - 0.35), Vec3::new(x0, y + 0.45, z + 0.35)), Paint::Metal);
                self.decor(Aabb::span(Vec3::new(x0 - 0.47, y + 0.1, z - 0.2), Vec3::new(x0 - 0.45, y + 0.35, z + 0.2)), Paint::Dark);
            }
        }

        // A ladder up a side wall without a door, onto the roof (see below), is decided now:
        // a pitched roof under one turns its gable ends to the side walls.
        let free = |side: usize| doors[side].is_none() && !open[side];
        let ladder_east = (plan.ladder && rng.chance(0.55) && (free(1) || free(2))).then(|| free(2) && (!free(1) || rng.chance(0.5)));
        let roof = match roof {
            Roof::Hip(tiles) if ladder_east.is_some() && plan.roof == Roof::Auto => Roof::Gable(tiles),
            roof => roof,
        };

        // Roof.
        let ramps_before = self.ramps.len();
        self.solid(Aabb::span(Vec3::new(x0 - 0.15, roof_y, z0 - 0.15), Vec3::new(x1 + 0.15, roof_y + 0.3, z1 + 0.15)), if plan.trim == Some(paint) { shapes::darker(paint) } else { Paint::Dark });
        match roof {
            Roof::Gable(tiles) | Roof::Hip(tiles) => {
                let along_x = hx >= hz || ladder_east.is_some();
                let ridge = self.stepped_roof((x0 - 0.15, x1 + 0.15, z0 - 0.15, z1 + 0.15), roof_y + 0.3, matches!(roof, Roof::Hip(_)), along_x, (tiles, paint));
                // A chimney: solid, it is cover up there.
                if plan.chimney && rng.chance(0.7) {
                    let (x, z) = if along_x { (rng.range(x0 + 1.2, x1 - 1.2), c.y + hz * 0.35) } else { (c.x + hx * 0.35, rng.range(z0 + 1.2, z1 - 1.2)) };
                    self.solid(Aabb::span(Vec3::new(x - 0.35, roof_y + 0.3, z - 0.35), Vec3::new(x + 0.35, ridge + 0.7, z + 0.35)), Paint::Rust);
                    self.decor(Aabb::span(Vec3::new(x - 0.4, ridge + 0.7, z - 0.4), Vec3::new(x + 0.4, ridge + 0.78, z + 0.4)), Paint::Dark);
                }
            }
            _ => {
                // Parapets along two sides: a ledge to crouch behind up there (the ladders come up the other sides).
                self.solid(Aabb::span(Vec3::new(x0 - 0.15, roof_y + 0.3, z0 - 0.15), Vec3::new(x1 + 0.15, roof_y + 0.3 + COVER_HEIGHT, z0 + 0.1)), paint);
                self.solid(Aabb::span(Vec3::new(x0 - 0.15, roof_y + 0.3, z1 - 0.1), Vec3::new(x1 + 0.15, roof_y + 0.3 + COVER_HEIGHT, z1 + 0.15)), paint);
                self.dress_roof(c, half - Vec2::splat(0.4), roof_y + 0.3);
                let unit = Vec2::new(rng.range(x0 + 1.0, x1 - 1.0), rng.range(z0 + 1.0, z1 - 1.0));
                // The rule for scenery: anything you could hide behind is solid (this air-conditioning
                // unit is rooftop cover); anything too thin to hide behind - masts, poles, wires - you walk through.
                self.solid(Aabb::new(Vec3::new(unit.x, roof_y + 0.7, unit.y), Vec3::new(0.6, 0.4, 0.45)), Paint::Metal);
                if rng.chance(0.4) {
                    self.decor(Aabb::new(Vec3::new(c.x + hx * 0.5, roof_y + 1.6, c.y), Vec3::new(0.04, 1.3, 0.04)), Paint::Metal);
                    self.decor(Aabb::new(Vec3::new(c.x + hx * 0.5, roof_y + 2.95, c.y), Vec3::new(0.08, 0.08, 0.08)), Paint::Red);
                } else if rng.chance(0.5) {
                    // A flag on a pole; it waves in the wind.
                    self.decor(Aabb::new(Vec3::new(c.x - hx * 0.5, roof_y + 2.0, c.y), Vec3::new(0.05, 1.7, 0.05)), Paint::Metal);
                    self.flags.push(Vec3::new(c.x - hx * 0.5, roof_y + 3.55, c.y));
                }
            }
        }

        // Balcony over the front door, reached through the upstairs door.
        if plan.balcony && floors > 1 {
            self.balcony(Vec2::new(c.x, z0), g + STOREY, trim);
        }

        // The ladder up a side wall, beside the south corner. It comes out where the roof is
        // walked level inward from the wall, at the height it is walked there: a flat roof, or
        // a gable end (the ridge running along X), where the slope is walked across, not up.
        // Up an eave or a hip end the walked roof rises straight from the eave, so there is
        // no level landing: the climber would come off the top below the slope in front of it.
        let walked = self.ramps[ramps_before..].first().cloned();
        let level = walked.is_none() || matches!(roof, Roof::Gable(_));
        if let Some(east) = ladder_east.filter(|_| level) {
            let (x, out) = if east { (x1 + 0.22, 1.0) } else { (x0 - 0.22, -1.0) };
            // Beside the south corner, where walls never have windows.
            let z = z0 + 0.75;
            let foot = Vec3::new(x, self.height(x, z), z);
            let top = walked.map_or(roof_y + 0.3, |ramp| ramp.height(x - out * 0.9, z));
            for side in [-0.3, 0.3] {
                self.decor(Aabb::span(Vec3::new(x - 0.04, foot.y, z + side - 0.04), Vec3::new(x + 0.04, top + 0.7, z + side + 0.04)), Paint::Iron);
            }
            let mut y = foot.y + 0.3;
            while y < top + 0.3 {
                self.decor(Aabb::new(Vec3::new(x, y, z), Vec3::new(0.03, 0.03, 0.3)), Paint::Iron);
                y += 0.35;
            }
            self.ladders.push(Ladder { foot, top, out: Vec2::new(out, 0.0) });
        }
        (g, roof_y)
    }

    /// The town square: a tiered fountain (good cover) ringed by benches' worth of lamps and trees.
    fn plaza(&mut self, rng: &mut Rng) {
        self.plaza_at(rng, Vec2::ZERO);
    }

    /// A fountain square centred on `at`.
    pub(crate) fn plaza_at(&mut self, rng: &mut Rng, at: Vec2) {
        let g = self.height(at.x, at.y);
        let o = Vec3::new(at.x, 0.0, at.y);
        // Basin: four low walls with water inside, a pillar and a raised bowl.
        let (r, wall) = (3.2, 0.35);
        for (cx, cz, hx, hz) in [(0.0, r, r, wall), (0.0, -r, r, wall), (r, 0.0, wall, r - wall), (-r, 0.0, wall, r - wall)] {
            self.solid(Aabb::new(o + Vec3::new(cx, g + 0.35, cz), Vec3::new(hx, 0.45, hz)), Paint::Concrete);
            self.decor(Aabb::new(o + Vec3::new(cx, g + 0.83, cz), Vec3::new(hx + 0.05, 0.04, hz + 0.05)), Paint::Bone);
        }
        self.decor(Aabb::new(o + Vec3::new(0.0, g + 0.45, 0.0), Vec3::new(r - wall, 0.045, r - wall)), Paint::Blue);
        self.solid(Aabb::new(o + Vec3::new(0.0, g + 1.0, 0.0), Vec3::new(0.45, 1.0, 0.45)), Paint::Bone);
        self.solid(Aabb::new(o + Vec3::new(0.0, g + 2.05, 0.0), Vec3::new(1.2, 0.08, 1.2)), Paint::Concrete);
        self.decor(Aabb::new(o + Vec3::new(0.0, g + 2.12, 0.0), Vec3::new(1.0, 0.03, 1.0)), Paint::Blue);
        self.solid(Aabb::new(o + Vec3::new(0.0, g + 2.5, 0.0), Vec3::new(0.12, 0.4, 0.12)), Paint::Bone);
        self.fountain = Some(o + Vec3::new(0.0, g + 2.95, 0.0));
        self.areas.push(Area { lo: at - Vec2::splat(9.0), hi: at + Vec2::splat(9.0), kind: AreaKind::Plaza });
        // Lamps around the square.
        for i in 0..6 {
            let a = i as f32 * TAU / 6.0 + 0.3;
            let p = at + Vec2::from_angle(a) * 8.0;
            self.props.push(Prop { kind: PropKind::Lamp, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), yaw: a, scale: 1.0 });
        }
        let _ = rng;
    }

    /// Bins, barrels, benches, mailboxes, crate stacks and parked cars along the streets.
    fn street_clutter(&mut self, rng: &mut Rng) {
        let (n, s) = self.grid();
        let kinds = [(ClutterKind::Bin, 14), (ClutterKind::Barrel, 10), (ClutterKind::Bench, 8), (ClutterKind::Mailbox, 6), (ClutterKind::Crates, 8), (ClutterKind::Car, 6)];
        for (kind, count) in kinds {
            let count = (count as f32 * s * s).round() as usize;
            let mut placed = 0;
            for _ in 0..count * 12 {
                if placed >= count {
                    break;
                }
                // Streets run between the lots on the 21 m grid.
                let along = rng.range(-55.0, 55.0) * s;
                let street = (rng.below(2 * n as usize + 1) as f32 - n as f32) * LOT + LOT * 0.5 * if rng.chance(0.5) { 1.0 } else { -1.0 };
                let across = rng.range(-2.6, 2.6);
                let on_x = rng.chance(0.5);
                let p = if on_x { Vec2::new(along, street + across) } else { Vec2::new(street + across, along) };
                let turned = !on_x;
                let half = kind.half();
                let reach = half.x.max(half.z) + 0.8;
                if p.x.abs() > 54.0 * s || p.length() < 6.0 || self.occupied(p, reach) || self.clutter.iter().any(|c| Vec2::new(c.pos.x, c.pos.z).distance(p) < reach + 1.5) {
                    continue;
                }
                self.clutter.push(Clutter { kind, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), turned, yaw: 0.0 });
                placed += 1;
            }
        }
    }

    /// Trees along the streets, bushes by the walls, and grass wherever nothing is built.
    fn greenery(&mut self, rng: &mut Rng) {
        let look = self.recipe.biome.look();
        let lush = look.grass[1] > look.grass[0] && look.grass[1] > look.grass[2] * 0.9;
        let (n, s) = self.grid();
        // Street trees on the lot corners, where they never block a doorway.
        for gx in -n..=n {
            for gz in -n..=n {
                if !rng.chance(0.45) {
                    continue;
                }
                let p = Vec2::new(gx as f32 * LOT + LOT * 0.5, gz as f32 * LOT + LOT * 0.5) + Vec2::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
                if p.length() < 7.0 || self.occupied(p, 1.2) || p.x.abs() > 52.0 * s {
                    continue;
                }
                self.props.push(Prop { kind: PropKind::Tree, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), yaw: rng.range(0.0, TAU), scale: rng.range(3.6, 5.2) });
            }
        }
        for _ in 0..(40.0 * s * s) as usize {
            let p = Vec2::new(rng.range(-60.0, 60.0), rng.range(-60.0, 60.0)) * s;
            if self.occupied(p, 0.9) || p.length() < 5.0 {
                continue;
            }
            self.props.push(Prop { kind: PropKind::Bush, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), yaw: rng.range(0.0, TAU), scale: rng.range(0.7, 1.2) });
        }
        // Grass tufts: dense where it is green, sparse elsewhere.
        let tufts = (if lush { 2600.0 } else { 900.0 } * s * s) as usize;
        for _ in 0..tufts {
            let p = Vec2::new(rng.range(-70.0, 70.0), rng.range(-70.0, 70.0)) * s;
            let h = self.height(p.x, p.y);
            if h < self.water + 0.3 || self.occupied(p, 0.3) {
                continue;
            }
            self.grass.push(Vec3::new(p.x, h, p.y));
        }
    }

    /// An open lot with low walls and planters: cover without a roof.
    fn courtyard(&mut self, rng: &mut Rng, c: Vec2) {
        let g = self.height(c.x, c.y);
        for (dx, dz, long_x) in [(-6.0, 0.0, false), (6.0, 0.0, false), (0.0, -6.0, true), (0.0, 6.0, true)] {
            if rng.chance(0.75) {
                let (hx, hz) = if long_x { (3.0, 0.25) } else { (0.25, 3.0) };
                let (x, z) = (c.x + dx, c.y + dz);
                // Footed on the lowest ground under it, so no end hangs over a dip.
                let low = [(x - hx, z - hz), (x + hx, z + hz), (x, z)].iter().map(|(x, z)| self.height(*x, *z)).fold(g, f32::min);
                self.solid(Aabb::span(Vec3::new(x - hx, low.min(g - 0.1), z - hz), Vec3::new(x + hx, g + COVER_HEIGHT, z + hz)), Paint::Concrete);
            }
        }
        self.solid(Aabb::new(Vec3::new(c.x, g + 0.4, c.y), Vec3::new(1.2, 0.5, 1.2)), Paint::Concrete);
        // Water in the planter: a skin on top, nothing to sink into.
        self.decor(Aabb::new(Vec3::new(c.x, g + 0.915, c.y), Vec3::new(0.9, 0.02, 0.9)), Paint::Blue);
    }

    fn place_deposit(&mut self, rng: &mut Rng, island: Island, band: (f32, f32), ore: Ore) {
        for _ in 0..40 {
            let p = island.center + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(band.0, band.1);
            let y = self.height(p.x, p.y);
            let spaced = self.deposits.iter().all(|d| Vec2::new(d.pos.x, d.pos.z).distance(p) > 7.0);
            if y > 0.45 && spaced {
                let amount = match ore {
                    Ore::Iron => 420.0,
                    Ore::Copper => 320.0,
                    Ore::Aether => 200.0,
                } * rng.range(0.8, 1.3);
                self.deposits.push(Deposit { pos: Vec3::new(p.x, y, p.y), ore, amount });
                return;
            }
        }
    }

    /// Number of terrain chunks along one axis for a given chunk size (in cells).
    pub fn chunks_per_side(&self, chunk_cells: usize) -> usize {
        (self.side - 1).div_ceil(chunk_cells)
    }

    /// Flat-shaded, vertex-coloured triangles for one chunk of terrain.
    pub fn chunk(&self, cx: usize, cz: usize, chunk_cells: usize) -> TerrainChunk {
        self.chunk_in(cx, cz, chunk_cells, 1)
    }

    /// The same in squares of `step` cells (which has to divide the chunk), for the distance,
    /// and how far it is off anywhere. With `step` cells to spare at the map's edge it falls
    /// back to single ones.
    pub fn plain_chunk(&self, cx: usize, cz: usize, chunk_cells: usize, step: usize) -> (TerrainChunk, f32) {
        let mut off = 0.0f32;
        let last = self.side - 1;
        for iz in (cz * chunk_cells..((cz + 1) * chunk_cells).min(last)).step_by(step) {
            for ix in (cx * chunk_cells..((cx + 1) * chunk_cells).min(last)).step_by(step) {
                if ix + step > last || iz + step > last {
                    continue;
                }
                let h = |dx: usize, dz: usize| self.heights[(iz + dz) * self.side + ix + dx];
                let (a, b, c, d) = (h(0, 0), h(step, 0), h(0, step), h(step, step));
                for dz in 0..=step {
                    for dx in 0..=step {
                        let (u, v) = (dx as f32 / step as f32, dz as f32 / step as f32);
                        let flat = if u + v <= 1.0 { a + (b - a) * u + (c - a) * v } else { d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v) };
                        off = off.max((flat - h(dx, dz)).abs());
                    }
                }
            }
        }
        // (Where turf, sand and rock meet a plainer version shows long before its shape does.)
        let middle = |c: usize| (c * chunk_cells + chunk_cells / 2) as f32 * self.recipe.cell - self.recipe.half_extent;
        if self.recipe.layout.is_country() && battlefield::near_shore(self.recipe.layout, Vec2::new(middle(cx), middle(cz))) {
            off = off.max(0.04 * step as f32);
        }
        (self.chunk_in(cx, cz, chunk_cells, step), off)
    }

    fn chunk_in(&self, cx: usize, cz: usize, chunk_cells: usize, step: usize) -> TerrainChunk {
        let (sand, grass, high) = self.ground_colors();
        // Where the bare rock starts: on the mountain the terraces stay green.
        let (low, top) = if self.recipe.layout == Layout::Mountainside { (0.74, 34.0) } else { (0.74, 3.3) };
        // Every corner has a colour of its own and the faces run from one to the next, so that sand
        // goes over into grass, and grass into rock, by degrees.
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| Vec3::from(a).lerp(Vec3::from(b), t).to_array();
        let soft = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        let tone = |ix: usize, iz: usize, k: usize| -> [f32; 3] {
            let last = self.side - 1;
            let (cell, half) = (self.recipe.cell, self.recipe.half_extent);
            let h = |x: usize, z: usize| self.heights[z * self.side + x];
            let (l, r, n, f) = (ix.saturating_sub(k), (ix + k).min(last), iz.saturating_sub(k), (iz + k).min(last));
            let up = Vec3::new((h(l, iz) - h(r, iz)) / ((r - l) as f32 * cell), 1.0, (h(ix, n) - h(ix, f)) / ((f - n) as f32 * cell)).normalize().y;
            let (p, y) = (Vec2::new(ix as f32 * cell - half, iz as f32 * cell - half), h(ix, iz));
            let base = if let Some(land) = &self.land {
                land.color(self.rock(p), p, y, up, self.water)
            } else if self.recipe.layout.is_country() {
                battlefield::color(self.recipe.layout, p, y, up, self.water)
            } else {
                let ragged = 0.35 * crate::noise::fbm(self.recipe.seed ^ 0xb1e, p.x * 0.11, p.y * 0.11, 2);
                // The green is not one green: parched here, lush there, trodden bare in places.
                let field = |salt: u64, scale: f32| crate::noise::fbm(self.recipe.seed ^ salt, p.x * scale, p.y * scale, 3);
                let grass = mix(grass, (Vec3::from(grass) * Vec3::new(0.72, 0.86, 0.70)).to_array(), soft(field(0x1a5, 0.03) * 2.2 + 0.1));
                let grass = mix(grass, (Vec3::from(grass) * Vec3::new(1.22, 1.06, 0.82)).to_array(), soft(field(0xd21, 0.05) * 2.4 - 0.1) * 0.8);
                let grass = mix(grass, sand, soft((field(0x73d, 0.075) - 0.2) * 5.0) * 0.6);
                let c = mix(sand, grass, soft((y - low + ragged) / 0.7 + 0.5));
                mix(c, high, soft((y - top + ragged * 2.0) / 1.6 + 0.5).max(soft((0.86 - up) / 0.09)))
            };
            let deep = if y < self.water { 0.72 } else { 1.0 };
            base.map(|ch| srgb_to_linear((ch * deep).clamp(0.0, 1.0)))
        };
        let wide = chunk_cells + 1;
        let mut tones: Vec<Option<[f32; 3]>> = vec![None; wide * wide];
        let kinds = cover::kinds(self.recipe.layout, self.recipe.biome);
        let mut lies: Vec<Option<cover::Shares>> = vec![None; wide * wide];
        let lie = |ix: usize, iz: usize| {
            let last = self.side - 1;
            let h = |x: usize, z: usize| self.heights[z * self.side + x];
            let (l, r, n, f) = (ix.saturating_sub(1), (ix + 1).min(last), iz.saturating_sub(1), (iz + 1).min(last));
            let up = Vec3::new((h(l, iz) - h(r, iz)) / ((r - l) as f32 * self.recipe.cell), 1.0, (h(ix, n) - h(ix, f)) / ((f - n) as f32 * self.recipe.cell)).normalize().y;
            let p = Vec2::new(ix as f32, iz as f32) * self.recipe.cell - self.recipe.half_extent;
            self.cover(p, h(ix, iz), up, low, top)
        };
        let mut out = TerrainChunk::default();
        let mut rng = Rng::new(self.recipe.seed ^ ((cx as u64) << 20) ^ cz as u64);
        let (cell, half) = (self.recipe.cell, self.recipe.half_extent);
        for iz in cz * chunk_cells..((cz + 1) * chunk_cells).min(self.side - 1) {
            for ix in cx * chunk_cells..((cx + 1) * chunk_cells).min(self.side - 1) {
                // (Distant ground: one square in place of sixteen cells, drawn from its corner.)
                let (blocks, bx, bz) = ((self.side - 1) / land::COARSE, ix / land::COARSE, iz / land::COARSE);
                let coarse = if bx < blocks && bz < blocks { self.coarse.get(bz * blocks + bx).map_or(1, |k| *k as usize) } else { 1 };
                let fits = |n: usize| ix / n * n + n < self.side && iz / n * n + n < self.side;
                let k = coarse.max(step);
                let k = if fits(k) { k } else { 1 };
                if ix % k != 0 || iz % k != 0 {
                    continue;
                }
                let p = |dx: usize, dz: usize| { let (dx, dz) = (dx * k, dz * k); Vec3::new((ix + dx) as f32 * cell - half, self.heights[(iz + dz) * self.side + ix + dx], (iz + dz) as f32 * cell - half) };
                let (a, b, c, d) = (p(0, 0), p(1, 0), p(0, 1), p(1, 1));
                let halves = if k == 1 && self.leans(ix, iz) { [[a, c, d], [a, d, b]] } else { [[a, c, b], [b, c, d]] };
                for [a, b, c] in halves {
                    let normal = (b - a).cross(c - a).normalize();
                    // (A little off from face to face, for the grain of it.)
                    let shade = 1.0 + rng.range(-0.07, 0.06) / k as f32;
                    let mut own_covers = [cover::Shares::default(); 3];
                    for (n, point) in [a, b, c].into_iter().enumerate() {
                        out.positions.push(point.to_array());
                        out.normals.push(normal.to_array());
                        let corner = |v: f32| ((v + half) / cell).round() as usize;
                        let (px, pz) = (corner(point.x), corner(point.z));
                        let own = (pz - cz * chunk_cells) * wide + px - cx * chunk_cells;
                        let [r, g, b] = *tones[own].get_or_insert_with(|| tone(px, pz, k));
                        out.colors.push([r * shade, g * shade, b * shade, 1.0]);
                        own_covers[n] = *lies[own].get_or_insert_with(|| lie(px, pz));
                    }
                    out.covers.extend(cover::code(&kinds, &own_covers));
                }
            }
        }
        out
    }
}

/// The runs of a wall (`length` long) that stand on its foot between its doorways: (start, end, 0, _).
/// The solid pieces of a wall with `openings` cut out of it: (start, end, bottom, top).
pub(crate) fn wall_pieces(openings: &[(f32, f32, f32, f32)], length: f32, height: f32) -> Vec<(f32, f32, f32, f32)> {
    let mut pieces = Vec::new();
    let mut cursor = 0.0;
    let mut sorted = openings.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (u0, u1, y0, y1) in sorted {
        pieces.push((cursor, u0, 0.0, height));
        if y0 > 0.0 {
            pieces.push((u0, u1, 0.0, y0));
        }
        if y1 < height {
            pieces.push((u0, u1, y1, height));
        }
        cursor = u1;
    }
    pieces.push((cursor, length, 0.0, height));
    pieces
}

fn pieces_at_foot(openings: &[(f32, f32, f32, f32)], length: f32) -> Vec<(f32, f32, f32, f32)> {
    let mut doors: Vec<(f32, f32)> = openings.iter().filter(|o| o.2 <= 0.0).map(|o| (o.0, o.1)).collect();
    doors.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut cursor = 0.0;
    for (a, b) in doors {
        out.push((cursor, a, 0.0, 0.0));
        cursor = b;
    }
    out.push((cursor, length, 0.0, 0.0));
    out
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// RGBA8 sRGB pixels for a skybox cubemap, faces in +X, -X, +Y, -Y, +Z, -Z order: a graded
/// sky, a glowing sun or a moon and stars, and soft banks of cloud. The faces are painted on a
/// thread each.
pub fn sky_cubemap(look: &BiomeLook, night: bool, size: u32) -> Vec<u8> {
    std::thread::scope(|scope| {
        let faces: Vec<_> = (0..6).map(|face| scope.spawn(move || sky_face(look, night, size, face))).collect();
        faces.into_iter().flat_map(|face| face.join().expect("sky painter")).collect()
    })
}

fn sky_face(look: &BiomeLook, night: bool, size: u32, face: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    let sun = Vec3::new(-0.54, 0.21, 0.81).normalize();
    let (horizon, zenith) = if night { (Vec3::new(0.10, 0.13, 0.22), Vec3::new(0.012, 0.018, 0.05)) } else { (Vec3::from(look.horizon), Vec3::from(look.zenith)) };
    let sea = if night { Vec3::new(0.03, 0.06, 0.10) } else { Vec3::from(look.water) * 1.25 };
    let smooth = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for y in 0..size {
        for x in 0..size {
            let u = 2.0 * (x as f32 + 0.5) / size as f32 - 1.0;
            let v = 2.0 * (y as f32 + 0.5) / size as f32 - 1.0;
            let d = match face {
                0 => Vec3::new(1.0, -v, -u),
                1 => Vec3::new(-1.0, -v, u),
                2 => Vec3::new(u, 1.0, v),
                3 => Vec3::new(u, -1.0, -v),
                4 => Vec3::new(u, -v, 1.0),
                _ => Vec3::new(-u, -v, -1.0),
            }
            .normalize();
            let elev = d.y.max(0.0);
            let mut rgb = horizon.lerp(zenith, elev.powf(0.52));
            if d.y < 0.0 {
                rgb = rgb.lerp(sea, (-d.y * 3.0).min(1.0));
            }
            let angle = d.dot(sun);
            if night {
                // Stars: one here and there on a lattice over the face, some brighter.
                let (cu, cv) = ((u * 70.0).floor(), (v * 70.0).floor());
                let h = noise::value(0x57a2 + u64::from(face), cu * 12.9898 + cv * 4.1414, cv * 78.233);
                let off = Vec2::new((u * 70.0).fract().abs() - 0.5, (v * 70.0).fract().abs() - 0.5).length();
                if d.y > 0.02 && h > 0.93 {
                    rgb = rgb.lerp(Vec3::new(0.85, 0.92, 1.0), ((h - 0.93) * 16.0).min(1.0) * (1.0 - off * 2.2).clamp(0.0, 1.0));
                }
                rgb = rgb.lerp(Vec3::new(0.35, 0.45, 0.62), ((angle - 0.93) / 0.07).clamp(0.0, 1.0).powi(3) * 0.4);
                rgb = rgb.lerp(Vec3::new(0.82, 0.88, 0.96), smooth(0.9972, 0.9979, angle));
            } else {
                rgb = rgb.lerp(Vec3::new(1.0, 0.79, 0.49), ((angle - 0.82) / 0.18).clamp(0.0, 1.0).powi(3) * 0.65);
                rgb = rgb.lerp(Vec3::new(1.0, 0.94, 0.72), smooth(0.9956, 0.9966, angle));
            }
            // Clouds lie on a flat sheet overhead, so they shrink and crowd toward the horizon.
            if elev > 0.015 {
                let sheet = Vec2::new(d.x, d.z) / (elev + 0.16);
                let fbm = |p: Vec2| noise::value(0xc10d, p.x, p.y) * 0.52 + noise::value(0xc10e, p.x * 2.1, p.y * 2.1) * 0.27 + noise::value(0xc10f, p.x * 4.3, p.y * 4.3) * 0.14 + noise::value(0xc110, p.x * 9.1, p.y * 9.1) * 0.07;
                let p = Vec2::new(sheet.x * 1.1, sheet.y * 1.7);
                let thick = fbm(p);
                let cover = smooth(0.5, 0.74, thick) * smooth(0.015, 0.16, elev) * if night { 0.35 } else { 0.85 };
                if cover > 0.0 {
                    // Lit from the sun's side: brighter where the cloud thins toward it.
                    let lit = ((thick - fbm(p + Vec2::new(sun.x, sun.z) * 0.12)) * 3.2 + 0.55).clamp(0.0, 1.0);
                    let (shade, bright) = if night { (Vec3::new(0.05, 0.07, 0.12), Vec3::new(0.17, 0.2, 0.3)) } else { (horizon.lerp(zenith, 0.35) * 0.9, horizon.lerp(Vec3::new(1.0, 0.97, 0.92), 0.72)) };
                    rgb = rgb.lerp(shade.lerp(bright, lit), cover);
                }
            }
            // A touch of noise, so the gradient never shows bands.
            let grain = ((x.wrapping_mul(0x9e37) ^ y.wrapping_mul(0x79b9) ^ (x * y)) & 0xff) as f32 / 255.0 - 0.5;
            pixels.extend(rgb.to_array().map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5 + grain) as u8));
            pixels.push(255);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World::generate(WorldRecipe::archipelago(0x45eab1, Biome::EmberAtoll))
    }

    #[test]
    fn base_is_dry_and_edges_are_sea() {
        let w = world();
        assert!(w.height(w.spawn.x, w.spawn.y) > w.water + 0.5);
        assert!(w.height(w.core.x, w.core.y) > w.water + 0.5);
        assert!(w.height(150.0, 150.0) < w.water);
        assert!(w.walkable(w.spawn.x, w.spawn.y) && !w.walkable(150.0, 150.0));
    }

    #[test]
    fn generation_is_deterministic() {
        let (a, b) = (world(), world());
        assert_eq!(a.heights, b.heights);
        assert_eq!(a.deposits.len(), b.deposits.len());
        assert!(a.deposits.len() >= 20, "expected plenty of ore, got {}", a.deposits.len());
        assert!(a.deposits.iter().any(|d| d.ore == Ore::Aether));
    }

    #[test]
    fn sandbars_connect_every_islet() {
        let w = world();
        for island in &w.islands[1..] {
            let steps = 200;
            for i in 0..=steps {
                let p = island.center * (i as f32 / steps as f32);
                assert!(w.walkable(p.x, p.y), "gap in sandbar at {p:?} (h={})", w.height(p.x, p.y));
            }
        }
    }

    #[test]
    fn landings_are_offshore() {
        let w = world();
        assert_eq!(w.landings.len(), 20);
        for l in &w.landings {
            assert!(w.height(l.x, l.y) < w.water, "landing {l:?} is on land");
        }
    }

    /// Nothing solid in a robot's body standing at a spawn point (ceilings far overhead and
    /// floors underfoot are fine).
    /// Pairs of drawn blocks with faces in one plane, facing the same way, overlapping, in
    /// different paints: they would flicker against each other (z-fighting).
    fn flickering(w: &World, drawn: impl Fn(&Block) -> Aabb) -> Vec<(Block, Block)> {
        let blocks: Vec<(Block, Aabb)> = w.blocks.iter().filter(|b| !b.hidden).map(|b| (*b, drawn(b))).collect();
        let mut cells: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
        let cell = |v: f32| (v / 8.0).floor() as i32;
        for (i, (_, b)) in blocks.iter().enumerate() {
            let (lo, hi) = (b.center - b.half, b.center + b.half);
            for cx in cell(lo.x)..=cell(hi.x) {
                for cz in cell(lo.z)..=cell(hi.z) {
                    cells.entry((cx, cz)).or_default().push(i);
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        let mut found = Vec::new();
        for list in cells.values() {
            for (n, &i) in list.iter().enumerate() {
                for &j in &list[n + 1..] {
                    let ((ba, a), (bb, b)) = (blocks[i], blocks[j]);
                    if ba.paint == bb.paint || !seen.insert((i.min(j), i.max(j))) {
                        continue;
                    }
                    let (alo, ahi, blo, bhi) = (a.center - a.half, a.center + a.half, b.center - b.half, b.center + b.half);
                    let clash = (0..3).any(|axis| {
                        let others = [(axis + 1) % 3, (axis + 2) % 3];
                        let overlap = others.iter().all(|&o| ahi[o].min(bhi[o]) - alo[o].max(blo[o]) > 1e-3);
                        overlap && ((ahi[axis] - bhi[axis]).abs() < 2e-5 || (alo[axis] - blo[axis]).abs() < 2e-5)
                    });
                    if clash {
                        found.push((ba, bb));
                    }
                }
            }
        }
        found
    }

    #[test]
    fn no_two_drawn_faces_share_a_plane() {
        let mut maps: Vec<(String, World)> = Theme::ALL.into_iter().map(|t| (format!("{t:?}"), World::generate(WorldRecipe::themed(9, Biome::IronShoals, t)))).collect();
        for layout in Layout::VERSUS.into_iter().chain(Layout::ROAM).filter(|l| *l != Layout::Town) {
            maps.push((format!("{layout:?}"), World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear))));
        }
        for (what, w) in &maps {
            let raw = flickering(w, |b| b.aabb).len();
            let drawn = flickering(w, Block::drawn);
            eprintln!("{what}: {raw} flush pairs as built, {} as drawn", drawn.len());
            for (a, b) in drawn.iter().take(5) {
                eprintln!("  {:?} {:?} / {:?} {:?}", a.paint, a.aabb, b.paint, b.aabb);
            }
            // A pair whose faces were a hair apart as built can, by bad luck, meet as drawn.
            assert!(drawn.len() <= 3, "{what}: {} pairs of faces flicker", drawn.len());
        }
    }

    /// Blocks hanging in the air: off the ground and touching no other block.
    fn floating(w: &World) -> Vec<Block> {
        let mut cells: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
        let cell = |v: f32| (v / 8.0).floor() as i32;
        for (i, b) in w.blocks.iter().enumerate() {
            let (lo, hi) = (b.aabb.min(), b.aabb.max());
            for cx in cell(lo.x)..=cell(hi.x) {
                for cz in cell(lo.z)..=cell(hi.z) {
                    cells.entry((cx, cz)).or_default().push(i);
                }
            }
        }
        let mut found = Vec::new();
        for (i, b) in w.blocks.iter().enumerate() {
            let (lo, hi) = (b.aabb.min(), b.aabb.max());
            let near = Aabb { half: b.aabb.half + 0.02, ..b.aabb };
            let ground = [(lo.x, lo.z), (hi.x, lo.z), (lo.x, hi.z), (hi.x, hi.z), (b.aabb.center.x, b.aabb.center.z)].iter().map(|(x, z)| w.height(*x, *z)).fold(f32::MIN, f32::max);
            // Holograms (the station's holo-table map) float on purpose.
            if lo.y <= ground + 0.05 || lo.y <= w.water + 0.05 || (b.paint == Paint::Blue && !b.solid) {
                continue;
            }
            let touches = (cell(lo.x)..=cell(hi.x)).flat_map(|cx| (cell(lo.z)..=cell(hi.z)).map(move |cz| (cx, cz))).any(|key| {
                cells.get(&key).is_some_and(|list| {
                    list.iter().any(|&j| {
                        let o = &w.blocks[j].aabb;
                        j != i && near.overlaps(o)
                    })
                })
            });
            if !touches {
                found.push(*b);
            }
        }
        found
    }

    #[test]
    fn nothing_hangs_in_the_air() {
        for seed in [1, 3, 9, 10, 17, 22] {
            let mut maps: Vec<(String, World)> = Theme::ALL.into_iter().map(|t| (format!("{t:?} {seed}"), World::generate(WorldRecipe::themed(seed, Biome::IronShoals, t)))).collect();
            maps.extend(grid_towns(seed));
            if seed == 9 {
                for layout in Layout::VERSUS.into_iter().chain(Layout::ROAM).filter(|l| *l != Layout::Town) {
                    maps.push((format!("{layout:?}"), World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear))));
                }
            }
            for (what, w) in &maps {
                let found = floating(w);
                let mut kinds = std::collections::HashSet::new();
                for b in found.iter().filter(|b| kinds.insert((b.paint, (b.aabb.half * 20.0).round().to_array().map(|v| v as i32)))).take(12) {
                    eprintln!("{what}: floating {:?} {} at {:?} half {:?}, ground {}", b.paint, if b.solid { "solid" } else { "decor" }, b.aabb.center, b.aabb.half, w.height(b.aabb.center.x, b.aabb.center.z));
                }
                assert!(found.is_empty(), "{what}: {} blocks hang in the air", found.len());
            }
        }
    }

    #[test]
    fn props_stand_clear_and_ladders_reach_roofs() {
        let mut maps: Vec<(String, World)> = Vec::new();
        for seed in [1, 3, 9, 17] {
            maps.extend(Theme::ALL.into_iter().map(|t| (format!("{t:?} {seed}"), World::generate(WorldRecipe::themed(seed, Biome::IronShoals, t)))));
            maps.extend(grid_towns(seed));
        }
        for layout in Layout::VERSUS.into_iter().chain(Layout::ROAM).filter(|l| *l != Layout::Town) {
            maps.push((format!("{layout:?}"), World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear))));
        }
        for (what, w) in &maps {
            // No tree, rock or crate grown into a wall: anything standing up out of the ground
            // where a prop stands must be lower than the prop's footing allows.
            for prop in &w.props {
                let Some(half) = prop.solid_half() else { continue };
                let own = Aabb::new(prop.pos + Vec3::Y * half.y, half - 0.05);
                let inside = w.blocks.iter().find(|b| {
                    b.solid && b.aabb.top() > prop.pos.y + 0.45 && b.aabb.overlaps(&own)
                });
                assert!(inside.is_none(), "{what}: a {:?} at {:?} grows into {:?}", prop.kind, prop.pos, inside.map(|b| (b.paint, b.aabb)));
            }
            // The same for cars, barrels and crates.
            for item in &w.clutter {
                let own = Aabb::new(item.center(), item.half() - 0.05).turned(item.yaw);
                let inside = w.blocks.iter().find(|b| {
                    b.solid && b.aabb.top() > item.pos.y + 0.45 && b.aabb.overlaps(&own)
                });
                assert!(inside.is_none(), "{what}: a {:?} at {:?} sits inside {:?}", item.kind, item.pos, inside.map(|b| b.aabb));
            }
            // Every ladder comes out on something to stand on at its top.
            for ladder in &w.ladders {
                let behind = ladder.foot - Vec3::new(ladder.out.x, 0.0, ladder.out.y) * 0.5;
                let landing = w.blocks.iter().any(|b| {
                    b.solid && (b.aabb.top() - ladder.top).abs() < 0.45 && b.aabb.touches(behind.x, behind.z, 0.3)
                });
                assert!(landing, "{what}: the ladder at {:?} reaches nothing at {}", ladder.foot, ladder.top);
            }
        }
    }

    /// Solid blocks that stand on the ground somewhere but hang over it elsewhere: a foundation,
    /// stair flight, terrace or wall whose underside is well clear of the ground at a corner or an
    /// edge, with nothing under it there - stairs that stop short of the slope, a slab hanging off
    /// a cliff top. (Things built to stand clear - floors on walls, decks on legs - are held by
    /// blocks under them, or stand nowhere near the ground.)
    fn hanging_edges(w: &World, gap: f32) -> Vec<(Block, Vec3)> {
        let solids: Vec<&Block> = w.blocks.iter().filter(|b| b.solid).collect();
        let mut cells: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
        let cell = |v: f32| (v / 8.0).floor() as i32;
        for (i, b) in solids.iter().enumerate() {
            let (lo, hi) = (b.aabb.min(), b.aabb.max());
            for cx in cell(lo.x)..=cell(hi.x) {
                for cz in cell(lo.z)..=cell(hi.z) {
                    cells.entry((cx, cz)).or_default().push(i);
                }
            }
        }
        let mut found = Vec::new();
        for (i, b) in solids.iter().enumerate() {
            let lo = b.aabb.min();
            // Thin rails and posts are not walked on; tiny pieces are furniture.
            let half = b.aabb.half;
            // (Nor are bridges: their ends hold them.)
            if half.y < 0.2 && half.x.max(half.z) > 2.5 && half.x.min(half.z) <= 2.5 {
                continue;
            }
            if half.x < 0.3 || half.z < 0.3 || lo.y < w.water - 0.5 {
                continue;
            }
            // A step of a hand's width under an edge (a deck on its pier) still meets it.
            let inset = 0.15;
            let mut spots = Vec::new();
            for u in 0..=4 {
                for v in 0..=4 {
                    if u % 4 == 0 || v % 4 == 0 {
                        let at = Vec2::new((half.x - inset) * (u as f32 * 0.5 - 1.0), (half.z - inset) * (v as f32 * 0.5 - 1.0));
                        spots.push(Vec2::new(b.aabb.center.x, b.aabb.center.z) + crate::collide::turned(at, b.aabb.yaw));
                    }
                }
            }
            let clearance = |p: &Vec2| lo.y - w.height(p.x, p.y);
            // Only what is founded on the ground: its underside meets it somewhere.
            if !spots.iter().any(|p| clearance(p) < 0.3) {
                continue;
            }
            for p in &spots {
                if clearance(p) <= gap || w.height(p.x, p.y) < w.water {
                    continue;
                }
                let held = cells.get(&(cell(p.x), cell(p.y))).is_some_and(|list| {
                    list.iter().any(|&j| {
                        let o = &solids[j].aabb;
                        j != i && o.top() >= lo.y - 0.05 && o.bottom() < lo.y + 0.05 && o.touches(p.x, p.y, 0.02)
                    })
                });
                if !held {
                    found.push((**b, Vec3::new(p.x, lo.y, p.y)));
                    break;
                }
            }
        }
        found
    }

    #[test]
    fn walkable_structures_meet_the_ground() {
        let mut maps: Vec<(String, World)> = Vec::new();
        for layout in Layout::VERSUS.into_iter().chain(Layout::ROAM).filter(|l| *l != Layout::Town && !l.is_grid_town()) {
            maps.push((format!("{layout:?}"), World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear))));
        }
        for seed in [3, 9] {
            maps.extend(Theme::ALL.into_iter().map(|t| (format!("{t:?} {seed}"), World::generate(WorldRecipe::themed(seed, Biome::IronShoals, t)))));
            maps.extend(grid_towns(seed));
        }
        let mut total = 0;
        for (what, w) in &maps {
            // (On the wild maps things stand on real slopes: wrecks and stores lie a little uneven.)
            let found = hanging_edges(w, if w.recipe.layout.is_wild() { 0.6 } else { 0.35 });
            for (b, at) in found.iter().take(8) {
                eprintln!("{what}: {:?} {:?}..{:?} hangs {:.2} m over the ground at {at:?}", b.paint, b.aabb.min(), b.aabb.max(), at.y - w.height(at.x, at.z));
            }
            if !found.is_empty() {
                eprintln!("{what}: {} hanging", found.len());
            }
            total += found.len();
            // No sheet of thin decoration standing in the air either: rails are rods on posts,
            // not panels hung over a flight of stairs.
            let support = |x: f32, z: f32, y: f32| w.blocks.iter().filter(|o| o.solid && o.aabb.touches(x, z, 0.02) && o.aabb.top() <= y + 0.05).map(|o| o.aabb.top()).fold(w.height(x, z), f32::max);
            let panels: Vec<&Block> = w
                .blocks
                .iter()
                .filter(|b| !b.solid && !b.hidden && b.aabb.half.min_element() < 0.06 && b.aabb.half.y > 1.0 && b.aabb.half.x.max(b.aabb.half.z) > 1.0)
                .filter(|b| {
                    // Both ends of its bottom edge stand on something.
                    let (lo, hi) = (b.aabb.min(), b.aabb.max());
                    let ends = if hi.x - lo.x > hi.z - lo.z { [(lo.x + 0.05, b.aabb.center.z), (hi.x - 0.05, b.aabb.center.z)] } else { [(b.aabb.center.x, lo.z + 0.05), (b.aabb.center.x, hi.z - 0.05)] };
                    ends.iter().any(|(x, z)| lo.y - support(*x, *z, lo.y) > 0.5)
                })
                .collect();
            for b in panels.iter().take(4) {
                eprintln!("{what}: a {:?} panel {:?}..{:?} hangs in the air", b.paint, b.aabb.min(), b.aabb.max());
            }
            total += panels.len();
        }
        assert_eq!(total, 0, "structures hang over the ground");
    }

    #[test]
    fn every_room_floor_reads_apart_from_its_walls() {
        let mut maps: Vec<(String, World)> = Theme::ALL.into_iter().map(|t| (format!("{t:?}"), World::generate(WorldRecipe::themed(9, Biome::IronShoals, t)))).collect();
        maps.extend(grid_towns(9));
        for layout in Layout::VERSUS.into_iter().chain(Layout::ROAM).filter(|l| *l != Layout::Town && !l.is_grid_town()) {
            maps.push((format!("{layout:?}"), World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear))));
        }
        for (what, w) in &maps {
            assert!(!w.rooms.is_empty() || w.recipe.layout == Layout::SpaceStation, "{what}: no rooms recorded");
            for (floor, walls) in &w.rooms {
                assert_ne!(floor, walls, "{what}: a floor painted like its walls");
                assert!(floor.contrast(*walls) >= interiors::FLOOR_CONTRAST, "{what}: a {floor:?} floor against {walls:?} walls is too alike ({})", floor.contrast(*walls));
            }
            // And the floors the rooms got are really drawn: the floor finishes are on the map.
            let finishes: std::collections::HashSet<Paint> = w.rooms.iter().map(|r| r.0).collect();
            assert!(finishes.iter().all(|f| w.blocks.iter().any(|b| b.paint == *f && !b.solid)), "{what}: a recorded floor is missing");
        }
        // Homes are furnished as homes: beds, sofas and kitchens somewhere in the suburbs.
        let w = &maps[0].1;
        assert!(w.blocks.iter().filter(|b| b.solid && b.paint == Paint::Porcelain && b.aabb.half.y > 0.85).count() >= 3, "no fridges in the suburbs");
        assert!(w.dressing.iter().filter(|p| p.size.y < 0.02 && p.size.x > 1.5).count() > 10, "no rugs in the suburbs");
    }

    #[test]
    fn cars_have_breakable_windows() {
        let mut checked = 0;
        for (what, w) in [("Suburbs", World::generate(WorldRecipe::themed(9, Biome::IronShoals, Theme::Suburbs))), ("Mountainside", World::generate(WorldRecipe::preset(Layout::Mountainside, Biome::IronShoals, Weather::Clear)))] {
            for (i, car) in w.clutter.iter().enumerate().filter(|(_, c)| c.kind == ClutterKind::Car) {
                let panes: Vec<&WindowSpec> = w.windows.iter().filter(|p| p.vehicle == Some(i as u16)).collect();
                assert_eq!(panes.len(), CAR_WINDOWS.len(), "{what}: car {i} has {} windows", panes.len());
                let (c, h) = (car.center(), car.half());
                for pane in panes {
                    let mid = pane.center + Vec3::Y * pane.height * 0.5;
                    // The glass is in the car's body, above its waist and under its roof.
                    assert!((mid - c).abs().cmple(h + Vec3::splat(0.01)).all(), "{what}: a window of car {i} at {mid:?} is outside it ({c:?} +- {h:?})");
                    assert!(pane.center.y > car.pos.y + 0.7 && mid.y < car.pos.y + 1.45);
                    // A shot at the car's side straight through the glass passes the hit box.
                    let (bc, bh) = pane.hit_box(&w.clutter);
                    assert!((mid - bc).abs().cmple(bh + Vec3::splat(1e-3)).all());
                    let axis = if pane.along_x { 2 } else { 0 };
                    let mut skin = mid;
                    skin[axis] = c[axis] + (mid[axis] - c[axis]).signum() * h[axis];
                    assert!((skin - bc).abs().cmple(bh).all(), "{what}: a round stopping on the car's skin by the window misses it");
                    checked += 1;
                }
            }
        }
        assert!(checked >= 30, "only {checked} car windows");
    }

    /// Silos and water towers are drawn as true cylinders (many-sided solids), over hidden
    /// collision that fills them.
    #[test]
    fn silos_and_tanks_are_round() {
        for (what, w, wanted) in [
            ("Farmland", World::generate(WorldRecipe::themed(9, Biome::IronShoals, Theme::Farmland)), 3),
            ("Industrial", World::generate(WorldRecipe::themed(9, Biome::IronShoals, Theme::Industrial)), 1),
        ] {
            let mut round = 0;
            for hull in &w.roofs {
                let n = hull.points.len() as f32;
                let c = hull.points.iter().copied().sum::<Vec3>() / n;
                let (lo, hi) = hull.points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
                let radii: Vec<f32> = hull.points.iter().map(|p| Vec2::new(p.x - c.x, p.z - c.z).length()).collect();
                let mean = radii.iter().sum::<f32>() / n;
                let spread = radii.iter().map(|r| (r - mean).abs()).fold(0.0, f32::max);
                // A tall smooth drum: twenty sides or more, every point the same distance out.
                if hull.points.len() >= 40 && hi - lo > 5.0 && mean > 1.5 && spread < 0.02 {
                    assert!(crate::model::convex_hull(&hull.points).len() >= 80, "{what}: a round tower drawn with too few faces");
                    // Something solid (hidden) fills it, so it is cover and you cannot walk in.
                    let core = w.blocks.iter().any(|b| b.solid && b.hidden && Vec2::new(b.aabb.center.x - c.x, b.aabb.center.z - c.z).length() < 0.1 && b.aabb.half.x.max(b.aabb.half.z) > mean * 0.9);
                    assert!(core, "{what}: a round tower at {c:?} has no collision");
                    round += 1;
                }
            }
            assert!(round >= wanted, "{what}: {round} round towers");
        }
    }

    #[test]
    fn doorway_steps_lead_to_doors() {
        for seed in [1, 3, 9, 10, 17, 22] {
            for theme in Theme::ALL {
                let w = World::generate(WorldRecipe::themed(seed, Biome::IronShoals, theme));
                for &(p, open) in &w.thresholds {
                    let door = w.doors.iter().any(|d| (d.center.x - p.x).abs() < 0.05 + if d.along_x { 0.0 } else { 0.4 } && (d.center.z - p.z).abs() < 0.05 + if d.along_x { 0.4 } else { 0.0 } && (d.center.y - p.y).abs() < 0.1);
                    // A gateway wider than a door: nothing solid in the opening.
                    let q = p + Vec3::Y;
                    let wide = w.blocks.iter().all(|b| !b.solid || ((b.aabb.center - q).abs() - b.aabb.half).max_element() > 0.0);
                    assert!(door || open || wide, "{theme:?} {seed}: steps up to a blank wall at {p:?}");
                }
            }
        }
    }

    fn spawns_are_clear(w: &World, what: &str) {
        let solids: Vec<Aabb> = w.solids().collect();
        for team in 0..2 {
            assert_eq!(w.team_spawns[team].len(), 6, "{what}");
            for spawn in &w.team_spawns[team] {
                let feet = w.spawn_feet(*spawn);
                assert!(w.allows_spawn(feet, 1.7), "{what}: spawn {feet} is outside the playable area");
                let terrain = w.height(spawn.x, spawn.y);
                let ground = solids.iter().filter(|b| b.touches(spawn.x, spawn.y, 0.0) && b.top() < terrain + 0.5).map(|b| b.top()).fold(feet.y, f32::max);
                assert!(w.walkable(spawn.x, spawn.y), "{what}: spawn {spawn:?} is not on land");
                let blocked = solids.iter().find(|b| b.touches(spawn.x, spawn.y, 0.4) && b.top() > ground + 0.05 && b.bottom() < ground + 1.8);
                assert!(blocked.is_none(), "{what}: spawn {spawn:?} is inside {blocked:?}");
            }
        }
    }

    #[test]
    fn compact_and_large_towns_have_clear_team_bases() {
        for theme in Theme::ALL {
            for (extent, radius) in [(136.0, 116.0), (182.0, 158.0)] {
                let mut recipe = WorldRecipe::themed(9, Biome::IronShoals, theme);
                recipe.half_extent = extent;
                recipe.main_radius = radius;
                let world = World::generate(recipe);
                spawns_are_clear(&world, &format!("{theme:?} with half extent {extent}"));
                assert!(world.team_spawns.iter().flatten().all(|at| at.length() < world.arena));
            }
        }
    }

    #[test]
    fn themes_come_from_the_seed_and_every_one_turns_up() {
        let rolled: std::collections::HashSet<Theme> = (0..60).map(Theme::from_seed).collect();
        assert_eq!(rolled.len(), Theme::ALL.len());
        for theme in Theme::ALL {
            let w = World::generate(WorldRecipe::themed(5, Biome::IronShoals, theme));
            assert_eq!(w.theme, Some(theme));
        }
    }

    #[test]
    fn every_town_theme_has_enterable_buildings_and_clear_team_bases() {
        for theme in Theme::ALL {
            let w = World::generate(WorldRecipe::themed(9, Biome::IronShoals, theme));
            let what = format!("{theme:?}");
            assert!(w.blocks.len() > 1000, "{what}: only {} blocks", w.blocks.len());
            // Keep the renderer and the collision grid comfortable.
            assert!(w.blocks.len() < 12_000, "{what}: {} blocks is too many", w.blocks.len());
            // Two-storey buildings have stair steps one rise apart.
            let steps = w.blocks.iter().filter(|b| b.solid && (b.aabb.half.x - 0.21).abs() < 1e-3 && (b.aabb.half.z - 0.6).abs() < 1e-3).count();
            assert!(steps >= 11, "{what}: no staircases found");
            spawns_are_clear(&w, &what);
            // The bases are at the far ends of a big map.
            assert!(w.team_spawns[0][0].x < -95.0 && w.team_spawns[1][0].x > 95.0, "{what}: bases too close");
            assert!(!w.doors.is_empty() && !w.windows.is_empty() && !w.grass.is_empty(), "{what}");
            // Every doorway is a doorway: wide enough, tall enough.
            assert!(w.doors.iter().all(|d| d.width >= 1.6 && d.width <= DOOR_WIDTH + 0.05 && d.height >= 2.3), "{what}: odd doors");
        }
    }

    /// Every door on `w` has clear floor a body wide on both sides of it, and from each side a
    /// robot can walk out (to open sky, or well away): no room is sealed off by furniture.
    fn doors_are_walkable(w: &World, what: &str) {
        let statics = w.statics();
        let radius = 0.28;
        let floor = |x: f32, z: f32, feet: f32| w.height(x, z).max(statics.support(x, z, feet));
        let covered = |x: f32, z: f32, feet: f32| {
            let mut over = false;
            statics.near(x, z, 0.0, |_, b| over |= b.touches(x, z, 0.0) && b.bottom() > feet + 1.0);
            over || w.ramps.iter().any(|r| r.touches(x, z, 0.0) && r.height(x, z) > feet + 1.0)
        };
        for (k, d) in w.doors.iter().enumerate() {
            let (along, across) = d.ways();
            for side in [-1.0f32, 1.0] {
                // Clear floor right in front of the doorway: room for a whole body (0.6 m wide)
                // square in the opening, and a step further out, somewhere across the opening.
                for depth in [0.45, 0.9] {
                    let spots = [0.0, -0.25, 0.25].map(|u| d.center + across * side * depth + along * u);
                    let clear = |p: &Vec3| !statics.blocked(p.x, p.z, floor(p.x, p.z, d.center.y + 0.3), 1.5, 0.3);
                    if !spots.iter().any(clear) {
                        let p = spots[0];
                        let feet = floor(p.x, p.z, d.center.y + 0.3);
                        let mut boxes = Vec::new();
                        statics.near(p.x, p.z, 0.3, |_, b| {
                            if b.touches(p.x, p.z, 0.3) && b.bottom() < feet + 1.5 && b.top() > feet + crate::collide::STEP {
                                let paint = w.blocks.iter().find(|k| k.solid && k.aabb.center.distance(b.center) < 1e-3).map(|k| k.paint);
                                boxes.push(format!("{:.2}..{:.2} {paint:?}", b.min(), b.max()));
                            }
                        });
                        panic!("{what}: door {k} at {:?} (along x {}) is blocked {depth} m out on its {side} side (at {p:?}, feet {feet:.2}) by {boxes:?}", d.center, d.along_x);
                    }
                }
                // And somewhere to go from there.
                let start = d.center + across * side * 0.6;
                let cell = 0.3;
                // Cells counted from the start, so neighbours never round onto the same key.
                let key = |p: Vec3| (((p.x - start.x) / cell).round() as i32, ((p.z - start.z) / cell).round() as i32, (p.y * 2.0).round() as i32);
                let feet = floor(start.x, start.z, d.center.y + 0.3);
                let mut seen = std::collections::HashSet::new();
                let mut queue = std::collections::VecDeque::new();
                let first = Vec3::new(start.x, feet, start.z);
                seen.insert(key(first));
                queue.push_back(first);
                let mut out = false;
                while let Some(p) = queue.pop_front() {
                    if !covered(p.x, p.z, p.y) || Vec2::new(p.x - start.x, p.z - start.z).length() > 22.0 || seen.len() > 20_000 {
                        out = true;
                        break;
                    }
                    for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                        let (x, z) = (p.x + dx * cell, p.z + dz * cell);
                        if !w.in_bounds(x, z) {
                            continue;
                        }
                        let mut f = floor(x, z, p.y);
                        if statics.blocked(x, z, f, 1.2, radius) {
                            // A robot vaults anything up to 1.4 m (a low wall, a fence, a sill).
                            f = floor(x, z, p.y + 1.4 - crate::collide::STEP);
                            // (or a window sill), going over it crouched: 0.85 m of room above the top.
                            if f > p.y + 1.4 || statics.blocked(x, z, f, 0.85, 0.22) {
                                continue;
                            }
                        }
                        if f < p.y - 1.6 {
                            continue;
                        }
                        let q = Vec3::new(x, f, z);
                        if seen.insert(key(q)) {
                            queue.push_back(q);
                        }
                    }
                }
                if !out {
                    let xs: Vec<f32> = seen.iter().map(|c| start.x + c.0 as f32 * cell).collect();
                    let zs: Vec<f32> = seen.iter().map(|c| start.z + c.1 as f32 * cell).collect();
                    let ys: std::collections::BTreeSet<i32> = seen.iter().map(|c| c.2).collect();
                    let span = |v: &[f32]| (v.iter().copied().fold(f32::MAX, f32::min), v.iter().copied().fold(f32::MIN, f32::max));
                    let probe = d.center;
                    let mut boxes = Vec::new();
                    statics.near(probe.x, probe.z, 0.4, |_, b| {
                        if b.touches(probe.x, probe.z, 0.4) {
                            let paint = w.blocks.iter().find(|k| k.solid && k.aabb.center.distance(b.center) < 1e-3).map(|k| k.paint);
                            boxes.push(format!("{:.2}..{:.2} {paint:?}", b.min(), b.max()));
                        }
                    });
                    eprintln!("around {probe:?} ground {} {}: {}", w.height(probe.x, probe.z), w.height(probe.x + across.x * side * -0.6, probe.z + across.z * side * -0.6), boxes.join("\n"));
                    panic!("{what}: door {k} at {:?} (along x {}) leads into a sealed-off space on its {side} side ({} cells, x {:?}, z {:?}, half-metre levels {ys:?})", d.center, d.along_x, seen.len(), span(&xs), span(&zs));
                }
            }
        }
    }

    #[test]
    fn every_doorway_is_clear_and_every_room_reachable() {
        let mut worlds: Vec<(String, World)> = Vec::new();
        for theme in Theme::ALL {
            for seed in [3, 11, 27] {
                worlds.push((format!("{theme:?} {seed}"), World::generate(WorldRecipe::themed(seed, Biome::IronShoals, theme))));
            }
        }
        for seed in [1, 5, 17, 40] {
            worlds.extend(grid_towns(seed));
        }
        for layout in Layout::VERSUS.into_iter().chain(Layout::ROAM).filter(|l| *l != Layout::Town && !l.is_grid_town()) {
            worlds.push((format!("{layout:?}"), World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear))));
        }
        for (what, w) in &worlds {
            assert!(!w.doors.is_empty(), "{what}: no doors");
            doors_are_walkable(w, what);
        }
    }

    /// The small and medium random towns rolled from `seed`.
    fn grid_towns(seed: u64) -> Vec<(String, World)> {
        [Layout::SmallTown, Layout::MediumTown].into_iter().map(|l| (format!("{l:?} {seed}"), World::generate(WorldRecipe::grid_town(l, seed, Biome::IronShoals)))).collect()
    }

    #[test]
    fn grid_towns_are_new_every_seed_and_sized_by_layout() {
        for seed in [1, 2, 5, 9, 17, 40] {
            for (what, w) in grid_towns(seed) {
                spawns_are_clear(&w, &what);
                assert!(w.blocks.len() > 300 && w.blocks.len() < 12_000, "{what}: {} blocks", w.blocks.len());
                let apart = w.team_spawns[0][0].distance(w.team_spawns[1][0]);
                let (lo, hi) = if w.recipe.layout == Layout::SmallTown { (100.0, 125.0) } else { (150.0, 185.0) };
                assert!(apart > lo && apart < hi, "{what}: bases {apart} m apart");
                assert!(w.team_spawns.iter().flatten().all(|s| w.in_bounds(s.x, s.y) && w.height(s.x, s.y) > w.water), "{what}: a spawn off the land");
            }
        }
        let (a, b) = (World::generate(WorldRecipe::grid_town(Layout::SmallTown, 1, Biome::IronShoals)), World::generate(WorldRecipe::grid_town(Layout::SmallTown, 2, Biome::IronShoals)));
        assert_ne!(a.blocks.len(), b.blocks.len(), "new streets every seed");
    }

    #[test]
    fn fixed_maps_are_fixed_and_playable() {
        for layout in Layout::VERSUS.into_iter().chain(Layout::ROAM).filter(|l| *l != Layout::Town) {
            let a = World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear));
            let b = World::generate(WorldRecipe::preset(layout, Biome::EmberAtoll, Weather::Rain));
            // The same streets whatever the biome or weather.
            assert_eq!(a.blocks.len(), b.blocks.len(), "{layout:?} changed with the biome");
            assert!(a.blocks.len() > 400, "{layout:?} is nearly empty");
            assert!(a.blocks.len() < 12_000, "{layout:?}: {} blocks is too many", a.blocks.len());
            spawns_are_clear(&a, &format!("{layout:?}"));
            assert!(a.team_spawns[0][0].distance(a.team_spawns[1][0]) > 100.0, "{layout:?}: bases too close");
        }
    }

    #[test]
    fn indoor_maps_are_roofed_and_have_waypoints() {
        for layout in [Layout::OfficeTower, Layout::SpaceStation] {
            let w = World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear));
            assert!(layout.is_indoor());
            assert!(w.waypoints.len() > 40, "{layout:?}: {} waypoints", w.waypoints.len());
            let solids: Vec<Aabb> = w.solids().collect();
            let mut roofed = 0;
            for p in &w.waypoints {
                let inside = solids.iter().any(|b| b.touches(p.x, p.z, 0.3) && b.bottom() < p.y + 1.7 && b.top() > p.y + 0.1);
                assert!(!inside, "{layout:?}: waypoint {p:?} is inside something");
                roofed += solids.iter().any(|b| b.touches(p.x, p.z, 0.0) && b.bottom() > p.y + 1.8) as usize;
            }
            assert!(roofed * 2 > w.waypoints.len(), "{layout:?}: only {roofed} of {} waypoints are under a roof", w.waypoints.len());
        }
        // The station has more than one floor: the hub's balconies.
        let w = World::generate(WorldRecipe::preset(Layout::SpaceStation, Biome::IronShoals, Weather::Clear));
        let deck = w.waypoints.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!(w.waypoints.iter().any(|p| p.y > deck + 3.0));
    }

    #[test]
    fn the_mountain_climbs_in_terraces() {
        let w = World::generate(WorldRecipe::preset(Layout::Mountainside, Biome::IronShoals, Weather::Clear));
        let (valley, summit) = (w.height(30.0, -86.0), w.height(30.0, 75.0));
        assert!(summit - valley > 18.0, "valley {valley}, summit {summit}");
        // Terraces are flat, cliffs are steep, ramps are gentle.
        assert!((w.height(-60.0, -5.0) - w.height(60.0, 5.0)).abs() < 0.4);
        assert!(w.height(10.0, 15.6) - w.height(10.0, 12.4) > 3.5);
        let ramp = w.height(48.0, 20.0) - w.height(48.0, 8.0);
        assert!(ramp > 2.0 && ramp < 5.0, "ramp {ramp}");
        assert!(!w.ladders.is_empty() && !w.doors.is_empty());
        // Every flight of steps up a cliff can be climbed: on every step, room for a body
        // standing up, from the terrace below to the one above.
        let statics = w.statics();
        for (i, &b) in mountain::CLIFFS.iter().enumerate() {
            let (lo, hi) = (mountain::LEVELS[i], mountain::LEVELS[i + 1]);
            let n = ((hi - lo) / 0.29).ceil() as usize;
            for &s in mountain::STAIRS[i] {
                for k in 0..n {
                    let z = b - 1.6 - (n - 1 - k) as f32 * mountain::STEP_RUN - mountain::STEP_RUN * 0.5;
                    let feet = lo + (k + 1) as f32 * (hi - lo) / n as f32;
                    for x in [s - 0.6, s, s + 0.6] {
                        assert!(!statics.blocked(x, z, feet, 1.8, 0.3), "the stairs at x {s} up cliff {i} are blocked at step {k} ({x}, {feet}, {z})");
                    }
                }
                // And they start on the ground: the bottom step is one step up from the terrace.
                let foot = b - 1.6 - n as f32 * mountain::STEP_RUN - 0.5;
                assert!((w.height(s, foot) - lo).abs() < 0.3, "the stairs at x {s} up cliff {i} start off the ground");
            }
        }
    }

    /// Geometry budget per map, printed for comparing before and after art passes:
    /// `cargo test -p oz_core --lib report_geometry -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn report_geometry() {
        let mut maps: Vec<(String, World)> = Theme::ALL.into_iter().map(|t| (format!("{t:?}"), World::generate(WorldRecipe::themed(9, Biome::IronShoals, t)))).collect();
        maps.extend(grid_towns(9));
        for layout in Layout::VERSUS.into_iter().chain(Layout::ROAM).filter(|l| *l != Layout::Town && !l.is_grid_town()) {
            maps.push((format!("{layout:?}"), World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear))));
        }
        for (what, w) in &maps {
            let drawn = w.blocks.iter().filter(|b| !b.hidden).count();
            let solid = w.blocks.iter().filter(|b| b.solid).count();
            let hull_tris: usize = w.roofs.iter().map(|h| crate::model::convex_hull(&h.points).len()).sum();
            let dressing_tris: usize = w.dressing.iter().map(|p| match p.shape { crate::model::Shape::Cube => 12, crate::model::Shape::Cylinder => 40, crate::model::Shape::Cone => 16, crate::model::Shape::Shard => 20 }).sum();
            let tris = drawn * 12 + hull_tris + w.paving.len() + dressing_tris;
            // The static meshes are merged per 64 m region, lit and unlit: their count is the draw calls.
            let key = |p: Vec3| ((p.x / 64.0).floor() as i32, (p.z / 64.0).floor() as i32);
            let mut regions: std::collections::HashSet<(i32, i32, bool)> = Default::default();
            regions.extend(w.blocks.iter().filter(|b| !b.hidden).map(|b| { let k = key(b.aabb.center); (k.0, k.1, b.paint.unlit()) }));
            regions.extend(w.dressing.iter().map(|d| { let k = key(d.pos); (k.0, k.1, d.paint.unlit()) }));
            regions.extend(w.roofs.iter().map(|h| { let k = key(h.points[0]); (k.0, k.1, h.paint.unlit()) }));
            println!("GEOMETRY {what:>14}: blocks {:5} (solid {:5}, drawn {:5}) hulls {:4} dressing {:5} props {:4} clutter {:3} windows {:3} ~triangles {tris} static meshes {}", w.blocks.len(), solid, drawn, w.roofs.len(), w.dressing.len(), w.props.len(), w.clutter.len(), w.windows.len(), regions.len());
        }
    }

    /// Spots worth photographing, for the screenshot tours (`-- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn report_viewpoints() {
        for (what, w) in [("Suburbs", World::generate(WorldRecipe::themed(9, Biome::IronShoals, Theme::Suburbs))), ("Farmland", World::generate(WorldRecipe::themed(9, Biome::IronShoals, Theme::Farmland)))] {
            for c in w.clutter.iter().filter(|c| c.kind == ClutterKind::Car).take(3) {
                println!("VIEW {what} car {:?} turned {}", c.pos, c.turned);
            }
            for b in w.blocks.iter().filter(|b| b.paint == Paint::Bone && !b.solid && b.aabb.half.y < 0.03 && b.aabb.half.x > 0.6 && b.aabb.half.z > 0.6 && b.aabb.half.x < 1.0).take(3) {
                println!("VIEW {what} bed {:?}", b.aabb.center);
            }
            for b in w.blocks.iter().filter(|b| b.paint == Paint::Coral && !b.solid && b.aabb.half.y < 0.01).take(3) {
                println!("VIEW {what} rug {:?}", b.aabb.center);
                for f in w.blocks.iter().filter(|f| f.solid && f.aabb.half.y > 1.0 && f.aabb.half.y < 1.5 && f.aabb.touches(b.aabb.center.x, b.aabb.center.z, 0.0) && (f.aabb.top() - b.aabb.bottom()).abs() < 0.1) {
                    println!("VIEW {what}   in building {:?}..{:?}", f.aabb.min(), f.aabb.max());
                }
            }
            for d in w.doors.iter().take(3) {
                println!("VIEW {what} door {:?} along_x {}", d.center, d.along_x);
            }
            for b in w.blocks.iter().filter(|b| b.solid && b.aabb.half.y > 3.0 && (b.aabb.half.x - b.aabb.half.z * 0.42).abs() < 0.05).take(6) {
                println!("VIEW {what} silo-ish {:?} {:?}", b.aabb.center, b.aabb.half);
            }
        }
    }

    #[test]
    fn chunks_cover_the_grid() {
        let w = world();
        let n = w.chunks_per_side(32);
        let total: usize = (0..n).flat_map(|z| (0..n).map(move |x| (x, z))).map(|(x, z)| w.chunk(x, z, 32).positions.len()).sum();
        assert_eq!(total, (w.side - 1) * (w.side - 1) * 6);
        assert_eq!(sky_cubemap(&Biome::EmberAtoll.look(), true, 8).len(), 8 * 8 * 6 * 4);
    }

    /// Every map the placement audit covers: each town theme, the street-grid towns and the
    /// mountain over `seeds`, and every fixed and horde map.
    fn audited_maps(seeds: &[u64]) -> Vec<(String, World)> {
        let mut maps: Vec<(String, World)> = Vec::new();
        for &seed in seeds {
            maps.extend(Theme::ALL.into_iter().map(|t| (format!("{t:?} {seed}"), World::generate(WorldRecipe::themed(seed, Biome::IronShoals, t)))));
            maps.extend(grid_towns(seed));
            let mountain = WorldRecipe { seed, ..WorldRecipe::preset(Layout::Mountainside, Biome::IronShoals, Weather::Clear) };
            maps.push((format!("Mountainside {seed}"), World::generate(mountain)));
        }
        for layout in Layout::VERSUS.into_iter().chain(Layout::ROAM).filter(|l| *l != Layout::Town && !l.is_grid_town()).chain(Layout::HORDE) {
            let recipe = if layout.is_horde() { WorldRecipe::horde(layout) } else { WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear) };
            maps.push((format!("{layout:?}"), World::generate(recipe)));
        }
        maps
    }

    #[test]
    fn everything_stands_where_it_should() {
        let maps = audited_maps(&[1, 2, 3, 5, 8, 9, 13, 21]);
        let mut total = 0;
        for (what, w) in &maps {
            let found = w.audit();
            let mut by_rule: std::collections::BTreeMap<&str, usize> = Default::default();
            for f in &found {
                *by_rule.entry(f.rule).or_default() += 1;
            }
            if !found.is_empty() {
                eprintln!("{what}: {by_rule:?}");
                for f in found.iter().take(6) {
                    eprintln!("    {} at ({:.1}, {:.1}): {}", f.rule, f.at.x, f.at.y, f.what);
                }
            }
            total += found.len();
        }
        assert_eq!(total, 0, "{total} misplaced things");
    }

    /// The neon city: three clear landing pads far from the insertion point, real skyscrapers,
    /// a tower or more to climb, and clear spawns, on every seed.
    #[test]
    fn metropolis_has_pads_towers_and_clear_spawns() {
        for seed in 1..7 {
            let w = World::generate(WorldRecipe::metropolis(seed, Weather::Clear));
            let what = format!("metropolis {seed}");
            assert_eq!(w.theme, Some(Theme::Metropolis), "{what}");
            spawns_are_clear(&w, &what);
            assert_eq!(w.landing_zones.len(), 3, "{what}");
            let solids: Vec<Aabb> = w.solids().collect();
            let insertion = w.team_spawns[0][0];
            for (i, pad) in w.landing_zones.iter().enumerate() {
                let blocked = solids.iter().filter(|b| b.touches(pad.x, pad.z, 6.0) && b.top() > pad.y + 0.4 && b.bottom() < pad.y + 6.0).count();
                let first = solids.iter().find(|b| b.touches(pad.x, pad.z, 6.0) && b.top() > pad.y + 0.4 && b.bottom() < pad.y + 6.0);
                assert_eq!(blocked, 0, "{what}: pad {i} at {pad:?} is blocked by {first:?}");
                assert!(Vec2::new(pad.x, pad.z).distance(insertion) > 90.0, "{what}: pad {i} is too close to the insertion");
            }
            let towers = solids.iter().filter(|b| b.top() > 30.0 && b.top() - b.bottom() > 8.0).count();
            assert!(towers >= 8, "{what}: only {towers} skyscrapers");
            let floors = w.waypoints.iter().filter(|p| p.y > 9.0).count() + solids.iter().filter(|b| b.top() > 14.0 && b.top() < 26.0 && b.top() - b.bottom() < 0.6).count();
            assert!(floors > 0, "{what}: no tower to climb");
        }
    }

    /// Extraction's open country: three pads in the order the helicopters come, none of them
    /// built on or close to where the squad starts, high ground and low, and woods between.
    #[test]
    fn extraction_country_has_pads_hills_and_woods() {
        for layout in Layout::ROAM {
            let w = World::generate(WorldRecipe::extraction(layout, 3, Weather::Clear));
            spawns_are_clear(&w, layout.title());
            assert_eq!(w.landing_zones.len(), 3, "{layout:?}");
            let statics = w.statics();
            for (i, pad) in w.landing_zones.iter().enumerate() {
                assert!(Vec2::new(pad.x, pad.z).distance(w.team_spawns[0][0]) > 90.0, "{layout:?}: pad {i} is where the squad starts");
                assert!((w.height(pad.x, pad.z) - pad.y).abs() < 0.3, "{layout:?}: pad {i} is off the ground");
                for k in 0..40 {
                    let p = Vec2::new(pad.x, pad.z) + Vec2::from_angle(k as f32 * 2.4) * (k as f32 * 0.17);
                    assert!(!statics.blocked(p.x, p.y, pad.y + 0.4, 6.0, 0.3), "{layout:?}: something stands on pad {i} at {p}");
                }
            }
            let heights: Vec<f32> = (0..900).map(|k| Vec2::new((k % 30) as f32 - 14.5, (k / 30) as f32 - 14.5) * 9.0).map(|p| w.height(p.x, p.y)).filter(|y| *y > 0.0).collect();
            let (low, high) = (heights.iter().filter(|y| **y < 4.0).count(), heights.iter().filter(|y| **y > 12.0).count());
            assert!(low > 30 && high > 30, "{layout:?}: {low} low, {high} high");
            let green = w.props.iter().filter(|p| matches!(p.kind, PropKind::Tree | PropKind::Pine | PropKind::Palm | PropKind::Mushroom | PropKind::Bush)).count();
            assert!(green > 550, "{layout:?}: only {green} trees and bushes");
        }
    }
}
