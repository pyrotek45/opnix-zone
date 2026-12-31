//! The dishes one can play in. Each asks for another way to play.

use crate::rules::Rare;
use bevy::prelude::Vec2;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feature {
    /// Stands there and throws back what strikes it.
    Bumper { at: Vec2, r: f32 },
    /// The same, on its way round the middle.
    Planet { far: f32, r: f32, speed: f32, start: f32 },
    /// A groove that speeds up what runs in it the way it spins.
    Rail { r: f32 },
    /// A hole in the middle.
    Pit { r: f32 },
    /// Slippery out to here.
    Ice { r: f32 },
    Lava { at: Vec2, r: f32 },
    /// Blows across the dish, and turns round.
    Wind { power: f32 },
    Spring { at: Vec2, r: f32 },
    /// In at one, out at the other.
    Doors { a: Vec2, b: Vec2, r: f32 },
    /// A bar that sweeps round.
    Arm { long: f32, speed: f32 },
    /// The whole dish leans, this way and that.
    Tilt { power: f32, speed: f32 },
    /// The gates grow as time goes by.
    Closing,
}

#[derive(Debug)]
pub struct Arena {
    pub name: &'static str,
    pub about: &'static str,
    pub rare: Rare,
    pub radius: f32,
    /// How strongly it draws to its lowest place, 1/s2.
    pub pull: f32,
    /// How far from the middle that is.
    pub rest: f32,
    /// Where there is no wall: the middle of each gate and half of its width, in radians.
    pub gates: &'static [(f32, f32)],
    pub features: &'static [Feature],
    /// Floor and rim, linear.
    pub ink: [[f32; 3]; 2],
}

const fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
const HALF: f32 = PI * 0.5;

pub static ARENAS: &[Arena] = &[
    Arena { name: "KITCHEN BOWL", about: "ROUND, FAIR, THREE GATES. WHERE EVERYBODY BEGINS.", rare: Rare::Common, radius: 3.0, pull: 1.7, rest: 0.0, gates: &[(0.5, 0.30), (0.5 + TAU / 3.0, 0.30), (0.5 + TAU * 2.0 / 3.0, 0.30)], features: &[], ink: [[0.20, 0.24, 0.30], [0.75, 0.16, 0.08]] },
    Arena { name: "PARKING LOT", about: "NEARLY FLAT WITH FOUR WIDE GATES. PUSHERS LOVE IT.", rare: Rare::Common, radius: 3.1, pull: 0.7, rest: 0.0, gates: &[(0.0, 0.38), (HALF, 0.38), (PI, 0.38), (PI + HALF, 0.38)], features: &[], ink: [[0.13, 0.13, 0.14], [0.85, 0.65, 0.08]] },
    Arena { name: "SKATE BOWL", about: "DEEP, AND NO WAY OUT. WHO LASTS LONGEST WINS.", rare: Rare::Common, radius: 2.9, pull: 2.8, rest: 0.0, gates: &[], features: &[], ink: [[0.34, 0.36, 0.38], [0.10, 0.45, 0.80]] },
    Arena { name: "SPEED RING", about: "RIDE THE GOLD GROOVE THE WAY YOU SPIN AND IT THROWS YOU ON.", rare: Rare::Uncommon, radius: 3.2, pull: 1.4, rest: 0.0, gates: &[(0.0, 0.26), (PI, 0.26)], features: &[Feature::Rail { r: 2.3 }], ink: [[0.10, 0.14, 0.30], [0.95, 0.70, 0.10]] },
    Arena { name: "PINBALL", about: "THREE BUMPERS IN THE MIDDLE. AIM ROUND CORNERS.", rare: Rare::Uncommon, radius: 3.2, pull: 1.2, rest: 0.0, gates: &[(HALF, 0.34), (-HALF, 0.34)], features: &[Feature::Bumper { at: v(0.0, 1.1), r: 0.28 }, Feature::Bumper { at: v(0.95, -0.55), r: 0.28 }, Feature::Bumper { at: v(-0.95, -0.55), r: 0.28 }], ink: [[0.24, 0.06, 0.26], [0.95, 0.20, 0.50]] },
    Arena { name: "FROZEN POND", about: "ICE FROM WALL TO WALL. THINK ONE STEP AHEAD.", rare: Rare::Uncommon, radius: 3.2, pull: 1.1, rest: 0.0, gates: &[(0.8, 0.28), (0.8 + TAU / 3.0, 0.28), (0.8 + TAU * 2.0 / 3.0, 0.28)], features: &[Feature::Ice { r: 4.0 }], ink: [[0.38, 0.62, 0.78], [0.80, 0.92, 1.0]] },
    Arena { name: "DOUGHNUT", about: "A HOLE IN THE MIDDLE. DO NOT BE THE FILLING.", rare: Rare::Uncommon, radius: 3.3, pull: 1.6, rest: 1.9, gates: &[], features: &[Feature::Pit { r: 0.62 }], ink: [[0.55, 0.30, 0.20], [0.95, 0.45, 0.60]] },
    Arena { name: "FRYING PAN", about: "HOT IN THE MIDDLE, WHERE EVERYTHING ROLLS TO.", rare: Rare::Rare, radius: 3.1, pull: 1.5, rest: 0.0, gates: &[(PI, 0.30)], features: &[Feature::Lava { at: v(0.0, 0.0), r: 0.85 }], ink: [[0.09, 0.09, 0.10], [0.95, 0.30, 0.05]] },
    Arena { name: "TRAMPOLINE", about: "FOUR SPRINGS. COME DOWN ON SOMEBODY.", rare: Rare::Rare, radius: 3.2, pull: 1.3, rest: 0.0, gates: &[(0.0, 0.26), (PI, 0.26)], features: &[Feature::Spring { at: v(1.35, 1.35), r: 0.36 }, Feature::Spring { at: v(-1.35, 1.35), r: 0.36 }, Feature::Spring { at: v(1.35, -1.35), r: 0.36 }, Feature::Spring { at: v(-1.35, -1.35), r: 0.36 }], ink: [[0.10, 0.30, 0.24], [0.30, 0.95, 0.55]] },
    Arena { name: "CLOCK TOWER", about: "THE HAND GOES ROUND. JUMP IT OR BE SWEPT OUT.", rare: Rare::Rare, radius: 3.2, pull: 1.4, rest: 0.0, gates: &[(0.0, 0.24), (HALF, 0.24), (PI, 0.24), (PI + HALF, 0.24)], features: &[Feature::Arm { long: 2.7, speed: 1.1 }], ink: [[0.32, 0.26, 0.16], [0.85, 0.65, 0.25]] },
    Arena { name: "WIND TUNNEL", about: "IT BLOWS ACROSS, AND TURNS. KEEP IT IN YOUR BACK.", rare: Rare::Rare, radius: 3.2, pull: 1.3, rest: 0.0, gates: &[(0.0, 0.40), (PI, 0.40)], features: &[Feature::Wind { power: 2.6 }], ink: [[0.22, 0.34, 0.36], [0.55, 0.95, 0.90]] },
    Arena { name: "REVOLVING DOORS", about: "TWO PAIRS OF DOORS. IN HERE, OUT THERE, BEHIND THEM.", rare: Rare::Epic, radius: 3.3, pull: 1.3, rest: 0.0, gates: &[(HALF * 0.5, 0.28), (PI + HALF * 0.5, 0.28)], features: &[Feature::Doors { a: v(2.1, 0.0), b: v(-2.1, 0.0), r: 0.36 }, Feature::Doors { a: v(0.0, 2.1), b: v(0.0, -2.1), r: 0.36 }], ink: [[0.12, 0.08, 0.26], [0.60, 0.35, 1.0]] },
    Arena { name: "SINKING SHIP", about: "THE DECK LEANS THIS WAY AND THAT, AND SO DO THE ODDS.", rare: Rare::Epic, radius: 3.3, pull: 1.2, rest: 0.0, gates: &[(0.0, 0.34), (TAU / 3.0, 0.34), (TAU * 2.0 / 3.0, 0.34)], features: &[Feature::Tilt { power: 2.4, speed: 0.55 }], ink: [[0.30, 0.18, 0.09], [0.20, 0.55, 0.75]] },
    Arena { name: "LAST CALL", about: "THE GATES GROW UNTIL THERE IS NO WALL LEFT.", rare: Rare::Epic, radius: 3.2, pull: 1.4, rest: 0.0, gates: &[(0.3, 0.16), (0.3 + HALF, 0.16), (0.3 + PI, 0.16), (0.3 + PI + HALF, 0.16)], features: &[Feature::Closing], ink: [[0.24, 0.05, 0.07], [1.0, 0.25, 0.20]] },
    Arena { name: "VOLCANO", about: "A HOT TOP, A COOL MOAT. PUSH THEM UP.", rare: Rare::Legendary, radius: 3.4, pull: 1.6, rest: 2.0, gates: &[(HALF, 0.28), (-HALF, 0.28)], features: &[Feature::Lava { at: v(0.0, 0.0), r: 1.0 }, Feature::Bumper { at: v(0.0, 0.0), r: 0.42 }], ink: [[0.14, 0.08, 0.07], [1.0, 0.40, 0.05]] },
    Arena { name: "ORRERY", about: "PLANETS ON THEIR ROUNDS. TIME YOUR DASHES.", rare: Rare::Legendary, radius: 3.4, pull: 1.2, rest: 0.0, gates: &[(0.0, 0.28), (TAU / 3.0, 0.28), (TAU * 2.0 / 3.0, 0.28)], features: &[Feature::Planet { far: 1.1, r: 0.24, speed: 1.2, start: 0.0 }, Feature::Planet { far: 1.8, r: 0.30, speed: -0.8, start: 2.0 }, Feature::Planet { far: 2.5, r: 0.20, speed: 0.6, start: 4.0 }], ink: [[0.03, 0.04, 0.12], [0.80, 0.70, 0.40]] },
    Arena { name: "THE MACHINE", about: "THE GROOVE, THE HAND, THE SPRINGS AND THE HOLE. GOOD LUCK.", rare: Rare::Mythic, radius: 3.6, pull: 1.5, rest: 1.9, gates: &[(0.0, 0.22), (PI, 0.22)], features: &[Feature::Pit { r: 0.55 }, Feature::Rail { r: 2.7 }, Feature::Arm { long: 3.0, speed: -0.8 }, Feature::Spring { at: v(0.0, 1.9), r: 0.34 }, Feature::Spring { at: v(0.0, -1.9), r: 0.34 }], ink: [[0.11, 0.11, 0.13], [1.0, 0.55, 0.12]] },
    // Not to be had: the great dish on the plaza, large enough for the BIG ONE.
    Arena { name: "GRAND DISH", about: "FOR FOUR AND A GIANT.", rare: Rare::Mythic, radius: 4.4, pull: 1.0, rest: 0.0, gates: &[(HALF * 0.5, 0.20), (HALF * 1.5, 0.20), (HALF * 2.5, 0.20), (HALF * 3.5, 0.20)], features: &[], ink: [[0.16, 0.10, 0.22], [1.0, 0.72, 0.20]] },
];

/// Those that can be owned.
pub const OWNABLE: usize = 17;
pub const GRAND: u8 = 17;
/// The largest rim there is, in metres: what a dish in the city has to leave room for.
pub const WIDEST: f32 = 4.4;

pub fn arena(n: u8) -> &'static Arena {
    ARENAS.get(n as usize).unwrap_or(&ARENAS[0])
}

impl Arena {
    /// How high the floor is this far out.
    pub fn floor(&self, r: f32) -> f32 {
        let d = r - self.rest;
        self.pull * d * d * 0.045
    }
    /// How wide the gates are by now, each half in radians.
    pub fn gate(&self, half: f32, seconds: f32) -> f32 {
        if self.features.contains(&Feature::Closing) { half + (seconds * 0.014).min(0.62) } else { half }
    }
    pub fn open(&self, angle: f32, seconds: f32) -> bool {
        self.gates.iter().any(|(at, half)| ((angle - at + PI).rem_euclid(TAU) - PI).abs() < self.gate(*half, seconds))
    }
    /// Which way the wind blows or the deck leans.
    pub fn lean(&self, seconds: f32) -> Vec2 {
        self.features.iter().fold(Vec2::ZERO, |sum, f| match *f {
            Feature::Wind { power } => sum + Vec2::X * power * (seconds * 0.7).sin().clamp(-0.7, 0.7) / 0.7,
            Feature::Tilt { power, speed } => sum + Vec2::from_angle(seconds * speed) * power * (seconds * 0.4).sin().abs(),
            _ => sum,
        })
    }
}

/// Where a planet is.
pub fn planet(far: f32, speed: f32, start: f32, seconds: f32) -> Vec2 {
    Vec2::from_angle(start + seconds * speed) * far
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dishes_make_sense() {
        assert_eq!(ARENAS.len(), OWNABLE + 1);
        for a in ARENAS {
            assert!(a.radius <= WIDEST && a.gates.iter().all(|g| g.1 < 0.6), "{}", a.name);
            assert!(!a.gates.is_empty() || a.pull > 1.0, "{} would never end", a.name);
        }
        assert!(arena(0).open(0.5, 0.0) && !arena(0).open(1.5, 0.0));
    }
}
