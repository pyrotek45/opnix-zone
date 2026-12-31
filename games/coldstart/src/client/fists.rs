//! One's own two hands as they are seen from between them: a palm, a thumb and four fingers that close
//! round what they hold, as wide and as deep as it is, and a sleeve from the wrist to the elbow.
//!
//! Every hand is made at the size of life in the space of what it holds: what stands up in it runs along Y,
//! what lies in it along Z, ahead is -Z.

use bevy::math::{Vec2, Vec3};
use oz_core::{handling::{Grasp, Held}, model::{BlockModel, Paint as P}};

/// How thick a finger, a palm and a thumb are, and how far apart two fingers lie.
const FINGER: f32 = 0.019;
const PALM: f32 = 0.026;
const THUMB: f32 = 0.022;
const APART: f32 = 0.0215;
/// What the skin of a hand stands off from what it holds: two faces are never in one place.
const OFF: f32 = 0.002;
/// How long the sleeve is before it goes out of view, how thick at the wrist and at the elbow.
const SLEEVE: f32 = 0.92;
const WRIST: f32 = 0.056;
const ELBOW: f32 = 0.108;

/// What a hand is made of: a glove without fingertips, the plates on it, and what comes out of it. Fingers are
/// light, for what they close round is dark.
const GLOVE: P = P::Walnut;
const PLATE: P = P::Bone;
const SKIN: P = P::Cream;

/// A finger along these places, the first part of it in the glove.
fn finger(m: BlockModel, way: &[Vec3], thick: f32) -> BlockModel {
    let mut m = m;
    for (i, w) in way.windows(2).enumerate() {
        // Each part is a little thinner than the one before, so that no two of their faces meet.
        let thick = thick * (1.0 - 0.07 * i as f32);
        m = m.segment(if i == 0 { GLOVE } else { SKIN }, w[0].to_array(), w[1].to_array(), thick);
        if i + 2 < way.len() { m = m.ball(SKIN, w[1].to_array(), [thick * 1.16; 3]) }
    }
    m
}

/// The hand of that side (-1 left, 1 right) that holds something so, half as wide and as deep as this, with
/// the trigger there if it has one.
pub fn hand(side: f32, held: &Held, trigger: Vec3) -> BlockModel {
    let (w, d) = (held.half.x + OFF, held.half.y + OFF);
    let at = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
    let mut m = BlockModel::new();
    match held.grasp {
        Grasp::Trigger | Grasp::Post => {
            let points = held.grasp == Grasp::Trigger;
            // The heel behind, the palm along the outer side.
            let deep = (d * 2.0).max(0.05);
            m = m.cube(GLOVE, at(w + PALM * 0.5, 0.0, d - deep * 0.5 + 0.012).to_array(), [PALM, 0.088, deep * 0.86 + 0.012])
                .cube(GLOVE, at(w * 0.30 + PALM * 0.4, -0.006, d + PALM * 0.5).to_array(), [w * 1.2 + PALM, 0.076, PALM + 0.001])
                .cube(PLATE, at(w + PALM + 0.003, 0.004, d - deep * 0.5 + 0.014).to_array(), [0.009, 0.066, deep * 0.62]);
            for i in 0..4 {
                let y = 0.0335 - APART * i as f32;
                if points && i == 0 {
                    // Along the side of the gun, and in to the trigger.
                    let knuckle = at(w + FINGER * 0.62, y + 0.006, -d * 0.55);
                    let bend = Vec3::new(side * (w + FINGER * 0.5), trigger.y * 0.8 + (y + 0.006) * 0.2, trigger.z * 0.72 - d * 0.28);
                    m = finger(m, &[knuckle, bend, trigger + at(0.003, 0.0, -0.002)], FINGER);
                    continue;
                }
                // Round the front, and the tips back along the far side. The middle ones are the longest.
                let tip = [-0.010, 0.004, 0.0, -0.008][i] + d * 0.35;
                let front = -(d + FINGER * 0.52);
                m = finger(m, &[at(w + FINGER * 0.55, y, front * 0.55), at(w * 0.72 + FINGER * 0.30, y, front), at(-w * 0.72 - FINGER * 0.30, y, front), at(-w - FINGER * 0.52, y, front + 0.016 + tip.max(0.004))], FINGER);
                m = m.cube(PLATE, at(w * 0.1, y, front - FINGER * 0.5).to_array(), [w * 1.05, FINGER * 0.72, 0.007]);
            }
            // The thumb lies along the near side, over the tips of the fingers.
            let high = 0.046;
            m = finger(m, &[at(w * 0.4, high - 0.012, d + PALM * 0.6), at(-w - THUMB * 0.50, high, d * 0.35), at(-w - THUMB * 0.54, high + 0.003, -d * 0.62)], THUMB);
        }
        Grasp::Under | Grasp::Over => {
            // An upturned palm; over something it is the same, turned round its length, so the sides change.
            let over = if held.grasp == Grasp::Over { -1.0 } else { 1.0 };
            let at = |x: f32, y: f32, z: f32| Vec3::new(x * side, y * over, z);
            let low = -(PALM * 0.5 + OFF);
            m = m.cube(GLOVE, at(w * 0.20 + 0.004, low, 0.004).to_array(), [w * 1.5 + 0.020, PALM, 0.088])
                .cube(GLOVE, at(w * 0.55 + 0.012, low - 0.006, 0.048).to_array(), [0.052, PALM + 0.004, 0.040])
                .cube(PLATE, at(w * 0.20 + 0.004, low - PALM * 0.5 - 0.003, 0.0).to_array(), [w * 1.1 + 0.012, 0.009, 0.062]);
            for i in 0..4 {
                let z = 0.0335 - APART * i as f32 - 0.004;
                let high = [0.016, 0.024, 0.022, 0.012][i];
                m = finger(m, &[at(-w * 0.35, low, z), at(-w - FINGER * 0.54, low + 0.006, z), at(-w - FINGER * 0.56, low + 0.018 + high, z)], FINGER);
            }
            m = finger(m, &[at(w * 0.7 + 0.012, low, 0.030), at(w + THUMB * 0.54, low + 0.012, 0.006), at(w + THUMB * 0.56, low + 0.036, -0.026)], THUMB);
        }
        Grasp::Pinch => {
            // The tips of thumb and first two fingers on it, the hand below and behind, the others curled in.
            let mid = at(0.040, -0.050, 0.045);
            m = m.cube(GLOVE, mid.to_array(), [PALM + 0.004, 0.066, 0.076]).cube(PLATE, (mid + at(PALM * 0.5 + 0.005, 0.0, -0.002)).to_array(), [0.009, 0.050, 0.054]);
            for i in 0..2 {
                let y = -0.012 - APART * i as f32;
                m = finger(m, &[at(0.040, y - 0.012, 0.012), at(0.036, y * 0.7, -0.016), at(w * 0.7 + FINGER * 0.4, y * 0.35, -0.004 - 0.004 * i as f32)], FINGER);
            }
            for i in 2..4 {
                let y = -0.018 - APART * i as f32;
                m = finger(m, &[at(0.040, y, 0.010), at(0.018, y, -0.002), at(0.012, y, 0.028)], FINGER);
            }
            m = finger(m, &[at(0.030, -0.040, 0.050), at(0.004, -0.030, 0.036), at(-w * 0.5 - 0.004, -0.004, w + 0.006)], THUMB);
        }
    }
    let wrist = wrist(side, held);
    m.ball(SKIN, wrist.to_array(), [WRIST * 1.02; 3])
}

/// Where the arm goes on from a hand that holds something so.
pub fn wrist(side: f32, held: &Held) -> Vec3 {
    let (w, d) = (held.half.x + OFF, held.half.y + OFF);
    match held.grasp {
        Grasp::Trigger | Grasp::Post => Vec3::new(side * (w * 0.55 + 0.012), -0.020, d + PALM + 0.016),
        Grasp::Under => Vec3::new(side * (w * 0.55 + 0.014), -PALM * 0.5 - 0.012, 0.082),
        Grasp::Over => Vec3::new(side * (w * 0.55 + 0.014), PALM * 0.5 + 0.012, 0.082),
        Grasp::Pinch => Vec3::new(side * 0.042, -0.058, 0.096),
    }
}

/// A forearm from the wrist back along +Z, in one's own colours: a cuff, a sleeve that widens, a strap.
pub fn sleeve(cloth: P) -> BlockModel {
    let ring = |z: f32, r: f32| (0..8).map(move |i| { let a = (i as f32 + 0.5) * std::f32::consts::TAU / 8.0; [a.cos() * r, a.sin() * r, z] });
    let wide = |z: f32| (WRIST + (ELBOW - WRIST) * (z / 0.5).min(1.0)) * 0.5;
    let tube = |m: BlockModel, paint: P, from: f32, to: f32, more: f32| m.hull_points(paint, &ring(from, wide(from) + more).chain(ring(to, wide(to) + more)).collect::<Vec<_>>());
    let m = tube(BlockModel::new(), SKIN, -0.012, 0.050, -0.004);
    let m = tube(m, PLATE, 0.030, 0.058, 0.008);
    let m = tube(m, cloth, 0.046, 0.34, 0.005);
    let m = tube(m, cloth, 0.335, SLEEVE, 0.0055);
    // The hem of it, and a strap round it with something to read the time from.
    let m = tube(m, cloth, 0.050, 0.075, 0.011);
    tube(m, P::Walnut, 0.115, 0.140, 0.010)
}

/// The numbers that make two hands the same model.
pub fn shape(held: &Held) -> (Grasp, i32, i32) {
    (held.grasp, (held.half.x * 1000.0) as i32, (held.half.y * 1000.0) as i32)
}

/// A hand round the handle of a blade or a tool.
pub fn round(thick: f32) -> Held {
    Held { grasp: Grasp::Post, half: Vec2::splat(thick * 0.5), place: oz_core::handling::Placed::IDENTITY }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{guns::{Gun, GunKind, GunSeed, Maker}, stuff::Rare};
    use oz_core::{arsenal::{assemble, sight_line}, handling::{self, HIP, Holds, SHOULDER, VIEW_SCALE}, model::part_points};

    fn guns() -> impl Iterator<Item = Gun> {
        GunKind::ALL.into_iter().flat_map(|kind| Maker::ALL.into_iter().flat_map(move |maker| [Rare::Plain, Rare::Storied].map(move |rare| GunSeed { seed: 5, maker, kind, rare, level: 3, worked: crate::data::fits::Worked::NOT }.build())))
    }
    fn holds(g: &Gun) -> Holds {
        Holds::of(&g.def, &g.parts, &handling::past_the_cheek(&g.def, &assemble(&g.def, &g.parts)), &sight_line(&g.def, &g.parts))
    }
    fn points(m: &BlockModel) -> Vec<Vec3> {
        m.parts.iter().flat_map(part_points).chain(m.hulls.iter().flat_map(|h| h.points.iter().copied())).collect()
    }

    #[test]
    fn no_two_faces_of_a_hand_fight() {
        for g in guns() {
            let on = holds(&g);
            for (side, held, trigger) in [(1.0, on.grip, on.trigger), (-1.0, on.fore, Vec3::ZERO), (-1.0, on.mag, Vec3::ZERO), (1.0, on.action, Vec3::ZERO)] {
                let mut m = hand(side, &held, trigger);
                oz_core::flush::separate(&mut m.parts, oz_core::flush::MODEL_GAP);
                let fights = oz_core::flush::fights(&m.parts, oz_core::flush::MODEL_GAP * 0.5);
                assert!(fights.is_empty(), "{}: {held:?} {fights:?}", g.name);
            }
        }
    }

    /// Down the sights nothing of a hand is where one looks, and nothing of it is cut open by the eye.
    #[test]
    fn hands_are_never_in_the_way_of_the_sights_nor_too_near_the_eye() {
        for g in guns() {
            let on = holds(&g);
            let aimed = handling::aimed(&sight_line(&g.def, &g.parts), on.relief);
            let hip = handling::Placed::at(if g.def.shoulder_fired() { SHOULDER } else { HIP });
            for (side, held, trigger) in [(1.0, on.grip, on.trigger), (-1.0, on.fore, Vec3::ZERO)] {
                let m = hand(side, &held, trigger);
                for (gun, at_eye) in [(aimed, true), (hip, false)] {
                    for p in points(&m) {
                        let p = gun.point(held.place.point(p) * VIEW_SCALE);
                        let near = -p.z;
                        assert!(near > handling::NEAR_CLEAR || p.y < near * -0.75, "{} {held:?}: {p} is too near", g.name);
                        // The middle of what is seen, and all that is over it.
                        if at_eye { assert!(near < 0.0 || p.y / near < -0.035 || p.x.abs() / near > 0.12, "{} {held:?}: {p} is in the way", g.name) }
                    }
                }
            }
        }
    }

    /// The finger is at the trigger, in front of the grip and under the gun.
    #[test]
    fn a_finger_finds_the_trigger() {
        for g in guns() {
            let on = holds(&g);
            let at = on.grip.place.point(on.trigger);
            assert!(at.z < on.grip.place.at.z && at.y > on.grip.place.at.y - 0.02, "{}: {at} from {}", g.name, on.grip.place.at);
            let tip = points(&hand(1.0, &on.grip, on.trigger)).into_iter().map(|p| p.distance(on.trigger)).fold(f32::MAX, f32::min);
            assert!(tip < 0.02, "{}: {tip}", g.name);
        }
    }
}
