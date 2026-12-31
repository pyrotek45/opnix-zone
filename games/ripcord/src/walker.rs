//! Somebody walking about the city, and the camera behind them.

use crate::city;
use bevy::math::Vec3Swizzles;
use oz_arcade::{easel::turn, prelude::*, room::Blend};
use serde::{Deserialize, Serialize};

const WALK: f32 = 5.6;
const SPRINT: f32 = 9.8;
const GRIP: f32 = 11.0;
const LEAP: f32 = 5.6;
const GRAVITY: f32 = 15.0;
/// Radians of a stride for each metre.
const STRIDE: f32 = 1.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Does {
    Walks,
    Leaps,
    Waves,
    /// Stands at a dish with a cord in hand.
    Plays,
    Cheers,
    Sulks,
}

/// What others see of a player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub at: Vec3,
    pub yaw: f32,
    pub stride: f32,
    pub pace: f32,
    pub does: Does,
    pub level: u8,
}

impl Blend for Pose {
    fn blend(&self, to: &Self, k: f32) -> Self {
        // (Whoever is suddenly at a dish did not fly there.)
        let far = self.at.distance_squared(to.at) > 36.0;
        Self { at: if far { to.at } else { self.at.lerp(to.at, k) }, yaw: self.yaw + turn(self.yaw, to.yaw) * k, stride: self.stride + (to.stride - self.stride) * k, pace: self.pace + (to.pace - self.pace) * k, does: if k < 0.5 { self.does } else { to.does }, level: to.level }
    }
}

#[derive(Clone, Debug)]
pub struct Walker {
    pub at: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub stride: f32,
    /// Where the camera looks.
    pub look: Vec2,
    /// How far behind it is just now.
    pub back: f32,
    pub wave: f32,
    pub landed: bool,
    pub leapt: bool,
}

impl Default for Walker {
    fn default() -> Self {
        Self { at: Vec3::new(0.0, 0.0, 12.0), vel: Vec3::ZERO, yaw: 0.0, stride: 0.0, look: Vec2::new(0.0, -0.20), back: 5.0, wave: 0.0, landed: false, leapt: false }
    }
}

impl Walker {
    pub fn step(&mut self, step: Vec2, look: Vec2, sprint: bool, leap: bool, dt: f32) {
        self.look.x -= look.x;
        self.look.y = (self.look.y + look.y).clamp(-1.2, 0.5);
        self.wave = (self.wave - dt).max(0.0);
        (self.landed, self.leapt) = (false, false);
        let to = Quat::from_rotation_y(self.look.x) * Vec3::new(step.x, 0.0, -step.y);
        let want = to * if sprint { SPRINT } else { WALK };
        let air = self.at.y > 0.0;
        let k = 1.0 - (-dt * if air { GRIP * 0.2 } else { GRIP }).exp();
        self.vel.x += (want.x - self.vel.x) * k;
        self.vel.z += (want.z - self.vel.z) * k;
        if leap && !air {
            self.vel.y = LEAP;
            self.leapt = true;
        }
        self.vel.y -= GRAVITY * dt;
        let was = self.at;
        self.at += self.vel * dt;
        if self.at.y <= 0.0 {
            self.landed = air;
            (self.at.y, self.vel.y) = (0.0, 0.0);
        }
        let p = city::bump(self.at.xz(), self.at.y);
        (self.at.x, self.at.z) = (p.x, p.y);
        // (What a wall takes away is gone.)
        let went = (self.at - was).xz() / dt.max(1e-4);
        if went.length() < self.vel.xz().length() * 0.7 {
            (self.vel.x, self.vel.z) = (went.x, went.y);
        }
        self.stride += went.length().min(SPRINT) * STRIDE * dt;
        if self.vel.xz().length() > 0.4 {
            self.yaw += turn(self.yaw, (-self.vel.x).atan2(-self.vel.z)) * (1.0 - (-dt * 12.0).exp());
        }
    }

    pub fn pose(&self, does: Option<Does>, level: u8) -> Pose {
        let own = if self.at.y > 0.02 { Does::Leaps } else if self.wave > 0.0 { Does::Waves } else { Does::Walks };
        Pose { at: self.at, yaw: self.yaw, stride: self.stride, pace: self.vel.xz().length(), does: does.unwrap_or(own), level }
    }

    /// Behind the shoulder, nearer where a house is in the way.
    pub fn eye(&mut self, dt: f32) -> Transform {
        let turned = Quat::from_euler(EulerRot::YXZ, self.look.x, self.look.y, 0.0);
        let head = self.at + Vec3::Y * 1.75;
        let far = city::clear(head, turned * Vec3::Z, 4.9);
        // Quickly nearer, slowly away again.
        self.back += (far - self.back) * (1.0 - (-dt * if far < self.back { 30.0 } else { 4.0 }).exp());
        let mut at = head + turned * Vec3::Z * self.back.min(far) + turned * Vec3::X * 0.25;
        at.y = at.y.max(0.35);
        Transform::from_translation(at).with_rotation(turned)
    }
}

/// How somebody who runs a computer's errands gets somewhere: straight, at their own speed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Local {
    pub at: Vec2,
    pub yaw: f32,
    pub pace: f32,
    pub stride: f32,
    /// Stands at a dish, or cheers there.
    pub does: Option<Does>,
}

impl Local {
    pub fn go(&mut self, to: Vec2, yaw: f32, dt: f32) {
        const RUN: f32 = 4.4;
        let d = to - self.at;
        let far = d.length();
        if far > 60.0 || self.at == Vec2::ZERO {
            (self.at, self.yaw) = (to, yaw);
            return;
        }
        let step = (RUN * dt).min(far);
        self.at += d.normalize_or_zero() * step;
        self.pace = step / dt.max(1e-4);
        self.stride += step * STRIDE;
        let face = if far > 0.25 { (-d.x).atan2(-d.y) } else { yaw };
        self.yaw += turn(self.yaw, face) * (1.0 - (-dt * 8.0).exp());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_where_it_looks_and_not_through_houses() {
        let mut w = Walker::default();
        for _ in 0..60 {
            w.step(Vec2::Y, Vec2::ZERO, false, false, 1.0 / 60.0);
        }
        assert!(w.at.z < 9.0 && w.at.x.abs() < 0.1 && w.yaw.abs() < 0.1, "{w:?}");
        w.look.x = 1.0;
        for n in 0..6000 {
            w.step(Vec2::Y, Vec2::new(0.004, 0.0), true, n % 90 == 0, 1.0 / 60.0);
            let p = w.at.xz();
            assert!(city::bump(p, w.at.y).distance(p) < 0.01 && p.abs().max_element() <= city::EDGE);
        }
    }
}
