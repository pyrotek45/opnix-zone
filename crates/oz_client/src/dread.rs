//! Horde atmosphere: the things that make the dark feel occupied without getting in the way.
//!
//! * **Ground mist**: wide, soft sheets of fog drifting a little above the floor around you,
//!   thickest outside. Drawn with a generated radial-gradient texture, never blocking aim.
//! * **Motes**: embers rising off the foundry, spores in the fen, dust over the dunes,
//!   floating through the light round the camera.
//! * **Distant sounds**: every so often, far off in the dark, a husk moans, metal creaks or
//!   something heavy drops. Quiet, spaced out, and never on top of you.
//!
//! The fog colour and depth for each horde map live in `scene::day_night`.

use crate::{ClientSet, art::Art, fx::PlaySfx, view::WorldCamera};
use bevy::{
    asset::RenderAssetUsages,
    pbr::NotShadowCaster,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use oz_core::{synth::Sfx, worldgen::Layout};
use oz_sim::prelude::*;

const MIST_SHEETS: usize = 46;
const MIST_REACH: f32 = 34.0;
const MOTES: usize = 140;
const MOTE_REACH: f32 = 14.0;

#[derive(Component)]
struct Mist {
    drift: Vec2,
    /// Height above the floor.
    lift: f32,
    spin: f32,
}

#[derive(Component)]
struct Mote {
    velocity: Vec3,
    phase: f32,
}

pub struct DreadPlugin;

impl Plugin for DreadPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MatchPhase::Active), dress.after(crate::scene::BuildScene).run_if(oz_sim::zombies::horde))
            .add_systems(Update, (drift_mist, drift_motes, distant_sounds).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)).run_if(oz_sim::zombies::horde));
    }
}

/// What each horde map's air carries: (mist tint, mist strength, mote paint, motes rise?).
pub fn air(layout: Layout) -> (Vec3, f32, Paint, bool) {
    match layout {
        Layout::Blackfen => (Vec3::new(0.55, 0.68, 0.6), 0.2, Paint::Aether, false),
        Layout::Necropolis => (Vec3::new(0.78, 0.66, 0.5), 0.16, Paint::Bone, false),
        _ => (Vec3::new(0.5, 0.44, 0.42), 0.15, Paint::Spark, true),
    }
}

/// Distance fog on each horde map: colour (linear RGB), and where it starts and goes solid.
/// Close enough to hide the far walls and make windows loom, never so close it hides a husk
/// in reach.
pub fn fog(layout: Layout) -> (Vec3, f32, f32) {
    match layout {
        Layout::Blackfen => (Vec3::new(0.05, 0.075, 0.07), 10.0, 64.0),
        Layout::Necropolis => (Vec3::new(0.16, 0.09, 0.08), 16.0, 88.0),
        _ => (Vec3::new(0.075, 0.045, 0.04), 13.0, 76.0),
    }
}

/// A soft round puff: white, fading to clear at the rim.
fn puff_image() -> Image {
    let size = 64u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let d = Vec2::new(x as f32 + 0.5 - size as f32 / 2.0, y as f32 + 0.5 - size as f32 / 2.0).length() / (size as f32 / 2.0);
            // A lumpy edge so the sheets never read as discs.
            let angle = (y as f32 - 32.0).atan2(x as f32 - 32.0);
            let lumpy = d * (1.0 + 0.12 * (angle * 3.0).sin() + 0.08 * (angle * 7.0 + 1.0).sin());
            let a = (1.0 - lumpy).clamp(0.0, 1.0).powf(1.6) * ((1.0 - d) / 0.12).clamp(0.0, 1.0);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(Extent3d { width: size, height: size, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn dress(mut commands: Commands, map: Res<Map>, rules: Res<Rules>, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let Some(layout) = map.horde.as_deref() else { return };
    let (tint, strength, mote_paint, _) = air(rules.recipe.layout);
    let puff = images.add(puff_image());
    let sheet = meshes.add(Plane3d::default().mesh().size(1.0, 1.0));
    let mut rng = Rng::new(rules.recipe.seed ^ 0xd2ead);
    // A few shades, so the layers do not all match.
    let shades: Vec<Handle<StandardMaterial>> = (0..3)
        .map(|k| {
            let c = tint * (0.85 + 0.12 * k as f32);
            materials.add(StandardMaterial {
                base_color: Color::srgba(c.x, c.y, c.z, strength * (0.8 + 0.25 * k as f32)),
                base_color_texture: Some(puff.clone()),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                double_sided: true,
                cull_mode: None,
                fog_enabled: true,
                ..default()
            })
        })
        .collect();
    let spawn = map.spawn;
    for i in 0..MIST_SHEETS {
        let at = Vec2::new(spawn.x + rng.range(-MIST_REACH, MIST_REACH), spawn.y + rng.range(-MIST_REACH, MIST_REACH));
        let lift = rng.range(0.12, 1.1);
        let size = rng.range(7.0, 15.0);
        let drift = Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU)) * rng.range(0.15, 0.5);
        commands.spawn((
            MatchEntity,
            Mist { drift, lift, spin: rng.range(-0.04, 0.04) },
            Mesh3d(sheet.clone()),
            MeshMaterial3d(shades[i % shades.len()].clone()),
            Transform::from_xyz(at.x, layout.ground + lift, at.y).with_scale(Vec3::new(size, 1.0, size * rng.range(0.6, 1.0))),
            NotShadowCaster,
        ));
    }
    for _ in 0..MOTES {
        let at = Vec3::new(spawn.x + rng.range(-MOTE_REACH, MOTE_REACH), layout.ground + rng.range(0.2, 6.0), spawn.y + rng.range(-MOTE_REACH, MOTE_REACH));
        commands.spawn((
            MatchEntity,
            Mote { velocity: Vec3::new(rng.range(-0.2, 0.2), rng.range(0.15, 0.5), rng.range(-0.2, 0.2)), phase: rng.range(0.0, 10.0) },
            Mesh3d(art.primitive(Shape::Cube)),
            MeshMaterial3d(art.paint(mote_paint)),
            Transform::from_translation(at).with_scale(Vec3::splat(rng.range(0.018, 0.035))),
            NotShadowCaster,
        ));
    }
}

/// Keeps `p` within `reach` of `centre` on x and z by wrapping it round to the far side.
fn wrap(p: &mut Vec3, centre: Vec3, reach: f32) {
    for axis in [0usize, 2] {
        let d = p[axis] - centre[axis];
        if d > reach {
            p[axis] -= reach * 2.0;
        } else if d < -reach {
            p[axis] += reach * 2.0;
        }
    }
}

fn drift_mist(time: Res<Time>, map: Res<Map>, camera: Query<&Transform, (With<WorldCamera>, Without<Mist>)>, mut sheets: Query<(&mut Transform, &Mist)>) {
    let Ok(camera) = camera.single() else { return };
    let Some(layout) = map.horde.as_deref() else { return };
    let dt = time.delta_secs().min(0.05);
    for (mut transform, mist) in &mut sheets {
        transform.translation.x += mist.drift.x * dt;
        transform.translation.z += mist.drift.y * dt;
        transform.rotate_y(mist.spin * dt);
        wrap(&mut transform.translation, camera.translation, MIST_REACH);
        // Sheets lie over whatever floor is under them (the ground, or a deck if you are up on one).
        let floor = map.height(transform.translation.x, transform.translation.z).max(layout.ground).max(if camera.translation.y > layout.ground + 4.0 { camera.translation.y - 1.6 } else { f32::MIN });
        transform.translation.y = floor + mist.lift;
    }
}

fn drift_motes(time: Res<Time>, rules: Res<Rules>, map: Res<Map>, camera: Query<&Transform, (With<WorldCamera>, Without<Mote>)>, mut motes: Query<(&mut Transform, &mut Mote)>) {
    let Ok(camera) = camera.single() else { return };
    let Some(layout) = map.horde.as_deref() else { return };
    let (_, _, _, rise) = air(rules.recipe.layout);
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    for (mut transform, mut mote) in &mut motes {
        mote.phase += dt;
        let sway = Vec3::new((t * 0.7 + mote.phase).sin(), 0.0, (t * 0.5 + mote.phase * 1.3).cos()) * 0.25;
        let climb = if rise { mote.velocity.y } else { mote.velocity.y * 0.15 * (t * 0.3 + mote.phase).sin() };
        transform.translation += (Vec3::new(mote.velocity.x, climb, mote.velocity.z) + sway) * dt;
        wrap(&mut transform.translation, camera.translation, MOTE_REACH);
        let (low, high) = (layout.ground + 0.1, camera.translation.y + 5.0);
        if transform.translation.y > high {
            transform.translation.y = low;
        } else if transform.translation.y < low {
            transform.translation.y = high;
        }
    }
}

/// Far off in the dark, now and then: a moan, a creak, a clang. Never close, never often.
fn distant_sounds(time: Res<Time>, state: Res<MatchState>, camera: Query<&Transform, With<WorldCamera>>, mut sounds: EventWriter<PlaySfx>, mut wait: Local<f32>, mut seed: Local<u32>) {
    if state.over() {
        return;
    }
    let Ok(camera) = camera.single() else { return };
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    let mut roll = || {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 8) as f32 / (1u32 << 24) as f32
    };
    // Busier while a round is on, calmer between rounds.
    let resting = state.horde.rest > 0.0;
    *wait = if resting { 16.0 } else { 9.0 } + roll() * 14.0;
    let pick = roll();
    let sfx = if pick < 0.45 {
        Sfx::Moan
    } else if pick < 0.7 {
        Sfx::Creak
    } else if pick < 0.88 {
        Sfx::Clang
    } else {
        Sfx::Growl
    };
    let angle = roll() * std::f32::consts::TAU;
    let at = camera.translation + Vec3::new(angle.cos(), 0.0, angle.sin()) * (30.0 + roll() * 30.0);
    sounds.write(PlaySfx::new(sfx, Some(at)).quiet(0.55 + roll() * 0.25));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_puff_fades_to_nothing_at_its_rim() {
        let image = puff_image();
        let data = image.data.unwrap();
        let alpha = |x: usize, y: usize| data[(y * 64 + x) * 4 + 3];
        assert!(alpha(32, 32) > 200, "solid in the middle");
        assert_eq!(alpha(0, 0), 0, "clear in the corner");
        assert_eq!(alpha(0, 32), 0, "clear at the rim");
    }
}
