//! What everything that is driven looks like: its body with what is inside it, and for themselves all the
//! parts that move: doors, lids, wheels, what one steers with and what one treads on. Built round the
//! numbers in [`crate::data::cabins`], so that people fit into it.

use crate::{data::cabins::{BAGS, CUSHION, Door, Hinge, Part, Place, SADDLE, Space}, sim::chunk::CarKind};
use super::ride::How;
use glam::{Quat, Vec3};
use oz_core::model::{BlockModel, Paint as P};
use std::f32::consts::TAU;

/// Two ways to say what a car is made of, that read like a drawing of it.
trait Drawn: Sized {
    /// A block from one corner to the opposite one.
    fn slab(self, paint: P, from: [f32; 3], to: [f32; 3]) -> Self;
    /// The same on both sides: given for the right one.
    fn slabs(self, paint: P, from: [f32; 3], to: [f32; 3]) -> Self;
    /// A bar between two points, on both sides.
    fn bars(self, paint: P, from: [f32; 3], to: [f32; 3], thick: f32) -> Self;
    /// A round thing that looks ahead or back, on both sides.
    fn rounds(self, paint: P, at: [f32; 3], wide: f32, deep: f32) -> Self;
}

impl Drawn for BlockModel {
    fn slab(self, paint: P, a: [f32; 3], b: [f32; 3]) -> Self {
        let mid = |i: usize| (a[i] + b[i]) / 2.0;
        let size = |i: usize| (a[i] - b[i]).abs();
        self.cube(paint, [mid(0), mid(1), mid(2)], [size(0), size(1), size(2)])
    }
    fn slabs(self, paint: P, a: [f32; 3], b: [f32; 3]) -> Self {
        self.slab(paint, a, b).slab(paint, [-a[0], a[1], a[2]], [-b[0], b[1], b[2]])
    }
    fn bars(self, paint: P, a: [f32; 3], b: [f32; 3], thick: f32) -> Self {
        self.segment(paint, a, b, thick).segment(paint, [-a[0], a[1], a[2]], [-b[0], b[1], b[2]], thick)
    }
    fn rounds(self, paint: P, at: [f32; 3], wide: f32, deep: f32) -> Self {
        self.cylinder(paint, at, [wide, deep, wide]).rotated([90.0, 0.0, 0.0]).cylinder(paint, [-at[0], at[1], at[2]], [wide, deep, wide]).rotated([90.0, 0.0, 0.0])
    }
}

fn b() -> BlockModel { BlockModel::new() }

/// A place to sit: a cushion on a frame, and a back that leans as whoever sits there does.
fn seat(m: BlockModel, p: &Place, wide: f32, cloth: P) -> BlockModel {
    let h = p.hips;
    let (top, turn) = (h.y - CUSHION, Quat::from_rotation_x(p.leans));
    let back = |x: f32, up: f32, behind: f32| (h + turn * Vec3::new(x, up, behind)).to_array();
    let lean = p.leans.to_degrees();
    m.cube(cloth, [h.x, top - 0.055, h.z - 0.05], [wide, 0.11, 0.50]).cube(P::Iron, [h.x, (top - 0.11 + p.floor) / 2.0, h.z - 0.02], [wide * 0.8, top - 0.11 - p.floor, 0.34])
        // The back: the lower part of it bears the small of the back, the upper one the shoulders.
        .cube(cloth, back(0.0, 0.14, 0.215), [wide * 0.96, 0.36, 0.11]).rotated([lean, 0.0, 0.0])
        .cube(cloth, back(0.0, 0.46, 0.245), [wide * 0.90, 0.28, 0.11]).rotated([lean, 0.0, 0.0])
        .cube(P::Dark, back(0.0, 0.29, 0.29), [wide * 0.86, 0.50, 0.03]).rotated([lean, 0.0, 0.0])
        // A seam, and where the cloth has given up.
        .cube(P::Walnut, [h.x, top + 0.001, h.z - 0.22], [wide * 0.82, 0.006, 0.02])
}

/// Half as wide as one is inside, and what is over the road at the bottom of its windows.
fn belt(kind: CarKind) -> f32 {
    match kind { CarKind::Hatch => 0.95, CarKind::Pickup => 1.20, CarKind::Van => 1.28, CarKind::Truck => 1.70, CarKind::Bike => 0.0 }
}

/// Everything soft one sits on: what gives a little.
pub fn seats(kind: CarKind) -> BlockModel {
    let (front, rear) = match kind {
        CarKind::Hatch => ((0.56, P::Canvas), (0.72, P::Ochre)),
        CarKind::Pickup => ((0.82, P::Burnt), (0.0, P::Burnt)),
        CarKind::Van => ((0.66, P::Petrol), (0.70, P::Burnt)),
        CarKind::Truck => ((0.92, P::Burnt), (0.0, P::Burnt)),
        CarKind::Bike => {
            // One long saddle, higher behind.
            let [one, two] = [0, 1].map(|n| kind.place(n).hips);
            return b().cube(P::Burnt, [0.0, one.y - SADDLE - 0.045, 0.20], [0.15, 0.09, 0.50]).cube(P::Burnt, [0.0, two.y - SADDLE - 0.045, 0.66], [0.17, 0.09, 0.44]);
        }
    };
    kind.cabin().places.iter().fold(b(), |m, p| match p.space {
        Space::Front => seat(m, p, front.0, front.1),
        Space::Rear => seat(m, p, rear.0, rear.1),
        _ => m.cube(P::Canvas, [p.hips.x + 0.01 * p.hips.x.signum(), p.hips.y - CUSHION + 0.005, p.hips.z], [0.40, 0.08, 0.56]),
    })
}

/// Everything of it that does not move, and is hard, facing away from +Z; its middle is on the ground.
pub fn hull(kind: CarKind, paint: P, worn: bool) -> BlockModel {
    let patch = if worn { P::Rust } else { paint };
    let places = kind.cabin().places;
    match kind {
        CarKind::Hatch => {
            let m = b()
                // Underneath, and the floor inside.
                .slab(P::Dark, [-0.76, 0.18, -1.12], [0.76, 0.26, 1.16]).slab(P::Dark, [-0.58, 0.20, -1.86], [0.58, 0.34, -1.13]).slab(P::Dark, [-0.58, 0.30, 1.17], [0.58, 0.40, 1.86]).slab(P::Carpet, [-0.56, 0.44, 1.18], [0.56, 0.48, 1.88])
                .slabs(paint, [0.77, 0.17, -0.94], [0.85, 0.235, 1.12])
                // The front: wings over the wheels, what is under the bonnet, a grille and a bumper.
                .slabs(paint, [0.765, 0.69, -1.90], [0.86, 0.94, -0.755]).slabs(paint, [0.79, 0.24, -0.945], [0.855, 0.69, -0.76]).slabs(paint, [0.77, 0.30, -1.905], [0.85, 0.685, -1.67])
                .slab(P::Dark, [-0.755, 0.35, -1.14], [0.755, 0.965, -1.10]).slabs(P::Dark, [0.735, 0.262, -1.105], [0.765, 0.72, -0.90]).slab(paint, [-0.78, 0.44, -1.93], [0.78, 0.93, -1.88]).slab(P::Dark, [-0.44, 0.60, -1.945], [0.44, 0.80, -1.92]).slab(P::Iron, [-0.44, 0.69, -1.95], [0.44, 0.71, -1.93])
                .slab(P::Iron, [-0.86, 0.30, -1.95], [0.86, 0.46, -1.87]).slab(paint, [-0.74, 0.935, -1.93], [0.74, 0.955, -1.88])
                .rounds(P::Iron, [0.62, 0.70, -1.93], 0.24, 0.04).rounds(P::Cream, [0.62, 0.70, -1.945], 0.19, 0.03)
                // The windscreen's frame: a sill, two posts and a bar, and the roof over all.
                .slab(paint, [-0.80, 0.95, -1.12], [0.80, 0.985, -1.02]).bars(paint, [0.79, 0.97, -1.05], [0.73, 1.68, -0.56], 0.038).slab(paint, [-0.77, 1.68, -0.60], [0.77, 1.74, 1.88])
                .slabs(paint, [0.775, 1.625, -0.52], [0.815, 1.66, 1.86])
                // Between the doors, and behind them.
                .slabs(paint, [0.745, 0.26, 0.24], [0.785, 1.66, 0.295]).slabs(paint, [0.75, 0.26, 1.125], [0.79, 0.70, 1.15]).slabs(paint, [0.785, 0.70, 1.13], [0.85, 0.95, 1.90]).slabs(patch, [0.77, 0.30, 1.81], [0.85, 0.70, 1.90])
                .slabs(paint, [0.77, 0.95, 1.13], [0.825, 1.63, 1.27]).slabs(paint, [0.77, 0.95, 1.74], [0.825, 1.63, 1.89]).slabs(P::Dark, [0.60, 0.40, 1.12], [0.64, 0.92, 1.88])
                .slab(paint, [-0.78, 0.44, 1.87], [0.78, 0.60, 1.925]).slab(P::Iron, [-0.86, 0.30, 1.87], [0.86, 0.45, 1.95]).slabs(P::Red, [0.765, 0.76, 1.89], [0.845, 0.98, 1.925]).slab(P::Cream, [-0.18, 0.47, 1.93], [0.18, 0.57, 1.945])
                .slab(P::Cream, [-0.18, 0.33, -1.96], [0.18, 0.43, -1.945])
                .cylinder(P::Steel, [0.48, 0.24, 1.82], [0.06, 0.24, 0.06]).rotated([90.0, 0.0, 0.0])
                // Two rails on the roof, and what is tied to them.
                .slabs(P::Iron, [0.58, 1.72, -0.20], [0.61, 1.75, 1.50]);
            let m = dash(m, kind, 0.76, 0.74, 0.99, -1.09, -0.76);
            let m = engine(m, 0.46, 0.42, 0.88, -1.80, -1.16);
            // Between the seats: a lever and a hand brake.
            m.slab(P::Dark, [-0.09, 0.26, -0.62], [0.09, 0.40, 0.16]).segment(P::Iron, [0.0, 0.38, -0.46], [0.0, 0.62, -0.40], 0.018).shard(P::Dark, [0.0, 0.64, -0.395], [0.055, 0.055, 0.055]).segment(P::Iron, [0.0, 0.42, 0.02], [0.0, 0.50, -0.20], 0.03)
        }
        CarKind::Pickup => {
            let m = b()
                .slabs(P::Dark, [0.38, 0.40, -2.30], [0.52, 0.52, 2.36]).slab(P::Dark, [-0.86, 0.46, -1.30], [0.86, 0.53, 0.0]).slabs(paint, [0.87, 0.40, -1.28], [0.965, 0.47, -0.02])
                // Wings, a high bonnet, and iron before it all.
                .slabs(paint, [0.85, 0.93, -2.38], [0.98, 1.17, -1.075]).slabs(paint, [0.87, 0.47, -1.29], [0.965, 0.93, -1.08]).slabs(paint, [0.86, 0.56, -2.38], [0.965, 0.93, -2.18])
                .slab(P::Dark, [-0.85, 0.53, -1.325], [0.85, 1.165, -1.285]).slabs(P::Dark, [0.70, 0.735, 0.89], [0.904, 0.915, 1.81]).slab(paint, [-0.86, 0.56, -2.40], [0.86, 1.14, -2.34]).slab(P::Dark, [-0.52, 0.72, -2.415], [0.52, 1.02, -2.385]).slab(paint, [-0.52, 0.85, -2.42], [0.52, 0.89, -2.40])
                .slab(P::Iron, [-0.98, 0.44, -2.45], [0.98, 0.64, -2.36]).bars(P::Iron, [0.50, 0.62, -2.435], [0.50, 1.08, -2.435], 0.05).slab(P::Iron, [-0.525, 1.05, -2.45], [0.525, 1.095, -2.41])
                .rounds(P::Iron, [0.70, 0.90, -2.395], 0.25, 0.05).rounds(P::Cream, [0.70, 0.90, -2.41], 0.20, 0.05)
                // The cab.
                .slab(paint, [-0.93, 1.165, -1.30], [0.93, 1.20, -1.17]).bars(paint, [0.905, 1.19, -1.20], [0.85, 2.0, -0.84], 0.038).slab(paint, [-0.88, 1.985, -0.90], [0.88, 2.05, 0.02]).slabs(paint, [0.885, 1.94, -0.78], [0.925, 1.99, 0.0])
                .slab(paint, [-0.93, 0.53, -0.055], [0.93, 1.24, -0.01]).slabs(paint, [0.80, 1.24, -0.055], [0.93, 1.99, -0.01]).slab(paint, [-0.80, 1.88, -0.05], [0.80, 1.99, -0.015])
                // The bed, its sides over the wheels, a bench down each of them.
                .slab(P::Planks, [-0.895, 0.69, 0.01], [0.895, 0.74, 2.37]).slab(P::Dark, [-0.88, 0.62, 0.02], [0.88, 0.69, 2.35])
                .slabs(paint, [0.90, 0.92, 0.0], [0.98, 1.25, 2.375]).slabs(patch, [0.905, 0.56, 0.005], [0.975, 0.92, 0.88]).slabs(paint, [0.905, 0.56, 1.82], [0.975, 0.92, 2.375]).slabs(P::Iron, [0.89, 1.25, 0.03], [0.985, 1.275, 2.36])
                .slab(P::Iron, [-0.98, 0.44, 2.37], [0.98, 0.60, 2.45]).slabs(P::Red, [0.91, 0.94, 2.36], [0.97, 1.18, 2.40]).slab(P::Cream, [-0.18, 0.47, 2.44], [0.18, 0.57, 2.455]);
            let m = benches(m, places, 0.44, 0.895, 0.34, 1.98);
            // What the lamps over the cab stand on, and a can that is always half full.
            let m = m.bars(P::Iron, [0.84, 1.27, 0.06], [0.84, 2.10, 0.06], 0.05).slab(P::Iron, [-0.865, 2.08, 0.035], [0.865, 2.125, 0.085]).rounds(P::Iron, [0.40, 2.17, 0.05], 0.13, 0.08).rounds(P::Mustard, [0.40, 2.17, 0.02], 0.10, 0.06)
                .slab(P::Carpet, [-0.16, 0.74, 0.06], [0.16, 1.14, 0.24]).slab(P::Iron, [-0.05, 1.14, 0.10], [0.05, 1.19, 0.20]);
            let m = dash(m, kind, 0.855, 0.96, 1.215, -1.25, -1.05);
            let m = engine(m, 0.5, 0.62, 1.08, -2.26, -1.40);
            m.slab(P::Dark, [-0.10, 0.53, -0.96], [0.10, 0.64, -0.62]).segment(P::Iron, [0.0, 0.62, -0.84], [0.0, 1.0, -0.74], 0.02).shard(P::Dark, [0.0, 1.02, -0.735], [0.06, 0.06, 0.06])
        }
        CarKind::Van => {
            let m = b()
                .slabs(P::Dark, [0.40, 0.36, -2.40], [0.55, 0.46, 2.46]).slab(P::Lino, [-0.90, 0.46, -1.54], [0.90, 0.52, 2.46]).slab(P::Dark, [-0.68, 0.46, -2.0], [0.68, 0.52, -1.54])
                // Over the front wheels one's feet go beside.
                .slabs(P::Dark, [0.745, 0.52, -1.99], [0.93, 0.82, -1.68])
                .slabs(paint, [0.90, 0.82, -2.49], [1.0, 1.26, -1.625]).slabs(paint, [0.91, 0.40, -2.50], [0.99, 0.82, -2.41]).slab(P::Dark, [-0.90, 0.52, -2.0], [0.90, 1.255, -1.96])
                .slab(paint, [-0.90, 0.50, -2.51], [0.90, 1.22, -2.46]).slab(P::Dark, [-0.50, 0.70, -2.525], [0.50, 0.90, -2.50]).slab(P::Iron, [-1.0, 0.38, -2.55], [1.0, 0.58, -2.47]).rounds(P::Iron, [0.72, 0.84, -2.51], 0.26, 0.04).rounds(P::Cream, [0.72, 0.84, -2.525], 0.21, 0.035).slab(P::Cream, [-0.18, 0.43, -2.56], [0.18, 0.53, -2.545])
                // The windscreen, the roof, and the walls with a hole for each door.
                .slab(paint, [-0.93, 1.27, -2.0], [0.93, 1.305, -1.92]).bars(paint, [0.93, 1.29, -1.95], [0.89, 2.13, -1.40], 0.038).slab(paint, [-0.955, 2.12, -1.44], [0.955, 2.20, 2.53]).slabs(paint, [0.90, 2.10, -1.30], [0.955, 2.14, -0.66])
                .slabs(paint, [0.93, 0.44, -0.65], [0.995, 2.12, -0.275]).slabs(paint, [0.93, 0.82, 0.81], [0.995, 2.12, 2.47]).slabs(patch, [0.935, 0.44, 0.815], [0.99, 0.82, 1.23]).slabs(paint, [0.935, 0.44, 2.07], [0.99, 0.82, 2.47]).slabs(P::Dark, [0.70, 0.52, 1.24], [0.93, 0.80, 2.06])
                .slabs(P::Iron, [0.955, 2.075, -0.26], [0.99, 2.12, 0.80]).slabs(P::Dark, [0.91, 0.40, -0.26], [0.985, 0.46, 0.81])
                .slabs(P::Red, [0.93, 0.94, 2.46], [0.985, 1.30, 2.51]).slab(P::Iron, [-1.0, 0.34, 2.47], [1.0, 0.49, 2.55])
                // What the firm was called, once.
                .slabs(P::Cream, [0.99, 1.12, 0.90], [1.001, 1.62, 2.36]).slabs(P::Coral, [0.995, 1.30, 1.0], [1.005, 1.42, 2.26])
                // A wall of boards behind the seats, and what is left of a load.
                .slab(P::Wood, [-0.92, 0.52, 0.79], [0.92, 1.02, 0.83]).slab(P::Oak, [-0.66, 0.52, 1.30], [-0.10, 0.94, 1.80]).slab(P::Tan, [0.02, 0.52, 1.10], [0.58, 0.86, 1.60]).slab(P::Tan, [0.12, 0.86, 1.18], [0.50, 1.12, 1.54]).slab(P::Navy, [-0.60, 0.94, 1.36], [-0.16, 1.02, 1.74]);
            let m = dash(m, kind, 0.90, 1.08, 1.31, -1.955, -1.64);
            let m = engine(m, 0.42, 0.62, 1.12, -2.44, -2.04);
            m.segment(P::Iron, [0.0, 0.52, -1.50], [0.0, 1.0, -1.40], 0.02).shard(P::Dark, [0.0, 1.02, -1.395], [0.06, 0.06, 0.06])
        }
        CarKind::Truck => {
            let m = b()
                .slabs(P::Dark, [0.36, 0.62, -3.55], [0.54, 0.80, 3.58]).slab(P::Dark, [-1.04, 0.88, -2.55], [1.04, 0.96, -1.03])
                // A long nose between two wings, each of them over its wheel.
                .slab(paint, [-0.63, 0.86, -3.60], [0.63, 1.05, -2.56]).slabs(paint, [0.60, 1.05, -3.60], [0.63, 1.60, -2.56]).slab(P::Dark, [-1.05, 0.96, -2.56], [1.05, 1.655, -2.52])
                .slabs(paint, [0.64, 1.10, -3.52], [1.19, 1.16, -2.68]).bars_flat(paint, 0.915, [1.13, -3.52], [0.90, -3.68], 0.55).bars_flat(paint, 0.915, [1.13, -2.68], [0.80, -2.50], 0.55)
                .slab(P::Steel, [-0.60, 0.90, -3.66], [0.60, 1.60, -3.60]).slab(P::Dark, [-0.52, 0.98, -3.675], [0.52, 1.52, -3.65]);
            let m = (0..6).fold(m, |m, i| { let x = -0.42 + i as f32 * 0.168; m.slab(P::Steel, [x - 0.018, 0.98, -3.69], [x + 0.018, 1.52, -3.66]) });
            let m = m.slab(P::Iron, [-1.2, 0.55, -3.70], [1.2, 0.83, -3.62]).rounds(P::Iron, [0.90, 1.30, -3.42], 0.28, 0.20).rounds(P::Cream, [0.90, 1.30, -3.53], 0.23, 0.03).bars(P::Iron, [0.90, 1.15, -3.42], [0.90, 1.20, -3.42], 0.06).slab(P::Cream, [-0.18, 0.62, -3.715], [0.18, 0.74, -3.695])
                // The cab: steps up to it, a screen in two halves, and a wall behind.
                .slabs(P::Iron, [1.02, 0.50, -2.36], [1.20, 0.55, -1.12]).slabs(P::Dark, [1.02, 0.55, -2.34], [1.05, 0.88, -1.14]).slabs(paint, [1.045, 0.86, -2.33], [1.115, 0.925, -1.03])
                .slab(paint, [-1.09, 1.655, -2.56], [1.09, 1.70, -2.40]).slabs(paint, [1.05, 0.93, -2.52], [1.115, 1.68, -2.30]).bars(paint, [1.055, 1.69, -2.44], [1.02, 2.46, -2.14], 0.045).segment(paint, [0.0, 1.69, -2.44], [0.0, 2.46, -2.14], 0.045)
                .slab(paint, [-1.08, 2.45, -2.20], [1.08, 2.52, -1.0]).slab(paint, [-1.08, 2.50, -2.28], [1.08, 2.53, -2.02]).slabs(paint, [1.045, 2.425, -2.06], [1.085, 2.46, -1.02])
                .slab(paint, [-1.09, 0.96, -1.07], [1.09, 1.74, -1.02]).slabs(paint, [0.46, 1.74, -1.065], [1.09, 2.45, -1.025]).slab(paint, [-0.46, 2.30, -1.06], [0.46, 2.45, -1.03]).slabs(paint, [1.05, 1.02, -1.18], [1.115, 2.44, -1.03])
                .cylinder(P::Steel, [1.02, 1.90, -0.95], [0.12, 1.90, 0.12]).cylinder(P::Dark, [1.02, 2.86, -0.95], [0.10, 0.04, 0.10]).slab(P::Iron, [0.93, 1.40, -1.02], [1.11, 1.45, -0.88]).cylinder(P::Gold, [-0.4, 2.60, -1.8], [0.09, 0.5, 0.09]).rotated([90.0, 0.0, 0.0]).cone(P::Gold, [-0.4, 2.60, -2.12], [0.17, 0.16, 0.17]).rotated([90.0, 0.0, 0.0])
                // The bed: planks, boards for sides, and slats toward the cab.
                .slab(P::Planks, [-1.18, 0.96, -0.84], [1.18, 1.02, 3.58]).slabs(P::Iron, [0.60, 0.80, -0.82], [0.70, 0.96, 3.56])
                .slabs(P::Wood, [1.11, 1.02, -0.84], [1.17, 1.26, 3.58]).slabs(P::Wood, [1.11, 1.29, -0.84], [1.17, 1.55, 3.58]).slabs(patch, [1.105, 1.02, -0.855], [1.19, 1.60, -0.78]).slabs(paint, [1.105, 1.02, 3.50], [1.19, 1.60, 3.59]).slabs(paint, [1.17, 1.02, 1.72], [1.195, 1.56, 1.80]);
            let m = (0..5).fold(m, |m, i| { let y = 1.08 + i as f32 * 0.24; m.slab(P::Wood, [-1.10, y, -0.83], [1.10, y + 0.15, -0.79]) });
            let m = m.slabs(P::Iron, [0.98, 1.02, -0.79], [1.04, 2.20, -0.74])
                // Rungs under the boards, and a tank on the other side of them.
                .slabs(P::Iron, [1.12, 0.52, 0.22], [1.20, 0.56, 0.68]).slabs(P::Iron, [1.14, 0.56, 0.22], [1.17, 0.96, 0.26]).slabs(P::Iron, [1.14, 0.56, 0.64], [1.17, 0.96, 0.68])
                .cylinder(P::Steel, [1.0, 0.64, -0.42], [0.40, 0.66, 0.40]).rotated([90.0, 0.0, 0.0]).cylinder(P::Steel, [1.10, 0.835, -0.42], [0.10, 0.03, 0.10]).slab(P::Oak, [-1.16, 0.50, -0.76], [-0.78, 0.88, -0.10])
                .slab(P::Iron, [-1.2, 0.60, 3.58], [1.2, 0.78, 3.70]).slabs(P::Red, [0.90, 0.80, 3.585], [1.12, 0.92, 3.64]).slab(P::Cream, [-0.18, 0.82, 3.60], [0.18, 0.92, 3.62]).slabs(P::Rubber, [0.80, 0.40, 3.40], [1.18, 0.94, 3.42]);
            let m = benches(m, places, 0.61, 1.105, -0.10, 3.10);
            let m = dash(m, kind, 1.045, 1.42, 1.69, -2.51, -2.22);
            let m = engine(m, 0.48, 1.06, 1.52, -3.52, -2.66);
            m.segment(P::Iron, [0.0, 0.96, -2.12], [0.0, 1.36, -2.05], 0.024).shard(P::Dark, [0.0, 1.38, -2.045], [0.07, 0.07, 0.07])
        }
        CarKind::Bike => {
            // What turns with the front wheel is [`bars`].
            let (one, two) = (&places[0], &places[1]);
            b().bars(P::Steel, [0.075, 0.34, 0.76], [0.075, 0.44, 0.22], 0.05).segment(paint, [0.0, 0.40, 0.20], [0.0, 0.80, 0.44], 0.06).segment(paint, [0.0, 0.42, -0.20], [0.0, 0.95, -0.44], 0.065).segment(paint, [0.0, 0.36, -0.22], [0.0, 0.40, 0.22], 0.06).segment(paint, [0.0, 0.78, -0.40], [0.0, 0.80, 0.80], 0.055)
                .bars(P::Steel, [0.09, 0.42, 0.66], [0.09, 0.80, 0.56], 0.04)
                .cube(P::Gunmetal, [0.0, 0.46, 0.0], [0.22, 0.20, 0.36]).cube(P::Steel, [0.0, 0.64, -0.06], [0.16, 0.18, 0.20]).cube(P::Dark, [0.0, 0.60, -0.06], [0.20, 0.015, 0.24]).cube(P::Dark, [0.0, 0.65, -0.06], [0.20, 0.015, 0.24]).cube(P::Dark, [0.0, 0.70, -0.06], [0.20, 0.015, 0.24]).cylinder(P::Steel, [0.115, 0.46, 0.02], [0.17, 0.03, 0.17]).rotated([0.0, 0.0, 90.0])
                // Tank, saddle and tail.
                .cube(paint, [0.0, 0.885, -0.20], [0.19, 0.18, 0.32]).cube(P::Cream, [0.0, 0.885, -0.20], [0.196, 0.05, 0.22])
                .cube(paint, [0.0, 0.80, 0.94], [0.17, 0.03, 0.34]).cube(P::Red, [0.0, 0.84, 1.105], [0.10, 0.06, 0.02])
                .cylinder(P::Steel, [0.125, 0.56, 0.68], [0.08, 0.44, 0.08]).rotated([80.0, 0.0, 0.0]).segment(P::Steel, [0.12, 0.62, -0.17], [0.125, 0.52, 0.48], 0.035)
                // Pegs, one's own and those behind.
                .segment(P::Iron, [-0.27, one.floor - 0.02, one.hips.z - one.ahead], [0.27, one.floor - 0.02, one.hips.z - one.ahead], 0.03).segment(P::Iron, [-0.31, two.floor - 0.02, two.hips.z - two.ahead], [0.31, two.floor - 0.02, two.hips.z - two.ahead], 0.028)
                // What one has with one, in a box behind.
                .slab(P::Oak, [-0.16, 0.86, 0.895], [0.16, 1.0, 1.075]).slabs(P::Canvas, [0.09, BAGS[0].y, BAGS[0].z], [BAGS[1].x, 0.82, 1.06])
                // Straps round the bags beside it, with a buckle each.
                .slabs(P::Walnut, [0.085, 0.76, BAGS[0].z - 0.006], [BAGS[1].x + 0.008, 0.785, 1.066]).slabs(P::Steel, [BAGS[1].x + 0.004, 0.752, 0.945], [BAGS[1].x + 0.014, 0.793, 0.975])
        }
    }
}

/// Bars that lie flat across, on both sides: what slopes down before and behind a wing.
trait Flat { fn bars_flat(self, paint: P, x: f32, from: [f32; 2], to: [f32; 2], wide: f32) -> Self; }
impl Flat for BlockModel {
    fn bars_flat(self, paint: P, x: f32, from: [f32; 2], to: [f32; 2], wide: f32) -> Self { self.plate(paint, x, from, to, wide, 0.05).plate(paint, -x, from, to, wide, 0.05) }
}

/// Along both sides of a bed: planks on legs, with a cushion where people sit.
fn benches(m: BlockModel, places: &[Place], inner: f32, outer: f32, front: f32, back: f32) -> BlockModel {
    let Some(p) = places.iter().find(|p| !p.space.is_closed()) else { return m };
    let top = p.hips.y - CUSHION;
    let m = m.slabs(P::Oak, [inner, top - 0.075, front], [outer, top - 0.035, back]);
    [front + 0.06, (front + back) / 2.0, back - 0.06].into_iter().fold(m, |m, z| m.slabs(P::Iron, [inner + 0.10, p.floor, z - 0.02], [inner + 0.14, top - 0.075, z + 0.02]))
}

/// The dashboard: a shelf from wall to wall, dials before whoever drives, a radio and a drawer.
fn dash(m: BlockModel, kind: CarKind, wide: f32, low: f32, high: f32, front: f32, back: f32) -> BlockModel {
    let w = kind.cabin().wheel.mid;
    m.slab(P::Dark, [-wide, low + 0.03, front], [wide, high, back]).slab(P::Walnut, [-wide + 0.02, low, front + 0.01], [wide - 0.02, low + 0.035, back + 0.012])
        .slab(P::Polymer, [w.x - 0.17, high - 0.01, back - 0.14], [w.x + 0.17, high + 0.045, back + 0.015])
        .cylinder(P::Glass, [w.x - 0.075, high - 0.035, back + 0.012], [0.10, 0.012, 0.10]).rotated([90.0, 0.0, 0.0]).cylinder(P::Glass, [w.x + 0.075, high - 0.035, back + 0.012], [0.10, 0.012, 0.10]).rotated([90.0, 0.0, 0.0])
        .cube(P::Glow, [w.x - 0.075, high - 0.025, back + 0.0215], [0.008, 0.045, 0.004]).rotated([0.0, 0.0, 28.0]).cube(P::Glow, [w.x + 0.075, high - 0.025, back + 0.0215], [0.008, 0.045, 0.004]).rotated([0.0, 0.0, -40.0])
        .cube(P::Steel, [0.0, high - 0.08, back + 0.006], [0.20, 0.07, 0.014]).cube(P::Dark, [-0.01, high - 0.075, back + 0.015], [0.11, 0.025, 0.006]).cube(P::Walnut, [-w.x, high - 0.10, back + 0.005], [0.32, 0.12, 0.012]).cube(P::Steel, [-w.x, high - 0.06, back + 0.014], [0.05, 0.015, 0.01])
}

/// What is under the bonnet.
fn engine(m: BlockModel, wide: f32, low: f32, high: f32, front: f32, back: f32) -> BlockModel {
    let (z, long, tall) = ((front + back) / 2.0, back - front, high - low);
    m.cube(P::Gunmetal, [0.0, low + tall * 0.4, z], [wide, tall * 0.8, long * 0.8]).cube(P::Rust, [-0.04, high - tall * 0.12, z], [wide * 0.45, tall * 0.16, long * 0.7]).cylinder(P::Dark, [0.02, high - 0.02, z + long * 0.1], [0.20, 0.05, 0.20])
        .cube(P::Iron, [0.0, low + tall * 0.45, front + 0.02], [wide * 1.3, tall * 0.8, 0.05]).cube(P::Dark, [wide * 0.72, low + tall * 0.6, back - 0.14], [0.14, 0.18, 0.20]).cube(P::Red, [wide * 0.72 + 0.03, low + tall * 0.6 + 0.10, back - 0.10], [0.03, 0.025, 0.03]).segment(P::Copper, [wide * 0.70, low + tall * 0.6 + 0.10, back - 0.16], [0.12, high - 0.06, z], 0.018)
        .segment(P::Rubber, [-wide * 0.5, high - 0.12, front + 0.05], [-0.06, high - 0.06, z], 0.045)
}

/// Metres the front post of a door's window leans back over its height.
fn slants(kind: CarKind) -> f32 { match kind { CarKind::Hatch => 0.26, CarKind::Pickup => 0.24, CarKind::Van => 0.27, _ => 0.20 } }
/// How wide that post is: it is before the eyes of whoever drives.
const SLIM: f32 = 0.03;
/// How deep a door is, from the skin to the card inside.
const DOOR_SKIN: f32 = 0.022;
/// Where on a door its handle outside is: from its rear edge, and under the window.
const HANDLE: (f32, f32) = (0.12, 0.10);
/// The same inside, where a hand pulls it shut: a strap.
const STRAP: (f32, f32) = (0.34, 0.12);

/// Where a hand takes hold of it, as the car sees it while it is shut: outside, and inside.
pub fn handles(kind: CarKind, d: &Door) -> [Vec3; 2] {
    let (s, up, back) = (d.mid.x.signum(), belt(kind), d.mid.z + d.half.z);
    let slides = matches!(d.hinge, Hinge::Slides { .. });
    let along = |from: f32| if slides { d.mid.z - d.half.z + from } else { back - from };
    [Vec3::new(d.mid.x + s * (d.half.x + 0.03), up - HANDLE.1, along(HANDLE.0)), Vec3::new(d.mid.x - s * (d.half.x + 0.035), up - STRAP.1, along(STRAP.0))]
}

/// A door as it is when it is shut, about the middle of the car; `None` where one climbs.
pub fn door(kind: CarKind, seat: u8, paint: P, worn: bool) -> Option<BlockModel> {
    let d = kind.doors().get(usize::from(seat)).filter(|d| d.inside)?;
    let (s, up) = (d.mid.x.signum(), belt(kind));
    let (low, high) = (d.mid.y - d.half.y, d.mid.y + d.half.y);
    let (front, back) = (d.mid.z - d.half.z + 0.006, d.mid.z + d.half.z - 0.006);
    let (skin, card) = ((d.mid.x, d.mid.x + s * d.half.x), (d.mid.x - s * d.half.x, d.mid.x));
    let slides = matches!(d.hinge, Hinge::Slides { .. });
    let lean = if slides || d.mid.z > 0.2 { 0.0 } else { slants(kind) };
    // The second door on the right was never that car's.
    let paint = if worn && seat == 1 { P::Rust } else { paint };
    let window = 0.045;
    let mut m = b().slab(paint, [skin.0, low, front], [skin.1, up, back]).slab(P::Walnut, [card.0 + s * 0.008, low + 0.04, front + 0.05], [card.1, up - 0.02, back - 0.04]).slab(P::Dark, [card.0, up - 0.045, front + 0.03], [card.1 + s * 0.002, up + 0.004, back - 0.03])
        // The frame of its window; the glass has been gone for years.
        .slab(paint, [d.mid.x - s * DOOR_SKIN, up, back - window], [d.mid.x + s * DOOR_SKIN, high, back]).slab(paint, [d.mid.x - s * (DOOR_SKIN - 0.002), high - window, front + lean], [d.mid.x + s * (DOOR_SKIN - 0.002), high - 0.001, back - 0.002])
        .plate(paint, d.mid.x, [up - 0.01, front + window * 0.5], [high - 0.015, front + lean + window * 0.5], DOOR_SKIN * 1.9, if lean > 0.0 { SLIM } else { window })
        .shard(P::Glass, [d.mid.x, up + 0.02, back - 0.16], [0.012, 0.11, 0.16]).shard(P::Glass, [d.mid.x, up + 0.01, front + 0.20], [0.012, 0.07, 0.13]);
    let [out, within] = handles(kind, d);
    m = m.cube(P::Steel, [out.x - s * 0.012, out.y, out.z], [0.022, 0.022, 0.13]).cube(P::Dark, [out.x - s * 0.026, out.y - 0.004, out.z], [0.012, 0.05, 0.15]);
    m = m.cube(P::Canvas, [within.x + s * 0.012, within.y, within.z], [0.022, 0.03, 0.17]).cylinder(P::Steel, [within.x + s * 0.018, within.y - 0.16, within.z - 0.12], [0.05, 0.015, 0.05]).rotated([0.0, 0.0, 90.0]).segment(P::Steel, [within.x + s * 0.004, within.y - 0.16, within.z - 0.12], [within.x + s * 0.004, within.y - 0.10, within.z - 0.09], 0.014);
    // A mirror on those in front.
    if !slides && d.mid.z < 0.0 { m = m.segment(P::Iron, [skin.1 - s * 0.01, up - 0.03, front + 0.10], [skin.1 + s * 0.09, up + 0.06, front + 0.09], 0.022).cube(paint, [skin.1 + s * 0.12, up + 0.12, front + 0.08], [0.13, 0.17, 0.045]).cube(P::Steel, [skin.1 + s * 0.12, up + 0.12, front + 0.105], [0.11, 0.15, 0.01]) }
    if slides { m = m.slab(P::Iron, [skin.1 - s * 0.004, up - 0.21, front + 0.02], [skin.1 + s * 0.008, up - 0.18, back - 0.02]) }
    Some(m)
}

/// A lid as it is when it is shut, about the middle of the car.
pub fn panel(kind: CarKind, n: usize, paint: P, worn: bool) -> BlockModel {
    let Some(l) = kind.panels().get(n) else { return b() };
    let (lo, hi) = (l.mid - l.half, l.mid + l.half);
    let patch = if worn { P::Rust } else { paint };
    match (l.part, kind) {
        // Nothing covers what drives a bike.
        (Part::Bonnet, CarKind::Bike) => b(),
        (Part::Bonnet, _) => {
            let m = b().slab(patch, lo.to_array(), hi.to_array()).slab(P::Dark, [lo.x + 0.04, lo.y - 0.012, lo.z + 0.03], [hi.x - 0.04, lo.y + 0.004, hi.z - 0.03]);
            // Two creases, and a catch to lift it by.
            m.slabs(patch, [l.half.x * 0.45, hi.y - 0.004, lo.z + 0.02], [l.half.x * 0.52, hi.y + 0.012, hi.z - 0.02]).slab(P::Iron, [-0.06, lo.y + 0.01, lo.z - 0.015], [0.06, lo.y + 0.035, lo.z + 0.005])
        }
        (Part::Back, CarKind::Hatch) => b().slab(patch, [lo.x, lo.y, lo.z], [hi.x, 0.98, hi.z]).slabs(paint, [hi.x - 0.09, 0.98, lo.z + 0.005], [hi.x, hi.y, hi.z - 0.005]).slab(paint, [lo.x, hi.y - 0.09, lo.z + 0.007], [hi.x, hi.y - 0.002, hi.z - 0.007]).slab(P::Steel, [-0.09, 0.80, hi.z - 0.004], [0.09, 0.83, hi.z + 0.018]).slab(P::Walnut, [lo.x + 0.05, lo.y + 0.04, lo.z - 0.008], [hi.x - 0.05, 0.94, lo.z + 0.004]).segment(P::Rubber, [-0.30, 1.0, hi.z - 0.01], [0.10, 1.10, hi.z - 0.01], 0.014),
        (Part::Back, CarKind::Van) => {
            let s = l.mid.x.signum();
            b().slab(patch, [lo.x, lo.y, lo.z], [hi.x, 1.46, hi.z]).slab(paint, [lo.x, 1.86, lo.z], [hi.x, hi.y, hi.z]).slab(paint, [lo.x, 1.46, lo.z + 0.004], [lo.x + 0.09, 1.86, hi.z - 0.004]).slab(paint, [hi.x - 0.09, 1.46, lo.z + 0.004], [hi.x, 1.86, hi.z - 0.004])
                .slab(P::Steel, [s * 0.05, 1.10, hi.z - 0.004], [s * 0.08, 1.26, hi.z + 0.02]).slab(P::Dark, [lo.x + 0.03, 0.98, hi.z - 0.003], [hi.x - 0.03, 1.0, hi.z + 0.004])
        }
        (Part::Back, CarKind::Pickup) => b().slab(patch, lo.to_array(), hi.to_array()).slab(P::Dark, [lo.x + 0.14, lo.y + 0.12, hi.z - 0.004], [hi.x - 0.14, hi.y - 0.12, hi.z + 0.004]).slab(P::Steel, [-0.09, hi.y - 0.09, hi.z - 0.004], [0.09, hi.y - 0.05, hi.z + 0.016]),
        (Part::Back, CarKind::Truck) => b().slab(P::Wood, lo.to_array(), hi.to_array()).slabs(patch, [0.62, lo.y - 0.005, lo.z - 0.006], [0.70, hi.y + 0.01, hi.z + 0.008]).slab(P::Iron, [-0.10, hi.y - 0.10, hi.z - 0.004], [0.10, hi.y - 0.06, hi.z + 0.02]),
        (Part::Back, CarKind::Bike) => b().slab(P::Walnut, [lo.x, 1.0, lo.z - 0.005], [hi.x, 1.04, hi.z]).cylinder(P::Navy, [0.0, 1.085, l.mid.z], [0.10, l.half.x * 1.9, 0.10]).rotated([0.0, 0.0, 90.0]),
        (Part::Cap, CarKind::Bike | CarKind::Truck) => b().cylinder(P::Steel, l.mid.to_array(), [l.half.x * 1.8, l.half.y * 2.0, l.half.z * 1.8]).cube(P::Iron, [l.mid.x, hi.y + 0.005, l.mid.z], [l.half.x * 1.4, 0.018, 0.014]),
        // A flap of bare metal with a red drop on it: it is to be found in the dark, whatever the car is painted.
        (Part::Cap, _) => b().slab(P::Steel, lo.to_array(), [hi.x - 0.012, hi.y, hi.z]).slab(P::Dark, [hi.x - 0.016, lo.y + 0.018, lo.z + 0.018], [hi.x - 0.006, hi.y - 0.018, hi.z - 0.018])
            .cube(P::Red, [hi.x - 0.004, l.mid.y - 0.008, l.mid.z], [0.008, 0.05, 0.05]).cube(P::Red, [hi.x - 0.005, l.mid.y + 0.024, l.mid.z], [0.008, 0.035, 0.022]),
    }
}

// ---- What turns ----

/// Metres behind the front axle at which the fork of a bike turns, on the ground under it.
pub const FORK_AT: Vec3 = Vec3::new(0.0, 0.0, -0.44);
/// Radians the front wheels of a car are turned at most.
pub const WHEELS_TURN: f32 = 0.45;

/// How far what one steers with is turned, for how the car steers (-1 to 1): to the left is more than nothing.
pub fn turned(kind: CarKind, steer: f32) -> f32 { -steer.clamp(-1.0, 1.0) * kind.cabin().wheel.turns }

/// Where what one steers with is and how it lies, as the car sees it: a wheel round its middle, bars round
/// what they turn about.
pub fn helm(kind: CarKind, steer: f32) -> (Vec3, Quat) {
    let (w, a) = (kind.cabin().wheel, turned(kind, steer));
    if kind == CarKind::Bike { (FORK_AT, Quat::from_rotation_y(a)) } else { (w.mid, Quat::from_rotation_x(-w.leans) * Quat::from_rotation_z(a)) }
}

/// Where a hand holds it: the left one (-1) or the right one (1).
pub fn grip(kind: CarKind, side: f32, steer: f32) -> Vec3 {
    let (at, q) = helm(kind, steer);
    let w = kind.cabin().wheel;
    at + q * if kind == CarKind::Bike { w.mid - FORK_AT + Vec3::new(side * w.round, 0.0, 0.0) } else { Vec3::new(side * w.round * HOLDS.cos(), w.round * HOLDS.sin(), 0.0) }
}
/// Radians over the middle of the wheel at which hands hold it.
const HOLDS: f32 = 0.45;
/// Half as thick as its rim.
pub const RIM: f32 = 0.014;

/// The bars of a bike, its fork, its lamp and what keeps the mud off, round what they turn about.
pub fn bars(paint: P) -> BlockModel {
    let w = CarKind::Bike.cabin().wheel;
    let (y, z) = (w.mid.y, w.mid.z - FORK_AT.z);
    let (end, bend) = (w.round + 0.075, w.round - 0.07);
    b().bars(P::Steel, [0.07, y - 0.10, 0.0], [0.07, 0.34, -0.34], 0.045).cube(P::Dark, [0.0, y - 0.10, -0.01], [0.2, 0.05, 0.08])
        .segment(P::Iron, [-0.19, y - 0.06, 0.0], [0.19, y - 0.06, 0.0], 0.03).bars(P::Iron, [0.18, y - 0.06, 0.0], [bend, y, z], 0.03).bars(P::Rubber, [bend - 0.01, y, z], [end, y, z], RIM * 2.0)
        // Two levers, a dial and a lamp behind a plate.
        .bars(P::Steel, [bend, y - 0.012, z - 0.055], [end - 0.02, y - 0.012, z - 0.075], 0.012).cylinder(P::Glass, [0.0, y - 0.05, 0.02], [0.09, 0.03, 0.09]).rotated([60.0, 0.0, 0.0])
        .cube(paint, [0.0, y - 0.19, -0.12], [0.22, 0.22, 0.05]).cube(P::Cream, [0.0, y - BIKE_LAMP.0, -BIKE_LAMP.1], [0.15, 0.13, 0.04]).cube(paint, [0.0, 0.73, -0.36], [0.15, 0.03, 0.5])
}

/// The wheel one steers with, and what it sits on.
pub fn steering(kind: CarKind) -> BlockModel {
    let r = kind.cabin().wheel.round;
    let mut m = b().cylinder(P::Dark, [0.0, 0.0, -0.13], [0.05, 0.24, 0.05]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.0, 0.0, 0.0], [0.09, 0.05, 0.09]).rotated([90.0, 0.0, 0.0]).cube(P::Iron, [0.0, 0.0, -0.004], [r * 1.9, 0.026, 0.014]).cube(P::Iron, [0.0, -r * 0.48, -0.005], [0.026, r * 0.94, 0.014]);
    const SIDES: usize = 12;
    for i in 0..SIDES {
        let at = |i: usize| { let a = i as f32 / SIDES as f32 * TAU; [a.sin() * r, a.cos() * r, 0.0] };
        m = m.segment(P::Rubber, at(i), at(i + 1), RIM * 2.0);
    }
    m
}

/// What feet tread on: from the left a clutch, a brake and the gas, and how far to the right of the driver each is.
pub const PEDALS: [f32; 3] = [-0.13, 0.03, 0.14];
/// Metres one goes down.
pub const TREAD: f32 = 0.035;
/// One of them, round the middle of its plate, that looks up at the foot.
pub fn pedal(n: usize) -> BlockModel {
    b().cube(P::Iron, [0.0, 0.0, 0.0], [if n == 2 { 0.06 } else { 0.085 }, if n == 2 { 0.17 } else { 0.08 }, 0.014]).segment(P::Dark, [0.0, 0.02, -0.01], [0.0, 0.24, -0.05], 0.018)
}

/// How far the lamp of a bike is under its bars and before what they turn about.
const BIKE_LAMP: (f32, f32) = (0.20, 0.15);
/// Where the lamps of a car are, and how far to each side.
pub fn lamps_at(kind: CarKind) -> (Vec3, f32) {
    match kind {
        CarKind::Hatch => (Vec3::new(0.0, 0.70, -1.96), 0.62),
        CarKind::Pickup => (Vec3::new(0.0, 0.90, -2.45), 0.70),
        CarKind::Van => (Vec3::new(0.0, 0.84, -2.55), 0.72),
        CarKind::Truck => (Vec3::new(0.0, 1.30, -3.56), 0.90),
        CarKind::Bike => (Vec3::new(0.0, kind.cabin().wheel.mid.y - BIKE_LAMP.0, FORK_AT.z - BIKE_LAMP.1 - 0.03), 0.0),
    }
}

/// Where the wheels of a car are, and how large and wide they are.
pub fn wheels(kind: CarKind) -> (Vec<Vec3>, f32, f32) {
    let four = |x: f32, front: f32, back: f32, r: f32| vec![Vec3::new(-x, r, -front), Vec3::new(x, r, -front), Vec3::new(-x, r, back), Vec3::new(x, r, back)];
    match kind {
        CarKind::Hatch => (four(0.745, 1.30, 1.48, 0.33), 0.33, 0.19),
        CarKind::Pickup => (four(0.83, 1.74, 1.35, 0.42), 0.42, 0.24),
        CarKind::Van => (four(0.83, 2.02, 1.65, 0.37), 0.37, 0.22),
        CarKind::Truck => { let mut w = four(1.0, 3.10, 1.68, 0.52); w.extend([Vec3::new(-1.0, 0.52, 2.80), Vec3::new(1.0, 0.52, 2.80)]); (w, 0.52, 0.32) }
        CarKind::Bike => (vec![Vec3::new(0.0, 0.34, -0.78), Vec3::new(0.0, 0.34, 0.76)], 0.34, 0.11),
    }
}

/// A wheel, its axle across.
pub fn wheel(r: f32, w: f32) -> BlockModel {
    let mut m = b().cylinder(P::Rubber, [0.0, 0.0, 0.0], [r * 2.0, w, r * 2.0]).rotated([0.0, 0.0, 90.0]).cylinder(P::Steel, [0.0, 0.0, 0.0], [r * 1.15, w * 1.04, r * 1.15]).rotated([0.0, 0.0, 90.0]).cylinder(P::Rust, [0.0, 0.0, 0.0], [r * 0.42, w * 1.12, r * 0.42]).rotated([0.0, 0.0, 90.0]);
    for i in 0..5 { let a = i as f32 * TAU / 5.0; m = m.cube(P::Dark, [0.0, a.sin() * r * 0.39, a.cos() * r * 0.39], [w * 1.07, r * 0.16, r * 0.16]) }
    // Blocks round the edge: one sees it roll.
    for i in 0..10 { let a = i as f32 * TAU / 10.0; m = m.cube(P::Rubber, [0.0, a.cos() * r * 0.985, a.sin() * r * 0.985], [w * 0.94, r * 0.07, r * 0.26]).rotated([a.to_degrees(), 0.0, 0.0]) }
    m
}

/// One piece of what is driven, that moves by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bit { Body, Door(u8), Panel(u8), Helm, Pedal(u8), Wheel(u8) }

/// How everything that moves on one stands just now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stands {
    pub how: How,
    /// Radians its wheels have rolled.
    pub spin: f32,
    /// How far each door and each lid is open.
    pub doors: [f32; 4],
    pub panels: [f32; 4],
}

impl Bit {
    /// All there are of a kind.
    pub fn all(kind: CarKind) -> impl Iterator<Item = Bit> {
        let c = kind.cabin();
        let doors = c.doors.iter().filter(|d| d.inside).map(|d| Bit::Door(d.seat));
        let pedals = if kind == CarKind::Bike { 0 } else { PEDALS.len() as u8 };
        let lids = (0..c.panels.len() as u8).filter(move |n| kind != CarKind::Bike || c.panels[usize::from(*n)].part != Part::Bonnet);
        [Bit::Body, Bit::Helm].into_iter().chain(doors).chain(lids.map(Bit::Panel)).chain((0..pedals).map(Bit::Pedal)).chain((0..wheels(kind).0.len() as u8).map(Bit::Wheel))
    }
    /// What it looks like.
    pub fn model(self, kind: CarKind, paint: P, worn: bool) -> BlockModel {
        let mut m = match self {
            Bit::Body => hull(kind, paint, worn).merged(&seats(kind), [0.0; 3]),
            Bit::Door(n) => door(kind, n, paint, worn).unwrap_or_default(),
            Bit::Panel(n) => panel(kind, usize::from(n), paint, worn),
            Bit::Helm => if kind == CarKind::Bike { bars(paint) } else { steering(kind) },
            Bit::Pedal(n) => pedal(usize::from(n)),
            Bit::Wheel(_) => { let (_, r, w) = wheels(kind); wheel(r, w) }
        };
        // No two faces in one plane.
        oz_core::flush::separate(&mut m.parts, oz_core::flush::MODEL_GAP);
        m
    }
    /// Where it is and how it is turned, as the car sees it.
    pub fn at(self, kind: CarKind, s: &Stands) -> (Vec3, Quat) {
        let c = kind.cabin();
        let index = |n: u8| usize::from(n);
        match self {
            Bit::Body => (Vec3::ZERO, Quat::IDENTITY),
            Bit::Door(n) => c.doors[index(n)].hinge.opened(s.doors[index(n)]),
            Bit::Panel(n) => c.panels[index(n)].hinge.opened(s.panels[index(n)]),
            Bit::Helm => helm(kind, s.how.steer),
            Bit::Pedal(n) => super::ride::pedal(kind, index(n), &s.how),
            Bit::Wheel(n) => {
                let p = wheels(kind).0[index(n)];
                let bike = kind == CarKind::Bike;
                let steer = Quat::from_rotation_y(if p.z > 0.0 { 0.0 } else if bike { turned(kind, s.how.steer) } else { -s.how.steer * WHEELS_TURN });
                // That of a bike turns with its fork.
                (if bike { FORK_AT + steer * (p - FORK_AT) } else { p }, steer * Quat::from_rotation_x(s.spin))
            }
        }
    }
}

/// All of it but the wheels in one, with everything shut.
pub fn still(kind: CarKind, paint: P, worn: bool) -> BlockModel { together(kind, paint, worn, |bit| !matches!(bit, Bit::Wheel(_))) }

/// All of it in one, standing on its wheels with everything shut: for pictures of it and for what only stands there.
pub fn whole(kind: CarKind, paint: P, worn: bool) -> BlockModel {
    together(kind, paint, worn, |_| true)
}
fn together(kind: CarKind, paint: P, worn: bool, wants: impl Fn(Bit) -> bool) -> BlockModel {
    let mut m = b();
    for bit in Bit::all(kind).filter(|b| wants(*b)) { let (at, q) = bit.at(kind, &Stands::default()); m.parts.extend(put(&bit.model(kind, paint, worn).parts, at, q)) }
    m
}

/// Parts, put somewhere and turned.
pub fn put(parts: &[oz_core::model::Part], at: Vec3, q: Quat) -> impl Iterator<Item = oz_core::model::Part> {
    parts.iter().map(move |p| oz_core::model::Part { pos: at + q * p.pos, rot: q * p.rot, ..*p })
}
