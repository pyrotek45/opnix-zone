//! What is worn: plate over the chest, and a core behind it. A core is somebody's, and it shows.

use super::{guns::PER_LEVEL, skills::Perk, stuff::Rare};
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};

/// A plate, as it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlateSeed {
    pub seed: u32,
    pub rare: Rare,
    pub level: u8,
}

/// The plate itself.
#[derive(Clone, Debug)]
pub struct Plate {
    pub name: String,
    /// How much it takes before anything reaches you. It mends itself when left alone.
    pub guard: f32,
    /// Seconds without a hit before it does.
    pub waits: f32,
    /// Degrees of cold it keeps out, as a share.
    pub warm: f32,
}

const MADE_OF: [(&str, f32, f32, f32); 8] = [
    ("ROAD SIGN", 1.0, 5.0, 0.0), ("OVEN DOOR", 1.35, 7.0, 0.15), ("TRAM CONDUCTOR'S COAT", 0.7, 3.5, 0.55), ("RIOT VEST", 1.25, 5.5, 0.1), ("QUILTED JACKET", 0.55, 3.0, 0.7), ("WASHING MACHINE LID", 1.15, 6.0, 0.0), ("TYRE HARNESS", 0.95, 4.5, 0.25), ("CHOIR ROBE", 0.8, 3.2, 0.45),
];

impl PlateSeed {
    pub fn roll(rng: &mut Rng, level: u8, luck: f32) -> Self {
        Self { seed: rng.next_u64() as u32, rare: Rare::roll(rng.unit(), luck), level: level.max(1) }
    }
    pub fn build(self) -> Plate {
        let mut rng = Rng::new(u64::from(self.seed) ^ 0x91a7e);
        let (name, guard, waits, warm) = MADE_OF[rng.below(MADE_OF.len())];
        let before = ["", "MENDED ", "LINED ", "PARADE ", "UNBROKEN ", "SUNPROOF ", "STARLIT ", "IMPOSSIBLE "][self.rare as usize];
        Plate { name: format!("{before}{name}"), guard: 34.0 * guard * rng.range(0.9, 1.1) * self.rare.times() * PER_LEVEL.powf((f32::from(self.level) - 1.0) * 0.8), waits, warm }
    }
}

/// A core, as it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CoreSeed {
    pub seed: u32,
    pub rare: Rare,
}

/// The core itself: a perk you did not learn.
#[derive(Clone, Debug)]
pub struct Core {
    pub name: String,
    pub gives: Vec<Perk>,
}

impl CoreSeed {
    pub fn roll(rng: &mut Rng, luck: f32) -> Self {
        Self { seed: rng.next_u64() as u32, rare: Rare::roll(rng.unit(), luck * 1.6).max(Rare::Good) }
    }
    pub fn build(self) -> Core {
        const WHOSE: [&str; 16] = ["A TEACHER'S", "A THIEF'S", "A MOTHER'S", "A SOLDIER'S", "A SWIMMER'S", "A BAKER'S", "A DRIVER'S", "A LIAR'S", "A TWIN'S", "A DRUMMER'S", "A NURSE'S", "A WIDOW'S", "A CHILD'S", "A POET'S", "A BUTCHER'S", "A PILOT'S"];
        let mut rng = Rng::new(u64::from(self.seed) ^ 0xc04e);
        let mut gives = Vec::new();
        let many = 1 + usize::from(self.rare >= Rare::Fine) + usize::from(self.rare >= Rare::Storied) + usize::from(self.rare >= Rare::Starfallen);
        while gives.len() < many {
            let perk = Perk::ALL[rng.below(Perk::IN_CORES)];
            if !gives.contains(&perk) {
                gives.push(perk);
            }
        }
        Core { name: format!("{} CORE", WHOSE[rng.below(WHOSE.len())]), gives }
    }
}
