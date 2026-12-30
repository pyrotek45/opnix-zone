//! Textured surfaces: every [`oz_core::texture::Surface`] baked into two texture arrays
//! (colour detail and normals, with mipmaps) and drawn by one material.
//!
//! The static world is still vertex-coloured and merged into a few big meshes. Each vertex
//! also carries its surface in its first UV channel (`x` = array layer, `y` = tiles per
//! metre, see [`surface_uv`]); the shader (`surfaces.wesl`) projects that layer onto the
//! geometry in world space from all three axes and blends by the normal, so boxes, hulls
//! and terrain need no unwrapping. The paint stays the colour, the texture adds the
//! brickwork, the rust and the relief. Layer 0 is plain: no texture.

#![allow(dead_code)] // The `AsBindGroup` derive emits helpers that are never called.

use bevy::{
    asset::{RenderAssetUsages, load_internal_asset, uuid_handle},
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    shader::ShaderRef,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};
use oz_core::{
    model::Paint,
    texture::{SIZE, Surface, downsample, generate},
};

const SURFACES_SHADER: Handle<Shader> = uuid_handle!("0f1e8f2a-4c1b-4d7e-9a36-7b2c5e9d1a44");

/// The textured world material: the standard PBR material plus the surface arrays.
pub type Textured = ExtendedMaterial<StandardMaterial, SurfaceMaps>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct SurfaceMaps {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub detail: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    pub normal: Handle<Image>,
    /// x: how strongly the colour detail shows (0..1), y: relief strength, z: how far (m)
    /// the detail stays at full strength before fading toward the plain paint.
    #[uniform(104)]
    pub strength: Vec4,
}

impl MaterialExtension for SurfaceMaps {
    fn fragment_shader() -> ShaderRef {
        SURFACES_SHADER.into()
    }
}

/// The world material, for anything static built from painted parts.
#[derive(Resource)]
pub struct Surfaces {
    pub material: Handle<Textured>,
}

/// UV that selects `paint`'s surface for a vertex (see the module docs).
pub fn surface_uv(paint: Paint) -> [f32; 2] {
    let surface = paint.surface();
    [surface.layer() as f32, 1.0 / surface.tile()]
}

/// UV for a terrain vertex: rippled sand in the desert, earth everywhere else.
pub fn ground_uv(layout: oz_core::worldgen::Layout) -> [f32; 2] {
    let surface = if layout == oz_core::worldgen::Layout::Necropolis { Surface::Sand } else { Surface::Ground };
    [surface.layer() as f32, 1.0 / surface.tile()]
}

pub struct SurfacesPlugin;

impl Plugin for SurfacesPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SURFACES_SHADER, "surfaces.wesl", Shader::from_wesl);
        app.add_plugins(MaterialPlugin::<Textured>::default()).add_systems(PreStartup, setup_surfaces);
    }
}

/// Every surface's maps, all mip levels, in one texture array (layer-major, as wgpu wants).
fn array_image(maps: &[Vec<[u8; 4]>], normals: bool) -> Image {
    let levels = SIZE.trailing_zeros() + 1;
    let mut data = Vec::new();
    let many = oz_shell::card::layers(maps.len());
    for layer in maps.iter().chain(std::iter::repeat_n(&maps[0], many - maps.len())) {
        let mut level = layer.clone();
        let mut size = SIZE;
        for _ in 0..levels {
            data.extend(level.iter().flatten());
            if size > 1 {
                level = downsample(&level, size, normals);
                size /= 2;
            }
        }
    }
    let mut image = Image::new(
        Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: many as u32 },
        TextureDimension::D2,
        vec![0; SIZE * SIZE * 4 * many],
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    // `Image::new` checks the data against the top level alone; the mips follow each layer.
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

fn setup_surfaces(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<Textured>>) {
    let (mut detail, mut normal) = (Vec::new(), Vec::new());
    for surface in Surface::ALL {
        let maps = generate(surface);
        detail.push(maps.detail);
        normal.push(maps.normal);
    }
    let maps = SurfaceMaps { detail: images.add(array_image(&detail, false)), normal: images.add(array_image(&normal, true)), strength: Vec4::new(1.0, 1.0, 60.0, 0.0) };
    let material = materials.add(Textured { base: StandardMaterial { perceptual_roughness: 0.92, ..default() }, extension: maps });
    commands.insert_resource(Surfaces { material });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrays_hold_every_surface_and_every_mip() {
        let maps: Vec<_> = Surface::ALL.iter().map(|s| generate(*s).detail).collect();
        let image = array_image(&maps, false);
        let per_layer: usize = (0..=SIZE.trailing_zeros()).map(|l| (SIZE >> l) * (SIZE >> l) * 4).sum();
        // (And perhaps one more, that nothing looks at.)
        let layers = oz_shell::card::layers(Surface::ALL.len());
        assert_eq!(image.data.as_ref().unwrap().len(), per_layer * layers);
        assert_eq!(image.texture_descriptor.size.depth_or_array_layers as usize, layers);
        assert_eq!(image.texture_descriptor.mip_level_count, SIZE.trailing_zeros() + 1);
        // Every lit paint picks a layer the array holds.
        for paint in Paint::ALL {
            assert!((surface_uv(paint)[0] as usize) < Surface::ALL.len());
            if paint.unlit() {
                assert_eq!(paint.surface(), Surface::Plain, "{paint:?} glows: no texture");
            }
        }
    }
}
