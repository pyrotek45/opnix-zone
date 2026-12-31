//! The sky of the open maps and the sea round every map: what they are drawn with (`sky.wesl`)
//! and how both follow the hour and the weather.
//!
//! The sky is one triangle behind everything. Its clouds are cut out of a noise picture at a
//! height above the ground, so they pass overhead when you fly and never run out; below the
//! horizon it draws the sea on to where the haze takes it. The horde maps keep their own painted
//! night sky (see `scene` and `dread`), but the sea is this one there too.

#![allow(dead_code)] // The `AsBindGroup` derive emits helpers that are never called.

use bevy::{
    asset::{RenderAssetUsages, load_internal_asset, uuid_handle},
    camera::visibility::NoFrustumCulling,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat},
    shader::ShaderRef,
};
use oz_core::{texture::downsample, worldgen::World as GameMap};
use oz_sim::prelude::MatchEntity;

const SKY_SHADER: Handle<Shader> = uuid_handle!("5b7d2c1e-93a4-4f60-8a1d-2e6c70b9f3d5");
/// How high the clouds' undersides hang: above everything that flies.
pub const CLOUD_HEIGHT: f32 = 430.0;
/// Dots along a side of the noise picture, and metres of water at which the sea is as dark as it gets.
const NOISE: usize = 256;
const DEEPEST: f32 = 7.0;

/// What the shader needs to know (see `Heavens` in `sky.wesl`).
#[derive(ShaderType, Clone, Copy, Debug, Default, Reflect)]
pub struct Heavens {
    pub zenith: Vec4,
    pub horizon: Vec4,
    pub water: Vec4,
    pub light: Vec4,
    pub shade: Vec4,
    pub sun: Vec4,
}

macro_rules! heavenly {
    ($(#[$doc:meta])* $name:ident, $entry:literal, $vertex:expr) => {
        $(#[$doc])*
        #[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
        pub struct $name {
            #[uniform(0)]
            pub heavens: Heavens,
            #[texture(1)]
            #[sampler(2)]
            pub clouds: Handle<Image>,
            #[texture(3)]
            #[sampler(4)]
            pub depths: Handle<Image>,
        }

        impl Material for $name {
            fn vertex_shader() -> ShaderRef {
                if $vertex { SKY_SHADER.into() } else { ShaderRef::Default }
            }

            fn fragment_shader() -> ShaderRef {
                SKY_SHADER.into()
            }

            fn enable_prepass() -> bool {
                !$vertex
            }

            fn enable_shadows() -> bool {
                false
            }

            fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
                if $vertex {
                    descriptor.vertex.entry_point = Some("dome_vertex".into());
                    descriptor.vertex.buffers = vec![layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?];
                }
                // (The prepass only wants the shape of it.)
                if let Some(fragment) = &mut descriptor.fragment && fragment.shader == SKY_SHADER {
                    fragment.entry_point = Some($entry.into());
                }
                Ok(())
            }
        }
    };
}

heavenly!(/// The sky, behind everything.
    Dome, "dome_fragment", true);
heavenly!(/// The sea's surface.
    Sea, "sea_fragment", false);

/// The two materials of the map being played.
#[derive(Resource)]
pub struct Firmament {
    dome: Handle<Dome>,
    sea: Handle<Sea>,
}

/// The noise picture, made once.
#[derive(Resource)]
struct CloudNoise(Handle<Image>);

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SKY_SHADER, "sky.wesl", Shader::from_wesl);
        app.add_plugins((MaterialPlugin::<Dome>::default(), MaterialPlugin::<Sea>::default())).add_systems(PreStartup, |mut commands: Commands, mut images: ResMut<Assets<Image>>| {
            commands.insert_resource(CloudNoise(images.add(noise_image())));
        });
    }
}

/// Value noise on a lattice `n` across that joins up with itself at the edges, 0 to 1.
fn joined(seed: u32, x: f32, y: f32, n: i32) -> f32 {
    let hash = |x: i32, y: i32| {
        let (x, y) = (x.rem_euclid(n) as u32, y.rem_euclid(n) as u32);
        let mut h = seed.wrapping_mul(0x9e37_79b9) ^ x.wrapping_mul(0x85eb_ca6b) ^ y.wrapping_mul(0xc2b2_ae35);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        (h ^ (h >> 15)) as f32 / u32::MAX as f32
    };
    let (x, y) = (x * n as f32, y * n as f32);
    let (i, j) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(x - i), ease(y - j));
    let (i, j) = (i as i32, j as i32);
    let top = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * u;
    let low = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * u;
    top + (low - top) * v
}

/// Round heaps: how near the nearest of the points strewn about is, one to a square of a lattice
/// `n` across, 0 to 1 (1 on a point).
fn heaps(seed: u32, x: f32, y: f32, n: i32) -> f32 {
    let (x, y) = (x * n as f32, y * n as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let mut near = 9.0f32;
    for (a, b) in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))) {
        let (p, q) = ((i + a) as f32 / n as f32, (j + b) as f32 / n as f32);
        let (dx, dy) = (joined(seed, p, q, n), joined(seed ^ 0x5bd1, p, q, n));
        near = near.min(Vec2::new((i + a) as f32 + dx - x, (j + b) as f32 + dy - y).length());
    }
    (1.0 - near).max(0.0)
}

/// Red: big heaps of cloud. Green: small ones. Blue and alpha: smooth swell. It repeats without a seam.
fn noise_image() -> Image {
    let sum = |seed: u32, x: f32, y: f32, n: i32, octaves: i32| (0..octaves).map(|o| joined(seed + o as u32, x, y, n << o) / (1 << o) as f32).sum::<f32>() / (2.0 - 1.0 / (1 << (octaves - 1)) as f32);
    let rows = oz_core::spread::spread(NOISE, |v| {
        (0..NOISE).map(|u| {
            let (x, y) = (u as f32 / NOISE as f32, v as f32 / NOISE as f32);
            let billow = |seed: u32, n: i32| heaps(seed, x, y, n) * 0.55 + heaps(seed ^ 7, x, y, n * 2) * 0.29 + heaps(seed ^ 9, x, y, n * 4) * 0.16;
            let big = sum(3, x, y, 4, 4) * 0.55 + billow(11, 6) * 0.62;
            let small = billow(23, 9) * 0.9 + sum(31, x, y, 16, 3) * 0.3;
            [big, small, sum(41, x, y, 7, 4), sum(53, x, y, 7, 4)].map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
        }).collect::<Vec<[u8; 4]>>()
    });
    let mut level = rows.concat();
    // (Every kind of it from nothing to all there is, so the shader's thresholds mean something.)
    for k in 0..4 {
        let (low, high) = level.iter().fold((255u8, 0u8), |(l, h), p| (l.min(p[k]), h.max(p[k])));
        level.iter_mut().for_each(|p| p[k] = ((p[k] - low) as f32 / (high - low).max(1) as f32 * 255.0) as u8);
    }
    let levels = NOISE.trailing_zeros() + 1;
    let mut data: Vec<u8> = level.iter().flatten().copied().collect();
    let mut size = NOISE;
    while size > 1 {
        level = downsample(&level, size, false);
        size /= 2;
        data.extend(level.iter().flatten());
    }
    let mut image = Image::new(Extent3d { width: NOISE as u32, height: NOISE as u32, depth_or_array_layers: 1 }, TextureDimension::D2, vec![0; NOISE * NOISE * 4], TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    // (`Image::new` checks the top level alone; the smaller ones follow it.)
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// How deep the water is over the whole map (0: dry, 255: as deep as matters), for its colour and
/// surf, and how much of the open sea's surf it has.
fn depth_image(map: &GameMap) -> Image {
    let half = map.recipe.half_extent;
    let size = ((half * 2.0 / 1.5) as usize).clamp(64, 1024);
    let data = oz_core::spread::spread(size, |v| {
        (0..size).flat_map(|u| {
            let at = |k: usize| (k as f32 + 0.5) / size as f32 * 2.0 * half - half;
            [((map.water - map.height(at(u), at(v))) / DEEPEST * 255.0).clamp(0.0, 255.0) as u8, (map.surf(at(u), at(v)) * 255.0) as u8]
        }).collect::<Vec<u8>>()
    }).concat();
    let mut image = Image::new(Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rg8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::linear();
    image
}

/// Puts the sea in, and over an open map the sky.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Heights<'w> {
    noise: Res<'w, CloudNoise>,
    domes: ResMut<'w, Assets<Dome>>,
    seas: ResMut<'w, Assets<Sea>>,
}

impl Heights<'_> {
    pub fn build(&mut self, commands: &mut Commands, map: &GameMap, slab: Handle<Mesh>, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>) {
        let (clouds, depths, heavens) = (self.noise.0.clone(), images.add(depth_image(map)), Heavens::default());
        let sea = self.seas.add(Sea { heavens, clouds: clouds.clone(), depths: depths.clone() });
        let dome = self.domes.add(Dome { heavens, clouds, depths });
        let extent = map.recipe.half_extent * 2.0 + 900.0;
        commands.spawn((
            MatchEntity,
            Name::new("sea"),
            Mesh3d(slab),
            MeshMaterial3d(sea.clone()),
            Transform::from_xyz(0.0, map.water - 0.1, 0.0).with_scale(Vec3::new(extent, 0.2, extent)),
            NotShadowCaster,
            NotShadowReceiver,
        ));
        if map.horde.is_none() {
            let cover = Mesh::new(PrimitiveTopology::TriangleList, crate::art::fixed_usage()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-1.0f32, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]]);
            commands.spawn((MatchEntity, Name::new("sky"), Mesh3d(meshes.add(cover)), MeshMaterial3d(dome.clone()), Transform::IDENTITY, NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
        }
        commands.insert_resource(Firmament { dome, sea });
    }

    /// The hour or the weather has changed.
    pub fn paint(&mut self, firmament: &Firmament, heavens: Heavens) {
        if let Some(mut dome) = self.domes.get_mut(&firmament.dome) {
            dome.heavens = heavens;
        }
        if let Some(mut sea) = self.seas.get_mut(&firmament.sea) {
            sea.heavens = heavens;
        }
    }
}

/// The colours of a map's sky and sea at `day` (0 night, 1 noon), `grey` weather (0 clear, 1 rain).
pub fn heavens(look: &oz_core::worldgen::BiomeLook, map: &GameMap, day: f32, grey: f32, sun: Vec3) -> Heavens {
    let linear = |c: [f32; 3]| Vec3::from_array(Color::srgb_from_array(c).to_linear().to_f32_array_no_alpha());
    let dim = |c: Vec3| c.lerp(Vec3::splat(c.dot(Vec3::new(0.3, 0.5, 0.2)) * 0.72 + 0.03), grey * 0.85);
    // (A map's own sky, a good deal bluer overhead: from the air there is nothing but it.)
    let noon = dim(linear(look.zenith).lerp(Vec3::new(0.06, 0.24, 0.68), 0.72));
    let band = dim(linear(look.horizon).lerp(Vec3::new(0.52, 0.64, 0.74), 0.55));
    let (lit, under) = (Vec3::new(2.3, 2.2, 2.05).lerp(Vec3::new(0.52, 0.55, 0.60), grey), Vec3::new(0.52, 0.60, 0.74).lerp(Vec3::new(0.15, 0.17, 0.20), grey));
    let at = |night: Vec3, noon: Vec3| night.lerp(noon, day);
    Heavens {
        zenith: at(Vec3::new(0.0022, 0.0048, 0.016), noon).extend(0.30 + 0.62 * grey),
        horizon: at(Vec3::new(0.010, 0.018, 0.040), band).extend(day),
        water: (at(Vec3::new(0.0016, 0.0055, 0.011), dim(linear(look.water)) * 0.85) + Vec3::from(map.recipe.layout.water_glow())).extend(map.water),
        light: at(Vec3::new(0.040, 0.052, 0.085), lit).extend(grey),
        shade: at(Vec3::new(0.006, 0.009, 0.018), under).extend(map.recipe.half_extent),
        sun: sun.normalize().extend(map.water + CLOUD_HEIGHT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_noise_joins_up_and_has_every_mip() {
        for k in 0..40 {
            let t = k as f32 / 40.0;
            assert!((joined(3, 0.0, t, 4) - joined(3, 1.0, t, 4)).abs() < 1e-4 && (heaps(3, t, 0.0, 6) - heaps(3, t, 1.0, 6)).abs() < 1e-3);
        }
        let image = noise_image();
        let whole: usize = (0..=NOISE.trailing_zeros()).map(|l| (NOISE >> l) * (NOISE >> l) * 4).sum();
        assert_eq!(image.data.expect("made here").len(), whole);
    }
}
