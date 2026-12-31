//! What everybody is made of: for each kind of machine its limbs, how they hang together, and the ways
//! one can stand, sit and lie. Nothing here draws: it is only blocks and turns.

use super::foes::{Build, Kind};
use glam::{Quat, Vec3};
use oz_core::model::{BlockModel, Paint, Part};

/// One limb: what it hangs from, where, and what it looks like about that point.
#[derive(Clone)]
pub struct Limb {
    pub on: Option<usize>,
    pub at: Vec3,
    pub model: BlockModel,
}

/// A whole body.
#[derive(Clone)]
pub struct Body {
    pub limbs: Vec<Limb>,
    /// How large, next to somebody of 1.8 metres.
    pub size: f32,
}

/// The limbs of anything on two legs.
pub mod man {
    pub const HIPS: usize = 0;
    pub const CHEST: usize = 1;
    pub const HEAD: usize = 2;
    pub const ARM_L: usize = 3;
    pub const FORE_L: usize = 4;
    pub const ARM_R: usize = 5;
    pub const FORE_R: usize = 6;
    pub const LEG_L: usize = 7;
    pub const SHIN_L: usize = 8;
    pub const LEG_R: usize = 9;
    pub const SHIN_R: usize = 10;
    /// From the ankle down: a sole lies flat on what it stands on, however the shin leans.
    pub const FOOT_L: usize = 11;
    pub const FOOT_R: usize = 12;
}
use man::*;

/// The most limbs anything has.
pub const LIMBS: usize = 13;

/// How a body is held: where its first limb is from where it stands, and how every limb is turned
/// from hanging straight.
#[derive(Clone, Copy, Debug)]
pub struct Stance {
    pub up: Vec3,
    pub turns: [Quat; LIMBS],
}

impl Default for Stance {
    fn default() -> Self {
        Self { up: Vec3::ZERO, turns: [Quat::IDENTITY; LIMBS] }
    }
}

/// A turn: nodding forward, to the left, and over to the side.
pub fn bend(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler(glam::EulerRot::YXZ, y, x, z)
}

impl Stance {
    pub fn set(mut self, limb: usize, x: f32, y: f32, z: f32) -> Self {
        self.turns[limb] = bend(x, y, z);
        self
    }
    /// So far toward another.
    pub fn toward(&self, o: &Stance, k: f32) -> Stance {
        let mut s = *self;
        s.up = s.up.lerp(o.up, k);
        for (a, b) in s.turns.iter_mut().zip(&o.turns) { *a = a.slerp(*b, k) }
        s
    }
}

impl Body {
    /// Where each limb is, from where the body stands, and how it is turned.
    pub fn place(&self, s: &Stance) -> Vec<(Vec3, Quat)> {
        let mut out: Vec<(Vec3, Quat)> = Vec::with_capacity(self.limbs.len());
        for (i, l) in self.limbs.iter().enumerate() {
            let turn = s.turns[i.min(LIMBS - 1)];
            out.push(match l.on { None => ((l.at + s.up) * self.size, turn), Some(p) => { let (at, q) = out[p]; (at + q * (l.at * self.size), q * turn) } });
        }
        out
    }
    /// Where one limb is, and how it is turned: what [`Body::place`] says of it, without asking for all the others.
    pub fn at(&self, s: &Stance, limb: usize) -> (Vec3, Quat) {
        let l = &self.limbs[limb];
        let turn = s.turns[limb.min(LIMBS - 1)];
        match l.on { None => ((l.at + s.up) * self.size, turn), Some(p) => { let (at, q) = self.at(s, p); (at + q * (l.at * self.size), q * turn) } }
    }
    /// How far it reaches ahead of its spine and behind it, in metres: hips and chest of one on two legs, with what they wear.
    pub fn deep(&self) -> (f32, f32) {
        let mut ends = (0.0_f32, 0.0_f32);
        for l in [HIPS, CHEST] {
            for p in self.limbs[l].model.parts.iter().filter(|p| p.size.min_element() > 0.02).flat_map(oz_core::model::part_points) { ends = (ends.0.max(-p.z), ends.1.max(p.z)) }
        }
        (ends.0 * self.size, ends.1 * self.size)
    }
    /// The whole of it in one, held like that: for those who never move again.
    pub fn still(&self, s: &Stance) -> BlockModel {
        let mut m = BlockModel::new();
        for (l, (at, q)) in self.limbs.iter().zip(self.place(s)) {
            m.parts.extend(l.model.parts.iter().map(|p| Part { pos: at + q * (p.pos * self.size), size: p.size * self.size, rot: q * p.rot, ..*p }));
        }
        m
    }
}

/// What a body on two legs wears.
pub(super) struct Suit {
    pub(super) shell: Paint,
    pub(super) trim: Paint,
    pub(super) joint: Paint,
    pub(super) eye: Paint,
    /// Wide of shoulder, thick of limb: 1 for most.
    pub(super) broad: f32,
    pub(super) thick: f32,
}

fn b() -> BlockModel {
    BlockModel::new()
}

/// Metres from the knee to the ankle, and from there to the sole, of somebody of 1.8 metres.
pub const ANKLE: f32 = 0.40;
pub const SOLE: f32 = 0.07;

/// A skirt so long, in metres: a piece on each thigh and a short one over both, so that a leg takes its cloth along instead of
/// going through it. The pieces differ a little, for no two of their sides may lie in one plane.
fn skirt(n: &mut Body, cloth: Paint, long: f32) {
    add(n, HIPS, b().cone(cloth, [0.0, -0.02, 0.0], [0.50, 0.30, 0.40]));
    for (l, side, more) in [(LEG_L, 1.0_f32, 0.0), (LEG_R, -1.0, 0.02)] { add(n, l, b().cone(cloth, [0.03 * side, 0.10 - long * 0.5 - more, 0.0], [0.42 + more, long, 0.44 + 2.0 * more])) }
}

/// The common frame: hips, chest, head, arms and legs of plain blocks, old and patched.
pub(super) fn frame(w: &Suit, size: f32) -> Body {
    let (d, t) = (w.broad, w.thick);
    let sh = 0.27 * d;
    let mut limbs = vec![
        Limb { on: None, at: Vec3::new(0.0, 0.94, 0.0), model: b().cube(w.joint, [0.0, 0.02, 0.0], [0.24 * d, 0.13, 0.19]).cube(w.trim, [0.0, 0.07, 0.0], [0.29 * d, 0.06, 0.22]).cylinder(w.joint, [0.0, 0.14, 0.0], [0.13, 0.12, 0.13]) },
        Limb { on: Some(HIPS), at: Vec3::new(0.0, 0.16, 0.0), model: b().cube(w.shell, [0.0, 0.29, 0.0], [0.42 * d, 0.30, 0.25]).cube(w.shell, [0.0, 0.10, 0.0], [0.30 * d, 0.14, 0.20]).cube(w.trim, [0.0, 0.31, -0.128], [0.24 * d, 0.16, 0.02]).cube(w.joint, [0.0, 0.34, 0.14], [0.24 * d, 0.24, 0.07]).cylinder(w.joint, [0.0, 0.47, 0.0], [0.11, 0.08, 0.11]) },
        Limb { on: Some(CHEST), at: Vec3::new(0.0, 0.50, 0.0), model: b().cube(w.shell, [0.0, 0.13, 0.0], [0.21, 0.23, 0.22]).cube(w.joint, [0.0, 0.02, 0.0], [0.16, 0.05, 0.16]).cube(Paint::Dark, [0.0, 0.15, -0.112], [0.18, 0.10, 0.01]).cube(w.eye, [-0.048, 0.155, -0.12], [0.032, 0.032, 0.012]).cube(w.eye, [0.048, 0.155, -0.12], [0.032, 0.032, 0.012]) },
    ];
    for side in [-1.0_f32, 1.0] {
        let arm = limbs.len();
        limbs.push(Limb { on: Some(CHEST), at: Vec3::new(sh * side, 0.38, 0.0), model: b().cube(w.shell, [0.02 * side, 0.0, 0.0], [0.13 * t, 0.14 * t, 0.15 * t]).cylinder(w.joint, [0.0, -0.17, 0.0], [0.075 * t, 0.26, 0.075 * t]).cube(w.shell, [0.0, -0.15, 0.0], [0.092 * t, 0.15, 0.1 * t]) });
        limbs.push(Limb { on: Some(arm), at: Vec3::new(0.0, -0.31, 0.0), model: b().shard(w.joint, [0.0, 0.0, 0.0], [0.10 * t, 0.10 * t, 0.10 * t]).cube(w.shell, [0.0, -0.13, 0.0], [0.085 * t, 0.2, 0.095 * t]).cube(w.joint, [0.0, -0.265, 0.0], [0.07 * t, 0.08, 0.10 * t]).cube(w.joint, [0.0, -0.319, -0.018 * t], [0.062 * t, 0.05, 0.066 * t]).cube(w.joint, [-0.026 * side * t, -0.272, -0.055 * t], [0.024, 0.056, 0.026]) });
    }
    for side in [-1.0_f32, 1.0] {
        let leg = limbs.len();
        limbs.push(Limb { on: Some(HIPS), at: Vec3::new(0.105 * d * side, -0.02, 0.0), model: b().cylinder(w.joint, [0.0, -0.2, 0.0], [0.09 * t, 0.42, 0.09 * t]).cube(w.shell, [0.0, -0.21, -0.005], [0.12 * t, 0.26, 0.13 * t]) });
        limbs.push(Limb { on: Some(leg), at: Vec3::new(0.0, -0.44, 0.0), model: b().shard(w.joint, [0.0, 0.0, 0.0], [0.13 * t.min(1.15), 0.12, 0.13 * t.min(1.15)]).cylinder(w.joint, [0.0, -0.2, 0.0], [0.065 * t, 0.36, 0.065 * t]).cube(w.shell, [0.0, -0.2, -0.01], [0.10 * t, 0.24, 0.11 * t])});
    }
    for shin in [SHIN_L, SHIN_R] {
        limbs.push(Limb { on: Some(shin), at: Vec3::new(0.0, -ANKLE, 0.0), model: b().cube(w.trim, [0.0, -0.036, -0.005], [0.11 * t, 0.068, 0.17]).cube(w.trim, [0.0, -0.043, -0.12], [0.102 * t, 0.046, 0.07]) });
    }
    Body { limbs, size }
}

pub(super) fn add(b: &mut Body, limb: usize, m: BlockModel) {
    b.limbs[limb].model.parts.extend(m.parts);
}

/// The colours people paint themselves.
pub const PAINTS: [Paint; 8] = [Paint::Mustard, Paint::Teal, Paint::Coral, Paint::Olive, Paint::Violet, Paint::Linen, Paint::Navy, Paint::Rose];
/// The same as light, for names and marks: they are told apart by these.
pub const INKS: [[f32; 3]; 8] = [[1.0, 0.78, 0.30], [0.30, 0.90, 0.85], [1.0, 0.50, 0.40], [0.62, 0.85, 0.36], [0.76, 0.55, 1.0], [0.95, 0.92, 0.84], [0.45, 0.62, 1.0], [1.0, 0.58, 0.74]];

/// MARROW: a coat that has been everywhere, a scarf, and a whole house on their back.
pub fn marrow() -> Body {
    let mut n = person(4, 1);
    add(&mut n, CHEST, b().cube(Paint::Rust, [0.0, 0.18, 0.0], [0.5, 0.62, 0.33]).cube(Paint::Walnut, [0.0, 0.2, -0.168], [0.05, 0.56, 0.01])
        .cube(Paint::Coral, [0.0, 0.47, 0.0], [0.34, 0.10, 0.32]).cube(Paint::Coral, [0.13, 0.26, -0.18], [0.10, 0.40, 0.03])
        .cube(Paint::Canvas, [0.0, 0.26, 0.30], [0.44, 0.60, 0.28]).cube(Paint::Olive, [0.0, 0.62, 0.30], [0.60, 0.16, 0.18]).cube(Paint::Olive, [0.0, -0.09, 0.30], [0.56, 0.13, 0.15])
        .cylinder(Paint::Steel, [0.29, 0.20, 0.30], [0.17, 0.12, 0.17]).cube(Paint::Oak, [-0.27, 0.42, 0.32], [0.05, 0.86, 0.05]).cube(Paint::Glow, [-0.27, 0.92, 0.32], [0.10, 0.13, 0.10]).cube(Paint::Iron, [-0.27, 1.0, 0.32], [0.13, 0.03, 0.13]));
    for a in [ARM_L, ARM_R] { add(&mut n, a, b().cube(Paint::Rust, [0.0, -0.13, 0.0], [0.15, 0.32, 0.155])) }
    n
}

/// Somebody with a name: a screen for a face, and clothes, for the sake of it.
pub fn person(paint: u8, look: u32) -> Body {
    let cloth = match PAINTS[usize::from(paint) % 8] { Paint::Violet => Paint::Purple, p => p };
    let mut n = frame(&Suit { shell: Paint::Bone, trim: cloth, joint: Paint::Iron, eye: Paint::Glow, broad: 1.0, thick: 1.0 }, 1.0);
    // A face that means it: two eyes and a mouth, on glass.
    n.limbs[HEAD].model = b().cube(Paint::Cream, [0.0, 0.14, 0.01], [0.24, 0.24, 0.22]).cube(Paint::Iron, [0.0, 0.02, 0.0], [0.13, 0.05, 0.13]).cube(Paint::Dark, [0.0, 0.14, -0.105], [0.20, 0.17, 0.02]).cube(Paint::Glow, [-0.045, 0.165, -0.117], [0.028, 0.045, 0.008]).cube(Paint::Glow, [0.045, 0.165, -0.117], [0.028, 0.045, 0.008]).cube(Paint::Glow, [0.0, 0.095, -0.117], [0.075, 0.012, 0.008]).cylinder(Paint::Iron, [0.125, 0.14, 0.0], [0.05, 0.07, 0.05]);
    add(&mut n, CHEST, b().cube(cloth, [0.0, 0.24, 0.0], [0.408, 0.44, 0.274]).cube(Paint::Walnut, [0.0, 0.03, 0.0], [0.420, 0.05, 0.286]));
    for a in [ARM_L, ARM_R] { add(&mut n, a, b().cube(cloth, [0.0, -0.11, 0.0], [0.118, 0.25, 0.122])) }
    add(&mut n, LEG_L, b().cube(Paint::Navy, [0.0, -0.2, 0.0], [0.14, 0.38, 0.15]));
    add(&mut n, LEG_R, b().cube(Paint::Navy, [0.0, -0.2, 0.0], [0.14, 0.38, 0.15]));
    match look % 7 {
        0 => add(&mut n, HEAD, b().cube(Paint::Walnut, [0.0, 0.29, 0.0], [0.38, 0.03, 0.38]).cube(Paint::Walnut, [0.0, 0.35, 0.0], [0.23, 0.12, 0.23]).cube(cloth, [0.0, 0.315, 0.0], [0.24, 0.03, 0.24])),
        1 => add(&mut n, HEAD, b().cube(cloth, [0.0, 0.285, 0.0], [0.27, 0.07, 0.25]).cube(cloth, [0.0, 0.262, -0.17], [0.22, 0.02, 0.12])),
        2 => { add(&mut n, HEAD, b().cube(Paint::Linen, [0.0, 0.29, 0.02], [0.27, 0.10, 0.26]).shard(cloth, [0.0, 0.37, 0.02], [0.11, 0.11, 0.11])); add(&mut n, CHEST, b().cube(cloth, [0.0, 0.47, 0.0], [0.30, 0.09, 0.27]).cube(cloth, [0.1, 0.33, -0.16], [0.09, 0.3, 0.03])) }
        3 => add(&mut n, CHEST, b().cube(Paint::Canvas, [0.0, 0.26, 0.25], [0.36, 0.42, 0.22]).cylinder(cloth, [0.0, 0.52, 0.25], [0.15, 0.4, 0.15]).rotated([0.0, 0.0, 90.0])),
        4 => add(&mut n, HEAD, b().segment(Paint::Iron, [0.08, 0.26, 0.0], [0.13, 0.46, 0.02], 0.014).shard(Paint::Red, [0.13, 0.47, 0.02], [0.035, 0.035, 0.035])),
        5 => add(&mut n, HEAD, b().cube(Paint::Oak, [0.0, 0.27, 0.05], [0.27, 0.10, 0.22]).cube(Paint::Oak, [0.0, 0.15, 0.13], [0.26, 0.24, 0.05])),
        _ => add(&mut n, HEAD, b().cube(cloth, [0.0, 0.28, 0.0], [0.27, 0.05, 0.25]).segment(cloth, [0.0, 0.28, 0.13], [0.06, 0.12, 0.2], 0.05)),
    }
    n
}

/// Four legs, a head and a tail; from here on every build has limbs of its own.
pub(super) fn beast(shell: Paint, eye: Paint) -> Body {
    let mut limbs = vec![
        Limb { on: None, at: Vec3::new(0.0, 0.62, 0.0), model: b().cube(shell, [0.0, 0.03, -0.24], [0.30, 0.30, 0.42]).cube(Paint::Iron, [0.0, 0.0, 0.14], [0.16, 0.16, 0.42]).cube(shell, [0.0, 0.02, 0.36], [0.24, 0.24, 0.26]).cube(Paint::Rust, [0.0, 0.19, -0.24], [0.12, 0.05, 0.36]) },
        Limb { on: Some(0), at: Vec3::new(0.0, 0.14, -0.44), model: b().segment(Paint::Iron, [0.0, 0.0, 0.04], [0.0, 0.10, -0.14], 0.12).cube(shell, [0.0, 0.14, -0.24], [0.22, 0.19, 0.26]).cube(Paint::Iron, [0.0, 0.10, -0.44], [0.13, 0.08, 0.2]).cube(eye, [-0.07, 0.18, -0.375], [0.045, 0.03, 0.02]).cube(eye, [0.07, 0.18, -0.375], [0.045, 0.03, 0.02]).cone(shell, [-0.08, 0.28, -0.18], [0.07, 0.13, 0.07]).cone(shell, [0.08, 0.28, -0.18], [0.07, 0.13, 0.07]) },
        Limb { on: Some(1), at: Vec3::new(0.0, 0.05, -0.33), model: b().cube(Paint::Iron, [0.0, -0.02, -0.11], [0.12, 0.03, 0.2]).cube(Paint::Steel, [-0.04, 0.02, -0.18], [0.02, 0.05, 0.02]).cube(Paint::Steel, [0.04, 0.02, -0.18], [0.02, 0.05, 0.02]) },
        Limb { on: Some(0), at: Vec3::new(0.0, 0.1, 0.48), model: b().segment(Paint::Iron, [0.0, 0.0, 0.0], [0.0, 0.16, 0.34], 0.035) },
    ];
    for (x, z) in [(-1.0, -0.34), (1.0, -0.34), (-1.0, 0.36), (1.0, 0.36)] {
        let leg = limbs.len();
        limbs.push(Limb { on: Some(0), at: Vec3::new(0.15 * x, -0.02, z), model: b().cube(shell, [0.0, -0.09, 0.0], [0.09, 0.24, 0.13]).cylinder(Paint::Iron, [0.0, -0.2, 0.0], [0.06, 0.2, 0.06]) });
        limbs.push(Limb { on: Some(leg), at: Vec3::new(0.0, -0.28, 0.0), model: b().cylinder(Paint::Iron, [0.0, -0.14, 0.0], [0.05, 0.28, 0.05]).cube(Paint::Rust, [0.0, -0.29, -0.03], [0.07, 0.05, 0.13]) });
    }
    Body { limbs, size: 1.0 }
}

fn mite() -> Body {
    let mut limbs = vec![Limb { on: None, at: Vec3::new(0.0, 0.2, 0.0), model: b().shard(Paint::Metal, [0.0, 0.02, 0.0], [0.34, 0.22, 0.4]).shard(Paint::Teal, [0.0, 0.08, 0.04], [0.26, 0.16, 0.28]).cube(Paint::Red, [0.0, 0.04, -0.17], [0.08, 0.05, 0.05]).cube(Paint::Iron, [0.0, -0.06, -0.18], [0.16, 0.03, 0.08]) }];
    for i in 0..6 {
        let (x, z) = (if i % 2 == 0 { -1.0 } else { 1.0 }, (i / 2) as f32 * 0.12 - 0.12);
        limbs.push(Limb { on: Some(0), at: Vec3::new(0.1 * x, 0.0, z), model: b().segment(Paint::Iron, [0.0, 0.0, 0.0], [0.15 * x, 0.09, 0.0], 0.03).segment(Paint::Steel, [0.15 * x, 0.09, 0.0], [0.23 * x, -0.2, 0.0], 0.022) });
    }
    Body { limbs, size: 1.0 }
}

fn tripod() -> Body {
    // Its hull is a bell with an eye in it; its legs begin above and end a long way down.
    let hull = b().cylinder(Paint::Gunmetal, [0.0, 0.1, 0.0], [2.0, 0.7, 2.0]).cylinder(Paint::Rust, [0.0, -0.3, 0.0], [2.3, 0.18, 2.3]).cone(Paint::Gunmetal, [0.0, 0.8, 0.0], [1.7, 0.8, 1.7]).cylinder(Paint::Iron, [0.0, -0.55, 0.0], [1.0, 0.4, 1.0]).segment(Paint::Iron, [0.4, 1.0, 0.3], [0.5, 2.1, 0.4], 0.05).segment(Paint::Iron, [-0.4, 0.9, 0.3], [-0.55, 1.7, 0.4], 0.05).cube(Paint::Red, [0.5, 2.12, 0.4], [0.09, 0.09, 0.09]).cube(Paint::Mustard, [0.0, 0.1, 1.0], [0.7, 0.3, 0.06]);
    let eye = b().cylinder(Paint::Iron, [0.0, 0.0, -0.25], [0.7, 0.5, 0.7]).rotated([90.0, 0.0, 0.0]).cylinder(Paint::Red, [0.0, 0.0, -0.5], [0.46, 0.05, 0.46]).rotated([90.0, 0.0, 0.0]).cube(Paint::Iron, [0.0, 0.28, -0.42], [0.8, 0.08, 0.4]);
    let mut limbs = vec![Limb { on: None, at: Vec3::new(0.0, 6.5, 0.0), model: hull }, Limb { on: Some(0), at: Vec3::new(0.0, -0.1, -0.85), model: eye }];
    for i in 0..3 {
        let a = i as f32 * std::f32::consts::TAU / 3.0 + 0.5;
        let out = Vec3::new(a.sin(), 0.0, a.cos());
        let leg = limbs.len();
        let k = out * 1.7 + Vec3::Y * 0.9;
        limbs.push(Limb { on: Some(0), at: out * 0.9 + Vec3::Y * 0.1, model: b().shard(Paint::Rust, [0.0, 0.0, 0.0], [0.5, 0.5, 0.5]).segment(Paint::Gunmetal, [0.0, 0.0, 0.0], k.to_array(), 0.24).segment(Paint::Copper, [0.0, 0.18, 0.0], (k + Vec3::Y * 0.1).to_array(), 0.06) });
        let foot = out * 0.55 - Vec3::Y * 7.3;
        limbs.push(Limb { on: Some(leg), at: k, model: b().shard(Paint::Iron, [0.0, 0.0, 0.0], [0.46, 0.46, 0.46]).segment(Paint::Gunmetal, [0.0, 0.0, 0.0], (foot * 0.5).to_array(), 0.21).segment(Paint::Iron, (foot * 0.48).to_array(), foot.to_array(), 0.13).cone(Paint::Rust, [foot.x, foot.y + 0.1, foot.z], [0.5, 0.4, 0.5]) });
    }
    Body { limbs, size: 1.0 }
}

fn kite() -> Body {
    let mut limbs = vec![Limb { on: None, at: Vec3::new(0.0, 0.25, 0.0), model: b().cube(Paint::Cream, [0.0, 0.0, 0.0], [0.3, 0.14, 0.42]).cylinder(Paint::Dark, [0.0, -0.09, -0.16], [0.16, 0.12, 0.16]).cube(Paint::Red, [0.0, -0.1, -0.25], [0.07, 0.07, 0.03]).segment(Paint::Iron, [-0.42, 0.04, -0.32], [0.42, 0.04, 0.32], 0.035).segment(Paint::Iron, [-0.42, 0.04, 0.32], [0.42, 0.04, -0.32], 0.035).segment(Paint::Iron, [-0.1, -0.05, 0.1], [-0.16, -0.24, 0.1], 0.02).segment(Paint::Iron, [0.1, -0.05, 0.1], [0.16, -0.24, 0.1], 0.02) }];
    for (x, z) in [(-0.42, -0.32), (0.42, -0.32), (-0.42, 0.32), (0.42, 0.32)] {
        limbs.push(Limb { on: Some(0), at: Vec3::new(x, 0.09, z), model: b().cube(Paint::Metal, [0.0, 0.02, 0.0], [0.46, 0.01, 0.05]).cube(Paint::Iron, [0.0, 0.0, 0.0], [0.05, 0.05, 0.05]) });
    }
    Body { limbs, size: 1.0 }
}

fn choir() -> Body {
    let mut limbs = vec![Limb { on: None, at: Vec3::new(0.0, 1.3, 0.0), model: b().shard(Paint::Aether, [0.0, 0.0, 0.0], [0.5, 0.9, 0.5]).shard(Paint::Slate, [0.0, 0.55, 0.0], [0.7, 0.5, 0.7]).shard(Paint::Slate, [0.0, -0.6, 0.0], [0.5, 0.9, 0.5]).segment(Paint::Copper, [0.0, -0.8, 0.0], [0.1, -1.3, 0.1], 0.04).segment(Paint::Copper, [0.1, -0.7, 0.0], [-0.15, -1.2, 0.0], 0.04) }];
    for i in 0..7 {
        limbs.push(Limb { on: Some(0), at: Vec3::ZERO, model: b().cube([Paint::Porcelain, Paint::Bone, Paint::Cream][i % 3], [0.0, 0.0, -0.85], [0.26, 0.32, 0.22]).cube(Paint::Dark, [0.0, -0.06, -0.965], [0.1, 0.12, 0.01]).cube(Paint::Aether, [-0.06, 0.05, -0.965], [0.045, 0.03, 0.02]).cube(Paint::Aether, [0.06, 0.05, -0.965], [0.045, 0.03, 0.02]) });
    }
    Body { limbs, size: 1.0 }
}

/// A bird somebody built for a shop window: two wings, a long tail, and a purse.
fn magpie() -> Body {
    let mut limbs = vec![Limb { on: None, at: Vec3::new(0.0, 0.3, 0.0), model: b().shard(Paint::Dark, [0.0, 0.02, 0.0], [0.26, 0.24, 0.52]).shard(Paint::Cream, [0.0, -0.05, 0.02], [0.22, 0.16, 0.36]).shard(Paint::Dark, [0.0, 0.12, -0.28], [0.2, 0.19, 0.22]).cone(Paint::Gold, [0.0, 0.10, -0.45], [0.07, 0.2, 0.07]).rotated([-90.0, 0.0, 0.0]).cube(Paint::Gold, [-0.075, 0.15, -0.32], [0.035, 0.045, 0.045]).cube(Paint::Gold, [0.075, 0.15, -0.32], [0.035, 0.045, 0.045]).segment(Paint::Navy, [0.0, 0.02, 0.2], [0.0, 0.10, 0.78], 0.07).segment(Paint::Teal, [0.03, 0.02, 0.2], [0.07, 0.07, 0.66], 0.045).segment(Paint::Iron, [-0.05, -0.1, 0.0], [-0.06, -0.26, -0.06], 0.02).segment(Paint::Iron, [0.05, -0.1, 0.0], [0.06, -0.26, -0.06], 0.02).shard(Paint::Coral, [0.0, -0.28, -0.06], [0.17, 0.17, 0.17]) }];
    for x in [-1.0_f32, 1.0] {
        limbs.push(Limb { on: Some(0), at: Vec3::new(0.1 * x, 0.08, -0.04), model: b().cube(Paint::Dark, [0.22 * x, 0.0, 0.0], [0.42, 0.025, 0.24]).cube(Paint::Cream, [0.3 * x, 0.014, 0.0], [0.2, 0.012, 0.14]).cube(Paint::Navy, [0.52 * x, 0.0, 0.05], [0.24, 0.02, 0.17]).cube(Paint::Teal, [0.5 * x, -0.012, 0.12], [0.34, 0.012, 0.06]) });
    }
    Body { limbs, size: 1.0 }
}

/// The nursery: a cot on eight legs, with a light inside that all of them sleep round.
fn matron() -> Body {
    let mut sac = b().shard(Paint::Rose, [0.0, 0.25, 0.42], [1.7, 1.5, 1.9]).shard(Paint::Spark, [0.0, 0.18, 0.5], [1.1, 0.95, 1.2]);
    for i in 0..7 { let a = i as f32 * 0.9; sac = sac.shard(Paint::Teal, [a.sin() * 0.72, 0.25 + a.cos() * 0.55, 0.62 + 0.3 * (a * 2.0).sin()], [0.34, 0.24, 0.36]) }
    let front = b().shard(Paint::Metal, [0.0, 0.0, -0.45], [1.1, 0.85, 1.0]).cube(Paint::Linen, [0.0, 0.42, -0.52], [0.62, 0.12, 0.5]).cube(Paint::Red, [0.0, 0.5, -0.7], [0.2, 0.05, 0.06]).cube(Paint::Red, [0.0, 0.5, -0.7], [0.06, 0.05, 0.2]).cube(Paint::Spark, [-0.2, 0.08, -0.9], [0.12, 0.12, 0.06]).cube(Paint::Spark, [0.2, 0.08, -0.9], [0.12, 0.12, 0.06]).cube(Paint::Red, [-0.36, 0.2, -0.8], [0.07, 0.07, 0.06]).cube(Paint::Red, [0.36, 0.2, -0.8], [0.07, 0.07, 0.06]).cone(Paint::Steel, [-0.16, -0.32, -0.95], [0.12, 0.4, 0.12]).rotated([200.0, 0.0, 0.0]).cone(Paint::Steel, [0.16, -0.32, -0.95], [0.12, 0.4, 0.12]).rotated([200.0, 0.0, 0.0]);
    let mut limbs = vec![Limb { on: None, at: Vec3::new(0.0, 1.05, 0.0), model: front.merged(&sac, [0.0, 0.0, 0.0]) }];
    for i in 0..8 {
        let (x, z) = (if i % 2 == 0 { -1.0 } else { 1.0 }, (i / 2) as f32 * 0.34 - 0.62);
        limbs.push(Limb { on: Some(0), at: Vec3::new(0.42 * x, 0.0, z), model: b().shard(Paint::Iron, [0.0; 3], [0.26, 0.26, 0.26]).segment(Paint::Gunmetal, [0.0; 3], [0.85 * x, 0.75, z * 0.6], 0.12).shard(Paint::Rust, [0.85 * x, 0.75, z * 0.6], [0.2, 0.2, 0.2]).segment(Paint::Steel, [0.85 * x, 0.75, z * 0.6], [1.35 * x, -1.0, z * 0.9], 0.08).cone(Paint::Iron, [1.35 * x, -0.98, z * 0.9], [0.16, 0.14, 0.16]) });
    }
    Body { limbs, size: 1.0 }
}

/// A hound the size of a van, behind a blade as wide as a lane.
fn plough() -> Body {
    let mut n = beast(Paint::Mustard, Paint::Red);
    n.size = 1.8 / 0.95;
    let mut blade = b().cube(Paint::Gunmetal, [0.0, -0.18, -0.62], [1.05, 0.5, 0.05]).rotated([-14.0, 0.0, 0.0]).cube(Paint::Rust, [0.0, -0.42, -0.68], [1.1, 0.06, 0.12]);
    for i in 0..5 { blade = blade.cube(if i % 2 == 0 { Paint::Mustard } else { Paint::Dark }, [i as f32 * 0.2 - 0.4, -0.01, -0.61], [0.2, 0.09, 0.06]) }
    blade = blade.segment(Paint::Iron, [-0.2, 0.0, -0.1], [-0.42, -0.2, -0.6], 0.05).segment(Paint::Iron, [0.2, 0.0, -0.1], [0.42, -0.2, -0.6], 0.05);
    // On the neck, but no part of the head: it is what one has to get round.
    n.limbs.push(Limb { on: Some(1), at: Vec3::ZERO, model: blade });
    add(&mut n, 0, b().cylinder(Paint::Spark, [0.0, 0.26, 0.2], [0.12, 0.1, 0.12]).segment(Paint::Iron, [0.12, 0.1, 0.3], [0.14, 0.5, 0.36], 0.05).cube(Paint::Dark, [0.0, 0.14, 0.36], [0.26, 0.05, 0.2]));
    n
}

/// How many different ones there are of what is seen most.
pub const LOOKS: u32 = 4;

/// The body of a kind; `look` tells one from the next.
pub fn of(kind: Kind, look: u32) -> Body {
    use Paint as P;
    let f = kind.facts();
    let size = f.tall / 1.8;
    let suit = |shell, trim, joint, eye, broad, thick| Suit { shell, trim, joint, eye, broad, thick };
    if let Some(n) = super::costumes::of(kind, look) { return n }
    match kind {
        Kind::Hound => beast([P::Rust, P::Slate, P::Bone, P::Burnt][(look % 4) as usize], P::Red),
        Kind::Tick => mite(),
        Kind::Strider => tripod(),
        Kind::Kite => kite(),
        Kind::Magpie => magpie(),
        Kind::Matron => matron(),
        Kind::Plough => plough(),
        Kind::Choir => choir(),
        Kind::Dummy => Body { limbs: vec![Limb { on: None, at: Vec3::ZERO, model: b().cube(P::Wood, [0.0, 0.75, 0.0], [0.1, 1.5, 0.1]).cube(P::Wood, [0.0, 0.05, 0.0], [0.8, 0.1, 0.1]).cube(P::Wood, [0.0, 0.05, 0.0], [0.1, 0.1, 0.8]).cube(P::Canvas, [0.0, 1.15, 0.0], [0.46, 0.6, 0.28]).cylinder(P::Coral, [0.0, 1.18, -0.145], [0.3, 0.02, 0.3]).rotated([90.0, 0.0, 0.0]).cylinder(P::Cream, [0.0, 1.18, -0.157], [0.16, 0.02, 0.16]).rotated([90.0, 0.0, 0.0]).cube(P::Canvas, [0.0, 1.62, 0.0], [0.26, 0.28, 0.26]).cube(P::Wood, [0.0, 1.3, 0.0], [1.3, 0.08, 0.08]) }], size: 1.0 },
        Kind::Husk | Kind::Crawler => {
            let shell = [P::Bone, P::Shell, P::Concrete, P::Linen][(look % 4) as usize];
            let mut n = frame(&suit(shell, P::Rust, P::Iron, P::Glow, 0.96, 0.92), if kind == Kind::Crawler { 0.95 } else { size });
            // A face nobody ever moved into, and what time has done to the rest.
            n.limbs[HEAD].model = b().cube(shell, [0.0, 0.14, 0.0], [0.2, 0.25, 0.21]).cube(P::Porcelain, [0.0, 0.13, -0.11], [0.17, 0.21, 0.03]).cube(P::Dark, [-0.042, 0.155, -0.128], [0.045, 0.03, 0.01]).cube(P::Dark, [0.042, 0.155, -0.128], [0.045, 0.03, 0.01]).cube(P::Dark, [0.03, 0.09, -0.127], [0.012, 0.1, 0.01]).rotated([0.0, 0.0, 24.0]);
            let e = if look % 4 == 3 { P::Red } else { P::Glow };
            add(&mut n, HEAD, b().cube(e, [if look.is_multiple_of(2) { -0.042 } else { 0.042 }, 0.155, -0.134], [0.022, 0.018, 0.006]));
            add(&mut n, CHEST, match look % 4 { 0 => b().cube(P::Rust, [0.12, 0.3, -0.12], [0.14, 0.2, 0.03]).segment(P::Copper, [0.05, 0.1, -0.1], [0.12, 0.3, -0.14], 0.025), 1 => b().cube(P::Rose, [0.0, 0.22, 0.0], [0.45, 0.34, 0.28]).cube(P::Dark, [-0.1, 0.2, -0.142], [0.12, 0.16, 0.01]), 2 => b().cube(P::Petrol, [0.0, 0.2, 0.0], [0.44, 0.42, 0.28]).cube(P::Cream, [0.0, 0.32, -0.145], [0.08, 0.2, 0.01]), _ => b().segment(P::Copper, [-0.1, 0.05, -0.1], [0.1, 0.3, -0.15], 0.03).segment(P::Red, [0.06, 0.05, -0.1], [-0.12, 0.24, -0.14], 0.018) });
            if look % 4 == 2 { n.limbs[FORE_L].model = b().segment(P::Copper, [0.0, 0.0, 0.0], [0.03, -0.14, 0.02], 0.02).segment(P::Copper, [0.0, 0.0, 0.0], [-0.02, -0.1, 0.0], 0.02) }
            if kind == Kind::Crawler { for l in [LEG_L, SHIN_L, LEG_R, SHIN_R, FOOT_L, FOOT_R] { n.limbs[l].model = b() } add(&mut n, HIPS, b().segment(P::Copper, [0.05, 0.0, 0.0], [0.09, -0.3, 0.05], 0.03).segment(P::Red, [-0.05, 0.0, 0.0], [-0.03, -0.38, 0.03], 0.02).segment(P::Copper, [0.0, 0.0, 0.0], [0.02, -0.26, -0.04], 0.03)) }
            n
        }
        Kind::Runner => {
            let mut n = frame(&suit(P::Coral, P::Dark, P::Steel, P::Red, 0.84, 0.74), size);
            add(&mut n, CHEST, b().cube(P::Walnut, [0.24, 0.02, 0.05], [0.12, 0.26, 0.34]).segment(P::Walnut, [-0.18, 0.44, 0.0], [0.22, 0.1, -0.13], 0.04));
            add(&mut n, HEAD, b().cube(P::Coral, [0.0, 0.27, 0.0], [0.24, 0.06, 0.24]).cube(P::Coral, [0.0, 0.25, -0.17], [0.2, 0.02, 0.12]).cube(P::Red, [0.0, 0.155, -0.12], [0.15, 0.02, 0.012]));
            n
        }
        Kind::Boiler => {
            let mut n = frame(&suit(P::Copper, P::Iron, P::Iron, P::Spark, 1.2, 1.25), size);
            n.limbs[CHEST].model = b().cylinder(P::Copper, [0.0, 0.24, 0.0], [0.74, 0.68, 0.74]).cylinder(P::Rust, [0.0, 0.5, 0.0], [0.78, 0.07, 0.78]).cylinder(P::Rust, [0.0, 0.0, 0.0], [0.78, 0.07, 0.78]).cube(P::Iron, [0.0, 0.24, -0.35], [0.36, 0.3, 0.06]).cube(P::Spark, [0.0, 0.24, -0.385], [0.26, 0.2, 0.02]).cube(P::Iron, [0.0, 0.24, -0.40], [0.03, 0.22, 0.02]).segment(P::Iron, [0.2, 0.5, 0.2], [0.3, 0.95, 0.3], 0.12).segment(P::Copper, [-0.3, 0.1, 0.2], [-0.42, 0.5, 0.1], 0.07);
            for a in [ARM_L, ARM_R] { n.limbs[a].at.x *= 1.35 }
            n
        }
        Kind::Screamer => {
            let mut n = frame(&suit(P::Rose, P::Cream, P::Iron, P::Red, 0.86, 0.72), size);
            n.limbs[HEAD].model = b().cube(P::Iron, [0.0, 0.1, 0.02], [0.12, 0.16, 0.12]).cone(P::Mustard, [0.0, 0.16, -0.16], [0.46, 0.42, 0.46]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.0, 0.16, -0.36], [0.4, 0.02, 0.4]).rotated([90.0, 0.0, 0.0]).shard(P::Red, [0.0, 0.16, -0.34], [0.1, 0.1, 0.1]);
            skirt(&mut n, P::Rose, 0.46);
            n
        }
        Kind::Warden => {
            let mut n = frame(&suit(P::Navy, P::Gunmetal, P::Dark, P::Red, 1.18, 1.35), size);
            n.limbs[HEAD].model = b().cube(P::Navy, [0.0, 0.15, 0.0], [0.27, 0.28, 0.28]).cube(P::Dark, [0.0, 0.14, -0.14], [0.24, 0.12, 0.03]).cube(P::Red, [0.0, 0.15, -0.158], [0.2, 0.025, 0.012]).cube(P::Blue, [0.0, 0.31, 0.0], [0.16, 0.05, 0.08]);
            add(&mut n, FORE_L, b().cube(P::Gunmetal, [-0.08, -0.12, -0.16], [0.66, 1.05, 0.05]).cube(P::Dark, [-0.08, -0.46, -0.19], [0.44, 0.12, 0.03]).cube(P::Mustard, [-0.08, -0.12, -0.19], [0.5, 0.07, 0.02]));
            add(&mut n, FORE_R, b().segment(P::Dark, [0.0, -0.3, 0.06], [0.0, -0.36, -0.62], 0.045).segment(P::Blue, [0.0, -0.33, -0.28], [0.0, -0.36, -0.6], 0.055));
            add(&mut n, CHEST, b().cube(P::Gunmetal, [0.0, 0.27, -0.13], [0.42, 0.3, 0.08]).cube(P::Cream, [0.0, 0.33, -0.178], [0.24, 0.06, 0.01]));
            n
        }
        Kind::Lineman => {
            let mut n = frame(&suit(P::Mustard, P::Slate, P::Iron, P::Blue, 0.92, 0.82), size);
            add(&mut n, CHEST, b().cylinder(P::Copper, [0.0, 0.3, 0.26], [0.4, 0.24, 0.4]).rotated([0.0, 0.0, 90.0]).cylinder(P::Walnut, [-0.14, 0.3, 0.26], [0.5, 0.03, 0.5]).rotated([0.0, 0.0, 90.0]).cylinder(P::Walnut, [0.14, 0.3, 0.26], [0.5, 0.03, 0.5]).rotated([0.0, 0.0, 90.0]));
            add(&mut n, HEAD, b().cylinder(P::Mustard, [0.0, 0.27, 0.0], [0.34, 0.03, 0.34]).shard(P::Mustard, [0.0, 0.29, 0.0], [0.27, 0.2, 0.27]));
            add(&mut n, FORE_R, b().segment(P::Wood, [0.0, -0.3, 0.3], [0.0, -0.3, -0.7], 0.04).shard(P::Blue, [0.0, -0.3, -0.75], [0.12, 0.12, 0.12]));
            n
        }
        Kind::Hauler => {
            let mut n = frame(&suit(P::Mustard, P::Dark, P::Iron, P::Glow, 1.65, 1.9), size * 0.94);
            for (a, s) in [(FORE_L, -1.0), (FORE_R, 1.0)] { n.limbs[a].model = b().cube(P::Iron, [0.0, -0.14, 0.0], [0.17, 0.3, 0.19]).cube(P::Mustard, [0.0, -0.34, -0.08], [0.3, 0.14, 0.34]).cube(P::Rust, [0.1 * s, -0.42, -0.3], [0.05, 0.07, 0.3]).cube(P::Rust, [-0.1 * s, -0.42, -0.3], [0.05, 0.07, 0.3]) }
            add(&mut n, CHEST, b().cube(P::Dark, [0.0, 0.16, -0.14], [0.6, 0.06, 0.03]).cube(P::Mustard, [0.0, 0.55, 0.12], [0.62, 0.1, 0.22]).cube(P::Spark, [-0.34, 0.6, -0.02], [0.1, 0.08, 0.1]).segment(P::Iron, [0.28, 0.5, 0.2], [0.3, 0.95, 0.24], 0.1));
            n
        }
        Kind::Mannequin => {
            let mut n = frame(&suit(P::Ivory, P::Ivory, P::Oak, P::Ivory, 0.86, 0.8), size);
            n.limbs[HEAD].model = b().shard(P::Ivory, [0.0, 0.14, 0.0], [0.22, 0.34, 0.26]).cylinder(P::Oak, [0.0, 0.0, 0.0], [0.08, 0.06, 0.08]);
            if look.is_multiple_of(2) { skirt(&mut n, P::Linen, 0.50) }
            n
        }
        Kind::Lamphead => {
            let mut n = frame(&suit(P::Iron, P::Iron, P::Gunmetal, P::Glow, 0.5, 0.42), size);
            n.limbs[HEAD].model = b().cylinder(P::Iron, [0.0, 0.1, 0.0], [0.05, 0.24, 0.05]).segment(P::Iron, [0.0, 0.2, 0.0], [0.0, 0.26, -0.22], 0.04).cube(P::Iron, [0.0, 0.26, -0.24], [0.2, 0.05, 0.3]).cube(P::Glow, [0.0, 0.225, -0.24], [0.15, 0.025, 0.24]);
            n
        }
        Kind::Usher => {
            let coat = [P::Carpet, P::Navy, P::Purple, P::Walnut][(look % 4) as usize];
            let mut n = frame(&suit(coat, P::Gold, P::Dark, P::Glow, 0.92, 0.84), size);
            n.limbs[HEAD].model = b().cube(P::Porcelain, [0.0, 0.14, 0.0], [0.19, 0.26, 0.2]).cube(P::Dark, [-0.045, 0.17, -0.102], [0.05, 0.014, 0.01]).cube(P::Dark, [0.045, 0.17, -0.102], [0.05, 0.014, 0.01]).cube(P::Red, [0.0, 0.08, -0.102], [0.1, 0.014, 0.01]).cylinder(coat, [0.0, 0.31, 0.0], [0.2, 0.1, 0.2]).cylinder(P::Gold, [0.0, 0.27, 0.0], [0.21, 0.02, 0.21]);
            add(&mut n, CHEST, b().cube(P::Gold, [-0.07, 0.34, -0.14], [0.025, 0.025, 0.02]).cube(P::Gold, [0.07, 0.34, -0.14], [0.025, 0.025, 0.02]).cube(P::Gold, [-0.07, 0.24, -0.14], [0.025, 0.025, 0.02]).cube(P::Gold, [0.07, 0.24, -0.14], [0.025, 0.025, 0.02]));
            add(&mut n, FORE_R, b().segment(P::Steel, [0.0, -0.3, 0.05], [0.0, -0.34, -0.55], 0.03));
            n
        }
        Kind::Rustler => {
            let mut n = person([0, 3, 2, 6][(look % 4) as usize], 0);
            n.limbs[HEAD].model = b().cube(P::Rust, [0.0, 0.14, 0.0], [0.22, 0.25, 0.22]).cube(P::Dark, [0.0, 0.17, -0.112], [0.2, 0.06, 0.01]).cube(P::Red, [0.05, 0.17, -0.12], [0.03, 0.03, 0.01]).cube(P::Red, [-0.05, 0.17, -0.12], [0.03, 0.03, 0.01]).cube(P::Coral, [0.0, 0.05, -0.02], [0.25, 0.14, 0.26]).cube(P::Walnut, [0.0, 0.28, 0.0], [0.44, 0.03, 0.44]).cube(P::Walnut, [0.0, 0.34, 0.0], [0.22, 0.11, 0.24]);
            add(&mut n, CHEST, b().cube(P::Canvas, [0.0, 0.18, 0.16], [0.5, 0.62, 0.05]).cube(P::Canvas, [0.0, 0.42, 0.0], [0.56, 0.12, 0.34]));
            n
        }
        Kind::Collector => {
            let mut n = frame(&suit(P::Walnut, P::Burnt, P::Dark, P::Aether, 0.95, 0.72), size);
            n.limbs[HEAD].model = b().cube(P::Dark, [0.0, 0.14, 0.0], [0.17, 0.3, 0.19]).cylinder(P::Aether, [0.0, 0.17, -0.1], [0.07, 0.03, 0.07]).rotated([90.0, 0.0, 0.0]).cylinder(P::Walnut, [0.0, 0.3, 0.0], [0.42, 0.03, 0.42]).cylinder(P::Walnut, [0.0, 0.42, 0.0], [0.2, 0.24, 0.2]);
            for (i, p) in [P::Aether, P::Glow, P::Rose, P::Aether, P::Violet].into_iter().enumerate() { let x = i as f32 * 0.13 - 0.26; add(&mut n, HIPS, b().segment(P::Copper, [x, 0.06, -0.12], [x, -0.06, -0.15], 0.01).cylinder(p, [x, -0.12, -0.15], [0.07, 0.11, 0.07]).cylinder(P::Copper, [x, -0.055, -0.15], [0.08, 0.02, 0.08])) }
            add(&mut n, CHEST, b().cube(P::Walnut, [0.0, 0.1, 0.13], [0.5, 0.95, 0.05]).cube(P::Burnt, [0.0, 0.46, 0.04], [0.5, 0.14, 0.34]));
            for a in [FORE_L, FORE_R] { add(&mut n, a, b().segment(P::Steel, [0.03, -0.3, 0.0], [0.05, -0.62, -0.1], 0.02).segment(P::Steel, [-0.03, -0.3, 0.0], [-0.05, -0.62, -0.1], 0.02).segment(P::Steel, [0.0, -0.3, -0.03], [0.0, -0.64, -0.14], 0.02)) }
            n
        }
        Kind::Concierge => {
            let mut n = frame(&suit(P::Dark, P::Gold, P::Gunmetal, P::Glow, 1.0, 0.9), size);
            n.limbs[HEAD].model = b().cylinder(P::Gold, [0.0, 0.05, 0.0], [0.4, 0.05, 0.4]).shard(P::Gold, [0.0, 0.12, 0.0], [0.38, 0.4, 0.38]).cylinder(P::Gold, [0.0, 0.34, 0.0], [0.06, 0.06, 0.06]).cube(P::Dark, [0.0, 0.14, -0.15], [0.2, 0.05, 0.05]).cube(P::Red, [-0.05, 0.14, -0.178], [0.04, 0.03, 0.01]).cube(P::Red, [0.05, 0.14, -0.178], [0.04, 0.03, 0.01]);
            add(&mut n, CHEST, b().cube(P::Cream, [0.0, 0.3, -0.132], [0.14, 0.3, 0.02]).cube(P::Red, [0.0, 0.42, -0.145], [0.1, 0.05, 0.02]).cube(P::Dark, [0.0, -0.05, 0.15], [0.34, 0.6, 0.04]));
            add(&mut n, FORE_R, b().segment(P::Gold, [0.0, -0.3, 0.1], [0.0, -0.32, -0.9], 0.05).cube(P::Gold, [0.0, -0.4, -0.84], [0.04, 0.16, 0.05]).cube(P::Gold, [0.0, -0.4, -0.7], [0.04, 0.16, 0.05]).cylinder(P::Gold, [0.0, -0.3, 0.16], [0.2, 0.03, 0.2]));
            n
        }
        Kind::Nurse => {
            let mut n = frame(&suit(P::Linen, P::Rose, P::Steel, P::Green, 0.86, 0.74), size);
            n.limbs[HEAD].model = b().shard(P::Porcelain, [0.0, 0.14, 0.0], [0.22, 0.3, 0.24]).cube(P::Green, [-0.05, 0.16, -0.105], [0.05, 0.02, 0.02]).cube(P::Green, [0.05, 0.16, -0.105], [0.05, 0.02, 0.02]).cube(P::Porcelain, [0.0, 0.30, 0.0], [0.27, 0.11, 0.2]).cube(P::Red, [0.0, 0.31, -0.105], [0.09, 0.03, 0.01]).cube(P::Red, [0.0, 0.31, -0.105], [0.03, 0.09, 0.01]);
            skirt(&mut n, P::Linen, 0.52);
            add(&mut n, CHEST, b().cylinder(P::Green, [-0.1, 0.24, 0.2], [0.12, 0.42, 0.12]).cylinder(P::Green, [0.1, 0.24, 0.2], [0.12, 0.42, 0.12]).cube(P::Steel, [0.0, 0.46, 0.2], [0.4, 0.05, 0.16]).cube(P::Carpet, [0.0, 0.3, -0.135], [0.12, 0.035, 0.01]).cube(P::Carpet, [0.0, 0.3, -0.135], [0.035, 0.12, 0.01]));
            add(&mut n, FORE_R, b().cylinder(P::Steel, [0.0, -0.36, 0.0], [0.05, 0.16, 0.05]).cylinder(P::Green, [0.0, -0.42, 0.0], [0.04, 0.1, 0.04]).segment(P::Steel, [0.0, -0.46, 0.0], [0.0, -0.66, 0.0], 0.012));
            n
        }
        Kind::Postmaster => {
            let mut n = frame(&suit(P::Carpet, P::Gold, P::Iron, P::Glow, 1.1, 1.0), size);
            // A letter box, where a head would do as well.
            n.limbs[HEAD].model = b().cylinder(P::Carpet, [0.0, 0.14, 0.0], [0.34, 0.34, 0.34]).cylinder(P::Carpet, [0.0, 0.33, 0.0], [0.4, 0.06, 0.4]).cylinder(P::Gold, [0.0, 0.0, 0.0], [0.36, 0.03, 0.36]).cube(P::Dark, [0.0, 0.2, -0.165], [0.22, 0.04, 0.03]).cube(P::Glow, [-0.05, 0.2, -0.176], [0.03, 0.025, 0.02]).cube(P::Glow, [0.05, 0.2, -0.176], [0.03, 0.025, 0.02]).cube(P::Cream, [0.0, 0.08, -0.17], [0.14, 0.09, 0.015]);
            add(&mut n, CHEST, b().cylinder(P::Gunmetal, [0.16, 0.5, 0.16], [0.24, 0.66, 0.24]).rotated([-24.0, 0.0, 0.0]).cylinder(P::Dark, [0.16, 0.8, 0.03], [0.18, 0.06, 0.18]).rotated([-24.0, 0.0, 0.0]).cube(P::Canvas, [-0.26, 0.05, 0.06], [0.16, 0.34, 0.36]).cube(P::Cream, [-0.26, 0.24, 0.0], [0.12, 0.08, 0.2]).segment(P::Canvas, [-0.24, 0.2, 0.0], [0.2, 0.46, -0.14], 0.05));
            add(&mut n, FORE_L, b().cube(P::Oak, [0.0, -0.36, -0.06], [0.24, 0.2, 0.24]).cube(P::Cream, [0.0, -0.36, -0.06], [0.05, 0.205, 0.245]).cube(P::Cream, [0.0, -0.36, -0.06], [0.245, 0.205, 0.05]));
            n
        }
        Kind::Doorman => {
            let mut n = frame(&suit(P::Teal, P::Gold, P::Iron, P::Glow, 1.06, 1.05), size);
            n.limbs[HEAD].model = b().cube(P::Bone, [0.0, 0.13, 0.0], [0.2, 0.24, 0.21]).cube(P::Dark, [0.0, 0.16, -0.106], [0.17, 0.05, 0.01]).cube(P::Red, [-0.04, 0.16, -0.113], [0.03, 0.02, 0.01]).cube(P::Red, [0.04, 0.16, -0.113], [0.03, 0.02, 0.01]).cylinder(P::Teal, [0.0, 0.34, 0.0], [0.26, 0.24, 0.26]).cylinder(P::Teal, [0.0, 0.23, 0.0], [0.38, 0.02, 0.38]).cylinder(P::Gold, [0.0, 0.26, 0.0], [0.27, 0.04, 0.27]);
            let door = [P::Oak, P::Coral, P::Navy, P::Cream][(look % 4) as usize];
            add(&mut n, FORE_L, b().cube(door, [-0.12, 0.06, -0.22], [0.96, 1.9, 0.08]).cube(P::Walnut, [-0.12, -0.42, -0.267], [0.68, 0.62, 0.02]).cube(P::Walnut, [-0.12, 0.46, -0.267], [0.68, 0.7, 0.02]).cylinder(P::Gold, [-0.5, 0.08, -0.29], [0.09, 0.07, 0.09]).rotated([90.0, 0.0, 0.0]).cube(P::Gold, [-0.12, -0.82, -0.268], [0.2, 0.09, 0.02]).cube(P::Gold, [-0.12, -0.02, -0.268], [0.3, 0.05, 0.02]).cube(P::Rust, [0.34, 0.68, -0.2], [0.06, 0.2, 0.12]).cube(P::Rust, [0.34, -0.52, -0.2], [0.06, 0.2, 0.12]));
            n
        }
        Kind::Vendor => {
            let mut n = frame(&suit(P::Navy, P::Steel, P::Iron, P::Glow, 1.4, 1.35), size);
            // The whole of it is the machine; arms and legs fold away behind and inside.
            n.limbs[HEAD].model = b().cube(P::Coral, [0.0, 0.05, 0.0], [0.86, 0.2, 0.6]).cube(P::Cream, [0.0, 0.05, -0.305], [0.7, 0.12, 0.01]).cube(P::Coral, [-0.12, 0.05, -0.312], [0.3, 0.05, 0.01]);
            let mut m = b().cube(P::Navy, [0.0, 0.0, 0.0], [0.86, 1.02, 0.6]).cube(P::Glow, [-0.1, 0.12, -0.305], [0.56, 0.62, 0.012]);
            for r in 0..3 { let y = 0.32 - r as f32 * 0.2; m = m.cube(P::Dark, [-0.1, y - 0.09, -0.315], [0.55, 0.02, 0.02]); for k in 0..4 { m = m.cylinder([P::Coral, P::Mustard, P::Teal, P::Green][(r + k) % 4], [k as f32 * 0.13 - 0.3, y, -0.32], [0.075, 0.13, 0.03]) } }
            m = m.cube(P::Dark, [-0.1, -0.36, -0.31], [0.56, 0.16, 0.02]).cube(P::Steel, [-0.24, -0.33, -0.325], [0.05, 0.09, 0.02]).cube(P::Steel, [-0.1, -0.33, -0.325], [0.05, 0.09, 0.02]).cube(P::Steel, [0.04, -0.33, -0.325], [0.05, 0.09, 0.02]).cube(P::Steel, [0.31, 0.14, -0.31], [0.14, 0.3, 0.02]).cube(P::Red, [0.31, 0.32, -0.32], [0.06, 0.03, 0.02]);
            n.limbs[CHEST].model = b().merged(&m, [0.0, 0.12, 0.0]);
            for (a, s) in [(ARM_L, -1.0_f32), (ARM_R, 1.0)] { n.limbs[a].at = Vec3::new(0.5 * s, 0.4, 0.0) }
            for (l, s) in [(LEG_L, -1.0_f32), (LEG_R, 1.0)] { n.limbs[l].at.x = 0.24 * s }
            n
        }
        Kind::Photographer => {
            let mut n = frame(&suit(P::Dark, P::Walnut, P::Gunmetal, P::White, 0.86, 0.72), size);
            n.limbs[HEAD].model = b().cube(P::Walnut, [0.0, 0.16, 0.02], [0.3, 0.26, 0.24]).cylinder(P::Gunmetal, [0.0, 0.15, -0.16], [0.18, 0.16, 0.18]).rotated([90.0, 0.0, 0.0]).cylinder(P::Aether, [0.0, 0.15, -0.245], [0.13, 0.015, 0.13]).rotated([90.0, 0.0, 0.0]).cube(P::Gold, [0.0, 0.3, 0.0], [0.12, 0.05, 0.1]).segment(P::Steel, [0.17, 0.2, 0.0], [0.24, 0.42, -0.03], 0.025).cylinder(P::Steel, [0.24, 0.46, -0.05], [0.26, 0.05, 0.26]).rotated([70.0, 0.0, 0.0]).shard(P::White, [0.24, 0.46, -0.1], [0.12, 0.12, 0.12]);
            add(&mut n, CHEST, b().cube(P::Dark, [0.0, 0.1, 0.02], [0.46, 0.7, 0.3]).cube(P::Walnut, [0.0, 0.34, -0.14], [0.05, 0.4, 0.03]).cube(P::Canvas, [0.25, 0.0, 0.1], [0.14, 0.24, 0.24]));
            n
        }
        Kind::Champion => {
            let mut n = frame(&suit(P::Bone, P::Gold, P::Gunmetal, P::Red, 1.25, 1.3), size);
            for a in [FORE_L, FORE_R] { n.limbs[a].model = b().cylinder(P::Bone, [0.0, -0.12, 0.0], [0.13, 0.22, 0.13]).cylinder(P::Cream, [0.0, -0.24, 0.0], [0.17, 0.05, 0.17]).shard(P::Carpet, [0.0, -0.4, -0.02], [0.36, 0.38, 0.4]).cube(P::Carpet, [0.0, -0.4, -0.04], [0.25, 0.26, 0.28]) }
            add(&mut n, HIPS, b().cube(P::Carpet, [0.0, -0.1, 0.0], [0.4, 0.26, 0.28]).cube(P::Walnut, [0.0, 0.05, 0.0], [0.44, 0.1, 0.3]).cylinder(P::Gold, [0.0, 0.05, -0.17], [0.26, 0.05, 0.26]).rotated([90.0, 0.0, 0.0]).shard(P::Spark, [0.0, 0.05, -0.2], [0.09, 0.09, 0.05]));
            add(&mut n, HEAD, b().cube(P::Carpet, [0.0, 0.2, 0.02], [0.28, 0.16, 0.27]).cube(P::Carpet, [-0.12, 0.1, 0.0], [0.06, 0.2, 0.22]).cube(P::Carpet, [0.12, 0.1, 0.0], [0.06, 0.2, 0.22]));
            add(&mut n, CHEST, b().cube(P::Rust, [0.12, 0.32, -0.133], [0.12, 0.16, 0.02]).segment(P::Copper, [-0.2, 0.2, -0.14], [0.02, 0.36, -0.14], 0.02));
            n
        }
        Kind::Foreman => {
            let mut n = frame(&suit(P::Iron, P::Mustard, P::Rust, P::Spark, 1.5, 1.6), size * 0.96);
            add(&mut n, HEAD, b().cylinder(P::Mustard, [0.0, 0.26, 0.0], [0.4, 0.04, 0.4]).shard(P::Mustard, [0.0, 0.29, 0.0], [0.32, 0.26, 0.32]));
            add(&mut n, CHEST, b().cube(P::Dark, [0.0, 0.22, -0.13], [0.34, 0.26, 0.04]).cube(P::Spark, [0.0, 0.22, -0.155], [0.28, 0.05, 0.02]).cube(P::Spark, [0.0, 0.3, -0.155], [0.28, 0.04, 0.02]).cube(P::Spark, [0.0, 0.14, -0.155], [0.28, 0.04, 0.02]).segment(P::Rust, [-0.24, 0.4, 0.16], [-0.26, 0.95, 0.2], 0.13).segment(P::Rust, [0.24, 0.4, 0.16], [0.26, 0.85, 0.2], 0.13));
            n.limbs[FORE_R].model = b().cylinder(P::Rust, [0.0, -0.16, 0.0], [0.18, 0.34, 0.18]).cube(P::Gunmetal, [0.0, -0.44, -0.02], [0.36, 0.3, 0.5]).cube(P::Spark, [0.0, -0.44, -0.28], [0.28, 0.2, 0.02]);
            n
        }
        // All the others were dressed above.
        _ => frame(&suit(P::Bone, P::Rust, P::Iron, P::Glow, 1.0, 1.0), size),
    }
}

// ---- Ways to be ----

/// Standing about.
pub fn stands() -> Stance {
    Stance::default().set(ARM_L, 0.05, 0.0, -0.08).set(ARM_R, 0.05, 0.0, 0.08).set(FORE_L, 0.15, 0.0, 0.0).set(FORE_R, 0.15, 0.0, 0.0)
}
/// Sitting on something half a metre high.
pub fn sits() -> Stance {
    Stance { up: Vec3::new(0.0, -0.42, 0.0), ..stands() }.set(LEG_L, 1.5, 0.0, -0.06).set(LEG_R, 1.5, 0.0, 0.06).set(SHIN_L, -1.45, 0.0, 0.0).set(SHIN_R, -1.45, 0.0, 0.0).set(ARM_L, 0.55, 0.0, -0.05).set(ARM_R, 0.55, 0.0, 0.05).set(FORE_L, 0.6, 0.0, 0.0).set(FORE_R, 0.6, 0.0, 0.0)
}
/// On the ground, back against something, head down.
pub fn slumps() -> Stance {
    Stance { up: Vec3::new(0.0, -0.82, 0.0), ..stands() }.set(HIPS, -0.28, 0.0, 0.05).set(LEG_L, 1.75, 0.0, -0.22).set(LEG_R, 1.8, 0.0, 0.16).set(SHIN_L, -0.12, 0.0, 0.0).set(SHIN_R, -0.3, 0.0, 0.0).set(HEAD, -0.55, 0.2, 0.1).set(ARM_L, 0.35, 0.0, -0.3).set(ARM_R, 0.4, 0.0, 0.25).set(FORE_L, 0.3, 0.0, 0.0).set(FORE_R, 0.4, 0.0, 0.0).set(CHEST, -0.12, 0.0, 0.0)
}
/// On its back.
pub fn lies() -> Stance {
    Stance { up: Vec3::new(0.0, -0.80, 0.0), ..stands() }.set(HIPS, std::f32::consts::FRAC_PI_2, 0.0, 0.0).set(ARM_L, 0.1, 0.0, -0.25).set(ARM_R, 0.1, 0.0, 0.25)
}
/// On one knee.
pub fn kneels() -> Stance {
    Stance { up: Vec3::new(0.0, -0.44, 0.0), ..stands() }.set(LEG_L, 1.5, 0.0, 0.0).set(SHIN_L, -1.5, 0.0, 0.0).set(LEG_R, 0.05, 0.0, 0.0).set(SHIN_R, -1.55, 0.0, 0.0).set(HEAD, -0.35, 0.0, 0.0).set(ARM_L, 0.7, 0.0, 0.1).set(ARM_R, 0.9, 0.0, -0.1).set(FORE_L, 0.5, 0.0, 0.0).set(FORE_R, 0.5, 0.0, 0.0)
}
/// One arm out toward something.
pub fn reaches() -> Stance {
    stands().set(ARM_R, 1.5, 0.0, 0.0).set(FORE_R, 0.05, 0.0, 0.0).set(HEAD, 0.05, 0.0, 0.0)
}
/// Looking up at where the sun was.
pub fn looks_up() -> Stance {
    stands().set(HEAD, 0.5, 0.0, 0.0).set(CHEST, 0.08, 0.0, 0.0)
}
/// Arms round somebody.
pub fn holds() -> Stance {
    stands().set(ARM_L, 1.15, -0.5, 0.0).set(ARM_R, 1.15, 0.5, 0.0).set(FORE_L, 0.6, 0.0, 0.7).set(FORE_R, 0.6, 0.0, -0.7).set(HEAD, -0.25, 0.25, 0.0)
}
/// Dancing with somebody.
pub fn dances() -> Stance {
    stands().set(ARM_L, 1.4, 0.7, -0.4).set(FORE_L, 0.3, 0.0, 0.0).set(ARM_R, 1.0, 0.2, 0.0).set(FORE_R, 0.8, 0.0, -0.4).set(LEG_L, 0.25, 0.0, 0.0).set(SHIN_L, -0.2, 0.0, 0.0).set(HEAD, -0.1, 0.2, 0.08)
}

/// It is built like a man, and moves like one.
pub fn walks_on_two(kind: Kind) -> bool {
    matches!(kind.facts().build, Build::Man | Build::Crawl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_body_stands_on_the_ground_and_is_as_tall_as_it_should_be() {
        for k in Kind::ALL {
            for look in 0..LOOKS {
                let n = of(k, look);
                assert!(n.limbs.len() <= LIMBS, "{k:?}");
                assert!(n.limbs.iter().enumerate().all(|(i, l)| l.on.is_none_or(|p| p < i)));
                let m = n.still(&Stance::default());
                let low = m.parts.iter().map(|p| p.pos.y - p.size.min_element() * 0.5).fold(f32::MAX, f32::min);
                let high = m.parts.iter().map(|p| p.pos.y).fold(f32::MIN, f32::max);
                if k.aloft() == 0.0 && k != Kind::Crawler { assert!(low.abs() < 0.35, "{k:?} stands at {low}") }
                assert!((high - k.facts().tall).abs() < 0.5 + k.facts().tall * 0.3 || k == Kind::Crawler, "{k:?} is {high} high");
            }
        }
    }
}
