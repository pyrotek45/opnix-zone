//! A pitch at the fair and a ball that is still round. Walk into it, hit it, shoot it, drive into it: it
//! goes where it is sent. The one who keeps the world says where it is; everybody else rolls it on from
//! there, and what one kicks oneself goes at once.

use super::{
    body::xz,
    chunk::{Chunk, Lamp},
    fairground,
    game::{Ask, Game, News, Tell, Who},
};
use crate::data::cues::Cue;
use glam::{Vec2, Vec3};
use oz_core::model::{BlockModel, Paint};
use serde::{Deserialize, Serialize};

/// The middle of the pitch, and half of how long and how wide it is.
pub const MIDDLE: Vec3 = Vec3::new(41.4, 0.0, 128.0 + 42.8);
pub const HALF: Vec2 = Vec2::new(12.4, 7.2);
/// Half as wide as a goal is, how tall and how deep.
const GOAL: Vec3 = Vec3::new(1.4, 2.0, 1.9);
/// How big the ball is, from its middle.
pub const ROUND: f32 = 0.24;
const FALLS: f32 = 13.0;
const BOUNCES: f32 = 0.62;
/// How much of its pace it loses in a second, rolling.
const ROLLS: f32 = 0.75;
/// The fastest it goes.
pub const FASTEST: f32 = 24.0;
/// Goals to win.
const TO: u8 = 5;
/// Seconds until it lies in the middle again.
const AGAIN: f32 = 2.6;
/// It is only looked after while somebody is this near.
const NEAR: f32 = 70.0;
/// Metres a second from a blow, a heavy one, and a bullet.
const BLOW: f32 = 13.0;
const HEAVY: f32 = 19.0;
const BULLET: f32 = 9.0;
/// Seconds between two touches by one person.
const TOUCHES: f32 = 0.16;

/// Where it is, and how it stands.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ball {
    pub at: Vec3,
    pub vel: Vec3,
    /// Goals: into the west one, which are those of the east, and the other way round.
    pub score: [u8; 2],
    /// Seconds until it is put back, after a goal.
    pub wait: f32,
}
impl Default for Ball {
    fn default() -> Self {
        Self { at: MIDDLE + Vec3::Y * ROUND, vel: Vec3::ZERO, score: [0; 2], wait: 0.0 }
    }
}

impl Game {
    pub(super) fn ball_step(&mut self, dt: f32) {
        if !self.everybody().any(|p| p.distance(MIDDLE) < NEAR) { return }
        self.touched = (self.touched - dt).max(0.0);
        self.touches();
        let mut b = self.ball;
        if b.vel.length_squared() < 1e-3 && b.wait <= 0.0 && b.at.y < ROUND + 0.02 { return }
        if b.wait > 0.0 {
            b.wait -= dt;
            if b.wait <= 0.0 { if b.score.contains(&TO) { b.score = [0; 2] } b = Ball { score: b.score, ..Ball::default() }; if self.keeps { self.ball = b; self.tell(Tell::Ball(b)); self.tell(Tell::Cue { cue: Cue::Whistle, at: MIDDLE }); return } }
        }
        b.vel.y -= FALLS * dt;
        let by = b.vel * dt;
        let far = by.length();
        if far > 1e-5 && let Some(w) = self.places.ray(b.at, by / far, far + ROUND) {
            let into = b.vel.dot(w.normal);
            if into < 0.0 { b.vel -= w.normal * into * (1.0 + BOUNCES); if into < -3.0 { self.news.push(News::CueAt(Cue::Kick, b.at)) } }
        }
        b.at += b.vel * dt;
        if b.at.y < ROUND {
            b.at.y = ROUND;
            if b.vel.y < -1.4 { b.vel.y *= -BOUNCES } else { b.vel.y = 0.0 }
            let slow = (-ROLLS * dt).exp();
            (b.vel.x, b.vel.z) = (b.vel.x * slow, b.vel.z * slow);
            if xz(b.vel).length() < 0.12 { b.vel = Vec3::ZERO }
        }
        self.ball = b;
        if !self.keeps { return }
        // Over the line, between the posts.
        let off = b.at - MIDDLE;
        if b.wait <= 0.0 && off.x.abs() > HALF.x + ROUND && off.z.abs() < GOAL.z && off.y < GOAL.y {
            let side = usize::from(off.x < 0.0);
            self.ball.score[side] += 1;
            self.ball.wait = AGAIN;
            let score = self.ball.score;
            self.tell(Tell::Ball(self.ball));
            self.tell(Tell::Goal { side: side as u8, score });
            self.tell(Tell::Firework { at: b.at + Vec3::Y * 12.0 });
            self.did_deed(super::pastime::Deed::Goal, 1);
        } else if b.wait <= 0.0 && (off.x.abs() > HALF.x + 9.0 || off.z.abs() > HALF.y + 9.0) {
            // Over the fence: somebody throws it back.
            self.ball = Ball { score: b.score, ..Ball::default() };
            self.tell(Tell::Ball(self.ball));
        } else if self.steps.is_multiple_of(12) { self.tell(Tell::Ball(self.ball)) }
    }

    /// Whether the one who plays here runs into it.
    fn touches(&mut self) {
        if self.touched > 0.0 || self.ball.wait > 0.0 || self.hero.down.is_some() { return }
        let b = self.ball;
        if let Some(c) = self.my_car().filter(|c| c.seats[0] == Some(self.me)) {
            let off = xz(b.at - c.at);
            if off.length() < c.half().z + ROUND + 0.3 && c.vel.length() > 1.0 { let v = c.vel * 1.25; self.kick(Vec3::new(v.x, 1.0 + v.length() * 0.16, v.y)) }
            return;
        }
        let h = &self.hero;
        let off = xz(b.at - h.at);
        let far = off.length();
        if h.rides.is_some() || far > 0.36 + ROUND || (b.at.y - h.at.y) > 1.9 { return }
        let way = off.normalize_or(super::body::flat(h.yaw));
        // As fast as one walks, and a little more; it goes ahead of one, a little toward where one looks.
        let pace = xz(h.vel).dot(way).max(0.0);
        if pace < 0.4 && xz(b.vel).length() < 1.0 { return }
        let way = (way + super::body::flat(h.yaw) * 0.6).normalize_or(way);
        let v = way * (pace * 1.35 + 0.8);
        self.kick(Vec3::new(v.x, if h.run { 1.2 } else { 0.0 }, v.y));
    }
    fn kick(&mut self, vel: Vec3) {
        self.touched = TOUCHES;
        self.ball.vel = vel.clamp_length_max(FASTEST);
        if !self.keeps { self.news.push(News::CueAt(Cue::Kick, self.ball.at)) }
        self.ask(Ask::Kick { vel });
    }
    /// A blow lands: the ball may be in front of it.
    pub(super) fn blow_kicks(&mut self, heavy: bool) {
        let off = self.ball.at - self.hero.at;
        let dir = self.hero.dir();
        if self.ball.wait > 0.0 || off.length() > 2.5 || xz(off).normalize_or_zero().dot(super::body::flat(self.hero.yaw)) < 0.3 && xz(off).length() > 0.7 { return }
        let v = Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero() * if heavy { HEAVY } else { BLOW };
        self.hero.shake = self.hero.shake.max(0.12);
        self.kick(v + Vec3::Y * (2.6 + dir.y.max(0.0) * 9.0));
    }
    /// Shots push it as well.
    pub(super) fn shot_kicks(&mut self, ends: &[(Vec3, Vec3)]) {
        let b = self.ball.at;
        if self.ball.wait > 0.0 || self.hero.at.distance(b) > NEAR { return }
        if let Some((a, e)) = ends.iter().find(|(a, e)| { let d = *e - *a; let t = ((b - *a).dot(d) / d.length_squared().max(1e-4)).clamp(0.0, 1.0); (*a + d * t).distance(b) < ROUND + 0.08 }) {
            let way = (*e - *a).normalize_or_zero();
            self.kick(self.ball.vel * 0.4 + Vec3::new(way.x, 0.0, way.z) * BULLET + Vec3::Y * 2.8);
        }
    }
    pub(super) fn kicked(&mut self, who: Who, vel: Vec3) {
        if self.ball.wait > 0.0 { return }
        self.ball.vel = vel.clamp_length_max(FASTEST);
        self.tell(Tell::Ball(self.ball));
        self.tell_others(who, Tell::Cue { cue: Cue::Kick, at: self.ball.at });
        if who == self.me { self.news.push(News::CueAt(Cue::Kick, self.ball.at)) }
    }
    pub(super) fn goal(&mut self, side: u8, score: [u8; 2]) {
        self.news.push(News::Goal { side, score, over: score.contains(&TO) });
        self.cheers(MIDDLE, 40.0, 150.0);
    }
}

/// Boards round grass that was painted green, two goals, and lights.
pub fn pitch(c: &mut Chunk) {
    let w = c.corner();
    let mid = MIDDLE - fairground::CORNER;
    let (hx, hz) = (HALF.x, HALF.y);
    let b = BlockModel::new;
    let mut m = b().cube(Paint::Leaf, [0.0, 0.02, 0.0], [hx * 2.0, 0.05, hz * 2.0]);
    for i in 0..6 { m = m.cube(Paint::Sage, [-hx + (i as f32 * 2.0 + 0.5) * hx / 6.0, 0.047, 0.0], [hx / 6.0, 0.004, hz * 2.0]) }
    for x in [-hx, 0.0, hx] { m = m.cube(Paint::Porcelain, [x, 0.055, 0.0], [0.09, 0.01, hz * 2.0]) }
    for z in [-hz, hz] { m = m.cube(Paint::Porcelain, [0.0, 0.055, z], [hx * 2.0, 0.01, 0.09]) }
    for i in 0..20 { let a = i as f32 / 20.0 * std::f32::consts::TAU; m = m.cube(Paint::Porcelain, [a.cos() * 2.0, 0.055, a.sin() * 2.0], [0.09, 0.01, 0.62]).rotated([0.0, -a.to_degrees(), 0.0]) }
    // The boards, lower than what one can jump over.
    let paints = [Paint::Coral, Paint::Cream, Paint::Teal, Paint::Cream];
    let mut board = |c: &mut Chunk, from: Vec2, to: Vec2, n: usize| {
        let long = from.distance(to);
        let (x, z) = ((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
        let along_x = (to.x - from.x).abs() > (to.y - from.y).abs();
        let size = if along_x { [long, 0.8, 0.12] } else { [0.12, 0.8, long] };
        m = std::mem::take(&mut m).cube(paints[n % 4], [x, 0.4, z], size).cube(Paint::Iron, [x, 0.82, z], [size[0] + 0.04, 0.05, size[2] + 0.04]);
        let half = Vec3::new(size[0] / 2.0, 0.0, size[2] / 2.0);
        let p = w + mid + Vec3::new(x, 0.0, z);
        c.solid(p - half, p + half + Vec3::Y * 0.84, 0);
    };
    let (ox, oz) = (hx + 0.7, hz + 0.7);
    for s in [-1.0, 1.0] {
        let mut n = 0;
        // A gap to come in by, on the side toward the fair.
        let ends: &[(f32, f32)] = if s < 0.0 { &[(-ox, -1.0), (1.0, ox)] } else { &[(-ox, 0.0), (0.0, ox)] };
        for (a, e) in ends { let parts = ((e - a) / 3.0).ceil(); for i in 0..parts as usize { let l = (e - a) / parts; board(c, Vec2::new(a + l * i as f32, oz * s), Vec2::new(a + l * (i + 1) as f32, oz * s), n); n += 1 } }
        for (a, e) in [(-oz, -GOAL.z), (GOAL.z, oz)] { for i in 0..2 { let l = (e - a) / 2.0; board(c, Vec2::new(ox * s, a + l * i as f32), Vec2::new(ox * s, a + l * (i + 1) as f32), n); n += 1 } }
    }
    for s in [-1.0_f32, 1.0] {
        let paint = if s < 0.0 { Paint::Coral } else { Paint::Teal };
        let glow = if s < 0.0 { Paint::Red } else { Paint::Aether };
        for z in [-GOAL.z, GOAL.z] {
            m = m.cube(Paint::Porcelain, [s * hx, GOAL.y / 2.0, z], [0.13, GOAL.y, 0.13]).segment(paint, [s * hx, GOAL.y, z], [s * (hx + GOAL.x), 0.0, z], 0.07);
            let p = w + mid + Vec3::new(s * (hx + GOAL.x / 2.0), 0.0, z);
            c.solid(p - Vec3::new(GOAL.x / 2.0, 0.0, 0.06), p + Vec3::new(GOAL.x / 2.0, GOAL.y, 0.06), 0);
        }
        m = m.cube(Paint::Porcelain, [s * hx, GOAL.y, 0.0], [0.13, 0.13, GOAL.z * 2.0 + 0.13]).cube(glow, [s * hx, GOAL.y + 0.12, 0.0], [0.07, 0.07, GOAL.z * 2.0]);
        for i in 0..9 { let z = -GOAL.z + (i as f32 + 0.5) * GOAL.z / 4.5; m = m.segment(Paint::Cream, [s * hx, GOAL.y, z], [s * (hx + GOAL.x), 0.0, z], 0.018) }
        for i in 1..5 { let k = i as f32 / 5.0; m = m.cube(Paint::Cream, [s * (hx + GOAL.x * k), GOAL.y * (1.0 - k), 0.0], [0.018, 0.018, GOAL.z * 2.0]) }
        let p = w + mid + Vec3::new(s * (hx + GOAL.x), 0.0, 0.0);
        c.solid(p - Vec3::new(0.08, 0.0, GOAL.z), p + Vec3::new(0.08, GOAL.y, GOAL.z), 0);
        // A light on a mast at either end.
        m = m.cylinder(Paint::Iron, [s * (hx + 1.6), 3.2, -oz - 0.3], [0.16, 6.4, 0.16]).cube(Paint::Gunmetal, [s * (hx + 1.4), 6.4, -oz], [1.2, 0.5, 0.3]).cube(Paint::White, [s * (hx + 1.4), 6.35, -oz + 0.17], [1.0, 0.36, 0.05]);
        c.lamps.push(Lamp { at: w + mid + Vec3::new(s * hx * 0.55, 5.2, 0.0), rgb: if s < 0.0 { [1.0, 0.84, 0.62] } else { [0.78, 0.9, 1.0] }, power: 1.4, reach: 17.0, flickers: false });
    }
    c.put(0, &m, mid, 0.0);
}
