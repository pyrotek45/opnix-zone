//! Everybody on the field, moving: legs, turrets and wings, shots and what they do, what is left
//! of those who fall. It reads the battle and what happened in it, and never changes it.

use crate::{
    data::{Boon, Flight, Kind, People, Skill, TICKS},
    desk::Desk,
    models::{Arm, Motion, parts, stride, struts},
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
    /// How much it walks, 0 to 1, and which way as it sees it.
    moving: f32,
    way: Vec3,
    /// How far up its guns point.
    pitch: f32,
    /// How far it has drawn back for the next blow, 0 to 1.
    wind: f32,
    /// The side that struck last, for those who strike by turns.
    hand: f32,
    /// Since it did something special, and since it was hit: from 1 to 0.
    cast: f32,
    flinch: f32,
    /// How quick what turns on it turns, and how far it has.
    haste: f32,
    whirl: f32,
    /// How quick it goes, in parts of what it can.
    speed: f32,
    /// How quick it turns, for tails that come after.
    bend: f32,
    /// A building on its legs, 0 to 1.
    up: f32,
    /// How far its legs are drawn in.
    tuck: f32,
    cargo: usize,
    /// Since a building was done, or let somebody out: it springs. From 1 to 0.
    spring: f32,
    /// Since it was chosen: it straightens up. From 1 to 0.
    heed: f32,
    /// What it does out of boredom, and how far into it, 0 to 1.
    idle: Option<(Idle, f32)>,
    /// Which step it is on, for those whose steps are felt.
    step: i32,
    /// It has won, and jumps for it.
    cheers: bool,
}

/// What somebody does who has nothing to do.
#[derive(Clone, Copy, PartialEq)]
enum Idle {
    Stretch,
    Shake,
    Crouch,
    Lean,
}

/// Somebody who has just fallen.
struct Fallen {
    kind: Kind,
    owner: u8,
    at: Vec3,
    vel: Vec3,
    life: Life,
    /// The way it goes over.
    over: Vec3,
    age: f32,
    down: bool,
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

/// A bullet: a bright streak on its way, and behind it a thin line in the color of whoever shot.
struct Bullet {
    from: Vec3,
    to: Vec3,
    color: Vec3,
    side: Vec3,
    wide: f32,
    age: f32,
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
    /// Who shot at us out of the dark: for a moment one sees what and where it was, no more.
    glimpses: HashMap<u32, (Known, f32)>,
    chunks: Vec<Chunk>,
    fallen: Vec<Fallen>,
    beams: Vec<Beam>,
    bullets: Vec<Bullet>,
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
    /// Who was chosen a frame ago.
    chosen: Vec<u32>,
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
    fn bullet(&mut self, from: Vec3, to: Vec3, color: Vec3, side: Vec3, wide: f32) {
        if self.bullets.len() < 160 {
            self.bullets.push(Bullet { from, to, color, side, wide, age: 0.0 });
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

/// Houses look at whoever plays, who stands south of them: doors, windows and all.
pub(crate) const HOUSE_TURN: f32 = TAU * 0.5;

/// How somebody or something stands when it comes.
fn stands(b: &Body) -> f32 {
    if b.kind.is_land() {
        0.0
    } else if b.solid() {
        HOUSE_TURN
    } else {
        yaw(b.face)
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
        Kind::King => 2.9,
        Kind::Catafalque => 2.2,
        Kind::Gallows => 2.4,
        Kind::Millstone => 3.1,
        Kind::Wrecker => 2.2,
        Kind::Clipper | Kind::Thunderhead => 1.8,
        Kind::Pendulum => 2.1,
        Kind::Cinder => 0.5,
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
    /// What the body does above its feet: it bobs, leans, lunges and is thrown back.
    sway: Transform,
    clock: f32,
    moving: f32,
    color: Vec3,
    paint: Option<Paint>,
    dim: f32,
    shadow: bool,
}

/// The part of a blow in which it lands; the rest is coming back from it.
const BLOW: f32 = 0.16;
/// A foot-long wheel turns once on so much ground.
const WHEEL: f32 = 0.3 * TAU;

impl Life {
    /// How far back, and how far forward, an arm is that strikes now.
    fn blow(&self) -> (f32, f32) {
        let u = 1.0 - self.kick;
        if self.kick <= 0.0 {
            let k = self.wind;
            (k * k * (3.0 - 2.0 * k), 0.0)
        } else if u < BLOW {
            (1.0 - u / BLOW, u / BLOW)
        } else {
            let k = 1.0 - (u - BLOW) / (1.0 - BLOW);
            (0.0, k * k * (3.0 - 2.0 * k))
        }
    }
    /// The jump back of a gun: at once, and slowly home.
    fn recoil(&self) -> f32 {
        if self.kick > 0.94 { (1.0 - self.kick) / 0.06 } else { (self.kick / 0.94).powi(2) }
    }
    fn arm(&self, a: &Arm) -> (Quat, f32) {
        let next = if self.hand > 0.0 { -1.0 } else { 1.0 };
        let (mut back, mut blow) = self.blow();
        if a.turns {
            // The one that has struck comes home while the other is drawn back.
            back *= (a.side == next) as u8 as f32;
            blow *= (a.side == self.hand) as u8 as f32;
        }
        back += (self.cast * TAU * 0.5).sin() * 0.9;
        let mut turns = a.back * back + a.blow * blow;
        turns.x += ((self.gait + if a.side > 0.0 { 0.5 } else { 0.0 }) * TAU).sin() * a.swing * self.moving;
        if a.side < 0.0 {
            (turns.y, turns.z) = (-turns.y, -turns.z);
        }
        (Quat::from_euler(EulerRot::YXZ, turns.y, turns.x, turns.z), a.thrust * (blow - back * 0.35))
    }
}

/// Where a part is, on a body that is where `p` says.
fn placed(motion: Motion, at: Vec3, p: &Pose, seed: f32) -> Transform {
    let l = p.life;
    let mut t = Transform::from_translation(at);
    let aim = turn(l.turn, l.turret);
    match motion {
        Motion::Leg(limb, bone) => return limb.bone(bone, l.gait, l.moving, l.way, &p.sway, l.tuck),
        Motion::Still => {}
        Motion::Arm(a) => {
            let (turned, ahead) = l.arm(&a);
            t.rotation = turned;
            t.translation.z -= ahead;
        }
        Motion::Turret => t.rotation = Quat::from_rotation_y(aim),
        Motion::Gun(back, side) => {
            t.rotation = Quat::from_rotation_y(aim) * Quat::from_rotation_x(l.pitch);
            if side == 0.0 || side == l.hand {
                t.translation += t.rotation * v(0.0, 0.0, l.recoil() * back);
            }
        }
        Motion::Look(k) => t.rotation = Quat::from_rotation_y((aim * k).clamp(-1.3, 1.3)) * Quat::from_rotation_x(l.pitch * k * 0.6 + (p.clock * 1.1 + seed).sin() * 0.05),
        Motion::Spin(0.0) => t.rotation = Quat::from_rotation_x(-(l.gait * TAU) % TAU),
        Motion::Spin(w) => t.rotation = Quat::from_rotation_y((l.whirl * w + seed) % TAU),
        Motion::Flap(side, quick) => {
            // (Down with force, up with less.)
            let k = l.whirl * quick + seed;
            t.rotation = Quat::from_rotation_z(side * (0.14 + (k + k.sin() * 0.35).sin() * 0.55)) * Quat::from_rotation_y(side * k.cos() * 0.14);
        }
        Motion::Tail(place, swing) => {
            let k = (p.clock * 3.2 + seed - place * 0.8).sin() * (1.0 + l.moving * 0.5);
            let (back, blow) = l.blow();
            t.translation.x += k * swing - l.bend * place * place * 0.006;
            t.rotation = Quat::from_rotation_y(k * swing * 2.0 - l.bend * place * 0.05) * Quat::from_rotation_x(place.min(1.0) * (blow - back * 0.35));
        }
        Motion::Float(h) => t.translation.y += (p.clock * 1.7 + seed + at.x * 4.0).sin() * h + (l.cast * TAU * 0.5).sin() * h * 3.0,
        Motion::Breathe(k) => t.scale = Vec3::splat(1.0 + (p.clock * 2.3 + seed).sin() * k),
        Motion::Swell(k) => {
            let (back, blow) = l.blow();
            t.scale = Vec3::splat(1.0 + (p.clock * 2.3 + seed).sin() * k * 0.12 + k * back - k * 0.6 * blow);
        }
        Motion::Jet => t.scale = v(1.0, 1.0, 0.3 + l.speed + (p.clock * 47.0 + seed).sin() * 0.12),
        Motion::Mill(w) => t.rotation = Quat::from_rotation_z((l.whirl * w + seed) % TAU),
        Motion::Hang(k) => {
            let idle = (p.clock * 2.1 + seed + at.x * 3.0).sin() * 0.12;
            let walk = (l.gait * TAU * 2.0).sin() * 0.22 * l.moving;
            t.rotation = Quat::from_rotation_x((walk - l.speed * 0.25 + l.kick * 0.5 + (l.cast * TAU * 2.0).sin() * 0.7) * k) * Quat::from_rotation_z((idle + l.bend * 0.1) * k);
        }
        Motion::Sail(k) => {
            let full = l.speed.min(1.3);
            let slack = (p.clock * 5.0 + seed).sin() * 0.1 * (1.2 - full).max(0.1);
            t.rotation = Quat::from_rotation_y((slack - l.bend * 0.1) * k) * Quat::from_rotation_x(slack * 0.4 * k);
            t.scale = v(1.0, 1.0 + slack * 0.12, 0.45 + full * 0.75 + slack);
        }
        Motion::Flame(k) => {
            let f = (p.clock * 17.0 + seed).sin() * 0.5 + (p.clock * 29.0 + at.x * 9.0).sin() * 0.5;
            t.scale = v(1.0 - f * k * 0.3, 1.0 + f * k + l.kick * 0.5 + l.cast * 0.6, 1.0 - f * k * 0.3);
        }
        Motion::Brace(d) => t.translation.y += d * l.down,
    }
    p.sway * t
}

fn put(easel: &mut Easel, k: Kind, p: &Pose, seed: f32) {
    let l = p.life;
    let legs = if l.up > 0.02 { struts(k.def().size) } else { &[] };
    for part in parts(k).iter().chain(legs) {
        let t = placed(part.motion, part.at, p, seed);
        let paint = p.paint.unwrap_or_else(|| {
            let base = if part.team { livery(p.color) } else { Vec3::ONE };
            let hot = 1.0 + (l.flash * 3.0).round() / 3.0 * 1.6;
            if !part.team && hot == 1.0 && p.dim > 0.99 { Paint::Own } else { Paint::Tint(base * p.dim * hot) }
        });
        let at = p.root * t;
        if p.shadow { easel.put(&part.shape, at, paint) } else { easel.put_light(&part.shape, at, paint) }
    }
}

/// How far below its place somebody is who is dug in.
fn depth(k: Kind) -> f32 {
    match k {
        Kind::Howitzer => 0.0,
        Kind::Burr => 0.3,
        _ => tall(k) * 0.6,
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
            let mut s = Sculpt::coarse();
            s.plain().rod(Vec3::NEG_Y * 0.4, v(0.05, 0.7, 0.0), 0.13, 0.01, v(0.66, 0.54, 0.42));
            s
        });
        easel.shape("root", {
            // Out of the ground, over and in again at the tip.
            let mut s = Sculpt::coarse();
            let at = |k: f32| v((k * 2.6).sin() * 0.16 * k, (k * TAU * 0.36).sin() * 0.75 - 0.08, -k * k * 0.6);
            s.of(oz_arcade::easel::Surface::Foliage);
            for i in 0..7 {
                let (a, b) = (i as f32 / 7.0, (i + 1) as f32 / 7.0);
                s.rod(at(a), at(b), 0.085 * (1.0 - a * 0.8), 0.085 * (1.0 - b * 0.8), v(0.24, 0.12, 0.17));
                if i % 2 == 1 {
                    s.rod(at(b), at(b) + v(if i == 3 { 0.12 } else { -0.12 }, 0.12, 0.05), 0.022, 0.004, v(0.62, 0.52, 0.36));
                }
            }
            s.glow(1.6).ball(at(1.0), Vec3::splat(0.03), ACID);
            s
        });
        easel.shape("mound", {
            // Clods thrown up in a ring around where somebody went in.
            let mut s = Sculpt::coarse();
            s.of(oz_arcade::easel::Surface::Soil);
            s.ball(Vec3::ZERO, v(0.95, 0.1, 0.95), v(0.09, 0.062, 0.046));
            for i in 0..34 {
                let luck = |n: f32| ((i as f32 * n).sin() * 437.6).fract().abs();
                let (t, far, big) = (i as f32 * 2.4, 0.45 + luck(12.9) * 0.7, 0.07 + luck(78.2) * luck(3.7) * 0.26);
                s.block(v(t.cos() * far, 0.04, t.sin() * far), v(big * 1.5, big * 1.1, big * 1.2), v(0.1, 0.07, 0.05) * (0.7 + luck(5.1) * 0.8));
            }
            s
        });
    }
    let dt = if r.still { 0.0 } else { time.delta_secs().min(0.1) };
    a.clock += dt;
    a.frame += 1;
    let team = r.eyes().map(|m| w.team(m));
    let (focus, reach) = (desk.focus, desk.reach());
    stage::veil(&mut stage, &mut images, Some(w), team, dt);
    stage.clear_up(settings.pick("quality"));
    stage::dress(&mut stage, &mut easel, &mut sparks, Some(w), focus, reach, dt);
    // What happened.
    for e in &r.events {
        happen(a, &mut sparks, &mut shakes, &stage, &desk, w, team, e, settings.get("shake"), &|p| r.color(p));
    }
    let see = |b: &Body| team.is_none_or(|t| w.sees(t, b)) || w.team(b.owner) == team.unwrap_or(9);
    let part = r.part;
    let icons = desk.icons();
    let chosen = &desk.chosen;
    for b in w.bodies.iter().filter(|b| b.alive()) {
        let at = b.was.lerp(b.at, part);
        let land = b.kind.is_land();
        if !land && !see(b) {
            continue;
        }
        if b.solid() && !land && team.is_some_and(|t| w.team(b.owner) != t) {
            a.known.insert(b.id, Known { kind: b.kind, owner: b.owner, at: b.at, turn: stands(b) });
        }
        if at.distance_squared(focus) > (reach + 4.0).powi(2) || !easel.seen(stage.at(at) + Vec3::Y * if b.flies() { FLIGHT * 0.5 } else { 1.0 }, ROOM + b.radius() * 2.0) {
            continue;
        }
        let frame = a.frame;
        let clock = a.clock;
        let new = !a.lives.contains_key(&b.id);
        let l = a.lives.entry(b.id).or_insert_with(|| Life { turn: stands(b), turret: stands(b), at, age: if w.tick < 30 { 9.0 } else { 0.0 }, ..default() });
        if l.frame + 1 < frame && !new {
            (l.at, l.turn, l.turret) = (at, stands(b), stands(b));
        }
        l.frame = frame;
        l.age += dt;
        let ground = stage.height(at);
        live(l, b, w, at, part, clock, dt);
        if b.stance == Stance::Dug || b.kind != Kind::Skyhook || l.cargo == b.cargo.len() {
        } else {
            // Up and down on a cable.
            let from = Vec3::new(at.x, ground.max(1.0) + FLIGHT - 0.3, at.y);
            let to = Vec3::new(at.x, ground, at.y);
            a.beams.push(Beam { from, to, color: v(1.2, 0.8, 0.35), wide: 0.05, life: 0.35, long: 0.35, crooked: false });
            sparks.puff(to, DUST, 3, 0.35);
            sparks.hoop(to + Vec3::Y * 0.1, Vec3::Y, v(1.2, 0.8, 0.35), 1.0, 0.25);
        }
        l.cargo = b.cargo.len();
        l.cheers = w.over.is_some_and(|o| o == w.team(b.owner)) && b.kind.is_unit() && b.owner != NOBODY;
        if chosen.contains(&b.id) && !a.chosen.contains(&b.id) {
            l.heed = 1.0;
        }
        let l = l.clone();
        let d = b.kind.def();
        let mut root = Transform::from_xyz(at.x, ground, at.y).with_rotation(Quat::from_rotation_y(l.turn));
        if b.flies() {
            root.translation.y = ground.max(1.0) + FLIGHT + (clock * 1.4 + b.id as f32).sin() * 0.08;
        }
        if b.dash > 0 {
            // A leap: the feet leave the ground.
            let k = 1.0 - ((b.dash as f32 - part) / 6.0).clamp(0.0, 1.0);
            root.translation.y += (k * TAU * 0.5).sin() * 1.1;
            root.rotation *= Quat::from_rotation_x((0.5 - k) * 0.7);
        }
        if matches!(b.stance, Stance::Digging(_) | Stance::Rising(_)) && b.kind != Kind::Howitzer {
            // It works itself in, nose first, and the earth flies.
            root.translation += v((clock * 41.0).sin(), 0.0, (clock * 37.0).cos()) * 0.03;
            root.rotation *= Quat::from_rotation_x(-(l.down * TAU * 0.5).sin() * 0.45);
            if sparks.rng.chance(dt * 30.0) {
                let side = sparks.way() * v(1.0, 0.0, 1.0);
                let vel = side * 1.8 + Vec3::Y * sparks.rng.range(1.6, 3.2);
                sparks.add(Spark { at: Vec3::new(at.x, ground + 0.05, at.y) + side * b.radius() * 0.7, vel, color: DUST * 0.5, size: 0.1, life: 0.6, fall: 9.0, smoke: true, ..default() });
            }
        }
        if l.spring > 0.0 && d.size > 0 {
            // Squeezed and stretched, as if it had taken a breath.
            let k = (l.spring * TAU * 1.6).sin() * l.spring * l.spring * 0.13;
            root.scale = v(1.0 - k * 0.5, 1.0 + k, 1.0 - k * 0.5);
        }
        if d.size > 0 && l.flinch > 0.0 && b.done() {
            root.translation += v((clock * 71.0).sin(), 0.0, (clock * 63.0).cos()) * 0.035 * l.flinch;
        }
        if l.cheers {
            let beat = clock * 5.5 + b.id as f32 * 1.9;
            if d.flies() {
                root.translation.y += (beat * 0.5).sin() * 0.5;
                root.rotation *= Quat::from_rotation_z((beat * 0.5).cos() * 0.45);
            } else {
                root.translation.y += beat.sin().max(0.0) * 0.55 / (0.7 + b.radius());
                root.rotation *= Quat::from_rotation_y((beat * 0.25).sin() * 0.5);
            }
        }
        // The steps of the heavy ones are felt.
        if d.size == 0 && !d.flies() && weight(b.kind) > 0.95 && l.moving > 0.4 && stride(b.kind).is_some() {
            let step = (l.gait * 2.0) as i32;
            if step != l.step {
                if let Some(l) = a.lives.get_mut(&b.id) {
                    l.step = step;
                }
                let side = if step % 2 == 0 { 0.5 } else { -0.5 } * b.radius();
                let foot = root.translation + root.rotation * v(side, 0.06, -b.radius() * 0.5);
                sparks.puff(foot, DUST * 0.6, 3, 0.2 + b.radius() * 0.18);
                sparks.hoop(foot, Vec3::Y, DUST * 1.2, b.radius() * 1.2, 0.22);
                a.stains.push((foot, b.radius() * 0.32, 5.0, 5.0));
                if desk.far < 40.0 {
                    a.shake = (a.shake + 0.05 * weight(b.kind)).min(0.35f32.max(a.shake));
                }
            }
        }
        let sway = sway(&l, b, clock);
        let lit = if land { 1.0 - stage.dark(at) * 0.95 } else { 1.0 };
        let color = r.color(b.owner);
        let mut pose = Pose { life: &l, root, sway, clock, moving: l.moving, color, paint: None, dim: (lit * 6.0).round() / 6.0, shadow: true };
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
            Kind::Cinder => {
                // It glows brighter and stirs the nearer somebody is to getting up.
                let k = b.queue.first().map_or(0.5, |j| 1.0 - j.left / j.all.max(1.0));
                pose.root.rotation *= Quat::from_rotation_z((clock * 14.0 + b.id as f32).sin() * 0.12 * k * k);
                easel.lamp(pose.root.translation + Vec3::Y * 0.5, EMBERS, 10.0 + k * 45.0, 2.5 + k * 1.5);
                if sparks.rng.chance(dt * (4.0 + k * 18.0)) {
                    let off = sparks.way() * v(0.3, 0.0, 0.3);
                    sparks.add(Spark { at: pose.root.translation + off + Vec3::Y * 0.12, vel: v(0.1, 0.9 + k, 0.0), color: EMBERS * 1.4, size: 0.06, life: 0.8, fall: -0.4, ..default() });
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
        if b.kind.is_unit() && d.people == People::Lattice && l.age < APPEARS {
            // Light first, then somebody in it.
            let k = l.age / APPEARS;
            pose.root.scale = v(0.55 + 0.45 * k, 1.0 + (1.0 - k) * (1.0 - k) * 2.2, 0.55 + 0.45 * k);
            if k < 0.75 {
                (pose.paint, pose.shadow) = (Some(Paint::Haze(RAY * (0.7 - k * 0.5))), false);
            }
        } else if b.kind.is_unit() && l.age < 0.35 {
            // Pops out with a little too much, and settles.
            let k = l.age / 0.35;
            pose.root.scale *= 0.35 + 0.65 * (1.0 + 0.35 * (k * TAU * 0.5).sin()) * k.sqrt();
        }
        if l.down > 0.02 && b.kind != Kind::Howitzer {
            pose.root.translation.y -= l.down * depth(b.kind);
            pose.shadow = false;
            // The earth it has thrown up lies around it.
            let r = b.radius() * 1.3;
            easel.put("mound", Transform::from_translation(Vec3::new(at.x, ground - 0.05, at.y)).with_scale(v(r, l.down * (0.5 + r * 0.5), r)), Paint::Own);
        }
        if d.hidden && b.kind != Kind::Lens {
            pose.paint = Some(Paint::Haze(color * 0.25 + v(0.03, 0.05, 0.09)));
        } else if b.ends > 0 && b.kind.is_brief() && b.ends.saturating_sub(w.tick) < 40 && a.frame % 6 < 3 {
            pose.dim = 0.5;
        }
        if d.grows > 0.0 {
            pose.root.scale *= 0.85 + (w.grown_by(b) - 1.0) * 0.55;
        }
        if b.kind == Kind::Echo {
            (pose.paint, pose.shadow) = (Some(Paint::Haze(GHOST * (0.4 + 0.12 * (clock * 7.0 + b.id as f32).sin()))), false);
        }
        put(&mut easel, b.kind, &pose, b.id as f32 * 1.3);
        extras(a, &mut easel, &mut sparks, w, b, &pose, dt);
    }
    a.chosen.clone_from(&desk.chosen);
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
        if w.get(*id).is_some_and(|b| b.alive() && see(b)) || k.at.distance_squared(focus) > (reach + 4.0).powi(2) || !easel.seen(stage.at(k.at), ROOM + k.kind.def().size as f32) {
            continue;
        }
        let life = Life::default();
        put(&mut easel, k.kind, &Pose { life: &life, root: Transform::from_translation(stage.at(k.at)).with_rotation(Quat::from_rotation_y(k.turn)), sway: Transform::IDENTITY, clock: 0.0, moving: 0.0, color: r.color(k.owner), paint: None, dim: 0.33, shadow: false }, 0.0);
    }
    a.glimpses.retain(|id, g| {
        g.1 -= dt;
        g.1 > 0.0 && w.get(*id).is_some_and(|b| b.alive() && !see(b))
    });
    for (k, left) in a.glimpses.values() {
        let life = Life::default();
        let at = stage.at(k.at) + Vec3::Y * if k.kind.def().flies() { FLIGHT } else { 0.0 };
        let paint = Paint::Haze(r.color(k.owner) * 0.5 * (left / GLIMPSED).min(1.0));
        put(&mut easel, k.kind, &Pose { life: &life, root: Transform::from_translation(at).with_rotation(Quat::from_rotation_y(k.turn)), sway: Transform::IDENTITY, clock: 0.0, moving: 0.0, color: r.color(k.owner), paint: Some(paint), dim: 1.0, shadow: false }, 0.0);
    }
    shots(a, &mut easel, &mut sparks, &stage, w, team, part, &|p| r.color(p));
    zones(a, &mut easel, &mut sparks, &stage, w);
    leftovers(a, &mut easel, &mut sparks, &stage, dt);
    fallen(a, &mut easel, &mut sparks, &stage, &r, dt);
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

/// Seconds somebody who shoots at us out of the dark shows.
const GLIMPSED: f32 = 1.2;
/// Metres past the edge of the picture up to which bodies are still drawn: for shadows and what sticks out.
const ROOM: f32 = 3.0;
/// Seconds a unit of the Lattice takes to be there.
const APPEARS: f32 = 0.55;

/// What goes on in somebody's body from one frame to the next.
fn live(l: &mut Life, b: &Body, w: &Battle, at: Vec2, part: f32, clock: f32, dt: f32) {
    let d = b.kind.def();
    let soon = |k: f32| (dt * k).min(1.0);
    let seed = b.id as f32 * 1.3;
    let target = w.get(b.target).filter(|t| t.alive());
    let engaged = target.is_some() && b.firing + 3 >= w.tick;
    // Which gun it is that will speak next, and when.
    let gun = target.and_then(|t| (0..d.arms.len().min(2)).find(|i| if t.flies() { d.arms[*i].air } else { d.arms[*i].ground } && d.arms[*i].dug.is_none_or(|g| g == b.dug())));
    let every = gun.map_or(0.8, |i| d.arms[i].every);
    l.kick = (l.kick - dt / (every * 0.8).min(0.2 + weight(b.kind) * 0.3)).max(0.0);
    let lead = (every * 0.4).min(0.16 + weight(b.kind) * 0.14);
    let left = gun.map_or(9.0, |i| (b.cool[i] as f32 - part).max(0.0) / TICKS as f32);
    let ready = if engaged && left < lead { 1.0 - left / lead } else { 0.0 };
    l.wind += (ready - l.wind) * soon(if ready > l.wind { 30.0 } else { 7.0 });
    // Those at work strike again and again.
    if working(b) && l.moving < 0.25 {
        let t = (clock * 1.5 + seed) % 1.0;
        (l.wind, l.kick) = if t < 0.4 { (t / 0.4, 0.0) } else { (0.0, 1.0 - (t - 0.4) / 0.6) };
    }
    l.flash = (l.flash - dt * 6.5).max(0.0);
    l.flinch = (l.flinch - dt * 5.0).max(0.0);
    l.cast = (l.cast - dt * 1.7).max(0.0);
    l.spring = (l.spring - dt * 1.5).max(0.0);
    l.heed = (l.heed - dt * 3.2).max(0.0);
    if l.cheers {
        l.wind = (clock * 5.5 + b.id as f32 * 1.9).sin().max(0.0);
    }
    // Now and then somebody who stands about does something, and never all of them at once.
    let bored = !engaged && !l.cheers && l.moving < 0.1 && !b.dug() && d.size == 0 && !working(b) && l.wind < 0.05;
    let turn_of = clock / IDLE_EVERY + (b.id as f32 * 0.618).fract();
    let lot = ((turn_of.floor() * 12.99 + seed * 7.7).sin() * 437.6).fract().abs();
    let into = turn_of.fract() * IDLE_EVERY / IDLE_LASTS;
    l.idle = (bored && into < 1.0 && lot < 0.7).then_some((if lot < 0.18 { Idle::Stretch } else if lot < 0.36 { Idle::Shake } else if lot < 0.52 { Idle::Crouch } else { Idle::Lean }, into));
    let step = at - l.at;
    let gone = step.length();
    let quick = if dt > 0.0 { gone / dt } else { 0.0 };
    l.at = at;
    let was = l.turn;
    // (How quick it turns goes with its size: a titan takes its time, a wasp does not.)
    if !b.solid() {
        l.turn += turn(l.turn, yaw(b.face)) * soon(14.0 / (0.6 + b.radius()));
    }
    let turned = turn(was, l.turn);
    let rate = turned / dt.max(1e-3);
    // Feet go with the ground, also when it turns on the spot.
    let long = if b.walks() || l.up > 0.02 { struts(d.size).iter().find_map(|p| if let Motion::Leg(l, _) = p.motion { Some(l.stride()) } else { None }) } else { stride(b.kind) };
    l.gait = (l.gait + (gone + turned.abs() * b.radius() * 0.7) / long.unwrap_or(WHEEL).max(quick / 5.0)).rem_euclid(1000.0);
    let moving = (quick / 0.9).max(rate.abs() * 0.28).min(1.0);
    l.moving += (moving - l.moving) * soon(11.0);
    let way = if quick > 0.15 { Quat::from_rotation_y(-l.turn) * Vec3::new(step.x, 0.0, step.y).normalize_or(Vec3::NEG_Z) } else { l.way * 0.8 };
    l.way = l.way.lerp(way, soon(12.0));
    l.speed += (quick / d.speed.max(1.0) - l.speed) * soon(5.0);
    l.bend += (rate.clamp(-5.0, 5.0) - l.bend) * soon(6.0);
    // Eyes and guns: on the target, or here and there.
    let glance = || {
        let t = clock * 0.35 + seed;
        let look = |n: f32| ((n * 12.99 + seed).sin() * 437.6).fract();
        look(t.floor()) * 0.9
    };
    let aim = target.map_or_else(|| l.turn + if b.dug() || !d.armed() && !b.kind.is_unit() || l.moving > 0.4 { 0.0 } else { glance() }, |t| yaw(t.at - b.at));
    l.turret += turn(l.turret, aim) * soon(if target.is_some() { 14.0 } else { 3.0 });
    let high = |f: bool| if f { FLIGHT } else { 0.0 };
    let up = target.map_or(0.0, |t| (high(t.flies()) - high(b.flies())).atan2(t.at.distance(b.at).max(0.5)).clamp(-0.9, 0.9)) + if b.kind == Kind::Howitzer { l.down * 0.5 } else { 0.0 };
    l.pitch += (up - l.pitch) * soon(10.0);
    let bank = (rate * 0.12).clamp(-0.5, 0.5);
    let ahead = -(quick / d.speed.max(1.0)).min(1.6);
    l.lean = l.lean.lerp(Vec2::new(if b.flies() { bank } else { bank * 0.3 }, ahead * if b.flies() { 0.16 } else { 0.07 }), soon(8.0));
    let down = matches!(b.stance, Stance::Digging(_) | Stance::Dug) as u8 as f32;
    l.down += (down - l.down) * soon(5.0);
    l.up += (b.walks() as u8 as f32 - l.up) * soon(4.0);
    let tuck = if d.size > 0 { 1.0 - l.up } else if b.dash > 0 { 0.6 } else { l.down * 0.8 };
    l.tuck += (tuck - l.tuck) * soon(16.0);
    // What turns on it turns quicker when there is something to do.
    let busy = !b.queue.is_empty() || l.cast > 0.0;
    let haste = if engaged { 2.6 } else if busy { 2.2 } else { 0.7 + l.speed.min(1.3) * 0.7 };
    l.haste += (haste - l.haste) * soon(2.5);
    l.whirl = (l.whirl + dt * l.haste) % 10_000.0;
}

/// A worker with its hands in something.
fn working(b: &Body) -> bool {
    b.kind.is_worker()
        && match b.orders.front() {
            Some(Order::Gather(_)) => b.work > 0 && b.load == 0,
            Some(Order::Build(..) | Order::Help(_)) => true,
            _ => false,
        }
}

/// What the body does above its feet.
fn sway(l: &Life, b: &Body, clock: f32) -> Transform {
    let d = b.kind.def();
    let seed = b.id as f32 * 1.3;
    let mut t = Transform::from_translation(Vec3::Y * RAISED * l.up);
    if d.size > 0 {
        t.translation.y += (l.gait * TAU * 2.0).sin() * 0.05 * l.moving * l.up;
        t.rotation = Quat::from_rotation_z((l.gait * TAU).sin() * 0.02 * l.moving * l.up);
        return t;
    }
    let size = b.radius();
    let (back, blow) = l.blow();
    let close = d.armed() && d.reach() < 1.0;
    let cast = (l.cast * TAU * 0.5).sin();
    let mut pitch = l.lean.y + l.flinch * 0.16 / (0.6 + size) + cast * 0.16;
    if stride(b.kind).is_some() {
        // Down on each step and up between them, from one side to the other.
        t.translation.y += ((l.gait * TAU * 2.0).sin() * 0.09 - 0.05) * size * l.moving;
        t.translation.x += (l.gait * TAU).sin() * 0.07 * size * l.moving;
        // And while it stands, it breathes.
        t.translation.y += (clock * 1.9 + seed).sin() * 0.025 * size * (1.0 - l.moving);
    }
    if close {
        // With all its weight into the blow.
        t.translation.z += size * (back * 0.22 - blow * 0.6);
        pitch += back * 0.16 - blow * 0.2;
    } else {
        let k = l.recoil() * (0.25 + weight(b.kind) * 0.35);
        t.translation.z += k * 0.22 * size;
        pitch += k * 0.12;
    }
    t.translation.y += cast * 0.2 * size;
    let mut roll = 0.0;
    if let Some((what, k)) = l.idle {
        // (In and out of it softly.)
        let ease = (k * TAU * 0.5).sin().powi(2);
        match what {
            Idle::Stretch => {
                t.translation.y += ease * 0.16 * size;
                pitch += ease * 0.2;
            }
            Idle::Shake => roll = (k * TAU * 5.0).sin() * ease * 0.13,
            Idle::Crouch => {
                t.translation.y -= ease * 0.2 * size;
                pitch -= ease * 0.14;
            }
            Idle::Lean => {
                t.translation.x += (k * TAU).sin() * ease * 0.16 * size;
                roll = (k * TAU).sin() * ease * -0.12;
            }
        }
    }
    // Chosen: up, and at attention.
    let heed = (l.heed * TAU * 0.5).sin();
    t.translation.y += heed * 0.13 * size;
    pitch += heed * 0.07;
    t.translation.y -= l.down * 0.1 * size;
    t.rotation = Quat::from_rotation_z(roll + l.lean.x + (l.gait * TAU).sin() * 0.04 * l.moving) * Quat::from_rotation_x(pitch);
    t
}

/// Seconds from one chance to do something out of boredom to the next, and what it takes.
const IDLE_EVERY: f32 = 5.0;
const IDLE_LASTS: f32 = 1.5;

/// How high a building stands on its legs.
const RAISED: f32 = 0.75;
/// Seconds somebody lies there, and how many at once.
const LIES: f32 = 4.5;
const FALLEN_MOST: usize = 45;

/// Those who have fallen: machines and creatures go over and sink into the ground, flyers come
/// down first, and what was light goes back to it.
fn fallen(a: &mut Actors, easel: &mut Easel, sparks: &mut Sparks, stage: &Stage, r: &Round, dt: f32) {
    let many = a.fallen.len().saturating_sub(FALLEN_MOST);
    a.fallen.drain(..many);
    let (mut all, clock) = (std::mem::take(&mut a.fallen), a.clock);
    for f in &mut all {
        f.age += dt;
        let d = f.kind.def();
        let color = r.color(f.owner);
        f.life.tuck += (if d.people == People::Bloom { 0.75 } else { 0.25 } - f.life.tuck) * (dt * 4.0).min(1.0);
        let mut root = Transform::from_translation(f.at).with_rotation(Quat::from_rotation_y(f.life.turn));
        let mut pose = Pose { life: &f.life, root, sway: Transform::IDENTITY, clock: 0.0, moving: 0.0, color, paint: None, dim: 0.5, shadow: true };
        if d.people == People::Lattice {
            // It comes apart into light, and rises.
            let k = (f.age / LIGHT_LASTS).min(1.0);
            pose.root.translation.y += k * k * 0.9;
            pose.root.scale = v(1.0 - k * 0.6, 1.0 + k * 0.7, 1.0 - k * 0.6);
            (pose.paint, pose.shadow) = (Some(Paint::Haze(RAY * 0.75 * (1.0 - k))), false);
            put(easel, f.kind, &pose, 0.0);
            continue;
        }
        if d.size > 0 {
            // Down into its own dust.
            let k = f.age / 1.4;
            root.translation.y -= k * k * (tall(f.kind) + 0.6);
            root.translation += v((clock * 47.0).sin(), 0.0, (clock * 39.0).cos()) * 0.05;
            root.rotation *= Quat::from_scaled_axis(f.over * k * 0.2);
            pose.root = root;
            put(easel, f.kind, &pose, 0.0);
            if sparks.rng.chance(dt * 26.0) {
                let half = d.size as f32 * 0.5;
                let off = v(sparks.rng.range(-half, half), 0.1, sparks.rng.range(-half, half));
                sparks.puff(f.at + off, if d.people == People::Bloom { BLOOD * 0.3 } else { DUST }, 1, 0.6);
            }
            continue;
        }
        let floor = stage.height(Vec2::new(f.at.x, f.at.z));
        let lying = floor + d.radius * 0.35;
        let mut over = (f.age * 3.4).min(1.0);
        if !f.down {
            f.vel.y -= 11.0 * dt;
            f.at += f.vel * dt;
            over = f.age * 1.3;
            if sparks.rng.chance(dt * 40.0) {
                if d.people == People::Bloom {
                    sparks.add(Spark { at: f.at, color: BLOOD * 0.6, size: 0.12, life: 0.6, fall: 6.0, smoke: true, ..default() });
                } else {
                    smoke(sparks, f.at, 0.26);
                    sparks.add(Spark { at: f.at, color: FIRE * 1.4, size: 0.2, grow: -0.5, life: 0.3, ..default() });
                }
            }
            if f.at.y <= lying {
                (f.at.y, f.down, f.over) = (lying, true, f.over * over);
                f.age = 0.3;
                sparks.puff(f.at, DUST, 5, 0.6);
                if d.people != People::Bloom {
                    sparks.blast(f.at, FIRE, 0.25 + weight(f.kind) * 0.3);
                } else {
                    sparks.burst(f.at, ACID, 12, 3.0);
                }
                over = 1.0;
            }
        } else if !d.flies() {
            // (Quick at the end, like everything that tips over, and once back up a little.)
            over = if over < 1.0 { over * over } else { 1.0 - ((f.age - 0.294) * 9.0).sin().max(0.0) * (0.55 - f.age).max(0.0) * 0.5 };
            f.at += f.vel * dt;
            f.vel *= 1.0 - (dt * 4.0).min(1.0);
            f.at.y = floor + d.radius * 0.35 * over;
        } else {
            over = 1.0;
        }
        let sunk = ((f.age - LIES + 1.2) / 1.2).max(0.0);
        root.translation = f.at - Vec3::Y * sunk * d.radius * 2.2;
        root.rotation = Quat::from_scaled_axis(f.over * over) * root.rotation;
        pose = Pose { life: &f.life, root, dim: (0.62 - f.age * 0.1).max(0.3), ..pose };
        put(easel, f.kind, &pose, 0.0);
        if d.people != People::Bloom && f.age < 2.6 && sparks.rng.chance(dt * 5.0) {
            smoke(sparks, f.at + Vec3::Y * 0.3, 0.2);
        }
    }
    all.retain(|f| f.age < if f.kind.def().size > 0 { 1.4 } else if f.kind.def().people == People::Lattice { LIGHT_LASTS } else { LIES });
    a.fallen = all;
}
const LIGHT_LASTS: f32 = 0.7;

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
        People::Toll => {
            // It comes up out of the ground, as if it had only been buried.
            root.translation.y -= (1.0 - k) * (high + 0.3);
            root.translation += v((p.clock * 31.0).sin(), 0.0, (p.clock * 37.0).cos()) * 0.02;
            easel.put("mound", Transform::from_translation(at - Vec3::Y * 0.05).with_scale(v(half * 1.25, 0.5 * (1.0 - k * 0.6), half * 1.25)), Paint::Own);
            easel.lamp(at + Vec3::Y * 0.8, EMBERS, 34.0, 4.0 + half);
            if sparks.rng.chance(dt * 16.0) {
                let t = sparks.rng.range(0.0, TAU);
                let edge = at + v(t.cos(), 0.05, t.sin()) * half;
                sparks.puff(edge, DUST * 0.7, 1, 0.4);
                sparks.add(Spark { at: edge, vel: Vec3::Y * 1.6, color: EMBERS * 1.4, size: 0.06, life: 0.9, fall: -0.3, ..default() });
            }
        }
        People::Gale => {
            // Let down on ropes under a balloon, swinging less the lower it hangs.
            let left = (1.0 - k) * (1.0 - k * 0.35);
            let swing = v((p.clock * 1.1 + b.id as f32).sin(), 0.0, (p.clock * 0.8).cos()) * left * 0.5;
            root.translation += Vec3::Y * left * 5.0 + swing;
            root.rotation *= Quat::from_rotation_z((p.clock * 1.1 + b.id as f32).cos() * left * 0.08);
            let bag = root.translation + Vec3::Y * (high + 1.6 + half * 0.5);
            let fade = (k * 12.0).min(1.0) * ((1.0 - k) * 14.0).min(1.0);
            let size = (half * 0.75 + 0.3) * fade;
            easel.put("ball", Transform::from_translation(bag).with_scale(v(size, size * 1.15, size)), Paint::Tint(v(0.72, 0.66, 0.5)));
            easel.put("ball", Transform::from_translation(bag).with_scale(v(size * 1.02, size * 0.3, size * 1.02)), Paint::Tint(livery(p.color)));
            for (x, z) in [(-half, -half), (half, -half), (-half, half), (half, half)] {
                let corner = root.translation + root.rotation * v(x * 0.8, high * 0.6, z * 0.8);
                sparks.line(bag - Vec3::Y * size * 0.8, corner, v(0.32, 0.25, 0.15), 0.035);
                sparks.line(corner - Vec3::Y * high * 0.5, at + v(x * 1.15, 0.05, z * 1.15), v(0.32, 0.25, 0.15), 0.03);
            }
            easel.put("ball", Transform::from_translation(at + Vec3::Y * 0.03).with_scale(v(half * (0.5 + k * 0.5), 0.02, half * (0.5 + k * 0.5))), Paint::Haze(Vec3::ZERO));
            easel.lamp(bag - Vec3::Y * size, FIRE, 46.0 * fade, 6.0);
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
                let c = match d.people { People::Bloom => SAP_DUST, People::Toll => EMBERS, _ => v(0.6, 0.85, 1.4) };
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
    if b.burn > 0.0 && sparks.rng.chance(dt * 16.0) {
        let off = sparks.way() * d.radius * 0.6;
        sparks.add(Spark { at: at + off + Vec3::Y * chest(b.kind), vel: Vec3::Y * 1.5, color: if d.people == People::Toll { FIRE } else { EMBERS } * 1.5, size: 0.14, grow: -0.6, life: 0.4, fall: -1.0, ..default() });
    }
    // Stung by somebody's dome: gold sparks jump up at whoever wades in it.
    let stung = !b.flies() && b.kind.is_unit() && w.zones.iter().any(|z| z.what == What::Dome && z.at.distance(b.at) < z.reach && w.hostile(z.owner, b.owner));
    if stung && sparks.rng.chance(dt * 9.0) {
        let gold = v(1.3, 1.0, 0.45);
        let off = sparks.way() * d.radius;
        let foot = at + v(off.x, 0.05, off.z);
        let knee = foot + v(-off.x * 0.5, 0.35, off.z * 0.4);
        let top = at + Vec3::Y * chest(b.kind);
        a.beam(foot, knee, gold * 1.6, 0.025, 0.1, true);
        a.beam(knee, top, gold * 1.6, 0.025, 0.1, true);
        sparks.burst(top, gold * 1.4, 2, 1.6);
    }
    if b.chill > 0 && b.slow == 0 && !stung && !b.solid() {
        // Threads and ropes around the legs.
        let r = d.radius * 1.05;
        for i in 0..5 {
            let t = i as f32 / 5.0 * TAU + b.id as f32;
            let (p, q) = (v(t.cos() * r, 0.12, t.sin() * r), v((t + 1.9).cos() * r, 0.34, (t + 1.9).sin() * r));
            sparks.line(at + p, at + q, v(0.75, 0.75, 0.7), 0.025);
        }
    }
    if b.bound.1 > w.tick && b.bound.0 > b.id && let Some(o) = w.get(b.bound.0).filter(|o| o.alive()) {
        // A chain from one to the other.
        let to = v(o.at.x, at.y + if o.flies() == b.flies() { 0.0 } else if o.flies() { FLIGHT } else { -FLIGHT }, o.at.y);
        const LINKS: usize = 14;
        let hang = |k: f32| at.lerp(to, k) + Vec3::Y * (0.6 - (k * TAU * 0.5).sin() * 0.35 + (a.clock * 3.0 + k * 9.0).sin() * 0.05);
        for i in (0..LINKS).step_by(2) {
            sparks.line(hang(i as f32 / LINKS as f32), hang((i as f32 + 1.3) / LINKS as f32), EMBERS * 0.9, 0.06);
        }
    }
    // Wind in the sails: streaks once there is enough for a hard blow.
    if d.wind > 0.0 && b.wind > 0.6 && sparks.rng.chance(dt * 22.0 * b.wind) {
        let side = sparks.rng.range(-1.0, 1.0) * d.radius * 1.2;
        let p = at + p.root.rotation * v(side, sparks.rng.range(0.2, 0.9), d.radius);
        sparks.line(p, p - ahead * 0.7, WIND * 0.6 * b.wind, 0.025);
        sparks.add(Spark { at: p, vel: -ahead * 1.5, color: WIND * 0.8, size: 0.05, life: 0.35, ..default() });
    }
    // Lights, flags and pipes reach as far as their ring.
    if let Some((boon, reach)) = d.aura.filter(|_| b.done() && w.works(b)) {
        let c = match boon { Boon::Mend(_) => v(1.0, 0.62, 0.25), Boon::Haste(_) => WIND, Boon::Guard(_) => v(0.9, 0.85, 1.2), Boon::Mire => ACID };
        let floor = at - Vec3::Y * if d.flies() { FLIGHT } else { 0.0 } + Vec3::Y * 0.07;
        circle(sparks, floor, reach, c * if d.size > 0 { 0.1 } else { 0.16 }, 0.045, a.clock * 0.15);
        if sparks.rng.chance(dt * 7.0) {
            let t = sparks.rng.range(0.0, TAU);
            let far = reach * sparks.rng.range(0.1, 1.0);
            let rise = if boon == Boon::Mire { 0.35 } else { 0.9 };
            sparks.add(Spark { at: floor + v(t.cos(), 0.0, t.sin()) * far, vel: Vec3::Y * rise, color: c * 0.9, size: 0.055, life: 1.2, fall: -0.2, ..default() });
        }
    }
    if b.kind == Kind::Kettle && sparks.rng.chance(dt * 5.0) {
        sparks.add(Spark { at: at + Vec3::Y * tall(b.kind) * 0.95, vel: v(0.15, 1.2, 0.0), color: Vec3::splat(0.3), size: 0.12, grow: 2.0, life: 0.9, fall: -0.3, smoke: true, ..default() });
    }
    if matches!(b.kind, Kind::Hound | Kind::Pyre | Kind::Censer | Kind::Watchfire) && sparks.rng.chance(dt * 14.0) {
        let off = sparks.way() * d.radius * 0.4;
        let high = if b.kind == Kind::Hound { 0.55 } else { tall(b.kind) * 0.8 };
        sparks.add(Spark { at: at + off + Vec3::Y * high, vel: Vec3::Y * 1.1 - ahead * p.moving, color: FIRE * 1.5, size: 0.13, grow: -0.5, life: 0.45, fall: -0.8, ..default() });
    }
    if matches!(b.kind, Kind::Hound | Kind::Lampbearer | Kind::Pyre | Kind::Moth) {
        easel.lamp(at + Vec3::Y * 0.9, FIRE, if b.kind == Kind::Lampbearer { 60.0 } else { 26.0 }, if b.kind == Kind::Lampbearer { 6.5 } else { 3.5 });
    }
    if b.kind == Kind::Thunderhead && sparks.rng.chance(dt * 3.5) {
        let off = |s: &mut Sparks| v(s.rng.range(-0.7, 0.7), -0.35, s.rng.range(-0.8, 0.8));
        let (p, q) = (at + off(sparks), at + off(sparks));
        sparks.bolt(p, q, STORMLIGHT * 1.4, 0.03);
        a.glow(p, STORMLIGHT, 40.0, 0.1);
    }
    if b.slow > 0 && sparks.rng.chance(dt * 6.0) {
        sparks.add(Spark { at: at + Vec3::Y * 0.2, vel: Vec3::Y * 0.5, color: ACID * 0.6, size: 0.1, life: 0.6, ..default() });
    }
    // Dust under those who run.
    if p.moving > 0.8 && !d.flies() && d.radius > 0.4 && sparks.rng.chance(dt * 3.0 * d.radius) {
        sparks.add(Spark { at: at + Vec3::Y * 0.08, vel: v(0.0, 0.35, 0.0) - ahead * 0.5, color: DUST * 0.6, size: 0.14 + d.radius * 0.12, grow: 1.6, life: 0.7, fall: -0.1, drag: 1.5, smoke: true, ..default() });
    }
    // Jets of what flies on them.
    if matches!(b.kind, Kind::Lance) && sparks.rng.chance(dt * 40.0 * p.life.speed) {
        for x in [-0.3, 0.3] {
            sparks.add(Spark { at: at + p.root.rotation * v(x, 0.0, 1.0), vel: -ahead * 3.0, color: VOLT * 1.4, size: 0.12, grow: -0.7, life: 0.16, ..default() });
        }
    }
    // Lamps of buildings, so that a base is a place at night.
    if d.size > 0 && b.owner != NOBODY {
        let (c, power) = match d.people {
            People::Anvil => (v(1.0, 0.6, 0.25), 34.0),
            People::Bloom => (v(0.95, 0.4, 0.75), 24.0),
            People::Toll => (v(1.0, 0.34, 0.14), 36.0),
            People::Gale => (v(1.0, 0.78, 0.4), 30.0),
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

/// Embers of the Toll, its echoes, the wind of the Gale and its lightning.
const EMBERS: Vec3 = v(1.5, 0.36, 0.1);
const GHOST: Vec3 = v(0.75, 0.9, 0.8);
const WIND: Vec3 = v(0.55, 1.15, 0.9);
const STORMLIGHT: Vec3 = v(0.75, 0.9, 1.7);
const SAP_DUST: Vec3 = v(0.5, 0.9, 0.5);

/// How a weapon looks when it is used.
enum Look {
    Tracer(Vec3),
    Rail(Vec3),
    Flame,
    /// A long flash and a cloud of smoke.
    Musket,
    Volt(Vec3),
    Claw(Vec3),
    Sweep(Vec3),
    Thorns,
    Shell(Vec3),
    Bolt(Vec3),
    Spit(Vec3),
    Rocket,
    /// A spear or a bolt; a harpoon has its rope behind it.
    Dart,
    /// Stones on a rope, turning.
    Bolas,
}

fn style(k: Kind, arm: usize) -> Look {
    let a = &k.def().arms[arm];
    match k {
        Kind::Bulwark => Look::Flame,
        Kind::Wasp => Look::Volt(VOLT),
        Kind::Pendulum => Look::Volt(v(1.3, 1.0, 0.4)),
        Kind::Thunderhead => Look::Volt(STORMLIGHT),
        Kind::Linesman => Look::Musket,
        Kind::Kettle => Look::Shell(v(0.75, 0.72, 0.66)),
        Kind::Puffer => Look::Shell(ACID * 0.8),
        Kind::Catafalque => Look::Shell(FIRE),
        Kind::Censer | Kind::Pyre => Look::Shell(EMBERS),
        Kind::Moth | Kind::Watchfire => Look::Spit(EMBERS),
        Kind::Spinner => Look::Spit(v(0.95, 0.95, 0.85)),
        Kind::Gallows => Look::Bolt(EMBERS),
        Kind::King | Kind::Hound => Look::Claw(EMBERS * 1.3),
        Kind::Revenant | Kind::Echo => Look::Claw(GHOST * 1.3),
        Kind::Tusker | Kind::Millstone => Look::Claw(WIND),
        Kind::Skiff | Kind::Whaler | Kind::Stormcrow | Kind::Boltmast => Look::Dart,
        Kind::Bola => Look::Bolas,
        Kind::Cracker => Look::Rocket,
        Kind::Wrecker => Look::Claw(v(1.0, 0.8, 0.5)),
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

/// The color of a player, dark enough for a trail.
fn trail(c: Vec3) -> Vec3 {
    c * 0.85
}

#[allow(clippy::too_many_arguments)]
fn happen(a: &mut Actors, sparks: &mut Sparks, shakes: &mut Shakes, stage: &Stage, desk: &Desk, w: &Battle, team: Option<u8>, e: &Event, shaken: f32, colors: &dyn Fn(u8) -> Vec3) {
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
            if let (Some(b), Some(t)) = (w.get(*id), team)
                && b.owner != NOBODY && !b.kind.def().hidden && !b.buried() && !w.sees(t, b)
                && w.get(*target).is_some_and(|b| w.team(b.owner) == t)
            {
                a.glimpses.insert(*id, (Known { kind: *kind, owner: b.owner, at: *from, turn: yaw(*to - *from) }, GLIMPSED));
            }
            let heavy = weight(*kind);
            let side = trail(w.get(*id).map_or(Vec3::splat(0.5), |b| colors(b.owner)));
            a.heat = (a.heat + 0.012 * heavy).min(1.0);
            let from_high = kind.def().flies();
            let face = yaw(*to - *from);
            if let Some(l) = a.lives.get_mut(id) {
                (l.kick, l.wind) = (1.0, 0.0);
                l.hand = if l.hand > 0.0 { -1.0 } else { 1.0 };
                l.turret = face;
            }
            let way = Vec3::new(to.x - from.x, 0.0, to.y - from.y).normalize_or(Vec3::Z);
            let goal = w.get(*target).map_or(0.4, |t| chest(t.kind));
            let gun = up(*from, from_high) + way * (kind.def().radius * 1.25) + Vec3::Y * if from_high { 0.0 } else { chest(*kind) };
            let aim = up(*to, *high) + Vec3::Y * if *high { 0.0 } else { goal } + sparks.way() * 0.12;
            match style(*kind, *arm as usize) {
                Look::Tracer(c) => {
                    a.bullet(gun, aim, c, side, 0.035 + heavy * 0.022);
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
                    a.beam(gun, aim, side, 0.03, 0.34, false);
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
                Look::Volt(c) => {
                    a.beam(gun, aim, c * 1.7, 0.05, 0.16, true);
                    a.glow(aim, c, 60.0, 0.14);
                    sparks.burst(aim, c * 1.8, 6, 3.0);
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
                    let big = (heavy * 1.15).clamp(0.35, 1.0);
                    if from_high {
                        // (Dropped, not shot.)
                        sparks.flash(gun, c, 0.25, 0.08);
                        return;
                    }
                    let gun = gun + (Vec3::Y * 0.7 + way * 0.9) * big;
                    sparks.flash(gun, c * 2.0, 0.85 * big, 0.09);
                    sparks.spray(gun, way + Vec3::Y * 0.4, c * 1.6, 12, 7.0, 0.3);
                    sparks.puff(gun, Vec3::splat(0.14), 5, 0.5);
                    sparks.hoop(up(*from, false) + Vec3::Y * 0.1, Vec3::Y, DUST * 2.5, 2.2, 0.3);
                    a.glow(gun, c, 220.0 * big, 0.12);
                    jolt(a, *from, 0.1 * big);
                }
                Look::Musket => {
                    a.bullet(gun, aim, v(1.6, 1.1, 0.6), side, 0.045);
                    sparks.flash(gun, FIRE * 1.8, 0.4, 0.08);
                    sparks.puff(gun + way * 0.2, Vec3::splat(0.16), 4, 0.32);
                    sparks.spray(gun, way, FIRE * 1.6, 6, 6.0, 0.3);
                    sparks.spray(aim, -way + Vec3::Y * 0.5, FIRE * 1.5, 7, 4.5, 0.5);
                    a.glow(gun, FIRE, 70.0, 0.1);
                }
                Look::Dart | Look::Bolas => {
                    sparks.spray(gun, way, WIND * 0.5, 2, 3.0, 0.3);
                    if heavy > 0.75 {
                        sparks.puff(gun, Vec3::splat(0.14), 3, 0.3);
                    }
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
                    let big = (weight(*kind) * 1.15).clamp(0.35, 1.0);
                    sparks.blast(here, c, 0.8 * big);
                    if matches!(kind, Kind::Kettle | Kind::Puffer) {
                        // Steam and spores hang in the air.
                        for _ in 0..9 {
                            let off = sparks.way() * v(splash, 0.3, splash) * 0.7;
                            sparks.add(Spark { at: here + off, vel: v(0.2, 0.7, 0.0), color: c * 0.35, size: 0.35, grow: 1.6, life: 1.3, fall: -0.2, drag: 0.5, smoke: true, ..default() });
                        }
                        jolt(a, *at, 0.05);
                        return;
                    }
                    for _ in 0..9 {
                        let vel = v(sparks.rng.range(-2.5, 2.5), sparks.rng.range(3.0, 6.5), sparks.rng.range(-2.5, 2.5));
                        sparks.add(Spark { at: here, vel, color: DUST * 0.5, size: 0.13, life: 0.9, fall: 11.0, smoke: true, ..default() });
                    }
                    a.glow(here, c, 260.0 * big, 0.25);
                    a.stains.push((stage.at(*at) + Vec3::Y * 0.05, splash * 0.8, 14.0, 14.0));
                    jolt(a, *at, 0.24 * big);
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
                Look::Dart | Look::Bolas => {
                    sparks.burst(here, v(0.7, 0.55, 0.35), 5, 3.0);
                    if weight(*kind) > 0.7 {
                        sparks.puff(here, DUST, 3, 0.35);
                        jolt(a, *at, 0.05);
                    }
                }
                _ if *kind == Kind::Popper => pop(a, sparks, stage, *at),
                _ => sparks.burst(here, FIRE, 5, 3.0),
            }
        }
        Event::Struck(id) => {
            if let Some(b) = w.get(*id) {
                if let Some(l) = a.lives.get_mut(id) {
                    (l.flash, l.flinch) = (1.0, 1.0);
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
                // (Who will get up again is only embers until then.)
                let rests = kind.def().rises > 0.0 && w.bodies.iter().any(|b| b.kind == Kind::Cinder && b.alive() && b.at.distance_squared(*at) < 0.05);
                if rests {
                    let p = stage.at(*at) + Vec3::Y * 0.4;
                    sparks.burst(p, EMBERS * 1.4, 16, 2.6);
                    sparks.puff(p, Vec3::splat(0.06), 3, 0.3);
                    a.glow(p, EMBERS, 60.0, 0.3);
                    return;
                }
                fall(a, sparks, stage, *kind, *at, *face, *owner);
                jolt(a, *at, weight(*kind).powi(2) * 0.3);
            }
            a.heat = (a.heat + 0.03).min(1.0);
        }
        Event::Born { kind, at, owner, .. } if shows(*at) && *owner != NOBODY && w.tick > 20 => {
            // The house it comes from gives a jump.
            if let Some(h) = w.bodies.iter().filter(|b| b.solid() && b.owner == *owner && b.alive() && !b.kind.is_land() && b.at.distance(*at) < b.size() as f32 + 1.0).min_by(|p, q| p.at.distance_squared(*at).total_cmp(&q.at.distance_squared(*at)))
                && let Some(l) = a.lives.get_mut(&h.id)
            {
                l.spring = 0.7;
            }
            match kind.def().people {
            People::Lattice => {
                let p = up(*at, kind.def().flies());
                sparks.hoop(p + Vec3::Y * 0.2, Vec3::Y, RAY * 1.6, kind.def().radius * 2.6, 0.4);
                a.beam(p, p + Vec3::Y * 6.0, RAY * 1.3, 0.1 + kind.def().radius * 0.16, 0.3, false);
                a.glow(p + Vec3::Y, RAY, 90.0, 0.3);
            }
            People::Bloom => sparks.burst(up(*at, kind.def().flies()) + Vec3::Y * 0.3, v(1.0, 0.45, 0.7), 12, 3.4),
            People::Toll => {
                let p = up(*at, kind.def().flies()) + Vec3::Y * 0.3;
                sparks.burst(p, EMBERS * 1.3, 10, 2.4);
                a.glow(p, EMBERS, 50.0, 0.3);
            }
            People::Gale => {
                let p = up(*at, kind.def().flies());
                sparks.hoop(p + Vec3::Y * 0.2, Vec3::Y, WIND, kind.def().radius * 2.8, 0.35);
                sparks.puff(p, DUST, 3, 0.3);
            }
            _ => sparks.puff(up(*at, false), DUST, 3, 0.35),
            }
        }
        Event::Leapt { from, to, high, kind } if shows(*to) => {
            let (Look::Volt(c) | Look::Bolt(c)) = style(*kind, 0) else { return };
            // (Where the last one stood is as high as this one, near enough.)
            let lift = Vec3::Y * if *high { 0.0 } else { 0.5 };
            a.beam(up(*from, *high) + lift, up(*to, *high) + lift, c * 1.4, 0.04, 0.18, true);
            sparks.burst(up(*to, *high) + lift, c * 1.6, 4, 2.6);
            a.glow(up(*to, *high) + lift, c, 34.0, 0.12);
        }
        Event::Burst { kind, at, .. } if shows(*at) => {
            if kind.def().people == People::Bloom {
                pop(a, sparks, stage, *at);
            } else {
                let p = stage.at(*at) + Vec3::Y * 0.3;
                sparks.blast(p, EMBERS, 0.5);
                sparks.hoop(p, Vec3::Y, EMBERS * 1.4, 1.9, 0.3);
                a.glow(p, FIRE, 130.0, 0.25);
                a.stains.push((stage.at(*at) + Vec3::Y * 0.05, 1.0, 9.0, 9.0));
            }
            jolt(a, *at, 0.1);
        }
        Event::Rose { id, at } if shows(*at) => {
            let p = up(*at, false);
            sparks.burst(p + Vec3::Y * 0.4, EMBERS * 1.5, 18, 3.4);
            sparks.hoop(p + Vec3::Y * 0.1, Vec3::Y, EMBERS, 1.5, 0.4);
            a.glow(p + Vec3::Y * 0.7, EMBERS, 90.0, 0.4);
            if let Some(l) = a.lives.get_mut(id) {
                l.cast = 1.0;
            }
        }
        Event::Founded { at, kind, .. } if shows(*at) => sparks.puff(up(*at, false), DUST, 6, kind.def().size as f32 * 0.25),
        Event::Built { at, kind, .. } if shows(*at) => {
            if let Some(l) = w.bodies.iter().find(|b| b.kind == *kind && b.at.distance_squared(*at) < 0.3).and_then(|b| a.lives.get_mut(&b.id)) {
                l.spring = 1.0;
            }
            let half = kind.def().size as f32 * 0.6;
            let here = up(*at, false) + Vec3::Y * 0.15;
            let (c, dust) = match kind.def().people {
                People::Bloom => (ACID, BLOOD * 0.3),
                People::Lattice => (RAY * 1.5, RAY * 0.1),
                People::Toll => (EMBERS * 1.3, DUST * 0.6),
                People::Gale => (WIND * 1.2, DUST),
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
            // Whoever did it shows that.
            if let Some(l) = a.lives.values_mut().filter(|l| l.at.distance_squared(*from) < 1.0).min_by(|x, y| x.at.distance_squared(*from).total_cmp(&y.at.distance_squared(*from))) {
                l.cast = 1.0;
            }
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
                Skill::Hook => {
                    a.beam(f + Vec3::Y, t, v(0.6, 0.5, 0.45), 0.09, 0.4, false);
                    a.beam(f + Vec3::Y, t, EMBERS, 0.03, 0.4, false);
                    sparks.burst(t, EMBERS * 1.4, 12, 3.5);
                    sparks.puff(t, DUST, 6, 0.6);
                    jolt(a, *to, 0.12);
                }
                Skill::Gust => {
                    for (k, long) in [(2.0, 0.22), (5.0, 0.36), (8.0, 0.5)] {
                        sparks.hoop(f, Vec3::Y, WIND * 1.2, k, long);
                    }
                    for i in 0..36 {
                        let t = i as f32 / 36.0 * TAU;
                        sparks.add(Spark { at: f, vel: v(t.cos(), 0.15, t.sin()) * 11.0, color: WIND, size: 0.09, life: 0.45, drag: 1.0, ..default() });
                    }
                    sparks.puff(f, DUST, 8, 0.7);
                    jolt(a, *from, 0.18);
                }
                Skill::Trade => {
                    for p in [f, t] {
                        sparks.hoop(p, Vec3::Y, RAY * 1.6, 1.8, 0.35);
                        sparks.flash(p, v(1.3, 1.0, 0.5), 0.9, 0.16);
                        sparks.burst(p, RAY * 1.4, 14, 3.0);
                        a.glow(p, RAY, 90.0, 0.25);
                    }
                    a.beam(f, t, RAY * 1.2, 0.06, 0.3, false);
                    a.beam(f + Vec3::Y * 0.4, t + Vec3::Y * 0.4, v(1.3, 1.0, 0.5), 0.04, 0.3, false);
                }
                Skill::Bind => {
                    a.beam(f, t, EMBERS * 1.3, 0.06, 0.35, false);
                    sparks.hoop(t, Vec3::Y, EMBERS * 1.4, 1.6, 0.5);
                    a.glow(t, EMBERS, 70.0, 0.3);
                }
                Skill::Echoes => {
                    sparks.hoop(t, Vec3::Y, GHOST * 1.3, 2.6, 0.7);
                    sparks.hoop(f + Vec3::Y, Vec3::Y, EMBERS, 5.0, 0.8);
                    sparks.burst(t, GHOST, 24, 2.6);
                    a.glow(t, GHOST, 90.0, 0.5);
                }
                Skill::Mist | Skill::Squall => {
                    sparks.hoop(t, Vec3::Y, WIND, 3.4, 0.6);
                    sparks.puff(t, Vec3::splat(0.2), 10, 0.9);
                }
                Skill::Tithe => {
                    a.beam(t, t + Vec3::Y * 9.0, EMBERS, 0.16, 0.6, false);
                    for k in [3.0, 6.0, 9.0] {
                        sparks.hoop(t + Vec3::Y * 2.5, Vec3::Y, EMBERS * 1.1, k, 0.3 + k * 0.1);
                    }
                }
                Skill::Barter => {
                    sparks.burst(t + Vec3::Y * 1.5, v(0.35, 0.7, 1.0) * 1.4, 14, 3.4);
                    sparks.burst(t + Vec3::Y * 1.5, v(0.3, 1.0, 0.4) * 1.4, 14, 3.4);
                }
                Skill::Brood | Skill::Snare => sparks.puff(t, DUST, 8, 0.7),
                Skill::Uproot | Skill::Settle => {
                    sparks.hoop(t - Vec3::Y * 0.4, Vec3::Y, DUST * 2.5, 3.4, 0.5);
                    for _ in 0..10 {
                        let off = sparks.way() * v(2.0, 0.0, 2.0);
                        sparks.puff(t + off - Vec3::Y * 0.4, DUST, 1, 0.6);
                    }
                    jolt(a, *to, 0.12);
                }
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
    // (What bursts, and what was only here for a while, leaves nothing to look at.)
    if !k.is_pod() && !k.is_brief() && !matches!(k, Kind::Popper | Kind::Puffer | Kind::Wreck) {
        let turned = yaw(face);
        let side = sparks.rng.range(-1.0, 1.0);
        let crawls = matches!(d.people, People::Bloom | People::Wild) && !matches!(k, Kind::Barb | Kind::Husk | Kind::Colossus);
        // On its back, or over on its side; what stands on two legs falls the way it is pushed.
        let over = if crawls || d.flies() { Quat::from_rotation_y(turned) * v(side * 0.5, 0.0, if side < 0.0 { -2.5 } else { 2.5 }) } else { Quat::from_rotation_y(turned) * v(1.45, 0.0, side * 0.5) };
        let vel = -v(face.x, 0.0, face.y) * if d.flies() { -2.4 } else { 1.3 / (0.5 + d.radius) };
        let life = Life { turn: turned, turret: turned, gait: sparks.rng.range(0.0, 1.0), ..default() };
        a.fallen.push(Fallen { kind: k, owner, at: ground + Vec3::Y * if d.flies() { FLIGHT } else { 0.0 }, vel, life, over, age: 0.0, down: !d.flies() });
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
        People::Toll => {
            // Bones, and what burned in them; and what has kept them going is let go of at last.
            for i in 0..6 + (heavy * 8.0) as usize {
                let t = i as f32 * 0.9;
                let off = v(t.cos(), 0.0, t.sin()) * (0.1 + heavy * 0.2);
                sparks.add(Spark { at: p + off, vel: v(-off.z, 1.3 + i as f32 * 0.12, off.x) * 1.2, color: GHOST * 0.55, size: 0.16 + heavy * 0.1, grow: 0.7, life: 1.5, fall: -0.5, drag: 0.3, ..default() });
            }
            sparks.burst(p, EMBERS * 1.5, 12 + (heavy * 26.0) as usize, 3.0 + heavy * 2.0);
            sparks.puff(p, Vec3::splat(0.05), 3 + (heavy * 5.0) as usize, 0.3 + heavy * 0.5);
            a.glow(p, EMBERS, 90.0 + heavy * 190.0, 0.4);
            a.stains.push((ground + Vec3::Y * 0.05, 0.3 + heavy * 0.8, 12.0, 12.0));
            for _ in 0..4 + (heavy * 9.0) as usize {
                let vel = toss(sparks, 2.6 + heavy * 1.4);
                a.throw(Chunk { shape: "cube".into(), at: p, vel, turn: Quat::IDENTITY, spin: sparks.way() * 11.0, size: 0.07 + heavy * 0.06, life: 2.6, tint: v(0.5, 0.45, 0.36), burns: false });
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
        }
    }
}

/// Seconds a bullet is on its way, and its trail after it. (In the rules it hits at once.)
const FLIES: f32 = 0.09;
const FADES: f32 = 0.16;

/// What is on its way through the air.
#[allow(clippy::too_many_arguments)]
fn shots(a: &mut Actors, easel: &mut Easel, sparks: &mut Sparks, stage: &Stage, w: &Battle, team: Option<u8>, part: f32, colors: &dyn Fn(u8) -> Vec3) {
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
        let look = style(s.kind, s.arm as usize);
        let side = trail(colors(s.owner));
        let splash = s.kind.def().arms[s.arm as usize].splash;
        if matches!(look, Look::Shell(_)) && !s.high && splash > 0.9 && team.is_none_or(|t| w.seen_at(t, s.to) >= 2) {
            // Where it will come down: a circle that closes. Walk out of it, or watch them not to.
            let here = stage.at(s.to) + Vec3::Y * 0.1;
            circle(sparks, here, splash, side * (0.5 + k), 0.05, 0.0);
            circle(sparks, here, splash * (1.0 - k) + 0.1, side * 1.4, 0.035, 0.0);
        }
        // Whose it is, and where it came from.
        let back = (s.from.distance(s.to) * k).min(1.0 + weight(s.kind) * 0.7);
        match look {
            Look::Bolt(_) | Look::Spit(_) | Look::Dart | Look::Bolas => {
                let high = if matches!(look, Look::Spit(_)) { (k * TAU * 0.5).sin() * 0.5 } else { 0.0 };
                sparks.line(at + Vec3::Y * high - way * back, at + Vec3::Y * high, side * 1.2, 0.05 + weight(s.kind) * 0.03);
            }
            _ => {}
        }
        match look {
            Look::Shell(c) => {
                at.y += (k * TAU * 0.5).sin() * s.from.distance(s.to) * 0.24;
                easel.put("ball", Transform::from_translation(at).with_scale(Vec3::splat(0.17)), Paint::Light(c * 1.6));
                sparks.add(Spark { at, color: Vec3::splat(0.1), size: 0.14, grow: 1.5, life: 0.5, smoke: true, ..default() });
                easel.lamp(at, c, 40.0, 5.0);
            }
            Look::Spit(c) => {
                at.y += (k * TAU * 0.5).sin() * 0.5;
                // A drop: long the way it goes, bright within.
                let size = 0.075 + weight(s.kind) * 0.06;
                let ahead = Quat::from_rotation_arc(Vec3::Z, (way + Vec3::Y * (k * TAU * 0.5).cos() * 0.35).normalize());
                easel.put_light("ball", Transform::from_translation(at).with_rotation(ahead).with_scale(v(size, size, size * 2.6)), Paint::Light(c * 1.1));
                easel.put_light("ball", Transform::from_translation(at + way * size * 1.7).with_scale(Vec3::splat(size * 0.75)), Paint::Light(c * 2.4));
                if a.frame.is_multiple_of(2) {
                    sparks.add(Spark { at, color: c * 0.8, size: size * 0.8, grow: -0.7, life: 0.25, fall: 3.0, ..default() });
                }
            }
            Look::Rocket => {
                at.y += (k * TAU * 0.5).sin() * if s.kind == Kind::Cracker { s.from.distance(s.to) * 0.3 } else { 0.7 };
                at += way.cross(Vec3::Y) * ((k * 9.0 + s.target as f32).sin() * 0.25 * (1.0 - k));
                easel.put_light("cone", Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::Y, way)).with_scale(v(0.07, 0.34, 0.07)), Paint::Light(if s.kind == Kind::Cathedral { v(1.5, 1.2, 0.6) } else { v(1.2, 1.1, 1.0) }));
                sparks.add(Spark { at: at - way * 0.2, color: FIRE * 1.3, size: 0.12, grow: -0.5, life: 0.16, ..default() });
                if a.frame.is_multiple_of(2) {
                    sparks.add(Spark { at: at - way * 0.3, color: Vec3::splat(0.12), size: 0.1, grow: 1.6, life: 0.55, smoke: true, ..default() });
                }
            }
            Look::Dart => {
                let big = 0.7 + weight(s.kind) * 0.6;
                let ahead = Quat::from_rotation_arc(Vec3::Y, way);
                easel.put("rod", Transform::from_translation(at).with_rotation(ahead).with_scale(v(0.025 * big, 0.62 * big, 0.025 * big)), Paint::Tint(v(0.4, 0.27, 0.14)));
                easel.put_light("cone", Transform::from_translation(at + way * 0.36 * big).with_rotation(ahead).with_scale(v(0.05 * big, 0.16 * big, 0.05 * big)), Paint::Light(WIND * 0.9));
                if s.kind == Kind::Whaler {
                    // The rope is still fast to the cart.
                    let gun = Vec3::new(s.from.x, from, s.from.y);
                    const PARTS: usize = 8;
                    let hang = |q: f32| gun.lerp(at, q) - Vec3::Y * (q * TAU * 0.5).sin() * 0.35;
                    for i in 0..PARTS {
                        sparks.line(hang(i as f32 / PARTS as f32), hang((i + 1) as f32 / PARTS as f32), v(0.4, 0.32, 0.2), 0.03);
                    }
                } else {
                    sparks.add(Spark { at: at - way * 0.3, color: WIND * 0.3, size: 0.05, grow: -0.5, life: 0.14, ..default() });
                }
            }
            Look::Bolas => {
                at.y += (k * TAU * 0.5).sin() * 0.4;
                let t = a.clock * 24.0 + s.target as f32;
                let off = v(t.cos(), 0.1, t.sin()) * 0.26;
                sparks.line(at - off, at + off, v(0.55, 0.45, 0.28), 0.03);
                for o in [-off, off] {
                    easel.put("ball", Transform::from_translation(at + o).with_scale(Vec3::splat(0.085)), Paint::Tint(v(0.25, 0.22, 0.2)));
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

/// Burnt ground.
const SOOT: Vec3 = Vec3::new(0.012, 0.01, 0.009);
/// How long a snare holds, as the rules have it.
const SNARE_TICKS: f32 = 100.0;

/// A broken circle of light on the ground, turning.
fn circle(sparks: &mut Sparks, at: Vec3, r: f32, color: Vec3, wide: f32, turned: f32) {
    let n = (r * 9.0).max(12.0) as usize;
    for i in 0..n {
        let t = |k: f32| turned + (i as f32 + k) / n as f32 * TAU;
        let p = |t: f32| at + v(t.cos(), 0.0, t.sin()) * r;
        sparks.line(p(t(0.0)), p(t(if i % 4 == 3 { 0.35 } else { 1.0 })), color, wide);
    }
}

fn zones(a: &mut Actors, easel: &mut Easel, sparks: &mut Sparks, stage: &Stage, w: &Battle) {
    for z in &w.zones {
        let at = stage.at(z.at);
        let left = z.until.saturating_sub(w.tick) as f32;
        match z.what {
            What::Dome => {
                // It opens like an umbrella and goes the same way.
                let k = (left / 8.0).min(1.0);
                let open = k * k * (3.0 - 2.0 * k);
                let gold = v(1.3, 1.0, 0.45);
                let top = |t: f32, h: f32| at + v(t.cos() * h.cos(), h.sin() * 0.75, t.sin() * h.cos()) * z.reach;
                for i in 0..9 {
                    let t = i as f32 / 9.0 * TAU + a.clock * 0.25;
                    for n in 0..6 {
                        let h = |n: i32| n as f32 / 6.0 * TAU * 0.25;
                        let beat = 0.35 + 0.65 * (a.clock * 2.4 - n as f32 * 0.7 + i as f32).sin().max(0.0);
                        sparks.line(top(t, h(n)), top(t, h(n + 1)), gold * 0.55 * beat * open, 0.03);
                    }
                }
                circle(sparks, at + Vec3::Y * (0.75 * 0.5 * z.reach), z.reach * 0.866, gold * 0.4 * open, 0.03, -a.clock * 0.3);
                circle(sparks, at + Vec3::Y * 0.1, z.reach, gold * open, 0.07, a.clock * 0.5);
                let k = open * (0.07 + 0.02 * (a.clock * 3.0).sin());
                easel.put_light("ball", Transform::from_translation(at).with_scale(v(z.reach, z.reach * 0.75, z.reach)), Paint::Haze(v(1.0, 0.8, 0.35) * k));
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
                circle(sparks, at + Vec3::Y * 0.12, z.reach, PSI * 1.3, 0.07, a.clock * 1.6);
                circle(sparks, at + Vec3::Y * 0.12, z.reach * (0.3 + 0.7 * (a.clock * 1.3).fract()), PSI * 0.5, 0.05, -a.clock);
                easel.lamp(at + Vec3::Y * 1.2, PSI, 130.0 + sparks.rng.range(0.0, 90.0), 8.0);
                a.heat = a.heat.max(0.5);
            }
            What::Mist => {
                let open = (left / 12.0).min(1.0);
                for i in 0..13 {
                    let (t, k) = (i as f32 * 2.4 + a.clock * 0.09, ((i as f32 + 0.6) / 13.0).sqrt());
                    let size = (0.9 + 0.25 * (a.clock * 0.8 + i as f32 * 1.7).sin()) * open;
                    let p = at + v(t.cos() * k * z.reach * 0.8, 0.5 + 0.2 * (a.clock * 0.6 + i as f32).sin(), t.sin() * k * z.reach * 0.8);
                    easel.put_light("ball", Transform::from_translation(p).with_scale(v(size * 1.4, size * 0.7, size * 1.4)), Paint::Haze(v(0.11, 0.13, 0.13) * open));
                }
                circle(sparks, at + Vec3::Y * 0.1, z.reach, WIND * 0.5 * open, 0.05, a.clock * 0.2);
            }
            What::Squall => {
                // Rings that lean and widen upwards, and what they have picked up.
                const RINGS: usize = 11;
                let open = (left / 10.0).min(1.0);
                for i in 0..RINGS {
                    let k = i as f32 / RINGS as f32;
                    let lean = v((a.clock * 2.1 + k * 3.0).sin(), 0.0, (a.clock * 1.7 + k * 3.0).cos()) * k * 0.6;
                    circle(sparks, at + lean + Vec3::Y * (0.12 + k * 3.4), (0.35 + k * k * z.reach) * open, WIND * (0.65 - k * 0.35) * open, 0.06, -a.clock * (9.0 - k * 5.0));
                }
                for _ in 0..2 {
                    let t = sparks.rng.range(0.0, TAU);
                    let out = v(t.cos(), 0.0, t.sin());
                    sparks.add(Spark { at: at + out * z.reach * 0.7, vel: v(-t.sin(), 0.55, t.cos()) * 5.0, color: DUST * 0.9, size: 0.12, life: 0.6, fall: -2.0, smoke: true, ..default() });
                }
                easel.lamp(at + Vec3::Y * 1.4, WIND, 40.0, 6.0);
                a.heat = a.heat.max(0.4);
            }
            What::Fire => {
                let open = (left / 12.0).min(1.0);
                for _ in 0..2 {
                    let t = sparks.rng.range(0.0, TAU);
                    let p = at + v(t.cos(), 0.05, t.sin()) * z.reach * sparks.rng.range(0.0, 1.0f32).sqrt();
                    sparks.add(Spark { at: p, vel: Vec3::Y * 1.8, color: FIRE * 1.4 * open, size: 0.24, grow: -0.7, life: 0.5, fall: -1.0, ..default() });
                }
                easel.lamp(at + Vec3::Y * 0.7, FIRE, (55.0 + sparks.rng.range(0.0, 35.0)) * open, 5.0);
            }
            What::Snare => {
                const ROOTS: usize = 26;
                let since = SNARE_TICKS - left;
                for i in 0..ROOTS {
                    let (t, k) = (i as f32 * 2.4, i as f32 / ROOTS as f32);
                    let p = z.at + Vec2::new(t.cos(), t.sin()) * z.reach * k.sqrt() * 0.95;
                    // From the middle out, a little too far, and back down at the end.
                    let up = ((since - k * 9.0) / 5.0).clamp(0.0, 1.0);
                    let up = up * (1.0 + (up * TAU * 0.5).sin() * 0.35) * (left / 9.0).min(1.0);
                    if up > 0.02 {
                        let sways = Quat::from_rotation_z((a.clock * 2.6 + t).sin() * 0.16) * Quat::from_rotation_x((a.clock * 3.1 + t * 1.7).sin() * 0.1);
                        easel.put("root", Transform::from_translation(stage.at(p)).with_rotation(Quat::from_rotation_y(t * 1.9) * sways).with_scale(v(1.0, up, 1.0) * (0.75 + (i % 4) as f32 * 0.17)), Paint::Own);
                        if up < 0.6 && since < 20.0 && sparks.rng.chance(0.2) {
                            sparks.puff(stage.at(p), DUST, 1, 0.3);
                        }
                    }
                }
                circle(sparks, at + Vec3::Y * 0.1, z.reach, ACID * 0.45 * (left / 9.0).min(1.0), 0.05, a.clock * 0.2);
                easel.lamp(at + Vec3::Y * 0.6, ACID, 22.0, 5.0);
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
    for b in &mut a.bullets {
        // (On its way it is seen for at least two frames, however slow the machine.)
        b.age += dt.min(FLIES * 0.45);
        let k = (b.age / FLIES).min(1.0);
        let rest = 1.0 - ((b.age - FLIES) / FADES).clamp(0.0, 1.0);
        sparks.line(b.from, b.from.lerp(b.to, k), b.side * rest, b.wide * 0.8);
        if b.age < FLIES * 1.3 {
            sparks.line(b.from.lerp(b.to, (k - 0.45).max(0.0)), b.from.lerp(b.to, k), b.color * 1.6, b.wide * 1.7);
        }
    }
    a.bullets.retain(|b| b.age < FLIES + FADES);
    for g in &mut a.glows {
        g.life -= dt;
        easel.lamp(g.at, g.color, g.power * (g.life / g.long).clamp(0.0, 1.0), 3.5 + g.power.sqrt() * 0.4);
    }
    a.glows.retain(|g| g.life > 0.0);
    let spots: Vec<(Vec3, f32)> = a.stains.iter().map(|s| (s.0, s.1)).collect();
    for s in &mut a.stains {
        s.2 -= dt;
        // (Where many fell the ground is burnt once, not black as a hole.)
        let near = spots.iter().filter(|o| o.0.distance_squared(s.0) < (o.1 + s.1).powi(2) * 0.6).count();
        let share = 1.0 / (near.max(1) as f32).powf(0.8);
        // One wide and faint, two small and dark beside its middle, so that no two look the same.
        let k = (s.2 / s.3 * 3.0).min(1.0);
        sparks.mark(s.0, s.1 * 2.2, SOOT, 0.7 * k * share);
        for i in 0..2 {
            let t = s.0.x * 7.0 + s.0.z * 3.0 + i as f32 * 2.6;
            sparks.mark(s.0 + v(t.cos(), 0.02, t.sin()) * s.1 * 0.55, s.1 * 1.1, SOOT, 0.6 * k * share);
        }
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
    put(easel, k, &Pose { life: &life, root: Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)), sway: Transform::IDENTITY, clock: 0.0, moving: 0.0, color, paint: None, dim: 1.0, shadow: true }, 0.0);
}

/// Something that is not there yet.
pub fn ghost(easel: &mut Easel, k: Kind, at: Vec3, paint: Paint) {
    let life = Life::default();
    put(easel, k, &Pose { life: &life, root: Transform::from_translation(at).with_rotation(Quat::from_rotation_y(if k.is_building() { HOUSE_TURN } else { 0.0 })), sway: Transform::IDENTITY, clock: 0.0, moving: 0.0, color: Vec3::ONE, paint: Some(paint), dim: 1.0, shadow: false }, 0.0);
}
