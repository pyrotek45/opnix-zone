//! The renderer's side of [`oz_core::lighting`]: every map light is spawned from the map's
//! data, flickers the way its fixture does, comes on at dusk if it is a street lamp, and is
//! budgeted against the camera so only the lights that matter are lit (fading, never
//! popping) and only the nearest key lights cast shadows.

use crate::{ClientSet, settings::Settings, view::WorldCamera};
use bevy::prelude::*;
use oz_core::lighting::{self, Flicker};
use oz_sim::{prelude::*, session::Statics};

/// Most map lights lit at once.
const LIVE: usize = 40;
/// Most map lights casting shadows at once.
const SHADOWED: usize = 2;
/// How often the budget is reworked (seconds).
const REBUDGET: f32 = 0.2;

/// One of the map's own fixtures.
#[derive(Component, Clone, Copy)]
pub(crate) struct Lamp {
    /// Its strength at full.
    pub base: f32,
    pub range: f32,
    pub flicker: Flicker,
    pub seed: u32,
    pub dusk: bool,
    pub key: bool,
    /// What the budget wants of it (0..1) and where it has faded to.
    target: f32,
    level: f32,
    shadows: bool,
}

/// Spawns the map's lights (off; the budget lights them), each with `tag`.
pub(crate) fn spawn_lamps(commands: &mut Commands, lights: &[oz_core::worldgen::MapLight], tag: impl Bundle + Clone) {
    for (i, fixture) in lights.iter().enumerate() {
        let [r, g, b] = lighting::light_colour(fixture.paint);
        commands.spawn((
            MatchEntity,
            tag.clone(),
            Lamp {
                base: fixture.intensity,
                range: fixture.range,
                flicker: fixture.flicker,
                seed: i as u32 * 7919 + 13,
                dusk: fixture.dusk,
                key: fixture.key,
                target: 0.0,
                level: 0.0,
                shadows: false,
            },
            PointLight { color: Color::srgb(r, g, b), intensity: 0.0, range: fixture.range, shadow_maps_enabled: false, ..default() },
            Transform::from_translation(fixture.at),
            Visibility::Hidden,
        ));
    }
}

pub struct LightingPlugin;

impl Plugin for LightingPlugin {
    fn build(&self, app: &mut App) {
        // The menus run before any match (and its state, rules and map) exists.
        let in_match = resource_exists::<MatchState>.and_then(resource_exists::<Rules>).and_then(resource_exists::<Statics>);
        app.add_systems(Update, emitters)
            .add_systems(Update, (light_lamps, flashlight, wet_surfaces, grade_picture).in_set(ClientSet::Present).run_if(in_match));
    }
}

#[allow(clippy::type_complexity)]
fn light_lamps(
    time: Res<Time>,
    state: Res<MatchState>,
    settings: Res<Settings>,
    eyes: Query<&GlobalTransform, With<WorldCamera>>,
    mut lamps: Query<(&mut Lamp, &mut PointLight, &mut Visibility, &Transform)>,
    mut clock: Local<f32>,
    stage: Res<crate::showroom::Stage>,
) {
    // Behind a menu that shows the showroom the town's lamps are out: nobody sees them, and
    // their shadows would still be drawn.
    let resting = *stage != crate::showroom::Stage::Hidden;
    let dt = time.delta_secs().min(0.1);
    let t = time.elapsed_secs();
    let eye = eyes.iter().next().map_or(Vec3::ZERO, |e| e.translation());
    // Street lamps: on as the light goes, off by day.
    let dusk = (1.0 - (state.daylight - 0.35) / 0.2).clamp(0.0, 1.0);
    *clock -= dt;
    if *clock <= 0.0 {
        *clock = REBUDGET;
        let wanted: Vec<_> = lamps.iter().map(|(lamp, _, _, at)| (at.translation, lamp.range, lamp.base * if lamp.key { 1.5 } else { 1.0 } * if lamp.dusk { dusk } else { 1.0 })).collect();
        let picked = lighting::budget(&wanted, eye, LIVE, if settings.shadows { SHADOWED } else { 0 });
        for ((mut lamp, ..), (level, shadows)) in lamps.iter_mut().zip(picked) {
            lamp.target = level;
            lamp.shadows = shadows && lamp.key;
        }
    }
    for (mut lamp, mut light, mut shown, _) in &mut lamps {
        let step = dt * 3.0;
        lamp.level += (lamp.target - lamp.level).clamp(-step, step);
        let on = lamp.level * if lamp.dusk { dusk } else { 1.0 };
        let wanted = if on > 0.001 && !resting { Visibility::Inherited } else { Visibility::Hidden };
        if *shown != wanted {
            *shown = wanted;
        }
        if on <= 0.001 {
            continue;
        }
        light.intensity = lamp.base * on * lamp.flicker.level(t, lamp.seed);
        if light.shadow_maps_enabled != lamp.shadows {
            light.shadow_maps_enabled = lamp.shadows;
        }
    }
}

/// Ambient occlusion for the world camera: soft darkening where surfaces meet.
pub(crate) fn occlusion() -> impl Bundle {
    (
        bevy::pbr::ScreenSpaceAmbientOcclusion {
            quality_level: bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::Low,
            constant_object_thickness: 0.4,
            ..default()
        },
        bevy::core_pipeline::prepass::DepthPrepass,
        bevy::core_pipeline::prepass::NormalPrepass,
    )
}

/// How much brighter than white self-lit things burn with glow on, so lamps, screens and
/// plasma bloom while lit walls (however bright) stay crisp.
const EMISSIVE: f32 = 2.2;

/// With glow on, self-lit paints burn past white so the bloom picks out light sources.
fn emitters(settings: Res<Settings>, art: Option<Res<crate::art::Art>>, mut materials: ResMut<Assets<StandardMaterial>>, mut done: Local<Option<bool>>) {
    let Some(art) = art else { return };
    if *done == Some(settings.glow) {
        return;
    }
    *done = Some(settings.glow);
    let boost = if settings.glow { EMISSIVE } else { 1.0 };
    for (paint, handle) in art.glowing() {
        if let Some(mut material) = materials.get_mut(handle) {
            let [r, g, b] = paint.rgb();
            let c = Color::srgb(r, g, b).to_linear() * boost;
            material.base_color = Color::LinearRgba(LinearRgba { alpha: 1.0, ..c });
        }
    }
    if let Some(mut material) = materials.get_mut(&art.unlit) {
        material.base_color = Color::LinearRgba(LinearRgba::rgb(boost, boost, boost));
    }
}

/// The helmet lamp: on at night when switched on (it also lights dark rooms by day), and
/// eased down when a wall is right in the face so it never blows out to white.
fn flashlight(
    time: Res<Time>,
    state: Res<MatchState>,
    switch: Res<crate::tactical::Lamp>,
    statics: Res<Statics>,
    mut lamps: Query<(&mut SpotLight, &GlobalTransform), With<crate::view::Flashlight>>,
    mut near: Local<f32>,
) {
    let Ok((mut lamp, at)) = lamps.single_mut() else { return };
    let day = state.daylight.clamp(0.0, 1.0);
    let full = if switch.on { 650_000.0 * (1.0 - day) } else { 0.0 };
    let forward = at.forward().as_vec3();
    let hit = statics.0.raycast(at.translation(), forward, 16.0).map_or(16.0, |(d, _)| d);
    // Eased so it breathes rather than snaps as you sweep past doorframes.
    let k = 1.0 - (-time.delta_secs() * 8.0).exp();
    *near += (hit - *near) * k;
    let scale = lighting::torch_scale(*near);
    lamp.intensity = full * scale;
}

/// Rain and damp maps wet the world's surfaces (the surface shader's `strength.w`). Only
/// written when it changes, so the material is not re-uploaded every frame.
fn wet_surfaces(
    state: Res<MatchState>,
    rules: Res<Rules>,
    surfaces: Option<Res<crate::surfaces::Surfaces>>,
    mut materials: ResMut<Assets<crate::surfaces::Textured>>,
    mut last: Local<Option<f32>>,
) {
    let Some(surfaces) = surfaces else { return };
    let wet = lighting::wetness(rules.recipe.layout, state.weather);
    if *last == Some(wet) {
        return;
    }
    if let Some(mut material) = materials.get_mut(&surfaces.material) {
        material.extension.strength.w = wet;
        *last = Some(wet);
    }
}

/// The map's colour grade (and the grain's clock) for the world camera's final pass.
fn grade_picture(time: Res<Time>, state: Option<Res<MatchState>>, rules: Option<Res<Rules>>, mut cameras: Query<&mut crate::retro::Retro, With<WorldCamera>>) {
    // The menus run before any match exists: nothing to grade yet.
    let (Some(state), Some(rules)) = (state, rules) else { return };
    let grade = lighting::grade(rules.recipe.layout, state.daylight, state.weather);
    for mut retro in &mut cameras {
        retro.shadows = Vec3::from(grade.shadows);
        retro.highlights = Vec3::from(grade.highlights);
        retro.saturation = grade.saturation;
        retro.contrast = grade.contrast;
        retro.grain = grade.grain;
        retro.time = time.elapsed_secs() % 1000.0;
    }
}
