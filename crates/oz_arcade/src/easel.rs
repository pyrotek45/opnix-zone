//! Drawing by asking. Games build shapes once ([`Sculpt`]), then say each frame what stands
//! where ([`Easel::put`]) and what shines ([`Easel::lamp`]); entities are reused behind it.
//! What does not move is built into the scene once ([`Easel::build`]). The one camera is
//! [`Eye`], and [`Easel::air`] says what sky, sun and haze it looks through.

use crate::{
    save::Settings,
    sky::{SkyMaps, color, sky_maps, with_mips},
};
use bevy::{
    anti_alias::fxaa::Fxaa,
    asset::RenderAssetUsages,
    camera::{Hdr, RenderTarget, visibility::NoFrustumCulling},
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, NotShadowReceiver, ShadowFilteringMethod, Skybox},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        render_resource::{Extent3d, Face, TextureDimension, TextureFormat, TextureUsages},
        view::{ColorGrading, Tonemapping},
    },
    window::PrimaryWindow,
};
pub use oz_core::texture::Surface;
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    sync::{Arc, Mutex},
};

// ---- Shapes -------------------------------------------------------------------------------

#[derive(Default, Clone)]
struct Skin {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

/// A shape put together from simple ones, each with a color, a surface, or its own light.
#[derive(Clone)]
pub struct Sculpt {
    /// By surface; the shining parts by themselves.
    solid: HashMap<u32, (Surface, Skin)>,
    shine: Skin,
    surface: Surface,
    glow: f32,
    /// Seen from far away: what is small gets few corners.
    coarse: bool,
    /// Everything added is placed in here first.
    pub at: Transform,
}

impl Default for Sculpt {
    fn default() -> Self {
        Self { solid: HashMap::new(), shine: Skin::default(), surface: Surface::Plain, glow: 0.0, coarse: false, at: Transform::IDENTITY }
    }
}

impl Sculpt {
    pub fn new() -> Self {
        Self::default()
    }
    /// For games that look on from far above: small round things get only as many corners as can be
    /// told apart from there, which is a fraction of the work.
    pub fn coarse() -> Self {
        Self { coarse: true, ..Self::default() }
    }

    /// What follows is made of this.
    pub fn of(&mut self, surface: Surface) -> &mut Self {
        (self.surface, self.glow) = (surface, 0.0);
        self
    }
    /// What follows shines this many times as bright as white.
    pub fn glow(&mut self, power: f32) -> &mut Self {
        self.glow = power;
        self
    }
    /// What follows is plain and does not shine.
    pub fn plain(&mut self) -> &mut Self {
        self.of(Surface::Plain)
    }

    pub fn add(&mut self, mesh: Mesh, at: Transform, tint: Vec3) -> &mut Self {
        let m = self.at.to_matrix() * at.to_matrix();
        let turn = Mat3::from_mat4(m).inverse().transpose();
        let skin = if self.glow > 0.0 { &mut self.shine } else { &mut self.solid.entry(self.surface.layer()).or_insert_with(|| (self.surface, Skin::default())).1 };
        let (Some(VertexAttributeValues::Float32x3(p)), Some(VertexAttributeValues::Float32x3(n))) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_NORMAL)) else { return self };
        let first = skin.positions.len() as u32;
        skin.positions.extend(p.iter().map(|v| m.transform_point3(Vec3::from(*v)).to_array()));
        skin.normals.extend(n.iter().map(|v| (turn * Vec3::from(*v)).normalize_or(Vec3::Y).to_array()));
        // A mesh with colors of its own (ground, say) keeps them under the tint.
        let own = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(VertexAttributeValues::Float32x4(c)) => c.as_slice(),
            _ => &[],
        };
        let glow = self.glow;
        skin.colors.extend((0..p.len()).map(|i| {
            let c = own.get(i).map_or(tint, |o| tint * Vec3::new(o[0], o[1], o[2]));
            let c = if glow > 0.0 { deep(c * glow) } else { c };
            [c.x, c.y, c.z, 1.0]
        }));
        let start = skin.indices.len();
        match mesh.indices() {
            Some(i) => skin.indices.extend(i.iter().map(|i| i as u32 + first)),
            None => skin.indices.extend(first..skin.positions.len() as u32),
        }
        if m.determinant() < 0.0 {
            skin.indices[start..].as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
        }
        self
    }

    pub fn block(&mut self, centre: Vec3, size: Vec3, tint: Vec3) -> &mut Self {
        self.add(Cuboid::from_size(size).into(), Transform::from_translation(centre), tint)
    }
    pub fn block_at(&mut self, at: Transform, size: Vec3, tint: Vec3) -> &mut Self {
        self.add(Cuboid::from_size(size).into(), at, tint)
    }
    pub fn ball(&mut self, centre: Vec3, radii: Vec3, tint: Vec3) -> &mut Self {
        let (around, down) = match radii.max_element() {
            r if self.coarse && r < 0.07 => (6, 4),
            r if self.coarse && r < 0.16 => (9, 6),
            r if self.coarse && r < 0.4 => (13, 8),
            _ => (20, 12),
        };
        self.add(Sphere::new(1.0).mesh().uv(around, down), Transform::from_translation(centre).with_scale(radii), tint)
    }
    /// Few corners, for things that are small or far.
    pub fn gem(&mut self, centre: Vec3, radii: Vec3, tint: Vec3) -> &mut Self {
        let (r, t) = (radii, centre);
        let tips = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z];
        let mut mesh = (Vec::new(), Vec::new());
        for i in 0..4 {
            for up in [Vec3::Y, Vec3::NEG_Y] {
                let (a, b) = if up.y > 0.0 { (tips[(i + 1) % 4], tips[i]) } else { (tips[i], tips[(i + 1) % 4]) };
                let n = ((a + b + up) / r).normalize();
                for v in [a, b, up] {
                    mesh.0.push((v * r).to_array());
                    mesh.1.push(n.to_array());
                }
            }
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, mesh.0).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, mesh.1);
        self.add(mesh, Transform::from_translation(t), tint)
    }
    /// A round bar from one point to another, as thick at each end as said.
    pub fn rod(&mut self, from: Vec3, to: Vec3, r0: f32, r1: f32, tint: Vec3) -> &mut Self {
        let along = to - from;
        let at = Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y)));
        let mesh = ConicalFrustum { radius_top: r1.max(1e-3), radius_bottom: r0.max(1e-3), height: along.length() }.mesh().resolution(match r0.max(r1) {
            r if r > 3.0 => 48,
            r if r > 0.45 => if self.coarse { 24 } else { 36 },
            r if self.coarse && r < 0.05 => 5,
            r if self.coarse && r < 0.12 => 8,
            r if self.coarse && r < 0.25 => 12,
            _ => 16,
        }).build();
        self.add(mesh, at, tint)
    }
    pub fn ring(&mut self, centre: Vec3, axis: Vec3, radius: f32, thick: f32, tint: Vec3) -> &mut Self {
        let mesh = Torus { minor_radius: thick, major_radius: radius }.mesh().minor_resolution(if self.coarse && thick < 0.06 { 5 } else { 8 }).major_resolution(if radius > 3.0 { 72 } else if radius > 0.7 { if self.coarse { 36 } else { 56 } } else if self.coarse { 18 } else { 28 }).build();
        self.add(mesh, Transform::from_translation(centre).with_rotation(Quat::from_rotation_arc(Vec3::Y, axis.normalize_or(Vec3::Y))), tint)
    }
    /// Parts painted the way Opnix Zone's other games paint them.
    pub fn parts<'a>(&mut self, parts: impl IntoIterator<Item = &'a oz_core::model::Part>) -> &mut Self {
        use oz_core::model::Shape;
        for p in parts {
            let c = Color::srgb_from_array(p.paint.rgb()).to_linear();
            let c = Vec3::new(c.red, c.green, c.blue);
            if p.paint.unlit() {
                self.glow(1.0);
            } else {
                self.of(p.paint.surface());
            }
            let at = Transform { translation: p.pos, rotation: p.rot, scale: p.size };
            match p.shape {
                Shape::Cube => self.add(Cuboid::from_length(1.0).into(), at, c),
                Shape::Shard => self.add(Sphere::new(1.0).mesh().uv(10, 6), at, c),
                Shape::Cylinder => self.add(Cylinder::new(0.5, 1.0).mesh().resolution(14).build(), at, c),
                Shape::Cone => self.add(Cone { radius: 0.5, height: 1.0 }.mesh().resolution(14).build(), at, c),
            };
        }
        self.plain()
    }
    /// A flat plate in the plane of these corners, seen from both sides.
    pub fn plate(&mut self, corners: &[Vec3], tint: Vec3) -> &mut Self {
        let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        let (mut p, mut norm, mut i) = (Vec::new(), Vec::new(), Vec::new());
        for n in [n, -n] {
            let first = p.len() as u32;
            p.extend(corners.iter().map(|c| (*c + n * 0.002).to_array()));
            norm.extend(corners.iter().map(|_| n.to_array()));
            for k in 1..corners.len() as u32 - 1 {
                i.extend(if first == 0 { [first, first + k, first + k + 1] } else { [first, first + k + 1, first + k] });
            }
        }
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, norm).with_inserted_indices(Indices::U32(i));
        self.add(mesh, Transform::IDENTITY, tint)
    }
    /// The same shape on the other side of the YZ plane too.
    pub fn both(&mut self, make: impl Fn(&mut Sculpt)) -> &mut Self {
        make(self);
        let was = self.at;
        self.at = was * Transform::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        make(self);
        self.at = was;
        self
    }

    /// A small picture of it with nothing behind, for buttons and lists: seen from in front, above
    /// and one side, `turn` radians round. Drawn without the graphics chip.
    pub fn portrait(&self, size: usize, turn: f32) -> Image {
        /// Drawn larger and made smaller, for smooth edges.
        const FINE: usize = 2;
        let n = size * FINE;
        let look = Quat::from_rotation_x(0.52) * Quat::from_rotation_y(turn);
        let skins: Vec<(&Skin, bool)> = self.solid.values().map(|s| (&s.1, false)).chain([(&self.shine, true)]).collect();
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for p in skins.iter().flat_map(|s| &s.0.positions) {
            let p = look * Vec3::from(*p);
            (lo, hi) = (lo.min(p), hi.max(p));
        }
        let (middle, half) = ((lo + hi) * 0.5, ((hi - lo).truncate().max_element() * 0.53).max(1e-3));
        let mut depth = vec![f32::NEG_INFINITY; n * n];
        let mut ink = vec![[0.0f32; 4]; n * n];
        let (key, rim) = (Vec3::new(-0.45, 0.7, 0.55).normalize(), Vec3::new(0.8, 0.2, -0.45).normalize());
        for (skin, shines) in skins {
            for t in skin.indices.as_chunks::<3>().0 {
                let at = t.map(|i| {
                    let p = (look * Vec3::from(skin.positions[i as usize]) - middle) / half;
                    Vec3::new((p.x * 0.5 + 0.5) * n as f32, (0.5 - p.y * 0.5) * n as f32, p.z)
                });
                let area = (at[1] - at[0]).truncate().perp_dot((at[2] - at[0]).truncate());
                if area.abs() < 1e-6 {
                    continue;
                }
                let (from, to) = (at[0].min(at[1]).min(at[2]), at[0].max(at[1]).max(at[2]));
                for y in from.y.max(0.0) as usize..=(to.y.max(0.0) as usize).min(n - 1) {
                    for x in from.x.max(0.0) as usize..=(to.x.max(0.0) as usize).min(n - 1) {
                        let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let side = |a: usize, b: usize| (at[b].truncate() - at[a].truncate()).perp_dot(p - at[a].truncate()) / area;
                        let w = [side(1, 2), side(2, 0), side(0, 1)];
                        if w.iter().any(|w| *w < 0.0) {
                            continue;
                        }
                        let z = w[0] * at[0].z + w[1] * at[1].z + w[2] * at[2].z;
                        if z <= depth[y * n + x] {
                            continue;
                        }
                        depth[y * n + x] = z;
                        let mix = |v: &[[f32; 3]]| (0..3).map(|k| Vec3::from(v[t[k] as usize]) * w[k]).sum::<Vec3>();
                        let c = (0..3).map(|k| Vec4::from(skin.colors[t[k] as usize]).truncate() * w[k]).sum::<Vec3>();
                        let c = if shines {
                            c * 1.2
                        } else {
                            let normal = look * mix(&skin.normals).normalize_or(Vec3::Y);
                            c * (0.32 + 1.5 * normal.dot(key).max(0.0)) + 0.35 * normal.dot(rim).max(0.0).powi(2) * Vec3::new(0.5, 0.7, 1.0)
                        };
                        ink[y * n + x] = [c.x, c.y, c.z, 1.0];
                    }
                }
            }
        }
        let mut data = Vec::with_capacity(size * size * 4);
        for y in 0..size {
            for x in 0..size {
                let mut sum = Vec4::ZERO;
                for dy in 0..FINE {
                    for dx in 0..FINE {
                        sum += Vec4::from(ink[(y * FINE + dy) * n + x * FINE + dx]);
                    }
                }
                let c = sum.truncate() / sum.w.max(1.0);
                let tone = |v: f32| ((v / (1.0 + v * 0.35)).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
                data.extend([tone(c.x), tone(c.y), tone(c.z), (sum.w / (FINE * FINE) as f32 * 255.0) as u8]);
            }
        }
        Image::new(Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
    }

    /// What it is made of so far as plain meshes, and which of them shine: to put it into another.
    pub fn pieces(&self) -> Vec<(Mesh, bool)> {
        self.clone().meshes().into_iter().map(|(s, m)| (m, s.is_none())).collect()
    }

    fn meshes(self) -> Vec<(Option<Surface>, Mesh)> {
        let mut out: Vec<_> = self.solid.into_values().map(|(s, skin)| (Some(s), skin.mesh(s))).collect();
        if !self.shine.positions.is_empty() {
            out.push((None, self.shine.mesh(Surface::Plain)));
        }
        out
    }
}

impl Skin {
    /// Textures are laid on from whichever side a face looks to, in metres.
    fn mesh(self, surface: Surface) -> Mesh {
        let (mut uv, mut tangents) = (Vec::new(), Vec::new());
        let tile = surface.tile();
        for (p, n) in self.positions.iter().zip(&self.normals) {
            let (a, p) = (Vec3::from(*n).abs(), Vec3::from(*p));
            let (u, v, t) = if a.y > a.x && a.y > a.z { (p.x, p.z, Vec3::X) } else if a.x > a.z { (p.z, -p.y, Vec3::Z) } else { (p.x, -p.y, Vec3::X) };
            uv.push([u / tile, v / tile]);
            let t = t.reject_from(Vec3::from(*n)).normalize_or(Vec3::X);
            tangents.push([t.x, t.y, t.z, 1.0]);
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

// ---- Paint --------------------------------------------------------------------------------

/// How a shape is colored when it is put somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    /// As it was made.
    Own,
    /// As it was made, times this; above 1 it burns.
    Tint(Vec3),
    /// All of it this light, seen from any side.
    Light(Vec3),
    /// Light you can see through.
    Haze(Vec3),
    /// Like polished metal.
    Metal(Vec3),
}

type Key = (u8, [i16; 3], u32);

impl Paint {
    /// Colors are rounded so that few materials do for everything.
    fn key(self, surface: Option<Surface>) -> Key {
        let q = |v: Vec3| v.to_array().map(|c| if c < 1.0 { (c * 24.0).round() as i16 } else { 24 + ((c - 1.0) * 5.0).round().min(600.0) as i16 });
        let layer = surface.map_or(99, Surface::layer);
        match self {
            Paint::Own => (0, [24; 3], layer),
            Paint::Tint(c) => (0, q(c), layer),
            Paint::Light(c) => (1, q(deep(c)), 0),
            Paint::Haze(c) => (2, q(deep(c)), 0),
            Paint::Metal(c) => (3, q(c), layer),
        }
    }
}

fn color_of(key: Key) -> Vec3 {
    let f = |i: i16| if i < 24 { i as f32 / 24.0 } else { 1.0 + (i - 24) as f32 / 5.0 };
    Vec3::new(f(key.1[0]), f(key.1[1]), f(key.1[2]))
}

/// The color light needs to still look like `c` on the screen: what is bright washes out, so it
/// starts out deeper, and very bright light is held back a little.
pub fn deep(c: Vec3) -> Vec3 {
    let top = c.max_element();
    if top <= 0.0 {
        return Vec3::ZERO;
    }
    (c / top).powf(2.1) * if top > 1.0 { top.powf(0.75) } else { top }
}

fn linear(c: Vec3) -> Color {
    Color::LinearRgba(LinearRgba::rgb(c.x, c.y, c.z))
}

// ---- The easel ----------------------------------------------------------------------------

/// What the world is seen through and lit by.
#[derive(Clone)]
pub struct Air {
    /// Two airs with the same name are the same; skies are kept by it.
    pub name: String,
    pub sky: fn(Vec3) -> Vec3,
    pub sun_from: Vec3,
    pub sun: Vec3,
    pub lux: f32,
    /// How much light comes from all of the sky.
    pub fill: f32,
    pub fog: Vec3,
    pub fog_far: f32,
    pub shadow_far: f32,
}

#[derive(Component)]
pub struct Eye;

/// Whatever belongs to the place being played in; goes when a new one is built.
#[derive(Component)]
pub struct Built;

#[derive(Component)]
struct Drawn(Key);

#[derive(Component)]
struct Lamp;

#[derive(Component)]
struct Sun;

struct Lit {
    at: Vec3,
    color: Vec3,
    power: f32,
    reach: f32,
}

type Shapes = Vec<(Option<Surface>, Handle<Mesh>)>;

/// Skies being made on another thread, and those that are ready.
type Desk = Arc<Mutex<Option<(String, SkyMaps)>>>;

#[derive(Resource, Default)]
pub struct Easel {
    shapes: HashMap<String, Shapes>,
    fresh: Vec<(String, Sculpt)>,
    queue: Vec<(String, Transform, Paint, bool)>,
    lamps: Vec<Lit>,
    building: Vec<Sculpt>,
    clearing: bool,
    materials: HashMap<Key, Handle<StandardMaterial>>,
    grains: HashMap<u32, (Handle<Image>, Handle<Image>)>,
    pub air: Option<Air>,
    skies: HashMap<String, [Handle<Image>; 3]>,
    making: Option<Desk>,
    wearing: Option<String>,
    /// Where the camera is.
    pub eye: Transform,
    /// Sideways, in degrees; from the settings unless a game widens it.
    pub wider: f32,
    /// How tall the view is now, in radians.
    pub fov: f32,
    /// 0..1: brightness of the picture, for fades.
    pub dim: f32,
    /// How many times as wide as tall the window is.
    pub aspect: f32,
    /// The eye is far from everything: no shadows are kept finer for what is right before it.
    pub aloof: bool,
    /// How much has been given up to keep the frames coming: see `ease`.
    strain: usize,
}

impl Easel {
    /// Gives a shape a name. Do this once.
    pub fn shape(&mut self, name: impl Into<String>, sculpt: Sculpt) {
        self.fresh.push((name.into(), sculpt));
    }
    pub fn knows(&self, name: &str) -> bool {
        self.shapes.contains_key(name) || self.fresh.iter().any(|(n, _)| n == name)
    }
    /// This frame, that shape stands here.
    pub fn put(&mut self, name: &str, at: Transform, paint: Paint) {
        self.queue.push((name.into(), at, paint, true));
    }
    /// The same without a shadow, for small or bright things.
    pub fn put_light(&mut self, name: &str, at: Transform, paint: Paint) {
        self.queue.push((name.into(), at, paint, false));
    }
    /// A bar of light between two points.
    pub fn beam(&mut self, from: Vec3, to: Vec3, thick: f32, paint: Paint) {
        let along = to - from;
        self.put_light("rod", Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y))).with_scale(Vec3::new(thick, along.length().max(1e-3), thick)), paint);
    }
    /// This frame, light comes from here. The strongest near the camera are kept.
    pub fn lamp(&mut self, at: Vec3, color: Vec3, power: f32, reach: f32) {
        self.lamps.push(Lit { at, color, power, reach });
    }
    /// Takes down what was built before.
    pub fn clear(&mut self) {
        self.clearing = true;
        self.building.clear();
    }
    /// Puts something up to stay.
    pub fn build(&mut self, sculpt: Sculpt) {
        self.building.push(sculpt);
    }
    /// Whether something this large could be in the picture (or its shadow, with some room added).
    pub fn seen(&self, at: Vec3, size: f32) -> bool {
        let p = self.eye.rotation.inverse() * (at - self.eye.translation);
        let up = (self.fov * 0.5).tan();
        // (Slanted edges come nearer than their distance along the picture says.)
        let room = |k: f32| size * (1.0 + k * k).sqrt();
        let deep = -p.z;
        deep > -size && p.y.abs() < deep * up + room(up) && p.x.abs() < deep * up * self.aspect + room(up * self.aspect)
    }
    pub fn sky_ready(&self) -> bool {
        self.air.as_ref().is_none_or(|a| self.wearing.as_ref() == Some(&a.name))
    }

    fn material(&mut self, key: Key, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Handle<StandardMaterial> {
        if let Some(m) = self.materials.get(&key) {
            return m.clone();
        }
        let c = color_of(key);
        let grain = Surface::ALL.get(key.2 as usize).filter(|s| **s != Surface::Plain).map(|s| {
            self.grains
                .entry(key.2)
                .or_insert_with(|| {
                    let maps = oz_core::texture::generate(*s);
                    let flat = |v: Vec<[u8; 4]>| v.into_flattened();
                    let opaque = maps.detail.iter().map(|p| [p[0], p[1], p[2], 255]).collect();
                    (images.add(with_mips(flat(opaque), oz_core::texture::SIZE, TextureFormat::Rgba8UnormSrgb)), images.add(with_mips(flat(maps.normal), oz_core::texture::SIZE, TextureFormat::Rgba8Unorm)))
                })
                .clone()
        });
        let shiny = matches!(Surface::ALL.get(key.2 as usize), Some(Surface::Tiles | Surface::Panel | Surface::Lino | Surface::Sheet | Surface::Tread | Surface::Asphalt));
        let base = StandardMaterial { base_color: linear(c), base_color_texture: grain.as_ref().map(|g| g.0.clone()), normal_map_texture: grain.map(|g| g.1), perceptual_roughness: if shiny { 0.38 } else { 0.72 }, reflectance: 0.35, ..default() };
        let m = materials.add(match (key.0, key.2) {
            (0, 99) | (1, _) => StandardMaterial { base_color: linear(c), unlit: true, fog_enabled: false, ..default() },
            (2, _) => StandardMaterial { base_color: linear(c), unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() },
            (3, _) => StandardMaterial { metallic: 0.85, perceptual_roughness: 0.28, ..base },
            _ => StandardMaterial { cull_mode: Some(Face::Back), ..base },
        });
        self.materials.insert(key, m.clone());
        m
    }
}

/// Metres across one piece of what stands for good, and corners up to which it stays in one.
const PIECE: f32 = 24.0;
const WHOLE: usize = 6_000;

/// Cuts a large mesh into squares as seen from above, so that what is out of sight costs nothing.
pub fn apart(mesh: Mesh, piece: f32) -> Vec<Mesh> {
    let Some(VertexAttributeValues::Float32x3(places)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return vec![mesh] };
    let Some(indices) = mesh.indices().filter(|_| places.len() > WHOLE) else { return vec![mesh] };
    let all: Vec<u32> = indices.iter().map(|i| i as u32).collect();
    let mut squares: std::collections::BTreeMap<(i32, i32), Vec<u32>> = default();
    for t in all.as_chunks::<3>().0 {
        let mid = t.iter().map(|i| Vec3::from(places[*i as usize])).sum::<Vec3>() / 3.0 / piece;
        squares.entry((mid.x.floor() as i32, mid.z.floor() as i32)).or_default().extend(t);
    }
    squares.into_values().map(|old| {
        let mut new: HashMap<u32, u32> = HashMap::new();
        let mut from: Vec<usize> = Vec::new();
        let indices = old.iter().map(|i| *new.entry(*i).or_insert_with(|| { from.push(*i as usize); from.len() as u32 - 1 })).collect();
        let mut part = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_indices(Indices::U32(indices));
        for (what, values) in mesh.attributes() {
            use VertexAttributeValues as V;
            part.insert_attribute(*what, match values {
                V::Float32x2(v) => V::Float32x2(from.iter().map(|i| v[*i]).collect()),
                V::Float32x3(v) => V::Float32x3(from.iter().map(|i| v[*i]).collect()),
                V::Float32x4(v) => V::Float32x4(from.iter().map(|i| v[*i]).collect()),
                other => other.clone(),
            });
        }
        part
    }).collect()
}

fn hang(commands: &mut Commands, easel: &mut Easel, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, old: &Query<Entity, With<Built>>) {
    if std::mem::take(&mut easel.clearing) {
        for e in old {
            commands.entity(e).despawn();
        }
    }
    for sculpt in std::mem::take(&mut easel.building) {
        for (surface, mesh) in sculpt.meshes() {
            let material = easel.material(Paint::Own.key(surface), materials, images);
            for piece in apart(mesh, PIECE) {
                let mut e = commands.spawn((Built, Mesh3d(meshes.add(piece)), MeshMaterial3d(material.clone()), Transform::default()));
                if surface.is_none() {
                    e.insert((NotShadowCaster, NotShadowReceiver));
                }
            }
        }
    }
    for (name, sculpt) in std::mem::take(&mut easel.fresh) {
        let shapes = sculpt.meshes().into_iter().map(|(s, m)| (s, meshes.add(m))).collect();
        easel.shapes.insert(name, shapes);
    }
}

/// Turns what was asked for this frame into things on the screen.
#[allow(clippy::too_many_arguments)]
fn paint(
    mut commands: Commands,
    mut easel: ResMut<Easel>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<Built>>,
    settings: Res<Settings>,
    mut drawn: Query<(Entity, &Drawn, &Mesh3d, &mut Transform, &mut Visibility), (Without<Lamp>, Without<Eye>)>,
    mut lamps: Query<(&mut PointLight, &mut Transform), (With<Lamp>, Without<Eye>)>,
    mut eyes: Query<&mut Transform, With<Eye>>,
) {
    hang(&mut commands, &mut easel, &mut meshes, &mut materials, &mut images, &old);
    let mut free: HashMap<(AssetId<Mesh>, Key), Vec<Entity>> = HashMap::new();
    for (e, d, mesh, ..) in &drawn {
        free.entry((mesh.0.id(), d.0)).or_default().push(e);
    }
    for (name, at, how, shadow) in std::mem::take(&mut easel.queue) {
        let Some(shapes) = easel.shapes.get(&name).cloned() else { continue };
        if !at.is_finite() {
            continue;
        }
        for (surface, mesh) in shapes {
            let mut key = how.key(surface);
            if !shadow {
                key.0 |= 128;
            }
            if let Some(e) = free.get_mut(&(mesh.id(), key)).and_then(Vec::pop) {
                if let Ok((.., mut t, mut seen)) = drawn.get_mut(e) {
                    *t = at;
                    seen.set_if_neq(Visibility::Inherited);
                }
                continue;
            }
            let material = easel.material((key.0 & 127, key.1, key.2), &mut materials, &mut images);
            let mut e = commands.spawn((Drawn(key), Mesh3d(mesh), MeshMaterial3d(material), at));
            if !shadow || surface.is_none() || matches!(how, Paint::Light(_) | Paint::Haze(_)) {
                e.insert((NotShadowCaster, NotShadowReceiver));
            }
        }
    }
    // Those left over wait out of sight; when there are many, they go.
    for spare in free.into_values() {
        for (i, e) in spare.into_iter().enumerate() {
            if i > 24 {
                commands.entity(e).despawn();
            } else if let Ok((.., mut seen)) = drawn.get_mut(e) {
                seen.set_if_neq(Visibility::Hidden);
            }
        }
    }
    let eye = easel.eye;
    for mut t in &mut eyes {
        t.set_if_neq(eye);
    }
    let mut lit = std::mem::take(&mut easel.lamps);
    let worth = |l: &Lit| l.power * l.color.max_element() / (4.0 + l.at.distance_squared(eye.translation + eye.forward() * 4.0));
    lit.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
    let mut lit = lit.into_iter().take(LAMPS_AT[settings.pick("quality").min(3)]);
    for (mut light, mut at) in &mut lamps {
        match lit.next() {
            Some(l) => {
                at.translation = l.at;
                (light.color, light.intensity, light.range) = (linear(l.color), l.power * 1000.0, l.reach);
            }
            None if light.intensity > 0.0 => light.intensity = 0.0,
            None => {}
        }
    }
}

const LAMPS: usize = 14;
/// And how many of them burn, by QUALITY: every point near one pays for it.
const LAMPS_AT: [usize; 4] = [4, 7, 10, LAMPS];

/// Shapes every game has.
fn basics(easel: &mut Easel) {
    let one = |f: &dyn Fn(&mut Sculpt)| {
        let mut s = Sculpt::new();
        f(&mut s);
        s
    };
    easel.shape("cube", one(&|s| { s.block(Vec3::ZERO, Vec3::ONE, Vec3::ONE); }));
    easel.shape("ball", one(&|s| { s.ball(Vec3::ZERO, Vec3::ONE, Vec3::ONE); }));
    easel.shape("gem", one(&|s| { s.gem(Vec3::ZERO, Vec3::ONE, Vec3::ONE); }));
    easel.shape("rod", one(&|s| { s.rod(Vec3::NEG_Y * 0.5, Vec3::Y * 0.5, 1.0, 1.0, Vec3::ONE); }));
    easel.shape("cone", one(&|s| { s.rod(Vec3::NEG_Y * 0.5, Vec3::Y * 0.5, 1.0, 0.01, Vec3::ONE); }));
    easel.shape("ring", one(&|s| { s.ring(Vec3::ZERO, Vec3::Y, 1.0, 0.04, Vec3::ONE); }));
    easel.shape("hoop", one(&|s| { s.ring(Vec3::ZERO, Vec3::Y, 1.0, 0.16, Vec3::ONE); }));
}

/// Stands up what `draw` puts, once and for good, under `root`: for a look at a game's own things
/// from outside of the game.
pub fn still(draw: impl FnOnce(&mut Easel), root: Entity, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) {
    let mut easel = Easel::default();
    basics(&mut easel);
    draw(&mut easel);
    let queue = std::mem::take(&mut easel.queue);
    for (name, sculpt) in std::mem::take(&mut easel.fresh) {
        if queue.iter().any(|q| q.0 == name) {
            let shapes = sculpt.meshes().into_iter().map(|(s, m)| (s, meshes.add(m))).collect();
            easel.shapes.insert(name, shapes);
        }
    }
    for (name, at, how, shadow) in queue {
        for (surface, mesh) in easel.shapes.get(&name).cloned().unwrap_or_default() {
            let material = easel.material(how.key(surface), materials, images);
            let mut e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), at, ChildOf(root)));
            if !shadow || surface.is_none() || matches!(how, Paint::Light(_) | Paint::Haze(_)) {
                e.insert((NotShadowCaster, NotShadowReceiver));
            }
        }
    }
}

fn set_up(mut commands: Commands, mut easel: ResMut<Easel>) {
    (easel.dim, easel.aspect) = (1.0, 16.0 / 9.0);
    easel.eye = Transform::from_xyz(0.0, 2.0, 8.0);
    basics(&mut easel);
    commands.spawn((
        Eye,
        Camera3d::default(),
        Hdr,
        Projection::Perspective(PerspectiveProjection { near: 0.05, far: 4_000.0, ..default() }),
        Tonemapping::AcesFitted,
        ColorGrading::default(),
        Transform::default(),
        #[cfg(feature = "audio")]
        SpatialListener::new(0.35),
    ));
    commands.spawn((Sun, DirectionalLight { shadow_depth_bias: 0.03, shadow_normal_bias: 1.4, illuminance: 0.0, ..default() }, Transform::default()));
    for _ in 0..LAMPS {
        commands.spawn((Lamp, PointLight { intensity: 0.0, radius: 0.1, ..default() }, Transform::default()));
    }
}

/// Wears the sky that was asked for as soon as it is made.
fn breathe(
    mut commands: Commands,
    mut easel: ResMut<Easel>,
    mut images: ResMut<Assets<Image>>,
    settings: Res<Settings>,
    eyes: Query<Entity, With<Eye>>,
    mut suns: Query<(Entity, &mut DirectionalLight, &mut Transform), With<Sun>>,
    mut had: Local<Option<(String, bool, bool)>>,
) {
    let done = easel.making.as_ref().and_then(|d| d.try_lock().ok()?.take());
    if let Some((name, maps)) = done {
        easel.skies.insert(name, [images.add(maps.sky), images.add(maps.specular), images.add(maps.diffuse)]);
        easel.making = None;
    }
    let Some(air) = easel.air.clone() else { return };
    if !easel.skies.contains_key(&air.name) {
        if easel.making.is_none() {
            let desk = Desk::default();
            easel.making = Some(desk.clone());
            let (name, sky) = (air.name.clone(), air.sky);
            std::thread::spawn(move || {
                let maps = sky_maps(&sky, 320);
                *desk.lock().unwrap_or_else(|e| e.into_inner()) = Some((name, maps));
            });
        }
        return;
    }
    let shadows = settings.on("shadows") && settings.pick("quality") > 0;
    let state = Some((air.name.clone(), shadows, easel.strain > 2));
    if *had == state {
        return;
    }
    *had = state;
    easel.wearing = Some(air.name.clone());
    let [sky, specular, diffuse] = easel.skies[&air.name].clone();
    for e in &eyes {
        commands.entity(e).insert((
            Skybox { image: Some(sky.clone()), brightness: 850.0, rotation: Quat::IDENTITY },
            EnvironmentMapLight { diffuse_map: diffuse.clone(), specular_map: specular.clone(), intensity: 700.0 * air.fill, ..default() },
            DistanceFog { color: color(air.fog), directional_light_color: color(air.sun * 0.3), directional_light_exponent: 20.0, falloff: FogFalloff::Exponential { density: 1.0 / air.fog_far } },
        ));
    }
    for (e, mut light, mut at) in &mut suns {
        (light.color, light.illuminance, light.shadow_maps_enabled) = (color(air.sun), air.lux, shadows && air.lux > 50.0);
        *at = Transform::default().looking_to(-air.sun_from, if air.sun_from.y.abs() > 0.99 { Vec3::X } else { Vec3::Y });
        let fine = settings.pick("quality") > 2 && easel.strain <= 2;
        if easel.aloof {
            let far = air.shadow_far * if fine { 1.0 } else { 0.75 };
            commands.entity(e).insert(CascadeShadowConfigBuilder { num_cascades: if fine { 2 } else { 1 }, minimum_distance: 4.0, maximum_distance: far, first_cascade_far_bound: if fine { far * 0.5 } else { far }, overlap_proportion: 0.15 }.build());
            continue;
        }
        commands.entity(e).insert(CascadeShadowConfigBuilder { num_cascades: if fine { 3 } else { 1 }, minimum_distance: 0.1, maximum_distance: if fine { air.shadow_far } else { air.shadow_far * 0.4 }, first_cascade_far_bound: if fine { air.shadow_far * 0.12 } else { air.shadow_far * 0.4 }, overlap_proportion: 0.2 }.build());
    }
}

/// Points in a picture from which on edges are smoothed the cheap way: more than 1920 x 1200.
const HUGE: usize = 2_500_000;

/// What each step gives up: the first the costly smoothing of edges, the others sharpness.
const STRAINS: [f32; 5] = [1.0, 1.0, 0.85, 0.75, 0.65];

/// How the frames came lately.
#[derive(Default)]
struct Pace {
    /// Seconds and frames counted.
    time: f32,
    frames: u32,
    /// Seconds a frame took before the last step and where that came from, if it was just taken.
    before: Option<(f32, usize)>,
    /// The last frame was very long.
    hitch: bool,
    /// Seconds it has been going well, and those for which nothing is tried.
    well: f32,
    rest: f32,
    /// Steps back up that did not work out.
    failed: [bool; STRAINS.len()],
}

/// KEEP IT SMOOTH: when frames come too slowly, the picture is made simpler step by step; when that
/// does not help, it is not the picture, and it is made as it was.
fn ease(mut easel: ResMut<Easel>, settings: Res<Settings>, windows: Query<&Window, With<PrimaryWindow>>, time: Res<Time<Real>>, mut p: Local<Pace>) {
    /// Seconds looked at before anything is changed.
    const LOOKS: f32 = 2.5;
    if !settings.on("smooth") {
        if easel.strain != 0 {
            easel.strain = 0;
        }
        *p = default();
        return;
    }
    let dt = time.delta_secs();
    let Ok(window) = windows.single() else { return };
    // (A window in the back gets few frames, and what loads makes one long one: neither counts.)
    let hitch = std::mem::replace(&mut p.hitch, dt > 0.25);
    if !window.focused || dt > 0.25 && !hitch || !easel.sky_ready() {
        (p.time, p.frames) = (0.0, 0);
        return;
    }
    (p.time, p.frames, p.rest) = (p.time + dt, p.frames + 1, p.rest - dt);
    if p.time < LOOKS {
        return;
    }
    let (each, long) = (p.time / p.frames as f32, p.time);
    (p.time, p.frames) = (0.0, 0);
    let now = easel.strain;
    // (Where edges are smoothed the cheap way already there is nothing to win by the first step.)
    let next = p.judge(each, long, now, costly(&settings, window));
    if next != now {
        info!("{:.0} ms a frame: the picture goes from step {now} to {next}", each * 1000.0);
        easel.strain = next;
    }
}

impl Pace {
    /// Which step is right, when frames took `each` seconds for `long`, at the step `now`.
    fn judge(&mut self, each: f32, long: f32, now: usize, costly: bool) -> usize {
        /// Seconds of a frame that is too slow, and of one that is good.
        const SLOW: f32 = 1.0 / 50.0;
        const GOOD: f32 = 1.0 / 57.0;
        /// What a step has to win, as a share of the frame, to be worth its looks.
        const WINS: f32 = 0.94;
        /// Seconds it has to go well before a step back up is tried.
        const WELL: f32 = 40.0;
        /// Seconds nothing is tried when it turned out not to be the picture.
        const RESTS: f32 = 60.0;
        if let Some((before, from)) = self.before.take()
            && each > before * WINS
            && now > 0
        {
            self.rest = RESTS;
            return from;
        }
        self.well = if each < GOOD { self.well + long } else { 0.0 };
        if each > SLOW && self.rest <= 0.0 && now + 1 < STRAINS.len() {
            self.before = Some((each, now));
            self.failed[now] = true;
            return if now == 0 && !costly { 2 } else { now + 1 };
        }
        if self.well > WELL && now > 0 && !self.failed[now - 1] {
            self.well = 0.0;
            return now - 1;
        }
        if self.well > WELL * 6.0 {
            // (A long time ago now: it may have been something else.)
            (self.well, self.failed) = (0.0, default());
        }
        now
    }
}

/// Whether edges are smoothed the costly way: at the best quality, unless the picture is very large.
fn costly(settings: &Settings, window: &Window) -> bool {
    settings.pick("quality") == 3 && window.physical_width() as usize * window.physical_height() as usize <= HUGE
}

/// The picture settings, as they are changed.
fn develop(
    mut commands: Commands,
    settings: Res<Settings>,
    mut easel: ResMut<Easel>,
    mut eyes: Query<(Entity, &mut Projection, &mut ColorGrading), With<Eye>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut map: ResMut<DirectionalLightShadowMap>,
    mut had: Local<Option<(usize, bool)>>,
) {
    let Ok(window) = windows.single() else { return };
    easel.aspect = window.width() / window.height().max(1.0);
    // (Four looks at every point of a very large picture are more than most can bear, and it is fine enough.)
    let huge = !costly(&settings, window);
    for (e, mut projection, mut grade) in &mut eyes {
        if let Projection::Perspective(p) = &mut *projection {
            // The setting is how wide a 16:9 screen sees; wider screens see more, not less.
            let wide = (settings.get("fov") + easel.wider).clamp(30.0, 140.0).to_radians();
            let tall = 2.0 * ((wide * 0.5).tan() * 9.0 / 16.0).atan();
            let tall = if window.width() < window.height() { 2.0 * ((wide * 0.5).tan() * window.height() / window.width() * 0.8).atan().min(1.2) } else { tall };
            easel.fov = tall;
            if (p.fov - tall).abs() > 1e-4 {
                p.fov = tall;
            }
        }
        let light = (settings.get("brightness").log2() + (easel.dim.max(0.001)).log2() * 1.4).max(-12.0);
        if grade.global.exposure != light {
            grade.global.exposure = light;
        }
        if settings.is_changed() || *had != Some((easel.strain, huge)) {
            *had = Some((easel.strain, huge));
            let q = settings.pick("quality");
            grade.global.post_saturation = 1.1 * settings.get("color");
            if q > 0 {
                commands.entity(e).insert(Hdr);
            } else {
                commands.entity(e).remove::<Hdr>();
            }
            commands.entity(e).insert(if q > 1 { ShadowFilteringMethod::Gaussian } else { ShadowFilteringMethod::Hardware2x2 });
            let four = !huge && easel.strain == 0;
            commands.entity(e).insert((if four { Msaa::Sample4 } else { Msaa::Off }, Fxaa { enabled: q > 0 && !four, ..default() }));
            if q > 0 && settings.get("bloom") > 0.0 {
                commands.entity(e).insert(Bloom { intensity: 0.17 * settings.get("bloom"), ..Bloom::NATURAL });
            } else {
                commands.entity(e).remove::<Bloom>();
            }
            map.size = if q == 3 { 2048 } else { 1024 };
        }
    }
}

#[derive(Component)]
struct Canvas;

/// Draws into a smaller picture when SHARPNESS says so; words stay sharp.
fn shrink(
    mut commands: Commands,
    settings: Res<Settings>,
    easel: Res<Easel>,
    mut small: Local<Option<(Handle<Image>, UVec2)>>,
    mut images: ResMut<Assets<Image>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut eyes: Query<&mut RenderTarget, With<Eye>>,
    overlay: Query<Entity, With<crate::ui::Overlay>>,
    canvas: Query<Entity, With<Canvas>>,
) {
    let (Ok(window), Ok(overlay)) = (windows.single(), overlay.single()) else { return };
    let (whole, scale) = (window.physical_size(), settings.get("sharpness") * STRAINS[easel.strain.min(STRAINS.len() - 1)]);
    let want = (scale < 0.99 && whole.x > 16 && whole.y > 16).then(|| (whole.as_vec2() * scale).as_uvec2().max(UVec2::splat(16)));
    if small.as_ref().map(|s| s.1) != want {
        for e in &canvas {
            commands.entity(e).despawn();
        }
        *small = want.map(|size| {
            let mut image = Image::new_fill(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 }, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
            image.texture_descriptor.usage |= TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
            image.sampler = bevy::image::ImageSampler::linear();
            let image = images.add(image);
            commands.spawn((Canvas, ImageNode::new(image.clone()), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, GlobalZIndex(-1000), UiTargetCamera(overlay)));
            (image, size)
        });
    }
    for mut target in &mut eyes {
        let now = match &*target {
            RenderTarget::Image(i) => Some(i.handle.id()),
            _ => None,
        };
        let want = small.as_ref().map(|s| s.0.clone());
        if now != want.as_ref().map(Handle::id) {
            *target = want.map_or_else(RenderTarget::default, |i| RenderTarget::Image(i.into()));
        }
    }
}

/// Says how much is drawn right now, and which shapes cost the most triangles: for `bench` in scripts.
pub(crate) fn tally(world: &mut World) {
    let names: HashMap<AssetId<Mesh>, String> = world.resource::<Easel>().shapes.iter().flat_map(|(n, s)| s.iter().map(move |(_, m)| (m.id(), n.clone()))).collect();
    let mut costs: HashMap<String, (usize, usize)> = HashMap::new();
    let mut materials = std::collections::HashSet::new();
    let seen: Vec<_> = world.query::<(&Mesh3d, &ViewVisibility, Option<&MeshMaterial3d<StandardMaterial>>)>().iter(world).filter(|x| x.1.get()).map(|(m, _, k)| (m.0.id(), k.map(|k| k.0.id()))).collect();
    let meshes = world.resource::<Assets<Mesh>>();
    for (mesh, material) in &seen {
        materials.extend(*material);
        let triangles = meshes.get(*mesh).map_or(0, |m| m.indices().map_or(m.count_vertices(), |i| i.len()) / 3);
        let cost = costs.entry(names.get(mesh).cloned().unwrap_or_else(|| "(standing)".into())).or_default();
        *cost = (cost.0 + 1, cost.1 + triangles);
    }
    let mut costs: Vec<_> = costs.into_iter().collect();
    costs.sort_by_key(|c| std::cmp::Reverse(c.1.1));
    eprintln!("DRAWN: {} things, {} materials, {} triangles", seen.len(), materials.len(), costs.iter().map(|c| c.1.1).sum::<usize>());
    for (name, (n, triangles)) in costs.iter().take(24) {
        eprintln!("  {triangles:8} in {n:4} x {name}");
    }
}

/// Points around a circle, for building round things.
pub fn around(n: usize) -> impl Iterator<Item = (f32, Vec3)> {
    (0..n).map(move |i| {
        let a = i as f32 / n as f32 * TAU;
        (a, Vec3::new(a.sin(), 0.0, a.cos()))
    })
}

/// Turned to face along a direction (-Z forward, as cameras do).
pub fn facing(at: Vec3, way: Vec3) -> Transform {
    let up = if way.normalize_or(Vec3::NEG_Z).y.abs() > 0.98 { Vec3::Z } else { Vec3::Y };
    Transform::from_translation(at).looking_to(way.normalize_or(Vec3::NEG_Z), up)
}

/// The shorter way round from one angle to another.
pub fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

pub struct EaselPlugin;

impl Plugin for EaselPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Easel>()
            .insert_resource(GlobalAmbientLight::NONE)
            .add_systems(Startup, set_up)
            .add_systems(PreUpdate, (ease, shrink).chain())
            .add_systems(PostUpdate, (breathe, develop, paint).before(TransformSystems::Propagate).before(bevy::asset::AssetEventSystems));
        let _ = NoFrustumCulling;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lets it judge until nothing changes, on a machine whose frames take this long at each step.
    fn settle(takes: [f32; STRAINS.len()], costly: bool) -> usize {
        let (mut p, mut now) = (Pace::default(), 0);
        for _ in 0..12 {
            now = p.judge(takes[now], 2.5, now, costly);
        }
        now
    }

    #[test]
    fn the_picture_gives_up_only_what_helps() {
        assert_eq!(settle([0.016; 5], true), 0, "nothing for a machine that keeps up");
        assert_eq!(settle([0.030, 0.0165, 0.015, 0.014, 0.013], true), 1, "one step where one is enough");
        assert_eq!(settle([0.030, 0.030, 0.0165, 0.014, 0.012], false), 2, "straight to the one that counts");
        assert_eq!(settle([0.030; 5], true), 0, "and all of it back when the picture is not what is slow");
    }

    #[test]
    fn it_comes_back_when_there_is_time_again() {
        let mut p = Pace::default();
        let now = p.judge(0.030, 2.5, 0, true);
        let mut now = p.judge(0.012, 2.5, now, true);
        for _ in 0..200 {
            now = p.judge(0.010, 2.5, now, true);
        }
        assert_eq!(now, 0);
    }

    #[test]
    fn cut_apart_a_mesh_keeps_every_triangle() {
        let mut s = Sculpt::new();
        for i in 0..400 {
            s.block(Vec3::new((i % 20) as f32 * 5.0, 0.0, (i / 20) as f32 * 5.0), Vec3::ONE, Vec3::ONE);
        }
        let (mesh, _) = s.pieces().remove(0);
        let count = |m: &Mesh| m.indices().map_or(0, |i| i.len());
        let parts = apart(mesh.clone(), 24.0);
        assert!(parts.len() > 9);
        assert_eq!(parts.iter().map(count).sum::<usize>(), count(&mesh));
        assert!(parts.iter().all(|p| p.attributes().count() == mesh.attributes().count()));
    }
}
