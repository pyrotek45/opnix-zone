//! What the Toll look like: black iron, old bone, rags, and something burning in every one of them.
//! All look along -Z, as in [`crate::models`].

use crate::{
    data::Kind,
    models::{Arm as Blow, Motion, Rig, Stilts, both, by_turns},
};
use oz_arcade::{
    easel::{Surface, around},
    prelude::*,
};
use std::f32::consts::TAU;

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const BLACK: Vec3 = v(0.105, 0.105, 0.12);
const RUST: Vec3 = v(0.25, 0.115, 0.065);
const BONE: Vec3 = v(0.64, 0.58, 0.46);
const RAG: Vec3 = v(0.17, 0.12, 0.115);
const COFFIN: Vec3 = v(0.17, 0.10, 0.065);
const TOMB: Vec3 = v(0.25, 0.26, 0.27);
const MOSS: Vec3 = v(0.12, 0.16, 0.08);
const TARNISH: Vec3 = v(0.36, 0.27, 0.12);
const COAL: Vec3 = v(1.0, 0.36, 0.08);
const CANDLE: Vec3 = v(1.0, 0.66, 0.26);
const PALE: Vec3 = v(0.72, 0.95, 0.8);

/// A flame: a few tongues of different height that lean apart, the hot one in the middle.
fn fire(s: &mut Sculpt, at: Vec3, r: f32) {
    let foot = at - Vec3::Y * r * 0.9;
    s.glow(2.2);
    for (i, (_, w)) in around(4).enumerate() {
        let up = r * (1.7 + (i as f32 * 2.3).sin() * 0.5);
        s.rod(foot + w * r * 0.42 + Vec3::Y * r * 0.2, foot + w * r * 0.7 + Vec3::Y * up, r * 0.42, r * 0.02, COAL).ball(foot + w * r * 0.4 + Vec3::Y * r * 0.25, Vec3::splat(r * 0.42), COAL);
    }
    s.glow(3.2).rod(foot + Vec3::Y * r * 0.5, foot + Vec3::Y * r * 3.0, r * 0.5, r * 0.02, CANDLE).ball(foot + Vec3::Y * r * 0.45, Vec3::splat(r * 0.52), CANDLE).plain();
}
/// A skull with something in it that looks out.
fn skull(s: &mut Sculpt, at: Vec3, r: f32) {
    s.plain().ball(at, v(r, r * 1.02, r * 1.12), BONE).block(at + v(0.0, -r * 0.75, -r * 0.45), v(r * 1.0, r * 0.55, r * 0.9), BONE).block(at + v(0.0, -r * 0.78, -r * 0.92), v(r * 0.8, r * 0.1, r * 0.06), BLACK);
    s.both(|s| { s.plain().ball(at + v(r * 0.4, r * 0.02, -r * 0.93), v(r * 0.27, r * 0.27, r * 0.2), BLACK); });
    s.glow(3.2).both(|s| { s.ball(at + v(r * 0.4, 0.0, -r * 1.05), Vec3::splat(r * 0.13), COAL); }).plain();
}
/// Strips of cloth hanging from a ring, torn at the end.
fn rags(s: &mut Sculpt, top: f32, low: f32, r: (f32, f32), n: usize, paint: Vec3) {
    s.of(Surface::Fabric);
    for (a, w) in around(n) {
        let side = v(w.z, 0.0, -w.x);
        let half = r.0 * TAU / n as f32 * 0.62;
        let end = low + ((a * 5.0).sin() * 0.5 + 0.5) * (top - low) * 0.35;
        s.plate(&[w * r.0 + side * half + Vec3::Y * top, w * r.0 - side * half + Vec3::Y * top, w * r.1 - side * half * 0.7 + Vec3::Y * end, w * r.1 + side * half * 0.5 + Vec3::Y * (end + 0.05)], paint);
    }
    s.plain();
}
fn ribs(s: &mut Sculpt, at: Vec3, wide: f32, n: usize) {
    s.plain().rod(at - v(0.0, 0.05, -0.03), at + v(0.0, n as f32 * 0.075 + 0.05, 0.03), 0.03, 0.03, BONE);
    for i in 0..n {
        s.ring(at + v(0.0, i as f32 * 0.075, -wide * 0.35), v(0.0, 1.0, 0.12), wide * (0.72 + i as f32 * 0.09), 0.017, BONE);
    }
}
/// An iron lantern hanging from its ring.
fn lantern(s: &mut Sculpt, r: f32) {
    s.of(Surface::Grime).rod(v(0.0, -r * 0.2, 0.0), v(0.0, -r * 1.0, 0.0), 0.012, 0.012, BLACK).rod(v(0.0, -r * 0.8, 0.0), v(0.0, -r * 1.4, 0.0), r * 0.15, r * 0.85, BLACK).rod(v(0.0, -r * 3.1, 0.0), v(0.0, -r * 3.3, 0.0), r * 0.75, r * 0.75, BLACK);
    for (_, w) in around(4) {
        s.rod(w * r * 0.7 - Vec3::Y * r * 1.4, w * r * 0.7 - Vec3::Y * r * 3.1, r * 0.09, r * 0.09, BLACK);
    }
    s.glow(3.0).ball(-Vec3::Y * r * 2.3, v(r * 0.5, r * 0.75, r * 0.5), CANDLE).plain();
}
/// A spiked wheel of a carriage.
fn wheel(s: &mut Sculpt, r: f32) {
    s.of(Surface::Grime).ring(Vec3::ZERO, Vec3::X, r, r * 0.13, BLACK).rod(v(-0.08, 0.0, 0.0), v(0.08, 0.0, 0.0), r * 0.22, r * 0.22, RUST);
    s.of(Surface::Planks);
    for i in 0..3 {
        let t = i as f32 * TAU / 6.0;
        let w = v(0.0, t.sin(), t.cos()) * r;
        s.rod(w, -w, 0.03, 0.03, COFFIN);
    }
}
/// A bell with its lip.
fn bell(s: &mut Sculpt, r: f32) {
    s.of(Surface::Grime).rod(v(0.0, -r * 0.3, 0.0), v(0.0, -r * 1.2, 0.0), r * 0.5, r * 0.66, TARNISH).rod(v(0.0, -r * 1.2, 0.0), v(0.0, -r * 1.75, 0.0), r * 0.66, r * 1.05, TARNISH).ball(v(0.0, -r * 0.34, 0.0), v(r * 0.5, r * 0.3, r * 0.5), TARNISH).ring(v(0.0, -r * 1.72, 0.0), Vec3::Y, r * 1.04, r * 0.09, RUST);
    s.glow(1.6).ball(v(0.0, -r * 1.7, 0.0), v(r * 0.8, r * 0.08, r * 0.8), COAL).plain();
}
/// The foundation of every house: old stones, half sunk, and a few candles.
fn slab(s: &mut Sculpt, half: f32) {
    s.of(Surface::Stone).block(v(0.0, 0.12, 0.0), v(half * 1.9, 0.24, half * 1.9), TOMB).block(v(0.0, 0.3, 0.0), v(half * 1.66, 0.16, half * 1.66), TOMB * 0.85);
    for (a, w) in around(7) {
        s.of(Surface::Soil).ball(w * half * (0.92 + (a * 3.0).sin() * 0.06), v(0.3, 0.13, 0.24), MOSS);
    }
    for (x, z) in [(0.82, -0.82), (0.7, -0.88), (-0.86, -0.76)] {
        let at = v(x * half, 0.24, z * half);
        s.plain().rod(at, at + Vec3::Y * 0.16, 0.035, 0.03, BONE).glow(3.0).ball(at + Vec3::Y * 0.21, v(0.03, 0.055, 0.03), CANDLE);
    }
    s.plain();
}
fn arch(s: &mut Sculpt, at: Vec3, wide: f32, high: f32) {
    s.glow(1.5).block(at + v(0.0, high * 0.5, 0.0), v(wide, high, 0.05), COAL).gem(at + v(0.0, high, 0.0), v(wide * 0.5, wide * 0.7, 0.03), COAL).of(Surface::Stone);
    s.both(|s| { s.rod(at + v(wide * 0.6, 0.0, -0.05), at + v(wide * 0.6, high, -0.05), 0.09, 0.08, TOMB).rod(at + v(wide * 0.6, high, -0.05), at + v(0.0, high + wide * 0.85, -0.05), 0.08, 0.07, TOMB); });
}
/// A roof steep enough that nothing stays on it.
fn roof(s: &mut Sculpt, at: Vec3, wide: f32, long: f32, high: f32, paint: Vec3) {
    s.of(Surface::Tiles).both(|s| { s.plate(&[at + v(wide, 0.0, -long), at + v(wide, 0.0, long), at + v(0.0, high, long), at + v(0.0, high, -long)], paint); });
    s.of(Surface::Stone).plate(&[at + v(-wide * 0.92, 0.0, -long * 0.96), at + v(wide * 0.92, 0.0, -long * 0.96), at + v(0.0, high * 0.94, -long * 0.96)], TOMB).plate(&[at + v(wide * 0.92, 0.0, long * 0.96), at + v(-wide * 0.92, 0.0, long * 0.96), at + v(0.0, high * 0.94, long * 0.96)], TOMB);
    s.of(Surface::Grime).rod(at + v(0.0, high, -long * 1.03), at + v(0.0, high, long * 1.03), 0.05, 0.05, BLACK);
}

pub(crate) fn build(r: &mut Rig, k: Kind) {
    use Motion::*;
    match k {
        Kind::Cinder => {
            r.body(|s| {
                for (a, w) in around(7) {
                    s.of(Surface::Soil).ball(w * 0.24, v(0.15, 0.08 + (a * 2.0).sin().abs() * 0.05, 0.15), BLACK);
                }
                s.plain().rod(v(-0.3, 0.06, 0.1), v(0.12, 0.2, -0.14), 0.035, 0.03, BONE).rod(v(0.25, 0.05, 0.16), v(-0.05, 0.18, 0.0), 0.03, 0.035, BONE);
                skull(s, v(0.06, 0.2, -0.16), 0.11);
                s.glow(2.2).ball(v(0.0, 0.08, 0.02), v(0.26, 0.09, 0.26), COAL);
            });
            r.part(v(0.0, 0.1, 0.05), Flame(0.5), |s| fire(s, v(0.0, 0.12, 0.0), 0.1));
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.05, 0.0), Vec3::Y, 0.36, 0.025, Vec3::ONE); });
        }
        Kind::Sexton => {
            r.legs(0.12, 0.46, 0.05, (RAG, BONE)).body(|s| {
                rags(s, 0.92, 0.34, (0.2, 0.27), 9, RAG);
                s.of(Surface::Fabric).ball(v(0.0, 0.86, 0.02), v(0.24, 0.18, 0.2), RAG);
                s.of(Surface::Planks).block_at(Transform::from_xyz(0.0, 0.78, 0.26).with_rotation(Quat::from_rotation_x(0.12)), v(0.26, 0.4, 0.12), COFFIN);
            });
            r.hinge(v(0.0, 0.98, -0.04), Look(0.7), |s| {
                skull(s, v(0.0, 1.08, -0.06), 0.13);
                s.of(Surface::Fabric).rod(v(0.0, 1.14, -0.04), v(0.0, 1.17, -0.04), 0.3, 0.28, BLACK).rod(v(0.0, 1.16, -0.04), v(0.0, 1.34, -0.02), 0.15, 0.12, BLACK);
            });
            r.part(v(0.24, 0.84, -0.05), Arm(Blow { side: 0.0, turns: false, back: v(1.0, 0.0, 0.0), blow: v(-0.7, 0.0, 0.0), thrust: 0.12, swing: 0.3 }), |s| {
                s.plain().rod(Vec3::ZERO, v(0.05, -0.2, -0.16), 0.035, 0.03, BONE).rod(v(0.05, -0.2, -0.16), v(-0.02, -0.14, -0.36), 0.03, 0.025, BONE);
                s.of(Surface::Planks).rod(v(0.0, 0.26, -0.2), v(-0.02, -0.5, -0.5), 0.022, 0.022, COFFIN).of(Surface::Grime).plate(&[v(-0.1, -0.46, -0.47), v(0.07, -0.46, -0.47), v(0.06, -0.72, -0.6), v(-0.02, -0.78, -0.63), v(-0.1, -0.72, -0.6)], BLACK);
            });
            r.part(v(-0.26, 0.82, -0.1), Hang(1.0), |s| lantern(s, 0.075));
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).ring(v(0.0, 0.95, 0.0), Vec3::Y, 0.17, 0.05, Vec3::ONE); });
        }
        Kind::Watchman => {
            r.legs(0.14, 0.52, 0.055, (BLACK, BONE)).body(|s| {
                ribs(s, v(0.0, 0.66, 0.0), 0.2, 3);
                s.glow(2.4).ball(v(0.0, 0.8, 0.0), v(0.08, 0.12, 0.07), COAL);
                s.of(Surface::Corroded).block(v(0.0, 0.94, 0.02), v(0.44, 0.1, 0.3), RUST).both(|s| { s.ball(v(0.25, 0.98, 0.0), v(0.14, 0.11, 0.15), BLACK); });
                rags(s, 0.62, 0.24, (0.16, 0.24), 7, RAG);
            });
            r.hinge(v(0.0, 1.02, 0.0), Look(0.8), |s| {
                // A kettle hat, and nothing under it but a light.
                s.of(Surface::Grime).ball(v(0.0, 1.17, 0.0), v(0.13, 0.13, 0.14), BLACK).rod(v(0.0, 1.16, 0.0), v(0.0, 1.13, 0.0), 0.16, 0.25, BLACK).rod(v(0.0, 1.27, 0.0), v(0.0, 1.4, 0.0), 0.03, 0.005, RUST);
                s.glow(3.0).block(v(0.0, 1.09, -0.12), v(0.15, 0.035, 0.03), COAL);
            });
            r.part(v(0.27, 0.9, -0.05), Arm(Blow { side: 1.0, turns: false, back: v(0.9, -0.3, 0.3), blow: v(-0.75, 0.55, 0.0), thrust: 0.24, swing: 0.12 }), |s| {
                s.plain().rod(Vec3::ZERO, v(0.05, -0.2, -0.12), 0.04, 0.035, BONE).rod(v(0.05, -0.2, -0.12), v(-0.02, -0.12, -0.34), 0.035, 0.03, BONE);
                s.of(Surface::Planks).rod(v(-0.02, -0.55, 0.05), v(-0.02, 0.72, -0.5), 0.025, 0.022, COFFIN);
                s.of(Surface::Grime).plate(&[v(-0.02, 0.44, -0.4), v(0.02, 0.54, -0.76), v(0.0, 0.76, -0.72), v(-0.02, 0.7, -0.47)], v(0.34, 0.33, 0.33)).rod(v(-0.02, 0.7, -0.49), v(-0.02, 1.02, -0.63), 0.03, 0.002, v(0.34, 0.33, 0.33)).rod(v(-0.02, 0.55, -0.4), v(-0.02, 0.5, -0.2), 0.03, 0.005, BLACK);
            });
            r.part(v(-0.3, 0.74, -0.16), Still, |s| { s.of(Surface::Planks).block_at(Transform::from_rotation(Quat::from_rotation_y(0.35)), v(0.34, 0.5, 0.05), COFFIN).of(Surface::Grime).ring(v(0.0, 0.0, -0.03), Vec3::Z, 0.09, 0.03, BLACK); });
            r.team(v(-0.3, 0.74, -0.16), Still, |s| { s.block_at(Transform::from_rotation(Quat::from_rotation_y(0.35)) * Transform::from_xyz(0.0, 0.0, -0.03), v(0.07, 0.46, 0.02), Vec3::ONE).block_at(Transform::from_rotation(Quat::from_rotation_y(0.35)) * Transform::from_xyz(0.0, 0.08, -0.03), v(0.3, 0.07, 0.02), Vec3::ONE); });
            r.team(v(0.0, 0.98, 0.17), Tail(0.7, 0.05), |s| { s.of(Surface::Fabric).plate(&[v(-0.15, 0.0, 0.0), v(0.15, 0.0, 0.0), v(0.17, -0.5, 0.14), v(0.05, -0.42, 0.13), v(-0.04, -0.56, 0.15), v(-0.17, -0.45, 0.13)], Vec3::ONE); });
        }
        Kind::Linesman => {
            r.legs(0.13, 0.54, 0.05, (RAG, BONE)).body(|s| {
                s.of(Surface::Fabric).rod(v(0.0, 0.52, 0.0), v(0.0, 0.98, 0.0), 0.2, 0.17, RAG).both(|s| { s.ball(v(0.2, 0.96, 0.0), v(0.1, 0.07, 0.11), TARNISH); });
                rags(s, 0.6, 0.26, (0.18, 0.26), 7, RAG);
                // Crossed belts, and the powder on them.
                s.of(Surface::Grime).both(|s| { s.block_at(Transform::from_xyz(0.0, 0.78, -0.18).with_rotation(Quat::from_rotation_z(0.6)), v(0.045, 0.44, 0.02), BONE); }).ball(v(0.17, 0.56, 0.1), v(0.08, 0.1, 0.09), COFFIN);
            });
            r.hinge(v(0.0, 1.02, 0.0), Look(0.8), |s| {
                skull(s, v(0.0, 1.13, -0.02), 0.12);
                s.of(Surface::Grime).rod(v(0.0, 1.2, 0.0), v(0.0, 1.52, 0.03), 0.13, 0.14, BLACK).block(v(0.0, 1.2, -0.14), v(0.22, 0.02, 0.12), BLACK).ball(v(0.0, 1.34, -0.13), v(0.05, 0.06, 0.02), TARNISH);
            });
            r.part(v(0.16, 0.92, -0.08), Gun(0.34, 0.0), |s| {
                s.plain().rod(v(0.05, 0.02, 0.06), v(0.1, -0.12, -0.12), 0.035, 0.03, BONE).rod(v(0.1, -0.12, -0.12), v(0.0, 0.0, -0.2), 0.03, 0.025, BONE).rod(v(-0.36, 0.02, 0.06), v(-0.2, -0.1, -0.24), 0.035, 0.03, BONE).rod(v(-0.2, -0.1, -0.24), v(0.0, 0.0, -0.46), 0.03, 0.025, BONE);
                s.of(Surface::Planks).block(v(0.0, -0.02, 0.0), v(0.06, 0.1, 0.4), COFFIN).rod(v(0.0, 0.0, -0.1), v(0.0, 0.0, -0.72), 0.035, 0.03, COFFIN).of(Surface::Grime).rod(v(0.0, 0.035, -0.12), v(0.0, 0.035, -1.08), 0.025, 0.025, BLACK).rod(v(0.03, 0.0, -1.0), v(0.03, 0.01, -1.34), 0.014, 0.001, v(0.4, 0.4, 0.42));
                s.glow(2.4).ball(v(0.035, 0.05, -0.1), Vec3::splat(0.022), COAL);
            });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).both(|s| { s.block(v(0.075, 0.72, -0.17), v(0.08, 0.34, 0.03), Vec3::ONE).plate(&[v(0.03, 0.6, 0.17), v(0.17, 0.6, 0.15), v(0.13, 0.16, 0.3)], Vec3::ONE); }).rod(v(0.0, 1.52, 0.03), v(0.05, 1.68, 0.0), 0.05, 0.02, Vec3::ONE); });
        }
        Kind::Hound => {
            r.quad(0.12, 0.26, 0.46, 0.045, 0.3, (BLACK, BONE)).body(|s| {
                s.plain().rod(v(0.0, 0.5, 0.3), v(0.0, 0.6, -0.28), 0.045, 0.05, BONE);
                for i in 0..5 {
                    s.ring(v(0.0, 0.49, -0.24 + i as f32 * 0.09), v(0.0, 0.1, 1.0), 0.15 - i as f32 * 0.014, 0.018, BONE);
                }
                s.glow(2.6).ball(v(0.0, 0.48, -0.08), v(0.09, 0.09, 0.2), COAL).plain().ball(v(0.0, 0.5, 0.28), v(0.12, 0.12, 0.13), BLACK).ball(v(0.0, 0.56, -0.28), v(0.14, 0.16, 0.13), BLACK);
                for i in 0..5 {
                    s.of(Surface::Grime).rod(v(0.0, 0.62, -0.26 + i as f32 * 0.12), v(0.0, 0.75 - i as f32 * 0.02, -0.18 + i as f32 * 0.12), 0.025, 0.002, BLACK);
                }
            });
            r.part(v(0.0, 0.66, -0.36), Arm(Blow { side: 0.0, turns: false, back: v(0.5, 0.0, 0.0), blow: v(-0.35, 0.0, 0.0), thrust: 0.24, swing: 0.1 }), |s| {
                s.plain().ball(v(0.0, 0.05, -0.04), v(0.1, 0.1, 0.12), BLACK).rod(v(0.0, 0.04, -0.08), v(0.0, 0.0, -0.32), 0.075, 0.04, BONE).rod(v(0.0, -0.05, -0.04), v(0.0, -0.09, -0.27), 0.045, 0.03, BONE).both(|s| { s.rod(v(0.06, 0.12, 0.02), v(0.1, 0.26, 0.08), 0.035, 0.004, BLACK); });
                s.glow(3.2).both(|s| { s.ball(v(0.055, 0.075, -0.14), Vec3::splat(0.022), CANDLE); }).ball(v(0.0, -0.03, -0.2), v(0.035, 0.02, 0.07), COAL);
            });
            r.part(v(0.0, 0.7, -0.1), Flame(0.4), |s| fire(s, v(0.0, 0.08, 0.0), 0.08));
            r.part(v(0.0, 0.66, 0.16), Flame(0.5), |s| fire(s, v(0.0, 0.06, 0.0), 0.06));
            r.part(v(0.0, 0.56, 0.38), Tail(0.9, 0.09), |s| { s.plain().rod(Vec3::ZERO, v(0.0, 0.12, 0.3), 0.03, 0.012, BONE); fire(s, v(0.0, 0.15, 0.34), 0.05); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.62, -0.32), v(0.0, 0.6, 1.0), 0.13, 0.035, Vec3::ONE); });
        }
        Kind::Lampbearer => {
            r.body(|s| {
                rags(s, 1.02, 0.04, (0.15, 0.36), 13, RAG);
                rags(s, 0.98, 0.3, (0.13, 0.28), 9, RAG * 1.5);
                s.of(Surface::Fabric).ball(v(0.0, 1.0, 0.0), v(0.2, 0.12, 0.16), RAG);
            });
            r.hinge(v(0.0, 1.06, 0.0), Look(0.6), |s| {
                // A veil; behind it only a glow.
                s.of(Surface::Fabric).ball(v(0.0, 1.2, 0.02), v(0.15, 0.18, 0.16), BONE * 0.8).plate(&[v(-0.13, 1.28, 0.08), v(0.13, 1.28, 0.08), v(0.2, 0.86, 0.22), v(-0.2, 0.86, 0.22)], BONE * 0.7);
                s.glow(1.8).ball(v(0.0, 1.17, -0.1), v(0.08, 0.1, 0.06), CANDLE);
            });
            r.part(v(0.24, 0.98, -0.1), Still, |s| {
                s.plain().rod(v(-0.06, 0.02, 0.06), v(0.04, 0.02, -0.16), 0.03, 0.025, BONE).of(Surface::Planks).rod(v(0.04, -0.9, -0.12), v(0.04, 0.72, -0.2), 0.025, 0.022, COFFIN).of(Surface::Grime).rod(v(0.04, 0.7, -0.2), v(0.04, 0.74, -0.46), 0.018, 0.018, BLACK);
            });
            r.part(v(0.28, 1.72, -0.54), Hang(1.0), |s| { lantern(s, 0.13); s.glow(1.2).ball(v(0.0, -0.3, 0.0), Vec3::splat(0.13), CANDLE); });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).ring(v(0.0, 1.03, 0.0), Vec3::Y, 0.16, 0.055, Vec3::ONE).plate(&[v(-0.07, 1.0, -0.17), v(0.07, 1.0, -0.17), v(0.1, 0.36, -0.34), v(0.0, 0.28, -0.36), v(-0.1, 0.36, -0.34)], Vec3::ONE); });
        }
        Kind::Bellringer => {
            r.legs(0.16, 0.4, 0.06, (RAG, BONE)).body(|s| {
                rags(s, 0.86, 0.18, (0.24, 0.34), 10, RAG);
                s.of(Surface::Fabric).ball(v(0.0, 0.88, 0.1), v(0.32, 0.24, 0.28), RAG);
                // The yoke across his back.
                s.of(Surface::Planks).rod(v(0.0, 0.9, 0.24), v(0.0, 1.76, 0.3), 0.045, 0.04, COFFIN).rod(v(-0.32, 1.72, 0.3), v(0.32, 1.72, 0.3), 0.04, 0.04, COFFIN).rod(v(0.2, 1.72, 0.3), v(0.0, 1.45, 0.28), 0.025, 0.025, COFFIN);
            });
            r.part(v(0.0, 1.7, 0.12), Hang(1.7), |s| bell(s, 0.26));
            r.hinge(v(0.0, 0.98, -0.12), Look(0.6), |s| { s.of(Surface::Fabric).ball(v(0.0, 1.03, -0.12), v(0.17, 0.19, 0.18), RAG * 0.8); skull(s, v(0.0, 1.0, -0.21), 0.11); });
            r.pair(v(0.3, 0.86, -0.04), both(v(-1.1, 0.0, 0.2), v(0.5, 0.0, 0.0), 0.05), |s| { s.of(Surface::Fabric).rod(Vec3::ZERO, v(0.06, -0.2, -0.12), 0.08, 0.06, RAG).plain().rod(v(0.06, -0.2, -0.12), v(-0.04, -0.3, -0.32), 0.03, 0.028, BONE); });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).both(|s| { s.plate(&[v(0.1, 0.98, -0.14), v(0.24, 0.96, -0.08), v(0.22, 0.42, -0.26), v(0.11, 0.38, -0.3)], Vec3::ONE); }); });
            r.team(v(0.0, 1.7, 0.12), Hang(1.7), |s| { s.ring(v(0.0, -0.31, 0.0), Vec3::Y, 0.17, 0.025, Vec3::ONE); });
        }
        Kind::Revenant => {
            r.quad(0.17, 0.42, 0.76, 0.06, 0.46, (BLACK, BONE)).body(|s| {
                s.plain().ball(v(0.0, 0.86, -0.3), v(0.21, 0.25, 0.26), BLACK).ball(v(0.0, 0.86, 0.36), v(0.22, 0.23, 0.26), BLACK).rod(v(0.0, 0.94, -0.4), v(0.0, 0.94, 0.4), 0.06, 0.06, BONE);
                for i in 0..5 {
                    s.ring(v(0.0, 0.84, -0.18 + i as f32 * 0.1), v(0.0, 0.05, 1.0), 0.2, 0.022, BONE);
                }
                s.glow(2.4).ball(v(0.0, 0.84, 0.0), v(0.12, 0.13, 0.24), COAL);
                // The rider: a cuirass on a saddle.
                s.of(Surface::Grime).both(|s| { s.rod(v(0.2, 1.05, 0.05), v(0.28, 0.7, -0.08), 0.07, 0.05, BLACK).block(v(0.28, 0.64, -0.12), v(0.08, 0.08, 0.2), BLACK); }).rod(v(0.0, 1.05, 0.08), v(0.0, 1.5, 0.05), 0.15, 0.23, BLACK).of(Surface::Corroded).both(|s| { s.ball(v(0.25, 1.5, 0.05), v(0.13, 0.1, 0.14), RUST); });
            });
            r.hinge(v(0.0, 0.98, -0.46), Arm(Blow { side: 0.0, turns: false, back: v(0.18, 0.0, 0.0), blow: v(-0.12, 0.0, 0.0), thrust: 0.05, swing: 0.12 }), |s| {
                s.plain().rod(v(0.0, 0.94, -0.42), v(0.0, 1.3, -0.72), 0.13, 0.08, BLACK).rod(v(0.0, 1.3, -0.7), v(0.0, 1.14, -1.02), 0.085, 0.05, BONE).both(|s| { s.rod(v(0.04, 1.36, -0.68), v(0.07, 1.48, -0.66), 0.025, 0.004, BLACK); });
                s.glow(3.0).both(|s| { s.ball(v(0.065, 1.27, -0.82), Vec3::splat(0.022), COAL); });
                for i in 0..5 { fire(s, v(0.0, 1.08 + i as f32 * 0.08, -0.4 - i as f32 * 0.06), 0.045); }
            });
            r.hinge(v(0.0, 1.6, 0.02), Look(0.7), |s| {
                s.of(Surface::Grime).ball(v(0.0, 1.7, 0.0), v(0.12, 0.14, 0.13), BLACK).glow(3.0).block(v(0.0, 1.71, -0.12), v(0.15, 0.03, 0.03), COAL).of(Surface::Grime).both(|s| { s.rod(v(0.09, 1.78, 0.02), v(0.2, 1.95, 0.1), 0.03, 0.003, BONE); });
            });
            r.part(v(0.28, 1.42, 0.0), Arm(Blow { side: 1.0, turns: false, back: v(1.5, 0.0, 0.4), blow: v(-0.9, 0.7, 0.0), thrust: 0.2, swing: 0.1 }), |s| {
                s.of(Surface::Grime).rod(Vec3::ZERO, v(0.1, -0.2, -0.16), 0.06, 0.05, BLACK).ball(v(0.1, -0.2, -0.18), Vec3::splat(0.06), BLACK).ring(v(0.1, -0.18, -0.24), v(0.0, 0.5, 1.0), 0.07, 0.015, TARNISH);
                s.glow(1.5).plate(&[v(0.1, -0.2, -0.24), v(0.1, -0.1, -0.24), v(0.12, 0.16, -0.95), v(0.12, 0.06, -0.9)], PALE);
            });
            r.team(v(0.0, 1.5, 0.22), Tail(0.9, 0.09), |s| { s.of(Surface::Fabric).plate(&[v(-0.2, 0.0, 0.0), v(0.2, 0.0, 0.0), v(0.28, -0.55, 0.5), v(0.1, -0.5, 0.46), v(-0.04, -0.68, 0.6), v(-0.26, -0.52, 0.48)], Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).both(|s| { s.plate(&[v(0.215, 1.0, -0.2), v(0.225, 1.0, 0.26), v(0.24, 0.62, 0.3), v(0.23, 0.72, 0.04), v(0.24, 0.6, -0.2)], Vec3::ONE); }); });
            r.part(v(0.0, 0.92, 0.6), Tail(1.1, 0.12), |s| { fire(s, v(0.0, 0.0, 0.08), 0.07); fire(s, v(0.0, -0.1, 0.2), 0.055); });
        }
        Kind::Gallows => {
            r.stilts(Stilts { angle: 0.7, hip: (0.4, 1.2), knee: (0.86, 1.45), foot: 0.98, thick: 0.1, tip: 0.8, step: 0.36, paint: (COFFIN, BLACK) });
            r.body(|s| {
                s.of(Surface::Planks).block(v(0.0, 1.28, 0.05), v(0.9, 0.14, 1.1), COFFIN).block(v(0.0, 1.4, 0.3), v(0.7, 0.14, 0.5), COFFIN * 1.3);
                for i in 0..4 {
                    s.of(Surface::Grime).block(v(0.0, 1.36, -0.42 + i as f32 * 0.3), v(0.94, 0.03, 0.04), BLACK);
                }
                s.of(Surface::Grime).ring(v(0.0, 1.55, 0.42), Vec3::X, 0.18, 0.07, RUST).rod(v(-0.28, 1.55, 0.42), v(0.28, 1.55, 0.42), 0.05, 0.05, BLACK);
                for (x, z) in [(0.42, -0.45), (-0.42, -0.45), (0.42, 0.55)] {
                    s.plain().rod(v(x, 1.35, z), v(x, 1.48, z), 0.035, 0.03, BONE).glow(3.0).ball(v(x, 1.53, z), v(0.03, 0.05, 0.03), CANDLE);
                }
            });
            r.part(v(0.0, 1.34, 0.2), Turret, |s| {
                s.of(Surface::Planks).rod(Vec3::ZERO, v(0.0, 1.35, 0.02), 0.1, 0.08, COFFIN).rod(v(0.0, 1.3, 0.12), v(0.0, 1.34, -1.05), 0.075, 0.06, COFFIN).rod(v(0.0, 0.85, 0.0), v(0.0, 1.32, -0.5), 0.05, 0.05, COFFIN);
                s.of(Surface::Grime).rod(v(0.0, 1.36, -1.0), v(0.0, 1.36, 0.1), 0.014, 0.014, BLACK).rod(v(-0.05, 1.33, -0.98), v(0.05, 1.33, -0.98), 0.08, 0.08, RUST);
            });
            r.part(v(0.0, 2.62, -0.76), Gun(-0.5, 0.0), |s| {
                for i in 0..5 {
                    s.of(Surface::Grime).ring(v(0.0, -0.09 - i as f32 * 0.12, 0.0), if i % 2 == 0 { Vec3::X } else { Vec3::Z }, 0.045, 0.016, BLACK);
                }
                s.of(Surface::Grime).rod(v(0.0, -0.66, 0.0), v(0.0, -0.84, 0.0), 0.04, 0.04, BLACK).rod(v(0.0, -0.84, 0.0), v(0.0, -0.98, -0.1), 0.045, 0.04, BLACK).rod(v(0.0, -0.98, -0.1), v(0.0, -0.94, -0.26), 0.04, 0.03, BLACK).rod(v(0.0, -0.94, -0.26), v(0.0, -0.78, -0.3), 0.03, 0.002, v(0.4, 0.38, 0.36));
                s.glow(2.0).ball(v(0.0, -0.96, -0.16), v(0.03, 0.03, 0.08), COAL);
            });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).both(|s| { s.plate(&[v(0.46, 1.26, -0.4), v(0.46, 1.26, 0.45), v(0.5, 0.86, 0.35), v(0.49, 0.98, 0.05), v(0.5, 0.82, -0.3)], Vec3::ONE); }); });
        }
        Kind::Pyre => {
            r.pair(v(0.56, 0.34, 0.12), |_| Spin(0.0), |s| wheel(s, 0.34));
            r.body(|s| {
                s.of(Surface::Planks).block(v(0.0, 0.5, 0.1), v(0.86, 0.12, 1.2), COFFIN).both(|s| { s.rod(v(0.3, 0.5, 0.6), v(0.16, 0.3, 1.2), 0.05, 0.04, COFFIN).rod(v(0.36, 0.55, 0.2), v(0.3, 1.15, 0.05), 0.06, 0.05, COFFIN).rod(v(0.36, 0.55, -0.35), v(0.3, 1.15, 0.0), 0.05, 0.05, COFFIN); });
                s.of(Surface::Grime).rod(v(-0.38, 1.15, 0.02), v(0.38, 1.15, 0.02), 0.05, 0.05, BLACK);
                // The brazier it is fed from.
                s.of(Surface::Grime).rod(v(0.0, 0.56, -0.42), v(0.0, 0.82, -0.42), 0.13, 0.27, BLACK).glow(2.2).ball(v(0.0, 0.82, -0.42), v(0.23, 0.07, 0.23), COAL);
            });
            r.part(v(0.0, 0.88, -0.42), Flame(0.4), |s| { fire(s, v(0.0, 0.1, 0.0), 0.13); fire(s, v(0.12, 0.05, 0.05), 0.07); fire(s, v(-0.1, 0.05, 0.08), 0.08); });
            r.part(v(0.0, 1.15, 0.02), Arm(Blow { side: 0.0, turns: false, back: v(0.75, 0.0, 0.0), blow: v(-1.05, 0.0, 0.0), thrust: 0.0, swing: 0.0 }), |s| {
                s.of(Surface::Planks).rod(v(0.0, -0.2, -0.4), v(0.0, 0.5, 0.95), 0.06, 0.045, COFFIN).of(Surface::Stone).block(v(0.0, -0.28, -0.46), v(0.32, 0.3, 0.26), TOMB);
                s.of(Surface::Grime).rod(v(0.0, 0.48, 0.95), v(0.0, 0.62, 0.92), 0.08, 0.17, BLACK); fire(s, v(0.0, 0.68, 0.9), 0.11);
            });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.block(v(0.44, 0.5, 0.1), v(0.03, 0.14, 1.0), Vec3::ONE); }).of(Surface::Fabric).plate(&[v(-0.3, 0.56, 0.7), v(0.3, 0.56, 0.7), v(0.24, 0.16, 0.8), v(0.0, 0.24, 0.79), v(-0.26, 0.12, 0.8)], Vec3::ONE); });
        }
        Kind::Catafalque => {
            for z in [-0.75, 0.0, 0.75f32] {
                r.pair(v(0.78, 0.38, z), |_| Spin(0.0), |s| wheel(s, 0.37));
            }
            r.body(|s| {
                s.of(Surface::Planks).block(v(0.0, 0.62, 0.0), v(1.3, 0.22, 2.3), COFFIN).block(v(0.0, 0.98, 0.3), v(1.06, 0.5, 1.5), COFFIN).of(Surface::Grime).block(v(0.0, 0.76, 0.0), v(1.36, 0.06, 2.36), TARNISH).block(v(0.0, 1.25, 0.3), v(1.12, 0.05, 1.56), TARNISH);
                for (x, z) in [(1.0, -0.4), (1.0, 1.0), (-1.0, -0.4), (-1.0, 1.0f32)] {
                    s.of(Surface::Grime).rod(v(x * 0.5, 1.25, z), v(x * 0.5, 1.8, z), 0.045, 0.04, BLACK).glow(3.0).ball(v(x * 0.5, 2.2, z), v(0.05, 0.08, 0.05), CANDLE).of(Surface::Grime).rod(v(x * 0.5, 1.95, z), v(x * 0.5, 2.14, z), 0.03, 0.06, TARNISH);
                }
                // The windows glow; somebody sits in there.
                s.glow(1.7).both(|s| { for i in 0..3 { s.block(v(0.535, 1.0, -0.12 + i as f32 * 0.42), v(0.02, 0.28, 0.2), COAL); } });
                roof(s, v(0.0, 1.8, 0.3), 0.7, 0.86, 0.36, BLACK);
                s.plain(); skull(s, v(0.0, 0.62, -1.24), 0.17);
            });
            r.part(v(0.0, 1.02, -0.72), Gun(0.4, 0.0), |s| { s.of(Surface::Grime).rod(v(0.0, 0.0, 0.3), v(0.0, 0.06, -0.62), 0.17, 0.13, TARNISH).rod(v(0.0, 0.06, -0.56), v(0.0, 0.065, -0.7), 0.17, 0.17, BLACK).ring(v(0.0, 0.03, -0.1), Vec3::Z, 0.16, 0.025, BLACK).glow(1.6).ball(v(0.0, 0.065, -0.7), v(0.09, 0.09, 0.02), COAL); });
            r.pair(v(0.62, 1.55, -0.5), |_| Hang(1.0), |s| lantern(s, 0.09));
            r.team(Vec3::ZERO, Still, |s| {
                s.of(Surface::Fabric).both(|s| { s.plate(&[v(0.56, 1.76, -0.4), v(0.56, 1.76, 1.0), v(0.6, 1.5, 0.95), v(0.58, 1.6, 0.66), v(0.6, 1.46, 0.32), v(0.58, 1.6, 0.0), v(0.6, 1.5, -0.36)], Vec3::ONE).block(v(0.66, 0.62, 0.0), v(0.03, 0.12, 2.2), Vec3::ONE); });
            });
        }
        Kind::King => {
            r.legs(0.3, 1.0, 0.13, (BLACK, BONE)).body(|s| {
                s.of(Surface::Grime).rod(v(0.0, 1.0, 0.0), v(0.0, 1.35, 0.0), 0.26, 0.22, BLACK).rod(v(0.0, 1.35, 0.0), v(0.0, 1.88, 0.0), 0.24, 0.42, BLACK);
                ribs(s, v(0.0, 1.36, -0.12), 0.32, 5);
                s.glow(2.6).ball(v(0.0, 1.56, -0.16), v(0.15, 0.2, 0.12), COAL);
                s.of(Surface::Corroded).both(|s| { s.ball(v(0.5, 1.88, 0.0), v(0.28, 0.2, 0.28), RUST).rod(v(0.5, 2.0, 0.0), v(0.66, 2.3, 0.06), 0.06, 0.004, BONE).rod(v(0.6, 1.94, -0.1), v(0.86, 2.12, -0.1), 0.05, 0.004, BONE); });
                rags(s, 1.12, 0.3, (0.32, 0.5), 11, RAG);
                s.of(Surface::Fabric).ball(v(0.0, 1.98, 0.1), v(0.4, 0.14, 0.26), BONE * 0.9);
            });
            r.hinge(v(0.0, 2.06, 0.0), Look(0.7), |s| {
                skull(s, v(0.0, 2.24, -0.04), 0.21);
                s.of(Surface::Grime).ring(v(0.0, 2.4, 0.0), Vec3::Y, 0.2, 0.035, TARNISH);
                for (_, w) in around(7) { s.of(Surface::Grime).rod(w * 0.2 + v(0.0, 2.4, 0.0), w * 0.24 + v(0.0, 2.66, 0.0), 0.04, 0.004, TARNISH).glow(2.8).ball(w * 0.225 + v(0.0, 2.47, 0.0), Vec3::splat(0.022), COAL); }
                // (A beard of smoke-blackened rope.)
                s.of(Surface::Fabric).plate(&[v(-0.12, 2.06, -0.2), v(0.12, 2.06, -0.2), v(0.05, 1.66, -0.36), v(-0.04, 1.6, -0.36)], v(0.3, 0.29, 0.27));
            });
            r.part(v(0.6, 1.8, -0.04), Arm(Blow { side: 1.0, turns: false, back: v(1.3, -0.7, 0.5), blow: v(-0.6, 1.5, -0.1), thrust: 0.35, swing: 0.16 }), |s| {
                s.of(Surface::Grime).rod(Vec3::ZERO, v(0.14, -0.44, -0.14), 0.11, 0.09, BLACK).rod(v(0.14, -0.44, -0.14), v(0.04, -0.52, -0.52), 0.09, 0.08, BLACK).ball(v(0.04, -0.52, -0.56), Vec3::splat(0.11), BLACK);
                s.rod(v(0.04, -0.78, -0.5), v(0.04, -0.3, -0.62), 0.035, 0.035, COFFIN).block_at(Transform::from_xyz(0.04, -0.28, -0.63).with_rotation(Quat::from_rotation_x(-0.25)), v(0.46, 0.06, 0.08), TARNISH);
                s.of(Surface::Grime).plate(&[v(-0.04, -0.26, -0.62), v(0.12, -0.26, -0.62), v(0.12, 1.2, -1.02), v(0.04, 1.42, -1.08), v(-0.04, 1.2, -1.02)], v(0.32, 0.32, 0.34)).glow(2.6).block_at(Transform::from_xyz(0.04, 0.46, -0.83).with_rotation(Quat::from_rotation_x(-0.268)), v(0.04, 1.3, 0.035), COAL);
            });
            r.part(v(-0.58, 1.8, -0.02), Arm(Blow { side: -1.0, turns: false, back: v(-0.3, 0.0, 0.0), blow: v(0.4, 0.0, 0.0), thrust: 0.0, swing: 0.3 }), |s| { s.of(Surface::Grime).rod(Vec3::ZERO, v(-0.14, -0.44, 0.02), 0.11, 0.09, BLACK).rod(v(-0.14, -0.44, 0.02), v(-0.1, -0.84, -0.18), 0.08, 0.07, BLACK); for i in 0..4 { s.plain().rod(v(-0.17 + i as f32 * 0.045, -0.86, -0.2), v(-0.17 + i as f32 * 0.045, -1.04, -0.3), 0.022, 0.004, BONE); } });
            r.team(v(0.0, 1.94, 0.26), Tail(0.9, 0.07), |s| { s.of(Surface::Fabric).plate(&[v(-0.42, 0.0, 0.0), v(0.42, 0.0, 0.0), v(0.66, -1.5, 0.62), v(0.4, -1.4, 0.56), v(0.18, -1.66, 0.68), v(-0.06, -1.42, 0.58), v(-0.3, -1.68, 0.68), v(-0.62, -1.46, 0.6)], Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).plate(&[v(-0.13, 1.2, -0.28), v(0.13, 1.2, -0.28), v(0.17, 0.5, -0.5), v(0.0, 0.4, -0.53), v(-0.17, 0.5, -0.5)], Vec3::ONE); });
        }
        Kind::Moth => {
            r.body(|s| {
                s.of(Surface::Fabric).ball(v(0.0, 0.0, -0.12), v(0.16, 0.15, 0.2), BONE * 0.9).glow(2.6).ball(v(0.0, -0.05, 0.22), v(0.14, 0.13, 0.3), CANDLE).of(Surface::Grime);
                for i in 0..4 { s.ring(v(0.0, -0.05, 0.05 + i as f32 * 0.11), Vec3::Z, 0.15 - i as f32 * 0.02, 0.014, BLACK); }
                s.plain().ball(v(0.0, 0.05, -0.34), v(0.1, 0.1, 0.1), BLACK).both(|s| { s.rod(v(0.04, 0.12, -0.4), v(0.18, 0.3, -0.62), 0.014, 0.01, BONE).rod(v(0.18, 0.3, -0.62), v(0.3, 0.3, -0.68), 0.02, 0.003, BONE).rod(v(0.1, -0.1, -0.1), v(0.2, -0.3, -0.18), 0.014, 0.005, BLACK).rod(v(0.1, -0.1, 0.0), v(0.18, -0.3, 0.04), 0.014, 0.005, BLACK); });
                s.glow(3.0).both(|s| { s.ball(v(0.06, 0.07, -0.42), Vec3::splat(0.03), COAL); });
            });
            for side in [1.0, -1.0f32] {
                r.part(v(0.1 * side, 0.08, -0.1), Flap(side, 11.0), move |s| {
                    s.of(Surface::Fabric).plate(&[v(0.0, 0.0, -0.12), v(0.72 * side, 0.12, -0.52), v(0.9 * side, 0.12, -0.3), v(0.7 * side, 0.04, 0.12), v(0.0, 0.0, 0.14)], v(0.42, 0.33, 0.22)).plate(&[v(0.0, -0.01, 0.1), v(0.6 * side, 0.02, 0.16), v(0.56 * side, 0.0, 0.5), v(0.26 * side, -0.03, 0.62)], v(0.3, 0.2, 0.14));
                    s.glow(1.7).ball(v(0.56 * side, 0.11, -0.22), v(0.1, 0.02, 0.1), COAL).plain().ball(v(0.56 * side, 0.115, -0.22), v(0.045, 0.02, 0.045), BLACK);
                });
                r.team(v(0.1 * side, 0.08, -0.1), Flap(side, 11.0), move |s| { s.of(Surface::Fabric).plate(&[v(0.7 * side, 0.125, -0.5), v(0.91 * side, 0.125, -0.3), v(0.78 * side, 0.08, -0.04), v(0.7 * side, 0.1, -0.2)], Vec3::ONE).plate(&[v(0.44 * side, 0.02, 0.36), v(0.57 * side, 0.01, 0.42), v(0.28 * side, -0.02, 0.62)], Vec3::ONE); });
            }
        }
        Kind::Censer => {
            r.body(|s| {
                // Three skulls carry the chain.
                for (i, (a, w)) in around(3).enumerate() {
                    let _ = a;
                    s.at = Transform::from_translation(w * 0.5 + v(0.0, 0.42 + i as f32 * 0.03, 0.0)).with_rotation(Quat::from_rotation_y((-w.x).atan2(-w.z)));
                    skull(s, Vec3::ZERO, 0.17);
                    s.both(|s| { s.of(Surface::Fabric).plate(&[v(0.12, 0.05, 0.08), v(0.62, 0.3, 0.12), v(0.55, 0.12, 0.34), v(0.4, 0.02, 0.24), v(0.12, -0.05, 0.16)], RAG); });
                    s.at = Transform::IDENTITY;
                    s.of(Surface::Grime).rod(w * 0.48 + v(0.0, 0.26, 0.0), w * 0.16 + v(0.0, 0.06, 0.0), 0.022, 0.022, BLACK);
                }
            });
            r.part(v(0.0, 0.2, 0.0), Hang(1.5), |s| {
                s.of(Surface::Grime).rod(v(0.0, -0.05, 0.0), v(0.0, -0.22, 0.0), 0.06, 0.24, TARNISH).ring(v(0.0, -0.24, 0.0), Vec3::Y, 0.28, 0.035, BLACK).rod(v(0.0, -0.56, 0.0), v(0.0, -0.68, 0.0), 0.24, 0.07, TARNISH).ring(v(0.0, -0.56, 0.0), Vec3::Y, 0.26, 0.03, BLACK);
                for (_, w) in around(8) { s.of(Surface::Grime).rod(w * 0.28 + v(0.0, -0.24, 0.0), w * 0.26 + v(0.0, -0.56, 0.0), 0.022, 0.022, BLACK); }
                s.glow(2.6).ball(v(0.0, -0.4, 0.0), v(0.2, 0.18, 0.2), COAL);
                for (_, w) in around(4) { s.of(Surface::Grime).rod(w * 0.3 + v(0.0, -0.26, 0.0), w * 0.44 + v(0.0, -0.12, 0.0), 0.025, 0.003, TARNISH); }
            });
            r.team(v(0.0, 0.2, 0.0), Hang(1.5), |s| { s.ring(v(0.0, -0.18, 0.0), Vec3::Y, 0.22, 0.04, Vec3::ONE).of(Surface::Fabric); for (_, w) in around(3) { let side = v(w.z, 0.0, -w.x) * 0.06; s.plate(&[w * 0.25 + side + v(0.0, -0.6, 0.0), w * 0.25 - side + v(0.0, -0.6, 0.0), w * 0.3 + v(0.0, -1.0, 0.0)], Vec3::ONE); } });
        }
        Kind::Echo => {
            r.part(v(0.0, 0.16, 0.0), Float(0.05), |s| {
                rags(s, 0.7, -0.04, (0.14, 0.2), 8, BONE);
                s.plain().ball(v(0.0, 0.66, 0.0), v(0.2, 0.12, 0.13), BONE); skull(s, v(0.0, 0.88, -0.03), 0.12);
            });
            r.pair(v(0.18, 0.82, -0.02), by_turns(v(1.2, 0.0, 0.0), v(-0.4, 0.4, 0.0), 0.24, 0.3), |s| { s.plain().rod(Vec3::ZERO, v(0.03, -0.12, -0.2), 0.03, 0.025, BONE).rod(v(0.03, -0.12, -0.2), v(0.0, -0.04, -0.42), 0.025, 0.02, BONE); });
            r.team(v(0.0, 0.16, 0.0), Float(0.05), |s| { s.ring(v(0.0, 0.7, 0.0), Vec3::Y, 0.14, 0.03, Vec3::ONE); });
        }
        Kind::Belfry => {
            r.body(|s| {
                slab(s, 2.4);
                s.of(Surface::Stone).block(v(0.0, 1.1, 0.5), v(2.5, 1.5, 2.6), TOMB).both(|s| {
                    s.block(v(1.4, 0.75, 0.3), v(0.6, 0.9, 1.9), TOMB * 0.9).plate(&[v(1.7, 1.2, -0.65), v(1.7, 1.2, 1.25), v(1.2, 1.75, 1.25), v(1.2, 1.75, -0.65)], BLACK);
                    for i in 0..3 { s.rod(v(1.85, 0.3, -0.6 + i as f32 * 0.9), v(1.62, 1.35, -0.6 + i as f32 * 0.9), 0.17, 0.09, TOMB); }
                    s.glow(1.6).block(v(0.7, 1.15, -0.82), v(0.24, 0.6, 0.03), COAL).gem(v(0.7, 1.45, -0.82), v(0.12, 0.2, 0.02), COAL).of(Surface::Stone);
                });
                roof(s, v(0.0, 1.85, 0.6), 1.45, 1.4, 0.95, BLACK);
                // The tower, open at the top.
                s.of(Surface::Stone).block(v(0.0, 1.5, -0.95), v(1.2, 2.8, 1.1), TOMB).block(v(0.0, 2.95, -0.95), v(1.36, 0.14, 1.26), TOMB * 0.8);
                for (x, z) in [(0.52, -1.42), (-0.52, -1.42), (0.52, -0.48), (-0.52, -0.48)] { s.rod(v(x, 3.0, z), v(x, 4.0, z), 0.09, 0.08, TOMB); }
                s.of(Surface::Stone).block(v(0.0, 4.05, -0.95), v(1.36, 0.12, 1.26), TOMB * 0.8).of(Surface::Tiles).rod(v(0.0, 4.1, -0.95), v(0.0, 5.3, -0.95), 0.82, 0.03, BLACK).of(Surface::Grime).rod(v(0.0, 5.25, -0.95), v(0.0, 5.65, -0.95), 0.03, 0.015, TARNISH);
                arch(s, v(0.0, 0.36, -1.53), 0.6, 0.8);
                s.glow(1.4).ring(v(0.0, 2.3, -1.52), Vec3::Z, 0.26, 0.05, COAL);
                for (x, z, t) in [(1.9, -1.6, 0.2), (-1.75, -1.85, -0.15), (-2.0, 1.7, 0.1), (1.7, 1.9, -0.2)] { s.of(Surface::Stone).block_at(Transform::from_xyz(x, 0.5, z).with_rotation(Quat::from_rotation_z(t)), v(0.3, 0.55, 0.12), TOMB * 1.15); }
            });
            r.part(v(0.0, 3.95, -0.95), Hang(1.3), |s| bell(s, 0.46));
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).both(|s| { s.plate(&[v(0.38, 2.8, -1.53), v(0.56, 2.8, -1.53), v(0.55, 1.5, -1.58), v(0.47, 1.35, -1.58), v(0.39, 1.5, -1.58)], Vec3::ONE); }).block(v(0.0, 0.31, -2.0), v(3.9, 0.1, 0.06), Vec3::ONE).block(v(0.0, 0.31, 2.0), v(3.9, 0.1, 0.06), Vec3::ONE); s.both(|s| { s.block(v(2.0, 0.31, 0.0), v(0.06, 0.1, 3.9), Vec3::ONE); }); });
        }
        Kind::Lantern => {
            r.body(|s| {
                s.of(Surface::Stone).block(v(0.0, 0.12, 0.0), v(1.5, 0.24, 1.5), TOMB).block(v(0.0, 0.32, 0.0), v(0.9, 0.2, 0.9), TOMB * 0.85);
                s.of(Surface::Grime).rod(v(0.0, 0.3, 0.2), v(0.0, 2.1, 0.3), 0.11, 0.06, BLACK).rod(v(0.0, 2.05, 0.3), v(0.0, 2.25, -0.1), 0.06, 0.05, BLACK).rod(v(0.0, 2.25, -0.1), v(0.0, 2.12, -0.42), 0.05, 0.03, BLACK).ring(v(0.0, 1.7, 0.1), Vec3::X, 0.2, 0.03, TARNISH);
                for i in 0..3 { let x = i as f32 * 0.25 - 0.5; s.plain().rod(v(x, 0.24, -0.6), v(x, 0.38 + (i % 2) as f32 * 0.07, -0.6), 0.04, 0.035, BONE).glow(3.0).ball(v(x, 0.46 + (i % 2) as f32 * 0.07, -0.6), v(0.03, 0.05, 0.03), CANDLE); }
            });
            r.part(v(0.0, 2.1, -0.42), Hang(0.8), |s| { lantern(s, 0.3); s.glow(1.5).ball(v(0.0, -0.69, 0.0), v(0.2, 0.26, 0.2), CANDLE); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.42, 0.0), Vec3::Y, 0.4, 0.05, Vec3::ONE).of(Surface::Fabric).plate(&[v(-0.13, 1.45, 0.16), v(0.13, 1.45, 0.16), v(0.14, 0.75, 0.08), v(0.0, 0.62, 0.07), v(-0.14, 0.75, 0.08)], Vec3::ONE); });
        }
        Kind::Well => {
            r.body(|s| {
                s.of(Surface::Stone).ring(v(0.0, 0.3, 0.0), Vec3::Y, 0.95, 0.3, TOMB).ring(v(0.0, 0.62, 0.0), Vec3::Y, 0.92, 0.16, TOMB * 0.85).glow(0.7).ball(v(0.0, 0.42, 0.0), v(0.8, 0.08, 0.8), v(0.08, 0.6, 0.2)).glow(1.7).ring(v(0.1, 0.5, 0.05), Vec3::Y, 0.42, 0.018, v(0.3, 1.0, 0.45)).ring(v(-0.14, 0.5, -0.1), Vec3::Y, 0.22, 0.016, v(0.3, 1.0, 0.45));
                s.of(Surface::Planks).both(|s| { s.rod(v(1.05, 0.2, 0.0), v(0.98, 1.9, 0.0), 0.09, 0.08, COFFIN); }).rod(v(-1.1, 1.55, 0.0), v(1.1, 1.55, 0.0), 0.07, 0.07, COFFIN);
                roof(s, v(0.0, 1.85, 0.0), 0.75, 1.2, 0.5, BLACK);
            });
            r.part(v(0.0, 1.55, 0.0), Hang(0.7), |s| { s.of(Surface::Fabric).rod(Vec3::ZERO, v(0.0, -0.55, 0.0), 0.02, 0.02, BONE).of(Surface::Planks).rod(v(0.0, -0.55, 0.0), v(0.0, -0.85, 0.0), 0.2, 0.16, COFFIN).glow(1.8).ball(v(0.0, -0.56, 0.0), v(0.17, 0.05, 0.17), v(0.3, 1.0, 0.45)); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.76, 0.0), Vec3::Y, 0.93, 0.06, Vec3::ONE); });
        }
        Kind::Watchfire => {
            r.body(|s| {
                s.of(Surface::Stone).block(v(0.0, 0.14, 0.0), v(1.5, 0.28, 1.5), TOMB).of(Surface::Grime);
                for (_, w) in around(3) { s.rod(w * 0.62 + v(0.0, 0.2, 0.0), w * 0.2 + v(0.0, 1.25, 0.0), 0.07, 0.06, BLACK); }
                s.rod(v(0.0, 1.2, 0.0), v(0.0, 1.62, 0.0), 0.22, 0.48, BLACK).ring(v(0.0, 1.62, 0.0), Vec3::Y, 0.48, 0.05, RUST);
                for (_, w) in around(8) { s.of(Surface::Grime).rod(w * 0.48 + v(0.0, 1.62, 0.0), w * 0.58 + v(0.0, 1.94, 0.0), 0.035, 0.004, BLACK); }
                s.glow(2.2).ball(v(0.0, 1.62, 0.0), v(0.4, 0.14, 0.4), COAL).plain(); skull(s, v(0.0, 0.62, -0.42), 0.17);
            });
            r.part(v(0.0, 1.72, 0.0), Flame(0.35), |s| { fire(s, v(0.0, 0.2, 0.0), 0.22); fire(s, v(0.2, 0.1, 0.05), 0.12); fire(s, v(-0.17, 0.12, 0.1), 0.13); fire(s, v(0.0, 0.1, -0.2), 0.12); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 1.42, 0.0), Vec3::Y, 0.38, 0.05, Vec3::ONE).ring(v(0.0, 0.3, 0.0), Vec3::Y, 0.66, 0.05, Vec3::ONE); });
        }
        other => {
            r.body(move |s| {
                slab(s, 1.45);
                match other {
                    Kind::Crypt => {
                        s.of(Surface::Stone).block(v(0.0, 0.85, 0.2), v(1.9, 1.0, 1.9), TOMB);
                        roof(s, v(0.0, 1.35, 0.2), 1.1, 1.05, 0.7, BLACK);
                        arch(s, v(0.0, 0.36, -0.78), 0.62, 0.55);
                        s.of(Surface::Stone).both(|s| { s.rod(v(0.8, 0.3, -0.98), v(0.8, 1.35, -0.98), 0.12, 0.1, TOMB).gem(v(0.8, 1.6, -0.98), v(0.13, 0.26, 0.13), TOMB); }); skull(s, v(0.0, 1.62, -0.85), 0.16);
                    }
                    Kind::Register => {
                        // One very large book on a stand.
                        s.of(Surface::Stone).rod(v(0.0, 0.3, 0.1), v(0.0, 1.1, 0.1), 0.5, 0.34, TOMB).of(Surface::Planks).both(|s| { s.plate(&[v(0.0, 1.32, 0.62), v(1.05, 1.5, 0.62), v(1.05, 1.0, -0.62), v(0.0, 0.82, -0.62)], COFFIN).plain().plate(&[v(0.02, 1.42, 0.55), v(0.95, 1.56, 0.55), v(0.95, 1.12, -0.54), v(0.02, 0.96, -0.54)], BONE); });
                        s.glow(1.5).both(|s| { for i in 0..5 { let k = i as f32 * 0.2; s.block_at(Transform::from_xyz(0.48, 1.51 - k * 0.42, 0.4 - k).with_rotation(Quat::from_rotation_z(0.15) * Quat::from_rotation_x(-0.4)), v(0.66, 0.02, 0.05), COAL); } });
                        s.of(Surface::Stone).both(|s| { s.rod(v(1.12, 0.3, -1.05), v(1.12, 1.5, -1.05), 0.09, 0.08, TOMB).glow(3.0).ball(v(1.12, 1.66, -1.05), v(0.08, 0.14, 0.08), CANDLE); });
                    }
                    Kind::Chapel => {
                        s.of(Surface::Stone).block(v(0.0, 1.0, 0.25), v(1.4, 1.3, 1.9), TOMB); roof(s, v(0.0, 1.65, 0.25), 0.85, 1.02, 0.85, BLACK);
                        s.of(Surface::Stone).both(|s| { s.rod(v(0.95, 0.3, -0.2), v(0.72, 1.5, -0.2), 0.12, 0.07, TOMB).rod(v(0.95, 0.3, 0.7), v(0.72, 1.5, 0.7), 0.12, 0.07, TOMB); });
                        s.glow(1.6).ring(v(0.0, 1.5, -0.72), Vec3::Z, 0.3, 0.06, COAL).ball(v(0.0, 1.5, -0.72), v(0.14, 0.14, 0.03), CANDLE); arch(s, v(0.0, 0.36, -0.72), 0.42, 0.4);
                        s.of(Surface::Grime).rod(v(0.0, 2.5, -0.75), v(0.0, 3.05, -0.75), 0.035, 0.03, TARNISH).rod(v(-0.17, 2.86, -0.75), v(0.17, 2.86, -0.75), 0.03, 0.03, TARNISH);
                    }
                    Kind::Stable => {
                        s.of(Surface::Planks).block(v(0.0, 0.95, 0.5), v(2.4, 1.2, 1.3), COFFIN); roof(s, v(0.0, 1.5, 0.35), 1.5, 1.05, 0.6, BLACK);
                        for x in [-0.75, 0.0, 0.75] { arch(s, v(x, 0.36, -0.18), 0.4, 0.45); }
                        s.of(Surface::Planks).both(|s| { s.rod(v(1.2, 0.3, -1.2), v(1.2, 0.95, -1.2), 0.05, 0.05, COFFIN).rod(v(1.2, 0.8, -1.2), v(1.2, 0.8, -0.2), 0.035, 0.035, COFFIN); });
                        s.at = Transform::from_xyz(0.0, 1.8, -0.85); s.plain().rod(Vec3::ZERO, v(0.0, -0.18, -0.34), 0.11, 0.06, BONE).ball(v(0.0, 0.02, 0.02), Vec3::splat(0.12), BONE); s.at = Transform::IDENTITY;
                    }
                    Kind::Dovecote => {
                        s.of(Surface::Stone).rod(v(0.0, 0.3, 0.0), v(0.0, 2.3, 0.0), 0.95, 0.72, TOMB).of(Surface::Tiles).rod(v(0.0, 2.3, 0.0), v(0.0, 3.1, 0.0), 0.98, 0.05, BLACK);
                        for row in 0..3 { for (a, w) in around(8) { let y = 0.85 + row as f32 * 0.5; let w = Quat::from_rotation_y(row as f32 * 0.39 + a * 0.0) * w; s.glow(1.7).ball(w * (0.87 - row as f32 * 0.05) + v(0.0, y, 0.0), v(0.1, 0.13, 0.1), CANDLE).of(Surface::Planks).block(w * (0.98 - row as f32 * 0.05) + v(0.0, y - 0.16, 0.0), v(0.18, 0.04, 0.18), COFFIN); } }
                    }
                    _ => {
                        // THE EMPTY THRONE
                        for i in 0..3 { let k = i as f32; s.of(Surface::Stone).block(v(0.0, 0.42 + k * 0.16, 0.1 * k), v(2.3 - k * 0.5, 0.16, 2.2 - k * 0.5), TOMB * (1.0 - k * 0.1)); }
                        s.of(Surface::Grime).block(v(0.0, 1.15, 0.1), v(0.8, 0.5, 0.7), BLACK).block(v(0.0, 2.0, 0.48), v(0.84, 1.9, 0.14), BLACK).both(|s| { s.block(v(0.44, 1.48, 0.1), v(0.13, 0.13, 0.76), TARNISH).rod(v(0.36, 2.9, 0.48), v(0.46, 3.5, 0.5), 0.07, 0.005, TARNISH).rod(v(0.7, 0.5, 0.55), v(0.95, 2.2, 0.7), 0.05, 0.004, v(0.32, 0.32, 0.34)).rod(v(0.85, 0.5, 0.35), v(1.25, 1.8, 0.55), 0.05, 0.004, v(0.32, 0.32, 0.34)); }).rod(v(0.0, 2.9, 0.48), v(0.0, 3.8, 0.5), 0.09, 0.005, TARNISH);
                        s.glow(2.2).gem(v(0.0, 2.55, 0.39), v(0.12, 0.2, 0.04), COAL).ring(v(0.0, 1.43, 0.1), Vec3::Y, 0.22, 0.025, CANDLE); skull(s, v(0.0, 3.0, 0.4), 0.15);
                    }
                }
            });
            r.pair(v(1.2, 1.25, -1.2), |_| Hang(0.7), |s| lantern(s, 0.1));
            r.team(Vec3::ZERO, Still, move |s| {
                s.block(v(0.0, 0.31, -1.22), v(2.4, 0.1, 0.05), Vec3::ONE).block(v(0.0, 0.31, 1.22), v(2.4, 0.1, 0.05), Vec3::ONE).both(|s| { s.block(v(1.22, 0.31, 0.0), v(0.05, 0.1, 2.4), Vec3::ONE); });
                s.of(Surface::Fabric).both(|s| { let (x, z) = if other == Kind::Throne { (0.36, 0.38) } else { (0.62, -0.84) }; let y = if other == Kind::Throne { 2.7 } else { 1.35 }; s.plate(&[v(x - 0.1, y, z), v(x + 0.1, y, z), v(x + 0.1, y - 0.6, z - 0.04), v(x, y - 0.72, z - 0.05), v(x - 0.1, y - 0.6, z - 0.04)], Vec3::ONE); });
            });
        }
    }
}
