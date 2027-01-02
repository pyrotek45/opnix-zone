//! What things look like that can be carried, driven, put up, opened or met by the road.

use crate::{
    data::{blades::BladeKind, bodies, fits::{Fit, Worked}, guns::{Gun, GunKind, GunSeed, Maker}, happenings::Prop, lore::Scene, recipes::Works, stuff::{Rare, Stuff}},
    sim::{bag::Item, chunk::CarKind},
};
use bevy::prelude::*;
use oz_core::{arsenal::{assemble, slot}, model::{BlockModel, Paint as P}};

fn b() -> BlockModel {
    BlockModel::new()
}

/// Something of one's own: a model of it about as large as it is.
pub fn item(i: &Item) -> BlockModel {
    match i {
        Item::Gun { seed, .. } => gun(&seed.build()),
        Item::Blade { seed, .. } => blade(seed.kind, seed.rare),
        Item::Plate { seed, .. } => {
            let (shell, trim) = ([P::Iron, P::Gunmetal, P::Navy, P::Rust, P::Olive][seed.seed as usize % 5], seed.rare.paint());
            b().cube(shell, [0.0, 0.05, 0.0], [0.42, 0.36, 0.07]).cube(shell, [0.0, -0.2, 0.0], [0.30, 0.14, 0.06]).cube(trim, [0.0, 0.1, -0.04], [0.2, 0.16, 0.02]).cube(P::Canvas, [-0.17, 0.28, 0.02], [0.06, 0.14, 0.05]).cube(P::Canvas, [0.17, 0.28, 0.02], [0.06, 0.14, 0.05])
                .cylinder(P::Steel, [-0.17, 0.18, -0.045], [0.03, 0.02, 0.03]).rotated([90.0, 0.0, 0.0]).cylinder(P::Steel, [0.17, 0.18, -0.045], [0.03, 0.02, 0.03]).rotated([90.0, 0.0, 0.0])
        }
        Item::Fit { fit, .. } => part(*fit),
        Item::Core { seed } => {
            let glow = [P::Aether, P::Glow, P::Violet, P::Green, P::Blue][seed.seed as usize % 5];
            b().shard(glow, [0.0, 0.0, 0.0], [0.13, 0.22, 0.13]).cylinder(P::Copper, [0.0, 0.12, 0.0], [0.16, 0.03, 0.16]).cylinder(P::Copper, [0.0, -0.12, 0.0], [0.16, 0.03, 0.16]).segment(P::Gold, [0.07, -0.12, 0.0], [0.07, 0.12, 0.0], 0.012).segment(P::Gold, [-0.07, -0.12, 0.0], [-0.07, 0.12, 0.0], 0.012).cube(seed.rare.paint(), [0.0, 0.15, 0.0], [0.05, 0.03, 0.05])
        }
    }
}

/// All of a gun, in one.
pub fn gun(g: &Gun) -> BlockModel {
    let m = assemble(&g.def, &g.parts);
    if g.seed.worked.charm == 0 { m } else { m.merged(&charm(g.seed.worked.charm), charm_at(g)) }
}

/// Where on a gun a charm hangs: at its left side, where whoever holds it sees it.
pub fn charm_at(g: &Gun) -> [f32; 3] {
    g.def.frame.map_or([-0.05, 0.02, -0.1], |f| [-f.width * 0.5 - 0.022, f.height * 0.30, -f.receiver * 0.12])
}

/// What hangs from a gun, on a bit of chain, from where it is tied down.
pub fn charm(which: u8) -> BlockModel {
    let m = b().cylinder(P::Steel, [0.0, 0.0, 0.0], [0.010, 0.006, 0.010]).segment(P::Steel, [0.0, 0.0, 0.0], [0.0, -0.022, 0.0], 0.003);
    match which {
        1 => m.cylinder(P::Gold, [0.0, -0.030, 0.0], [0.018, 0.005, 0.018]).rotated([90.0, 0.0, 0.0]).cube(P::Gold, [0.0, -0.050, 0.0], [0.005, 0.028, 0.004]).cube(P::Gold, [0.006, -0.060, 0.0], [0.010, 0.004, 0.004]).cube(P::Gold, [0.006, -0.053, 0.0], [0.008, 0.004, 0.004]),
        2 => m.cube(P::Porcelain, [0.0, -0.034, 0.0], [0.022, 0.022, 0.022]).rotated([0.0, 30.0, 0.0]).cube(P::Dark, [0.0, -0.034, 0.0], [0.005, 0.005, 0.0235]).rotated([0.0, 30.0, 0.0]).cube(P::Red, [0.0, -0.034, 0.0], [0.0235, 0.006, 0.006]).rotated([0.0, 30.0, 0.0]),
        3 => m.cone(P::Gold, [0.0, -0.034, 0.0], [0.024, 0.026, 0.024]).cylinder(P::Gold, [0.0, -0.047, 0.0], [0.027, 0.004, 0.027]).ball(P::Copper, [0.0, -0.051, 0.0], [0.007, 0.007, 0.007]),
        4 => m.ball(P::Mustard, [0.0, -0.044, 0.0], [0.024, 0.018, 0.030]).ball(P::Mustard, [0.0, -0.030, -0.008], [0.017, 0.017, 0.017]).cube(P::Coral, [0.0, -0.031, -0.019], [0.009, 0.004, 0.009]).cube(P::Dark, [-0.008, -0.027, -0.012], [0.003, 0.003, 0.003]).cube(P::Mustard, [0.0, -0.038, 0.015], [0.010, 0.008, 0.008]),
        5 => m.ball(P::Porcelain, [0.0, -0.036, 0.0], [0.026, 0.026, 0.026]).cube(P::Dark, [0.0, -0.036, 0.0], [0.008, 0.008, 0.0265]).cube(P::Dark, [0.0, -0.036, 0.0], [0.0265, 0.008, 0.008]).cube(P::Dark, [0.0, -0.036, 0.0], [0.008, 0.0265, 0.008]),
        6 => m.ball(P::Glow, [0.0, -0.037, 0.0], [0.022, 0.024, 0.022]).cylinder(P::Red, [0.0, -0.024, 0.0], [0.014, 0.004, 0.014]).cylinder(P::Red, [0.0, -0.050, 0.0], [0.014, 0.004, 0.014]).segment(P::Red, [0.0, -0.052, 0.0], [0.0, -0.062, 0.0], 0.003),
        7 => m.cylinder(P::Porcelain, [0.0, -0.036, 0.0], [0.024, 0.020, 0.024]).cylinder(P::Walnut, [0.0, -0.0265, 0.0], [0.019, 0.002, 0.019]).cube(P::Navy, [0.0, -0.036, 0.0], [0.0245, 0.004, 0.0245]).segment(P::Porcelain, [0.012, -0.031, 0.0], [0.020, -0.036, 0.0], 0.004).segment(P::Porcelain, [0.020, -0.036, 0.0], [0.012, -0.041, 0.0], 0.004),
        8 => m.cube(P::Steel, [0.0, -0.038, 0.0], [0.004, 0.030, 0.017]).cube(P::Dark, [-0.002, -0.034, 0.0], [0.002, 0.002, 0.012]).cube(P::Dark, [-0.002, -0.039, 0.0], [0.002, 0.002, 0.012]).cube(P::Dark, [-0.002, -0.044, 0.0], [0.002, 0.002, 0.009]),
        9 => m.cylinder(P::Copper, [0.0, -0.028, 0.0], [0.013, 0.012, 0.013]).ball(P::Glass, [0.0, -0.044, 0.0], [0.024, 0.026, 0.024]).segment(P::Spark, [-0.005, -0.040, 0.0], [0.004, -0.046, 0.0], 0.003),
        10 => m.ball(P::Bone, [0.0, -0.034, 0.0], [0.024, 0.022, 0.026]).cube(P::Bone, [0.0, -0.046, -0.003], [0.014, 0.008, 0.016]).cube(P::Dark, [-0.006, -0.035, -0.012], [0.006, 0.006, 0.004]).cube(P::Dark, [0.006, -0.035, -0.012], [0.006, 0.006, 0.004]).cube(P::Dark, [-0.012, -0.035, -0.004], [0.004, 0.006, 0.006]),
        11 => m.shard(P::Red, [0.0, -0.042, 0.0], [0.020, 0.032, 0.014]).ball(P::Red, [0.0, -0.034, 0.006], [0.013, 0.014, 0.013]).ball(P::Red, [0.0, -0.034, -0.006], [0.013, 0.014, 0.013]),
        12 => m.ball(P::Glow, [0.0, -0.038, 0.0], [0.020, 0.020, 0.020]).cylinder(P::Gold, [0.0, -0.038, 0.0], [0.034, 0.003, 0.034]).rotated([18.0, 0.0, 14.0]).cylinder(P::Gold, [0.0, -0.026, 0.0], [0.010, 0.004, 0.010]),
        _ => b(),
    }
}

/// What stands in for a part that cannot be told from the gun it is on.
fn nothing() -> BlockModel {
    b().cube(P::Steel, [0.0; 3], [0.1; 3])
}

/// A part for a gun, off it: what is there on a gun that has it, and not on one that does not.
pub fn part(f: Fit) -> BlockModel {
    let place = usize::from(f.place);
    if place == slot::AMMO {
        let paint = match f.name() { "INCENDIARY" | "DRAGON'S BREATH" | "NAPALM" => P::Coral, "ARMOR PIERCING" | "FLECHETTE" => P::Dark, "EXPLOSIVE" | "THERMOBARIC" => P::Mustard, "OVERCHARGE" => P::Aether, _ => P::Copper };
        let mut m = b().cube(P::Olive, [0.0, -0.02, 0.0], [0.10, 0.10, 0.19]).cube(P::Gunmetal, [0.0, 0.035, 0.0], [0.106, 0.014, 0.196]).cube(paint, [0.0, -0.02, 0.0], [0.103, 0.030, 0.193]);
        for n in 0..4 { let z = -0.066 + n as f32 * 0.044; m = m.cylinder(P::Gold, [0.0, 0.062, z], [0.026, 0.05, 0.026]).cone(paint, [0.0, 0.103, z], [0.026, 0.034, 0.026]) }
        return m;
    }
    // What closes the back of a gun that goes without: a cap, and an eye for a strap.
    if place == slot::STOCK && f.which == 1 { return b().cube(P::Gunmetal, [0.0, 0.0, 0.0], [0.05, 0.10, 0.025]).cylinder(P::Steel, [0.0, 0.0, 0.022], [0.034, 0.03, 0.034]).rotated([90.0, 0.0, 0.0]).cube(P::Dark, [0.0, -0.062, 0.0], [0.012, 0.03, 0.03]) }
    // On the first kind of gun that takes it.
    let on = GunKind::ALL.into_iter().filter(|k| *k != GunKind::Launcher).chain([GunKind::Launcher]).find_map(|kind| {
        let g = GunSeed { seed: 1, maker: Maker::Hollis, kind, rare: Rare::Plain, level: 1, worked: Worked::NOT }.build();
        f.on(&g.def).map(|at| (g, at))
    });
    let Some((g, at)) = on else { return nothing() };
    let (mut with, mut without) = (g.parts, g.parts);
    (with[place], without[place]) = (at, 0);
    let plain = assemble(&g.def, &without);
    let mut m = assemble(&g.def, &with);
    // A foregrip that has to go for it is not a part of it, and nor is anything else that was there before.
    m.parts.retain(|p| !plain.parts.iter().any(|o| (o.pos, o.size, o.rot, o.paint) == (p.pos, p.size, p.rot, p.paint)));
    m.hulls.retain(|h| !plain.hulls.iter().any(|o| o.points == h.points));
    if m.parts.is_empty() && m.hulls.is_empty() { nothing() } else { m }
}
/// One of the pieces of a gun in one's own hands that move by themselves, without its charm: see [`oz_core::handling::pieces`].
pub fn gun_part(g: &Gun, n: usize) -> BlockModel {
    let mut m = oz_core::handling::past_the_cheek(&g.def, &assemble(&g.def, &g.parts));
    m.parts = oz_core::flush::settled(&m);
    let [body, mag, slide, barrels] = oz_core::handling::pieces(&g.def, &m);
    match n { 1 => mag, 2 => slide, 3 => barrels, _ => body }
}

/// A blade, held at the middle of its grip and pointing up.
pub fn blade(kind: BladeKind, rare: Rare) -> BlockModel {
    let tape = if rare >= Rare::Good { rare.paint() } else { P::Canvas };
    let grip = b().cylinder(P::Rubber, [0.0, 0.0, 0.0], [0.035, 0.22, 0.035]).cylinder(tape, [0.0, 0.10, 0.0], [0.042, 0.03, 0.042]);
    match kind {
        BladeKind::Pipe => grip.cylinder(P::Steel, [0.0, 0.42, 0.0], [0.036, 0.75, 0.036]).cylinder(P::Rust, [0.0, 0.76, 0.0], [0.062, 0.1, 0.062]).cylinder(P::Copper, [0.05, 0.76, 0.0], [0.04, 0.09, 0.04]).rotated([0.0, 0.0, 90.0]),
        BladeKind::Machete => grip.cube(P::Steel, [0.0, 0.36, -0.012], [0.012, 0.5, 0.055]).cube(P::Steel, [0.0, 0.56, -0.02], [0.012, 0.16, 0.075]).cube(P::White, [0.0, 0.4, -0.046], [0.006, 0.44, 0.008]).cube(P::Rust, [0.0, 0.3, 0.008], [0.014, 0.12, 0.02]),
        BladeKind::Bat => b().cylinder(P::Canvas, [0.0, 0.0, 0.0], [0.034, 0.26, 0.034]).cylinder(P::Oak, [0.0, 0.28, 0.0], [0.05, 0.34, 0.05]).cylinder(P::Oak, [0.0, 0.58, 0.0], [0.075, 0.32, 0.075]).cylinder(tape, [0.0, 0.5, 0.0], [0.079, 0.04, 0.079]).segment(P::Steel, [-0.07, 0.62, 0.0], [0.07, 0.65, 0.01], 0.009).segment(P::Steel, [0.0, 0.67, -0.07], [0.01, 0.68, 0.07], 0.009),
        BladeKind::FireAxe => b().cylinder(P::Oak, [0.0, 0.28, 0.0], [0.036, 0.86, 0.04]).cube(P::Red, [0.0, 0.66, -0.06], [0.03, 0.13, 0.16]).cube(P::Coral, [0.0, 0.66, -0.02], [0.034, 0.12, 0.12]).cube(P::Steel, [0.0, 0.66, -0.15], [0.014, 0.19, 0.05]).segment(P::Steel, [0.0, 0.66, 0.05], [0.0, 0.62, 0.14], 0.024).cylinder(tape, [0.0, 0.1, 0.0], [0.042, 0.04, 0.046]),
        BladeKind::Sledge => b().cylinder(P::Walnut, [0.0, 0.28, 0.0], [0.04, 0.9, 0.04]).cube(P::Gunmetal, [0.0, 0.72, 0.0], [0.12, 0.13, 0.27]).cube(P::Steel, [0.0, 0.72, -0.145], [0.13, 0.14, 0.02]).cube(P::Steel, [0.0, 0.72, 0.145], [0.13, 0.14, 0.02]).cube(tape, [0.0, 0.72, 0.0], [0.125, 0.135, 0.04]),
        BladeKind::Crowbar => b().cylinder(P::Coral, [0.0, 0.22, 0.0], [0.028, 0.68, 0.028]).segment(P::Coral, [0.0, 0.55, 0.0], [0.0, 0.63, -0.05], 0.028).segment(P::Steel, [0.0, 0.63, -0.05], [0.0, 0.60, -0.13], 0.026).cube(P::Steel, [0.0, -0.13, -0.01], [0.032, 0.06, 0.012]).cylinder(tape, [0.0, 0.1, 0.0], [0.034, 0.05, 0.034]),
        BladeKind::Rebar => b().cylinder(P::Rust, [0.0, 0.5, 0.0], [0.026, 1.9, 0.026]).cone(P::Steel, [0.0, 1.52, 0.0], [0.05, 0.22, 0.05]).cylinder(P::Canvas, [0.0, 0.0, 0.0], [0.04, 0.3, 0.04]).cylinder(tape, [0.0, 1.38, 0.0], [0.05, 0.06, 0.05]).cube(P::Coral, [0.05, 1.3, 0.0], [0.09, 0.14, 0.006]),
        BladeKind::Knife => b().cube(P::Walnut, [0.0, 0.0, 0.0], [0.024, 0.13, 0.034]).cube(tape, [0.0, 0.072, 0.0], [0.03, 0.014, 0.05]).cube(P::Steel, [0.0, 0.19, 0.0], [0.008, 0.22, 0.038]).cube(P::White, [0.0, 0.19, -0.02], [0.004, 0.2, 0.006]),
        BladeKind::Mirror => grip.cube(P::Gold, [0.0, 0.13, 0.0], [0.035, 0.025, 0.13]).cube(P::Screen, [0.0, 0.52, 0.0], [0.010, 0.76, 0.05]).cube(P::White, [0.0, 0.52, -0.027], [0.005, 0.76, 0.007]).cube(P::Aether, [0.0, 0.52, 0.027], [0.004, 0.72, 0.004]),
        BladeKind::Baton => grip.cylinder(P::Dark, [0.0, 0.36, 0.0], [0.045, 0.5, 0.045]).cylinder(P::Blue, [0.0, 0.32, 0.0], [0.049, 0.02, 0.049]).cylinder(P::Blue, [0.0, 0.42, 0.0], [0.049, 0.02, 0.049]).cylinder(P::Blue, [0.0, 0.52, 0.0], [0.049, 0.02, 0.049]).cube(P::Gunmetal, [0.0, 0.14, -0.05], [0.03, 0.03, 0.1]),
    }
}

/// A heap of something, lying there.
pub fn stuff(s: Stuff) -> BlockModel {
    let p = s.facts().paint;
    let bowl = |m: BlockModel| m.cylinder(P::Walnut, [0.0, 0.04, 0.0], [0.24, 0.08, 0.24]).cylinder(P::Oak, [0.0, 0.085, 0.0], [0.28, 0.03, 0.28]);
    let crate_of = |m: BlockModel, wide: f32| m.cube(P::Olive, [0.0, 0.07, 0.0], [wide, 0.13, 0.14]).cube(p, [0.0, 0.07, -0.072], [wide * 0.5, 0.06, 0.01]).cube(P::Iron, [-wide * 0.42, 0.07, 0.0], [0.015, 0.135, 0.145]).cube(P::Iron, [wide * 0.42, 0.07, 0.0], [0.015, 0.135, 0.145]);
    match s {
        // What things are made of.
        Stuff::Scrap => b().cube(P::Rust, [0.0, 0.03, 0.0], [0.22, 0.03, 0.17]).rotated([0.0, 20.0, 6.0]).cube(P::Steel, [0.03, 0.07, 0.01], [0.16, 0.02, 0.12]).rotated([10.0, -25.0, -9.0]).cylinder(P::Metal, [-0.07, 0.09, 0.03], [0.09, 0.03, 0.09]).cylinder(P::Dark, [-0.07, 0.107, 0.03], [0.04, 0.01, 0.04]).cylinder(P::Copper, [0.07, 0.11, -0.03], [0.03, 0.10, 0.03]).rotated([0.0, 0.0, 62.0]),
        Stuff::Wood => b().cube(P::Planks, [0.0, 0.03, 0.0], [0.08, 0.05, 0.5]).cube(P::Wood, [0.09, 0.03, 0.02], [0.08, 0.05, 0.46]).cube(P::Planks, [0.05, 0.08, 0.0], [0.08, 0.05, 0.48]).rotated([0.0, 14.0, 0.0]),
        Stuff::Cloth => b().cube(P::Linen, [0.0, 0.025, 0.0], [0.24, 0.05, 0.18]).cube(P::Coral, [0.0, 0.07, 0.0], [0.22, 0.04, 0.17]).cube(P::Navy, [0.005, 0.11, 0.0], [0.21, 0.04, 0.16]).cube(P::Cream, [0.0, 0.07, 0.0], [0.03, 0.14, 0.19]),
        Stuff::Wire => b().cylinder(P::Copper, [0.0, 0.11, 0.0], [0.17, 0.11, 0.17]).rotated([90.0, 0.0, 0.0]).cylinder(P::Oak, [0.0, 0.11, -0.065], [0.23, 0.02, 0.23]).rotated([90.0, 0.0, 0.0]).cylinder(P::Oak, [0.0, 0.11, 0.065], [0.23, 0.02, 0.23]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.0, 0.11, -0.078], [0.06, 0.01, 0.06]).rotated([90.0, 0.0, 0.0]).segment(P::Copper, [0.08, 0.14, 0.0], [0.17, 0.04, 0.02], 0.014),
        Stuff::Chems => b().cylinder(P::Teal, [0.0, 0.09, 0.0], [0.14, 0.18, 0.14]).cylinder(P::Cream, [0.0, 0.09, 0.0], [0.145, 0.08, 0.145]).cylinder(P::Teal, [0.0, 0.20, 0.0], [0.06, 0.05, 0.06]).cylinder(P::Mustard, [0.0, 0.235, 0.0], [0.07, 0.03, 0.07]).cube(P::Mustard, [0.0, 0.09, -0.073], [0.05, 0.05, 0.01]).rotated([0.0, 0.0, 45.0]),
        Stuff::Parts => (0..6).fold(b().cylinder(P::Steel, [0.0, 0.03, 0.0], [0.17, 0.05, 0.17]), |m, i| m.cube(P::Steel, [0.0, 0.03, 0.0], [0.045, 0.045, 0.24]).rotated([0.0, i as f32 * 30.0, 0.0])).cylinder(P::Dark, [0.0, 0.055, 0.0], [0.06, 0.02, 0.06]).cylinder(P::Coral, [0.05, 0.10, 0.03], [0.05, 0.10, 0.05]).cylinder(P::Cream, [0.05, 0.16, 0.03], [0.03, 0.04, 0.03]),
        Stuff::Battery => b().cube(P::Dark, [0.0, 0.07, 0.0], [0.24, 0.14, 0.14]).cube(P::Mustard, [0.0, 0.135, 0.0], [0.245, 0.03, 0.145]).cylinder(P::Coral, [-0.07, 0.165, 0.0], [0.035, 0.04, 0.035]).cylinder(P::Steel, [0.07, 0.165, 0.0], [0.035, 0.04, 0.035]).cube(P::Spark, [0.0, 0.07, -0.072], [0.03, 0.07, 0.006]).rotated([0.0, 0.0, 20.0]),
        Stuff::Fuel => b().cube(P::Coral, [0.0, 0.12, 0.0], [0.2, 0.24, 0.1]).segment(P::Rust, [-0.08, 0.04, -0.052], [0.08, 0.20, -0.052], 0.015).segment(P::Rust, [0.08, 0.04, -0.052], [-0.08, 0.20, -0.052], 0.015).cube(P::Coral, [-0.03, 0.285, 0.0], [0.11, 0.02, 0.03]).cube(P::Coral, [-0.07, 0.26, 0.0], [0.02, 0.04, 0.03]).cylinder(P::Dark, [0.07, 0.265, 0.0], [0.05, 0.06, 0.05]).rotated([0.0, 0.0, -28.0]),
        // Rounds.
        Stuff::Light => (0..5).fold(crate_of(b(), 0.2), |m, i| m.cylinder(P::Gold, [i as f32 * 0.034 - 0.068, 0.155, 0.0], [0.022, 0.05, 0.022]).cone(P::Copper, [i as f32 * 0.034 - 0.068, 0.195, 0.0], [0.022, 0.03, 0.022])),
        Stuff::Heavy => (0..4).fold(crate_of(b(), 0.24), |m, i| m.cylinder(P::Gold, [i as f32 * 0.05 - 0.075, 0.18, 0.0], [0.032, 0.10, 0.032]).cone(P::Steel, [i as f32 * 0.05 - 0.075, 0.26, 0.0], [0.032, 0.07, 0.032])),
        Stuff::Shell => (0..3).fold(crate_of(b(), 0.2), |m, i| m.cylinder(P::Coral, [i as f32 * 0.058 - 0.058, 0.18, 0.0], [0.046, 0.09, 0.046]).cylinder(P::Gold, [i as f32 * 0.058 - 0.058, 0.13, 0.0], [0.05, 0.03, 0.05])),
        Stuff::Cell => b().cube(P::Gunmetal, [0.0, 0.02, 0.0], [0.2, 0.04, 0.12]).cylinder(P::Blue, [-0.05, 0.10, 0.0], [0.06, 0.13, 0.06]).cylinder(P::Blue, [0.05, 0.10, 0.0], [0.06, 0.13, 0.06]).cylinder(P::Steel, [-0.05, 0.175, 0.0], [0.07, 0.03, 0.07]).cylinder(P::Steel, [0.05, 0.175, 0.0], [0.07, 0.03, 0.07]),
        Stuff::Rocket => b().cylinder(P::Olive, [0.0, 0.17, 0.0], [0.08, 0.2, 0.08]).cone(P::Coral, [0.0, 0.33, 0.0], [0.08, 0.12, 0.08]).cylinder(P::Mustard, [0.0, 0.24, 0.0], [0.083, 0.02, 0.083]).cube(P::Iron, [0.0, 0.06, 0.0], [0.18, 0.09, 0.012]).cube(P::Iron, [0.0, 0.06, 0.0], [0.012, 0.09, 0.18]),
        // To eat and to cook.
        Stuff::Tin => b().cylinder(P::Steel, [0.0, 0.08, 0.0], [0.13, 0.16, 0.13]).cylinder(P::Coral, [0.0, 0.08, 0.0], [0.134, 0.10, 0.134]).cube(P::Cream, [0.0, 0.08, -0.066], [0.07, 0.05, 0.01]).cylinder(P::Metal, [0.0, 0.163, 0.0], [0.10, 0.008, 0.10]),
        Stuff::Shroom => b().cylinder(P::Bone, [0.0, 0.06, 0.0], [0.05, 0.12, 0.05]).cone(P::Cream, [0.0, 0.15, 0.0], [0.19, 0.09, 0.19]).cylinder(P::Bone, [0.1, 0.04, 0.03], [0.03, 0.08, 0.03]).cone(P::Linen, [0.1, 0.10, 0.03], [0.11, 0.06, 0.11]).cylinder(P::Bone, [-0.08, 0.03, -0.03], [0.03, 0.06, 0.03]).cone(P::Linen, [-0.08, 0.08, -0.03], [0.09, 0.05, 0.09]),
        Stuff::Grain => (0..5).fold(b(), |m, i| { let x = i as f32 * 0.05 - 0.1; m.segment(P::Sand, [x * 0.3, 0.0, 0.0], [x, 0.2, 0.0], 0.014).cone(P::Mustard, [x * 1.15, 0.25, 0.0], [0.045, 0.12, 0.045]) }).cube(P::Coral, [0.0, 0.08, 0.0], [0.10, 0.03, 0.05]),
        Stuff::Syrup => b().cylinder(P::Copper, [0.0, 0.08, 0.0], [0.11, 0.16, 0.11]).cylinder(P::Copper, [0.0, 0.19, 0.0], [0.045, 0.08, 0.045]).cylinder(P::Cream, [0.0, 0.24, 0.0], [0.055, 0.03, 0.055]).cube(P::Cream, [0.0, 0.08, -0.056], [0.07, 0.07, 0.01]).cube(P::Leaf, [0.0, 0.08, -0.063], [0.03, 0.03, 0.006]).rotated([0.0, 0.0, 45.0]),
        Stuff::Stew => bowl(b()).cylinder(P::Rust, [0.0, 0.10, 0.0], [0.25, 0.015, 0.25]).cube(P::Coral, [-0.05, 0.115, 0.02], [0.05, 0.03, 0.05]).rotated([0.0, 30.0, 0.0]).cube(P::LeafLight, [0.05, 0.113, -0.03], [0.04, 0.02, 0.04]).cube(P::Mustard, [0.03, 0.115, 0.06], [0.05, 0.03, 0.03]).segment(P::Steel, [0.08, 0.11, 0.03], [0.19, 0.22, 0.05], 0.015),
        Stuff::Bread => (0..3).fold(b().cube(P::Copper, [0.0, 0.06, 0.0], [0.12, 0.10, 0.28]).cube(P::Sand, [0.0, 0.02, 0.0], [0.125, 0.03, 0.285]).cylinder(P::Copper, [0.0, 0.10, 0.0], [0.12, 0.28, 0.07]).rotated([90.0, 0.0, 0.0]), |m, i| m.cube(P::Cream, [0.0, 0.137, i as f32 * 0.08 - 0.08], [0.09, 0.01, 0.015]).rotated([0.0, 25.0, 0.0])),
        Stuff::Cocoa => b().cylinder(P::Teal, [0.0, 0.07, 0.0], [0.13, 0.14, 0.13]).cylinder(P::Walnut, [0.0, 0.138, 0.0], [0.11, 0.01, 0.11]).cube(P::Teal, [0.09, 0.09, 0.0], [0.06, 0.02, 0.02]).cube(P::Teal, [0.09, 0.05, 0.0], [0.06, 0.02, 0.02]).cube(P::Teal, [0.115, 0.07, 0.0], [0.02, 0.06, 0.02]).cube(P::White, [-0.02, 0.146, 0.01], [0.03, 0.012, 0.03]),
        Stuff::Skewer => [P::Rust, P::LeafLight, P::Coral, P::Mustard, P::Rust].into_iter().enumerate().fold(b().segment(P::Wood, [0.0, 0.05, -0.22], [0.0, 0.05, 0.22], 0.012), |m, (i, c)| m.cube(c, [0.0, 0.05, i as f32 * 0.06 - 0.16], [0.06, 0.055, 0.045]).rotated([0.0, 0.0, i as f32 * 21.0])),
        // To mend with, and to throw.
        Stuff::Patch => b().cube(P::Cream, [0.0, 0.07, 0.0], [0.24, 0.14, 0.1]).cube(P::Coral, [0.0, 0.07, -0.052], [0.09, 0.03, 0.01]).cube(P::Coral, [0.0, 0.07, -0.052], [0.03, 0.09, 0.01]).cube(P::Iron, [0.0, 0.155, 0.0], [0.09, 0.03, 0.02]).cube(P::Iron, [0.0, 0.09, 0.0], [0.245, 0.01, 0.105]),
        Stuff::Surge => b().cylinder(P::Violet, [0.0, 0.06, 0.0], [0.05, 0.16, 0.05]).rotated([0.0, 0.0, 90.0]).cylinder(P::Steel, [0.09, 0.06, 0.0], [0.06, 0.03, 0.06]).rotated([0.0, 0.0, 90.0]).cylinder(P::Steel, [-0.09, 0.06, 0.0], [0.06, 0.04, 0.06]).rotated([0.0, 0.0, 90.0]).cube(P::Steel, [-0.15, 0.06, 0.0], [0.08, 0.01, 0.01]).cube(P::Steel, [0.13, 0.06, 0.0], [0.05, 0.02, 0.02]).cube(P::Steel, [0.155, 0.06, 0.0], [0.012, 0.07, 0.05]),
        Stuff::Flare => b().cylinder(P::Coral, [0.0, 0.04, 0.0], [0.045, 0.26, 0.045]).rotated([90.0, 0.0, 0.0]).cylinder(P::Red, [0.0, 0.04, -0.15], [0.04, 0.05, 0.04]).rotated([90.0, 0.0, 0.0]).cylinder(P::Cream, [0.0, 0.04, 0.04], [0.05, 0.05, 0.05]).rotated([90.0, 0.0, 0.0]),
        Stuff::Firebomb => b().cylinder(P::Copper, [0.0, 0.08, 0.0], [0.10, 0.16, 0.10]).cylinder(P::Copper, [0.0, 0.20, 0.0], [0.04, 0.09, 0.04]).cylinder(P::Linen, [0.0, 0.255, 0.0], [0.05, 0.04, 0.05]).cone(P::Glow, [0.01, 0.31, 0.0], [0.05, 0.09, 0.05]).segment(P::Linen, [0.02, 0.25, 0.0], [0.07, 0.18, 0.0], 0.022),
        Stuff::Pipebomb => b().cylinder(P::Iron, [0.0, 0.05, 0.0], [0.07, 0.2, 0.07]).rotated([0.0, 0.0, 90.0]).cylinder(P::Dark, [-0.1, 0.05, 0.0], [0.09, 0.05, 0.09]).rotated([0.0, 0.0, 90.0]).cylinder(P::Dark, [0.1, 0.05, 0.0], [0.09, 0.05, 0.09]).rotated([0.0, 0.0, 90.0]).cube(P::Cream, [0.0, 0.05, 0.0], [0.04, 0.075, 0.075]).segment(P::Linen, [0.0, 0.08, 0.0], [0.04, 0.16, 0.02], 0.012).cube(P::Spark, [0.045, 0.165, 0.02], [0.02, 0.02, 0.02]),
        Stuff::MusicBox => b().cube(P::Walnut, [0.0, 0.05, 0.0], [0.2, 0.10, 0.14]).cube(P::Rose, [0.0, 0.103, 0.0], [0.17, 0.01, 0.11]).cube(P::Walnut, [0.0, 0.16, 0.075], [0.2, 0.12, 0.02]).cylinder(P::Gold, [0.02, 0.115, 0.0], [0.05, 0.12, 0.05]).rotated([0.0, 0.0, 90.0]).cube(P::Gold, [0.13, 0.05, 0.0], [0.06, 0.015, 0.015]).cube(P::Gold, [0.155, 0.075, 0.0], [0.015, 0.06, 0.015]),
        Stuff::Ember => b().shard(P::Spark, [0.0, 0.16, 0.0], [0.26, 0.34, 0.26]).shard(P::Glow, [0.05, 0.13, -0.05], [0.16, 0.2, 0.16]).shard(P::Burnt, [-0.09, 0.07, 0.05], [0.16, 0.14, 0.18]).shard(P::Burnt, [0.09, 0.06, 0.06], [0.13, 0.12, 0.13]),
        Stuff::Ticket => b().cube(P::Teal, [0.0, 0.02, 0.0], [0.34, 0.012, 0.17]).rotated([0.0, 14.0, 0.0]).cube(P::Cream, [0.0, 0.032, 0.0], [0.22, 0.008, 0.11]).rotated([0.0, 14.0, 0.0]).cube(P::Gold, [0.03, 0.05, 0.03], [0.34, 0.012, 0.17]).rotated([0.0, -22.0, 0.0]).cube(P::Dark, [0.03, 0.06, 0.03], [0.1, 0.006, 0.06]).rotated([0.0, -22.0, 0.0]),
        Stuff::Thermos => b().cylinder(P::Mustard, [0.0, 0.16, 0.0], [0.17, 0.28, 0.17]).cylinder(P::Steel, [0.0, 0.33, 0.0], [0.15, 0.08, 0.15]).cylinder(P::Coral, [0.0, 0.41, 0.0], [0.19, 0.1, 0.19]).cylinder(P::Coral, [0.0, 0.02, 0.0], [0.19, 0.05, 0.19]).cube(P::Steel, [0.13, 0.2, 0.0], [0.03, 0.18, 0.04]),
        Stuff::Fuse => b().cylinder(P::Aether, [0.0, 0.07, 0.0], [0.07, 0.2, 0.07]).rotated([0.0, 0.0, 90.0]).cylinder(P::Copper, [0.12, 0.07, 0.0], [0.1, 0.07, 0.1]).rotated([0.0, 0.0, 90.0]).cylinder(P::Copper, [-0.12, 0.07, 0.0], [0.1, 0.07, 0.1]).rotated([0.0, 0.0, 90.0]).segment(P::Spark, [-0.09, 0.07, 0.0], [0.09, 0.07, 0.0], 0.025),
        Stuff::Token => b().cylinder(P::Gold, [0.0, 0.02, 0.0], [0.13, 0.02, 0.13]).cylinder(P::Gold, [0.05, 0.045, 0.02], [0.12, 0.02, 0.12]).cylinder(P::Gold, [-0.02, 0.07, -0.02], [0.12, 0.02, 0.12]),
    }
}

/// Something that was put up; it stands on the ground, facing away from +Z.
pub fn works(w: Works, on: bool) -> BlockModel {
    let planks = |m: BlockModel, y0: f32, y1: f32| {
        let mut m = m;
        let many = ((y1 - y0) / 0.24).round().max(1.0) as i32;
        for i in 0..many { let y = y0 + (i as f32 + 0.5) * (y1 - y0) / many as f32; m = m.cube([P::Wood, P::Planks, P::Oak][i as usize % 3], [if i % 2 == 0 { 0.01 } else { -0.01 }, y, if i % 3 == 1 { 0.012 } else { 0.0 }], [1.99, 0.22, 0.07]) }
        m
    };
    let posts = || b().cube(P::Oak, [-0.94, 1.4, 0.0], [0.12, 2.8, 0.14]).cube(P::Oak, [0.94, 1.4, 0.0], [0.12, 2.8, 0.14]);
    match w {
        Works::Wall => planks(posts(), 0.0, 2.8).segment(P::Oak, [-0.9, 0.2, 0.07], [0.9, 2.6, 0.07], 0.09),
        Works::Doorway => {
            let m = posts().cube(P::Oak, [0.0, 2.7, 0.0], [2.0, 0.2, 0.14]).cube(P::Planks, [0.0, 2.4, 0.0], [1.8, 0.44, 0.07]).cube(P::Planks, [-0.7, 1.1, 0.0], [0.4, 2.2, 0.07]).cube(P::Planks, [0.7, 1.1, 0.0], [0.4, 2.2, 0.07]);
            if on { m.cube(P::Walnut, [-0.49, 1.08, 0.5], [0.06, 2.1, 0.96]).shard(P::Gold, [-0.42, 1.05, 0.88], [0.06, 0.06, 0.06]) } else { m.cube(P::Walnut, [0.0, 1.08, 0.0], [0.98, 2.1, 0.06]).cube(P::Oak, [0.0, 1.5, 0.04], [0.7, 0.08, 0.02]).shard(P::Gold, [0.38, 1.05, 0.05], [0.06, 0.06, 0.06]) }
        }
        Works::Window => planks(planks(posts(), 0.0, 1.0), 2.1, 2.8).cube(P::Oak, [0.0, 1.02, 0.02], [1.9, 0.07, 0.2]),
        Works::Floor => { let mut m = b(); for i in 0..8 { m = m.cube([P::Planks, P::Wood][i % 2], [i as f32 * 0.25 - 0.875, -0.05, 0.0], [0.24, 0.09, 1.99]) } m.cube(P::Oak, [0.0, -0.12, -0.8], [1.98, 0.08, 0.1]).cube(P::Oak, [0.0, -0.12, 0.8], [1.98, 0.08, 0.1]) }
        Works::Steps => { let mut m = b(); for i in 0..8 { let (y, z) = ((i + 1) as f32 * 0.35, -0.87 + i as f32 * 0.25); m = m.cube([P::Planks, P::Wood][i % 2], [0.0, y - 0.04, z], [1.96, 0.07, 0.28]) } m.segment(P::Oak, [-0.92, 0.1, -1.0], [-0.92, 2.7, 0.95], 0.1).segment(P::Oak, [0.92, 0.1, -1.0], [0.92, 2.7, 0.95], 0.1) }
        Works::Roof => { let mut m = b(); for i in 0..10 { m = m.cube([P::Metal, P::Rust, P::Metal, P::Steel][i % 4], [i as f32 * 0.2 - 0.9, -0.05 + if i % 2 == 0 { 0.03 } else { 0.0 }, 0.0], [0.21, 0.02, 2.0]) } m.cube(P::Oak, [0.0, -0.1, 0.0], [1.98, 0.06, 0.08]) }
        Works::Fence => { let mut m = b().segment(P::Wood, [-1.0, 0.35, 0.03], [1.0, 0.38, 0.03], 0.07).segment(P::Wood, [-1.0, 0.8, 0.03], [1.0, 0.77, 0.03], 0.07); for i in 0..7 { m = m.cube([P::Wood, P::Planks][i % 2], [i as f32 * 0.29 - 0.87, 0.54 + 0.03 * (i % 3) as f32, 0.0], [0.14, 1.06, 0.03]).cone(P::Wood, [i as f32 * 0.29 - 0.87, 1.13 + 0.03 * (i % 3) as f32, 0.0], [0.13, 0.12, 0.04]) } m }
        Works::Fire => {
            let mut m = b().cylinder(P::Burnt, [0.0, 0.02, 0.0], [0.8, 0.04, 0.8]);
            for i in 0..8 { let a = i as f32 * 0.785; m = m.shard([P::Rock, P::Slate][i % 2], [a.sin() * 0.42, 0.06, a.cos() * 0.42], [0.2, 0.2, 0.2]) }
            for i in 0..5 { let a = i as f32 * 1.2566; m = m.segment(P::Burnt, [a.sin() * 0.3, 0.04, a.cos() * 0.3], [-a.sin() * 0.05, 0.34, -a.cos() * 0.05], 0.07) }
            if on { m.shard(P::Spark, [0.0, 0.1, 0.0], [0.3, 0.14, 0.3]) } else { m }
        }
        Works::Bench => b().cube(P::Oak, [0.0, 0.94, 0.0], [1.8, 0.09, 0.8]).cube(P::Wood, [-0.8, 0.45, 0.0], [0.1, 0.9, 0.7]).cube(P::Wood, [0.8, 0.45, 0.0], [0.1, 0.9, 0.7]).cube(P::Planks, [0.0, 0.3, 0.0], [1.6, 0.05, 0.6]).cube(P::Iron, [0.6, 1.06, -0.2], [0.18, 0.16, 0.24]).cube(P::Coral, [-0.5, 1.03, 0.1], [0.36, 0.1, 0.2]).segment(P::Steel, [-0.1, 1.0, -0.1], [0.15, 1.0, 0.15], 0.03).cube(P::Planks, [0.0, 1.5, 0.38], [1.7, 0.9, 0.04]).segment(P::Steel, [-0.5, 1.3, 0.34], [-0.5, 1.75, 0.34], 0.04).segment(P::Coral, [-0.2, 1.3, 0.34], [-0.2, 1.7, 0.34], 0.04).cube(P::Steel, [0.2, 1.55, 0.34], [0.3, 0.12, 0.02]).cylinder(P::Glow, [0.55, 1.78, 0.2], [0.14, 0.05, 0.14]),
        Works::Cot => b().cube(P::Wood, [0.0, 0.3, 0.0], [0.86, 0.06, 1.9]).cube(P::Canvas, [0.0, 0.38, 0.05], [0.8, 0.12, 1.75]).cube(P::Linen, [0.0, 0.47, -0.7], [0.6, 0.12, 0.34]).cube(P::Rose, [0.0, 0.45, 0.4], [0.84, 0.06, 1.0]).cube(P::Mustard, [0.0, 0.455, 0.1], [0.845, 0.06, 0.12]).segment(P::Wood, [-0.4, 0.0, -0.85], [0.4, 0.3, -0.85], 0.05).segment(P::Wood, [0.4, 0.0, -0.85], [-0.4, 0.3, -0.85], 0.05).segment(P::Wood, [-0.4, 0.0, 0.85], [0.4, 0.3, 0.85], 0.05).segment(P::Wood, [0.4, 0.0, 0.85], [-0.4, 0.3, 0.85], 0.05),
        Works::Chest => b().cube(P::Walnut, [0.0, 0.25, 0.0], [0.96, 0.46, 0.64]).cube(P::Walnut, [0.0, 0.56, 0.0], [1.0, 0.16, 0.68]).cube(P::Iron, [-0.34, 0.34, 0.0], [0.07, 0.64, 0.7]).cube(P::Iron, [0.34, 0.34, 0.0], [0.07, 0.64, 0.7]).cube(P::Gold, [0.0, 0.46, -0.345], [0.13, 0.15, 0.03]).cube(P::Cream, [0.1, 0.25, -0.325], [0.3, 0.14, 0.01]),
        Works::Lamp => { let m = b().cylinder(P::Iron, [0.0, 0.03, 0.0], [0.28, 0.05, 0.28]).cylinder(P::Iron, [0.0, 0.7, 0.0], [0.04, 1.35, 0.04]).cylinder(P::Dark, [0.0, 1.58, 0.0], [0.26, 0.05, 0.26]); if on { m.cylinder(P::Glow, [0.0, 1.45, 0.0], [0.17, 0.22, 0.17]) } else { m.cylinder(P::Cream, [0.0, 1.45, 0.0], [0.17, 0.22, 0.17]) } }
        Works::Generator => { let m = b().cube(P::Mustard, [0.0, 0.46, 0.0], [1.0, 0.6, 0.62]).cube(P::Dark, [0.0, 0.1, 0.0], [1.1, 0.1, 0.7]).cylinder(P::Iron, [0.4, 0.9, 0.0], [0.12, 0.3, 0.12]).cube(P::Dark, [-0.15, 0.5, -0.32], [0.5, 0.34, 0.03]).cylinder(P::Gunmetal, [0.0, 0.8, 0.0], [0.5, 0.16, 0.34]); m.cube(if on { P::Green } else { P::Coral }, [0.34, 0.6, -0.32], [0.08, 0.08, 0.03]) }
        Works::Dummy => bodies::of(crate::data::foes::Kind::Dummy, 0).still(&bodies::Stance::default()),
        Works::Guitar => b().segment(P::Wood, [-0.2, 0.0, 0.15], [0.0, 0.5, 0.0], 0.04).segment(P::Wood, [0.2, 0.0, 0.15], [0.0, 0.5, 0.0], 0.04).segment(P::Wood, [0.0, 0.0, -0.2], [0.0, 0.5, 0.0], 0.04).cylinder(P::Oak, [0.0, 0.42, -0.06], [0.36, 0.09, 0.36]).rotated([90.0, 0.0, 0.0]).cylinder(P::Oak, [0.0, 0.66, -0.06], [0.28, 0.09, 0.28]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.0, 0.55, -0.108], [0.1, 0.01, 0.1]).rotated([90.0, 0.0, 0.0]).cube(P::Walnut, [0.0, 1.0, -0.06], [0.05, 0.56, 0.03]).cube(P::Walnut, [0.0, 1.32, -0.05], [0.09, 0.14, 0.03]).cube(P::Steel, [0.0, 0.8, -0.11], [0.02, 0.8, 0.004]),
        Works::Spikes => { let mut m = b().cube(P::Wood, [0.0, 0.05, -0.5], [1.8, 0.1, 0.14]).cube(P::Wood, [0.0, 0.05, 0.5], [1.8, 0.1, 0.14]); for i in 0..14 { let (x, z) = ((i % 7) as f32 * 0.27 - 0.81, if i < 7 { -0.45 } else { 0.45 }); m = m.segment(P::Rust, [x, 0.05, z], [x + 0.05, 0.42, z - 0.22], 0.035) } m }
        Works::Turret => b().segment(P::Iron, [-0.3, 0.0, 0.25], [0.0, 0.7, 0.0], 0.06).segment(P::Iron, [0.3, 0.0, 0.25], [0.0, 0.7, 0.0], 0.06).segment(P::Iron, [0.0, 0.0, -0.35], [0.0, 0.7, 0.0], 0.06).cube(P::Gunmetal, [0.0, 0.88, 0.05], [0.34, 0.3, 0.44]).cylinder(P::Steel, [-0.07, 0.9, -0.4], [0.05, 0.5, 0.05]).rotated([90.0, 0.0, 0.0]).cylinder(P::Steel, [0.07, 0.9, -0.4], [0.05, 0.5, 0.05]).rotated([90.0, 0.0, 0.0]).cube(P::Mustard, [0.22, 0.84, 0.08], [0.12, 0.2, 0.26]).shard(P::Green, [0.0, 1.07, 0.0], [0.08, 0.08, 0.08]),
        Works::Radio => b().cube(P::Walnut, [0.0, 0.3, 0.0], [0.66, 0.42, 0.34]).cube(P::Canvas, [-0.12, 0.3, -0.175], [0.34, 0.3, 0.01]).cube(P::Glow, [0.2, 0.4, -0.175], [0.2, 0.06, 0.01]).cylinder(P::Gold, [0.14, 0.25, -0.18], [0.07, 0.03, 0.07]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [0.25, 0.25, -0.18], [0.07, 0.03, 0.07]).rotated([90.0, 0.0, 0.0]).segment(P::Steel, [0.28, 0.5, 0.1], [0.5, 1.3, 0.12], 0.012).cube(P::Wood, [0.0, 0.05, 0.0], [0.7, 0.09, 0.4]),
        Works::Rug => b().cube(P::Rose, [0.0, 0.012, 0.0], [2.0, 0.02, 1.4]).cube(P::Ochre, [0.0, 0.016, 0.0], [1.7, 0.02, 1.1]).cube(P::Carpet, [0.0, 0.02, 0.0], [1.4, 0.02, 0.8]).cube(P::Ochre, [0.0, 0.024, 0.0], [0.4, 0.02, 0.4]).rotated([0.0, 45.0, 0.0]),
        // A counter under a striped cloth, with things laid out and a tin for the money.
        Works::Stall => {
            let mut m = b().cube(P::Planks, [0.0, 0.45, 0.0], [1.9, 0.9, 0.7]).cube(P::Oak, [0.0, 0.94, 0.0], [2.0, 0.07, 0.86]);
            for x in [-0.94, 0.94] { m = m.cube(P::Wood, [x, 1.05, 0.38], [0.07, 2.1, 0.07]).cube(P::Wood, [x, 1.0, -0.38], [0.07, 1.94, 0.07]) }
            for i in 0..8 { let x = i as f32 * 0.26 - 0.91; m = m.cube(if i % 2 == 0 { P::Coral } else { P::Cream }, [x, 2.08, 0.0], [0.26, 0.05, 1.06]).cube(if i % 2 == 0 { P::Coral } else { P::Cream }, [x, 1.96, -0.54], [0.26, 0.2, 0.04]) }
            m.cube(P::Walnut, [-0.55, 1.06, 0.0], [0.4, 0.18, 0.4]).cube(P::Ochre, [-0.55, 1.17, 0.0], [0.3, 0.05, 0.3]).cylinder(P::Steel, [0.1, 1.05, 0.1], [0.13, 0.16, 0.13]).cylinder(P::Rust, [0.3, 1.04, -0.1], [0.13, 0.14, 0.13]).cylinder(P::Gold, [0.66, 1.07, 0.0], [0.2, 0.2, 0.2])
        }
        // A pole with a horn to each side.
        Works::Speaker => {
            let mut m = b().cylinder(P::Iron, [0.0, 0.05, 0.0], [0.4, 0.1, 0.4]).cylinder(P::Gunmetal, [0.0, 1.2, 0.0], [0.09, 2.3, 0.09]).cube(P::Mustard, [0.0, 0.95, -0.09], [0.24, 0.34, 0.12]).cube(P::Coral, [0.0, 1.0, -0.17], [0.08, 0.08, 0.05]);
            for (x, s) in [(-0.1, -1.0), (0.1, 1.0)] { m = m.segment(P::Steel, [x, 2.2, 0.0], [x + 0.16 * s, 2.24, -0.03], 0.12).segment(P::Steel, [x + 0.16 * s, 2.24, -0.03], [x + 0.28 * s, 2.27, -0.05], 0.22).segment(P::Dark, [x + 0.28 * s, 2.27, -0.05], [x + 0.31 * s, 2.28, -0.055], 0.3) }
            m
        }
        Works::Planter => { let mut m = b().cube(P::Planks, [0.0, 0.2, 0.0], [1.4, 0.4, 0.8]).cube(P::Mud, [0.0, 0.41, 0.0], [1.3, 0.04, 0.7]); for i in 0..7 { let (x, z) = (i as f32 * 0.18 - 0.54, (i as f32 * 2.3).sin() * 0.22); let t = 0.1 + 0.05 * (i % 3) as f32; m = m.cylinder(P::Bone, [x, 0.43 + t / 2.0, z], [0.035, t, 0.035]).cone(P::Ivory, [x, 0.46 + t, z], [0.14, 0.08, 0.14]) } m }
    }
}

/// A door or a pane, about its middle: `half` is half of it, thin one way.
pub fn gate(half: Vec3, door: bool, paint: P) -> BlockModel {
    let s = half * 2.0;
    if !door { return sash(half, 1.0) }
    let along = s.x > s.z;
    let (w, t) = if along { (s.x, s.z) } else { (s.z, s.x) };
    let t = t.min(0.07);
    let size = |a: f32, y: f32, d: f32| if along { [a, y, d] } else { [d, y, a] };
    let at = |a: f32, y: f32, d: f32| if along { [a, y, d] } else { [d, y, a] };
    b().cube(paint, [0.0; 3], size(w, s.y, t)).cube(P::Walnut, at(0.0, s.y * 0.22, 0.0), size(w * 0.68, s.y * 0.34, t * 1.25)).cube(P::Walnut, at(0.0, -s.y * 0.22, 0.0), size(w * 0.68, s.y * 0.34, t * 1.25)).cube(P::Gold, at(w * 0.4, -0.04, 0.0), size(0.05, 0.05, t * 2.6))
}
/// One half of a window that slides, in its rails: the upper one, which stays (`side` 1), or the lower one (`side` -1), which
/// is pushed up behind it. So an open window is a hole, and a shut one is not.
pub fn sash(half: Vec3, side: f32) -> BlockModel {
    let along = half.x > half.z;
    let (w, h) = (half.x.max(half.z) * 2.0, half.y);
    let of = |v: [f32; 3]| if along { v } else { [v[2], v[1], v[0]] };
    let (y, d) = (side * h / 2.0, side * SASH_APART);
    let mut m = b().cube(P::Screen, of([0.0, y, d]), of([w - SASH_RAIL, h - SASH_RAIL, 0.014]));
    for e in [-1.0, 1.0] {
        m = m.cube(P::Cream, of([0.0, y + e * (h - SASH_RAIL) / 2.0, d]), of([w, SASH_RAIL, 0.034]));
        m = m.cube(P::Cream, of([e * (w - SASH_RAIL) / 2.0, y, d]), of([SASH_RAIL, h - SASH_RAIL * 1.5, 0.03]));
    }
    m = m.cube(P::Cream, of([0.0, y, d]), of([0.035, h - SASH_RAIL * 1.5, 0.026]));
    // What one takes hold of, inside and outside.
    if side < 0.0 { m = m.cube(P::Copper, of([0.0, y - (h - SASH_RAIL) / 2.0, d]), of([0.16, 0.025, 0.07])) }
    m
}
/// How wide the wood round a pane is, and how far from the middle of the wall each half slides (m).
const SASH_RAIL: f32 = 0.07;
const SASH_APART: f32 = 0.022;
/// How much of its height the lower half goes up.
pub const SASH_LIFTS: f32 = 0.9;
/// The boards over an opening: this many.
pub fn boards(half: Vec3, many: u8) -> BlockModel {
    let s = half * 2.0;
    let along = s.x > s.z;
    let w = s.x.max(s.z) + 0.34;
    let mut m = b();
    for i in 0..many {
        let y = s.y * (f32::from(i) * 0.31 - 0.31);
        let tilt = [7.0, -5.0, 9.0][usize::from(i) % 3];
        for d in [-0.11, 0.11] {
            let paint = [P::Planks, P::Wood, P::Oak][usize::from(i) % 3];
            m = if along { m.cube(paint, [0.0, y, d], [w, 0.24, 0.035]).rotated([0.0, 0.0, tilt]) } else { m.cube(paint, [d, y, 0.0], [0.035, 0.24, w]).rotated([tilt, 0.0, 0.0]) };
            for e in [-0.42, 0.42] { m = if along { m.cube(P::Steel, [w * e, y + tilt.to_radians() * w * e, d * 1.2], [0.025, 0.025, 0.03]) } else { m.cube(P::Steel, [d * 1.2, y - tilt.to_radians() * w * e, w * e], [0.03, 0.025, 0.025]) } }
        }
    }
    m
}

/// A heap of what nobody took away.
pub fn mess(n: u32) -> BlockModel {
    let mut rng = oz_core::rng::Rng::new(u64::from(n) + 3);
    let mut m = b().cylinder(P::Burnt, [0.0, 0.015, 0.0], [1.0, 0.02, 0.9]);
    for _ in 0..13 {
        let p = *rng.pick(&[P::Cream, P::Wood, P::Rust, P::Canvas, P::Planks, P::Slate, P::Coral, P::Linen]).unwrap_or(&P::Wood);
        let r = rng.range(0.0, 0.5);
        let a = rng.range(0.0, std::f32::consts::TAU);
        let s = rng.range(0.08, 0.26);
        m = m.cube(p, [a.sin() * r, 0.04 + rng.range(0.0, 0.2) * (0.5 - r), a.cos() * r], [s, s * 0.35, s * 1.3]).rotated([rng.range(-20.0, 20.0), rng.range(0.0, 360.0), rng.range(-20.0, 20.0)]);
    }
    m
}

/// A page somebody left, held up a little so that it is seen.
pub fn page() -> BlockModel {
    b().cube(P::Ivory, [0.0, 0.0, 0.0], [0.2, 0.27, 0.006]).cube(P::Slate, [0.0, 0.08, -0.004], [0.14, 0.012, 0.002]).cube(P::Slate, [0.0, 0.05, -0.004], [0.14, 0.012, 0.002]).cube(P::Slate, [-0.02, 0.02, -0.004], [0.1, 0.012, 0.002]).cube(P::Slate, [0.0, -0.01, -0.004], [0.14, 0.012, 0.002])
}

/// All of it turned at once.
fn whole(mut m: BlockModel, by: Quat) -> BlockModel {
    for p in &mut m.parts { (p.pos, p.rot) = (by * p.pos, by * p.rot) }
    m
}

/// A wooden horse on a pole, looking the way it goes round.
fn horse(p: P) -> BlockModel {
    let mut m = b().cube(p, [0.0, 0.0, 0.0], [0.26, 0.32, 0.8]).cube(p, [0.0, 0.32, -0.44], [0.18, 0.5, 0.22]).rotated([-24.0, 0.0, 0.0]).cube(p, [0.0, 0.54, -0.66], [0.17, 0.2, 0.4]).rotated([18.0, 0.0, 0.0]).cube(P::Coral, [0.0, 0.18, 0.02], [0.3, 0.08, 0.34]).cube(P::Dark, [0.0, 0.42, -0.31], [0.06, 0.46, 0.1]).segment(P::Dark, [0.0, 0.1, 0.4], [0.0, -0.22, 0.6], 0.09);
    for (x, z, to) in [(-0.09, -0.32, -0.56), (0.09, -0.32, -0.42), (-0.09, 0.3, 0.44), (0.09, 0.3, 0.56)] { m = m.segment(p, [x, -0.12, z], [x, -0.52, to], 0.09) }
    m
}

/// What stands by the road when something happens.
pub fn event(p: Prop) -> BlockModel {
    use bodies::{Stance, kneels, lies, person, reaches, sits, slumps};
    let one = |paint: u8, look: u32, s: Stance| person(paint, look).still(&s);
    match p {
        Prop::Stranger => one(5, 2, reaches()),
        Prop::Pinned => one(2, 1, lies()).cube(P::Concrete, [0.1, 0.42, -0.1], [1.5, 0.3, 0.9]).rotated([6.0, 24.0, 9.0]).segment(P::Rust, [-0.6, 0.3, 0.2], [0.8, 0.7, -0.3], 0.08).segment(P::Rust, [-0.3, 0.2, -0.5], [0.5, 0.75, 0.5], 0.05),
        Prop::Camper => one(3, 3, sits()).cube(P::Walnut, [0.0, 0.24, 0.05], [0.7, 0.44, 0.4]).merged(&works(Works::Fire, true), [0.0, 0.0, -1.3]).segment(P::Canvas, [-1.6, 0.0, 1.2], [-0.8, 1.5, 1.2], 0.06).segment(P::Canvas, [0.0, 0.0, 1.2], [-0.8, 1.5, 1.2], 0.06).cube(P::Olive, [-1.2, 0.72, 2.0], [0.04, 1.65, 1.6]).rotated([0.0, 0.0, -28.0]).cube(P::Olive, [-0.4, 0.72, 2.0], [0.04, 1.65, 1.6]).rotated([0.0, 0.0, 28.0]),
        Prop::Small => { let mut m = one(7, 1, kneels()).scaled(0.62); m = m.shard(P::Canvas, [0.25, 0.12, -0.2], [0.16, 0.2, 0.14]).shard(P::Canvas, [0.25, 0.27, -0.2], [0.13, 0.13, 0.13]); m }
        Prop::Body => one(4, 5, slumps()).cube(P::Canvas, [0.6, 0.12, -0.2], [0.34, 0.24, 0.24]),
        Prop::Phone => b().cube(P::Coral, [0.0, 1.2, 0.42], [0.9, 2.4, 0.06]).cube(P::Coral, [-0.44, 1.2, 0.0], [0.06, 2.4, 0.9]).cube(P::Coral, [0.44, 1.2, 0.0], [0.06, 2.4, 0.9]).cube(P::Coral, [0.0, 2.45, 0.0], [1.0, 0.16, 1.0]).cube(P::Glow, [0.0, 2.36, 0.0], [0.5, 0.03, 0.5]).cube(P::Dark, [0.0, 1.35, 0.32], [0.3, 0.44, 0.16]).segment(P::Dark, [-0.17, 1.5, 0.2], [-0.17, 1.24, 0.2], 0.06).cube(P::Cream, [0.0, 2.45, -0.51], [0.8, 0.11, 0.01]),
        Prop::Crate => b().cube(P::Olive, [0.0, 0.4, 0.0], [1.2, 0.8, 0.8]).cube(P::Iron, [-0.45, 0.4, 0.0], [0.08, 0.84, 0.84]).cube(P::Iron, [0.45, 0.4, 0.0], [0.08, 0.84, 0.84]).cube(P::Cream, [0.0, 0.45, -0.41], [0.4, 0.3, 0.01]).cube(P::Coral, [0.0, 0.45, -0.418], [0.3, 0.08, 0.01]).cube(P::Coral, [0.0, 0.45, -0.418], [0.08, 0.26, 0.01]),
        Prop::Parachute => { let mut m = event(Prop::Crate); for i in 0..10 { let a = i as f32 * 0.628; m = m.cube([P::Cream, P::Coral][i % 2], [a.sin() * 1.1 + 1.6, 0.12 + 0.12 * (i % 3) as f32, a.cos() * 1.1 + 0.6], [0.8, 0.05, 1.3]).rotated([8.0, a.to_degrees(), 12.0]) } m.segment(P::Linen, [0.5, 0.8, 0.2], [1.6, 0.2, 0.6], 0.015).segment(P::Linen, [0.5, 0.8, -0.2], [1.8, 0.2, -0.2], 0.015) }
        Prop::Gramophone => b().cube(P::Walnut, [0.0, 0.35, 0.0], [0.6, 0.7, 0.6]).cylinder(P::Dark, [0.0, 0.73, 0.0], [0.44, 0.03, 0.44]).cone(P::Gold, [0.0, 1.15, -0.28], [0.62, 0.6, 0.62]).rotated([-60.0, 0.0, 0.0]).segment(P::Gold, [0.2, 0.75, 0.2], [0.0, 1.05, 0.0], 0.04),
        Prop::Vending => b().cube(P::Navy, [0.0, 0.95, 0.0], [1.0, 1.9, 0.75]).cube(P::Glow, [-0.12, 1.15, -0.38], [0.62, 1.1, 0.02]).cube(P::Dark, [-0.12, 1.35, -0.395], [0.6, 0.03, 0.01]).cube(P::Dark, [-0.12, 1.0, -0.395], [0.6, 0.03, 0.01]).cube(P::Coral, [-0.3, 1.18, -0.4], [0.1, 0.16, 0.02]).cube(P::Mustard, [-0.1, 1.18, -0.4], [0.1, 0.16, 0.02]).cube(P::Teal, [0.08, 1.5, -0.4], [0.1, 0.16, 0.02]).cube(P::Dark, [0.0, 0.3, -0.38], [0.6, 0.2, 0.02]).cube(P::Steel, [0.36, 1.1, -0.385], [0.14, 0.4, 0.02]),
        Prop::Grave => b().cube(P::Mud, [0.0, 0.1, 0.0], [0.9, 0.22, 2.0]).cube(P::Wood, [0.0, 0.6, 1.0], [0.1, 1.2, 0.06]).cube(P::Wood, [0.0, 0.85, 1.0], [0.6, 0.1, 0.06]).shard(P::Rose, [0.1, 0.26, 0.4], [0.12, 0.12, 0.12]).shard(P::Mustard, [-0.1, 0.26, 0.3], [0.12, 0.12, 0.12]).cylinder(P::Glow, [0.3, 0.26, 0.7], [0.06, 0.1, 0.06]),
        Prop::Piano => b().cube(P::Walnut, [0.0, 0.65, 0.2], [1.5, 1.3, 0.5]).cube(P::Walnut, [0.0, 0.68, -0.2], [1.5, 0.12, 0.4]).cube(P::Ivory, [0.0, 0.75, -0.25], [1.36, 0.03, 0.22]).cube(P::Dark, [0.0, 0.77, -0.2], [1.3, 0.03, 0.1]).cube(P::Walnut, [0.0, 0.24, -0.8], [0.6, 0.44, 0.34]).cylinder(P::Glow, [0.55, 1.38, 0.2], [0.05, 0.14, 0.05]),
        Prop::Cage => { let mut m = one(6, 6, sits()).cube(P::Wood, [0.0, 0.05, 0.0], [1.6, 0.1, 1.6]).cube(P::Iron, [0.0, 2.0, 0.0], [1.6, 0.08, 1.6]); for i in 0..6 { let x = i as f32 * 0.3 - 0.75; for (px, pz) in [(x, -0.78), (x, 0.78), (-0.78, x), (0.78, x)] { m = m.cylinder(P::Iron, [px, 1.0, pz], [0.035, 1.95, 0.035]) } } m }
        Prop::Television => b().cube(P::Walnut, [0.0, 0.25, 0.0], [0.9, 0.5, 0.5]).cube(P::Walnut, [0.0, 0.85, 0.0], [0.8, 0.62, 0.55]).cube(P::White, [-0.08, 0.87, -0.28], [0.54, 0.44, 0.02]).cube(P::Gold, [0.3, 0.95, -0.28], [0.06, 0.06, 0.03]).segment(P::Steel, [0.0, 1.15, 0.0], [-0.3, 1.7, 0.0], 0.015).segment(P::Steel, [0.0, 1.15, 0.0], [0.3, 1.65, 0.0], 0.015),
        Prop::Suitcase => b().cube(P::Oak, [0.0, 0.25, 0.0], [0.75, 0.5, 0.24]).cube(P::Burnt, [-0.2, 0.25, 0.0], [0.06, 0.52, 0.26]).cube(P::Burnt, [0.2, 0.25, 0.0], [0.06, 0.52, 0.26]).cube(P::Gold, [0.0, 0.46, -0.125], [0.1, 0.05, 0.02]).segment(P::Burnt, [-0.1, 0.52, 0.0], [0.1, 0.56, 0.0], 0.03).cube(P::Coral, [0.05, 0.22, -0.125], [0.13, 0.1, 0.01]),
        Prop::Pram => b().cube(P::Navy, [0.0, 0.68, 0.0], [0.5, 0.34, 0.9]).cube(P::Linen, [0.0, 0.84, 0.05], [0.42, 0.08, 0.7]).cylinder(P::Navy, [0.0, 0.92, 0.28], [0.56, 0.5, 0.56]).rotated([0.0, 0.0, 90.0]).segment(P::Steel, [-0.2, 0.75, -0.45], [-0.2, 1.05, -0.75], 0.03).segment(P::Steel, [0.2, 0.75, -0.45], [0.2, 1.05, -0.75], 0.03).merged(&super::vehicles::wheel(0.22, 0.05), [-0.27, 0.22, -0.3]).merged(&super::vehicles::wheel(0.22, 0.05), [0.27, 0.22, -0.3]).merged(&super::vehicles::wheel(0.22, 0.05), [-0.27, 0.22, 0.3]).merged(&super::vehicles::wheel(0.22, 0.05), [0.27, 0.22, 0.3]),
        Prop::Well => { let mut m = b(); for i in 0..10 { let a = i as f32 * 0.628; m = m.cube([P::Rock, P::Slate][i % 2], [a.sin() * 0.8, 0.42, a.cos() * 0.8], [0.52, 0.84, 0.22]).rotated([0.0, a.to_degrees(), 0.0]) } m.cylinder(P::Dark, [0.0, 0.5, 0.0], [1.4, 0.02, 1.4]).cube(P::Wood, [-0.85, 1.2, 0.0], [0.12, 1.8, 0.12]).cube(P::Wood, [0.85, 1.2, 0.0], [0.12, 1.8, 0.12]).cube(P::Wood, [0.0, 2.2, -0.35], [2.1, 0.06, 0.9]).rotated([30.0, 0.0, 0.0]).cube(P::Wood, [0.0, 2.2, 0.35], [2.1, 0.06, 0.9]).rotated([-30.0, 0.0, 0.0]).segment(P::Oak, [-0.85, 1.7, 0.0], [0.85, 1.7, 0.0], 0.1).segment(P::Linen, [0.0, 1.7, 0.0], [0.0, 0.9, 0.0], 0.02).cylinder(P::Iron, [0.0, 0.85, 0.0], [0.26, 0.26, 0.26]) }
        Prop::Statue => b().cube(P::Concrete, [0.0, 0.4, 0.0], [1.4, 0.8, 1.4]).cube(P::Gold, [0.0, 0.5, -0.71], [0.6, 0.24, 0.02]).merged(&{ let mut m = bodies::of(crate::data::foes::Kind::Mannequin, 1).still(&bodies::looks_up()); for p in &mut m.parts { p.paint = P::Sandstone } m }, [0.0, 0.8, 0.0]),
        Prop::Balloon => { let mut m = b(); for i in 0..10 { let a = i as f32 * 0.628; m = m.shard([P::Coral, P::Cream][i % 2], [a.sin() * 1.0, 6.0, a.cos() * 1.0], [2.0, 4.2, 2.0]).rotated([0.0, a.to_degrees(), 0.0]).segment(P::Linen, [a.sin() * 0.55, 0.9, a.cos() * 0.55], [a.sin() * 0.8, 4.4, a.cos() * 0.8], 0.02) } m.shard(P::Glow, [0.0, 4.0, 0.0], [0.5, 0.8, 0.5]).cube(P::Oak, [0.0, 0.45, 0.0], [1.2, 0.8, 1.2]).cube(P::Walnut, [0.0, 0.88, 0.0], [1.3, 0.1, 1.3]).cube(P::Dark, [0.0, 0.92, 0.0], [1.0, 0.04, 1.0]).cylinder(P::Steel, [0.0, 1.9, 0.0], [0.3, 0.3, 0.3]).segment(P::Linen, [0.6, 0.8, 0.0], [2.2, 0.0, 0.4], 0.03).cube(P::Rock, [2.2, 0.1, 0.4], [0.3, 0.2, 0.3]).cube(P::Canvas, [-0.75, 0.4, 0.2], [0.24, 0.5, 0.3]) }
        Prop::Feast => { let mut m = b().cube(P::Linen, [0.0, 0.76, 0.0], [2.4, 0.05, 1.0]).cube(P::Linen, [0.0, 0.6, -0.49], [2.4, 0.3, 0.02]).cube(P::Linen, [0.0, 0.6, 0.49], [2.4, 0.3, 0.02]).cube(P::Oak, [-1.0, 0.38, 0.0], [0.1, 0.76, 0.7]).cube(P::Oak, [1.0, 0.38, 0.0], [0.1, 0.76, 0.7]).cylinder(P::Cream, [0.0, 0.86, 0.0], [0.42, 0.14, 0.42]).cylinder(P::Rose, [0.0, 0.98, 0.0], [0.3, 0.12, 0.3]); for i in 0..4 { let x = i as f32 * 0.56 - 0.84; for z in [-0.34_f32, 0.34] { m = m.cylinder(P::White, [x, 0.795, z], [0.22, 0.015, 0.22]).cylinder([P::Rust, P::Gold, P::Green, P::Coral][i], [x, 0.82, z], [0.12, 0.05, 0.12]) } m = m.cube(P::Walnut, [x, 0.44, -0.78], [0.38, 0.05, 0.36]).cube(P::Walnut, [x, 0.72, -0.95], [0.38, 0.55, 0.04]).cube(P::Walnut, [x, 0.22, -0.78], [0.3, 0.44, 0.28]) } for x in [-0.45_f32, 0.45] { m = m.cylinder(P::Gold, [x, 0.8, 0.0], [0.12, 0.03, 0.12]).cylinder(P::Cream, [x, 0.92, 0.0], [0.035, 0.22, 0.035]).shard(P::Spark, [x, 1.07, 0.0], [0.05, 0.1, 0.05]) } for i in 0..5 { let a = i as f32 * 1.256; m = m.cylinder(P::Coral, [a.sin() * 0.09, 1.08, a.cos() * 0.09], [0.015, 0.09, 0.015]).shard(P::Spark, [a.sin() * 0.09, 1.15, a.cos() * 0.09], [0.022, 0.045, 0.022]) } m }
        Prop::Nest => { let mut m = b(); for i in 0..34 { let (a, u) = (i as f32 * 2.4, (i % 3) as f32 * 0.09); m = m.segment([P::Copper, P::Rust, P::Dark, P::Walnut, P::Coral][i % 5], [a.sin() * 0.6, 0.08 + u, a.cos() * 0.6], [(a + 0.9).sin() * 0.68, 0.14 + u, (a + 0.9).cos() * 0.68], 0.05) } for i in 0..7 { let a = i as f32 * 0.9; m = m.cylinder([P::Gold, P::Steel, P::Gold][i % 3], [a.sin() * 0.24, 0.14 + 0.02 * (i % 3) as f32, a.cos() * 0.24], [0.13, 0.025, 0.13]).rotated([f32::from(i as u8) * 7.0, 0.0, 12.0]) } m.shard(P::Glow, [0.05, 0.2, 0.0], [0.12, 0.12, 0.12]).cylinder(P::Screen, [-0.2, 0.2, 0.14], [0.16, 0.02, 0.16]).rotated([30.0, 0.0, 14.0]).segment(P::Navy, [0.62, 0.3, 0.1], [0.75, 0.5, 0.1], 0.03) }
        Prop::Engine => { let mut m = b().cube(P::Gunmetal, [0.0, 0.2, 0.0], [1.8, 0.4, 1.3]).cylinder(P::Copper, [0.0, 0.95, 0.0], [0.8, 1.1, 0.8]).shard(P::Aether, [0.0, 1.75, 0.0], [0.55, 0.7, 0.55]).segment(P::Steel, [0.78, 0.4, -0.4], [0.9, 1.15, -0.62], 0.05).shard(P::Red, [0.9, 1.2, -0.62], [0.15, 0.15, 0.15]).cube(P::Screen, [-0.5, 0.75, -0.6], [0.5, 0.36, 0.06]).cube(P::Mustard, [0.0, 0.2, -0.66], [1.7, 0.1, 0.02]); for i in 0..3 { let y = 1.35 + i as f32 * 0.32; for k in 0..12 { let a = k as f32 * std::f32::consts::FRAC_PI_6; let r = 0.75 - i as f32 * 0.1; m = m.segment(P::Gold, [a.sin() * r, y, a.cos() * r], [(a + std::f32::consts::FRAC_PI_6).sin() * r, y, (a + std::f32::consts::FRAC_PI_6).cos() * r], 0.045) } } for x in [-0.8_f32, 0.8] { m = m.cylinder(P::Iron, [x, 1.2, 0.4], [0.08, 1.7, 0.08]).shard(P::Glow, [x, 2.1, 0.4], [0.14, 0.14, 0.14]) } m }
        Prop::Jukebox => b().cube(P::Walnut, [0.0, 0.6, 0.0], [0.95, 1.2, 0.6]).cylinder(P::Walnut, [0.0, 1.2, 0.0], [0.95, 0.6, 0.95]).rotated([90.0, 0.0, 0.0]).cylinder(P::Glow, [0.0, 1.2, -0.02], [0.8, 0.6, 0.8]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.0, 1.2, -0.05], [0.6, 0.58, 0.6]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [0.0, 1.2, -0.33], [0.36, 0.02, 0.36]).rotated([90.0, 0.0, 0.0]).cube(P::Aether, [-0.42, 0.62, -0.31], [0.07, 1.0, 0.03]).cube(P::Rose, [0.42, 0.62, -0.31], [0.07, 1.0, 0.03]).cube(P::Steel, [0.0, 0.42, -0.31], [0.6, 0.5, 0.03]).cube(P::Dark, [0.0, 0.42, -0.32], [0.5, 0.4, 0.03]).cube(P::Gold, [0.0, 0.76, -0.33], [0.64, 0.1, 0.06]).cube(P::Coral, [-0.16, 0.77, -0.365], [0.05, 0.04, 0.02]).cube(P::Cream, [0.0, 0.77, -0.365], [0.05, 0.04, 0.02]).cube(P::Coral, [0.16, 0.77, -0.365], [0.05, 0.04, 0.02]),
        Prop::ScrapMan => { let mut m = b().segment(P::Wood, [0.0, 0.0, 0.0], [0.0, 1.9, 0.0], 0.08).segment(P::Wood, [-0.85, 1.42, 0.0], [0.85, 1.42, 0.0], 0.07).cube(P::Navy, [0.0, 1.15, 0.0], [0.5, 0.62, 0.26]).cube(P::Rust, [0.0, 1.2, -0.14], [0.34, 0.4, 0.03]).cylinder(P::Steel, [0.0, 1.72, 0.0], [0.3, 0.34, 0.3]).cube(P::Glow, [-0.07, 1.76, -0.15], [0.06, 0.06, 0.03]).cube(P::Glow, [0.07, 1.76, -0.15], [0.06, 0.06, 0.03]).segment(P::Dark, [-0.09, 1.63, -0.155], [0.09, 1.66, -0.155], 0.02).cylinder(P::Walnut, [0.0, 1.9, 0.0], [0.5, 0.03, 0.5]).cylinder(P::Walnut, [0.0, 1.98, 0.0], [0.28, 0.16, 0.28]).cube(P::Navy, [-0.45, 1.4, 0.0], [0.4, 0.16, 0.18]).cube(P::Navy, [0.45, 1.4, 0.0], [0.4, 0.16, 0.18]); for x in [-0.9_f32, 0.9] { for k in -1..2 { m = m.segment(P::Steel, [x, 1.42, 0.0], [x * 1.16, 1.42 + 0.08 * k as f32, -0.03], 0.02) } } m }
        Prop::Carousel => {
            let mut m = b().cylinder(P::Planks, [0.0, 0.15, 0.0], [5.0, 0.3, 5.0]).cylinder(P::Gold, [0.0, 1.8, 0.0], [0.5, 3.2, 0.5]).cone(P::Coral, [0.0, 3.8, 0.0], [5.4, 1.2, 5.4]).cylinder(P::Cream, [0.0, 3.2, 0.0], [5.4, 0.2, 5.4]);
            for i in 0..8 {
                let a = i as f32 * 0.785;
                let at = [a.sin() * 1.9, 0.9 + 0.2 * (i % 3) as f32, a.cos() * 1.9];
                m = m.cylinder(P::Gold, [at[0], 1.75, at[2]], [0.05, 2.9, 0.05]).merged(&whole(horse([P::Linen, P::Rose, P::Teal, P::Mustard][i % 4]), Quat::from_rotation_y(a + std::f32::consts::FRAC_PI_2)), at);
            }
            // Bulbs round the roof: that is where its light comes from.
            const BULBS: usize = 20;
            for i in 0..BULBS { let a = i as f32 / BULBS as f32 * std::f32::consts::TAU; m = m.cube(P::Glow, [a.sin() * 2.7, 3.12, a.cos() * 2.7], [0.1, 0.12, 0.1]) }
            m
        }
        Prop::Choir => [(-1.1, 0.5, 0_u32), (-0.4, 0.0, 1), (0.4, 0.1, 2), (1.1, 0.6, 4)].into_iter().fold(b(), |m, (x, z, look)| m.merged(&one(3 + look as u8, look, bodies::looks_up()).cube(P::Ivory, [0.0, 1.05, -0.36], [0.3, 0.22, 0.02]), [x, 0.0, z])),
        Prop::Radio => b().cube(P::Oak, [0.0, 0.3, 0.0], [0.7, 0.6, 0.5]).cube(P::Walnut, [0.0, 0.8, 0.0], [0.62, 0.4, 0.26]).cube(P::Linen, [-0.12, 0.8, -0.135], [0.32, 0.3, 0.02]).cube(P::Glow, [0.18, 0.88, -0.135], [0.18, 0.08, 0.02]).cylinder(P::Gold, [0.13, 0.72, -0.14], [0.07, 0.03, 0.07]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [0.23, 0.72, -0.14], [0.07, 0.03, 0.07]).rotated([90.0, 0.0, 0.0]).segment(P::Steel, [0.25, 1.0, 0.05], [0.5, 1.75, 0.1], 0.018).segment(P::Dark, [-0.25, 1.0, 0.0], [0.15, 1.08, 0.0], 0.03),
        Prop::Door => b().cube(P::Oak, [0.0, 0.05, 0.0], [1.3, 0.1, 0.7]).cube(P::Walnut, [-0.55, 1.2, 0.0], [0.12, 2.3, 0.2]).cube(P::Walnut, [0.55, 1.2, 0.0], [0.12, 2.3, 0.2]).cube(P::Walnut, [0.0, 2.36, 0.0], [1.3, 0.14, 0.24]).cube(P::Teal, [0.0, 1.23, 0.0], [0.98, 2.1, 0.07]).cube(P::Navy, [0.0, 1.75, -0.04], [0.7, 0.72, 0.02]).cube(P::Navy, [0.0, 0.7, -0.04], [0.7, 0.8, 0.02]).cube(P::Glow, [0.0, 0.14, -0.02], [0.96, 0.05, 0.1]).ball(P::Gold, [0.38, 1.18, -0.08], [0.09, 0.09, 0.09]).cube(P::Gold, [0.0, 1.4, -0.06], [0.12, 0.16, 0.05]),
        Prop::Lift => b().cube(P::Gunmetal, [0.0, 0.05, 0.0], [1.7, 0.1, 1.5]).cube(P::Gunmetal, [0.0, 2.5, 0.0], [1.7, 0.2, 1.5]).cube(P::Gold, [-0.78, 1.25, -0.6], [0.14, 2.4, 0.2]).cube(P::Gold, [0.78, 1.25, -0.6], [0.14, 2.4, 0.2]).cube(P::Walnut, [-0.8, 1.25, 0.1], [0.06, 2.4, 1.25]).cube(P::Walnut, [0.8, 1.25, 0.1], [0.06, 2.4, 1.25]).cube(P::Walnut, [0.0, 1.25, 0.7], [1.6, 2.4, 0.06]).cube(P::Steel, [-0.55, 1.2, -0.62], [0.42, 2.2, 0.05]).cube(P::Steel, [0.55, 1.2, -0.62], [0.42, 2.2, 0.05]).cube(P::Glow, [0.0, 2.37, 0.0], [0.7, 0.04, 0.6]).cube(P::Dark, [0.0, 2.5, -0.77], [0.7, 0.16, 0.03]).cone(P::Glow, [0.0, 2.5, -0.79], [0.14, 0.12, 0.02]).segment(P::Iron, [0.0, 2.6, 0.0], [0.0, 6.0, 0.0], 0.05).cube(P::Coral, [0.78, 1.2, -0.72], [0.08, 0.08, 0.04]),
        Prop::Mirror => b().cube(P::Walnut, [0.0, 0.06, 0.0], [1.1, 0.12, 0.6]).cube(P::Gold, [-0.5, 1.15, 0.0], [0.1, 2.1, 0.1]).cube(P::Gold, [0.5, 1.15, 0.0], [0.1, 2.1, 0.1]).cube(P::Gold, [0.0, 2.2, 0.0], [1.1, 0.12, 0.12]).cube(P::Gold, [0.0, 0.18, 0.0], [1.1, 0.12, 0.12]).cone(P::Gold, [0.0, 2.4, 0.0], [0.5, 0.3, 0.12]).cube(P::Walnut, [0.0, 1.2, 0.04], [0.9, 1.96, 0.03]).cube(P::Metal, [0.0, 1.2, 0.0], [0.9, 1.96, 0.03]).segment(P::Glow, [-0.3, 1.5, -0.02], [0.05, 1.95, -0.02], 0.02).segment(P::Glow, [-0.3, 1.3, -0.02], [0.2, 1.93, -0.02], 0.012),
        Prop::Poster => b().segment(P::Wood, [-0.6, 0.0, 0.0], [-0.6, 2.1, 0.0], 0.1).segment(P::Wood, [0.6, 0.0, 0.0], [0.6, 2.1, 0.0], 0.1).cube(P::Planks, [0.0, 1.45, 0.0], [1.4, 1.1, 0.06]).cube(P::Ivory, [0.0, 1.45, -0.04], [0.7, 0.94, 0.01]).rotated([0.0, 0.0, 3.0]).cube(P::Red, [0.0, 1.81, -0.05], [0.56, 0.12, 0.01]).rotated([0.0, 0.0, 3.0]).cube(P::Dark, [0.0, 1.5, -0.05], [0.34, 0.34, 0.01]).rotated([0.0, 0.0, 3.0]).cube(P::Red, [-0.08, 1.55, -0.058], [0.06, 0.06, 0.01]).cube(P::Red, [0.08, 1.56, -0.058], [0.06, 0.06, 0.01]).cube(P::Slate, [0.0, 1.17, -0.05], [0.5, 0.05, 0.01]).cube(P::Slate, [0.0, 1.08, -0.05], [0.4, 0.05, 0.01]).segment(P::Wood, [0.95, 0.03, -0.3], [1.2, 0.05, -0.5], 0.05).cube(P::Iron, [1.22, 0.07, -0.52], [0.18, 0.1, 0.09]),
        Prop::Drum => b().segment(P::Wood, [-0.4, 0.0, -0.2], [0.2, 0.7, 0.1], 0.06).segment(P::Wood, [0.4, 0.0, -0.2], [-0.2, 0.7, 0.1], 0.06).cylinder(P::Coral, [0.0, 1.05, 0.0], [1.1, 0.5, 1.1]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [0.0, 1.05, -0.24], [1.16, 0.06, 1.16]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [0.0, 1.05, 0.24], [1.16, 0.06, 1.16]).rotated([90.0, 0.0, 0.0]).cylinder(P::Ivory, [0.0, 1.05, -0.26], [1.04, 0.04, 1.04]).rotated([90.0, 0.0, 0.0]).cube(P::Gold, [0.0, 1.05, -0.285], [0.36, 0.1, 0.01]).cube(P::Gold, [0.0, 1.05, -0.285], [0.1, 0.36, 0.01]).segment(P::Oak, [0.5, 1.6, -0.1], [0.1, 1.68, -0.3], 0.03).ball(P::Linen, [0.08, 1.68, -0.31], [0.14, 0.14, 0.14]),
        // On its side, half in the ditch.
        Prop::Bike => b().merged(&whole(super::vehicles::whole(CarKind::Bike, P::Mustard, true), Quat::from_rotation_z(-1.15)), [-0.5, 0.03, 0.0]),
        Prop::IceCream => b().cube(P::Cream, [0.0, 0.75, 0.0], [1.4, 0.8, 0.8]).cube(P::Rose, [0.0, 0.62, -0.41], [1.4, 0.16, 0.02]).cube(P::Rose, [0.0, 1.17, 0.0], [1.46, 0.06, 0.86]).merged(&super::vehicles::wheel(0.36, 0.07), [-0.75, 0.36, 0.0]).merged(&super::vehicles::wheel(0.36, 0.07), [0.75, 0.36, 0.0]).segment(P::Steel, [0.0, 1.2, 0.2], [0.0, 2.3, 0.2], 0.04).cone(P::Rose, [0.0, 2.4, 0.2], [1.9, 0.4, 1.9]).cone(P::Cream, [0.0, 2.52, 0.2], [1.1, 0.25, 1.1]).cone(P::Mustard, [-0.45, 0.98, -0.45], [0.2, 0.34, 0.2]).rotated([180.0, 0.0, 0.0]).ball(P::Ivory, [-0.45, 1.2, -0.45], [0.24, 0.24, 0.24]).ball(P::Rose, [-0.45, 1.36, -0.45], [0.19, 0.19, 0.19]).cube(P::Glow, [0.3, 0.9, -0.41], [0.5, 0.18, 0.02]).cone(P::Gold, [0.55, 1.36, -0.2], [0.18, 0.2, 0.18]),
        Prop::Spilt => { let mut m = whole(event(Prop::Crate), Quat::from_rotation_y(0.42)); for i in 0..46 { let (a, r) = (i as f32 * 2.4, 0.55 + (i as f32 * 0.021)); m = m.cylinder([P::Gold, P::Copper, P::Gold][i % 3], [a.sin() * r, 0.02 + 0.015 * (i % 3) as f32, a.cos() * r - 0.3], [0.15, 0.025, 0.15]).rotated([(i % 4) as f32 * 7.0, 0.0, (i % 5) as f32 * 5.0]) } m.shard(P::Canvas, [0.75, 0.2, -0.5], [0.42, 0.44, 0.36]).shard(P::Canvas, [-0.8, 0.16, -0.3], [0.4, 0.36, 0.4]) }
        Prop::GasBottle => b().cube(P::Porcelain, [0.35, 0.45, 0.0], [0.7, 0.9, 0.6]).cube(P::Dark, [0.35, 0.92, 0.0], [0.62, 0.04, 0.52]).cube(P::Dark, [0.35, 0.36, -0.31], [0.5, 0.4, 0.02]).cylinder(P::Iron, [0.2, 0.95, 0.0], [0.2, 0.03, 0.2]).cylinder(P::Iron, [0.52, 0.95, 0.0], [0.2, 0.03, 0.2]).cylinder(P::Coral, [-0.45, 0.42, 0.0], [0.42, 0.8, 0.42]).cone(P::Coral, [-0.45, 0.92, 0.0], [0.42, 0.22, 0.42]).cylinder(P::Gold, [-0.45, 1.06, 0.0], [0.09, 0.14, 0.09]).cylinder(P::Red, [-0.45, 1.14, 0.0], [0.2, 0.04, 0.2]).segment(P::Rubber, [-0.4, 1.05, 0.0], [-0.05, 0.7, 0.32], 0.04).segment(P::Rubber, [-0.05, 0.7, 0.32], [0.3, 0.8, 0.3], 0.04).cube(P::Mustard, [-0.45, 0.5, -0.215], [0.2, 0.2, 0.01]).rotated([0.0, 0.0, 45.0]),
        Prop::Rockets => { let mut m = b().cube(P::Oak, [0.0, 0.3, 0.0], [1.2, 0.6, 0.7]).cube(P::Red, [0.0, 0.32, -0.355], [0.9, 0.24, 0.01]).cube(P::Cream, [0.0, 0.32, -0.362], [0.7, 0.05, 0.01]); for i in 0..6 { let x = i as f32 * 0.19 - 0.47; let z = [-0.14, 0.12][i % 2]; let p = [P::Coral, P::Teal, P::Mustard][i % 3]; m = m.cylinder(p, [x, 0.95, z], [0.13, 0.5, 0.13]).cone([P::Cream, P::Gold][i % 2], [x, 1.29, z], [0.18, 0.2, 0.18]).segment(P::Wood, [x + 0.05, 0.4, z], [x + 0.05, 0.9, z], 0.02) } m.segment(P::Linen, [0.5, 0.62, -0.3], [0.75, 0.1, -0.5], 0.025).ball(P::Glow, [0.76, 0.1, -0.51], [0.06, 0.06, 0.06]) }
        Prop::BusStop => one(4, 2, bodies::stands()).merged(&one(6, 5, bodies::sits()), [1.0, 0.0, 0.3]).cube(P::Oak, [1.0, 0.42, 0.42], [1.3, 0.08, 0.44]).cube(P::Iron, [0.5, 0.2, 0.42], [0.08, 0.4, 0.4]).cube(P::Iron, [1.5, 0.2, 0.42], [0.08, 0.4, 0.4]).segment(P::Steel, [-0.8, 0.0, 0.2], [-0.8, 2.6, 0.2], 0.07).cylinder(P::Mustard, [-0.8, 2.5, 0.16], [0.7, 0.05, 0.7]).rotated([90.0, 0.0, 0.0]).cube(P::Dark, [-0.8, 2.52, 0.12], [0.36, 0.2, 0.02]).cube(P::Ivory, [-0.8, 1.5, 0.15], [0.34, 0.5, 0.02]),
        Prop::Burning => event(Prop::Crate).cube(P::Burnt, [0.0, 0.815, 0.0], [1.1, 0.03, 0.7]).cube(P::Burnt, [0.2, 0.4, -0.415], [0.7, 0.7, 0.012]).cube(P::Spark, [0.1, 0.835, 0.05], [0.5, 0.02, 0.3]).cube(P::Spark, [0.25, 0.3, -0.425], [0.3, 0.1, 0.01]),
    }
}

/// What stands where a chapter of the long story ends. MARROW themself is a body, and not one of these.
pub fn scene(s: Scene) -> BlockModel {
    match s {
        Scene::Letter => {
            let chair = b().cube(P::Oak, [0.0, 0.45, 0.0], [0.46, 0.05, 0.46]).cube(P::Oak, [0.0, 0.82, 0.21], [0.46, 0.7, 0.05]);
            let chair = [(-0.19, -0.19), (0.19, -0.19), (-0.19, 0.19), (0.19, 0.19)].into_iter().fold(chair, |m, (x, z)| m.cube(P::Oak, [x, 0.22, z], [0.05, 0.44, 0.05]));
            // The coat, over the back of it, with one arm down to the floor.
            chair.cube(P::Rust, [0.0, 0.92, 0.25], [0.56, 0.56, 0.05]).cube(P::Rust, [0.0, 1.18, 0.2], [0.54, 0.07, 0.16]).cube(P::Rust, [-0.31, 0.62, 0.22], [0.11, 0.84, 0.10]).cube(P::Rust, [0.31, 0.78, 0.22], [0.11, 0.62, 0.10]).cube(P::Coral, [0.05, 1.0, 0.16], [0.12, 0.5, 0.03])
                // A stove with a pot on it.
                .cube(P::Iron, [-0.95, 0.22, -0.1], [0.5, 0.44, 0.44]).cube(P::Glow, [-0.95, 0.2, -0.325], [0.3, 0.14, 0.02]).cylinder(P::Steel, [-0.95, 0.56, -0.1], [0.34, 0.24, 0.34]).cylinder(P::Awning, [-0.95, 0.67, -0.1], [0.29, 0.03, 0.29]).cube(P::Oak, [-0.86, 0.78, -0.1], [0.03, 0.3, 0.03])
                // And the letter, where nobody could miss it.
                .cube(P::Cream, [0.0, 0.485, -0.04], [0.21, 0.012, 0.28]).cube(P::Coral, [0.04, 0.495, 0.03], [0.05, 0.01, 0.05])
        }
        Scene::Lookout => {
            let mut m = b().cylinder(P::Iron, [0.0, 1.35, 0.0], [0.36, 0.44, 0.36]).rotated([90.0, 0.0, 0.0]).cylinder(P::Glow, [0.0, 1.35, 0.235], [0.3, 0.02, 0.3]).rotated([90.0, 0.0, 0.0]).cube(P::Coral, [0.0, 1.62, 0.0], [0.06, 0.14, 0.2]);
            for i in 0..3 { let a = i as f32 * 2.094; m = m.segment(P::Oak, [0.0, 1.25, 0.0], [a.sin() * 0.55, 0.0, a.cos() * 0.55], 0.05) }
            m.cube(P::Canvas, [0.7, 0.05, -0.5], [0.7, 0.1, 1.6]).cube(P::Olive, [0.7, 0.14, 0.15], [0.5, 0.12, 0.3]).cylinder(P::Steel, [-0.6, 0.06, -0.3], [0.12, 0.12, 0.12])
        }
        Scene::Core => b().shard(P::Aether, [0.0, 0.34, 0.0], [0.26, 0.42, 0.26]).cube(P::Iron, [0.0, 0.05, 0.0], [0.5, 0.1, 0.5]).cube(P::Steel, [0.22, 0.16, 0.0], [0.06, 0.2, 0.3]).cube(P::Steel, [-0.22, 0.13, 0.05], [0.06, 0.16, 0.26]).cube(P::Red, [0.24, 0.1, -0.24], [0.05, 0.05, 0.05]),
        Scene::Counter => {
            let m = b().cube(P::Iron, [0.0, 0.5, 0.0], [1.5, 1.0, 0.7]).cube(P::Steel, [0.0, 1.45, 0.12], [1.5, 0.94, 0.4]).cube(P::Screen, [0.0, 1.5, -0.09], [1.3, 0.62, 0.03]).cube(P::Walnut, [0.0, 1.0, -0.2], [1.56, 0.06, 0.5]);
            // The number, with room for one more in front.
            let m = (0..6).fold(m, |m, i| m.cube(P::Glow, [-0.5 + i as f32 * 0.2, 1.5, -0.11], [0.12, 0.05, 0.01]).cube(P::Glow, [-0.45 + i as f32 * 0.2, 1.58 - 0.16 * (i % 2) as f32, -0.11], [0.03, 0.16, 0.01]));
            (0..9).fold(m, |m, i| m.cube(if i % 4 == 0 { P::Coral } else { P::Cream }, [-0.56 + i as f32 * 0.14, 1.04, -0.32], [0.09, 0.04, 0.09])).segment(P::Dark, [0.8, 0.1, 0.0], [1.7, 0.03, 0.6], 0.06).segment(P::Dark, [-0.8, 0.1, 0.0], [-1.5, 0.03, 0.9], 0.06)
        }
        Scene::Cores => (0..46).fold(b(), |m, i| {
            // Round, the way seeds lie in a flower.
            let (a, r) = (i as f32 * 2.4, 0.42 * (i as f32).sqrt());
            let big = 0.10 + 0.05 * (i % 3) as f32;
            m.shard([P::Glow, P::Aether, P::Spark][i % 3], [a.sin() * r, big * 0.8, a.cos() * r], [big, big * 1.6, big])
        }),
        Scene::Marrow => b(),
        // A reel as large as a plate, half off what plays it, and a microphone.
        Scene::Tape => b().cube(P::Walnut, [0.0, 0.14, 0.0], [0.62, 0.28, 0.44]).cube(P::Steel, [0.0, 0.29, 0.0], [0.56, 0.02, 0.38]).cylinder(P::Dark, [-0.14, 0.32, 0.0], [0.24, 0.04, 0.24]).cylinder(P::Coral, [-0.14, 0.345, 0.0], [0.07, 0.03, 0.07]).cylinder(P::Dark, [0.15, 0.32, 0.0], [0.24, 0.04, 0.24]).cylinder(P::Cream, [0.15, 0.345, 0.0], [0.07, 0.03, 0.07])
            .cube(P::Glow, [0.0, 0.14, -0.23], [0.3, 0.05, 0.02]).segment(P::Iron, [0.42, 0.02, -0.2], [0.50, 0.42, -0.24], 0.03).ball(P::Steel, [0.51, 0.46, -0.24], [0.09, 0.13, 0.09]).segment(P::Walnut, [-0.14, 0.34, 0.1], [-0.6, 0.02, 0.5], 0.02),
        Scene::Relay => {
            let mut m = b().cube(P::Iron, [0.0, 0.25, 0.0], [0.9, 0.5, 0.7]).cube(P::Glow, [-0.2, 0.3, -0.36], [0.3, 0.12, 0.02]).cube(P::Red, [0.25, 0.34, -0.36], [0.07, 0.07, 0.02]).cylinder(P::Dark, [0.25, 0.18, -0.36], [0.12, 0.04, 0.12]).rotated([90.0, 0.0, 0.0]);
            for (x, z) in [(-0.3, -0.25), (0.3, -0.25), (0.0, 0.3)] { m = m.segment(P::Steel, [x, 0.5, z], [x * 0.15, 4.6, z * 0.15], 0.05) }
            for i in 1..5 { let (y, k) = (0.5 + i as f32 * 0.82, 1.0 - i as f32 * 0.2); m = m.segment(P::Steel, [-0.3 * k, y, -0.25 * k], [0.3 * k, y, -0.25 * k], 0.03).segment(P::Steel, [0.3 * k, y, -0.25 * k], [0.0, y, 0.3 * k], 0.03).segment(P::Steel, [0.0, y, 0.3 * k], [-0.3 * k, y, -0.25 * k], 0.03) }
            m.segment(P::Steel, [0.0, 4.5, 0.0], [0.0, 5.6, 0.0], 0.04).cube(P::Red, [0.0, 5.66, 0.0], [0.12, 0.12, 0.12]).segment(P::Copper, [-0.7, 4.3, 0.0], [0.7, 4.7, 0.0], 0.035)
        }
        // A piece of wall with one picture on it, and a candle on the floor before it.
        Scene::Photo => b().cube(P::Blush, [0.0, 1.1, 0.28], [1.7, 2.2, 0.12]).cube(P::Walnut, [0.0, 0.07, 0.19], [1.7, 0.14, 0.05]).cube(P::Walnut, [0.0, 1.5, 0.2], [0.62, 0.48, 0.03]).cube(P::Cream, [0.0, 1.5, 0.175], [0.52, 0.38, 0.02]).cube(P::Sage, [0.0, 1.5, 0.16], [0.44, 0.30, 0.01]).cube(P::Rust, [-0.06, 1.44, 0.15], [0.10, 0.16, 0.01]).cube(P::Bone, [-0.06, 1.56, 0.15], [0.08, 0.08, 0.01]).cube(P::Red, [0.09, 1.54, 0.15], [0.04, 0.09, 0.01])
            .cube(P::Oak, [0.0, 0.3, -0.1], [0.5, 0.6, 0.3]).cylinder(P::Cream, [0.0, 0.69, -0.1], [0.08, 0.18, 0.08]).cube(P::Glow, [0.0, 0.81, -0.1], [0.025, 0.06, 0.025]),
        Scene::Lantern => b().ball(P::Rock, [0.0, 0.14, 0.0], [0.7, 0.36, 0.6]).cube(P::Iron, [0.0, 0.34, 0.0], [0.22, 0.05, 0.22]).cube(P::Glow, [0.0, 0.48, 0.0], [0.13, 0.22, 0.13]).cube(P::Iron, [0.0, 0.62, 0.0], [0.22, 0.05, 0.22]).segment(P::Iron, [-0.09, 0.36, -0.09], [-0.09, 0.62, -0.09], 0.02).segment(P::Iron, [0.09, 0.36, -0.09], [0.09, 0.62, -0.09], 0.02).segment(P::Iron, [-0.09, 0.36, 0.09], [-0.09, 0.62, 0.09], 0.02).segment(P::Iron, [0.09, 0.36, 0.09], [0.09, 0.62, 0.09], 0.02).segment(P::Steel, [-0.1, 0.64, 0.0], [0.0, 0.80, 0.0], 0.02).segment(P::Steel, [0.1, 0.64, 0.0], [0.0, 0.80, 0.0], 0.02),
        Scene::Siren => {
            // On its side, its mouth toward whoever comes, and the cable it hung by.
            let m = b().cone(P::Rust, [0.0, 0.75, 0.1], [1.7, 1.9, 1.7]).rotated([-98.0, 0.0, 8.0]).cylinder(P::Dark, [0.0, 0.88, -0.83], [1.2, 0.06, 1.2]).rotated([82.0, 0.0, 8.0]).cube(P::Iron, [0.05, 0.62, 1.1], [0.5, 0.5, 0.5]);
            m.segment(P::Dark, [0.05, 0.6, 1.3], [0.9, 0.05, 2.0], 0.09).segment(P::Dark, [0.9, 0.05, 2.0], [1.8, 0.04, 1.5], 0.09).cube(P::Red, [0.05, 0.90, 1.1], [0.1, 0.08, 0.1]).cube(P::Steel, [-0.9, 0.05, -0.5], [0.5, 0.1, 0.3]).cube(P::Rust, [1.1, 0.06, -0.9], [0.3, 0.12, 0.5])
        }
        Scene::Switch => b().cube(P::Concrete, [0.0, 1.0, 0.3], [1.3, 2.0, 0.3]).cube(P::Steel, [0.0, 1.3, 0.13], [0.7, 1.0, 0.05]).cube(P::Dark, [0.0, 1.3, 0.1], [0.16, 0.8, 0.03]).segment(P::Iron, [0.0, 1.3, 0.1], [0.0, 1.05, -0.2], 0.09).cube(P::Red, [0.0, 1.03, -0.24], [0.34, 0.11, 0.11]).cube(P::Red, [0.24, 1.7, 0.095], [0.08, 0.08, 0.03]).cube(P::Mustard, [0.0, 1.88, 0.12], [0.6, 0.11, 0.03])
            .cube(P::Oak, [1.15, 0.7, 0.0], [0.8, 0.05, 0.6]).cube(P::Iron, [1.15, 0.35, 0.0], [0.1, 0.7, 0.1]).segment(P::Dark, [1.15, 2.2, 0.25], [1.15, 1.75, 0.0], 0.02).ball(P::Glow, [1.15, 1.7, 0.0], [0.12, 0.15, 0.12]).segment(P::Dark, [1.15, 2.2, 0.25], [0.4, 1.9, 0.25], 0.03),
    }
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    #[test]
    fn every_part_and_every_charm_can_be_seen() {
        let faces = |m: &BlockModel| m.parts.len() * 6 + m.hulls.iter().map(|h| crate::client::shapes::wrapped(&h.points).len()).sum::<usize>();
        for f in Fit::all() { let m = part(f); assert!(faces(&m) > 0 && (m.parts.len() != 1 || m.parts[0].size != nothing().parts[0].size), "{}", f.name()); }
        for n in 1..crate::data::fits::CHARMS.len() { let m = charm(n as u8); assert!(faces(&m) > 20 && m.hulls.iter().all(|h| crate::client::shapes::wrapped(&h.points).len() > 8), "{}", crate::data::fits::CHARMS[n].0); }
    }

    #[test]
    fn what_stands_by_the_road_stands_on_it() {
        /// Metres it may be in the ground or above it.
        const IN: f32 = 0.35;
        const ABOVE: f32 = 0.06;
        for h in &crate::data::happenings::HAPPENINGS {
            let m = event(h.prop);
            let low = m.parts.iter().flat_map(oz_core::model::part_points).map(|p| p.y).fold(f32::MAX, f32::min);
            assert!((-IN..ABOVE).contains(&low), "{}: its lowest point is at {low} m", h.name);
        }
    }
}

#[cfg(test)]
mod event_tests {
    use super::*;

    #[test]
    fn what_gives_light_has_a_lamp_on_it() {
        for p in Prop::ALL { assert!(!p.is_lit() || p == Prop::Camper || event(p).parts.iter().any(|q| q.paint.unlit()), "{p:?}") }
    }
}
