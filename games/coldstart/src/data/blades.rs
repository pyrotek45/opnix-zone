//! What is swung: each kind has a string of blows with a rhythm of its own, a heavy blow, and a
//! guard. The timings are what they are in HUSH, where they were learned.

use super::{guns::PER_LEVEL, names, stuff::{Element, Rare}};
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};

/// How a blow goes through the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum Path { Left, Right, Over, Up, Thrust, Spin, Slam }

/// What a blow does besides harm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    None,
    /// All the way round.
    Round,
    /// Throws what it hits back.
    Shove,
    /// Goes through everything in a line.
    Pierce,
    /// Shakes the ground: what stands near staggers.
    Ground,
}

/// One blow of a string: shares of the weapon's own harm, wind-up and rest, and metres it steps.
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub path: Path,
    pub harm: f32,
    pub wind: f32,
    pub rest: f32,
    pub step: f32,
    pub special: Special,
}

const fn b(path: Path, harm: f32, wind: f32, rest: f32, step: f32, special: Special) -> Blow {
    Blow { path, harm, wind, rest, step, special }
}

/// What it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum BladeKind { Pipe, Machete, Bat, FireAxe, Sledge, Crowbar, Rebar, Knife, Mirror, Baton }

/// All there is to know of a kind.
pub struct Facts {
    pub name: &'static str,
    pub about: &'static str,
    pub harm: f32,
    /// How much of a stance one blow breaks.
    pub shake: f32,
    pub breath: f32,
    pub wind_seconds: f32,
    pub rest_seconds: f32,
    pub reach: f32,
    /// Degrees to each side.
    pub arc: f32,
    /// The share of a blow its guard stops.
    pub guard: f32,
    pub string: &'static [Blow],
    pub heavy: Blow,
}

use Path::*;
use Special as S;

static FACTS: [Facts; 10] = [
    Facts {
        name: "PIPE", about: "THREE HONEST BLOWS.", harm: 24.0, shake: 1.6, breath: 10.0, wind_seconds: 0.16, rest_seconds: 0.25, reach: 2.4, arc: 55.0, guard: 0.45,
        string: &[b(Right, 1.0, 1.0, 1.0, 0.4, S::None), b(Left, 1.0, 0.9, 1.0, 0.4, S::None), b(Over, 1.5, 1.3, 1.4, 0.5, S::None)], heavy: b(Over, 2.3, 2.2, 1.6, 0.9, S::Shove),
    },
    Facts {
        name: "MACHETE", about: "FOUR QUICK CUTS, THE LAST ONE ALL THE WAY ROUND.", harm: 21.0, shake: 1.0, breath: 8.0, wind_seconds: 0.12, rest_seconds: 0.19, reach: 2.4, arc: 58.0, guard: 0.38,
        string: &[b(Right, 1.0, 1.0, 1.0, 0.4, S::None), b(Left, 1.0, 0.9, 1.0, 0.4, S::None), b(Right, 1.1, 0.9, 1.0, 0.4, S::None), b(Spin, 1.6, 1.5, 1.6, 0.3, S::Round)], heavy: b(Over, 2.4, 2.4, 1.7, 1.0, S::None),
    },
    Facts {
        name: "BAT", about: "THE LAST BLOW SENDS THEM HOME.", harm: 23.0, shake: 2.1, breath: 11.0, wind_seconds: 0.18, rest_seconds: 0.26, reach: 2.4, arc: 60.0, guard: 0.42,
        string: &[b(Right, 1.0, 1.0, 1.0, 0.5, S::None), b(Left, 1.0, 1.0, 1.0, 0.5, S::None), b(Right, 1.7, 1.5, 1.5, 0.6, S::Shove)], heavy: b(Right, 2.4, 2.2, 1.7, 0.9, S::Shove),
    },
    Facts {
        name: "FIRE AXE", about: "SLOW, AND NOTHING STAYS STANDING.", harm: 42.0, shake: 3.2, breath: 17.0, wind_seconds: 0.28, rest_seconds: 0.36, reach: 2.6, arc: 58.0, guard: 0.45,
        string: &[b(Right, 1.0, 1.0, 1.0, 0.5, S::None), b(Over, 1.6, 1.2, 1.4, 0.6, S::Ground)], heavy: b(Slam, 2.4, 2.0, 1.6, 0.7, S::Ground),
    },
    Facts {
        name: "SLEDGEHAMMER", about: "ASK ONCE.", harm: 55.0, shake: 5.0, breath: 22.0, wind_seconds: 0.36, rest_seconds: 0.44, reach: 2.6, arc: 55.0, guard: 0.5,
        string: &[b(Right, 1.0, 1.0, 1.0, 0.5, S::Shove), b(Slam, 1.5, 1.2, 1.3, 0.5, S::Ground)], heavy: b(Slam, 2.3, 1.9, 1.6, 0.8, S::Ground),
    },
    Facts {
        name: "CROWBAR", about: "OPENS THINGS. SOME OF THEM ARE LOCKED.", harm: 26.0, shake: 1.8, breath: 10.0, wind_seconds: 0.17, rest_seconds: 0.25, reach: 2.2, arc: 50.0, guard: 0.45,
        string: &[b(Right, 1.0, 1.0, 1.0, 0.4, S::None), b(Up, 1.1, 1.0, 1.0, 0.4, S::None), b(Over, 1.6, 1.3, 1.4, 0.5, S::None)], heavy: b(Thrust, 2.3, 2.1, 1.6, 1.0, S::Pierce),
    },
    Facts {
        name: "REBAR SPEAR", about: "KEEPS THE DARK AT ARM'S LENGTH.", harm: 25.0, shake: 1.2, breath: 10.0, wind_seconds: 0.17, rest_seconds: 0.26, reach: 3.7, arc: 18.0, guard: 0.35,
        string: &[b(Thrust, 1.0, 1.0, 1.0, 0.2, S::None), b(Thrust, 1.0, 0.9, 1.0, 0.2, S::None), b(Thrust, 1.7, 1.5, 1.5, 0.9, S::Pierce)], heavy: b(Spin, 1.9, 2.0, 1.5, 0.0, S::Round),
    },
    Facts {
        name: "KITCHEN KNIFE", about: "CLOSE ENOUGH TO SMELL THE OIL. BEST FROM BEHIND.", harm: 14.0, shake: 0.6, breath: 5.5, wind_seconds: 0.09, rest_seconds: 0.15, reach: 1.9, arc: 45.0, guard: 0.3,
        string: &[b(Right, 0.9, 1.0, 1.0, 0.3, S::None), b(Left, 0.9, 0.9, 1.0, 0.3, S::None), b(Right, 1.0, 0.9, 1.0, 0.3, S::None), b(Thrust, 1.8, 1.5, 1.7, 0.7, S::Pierce)], heavy: b(Thrust, 2.8, 2.6, 2.0, 1.5, S::Pierce),
    },
    Facts {
        name: "MIRROR BLADE", about: "CUT FROM THE PANES THAT USED TO TURN THE SUN. LIGHT, LONG, NEVER DULL.", harm: 29.0, shake: 1.2, breath: 9.0, wind_seconds: 0.14, rest_seconds: 0.22, reach: 2.8, arc: 60.0, guard: 0.5,
        string: &[b(Right, 1.0, 1.0, 1.0, 0.5, S::None), b(Left, 1.0, 0.9, 0.9, 0.5, S::None), b(Up, 1.1, 1.0, 1.0, 0.5, S::None), b(Spin, 1.7, 1.4, 1.5, 0.6, S::Round)], heavy: b(Thrust, 2.6, 2.0, 1.6, 1.8, S::Pierce),
    },
    Facts {
        name: "CURFEW BATON", about: "THEY CARRIED THESE. IT HUMS.", harm: 19.0, shake: 2.4, breath: 8.0, wind_seconds: 0.13, rest_seconds: 0.21, reach: 2.2, arc: 52.0, guard: 0.55,
        string: &[b(Right, 1.0, 1.0, 1.0, 0.4, S::None), b(Left, 1.0, 0.9, 1.0, 0.4, S::None), b(Over, 1.6, 1.4, 1.5, 0.5, S::Shove)], heavy: b(Slam, 2.1, 2.0, 1.6, 0.6, S::Ground),
    },
];

impl BladeKind {
    pub const ALL: [BladeKind; 10] = [Self::Pipe, Self::Machete, Self::Bat, Self::FireAxe, Self::Sledge, Self::Crowbar, Self::Rebar, Self::Knife, Self::Mirror, Self::Baton];
    pub fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }
}

/// A blade as it is kept: see [`super::guns::GunSeed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BladeSeed {
    pub seed: u32,
    pub kind: BladeKind,
    pub rare: Rare,
    pub level: u8,
}

/// The blade itself.
#[derive(Clone, Debug)]
pub struct Blade {
    pub seed: BladeSeed,
    pub name: String,
    pub harm: f32,
    pub shake: f32,
    /// Times as fast as its kind.
    pub haste: f32,
    pub element: Element,
    pub takes: f32,
}

impl BladeSeed {
    pub fn roll(rng: &mut Rng, level: u8, luck: f32) -> Self {
        let rare = Rare::roll(rng.unit(), luck);
        let mut kind = BladeKind::ALL[rng.below(10)];
        if kind == BladeKind::Mirror && rare < Rare::Fine {
            kind = BladeKind::Machete;
        }
        Self { seed: rng.next_u64() as u32, kind, rare, level: level.max(1) }
    }

    pub fn build(self) -> Blade {
        let mut rng = Rng::new(u64::from(self.seed) ^ 0xb1ade);
        let f = self.kind.facts();
        let element = if self.kind == BladeKind::Baton {
            Element::Shock
        } else if rng.chance([0.0, 0.12, 0.35, 0.7, 0.9, 1.0, 1.0, 1.0][self.rare as usize]) {
            Element::REAL[rng.below(4)]
        } else {
            Element::None
        };
        Blade {
            seed: self, name: names::blade(&mut rng, f.name, element, self.rare),
            harm: f.harm * rng.range(0.9, 1.12) * self.rare.times() * PER_LEVEL.powi(i32::from(self.level) - 1),
            shake: f.shake * rng.range(0.9, 1.15), haste: rng.range(0.95, 1.08) + 0.03 * self.rare as u8 as f32, element, takes: if element == Element::None { 0.0 } else { 0.3 + 0.1 * self.rare as u8 as f32 },
        }
    }
}

impl Blade {
    pub fn facts(&self) -> &'static Facts {
        self.seed.kind.facts()
    }
    /// One blow, the last of the string or not, and its wind-up and rest in seconds.
    pub fn blow(&self, n: usize, heavy: bool, haste: f32) -> (&'static Blow, f32, f32) {
        let f = self.facts();
        let blow = if heavy { &f.heavy } else { &f.string[n % f.string.len()] };
        let fast = self.haste * haste;
        (blow, f.wind_seconds * blow.wind / fast, f.rest_seconds * blow.rest / fast)
    }
    pub fn worth(&self) -> u32 {
        ((10.0 + f32::from(self.seed.level) * 5.0) * (1.0 + (self.seed.rare as u8 as f32).powf(1.6))) as u32
    }
}
