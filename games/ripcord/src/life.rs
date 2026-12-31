//! What goes on in the town whoever plays: passers-by, people at café tables and around fires,
//! what they wear and carry, trams, pigeons, cats, parcels in the air, steam. Nothing here
//! changes a battle, so nothing of it is ever sent to anybody.

use crate::{
    build::{GREEN, RAIL_FAR, RAIL_HIGH},
    city::{self, CITY, HIDDEN, Prop, TOWN, outward},
    folk::{self, Side},
};
use bevy::math::Vec3Swizzles;
use oz_arcade::{easel::{Surface, around}, prelude::*, robot::Stance, sparks::Spark};
use oz_core::rng::Rng;
use std::{f32::consts::{PI, TAU}, sync::LazyLock};

const WARM: Vec3 = Vec3::new(1.0, 0.62, 0.28);

/// What somebody has on their head or around their neck.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wear {
    #[default]
    Nothing,
    Cap,
    Bowler,
    Scarf,
    Hood,
    /// OVERWIND's people: a tie, and a light at the ear.
    Suit,
    Crown,
    Straw,
}
impl Wear {
    pub fn shape(self) -> Option<&'static str> {
        [None, Some("cap"), Some("bowler"), Some("scarf"), Some("hood"), Some("suit"), Some("crown"), Some("straw")][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Holds {
    #[default]
    Nothing,
    Cup,
    Bag,
    Case,
    Broom,
}

/// Somebody to be drawn.
pub struct Body {
    pub at: Vec3,
    pub yaw: f32,
    pub pose: Stance,
    pub hue: Vec3,
    pub wear: Wear,
    pub holds: Holds,
}

/// What one of the folk wears.
pub fn dress(n: u8) -> Wear {
    match folk::side(n) {
        Side::Corpo => Wear::Suit,
        Side::Alley => Wear::Hood,
        Side::Cord => Wear::Crown,
        Side::Below if folk::champion(n) => Wear::Crown,
        Side::Below if folk::district(n) == folk::DISTRICTS => [Wear::Straw, Wear::Hood][n as usize % 2],
        Side::Below => [Wear::Bowler, Wear::Scarf][n as usize % 2],
        Side::Street if folk::champion(n) => Wear::Crown,
        Side::Street => [Wear::Cap, Wear::Nothing, Wear::Scarf, Wear::Bowler, Wear::Nothing, Wear::Straw][n as usize * 5 % 6],
    }
}

/// Sitting on something knee high.
pub fn sits(t: f32, sips: bool) -> Stance {
    let lift = if sips { ((t * 0.55).sin() * 2.4 - 1.3).clamp(0.0, 1.0) } else { 0.0 };
    Stance {
        hip: 0.60,
        lean: 0.05 + (t * 0.7).sin() * 0.03,
        twist: (t * 0.31).sin() * 0.2,
        legs: [(1.5, -1.45), (1.42, -1.5)],
        arms: [(0.75, 0.1, 0.8), (0.75 + lift * 0.55, 0.12, 0.8 + lift * 0.9)],
        nod: 0.1 + (t * 0.9).sin() * 0.08 - lift * 0.15,
        ..default()
    }
}
/// Talking with both hands.
fn talks(t: f32) -> Stance {
    Stance { arms: [(0.6 + (t * 2.6).sin() * 0.4, 0.2, 1.0 + (t * 3.7).sin() * 0.4), (0.5 + (t * 2.1 + 1.0).sin() * 0.4, 0.2, 1.1)], nod: (t * 3.3).sin() * 0.08, twist: (t * 1.3).sin() * 0.12, ..default() }
}
fn warms(t: f32) -> Stance {
    Stance { lean: -0.10, arms: [(1.25 + (t * 2.0).sin() * 0.05, 0.0, 0.25); 2], nod: 0.25, ..default() }
}
fn sweeps(t: f32) -> Stance {
    let k = (t * 2.4).sin();
    Stance { lean: -0.22, twist: k * 0.35, arms: [(0.9 + k * 0.2, 0.0, 0.7), (0.7 + k * 0.2, -0.1, 0.4)], nod: 0.35, legs: [(0.15, -0.1), (-0.15, -0.1)], ..default() }
}

/// Somebody who has settled down for the evening.
struct Settled {
    at: Vec2,
    yaw: f32,
    hue: Vec3,
    wear: Wear,
    does: Doing,
    seed: f32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Doing {
    Sips,
    Sits,
    Warms,
    Sells,
    Sweeps,
    Talks,
}

/// Robots of the street are painted in quiet colors, so players and folk stand out.
fn paint(rng: &mut Rng) -> Vec3 {
    let c = [Vec3::new(0.42, 0.36, 0.30), Vec3::new(0.24, 0.30, 0.36), Vec3::new(0.36, 0.22, 0.18), Vec3::new(0.26, 0.32, 0.22), Vec3::new(0.40, 0.33, 0.18), Vec3::new(0.32, 0.26, 0.36), Vec3::new(0.46, 0.44, 0.42), Vec3::new(0.18, 0.28, 0.30)][rng.below(8)];
    c * rng.range(0.8, 1.2)
}
fn hat(rng: &mut Rng) -> Wear {
    [Wear::Nothing, Wear::Cap, Wear::Bowler, Wear::Scarf, Wear::Straw, Wear::Nothing, Wear::Scarf][rng.below(7)]
}

static SETTLED: LazyLock<Vec<Settled>> = LazyLock::new(|| {
    let mut rng = Rng::new(77);
    let mut out = Vec::new();
    for (what, at, yaw) in &CITY.props {
        let mut put = |off: Vec2, turn: f32, does: Doing, rng: &mut Rng| {
            out.push(Settled { at: *at + outward(off, *yaw), yaw: yaw + turn, hue: paint(rng), wear: hat(rng), does, seed: rng.range(0.0, 60.0) });
        };
        match what {
            Prop::Table => {
                let n = rng.below(4);
                if n > 0 { put(Vec2::new(0.78, 0.0), PI * 0.5, Doing::Sips, &mut rng) }
                if n > 1 { put(Vec2::new(-0.78, 0.0), -PI * 0.5, Doing::Sips, &mut rng) }
            }
            Prop::Bench => {
                if rng.chance(0.45) { put(Vec2::new(-0.4, 0.02), PI, Doing::Sits, &mut rng) }
                if rng.chance(0.3) { put(Vec2::new(0.4, 0.02), PI, Doing::Sits, &mut rng) }
            }
            Prop::Barrel => {
                for k in 0..2 + rng.below(2) {
                    let a = k as f32 * 2.0 + rng.range(-0.3, 0.3);
                    let d = Vec2::from_angle(a) * 0.95;
                    put(d, city::heading(-d), Doing::Warms, &mut rng);
                }
            }
            Prop::Stall => put(Vec2::new(rng.range(-0.6, 0.6), -0.62), PI, Doing::Sells, &mut rng),
            Prop::Planter if rng.chance(0.12) => put(Vec2::new(0.3, 1.0), 0.6, Doing::Sweeps, &mut rng),
            Prop::Vending if rng.chance(0.4) => {
                put(Vec2::new(-0.5, 1.9), -PI * 0.5 - 0.2, Doing::Talks, &mut rng);
                put(Vec2::new(0.6, 1.9), PI * 0.5 + 0.2, Doing::Talks, &mut rng);
            }
            _ => {}
        }
    }
    out
});

/// What a passer-by looks like: hue, hat and what they carry.
fn looks(n: usize) -> (Vec3, Wear, Holds) {
    let mut rng = Rng::new(n as u64 * 977 + 5);
    (paint(&mut rng), hat(&mut rng), [Holds::Nothing, Holds::Bag, Holds::Nothing, Holds::Cup, Holds::Case, Holds::Nothing][rng.below(6)])
}

/// Everybody near who only lives here.
pub fn people(out: &mut Vec<Body>, t: f32, clock: f32, from: Vec3, sight: f32) {
    for n in 0..folk::PASSERS {
        let p = folk::passer(n, t);
        let at = p.at.extend(0.0).xzy();
        if at.distance(from) > sight {
            continue;
        }
        let (hue, wear, holds) = looks(n);
        let pose = if p.pace > 0.0 { Stance::run(p.stride, 0.42) } else if folk::chat(n, t).is_some() { talks(clock + n as f32) } else { Stance { nod: (clock * 0.7 + n as f32).sin() * 0.12, twist: (clock * 0.4 + n as f32).sin() * 0.25, ..default() } };
        out.push(Body { at, yaw: p.yaw, pose, hue, wear, holds });
    }
    for s in SETTLED.iter() {
        let at = s.at.extend(0.0).xzy();
        if at.distance(from) > sight {
            continue;
        }
        let k = clock + s.seed;
        let (pose, holds) = match s.does {
            Doing::Sips => (sits(k, true), Holds::Cup),
            Doing::Sits => (sits(k, false), Holds::Nothing),
            Doing::Warms => (warms(k), Holds::Nothing),
            Doing::Sells => (if (k * 0.2).fract() < 0.4 { Stance::wave(k) } else { talks(k * 0.7) }, Holds::Nothing),
            Doing::Sweeps => (sweeps(k), Holds::Broom),
            Doing::Talks => (if ((k * 0.17).fract() < 0.5) == (s.seed as i32 % 2 == 0) { talks(k) } else { Stance { nod: 0.08 + (k * 1.7).sin() * 0.06, ..default() } }, Holds::Nothing),
        };
        out.push(Body { at, yaw: s.yaw, pose, hue: s.hue, wear: s.wear, holds });
    }
}

/// Everything else that lives and moves.
#[derive(Default)]
pub struct Life {
    /// Seconds since each flock of pigeons took fright, or none.
    fright: Vec<Option<f32>>,
    /// What could be heard this frame, and where.
    pub sounds: Vec<(Noise, Vec3)>,
}

/// What the town sounds like, close to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noise {
    Flap,
    Cup,
    Crackle,
    Tram,
    Talk,
}

/// Birds in one flock, and how long they stay away.
const FLOCK: usize = 8;
const AWAY: f32 = 11.0;
/// A passing tram is heard in stretches of so many seconds.
const TRAM_HEARD: f32 = 2.9;

impl Life {
    pub fn draw(&mut self, easel: &mut Easel, sparks: &mut Sparks, t: f32, clock: f32, from: Vec3, near: &[Vec3], dt: f32) {
        self.sounds.clear();
        self.pigeons(easel, clock, from, near, dt);
        // ---- Trams on the line around the town: two cars each, opposite one another.
        for n in 0..2 {
            for car in 0..2 {
                let a = t * 9.0 / RAIL_FAR + n as f32 * PI - car as f32 * 7.9 / RAIL_FAR;
                let d = Vec2::from_angle(a);
                let at = Vec3::new(d.x * RAIL_FAR, RAIL_HIGH, d.y * RAIL_FAR);
                easel.put("tram", Transform::from_translation(at).with_rotation(Quat::from_rotation_y(city::yaw_of(d.perp()))), Paint::Own);
                if car == 0 && at.distance(from) < 45.0 && ((clock - dt) / TRAM_HEARD).floor() != (clock / TRAM_HEARD).floor() {
                    self.sounds.push((Noise::Tram, at));
                }
                if car == 0 && at.distance(from) < 50.0 {
                    easel.lamp(at + Vec3::Y * 0.8 + d.perp().extend(0.0).xzy() * 5.0, Vec3::new(1.0, 0.9, 0.7), 900.0, 18.0);
                }
            }
        }
        // ---- Parcels in the air.
        for n in 0..7 {
            let mut rng = Rng::new(n + 900);
            let (mid, wide) = (Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(10.0, 60.0), Vec2::new(rng.range(20.0, 50.0), rng.range(20.0, 50.0)));
            let a = t * rng.range(3.5, 6.0) / wide.x + n as f32;
            let at = Vec3::new(mid.x + a.cos() * wide.x, rng.range(9.0, 14.0) + (clock * 1.3 + n as f32).sin() * 0.3, mid.y + (a * 1.0).sin() * wide.y);
            if at.distance(from) < 70.0 {
                let way = Vec2::new(-a.sin() * wide.x, a.cos() * wide.y);
                easel.put("drone", Transform::from_translation(at).with_rotation(Quat::from_rotation_y(city::heading(way)) * Quat::from_rotation_x(-0.15)), Paint::Own);
            }
        }
        // ---- Cats keep the hidden courts, and know it.
        for site in HIDDEN..TOWN {
            let a = site as f32 * 2.4;
            let at = CITY.bump(CITY.dishes[site] + Vec2::from_angle(a) * (city::room(site) - 0.8), 0.0);
            let p = at.extend(0.0).xzy();
            if p.distance(from) < 40.0 {
                // It looks at whoever is there.
                let look = city::heading(from.xz() - at);
                easel.put("cat", Transform::from_translation(p).with_rotation(Quat::from_rotation_y(look)).with_scale(Vec3::new(1.0, 1.0 + (clock * 2.0).sin() * 0.015, 1.0)), Paint::Own);
            }
        }
        // ---- Steam, smoke and sparks.
        for (n, (what, at, _)) in CITY.props.iter().enumerate() {
            let p = at.extend(0.0).xzy();
            if p.distance(from) > 30.0 {
                continue;
            }
            match what {
                Prop::Barrel => {
                    if p.distance(from) < 14.0 && sparks.rng.chance((dt * 2.2).min(1.0)) {
                        self.sounds.push((Noise::Crackle, p));
                    }
                    if sparks.rng.chance((dt * 26.0).min(1.0)) {
                        let off = sparks.way() * Vec3::new(0.2, 0.0, 0.2);
                        let up = sparks.rng.range(0.7, 1.7);
                        sparks.add(Spark { at: p + Vec3::Y * 0.88 + off, vel: Vec3::Y * up, color: Vec3::new(1.0, 0.36, 0.07) * 1.4, size: 0.11, life: 0.5, ..default() });
                    }
                    easel.lamp(p + Vec3::Y * 1.3, Vec3::new(1.0, 0.45, 0.15), 260.0 * (1.0 + (clock * 11.0 + n as f32).sin() * 0.12 + (clock * 17.0).sin() * 0.08), 8.0);
                }
                Prop::Table if p.distance(from) < 16.0 && sparks.rng.chance((dt * 0.5).min(1.0)) => self.sounds.push((if sparks.rng.chance(0.6) { Noise::Cup } else { Noise::Talk }, p)),
                Prop::Table if sparks.rng.chance((dt * 1.6).min(1.0)) => sparks.puff(p + Vec3::new(0.12, 0.95, 0.1), Vec3::splat(0.10), 1, 0.06),
                _ => {}
            }
        }
        for (n, street) in CITY.streets.iter().enumerate() {
            // A grating every so often lets off what the town below breathes out.
            let s = 14.0 + (n * 7) as f32 % 11.0;
            if street.half < 2.0 || s > street.long() - 8.0 {
                continue;
            }
            let (at, way) = street.along(s);
            let p = (at + way.perp() * street.half * 0.75).extend(0.1).xzy();
            if p.distance(from) < 34.0 && sparks.rng.chance((dt * 7.0).min(1.0)) {
                sparks.puff(p, Vec3::splat(0.085), 1, 0.5);
            }
        }
        // Moths of light over the greens and in the courts.
        for site in 7..TOWN {
            let c = CITY.dishes[site].extend(1.2).xzy();
            if site != city::TOWER_SITE && c.distance(from) < 34.0 && sparks.rng.chance((dt * 5.0).min(1.0)) {
                let off = sparks.way() * Vec3::new(8.0, 1.0, 8.0);
                let vel = sparks.way() * 0.35;
                sparks.add(Spark { at: c + off, vel, color: if site >= HIDDEN { GREEN } else { WARM } * 0.8, size: 0.03, life: 2.5, ..default() });
            }
        }
    }

    fn pigeons(&mut self, easel: &mut Easel, clock: f32, from: Vec3, near: &[Vec3], dt: f32) {
        // One flock to a square, and some along the canal.
        let spots = (0..HIDDEN).map(|s| CITY.dishes[s] + Vec2::from_angle(s as f32 * 1.9 + 0.5) * (city::room(s) - 1.6)).chain((1..6).map(|k| { let c = &CITY.canal; let (p, w) = c.along(c.long() * k as f32 / 6.0); p + w.perp() * (city::CANAL + 1.6) }));
        for (n, at) in spots.enumerate() {
            if self.fright.len() <= n {
                self.fright.push(None);
            }
            let c = at.extend(0.0).xzy();
            if c.distance(from) > 60.0 {
                self.fright[n] = None;
                continue;
            }
            let fright = &mut self.fright[n];
            match fright {
                Some(k) => {
                    *k += dt;
                    if *k > AWAY {
                        *fright = None;
                    }
                }
                None if near.iter().any(|p| p.distance(c) < 3.2) => {
                    *fright = Some(0.0);
                    self.sounds.push((Noise::Flap, c));
                }
                None => {}
            }
            for k in 0..FLOCK {
                let mut rng = Rng::new((n * 31 + k) as u64);
                let home = CITY.bump(at + Vec2::new(rng.range(-1.5, 1.5), rng.range(-1.5, 1.5)), 0.0).extend(0.09).xzy();
                let (turn, late) = (rng.range(0.0, TAU), rng.range(0.0, 0.35));
                let fly = fright.map_or(0.0, |f| ((f - late) / (AWAY - 0.8)).clamp(0.0, 1.0));
                if fly <= 0.0 || fly >= 1.0 {
                    // Pecking about.
                    let peck = ((clock * 1.7 + turn * 3.0).sin() * 4.0 - 3.0).clamp(0.0, 1.0);
                    let yaw = turn + (clock * 0.3 + turn).sin() * 1.5;
                    easel.put("pigeon", Transform::from_translation(home).with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-peck * 0.6)), Paint::Own);
                    continue;
                }
                // Up, a round over the roofs, and down again.
                let a = turn * 0.12 + fly * TAU;
                let rise = (fly * PI).sin();
                let far = rise * 9.0;
                let pos = home + Vec3::new(a.cos() * far, rise.sqrt() * (8.0 + (k % 3) as f32), a.sin() * far);
                let way = Vec2::new(-a.sin(), a.cos()) + Vec2::new(a.cos(), a.sin()) * (fly * PI).cos();
                let body = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(city::heading(way)));
                easel.put("pigeon", body, Paint::Own);
                let flap = (clock * 34.0 + turn).sin() * 0.9;
                for side in [1.0, -1.0] {
                    easel.put("wing", body * Transform::from_xyz(side * 0.05, 0.16, -0.04).with_rotation(Quat::from_rotation_y(if side < 0.0 { PI } else { 0.0 }) * Quat::from_rotation_z(flap)), Paint::Own);
                }
            }
        }
    }
}

/// Hats and what is in hands. A hat sits at the top of the head and looks along -Z.
pub fn shapes(easel: &mut Easel) {
    let mut make = |name: &str, f: &dyn Fn(&mut Sculpt)| {
        let mut s = Sculpt::new();
        f(&mut s);
        easel.shape(name, s);
    };
    let felt = Vec3::new(0.09, 0.08, 0.10);
    make("cap", &|s| {
        s.of(Surface::Fabric).ball(Vec3::new(0.0, 0.02, 0.02), Vec3::new(0.25, 0.13, 0.25), Vec3::new(0.30, 0.20, 0.12)).block(Vec3::new(0.0, 0.02, -0.25), Vec3::new(0.34, 0.035, 0.18), Vec3::new(0.20, 0.13, 0.08));
    });
    make("bowler", &|s| {
        s.of(Surface::Fabric).rod(Vec3::ZERO, Vec3::Y * 0.03, 0.33, 0.33, felt).ball(Vec3::Y * 0.05, Vec3::new(0.22, 0.20, 0.22), felt);
        s.plain().ring(Vec3::Y * 0.05, Vec3::Y, 0.215, 0.02, Vec3::new(0.45, 0.16, 0.10));
    });
    make("straw", &|s| {
        s.of(Surface::Fabric).rod(Vec3::ZERO, Vec3::Y * 0.03, 0.40, 0.38, Vec3::new(0.55, 0.44, 0.24)).rod(Vec3::Y * 0.03, Vec3::Y * 0.17, 0.22, 0.19, Vec3::new(0.58, 0.46, 0.25));
        s.plain().ring(Vec3::Y * 0.06, Vec3::Y, 0.215, 0.02, Vec3::new(0.15, 0.25, 0.4));
    });
    make("scarf", &|s| {
        let red = Vec3::new(0.52, 0.12, 0.09);
        s.of(Surface::Fabric).ring(Vec3::Y * -0.40, Vec3::Y, 0.20, 0.085, red).block(Vec3::new(0.12, -0.60, -0.22), Vec3::new(0.13, 0.36, 0.05), red).block(Vec3::new(0.12, -0.74, -0.22), Vec3::new(0.135, 0.05, 0.055), Vec3::new(0.7, 0.6, 0.45));
    });
    make("hood", &|s| {
        let dark = Vec3::new(0.05, 0.075, 0.06);
        s.of(Surface::Fabric).ball(Vec3::new(0.0, -0.10, 0.09), Vec3::new(0.29, 0.29, 0.25), dark).ring(Vec3::Y * -0.40, Vec3::Y, 0.24, 0.10, dark);
        s.gem(Vec3::new(0.0, 0.10, 0.20), Vec3::new(0.12, 0.18, 0.14), dark);
        s.glow(1.4).ring(Vec3::new(0.0, -0.40, -0.02), Vec3::Y, 0.33, 0.012, GREEN);
    });
    make("suit", &|s| {
        s.of(Surface::Fabric).block(Vec3::new(0.0, -0.66, -0.225), Vec3::new(0.09, 0.42, 0.03), Vec3::new(0.05, 0.42, 0.52)).block(Vec3::new(0.0, -0.45, -0.225), Vec3::new(0.12, 0.08, 0.04), Vec3::new(0.05, 0.36, 0.45));
        for x in [-0.09, 0.09] {
            s.plain().block_at(Transform::from_xyz(x, -0.45, -0.21).with_rotation(Quat::from_rotation_z(x * 5.0)), Vec3::new(0.10, 0.12, 0.03), Vec3::splat(0.7));
        }
        s.of(Surface::Fabric).rod(Vec3::ZERO, Vec3::Y * 0.03, 0.30, 0.30, Vec3::splat(0.05)).rod(Vec3::Y * 0.03, Vec3::Y * 0.30, 0.20, 0.215, Vec3::splat(0.05));
        s.glow(1.8).ring(Vec3::Y * 0.06, Vec3::Y, 0.208, 0.012, Vec3::new(0.3, 0.85, 1.0));
    });
    make("crown", &|s| {
        s.of(Surface::Enamel).ring(Vec3::Y * 0.02, Vec3::Y, 0.21, 0.035, Vec3::new(0.75, 0.52, 0.14));
        for (_, d) in around(6) {
            s.of(Surface::Enamel).gem(d * 0.21 + Vec3::Y * 0.12, Vec3::new(0.04, 0.11, 0.04), Vec3::new(0.8, 0.56, 0.16));
            s.glow(1.6).ball(d * 0.21 + Vec3::Y * 0.23, Vec3::splat(0.022), Vec3::new(1.0, 0.7, 0.25));
        }
    });
    // Held: the hand is at the origin.
    make("bag", &|s| {
        s.of(Surface::Paper).block(Vec3::Y * -0.30, Vec3::new(0.16, 0.32, 0.28), Vec3::new(0.50, 0.38, 0.24));
        s.plain().ring(Vec3::Y * -0.08, Vec3::X, 0.07, 0.012, Vec3::new(0.35, 0.25, 0.15));
    });
    make("case", &|s| {
        s.of(Surface::Fabric).block(Vec3::Y * -0.22, Vec3::new(0.12, 0.30, 0.44), Vec3::new(0.20, 0.10, 0.06));
        s.of(Surface::Enamel).block(Vec3::Y * -0.10, Vec3::new(0.125, 0.03, 0.08), Vec3::new(0.7, 0.55, 0.25));
    });
    make("broom", &|s| {
        s.of(Surface::Planks).rod(Vec3::Y * 0.35, Vec3::Y * -0.55, 0.018, 0.018, Vec3::new(0.42, 0.28, 0.16)).block(Vec3::Y * -0.66, Vec3::new(0.34, 0.24, 0.09), Vec3::new(0.55, 0.43, 0.2));
    });
}

/// Puts on what somebody wears and holds: where the top of the head and the hands are.
pub fn put(easel: &mut Easel, b: &Body, head: Transform, hands: [Transform; 2]) {
    if let Some(name) = b.wear.shape() {
        easel.put(name, head, Paint::Own);
    }
    // (Things hang straight down, whatever the arm does.)
    let down = |h: Transform| Transform::from_translation(h.translation).with_rotation(Quat::from_rotation_y(b.yaw));
    match b.holds {
        Holds::Nothing => {}
        Holds::Cup => easel.put("cup", down(hands[1]) * Transform::from_xyz(0.0, 0.0, -0.05), Paint::Own),
        Holds::Bag => easel.put("bag", down(hands[0]), Paint::Own),
        Holds::Case => easel.put("case", down(hands[1]), Paint::Own),
        Holds::Broom => easel.put("broom", hands[1] * Transform::from_rotation(Quat::from_rotation_x(-0.8)), Paint::Own),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_town_is_not_empty() {
        assert!(SETTLED.len() > 40, "{}", SETTLED.len());
        assert!(SETTLED.iter().filter(|s| s.does == Doing::Sips).count() > 6);
        // From every square one sees somebody.
        for c in CITY.dishes.iter().take(HIDDEN) {
            let mut all = Vec::new();
            people(&mut all, 40.0, 0.0, c.extend(1.5).xzy(), 45.0);
            assert!(all.len() > 3, "{c}: {}", all.len());
        }
    }
}
