//! How it looks when something comes one's way: the house on its legs, the bus, the balloons, and all
//! who stand, walk, sleep and wait there. What they do is in [`crate::sim::encounters`].

use super::{vehicles, 
    actors::{Cast, body, stride},
    easel::{Easel, key},
    fx::Fx,
    pastimes::emote_stance,
    props,
    scene::Shine,
};
use crate::{
    data::{bodies::{self, Stance, man::*}, encounters::{Later, Meeting}, foes::Kind, happenings::Prop, stuff::Stuff},
    sim::{
        Game,
        body::{flat, toward},
        chunk::CarKind,
        encounters::{Act, Encounter, light_half, liar_says, swaps, shows_ball_for, swap_seconds, why},
        game::EMOTES_FROM,
    },
};
use bevy::prelude::*;
use oz_core::{model::{BlockModel, Paint as P}, noise::{hash3, smooth}};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Metres from which any of it is drawn, and what flies or is as large as a house.
const SEEN: f32 = 95.0;
const SEEN_LARGE: f32 = 140.0;
/// Seconds something takes to come out of the ground, and to go into it again.
const EASES: f32 = 0.45;
/// How soon what was told is where it is shown, in shares a second.
const FOLLOWS: f32 = 14.0;

const WARM: [f32; 3] = [1.0, 0.72, 0.40];
const COLD: [f32; 3] = [0.55, 0.8, 1.0];
const RED: [f32; 3] = [1.0, 0.16, 0.10];
const GREEN: [f32; 3] = [0.35, 1.0, 0.42];

/// One of them as it is shown: how much of it is there, and where it was last seen.
pub struct Shown {
    e: Encounter,
    there: f32,
    at: Vec3,
    yaw: f32,
}

fn b() -> BlockModel { BlockModel::new() }

/// What everything here is drawn with.
struct Stage<'a> {
    game: &'a Game,
    easel: &'a mut Easel,
    meshes: &'a mut Assets<Mesh>,
    shines: &'a mut Vec<Shine>,
    fx: &'a mut Fx,
    cast: &'a mut Cast,
    dt: f32,
    now: f32,
    /// How much of it is there, from 0 to 1.
    there: f32,
    id: u32,
}

impl Stage<'_> {
    fn root(&self, at: Vec3, turn: Quat, size: f32) -> Transform {
        Transform { translation: at - Vec3::Y * 0.5 * (1.0 - self.there), rotation: turn, scale: Vec3::new(size, size * self.there.max(0.02), size) }
    }
    /// A thing. `n` is which of those that belong to it, `shape` what it looks like.
    fn thing(&mut self, n: usize, shape: u64, at: Vec3, turn: Quat, model: impl FnOnce() -> BlockModel) {
        let t = self.root(at, turn, 1.0);
        self.easel.put(self.meshes, key(("meet", self.id, n)), shape, t, model);
    }
    fn stands(&mut self, n: usize, shape: u64, at: Vec3, yaw: f32, model: impl FnOnce() -> BlockModel) {
        self.thing(n, shape, at, Quat::from_rotation_y(yaw), model);
    }
    /// The same, for what glows and throws no shadow.
    fn glows(&mut self, n: usize, shape: u64, t: Transform, model: impl FnOnce() -> BlockModel) {
        self.easel.light(self.meshes, key(("glow", self.id, n)), shape, t, model);
    }
    fn lit(&mut self, at: Vec3, rgb: [f32; 3], power: f32, reach: f32) {
        self.shines.push(Shine { at, rgb, power: power * self.there, reach });
    }
    /// Somebody: walking when they walk, and otherwise as they stand.
    #[allow(clippy::too_many_arguments)]
    fn somebody(&mut self, n: usize, paint: u8, look: u32, size: f32, at: Vec3, yaw: f32, still: Stance) -> (Vec3, f32) {
        let looks = key(("met", paint, look));
        self.cast.bodies.entry(looks).or_insert_with(|| bodies::person(paint, look));
        self.shape(n, looks, size, at, yaw, still)
    }
    fn of_kind(&mut self, n: usize, kind: Kind, size: f32, at: Vec3, yaw: f32, still: Stance) -> (Vec3, f32) {
        let looks = key(("met kind", kind as u8));
        self.cast.bodies.entry(looks).or_insert_with(|| bodies::of(kind, 1));
        self.shape(n, looks, size, at, yaw, still)
    }
    fn shape(&mut self, n: usize, looks: u64, size: f32, at: Vec3, yaw: f32, still: Stance) -> (Vec3, f32) {
        let who = key(("met one", self.id, n));
        let g = self.cast.goes(who, at, yaw, 2.4 / size.max(0.3), self.dt, self.now);
        let s = self.cast.walks(self.game, who, looks, &g, still, size, self.dt, self.now);
        let root = self.root(g.at, Quat::from_rotation_y(g.yaw), size);
        body(self.easel, self.meshes, &self.cast.bodies[&looks], who, looks, root, &s);
        (g.at, g.yaw)
    }
    /// Something carried or worn: so far to the right of somebody, up, and before them.
    fn with(&mut self, n: usize, shape: u64, of: (Vec3, f32), off: Vec3, model: impl FnOnce() -> BlockModel) -> Vec3 {
        let q = Quat::from_rotation_y(of.1);
        let at = of.0 + q * off;
        self.thing(n, shape, at, q, model);
        at
    }
    fn waves(&self) -> Stance {
        emote_stance(EMOTES_FROM, 0.5 + (self.now * 0.9 + self.id as f32).rem_euclid(1.4))
    }
    /// A ring on the ground, this wide.
    fn ring(&mut self, n: usize, paint: P, at: Vec3, r: f32) {
        self.glows(n, key(("flat ring", paint)), Transform::from_translation(at + Vec3::Y * 0.05).with_scale(Vec3::new(r, 1.0, r)), move || { let mut m = b(); for i in 0..32 { let a = i as f32 * TAU / 32.0; m = m.cube(paint, [a.sin(), 0.0, a.cos()], [0.12, 0.03, 0.03]).rotated([0.0, a.to_degrees(), 0.0]) } m });
    }
}

// ---- What they are made of ----

fn hat(p: P) -> BlockModel { b().cylinder(p, [0.0, 0.0, 0.0], [0.42, 0.03, 0.42]).cylinder(p, [0.0, 0.12, 0.0], [0.26, 0.24, 0.26]).cylinder(P::Carpet, [0.0, 0.04, 0.0], [0.27, 0.05, 0.27]) }
fn lantern() -> BlockModel { b().cube(P::Gunmetal, [0.0, -0.13, 0.0], [0.17, 0.03, 0.17]).cube(P::Gunmetal, [0.0, 0.13, 0.0], [0.17, 0.03, 0.17]).cube(P::Glow, [0.0; 3], [0.11, 0.2, 0.11]).segment(P::Gunmetal, [0.0, 0.14, 0.0], [0.0, 0.26, 0.0], 0.02) }
fn trolley() -> BlockModel {
    let mut m = b().cube(P::Steel, [0.0, 0.42, 0.0], [0.5, 0.03, 0.8]).segment(P::Coral, [-0.26, 1.02, 0.5], [0.26, 1.02, 0.5], 0.05);
    for i in 0..6 { let z = i as f32 * 0.16 - 0.4; for x in [-0.27, 0.27] { m = m.segment(P::Steel, [x * 0.9, 0.42, z], [x, 0.9, z * 1.05], 0.015) } }
    for y in [0.6, 0.76, 0.9] { m = m.segment(P::Steel, [-0.27, y, -0.42], [-0.27, y, 0.42], 0.02).segment(P::Steel, [0.27, y, -0.42], [0.27, y, 0.42], 0.02).segment(P::Steel, [-0.27, y, -0.42], [0.27, y, -0.42], 0.02).segment(P::Steel, [-0.27, y, 0.42], [0.27, y, 0.42], 0.02) }
    for (x, z) in [(-0.22, -0.34), (0.22, -0.34), (-0.22, 0.34), (0.22, 0.34)] { m = m.segment(P::Iron, [x, 0.42, z], [x, 0.12, z], 0.03).cylinder(P::Dark, [x, 0.07, z], [0.14, 0.04, 0.14]).rotated([0.0, 0.0, 90.0]) }
    m.shard(P::Canvas, [0.05, 0.62, 0.05], [0.36, 0.3, 0.5]).cube(P::Glow, [0.0, 0.8, -0.44], [0.12, 0.08, 0.02])
}
fn hideout(n: usize) -> BlockModel {
    match n % 5 {
        0 => b().cylinder(P::Rust, [0.0, 0.5, 0.0], [0.7, 1.0, 0.7]).cylinder(P::Iron, [0.0, 0.3, 0.0], [0.73, 0.05, 0.73]).cylinder(P::Iron, [0.0, 0.7, 0.0], [0.73, 0.05, 0.73]),
        1 => b().cube(P::Oak, [0.0, 0.5, 0.0], [1.0, 1.0, 0.9]).cube(P::Walnut, [0.0, 0.5, -0.46], [1.02, 0.12, 0.02]).segment(P::Walnut, [-0.46, 0.06, -0.47], [0.46, 0.94, -0.47], 0.08),
        2 => b().cube(P::Green, [0.0, 1.02, -0.47], [0.2, 0.03, 0.02]).cube(P::Teal, [0.0, 0.52, 0.0], [0.75, 0.95, 0.8]).cube(P::Navy, [0.0, 1.04, 0.0], [0.82, 0.1, 0.88]).cylinder(P::Dark, [0.38, 0.1, 0.3], [0.2, 0.08, 0.2]).rotated([0.0, 0.0, 90.0]),
        3 => b().cube(P::Carpet, [0.0, 0.35, 0.0], [1.7, 0.4, 0.8]).cube(P::Navy, [0.0, 0.75, 0.35], [1.7, 0.6, 0.2]).cube(P::Navy, [-0.8, 0.6, 0.0], [0.2, 0.4, 0.8]).cube(P::Navy, [0.8, 0.6, 0.0], [0.2, 0.4, 0.8]).cube(P::Mustard, [0.3, 0.65, 0.05], [0.4, 0.36, 0.14]),
        _ => { let mut m = b(); for i in 0..5 { let a = i as f32 * 1.26; m = m.cylinder(P::Dark, [a.sin() * 0.12, 0.13 + i as f32 * 0.22, a.cos() * 0.12], [0.8, 0.22, 0.8]) } m }
    }
}
fn bus() -> BlockModel {
    let mut m = b().cube(P::Coral, [0.0, 0.95, 0.0], [2.5, 0.9, 9.0]).cube(P::Cream, [0.0, 2.6, 0.0], [2.5, 0.5, 9.0]).cube(P::Coral, [0.0, 2.92, 0.0], [2.3, 0.16, 8.6]).cube(P::Dark, [0.0, 0.45, 0.0], [2.3, 0.2, 8.8]).cube(P::Glow, [0.0, 2.62, -4.52], [1.3, 0.3, 0.03]).cube(P::Dark, [-0.18, 2.62, -4.54], [0.06, 0.22, 0.02]).cube(P::Dark, [0.12, 2.62, -4.54], [0.2, 0.05, 0.02]).cube(P::Dark, [0.2, 2.62, -4.54], [0.05, 0.22, 0.02]).cube(P::Screen, [0.0, 1.85, -4.48], [2.2, 0.95, 0.05]);
    for i in 0..7 {
        let z = i as f32 * 1.22 - 3.66;
        for x in [-1.22, 1.22] { m = m.cube(P::Glow, [x, 1.88, z], [0.04, 0.84, 1.0]).cube(P::Cream, [x, 1.88, z + 0.61], [0.08, 0.96, 0.2]) }
        // They sit there, and look ahead.
        if i % 3 != 1 { for x in [-1.25, 1.25] { m = m.cube(P::Dark, [x, 1.62, z], [0.03, 0.3, 0.44]).cube(P::Dark, [x, 1.92, z], [0.03, 0.26, 0.24]) } }
    }
    for (x, z) in [(-1.12, -3.0), (1.12, -3.0), (-1.12, 2.9), (1.12, 2.9)] { m = m.cylinder(P::Dark, [x, 0.48, z], [0.96, 0.3, 0.96]).rotated([0.0, 0.0, 90.0]).cylinder(P::Steel, [x * 1.13, 0.48, z], [0.4, 0.06, 0.4]).rotated([0.0, 0.0, 90.0]) }
    for x in [-0.85, 0.85] { m = m.cube(P::White, [x, 0.85, -4.53], [0.34, 0.24, 0.04]).cube(P::Red, [x, 0.85, 4.53], [0.3, 0.2, 0.04]) }
    m.cube(P::Iron, [0.0, 0.55, -4.6], [2.5, 0.18, 0.14]).cube(P::Burnt, [0.4, 3.16, 1.0], [0.8, 0.3, 0.5]).cube(P::Navy, [-0.3, 3.12, 2.2], [0.6, 0.24, 0.9])
}
fn bomb() -> BlockModel {
    let mut m = b().cylinder(P::Gunmetal, [0.0, 0.55, 0.0], [0.8, 0.9, 0.8]).cylinder(P::Mustard, [0.0, 0.95, 0.0], [0.84, 0.08, 0.84]).cylinder(P::Mustard, [0.0, 0.15, 0.0], [0.84, 0.08, 0.84]).cube(P::Cream, [0.0, 0.62, -0.4], [0.5, 0.44, 0.03]).cube(P::Dark, [-0.12, 0.72, -0.42], [0.06, 0.1, 0.02]).cube(P::Dark, [0.12, 0.72, -0.42], [0.06, 0.1, 0.02]);
    for i in 0..5 { let x = i as f32 * 0.08 - 0.16; m = m.cube(P::Dark, [x, 0.52 + x * x * 2.4, -0.42], [0.085, 0.04, 0.02]) }
    m
}
fn wire(p: P) -> BlockModel { let mut m = b(); let at = |i: usize| { let t = i as f32 / 8.0; [(t * 5.0).sin() * 0.06, 0.9 * (1.0 - t) + 0.06, t * -0.5] }; for i in 0..8 { m = m.segment(p, at(i), at(i + 1), 0.05) } m.cube(p, [0.0, 0.08, -0.55], [0.16, 0.12, 0.16]) }
fn hatch(half: f32) -> BlockModel { let x = 0.5 * half; b().cube(P::Gunmetal, [x, 0.0, 0.0], [1.0, 0.18, 2.0]).cube(P::Mustard, [x, 0.1, 0.8], [0.96, 0.03, 0.14]).cube(P::Mustard, [x, 0.1, -0.8], [0.96, 0.03, 0.14]).cylinder(P::Steel, [x * 0.5, 0.14, 0.0], [0.24, 0.1, 0.24]) }
fn piece(n: usize) -> BlockModel {
    let legs = |mut m: BlockModel, x: f32, z: f32, y: f32| { for (a, c) in [(-x, -z), (x, -z), (-x, z), (x, z)] { m = m.cube(P::Oak, [a, y * 0.5, c], [0.06, y, 0.06]) } m };
    match n % 6 {
        0 | 3 => legs(b().cube(P::Oak, [0.0, 0.46, 0.0], [0.46, 0.06, 0.46]).cube(P::Oak, [0.0, 0.95, 0.2], [0.44, 0.22, 0.05]).cube(P::Oak, [-0.19, 0.7, 0.2], [0.05, 0.5, 0.05]).cube(P::Oak, [0.19, 0.7, 0.2], [0.05, 0.5, 0.05]), 0.19, 0.19, 0.46),
        1 => legs(b().cube(P::Walnut, [0.0, 0.76, 0.0], [1.5, 0.07, 0.9]).cube(P::Linen, [0.1, 0.81, 0.0], [0.5, 0.02, 0.92]), 0.66, 0.36, 0.76),
        2 => b().cube(P::Walnut, [0.0, 1.1, 0.0], [1.1, 1.9, 0.6]).cube(P::Oak, [-0.27, 1.1, -0.31], [0.5, 1.7, 0.03]).cube(P::Oak, [0.27, 1.1, -0.31], [0.5, 1.7, 0.03]).cube(P::Gold, [-0.06, 1.1, -0.34], [0.04, 0.16, 0.03]).cube(P::Gold, [0.06, 1.1, -0.34], [0.04, 0.16, 0.03]).cube(P::Walnut, [-0.4, 0.08, 0.0], [0.12, 0.16, 0.5]).cube(P::Walnut, [0.4, 0.08, 0.0], [0.12, 0.16, 0.5]),
        4 => b().cylinder(P::Gold, [0.0, 0.04, 0.0], [0.34, 0.06, 0.34]).segment(P::Gold, [0.0, 0.0, 0.0], [0.0, 1.4, 0.0], 0.05).cone(P::Linen, [0.0, 1.55, 0.0], [0.5, 0.4, 0.5]).cube(P::Glow, [0.0, 1.38, 0.0], [0.12, 0.1, 0.12]),
        _ => legs(b().cylinder(P::Carpet, [0.0, 0.34, 0.0], [0.46, 0.18, 0.46]), 0.13, 0.13, 0.28),
    }
}
fn house() -> BlockModel {
    let mut m = b().cube(P::Cream, [0.0, 1.5, 0.0], [3.4, 2.4, 3.2]).cube(P::Oak, [0.0, 0.25, 0.0], [3.6, 0.2, 3.4]).cube(P::Coral, [0.0, 1.05, -1.62], [0.85, 1.6, 0.06]).cube(P::Gold, [0.28, 1.0, -1.67], [0.07, 0.07, 0.05]).cube(P::Gold, [0.0, 1.3, -1.67], [0.3, 0.07, 0.03]).cube(P::Brick, [1.0, 4.0, 0.6], [0.5, 1.3, 0.5]);
    for i in 0..7 { let y = 2.75 + i as f32 * 0.2; let w = 3.9 - i as f32 * 0.52; m = m.cube([P::Slate, P::Navy][i % 2], [0.0, y, 0.0], [w, 0.22, 3.7]) }
    for (x, z, s) in [(-1.1, -1.62, [0.7, 0.7, 0.04]), (1.1, -1.62, [0.7, 0.7, 0.04]), (-1.72, 0.0, [0.04, 0.8, 0.9]), (1.72, 0.0, [0.04, 0.8, 0.9]), (0.0, 1.62, [0.9, 0.8, 0.04])] { m = m.cube(P::Glow, [x, 1.65, z], s).cube(P::Oak, [x * 1.005, 1.2, z * 1.01], [s[0].max(0.1) + 0.12, 0.08, s[2].max(0.1) + 0.12]) }
    m.cube(P::Oak, [0.0, 0.14, -1.95], [1.0, 0.12, 0.5]).cube(P::Oak, [0.0, -0.05, -2.25], [1.0, 0.12, 0.4]).shard(P::Rose, [-1.1, 1.32, -1.75], [0.6, 0.2, 0.16])
}
fn leg() -> BlockModel { b().segment(P::Oak, [0.0; 3], [0.0, -1.0, 0.0], 0.26).cube(P::Walnut, [0.0, -1.0, 0.0], [0.36, 0.2, 0.36]) }
fn foot() -> BlockModel { b().segment(P::Oak, [0.0; 3], [0.0, -1.0, 0.0], 0.2).cube(P::Coral, [0.0, -1.02, -0.12], [0.4, 0.18, 0.66]) }
fn bell(p: P) -> BlockModel { b().cone(p, [0.0, -0.3, 0.0], [0.62, 0.7, 0.62]).cylinder(p, [0.0, -0.6, 0.0], [0.66, 0.08, 0.66]).cylinder(P::Iron, [0.0, 0.03, 0.0], [0.1, 0.12, 0.1]).cube(P::Dark, [0.0, -0.68, 0.0], [0.1, 0.12, 0.1]) }
fn coffin() -> BlockModel { b().cube(P::Walnut, [0.0, 0.0, 0.0], [0.7, 0.42, 1.95]).cube(P::Oak, [0.0, 0.23, 0.0], [0.6, 0.06, 1.8]).cube(P::Gold, [0.0, 0.27, -0.3], [0.3, 0.02, 0.05]).cube(P::Gold, [0.0, 0.27, -0.2], [0.05, 0.02, 0.4]).shard(P::Snow, [0.05, 0.3, 0.35], [0.3, 0.14, 0.26]) }
fn arch() -> BlockModel {
    let mut m = b().segment(P::Linen, [-1.1, 0.0, 0.0], [-1.1, 2.2, 0.0], 0.09).segment(P::Linen, [1.1, 0.0, 0.0], [1.1, 2.2, 0.0], 0.09);
    for i in 0..12 { let at = |k: usize| { let a = k as f32 / 12.0 * PI; [a.cos() * -1.1, 2.2 + a.sin() * 0.7, 0.0] }; m = m.segment(P::Linen, at(i), at(i + 1), 0.09); let p = at(i); m = m.shard([P::Rose, P::Glow, P::Blush][i % 3], [p[0], p[1], -0.05], [0.2, 0.2, 0.2]) }
    m
}
fn dress() -> BlockModel { b().cone(P::Snow, [0.0, 0.5, 0.0], [1.0, 1.05, 1.0]).cone(P::Linen, [0.0, 1.62, 0.12], [0.5, 0.7, 0.42]).shard(P::Rose, [0.0, 1.05, -0.3], [0.26, 0.2, 0.2]) }
fn balloon(p: P) -> BlockModel { b().ball(p, [0.0, 0.0, 0.0], [0.86, 1.04, 0.86]).cone(p, [0.0, -0.55, 0.0], [0.14, 0.14, 0.14]) }
fn carrier() -> BlockModel { let mut m = b().cube(P::Navy, [0.0; 3], [0.7, 0.26, 0.9]).cube(P::Glow, [0.0, 0.0, -0.47], [0.3, 0.12, 0.03]).cube(P::Red, [0.0, -0.15, 0.3], [0.1, 0.06, 0.1]); for (x, z) in [(-0.7, -0.6), (0.7, -0.6), (-0.7, 0.6), (0.7, 0.6)] { m = m.segment(P::Iron, [0.0, 0.05, 0.0], [x, 0.12, z], 0.05).cylinder(P::Iron, [x, 0.16, z], [0.12, 0.1, 0.12]) } m }
fn package() -> BlockModel { b().cube(P::Oak, [0.0; 3], [0.6, 0.45, 0.5]).cube(P::Cream, [0.0; 3], [0.1, 0.46, 0.51]).cube(P::Cream, [0.0; 3], [0.61, 0.46, 0.1]).cube(P::Red, [0.18, 0.24, 0.14], [0.1, 0.02, 0.1]) }
fn tower() -> BlockModel { let mut m = b(); for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] { m = m.segment(P::Iron, [x * 0.7, 0.0, z * 0.7], [x * 0.25, 3.0, z * 0.25], 0.08).segment(P::Rust, [x * 0.6, 0.7, z * 0.6], [-x * 0.45, 1.8, z * 0.45], 0.04) } m.cylinder(P::Gunmetal, [0.0, 3.0, 0.0], [0.8, 0.12, 0.8]).cube(P::Gunmetal, [0.0, 0.7, -0.62], [0.5, 0.5, 0.2]).cube(P::Red, [0.0, 0.78, -0.73], [0.12, 0.12, 0.03]) }
fn head_on_stick(n: usize) -> BlockModel { let p = [P::Copper, P::Porcelain, P::Teal][n % 3]; b().segment(P::Wood, [0.0, 0.0, 0.0], [0.0, 1.4, 0.0], 0.07).cube(p, [0.0, 1.6, 0.0], [0.46, 0.44, 0.42]).cube(P::Dark, [0.0, 1.5, -0.215], [0.28, 0.08, 0.02]).cube(P::Glow, [-0.11, 1.68, -0.22], [0.09, 0.09, 0.02]).cube(P::Glow, [0.11, 1.68, -0.22], [0.09, 0.09, 0.02]).cube(P::Iron, [0.0, 1.86, 0.0], [0.08, 0.12, 0.08]).shard(P::Mud, [0.0, 0.04, -0.7], [1.2, 0.22, 0.8]) }
fn poster() -> BlockModel {
    b().segment(P::Wood, [-0.6, 0.0, 0.1], [-0.6, 2.2, 0.1], 0.1).segment(P::Wood, [0.6, 0.0, 0.1], [0.6, 2.2, 0.1], 0.1).cube(P::Planks, [0.0, 1.45, 0.05], [1.4, 1.3, 0.06]).cube(P::Cream, [0.0, 1.45, 0.0], [0.86, 1.14, 0.02]).cube(P::Carpet, [0.0, 1.92, -0.015], [0.7, 0.12, 0.01]).cube(P::Copper, [0.0, 1.5, -0.015], [0.42, 0.44, 0.01]).cube(P::Dark, [-0.1, 1.56, -0.025], [0.08, 0.08, 0.01]).cube(P::Dark, [0.1, 1.56, -0.025], [0.08, 0.08, 0.01]).cube(P::Dark, [0.02, 1.4, -0.025], [0.2, 0.04, 0.01]).cube(P::Gold, [0.0, 1.08, -0.015], [0.5, 0.12, 0.01]).cube(P::Iron, [0.0, 2.28, 0.0], [0.5, 0.06, 0.4]).cube(P::Glow, [0.0, 2.22, -0.08], [0.3, 0.05, 0.12])
}
fn cat() -> BlockModel { b().cube(P::Metal, [0.0, 0.26, 0.0], [0.17, 0.17, 0.42]).cube(P::Metal, [0.0, 0.4, -0.27], [0.19, 0.17, 0.17]).cone(P::Metal, [-0.06, 0.52, -0.27], [0.07, 0.1, 0.05]).cone(P::Metal, [0.06, 0.52, -0.27], [0.07, 0.1, 0.05]).cube(P::Green, [-0.05, 0.42, -0.36], [0.04, 0.05, 0.01]).cube(P::Green, [0.05, 0.42, -0.36], [0.04, 0.05, 0.01]).cube(P::Copper, [0.0, 0.31, 0.0], [0.18, 0.09, 0.1]).cube(P::Copper, [0.0, 0.31, 0.14], [0.18, 0.09, 0.06]) }
fn desk() -> BlockModel { let mut m = b().cube(P::Walnut, [0.0, 0.5, 0.0], [1.3, 1.0, 0.5]).cube(P::Green, [0.0, 1.02, 0.0], [1.2, 0.03, 0.44]).cube(P::Cream, [0.35, 1.05, 0.0], [0.26, 0.03, 0.3]); for i in 0..5 { m = m.cylinder(P::Gold, [-0.4 + i as f32 * 0.1, 1.07 + (i % 3) as f32 * 0.03, 0.05], [0.08, 0.06 + (i % 3) as f32 * 0.06, 0.08]) } m }

/// Draws all there is of it round here.
#[allow(clippy::too_many_arguments)]
pub fn draw(game: &Game, easel: &mut Easel, meshes: &mut Assets<Mesh>, shines: &mut Vec<Shine>, fx: &mut Fx, cast: &mut Cast, eye: Vec3, dt: f32, now: f32) {
    let mut all = std::mem::take(&mut cast.meets);
    for (id, s) in &mut all {
        let new = game.encounters.iter().find(|e| e.id == *id);
        s.there = (s.there + if new.is_some() { dt } else { -dt } / EASES).clamp(0.0, 1.0);
        let Some(e) = new else { continue };
        s.e = e.clone();
        let k = 1.0 - (-FOLLOWS * dt).exp();
        s.at = if s.at.distance(e.at) > 6.0 { e.at } else { s.at + e.vel * dt + (e.at - s.at - e.vel * dt) * k };
        s.yaw += ((e.yaw - s.yaw + PI).rem_euclid(TAU) - PI) * k;
    }
    all.retain(|_, s| s.there > 0.0);
    for e in &game.encounters { all.entry(e.id).or_insert_with(|| Shown { e: e.clone(), there: 0.01, at: e.at, yaw: e.yaw }); }
    for s in all.values() {
        let large = matches!(s.e.what, Meeting::NightBus | Meeting::WalkingHouse | Meeting::BalloonMan | Meeting::AirMail | Meeting::MovingVan);
        if s.at.distance(eye) > if large { SEEN_LARGE } else { SEEN } { continue }
        let mut st = Stage { game, easel, meshes, shines, fx, cast, dt, now, there: smooth(s.there), id: s.e.id };
        if s.there < 1.0 && !large { st.fx.dust(s.at + Vec3::Y * 0.15, 0.25, dt * 30.0) }
        one(&mut st, s);
    }
    cast.meets = all;
}

#[allow(clippy::too_many_lines)]
fn one(st: &mut Stage, s: &Shown) {
    use Act::{Begun, Ends, Over, Turns, Waits};
    let (e, at, yaw) = (&s.e, s.at, s.yaw);
    let q = Quat::from_rotation_y(yaw);
    let f = flat(yaw);
    let (ahead, right) = (Vec3::new(f.x, 0.0, f.y), Vec3::new(-f.y, 0.0, f.x));
    let now = st.now;
    let spot = |n: usize| e.spots.get(n).copied().unwrap_or(e.at);
    let near = st.game.everybody().min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).unwrap_or(at);
    let facing = |from: Vec3| toward(Vec2::new(near.x - from.x, near.z - from.z));
    let paint = e.odd(77, 8) as u8;
    let look = e.odd(78, 6);
    // Whoever was somebody and now is somebody else is drawn as that.
    let turned = e.over() && !e.foes.is_empty();
    match e.what {
        Meeting::Runaway => {
            let tips = if e.over() { FRAC_PI_2 * 0.9 * smooth((e.t * 3.0).min(1.0)) } else { 0.05 * (now * 13.0).sin() * f32::from(u8::from(e.vel != Vec3::ZERO)) };
            let q = q * Quat::from_rotation_z(tips);
            if e.id.is_multiple_of(2) { st.thing(0, key("trolley"), at, q, trolley) } else { st.thing(0, key("a pram"), at, q, || props::event(Prop::Pram)) }
            st.lit(at + Vec3::Y * 0.9 + ahead * 0.7, WARM, 0.35, 6.0);
            if e.vel != Vec3::ZERO { st.fx.dust(at, 0.06, st.dt * 12.0) }
            if e.act == Ends { st.lit(at + Vec3::Y, RED, if (e.t * 6.0).fract() < 0.5 { 1.0 } else { 0.1 }, 8.0) }
        }
        Meeting::HideAndSeek => {
            for (n, p) in e.spots.iter().enumerate() { let open = e.n[2] & (1 << n) != 0; let q = Quat::from_rotation_y(e.odd(60 + n as u32, 6) as f32) * Quat::from_rotation_z(if open { 1.3 } else { 0.0 }); st.thing(10 + n, key(("hideout", n % 5)), *p, q, move || hideout(n)); st.lit(*p + Vec3::Y * 2.0, WARM, 0.3, 5.0) }
            let hidden = matches!(e.act, Begun | Turns);
            if hidden && e.act == Turns { let p = spot(e.n[0].max(0) as usize); if (e.t / 5.0).fract() < 0.14 { st.glows(0, key("peeks"), Transform::from_translation(p + Vec3::Y * (1.0 + 0.25 * ((e.t / 5.0).fract() / 0.14 * PI).sin())), || b().cube(P::Glow, [-0.07, 0.0, 0.0], [0.06, 0.09, 0.06]).cube(P::Glow, [0.07, 0.0, 0.0], [0.06, 0.09, 0.06])) } }
            if !(hidden && e.t > 0.3 || turned) {
                let stance = if e.act == Ends { bodies::stands().set(ARM_L, 1.6, 0.0, 0.5).set(ARM_R, 1.6, 0.0, -0.5).set(FORE_L, 1.6, 0.0, 0.0).set(FORE_R, 1.6, 0.0, 0.0).set(HEAD, -0.3, 0.0, 0.0) } else { st.waves() };
                st.somebody(0, 7, 1, 0.62, at, facing(at), stance);
                st.lit(at + Vec3::Y * 1.6, WARM, 0.4, 7.0);
            }
        }
        Meeting::LampAhead => if !e.over() {
            let p = at + Vec3::new((now * 1.7).sin() * 0.12, 1.5 + 0.16 * (now * 2.3).sin(), (now * 1.1).cos() * 0.12);
            st.glows(0, key("a light"), Transform::from_translation(p).with_rotation(Quat::from_rotation_y(now)), || b().shard(P::Glow, [0.0; 3], [0.2, 0.34, 0.2]).shard(P::White, [0.0; 3], [0.12, 0.2, 0.12]));
            st.fx.mote(p, [1.0, 0.8, 0.45], st.dt * 14.0);
            st.lit(p, [1.0, 0.76, 0.4], 1.0 + 0.12 * (now * 9.0).sin(), 13.0);
        },
        Meeting::RedLight => if !turned {
            let red = e.n[0] == 1 && e.act == Begun;
            st.somebody(0, 6, 3, 1.35, at, if red { facing(at) } else { facing(at) + PI }, if red { bodies::stands().set(ARM_R, 1.55, 0.0, 0.0) } else { bodies::stands().set(ARM_L, 1.5, 0.0, 0.5).set(FORE_L, 1.5, 0.0, 0.0).set(ARM_R, 1.5, 0.0, -0.5).set(FORE_R, 1.5, 0.0, 0.0) });
            let p = at + Vec3::Y * 2.85;
            st.stands(1, key("a signal"), p, facing(at), || b().cube(P::Gunmetal, [0.0; 3], [0.34, 0.7, 0.26]).cylinder(P::Mustard, [0.0, -0.4, 0.0], [0.4, 0.1, 0.4]));
            let (lamp, rgb, up) = if red { (P::Red, RED, 0.17) } else { (P::Green, GREEN, -0.17) };
            st.glows(1, key(("signal", red)), Transform::from_translation(p + Vec3::Y * up).with_rotation(Quat::from_rotation_y(facing(at))), move || b().cube(lamp, [0.0, 0.0, -0.13], [0.24, 0.24, 0.04]));
            st.lit(p + Vec3::Y * up, rgb, 1.3, 24.0);
        },
        Meeting::NightBus => {
            let jolt = if e.vel != Vec3::ZERO { 0.03 * (now * 21.0).sin() } else { 0.0 };
            st.stands(0, key("the 13"), at + Vec3::Y * jolt, yaw, bus);
            let on = if e.over() { 0.3 } else { 1.0 };
            for x in [-0.85, 0.85] { st.lit(at + ahead * 6.4 + right * x + Vec3::Y * 0.9, [1.0, 0.9, 0.7], 1.5 * on, 19.0) }
            st.lit(at + Vec3::Y * 2.0 + right * 2.2, WARM, 0.9 * on, 9.0);
            st.lit(at + Vec3::Y * 2.0 - right * 2.2, WARM, 0.9 * on, 9.0);
            if e.vel != Vec3::ZERO { st.fx.smoke(at - ahead * 4.6 + Vec3::Y * 0.4, 0.18, 0.4, st.dt * 14.0) }
            if e.act == Turns { let d = spot(1); st.glows(2, key("a doorway"), Transform::from_translation(at + (d - at) * 0.58 + Vec3::Y * 1.35).with_rotation(q), || b().cube(P::Glow, [0.0; 3], [0.08, 1.9, 0.95])); st.lit(d + Vec3::Y * 1.4, WARM, 1.1, 8.0) }
        }
        Meeting::Lender => {
            penny(st, 0, at - ahead * 0.8, yaw);
            st.stands(4, key("a desk"), at + right * 0.4, yaw, desk);
            st.lit(at + Vec3::Y * 1.7 + ahead * 0.3, WARM, 0.6, 8.0);
        }
        Meeting::Parcel => {
            let on = st.somebody(0, paint, look, 1.0, at - ahead * 0.7, yaw, bodies::reaches());
            st.with(5, key(("hat", 1)), on, Vec3::Y * 1.86, || hat(P::Navy));
            let p = spot(0);
            st.stands(1, key("a stand"), p, yaw, || b().cube(P::Oak, [0.0, 0.35, 0.0], [0.6, 0.7, 0.6]));
            if !e.over() { st.thing(2, key("package"), p + Vec3::Y * 0.94, Quat::from_rotation_y(yaw + 0.3), package); st.fx.mote(p + Vec3::Y * 1.1, COLD, st.dt * 3.0) }
            st.lit(p + Vec3::Y * 1.9 + ahead * 0.9, [0.8, 0.85, 1.0], 0.35, 7.0);
        }
        Meeting::TwoVoices => for n in 0..2 {
            let p = spot(n);
            if e.n[0] & (1 << n) == 0 { st.stands(n, key("a pinned one"), p, yaw + n as f32 * 2.6, || props::event(Prop::Pinned)); if e.act == Begun { st.fx.dust(p + Vec3::Y * 0.8, 0.08, st.dt * 5.0) } } else if !turned { st.somebody(4 + n, paint + n as u8, look, 1.0, p, facing(p), bodies::stands()); }
            st.lit(p + Vec3::Y * 1.3, [1.0, 0.55, 0.3], 0.5 + 0.25 * hash3((now * 7.0) as i32, n as i32, 3), 8.0);
        },
        Meeting::Wires => {
            if e.over() && e.t < 0.1 { return }
            let gone = e.over();
            if !gone { st.stands(0, key("a bomb"), at, yaw, bomb) }
            for (n, p) in [P::Red, P::Blue, P::Mustard].into_iter().enumerate() {
                if gone { continue }
                let x = right * (n as f32 - 1.0) * 0.42;
                st.stands(1 + n, key(("wire", n)), at + x + ahead * 0.42, yaw, move || wire(p));
                // Two of them spark; the one that does not is the one.
                if e.act == Begun && n as i16 != e.n[0] && hash3((now * 9.0) as i32, n as i32, 5) > 0.72 { st.fx.sparks(spot(n) + Vec3::Y * 0.2, Vec3::Y * 0.6, 3, COLD, 1.4) }
            }
            let rate = if e.act == Ends { 9.0 } else { 1.0 + e.t * 0.12 };
            if !gone { let on = (now * rate).fract() < 0.4; st.lit(at + Vec3::Y * 1.4, RED, if on { 1.0 } else { 0.15 }, 9.0); if on { st.glows(0, key("a red light"), Transform::from_translation(at + Vec3::Y * 1.08), || b().shard(P::Red, [0.0; 3], [0.2, 0.2, 0.2])) } }
        }
        Meeting::TwoPlates => {
            for n in 0..2 {
                let down = e.n[n] > 0 || e.over();
                let p = spot(n);
                st.stands(n, key("a plate"), p + Vec3::Y * if down { 0.02 } else { 0.1 }, yaw, || b().cylinder(P::Gunmetal, [0.0; 3], [2.8, 0.16, 2.8]).cylinder(P::Steel, [0.0, 0.05, 0.0], [2.2, 0.12, 2.2]).cube(P::Mustard, [0.0, 0.12, 0.3], [0.3, 0.02, 0.6]).cube(P::Mustard, [-0.5, 0.12, 0.3], [0.26, 0.02, 0.5]));
                let left = f32::from(e.n[n].max(0)) / 34.0;
                st.ring(n, if down { P::Green } else { P::Spark }, p + Vec3::Y * 0.06, if down && !e.over() { 0.25 + 1.2 * left } else { 1.45 });
                st.lit(p + Vec3::Y * 0.9, if down { GREEN } else { [1.0, 0.5, 0.2] }, 0.7, 9.0);
            }
            let open = if e.over() { 1.0 } else { (f32::from(e.n[2].max(0)) / 10.0).min(1.0) } + if e.n[0] > 0 || e.n[1] > 0 { 0.04 } else { 0.0 };
            st.stands(3, key("a pit"), at, yaw, || b().cube(P::Concrete, [0.0, 0.05, 1.15], [2.5, 0.3, 0.26]).cube(P::Concrete, [0.0, 0.05, -1.15], [2.5, 0.3, 0.26]).cube(P::Concrete, [1.15, 0.05, 0.0], [0.26, 0.3, 2.5]).cube(P::Concrete, [-1.15, 0.05, 0.0], [0.26, 0.3, 2.5]).cube(P::Dark, [0.0, 0.03, 0.0], [2.1, 0.04, 2.1]));
            for x in [-1.0_f32, 1.0] { st.stands(if x > 0.0 { 4 } else { 5 }, key(("hatch", x > 0.0)), at + right * x * (0.02 + open * 0.95) + Vec3::Y * 0.2, yaw, move || hatch(x)) }
            if open > 0.03 { st.lit(at + Vec3::Y * 0.8, WARM, 0.4 + 1.2 * open, 11.0) }
        }
        Meeting::LanternWalk => {
            let on = st.somebody(0, 3, 4, 0.96, at, if e.vel == Vec3::ZERO && e.act == Waits { facing(at) } else { yaw }, bodies::holds());
            st.with(5, key("a shawl"), on, Vec3::Y * 1.2, || b().cone(P::Violet, [0.0; 3], [0.02, 0.02, 0.02]).cone(P::Purple, [0.0, 0.1, 0.02], [0.72, 0.6, 0.6]));
            let k = if e.act == Waits || e.over() { 1.0 } else { f32::from(e.n[0].max(0)) / 100.0 };
            let l = st.with(1, key("lantern"), on, Vec3::new(0.16, 1.12, -0.5), lantern);
            if k > 0.0 { st.fx.flame(l, 0.05 + 0.08 * k, st.dt * 0.5); st.lit(l + Vec3::Y * 0.2 + ahead * 0.8, [1.0, 0.6, 0.25], (0.15 + 0.4 * k) * (1.0 + 0.1 * (now * 11.0).sin()), 6.0 + 9.0 * k) }
        }
        Meeting::TenPaces => if !turned {
            let s = match e.act { Turns => bodies::stands().set(ARM_R, 1.5, 0.0, 0.0), Begun => bodies::stands().set(ARM_R, 0.35, 0.0, 0.35).set(FORE_R, 0.5, 0.0, 0.0), _ => bodies::stands() };
            let on = st.somebody(0, 4, 2, 1.06, at, yaw, s);
            st.with(5, key("a wide hat"), on, Vec3::Y * 1.96, || b().cylinder(P::Walnut, [0.0; 3], [0.72, 0.03, 0.72]).cylinder(P::Walnut, [0.0, 0.12, 0.0], [0.3, 0.22, 0.3]).cylinder(P::Gold, [0.0, 0.04, 0.0], [0.31, 0.04, 0.31]));
            st.with(6, key("a long coat"), on, Vec3::Y * 0.75, || b().cone(P::Burnt, [0.0; 3], [0.72, 1.1, 0.6]));
            st.lit(at + Vec3::Y * 2.3 + ahead * 0.7, if e.act == Turns { RED } else { WARM }, 0.7, 9.0);
        } else { st.lit(at + Vec3::Y * 2.3, WARM, 0.4, 8.0) },
        Meeting::Stampede => for n in 0..12_usize {
            let settles = if e.over() { smooth((e.t * 1.5).min(1.0)) } else { 0.0 };
            let run = right * ((n % 4) as f32 - 1.5) * 1.15 + ahead * (1.6 - (n / 4) as f32 * 1.5 + 0.4 * ((n * 7 % 5) as f32 - 2.0) * 0.5);
            let a = n as f32 * TAU / 12.0;
            let off = run.lerp(Vec3::new(a.sin(), 0.0, a.cos()) * 2.6, settles);
            let beat = now * 9.0 + n as f32 * 1.9;
            let hop = beat.sin().abs() * 0.32 * (1.0 - settles);
            let p = at + off;
            let p = Vec3::new(p.x, st.game.places.ground(p.x, p.z) + hop, p.z);
            let turn = Quat::from_rotation_y(yaw * (1.0 - settles) + (a + PI) * settles) * Quat::from_rotation_x(0.22 * beat.cos() * (1.0 - settles)) * Quat::from_rotation_z(0.12 * (beat * 0.5).sin() * (1.0 - settles));
            st.thing(n, key(("piece", n % 6)), p, turn, move || piece(n));
            if n % 6 == 4 { st.lit(p + Vec3::Y * 1.5, WARM, 0.55, 7.0) }
            if settles < 0.5 && n % 3 == 0 { st.fx.dust(p, 0.12, st.dt * 10.0) }
        },
        Meeting::Auction => {
            let beat = if e.t < 0.4 { 1.4 } else { 0.5 };
            let on = st.somebody(0, 5, 5, 1.08, at - ahead * 0.8, yaw, bodies::stands().set(ARM_R, 1.4 + 0.5 * beat, 0.0, 0.1).set(FORE_R, 0.9, 0.0, 0.0).set(HEAD, 0.0, 0.3 * (now * 1.3).sin(), 0.0));
            st.with(5, key(("hat", 2)), on, Vec3::Y * 2.0, || hat(P::Dark));
            st.stands(1, key("a lectern"), at, yaw, || b().cube(P::Walnut, [0.0, 0.55, 0.0], [0.8, 1.1, 0.5]).cube(P::Oak, [0.0, 1.13, 0.05], [0.9, 0.06, 0.6]).cube(P::Gold, [0.0, 0.7, -0.26], [0.4, 0.3, 0.02]));
            if !turned { let breathes = 1.0 + 0.03 * (now * 1.8).sin(); let t = Transform { translation: spot(0), rotation: q, scale: Vec3::new(1.0, breathes, 1.0) * if e.over() { Vec3::new(1.0, 0.15, 1.0) } else { Vec3::ONE } }; st.easel.put(st.meshes, key(("meet", e.id, 2_usize)), key("a cloth"), t, || b().shard(P::Carpet, [0.0, 0.6, 0.0], [1.2, 1.5, 1.2]).cone(P::Carpet, [0.0, 0.35, 0.0], [1.7, 0.75, 1.7]).cylinder(P::Gold, [0.0, 0.03, 0.0], [1.6, 0.05, 1.6])) }
            // The lady with no arms, and the gentleman in the bucket.
            st.of_kind(6, Kind::Mannequin, 1.0, spot(1), toward(Vec2::new(at.x - spot(1).x, at.z - spot(1).z)), bodies::stands());
            let g = spot(2);
            st.stands(7, key("a gentleman in a bucket"), g, toward(Vec2::new(at.x - g.x, at.z - g.z)), || b().cylinder(P::Steel, [0.0, 0.3, 0.0], [0.56, 0.6, 0.56]).cube(P::Copper, [0.0, 0.8, 0.0], [0.38, 0.4, 0.34]).cube(P::Glow, [-0.09, 0.84, -0.18], [0.08, 0.08, 0.02]).cube(P::Glow, [0.09, 0.84, -0.18], [0.08, 0.08, 0.02]).merged(&hat(P::Dark), [0.0, 1.02, 0.0]));
            st.lit(at + Vec3::Y * 2.6 + ahead * 0.8, WARM, 0.6, 12.0);
            st.lit(spot(0) + Vec3::Y * 2.0, [1.0, 0.5, 0.4], 0.5, 6.0);
        }
        Meeting::BehindYou => if !turned {
            // It stands as it was when somebody looked: in the middle of a step.
            let still = if e.over() { bodies::stands() } else { stride(e.odd(3, 60) as f32 / 10.0, 4.0, bodies::stands(), 1.0) };
            let on = st.somebody(0, 1, 5, 1.1, at, facing(at), still);
            st.with(5, key("a hood"), on, Vec3::Y * 1.75, || b().cone(P::Dark, [0.0, 0.05, 0.03], [0.56, 0.7, 0.56]).cone(P::Dark, [0.0, -0.75, 0.03], [0.9, 1.5, 0.7]));
            st.glows(0, key("two eyes"), Transform::from_translation(on.0 + Quat::from_rotation_y(on.1) * Vec3::new(0.0, 1.72, -0.29)).with_rotation(Quat::from_rotation_y(on.1)), || b().cube(P::White, [-0.08, 0.0, 0.0], [0.05, 0.05, 0.02]).cube(P::White, [0.08, 0.0, 0.0], [0.05, 0.05, 0.02]));
            st.lit(at + Vec3::Y * 1.7 + (near - at).normalize_or_zero() * 1.3, COLD, 0.16, 4.0);
        },
        Meeting::LooseSky => {
            for n in 0..4_usize {
                let a = n as f32 * FRAC_PI_2 + 0.8;
                let p = at + Vec3::new(a.sin(), 0.0, a.cos()) * 1.9;
                st.stands(n, key("a rod"), p, 0.0, || b().segment(P::Copper, [0.0; 3], [0.0, 4.2, 0.0], 0.07).ball(P::Gold, [0.0, 4.3, 0.0], [0.3, 0.3, 0.3]).cylinder(P::Porcelain, [0.0, 0.3, 0.0], [0.3, 0.12, 0.3]).cylinder(P::Porcelain, [0.0, 0.5, 0.0], [0.26, 0.1, 0.26]));
                if e.act == Begun && hash3((now * 8.0) as i32, n as i32, 7) > 0.6 { st.fx.sparks(p + Vec3::Y * 4.3, Vec3::Y, 2, COLD, 2.0) }
            }
            let down = e.n[0] == 1 || e.over();
            st.stands(4, key("a lever box"), at, yaw, || b().cube(P::Gunmetal, [0.0, 0.45, 0.0], [0.5, 0.9, 0.4]).cube(P::Mustard, [0.0, 0.8, -0.21], [0.4, 0.1, 0.02]));
            st.thing(5, key("a lever"), at + Vec3::Y * 0.9, q * Quat::from_rotation_x(if down { 1.0 } else { -0.6 }), || b().segment(P::Steel, [0.0; 3], [0.0, 0.55, 0.0], 0.05).ball(P::Coral, [0.0, 0.6, 0.0], [0.16, 0.16, 0.16]));
            st.lit(at + Vec3::Y * 4.3, COLD, if e.act == Begun { 0.9 + 0.6 * hash3((now * 15.0) as i32, 2, 2) } else { 0.6 }, 16.0);
            let k = Game::ring_nears(e);
            for (n, p) in e.spots.clone().into_iter().enumerate() { st.ring(10 + n * 2, P::Aether, p, 2.2); st.ring(11 + n * 2, P::White, p, 2.2 * (1.0 - k).max(0.05)); st.lit(p + Vec3::Y * 0.6, COLD, 0.4 + 0.9 * k, 7.0); st.fx.mote(p + Vec3::Y * 0.2, COLD, st.dt * 20.0 * k) }
        }
        Meeting::WalkingHouse => {
            let g = st.cast.goes(key(("house", e.id)), at, yaw, 1.0, st.dt, now);
            let sat = matches!(e.act, Turns | Over);
            // The knees bend slowly: it is not young.
            let down = st.cast.eased(key(("house knees", e.id)), Stance { up: Vec3::Y * if sat { 0.0 } else { 1.0 }, ..bodies::stands() }, 3.0, st.dt).up.y;
            let walks = (g.pace / 2.0).min(1.0);
            let phase = now * if e.n[0] > 0 { 9.0 } else { 4.2 };
            let up = 0.15 + 1.75 * down + 0.10 * (phase * 2.0).sin() * walks;
            let q = Quat::from_rotation_y(g.yaw) * Quat::from_rotation_z(0.045 * phase.sin() * walks);
            st.thing(0, key("a house on legs"), at + Vec3::Y * up, q, house);
            for (n, (x, z)) in [(-1.2, -1.0), (1.2, -1.0), (-1.2, 1.0), (1.2, 1.0)].into_iter().enumerate() {
                let p = phase + if n % 3 == 0 { 0.0 } else { PI };
                let hip = at + Vec3::Y * (up + 0.2) + q * Vec3::new(x, 0.0, z);
                let swing = 0.45 * p.sin() * walks;
                let bends = (1.0 - down) * 1.35 + 0.5 * p.cos().max(0.0) * walks;
                let thigh = q * Quat::from_rotation_x(swing + bends);
                let knee = hip + thigh * Vec3::NEG_Y;
                st.thing(1 + n * 2, key("a house's leg"), hip, thigh, leg);
                st.thing(2 + n * 2, key("a house's foot"), knee, q * Quat::from_rotation_x(swing - bends * 0.9), foot);
            }
            st.fx.smoke(at + Vec3::Y * (up + 4.8) + q * Vec3::new(1.0, 0.0, 0.6), 0.22, 0.25, st.dt * 5.0);
            for off in [Vec3::new(0.0, 1.6, -2.6), Vec3::new(2.4, 1.6, 0.0), Vec3::new(-2.4, 1.6, 0.0)] { st.lit(at + Vec3::Y * up + q * off, WARM, 0.75, 9.0) }
        }
        Meeting::Bells => {
            st.stands(9, key("a bell frame"), at, yaw, || b().segment(P::Walnut, [-3.1, 0.0, 0.0], [-3.1, 2.5, 0.0], 0.16).segment(P::Walnut, [3.1, 0.0, 0.0], [3.1, 2.5, 0.0], 0.16).segment(P::Walnut, [-3.3, 2.5, 0.0], [3.3, 2.5, 0.0], 0.16));
            let struck = (e.act == Begun || e.act == Turns).then_some(e.n[0]);
            for n in 0..4_usize {
                let (p, rgb) = [(P::Coral, [1.0, 0.45, 0.35]), (P::Mustard, [1.0, 0.8, 0.3]), (P::Teal, [0.3, 0.9, 0.9]), (P::Purple, [0.75, 0.45, 1.0])][n];
                let on = struck == Some(n as i16);
                let k = if on { if e.act == Begun { 1.0 - (e.t / crate::sim::encounters::STROKE).fract() } else { 0.7 } } else { 0.0 };
                let h = at + right * (n as f32 - 1.5) * 1.6 + Vec3::Y * 2.35;
                st.thing(n, key(("bell", n)), h, q * Quat::from_rotation_z(0.5 * k * (now * 14.0).sin()), move || bell(p));
                st.lit(h + ahead * 0.7 - Vec3::Y * 0.4, rgb, 0.22 + 1.5 * k, 5.0 + 5.0 * k);
                if on { st.glows(n, key(("struck", n)), Transform::from_translation(h - Vec3::Y * 0.95).with_scale(Vec3::splat(0.6 + 0.6 * k)), move || b().shard([P::Red, P::Glow, P::Aether, P::Violet][n], [0.0; 3], [0.2, 0.2, 0.2])) }
            }
        }
        Meeting::Cups => cups(st, e, at, yaw, ahead, right),
        Meeting::Funeral => {
            if !turned {
                let slow = if e.over() || e.act == Ends { bodies::stands().set(HEAD, -0.4, 0.0, 0.0) } else { bodies::stands().set(ARM_R, 2.6, 0.0, 0.0) };
                for n in 0..4_usize { let p = at + right * if n % 2 == 0 { -0.55 } else { 0.55 } + ahead * if n < 2 { 0.65 } else { -0.65 }; let on = st.somebody(n, 1, n as u32, 1.0, p, yaw, slow); st.with(10 + n, key(("hat", 2)), on, Vec3::Y * 1.86, || hat(P::Dark)); }
                let first = st.somebody(5, 1, 6, 1.12, at + ahead * 2.4, yaw, bodies::holds());
                st.with(15, key(("hat", 2)), first, Vec3::Y * 2.08, || hat(P::Dark));
                let l = st.with(16, key("lantern"), first, Vec3::new(0.2, 1.3, -0.5), lantern);
                st.lit(l, [0.75, 0.8, 1.0], 0.9, 12.0);
            }
            let low = matches!(e.act, Ends | Over);
            let bob = if low { 0.0 } else { 0.03 * (now * 4.0).sin() };
            let lies = e.over() && e.fate == 1 || turned;
            st.stands(20, key(("coffin", lies)), at + Vec3::Y * (if low { 0.25 } else { 1.62 } + bob), yaw, move || if lies { b().cube(P::Walnut, [0.0, -0.1, 0.0], [0.7, 0.2, 1.95]).cube(P::Oak, [0.6, 0.05, 0.0], [0.6, 0.06, 1.8]).rotated([0.0, 0.0, 30.0]) } else { coffin() });
            st.lit(at + Vec3::Y * 2.3, [0.8, 0.8, 1.0], 0.35, 7.0);
        }
        Meeting::Giant => if !turned {
            let breathes = 1.0 + if e.over() { 0.0 } else { 0.02 * (now * 1.3).sin() };
            let t = Transform { translation: at, rotation: q, scale: Vec3::new(1.0, breathes, 1.0) * Vec3::new(1.0, st.there.max(0.02), 1.0) };
            st.easel.put(st.meshes, key(("meet", e.id, 0_usize)), key("a giant"), t, || { let mut m = bodies::of(Kind::Hauler, 1).still(&bodies::slumps()); m = m.scaled(1.5); m });
            if !e.over() { st.fx.sparks(spot(0) + Vec3::Y * 1.2, Vec3::Y * 0.5, usize::from(hash3((now * 6.0) as i32, 1, 9) > 0.8) * 3, [1.0, 0.7, 0.3], 1.5); st.fx.smoke(at + Vec3::Y * 2.4, 0.2, 0.5, st.dt * 3.0) }
            st.lit(at + ahead * 2.6 + Vec3::Y * 1.8, if e.over() { [0.4, 0.5, 0.6] } else { [1.0, 0.5, 0.25] }, 0.6 + 0.25 * (now * 1.3).sin(), 11.0);
        },
        Meeting::MovingVan => {
            let jolt = if e.vel != Vec3::ZERO { 0.05 * (now * 17.0).sin().abs() } else { 0.0 };
            let q = q * Quat::from_rotation_z(0.05 * (now * 5.0).sin() * f32::from(u8::from(e.vel != Vec3::ZERO)));
            let (wheels, r, _) = vehicles::wheels(CarKind::Van);
            st.thing(0, key("a mover's van"), at + Vec3::Y * jolt, q, || vehicles::still(CarKind::Van, P::Mustard, true).cube(P::Cream, [0.0, 1.35, 1.9], [1.4, 0.05, 0.5]));
            for (n, o) in wheels.into_iter().enumerate() { st.thing(1 + n, key("a van's wheel"), at + Vec3::Y * r + q * Vec3::new(o.x, 0.0, o.z), q * Quat::from_rotation_x(-now * 22.0 * f32::from(u8::from(e.vel != Vec3::ZERO))), || vehicles::Bit::Wheel(0).model(CarKind::Van, P::Mustard, true)) }
            if !e.over() { for n in 0..3_usize { st.thing(6 + n, key(("piece", n + 1)), at + q * Vec3::new((n as f32 - 1.0) * 0.5, 1.9 + jolt * 2.0, 0.9 - n as f32 * 0.5), q * Quat::from_rotation_z(0.4 * (n as f32 - 1.0)), move || piece(n + 1)) } }
            for x in [-0.7, 0.7] { st.lit(at + ahead * 4.0 + right * x + Vec3::Y * 0.8, [1.0, 0.9, 0.7], if e.over() { 0.3 } else { 1.3 }, 16.0) }
            st.lit(at - ahead * 3.0 + Vec3::Y * 0.9, RED, 0.5, 7.0);
            if e.over() { st.fx.smoke(at + ahead * 2.0 + Vec3::Y, 0.25, 0.5, st.dt * 6.0) } else { st.fx.dust(at - ahead * 2.0, 0.15, st.dt * 25.0) }
        }
        Meeting::Wedding => {
            let place = spot(1);
            let to_him = toward(Vec2::new(near.x - place.x, near.z - place.z));
            st.stands(0, key("an arch"), place - Vec3::new(flat(to_him).x, 0.0, flat(to_him).y) * 0.9, to_him, arch);
            if !(turned && e.fate == 2) { let on = st.somebody(1, 6, 1, 0.98, place, to_him, bodies::stands().set(ARM_L, 0.8, 0.0, 0.3).set(ARM_R, 0.8, 0.0, -0.3).set(FORE_L, 0.9, 0.0, 0.0).set(FORE_R, 0.9, 0.0, 0.0)); st.with(5, key("a dress"), on, Vec3::ZERO, dress); }
            st.lit(place + Vec3::Y * 2.4, [1.0, 0.7, 0.6], 0.9, 11.0);
            let him = if e.act == Waits { spot(0) } else if e.over() && xz_far(at, place) < 1.0 { place + Vec3::X * 0.8 } else { at };
            let on = st.somebody(2, 4, 3, 1.0, him, if e.vel == Vec3::ZERO { facing(him) } else { yaw }, if e.act == Waits { bodies::sits() } else { bodies::stands() });
            st.with(6, key(("hat", 2)), on, Vec3::Y * if e.act == Waits { 1.36 } else { 1.86 }, || hat(P::Dark));
            st.with(7, key("a flower"), on, Vec3::new(0.12, if e.act == Waits { 0.85 } else { 1.36 }, -0.2), || b().shard(P::Rose, [0.0; 3], [0.12, 0.12, 0.08]));
            st.lit(him + Vec3::Y * 1.9, WARM, 0.45, 7.0);
        }
        Meeting::Sleepers => {
            for (n, p) in e.spots.iter().enumerate() {
                if turned && n < e.foes.len() { continue }
                let a = toward(Vec2::new(at.x - p.x, at.z - p.z)) + 1.2 + n as f32 * 0.5;
                let sits = e.over() && !turned && e.fate == 2;
                let mut s = if sits { emote_stance(EMOTES_FROM + 4, now % 1.0) } else { bodies::lies() };
                s.up.y += 0.015 * (now * 1.4 + n as f32).sin();
                st.somebody(n, n as u8, n as u32, 1.0, *p, a, s);
                if !e.over() && (now * 0.7 + n as f32 * 0.37).fract() < 0.05 { st.fx.mote(*p + Vec3::Y * 0.8, COLD, 0.5) }
            }
            if !e.over() { st.stands(20, key("a full bag"), at, yaw, || b().shard(P::Canvas, [0.0, 0.3, 0.0], [0.7, 0.7, 0.7]).shard(P::Gold, [0.05, 0.62, 0.0], [0.24, 0.2, 0.2])); st.fx.mote(at + Vec3::Y * 0.8, [1.0, 0.8, 0.4], st.dt * 5.0) }
            let stirs = f32::from(e.n[0].max(0)) / 100.0;
            st.lit(at + Vec3::Y * 1.0, [1.0, 0.75 - 0.5 * stirs, 0.35 - 0.2 * stirs], 0.8, 9.0);
        }
        Meeting::Chairs => {
            st.stands(0, key("a gramophone"), at, yaw + now * if e.act == Begun { 0.6 } else { 0.0 }, || props::event(Prop::Gramophone));
            for (n, p) in e.spots.iter().enumerate() { let out = toward(Vec2::new(p.x - at.x, p.z - at.z)); st.stands(1 + n, key(("piece", 0)), *p, out, || piece(0)) }
            let many = e.spots.len();
            if !turned { for n in 0..many {
                let p = spot(n);
                let taken = matches!(e.act, Turns | Over) && e.n[1] & (1 << n) != 0;
                // One's own chair is one's own.
                let mine = st.game.everybody().any(|h| h.distance(p) < 1.3);
                if taken && !mine { let out = toward(Vec2::new(p.x - at.x, p.z - at.z)); st.somebody(8 + n, n as u8 + 2, n as u32, 0.95, p, out, bodies::sits()); continue }
                let a = n as f32 * TAU / many as f32 + if e.act == Begun { now * 0.7 } else { 0.9 };
                let w = at + Vec3::new(a.sin(), 0.0, a.cos()) * 3.0;
                let way = if e.act == Begun { toward(Vec2::new(a.cos(), -a.sin())) } else { toward(Vec2::new(at.x - w.x, at.z - w.z)) };
                st.somebody(8 + n, n as u8 + 2, n as u32, 0.95, w, way, if e.act == Waits { bodies::dances() } else { bodies::stands() });
            } }
            st.lit(at + Vec3::Y * 2.2, if e.act == Turns { RED } else { [1.0, 0.7, 0.5] }, 1.1, 12.0);
        }
        Meeting::BalloonMan => {
            let landed = e.over() && e.vel == Vec3::ZERO;
            let sways = 0.12 * (now * 1.1).sin();
            if !turned { let s = if landed { bodies::stands() } else { let k = 0.3 * (now * 5.0).sin(); bodies::stands().set(ARM_R, 2.9, 0.0, 0.0).set(ARM_L, 1.6 + k, 0.0, -0.8).set(LEG_L, 0.4 + k, 0.0, 0.0).set(LEG_R, 0.2 - k, 0.0, 0.0).set(SHIN_L, -0.7, 0.0, 0.0).set(SHIN_R, -0.5, 0.0, 0.0) }; let who = key(("met one", e.id, 0_usize)); let looks = key(("met", 2_u8, 2_u32)); st.cast.bodies.entry(looks).or_insert_with(|| bodies::person(2, 2)); let s = st.cast.eased(who, s, 10.0, st.dt); let root = st.root(at, Quat::from_rotation_y(facing(at)) * Quat::from_rotation_z(sways), 1.0); body(st.easel, st.meshes, &st.cast.bodies[&looks], who, looks, root, &s); }
            let left = (3 - e.n[0]).max(0) as usize;
            for n in 0..left {
                let p = [P::Coral, P::Mustard, P::Aether][n];
                let k = n as f32 * 2.1;
                let top = at + Vec3::new((n as f32 - 1.0) * 0.62 + sways * 2.0, 2.9 + 0.4 * f32::from(u8::from(n == 1)) + 0.05 * (now * 1.7 + k).sin(), 0.15 * k.sin()) + Vec3::Y * if e.over() && landed { 3.0 * e.t } else { 0.0 };
                st.thing(1 + n, key(("balloon", n)), top, Quat::from_rotation_z(0.1 * (now + k).sin()), move || balloon(p));
                let hand = at + Vec3::Y * 2.0;
                string(st, 10 + n, hand, top - Vec3::Y * 0.6);
            }
            st.lit(at + Vec3::Y * 2.2, [1.0, 0.65, 0.5], 0.9, 12.0);
        }
        Meeting::AirMail => {
            if matches!(e.act, Waits) || e.over() && e.vel != Vec3::ZERO {
                let bob = Vec3::Y * 0.12 * (now * 2.0).sin();
                st.stands(0, key("a carrier"), at + bob, yaw, carrier);
                for (n, (x, z)) in [(-0.7, -0.6), (0.7, -0.6), (-0.7, 0.6), (0.7, 0.6)].into_iter().enumerate() { st.thing(1 + n, key("a rotor"), at + bob + q * Vec3::new(x, 0.23, z), Quat::from_rotation_y(now * 31.0 + n as f32), || b().cube(P::Steel, [0.0; 3], [0.9, 0.02, 0.08])) }
                string(st, 9, at + bob - Vec3::Y * 0.1, at + bob - Vec3::Y * 1.7);
                st.glows(9, key("a tag"), Transform::from_translation(at + bob - Vec3::Y * 0.9), || b().cube(P::Glow, [0.0; 3], [0.12, 0.2, 0.12]));
                st.thing(6, key("package"), at + bob - Vec3::Y * 1.9, Quat::from_rotation_y(yaw), package);
                st.lit(at - Vec3::Y * 0.8, WARM, 0.9, 13.0);
            } else { let falls = e.act == Begun; let turn = if falls { Quat::from_euler(EulerRot::YXZ, e.t * 3.0, e.t * 5.0, 0.0) } else { Quat::from_rotation_y(yaw) }; if falls || !turned { st.thing(6, key("package"), at + Vec3::Y * if falls { -(1.0 - (e.t * 2.0).min(1.0)) } else { 0.23 }, turn, package) } st.lit(at + Vec3::Y, WARM, 0.5, 7.0) }
        }
        Meeting::Searchlight => {
            st.stands(0, key("a light tower"), at, 0.0, tower);
            let on = e.n[1] == 0 && !e.over();
            let lamp = at + Vec3::Y * 3.35;
            st.thing(1, key(("lamp head", on)), lamp, q * Quat::from_rotation_x(-0.22), move || b().cylinder(P::Gunmetal, [0.0, 0.0, 0.0], [0.6, 0.7, 0.6]).rotated([90.0, 0.0, 0.0]).cube(if on { P::White } else { P::Dark }, [0.0, 0.0, -0.36], [0.4, 0.4, 0.04]));
            if on {
                let (wide, far) = light_half();
                for side in [-1.0_f32, 1.0] {
                    let way = flat(yaw + side * wide);
                    let end = at + Vec3::new(way.x, 0.0, way.y) * far;
                    let start = at + Vec3::new(way.x, 0.0, way.y) * 1.6;
                    let y = |p: Vec3| Vec3::new(p.x, st.game.places.ground(p.x, p.z) + 0.07, p.z);
                    let (a, c) = (y(start), y(end));
                    let t = Transform { translation: (a + c) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Z, (c - a).normalize_or(Vec3::Z)), scale: Vec3::new(0.07, 0.03, a.distance(c)) };
                    st.glows(2 + usize::from(side > 0.0), key("an edge of light"), t, || b().cube(P::White, [0.0; 3], [1.0; 3]));
                }
                let seen = e.n[2] > 0;
                for k in 1..6 { let p = at + ahead * (k as f32 * far / 5.5) + Vec3::Y * 1.1; st.lit(p, if seen { RED } else { [0.95, 0.97, 1.0] }, 1.1, 2.0 + k as f32 * 1.0) }
            } else { st.lit(lamp, [1.0, 0.5, 0.3], 0.2, 5.0) }
            let c = spot(0);
            st.stands(5, key("a guarded crate"), c, yaw_of(e), || props::event(Prop::Crate));
            st.lit(c + Vec3::Y * 1.3, [1.0, 0.75, 0.4], 0.5, 5.0);
        }
        Meeting::Shelter => {
            let on = st.somebody(0, paint, look, 0.97, at, if e.vel == Vec3::ZERO { facing(at) } else { yaw }, if e.act == Waits { bodies::sits() } else { bodies::stands() });
            st.with(5, key("a suitcase"), on, if e.act == Waits { Vec3::new(0.7, 0.0, 0.0) } else { Vec3::new(0.42, 0.35, 0.0) }, || props::event(Prop::Suitcase).scaled(0.7));
            st.lit(at + Vec3::Y * 2.4, [1.0, 0.66, 0.4], 0.35, 8.0);
        }
        Meeting::Liars => {
            for n in 0..3_usize {
                let p = spot(n);
                // Whoever has the word leans forward.
                let speaks = e.act == Waits && e.n[0] == 1 && ((e.t / 3.2) as usize + 3) % 4 == n;
                st.thing(n, key(("a head", n)), p, Quat::from_rotation_y(facing(p)) * Quat::from_rotation_x(if speaks { -0.16 + 0.06 * (now * 17.0).sin() } else { 0.0 }), move || head_on_stick(n));
                st.lit(p + Vec3::Y * 1.7 + (near - p).normalize_or_zero() * 1.5, WARM, if speaks { 0.6 } else { 0.2 }, 6.0);
                if e.over() && n as u8 == liar_says(e, 0).1 && !turned { st.stands(5, key("a hole"), p + (near - p).normalize_or_zero() * 0.8, 0.0, || b().cylinder(P::Dark, [0.0, 0.03, 0.0], [0.9, 0.05, 0.9])) }
            }
            st.stands(6, key("a spade"), at + ahead * 1.6 + right * 1.6, yaw + 0.5, || b().segment(P::Wood, [0.0, 0.2, 0.0], [0.05, 1.2, 0.1], 0.05).cube(P::Steel, [0.0, 0.14, 0.0], [0.24, 0.34, 0.04]));
        }
        Meeting::Rival => if e.act == Waits {
            let on = st.somebody(0, 5, 7, 1.05, at, facing(at), bodies::holds());
            st.with(5, key("a notebook"), on, Vec3::new(0.0, 1.15, -0.36), || b().cube(P::Carpet, [0.0; 3], [0.24, 0.02, 0.3]).rotated([40.0, 0.0, 0.0]).cube(P::Cream, [0.0, 0.02, 0.0], [0.2, 0.02, 0.26]).rotated([40.0, 0.0, 0.0]));
            st.with(6, key("a red scarf"), on, Vec3::Y * 1.5, || b().cylinder(P::Carpet, [0.0; 3], [0.34, 0.12, 0.34]).cube(P::Carpet, [0.12, -0.3, 0.2], [0.14, 0.6, 0.04]));
            st.lit(at + Vec3::Y * 1.9, [1.0, 0.5, 0.35], 0.6, 8.0);
        } else if e.over() { st.stands(1, key("a dropped book"), at + Vec3::Y * 0.03, 0.4, || b().cube(P::Carpet, [0.0; 3], [0.24, 0.05, 0.3])) },
        Meeting::UnderIce => if !e.over() {
            let k = 0.5 + 0.5 * (now * 2.0).sin();
            let p = Vec3::new(at.x, st.game.places.ground(at.x, at.z), at.z);
            st.glows(0, key("under the ice"), Transform::from_translation(p + Vec3::Y * 0.015).with_rotation(Quat::from_rotation_y(facing(at))).with_scale(Vec3::splat(0.85 + 0.15 * k)), || b().cylinder(P::Aether, [0.0; 3], [0.55, 0.02, 0.55]).cube(P::Aether, [0.5, 0.0, -0.25], [0.16, 0.02, 0.3]).cube(P::Aether, [-0.5, 0.0, -0.25], [0.16, 0.02, 0.3]).cube(P::White, [0.0, 0.012, 0.0], [0.2, 0.01, 0.2]));
            if e.act == Begun && (e.t / 1.6).fract() < 0.15 { st.ring(1, P::White, p, 0.5 + (e.t / 1.6).fract() * 8.0) }
            st.lit(p + Vec3::Y * 0.5, [0.35, 0.95, 1.0], 0.8 + 0.4 * k, 10.0);
        } else { let p = Vec3::new(at.x, st.game.places.ground(at.x, at.z), at.z); st.stands(1, key("a small hole in the ice"), p, 0.0, || b().cylinder(P::Dark, [0.0, 0.02, 0.0], [1.1, 0.03, 1.1]).shard(P::White, [0.6, 0.06, 0.1], [0.4, 0.1, 0.3]).shard(P::White, [-0.4, 0.05, 0.5], [0.3, 0.1, 0.4])) },
        Meeting::YourFace => {
            let torn = e.over();
            st.stands(0, key(("a poster", torn)), at, yaw, move || if torn { b().segment(P::Wood, [-0.6, 0.0, 0.1], [-0.6, 2.2, 0.1], 0.1).segment(P::Wood, [0.6, 0.0, 0.1], [0.6, 2.2, 0.1], 0.1).cube(P::Planks, [0.0, 1.45, 0.05], [1.4, 1.3, 0.06]).cube(P::Cream, [-0.3, 1.9, 0.0], [0.24, 0.16, 0.02]).cube(P::Iron, [0.0, 2.28, 0.0], [0.5, 0.06, 0.4]).cube(P::Glow, [0.0, 2.22, -0.08], [0.3, 0.05, 0.12]) } else { poster() });
            st.lit(at + Vec3::Y * 2.0 + ahead * 1.6, WARM, 0.35, 8.0);
        }
        Meeting::CallsAgain => again(st, e, at, if e.vel == Vec3::ZERO { facing(at) } else { yaw }, turned),
        Meeting::Blown => if !e.over() {
            let up = 0.35 + 0.45 * (e.t * 2.6).sin().max(0.0);
            let turn = Quat::from_euler(EulerRot::YXZ, e.t * 2.3, 0.6 * (e.t * 3.1).sin(), e.t * 1.7);
            let fate = e.fate;
            st.thing(0, key(("blown", fate)), at + Vec3::Y * up, turn, move || match fate { 0 => hat(P::Navy), 1 => b().cube(P::Cream, [0.0; 3], [0.34, 0.02, 0.24]).cube(P::Carpet, [0.0, 0.015, 0.0], [0.07, 0.01, 0.07]), 2 => b().cube(P::Leaf, [0.0; 3], [0.3, 0.01, 0.15]).cube(P::Leaf, [0.35, 0.12, 0.1], [0.3, 0.01, 0.15]).cube(P::Leaf, [-0.3, 0.2, -0.1], [0.3, 0.01, 0.15]), _ => b().shard(P::White, [0.0; 3], [0.4, 0.46, 0.3]) });
            st.lit(at + Vec3::Y * 1.1, [0.9, 0.92, 1.0], 0.5, 6.0);
            st.fx.dust(at + Vec3::Y * 0.1, 0.05, st.dt * 5.0);
        },
        Meeting::PasserBy => {
            let on = st.somebody(0, paint, look, 0.94 + 0.03 * e.odd(5, 5) as f32, at, if e.vel == Vec3::ZERO { facing(at) } else { yaw }, if e.act == Begun { st.waves() } else { bodies::stands() });
            st.with(5, key("a bundle"), on, Vec3::new(-0.1, 1.25, 0.32), || b().shard(P::Canvas, [0.0; 3], [0.5, 0.6, 0.4]).cylinder(P::Navy, [0.0, 0.32, 0.0], [0.16, 0.6, 0.16]).rotated([0.0, 0.0, 90.0]));
            let l = st.with(6, key("lantern"), on, Vec3::new(0.3, 0.75, -0.15), lantern);
            st.lit(l + Vec3::Y * 0.5 - (near - at).normalize_or_zero() * 0.2, WARM, 0.4, 9.0);
        }
        Meeting::Trail => if !turned { st.stands(0, key("a pocket"), at, yaw, || b().shard(P::Canvas, [0.0, 0.18, 0.0], [0.5, 0.4, 0.44]).shard(P::Gold, [0.12, 0.34, 0.0], [0.16, 0.1, 0.14])); st.fx.mote(at + Vec3::Y * 0.5, [1.0, 0.8, 0.4], st.dt * 2.0) },
        Meeting::Falling => {}
        Meeting::Cat => {
            let g = st.cast.goes(key(("cat", e.id)), at, if e.vel == Vec3::ZERO { facing(at) } else { yaw }, 7.0, st.dt, now);
            let q = Quat::from_rotation_y(g.yaw);
            let k = (g.pace / 2.0).min(1.0);
            let p = g.at + Vec3::Y * 0.02 * (g.phase * 2.0).sin().abs() * k;
            st.thing(0, key("a tin cat"), p, q, cat);
            for (n, (x, z)) in [(-0.06, -0.15), (0.06, -0.15), (-0.06, 0.16), (0.06, 0.16)].into_iter().enumerate() { let a = 0.6 * k * (g.phase + if n % 3 == 0 { 0.0 } else { PI }).sin(); st.thing(1 + n, key("a cat's leg"), p + q * Vec3::new(x, 0.2, z), q * Quat::from_rotation_x(a), || b().cube(P::Steel, [0.0, -0.1, 0.0], [0.045, 0.2, 0.045])) }
            st.thing(6, key("a cat's tail"), p + q * Vec3::new(0.0, 0.32, 0.2), q * Quat::from_rotation_x(0.5) * Quat::from_rotation_z(0.4 * (now * 2.6).sin()), || b().segment(P::Metal, [0.0; 3], [0.0, 0.3, 0.05], 0.035).segment(P::Copper, [0.0, 0.3, 0.05], [0.0, 0.4, 0.0], 0.04));
            st.lit(p + Vec3::Y * 0.6 + q * Vec3::NEG_Z * 0.5, GREEN, 0.07, 3.0);
        }
    }
}

fn xz_far(a: Vec3, b: Vec3) -> f32 { Vec2::new(a.x - b.x, a.z - b.z).length() }
/// The way something stands that does not turn with the light over it.
fn yaw_of(e: &Encounter) -> f32 { e.odd(12, 628) as f32 / 100.0 }

/// A thread between two places.
fn string(st: &mut Stage, n: usize, a: Vec3, c: Vec3) {
    let t = Transform { translation: (a + c) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Z, (c - a).normalize_or(Vec3::Z)), scale: Vec3::new(0.02, 0.02, a.distance(c)) };
    st.easel.put(st.meshes, key(("string", st.id, n)), key("string"), t, || b().cube(P::Linen, [0.0; 3], [1.0; 3]));
}

/// MR PENNY: thin, polite, with an umbrella.
fn penny(st: &mut Stage, n: usize, at: Vec3, yaw: f32) {
    let on = st.somebody(n, 1, 9, 1.14, at, yaw, bodies::holds());
    st.with(n + 1, key("a tall hat"), on, Vec3::Y * 2.12, || b().cylinder(P::Dark, [0.0; 3], [0.46, 0.03, 0.46]).cylinder(P::Dark, [0.0, 0.26, 0.0], [0.3, 0.5, 0.3]).cylinder(P::Gold, [0.0, 0.05, 0.0], [0.31, 0.06, 0.31]));
    st.with(n + 2, key("an umbrella"), on, Vec3::new(0.34, 1.5, -0.2), || { let mut m = b().segment(P::Walnut, [0.0, -0.7, 0.0], [0.0, 1.05, 0.0], 0.035).cone(P::Dark, [0.0, 0.95, 0.0], [1.5, 0.34, 1.5]); for i in 0..8 { let a = i as f32 * TAU / 8.0; m = m.shard(P::Gold, [a.sin() * 0.73, 0.79, a.cos() * 0.73], [0.05, 0.05, 0.05]) } m });
}

/// The man with the cups, his table, and what goes on on it.
fn cups(st: &mut Stage, e: &Encounter, at: Vec3, yaw: f32, ahead: Vec3, right: Vec3) {
    let now = st.now;
    let table = at + ahead * 0.4;
    if !(e.over() && !e.foes.is_empty()) {
        let busy = e.act == Act::Begun;
        let k = if busy { 0.35 * (now * 9.0).sin() } else { 0.0 };
        let on = st.somebody(0, 5, 8, 1.02, at - ahead * 0.55, yaw, bodies::stands().set(ARM_L, 0.9 + k, 0.0, 0.1).set(ARM_R, 0.9 - k, 0.0, -0.1).set(FORE_L, 0.7, 0.0, 0.0).set(FORE_R, 0.7, 0.0, 0.0));
        st.with(5, key("a tall hat"), on, Vec3::Y * 1.9, || hat(P::Purple));
    }
    st.stands(1, key("a small table"), table, yaw, || b().cube(P::Carpet, [0.0, 0.84, 0.0], [1.7, 0.05, 0.7]).cube(P::Carpet, [0.0, 0.66, -0.35], [1.7, 0.36, 0.02]).cube(P::Gold, [0.0, 0.5, -0.36], [1.7, 0.03, 0.02]).segment(P::Oak, [-0.7, 0.0, 0.0], [-0.7, 0.84, 0.0], 0.07).segment(P::Oak, [0.7, 0.0, 0.0], [0.7, 0.84, 0.0], 0.07));
    let slot = |n: f32| table + right * (n - 1.0) * 0.55 + Vec3::Y * 0.87;
    // What is shown afterwards is how it was.
    let mut was = e.clone();
    if matches!(e.act, Act::Ends | Act::Over) { was.n[2] = (e.n[2] - 1).max(0) }
    let (first, all) = swaps(&was);
    let (shown, each) = (shows_ball_for(), swap_seconds());
    let done = if e.act == Act::Begun { ((e.t - shown) / each).max(0.0) } else { all.len() as f32 };
    let mut slots = [0_usize, 1, 2];
    let mut places = [0.0_f32, 1.0, 2.0];
    let mut lifts = [Vec3::ZERO; 3];
    let raised = match e.act { Act::Begun => 1.0 - smooth((e.t / shown).clamp(0.0, 1.0) * 1.6 - 0.6).clamp(0.0, 1.0), Act::Ends | Act::Over => smooth((e.t * 2.0).min(1.0)), _ => 0.0 };
    for (i, (a, c)) in all.iter().enumerate() {
        let k = (done - i as f32).clamp(0.0, 1.0);
        if k <= 0.0 { break }
        let (x, y) = (slots.iter().position(|s| s == a).unwrap_or(0), slots.iter().position(|s| s == c).unwrap_or(0));
        let s = smooth(k);
        let bow = (k * PI).sin() * 0.24;
        (places[x], places[y]) = (*a as f32 + (*c as f32 - *a as f32) * s, *c as f32 + (*a as f32 - *c as f32) * s);
        (lifts[x], lifts[y]) = (ahead * bow, -ahead * bow);
        if k >= 1.0 { (lifts[x], lifts[y]) = (Vec3::ZERO, Vec3::ZERO); (slots[x], slots[y]) = (*c, *a) }
    }
    let ball_under = first;
    for n in 0..3 {
        let p = slot(places[n]) + lifts[n];
        let up = if e.act == Act::Begun && n != ball_under { 0.0 } else { raised * 0.26 };
        st.stands(2 + n, key("a cup"), p + Vec3::Y * up, yaw, || b().cylinder(P::Copper, [0.0, 0.11, 0.0], [0.2, 0.22, 0.2]).cylinder(P::Gold, [0.0, 0.02, 0.0], [0.24, 0.04, 0.24]).cylinder(P::Copper, [0.0, 0.23, 0.0], [0.15, 0.03, 0.15]));
    }
    let cheats = e.fate == 1 && e.act != Act::Begun;
    if raised > 0.02 && !cheats { st.glows(0, key("a red ball"), Transform::from_translation(slot(places[ball_under]) + Vec3::Y * 0.06), || b().ball(P::Coral, [0.0; 3], [0.12, 0.12, 0.12])) }
    st.lit(table + Vec3::Y * 1.9 + ahead * 0.7, WARM, 0.45, 8.0);
}

/// Somebody one has met before.
fn again(st: &mut Stage, e: &Encounter, at: Vec3, yaw: f32, turned: bool) {
    let paint = e.odd(77, 8) as u8;
    match why(e) {
        Later::Loan => { if !turned { penny(st, 0, at, yaw) } st.lit(at + Vec3::Y * 1.9, WARM, 0.5, 7.0) }
        Later::GiantFriend | Later::GiantBrother => { if !turned { st.of_kind(0, Kind::Hauler, 1.0, at, yaw, bodies::holds()); } st.lit(at + Vec3::Y * 3.0, [1.0, 0.6, 0.35], 0.8, 13.0) }
        w => if !turned {
            let on = st.somebody(0, paint, e.odd(78, 6), 1.0, at, yaw, if e.act == Act::Turns { st.waves() } else { bodies::stands() });
            if matches!(w, Later::ParcelKept | Later::ParcelOpened) { st.with(5, key(("hat", 1)), on, Vec3::Y * 1.86, || hat(P::Navy)); }
            if w == Later::Hunters { st.with(6, key("a poster roll"), on, Vec3::new(0.3, 1.2, -0.2), || b().cylinder(P::Cream, [0.0; 3], [0.1, 0.6, 0.1])); }
            if matches!(w, Later::Grateful | Later::Guest) { st.with(7, key(("stuff", Stuff::Bread)), on, Vec3::new(0.0, 1.05, -0.42), || props::stuff(Stuff::Bread)); }
            st.lit(at + Vec3::Y * 2.5, WARM, 0.4, 8.0);
        },
    }
}
