//! How everybody holds themself who sits in something, gets into it or out of it. There is one pose for each
//! moment, worked out from what the rules say: friends see it from outside, and whoever it is looks out
//! of its eyes and sees its hands on the wheel. Hands, feet and hips are put where they belong with
//! [`rig::reach`]; nothing here guesses an arm.

use super::vehicles::{self, PEDALS, TREAD};
use crate::{
    data::{bodies::{Body, SOLE, Stance, man::*}, cabins::{Board, CUSHION, Door, Hinge, Place, Space, Way}, rig::{self, Limb}},
    sim::chunk::CarKind,
};
use glam::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Metres from where a body stands up to where its hips turn.
const HIPS_UP: f32 = 0.94;
/// Metres its soles are kept over what it stands on.
const SOLE_UP: f32 = 0.012;
/// Where the eyes are from where the head turns.
const EYES: Vec3 = Vec3::new(0.0, 0.155, -0.125);
/// How large a gun is that somebody holds.
pub const GUN_SIZE: f32 = 0.9;

/// What somebody holds: where on it the rear sight is and which way that looks, where the hand is that fires it, and
/// where the other one goes: as far ahead as it would like to be, and as near as it may be.
#[derive(Clone, Copy, Debug)]
pub struct Held { pub rear: Vec3, pub sees: Vec3, pub grip: Vec3, pub fore: Vec3, pub near: Vec3 }

/// Everything a pose follows from.
#[derive(Clone, Copy, Debug, Default)]
pub struct How {
    /// What the car does: how its wheel is turned, what is trodden on, and how everybody in it is thrown
    /// about, in radians forward and to the right.
    pub steer: f32,
    pub gas: f32,
    pub brake: f32,
    pub sway: Vec2,
    /// Where they look: to the left of straight ahead, and up.
    pub look: Vec2,
    /// How far they have brought up what they hold.
    pub raise: f32,
    pub held: Option<Held>,
    /// What a shot does to it: metres back, and radians up. How far it is tipped over to be loaded, and its magazine out.
    pub kick: Vec2,
    pub tip: f32,
    pub mag: f32,
    pub board: Option<Board>,
}

/// Somebody in a car, as the car sees them.
#[derive(Clone, Copy, Debug)]
pub struct Rides {
    /// Where the body is put, and how it is turned.
    pub at: Vec3,
    pub turn: Quat,
    pub stance: Stance,
    /// Where they look out from.
    pub eyes: Vec3,
    /// Where what they hold is, and where on it the other hand is.
    pub gun: Option<(Vec3, Quat)>,
    /// (Only the tests ask for it.)
    #[cfg_attr(not(test), allow(dead_code))]
    pub fore: Vec3,
}

/// One moment of a movement: where everything is, as the car sees it. What is turned is given in radians round
/// X, Y and Z: forward is less than nothing, to the left more. Joints are told which way to point as the body
/// sees it.
#[derive(Clone, Copy, Debug, Default)]
struct Frame([Vec3; Self::N]);

/// What each of them is; of those there are two of, the left one comes first.
const HIP: usize = 0;
const TURN: usize = 1;
const BACK: usize = 2;
const FEET: usize = 3;
const HANDS: usize = 5;
const KNEES: usize = 7;
const ELBOWS: usize = 9;
/// How far the toes of either foot are up, in radians: the left one is X, the right one Y.
const TOES: usize = 11;

/// Left and right.
const SIDES: [f32; 2] = [-1.0, 1.0];
const fn v(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }
fn turned(e: Vec3) -> Quat { Quat::from_euler(EulerRot::YXZ, e.y, e.x, e.z) }
fn smooth(k: f32) -> f32 { let k = k.clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
/// The same angle, given so that it is less than half a turn from `to`.
fn near(yaw: f32, to: f32) -> f32 { to + (yaw - to + PI).rem_euclid(TAU) - PI }

impl Frame {
    const N: usize = 12;

    /// The same with one thing somewhere else.
    fn with(mut self, what: usize, at: Vec3) -> Self { self.0[what] = at; self }
    fn both(self, what: usize, at: [Vec3; 2]) -> Self { self.with(what, at[0]).with(what + 1, at[1]) }

    /// Somebody who stands there, looking that way.
    fn stands(at: Vec3, yaw: f32) -> Self {
        let q = Quat::from_rotation_y(yaw);
        let to = |p: Vec3| at + q * p;
        Self::default().with(HIP, to(Vec3::Y * (HIPS_UP - SOLE_UP))).with(TURN, Vec3::Y * yaw)
            .both(FEET, SIDES.map(|s| to(v(0.115 * s, SOLE_UP, 0.0)))).both(HANDS, SIDES.map(|s| to(v(0.33 * s, 0.91, -0.08))))
            .both(KNEES, SIDES.map(|s| v(0.05 * s, 0.0, -1.0))).both(ELBOWS, SIDES.map(|s| v(0.45 * s, -1.0, 0.45)))
    }

    /// Half of one and half of another.
    fn between(&self, o: &Frame) -> Frame {
        let mut f = *self;
        for (a, b) in f.0.iter_mut().zip(&o.0) { *a = a.lerp(*b, 0.5) }
        f
    }

    /// The body that is held like that, and looks there.
    fn takes(&self, body: &Body, look: Vec2) -> Rides {
        let f = &self.0;
        let yaw = Quat::from_rotation_y(f[TURN].y);
        let at = f[HIP] - Vec3::Y * HIPS_UP * body.size;
        let mut s = Stance::default();
        s.turns[HIPS] = Quat::from_euler(EulerRot::YXZ, 0.0, f[TURN].x, f[TURN].z);
        s.turns[CHEST] = turned(f[BACK]);
        // The head looks where they look, as far as a neck lets it, and stays upright.
        let over = yaw * s.turns[HIPS] * s.turns[CHEST];
        let ahead = over * Vec3::NEG_Z;
        let mine = (-ahead.x).atan2(-ahead.z);
        s.turns[HEAD] = over.inverse() * Quat::from_euler(EulerRot::YXZ, mine + (near(look.x, mine) - mine).clamp(-NECK_TURNS, NECK_TURNS), (look.y * 0.8).clamp(-0.6, 0.6), 0.0);
        let own = |p: Vec3| yaw.inverse() * (p - at);
        for (i, l) in Limb::FEET.into_iter().enumerate() {
            // A sole lies on what is under it as long as the ankle lets it.
            let up = f[TOES][i];
            let mut put = |up: f32| {
                let q = Quat::from_rotation_x(up);
                rig::plant(body, &mut s, l, own(f[FEET + i]) + q * Vec3::Y * SOLE * body.size, q, f[KNEES + i]);
                let shin = body.at(&s, l.parts().1).1 * Vec3::Y;
                (-shin.z).atan2(shin.y.max(0.0))
            };
            let leans = -put(up);
            let within = up.clamp(leans - TOES_DOWN, leans + TOES_UP);
            if within != up { put(within); }
        }
        for (i, l) in Limb::HANDS.into_iter().enumerate() { rig::reach(body, &mut s, l, own(f[HANDS + i]), f[ELBOWS + i]); }
        let head = body.place(&s)[HEAD];
        Rides { at, turn: yaw, stance: s, eyes: at + yaw * (head.0 + head.1 * EYES * body.size), gun: None, fore: Vec3::ZERO }
    }
}
/// Radians a foot goes up and down at the ankle, from where it is square to the shin.
const TOES_UP: f32 = 0.45;
const TOES_DOWN: f32 = 0.85;
/// Radians a head turns on its shoulders.
const NECK_TURNS: f32 = 1.35;

/// Where everything is at `k`, of moments that each have their time. It goes through all of them without
/// stopping at any and without ever swinging past one.
fn along(keys: &[(f32, Frame)], k: f32) -> Frame {
    let last = keys.len() - 1;
    let i = keys.iter().rposition(|p| p.0 <= k).unwrap_or(0).min(last.max(1) - 1);
    let (a, b) = (&keys[i], &keys[(i + 1).min(last)]);
    let long = (b.0 - a.0).max(1e-4);
    let t = ((k - a.0) / long).clamp(0.0, 1.0);
    let slope = |j: usize, n: usize| -> Vec3 {
        if j == 0 || j == last { return Vec3::ZERO }
        let (p, q, r) = (&keys[j - 1], &keys[j], &keys[j + 1]);
        let (d, e) = ((q.1.0[n] - p.1.0[n]) / (q.0 - p.0).max(1e-4), (r.1.0[n] - q.1.0[n]) / (r.0 - q.0).max(1e-4));
        // Where it turns round it stands still for a moment; otherwise it goes on evenly.
        let one = |d: f32, e: f32| if d * e <= 0.0 { 0.0 } else { 2.0 * d * e / (d + e) };
        v(one(d.x, e.x), one(d.y, e.y), one(d.z, e.z))
    };
    let (t2, t3) = (t * t, t * t * t);
    let mut f = Frame::default();
    for n in 0..Frame::N {
        f.0[n] = a.1.0[n] * (2.0 * t3 - 3.0 * t2 + 1.0) + slope(i, n) * long * (t3 - 2.0 * t2 + t) + b.1.0[n] * (3.0 * t2 - 2.0 * t3) + slope((i + 1).min(last), n) * long * (t3 - t2);
    }
    f
}

// ---- Sitting ----

/// Where somebody sits in it and what their hands and feet do there.
fn sits(kind: CarKind, seat: u8, how: &How) -> Frame {
    let p = kind.place(seat);
    let q = Quat::from_rotation_y(p.faces);
    let to = |o: Vec3| p.hips + q * o;
    let sole = p.floor - p.hips.y + SOLE_UP;
    let drives = seat == 0;
    // What throws the car about throws those in it, from the hips up, whatever way they sit.
    let sway = q.inverse() * v(how.sway.y, 0.0, -how.sway.x);
    let mut f = Frame::default().with(HIP, p.hips).with(TURN, v(p.leans, p.faces, 0.0)).with(BACK, v(sway.z, 0.0, -sway.x))
        .both(KNEES, SIDES.map(|s| v(0.10 * s, 1.0, -0.6))).both(ELBOWS, SIDES.map(|s| v(0.55 * s, -1.0, 0.30)));
    let lap = SIDES.map(|s| to(v(0.125 * s, 0.155, -0.27)));
    match p.space {
        Space::Front if drives => {
            f = f.both(FEET, feet_on_pedals(p, how)).with(TOES, v(PEDAL_LIES, PEDAL_LIES, 0.0)).both(HANDS, SIDES.map(|s| vehicles::grip(kind, s, how.steer))).both(ELBOWS, SIDES.map(|s| v(0.42 * s, -1.0, 0.2)));
            // The shoulders go a little with the wheel.
            f.0[BACK].y += vehicles::turned(kind, how.steer) * 0.10;
        }
        Space::Front => f = f.both(FEET, [to(v(-p.apart, sole, -p.ahead)), to(v(p.apart, sole, -p.ahead + 0.06))]).both(HANDS, lap),
        Space::Rear | Space::Bed => f = f.both(FEET, [to(v(-p.apart, sole, -p.ahead)), to(v(p.apart, sole, -p.ahead + 0.02))]).both(HANDS, lap),
        Space::Saddle => {
            f = f.both(FEET, SIDES.map(|s| to(v(p.apart * s, sole, -p.ahead)))).both(KNEES, SIDES.map(|s| v(0.35 * s, 0.3, -1.0)));
            // Into the bend, not out of it.
            f.0[BACK].z *= -0.6;
            if drives {
                f.0[BACK] += v(-0.04 - 0.05 * how.gas, vehicles::turned(kind, how.steer) * 0.5, 0.0);
                f = f.both(HANDS, SIDES.map(|s| vehicles::grip(kind, s, how.steer))).both(ELBOWS, SIDES.map(|s| v(0.9 * s, -0.5, 0.35)));
            } else {
                // Hands round whoever drives: on their sides, over the belt.
                let front = kind.place(0).hips;
                f = f.both(HANDS, SIDES.map(|s| front + v(0.285 * s, 0.17, 0.02))).both(ELBOWS, SIDES.map(|s| v(s, -0.5, 0.4)));
            }
        }
    }
    f
}

/// Which way a pedal goes when it is trodden on.
const TREADS: Vec3 = Vec3::new(0.0, -0.5 * TREAD, -0.85 * TREAD);
/// Radians a pedal leans away from the foot.
const PEDAL_LIES: f32 = 0.86;

/// The left foot rests on the clutch, the right one treads on the gas or the brake.
fn feet_on_pedals(p: &Place, how: &How) -> [Vec3; 2] {
    let (gas, brake) = (pedal_at(p, 2) + TREADS * how.gas, pedal_at(p, 1) + TREADS * how.brake);
    [pedal_at(p, 0), gas.lerp(brake, smooth(how.brake * 3.0))]
}
/// Where the sole of a foot is that rests on a pedal.
fn pedal_at(p: &Place, n: usize) -> Vec3 { v(p.hips.x + PEDALS[n], p.floor + 0.105, p.hips.z - p.ahead) }
/// Where a pedal is drawn and how it lies: square to the shin above it, right under the sole.
pub fn pedal(kind: CarKind, n: usize, how: &How) -> (Vec3, Quat) {
    let down = TREADS * match n { 1 => how.brake, 2 => how.gas, _ => 0.0 };
    let q = Quat::from_rotation_x(-PEDAL_LIES);
    (pedal_at(kind.place(0), n) + down + q * v(0.0, 0.03, -0.012), q)
}

/// In how many steps the other hand comes nearer until the arm is long enough.
const NEARER: usize = 16;
/// Metres from the eye to the rear sight.
const RELIEF: f32 = 0.22;
/// Radians the shoulders turn on the hips, and the hips on a seat.
const CHEST_TURNS: f32 = 0.95;
/// Radians up a barrel points over the head of who drives a bike, and over the roof of a cab.
const STEEPEST: f32 = 0.75;
const OVER_A_ROOF: f32 = 0.10;
/// How far somebody gets up from a bench to look over a cab.
const RISES: f32 = 0.42;
const SHOULDER_AHEAD: f32 = 0.25;
const HIPS_TURN: f32 = 0.70;
/// Radians from where a seat looks at which somebody in the open begins to turn about on it, and has turned; and how high their
/// feet go on the way (m).
const TURNS_ABOUT: (f32, f32) = (1.15, 2.1);
const STEPS_OVER: f32 = 0.22;
/// How far out, up and back the hips of somebody go who leans out of a window (m), and how far over they lean (radians).
const LEANS: Vec3 = Vec3::new(0.34, 0.30, 0.0);
const LEANS_OVER: f32 = 0.42;
/// From how far round on, and within how much more, they climb out as far as the sill and sit on it: to shoot at what is behind
/// the car there has to be nothing but air behind the gun. And how much farther out and up that is (m).
const SITS_ON_SILL: (f32, f32) = (1.55, 0.95);
const ON_THE_SILL: Vec3 = Vec3::new(0.30, 0.10, 0.0);
/// How much farther round they turn for that (radians).
const LEANS_ROUND: f32 = 1.35;

/// Somebody who holds a gun: upright between the knees, or up at the eye and out over the sill.
fn holds(kind: CarKind, seat: u8, mut f: Frame, how: &How, held: &Held, body: &Body) -> Rides {
    let p = kind.place(seat);
    let saddle = p.space == Space::Saddle;
    let raise = smooth(how.raise);
    // On a bike one holds on, for as long as there is nothing to aim at.
    if saddle && raise < 0.02 { return f.takes(body, how.look) }
    let (least, most) = kind.field(seat);
    let look = Vec2::new(near(how.look.x, p.faces), how.look.y.max(-0.55));
    let aim = Vec2::new(look.x.clamp(least, most), look.y);
    let own = aim.x - p.faces;
    // Off the back of the seat, and round toward where they aim: first the shoulders, then all of them.
    let open = !p.space.is_closed();
    // With nothing round them they turn all the way about on the seat, legs and all, to shoot at what is behind.
    let about = if open { PI * smooth((own.abs() - TURNS_ABOUT.0) / (TURNS_ABOUT.1 - TURNS_ABOUT.0)) } else { (own.abs() - CHEST_TURNS).clamp(0.0, HIPS_TURN) };
    let out = kind.leans_out(seat, aim.x) * raise;
    let about = if open { about } else { about + ((own.abs() - CHEST_TURNS - HIPS_TURN).clamp(0.0, LEANS_ROUND)) * out };
    let round = about.copysign(own);
    f.0[TURN].y += round * raise;
    if open && about > 0.0 {
        // The feet go round with them, and over what is in their way.
        let q = Quat::from_rotation_y(round * raise);
        let over = v(0.0, STEPS_OVER * (about * raise).sin(), 0.0);
        for i in 0..2 { f.0[FEET + i] = p.hips + q * (f.0[FEET + i] - p.hips) + over }
    }
    // Out of a window as far as the waist.
    let sill = ON_THE_SILL * smooth((own.abs() - SITS_ON_SILL.0) / SITS_ON_SILL.1);
    f.0[HIP] += v((LEANS.x + sill.x) * p.hips.x.signum(), LEANS.y + sill.y, LEANS.z) * out;
    f.0[TURN].x *= 1.0 - 0.7 * raise;
    // The left shoulder goes ahead, as it does with everybody who shoots.
    f.0[BACK].y += ((own - round).clamp(-CHEST_TURNS, CHEST_TURNS) - SHOULDER_AHEAD) * raise;
    f.0[BACK].x += look.y * 0.25 * raise;
    f.0[TURN].z -= LEANS_OVER * p.hips.x.signum() * out;
    // Over the one before them it points up, and from a bed over the cab.
    let before = if saddle { smooth((1.0 - own.abs() / 0.9) * 1.6) } else if p.space == Space::Bed { smooth((1.0 - aim.x.abs() / 1.35) * 3.0) } else { 0.0 };
    // They half rise for that.
    if p.space == Space::Bed { f.0[HIP] += v(-0.12 * p.hips.x.signum(), RISES, 0.0) * before * raise }
    let first = f.takes(body, look.lerp(aim, raise));
    let steep = aim.y + (aim.y.max(if saddle { STEEPEST } else { OVER_A_ROOF }) - aim.y) * before;
    let straight = Quat::from_rotation_arc(held.sees, Vec3::NEG_Z);
    let q = Quat::from_euler(EulerRot::YXZ, aim.x, steep, 0.0);
    let up = (first.eyes + q * (v(0.0, 0.0, -RELIEF) - straight * held.rear * GUN_SIZE), q * straight);
    let faces = Quat::from_rotation_y(p.faces);
    // Across the chest, below where one looks, its muzzle toward the middle of the car or the open side of a bench.
    let rest = (p.hips + faces * v(0.13, 0.20, -0.24), faces * Quat::from_euler(EulerRot::YXZ, 1.0, 0.55, 0.0));
    let gun = (rest.0.lerp(up.0, raise), rest.1.slerp(up.1, raise));
    let gun = (gun.0 + gun.1 * (v(-0.10, 0.02, -0.02) * how.tip * raise + Vec3::Z * how.kick.x), gun.1 * Quat::from_rotation_x(how.kick.y + 0.34 * how.tip * raise) * Quat::from_rotation_z(-0.62 * how.tip * raise));
    // The left hand is as far along it as an arm is long; it sees to the magazine as well.
    let shoulder = first.at + first.turn * body.place(&first.stance)[ARM_L].0;
    let long = Limb::HANDS[0].reaches(body) * 0.97;
    // Arms are as long as they are: what is held comes to them, and not the other way round.
    let right = first.at + first.turn * body.place(&first.stance)[ARM_R].0;
    let mut gun = gun;
    for _ in 0..4 { for (from, on) in [(shoulder, held.near), (right, held.grip)] {
        let way = from - (gun.0 + gun.1 * on * GUN_SIZE);
        gun.0 += way.normalize_or_zero() * (way.length() - long).max(0.0);
    } }
    let fore = (0..=NEARER).map(|n| held.fore.lerp(held.near, n as f32 / NEARER as f32)).find(|o| shoulder.distance(gun.0 + gun.1 * *o * GUN_SIZE) <= long).unwrap_or(held.near);
    let hands = [fore.lerp(v(0.0, -0.20 - 0.22 * how.mag, -0.02), how.tip), held.grip].map(|o| gun.0 + gun.1 * o * GUN_SIZE);
    let hands = if saddle { [0, 1].map(|i| f.0[HANDS + i].lerp(hands[i], raise)) } else { hands };
    let r = f.both(HANDS, hands).both(ELBOWS, SIDES.map(|s| v(0.35 * s, -1.0, 0.25))).takes(body, look.lerp(aim, raise));
    Rides { gun: Some(gun), fore, ..r }
}

// ---- In and out ----

/// Where a hand is on a door that is open so far: outside or inside of it.
fn on_door(kind: CarKind, d: &Door, open: f32, inside: bool) -> Vec3 {
    let (by, q) = d.hinge.opened(open);
    q * vehicles::handles(kind, d)[usize::from(inside)] + by
}

/// The side of a car somebody comes from: what is said of the right side, said of that one.
#[derive(Clone, Copy)]
struct Side(f32);
impl Side {
    /// So far out from the middle of the car, up, and back.
    fn to(self, out: f32, up: f32, back: f32) -> Vec3 { v(out * self.0, up, back) }
    /// Of a pair, the one nearer to the car and the one farther off, for somebody who looks ahead.
    fn pair(self, inner: Vec3, outer: Vec3) -> [Vec3; 2] {
        let (i, o) = (v(inner.x * self.0, inner.y, inner.z), v(outer.x * self.0, outer.y, outer.z));
        if self.0 < 0.0 { [o, i] } else { [i, o] }
    }
    /// Which of a pair is the outer one.
    fn outer(self) -> usize { usize::from(self.0 > 0.0) }
}

/// The parts of the way through a door at which a hand is on the handle, and lets go of it.
const TAKES_HOLD: f32 = 0.10;
const PULLS: f32 = 0.19;

/// Through a door that is as far open as `board` has it.
fn by_door(kind: CarKind, door: u8, board: &Board, seated: Frame) -> Vec<(f32, Frame)> {
    let d = &kind.doors()[usize::from(door)];
    let p = kind.place(door);
    let s = Side(d.mid.x.signum());
    let slides = matches!(d.hinge, Hinge::Slides { .. });
    let (wall, seat, z, sill) = (d.mid.x.abs(), p.hips.x.abs(), p.hips.z, p.floor);
    let spot = Frame::stands(board.spot, near(board.yaw, s.0));
    // One hand on the handle: the one that is nearer to it.
    let mut ready = Frame::stands(kind.stands(door, s.0), s.0 * if slides { 1.35 } else { 0.8 }).with(BACK, v(-0.35, 0.0, 0.0));
    ready.0[HANDS + s.outer()] = on_door(kind, d, 0.0, false);
    // A high floor has a step before it, and a handle as high as a shoulder.
    let high = sill > 0.8;
    if high { ready.0[ELBOWS + s.outer()] = v(0.35 * s.0, -0.75, 0.5) }
    let (step, lift) = if high { (0.56, 0.44) } else { (0.0, 0.0) };
    // Beside the open door, ducking under the roof; then in with the head and one leg, and down.
    let before = Frame::stands(Vec3::ZERO, s.0 * 0.45).with(HIP, s.to(wall + 0.34, 0.88 + lift, z + 0.10)).with(TURN, v(-0.10, s.0 * 0.40, s.0 * 0.20)).with(BACK, v(-0.35, 0.0, s.0 * 0.15))
        .both(FEET, s.pair(v(wall + if high { 0.07 } else { 0.20 }, step + SOLE_UP, z - 0.02), v(wall + 0.42, SOLE_UP + step * 0.4, z + 0.10)))
        .both(HANDS, s.pair(v(wall + 0.10, 1.05 + lift, z - 0.22), v(wall + 0.50, 1.02 + lift, z - 0.14)));
    let within = Frame::default().with(HIP, s.to(wall + 0.10, p.hips.y + 0.14, z + 0.05)).with(TURN, v(-0.12, s.0 * 0.28, s.0 * 0.50)).with(BACK, v(-0.40, 0.0, s.0 * 0.35))
        .both(FEET, s.pair(v(seat + 0.08, sill + 0.08, z - 0.42), v(wall + if high { 0.08 } else { 0.24 }, step + 0.03, z - 0.08)))
        .both(HANDS, s.pair(v(seat - 0.10, p.hips.y + 0.36, z - 0.42), v(wall + 0.20, p.hips.y + 0.36, z - 0.30)))
        .both(KNEES, s.pair(v(0.0, 1.0, -0.8), v(0.25, 0.3, -1.0))).both(ELBOWS, s.pair(v(-0.2, -1.0, 0.2), v(0.3, -1.0, 0.3)));
    // The hand stays on the handle for as long as the door is only being pulled.
    let mut pulls = ready.between(&before);
    pulls.0[HANDS + s.outer()] = on_door(kind, d, Board::open_at(PULLS), false);
    let down = seated.with(HIP, seated.0[HIP] + s.to(0.07, 0.05, 0.0)).with(TURN, v(0.0, s.0 * 0.10, s.0 * 0.10)).with(BACK, v(-0.30, 0.0, 0.0))
        .both(FEET, s.pair(v(seat - 0.02, sill + 0.09, z - 0.50), v(wall - 0.06, sill + 0.20, z - 0.36)))
        .both(HANDS, s.pair(v(seat - 0.14, p.hips.y + 0.34, z - 0.36), v(wall - 0.12, p.hips.y + 0.36, z - 0.34)));
    // It is pulled shut by a strap.
    let mut shut = seated;
    if !slides { shut.0[HANDS + s.outer()] = on_door(kind, d, board.opens(kind, door), true) }
    vec![(0.0, spot), (TAKES_HOLD, ready), (PULLS, pulls), (0.30, before), (0.48, within), (0.66, down), (0.86, shut), (1.0, seated)]
}

/// Metres over the road of the step on the side of a bed.
pub const STEP_UP: f32 = 0.44;
/// A bed whose side is higher than this takes another rung to get over.
const ANOTHER_RUNG: f32 = 1.4;

/// Over the side of a bed: a foot on the step, one on the bench, down, and onto it.
fn over_side(kind: CarKind, door: u8, board: &Board, seated: Frame) -> Vec<(f32, Frame)> {
    let d = &kind.doors()[usize::from(door)];
    let p = kind.place(door);
    let s = Side(d.mid.x.signum());
    let (wall, z, top, seat, bench) = (d.mid.x.abs() + d.half.x, p.hips.z, d.mid.y + d.half.y, p.hips.x.abs(), p.hips.y - CUSHION + SOLE_UP);
    let yaw = p.faces;
    // They look inward, so that of a pair one is toward the front of the car and one toward the back.
    let pair = |front: Vec3, back: Vec3| { let (f, b) = (s.to(front.x, front.y, front.z), s.to(back.x, back.y, back.z)); if s.0 < 0.0 { [f, b] } else { [b, f] } };
    let rail = |out: f32, up: f32| pair(v(wall - out, top + 0.055 + up, z - 0.27), v(wall - out, top + 0.055 + up, z + 0.27));
    let knees = [v(0.0, 0.6, -1.0); 2];
    let spot = Frame::stands(board.spot, near(board.yaw, yaw));
    let ready = Frame::stands(kind.stands(door, s.0), yaw).both(HANDS, rail(0.02, 0.0)).with(BACK, v(-0.15, 0.0, 0.0)).both(ELBOWS, SIDES.map(|s| v(0.5 * s, -0.8, 0.5)));
    let on_step = ready.with(HIP, s.to(wall + 0.30, STEP_UP + 0.80, z)).both(FEET, pair(v(wall + 0.12, STEP_UP + SOLE_UP, z - 0.08), v(wall + 0.34, 0.24, z + 0.14))).both(KNEES, knees).with(BACK, v(-0.35, 0.0, 0.0));
    let mut keys = vec![(0.0, spot), (0.09, ready), (0.22, on_step)];
    let more = if top > ANOTHER_RUNG { 0.10 } else { 0.0 };
    if more > 0.0 { keys.push((0.32, on_step.with(HIP, s.to(wall + 0.30, STEP_UP + 1.16, z)).both(FEET, pair(v(wall + 0.13, STEP_UP + 0.06, z - 0.08), v(wall + 0.15, STEP_UP + 0.44, z + 0.14))))) }
    let astride = ready.with(HIP, s.to(wall + 0.10, top + 0.34, z)).with(BACK, v(-0.60, 0.0, 0.0)).with(TURN, v(-0.15, yaw, 0.0)).both(KNEES, knees)
        .both(FEET, pair(v(wall + 0.20, top - 0.42, z - 0.10), v(wall - 0.10, top + 0.15, z + 0.13))).both(HANDS, rail(0.0, 0.0));
    let on_bench = astride.with(HIP, s.to(seat + 0.06, bench + 0.72, z)).with(BACK, v(-0.55, 0.0, 0.0))
        .both(FEET, pair(v(wall + 0.05, top + 0.18, z - 0.13), v(seat + 0.02, bench, z + 0.12))).both(HANDS, rail(0.02, 0.10));
    let over = on_bench.with(HIP, s.to(seat - 0.20, bench + 0.62, z)).with(BACK, v(-0.35, 0.0, 0.0))
        .both(FEET, pair(v(seat - 0.40, bench + 0.10, z - 0.13), v(seat, bench, z + 0.12))).both(HANDS, pair(v(seat - 0.35, bench + 0.60, z - 0.35), v(seat - 0.35, bench + 0.60, z + 0.35)));
    let mut sinks = seated.with(HIP, seated.0[HIP] + s.to(-0.12, 0.20, 0.0)).with(BACK, v(-0.35, 0.0, 0.0)).with(TURN, v(-0.1, yaw, 0.0));
    sinks.0[FEET + usize::from(s.0 < 0.0)] += s.to(0.10, 0.12, 0.0);
    keys.extend([(0.34 + more, astride), (0.50 + more, on_bench), (0.64 + more * 0.7, over), (0.82 + more * 0.3, sinks), (1.0, seated)]);
    keys
}

/// Onto a bike: the leg on its side goes over the saddle, the other one stays.
fn astride(kind: CarKind, seat: u8, board: &Board, seated: Frame) -> Vec<(f32, Frame)> {
    let p = kind.place(seat);
    let s = Side(if board.spot.x > 0.0 { 1.0 } else { -1.0 });
    let (z, h) = (p.hips.z, p.hips.y);
    let spot = Frame::stands(board.spot, near(board.yaw, 0.0));
    // The near hand takes hold first, the other one once the leg is over.
    let far = s.pair(v(0.30, h + 0.12, z - 0.24), v(0.42, h + 0.30, z - 0.32));
    let grips = SIDES.map(|side| vehicles::grip(kind, side, 0.0));
    let first = if seat == 0 { let mut n = far; n[s.outer()] = grips[s.outer()]; n } else { far };
    let ready = Frame::stands(kind.stands(seat, s.0), 0.0).both(HANDS, first);
    let raised = ready.with(HIP, s.to(0.40, h + 0.09, z + 0.03)).with(TURN, v(-0.05, 0.0, -s.0 * 0.30)).with(BACK, v(-0.15, 0.0, -s.0 * 0.1))
        .both(FEET, s.pair(v(0.20, h + 0.02, z - 0.08), v(0.50, SOLE_UP, z + 0.02))).both(KNEES, s.pair(v(-0.1, 1.0, -0.8), v(0.1, 0.0, -1.0)));
    let over = raised.with(HIP, s.to(0.24, h + 0.10, z + 0.01)).with(TURN, v(-0.1, 0.0, -s.0 * 0.22))
        .both(FEET, s.pair(v(-0.12, h + 0.13, z - 0.08), v(0.46, SOLE_UP, z))).both(HANDS, if seat == 0 { grips } else { far });
    let sinks = seated.with(HIP, s.to(0.06, h + 0.05, z)).both(FEET, s.pair(v(-0.30, h - 0.20, z - 0.14), v(0.42, 0.05, z - 0.02)));
    vec![(0.0, spot), (0.12, ready), (0.34, raised), (0.54, over), (0.76, sinks), (1.0, seated)]
}

// ---- What was found by trying ----
//
// The moments above are where one would guess that everything is. With only these, a knee goes through a door and
// a hat through a roof. How far each has to be from there was found by trying, over and over, until nothing went
// through anything at any time on the way, and everything still moved evenly. Change a car or a moment and
// `rides_tests` says what goes through what.

/// How far one moment is from the guess: hips, how they are turned, the back, the foot and the hand nearer to the
/// car (or to its front, at a bed) and then the other two. Out from the middle of the car, up, and back.
type Shift = [Vec3; 7];

/// Hand on the door, pulling it, beside it, half in, down, and shutting it.
const BY_DOOR: [Shift; 6] = [
    [v(0.27, -0.12, -0.07), v(-0.38, 0.62, 0.14), v(-0.06, 0.34, 0.16), v(0.05, 0.10, -0.15), v(-0.09, 0.06, -0.04), v(-0.01, 0.05, -0.03), v(0.0, 0.0, 0.0)],
    [v(0.33, -0.17, 0.11), v(-0.08, 0.42, 0.02), v(-0.20, 0.26, 0.30), v(0.13, 0.09, 0.01), v(-0.02, 0.06, 0.11), v(0.0, -0.03, 0.19), v(0.0, 0.0, 0.0)],
    [v(0.33, -0.14, 0.18), v(0.22, 0.0, 0.02), v(-0.22, -0.02, 0.26), v(0.10, 0.24, 0.05), v(0.03, 0.11, 0.16), v(0.02, -0.06, 0.31), v(0.23, 0.06, -0.11)],
    [v(0.15, -0.04, 0.04), v(-0.02, -0.16, -0.08), v(0.08, -0.16, -0.06), v(0.20, 0.04, -0.02), v(0.08, 0.16, 0.04), v(0.26, -0.03, 0.20), v(0.23, -0.05, -0.16)],
    [v(0.16, -0.07, 0.02), v(-0.04, -0.06, 0.0), v(0.28, -0.30, 0.16), v(0.06, -0.04, -0.02), v(0.06, -0.16, 0.09), v(-0.08, 0.04, 0.07), v(0.22, -0.06, -0.12)],
    [v(0.07, -0.04, 0.03), v(-0.02, 0.02, 0.0), v(-0.08, -0.02, 0.24), v(-0.01, -0.01, 0.01), v(0.01, 0.05, 0.03), v(-0.26, 0.09, -0.10), v(0.11, -0.16, -0.53)],
];
/// The same up a step, into a truck.
const BY_HIGH_DOOR: [Shift; 6] = [
    [v(0.27, -0.12, -0.07), v(-0.38, 0.62, 0.14), v(-0.06, 0.34, 0.16), v(0.05, 0.10, -0.15), v(-0.09, 0.06, -0.04), v(-0.01, 0.05, -0.03), v(0.0, 0.0, 0.0)],
    [v(0.37, -0.17, 0.17), v(-0.08, 0.42, 0.02), v(-0.20, 0.26, 0.30), v(0.13, 0.09, 0.01), v(-0.02, 0.06, 0.11), v(0.0, -0.03, 0.19), v(0.0, 0.0, 0.0)],
    [v(0.38, -0.14, 0.24), v(0.22, 0.0, 0.02), v(-0.22, -0.02, 0.26), v(0.10, 0.24, 0.05), v(0.03, 0.11, 0.16), v(0.02, -0.06, 0.31), v(0.23, 0.06, -0.11)],
    [v(0.15, -0.04, 0.04), v(-0.02, -0.16, -0.08), v(0.08, -0.16, -0.06), v(0.2, 0.09, -0.07), v(0.08, 0.16, 0.04), v(0.26, -0.03, 0.20), v(0.23, -0.05, -0.16)],
    [v(0.16, -0.07, 0.02), v(-0.04, -0.06, 0.0), v(0.28, -0.30, 0.16), v(0.05, -0.03, -0.06), v(0.06, -0.11, 0.09), v(-0.08, 0.04, 0.07), v(0.22, -0.06, -0.12)],
    [v(0.07, -0.04, 0.03), v(-0.02, 0.02, 0.0), v(-0.08, -0.02, 0.24), v(-0.01, -0.01, 0.01), v(0.01, 0.05, 0.03), v(-0.26, 0.09, -0.10), v(0.11, -0.16, -0.53)],
];

/// At the side of a pickup: hands on it, on the step, astride it, on the bench, over, and down.
const OVER_LOW: [Shift; 6] = [
    [v(-0.05, 0.12, 0.03), v(0.12, -0.06, -0.10), v(0.02, 0.0, 0.04), v(0.0, 0.14, 0.01), v(0.09, -0.02, 0.0), v(0.17, -0.07, 0.0), v(0.19, -0.11, 0.01)],
    [v(0.22, 0.04, -0.02), v(-0.10, -0.08, 0.08), v(-0.04, -0.14, -0.04), v(0.27, -0.01, -0.01), v(0.14, 0.21, -0.03), v(-0.01, 0.08, -0.02), v(0.02, 0.05, -0.01)],
    [v(0.16, 0.10, -0.01), v(-0.04, -0.26, -0.02), v(-0.12, 0.08, 0.04), v(0.15, 0.09, 0.04), v(0.35, 0.08, 0.0), v(-0.11, 0.09, -0.01), v(-0.11, 0.09, 0.0)],
    [v(0.21, 0.14, -0.03), v(-0.14, 0.02, 0.0), v(-0.08, -0.02, -0.02), v(-0.02, -0.01, 0.0), v(-0.03, 0.20, -0.03), v(-0.17, 0.0, -0.03), v(-0.21, -0.02, 0.04)],
    [v(0.30, 0.08, -0.02), v(0.0, -0.02, 0.04), v(-0.08, -0.02, 0.0), v(0.24, 0.02, 0.0), v(-0.17, 0.06, -0.02), v(0.10, -0.04, -0.02), v(0.12, -0.06, 0.02)],
    [v(0.29, 0.09, 0.0), v(-0.12, 0.0, 0.08), v(-0.16, -0.10, 0.0), v(-0.05, 0.18, -0.02), v(-0.08, 0.03, -0.01), v(-0.23, 0.26, -0.37), v(-0.18, 0.10, 0.37)],
];

/// The same at a truck, with one rung more after the step.
const OVER_HIGH: [Shift; 7] = [
    [v(0.04, 0.09, -0.01), v(0.06, 0.08, 0.02), v(0.06, 0.0, -0.02), v(-0.15, 0.08, 0.10), v(-0.05, -0.14, 0.02), v(0.17, -0.21, -0.02), v(0.17, -0.24, 0.02)],
    [v(0.28, 0.05, -0.01), v(-0.12, -0.10, 0.0), v(0.12, -0.04, -0.04), v(0.11, -0.03, 0.01), v(-0.05, 0.13, 0.04), v(0.02, 0.0, 0.01), v(0.05, 0.0, 0.0)],
    [v(0.16, 0.08, -0.01), v(-0.20, 0.06, -0.20), v(0.0, 0.0, 0.08), v(0.17, 0.25, -0.02), v(0.24, 0.02, 0.02), v(-0.06, 0.05, 0.04), v(-0.01, 0.08, 0.0)],
    [v(0.08, 0.11, 0.0), v(-0.08, -0.20, 0.06), v(0.04, 0.10, -0.12), v(0.17, 0.08, 0.05), v(0.30, 0.0, 0.01), v(-0.12, 0.17, 0.01), v(-0.03, 0.12, -0.01)],
    [v(0.13, 0.07, 0.0), v(-0.02, -0.02, 0.0), v(-0.04, 0.02, -0.04), v(-0.04, -0.03, 0.02), v(0.0, 0.20, -0.05), v(-0.25, -0.02, -0.01), v(-0.21, -0.04, 0.05)],
    [v(0.28, 0.07, -0.01), v(0.0, 0.0, 0.0), v(-0.10, 0.0, 0.0), v(0.30, 0.0, 0.0), v(-0.18, 0.07, -0.03), v(0.12, -0.08, -0.02), v(0.12, -0.04, 0.04)],
    [v(0.24, 0.08, 0.0), v(0.0, 0.02, 0.0), v(-0.16, -0.06, 0.0), v(-0.05, 0.18, -0.02), v(-0.06, 0.06, -0.01), v(-0.20, 0.20, -0.37), v(-0.20, 0.20, 0.37)],
];

/// Onto a bike, to drive it: hands on, leg up, leg over, and down.
const ASTRIDE_FIRST: [Shift; 4] = [
    [v(0.26, 0.0, 0.04), v(0.0, 0.56, 0.0), v(-0.12, 0.36, 0.04), v(0.08, 0.14, 0.12), v(-0.10, 0.04, -0.02), v(0.04, -0.12, 0.16), v(0.12, -0.14, 0.06)],
    [v(0.16, 0.0, -0.16), v(-0.08, 0.0, 0.16), v(0.08, 0.04, 0.12), v(0.12, -0.16, 0.0), v(-0.02, 0.02, -0.04), v(-0.16, 0.04, -0.08), v(0.14, 0.06, 0.0)],
    [v(0.0, 0.08, -0.16), v(0.0, 0.0, 0.12), v(0.0, 0.0, 0.0), v(0.04, 0.0, -0.04), v(-0.04, 0.12, 0.08), v(0.16, 0.04, 0.10), v(0.04, 0.08, -0.08)],
    [v(-0.08, 0.08, -0.08), v(0.08, 0.0, -0.04), v(0.0, 0.0, -0.08), v(0.02, 0.06, -0.04), v(0.16, 0.24, -0.02), v(-0.02, 0.0, 0.0), v(-0.02, 0.02, -0.04)],
];

/// And behind whoever drives.
const ASTRIDE_SECOND: [Shift; 4] = [
    [v(0.12, 0.0, 0.04), v(0.0, 0.12, -0.04), v(-0.04, 0.0, 0.08), v(0.10, 0.11, 0.09), v(-0.10, 0.0, -0.05), v(-0.01, -0.03, 0.23), v(0.08, -0.16, 0.02)],
    [v(-0.01, 0.12, 0.08), v(0.08, -0.08, 0.0), v(-0.04, -0.04, 0.08), v(0.08, -0.24, 0.08), v(0.01, 0.0, 0.0), v(-0.04, 0.18, -0.04), v(0.05, 0.04, -0.01)],
    [v(-0.05, 0.12, 0.08), v(0.02, -0.04, 0.02), v(0.0, -0.02, 0.0), v(0.01, -0.08, -0.12), v(0.01, 0.03, -0.01), v(-0.20, 0.06, -0.04), v(-0.02, -0.01, -0.08)],
    [v(-0.03, 0.16, 0.08), v(-0.08, -0.06, -0.08), v(-0.18, 0.0, -0.04), v(-0.14, 0.09, 0.02), v(0.12, 0.32, -0.08), v(0.08, 0.02, 0.13), v(0.02, 0.09, 0.05)],
];

/// From one seat over to the one on its right, in front past the wheel and the lever, and behind.
const OVER_IN_FRONT: [Shift; 2] = [
    [v(0.15, 0.05, 0.08), v(-0.16, -0.10, 0.20), v(-0.26, 0.02, 0.0), v(-0.13, 0.08, 0.02), v(0.29, 0.23, 0.21), v(-0.04, 0.16, -0.10), v(0.17, 0.13, -0.16)],
    [v(-0.02, 0.11, 0.08), v(-0.30, -0.14, -0.22), v(-0.68, 0.16, 0.02), v(-0.01, 0.18, 0.11), v(0.12, 0.14, 0.11), v(-0.35, 0.35, -0.35), v(0.35, 0.35, -0.35)],
];
/// The same where one sits high, close under a flat wheel.
const OVER_IN_A_CAB: [Shift; 2] = [
    [v(0.07, 0.05, 0.08), v(-0.08, -0.16, 0.10), v(-0.28, 0.08, 0.18), v(-0.14, 0.09, 0.02), v(0.16, 0.34, 0.29), v(0.05, 0.11, -0.08), v(0.18, 0.12, -0.14)],
    [v(-0.06, 0.11, 0.0), v(-0.12, -0.24, -0.22), v(-0.78, 0.06, -0.06), v(-0.10, 0.20, 0.05), v(0.06, 0.10, 0.14), v(-0.35, 0.35, -0.33), v(0.35, 0.35, -0.35)],
];
const OVER_BEHIND: [Shift; 2] = [
    [v(0.07, -0.04, 0.08), v(-0.32, -0.06, 0.0), v(-0.78, -0.08, 0.02), v(-0.04, 0.05, -0.08), v(0.04, 0.05, 0.0), v(-0.31, 0.23, -0.24), v(0.35, 0.35, -0.25)],
    [v(0.05, -0.04, 0.08), v(-0.32, 0.0, 0.02), v(-0.78, -0.02, -0.26), v(-0.05, 0.03, -0.02), v(0.13, 0.05, -0.09), v(-0.35, 0.35, -0.24), v(0.35, 0.35, -0.25)],
];
/// From one bench of a bed to the other: up, a step, round, and down.
const OVER_A_BED: [Shift; 2] = [
    [v(-0.25, 0.47, 0.14), v(-0.48, 0.04, -0.12), v(-0.94, -0.22, -0.08), v(-0.07, 0.16, -0.07), v(-0.02, 0.12, 0.02), v(0.33, 0.31, -0.35), v(0.35, 0.0, 0.23)],
    [v(0.26, 0.44, 0.17), v(-0.48, -0.06, 0.0), v(-0.94, 0.18, 0.32), v(0.03, 0.12, 0.02), v(0.08, 0.14, -0.06), v(-0.33, 0.0, 0.30), v(-0.35, 0.31, -0.35)],
];

/// Moves the moments on the way in to where nothing touches.
fn shift(kind: CarKind, door: u8, side: Side, keys: &mut [(f32, Frame)]) {
    let bed = kind.place(door).space == Space::Bed;
    let by: &[Shift] = match kind.place(door).space {
        Space::Saddle if door == 0 => &ASTRIDE_FIRST,
        Space::Saddle => &ASTRIDE_SECOND,
        Space::Bed if kind == CarKind::Truck => &OVER_HIGH,
        Space::Bed => &OVER_LOW,
        _ if kind == CarKind::Truck => &BY_HIGH_DOOR,
        _ => &BY_DOOR,
    };
    // Which of a pair comes first: they who climb look inward, everybody else ahead.
    shifts(side.0, if (side.0 > 0.0) != bed { (0, 1) } else { (1, 0) }, keys, by);
}
/// Moves all but the first and what comes after the last there is something for.
fn shifts(side: f32, (first, second): (usize, usize), keys: &mut [(f32, Frame)], by: &[Shift]) {
    for ((_, f), o) in keys.iter_mut().skip(1).zip(by) {
        let at = |p: Vec3| v(p.x * side, p.y, p.z);
        let turn = |p: Vec3| v(p.x, p.y * side, p.z * side);
        for (n, by) in [(HIP, at(o[0])), (TURN, turn(o[1])), (BACK, turn(o[2])), (FEET + first, at(o[3])), (FEET + second, at(o[4])), (HANDS + first, at(o[5])), (HANDS + second, at(o[6]))] { f.0[n] += by }
    }
}

/// Metres of one step on the way to a door, and how high a foot is lifted for it.
const PACE: f32 = 0.34;
const FOOT_LIFTS: f32 = 0.07;

/// The way from where somebody stood to where they take hold: with steps, not sliding.
fn walks_up(from: &Frame, to: &Frame, t: f32, f: &mut Frame) {
    let far = (from.0[HIP] - to.0[HIP]).with_y(0.0).length();
    let steps = ((far / PACE).ceil() as usize).max(1) + 1;
    let now = t.clamp(0.0, 1.0) * steps as f32;
    // Where a foot is after so many steps, that takes every other one.
    let after = |n: usize| (n as f32 / (steps - 1) as f32).min(1.0);
    for i in 0..2 {
        let (mut at, mut up) = (0.0, 0.0);
        for n in (0..steps).filter(|n| n % 2 == i) {
            let u = smooth(now - n as f32);
            at += (after(n + 1) - at) * u;
            up += (u * PI).sin();
        }
        f.0[FEET + i] = from.0[FEET + i].lerp(to.0[FEET + i], at) + Vec3::Y * FOOT_LIFTS * up;
    }
}

/// Over to the seat beside: always told from the left one to the right one, and gone backwards the other way.
fn across(kind: CarKind, from: u8, to: u8, k: f32, quiet: &How) -> Frame {
    let k = k.clamp(0.0, 1.0);
    let (left, right, k) = if kind.place(from).hips.x < kind.place(to).hips.x { (from, to, k) } else { (to, from, 1.0 - k) };
    let (a, b) = (sits(kind, left, quiet), sits(kind, right, quiet));
    let mut keys = [(0.0, a), (0.33, a), (0.67, b), (1.0, b)];
    for (_, f) in &mut keys[1..3] { let (l, r) = (a.0, b.0); let t = if f.0[HIP] == l[HIP] { 0.33 } else { 0.67 }; for n in 0..Frame::N { f.0[n] = l[n].lerp(r[n], t) } }
    let by = match kind.place(from).space { Space::Front if matches!(kind, CarKind::Van | CarKind::Truck) => &OVER_IN_A_CAB, Space::Front => &OVER_IN_FRONT, Space::Bed => &OVER_A_BED, _ => &OVER_BEHIND };
    shifts(1.0, (0, 1), &mut keys, by);
    along(&keys, k)
}

/// Somebody in that seat, or on the way to it.
pub fn pose(body: &Body, kind: CarKind, seat: u8, how: &How) -> Rides {
    let Some(board) = how.board.filter(|b| b.k < 1.0) else {
        let f = sits(kind, seat, how);
        if seat != 0 && let Some(h) = &how.held { return holds(kind, seat, f, how, h, body) }
        return f.takes(body, how.look);
    };
    // Whoever is on the way holds nothing but the car.
    let quiet = How { sway: how.sway * board.k * board.k, ..*how };
    let door = match board.way {
        Way::Across(from) => return across(kind, from, seat, smooth(board.k), &quiet).takes(body, how.look),
        // Nobody comes by a door that is not there, whatever is said.
        Way::Door(door) => door.min(kind.doors().len() as u8 - 1),
    };
    // By a door one gets to its own seat.
    let seated = sits(kind, door, &quiet);
    let mut keys = match kind.place(door).space { Space::Bed => over_side(kind, door, &board, seated), Space::Saddle => astride(kind, door, &board, seated), _ => by_door(kind, door, &board, seated) };
    let side = if kind == CarKind::Bike { board.spot.x } else { kind.doors()[usize::from(door)].mid.x };
    let side = Side(if side > 0.0 { 1.0 } else { -1.0 });
    shift(kind, door, side, &mut keys);
    // The first of them is where they stood; the steps to the second are as long as they are.
    let walks = board.takes(kind).0;
    for k in keys.iter_mut().skip(1) { k.0 = walks + k.0 * (1.0 - walks) }
    let mut f = along(&keys, board.k);
    if board.k < keys[1].0 { walks_up(&keys[0].1, &keys[1].1, board.k / keys[1].0, &mut f) }
    // While the door is pulled the hand goes where its handle goes.
    let (d, through) = (&kind.doors()[usize::from(door)], board.through(kind));
    if d.inside && (TAKES_HOLD..PULLS).contains(&through) { f.0[HANDS + side.outer()] = on_door(kind, d, board.opens(kind, door), false) }
    f.takes(body, how.look)
}

/// The body of somebody who sits in something: what they carry on their back is off, and under a roof what
/// stands up from their head is folded.
pub fn seated(body: &Body) -> Body {
    let mut b = body.clone();
    b.limbs[CHEST].model.parts.retain(|p| p.pos.z < BACK_ROOM);
    b.limbs[HEAD].model.parts.retain(|p| p.pos.y < HEAD_ROOM);
    b
}
/// Metres behind the spine and over the neck up to which there is room.
const BACK_ROOM: f32 = 0.2;
const HEAD_ROOM: f32 = 0.36;
