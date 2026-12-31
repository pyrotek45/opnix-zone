//! How anybody who goes on two legs holds themself: walking, with a gun, with a blade, down, being helped up,
//! falling. Only sums: the trunk is set first, then what is held is put where it belongs before it, and hands
//! and feet are brought to it last. So no palm is ever beside its grip and no sole beside the ground.
//!
//! Everything here is as the body sees it: +X is its right, -Z ahead, and the ground it stands on is at nought.

use super::treads::Tread;
use crate::{
    data::{blades::{BladeKind, Path}, bodies::{self, Body, Stance, bend, man::*}, guns::{Gun, GunKind}, rig::{self, Limb}},
    client::props,
};
use bevy::prelude::*;
use oz_core::{model::{Anim, part_points}, noise::smooth, swing::DRAWS};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How large a gun is in the hands of somebody of 1.8 metres: they are built long, to be seen from behind.
const GUN: f32 = 0.82;
/// Metres from the shoulder to the palm that are left bent, and how close to its shoulder a palm can come.
const ARM: f32 = 0.575;
/// How straight a leg one stands on may get.
const STRAIGHT: f32 = 0.985;
/// Metres from the ankle to the ball of the foot, and back to the heel.
const BALL: f32 = 0.10;
const HEEL: f32 = 0.07;
/// Where the feet are of somebody who stands with nothing, with something long, and with something in one hand.
pub const EASY: [Vec2; 2] = [Vec2::new(-0.115, 0.0), Vec2::new(0.115, 0.0)];
pub const BRACED: [Vec2; 2] = [Vec2::new(-0.13, 0.13), Vec2::new(0.14, -0.11)];

/// A thing somewhere, turned somehow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place { pub at: Vec3, pub turn: Quat }

impl Place {
    fn to(self, o: Self, k: f32) -> Self { Self { at: self.at.lerp(o.at, k), turn: self.turn.slerp(o.turn, k) } }
    /// Where a point of the thing is.
    pub fn out(&self, p: Vec3) -> Vec3 { self.at + self.turn * p }
}

/// The turn that brings what points along -Z that way, with its top as nearly that way as it goes.
pub fn faces(way: Vec3, top: Vec3) -> Quat {
    let z = -way.normalize_or(Vec3::NEG_Z);
    let x = top.cross(z).normalize_or(Vec3::X);
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}
/// The turn that brings what points along +Y that way, with the edge at its -Z that way.
fn stands_along(way: Vec3, edge: Vec3) -> Quat {
    let y = way.normalize_or(Vec3::Y);
    let z = -(edge - y * edge.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
}

/// Which way a gun is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold { Long, Small, Tube }

/// Where hands go on a gun, taken from the gun as it is built. In the gun's own measures: -Z is ahead.
#[derive(Clone, Debug)]
pub struct Grips {
    pub hold: Hold,
    pub grip: Vec3,
    /// How far ahead the other hand would like to be, and how low the gun is there and nearer, every [`SLICE`] from the grip on.
    pub fore: f32,
    under: Vec<f32>,
    /// The middle of the end that goes to the shoulder.
    pub butt: Vec3,
    /// The lowest end of what comes out of it to be filled, if anything does.
    pub mag: Option<Vec3>,
    pub muzzle: Vec3,
    /// How high its sights are.
    pub sights: f32,
    /// Seconds a reload takes.
    pub reload: f32,
}

/// Metres between one place under a gun that is measured and the next.
const SLICE: f32 = 0.03;
/// How far ahead of the grip one holds on at most.
const AHEAD: f32 = 0.44;

impl Grips {
    pub fn of(g: &Gun) -> Self {
        let model = props::gun(g);
        let mut parts: Vec<(Vec3, Vec3, bool)> = Vec::new();
        let ends = |points: &[Vec3]| points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
        for p in &model.parts { let (a, b) = ends(&part_points(p)); parts.push((a, b, p.anim == Anim::Mag)) }
        for h in &model.hulls { let (a, b) = ends(&h.points); parts.push((a, b, h.anim == Anim::Mag)) }
        let line = oz_core::arsenal::sight_line(&g.def, &g.parts);
        let far = oz_core::arsenal::muzzle_distance(&g.def, &g.parts);
        let hold = if g.def.shoulder_fired() { Hold::Tube } else if matches!(g.seed.kind, GunKind::Pistol | GunKind::Revolver) { Hold::Small } else { Hold::Long };
        let tall = g.def.frame.map_or(0.09, |f| f.height);
        let grip = match hold { Hold::Tube => Vec3::new(0.0, g.def.frame.map_or(-0.08, |f| f.height * 0.12 - f.bore * 0.5) - 0.09, 0.022), _ => Vec3::new(0.0, -tall * 0.5 - 0.072, 0.03) };
        // The nearest place to where a grip usually is that is one.
        let solid = |p: Vec3| parts.iter().any(|q| !q.2 && p.y > q.0.y && p.y < q.1.y && p.z > q.0.z && p.z < q.1.z);
        let grip = (0..12 * 12).map(|n| grip + Vec3::new(0.0, (n / 12) as f32 * 0.01 - 0.06, (n % 12) as f32 * 0.01 - 0.05)).filter(|p| p.y < -tall * 0.5 - 0.03 || hold == Hold::Tube).filter(|p| solid(*p)).min_by(|a, b| a.distance(grip).total_cmp(&b.distance(grip))).unwrap_or(grip);
        let rear = parts.iter().filter(|p| !p.2).map(|p| p.1.z).fold(0.0_f32, f32::max);
        // How high the butt is: the middle of what is there right at its end.
        let (low, high) = parts.iter().filter(|p| !p.2 && p.1.z > rear - 0.03).fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0.y), a.1.max(p.1.y)));
        let under = (0..(AHEAD / SLICE) as usize + 2).map(|n| {
            let z = -(n as f32) * SLICE;
            parts.iter().filter(|p| !p.2 && p.0.z < z + 0.02 && p.1.z > z - 0.02 && p.0.x < 0.02 && p.1.x > -0.02).map(|p| p.0.y).fold(f32::MAX, f32::min)
        }).map(|y| if y > 1.0 { -tall * 0.5 } else { y.max(-0.16) }).collect();
        let mag = parts.iter().filter(|p| p.2).fold(None, |m: Option<(Vec3, Vec3)>, p| Some(m.map_or((p.0, p.1), |m| (m.0.min(p.0), m.1.max(p.1)))));
        Self {
            hold, grip, under, sights: line.aim.y, reload: g.stats.reload.max(0.2),
            fore: if hold == Hold::Tube { -0.306 } else { -(g.def.length * 0.55).min(AHEAD) },
            butt: if hold == Hold::Small { Vec3::new(0.0, 0.0, 0.06) } else { Vec3::new(0.0, if low < high { (low + high) * 0.5 } else { 0.0 }, rear.max(0.20)) },
            // One that fills its whole gun from below or lies on top of it is not pulled out by its lowest end.
            mag: mag.filter(|m| m.0.y < -0.02).map(|m| Vec3::new((m.0.x + m.1.x) * 0.5, m.0.y + 0.02, (m.0.z + m.1.z) * 0.5)),
            muzzle: Vec3::new(0.0, g.def.frame.map_or(0.0, |f| f.height * 0.12), -far),
        }
    }
    /// Where the other palm would lie, so far ahead.
    pub fn below(&self, z: f32) -> Vec3 {
        let n = (-z / SLICE).clamp(0.0, (self.under.len() - 1) as f32);
        let (i, k) = (n as usize, n.fract());
        let y = self.under[i] + (self.under[(i + 1).min(self.under.len() - 1)] - self.under[i]) * k;
        Vec3::new(0.0, if self.hold == Hold::Tube { y.max(-0.12) } else { y } - 0.006, z)
    }
}

/// What the trunk needs to know of how one goes, all of it as smooth as it is to be seen.
#[derive(Clone, Copy, Debug)]
pub struct Moves {
    pub tread: Tread,
    /// Where both soles are, as the body sees them.
    pub soles: [Sole; 2],
    /// How much one runs, and how low one is, from 0 to 1.
    pub runs: f32,
    pub low: f32,
    /// The way one goes, to the right and ahead, in metres a second.
    pub heads: Vec2,
    pub pitch: f32,
    /// How far the hips are turned toward where one goes, in radians: what the feet were told too.
    pub strafes: f32,
    /// How far one is with leaping aside, if one does.
    pub dodges: Option<f32>,
    pub now: f32,
}

/// A foot on its way or down.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sole {
    pub at: Vec3,
    pub yaw: f32,
    pub tip: f32,
    /// How steep it is under it, in radians, up ahead.
    pub slope: f32,
    /// How much of the weight has to be there, from 0 to 1.
    pub bears: f32,
}

/// The soles of somebody who treads like that, as they see them: `at` and `yaw` are where they are in the world,
/// and `size` how much larger they are drawn than their own measures.
pub fn soles(t: &Tread, at: Vec3, yaw: f32, size: f32) -> [Sole; 2] {
    let back = Quat::from_rotation_y(-yaw);
    t.feet.map(|f| Sole { at: back * (f.at - at) / size, yaw: f.yaw - yaw, tip: f.tip, slope: f.slope, bears: f.bears() })
}

/// How far the hips turn into a step to the side.
pub fn strafes(heads: Vec2) -> f32 {
    let pace = heads.length();
    if pace < 0.4 { return 0.0 }
    // Backward the hips turn the other way, for it is the same line.
    let way = if heads.y < -0.1 * pace { -heads } else { heads };
    -(way.x.atan2(way.y.max(0.0))).clamp(-1.0, 1.0) * 0.62 * (pace / 2.0).min(1.0)
}

impl Moves {
    /// Somebody who stands there.
    pub fn stands(home: &[Vec2; 2], now: f32) -> Self {
        Self { tread: Tread::default(), soles: home.map(|h| Sole { at: Vec3::new(h.x, 0.0, -h.y), bears: 1.0, ..Sole::default() }), runs: 0.0, low: 0.0, heads: Vec2::ZERO, pitch: 0.0, strafes: 0.0, dodges: None, now }
    }
}

/// What the hands do.
#[derive(Clone, Copy, Debug)]
pub enum Hands<'a> {
    Free,
    /// How much it is aimed, how far one is with filling it, and how hard it just kicked; the point it is held at.
    Gun { gun: &'a Grips, aim: f32, reload: Option<f32>, kick: f32, to: Option<Vec3>, drawn: f32 },
    Blade { kind: BladeKind, blow: Option<Swing>, guard: f32, drawn: f32 },
    /// How far through it one is.
    Throws(f32),
    Eats(f32),
    Mends(f32),
}

/// A blow: the way it goes, how far into it one is, and how long its two halves are, in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Swing { pub path: Path, pub t: f32, pub wind: f32, pub rest: f32, pub heavy: bool }

/// Somebody, with what they hold.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub stance: Stance,
    /// Where the gun or the blade is, and how large, next to how it is built.
    pub thing: Option<(Place, f32)>,
    /// Where the right and the left palm should be.
    pub palms: [Option<Vec3>; 2],
    /// Where what fills a gun is, of where it belongs, or that it is not there at all.
    pub mag: Mag,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mag { In, Out(Vec3), Gone }

fn mix(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }
/// How far through a part of something one is, from 0 to 1, evenly at both ends.
fn part(k: f32, from: f32, to: f32) -> f32 { smooth(((k - from) / (to - from)).clamp(0.0, 1.0)) }

/// Turns a limb that way, whatever it hangs from does.
fn turns(b: &Body, s: &mut Stance, limb: usize, to: Quat) {
    let on = b.limbs[limb].on.map_or(Quat::IDENTITY, |p| b.at(s, p).1);
    s.turns[limb] = (on.inverse() * to).normalize();
}

/// Trunk, head and arms of somebody who stands, walks or runs, with nothing in the hands.
pub fn carries(m: &Moves) -> Stance {
    let t = &m.tread;
    let pace = t.pace();
    let (walk, run) = ((pace / 1.6).min(1.0), m.runs);
    let (going, side) = if pace > 0.1 { (m.heads.y / pace, m.heads.x / pace) } else { (0.0, 0.0) };
    let swing = (TAU * t.phase).cos();
    let mut s = Stance::default();
    let breath = (m.now * 1.7).sin();
    // Low when both feet are down in a walk, low in the middle of a step in a run, for the knees give.
    let bob = (2.0 * TAU * (t.phase - 0.27 + 0.10 * run)).cos();
    s.up.y = -0.012 - 0.012 * walk - 0.035 * run + walk * bob * mix(0.016, -0.032, run) + 0.002 * breath;
    let along = mix(0.055, 0.16, run) * walk * going;
    s.turns[HIPS] = Quat::from_rotation_y(m.strafes - 0.13 * swing * walk * going) * bend(-along * 0.45, 0.0, -0.035 * (TAU * t.phase).sin() * walk - 0.05 * side * walk);
    s.turns[CHEST] = bend(-along - 0.008 * breath, -m.strafes * 0.85 + 0.26 * swing * walk * going, 0.02 * (TAU * t.phase).sin() * walk - 0.03 * side * walk);
    // Crouched: the seat goes back and the chest comes forward over the feet.
    s.up += Vec3::new(0.0, -0.33, 0.07) * m.low;
    s.turns[CHEST] *= bend(-0.42 * m.low, 0.0, 0.0);
    // In the air the knees come up; what comes down gives way.
    let (air, land) = (t.air, t.land);
    s.up.y -= 0.24 * land;
    s.turns[CHEST] *= bend(-0.35 * land + 0.06 * air, 0.0, 0.0);
    let arm = mix(0.42, 0.85, run) * walk * going.abs().max(0.35);
    let fold = mix(0.22, 1.45, run * walk);
    let up = 0.55 * air;
    s.turns[ARM_R] = bend(arm * swing + 0.04 - 0.15 * run * walk + 0.2 * up + 0.5 * land, 0.0, 0.10 + 0.06 * run + up + 0.01 * breath);
    s.turns[ARM_L] = bend(-arm * swing + 0.04 - 0.15 * run * walk + 0.2 * up + 0.5 * land, 0.0, -0.10 - 0.06 * run - up - 0.01 * breath);
    s.turns[FORE_R] = bend(fold + 0.25 * arm * swing + 0.3 * up, 0.0, 0.0);
    s.turns[FORE_L] = bend(fold - 0.25 * arm * swing + 0.3 * up, 0.0, 0.0);
    s
}

/// Where the ankle is, and how the foot is turned, for a sole that lies there.
fn ankle(o: &Sole, size: f32) -> (Vec3, Quat) {
    let flat = Quat::from_rotation_y(o.yaw) * Quat::from_rotation_x(o.slope);
    let turned = flat * Quat::from_rotation_x(-o.tip);
    let pivot = Vec3::new(0.0, 0.0, if o.tip > 0.0 { -BALL } else { HEEL }) * size;
    (o.at + flat * pivot + turned * (Vec3::Y * bodies::SOLE * size - pivot), turned)
}

/// Puts both feet where their soles are. The hips come down as far as the legs need; that is given back.
pub fn stands_on(b: &Body, s: &mut Stance, soles: &[Sole; 2]) -> f32 {
    let mut lower = 0.0_f32;
    let ankles = soles.map(|o| ankle(&o, b.size));
    for (i, limb) in Limb::FEET.into_iter().enumerate() {
        let from = b.at(s, limb.parts().0).0;
        let long = rig::long(b, limb) * STRAIGHT;
        let flat = (from.xz() - ankles[i].0.xz()).length();
        let high = (long * long - flat * flat).max(0.0).sqrt();
        lower = lower.max((from.y - ankles[i].0.y - high) * soles[i].bears);
    }
    s.up.y -= lower / b.size;
    for (i, limb) in Limb::FEET.into_iter().enumerate() {
        let side = if i == 0 { -1.0 } else { 1.0 };
        rig::plant(b, s, limb, ankles[i].0, ankles[i].1, Quat::from_rotation_y(soles[i].yaw) * Vec3::new(0.10 * side, 0.25, -1.0));
    }
    lower
}

/// Brings a palm there, or as near as the arm goes, and says where it is then.
fn palm(b: &Body, s: &mut Stance, limb: Limb, to: Vec3, elbow: Vec3, thumb: Vec3) -> Vec3 {
    // An elbow cannot point where the hand is: the nearer it comes to that, the more it goes back instead, so it never flips over.
    let along = (to - b.at(s, limb.parts().0).0).normalize_or_zero();
    let elbow = elbow.normalize_or(Vec3::NEG_Y);
    let elbow = elbow.lerp(b.at(s, CHEST).1 * Vec3::Z, 0.9 * smooth(((elbow.dot(along) - 0.55) / 0.4).clamp(0.0, 1.0)));
    // Out of one's own ribs, if that is where it would be: only as far as it has to.
    let mut elbow = elbow;
    for _ in 0..RIBS_TRIES {
        rig::reach(b, s, limb, to, elbow);
        let out = ribs(b, s, limb);
        if out.length_squared() < 1e-5 { break }
        elbow = elbow.normalize_or(Vec3::NEG_Y) + out * RIBS_PUSH;
    }
    rig::twist(b, s, limb, thumb);
    to
}
const RIBS_TRIES: usize = 6;
/// How much of its way an elbow goes out, for each metre that an arm is in the chest.
const RIBS_PUSH: f32 = 9.0;
/// Half of how thick an arm is, and half of how deep a chest is, in metres of somebody of 1.8.
const ARM_THICK: f32 = 0.045;
const RIBS_DEEP: f32 = 0.137;
/// How far an arm is in the chest, and which way is out: to its own side, or ahead when that is nearer.
fn ribs(b: &Body, s: &Stance, limb: Limb) -> Vec3 {
    let (upper, lower) = limb.parts();
    let (c, q) = b.at(s, CHEST);
    let side = b.limbs[upper].at.x;
    let wide = side.abs() * 0.76 + ARM_THICK;
    let (from, joint, end) = (b.at(s, upper).0, b.at(s, lower).0, rig::end(b, s, limb).0);
    let mut out = Vec3::ZERO;
    for p in [from.lerp(joint, 0.65), joint, joint.lerp(end, 0.4), joint.lerp(end, 0.75)] {
        let l = q.inverse() * (p - c) / b.size;
        let (x, ahead) = (wide - l.x * side.signum(), RIBS_DEEP + ARM_THICK - 0.01 + l.z);
        if x <= 0.0 || ahead <= 0.0 || l.z > RIBS_DEEP || !(0.0..0.47).contains(&l.y) { continue }
        out += if x < ahead { Vec3::X * side.signum() * x } else { Vec3::NEG_Z * ahead };
    }
    q * out
}

/// A blow with nothing in the hand, or with what has grown on it: the trunk goes first. `of` is whose hand it is: -1 the left one's,
/// 1 the right one's, 0 both of them at once.
pub fn bare_trunk(s: &mut Stance, w: &Swing, of: f32) {
    let k = keys(w, BladeKind::Machete);
    let turn = k.turn * of;
    s.turns[HIPS] = bend(k.lean * 0.35, turn * 0.40, 0.0) * s.turns[HIPS];
    s.turns[CHEST] = bend(k.lean * 0.65, turn * 0.60, 0.0) * s.turns[CHEST].slerp(Quat::IDENTITY, 0.7 * k.in_it);
    s.turns[HEAD] = s.turns[HEAD].slerp(bend(-k.lean * 0.5, -turn * 0.6, 0.0), 0.8 * k.in_it);
    s.up += Vec3::new(0.0, -k.sinks, -k.goes) * k.in_it;
}
/// The hands of it, once the feet are on the ground.
/// `beside` is how far out they stay, of one with a shield before it.
pub fn bare_hands(b: &Body, s: &mut Stance, w: &Swing, of: f32, beside: Option<f32>) {
    let k = keys(w, BladeKind::Machete);
    for (limb, side) in [(Limb::HandL, -1.0_f32), (Limb::HandR, 1.0)] {
        if of * side < 0.0 { continue }
        let mut hand = k.hand * Vec3::new(side, 1.0, 1.0);
        if of == 0.0 { hand.x = 0.13 * side }
        if let Some(x) = beside { hand.x = (hand.x * side).max(x) * side }
        // Its own arms may be longer or shorter than anybody's: what counts is the way from the shoulder.
        let shoulder = b.at(s, limb.parts().0).0;
        let arm = rig::long(b, limb);
        let to = shoulder + (hand - Vec3::new(0.27 * side, 1.48, 0.0) - Vec3::Y * k.lean * 0.1) * (arm / ARM);
        let from = rig::end(b, s, limb).0;
        let to = clear(b, s, from.lerp(to, k.in_it));
        let to = shoulder + (to - shoulder).clamp_length_max(arm);
        palm_on(b, s, limb, to, elbow(Vec3::new(1.1 * side, -0.8, 0.4), (to.y - shoulder.y) / b.size), Vec3::Y, k.in_it);
    }
}
/// What is strapped to the left forearm held up before one, upright: the elbow low, the hand up.
pub fn shields(b: &Body, s: &mut Stance) {
    // It looks ahead however the trunk turns: the hand is right over the elbow, a forearm's length up.
    let elbow = Vec3::new(0.06, -0.20, -0.23);
    let shoulder = b.at(s, ARM_L).0;
    rig::reach(b, s, Limb::HandL, shoulder + (elbow + Vec3::Y * (rig::long(b, Limb::HandL) / b.size - 0.31)) * b.size, elbow);
    rig::twist(b, s, Limb::HandL, Vec3::NEG_Z);
}
/// Arms that are only turned, out of one's own chest.
pub fn frees(b: &Body, s: &mut Stance) {
    for limb in [Limb::HandL, Limb::HandR] {
        if ribs(b, s, limb).length_squared() < 1e-5 { continue }
        let (from, joint, end) = (b.at(s, limb.parts().0).0, b.at(s, limb.parts().1).0, rig::end(b, s, limb));
        let bends = (joint - (from + end.0) * 0.5).normalize_or(Vec3::NEG_Y);
        palm(b, s, limb, clear(b, s, end.0), bends, end.1 * Vec3::NEG_Z);
    }
}
/// The same, on the way from where the arm is to where it will be: `k` of the way there. Its elbow goes along.
pub fn palm_on(b: &Body, s: &mut Stance, limb: Limb, to: Vec3, elbow: Vec3, thumb: Vec3, k: f32) {
    let (upper, lower) = limb.parts();
    let (from, joint, end) = (b.at(s, upper).0, b.at(s, lower).0, rig::end(b, s, limb));
    let was = (joint - (from + end.0) * 0.5).normalize_or(limb.bends());
    let k = smooth(k.clamp(0.0, 1.0));
    palm(b, s, limb, to, was.lerp(elbow.normalize_or(was), k), (end.1 * Vec3::NEG_Z).lerp(thumb.normalize_or(Vec3::Y), k));
}
/// Where an elbow points for a palm that high over its shoulder, in metres: down, and out to the side once it is up there.
fn elbow(low: Vec3, over: f32) -> Vec3 { low.lerp(Vec3::new(0.95 * low.x.signum(), -0.35, 0.25), smooth(((over + 0.12) / 0.38).clamp(0.0, 1.0))) }
/// The same point, no farther from the shoulder than an arm is long.
fn within(b: &Body, s: &Stance, limb: Limb, to: Vec3) -> Vec3 {
    let from = b.at(s, limb.parts().0).0;
    from + (to - from).clamp_length_max(ARM * b.size)
}
fn within_reach(b: &Body, s: &Stance, limb: Limb, to: Vec3) -> bool { b.at(s, limb.parts().0).0.distance(to) <= ARM * b.size + 1e-3 }

/// Elbows of somebody who holds something before them: down, and out a little.
const ELBOW_R: Vec3 = Vec3::new(0.75, -1.0, 0.20);
const ELBOW_L: Vec3 = Vec3::new(-0.85, -1.0, 0.0);

/// Somebody on their feet, with both hands where they belong.
pub fn upright(b: &Body, m: &Moves, hands: &Hands) -> Held {
    let mut s = carries(m);
    let look = Quat::from_rotation_x(m.pitch);
    // First the trunk, for what is held is held before it.
    let mut head = Quat::from_rotation_x(m.pitch * 0.85);
    let quiet = 1.0 - 0.75 * m.runs;
    match hands {
        Hands::Gun { gun, aim, reload, kick, .. } => {
            let ready = aim * (1.0 - reload.map_or(0.0, |_| 0.5));
            let blade = match gun.hold { Hold::Long => mix(-0.30 * quiet, -0.62, ready), Hold::Small => -0.12 * quiet, Hold::Tube => -0.42 };
            let calm = 1.0 - 0.75 * ready;
            s.turns[CHEST] = bend(0.0, blade * 0.72, 0.0) * Quat::IDENTITY.slerp(s.turns[CHEST], calm.max(0.55)) * bend(m.pitch * 0.30 - 0.10 * ready + 0.05 * kick, 0.0, 0.0);
            s.turns[HIPS] = bend(0.0, blade * 0.28, 0.0) * s.turns[HIPS];
            // The cheek comes down to the sights.
            if gun.hold == Hold::Long { head = look * bend(-0.10 * ready, 0.10 * ready, -0.34 * ready) } else if gun.hold == Hold::Tube { head = look * bend(0.0, 0.0, 0.06) } else { head = look * bend(-0.10 * ready, 0.0, -0.05 * ready) }
            if reload.is_some() { head *= bend(-0.28, 0.0, 0.0) }
        }
        Hands::Blade { kind, blow, guard, .. } => {
            let two = two_hands(*kind);
            let calm = if two { 0.6 } else { 0.85 };
            s.turns[CHEST] = bend(0.0, match kind { BladeKind::Rebar => -0.80, _ if two => -0.30, _ => -0.12 } * (1.0 - 0.8 * guard), 0.0) * Quat::IDENTITY.slerp(s.turns[CHEST], calm);
            s.turns[CHEST] *= bend(-0.10 * guard, 0.25 * guard, 0.0);
            s.up.y -= 0.05 * guard;
            if let Some(w) = blow {
                let k = keys(w, *kind);
                s.turns[HIPS] = bend(k.lean * 0.35, k.turn * 0.40, 0.0) * Quat::IDENTITY.slerp(s.turns[HIPS], 1.0 - 0.7 * k.in_it);
                s.turns[CHEST] = bend(k.lean * 0.65 + m.pitch * 0.3 * k.in_it, k.turn * 0.60, 0.0) * Quat::IDENTITY.slerp(s.turns[CHEST], 1.0 - k.in_it);
                s.up += Vec3::new(0.0, -k.sinks, -k.goes) * k.in_it;
                head = bend(m.pitch * 0.6 + k.lean * 0.25, k.turn * 0.25, 0.0);
            }
        }
        Hands::Throws(k) => {
            let (back, on) = (part(*k, 0.0, 0.40) * (1.0 - part(*k, 0.42, 0.60)), part(*k, 0.42, 0.62) * (1.0 - part(*k, 0.72, 1.0)));
            s.turns[CHEST] = bend(0.16 * back - 0.34 * on, -0.75 * back + 0.55 * on, 0.0);
            s.turns[HIPS] = bend(0.05 * back - 0.08 * on, -0.35 * back + 0.25 * on, 0.0);
            s.up += Vec3::new(0.0, -0.04, 0.05 * back - 0.10 * on);
        }
        Hands::Eats(k) => head *= bend(0.20 * part(*k, 0.25, 0.4) * (1.0 - part(*k, 0.75, 0.9)), 0.0, 0.0),
        Hands::Mends(_) => { head = bend(-0.45, 0.25, 0.0); s.turns[CHEST] = bend(-0.12, 0.0, 0.0) }
        Hands::Free => {}
    }
    if let Some(k) = m.dodges { dodges(&mut s, m.heads, k) }
    if let Hands::Blade { blow: Some(w), .. } = hands && w.path == Path::Spin {
        // Once round, on the balls of the feet.
        let a = round(w);
        let soles = m.soles.map(|o| Sole { at: Quat::from_rotation_y(a) * o.at, yaw: o.yaw + a, tip: o.tip + 0.45 * (a * 0.5).sin().abs(), ..o });
        s.up = Quat::from_rotation_y(a) * s.up;
        s.turns[HIPS] = Quat::from_rotation_y(a) * s.turns[HIPS];
        stands_on(b, &mut s, &soles);
        head = Quat::from_rotation_y(a) * head;
    } else { stands_on(b, &mut s, &m.soles); }
    turns(b, &mut s, HEAD, head);
    // Then the thing, and last the hands.
    let mut out = Held { stance: s, thing: None, palms: [None; 2], mag: Mag::In };
    match hands {
        Hands::Gun { gun, aim, reload, kick, to, drawn } => holds_gun(b, m, &mut out, gun, (*aim, *reload, *kick, *to, *drawn)),
        Hands::Blade { kind, blow, guard, drawn } => holds_blade(b, m, &mut out, *kind, *blow, *guard, *drawn),
        Hands::Throws(k) => throws(b, &mut out, *k),
        Hands::Eats(k) => eats(b, &mut out, *k),
        Hands::Mends(k) => mends(b, &mut out, *k),
        Hands::Free => {}
    }
    out
}

/// The place before the right shoulder a butt is set in, on the chest.
const POCKET: Vec3 = Vec3::new(0.185, 0.415, -0.165);
/// Where what fills a gun is kept: at the belt, on the left.
const POUCH: Vec3 = Vec3::new(-0.17, 0.04, -0.20);

fn holds_gun(b: &Body, m: &Moves, h: &mut Held, g: &Grips, (aim, reload, kick, to, drawn): (f32, Option<f32>, f32, Option<Vec3>, f32)) {
    let s = &mut h.stance;
    let z = GUN * b.size;
    let (c, q) = b.at(s, CHEST);
    let on = |p: Vec3| c + q * (p * b.size);
    let look = Quat::from_rotation_x(m.pitch);
    let toward = |from: Vec3| to.map_or(look, |t| faces(t - from, look * Vec3::Y));
    // Runs with it across the chest; the muzzle up and to the left, away from everybody.
    let jog = 0.02 * (2.0 * TAU * m.tread.phase).sin() * m.runs;
    let butt = |p: Vec3, turn: Quat| Place { at: p - turn * (g.butt * z), turn };
    let place = match g.hold {
        Hold::Long => {
            let aims = { let p = on(POCKET); let turn = toward(p); butt(p, turn) };
            let low = butt(on(Vec3::new(0.19, 0.34, -0.23)), Quat::from_rotation_y(0.26) * Quat::from_rotation_x(-0.62 + m.pitch * 0.45));
            let across = { let turn = faces(Vec3::new(-0.60, 0.62, -0.50), Vec3::new(0.35, 0.55, -0.6)); Place { at: on(Vec3::new(0.15, 0.13 + jog, -0.30)) - turn * (g.grip * z), turn } };
            low.to(across, m.runs).to(aims, aim)
        }
        Hold::Small => {
            let neck = c + Vec3::Y * 0.42 * b.size;
            let aims = { let p = neck + look * (Vec3::new(0.05, 0.16, -0.47) * b.size); let turn = toward(p + look * Vec3::Y * 0.1); Place { at: p - turn * (g.grip * z), turn } };
            let low = { let turn = Quat::from_rotation_y(0.18) * Quat::from_rotation_x(-0.75 + m.pitch * 0.4); Place { at: on(Vec3::new(0.05, 0.13, -0.33)) - turn * (g.grip * z), turn } };
            let across = { let turn = faces(Vec3::new(-0.35, 0.75, -0.55), Vec3::new(0.1, 0.5, 0.8)); Place { at: on(Vec3::new(0.08, 0.22 + jog, -0.29)) - turn * (g.grip * z), turn } };
            low.to(across, m.runs).to(aims, aim)
        }
        // It lies on the shoulder whatever one does, beside the head.
        Hold::Tube => {
            let shoulder = b.at(s, ARM_R).0;
            let rests = |turn: Quat| Place { at: shoulder + Vec3::new(0.005, 0.135, 0.0) * b.size - turn * (Vec3::new(0.0, 0.0, 0.16) * z), turn };
            let carried = rests(Quat::from_rotation_y(0.05) * Quat::from_rotation_x(0.16 + m.pitch * 0.4 + jog));
            carried.to(rests(toward(shoulder + Vec3::Y * 0.2)), aim)
        }
    };
    let mut place = place;
    let k = reload.map(|k| k.clamp(0.0, 1.0));
    if let Some(k) = k {
        // Brought in and rolled, so that one sees where it goes.
        let there = part(k, 0.0, 0.12) * (1.0 - part(k, 0.88, 1.0));
        let opens = match g.hold {
            Hold::Long => butt(on(Vec3::new(0.19, 0.35, -0.22)), Quat::from_rotation_y(0.22) * Quat::from_rotation_x(0.10) * Quat::from_rotation_z(-0.45)),
            Hold::Small => { let turn = Quat::from_rotation_y(0.30) * Quat::from_rotation_x(0.45) * Quat::from_rotation_z(-0.35); Place { at: on(Vec3::new(0.10, 0.24, -0.36)) - turn * (g.grip * z), turn } }
            Hold::Tube => { let mut p = place; p.at.y += 0.01; p }
        };
        place = place.to(opens, there);
    }
    // It kicks back into the shoulder, and up.
    place.at += place.turn * Vec3::new(0.0, 0.0, 0.035 * kick * b.size);
    let about = place.out(g.grip * z);
    place.turn *= Quat::from_rotation_x(if g.hold == Hold::Small { 0.20 } else { 0.07 } * kick);
    place.at = about - place.turn * (g.grip * z);
    if drawn < 1.0 {
        // Out from behind the hip, or over the shoulder.
        let turn = faces(Vec3::new(-0.1, -1.0, -0.12), Vec3::new(0.0, 0.1, -1.0));
        place = Place { at: on(Vec3::new(0.27, 0.05, -0.20)) - turn * (g.grip * z), turn }.to(place, smooth(drawn));
    }
    // The arm is as long as it is: what is held comes to it, not the other way round.
    let want = place.out(g.grip * z);
    place.at += within(b, s, Limb::HandR, want) - want;
    // And so it does for the other one: closer in, until both are on it.
    let near = g.below(if g.hold == Hold::Tube { -0.16 } else { -0.10 });
    if g.hold != Hold::Small && reload.is_none() {
        for _ in 0..10 {
            let l = place.out(near * z);
            let back = within(b, s, Limb::HandL, l) - l;
            if back.length() < 0.002 { break }
            place.at += back * 0.7;
            let want = place.out(g.grip * z);
            place.at += within(b, s, Limb::HandR, want) - want;
        }
    }
    let grip = place.out(g.grip * z);
    let up = place.turn * Vec3::Y;
    palm(b, s, Limb::HandR, grip, if g.hold == Hold::Tube { Vec3::new(0.35, -1.0, -0.15) } else { ELBOW_R }, place.turn * Vec3::NEG_Z);
    // The other hand: as far ahead as it would like to be, and as it gets.
    let fore = if g.hold == Hold::Small { Vec3::new(-0.045, g.grip.y - 0.012, g.grip.z - 0.045) } else {
        let mut far = g.fore;
        while far < -0.06 && !within_reach(b, s, Limb::HandL, place.out(g.below(far) * z)) { far += 0.01 }
        g.below(far)
    };
    let (mut other, mut thumb) = (place.out(fore * z), up * 0.3 - place.turn * Vec3::Z);
    if let Some(k) = k {
        let pouch = on(POUCH);
        let port = g.mag.unwrap_or(g.below(-0.06));
        let (mag, out) = (place.out(port * z), place.out((port - Vec3::Y * 0.14) * z));
        if g.mag.is_some() {
            let top = place.out(Vec3::new(-0.05, g.sights.min(0.09) * 0.4, -0.05) * z);
            let stops = [(0.0, other), (0.13, mag), (0.17, mag), (0.24, out), (0.34, pouch), (0.46, pouch), (0.58, out), (0.66, mag), (0.70, mag), (0.80, top), (0.86, top + place.turn * Vec3::Z * 0.05 * z), (0.97, other)];
            other = along(&stops, k);
            let pulls = |k: f32| place.turn.inverse() * (along(&stops, k) - mag) / z;
            h.mag = if (0.17..0.34).contains(&k) || (0.46..0.66).contains(&k) { Mag::Out(pulls(k)) } else if (0.34..0.46).contains(&k) { Mag::Gone } else { Mag::In };
        } else {
            // One at a time.
            let (at, turns) = (((k - 0.12) / 0.76).clamp(0.0, 1.0), 3.0);
            let to = (0.5 - 0.5 * (at * turns * TAU).cos()).clamp(0.0, 1.0);
            other = other.lerp(mag.lerp(pouch, to), part(k, 0.0, 0.12) * (1.0 - part(k, 0.88, 1.0)));
        }
        other = within(b, s, Limb::HandL, other);
        thumb = place.turn * Vec3::NEG_Z;
    }
    palm(b, s, Limb::HandL, other, ELBOW_L, thumb);
    h.palms = [Some(grip), Some(other)];
    h.thing = Some((place, z));
}

/// Where the palms are put down by who crawls, to the right and ahead.
pub const PALMS: [Vec2; 2] = [Vec2::new(-0.27, 0.62), Vec2::new(0.27, 0.62)];
/// Where the hands of both meet when somebody is got up, as the one who was down sees it.
pub fn clasp(k: f32) -> Vec3 { Vec3::new(0.32, 0.66, -0.20).lerp(Vec3::new(0.24, 1.12, -0.42), part(k, 0.30, 0.95)) }
/// Where whoever helps is, as the one who is down sees it, and which way they look: to the left of theirs.
pub const BESIDE: Vec3 = Vec3::new(0.60, 0.0, -0.52);
pub const BESIDE_YAW: f32 = 2.28;
/// Where the hand and the shoulder of who is down are, as whoever is beside them sees it.
pub fn from_beside(k: f32) -> (Vec3, Vec3) {
    let back = Quat::from_rotation_y(-BESIDE_YAW);
    let shoulder = Vec3::new(0.26, 0.72, 0.06).lerp(Vec3::new(0.24, 1.36, -0.06), part(k, 0.40, 0.95));
    (back * (clasp(k) - BESIDE), back * (shoulder - BESIDE))
}

/// Somewhere on the way past a row of places, each with its time.
fn along(stops: &[(f32, Vec3)], k: f32) -> Vec3 {
    let n = stops.iter().position(|s| s.0 > k).unwrap_or(stops.len());
    if n == 0 { return stops[0].1 }
    if n == stops.len() { return stops[n - 1].1 }
    let (a, b) = (stops[n - 1], stops[n]);
    a.1.lerp(b.1, smooth((k - a.0) / (b.0 - a.0)))
}

/// It takes both hands.
pub fn two_hands(kind: BladeKind) -> bool { matches!(kind, BladeKind::Sledge | BladeKind::FireAxe | BladeKind::Bat | BladeKind::Rebar) }
/// Where the right and the left palm are along what is held, from the middle of its grip.
fn grips(kind: BladeKind) -> [f32; 2] {
    match kind { BladeKind::FireAxe | BladeKind::Sledge => [0.17, -0.08], BladeKind::Bat => [0.05, -0.055], BladeKind::Rebar => [0.0, 0.31], _ => [0.0, 0.0] }
}

/// How far what is held goes on behind the middle of its grip.
fn rear(kind: BladeKind) -> f32 { match kind { BladeKind::Rebar => 0.45, BladeKind::FireAxe | BladeKind::Sledge => 0.17, _ => 0.12 } }

/// A moment of a blow: where the right palm is, which way what it holds points, and what the trunk does.
#[derive(Clone, Copy)]
struct Key { hand: Vec3, way: Vec3, turn: f32, lean: f32, sinks: f32, goes: f32, in_it: f32 }
#[allow(clippy::too_many_arguments)]
const fn key(hand: [f32; 3], way: [f32; 3], turn: f32, lean: f32, sinks: f32, goes: f32) -> Key { Key { hand: Vec3::from_array(hand), way: Vec3::from_array(way), turn, lean, sinks, goes, in_it: 1.0 } }
impl Key {
    fn to(self, o: Self, k: f32) -> Self {
        // The way it points goes round, not straight through the middle.
        let (a, b) = (self.way.normalize(), o.way.normalize());
        let way = Quat::IDENTITY.slerp(Quat::from_rotation_arc(a, b), k) * a;
        let m = |a: f32, b: f32| mix(a, b, k);
        Self { hand: self.hand.lerp(o.hand, k), way, turn: m(self.turn, o.turn), lean: m(self.lean, o.lean), sinks: m(self.sinks, o.sinks), goes: m(self.goes, o.goes), in_it: m(self.in_it, o.in_it) }
    }
}

/// How each blow goes: drawn back, where it hits, where it ends; and the way its edge goes in the middle of it.
/// With one hand, and with two.
fn blows(path: Path, kind: BladeKind) -> ([Key; 3], Vec3) {
    let two = two_hands(kind);
    // A spear is held out, and it is the body that goes round.
    if kind == BladeKind::Rebar && path == Path::Spin { let k = key([0.33, 1.16, -0.24], [-0.24, 0.03, -1.0], -0.80, -0.10, 0.10, 0.02); return ([k; 3], Vec3::NEG_X) }
    match (path, two) {
        (Path::Right | Path::Spin, false) => ([key([0.52, 1.40, 0.02], [0.60, 0.60, 0.50], -0.95, 0.02, 0.02, -0.03), key([0.14, 1.30, -0.60], [0.10, 0.05, -1.0], 0.25, -0.12, 0.06, 0.09), key([-0.28, 1.16, -0.46], [-0.95, -0.12, -0.35], 0.90, -0.10, 0.05, 0.06)], Vec3::NEG_X),
        (Path::Left, false) => ([key([-0.24, 1.36, -0.44], [-0.80, 0.55, -0.05], 0.85, 0.0, 0.02, -0.02), key([0.14, 1.29, -0.60], [-0.10, 0.05, -1.0], 0.0, -0.12, 0.06, 0.09), key([0.62, 1.14, -0.22], [0.90, -0.12, -0.30], -0.70, -0.06, 0.05, 0.05)], Vec3::X),
        (Path::Over | Path::Slam, false) => ([key([0.34, 1.86, 0.02], [0.05, 0.45, 0.85], -0.50, 0.20, 0.0, -0.05), key([0.13, 1.36, -0.60], [0.0, 0.15, -1.0], 0.15, -0.26, 0.10, 0.10), key([0.02, 0.94, -0.52], [-0.10, -0.70, -0.75], 0.40, -0.55, 0.17, 0.10)], Vec3::NEG_Y),
        (Path::Up, false) => ([key([0.40, 0.98, 0.04], [0.20, -0.75, 0.45], -0.55, -0.22, 0.16, -0.03), key([0.14, 1.24, -0.60], [0.0, 0.05, -1.0], 0.10, -0.08, 0.06, 0.08), key([-0.05, 1.72, -0.46], [-0.20, 0.95, -0.25], 0.55, 0.12, 0.0, 0.05)], Vec3::Y),
        (Path::Thrust, false) => ([key([0.40, 1.22, 0.05], [0.0, 0.06, -1.0], -0.85, -0.04, 0.05, -0.06), key([0.16, 1.36, -0.70], [0.0, 0.02, -1.0], 0.45, -0.22, 0.12, 0.17), key([0.16, 1.35, -0.68], [0.0, 0.0, -1.0], 0.40, -0.20, 0.11, 0.16)], Vec3::NEG_Y),
        (Path::Right | Path::Spin, true) => ([key([0.40, 1.34, -0.14], [0.55, 0.72, 0.42], -0.95, 0.04, 0.03, -0.03), key([0.10, 1.20, -0.50], [0.08, 0.02, -1.0], 0.10, -0.14, 0.09, 0.09), key([-0.24, 1.18, -0.42], [-0.92, 0.10, -0.38], 0.95, -0.10, 0.07, 0.06)], Vec3::NEG_X),
        (Path::Left, true) => ([key([-0.20, 1.30, -0.40], [-0.75, 0.65, 0.05], 0.90, 0.02, 0.03, -0.02), key([0.06, 1.20, -0.50], [-0.08, 0.02, -1.0], 0.0, -0.14, 0.09, 0.09), key([0.38, 1.16, -0.32], [0.92, 0.05, -0.38], -0.85, -0.08, 0.06, 0.05)], Vec3::X),
        (Path::Over | Path::Slam, true) => ([key([0.08, 1.98, -0.22], [0.0, 0.50, 0.85], -0.10, 0.22, 0.0, -0.05), key([0.05, 1.26, -0.60], [0.0, 0.20, -1.0], 0.0, -0.30, 0.14, 0.09), key([0.03, 0.84, -0.66], [0.0, -0.62, -0.78], 0.05, -0.66, 0.24, 0.06)], Vec3::NEG_Y),
        (Path::Up, true) => ([key([0.30, 0.94, -0.24], [0.45, -0.70, -0.55], -0.70, -0.25, 0.18, -0.02), key([0.10, 1.14, -0.52], [0.05, -0.05, -1.0], 0.05, -0.10, 0.09, 0.08), key([-0.10, 1.55, -0.44], [-0.35, 0.90, -0.10], 0.60, 0.12, 0.0, 0.05)], Vec3::Y),
        (Path::Thrust, true) => ([key([0.36, 1.18, 0.06], [-0.14, 0.08, -1.0], -1.0, -0.03, 0.07, -0.07), key([0.30, 1.28, -0.42], [-0.12, 0.02, -1.0], -0.62, -0.24, 0.16, 0.20), key([0.30, 1.27, -0.40], [-0.12, 0.01, -1.0], -0.64, -0.22, 0.15, 0.19)], Vec3::NEG_Y),
    }
}
/// How it is carried while nothing is done with it, and how it is held against a blow.
fn carried(kind: BladeKind) -> Key {
    let mut k = match kind {
        BladeKind::Rebar => key([0.35, 1.14, -0.16], [-0.24, 0.14, -0.96], 0.0, 0.0, 0.0, 0.0),
        k if two_hands(k) => key([0.17, 1.15, -0.37], [0.40, 0.84, -0.36], 0.0, 0.0, 0.0, 0.0),
        _ => key([0.33, 1.06, -0.30], [-0.12, 0.80, -0.58], 0.0, 0.0, 0.0, 0.0),
    };
    k.in_it = 0.0;
    k
}
fn guards(two: bool) -> Key { if two { key([0.17, 1.36, -0.46], [-0.95, 0.42, -0.10], 0.0, 0.0, 0.0, 0.0) } else { key([0.26, 1.34, -0.46], [-0.90, 0.40, -0.12], 0.0, 0.0, 0.0, 0.0) } }

/// How far the wind-up and the follow-through are, by the clock the rules strike by.
fn keys(w: &Swing, kind: BladeKind) -> Key {
    let home = carried(kind);
    let ([mut back, mut hit, mut end], _) = blows(w.path, kind);
    if w.heavy || w.path == Path::Slam { for k in [&mut back, &mut hit, &mut end] { k.lean *= 1.2; k.sinks *= 1.3; k.goes *= 1.2 } }
    let draw = w.wind * DRAWS;
    if w.t < draw { return home.to(back, smooth(w.t / draw)) }
    if w.t < w.wind { let k = (w.t - draw) / (w.wind - draw); return back.to(hit, k * k) }
    let (after, through) = (w.t - w.wind, (w.rest * 0.30).min(0.13));
    if after < through { return hit.to(end, 1.0 - (1.0 - after / through).powi(2)) }
    end.to(home, smooth(((after - through - w.rest * 0.10) / (w.rest * 0.6)).clamp(0.0, 1.0)))
}
/// How far round one is, of one that goes once round.
fn round(w: &Swing) -> f32 { TAU * smooth(((w.t - w.wind * 0.35) / (w.wind * 0.65 + (w.rest * 0.45).min(0.25))).clamp(0.0, 1.0)) }

/// Metres between two palms that are as close together on a handle as they go.
const CLOSE: f32 = 0.06;

fn holds_blade(b: &Body, m: &Moves, h: &mut Held, kind: BladeKind, blow: Option<Swing>, guard: f32, drawn: f32) {
    let s = &mut h.stance;
    let two = two_hands(kind);
    let z = b.size;
    // As it is carried it goes with the chest; a blow is set by where one stands.
    let (c, q) = b.at(s, CHEST);
    let chest = Vec3::new(0.0, 1.10, 0.0);
    let on = |p: Vec3| c + q * ((p - chest) * z);
    let mut now = carried(kind).to(guards(two), guard);
    let sway = 0.03 * (TAU * m.tread.phase).cos() * (m.tread.pace() / 3.0).min(1.0);
    let mut edge = Vec3::new(-0.35, 0.0, -1.0).lerp(Vec3::NEG_Z, guard);
    let mut at = on(now.hand + Vec3::new(0.0, 0.0, -sway));
    let mut way = q * now.way;
    if let Some(w) = blow {
        let k = keys(&w, kind);
        let goes = Vec3::Y * (s.up.y + k.sinks * k.in_it) * z;
        let turned = if w.path == Path::Spin { Quat::from_rotation_y(round(&w)) } else { Quat::IDENTITY };
        // Up and down with where one looks.
        let nod = Quat::from_rotation_x(m.pitch * 0.8 * k.in_it);
        let neck = Vec3::Y * 1.45;
        let there = turned * (neck + nod * (k.hand - neck)) * z + goes;
        at = at.lerp(there, k.in_it);
        way = turned * nod * k.way;
        edge = edge.lerp(turned * nod * blows(w.path, kind).1, k.in_it);
        now = k;
    }
    let _ = now;
    let mut place = Place { at: Vec3::ZERO, turn: stands_along(way, edge) };
    if drawn < 1.0 {
        let from = stands_along(q * Vec3::new(0.1, -0.7, 0.7), q * Vec3::NEG_Y);
        place.turn = from.slerp(place.turn, smooth(drawn));
        at = on(Vec3::new(0.30, 1.0, -0.12)).lerp(at, smooth(drawn));
    }
    let [right, left] = grips(kind);
    at = within(b, s, Limb::HandR, clear(b, s, at));
    let stick = place.turn * Vec3::Y;
    // Two hands have to be able to hold it at once: it comes in until they can.
    if two {
        for _ in 0..24 {
            let l = at + place.turn * Vec3::Y * (left - right) * z;
            let back = within(b, s, Limb::HandL, l) - l;
            // Nor is the end of it in one's own belly.
            let aside = aside(b, s, at - stick * (rear(kind) + right) * z) + aside(b, s, at - stick * (rear(kind) + right) * 0.5 * z);
            if back.length() < 0.002 && aside.length() < 0.002 { break }
            at = within(b, s, Limb::HandR, clear(b, s, at + back * 0.6 + aside));
        }
    }
    if two {
        // Both hands on it goes before everything else: close together, if there is no other way.
        let l = at + stick * CLOSE * (left - right).signum() * z;
        at += within(b, s, Limb::HandL, l) - l;
    }
    place.at = at - place.turn * Vec3::Y * right * z;
    let thumb = place.turn * Vec3::Y;
    let bends = q * elbow(ELBOW_R, (at.y - b.at(s, ARM_R).0.y) / z);
    palm(b, s, Limb::HandR, at, bends, thumb);
    h.palms[0] = Some(at);
    if two {
        // It slides along until it can be held.
        let mut at = left;
        while (at - right).abs() > CLOSE && !within_reach(b, s, Limb::HandL, place.out(Vec3::Y * at * z)) { at += 0.01 * (right - left).signum() }
        let l = place.out(Vec3::Y * at * z);
        let bends = q * elbow(ELBOW_L, (l.y - b.at(s, ARM_L).0.y) / z);
        if drawn < 1.0 {
            // The other hand comes to it once it is out.
            let k = part(drawn, 0.45, 1.0);
            let l = rig::end(b, s, Limb::HandL).0.lerp(l, k);
            palm_on(b, s, Limb::HandL, l, bends, thumb, k);
        } else { palm(b, s, Limb::HandL, l, bends, thumb); h.palms[1] = Some(l); }
    } else {
        // The free one is held up before one for a blow, and against the flat of it to stop one.
        let free = rig::end(b, s, Limb::HandL).0;
        let up = on(Vec3::new(-0.24, 1.32, -0.34));
        let flat = place.out(Vec3::Y * 0.30 * z);
        let to = free.lerp(up, blow.map_or(0.0, |_| now.in_it)).lerp(flat, guard);
        if blow.is_some() || guard > 0.01 { let to = within(b, s, Limb::HandL, clear(b, s, to)); palm_on(b, s, Limb::HandL, to, q * ELBOW_L, Vec3::Y, blow.map_or(0.0, |_| now.in_it).max(guard)) }
    }
    h.thing = Some((place, z));
}

/// How far a point of what is held has to be moved to be out of one's own trunk, by the shorter way.
fn aside(b: &Body, s: &Stance, p: Vec3) -> Vec3 {
    let (c, q) = b.at(s, CHEST);
    let l = q.inverse() * (p - c) / b.size;
    let (x, ahead) = (0.26 - l.x.abs(), l.z + 0.19);
    if x <= 0.0 || ahead <= 0.0 || l.z > 0.17 || !(-0.25..0.50).contains(&l.y) { return Vec3::ZERO }
    q * (if x < ahead { Vec3::X * x * l.x.signum() } else { Vec3::NEG_Z * ahead }) * b.size
}
/// A place for a palm that is not in one's own chest: brought out ahead of it.
fn clear(b: &Body, s: &Stance, p: Vec3) -> Vec3 {
    let (c, q) = b.at(s, CHEST);
    let mut l = q.inverse() * (p - c) / b.size;
    if l.x.abs() < 0.28 && (-0.1..0.5).contains(&l.y) && (-0.22..0.1).contains(&l.z) { l.z = -0.22 }
    c + q * (l * b.size)
}

/// Overarm: back past the ear, and out.
fn throws(b: &Body, h: &mut Held, k: f32) {
    let s = &mut h.stance;
    let z = b.size;
    let rest = [rig::end(b, s, Limb::HandR).0, rig::end(b, s, Limb::HandL).0];
    let lift = Vec3::Y * s.up.y * z;
    let to = |p: [f32; 3]| Vec3::from_array(p) * z + lift;
    let right = along(&[(0.0, rest[0]), (0.16, to([0.44, 1.25, -0.12])), (0.36, to([0.48, 1.66, 0.18])), (0.49, to([0.42, 1.86, -0.14])), (0.60, to([0.20, 1.70, -0.55])), (0.74, to([-0.10, 1.12, -0.48])), (1.0, rest[0])], k);
    let left = along(&[(0.0, rest[1]), (0.34, to([-0.22, 1.50, -0.60])), (0.46, to([-0.24, 1.46, -0.58])), (0.60, to([-0.42, 1.10, -0.12])), (1.0, rest[1])], k);
    let right = within(b, s, Limb::HandR, clear(b, s, right));
    { let bends = Vec3::new(1.0, -0.6, 0.3); palm_on(b, s, Limb::HandR, right, bends, Vec3::Y, (k * 6.0).min((1.0 - k) * 4.0)); }
    let left = within(b, s, Limb::HandL, clear(b, s, left));
    palm_on(b, s, Limb::HandL, left, ELBOW_L, Vec3::Y, (k * 6.0).min((1.0 - k) * 4.0));
    // It is in the hand until it is let go.
    if k < 0.55 { h.thing = Some((Place { at: right, turn: Quat::IDENTITY }, z)); h.palms[0] = Some(right) }
}

fn eats(b: &Body, h: &mut Held, k: f32) {
    let s = &mut h.stance;
    let z = b.size;
    let (head, q) = b.at(s, HEAD);
    let (c, t) = b.at(s, CHEST);
    let mouth = head + q * (Vec3::new(0.03, 0.06, -0.21) * z);
    let belt = c + t * (Vec3::new(0.20, 0.08, -0.26) * z);
    let sip = mouth + q * Vec3::new(0.02, -0.05, -0.05) * z;
    let rest = rig::end(b, s, Limb::HandR).0;
    let at = along(&[(0.0, rest), (0.14, belt), (0.30, mouth), (0.42, sip), (0.52, mouth), (0.64, sip), (0.76, mouth), (0.90, belt), (1.0, rest)], k);
    let at = within(b, s, Limb::HandR, at);
    palm_on(b, s, Limb::HandR, at, Vec3::new(1.1, -1.0, 0.0), Vec3::Y, (k * 6.0).min((1.0 - k) * 6.0));
    let tips = part(k, 0.22, 0.34) * (1.0 - part(k, 0.76, 0.88));
    if (0.10..0.92).contains(&k) { h.thing = Some((Place { at, turn: t * Quat::from_rotation_x(0.9 * tips) }, z)); h.palms[0] = Some(at) }
}

/// One arm before one, and the other hand round and round it.
fn mends(b: &Body, h: &mut Held, k: f32) {
    let s = &mut h.stance;
    let z = b.size;
    let on = part(k, 0.0, 0.18) * (1.0 - part(k, 0.84, 1.0));
    let (c, q) = b.at(s, CHEST);
    let rest = [rig::end(b, s, Limb::HandR).0, rig::end(b, s, Limb::HandL).0];
    let left = rest[1].lerp(c + q * (Vec3::new(0.02, 0.17, -0.36) * z), on);
    palm_on(b, s, Limb::HandL, clear(b, s, left), Vec3::new(-1.2, -0.6, 0.0), Vec3::Y, on);
    let (elbow, wrist) = (b.at(s, FORE_L).0, rig::end(b, s, Limb::HandL).0);
    let a = k * TAU * 4.0;
    let round = elbow.lerp(wrist, 0.52 + 0.12 * (a * 0.5).sin()) + Vec3::new(0.0, a.sin().abs().max(0.55), -0.6 - 0.2 * a.cos()).normalize() * 0.075 * z;
    let right = rest[0].lerp(round, on);
    palm_on(b, s, Limb::HandR, clear(b, s, right), Vec3::new(1.3, -0.7, 0.1), Vec3::NEG_X, on);
}

/// Aside, low and quick: leant the way one goes, with what one holds held close.
pub fn dodges(s: &mut Stance, heads: Vec2, k: f32) {
    let on = (PI * k.clamp(0.0, 1.0)).sin().max(0.0).powf(0.7);
    let way = heads.normalize_or(Vec2::NEG_Y);
    s.up += Vec3::new(0.10 * way.x, -0.27, -0.10 * way.y) * on;
    s.turns[HIPS] = bend(-0.30 * way.y * on, 0.0, -0.32 * way.x * on) * s.turns[HIPS];
    s.turns[CHEST] *= bend(-0.38 * on, 0.0, -0.16 * way.x * on);
}

/// How high the hips of somebody are who sits on the ground, and of who lies there, in metres.
const SITS: f32 = 0.118;
const LIES: f32 = 0.155;
const HIPS_HIGH: f32 = 0.94;

/// A foot that lies on its heel with the toes up.
fn on_heel(x: f32, z: f32, up: f32) -> Sole { Sole { at: Vec3::new(x, 0.0, z), tip: -up, bears: 0.0, ..Sole::default() } }

/// Down, but not gone: sits there propped on one hand, one leg out, the other hand on where it hurts.
/// `hand` is what the free one reaches for, and how surely: whoever comes to help.
pub fn down(b: &Body, now: f32, hand: Option<(Vec3, f32)>) -> Stance {
    let z = b.size;
    let breath = (now * 2.6).sin();
    let mut s = Stance { up: Vec3::new(0.0, SITS - HIPS_HIGH, 0.0), ..Stance::default() };
    s.turns[HIPS] = bend(0.40, 0.12, 0.0);
    s.turns[CHEST] = bend(0.05 + 0.02 * breath, 0.06, 0.06);
    turns(b, &mut s, HEAD, bend(-0.22 + 0.03 * breath, -0.10, 0.10));
    let right = b.at(&s, CHEST);
    let wound = right.0 + right.1 * (Vec3::new(0.05, 0.09, -0.20) * z);
    let reaches = hand.map_or(0.0, |h| h.1);
    if let Some((to, k)) = hand { let from = b.at(&s, ARM_R).0; let look = (to - from).normalize_or(Vec3::NEG_Z); let q = b.at(&s, HEAD).1; turns(b, &mut s, HEAD, q.slerp(faces(look, Vec3::Y), 0.6 * k)) }
    let sits = [Sole { at: Vec3::new(-0.17, 0.0, -0.46) * z, bears: 0.0, ..Sole::default() }, { let mut o = on_heel(0.17 * z, -0.74 * z, 1.05); o.yaw = -0.25; o }];
    stands_on(b, &mut s, &sits);
    palm(b, &mut s, Limb::HandL, Vec3::new(-0.36, 0.045, 0.34) * z, Vec3::new(-0.6, 0.2, 1.0), Vec3::new(-0.6, 0.0, 0.8));
    let to = hand.map_or(wound, |h| wound.lerp(within(b, &s, Limb::HandR, h.0), smooth(reaches)));
    palm(b, &mut s, Limb::HandR, to, Vec3::new(1.5, -0.2, 0.7), Vec3::Y);
    s
}

/// Being got up: from where one sits, by the hand, over one's own feet, until one stands. `hand` is that of who pulls.
pub fn raised(b: &Body, now: f32, hand: Option<Vec3>, k: f32) -> Stance {
    let z = b.size;
    let from = down(b, now, hand.map(|h| (h, 1.0)));
    let stands = { let mut s = carries(&Moves::stands(&EASY, now)); stands_on(b, &mut s, &Moves::stands(&EASY, now).soles); s };
    // Over the feet first, then up.
    let mut squat = Stance { up: Vec3::new(0.0, -0.50, 0.02), ..stands };
    squat.turns[HIPS] = bend(-0.35, 0.0, 0.0);
    squat.turns[CHEST] = bend(-0.35, 0.0, 0.0);
    let (rocks, rises) = (part(k, 0.10, 0.52), part(k, 0.46, 0.95));
    let mut s = from.toward(&squat, rocks).toward(&stands, rises);
    let sits = [Vec3::new(-0.17, 0.0, -0.46), Vec3::new(0.17, 0.0, -0.74)];
    let soles = [0, 1].map(|i| {
        let (a, e) = (sits[i], Vec3::new(EASY[i].x, 0.0, 0.0));
        let go = part(k, if i == 0 { 0.05 } else { 0.20 }, if i == 0 { 0.36 } else { 0.50 });
        Sole { at: (a.lerp(e, go) + Vec3::Y * 0.06 * (PI * go).sin()) * z, tip: if i == 1 { -1.05 * (1.0 - go) } else { 0.0 }, bears: 0.0, ..Sole::default() }
    });
    stands_on(b, &mut s, &soles);
    // The hand that propped lets go of the ground; the other one is not let go of until one stands.
    let props = rig::end(b, &stands, Limb::HandL).0;
    let left = Vec3::new(-0.36, 0.045, 0.34) * z;
    let on = part(k, 0.22, 0.66);
    let mid = Vec3::new(-0.45, 0.45, 0.05) * z;
    let left = left.lerp(mid, (on * 2.0).min(1.0)).lerp(props, (on * 2.0 - 1.0).max(0.0));
    { let to = within(b, &s, Limb::HandL, left); palm(b, &mut s, Limb::HandL, to, Vec3::new(-0.8, 0.0, 1.0), Vec3::NEG_Z); }
    let free = rig::end(b, &stands, Limb::HandR).0;
    let right = hand.unwrap_or(Vec3::new(0.16, 0.42, -0.34) * z).lerp(free, part(k, 0.80, 1.0));
    { let to = within(b, &s, Limb::HandR, clear(b, &s, right)); palm(b, &mut s, Limb::HandR, to, Vec3::new(1.0, -0.8, 0.1), Vec3::Y); }
    s
}

/// Beside somebody who is down, on one knee, one hand in theirs and one on their shoulder; and up again with them.
pub fn helps(b: &Body, now: f32, hand: Vec3, shoulder: Vec3, on: f32, k: f32) -> Stance {
    let z = b.size;
    let rises = part(k, 0.46, 0.95);
    let kneels = on * (1.0 - rises);
    let mut s = carries(&Moves::stands(&EASY, now));
    s.up += Vec3::new(0.0, -0.40, -0.02) * kneels;
    s.turns[HIPS] = bend(-0.16 * kneels - 0.05 * on, 0.0, 0.0);
    s.turns[CHEST] = bend(-0.38 * on + 0.22 * rises, 0.0, 0.0);
    turns(b, &mut s, HEAD, bend(-0.50 * on + 0.35 * rises, 0.0, 0.0));
    let left = Sole { at: Vec3::new(-0.13, 0.0, -0.26 * on) * z, bears: 1.0, ..Sole::default() };
    let right = Sole { at: Vec3::new(0.13, 0.0, mix(0.0, 0.38, on.min(1.0)) * mix(0.6, 1.0, kneels)) * z, tip: 1.15 * on * mix(0.45, 1.0, kneels), bears: 1.0, ..Sole::default() };
    stands_on(b, &mut s, &[left, right]);
    // The knee on the ground, not beside it.
    let (a, t) = ankle(&right, z);
    let a = a + Vec3::Y * 0.02 * z * kneels;
    rig::plant(b, &mut s, Limb::FootR, a, t, Vec3::new(0.1, mix(0.25, -0.9, kneels), -1.0));
    let rest = [rig::end(b, &s, Limb::HandR).0, rig::end(b, &s, Limb::HandL).0];
    let l = rest[1].lerp(shoulder, on * (1.0 - part(k, 0.85, 1.0)));
    let l = within(b, &s, Limb::HandL, clear(b, &s, l));
    palm(b, &mut s, Limb::HandL, l, ELBOW_L, Vec3::Y);
    let r = rest[0].lerp(hand, on * (1.0 - part(k, 0.85, 1.0)));
    let r = within(b, &s, Limb::HandR, clear(b, &s, r));
    palm(b, &mut s, Limb::HandR, r, ELBOW_R, Vec3::Y);
    s
}

/// On one's front, drawn along by the arms; the legs come after. The palms are where they were put down.
pub fn crawls(b: &Body, palms: &[Sole; 2], phase: f32, now: f32) -> Stance {
    let z = b.size;
    let roll = 0.10 * (TAU * phase).cos();
    let mut s = Stance { up: Vec3::new(0.0, LIES - HIPS_HIGH, 0.40), ..Stance::default() };
    s.turns[HIPS] = bend(-1.42, 0.0, roll);
    s.turns[CHEST] = bend(0.26, 0.0, -roll * 0.6);
    turns(b, &mut s, HEAD, bend(0.10 + 0.05 * (now * 1.3).sin(), 0.2 * (now * 0.8).sin(), 0.0));
    for (limb, o) in [Limb::HandL, Limb::HandR].into_iter().zip(palms) {
        let side = if limb == Limb::HandL { -1.0 } else { 1.0 };
        let to = within(b, &s, limb, o.at + Vec3::Y * 0.045 * z);
        palm(b, &mut s, limb, to, Vec3::new(side, 0.55, 0.2), Vec3::NEG_Z);
    }
    trails(b, &mut s, (TAU * phase).sin() * 0.10);
    s
}
/// Legs of somebody who lies on their front: toes down, soles up.
fn trails(b: &Body, s: &mut Stance, swing: f32) {
    let z = b.size;
    for (limb, side) in [(Limb::FootL, -1.0_f32), (Limb::FootR, 1.0)] {
        let hip = b.at(s, limb.parts().0).0;
        let ankle = Vec3::new(hip.x + side * 0.08 * z, 0.125 * z, hip.z + (rig::long(b, limb) - (0.05 + swing * side).max(0.02) * z));
        rig::plant(b, s, limb, ankle, Quat::from_rotation_y(-0.25 * side) * Quat::from_rotation_x(-2.35), Vec3::new(side, 0.05, 0.0));
    }
}

/// Asleep, on one's back, hands on the belly.
pub fn sleeps(b: &Body, now: f32) -> Stance {
    let z = b.size;
    let breath = (now * 1.1).sin();
    let mut s = Stance { up: Vec3::new(0.0, LIES + 0.01 - HIPS_HIGH, 0.0), ..Stance::default() };
    s.turns[HIPS] = bend(FRAC_PI_2, 0.0, 0.0);
    s.turns[CHEST] = bend(-0.03 + 0.012 * breath, 0.0, 0.0);
    s.turns[HEAD] = bend(-0.10, 0.12, 0.0);
    let hip = b.at(&s, HIPS).0;
    stands_on(b, &mut s, &[on_heel(-0.12 * z, hip.z - 0.80 * z, 1.25), on_heel(0.14 * z, hip.z - 0.80 * z, 1.2)]);
    let (c, q) = b.at(&s, CHEST);
    for (limb, side) in [(Limb::HandL, -1.0_f32), (Limb::HandR, 1.0)] {
        let to = c + q * (Vec3::new(0.07 * side, 0.10 + 0.05 * side, -0.20 - 0.006 * breath) * z);
        palm(b, &mut s, limb, to, Vec3::new(side, 0.12, 0.1), Vec3::NEG_Z);
    }
    s
}

/// Which way somebody goes down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falls { Back, Front }

/// Seconds a fall takes until one lies there, for somebody of 1.8 metres, and what is left of it after.
pub const FALLS: f32 = 0.85;
const SETTLES: f32 = 0.35;

/// Falls, from how one stood: the knees give, the ground comes nearer faster and faster, a jolt, and one lies
/// flat on it. `side` is -1 or 1: which shoulder comes down first; `t` in seconds since it began. `deep` is how
/// thick one is, ahead and behind.
pub fn falls(b: &Body, from: &Stance, way: Falls, side: f32, t: f32, deep: (f32, f32)) -> Stance {
    let z = b.size;
    let long = FALLS * z.sqrt();
    let k = (t / long).clamp(0.0, 1.0);
    // Given way at first, then as things fall.
    let (gives, drops) = (part(k, 0.0, 0.45), k.powf(2.3));
    let after = ((t - long) / SETTLES).clamp(0.0, 1.0);
    let jolt = 0.035 * (PI * after).sin() * (1.0 - after);
    let back = way == Falls::Back;
    let thick = if back { deep.1 } else { deep.0 }.clamp(0.10 * z, 0.40 * z) / z;
    let lies = thick + 0.012 - HIPS_HIGH;
    let turn = if back { 1.0 } else { -1.0 };
    let mut s = Stance::default();
    // Down on the knees with the front, down on the seat with the back.
    let knees = Vec3::new(0.0, if back { -0.30 } else { -0.405 }, if back { 0.14 } else { -0.04 }) * gives;
    s.up = knees.lerp(Vec3::new(0.04 * side, lies, 0.42 * turn), drops) + Vec3::Y * jolt;
    let tips = turn * (0.16 * gives * (1.0 - drops) + FRAC_PI_2 * drops);
    s.turns[HIPS] = Quat::from_rotation_y(0.22 * side * drops) * bend(tips, 0.0, 0.10 * side * gives * (1.0 - drops));
    // Doubled up on the way, straight on the ground; the head comes after.
    let whip = gives * (1.0 - drops);
    s.turns[CHEST] = bend(-0.55 * whip, 0.25 * side * whip, 0.0);
    s.turns[HEAD] = bend(if back { -0.45 * whip + 0.03 * drops } else { 0.30 * whip }, side * (1.25 * drops), 0.0);
    s.turns[ARM_L] = Quat::IDENTITY.slerp(from.turns[ARM_L], 1.0 - gives);
    s.turns[ARM_R] = Quat::IDENTITY.slerp(from.turns[ARM_R], 1.0 - gives);
    (s.turns[FORE_L], s.turns[FORE_R]) = (from.turns[FORE_L].slerp(bend(0.4, 0.0, 0.0), gives), from.turns[FORE_R].slerp(bend(0.4, 0.0, 0.0), gives));
    let s0 = from.turns;
    if k < 0.2 { let e = part(k, 0.0, 0.2); for l in [HIPS, CHEST, HEAD] { s.turns[l] = s0[l].slerp(s.turns[l], e) } s.up = from.up.lerp(s.up, e) }
    // Feet: they stay as long as they can, then lie as the body lies.
    let lies_on = |s: &Stance, limb: Limb, side_of: f32| {
        let hip = b.at(s, limb.parts().0).0;
        let bent = if side_of == side { 0.16 } else { 0.03 };
        let reach = rig::long(b, limb) * 0.97 - bent * z;
        if back { (Vec3::new(hip.x + side_of * 0.10 * z, 0.075 * z, hip.z - reach), Quat::from_rotation_y(-0.35 * side_of) * Quat::from_rotation_x(1.05)) }
        else { (Vec3::new(hip.x + side_of * 0.09 * z, 0.125 * z, hip.z + reach), Quat::from_rotation_y(-0.3 * side_of) * Quat::from_rotation_x(-2.35)) }
    };
    for (limb, of) in [(Limb::FootL, -1.0_f32), (Limb::FootR, 1.0)] {
        let hip_out = b.limbs[limb.parts().0].at.x;
        let stood = (Vec3::new(hip_out * 1.1, bodies::SOLE, 0.0) * z, Quat::IDENTITY);
        let lain = lies_on(&s, limb, of);
        let go = part(k, 0.35, 1.0);
        let mut at = stood.0.lerp(lain.0, go);
        at.y += if back { 0.02 } else { 0.05 } * z * (PI * go).sin();
        let turned = stood.1.slerp(lain.1, go);
        let knees = if back { Vec3::new(0.25 * of, 0.6, -1.0) } else { Vec3::new(of * mix(0.3, 1.0, go), 0.05, -1.0 + go) };
        rig::plant(b, &mut s, limb, at, turned, knees);
    }
    // Hands: thrown out to catch it, and they lie where they came down.
    for (limb, of) in [(Limb::HandL, -1.0_f32), (Limb::HandR, 1.0)] {
        let shoulder = b.at(&s, limb.parts().0).0;
        let hung = rig::end(b, &s, limb).0;
        let far = if of == side { Vec3::new(0.46 * of, 0.0, -0.10 * turn) } else { Vec3::new(0.24 * of, 0.0, if back { -0.38 } else { 0.40 }) };
        let lain = Vec3::new(shoulder.x + far.x * z, 0.045 * z, shoulder.z + far.z * z);
        let go = part(k, 0.40, 0.95);
        let to = hung.lerp(lain, go);
        let to = Vec3::new(to.x, to.y.max(0.045 * z), to.z);
        if go > 0.0 { let to = within(b, &s, limb, to);
            // An elbow comes out to the side, and on toward the head if the hand goes out there too.
            let bends = if of == side { Vec3::new(of, 0.15, 0.0).lerp(Vec3::new(of * 0.3, 0.15, turn), go) } else { Vec3::new(of, 0.15, 0.0) };
            palm_on(b, &mut s, limb, to, bends, if back { Vec3::Y } else { Vec3::NEG_Z }, go); }
    }
    s
}

/// One of those who come along, out of it for a while: on its seat, bowed over, the hands beside it.
pub fn slumped(b: &Body, from: &Stance, t: f32) -> Stance {
    let z = b.size;
    let k = part(t / 0.8, 0.0, 1.0).powf(1.4);
    let mut s = Stance { up: from.up.lerp(Vec3::new(0.0, SITS - HIPS_HIGH, 0.16), k), ..*from };
    for (l, to) in [(HIPS, bend(-0.10, 0.0, 0.03)), (CHEST, bend(-0.42, 0.0, 0.05)), (HEAD, bend(-0.50, 0.10, 0.08))] { s.turns[l] = from.turns[l].slerp(to, k) }
    let legs = [on_heel(-0.20 * z, mix(0.0, -0.60, k) * z, 1.0 * k), on_heel(0.18 * z, mix(0.0, -0.56, k) * z, 0.95 * k)];
    stands_on(b, &mut s, &legs);
    for (limb, side) in [(Limb::HandL, -1.0_f32), (Limb::HandR, 1.0)] {
        let hung = rig::end(b, &s, limb).0;
        let to = hung.lerp(Vec3::new(0.34 * side, 0.045, -0.12) * z, k);
        let to = within(b, &s, limb, to);
        palm_on(b, &mut s, limb, to, Vec3::new(side, 0.1, 0.8), Vec3::NEG_Z, k);
    }
    s
}

/// Lifts the palms if they went below the ground, in a pose that was made without asking where that is.
pub fn above_ground(b: &Body, s: &mut Stance) {
    for limb in [Limb::HandL, Limb::HandR] {
        let at = rig::end(b, s, limb).0;
        if at.y < 0.04 * b.size { rig::reach(b, s, limb, Vec3::new(at.x, 0.045 * b.size, at.z), Vec3::new(if limb == Limb::HandL { -1.0 } else { 1.0 }, 0.6, 0.0)); }
    }
}
