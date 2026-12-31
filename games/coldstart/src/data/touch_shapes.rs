//! What the things of [`super::touch`] look like, where nobody else draws them: standing on nought, with
//! their front to +z, and with their back at nought when they belong to a wall.

use super::touch::Touchy as T;
use oz_core::{flush::{WORLD_GAP, separate}, model::{BlockModel, Paint as P}};

fn b() -> BlockModel { BlockModel::new() }
fn one(of: &[P], look: u32) -> P { of[look as usize % of.len()] }
const CLOTH: [P; 6] = [P::Rose, P::Petrol, P::Mustard, P::Coral, P::Teal, P::Olive];

fn four_legs(m: BlockModel, paint: P, x: f32, z: f32, tall: f32) -> BlockModel { legs_round(m, paint, 0.0, x, z, tall) }
/// The same round a middle that is so far to the front: a table with its back to a wall.
fn legs_round(m: BlockModel, paint: P, mid: f32, x: f32, z: f32, tall: f32) -> BlockModel {
    [(-x, mid - z), (x, mid - z), (-x, mid + z), (x, mid + z)].into_iter().fold(m, |m, (x, z)| m.cube(paint, [x, tall / 2.0, z], [0.05, tall, 0.05]))
}

/// With no two faces of different paint in one plane, which would flicker.
fn apart(mut m: BlockModel) -> BlockModel {
    separate(&mut m.parts, WORLD_GAP);
    m
}

/// The thing itself. Of what swings, spins or rolls, everything that does so, round nought.
#[must_use]
pub fn shape(what: T, look: u32) -> BlockModel { apart(shaped(what, look)) }

#[allow(clippy::too_many_lines)]
fn shaped(what: T, look: u32) -> BlockModel {
    match what {
        T::Toilet => b().cube(P::Porcelain, [0.0, 0.62, -0.24], [0.42, 0.42, 0.18]).cube(P::Porcelain, [0.0, 0.2, 0.06], [0.26, 0.4, 0.42]).cylinder(P::Porcelain, [0.0, 0.4, 0.08], [0.42, 0.08, 0.48]).cylinder(P::Tile, [0.0, 0.445, 0.08], [0.26, 0.01, 0.32]).cylinder(P::Metal, [0.12, 0.85, -0.24], [0.05, 0.04, 0.05]).cube(P::Cream, [0.29, 0.62, -0.28], [0.12, 0.12, 0.1]),
        T::Chair => {
            let p = one(&[P::Oak, P::Walnut, P::Cream, P::Teal, P::Coral, P::Metal], look);
            four_legs(b().cube(p, [0.0, 0.46, 0.0], [0.42, 0.05, 0.42]).cube(p, [0.0, 0.78, -0.19], [0.42, 0.44, 0.05]).cube(P::Iron, [-0.17, 0.53, -0.19], [0.035, 0.14, 0.035]).cube(P::Iron, [0.17, 0.53, -0.19], [0.035, 0.14, 0.035]), P::Iron, 0.18, 0.18, 0.44)
        }
        T::Mirror => b().cube(one(&[P::Gold, P::Walnut, P::Cream], look), [0.0, 1.45, 0.02], [0.62, 1.0, 0.04]).cube(P::Haze, [0.0, 1.45, 0.045], [0.52, 0.9, 0.01]),
        // One half of it; the other is the same, turned over.
        T::Curtain => {
            let p = one(&CLOTH, look);
            (0..5).fold(b(), |m, i| m.cylinder(p, [0.08 + i as f32 * 0.13, 0.0, 0.0], [0.15, 1.7, 0.09]))
        }
        T::Picture => {
            let m = b().cube(one(&[P::Walnut, P::Gold, P::Oak], look), [0.0, 0.0, 0.015], [0.72, 0.52, 0.03]);
            match look % 4 {
                0 => m.cube(P::Haze, [0.0, 0.08, 0.034], [0.62, 0.26, 0.006]).cube(P::Sand, [0.0, -0.13, 0.034], [0.62, 0.16, 0.006]).cylinder(P::Mustard, [0.16, 0.12, 0.036], [0.12, 0.01, 0.12]).rotated([90.0, 0.0, 0.0]),
                1 => m.cube(P::Sage, [0.0, 0.0, 0.034], [0.62, 0.42, 0.006]).cube(P::Cream, [0.0, 0.05, 0.038], [0.16, 0.2, 0.006]).cube(P::Navy, [0.0, -0.12, 0.038], [0.3, 0.16, 0.006]),
                2 => m.cube(P::Leaf, [0.0, -0.1, 0.034], [0.62, 0.22, 0.006]).cube(P::Blush, [0.0, 0.11, 0.034], [0.62, 0.2, 0.006]).cone(P::Slate, [-0.1, 0.05, 0.036], [0.3, 0.2, 0.01]),
                _ => m.cube(P::Cream, [0.0, 0.0, 0.034], [0.62, 0.42, 0.006]).cube(P::Dark, [-0.1, 0.02, 0.038], [0.05, 0.2, 0.004]).cube(P::Dark, [0.02, 0.0, 0.038], [0.05, 0.16, 0.004]).cube(P::Dark, [0.12, -0.03, 0.038], [0.04, 0.1, 0.004]).cube(P::Mustard, [0.2, 0.14, 0.038], [0.09, 0.09, 0.004]),
            }
        }
        T::Washer => b().cube(P::Porcelain, [0.0, 0.43, 0.0], [0.62, 0.86, 0.6]).cube(P::Metal, [0.0, 0.78, 0.305], [0.56, 0.1, 0.01]).cylinder(P::Dark, [0.2, 0.78, 0.31], [0.07, 0.03, 0.07]).rotated([90.0, 0.0, 0.0]).cylinder(P::Metal, [0.0, 0.42, 0.3], [0.44, 0.04, 0.44]).rotated([90.0, 0.0, 0.0]).cylinder(P::Glass, [0.0, 0.42, 0.315], [0.34, 0.03, 0.34]).rotated([90.0, 0.0, 0.0]),
        // Its blades; the foot is [`rest`].
        T::Fan => (0..4).fold(b().cylinder(P::Gold, [0.0, 0.0, 0.0], [0.08, 0.08, 0.08]).rotated([90.0, 0.0, 0.0]), |m, i| { let a = i as f32 * 90.0; let (s, c) = a.to_radians().sin_cos(); m.cube(P::Teal, [-s * 0.13, c * 0.13, 0.0], [0.13, 0.2, 0.015]).rotated([0.0, 18.0, a]) }),
        T::Telephone => legs_round(b().cube(P::Walnut, [0.0, 0.72, 0.2], [0.4, 0.04, 0.32]), P::Walnut, 0.2, 0.16, 0.12, 0.7).cube(one(&[P::Coral, P::Dark, P::Cream, P::Teal], look), [0.0, 0.79, 0.2], [0.22, 0.1, 0.18]).cylinder(P::Cream, [0.0, 0.85, 0.22], [0.12, 0.02, 0.12]).segment(P::Dark, [-0.14, 0.9, 0.16], [0.14, 0.9, 0.16], 0.05).shard(P::Red, [0.08, 0.85, 0.29], [0.02, 0.02, 0.02]),
        // The pendulum; the case is [`rest`].
        T::Clock => b().segment(P::Gold, [0.0, 0.0, 0.0], [0.0, -0.5, 0.0], 0.015).cylinder(P::Gold, [0.0, -0.54, 0.0], [0.13, 0.02, 0.13]).rotated([90.0, 0.0, 0.0]),
        T::Typewriter => legs_round(b().cube(P::Walnut, [0.0, 0.72, 0.24], [0.7, 0.04, 0.44]), P::Walnut, 0.24, 0.3, 0.17, 0.7).cube(P::Dark, [0.0, 0.8, 0.24], [0.36, 0.1, 0.26]).cube(P::Gunmetal, [0.0, 0.79, 0.38], [0.34, 0.05, 0.12]).cylinder(P::Rubber, [0.0, 0.88, 0.14], [0.05, 0.44, 0.05]).rotated([0.0, 0.0, 90.0]).cube(P::Cream, [0.0, 0.98, 0.13], [0.22, 0.2, 0.006]),
        T::Globe => b().ball(P::Haze, [0.0, 0.0, 0.0], [0.34, 0.34, 0.34]).shard(P::Leaf, [0.12, 0.05, 0.09], [0.12, 0.14, 0.1]).shard(P::Sand, [-0.13, -0.02, 0.06], [0.1, 0.16, 0.1]).shard(P::Leaf, [0.0, 0.08, -0.15], [0.16, 0.1, 0.08]).shard(P::Red, [0.07, 0.13, 0.1], [0.025, 0.025, 0.025]),
        T::Candle => b().cylinder(P::Walnut, [0.0, 0.7, 0.0], [0.34, 0.03, 0.34]).cylinder(P::Walnut, [0.0, 0.35, 0.0], [0.05, 0.7, 0.05]).cylinder(P::Walnut, [0.0, 0.02, 0.0], [0.26, 0.04, 0.26]).cylinder(P::Copper, [0.0, 0.725, 0.0], [0.14, 0.02, 0.14]).cylinder(P::Cream, [0.0, 0.8, 0.0], [0.05, 0.14, 0.05]),
        T::GraveLight => b().cylinder(P::Copper, [0.0, 0.02, 0.0], [0.2, 0.03, 0.2]).cylinder(P::Cream, [0.0, 0.12, 0.0], [0.07, 0.18, 0.07]),
        T::Fuses => b().cube(P::Iron, [0.0, 1.45, 0.05], [0.5, 0.62, 0.1]).cube(P::Gunmetal, [0.0, 1.45, 0.103], [0.42, 0.54, 0.01]).cube(P::Red, [0.0, 1.62, 0.13], [0.06, 0.16, 0.05]).cube(P::Cream, [-0.12, 1.34, 0.115], [0.05, 0.08, 0.02]).cube(P::Cream, [0.0, 1.34, 0.115], [0.05, 0.08, 0.02]).cube(P::Cream, [0.12, 1.34, 0.115], [0.05, 0.08, 0.02]).segment(P::Rubber, [0.0, 1.76, 0.04], [0.0, 2.5, 0.04], 0.04).shard(P::Green, [0.18, 1.66, 0.112], [0.025, 0.025, 0.02]),
        T::Board => b().cube(P::Oak, [0.0, 1.4, 0.02], [1.5, 0.9, 0.04]).cube(P::Slate, [0.0, 1.4, 0.042], [1.4, 0.8, 0.01]).cube(P::Oak, [0.0, 0.95, 0.07], [1.4, 0.03, 0.08]).cube(P::Cream, [0.3, 0.975, 0.07], [0.08, 0.02, 0.02]).cube(P::Coral, [0.42, 0.975, 0.08], [0.06, 0.02, 0.02]),
        T::Darts => b().cube(P::Walnut, [0.0, 1.62, 0.01], [0.66, 0.66, 0.02]).cylinder(P::Dark, [0.0, 1.62, 0.035], [0.5, 0.03, 0.5]).rotated([90.0, 0.0, 0.0]).cylinder(P::Cream, [0.0, 1.62, 0.045], [0.4, 0.03, 0.4]).rotated([90.0, 0.0, 0.0]).cylinder(P::Leaf, [0.0, 1.62, 0.05], [0.26, 0.03, 0.26]).rotated([90.0, 0.0, 0.0]).cylinder(P::Cream, [0.0, 1.62, 0.055], [0.2, 0.03, 0.2]).rotated([90.0, 0.0, 0.0]).cylinder(P::Red, [0.0, 1.62, 0.06], [0.06, 0.03, 0.06]).rotated([90.0, 0.0, 0.0]).segment(P::Gold, [0.16, 1.75, 0.06], [0.17, 1.76, 0.22], 0.012),
        T::Pool => {
            let mut m = b().cube(P::Walnut, [0.0, 0.7, 0.0], [2.2, 0.22, 1.24]).cube(P::Leaf, [0.0, 0.815, 0.0], [2.0, 0.02, 1.04]);
            for (x, z) in [(-0.95, -0.45), (0.95, -0.45), (-0.95, 0.45), (0.95, 0.45)] { m = m.cube(P::Walnut, [x, 0.3, z], [0.14, 0.6, 0.14]) }
            for (x, z) in [(-1.0, -0.52), (0.0, -0.54), (1.0, -0.52), (-1.0, 0.52), (0.0, 0.54), (1.0, 0.52)] { m = m.cylinder(P::Dark, [x, 0.82, z], [0.11, 0.03, 0.11]) }
            for (i, p) in [P::Red, P::Mustard, P::Navy, P::Coral, P::Dark, P::Teal, P::Cream].into_iter().enumerate() { let i = i as f32; m = m.ball(p, [0.3 + (i * 1.7).sin() * 0.45 - 0.3, 0.855, (i * 2.3).cos() * 0.34], [0.06, 0.06, 0.06]) }
            m.segment(P::Oak, [-0.9, 0.86, 0.3], [0.1, 0.86, -0.2], 0.022)
        }
        T::Jukebox => b().cube(P::Walnut, [0.0, 0.6, 0.0], [0.78, 1.2, 0.54]).cylinder(P::Walnut, [0.0, 1.2, 0.0], [0.78, 0.54, 0.78]).rotated([90.0, 0.0, 0.0]).cube(P::Metal, [0.0, 0.4, 0.275], [0.56, 0.5, 0.02]).cube(P::Coral, [-0.34, 0.75, 0.28], [0.06, 1.1, 0.03]).cube(P::Coral, [0.34, 0.75, 0.28], [0.06, 1.1, 0.03]).cube(P::Glass, [0.0, 1.1, 0.275], [0.54, 0.4, 0.02]).cylinder(P::Dark, [0.0, 1.12, 0.29], [0.26, 0.02, 0.26]).rotated([70.0, 0.0, 0.0]).cube(P::Cream, [0.0, 0.76, 0.3], [0.5, 0.1, 0.06]),
        T::Arcade => b().cube(one(&[P::Purple, P::Navy, P::Coral], look), [0.0, 0.5, 0.0], [0.7, 1.0, 0.7]).cube(P::Dark, [0.0, 1.42, -0.12], [0.7, 0.84, 0.46]).cube(P::Screen, [0.0, 1.36, 0.115], [0.54, 0.44, 0.02]).cube(P::Mustard, [0.0, 1.74, 0.16], [0.7, 0.18, 0.12]).cube(P::Gunmetal, [0.0, 1.03, 0.26], [0.68, 0.06, 0.3]).rotated([-10.0, 0.0, 0.0]).cylinder(P::Red, [0.12, 1.09, 0.28], [0.08, 0.05, 0.08]).segment(P::Metal, [-0.14, 1.06, 0.26], [-0.15, 1.17, 0.26], 0.02).ball(P::Coral, [-0.15, 1.19, 0.26], [0.05, 0.05, 0.05]).cube(P::Iron, [0.0, 0.5, 0.36], [0.2, 0.24, 0.02]),
        T::MusicBox => four_legs(b().cube(P::Oak, [0.0, 0.72, 0.0], [0.4, 0.04, 0.32]), P::Oak, 0.16, 0.12, 0.7).cube(P::Blush, [0.0, 0.79, 0.0], [0.24, 0.1, 0.18]).cube(P::Blush, [0.0, 0.91, -0.09], [0.24, 0.16, 0.015]).cube(P::Haze, [0.0, 0.91, -0.08], [0.18, 0.12, 0.005]).cylinder(P::Gold, [0.15, 0.79, 0.0], [0.03, 0.06, 0.03]).rotated([0.0, 0.0, 90.0]),
        T::Chandelier => {
            let mut m = b().segment(P::Gold, [0.0, 0.5, 0.0], [0.0, -0.1, 0.0], 0.03).ball(P::Gold, [0.0, -0.1, 0.0], [0.16, 0.2, 0.16]);
            for i in 0..6 { let (s, c) = (i as f32 * 1.047).sin_cos(); m = m.segment(P::Gold, [0.0, -0.08, 0.0], [s * 0.42, -0.12, c * 0.42], 0.025).cylinder(P::Cream, [s * 0.42, -0.05, c * 0.42], [0.04, 0.12, 0.04]).cone(P::Glow, [s * 0.42, 0.05, c * 0.42], [0.04, 0.09, 0.04]).shard(P::Haze, [s * 0.3, -0.24, c * 0.3], [0.04, 0.12, 0.04]) }
            m
        }
        T::Extinguisher => b().cylinder(P::Red, [0.0, 0.85, 0.1], [0.16, 0.44, 0.16]).cylinder(P::Dark, [0.0, 1.1, 0.1], [0.07, 0.08, 0.07]).cube(P::Dark, [0.03, 1.15, 0.12], [0.14, 0.02, 0.04]).segment(P::Rubber, [0.04, 1.1, 0.12], [0.12, 0.78, 0.18], 0.025).cube(P::Cream, [0.0, 0.88, 0.182], [0.1, 0.14, 0.01]).cube(P::Iron, [0.0, 0.95, 0.01], [0.12, 0.3, 0.02]),
        T::Cooler => b().cube(P::Cream, [0.0, 0.45, 0.0], [0.32, 0.9, 0.32]).cylinder(P::Haze, [0.0, 1.08, 0.0], [0.27, 0.34, 0.27]).cube(P::Dark, [0.0, 0.7, 0.165], [0.2, 0.18, 0.01]).cube(P::Blue, [-0.05, 0.76, 0.18], [0.03, 0.03, 0.03]).cube(P::Coral, [0.05, 0.76, 0.18], [0.03, 0.03, 0.03]),
        // Three of them on something to stand on.
        T::Bottle => [(-0.16, P::Leaf), (0.0, P::Copper), (0.15, P::Haze)].into_iter().fold(b(), |m, (x, p)| m.cylinder(p, [x, 0.1, 0.0], [0.08, 0.2, 0.08]).cylinder(p, [x, 0.24, 0.0], [0.035, 0.1, 0.035])),
        T::Duck => { let p = one(&[P::Mustard, P::Mustard, P::Gold], look); b().shard(p, [0.0, 0.07, 0.0], [0.15, 0.13, 0.22]).shard(p, [0.0, 0.17, 0.06], [0.1, 0.1, 0.1]).cube(P::Coral, [0.0, 0.16, 0.125], [0.05, 0.02, 0.05]).cube(P::Dark, [0.035, 0.19, 0.1], [0.015, 0.015, 0.015]).cube(P::Dark, [-0.035, 0.19, 0.1], [0.015, 0.015, 0.015]).shard(p, [0.0, 0.12, -0.1], [0.06, 0.06, 0.08]) }
        T::Doll => b().cone(one(&[P::Rose, P::Haze, P::Mustard], look), [0.0, 0.14, 0.0], [0.22, 0.28, 0.2]).ball(P::Blush, [0.0, 0.34, 0.0], [0.14, 0.15, 0.14]).shard(P::Walnut, [0.0, 0.4, -0.02], [0.17, 0.1, 0.16]).cube(P::Dark, [0.03, 0.35, 0.068], [0.02, 0.02, 0.01]).cube(P::Dark, [-0.03, 0.35, 0.068], [0.02, 0.02, 0.01]).segment(P::Blush, [0.08, 0.24, 0.0], [0.17, 0.12, 0.05], 0.035).segment(P::Blush, [-0.08, 0.24, 0.0], [-0.15, 0.3, 0.05], 0.035),
        T::Doorbell => b().cube(P::Copper, [0.0, 1.3, 0.015], [0.1, 0.16, 0.03]).cylinder(P::Cream, [0.0, 1.3, 0.035], [0.04, 0.02, 0.04]).rotated([90.0, 0.0, 0.0]).cube(P::Glow, [0.0, 1.35, 0.032], [0.05, 0.012, 0.005]),
        T::Mat => b().cube(one(&[P::Ochre, P::Olive, P::Rust], look), [0.0, 0.0, 0.0], [0.8, 0.025, 0.46]).cube(P::Dark, [0.0, 0.014, 0.0], [0.5, 0.004, 0.12]),
        T::Letterbox => b().cube(P::Wood, [0.0, 0.45, 0.08], [0.07, 0.9, 0.07]).cube(one(&[P::Red, P::Teal, P::Mustard, P::Metal], look), [0.0, 1.0, 0.08], [0.26, 0.24, 0.36]).cube(P::Dark, [0.0, 1.03, 0.262], [0.18, 0.03, 0.01]).cube(P::Coral, [0.145, 1.08, 0.0], [0.015, 0.16, 0.05]),
        T::Gnome => b().cylinder(one(&[P::Teal, P::Coral, P::Mustard], look), [0.0, 0.15, 0.0], [0.24, 0.3, 0.22]).ball(P::Blush, [0.0, 0.36, 0.03], [0.17, 0.16, 0.16]).cone(P::Cream, [0.0, 0.27, 0.09], [0.16, 0.2, 0.08]).rotated([180.0, 0.0, 0.0]).cone(P::Red, [0.0, 0.54, 0.0], [0.2, 0.3, 0.2]).shard(P::Coral, [0.0, 0.36, 0.12], [0.05, 0.05, 0.05]).cube(P::Dark, [0.04, 0.4, 0.1], [0.02, 0.02, 0.02]).cube(P::Dark, [-0.04, 0.4, 0.1], [0.02, 0.02, 0.02]).cube(P::Walnut, [0.06, 0.03, 0.05], [0.09, 0.06, 0.16]).cube(P::Walnut, [-0.06, 0.03, 0.05], [0.09, 0.06, 0.16]),
        T::Vending => {
            let mut m = b().cube(one(&[P::Red, P::Teal, P::Navy], look), [0.0, 0.95, 0.0], [1.0, 1.9, 0.74]).cube(P::Dark, [-0.12, 1.15, 0.372], [0.66, 1.2, 0.01]).cube(P::White, [-0.12, 1.79, 0.376], [0.62, 0.05, 0.01]).cube(P::Gunmetal, [-0.12, 0.35, 0.375], [0.6, 0.2, 0.02]).cube(P::Cream, [0.36, 1.25, 0.38], [0.18, 0.3, 0.02]).cube(P::Green, [0.36, 1.36, 0.395], [0.1, 0.03, 0.005]).cube(P::Dark, [0.36, 1.18, 0.395], [0.02, 0.08, 0.005]);
            for i in 0..16 { let (x, y) = ((i % 4) as f32 * 0.155 - 0.35, 0.68 + (i / 4) as f32 * 0.28); if (look >> i) & 3 != 0 { m = m.cylinder([P::Coral, P::Mustard, P::Haze, P::LeafLight, P::Copper][(i as usize + look as usize) % 5], [x, y + 0.09, 0.376], [0.09, 0.17, 0.04]) } m = m.cube(P::Metal, [x, y - 0.01, 0.378], [0.15, 0.012, 0.03]) }
            m
        }
        T::PhoneBox => {
            let p = P::Coral;
            let mut m = b().cube(p, [0.0, 2.36, 0.0], [1.0, 0.16, 1.0]).cube(P::Glow, [0.0, 2.27, 0.0], [0.6, 0.02, 0.6]).cube(P::Slate, [0.0, 0.03, 0.0], [0.96, 0.06, 0.96]).cube(P::Tile, [0.0, 1.2, -0.44], [0.8, 2.1, 0.02]).cube(P::Iron, [0.0, 1.35, -0.34], [0.36, 0.56, 0.16]).cylinder(P::Metal, [0.02, 1.4, -0.255], [0.16, 0.02, 0.16]).rotated([90.0, 0.0, 0.0]).segment(P::Dark, [-0.13, 1.52, -0.24], [-0.13, 1.24, -0.24], 0.05);
            for (x, z) in [(-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45)] { m = m.cube(p, [x, 1.15, z], [0.08, 2.3, 0.08]) }
            m.cube(P::Tile, [-0.45, 1.2, 0.0], [0.02, 2.0, 0.8]).cube(P::Tile, [0.45, 1.2, 0.0], [0.02, 2.0, 0.8]).cube(P::White, [0.0, 2.36, 0.505], [0.6, 0.08, 0.01])
        }
        T::Signals => b().cylinder(P::Iron, [0.0, 1.5, 0.0], [0.11, 3.0, 0.11]).cube(P::Dark, [0.0, 2.75, 0.1], [0.28, 0.8, 0.2]).cylinder(P::Rust, [0.0, 3.0, 0.21], [0.18, 0.02, 0.18]).rotated([90.0, 0.0, 0.0]).cylinder(P::Ochre, [0.0, 2.75, 0.21], [0.18, 0.02, 0.18]).rotated([90.0, 0.0, 0.0]).cylinder(P::Leaf, [0.0, 2.5, 0.21], [0.18, 0.02, 0.18]).rotated([90.0, 0.0, 0.0]).cube(P::Mustard, [0.0, 1.1, 0.08], [0.14, 0.22, 0.08]).cylinder(P::Metal, [0.0, 1.08, 0.13], [0.06, 0.02, 0.06]).rotated([90.0, 0.0, 0.0]),
        T::Hydrant => b().cylinder(P::Red, [0.0, 0.3, 0.0], [0.24, 0.6, 0.24]).ball(P::Red, [0.0, 0.6, 0.0], [0.25, 0.2, 0.25]).cylinder(P::Red, [0.0, 0.04, 0.0], [0.34, 0.08, 0.34]).cylinder(P::Metal, [0.0, 0.42, 0.14], [0.13, 0.08, 0.13]).rotated([90.0, 0.0, 0.0]).cylinder(P::Metal, [0.14, 0.42, 0.0], [0.1, 0.08, 0.1]).rotated([0.0, 0.0, 90.0]).cylinder(P::Metal, [-0.14, 0.42, 0.0], [0.1, 0.08, 0.1]).rotated([0.0, 0.0, 90.0]).cube(P::Metal, [0.0, 0.72, 0.0], [0.06, 0.05, 0.06]),
        T::Bench => b().cube(P::Wood, [0.0, 0.46, 0.12], [1.7, 0.05, 0.13]).cube(P::Wood, [0.0, 0.46, -0.05], [1.7, 0.05, 0.13]).cube(P::Wood, [0.0, 0.7, -0.19], [1.7, 0.12, 0.04]).cube(P::Wood, [0.0, 0.88, -0.22], [1.7, 0.12, 0.04]).cube(P::Iron, [-0.7, 0.23, 0.0], [0.06, 0.46, 0.4]).cube(P::Iron, [0.7, 0.23, 0.0], [0.06, 0.46, 0.4]).cube(P::Iron, [-0.7, 0.7, -0.22], [0.05, 0.5, 0.04]).cube(P::Iron, [0.7, 0.7, -0.22], [0.05, 0.5, 0.04]),
        T::Trolley => {
            let mut m = b().cube(P::Metal, [0.0, 0.42, 0.0], [0.5, 0.02, 0.78]).segment(P::Coral, [-0.25, 0.98, -0.52], [0.25, 0.98, -0.52], 0.04).cube(P::Metal, [0.0, 0.18, 0.0], [0.42, 0.03, 0.7]);
            for i in 0..5 { let y = 0.46 + i as f32 * 0.09; for x in [-0.25, 0.25] { m = m.cube(P::Metal, [x, y, 0.0], [0.012, 0.012, 0.8]) } for z in [-0.4, 0.4] { m = m.cube(P::Metal, [0.0, y, z], [0.5, 0.012, 0.012]) } }
            for i in 0..5 { let z = i as f32 * 0.19 - 0.38; for x in [-0.25, 0.25] { m = m.cube(P::Metal, [x, 0.64, z], [0.012, 0.44, 0.012]) } }
            for x in [-0.2, 0.2] { m = m.segment(P::Metal, [x, 0.9, -0.4], [x * 1.2, 0.98, -0.52], 0.02).segment(P::Metal, [x, 0.18, -0.34], [x, 0.44, -0.38], 0.03); for z in [-0.32, 0.32] { m = m.cylinder(P::Rubber, [x, 0.07, z], [0.13, 0.04, 0.13]).rotated([0.0, 0.0, 90.0]) } }
            m
        }
        T::Tyre => (0..12).fold(b(), |m, i| { let a = i as f32 * 30.0; let (s, c) = a.to_radians().sin_cos(); m.cube(P::Rubber, [0.0, c * 0.27, s * 0.27], [0.2, 0.14, 0.16]).rotated([a, 0.0, 0.0]) }),
        T::Barrel => b().cylinder(one(&[P::Rust, P::Teal, P::Mustard, P::Navy], look), [0.0, 0.0, 0.0], [0.58, 0.88, 0.58]).cylinder(P::Iron, [0.0, 0.2, 0.0], [0.61, 0.04, 0.61]).cylinder(P::Iron, [0.0, -0.2, 0.0], [0.61, 0.04, 0.61]).cylinder(P::Dark, [0.0, 0.445, 0.0], [0.5, 0.01, 0.5]),
        T::Ball => b().ball(one(&[P::Coral, P::Mustard, P::Teal], look), [0.0; 3], [0.26, 0.26, 0.26]).cube(P::Cream, [0.0; 3], [0.27, 0.05, 0.05]).cube(P::Cream, [0.0; 3], [0.05, 0.27, 0.05]).cube(P::Cream, [0.0; 3], [0.05, 0.05, 0.27]),
        T::Can => b().cylinder(P::Metal, [0.0; 3], [0.085, 0.13, 0.085]).cylinder(one(&[P::Coral, P::Mustard, P::LeafLight], look), [0.0; 3], [0.089, 0.08, 0.089]),
        T::DustBin => (0..8).fold(b().cylinder(P::Iron, [0.0, 0.38, 0.0], [0.46, 0.76, 0.46]).cylinder(P::Metal, [0.0, 0.79, 0.0], [0.52, 0.05, 0.52]).cube(P::Metal, [0.0, 0.84, 0.0], [0.16, 0.03, 0.03]), |m, i| { let (s, c) = (i as f32 * 0.785).sin_cos(); m.cube(P::Iron, [s * 0.23, 0.38, c * 0.23], [0.03, 0.7, 0.03]) }),
        // The plank; what it lies on is [`rest`].
        T::SeeSaw => b().cube(P::Coral, [0.0, 0.0, 0.0], [0.3, 0.06, 2.9]).cube(P::Mustard, [0.0, 0.05, 1.2], [0.34, 0.04, 0.34]).cube(P::Mustard, [0.0, 0.05, -1.2], [0.34, 0.04, 0.34]).segment(P::Metal, [-0.14, 0.24, 0.92], [0.14, 0.24, 0.92], 0.03).cube(P::Metal, [0.0, 0.13, 0.92], [0.03, 0.22, 0.03]).segment(P::Metal, [-0.14, 0.24, -0.92], [0.14, 0.24, -0.92], 0.03).cube(P::Metal, [0.0, 0.13, -0.92], [0.03, 0.22, 0.03]),
        T::Slide => {
            let mut m = b().segment(P::Mustard, [0.0, 1.55, -0.6], [0.0, 0.22, 1.5], 0.06).cube(P::Mustard, [0.0, 0.2, 1.65], [0.5, 0.05, 0.4]).cube(P::Coral, [0.0, 1.56, -0.8], [0.52, 0.05, 0.42]);
            for x in [-0.12_f32, 0.12, -0.2, 0.2] { m = m.segment(P::Mustard, [x, 1.55, -0.6], [x, 0.22, 1.5], 0.09) }
            for x in [-0.27, 0.27] { m = m.segment(P::Coral, [x, 1.68, -0.6], [x, 0.36, 1.5], 0.05).segment(P::Iron, [x, 1.55, -0.98], [x, 0.0, -1.35], 0.05).segment(P::Iron, [x, 1.5, -0.62], [x, 0.0, -0.62], 0.05).segment(P::Coral, [x, 1.55, -0.98], [x, 2.05, -0.95], 0.04) }
            for i in 0..5 { let t = i as f32 / 5.0; m = m.cube(P::Iron, [0.0, 0.25 + t * 1.4, -1.3 + t * 0.33], [0.5, 0.04, 0.09]) }
            m
        }
        // The seat, hung from nought; the frame is [`rest`].
        T::Swing => b().segment(P::Iron, [-0.24, 0.0, 0.0], [-0.24, -1.75, 0.0], 0.018).segment(P::Iron, [0.24, 0.0, 0.0], [0.24, -1.75, 0.0], 0.018).cube(P::Walnut, [0.0, -1.76, 0.0], [0.54, 0.04, 0.24]),
        T::Sign => {
            let m = b().cylinder(P::Iron, [0.0, 1.1, 0.0], [0.07, 2.2, 0.07]);
            match look % 4 {
                0 => m.cube(P::Haze, [0.0, 2.0, 0.05], [0.7, 0.24, 0.02]).cube(P::Cream, [-0.05, 2.0, 0.063], [0.4, 0.05, 0.005]).cone(P::Cream, [0.2, 2.0, 0.063], [0.14, 0.14, 0.005]).rotated([0.0, 0.0, -90.0]),
                1 => m.cylinder(P::Red, [0.0, 2.0, 0.05], [0.56, 0.02, 0.56]).rotated([90.0, 0.0, 0.0]).cube(P::Cream, [0.0, 2.0, 0.065], [0.4, 0.1, 0.005]),
                2 => m.cube(P::Mustard, [0.0, 2.0, 0.05], [0.46, 0.46, 0.02]).rotated([0.0, 0.0, 45.0]).cube(P::Dark, [0.02, 1.98, 0.064], [0.2, 0.09, 0.005]).cube(P::Dark, [0.12, 2.08, 0.064], [0.05, 0.12, 0.005]).cube(P::Dark, [-0.05, 1.88, 0.064], [0.03, 0.14, 0.005]).cube(P::Dark, [0.08, 1.88, 0.064], [0.03, 0.14, 0.005]),
                _ => m.cube(P::Cream, [0.0, 2.0, 0.05], [0.62, 0.42, 0.02]).cube(P::Coral, [0.0, 2.1, 0.063], [0.5, 0.06, 0.005]).cube(P::Dark, [0.0, 1.96, 0.063], [0.46, 0.04, 0.005]),
            }
        }
        T::Poster => b().cube(one(&[P::Bone, P::Blush, P::Haze], look), [0.0, 1.5, 0.012], [0.62, 0.86, 0.012]).cube(P::Dark, [0.0, 1.82, 0.02], [0.5, 0.09, 0.004]).cube(one(&CLOTH, look), [0.0, 1.5, 0.02], [0.4, 0.38, 0.004]).cube(P::Dark, [0.0, 1.21, 0.02], [0.44, 0.03, 0.004]).cube(P::Dark, [-0.04, 1.15, 0.02], [0.34, 0.03, 0.004]),
        T::GasBottle => b().cylinder(one(&[P::Coral, P::Mustard, P::Haze], look), [0.0, 0.32, 0.0], [0.34, 0.54, 0.34]).ball(P::Iron, [0.0, 0.58, 0.0], [0.32, 0.18, 0.32]).cylinder(P::Metal, [0.0, 0.7, 0.0], [0.06, 0.1, 0.06]).cylinder(P::Iron, [0.0, 0.03, 0.0], [0.3, 0.06, 0.3]).cube(P::Red, [0.0, 0.76, 0.0], [0.1, 0.02, 0.03]),
        T::Postbox => b().cylinder(P::Red, [0.0, 0.7, 0.0], [0.46, 1.3, 0.46]).ball(P::Red, [0.0, 1.35, 0.0], [0.5, 0.24, 0.5]).cylinder(P::Dark, [0.0, 0.06, 0.0], [0.5, 0.12, 0.5]).cube(P::Dark, [0.0, 1.1, 0.225], [0.24, 0.05, 0.02]).cube(P::Cream, [0.0, 0.92, 0.228], [0.18, 0.16, 0.01]),
        T::Valve => (0..6).fold(b().cylinder(P::Red, [0.0; 3], [0.06, 0.05, 0.06]).rotated([90.0, 0.0, 0.0]), |m, i| { let a = i as f32 * 1.047; let n = a + 1.047; m.segment(P::Red, [a.sin() * 0.16, a.cos() * 0.16, 0.0], [n.sin() * 0.16, n.cos() * 0.16, 0.0], 0.03).segment(P::Red, [0.0; 3], [a.sin() * 0.16, a.cos() * 0.16, 0.0], 0.02) }),
        T::WriteWall => b().cube(P::Brick, [0.0, 1.05, 0.0], [2.2, 2.1, 0.18]).cube(P::Slate, [0.0, 2.12, 0.0], [2.3, 0.08, 0.26]).cube(P::Slate, [0.0, 1.25, 0.095], [1.9, 1.3, 0.01]).cube(P::Oak, [0.0, 0.55, 0.14], [0.9, 0.04, 0.12]).cube(P::Cream, [-0.2, 0.58, 0.15], [0.1, 0.03, 0.03]).cube(P::Mustard, [0.05, 0.58, 0.15], [0.08, 0.03, 0.03]).cube(P::Coral, [0.24, 0.58, 0.15], [0.08, 0.03, 0.03]),
        T::Scarecrow => b().cube(P::Wood, [0.0, 1.0, 0.0], [0.1, 2.0, 0.1]).cube(P::Wood, [0.0, 1.5, 0.0], [1.5, 0.09, 0.09]).cube(P::Rose, [0.0, 1.35, 0.0], [0.6, 0.7, 0.3]).cube(P::Canvas, [0.0, 1.95, 0.0], [0.34, 0.36, 0.34]).cube(P::Walnut, [0.0, 2.18, 0.0], [0.7, 0.05, 0.7]).cylinder(P::Walnut, [0.0, 2.28, 0.0], [0.34, 0.2, 0.34]).cube(P::Dark, [0.08, 2.0, 0.172], [0.06, 0.06, 0.01]).cube(P::Dark, [-0.08, 2.0, 0.172], [0.06, 0.06, 0.01]).segment(P::Dark, [-0.1, 1.86, 0.172], [0.1, 1.88, 0.172], 0.015).shard(P::Ochre, [0.78, 1.5, 0.0], [0.16, 0.14, 0.14]).shard(P::Ochre, [-0.78, 1.5, 0.0], [0.16, 0.14, 0.14]),
        T::WindPump => (0..8).fold(b().cylinder(P::Iron, [0.0; 3], [0.24, 0.2, 0.24]).rotated([90.0, 0.0, 0.0]), |m, i| { let a = i as f32 * 45.0; let (s, c) = a.to_radians().sin_cos(); m.cube(P::Metal, [-s * 0.85, c * 0.85, 0.0], [0.34, 1.3, 0.03]).rotated([0.0, 14.0, a]) }),
        T::Flowers => (0..5).fold(b(), |m, i| { let (s, c) = (i as f32 * 2.4 + look as f32).sin_cos(); let r = 0.07 + i as f32 * 0.03; let t = 0.2 + (i % 3) as f32 * 0.05; m.segment(P::Leaf, [s * r * 0.6, 0.0, c * r * 0.6], [s * r, t, c * r], 0.014).shard([P::Cream, P::Blush, P::Haze, P::Mustard][(i + look as usize) % 4], [s * r, t + 0.02, c * r], [0.08, 0.05, 0.08]).shard(P::Mustard, [s * r, t + 0.04, c * r], [0.03, 0.03, 0.03]) }),
        T::Mushrooms => (0..4).fold(b(), |m, i| { let (s, c) = (i as f32 * 1.9 + look as f32).sin_cos(); let r = 0.09 + i as f32 * 0.02; let t = 0.08 + (i % 3) as f32 * 0.04; m.cylinder(P::Cream, [s * r, t / 2.0, c * r], [0.035, t, 0.035]).cone(P::Teal, [s * r, t + 0.02, c * r], [0.13, 0.06, 0.13]).cylinder(P::Aether, [s * r, t - 0.005, c * r], [0.08, 0.008, 0.08]) }),
        T::Hollow => b().cube(P::Sage, [0.0, 1.05, 0.01], [1.1, 2.0, 0.02]).cube(P::Cream, [0.0, 2.06, 0.012], [1.14, 0.03, 0.024]).segment(P::Dark, [-0.2, 1.7, 0.022], [0.05, 1.2, 0.022], 0.012).segment(P::Dark, [0.05, 1.2, 0.022], [-0.1, 0.8, 0.022], 0.01).segment(P::Dark, [0.05, 1.2, 0.022], [0.3, 1.0, 0.022], 0.008),
        T::RedBook => b().cube(P::Coral, [0.0, 0.0, 0.0], [0.06, 0.27, 0.2]).cube(P::Gold, [0.0, 0.05, 0.101], [0.05, 0.03, 0.004]).cube(P::Gold, [0.0, -0.06, 0.101], [0.05, 0.015, 0.004]),
        T::KeyBox => b().cube(P::Walnut, [0.0, 0.17, 0.0], [0.6, 0.34, 0.4]).cube(P::Gold, [0.0, 0.35, 0.0], [0.62, 0.05, 0.42]).cube(P::Gold, [0.0, 0.24, 0.205], [0.12, 0.14, 0.02]).cube(P::Dark, [0.0, 0.23, 0.217], [0.02, 0.05, 0.004]),
        T::Combination => b().cube(P::Gunmetal, [0.0, 0.47, 0.0], [0.8, 0.94, 0.7]).cube(P::Iron, [0.0, 0.5, 0.355], [0.68, 0.78, 0.02]).cylinder(P::Metal, [-0.05, 0.6, 0.38], [0.24, 0.05, 0.24]).rotated([90.0, 0.0, 0.0]).cube(P::Red, [-0.05, 0.7, 0.41], [0.015, 0.05, 0.01]).segment(P::Metal, [0.2, 0.5, 0.4], [0.2, 0.34, 0.4], 0.035),
        T::PaintedDoor => b().cube(P::Teal, [0.0, 1.05, 0.006], [0.94, 2.1, 0.008]).cube(P::Shell, [-0.2, 1.55, 0.012], [0.3, 0.7, 0.004]).cube(P::Shell, [0.2, 1.55, 0.012], [0.3, 0.7, 0.004]).cube(P::Shell, [-0.2, 0.6, 0.012], [0.3, 0.8, 0.004]).cube(P::Shell, [0.2, 0.6, 0.012], [0.3, 0.8, 0.004]).cylinder(P::Mustard, [0.37, 1.05, 0.014], [0.08, 0.006, 0.08]).rotated([90.0, 0.0, 0.0]),
        T::OldLamp => b().cylinder(P::Iron, [0.0, 0.04, 0.0], [0.26, 0.08, 0.26]).cylinder(P::Iron, [0.0, 0.45, 0.0], [0.05, 0.8, 0.05]).cube(P::Copper, [0.0, 0.86, 0.0], [0.22, 0.03, 0.22]).cube(P::Copper, [0.0, 1.14, 0.0], [0.24, 0.03, 0.24]).cone(P::Copper, [0.0, 1.22, 0.0], [0.24, 0.12, 0.24]).cube(P::Copper, [-0.1, 1.0, -0.1], [0.02, 0.28, 0.02]).cube(P::Copper, [0.1, 1.0, -0.1], [0.02, 0.28, 0.02]).cube(P::Copper, [-0.1, 1.0, 0.1], [0.02, 0.28, 0.02]).cube(P::Copper, [0.1, 1.0, 0.1], [0.02, 0.28, 0.02]).cylinder(P::Cream, [0.0, 0.93, 0.0], [0.06, 0.12, 0.06]),
        // What swings of it, hung from nought.
        T::HandBell => b().cone(P::Gold, [0.0, -0.22, 0.0], [0.36, 0.4, 0.36]).cylinder(P::Gold, [0.0, -0.42, 0.0], [0.38, 0.03, 0.38]).shard(P::Iron, [0.0, -0.45, 0.0], [0.08, 0.1, 0.08]).segment(P::Linen, [0.0, -0.46, 0.0], [0.0, -0.85, 0.0], 0.022),
        T::Lift => b().cube(P::Metal, [-0.35, 1.1, 0.02], [0.66, 2.2, 0.04]).cube(P::Metal, [0.35, 1.1, 0.02], [0.66, 2.2, 0.04]).cube(P::Dark, [0.0, 1.1, 0.042], [0.02, 2.2, 0.004]).cube(P::Gold, [0.0, 2.26, 0.03], [1.5, 0.1, 0.06]).cube(P::Copper, [0.86, 1.2, 0.02], [0.18, 0.34, 0.04]).cylinder(P::Glow, [0.86, 1.28, 0.045], [0.06, 0.01, 0.06]).rotated([90.0, 0.0, 0.0]).cylinder(P::Cream, [0.86, 1.14, 0.045], [0.06, 0.01, 0.06]).rotated([90.0, 0.0, 0.0]).cube(P::Glow, [0.0, 2.26, 0.064], [0.16, 0.05, 0.005]),
        T::LastStep => b().cube(P::Dark, [0.06, 0.0, 0.0], [0.09, 0.012, 0.26]).cube(P::Dark, [-0.12, 0.0, 0.05], [0.09, 0.012, 0.26]).cube(P::Burnt, [0.0, -0.002, 0.45], [0.7, 0.01, 0.5]),
        T::Radio => legs_round(b().cube(P::Oak, [0.0, 0.72, 0.18], [0.5, 0.04, 0.34]), P::Oak, 0.18, 0.2, 0.13, 0.7).cube(one(&[P::Teal, P::Coral, P::Cream, P::Walnut], look), [0.0, 0.87, 0.18], [0.44, 0.24, 0.17]).cylinder(P::Linen, [-0.1, 0.86, 0.27], [0.18, 0.02, 0.18]).rotated([90.0, 0.0, 0.0]).cube(P::Ochre, [0.11, 0.92, 0.27], [0.15, 0.06, 0.012]).cylinder(P::Metal, [0.07, 0.81, 0.27], [0.04, 0.03, 0.04]).rotated([90.0, 0.0, 0.0]).cylinder(P::Metal, [0.15, 0.81, 0.27], [0.04, 0.03, 0.04]).rotated([90.0, 0.0, 0.0]).segment(P::Metal, [-0.18, 0.98, 0.13], [-0.3, 1.36, 0.13], 0.01).cube(P::Dark, [0.0, 1.01, 0.18], [0.24, 0.03, 0.03]),
        T::NumberRadio => legs_round(b().cube(P::Oak, [0.0, 0.72, 0.18], [0.5, 0.04, 0.34]), P::Oak, 0.18, 0.2, 0.13, 0.7).cube(P::Walnut, [0.0, 0.88, 0.18], [0.42, 0.26, 0.2]).cube(P::Ochre, [-0.08, 0.88, 0.285], [0.2, 0.18, 0.01]).cylinder(P::Cream, [0.13, 0.93, 0.285], [0.07, 0.03, 0.07]).rotated([90.0, 0.0, 0.0]).cylinder(P::Cream, [0.13, 0.82, 0.285], [0.05, 0.03, 0.05]).rotated([90.0, 0.0, 0.0]).segment(P::Metal, [0.18, 1.0, 0.12], [0.34, 1.5, 0.12], 0.012),
        T::Plaque => b().cube(P::Wood, [0.0, 0.5, 0.0], [0.06, 1.0, 0.05]).cube(P::Oak, [0.0, 1.05, 0.03], [0.56, 0.34, 0.03]).cube(P::Bone, [0.0, 1.05, 0.048], [0.48, 0.26, 0.005]).cube(P::Dark, [0.0, 1.12, 0.052], [0.36, 0.025, 0.003]).cube(P::Dark, [-0.03, 1.06, 0.052], [0.3, 0.025, 0.003]).cube(P::Dark, [0.01, 1.0, 0.052], [0.34, 0.025, 0.003]),
        T::Organ => {
            let mut m = b().cube(P::Walnut, [0.0, 0.5, -0.05], [1.5, 1.0, 0.5]).cube(P::Walnut, [0.0, 0.84, 0.24], [1.4, 0.06, 0.22]).cube(P::Cream, [0.0, 0.88, 0.25], [1.26, 0.02, 0.18]).cube(P::Dark, [0.0, 0.895, 0.21], [1.2, 0.02, 0.08]).cube(P::Bone, [0.0, 1.14, 0.2], [0.4, 0.28, 0.01]);
            for i in 0..9 { let t = 0.7 + 0.5 * (1.0 - (i as f32 - 4.0).abs() / 4.0); m = m.cylinder(if i % 2 == 0 { P::Copper } else { P::Gold }, [i as f32 * 0.15 - 0.6, 1.0 + t / 2.0, -0.12], [0.11, t, 0.11]) }
            m
        }
        // The rest is drawn by whoever put it there.
        _ => b(),
    }
}

/// Where nought of the moving part is, seen from its foot.
#[must_use]
pub fn pivot(what: T) -> [f32; 3] {
    match what {
        T::Picture => [0.0, 1.55, 0.0], T::Fan => [0.0, 1.12, 0.02], T::Clock => [0.0, 1.72, 0.14], T::Globe => [0.0, 1.0, 0.0], T::Curtain => [0.0, 1.5, 0.08], T::SeeSaw => [0.0, 0.55, 0.0], T::Swing => [0.0, 2.3, 0.0],
        T::Valve => [0.0, 0.8, 0.13], T::WindPump => [0.0, 7.2, 0.8], T::HandBell => [0.0, 1.98, 0.1], T::Tyre => [0.0, 0.33, 0.0], T::Barrel => [0.0, 0.44, 0.0], T::Ball => [0.0, 0.13, 0.0], T::Can => [0.0, 0.065, 0.0], T::RedBook => [0.0, 1.4, 0.12], T::Chandelier => [0.0, -0.5, 0.0], T::Bottle => [0.0, 0.74, 0.0], T::Mat => [0.0, 0.02, 0.0],
        _ => [0.0; 3],
    }
}

/// What of it stands still, where only a part of it moves.
#[must_use]
pub fn rest(what: T, look: u32) -> Option<BlockModel> { rests(what, look).map(apart) }

fn rests(what: T, look: u32) -> Option<BlockModel> {
    Some(match what {
        T::Fan => b().cylinder(P::Iron, [0.0, 0.02, 0.0], [0.36, 0.04, 0.36]).cylinder(P::Metal, [0.0, 0.55, -0.06], [0.04, 1.06, 0.04]).cube(P::Metal, [0.0, 1.1, -0.06], [0.1, 0.1, 0.12]),
        T::Clock => { let p = one(&[P::Walnut, P::Oak], look); b().cube(p, [0.0, 0.5, 0.09], [0.38, 1.0, 0.18]).cube(p, [0.0, 1.05, 0.1], [0.44, 0.1, 0.2]).cube(p, [0.0, 1.5, 0.06], [0.34, 0.8, 0.12]).cube(P::Dark, [0.0, 1.36, 0.122], [0.22, 0.46, 0.004]).cube(p, [0.0, 1.98, 0.1], [0.46, 0.32, 0.2]).cylinder(P::Cream, [0.0, 1.98, 0.205], [0.28, 0.01, 0.28]).rotated([90.0, 0.0, 0.0]).segment(P::Dark, [0.0, 1.98, 0.215], [-0.08, 1.98, 0.215], 0.016).segment(P::Dark, [0.0, 1.98, 0.215], [-0.05, 1.89, 0.215], 0.012) }
        T::Globe => b().cylinder(P::Walnut, [0.0, 0.02, 0.0], [0.4, 0.04, 0.4]).cylinder(P::Walnut, [0.0, 0.4, 0.0], [0.05, 0.76, 0.05]).segment(P::Gold, [0.0, 0.76, 0.0], [0.2, 0.92, 0.0], 0.02).segment(P::Gold, [0.2, 0.92, 0.0], [0.07, 1.2, 0.0], 0.02),
        T::Bottle => four_legs(b().cube(P::Wood, [0.0, 0.72, 0.0], [0.6, 0.04, 0.26]), P::Wood, 0.25, 0.09, 0.7),
        T::Curtain => b().segment(P::Gold, [-0.75, 2.36, 0.08], [0.75, 2.36, 0.08], 0.03).segment(P::Gold, [-0.71, 2.36, 0.0], [-0.71, 2.36, 0.08], 0.024).segment(P::Gold, [0.71, 2.36, 0.0], [0.71, 2.36, 0.08], 0.024).ball(P::Gold, [-0.76, 2.36, 0.08], [0.07, 0.07, 0.07]).ball(P::Gold, [0.76, 2.36, 0.08], [0.07, 0.07, 0.07]).cube(P::Walnut, [0.0, 1.5, 0.012], [1.2, 1.5, 0.024]).cube(P::Glass, [0.0, 1.5, 0.026], [1.08, 1.38, 0.006]).cube(P::Walnut, [0.0, 1.5, 0.034], [0.05, 1.4, 0.01]).cube(P::Walnut, [0.0, 1.5, 0.034], [1.1, 0.05, 0.01]),
        T::SeeSaw => b().segment(P::Iron, [-0.24, 0.0, 0.0], [0.0, 0.5, 0.0], 0.07).segment(P::Iron, [0.24, 0.0, 0.0], [0.0, 0.5, 0.0], 0.07).segment(P::Iron, [-0.2, 0.48, 0.0], [0.2, 0.48, 0.0], 0.07),
        T::Swing => b().segment(P::Mustard, [-0.8, 2.3, 0.0], [0.8, 2.3, 0.0], 0.09).segment(P::Mustard, [-0.75, 2.3, 0.0], [-0.95, 0.0, 0.8], 0.08).segment(P::Mustard, [-0.75, 2.3, 0.0], [-0.95, 0.0, -0.8], 0.08).segment(P::Mustard, [0.75, 2.3, 0.0], [0.95, 0.0, 0.8], 0.08).segment(P::Mustard, [0.75, 2.3, 0.0], [0.95, 0.0, -0.8], 0.08),
        T::Valve => b().segment(P::Rust, [-0.5, 0.0, -0.05], [-0.5, 0.8, -0.05], 0.12).segment(P::Rust, [-0.5, 0.8, -0.05], [0.5, 0.8, -0.05], 0.12).segment(P::Rust, [0.5, 0.8, -0.05], [0.5, 0.0, -0.05], 0.12).cylinder(P::Iron, [0.0, 0.8, 0.02], [0.05, 0.2, 0.05]).rotated([90.0, 0.0, 0.0]),
        T::HandBell => b().cube(P::Oak, [0.0, 1.0, -0.3], [0.12, 2.1, 0.12]).segment(P::Oak, [0.0, 2.0, -0.3], [0.0, 2.0, 0.12], 0.08).segment(P::Oak, [0.0, 1.6, -0.3], [0.0, 1.95, 0.0], 0.05),
        _ => return None,
    })
}

/// What is seen more while it is on, or open, or broken: laid over what is there.
#[must_use]
pub fn over(what: T, look: u32, open: bool) -> Option<BlockModel> {
    let mut m = laid_over(what, look, open)?;
    // It has to stand off from what it lies on as well.
    let mut whole = shape(what, look);
    let under = whole.parts.len();
    whole.parts.append(&mut m.parts);
    separate(&mut whole.parts, WORLD_GAP);
    m.parts = whole.parts.split_off(under);
    Some(m)
}

/// Whether anything does: asked of everything near in every picture, so it must not cost a model.
#[must_use]
pub fn is_over(what: T, open: bool) -> bool {
    open && matches!(what, T::Fridge | T::Cabinet | T::Drawers | T::Letterbox | T::Candle | T::GraveLight | T::OldLamp | T::Jukebox | T::MusicBox | T::NumberRadio | T::Radio)
}

fn laid_over(what: T, look: u32, open: bool) -> Option<BlockModel> {
    Some(match what {
        T::Fridge if open => b().cube(P::White, [0.0, 0.95, 0.352], [0.6, 1.55, 0.01]).cube(P::Dark, [0.0, 0.95, 0.359], [0.52, 1.45, 0.004]).cube(P::Haze, [0.0, 0.6, 0.363], [0.52, 0.02, 0.004]).cube(P::Haze, [0.0, 1.1, 0.363], [0.52, 0.02, 0.004]).shard(P::Coral, [0.12, 0.68, 0.38], [0.1, 0.1, 0.05]).cube(P::White, [0.0, 1.64, 0.365], [0.3, 0.05, 0.01]).cube(P::Porcelain, [-0.37, 0.95, 0.68], [0.06, 1.7, 0.66]).cube(P::Metal, [-0.42, 1.1, 0.95], [0.04, 0.4, 0.04]),
        T::Cabinet if open => b().cube(P::Dark, [0.0, 1.1, 0.18], [0.6, 1.0, 0.01]).cube(P::Cream, [-0.15, 1.05, 0.19], [0.1, 0.14, 0.02]).cylinder(P::Copper, [0.1, 1.05, 0.19], [0.08, 0.14, 0.03]).cube(P::Metal, [-0.33, 1.1, 0.34], [0.03, 1.0, 0.3]),
        T::Drawers if open => b().cube(P::Oak, [0.0, 0.2, 0.42], [0.8, 0.16, 0.36]).cube(P::Dark, [0.0, 0.285, 0.42], [0.72, 0.01, 0.3]).cube(P::Linen, [0.1, 0.295, 0.42], [0.3, 0.02, 0.2]).cube(P::Gold, [0.0, 0.2, 0.61], [0.12, 0.03, 0.02]),
        T::Letterbox if open => b().cube(one(&[P::Red, P::Teal, P::Mustard, P::Metal], look), [0.0, 0.86, 0.36], [0.24, 0.02, 0.2]).cube(P::Dark, [0.0, 1.0, 0.264], [0.2, 0.18, 0.005]).cube(P::Bone, [0.02, 0.94, 0.26], [0.14, 0.02, 0.1]),
        T::Candle if open => b().cone(P::Glow, [0.0, 0.91, 0.0], [0.04, 0.09, 0.04]).shard(P::White, [0.0, 0.89, 0.0], [0.015, 0.03, 0.015]),
        T::GraveLight if open => b().cone(P::Glow, [0.0, 0.27, 0.0], [0.05, 0.11, 0.05]).shard(P::White, [0.0, 0.25, 0.0], [0.02, 0.04, 0.02]),
        T::OldLamp if open => b().cone(P::Glow, [0.0, 1.04, 0.0], [0.06, 0.12, 0.06]).cube(P::Spark, [0.0, 0.99, 0.0], [0.13, 0.2, 0.13]),
        T::Jukebox if open => b().cube(P::Glow, [-0.34, 0.75, 0.3], [0.045, 1.0, 0.015]).cube(P::Red, [0.34, 0.75, 0.3], [0.045, 1.0, 0.015]).cube(P::Violet, [0.0, 0.4, 0.29], [0.4, 0.05, 0.01]).cube(P::Aether, [0.0, 0.3, 0.29], [0.4, 0.05, 0.01]).cube(P::Glow, [0.0, 0.5, 0.29], [0.4, 0.05, 0.01]),
        T::MusicBox if open => b().cone(P::Cream, [0.0, 0.88, 0.0], [0.09, 0.08, 0.09]).cylinder(P::Blush, [0.0, 0.94, 0.0], [0.02, 0.08, 0.02]).ball(P::Blush, [0.0, 0.99, 0.0], [0.035, 0.035, 0.035]).segment(P::Blush, [0.0, 0.95, 0.0], [0.05, 1.02, 0.0], 0.01),
        T::Radio if open => b().cube(P::Glow, [0.11, 0.92, 0.28], [0.13, 0.045, 0.01]).cube(P::Red, [0.12, 0.92, 0.288], [0.008, 0.05, 0.006]),
        T::NumberRadio if open => b().cube(P::Glow, [0.05, 0.99, 0.285], [0.2, 0.02, 0.01]).shard(P::Red, [0.17, 0.99, 0.288], [0.02, 0.02, 0.02]),
        _ => return None,
    })
}

/// What lies there after it went to pieces.
#[must_use]
pub fn wreckage(what: T) -> BlockModel {
    let paints: [P; 3] = match what { T::Mirror | T::Bottle => [P::Haze, P::Tile, P::Leaf], T::Gnome => [P::Red, P::Cream, P::Teal], T::Hollow => [P::Cream, P::Brick, P::Sage], T::Television | T::Fan => [P::Glass, P::Dark, P::Metal], _ => [P::Walnut, P::Cream, P::Metal] };
    (0..9).fold(b(), |m, i| { let (s, c) = (i as f32 * 2.4).sin_cos(); let r = 0.08 + i as f32 * 0.045; m.shard(paints[i % 3], [s * r, 0.025, c * r], [0.1 - i as f32 * 0.005, 0.04, 0.07]) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::touch::{Drawn, TABLE};

    #[test]
    fn what_has_something_over_it_is_known_without_making_it() {
        for r in &TABLE { for open in [false, true] { assert_eq!(is_over(r.what, open), laid_over(r.what, 0, open).is_some(), "{}", r.name) } }
    }

    #[test]
    fn what_is_said_to_be_drawn_here_is() {
        for r in TABLE.iter() {
            let m = shape(r.what, 7);
            assert_eq!(m.parts.is_empty(), r.drawn == Drawn::Already, "{:?}: {} parts, but it is said to be {:?}", r.what, m.parts.len(), r.drawn);
            assert!(m.parts.iter().all(|p| p.pos.is_finite() && p.pos.length() < 4.0), "{:?}", r.what);
        }
    }

    /// Two faces in one plane flicker: in the thing itself, against what of it stands still, and against what
    /// is laid over it when it is on.
    #[test]
    fn no_two_faces_of_a_thing_are_in_the_same_place() {
        /// Models differ by what is left of their number after division by this or less.
        const LOOKS: u32 = 12;
        let mut bad = Vec::new();
        for r in TABLE.iter() { for look in 0..LOOKS {
            let mut m = shape(r.what, look).parts;
            for p in &mut m { p.pos += glam::Vec3::from(pivot(r.what)) }
            m.extend(rest(r.what, look).into_iter().flat_map(|m| m.parts));
            for open in [false, true] {
                let mut all = m.clone();
                all.extend(over(r.what, look, open).into_iter().flat_map(|m| m.parts));
                // A hair less than what they are kept apart by, for the rounding.
                for (a, b) in oz_core::flush::fights(&all, WORLD_GAP * 0.9) { bad.push(format!("{:?} look {look} open {open}: {:?} and {:?} at {}", r.what, all[a].paint, all[b].paint, all[a].pos)) }
            }
        } }
        assert!(bad.is_empty(), "{} pairs:\n{}", bad.len(), bad.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
    }
}
