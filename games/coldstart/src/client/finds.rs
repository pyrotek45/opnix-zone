//! What moves and what shines on the things to come across, and what is seen of the large ones from afar.

use super::{easel::{Easel, key}, fx::Fx, scene::Shine};
use crate::{
    data::{bodies::{self, man}, finds::Find},
    sim::{Game, finds::{Found, Head}, make, sights::{BOARD_LAMPS, HUB, LAMP_UP, LANTERNS, PICTURE, PIPES, SCREENS, STRAW, pipe}, together::Place, world::{World, chunk_of, middle_of}},
};
use bevy::prelude::*;
use oz_core::{model::{BlockModel, Paint}, noise::smooth};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

/// From how near a small one moves, and a large one, in metres.
const SMALL: f32 = 60.0;
const LARGE: f32 = 150.0;
/// Within how many chunks the lights of large ones are seen, and between which distances those come up out of the fog.
const FAR: i32 = 6;
const COMES_UP: (f32, f32) = (70.0, 130.0);
/// A light is drawn so far in front of what it is on, or that would hide it (m).
const IN_FRONT: f32 = 6.0;
/// Nothing is drawn further off than this (m): what is, is drawn nearer and smaller.
const SKY: f32 = 340.0;
/// How much of what there is of a head's turn is left after a second.
const TURNS: f32 = 2.2;
const WARM: [f32; 3] = [1.0, 0.62, 0.28];
const RED: [f32; 3] = [1.0, 0.16, 0.1];
const COOL: [f32; 3] = [0.6, 0.82, 1.0];

/// What is remembered from one frame to the next.
#[derive(Default)]
pub struct Kept {
    /// How far something has gone that goes somewhere: heads, sails, doors.
    eased: HashMap<u64, f32>,
    /// What each chunk shows from afar: where its light is, its color, and whether it blinks.
    far: HashMap<IVec2, Option<(Vec3, [f32; 3], bool, Option<Find>)>>,
}

impl Kept {
    /// Goes toward `to`, by so much of the way a second.
    fn ease(&mut self, id: u64, from: f32, to: f32, k: f32, dt: f32) -> f32 {
        let v = self.eased.entry(id).or_insert(from);
        *v += (to - *v) * (1.0 - (-k * dt).exp());
        *v
    }
    /// Adds up what goes round.
    fn turns(&mut self, id: u64, by: f32) -> f32 {
        let v = self.eased.entry(id).or_insert(0.4);
        *v = (*v + by).rem_euclid(TAU);
        *v
    }
}

fn b() -> BlockModel { BlockModel::new() }

fn sails() -> BlockModel {
    let mut m = b().cylinder(Paint::Iron, [0.0; 3], [0.6, 0.5, 0.6]).rotated([90.0, 0.0, 0.0]);
    for i in 0..4 {
        let q = Quat::from_rotation_z(i as f32 * TAU / 4.0);
        let mut s = b().cube(Paint::Walnut, [0.0, 3.1, 0.1], [0.16, 6.0, 0.14]).cube(Paint::Linen, [0.52, 3.7, 0.02], [0.84, if i == 2 { 2.4 } else { 4.4 }, 0.04]);
        for k in 0..6 { s = s.cube(Paint::Oak, [0.5, 1.5 + k as f32 * 0.88, 0.07], [0.95, 0.06, 0.05]) }
        for p in &mut s.parts { p.pos = q * p.pos; p.rot = q * p.rot }
        m.parts.extend(s.parts);
    }
    m
}

fn canopy() -> BlockModel {
    let mut m = b().cone(Paint::Coral, [0.0, 0.9, 0.0], [9.2, 1.5, 9.2]).cylinder(Paint::Cream, [0.0, 0.02, 0.0], [9.3, 0.3, 9.3]).ball(Paint::Gold, [0.0, 1.8, 0.0], [0.5, 0.5, 0.5]);
    for i in 0..16 { let a = i as f32 / 16.0 * TAU; m = m.cube([Paint::Coral, Paint::Mustard, Paint::Teal, Paint::Rose][i % 4], [a.sin() * 4.62, -0.05, a.cos() * 4.62], [0.9, 0.42, 0.06]).rotated([0.0, a.to_degrees(), 0.0]) }
    m
}
fn bulbs() -> BlockModel {
    let mut m = b();
    for i in 0..24 { let a = i as f32 / 24.0 * TAU; m = m.cube(if i % 2 == 0 { Paint::Glow } else { Paint::Red }, [a.sin() * 4.7, 0.2, a.cos() * 4.7], [0.11, 0.11, 0.11]) }
    m
}
fn horse(paint: Paint) -> BlockModel {
    b().cube(paint, [0.0, 0.0, 0.0], [0.34, 0.42, 0.98]).cube(paint, [0.0, 0.36, -0.5], [0.2, 0.56, 0.26]).rotated([24.0, 0.0, 0.0]).cube(paint, [0.0, 0.62, -0.74], [0.19, 0.22, 0.44]).cube(Paint::Walnut, [0.0, 0.5, -0.36], [0.07, 0.6, 0.14]).rotated([24.0, 0.0, 0.0]).cube(Paint::Carpet, [0.0, 0.23, 0.05], [0.38, 0.06, 0.4])
        .cube(Paint::Walnut, [0.0, -0.05, 0.56], [0.09, 0.5, 0.1]).rotated([-24.0, 0.0, 0.0]).cube(paint, [-0.1, -0.42, -0.42], [0.09, 0.5, 0.1]).rotated([40.0, 0.0, 0.0]).cube(paint, [0.1, -0.42, -0.36], [0.09, 0.5, 0.1]).rotated([20.0, 0.0, 0.0]).cube(paint, [-0.1, -0.42, 0.4], [0.09, 0.5, 0.1]).rotated([-30.0, 0.0, 0.0]).cube(paint, [0.1, -0.42, 0.42], [0.09, 0.5, 0.1]).rotated([-10.0, 0.0, 0.0]).cube(Paint::Dark, [-0.1, 0.68, -0.8], [0.02, 0.05, 0.05]).cube(Paint::Dark, [0.1, 0.68, -0.8], [0.02, 0.05, 0.05])
}

/// The head of a scarecrow: a sack with buttons for eyes.
fn straw_head(n: u8) -> BlockModel {
    let hat = [Paint::Walnut, Paint::Dark, Paint::Ochre][usize::from(n) % 3];
    b().cube(Paint::Canvas, [0.0, 0.17, 0.0], [0.32, 0.34, 0.3]).cube(Paint::Dark, [-0.08, 0.2, -0.155], [0.06, 0.06, 0.02]).cube(Paint::Dark, [0.08, 0.2, -0.155], [0.06, 0.06, 0.02]).cube(Paint::Dark, [0.0, 0.08, -0.155], [0.16, 0.02, 0.02]).cylinder(hat, [0.0, 0.35, 0.0], [0.62, 0.04, 0.62]).cylinder(hat, [0.0, 0.46, 0.0], [0.32, 0.2, 0.32]).cylinder(Paint::Ochre, [0.0, -0.02, 0.0], [0.28, 0.06, 0.28])
}

/// What a chunk shows from afar.
fn beacon(world: &World, c: IVec2) -> Option<(Vec3, [f32; 3], bool, Option<Find>)> {
    let m = middle_of(c);
    let base = || world.height(&world.corners(c), c, m);
    if let Some(f) = make::large_at(world, c) {
        let (up, rgb, blinks) = match f {
            Find::Lighthouse => (LAMP_UP + 2.4, RED, true), Find::Lookout => (14.0, WARM, false), Find::Ship => (11.4, RED, true), Find::Windmill => (6.0, WARM, false), Find::Chapel => (4.5, WARM, false), Find::Dish => (12.4, RED, true),
            Find::Giant => (3.6, WARM, true), Find::DriveIn => (3.0, WARM, false), Find::Greenhouse => (2.6, [1.0, 0.6, 0.66], false), Find::Stair => (10.0, WARM, false), _ => (3.6, [1.0, 0.6, 0.4], false),
        };
        return Some((Vec3::new(m.x, base() + up, m.y), rgb, blinks, Some(f)));
    }
    match make::hearsay(world, c)?.1 {
        Place::Mast => Some((Vec3::new(m.x, base() + 30.0, m.y), RED, true, None)),
        Place::Fair => Some((Vec3::new(m.x, 14.0, m.y), [1.0, 0.45, 0.6], false, None)),
        _ => None,
    }
}

/// The lights of the large ones, over the fog.
fn from_afar(game: &Game, fx: &mut Fx, kept: &mut Kept, eye: Vec3, now: f32) {
    let here = chunk_of(eye);
    if kept.far.len() > 2000 { kept.far.clear() }
    for x in -FAR..=FAR { for z in -FAR..=FAR {
        let c = here + IVec2::new(x, z);
        let Some((at, mut rgb, mut blinks, find)) = *kept.far.entry(c).or_insert_with(|| beacon(&game.places.world, c)) else { continue };
        let lit = find.is_some() && game.touched(c, 0);
        // Before somebody lights it, there is only the little red one on its roof.
        if find == Some(Find::Lighthouse) && lit { (rgb, blinks) = (WARM, false) }
        let (way, far) = ((at - eye).normalize_or(Vec3::Y), at.distance(eye));
        let k = smooth((far - COMES_UP.0) / (COMES_UP.1 - COMES_UP.0));
        if k <= 0.0 || far > FAR as f32 * 64.0 { continue }
        let near = far.min(SKY) - IN_FRONT;
        let p = eye + way * near;
        let k = k * (1.0 - smooth((far - 290.0) / 90.0)) * if blinks { 0.25 + 0.75 * f32::from(u8::from((now * 0.7 + c.x as f32 * 0.37).fract() < 0.45)) } else { 1.0 };
        // As the beam of a lighthouse comes round, it is a star for a moment.
        let round = if find == Some(Find::Lighthouse) && lit { let a = beam_at(now); 1.0 + 7.0 * Vec2::new(a.sin(), a.cos()).dot(Vec2::new(-way.x, -way.z).normalize_or_zero()).abs().powi(40) } else if lit { 1.7 } else { 1.0 };
        let size = near * 0.0045;
        fx.star(p, size, rgb.map(|v| v * 3.5 * k * round.min(2.5)));
        fx.star(p, size * 3.0 * round.sqrt(), rgb.map(|v| v * 0.2 * k * round));
        fx.star(p, size * 7.0 * round.sqrt(), rgb.map(|v| v * 0.06 * k * round));
    } }
}

/// Which way the beam of a lighthouse looks.
fn beam_at(now: f32) -> f32 {
    /// Seconds for one turn.
    const ROUND: f32 = 14.0;
    (now / ROUND).fract() * TAU
}

/// Draws what there is of it round here.
#[allow(clippy::too_many_arguments)]
pub fn draw(game: &Game, easel: &mut Easel, meshes: &mut Assets<Mesh>, shines: &mut Vec<Shine>, fx: &mut Fx, kept: &mut Kept, eye: Vec3, dt: f32, now: f32) {
    from_afar(game, fx, kept, eye, now);
    let here = chunk_of(eye);
    for c in (-2..=2).flat_map(|x| (-2..=2).map(move |z| here + IVec2::new(x, z))) {
        let Some(k) = game.places.made.get(&c) else { continue };
        for (n, f) in k.finds.iter().enumerate() {
            if f.at.distance(eye) > if f.what.large() { LARGE } else { SMALL } { continue }
            let lit = game.touched(c, n);
            let mut b = Brush { easel, meshes, shines, fx, kept, f, id: key((c, n)), lit, eye, dt, now };
            if f.at.distance(eye) < SMALL { for (i, h) in f.heads.iter().enumerate() { b.head(i, h) } }
            b.moves(game);
        }
    }
}

/// What is needed to draw one of them.
struct Brush<'a> {
    easel: &'a mut Easel,
    meshes: &'a mut Assets<Mesh>,
    shines: &'a mut Vec<Shine>,
    fx: &'a mut Fx,
    kept: &'a mut Kept,
    f: &'a Found,
    id: u64,
    /// Somebody has laid a hand on it.
    lit: bool,
    eye: Vec3,
    dt: f32,
    now: f32,
}

impl Brush<'_> {
    fn at(&self, p: [f32; 3], turn: Quat) -> Transform {
        Transform::from_translation(self.f.to(p)).with_rotation(Quat::from_rotation_y(self.f.yaw) * turn)
    }
    fn put(&mut self, what: &'static str, n: usize, p: [f32; 3], turn: Quat, model: impl FnOnce() -> BlockModel) {
        let at = self.at(p, turn);
        self.easel.put(self.meshes, key((self.id, what, n)), key(("find", what)), at, model);
    }
    /// A small block of light, or of anything.
    fn cube(&mut self, what: &'static str, n: usize, paint: Paint, p: [f32; 3], size: [f32; 3]) {
        let at = self.at(p, Quat::IDENTITY).with_scale(Vec3::from(size));
        self.easel.light(self.meshes, key((self.id, what, n)), key(("cube of", paint)), at, move || b().cube(paint, [0.0; 3], [1.0; 3]));
    }
    fn shine(&mut self, p: [f32; 3], rgb: [f32; 3], power: f32, reach: f32) {
        self.shines.push(Shine { at: self.f.to(p), rgb, power, reach });
    }
    /// How far on it is with coming to life: from 0 to 1, by so much of the way a second.
    fn wakes(&mut self, k: f32) -> f32 {
        let (id, to) = (key((self.id, "wakes")), f32::from(u8::from(self.lit)));
        self.kept.ease(id, to, to, k, self.dt)
    }

    /// A head, and where it looks.
    fn head(&mut self, i: usize, h: &Head) {
        let to = self.eye - h.at;
        // Bodies look along -z.
        let toward = |most: f32| { let a = (-to.x).atan2(-to.z) - h.yaw; ((a + PI).rem_euclid(TAU) - PI).clamp(-most, most) };
        let up = to.y.atan2(Vec2::new(to.x, to.z).length()).clamp(-0.5, 0.6);
        let near = to.length();
        let (yaw, pitch) = match self.f.what {
            Find::Parliament if near < 16.0 => (toward(1.7), up),
            Find::Chapel if self.lit => (toward(1.0) * f32::from(u8::from(near < 9.0)), 0.22),
            Find::FullBus if self.lit => (toward(1.5), up),
            Find::Bandstand if self.lit => (0.3 * (self.now * 1.4 + i as f32).sin(), 0.16 * (self.now * 4.4 + i as f32 * 0.4).sin() - 0.1),
            Find::DriveIn if self.lit => (0.0, 0.2 + 0.05 * (self.now * 9.0 + i as f32).sin() * (self.now * 0.35).sin().max(0.0)),
            Find::Heads if !self.lit => return,
            Find::Heads => (if near < 8.0 { toward(1.4) } else { 0.8 * (self.now * 0.5).sin() }, 0.0),
            _ => (0.0, h.nods),
        };
        let (y, p) = (self.kept.ease(key((self.id, i, 'y')), yaw, yaw, TURNS, self.dt), self.kept.ease(key((self.id, i, 'p')), pitch, pitch, TURNS, self.dt));
        let at = Transform::from_translation(h.at).with_rotation(Quat::from_rotation_y(h.yaw + y) * Quat::from_rotation_x(p));
        let (paint, look) = (h.paint, h.look);
        self.easel.put(self.meshes, key((self.id, "head", i)), key(("find's head", paint, look)), at, || if look == STRAW { straw_head(paint) } else { bodies::person(paint, look).limbs[man::HEAD].model.clone() });
    }

    #[allow(clippy::too_many_lines)]
    fn moves(&mut self, game: &Game) {
        let (now, dt, lit) = (self.now, self.dt, self.lit);
        let none = Quat::IDENTITY;
        match self.f.what {
            Find::Lighthouse if lit => {
                let a = beam_at(now) - self.f.yaw;
                self.put("great lamp", 0, [0.0, LAMP_UP, 0.0], none, || b().cylinder(Paint::Glow, [0.0; 3], [0.62, 1.1, 0.62]));
                let from = self.f.to([0.0, LAMP_UP, 0.0]);
                for side in [0.0, PI] {
                    let way = Quat::from_rotation_y(self.f.yaw + a + side) * Vec3::Z;
                    for (wide, k) in [(0.9, 0.035), (1.8, 0.028), (3.0, 0.022), (4.6, 0.016), (6.6, 0.011)] { self.fx.beam(from, from + way * 170.0 - Vec3::Y * 3.0, wide, WARM.map(|v| v * k)) }
                }
                self.shine([a.sin() * 3.0, LAMP_UP, a.cos() * 3.0], WARM, 2.4, 40.0);
            }
            Find::Windmill => {
                let w = self.wakes(0.4);
                let id = key((self.id, "sails"));
                let a = self.kept.turns(id, dt * 0.75 * w);
                self.put("sails", 0, HUB, Quat::from_rotation_z(-a), sails);
            }
            Find::Giant if lit => {
                // It has one eye left, and uses it.
                let mid = self.f.to([-9.1, 2.66, 0.55]);
                let d = (self.eye - mid) * Vec3::new(1.0, 0.0, 1.0);
                let off = d.normalize_or_zero() * (d.length() * 0.05).min(0.16);
                let shuts = if (now * 0.19).fract() > 0.975 { 0.1 } else { 1.0 };
                self.easel.light(self.meshes, key((self.id, "eye")), key(("find", "eye")), Transform::from_translation(mid + off).with_scale(Vec3::new(1.0, 1.0, shuts)), || b().cylinder(Paint::Spark, [0.0; 3], [0.36, 0.04, 0.36]).cylinder(Paint::Aether, [0.0, -0.012, 0.0], [0.56, 0.03, 0.56]));
                self.shine([-9.1, 3.6, 0.55], [0.55, 0.9, 1.0], 1.1 * shuts, 13.0);
            }
            Find::DriveIn if lit => self.film(),
            Find::Carousel => {
                let w = self.wakes(0.5);
                let id = key((self.id, "round"));
                let a = self.kept.turns(id, dt * 0.55 * w);
                self.put("canopy", 0, [0.0, 3.75, 0.0], Quat::from_rotation_y(a), canopy);
                if w > 0.3 { self.put("canopy's lights", 0, [0.0, 3.75, 0.0], Quat::from_rotation_y(a), bulbs); for s in [0.0, PI] { let (x, z) = (a + s).sin_cos(); self.shine([x * 4.0, 3.2, z * 4.0], [1.0, 0.66, 0.42], 1.3 * w, 15.0) } }
                for i in 0..6 {
                    let at = i as f32 / 6.0 * TAU;
                    let paint = [Paint::Cream, Paint::Rose, Paint::Haze, Paint::Mustard, Paint::Bone, Paint::Teal][i];
                    let up = 0.92 + 0.16 * (now * 1.6 + i as f32 * 2.1).sin() * w;
                    let t = self.at([at.sin() * 3.0, up, at.cos() * 3.0], Quat::from_rotation_y(at - PI / 2.0));
                    self.easel.put(self.meshes, key((self.id, "horse", i)), key(("find's horse", i)), t, move || horse(paint));
                }
            }
            Find::Treehouse if lit => { self.cube("lamp", 0, Paint::Glow, [1.2, 3.23, 1.1], [0.15, 0.2, 0.15]); self.shine([1.0, 3.9, 0.8], WARM, 1.0, 13.0) }
            Find::Lanterns if lit => {
                let v = self.wakes(0.8) * 1.06 * LANTERNS.len() as f32;
                for (i, (x, z)) in LANTERNS.into_iter().enumerate().filter(|(i, _)| v > *i as f32) { let y = 1.67 + (i % 3) as f32 * 0.3; self.cube("lamp", i, Paint::Glow, [x, y, z], [0.16, 0.21, 0.16]); if i % 2 == 0 { self.shine([x, y + 0.2, z + 0.3], WARM, 0.9, 11.0) } let p = self.f.to([x, y + 0.3, z]); self.fx.mote(p, [1.0, 0.62, 0.3], dt * 2.0) }
            }
            Find::Cairn if lit => self.put("one more", 0, [0.03, 1.86, 0.0], none, || b().shard(Paint::Sandstone, [0.0, 0.05, 0.0], [0.34, 0.24, 0.3])),
            Find::Mine => {
                let w = self.wakes(0.5);
                if w < 0.95 { let y = 1.62 + w * w * 9.0; let hop = if w < 0.01 { 0.02 * (now * 5.0).sin().max(0.0) } else { 0.0 }; self.put("canary", 0, [1.05 + w * 2.0, y + hop, 1.05 + w * 3.0], Quat::from_rotation_y((now * 0.6).floor() * 1.3), || b().shard(Paint::Mustard, [0.0; 3], [0.09, 0.09, 0.13]).shard(Paint::Mustard, [0.0, 0.06, -0.05], [0.07, 0.07, 0.07]).cube(Paint::Coral, [0.0, 0.06, -0.1], [0.02, 0.02, 0.04]).cube(Paint::Ochre, [0.0, 0.0, 0.09], [0.04, 0.02, 0.1])) }
            }
            Find::FirstHere if lit => self.put("one's own flag", 0, [-0.98, 2.35, -0.6], none, || b().cube(Paint::Mustard, [0.0; 3], [1.36, 0.8, 0.03])),
            Find::LastRoof => { if (now * 0.8).fract() < 0.4 { self.cube("lamp", 0, Paint::Red, [0.04, 2.24, 0.34], [0.1, 0.1, 0.1]) } }
            Find::Beehives => { let p = self.f.to([0.2, 1.1, 0.3]); let a = now * 2.3; self.fx.mote(p + Vec3::new(a.sin() * 1.8, 0.2 * (a * 1.7).sin(), (a * 0.7).cos() * 1.1), [1.0, 0.7, 0.15], dt * 14.0) }
            Find::Shadows if lit => self.put("one's own shadow", 0, [-0.4, 0.0, -0.985], none, || b().cube(Paint::Dark, [0.0, 1.05, 0.0], [0.44, 0.7, 0.02]).cylinder(Paint::Dark, [0.0, 1.58, 0.0], [0.28, 0.02, 0.28]).rotated([90.0, 0.0, 0.0]).cube(Paint::Dark, [-0.12, 0.38, 0.0], [0.15, 0.76, 0.02]).cube(Paint::Dark, [0.12, 0.38, 0.0], [0.15, 0.76, 0.02]).cube(Paint::Dark, [0.36, 1.5, 0.0], [0.11, 0.6, 0.02]).rotated([0.0, 0.0, -24.0]).cube(Paint::Dark, [-0.27, 1.05, 0.0], [0.12, 0.62, 0.02])),
            Find::FireEngine if lit => {
                let (from, to) = (self.f.to([3.4, 1.3, 2.9]), self.f.to([4.6, 1.75, 2.0]));
                self.fx.sparks(from, (to - from).normalize_or(Vec3::Y), usize::from(((now * 60.0) as u32).is_multiple_of(2)) * 2, [0.35, 0.6, 0.9], 7.0);
            }
            Find::LastTree if lit => {
                let v = self.wakes(0.6);
                for (i, p) in [[0.1, 2.7, 0.0], [0.8, 2.4, 0.4], [-0.7, 2.6, 0.2], [0.2, 2.2, -0.5], [-0.2, 2.2, 0.5]].into_iter().enumerate() { let t = self.at(p, Quat::from_rotation_y(i as f32)).with_scale(Vec3::splat(v.max(0.01))); self.easel.put(self.meshes, key((self.id, "leaves", i)), key(("find's leaves", i % 2)), t, move || b().shard(if i % 2 == 0 { Paint::LeafLight } else { Paint::Leaf }, [0.0; 3], [0.7, 0.42, 0.6]).shard(Paint::Blush, [0.2, 0.2, 0.1], [0.14, 0.12, 0.14]).shard(Paint::Snow, [-0.2, 0.16, 0.2], [0.12, 0.1, 0.12])) }
            }
            Find::GlassOrgan if lit => {
                for i in 0..PIPES { let (x, h) = pipe(i); let k = (1.0 - ((now * 1.5 - i as f32 * 0.35).rem_euclid(PIPES as f32 * 0.6))).max(0.0); self.cube("voice", i, Paint::Violet, [x, h * 0.55, -1.2], [0.08 + 0.1 * k, h * 0.7, 0.08 + 0.1 * k]); if k > 0.0 { self.shine([x, h, -0.6], [0.75, 0.45, 1.0], 0.9 * k, 9.0) } }
            }
            Find::Playground => {
                let w = self.wakes(0.5);
                for (i, x) in [-0.3_f32, 1.1].into_iter().enumerate() {
                    let a = if i == 1 { 0.05 + 0.5 * w } else { 0.03 } * (now * 1.9 + i as f32).sin();
                    self.put("swing", i, [x, 2.55, -2.0], Quat::from_rotation_x(a), || b().segment(Paint::Iron, [-0.22, 0.0, 0.0], [-0.22, -2.05, 0.0], 0.025).segment(Paint::Iron, [0.22, 0.0, 0.0], [0.22, -2.05, 0.0], 0.025).cube(Paint::Teal, [0.0, -2.07, 0.0], [0.54, 0.05, 0.24]));
                }
            }
            Find::Clock => {
                let minutes = if lit { game.clock as f32 / 60.0 } else { 9.0 * 60.0 + 41.0 };
                for (i, a) in [minutes / 60.0, minutes / 720.0].into_iter().enumerate() { let long = if i == 0 { 0.44 } else { 0.28 }; let t = self.at([0.0, 3.7, 0.235 + i as f32 * 0.012], Quat::from_rotation_z(-a.fract() * TAU)); self.easel.light(self.meshes, key((self.id, "hand", i)), key(("find's hand", i)), t, move || b().cube(Paint::Dark, [0.0, long / 2.0, 0.0], [0.05, long, 0.01])) }
            }
            Find::FullBus if lit => { self.cube("stopping", 0, Paint::Red, [3.0, 2.42, 0.17], [0.7, 0.12, 0.05]); self.shine([3.4, 2.2, 1.0], RED, 0.7, 9.0) }
            Find::Televisions if lit => {
                for (i, (x, y, w)) in SCREENS.into_iter().enumerate() {
                    if (now * 7.0 + i as f32 * 2.3).sin() > 0.985 { continue }
                    let mid = x - 0.065;
                    self.cube("picture", i, Paint::Screen, [mid, y, -0.479], [w - 0.29, 0.44, 0.006]);
                    let blink = if (now * 0.31).fract() > 0.96 { 0.012 } else { 0.07 };
                    for (k, e) in [-0.11_f32, 0.11].into_iter().enumerate() { self.cube("eyes", i * 2 + k, Paint::Aether, [mid + e, y + 0.06, -0.471], [0.06, blink, 0.008]) }
                    self.cube("mouth", i, Paint::Aether, [mid, y - 0.1, -0.471], [0.2 + 0.04 * (now * 6.0).sin(), 0.025, 0.008]);
                }
                self.shine([0.0, 1.2, 0.3], COOL, 1.0 + 0.15 * (now * 17.0).sin(), 11.0);
            }
            Find::Fountain if lit => {
                let up = self.f.to([0.0, 1.6, 0.0]);
                for i in 0..2 { let a = now * 3.0 + i as f32 * PI; self.fx.sparks(up + Vec3::new(a.sin() * 0.9, 0.0, a.cos() * 0.9), Vec3::new(a.sin() * 0.4, 1.0, a.cos() * 0.4), 1, [0.3, 0.6, 0.8], 2.6) }
            }
            Find::Billboard if lit => {
                let y = 5.82 + 0.37;
                for (i, x) in BOARD_LAMPS.into_iter().enumerate() { self.cube("lamp", i, Paint::White, [x, y - 0.13, 0.55], [0.34, 0.05, 0.16]) }
                for x in [-2.0, 2.0] { self.shine([x, y - 0.6, 1.5], [1.0, 0.9, 0.72], 1.3, 13.0) }
            }
            Find::TollGate => {
                let a = self.wakes(1.6) * 1.35;
                self.put("bar", 0, [1.6, 1.12, 1.1], Quat::from_rotation_z(a), || { let mut m = b(); for i in 0..6 { m = m.cube(if i % 2 == 0 { Paint::Coral } else { Paint::Cream }, [0.3 + i as f32 * 0.45, 0.0, 0.0], [0.45, 0.12, 0.08]) } m.cube(Paint::Iron, [-0.2, 0.0, 0.0], [0.4, 0.24, 0.2]) });
            }
            Find::SpeedCamera => {
                // Whoever goes by faster than one should.
                const TOO_FAST: f32 = 6.4;
                const WAITS: f32 = 6.0;
                let h = &game.hero;
                let fast = game.my_car().map_or(Vec2::new(h.vel.x, h.vel.z).length(), |c| c.pace().abs());
                let since = self.kept.eased.entry(key((self.id, "flash"))).or_insert(WAITS);
                *since += dt;
                if fast > TOO_FAST && *since > WAITS && h.at.distance(self.f.at) < 15.0 { *since = 0.0; let p = self.f.to([0.0, 2.6, 0.9]); self.fx.flash(p, [0.9, 0.95, 1.0], 6.0, 0.22) }
            }
            Find::Signal => { let (paint, rgb, y) = if lit { (Paint::Green, [0.3, 1.0, 0.45], 4.2) } else { (Paint::Red, RED, 5.0) }; self.cube("signal", 0, paint, [0.8, y, -0.36], [0.24, 0.24, 0.05]); self.shine([0.8, y, 0.3], rgb, 0.7, 12.0) }
            _ => {}
        }
    }

    /// The one with the dog.
    fn film(&mut self) {
        let now = self.now;
        let [_, y, z] = PICTURE;
        let gray = 0.75 + 0.25 * (now * 13.0).sin() * (now * 3.1).sin();
        self.shine([-2.6, y, z + 4.5], [0.72, 0.84, 1.0], 2.2 * gray, 17.0);
        self.shine([2.6, y, z + 4.5], [0.72, 0.84, 1.0], 2.2 * gray, 17.0);
        let from = self.f.to([0.0, 1.1, 8.2]);
        for x in [-4.0, -1.3, 1.3, 4.0] { let to = self.f.to([x, y, z]); self.fx.beam(from, to, 1.5, [0.016 * gray, 0.019 * gray, 0.024 * gray]) }
        // It runs after a ball, and brings it back, for ever.
        let t = (now * 0.11).fract();
        let (k, back) = if t < 0.5 { (t * 2.0, 1.0) } else { (2.0 - t * 2.0, -1.0) };
        let x = -4.2 + k * 8.4;
        let hop = (now * 9.0).sin();
        let turn = if back > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(PI) };
        self.put("dog", 0, [x, y - 1.3 + hop.abs() * 0.16, z + 0.03], turn, || b().cube(Paint::Dark, [0.0; 3], [1.5, 0.62, 0.03]).cube(Paint::Dark, [0.9, 0.42, 0.0], [0.6, 0.5, 0.03]).cube(Paint::Dark, [1.26, 0.3, 0.0], [0.36, 0.24, 0.03]).cube(Paint::Dark, [0.72, 0.76, 0.0], [0.16, 0.34, 0.03]).segment(Paint::Dark, [-0.7, 0.2, 0.0], [-1.15, 0.72, 0.0], 0.03));
        for (i, lx) in [-0.6_f32, -0.36, 0.4, 0.62].into_iter().enumerate() { let a = 0.6 * (now * 9.0 + i as f32 * 1.7).sin(); self.put("dog's leg", i, [x + lx * back, y - 1.55 + hop.abs() * 0.16, z + 0.03], Quat::from_rotation_z(a), || b().cube(Paint::Dark, [0.0, -0.36, 0.0], [0.15, 0.72, 0.03])) }
        let ball = if back > 0.0 { [x + 2.6 * (1.0 - k) + 1.2, y - 1.6 + 1.6 * (k * 9.0).sin().abs() * (1.0 - k), z + 0.03] } else { [x - 1.5, y - 1.05, z + 0.03] };
        self.put("ball", 0, ball, Quat::IDENTITY, || b().cylinder(Paint::Dark, [0.0; 3], [0.42, 0.03, 0.42]).rotated([90.0, 0.0, 0.0]));
        self.put("ground", 0, [0.0, y - 2.6, z + 0.024], Quat::IDENTITY, || b().cube(Paint::Slate, [0.0, 0.0, 0.0], [12.8, 0.66, 0.02]).cylinder(Paint::Mustard, [3.9, 4.7, -0.008], [1.5, 0.02, 1.5]).rotated([90.0, 0.0, 0.0]));
    }
}
