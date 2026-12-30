//! What everything looks like, put together from simple shapes: each unit and building is a few
//! parts that move by themselves. All look along -Z. The parts that wear the player's color are
//! made white and tinted when they are drawn.

use crate::{data::{Kind, People}, models};
use bevy::image::Image;
use oz_arcade::{
    easel::{Surface, around},
    prelude::*,
};
use std::{f32::consts::TAU, sync::OnceLock};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

// Anvil: painted plate, bare iron, soot, and lamps.
const PLATE: Vec3 = v(0.44, 0.40, 0.33);
const OCHRE: Vec3 = v(0.50, 0.30, 0.11);
const IRON: Vec3 = v(0.17, 0.18, 0.20);
const SOOT: Vec3 = v(0.05, 0.05, 0.055);
const AMBER: Vec3 = v(1.0, 0.55, 0.15);
// Bloom: hide, shell, bone, and what glows in them.
const HIDE: Vec3 = v(0.36, 0.13, 0.26);
const SHELL: Vec3 = v(0.15, 0.07, 0.17);
const BONE: Vec3 = v(0.66, 0.54, 0.42);
const SAP: Vec3 = v(0.75, 1.0, 0.2);
const HEAT: Vec3 = v(1.0, 0.35, 0.75);
// Lattice: pale ceramic, black glass, light.
const PALE: Vec3 = v(0.66, 0.71, 0.78);
const GLASS: Vec3 = v(0.045, 0.055, 0.085);
const GOLD: Vec3 = v(0.62, 0.45, 0.18);
const RAY: Vec3 = v(0.3, 0.85, 1.0);
// The wild: stone and embers.
const STONE: Vec3 = v(0.20, 0.17, 0.16);
const EMBER: Vec3 = v(1.0, 0.38, 0.1);

/// A leg of two bones. Its foot stays where it was set down until it is lifted, whatever the body
/// above it does; the knee follows from that. All of it as it is when standing still.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limb {
    pub hip: Vec3,
    pub knee: Vec3,
    pub foot: Vec3,
    /// When in a step it is this one's turn, 0 to 1.
    pub phase: f32,
    /// How far ahead of its place it is set down, and how far behind it is lifted.
    pub step: f32,
    pub lift: f32,
    /// The part of a step it stands: less than half for those who run.
    pub stands: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bone {
    Thigh,
    Shin,
    Foot,
    /// All of a small leg in one piece.
    Whole,
}

impl Limb {
    /// The way made in one whole step, so that no foot slides.
    pub fn stride(&self) -> f32 {
        2.0 * self.step / self.stands
    }

    /// Hip, knee and foot in the middle of walking `way`, under a body that has moved by `body`.
    /// `tuck`: how far the leg is drawn in. Last: how high the foot is, 0 to 1.
    fn joints(&self, gait: f32, moving: f32, way: Vec3, body: &Transform, tuck: f32) -> (Vec3, Vec3, Vec3, f32) {
        let t = (gait + self.phase).rem_euclid(1.0);
        let (ahead, up) = if t < self.stands {
            (1.0 - 2.0 * t / self.stands, 0.0)
        } else {
            let k = (t - self.stands) / (1.0 - self.stands);
            (k * k * (3.0 - 2.0 * k) * 2.0 - 1.0, (k * TAU * 0.5).sin())
        };
        let up = up * moving;
        let hip = *body * self.hip;
        let mut foot = self.foot + way * (ahead * self.step * moving) + Vec3::Y * up * self.lift;
        foot = foot.lerp(hip + (self.foot - self.hip) * v(0.35, 0.3, 0.35), tuck);
        let (a, b) = ((self.knee - self.hip).length(), (self.foot - self.knee).length());
        let line = foot - hip;
        let far = line.length().clamp((a - b).abs() + 1e-3, (a + b) * 0.999);
        let along = line.normalize_or(Vec3::NEG_Y);
        let foot = hip + along * far;
        let rest = (self.foot - self.hip).normalize_or(Vec3::NEG_Y);
        let bend = (self.knee - self.hip).reject_from_normalized(rest);
        let bend = (body.rotation * bend).reject_from_normalized(along).normalize_or(Vec3::NEG_Z);
        let near = ((a * a + far * far - b * b) / (2.0 * far)).clamp(-a, a);
        (hip, hip + along * near + bend * (a * a - near * near).max(0.0).sqrt(), foot, up)
    }

    /// Where one bone of it is.
    pub fn bone(&self, bone: Bone, gait: f32, moving: f32, way: Vec3, body: &Transform, tuck: f32) -> Transform {
        let (hip, knee, foot, up) = self.joints(gait, moving, way, body, tuck);
        // (The turn that brings a bone from where it was made to where it is now, bend and all.)
        let turned = |was: Vec3, now: Vec3| {
            let frame = |along: Vec3, side: Vec3| {
                let y = along.normalize_or(Vec3::Y);
                let x = side.reject_from_normalized(y).normalize_or(y.any_orthonormal_vector());
                Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
            };
            let (side_was, side_now) = ((self.knee - self.hip).cross(self.foot - self.hip), (knee - hip).cross(foot - hip));
            frame(now, side_now) * frame(was, side_was).inverse()
        };
        match bone {
            Bone::Thigh => Transform::from_translation(hip).with_rotation(turned(self.knee - self.hip, knee - hip)),
            Bone::Shin => Transform::from_translation(knee).with_rotation(turned(self.foot - self.knee, foot - knee)),
            // Flat on the ground, toes down in the air.
            Bone::Foot => Transform::from_translation(foot).with_rotation(Quat::from_rotation_x(-0.7 * up)),
            Bone::Whole => Transform::from_translation(hip).with_rotation(Quat::from_rotation_arc((self.foot - self.hip).normalize_or(Vec3::NEG_Y), (foot - hip).normalize_or(Vec3::NEG_Y))),
        }
    }
}

/// An arm, claw or jaw: drawn back before the blow, thrown forward with it. Turns are about the
/// axes, in radians, for the right side; the left one does the same the other way round.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Arm {
    /// 1 right, -1 left, 0 in the middle.
    pub side: f32,
    /// Left and right by turns.
    pub turns: bool,
    pub back: Vec3,
    pub blow: Vec3,
    /// How far it goes forward with the blow.
    pub thrust: f32,
    /// How far it swings while walking.
    pub swing: f32,
}

/// How a part moves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Motion {
    /// With the body.
    Still,
    Leg(Limb, Bone),
    Arm(Arm),
    /// Turns to what is shot at.
    Turret,
    /// The same, and jumps back this far with each shot. Second: 1 or -1 for guns that take turns.
    Gun(f32, f32),
    /// A head: looks at the target by this much of the way, and around when there is nothing.
    Look(f32),
    /// Round and round, radians in a second. 0: a wheel, with the way it goes.
    Spin(f32),
    /// A wing on the side with this sign, this quick.
    Flap(f32, f32),
    /// A piece of a tail: this far down it, and how far it swings.
    Tail(f32, f32),
    /// Floats up and down by this much.
    Float(f32),
    /// Swells and shrinks, by this much.
    Breathe(f32),
    /// Swells before each shot, and is empty after it.
    Swell(f32),
    /// A flame out of its back, long when it is quick.
    Jet,
    /// Comes down when it digs in.
    Brace(f32),
    /// A mill's sails, facing ahead: radians in a second.
    Mill(f32),
    /// Hangs from its joint and swings: a lantern, a bell, a chain.
    Hang(f32),
    /// Cloth that fills when it runs and flaps when it stands.
    Sail(f32),
    /// Fire: never the same height twice.
    Flame(f32),
}

type Draw = Box<dyn Fn(&mut Sculpt) + Send + Sync>;

pub struct Part {
    /// Where it is joined to the body.
    pub at: Vec3,
    pub motion: Motion,
    pub team: bool,
    pub shape: String,
    draw: Draw,
}

#[derive(Default)]
pub(crate) struct Rig(Vec<Part>);

impl Rig {
    pub(crate) fn part(&mut self, at: Vec3, motion: Motion, draw: impl Fn(&mut Sculpt) + Send + Sync + 'static) -> &mut Self {
        self.0.push(Part { at, motion, team: false, shape: String::new(), draw: Box::new(draw) });
        self
    }
    pub(crate) fn body(&mut self, draw: impl Fn(&mut Sculpt) + Send + Sync + 'static) -> &mut Self {
        self.part(Vec3::ZERO, Motion::Still, draw)
    }
    /// In the player's color.
    pub(crate) fn team(&mut self, at: Vec3, motion: Motion, draw: impl Fn(&mut Sculpt) + Send + Sync + 'static) -> &mut Self {
        self.part(at, motion, draw);
        self.0.last_mut().unwrap().team = true;
        self
    }
    /// Drawn where it is on the body, but turning about `joint`.
    pub(crate) fn hinge(&mut self, joint: Vec3, motion: Motion, draw: impl Fn(&mut Sculpt) + Send + Sync + 'static) -> &mut Self {
        self.part(joint, motion, move |s| {
            let was = s.at;
            s.at = was * Transform::from_translation(-joint);
            draw(s);
            s.at = was;
        })
    }
    /// The same thing on both sides, made for the right one.
    pub(crate) fn pair(&mut self, at: Vec3, motion: impl Fn(f32) -> Motion, draw: impl Fn(&mut Sculpt) + Send + Sync + Copy + 'static) -> &mut Self {
        for side in [1.0, -1.0f32] {
            self.part(at * v(side, 1.0, 1.0), motion(side), move |s| {
                let was = s.at;
                s.at = was * Transform::from_scale(v(side, 1.0, 1.0));
                draw(s);
                s.at = was;
            });
        }
        self
    }
    pub(crate) fn pair_team(&mut self, at: Vec3, motion: impl Fn(f32) -> Motion, draw: impl Fn(&mut Sculpt) + Send + Sync + Copy + 'static) -> &mut Self {
        self.pair(at, motion, draw);
        self.0.iter_mut().rev().take(2).for_each(|p| p.team = true);
        self
    }
    /// The two bones and the foot of one leg; each is drawn from its joint along to the next.
    pub(crate) fn limb(&mut self, l: Limb, thigh: impl Fn(&mut Sculpt, Vec3) + Send + Sync + 'static, shin: impl Fn(&mut Sculpt, Vec3) + Send + Sync + 'static) -> &mut Self {
        self.part(l.hip, Motion::Leg(l, Bone::Thigh), move |s| thigh(s, l.knee - l.hip));
        self.part(l.knee, Motion::Leg(l, Bone::Shin), move |s| shin(s, l.foot - l.knee))
    }
    /// A pair of legs, hips this wide and high.
    pub(crate) fn legs(&mut self, wide: f32, high: f32, thick: f32, paint: (Vec3, Vec3)) -> &mut Self {
        for side in [-1.0, 1.0f32] {
            let hip = v(wide * side, high, 0.0);
            let l = Limb { hip, knee: hip + v(wide * side * 0.12, -high * 0.45, -high * 0.24), foot: v(wide * side * 1.1, thick * 0.9, high * 0.06), phase: if side > 0.0 { 0.0 } else { 0.5 }, step: high * 0.36, lift: high * 0.26, stands: 0.44 };
            self.limb(
                l,
                move |s, to| { s.of(Surface::Grime).ball(Vec3::ZERO, Vec3::splat(thick * 1.25), paint.1).rod(Vec3::ZERO, to, thick * 1.1, thick * 0.8, paint.1).of(Surface::Panel).ball(to, Vec3::splat(thick * 1.15), paint.0); },
                move |s, to| { s.of(Surface::Grime).rod(Vec3::ZERO, to, thick * 0.8, thick * 0.65, paint.1).of(Surface::Panel).rod(to * 0.2, to * 0.75, thick * 1.05, thick * 0.8, paint.0); },
            );
            self.part(l.foot, Motion::Leg(l, Bone::Foot), move |s| { s.of(Surface::Panel).block(v(0.0, -thick * 0.45, -thick * 0.8), v(thick * 2.4, thick * 0.9, thick * 4.2), paint.0); });
        }
        self
    }
    /// Many thin legs that take turns, `n` on each side.
    pub(crate) fn crawl(&mut self, n: usize, wide: f32, high: f32, long: f32, thick: f32, paint: Vec3) -> &mut Self {
        for side in [-1.0, 1.0f32] {
            for i in 0..n {
                let k = if n > 1 { i as f32 / (n - 1) as f32 * 2.0 - 1.0 } else { 0.0 };
                let hip = v(side * wide * 0.5, high, k * long * 0.5);
                let l = Limb {
                    hip,
                    knee: v(side * wide * 1.15, high * 1.55, k * long * 0.75),
                    foot: v(side * wide * 1.55, 0.0, k * long),
                    phase: ((i + (side > 0.0) as usize) % 2) as f32 * 0.5 + i as f32 * 0.06,
                    step: long * 0.26,
                    lift: high * 0.6,
                    stands: 0.55,
                };
                if thick >= SMALL_LEG {
                    self.limb(l, move |s, to| { s.plain().rod(Vec3::ZERO, to, thick, thick * 0.8, paint).ball(to, Vec3::splat(thick * 0.85), paint); }, move |s, to| { s.plain().rod(Vec3::ZERO, to, thick * 0.8, thick * 0.25, paint); });
                } else {
                    self.part(hip, Motion::Leg(l, Bone::Whole), move |s| { s.plain().rod(Vec3::ZERO, l.knee - hip, thick, thick * 0.8, paint).rod(l.knee - hip, l.foot - hip, thick * 0.8, thick * 0.25, paint); });
                }
            }
        }
        self
    }
    /// Four legs of an animal, two in front and two behind, that trot: hocks bent back, knees forward.
    pub(crate) fn quad(&mut self, wide: f32, long: f32, high: f32, thick: f32, step: f32, paint: (Vec3, Vec3)) -> &mut Self {
        for (front, side, phase) in [(true, 1.0, 0.0), (true, -1.0, 0.5), (false, 1.0, 0.58), (false, -1.0, 0.08f32)] {
            let z = if front { -long } else { long };
            let hip = v(wide * side, high, z);
            let bend = if front { -0.12 } else { 0.24 };
            let l = Limb { hip, knee: hip + v(0.0, -high * 0.46, high * bend), foot: v(wide * side * 1.05, thick * 0.4, z), phase, step, lift: high * 0.32, stands: 0.42 };
            self.limb(
                l,
                move |s, to| { s.plain().ball(Vec3::ZERO, v(thick * 1.7, thick * 2.0, thick * 2.0), paint.0).rod(Vec3::ZERO, to, thick * 1.35, thick * 0.8, paint.0); },
                move |s, to| { s.plain().ball(Vec3::ZERO, Vec3::splat(thick * 0.85), paint.0).rod(Vec3::ZERO, to, thick * 0.72, thick * 0.5, paint.1).rod(to * 0.86, to, thick * 0.6, thick * 0.95, paint.1); },
            );
        }
        self
    }
    /// Four legs like those of a table, set out at these angles.
    pub(crate) fn stilts(&mut self, m: Stilts) -> &mut Self {
        for (i, a) in [m.angle, -m.angle, TAU * 0.5 - m.angle, m.angle - TAU * 0.5].into_iter().enumerate() {
            let w = v(a.sin(), 0.0, -a.cos());
            let hip = w * m.hip.0 + Vec3::Y * m.hip.1;
            let l = Limb { hip, knee: w * m.knee.0 + Vec3::Y * m.knee.1, foot: w * m.foot, phase: [0.0, 0.5, 0.5, 0.0][i] + (i / 2) as f32 * 0.08, step: m.step, lift: m.step * 0.8, stands: 0.56 };
            self.limb(l, move |s, to| { s.of(Surface::Tiles).rod(Vec3::ZERO, to, m.thick, m.thick * 0.8, m.paint.0).ball(to, Vec3::splat(m.thick * 0.95), m.paint.1); }, move |s, to| { s.of(Surface::Tiles).rod(Vec3::ZERO, to, m.thick * 0.8, m.thick * m.tip, m.paint.1); });
        }
        self
    }
}

/// Legs thinner than this are one piece: nobody sees the knee of a skitter.
const SMALL_LEG: f32 = 0.045;

#[derive(Clone, Copy)]
pub(crate) struct Stilts {
    pub(crate) angle: f32,
    /// How far out, and how high.
    pub(crate) hip: (f32, f32),
    pub(crate) knee: (f32, f32),
    pub(crate) foot: f32,
    pub(crate) thick: f32,
    /// How thick the end is, in parts of that.
    pub(crate) tip: f32,
    pub(crate) step: f32,
    pub(crate) paint: (Vec3, Vec3),
}

/// Two claws or arms that strike together.
pub(crate) fn both(back: Vec3, blow: Vec3, thrust: f32) -> impl Fn(f32) -> Motion {
    move |side| Motion::Arm(Arm { side, turns: false, back, blow, thrust, swing: 0.0 })
}
/// Two arms that strike by turns and swing while walking.
pub(crate) fn by_turns(back: Vec3, blow: Vec3, thrust: f32, swing: f32) -> impl Fn(f32) -> Motion {
    move |side| Motion::Arm(Arm { side, turns: true, back, blow, thrust, swing })
}

/// The way it makes with one whole step; nothing for those without legs.
pub fn stride(kind: Kind) -> Option<f32> {
    leg(kind).map(|l| l.stride())
}
pub fn leg(kind: Kind) -> Option<Limb> {
    parts(kind).iter().find_map(|p| if let Motion::Leg(l, _) = p.motion { Some(l) } else { None })
}

/// The legs a building of this size gets up on. (Their shapes: [`shapes`].)
pub fn struts(size: u8) -> &'static [Part] {
    static ALL: OnceLock<[Vec<Part>; 2]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        [3u8, 5].map(|size| {
            let half = size as f32 * 0.5;
            let mut r = Rig::default();
            r.stilts(Stilts { angle: TAU / 8.0, hip: (half * 0.75, 0.1), knee: (half * 1.3, 0.55), foot: half * 1.45, thick: 0.1 + half * 0.05, tip: 1.2, step: 0.4, paint: (IRON, OCHRE) });
            for (i, p) in r.0.iter_mut().enumerate() {
                p.shape = format!("strut{size}_{i}");
            }
            r.0
        })
    });
    &all[(size >= 5) as usize]
}

/// The parts of a kind, made once.
pub fn parts(kind: Kind) -> &'static [Part] {
    static ALL: OnceLock<Vec<Vec<Part>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        Kind::ALL
            .iter()
            .map(|k| {
                let mut r = Rig::default();
                match k.def().people {
                    People::Anvil => anvil(&mut r, *k),
                    People::Bloom => bloom(&mut r, *k),
                    People::Lattice => lattice(&mut r, *k),
                    People::Wild => wild(&mut r, *k),
                    People::Toll => crate::toll::build(&mut r, *k),
                    People::Gale => crate::gale::build(&mut r, *k),
                }
                for (i, p) in r.0.iter_mut().enumerate() {
                    p.shape = format!("{}{i}", k.id());
                }
                r.0
            })
            .collect()
    });
    &all[kind as usize]
}

/// Hands every shape to the easel.
pub fn shapes(easel: &mut Easel) {
    for k in Kind::ALL {
        for p in parts(*k) {
            let mut s = Sculpt::coarse();
            (p.draw)(&mut s);
            easel.shape(p.shape.clone(), s);
        }
    }
    for p in [3, 5].into_iter().flat_map(struts) {
        let mut s = Sculpt::coarse();
        (p.draw)(&mut s);
        easel.shape(p.shape.clone(), s);
    }
    easel.shape("shard", {
        let mut s = Sculpt::coarse();
        s.of(Surface::Grime).block(Vec3::ZERO, v(0.3, 0.1, 0.2), IRON).block(v(0.1, 0.06, 0.0), v(0.1, 0.16, 0.1), PLATE);
        s
    });
}

/// A small picture of one, in this color.
pub fn portrait(kind: Kind, size: usize, color: Vec3) -> Image {
    let mut s = Sculpt::coarse();
    for p in parts(kind) {
        if p.team {
            let mut t = Sculpt::coarse();
            (p.draw)(&mut t);
            for (mesh, glow) in t.pieces() {
                s.at = Transform::from_translation(p.at);
                if glow {
                    s.glow(1.0);
                } else {
                    s.plain();
                }
                s.add(mesh, Transform::IDENTITY, color);
            }
        } else {
            s.at = Transform::from_translation(p.at);
            (p.draw)(&mut s);
        }
    }
    s.portrait(size, 2.5)
}

// ---- Anvil -----------------------------------------------------------------------------------

/// A box with bevels, bolted and painted.
pub(crate) fn hull(s: &mut Sculpt, at: Vec3, size: Vec3, paint: Vec3) {
    s.of(Surface::Panel).block(at, size * v(1.0, 0.72, 1.0), paint).block(at, size * v(0.82, 1.0, 0.86), paint);
}
pub(crate) fn lamp(s: &mut Sculpt, at: Vec3, r: f32) {
    s.glow(3.0).ball(at, Vec3::splat(r), AMBER).plain();
}

fn anvil(r: &mut Rig, k: Kind) {
    use Motion::*;
    match k {
        Kind::Rivet => {
            r.legs(0.2, 0.42, 0.07, (OCHRE, IRON)).body(|s| {
                hull(s, v(0.0, 0.62, 0.0), v(0.56, 0.44, 0.5), OCHRE);
                s.of(Surface::Grime).block(v(0.0, 0.66, 0.3), v(0.4, 0.36, 0.2), IRON).rod(v(0.14, 0.8, 0.32), v(0.14, 1.02, 0.36), 0.05, 0.04, SOOT);
                lamp(s, v(0.0, 0.72, -0.27), 0.07);
            });
            r.part(v(0.34, 0.58, -0.05), Arm(models::Arm { side: 0.0, turns: false, back: v(0.35, 0.0, 0.0), blow: v(-0.3, 0.0, 0.0), thrust: 0.12, swing: 0.25 }), |s| {
                s.of(Surface::Grime).rod(Vec3::ZERO, v(0.02, -0.12, -0.42), 0.06, 0.045, IRON).glow(2.5).ball(v(0.02, -0.13, -0.46), Vec3::splat(0.045), v(0.5, 0.8, 1.0));
            });
            r.team(Vec3::ZERO, Still, |s| {
                s.block(v(0.0, 0.86, -0.02), v(0.34, 0.05, 0.3), Vec3::ONE).block(v(-0.29, 0.64, 0.0), v(0.04, 0.2, 0.3), Vec3::ONE);
            });
        }
        Kind::Pike => {
            r.legs(0.16, 0.56, 0.07, (PLATE, IRON)).body(|s| {
                hull(s, v(0.0, 0.82, 0.02), v(0.5, 0.46, 0.4), PLATE);
                s.of(Surface::Grime).block(v(0.0, 0.86, 0.27), v(0.32, 0.34, 0.14), IRON);
            });
            r.hinge(v(0.0, 1.0, -0.02), Look(0.8), |s| {
                s.of(Surface::Grime).ball(v(0.0, 1.08, -0.04), v(0.15, 0.14, 0.17), IRON).glow(2.2).block(v(0.0, 1.09, -0.2), v(0.18, 0.04, 0.03), AMBER);
            });
            r.part(v(0.24, 0.84, -0.06), Gun(0.2, 0.0), |s| {
                s.of(Surface::Grime).block(v(0.03, -0.02, -0.16), v(0.12, 0.16, 0.5), IRON).rod(v(0.03, 0.0, -0.4), v(0.03, 0.0, -0.86), 0.04, 0.035, SOOT);
            });
            r.team(Vec3::ZERO, Still, |s| {
                s.both(|s| { s.block(v(0.3, 0.98, 0.0), v(0.2, 0.13, 0.32), Vec3::ONE); }).block(v(0.0, 0.76, -0.2), v(0.2, 0.12, 0.03), Vec3::ONE);
            });
        }
        Kind::Bulwark => {
            r.legs(0.3, 0.6, 0.12, (PLATE, IRON)).body(|s| {
                hull(s, v(0.0, 0.92, 0.05), v(0.86, 0.62, 0.62), PLATE);
                s.of(Surface::Grime).rod(v(-0.2, 0.95, 0.35), v(-0.2, 1.35, 0.42), 0.13, 0.13, OCHRE).rod(v(0.2, 0.95, 0.35), v(0.2, 1.35, 0.42), 0.13, 0.13, OCHRE);
                lamp(s, v(0.0, 1.16, -0.26), 0.08);
            });
            r.part(v(0.0, 0.8, -0.3), Gun(0.05, 0.0), |s| {
                s.of(Surface::Grime).rod(v(0.36, 0.0, 0.1), v(0.36, 0.0, -0.5), 0.1, 0.13, SOOT).glow(2.6).ball(v(0.36, 0.0, -0.52), v(0.07, 0.07, 0.05), v(1.0, 0.4, 0.08));
                s.of(Surface::Corroded).block(v(-0.16, -0.02, -0.28), v(0.8, 0.92, 0.09), PLATE).block(v(-0.16, 0.12, -0.34), v(0.5, 0.1, 0.06), SOOT);
            });
            r.team(v(0.0, 0.8, -0.3), Gun(0.05, 0.0), |s| {
                s.block(v(-0.16, -0.26, -0.335), v(0.72, 0.2, 0.05), Vec3::ONE).block(v(-0.16, 0.36, -0.335), v(0.72, 0.08, 0.05), Vec3::ONE);
            });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.block(v(0.46, 1.16, 0.05), v(0.24, 0.14, 0.44), Vec3::ONE); }); });
        }
        Kind::Longbore => {
            r.legs(0.24, 0.72, 0.08, (OCHRE, IRON)).body(|s| {
                hull(s, v(0.0, 0.94, 0.1), v(0.58, 0.4, 0.62), OCHRE);
                s.of(Surface::Grime).block(v(0.0, 0.94, 0.5), v(0.42, 0.42, 0.24), IRON).rod(v(-0.2, 1.1, 0.4), v(-0.28, 1.6, 0.5), 0.02, 0.01, SOOT);
            });
            r.part(v(0.0, 1.24, 0.1), Gun(0.42, 0.0), |s| {
                s.of(Surface::Panel).block(v(0.0, 0.0, 0.1), v(0.3, 0.22, 0.52), PLATE).of(Surface::Grime);
                s.both(|s| { s.block(v(0.055, 0.0, -0.75), v(0.045, 0.1, 1.5), IRON); });
                s.glow(2.4).block(v(0.0, 0.0, -0.5), v(0.03, 0.03, 0.9), v(0.4, 0.75, 1.0)).ball(v(0.0, 0.16, -0.08), Vec3::splat(0.05), AMBER);
            });
            r.team(v(0.0, 1.24, 0.1), Gun(0.42, 0.0), |s| { s.block(v(0.0, 0.13, 0.14), v(0.22, 0.05, 0.4), Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.block(v(0.3, 0.98, 0.1), v(0.05, 0.2, 0.44), Vec3::ONE); }); });
        }
        Kind::Wasp => {
            r.part(v(0.0, 0.3, -0.42), Spin(0.0), |s| { wheel(s, 0.3, 0.2); });
            r.part(v(0.0, 0.3, 0.42), Spin(0.0), |s| { wheel(s, 0.3, 0.26); });
            r.body(|s| {
                hull(s, v(0.0, 0.55, 0.05), v(0.4, 0.28, 1.0), PLATE);
                s.of(Surface::Grime).block(v(0.0, 0.42, 0.1), v(0.5, 0.18, 0.5), IRON).rod(v(0.16, 0.5, 0.4), v(0.18, 0.56, 0.74), 0.06, 0.07, SOOT).rod(v(-0.16, 0.5, 0.4), v(-0.18, 0.56, 0.74), 0.06, 0.07, SOOT);
                lamp(s, v(0.0, 0.58, -0.46), 0.08);
            });
            r.part(v(0.0, 0.76, 0.05), Turret, |s| {
                s.of(Surface::Grime).ball(Vec3::ZERO, v(0.15, 0.12, 0.18), IRON).rod(v(0.0, 0.03, 0.0), v(0.0, 0.05, -0.5), 0.05, 0.02, IRON).glow(2.6).ball(v(0.0, 0.05, -0.54), Vec3::splat(0.06), v(0.5, 0.8, 1.0));
            });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.2, 0.62, -0.4), v(0.36, 0.5, 0.0), v(0.3, 0.72, 0.56), v(0.18, 0.72, 0.5)], Vec3::ONE); }); });
        }
        Kind::Fieldhand => {
            r.legs(0.18, 0.6, 0.07, (PLATE, IRON)).body(|s| {
                hull(s, v(0.0, 0.86, 0.04), v(0.46, 0.44, 0.42), v(0.6, 0.6, 0.58));
                s.of(Surface::Grime).rod(v(0.0, 0.9, 0.3), v(0.0, 1.3, 0.36), 0.16, 0.16, IRON);
                s.glow(2.4).ball(v(0.0, 1.32, 0.36), v(0.13, 0.08, 0.13), v(0.35, 1.0, 0.5)).block(v(0.0, 0.94, -0.19), v(0.2, 0.05, 0.03), v(0.35, 1.0, 0.5));
            });
            r.part(v(0.0, 0.95, 0.0), Turret, |s| {
                s.of(Surface::Grime).both(|s| { s.rod(v(0.26, 0.0, 0.0), v(0.36, 0.18, -0.3), 0.045, 0.04, IRON).rod(v(0.36, 0.18, -0.3), v(0.24, -0.04, -0.62), 0.04, 0.03, IRON); });
                s.glow(2.0).both(|s| { s.ball(v(0.24, -0.04, -0.64), Vec3::splat(0.045), v(0.35, 1.0, 0.5)); });
            });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.block(v(0.26, 1.02, 0.04), v(0.14, 0.1, 0.3), Vec3::ONE); }).block(v(0.0, 0.76, -0.2), v(0.3, 0.06, 0.03), Vec3::ONE); });
        }
        Kind::Burr => {
            r.crawl(2, 0.32, 0.26, 0.5, 0.05, IRON).part(v(0.0, 0.34, 0.0), Brace(0.3), |s| {
                s.of(Surface::Grime).ball(Vec3::ZERO, v(0.32, 0.22, 0.32), IRON);
                for (_, a) in around(7) {
                    s.rod(a * 0.26 + v(0.0, 0.06, 0.0), a * 0.46 + v(0.0, 0.14, 0.0), 0.05, 0.005, PLATE);
                }
                s.glow(2.6).ball(v(0.0, 0.2, 0.0), Vec3::splat(0.08), v(1.0, 0.2, 0.1));
            });
            r.team(v(0.0, 0.34, 0.0), Brace(0.3), |s| { s.ring(v(0.0, 0.12, 0.0), Vec3::Y, 0.24, 0.035, Vec3::ONE); });
        }
        Kind::Howitzer => {
            r.body(|s| {
                s.both(|s| {
                    s.of(Surface::Tread).block(v(0.6, 0.26, 0.0), v(0.36, 0.42, 1.7), SOOT).of(Surface::Panel).block(v(0.6, 0.5, 0.0), v(0.44, 0.1, 1.5), PLATE);
                    s.of(Surface::Grime);
                    for i in 0..4 {
                        s.rod(v(0.76, 0.2, -0.6 + i as f32 * 0.4), v(0.82, 0.2, -0.6 + i as f32 * 0.4), 0.15, 0.15, IRON);
                    }
                });
                hull(s, v(0.0, 0.5, 0.05), v(0.9, 0.42, 1.5), PLATE);
                lamp(s, v(0.25, 0.55, -0.74), 0.06);
                lamp(s, v(-0.25, 0.55, -0.74), 0.06);
            });
            r.part(v(0.0, 0.0, 0.0), Brace(-0.35), |s| {
                s.of(Surface::Corroded).both(|s| { s.block_at(Transform::from_xyz(0.95, 0.42, 0.62).with_rotation(Quat::from_rotation_z(0.5)), v(0.1, 0.8, 0.26), OCHRE).block_at(Transform::from_xyz(0.95, 0.42, -0.62).with_rotation(Quat::from_rotation_z(0.5)), v(0.1, 0.8, 0.26), OCHRE); });
            });
            r.part(v(0.0, 0.84, 0.12), Gun(0.6, 0.0), |s| {
                hull(s, v(0.0, 0.05, 0.05), v(0.66, 0.38, 0.72), PLATE);
                s.of(Surface::Grime).rod(v(0.0, 0.08, -0.3), v(0.0, 0.14, -1.45), 0.13, 0.1, IRON).rod(v(0.0, 0.14, -1.4), v(0.0, 0.145, -1.62), 0.15, 0.15, SOOT).block(v(0.0, 0.06, 0.5), v(0.4, 0.3, 0.24), IRON);
            });
            r.team(v(0.0, 0.84, 0.12), Gun(0.6, 0.0), |s| { s.both(|s| { s.block(v(0.345, 0.05, 0.05), v(0.04, 0.2, 0.56), Vec3::ONE); }).block(v(0.0, 0.25, 0.1), v(0.3, 0.03, 0.4), Vec3::ONE); });
        }
        Kind::Skyhook => {
            r.body(|s| {
                hull(s, v(0.0, 0.1, 0.0), v(0.9, 0.6, 1.7), OCHRE);
                s.of(Surface::Grime).block(v(0.0, -0.22, 0.1), v(0.7, 0.12, 1.2), SOOT).block(v(0.0, 0.3, 0.98), v(0.2, 0.5, 0.36), IRON);
                s.glow(1.6).block(v(0.0, 0.2, -0.86), v(0.5, 0.16, 0.04), v(0.6, 0.8, 1.0));
                s.both(|s| { s.of(Surface::Grime).rod(v(0.4, 0.2, 0.0), v(1.0, 0.3, 0.0), 0.09, 0.09, IRON).ring(v(1.12, 0.3, 0.0), Vec3::Y, 0.5, 0.07, PLATE); });
                lamp(s, v(0.0, -0.24, -0.6), 0.07);
            });
            r.part(v(1.12, 0.3, 0.0), Spin(26.0), rotor).part(v(-1.12, 0.3, 0.0), Spin(-26.0), rotor);
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.block(v(0.46, 0.12, 0.1), v(0.03, 0.22, 0.9), Vec3::ONE); }).block(v(0.0, 0.42, 0.1), v(0.3, 0.03, 1.0), Vec3::ONE); });
        }
        Kind::Kestrel => {
            r.body(|s| {
                s.of(Surface::Panel).rod(v(0.0, 0.0, 0.5), v(0.0, -0.04, -0.95), 0.3, 0.1, PLATE);
                s.of(Surface::Grime).rod(v(0.0, 0.06, 0.4), v(0.0, 0.16, 1.4), 0.14, 0.05, IRON).both(|s| { s.of(Surface::Panel).plate(&[v(0.2, 0.0, -0.3), v(1.0, -0.12, 0.1), v(1.0, -0.12, 0.34), v(0.2, 0.0, 0.34)], PLATE).of(Surface::Grime).rod(v(0.62, -0.16, 0.2), v(0.62, -0.16, -0.66), 0.07, 0.05, SOOT); });
                s.glow(1.4).ball(v(0.0, 0.12, -0.55), v(0.16, 0.13, 0.3), v(0.9, 0.7, 0.35));
            });
            r.part(v(0.0, 0.4, 0.0), Spin(30.0), |s| { s.of(Surface::Grime).rod(v(0.0, -0.2, 0.0), v(0.0, 0.03, 0.0), 0.05, 0.05, IRON); for a in 0..2 { s.block_at(Transform::from_rotation(Quat::from_rotation_y(a as f32 * TAU / 4.0)), v(2.3, 0.02, 0.1), SOOT); } });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.7, -0.06, -0.12), v(1.02, -0.1, 0.08), v(1.02, -0.1, 0.36), v(0.7, -0.05, 0.36)], Vec3::ONE); }).block(v(0.0, 0.3, 1.3), v(0.04, 0.4, 0.26), Vec3::ONE); });
        }
        Kind::Lance => {
            r.body(|s| {
                s.of(Surface::Panel).rod(v(0.0, 0.0, 0.7), v(0.0, 0.0, -1.2), 0.24, 0.05, PLATE).both(|s| {
                    s.plate(&[v(0.18, 0.0, -0.5), v(1.05, 0.0, 0.7), v(0.95, 0.0, 0.9), v(0.18, 0.0, 0.7)], OCHRE);
                    s.of(Surface::Grime).rod(v(0.3, 0.0, 0.3), v(0.3, 0.0, 0.98), 0.13, 0.11, IRON).rod(v(0.6, -0.08, 0.5), v(0.6, -0.08, -0.1), 0.05, 0.02, v(0.6, 0.6, 0.6));
                    s.glow(2.4).ball(v(0.3, 0.0, 0.99), v(0.09, 0.09, 0.06), v(0.4, 0.7, 1.0)).of(Surface::Panel);
                });
                s.glow(1.2).ball(v(0.0, 0.15, -0.3), v(0.11, 0.1, 0.3), v(0.9, 0.7, 0.35));
            });
            r.pair(v(0.3, 0.0, 1.0), |_| Jet, |s| { s.glow(2.6).rod(Vec3::ZERO, v(0.0, 0.0, 0.8), 0.085, 0.01, v(0.35, 0.6, 1.0)); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.2, 0.1, 0.5), v(0.42, 0.6, 0.95), v(0.42, 0.6, 1.1), v(0.2, 0.1, 0.9)], Vec3::ONE).plate(&[v(0.75, 0.02, 0.42), v(1.06, 0.02, 0.72), v(0.96, 0.02, 0.92), v(0.75, 0.02, 0.84)], Vec3::ONE); }); });
        }
        Kind::Titan => {
            r.legs(0.52, 1.35, 0.2, (PLATE, IRON)).body(|s| {
                hull(s, v(0.0, 1.95, 0.1), v(1.5, 1.05, 1.0), PLATE);
                s.of(Surface::Grime).block(v(0.0, 1.42, 0.05), v(0.9, 0.34, 0.66), IRON).block(v(0.0, 2.0, 0.72), v(0.9, 0.8, 0.4), IRON).both(|s| { s.rod(v(0.3, 2.3, 0.8), v(0.34, 2.9, 0.95), 0.1, 0.12, SOOT).glow(1.6).ball(v(0.34, 2.9, 0.95), v(0.08, 0.05, 0.08), EMBER).of(Surface::Grime); });
                s.of(Surface::Panel).both(|s| { s.block(v(0.62, 2.72, 0.12), v(0.4, 0.3, 0.62), OCHRE); });
            });
            r.hinge(v(0.0, 2.4, -0.1), Look(0.7), |s| { s.of(Surface::Panel).ball(v(0.0, 2.45, -0.26), v(0.32, 0.26, 0.36), OCHRE).glow(2.8).block(v(0.0, 2.48, -0.6), v(0.34, 0.07, 0.06), AMBER); });
            // (It turns at the hip, not at the shoulder: the arms go with where it looks.)
            r.pair(v(0.0, 1.95, -0.05), |side| Gun(0.42, side), |s| {
                s.of(Surface::Grime);
                {
                    s.ball(v(1.02, 0.1, 0.0), Vec3::splat(0.3), IRON).rod(v(1.05, 0.0, 0.1), v(1.05, -0.22, -0.5), 0.17, 0.2, PLATE).block(v(1.05, -0.24, -0.7), v(0.4, 0.44, 0.8), IRON);
                    s.rod(v(0.95, -0.22, -1.0), v(0.95, -0.22, -1.75), 0.08, 0.07, SOOT).rod(v(1.15, -0.22, -1.0), v(1.15, -0.22, -1.75), 0.08, 0.07, SOOT);
                }
            });
            r.pair_team(v(0.0, 1.95, -0.05), |side| Gun(0.42, side), |s| { s.block(v(1.05, 0.36, 0.0), v(0.56, 0.22, 0.66), Vec3::ONE).block(v(1.27, -0.24, -0.7), v(0.03, 0.26, 0.5), Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 1.86, -0.42), v(0.6, 0.26, 0.05), Vec3::ONE).block(v(0.0, 2.2, 0.93), v(0.6, 0.12, 0.03), Vec3::ONE); });
        }
        Kind::Kettle => {
            r.pair(v(0.46, 0.27, 0.2), |_| Spin(0.0), |s| wheel(s, 0.27, 0.14));
            r.body(|s| {
                s.of(Surface::Grime).block(v(0.0, 0.4, 0.06), v(0.74, 0.12, 1.0), IRON).both(|s| { s.rod(v(0.3, 0.38, -0.4), v(0.26, 0.08, -0.62), 0.05, 0.05, IRON); });
                // The boiler, its fire door, its chimney and its shelf of tin mugs.
                s.of(Surface::Panel).ball(v(0.0, 0.8, 0.12), v(0.4, 0.42, 0.44), OCHRE).of(Surface::Grime).ring(v(0.0, 0.8, 0.12), Vec3::Y, 0.4, 0.035, IRON).rod(v(0.0, 1.18, 0.12), v(0.0, 1.3, 0.12), 0.2, 0.17, IRON).rod(v(0.2, 0.95, 0.4), v(0.2, 1.75, 0.44), 0.07, 0.08, SOOT).ring(v(0.2, 1.72, 0.44), Vec3::Y, 0.09, 0.03, IRON);
                s.glow(2.2).block(v(0.0, 0.62, 0.55), v(0.26, 0.16, 0.03), EMBER);
                for i in 0..3 { s.of(Surface::Grime).rod(v(-0.46, 0.62, -0.1 + i as f32 * 0.17), v(-0.46, 0.74, -0.1 + i as f32 * 0.17), 0.05, 0.06, PLATE); }
                lamp(s, v(-0.2, 1.1, -0.26), 0.05);
            });
            r.part(v(0.0, 1.32, 0.12), Swell(0.25), |s| { s.of(Surface::Grime).rod(Vec3::ZERO, v(0.0, 0.06, 0.0), 0.2, 0.06, PLATE).ball(v(0.0, 0.09, 0.0), Vec3::splat(0.045), SOOT); });
            r.part(v(0.0, 0.82, -0.2), Gun(0.12, 0.0), |s| { s.of(Surface::Grime).rod(v(0.0, 0.0, 0.0), v(0.0, 0.14, -0.4), 0.1, 0.075, PLATE).rod(v(0.0, 0.14, -0.4), v(0.0, 0.14, -0.62), 0.07, 0.15, IRON).ring(v(0.0, 0.14, -0.62), Vec3::Z, 0.15, 0.02, SOOT).glow(1.2).ball(v(0.0, 0.14, -0.6), v(0.1, 0.1, 0.02), PALE); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.98, 0.12), Vec3::Y, 0.375, 0.05, Vec3::ONE).both(|s| { s.block(v(0.38, 0.41, 0.06), v(0.03, 0.09, 0.9), Vec3::ONE); }); });
        }
        Kind::Wrecker => {
            r.legs(0.44, 0.82, 0.16, (PLATE, IRON)).body(|s| {
                s.of(Surface::Grime).block(v(0.0, 0.92, 0.05), v(0.72, 0.24, 0.6), IRON);
                hull(s, v(0.0, 1.34, 0.12), v(1.05, 0.7, 0.86), PLATE);
                s.of(Surface::Grime).block(v(0.0, 1.3, 0.62), v(0.7, 0.56, 0.24), SOOT).both(|s| { s.rod(v(0.24, 1.6, 0.6), v(0.24, 1.98, 0.66), 0.06, 0.07, SOOT); });
                s.glow(2.6).block(v(0.12, 1.5, -0.33), v(0.4, 0.09, 0.03), AMBER);
                for i in 0..4 { s.of(Surface::Panel).block_at(Transform::from_xyz(-0.36 + i as f32 * 0.24, 1.14, -0.33).with_rotation(Quat::from_rotation_z(0.6)), v(0.08, 0.26, 0.03), if i % 2 == 0 { OCHRE } else { SOOT }); }
            });
            // The short crane on the shoulder, and what hangs from it.
            r.part(v(0.5, 1.6, 0.0), Arm(self::Arm { side: 1.0, turns: false, back: v(-0.35, -0.9, 0.0), blow: v(0.25, 1.5, 0.0), thrust: 0.12, swing: 0.05 }), |s| {
                s.of(Surface::Grime).ball(Vec3::ZERO, Vec3::splat(0.2), IRON);
                s.of(Surface::Panel).rod(Vec3::ZERO, v(0.06, 0.5, -0.62), 0.11, 0.08, OCHRE).of(Surface::Grime).rod(v(0.0, 0.0, 0.18), v(0.05, 0.46, -0.5), 0.035, 0.035, IRON).ball(v(0.06, 0.5, -0.64), Vec3::splat(0.09), IRON);
                for i in 0..5 { s.of(Surface::Grime).ring(v(0.06, 0.4 - i as f32 * 0.12, -0.7 - i as f32 * 0.055), if i % 2 == 0 { Vec3::X } else { Vec3::Z }, 0.05, 0.018, IRON); }
                // The ball. It smiles on one side and does not on the other.
                let c = v(0.06, -0.4, -1.04);
                s.of(Surface::Grime).ball(c, Vec3::splat(0.33), v(0.12, 0.12, 0.13));
                for (_, w) in around(6) { s.rod(c + w * 0.3, c + w * 0.44, 0.06, 0.004, IRON); }
                s.of(Surface::Panel).both(|s| { s.ball(c + v(0.0, 0.1, -0.3) + v(0.06, 0.0, 0.0), v(0.035, 0.05, 0.03), PLATE); });
                for i in 0..5 { let a = (i as f32 - 2.0) * 0.32; s.ball(c + v(a.sin() * 0.2, -0.02 - a.cos() * 0.13, -0.285), Vec3::splat(0.028), PLATE); }
            });
            r.part(v(-0.6, 1.5, 0.0), Arm(self::Arm { side: 0.0, turns: false, back: v(0.0, 0.3, 0.0), blow: v(0.0, -0.3, 0.0), thrust: 0.05, swing: 0.24 }), |s| { s.of(Surface::Grime).ball(Vec3::ZERO, Vec3::splat(0.17), IRON).rod(Vec3::ZERO, v(-0.12, -0.42, 0.04), 0.1, 0.09, IRON).of(Surface::Panel).block(v(-0.12, -0.56, -0.12), v(0.24, 0.3, 0.42), PLATE); });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 1.72, 0.14), v(0.7, 0.05, 0.5), Vec3::ONE).both(|s| { s.block(v(0.54, 1.3, 0.2), v(0.03, 0.3, 0.44), Vec3::ONE); }); });
        }
        Kind::Pennant => {
            r.legs(0.13, 0.52, 0.055, (OCHRE, IRON)).body(|s| {
                hull(s, v(0.0, 0.78, 0.0), v(0.42, 0.5, 0.3), PLATE);
                // A drum in front; the staff stands in a frame on the back.
                s.of(Surface::Panel).rod(v(0.0, 0.62, -0.2), v(0.0, 0.62, -0.44), 0.17, 0.17, OCHRE).of(Surface::Grime).ring(v(0.0, 0.62, -0.44), Vec3::Z, 0.17, 0.025, IRON).ring(v(0.0, 0.62, -0.2), Vec3::Z, 0.17, 0.025, IRON).plain().ball(v(0.0, 0.62, -0.44), v(0.15, 0.15, 0.02), PALE);
                s.of(Surface::Grime).block(v(0.0, 0.82, 0.24), v(0.3, 0.4, 0.14), IRON).rod(v(0.0, 0.7, 0.32), v(0.0, 2.45, 0.42), 0.032, 0.022, IRON).ball(v(0.0, 2.5, 0.42), Vec3::splat(0.055), OCHRE);
                s.glow(3.0).ball(v(0.0, 2.62, 0.42), Vec3::splat(0.05), AMBER);
            });
            r.hinge(v(0.0, 1.06, 0.0), Look(0.8), |s| { s.of(Surface::Panel).ball(v(0.0, 1.17, -0.02), v(0.14, 0.15, 0.16), OCHRE).glow(2.6).block(v(0.0, 1.17, -0.16), v(0.18, 0.045, 0.04), AMBER).of(Surface::Grime).rod(v(0.0, 1.3, 0.02), v(0.0, 1.44, 0.08), 0.05, 0.02, IRON); });
            r.pair(v(0.25, 0.92, -0.02), by_turns(v(0.6, 0.0, 0.0), v(-0.5, 0.2, 0.0), 0.05, 0.6), |s| { s.of(Surface::Grime).rod(Vec3::ZERO, v(0.05, -0.16, -0.16), 0.06, 0.05, IRON).rod(v(0.05, -0.16, -0.16), v(-0.1, -0.08, -0.36), 0.05, 0.04, IRON).rod(v(-0.1, -0.06, -0.3), v(-0.15, -0.16, -0.56), 0.018, 0.018, OCHRE).ball(v(-0.15, -0.16, -0.56), Vec3::splat(0.035), PLATE); });
            r.team(v(0.0, 2.38, 0.42), Tail(0.45, 0.1), |s| { s.of(Surface::Fabric).plate(&[v(0.0, 0.0, 0.0), v(0.0, -0.8, 0.0), v(0.06, -0.72, 0.42), v(-0.03, -0.78, 0.8), v(0.02, -0.4, 0.66), v(-0.03, -0.04, 0.84), v(0.06, -0.05, 0.42)], Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.block(v(0.26, 0.98, 0.0), v(0.16, 0.07, 0.26), Vec3::ONE); }); });
        }
        Kind::Foundry => {
            r.body(|s| {
                s.of(Surface::Concrete).block(v(0.0, 0.2, 0.0), v(4.7, 0.4, 4.7), v(0.2, 0.19, 0.18));
                hull(s, v(0.0, 1.3, 0.2), v(3.7, 2.0, 3.4), PLATE);
                hull(s, v(-0.5, 2.6, 0.5), v(2.2, 1.2, 2.2), OCHRE);
                s.of(Surface::Grime);
                for x in [-1.2, -0.4] {
                    s.rod(v(x, 2.8, 1.4), v(x, 4.5, 1.4), 0.34, 0.26, IRON).glow(2.4).ball(v(x, 4.5, 1.4), v(0.22, 0.08, 0.22), EMBER).of(Surface::Grime);
                }
                s.block(v(0.0, 0.9, -1.6), v(1.5, 1.3, 0.4), SOOT).glow(1.8).block(v(0.0, 0.75, -1.78), v(1.2, 0.8, 0.06), v(1.0, 0.45, 0.1));
                s.of(Surface::Corroded).both(|s| { s.block(v(2.0, 0.75, -1.4), v(0.7, 1.1, 1.2), PLATE).block(v(2.0, 0.75, 1.4), v(0.7, 1.1, 1.2), PLATE); });
                for (x, y, z) in [(1.86, 1.5, -1.3), (-1.86, 1.5, -1.3), (1.3, 2.35, -1.2), (-1.4, 3.2, -0.5)] {
                    lamp(s, v(x, y, z), 0.1);
                }
            });
            r.part(v(1.2, 2.3, 0.6), Spin(0.7), |s| {
                s.of(Surface::Grime).rod(Vec3::ZERO, v(0.0, 1.5, 0.0), 0.12, 0.1, IRON).of(Surface::Panel).rod(v(0.0, 1.5, 0.0), v(0.0, 1.8, -1.5), 0.09, 0.06, OCHRE).of(Surface::Grime).rod(v(0.0, 1.78, -1.4), v(0.0, 0.9, -1.4), 0.02, 0.02, SOOT);
            });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 1.95, -1.52), v(2.6, 0.22, 0.06), Vec3::ONE).both(|s| { s.block(v(1.87, 1.5, 0.3), v(0.06, 0.5, 1.8), Vec3::ONE); }).block(v(-0.5, 3.21, 0.4), v(1.1, 0.05, 1.1), Vec3::ONE); });
        }
        Kind::Hab => {
            r.body(|s| {
                s.of(Surface::Concrete).block(v(0.0, 0.1, 0.0), v(1.9, 0.2, 1.9), v(0.2, 0.19, 0.18));
                s.of(Surface::Sheet).rod(v(-0.8, 0.45, 0.0), v(0.8, 0.45, 0.0), 0.7, 0.7, OCHRE).of(Surface::Panel).block(v(0.0, 0.3, 0.0), v(1.5, 0.4, 1.5), PLATE);
                s.glow(1.7).block(v(0.3, 0.5, -0.72), v(0.24, 0.2, 0.06), AMBER).block(v(-0.3, 0.5, -0.72), v(0.24, 0.2, 0.06), AMBER);
                s.of(Surface::Grime).rod(v(0.5, 0.9, 0.3), v(0.5, 1.5, 0.3), 0.07, 0.06, IRON);
            });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 1.14, 0.0), v(1.2, 0.05, 0.4), Vec3::ONE).both(|s| { s.block(v(0.82, 0.5, 0.0), v(0.05, 0.3, 0.8), Vec3::ONE); }); });
        }
        Kind::Smelter => {
            r.body(|s| {
                s.of(Surface::Grime).ring(v(0.0, 0.25, 0.0), Vec3::Y, 1.05, 0.26, IRON);
                s.of(Surface::Panel).rod(v(0.0, 0.2, 0.0), v(0.0, 1.5, 0.0), 0.95, 0.55, PLATE).rod(v(0.0, 1.5, 0.0), v(0.0, 2.0, 0.0), 0.42, 0.5, OCHRE);
                s.glow(2.2).rod(v(0.0, 2.0, 0.0), v(0.0, 2.04, 0.0), 0.4, 0.4, v(0.3, 1.0, 0.45));
                for (_, a) in around(4) {
                    s.of(Surface::Grime).rod(a * 1.2 + v(0.0, 0.0, 0.0), a * 0.62 + v(0.0, 1.2, 0.0), 0.12, 0.1, IRON);
                    lamp(s, a * 1.24 + v(0.0, 0.42, 0.0), 0.08);
                }
            });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 1.0, 0.0), Vec3::Y, 0.73, 0.08, Vec3::ONE); });
        }
        Kind::Muster => {
            r.body(|s| {
                s.of(Surface::Concrete).block(v(0.0, 0.12, 0.0), v(2.8, 0.24, 2.8), v(0.2, 0.19, 0.18));
                hull(s, v(0.0, 0.9, 0.35), v(2.4, 1.5, 1.7), PLATE);
                s.of(Surface::Sheet).plate(&[v(-1.3, 1.6, -0.6), v(1.3, 1.6, -0.6), v(1.3, 2.0, 1.3), v(-1.3, 2.0, 1.3)], OCHRE);
                s.of(Surface::Grime).block(v(0.0, 0.65, -0.56), v(1.3, 1.0, 0.2), SOOT).glow(1.5).block(v(0.0, 0.6, -0.68), v(0.9, 0.7, 0.05), v(1.0, 0.6, 0.25));
                s.of(Surface::Corroded).both(|s| { s.block(v(1.2, 0.5, -1.0), v(0.16, 0.7, 0.6), IRON); });
                lamp(s, v(1.0, 1.4, -0.62), 0.1);
                lamp(s, v(-1.0, 1.4, -0.62), 0.1);
            });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 1.36, -0.56), v(1.4, 0.24, 0.06), Vec3::ONE).both(|s| { s.block(v(1.22, 0.9, 0.4), v(0.05, 0.5, 1.1), Vec3::ONE); }); });
        }
        Kind::Armory => {
            r.body(|s| {
                s.of(Surface::Concrete).block(v(0.0, 0.12, 0.0), v(2.8, 0.24, 2.8), v(0.2, 0.19, 0.18));
                hull(s, v(-0.3, 0.8, 0.0), v(1.8, 1.3, 2.2), PLATE);
                s.of(Surface::Corroded).rod(v(0.95, 0.2, 0.5), v(0.95, 1.5, 0.5), 0.42, 0.42, OCHRE).rod(v(0.95, 0.2, -0.5), v(0.95, 1.2, -0.5), 0.36, 0.36, OCHRE);
                s.glow(1.6).block(v(-0.3, 0.9, -1.11), v(1.1, 0.24, 0.05), v(0.5, 0.75, 1.0));
                lamp(s, v(0.95, 1.55, 0.5), 0.1);
            });
            r.part(v(-0.3, 1.45, 0.0), Spin(1.2), |s| { s.of(Surface::Grime).rod(Vec3::ZERO, v(0.0, 0.5, 0.0), 0.07, 0.06, IRON).plate(&[v(-0.5, 0.35, -0.1), v(0.5, 0.35, -0.1), v(0.4, 0.8, 0.1), v(-0.4, 0.8, 0.1)], PLATE); });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(-0.3, 1.44, 0.0), v(0.5, 0.05, 1.7), Vec3::ONE).ring(v(0.95, 1.1, 0.5), Vec3::Y, 0.43, 0.05, Vec3::ONE); });
        }
        Kind::Shop => {
            r.body(|s| {
                s.of(Surface::Concrete).block(v(0.0, 0.12, 0.0), v(2.9, 0.24, 2.9), v(0.2, 0.19, 0.18));
                hull(s, v(0.0, 1.0, 0.5), v(2.6, 1.7, 1.6), OCHRE);
                s.of(Surface::Grime).both(|s| { s.block(v(1.15, 0.9, -0.7), v(0.3, 1.5, 1.1), IRON); }).block(v(0.0, 1.75, -0.8), v(2.7, 0.26, 0.4), IRON);
                s.glow(1.6).block(v(0.0, 0.8, -0.34), v(1.7, 1.1, 0.05), v(1.0, 0.5, 0.18));
                s.of(Surface::Grime).rod(v(-0.8, 1.8, 0.8), v(-0.8, 2.7, 0.8), 0.18, 0.16, SOOT);
                lamp(s, v(1.15, 1.7, -1.26), 0.1);
                lamp(s, v(-1.15, 1.7, -1.26), 0.1);
            });
            r.part(v(0.6, 1.9, -0.8), Float(0.25), |s| { s.of(Surface::Grime).block(Vec3::ZERO, v(0.5, 0.3, 0.5), PLATE).rod(v(0.0, -0.1, 0.0), v(0.0, -0.8, 0.0), 0.04, 0.03, SOOT); });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 1.76, -1.02), v(1.6, 0.2, 0.06), Vec3::ONE).block(v(0.0, 1.87, 0.5), v(1.4, 0.05, 0.9), Vec3::ONE); });
        }
        Kind::Skydock => {
            r.body(|s| {
                s.of(Surface::Concrete).block(v(0.0, 0.12, 0.0), v(2.9, 0.24, 2.9), v(0.2, 0.19, 0.18));
                s.of(Surface::Tread).rod(v(0.0, 0.3, -0.3), v(0.0, 1.0, -0.3), 1.0, 1.2, IRON);
                s.glow(1.5).ring(v(0.0, 1.03, -0.3), Vec3::Y, 0.95, 0.05, AMBER).block(v(0.0, 1.02, -0.3), v(0.7, 0.03, 0.12), AMBER).block(v(0.0, 1.02, -0.3), v(0.12, 0.03, 0.7), AMBER);
                hull(s, v(0.0, 1.2, 1.0), v(1.8, 2.0, 0.8), PLATE);
                s.of(Surface::Grime).rod(v(0.6, 2.1, 1.0), v(0.6, 3.1, 1.0), 0.06, 0.03, IRON);
                lamp(s, v(0.6, 3.12, 1.0), 0.09);
            });
            r.part(v(-0.4, 2.2, 1.0), Spin(1.6), |s| { s.of(Surface::Grime).rod(Vec3::ZERO, v(0.0, 0.3, 0.0), 0.06, 0.06, IRON).of(Surface::Panel).ball(v(0.0, 0.5, 0.1), v(0.4, 0.3, 0.12), PLATE); });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 1.8, 0.58), v(1.3, 0.24, 0.06), Vec3::ONE).ring(v(0.0, 0.9, -0.3), Vec3::Y, 1.2, 0.05, Vec3::ONE); });
        }
        Kind::Gantry => {
            r.body(|s| {
                s.of(Surface::Concrete).block(v(0.0, 0.12, 0.0), v(2.9, 0.24, 2.9), v(0.2, 0.19, 0.18));
                s.of(Surface::Grime).both(|s| { s.block(v(1.1, 1.4, 0.8), v(0.24, 2.5, 0.24), IRON).block(v(1.1, 1.4, -0.8), v(0.24, 2.5, 0.24), IRON).block(v(1.1, 2.6, 0.0), v(0.3, 0.3, 2.0), OCHRE); }).block(v(0.0, 2.7, 0.0), v(2.4, 0.3, 0.5), OCHRE);
                hull(s, v(0.0, 0.9, 0.2), v(0.9, 1.1, 0.7), PLATE);
                lamp(s, v(1.1, 2.85, -0.9), 0.1);
                lamp(s, v(-1.1, 2.85, -0.9), 0.1);
            });
            r.part(v(0.0, 2.5, 0.0), Float(0.3), |s| { s.of(Surface::Grime).rod(Vec3::ZERO, v(0.0, -0.8, 0.0), 0.05, 0.05, SOOT).block(v(0.0, -0.85, 0.0), v(0.5, 0.2, 0.4), PLATE).glow(2.4).ball(v(0.0, -1.0, 0.0), Vec3::splat(0.08), v(0.5, 0.8, 1.0)); });
            r.team(Vec3::ZERO, Still, |s| { s.block(v(0.0, 2.87, 0.0), v(1.9, 0.05, 0.36), Vec3::ONE).both(|s| { s.block(v(1.24, 1.5, 0.8), v(0.04, 1.2, 0.2), Vec3::ONE); }); });
        }
        Kind::Canteen => {
            r.body(|s| {
                s.of(Surface::Concrete).block(v(0.0, 0.1, 0.0), v(1.86, 0.2, 1.86), v(0.2, 0.19, 0.18));
                // A wagon with its side let down for a counter.
                s.of(Surface::Corroded).block(v(0.0, 0.75, 0.3), v(1.6, 0.98, 0.95), PLATE).of(Surface::Panel).block(v(0.0, 1.3, 0.3), v(1.74, 0.14, 1.1), OCHRE).of(Surface::Grime).block(v(0.0, 0.62, -0.36), v(1.3, 0.06, 0.34), IRON).both(|s| { s.rod(v(0.6, 0.6, -0.48), v(0.6, 0.2, -0.2), 0.03, 0.03, IRON); });
                s.glow(1.7).block(v(0.0, 0.92, -0.18), v(1.2, 0.42, 0.03), v(1.0, 0.68, 0.3));
                for i in 0..4 { s.of(Surface::Grime).rod(v(-0.45 + i as f32 * 0.3, 0.65, -0.36), v(-0.45 + i as f32 * 0.3, 0.76, -0.36), 0.05, 0.055, if i == 2 { OCHRE } else { PLATE }); }
                for x in [-0.6, 0.0, 0.6] { s.of(Surface::Grime).rod(v(x, 0.2, -0.72), v(x, 0.42, -0.72), 0.03, 0.03, IRON).rod(v(x, 0.42, -0.72), v(x, 0.47, -0.72), 0.13, 0.13, OCHRE); }
                s.of(Surface::Grime).rod(v(0.55, 1.3, 0.55), v(0.55, 1.95, 0.55), 0.1, 0.09, SOOT).ring(v(0.55, 1.95, 0.55), Vec3::Y, 0.11, 0.03, IRON);
                // A string of lamps on two poles.
                s.both(|s| { s.of(Surface::Grime).rod(v(0.84, 0.2, -0.84), v(0.84, 1.62, -0.84), 0.035, 0.03, IRON); });
                for i in 0..6 { let k = i as f32 / 5.0; s.glow(3.0).ball(v(-0.8 + k * 1.6, 1.58 - (k * TAU * 0.5).sin() * 0.2, -0.84), Vec3::splat(0.045), if i % 2 == 0 { AMBER } else { v(1.0, 0.35, 0.2) }); }
            });
            r.part(v(-0.35, 1.7, 0.2), Spin(0.7), |s| { s.of(Surface::Grime).rod(v(0.0, -0.34, 0.0), v(0.0, -0.1, 0.0), 0.03, 0.03, IRON).of(Surface::Panel).rod(v(0.0, -0.1, 0.0), v(0.0, 0.16, 0.0), 0.2, 0.23, PLATE).ring(v(0.24, 0.04, 0.0), Vec3::Z, 0.09, 0.03, PLATE).glow(1.6).ball(v(0.0, 0.17, 0.0), v(0.19, 0.03, 0.19), EMBER); });
            r.team(Vec3::ZERO, Still, |s| { s.of(Surface::Fabric); for i in 0..6 { if i % 2 == 0 { let x = -0.75 + i as f32 * 0.3; s.plate(&[v(x - 0.15, 1.26, -0.24), v(x + 0.15, 1.26, -0.24), v(x + 0.15, 1.04, -0.66), v(x - 0.15, 1.04, -0.66)], Vec3::ONE); } } s.block(v(0.0, 1.38, 0.3), v(1.3, 0.04, 0.5), Vec3::ONE); });
        }
        _ => {
            // SENTRY
            r.body(|s| {
                s.of(Surface::Concrete).rod(v(0.0, 0.0, 0.0), v(0.0, 0.5, 0.0), 0.95, 0.75, v(0.22, 0.2, 0.19)).of(Surface::Grime).rod(v(0.0, 0.5, 0.0), v(0.0, 1.1, 0.0), 0.3, 0.26, IRON);
            });
            r.part(v(0.0, 1.35, 0.0), Gun(0.2, 0.0), |s| {
                hull(s, Vec3::ZERO, v(0.7, 0.5, 0.7), PLATE);
                s.of(Surface::Grime).both(|s| { s.rod(v(0.2, 0.02, -0.3), v(0.2, 0.02, -1.15), 0.07, 0.06, SOOT); });
                lamp(s, v(0.0, 0.3, -0.2), 0.08);
            });
            r.team(v(0.0, 1.35, 0.0), Gun(0.2, 0.0), |s| { s.both(|s| { s.block(v(0.36, 0.0, 0.05), v(0.04, 0.24, 0.5), Vec3::ONE); }); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.45, 0.0), Vec3::Y, 0.8, 0.05, Vec3::ONE); });
        }
    }
}

pub(crate) fn wheel(s: &mut Sculpt, r: f32, wide: f32) {
    s.of(Surface::Tread).rod(v(-wide * 0.5, 0.0, 0.0), v(wide * 0.5, 0.0, 0.0), r, r, SOOT).of(Surface::Grime).rod(v(-wide * 0.55, 0.0, 0.0), v(wide * 0.55, 0.0, 0.0), r * 0.5, r * 0.5, IRON);
}
pub(crate) fn rotor(s: &mut Sculpt) {
    s.of(Surface::Grime).rod(v(0.0, -0.06, 0.0), v(0.0, 0.05, 0.0), 0.07, 0.05, IRON);
    for a in 0..2 {
        s.block_at(Transform::from_rotation(Quat::from_rotation_y(a as f32 * TAU / 4.0)), v(0.92, 0.02, 0.1), SOOT);
    }
}

// ---- Bloom ------------------------------------------------------------------------------------

pub(crate) fn lump(s: &mut Sculpt, at: Vec3, r: Vec3, paint: Vec3) {
    s.of(Surface::Foliage).ball(at, r, paint);
}
pub(crate) fn sac(s: &mut Sculpt, at: Vec3, r: f32, light: Vec3) {
    s.glow(1.9).ball(at, Vec3::splat(r), light).plain();
}
/// A bent horn or claw.
pub(crate) fn horn(s: &mut Sculpt, a: Vec3, b: Vec3, c: Vec3, thick: f32) {
    s.plain().rod(a, b, thick, thick * 0.7, BONE).rod(b, c, thick * 0.7, 0.004, BONE);
}

fn bloom(r: &mut Rig, k: Kind) {
    use Motion::*;
    match k {
        Kind::Tender => {
            r.crawl(3, 0.26, 0.24, 0.5, 0.035, SHELL).body(|s| {
                lump(s, v(0.0, 0.36, 0.1), v(0.26, 0.24, 0.36), HIDE);
                lump(s, v(0.0, 0.34, -0.28), v(0.16, 0.15, 0.18), SHELL);
                sac(s, v(0.0, 0.5, 0.24), 0.13, SAP);
            });
            r.pair(v(0.08, 0.3, -0.4), both(v(0.2, -0.5, 0.0), v(-0.35, 0.35, 0.0), 0.05), |s| horn(s, Vec3::ZERO, v(0.06, -0.04, -0.14), v(-0.04, -0.08, -0.22), 0.03));
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.ball(v(0.16, 0.5, 0.02), v(0.09, 0.05, 0.2), Vec3::ONE); }); });
        }
        Kind::Egg => {
            r.part(v(0.0, 0.0, 0.0), Breathe(0.09), |s| {
                lump(s, v(0.0, 0.3, 0.0), v(0.34, 0.44, 0.34), HIDE);
                s.glow(1.2).ball(v(0.0, 0.36, 0.0), v(0.3, 0.42, 0.355), HEAT * 0.6);
                for (_, a) in around(5) {
                    s.plain().rod(a * 0.42, a * 0.2 + v(0.0, 0.6, 0.0), 0.06, 0.02, SHELL);
                }
            });
        }
        Kind::Skitter => {
            r.crawl(3, 0.2, 0.22, 0.46, 0.03, SHELL).body(|s| {
                lump(s, v(0.0, 0.32, 0.12), v(0.17, 0.14, 0.3), HIDE);
                s.of(Surface::Tiles).ball(v(0.0, 0.36, -0.2), v(0.14, 0.12, 0.2), SHELL);
                s.glow(2.4).both(|s| { s.ball(v(0.07, 0.4, -0.34), Vec3::splat(0.028), HEAT); });
            });
            r.pair(v(0.12, 0.34, -0.25), both(v(0.8, -0.35, 0.0), v(-0.55, 0.25, 0.0), 0.14), |s| horn(s, Vec3::ZERO, v(0.12, 0.16, -0.22), v(-0.02, -0.16, -0.46), 0.045));
            r.team(Vec3::ZERO, Still, |s| { s.plate(&[v(-0.1, 0.46, -0.16), v(0.1, 0.46, -0.16), v(0.13, 0.47, 0.22), v(0.0, 0.42, 0.42), v(-0.13, 0.47, 0.22)], Vec3::ONE); });
        }
        Kind::Popper => {
            r.crawl(2, 0.2, 0.18, 0.4, 0.035, SHELL).part(v(0.0, 0.42, 0.0), Breathe(0.12), |s| {
                s.glow(1.5).ball(Vec3::ZERO, v(0.32, 0.3, 0.34), SAP);
                for (a, w) in around(4) {
                    s.of(Surface::Foliage).rod(w * 0.33 + v(0.0, -0.1, 0.0), w * 0.12 + v(0.0, 0.31, 0.0), 0.06, 0.03, HIDE);
                    let _ = a;
                }
            });
            r.team(v(0.0, 0.42, 0.0), Breathe(0.12), |s| { s.ring(Vec3::ZERO, Vec3::Y, 0.33, 0.04, Vec3::ONE); });
        }
        Kind::Nurse => {
            r.crawl(3, 0.44, 0.3, 0.8, 0.07, SHELL).body(|s| {
                lump(s, v(0.0, 0.52, 0.2), v(0.5, 0.44, 0.7), HIDE);
                for i in 0..3 {
                    sac(s, v(0.0, 0.82 - i as f32 * 0.05, 0.05 + i as f32 * 0.28), 0.19 - i as f32 * 0.02, HEAT);
                }
            });
            r.hinge(v(0.0, 0.62, -0.42), Look(0.6), |s| {
                lump(s, v(0.0, 0.72, -0.5), v(0.22, 0.32, 0.24), HIDE);
                s.glow(2.0).both(|s| { s.ball(v(0.1, 0.86, -0.68), Vec3::splat(0.04), SAP); });
            });
            r.pair(v(0.2, 0.7, -0.6), by_turns(v(0.7, 0.0, 0.0), v(-0.75, 0.2, 0.0), 0.12, 0.0), |s| horn(s, Vec3::ZERO, v(0.2, 0.3, -0.3), v(0.04, -0.1, -0.7), 0.06));
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.ball(v(0.36, 0.72, 0.2), v(0.1, 0.1, 0.44), Vec3::ONE); }); });
        }
        Kind::Spitter => {
            r.crawl(2, 0.34, 0.36, 0.7, 0.07, SHELL).body(|s| {
                s.of(Surface::Tiles).ball(v(0.0, 0.56, 0.16), v(0.36, 0.32, 0.56), SHELL);
                lump(s, v(0.0, 0.5, -0.3), v(0.28, 0.24, 0.3), HIDE);
                for i in 0..4 {
                    let z = -0.12 + i as f32 * 0.2;
                    horn(s, v(0.0, 0.8, z), v(0.0, 0.98, z + 0.06), v(0.0, 1.1, z + 0.2), 0.05);
                }
            });
            r.part(v(0.0, 0.46, -0.42), Swell(0.7), |s| sac(s, Vec3::ZERO, 0.17, SAP));
            r.part(v(0.0, 0.6, -0.45), Gun(-0.22, 0.0), |s| { s.of(Surface::Tiles).ball(v(0.0, 0.05, -0.12), v(0.22, 0.12, 0.32), SHELL).both(|s| horn(s, v(0.12, -0.08, -0.2), v(0.18, -0.16, -0.42), v(0.06, -0.14, -0.56), 0.04)); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.ball(v(0.26, 0.7, 0.2), v(0.1, 0.1, 0.36), Vec3::ONE); }); });
        }
        Kind::Barb => {
            r.body(|s| {
                // It stands on its tail.
                lump(s, v(0.0, 0.62, -0.1), v(0.2, 0.34, 0.2), HIDE);
                s.both(|s| { s.of(Surface::Foliage).plate(&[v(0.12, 1.2, -0.1), v(0.46, 1.36, 0.1), v(0.4, 0.96, 0.16), v(0.14, 0.86, 0.0)], HIDE); });
            });
            for i in 0..6 {
                let k = i as f32;
                r.part(v(0.0, 0.12 + k * 0.05, 0.72 - k * 0.16), Tail(5.0 - k, 0.16 - k * 0.02), move |s| lump(s, Vec3::ZERO, Vec3::splat(0.09 + k * 0.02), HIDE));
            }
            r.hinge(v(0.0, 0.95, -0.12), Look(0.7), |s| { s.of(Surface::Tiles).ball(v(0.0, 1.05, -0.16), v(0.2, 0.2, 0.24), SHELL).glow(2.4).both(|s| { s.ball(v(0.09, 1.08, -0.36), Vec3::splat(0.035), HEAT); }); });
            r.pair(v(0.18, 0.8, -0.15), by_turns(v(0.35, -0.2, 0.0), v(-0.1, 0.1, 0.0), 0.3, 0.0), |s| horn(s, Vec3::ZERO, v(0.18, 0.1, -0.25), v(0.12, 0.02, -0.67), 0.06));
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.24, 1.24, 0.0), v(0.5, 1.38, 0.12), v(0.44, 1.02, 0.18), v(0.26, 1.0, 0.08)], Vec3::ONE); }).ball(v(0.0, 0.7, -0.26), v(0.12, 0.2, 0.08), Vec3::ONE); });
        }
        Kind::Mantid => {
            r.crawl(2, 0.32, 0.46, 0.7, 0.05, SHELL).body(|s| {
                lump(s, v(0.0, 0.54, 0.3), v(0.24, 0.2, 0.5), HIDE);
                s.of(Surface::Tiles).ball(v(0.0, 0.8, -0.2), v(0.2, 0.32, 0.2), SHELL);
            });
            r.hinge(v(0.0, 1.04, -0.22), Look(1.0), |s| { s.of(Surface::Tiles).ball(v(0.0, 1.1, -0.34), v(0.17, 0.12, 0.22), SHELL).glow(2.6).both(|s| { s.ball(v(0.1, 1.14, -0.48), Vec3::splat(0.04), HEAT); }); });
            r.pair(v(0.18, 0.92, -0.3), both(v(0.95, 0.0, 0.0), v(-0.75, 0.15, 0.0), 0.28), |s| { s.plain().rod(Vec3::ZERO, v(0.18, 0.26, -0.26), 0.06, 0.05, SHELL); horn(s, v(0.18, 0.26, -0.26), v(0.16, 0.0, -0.66), v(0.08, -0.5, -0.86), 0.07); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.06, 0.76, 0.0), v(0.3, 0.78, 0.2), v(0.24, 0.66, 0.84), v(0.04, 0.74, 0.7)], Vec3::ONE); }); });
        }
        Kind::Thornback => {
            r.crawl(3, 0.42, 0.34, 0.8, 0.07, SHELL).body(|s| {
                s.of(Surface::Tiles).ball(v(0.0, 0.54, 0.1), v(0.5, 0.36, 0.68), SHELL);
                for i in 0..9 {
                    let (x, z) = ((i % 3) as f32 * 0.26 - 0.26, (i / 3) as f32 * 0.32 - 0.22);
                    horn(s, v(x, 0.8 - x.abs() * 0.4, z), v(x * 1.4, 1.1 - x.abs() * 0.3, z + 0.1), v(x * 1.7, 1.36 - x.abs() * 0.4, z + 0.3), 0.06);
                }
            });
            r.hinge(v(0.0, 0.48, -0.45), Look(0.6), |s| { lump(s, v(0.0, 0.44, -0.6), v(0.26, 0.2, 0.26), HIDE); sac(s, v(0.0, 0.5, -0.78), 0.08, HEAT); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.ball(v(0.42, 0.62, 0.1), v(0.1, 0.12, 0.44), Vec3::ONE); }); });
        }
        Kind::Gnat => {
            r.body(|s| {
                lump(s, v(0.0, 0.0, 0.1), v(0.2, 0.18, 0.42), HIDE);
                s.of(Surface::Tiles).ball(v(0.0, 0.05, -0.36), v(0.17, 0.15, 0.2), SHELL);
                s.both(|s| horn(s, v(0.08, -0.02, -0.5), v(0.13, -0.06, -0.66), v(0.03, -0.1, -0.76), 0.03));
            });
            r.part(v(0.0, -0.14, 0.05), Swell(0.6), |s| sac(s, Vec3::ZERO, 0.14, SAP));
            r.part(v(0.0, 0.0, 0.42), Tail(1.0, 0.0), |s| { s.plain().rod(Vec3::ZERO, v(0.0, -0.1, 0.53), 0.09, 0.02, HIDE); });
            for side in [-1.0, 1.0f32] {
                r.part(v(0.12 * side, 0.08, 0.0), Flap(side, 13.0), move |s| { s.of(Surface::Foliage).plate(&[v(0.0, 0.0, -0.22), v(0.95 * side, 0.12, -0.34), v(0.8 * side, 0.06, 0.24), v(0.0, 0.0, 0.3)], HIDE); });
                r.team(v(0.12 * side, 0.08, 0.0), Flap(side, 13.0), move |s| { s.plate(&[v(0.5 * side, 0.08, -0.27), v(0.97 * side, 0.135, -0.35), v(0.82 * side, 0.08, 0.25), v(0.5 * side, 0.06, 0.2)], Vec3::ONE); });
            }
        }
        Kind::Lamprey => {
            r.body(|s| {
                s.of(Surface::Tiles).ball(v(0.0, 0.05, 0.0), v(0.44, 0.36, 0.78), SHELL);
                lump(s, v(0.0, -0.12, 0.0), v(0.36, 0.28, 0.7), HIDE);
                s.plain().ring(v(0.0, 0.0, -0.74), Vec3::Z, 0.2, 0.06, BONE);
            });
            r.part(v(0.0, 0.0, -0.68), Swell(0.5), |s| sac(s, Vec3::ZERO, 0.15, HEAT));
            for i in 0..6 {
                let k = i as f32;
                r.part(v(0.0, -0.02, 0.76 + k * 0.13), Tail(k, 0.03 + k * 0.03), move |s| lump(s, Vec3::ZERO, Vec3::splat(0.17 - k * 0.024), HIDE));
            }
            for side in [-1.0, 1.0f32] {
                r.part(v(0.34 * side, 0.05, 0.1), Flap(side, 5.0), move |s| { s.of(Surface::Foliage).plate(&[v(0.0, 0.0, -0.4), v(0.8 * side, 0.05, 0.1), v(0.7 * side, 0.02, 0.5), v(0.0, 0.0, 0.4)], HIDE); });
            }
            r.team(Vec3::ZERO, Still, |s| { s.plate(&[v(-0.16, 0.42, -0.3), v(0.16, 0.42, -0.3), v(0.12, 0.42, 0.4), v(-0.12, 0.42, 0.4)], Vec3::ONE).both(|s| { s.ball(v(0.36, 0.2, 0.0), v(0.08, 0.08, 0.44), Vec3::ONE); }); });
        }
        Kind::Matriarch => {
            r.crawl(3, 0.4, 0.36, 0.7, 0.045, SHELL).body(|s| {
                lump(s, v(0.0, 0.6, 0.36), v(0.42, 0.4, 0.56), HIDE);
            });
            for (i, (x, y, z)) in [(0.2, 0.86, 0.2), (-0.22, 0.84, 0.34), (0.04, 0.92, 0.56), (0.24, 0.7, 0.68), (-0.2, 0.7, 0.72)].into_iter().enumerate() {
                r.part(v(x, y, z), Breathe(0.12), move |s| sac(s, Vec3::ZERO, 0.15 - i as f32 * 0.01, if i % 2 == 0 { HEAT } else { SAP }));
            }
            r.hinge(v(0.0, 0.7, -0.24), Look(0.5), |s| {
                lump(s, v(0.0, 0.92, -0.3), v(0.17, 0.36, 0.17), HIDE);
                s.of(Surface::Tiles).ball(v(0.0, 1.34, -0.36), v(0.2, 0.15, 0.24), SHELL).both(|s| horn(s, v(0.12, 1.42, -0.3), v(0.34, 1.7, -0.12), v(0.3, 1.94, 0.1), 0.05));
                s.glow(2.6).both(|s| { s.ball(v(0.08, 1.36, -0.55), Vec3::splat(0.04), SAP); });
            });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.1, 1.3, -0.14), v(0.44, 1.2, 0.14), v(0.36, 0.86, 0.1), v(0.12, 0.8, -0.12)], Vec3::ONE); }); });
        }
        Kind::Behemoth => {
            for (i, (x, z)) in [(-0.62, -0.7), (0.62, -0.7), (-0.62, 0.75), (0.62, 0.75)].into_iter().enumerate() {
                let hip = v(x, 1.15, z);
                let l = Limb { hip, knee: v(x * 1.22, 0.62, z - z.signum() * 0.14), foot: v(x * 1.12, 0.12, z), phase: [0.0, 0.5, 0.62, 0.12][i], step: 0.42, lift: 0.34, stands: 0.6 };
                r.limb(l, |s, to| { lump(s, to * 0.35, v(0.3, 0.44, 0.34), HIDE); s.of(Surface::Tiles).rod(Vec3::ZERO, to, 0.27, 0.2, SHELL).ball(to, Vec3::splat(0.22), SHELL); }, |s, to| { s.of(Surface::Tiles).rod(Vec3::ZERO, to, 0.19, 0.25, SHELL); });
                r.part(l.foot, Leg(l, Bone::Foot), |s| {
                    s.of(Surface::Tiles).ball(Vec3::ZERO, v(0.27, 0.14, 0.3), SHELL);
                    for t in -1..=1 {
                        horn(s, v(t as f32 * 0.14, 0.0, -0.18), v(t as f32 * 0.16, 0.0, -0.34), v(t as f32 * 0.17, -0.1, -0.46), 0.06);
                    }
                });
            }
            r.body(|s| {
                s.of(Surface::Tiles).ball(v(0.0, 1.35, 0.15), v(0.85, 0.7, 1.2), SHELL);
                lump(s, v(0.0, 1.05, 0.1), v(0.7, 0.5, 1.05), HIDE);
                for i in 0..5 {
                    let z = -0.6 + i as f32 * 0.38;
                    horn(s, v(0.0, 1.98 - (i as f32 - 1.6).abs() * 0.08, z), v(0.0, 2.3, z + 0.12), v(0.0, 2.5, z + 0.42), 0.12);
                    s.glow(1.6).both(|s| { s.ball(v(0.62, 1.7, z), v(0.05, 0.1, 0.12), HEAT); });
                }
            });
            r.part(v(0.0, 1.3, -0.95), Arm(models::Arm { side: 0.0, turns: false, back: v(-0.5, 0.0, 0.0), blow: v(0.6, 0.0, 0.0), thrust: 0.35, swing: 0.0 }), |s| {
                s.of(Surface::Tiles).ball(v(0.0, 0.0, -0.2), v(0.44, 0.38, 0.5), SHELL).both(|s| horn(s, v(0.34, -0.1, -0.3), v(0.72, -0.2, -0.95), v(0.3, 0.2, -1.6), 0.14));
                s.glow(2.6).both(|s| { s.ball(v(0.24, 0.16, -0.58), Vec3::splat(0.06), SAP); });
            });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.ball(v(0.68, 1.56, 0.1), v(0.16, 0.26, 0.86), Vec3::ONE); }); });
        }
        Kind::Grub => {
            for i in 1..4 {
                let k = i as f32;
                r.part(v(0.0, 0.16, -0.16 + k * 0.13), Tail(k, 0.05), move |s| lump(s, Vec3::ZERO, Vec3::splat(0.15 - k * 0.02), v(0.6, 0.5, 0.36)));
            }
            r.part(v(0.0, 0.16, -0.16), Arm(models::Arm { side: 0.0, turns: false, back: v(0.5, 0.0, 0.0), blow: v(-0.4, 0.0, 0.0), thrust: 0.14, swing: 0.0 }), |s| { lump(s, Vec3::ZERO, Vec3::splat(0.15), v(0.6, 0.5, 0.36)); s.glow(2.2).ball(v(0.0, 0.04, -0.14), v(0.08, 0.05, 0.04), HEAT); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.17, 0.0), Vec3::Z, 0.15, 0.025, Vec3::ONE); });
        }
        Kind::Spinner => {
            r.crawl(4, 0.24, 0.5, 0.86, 0.045, SHELL).body(|s| {
                lump(s, v(0.0, 0.56, -0.12), v(0.24, 0.2, 0.28), HIDE);
                s.of(Surface::Tiles).ball(v(0.0, 0.66, -0.1), v(0.2, 0.13, 0.24), SHELL);
                s.glow(2.8);
                for (x, y, r) in [(0.05, 0.6, 0.035), (0.12, 0.62, 0.028), (0.05, 0.68, 0.022), (0.14, 0.7, 0.018)] { s.both(|s| { s.ball(v(x, y, -0.37 + x * 0.3), Vec3::splat(r), HEAT); }); }
                s.both(|s| horn(s, v(0.07, 0.5, -0.34), v(0.1, 0.42, -0.5), v(0.03, 0.3, -0.52), 0.035));
            });
            // The bobbin: silk wound around it, and it turns when it works.
            r.part(v(0.0, 0.66, 0.1), Tail(0.4, 0.04), |s| {
                lump(s, v(0.0, 0.1, 0.34), v(0.32, 0.3, 0.4), HIDE);
                for i in 0..6 { s.plain().ring(v(0.0, 0.1, 0.06 + i as f32 * 0.11), v(0.0, 0.12, 1.0), 0.32 * (1.0 - ((i as f32 - 2.5) / 3.6).powi(2)).sqrt() + 0.008, 0.028, v(0.82, 0.8, 0.72)); }
                s.glow(1.6).ball(v(0.0, 0.1, 0.75), v(0.07, 0.07, 0.05), v(0.9, 0.95, 1.0));
            });
            r.pair(v(0.14, 0.56, -0.34), by_turns(v(0.9, 0.0, 0.0), v(-0.5, 0.0, 0.0), 0.1, 0.1), |s| { s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.1, 0.14, -0.2), 0.035, 0.03, SHELL).rod(v(0.1, 0.14, -0.2), v(0.04, 0.02, -0.42), 0.03, 0.006, BONE); });
            r.team(v(0.0, 0.66, 0.1), Tail(0.4, 0.04), |s| { s.ball(v(0.0, 0.36, 0.3), v(0.14, 0.07, 0.24), Vec3::ONE); });
        }
        Kind::Glutton => {
            r.quad(0.38, 0.32, 0.5, 0.11, 0.26, (HIDE, SHELL)).body(|s| { s.of(Surface::Tiles).ball(v(0.0, 0.94, 0.24), v(0.46, 0.26, 0.5), SHELL).both(|s| { horn(s, v(0.3, 1.02, 0.0), v(0.44, 1.2, 0.1), v(0.42, 1.36, 0.3), 0.06); horn(s, v(0.3, 0.98, 0.34), v(0.44, 1.12, 0.46), v(0.42, 1.22, 0.64), 0.05); }); });
            // Most of it is belly.
            r.part(v(0.0, 0.66, 0.12), Swell(0.12), |s| { lump(s, Vec3::ZERO, v(0.54, 0.46, 0.62), HIDE); for (x, z) in [(0.32, -0.26), (0.4, 0.02), (0.3, 0.3)] { s.both(|s| sac(s, v(x, -0.16, z), 0.13, SAP)); } });
            r.hinge(v(0.0, 0.78, -0.4), Look(0.4), |s| { lump(s, v(0.0, 0.86, -0.56), v(0.4, 0.24, 0.32), HIDE); s.glow(2.6).both(|s| { s.ball(v(0.22, 1.02, -0.74), Vec3::splat(0.045), HEAT); }); for i in 0..6 { let x = (i as f32 - 2.5) * 0.12; s.plain().rod(v(x, 0.74, -0.84 + x.abs() * 0.3), v(x, 0.6, -0.86 + x.abs() * 0.3), 0.035, 0.004, BONE); } });
            r.part(v(0.0, 0.66, -0.34), Arm(self::Arm { side: 0.0, turns: false, back: v(-0.65, 0.0, 0.0), blow: v(0.25, 0.0, 0.0), thrust: 0.05, swing: 0.1 }), |s| { lump(s, v(0.0, -0.12, -0.26), v(0.38, 0.13, 0.34), SHELL); s.glow(1.6).ball(v(0.0, 0.0, -0.24), v(0.28, 0.05, 0.24), SAP); for i in 0..5 { let x = (i as f32 - 2.0) * 0.14; s.plain().rod(v(x, -0.04, -0.54 + x.abs() * 0.3), v(x, 0.12, -0.58 + x.abs() * 0.3), 0.04, 0.004, BONE); } });
            r.part(v(0.0, 0.7, 0.7), Tail(0.8, 0.05), |s| { s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.0, -0.12, 0.36), 0.15, 0.03, SHELL); });
            r.team(Vec3::ZERO, Still, |s| { s.ball(v(0.0, 1.14, 0.24), v(0.2, 0.09, 0.36), Vec3::ONE); });
        }
        Kind::Puffer => {
            r.part(v(0.0, 0.18, 0.0), Breathe(0.06), |s| {
                lump(s, Vec3::ZERO, v(0.62, 0.52, 0.66), HIDE);
                for (a, w) in around(10) { let up = (a * 3.0).sin() * 0.5; let d = (w + Vec3::Y * up).normalize() * v(0.62, 0.52, 0.66); horn(s, d * 0.96, d * 1.16, d * 1.3 + Vec3::Y * 0.05, 0.045); }
                s.both(|s| { sac(s, v(0.4, 0.2, -0.22), 0.13, SAP); sac(s, v(0.36, 0.16, 0.3), 0.11, SAP); });
                s.glow(2.6).both(|s| { s.ball(v(0.2, 0.0, -0.62), Vec3::splat(0.05), HEAT); });
            });
            // The mouths underneath, where it all falls from.
            for (i, (x, z)) in [(0.0, -0.14), (0.24, 0.14), (-0.24, 0.14)].into_iter().enumerate() { r.part(v(x, -0.3, z), Swell(0.45 + i as f32 * 0.05), |s| { s.of(Surface::Tiles).rod(v(0.0, 0.08, 0.0), v(0.0, -0.12, 0.0), 0.14, 0.09, SHELL).glow(2.2).ball(v(0.0, -0.13, 0.0), v(0.08, 0.05, 0.08), SAP); }); }
            for (i, (a, w)) in around(5).enumerate() { let _ = a; r.part(w * 0.34 + v(0.0, -0.22, 0.0), Tail(i as f32 * 0.23, 0.09), move |s| { s.plain().rod(Vec3::ZERO, w * 0.12 + v(0.0, -0.4, 0.1), 0.03, 0.02, HIDE).rod(w * 0.12 + v(0.0, -0.4, 0.1), w * 0.04 + v(0.0, -0.75, 0.24), 0.02, 0.006, HEAT * 0.4); }); }
            for side in [-1.0, 1.0f32] { r.part(v(0.56 * side, 0.2, 0.1), Flap(side, 5.0), move |s| { s.of(Surface::Foliage).plate(&[v(0.0, 0.0, -0.14), v(0.42 * side, 0.12, -0.18), v(0.5 * side, 0.02, 0.2), v(0.0, 0.0, 0.24)], HIDE); }); }
            r.team(v(0.0, 0.18, 0.0), Breathe(0.06), |s| { s.ball(v(0.0, 0.4, 0.04), v(0.36, 0.16, 0.4), Vec3::ONE); });
        }
        Kind::Hive => {
            r.body(|s| {
                lump(s, v(0.0, 0.5, 0.0), v(2.5, 0.9, 2.5), HIDE);
                lump(s, v(0.0, 1.5, 0.3), v(1.6, 1.4, 1.6), HIDE);
                s.of(Surface::Tiles).ball(v(0.0, 2.5, 0.5), v(1.1, 0.9, 1.1), SHELL);
                for (a, w) in around(9) {
                    let tall = 1.7 + (a * 3.0).sin() * 0.7;
                    horn(s, w * 2.1 + v(0.0, 0.3, 0.0), w * 2.3 + v(0.0, tall * 0.6, 0.0), w * 1.5 + v(0.0, tall * 1.25, 0.0), 0.2);
                }
                for (_, w) in around(6) {
                    sac(s, w * 1.55 + v(0.0, 1.0, 0.1), 0.27, HEAT);
                }
                s.glow(1.6).ball(v(0.0, 0.8, -1.7), v(0.6, 0.55, 0.4), HEAT);
            });
            r.part(v(0.0, 2.9, 0.5), Breathe(0.1), |s| { s.glow(1.7).ball(v(0.0, 0.2, 0.0), v(0.62, 0.5, 0.62), SAP); });
            r.team(Vec3::ZERO, Still, |s| {
                for (_, w) in around(5) {
                    let side = v(w.z, 0.0, -w.x);
                    s.plate(&[w * 1.45 + v(0.0, 2.0, 0.3) + side * 0.3, w * 1.45 + v(0.0, 2.0, 0.3) - side * 0.3, w * 0.86 + v(0.0, 3.3, 0.5)], Vec3::ONE);
                }
                s.ring(v(0.0, 0.62, 0.0), Vec3::Y, 2.32, 0.09, Vec3::ONE);
            });
        }
        Kind::Sporecap => {
            r.body(|s| { lump(s, v(0.0, 0.1, 0.0), v(0.85, 0.24, 0.85), HIDE); s.of(Surface::Foliage).rod(Vec3::ZERO, v(0.0, 1.0, 0.0), 0.34, 0.2, v(0.5, 0.36, 0.4)); });
            r.part(v(0.0, 1.0, 0.0), Breathe(0.06), |s| {
                s.of(Surface::Tiles).ball(v(0.0, 0.1, 0.0), v(0.86, 0.36, 0.86), SHELL);
                s.glow(1.6).ring(v(0.0, -0.02, 0.0), Vec3::Y, 0.7, 0.05, SAP);
                for (_, w) in around(5) {
                    s.ball(w * 0.5 + v(0.0, 0.36, 0.0), v(0.12, 0.08, 0.12), HEAT);
                }
            });
            r.team(v(0.0, 1.0, 0.0), Breathe(0.06), |s| { s.ring(v(0.0, 0.08, 0.0), Vec3::Y, 0.86, 0.05, Vec3::ONE); });
        }
        Kind::Siphon => {
            r.body(|s| {
                for (_, w) in around(6) {
                    s.of(Surface::Foliage).rod(w * 1.35, w * 0.8 + v(0.0, 1.0, 0.0), 0.2, 0.13, HIDE).rod(w * 0.8 + v(0.0, 1.0, 0.0), w * 0.3 + v(0.0, 1.5, 0.0), 0.13, 0.08, HIDE);
                }
                s.of(Surface::Tiles).ring(v(0.0, 0.3, 0.0), Vec3::Y, 1.0, 0.24, SHELL);
            });
            r.part(v(0.0, 1.1, 0.0), Breathe(0.16), |s| { s.glow(1.6).ball(Vec3::ZERO, v(0.6, 0.5, 0.6), v(0.4, 1.0, 0.4)); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 1.02, 0.0), Vec3::Y, 0.84, 0.07, Vec3::ONE); });
        }
        Kind::Spine => {
            r.body(|s| { lump(s, v(0.0, 0.15, 0.0), v(0.9, 0.3, 0.9), HIDE); s.of(Surface::Foliage).rod(v(0.0, 0.1, 0.2), v(0.0, 1.0, 0.15), 0.36, 0.24, HIDE); });
            r.part(v(0.0, 1.05, 0.1), Gun(-0.3, 0.0), |s| { s.of(Surface::Tiles).ball(Vec3::ZERO, v(0.3, 0.3, 0.42), SHELL); horn(s, v(0.0, 0.1, -0.2), v(0.0, 0.3, -0.7), v(0.0, 0.1, -1.4), 0.14); sac(s, v(0.0, -0.1, -0.34), 0.12, SAP); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.62, 0.17), Vec3::Y, 0.34, 0.05, Vec3::ONE); });
        }
        Kind::Mire => {
            r.body(|s| {
                for (a, w) in around(9) { lump(s, w * 0.86 + v(0.0, 0.08, 0.0), v(0.3, 0.16 + (a * 2.0).sin() * 0.05, 0.26), SHELL); }
                s.plain().rod(v(0.0, 0.03, 0.0), v(0.0, 0.11, 0.0), 0.86, 0.82, v(0.04, 0.05, 0.02)).glow(1.1).ring(v(0.0, 0.11, 0.0), Vec3::Y, 0.74, 0.03, SAP);
                for (x, z, r) in [(0.3, 0.3, 0.09), (-0.4, 0.1, 0.12), (0.1, -0.45, 0.07)] { s.glow(1.8).ball(v(x, 0.12, z), v(r, r * 0.6, r), SAP); }
            });
            // The hands. There are five, and none of them is waving.
            for (i, (a, w)) in around(5).enumerate() { let _ = a; let high = 0.75 + (i as f32 * 2.4).sin() * 0.25; r.part(w * 0.46 + v(0.0, 0.05, 0.0), Tail(i as f32 * 0.21, 0.12), move |s| {
                let top = v(w.x * 0.1, high, w.z * 0.1);
                s.plain().rod(Vec3::ZERO, top * 0.55 + w * 0.09, 0.09, 0.065, HIDE).rod(top * 0.55 + w * 0.09, top, 0.065, 0.06, HIDE).ball(top, v(0.09, 0.08, 0.09), HIDE);
                for f in 0..4 { let t = f as f32 * 0.6 - 0.9; let d = Quat::from_rotation_y(t) * -w; s.plain().rod(top, top + d * 0.11 + Vec3::Y * 0.1, 0.028, 0.022, HIDE).rod(top + d * 0.11 + Vec3::Y * 0.1, top + d * 0.2 + Vec3::Y * 0.03, 0.022, 0.005, BONE); }
            }); }
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.16, 0.0), Vec3::Y, 0.88, 0.05, Vec3::ONE); });
        }
        other => {
            // The other growths: the same roots, each with its own thing on top.
            r.body(move |s| {
                lump(s, v(0.0, 0.25, 0.0), v(1.45, 0.42, 1.45), HIDE);
                for (a, w) in around(6) {
                    s.of(Surface::Foliage).rod(w * 1.4, w * 0.7 + v(0.0, 0.7 + (a * 2.0).sin() * 0.15, 0.0), 0.16, 0.1, SHELL);
                }
                match other {
                    Kind::Den => {
                        lump(s, v(0.0, 0.7, 0.2), v(1.0, 0.8, 0.9), HIDE);
                        s.plain().ball(v(0.0, 0.6, -0.6), v(0.5, 0.45, 0.3), SOOT).glow(1.5).ball(v(0.0, 0.5, -0.76), v(0.34, 0.26, 0.2), HEAT);
                        for i in 0..5 {
                            let x = i as f32 * 0.22 - 0.44;
                            horn(s, v(x, 1.05 - x * x, -0.72), v(x, 0.9 - x * x, -0.9), v(x, 0.66 - x * x, -0.94), 0.06);
                        }
                    }
                    Kind::Vat => {
                        s.of(Surface::Tiles).rod(v(0.0, 0.3, 0.0), v(0.0, 1.3, 0.0), 0.8, 1.0, SHELL);
                        s.glow(1.5).ball(v(0.0, 1.28, 0.0), v(0.86, 0.12, 0.86), SAP);
                        for (_, w) in around(3) {
                            horn(s, w * 0.95 + v(0.0, 0.8, 0.0), w * 1.2 + v(0.0, 1.5, 0.0), w * 0.6 + v(0.0, 2.1, 0.0), 0.12);
                        }
                    }
                    Kind::Pit => {
                        s.of(Surface::Tiles).ring(v(0.0, 0.6, 0.0), Vec3::Y, 0.9, 0.3, SHELL).glow(1.7).ball(v(0.0, 0.62, 0.0), v(0.72, 0.1, 0.72), SAP);
                        for (_, w) in around(8) {
                            horn(s, w * 1.0 + v(0.0, 0.8, 0.0), w * 1.12 + v(0.0, 1.1, 0.0), w * 0.86 + v(0.0, 1.4, 0.0), 0.09);
                        }
                    }
                    Kind::Thicket => {
                        for i in 0..11 {
                            let a = i as f32 * 2.4;
                            let w = v(a.sin(), 0.0, a.cos()) * (0.2 + i as f32 * 0.09);
                            horn(s, w + v(0.0, 0.4, 0.0), w * 1.15 + v(0.0, 1.3, 0.0), w * 1.5 + v(0.0, 2.2 - i as f32 * 0.07, 0.0), 0.1);
                        }
                        sac(s, v(0.0, 0.7, 0.0), 0.4, HEAT);
                    }
                    Kind::Mantle => {
                        s.of(Surface::Tiles).both(|s| { s.ball(v(0.6, 0.9, 0.0), v(0.4, 0.8, 1.0), SHELL); horn(s, v(0.6, 1.5, -0.6), v(0.75, 2.0, -1.0), v(0.3, 1.2, -1.5), 0.13); });
                        s.glow(1.5).ball(v(0.0, 0.8, 0.0), v(0.3, 0.6, 0.8), HEAT);
                    }
                    Kind::Aerie => {
                        s.of(Surface::Foliage).rod(v(0.0, 0.3, 0.0), v(0.0, 2.2, 0.0), 0.5, 0.26, HIDE);
                        for (i, (_, w)) in around(5).enumerate() {
                            let y = 1.0 + i as f32 * 0.28;
                            s.of(Surface::Foliage).rod(v(0.0, y, 0.0), w * 0.9 + v(0.0, y + 0.3, 0.0), 0.12, 0.06, HIDE);
                            sac(s, w * 0.95 + v(0.0, y + 0.2, 0.0), 0.2, SAP);
                        }
                        s.of(Surface::Tiles).ball(v(0.0, 2.3, 0.0), v(0.5, 0.3, 0.5), SHELL);
                    }
                    _ => {
                        // ELDER ROOT
                        s.of(Surface::Tiles).rod(v(0.0, 0.2, 0.0), v(0.1, 1.6, 0.1), 0.7, 0.4, SHELL).rod(v(0.1, 1.6, 0.1), v(-0.1, 2.5, 0.0), 0.4, 0.14, SHELL);
                        s.glow(2.0).ball(v(0.0, 1.35, -0.42), v(0.2, 0.3, 0.16), HEAT);
                        for (a, w) in around(5) {
                            horn(s, w * 0.4 + v(0.0, 1.5, 0.0), w * 0.9 + v(0.0, 2.2 + (a * 2.0).cos() * 0.2, 0.0), w * 0.8 + v(0.0, 2.9, 0.0), 0.11);
                        }
                    }
                }
            });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.46, 0.0), Vec3::Y, 1.28, 0.07, Vec3::ONE); });
        }
    }
}

// ---- Lattice ------------------------------------------------------------------------------------

fn shell(s: &mut Sculpt, at: Vec3, r: Vec3) {
    s.of(Surface::Tiles).gem(at, r, PALE);
}
fn light(s: &mut Sculpt, at: Vec3, r: f32) {
    s.glow(2.6).gem(at, v(r, r * 1.3, r), RAY).plain();
}

fn lattice(r: &mut Rig, k: Kind) {
    use Motion::*;
    match k {
        Kind::Mote => {
            r.part(v(0.0, 0.62, 0.0), Float(0.05), |s| {
                s.of(Surface::Tiles).ball(Vec3::ZERO, v(0.22, 0.2, 0.24), PALE).plain().ball(v(0.0, 0.0, -0.1), v(0.14, 0.13, 0.17), GLASS);
                s.glow(3.0).ball(v(0.0, 0.0, -0.25), Vec3::splat(0.05), RAY);
                s.both(|s| { s.of(Surface::Tiles).rod(v(0.2, -0.02, 0.0), v(0.36, -0.22, -0.2), 0.035, 0.02, GOLD); });
            });
            r.team(v(0.0, 0.62, 0.0), Float(0.05), |s| { s.ring(v(0.0, 0.0, 0.05), v(0.3, 1.0, 0.0), 0.29, 0.03, Vec3::ONE); });
        }
        Kind::Sentinel => {
            r.legs(0.17, 0.66, 0.06, (PALE, GLASS)).body(|s| {
                s.of(Surface::Tiles).rod(v(0.0, 0.62, 0.0), v(0.0, 1.06, -0.02), 0.13, 0.3, PALE);
            });
            r.hinge(v(0.0, 1.14, -0.04), Look(0.8), |s| {
                s.plain().ball(v(0.0, 1.26, -0.06), v(0.12, 0.17, 0.14), GLASS).glow(2.8).block(v(0.0, 1.28, -0.19), v(0.03, 0.16, 0.03), RAY);
                s.of(Surface::Tiles).plate(&[v(-0.03, 1.4, 0.02), v(0.03, 1.4, 0.02), v(0.0, 1.72, 0.2)], GOLD);
            });
            r.pair(v(0.3, 1.0, -0.05), by_turns(v(1.3, -0.5, 0.0), v(-0.55, 0.75, 0.0), 0.2, 0.35), |s| {
                s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.12, -0.24, -0.14), 0.07, 0.05, PALE).glow(2.6).plate(&[v(0.12, -0.2, -0.14), v(0.16, -0.3, -0.3), v(0.1, -0.1, -0.95)], RAY);
            });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.gem(v(0.36, 1.12, 0.0), v(0.15, 0.13, 0.2), Vec3::ONE); }).block(v(0.0, 0.84, -0.2), v(0.12, 0.26, 0.03), Vec3::ONE); });
        }
        Kind::Glint => {
            r.legs(0.14, 0.6, 0.05, (GOLD, GLASS)).body(|s| {
                s.of(Surface::Tiles).rod(v(0.0, 0.58, 0.0), v(0.0, 0.98, 0.0), 0.1, 0.22, GOLD).plain().ball(v(0.0, 1.14, -0.04), v(0.11, 0.15, 0.13), GLASS);
                s.glow(2.4).block(v(0.0, 1.15, -0.17), v(0.14, 0.03, 0.03), RAY);
            });
            r.pair(v(0.0, 0.92, 0.0), |side| Gun(0.26, side), |s| { s.of(Surface::Tiles).rod(v(0.26, 0.0, 0.1), v(0.28, 0.0, -0.42), 0.06, 0.09, PALE).glow(3.0).ball(v(0.28, 0.0, -0.46), Vec3::splat(0.07), v(0.55, 1.0, 0.8)); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.gem(v(0.26, 1.06, 0.02), v(0.12, 0.1, 0.16), Vec3::ONE); }).block(v(0.0, 0.78, -0.15), v(0.1, 0.2, 0.03), Vec3::ONE); });
        }
        Kind::Prism => {
            r.stilts(Stilts { angle: 0.75, hip: (0.24, 0.62), knee: (0.6, 0.82), foot: 0.82, thick: 0.07, tip: 0.25, step: 0.2, paint: (PALE, GLASS) });
            r.body(|s| { shell(s, v(0.0, 0.72, 0.08), v(0.34, 0.24, 0.5)); light(s, v(0.0, 0.74, 0.34), 0.12); });
            r.part(v(0.0, 0.98, 0.0), Gun(0.26, 0.0), |s| { s.of(Surface::Tiles).both(|s| { s.block(v(0.1, 0.0, -0.1), v(0.06, 0.12, 0.7), PALE); }).glow(2.8).gem(v(0.0, 0.0, -0.36), v(0.07, 0.07, 0.24), RAY); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.1, 0.95, -0.2), v(0.36, 0.78, 0.05), v(0.12, 0.9, 0.5)], Vec3::ONE); }); });
        }
        Kind::Warden => {
            r.part(v(0.0, 0.3, 0.0), Float(0.06), |s| {
                s.of(Surface::Tiles).rod(v(0.0, 0.0, 0.0), v(0.0, 0.7, 0.0), 0.32, 0.12, PALE).plain().ball(v(0.0, 0.88, -0.02), v(0.13, 0.17, 0.14), GLASS);
                s.glow(2.6).ball(v(0.0, 0.9, -0.14), v(0.06, 0.06, 0.04), v(1.0, 0.85, 0.4)).ball(v(0.0, 0.35, -0.24), v(0.07, 0.1, 0.05), v(1.0, 0.85, 0.4));
            });
            r.part(v(0.0, 0.95, 0.12), Spin(0.9), |s| { s.of(Surface::Tiles).ring(v(0.0, 0.0, 0.0), Vec3::Y, 0.4, 0.03, GOLD); for (_, w) in around(3) { light(s, w * 0.4, 0.07); } });
            r.team(v(0.0, 0.3, 0.0), Float(0.06), |s| { s.both(|s| { s.gem(v(0.22, 0.62, 0.0), v(0.13, 0.1, 0.18), Vec3::ONE); }).ring(v(0.0, 0.05, 0.0), Vec3::Y, 0.32, 0.035, Vec3::ONE); });
        }
        Kind::Shade => {
            r.part(v(0.0, 0.2, 0.0), Float(0.05), |s| {
                s.plain().rod(v(0.0, 0.0, 0.16), v(0.0, 0.8, 0.0), 0.04, 0.24, GLASS).ball(v(0.0, 0.96, -0.06), v(0.13, 0.17, 0.15), GLASS).both(|s| { s.plate(&[v(0.2, 0.86, 0.0), v(0.3, 0.3, 0.2), v(0.1, -0.06, 0.4), v(0.05, 0.7, 0.2)], v(0.08, 0.06, 0.14)); });
                s.glow(2.8).both(|s| { s.block(v(0.05, 0.98, -0.2), v(0.06, 0.025, 0.02), v(0.8, 0.45, 1.0)); });
            });
            r.pair(v(0.26, 0.8, -0.05), by_turns(v(0.5, -0.9, 0.0), v(-0.2, 1.1, 0.0), 0.3, 0.12), |s| { s.glow(2.8).plate(&[Vec3::ZERO, v(0.1, -0.08, -0.2), v(-0.06, 0.06, -1.0)], v(0.7, 0.35, 1.0)); });
            r.team(v(0.0, 0.2, 0.0), Float(0.05), |s| { s.both(|s| { s.gem(v(0.24, 0.84, 0.0), v(0.1, 0.09, 0.14), Vec3::ONE); }); });
        }
        Kind::Maul => {
            r.stilts(Stilts { angle: 0.78, hip: (0.42, 0.85), knee: (0.95, 1.08), foot: 1.05, thick: 0.15, tip: 0.75, step: 0.3, paint: (PALE, GOLD) });
            r.body(|s| { s.of(Surface::Tiles).ball(v(0.0, 1.0, 0.0), v(0.6, 0.42, 0.66), PALE).plain().ball(v(0.0, 1.12, -0.44), v(0.3, 0.2, 0.26), GLASS); s.glow(2.6).ball(v(0.0, 1.14, -0.66), v(0.16, 0.05, 0.05), RAY); });
            r.part(v(0.0, 1.28, 0.05), Gun(0.34, 0.0), |s| { s.both(|s| { s.of(Surface::Tiles).block(v(0.52, 0.0, -0.1), v(0.26, 0.34, 1.0), PALE).plain().rod(v(0.52, 0.0, -0.6), v(0.52, 0.0, -0.86), 0.14, 0.17, GLASS).glow(3.0).ball(v(0.52, 0.0, -0.84), v(0.12, 0.12, 0.06), RAY); }); });
            r.team(Vec3::ZERO, Still, |s| { s.gem(v(0.0, 1.42, 0.12), v(0.34, 0.14, 0.42), Vec3::ONE); });
            r.team(v(0.0, 1.28, 0.05), Gun(0.34, 0.0), |s| { s.both(|s| { s.block(v(0.52, 0.18, 0.0), v(0.2, 0.04, 0.6), Vec3::ONE); }); });
        }
        Kind::Arc => {
            r.stilts(Stilts { angle: 0.72, hip: (0.34, 2.05), knee: (1.0, 2.55), foot: 1.3, thick: 0.09, tip: 0.3, step: 0.5, paint: (PALE, GOLD) });
            r.body(|s| { shell(s, v(0.0, 2.15, 0.1), v(0.42, 0.34, 0.7)); s.plain().ball(v(0.0, 2.1, -0.4), v(0.2, 0.17, 0.24), GLASS); light(s, v(0.0, 2.44, 0.3), 0.14); });
            r.part(v(0.0, 2.2, -0.1), Gun(0.12, 0.0), |s| { s.both(|s| { s.of(Surface::Tiles).rod(v(0.36, 0.0, 0.2), v(0.42, 0.02, -0.6), 0.09, 0.05, GOLD).glow(3.0).ball(v(0.42, 0.02, -0.64), Vec3::splat(0.1), v(1.0, 0.5, 0.25)); }); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.08, 2.5, -0.2), v(0.44, 2.22, 0.1), v(0.1, 2.44, 0.8)], Vec3::ONE); }); });
        }
        Kind::Lens => {
            r.part(Vec3::ZERO, Spin(1.1), |s| { s.of(Surface::Tiles).ring(Vec3::ZERO, v(0.2, 1.0, 0.0), 0.34, 0.035, PALE).glow(2.4).ball(Vec3::ZERO, v(0.17, 0.05, 0.17), RAY); });
            r.team(Vec3::ZERO, Spin(-0.8), |s| { s.ring(Vec3::ZERO, v(-0.4, 1.0, 0.2), 0.24, 0.03, Vec3::ONE); });
        }
        Kind::Halo => {
            r.part(Vec3::ZERO, Spin(1.4), |s| {
                s.of(Surface::Tiles).ring(Vec3::ZERO, Vec3::Y, 0.78, 0.11, PALE);
                for (_, w) in around(6) {
                    s.of(Surface::Tiles).gem(w * 0.92, v(0.14, 0.1, 0.14), GOLD);
                }
            });
            r.body(|s| { s.plain().ball(Vec3::ZERO, v(0.32, 0.2, 0.34), GLASS).glow(2.8).ball(v(0.0, -0.04, 0.0), v(0.2, 0.2, 0.2), RAY); s.both(|s| { s.of(Surface::Tiles).rod(v(0.2, 0.0, 0.0), v(0.72, 0.0, 0.0), 0.05, 0.05, PALE); }); });
            r.team(Vec3::ZERO, Spin(1.4), |s| { s.ring(v(0.0, 0.08, 0.0), Vec3::Y, 0.76, 0.05, Vec3::ONE); });
        }
        Kind::Chorus => {
            for (i, (x, z)) in [(0.0, -0.22), (0.22, 0.16), (-0.22, 0.16)].into_iter().enumerate() {
                r.part(v(x, 0.34 + i as f32 * 0.05, z), Float(0.09 + i as f32 * 0.02), move |s| {
                    s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.0, 0.5, 0.0), 0.16, 0.06, PALE).plain().ball(v(0.0, 0.62, 0.0), v(0.09, 0.12, 0.1), GLASS).glow(2.8).ball(v(0.0, 0.63, -0.08), v(0.05, 0.02, 0.03), v(0.8, 0.5, 1.0));
                });
            }
            r.part(v(0.0, 1.25, 0.0), Spin(2.0), |s| { s.glow(2.0).ring(Vec3::ZERO, Vec3::Y, 0.24, 0.025, v(0.8, 0.5, 1.0)); });
            r.team(v(0.0, 0.4, 0.0), Float(0.07), |s| { s.ring(Vec3::ZERO, Vec3::Y, 0.36, 0.035, Vec3::ONE); });
        }
        Kind::Cathedral => {
            r.body(|s| {
                shell(s, v(0.0, 0.0, 0.0), v(0.66, 0.6, 1.9));
                s.of(Surface::Tiles).both(|s| {
                    s.plate(&[v(0.4, 0.0, -0.8), v(1.5, -0.1, 0.3), v(1.25, -0.05, 1.2), v(0.4, 0.05, 1.1)], PALE).gem(v(1.36, -0.05, 0.5), v(0.18, 0.18, 0.8), GOLD);
                    for i in 0..3 {
                        s.of(Surface::Tiles).gem(v(0.36, 0.36, -0.5 + i as f32 * 0.55), v(0.12, 0.75 - i as f32 * 0.1, 0.14), PALE);
                    }
                });
                s.of(Surface::Tiles).gem(v(0.0, 0.7, 0.2), v(0.18, 1.1, 0.24), GOLD);
                light(s, v(0.0, -0.4, 0.2), 0.32);
                s.glow(2.2).both(|s| { s.block(v(0.5, 0.06, 0.2), v(0.03, 0.06, 1.3), RAY); }).ball(v(0.0, 0.06, -1.5), v(0.1, 0.1, 0.2), RAY);
            });
            r.part(v(0.0, 0.75, 0.2), Spin(0.5), |s| { s.glow(1.6).ring(Vec3::ZERO, Vec3::Y, 0.7, 0.03, v(1.0, 0.85, 0.4)); });
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.plate(&[v(0.9, 0.0, -0.3), v(1.52, -0.06, 0.3), v(1.27, 0.0, 1.22), v(0.9, 0.04, 1.14)], Vec3::ONE); }); });
        }
        Kind::Facet => {
            r.stilts(Stilts { angle: 0.9, hip: (0.12, 0.6), knee: (0.36, 0.72), foot: 0.4, thick: 0.045, tip: 0.2, step: 0.3, paint: (GOLD, GLASS) });
            // Two halves that do not quite touch; the light in between is the third.
            for side in [1.0, -1.0f32] {
                r.part(v(0.02 * side, 0.92, 0.0), Arm(self::Arm { side, turns: true, back: v(0.0, -0.2, 0.25), blow: v(0.0, 0.25, -0.3), thrust: 0.12, swing: 0.06 }), move |s| {
                    s.of(Surface::Tiles).plate(&[v(0.03 * side, 0.46, 0.0), v(0.03 * side, 0.02, -0.34), v(0.3 * side, 0.04, 0.0)], PALE).plate(&[v(0.03 * side, 0.46, 0.0), v(0.3 * side, 0.04, 0.0), v(0.03 * side, 0.02, 0.3)], PALE * 0.8).plate(&[v(0.03 * side, -0.4, 0.0), v(0.3 * side, 0.04, 0.0), v(0.03 * side, 0.02, -0.34)], GOLD).plate(&[v(0.03 * side, -0.4, 0.0), v(0.03 * side, 0.02, 0.3), v(0.3 * side, 0.04, 0.0)], GLASS);
                    s.glow(2.4).rod(v(0.3 * side, 0.04, 0.0), v(0.04 * side, 0.02, -0.34), 0.014, 0.014, RAY).ball(v(0.12 * side, 0.12, -0.24), Vec3::splat(0.035), RAY);
                });
                r.team(v(0.02 * side, 0.92, 0.0), Arm(self::Arm { side, turns: true, back: v(0.0, -0.2, 0.25), blow: v(0.0, 0.25, -0.3), thrust: 0.12, swing: 0.06 }), move |s| { s.plate(&[v(0.045 * side, 0.4, -0.05), v(0.07 * side, 0.12, -0.27), v(0.22 * side, 0.13, -0.04)], Vec3::ONE).gem(v(0.31 * side, 0.04, 0.0), v(0.06, 0.09, 0.09), Vec3::ONE); });
            }
            r.part(v(0.0, 0.94, 0.0), Breathe(0.2), |s| { s.glow(3.0).gem(Vec3::ZERO, v(0.05, 0.36, 0.22), v(0.6, 1.0, 0.95)); });
        }
        Kind::Shard => {
            r.stilts(Stilts { angle: 0.9, hip: (0.07, 0.36), knee: (0.24, 0.46), foot: 0.26, thick: 0.03, tip: 0.2, step: 0.2, paint: (GOLD, GLASS) });
            r.part(v(0.0, 0.56, 0.0), Float(0.03), |s| { s.of(Surface::Tiles).plate(&[v(0.0, 0.32, 0.0), v(-0.02, 0.0, -0.24), v(0.18, 0.02, 0.02)], PALE).plate(&[v(0.0, 0.32, 0.0), v(0.18, 0.02, 0.02), v(0.0, 0.0, 0.2)], PALE * 0.8).plate(&[v(0.0, -0.26, 0.0), v(0.18, 0.02, 0.02), v(-0.02, 0.0, -0.24)], GOLD); s.glow(2.6).plate(&[v(0.0, 0.32, 0.0), v(0.0, 0.0, 0.2), v(0.0, -0.26, 0.0), v(-0.02, 0.0, -0.24)], RAY); });
            r.team(v(0.0, 0.56, 0.0), Float(0.03), |s| { s.plate(&[v(0.01, 0.27, -0.03), v(0.03, 0.06, -0.19), v(0.13, 0.08, -0.01)], Vec3::ONE).ball(v(0.17, 0.02, 0.02), Vec3::splat(0.045), Vec3::ONE); });
        }
        Kind::Pendulum => {
            r.stilts(Stilts { angle: 0.7, hip: (0.22, 1.95), knee: (0.62, 1.7), foot: 0.82, thick: 0.09, tip: 0.4, step: 0.34, paint: (PALE, GOLD) });
            r.body(|s| {
                shell(s, v(0.0, 2.02, 0.0), v(0.34, 0.2, 0.34));
                s.of(Surface::Tiles).both(|s| { s.plate(&[v(0.16, 2.12, -0.1), v(0.44, 2.4, 0.02), v(0.2, 2.14, 0.2)], GOLD); }).rod(v(0.0, 2.2, 0.0), v(0.0, 2.5, 0.06), 0.06, 0.01, GOLD);
                s.plain().ball(v(0.0, 2.04, -0.26), v(0.16, 0.11, 0.14), GLASS).glow(2.8).block(v(0.0, 2.05, -0.39), v(0.16, 0.025, 0.03), RAY);
                // The scale it swings along.
                s.of(Surface::Tiles).both(|s| { for i in 0..4 { let a = 0.2 + i as f32 * 0.22; s.block(v(a.sin() * 0.72, 1.95 - a.cos() * 1.3, 0.34), v(0.03, 0.09, 0.03), GOLD); } });
            });
            r.part(v(0.0, 1.9, 0.0), Hang(3.2), |s| {
                s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.0, -0.85, 0.0), 0.03, 0.025, GOLD).ring(v(0.0, -1.08, 0.0), Vec3::Z, 0.27, 0.05, PALE).plain().ball(v(0.0, -1.08, 0.0), v(0.2, 0.2, 0.1), GLASS).glow(3.2).ball(v(0.0, -1.08, 0.0), v(0.12, 0.12, 0.12), v(0.75, 0.6, 1.0)).gem(v(0.0, -1.42, 0.0), v(0.05, 0.12, 0.05), RAY);
            });
            r.team(v(0.0, 1.9, 0.0), Hang(3.2), |s| { s.ring(v(0.0, -1.08, 0.0), Vec3::Z, 0.2, 0.03, Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.gem(v(0.0, 2.2, 0.04), v(0.24, 0.09, 0.26), Vec3::ONE); });
        }
        Kind::Parallax => {
            r.legs(0.12, 0.62, 0.045, (PALE, GLASS)).body(|s| {
                s.of(Surface::Tiles).rod(v(0.0, 0.6, 0.0), v(0.0, 1.0, 0.0), 0.1, 0.2, PALE).plate(&[v(-0.16, 1.0, 0.1), v(0.16, 1.0, 0.1), v(0.24, 0.2, 0.3), v(0.0, 0.3, 0.26), v(-0.24, 0.2, 0.3)], GLASS);
                // Two faces: one looks at you, one at where it will be.
                s.plain().ball(v(0.0, 1.2, 0.0), v(0.11, 0.17, 0.13), GLASS).glow(2.8).block(v(0.05, 1.22, -0.12), v(0.05, 0.1, 0.03), RAY).block(v(-0.05, 1.22, 0.12), v(0.05, 0.1, 0.03), v(1.0, 0.5, 0.8));
            });
            // Two frames with nothing in them, turning around it.
            for (i, side) in [1.0, -1.0f32].into_iter().enumerate() {
                r.part(v(0.0, 1.02, 0.0), Spin(1.5), move |s| { let c = v(0.62 * side, 0.0, 0.0); let paint = if i == 0 { RAY } else { v(1.0, 0.5, 0.8) }; s.of(Surface::Tiles).block(c + v(0.0, 0.42, 0.0), v(0.05, 0.05, 0.42), GOLD).block(c - v(0.0, 0.42, 0.0), v(0.05, 0.05, 0.42), GOLD).block(c + v(0.0, 0.0, 0.2), v(0.05, 0.84, 0.05), PALE).block(c - v(0.0, 0.0, 0.2), v(0.05, 0.84, 0.05), PALE); s.glow(1.3).block(c, v(0.012, 0.76, 0.34), paint * 0.6); });
                r.team(v(0.0, 1.02, 0.0), Spin(1.5), move |s| { s.gem(v(0.62 * side, 0.5, 0.0), v(0.06, 0.1, 0.1), Vec3::ONE).gem(v(0.62 * side, -0.5, 0.0), v(0.06, 0.1, 0.1), Vec3::ONE); });
            }
            r.team(Vec3::ZERO, Still, |s| { s.both(|s| { s.gem(v(0.22, 1.02, 0.0), v(0.1, 0.09, 0.14), Vec3::ONE); }); });
        }
        Kind::Core => {
            r.body(|s| {
                s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.0, 0.5, 0.0), 2.45, 2.2, PALE).rod(v(0.0, 0.5, 0.0), v(0.0, 0.9, 0.0), 1.7, 1.4, GOLD);
                for (_, w) in around(6) {
                    s.of(Surface::Tiles).rod(w * 2.0 + v(0.0, 0.4, 0.0), w * 1.7 + v(0.0, 2.4, 0.0), 0.24, 0.08, PALE);
                    light(s, w * 1.68 + v(0.0, 2.55, 0.0), 0.13);
                }
                s.glow(1.6).ring(v(0.0, 0.52, 0.0), Vec3::Y, 1.95, 0.05, RAY);
            });
            r.part(v(0.0, 2.3, 0.0), Float(0.14), |s| { shell(s, Vec3::ZERO, v(0.8, 1.35, 0.8)); s.glow(1.5).gem(v(0.0, 0.0, 0.0), v(0.86, 0.5, 0.86), RAY); });
            r.part(v(0.0, 2.3, 0.0), Spin(0.5), |s| { s.of(Surface::Tiles).ring(Vec3::ZERO, v(0.3, 1.0, 0.0), 1.35, 0.07, GOLD); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.3, 0.0), Vec3::Y, 2.36, 0.09, Vec3::ONE); for (_, w) in around(6) { s.gem(w * 1.86 + v(0.0, 1.5, 0.0), v(0.17, 0.4, 0.17), Vec3::ONE); } });
        }
        Kind::Node => {
            r.body(|s| { s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.0, 0.3, 0.0), 0.8, 0.5, PALE); for (_, w) in around(4) { s.rod(w * 0.6 + v(0.0, 0.2, 0.0), w * 0.42 + v(0.0, 0.8, 0.0), 0.08, 0.03, GOLD); } });
            r.part(v(0.0, 1.15, 0.0), Float(0.1), |s| { s.glow(1.9).gem(Vec3::ZERO, v(0.3, 0.62, 0.3), RAY); });
            r.part(v(0.0, 1.1, 0.0), Spin(1.0), |s| { s.of(Surface::Tiles).ring(Vec3::ZERO, v(0.25, 1.0, 0.1), 0.55, 0.045, PALE); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.2, 0.0), Vec3::Y, 0.74, 0.06, Vec3::ONE); });
        }
        Kind::Tap => {
            r.body(|s| {
                for (_, w) in around(4) {
                    let turn = Quat::from_rotation_y(TAU / 8.0);
                    let w = turn * w;
                    s.of(Surface::Tiles).rod(w * 1.4, w * 0.9 + v(0.0, 1.3, 0.0), 0.18, 0.1, PALE).rod(w * 0.9 + v(0.0, 1.3, 0.0), w * 0.35 + v(0.0, 1.8, 0.0), 0.1, 0.04, GOLD);
                }
                s.of(Surface::Tiles).ring(v(0.0, 0.2, 0.0), Vec3::Y, 1.05, 0.14, PALE).glow(1.6).ring(v(0.0, 0.34, 0.0), Vec3::Y, 0.95, 0.04, v(0.4, 1.0, 0.5));
            });
            r.part(v(0.0, 1.2, 0.0), Float(0.16), |s| { s.glow(1.7).gem(Vec3::ZERO, v(0.34, 0.5, 0.34), v(0.4, 1.0, 0.5)); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 1.3, 0.0), Vec3::Y, 0.9, 0.06, Vec3::ONE); });
        }
        Kind::Gate => {
            r.body(|s| {
                s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.0, 0.3, 0.0), 1.45, 1.25, PALE).ring(v(0.0, 1.6, 0.0), Vec3::Z, 1.15, 0.17, PALE);
                s.glow(1.3).rod(v(0.0, 1.6, -0.03), v(0.0, 1.6, 0.03), 1.0, 1.0, RAY * 0.5);
                s.of(Surface::Tiles).both(|s| { s.gem(v(1.2, 1.5, 0.0), v(0.24, 0.9, 0.3), GOLD); }).gem(v(0.0, 2.95, 0.0), v(0.2, 0.44, 0.24), GOLD);
            });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 1.6, -0.14), Vec3::Z, 1.15, 0.07, Vec3::ONE).ring(v(0.0, 0.26, 0.0), Vec3::Y, 1.3, 0.05, Vec3::ONE); });
        }
        Kind::Beamer => {
            r.body(|s| { s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.0, 0.3, 0.0), 0.85, 0.6, PALE).both(|s| { s.rod(v(0.55, 0.2, 0.0), v(0.34, 1.0, 0.0), 0.12, 0.05, GOLD); }); });
            r.part(v(0.0, 1.35, 0.0), Gun(0.16, 0.0), |s| { s.of(Surface::Tiles).ring(Vec3::ZERO, Vec3::Z, 0.34, 0.06, PALE).glow(2.4).gem(Vec3::ZERO, v(0.2, 0.2, 0.36), RAY); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.22, 0.0), Vec3::Y, 0.76, 0.06, Vec3::ONE); });
        }
        Kind::Mirror => {
            r.body(|s| { s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.0, 0.28, 0.0), 0.95, 0.78, PALE).glow(1.4).ring(v(0.0, 0.3, 0.0), Vec3::Y, 0.68, 0.035, RAY); s.of(Surface::Tiles).both(|s| { s.rod(v(0.66, 0.25, 0.0), v(0.74, 1.35, 0.0), 0.09, 0.05, GOLD).ball(v(0.74, 1.38, 0.0), Vec3::splat(0.09), GOLD); }); });
            r.part(v(0.0, 1.36, 0.0), Tail(0.2, 0.12), |s| { s.of(Surface::Tiles).ring(Vec3::ZERO, Vec3::Z, 0.64, 0.075, PALE).plain().ball(v(0.0, 0.0, 0.02), v(0.6, 0.6, 0.04), GLASS).glow(1.1).ball(v(0.0, 0.0, -0.02), v(0.56, 0.56, 0.02), v(0.5, 0.75, 0.95)).glow(2.4).block_at(Transform::from_xyz(-0.12, 0.12, -0.045).with_rotation(Quat::from_rotation_z(-0.7)), v(0.04, 0.7, 0.01), v(0.9, 1.0, 1.0)); for (_, w) in around(6) { let w = v(w.x, w.z, 0.0); s.of(Surface::Tiles).rod(w * 0.68, w * 0.9, 0.05, 0.005, GOLD); } });
            r.team(v(0.0, 1.36, 0.0), Tail(0.2, 0.12), |s| { s.ring(v(0.0, 0.0, -0.03), Vec3::Z, 0.63, 0.04, Vec3::ONE); });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.2, 0.0), Vec3::Y, 0.86, 0.05, Vec3::ONE); });
        }
        other => {
            // The other workshops: the same foot, each with its own thing floating over it.
            r.body(move |s| {
                s.of(Surface::Tiles).rod(Vec3::ZERO, v(0.0, 0.35, 0.0), 1.45, 1.2, PALE).glow(1.4).ring(v(0.0, 0.37, 0.0), Vec3::Y, 1.1, 0.04, RAY);
                for (_, w) in around(if other == Kind::Obelisk { 4 } else { 3 }) {
                    s.of(Surface::Tiles).rod(w * 1.1 + v(0.0, 0.3, 0.0), w * 0.8 + v(0.0, if other == Kind::Loom { 1.9 } else { 1.2 }, 0.0), 0.16, 0.05, GOLD);
                }
            });
            r.part(v(0.0, 1.5, 0.0), Float(0.12), move |s| match other {
                Kind::Archive => {
                    for i in 0..3 {
                        s.of(Surface::Tiles).block_at(Transform::from_xyz(0.0, i as f32 * 0.42 - 0.4, 0.0).with_rotation(Quat::from_rotation_y(i as f32 * 0.5)), v(1.0, 0.28, 1.0), PALE).glow(1.6).block_at(Transform::from_xyz(0.0, i as f32 * 0.42 - 0.2, 0.0), v(0.6, 0.05, 0.6), RAY);
                    }
                }
                Kind::Focus => { s.of(Surface::Tiles).ring(Vec3::ZERO, Vec3::Z, 0.75, 0.09, PALE).glow(1.8).gem(Vec3::ZERO, v(0.4, 0.4, 0.4), RAY); }
                Kind::Veil => { s.plain().gem(Vec3::ZERO, v(0.6, 1.1, 0.6), GLASS).glow(2.0).ring(Vec3::ZERO, Vec3::Y, 0.66, 0.05, v(0.8, 0.45, 1.0)); }
                Kind::Loom => { s.of(Surface::Tiles).both(|s| { s.block(v(0.5, 0.1, 0.0), v(0.12, 1.2, 0.9), PALE); }).glow(1.8); for i in 0..5 { s.block(v(0.0, i as f32 * 0.22 - 0.35, 0.0), v(0.9, 0.025, 0.05), RAY); } }
                Kind::Crucible => { s.of(Surface::Tiles).rod(v(0.0, -0.5, 0.0), v(0.0, 0.2, 0.0), 0.3, 0.8, PALE).glow(2.0).ball(v(0.0, 0.2, 0.0), v(0.7, 0.14, 0.7), v(1.0, 0.55, 0.25)); }
                Kind::Spire => { s.of(Surface::Tiles).gem(v(0.0, 0.5, 0.0), v(0.36, 1.7, 0.36), PALE).glow(1.8).ring(v(0.0, 0.3, 0.0), Vec3::Y, 0.6, 0.05, RAY).ring(v(0.0, 0.9, 0.0), Vec3::Y, 0.42, 0.04, RAY); }
                _ => { s.plain().block(v(0.0, 0.4, 0.0), v(0.5, 2.2, 0.5), GLASS).glow(1.8).block(v(0.0, 0.4, 0.0), v(0.53, 0.06, 0.53), v(1.0, 0.85, 0.4)).block(v(0.0, 1.0, 0.0), v(0.53, 0.06, 0.53), v(1.0, 0.85, 0.4)); }
            });
            r.team(Vec3::ZERO, Still, |s| { s.ring(v(0.0, 0.26, 0.0), Vec3::Y, 1.32, 0.07, Vec3::ONE); });
        }
    }
}

// ---- The land and what lives in it ---------------------------------------------------------------

fn wild(r: &mut Rig, k: Kind) {
    use Motion::*;
    match k {
        Kind::Ore => {
            r.body(|s| {
                s.of(Surface::Stone).ball(v(0.0, 0.05, 0.0), v(0.55, 0.22, 0.55), STONE);
                for (x, z, h, lean) in [(0.0, 0.0, 0.95, 0.1), (0.24, 0.12, 0.6, 0.4), (-0.22, 0.14, 0.7, -0.35), (0.06, -0.24, 0.52, 0.2), (-0.16, -0.2, 0.42, -0.5)] {
                    let turn = Quat::from_rotation_z(-lean) * Quat::from_rotation_x(z * 1.2);
                    let was = s.at;
                    s.at = was * Transform::from_xyz(x, 0.1, z).with_rotation(turn);
                    s.of(Surface::Tiles).gem(v(0.0, h * 0.4, 0.0), v(0.17, h * 0.62, 0.17), v(0.16, 0.38, 0.62)).glow(1.1).gem(v(0.0, h * 0.5, 0.0), v(0.1, h * 0.5, 0.18), v(0.25, 0.6, 1.0));
                    s.at = was;
                }
            });
        }
        Kind::Vent => {
            r.body(|s| {
                for (a, w) in around(9) {
                    s.of(Surface::Stone).ball(w * (1.15 + (a * 3.0).sin() * 0.12) + v(0.0, 0.1, 0.0), v(0.42, 0.34 + (a * 2.0).cos() * 0.1, 0.42), STONE);
                }
                s.glow(1.5).ball(v(0.0, 0.04, 0.0), v(0.85, 0.1, 0.85), v(0.3, 1.0, 0.4));
            });
        }
        Kind::Wreck => {
            r.body(|s| {
                s.of(Surface::Grime).block_at(Transform::from_xyz(0.1, 0.18, 0.0).with_rotation(Quat::from_euler(EulerRot::XYZ, 0.3, 0.5, 0.2)), v(0.7, 0.3, 0.5), SOOT).block_at(Transform::from_xyz(-0.3, 0.12, 0.25).with_rotation(Quat::from_euler(EulerRot::XYZ, 0.1, 1.2, 0.6)), v(0.5, 0.14, 0.3), IRON).rod(v(0.0, 0.2, -0.2), v(0.4, 0.62, -0.4), 0.05, 0.04, IRON);
                s.glow(1.3).ball(v(0.05, 0.22, 0.05), v(0.14, 0.08, 0.12), EMBER);
            });
        }
        Kind::Husk => {
            r.legs(0.26, 0.6, 0.13, (STONE, STONE)).body(|s| {
                s.of(Surface::Stone).ball(v(0.0, 0.95, 0.0), v(0.5, 0.46, 0.4), STONE);
                s.glow(2.0).block(v(0.0, 1.0, -0.36), v(0.4, 0.05, 0.1), EMBER).block(v(0.1, 0.85, -0.36), v(0.05, 0.3, 0.1), EMBER);
            });
            r.hinge(v(0.0, 1.24, -0.1), Look(0.7), |s| { s.of(Surface::Stone).ball(v(0.0, 1.36, -0.16), v(0.22, 0.2, 0.22), STONE).glow(2.0).both(|s| { s.ball(v(0.08, 1.38, -0.36), Vec3::splat(0.04), EMBER); }); });
            r.pair(v(0.48, 1.1, 0.0), by_turns(v(1.7, 0.0, 0.0), v(0.5, 0.35, 0.0), 0.2, 0.45), |s| { s.of(Surface::Stone).rod(Vec3::ZERO, v(0.14, -0.5, -0.2), 0.14, 0.12, STONE).ball(v(0.14, -0.58, -0.24), Vec3::splat(0.22), STONE); });
        }
        Kind::Broodling => {
            r.body(|s| { s.of(Surface::Stone).ball(Vec3::ZERO, v(0.16, 0.16, 0.4), STONE).glow(1.8).ball(v(0.0, -0.03, 0.18), v(0.12, 0.12, 0.2), EMBER).both(|s| { s.ball(v(0.07, 0.06, -0.38), Vec3::splat(0.04), EMBER); }); });
            for side in [-1.0, 1.0f32] {
                r.part(v(0.1 * side, 0.05, 0.0), Flap(side, 9.0), move |s| { s.of(Surface::Fabric).plate(&[v(0.0, 0.0, -0.3), v(0.9 * side, 0.1, -0.5), v(0.75 * side, 0.05, 0.4), v(0.0, 0.0, 0.3)], v(0.3, 0.24, 0.2)); });
            }
        }
        Kind::Colossus => {
            r.legs(0.7, 1.6, 0.34, (STONE, STONE)).body(|s| {
                s.of(Surface::Stone).ball(v(0.0, 2.5, 0.0), v(1.3, 1.2, 1.0), STONE).both(|s| { s.ball(v(1.2, 3.1, 0.0), v(0.6, 0.5, 0.6), STONE); });
                s.glow(2.2).block(v(0.0, 2.6, -0.95), v(0.9, 0.1, 0.12), EMBER).block(v(0.24, 2.2, -0.9), v(0.1, 0.8, 0.12), EMBER).block(v(-0.4, 2.9, -0.8), v(0.1, 0.5, 0.12), EMBER);
            });
            r.hinge(v(0.0, 3.3, -0.3), Look(0.5), |s| {
                s.of(Surface::Stone).ball(v(0.0, 3.5, -0.5), v(0.5, 0.46, 0.5), STONE).glow(2.2).both(|s| { s.ball(v(0.18, 3.55, -0.94), Vec3::splat(0.08), EMBER); });
                for (a, w) in around(5) {
                    s.of(Surface::Stone).gem(w * 0.42 + v(0.0, 4.05, -0.4), v(0.14, 0.5 + (a * 2.0).cos() * 0.12, 0.14), v(0.1, 0.09, 0.09));
                }
            });
            r.pair(v(1.4, 3.0, 0.0), both(v(2.1, 0.0, 0.0), v(0.35, 0.2, 0.0), 0.3), |s| { s.of(Surface::Stone).rod(Vec3::ZERO, v(0.3, -1.3, -0.5), 0.36, 0.34, STONE).ball(v(0.3, -1.6, -0.6), Vec3::splat(0.6), STONE).glow(1.8).ball(v(0.3, -1.6, -1.08), v(0.2, 0.2, 0.16), EMBER); });
        }
        _ => {
            // CRAWLER
            r.crawl(3, 0.26, 0.24, 0.5, 0.05, STONE).body(|s| {
                s.of(Surface::Stone).ball(v(0.0, 0.34, 0.06), v(0.26, 0.18, 0.4), STONE);
                s.glow(2.0).block(v(0.0, 0.5, 0.05), v(0.05, 0.05, 0.4), EMBER).both(|s| { s.ball(v(0.09, 0.38, -0.32), Vec3::splat(0.035), EMBER); });
            });
            r.pair(v(0.1, 0.32, -0.3), both(v(0.3, -0.7, 0.0), v(-0.2, 0.35, 0.0), 0.1), |s| { s.of(Surface::Stone).rod(Vec3::ZERO, v(0.08, 0.0, -0.24), 0.06, 0.05, STONE).rod(v(0.08, 0.0, -0.24), v(-0.06, 0.0, -0.4), 0.05, 0.01, STONE); });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_a_shape_and_wears_its_color() {
        for k in Kind::ALL {
            let p = parts(*k);
            assert!(!p.is_empty(), "{k:?}");
            if k.def().people != People::Wild && *k != Kind::Egg {
                assert!(p.iter().any(|p| p.team), "{k:?} shows no color");
            }
        }
    }
}
