//! The husks' bodies and how they move.
//!
//! Every husk is a little rig (hips, torso, head, two arms, two legs) built from meshes baked
//! once per kind. Each frame a target pose is worked out from what the husk is doing, as the
//! server tells every client (`Enemy::pose`, `Enemy::limbs`, its swing, its health), then the
//! joints ease toward it, so one state flows into the next instead of snapping.
//!
//! - **Gaits**: each husk has its own walk (a shamble dragging one leg, a lurch rolling side
//!   to side, a stiff sleepwalker's march, a knuckle-dragging hunch) and its own run; kinds
//!   lean toward their own (brutes stomp, leapers hunch, shriekers twitch).
//! - **Swings**: an overhead hammer, a sideways rake, a lunge to bite, a flurry of chops.
//! - **Specials**: coiling and flying for a pounce, hawking up acid, screaming, hauling up
//!   ledges, tearing at boards, reeling with stars round its head after a flash.
//! - **Wounds**: hits rock it on springs; limbs shot off leave sparking stumps, a limp, a
//!   one-armed crawl.
//! - **Faces**: the TV screen shows its mood: one of several idle faces, rage, pain, a daze,
//!   a scream, and X eyes when it drops.
//! - **Deaths**: the body stays a while and falls its own way (crumpling, thrown back, spun
//!   round, sitting down to slump over, blown off its feet, toppling onto a lost leg, rolling
//!   over) before it sinks away.

use super::{baked, limb_part};
use crate::{
    art::{Art, Baked},
    dizzy::{self, Jolt},
    fx::PlaySfx,
};
use bevy::{platform::collections::HashMap, prelude::*};
use oz_core::{
    model::{BlockModel, Paint, Shape},
    particles::{Emitter, preset},
};
use oz_sim::{
    enemy::pose as flag,
    player::limb,
    prelude::*,
    zombies::{SWIPE_IMPACT, kind},
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The faces on a husk's screen.
pub(super) mod face {
    /// Idle faces: each husk wears one of these.
    pub const STYLES: u8 = 4;
    pub const RAGE: u8 = 4;
    pub const HURT: u8 = 5;
    pub const DAZED: u8 = 6;
    pub const DEAD: u8 = 7;
    /// Mouth wide open: spitting, screaming.
    pub const CAST: u8 = 8;
    pub const COUNT: usize = 9;
}

/// Ways of walking (see the module notes).
mod gait {
    pub const SHAMBLE: u8 = 0;
    pub const LURCH: u8 = 1;
    pub const MARCH: u8 = 2;
    pub const HUNCH: u8 = 3;
}

/// Ways of swinging.
mod swing {
    pub const OVERHEAD: u8 = 0;
    pub const RAKE: u8 = 1;
    pub const LUNGE: u8 = 2;
    pub const FLURRY: u8 = 3;
}

/// Ways of dying.
mod death {
    pub const CRUMPLE: u8 = 0;
    pub const BACKWARD: u8 = 1;
    pub const TWIST: u8 = 2;
    pub const SLUMP: u8 = 3;
    pub const FLUNG: u8 = 4;
    pub const TOPPLE: u8 = 5;
    pub const FLOP: u8 = 6;
    pub const DIVE: u8 = 7;
    pub const REEL: u8 = 8;
}

/// Most bodies lying about at once; the oldest sink away first.
const MAX_CORPSES: usize = 18;
/// Seconds a body lies there before it sinks.
const CORPSE_SECONDS: f32 = 6.5;

pub(super) struct HuskRigPlugin;

impl Plugin for HuskRigPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HuskMeshes>().init_resource::<Fallen>().add_observer(remember_fallen);
    }
}

/// Every husk mesh, baked once per kind and shared.
#[derive(Resource, Default)]
pub(super) struct HuskMeshes {
    limbs: HashMap<(u16, usize), Baked>,
    faces: HashMap<(u16, u8), Baked>,
    star: Option<Baked>,
    stump: Option<Baked>,
}

/// The joints of one husk body (live or dead), and the meshes that can be hidden.
#[derive(Clone, Copy)]
struct Parts {
    body: Entity,
    hips: Entity,
    torso: Entity,
    head: Entity,
    arms: [Entity; 2],
    legs: [Entity; 2],
    /// The meshes on each arm and leg (hidden when shot off), and the stumps left behind
    /// (left arm, right arm, left leg, right leg).
    arm_meshes: [Entity; 2],
    leg_meshes: [Entity; 2],
    stumps: [Entity; 4],
    faces: [Entity; face::COUNT],
}

/// A live husk's rig and its animation state.
#[derive(Component)]
pub(super) struct HuskRig {
    parts: Parts,
    stars: Entity,
    phase: f32,
    last: Vec3,
    speed: f32,
    yaw: f32,
    turn: f32,
    seed: f32,
    gait: u8,
    swing: u8,
    /// The arm a one-handed swing leads with.
    hand: usize,
    counter: u8,
    /// Seconds until it is all the way out of the ground it came from.
    comes: f32,
    /// Seconds until it next growls.
    voice: f32,
    swipe: f32,
    board: f32,
    /// How much its strides are lengthened to keep up with its speed (see `step_rate`).
    gain: f32,
    hp: f32,
    hurt: f32,
    pitch: Jolt,
    roll: Jolt,
    /// The body knocked along with a hit (how far, and which way in its own frame).
    shove: Jolt,
    shove_dir: Vec3,
    /// Smoothed weights of each state, so poses blend in and out.
    w: Weights,
    cast_t: f32,
    limbs: u8,
    face: u8,
}

#[derive(Default, Clone, Copy)]
struct Weights {
    coil: f32,
    leap: f32,
    climb: f32,
    tear: f32,
    cast: f32,
    daze: f32,
    crawl: f32,
    frenzy: f32,
    limp: f32,
    swipe: f32,
}

/// Where every joint goes this frame.
#[derive(Clone, Copy)]
struct Pose {
    lift: Vec3,
    body: Quat,
    hips: Quat,
    torso: Quat,
    head: Quat,
    arms: [Quat; 2],
    legs: [Quat; 2],
}

impl Pose {
    const REST: Pose = Pose { lift: Vec3::ZERO, body: Quat::IDENTITY, hips: Quat::IDENTITY, torso: Quat::IDENTITY, head: Quat::IDENTITY, arms: [Quat::IDENTITY; 2], legs: [Quat::IDENTITY; 2] };

    fn blend(&self, other: &Pose, k: f32) -> Pose {
        if k <= 0.0 {
            return *self;
        }
        let k = k.min(1.0);
        Pose {
            lift: self.lift.lerp(other.lift, k),
            body: self.body.slerp(other.body, k),
            hips: self.hips.slerp(other.hips, k),
            torso: self.torso.slerp(other.torso, k),
            head: self.head.slerp(other.head, k),
            arms: [self.arms[0].slerp(other.arms[0], k), self.arms[1].slerp(other.arms[1], k)],
            legs: [self.legs[0].slerp(other.legs[0], k), self.legs[1].slerp(other.legs[1], k)],
        }
    }
}

// Angles, in the rig's own terms: positive `lean` tips the top forward; positive `swing`
// moves a hanging arm or leg forward; positive `out` lifts a limb away from the body on
// its own side (`side` -1 left, +1 right).
fn lean(a: f32) -> Quat {
    Quat::from_rotation_x(-a)
}
fn limb_at(forward: f32, out: f32, side: f32) -> Quat {
    Quat::from_rotation_z(side * out) * Quat::from_rotation_x(forward)
}
fn roll(a: f32) -> Quat {
    Quat::from_rotation_z(a)
}
fn twist(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn hash(x: f32) -> f32 {
    ((x * 12.9898).sin() * 43758.547).fract().abs()
}
const SIDES: [f32; 2] = [-1.0, 1.0];

fn eye_paint(kind: u16) -> Paint {
    match kind {
        kind::BRUTE => Paint::Spark,
        kind::JUGGERNAUT => Paint::Red,
        kind::VOLT => Paint::Aether,
        kind::LEAPER | kind::SPITTER => Paint::Green,
        kind::SHRIEKER => Paint::Violet,
        _ => Paint::Red,
    }
}

/// The screen's middle, in head space, and its tilt: faces are drawn flat and turned to it.
const SCREEN: Vec3 = Vec3::new(0.0, 0.15, -0.13);
const SCREEN_TILT: f32 = -0.12;

/// One face, drawn on the screen (centred on its middle).
fn face_model(kind: u16, which: u8) -> BlockModel {
    let paint = eye_paint(kind);
    let z = -0.007;
    let seg = |m: BlockModel, p: Paint, a: (f32, f32), b: (f32, f32), w: f32| m.segment(p, [a.0, a.1, z], [b.0, b.1, z], w);
    let dot = |m: BlockModel, p: Paint, x: f32, y: f32, w: f32, h: f32| m.cube(p, [x, y, z], [w, h, 0.01]);
    let ring = |mut m: BlockModel, p: Paint, x: f32, y: f32, hw: f32, hh: f32, w: f32| {
        let corners = [(x - hw, y - hh), (x + hw, y - hh), (x + hw, y + hh), (x - hw, y + hh)];
        for k in 0..4 {
            m = seg(m, p, corners[k], corners[(k + 1) % 4], w);
        }
        m
    };
    let mut m = BlockModel::new();
    match which {
        face::RAGE => {
            // Eyes slashed down to the middle, a mouthful of jagged teeth.
            m = seg(m, paint, (-0.11, 0.05), (-0.03, 0.005), 0.032);
            m = seg(m, paint, (0.11, 0.05), (0.03, 0.005), 0.032);
            for k in 0..5 {
                let x = -0.08 + k as f32 * 0.032;
                let y = |i: usize| if i.is_multiple_of(2) { -0.04 } else { -0.075 };
                m = seg(m, paint, (x, y(k)), (x + 0.032, y(k + 1)), 0.013);
            }
        }
        face::HURT => {
            // Squeezed shut, > <, and a little gasp.
            for side in [-1.0f32, 1.0] {
                m = seg(m, paint, (0.1 * side, 0.05), (0.05 * side, 0.02), 0.016);
                m = seg(m, paint, (0.05 * side, 0.02), (0.1 * side, -0.01), 0.016);
            }
            m = ring(m, paint, 0.0, -0.055, 0.022, 0.016, 0.01);
        }
        face::DAZED => {
            // Spirals, winding in, and a wobbly mouth.
            for x in [-0.06f32, 0.06] {
                let at = |k: usize| {
                    let a = k as f32 * 0.95 * x.signum();
                    let r = 0.04 - k as f32 * 0.003;
                    (x + a.cos() * r, 0.015 + a.sin() * r)
                };
                for k in 0..11 {
                    m = seg(m, Paint::Glow, at(k), at(k + 1), 0.011);
                }
            }
            for k in 0..5 {
                let x = -0.06 + k as f32 * 0.024;
                let y = |i: usize| -0.06 + if i.is_multiple_of(2) { 0.008 } else { -0.008 };
                m = seg(m, Paint::Glow, (x, y(k)), (x + 0.024, y(k + 1)), 0.012);
            }
        }
        face::DEAD => {
            for x in [-0.06f32, 0.06] {
                m = seg(m, paint, (x - 0.03, 0.045), (x + 0.03, -0.015), 0.015);
                m = seg(m, paint, (x + 0.03, 0.045), (x - 0.03, -0.015), 0.015);
            }
            m = seg(m, paint, (-0.05, -0.06), (0.05, -0.06), 0.01);
        }
        face::CAST => {
            // Eyes wide, mouth wider.
            m = ring(m, paint, -0.06, 0.03, 0.026, 0.024, 0.011);
            m = ring(m, paint, 0.06, 0.03, 0.026, 0.024, 0.011);
            m = ring(m, paint, 0.0, -0.05, 0.05, 0.026, 0.012);
            m = dot(m, paint, 0.0, -0.05, 0.06, 0.01);
        }
        1 => {
            // Two dots and a stitched mouth.
            m = dot(m, paint, -0.06, 0.02, 0.036, 0.036);
            m = dot(m, paint, 0.06, 0.02, 0.036, 0.036);
            m = seg(m, paint, (-0.065, -0.05), (0.065, -0.05), 0.008);
            for x in [-0.045, -0.015, 0.015, 0.045] {
                m = seg(m, paint, (x, -0.066), (x, -0.034), 0.008);
            }
        }
        2 => {
            // One great eye with a pupil, and a scan line.
            m = dot(m, paint, 0.0, 0.015, 0.1, 0.075);
            m = m.cube(Paint::Dark, [0.014, 0.012, z - 0.007], [0.032, 0.032, 0.01]);
            m = seg(m, paint, (-0.12, -0.062), (0.12, -0.062), 0.006);
        }
        3 => {
            // Mismatched: one big square eye, one slit, a drooping mouth.
            m = dot(m, paint, -0.06, 0.02, 0.06, 0.06);
            m = seg(m, paint, (0.035, 0.03), (0.095, 0.025), 0.012);
            m = seg(m, paint, (-0.07, -0.045), (0.05, -0.072), 0.014);
        }
        _ => {
            // Narrowed, slanted eyes and a crooked line of a mouth.
            m = seg(m, paint, (-0.1, 0.03), (-0.04, 0.012), 0.036);
            m = seg(m, paint, (0.1, 0.03), (0.04, 0.012), 0.036);
            m = seg(m, paint, (-0.02, -0.065), (0.09, -0.042), 0.012);
        }
    }
    m
}

/// A torn-off limb's stump: a jagged collar, a sparking core and a couple of loose wires.
fn stump_model() -> BlockModel {
    BlockModel::new()
        .cube(Paint::Dark, [0.0, -0.04, 0.0], [0.12, 0.08, 0.12])
        .part(Shape::Shard, Paint::Spark, [0.0, -0.09, 0.0], [0.06, 0.05, 0.06])
        .segment(Paint::Copper, [0.02, -0.06, 0.0], [0.05, -0.18, 0.03], 0.014)
        .segment(Paint::Copper, [-0.02, -0.06, 0.01], [-0.03, -0.15, -0.04], 0.012)
}

fn joint(commands: &mut Commands, parent: Entity, at: Vec3) -> Entity {
    commands.spawn((Transform::from_translation(at), Visibility::Inherited, ChildOf(parent))).id()
}

/// Each limb's pieces for a kind: hips, torso, head, one arm, one leg.
fn limb_models(kind: u16) -> [Vec<oz_core::model::Part>; 5] {
    let mut limbs: [Vec<oz_core::model::Part>; 5] = Default::default();
    let brute = kind::heavy(kind);
    let juggernaut = kind == kind::JUGGERNAUT;
    let crawler = kind == kind::CRAWLER;
    let volt = kind == kind::VOLT;
    let leaper = kind == kind::LEAPER;
    let spitter = kind == kind::SPITTER;
    let shrieker = kind == kind::SHRIEKER;
    let (shell, plate) = if brute {
        (Paint::Iron, Paint::Rust)
    } else if volt {
        (Paint::Steel, Paint::Teal)
    } else if leaper {
        (Paint::Dark, Paint::Steel)
    } else if spitter {
        (Paint::Shell, Paint::Rust)
    } else if shrieker {
        (Paint::Purple, Paint::Dark)
    } else {
        (Paint::Rust, Paint::Steel)
    };
    limbs[0].push(limb_part(Shape::Cube, Paint::Dark, Vec3::ZERO, Vec3::new(0.36, 0.16, 0.22), Quat::IDENTITY));
    // A gutted chassis: a dented casing, a torn plate, wires spilling out, a dim core.
    limbs[1].push(limb_part(Shape::Cube, shell, Vec3::new(0.0, 0.3, 0.0), Vec3::new(0.46, 0.46, 0.3), Quat::from_rotation_z(0.08)));
    limbs[1].push(limb_part(Shape::Cube, plate, Vec3::new(0.1, 0.34, -0.16), Vec3::new(0.24, 0.26, 0.03), Quat::from_rotation_z(-0.3)));
    limbs[1].push(limb_part(Shape::Cube, Paint::Copper, Vec3::new(-0.12, 0.1, -0.16), Vec3::new(0.03, 0.22, 0.03), Quat::from_rotation_z(0.5)));
    limbs[1].push(limb_part(Shape::Cube, Paint::Copper, Vec3::new(-0.05, 0.06, -0.15), Vec3::new(0.025, 0.18, 0.025), Quat::from_rotation_z(-0.4)));
    limbs[1].push(limb_part(Shape::Shard, if brute { Paint::Spark } else { Paint::Red }, Vec3::new(-0.08, 0.32, -0.16), Vec3::splat(0.07), Quat::IDENTITY));
    limbs[1].push(limb_part(Shape::Cube, Paint::Dark, Vec3::new(0.0, 0.3, 0.17), Vec3::new(0.3, 0.32, 0.08), Quat::IDENTITY));
    if volt {
        // An overcharged cell bulging out of the chest, with coils round it: shoot it from afar.
        limbs[1].push(limb_part(Shape::Shard, Paint::Aether, Vec3::new(0.0, 0.32, -0.2), Vec3::new(0.2, 0.24, 0.14), Quat::IDENTITY));
        for y in [0.18, 0.46] {
            limbs[1].push(limb_part(Shape::Cube, Paint::Copper, Vec3::new(0.0, y, -0.17), Vec3::new(0.36, 0.035, 0.04), Quat::IDENTITY));
        }
        limbs[1].push(limb_part(Shape::Cylinder, Paint::Aether, Vec3::new(0.0, 0.62, 0.12), Vec3::new(0.06, 0.3, 0.06), Quat::from_rotation_x(0.3)));
    }
    if leaper {
        // A ridge of bent spines down its back.
        for k in 0..4 {
            let y = 0.1 + k as f32 * 0.13;
            limbs[1].push(limb_part(Shape::Cone, Paint::Steel, Vec3::new(0.0, y, 0.2), Vec3::new(0.05, 0.18, 0.05), Quat::from_rotation_x(-1.1)));
        }
    }
    if spitter {
        // A swollen acid sac on its back, glowing through cracks, and a drip tube to the jaw.
        limbs[1].push(limb_part(Shape::Shard, Paint::Green, Vec3::new(0.0, 0.38, 0.24), Vec3::new(0.3, 0.3, 0.22), Quat::IDENTITY));
        limbs[1].push(limb_part(Shape::Cube, Paint::Dark, Vec3::new(0.0, 0.38, 0.27), Vec3::new(0.34, 0.04, 0.2), Quat::from_rotation_z(0.3)));
        limbs[1].push(limb_part(Shape::Cylinder, Paint::Copper, Vec3::new(0.12, 0.6, 0.05), Vec3::new(0.05, 0.36, 0.05), Quat::from_rotation_x(0.8)));
    }
    if shrieker {
        // Torn loudspeakers on its shoulders.
        for side in [-1.0f32, 1.0] {
            limbs[1].push(limb_part(Shape::Cone, Paint::Dark, Vec3::new(0.22 * side, 0.62, 0.05), Vec3::new(0.22, 0.2, 0.22), Quat::from_rotation_x(-1.2)));
            limbs[1].push(limb_part(Shape::Cylinder, Paint::Violet, Vec3::new(0.22 * side, 0.66, -0.06), Vec3::new(0.12, 0.02, 0.12), Quat::from_rotation_x(-1.2)));
        }
    }
    if brute {
        limbs[1].push(limb_part(Shape::Cube, Paint::Iron, Vec3::new(0.3, 0.52, 0.0), Vec3::new(0.24, 0.16, 0.34), Quat::from_rotation_z(-0.3)));
        limbs[1].push(limb_part(Shape::Cube, Paint::Iron, Vec3::new(-0.3, 0.52, 0.0), Vec3::new(0.24, 0.16, 0.34), Quat::from_rotation_z(0.3)));
    }
    if juggernaut {
        // Riveted plating over the chest and back, spiked pauldrons, a furnace glowing
        // through a grille: everything but the screen shrugs bullets off.
        limbs[1].push(limb_part(Shape::Cube, Paint::Dark, Vec3::new(0.0, 0.3, -0.17), Vec3::new(0.5, 0.44, 0.05), Quat::IDENTITY));
        for x in [-0.12f32, 0.0, 0.12] {
            limbs[1].push(limb_part(Shape::Cube, Paint::Spark, Vec3::new(x, 0.22, -0.2), Vec3::new(0.05, 0.16, 0.02), Quat::IDENTITY));
        }
        limbs[1].push(limb_part(Shape::Cube, Paint::Iron, Vec3::new(0.0, 0.34, 0.2), Vec3::new(0.52, 0.5, 0.06), Quat::IDENTITY));
        for side in [-1.0f32, 1.0] {
            limbs[1].push(limb_part(Shape::Cone, Paint::Steel, Vec3::new(0.34 * side, 0.68, 0.0), Vec3::new(0.08, 0.22, 0.08), Quat::from_rotation_z(-0.5 * side)));
            limbs[1].push(limb_part(Shape::Cylinder, Paint::Dark, Vec3::new(0.18 * side, 0.6, 0.22), Vec3::new(0.07, 0.3, 0.07), Quat::IDENTITY));
        }
    }
    // A cracked television head; the face is drawn on its dead screen separately.
    limbs[2].push(limb_part(Shape::Cube, plate, Vec3::new(0.0, 0.15, 0.0), Vec3::new(0.34, 0.27, 0.25), Quat::from_rotation_z(SCREEN_TILT)));
    limbs[2].push(limb_part(Shape::Cube, Paint::Screen, Vec3::new(0.0, 0.15, -0.128), Vec3::new(0.27, 0.19, 0.01), Quat::from_rotation_z(SCREEN_TILT)));
    if shrieker {
        // Its mouth: a speaker horn under the screen.
        limbs[2].push(limb_part(Shape::Cone, Paint::Dark, Vec3::new(0.0, 0.04, -0.2), Vec3::new(0.2, 0.16, 0.2), Quat::from_rotation_x(-FRAC_PI_2)));
        limbs[2].push(limb_part(Shape::Cylinder, Paint::Violet, Vec3::new(0.0, 0.04, -0.27), Vec3::new(0.14, 0.01, 0.14), Quat::from_rotation_x(FRAC_PI_2)));
    }
    if spitter {
        limbs[2].push(limb_part(Shape::Cube, Paint::Green, Vec3::new(0.0, 0.01, -0.14), Vec3::new(0.14, 0.05, 0.02), Quat::IDENTITY));
    }
    limbs[2].push(limb_part(Shape::Cube, Paint::Copper, Vec3::new(0.05, 0.32, 0.0), Vec3::new(0.015, 0.14, 0.015), Quat::from_rotation_z(0.6)));
    let long = if brute {
        0.8
    } else if leaper {
        0.9
    } else {
        0.66
    };
    limbs[3].push(limb_part(Shape::Cube, shell, Vec3::new(0.0, -0.17, 0.0), Vec3::new(0.11, 0.34, 0.11), Quat::IDENTITY));
    limbs[3].push(limb_part(Shape::Cube, Paint::Dark, Vec3::new(0.0, -long + 0.12, 0.0), Vec3::new(0.09, 0.34, 0.09), Quat::IDENTITY));
    // Claws.
    for k in [-0.03, 0.03] {
        limbs[3].push(limb_part(Shape::Cone, Paint::Steel, Vec3::new(k, -long - 0.08, 0.0), Vec3::new(0.03, 0.12, 0.03), Quat::from_rotation_x(PI)));
    }
    if !crawler {
        limbs[4].push(limb_part(Shape::Cube, shell, Vec3::new(0.0, -0.22, 0.0), Vec3::new(0.15, 0.44, 0.16), Quat::IDENTITY));
        limbs[4].push(limb_part(Shape::Cube, Paint::Dark, Vec3::new(0.0, -0.66, 0.02), Vec3::new(0.13, 0.44, 0.14), Quat::IDENTITY));
        limbs[4].push(limb_part(Shape::Cube, plate, Vec3::new(0.0, -0.88, -0.05), Vec3::new(0.16, 0.07, 0.27), Quat::IDENTITY));
    } else {
        // Stumps trailing wires.
        limbs[4].push(limb_part(Shape::Cube, shell, Vec3::new(0.0, -0.08, 0.0), Vec3::new(0.15, 0.16, 0.16), Quat::IDENTITY));
        limbs[4].push(limb_part(Shape::Cube, Paint::Copper, Vec3::new(0.0, -0.18, 0.05), Vec3::new(0.02, 0.16, 0.02), Quat::from_rotation_x(0.6)));
    }
    limbs
}

fn kind_scale(kind: u16) -> f32 {
    match kind {
        kind::BRUTE => 1.4,
        kind::JUGGERNAUT => 2.0,
        kind::SHRIEKER => 1.15,
        _ => 1.0,
    }
}

/// Builds a husk body under `root` from the shared meshes.
fn build(commands: &mut Commands, art: &Art, meshes: &mut Assets<Mesh>, cache: &mut HuskMeshes, kind: u16, root: Entity) -> Parts {
    if !cache.limbs.contains_key(&(kind, 0)) {
        let models = limb_models(kind);
        for (limb, parts) in models.into_iter().enumerate() {
            let model = BlockModel { parts, ..Default::default() };
            cache.limbs.insert((kind, limb), art.bake(&model, meshes));
        }
        for f in 0..face::COUNT as u8 {
            cache.faces.insert((kind, f), art.bake(&face_model(kind, f), meshes));
        }
    }
    let stump = cache.stump.get_or_insert_with(|| art.bake(&stump_model(), meshes)).clone();
    let crawler = kind == kind::CRAWLER;
    let body = commands.spawn((Transform::from_scale(Vec3::splat(kind_scale(kind))), Visibility::Inherited, ChildOf(root))).id();
    let hips = joint(commands, body, Vec3::Y * if crawler { 0.35 } else { 0.9 });
    let torso = joint(commands, hips, Vec3::Y * 0.06);
    let head = joint(commands, torso, Vec3::new(0.0, 0.56, -0.03));
    let arms = SIDES.map(|side| joint(commands, torso, Vec3::new(0.29 * side, 0.46, 0.0)));
    let legs = SIDES.map(|side| joint(commands, hips, Vec3::new(0.12 * side, -0.02, 0.0)));
    let mesh = |limb: usize| cache.limbs[&(kind, limb)].clone();
    baked(commands, art, hips, &mesh(0), Transform::IDENTITY);
    baked(commands, art, torso, &mesh(1), Transform::IDENTITY);
    baked(commands, art, head, &mesh(2), Transform::IDENTITY);
    let arm_meshes = arms.map(|arm| baked(commands, art, arm, &mesh(3), Transform::IDENTITY));
    let leg_meshes = legs.map(|leg| baked(commands, art, leg, &mesh(4), Transform::IDENTITY));
    let stumps = [arms[0], arms[1], legs[0], legs[1]].map(|at| {
        let e = baked(commands, art, at, &stump, Transform::IDENTITY);
        commands.entity(e).insert(Visibility::Hidden);
        e
    });
    let tilt = Quat::from_rotation_z(SCREEN_TILT);
    let screen = Transform { translation: SCREEN, rotation: tilt, scale: Vec3::ONE };
    let faces = std::array::from_fn(|f| {
        let e = baked(commands, art, head, &cache.faces[&(kind, f as u8)], screen);
        commands.entity(e).insert(Visibility::Hidden);
        e
    });
    Parts { body, hips, torso, head, arms, legs, arm_meshes, leg_meshes, stumps, faces }
}

/// Seconds a husk takes to climb out of the ground outside, and how deep it begins (metres).
const COMES: f32 = 0.9;
const COMES_FROM: f32 = 2.1;
/// Puffs of dust a second meanwhile, and from how near they are worth making (metres).
const COMES_CLODS: f32 = 14.0;
const COMES_SEEN: f32 = 30.0;

pub(super) fn attach_husks(
    mut commands: Commands,
    art: Res<Art>,
    husks: Query<(Entity, &Enemy, &Transform, &Health), Added<Enemy>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: ResMut<HuskMeshes>,
) {
    for (entity, enemy, transform, health) in &husks {
        commands.entity(entity).insert(Visibility::Inherited);
        let parts = build(&mut commands, &art, &mut meshes, &mut cache, enemy.kind, entity);
        let star = cache.star.get_or_insert_with(|| art.bake(&dizzy::star_model(), &mut meshes)).clone();
        let stars = dizzy::spawn_stars(&mut commands, &art, &star, parts.head, 0.5);
        let n = entity.index_u32();
        let seed = (n % 97) as f32 * 0.37;
        let pick = |salt: u32, count: u32| ((n.wrapping_mul(2654435761).wrapping_add(salt * 40503)) >> 7) % count;
        let gait = match enemy.kind {
            kind::BRUTE | kind::JUGGERNAUT => gait::LURCH,
            kind::LEAPER => gait::HUNCH,
            kind::SPITTER => [gait::HUNCH, gait::SHAMBLE][pick(1, 2) as usize],
            kind::SHRIEKER => [gait::MARCH, gait::LURCH][pick(1, 2) as usize],
            kind::VOLT => [gait::SHAMBLE, gait::MARCH, gait::HUNCH][pick(1, 3) as usize],
            _ => pick(1, 4) as u8,
        };
        let yaw = transform.rotation.to_euler(EulerRot::YXZ).0;
        commands.entity(entity).insert(HuskRig {
            parts,
            stars,
            phase: seed,
            last: transform.translation,
            speed: 0.0,
            yaw,
            turn: 0.0,
            seed,
            // (A crawler is what is left of somebody who already was here.)
            comes: if enemy.kind == kind::CRAWLER || health.hp < health.max { 0.0 } else { COMES },
            voice: 1.0 + seed * 7.0,
            gait,
            swing: pick(2, 4) as u8,
            hand: pick(3, 2) as usize,
            counter: enemy.attacks,
            swipe: enemy.melee_progress as f32 / 255.0,
            board: 0.0,
            gain: 1.0,
            hp: health.hp,
            hurt: 0.0,
            pitch: Jolt::default(),
            roll: Jolt::default(),
            shove: Jolt::default(),
            shove_dir: Vec3::Z,
            w: Weights::default(),
            cast_t: 9.0,
            limbs: 0,
            face: pick(4, face::STYLES as u32) as u8,
        });
    }
}

/// Half-cycles a second for its gait at its speed (one planted foot sweeping back each),
/// and how much longer than usual its strides must be to keep up without stepping
/// frantically fast.
fn step_rate(rig: &HuskRig, kind: u16, limping: bool) -> (f32, f32) {
    let walking = (rig.speed / 1.2).min(1.0);
    let run = ((rig.speed - 2.0) / 2.5).clamp(0.0, 1.0);
    let crawling = kind == kind::CRAWLER || rig.w.crawl > 0.5;
    // Swing of the stepping limb at a walk (radians), its length, and any speed-up the gait
    // applies to the phase itself.
    let (swing, length, quicken) = if crawling {
        (0.7, 0.66, 1.0)
    } else if limping {
        (0.5, 0.9, 1.0)
    } else {
        match rig.gait {
            gait::LURCH => (0.34, 0.9, 1.0),
            gait::MARCH => (0.42, 0.9, 1.0),
            gait::HUNCH => (0.28, 0.9, 1.2),
            // The shambler's dragging leg sweeps less than half as far.
            _ => (0.27 * 0.72, 0.9, 1.0),
        }
    };
    let swing = (swing * (1.0 - run) + 0.78 * run) * walking.max(0.2);
    let leg = length * kind_scale(kind);
    let stride = 2.0 * leg * swing.sin().max(0.06);
    // No more than about three steps a second at a walk (a little more at a run): past
    // that the strides lengthen instead.
    let most = 3.0 + 1.5 * run;
    let cadence = rig.speed / stride;
    let (cadence, gain) = if cadence > most {
        let wanted = (rig.speed / (2.0 * leg * most)).clamp(0.0, 0.95).asin();
        (most, (wanted / swing.max(0.05)).clamp(1.0, 2.2))
    } else {
        (cadence, 1.0)
    };
    // A slow drift when standing, so it still sways and breathes.
    ((cadence + 0.3) / quicken, gain)
}

/// How it walks or runs, with no special move on.
fn locomotion(rig: &HuskRig, kind: u16, t: f32) -> Pose {
    let speed = rig.speed;
    let walking = (speed / 1.2).min(1.0);
    let run = ((speed - 2.0) / 2.5).clamp(0.0, 1.0);
    let p = rig.phase * TAU * 0.5;
    let seed = rig.seed;
    let mut pose = Pose::REST;
    if kind == kind::CRAWLER {
        return crawl(rig, t, p, walking);
    }
    let style = rig.gait;
    match style {
        gait::LURCH => {
            // Weight thrown from one leg to the other, arms swinging loose, head lolling.
            let heavy = if kind::heavy(kind) { 0.6 } else { 1.0 };
            let s = p.sin();
            pose.body = roll(s * 0.13 * walking * heavy);
            pose.torso = lean(0.22) * twist(s * 0.22 * walking) * roll(-s * 0.08 * walking);
            pose.head = lean(0.35) * roll((p * 0.5 - 0.6).sin() * 0.35 + 0.1);
            for i in 0..2 {
                let phase = p + i as f32 * PI;
                pose.legs[i] = limb_at(phase.sin() * 0.34 * walking * rig.gain, 0.08 * heavy, SIDES[i]);
                let pendulum = (phase - 0.7).sin() * 0.45 * walking + 0.12 + (t * 1.3 + seed + i as f32).sin() * 0.06;
                pose.arms[i] = limb_at(-pendulum, 0.14, SIDES[i]);
            }
            pose.lift = Vec3::Y * p.sin().abs() * 0.05 * walking;
        }
        gait::MARCH => {
            // Stiff, jerky steps, arms held straight out in front like a sleepwalker.
            let pj = p + 0.4 * (2.0 * p).sin();
            pose.torso = lean(0.06) * roll((t * 0.9 + seed).sin() * 0.04);
            pose.head = roll(0.42 * if seed.fract() > 0.5 { 1.0 } else { -1.0 }) * lean(0.1 + (pj * 2.0).sin().abs() * 0.05);
            for i in 0..2 {
                let phase = pj + i as f32 * PI;
                pose.legs[i] = limb_at(phase.sin() * 0.42 * walking * rig.gain, 0.0, SIDES[i]);
                pose.arms[i] = limb_at(1.5 + (pj * 2.0).cos().abs() * 0.06 + i as f32 * 0.08, 0.06, SIDES[i]);
            }
            pose.lift = Vec3::Y * pj.sin().abs() * 0.07 * walking;
        }
        gait::HUNCH => {
            // Low and bent, short quick steps, knuckles trailing on the floor, head up.
            pose.torso = lean(0.72 + (p * 2.0).sin() * 0.04 * walking);
            pose.head = lean(-0.55 + (t * 2.1 + seed).sin() * 0.08);
            for i in 0..2 {
                let phase = p * 1.2 + i as f32 * PI;
                pose.legs[i] = limb_at(0.35 + phase.sin() * 0.28 * walking * rig.gain, 0.05, SIDES[i]);
                pose.arms[i] = limb_at(0.5 - phase.sin() * 0.35 * walking, 0.1, SIDES[i]);
            }
            pose.lift = Vec3::new(0.0, -0.12 + (p * 2.4).sin().abs() * 0.04 * walking, 0.0);
        }
        _ => {
            // The shambler: one leg dragging, listing as it goes, claws reaching out.
            let drag = (seed * 7.0) as usize % 2;
            pose.torso = lean(0.28) * roll((p * 0.5).sin() * 0.14 + (t * 0.7 + seed).sin() * 0.05);
            pose.head = lean(0.25) * roll((t * 1.9 + seed).sin() * 0.25 + 0.2) * twist((t * 0.6 + seed * 3.0).sin() * 0.3);
            for i in 0..2 {
                let phase = p + i as f32 * PI;
                let stride = 0.27 * walking * rig.gain * if i == drag { 0.45 } else { 1.0 };
                pose.legs[i] = limb_at(phase.sin() * stride, 0.0, SIDES[i]);
                pose.arms[i] = limb_at(1.35 + (t * 2.3 + seed + i as f32).sin() * 0.12, 0.15, SIDES[i]);
            }
            pose.body = roll(if drag == 0 { -0.05 } else { 0.05 } * walking);
            pose.lift = Vec3::Y * (p * 2.0).sin().abs() * 0.05 * walking;
        }
    }
    // Volt husks twitch with the charge in them.
    if kind == kind::VOLT && hash((t * 3.0).floor() + seed) < 0.18 {
        let k = ((t * 3.0).fract() * PI).sin();
        pose.torso *= roll(0.25 * k) * lean(-0.1 * k);
        pose.head *= twist(0.6 * k);
    }
    // Shriekers jerk their heads round at sounds only they hear.
    if kind == kind::SHRIEKER {
        let beat = (t * 1.3 + seed).floor();
        pose.head *= twist((hash(beat) - 0.5) * 1.4) * roll((hash(beat + 7.0) - 0.5) * 0.6);
    }
    if run > 0.0 {
        // The run: leaning in, long strides; arms pumping, or trailing behind it.
        let mut sprint = Pose::REST;
        let trailing = ((seed * 13.0) as u32).is_multiple_of(3) || kind == kind::LEAPER;
        let low = if kind == kind::LEAPER { 0.85 } else { 0.5 };
        sprint.torso = lean(low + (p * 2.0).sin() * 0.05) * twist(p.sin() * 0.18);
        sprint.head = lean(-0.4 + (p * 2.0).cos() * 0.05);
        for i in 0..2 {
            let phase = p + i as f32 * PI;
            sprint.legs[i] = limb_at(phase.sin() * (0.78 * rig.gain).min(1.1), 0.0, SIDES[i]);
            sprint.arms[i] = if trailing { limb_at(-1.0 + phase.sin() * 0.15, 0.3, SIDES[i]) } else { limb_at(-phase.sin() * 0.9 + 0.35, 0.12, SIDES[i]) };
        }
        sprint.lift = Vec3::Y * (p * 2.0).sin().abs() * 0.09;
        pose = pose.blend(&sprint, run);
    }
    pose
}

/// Down on its hands: an army crawl, alternating hands, or a quick scuttle; one-armed, a
/// slow lurching drag.
fn crawl(rig: &HuskRig, t: f32, p: f32, walking: f32) -> Pose {
    let mut pose = Pose::REST;
    let arms_left = [rig.limbs & limb::LEFT_ARM == 0, rig.limbs & limb::RIGHT_ARM == 0];
    let one = arms_left[0] != arms_left[1];
    let style = (rig.seed * 11.0) as u32 % 3;
    pose.torso = lean(1.35);
    pose.head = lean(-1.1 + (t * 1.7 + rig.seed).sin() * 0.12) * twist((t * 0.8 + rig.seed).sin() * 0.3);
    if one {
        // Hauls itself along on the one arm it has, rolling with every pull.
        let good = if arms_left[0] { 0 } else { 1 };
        let pull = (p * 0.8).sin();
        pose.body = roll(SIDES[good] * -0.25 * pull * walking);
        pose.arms[good] = limb_at(2.05 + pull * 0.9 * walking, 0.2, SIDES[good]);
        pose.legs = [limb_at(-0.3, 0.2, -1.0), limb_at(-0.3, 0.2, 1.0)];
        return pose;
    }
    match style {
        0 => {
            // Both hands at once: reach, pull, the body surging after them.
            let pull = (p * 0.9).sin();
            for i in 0..2 {
                pose.arms[i] = limb_at(1.7 + pull * 0.65 * walking, 0.18, SIDES[i]);
            }
            pose.lift = Vec3::new(0.0, (pull * 0.5 + 0.5) * 0.04 * walking, -pull * 0.06 * walking);
            pose.torso = lean(1.35 + pull * 0.08 * walking);
        }
        1 => {
            // Hand over hand, the shoulders rolling.
            for i in 0..2 {
                let phase = p + i as f32 * PI;
                pose.arms[i] = limb_at(1.7 + phase.sin() * 0.7 * walking, 0.15, SIDES[i]);
            }
            pose.torso = lean(1.35) * twist(p.sin() * 0.2 * walking);
        }
        _ => {
            // A quick, spidery scuttle, head swinging side to side.
            for i in 0..2 {
                let phase = p * 1.6 + i as f32 * PI;
                pose.arms[i] = limb_at(1.6 + phase.sin() * 0.45 * walking, 0.4, SIDES[i]);
            }
            pose.head *= twist((p * 0.8).sin() * 0.4);
            pose.lift = Vec3::Y * (p * 3.2).sin().abs() * 0.03 * walking;
        }
    }
    pose.legs = [limb_at(-0.3 + (p).sin() * 0.15, 0.2, -1.0), limb_at(-0.3 - (p).sin() * 0.15, 0.2, 1.0)];
    pose
}

/// The swing, `s` from 0 (wind-up) through the impact to 1 (recovered).
fn swipe_pose(base: &Pose, rig: &HuskRig, kind: u16, s: f32) -> Pose {
    const WINDUP: f32 = 0.42;
    let wind = smooth(s / WINDUP);
    let strike = smooth((s - WINDUP) / (SWIPE_IMPACT - WINDUP));
    let mut pose = *base;
    let arms_left = [rig.limbs & limb::LEFT_ARM == 0, rig.limbs & limb::RIGHT_ARM == 0];
    let style = if !arms_left[0] && !arms_left[1] { swing::LUNGE } else { rig.swing };
    // One-armed: the swing leads with the arm it has.
    let hand = if arms_left[rig.hand] { rig.hand } else { 1 - rig.hand };
    let lead = SIDES[hand];
    if kind == kind::CRAWLER {
        let reach = 2.0 + 1.0 * wind - 1.3 * strike;
        pose.arms[hand] = limb_at(reach, 0.15, lead);
        pose.head = lean(-1.1 - 0.3 * strike);
        pose.lift = Vec3::new(0.0, 0.08 * wind, -0.2 * strike);
        return pose;
    }
    match style {
        swing::OVERHEAD => {
            // Both claws up over its head, then hammered down.
            let arm = 2.9 * wind - 2.2 * strike;
            for i in 0..2 {
                pose.arms[i] = limb_at(0.4 + arm, 0.15 - 0.1 * strike, SIDES[i]);
            }
            pose.torso = lean(0.25 - 0.4 * wind + 0.75 * strike);
            pose.head = lean(-0.2 * wind + 0.3 * strike);
            pose.lift = Vec3::new(0.0, -0.08 * strike, -0.12 * strike);
        }
        swing::RAKE => {
            // Wound back to one side, then raked across in front.
            let across = 1.5 * wind - 2.1 * strike;
            pose.arms[hand] = limb_at(1.2 + 0.25 * strike, across, lead);
            pose.arms[1 - hand] = limb_at(0.6, 0.35, -lead);
            pose.torso = lean(0.3 + 0.2 * strike) * twist(-lead * (0.6 * wind - 1.3 * strike));
            pose.head = lean(0.1) * twist(lead * 0.4 * strike);
        }
        swing::LUNGE => {
            // Arms thrown wide, then a lunge to bite and grab.
            for i in 0..2 {
                pose.arms[i] = limb_at(1.3 + 0.3 * strike, 1.1 * wind - 1.0 * strike, SIDES[i]);
            }
            pose.torso = lean(0.15 - 0.25 * wind + 0.85 * strike);
            pose.head = lean(-0.3 * wind - 0.55 * strike);
            pose.lift = Vec3::new(0.0, -0.1 * strike, -0.3 * strike);
        }
        _ => {
            // A flurry of chops, one claw after the other.
            let flail = (s * TAU * 3.5).sin() * smooth(s / 0.15) * (1.0 - smooth((s - SWIPE_IMPACT) / 0.2));
            for i in 0..2 {
                let k = if i == 0 { flail } else { -flail };
                pose.arms[i] = limb_at(1.9 + k * 1.0, 0.2, SIDES[i]);
            }
            pose.torso = lean(0.4 + flail * 0.1) * roll(flail * 0.1);
            pose.head = lean(0.1) * roll(-flail * 0.2);
        }
    }
    // A brute's blows are slower and heavier: it sinks into them.
    if kind::heavy(kind) {
        pose.lift.y -= 0.06 * strike;
    }
    pose
}

/// Poses for the special moves, given the base.
fn coil_pose(t: f32) -> Pose {
    let shiver = (t * 45.0).sin() * 0.03;
    Pose {
        lift: Vec3::new(0.0, -0.3, 0.05),
        torso: lean(0.95) * roll(shiver),
        head: lean(-0.75),
        arms: [limb_at(-0.6, 0.35, -1.0), limb_at(-0.6, 0.35, 1.0)],
        legs: [limb_at(1.0, 0.15, -1.0), limb_at(1.0, 0.15, 1.0)],
        ..Pose::REST
    }
}

fn leap_pose() -> Pose {
    Pose {
        lift: Vec3::ZERO,
        torso: lean(0.6),
        head: lean(-0.5),
        arms: [limb_at(2.4, 0.25, -1.0), limb_at(2.4, 0.25, 1.0)],
        legs: [limb_at(-0.8, 0.1, -1.0), limb_at(-0.5, 0.1, 1.0)],
        ..Pose::REST
    }
}

fn climb_pose(t: f32) -> Pose {
    let s = |i: usize| (t * 9.0 + i as f32 * PI).sin();
    Pose {
        torso: lean(0.55),
        head: lean(-0.4),
        arms: [limb_at(2.6 + s(0) * 0.4, 0.15, -1.0), limb_at(2.6 + s(1) * 0.4, 0.15, 1.0)],
        legs: [limb_at(0.3 + s(1) * 0.6, 0.0, -1.0), limb_at(0.3 + s(0) * 0.6, 0.0, 1.0)],
        ..Pose::REST
    }
}

fn tear_pose(t: f32, board: f32, hand: usize) -> Pose {
    // Clawing at the boards; each plank: reach up and in, then wrench it back.
    let u = 1.0 - board;
    let reach = if board > 0.0 { smooth(u / 0.35) } else { 0.0 };
    let yank = if board > 0.0 { smooth((u - 0.35) / 0.4) } else { 0.0 };
    let claw = |i: usize| (t * 14.0 + i as f32 * PI).sin() * 0.15;
    let mut arms = [limb_at(1.5 + claw(0), 0.1, -1.0), limb_at(1.5 + claw(1), 0.1, 1.0)];
    arms[hand] = limb_at(1.5 + claw(hand) + 0.8 * reach - 1.4 * yank, 0.1, SIDES[hand]);
    Pose {
        torso: lean(0.3 + 0.15 * reach - 0.5 * yank),
        head: lean(0.1 - 0.2 * yank),
        arms,
        legs: [limb_at(0.15, 0.05, -1.0), limb_at(-0.1, 0.05, 1.0)],
        lift: Vec3::new(0.0, 0.0, 0.12 * yank),
        ..Pose::REST
    }
}

fn spit_pose(c: f32) -> Pose {
    // Reared back for a heartbeat, then the head snaps forward to hawk the acid out.
    let rear = smooth(c / 0.06) * (1.0 - smooth((c - 0.06) / 0.1));
    let snap = smooth((c - 0.06) / 0.1) * (1.0 - smooth((c - 0.3) / 0.35));
    Pose {
        torso: lean(0.2 - 0.45 * rear + 0.55 * snap),
        head: lean(-0.6 * rear + 0.5 * snap),
        arms: [limb_at(0.4, 0.5, -1.0), limb_at(0.4, 0.5, 1.0)],
        legs: [limb_at(0.25, 0.05, -1.0), limb_at(-0.2, 0.05, 1.0)],
        lift: Vec3::new(0.0, -0.04 * snap, -0.08 * snap),
        ..Pose::REST
    }
}

fn slam_pose(c: f32) -> Pose {
    // Both fists hauled up over its head, then brought down into the floor (it lands at 0.75 s,
    // as the shockwave goes off), and a moment hunched over them.
    let up = smooth(c / 0.5) * (1.0 - smooth((c - 0.62) / 0.13));
    let down = smooth((c - 0.62) / 0.13);
    let arm = 2.9 * up + 0.7 * down;
    Pose {
        torso: lean(-0.35 * up + 0.75 * down),
        head: lean(-0.3 * up + 0.4 * down),
        arms: [limb_at(arm, 0.25, -1.0), limb_at(arm, 0.25, 1.0)],
        legs: [limb_at(0.35 * down, 0.2, -1.0), limb_at(-0.15 * down, 0.2, 1.0)],
        lift: Vec3::new(0.0, 0.05 * up - 0.18 * down, -0.1 * down),
        ..Pose::REST
    }
}

fn shriek_pose(c: f32, t: f32) -> Pose {
    // Thrown back, arms flung wide, shaking with the scream.
    let open = smooth(c / 0.2);
    let shake = (t * 55.0).sin() * 0.05 * open;
    Pose {
        torso: lean(-0.45 * open) * roll(shake),
        head: lean(-0.9 * open) * roll(-shake * 1.5),
        arms: [limb_at(0.5, 1.5 * open, -1.0), limb_at(0.5, 1.5 * open, 1.0)],
        legs: [limb_at(0.2, 0.15, -1.0), limb_at(-0.2, 0.15, 1.0)],
        lift: Vec3::new(0.0, 0.0, 0.06 * open),
        ..Pose::REST
    }
}

fn daze_pose(t: f32, seed: f32) -> Pose {
    // Reeling in slow circles, one claw at its face, the other hanging.
    let a = t * 2.6 + seed;
    let b = t * 3.4 + seed;
    Pose {
        body: roll(a.sin() * 0.08),
        torso: lean(0.15 + a.cos() * 0.2) * roll(a.sin() * 0.22),
        head: lean(0.3 + b.sin() * 0.3) * roll(b.cos() * 0.35),
        arms: [limb_at(2.4 + (t * 5.0).sin() * 0.15, -0.35, -1.0), limb_at(0.2 + a.sin() * 0.3, 0.2, 1.0)],
        legs: [limb_at((t * 5.0).sin() * 0.15, 0.1, -1.0), limb_at(-(t * 5.0).sin() * 0.15, 0.1, 1.0)],
        ..Pose::REST
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn animate_husks(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<Art>,
    cache: Res<HuskMeshes>,
    settings: Res<crate::settings::Settings>,
    mut events: MessageReader<FxEvent>,
    mut sparks: ResMut<crate::particles::Sparks>,
    mut sounds: MessageWriter<PlaySfx>,
    mut rigs: Query<(&Transform, &Enemy, &Health, &mut HuskRig)>,
    mut joints: Query<&mut Transform, Without<HuskRig>>,
    mut visibility: Query<&mut Visibility, Without<HuskRig>>,
    globals: Query<&GlobalTransform>,
    camera: Query<Entity, With<crate::view::WorldCamera>>,
    mut recent: Local<Vec<(Vec3, Vec3, f32)>>,
) {
    let ear = camera.single().ok().and_then(|e| globals.get(e).ok()).map_or(Vec3::splat(f32::MAX), |g| g.translation());
    let dt = time.delta_secs().clamp(1e-4, 0.05);
    let t = time.elapsed_secs();
    // Blasts close by throw husks about (their positions are shoved by the server; this is
    // the jolt through the body).
    let mut blasts: Vec<(Vec3, f32)> = Vec::new();
    // Shots and swings this frame, so a hit knows which way it came from.
    let mut shots: Vec<(Vec3, Vec3)> = Vec::new();
    for event in events.read() {
        match *event {
            FxEvent::Explosion { at, radius } => blasts.push((at, radius)),
            FxEvent::Shot { from, to, .. } => shots.push((from, to)),
            _ => {}
        }
    }
    *recent = recent.iter().copied().filter(|s| t - s.2 < 0.2).chain(shots.into_iter().map(|(a, b)| (a, b, t))).collect();
    for (transform, enemy, health, mut rig) in &mut rigs {
        let rig = &mut *rig;
        let kind = enemy.kind;
        let flags = enemy.pose;
        // How fast it is really going, and turning.
        let moved = (transform.translation - rig.last).xz().length() / dt;
        rig.last = transform.translation;
        let moved = if moved > 20.0 { 0.0 } else { moved };
        rig.speed += (moved - rig.speed) * (dt * 8.0).min(1.0);
        let yaw = transform.rotation.to_euler(EulerRot::YXZ).0;
        let dyaw = ((yaw - rig.yaw + PI).rem_euclid(TAU) - PI) / dt;
        rig.yaw = yaw;
        rig.turn += (dyaw.clamp(-6.0, 6.0) - rig.turn) * (dt * 6.0).min(1.0);
        let frenzy = flags & flag::FRENZY != 0;
        let limp_leg = match enemy.limbs & limb::LEGS {
            limb::LEFT_LEG => Some(0),
            limb::RIGHT_LEG => Some(1),
            _ => None,
        };
        // Steps keep time with the ground going by, so planted feet don't slide: each half
        // cycle a foot sweeps from front to back, covering 2 * leg * sin(swing).
        let (rate, gain) = step_rate(rig, kind, limp_leg.is_some());
        let before = rig.phase;
        rig.phase += dt * rate;
        // Close by, you hear them coming: a crawler's scrape with each pull, a limper's
        // thumping hop.
        let crawling = kind == kind::CRAWLER || flags & flag::CRAWL != 0;
        if (crawling || limp_leg.is_some()) && rig.speed > 0.4 && before.floor() != rig.phase.floor() && ear.distance(transform.translation) < 16.0 {
            let (sfx, volume) = if crawling { (Sfx::Scrape, 0.45) } else if rig.phase.floor() as i64 % 2 == 0 { (Sfx::Land, 0.35) } else { (Sfx::Scrape, 0.25) };
            sounds.write(PlaySfx::new(sfx, Some(transform.translation)).quiet(volume));
        }
        rig.gain += (gain - rig.gain) * (dt * 5.0).min(1.0);

        // Swings: a new attack picks how it swings; zero progress with a new attack is a
        // plank torn off instead.
        // Voices: an idle growl now and then when close, and a bark with each swing.
        let pitch = voice_pitch(kind) * (0.92 + (rig.seed * 13.0).fract() * 0.16);
        let near = ear.distance(transform.translation);
        rig.voice -= dt;
        if rig.voice <= 0.0 {
            rig.voice = 4.0 + ((rig.seed + t * 0.37) * 17.0).fract() * 5.0;
            if near < 18.0 && health.hp > 0.0 {
                sounds.write(PlaySfx::new(Sfx::HuskGrowl, Some(transform.translation + Vec3::Y * 1.6)).quiet(0.45).pitched(pitch));
            }
        }
        if enemy.attacks != rig.counter && enemy.melee_progress != 0 && near < 20.0 {
            sounds.write(PlaySfx::new(Sfx::HuskScream, Some(transform.translation + Vec3::Y * 1.6)).quiet(0.5).pitched(pitch));
        }
        if enemy.attacks != rig.counter {
            rig.counter = enemy.attacks;
            if enemy.melee_progress == 0 {
                rig.board = 1.0;
                rig.hand = 1 - rig.hand;
            } else {
                let n = (rig.seed * 100.0) as u32 + enemy.attacks as u32 * 7;
                rig.swing = match kind {
                    kind::BRUTE | kind::JUGGERNAUT => [swing::OVERHEAD, swing::RAKE][(n % 2) as usize],
                    kind::LEAPER => [swing::LUNGE, swing::FLURRY, swing::RAKE][(n % 3) as usize],
                    _ => (n % 4) as u8,
                };
                rig.hand = (n / 4 % 2) as usize;
            }
        }
        rig.board = (rig.board - dt * 2.6).max(0.0);
        if enemy.melee_progress == 0 {
            rig.swipe = 0.0;
        } else {
            rig.swipe += (enemy.melee_progress as f32 / 255.0 - rig.swipe) * (dt * 42.0).min(1.0);
        }

        // Hits rock it: the bigger the bite out of its health, the harder.
        if health.hp < rig.hp - 0.5 {
            let frac = ((rig.hp - health.hp) / health.max.max(1.0)).min(1.0);
            let heavy = if kind::heavy(kind) { 0.45 } else { 1.0 };
            let strength = (5.0 + 30.0 * frac).min(16.0) * heavy;
            // Which way the hit came: the nearest recent shot passing through it, in its own
            // frame (+z is back, +x its right). A shot from behind tips it forward, one from
            // the side rolls it over.
            let chest = transform.translation + Vec3::Y * 1.1;
            let through = recent.iter().filter_map(|&(from, to, _)| {
                let line = to - from;
                let along = ((chest - from).dot(line) / line.length_squared().max(1e-4)).clamp(0.0, 1.0);
                let miss = (from + line * along).distance(chest);
                (miss < 1.2).then_some((miss, line))
            }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, line)| line);
            let push = through.map_or(Vec3::Z, |line| (transform.rotation.inverse() * line).with_y(0.0).normalize_or(Vec3::Z));
            rig.pitch.kick(strength * push.z);
            rig.roll.kick(-strength * 0.8 * push.x + (2.0 + 6.0 * frac) * heavy * if hash(t + rig.seed) > 0.5 { 0.3 } else { -0.3 });
            rig.shove.kick(strength * 0.02);
            rig.shove_dir = push;
            rig.hurt = 0.35;
        }
        rig.hp = health.hp;
        rig.hurt = (rig.hurt - dt).max(0.0);
        for &(at, radius) in &blasts {
            let away = transform.translation - at;
            let d = away.length();
            if d < radius * 1.5 {
                let k = 1.0 - d / (radius * 1.5);
                let local = transform.rotation.inverse() * away.normalize_or(Vec3::Z);
                rig.pitch.kick(28.0 * k * local.z.signum());
                rig.roll.kick(-18.0 * k * local.x);
                rig.hurt = 0.4;
            }
        }
        let jolt_pitch = rig.pitch.update(110.0, 10.0, dt).clamp(-1.2, 1.2);
        let jolt_roll = rig.roll.update(90.0, 9.0, dt).clamp(-0.9, 0.9);
        let knocked = rig.shove.update(60.0, 11.0, dt).clamp(-0.3, 0.3);

        // Limbs shot off: hide them, leave a sparking stump, throw the limb.
        let lost = enemy.limbs & !rig.limbs;
        if lost != 0 {
            for (bit, index) in [(limb::LEFT_ARM, 0), (limb::RIGHT_ARM, 1), (limb::LEFT_LEG, 2), (limb::RIGHT_LEG, 3)] {
                if lost & bit == 0 {
                    continue;
                }
                let (joint, mesh, limb_index) = if index < 2 { (rig.parts.arms[index], rig.parts.arm_meshes[index], 3) } else { (rig.parts.legs[index - 2], rig.parts.leg_meshes[index - 2], 4) };
                if let Ok(mut v) = visibility.get_mut(mesh) {
                    *v = Visibility::Hidden;
                }
                if let Ok(mut v) = visibility.get_mut(rig.parts.stumps[index]) {
                    *v = Visibility::Inherited;
                }
                if let (Ok(from), Some(baked)) = (globals.get(joint), cache.limbs.get(&(kind, limb_index))) {
                    let out = transform.rotation * Vec3::new(SIDES[index % 2] * 2.0, 2.5, 1.0);
                    crate::wreck::throw(&mut commands, &art, baked, from, out, (rig.seed * 1000.0) as u32 + index as u32, settings.reduced_debris);
                    sparks.0.burst(&preset::SPARKS, from.translation(), out.normalize_or(Vec3::Y), 0.7, None);
                }
                sounds.write(PlaySfx::new(Sfx::LimbOff, Some(transform.translation + Vec3::Y)).quiet(0.8));
                rig.pitch.kick(10.0);
            }
            rig.limbs = enemy.limbs;
        }

        // Blend weights toward what it is doing now.
        let ease = |w: &mut f32, on: bool, rate: f32| *w += ((on as u8 as f32) - *w) * (1.0 - (-dt * rate).exp());
        let cast = flags & flag::CAST != 0;
        if cast && rig.w.cast < 0.05 && rig.cast_t > 0.5 {
            rig.cast_t = 0.0;
        }
        rig.cast_t += dt;
        ease(&mut rig.w.coil, flags & flag::COIL != 0, 14.0);
        ease(&mut rig.w.leap, flags & flag::LEAP != 0, 16.0);
        ease(&mut rig.w.climb, flags & flag::CLIMB != 0, 10.0);
        ease(&mut rig.w.tear, flags & flag::TEAR != 0, 6.0);
        ease(&mut rig.w.cast, cast, 18.0);
        ease(&mut rig.w.daze, flags & flag::DAZED != 0, 6.0);
        ease(&mut rig.w.crawl, flags & flag::CRAWL != 0 && kind != kind::CRAWLER, 8.0);
        ease(&mut rig.w.frenzy, frenzy, 5.0);
        ease(&mut rig.w.limp, limp_leg.is_some(), 4.0);
        ease(&mut rig.w.swipe, rig.swipe > 0.0, 25.0);

        // The pose, layer by layer.
        let mut pose = locomotion(rig, kind, t);
        if rig.w.limp > 0.01
            && let Some(leg) = limp_leg
        {
            // Hopping on its one leg, leaning over onto the missing side, the arm on that side
            // thrown out for balance.
            let p = rig.phase * TAU * 0.5;
            let good = 1 - leg;
            let walking = (rig.speed / 1.2).min(1.0);
            let mut limp = pose;
            limp.hips = roll(-SIDES[leg] * 0.18);
            limp.torso = roll(SIDES[leg] * 0.12) * pose.torso;
            limp.legs[good] = limb_at(p.sin() * (0.5 * walking * rig.gain).min(0.95), -0.05, SIDES[good]);
            limp.arms[leg] = limb_at(0.4, 0.7 + (t * 4.0).sin() * 0.1, SIDES[leg]);
            limp.lift = pose.lift + Vec3::Y * (p.sin().abs() * 0.1 * walking - 0.05);
            pose = pose.blend(&limp, rig.w.limp);
        }
        if rig.w.crawl > 0.01 {
            let p = rig.phase * TAU * 0.5;
            let mut down = crawl(rig, t, p, (rig.speed / 1.2).min(1.0));
            down.lift.y -= 0.55;
            pose = pose.blend(&down, rig.w.crawl);
        }
        if rig.w.frenzy > 0.01 && kind != kind::CRAWLER {
            // Whipped up: claws flailing over its head as it comes.
            let p = rig.phase * TAU;
            let mut wild = pose;
            for i in 0..2 {
                wild.arms[i] = limb_at(2.3 + (p + i as f32 * PI).sin() * 0.55, 0.3, SIDES[i]);
            }
            wild.head = pose.head * roll((t * 9.0).sin() * 0.15);
            pose = pose.blend(&wild, rig.w.frenzy * 0.8);
        }
        if rig.w.tear > 0.01 {
            let mut tear = tear_pose(t, rig.board, rig.hand);
            if kind == kind::CRAWLER {
                // Hauled up the wall into the window, where it can be shot (as the server
                // counts its hits: see `zombies::body_spheres`).
                tear.lift.y += 0.55;
            }
            pose = pose.blend(&tear, rig.w.tear);
        }
        if rig.w.climb > 0.01 {
            pose = pose.blend(&climb_pose(t), rig.w.climb);
        }
        if rig.w.coil > 0.01 {
            pose = pose.blend(&coil_pose(t), rig.w.coil);
        }
        if rig.w.leap > 0.01 {
            pose = pose.blend(&leap_pose(), rig.w.leap);
        }
        if rig.w.cast > 0.01 {
            let special = match kind {
                kind::SHRIEKER => shriek_pose(rig.cast_t, t),
                kind::JUGGERNAUT => slam_pose(rig.cast_t),
                _ => spit_pose(rig.cast_t),
            };
            pose = pose.blend(&special, rig.w.cast);
        }
        if rig.w.daze > 0.01 {
            pose = pose.blend(&daze_pose(t, rig.seed), rig.w.daze);
        }
        if rig.swipe > 0.0 || rig.w.swipe > 0.01 {
            let swung = swipe_pose(&pose, rig, kind, rig.swipe);
            // Easing back out after the impact.
            let fade = 1.0 - smooth((rig.swipe - SWIPE_IMPACT) / (1.0 - SWIPE_IMPACT));
            pose = pose.blend(&swung, rig.w.swipe * if rig.swipe > 0.0 { fade.max(0.0) } else { 0.0 });
        }
        // The jolts of hits, and leaning into turns.
        let bank = (-rig.turn * 0.05).clamp(-0.25, 0.25) * (rig.speed / 3.0).min(1.0);
        pose.torso = lean(-jolt_pitch * 0.5) * roll(jolt_roll * 0.5 + bank) * pose.torso;
        pose.head = lean(-jolt_pitch * 0.4) * pose.head;
        pose.lift += Vec3::new(0.0, 0.0, jolt_pitch * 0.12) + rig.shove_dir * knocked;
        for i in 0..2 {
            pose.arms[i] = Quat::from_rotation_x(jolt_pitch * 0.7) * pose.arms[i];
        }

        // Ease every joint toward the pose: fast for a swing, softer otherwise.
        let soft = 1.0 - (-dt * 16.0).exp();
        let quick = if rig.swipe > 0.0 { 1.0 - (-dt * 32.0).exp() } else { soft };
        // Nobody is simply there: it climbs out of the ground, and throws some of it about.
        if rig.comes > 0.0 {
            let deep = |left: f32| COMES_FROM * kind_scale(kind) * (1.0 - smooth(1.0 - left / COMES));
            if rig.comes >= COMES
                && let Ok(mut body) = joints.get_mut(rig.parts.body)
            {
                body.translation.y = -deep(COMES);
            }
            if near < COMES_SEEN && (rig.comes * COMES_CLODS).floor() != ((rig.comes - dt) * COMES_CLODS).floor() {
                let clod = Emitter { count: (2, 3), speed: (0.4, 1.4), size: (0.10, 0.34), life: (0.3, 0.7), ..preset::DUST };
                sparks.0.burst(&clod, transform.translation + Vec3::Y * 0.1, Vec3::Y, 0.6, None);
            }
            rig.comes = (rig.comes - dt).max(0.0);
            pose.lift.y -= deep(rig.comes);
        }
        drive(&mut joints, &rig.parts, &pose, soft, quick, kind);

        // Seeing stars, and hearing them.
        let dazed = flags & flag::DAZED != 0;
        if dazed && (rig.w.daze < 0.02 || (t + rig.seed).rem_euclid(1.4) < dt) && ear.distance(transform.translation) < 25.0 {
            sounds.write(PlaySfx::new(Sfx::Dizzy, Some(transform.translation + Vec3::Y * 1.8)).quiet(0.6));
        }
        // Stars while dazed.
        dizzy::spin_stars(rig.stars, if flags & flag::DAZED != 0 { 1.0 } else { 0.0 }, t + rig.seed, &mut joints, &mut visibility);

        // The face for the moment.
        let idle = (rig.seed * 31.0) as u8 % face::STYLES;
        let wanted = if flags & flag::DAZED != 0 {
            face::DAZED
        } else if rig.hurt > 0.0 {
            face::HURT
        } else if cast {
            face::CAST
        } else if rig.swipe > 0.0 || frenzy || flags & (flag::COIL | flag::LEAP) != 0 {
            face::RAGE
        } else {
            idle
        };
        // Now and then the dead screen glitches out for a moment.
        let beat = (t * 1.7 + rig.seed * 3.1).floor();
        let glitch = hash(beat + rig.seed) < 0.06 && (t * 1.7 + rig.seed * 3.1).fract() < 0.12;
        let shown = if glitch { u8::MAX } else { wanted };
        if shown != rig.face {
            for (i, entity) in rig.parts.faces.iter().enumerate() {
                if let Ok(mut v) = visibility.get_mut(*entity) {
                    let want = if i as u8 == shown { Visibility::Inherited } else { Visibility::Hidden };
                    if *v != want {
                        *v = want;
                    }
                }
            }
            rig.face = shown;
        }
    }
}

/// Moves the joints a step toward a pose.
fn drive(joints: &mut Query<&mut Transform, Without<HuskRig>>, parts: &Parts, pose: &Pose, soft: f32, quick: f32, kind: u16) {
    let mut turn = |e: Entity, rot: Quat, k: f32| {
        if let Ok(mut j) = joints.get_mut(e) {
            j.rotation = j.rotation.slerp(rot, k);
        }
    };
    turn(parts.hips, pose.hips, soft);
    turn(parts.torso, pose.torso, soft);
    turn(parts.head, pose.head, soft);
    for i in 0..2 {
        turn(parts.arms[i], pose.arms[i], quick);
        turn(parts.legs[i], pose.legs[i], soft);
    }
    if let Ok(mut body) = joints.get_mut(parts.body) {
        let lift = pose.lift * kind_scale(kind).min(1.2);
        body.translation = body.translation.lerp(lift, soft);
        body.rotation = body.rotation.slerp(pose.body, soft);
    }
}

/// The last look of each husk that just went (kept briefly, until its death is heard of).
#[derive(Resource, Default)]
pub(super) struct Fallen {
    bodies: Vec<Snapshot>,
    deaths: Vec<(Vec3, u16, f32)>,
    blasts: Vec<(Vec3, f32, f32)>,
}

#[derive(Clone, Copy)]
struct Snapshot {
    kind: u16,
    at: Vec3,
    rotation: Quat,
    seed: f32,
    limbs: u8,
    flags: u8,
    speed: f32,
    hurt: f32,
    pose: Pose,
    time: f32,
}

/// A husk's rig is going (it died, or the round was cleared): remember how it looked.
fn remember_fallen(gone: On<Remove<HuskRig>>, rigs: Query<(&HuskRig, &Enemy, &Transform)>, joints: Query<&Transform, Without<HuskRig>>, time: Res<Time>, mut fallen: ResMut<Fallen>) {
    let Ok((rig, enemy, transform)) = rigs.get(gone.entity) else { return };
    let rot = |e: Entity| joints.get(e).map_or(Quat::IDENTITY, |t| t.rotation);
    let p = &rig.parts;
    let pose = Pose {
        lift: joints.get(p.body).map_or(Vec3::ZERO, |t| t.translation),
        body: rot(p.body),
        hips: rot(p.hips),
        torso: rot(p.torso),
        head: rot(p.head),
        arms: p.arms.map(rot),
        legs: p.legs.map(rot),
    };
    fallen.bodies.push(Snapshot {
        kind: enemy.kind,
        at: transform.translation,
        rotation: transform.rotation,
        seed: rig.seed,
        limbs: enemy.limbs,
        flags: enemy.pose,
        speed: rig.speed,
        hurt: rig.hurt,
        pose,
        time: time.elapsed_secs(),
    });
}

/// A husk body left lying where it fell.
#[derive(Component)]
pub(super) struct Corpse {
    parts: Parts,
    kind: u16,
    death: u8,
    t: f32,
    /// Which way it falls (husk space) and how far it can slide or be thrown.
    push: Vec3,
    travel: f32,
    side: f32,
    seed: f32,
    start: Pose,
    life: f32,
    /// How fast it is falling (killed mid-leap, on a jump, or thrown off a ledge, the body
    /// drops before it lies still), the height it last came to rest at, and how far it is
    /// tipped to lie along a slope (a stairway).
    fall: f32,
    rest: f32,
    tilt: f32,
}

/// Where a corpse should lie: how far to tip it so it lies along the floor under it (head
/// end up a stairway, or down one), and the height for its root. `rest` is the height it
/// lay at last frame: it can step up a stair, but never onto a table.
fn settle(map: &oz_core::worldgen::World, statics: &oz_core::collide::StaticWorld, root: &Transform, pose: &Pose, scale: f32, rest: f32) -> (f32, f32) {
    let origin = root.translation + root.rotation * Vec3::new(pose.lift.x, 0.0, pose.lift.z);
    let up = root.rotation * pose.body * Vec3::Y;
    let flat = Vec3::new(up.x, 0.0, up.z);
    // 0 standing, 1 flat on the floor.
    let lying = flat.length().clamp(0.0, 1.0);
    let along = flat.normalize_or_zero();
    let floor = |at: Vec3, reach: f32| oz_sim::player::ground_under(map, statics, at.x, at.z, rest + 0.35 + reach);
    let feet_at = origin + along * 0.25 * scale * lying;
    let head_at = origin + along * 1.25 * scale * lying;
    let feet = floor(feet_at, 0.0);
    if lying < 0.3 {
        return (0.0, feet);
    }
    // A stairway climbs about 0.75 m per metre at most.
    let head = floor(head_at, scale * 0.75);
    let mid = floor((feet_at + head_at) * 0.5, scale * 0.4);
    let length = (head_at - feet_at).length().max(0.3);
    let tilt = ((head - feet) / length).atan().clamp(-0.75, 0.75) * ((lying - 0.3) / 0.5).clamp(0.0, 1.0);
    // Resting on the highest of the three, so no step edge pokes through it.
    let middle_line = (feet + head) * 0.5;
    let lift = (mid - middle_line).max(0.0);
    (tilt, feet + lift)
}

/// Pairs each husk death the server announced with the body that just vanished there, and
/// lays a corpse down in its place.
#[allow(clippy::too_many_arguments)]
/// How high each kind's voice sits: the big ones rumble, the quick ones shrill.
fn voice_pitch(kind: u16) -> f32 {
    match kind {
        kind::JUGGERNAUT => 0.55,
        kind::BRUTE => 0.7,
        kind::LEAPER | kind::CRAWLER => 1.3,
        kind::SPITTER => 1.15,
        _ => 1.0,
    }
}

pub(super) fn raise_corpses(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<Art>,
    statics: Res<Statics>,
    map: Res<Map>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: ResMut<HuskMeshes>,
    mut fallen: ResMut<Fallen>,
    mut events: MessageReader<FxEvent>,
    mut sounds: MessageWriter<PlaySfx>,
    mut corpses: Query<(Entity, &mut Corpse)>,
) {
    let now = time.elapsed_secs();
    for event in events.read() {
        match *event {
            FxEvent::EnemyDied { at, kind } => {
                fallen.deaths.push((at, kind, now));
                let pitch = voice_pitch(kind) * (0.94 + (at.x * 7.3 + at.z * 3.1).sin().abs() * 0.12);
                sounds.write(PlaySfx::new(Sfx::HuskDeath, Some(at + Vec3::Y * 1.2)).quiet(0.55).pitched(pitch));
            }
            FxEvent::Explosion { at, radius } => fallen.blasts.push((at, radius, now)),
            _ => {}
        }
    }
    fallen.blasts.retain(|b| now - b.2 < 0.5);
    let fallen = &mut *fallen;
    let mut i = 0;
    while i < fallen.deaths.len() {
        let (at, kind, _) = fallen.deaths[i];
        let found = fallen.bodies.iter().position(|b| b.kind == kind && b.at.xz().distance(at.xz()) < 1.6);
        let Some(index) = found else {
            i += 1;
            continue;
        };
        fallen.deaths.swap_remove(i);
        let body = fallen.bodies.swap_remove(index);
        // Too many lying about: the oldest start sinking now.
        let count = corpses.iter().count();
        if count >= MAX_CORPSES {
            let mut all: Vec<_> = corpses.iter_mut().collect();
            all.sort_by(|a, b| b.1.t.total_cmp(&a.1.t));
            for (_, corpse) in all.iter_mut().take(count + 1 - MAX_CORPSES) {
                corpse.life = corpse.life.min(corpse.t);
            }
        }
        // How it goes down.
        let blast = fallen.blasts.iter().filter(|b| b.0.distance(body.at) < b.1 * 1.5).map(|b| b.0).next();
        let local = |dir: Vec3| (body.rotation.inverse() * dir).with_y(0.0).normalize_or(Vec3::Z);
        let pick = hash(body.seed * 17.0 + now);
        let crawling = body.kind == kind::CRAWLER || body.flags & oz_sim::enemy::pose::CRAWL != 0;
        let leg = match body.limbs & limb::LEGS {
            limb::LEFT_LEG => Some(-1.0),
            limb::RIGHT_LEG => Some(1.0),
            _ => None,
        };
        let (death, push) = if let Some(from) = blast {
            (death::FLUNG, local(body.at - from))
        } else if crawling {
            (death::FLOP, Vec3::Z)
        } else if body.flags & oz_sim::enemy::pose::LEAP != 0 || body.flags & oz_sim::enemy::pose::COIL != 0 && body.speed > 3.0 {
            (death::DIVE, Vec3::NEG_Z)
        } else if body.flags & oz_sim::enemy::pose::DAZED != 0 {
            (death::REEL, Vec3::Z)
        } else if let Some(side) = leg {
            (death::TOPPLE, Vec3::X * side)
        } else if body.hurt > 0.2 && pick < 0.45 {
            (death::BACKWARD, Vec3::Z)
        } else if kind::heavy(body.kind) {
            ([death::CRUMPLE, death::SLUMP, death::BACKWARD][(pick * 3.0) as usize % 3], Vec3::Z)
        } else if body.speed > 3.0 {
            // Running flat out: it pitches forward and skids.
            (if pick < 0.6 { death::DIVE } else { death::CRUMPLE }, Vec3::NEG_Z)
        } else {
            ([death::CRUMPLE, death::TWIST, death::SLUMP, death::BACKWARD, death::CRUMPLE][(pick * 5.0) as usize % 5], Vec3::Z)
        };
        // How far it can slide or fly before it meets a wall.
        let reach = match death {
            death::FLUNG => 2.6,
            death::DIVE => 1.4,
            death::BACKWARD => 0.8,
            _ => 0.4,
        };
        let world = body.rotation * push;
        let from = body.at + Vec3::Y * 0.8;
        let travel = statics.raycast(from, world, reach + 0.4).map_or(reach, |(d, _)| (d - 0.4).max(0.0));
        let root = commands.spawn((MatchEntity, Transform::from_translation(body.at).with_rotation(body.rotation), Visibility::Inherited)).id();
        let parts = build(&mut commands, &art, &mut meshes, &mut cache, body.kind, root);
        // Lost limbs stay lost; X eyes.
        for (bit, index) in [(limb::LEFT_ARM, 0), (limb::RIGHT_ARM, 1), (limb::LEFT_LEG, 2), (limb::RIGHT_LEG, 3)] {
            if body.limbs & bit != 0 {
                let mesh = if index < 2 { parts.arm_meshes[index] } else { parts.leg_meshes[index - 2] };
                commands.entity(mesh).insert(Visibility::Hidden);
                commands.entity(parts.stumps[index]).insert(Visibility::Inherited);
            }
        }
        commands.entity(parts.faces[face::DEAD as usize]).insert(Visibility::Inherited);
        // Start exactly where the live body left off.
        let scale = Vec3::splat(kind_scale(body.kind));
        commands.entity(parts.body).insert(Transform { translation: body.pose.lift, rotation: body.pose.body, scale });
        let side = if push.x.abs() > 0.3 { push.x.signum() } else if pick > 0.5 { 1.0 } else { -1.0 };
        // Killed on its feet: it lies where it stood. Killed in the air: it falls from there.
        let rest = oz_sim::player::ground_under(&map, &statics, body.at.x, body.at.z, body.at.y + 0.3).min(body.at.y);
        let corpse = Corpse { parts, kind: body.kind, death, t: 0.0, push, travel, side, seed: body.seed, start: body.pose, life: CORPSE_SECONDS + hash(body.seed) * 2.0, fall: 0.0, rest, tilt: 0.0 };
        commands.entity(root).insert(corpse);
    }
    // Bodies that went without a death (round cleared, a husk turned crawler) are forgotten;
    // so are deaths whose body is long gone.
    fallen.bodies.retain(|b| now - b.time < 0.6);
    fallen.deaths.retain(|d| now - d.2 < 0.6);
}

/// Each body's fall, a few twitches, the screen flickering out, then sinking away.
pub(super) fn animate_corpses(
    mut commands: Commands,
    time: Res<Time>,
    statics: Res<Statics>,
    map: Res<Map>,
    mut sounds: MessageWriter<PlaySfx>,
    mut corpses: Query<(Entity, &mut Corpse, &mut Transform)>,
    mut joints: Query<&mut Transform, Without<Corpse>>,
    mut visibility: Query<&mut Visibility, Without<Corpse>>,
) {
    let dt = time.delta_secs().clamp(1e-4, 0.05);
    for (entity, mut corpse, mut root) in &mut corpses {
        let was = corpse.t;
        corpse.t += dt;
        let t = corpse.t;
        // The thud as it hits the floor, and the screen going off.
        let crossed = |at: f32| was < at && t >= at;
        if crossed(landing(corpse.death)) {
            sounds.write(PlaySfx::new(Sfx::BodyFall, Some(root.translation)).quiet(if kind::heavy(corpse.kind) { 1.0 } else { 0.7 }));
        }
        if crossed(1.6 + hash(corpse.seed) * 1.2) {
            sounds.write(PlaySfx::new(Sfx::ScreenOff, Some(root.translation + Vec3::Y * 0.4)).quiet(0.5));
        }
        let mut pose = death_pose(&corpse, t);
        // Sinking away at the end.
        if t > corpse.life {
            let sink = t - corpse.life;
            pose.lift.y -= sink * 0.45;
            if sink > 1.8 {
                commands.entity(entity).despawn();
                continue;
            }
        }
        // Out of the live pose over the first moments.
        let take = smooth(t / 0.22);
        let mut pose = corpse.start.blend(&pose, take);
        // Settle like a ragdoll on whatever is really under it: the body slides, is thrown
        // and topples, so the floor is found where it ends up (not where it died), it drops
        // off ledges and down stairs, steps up onto stairs, and a body lying on a stairway
        // lies along the steps instead of hanging over them.
        let sinking = t > corpse.life;
        let (tilt, target) = settle(&map, &statics, &root, &pose, kind_scale(corpse.kind), corpse.rest);
        if !sinking {
            let y = root.translation.y;
            if y > target + 0.005 {
                corpse.fall -= 20.0 * dt;
                root.translation.y = (y + corpse.fall * dt).max(target);
                if root.translation.y <= target && corpse.fall < -3.0 {
                    sounds.write(PlaySfx::new(Sfx::BodyFall, Some(root.translation)).quiet(0.7));
                }
            } else {
                // Onto a higher step: eased up, never popped.
                root.translation.y += (target - y) * (dt * 14.0).min(1.0);
            }
            if root.translation.y <= target + 0.005 {
                corpse.fall = 0.0;
            }
            corpse.rest = root.translation.y;
            // The lean along the slope eases in too.
            corpse.tilt += (tilt - corpse.tilt) * (dt * 10.0).min(1.0);
        }
        if corpse.tilt.abs() > 1e-3 {
            // Tilt about the body's own pivot (its feet), in world space.
            let up = root.rotation * pose.body * Vec3::Y;
            let along = Vec3::new(up.x, 0.0, up.z).normalize_or_zero();
            let axis = along.cross(Vec3::Y).normalize_or_zero();
            if axis != Vec3::ZERO {
                let world = Quat::from_axis_angle(axis, corpse.tilt);
                pose.body = root.rotation.inverse() * world * root.rotation * pose.body;
            }
        }
        let parts = corpse.parts;
        let mut set = |e: Entity, rot: Quat| {
            if let Ok(mut j) = joints.get_mut(e) {
                j.rotation = rot;
            }
        };
        set(parts.hips, pose.hips);
        set(parts.torso, pose.torso);
        set(parts.head, pose.head);
        for i in 0..2 {
            set(parts.arms[i], pose.arms[i]);
            set(parts.legs[i], pose.legs[i]);
        }
        if let Ok(mut body) = joints.get_mut(parts.body) {
            body.translation = pose.lift;
            body.rotation = pose.body;
        }
        // The screen dies: X eyes, a flicker, then dark.
        let off_at = 1.6 + hash(corpse.seed) * 1.2;
        let lit = t < off_at || (t < off_at + 0.4 && ((t * 26.0) as u32).is_multiple_of(2));
        if let Ok(mut v) = visibility.get_mut(parts.faces[face::DEAD as usize]) {
            let want = if lit { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    }
}

/// When a falling body hits the floor, by how it fell.
fn landing(death: u8) -> f32 {
    match death {
        death::SLUMP => 1.6,
        death::REEL => 1.3,
        death::FLUNG => 0.7,
        death::BACKWARD | death::TOPPLE | death::FLOP => 0.5,
        death::DIVE => 0.4,
        _ => 0.72,
    }
}

/// Where every joint of a falling husk is, `t` seconds after it died.
fn death_pose(c: &Corpse, t: f32) -> Pose {
    let drop = |x: f32| x.clamp(0.0, 1.0).powi(2);
    // A little bounce on landing, and loose limbs wobbling after.
    let settle = |t0: f32, amount: f32| if t > t0 { amount * (-(t - t0) * 8.0).exp() * ((t - t0) * 24.0).sin() } else { 0.0 };
    let flop = |t0: f32, phase: f32| if t > t0 { ((t - t0) * 14.0 + phase).sin() * (-(t - t0) * 4.0).exp() } else { 0.0 };
    // Now and then, a last twitch.
    let twitch = {
        let beat = (t * 2.0).floor();
        if t > 1.0 && t < 4.5 && hash(beat + c.seed * 5.0) < 0.22 { ((t * 2.0).fract() * PI).sin() * 0.3 } else { 0.0 }
    };
    let side = c.side;
    let flat = |angle: f32| Vec3::Y * 0.2 * angle.sin().abs().min(1.0);
    let mut pose = Pose::REST;
    match c.death {
        death::BACKWARD => {
            // Knocked off its feet onto its back, arms thrown up.
            let fall = drop(t / 0.5);
            let a = 1.5 * fall + settle(0.5, 0.12);
            pose.lift = c.push * c.travel * smooth(t / 0.55) + flat(a);
            pose.body = lean(-a);
            pose.torso = lean(-0.2 * smooth(t / 0.3));
            pose.head = lean(-0.5 * smooth(t / 0.3) + 0.3 * flop(0.5, 0.0)) * twist(0.6 * side * fall);
            for i in 0..2 {
                pose.arms[i] = limb_at(2.2 * smooth(t / 0.35) + 0.4 * flop(0.5, i as f32), 0.6, SIDES[i]);
                pose.legs[i] = limb_at(0.6 * smooth(t / 0.3) - 0.3 * fall + 0.2 * flop(0.5, 2.0 + i as f32), 0.1, SIDES[i]);
            }
        }
        death::TWIST => {
            // Spun round by the hit, then over sideways.
            let spin = smooth(t / 0.5);
            let over = drop((t - 0.25) / 0.45);
            let a = 1.5 * over + settle(0.7, 0.1);
            pose.lift = Vec3::new(side * 0.3 * over, -0.1 * smooth(t / 0.3), 0.0) + flat(a);
            pose.body = twist(side * 1.8 * spin) * roll(-side * a);
            pose.torso = lean(0.25 * spin) * twist(side * 0.4 * spin);
            pose.head = roll(-side * 0.5 * spin) * lean(0.2);
            for i in 0..2 {
                pose.arms[i] = limb_at(0.6 * spin + 0.5 * flop(0.7, i as f32), 0.4 + 0.9 * spin * if SIDES[i] == side { 1.0 } else { 0.3 }, SIDES[i]);
                pose.legs[i] = limb_at(0.4 * spin * SIDES[i] * side, 0.1, SIDES[i]);
            }
        }
        death::SLUMP => {
            // Sits down heavily, head dropping, then slumps over.
            let sit = smooth(t / 0.45);
            let over = drop((t - 1.1) / 0.5);
            let a = 1.3 * over + settle(1.6, 0.1);
            pose.lift = Vec3::new(side * 0.25 * over, -0.6 * sit, 0.0) + flat(a) * 0.5;
            pose.body = roll(-side * a);
            pose.torso = lean(0.45 * sit + 0.05 * (t * 2.0).sin() * (1.0 - over));
            pose.head = lean(0.9 * sit + twitch * 0.5);
            for i in 0..2 {
                pose.arms[i] = limb_at(0.25 * sit + 0.3 * flop(1.6, i as f32), 0.2, SIDES[i]);
                pose.legs[i] = limb_at(1.5 * sit, 0.2 * sit, SIDES[i]);
            }
        }
        death::FLUNG => {
            // Thrown off its feet by the blast, tumbling through the air.
            let k = smooth(t / 0.7);
            let air = (t / 0.7).min(1.0);
            let arc = (air * PI).sin() * 1.1 * (c.travel / 2.6).max(0.3);
            let axis = Vec3::Y.cross(c.push).normalize_or(Vec3::X);
            let a = (FRAC_PI_2 + TAU * 0.5) * k + settle(0.7, 0.1);
            pose.lift = c.push * c.travel * k + Vec3::Y * (arc + 0.2 * k);
            pose.body = Quat::from_axis_angle(axis, a);
            let wild = (t * 18.0).sin() * (1.0 - k);
            pose.torso = lean(0.3 * wild);
            pose.head = lean(0.5 * wild + 0.4 * flop(0.7, 0.0));
            for i in 0..2 {
                pose.arms[i] = limb_at(1.6 + 1.2 * wild * SIDES[i] + 0.4 * flop(0.7, i as f32), 0.8, SIDES[i]);
                pose.legs[i] = limb_at(0.8 * wild * SIDES[i], 0.3, SIDES[i]);
            }
        }
        death::TOPPLE => {
            // Its one leg goes and it keels over onto the missing side, a hand thrown out.
            let over = drop((t - 0.08) / 0.5);
            let a = 1.5 * over + settle(0.58, 0.12);
            pose.lift = Vec3::new(side * 0.35 * over, 0.0, 0.0) + flat(a);
            pose.body = roll(-side * a);
            pose.torso = roll(-side * 0.3 * smooth(t / 0.3));
            pose.head = roll(side * 0.4 * over) * lean(0.2);
            for i in 0..2 {
                let reaching = SIDES[i] == side;
                pose.arms[i] = limb_at(if reaching { 0.4 } else { 0.3 } + 0.3 * flop(0.58, i as f32), if reaching { 1.4 * smooth(t / 0.3) } else { 0.2 }, SIDES[i]);
                pose.legs[i] = limb_at(0.2, 0.1, SIDES[i]);
            }
        }
        death::FLOP => {
            // Rolls over onto its back, claws pawing at the air, then still.
            let k = smooth(t / 0.6);
            pose.body = roll(side * PI * k);
            pose.lift = Vec3::Y * 0.3 * (k * PI).sin() + Vec3::Y * 0.25 * k;
            pose.torso = lean(1.35);
            pose.head = lean(-0.6 + twitch);
            let paw = (t * 12.0).sin() * (-t * 1.8).exp();
            for i in 0..2 {
                pose.arms[i] = limb_at(1.4 + paw * SIDES[i] * 0.6, 0.5, SIDES[i]);
                pose.legs[i] = limb_at(-0.3, 0.2, SIDES[i]);
            }
        }
        death::DIVE => {
            // Pitches forward mid-stride and skids along on its face.
            let a = 1.5 * drop(t / 0.4) + settle(0.4, 0.1);
            pose.lift = c.push * c.travel * smooth(t / 0.8) + flat(a);
            pose.body = lean(a);
            pose.torso = lean(0.2);
            pose.head = lean(-0.4) * twist(side * 0.9 * smooth(t / 0.5));
            for i in 0..2 {
                pose.arms[i] = limb_at(2.8 * smooth(t / 0.4) + 0.3 * flop(0.4, i as f32), 0.4, SIDES[i]);
                pose.legs[i] = limb_at(-0.3 * SIDES[i] * side, 0.1, SIDES[i]);
            }
        }
        death::REEL => {
            // Staggers round in a circle, then goes down.
            let turn = smooth(t / 1.0);
            let over = drop((t - 0.8) / 0.5);
            let a = 1.5 * over + settle(1.3, 0.1);
            pose.lift = Vec3::new(side * 0.3 * over, 0.0, 0.0) + flat(a);
            pose.body = twist(side * 2.6 * turn) * roll(-side * a) * roll((t * 6.0).sin() * 0.1 * (1.0 - over));
            pose.torso = lean(0.2 + (t * 5.0).sin() * 0.15 * (1.0 - over));
            pose.head = lean(0.4) * roll((t * 4.0).sin() * 0.4 * (1.0 - over));
            for i in 0..2 {
                pose.arms[i] = limb_at(0.3 + (t * 6.0 + i as f32 * PI).sin() * 0.4 * (1.0 - over), 0.4, SIDES[i]);
                pose.legs[i] = limb_at((t * 7.0 + i as f32 * PI).sin() * 0.3 * (1.0 - over), 0.1, SIDES[i]);
            }
        }
        _ => {
            // Knees buckle, then it pitches forward onto its face.
            let knees = smooth(t / 0.32);
            let over = drop((t - 0.28) / 0.45);
            let a = 1.45 * over + settle(0.73, 0.12);
            let heavy = if kind::heavy(c.kind) { 0.8 } else { 1.0 };
            pose.lift = Vec3::new(0.0, -0.35 * knees * (1.0 - over), -0.3 * over) + flat(a);
            pose.body = lean(a * heavy) * roll(side * 0.15 * over);
            pose.torso = lean(0.4 * knees * (1.0 - over));
            pose.head = lean(-0.3 * over) * twist(side * (0.9 * over + twitch));
            for i in 0..2 {
                pose.arms[i] = limb_at(0.4 * knees + 2.2 * over + 0.5 * flop(0.73, i as f32) + if i == 0 { twitch } else { 0.0 }, 0.3, SIDES[i]);
                pose.legs[i] = limb_at(0.9 * knees * (1.0 - over), 0.1, SIDES[i]);
            }
        }
    }
    pose
}

/// One husk in the developer's pose gallery.
#[derive(Component)]
pub(super) struct Gallery {
    slot: usize,
    centre: Vec3,
    born: f32,
}

/// Developer pose gallery: `OPNIX_HUSK_GALLERY=gaits|moves|rise|hurt|deaths` lines up a row of
/// puppet husks in front of the local player, each showing one walk, move, wound or death
/// on a loop, for screenshots. They are not part of the game: nothing hunts with them.
#[allow(clippy::too_many_arguments)]
pub(super) fn gallery(
    mut commands: Commands,
    time: Res<Time>,
    mut ids: ResMut<oz_sim::net::NetIds>,
    me: Query<&Transform, (With<LocalPlayer>, Without<Gallery>)>,
    mut puppets: Query<(Entity, &Gallery, &mut Transform, &mut Enemy, &mut Health, Option<&mut HuskRig>)>,
    mut fx: MessageWriter<FxEvent>,
    mut spawned: Local<Vec<f32>>,
) {
    let Ok(mode) = std::env::var("OPNIX_HUSK_GALLERY") else { return };
    let Ok(eye) = me.single() else { return };
    let now = time.elapsed_secs();
    let slots: &[(u16, u8)] = match mode.as_str() {
        // (kind, what it shows)
        "moves" => &[(kind::HUSK, 0), (kind::HUSK, 1), (kind::HUSK, 2), (kind::JUGGERNAUT, 3), (kind::LEAPER, 4), (kind::LEAPER, 5), (kind::SPITTER, 6), (kind::SHRIEKER, 7)],
        "rise" => &[(kind::HUSK, 16), (kind::LEAPER, 16), (kind::BRUTE, 16), (kind::SPITTER, 16)],
        "hurt" => &[(kind::HUSK, 8), (kind::HUSK, 9), (kind::HUSK, 10), (kind::CRAWLER, 11), (kind::CRAWLER, 12), (kind::HUSK, 13), (kind::BRUTE, 14), (kind::VOLT, 15)],
        "deaths" => &[(kind::HUSK, 20), (kind::HUSK, 21), (kind::HUSK, 22), (kind::HUSK, 23), (kind::BRUTE, 24), (kind::CRAWLER, 25), (kind::HUSK, 26), (kind::HUSK, 27)],
        _ => &[(kind::HUSK, 30), (kind::HUSK, 31), (kind::HUSK, 32), (kind::HUSK, 33), (kind::HUSK, 34), (kind::BRUTE, 35), (kind::LEAPER, 36), (kind::SHRIEKER, 37)],
    };
    let forward = (eye.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y);
    let centre = |slot: usize| eye.translation + forward * 4.5 + right * (slot as f32 - (slots.len() as f32 - 1.0) * 0.5) * 1.3;
    if spawned.is_empty() {
        spawned.resize(slots.len(), -1.0);
        // A work light over the row, so it shows up on the darkest map.
        let over = eye.translation + forward * 3.5 + Vec3::Y * 3.5;
        commands.spawn((MatchEntity, PointLight { intensity: 900_000.0, range: 14.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(over)));
    }
    // Bring back any that are missing (dead puppets come back after a pause).
    for (slot, &(kind, _)) in slots.iter().enumerate() {
        if puppets.iter().any(|(_, g, ..)| g.slot == slot) || now - spawned[slot] < 2.5 && spawned[slot] >= 0.0 {
            continue;
        }
        spawned[slot] = now;
        let at = centre(slot);
        let facing = Quat::from_rotation_y(f32::atan2(forward.x, forward.z));
        commands.spawn((MatchEntity, ids.next(), Gallery { slot, centre: at, born: now }, Enemy { kind, think: f32::MAX, ..default() }, Health::full(1.0e6), Transform::from_translation(at).with_rotation(facing)));
    }
    for (entity, g, mut transform, mut enemy, mut health, rig) in &mut puppets {
        let show = slots.get(g.slot).map_or(0, |s| s.1);
        let age = now - g.born;
        let cycle = age % 3.0;
        health.hp = health.max;
        enemy.pose = 0;
        enemy.melee_progress = 0;
        let mut walk = 0.0;
        let face_me = Quat::from_rotation_y(f32::atan2(forward.x, forward.z));
        transform.rotation = face_me;
        transform.translation = g.centre;
        let swing = |enemy: &mut Enemy, style: u8, rig: Option<Mut<HuskRig>>| {
            if let Some(mut rig) = rig {
                rig.swing = style;
            }
            let s = (cycle / 1.0).min(1.0);
            if s < 1.0 {
                if enemy.melee_progress == 0 && cycle < 0.05 {
                    enemy.attacks = enemy.attacks.wrapping_add(1);
                }
                enemy.melee_progress = (s * 255.0).clamp(1.0, 255.0) as u8;
            }
        };
        match show {
            0..=3 => swing(&mut enemy, show, rig),
            4 => enemy.pose = if cycle < 1.5 { flag::COIL } else { flag::LEAP },
            5 => enemy.pose = flag::CLIMB,
            // Out of the ground, over and over.
            16 => {
                if let Some(mut rig) = rig
                    && cycle < time.delta_secs()
                {
                    rig.comes = COMES;
                }
            }
            6 | 7 => enemy.pose = if cycle < 1.2 { flag::CAST } else { 0 },
            8 => enemy.pose = flag::DAZED,
            9 => {
                enemy.limbs = limb::LEFT_LEG;
                walk = 1.6;
            }
            10 => {
                enemy.limbs = limb::RIGHT_ARM;
                swing(&mut enemy, 1, rig);
            }
            11 => {
                enemy.limbs = limb::LEFT_ARM;
                walk = 1.2;
            }
            12 => walk = 1.0,
            13 => {
                enemy.pose = flag::FRENZY;
                walk = 3.5;
            }
            14 => enemy.pose = flag::TEAR,
            15 => {
                if cycle < 0.05 {
                    health.hp = health.max * 0.7;
                }
                walk = 1.0;
            }
            20..=27 => {
                if let Some(mut rig) = rig {
                    rig.speed = 0.0;
                    rig.hurt = if show == 21 { 0.3 } else { 0.0 };
                }
                if show == 23 {
                    enemy.limbs = limb::RIGHT_LEG;
                }
                if show == 26 {
                    enemy.pose = flag::DAZED;
                }
                if age > 1.5 {
                    if show == 22 {
                        fx.write(FxEvent::Explosion { at: g.centre + forward * 1.2, radius: 2.5 });
                    }
                    fx.write(FxEvent::EnemyDied { at: transform.translation + Vec3::Y, kind: enemy.kind });
                    commands.entity(entity).despawn();
                }
            }
            n => {
                // Gaits: walking (first four) or running (the rest) round a little circle.
                if let Some(mut rig) = rig {
                    rig.gait = (n - 30) % 4;
                }
                walk = if n < 34 { 1.2 } else { 4.0 };
            }
        }
        if walk > 0.0 {
            let a = age * walk / 1.1;
            let offset = Vec3::new(a.cos(), 0.0, a.sin()) * 1.1;
            let tangent = Vec3::new(-a.sin(), 0.0, a.cos());
            transform.translation = g.centre + offset - forward * 1.0;
            transform.rotation = Quat::from_rotation_y(f32::atan2(-tangent.x, -tangent.z));
        }
    }
}
