//! The light on everything, for as little as it can be had.
//!
//! Bevy's own shader can do glass, clear coats and brushed metal, and asks every pixel about all
//! of them. Nothing here is made of those, and on a small graphics card the light is most of a
//! frame. So `lean.wesl` works out what is left, the same to look at, and takes the place of
//! Bevy's under every `StandardMaterial` ([`LeanPlugin`]) and under [`crate::surfaces`].
//! A material of one's own imports `oz_engine::lean::painted` for its light.
//!
//! A lamp's `radius` is how soft its middle is: nothing nearer than that gets much brighter.
//! One below nothing ([`GLEAM`]) is for a lamp whose light is in an irradiance volume already: it then
//! gives no more than its highlight, and costs next to nothing on what is dull.
//!
//! A picture of bumps needs no tangents on the mesh.
//!
//! What it leaves out: roughness and occlusion pictures on a `StandardMaterial`,
//! transmission, clear coat, anisotropy and light maps. Irradiance volumes it has, and of an
//! `EnvironmentMapLight` on the eye what shiny things mirror (never what it gives to dull ones).

use bevy::{light::ShadowFilteringMethod, prelude::*, shader::load_shader_library};

/// Where Bevy keeps the shader of every `StandardMaterial`.
const STANDARD: &str = "embedded://bevy_pbr/render/pbr.wesl";

/// The alpha of a mesh's corner (`Mesh::ATTRIBUTE_COLOR`) that says what it is made of there, in place
/// of the material: so a thing of wood, metal and plastic is one mesh, and drawn in one go. `rough`
/// is held between 0.05 and 0.95. `pictured`: the material's picture is meant for it too. All corners
/// of a triangle say the same. For materials nobody sees through; an alpha of 0 to 1 is what it always was.
pub fn finish(rough: f32, metallic: f32, pictured: bool) -> f32 {
    2.0 + (metallic.clamp(0.0, 1.0) * 15.0).round() + rough.clamp(0.05, 0.95) + if pictured { 16.0 } else { 0.0 }
}

/// The `radius` of a lamp that only shows in what is shiny.
pub const GLEAM: f32 = -0.05;

pub struct LeanPlugin;

impl Plugin for LeanPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "lean.wesl");
        app.add_systems(PreUpdate, take_the_place.after(bevy::asset::AssetTrackingSystems).run_if(run_once_there)).add_systems(PostUpdate, soften);
    }
}

/// Bevy's own shader has just come in, and nothing has been drawn with it yet.
fn run_once_there(assets: Res<AssetServer>, mut shader: Local<Option<Handle<Shader>>>, mut done: Local<bool>) -> bool {
    let there = !*done && assets.is_loaded(shader.get_or_insert_with(|| assets.load(STANDARD)));
    *done |= there;
    there
}

fn take_the_place(assets: Res<AssetServer>, mut shaders: ResMut<Assets<Shader>>) {
    let place = assets.load::<Shader>(STANDARD);
    if shaders.insert(&place, Shader::from_wesl(include_str!("standard.wesl"), STANDARD)).is_err() {
        warn!("the lean light could not take the place of Bevy's own");
    }
}

/// The edges of shadows: softened by many looks where there is time for it, by one where not.
fn soften(mut commands: Commands, worth: Option<Res<crate::pace::Worth>>, cameras: Query<(Entity, Option<&ShadowFilteringMethod>), With<Camera3d>>) {
    let want = if worth.is_some_and(|w| w.level < 2) { ShadowFilteringMethod::Hardware2x2 } else { ShadowFilteringMethod::Gaussian };
    for (e, now) in &cameras {
        if now != Some(&want) {
            commands.entity(e).insert(want);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `standard.wesl` reads it.
    #[test]
    fn a_corner_says_what_it_is_made_of() {
        for (rough, metallic, pictured) in [(0.85, 0.0, false), (0.3, 0.92, false), (0.5, 0.0, true), (1.0, 1.0, true), (0.0, 0.0, false)] {
            let said = finish(rough, metallic, pictured) - 2.0;
            assert!(said + 2.0 > 1.5);
            assert_eq!(said >= 16.0, pictured);
            assert!(((said % 16.0).floor() / 15.0 - metallic).abs() < 0.04);
            assert!((said.fract() - rough).abs() < 0.051);
        }
    }
}
