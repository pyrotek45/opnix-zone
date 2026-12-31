//! Where feet are put. A foot that is down stays where it is in the world while whoever stands on it passes
//! over it; the other one goes on to where it will be needed. So nobody slides, on stairs and slopes either,
//! whichever way they go and however they turn.

use bevy::prelude::*;
use oz_core::noise::smooth;
use std::f32::consts::{PI, TAU};

/// Metres a second below which somebody stands, of a leg of the common length.
const STANDS: f32 = 0.35;
/// How soon what is seen of a pace follows the pace, in shares a second.
const SETTLES: f32 = 12.0;
/// Metres and radians one's feet may be off before one steps, and how little is put right once one stands still.
const OFF: (f32, f32) = (0.15, 0.55);
const OFF_STILL: (f32, f32) = (0.04, 0.12);
/// Seconds after which one stands still, and that a step on the spot takes.
const STILL: f32 = 0.35;
const STEP_SECONDS: f32 = 0.26;
/// Metres from the ankle to where the ground is looked at ahead and behind, and how much of a rise is an edge.
const TOE: f32 = 0.10;
const EDGE: f32 = 0.13;
/// Metres in a frame that nobody goes: it was put somewhere else.
const LEAPS: f32 = 2.5;
/// Where the feet hang while one is in the air, of the body: left and right, how high, and ahead.
const HANGS: [Vec3; 2] = [Vec3::new(-0.11, 0.22, -0.20), Vec3::new(0.11, 0.13, 0.20)];

/// One foot: the place under its ankle where the sole is, in the world, and which way it points.
#[derive(Clone, Copy, Debug, Default)]
pub struct Foot {
    pub at: Vec3,
    pub yaw: f32,
    /// How far it stands on its toes, in radians; less than nothing is on the heel.
    pub tip: f32,
    /// How steep it is under it, in radians, up ahead.
    pub slope: f32,
    /// Where it was lifted, with what tip.
    from: (Vec3, f32, f32),
    /// Where it is going to come down, of one who stands still.
    to: Vec3,
    /// How far through its step it is, from 0 to 1, if it is not down; and where in the stride that began.
    swing: Option<(f32, f32)>,
}

impl Foot {
    /// It carries weight.
    pub fn down(&self) -> bool { self.swing.is_none() }
    /// How much of the weight it carries, from 0 to 1: it is taken off it and put on it little by little.
    pub fn bears(&self) -> f32 { self.swing.map_or(1.0, |(s, _)| (2.0 * s - 1.0).powi(4)) }
}

/// Somebody who stands or goes somewhere.
#[derive(Clone, Copy, Debug)]
pub struct Goes {
    pub at: Vec3,
    pub yaw: f32,
    /// How long the legs are, next to those of somebody of 1.8 metres.
    pub legs: f32,
    /// Where each foot is when one stands: to the right and ahead (-Z) of the middle.
    pub home: [Vec2; 2],
    pub aloft: bool,
    /// How much the feet are dragged along rather than lifted, from 0 to 1.
    pub drags: f32,
    /// What it stands on took it along this far since the last time.
    pub borne: Vec3,
}

/// How somebody treads, from one frame to the next.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tread {
    pub feet: [Foot; 2],
    /// Where in the stride of two steps one is, from 0 to 1: the left foot comes down at 0, the right one at a half.
    pub phase: f32,
    /// Metres a second over the ground, smoothed, and how fast up.
    pub way: Vec2,
    pub rises: f32,
    /// How much one is in the air, and how hard one came down, both from 0 to 1.
    pub air: f32,
    pub land: f32,
    was: Option<Vec3>,
    still: f32,
    goes: bool,
    up: bool,
}

/// Metres both steps of somebody with legs of the common length are together, at that pace.
pub fn stride(pace: f32) -> f32 {
    if pace < 2.5 { 0.62 + 0.52 * pace } else { 1.92 + 0.27 * (pace - 2.5) }
}
/// The share of a stride a foot is down.
fn stays(pace: f32) -> f32 { (0.80 / stride(pace)).min(0.62) }

impl Tread {
    /// Metres a second.
    pub fn pace(&self) -> f32 { self.way.length() }
    /// From 0 for somebody who walks to 1 for one who runs.
    pub fn runs(&self, legs: f32) -> f32 { smooth(((self.pace() / legs.sqrt() - 2.4) / 2.6).clamp(0.0, 1.0)) }
    /// The way it goes, as whoever goes there sees it: to the right, and ahead.
    pub fn heads(&self, yaw: f32) -> Vec2 {
        let (s, c) = yaw.sin_cos();
        Vec2::new(self.way.x * c - self.way.y * s, -self.way.x * s - self.way.y * c)
    }

    /// Goes on for so many seconds. `ground` says how high it is somewhere.
    pub fn goes(&mut self, w: &Goes, ground: impl Fn(Vec3) -> f32, dt: f32) {
        let dt = dt.max(1e-4);
        let turned = Quat::from_rotation_y(w.yaw);
        let home = |i: usize| w.at + turned * Vec3::new(w.home[i].x, 0.0, -w.home[i].y) * w.legs;
        let lies = |p: Vec3| Vec3::new(p.x, ground(p), p.z);
        // The shoe lies as the ground does, but not over the edge of a stair.
        let steep = |p: Vec3, yaw: f32| {
            let way = Quat::from_rotation_y(yaw) * Vec3::NEG_Z * TOE * w.legs;
            let rise = ground(p + way) - ground(p - way);
            if rise.abs() > EDGE * w.legs { 0.0 } else { rise.atan2(2.0 * TOE * w.legs) }
        };
        let was = self.was.replace(w.at);
        let leapt = was.is_none_or(|p| p.distance(w.at) > LEAPS.max(40.0 * dt));
        if leapt {
            for i in 0..2 { self.feet[i] = Foot { at: if w.aloft { home(i) } else { lies(home(i)) }, yaw: w.yaw, slope: if w.aloft { 0.0 } else { steep(home(i), w.yaw) }, ..Foot::default() } }
            (self.way, self.rises, self.goes, self.up, self.air) = (Vec2::ZERO, 0.0, false, w.aloft, f32::from(u8::from(w.aloft)));
        }
        let gone = if leapt { Vec3::ZERO } else { w.at - was.unwrap_or(w.at) - w.borne };
        for f in &mut self.feet { f.at += w.borne; f.from.0 += w.borne }
        let k = 1.0 - (-SETTLES * dt).exp();
        self.way += (Vec2::new(gone.x, gone.z) / dt - self.way) * k;
        self.rises += (gone.y / dt - self.rises) * k;
        self.land *= (-7.0 * dt).exp();
        self.air += (f32::from(u8::from(w.aloft)) - self.air) * (1.0 - (-14.0 * dt).exp());
        if w.aloft {
            // They hang below whoever flies, and come down where that is.
            self.up = true;
            let falls = (-self.rises / 5.0).clamp(0.0, 1.0);
            for (i, f) in self.feet.iter_mut().enumerate() {
                let hang = HANGS[i] * Vec3::new(1.0, 1.0 - 0.75 * falls, 1.0 - 0.45 * falls);
                f.at += gone;
                f.at += (w.at + turned * hang * w.legs - f.at) * (1.0 - (-13.0 * dt).exp());
                f.yaw = w.yaw;
                f.tip += (0.5 - 0.35 * falls - f.tip) * k;
                f.from = (f.at, f.yaw, f.tip);
                f.swing = Some((0.0, 0.6));
            }
            self.goes = false;
            return;
        }
        if std::mem::take(&mut self.up) {
            self.land = (-self.rises / 8.0).clamp(0.0, 1.0);
            for f in &mut self.feet { f.at = lies(f.at); f.swing = None; f.tip = 0.0; f.slope = steep(f.at, f.yaw) }
        }
        let quick = w.legs.sqrt();
        let pace = self.pace() / quick;
        let goes = pace > if self.goes { STANDS * 0.8 } else { STANDS };
        if goes {
            let long = stride(pace) * w.legs * (1.0 - 0.25 * w.drags);
            let (down, takes) = (stays(pace), long / self.pace().max(0.01));
            let run = self.runs(w.legs);
            let ahead = self.way.normalize_or_zero();
            let ahead = Vec3::new(ahead.x, 0.0, ahead.y);
            if !self.goes {
                // Whichever foot is behind goes first.
                let back = |f: &Foot| (f.at - w.at).dot(ahead);
                self.phase = if back(&self.feet[0]) <= back(&self.feet[1]) { down } else { down + 0.5 };
            }
            self.phase = (self.phase + dt / takes).fract();
            for (i, f) in self.feet.iter_mut().enumerate() {
                let p = (self.phase + 0.5 * i as f32).fract();
                let astray = f.swing.is_none() && f.at.distance(w.at) > 1.15 * w.legs;
                if p < down && !astray {
                    if f.swing.take().is_some() { f.at = lies(f.at); f.slope = steep(f.at, f.yaw) }
                    // Down on the heel, and flat; and up on the toes before it is lifted.
                    let through = p / down;
                    f.tip = if through < 0.2 { f.tip.min(0.0) * (1.0 - through * 5.0).max(0.0) } else { (0.40 + 0.35 * run) * smooth(((through - 0.62) / 0.38).clamp(0.0, 1.0)) };
                    continue;
                }
                let now = ((p - down) / (1.0 - down)).clamp(0.0, 1.0);
                if f.swing.is_none() { f.from = (f.at, f.yaw, f.tip.max(0.0)) }
                let began = f.swing.map_or(now, |s| s.1).min(now).min(0.9);
                let s = ((now - began) / (1.0 - began)).clamp(0.0, 1.0);
                // It comes down where the body will be by then, and a little further on.
                let left = (1.0 - now) * (1.0 - down) * takes;
                let side = w.home[i].x.signum() * (w.home[i].x.abs() * (1.0 - run) + 0.055 * run) * w.legs;
                let to = w.at + Vec3::new(self.way.x, 0.0, self.way.y) * left + ahead * (0.42 - 0.08 * run) * down * long + turned * Vec3::X * side;
                f.to = lies(to);
                step(f, f.to, w.yaw, s, w.legs * (0.045 + 0.02 * pace.min(3.0) + 0.11 * run) * (1.0 - 0.7 * w.drags), run);
                // Not through what it goes over.
                f.at.y = f.at.y.max(ground(f.at));
                f.swing = Some((s, began));
                f.slope *= 1.0 - k;
            }
            self.still = 0.0;
        } else {
            self.still += dt;
            for (i, f) in self.feet.iter_mut().enumerate() {
                let Some((s, began)) = f.swing else { continue };
                let s = (s + dt / (STEP_SECONDS * quick)).min(1.0);
                // It keeps to the stair it was lifted for.
                let to = lies(home(i));
                if s < 0.15 || (to.y - f.to.y).abs() < 0.04 * w.legs { f.to = to }
                step(f, f.to, w.yaw, s, 0.05 * w.legs * (1.0 - 0.6 * w.drags), 0.0);
                f.at.y = f.at.y.max(ground(f.at));
                f.swing = (s < 1.0).then_some((s, began));
                if f.swing.is_none() { f.tip = 0.0; f.slope = steep(f.at, f.yaw) }
            }
            for f in self.feet.iter_mut().filter(|f| f.down()) { f.tip *= (-14.0 * dt).exp() }
            if self.feet.iter().all(Foot::down) {
                let (most, turn) = if self.still > STILL { OFF_STILL } else { OFF };
                let off = |i: usize| { let f = &self.feet[i]; let d = home(i) - f.at; Vec2::new(d.x, d.z).length() / w.legs / most + around(f.yaw, w.yaw).abs() / turn };
                let i = usize::from(off(1) > off(0));
                if off(i) > 1.0 { let f = &mut self.feet[i]; f.from = (f.at, f.yaw, f.tip.max(0.0)); f.swing = Some((0.0, 0.0)) }
            }
        }
        self.goes = goes;
    }
}

/// The shorter way round from one angle to another.
fn around(from: f32, to: f32) -> f32 { (to - from + PI).rem_euclid(TAU) - PI }

/// Moves a foot that is not down: `s` is how far through it is.
fn step(f: &mut Foot, to: Vec3, yaw: f32, s: f32, high: f32, run: f32) {
    let (from, was, tip) = f.from;
    let k = smooth(s);
    // Up a stair first and then over it; down one, over it first.
    let up = if to.y > from.y { smooth((s * 1.7).min(1.0)) } else { smooth(((s - 0.4) / 0.6).max(0.0)) };
    f.at = Vec3::new(from.x + (to.x - from.x) * k, from.y + (to.y - from.y) * up + high * (PI * s.powf(0.8)).sin().max(0.0), from.z + (to.z - from.z) * k);
    f.yaw = was + around(was, yaw) * k;
    // Off the toes, and down on the heel.
    f.tip = tip * (1.0 - s).powi(2) + (0.20 + 0.75 * run) * (PI * s).sin() * (1.0 - s) - 0.28 * s * s * (1.0 - s) * 4.0 * (1.0 - 0.6 * run);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT_RIGHT: [Vec2; 2] = [Vec2::new(-0.11, 0.0), Vec2::new(0.11, 0.0)];
    const DT: f32 = 1.0 / 60.0;

    /// Goes that way at that pace for so long, turning so fast, over that ground; gives back what every foot did.
    fn walk(way: Vec2, pace: f32, turns: f32, ground: impl Fn(Vec3) -> f32) -> Vec<(Vec3, f32, [Foot; 2])> {
        let mut t = Tread::default();
        let (mut at, mut yaw) = (Vec3::ZERO, 0.0_f32);
        (0..240).map(|_| {
            let d = Quat::from_rotation_y(yaw) * Vec3::new(way.x, 0.0, -way.y) * pace * DT;
            at += d;
            at.y = ground(at);
            yaw += turns * DT;
            t.goes(&Goes { at, yaw, legs: 1.0, home: LEFT_RIGHT, aloft: false, drags: 0.0, borne: Vec3::ZERO }, &ground, DT);
            (at, yaw, t.feet)
        }).collect()
    }

    #[test]
    fn a_foot_that_is_down_does_not_slide_and_stands_on_the_ground() {
        let grounds: [fn(Vec3) -> f32; 3] = [|_| 0.0, |p| p.z * -0.3, |p| (-p.z / 0.3).floor() * 0.17];
        for ground in grounds {
            for (way, pace) in [(Vec2::Y, 1.4), (Vec2::Y, 5.4), (Vec2::Y, 8.2), (Vec2::NEG_Y, 2.5), (Vec2::X, 3.0), (Vec2::new(-0.7, 0.7), 5.0), (Vec2::ZERO, 0.0)] {
                for turns in [0.0, 1.5] {
                    let all = walk(way, pace, turns, ground);
                    for i in 0..2 {
                        let mut steps = 0;
                        for w in all.windows(2) {
                            let (a, b) = (w[0].2[i], w[1].2[i]);
                            if a.down() && b.down() { assert!(a.at.distance(b.at) < 1e-4, "slides from {} to {}", a.at, b.at); }
                            if a.down() && !b.down() { steps += 1 }
                            if b.down() { assert!((b.at.y - ground(b.at)).abs() < 0.01) } else { assert!(b.at.y > ground(b.at) - 0.12, "through the ground at {}: {}", b.at, ground(b.at)) }
                            assert!(a.at.distance(b.at) < 0.09 + pace * 0.075 + (ground(a.at) - ground(b.at)).abs(), "a foot leaps {} at {pace}", a.at.distance(b.at));
                        }
                        if pace > 1.0 || turns > 0.0 { assert!(steps > 2, "nobody goes {way} at {pace} without a step") }
                    }
                }
            }
        }
    }

    #[test]
    fn feet_are_never_far_from_who_stands_on_them() {
        for pace in [1.4, 3.0, 5.4, 8.2] {
            for (at, _, feet) in walk(Vec2::Y, pace, 0.0, |_| 0.0).into_iter().skip(60) {
                for f in feet { let off = f.at - at; assert!(off.z.abs() < 0.85 && off.x.abs() < 0.2, "{off} at {pace}") }
            }
        }
    }

    #[test]
    fn whoever_stops_puts_the_feet_side_by_side() {
        let mut t = Tread::default();
        let mut at = Vec3::ZERO;
        for n in 0..240 {
            if n < 100 { at.z -= 3.0 * DT }
            t.goes(&Goes { at, yaw: 0.0, legs: 1.0, home: LEFT_RIGHT, aloft: false, drags: 0.0, borne: Vec3::ZERO }, |_| 0.0, DT);
        }
        for (i, f) in t.feet.iter().enumerate() { assert!(f.down() && (f.at - at).distance(Vec3::new(LEFT_RIGHT[i].x, 0.0, 0.0)) < 0.06, "{}", f.at - at) }
    }
}
