//! What stands for the game on the shelf of Opnix Zone: a fire at the side of the road, two who keep
//! it, the car they came in, and what has seen the light.

use super::props;
use crate::{
    data::{bodies, foes::Kind, guns::{GunKind, GunSeed, Maker}, recipes::Works, stuff::Rare},
    sim::chunk::CarKind,
};
use bevy::prelude::*;
use oz_core::{model::{BlockModel, Paint}, synth::stereo_wav};

/// The road, the fire on it and the car; it faces +Z.
pub fn camp() -> BlockModel {
    use Paint as P;
    let mut m = BlockModel::new().cylinder(P::Dark, [0.0, 0.05, 0.0], [5.9, 0.1, 5.9]).cylinder(P::Slate, [0.0, 0.11, 0.0], [5.3, 0.03, 5.3]);
    for (x, z) in [(-1.6, 1.9), (0.3, 1.9), (2.0, 1.4)] { m = m.cube(P::Mustard, [x, 0.13, z], [0.9, 0.01, 0.12]) }
    let kind = CarKind::Pickup;
    let car = super::vehicles::whole(kind, P::Teal, true);
    turned(m, &car, Vec3::new(0.0, 0.12, -1.35), Quat::from_rotation_y(1.42), 0.86).merged(&props::works(Works::Fire, true), [0.1, 0.12, 0.75])
}

/// Joins something turned and made smaller.
pub(super) fn turned(mut to: BlockModel, what: &BlockModel, at: Vec3, by: Quat, size: f32) -> BlockModel {
    for p in &what.parts {
        let mut p = *p;
        (p.pos, p.rot, p.size) = (at + by * (p.pos * size), by * p.rot, p.size * size);
        to.parts.push(p);
    }
    to
}

/// Whoever has the watch, with a gun in hand; feet at nought, facing +Z.
pub fn watch() -> BlockModel {
    let body = bodies::person(1, 2);
    let stance = bodies::holds();
    let hand = body.place(&stance)[bodies::man::FORE_R];
    let gun = GunSeed { kind: GunKind::Rifle, maker: Maker::ALL[2], rare: Rare::Fine, level: 12, seed: 4, worked: crate::data::fits::Worked::NOT };
    let whole = turned(BlockModel::new(), &body.still(&stance), Vec3::ZERO, Quat::IDENTITY, 1.0);
    let whole = turned(whole, &props::gun(&gun.build()), (hand.0 + hand.1 * Vec3::new(0.0, -0.3, -0.03)) * body.size, hand.1 * Quat::from_rotation_x(-1.67), 1.0);
    turned(BlockModel::new(), &whole, Vec3::ZERO, Quat::from_rotation_y(std::f32::consts::PI), 1.0)
}

/// Whoever ought to be asleep.
pub fn friend() -> BlockModel {
    turned(BlockModel::new(), &bodies::person(3, 5).still(&bodies::sits()), Vec3::ZERO, Quat::from_rotation_y(std::f32::consts::PI), 1.0)
}

/// What has seen the fire.
pub fn husk() -> BlockModel {
    turned(BlockModel::new(), &bodies::of(Kind::Lamphead, 1).still(&bodies::reaches()), Vec3::ZERO, Quat::from_rotation_y(std::f32::consts::PI), 1.0)
}

/// What is heard when something with a story turns up, as a WAV file.
pub fn call() -> Vec<u8> {
    use oz_sound::shelf::Cue as _;
    let both: Vec<f32> = crate::sound::cues::Sound::Cue(crate::data::cues::Cue::Storied).draw(0).iter().flat_map(|s| [f32::from(*s) / f32::from(i16::MAX); 2]).collect();
    stereo_wav(&both, oz_sound::tone::RATE)
}
