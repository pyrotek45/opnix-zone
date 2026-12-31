//! How a blow with something in the hand goes through the air, as whoever swings it sees it:
//! drawn back, through what it hits, and home again, by the same clock the rules strike by.

use crate::noise::smooth;
use glam::{EulerRot, Quat, Vec3};

/// The way a blow goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From the right, or from the left, across.
    Right,
    Left,
    /// Down from above, and down with everything one has.
    Over,
    Slam,
    Up,
    Thrust,
    /// Once round.
    Spin,
}

/// Where a hand is before the eye, and how what it holds is turned. The thing points along -Z.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub at: Vec3,
    /// Yaw (left), pitch (up), and roll of the wrist, in degrees.
    pub turn: Vec3,
}

/// A pose from its parts.
pub const fn pose(x: f32, y: f32, z: f32, yaw: f32, pitch: f32, roll: f32) -> Pose {
    Pose { at: Vec3::new(x, y, z), turn: Vec3::new(yaw, pitch, roll) }
}

impl Pose {
    /// Part of the way to another one.
    pub fn to(self, other: Self, t: f32) -> Self {
        Self { at: self.at.lerp(other.at, t), turn: self.turn.lerp(other.turn, t) }
    }
    /// The same, by the other hand.
    pub fn mirror(self) -> Self {
        Self { at: self.at * Vec3::new(-1.0, 1.0, 1.0), turn: self.turn * Vec3::new(-1.0, 1.0, -1.0) }
    }
    /// How it is turned.
    pub fn quat(self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.turn.x.to_radians(), self.turn.y.to_radians(), self.turn.z.to_radians())
    }
}

/// The share of the wind-up spent drawing back; the rest of it is the blow coming.
pub const DRAWS: f32 = 0.58;

/// Drawn back, where it lands, and where it ends. A long thing is drawn back farther.
pub fn blow(way: Way, long: bool) -> [Pose; 3] {
    let long = f32::from(u8::from(long));
    match way {
        Way::Right => [pose(0.60, -0.10, -0.42, -72.0 - long * 14.0, 26.0, -70.0), pose(0.10, -0.16, -0.72, 6.0, 4.0, -88.0), pose(-0.44, -0.26, -0.48, 86.0, -10.0, -98.0)],
        Way::Left => [pose(-0.42, -0.06, -0.46, 78.0 + long * 10.0, 24.0, 72.0), pose(0.04, -0.16, -0.72, -4.0, 4.0, 88.0), pose(0.58, -0.28, -0.46, -80.0, -12.0, 98.0)],
        Way::Over => [pose(0.26, 0.16, -0.30, 8.0, 118.0, -8.0), pose(0.08, -0.10, -0.74, 6.0, 8.0, 0.0), pose(0.00, -0.50, -0.56, 6.0, -52.0, 4.0)],
        Way::Slam => [pose(0.16, 0.26, -0.24, 4.0, 138.0, 0.0), pose(0.04, -0.14, -0.76, 3.0, 2.0, 0.0), pose(0.02, -0.52, -0.62, 2.0, -48.0, 0.0)],
        Way::Up => [pose(0.34, -0.60, -0.36, -6.0, -58.0, -20.0), pose(0.10, -0.20, -0.72, 4.0, 12.0, -10.0), pose(-0.06, 0.18, -0.46, 14.0, 104.0, 0.0)],
        Way::Thrust => [pose(0.34, -0.24, -0.08, 5.0, 5.0, -30.0), pose(0.08, -0.14, -1.02, 3.0, 2.0, -60.0), pose(0.10, -0.16, -0.94, 4.0, 3.0, -60.0)],
        Way::Spin => [pose(0.62, -0.16, -0.36, -104.0, 10.0, -84.0), pose(0.08, -0.18, -0.74, 8.0, 0.0, -90.0), pose(-0.52, -0.22, -0.34, 128.0, -4.0, -94.0)],
    }
}

/// Where it is `t` seconds into a blow that takes `wind` seconds to land and `rest` to be over.
pub fn swing(home: Pose, [back, mid, end]: [Pose; 3], t: f32, wind: f32, rest: f32) -> Pose {
    let draw = wind * DRAWS;
    if t < draw {
        return home.to(back, 1.0 - (1.0 - t / draw).powi(3));
    }
    if t < wind {
        let k = (t - draw) / (wind - draw);
        return back.to(mid, k * k);
    }
    let after = t - wind;
    let through = (rest * 0.30).min(0.11);
    if after < through {
        let k = 1.0 - (1.0 - after / through).powi(2);
        return mid.to(end, k);
    }
    end.to(home, smooth((after - through - rest * 0.10) / (rest * 0.6)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A blade never jumps: not between the parts of a blow, and not back to where it rests.
    #[test]
    fn a_blow_goes_in_one_piece() {
        let home = pose(0.5, -0.46, -0.76, 16.0, 56.0, -12.0);
        for way in [Way::Right, Way::Left, Way::Over, Way::Slam, Way::Up, Way::Thrust, Way::Spin] {
            let (wind, rest) = (0.17, 0.3);
            let at = |i: i32| swing(home, blow(way, false), i as f32 * 0.001, wind, rest).at;
            for i in 0..470 {
                assert!(at(i).distance(at(i + 1)) < 0.04, "{way:?} jumps at {i} ms");
            }
            assert!(at(470).distance(home.at) < 0.02, "{way:?} does not come home");
        }
    }
}
