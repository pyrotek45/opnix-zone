//! Horde atmosphere: the things that make the dark feel occupied without getting in the way.
//!
//! * **Ground mist**: big, faint, slow particles breathed out low over open ground around you,
//!   fading in and out so nothing ever pops. Never thick enough to block aim.
//! * **Motes**: embers rising off the foundry, spores in the fen, dust over the dunes,
//!   leaves and snow coming down,
//!   floating through the light round the camera.
//! * **Distant sounds**: every so often, far off in the dark, a husk moans, metal creaks or
//!   something heavy drops. Quiet, spaced out, and never on top of you.
//!
//! The fog colour and depth for each horde map live in `oz_core::lighting::murk`.

use crate::{ClientSet, art::Art, fx::PlaySfx, view::WorldCamera};
use bevy::{light::NotShadowCaster, prelude::*};
use oz_core::{synth::Sfx, worldgen::Layout};
use oz_sim::prelude::*;

/// Mist puffs breathed per second, and how far from the camera they may appear.
const MIST_RATE: f32 = 14.0;
const MIST_REACH: f32 = 30.0;
/// How many motes there are round the camera, and how far off.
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

/// Which way the motes in the air go.
#[derive(Clone, Copy, PartialEq)]
pub enum Drift {
    /// Up, as sparks do.
    Rise,
    /// Nowhere in particular, as dust does.
    Hang,
    /// Down, out of the sky only: snow, leaves. How fast, in metres a second.
    Fall { speed: f32 },
}

/// What a horde map's air carries.
pub struct Air {
    pub mist: Vec3,
    pub mist_strength: f32,
    pub mote: Paint,
    /// How long and wide the largest is, and how thick, in metres.
    pub mote_size: Vec2,
    pub drift: Drift,
}

/// What each horde map's air carries.
pub fn air(layout: Layout) -> Air {
    /// Specks: dust, spores, sparks.
    const SPECK: Vec2 = Vec2::splat(0.035);
    let of = |mist: [f32; 3], mist_strength: f32, mote: Paint, drift: Drift| Air { mist: mist.into(), mist_strength, mote, mote_size: SPECK, drift };
    match layout {
        Layout::Blackfen => of([0.55, 0.68, 0.6], 0.2, Paint::Aether, Drift::Hang),
        Layout::Necropolis => of([0.78, 0.66, 0.5], 0.16, Paint::Bone, Drift::Hang),
        Layout::Hospital => of([0.62, 0.68, 0.64], 0.2, Paint::Bone, Drift::Hang),
        Layout::HollowFair => Air { mote_size: Vec2::new(0.11, 0.012), ..of([0.58, 0.5, 0.62], 0.14, Paint::Amber, Drift::Fall { speed: 0.7 }) },
        Layout::WhiteoutLodge => Air { mote_size: Vec2::splat(0.055), ..of([0.78, 0.86, 1.0], 0.24, Paint::White, Drift::Fall { speed: 1.6 }) },
        Layout::Isle => of([0.52, 0.66, 0.62], 0.22, Paint::Green, Drift::Rise),
        _ => of([0.5, 0.44, 0.42], 0.15, Paint::Spark, Drift::Rise),
    }
}

fn dress(mut commands: Commands, map: Res<Map>, rules: Res<Rules>, art: Res<Art>) {
    let Some(layout) = map.horde.as_deref() else { return };
    let air = air(rules.recipe.layout);
    let mut rng = Rng::new(rules.recipe.seed ^ 0xd2ead);
    let spawn = map.spawn;
    for _ in 0..MOTES {
        let at = Vec3::new(spawn.x + rng.range(-MOTE_REACH, MOTE_REACH), layout.ground + rng.range(0.2, 6.0), spawn.y + rng.range(-MOTE_REACH, MOTE_REACH));
        commands.spawn((
            MatchEntity,
            Mote { velocity: Vec3::new(rng.range(-0.2, 0.2), rng.range(0.15, 0.5), rng.range(-0.2, 0.2)), phase: rng.range(0.0, 10.0) },
            Mesh3d(art.primitive(Shape::Cube)),
            MeshMaterial3d(art.paint(air.mote)),
            Transform::from_translation(at).with_scale(air.mote_size.xyx() * rng.range(0.5, 1.0)),
            Visibility::Inherited,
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
    let Air { mist: tint, mist_strength: strength, .. } = air(rules.recipe.layout);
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

fn drift_motes(time: Res<Time>, rules: Res<Rules>, map: Res<Map>, camera: Query<&Transform, (With<WorldCamera>, Without<Mote>)>, mut motes: Query<(&mut Transform, &mut Mote, &mut Visibility)>) {
    let Ok(camera) = camera.single() else { return };
    let Some(layout) = map.horde.as_deref() else { return };
    let drift = air(rules.recipe.layout).drift;
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    for (mut transform, mut mote, mut visibility) in &mut motes {
        mote.phase += dt;
        let sway = Vec3::new((t * 0.7 + mote.phase).sin(), 0.0, (t * 0.5 + mote.phase * 1.3).cos()) * 0.25;
        let climb = match drift {
            Drift::Rise => mote.velocity.y,
            Drift::Hang => mote.velocity.y * 0.15 * (t * 0.3 + mote.phase).sin(),
            Drift::Fall { speed } => {
                // (It turns over as it comes down, and none gets in under a roof.)
                transform.rotation = Quat::from_euler(EulerRot::XYZ, (t * 1.3 + mote.phase).sin(), mote.phase, (t * 0.9 + mote.phase * 2.0).cos());
                let p = transform.translation.xz();
                visibility.set_if_neq(if layout.zones.iter().any(|z| z.roofed(p)) { Visibility::Hidden } else { Visibility::Inherited });
                -speed * (0.7 + mote.velocity.y)
            }
        };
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
fn distant_sounds(time: Res<Time>, state: Res<MatchState>, camera: Query<&Transform, With<WorldCamera>>, mut sounds: MessageWriter<PlaySfx>, mut wait: Local<f32>, mut seed: Local<u32>) {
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
