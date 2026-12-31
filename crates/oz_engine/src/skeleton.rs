//! Bodies that bend. A sculpted rig is skinned over two dozen joints, every joint is a spring,
//! and a [`Pose`] only says where the joints would like to be: weight, lag and follow-through
//! come from the springs, and the feet find the floor by themselves.

mod fallen;
pub use fallen::{Fallen, Manner, Thud};

use crate::{
    art::Art,
    rig::{HEAD as H_PART, LEFT, LEG_L, LEG_R, RIGHT, Rig, TRUNK},
    sculpt::v,
};
use bevy::{camera::primitives::Aabb, light::NotShadowCaster, mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}, prelude::*};
use oz_core::{body::Body, noise::smooth};
use std::f32::consts::PI;

/// How many joints everything has; what it has no use for stays where it is.
pub const JOINTS: usize = 24;
pub const HIPS: usize = 0;
pub const WAIST: usize = 1;
pub const CHEST: usize = 2;
pub const NECK: usize = 3;
pub const HEAD: usize = 4;
pub const JAW: usize = 5;
/// Left and right: shoulder, elbow, wrist.
pub const ARM: [usize; 2] = [6, 9];
/// Left and right: hip, knee, ankle, and a fourth for those with four a side.
pub const LEG: [usize; 2] = [12, 16];
/// Cloth from the hips down.
pub const HEM: usize = 20;
pub const HEM2: usize = 21;
pub const TAIL: usize = 22;
pub const TAIL2: usize = 23;

const PARENT: [usize; JOINTS] = [0, 0, 1, 2, 3, 4, 2, 6, 7, 2, 9, 10, 0, 12, 13, 0, 0, 16, 17, 0, 0, 20, 0, 22];

fn parent(body: Body, j: usize) -> usize {
    match body {
        // Four legs a side, each from the shell.
        Body::Crab if (12..20).contains(&j) => HIPS,
        _ => PARENT[j],
    }
}

/// Where the joints of a body are, standing at rest.
#[derive(Clone, Copy)]
pub struct Frame {
    pub body: Body,
    /// Arms that hang, on something that otherwise has wings.
    hang: bool,
    pub at: [Vec3; JOINTS],
}

fn frame(body: Body, rig: &Rig) -> Frame {
    let mut at = [Vec3::ZERO; JOINTS];
    let p = |i: usize| rig.parts[i].at;
    let side = [-1.0f32, 1.0];
    match body {
        Body::Man | Body::Robe | Body::Hole | Body::Child => {
            let (hips, elbow, wrist, knee, ankle) = match body {
                Body::Man => (0.92, v(0.0, -0.31, 0.055), v(0.0, -0.575, -0.13), v(0.0, -0.42, -0.04), v(0.0, -0.82, 0.02)),
                Body::Robe => (1.02, v(0.0, -0.33, 0.045), v(0.0, -0.575, -0.13), v(0.0, -0.46, -0.04), v(0.0, -0.93, 0.02)),
                Body::Hole => (0.90, v(0.0, -0.34, 0.06), v(0.0, -0.66, -0.12), v(0.0, -0.42, -0.04), v(0.0, -0.80, 0.02)),
                _ => (0.46, v(0.0, -0.20, 0.02), v(0.0, -0.34, -0.055), v(0.0, -0.15, -0.012), v(0.0, -0.285, 0.008)),
            };
            let (head, arms) = (p(H_PART), p(LEFT).y);
            let k = arms - hips;
            at[HIPS] = v(0.0, hips, 0.01);
            at[WAIST] = v(0.0, hips + k * 0.26, 0.01);
            at[CHEST] = v(0.0, hips + k * 0.60, head.z * 0.3);
            at[NECK] = v(0.0, head.y - 0.055, head.z + 0.02);
            at[HEAD] = head + v(0.0, 0.035, 0.012);
            at[JAW] = head + v(0.0, 0.075, -0.010);
            for s in 0..2 {
                let a = p([LEFT, RIGHT][s]);
                at[ARM[s]] = a;
                at[ARM[s] + 1] = a + elbow;
                at[ARM[s] + 2] = a + wrist;
                let l = if body == Body::Man || body == Body::Child { p([LEG_L, LEG_R][s]) } else { v(side[s] * 0.095, hips - 0.04, 0.0) };
                at[LEG[s]] = l;
                at[LEG[s] + 1] = l + knee;
                at[LEG[s] + 2] = l + ankle;
                at[LEG[s] + 3] = l;
            }
            at[HEM] = at[HIPS];
            at[HEM2] = v(0.0, hips * 0.52, 0.01);
            (at[TAIL], at[TAIL2]) = (at[HIPS], at[HIPS]);
        }
        Body::Beast | Body::Stag => {
            let stag = body == Body::Stag;
            let spine = if stag { [v(0.0, 1.56, 0.55), v(0.0, 1.60, 0.20), v(0.0, 1.60, -0.15), v(0.0, 1.80, -0.66)] } else { [v(0.0, 0.78, 0.33), v(0.0, 0.80, 0.10), v(0.0, 0.80, -0.13), v(0.0, 0.86, -0.39)] };
            at[..4].copy_from_slice(&spine);
            at[HEAD] = p(H_PART);
            at[JAW] = p(H_PART) + v(0.0, 0.0, -0.03) * if stag { 1.75 } else { 1.0 };
            for s in 0..2 {
                let (a, l) = (p([LEFT, RIGHT][s]), p([LEG_L, LEG_R][s]));
                let (fk, fh, bk, bh) = if stag { (v(0.0, -0.58, 0.03), v(0.0, -1.0, 0.0), v(0.0, -0.46, -0.13), v(0.0, -0.82, 0.13)) } else { (v(0.0, -0.28, 0.03), v(0.0, -0.50, -0.01), v(0.0, -0.24, -0.075), v(0.0, -0.44, 0.085)) };
                (at[ARM[s]], at[ARM[s] + 1], at[ARM[s] + 2]) = (a, a + fk, a + fh);
                (at[LEG[s]], at[LEG[s] + 1], at[LEG[s] + 2], at[LEG[s] + 3]) = (l, l + bk, l + bh, l);
            }
            (at[TAIL], at[TAIL2]) = if stag { (at[HIPS], at[HIPS]) } else { (v(0.0, 0.80, 0.46), v(0.0, 0.66, 0.63)) };
            (at[HEM], at[HEM2]) = (at[CHEST], at[CHEST]);
        }
        Body::Moth | Body::Wisp => {
            let moth = body == Body::Moth;
            at[HIPS] = v(0.0, if moth { 1.15 } else { 1.05 }, 0.04);
            at[WAIST] = v(0.0, 1.20, 0.03);
            at[CHEST] = v(0.0, 1.27, 0.01);
            at[NECK] = v(0.0, if moth { 1.40 } else { 1.32 }, -0.02);
            at[HEAD] = if moth { p(H_PART) } else { v(0.0, 1.36, -0.08) };
            at[JAW] = at[HEAD] + v(0.0, 0.05, -0.01);
            for s in 0..2 {
                let a = p([LEFT, RIGHT][s]);
                (at[ARM[s]], at[ARM[s] + 1], at[ARM[s] + 2]) = (a, a + v(side[s] * 0.28, 0.05, 0.02), a + v(side[s] * 0.52, 0.05, 0.04));
                for k in 0..4 {
                    at[LEG[s] + k] = at[HIPS];
                }
            }
            (at[TAIL], at[TAIL2]) = if moth { (v(0.0, 1.02, 0.08), v(0.0, 0.80, 0.06)) } else { (v(0.0, 0.82, 0.02), v(0.0, 0.55, -0.02)) };
            (at[HEM], at[HEM2]) = (at[HIPS], at[HIPS]);
        }
        Body::Crab => {
            at.fill(v(0.0, 0.55, 0.05));
            at[CHEST] = v(0.0, 0.86, 0.03);
            at[NECK] = at[CHEST];
            for s in 0..2 {
                let (a, l) = (p([LEFT, RIGHT][s]), p([LEG_L, LEG_R][s]));
                (at[ARM[s]], at[ARM[s] + 1], at[ARM[s] + 2]) = (a, a + v(side[s] * 0.20, 0.05, -0.12), a + v(side[s] * 0.21, 0.02, -0.27));
                for k in 0..4 {
                    at[LEG[s] + k] = l + v(0.0, 0.0, -0.24 + k as f32 * 0.17);
                }
            }
        }
        Body::Chest => {
            at.fill(v(0.0, 0.20, 0.0));
            at[HEAD] = p(H_PART);
            for s in 0..2 {
                let a = v(side[s] * 0.42, 0.32, -0.02);
                (at[ARM[s]], at[ARM[s] + 1], at[ARM[s] + 2]) = (a, a, a);
                for k in 0..4 {
                    at[LEG[s] + k] = p([LEG_L, LEG_R][s]);
                }
            }
            (at[TAIL], at[TAIL2]) = (v(0.0, 0.42, -0.26), v(-0.05, 0.20, -0.46));
        }
    }
    let hang = body == Body::Wisp && rig.parts[LEFT].shape.lit.places().fold(0.0f32, |l, (p, _)| l.min(p.y)) < -0.4 && !rig.parts[H_PART].shape.lit.is_empty();
    if hang {
        at[HEAD] = p(H_PART) + v(0.0, 0.035, 0.012);
        at[JAW] = p(H_PART) + v(0.0, 0.075, -0.01);
        for s in 0..2 {
            let a = p([LEFT, RIGHT][s]);
            (at[ARM[s] + 1], at[ARM[s] + 2]) = (a + v(0.0, -0.24, 0.03), a + v(0.0, -0.42, -0.08));
        }
    }
    Frame { body, hang, at }
}

type Weight = [(usize, f32); 4];

fn all(j: usize) -> Weight {
    [(j, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]
}

/// Along a run of joints, each beginning at a place on `s`, blended over `soft` either side.
fn along(run: &[(usize, f32)], s: f32, soft: f32) -> Weight {
    let mut i = 0;
    while i + 1 < run.len() && s > run[i + 1].1 - soft {
        i += 1;
    }
    if i == 0 {
        return all(run[0].0);
    }
    let k = smooth((s - (run[i].1 - soft)) / (2.0 * soft));
    [(run[i].0, k), (run[i - 1].0, 1.0 - k), (0, 0.0), (0, 0.0)]
}

fn bind(f: &Frame, part: usize, held: bool, p: Vec3) -> Weight {
    let at = &f.at;
    let upright = f.body.upright();
    let small = if f.body == Body::Child { 0.55 } else { 1.0 };
    match part {
        TRUNK if held && upright => all(CHEST),
        TRUNK => match f.body {
            Body::Man | Body::Robe | Body::Hole | Body::Child => {
                if p.y >= at[HIPS].y - 0.02 {
                    return along(&[(HIPS, 0.0), (WAIST, at[WAIST].y), (CHEST, at[CHEST].y), (NECK, at[NECK].y)], p.y, 0.075 * small);
                }
                // Cloth below the hips goes partly with the legs and partly its own way.
                let deep = ((at[HIPS].y - p.y) / at[HIPS].y).clamp(0.0, 1.0);
                let legs = smooth(deep * 4.0) * 0.52;
                let right = smooth(p.x / (0.22 * small) + 0.5);
                let own = smooth(deep * 4.0) * 0.48;
                let low = smooth((at[HEM2].y - p.y) / 0.22 + 0.5);
                // Four at most: the nearer leg, the two of the hem, and the hips for what is left.
                let (s, near) = if right > 0.5 { (1, right) } else { (0, 1.0 - right) };
                let leg = legs * smooth((near - 0.5) * 2.0);
                let j = LEG[s] + usize::from(p.y < at[LEG[s] + 1].y);
                [(j, leg), (HEM, own * (1.0 - low)), (HEM2, own * low), (HIPS, (1.0 - leg - own).max(0.0))]
            }
            Body::Beast | Body::Stag => {
                let k = if f.body == Body::Stag { 0.14 } else { 0.08 };
                if f.body == Body::Beast && p.z > 0.44 {
                    return along(&[(HIPS, 0.0), (TAIL, 0.47), (TAIL2, 0.62)], p.z, 0.04);
                }
                along(&[(HIPS, -9.0), (WAIST, -at[WAIST].z), (CHEST, -at[CHEST].z), (NECK, -at[NECK].z)], -p.z, k)
            }
            Body::Moth | Body::Wisp => {
                if p.y < at[HIPS].y {
                    along(&[(HIPS, -9.0), (TAIL, -at[TAIL].y), (TAIL2, -at[TAIL2].y)], -p.y, 0.09)
                } else {
                    along(&[(HIPS, 0.0), (CHEST, at[CHEST].y - 0.04), (NECK, at[NECK].y)], p.y, 0.05)
                }
            }
            Body::Crab => along(&[(HIPS, 0.0), (CHEST, 0.96)], p.y, 0.12),
            Body::Chest => {
                if p.x.abs() > 0.445 {
                    return all(ARM[usize::from(p.x > 0.0)]);
                }
                if p.x.abs() < 0.13 && p.z < -0.285 { along(&[(HIPS, -9.0), (TAIL, 0.29), (TAIL2, 0.44)], -p.z, 0.05) } else { all(HIPS) }
            }
        },
        H_PART => {
            let q = p - f.at[HEAD];
            match f.body {
                Body::Chest => all(HEAD),
                Body::Beast | Body::Stag => {
                    let k = if f.body == Body::Stag { 1.75 } else { 1.0 };
                    let jaw = smooth((-q.y / k - 0.006) / 0.02) * smooth((-q.z / k - 0.04) / 0.04);
                    [(JAW, jaw), (HEAD, 1.0 - jaw), (0, 0.0), (0, 0.0)]
                }
                _ => {
                    let q = q + v(0.0, 0.035, 0.012);
                    if q.y < -0.02 {
                        let k = smooth((-q.y - 0.02) / 0.07);
                        return [(NECK, k), (HEAD, 1.0 - k), (0, 0.0), (0, 0.0)];
                    }
                    let jaw = smooth((0.054 - q.y) / 0.026) * smooth((q.y + 0.02) / 0.02) * smooth((-q.z - 0.012) / 0.03) * smooth((0.062 - q.x.abs()) / 0.012);
                    [(JAW, jaw), (HEAD, 1.0 - jaw), (0, 0.0), (0, 0.0)]
                }
            }
        }
        LEFT | RIGHT => {
            let s = usize::from(part == RIGHT);
            let [a, b, c] = [at[ARM[s]], at[ARM[s] + 1], at[ARM[s] + 2]];
            let run = |x: f32, y: f32, z: f32| [(ARM[s], x), (ARM[s] + 1, y), (ARM[s] + 2, z)];
            if held {
                return all(ARM[s] + 2);
            }
            match f.body {
                Body::Moth | Body::Wisp if !f.hang => along(&run(-1.0, (b.x - a.x).abs(), (c.x - a.x).abs()), (p.x - a.x).abs(), 0.12),
                Body::Crab => along(&run(-1.0, a.z - b.z, a.z - c.z), a.z - p.z, 0.05),
                _ => along(&run(-1.0, a.y - b.y, a.y - c.y + 0.02), a.y - p.y, 0.055 * if f.body == Body::Stag { 2.0 } else { small }),
            }
        }
        _ => {
            let s = usize::from(part == LEG_R);
            let l = at[LEG[s]];
            match f.body {
                Body::Chest => all(LEG[s]),
                Body::Crab => {
                    let from = at[LEG[s]].x;
                    let z = (p.z - (l.z + 0.24)) / (1.0 + (p.x - from).abs() * 1.9);
                    all(LEG[s] + (((z + 0.24) / 0.17).round().clamp(0.0, 3.0) as usize))
                }
                _ => along(&[(LEG[s], -1.0), (LEG[s] + 1, l.y - at[LEG[s] + 1].y), (LEG[s] + 2, l.y - at[LEG[s] + 2].y)], l.y - p.y, 0.06 * if f.body == Body::Stag { 2.0 } else { small }),
            }
        }
    }
}

/// A rig with its skin on, shared by everyone who looks like that.
#[derive(Clone)]
pub struct Hide {
    lit: Option<Handle<Mesh>>,
    glow: Option<Handle<Mesh>>,
    rest: Handle<SkinnedMeshInverseBindposes>,
    frame: Frame,
    pub scale: f32,
    /// How high its back is, in metres before it is scaled: what it would lie on, turned over.
    pub back: f32,
    aabb: Aabb,
    /// The same skin cut at the joints, lit and glowing, for what comes apart: see [`Hide::cut`].
    pub parts: Option<[Option<Handle<Mesh>>; 2]>,
}

impl Hide {
    /// Makes the skin that comes apart too: every face of it goes with one joint alone.
    pub fn cut(mut self, rig: &Rig, meshes: &mut Assets<Mesh>) -> Self {
        let (whole, mut lit, mut glow) = bound(&self.frame, rig);
        for (skin, by) in [(&whole.lit, &mut lit), (&whole.glow, &mut glow)] {
            for face in skin.faces() {
                let mut sum = [0.0; JOINTS];
                for (j, k) in face.iter().flat_map(|i| by[*i as usize]) {
                    sum[j] += k;
                }
                let most = (0..JOINTS).max_by(|a, b| sum[*a].total_cmp(&sum[*b])).unwrap_or(HIPS);
                for i in face {
                    by[i as usize] = all(most);
                }
            }
        }
        self.parts = Some([whole.lit.skinned(&lit).map(|m| meshes.add(m)), whole.glow.skinned(&glow).map(|m| meshes.add(m))]);
        self
    }
}

/// All of a rig in one, and what each corner of it hangs on.
fn bound(frame: &Frame, rig: &Rig) -> (crate::sculpt::Shape, Vec<Weight>, Vec<Weight>) {
    let mut whole = crate::sculpt::Shape::default();
    let (mut lit, mut glow) = (Vec::new(), Vec::new());
    for (i, part) in rig.parts.iter().enumerate() {
        let s = part.shape.moved(Transform::from_translation(part.at));
        for (from, into) in [(&s.lit, &mut lit), (&s.glow, &mut glow)] {
            into.extend(from.places().map(|(p, held)| bind(frame, i, held, p)));
        }
        whole.join(&s, Transform::IDENTITY);
    }
    (whole, lit, glow)
}

/// Hangs a rig's skin on its bones.
pub fn hide(rig: &Rig, body: Body, meshes: &mut Assets<Mesh>, poses: &mut Assets<SkinnedMeshInverseBindposes>) -> Hide {
    let frame = frame(body, rig);
    let (whole, lit, glow) = bound(&frame, rig);
    let (mut low, mut high) = (Vec3::splat(0.0), Vec3::splat(0.0));
    for (p, _) in whole.lit.places() {
        (low, high) = (low.min(p), high.max(p));
    }
    let far = (high - low) * 0.35 + 0.4;
    // A few spines and horns do not hold it up.
    const SPINES: f32 = 0.08;
    let mut trunk: Vec<f32> = whole.lit.places().zip(&lit).filter(|(_, by)| by.iter().any(|(j, k)| *k > 0.5 && matches!(*j, HIPS | WAIST | CHEST))).map(|((p, _), _)| p.y).collect();
    trunk.sort_unstable_by(f32::total_cmp);
    let back = trunk.get(((1.0 - SPINES) * trunk.len() as f32) as usize).copied().unwrap_or(high.y);
    Hide {
        lit: whole.lit.skinned(&lit).map(|m| meshes.add(m)),
        glow: whole.glow.skinned(&glow).map(|m| meshes.add(m)),
        rest: poses.add(SkinnedMeshInverseBindposes::from(frame.at.map(|p| Mat4::from_translation(-p)).to_vec())),
        frame, scale: rig.scale, back, aabb: Aabb::from_min_max(low - far, high + far), parts: None,
    }
}

/// Where a body would like to be.
#[derive(Clone)]
pub struct Pose {
    /// Pitch, yaw and roll for each joint. Pitch forward is up and out for a limb, back for a spine.
    pub turn: [Vec3; JOINTS],
    /// The hips, from where they stand.
    pub shift: Vec3,
    /// The whole of it, tipped about its feet: backward, and to the side.
    pub tip: Vec2,
    /// How quickly it gets there, and how little it overshoots.
    pub fast: f32,
    pub firm: f32,
    /// Let the hips down until something touches the floor.
    pub plant: bool,
}

impl Default for Pose {
    fn default() -> Self {
        Self { turn: [Vec3::ZERO; JOINTS], shift: Vec3::ZERO, tip: Vec2::ZERO, fast: 13.0, firm: 0.72, plant: false }
    }
}

impl Pose {
    pub fn set(&mut self, j: usize, x: f32, y: f32, z: f32) {
        self.turn[j] = v(x, y, z);
    }
    pub fn add(&mut self, j: usize, x: f32, y: f32, z: f32) {
        self.turn[j] += v(x, y, z);
    }
    /// The same for both arms, mirrored: shoulder pitch, spread, elbow, wrist.
    pub fn arms(&mut self, x: f32, spread: f32, elbow: f32, wrist: f32) {
        for (s, m) in [(0, -1.0), (1, 1.0)] {
            self.arm(s, x, 0.0, m * spread, elbow, wrist);
        }
    }
    pub fn arm(&mut self, s: usize, x: f32, y: f32, z: f32, elbow: f32, wrist: f32) {
        self.set(ARM[s], x, y, z);
        self.set(ARM[s] + 1, elbow, 0.0, 0.0);
        self.set(ARM[s] + 2, wrist, 0.0, 0.0);
    }
    /// Hip, knee; the ankle keeps the foot level.
    pub fn leg(&mut self, s: usize, hip: f32, knee: f32, out: f32) {
        self.set(LEG[s], hip, 0.0, out);
        self.set(LEG[s] + 1, -knee, 0.0, 0.0);
        self.set(LEG[s] + 2, (knee - hip) * 0.75, 0.0, 0.0);
    }
    /// Toward another pose, all of it.
    pub fn blend(&mut self, to: &Pose, k: f32) {
        for j in 0..JOINTS {
            self.turn[j] = self.turn[j].lerp(to.turn[j], k);
        }
        self.shift = self.shift.lerp(to.shift, k);
        self.tip = self.tip.lerp(to.tip, k);
    }
}

/// Somebody standing in the world, moved by [`Puppet::drive`].
pub struct Puppet {
    pub root: Entity,
    joints: Vec<Entity>,
    pub skins: Vec<(Entity, bool)>,
    frame: Frame,
    pub scale: f32,
    /// As [`Hide::back`].
    pub back: f32,
    now: [Vec3; JOINTS],
    pace: [Vec3; JOINTS],
    shift: Vec3,
    tip: Vec2,
    tip_pace: Vec2,
    fresh: bool,
    /// How far the hips were moved the last time, the floor counted in.
    put: Vec3,
}

impl Puppet {
    /// Hangs a hide on joints of its own. Its [`Puppet::root`] is hidden until you place it and
    /// give it `Visibility::Inherited`, so that it is never seen for a moment where it is not.
    pub fn new(commands: &mut Commands, hide: &Hide, skin: &Handle<StandardMaterial>, art: &Art) -> Self {
        let root = commands.spawn((Transform::default(), Visibility::Hidden)).id();
        let f = hide.frame;
        let mut joints: Vec<Entity> = Vec::with_capacity(JOINTS);
        for j in 0..JOINTS {
            let up = parent(f.body, j);
            let from = if j == 0 { Vec3::ZERO } else { f.at[up] };
            let e = commands.spawn(Transform::from_translation(f.at[j] - from)).id();
            commands.entity(if j == 0 { root } else { joints[up] }).add_child(e);
            joints.push(e);
        }
        let mut skins = Vec::new();
        let bones = SkinnedMesh { inverse_bindposes: hide.rest.clone(), joints: joints.clone() };
        if let Some(m) = &hide.lit {
            let e = commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(skin.clone()), bones.clone(), hide.aabb)).id();
            commands.entity(root).add_child(e);
            skins.push((e, true));
        }
        if let Some(m) = &hide.glow {
            let e = commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(art.unlit.clone()), bones, hide.aabb, NotShadowCaster)).id();
            commands.entity(root).add_child(e);
            skins.push((e, false));
        }
        Self { root, joints, skins, scale: hide.scale, back: hide.back, ..Self::unseen(f) }
    }

    /// Only the numbers of one, with nothing in the world.
    fn unseen(frame: Frame) -> Self {
        Self { root: Entity::PLACEHOLDER, joints: Vec::new(), skins: Vec::new(), frame, scale: 1.0, back: 1.0, now: [Vec3::ZERO; JOINTS], pace: [Vec3::ZERO; JOINTS], shift: Vec3::ZERO, tip: Vec2::ZERO, tip_pace: Vec2::ZERO, fresh: true, put: Vec3::ZERO }
    }

    /// Takes up standing exactly as another stood, so that a change of coat is not a change of place.
    pub fn like(&mut self, other: &Puppet) {
        (self.now, self.pace, self.shift, self.tip, self.tip_pace, self.fresh, self.put) = (other.now, other.pace, other.shift, other.tip, other.tip_pace, other.fresh, other.put);
    }

    /// Knocks a joint: it swings, and comes back by itself.
    pub fn kick(&mut self, j: usize, by: Vec3) {
        self.pace[j] += by;
    }

    /// Where every joint is and how it is turned, as if the floor were not there.
    fn hangs(&self) -> ([Vec3; JOINTS], [Quat; JOINTS]) {
        let f = &self.frame;
        let mut spot = [Vec3::ZERO; JOINTS];
        let mut turn = [Quat::IDENTITY; JOINTS];
        for j in 0..JOINTS {
            let up = parent(f.body, j);
            if j == 0 {
                (spot[0], turn[0]) = (f.at[0], quat(self.now[0]));
            } else {
                spot[j] = spot[up] + turn[up] * (f.at[j] - f.at[up]);
                turn[j] = turn[up] * quat(self.now[j]);
            }
        }
        (spot, turn)
    }

    /// Where every joint was last put, in the space of the body.
    fn stands(&self) -> ([Vec3; JOINTS], [Quat; JOINTS]) {
        let (spot, turn) = self.hangs();
        (spot.map(|p| p + self.put), turn)
    }

    /// The lowest that anything it could stand on has come, against where it should be.
    fn sunk(&self) -> f32 {
        let f = &self.frame;
        let spot = self.hangs().0;
        let mut low = f32::MAX;
        for s in 0..2 {
            let ends: &[usize] = if f.body.four_legged() { &[LEG[s] + 2, ARM[s] + 2, LEG[s] + 1, ARM[s] + 1] } else { &[LEG[s] + 2, LEG[s] + 1] };
            for (n, j) in ends.iter().enumerate() {
                // Feet rest at their own height; a knee may come right down.
                let thick = if n + 1 < ends.len().div_ceil(2) + 1 && !(ends.len() == 2 && n == 1) { f.at[*j].y } else { 0.06 };
                low = low.min(spot[*j].y - thick);
            }
        }
        low.min(spot[HIPS].y - 0.14 * f.at[HIPS].y.max(0.6))
    }

    /// Goes on by `dt` seconds toward `want`; `put` is given each joint's place and turn.
    pub fn drive(&mut self, want: &Pose, dt: f32, mut put: impl FnMut(Entity, Vec3, Quat)) {
        let dt = dt.min(0.05);
        if self.fresh {
            self.fresh = false;
            (self.now, self.shift, self.tip) = (want.turn, want.shift, want.tip);
        }
        let n = if want.fast > 40.0 { 4 } else { 2 };
        let h = dt / n as f32;
        for _ in 0..n {
            for j in 0..JOINTS {
                // What is farther out comes later.
                let (k, firm) = match j {
                    HEM | HEM2 | TAIL | TAIL2 => (8.5 / want.fast.max(1.0), 0.34),
                    NECK | HEAD => (0.95, want.firm),
                    JAW => (1.4, 0.6),
                    7 | 10 => (0.86, want.firm * 0.95),
                    8 | 11 => (0.72, want.firm * 0.85),
                    _ => (1.0, want.firm),
                };
                let w = want.fast * k;
                let pull = (want.turn[j] - self.now[j]) * w * w - self.pace[j] * 2.0 * firm * w;
                self.pace[j] = (self.pace[j] + pull * h).clamp_length_max(60.0);
                self.now[j] += self.pace[j] * h;
            }
            let w = want.fast.min(26.0);
            let pull = (want.tip - self.tip) * w * w - self.tip_pace * 1.5 * w;
            self.tip_pace += pull * h;
            self.tip += self.tip_pace * h;
        }
        let k = 1.0 - (-want.fast * dt).exp();
        self.shift = self.shift.lerp(want.shift, k);
        let mut shift = self.shift;
        if want.plant {
            shift.y -= self.sunk();
        }
        self.put = shift;
        let f = &self.frame;
        for j in 0..JOINTS {
            let up = parent(f.body, j);
            let from = if j == 0 { -shift } else { f.at[up] };
            put(self.joints[j], f.at[j] - from, quat(self.now[j]));
        }
    }

    /// How the whole of it is tipped.
    pub fn lean(&self) -> Quat {
        Quat::from_rotation_x(self.tip.x) * Quat::from_rotation_z(self.tip.y)
    }
}

fn quat(t: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, t.y, t.x, t.z)
}

/// Legs going: `phase` in radians, how far they swing and how much the knee gives.
pub fn stride(p: &mut Pose, phase: f32, swing: f32, knee: f32, crouch: f32) {
    for (s, at) in [(0, phase), (1, phase + PI)] {
        let hip = at.sin() * swing + crouch * 0.55;
        // The knee gives as the leg comes through, and a little as it takes the weight.
        let give = at.cos().max(0.0).powf(0.8) * knee + (at - 0.9).sin().max(0.0).powi(3) * 0.16;
        p.leg(s, hip, crouch + give + 0.06, 0.0);
    }
    p.plant = true;
}

/// A run, by when each foot comes down: how far round, hip, knee.
const RUN: [(f32, f32, f32); 8] = [(0.0, 0.46, 0.22), (0.12, 0.16, 0.52), (0.30, -0.46, 0.16), (0.42, -0.50, 0.95), (0.58, 0.12, 1.80), (0.74, 0.88, 1.40), (0.88, 0.76, 0.62), (1.0, 0.46, 0.22)];

/// Legs at a run: driven up in front, folded behind, and both off the ground between one and the next.
/// Running flat out: `k` from 0 to 1 is how much of it is a run.
pub fn sprint(p: &mut Pose, phase: f32, k: f32) {
    for (s, at) in [(0, phase), (1, phase + PI)] {
        let t = ((at - PI / 2.0) / (2.0 * PI)).rem_euclid(1.0);
        let i = RUN.windows(2).position(|w| t < w[1].0).unwrap_or(RUN.len() - 2);
        let n = RUN.len() - 1;
        let (a, b) = (RUN[i], RUN[i + 1]);
        let (before, after) = (RUN[(i + n - 1) % n], RUN[(i + 2 - usize::from(i + 2 > n) * n) % RUN.len()]);
        let u = (t - a.0) / (b.0 - a.0);
        let curve = |w: f32, x: f32, y: f32, z: f32| 0.5 * (2.0 * x + (y - w) * u + (2.0 * w - 5.0 * x + 4.0 * y - z) * u * u + (3.0 * x - w - 3.0 * y + z) * u * u * u);
        let (hip, knee) = (curve(before.1, a.1, b.1, after.1), curve(before.2, a.2, b.2, after.2).max(0.05));
        let (h, n, f) = (p.turn[LEG[s]].x, -p.turn[LEG[s] + 1].x, p.turn[LEG[s] + 2].x);
        let (hip, knee) = (h + (hip - h) * k, n + (knee - n) * k);
        p.leg(s, hip, knee, 0.0);
        // The toe points as it leaves, and is pulled up again before it lands.
        let toe = if t > 0.22 && t < 0.62 { -0.55 * ((t - 0.22) / 0.40 * PI).sin() } else { 0.0 };
        p.turn[LEG[s] + 2].x = f + ((knee - hip) * 0.55 + toe - f) * k;
        if t > 0.31 && t < 0.50 {
            p.shift.y = ((t - 0.31) / 0.19 * PI).sin() * 0.085 * k;
        }
    }
}

/// Panics where some of its skin hangs on nothing. For the tests of games that sculpt their own.
pub fn check(rig: &Rig, body: Body) {
    let f = frame(body, rig);
    for (i, part) in rig.parts.iter().enumerate() {
        for (p, held) in part.shape.lit.places() {
            let w = bind(&f, i, held, p + part.at);
            let sum: f32 = w.iter().map(|(_, k)| k).sum();
            assert!((sum - 1.0).abs() < 1e-3, "{body:?} part {i} at {p}: {w:?}");
            assert!(w.iter().all(|(j, k)| *j < JOINTS && *k >= 0.0));
        }
    }
    for j in 1..JOINTS {
        assert!(parent(body, j) < j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::Limb;
    use std::f32::consts::TAU;

    #[test]
    fn walking_keeps_a_foot_on_the_floor() {
        // Where the joints of someone of ordinary build are.
        let at = [Vec3::ZERO, v(0.0, 1.56, 0.0), v(-0.2, 1.42, 0.0), v(0.2, 1.42, 0.0), v(-0.1, 0.88, 0.0), v(0.1, 0.88, 0.0)];
        let rig = Rig { parts: at.map(|at| Limb { at, ..Limb::default() }), scale: 1.0 };
        let (f, mut p) = (frame(Body::Man, &rig), Pose::default());
        for i in 0..40 {
            stride(&mut p, i as f32 / 40.0 * TAU, 0.5, 0.9, 0.2);
            let doll = Puppet { now: p.turn, ..Puppet::unseen(f) };
            let sunk = doll.sunk();
            assert!((-0.02..0.3).contains(&sunk), "{sunk} at {i}");
        }
    }
}
