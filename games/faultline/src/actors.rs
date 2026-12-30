//! Everybody on the field, moving: legs, turrets and wings, shots and what they do, what is left
//! of those who fall. It reads the battle and what happened in it, and never changes it.

use crate::{
    data::{Flight, Kind, People, Skill},
    desk::Desk,
    models::{Motion, parts},
    round::Round,
    stage::{self, FLIGHT, Stage},
    world::{Body, Event, NOBODY, Order, Stance, What, World as Battle},
};
use oz_arcade::{controls::Shakes, easel::turn, prelude::*, sparks::Spark};
use std::{collections::HashMap, f32::consts::TAU};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const FIRE: Vec3 = v(1.0, 0.55, 0.18);
const ACID: Vec3 = v(0.6, 1.0, 0.15);
const RAY: Vec3 = v(0.35, 0.85, 1.0);
const BLOOD: Vec3 = v(0.55, 0.12, 0.42);
const DUST: Vec3 = v(0.22, 0.16, 0.12);
const VOLT: Vec3 = v(0.5, 0.75, 1.0);
const PSI: Vec3 = v(0.75, 0.4, 1.0);

/// What is remembered of one body from frame to frame, only to draw it.
#[derive(Default, Clone)]
struct Life {
    turn: f32,
    turret: f32,
    gait: f32,
    /// Since it last shot or struck, from 1 to 0.
    kick: f32,
    flash: f32,
    age: f32,
    down: f32,
    lean: Vec2,
    at: Vec2,
    frame: u32,
}

/// A building of someone else's, as it was when last seen.
struct Known {
    kind: Kind,
    owner: u8,
    at: Vec2,
    turn: f32,
}

/// A piece flying off.
struct Chunk {
    shape: String,
    at: Vec3,
    vel: Vec3,
    turn: Quat,
    spin: Vec3,
    size: f32,
    life: f32,
    tint: Vec3,
    burns: bool,
}

struct Beam {
    from: Vec3,
    to: Vec3,
    color: Vec3,
    wide: f32,
    life: f32,
    long: f32,
    crooked: bool,
}

struct Glow {
    at: Vec3,
    color: Vec3,
    power: f32,
    life: f32,
    long: f32,
}

#[derive(Resource, Default)]
pub struct Actors {
    lives: HashMap<u32, Life>,
    known: HashMap<u32, Known>,
    chunks: Vec<Chunk>,
    beams: Vec<Beam>,
    glows: Vec<Glow>,
    stains: Vec<(Vec3, f32, f32, f32)>,
    thorns: Vec<(Vec3, f32)>,
    /// How hard the view shakes, 0 to 1.
    pub shake: f32,
    clock: f32,
    frame: u32,
    round: u32,
    tick: u32,
    /// Blows close by lately: how hot the music gets.
    pub heat: f32,
}

impl Actors {
    fn glow(&mut self, at: Vec3, color: Vec3, power: f32, long: f32) {
        if self.glows.len() < 40 {
            self.glows.push(Glow { at, color, power, life: long, long });
        }
    }
    fn beam(&mut self, from: Vec3, to: Vec3, color: Vec3, wide: f32, long: f32, crooked: bool) {
        if self.beams.len() < 160 {
            self.beams.push(Beam { from, to, color, wide, life: long, long, crooked });
        }
    }
    fn throw(&mut self, c: Chunk) {
        if self.chunks.len() < 220 {
            self.chunks.push(c);
        }
    }
    /// Buildings of others that are remembered: for the small map.
    pub fn remembered(&self) -> impl Iterator<Item = (Kind, u8, Vec2)> {
        self.known.values().map(|k| (k.kind, k.owner, k.at))
    }
    pub fn known_at(&self, at: Vec2) -> bool {
        self.known.values().any(|k| k.at.distance(at) < k.kind.def().size as f32 * 0.5)
    }
}

pub fn yaw(f: Vec2) -> f32 {
    (-f.x).atan2(-f.y)
}

/// Where shots leave and hit it: this high above its feet.
fn chest(k: Kind) -> f32 {
    let d = k.def();
    if d.size > 0 { 0.5 + d.size as f32 * 0.28 } else { d.radius * 1.5 }
}

/// How tall it stands, for bars over it and for rising out of the ground.
pub fn tall(k: Kind) -> f32 {
    let d = k.def();
    match k {
        Kind::Arc => 2.9,
        Kind::Titan => 3.2,
        Kind::Behemoth => 2.6,
        Kind::Colossus => 4.4,
        _ if d.size >= 5 => 3.6,
        _ if d.size > 0 => 1.0 + d.size as f32 * 0.55,
        _ if d.flies() => 0.9,
        _ => d.radius * 2.6 + 0.2,
    }
}

/// Everything a drawn part needs to know of whose it is.
struct Pose<'a> {
    life: &'a Life,
    root: Transform,
    clock: f32,
    moving: f32,
    color: Vec3,
    paint: Option<Paint>,
    dim: f32,
    shadow: bool,
}

fn put(easel: &mut Easel, k: Kind, p: &Pose, seed: f32) {
    let l = p.life;
    for part in parts(k) {
        let mut t = Transform::from_translation(part.at);
        match part.motion {
            Motion::Still => {}
            Motion::Leg(phase, swing) => {
                let a = (l.gait + phase) * TAU;
                t.rotation = Quat::from_rotation_x(a.sin() * swing * p.moving);
                t.translation.y += a.cos().max(0.0) * 0.06 * p.moving;
            }
            Motion::Turret => t.rotation = Quat::from_rotation_y(l.turret - l.turn),
            Motion::Barrel => {
                t.rotation = Quat::from_rotation_y(l.turret - l.turn);
                t.translation += t.rotation * v(0.0, 0.0, l.kick * l.kick * 0.2);
            }
            Motion::Spin(w) if w == 0.0 => t.rotation = Quat::from_rotation_x(-l.gait * 7.0),
            Motion::Spin(w) => t.rotation = Quat::from_rotation_y((p.clock * w + seed) % TAU),
            Motion::Flap(side, quick) => t.rotation = Quat::from_rotation_z(side * (0.12 + (p.clock * quick + seed).sin() * 0.55)),
            Motion::Float(h) => t.translation.y += (p.clock * 1.7 + seed + part.at.x * 4.0).sin() * h,
            Motion::Breathe(k) => t.scale = Vec3::splat(1.0 + (p.clock * 2.3 + seed).sin() * k),
            Motion::Strike => {
                t.rotation = Quat::from_rotation_x(-(l.kick * TAU * 0.5).sin() * 0.7);
                t.translation.z -= (l.kick * TAU * 0.5).sin() * 0.22;
            }
            Motion::Brace(d) => t.translation.y += d * l.down,
        }
        let paint = p.paint.unwrap_or_else(|| {
            let base = if part.team { livery(p.color) } else { Vec3::ONE };
            let hot = 1.0 + (l.flash * 3.0).round() / 3.0 * 1.6;
            if !part.team && hot == 1.0 && p.dim > 0.99 { Paint::Own } else { Paint::Tint(base * p.dim * hot) }
        });
        let at = p.root * t;
        if p.shadow { easel.put(&part.shape, at, paint) } else { easel.put_light(&part.shape, at, paint) }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut a: ResMut<Actors>,
    mut easel: ResMut<Easel>,
    mut sparks: ResMut<Sparks>,
    mut stage: ResMut<Stage>,
    mut images: ResMut<Assets<Image>>,
    mut shakes: ResMut<Shakes>,
    r: Res<Round>,
    desk: Res<Desk>,
    settings: Res<Settings>,
    room: Res<Room>,
    time: Res<Time>,
) {
    let a = &mut *a;
    let Some(w) = r.world.as_deref() else { return };
    // (Another battle, one behind the menus too: its clock starts again.)
    let which = if room.playing() { r.no } else { u32::MAX };
    let again = w.tick < a.tick;
    a.tick = w.tick;
    if again || a.frame == 0 || which != a.round && (room.playing() || r.demo) {
        *a = Actors { round: which, tick: w.tick, ..default() };
        easel.shape("thorn", {
            let mut s = Sculpt::new();
            s.plain().rod(Vec3::NEG_Y * 0.4, v(0.05, 0.7, 0.0), 0.13, 0.01, v(0.66, 0.54, 0.42));
            s
        });
        easel.shape("stain", {
            let mut s = Sculpt::new();
            let edge: Vec<Vec3> = (0..11).map(|i| { let t = i as f32 / 11.0 * TAU; v(t.cos(), 0.0, -t.sin()) * (0.75 + (i * 7 % 5) as f32 * 0.09) }).collect();
            s.of(oz_arcade::easel::Surface::Soil).plate(&edge, Vec3::splat(0.03));
            s
        });
    }
    let dt = if r.still { 0.0 } else { time.delta_secs().min(0.1) };
    a.clock += dt;
    a.frame += 1;
    let team = r.me.map(|m| w.team(m));
    let (focus, reach) = (desk.focus, desk.reach());
    stage::veil(&mut stage, &mut images, Some(w), team, dt);
    stage::dress(&mut stage, &mut easel, &mut sparks, focus, reach, dt);
    // What happened.
    for e in &r.events {
        happen(a, &mut sparks, &mut shakes, &stage, &desk, w, team, e, settings.get("shake"));
    }
    let see = |b: &Body| team.is_none_or(|t| w.sees(t, b)) || w.team(b.owner) == team.unwrap_or(9);
    let part = r.part;
    let icons = desk.icons();
    for b in w.bodies.iter().filter(|b| b.alive()) {
        let at = b.was.lerp(b.at, part);
        let land = b.kind.is_land();
        if !land && !see(b) {
            continue;
        }
        if b.solid() && !land && team.is_some_and(|t| w.team(b.owner) != t) {
            a.known.insert(b.id, Known { kind: b.kind, owner: b.owner, at: b.at, turn: 0.0 });
        }
        if at.distance_squared(focus) > (reach + 4.0).powi(2) {
            continue;
        }
        let frame = a.frame;
        let clock = a.clock;
        let new = !a.lives.contains_key(&b.id);
        let l = a.lives.entry(b.id).or_insert_with(|| Life { turn: yaw(b.face), turret: yaw(b.face), at, age: if w.tick < 30 { 9.0 } else { 0.0 }, ..default() });
        if l.frame + 1 < frame && !new {
            (l.at, l.turn, l.turret) = (at, yaw(b.face), yaw(b.face));
        }
        l.frame = frame;
        l.age += dt;
        l.kick = (l.kick - dt * 5.0).max(0.0);
        l.flash = (l.flash - dt * 9.0).max(0.0);
        let gone = at.distance(l.at);
        let speed = if dt > 0.0 { gone / dt } else { 0.0 };
        l.at = at;
        l.gait += gone / (b.radius() * 3.4).max(0.6);
        let moving = (speed / 1.2).min(1.0);
        let d = b.kind.def();
        let want = yaw(b.face);
        let was = l.turn;
        // (How quick it turns goes with its size: a titan takes its time, a wasp does not.)
        if !b.solid() {
            l.turn += turn(l.turn, want) * (dt * (14.0 / (0.6 + b.radius()))).min(1.0);
        }
        let aim = w.get(b.target).filter(|t| t.alive()).map_or(l.turn, |t| yaw(t.at - b.at));
        l.turret += turn(l.turret, aim) * (dt * 14.0).min(1.0);
        let bank = (turn(was, l.turn) / dt.max(1e-3) * 0.12).clamp(-0.5, 0.5);
        l.lean = l.lean.lerp(Vec2::new(if b.flies() { bank } else { bank * 0.25 }, -(speed / d.speed.max(1.0)) * if b.flies() { 0.16 } else { 0.05 } + l.kick * l.kick * 0.09), (dt * 8.0).min(1.0));
        let down = match b.stance {
            Stance::Digging(_) | Stance::Dug => 1.0,
            _ => 0.0,
        };
        l.down += (down - l.down) * (dt * 5.0).min(1.0);
        let l = l.clone();
        let ground = stage.height(at);
        let mut root = Transform::from_xyz(at.x, ground, at.y).with_rotation(Quat::from_rotation_y(if b.solid() { 0.0 } else { l.turn }));
        if b.flies() {
            root.translation.y = ground.max(1.0) + FLIGHT + (clock * 1.4 + b.id as f32).sin() * 0.08;
        } else if b.walks() {
            root.translation.y += 0.7 + (clock * 6.0).sin() * 0.06 * moving;
        } else if b.kind.is_unit() {
            root.translation.y += (l.gait * TAU * 2.0).sin().abs() * 0.05 * moving;
        }
        root.rotation *= Quat::from_rotation_z(l.lean.x) * Quat::from_rotation_x(l.lean.y);
        let lit = if land { 1.0 - stage.dark(at) * 0.95 } else { 1.0 };
        let color = r.color(b.owner);
        let mut pose = Pose { life: &l, root, clock, moving, color, paint: None, dim: (lit * 6.0).round() / 6.0, shadow: true };
        if icons && !land && !b.kind.is_building() {
            icon(&mut easel, b, &pose);
            continue;
        }
        match b.kind {
            Kind::Ore => {
                pose.root.scale = Vec3::splat(0.55 + 0.45 * (b.amount as f32 / 1200.0).min(1.0));
                pose.root.rotation = Quat::from_rotation_y(b.id as f32 * 1.7);
            }
            Kind::Vent => {
                if w.bodies.iter().any(|t| t.kind.is_tap() && t.at.distance_squared(b.at) < 0.5) {
                    continue;
                }
                if lit > 0.4 && b.amount > 0 {
                    steam(&mut sparks, pose.root.translation, dt);
                    easel.lamp(pose.root.translation + Vec3::Y * 0.8, v(0.3, 1.0, 0.45), 18.0, 5.0);
                }
            }
            Kind::Wreck => {
                pose.root.scale = Vec3::splat((0.5 + b.amount as f32 / 60.0).min(1.8));
                if (b.ends.saturating_sub(w.tick)) > 0 && sparks.rng.chance(dt * 3.0) && lit > 0.4 {
                    smoke(&mut sparks, pose.root.translation + Vec3::Y * 0.3, 0.3);
                }
            }
            Kind::Egg => {
                let k = b.queue.first().map_or(0.6, |j| 1.0 - j.left / j.all.max(1.0));
                pose.root.scale = Vec3::splat(0.6 + k * 0.55);
                pose.root.rotation *= Quat::from_rotation_z((clock * 9.0 + b.id as f32).sin() * 0.05 * k);
            }
            _ => {}
        }
        if !b.done() {
            rise(&mut easel, &mut sparks, &pose, b, dt);
            continue;
        }
        if b.kind.is_unit() && l.age < 0.35 {
            // Pops out with a little too much, and settles.
            let k = l.age / 0.35;
            pose.root.scale *= 0.35 + 0.65 * (1.0 + 0.35 * (k * TAU * 0.5).sin()) * k.sqrt();
        }
        if l.down > 0.02 && b.kind != Kind::Howitzer {
            pose.root.translation.y -= l.down * if b.kind == Kind::Burr { 0.3 } else { tall(b.kind) * 0.72 };
            pose.shadow = false;
        }
        if d.hidden && b.kind != Kind::Lens {
            pose.paint = Some(Paint::Haze(color * 0.25 + v(0.03, 0.05, 0.09)));
        } else if b.ends > 0 && b.kind == Kind::Grub && b.ends.saturating_sub(w.tick) < 40 && a.frame % 6 < 3 {
            pose.dim = 0.5;
        }
        put(&mut easel, b.kind, &pose, b.id as f32 * 1.3);
        extras(a, &mut easel, &mut sparks, w, b, &pose, dt);
    }
    // Those not seen for a while are forgotten; so are buildings we see are gone.
    let frame = a.frame;
    if frame.is_multiple_of(120) {
        a.lives.retain(|_, l| l.frame + 600 > frame);
    }
    a.known.retain(|id, k| {
        if w.get(*id).is_some_and(|b| b.alive() && see(b)) {
            return true;
        }
        let half = k.kind.def().size as f32 * 0.5 - 0.3;
        !(team.is_none_or(|t| w.seen_at(t, k.at) >= 2) || team.is_some_and(|t| [(-half, 0.0), (half, 0.0), (0.0, half), (0.0, -half)].iter().any(|(x, y)| w.seen_at(t, k.at + Vec2::new(*x, *y)) >= 2)))
    });
    for (id, k) in &a.known {
        if w.get(*id).is_some_and(|b| b.alive() && see(b)) || k.at.distance_squared(focus) > (reach + 4.0).powi(2) {
            continue;
        }
        let life = Life::default();
        put(&mut easel, k.kind, &Pose { life: &life, root: Transform::from_translation(stage.at(k.at)).with_rotation(Quat::from_rotation_y(k.turn)), clock: 0.0, moving: 0.0, color: r.color(k.owner), paint: None, dim: 0.33, shadow: false }, 0.0);
    }
    shots(a, &mut easel, &mut sparks, &stage, w, team, part);
    zones(a, &mut easel, &mut sparks, &stage, w);
    leftovers(a, &mut easel, &mut sparks, &stage, dt);
    a.shake = (a.shake - dt * 1.9).max(0.0);
    if a.shake > 0.0 && room.playing() {
        // (Squared: small ones hardly, large ones at once.) In parts of how far the eye is away.
        let k = a.shake * a.shake * settings.get("shake") * SHAKEN * desk.far;
        let t = a.clock * 23.0;
        let by = Vec3::new((t * 1.31).sin() + (t * 2.17).sin() * 0.5, (t * 1.73).cos() * 0.6, (t * 1.57).sin()) * k;
        easel.eye.translation += by;
        easel.eye.rotate_local_z((t * 1.1).sin() * k * 0.012);
    }
    a.heat = (a.heat - dt * 0.12).max(0.0);
}

/// From far up units are marks: a shape for what they are, in their color.
fn icon(easel: &mut Easel, b: &Body, p: &Pose) {
    let d = b.kind.def();
    let size = 0.55 + (d.supply as f32).sqrt() * 0.16;
    let at = p.root.translation + Vec3::Y * 1.2;
    let light = Paint::Light(p.color * 1.1);
    let spin = Quat::from_rotation_y(TAU / 8.0);
    if d.flies() {
        easel.put_light("cone", Transform::from_translation(at).with_rotation(Quat::from_rotation_y(p.life.turn) * Quat::from_rotation_x(-TAU / 4.0)).with_scale(v(size * 0.7, size * 1.8, size * 0.7)), light);
    } else if b.kind.is_worker() {
        easel.put_light("ball", Transform::from_translation(at).with_scale(Vec3::splat(size * 0.45)), light);
    } else if d.reach() > 2.5 {
        easel.put_light("cube", Transform::from_translation(at).with_rotation(spin).with_scale(v(size, 0.2, size)), light);
    } else {
        easel.put_light("cube", Transform::from_translation(at).with_scale(v(size, 0.2, size)), light);
    }
}

/// A building coming to be, each people's in its own way.
fn rise(easel: &mut Easel, sparks: &mut Sparks, p: &Pose, b: &Body, dt: f32) {
    let k = b.built.clamp(0.0, 1.0);
    let (at, half, high) = (p.root.translation, b.size() as f32 * 0.5, tall(b.kind));
    let mut root = p.root;
    match b.kind.def().people {
        People::Bloom => root.scale = Vec3::splat(0.2 + 0.8 * k.sqrt() + (p.clock * 5.0).sin() * 0.02),
        People::Lattice => {
            // Light first, matter after it.
            let ghost = Pose { root, paint: Some(Paint::Haze(RAY * (0.16 + 0.08 * (p.clock * 6.0).sin()))), life: p.life, shadow: false, ..*p };
            put(easel, b.kind, &ghost, 0.0);
            easel.lamp(at + Vec3::Y, RAY, 40.0, 5.0);
            root.translation.y -= (1.0 - k) * (high + 0.4);
            if sparks.rng.chance(dt * 14.0) {
                let off = v(sparks.rng.range(-half, half), high * k, sparks.rng.range(-half, half));
                sparks.add(Spark { at: at + off, vel: Vec3::Y * 1.2, color: RAY * 1.5, size: 0.05, life: 0.8, fall: 0.0, ..default() });
            }
        }
        _ => {
            root.translation.y -= (1.0 - k) * high * 0.9;
            let iron = v(0.3, 0.26, 0.2);
            for (x, z) in [(-half, -half), (half, -half), (-half, half), (half, half)] {
                easel.put("cube", Transform::from_translation(at + v(x * 0.96, high * 0.45, z * 0.96)).with_scale(v(0.09, high * 0.9, 0.09)), Paint::Tint(iron));
            }
            for y in [0.35, 0.85] {
                easel.put("cube", Transform::from_translation(at + v(0.0, high * y, -half * 0.96)).with_scale(v(half * 1.95, 0.07, 0.07)), Paint::Tint(iron));
                easel.put("cube", Transform::from_translation(at + v(half * 0.96, high * y, 0.0)).with_scale(v(0.07, 0.07, half * 1.95)), Paint::Tint(iron));
            }
            if b.hands > 0 && sparks.rng.chance(dt * 9.0) {
                let off = v(sparks.rng.range(-half, half), high * k * 0.8 + 0.2, -half);
                sparks.burst(at + off, VOLT * 2.0, 5, 2.5);
                easel.lamp(at + off - Vec3::Z * 0.4, VOLT, 60.0, 5.0);
            }
        }
    }
    put(easel, b.kind, &Pose { root, life: p.life, paint: None, ..*p }, 0.0);
}

/// How far the hardest blow throws the eye, in parts of its distance.
const SHAKEN: f32 = 0.011;

/// A player's color as paint: deeper than on the screen, for the sun bleaches it.
fn livery(c: Vec3) -> Vec3 {
    c.powf(2.0) * 0.72
}

fn steam(sparks: &mut Sparks, at: Vec3, dt: f32) {
    if sparks.rng.chance(dt * 5.0) {
        let off = v(sparks.rng.range(-0.5, 0.5), 0.2, sparks.rng.range(-0.5, 0.5));
        sparks.add(Spark { at: at + off, vel: v(0.2, 1.3, 0.0), color: v(0.12, 0.34, 0.16), size: 0.3, grow: 2.2, life: 1.8, fall: -0.2, drag: 0.4, smoke: false, ..default() });
    }
}

fn smoke(sparks: &mut Sparks, at: Vec3, size: f32) {
    let off = sparks.way() * size * 0.3;
    sparks.add(Spark { at: at + off, vel: v(0.35, 1.1, 0.1), color: Vec3::splat(0.045), size, grow: 2.0, life: 1.5, fall: -0.3, drag: 0.4, smoke: true, ..default() });
}

/// What goes on around somebody: work, harm, haste, what is carried.
fn extras(a: &mut Actors, easel: &mut Easel, sparks: &mut Sparks, w: &Battle, b: &Body, p: &Pose, dt: f32) {
    let at = p.root.translation;
    let d = b.kind.def();
    let ahead = p.root.rotation * Vec3::NEG_Z;
    let hurt = b.hp / w.full(b.kind).max(1.0);
    if b.kind.is_worker() {
        if b.load > 0 {
            let held = Transform::from_translation(at + ahead * 0.42 + Vec3::Y * 0.52).with_scale(v(0.12, 0.17, 0.12));
            easel.put_light("gem", held, Paint::Light(if b.flux { v(0.3, 1.0, 0.4) } else { v(0.35, 0.7, 1.0) } * 1.3));
        } else if p.moving < 0.2 && b.work > 0 && matches!(b.orders.front(), Some(Order::Gather(_))) {
            let hand = at + ahead * 0.35 + Vec3::Y * 0.5;
            if d.people == People::Lattice {
                sparks.line(hand, at + ahead * 0.95 + Vec3::Y * 0.4, RAY * 1.4, 0.05);
            }
            if sparks.rng.chance(dt * 7.0) {
                let c = if d.people == People::Bloom { SAP_DUST } else { v(0.6, 0.85, 1.4) };
                sparks.spray(at + ahead * 0.8 + Vec3::Y * 0.4, Vec3::Y - ahead * 0.4, c, 3, 2.0, 0.6);
            }
        } else if b.kind == Kind::Rivet && p.moving < 0.2 && matches!(b.orders.front(), Some(Order::Build(..) | Order::Help(_))) && sparks.rng.chance(dt * 12.0) {
            sparks.spray(at + ahead * 0.6 + Vec3::Y * 0.4, Vec3::Y - ahead * 0.5, VOLT * 2.0, 4, 2.6, 0.6);
            a.glow(at + ahead * 0.6 + Vec3::Y * 0.5, VOLT, 25.0, 0.08);
        }
    }
    // Hurt machines smoke, hurt buildings burn, hurt creatures drip.
    if hurt < 0.5 && d.people != People::Wild || b.kind == Kind::Colossus {
        let half = d.size as f32 * 0.3;
        let rate = if d.size > 0 { (0.6 - hurt) * 16.0 } else { (0.5 - hurt) * 7.0 };
        if sparks.rng.chance((dt * rate).max(0.0)) {
            let off = v(sparks.rng.range(-half, half), tall(b.kind) * sparks.rng.range(0.4, 0.8), sparks.rng.range(-half, half));
            if d.people == People::Bloom {
                sparks.add(Spark { at: at + off, vel: v(0.0, 0.3, 0.0), color: ACID * 0.7, size: 0.08, life: 0.7, fall: 6.0, ..default() });
            } else {
                smoke(sparks, at + off, 0.16 + d.radius * 0.18);
                if d.size > 0 && hurt < 0.4 {
                    sparks.add(Spark { at: at + off, vel: Vec3::Y * 1.4, color: FIRE * 1.6, size: 0.3, grow: -0.6, life: 0.55, fall: -1.0, ..default() });
                    a.glow(at + off, FIRE, 34.0, 0.3);
                }
            }
        }
    }
    if b.haste > 0 && d.size == 0 && sparks.rng.chance(dt * 16.0) {
        sparks.add(Spark { at: at + Vec3::Y * 0.4 - ahead * 0.2, vel: -ahead * 2.0, color: FIRE * 1.5, size: 0.09, life: 0.25, ..default() });
    }
    if b.slow > 0 && sparks.rng.chance(dt * 6.0) {
        sparks.add(Spark { at: at + Vec3::Y * 0.2, vel: Vec3::Y * 0.5, color: ACID * 0.6, size: 0.1, life: 0.6, ..default() });
    }
    // Dust under those who run.
    if p.moving > 0.8 && !d.flies() && d.radius > 0.4 && sparks.rng.chance(dt * 3.0 * d.radius) {
        sparks.add(Spark { at: at + Vec3::Y * 0.08, vel: v(0.0, 0.35, 0.0) - ahead * 0.5, color: DUST * 0.6, size: 0.14 + d.radius * 0.12, grow: 1.6, life: 0.7, fall: -0.1, drag: 1.5, smoke: true, ..default() });
    }
    // Jets of what flies on them.
    if matches!(b.kind, Kind::Lance) && sparks.rng.chance(dt * 40.0) {
        for x in [-0.3, 0.3] {
            sparks.add(Spark { at: at + p.root.rotation * v(x, 0.0, 1.0), vel: -ahead * 3.0, color: VOLT * 1.4, size: 0.12, grow: -0.7, life: 0.16, ..default() });
        }
    }
    // Lamps of buildings, so that a base is a place at night.
    if d.size > 0 && b.owner != NOBODY {
        let (c, power) = match d.people {
            People::Anvil => (v(1.0, 0.6, 0.25), 34.0),
            People::Bloom => (v(0.95, 0.4, 0.75), 24.0),
            _ => (RAY, 28.0),
        };
        let working = !b.queue.is_empty() && w.works(b);
        let beat = if working { 1.2 + 0.4 * (p.clock * 5.0 + b.id as f32).sin() } else { 0.75 };
        let half = d.size as f32 * 0.5;
        easel.lamp(at + v(0.0, tall(b.kind) * 0.5, -half - 0.5), c, power * beat * if d.size > 3 { 2.2 } else { 1.0 }, 4.0 + half * 2.0);
        if working && d.people == People::Anvil && sparks.rng.chance(dt * 2.2) {
            smoke(sparks, at + v(-half * 0.4, tall(b.kind), half * 0.4), 0.2);
        }
        if !w.works(b) && a.frame % 40 < 26 {
            // Dark without a node near.
            easel.put_light("gem", Transform::from_translation(at + Vec3::Y * (tall(b.kind) + 0.7)).with_scale(Vec3::splat(0.24)), Paint::Light(v(1.4, 0.3, 0.2)));
        }
    }
}

const SAP_DUST: Vec3 = v(0.5, 0.9, 0.5);

/// How a weapon looks when it is used.
enum Look {
    Tracer(Vec3),
    Rail(Vec3),
    Flame,
    Volt,
    Claw(Vec3),
    Sweep(Vec3),
    Thorns,
    Shell(Vec3),
    Bolt(Vec3),
    Spit(Vec3),
    Rocket,
}

fn style(k: Kind, arm: usize) -> Look {
    let a = &k.def().arms[arm];
    match k {
        Kind::Bulwark => Look::Flame,
        Kind::Wasp => Look::Volt,
        Kind::Longbore => Look::Rail(VOLT * 1.6),
        Kind::Thornback => Look::Thorns,
        Kind::Arc => Look::Sweep(v(1.4, 0.7, 0.35)),
        Kind::Halo => Look::Rail(RAY * 1.2),
        Kind::Lance | Kind::Cathedral => Look::Rocket,
        Kind::Titan if arm == 1 => Look::Rocket,
        Kind::Shade => Look::Claw(PSI * 1.6),
        Kind::Sentinel => Look::Claw(RAY * 1.5),
        _ if a.range < 1.0 => Look::Claw(v(0.9, 0.75, 0.6)),
        _ => match (a.flight, k.def().people) {
            (Flight::Lob(_), _) => Look::Shell(FIRE),
            (Flight::Homing(_), People::Bloom | People::Wild) => Look::Spit(if matches!(k, Kind::Spitter | Kind::Gnat) { ACID } else { v(1.0, 0.6, 0.75) }),
            (Flight::Homing(_), _) => Look::Bolt(if k == Kind::Glint { v(0.6, 1.0, 0.8) } else { RAY }),
            (_, People::Lattice) => Look::Rail(v(1.2, 1.0, 0.5)),
            _ => Look::Tracer(v(1.6, 1.0, 0.45)),
        },
    }
}

/// How much weight something of this size has when it shoots or falls.
fn weight(k: Kind) -> f32 {
    let d = k.def();
    if d.size > 0 { 0.4 + d.size as f32 * 0.2 } else { (d.worth() / 420.0).sqrt().clamp(0.25, 1.5) }
}

#[allow(clippy::too_many_arguments)]
fn happen(a: &mut Actors, sparks: &mut Sparks, shakes: &mut Shakes, stage: &Stage, desk: &Desk, w: &Battle, team: Option<u8>, e: &Event, shaken: f32) {
    let near = |p: Vec2| 1.0 - (p.distance(desk.focus) / desk.reach()).min(1.0);
    let seen = |p: Vec2| team.is_none_or(|t| w.seen_at(t, p) >= 2);
    let up = |p: Vec2, high: bool| stage.at(p) + Vec3::Y * if high { FLIGHT } else { 0.0 };
    let shows = |p: Vec2| near(p) > 0.0 && seen(p);
    let mut jolt = |a: &mut Actors, p: Vec2, k: f32| {
        let k = k * near(p);
        if k > 0.03 && shaken > 0.0 {
            a.shake = (a.shake + k).min(1.0);
        }
        if k > 0.12 {
            shakes.0.push((k.min(1.0), 0.12 + k * 0.2));
        }
    };
    match e {
        Event::Fired { id, kind, arm, from, to, target, high } => {
            if !shows(*to) && !shows(*from) {
                return;
            }
            let heavy = weight(*kind);
            a.heat = (a.heat + 0.012 * heavy).min(1.0);
            let from_high = kind.def().flies();
            let face = yaw(*to - *from);
            if let Some(l) = a.lives.get_mut(id) {
                l.kick = 1.0;
                l.turret = face;
            }
            let way = Vec3::new(to.x - from.x, 0.0, to.y - from.y).normalize_or(Vec3::Z);
            let goal = w.get(*target).map_or(0.4, |t| chest(t.kind));
            let gun = up(*from, from_high) + way * (kind.def().radius * 1.25) + Vec3::Y * if from_high { 0.0 } else { chest(*kind) };
            let aim = up(*to, *high) + Vec3::Y * if *high { 0.0 } else { goal } + sparks.way() * 0.12;
            match style(*kind, *arm as usize) {
                Look::Tracer(c) => {
                    a.beam(gun, aim, c, 0.03 + heavy * 0.022, 0.07, false);
                    sparks.flash(gun, c * 1.4, 0.16 + heavy * 0.22, 0.06);
                    sparks.spray(gun, way, c, 2 + (heavy * 3.0) as usize, 5.0, 0.25);
                    sparks.spray(aim, -way + Vec3::Y * 0.5, FIRE * 1.5, 3 + (heavy * 5.0) as usize, 4.0, 0.5);
                    a.glow(gun, c, 26.0 + heavy * 50.0, 0.07);
                    if heavy > 0.9 {
                        sparks.puff(aim, Vec3::splat(0.1), 2, 0.35);
                        jolt(a, *to, 0.05);
                    }
                }
                Look::Rail(c) => {
                    a.beam(gun, aim, c, 0.035 + heavy * 0.03, 0.17, false);
                    sparks.flash(gun, c, 0.3, 0.09);
                    sparks.spray(aim, -way + Vec3::Y * 0.4, c * 1.3, 7, 5.0, 0.6);
                    a.glow(gun, c, 45.0, 0.1);
                    a.glow(aim, c, 45.0, 0.12);
                }
                Look::Flame => {
                    let long = kind.def().arms[*arm as usize].range + 0.9;
                    for i in 0..16 {
                        let k = i as f32 / 16.0;
                        let vel = (way + sparks.way() * 0.17) * long * (1.5 + k * 1.7);
                        sparks.add(Spark { at: gun - Vec3::Y * 0.2, vel, color: v(1.5, 0.55, 0.12) * (1.6 - k), size: 0.16 + k * 0.1, grow: 2.2, life: 0.36, fall: -1.2, drag: 1.6, ..default() });
                    }
                    a.glow(gun + way * 1.2, FIRE, 95.0, 0.28);
                }
                Look::Volt => {
                    a.beam(gun, aim, VOLT * 1.7, 0.05, 0.16, true);
                    a.glow(aim, VOLT, 60.0, 0.14);
                    sparks.burst(aim, VOLT * 1.8, 6, 3.0);
                }
                Look::Claw(c) => {
                    let mid = aim - way * 0.15;
                    let side = way.cross(Vec3::Y);
                    for s in [-0.16, 0.0, 0.16] {
                        a.beam(mid + side * (s + 0.24) + Vec3::Y * (0.24 + s), mid + side * (s - 0.24) - Vec3::Y * 0.2, c, 0.02 + heavy * 0.012, 0.1, false);
                    }
                    sparks.spray(mid, -way + Vec3::Y, c, 3 + (heavy * 5.0) as usize, 3.2, 0.7);
                    if heavy > 0.9 {
                        sparks.hoop(up(*to, *high) + Vec3::Y * 0.1, Vec3::Y, DUST * 3.0, 1.6, 0.25);
                        sparks.puff(up(*to, *high), DUST * 0.7, 4, 0.5);
                        jolt(a, *to, 0.13);
                    }
                }
                Look::Sweep(c) => {
                    let side = way.cross(Vec3::Y) * 1.5;
                    let low = up(*to, false) + Vec3::Y * 0.12;
                    for i in -3..=3 {
                        let p = low + side * (i as f32 / 3.0);
                        a.beam(gun + Vec3::Y * 0.8, p, c * (1.0 - (i as f32).abs() * 0.1), 0.028, 0.1 + (i + 3) as f32 * 0.028, false);
                        sparks.spray(p, Vec3::Y, FIRE * 1.7, 3, 3.0, 0.5);
                    }
                    a.glow(low + Vec3::Y * 0.5, FIRE, 90.0, 0.25);
                    a.stains.push((low - Vec3::Y * 0.08, 0.7, 6.0, 6.0));
                }
                Look::Thorns => {
                    let long = from.distance(*to).max(kind.def().arms[*arm as usize].range);
                    let n = (long * 1.7) as usize;
                    for i in 1..=n {
                        let p = *from + Vec2::new(way.x, way.z) * (long * i as f32 / n as f32) + Vec2::new(sparks.rng.range(-0.25, 0.25), sparks.rng.range(-0.25, 0.25));
                        a.thorns.push((stage.at(p), -(i as f32) * 0.018));
                    }
                }
                Look::Shell(c) => {
                    let gun = gun + Vec3::Y * 0.7 + way * 0.9;
                    sparks.flash(gun, c * 2.0, 0.85, 0.09);
                    sparks.spray(gun, way + Vec3::Y * 0.4, c * 1.6, 12, 7.0, 0.3);
                    sparks.puff(gun, Vec3::splat(0.14), 5, 0.5);
                    sparks.hoop(up(*from, false) + Vec3::Y * 0.1, Vec3::Y, DUST * 2.5, 2.2, 0.3);
                    a.glow(gun, c, 220.0, 0.12);
                    jolt(a, *from, 0.1);
                }
                Look::Bolt(c) => {
                    sparks.flash(gun, c * 1.3, 0.24 + heavy * 0.2, 0.09);
                    a.glow(gun, c, 40.0, 0.09);
                }
                Look::Spit(c) => sparks.spray(gun, way + Vec3::Y * 0.3, c, 4, 3.0, 0.4),
                Look::Rocket => {
                    sparks.puff(gun, Vec3::splat(0.12), 2, 0.25);
                    sparks.flash(gun, FIRE * 1.5, 0.3, 0.08);
                }
            }
        }
        Event::Landed { kind, arm, at, high } => {
            if !shows(*at) {
                return;
            }
            let here = up(*at, *high) + Vec3::Y * 0.35;
            let splash = kind.def().arms[*arm as usize].splash;
            match style(*kind, *arm as usize) {
                Look::Shell(c) => {
                    sparks.blast(here, c, 0.8);
                    for _ in 0..9 {
                        let vel = v(sparks.rng.range(-2.5, 2.5), sparks.rng.range(3.0, 6.5), sparks.rng.range(-2.5, 2.5));
                        sparks.add(Spark { at: here, vel, color: DUST * 0.5, size: 0.13, life: 0.9, fall: 11.0, smoke: true, ..default() });
                    }
                    a.glow(here, c, 260.0, 0.25);
                    a.stains.push((stage.at(*at) + Vec3::Y * 0.05, splash * 0.8, 14.0, 14.0));
                    jolt(a, *at, 0.24);
                    a.heat = (a.heat + 0.04).min(1.0);
                }
                Look::Spit(c) => {
                    sparks.burst(here, c, 8, 3.0);
                    sparks.flash(here, c, 0.3 + splash * 0.3, 0.12);
                    a.glow(here, c, 26.0, 0.12);
                }
                Look::Rocket => {
                    sparks.blast(here, FIRE, 0.32);
                    a.glow(here, FIRE, 70.0, 0.14);
                }
                Look::Bolt(c) => {
                    sparks.flash(here, c * 1.5, 0.35, 0.1);
                    sparks.burst(here, c * 1.4, 6 + (weight(*kind) * 6.0) as usize, 3.6);
                    a.glow(here, c, 50.0, 0.12);
                    if *kind == Kind::Maul {
                        sparks.hoop(here, Vec3::Y, c * 1.4, 1.1, 0.22);
                        jolt(a, *at, 0.09);
                    }
                }
                _ if *kind == Kind::Popper => pop(a, sparks, stage, *at),
                _ => sparks.burst(here, FIRE, 5, 3.0),
            }
        }
        Event::Struck(id) => {
            if let Some(b) = w.get(*id) {
                if let Some(l) = a.lives.get_mut(id) {
                    l.flash = 1.0;
                }
                if b.shield > 0.0 && shows(b.at) && sparks.rng.chance(0.5) {
                    let r = b.radius() * 1.35;
                    let axis = sparks.way();
                    sparks.hoop(up(b.at, b.flies()) + Vec3::Y * chest(b.kind), axis, RAY * 0.9, r, 0.18);
                }
            }
        }
        Event::Died { kind, at, face, owner, .. } => {
            if shows(*at) {
                fall(a, sparks, stage, *kind, *at, *face, *owner);
                jolt(a, *at, weight(*kind).powi(2) * 0.3);
            }
            a.heat = (a.heat + 0.03).min(1.0);
        }
        Event::Born { kind, at, owner, .. } if shows(*at) && *owner != NOBODY && w.tick > 20 => match kind.def().people {
            People::Lattice => {
                let p = up(*at, kind.def().flies());
                sparks.hoop(p + Vec3::Y * 0.2, Vec3::Y, RAY * 1.6, kind.def().radius * 2.6, 0.4);
                a.beam(p, p + Vec3::Y * 6.0, RAY * 1.3, 0.1 + kind.def().radius * 0.16, 0.3, false);
                a.glow(p + Vec3::Y, RAY, 90.0, 0.3);
            }
            People::Bloom => sparks.burst(up(*at, kind.def().flies()) + Vec3::Y * 0.3, v(1.0, 0.45, 0.7), 12, 3.4),
            _ => sparks.puff(up(*at, false), DUST, 3, 0.35),
        },
        Event::Founded { at, kind, .. } if shows(*at) => sparks.puff(up(*at, false), DUST, 6, kind.def().size as f32 * 0.25),
        Event::Built { at, kind, .. } if shows(*at) => {
            let half = kind.def().size as f32 * 0.6;
            let here = up(*at, false) + Vec3::Y * 0.15;
            let (c, dust) = match kind.def().people {
                People::Bloom => (ACID, BLOOD * 0.3),
                People::Lattice => (RAY * 1.5, RAY * 0.1),
                _ => (FIRE * 1.4, DUST),
            };
            sparks.hoop(here, Vec3::Y, c, half * 2.2, 0.5);
            for i in 0..12 {
                let t = i as f32 / 12.0 * TAU;
                sparks.puff(here + v(t.cos(), 0.0, t.sin()) * half, dust, 1, 0.45);
            }
            a.glow(here + Vec3::Y, c, 110.0, 0.4);
            jolt(a, *at, 0.1);
        }
        Event::Used { skill, from, to, .. } if shows(*to) || shows(*from) => {
            let (f, t) = (up(*from, false) + Vec3::Y * 0.5, up(*to, false) + Vec3::Y * 0.5);
            match skill {
                Skill::Blink => {
                    for p in [f, t] {
                        sparks.flash(p, RAY * 1.6, 0.8, 0.14);
                        sparks.burst(p, RAY * 1.5, 14, 3.0);
                        a.glow(p, RAY, 80.0, 0.2);
                    }
                    a.beam(f, t, RAY, 0.05, 0.2, false);
                }
                Skill::Mend => {
                    a.beam(f, t, v(1.0, 0.5, 0.8), 0.07, 0.35, false);
                    sparks.hoop(t, Vec3::Y, v(1.0, 0.5, 0.8), 1.4, 0.5);
                }
                Skill::Redline => sparks.burst(f, FIRE * 1.6, 6, 2.0),
                Skill::Barrier => sparks.hoop(t, Vec3::Y, v(1.4, 1.1, 0.5), 3.2, 0.4),
                Skill::Quicken => {
                    a.beam(f + Vec3::Y * 3.0, t + Vec3::Y * 2.0, v(1.2, 1.0, 0.5), 0.12, 0.5, false);
                    sparks.hoop(t, Vec3::Y, v(1.4, 1.1, 0.5), 3.0, 0.7);
                }
                Skill::Surge => sparks.burst(t + Vec3::Y * 1.4, ACID * 1.4, 30, 4.0),
                Skill::Brood | Skill::Snare => sparks.puff(t, DUST, 8, 0.7),
                _ => {}
            }
        }
        Event::Dug(at, _) if shows(*at) => {
            sparks.puff(up(*at, false) + Vec3::Y * 0.1, DUST * 0.8, 7, 0.5);
            sparks.hoop(up(*at, false) + Vec3::Y * 0.1, Vec3::Y, DUST * 2.0, 1.5, 0.35);
            for _ in 0..8 {
                let vel = v(sparks.rng.range(-1.6, 1.6), sparks.rng.range(1.5, 3.4), sparks.rng.range(-1.6, 1.6));
                sparks.add(Spark { at: up(*at, false), vel, color: DUST * 0.5, size: 0.09, life: 0.7, fall: 9.0, smoke: true, ..default() });
            }
        }
        Event::Crate(at) if shows(*at) => {
            let p = up(*at, false);
            a.beam(p, p + Vec3::Y * 14.0, FIRE * 1.4, 0.2, 0.4, false);
            sparks.puff(p, DUST, 10, 0.8);
            sparks.burst(p + Vec3::Y, v(0.5, 0.8, 1.5), 24, 4.0);
            jolt(a, *at, 0.2);
        }
        Event::Out(_) => a.shake = 1.0f32.min(a.shake + 0.5),
        _ => {}
    }
}

fn pop(a: &mut Actors, sparks: &mut Sparks, stage: &Stage, at: Vec2) {
    let p = stage.at(at) + Vec3::Y * 0.3;
    sparks.flash(p, ACID * 1.6, 1.3, 0.14);
    for _ in 0..20 {
        let vel = v(sparks.rng.range(-4.0, 4.0), sparks.rng.range(1.0, 5.0), sparks.rng.range(-4.0, 4.0));
        sparks.add(Spark { at: p, vel, color: ACID * 1.2, size: 0.13, life: 0.6, fall: 10.0, ..default() });
    }
    sparks.hoop(p, Vec3::Y, ACID * 1.4, 2.2, 0.3);
    a.glow(p, ACID, 130.0, 0.25);
    a.stains.push((stage.at(at) + Vec3::Y * 0.05, 1.3, 8.0, 8.0));
}

/// The end of somebody, by what they were made of.
fn fall(a: &mut Actors, sparks: &mut Sparks, stage: &Stage, k: Kind, at: Vec2, face: Vec2, owner: u8) {
    let d = k.def();
    let heavy = weight(k);
    let ground = stage.at(at);
    let p = ground + Vec3::Y * if d.flies() { FLIGHT } else { chest(k) * 0.7 };
    if owner == NOBODY {
        if k != Kind::Wreck {
            sparks.burst(p, v(0.4, 0.75, 1.4), 16, 3.0);
        }
        return;
    }
    let toss = |s: &mut Sparks, speed: f32| v(s.rng.range(-1.0, 1.0), s.rng.range(0.7, 1.8), s.rng.range(-1.0, 1.0)) * speed;
    match d.people {
        People::Bloom => {
            let drops = 12 + (heavy * 34.0) as usize;
            for i in 0..drops {
                let vel = toss(sparks, 2.6 + heavy * 1.8);
                let (color, smoke) = if i % 3 == 0 { (ACID * 0.9, false) } else { (BLOOD * 0.55, true) };
                sparks.add(Spark { at: p, vel, color, size: 0.07 + heavy * 0.09, life: 0.8, fall: 11.0, smoke, ..default() });
            }
            sparks.puff(p, BLOOD * 0.4, 3 + (heavy * 4.0) as usize, 0.25 + heavy * 0.4);
            a.stains.push((ground + Vec3::Y * 0.05, 0.4 + heavy * 0.9, 12.0, 12.0));
            if heavy > 0.8 {
                sparks.hoop(ground + Vec3::Y * 0.1, Vec3::Y, BLOOD * 2.0, heavy * 3.0, 0.5);
                a.glow(p, v(1.0, 0.4, 0.7), 150.0, 0.4);
            }
        }
        People::Lattice => {
            sparks.flash(p, RAY * 1.8, 0.6 + heavy * 1.3, 0.2);
            sparks.hoop(p, Vec3::Y, RAY * 1.6, 1.2 + heavy * 2.2, 0.35);
            sparks.burst(p, RAY * 1.5, 14 + (heavy * 26.0) as usize, 4.0 + heavy * 3.0);
            a.glow(p, RAY, 120.0 + heavy * 150.0, 0.35);
            for _ in 0..3 + (heavy * 7.0) as usize {
                let vel = toss(sparks, 2.6 + heavy);
                a.throw(Chunk { shape: "gem".into(), at: p, vel, turn: Quat::IDENTITY, spin: sparks.way() * 9.0, size: 0.09 + heavy * 0.12, life: 2.2, tint: v(0.55, 0.62, 0.7), burns: false });
            }
        }
        _ => {
            sparks.blast(p, if d.people == People::Wild { v(1.0, 0.4, 0.12) } else { FIRE }, 0.35 + heavy * 0.75);
            a.glow(p, FIRE, 140.0 + heavy * 220.0, 0.35);
            a.stains.push((ground + Vec3::Y * 0.05, 0.4 + heavy * 0.9, 16.0, 16.0));
            for _ in 0..3 + (heavy * 9.0) as usize {
                let vel = toss(sparks, 3.0 + heavy * 1.5);
                a.throw(Chunk { shape: "shard".into(), at: p, vel, turn: Quat::IDENTITY, spin: sparks.way() * 12.0, size: 0.6 + heavy * 0.7, life: 3.0, tint: Vec3::ONE, burns: true });
            }
            // The largest parts come off whole.
            if heavy > 0.55 && d.size == 0 {
                let turn = Quat::from_rotation_y(yaw(face));
                for part in parts(k).iter().skip(1).filter(|q| !q.team).take(4) {
                    let vel = toss(sparks, 2.6) + v(face.x, 0.0, face.y);
                    a.throw(Chunk { shape: part.shape.clone(), at: ground + turn * part.at + Vec3::Y * if d.flies() { FLIGHT } else { 0.0 }, vel, turn, spin: sparks.way() * 5.0, size: 1.0, life: 3.4, tint: Vec3::splat(0.3), burns: true });
                }
            }
        }
    }
}

/// What is on its way through the air.
fn shots(a: &mut Actors, easel: &mut Easel, sparks: &mut Sparks, stage: &Stage, w: &Battle, team: Option<u8>, part: f32) {
    for s in &w.shots {
        let k = 1.0 - ((s.left - part) / s.all.max(1.0)).clamp(0.0, 1.0);
        let p = s.from.lerp(s.to, k);
        if team.is_some_and(|t| w.seen_at(t, p) < 2) {
            continue;
        }
        let from = stage.height(s.from) + if s.kind.def().flies() { FLIGHT } else { chest(s.kind) };
        let to = stage.height(s.to) + if s.high { FLIGHT } else { 0.5 };
        let mut at = Vec3::new(p.x, from + (to - from) * k, p.y);
        let way = Vec3::new(s.to.x - s.from.x, 0.0, s.to.y - s.from.y).normalize_or(Vec3::Z);
        match style(s.kind, s.arm as usize) {
            Look::Shell(c) => {
                at.y += (k * TAU * 0.5).sin() * s.from.distance(s.to) * 0.24;
                easel.put("ball", Transform::from_translation(at).with_scale(Vec3::splat(0.17)), Paint::Light(c * 1.6));
                sparks.add(Spark { at, color: Vec3::splat(0.1), size: 0.14, grow: 1.5, life: 0.5, smoke: true, ..default() });
                easel.lamp(at, c, 40.0, 5.0);
            }
            Look::Spit(c) => {
                at.y += (k * TAU * 0.5).sin() * 0.5;
                let size = 0.1 + weight(s.kind) * 0.09;
                easel.put_light("ball", Transform::from_translation(at).with_scale(Vec3::splat(size)), Paint::Light(c * 1.3));
                if a.frame.is_multiple_of(2) {
                    sparks.add(Spark { at, color: c * 0.8, size: size * 0.8, grow: -0.7, life: 0.25, fall: 3.0, ..default() });
                }
            }
            Look::Rocket => {
                at.y += (k * TAU * 0.5).sin() * 0.7;
                at += way.cross(Vec3::Y) * ((k * 9.0 + s.target as f32).sin() * 0.25 * (1.0 - k));
                easel.put_light("cone", Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::Y, way)).with_scale(v(0.07, 0.34, 0.07)), Paint::Light(if s.kind == Kind::Cathedral { v(1.5, 1.2, 0.6) } else { v(1.2, 1.1, 1.0) }));
                sparks.add(Spark { at: at - way * 0.2, color: FIRE * 1.3, size: 0.12, grow: -0.5, life: 0.16, ..default() });
                if a.frame.is_multiple_of(2) {
                    sparks.add(Spark { at: at - way * 0.3, color: Vec3::splat(0.12), size: 0.1, grow: 1.6, life: 0.55, smoke: true, ..default() });
                }
            }
            Look::Bolt(c) => {
                let size = 0.05 + weight(s.kind) * 0.06;
                easel.put_light("gem", Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::Z, way)).with_scale(v(size, size, 0.34)), Paint::Light(c * 1.8));
                sparks.add(Spark { at, color: c, size: size * 1.6, grow: -0.6, life: 0.14, ..default() });
                if weight(s.kind) > 0.6 {
                    easel.lamp(at, c, 24.0, 4.0);
                }
            }
            _ => easel.put_light("gem", Transform::from_translation(at).with_scale(Vec3::splat(0.1)), Paint::Light(FIRE * 1.5)),
        }
    }
}

fn zones(a: &mut Actors, easel: &mut Easel, sparks: &mut Sparks, stage: &Stage, w: &Battle) {
    for z in &w.zones {
        let at = stage.at(z.at);
        let left = z.until.saturating_sub(w.tick) as f32;
        match z.what {
            What::Dome => {
                let k = (left / 8.0).min(1.0) * (0.12 + 0.06 * (a.clock * 3.0).sin());
                easel.put_light("ball", Transform::from_translation(at).with_scale(v(z.reach, z.reach * 0.75, z.reach)), Paint::Haze(v(1.0, 0.8, 0.35) * k));
                easel.put_light("ring", Transform::from_translation(at + Vec3::Y * 0.12).with_scale(Vec3::splat(z.reach)), Paint::Light(v(1.3, 1.0, 0.45)));
                easel.lamp(at + Vec3::Y * 1.5, v(1.0, 0.8, 0.4), 60.0, 7.0);
            }
            What::Storm => {
                for _ in 0..2 {
                    let off = |s: &mut Sparks| v(s.rng.range(-1.0, 1.0), 0.0, s.rng.range(-1.0, 1.0)) * z.reach * 0.8;
                    let (p, q) = (at + off(sparks) + Vec3::Y * 0.1, at + off(sparks) + Vec3::Y * 2.6);
                    sparks.bolt(p, q, PSI * 1.6, 0.05);
                }
                let off = v(sparks.rng.range(-1.0, 1.0), 0.0, sparks.rng.range(-1.0, 1.0)) * z.reach;
                sparks.add(Spark { at: at + off, vel: Vec3::Y * 2.0, color: PSI, size: 0.1, life: 0.7, fall: -1.0, ..default() });
                easel.put_light("ring", Transform::from_translation(at + Vec3::Y * 0.12).with_scale(Vec3::splat(z.reach)), Paint::Light(PSI * 1.4));
                easel.lamp(at + Vec3::Y * 1.2, PSI, 130.0 + sparks.rng.range(0.0, 90.0), 8.0);
                a.heat = a.heat.max(0.5);
            }
            What::Snare => {
                for i in 0..14 {
                    let t = i as f32 * 2.4;
                    let p = z.at + Vec2::new(t.cos(), t.sin()) * z.reach * (i as f32 / 14.0).sqrt();
                    let up = (left / 10.0).min(1.0) * 0.7;
                    easel.put("thorn", Transform::from_translation(stage.at(p) + Vec3::Y * (up - 0.7)).with_rotation(Quat::from_rotation_y(t) * Quat::from_rotation_z(0.6)), Paint::Tint(v(0.6, 1.0, 0.6)));
                }
                easel.put_light("ring", Transform::from_translation(at + Vec3::Y * 0.12).with_scale(Vec3::splat(z.reach)), Paint::Light(ACID * 0.7));
            }
        }
    }
}

fn leftovers(a: &mut Actors, easel: &mut Easel, sparks: &mut Sparks, stage: &Stage, dt: f32) {
    for c in &mut a.chunks {
        c.life -= dt;
        c.vel.y -= 13.0 * dt;
        c.at += c.vel * dt;
        let spin = c.spin * dt;
        c.turn = (Quat::from_scaled_axis(spin) * c.turn).normalize();
        let floor = stage.height(Vec2::new(c.at.x, c.at.z)) + 0.06;
        if c.at.y < floor {
            c.at.y = floor;
            if c.vel.y < -2.0 {
                sparks.add(Spark { at: c.at, vel: Vec3::Y * 0.5, color: DUST * 0.6, size: 0.16, grow: 1.4, life: 0.5, smoke: true, ..default() });
            }
            c.vel = v(c.vel.x * 0.45, -c.vel.y * 0.32, c.vel.z * 0.45);
            c.spin *= 0.4;
        }
        if c.burns && c.life > 1.4 && sparks.rng.chance(dt * 20.0) {
            sparks.add(Spark { at: c.at, vel: Vec3::Y * 0.6, color: FIRE * 1.2, size: 0.11, grow: -0.6, life: 0.3, ..default() });
        }
        easel.put(&c.shape, Transform::from_translation(c.at).with_rotation(c.turn).with_scale(Vec3::splat(c.size * (c.life * 2.0).min(1.0))), Paint::Tint(c.tint));
    }
    a.chunks.retain(|c| c.life > 0.0);
    for b in &mut a.beams {
        b.life -= dt;
        let k = (b.life / b.long).clamp(0.0, 1.0);
        if b.crooked {
            sparks.bolt(b.from, b.to, b.color * (0.4 + k), b.wide * 1.4);
        } else {
            sparks.line(b.from, b.to, b.color * k * 1.4, b.wide * (0.6 + k));
        }
    }
    a.beams.retain(|b| b.life > 0.0);
    for g in &mut a.glows {
        g.life -= dt;
        easel.lamp(g.at, g.color, g.power * (g.life / g.long).clamp(0.0, 1.0), 3.5 + g.power.sqrt() * 0.4);
    }
    a.glows.retain(|g| g.life > 0.0);
    for s in &mut a.stains {
        s.2 -= dt;
        easel.put_light("stain", Transform::from_translation(s.0).with_rotation(Quat::from_rotation_y(s.0.x * 3.0)).with_scale(Vec3::splat(s.1 * (s.2 / s.3 * 4.0).min(1.0))), Paint::Own);
    }
    a.stains.retain(|s| s.2 > 0.0);
    let many = a.stains.len().saturating_sub(90);
    a.stains.drain(..many);
    for t in &mut a.thorns {
        if t.1 < 0.0 && t.1 + dt >= 0.0 {
            sparks.puff(t.0, DUST * 0.7, 1, 0.25);
            sparks.spray(t.0, Vec3::Y, v(1.0, 0.6, 0.8), 2, 3.0, 0.4);
        }
        t.1 += dt;
        if t.1 > 0.0 {
            let up = (t.1 * 16.0).min(1.0) * ((0.42 - t.1) * 7.0).clamp(0.0, 1.0);
            easel.put("thorn", Transform::from_translation(t.0 + Vec3::Y * (up - 0.75) * 1.0).with_rotation(Quat::from_rotation_y(t.0.x * 5.0) * Quat::from_rotation_z(0.25)), Paint::Own);
        }
    }
    a.thorns.retain(|t| t.1 < 0.45);
}

/// One of them by itself, in the color of this place in [`crate::GAME`]: for the shelf.
pub fn portrait(easel: &mut Easel, k: Kind, color: usize) {
    crate::models::shapes(easel);
    stand(easel, k, Vec3::ZERO, livery(crate::GAME.colors[color]), 0.0);
}

/// Somebody or something as it stands, with nothing going on.
pub fn stand(easel: &mut Easel, k: Kind, at: Vec3, color: Vec3, turn: f32) {
    let life = Life::default();
    put(easel, k, &Pose { life: &life, root: Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)), clock: 0.0, moving: 0.0, color, paint: None, dim: 1.0, shadow: true }, 0.0);
}

/// Something that is not there yet.
pub fn ghost(easel: &mut Easel, k: Kind, at: Vec3, paint: Paint) {
    let life = Life::default();
    put(easel, k, &Pose { life: &life, root: Transform::from_translation(at), clock: 0.0, moving: 0.0, color: Vec3::ONE, paint: Some(paint), dim: 1.0, shadow: false }, 0.0);
}
