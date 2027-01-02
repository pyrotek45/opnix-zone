//! What is played, as it looks: the big wheel, the ball, rings, targets, dice, vaults, masts and what is
//! buried; how somebody waves and dances; and what the screen says about all of it.

use super::{easel::{Easel, key}, fx::Fx, poses::{self, Moves}, scene::Shine};
use crate::{
    data::{bodies::{self, Stance, bend, man::*}, rig::{self, Limb}},
    sim::{
        Game,
        ball::{self, ROUND},
        chunk::Station,
        fairground::{self, ARM, CABINS, FLOOR, HUB},
        game::{EMOTES_FROM, RIDES},
        pastime::{self, MAST, MAST_SECONDS, RING_WIDE, Sport, TARGETS, VAULT},
        world::chunk_of,
    },
};
use bevy::prelude::*;
use oz_core::{model::{BlockModel, Paint}, noise::{hash3, smooth}};
use oz_engine::canvas::{self, AMBER, BLACK, Canvas, DIM, Ink, LINE, PALE, SHADE, fade};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const BAD: Ink = [226, 72, 56, 255];
const GOOD: Ink = [134, 214, 120, 255];
/// Those who play toward the west, and toward the east.
const SIDES: [(&str, Ink); 2] = [("TEAL", [96, 214, 214, 255]), ("CORAL", [240, 120, 92, 255])];
/// Metres from which each of it is drawn.
const WHEEL_SEEN: f32 = 230.0;
const SEEN: f32 = 90.0;
const CROSS_SEEN: f32 = 130.0;

fn b() -> BlockModel { BlockModel::new() }

fn wheel() -> BlockModel {
    let mut m = b().cylinder(Paint::Gold, [0.0; 3], [1.0, 2.6, 1.0]).rotated([90.0, 0.0, 0.0]);
    let parts = CABINS * 4;
    let at = |i: usize, r: f32| { let a = i as f32 / parts as f32 * TAU; Vec2::new(a.sin(), -a.cos()) * r };
    for z in [-0.9_f32, 0.9] {
        for i in 0..parts {
            for (r, thick) in [(ARM, 0.16), (ARM * 0.62, 0.08)] { let (p, q) = (at(i, r), at(i + 1, r)); m = m.segment(Paint::Cream, [p.x, p.y, z], [q.x, q.y, z], thick) }
            // Bulbs, all the way round.
            let p = at(i, ARM + 0.14);
            m = m.shard([Paint::Glow, Paint::Red, Paint::Glow, Paint::Aether][i % 4], [p.x, p.y, z * 1.14], [0.3, 0.3, 0.2]);
            if i % 4 == 0 {
                let p = at(i, ARM);
                m = m.segment(Paint::Coral, [0.0, 0.0, z], [p.x, p.y, z], 0.13);
                for k in 1..5 { let q = at(i, ARM * k as f32 / 5.0); m = m.shard(if k % 2 == 0 { Paint::Glow } else { Paint::Violet }, [q.x, q.y, z * 1.14], [0.16, 0.16, 0.12]) }
            }
        }
    }
    for i in (0..parts).step_by(4) { let p = at(i, ARM); m = m.segment(Paint::Iron, [p.x, p.y, -0.9], [p.x, p.y, 0.9], 0.1) }
    m
}

fn hangs(paint: Paint) -> BlockModel {
    let y = -FLOOR;
    let mut m = b().cube(paint, [0.0, y, 0.0], [1.9, 0.12, 1.3]).cube(paint, [0.0, y + 0.45, 0.56], [1.9, 0.8, 0.08]).cube(paint, [0.0, y + 0.3, -0.6], [1.9, 0.5, 0.08]).cube(Paint::Walnut, [0.0, y + 0.42, 0.3], [1.7, 0.08, 0.5]).cone(paint, [0.0, 0.32, 0.0], [2.3, 0.5, 1.8]).cube(Paint::Glow, [0.0, 0.02, 0.0], [0.3, 0.06, 0.3]);
    for x in [-0.92, 0.92] { m = m.cube(paint, [x, y + 0.35, 0.0], [0.08, 0.6, 1.3]).segment(Paint::Iron, [x, y, 0.0], [x, 0.1, 0.0], 0.06) }
    m
}

fn football() -> BlockModel {
    let d = ROUND * 2.0;
    let mut m = b();
    for turn in [[0.0, 0.0, 0.0], [90.0, 0.0, 0.0], [0.0, 0.0, 90.0]] { m = m.cylinder(Paint::Porcelain, [0.0; 3], [d * 0.72, d * 0.70, d * 0.72]).rotated(turn).cylinder(Paint::Porcelain, [0.0; 3], [d * 0.46, d * 0.90, d * 0.46]).rotated(turn).cylinder(Paint::Dark, [0.0; 3], [d * 0.24, d * 0.965, d * 0.24]).rotated(turn) }
    m
}

/// How many rings ahead are shown, how many arrows lie between two of them, and how far those are over the road (m).
const RINGS_SEEN: usize = 4;
const ARROWS: usize = 4;
const ARROW_OVER: f32 = 0.06;

/// An arrowhead flat on the ground that points to +z.
fn arrow(paint: Paint) -> BlockModel {
    [-1.0_f32, 1.0].into_iter().fold(b(), |m, s| m.cube(paint, [s * 0.36, 0.012 + 0.008 * s, 0.0], [0.24, 0.02, 1.15]).rotated([0.0, -s * 42.0, 0.0]))
}

/// A ring that stands up, one metre wide from its middle; the one that is next is twice as broad.
fn hoop(paint: Paint, next: bool) -> BlockModel {
    let mut m = b();
    if next { for i in 0..28 { let a = i as f32 * TAU / 28.0; m = m.cube(Paint::Glow, [a.sin() * 0.91, a.cos() * 0.91, 0.0], [0.17, 0.035, 0.06]).rotated([0.0, 0.0, -a.to_degrees()]) } }
    for i in 0..28 { let a = i as f32 * TAU / 28.0; m = m.cube(paint, [a.sin(), a.cos(), 0.0], [0.16, 0.05, 0.05]).rotated([0.0, 0.0, -a.to_degrees()]) }
    m
}

fn target(friend: bool) -> BlockModel {
    let stick = b().cube(Paint::Wood, [0.0, -0.8, 0.0], [0.09, 1.1, 0.06]);
    if friend {
        // Somebody's grandmother, with her handbag.
        return stick.cube(Paint::Rose, [0.0, -0.18, 0.0], [0.5, 0.6, 0.08]).cube(Paint::Blush, [0.0, 0.24, 0.0], [0.3, 0.32, 0.08]).cube(Paint::Snow, [0.0, 0.43, 0.0], [0.42, 0.16, 0.1]).cube(Paint::Snow, [0.0, 0.55, 0.0], [0.18, 0.14, 0.1]).cube(Paint::Dark, [-0.075, 0.27, 0.05], [0.11, 0.08, 0.02]).cube(Paint::Dark, [0.075, 0.27, 0.05], [0.11, 0.08, 0.02]).cube(Paint::Walnut, [0.3, -0.3, 0.05], [0.18, 0.16, 0.06]).cube(Paint::Green, [0.0, -0.52, 0.05], [0.46, 0.05, 0.03]);
    }
    let mut m = stick;
    for (p, r) in [(Paint::Carpet, 0.44), (Paint::Porcelain, 0.33), (Paint::Carpet, 0.22), (Paint::Glow, 0.09)] { m = m.cylinder(p, [0.0, 0.0, 0.05 - r * 0.1], [r * 2.0, 0.07, r * 2.0]).rotated([90.0, 0.0, 0.0]) }
    m
}

/// A die with this many eyes on top.
fn die(n: u8) -> BlockModel {
    let mut m = b().cube(Paint::Porcelain, [0.0; 3], [0.16, 0.16, 0.16]);
    let spots: &[(f32, f32)] = match n { 1 => &[(0.0, 0.0)], 2 => &[(-1.0, -1.0), (1.0, 1.0)], 3 => &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)], 4 => &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)], 5 => &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (0.0, 0.0)], _ => &[(-1.0, -1.0), (-1.0, 0.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0)] };
    for (x, z) in spots { m = m.cube(Paint::Dark, [x * 0.045, 0.081, z * 0.045], [0.03, 0.006, 0.03]) }
    m
}

fn vault_door() -> BlockModel {
    let mut m = b().cylinder(Paint::Gunmetal, [0.0; 3], [3.3, 0.34, 3.3]).rotated([90.0, 0.0, 0.0]).cylinder(Paint::Metal, [0.0, 0.0, 0.1], [2.5, 0.3, 2.5]).rotated([90.0, 0.0, 0.0]).cylinder(Paint::Gold, [0.0, 0.0, 0.2], [0.7, 0.3, 0.7]).rotated([90.0, 0.0, 0.0]);
    for i in 0..10 { let a = i as f32 / 10.0 * TAU; m = m.cylinder(Paint::Iron, [a.sin() * 1.45, a.cos() * 1.45, 0.16], [0.16, 0.16, 0.16]).rotated([90.0, 0.0, 0.0]) }
    for i in 0..3 { let a = i as f32 / 3.0 * TAU; m = m.segment(Paint::Gold, [0.0, 0.0, 0.3], [a.sin() * 0.95, a.cos() * 0.95, 0.3], 0.1) }
    m
}
fn hand_wheel() -> BlockModel {
    let mut m = b().cylinder(Paint::Iron, [0.0; 3], [0.16, 0.24, 0.16]).rotated([90.0, 0.0, 0.0]);
    for i in 0..12 { let a = i as f32 * TAU / 12.0; m = m.cube(Paint::Mustard, [a.sin() * 0.42, a.cos() * 0.42, 0.06], [0.25, 0.07, 0.07]).rotated([0.0, 0.0, -a.to_degrees()]) }
    for i in 0..4 { let a = i as f32 * TAU / 4.0; m = m.segment(Paint::Iron, [0.0, 0.0, 0.06], [a.sin() * 0.42, a.cos() * 0.42, 0.06], 0.05) }
    m
}
fn mound() -> BlockModel {
    b().shard(Paint::Burnt, [0.0, 0.02, 0.0], [1.9, 0.5, 1.5]).shard(Paint::Mud, [0.4, 0.05, 0.3], [1.0, 0.4, 0.9]).segment(Paint::Oak, [-0.55, 0.28, -0.45], [0.55, 0.32, 0.45], 0.14).segment(Paint::Oak, [-0.55, 0.32, 0.45], [0.55, 0.28, -0.45], 0.14).cylinder(Paint::Wood, [0.85, 0.7, -0.2], [0.05, 1.4, 0.05]).cube(Paint::Carpet, [1.05, 1.25, -0.2], [0.4, 0.26, 0.02])
}

/// Draws what there is of it round here.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn draw(game: &Game, easel: &mut Easel, meshes: &mut Assets<Mesh>, shines: &mut Vec<Shine>, fx: &mut Fx, doors: &mut std::collections::HashMap<(IVec2, u16), f32>, eye: Vec3, dt: f32, now: f32) {
    let near = |p: Vec3, m: f32| p.distance(eye) < m;

    // ---- The fair ----
    if near(HUB, WHEEL_SEEN) {
        let a = fairground::turned(game.clock);
        easel.put(meshes, key("big wheel"), key("big wheel"), Transform::from_translation(HUB).with_rotation(Quat::from_rotation_z(a)), wheel);
        for n in 0..CABINS {
            let paint = [Paint::Coral, Paint::Teal, Paint::Mustard, Paint::Purple][n % 4];
            let sways = 0.05 * (now * 0.9 + n as f32 * 1.7).sin();
            easel.put(meshes, key(("cabin", n)), key(("cabin", n % 4)), Transform::from_translation(fairground::cabin(n, game.clock)).with_rotation(Quat::from_rotation_z(sways)), move || hangs(paint));
        }
        shines.push(Shine { at: HUB + Vec3::new(a.sin() * 5.0, -a.cos() * 5.0, 2.6), rgb: [1.0, 0.45, 0.6], power: 1.1, reach: 17.0 });
        shines.push(Shine { at: HUB + Vec3::new(-a.sin() * 5.0, a.cos() * 5.0, 2.6), rgb: [1.0, 0.76, 0.42], power: 1.1, reach: 17.0 });
    }
    let ball = &game.ball;
    if near(ball.at, SEEN) {
        let roll = Quat::from_rotation_z(-ball.at.x / ROUND) * Quat::from_rotation_x(ball.at.z / ROUND);
        easel.put(meshes, key("the ball"), key("the ball"), Transform::from_translation(ball.at).with_rotation(roll), football);
        if ball.vel.length() > 9.0 { fx.mote(ball.at, [1.0, 0.9, 0.7], dt * 40.0) }
    }

    // ---- What is going on ----
    if let Some(p) = &game.pastime {
        match p.what {
            Sport::Race => if let Some(e) = p.entrants.iter().find(|e| e.who == game.me && e.time.is_none()) {
                let next = e.score.max(0) as usize;
                // The next one is large and bright, and those after it show where the way bends.
                for k in 0..RINGS_SEEN {
                    let Some((at, way)) = game.ring(next + k) else { continue };
                    let last = next + k + 1 == game.rings.len();
                    let wide = (RING_WIDE - 1.6) * if k == 0 { 1.0 + 0.05 * (now * 5.0).sin() } else { 0.62 };
                    let paint = if last { Paint::Green } else if k == 0 { Paint::Spark } else { Paint::Violet };
                    let up = at + Vec3::Y * (wide * 0.72);
                    easel.light(meshes, key(("ring of a race", next + k)), key(("hoop", paint, k == 0)), Transform { translation: up, rotation: Quat::from_rotation_y(way.x.atan2(way.y)), scale: Vec3::new(wide, wide, 2.0) }, move || hoop(paint, k == 0));
                    if k == 0 { shines.push(Shine { at: at + Vec3::Y * 2.4, rgb: if last { [0.4, 1.0, 0.45] } else { [1.0, 0.7, 0.25] }, power: 1.5, reach: 18.0 }); fx.mote(up, [1.0, 0.8, 0.4], dt * 10.0) }
                }
                // Arrows on the ground from there to there, one after the other lit.
                for k in 0..RINGS_SEEN - 1 {
                    let (Some((b, w)), a) = (game.ring(next + k), if next + k == 0 { Some((p.at, Vec2::ZERO)) } else { game.ring(next + k - 1) }) else { continue };
                    let Some((a, v)) = a else { continue };
                    let far = a.distance(b);
                    for i in 1..=ARROWS {
                        let t = i as f32 / (ARROWS + 1) as f32;
                        // A bend that leaves the one ring as that is turned, and comes into the other as it is.
                        let (t2, t3) = (t * t, t * t * t);
                        let (va, vb) = (Vec3::new(v.x, 0.0, v.y) * far, Vec3::new(w.x, 0.0, w.y) * far);
                        let p = a * (2.0 * t3 - 3.0 * t2 + 1.0) + va * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + vb * (t3 - t2);
                        let d = (a - b) * (6.0 * t2 - 6.0 * t) + va * (3.0 * t2 - 4.0 * t + 1.0) + vb * (3.0 * t2 - 2.0 * t);
                        let y = game.places.support(p.with_y(game.places.ground(p.x, p.z) + 0.3), 0.1, 0.3);
                        let beat = ((now * 1.6 - (k as f32 + t)).rem_euclid(1.0) * 2.0 - 1.0).abs();
                        let lit = if k == 0 { Paint::Spark } else { Paint::Violet };
                        easel.light(meshes, key(("arrow of a race", next + k, i)), key(("arrow", lit)), Transform { translation: p.with_y(y + ARROW_OVER), rotation: Quat::from_rotation_y(d.x.atan2(d.z)), scale: Vec3::new(1.0, 1.0, 1.0) * (0.65 + 0.5 * beat * beat) * if k == 0 { 1.0 } else { 0.75 } }, move || arrow(lit));
                    }
                }
            },
            Sport::Range => for n in (0..TARGETS).filter(|n| p.flat & 1 << n == 0) {
                let Some((at, up, friend)) = pastime::target(p.at, n, p.t) else { continue };
                easel.put(meshes, key(("target", n)), key(("target", friend)), Transform { translation: at, rotation: Quat::from_rotation_x((up - 1.0) * 1.2), scale: Vec3::ONE }, move || target(friend));
            },
            Sport::Mast => {
                let k = (p.t / MAST_SECONDS).clamp(0.0, 1.0);
                let foot = Vec3::new((chunk_of(p.at).x as f32 + 0.5) * 64.0, p.at.y, (chunk_of(p.at).y as f32 + 0.5) * 64.0);
                let up = foot + Vec3::Y * (22.0 * k);
                let hot = if game.mast_held { [0.35, 1.0, 0.85] } else { [1.0, 0.25, 0.15] };
                shines.push(Shine { at: up, rgb: hot, power: 1.7 + 0.5 * (now * 9.0).sin(), reach: 20.0 });
                shines.push(Shine { at: foot + Vec3::Y * 2.5, rgb: [1.0, 0.3, 0.18], power: 0.9 + 0.7 * (now * 4.0).sin(), reach: 24.0 });
                let n = fx.due(dt * 60.0);
                fx.sparks(up, Vec3::Y * 0.6, n, hot, 3.0);
                let paint = if game.mast_held { Paint::Aether } else { Paint::Red };
                for s in 0..4_u8 { let a = f32::from(s) * FRAC_PI_2; let side = Vec3::new(a.cos() - a.sin(), 0.0, a.sin() + a.cos()) * 1.78; easel.light(meshes, key(("mast wakes", s)), key(("cube of", paint)), Transform::from_translation(foot + side + Vec3::Y * 11.0 * k).with_scale(Vec3::new(0.09, (22.0 * k).max(0.1), 0.09)), move || b().cube(paint, [0.0; 3], [1.0; 3])) }
            }
        }
    }

    // ---- What is in the chunks round about ----
    let here = chunk_of(eye);
    for x in -2..=2 { for z in -2..=2 {
        let c = here + IVec2::new(x, z);
        let Some(k) = game.places.made.get(&c) else { continue };
        let wheels: Vec<Vec3> = k.stations.iter().filter(|s| s.0 == Station::Wheel).map(|s| s.1).collect();
        if let [a, d] = wheels[..] && near(a, SEEN) {
            let open = game.opened(c, VAULT);
            let want = f32::from(u8::from(open));
            let slid = doors.entry((c, VAULT)).or_insert(want);
            *slid += (want - *slid) * (1.0 - (-1.6 * dt).exp());
            let mid = (a + d) / 2.0;
            let at = Vec3::new(mid.x + 3.3 * *slid, a.y + 0.42, a.z - 0.16);
            easel.put(meshes, key(("vault", c)), key("vault door"), Transform::from_translation(at).with_rotation(Quat::from_rotation_z(-*slid * 2.0)), vault_door);
            if *slid > 0.05 { shines.push(Shine { at: mid + Vec3::new(0.0, 0.6, 0.5), rgb: [1.0, 0.78, 0.36], power: 1.3 * *slid, reach: 9.0 }); if *slid < 0.95 { fx.dust(at - Vec3::Y * 1.6, 0.2, dt * 30.0) } }
            for (n, w) in wheels.iter().enumerate() {
                let turned = game.wheels.iter().find(|t| t.0.distance(*w) < 1.0);
                let a = doors.entry((c, VAULT + 10 + n as u16)).or_insert(0.0);
                *a += (f32::from(u8::from(turned.is_some() || open)) * 4.5 - *a) * (1.0 - (-6.0 * dt).exp());
                easel.put(meshes, key(("vault wheel", c, n)), key("hand wheel"), Transform::from_translation(*w).with_rotation(Quat::from_rotation_z(*a)), hand_wheel);
                if turned.is_some() || open { shines.push(Shine { at: *w + Vec3::new(0.0, 0.9, 0.6), rgb: [0.4, 1.0, 0.4], power: 1.0, reach: 7.0 }) }
            }
        }
        if let Some((_, at)) = k.stations.iter().find(|s| s.0 == Station::Mast) && game.opened(c, MAST) {
            // It is awake: a line of light, for whoever looks for it.
            let mid = Vec3::new((c.x as f32 + 0.5) * 64.0, at.y, (c.y as f32 + 0.5) * 64.0);
            easel.light(meshes, key(("mast is awake", c)), key(("cube of", Paint::Aether)), Transform::from_translation(mid + Vec3::Y * 55.0).with_scale(Vec3::new(0.14, 50.0, 0.14)), || b().cube(Paint::Aether, [0.0; 3], [1.0; 3]));
            shines.push(Shine { at: mid + Vec3::Y * 24.0, rgb: [0.35, 0.95, 0.9], power: 1.6, reach: 30.0 });
        }
    } }
    for (n, at) in game.hoards.iter().enumerate().filter(|(_, h)| near(**h, CROSS_SEEN)) {
        easel.put(meshes, key(("hoard", n)), key("hoard"), Transform::from_translation(*at), mound);
        fx.mote(*at + Vec3::Y * 0.7, [1.0, 0.78, 0.3], dt * 5.0);
        shines.push(Shine { at: *at + Vec3::Y * 1.0, rgb: [1.0, 0.74, 0.32], power: 0.45 + 0.12 * (now * 2.0).sin(), reach: 7.0 });
    }

    // ---- Dice ----
    if let Some(p) = game.pot.as_ref().filter(|p| near(p.at, 40.0)) {
        for n in 0..p.who.len() { for k in 0..3 { easel.light(meshes, key(("stake", n, k)), key("token"), Transform::from_translation(p.at + Vec3::new(0.12 * (n as f32 - 1.5), -0.07 + 0.03 * k as f32, 0.02 * k as f32)), || b().cylinder(Paint::Gold, [0.0; 3], [0.11, 0.025, 0.11])) } }
    }
    if let Some((r, t)) = game.rolled.as_ref().filter(|r| near(r.0.at, 40.0)) {
        for (n, (_, two)) in r.throws.iter().enumerate() {
            let a = n as f32 / r.throws.len() as f32 * TAU + 0.6;
            for (k, eyes) in two.iter().enumerate() {
                let fall = (t * 1.7 - k as f32 * 0.14).clamp(0.0, 1.0);
                let lies = Vec3::new(a.cos() * 0.38 + k as f32 * 0.17 - 0.08, 0.0, a.sin() * 0.38 + k as f32 * 0.05);
                let at = r.at + lies * (0.3 + 0.7 * fall) + Vec3::Y * (-0.02 + 0.75 * (1.0 - fall) * (fall * 9.0).cos().abs());
                let spin = (1.0 - fall) * 14.0;
                let eyes = *eyes;
                easel.put(meshes, key(("die", n, k)), key(("die", eyes)), Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::YXZ, a + spin, spin * 0.8, spin * 0.6)), move || die(eyes));
            }
        }
    }
}

/// How somebody stands who does one of [`crate::sim::game::EMOTES`].
pub fn emote_stance(doing: u8, t: f32) -> Stance {
    let b = rig::bones();
    let m = Moves::stands(&poses::EASY, t);
    let mut s = poses::carries(&m);
    poses::stands_on(b, &mut s, &m.soles);
    let on = smooth((t * 3.0).min(1.0));
    // A palm on the way from where it hangs to where it is wanted.
    let hand = |s: &mut Stance, limb: Limb, to: Vec3, elbow: Vec3, on: f32| {
        let from = rig::end(b, s, limb).0;
        poses::palm_on(b, s, limb, from.lerp(to, on), elbow, Vec3::Y, on);
    };
    let (left, right) = (Vec3::new(-1.0, -0.5, 0.2), Vec3::new(1.0, -0.5, 0.2));
    // From the middle of the chest, and from that of the face.
    let chest = |s: &Stance, p: [f32; 3]| { let (at, q) = b.at(s, CHEST); at + q * Vec3::from_array(p) };
    let face = |s: &Stance, p: [f32; 3]| { let (at, q) = b.at(s, HEAD); at + q * Vec3::from_array(p) };
    match doing - EMOTES_FROM {
        // The elbow stays where it is; the hand goes to and fro over it.
        0 => { let a = 0.42 * (t * 9.0).sin(); s.turns[HEAD] = bend(0.05, 0.0, 0.08 * on); hand(&mut s, Limb::HandR, Vec3::new(0.44 + 0.26 * a.sin(), 1.50 + 0.28 * a.cos(), -0.16), Vec3::new(1.0, -0.8, 0.0), on) }
        1 => {
            // One arm up and then the other, a knee with it, and every fourth bar once round.
            let beat = t * 2.1 * TAU / 2.0;
            let (a, h) = (beat.sin(), (beat * 2.0).sin());
            let bar = (t * 0.26).fract();
            let turned = if bar > 0.75 { smooth((bar - 0.75) * 4.0) * TAU } else { 0.0 };
            s = poses::carries(&m);
            s.up.y -= (0.05 + 0.045 * h) * on;
            s.up.x += 0.05 * a * on;
            s.turns[HIPS] = bend(0.0, turned + 0.22 * a * on, 0.06 * a * on);
            s.turns[CHEST] = bend(-0.04 * on, 0.25 * a * on, 0.10 * a * on);
            s.turns[HEAD] = bend(0.10 * h * on, -0.25 * a * on, 0.0);
            let round = Quat::from_rotation_y(turned);
            let soles = m.soles.map(|o| { let up = (-a * o.at.x.signum()).max(0.0) * on; poses::Sole { at: round * (o.at + Vec3::new(0.0, 0.17 * up, -0.10 * up)), yaw: turned, tip: 0.45 * up, bears: 1.0 - up, ..o } });
            poses::stands_on(b, &mut s, &soles);
            for (limb, side) in [(Limb::HandL, -1.0_f32), (Limb::HandR, 1.0)] {
                let up = 0.5 + 0.5 * a * side;
                let to = chest(&s, [side * (0.34 + 0.06 * up), 0.12 + 0.66 * up, -0.32 + 0.10 * up]);
                hand(&mut s, limb, to, round * Vec3::new(side, -0.45, 0.1), on);
            }
        }
        2 => {
            // Legs crossed, hands on the knees.
            s.up = Vec3::new(0.0, -0.82 * on, 0.10 * on);
            s.turns[HIPS] = bend(-0.06 * on, 0.0, 0.0);
            s.turns[CHEST] = bend(-0.05 * on + 0.01 * (t * 1.6).sin(), 0.0, 0.0);
            s.turns[HEAD] = bend(0.05 * (t * 0.7).sin(), 0.2 * (t * 0.4).sin(), 0.0);
            for (limb, side) in [(Limb::FootL, -1.0_f32), (Limb::FootR, 1.0)] {
                let to = Vec3::new(0.115 * side, 0.07, 0.0).lerp(Vec3::new(-0.13 * side, 0.085 + 0.02 * side, -0.36 - 0.05 * side), on);
                rig::plant(b, &mut s, limb, to, Quat::from_rotation_y(0.9 * side * on) * Quat::from_rotation_z(0.9 * side * on), Vec3::new(side * (0.1 + 1.6 * on), 0.35, -1.0));
            }
            for (limb, side) in [(Limb::HandL, -1.0_f32), (Limb::HandR, 1.0)] { let knee = b.at(&s, if side < 0.0 { SHIN_L } else { SHIN_R }).0; hand(&mut s, limb, knee + Vec3::new(-0.03 * side, 0.09, 0.05), Vec3::new(side, -0.4, 0.5), on) }
        }
        3 => { s.turns[CHEST] = bend(0.0, 0.22 * on, 0.0); let to = Vec3::new(0.20, 1.96 + 0.02 * (t * 6.0).sin(), -0.28); hand(&mut s, Limb::HandR, to, right, on) }
        4 => {
            let apart = 0.03 + 0.15 * (t * 15.0 * 0.5).sin().abs();
            s.turns[HEAD] = bend(-0.04, 0.0, 0.0);
            for (limb, side, elbow) in [(Limb::HandL, -1.0_f32, left), (Limb::HandR, 1.0, right)] { let to = chest(&s, [side * apart, 0.30, -0.36]); hand(&mut s, limb, to, elbow, on) }
        }
        5 => {
            // One arm before the belly, the other one out to the side.
            let k = smooth((t / 2.4 * PI).sin().max(0.0));
            s = poses::carries(&m);
            s.turns[HIPS] = bend(-0.35 * k, 0.0, 0.0);
            s.turns[CHEST] = bend(-0.60 * k, 0.0, 0.0);
            s.turns[HEAD] = bend(-0.25 * k, 0.0, 0.0);
            s.up += Vec3::new(0.0, -0.03, 0.12) * k;
            poses::stands_on(b, &mut s, &m.soles);
            let to = chest(&s, [-0.02, 0.10, -0.23]);
            hand(&mut s, Limb::HandR, to, Vec3::new(1.4, -0.3, 0.2), k);
            let to = chest(&s, [-0.62, 0.16, 0.18]);
            hand(&mut s, Limb::HandL, to, Vec3::new(-0.6, 0.2, 1.0), k);
        }
        6 => { let to = face(&s, [0.135, 0.215, -0.13]); hand(&mut s, Limb::HandR, to, Vec3::new(1.4, -0.35, 0.1), on) }
        7 => {
            // Up and down, both arms over the head.
            let j = (t * 6.0).sin();
            let (up, down) = (j.max(0.0) * on, (-j).max(0.0) * on);
            s = poses::carries(&m);
            s.up.y += 0.16 * up - 0.12 * down;
            s.turns[HEAD] = bend(0.22 * on, 0.0, 0.0);
            let soles = m.soles.map(|o| poses::Sole { at: o.at + Vec3::Y * 0.13 * up, tip: 0.5 * up, bears: 1.0 - up, ..o });
            poses::stands_on(b, &mut s, &soles);
            for (limb, side) in [(Limb::HandL, -1.0_f32), (Limb::HandR, 1.0)] { let to = chest(&s, [side * 0.33, 0.80 + 0.10 * up, -0.12]); hand(&mut s, limb, to, Vec3::new(side, -0.3, 0.0), on) }
        }
        RIDES => return bodies::sits(),
        _ => {}
    }
    s
}

/// Two dice, flat, for the screen.
fn flat_die(c: &mut Canvas, x: i32, y: i32, n: u8, lit: bool) {
    c.rect(x - 1, y - 1, 20, 20, if lit { AMBER } else { LINE });
    c.rect(x, y, 18, 18, [232, 226, 210, 255]);
    let at: &[(i32, i32)] = match n { 1 => &[(1, 1)], 2 => &[(0, 0), (2, 2)], 3 => &[(0, 0), (1, 1), (2, 2)], 4 => &[(0, 0), (2, 0), (0, 2), (2, 2)], 5 => &[(0, 0), (2, 0), (1, 1), (0, 2), (2, 2)], _ => &[(0, 0), (2, 0), (0, 1), (2, 1), (0, 2), (2, 2)] };
    for (i, j) in at { c.rect(x + 3 + i * 5, y + 3 + j * 5, 3, 3, [30, 26, 34, 255]) }
}

/// What the top and the middle of the screen say of it.
pub fn hud(c: &mut Canvas, g: &Game, (mx, my): (i32, i32), now: f32) {
    let me = g.hero.at;
    if let Some(p) = &g.pastime {
        let (big, small, ink) = match p.what {
            _ if p.t < 0.0 => (format!("{:.0}", (-p.t).ceil()), match p.what { Sport::Race => "GET READY", Sport::Range => "GET READY", Sport::Mast => "IT WAKES" }.to_string(), AMBER),
            Sport::Race => {
                let e = p.entrants.iter().find(|e| e.who == g.me);
                match e { Some(e) if e.time.is_none() => (format!("{:.1}", p.t), format!("RING {} OF {}", e.score + 1, g.rings.len()), PALE), Some(e) => (format!("{:.1}", e.time.unwrap_or(0.0)), "WAITING FOR THE OTHERS".into(), GOOD), None => (format!("{:.1}", p.t), "THERE IS A RACE ON".into(), DIM) }
            }
            Sport::Range => (format!("{}", p.entrants.iter().map(|e| e.score).sum::<i16>()), "HITS   GRANDMOTHER TAKES THREE AWAY".into(), AMBER),
            Sport::Mast => (if g.mast_held { "HOLD THE MAST".into() } else { "BACK TO THE MAST".into() }, String::new(), if g.mast_held { AMBER } else if (now * 5.0).fract() < 0.5 { BAD } else { PALE }),
        };
        if p.at.distance(me) < 120.0 || p.entrants.iter().any(|e| e.who == g.me && p.what == Sport::Race) {
            c.centred(mx, 40, if p.t < 0.0 { 3 } else { 2 }, ink, &big);
            c.centred(mx, if p.t < 0.0 { 66 } else { 58 }, 1, DIM, &small);
            if p.what == Sport::Mast && p.t > 0.0 { c.bar(mx - 90, 60, 180, 5, p.t / MAST_SECONDS, if g.mast_held { [90, 230, 210, 255] } else { BAD }) }
            // Who is where, when there are several.
            if p.entrants.len() > 1 && p.what != Sport::Mast {
                let mut all: Vec<_> = p.entrants.iter().collect();
                all.sort_by(|a, b| b.score.cmp(&a.score).then(a.time.unwrap_or(1e9).total_cmp(&b.time.unwrap_or(1e9))));
                for (n, e) in all.iter().enumerate() {
                    let y = 72 + n as i32 * 11;
                    c.text(mx - 60, y, 1, super::chart::ink(super::chart::paint_of(g, e.who)), &g.name_of(e.who));
                    c.right(mx + 60, y, 1, PALE, &e.time.map_or(e.score.to_string(), |t| format!("{t:.1}")));
                }
            }
        }
    } else if me.distance(ball::MIDDLE) < 24.0 && (g.ball.score != [0, 0] || g.ball.vel != Vec3::ZERO) {
        let s = g.ball.score;
        c.centred(mx, 40, 2, PALE, &format!("{} : {}", s[0], s[1]));
        c.right(mx - 34, 44, 1, SIDES[0].1, SIDES[0].0);
        c.text(mx + 34, 44, 1, SIDES[1].1, SIDES[1].0);
    }
    if let Some(w) = g.wheels.iter().find(|w| w.0.distance(me) < 40.0) {
        c.centred(mx, my - 58, 1, AMBER, "THE OTHER WHEEL!");
        c.bar(mx - 40, my - 46, 80, 4, w.1 / if g.mates.is_empty() { pastime::WHEEL_ALONE } else { 2.5 }, GOOD);
    }
    if let Some(p) = g.pot.as_ref().filter(|p| p.at.distance(me) < 12.0) {
        c.centred(mx - 170, my - 12, 1, AMBER, &format!("{} IN THE POT", p.who.len() as u16 * pastime::STAKE));
        c.centred(mx - 170, my, 1, DIM, &format!("THEY FALL IN {:.0}", p.left.max(0.0).ceil()));
    }
    if let Some((r, t)) = g.rolled.as_ref().filter(|r| r.0.at.distance(me) < 12.0) {
        let k = (5.0 - t).min(1.0);
        let still = *t > 0.75;
        // Beside what one looks at, clear of what is said below it.
        let mid = mx - 170;
        for (n, (who, two)) in r.throws.iter().enumerate() {
            let y = my + 16 + n as i32 * 24;
            let won = still && *who == r.winner;
            c.rect(mid - 92, y - 3, 184, 24, fade(BLACK, 0.55 * k));
            c.text(mid - 84, y + 6, 1, if won { AMBER } else { PALE }, &who.map_or("THE DEALER".to_string(), |w| g.name_of(w)));
            for (i, eyes) in two.iter().enumerate() { let shows = if still { *eyes } else { 1 + (hash3((now * 18.0) as i32, n as i32, i as i32) * 5.99) as u8 }; flat_die(c, mid + 26 + i as i32 * 24, y, shows, won) }
            if won { c.right(mid + 84, y + 6, 1, AMBER, "*") }
        }
    }
}

/// The list of the day, from the right edge down. Gives back where it ends.
pub fn today(c: &mut Canvas, g: &Game, right: i32, y: i32, whole: bool) -> i32 {
    let all = g.todays();
    let done = all.iter().filter(|d| d.2 >= d.1).count();
    let streak = if g.today.day == g.day() + 1 { g.today.streak } else { 0 };
    let mut lines = vec![(if done == 3 { GOOD } else { AMBER }, format!("TODAY  {done} OF 3{}", if streak > 0 { format!("   {streak} IN A ROW") } else { String::new() }))];
    for (what, many, n) in all.iter().filter(|d| whole || d.2 < d.1) {
        let words = what.words(*many);
        lines.push((if n >= many { GOOD } else { DIM }, if n >= many { format!("{words}   DONE") } else if *many > 1 { format!("{words}   {n}") } else { words }));
    }
    super::hud::beside(c, right, y, &lines);
    y + lines.len() as i32 * 10 + 7
}

/// The wheel of words, or that of gestures.
pub fn choice(c: &mut Canvas, (mx, my): (i32, i32), names: &[&str], on: Option<u8>, hint: &str) {
    let r = 74.0;
    c.disc(mx, my, 24, SHADE);
    for (n, s) in names.iter().enumerate() {
        let a = n as f32 / names.len() as f32 * TAU;
        let (x, y) = (mx + (a.sin() * r * 1.5) as i32, my - (a.cos() * r) as i32);
        let on = on == Some(n as u8);
        let wide = canvas::width(s) + 12;
        c.plate(x - wide / 2, y - 7, wide, 15, if on { [88, 62, 30, 245] } else { SHADE }, if on { AMBER } else { LINE });
        c.centred(x, y - 3, 1, if on { PALE } else { DIM }, s);
    }
    let wide = canvas::width(hint) + 10;
    c.rect(mx - wide / 2, my + 90, wide, 13, fade(BLACK, 0.6));
    c.centred(mx, my + 93, 1, PALE, hint);
}
