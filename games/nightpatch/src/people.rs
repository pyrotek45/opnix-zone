//! The people in the room: robots with television heads, the same family as in Iron Town, with
//! arms of their own that go where their hands are busy.

use crate::{
    ink::{hash, hex},
    panel,
    shape::*,
    studio::Id,
    things::{COLORS, GLOWS},
};
use bevy::{platform::collections::HashMap, prelude::*};
use oz_core::robot::{self as avatar, HIP, NECK, SHOULDER, THIGH, face};
use oz_core::model::{BlockModel, Paint, Shape as Solid};
use serde::{Deserialize, Serialize};
use oz_engine::lod::AsItIs;
use std::f32::consts::{PI, TAU};

/// How high the eyes are above the floor.
pub const EYES: f32 = HIP + NECK + 0.2;
pub const HATS: [&str; 6] = ["NONE", "BEANIE", "CAP", "CROWN", "PROPELLER", "HALO"];
pub const EMOTES: [&str; 8] = ["WAVE", "DANCE", "NOD", "HEADBANG", "CLAP", "HANDS UP", "SHRUG", "SPIN"];

/// How someone looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Style {
    pub body: u8,
    pub light: u8,
    pub hat: u8,
}

impl Style {
    pub fn fixed(self) -> Self {
        Self { body: self.body % COLORS.len() as u8, light: self.light % GLOWS.len() as u8, hat: self.hat % HATS.len() as u8 }
    }
}

/// What someone is doing with a hand.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub enum Hand {
    #[default]
    Free,
    /// On something, here.
    At([f32; 3]),
    /// Pulling a cable from there: where its loose end is, and its colour.
    Cable { from: [f32; 3], to: [f32; 3], color: u8 },
}

/// Where someone is and what they are at. Sent many times a second.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Pose {
    /// Feet.
    pub at: [f32; 3],
    /// Where they look: turn and tilt.
    pub yaw: f32,
    pub pitch: f32,
    /// Sitting: how high the seat is.
    pub seat: Option<f32>,
    pub crouch: bool,
    pub hand: Hand,
    /// Notes being played with both hands: where they are.
    pub play: Option<[[f32; 3]; 2]>,
    /// Number of the emote and when it began, so everybody sees all of it.
    pub emote: Option<u8>,
    pub phones: bool,
    /// Holding a mug.
    pub mug: bool,
    /// Pointing this out to everybody.
    pub ping: Option<[f32; 3]>,
    pub typing: bool,
}

impl Pose {
    pub fn is_sound(&self) -> bool {
        let ok = |v: &[f32]| v.iter().all(|x| x.is_finite() && x.abs() < 200.0);
        ok(&self.at)
            && self.ping.is_none_or(|p| ok(&p))
            && ok(&[self.yaw, self.pitch, self.seat.unwrap_or(0.0)])
            && match self.hand { Hand::Free => true, Hand::At(a) => ok(&a), Hand::Cable { from, to, .. } => ok(&from) && ok(&to) }
            && self.play.is_none_or(|p| ok(&p[0]) && ok(&p[1]))
    }
}

/// Somebody you can see.
#[derive(Component)]
pub struct Robot {
    pub who: u8,
    pub style: Style,
    pub name: String,
    /// Where they were last heard to be; what is shown follows.
    pub goal: Pose,
    pub shown: Pose,
    pub emote_t: f32,
    pub loud: f32,
    walk: f32,
    speed: f32,
    turn: f32,
    blink: f32,
    parts: Joints,
    pub cable: Option<Entity>,
}

struct Joints {
    body: Entity,
    hips: Entity,
    thighs: [Entity; 2],
    shins: [Entity; 2],
    torso: Entity,
    head: Entity,
    upper: [Entity; 2],
    fore: [Entity; 2],
    faces: [Entity; face::COUNT],
    phones: Entity,
    mug: Entity,
    spin: Option<Entity>,
}

struct Made {
    hips: Baked,
    thigh: Baked,
    shin: Baked,
    torso: Baked,
    head: Baked,
    upper: Baked,
    fore: Baked,
    faces: Vec<Baked>,
    phones: Baked,
    mug: Baked,
    hat: Baked,
    prop: Baked,
}

#[derive(Resource, Default)]
pub struct Wardrobe(HashMap<Style, Made>);

/// Iron Town's blocks, drawn with softer corners and this game's materials.
fn soften(model: &BlockModel, body: Vec3, light: Vec3) -> Shape {
    let mut s = Shape::default();
    for p in &model.parts {
        let (finish, color) = match p.paint {
            Paint::Teal => (Gloss, body),
            Paint::Dark => (Satin, hex(0x1d2027)),
            Paint::Steel | Paint::Metal => (Metal, hex(0x9aa2ad)),
            Paint::Gold => (Metal, hex(0xc9a25a)),
            Paint::Screen => (Gloss, hex(0x071416)),
            Paint::Red => (Glow, hex(0xff3040) * 0.8),
            _ => (Glow, light * 0.6),
        };
        let place = Transform::from_translation(p.pos).with_rotation(p.rot);
        s.with(place, |s| match p.shape {
            Solid::Cube => { s.slab(finish, Vec3::ZERO, p.size, if finish == Glow { 0.0 } else { (p.size.min_element() * 0.3).min(0.03) }, color); }
            Solid::Shard => { s.ball(finish, Vec3::ZERO, p.size, color); }
            _ => { s.rod(finish, Vec3::Y * -p.size.y * 0.5, p.size.x * 0.5, p.size.y, color); }
        });
    }
    s
}

const UPPER: f32 = 0.3;
const FORE: f32 = 0.3;

impl Wardrobe {
    fn get(&mut self, style: Style, meshes: &mut Assets<Mesh>) -> &Made {
        self.0.entry(style).or_insert_with(|| {
            let body = hex(COLORS[style.body as usize % COLORS.len()].1);
            let light = hex(GLOWS[style.light as usize % GLOWS.len()].1);
            let (team, glow) = (Paint::Teal, Paint::Aether);
            let mut soft = |m: &BlockModel| soften(m, body, light).meshes(meshes);
            let hips = soft(&BlockModel::new().cube(Paint::Dark, [0.0; 3], [0.36, 0.16, 0.22]).cube(glow, [0.0, 0.0, -0.112], [0.3, 0.03, 0.006]));
            let (thigh, shin, torso, head) = (soft(&avatar::thigh_model(team)), soft(&avatar::shin_model(glow)), soft(&avatar::torso_model(team, glow)), soft(&{
                let mut m = avatar::head_model(team, glow);
                // (The marker over the head is for battlefields.)
                m.parts.retain(|p| p.pos.y < 0.6);
                m
            }));
            let faces = (0..face::COUNT).map(|f| soft(&avatar::face_model(f))).collect();
            let v = Vec3::new;
            let dark = hex(0x1d2027);
            let mut upper = Shape::default();
            upper.ball(Satin, Vec3::ZERO, Vec3::splat(0.13), dark).slab(Gloss, v(0.0, 0.0, -UPPER * 0.5), v(0.1, 0.1, UPPER * 0.86), 0.03, body).ball(Glow, v(0.0, 0.0, -UPPER), Vec3::splat(0.075), light * 0.5);
            let mut fore = Shape::default();
            fore.slab(Satin, v(0.0, 0.0, -FORE * 0.46), v(0.082, 0.082, FORE * 0.8), 0.022, dark).slab(Glow, v(0.0, 0.042, -FORE * 0.45), v(0.018, 0.003, FORE * 0.45), 0.0, light * 0.5);
            fore.slab(Satin, v(0.0, 0.0, -FORE), v(0.075, 0.035, 0.08), 0.012, dark);
            for x in [-0.024, 0.0, 0.024] {
                fore.stick(Satin, v(x, 0.004, -FORE - 0.03), v(x * 1.1, -0.012, -FORE - 0.085), 0.0095, hex(0x2c313b));
            }
            fore.stick(Satin, v(-0.036, 0.0, -FORE + 0.01), v(-0.05, -0.015, -FORE - 0.04), 0.01, hex(0x2c313b));
            let mut phones = Shape::default();
            let band: Vec<Vec3> = (0..=16).map(|k| { let a = k as f32 / 16.0 * PI; v(a.cos() * 0.225, 0.17 + a.sin() * 0.19, 0.01) }).collect();
            phones.tube(Satin, &band, |_| 0.013, 8, dark);
            for x in [-1.0, 1.0] {
                phones.with(Transform::from_xyz(x * 0.205, 0.165, 0.01).with_rotation(Quat::from_rotation_z(-x * PI * 0.5)), |s| {
                    s.lathe(Cloth, Vec3::ZERO, &[(0.0, 0.0), (0.075, 0.0), (0.078, 0.02), (0.06, 0.03)], 24, 0.0, hex(0x101014));
                    s.lathe(Gloss, v(0.0, 0.026, 0.0), &[(0.072, 0.0), (0.066, 0.025), (0.0, 0.03)], 24, 0.0, body);
                    s.lathe(Glow, v(0.0, 0.0535, 0.0), &[(0.045, 0.0), (0.04, 0.002)], 24, 0.0, light * 0.7);
                });
            }
            let mut mug = Shape::default();
            mug.lathe(Gloss, v(0.0, -0.045, 0.0), &[(0.0, 0.0), (0.036, 0.0), (0.04, 0.005), (0.04, 0.09), (0.036, 0.09), (0.035, 0.075)], 20, 0.0, hex(0xe9dfc8)).lathe(Gloss, v(0.0, 0.028, 0.0), &[(0.036, 0.0), (0.0, 0.0)], 16, 0.0, hex(0x2a150c));
            let (hat, prop) = hat(style.hat, body, light);
            Made { hips, thigh, shin, torso, head, upper: upper.meshes(meshes), fore: fore.meshes(meshes), faces, phones: phones.meshes(meshes), mug: mug.meshes(meshes), hat: hat.meshes(meshes), prop: prop.meshes(meshes) }
        })
    }
}

/// A hat, and what of it turns. The top of a head is at 0.315.
fn hat(kind: u8, body: Vec3, light: Vec3) -> (Shape, Shape) {
    let v = Vec3::new;
    let (mut s, mut p) = (Shape::default(), Shape::default());
    let y = 0.3;
    match kind {
        1 => {
            s.lathe(Cloth, v(0.0, y, 0.0), &[(0.0, 0.0), (0.16, 0.0), (0.168, 0.02), (0.165, 0.05), (0.155, 0.055), (0.14, 0.13), (0.08, 0.18), (0.0, 0.19)], 28, 0.03, hex(0xa8452f)).ball(Cloth, v(0.0, y + 0.21, 0.0), Vec3::splat(0.07), hex(0xe9dfc8));
        }
        2 => {
            s.lathe(Cloth, v(0.0, y, 0.0), &[(0.0, 0.0), (0.155, 0.0), (0.155, 0.05), (0.12, 0.11), (0.0, 0.135)], 28, 0.0, body * 0.7).slab(Satin, v(0.0, y + 0.012, -0.19), v(0.24, 0.014, 0.17), 0.006, body * 0.5).ball(Satin, v(0.0, y + 0.135, 0.0), v(0.025, 0.015, 0.025), body * 0.5);
        }
        3 => {
            let gold = hex(0xe0b04a);
            s.lathe(Metal, v(0.0, y, 0.0), &[(0.135, 0.0), (0.14, 0.055), (0.13, 0.055), (0.125, 0.0)], 28, 0.0, gold);
            for k in 0..7 {
                let a = k as f32 / 7.0 * TAU;
                s.lathe(Metal, v(a.cos() * 0.134, y + 0.05, a.sin() * 0.134), &[(0.03, 0.0), (0.0, 0.07)], 8, 0.0, gold).ball(Glow, v(a.cos() * 0.134, y + 0.125, a.sin() * 0.134), Vec3::splat(0.02), light);
            }
        }
        4 => {
            s.lathe(Cloth, v(0.0, y, 0.0), &[(0.0, 0.0), (0.15, 0.0), (0.145, 0.04), (0.1, 0.09), (0.0, 0.11)], 28, 0.0, hex(0xd9a02f)).stick(Metal, v(0.0, y + 0.1, 0.0), v(0.0, y + 0.19, 0.0), 0.006, hex(0xaab0b8));
            for k in [-1.0, 1.0] {
                p.with(Transform::from_xyz(k * 0.075, y + 0.19, 0.0).with_rotation(Quat::from_rotation_x(k * 0.4)), |s| { s.slab(Gloss, Vec3::ZERO, v(0.13, 0.006, 0.035), 0.002, hex(0xff3040)); });
            }
        }
        5 => {
            let ring: Vec<Vec3> = (0..=40).map(|k| { let a = k as f32 / 40.0 * TAU; v(a.cos() * 0.15, y + 0.2, a.sin() * 0.15) }).collect();
            s.tube(Glow, &ring, |_| 0.011, 8, light);
        }
        _ => {}
    }
    (s, p)
}

/// Puts someone in the room.
pub fn spawn(commands: &mut Commands, wardrobe: &mut Wardrobe, looks: &Looks, meshes: &mut Assets<Mesh>, who: u8, name: &str, style: Style, pose: Pose) -> Entity {
    let m = wardrobe.get(style.fixed(), meshes);
    let root = commands.spawn((Transform::from_translation(pose.at.into()), Visibility::Inherited)).id();
    let joint = |commands: &mut Commands, parent: Entity, at: Vec3, baked: &Baked| {
        let e = commands.spawn((Transform::from_translation(at), Visibility::Inherited, ChildOf(parent))).id();
        baked.spawn(commands, looks, e);
        e
    };
    let none = Baked::default();
    let body = joint(commands, root, Vec3::ZERO, &none);
    let hips = joint(commands, body, Vec3::Y * HIP, &m.hips);
    let thighs = [-0.1, 0.1].map(|x| joint(commands, hips, Vec3::new(x, -0.03, 0.0), &m.thigh));
    let shins = thighs.map(|t| joint(commands, t, Vec3::Y * -THIGH, &m.shin));
    let torso = joint(commands, hips, Vec3::ZERO, &m.torso);
    let head = joint(commands, torso, Vec3::Y * NECK, &m.head);
    joint(commands, head, Vec3::ZERO, &m.hat);
    let spin = (style.hat == 4).then(|| joint(commands, head, Vec3::ZERO, &m.prop));
    let faces = std::array::from_fn(|n| joint(commands, head, Vec3::ZERO, &m.faces[n]));
    let phones = joint(commands, head, Vec3::ZERO, &m.phones);
    let upper = [-0.29, 0.29].map(|x| joint(commands, torso, Vec3::new(x, SHOULDER, 0.0), &m.upper));
    let fore = upper.map(|u| joint(commands, u, Vec3::Z * -UPPER, &m.fore));
    let mug = joint(commands, fore[1], Vec3::new(0.0, 0.05, -FORE - 0.05), &m.mug);
    let parts = Joints { body, hips, thighs, shins, torso, head, upper, fore, faces, phones, mug, spin };
    commands.entity(root).insert(Robot { who, style, name: name.into(), goal: pose, shown: pose, emote_t: 0.0, loud: 0.0, walk: 0.0, speed: 0.0, turn: pose.yaw, blink: 2.0 + hash(who as i32, 3) * 3.0, parts, cable: None });
    root
}

fn near(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(TAU) - PI
}

/// Points an arm (which lies along -Z) from its shoulder at a hand's place: both turns, in the
/// torso's own space.
pub fn reach_out(shoulder: Vec3, hand: Vec3, side: f32) -> (Quat, Quat) {
    let to = hand - shoulder;
    let far = to.length().clamp(0.08, UPPER + FORE - 0.002);
    let way = to.normalize_or(Vec3::NEG_Z);
    // The elbow hangs down and out.
    let hint = (Vec3::NEG_Y + Vec3::X * side * 0.55 + Vec3::Z * 0.25).normalize();
    let out = (hint - way * hint.dot(way)).normalize_or(Vec3::NEG_Y);
    let along = (UPPER * UPPER - FORE * FORE + far * far) / (2.0 * far);
    let off = (UPPER * UPPER - along * along).max(0.0).sqrt();
    let elbow = way * along + out * off;
    let look = |d: Vec3| Transform::default().looking_to(d.normalize_or(Vec3::NEG_Z), if d.normalize_or(Vec3::NEG_Z).y.abs() > 0.98 { Vec3::Z } else { Vec3::Y }).rotation;
    let upper = look(elbow);
    let fore = look(way * far - elbow);
    (upper, upper.inverse() * fore)
}

/// Everybody moves: walks, sits, looks about, plays, dances on the beat.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn animate(time: Res<Time>, sound: Res<crate::sound::Sound>, mut robots: Query<(Entity, &mut Robot)>, mut places: Query<&mut Transform>, mut seen: Query<&mut Visibility>) {
    let dt = time.delta_secs().min(0.1);
    let now = time.elapsed_secs();
    let beat = sound.view.lock().map_or(0.0, |v| v.beat) as f32;
    for (root, mut r) in &mut robots {
        let r = &mut *r;
        let ease = |k: f32| 1.0 - (-dt * k).exp();
        let g = r.goal;
        let (was, goal) = (Vec3::from(r.shown.at), Vec3::from(g.at));
        // Far away means they went through a door: no gliding there.
        let at = if was.distance(goal) > 3.0 { goal } else { was.lerp(goal, ease(14.0)) };
        r.shown.at = at.to_array();
        r.shown.yaw += near(r.shown.yaw, g.yaw) * ease(16.0);
        r.shown.pitch += (g.pitch - r.shown.pitch) * ease(16.0);
        let way = (at - was) / dt.max(1e-4);
        let speed = way.with_y(0.0).length().min(6.0);
        r.speed += (speed - r.speed) * ease(10.0);
        r.walk += r.speed * dt * 4.4;
        r.emote_t = if g.emote.is_some() && g.emote == r.shown.emote { r.emote_t + dt } else { 0.0 };
        r.shown.emote = g.emote;
        // The feet turn after the eyes when standing about.
        let off = near(r.turn, r.shown.yaw);
        if r.speed > 0.4 || off.abs() > 0.8 || g.seat.is_some() || g.play.is_some() {
            r.turn += off * ease(7.0);
        }
        let look = near(r.turn, r.shown.yaw).clamp(-1.0, 1.0);
        let moving = (r.speed / 1.6).min(1.0);
        let step = r.walk.sin();
        let crouch = if g.crouch { 0.3 } else { 0.0 };
        let mut hip = HIP - crouch - moving * 0.02 + (r.walk * 2.0).cos() * 0.015 * moving;
        let mut lean = 0.05 * moving + crouch * 0.6;
        let mut thigh = [step * 0.55 * moving, -step * 0.55 * moving];
        let mut shin = [(-step).max(0.0) * 0.7 * moving, step.max(0.0) * 0.7 * moving];
        if crouch > 0.0 {
            let a = (1.0 - crouch / 0.86).acos();
            thigh = thigh.map(|t| t + a);
            shin = shin.map(|t| t - a * 2.0 + 0.0);
            shin = shin.map(|t| -t.abs());
        } else {
            shin = shin.map(|t| -t);
        }
        if let Some(seat) = g.seat {
            hip = seat + 0.11;
            lean = 0.0;
            let up = (PI * 0.5 - 0.06).min(PI * 0.5);
            thigh = [up; 2];
            shin = [-up + ((THIGH + 0.0 - (hip - 0.03)) * 0.9).clamp(-0.2, 0.7); 2];
        }
        let bob = (beat * TAU).cos();
        let mut head_tilt = 0.0;
        let mut roll = 0.0;
        let mut spin = 0.0;
        let breathe = (now * 1.6 + r.who as f32).sin() * 0.008;
        // Hands at rest, in the torso's space.
        let rest = |side: f32| Vec3::new(side * 0.33, -0.08, -0.06 - 0.04 * side * step * moving * 4.0);
        let mut hands = [rest(-1.0), rest(1.0)];
        if g.seat.is_some() {
            hands = [Vec3::new(-0.16, 0.02, -0.34), Vec3::new(0.16, 0.02, -0.34)];
        }
        let t = r.emote_t;
        match g.emote.map(|e| e as usize) {
            Some(0) => hands[1] = Vec3::new(0.42 + (now * 9.0).sin() * 0.12, 0.86, -0.1),
            Some(1) => {
                let half = (beat * PI).sin();
                hip -= 0.05 + 0.04 * bob;
                if g.seat.is_none() {
                    thigh = [0.35 + 0.1 * bob + half.max(0.0) * 0.4, 0.35 + 0.1 * bob + (-half).max(0.0) * 0.4];
                    shin = thigh.map(|t| -t * 1.8);
                }
                roll = half * 0.12;
                hands = [Vec3::new(-0.36, 0.42 + 0.22 * half, -0.32), Vec3::new(0.36, 0.42 - 0.22 * half, -0.32)];
                head_tilt = 0.12 * bob;
            }
            Some(2) => head_tilt = 0.2 * (0.5 + 0.5 * bob),
            Some(3) => {
                head_tilt = 0.5 * bob - 0.2;
                lean += 0.2 - 0.12 * bob;
            }
            Some(4) => {
                let gap = 0.03 + 0.13 * (now * 9.0).sin().abs();
                hands = [Vec3::new(-gap, 0.36, -0.36), Vec3::new(gap, 0.36, -0.36)];
            }
            Some(5) => hands = [Vec3::new(-0.42 + 0.06 * bob, 0.94, -0.05), Vec3::new(0.42 + 0.06 * bob, 0.94, -0.05)],
            Some(6) => {
                hands = [Vec3::new(-0.5, 0.26, -0.18), Vec3::new(0.5, 0.26, -0.18)];
                roll = 0.06 * (t * 5.0).sin();
            }
            Some(7) => {
                spin = if t < 1.2 { (t / 1.2 * PI * 0.5).sin() * TAU } else { 0.0 };
                hands = [Vec3::new(-0.55, 0.42, 0.0), Vec3::new(0.55, 0.42, 0.0)];
            }
            // Music gets into anybody after a while.
            _ => head_tilt = 0.05 * bob * (r.loud * 5.0).min(1.0),
        }
        if g.mug {
            hands[1] = Vec3::new(0.2, 0.25, -0.3);
        }
        // Into the room's space and back for hands on something there.
        let turn = Quat::from_rotation_y(-r.turn);
        let torso_at = at + Vec3::Y * (hip + breathe);
        let torso_turn = turn * Quat::from_rotation_y(-look * 0.4) * Quat::from_rotation_x(-lean) * Quat::from_rotation_z(roll);
        let into = |p: [f32; 3]| torso_turn.inverse() * (Vec3::from(p) - torso_at);
        match g.hand {
            Hand::At(p) => hands[1] = into(p) + Vec3::new(0.0, 0.01, 0.05),
            Hand::Cable { from, to, .. } => {
                hands[1] = into(to) + Vec3::new(0.0, 0.0, 0.05);
                let _ = from;
            }
            Hand::Free => {}
        }
        if let Some(p) = g.play {
            for n in 0..2 {
                hands[n] = into(p[n]) + Vec3::new(0.0, 0.05, 0.06);
            }
        }
        let mut put = |e: Entity, f: &mut dyn FnMut(&mut Transform)| {
            if let Ok(mut t) = places.get_mut(e) {
                f(&mut t);
            }
        };
        put(root, &mut |t| t.translation = at);
        put(r.parts.body, &mut |t| t.rotation = turn * Quat::from_rotation_y(spin));
        put(r.parts.hips, &mut |t| t.translation.y += (hip - t.translation.y) * ease(18.0));
        for n in 0..2 {
            put(r.parts.thighs[n], &mut |t| t.rotation = t.rotation.slerp(Quat::from_rotation_x(thigh[n]), ease(20.0)));
            put(r.parts.shins[n], &mut |t| t.rotation = t.rotation.slerp(Quat::from_rotation_x(shin[n]), ease(20.0)));
            let side = n as f32 * 2.0 - 1.0;
            let (upper, fore) = reach_out(Vec3::new(side * 0.29, SHOULDER, 0.0), hands[n], side);
            put(r.parts.upper[n], &mut |t| t.rotation = t.rotation.slerp(upper, ease(18.0)));
            put(r.parts.fore[n], &mut |t| t.rotation = t.rotation.slerp(fore, ease(18.0)));
        }
        put(r.parts.torso, &mut |t| { t.rotation = Quat::from_rotation_y(-look * 0.4) * Quat::from_rotation_x(-lean) * Quat::from_rotation_z(roll); t.translation.y = breathe; });
        put(r.parts.head, &mut |t| t.rotation = Quat::from_rotation_y(-look * 0.6) * Quat::from_rotation_x((r.shown.pitch + lean) * 0.8 - head_tilt));
        if let Some(e) = r.parts.spin {
            put(e, &mut |t| t.rotation = Quat::from_rotation_y(now * (3.0 + r.speed * 8.0)));
        }
        // The face: smiles, blinks, sees stars from spinning.
        r.blink -= dt;
        if r.blink < -0.12 {
            r.blink = 2.0 + 3.0 * hash((now * 10.0) as i32, r.who as i32);
        }
        let shown = if g.emote == Some(7) && t > 0.9 { face::DIZZY } else if r.blink < 0.0 || g.emote == Some(3) { face::BLINK } else { face::SMILE };
        let mut show = |e: Entity, on: bool| {
            if let Ok(mut v) = seen.get_mut(e) {
                v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
            }
        };
        for (n, e) in r.parts.faces.iter().enumerate() {
            show(*e, n == shown);
        }
        show(r.parts.phones, g.phones);
        show(r.parts.mug, g.mug);
    }
}

/// Cables other people have in their hands.
pub fn loose_cables(mut commands: Commands, looks: Res<Looks>, mut meshes: ResMut<Assets<Mesh>>, mut robots: Query<&mut Robot>) {
    for mut r in &mut robots {
        let had = r.cable.take();
        if let Hand::Cable { from, to, color } = r.goal.hand {
            let (a, b) = (Vec3::from(from), Vec3::from(to));
            let back = (b - a).with_y(0.0).normalize_or(Vec3::Z);
            let mesh = meshes.add({ let ends = ((a, back), (b, back * 0.5 + Vec3::Y * 0.2)); panel::cable(ends.0, ends.1, &crate::cords::hang(ends.0, ends.1, 0.0), &[], hex(panel::CABLES[color as usize % panel::CABLES.len()])) });
            let e = had.unwrap_or_else(|| commands.spawn((Transform::IDENTITY, MeshMaterial3d(looks.finish[Satin as usize].clone()), AsItIs)).id());
            commands.entity(e).insert(Mesh3d(mesh));
            r.cable = Some(e);
        } else if let Some(e) = had {
            commands.entity(e).despawn();
        }
    }
}

/// Takes someone out of the room.
pub fn leave(commands: &mut Commands, e: Entity, robot: &Robot) {
    if let Some(c) = robot.cable {
        commands.entity(c).despawn();
    }
    commands.entity(e).despawn();
}

/// (What a person has on: which station their headphones hang on.)
pub type Wearing = Option<Id>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arm_ends_where_the_hand_is() {
        for k in 0..100 {
            let shoulder = Vec3::new(0.29, 0.44, 0.0);
            let way = Vec3::new(hash(k, 1) - 0.5, hash(k, 2) - 0.5, hash(k, 3) - 0.5).normalize();
            let hand = shoulder + way * (0.15 + 0.4 * hash(k, 4));
            let (upper, fore) = reach_out(shoulder, hand, 1.0);
            let end = shoulder + upper * (Vec3::NEG_Z * UPPER + fore * (Vec3::NEG_Z * FORE));
            assert!(end.distance(hand) < 0.01, "{k}: {}", end.distance(hand));
        }
    }
}
