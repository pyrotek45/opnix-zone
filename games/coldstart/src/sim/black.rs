//! The black: a wall of dark, kilometres deep, that goes over the land from north to south again and again.
//! It is somewhere: one sees it stand on the edge of the world and come nearer, one can sit it out behind
//! boards, drive before it, or go through it the short way. What comes with it hunts.
//!
//! It is nothing but the clock, read later the further south one is, so that everybody in a world has it at
//! the same place without a word about it.

use super::game::{CURFEW_SECONDS, DAY_SECONDS, GREY_SECONDS, Phase, SIREN_SECONDS};
use glam::Vec3;

/// Metres a second it moves: a car is faster, feet are not.
pub const PACE: f64 = 15.0;
/// Metres from its front to its end.
pub const DEEP: f64 = PACE * CURFEW_SECONDS;
/// Metres it is high.
pub const HIGH: f32 = 700.0;
/// Seconds before it is there from which it is worth a word.
pub const SOON: f64 = 240.0;
/// Metres south of the middle at which the clock is read as it is: the south edge of the first fire's place,
/// so that a world begins with it just gone by.
const HOME_EDGE: f64 = 64.0;
/// Seconds in which the light goes, and comes back.
const FADES: f64 = 14.0;

/// The clock as it is read there.
pub fn local(clock: f64, at: Vec3) -> f64 {
    clock - (f64::from(at.z) - HOME_EDGE) / PACE
}
/// Seconds since the last one went by there.
pub fn since(clock: f64, at: Vec3) -> f64 {
    local(clock, at).rem_euclid(DAY_SECONDS)
}
/// The how manieth it is that comes next, or is there.
pub fn which(clock: f64, at: Vec3) -> i64 {
    local(clock, at).div_euclid(DAY_SECONDS) as i64
}
/// What it is like there.
pub fn phase(clock: f64, at: Vec3) -> Phase {
    let h = since(clock, at);
    if h >= GREY_SECONDS { Phase::Curfew } else if h >= GREY_SECONDS - SIREN_SECONDS { Phase::Siren } else { Phase::Grey }
}
/// How much light is left there, from 0 to 1.
pub fn light(clock: f64, at: Vec3) -> f32 {
    let h = since(clock, at);
    let k = |s: f64| oz_core::noise::smooth((s / FADES).clamp(0.0, 1.0) as f32);
    k(h).min(k(GREY_SECONDS + 2.0 - h))
}
/// Metres to its front if it comes, and to its end once it has gone by.
pub fn off(clock: f64, at: Vec3) -> (f64, f64) {
    let h = since(clock, at);
    ((GREY_SECONDS - h).max(0.0) * PACE, h * PACE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Vec3 = Vec3::new(32.0, 0.0, 64.0);

    /// Seconds of the black somebody has who drives from `z` that fast (m/s, south is more) until that one is over for
    /// whoever stays at home.
    fn dark(z: f32, pace: f32) -> u32 {
        (0..320).filter(|t| phase(GREY_SECONDS - 20.0 + f64::from(*t), Vec3::new(0.0, 0.0, z + pace * *t as f32)).curfew()).count() as u32
    }

    #[test]
    fn who_drives_before_it_stays_out_of_it_and_who_drives_through_has_it_short() {
        let stays = dark(0.0, 0.0);
        assert!((f64::from(stays) - CURFEW_SECONDS).abs() < 2.0, "{stays}");
        assert_eq!(dark(64.0, 24.0), 0);
        assert!(dark(0.0, -24.0) * 2 < stays, "{}", dark(0.0, -24.0));
    }

    #[test]
    fn at_the_fire_it_is_the_clock_and_nothing_else() {
        for t in [0.0, 500.0, 730.0, 800.0, 1300.0] {
            assert_eq!(since(t, HOME), t.rem_euclid(DAY_SECONDS));
            assert!(light(t, HOME) == 0.0 || !phase(t, HOME).curfew() || since(t, HOME) < GREY_SECONDS + 3.0);
        }
    }
}
