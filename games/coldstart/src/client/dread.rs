//! The last minute before the black is there, and the moment it is: a gale that runs before it, eyes that open in it one
//! pair after another, lamps that die as it goes over them, and then nothing at all for the length of a breath.
//!
//! All of it is worked out from the clock, as the black itself is: everybody in a world has it at the same moment.

use super::{fx::Fx, sky::Eye};
use crate::sim::{Game, black, game::GREY_SECONDS};
use bevy::prelude::Vec3;
use oz_core::noise::{hash3, smooth};

/// Seconds before it comes over somebody from which all this begins, and those of them in which everything holds its breath.
const BEGINS: f32 = 48.0;
const HOLDS_BREATH: f32 = 5.0;
/// Seconds of which each is counted aloud.
pub const COUNTED: f32 = 10.0;
/// Seconds before and after it is over a lamp in which that one flickers, and seconds it is out in between.
const LAMP_FEARS: f32 = 6.0;
const LAMP_OUT: f32 = 4.0;
const LAMP_RETURNS: f32 = 3.0;
/// Pairs of eyes in it, how far apart two of a pair are and how large each is, against how far off they are.
const EYES: i32 = 64;
const EYES_APART: f32 = 0.011;
const EYE_LARGE: f32 = 0.0042;
/// The furthest at which they are drawn, whatever they really are away (m): the land ends not far behind it.
const EYES_AT: f32 = 130.0;
/// Seconds the screen is black once it has somebody, and seconds in which one sees again.
const SWALLOWS: (f32, f32) = (0.5, 1.7);
/// Most that everything trembles before it. Little: somebody may be aiming.
const TREMBLES: f32 = 0.10;

/// Seconds until it is over that place, if it comes within so many and is not there yet.
fn left(clock: f64, at: Vec3, within: f32) -> Option<f32> {
    let left = (GREY_SECONDS - black::since(clock, at)) as f32;
    (left > 0.0 && left < within).then_some(left)
}

/// How near it is: nought until its last minute, one when it is there.
pub fn near(g: &Game) -> f32 {
    left(g.clock, g.hero.at, BEGINS).map_or(0.0, |l| 1.0 - l / BEGINS)
}
/// How much of all other sound is left: it goes away in the end, so that one hears one's own heart.
pub fn hush(g: &Game) -> f32 {
    left(g.clock, g.hero.at, HOLDS_BREATH).map_or(0.0, |l| smooth(1.0 - l / HOLDS_BREATH))
}
/// Seconds that are left, for as long as they are counted.
pub fn counts(g: &Game) -> Option<f32> {
    left(g.clock, g.hero.at, COUNTED)
}

/// How much light a lamp that stands there gives just now, from 0 to 1. They go out one after another down the street.
pub fn lamp(clock: f64, at: Vec3, now: f32) -> f32 {
    let past = (black::since(clock, at) - GREY_SECONDS) as f32;
    // Slow enough not to be a strobe.
    let flickers = |fear: f32| 1.0 - fear * (0.5 + 0.5 * (now * 9.0 + at.x).sin() * (now * 5.3 + at.z).sin()).clamp(0.0, 1.0);
    if past < -LAMP_FEARS { 1.0 } else if past < 0.0 { flickers(0.9 * (1.0 + past / LAMP_FEARS)) } else if past < LAMP_OUT { 0.0 } else if past < LAMP_OUT + LAMP_RETURNS { flickers(0.9) * (past - LAMP_OUT) / LAMP_RETURNS } else { 1.0 }
}

/// How black the screen is, so many seconds after it came over somebody.
pub fn swallowed(since: f32) -> f32 {
    1.0 - smooth(((since - SWALLOWS.0) / SWALLOWS.1).clamp(0.0, 1.0))
}

/// Where the eyes with that number are, seen from there: which way and how far up, both against how far off they are; and how
/// far open they are.
fn eyes(n: i32, now: f32, near: f32) -> Option<(Vec3, f32)> {
    let chance = |k: i32| hash3(n, k, 61);
    // The boldest first.
    let opened = (near - 0.9 * n as f32 / EYES as f32) * 9.0;
    if opened <= 0.0 { return None }
    let blinks = now * 0.31 + chance(4) * 7.0;
    let lid = smooth(((blinks.fract() - 0.03).abs() * 40.0).min(1.0));
    let side = (chance(1) - 0.5) * 2.4;
    Some((Vec3::new(side, 0.05 + 0.62 * chance(2).powf(1.6), -1.0), opened.min(1.0) * lid))
}

/// What of it is to be seen and felt in this frame. Gives back how much everything trembles.
pub fn shows(g: &Game, fx: &mut Fx, eye: &Eye, now: f32, dt: f32) -> f32 {
    let k = near(g);
    if k <= 0.0 { return 0.0 }
    let off = black::off(g.clock, eye.at).0 as f32;
    let far = off.clamp(12.0, EYES_AT);
    for n in 0..EYES {
        let Some((to, open)) = eyes(n, now, k) else { continue };
        let mid = eye.at + to * far;
        let size = far * EYE_LARGE * (0.7 + 0.8 * hash3(n, 3, 61)) * open;
        if size < 0.01 { continue }
        for side in [-1.0_f32, 1.0] { fx.star(mid + Vec3::X * side * far * EYES_APART * (0.7 + 0.6 * hash3(n, 5, 61)), size, [3.2, 0.42, 0.16]) }
    }
    if !g.places.roofed(g.hero.at) { fx.gale(eye.at, k, dt) }
    TREMBLES * k.powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamps_go_out_one_after_another_and_come_back() {
        let street: Vec<Vec3> = (0..6).map(|n| Vec3::new(3.0, 5.0, n as f32 * 30.0)).collect();
        let over = |z: f32| GREY_SECONDS + (f64::from(z) - 64.0) / black::PACE;
        // Over the third of them it has just come: that one is out, and the one it has not reached is not.
        let clock = over(60.0) + 1.0;
        let dark: Vec<bool> = street.iter().map(|l| lamp(clock, *l, 0.0) == 0.0).collect();
        assert!(dark[2] && !dark[3] && !dark[5], "{dark:?}");
        assert!(street.iter().all(|l| lamp(over(150.0) + 60.0, *l, 1.0) == 1.0), "they come back");
        assert!(street.iter().all(|l| lamp(300.0, *l, 1.0) == 1.0));
        for s in 0..400 { let k = lamp(over(0.0) - 10.0 + f64::from(s) * 0.1, street[0], s as f32 * 0.1); assert!((0.0..=1.0).contains(&k), "{k}") }
    }

    #[test]
    fn eyes_open_in_it_as_it_comes() {
        let open = |near: f32| (0..EYES).filter(|n| (0..40).any(|t| eyes(*n, t as f32 * 0.2, near).is_some_and(|e| e.1 > 0.5))).count();
        assert_eq!(open(0.0), 0);
        assert!(open(0.3) < open(0.6) && open(1.0) > EYES as usize / 2, "{} {} {}", open(0.3), open(0.6), open(1.0));
    }

    #[test]
    fn one_sees_again_after_a_breath() {
        assert_eq!(swallowed(0.0), 1.0);
        assert_eq!(swallowed(SWALLOWS.0 + SWALLOWS.1), 0.0);
    }
}
