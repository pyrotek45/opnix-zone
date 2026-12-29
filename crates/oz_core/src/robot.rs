//! The robot with a television for a head, as painted parts.
//!
//! The same robot for every game that has one (Iron Town's operators): each moves the joints its
//! own way. A part is drawn around the joint it hangs from: +Y up, -Z ahead.

use crate::model::{BlockModel, Paint};
use glam::Vec3;

pub const HIP: f32 = 0.92;
pub const THIGH: f32 = 0.42;
pub const NECK: f32 = 0.56;
pub const SHOULDER: f32 = 0.44;
/// Where the gun's grip sits relative to the shoulder line.
pub const GRIP: Vec3 = Vec3::new(0.1, -0.12, -0.36);

/// Facial expressions, in the order they are baked.
pub mod face {
    pub const SMILE: usize = 0;
    pub const ANGRY: usize = 1;
    pub const HURT: usize = 2;
    pub const DEAD: usize = 3;
    pub const BLINK: usize = 4;
    /// Knocked silly by a flash: spiral eyes and a wobbly mouth.
    pub const DIZZY: usize = 5;
    pub const COUNT: usize = 6;
}

/// Team colours for the robot's casing and plates; 2 = neutral (menus).
pub fn team_paint(team: u8) -> Paint {
    match team {
        0..=2 => [Paint::Teal, Paint::Coral, Paint::Bone][team as usize],
        solo => SOLO_PAINTS[(solo - 3) as usize % SOLO_PAINTS.len()],
    }
}

fn eye(paint: Paint, x: f32, y: f32) -> BlockModel {
    BlockModel::new().cube(paint, [x, y, -0.15], [0.036, 0.05, 0.008])
}

/// The face layer drawn on the TV screen, in neck-pivot space.
pub fn face_model(expression: usize) -> BlockModel {
    let z = -0.15;
    let pixel = |m: BlockModel, paint: Paint, x: f32, y: f32, w: f32, h: f32| m.cube(paint, [x, y, z], [w, h, 0.008]);
    let smile_mouth = |m: BlockModel, paint: Paint| {
        let m = pixel(m, paint, -0.055, 0.135, 0.024, 0.024);
        let m = pixel(m, paint, -0.028, 0.118, 0.026, 0.022);
        let m = pixel(m, paint, 0.0, 0.112, 0.03, 0.022);
        let m = pixel(m, paint, 0.028, 0.118, 0.026, 0.022);
        pixel(m, paint, 0.055, 0.135, 0.024, 0.024)
    };
    match expression {
        face::ANGRY => {
            let paint = Paint::Red;
            let m = BlockModel::new()
                .segment(paint, [-0.1, 0.235, z], [-0.03, 0.212, z], 0.02)
                .segment(paint, [0.1, 0.235, z], [0.03, 0.212, z], 0.02)
                .merged(&eye(paint, -0.06, 0.188), [0.0; 3])
                .merged(&eye(paint, 0.06, 0.188), [0.0; 3]);
            pixel(m, paint, 0.0, 0.122, 0.11, 0.02)
        }
        face::HURT => {
            let paint = Paint::Glow;
            let m = BlockModel::new()
                .segment(paint, [-0.1, 0.225, z], [-0.04, 0.2, z], 0.018)
                .segment(paint, [-0.04, 0.2, z], [-0.1, 0.175, z], 0.018)
                .segment(paint, [0.1, 0.225, z], [0.04, 0.2, z], 0.018)
                .segment(paint, [0.04, 0.2, z], [0.1, 0.175, z], 0.018);
            let m = pixel(m, paint, -0.02, 0.125, 0.012, 0.04);
            let m = pixel(m, paint, 0.02, 0.125, 0.012, 0.04);
            let m = pixel(m, paint, 0.0, 0.145, 0.04, 0.012);
            pixel(m, paint, 0.0, 0.105, 0.04, 0.012)
        }
        face::DEAD => {
            let paint = Paint::Red;
            let mut m = BlockModel::new();
            for x in [-0.065, 0.065] {
                m = m.segment(paint, [x - 0.03, 0.23, z], [x + 0.03, 0.17, z], 0.016).segment(paint, [x + 0.03, 0.23, z], [x - 0.03, 0.17, z], 0.016);
            }
            pixel(m, paint, 0.0, 0.12, 0.09, 0.016)
        }
        face::DIZZY => {
            let paint = Paint::Glow;
            let mut m = BlockModel::new();
            // Spiral eyes: a dozen short strokes winding in.
            for x in [-0.065f32, 0.065] {
                let at = |k: usize| {
                    let a = k as f32 * 0.95 * if x < 0.0 { 1.0 } else { -1.0 };
                    let r = 0.038 - k as f32 * 0.0028;
                    [x + a.cos() * r, 0.2 + a.sin() * r, z]
                };
                for k in 0..11 {
                    m = m.segment(paint, at(k), at(k + 1), 0.011);
                }
            }
            // A wavy mouth.
            for k in 0..5 {
                let x0 = -0.06 + k as f32 * 0.024;
                let y = |i: usize| 0.12 + if i.is_multiple_of(2) { 0.008 } else { -0.008 };
                m = m.segment(paint, [x0, y(k), z], [x0 + 0.024, y(k + 1), z], 0.012);
            }
            m
        }
        face::BLINK => {
            let paint = Paint::Aether;
            let m = pixel(BlockModel::new(), paint, -0.06, 0.19, 0.05, 0.012);
            let m = pixel(m, paint, 0.06, 0.19, 0.05, 0.012);
            smile_mouth(m, paint)
        }
        _ => {
            let paint = Paint::Aether;
            let m = BlockModel::new().merged(&eye(paint, -0.06, 0.2), [0.0; 3]).merged(&eye(paint, 0.06, 0.2), [0.0; 3]);
            smile_mouth(m, paint)
        }
    }
}

/// The glowing team colour: unlit, so it reads in shade, at dusk and at range.
pub fn team_light(team: u8) -> Paint {
    match team {
        0 => Paint::Aether,
        1 => Paint::Red,
        2 => Paint::Glow,
        // Everyone for themselves: a colour each, round and round.
        solo => SOLO_LIGHTS[(solo - 3) as usize % SOLO_LIGHTS.len()],
    }
}

/// The colours of players who are a side of their own.
const SOLO_LIGHTS: [Paint; 8] = [Paint::Aether, Paint::Red, Paint::Glow, Paint::Blue, Paint::Violet, Paint::Green, Paint::White, Paint::Spark];
const SOLO_PAINTS: [Paint; 8] = [Paint::Teal, Paint::Coral, Paint::Gold, Paint::Navy, Paint::Purple, Paint::Leaf, Paint::Bone, Paint::Mustard];

/// How many robots differ in color.
pub const LOOKS: usize = 3 + SOLO_LIGHTS.len();

/// Which of those a team wears.
pub fn look_of(team: u8) -> usize {
    if team < 3 { team as usize } else { 3 + (team - 3) as usize % SOLO_LIGHTS.len() }
}

pub fn head_model(team: Paint, light: Paint) -> BlockModel {
    BlockModel::new()
        .cylinder(Paint::Steel, [0.0, 0.02, 0.0], [0.09, 0.06, 0.09])
        // The set: casing, bezel, screen, and a deeper back.
        .cube(team, [0.0, 0.17, 0.0], [0.38, 0.29, 0.26])
        .cube(Paint::Dark, [0.0, 0.17, 0.11], [0.3, 0.22, 0.12])
        .cube(Paint::Dark, [0.0, 0.17, -0.131], [0.33, 0.25, 0.012])
        .cube(Paint::Screen, [0.0, 0.17, -0.138], [0.29, 0.21, 0.006])
        // Dials and a speaker grille on the right of the screen.
        .cylinder(Paint::Metal, [0.165, 0.21, -0.12], [0.03, 0.02, 0.03])
        .rotated([90.0, 0.0, 0.0])
        .cylinder(Paint::Gold, [0.165, 0.15, -0.12], [0.025, 0.02, 0.025])
        .rotated([90.0, 0.0, 0.0])
        .cube(Paint::Dark, [0.0, 0.315, 0.0], [0.12, 0.02, 0.08])
        // Team light bars down both sides of the set.
        .cube(light, [0.193, 0.17, 0.0], [0.006, 0.2, 0.18])
        .cube(light, [-0.193, 0.17, 0.0], [0.006, 0.2, 0.18])
}

/// Rabbit-ear antennae, and a team marker floating over the head, readable across the map: from
/// where they stand on the head, for they slide in under a low roof.
pub fn aerial_model(light: Paint) -> BlockModel {
    BlockModel::new()
        .segment(Paint::Metal, [-0.05, 0.0, 0.0], [-0.16, 0.19, 0.02], 0.014)
        .segment(Paint::Metal, [0.05, 0.0, 0.0], [0.15, 0.22, 0.02], 0.014)
        .shard(light, [-0.16, 0.19, 0.02], [0.035, 0.035, 0.035])
        .shard(light, [0.15, 0.22, 0.02], [0.035, 0.035, 0.035])
        .shard(light, [0.0, 0.35, 0.0], [0.035, 0.045, 0.035])
}
/// Where the antennae stand, from the neck.
pub const AERIAL: Vec3 = Vec3::new(0.0, 0.31, 0.0);

pub fn torso_model(team: Paint, light: Paint) -> BlockModel {
    BlockModel::new()
        .cube(Paint::Dark, [0.0, 0.04, 0.0], [0.34, 0.14, 0.22])
        .cube(team, [0.0, 0.3, 0.0], [0.46, 0.44, 0.28])
        .cube(Paint::Steel, [0.0, 0.34, -0.145], [0.34, 0.22, 0.02])
        // Chest band and core in the team light.
        .cube(light, [0.0, 0.2, -0.146], [0.44, 0.035, 0.02])
        .shard(light, [0.0, 0.36, -0.16], [0.05, 0.05, 0.02])
        .cube(team, [0.29, 0.48, 0.0], [0.15, 0.12, 0.26])
        .cube(team, [-0.29, 0.48, 0.0], [0.15, 0.12, 0.26])
        .cube(light, [0.37, 0.48, 0.0], [0.012, 0.06, 0.2])
        .cube(light, [-0.37, 0.48, 0.0], [0.012, 0.06, 0.2])
        .cube(Paint::Dark, [0.0, 0.3, 0.19], [0.32, 0.36, 0.12])
        .cube(light, [0.0, 0.36, 0.252], [0.2, 0.035, 0.006])
        .cube(light, [0.0, 0.3, 0.252], [0.2, 0.035, 0.006])
        .cube(light, [0.0, 0.24, 0.252], [0.2, 0.035, 0.006])
}

pub fn arm_model(team: Paint, light: Paint, right: bool) -> BlockModel {
    let (shoulder, elbow, hand) = if right { ([0.27, 0.02, 0.0], [0.25, -0.2, -0.1], [GRIP.x, GRIP.y, GRIP.z + 0.03]) } else { ([-0.27, 0.02, 0.0], [-0.2, -0.17, -0.3], [0.06, -0.08, -0.66]) };
    BlockModel::new().segment(team, shoulder, elbow, 0.1).segment(Paint::Dark, elbow, hand, 0.085).shard(light, elbow, [0.07, 0.07, 0.07]).cube(Paint::Dark, hand, [0.09, 0.09, 0.09])
}

pub fn thigh_model(team: Paint) -> BlockModel {
    BlockModel::new().cube(team, [0.0, -THIGH * 0.5, 0.0], [0.16, THIGH, 0.18]).cube(Paint::Steel, [0.0, -THIGH + 0.02, -0.095], [0.13, 0.1, 0.03])
}

pub fn shin_model(light: Paint) -> BlockModel {
    BlockModel::new().cube(Paint::Dark, [0.0, -0.2, 0.0], [0.14, 0.4, 0.16]).cube(light, [0.0, -0.2, -0.081], [0.05, 0.22, 0.006]).cube(Paint::Steel, [0.0, -0.44, -0.05], [0.17, 0.08, 0.29])
}

pub fn hips_model(light: Paint) -> BlockModel {
    BlockModel::new().cube(Paint::Dark, [0.0, 0.0, 0.0], [0.36, 0.16, 0.22]).cube(light, [0.0, 0.0, -0.112], [0.3, 0.03, 0.006])
}

/// How long the two halves of a free arm are.
pub const ARM: f32 = 0.27;

/// The upper half of an arm that swings freely, hanging from the shoulder.
pub fn upper_arm_model(team: Paint) -> BlockModel {
    BlockModel::new().segment(team, [0.0, 0.03, 0.0], [0.0, -ARM, 0.0], 0.1)
}

/// The lower half with the hand, hanging from the elbow.
pub fn forearm_model(team: Paint, light: Paint) -> BlockModel {
    BlockModel::new()
        .segment(Paint::Dark, [0.0, 0.0, 0.0], [0.0, -ARM, 0.0], 0.085)
        .segment(team, [0.0, -0.06, 0.0], [0.0, -0.22, 0.0], 0.105)
        .shard(light, [0.0; 3], [0.07, 0.07, 0.07])
        .cube(Paint::Dark, [0.0, -ARM - 0.03, 0.0], [0.09, 0.1, 0.09])
        .cube(Paint::Steel, [0.0, -ARM - 0.09, -0.028], [0.085, 0.07, 0.025])
}
