//! What is left of one that fell: its lights flicker and go out, and what was hit hard comes off and lies
//! beside it. All of it is worked out from what everybody was told, so everybody sees the same.

use crate::{data::bodies::{man::*, walks_on_two}, sim::foe::{Foe, TAKES_OFF}};
use bevy::math::{Quat, Vec3};
use oz_core::model::{BlockModel, Paint};

/// Seconds after which its lights are out, and how often they come on again before that.
const GOES_OUT: f32 = 1.1;
const FLICKERS: f32 = 31.0;
/// How fast what comes off flies: away, up, and what pulls it down again, in metres and seconds.
const FLIES: f32 = 2.6;
const UP: f32 = 2.4;
const FALLS: f32 = 9.8;
/// How high its middle lies when it lies there.
const RESTS: f32 = 0.12;
/// From how high up on a body to how high there are arms, and from how far beside the middle on.
const ARMS: (f32, f32) = (0.40, 0.82);
const BESIDE: f32 = 0.55;

/// The same with nothing in it that shines.
pub fn dark(mut m: BlockModel) -> BlockModel {
    let out = |p: &mut Paint| if (p.unlit() || *p == Paint::Screen) && *p != Paint::White { *p = Paint::Dark };
    m.parts.iter_mut().for_each(|p| out(&mut p.paint));
    m.hulls.iter_mut().for_each(|h| out(&mut h.paint));
    m
}

/// Whether there is still light in one that fell so long ago.
pub fn lit(f: &Foe) -> bool {
    f.alive() || f.t < GOES_OUT && (f.t * FLICKERS + f.id as f32).sin() * 0.5 + 0.5 > f.t / GOES_OUT
}

/// How far up a body a hit has to be not to take a leg from under it.
const LEGS: f32 = 0.38;

/// Whether it falls forward: hit from behind, or in a leg.
pub fn on_its_face(f: &Foe) -> bool {
    f.felt.way.dot(f.facing()) > 0.0 || !f.felt.head && f.felt.high < LEGS
}

/// The limbs that came off when it fell: a head, or an arm from the shoulder down.
pub fn off(f: &Foe) -> &'static [usize] {
    if f.alive() || !walks_on_two(f.kind) || f.felt.hard < TAKES_OFF { return &[] }
    let beside = f.felt.aside / f.kind.facts().wide.max(0.05);
    if f.felt.head { &[HEAD] } else if !(ARMS.0..ARMS.1).contains(&f.felt.high) { &[] } else if beside > BESIDE { &[ARM_R, FORE_R] } else if beside < -BESIDE { &[ARM_L, FORE_L] } else { &[] }
}

/// How far what came off has flown from where it was `high` metres over the ground, and how it is turned.
pub fn flown(f: &Foe, high: f32) -> (Vec3, Quat) {
    // When it comes down it stays there, and rolls no further.
    let down = (UP + (UP * UP + 2.0 * FALLS * (high - RESTS).max(0.0)).sqrt()) / FALLS;
    let t = f.t.clamp(0.0, down);
    let way = Vec3::new(f.felt.way.x, 0.0, f.felt.way.y);
    let axis = Vec3::Y.cross(way).normalize_or(Vec3::X);
    (way * FLIES * f.felt.hard.min(1.2) * t + Vec3::Y * (UP * t - 0.5 * FALLS * t * t), Quat::from_axis_angle(axis, t * 8.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::foes::Kind, sim::foe::Felt};
    use bevy::math::Vec2;

    #[test]
    fn what_comes_off_lands_beside_it_and_stays_there() {
        let mut f = Foe::new(3, Kind::Husk, 1, Vec3::ZERO);
        f.felt = Felt { count: 1, way: Vec2::Y, high: 0.95, aside: 0.0, hard: 1.0, head: true };
        assert!(off(&f).is_empty() && lit(&f), "nothing comes off one that stands");
        f.fall();
        assert_eq!(off(&f), &[HEAD]);
        f.t = 4.0;
        let (a, _) = flown(&f, 1.7);
        f.t = 8.0;
        assert_eq!(a, flown(&f, 1.7).0);
        assert!((1.7 + a.y - RESTS).abs() < 0.01 && a.z > 0.5, "{a}");
        assert!(!lit(&f));
        f.felt = Felt { head: false, aside: f.kind.facts().wide, high: 0.6, ..f.felt };
        assert_eq!(off(&f), &[ARM_R, FORE_R]);
        f.felt.hard = 0.3;
        assert!(off(&f).is_empty());
        // From in front it goes over backward, from behind and with a leg gone on its face.
        f.felt = Felt { way: -f.facing(), high: 0.7, ..f.felt };
        assert!(!on_its_face(&f));
        f.felt.way = f.facing();
        assert!(on_its_face(&f));
        f.felt = Felt { way: -f.facing(), high: 0.2, ..f.felt };
        assert!(on_its_face(&f));
    }
}
