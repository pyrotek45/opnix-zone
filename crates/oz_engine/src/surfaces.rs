//! Textured surfaces: every [`oz_core::texture::Surface`] baked into two texture arrays
//! (colour detail and normals, with mipmaps) and drawn by one material.
//!
//! The static world is still vertex-coloured and merged into a few big meshes. Each vertex
//! also carries its surface in its first UV channel (`x` = array layer, `y` = tiles per
//! metre, see [`surface_uv`]); the shader (`surfaces.wesl`) projects that layer onto the
//! geometry in world space from all three axes and blends by the normal, so boxes, hulls
//! and terrain need no unwrapping. The paint stays the colour, the texture adds the
//! brickwork, the rust and the relief. Layer 0 is plain: no texture. A quarter over the number of the
//! layer says that it may be laid down in shifted patches, for what would show that it repeats.
//!
//! What moves is drawn with [`Surfaces::moving`] instead: the same, laid on in the thing's own
//! space. With the other one the texture stays where it is while the thing goes through it.

#![allow(dead_code)] // The `AsBindGroup` derive emits helpers that are never called.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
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
    /// x: 1 if the texture goes with the thing it is on, 0 if it is laid on in the world.
    #[uniform(105)]
    pub moves: Vec4,
}

impl MaterialExtension for SurfaceMaps {
    fn fragment_shader() -> ShaderRef {
        "embedded://oz_engine/surfaces.wesl".into()
    }
}

/// The textured materials, for anything built from painted parts.
#[derive(Resource)]
pub struct Surfaces {
    /// For what stands still: the texture is laid on in the world, without a seam between pieces.
    pub material: Handle<Textured>,
    /// For what moves: the texture is laid on the thing and goes with it.
    pub moving: Handle<Textured>,
}

impl Surfaces {
    /// Both, for a game that changes how they look.
    pub fn both(&self) -> [&Handle<Textured>; 2] {
        [&self.material, &self.moving]
    }
}

/// UV that selects `paint`'s surface for a vertex (see the module docs).
pub fn surface_uv(paint: Paint) -> [f32; 2] {
    uv_of(paint.surface())
}

/// Added to the layer of what may lie anywhere (see [`Surface::loose`]): the shader shifts it from patch to
/// patch, so that no wall has the same stain on each of its panels.
const LOOSE: f32 = 0.25;

/// UV that selects a surface whatever the paint is.
pub fn uv_of(surface: Surface) -> [f32; 2] {
    [surface.layer() as f32 + if surface.loose() { LOOSE } else { 0.0 }, 1.0 / surface.tile()]
}

/// UV for a terrain vertex: rippled sand in the desert, earth everywhere else.
pub fn ground_uv(layout: oz_core::worldgen::Layout) -> [f32; 2] {
    let surface = if layout == oz_core::worldgen::Layout::Necropolis { Surface::Sand } else { Surface::Ground };
    [surface.layer() as f32, 1.0 / surface.tile()]
}

pub struct SurfacesPlugin;

impl Plugin for SurfacesPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "surfaces.wesl");
        app.add_plugins(crate::lean::LeanPlugin);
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
    // Crisp up close (it suits the chunky render), smooth with distance.
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Nearest,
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
    let maps = SurfaceMaps { detail: images.add(array_image(&detail, false)), normal: images.add(array_image(&normal, true)), strength: Vec4::new(1.0, 1.0, 60.0, 0.0), moves: Vec4::ZERO };
    let base = StandardMaterial { perceptual_roughness: 0.92, ..default() };
    let moving = materials.add(Textured { base: base.clone(), extension: SurfaceMaps { moves: Vec4::X, ..maps.clone() } });
    let material = materials.add(Textured { base, extension: maps });
    commands.insert_resource(Surfaces { material, moving });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shader_can_be_read() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut read = 0;
        for file in std::fs::read_dir(folder).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "wesl")) {
            let text = std::fs::read_to_string(&file).unwrap();
            if let Err(wrong) = text.parse::<wgsl_parse::syntax::TranslationUnit>() { panic!("{}: {wrong}", file.display()) }
            read += 1;
        }
        assert!(read > 3);
    }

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
