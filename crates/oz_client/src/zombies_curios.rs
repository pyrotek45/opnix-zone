//! Each horde map's secret: three little curios, each on top of a crate, shelf or cabinet in a
//! far-apart room (`HordeLayout::curios`), bobbing and turning with a faint glow in their eyes.
//! Shoot one and it bursts; shoot all three and the map rewards the squad (see
//! `oz_sim::zombies::curio_lines`).

use super::piece;
use crate::{art::Art, particles::Sparks};
use bevy::prelude::*;
use oz_core::particles::preset;
use oz_sim::prelude::*;

#[derive(Component)]
pub(super) struct CurioLook {
    index: usize,
    /// Where it rests (the top of its prop).
    base: Vec3,
    /// Already burst.
    gone: bool,
}

/// The colour each map's curios glow and burst in.
fn glow(map: &str) -> Paint {
    match map {
        "CINDER WORKS" => Paint::Spark,
        "BLACKFEN STATION" => Paint::Green,
        "DUSKFALL PYRAMID" => Paint::Glow,
        "HOLLOWMERE HOSPITAL" => Paint::Red,
        "HOLLOWMOON FAIR" => Paint::Glow,
        "WHITEOUT LODGE" => Paint::Aether,
        _ => Paint::Green,
    }
}

pub(super) fn dress_curios(mut commands: Commands, map: Res<Map>, art: Res<Art>) {
    let Some(layout) = map.horde.as_deref() else { return };
    for (index, at) in layout.curios.iter().enumerate() {
        let base = *at - Vec3::Y * 0.2;
        let root = commands.spawn((MatchEntity, CurioLook { index, base, gone: false }, Transform::from_translation(base), Visibility::Inherited)).id();
        model(&mut commands, &art, root, layout.name);
    }
}

/// The curio itself, standing on y = 0, facing -Z.
fn model(c: &mut Commands, art: &Art, root: Entity, map: &str) {
    let q = Quat::IDENTITY;
    let v = Vec3::new;
    let eyes = |c: &mut Commands, paint: Paint, y: f32, z: f32, apart: f32, size: f32| {
        for side in [-1.0, 1.0] {
            piece(c, art, root, Shape::Cube, paint, v(side * apart, y, z), Vec3::splat(size), q);
        }
    };
    match map {
        // A little slag-iron idol, squat and many-armed, its eyes still molten.
        "CINDER WORKS" => {
            piece(c, art, root, Shape::Cube, Paint::Dark, v(0.0, 0.03, 0.0), v(0.22, 0.06, 0.22), q);
            piece(c, art, root, Shape::Cube, Paint::Iron, v(0.0, 0.17, 0.0), v(0.13, 0.22, 0.11), q);
            for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                for (j, y) in [0.2f32, 0.13].into_iter().enumerate() {
                    let tilt = Quat::from_rotation_z(side * (0.5 + 0.4 * j as f32));
                    piece(c, art, root, Shape::Cube, Paint::Rust, v(side * 0.1, y, 0.0), v(0.1, 0.025, 0.025), tilt * Quat::from_rotation_y(k as f32 * 0.2));
                }
            }
            piece(c, art, root, Shape::Cube, Paint::Iron, v(0.0, 0.34, 0.0), v(0.12, 0.11, 0.11), q);
            piece(c, art, root, Shape::Cube, Paint::Rust, v(0.0, 0.41, 0.0), v(0.14, 0.03, 0.04), q);
            eyes(c, Paint::Spark, 0.35, -0.056, 0.03, 0.025);
            piece(c, art, root, Shape::Cube, Paint::Spark, v(0.0, 0.17, -0.056), v(0.04, 0.04, 0.01), q);
        }
        // A specimen jar, the thing inside still glowing, two eyes pressed to the glass.
        "BLACKFEN STATION" => {
            piece(c, art, root, Shape::Cylinder, Paint::Iron, v(0.0, 0.02, 0.0), v(0.2, 0.04, 0.2), q);
            piece(c, art, root, Shape::Cylinder, Paint::Green, v(0.0, 0.16, 0.0), v(0.17, 0.24, 0.17), q);
            piece(c, art, root, Shape::Cylinder, Paint::Teal, v(0.0, 0.08, 0.0), v(0.18, 0.02, 0.18), q);
            piece(c, art, root, Shape::Cylinder, Paint::Teal, v(0.0, 0.24, 0.0), v(0.18, 0.02, 0.18), q);
            piece(c, art, root, Shape::Cylinder, Paint::Iron, v(0.0, 0.3, 0.0), v(0.19, 0.04, 0.19), q);
            piece(c, art, root, Shape::Cube, Paint::Bone, v(0.0, 0.14, -0.086), v(0.08, 0.05, 0.004), q);
            eyes(c, Paint::Dark, 0.2, -0.087, 0.03, 0.028);
        }
        // A golden scarab with glowing eyes, legs splayed.
        "DUSKFALL PYRAMID" => {
            piece(c, art, root, Shape::Cube, Paint::Sandstone, v(0.0, 0.025, 0.0), v(0.26, 0.05, 0.3), q);
            piece(c, art, root, Shape::Shard, Paint::Gold, v(0.0, 0.1, 0.02), v(0.09, 0.05, 0.12), q);
            piece(c, art, root, Shape::Cube, Paint::Dark, v(0.0, 0.14, 0.03), v(0.01, 0.015, 0.2), q);
            piece(c, art, root, Shape::Cube, Paint::Gold, v(0.0, 0.1, -0.11), v(0.08, 0.05, 0.06), q);
            for side in [-1.0f32, 1.0] {
                piece(c, art, root, Shape::Cube, Paint::Gold, v(side * 0.03, 0.11, -0.16), v(0.015, 0.015, 0.05), Quat::from_rotation_y(side * 0.4));
                for z in [-0.05f32, 0.02, 0.09] {
                    piece(c, art, root, Shape::Cube, Paint::Dark, v(side * 0.11, 0.07, z), v(0.08, 0.012, 0.012), Quat::from_rotation_z(side * 0.5));
                }
            }
            eyes(c, Paint::Glow, 0.12, -0.14, 0.025, 0.018);
        }
        // A porcelain doll's head on a stand, its eyes burning red.
        "HOLLOWMERE HOSPITAL" => {
            piece(c, art, root, Shape::Cylinder, Paint::Wood, v(0.0, 0.02, 0.0), v(0.16, 0.04, 0.16), q);
            piece(c, art, root, Shape::Cylinder, Paint::Wood, v(0.0, 0.09, 0.0), v(0.03, 0.12, 0.03), q);
            piece(c, art, root, Shape::Shard, Paint::White, v(0.0, 0.24, 0.0), v(0.085, 0.095, 0.085), q);
            piece(c, art, root, Shape::Shard, Paint::Dark, v(0.0, 0.3, 0.02), v(0.09, 0.05, 0.085), q);
            piece(c, art, root, Shape::Cube, Paint::Dark, v(0.05, 0.27, -0.03), v(0.03, 0.03, 0.03), Quat::from_rotation_z(0.6));
            eyes(c, Paint::Red, 0.25, -0.078, 0.028, 0.022);
            piece(c, art, root, Shape::Cube, Paint::Coral, v(0.0, 0.2, -0.08), v(0.03, 0.01, 0.01), q);
            piece(c, art, root, Shape::Cube, Paint::Dark, v(-0.04, 0.22, -0.078), v(0.005, 0.06, 0.004), Quat::from_rotation_z(0.3));
        }
        // A jack-in-the-box, sprung, its grin lit from inside.
        "HOLLOWMOON FAIR" => {
            piece(c, art, root, Shape::Cube, Paint::Coral, v(0.0, 0.08, 0.0), v(0.18, 0.16, 0.18), q);
            piece(c, art, root, Shape::Cube, Paint::Gold, v(0.0, 0.08, -0.092), v(0.07, 0.07, 0.006), Quat::from_rotation_z(0.785));
            piece(c, art, root, Shape::Cube, Paint::Gold, v(0.0, 0.2, 0.11), v(0.18, 0.18, 0.015), Quat::from_rotation_x(-0.4));
            for k in 0..4 {
                piece(c, art, root, Shape::Cylinder, Paint::Steel, v(0.01 * (k % 2) as f32, 0.17 + 0.03 * k as f32, 0.0), v(0.07, 0.012, 0.07), Quat::from_rotation_z(if k % 2 == 0 { 0.25 } else { -0.25 }));
            }
            piece(c, art, root, Shape::Shard, Paint::Cream, v(0.0, 0.34, 0.0), v(0.13, 0.14, 0.13), q);
            piece(c, art, root, Shape::Cone, Paint::Purple, v(0.0, 0.45, 0.0), v(0.13, 0.15, 0.13), Quat::from_rotation_z(0.2));
            piece(c, art, root, Shape::Shard, Paint::Red, v(0.0, 0.335, -0.075), v(0.035, 0.035, 0.035), q);
            eyes(c, Paint::Glow, 0.365, -0.062, 0.03, 0.022);
            piece(c, art, root, Shape::Cube, Paint::Glow, v(0.0, 0.3, -0.062), v(0.07, 0.012, 0.01), q);
        }
        // A snow globe with a light in it.
        "WHITEOUT LODGE" => {
            piece(c, art, root, Shape::Cylinder, Paint::Walnut, v(0.0, 0.035, 0.0), v(0.2, 0.07, 0.2), q);
            piece(c, art, root, Shape::Cylinder, Paint::Gold, v(0.0, 0.075, 0.0), v(0.18, 0.012, 0.18), q);
            piece(c, art, root, Shape::Shard, Paint::Glass, v(0.0, 0.18, 0.0), v(0.21, 0.21, 0.21), q);
            piece(c, art, root, Shape::Cylinder, Paint::Snow, v(0.0, 0.09, 0.0), v(0.15, 0.02, 0.15), q);
            piece(c, art, root, Shape::Cone, Paint::Frost, v(0.02, 0.16, 0.0), v(0.09, 0.13, 0.09), q);
            piece(c, art, root, Shape::Shard, Paint::Aether, v(0.02, 0.235, 0.0), v(0.03, 0.03, 0.03), q);
        }
        // A skull with a guttering green candle on its crown.
        _ => {
            piece(c, art, root, Shape::Shard, Paint::Bone, v(0.0, 0.13, 0.0), v(0.075, 0.07, 0.085), q);
            piece(c, art, root, Shape::Cube, Paint::Bone, v(0.0, 0.05, -0.03), v(0.1, 0.04, 0.08), q);
            for x in [-0.03f32, -0.01, 0.01, 0.03] {
                piece(c, art, root, Shape::Cube, Paint::Dark, v(x, 0.07, -0.071), v(0.006, 0.012, 0.004), q);
            }
            eyes(c, Paint::Green, 0.14, -0.072, 0.027, 0.03);
            piece(c, art, root, Shape::Cube, Paint::Dark, v(0.0, 0.11, -0.08), v(0.015, 0.02, 0.01), q);
            piece(c, art, root, Shape::Cylinder, Paint::White, v(0.0, 0.24, 0.0), v(0.035, 0.09, 0.035), q);
            piece(c, art, root, Shape::Cylinder, Paint::Bone, v(0.0, 0.2, 0.0), v(0.06, 0.012, 0.06), q);
            piece(c, art, root, Shape::Shard, Paint::Green, v(0.0, 0.315, 0.0), v(0.014, 0.03, 0.014), q);
        }
    }
}

/// Bobs and turns them; bursts each in its map's colour when it is shot.
pub(super) fn update_curios(
    time: Res<Time>,
    map: Res<Map>,
    state: Res<MatchState>,
    mut sparks: ResMut<Sparks>,
    mut looks: Query<(&mut CurioLook, &mut Transform, &mut Visibility)>,
) {
    let Some(layout) = map.horde.as_deref() else { return };
    let t = time.elapsed_secs();
    let paint = glow(layout.name);
    for (mut look, mut transform, mut visibility) in &mut looks {
        let shot = state.horde.curios & (1 << look.index) != 0;
        if shot {
            if !look.gone {
                look.gone = true;
                *visibility = Visibility::Hidden;
                let at = look.base + Vec3::Y * 0.2;
                let p = &mut sparks.0;
                p.burst(&crate::particles::tinted(preset::SPARKS, paint), at, Vec3::Y, 1.4, Some(look.base.y));
                p.burst(&crate::particles::tinted(preset::PLASMA, paint), at, Vec3::Y, 1.2, None);
                p.burst(&preset::SMOKE, at, Vec3::Y, 0.3, None);
            }
            continue;
        }
        let phase = look.index as f32 * 2.1;
        transform.translation = look.base + Vec3::Y * (0.02 + 0.02 * (t * 1.7 + phase).sin());
        transform.rotation = Quat::from_rotation_y(t * 0.6 + phase);
    }
}
