//! The second half of everybody out there: what each of them wears, carries and has for a head. Each has
//! to be told from the others by its outline alone, in the fog, before it has seen you.

use super::{
    bodies::{Body, Limb, Suit, add, beast, frame, man::*},
    foes::Kind,
};
use glam::Vec3;
use oz_core::model::{BlockModel, Paint as P};
use std::f32::consts::TAU;

fn b() -> BlockModel {
    BlockModel::new()
}

fn suit(shell: P, trim: P, joint: P, eye: P, broad: f32, thick: f32) -> Suit {
    Suit { shell, trim, joint, eye, broad, thick }
}

/// A plain face to put things round.
fn face(skin: P, eye: P) -> BlockModel {
    b().cube(skin, [0.0, 0.14, 0.0], [0.2, 0.25, 0.21]).cube(P::Dark, [0.0, 0.165, -0.107], [0.16, 0.05, 0.01]).cube(eye, [-0.042, 0.165, -0.114], [0.035, 0.022, 0.01]).cube(eye, [0.042, 0.165, -0.114], [0.035, 0.022, 0.01])
}

/// A body that hangs in the air between two wings: the model of one wing is that of the right one.
fn winged(core: BlockModel, up: f32, root: Vec3, wing: impl Fn(f32) -> BlockModel) -> Body {
    let mut limbs = vec![Limb { on: None, at: Vec3::new(0.0, up, 0.0), model: core }];
    for x in [-1.0_f32, 1.0] { limbs.push(Limb { on: Some(0), at: root * Vec3::new(x, 1.0, 1.0), model: wing(x) }) }
    Body { limbs, size: 1.0 }
}

/// The body of one of the later kinds, or nothing for the others.
pub fn of(kind: Kind, look: u32) -> Option<Body> {
    let size = kind.facts().tall / 1.8;
    let pick = |all: [P; 4]| all[(look % 4) as usize];
    Some(match kind {
        Kind::Bellhop => {
            let mut n = frame(&suit(P::Carpet, P::Gold, P::Dark, P::Glow, 0.92, 0.82), size);
            n.limbs[HEAD].model = face(P::Porcelain, P::Glow).cylinder(P::Carpet, [0.05, 0.31, 0.0], [0.2, 0.1, 0.2]).rotated([0.0, 0.0, -14.0]).cube(P::Red, [0.0, 0.07, -0.107], [0.11, 0.02, 0.01]);
            for x in [-0.08, 0.08] { for y in 0..4 { add(&mut n, CHEST, b().shard(P::Gold, [x, 0.12 + 0.08 * y as f32, -0.142], [0.03, 0.03, 0.03])) } }
            let case = |p: P, tall: f32| b().cube(p, [0.0, -0.36 - tall / 2.0, 0.0], [0.17, tall, 0.5]).cube(P::Gold, [0.0, -0.36, 0.0], [0.05, 0.05, 0.14]).cube(P::Walnut, [0.0, -0.36 - tall / 2.0, 0.17], [0.18, tall + 0.01, 0.04]).cube(P::Walnut, [0.0, -0.36 - tall / 2.0, -0.17], [0.18, tall + 0.01, 0.04]).cube(P::Red, [0.09, -0.42 - tall / 3.0, -0.05], [0.01, 0.03, 0.03]);
            add(&mut n, FORE_L, case(P::Oak, 0.36));
            add(&mut n, FORE_R, case(P::Teal, 0.3));
            // And three more on the back.
            add(&mut n, CHEST, b().cube(P::Coral, [0.0, 0.15, 0.27], [0.56, 0.3, 0.24]).cube(P::Walnut, [0.02, 0.42, 0.26], [0.46, 0.22, 0.22]).cube(P::Mustard, [-0.03, 0.63, 0.26], [0.36, 0.18, 0.2]).segment(P::Linen, [-0.15, 0.72, 0.3], [-0.15, 0.0, 0.3], 0.03));
            n
        }
        Kind::Doll | Kind::LittleDoll => {
            let coat = pick([P::Carpet, P::Teal, P::Mustard, P::Purple]);
            let mut n = frame(&suit(coat, P::Gold, P::Walnut, P::Dark, 1.1, 0.9), size);
            // A bell of painted wood from the neck to the knees, with a seam round it that is not quite shut.
            n.limbs[CHEST].model = b().shard(coat, [0.0, 0.2, 0.0], [0.86, 0.8, 0.8]).cylinder(coat, [0.0, -0.02, 0.0], [0.8, 0.5, 0.74]).cylinder(P::Dark, [0.0, 0.14, 0.0], [0.86, 0.03, 0.8]).cylinder(P::Gold, [0.0, -0.27, 0.0], [0.82, 0.05, 0.76]).shard(P::Cream, [0.0, 0.2, -0.3], [0.44, 0.5, 0.26]).shard(P::Carpet, [0.0, 0.22, -0.42], [0.14, 0.14, 0.06]).shard(P::Leaf, [-0.12, 0.14, -0.41], [0.12, 0.07, 0.05]).shard(P::Leaf, [0.12, 0.14, -0.41], [0.12, 0.07, 0.05]).shard(P::Red, [-0.1, 0.32, -0.39], [0.09, 0.09, 0.05]).shard(P::Red, [0.1, 0.32, -0.39], [0.09, 0.09, 0.05]);
            n.limbs[HEAD].model = b().shard(coat, [0.0, 0.14, 0.02], [0.48, 0.52, 0.48]).shard(P::Porcelain, [0.0, 0.13, -0.12], [0.32, 0.36, 0.22]).cube(P::Dark, [-0.06, 0.16, -0.225], [0.05, 0.035, 0.015]).cube(P::Dark, [0.06, 0.16, -0.225], [0.05, 0.035, 0.015]).shard(P::Rose, [-0.09, 0.09, -0.215], [0.06, 0.05, 0.02]).shard(P::Rose, [0.09, 0.09, -0.215], [0.06, 0.05, 0.02]).cube(P::Red, [0.0, 0.06, -0.22], [0.06, 0.025, 0.015]).cube(P::Glow, [0.06, 0.16, -0.234], [0.018, 0.018, 0.008]);
            for (a, s) in [(ARM_L, -1.0_f32), (ARM_R, 1.0)] { n.limbs[a].at.x = 0.42 * s }
            n
        }
        Kind::PiggyBank => {
            let mut n = beast(P::Rose, P::Gold);
            n.limbs[0].model = b().shard(P::Rose, [0.0, 0.08, 0.04], [0.74, 0.7, 1.0]).shard(P::Coral, [0.0, -0.02, 0.04], [0.68, 0.56, 0.9]).cube(P::Dark, [0.0, 0.425, 0.05], [0.05, 0.03, 0.26]).cylinder(P::Gold, [0.0, 0.47, 0.05], [0.18, 0.03, 0.18]).rotated([90.0, 0.0, 90.0]).shard(P::Cream, [-0.3, 0.12, 0.05], [0.14, 0.2, 0.2]).shard(P::Cream, [0.3, 0.12, 0.05], [0.14, 0.2, 0.2]);
            n.limbs[1].model = b().shard(P::Rose, [0.0, 0.06, -0.1], [0.42, 0.42, 0.4]).cylinder(P::Coral, [0.0, 0.03, -0.3], [0.2, 0.12, 0.18]).rotated([90.0, 0.0, 0.0]).cube(P::Dark, [-0.04, 0.03, -0.365], [0.03, 0.05, 0.01]).cube(P::Dark, [0.04, 0.03, -0.365], [0.03, 0.05, 0.01]).cone(P::Rose, [-0.15, 0.27, -0.06], [0.14, 0.16, 0.08]).cone(P::Rose, [0.15, 0.27, -0.06], [0.14, 0.16, 0.08]).cube(P::Gold, [-0.12, 0.12, -0.27], [0.05, 0.05, 0.03]).cube(P::Gold, [0.12, 0.12, -0.27], [0.05, 0.05, 0.03]);
            n.limbs[2].model = b();
            n
        }
        Kind::Tuner => {
            let mut n = frame(&suit(P::Dark, P::Cream, P::Walnut, P::Dark, 0.92, 0.74), size);
            // No eyes. Two horns, as wide as he can hold his head up under.
            n.limbs[HEAD].model = b().cube(P::Bone, [0.0, 0.14, 0.0], [0.19, 0.27, 0.2]).cube(P::Linen, [0.0, 0.17, -0.02], [0.21, 0.07, 0.2]).cube(P::Dark, [0.0, 0.065, -0.105], [0.09, 0.015, 0.01]).cone(P::Gold, [-0.3, 0.2, 0.0], [0.4, 0.42, 0.4]).rotated([0.0, 0.0, -90.0]).cone(P::Gold, [0.3, 0.2, 0.0], [0.4, 0.42, 0.4]).rotated([0.0, 0.0, 90.0]).shard(P::Aether, [-0.42, 0.2, 0.0], [0.08, 0.16, 0.16]).shard(P::Aether, [0.42, 0.2, 0.0], [0.08, 0.16, 0.16]);
            add(&mut n, CHEST, b().cube(P::Cream, [0.0, 0.3, -0.132], [0.12, 0.3, 0.02]).cube(P::Dark, [0.0, -0.08, 0.13], [0.4, 0.7, 0.05]));
            for i in 0..7 { add(&mut n, CHEST, b().cube(if i % 3 == 1 { P::Dark } else { P::Ivory }, [i as f32 * 0.055 - 0.165, 0.08, -0.15], [0.05, 0.14, 0.02])) }
            // A tuning fork as long as his arm.
            add(&mut n, FORE_R, b().cylinder(P::Steel, [0.0, -0.42, 0.0], [0.05, 0.24, 0.05]).cube(P::Steel, [0.0, -0.55, 0.0], [0.2, 0.05, 0.05]).cube(P::Steel, [-0.08, -0.82, 0.0], [0.045, 0.5, 0.045]).cube(P::Steel, [0.08, -0.82, 0.0], [0.045, 0.5, 0.045]));
            n
        }
        Kind::Moth => winged(b().shard(P::Linen, [0.0, 0.0, 0.0], [0.24, 0.5, 0.26]).shard(P::Cream, [0.0, 0.24, -0.04], [0.32, 0.26, 0.3]).shard(P::Glow, [-0.08, 0.27, -0.17], [0.1, 0.1, 0.06]).shard(P::Glow, [0.08, 0.27, -0.17], [0.1, 0.1, 0.06]).segment(P::Walnut, [-0.05, 0.36, -0.06], [-0.2, 0.58, -0.12], 0.02).segment(P::Walnut, [0.05, 0.36, -0.06], [0.2, 0.58, -0.12], 0.02).segment(P::Iron, [-0.06, -0.12, -0.05], [-0.12, -0.38, -0.14], 0.02).segment(P::Iron, [0.06, -0.12, -0.05], [0.12, -0.38, -0.14], 0.02), 0.45, Vec3::new(0.08, 0.1, 0.04), |x| b().cube(P::Linen, [0.34 * x, 0.02, -0.06], [0.62, 0.02, 0.4]).cube(P::Walnut, [0.6 * x, 0.022, -0.06], [0.1, 0.022, 0.36]).shard(P::Dark, [0.34 * x, 0.03, -0.06], [0.2, 0.03, 0.2]).shard(P::Coral, [0.34 * x, 0.04, -0.06], [0.1, 0.03, 0.1]).cube(P::Cream, [0.24 * x, 0.0, 0.24], [0.4, 0.02, 0.3])),
        Kind::Gasman => {
            let mut n = frame(&suit(P::Olive, P::Mustard, P::Dark, P::Green, 1.05, 1.0), size);
            n.limbs[HEAD].model = b().shard(P::Olive, [0.0, 0.14, 0.0], [0.3, 0.36, 0.3]).cylinder(P::Green, [-0.07, 0.17, -0.14], [0.1, 0.04, 0.1]).rotated([90.0, 0.0, 0.0]).cylinder(P::Green, [0.07, 0.17, -0.14], [0.1, 0.04, 0.1]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.0, 0.04, -0.17], [0.13, 0.12, 0.13]).rotated([90.0, 0.0, 0.0]).segment(P::Dark, [0.0, 0.0, -0.16], [0.12, -0.3, -0.16], 0.05);
            // A tank with a dial, swollen further than it should be.
            add(&mut n, CHEST, b().cylinder(P::Mustard, [0.0, 0.26, 0.26], [0.44, 0.62, 0.4]).shard(P::Mustard, [0.0, 0.58, 0.26], [0.44, 0.24, 0.4]).cube(P::Dark, [0.0, 0.3, 0.26], [0.45, 0.08, 0.41]).shard(P::Green, [0.0, 0.3, 0.46], [0.16, 0.16, 0.05]).segment(P::Copper, [0.1, 0.66, 0.26], [0.2, 0.44, -0.08], 0.04).cube(P::Carpet, [0.0, 0.72, 0.26], [0.14, 0.04, 0.05]));
            n
        }
        Kind::Lamplighter => {
            let mut n = frame(&suit(P::Burnt, P::Copper, P::Iron, P::Spark, 0.92, 0.8), size);
            n.limbs[HEAD].model = b().cube(P::Iron, [0.0, 0.02, 0.0], [0.24, 0.04, 0.24]).cube(P::Spark, [0.0, 0.15, 0.0], [0.15, 0.2, 0.15]).cube(P::Iron, [-0.1, 0.15, -0.1], [0.025, 0.26, 0.025]).cube(P::Iron, [0.1, 0.15, -0.1], [0.025, 0.26, 0.025]).cube(P::Iron, [-0.1, 0.15, 0.1], [0.025, 0.26, 0.025]).cube(P::Iron, [0.1, 0.15, 0.1], [0.025, 0.26, 0.025]).cone(P::Iron, [0.0, 0.36, 0.0], [0.32, 0.18, 0.32]);
            add(&mut n, FORE_R, b().segment(P::Walnut, [0.0, -0.3, 0.7], [0.0, -0.34, -1.2], 0.04).cone(P::Copper, [0.0, -0.34, -1.2], [0.1, 0.12, 0.1]).shard(P::Spark, [0.0, -0.26, -1.22], [0.12, 0.2, 0.12]));
            add(&mut n, CHEST, b().cube(P::Burnt, [0.0, -0.1, 0.1], [0.46, 0.66, 0.1]).cylinder(P::Copper, [0.0, 0.3, 0.2], [0.24, 0.34, 0.2]).segment(P::Carpet, [-0.2, 0.44, -0.12], [0.2, 0.36, -0.14], 0.06));
            n
        }
        Kind::DrumMajor => {
            let mut n = frame(&suit(P::Carpet, P::Gold, P::Dark, P::Glow, 1.0, 0.86), size);
            n.limbs[HEAD].model = face(P::Porcelain, P::Glow).cylinder(P::Dark, [0.0, 0.48, 0.0], [0.27, 0.46, 0.27]).cylinder(P::Gold, [0.0, 0.29, 0.0], [0.29, 0.04, 0.29]).cube(P::Dark, [0.0, 0.265, -0.17], [0.2, 0.02, 0.12]).segment(P::Carpet, [0.0, 0.62, -0.13], [0.0, 0.84, -0.15], 0.07).cube(P::Gold, [0.0, 0.47, -0.14], [0.1, 0.12, 0.02]);
            add(&mut n, CHEST, b().cylinder(P::Cream, [0.0, 0.02, -0.42], [0.62, 0.3, 0.62]).cylinder(P::Carpet, [0.0, 0.02, -0.42], [0.64, 0.2, 0.64]).cylinder(P::Gold, [0.0, 0.16, -0.42], [0.66, 0.03, 0.66]).cylinder(P::Gold, [0.0, -0.12, -0.42], [0.66, 0.03, 0.66]).segment(P::Cream, [-0.2, 0.46, -0.1], [0.26, 0.1, -0.2], 0.05).cube(P::Gold, [-0.27, 0.46, 0.0], [0.16, 0.04, 0.24]).cube(P::Gold, [0.27, 0.46, 0.0], [0.16, 0.04, 0.24]));
            for a in [FORE_L, FORE_R] { add(&mut n, a, b().segment(P::Oak, [0.0, -0.3, 0.06], [0.0, -0.36, -0.36], 0.025).shard(P::Cream, [0.0, -0.36, -0.38], [0.08, 0.08, 0.08])) }
            n
        }
        Kind::Angel => winged(b().shard(P::Porcelain, [0.0, 0.0, 0.0], [0.3, 0.72, 0.28]).cone(P::Cream, [0.0, -0.26, 0.0], [0.46, 0.56, 0.42]).shard(P::Porcelain, [0.0, 0.44, 0.0], [0.24, 0.3, 0.25]).cube(P::Aether, [-0.05, 0.46, -0.115], [0.045, 0.02, 0.02]).cube(P::Aether, [0.05, 0.46, -0.115], [0.045, 0.02, 0.02]).cylinder(P::Aether, [0.0, 0.68, 0.0], [0.4, 0.025, 0.4]).cylinder(P::Dark, [0.0, 0.68, 0.0], [0.28, 0.03, 0.28]).segment(P::Porcelain, [-0.13, 0.2, 0.0], [-0.02, 0.14, -0.24], 0.06).segment(P::Porcelain, [0.13, 0.2, 0.0], [0.02, 0.14, -0.24], 0.06), 0.6, Vec3::new(0.1, 0.2, 0.12), |x| b().segment(P::Steel, [0.0, 0.0, 0.0], [0.5 * x, 0.26, 0.06], 0.05).cube(P::Porcelain, [0.3 * x, 0.02, 0.05], [0.5, 0.3, 0.03]).cube(P::Cream, [0.55 * x, 0.08, 0.06], [0.3, 0.5, 0.03]).cube(P::Porcelain, [0.72 * x, 0.18, 0.07], [0.14, 0.44, 0.03])),
        Kind::Undertaker => {
            let mut n = frame(&suit(P::Dark, P::Slate, P::Gunmetal, P::Violet, 0.92, 0.76), size);
            n.limbs[HEAD].model = face(P::Bone, P::Violet).cylinder(P::Dark, [0.0, 0.29, 0.0], [0.44, 0.03, 0.44]).cylinder(P::Dark, [0.0, 0.5, 0.0], [0.26, 0.42, 0.26]).cylinder(P::Purple, [0.0, 0.33, 0.0], [0.27, 0.06, 0.27]);
            add(&mut n, CHEST, b().cube(P::Dark, [0.0, -0.16, 0.1], [0.44, 0.9, 0.08]).cube(P::Cream, [0.0, 0.34, -0.132], [0.1, 0.2, 0.02]).cube(P::Walnut, [0.02, 0.14, 0.32], [0.52, 1.5, 0.26]).rotated([0.0, 0.0, 14.0]).cube(P::Gold, [0.02, 0.4, 0.46], [0.05, 0.34, 0.02]).rotated([0.0, 0.0, 14.0]).cube(P::Gold, [0.0, 0.46, 0.46], [0.2, 0.05, 0.02]).rotated([0.0, 0.0, 14.0]));
            add(&mut n, FORE_R, b().segment(P::Oak, [0.0, -0.3, 0.5], [0.0, -0.34, -0.7], 0.045).cube(P::Steel, [0.0, -0.35, -0.86], [0.25, 0.04, 0.34]));
            n
        }
        Kind::Ballerina => {
            let mut n = frame(&suit(P::Porcelain, P::Rose, P::Steel, P::Glow, 0.76, 0.6), size);
            n.limbs[HEAD].model = b().shard(P::Porcelain, [0.0, 0.14, 0.0], [0.2, 0.3, 0.23]).cube(P::Dark, [-0.04, 0.16, -0.1], [0.04, 0.012, 0.02]).cube(P::Dark, [0.04, 0.16, -0.1], [0.04, 0.012, 0.02]).shard(P::Walnut, [0.0, 0.23, 0.05], [0.22, 0.2, 0.22]).shard(P::Walnut, [0.0, 0.35, 0.05], [0.12, 0.12, 0.12]).cube(P::Gold, [0.0, 0.29, -0.05], [0.18, 0.03, 0.05]);
            add(&mut n, CHEST, b().cube(P::Rose, [0.0, 0.2, 0.0], [0.33, 0.36, 0.24]).cylinder(P::Gold, [0.0, 0.2, 0.17], [0.05, 0.1, 0.05]).rotated([90.0, 0.0, 0.0]).cube(P::Gold, [0.0, 0.2, 0.24], [0.22, 0.05, 0.03]));
            add(&mut n, HIPS, b().cylinder(P::Rose, [0.0, 0.04, 0.0], [1.06, 0.03, 1.06]).cylinder(P::Porcelain, [0.0, 0.0, 0.0], [0.92, 0.03, 0.92]).cylinder(P::Rose, [0.0, -0.04, 0.0], [0.76, 0.03, 0.76]));
            for a in [FORE_L, FORE_R] { add(&mut n, a, b().segment(P::Steel, [0.0, -0.3, 0.0], [0.0, -0.66, 0.0], 0.035).cone(P::Steel, [0.0, -0.7, 0.0], [0.05, 0.1, 0.05])) }
            n
        }
        Kind::Angler => {
            let mut n = frame(&suit(P::Mustard, P::Dark, P::Rust, P::Aether, 1.05, 1.0), size);
            n.limbs[HEAD].model = face(P::Teal, P::Aether).cone(P::Mustard, [0.0, 0.31, 0.03], [0.4, 0.22, 0.44]).cylinder(P::Mustard, [0.0, 0.24, 0.03], [0.44, 0.03, 0.5]).cube(P::Linen, [0.0, 0.02, -0.08], [0.2, 0.12, 0.12]);
            add(&mut n, CHEST, b().cube(P::Mustard, [0.0, -0.06, 0.0], [0.48, 0.6, 0.32]).cube(P::Dark, [0.0, 0.1, -0.165], [0.03, 0.6, 0.01]).cube(P::Oak, [0.0, 0.2, 0.28], [0.34, 0.4, 0.2]).segment(P::Steel, [0.08, 0.38, 0.28], [0.14, 0.6, 0.34], 0.06));
            add(&mut n, FORE_R, b().segment(P::Oak, [0.0, -0.3, 0.3], [0.0, -0.2, -0.7], 0.045).segment(P::Oak, [0.0, -0.2, -0.7], [0.0, 0.1, -1.6], 0.025).cylinder(P::Steel, [0.05, -0.32, 0.0], [0.14, 0.06, 0.14]).rotated([0.0, 0.0, 90.0]).segment(P::Linen, [0.0, 0.1, -1.6], [0.0, -0.5, -1.62], 0.012).segment(P::Steel, [0.0, -0.5, -1.62], [0.0, -0.62, -1.55], 0.03).segment(P::Steel, [0.0, -0.62, -1.55], [0.0, -0.54, -1.48], 0.03));
            n
        }
        Kind::Magician => {
            let mut n = frame(&suit(P::Dark, P::Carpet, P::Gunmetal, P::Violet, 0.9, 0.76), size);
            n.limbs[HEAD].model = face(P::Ivory, P::Violet).cube(P::Dark, [0.0, 0.08, -0.11], [0.13, 0.02, 0.015]).cylinder(P::Dark, [0.0, 0.29, 0.0], [0.4, 0.025, 0.4]).cylinder(P::Dark, [0.0, 0.46, 0.0], [0.25, 0.34, 0.25]).cylinder(P::Carpet, [0.0, 0.33, 0.0], [0.26, 0.05, 0.26]).cone(P::Cream, [-0.04, 0.7, 0.0], [0.05, 0.18, 0.04]).cone(P::Cream, [0.05, 0.7, 0.0], [0.05, 0.18, 0.04]);
            add(&mut n, CHEST, b().cube(P::Purple, [0.0, -0.1, 0.17], [0.66, 1.16, 0.04]).cube(P::Carpet, [0.0, -0.1, 0.145], [0.62, 1.14, 0.02]).cube(P::Purple, [0.0, 0.5, 0.08], [0.44, 0.16, 0.24]).cube(P::Porcelain, [0.0, 0.3, -0.132], [0.14, 0.26, 0.02]).cube(P::Carpet, [0.0, 0.4, -0.15], [0.12, 0.05, 0.02]));
            add(&mut n, FORE_R, b().segment(P::Dark, [0.0, -0.3, 0.05], [0.0, -0.32, -0.4], 0.028).segment(P::Porcelain, [0.0, -0.32, -0.4], [0.0, -0.33, -0.5], 0.03).shard(P::Violet, [0.0, -0.33, -0.54], [0.08, 0.08, 0.08]));
            n
        }
        Kind::LostProperty => {
            // Shut, it is a trunk. The legs are only seen once it is too late.
            let mut limbs = vec![Limb { on: None, at: Vec3::new(0.0, 0.32, 0.0), model: b().cube(P::Oak, [0.0, 0.0, 0.0], [0.9, 0.42, 0.56]).cube(P::Walnut, [0.0, 0.27, 0.02], [0.94, 0.16, 0.6]).cube(P::Iron, [-0.3, 0.06, 0.0], [0.07, 0.58, 0.62]).cube(P::Iron, [0.3, 0.06, 0.0], [0.07, 0.58, 0.62]).cube(P::Gold, [0.0, 0.18, -0.3], [0.13, 0.15, 0.04]).cube(P::Red, [0.0, 0.18, -0.325], [0.03, 0.05, 0.01]).cube(P::Cream, [0.18, 0.02, -0.285], [0.2, 0.12, 0.01]) }];
            for i in 0..6 { limbs[0].model = std::mem::take(&mut limbs[0].model).cone(P::Ivory, [i as f32 * 0.13 - 0.325, 0.16, -0.285], [0.06, 0.09, 0.05]) }
            for i in 0..6 {
                let (x, z) = (if i % 2 == 0 { -1.0 } else { 1.0 }, (i / 2) as f32 * 0.2 - 0.2);
                limbs.push(Limb { on: Some(0), at: Vec3::new(0.36 * x, -0.14, z), model: b().segment(P::Iron, [0.0; 3], [0.12 * x, 0.02, 0.0], 0.05).segment(P::Steel, [0.12 * x, 0.02, 0.0], [0.14 * x, -0.18, 0.0], 0.04) });
            }
            Body { limbs, size: 1.0 }
        }
        Kind::Janitor => {
            let mut n = frame(&suit(P::Slate, P::Mustard, P::Iron, P::Glow, 1.0, 0.9), size);
            n.limbs[HEAD].model = face(P::Bone, P::Glow).cube(P::Slate, [0.0, 0.29, 0.0], [0.24, 0.07, 0.24]).cube(P::Slate, [0.0, 0.265, -0.16], [0.2, 0.02, 0.12]).cube(P::Linen, [0.0, 0.07, -0.108], [0.16, 0.05, 0.015]);
            add(&mut n, CHEST, b().cube(P::Slate, [0.0, 0.0, 0.0], [0.4, 0.4, 0.28]).cube(P::Mustard, [0.12, 0.34, -0.135], [0.1, 0.07, 0.01]).cylinder(P::Teal, [-0.3, -0.12, 0.08], [0.26, 0.24, 0.26]).cylinder(P::Steel, [-0.3, 0.0, 0.08], [0.27, 0.02, 0.27]));
            let mut mop = b().segment(P::Oak, [0.0, -0.3, 0.6], [0.0, -0.34, -1.0], 0.035).cube(P::Iron, [0.0, -0.34, -1.0], [0.24, 0.05, 0.06]);
            for i in 0..5 { let x = i as f32 * 0.05 - 0.1; mop = mop.segment(P::Linen, [x, -0.34, -1.02], [x * 1.6, -0.5, -1.2], 0.045) }
            add(&mut n, FORE_R, mop);
            n
        }
        Kind::Gardener => {
            let mut n = frame(&suit(P::Leaf, P::Walnut, P::Mud, P::Green, 1.1, 1.05), size);
            n.limbs[HEAD].model = b().cylinder(P::Brick, [0.0, 0.1, 0.0], [0.32, 0.26, 0.32]).cylinder(P::Brick, [0.0, 0.23, 0.0], [0.38, 0.06, 0.38]).cube(P::Green, [-0.06, 0.12, -0.16], [0.05, 0.03, 0.02]).cube(P::Green, [0.06, 0.12, -0.16], [0.05, 0.03, 0.02]).shard(P::Leaf, [0.0, 0.4, 0.0], [0.34, 0.36, 0.34]).shard(P::LeafLight, [0.12, 0.5, 0.04], [0.2, 0.26, 0.2]).shard(P::Rose, [-0.1, 0.56, -0.06], [0.12, 0.12, 0.12]);
            add(&mut n, CHEST, b().cube(P::Oak, [0.0, 0.1, -0.02], [0.4, 0.5, 0.27]).cylinder(P::Teal, [0.0, 0.26, 0.26], [0.34, 0.44, 0.3]).segment(P::Leaf, [-0.2, 0.4, -0.1], [0.12, -0.02, -0.16], 0.06).shard(P::LeafLight, [-0.12, 0.3, -0.16], [0.14, 0.1, 0.06]).shard(P::Leaf, [0.28, 0.46, 0.0], [0.3, 0.2, 0.3]).shard(P::LeafLight, [-0.28, 0.44, 0.06], [0.26, 0.18, 0.26]));
            add(&mut n, FORE_R, b().cylinder(P::Steel, [0.0, -0.4, 0.0], [0.2, 0.22, 0.2]).segment(P::Steel, [0.0, -0.44, -0.08], [0.0, -0.3, -0.42], 0.05).cylinder(P::Green, [0.0, -0.28, -0.45], [0.13, 0.04, 0.13]).rotated([60.0, 0.0, 0.0]));
            n
        }
        Kind::Fireman => {
            let mut n = frame(&suit(P::Burnt, P::Mustard, P::Dark, P::Aether, 1.15, 1.15), size);
            n.limbs[HEAD].model = b().cube(P::Dark, [0.0, 0.13, 0.0], [0.22, 0.24, 0.22]).cube(P::Aether, [0.0, 0.14, -0.115], [0.19, 0.12, 0.02]).shard(P::Carpet, [0.0, 0.27, 0.0], [0.34, 0.26, 0.38]).cylinder(P::Carpet, [0.0, 0.25, 0.04], [0.42, 0.03, 0.54]).cube(P::Gold, [0.0, 0.32, -0.17], [0.1, 0.14, 0.03]);
            add(&mut n, CHEST, b().cube(P::Mustard, [0.0, 0.1, 0.0], [0.5, 0.05, 0.3]).cube(P::Mustard, [0.0, 0.3, 0.0], [0.5, 0.05, 0.3]).cylinder(P::Carpet, [-0.12, 0.3, 0.24], [0.2, 0.56, 0.2]).cylinder(P::Carpet, [0.12, 0.3, 0.24], [0.2, 0.56, 0.2]).segment(P::Oak, [-0.4, -0.5, 0.36], [0.3, 1.0, 0.36], 0.05).segment(P::Oak, [-0.2, -0.58, 0.36], [0.5, 0.92, 0.36], 0.05));
            for i in 0..5 { let t = i as f32 / 5.0; add(&mut n, CHEST, b().segment(P::Oak, [-0.36 + 0.7 * t, -0.42 + 1.5 * t, 0.36], [-0.16 + 0.7 * t, -0.5 + 1.5 * t, 0.36], 0.035)) }
            add(&mut n, FORE_R, b().segment(P::Gold, [0.0, -0.3, 0.1], [0.0, -0.34, -0.5], 0.08).cone(P::Gold, [0.0, -0.34, -0.55], [0.14, 0.14, 0.14]).segment(P::Linen, [0.0, -0.3, 0.1], [0.14, 0.0, 0.3], 0.07));
            n
        }
        Kind::Barber => {
            let mut n = frame(&suit(P::Porcelain, P::Carpet, P::Steel, P::Glow, 0.86, 0.7), size);
            n.limbs[HEAD].model = face(P::Rose, P::Glow).cube(P::Dark, [0.0, 0.29, 0.02], [0.22, 0.07, 0.22]).segment(P::Dark, [0.0, 0.09, -0.12], [-0.13, 0.13, -0.13], 0.025).segment(P::Dark, [0.0, 0.09, -0.12], [0.13, 0.13, -0.13], 0.025);
            // His own pole on his back, still lit.
            let mut pole = b().cylinder(P::Porcelain, [0.0, 0.34, 0.22], [0.14, 0.8, 0.14]).shard(P::Gold, [0.0, 0.78, 0.22], [0.18, 0.16, 0.18]);
            for i in 0..5 { pole = pole.cylinder([P::Red, P::Blue][i % 2], [0.0, 0.04 + i as f32 * 0.15, 0.22], [0.15, 0.06, 0.15]).rotated([0.0, 0.0, 16.0]) }
            add(&mut n, CHEST, pole);
            for a in [FORE_L, FORE_R] { add(&mut n, a, b().cube(P::Walnut, [0.0, -0.36, 0.06], [0.03, 0.05, 0.22]).cube(P::Steel, [0.0, -0.38, -0.26], [0.014, 0.11, 0.46])) }
            n
        }
        Kind::Cook => {
            let mut n = frame(&suit(P::Porcelain, P::Linen, P::Iron, P::Spark, 1.25, 1.2), size);
            n.limbs[HEAD].model = face(P::Porcelain, P::Spark).cylinder(P::Porcelain, [0.0, 0.34, 0.0], [0.26, 0.16, 0.26]).shard(P::Porcelain, [0.0, 0.5, 0.0], [0.44, 0.3, 0.44]).cube(P::Carpet, [0.0, 0.0, -0.06], [0.24, 0.05, 0.16]);
            add(&mut n, CHEST, b().shard(P::Porcelain, [0.0, 0.1, -0.08], [0.6, 0.6, 0.5]).cube(P::Cream, [0.0, -0.08, -0.26], [0.4, 0.6, 0.03]).cube(P::Rust, [0.08, -0.02, -0.28], [0.14, 0.1, 0.01]).cube(P::Carpet, [-0.1, -0.16, -0.28], [0.08, 0.12, 0.01]));
            add(&mut n, FORE_R, b().segment(P::Dark, [0.0, -0.32, 0.1], [0.0, -0.34, -0.3], 0.04).cylinder(P::Gunmetal, [0.0, -0.35, -0.5], [0.44, 0.07, 0.44]).cylinder(P::Spark, [0.0, -0.31, -0.5], [0.34, 0.01, 0.34]));
            add(&mut n, FORE_L, b().cube(P::Oak, [0.0, -0.36, 0.05], [0.04, 0.05, 0.18]).cube(P::Steel, [0.0, -0.4, -0.2], [0.02, 0.2, 0.34]));
            n
        }
        Kind::Wallflower => {
            let paper = pick([P::Teal, P::Mustard, P::Rose, P::Olive]);
            let mut n = frame(&suit(paper, P::Gold, P::Dark, P::White, 0.72, 0.56), size);
            // As flat as what it stood against, and of the same paper; and one large eye that asks to be met.
            n.limbs[HEAD].model = b().cube(P::Gold, [0.0, 0.17, 0.0], [0.42, 0.52, 0.06]).cube(P::Cream, [0.0, 0.17, -0.02], [0.34, 0.44, 0.05]).shard(P::Glow, [0.0, 0.18, -0.05], [0.26, 0.17, 0.05]).shard(P::Violet, [0.0, 0.18, -0.075], [0.12, 0.12, 0.04]).shard(P::Dark, [0.0, 0.18, -0.092], [0.05, 0.07, 0.03]);
            add(&mut n, CHEST, b().cube(paper, [0.0, 0.1, 0.03], [0.74, 1.0, 0.03]));
            for i in 0..8 { let (x, y) = ((i % 3) as f32 * 0.24 - 0.24, (i / 3) as f32 * 0.32 - 0.24); add(&mut n, CHEST, b().shard(P::Cream, [x, y + if i % 2 == 0 { 0.08 } else { 0.0 }, 0.0], [0.1, 0.1, 0.05]).shard(P::Leaf, [x + 0.06, y - 0.03, 0.0], [0.05, 0.12, 0.04])) }
            n
        }
        Kind::Commuter => {
            let mut n = frame(&suit(P::Gunmetal, P::Navy, P::Dark, P::Red, 0.96, 0.84), size);
            n.limbs[HEAD].model = b().cylinder(P::Cream, [0.0, 0.17, 0.0], [0.42, 0.12, 0.42]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [0.0, 0.17, 0.02], [0.47, 0.1, 0.47]).rotated([90.0, 0.0, 0.0]).segment(P::Dark, [0.0, 0.17, -0.07], [0.0, 0.32, -0.07], 0.025).segment(P::Carpet, [0.0, 0.17, -0.075], [0.11, 0.23, -0.075], 0.02);
            add(&mut n, CHEST, b().cube(P::Porcelain, [0.0, 0.32, -0.13], [0.12, 0.26, 0.02]).cube(P::Carpet, [0.0, 0.26, -0.145], [0.05, 0.3, 0.02]).cube(P::Gunmetal, [-0.3, 0.0, 0.2], [0.05, 0.5, 0.2]).rotated([20.0, 0.0, 0.0]));
            add(&mut n, FORE_L, b().cube(P::Walnut, [0.0, -0.56, 0.0], [0.13, 0.36, 0.52]).cube(P::Gold, [0.0, -0.38, 0.0], [0.04, 0.05, 0.16]));
            n
        }
        Kind::Crier => {
            // A mast that got up: black against the sky, thin as wire for its height, and two eyes that burn under what it
            // shouts with. `look` is how many of its three sirens are broken.
            let mut n = frame(&suit(P::Dark, P::Iron, P::Gunmetal, P::White, 0.74, 0.5), size);
            n.limbs[HIPS].model = b().cube(P::Dark, [0.0, 0.02, 0.0], [0.15, 0.045, 0.075]).cylinder(P::Gunmetal, [0.0, 0.08, 0.0], [0.045, 0.10, 0.045]).segment(P::Dark, [-0.05, 0.03, 0.04], [-0.04, -0.20, 0.06], 0.007).segment(P::Dark, [0.03, 0.03, 0.04], [0.045, -0.13, 0.055], 0.006);
            // The trunk is the lattice of the mast, drawn in at the waist: one looks through it, and there is only a spine.
            let mut chest = b().cube(P::Gunmetal, [0.0, 0.385, 0.0], [0.34, 0.024, 0.05]).segment(P::Dark, [0.0, 0.0, 0.02], [0.0, 0.40, 0.03], 0.026);
            let corner = |i: usize, up: f32| { let (x, z) = ([-1.0_f32, 1.0, 1.0, -1.0][i % 4], [-1.0_f32, -1.0, 1.0, 1.0][i % 4]); let k = up / 0.37; [x * (0.026 + 0.085 * k), up, z * (0.022 + 0.028 * k)] };
            for i in 0..4 {
                chest = chest.segment(P::Dark, corner(i, 0.01), corner(i, 0.37), 0.011);
                for (lo, hi) in [(0.03, 0.12), (0.12, 0.21), (0.21, 0.29), (0.29, 0.36)] { chest = chest.segment(P::Iron, corner(i, lo), corner(i + 1, hi), 0.005) }
            }
            // Ribs of bent pipe over it, and cables that hang out of it.
            for (up, wide) in [(0.33_f32, 0.115_f32), (0.27, 0.10), (0.21, 0.083), (0.15, 0.064)] { for x in [-1.0_f32, 1.0] { chest = chest.segment(P::Gunmetal, [0.0, up + 0.012, 0.045], [wide * x, up, 0.0], 0.010).segment(P::Gunmetal, [wide * x, up, 0.0], [0.018 * x, up - 0.022, -0.062], 0.009) } }
            chest = chest.segment(P::Dark, [-0.07, 0.36, 0.04], [-0.05, 0.02, 0.09], 0.007).segment(P::Dark, [0.08, 0.36, 0.04], [0.07, -0.08, 0.08], 0.006).segment(P::Dark, [0.02, 0.20, 0.05], [0.00, -0.14, 0.09], 0.005);
            n.limbs[CHEST].model = chest;
            // It holds its head before it, on a long neck.
            n.limbs[HEAD].at = Vec3::new(0.0, 0.43, -0.03);
            let mut head = b().segment(P::Gunmetal, [0.0, -0.03, 0.03], [0.0, 0.10, -0.03], 0.024).segment(P::Dark, [0.018, -0.04, 0.05], [0.014, 0.10, -0.01], 0.007).segment(P::Dark, [-0.018, -0.04, 0.05], [-0.016, 0.10, -0.01], 0.006)
                // A long narrow face without a mouth. The eyes lie deep.
                .cube(P::Dark, [0.0, 0.125, -0.050], [0.072, 0.135, 0.060]).cube(P::Dark, [0.0, 0.045, -0.052], [0.046, 0.060, 0.044]).cube(P::Gunmetal, [0.0, 0.176, -0.086], [0.086, 0.014, 0.018])
                .cylinder(P::White, [-0.0195, 0.147, -0.083], [0.021, 0.010, 0.021]).rotated([90.0, 0.0, 0.0]).cylinder(P::White, [0.0195, 0.147, -0.083], [0.021, 0.010, 0.021]).rotated([90.0, 0.0, 0.0])
                .cylinder(P::Gunmetal, [0.0, 0.225, -0.02], [0.018, 0.10, 0.018]);
            // The sirens stand out over it to both sides like ears, and one more behind.
            for (i, (yaw, up, wide)) in [(52.0_f32, 0.222_f32, 0.165_f32), (-52.0, 0.236, 0.165), (180.0, 0.206, 0.13)].into_iter().enumerate() {
                let way = glam::Quat::from_rotation_y(yaw.to_radians());
                let p = |k: f32| { let v = way * Vec3::new(0.0, 0.0, -k); [v.x, up, v.z - 0.02] };
                // What is broken off leaves its bracket and a few wires.
                if i >= 3 - (look as usize).min(3) { head = head.segment(P::Iron, p(0.0), p(0.06), 0.016).segment(P::Copper, p(0.06), { let e = p(0.09); [e[0], e[1] - 0.07, e[2]] }, 0.005); continue }
                head = head.cylinder(P::Gunmetal, p(0.050), [0.040, 0.075, 0.040]).rotated([90.0, yaw, 0.0]).cone(P::Dark, p(0.135), [wide, 0.16, wide]).rotated([90.0, yaw, 0.0])
                    .cylinder(P::Rust, p(0.217), [wide * 1.06, 0.010, wide * 1.06]).rotated([90.0, yaw, 0.0]).cylinder(P::Dark, p(0.224), [wide * 0.90, 0.010, wide * 0.90]).rotated([90.0, yaw, 0.0]).cylinder(P::Iron, p(0.231), [wide * 0.26, 0.012, wide * 0.26]).rotated([90.0, yaw, 0.0]);
            }
            n.limbs[HEAD].model = head;
            // Arms and legs of pipe, longer than they have any right to be; the fingers hang at its knees.
            for (a, x) in [(ARM_L, -1.0_f32), (ARM_R, 1.0)] { n.limbs[a].at.x = 0.165 * x; n.limbs[a].model = b().shard(P::Gunmetal, [0.0; 3], [0.052, 0.052, 0.052]).segment(P::Dark, [0.0; 3], [0.0, -0.39, 0.0], 0.021).segment(P::Iron, [0.015 * x, 0.0, 0.0], [0.013 * x, -0.36, 0.008], 0.006) }
            for a in [FORE_L, FORE_R] {
                n.limbs[a].at.y = -0.39;
                let mut fore = b().shard(P::Gunmetal, [0.0; 3], [0.040, 0.040, 0.040]).segment(P::Dark, [0.0; 3], [0.0, -0.36, 0.0], 0.016).cube(P::Dark, [0.0, -0.375, 0.0], [0.036, 0.045, 0.018]);
                for f in [-1.5_f32, -0.5, 0.5, 1.5] { let l = 1.0 - 0.06 * f.abs(); fore = fore.segment(P::Gunmetal, [0.010 * f, -0.39, 0.0], [0.020 * f, -0.39 - 0.11 * l, -0.012], 0.006).segment(P::Dark, [0.020 * f, -0.39 - 0.11 * l, -0.012], [0.017 * f, -0.39 - 0.23 * l, -0.040], 0.005) }
                n.limbs[a].model = fore;
            }
            for l in [LEG_L, LEG_R] { n.limbs[l].model = b().shard(P::Gunmetal, [0.0; 3], [0.050, 0.050, 0.050]).segment(P::Dark, [0.0; 3], [0.0, -0.44, 0.0], 0.027).segment(P::Iron, [0.0, -0.03, 0.018], [0.0, -0.41, 0.014], 0.007) }
            for l in [SHIN_L, SHIN_R] { n.limbs[l].model = b().shard(P::Gunmetal, [0.0; 3], [0.046, 0.046, 0.046]).segment(P::Dark, [0.0; 3], [0.0, -0.40, 0.0], 0.020).segment(P::Iron, [0.0, -0.03, -0.012], [0.0, -0.25, -0.010], 0.009) }
            for l in [FOOT_L, FOOT_R] { let mut foot = b().cube(P::Dark, [0.0, -0.030, 0.0], [0.045, 0.040, 0.060]); for x in [-1.0_f32, 0.0, 1.0] { foot = foot.segment(P::Gunmetal, [0.010 * x, -0.035, -0.02], [0.034 * x, -0.058, -0.105], 0.012) } n.limbs[l].model = foot.segment(P::Gunmetal, [0.0, -0.035, 0.02], [0.0, -0.058, 0.07], 0.012) }
            n
        }
        Kind::Watchman => {
            // A coat with nobody in it, buttoned up to a street lantern: the light is all the face he has. `look` is whether
            // it is broken.
            let mut n = frame(&suit(P::Dark, P::Gunmetal, P::Dark, P::Glow, 0.8, 0.62), size);
            let lit = look == 0;
            let pane = if lit { P::Glow } else { P::Dark };
            n.limbs[HEAD].model = b().cylinder(P::Gunmetal, [0.0, 0.0, 0.0], [0.05, 0.12, 0.05]).cylinder(P::Iron, [0.0, 0.055, 0.0], [0.16, 0.02, 0.16]).cylinder(pane, [0.0, 0.14, 0.0], [0.135, 0.145, 0.135]).cone(P::Dark, [0.0, 0.275, 0.0], [0.27, 0.12, 0.27]).cylinder(P::Gunmetal, [0.0, 0.222, 0.0], [0.29, 0.016, 0.29]).cylinder(P::Dark, [0.0, 0.35, 0.0], [0.03, 0.05, 0.03]);
            for i in 0..6 { let a = i as f32 * TAU / 6.0; let (x, z) = (a.sin() * 0.086, a.cos() * 0.086); add(&mut n, HEAD, b().segment(P::Iron, [x * 0.9, 0.06, z * 0.9], [x, 0.22, z], 0.009)) }
            // The coat: shoulders like a wardrobe, a collar that stands up round the lantern, and tails that hang to the shins.
            n.limbs[CHEST].model = b().cube(P::Dark, [0.0, 0.34, 0.0], [0.46, 0.14, 0.20]).cube(P::Dark, [0.0, 0.16, 0.0], [0.34, 0.26, 0.18]).cube(P::Gunmetal, [-0.10, 0.45, -0.07], [0.11, 0.12, 0.03]).rotated([14.0, 24.0, 10.0]).cube(P::Gunmetal, [0.10, 0.45, -0.07], [0.11, 0.12, 0.03]).rotated([14.0, -24.0, -10.0]).cube(P::Gunmetal, [0.0, 0.44, 0.085], [0.24, 0.12, 0.03]).cube(P::Gunmetal, [0.0, 0.18, -0.095], [0.022, 0.34, 0.014]);
            for y in 0..5 { add(&mut n, CHEST, b().cylinder(P::Gold, [0.045, 0.05 + 0.07 * y as f32, -0.094], [0.02, 0.012, 0.02]).rotated([90.0, 0.0, 0.0])) }
            n.limbs[HIPS].model = b().cube(P::Dark, [0.0, 0.06, 0.0], [0.34, 0.18, 0.19]);
            for i in 0..9 { let a = i as f32 * TAU / 9.0 + 0.3; let (x, z) = (a.sin(), a.cos()); let long = 0.56 + 0.10 * (i as f32 * 2.3).sin(); add(&mut n, HIPS, b().segment(if i % 3 == 0 { P::Gunmetal } else { P::Dark }, [x * 0.13, 0.02, z * 0.075], [x * 0.21, -long, z * 0.16], 0.085)) }
            for l in [LEG_L, LEG_R] { n.limbs[l].model = b().segment(P::Dark, [0.0; 3], [0.0, -0.44, 0.0], 0.05) }
            for l in [SHIN_L, SHIN_R] { n.limbs[l].model = b().segment(P::Dark, [0.0; 3], [0.0, -0.40, 0.0], 0.038).cube(P::Gunmetal, [0.0, -0.34, 0.0], [0.07, 0.11, 0.08]) }
            for a in [ARM_L, ARM_R] { n.limbs[a].model = b().segment(P::Dark, [0.0, 0.02, 0.0], [0.0, -0.33, 0.0], 0.085) }
            for a in [FORE_L, FORE_R] {
                let mut hand = b().segment(P::Dark, [0.0, 0.02, 0.0], [0.0, -0.27, 0.0], 0.07).cylinder(P::Gunmetal, [0.0, -0.27, 0.0], [0.10, 0.03, 0.10]);
                for f in [-1.5_f32, -0.5, 0.5, 1.5] { hand = hand.segment(P::Bone, [0.014 * f, -0.28, 0.0], [0.024 * f, -0.44 + 0.012 * f.abs(), -0.02], 0.010) }
                n.limbs[a].model = hand;
            }
            // What he puts them out with, and the keys of every house.
            add(&mut n, FORE_R, b().segment(P::Oak, [0.0, 0.42, -0.03], [0.0, -0.92, -0.03], 0.018).cone(P::Steel, [0.0, 0.47, -0.03], [0.09, 0.13, 0.09]));
            for i in 0..5 { add(&mut n, HIPS, b().segment(P::Gold, [-0.17, 0.05, -0.06], [-0.19 - 0.012 * i as f32, -0.06 - 0.02 * (i % 3) as f32, -0.09 + 0.02 * i as f32], 0.008)) }
            n
        }
        Kind::Outage => {
            // One of those that stood in a row over the fields. `look` is how much of its glass is broken.
            let mut n = frame(&suit(P::Iron, P::Steel, P::Gunmetal, P::Aether, 0.8, 0.5), size);
            // Four posts that lean together, and a cross in every field of them.
            let lattice = |lo: f32, hi: f32, w0: f32, w1: f32, fields: usize, thick: f32| {
                let corner = |i: usize, k: f32| { let w = w0 + (w1 - w0) * k; [[-w, w, w, -w][i % 4], lo + (hi - lo) * k, [-w, -w, w, w][i % 4] * 0.8] };
                let mut m = b();
                for i in 0..4 {
                    m = m.segment(P::Steel, corner(i, 0.0), corner(i, 1.0), thick);
                    for f in 0..fields { let (a, z) = (f as f32 / fields as f32, (f + 1) as f32 / fields as f32); m = m.segment(P::Iron, corner(i, a), corner(i + 1, z), thick * 0.5) }
                }
                m
            };
            n.limbs[HIPS].model = lattice(-0.06, 0.16, 0.13, 0.095, 1, 0.016);
            let mut chest = lattice(0.0, 0.50, 0.095, 0.05, 4, 0.016);
            // Three arms across it to each side, the middle one widest; under each end a string of glass and a wire that is torn.
            for (row, (up, wide)) in [(0.14_f32, 0.30_f32), (0.29, 0.42), (0.43, 0.27)].into_iter().enumerate() {
                for x in [-1.0_f32, 1.0] {
                    chest = chest.segment(P::Steel, [0.06 * x, up + 0.035, 0.0], [wide * x, up, 0.0], 0.013).segment(P::Steel, [0.07 * x, up - 0.025, 0.0], [wide * x, up, 0.0], 0.013).segment(P::Iron, [0.17 * x, up + 0.022, 0.0], [0.13 * x, up - 0.016, 0.0], 0.007);
                    for g in 0..3 { chest = chest.cylinder(P::Aether, [wide * x, up - 0.022 - 0.022 * g as f32, 0.0], [0.030 - 0.003 * g as f32, 0.013, 0.030 - 0.003 * g as f32]) }
                    let hangs = 0.34 + 0.16 * ((row as f32 * 2.1 + x) * 1.7).sin();
                    chest = chest.segment(P::Dark, [wide * x, up - 0.08, 0.0], [wide * x * 1.04, up - 0.08 - hangs, 0.07], 0.006).segment(P::Dark, [wide * x * 1.04, up - 0.08 - hangs, 0.07], [wide * x * 0.98, up - 0.14 - hangs * 1.5, 0.20], 0.005);
                }
            }
            n.limbs[CHEST].model = chest;
            // The point of it, a red lamp so that no aeroplane runs into it, and the two great stacks of glass.
            let mut head = b().segment(P::Steel, [-0.045, 0.0, -0.03], [0.0, 0.17, 0.0], 0.013).segment(P::Steel, [0.045, 0.0, -0.03], [0.0, 0.17, 0.0], 0.013).segment(P::Steel, [0.0, 0.0, 0.05], [0.0, 0.17, 0.0], 0.013).cube(P::Mustard, [0.0, 0.085, -0.055], [0.11, 0.08, 0.008]).cube(P::Dark, [-0.024, 0.095, -0.061], [0.020, 0.020, 0.006]).cube(P::Dark, [0.024, 0.095, -0.061], [0.020, 0.020, 0.006]).cube(P::Dark, [0.0, 0.065, -0.061], [0.05, 0.010, 0.006]).cylinder(P::Red, [0.0, 0.19, 0.0], [0.030, 0.035, 0.030]);
            for (i, x) in [-1.0_f32, 1.0].into_iter().enumerate() {
                head = head.segment(P::Steel, [0.03 * x, 0.06, 0.0], [0.125 * x, 0.06, 0.0], 0.014);
                if i >= 2 - (look as usize).min(2) { head = head.segment(P::Copper, [0.125 * x, 0.06, 0.0], [0.15 * x, 0.11, 0.02], 0.006); continue }
                for g in 0..5 { let w = 0.070 - 0.006 * g as f32; head = head.cylinder(P::Aether, [0.125 * x, 0.083 + 0.030 * g as f32, 0.0], [w, 0.016, w]) }
                head = head.cylinder(P::Iron, [0.125 * x, 0.145, 0.0], [0.018, 0.17, 0.018]);
            }
            n.limbs[HEAD].model = head;
            for (a, x) in [(ARM_L, -1.0_f32), (ARM_R, 1.0)] { n.limbs[a].at = Vec3::new(0.11 * x, 0.36, -0.03); n.limbs[a].model = lattice(-0.31, 0.0, 0.018, 0.030, 3, 0.009) }
            for a in [FORE_L, FORE_R] {
                let mut fore = lattice(-0.34, 0.0, 0.013, 0.019, 3, 0.008);
                // Wires for fingers. They drag.
                for f in 0..5 { let k = f as f32 * 1.26; fore = fore.segment(P::Copper, [0.0, -0.33, 0.0], [k.sin() * 0.05, -0.52, k.cos() * 0.05], 0.007).segment(P::Dark, [k.sin() * 0.05, -0.52, k.cos() * 0.05], [k.sin() * 0.06, -0.66 - 0.05 * (k * 2.0).sin(), k.cos() * 0.06 + 0.06], 0.006) }
                n.limbs[a].model = fore;
            }
            for l in [LEG_L, LEG_R] { n.limbs[l].model = lattice(-0.44, 0.0, 0.030, 0.045, 3, 0.012) }
            for l in [SHIN_L, SHIN_R] { n.limbs[l].model = lattice(-0.40, 0.0, 0.040, 0.026, 3, 0.012) }
            // It took its feet out of the ground with it.
            for l in [FOOT_L, FOOT_R] { n.limbs[l].model = b().cube(P::Concrete, [0.0, -0.035, 0.0], [0.15, 0.07, 0.15]).cube(P::Concrete, [0.01, 0.01, 0.0], [0.10, 0.05, 0.10]) }
            n
        }
        Kind::WavingMan => {
            // Cloth and wind. There is a fan at the bottom, a smile at the top, and nothing whatever in between.
            let cloth = pick([P::Red, P::Mustard, P::Coral, P::Teal]);
            let mut n = frame(&suit(cloth, cloth, cloth, P::Dark, 0.8, 0.8), size);
            for l in [LEG_L, LEG_R, SHIN_L, SHIN_R, FOOT_L, FOOT_R] { n.limbs[l].model = b() }
            // Each fold is a little wider or narrower than the last, so that none lies in another.
            let mut trunk = b().cube(P::Mustard, [0.0, -0.84, 0.0], [0.38, 0.17, 0.36]).cylinder(P::Dark, [0.0, -0.84, -0.182], [0.27, 0.02, 0.27]).rotated([90.0, 0.0, 0.0]).cylinder(P::Steel, [0.0, -0.84, -0.195], [0.07, 0.02, 0.07]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.0, -0.74, 0.0], [0.30, 0.05, 0.30]);
            for i in 0..3 { let a = i as f32 * TAU / 3.0; trunk = trunk.segment(P::Steel, [0.0, -0.84, -0.196], [a.sin() * 0.12, -0.84 + a.cos() * 0.12, -0.196], 0.022) }
            for i in 0..7 { let w = 0.25 + 0.022 * f32::from(u8::from(i % 2 == 0)); trunk = trunk.cylinder(cloth, [0.0, -0.66 + 0.125 * i as f32, 0.0], [w, 0.135, w]) }
            n.limbs[HIPS].model = trunk;
            let mut chest = b();
            for i in 0..4 { let w = 0.262 + 0.02 * f32::from(u8::from(i % 2 == 0)); chest = chest.cylinder(cloth, [0.0, 0.06 + 0.125 * i as f32, 0.0], [w, 0.135, w]) }
            n.limbs[CHEST].model = chest;
            // The smile was painted on by somebody who had been told about smiles.
            let mut head = b().cylinder(cloth, [0.0, 0.10, 0.0], [0.27, 0.27, 0.27]).cylinder(P::Ivory, [-0.062, 0.165, -0.125], [0.085, 0.03, 0.095]).rotated([90.0, 0.0, 0.0]).cylinder(P::Ivory, [0.062, 0.165, -0.125], [0.085, 0.03, 0.095]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [-0.050, 0.155, -0.142], [0.036, 0.012, 0.036]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.072, 0.175, -0.142], [0.036, 0.012, 0.036]).rotated([90.0, 0.0, 0.0]).cube(P::Dark, [0.0, 0.055, -0.125], [0.19, 0.075, 0.035]);
            for i in 0..6 { head = head.cube(P::Ivory, [-0.075 + 0.03 * i as f32, 0.074, -0.145], [0.022, 0.028, 0.012]).cube(P::Ivory, [-0.075 + 0.03 * i as f32, 0.036, -0.145], [0.022, 0.024, 0.012]) }
            for i in 0..9 { let a = i as f32 * TAU / 9.0; head = head.segment(if i % 2 == 0 { cloth } else { P::Glow }, [a.sin() * 0.10, 0.225, a.cos() * 0.10], [a.sin() * 0.19, 0.36 + 0.04 * (a * 3.0).sin(), a.cos() * 0.19], 0.022) }
            n.limbs[HEAD].model = head;
            for (a, x) in [(ARM_L, -1.0_f32), (ARM_R, 1.0)] { n.limbs[a].at = Vec3::new(0.12 * x, 0.34, 0.0); n.limbs[a].model = b().segment(cloth, [0.0, 0.02, 0.0], [0.0, -0.33, 0.0], 0.115) }
            for a in [FORE_L, FORE_R] {
                let mut fore = b().shard(cloth, [0.0; 3], [0.13, 0.13, 0.13]).segment(cloth, [0.0, 0.01, 0.0], [0.0, -0.34, 0.0], 0.095);
                for f in 0..6 { let k = f as f32 * TAU / 6.0; fore = fore.segment(if f % 2 == 0 { cloth } else { P::Glow }, [k.sin() * 0.03, -0.33, k.cos() * 0.03], [k.sin() * 0.09, -0.50, k.cos() * 0.09], 0.020) }
                n.limbs[a].model = fore;
            }
            n
        }
        Kind::StiltWalker => {
            // The man is of ordinary size. The legs are not.
            let mut n = frame(&suit(P::Mustard, P::Carpet, P::Oak, P::Glow, 0.92, 0.8), 1.1);
            let more = 2.05;
            n.limbs[HIPS].at.y += more;
            for l in [LEG_L, LEG_R] { n.limbs[l].model = b().segment(P::Carpet, [0.0; 3], [0.0, -1.2, 0.0], 0.13).cube(P::Cream, [0.0, -0.3, 0.0], [0.14, 0.12, 0.14]).cube(P::Cream, [0.0, -0.7, 0.0], [0.14, 0.12, 0.14]) }
            for l in [SHIN_L, SHIN_R] { n.limbs[l].at.y = -1.3; n.limbs[l].model = b().shard(P::Oak, [0.0; 3], [0.17, 0.17, 0.17]).segment(P::Oak, [0.0; 3], [0.0, -1.62, 0.0], 0.07) }
            for l in [FOOT_L, FOOT_R] { n.limbs[l].at.y = -1.6; n.limbs[l].model = b().cube(P::Iron, [0.0, -0.04, -0.02], [0.12, 0.06, 0.2]) }
            n.limbs[HEAD].model = b().shard(P::Porcelain, [0.0, 0.14, 0.0], [0.27, 0.32, 0.27]).shard(P::Red, [0.0, 0.13, -0.15], [0.09, 0.09, 0.09]).cube(P::Carpet, [0.0, 0.04, -0.125], [0.15, 0.03, 0.02]).cube(P::Glow, [-0.06, 0.2, -0.125], [0.035, 0.05, 0.02]).cube(P::Glow, [0.06, 0.2, -0.125], [0.035, 0.05, 0.02]).shard(P::Coral, [-0.17, 0.2, 0.03], [0.17, 0.2, 0.2]).shard(P::Coral, [0.17, 0.2, 0.03], [0.17, 0.2, 0.2]).cone(P::Teal, [0.0, 0.42, 0.0], [0.22, 0.32, 0.22]);
            for i in 0..8 { let a = i as f32 * TAU / 8.0; add(&mut n, CHEST, b().cube([P::Porcelain, P::Coral][i % 2], [a.sin() * 0.2, 0.48, a.cos() * 0.17], [0.14, 0.04, 0.14])) }
            for a in [FORE_L, FORE_R] { add(&mut n, a, b().segment(P::Oak, [0.0, -0.3, 0.0], [0.0, -1.0, 0.0], 0.05).shard(P::Iron, [0.0, -1.02, 0.0], [0.16, 0.2, 0.16])) }
            n
        }
        Kind::Scarecrow => {
            let mut n = frame(&suit(P::Canvas, P::Walnut, P::Oak, P::Spark, 1.0, 0.8), size);
            n.limbs[HEAD].model = b().shard(P::Canvas, [0.0, 0.14, 0.0], [0.32, 0.38, 0.32]).cube(P::Spark, [-0.07, 0.17, -0.135], [0.06, 0.05, 0.02]).rotated([0.0, 0.0, 20.0]).cube(P::Spark, [0.07, 0.17, -0.135], [0.06, 0.05, 0.02]).rotated([0.0, 0.0, -20.0]).segment(P::Dark, [-0.09, 0.05, -0.14], [0.09, 0.05, -0.14], 0.018).cylinder(P::Sand, [0.0, 0.3, 0.0], [0.56, 0.03, 0.56]).cone(P::Sand, [0.0, 0.44, 0.0], [0.32, 0.28, 0.32]).cylinder(P::Rust, [0.0, 0.33, 0.0], [0.29, 0.05, 0.29]);
            add(&mut n, CHEST, b().cube(P::Rust, [0.0, 0.2, 0.0], [0.46, 0.5, 0.28]).cube(P::Mustard, [-0.12, 0.12, -0.145], [0.13, 0.13, 0.01]).cube(P::Oak, [0.0, 0.36, 0.17], [1.5, 0.07, 0.07]).segment(P::Oak, [0.0, 0.5, 0.17], [0.0, -0.9, 0.17], 0.07));
            for a in [FORE_L, FORE_R] { let mut straw = b(); for i in 0..5 { let k = i as f32 * 1.3; straw = straw.segment(P::Sand, [0.0, -0.24, 0.0], [k.sin() * 0.12, -0.48, k.cos() * 0.12], 0.025) } add(&mut n, a, straw) }
            n
        }
        Kind::Carousel => {
            let coat = pick([P::Porcelain, P::Rose, P::Teal, P::Cream]);
            let mut n = beast(coat, P::Glow);
            n.size = kind.facts().tall / 0.95 * 0.86;
            n.limbs[1].model = b().segment(coat, [0.0, -0.05, 0.05], [0.0, 0.32, -0.14], 0.2).cube(coat, [0.0, 0.38, -0.26], [0.17, 0.18, 0.36]).cube(P::Cream, [0.0, 0.34, -0.44], [0.15, 0.13, 0.08]).cone(coat, [-0.06, 0.52, -0.14], [0.06, 0.12, 0.06]).cone(coat, [0.06, 0.52, -0.14], [0.06, 0.12, 0.06]).cube(P::Carpet, [0.0, 0.38, -0.3], [0.185, 0.03, 0.2]).cube(P::Glow, [-0.09, 0.42, -0.28], [0.01, 0.04, 0.05]).cube(P::Glow, [0.09, 0.42, -0.28], [0.01, 0.04, 0.05]).cube(P::Gold, [0.0, 0.26, 0.04], [0.06, 0.5, 0.12]).rotated([-24.0, 0.0, 0.0]);
            n.limbs[2].model = b();
            add(&mut n, 0, b().cube(P::Carpet, [0.0, 0.2, 0.06], [0.36, 0.09, 0.4]).cube(P::Gold, [0.0, 0.25, 0.24], [0.34, 0.14, 0.06]).cylinder(P::Gold, [0.0, 0.5, 0.04], [0.06, 1.3, 0.06]).shard(P::Gold, [0.0, 1.15, 0.04], [0.13, 0.13, 0.13]).cube(P::Carpet, [0.0, 0.0, -0.3], [0.34, 0.1, 0.1]));
            n.limbs[3].model = b().segment(P::Gold, [0.0; 3], [0.0, -0.1, 0.26], 0.09).segment(P::Gold, [0.0, -0.1, 0.26], [0.0, -0.42, 0.3], 0.07);
            n
        }
        Kind::Teddy => {
            let fur = pick([P::Walnut, P::Mustard, P::Oak, P::Linen]);
            let mut n = frame(&suit(fur, fur, P::Burnt, P::Dark, 1.5, 1.9), size);
            n.limbs[CHEST].model = b().shard(fur, [0.0, 0.16, 0.0], [0.86, 0.9, 0.76]).shard(P::Cream, [0.0, 0.12, -0.22], [0.52, 0.6, 0.4]).segment(P::Dark, [0.0, 0.36, -0.42], [0.0, -0.06, -0.42], 0.015).segment(P::Carpet, [0.1, 0.14, -0.41], [0.24, -0.04, -0.36], 0.03).cube(P::Carpet, [0.0, 0.5, -0.22], [0.36, 0.09, 0.05]).shard(P::Red, [0.0, 0.5, -0.26], [0.1, 0.1, 0.06]);
            n.limbs[HEAD].model = b().shard(fur, [0.0, 0.2, 0.0], [0.6, 0.54, 0.54]).shard(fur, [-0.23, 0.42, 0.02], [0.22, 0.22, 0.14]).shard(fur, [0.23, 0.42, 0.02], [0.22, 0.22, 0.14]).shard(P::Cream, [0.0, 0.12, -0.24], [0.26, 0.2, 0.18]).shard(P::Dark, [0.0, 0.17, -0.33], [0.09, 0.06, 0.05]).shard(P::Dark, [-0.12, 0.26, -0.24], [0.08, 0.08, 0.05]).shard(P::Red, [0.12, 0.26, -0.24], [0.09, 0.09, 0.05]).segment(P::Copper, [0.12, 0.26, -0.26], [0.16, 0.06, -0.28], 0.012);
            for f in [FORE_L, FORE_R] { add(&mut n, f, b().shard(fur, [0.0, -0.24, 0.0], [0.34, 0.42, 0.34]).shard(P::Cream, [0.0, -0.38, -0.08], [0.2, 0.18, 0.16]).cone(P::Steel, [-0.07, -0.46, -0.08], [0.04, 0.13, 0.04]).cone(P::Steel, [0.0, -0.48, -0.08], [0.04, 0.13, 0.04]).cone(P::Steel, [0.07, -0.46, -0.08], [0.04, 0.13, 0.04])) }
            for l in [SHIN_L, SHIN_R] { add(&mut n, l, b().shard(fur, [0.0, -0.3, -0.03], [0.34, 0.36, 0.4])) }
            for (a, s) in [(ARM_L, -1.0_f32), (ARM_R, 1.0)] { n.limbs[a].at.x = 0.42 * s }
            n
        }
        Kind::Owl => winged(b().shard(P::Walnut, [0.0, 0.0, 0.0], [0.46, 0.66, 0.42]).shard(P::Cream, [0.0, -0.06, -0.08], [0.32, 0.5, 0.34]).shard(P::Walnut, [0.0, 0.32, -0.02], [0.46, 0.36, 0.38]).cylinder(P::Gold, [-0.11, 0.34, -0.18], [0.2, 0.05, 0.2]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [0.11, 0.34, -0.18], [0.2, 0.05, 0.2]).rotated([90.0, 0.0, 0.0]).shard(P::Glow, [-0.11, 0.34, -0.21], [0.13, 0.13, 0.05]).shard(P::Glow, [0.11, 0.34, -0.21], [0.13, 0.13, 0.05]).cone(P::Gold, [0.0, 0.26, -0.22], [0.06, 0.11, 0.06]).rotated([180.0, 0.0, 0.0]).cone(P::Walnut, [-0.17, 0.52, -0.04], [0.09, 0.16, 0.06]).cone(P::Walnut, [0.17, 0.52, -0.04], [0.09, 0.16, 0.06]), 0.45, Vec3::new(0.18, 0.12, 0.02), |x| b().cube(P::Walnut, [0.32 * x, 0.0, 0.0], [0.6, 0.03, 0.4]).cube(P::Cream, [0.3 * x, -0.012, 0.04], [0.44, 0.02, 0.26]).cube(P::Burnt, [0.7 * x, 0.0, 0.06], [0.3, 0.025, 0.3])),
        Kind::Wasp => winged(b().shard(P::Mustard, [0.0, 0.0, 0.14], [0.2, 0.2, 0.36]).shard(P::Dark, [0.0, 0.0, 0.1], [0.21, 0.21, 0.07]).shard(P::Dark, [0.0, 0.0, 0.21], [0.19, 0.19, 0.06]).cone(P::Steel, [0.0, 0.0, 0.37], [0.03, 0.14, 0.03]).rotated([90.0, 0.0, 0.0]).shard(P::Dark, [0.0, 0.04, -0.08], [0.18, 0.18, 0.2]).cube(P::Green, [-0.055, 0.06, -0.165], [0.05, 0.06, 0.03]).cube(P::Green, [0.055, 0.06, -0.165], [0.05, 0.06, 0.03]), 0.22, Vec3::new(0.05, 0.09, 0.0), |x| b().cube(P::Metal, [0.18 * x, 0.0, 0.02], [0.32, 0.01, 0.12]).cube(P::Steel, [0.13 * x, 0.0, 0.13], [0.22, 0.01, 0.09])),
        Kind::Conductor => {
            let mut n = frame(&suit(P::Dark, P::Porcelain, P::Gunmetal, P::Aether, 0.94, 0.8), size);
            n.limbs[HEAD].model = face(P::Porcelain, P::Aether);
            // His hair is all the wire there was in the house.
            for i in 0..14 { let a = i as f32 * 0.9; add(&mut n, HEAD, b().segment(P::Porcelain, [a.sin() * 0.08, 0.24, a.cos() * 0.08 + 0.02], [a.sin() * 0.27, 0.34 + 0.07 * (a * 1.7).cos(), a.cos() * 0.25 + 0.04], 0.03)) }
            add(&mut n, CHEST, b().cube(P::Porcelain, [0.0, 0.26, -0.132], [0.16, 0.4, 0.02]).cube(P::Porcelain, [0.0, 0.44, -0.15], [0.14, 0.06, 0.03]).cube(P::Dark, [-0.12, -0.3, 0.12], [0.17, 0.9, 0.04]).cube(P::Dark, [0.12, -0.3, 0.12], [0.17, 0.9, 0.04]));
            // Behind him, the pipes of the organ.
            for i in 0..7 { let x = i as f32 * 0.13 - 0.39; let tall = 1.15 - 0.16 * (i as f32 - 3.0).abs(); add(&mut n, CHEST, b().cylinder(P::Gold, [x, 0.3 + tall / 2.0, 0.28], [0.11, tall, 0.11]).cube(P::Dark, [x, 0.42, 0.225], [0.05, 0.05, 0.02])) }
            add(&mut n, FORE_R, b().segment(P::Porcelain, [0.0, -0.3, 0.05], [0.0, -0.36, -0.75], 0.022).shard(P::Aether, [0.0, -0.36, -0.78], [0.1, 0.1, 0.1]));
            n
        }
        Kind::Locomotive => {
            let mut n = beast(P::Gunmetal, P::Spark);
            n.size = kind.facts().tall / 0.95 * 0.72;
            n.limbs[0].model = b().cylinder(P::Gunmetal, [0.0, 0.14, -0.12], [0.62, 1.1, 0.62]).rotated([90.0, 0.0, 0.0]).cube(P::Carpet, [0.0, -0.1, 0.0], [0.6, 0.12, 1.3]).cube(P::Navy, [0.0, 0.3, 0.52], [0.66, 0.66, 0.42]).cube(P::Spark, [-0.335, 0.4, 0.52], [0.01, 0.2, 0.22]).cube(P::Spark, [0.335, 0.4, 0.52], [0.01, 0.2, 0.22]).cube(P::Dark, [0.0, 0.65, 0.52], [0.74, 0.05, 0.5]).cylinder(P::Gold, [0.0, 0.14, -0.3], [0.64, 0.05, 0.64]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [0.0, 0.14, 0.1], [0.64, 0.05, 0.64]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.0, 0.6, -0.42], [0.17, 0.42, 0.17]).cylinder(P::Gold, [0.0, 0.82, -0.42], [0.25, 0.07, 0.25]).shard(P::Gold, [0.0, 0.52, -0.05], [0.2, 0.24, 0.2]);
            n.limbs[1].model = b().cylinder(P::Dark, [0.0, 0.0, -0.22], [0.58, 0.08, 0.58]).rotated([90.0, 0.0, 0.0]).cylinder(P::Iron, [0.0, 0.0, -0.27], [0.3, 0.05, 0.3]).rotated([90.0, 0.0, 0.0]).cylinder(P::Glow, [0.0, 0.32, -0.24], [0.2, 0.12, 0.2]).rotated([90.0, 0.0, 0.0]).cube(P::Spark, [-0.13, 0.04, -0.3], [0.09, 0.05, 0.02]).cube(P::Spark, [0.13, 0.04, -0.3], [0.09, 0.05, 0.02]);
            n.limbs[2].model = b().segment(P::Carpet, [-0.3, 0.0, -0.05], [0.0, -0.3, -0.36], 0.05).segment(P::Carpet, [0.3, 0.0, -0.05], [0.0, -0.3, -0.36], 0.05).segment(P::Carpet, [-0.15, 0.0, -0.08], [0.0, -0.3, -0.36], 0.05).segment(P::Carpet, [0.15, 0.0, -0.08], [0.0, -0.3, -0.36], 0.05).cube(P::Carpet, [0.0, 0.0, -0.06], [0.66, 0.06, 0.06]).cone(P::Ivory, [-0.2, 0.06, -0.12], [0.06, 0.12, 0.06]).cone(P::Ivory, [0.2, 0.06, -0.12], [0.06, 0.12, 0.06]);
            n.limbs[3].model = b().segment(P::Iron, [0.0, -0.1, 0.1], [0.0, -0.16, 0.42], 0.06);
            for i in 0..4 { add(&mut n, 4 + i * 2, b().cylinder(P::Carpet, [0.0, -0.04, 0.0], [0.34, 0.1, 0.34]).rotated([0.0, 0.0, 90.0]).cylinder(P::Iron, [0.0, -0.04, 0.0], [0.14, 0.12, 0.14]).rotated([0.0, 0.0, 90.0])) }
            n
        }
        Kind::Chandelier => {
            let mut limbs = vec![Limb { on: None, at: Vec3::new(0.0, 1.5, 0.0), model: b().shard(P::Gold, [0.0; 3], [0.5, 0.9, 0.5]).cylinder(P::Gold, [0.0, 0.7, 0.0], [0.08, 0.9, 0.08]).shard(P::Ivory, [0.0, -0.55, 0.0], [0.3, 0.6, 0.3]).shard(P::Aether, [0.0, -1.0, 0.0], [0.16, 0.36, 0.16]).cylinder(P::Gold, [0.0, 0.42, 0.0], [0.7, 0.05, 0.7]).cube(P::Red, [-0.09, 0.06, -0.24], [0.08, 0.05, 0.03]).cube(P::Red, [0.09, 0.06, -0.24], [0.08, 0.05, 0.03]) }];
            for i in 0..8 {
                // Every arm holds a light over a string of glass.
                limbs.push(Limb { on: Some(0), at: Vec3::ZERO, model: b().segment(P::Gold, [0.0, -0.05, -0.2], [0.0, -0.22, -0.7], 0.06).segment(P::Gold, [0.0, -0.22, -0.7], [0.0, 0.05, -1.0], 0.05).cylinder(P::Gold, [0.0, 0.08, -1.0], [0.2, 0.04, 0.2]).cylinder(P::Ivory, [0.0, 0.2, -1.0], [0.08, 0.22, 0.08]).shard(P::Spark, [0.0, 0.4, -1.0], [0.1, 0.2, 0.1]).shard(P::Aether, [0.0, -0.36 - 0.1 * (i % 2) as f32, -0.7], [0.08, 0.2, 0.08]).shard(P::Aether, [0.0, -0.12, -1.0], [0.07, 0.17, 0.07]) });
            }
            Body { limbs, size: 1.0 }
        }
        _ => return None,
    })
}
