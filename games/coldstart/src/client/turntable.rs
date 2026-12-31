//! The thing one is looking at in the pack, held up to the light and turned round: the real one, not a
//! picture of it. It stands so near the eye that no wall can come between.

use super::{Play, easel::{Easel, key}, pages::Desk, props, scene::{CLOSE, Shine}, sky::Eye};
use bevy::prelude::*;
use oz_core::model::{BlockModel, Paint};
use std::f32::consts::FRAC_PI_2;

/// Metres from the eye, and to the cloth behind it.
const NEAR: f32 = 0.20;
const CLOTH: f32 = 0.31;
/// How large the longest and the highest of it may be, as shares of how high the view is there.
const LONG: f32 = 0.50;
const HIGH: f32 = 0.24;
/// How much of how deep it is counts as height: it is seen a little from above, and what is near is larger.
const DEEP: f32 = 0.6;
/// Radians a second it turns by itself.
const TURNS: f32 = 0.35;

/// Where the window is that the page leaves open for it: its middle, as a share of the screen.
fn middle(desk: &Desk) -> Vec2 {
    desk.window
}

pub fn turn(time: Res<Time>, mut play: ResMut<Play>, eye: Res<Eye>, windows: Query<&Window>, mut easel: ResMut<Easel>, mut meshes: ResMut<Assets<Mesh>>, mut spun: Local<(u64, f32)>) {
    if !play.on || play.open.is_none() || play.desk.covers() { return }
    let Some(item) = play.desk.shown else { return };
    let Ok(w) = windows.single() else { return };
    // A gun goes on turning while parts of it are changed.
    let tag = if let crate::sim::bag::Item::Gun { seed, .. } = item { key((seed.seed, seed.kind)) } else { key(item.tag()) };
    if spun.0 != tag { *spun = (tag, 0.0); play.desk.turned = Vec2::ZERO }
    spun.1 += time.delta_secs().min(0.05) * TURNS;
    let tall = (eye.fov.to_radians() / 2.0).tan() * 2.0;
    let mid = middle(&play.desk);
    let off = |far: f32| eye.at + eye.turn * Vec3::new((mid.x - 0.5) * tall * w.width() / w.height().max(1.0), (0.5 - mid.y) * tall, -1.0) * far;
    let model = props::item(&item);
    let Some((lo, hi)) = model.bounds() else { return };
    let size = hi - lo;
    // A gun is seen from its side; a blade stands on end, and is laid down.
    let long = size.y > size.x.max(size.z) * 1.9;
    let lies = if long { Quat::from_rotation_z(-1.2) } else { Quat::IDENTITY };
    let k = if long { LONG / size.y } else { (LONG / size.x.max(size.z).max(0.05)).min(HIGH / (size.y + size.x.min(size.z) * DEEP).max(0.05)) } * tall * NEAR * play.desk.close;
    let sideways = if size.z > size.x * 1.3 { FRAC_PI_2 } else { 0.0 };
    let turned = eye.turn * Quat::from_rotation_x(0.12 + play.desk.turned.y) * Quat::from_rotation_y(sideways + spun.1.sin() * 0.7 + play.desk.turned.x) * lies;
    let at = off(NEAR) - turned * ((lo + hi) * 0.5 * k);
    easel.whole(&mut meshes, key("held up"), key(("item", item.look())), Transform { translation: at, rotation: turned, scale: Vec3::splat(k) }, || model);
    let wide = tall * CLOTH * play.desk.close;
    easel.whole(&mut meshes, key("cloth"), key("cloth"), Transform { translation: off(CLOTH), rotation: eye.turn, scale: Vec3::new(wide * 0.9, wide * 0.5, 0.002) }, || BlockModel::new().cube(Paint::Dark, [0.0; 3], [1.0; 3]));
    let c = item.rare().ink().map(|c| f32::from(c) / 255.0);
    let lamp = |x: f32, y: f32, z: f32| off(NEAR) + eye.turn * Vec3::new(x, y, z);
    play.shines.clear();
    play.shines.push(Shine { at: lamp(-0.10, 0.12, 0.12), rgb: [1.0, 0.86, 0.68], power: 0.0017, reach: CLOSE });
    play.shines.push(Shine { at: lamp(0.14, 0.02, -0.03), rgb: [0.3 + c[0] * 0.7, 0.3 + c[1] * 0.7, 0.4 + c[2] * 0.6], power: 0.0009, reach: CLOSE });
}
