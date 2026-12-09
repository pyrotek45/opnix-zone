//! Life in each horde map's lights: the lighthouse beam sweeping round the island, storms
//! flickering lightning over the island and the fen, the hospital's failing tubes, the
//! foundry's lamps breathing like the furnace and the pyramid's torches guttering.

use super::piece;
use crate::{art::Art, fx::PlaySfx};
use bevy::{pbr::NotShadowCaster, prelude::*};
use oz_core::synth::Sfx;
use oz_sim::prelude::*;

/// The lighthouse lamp's turning head.
#[derive(Component)]
pub(super) struct Beacon;

/// The storm's flash: a cold directional light, dark between strikes.
#[derive(Component)]
pub(super) struct Lightning;

/// Storms roll over the maps in the open.
fn stormy(map: &str) -> bool {
    matches!(map, "WRAITHWATER ISLE" | "BLACKFEN STATION")
}

pub(super) fn dress_flourishes(mut commands: Commands, map: Res<Map>, art: Res<Art>) {
    let Some(layout) = map.horde.as_deref() else { return };
    if let Some(at) = layout.beacon {
        let head = commands.spawn((MatchEntity, Beacon, Transform::from_translation(at), Visibility::Inherited)).id();
        // Two beams, the long one ahead and a shorter back-beam, each a bright core inside a
        // softer sheath that thins away from the lamp.
        for (dir, reach) in [(1.0f32, 42.0f32), (-1.0, 26.0)] {
            for (k, (width, paint)) in [(0.5f32, Paint::White), (1.1, Paint::Glow)].into_iter().enumerate() {
                let length = reach * if k == 0 { 0.7 } else { 1.0 };
                piece(&mut commands, &art, head, Shape::Cube, paint, Vec3::new(0.0, 0.0, dir * length * 0.5), Vec3::new(width, width, length), Quat::IDENTITY);
            }
        }
        piece(&mut commands, &art, head, Shape::Shard, Paint::White, Vec3::ZERO, Vec3::splat(0.9), Quat::IDENTITY);
        // A real light riding the beam, so its pool sweeps over roofs, rigging and sea.
        commands.entity(head).with_children(|h| {
            h.spawn((
                SpotLight {
                    color: Color::srgb(1.0, 0.92, 0.7),
                    intensity: 60_000_000.0,
                    range: 120.0,
                    outer_angle: 0.16,
                    inner_angle: 0.06,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::default().looking_to(Vec3::new(0.0, -0.32, 1.0), Vec3::Y),
                NotShadowCaster,
            ));
        });
    }
    if stormy(layout.name) {
        commands.spawn((
            MatchEntity,
            Lightning,
            DirectionalLight { color: Color::srgb(0.75, 0.82, 1.0), illuminance: 0.0, shadows_enabled: false, ..default() },
            Transform::from_xyz(0.3, 1.0, 0.2).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }
}

use oz_core::lighting::hash;

#[allow(clippy::type_complexity)]
pub(super) fn update_flourishes(
    time: Res<Time>,
    map: Res<Map>,
    mut beacons: Query<&mut Transform, With<Beacon>>,
    mut storms: Query<&mut DirectionalLight, With<Lightning>>,
    mut sounds: EventWriter<PlaySfx>,
    mut storm: Local<(f32, f32, u32)>,
) {
    if map.horde.is_none() {
        return;
    }
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    for mut head in &mut beacons {
        head.rotation = Quat::from_rotation_y(t * 0.45);
    }
    // Lightning: a strike every 14-40 s, two or three flickers, the thunder a moment after.
    let (wait, since, seed) = &mut *storm;
    if let Ok(mut flash) = storms.single_mut() {
        if *wait <= 0.0 && *since == 0.0 {
            *seed = seed.wrapping_add(1);
            *wait = 14.0 + hash(*seed, 7) * 26.0;
        }
        *wait -= dt;
        if *wait <= 0.0 {
            if *since == 0.0 {
                let delay = 0.6 + hash(*seed, 3) * 2.4;
                sounds.write(PlaySfx::new(Sfx::Thunder, None).later(delay).quiet(0.55 + hash(*seed, 4) * 0.4));
            }
            *since += dt;
            // Flicker: on, off, on brighter, fading.
            match oz_core::lighting::strike(*since) {
                Some(pulse) => flash.illuminance = 9_000.0 * pulse,
                None => {
                    flash.illuminance = 0.0;
                    *since = 0.0;
                }
            }
        }
    }
}