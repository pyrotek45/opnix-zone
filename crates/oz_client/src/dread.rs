//! Horde atmosphere: the things that make the dark feel occupied without getting in the way.
//!
//! * **Ground mist**: big, faint, slow particles breathed out low over open ground around you,
//!   fading in and out so nothing ever pops. Never thick enough to block aim.
//! * **Motes**: embers rising off the foundry, spores in the fen, dust over the dunes,
//!   floating through the light round the camera.
//! * **Distant sounds**: every so often, far off in the dark, a husk moans, metal creaks or
//!   something heavy drops. Quiet, spaced out, and never on top of you.
//!
//! The fog colour and depth for each horde map live in `scene::day_night`.

use crate::{ClientSet, art::Art, fx::PlaySfx, view::WorldCamera};
use bevy::{pbr::NotShadowCaster, prelude::*};
use oz_core::{synth::Sfx, worldgen::Layout};
use oz_sim::prelude::*;

/// Mist puffs breathed per second, and how far from the camera they may appear.
const MIST_RATE: f32 = 14.0;
const MIST_REACH: f32 = 30.0;
const MOTES: usize = 140;
const MOTE_REACH: f32 = 14.0;

#[derive(Component)]
struct Mote {
    velocity: Vec3,
    phase: f32,
}

pub struct DreadPlugin;

impl Plugin for DreadPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MatchPhase::Active), dress.after(crate::scene::BuildScene).run_if(oz_sim::zombies::horde))
            .add_systems(Update, (breathe_mist, drift_motes, distant_sounds).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)).run_if(oz_sim::zombies::horde));
    }
}

/// What each horde map's air carries: (mist tint, mist strength, mote paint, motes rise?).
pub fn air(layout: Layout) -> (Vec3, f32, Paint, bool) {
    match layout {
        Layout::Blackfen => (Vec3::new(0.55, 0.68, 0.6), 0.2, Paint::Aether, false),
        Layout::Necropolis => (Vec3::new(0.78, 0.66, 0.5), 0.16, Paint::Bone, false),
        Layout::Hospital => (Vec3::new(0.62, 0.68, 0.64), 0.2, Paint::Bone, false),
        Layout::Isle => (Vec3::new(0.52, 0.66, 0.62), 0.22, Paint::Green, true),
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
        Layout::Hospital => (Vec3::new(0.055, 0.065, 0.065), 9.0, 60.0),
        Layout::Isle => (Vec3::new(0.04, 0.07, 0.075), 12.0, 78.0),
        _ => (Vec3::new(0.075, 0.045, 0.04), 13.0, 76.0),
    }
}

fn dress(mut commands: Commands, map: Res<Map>, rules: Res<Rules>, art: Res<Art>) {
    let Some(layout) = map.horde.as_deref() else { return };
    let (_, _, mote_paint, _) = air(rules.recipe.layout);
    let mut rng = Rng::new(rules.recipe.seed ^ 0xd2ead);
    let spawn = map.spawn;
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

/// Breathes faint mist puffs over open ground near the camera, tinted for the map. The puffs
/// fade in, drift and fade out on their own in the particle pool.
fn breathe_mist(time: Res<Time>, map: Res<Map>, rules: Res<Rules>, camera: Query<&Transform, With<WorldCamera>>, mut sparks: ResMut<crate::particles::Sparks>, mut carry: Local<(f32, u32)>) {
    let Ok(camera) = camera.single() else { return };
    let Some(layout) = map.horde.as_deref() else { return };
    let (tint, strength, _, _) = air(rules.recipe.layout);
    let mut emitter = oz_core::particles::preset::MIST;
    let alpha = strength * 0.85;
    emitter.color = ([tint.x, tint.y, tint.z, alpha], [tint.x, tint.y, tint.z, 0.0]);
    carry.0 += time.delta_secs().min(0.1) * MIST_RATE;
    let (ref mut owed, ref mut seed) = *carry;
    if *seed == 0 {
        *seed = rules.recipe.seed as u32 | 1;
    }
    let mut roll = || {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        (*seed >> 8) as f32 / (1u32 << 24) as f32
    };
    while *owed >= 1.0 {
        *owed -= 1.0;
        let angle = roll() * std::f32::consts::TAU;
        let reach = 4.0 + roll().sqrt() * (MIST_REACH - 4.0);
        let at = Vec2::new(camera.translation.x + angle.cos() * reach, camera.translation.z + angle.sin() * reach);
        // Only over open ground: never perched on walls, roofs or the pyramid's steps.
        let floor = map.height(at.x, at.y);
        if floor > layout.ground + 0.5 {
            continue;
        }
        let y = floor.max(layout.ground) + 0.2 + roll() * 0.8;
        sparks.0.burst(&emitter, Vec3::new(at.x, y, at.y), Vec3::Y, 1.0, None);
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
