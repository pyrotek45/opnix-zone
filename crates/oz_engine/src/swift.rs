//! Bevy's own light, without the work nobody sees.
//!
//! Every lit surface in every game goes through one function of Bevy's, `apply_pbr_lighting`:
//! `StandardMaterial` and every material that extends it. It looks up the shadow of a lamp before it
//! asks whether the lamp reaches, and works out the highlight of a sun that is behind the wall. This
//! puts another in its place that comes to the same picture ([`Light::Swift`], for every quality),
//! or a plainer and quicker one ([`Light::Short`], for computers with hardly a graphics card).
//!
//! Unlike [`crate::lean`], which draws less, this keeps everything a `StandardMaterial` can have:
//! normal and roughness pictures, skies that light the scene, baked light, occlusion. What few
//! things have (clear coats, glass, brushed metal, light maps) still goes through Bevy's own.
//!
//! What it knows nothing of, because no game has it: rectangular lights, pictures thrown by a lamp,
//! contact shadows. A game that wants one of those sets [`Light::Whole`].
//!
//! It is done on the text of Bevy's shader. Should a new Bevy have changed that, nothing is put in
//! place, a warning says so, and all that is lost is speed; the tests here say so sooner.

use bevy::{post_process::bloom::Bloom, prelude::*, shader::{Shader, Source}};

/// Where Bevy keeps what every lit surface is drawn with.
const LIGHTING: &str = "embedded://bevy_pbr/render/pbr_functions.wesl";
const LIT_BY: &str = "@if(!PREPASS_FRAGMENT)\nfn apply_pbr_lighting(";

/// The materials that still need all of it.
const WHOLE: &str = "STANDARD_MATERIAL_CLEARCOAT || STANDARD_MATERIAL_ANISOTROPY || STANDARD_MATERIAL_DIFFUSE_TRANSMISSION || STANDARD_MATERIAL_SPECULAR_TRANSMISSION || LIGHTMAP || SCREEN_SPACE_REFLECTIONS || ATMOSPHERE";

/// Fog is brighter toward the sun, unless something shades it. Bevy looks that up for every pixel,
/// in a second reading of the shadow map; only where the sun shows in the fog does it matter.
const FOG_SHADE: &str = "if ((light.flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {\n                shadow = shadows::fetch_directional_shadow(i, fragment_world_position_vec4";
const FOG_SHADE_SEEN: &str = "if ((light.flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u && dot(scattering_contribution * fog_params.directional_light_color.rgb, vec3<f32>(1.0)) > 0.002) {\n                shadow = shadows::fetch_directional_shadow(i, fragment_world_position_vec4";

/// How the light on things is worked out. Change it whenever; what is drawn with it is made anew.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Light {
    /// As Bevy does it, to compare with.
    Whole,
    /// The same picture for less work.
    #[default]
    Swift,
    /// No shadows, and highlights only on what is smooth: about half the work again.
    Short,
}

/// The soft shine around what glows, for less: made of a third fewer lines, which nobody can tell
/// from more of them, for it is all blur.
pub fn glow(strength: f32) -> Bloom {
    Bloom { intensity: strength, max_mip_dimension: 360, ..Bloom::NATURAL }
}

/// Bevy's shader with that light in it. None if it is not the shader this was made for.
fn with_light(bevys: &str, light: Light) -> Option<String> {
    if bevys.matches(LIT_BY).count() != 1 || bevys.matches(FOG_SHADE).count() != 1 {
        return None;
    }
    let (keep, own) = match light {
        Light::Whole => return Some(bevys.to_owned()),
        Light::Swift => (format!("@if(!PREPASS_FRAGMENT && ({WHOLE}))\nfn apply_pbr_lighting("), include_str!("swift.wesl").replace("OZ_WHOLE_LIGHT", WHOLE)),
        Light::Short => ("@if(!PREPASS_FRAGMENT)\nfn apply_whole_lighting(".to_owned(), include_str!("short.wesl").to_owned()),
    };
    Some(bevys.replace(LIT_BY, &keep).replace(FOG_SHADE, FOG_SHADE_SEEN) + &own)
}

/// Bevy's own, once it has been loaded, and what stands in its place.
#[derive(Default)]
struct Placed {
    shader: Option<(Handle<Shader>, Source)>,
    now: Light,
    done: bool,
}

fn put_in_place(light: Res<Light>, server: Res<AssetServer>, mut shaders: ResMut<Assets<Shader>>, mut placed: Local<Placed>, mut asked: Local<Option<Handle<Shader>>>) {
    if placed.done && placed.now == *light {
        return;
    }
    if placed.shader.is_none() {
        let handle = asked.get_or_insert_with(|| server.load(LIGHTING));
        let Some(shader) = shaders.get(&*handle) else { return };
        placed.shader = Some((handle.clone(), shader.source.clone()));
    }
    (placed.done, placed.now) = (true, *light);
    let Some((handle, bevys)) = &placed.shader else { return };
    match (with_light(bevys.as_str(), *light), shaders.get_mut(handle)) {
        (Some(new), Some(mut shader)) => shader.source = Source::Wesl(new.into()),
        _ => warn!("the light stays as Bevy has it: {LIGHTING} is not what it was"),
    }
}

/// For every game that is drawn with `StandardMaterial`, or with something that extends it.
/// (`OPNIX_LIGHT=whole` keeps Bevy's own, to compare pictures and times.)
pub struct SwiftPlugin;

impl Plugin for SwiftPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("OPNIX_LIGHT").is_ok_and(|l| l == "whole") {
            return;
        }
        app.init_resource::<Light>().add_systems(PreUpdate, put_in_place.after(bevy::asset::AssetTrackingSystems));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cargo knows where it put it.
    fn pbr_functions() -> std::path::PathBuf {
        let ask = |words: &[&str]| {
            let told = std::process::Command::new(env!("CARGO")).args(words).output().expect("cargo");
            String::from_utf8_lossy(&told.stdout).into_owned()
        };
        // (Only for this kind of computer: what others need may never have been downloaded.)
        let about = ask(&["-vV"]);
        let host = about.lines().find_map(|line| line.strip_prefix("host: ")).expect("cargo says where it runs");
        let told = ask(&["metadata", "--format-version", "1", "--offline", "--filter-platform", host]);
        let end = told.split("\"manifest_path\":\"").filter_map(|s| s.split('"').next()).find(|p| p.contains("bevy_pbr-")).expect("bevy_pbr");
        std::path::Path::new(end).with_file_name("src").join("render/pbr_functions.wesl")
    }

    #[test]
    fn bevys_light_is_still_the_one_this_was_made_for() {
        let bevys = std::fs::read_to_string(pbr_functions()).expect("Bevy's shader");
        for light in [Light::Swift, Light::Short] {
            let new = with_light(&bevys, light).expect("Bevy's lighting has changed: look at swift.wesl again");
            assert!(new.contains(FOG_SHADE_SEEN) && !new.contains("OZ_WHOLE_LIGHT"));
        }
        assert_eq!(with_light("something else", Light::Swift), None);
    }
}
