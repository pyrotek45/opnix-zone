//! What grows in the stairways of a tower that is held: a heap of the black, with eyes in it that look for somebody.

use super::easel::{Easel, key};
use crate::sim::garrison::Foot;
use bevy::prelude::*;
use oz_core::{model::{BlockModel, Paint, Part, Shape}, noise::hash3, rng::Rng};

/// From how far off it is drawn (m), and how many eyes one has.
pub const SEEN_FROM: f32 = 24.0;
const EYES: usize = 7;
/// How large an eye is (m), and how often it shuts (s).
const EYE: f32 = 0.17;
const BLINKS: f32 = 3.4;

/// The heap itself, for a stairway so wide, so high and so deep, round the middle of its floor.
fn heap(size: Vec3, seed: u64) -> BlockModel {
    let mut rng = Rng::new(seed);
    let mut m = BlockModel::new();
    let mut lump = |m: &mut BlockModel, paint: Paint, pos: Vec3, size: Vec3| m.parts.push(Part { shape: Shape::Shard, paint, pos, size, rot: Quat::from_euler(EulerRot::XYZ, rng.range(-0.7, 0.7), rng.range(0.0, 3.0), rng.range(-0.7, 0.7)), anim: oz_core::model::Anim::None });
    // From the floor to the ceiling, closer together than anybody is wide.
    let many = (size.y / 0.42) as usize;
    for y in 0..many { for n in 0..4 {
        let k = |w: i32| hash3(y as i32 * 7 + n, w, seed as i32) - 0.5;
        lump(&mut m, if (y + n as usize).is_multiple_of(3) { Paint::Rubber } else { Paint::Dark }, Vec3::new(k(1) * size.x * 0.8, (y as f32 + 0.5) * 0.42, k(2) * size.z * 0.55), Vec3::new(size.x * (0.62 + 0.4 * k(3)), 0.95, size.z * (0.5 + 0.3 * k(4))));
    } }
    // And what reaches out of it for the walls.
    for n in 0..9 {
        let k = |w: i32| hash3(n, w + 40, seed as i32);
        m = m.segment(Paint::Rubber, [(k(1) - 0.5) * size.x, k(2) * size.y, (k(3) - 0.5) * size.z * 0.5], [(k(4) - 0.5) * size.x * 1.15, k(5) * size.y, (k(6) - 0.5) * size.z * 1.1], 0.05 + 0.07 * k(7));
    }
    m
}
fn eye() -> BlockModel { BlockModel::new().cube(Paint::Glow, [0.0; 3], [1.0, 1.0, 0.5]).cube(Paint::Dark, [0.0, 0.0, 0.1], [0.3, 0.86, 0.5]) }

/// Draws one. Its eyes are on whoever looks at it, and blink one after the other.
pub fn show(easel: &mut Easel, meshes: &mut Assets<Mesh>, f: &Foot, eye_at: Vec3, now: f32) {
    let (size, mid) = (f.max - f.min, (f.min + f.max) / 2.0);
    let who = ((mid.x * 10.0) as i32, (mid.y * 10.0) as i32, (mid.z * 10.0) as i32);
    let shape = key(("growth", who));
    let beat = 1.0 + 0.018 * (now * 1.9 + who.0 as f32).sin();
    easel.put(meshes, key(("growth here", who)), shape, Transform::from_translation(mid.with_y(f.min.y)).with_scale(Vec3::new(beat, 1.0, beat)), || heap(size, shape));
    for n in 0..EYES {
        let k = |w: i32| hash3(who.0 + n as i32 * 13, who.1 + w, who.2);
        // On whichever side one is.
        let to = (eye_at - mid).with_y(0.0);
        let out = if to.x.abs() / size.x > to.z.abs() / size.z { Vec3::X * to.x.signum() * size.x * 0.5 } else { Vec3::Z * to.z.signum() * size.z * 0.5 };
        let along = Vec3::new(out.z, 0.0, -out.x).normalize_or_zero() * (k(1) - 0.5) * if out.x != 0.0 { size.z } else { size.x } * 0.7;
        let at = mid + out * 1.02 + along + Vec3::Y * (k(2) - 0.5) * size.y * 0.72;
        let open = (((now + k(3) * BLINKS) % BLINKS) * 9.0 - 1.0).abs().clamp(0.06, 1.0);
        let look = Transform::from_translation(at).looking_at(at * 2.0 - eye_at, Vec3::Y);
        let wide = EYE * (0.6 + 0.8 * k(4));
        easel.light(meshes, key(("growth eye", who, n)), key("growth eye"), look.with_scale(Vec3::new(wide, wide * 0.6 * open, wide * 0.5)), eye);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One can neither see nor slip through it.
    #[test]
    fn it_fills_the_stairway() {
        let size = Vec3::new(1.4, 2.9, 2.5);
        let m = heap(size, 5);
        let (lo, hi) = m.bounds().expect("something");
        assert!(lo.y < 0.3 && hi.y > size.y - 0.3 && hi.x - lo.x > size.x * 0.9 && hi.z - lo.z > size.z * 0.6, "{lo} {hi}");
    }
}
