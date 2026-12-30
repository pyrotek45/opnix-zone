//! What the Gale look like: canvas, planks, brass and rope, all of it a little in the wind.
//! All look along -Z, as in [`crate::models`].

use crate::{
    data::Kind,
    models::{Arm as Blow, Motion, Rig, by_turns},
};
use oz_arcade::{
    easel::{Surface, around},
    prelude::*,
};
use std::f32::consts::TAU;

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const CANVAS: Vec3 = v(0.62, 0.55, 0.41);
const PATCH: Vec3 = v(0.47, 0.38, 0.26);
const WOOD: Vec3 = v(0.34, 0.20, 0.105);
const DARK: Vec3 = v(0.16, 0.095, 0.055);
const BRASS: Vec3 = v(0.58, 0.40, 0.15);
const ROPE: Vec3 = v(0.44, 0.35, 0.21);
const DEEP: Vec3 = v(0.075, 0.17, 0.18);
const SKIN: Vec3 = v(0.46, 0.30, 0.21);
const FUR: Vec3 = v(0.22, 0.135, 0.09);
const STEEL: Vec3 = v(0.38, 0.40, 0.42);
const CLOUD: Vec3 = v(0.30, 0.33, 0.38);
const LAMP: Vec3 = v(1.0, 0.72, 0.32);
const MINT: Vec3 = v(0.45, 1.0, 0.78);
const SPARK: Vec3 = v(0.65, 0.8, 1.0);

fn rope(s: &mut Sculpt, a: Vec3, b: Vec3) {
    s.of(Surface::Fabric).rod(a, b, 0.014, 0.014, ROPE);
}
fn lamp(s: &mut Sculpt, at: Vec3, r: f32) {
    s.of(Surface::Grime).rod(at + Vec3::Y * r * 1.1, at + Vec3::Y * r * 1.6, r * 0.8, r * 0.2, BRASS).rod(at - Vec3::Y * r * 1.1, at - Vec3::Y * r * 1.3, r * 0.7, r * 0.7, BRASS).glow(2.8).ball(at, v(r * 0.75, r, r * 0.75), LAMP).plain();
}
/// A balloon with its seams, net and mouth.
fn balloon(s: &mut Sculpt, at: Vec3, r: Vec3, seams: usize) {
    s.of(Surface::Fabric).ball(at, r, CANVAS);
    for (a, w) in around(seams) {
        let side = |t: f32| at + v(w.x * r.x * t.cos(), r.y * t.sin(), w.z * r.z * t.cos()) * 1.012;
        for i in 0..5 {
            let t = |k: usize| (k as f32 / 5.0 - 0.5) * TAU * 0.46;
            s.rod(side(t(i)), side(t(i + 1)), 0.018, 0.018, if (a * 2.0) as i32 % 2 == 0 { ROPE } else { PATCH });
        }
    }
    s.block_at(Transform::from_translation(at + v(r.x * 0.62, r.y * 0.62, -r.z * 0.42)).with_rotation(Quat::from_rotation_z(-0.75) * Quat::from_rotation_x(-0.3)), v(r.x * 0.34, 0.03, r.z * 0.26), PATCH);
}
/// The hull of a boat: `long` from bow to stern, ribs, rail and keel.
fn boat(s: &mut Sculpt, at: Vec3, wide: f32, high: f32, long: f32) {
    let half = long * 0.5;
    // (From the bow to the stern: how far along, how wide, how deep.)
    let cuts = [(-1.0f32, 0.03, 0.3), (-0.72, 0.6, 0.72), (-0.25, 0.96, 1.0), (0.3, 1.0, 1.0), (0.78, 0.86, 0.84), (1.0, 0.7, 0.62)];
    s.of(Surface::Planks).both(|s| {
        for w in cuts.windows(2) {
            let p = |c: (f32, f32, f32), wide_at: f32, y: f32| at + v(wide * c.1 * wide_at, y * c.2 * high - if y < 0.0 { 0.0 } else { (c.2 - 1.0) * high * 0.35 }, c.0 * half);
            s.plate(&[p(w[0], 1.0, 0.0), p(w[1], 1.0, 0.0), p(w[1], 0.72, -0.62), p(w[0], 0.72, -0.62)], WOOD).plate(&[p(w[0], 0.72, -0.62), p(w[1], 0.72, -0.62), p(w[1], 0.0, -1.0), p(w[0], 0.0, -1.0)], DARK).rod(p(w[0], 1.0, 0.0), p(w[1], 1.0, 0.0), 0.03, 0.03, BRASS);
        }
    });
    s.of(Surface::Planks).block(at + v(0.0, -high * 0.2, half * 0.12), v(wide * 1.5, 0.05, long * 0.7), WOOD * 0.8).block(at + v(0.0, -high * 0.24, half * 0.98), v(wide * 1.36, high * 0.62, 0.05), WOOD).rod(at + v(0.0, -high * 0.05, -half), at + v(0.0, high * 0.35, -half * 1.35), 0.05, 0.02, DARK);
}
/// A sailor: scarf, cap and goggles, `at` the hips.
fn sailor(s: &mut Sculpt, at: Vec3, r: f32) {
    s.of(Surface::Fabric).rod(at, at + v(0.0, r * 2.1, 0.0), r * 0.85, r * 0.95, DEEP).ball(at + v(0.0, r * 2.2, 0.0), v(r * 0.85, r * 0.4, r * 0.8), CANVAS).plain().ball(at + v(0.0, r * 3.1, 0.0), Vec3::splat(r * 0.72), SKIN).of(Surface::Fabric).ball(at + v(0.0, r * 3.35, r * 0.1), v(r * 0.78, r * 0.6, r * 0.8), DARK);
    s.glow(1.4).both(|s| { s.ball(at + v(r * 0.28, r * 3.15, -r * 0.62), v(r * 0.22, r * 0.2, r * 0.12), MINT); }).plain();
}
/// A wheel of a cart, light and wide.
fn wheel(s: &mut Sculpt, r: f32) {
    s.of(Surface::Planks).ring(Vec3::ZERO, Vec3::X, r, r * 0.12, WOOD).of(Surface::Grime).rod(v(-0.07, 0.0, 0.0), v(0.07, 0.0, 0.0), r * 0.2, r * 0.2, BRASS).of(Surface::Planks);
    for i in 0..4 {
        let t = i as f32 * TAU / 8.0;
        let w = v(0.0, t.sin(), t.cos()) * r;
        s.rod(w, -w, 0.022, 0.022, WOOD);
    }
}
/// A propeller of canvas and wood, turning about Z.
fn screw(s: &mut Sculpt, r: f32, n: usize) {
    s.of(Surface::Grime).ball(Vec3::ZERO, v(r * 0.16, r * 0.16, r * 0.22), BRASS).of(Surface::Planks);
    for i in 0..n {
        let turn = Quat::from_rotation_z(i as f32 / n as f32 * TAU);
        s.block_at(Transform::from_rotation(turn) * Transform::from_xyz(0.0, r * 0.56, 0.0).with_rotation(Quat::from_rotation_y(0.5)), v(r * 0.24, r * 0.86, 0.03), WOOD);
    }
}
/// The sail of a mill: a spar with its lattice and cloth, from the middle out along Y.
fn vane(s: &mut Sculpt, long: f32, wide: f32) {
    s.of(Surface::Planks).rod(Vec3::ZERO, v(0.0, long, 0.0), 0.045, 0.03, WOOD);
    for i in 0..5 {
        let y = long * (0.24 + i as f32 * 0.18);
        s.rod(v(0.0, y, 0.0), v(wide, y, 0.0), 0.018, 0.018, WOOD);
    }
    s.rod(v(wide, long * 0.2, 0.0), v(wide, long * 0.98, 0.0), 0.018, 0.018, WOOD).of(Surface::Fabric).plate(&[v(0.02, long * 0.22, 0.02), v(wide * 0.96, long * 0.24, 0.05), v(wide * 0.96, long * 0.95, 0.05), v(0.02, long * 0.97, 0.02)], CANVAS);
}
/// The deck every house stands on, with the ropes that let it down and its lamps.
fn deck(s: &mut Sculpt, half: f32) {
    s.of(Surface::Planks);
    for i in 0..7 {
        let x = (i as f32 / 6.0 * 2.0 - 1.0) * half * 0.84;
        s.block(v(x, 0.3, 0.0), v(half * 0.27, 0.1, half * 1.9), if i % 2 == 0 { WOOD } else { WOOD * 0.82 });
    }
    s.both(|s| { s.of(Surface::Planks).rod(v(half * 0.7, 0.14, -half * 0.95), v(half * 0.7, 0.14, half * 0.95), 0.12, 0.12, DARK); });
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0f32)] {
        let at = v(x * half * 0.9, 0.3, z * half * 0.9);
        s.of(Surface::Planks).rod(at, at + v(0.0, 0.5, 0.0), 0.07, 0.06, DARK).of(Surface::Grime).ball(at + v(0.0, 0.54, 0.0), Vec3::splat(0.075), BRASS);
        rope(s, at + v(0.0, 0.42, 0.0), v(x * half * 1.05, 0.0, z * half * 1.05));
        s.of(Surface::Fabric).ring(at + v(-x * 0.2, 0.09, -z * 0.08), Vec3::Y, 0.11, 0.03, ROPE);
    }
    lamp(s, v(half * 0.9, 1.0, -half * 0.9), 0.08);
    lamp(s, v(-half * 0.9, 1.0, half * 0.9), 0.08);
}
fn cabin(s: &mut Sculpt, at: Vec3, size: Vec3, roof: Vec3) {
    s.of(Surface::Planks).block(at + Vec3::Y * size.y * 0.5, size, WOOD);
    s.both(|s| { s.of(Surface::Planks).rod(at + v(size.x * 0.5, 0.0, -size.z * 0.5), at + v(size.x * 0.5, size.y, -size.z * 0.5), 0.05, 0.05, DARK).glow(1.8).ball(at + v(size.x * 0.27, size.y * 0.55, -size.z * 0.5), v(0.13, 0.13, 0.03), LAMP).of(Surface::Grime).ring(at + v(size.x * 0.27, size.y * 0.55, -size.z * 0.52), Vec3::Z, 0.14, 0.025, BRASS); });
    s.of(Surface::Tiles).both(|s| { s.plate(&[at + v(size.x * 0.62, size.y * 0.94, -size.z * 0.6), at + v(size.x * 0.62, size.y * 0.94, size.z * 0.6), at + v(0.0, size.y * 0.94 + roof.y, size.z * 0.6), at + v(0.0, size.y * 0.94 + roof.y, -size.z * 0.6)], DEEP); });
    s.of(Surface::Planks).plate(&[at + v(-size.x * 0.5, size.y * 0.96, -size.z * 0.5), at + v(size.x * 0.5, size.y * 0.96, -size.z * 0.5), at + v(0.0, size.y * 0.92 + roof.y, -size.z * 0.5)], WOOD).plate(&[at + v(size.x * 0.5, size.y * 0.96, size.z * 0.5), at + v(-size.x * 0.5, size.y * 0.96, size.z * 0.5), at + v(0.0, size.y * 0.92 + roof.y, size.z * 0.5)], WOOD);
}
/// A flag on a line: made to be tinted.
fn pennant(s: &mut Sculpt, long: f32) {
    s.of(Surface::Fabric).plate(&[v(0.0, 0.0, 0.0), v(0.0, -long * 0.42, 0.0), v(0.03, -long * 0.3, long * 0.6), v(0.0, -long * 0.2, long)], Vec3::ONE);
}

pub(crate) fn build(r: &mut Rig, k: Kind) {
    use Motion::*;
    match k {
        Kind::Rigger => {
            r.legs(0.12, 0.42, 0.055, (DARK, DEEP)).body(|s| {
                sailor(s, v(0.0, 0.42, 0.0), 0.2);
                // A coil of rope over the shoulder and a small bag of air on the back.
                s.of(Surface::Fabric).ring(v(0.04, 0.68, -0.02), v(0.7, 1.0, 0.1), 0.24, 0.04, ROPE).ball(v(0.0, 0.86, 0.32), v(0.2, 0.22, 0.18), CANVAS).ring(v(0.0, 0.86, 0.32), Vec3::Y, 0.2, 0.02, PATCH);
            });
            r.part(v(0.25, 0.74, -0.02), Arm(Blow { side: 0.0, turns: false, back: v(1.1, 0.0, 0.0), blow: v(-0.5, 0.0, 0.0), thrust: 0.16, swing: 0.3 }), |s| {
                s.of(Surface::Fabric).rod(Vec3::ZERO, v(0.05, -0.16, -0.16), 0.055, 0.045, DEEP).plain().ball(v(0.05, -0.17, -0.2), Vec3::splat(0.05), SKIN).of(Surface::Planks).rod(v(0.05, -0.34, 0.02), v(0.05, 0.12, -0.6), 0.022, 0.02, WOOD).of(Surface::Grime).rod(v(0.05, 0.12, -0.6), v(0.05, 0.22, -0.72), 0.025, 0.02, STEEL).rod(v(0.05, 0.16, -0.66), v(0.05, 0.04, -0.72), 0.02, 0.004, STEEL);
            });
            r.team(v(0.0, 0.84, 0.1), Tail(0.8, 0.1), |s| { s.of(Surface::Fabric).plate(&[v(-0.07, 0.02, 0.0), v(0.07, 0.02, 0.0), v(0.1, -0.05, 0.44), v(0.0, -0.1, 0.38), v(-0.08, -0.04, 0.46)], Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).ring(v(0.0, 0.88, 0.0), Vec3::Y, 0.15, 0.05, Vec3::ONE); });
        }
        Kind::Skiff => {
            r.body(|s| {
                boat(s, v(0.0, 0.42, 0.0), 0.26, 0.24, 1.3);
                // Runners, for sand and grass alike.
                s.of(Surface::Grime).both(|s| { s.rod(v(0.38, 0.05, -0.52), v(0.38, 0.05, 0.6), 0.03, 0.03, STEEL).rod(v(0.38, 0.05, -0.5), v(0.34, 0.22, -0.72), 0.03, 0.015, STEEL).rod(v(0.38, 0.06, -0.22), v(0.18, 0.32, -0.2), 0.024, 0.024, WOOD).rod(v(0.38, 0.06, 0.34), v(0.18, 0.3, 0.32), 0.024, 0.024, WOOD); });
                s.of(Surface::Planks).rod(v(0.0, 0.3, -0.16), v(0.0, 1.62, -0.06), 0.035, 0.02, WOOD);
                sailor(s, v(0.0, 0.36, 0.34), 0.15);
                rope(s, v(0.0, 1.55, -0.07), v(0.0, 0.46, -0.76));
                lamp(s, v(0.0, 0.62, 0.66), 0.05);
            });
            r.part(v(0.0, 0.6, -0.1), Sail(1.0), |s| {
                s.of(Surface::Planks).rod(v(0.0, 0.0, 0.0), v(0.0, 0.04, 0.82), 0.022, 0.018, WOOD).of(Surface::Fabric).plate(&[v(0.0, 0.03, 0.02), v(0.12, 0.05, 0.42), v(0.0, 0.07, 0.8), v(0.0, 0.94, 0.03)], CANVAS).plate(&[v(0.0, 0.0, -0.08), v(-0.05, 0.05, -0.36), v(0.0, -0.1, -0.62), v(0.0, 0.84, -0.03)], CANVAS * 0.9);
            });
            r.team(v(0.0, 0.6, -0.1), Sail(1.0), |s| { s.of(Surface::Fabric).plate(&[v(0.01, 0.42, 0.028), v(0.09, 0.42, 0.28), v(0.02, 0.42, 0.48), v(0.012, 0.66, 0.3), v(0.01, 0.66, 0.028)], Vec3::ONE).plate(&[v(-0.01, 0.42, 0.028), v(0.06, 0.42, 0.28), v(-0.01, 0.42, 0.48), v(-0.01, 0.66, 0.3), v(-0.01, 0.66, 0.028)], Vec3::ONE); });
            r.team(v(0.0, 1.6, -0.06), Tail(0.6, 0.12), |s| pennant(s, 0.4));
            r.part(v(0.17, 0.76, 0.3), Arm(Blow { side: 1.0, turns: false, back: v(0.9, 0.0, 0.0), blow: v(-0.8, 0.0, 0.0), thrust: 0.2, swing: 0.0 }), |s| { s.of(Surface::Fabric).rod(Vec3::ZERO, v(0.04, 0.1, 0.1), 0.045, 0.035, DEEP).of(Surface::Planks).rod(v(0.04, 0.12, 0.42), v(0.04, 0.16, -0.36), 0.018, 0.018, WOOD).of(Surface::Grime).rod(v(0.04, 0.16, -0.36), v(0.04, 0.165, -0.52), 0.035, 0.002, STEEL); });
        }
        Kind::Bola => {
            r.legs(0.15, 0.52, 0.06, (DARK, FUR)).body(|s| {
                sailor(s, v(0.0, 0.52, 0.0), 0.215);
                s.of(Surface::Fabric).plate(&[v(-0.2, 0.98, 0.12), v(0.2, 0.98, 0.12), v(0.3, 0.46, 0.34), v(0.0, 0.38, 0.38), v(-0.3, 0.46, 0.34)], PATCH);
                s.of(Surface::Grime).ring(v(0.0, 0.62, 0.0), Vec3::Y, 0.2, 0.03, BRASS);
                for i in 0..3 { s.of(Surface::Stone).ball(v(-0.2 + i as f32 * 0.09, 0.55, -0.17), Vec3::splat(0.05), CLOUD); }
            });
            r.pair(v(0.26, 0.92, 0.0), by_turns(v(0.7, 0.0, 1.2), v(-0.6, 0.5, 0.6), 0.2, 0.4), |s| { s.of(Surface::Fabric).rod(Vec3::ZERO, v(0.1, -0.16, -0.12), 0.065, 0.05, DEEP).plain().ball(v(0.1, -0.18, -0.16), Vec3::splat(0.055), SKIN); });
            // It never stops turning over the head.
            r.part(v(0.2, 1.52, 0.0), Spin(9.0), |s| { s.of(Surface::Fabric).rod(Vec3::ZERO, v(0.42, 0.05, 0.0), 0.014, 0.014, ROPE).rod(Vec3::ZERO, v(0.36, 0.03, 0.17), 0.014, 0.014, ROPE).rod(v(0.0, -0.5, 0.0), Vec3::ZERO, 0.014, 0.014, ROPE).of(Surface::Stone).ball(v(0.44, 0.05, 0.0), Vec3::splat(0.075), CLOUD).ball(v(0.38, 0.03, 0.18), Vec3::splat(0.075), CLOUD); });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).ring(v(0.0, 1.0, 0.0), Vec3::Y, 0.17, 0.055, Vec3::ONE).plate(&[v(-0.18, 0.6, -0.12), v(0.18, 0.6, -0.12), v(0.12, 0.34, -0.2), v(-0.12, 0.34, -0.2)], Vec3::ONE); });
        }
        Kind::Tusker => {
            r.quad(0.22, 0.4, 0.52, 0.085, 0.36, (FUR, DARK)).body(|s| {
                s.of(Surface::Fabric).ball(v(0.0, 0.72, 0.18), v(0.32, 0.34, 0.5), FUR).ball(v(0.0, 0.84, -0.28), v(0.35, 0.4, 0.4), FUR * 0.85);
                for i in 0..8 { let z = -0.5 + i as f32 * 0.14; s.plain().rod(v(0.0, 1.14 - (z + 0.2).powi(2) * 0.35, z), v(0.0, 1.36 - (z + 0.2).powi(2) * 0.5, z + 0.12), 0.04, 0.004, DARK); }
                // The saddle, and the mast in it.
                s.of(Surface::Planks).block(v(0.0, 1.12, 0.16), v(0.36, 0.07, 0.4), WOOD).rod(v(0.0, 1.1, 0.16), v(0.0, 2.05, 0.24), 0.035, 0.022, WOOD).of(Surface::Grime).ring(v(0.0, 0.76, 0.14), Vec3::Z, 0.36, 0.03, BRASS);
                rope(s, v(0.0, 2.0, 0.23), v(0.0, 0.95, 0.68));
            });
            r.hinge(v(0.0, 0.86, -0.5), Arm(Blow { side: 0.0, turns: false, back: v(-0.35, 0.0, 0.0), blow: v(0.55, 0.0, 0.0), thrust: 0.24, swing: 0.1 }), |s| {
                s.of(Surface::Fabric).ball(v(0.0, 0.82, -0.62), v(0.26, 0.27, 0.28), FUR).rod(v(0.0, 0.78, -0.72), v(0.0, 0.66, -1.02), 0.18, 0.12, FUR * 0.8).plain().ball(v(0.0, 0.66, -1.04), v(0.12, 0.1, 0.05), SKIN * 0.7);
                s.plain().both(|s| { s.rod(v(0.11, 0.62, -0.88), v(0.26, 0.6, -1.08), 0.055, 0.045, CANVAS).rod(v(0.26, 0.6, -1.08), v(0.24, 0.9, -1.22), 0.045, 0.004, CANVAS).rod(v(0.14, 1.02, -0.54), v(0.28, 1.16, -0.46), 0.07, 0.008, FUR); });
                s.glow(2.4).both(|s| { s.ball(v(0.15, 0.86, -0.82), Vec3::splat(0.028), LAMP); }).of(Surface::Grime).block(v(0.0, 0.98, -0.72), v(0.24, 0.05, 0.24), BRASS);
            });
            r.part(v(0.0, 1.28, 0.18), Sail(1.0), |s| { s.of(Surface::Planks).rod(v(-0.4, 0.68, 0.03), v(0.4, 0.68, 0.03), 0.02, 0.02, WOOD).rod(v(-0.46, 0.0, 0.0), v(0.46, 0.0, 0.0), 0.02, 0.02, WOOD).of(Surface::Fabric).plate(&[v(-0.44, 0.02, 0.0), v(0.0, 0.0, -0.16), v(0.44, 0.02, 0.0), v(0.38, 0.67, 0.03), v(0.0, 0.67, -0.1), v(-0.38, 0.67, 0.03)], CANVAS).plate(&[v(0.44, 0.02, 0.02), v(0.0, 0.0, -0.14), v(-0.44, 0.02, 0.02), v(-0.38, 0.67, 0.05), v(0.0, 0.67, -0.08), v(0.38, 0.67, 0.05)], CANVAS); });
            r.team(v(0.0, 1.28, 0.18), Sail(1.0), |s| { s.of(Surface::Fabric).plate(&[v(-0.1, 0.03, -0.14), v(0.1, 0.03, -0.14), v(0.09, 0.66, -0.1), v(-0.09, 0.66, -0.1)], Vec3::ONE).plate(&[v(0.1, 0.03, -0.1), v(-0.1, 0.03, -0.1), v(-0.09, 0.66, -0.05), v(0.09, 0.66, -0.05)], Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).both(|s| { s.plate(&[v(0.2, 1.1, -0.02), v(0.2, 1.1, 0.34), v(0.38, 0.72, 0.3), v(0.38, 0.64, 0.14), v(0.38, 0.72, 0.0)], Vec3::ONE); }); });
            r.part(v(0.0, 0.84, 0.66), Tail(1.0, 0.14), |s| { s.plain().rod(Vec3::ZERO, v(0.0, -0.06, 0.18), 0.025, 0.015, FUR).ball(v(0.0, -0.07, 0.2), Vec3::splat(0.045), DARK); });
        }
        Kind::Piper => {
            r.legs(0.12, 0.54, 0.045, (DEEP, DARK)).body(|s| {
                sailor(s, v(0.0, 0.54, 0.0), 0.195);
                s.of(Surface::Fabric).plate(&[v(-0.17, 0.72, 0.14), v(0.17, 0.72, 0.14), v(0.24, 0.2, 0.3), v(0.0, 0.3, 0.27), v(-0.24, 0.2, 0.3)], DEEP).both(|s| { s.plate(&[v(0.14, 0.72, 0.12), v(0.19, 0.72, -0.02), v(0.28, 0.24, 0.02), v(0.25, 0.22, 0.24)], DEEP); });
                // The bag, under one arm; a feather on the cap.
                s.of(Surface::Fabric).ball(v(-0.26, 0.74, -0.02), v(0.17, 0.2, 0.26), PATCH).plate(&[v(0.08, 1.26, 0.02), v(0.13, 1.28, 0.06), v(0.3, 1.66, 0.34), v(0.18, 1.6, 0.3)], MINT * 0.6);
            });
            r.part(v(-0.26, 0.78, 0.0), Swell(0.3), |s| { s.of(Surface::Fabric).ball(Vec3::ZERO, v(0.18, 0.18, 0.24), CANVAS); });
            for (i, (x, z, h)) in [(-0.36, 0.1, 0.82), (-0.28, 0.2, 0.98), (-0.18, 0.26, 0.7)].into_iter().enumerate() {
                r.part(v(x, 0.88, z), Tail(0.3 + i as f32 * 0.3, 0.03), move |s| { s.of(Surface::Planks).rod(Vec3::ZERO, v(x * 0.3, h * 0.6, 0.14), 0.026, 0.03, DARK).of(Surface::Grime).rod(v(x * 0.3, h * 0.6, 0.14), v(x * 0.4, h * 0.8, 0.2), 0.03, 0.065, BRASS).glow(1.4).ball(v(x * 0.4, h * 0.8, 0.2), v(0.05, 0.02, 0.05), MINT); });
            }
            r.part(v(0.0, 1.06, -0.16), Still, |s| { s.of(Surface::Planks).rod(Vec3::ZERO, v(-0.04, -0.34, -0.22), 0.02, 0.03, WOOD).of(Surface::Fabric).both(|s| { s.rod(v(0.2, -0.14, 0.14), v(0.13, -0.28, -0.08), 0.05, 0.035, DEEP).plain().ball(v(0.05, -0.26, -0.16), Vec3::splat(0.045), SKIN).of(Surface::Fabric); }); });
            r.team(v(0.0, 0.95, 0.12), Tail(0.8, 0.12), |s| { s.of(Surface::Fabric).plate(&[v(-0.08, 0.02, 0.0), v(0.08, 0.02, 0.0), v(0.12, -0.12, 0.6), v(0.0, -0.18, 0.5), v(-0.1, -0.1, 0.62)], Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).ring(v(0.0, 0.97, 0.0), Vec3::Y, 0.15, 0.05, Vec3::ONE); });
        }
        Kind::Foghorn => {
            r.legs(0.17, 0.44, 0.065, (DARK, DEEP)).body(|s| {
                sailor(s, v(0.0, 0.44, -0.04), 0.22);
                s.of(Surface::Grime).ball(v(0.0, 0.78, 0.36), v(0.26, 0.3, 0.24), BRASS).ring(v(0.0, 0.78, 0.36), Vec3::Y, 0.26, 0.03, DARK).both(|s| { s.rod(v(0.17, 0.6, 0.36), v(0.2, 0.36, 0.4), 0.05, 0.05, BRASS); }).glow(1.6).ball(v(0.0, 0.78, 0.6), v(0.08, 0.08, 0.03), MINT);
            });
            r.hinge(v(0.0, 1.1, 0.2), Look(0.5), |s| {
                // The horn goes from the kettle over the shoulder and opens wide.
                s.of(Surface::Grime).rod(v(0.24, 1.0, 0.36), v(0.28, 1.3, 0.2), 0.05, 0.06, BRASS).rod(v(0.28, 1.3, 0.2), v(0.22, 1.42, -0.14), 0.06, 0.09, BRASS).rod(v(0.22, 1.42, -0.14), v(0.14, 1.5, -0.44), 0.09, 0.2, BRASS).rod(v(0.14, 1.5, -0.44), v(0.12, 1.52, -0.56), 0.2, 0.34, BRASS).ring(v(0.12, 1.52, -0.56), v(-0.1, 0.12, -1.0), 0.33, 0.03, DARK).glow(1.5).ball(v(0.125, 1.515, -0.52), v(0.22, 0.22, 0.03), MINT * 0.7);
            });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric).ring(v(0.0, 0.94, -0.04), Vec3::Y, 0.18, 0.055, Vec3::ONE).ring(v(0.0, 0.66, 0.36), Vec3::Y, 0.255, 0.035, Vec3::ONE); });
        }
        Kind::Cracker => {
            r.pair(v(0.52, 0.32, 0.2), |_| Spin(0.0), |s| wheel(s, 0.32));
            r.body(|s| {
                s.of(Surface::Planks).block(v(0.0, 0.5, 0.05), v(0.8, 0.09, 1.1), WOOD).both(|s| { s.block(v(0.4, 0.62, 0.05), v(0.05, 0.2, 1.1), WOOD * 0.85).rod(v(0.24, 0.48, -0.5), v(0.12, 0.3, -1.05), 0.035, 0.03, WOOD); });
                sailor(s, v(0.0, 0.54, 0.44), 0.16);
                for i in 0..4 { let x = i as f32 * 0.16 - 0.24; s.of(Surface::Fabric).rod(v(x, 0.6, 0.3), v(x, 0.9, 0.3), 0.055, 0.055, if i % 2 == 0 { PATCH } else { DEEP }).rod(v(x, 0.9, 0.3), v(x, 1.0, 0.3), 0.06, 0.004, BRASS); }
                lamp(s, v(0.4, 0.92, 0.55), 0.05);
            });
            r.part(v(0.0, 0.72, -0.12), Gun(0.24, 0.0), |s| {
                s.of(Surface::Grime).rod(v(-0.36, 0.0, 0.0), v(0.36, 0.0, 0.0), 0.05, 0.05, BRASS);
                let was = s.at;
                s.at = was * Transform::from_rotation(Quat::from_rotation_x(0.55));
                for row in 0..2 { for i in 0..4 {
                    let p = v(i as f32 * 0.17 - 0.255, row as f32 * 0.17 + 0.04, 0.0);
                    s.of(Surface::Planks).rod(p + v(0.0, 0.0, 0.3), p + v(0.0, 0.0, -0.42), 0.075, 0.075, WOOD).of(Surface::Fabric).rod(p + v(0.0, 0.0, -0.4), p + v(0.0, 0.0, -0.58), 0.06, 0.004, [PATCH, BRASS, DEEP, CANVAS][(i + row) % 4]);
                } }
                s.of(Surface::Grime).block(v(0.0, 0.13, 0.12), v(0.74, 0.4, 0.05), BRASS).block(v(0.0, 0.13, -0.24), v(0.74, 0.4, 0.05), BRASS);
                s.at = was;
            });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.block(v(0.43, 0.64, 0.05), v(0.02, 0.13, 1.0), Vec3::ONE); }); });
            r.team(v(-0.38, 1.3, 0.56), Tail(0.6, 0.12), |s| { pennant(s, 0.42); s.rod(v(0.0, 0.04, 0.0), v(0.0, -0.75, 0.0), 0.016, 0.016, Vec3::ONE); });
        }
        Kind::Whaler => {
            r.pair(v(0.6, 0.3, -0.42), |_| Spin(0.0), |s| wheel(s, 0.3)).pair(v(0.6, 0.38, 0.46), |_| Spin(0.0), |s| wheel(s, 0.38));
            r.body(|s| {
                boat(s, v(0.0, 0.78, 0.0), 0.46, 0.4, 1.75);
                s.of(Surface::Planks).rod(v(-0.6, 0.38, 0.46), v(0.6, 0.38, 0.46), 0.05, 0.05, DARK).rod(v(-0.6, 0.3, -0.42), v(0.6, 0.3, -0.42), 0.05, 0.05, DARK);
                s.of(Surface::Fabric).ring(v(0.0, 0.8, 0.2), Vec3::Y, 0.22, 0.06, ROPE).ring(v(0.0, 0.88, 0.2), Vec3::Y, 0.19, 0.055, ROPE).ring(v(0.0, 0.95, 0.2), Vec3::Y, 0.16, 0.05, ROPE);
                sailor(s, v(0.0, 0.72, 0.56), 0.2);
                lamp(s, v(0.0, 1.22, 0.92), 0.07); s.of(Surface::Grime).rod(v(0.0, 0.8, 0.86), v(0.0, 1.14, 0.92), 0.025, 0.02, BRASS);
                s.plain().both(|s| { s.rod(v(0.3, 0.72, -0.86), v(0.34, 0.98, -1.05), 0.05, 0.035, CANVAS).rod(v(0.34, 0.98, -1.05), v(0.12, 1.12, -1.2), 0.035, 0.004, CANVAS); });
            });
            r.part(v(0.0, 1.06, -0.36), Gun(0.44, 0.0), |s| {
                s.of(Surface::Grime).rod(v(0.0, -0.3, 0.0), v(0.0, -0.04, 0.0), 0.1, 0.08, BRASS).of(Surface::Planks).block(v(0.0, 0.0, 0.0), v(0.11, 0.1, 1.0), WOOD).both(|s| { s.rod(v(0.04, 0.03, -0.36), v(0.62, 0.05, -0.16), 0.045, 0.02, WOOD).of(Surface::Fabric).rod(v(0.61, 0.05, -0.16), v(0.0, 0.07, 0.34), 0.012, 0.012, ROPE).of(Surface::Planks); });
                s.of(Surface::Grime).rod(v(0.0, 0.09, 0.36), v(0.0, 0.09, -0.86), 0.028, 0.026, STEEL).rod(v(0.0, 0.09, -0.84), v(0.0, 0.09, -1.14), 0.075, 0.003, STEEL).both(|s| { s.rod(v(0.05, 0.09, -0.88), v(0.13, 0.09, -0.7), 0.02, 0.003, STEEL); });
            });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.44, 0.76, -0.24), v(0.47, 0.76, 0.3), v(0.41, 0.66, 0.68), v(0.36, 0.56, 0.66), v(0.42, 0.62, 0.28), v(0.4, 0.62, -0.24)], Vec3::ONE); }); });
            r.team(v(0.0, 1.3, 0.92), Tail(0.6, 0.12), |s| pennant(s, 0.4));
        }
        Kind::Millstone => {
            r.legs(0.52, 0.95, 0.17, (WOOD, DARK)).body(|s| {
                s.of(Surface::Stone).rod(v(0.0, 0.86, 0.0), v(0.0, 1.12, 0.0), 0.8, 0.8, CLOUD * 0.9).ring(v(0.0, 0.99, 0.0), Vec3::Y, 0.8, 0.05, DARK);
                s.of(Surface::Planks).rod(v(0.0, 1.1, 0.0), v(0.0, 1.6, 0.0), 0.66, 0.6, WOOD).rod(v(0.0, 1.72, 0.0), v(0.0, 2.4, 0.0), 0.58, 0.44, WOOD).of(Surface::Tiles).rod(v(0.0, 2.38, 0.0), v(0.0, 3.0, 0.0), 0.62, 0.08, DEEP).of(Surface::Grime).ball(v(0.0, 3.04, 0.0), Vec3::splat(0.09), BRASS);
                // A door for a mouth and two windows that look at you.
                s.glow(2.2).both(|s| { s.ball(v(0.2, 2.12, -0.47), v(0.1, 0.12, 0.05), LAMP); }).of(Surface::Grime).both(|s| { s.ring(v(0.2, 2.12, -0.49), v(0.2, 0.0, -1.0), 0.12, 0.025, BRASS); }).of(Surface::Planks).block(v(0.0, 1.86, -0.52), v(0.28, 0.2, 0.06), DARK);
                for i in 0..4 { s.of(Surface::Fabric).ball(v((i as f32 - 1.5) * 0.3, 1.18, 0.6), v(0.16, 0.14, 0.12), CANVAS); }
                lamp(s, v(0.0, 1.45, 0.7), 0.08);
            });
            r.part(v(0.0, 1.66, 0.0), Spin(3.4), |s| {
                s.of(Surface::Grime).rod(v(0.0, -0.07, 0.0), v(0.0, 0.07, 0.0), 0.74, 0.74, BRASS);
                for i in 0..4 {
                    let was = s.at;
                    s.at = was * Transform::from_rotation(Quat::from_rotation_y(i as f32 * TAU / 4.0) * Quat::from_rotation_x(-TAU / 4.0)) * Transform::from_xyz(0.0, 0.5, 0.0);
                    vane(s, 1.55, 0.36);
                    s.of(Surface::Grime).plate(&[v(0.36, 0.34, 0.0), v(0.44, 0.4, 0.0), v(0.44, 1.56, 0.0), v(0.36, 1.6, 0.0)], STEEL);
                    s.at = was;
                }
            });
            r.team(v(0.0, 1.66, 0.0), Spin(3.4), |s| { for i in 0..4 { let was = s.at; s.at = was * Transform::from_rotation(Quat::from_rotation_y(i as f32 * TAU / 4.0) * Quat::from_rotation_x(-TAU / 4.0)) * Transform::from_xyz(0.0, 0.5, 0.0); s.of(Surface::Fabric).plate(&[v(0.02, 1.0, 0.05), v(0.34, 1.0, 0.08), v(0.34, 1.46, 0.08), v(0.02, 1.48, 0.05)], Vec3::ONE).plate(&[v(0.34, 1.0, -0.02), v(0.02, 1.0, -0.02), v(0.02, 1.48, -0.02), v(0.34, 1.46, -0.02)], Vec3::ONE); s.at = was; } });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 1.16, 0.0), Vec3::Y, 0.68, 0.06, Vec3::ONE).ring(v(0.0, 2.38, 0.0), Vec3::Y, 0.6, 0.05, Vec3::ONE); });
        }
        Kind::Kite => {
            r.part(Vec3::ZERO, Float(0.1), |s| {
                s.of(Surface::Planks).rod(v(0.0, 0.0, -0.6), v(0.0, 0.1, 0.44), 0.016, 0.016, WOOD).rod(v(-0.56, 0.02, -0.14), v(0.56, 0.02, -0.14), 0.016, 0.016, WOOD).of(Surface::Fabric).both(|s| { s.plate(&[v(0.0, 0.02, -0.6), v(0.55, 0.02, -0.14), v(0.0, 0.1, 0.44)], CANVAS); });
                s.of(Surface::Grime).ring(v(0.0, -0.12, -0.12), Vec3::Y, 0.12, 0.025, BRASS).glow(2.6).ball(v(0.0, -0.13, -0.12), v(0.1, 0.07, 0.1), MINT);
                rope(s, v(0.0, -0.1, -0.12), v(0.0, -1.3, 0.4));
            });
            for i in 0..4 { r.part(v(0.0, 0.08 - i as f32 * 0.03, 0.46 + i as f32 * 0.2), Tail(0.4 + i as f32 * 0.4, 0.1), |s| { s.of(Surface::Fabric).rod(Vec3::ZERO, v(0.0, -0.03, 0.2), 0.01, 0.01, ROPE).both(|s| { s.plate(&[v(0.0, 0.0, 0.1), v(0.1, 0.02, 0.05), v(0.1, 0.0, 0.16)], PATCH); }); }); }
            r.team(Vec3::ZERO, Float(0.1), |s| { s.of(Surface::Fabric).plate(&[v(0.0, 0.035, -0.6), v(0.55, 0.035, -0.14), v(0.0, 0.04, -0.14)], Vec3::ONE).plate(&[v(-0.55, 0.035, -0.14), v(0.0, 0.04, -0.14), v(0.0, 0.11, 0.44)], Vec3::ONE); });
        }
        Kind::Stormcrow => {
            r.body(|s| {
                s.of(Surface::Planks).rod(v(0.0, 0.0, -0.66), v(0.0, -0.02, 0.86), 0.05, 0.03, WOOD);
                s.of(Surface::Fabric).rod(v(0.0, -0.13, 0.36), v(0.0, -0.12, -0.12), 0.11, 0.13, DEEP).plain().ball(v(0.0, -0.05, -0.26), Vec3::splat(0.1), SKIN).of(Surface::Fabric).ball(v(0.0, -0.02, -0.24), v(0.11, 0.1, 0.12), DARK).glow(1.6).both(|s| { s.ball(v(0.04, -0.04, -0.35), v(0.035, 0.03, 0.02), MINT); });
                s.of(Surface::Grime).both(|s| { s.rod(v(0.22, -0.16, 0.1), v(0.22, -0.15, -0.4), 0.03, 0.025, STEEL).rod(v(0.08, -0.15, -0.3), v(0.36, -0.15, -0.26), 0.016, 0.012, BRASS); });
                // The beak on the bow.
                s.of(Surface::Grime).rod(v(0.0, 0.0, -0.62), v(0.0, -0.08, -0.98), 0.09, 0.004, BRASS);
            });
            for side in [1.0, -1.0f32] {
                r.part(v(0.05 * side, 0.03, -0.1), Flap(side, 2.6), move |s| {
                    s.of(Surface::Planks).rod(Vec3::ZERO, v(0.62 * side, 0.12, -0.26), 0.026, 0.02, WOOD).rod(v(0.62 * side, 0.12, -0.26), v(1.3 * side, 0.02, 0.12), 0.02, 0.01, WOOD).of(Surface::Fabric);
                    s.plate(&[v(0.0, 0.0, -0.02), v(0.62 * side, 0.12, -0.24), v(0.58 * side, 0.05, 0.36), v(0.0, -0.02, 0.44)], CANVAS);
                    for i in 0..4 { let k = i as f32 / 4.0; let a = v(0.62 * side, 0.12, -0.24).lerp(v(1.3 * side, 0.02, 0.12), k); let b = v(0.62 * side, 0.12, -0.24).lerp(v(1.3 * side, 0.02, 0.12), k + 0.24); s.plate(&[a, b, b + v(0.04 * side, -0.04, 0.42 - k * 0.2), a + v(0.0, -0.05, 0.54 - k * 0.22)], if i % 2 == 0 { CANVAS } else { PATCH }); }
                });
                r.team(v(0.05 * side, 0.03, -0.1), Flap(side, 2.6), move |s| { s.of(Surface::Fabric).plate(&[v(0.2 * side, 0.055, -0.08), v(0.44 * side, 0.105, -0.16), v(0.42 * side, 0.075, 0.34), v(0.19 * side, 0.03, 0.4)], Vec3::ONE).plate(&[v(1.1 * side, 0.065, 0.02), v(1.3 * side, 0.03, 0.13), v(1.33 * side, 0.0, 0.42), v(1.14 * side, 0.02, 0.36)], Vec3::ONE); });
            }
            r.part(v(0.0, 0.0, 0.8), Tail(0.7, 0.05), |s| { s.of(Surface::Fabric).plate(&[v(0.0, 0.0, -0.1), v(0.26, 0.02, 0.36), v(0.08, 0.0, 0.3), v(0.0, 0.02, 0.44), v(-0.08, 0.0, 0.3), v(-0.26, 0.02, 0.36)], PATCH); });
        }
        Kind::Thunderhead => {
            r.part(v(0.0, 0.62, 0.0), Breathe(0.015), |s| balloon(s, Vec3::ZERO, v(0.56, 0.5, 1.15), 8));
            r.body(|s| {
                s.of(Surface::Planks).block(v(0.0, -0.02, 0.35), v(0.36, 0.2, 0.62), WOOD).block(v(0.0, 0.1, 0.35), v(0.42, 0.04, 0.7), BRASS);
                for (x, z) in [(0.3, -0.5), (-0.3, -0.5), (0.3, 0.6), (-0.3, 0.6)] { rope(s, v(x, 0.24, z), v(x * 0.4, -0.12, z * 0.5)); }
                s.of(Surface::Fabric).both(|s| { s.plate(&[v(0.1, 0.72, 0.9), v(0.72, 0.9, 1.35), v(0.66, 0.7, 1.45), v(0.1, 0.56, 1.1)], PATCH); }).plate(&[v(0.0, 0.9, 0.85), v(0.0, 1.42, 1.34), v(0.0, 1.22, 1.46), v(0.0, 0.7, 1.12)], PATCH);
                lamp(s, v(0.0, 0.04, 0.02), 0.07);
            });
            // The cloud under it, never quite still.
            for (i, (x, z, big)) in [(0.0, -0.36, 0.3), (0.26, -0.1, 0.26), (-0.26, -0.12, 0.27), (0.12, 0.16, 0.24), (-0.14, 0.2, 0.25), (0.0, -0.05, 0.34)].into_iter().enumerate() {
                r.part(v(x, -0.36, z), Swell(0.18 + i as f32 * 0.02), move |s| { s.of(Surface::Foliage).ball(Vec3::ZERO, v(big, big * 0.72, big), CLOUD * (0.7 + (i % 3) as f32 * 0.14)); });
            }
            r.part(v(0.0, -0.44, -0.05), Swell(0.6), |s| { s.glow(2.0).ball(Vec3::ZERO, v(0.3, 0.14, 0.34), SPARK); });
            r.part(v(0.0, 0.58, 1.28), Mill(9.0), |s| screw(s, 0.36, 3));
            r.team(v(0.0, 0.62, 0.0), Breathe(0.015), |s| { s.of(Surface::Fabric).ring(v(0.0, 0.0, -0.42), Vec3::Z, 0.5, 0.05, Vec3::ONE).ring(v(0.0, 0.0, 0.46), Vec3::Z, 0.49, 0.05, Vec3::ONE).ball(v(0.0, 0.0, -1.02), v(0.26, 0.24, 0.2), Vec3::ONE); });
        }
        Kind::Clipper => {
            r.body(|s| {
                boat(s, v(0.0, 0.1, 0.0), 0.62, 0.62, 3.1);
                cabin(s, v(0.0, 0.1, 1.0), v(0.86, 0.5, 0.7), v(0.0, 0.26, 0.0));
                s.of(Surface::Planks).rod(v(0.0, 0.0, -0.7), v(0.0, 1.0, -0.66), 0.05, 0.04, WOOD).rod(v(0.0, 0.0, 0.42), v(0.0, 1.0, 0.44), 0.05, 0.04, WOOD);
                // A lady on the bow, in brass.
                s.of(Surface::Grime).rod(v(0.0, 0.02, -1.58), v(0.0, 0.36, -1.84), 0.1, 0.06, BRASS).ball(v(0.0, 0.42, -1.9), Vec3::splat(0.075), BRASS).both(|s| { s.plate(&[v(0.04, 0.26, -1.7), v(0.42, 0.5, -1.5), v(0.32, 0.26, -1.42)], BRASS); });
                s.glow(1.8).both(|s| { for i in 0..5 { s.ball(v(0.625, 0.0, -0.9 + i as f32 * 0.36), v(0.02, 0.05, 0.05), LAMP); } });
                for (x, z) in [(0.55, -1.0), (-0.55, -1.0), (0.6, 0.0), (-0.6, 0.0), (0.55, 1.0), (-0.55, 1.0f32)] { rope(s, v(x, 0.12, z), v(x * 0.7, 0.86, z * 0.86)); }
                lamp(s, v(0.0, 0.5, -1.46), 0.09); lamp(s, v(0.0, 0.3, 1.66), 0.1);
            });
            r.pair(v(0.0, -0.14, 0.0), |side| Gun(0.14, side), |s| { for i in 0..4 { let z = -0.66 + i as f32 * 0.4; s.of(Surface::Grime).rod(v(0.5, 0.0, z), v(0.84, 0.02, z - 0.06), 0.07, 0.055, BRASS).rod(v(0.82, 0.02, z - 0.055), v(0.88, 0.02, z - 0.065), 0.075, 0.075, DARK); } });
            r.part(v(0.0, 1.28, -0.72), Breathe(0.012), |s| balloon(s, Vec3::ZERO, v(0.62, 0.56, 0.86), 8));
            r.part(v(0.0, 1.32, 0.62), Breathe(0.014), |s| balloon(s, Vec3::ZERO, v(0.66, 0.6, 0.92), 8));
            r.pair(v(0.7, 0.18, 1.2), |side| Mill(8.0 * side), |s| screw(s, 0.4, 4));
            for side in [1.0, -1.0f32] { r.part(v(0.6 * side, 0.1, 0.1), Flap(side, 1.2), move |s| { s.of(Surface::Planks).rod(Vec3::ZERO, v(1.0 * side, 0.2, -0.2), 0.03, 0.015, WOOD).rod(Vec3::ZERO, v(0.94 * side, 0.12, 0.42), 0.025, 0.015, WOOD).of(Surface::Fabric).plate(&[v(0.04 * side, 0.0, -0.02), v(1.0 * side, 0.2, -0.2), v(0.94 * side, 0.12, 0.42), v(0.04 * side, 0.0, 0.6)], CANVAS); }); r.team(v(0.6 * side, 0.1, 0.1), Flap(side, 1.2), move |s| { s.of(Surface::Fabric).plate(&[v(0.5 * side, 0.115, -0.1), v(0.76 * side, 0.165, -0.15), v(0.72 * side, 0.11, 0.46), v(0.48 * side, 0.075, 0.5)], Vec3::ONE); }); }
            r.team(v(0.0, 1.28, -0.72), Breathe(0.012), |s| { s.of(Surface::Fabric).ring(v(0.0, 0.0, 0.0), Vec3::Z, 0.6, 0.06, Vec3::ONE).ball(v(0.0, 0.0, -0.72), v(0.34, 0.3, 0.2), Vec3::ONE); });
            r.team(v(0.0, 1.32, 0.62), Breathe(0.014), |s| { s.of(Surface::Fabric).ring(v(0.0, 0.0, 0.0), Vec3::Z, 0.64, 0.06, Vec3::ONE); });
            r.team(v(0.0, 0.9, 1.5), Tail(0.7, 0.12), |s| { pennant(s, 0.7); s.rod(v(0.0, 0.05, 0.0), v(0.0, -0.8, 0.0), 0.02, 0.02, Vec3::ONE); });
        }
        Kind::Anchorage => {
            r.body(|s| {
                deck(s, 2.4);
                cabin(s, v(0.0, 0.34, 0.5), v(2.4, 1.3, 1.9), v(0.0, 0.85, 0.0));
                cabin(s, v(-1.3, 0.34, -0.9), v(1.0, 0.8, 1.0), v(0.0, 0.45, 0.0));
                // Stairs, barrels, washing on a line.
                for i in 0..4 { s.of(Surface::Planks).block(v(0.75, 0.4 + i as f32 * 0.13, -1.2 + i as f32 * 0.17), v(0.8, 0.1, 0.18), WOOD); }
                for (x, z) in [(1.75, -0.6), (1.9, -0.15), (1.72, 0.3)] { s.of(Surface::Planks).rod(v(x, 0.35, z), v(x, 0.85, z), 0.2, 0.18, DARK).of(Surface::Grime).ring(v(x, 0.5, z), Vec3::Y, 0.2, 0.02, BRASS).ring(v(x, 0.72, z), Vec3::Y, 0.195, 0.02, BRASS); }
                rope(s, v(-2.1, 1.5, 1.9), v(2.1, 1.5, 1.9));
                s.of(Surface::Planks).both(|s| { s.rod(v(2.1, 0.3, 1.9), v(2.1, 1.6, 1.9), 0.06, 0.05, WOOD).rod(v(1.1, 1.4, -0.6), v(1.1, 2.9, -0.6), 0.07, 0.05, WOOD); });
                for i in 0..5 { let x = i as f32 * 0.7 - 1.4; s.of(Surface::Fabric).plate(&[v(x - 0.2, 1.5, 1.9), v(x + 0.2, 1.5, 1.9), v(x + 0.18, 1.02, 1.94), v(x - 0.18, 1.06, 1.94)], [CANVAS, PATCH, DEEP, CANVAS, PATCH][i]); }
                for (x, z) in [(1.5, 1.6), (-1.5, 1.6), (1.5, -1.6), (-1.5, -1.6f32)] { rope(s, v(x * 1.35, 0.8, z * 1.3), v(x * 0.4, 3.6, z * 0.4)); }
            });
            r.part(v(0.0, 4.5, 0.2), Breathe(0.014), |s| { balloon(s, Vec3::ZERO, v(1.45, 1.2, 1.45), 12); });
            r.part(v(0.0, 3.0, 0.2), Flame(0.4), |s| { s.glow(2.8).ball(v(0.0, 0.0, 0.0), v(0.13, 0.26, 0.13), LAMP); });
            r.part(v(0.0, 1.5, 1.62), Mill(1.2), |s| screw(s, 0.55, 4));
            r.team(v(0.0, 4.5, 0.2), Breathe(0.014), |s| { s.of(Surface::Fabric).ring(v(0.0, 0.0, 0.0), Vec3::Y, 1.43, 0.13, Vec3::ONE).ball(v(0.0, 0.98, 0.0), v(0.72, 0.26, 0.72), Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 0.37, -2.28), v(4.4, 0.07, 0.1), Vec3::ONE).block(v(0.0, 0.37, 2.28), v(4.4, 0.07, 0.1), Vec3::ONE).both(|s| { s.block(v(2.28, 0.37, 0.0), v(0.1, 0.07, 4.4), Vec3::ONE); }); });
            for side in [1.0, -1.0f32] { r.team(v(1.1 * side, 2.9, -0.6), Tail(0.6, 0.12), |s| pennant(s, 0.7)); }
        }
        Kind::Mast => {
            r.body(|s| {
                deck(s, 0.92);
                s.of(Surface::Planks).rod(v(0.0, 0.3, 0.0), v(0.0, 3.1, 0.05), 0.09, 0.045, WOOD).rod(v(-0.6, 2.2, 0.0), v(0.6, 2.2, 0.0), 0.035, 0.035, WOOD).rod(v(0.0, 1.5, 0.0), v(0.0, 1.55, 0.0), 0.3, 0.34, WOOD).of(Surface::Grime).ring(v(0.0, 1.72, 0.0), Vec3::Y, 0.34, 0.02, BRASS);
                for (x, z) in [(0.8, 0.8), (-0.8, 0.8), (0.8, -0.8), (-0.8, -0.8f32)] { rope(s, v(x, 0.8, z), v(0.0, 2.7, 0.03)); }
                lamp(s, v(0.56, 2.0, 0.0), 0.08); lamp(s, v(-0.56, 2.0, 0.0), 0.08);
                s.of(Surface::Planks).block(v(0.4, 0.5, 0.45), v(0.36, 0.34, 0.36), PATCH).block(v(-0.42, 0.46, 0.4), v(0.3, 0.26, 0.4), WOOD);
            });
            r.part(v(0.0, 2.18, 0.0), Sail(1.4), |s| { s.of(Surface::Fabric).plate(&[v(-0.55, 0.0, 0.0), v(0.55, 0.0, 0.0), v(0.5, -0.6, 0.1), v(0.0, -0.66, 0.22), v(-0.5, -0.6, 0.1)], CANVAS).plate(&[v(0.55, 0.0, -0.01), v(-0.55, 0.0, -0.01), v(-0.5, -0.6, 0.09), v(0.0, -0.66, 0.2), v(0.5, -0.6, 0.09)], CANVAS); });
            r.team(v(0.0, 3.08, 0.05), Tail(0.7, 0.14), |s| pennant(s, 1.0));
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.4, 0.0), Vec3::Y, 0.5, 0.05, Vec3::ONE); });
        }
        Kind::Bellows => {
            r.body(|s| {
                deck(s, 1.42);
                s.glow(0.7).ball(v(0.0, 0.34, 0.0), v(0.85, 0.06, 0.85), v(0.08, 0.6, 0.2)).glow(1.7).ring(v(0.0, 0.4, 0.0), Vec3::Y, 0.72, 0.02, v(0.35, 1.0, 0.45)).ring(v(0.0, 0.41, 0.0), Vec3::Y, 0.58, 0.016, v(0.35, 1.0, 0.45)).of(Surface::Grime).ring(v(0.0, 0.4, 0.0), Vec3::Y, 0.9, 0.09, BRASS);
                s.of(Surface::Planks).both(|s| { s.rod(v(0.85, 0.35, 0.55), v(0.5, 1.9, 0.3), 0.07, 0.06, WOOD).rod(v(0.85, 0.35, -0.55), v(0.5, 1.9, -0.3), 0.07, 0.06, WOOD); }).block(v(0.0, 1.92, 0.0), v(1.2, 0.1, 0.8), WOOD);
                s.of(Surface::Grime).rod(v(0.0, 1.9, 0.0), v(0.0, 2.3, 0.0), 0.12, 0.1, BRASS).rod(v(0.0, 2.25, 0.0), v(0.8, 2.1, 0.0), 0.09, 0.09, BRASS).rod(v(0.8, 2.1, 0.0), v(1.05, 1.0, 0.0), 0.09, 0.09, BRASS).ball(v(1.05, 0.8, 0.0), v(0.26, 0.4, 0.26), BRASS).glow(1.6).ball(v(1.05, 0.85, -0.24), v(0.09, 0.14, 0.04), v(0.35, 1.0, 0.45));
            });
            r.part(v(0.0, 1.1, 0.0), Breathe(0.2), |s| { for i in 0..5 { let y = i as f32 * 0.2 - 0.4; s.of(Surface::Fabric).rod(v(0.0, y - 0.1, 0.0), v(0.0, y, 0.0), 0.32, 0.5, PATCH).rod(v(0.0, y, 0.0), v(0.0, y + 0.1, 0.0), 0.5, 0.32, PATCH * 0.8); } });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.46, 0.0), Vec3::Y, 1.02, 0.05, Vec3::ONE).block(v(0.0, 2.0, 0.0), v(1.0, 0.06, 0.6), Vec3::ONE); });
        }
        Kind::Boltmast => {
            r.body(|s| {
                deck(s, 0.92);
                s.of(Surface::Planks).rod(v(0.0, 0.3, 0.0), v(0.0, 1.5, 0.0), 0.16, 0.11, WOOD).both(|s| { s.rod(v(0.6, 0.35, 0.3), v(0.0, 1.1, 0.0), 0.05, 0.05, WOOD).rod(v(0.5, 0.35, -0.4), v(0.0, 1.0, 0.0), 0.05, 0.05, WOOD); });
                for i in 0..5 { s.of(Surface::Planks).rod(v(-0.5 + i as f32 * 0.09, 0.4, 0.5), v(-0.5 + i as f32 * 0.09, 1.1, 0.62), 0.02, 0.018, WOOD); }
            });
            r.part(v(0.0, 1.66, 0.0), Gun(0.3, 0.0), |s| {
                s.of(Surface::Grime).ball(v(0.0, -0.08, 0.05), v(0.16, 0.13, 0.16), BRASS).of(Surface::Planks).block(v(0.0, 0.06, 0.0), v(0.13, 0.12, 1.2), WOOD).both(|s| { s.rod(v(0.05, 0.09, -0.46), v(0.72, 0.12, -0.2), 0.055, 0.025, WOOD).of(Surface::Fabric).rod(v(0.71, 0.12, -0.2), v(0.0, 0.14, 0.4), 0.014, 0.014, ROPE).of(Surface::Planks); });
                s.of(Surface::Grime).rod(v(0.0, 0.16, 0.4), v(0.0, 0.16, -0.8), 0.026, 0.026, STEEL).rod(v(0.0, 0.16, -0.78), v(0.0, 0.16, -1.02), 0.065, 0.003, STEEL).both(|s| { s.ring(v(0.13, 0.02, 0.46), Vec3::X, 0.13, 0.022, BRASS); });
                s.glow(2.6).ball(v(0.0, 0.26, 0.1), Vec3::splat(0.05), LAMP);
            });
            r.team(v(0.0, 1.66, 0.0), Gun(0.3, 0.0), |s| { s.both(|s| { s.block(v(0.075, 0.06, 0.0), v(0.02, 0.09, 0.9), Vec3::ONE); }); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.4, 0.0), Vec3::Y, 0.5, 0.05, Vec3::ONE).ring(v(0.0, 1.36, 0.0), Vec3::Y, 0.15, 0.03, Vec3::ONE); });
        }
        other => {
            r.body(move |s| {
                deck(s, 1.42);
                match other {
                    Kind::Deck => {
                        cabin(s, v(-0.75, 0.34, 0.45), v(0.8, 0.8, 1.2), v(0.0, 0.4, 0.0));
                        // Slipway with a skiff half built, and a pen for the boars.
                        boat(s, v(0.55, 0.92, 0.35), 0.24, 0.24, 1.3); s.of(Surface::Planks).both(|s| { s.rod(v(0.1, 0.35, 0.8), v(0.35, 0.7, 0.8), 0.04, 0.04, DARK); }).rod(v(0.55, 0.9, 0.25), v(0.55, 1.9, 0.3), 0.03, 0.02, WOOD).rod(v(0.2, 0.35, 0.85), v(0.45, 0.72, 0.85), 0.04, 0.04, DARK).rod(v(0.9, 0.35, 0.85), v(0.65, 0.72, 0.85), 0.04, 0.04, DARK);
                        for i in 0..5 { let x = i as f32 * 0.5 - 1.0; s.of(Surface::Planks).rod(v(x, 0.3, -1.05), v(x, 0.8, -1.05), 0.045, 0.04, WOOD); } s.rod(v(-1.05, 0.68, -1.05), v(1.05, 0.68, -1.05), 0.03, 0.03, WOOD).rod(v(-1.05, 0.5, -1.05), v(1.05, 0.5, -1.05), 0.03, 0.03, WOOD);
                    }
                    Kind::Charthouse => {
                        s.of(Surface::Planks).rod(v(0.0, 0.34, 0.1), v(0.0, 1.35, 0.1), 0.95, 0.9, WOOD).of(Surface::Grime).ring(v(0.0, 1.35, 0.1), Vec3::Y, 0.92, 0.05, BRASS).ball(v(0.0, 1.36, 0.1), v(0.88, 0.8, 0.88), DEEP);
                        s.glow(1.7); for (_, w) in around(7) { s.ball(w * 0.93 + v(0.0, 0.92, 0.1), v(0.1, 0.13, 0.1), LAMP); }
                        s.at = Transform::from_xyz(0.0, 1.8, -0.1).with_rotation(Quat::from_rotation_x(0.6)); s.of(Surface::Grime).rod(v(0.0, 0.0, 0.3), v(0.0, 0.0, -0.8), 0.14, 0.18, BRASS).rod(v(0.0, 0.0, -0.8), v(0.0, 0.0, -1.2), 0.21, 0.21, BRASS).glow(1.6).ball(v(0.0, 0.0, -1.2), v(0.17, 0.17, 0.03), MINT); s.at = Transform::IDENTITY;
                    }
                    Kind::Loft => {
                        cabin(s, v(0.0, 0.34, 0.1), v(1.5, 1.0, 1.5), v(0.0, 0.8, 0.0));
                        for i in 0..3 { let z = i as f32 * 0.5 - 0.4; s.of(Surface::Planks).rod(v(-0.95, 1.9, z), v(0.95, 1.9, z), 0.03, 0.03, WOOD).of(Surface::Fabric).both(|s| { s.plate(&[v(0.95, 1.9, z), v(0.6, 1.9, z), v(0.72, 0.7, z + 0.08), v(1.0, 0.85, z + 0.08)], [CANVAS, PATCH, CANVAS][i]); }); }
                        s.of(Surface::Grime).rod(v(0.75, 0.35, -1.1), v(1.0, 1.6, -0.9), 0.02, 0.035, STEEL).ring(v(1.01, 1.66, -0.89), Vec3::Z, 0.06, 0.02, STEEL);
                    }
                    Kind::Powder => {
                        s.of(Surface::Stone).rod(v(0.0, 0.34, 0.2), v(0.0, 1.4, 0.2), 0.95, 0.8, CLOUD).of(Surface::Tiles).rod(v(0.0, 1.4, 0.2), v(0.0, 2.1, 0.2), 1.0, 0.12, DEEP).of(Surface::Grime).rod(v(0.0, 2.05, 0.2), v(0.0, 2.6, 0.2), 0.05, 0.03, BRASS).glow(1.8).ball(v(0.0, 0.9, -0.66), v(0.16, 0.24, 0.05), LAMP);
                        for (x, z) in [(0.95, -0.9), (0.6, -1.05), (-0.95, -0.85), (-0.7, -1.1)] { s.of(Surface::Fabric).rod(v(x, 0.35, z), v(x, 0.95, z), 0.12, 0.12, if x > 0.8 || x < -0.8 { PATCH } else { DEEP }).rod(v(x, 0.95, z), v(x, 1.2, z), 0.13, 0.005, BRASS); }
                    }
                    Kind::Nest => {
                        s.of(Surface::Planks).rod(v(0.0, 0.3, 0.0), v(0.0, 2.7, 0.0), 0.16, 0.12, WOOD);
                        for (i, y) in [1.1f32, 1.8, 2.5].into_iter().enumerate() { let r = 0.95 - i as f32 * 0.18; s.of(Surface::Planks).rod(v(0.0, y, 0.0), v(0.0, y + 0.07, 0.0), r, r * 1.05, if i % 2 == 0 { WOOD } else { DARK }).of(Surface::Grime).ring(v(0.0, y + 0.3, 0.0), Vec3::Y, r, 0.022, BRASS); for (_, w) in around(8) { s.rod(w * r + v(0.0, y, 0.0), w * r + v(0.0, y + 0.3, 0.0), 0.02, 0.02, BRASS); } }
                        for i in 0..9 { let y = 0.45 + i as f32 * 0.24; s.of(Surface::Planks).rod(v(-0.13, y, -0.24), v(0.13, y, -0.24), 0.018, 0.018, WOOD); } s.both(|s| { s.rod(v(0.13, 0.3, -0.24), v(0.13, 2.6, -0.24), 0.02, 0.02, WOOD); });
                        lamp(s, v(0.55, 2.86, 0.0), 0.08);
                    }
                    _ => {
                        // WEATHERHOUSE: two doors, and a third one.
                        cabin(s, v(0.0, 0.34, 0.2), v(1.7, 1.2, 1.2), v(0.0, 0.75, 0.0));
                        for (x, c) in [(-0.52, LAMP), (0.0, SPARK), (0.52, MINT)] { s.glow(1.5).block(v(x, 0.72, -0.42), v(0.3, 0.62, 0.03), c).gem(v(x, 1.03, -0.42), v(0.15, 0.17, 0.02), c).of(Surface::Planks).block(v(x, 0.4, -0.56), v(0.36, 0.06, 0.3), DARK); s.of(Surface::Fabric).rod(v(x, 0.44, -0.6), v(x, 0.72, -0.6), 0.09, 0.04, if x < 0.0 { PATCH } else { DEEP }).plain().ball(v(x, 0.78, -0.6), Vec3::splat(0.06), SKIN); }
                        s.of(Surface::Grime).rod(v(0.0, 2.1, 0.2), v(0.0, 2.8, 0.2), 0.035, 0.03, BRASS);
                    }
                }
            });
            match other {
                Kind::Nest => { r.part(v(0.0, 3.2, 0.0), Breathe(0.02), |s| balloon(s, Vec3::ZERO, v(0.5, 0.48, 0.5), 8)); }
                Kind::Weatherhouse => {
                    r.part(v(0.0, 2.72, 0.2), Spin(2.4), |s| { for (_, w) in around(3) { s.of(Surface::Grime).rod(Vec3::ZERO, w * 0.5, 0.018, 0.018, BRASS).ball(w * 0.54, Vec3::splat(0.09), BRASS); } });
                    for (i, x) in [0.35f32, -0.3, 0.05].into_iter().enumerate() { r.part(v(x, 3.15 + i as f32 * 0.06, 0.2 + x * 0.4), Float(0.06), move |s| { s.of(Surface::Foliage).ball(Vec3::ZERO, v(0.36, 0.2, 0.3), CLOUD * 1.2); }); }
                }
                Kind::Loft => { r.part(v(0.0, 1.0, -0.86), Mill(1.0), |s| { s.of(Surface::Planks).ring(Vec3::ZERO, Vec3::Z, 0.32, 0.035, WOOD); for i in 0..3 { let t = i as f32 * TAU / 6.0; let w = v(t.cos(), t.sin(), 0.0) * 0.32; s.rod(w, -w, 0.018, 0.018, WOOD); } }); }
                Kind::Powder => { r.part(v(0.0, 2.6, 0.2), Mill(1.6), |s| { for i in 0..4 { let was = s.at; s.at = was * Transform::from_rotation(Quat::from_rotation_z(i as f32 * TAU / 4.0)); vane(s, 0.75, 0.2); s.at = was; } }); }
                _ => {}
            }
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 0.37, -1.34), v(2.5, 0.06, 0.07), Vec3::ONE).block(v(0.0, 0.37, 1.34), v(2.5, 0.06, 0.07), Vec3::ONE).both(|s| { s.block(v(1.34, 0.37, 0.0), v(0.07, 0.06, 2.5), Vec3::ONE); }); });
            r.part(v(1.25, 0.6, 1.25), Still, |s| { s.of(Surface::Planks).rod(Vec3::ZERO, v(0.0, 1.8, 0.0), 0.04, 0.025, WOOD); });
            r.team(v(1.25, 2.38, 1.25), Tail(0.6, 0.13), |s| pennant(s, 0.7));
        }
    }
}
