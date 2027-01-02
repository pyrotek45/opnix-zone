//! What was looted stands open: the dark inside of it, and its doors, drawers or lid where they are when somebody has been
//! at it. Laid over the shut thing, which is part of the house.

use crate::sim::chunk::Holds;
use bevy::prelude::{Quat, Vec3};
use oz_core::model::{BlockModel, Paint as P};

/// How something opens.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way { Door, Doors, Drawer, Lid }
fn way(kind: Holds) -> Option<Way> {
    Some(match kind {
        Holds::Fridge | Holds::Cabinet | Holds::Safe | Holds::GunSafe | Holds::Vending | Holds::Mailbox => Way::Door,
        Holds::Cupboard | Holds::Wardrobe | Holds::Locker => Way::Doors,
        Holds::Drawers | Holds::Register | Holds::Shelf | Holds::Rack | Holds::PartsRack => Way::Drawer,
        Holds::Crate | Holds::Toolbox | Holds::Bin | Holds::Trunk | Holds::Prize | Holds::Bag | Holds::Engine | Holds::Suitcase => Way::Lid,
        Holds::Pump => return None,
    })
}

/// How far doors and lids go round (radians).
const DOOR_TURNS: f32 = 1.9;
const LID_TURNS: f32 = 1.85;
/// Metres: how far a drawer comes out, how thick a door is, and what lies on something stands off it by so much.
const PULLED: f32 = 0.3;
const THICK: f32 = 0.03;
const OFF: f32 = 0.012;

/// Where a part of it hangs, and where it goes: turned about an edge, or pulled out.
#[derive(Clone, Copy, Debug)]
pub struct Hinge { at: Vec3, about: Vec3, turns: f32, slides: Vec3 }
impl Hinge {
    fn still(at: Vec3) -> Self { Self { at, about: Vec3::Y, turns: 0.0, slides: Vec3::ZERO } }
    /// Where it is when so much of the way is done.
    pub fn at(&self, open: f32) -> (Vec3, Quat) { (self.at + self.slides * open, Quat::from_axis_angle(self.about, self.turns * open)) }
}

/// Where the drawer of it is, on its front, and half its size.
fn drawer(kind: Holds, h: Vec3) -> (Vec3, Vec3) {
    let floor = -h.y;
    match kind {
        // A counter with a till on it.
        Holds::Register if h.x > 0.6 => (Vec3::new(0.3, floor + 1.1, 0.19), Vec3::new(0.17, 0.05, PULLED / 2.0)),
        // A desk has its drawers on one side.
        Holds::Drawers if h.x > 0.65 => (Vec3::new(h.x * 0.66, floor + 0.55, h.z * 0.9), Vec3::new(0.18, 0.08, PULLED / 2.0)),
        Holds::Shelf | Holds::Rack | Holds::PartsRack => (Vec3::new(-h.x * 0.3, floor + 0.12 + h.y * 0.75, h.z), Vec3::new(h.x * 0.3, 0.09, PULLED / 2.0)),
        _ => (Vec3::new(0.0, h.y * 0.42, h.z), Vec3::new(h.x * 0.84, (h.y * 0.18).min(0.12), PULLED / 2.0)),
    }
}

/// The parts of it that are drawn, and how each moves. The first is the dark inside, which does not.
pub fn hinges(kind: Holds, h: Vec3) -> Vec<Hinge> {
    let front = h.z + OFF;
    match way(kind) {
        None => Vec::new(),
        Some(Way::Door) => vec![Hinge::still(Vec3::new(0.0, 0.0, front)), Hinge { at: Vec3::new(-h.x, 0.0, front + THICK), about: Vec3::Y, turns: -DOOR_TURNS, slides: Vec3::ZERO }],
        Some(Way::Doors) => vec![
            Hinge::still(Vec3::new(0.0, 0.0, front)),
            Hinge { at: Vec3::new(-h.x, 0.0, front + THICK), about: Vec3::Y, turns: -DOOR_TURNS, slides: Vec3::ZERO },
            Hinge { at: Vec3::new(h.x, 0.0, front + THICK), about: Vec3::Y, turns: DOOR_TURNS * 0.8, slides: Vec3::ZERO },
        ],
        Some(Way::Drawer) => { let (at, half) = drawer(kind, h); vec![Hinge { slides: Vec3::Z * (half.z * 2.0 - 0.02), ..Hinge::still(at - Vec3::Z * half.z) }] }
        Some(Way::Lid) => vec![Hinge::still(Vec3::new(0.0, h.y + OFF, 0.0)), Hinge { at: Vec3::new(0.0, h.y + OFF + THICK, -h.z), about: Vec3::X, turns: -LID_TURNS, slides: Vec3::ZERO }],
    }
}

/// What the part with that number looks like, round where it hangs.
pub fn leaf(kind: Holds, h: Vec3, paint: P, n: usize) -> BlockModel {
    let m = BlockModel::new();
    let handle = if paint == P::Steel { P::Dark } else { P::Steel };
    match (way(kind), n) {
        (None, _) => m,
        (Some(Way::Lid), 0) => {
            // The hole, with a rim round it.
            let m = m.cube(P::Dark, [0.0, 0.0, 0.0], [h.x * 1.8, 0.012, h.z * 1.8]);
            // In the boot of a car there is what nobody takes: a spare wheel, a can, and the rope it was all tied down with.
            let m = if kind == Holds::Trunk {
                m.cylinder(P::Rubber, [h.x * 0.42, 0.035, 0.0], [h.z * 1.5, 0.09, h.z * 1.5]).rotated([0.0, 20.0, 7.0]).cylinder(P::Iron, [h.x * 0.42, 0.055, 0.0], [h.z * 0.7, 0.07, h.z * 0.7]).rotated([0.0, 20.0, 7.0])
                    .cube(P::Carpet, [-h.x * 0.5, 0.05, h.z * 0.2], [0.17, 0.12, 0.26]).rotated([0.0, -24.0, 0.0]).segment(P::Linen, [-h.x * 0.72, 0.03, -h.z * 0.6], [-h.x * 0.1, 0.03, -h.z * 0.35], 0.025)
            } else { m };
            [-1.0_f32, 1.0].into_iter().fold(m, |m, s| m.cube(paint, [s * h.x * 0.95, 0.008, 0.0], [h.x * 0.1, 0.03, h.z * 1.99]).cube(paint, [0.0, 0.006, s * h.z * 0.95], [h.x * 1.8, 0.026, h.z * 0.1]))
        }
        (Some(Way::Lid), _) => m.cube(paint, [0.0, 0.0, h.z], [h.x * 1.98, THICK, h.z * 1.98]).cube(handle, [0.0, 0.0, h.z * 1.98], [0.14, 0.02, 0.05]),
        (Some(Way::Drawer), _) => {
            let (_, d) = drawer(kind, h);
            let t = 0.02;
            // Open above, and dark at the bottom.
            let m = m.cube(paint, [0.0, 0.0, d.z - t / 2.0], [d.x * 2.0, d.y * 2.0, t]).cube(P::Dark, [0.0, -d.y * 0.7, -t / 2.0], [d.x * 1.9, 0.012, d.z * 2.0 - t]);
            [-1.0_f32, 1.0].into_iter().fold(m, |m, s| m.cube(paint, [s * (d.x * 0.95), -d.y * 0.15, -t / 2.0], [t, d.y * 1.5, d.z * 2.0 - t - 0.002])).cube(handle, [0.0, d.y * 0.2, d.z + 0.012], [0.12, 0.02, 0.03])
        }
        (Some(Way::Door | Way::Doors), 0) => {
            let m = m.cube(P::Dark, [0.0, 0.0, 0.0], [h.x * 1.84, h.y * 1.88, 0.012]);
            // Bare shelves in the dark, and the frame.
            let many = if h.y > 0.6 { 3 } else { 1 };
            let m = (1..=many).fold(m, |m, i| m.cube(P::Slate, [0.0, h.y * (i as f32 / (many + 1) as f32 * 1.88 - 0.94), 0.006], [h.x * 1.8, 0.022, 0.02]));
            [-1.0_f32, 1.0].into_iter().fold(m, |m, s| m.cube(paint, [s * h.x * 0.95, 0.0, 0.006], [h.x * 0.1, h.y * 1.99, 0.026]).cube(paint, [0.0, s * h.y * 0.965, 0.004], [h.x * 1.8, h.y * 0.07, 0.022]))
        }
        (Some(w), n) => {
            let wide = if w == Way::Doors { h.x * 0.98 } else { h.x * 1.98 };
            let s = if n == 1 { 1.0 } else { -1.0 };
            m.cube(paint, [s * wide / 2.0, 0.0, 0.0], [wide, h.y * 1.96, THICK]).cube(handle, [s * (wide - 0.06), 0.0, THICK / 2.0 + 0.012], [0.025, (h.y * 0.4).min(0.3), 0.03])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_is_looted_shows_it_and_no_two_faces_of_it_fight() {
        for kind in Holds::ALL {
            for h in [Vec3::new(0.38, 0.9, 0.36), Vec3::new(0.8, 0.5, 0.31), Vec3::new(0.25, 0.2, 0.2)] {
                let all = hinges(kind, h);
                assert_eq!(all.is_empty(), kind == Holds::Pump, "{kind:?}");
                for n in 0..all.len() {
                    let m = leaf(kind, h, P::Oak, n);
                    assert!(!m.parts.is_empty(), "{kind:?} {n}");
                    let fights = oz_core::flush::fights(&m.parts, oz_core::flush::MODEL_GAP);
                    assert!(fights.is_empty(), "{kind:?} {n}: {fights:?}");
                }
                // A door ends beside the thing and not in it: it opens toward whoever stands before it.
                if let Some(w) = way(kind) && w != Way::Drawer { for d in &all[1..] {
                    let (at, turn) = d.at(1.0);
                    let tip = at + turn * if w == Way::Lid { Vec3::Z * h.z } else { Vec3::X * -at.x.signum() * h.x };
                    assert!(if w == Way::Lid { tip.y > h.y } else { tip.z > h.z }, "{kind:?} opens into itself: {tip}");
                } }
            }
        }
    }
}
