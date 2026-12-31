//! Iron Town's robot for any arcade game: its shapes, and how it runs, leaps, slides and waves.
//!
//! [`shapes`] once, then [`draw`] with a [`Stance`] each frame. The casing and the lights take the
//! player's own color.

use crate::{
    easel::{Easel, Paint, Sculpt},
    prelude::*,
};
use oz_core::{
    model::{BlockModel, Paint as Ink},
    robot::{self, ARM, HIP, NECK, SHOULDER, THIGH, face},
};
use std::f32::consts::PI;

/// Stand-ins for the casing and the lights, which are drawn apart in the player's color.
const CASING: Ink = Ink::Bone;
const LIGHT: Ink = Ink::White;
const SKINS: [[&str; 3]; 7] = [
    ["robot hips", "robot hips c", "robot hips l"],
    ["robot thigh", "robot thigh c", "robot thigh l"],
    ["robot shin", "robot shin c", "robot shin l"],
    ["robot torso", "robot torso c", "robot torso l"],
    ["robot head", "robot head c", "robot head l"],
    ["robot arm", "robot arm c", "robot arm l"],
    ["robot hand", "robot hand c", "robot hand l"],
];
const FACES: [&str; face::COUNT] = ["robot smile", "robot angry", "robot hurt", "robot dead", "robot blink", "robot dizzy"];

pub enum Piece {
    Hips,
    Thigh,
    Shin,
    Torso,
    Head,
    Arm,
    Hand,
}

pub fn shapes(easel: &mut Easel) {
    let models = [
        robot::hips_model(LIGHT),
        robot::thigh_model(CASING),
        robot::shin_model(LIGHT),
        robot::torso_model(CASING, LIGHT),
        robot::head_model(CASING, LIGHT).merged(&robot::aerial_model(LIGHT), robot::AERIAL.to_array()),
        robot::upper_arm_model(CASING),
        robot::forearm_model(CASING, LIGHT),
    ];
    let make = |easel: &mut Easel, name: &'static str, m: &BlockModel, which: &dyn Fn(Ink) -> bool| {
        let mut s = Sculpt::new();
        // (Thin plates stand a hair out of what they lie on.)
        let mut parts: Vec<_> = m.parts.iter().filter(|p| which(p.paint)).copied().collect();
        for p in &mut parts {
            p.size += Vec3::splat(p.size.min_element().min(0.02) * 0.02);
        }
        s.parts(&parts);
        easel.shape(name, s);
    };
    for (m, names) in models.iter().zip(SKINS) {
        make(easel, names[0], m, &|p| p != CASING && p != LIGHT);
        // White, so a tint is the color itself.
        let mut white = m.clone();
        white.parts.iter_mut().filter(|p| p.paint == CASING).for_each(|p| p.paint = Ink::Shell);
        make(easel, names[1], &white, &|p| p == Ink::Shell);
        make(easel, names[2], m, &|p| p == LIGHT);
    }
    for (f, name) in FACES.into_iter().enumerate() {
        make(easel, name, &robot::face_model(f), &|_| true);
    }
}

/// How the joints stand. Angles are around X: forward is positive for legs and arms.
#[derive(Clone, Copy, Debug)]
pub struct Stance {
    pub hip: f32,
    /// The whole robot, tipped over around its hips.
    pub tip: f32,
    pub lean: f32,
    pub twist: f32,
    /// Thigh and shin, left then right.
    pub legs: [(f32, f32); 2],
    /// Upper arm forward, out to the side, and the elbow's bend.
    pub arms: [(f32, f32, f32); 2],
    pub nod: f32,
    pub face: usize,
}

impl Default for Stance {
    fn default() -> Self {
        Self { hip: HIP, tip: 0.0, lean: 0.0, twist: 0.0, legs: [(0.0, 0.0); 2], arms: [(0.0, 0.12, 0.2); 2], nod: 0.0, face: face::SMILE }
    }
}

impl Stance {
    /// Running: `p` turns once in two steps, `k` is 0 standing and 1 at full speed.
    pub fn run(p: f32, k: f32) -> Self {
        let swing = p.sin();
        let side = |i: usize| {
            let sign = if i == 0 { 1.0 } else { -1.0 };
            let lift = (p - 1.2 + i as f32 * PI).sin().max(0.0);
            (swing * sign, lift)
        };
        Self {
            hip: HIP - p.cos().abs() * 0.06 * k + 0.02 * k,
            lean: -0.24 * k,
            twist: swing * 0.16 * k,
            legs: [0, 1].map(|i| {
                let (s, lift) = side(i);
                ((s * 0.85 + 0.12) * k, -lift * 1.35 * k)
            }),
            arms: [0, 1].map(|i| {
                let (s, _) = side(i);
                (-s * 0.95 * k, 0.12, 0.2 + (1.15 + 0.3 * -s) * k)
            }),
            nod: 0.18 * k,
            ..default()
        }
    }
    pub fn leap(rising: bool) -> Self {
        Self { lean: -0.2, legs: if rising { [(1.15, -0.7), (-0.6, -0.5)] } else { [(0.7, -0.35), (-0.15, -0.8)] }, arms: [(-0.9, 0.7, 0.5), (1.9, 0.5, 0.5)], nod: 0.1, ..default() }
    }
    pub fn slide() -> Self {
        Self { hip: 0.26, lean: 0.75, legs: [(1.45, -0.1), (1.75, -0.75)], arms: [(-1.1, 0.5, 0.1), (0.9, 0.4, 0.6)], nod: -0.5, ..default() }
    }
    pub fn hang(kick: f32) -> Self {
        Self { legs: [(0.2 + kick * 0.4, -0.5), (0.1 - kick * 0.4, -0.6)], arms: [(2.9, 0.05, 0.15); 2], nod: 0.4, face: face::HURT, ..default() }
    }
    pub fn fall(t: f32) -> Self {
        Self { tip: 0.3, legs: [(0.6 + (t * 9.0).sin() * 0.5, -0.8), (0.2 - (t * 9.0).sin() * 0.5, -0.9)], arms: [(2.4 + (t * 13.0).sin() * 0.6, 0.6, 0.3), (2.4 - (t * 13.0).sin() * 0.6, 0.6, 0.3)], face: face::HURT, ..default() }
    }
    pub fn wave(t: f32) -> Self {
        Self { hip: HIP - (t * 5.0).sin().abs() * 0.02, arms: [(0.0, 0.12, 0.2), (2.6, 0.45 + (t * 7.0).sin() * 0.25, 0.4)], ..default() }
    }
}

/// One loose piece, for hands seen by their owner.
pub fn piece(easel: &mut Easel, piece: Piece, at: Transform, color: Vec3, shadow: bool) {
    let [rest, casing, light] = SKINS[piece as usize];
    let shine = color.lerp(Vec3::ONE, 0.15) * 1.5;
    let mut put = |name, paint| if shadow { easel.put(name, at, paint) } else { easel.put_light(name, at, paint) };
    // (Its dark parts would be lost against a dark town.)
    put(rest, Paint::Tint(Vec3::splat(1.8)));
    if matches!(casing, "robot thigh c" | "robot torso c" | "robot head c" | "robot arm c" | "robot hand c") {
        // (The casing's own paint is a dull green: this takes it out again.)
        put(casing, Paint::Tint((color * 0.85 + 0.06) * Vec3::new(24.0, 6.8, 7.9)));
    }
    if !matches!(light, "robot thigh l" | "robot arm l") {
        put(light, Paint::Light(shine));
    }
}

/// The top of its head when it stands like that, for hats. Looks along -Z.
pub fn crown(place: Transform, s: &Stance) -> Transform {
    let x = Quat::from_rotation_x;
    place * Transform::from_xyz(0.0, s.hip, 0.0).with_rotation(x(s.tip)) * Transform::from_xyz(0.0, 0.06, 0.0).with_rotation(x(s.lean) * Quat::from_rotation_y(s.twist)) * Transform::from_xyz(0.0, NECK, 0.0).with_rotation(Quat::from_rotation_y(-s.twist) * x(s.nod)) * Transform::from_xyz(0.0, HEAD_TALL, 0.0)
}
/// From the neck to the top of the head.
const HEAD_TALL: f32 = 0.40;

/// Draws it with its feet at `place`; gives back where its hands are, left then right.
pub fn draw(easel: &mut Easel, place: Transform, s: &Stance, color: Vec3) -> [Transform; 2] {
    let x = Quat::from_rotation_x;
    let hips = place * Transform::from_xyz(0.0, s.hip, 0.0).with_rotation(x(s.tip));
    piece(easel, Piece::Hips, hips, color, true);
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        let thigh = hips * Transform::from_xyz(0.12 * side, -0.02, 0.0).with_rotation(x(s.legs[i].0));
        piece(easel, Piece::Thigh, thigh, color, true);
        piece(easel, Piece::Shin, thigh * Transform::from_xyz(0.0, -THIGH, 0.0).with_rotation(x(s.legs[i].1)), color, true);
    }
    let torso = hips * Transform::from_xyz(0.0, 0.06, 0.0).with_rotation(x(s.lean) * Quat::from_rotation_y(s.twist));
    piece(easel, Piece::Torso, torso, color, true);
    let head = torso * Transform::from_xyz(0.0, NECK, 0.0).with_rotation(Quat::from_rotation_y(-s.twist) * x(s.nod));
    piece(easel, Piece::Head, head, color, true);
    easel.put_light(FACES[s.face % FACES.len()], head, Paint::Own);
    [-1.0f32, 1.0].map(|side| {
        let (up, out, bend) = s.arms[(side > 0.0) as usize];
        let arm = torso * Transform::from_xyz(0.3 * side, SHOULDER + 0.02, 0.0).with_rotation(Quat::from_rotation_z(out * side) * x(up));
        piece(easel, Piece::Arm, arm, color, true);
        let hand = arm * Transform::from_xyz(0.0, -ARM, 0.0).with_rotation(x(bend));
        piece(easel, Piece::Hand, hand, color, true);
        hand * Transform::from_xyz(0.0, -ARM - 0.05, 0.0)
    })
}
