//! Drawing by asking. Games build shapes once ([`Sculpt`]), then say each frame what stands
//! where ([`Easel::put`]) and what shines ([`Easel::lamp`]); entities are reused behind it.
//! What does not move is built into the scene once ([`Easel::build`]). The one camera is
//! [`Eye`], and [`Easel::air`] says what sky, sun and haze it looks through.

use crate::{
    app::playing,
    bricks::{self, BrickMaterial, Bricks, BricksPlugin, Sheets, Through},
    save::Settings,
    sky::{SkyMaps, color, sky_maps, with_mips},
};
use bevy::{
    anti_alias::fxaa::Fxaa,
    asset::RenderAssetUsages,
    camera::{Hdr, ScalingMode, Viewport, visibility::NoFrustumCulling},
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, NotShadowReceiver, ShadowFilteringMethod, Skybox},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues, skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}},
    core_pipeline::prepass::{DepthPrepass, NormalPrepass},
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        render_resource::{Extent3d, Face, TextureDimension, TextureFormat},
        view::{ColorGrading, Tonemapping},
    },
    window::PrimaryWindow,
};
pub use oz_core::texture::Surface;
use oz_engine::{frugal::FrugalPlugin, small::{Pixels, Share, Small, SmallPlugin, keep_pace}, swift::{Light, SwiftPlugin, glow}};
use std::{
    collections::{HashMap, HashSet},
    f32::consts::{PI, TAU},
    sync::{Arc, Mutex},
};

// ---- Shapes -------------------------------------------------------------------------------

/// What a mesh is made of: the layer of its [`Surface`], that and [`WET`], or one of these.
const SHINES: Stuff = 63;
const MIST: Stuff = 62;
const WET: Stuff = 64;

/// Whether it is light rather than a thing.
fn airy(layer: u32) -> bool {
    layer == SHINES || layer == MIST
}

#[derive(Default, Clone)]
struct Skin {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

/// A small picture made in code, for faces that show one: each pixel stays a sharp square.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Picture {
    /// How many pixels it is wide.
    pub wide: u32,
    /// Its pixels from the top left, as on the screen; what is not opaque is not there.
    pub pixels: Vec<[u8; 4]>,
}

/// Faces with a part of a [`Picture`] on each.
#[derive(Clone, Default)]
struct Shown {
    skin: Skin,
    uv: Vec<[f32; 2]>,
}

/// A shape put together from simple ones, each with a color, a surface, or its own light.
#[derive(Clone)]
pub struct Sculpt {
    /// By what they are made of; the shining parts by themselves.
    solid: HashMap<Stuff, (Surface, Skin)>,
    shine: Skin,
    /// Faces with pictures.
    shown: Vec<(Arc<Picture>, Shown)>,
    walls: Vec<(Arc<Sheets>, Through, Bricks)>,
    /// Light that lies on things or hangs in the air.
    mist: Skin,
    surface: Surface,
    metal: bool,
    wet: bool,
    glow: f32,
    /// Seen from far away: what is small gets few corners.
    coarse: bool,
    /// Everything added is placed in here first.
    pub at: Transform,
    /// Which bones each place goes along with, if it bends.
    bones: Option<Holders>,
}

/// Says of a place which bones hold it and how much each: four at most, the shares make 1.
pub type Holders = Arc<dyn Fn(Vec3) -> [(u16, f32); 4] + Send + Sync>;

impl Default for Sculpt {
    fn default() -> Self {
        Self { solid: HashMap::new(), shine: Skin::default(), mist: Skin::default(), shown: Vec::new(), walls: Vec::new(), surface: Surface::Plain, metal: false, wet: false, glow: 0.0, coarse: false, at: Transform::IDENTITY, bones: None }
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

    fn stuff(&self) -> Stuff {
        self.surface.layer() | if self.metal { METAL_BIT } else { 0 } | if self.wet { WET } else { 0 }
    }
    /// What follows is made of this.
    pub fn of(&mut self, surface: Surface) -> &mut Self {
        (self.surface, self.glow, self.metal, self.wet) = (surface, 0.0, false, false);
        self
    }
    /// What follows is made of this, and polished: it takes its color from what is around it.
    pub fn metal(&mut self, surface: Surface) -> &mut Self {
        self.of(surface).metal = true;
        self
    }
    /// The same, but wet, or polished: lamps are mirrored in it.
    pub fn wet(&mut self, surface: Surface) -> &mut Self {
        self.of(surface).wet = true;
        self
    }
    /// What follows shines this many times as bright as white.
    pub fn glow(&mut self, power: f32) -> &mut Self {
        self.glow = power;
        self
    }
    /// All of it is a skin over bones: it bends when it is put with [`Easel::put_bent`].
    pub fn over(&mut self, holders: Holders) -> &mut Self {
        self.bones = Some(holders);
        self
    }
    /// What follows is plain and does not shine.
    pub fn plain(&mut self) -> &mut Self {
        self.of(Surface::Plain)
    }

    /// Something with colors of its own, a triangle at a time.
    pub fn skin(&mut self, mesh: Mesh, at: Transform) -> &mut Self {
        let colors = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(VertexAttributeValues::Float32x4(c)) => c.clone(),
            _ => Vec::new(),
        };
        self.add(mesh, at, Vec3::ONE);
        let glow = self.glow;
        let skin = if glow > 0.0 { &mut self.shine } else { &mut self.solid.entry(self.stuff()).or_insert_with(|| (self.surface, Skin::default())).1 };
        if let Some(first) = skin.colors.len().checked_sub(colors.len()) {
            for (to, c) in skin.colors[first..].iter_mut().zip(colors) {
                let c = Vec3::new(c[0], c[1], c[2]);
                let c = if glow > 0.0 { deep(c * glow) } else { c };
                *to = [c.x, c.y, c.z, 1.0];
            }
        }
        self
    }
    /// A face with a part of a picture on it. Its corners go around against the clock from the
    /// lower left one; `part` is the part's upper left and lower right corner, as shares.
    pub fn face(&mut self, picture: &Arc<Picture>, corners: [Vec3; 4], part: Rect, tint: Vec3) -> &mut Self {
        let i = self.shown.iter().position(|s| Arc::ptr_eq(&s.0, picture)).unwrap_or_else(|| {
            self.shown.push((picture.clone(), Shown::default()));
            self.shown.len() - 1
        });
        let Shown { skin, uv } = &mut self.shown[i].1;
        let first = skin.positions.len() as u32;
        let corners = corners.map(|c| self.at.transform_point(c));
        let n = (corners[1] - corners[0]).cross(corners[3] - corners[0]).normalize_or(Vec3::Z);
        skin.positions.extend(corners.map(|c| c.to_array()));
        skin.normals.extend([n.to_array(); 4]);
        skin.colors.extend([[tint.x, tint.y, tint.z, 1.0]; 4]);
        uv.extend([[part.min.x, part.max.y], [part.max.x, part.max.y], [part.max.x, part.min.y], [part.min.x, part.min.y]]);
        skin.indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
        self
    }
    /// A wall that shows these pictures and carries its own light.
    pub fn wall(&mut self, sheets: &Arc<Sheets>, through: Through, bricks: Bricks) -> &mut Self {
        if !bricks.is_empty() {
            self.walls.push((sheets.clone(), through, bricks));
        }
        self
    }
    /// How many triangles its walls have, two and two.
    pub fn faces_of_walls(&self) -> usize {
        self.walls.iter().map(|w| w.2.triangles() / 2).sum()
    }
    /// Bare triangles: places, the way each looks, a color each, and which three belong together.
    pub fn net(&mut self, places: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, triangles: Vec<u32>) -> &mut Self {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors).with_inserted_indices(Indices::U32(triangles));
        self.skin(mesh, Transform::IDENTITY)
    }

    pub fn add(&mut self, mesh: Mesh, at: Transform, tint: Vec3) -> &mut Self {
        let m = self.at.to_matrix() * at.to_matrix();
        let turn = Mat3::from_mat4(m).inverse().transpose();
        let stuff = self.stuff();
        let skin = if self.glow > 0.0 { &mut self.shine } else { &mut self.solid.entry(stuff).or_insert_with(|| (self.surface, Skin::default())).1 };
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

    /// A soft patch of light on something: bright in the middle, nothing at the edge. It lies
    /// across `normal`, and is `long` in one direction and `wide` in the other.
    pub fn pool(&mut self, centre: Vec3, normal: Vec3, long: Vec3, wide: f32, tint: Vec3) -> &mut Self {
        let side = normal.cross(long).normalize_or(Vec3::X) * wide;
        const ROUND: usize = 20;
        const STEPS: usize = 5;
        let at = |step: usize, i: usize| {
            let (r, a) = (step as f32 / STEPS as f32, i as f32 / ROUND as f32 * TAU);
            (centre + (long * a.cos() + side * a.sin()) * r, tint * (1.0 - r).powi(2) * (1.0 + r * 2.0))
        };
        for step in 0..STEPS {
            for i in 0..ROUND {
                self.lit([at(step, i), at(step + 1, i), at(step + 1, i + 1), at(step, i + 1)]);
            }
        }
        self
    }
    /// The light one sees in the air under a lamp, fading on its way.
    pub fn shaft(&mut self, from: Vec3, to: Vec3, r0: f32, r1: f32, tint: Vec3) -> &mut Self {
        let along = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y));
        const ROUND: usize = 14;
        const STEPS: usize = 4;
        let at = |step: usize, i: usize| {
            let (k, a) = (step as f32 / STEPS as f32, i as f32 / ROUND as f32 * TAU);
            (from.lerp(to, k) + along * Vec3::new(a.cos(), 0.0, a.sin()) * (r0 + (r1 - r0) * k), tint * (1.0 - k).powi(2))
        };
        for step in 0..STEPS {
            for i in 0..ROUND {
                self.lit([at(step, i), at(step + 1, i), at(step + 1, i + 1), at(step, i + 1)]);
            }
        }
        self
    }
    /// A four-cornered piece of light, each corner as bright as it says.
    pub fn lit(&mut self, corners: [(Vec3, Vec3); 4]) -> &mut Self {
        let first = self.mist.positions.len() as u32;
        for (p, c) in corners {
            self.mist.positions.push(self.at.transform_point(p).to_array());
            self.mist.normals.push([0.0, 1.0, 0.0]);
            self.mist.colors.push([c.x, c.y, c.z, 1.0]);
        }
        self.mist.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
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
        self.clone().skins().into_iter().map(|(s, m)| (m, airy(s))).collect()
    }

    /// All but its pictures and walls.
    fn skins(&mut self) -> Vec<(Stuff, Mesh)> {
        let mut out: Vec<_> = std::mem::take(&mut self.solid).into_iter().map(|(layer, (s, skin))| (layer, skin.mesh(s))).collect();
        for (layer, skin) in [(SHINES, std::mem::take(&mut self.shine)), (MIST, std::mem::take(&mut self.mist))] {
            if !skin.positions.is_empty() {
                out.push((layer, skin.mesh(Surface::Plain)));
            }
        }
        out
    }

    fn meshes(mut self, pictures: &mut Pictures, masonry: &mut Masonry, images: &mut Assets<Image>) -> Vec<(Stuff, Mesh)> {
        let mut out = self.skins();
        for (picture, shown) in self.shown {
            let mut mesh = shown.skin.mesh(Surface::Plain);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, shown.uv);
            out.push((pictures.number(&picture, images) << PICTURE_BIT, mesh));
        }
        for (sheets, through, bricks) in self.walls {
            out.push((BRICK_BIT | masonry.number(&sheets, images) << PICTURE_BIT | through as u32, bricks.mesh()));
        }
        if let Some(holders) = self.bones {
            for (_, mesh) in &mut out {
                let Some(VertexAttributeValues::Float32x3(places)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { continue };
                let held: Vec<_> = places.iter().map(|p| holders(Vec3::from(*p))).collect();
                mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(held.iter().map(|h| h.map(|b| b.0)).collect()));
                mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, held.iter().map(|h| h.map(|b| b.1)).collect::<Vec<_>>());
            }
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

/// What part of a shape is made of: a surface's number, with [`METAL_BIT`] and [`WET`], or
/// [`SHINES`] or [`MIST`]; or a picture's or a wall's.
type Stuff = u32;
type Key = (u8, [i16; 3], u32);
/// Set in the number of a surface that is polished metal.
const METAL_BIT: u32 = 128;
/// So many steps from see-through to solid.
const VEILS: f32 = 20.0;
/// Where these stand in the last number of a [`Key`].
const VEIL_BIT: u32 = 8;
/// Where the number of a picture stands there; 0 is none.
const PICTURE_BIT: u32 = 14;
/// Set where the pictures are those of a wall; the lowest bits say how it is seen through.
const BRICK_BIT: u32 = 1 << 31;
/// So many steps from black to white.
const SHADES: f32 = 36.0;
const WHITE: i16 = SHADES as i16;

impl Paint {
    /// Colors are rounded so that few materials do for everything; the dark ones less, for eyes
    /// tell those apart better.
    fn key(self, layer: Stuff) -> Key {
        let q = |v: Vec3| v.to_array().map(|c| if c < 1.0 { (c.max(0.0).sqrt() * SHADES).round() as i16 } else { WHITE + ((c - 1.0) * 5.0).round().min(600.0) as i16 });
        match self {
            _ if layer == MIST => (0, [WHITE; 3], layer),
            Paint::Own => (0, [WHITE; 3], layer),
            Paint::Tint(c) => (0, q(c), layer),
            Paint::Light(c) => (1, q(deep(c)), 0),
            Paint::Haze(c) => (2, q(deep(c)), 0),
            Paint::Metal(c) => (3, q(c), layer),
        }
    }
}

fn color_of(key: Key) -> Vec3 {
    let f = |i: i16| if i < WHITE { (i as f32 / SHADES).powi(2) } else { 1.0 + (i - WHITE) as f32 / 5.0 };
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

/// The pictures there are, by number.
#[derive(Default)]
struct Pictures(Vec<(Arc<Picture>, Handle<Image>)>);

impl Pictures {
    /// Its number, counted from 1.
    fn number(&mut self, picture: &Arc<Picture>, images: &mut Assets<Image>) -> u32 {
        if let Some(i) = self.0.iter().position(|p| Arc::ptr_eq(&p.0, picture) || p.0 == *picture) {
            return i as u32 + 1;
        }
        let size = Extent3d { width: picture.wide.max(1), height: (picture.pixels.len() as u32 / picture.wide.max(1)).max(1), depth_or_array_layers: 1 };
        let mut pixels = picture.pixels.clone().into_flattened();
        pixels.resize((size.width * size.height * 4) as usize, 0);
        let mut image = Image::new(size, TextureDimension::D2, pixels, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        image.sampler = bevy::image::ImageSampler::nearest();
        self.0.push((picture.clone(), images.add(image)));
        self.0.len() as u32
    }
}

/// The pictures of walls, by number.
#[derive(Default)]
struct Masonry {
    all: Vec<(Arc<Sheets>, Handle<Image>)>,
    materials: HashMap<Key, Handle<BrickMaterial>>,
}

impl Masonry {
    fn number(&mut self, sheets: &Arc<Sheets>, images: &mut Assets<Image>) -> u32 {
        if let Some(i) = self.all.iter().position(|p| Arc::ptr_eq(&p.0, sheets)) {
            return i as u32;
        }
        self.all.push((sheets.clone(), images.add(bricks::image(sheets))));
        self.all.len() as u32 - 1
    }
    fn material(&mut self, key: Key, materials: &mut Assets<BrickMaterial>) -> Option<Handle<BrickMaterial>> {
        if let Some(m) = self.materials.get(&key) {
            return Some(m.clone());
        }
        let low = key.2 & ((1 << VEIL_BIT) - 1);
        let veil = (key.2 >> VEIL_BIT & ((1 << (PICTURE_BIT - VEIL_BIT)) - 1)) as f32 / VEILS;
        let through = Through::ALL.into_iter().find(|t| *t as u32 == low)?;
        let (_, image) = self.all.get(((key.2 & !BRICK_BIT) >> PICTURE_BIT) as usize)?;
        let made = materials.add(bricks::material(image, through, color_of(key), veil));
        self.materials.insert(key, made.clone());
        Some(made)
    }
}

// ---- The easel ----------------------------------------------------------------------------

/// What is seen in a direction: how much of each light comes from there.
pub type Sky = Arc<dyn Fn(Vec3) -> Vec3 + Send + Sync>;

/// What the world is seen through and lit by.
#[derive(Clone)]
pub struct Air {
    /// Two skies with the same name are the same; they are kept by it. Those whose first word is the
    /// same are one that goes on changing: it is not waited for.
    pub name: String,
    pub sky: Sky,
    pub sun_from: Vec3,
    pub sun: Vec3,
    pub lux: f32,
    /// How much light comes from all of the sky.
    pub fill: f32,
    pub fog: Vec3,
    pub fog_far: f32,
    pub shadow_far: f32,
}

impl Air {
    /// All but the sky itself: worn anew when one of these changes.
    fn numbers(&self) -> [f32; 13] {
        let (a, b, c) = (self.sun_from, self.sun, self.fog);
        [a.x, a.y, a.z, b.x, b.y, b.z, c.x, c.y, c.z, self.lux, self.fill, self.fog_far, self.shadow_far]
    }
}

/// More skies than this are not kept.
const SKIES: usize = 8;

#[derive(Component)]
pub struct Eye;

/// Whatever belongs to the place being played in; goes when a new one is built.
#[derive(Component)]
pub struct Built;

#[derive(Component)]
struct Drawn(Key);

/// One bone of a skin.
#[derive(Component)]
struct Bone;

/// The bones of a skin.
#[derive(Component)]
struct Bones(Vec<Entity>);

#[derive(Component)]
struct Lamp;

#[derive(Component)]
struct Beamer;

#[derive(Component)]
struct Sun;

struct Lit {
    at: Vec3,
    color: Vec3,
    power: f32,
    reach: f32,
}

type Shapes = Vec<(Stuff, Handle<Mesh>)>;

/// Skies being made on another thread, and those that are ready.
type Desk = Arc<Mutex<Option<(String, SkyMaps)>>>;

#[derive(Resource, Default)]
pub struct Easel {
    shapes: HashMap<String, Shapes>,
    fresh: Vec<(String, Sculpt)>,
    queue: Vec<(String, Transform, Paint, bool, u32, f32)>,
    /// Meshes nobody needs any more; what still waits with one of them goes.
    dropped: HashSet<AssetId<Mesh>>,
    masonry: Masonry,
    /// The same for skins, with how each bone is turned and moved from where it is at rest.
    bent: Vec<(String, Transform, Paint, bool, u32, f32, Vec<Transform>)>,
    /// By how many bones there are: that each is where it is made.
    rests: HashMap<usize, Handle<SkinnedMeshInverseBindposes>>,
    lamps: Vec<Lit>,
    spots: Vec<(Lit, Vec3, f32)>,
    /// Darkens corners and where things touch, at the highest quality.
    pub corners: bool,
    building: Vec<Sculpt>,
    clearing: bool,
    materials: HashMap<Key, Handle<StandardMaterial>>,
    grains: HashMap<u32, (Handle<Image>, Handle<Image>)>,
    pictures: Pictures,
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
    /// The part of the window the world is drawn in, as shares of it: its corner and its size.
    /// None is all of it.
    pub frame: Option<Rect>,
    /// So many metres from top to bottom and nothing smaller with distance, as on a drawing.
    /// None sees as eyes do.
    pub flat: Option<f32>,
    /// How much is seen through what is put from now on, until this is set again: 0 is solid, 1 is
    /// not there. For what stands in the way. Its shadow stays.
    pub sheer: f32,
    /// How much is missing of the light on what is put from now on, until this is set again: 0 is
    /// nothing, 1 is all of it. For what stands in a cave. What shines by itself still does.
    pub gloom: f32,
    /// What is put down from now on throws no shadow: what somebody holds before their own eyes.
    pub airy: bool,
    /// How many times as wide as tall the window is.
    pub aspect: f32,
    /// The eye is far from everything: no shadows are kept finer for what is right before it.
    pub aloof: bool,
}

impl Easel {
    /// Gives a shape a name. Do this once.
    pub fn shape(&mut self, name: impl Into<String>, sculpt: Sculpt) {
        self.fresh.push((name.into(), sculpt));
    }
    pub fn knows(&self, name: &str) -> bool {
        self.shapes.contains_key(name) || self.fresh.iter().any(|(n, _)| n == name)
    }
    /// This shape is not needed any more.
    pub fn forget(&mut self, name: &str) {
        self.dropped.extend(self.shapes.remove(name).into_iter().flatten().map(|(_, mesh)| mesh.id()));
        self.fresh.retain(|f| f.0 != name);
    }
    /// This frame, that shape stands here.
    pub fn put(&mut self, name: &str, at: Transform, paint: Paint) {
        let veil = self.veil();
        self.queue.push((name.into(), at, paint, !self.airy, veil, 1.0 - self.gloom));
    }
    /// Solid is 0, so that everything else keeps the key it has without this.
    fn veil(&self) -> u32 {
        (self.sheer.clamp(0.0, 1.0) * VEILS).round() as u32
    }
    /// The same without a shadow, for small or bright things.
    pub fn put_light(&mut self, name: &str, at: Transform, paint: Paint) {
        let veil = self.veil();
        self.queue.push((name.into(), at, paint, false, veil, 1.0 - self.gloom));
    }
    /// This frame, a skin made with [`Sculpt::over`] stands here, and each bone is turned and moved
    /// so from where it is at rest.
    pub fn put_bent(&mut self, name: &str, at: Transform, bones: Vec<Transform>, paint: Paint, shadow: bool) {
        let veil = self.veil();
        self.bent.push((name.into(), at, paint, shadow && !self.airy, veil, 1.0 - self.gloom, bones));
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
    /// A floodlight that throws shadows, from here to there, `wide` in radians. The first two asked
    /// for are lit.
    pub fn spot(&mut self, at: Vec3, to: Vec3, color: Vec3, power: f32, reach: f32, wide: f32) {
        self.spots.push((Lit { at, color, power, reach }, to, wide));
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
    /// Throws away what waits to be drawn and says how many things that were: for weighing a
    /// game where there is no screen.
    pub fn sweep(&mut self) -> usize {
        // (They are known from now on, as if they had been made.)
        for (name, _) in std::mem::take(&mut self.fresh) {
            self.shapes.insert(name, Shapes::default());
        }
        self.lamps.clear();
        let many = self.queue.len() + self.bent.len();
        self.queue.clear();
        self.bent.clear();
        many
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
        let whole = key;
        let picture = (key.2 >> PICTURE_BIT) as usize;
        let key = (key.0, key.1, key.2 & ((1 << PICTURE_BIT) - 1));
        let (veil, key) = (key.2 >> VEIL_BIT, (key.0, key.1, key.2 & ((1 << VEIL_BIT) - 1)));
        let c = color_of(key);
        let (metal, key) = (key.2 & METAL_BIT != 0, (key.0, key.1, key.2 & !METAL_BIT));
        let grain = Surface::ALL.get(key.2 as usize % WET as usize).filter(|s| **s != Surface::Plain).map(|s| {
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
        let shiny = matches!(Surface::ALL.get(key.2 as usize % WET as usize), Some(Surface::Tiles | Surface::Panel | Surface::Lino | Surface::Sheet | Surface::Tread | Surface::Asphalt));
        let base = StandardMaterial { base_color: linear(c), base_color_texture: grain.as_ref().map(|g| g.0.clone()), normal_map_texture: grain.map(|g| g.1), perceptual_roughness: if key.2 >= WET { 0.16 } else if shiny { 0.38 } else { 0.72 }, reflectance: if key.2 >= WET { 0.75 } else { 0.35 }, ..default() };
        let mut made = match (key.0, key.2) {
            (_, MIST) => StandardMaterial { unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() },
            (0, SHINES) | (1, _) => StandardMaterial { base_color: linear(c), unlit: true, fog_enabled: false, ..default() },
            (2, _) => StandardMaterial { base_color: linear(c), unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() },
            (3, _) => StandardMaterial { metallic: 0.85, perceptual_roughness: 0.28, ..base },
            _ if metal => StandardMaterial { cull_mode: Some(Face::Back), metallic: 0.9, perceptual_roughness: 0.30, ..base },
            _ => StandardMaterial { cull_mode: Some(Face::Back), ..base },
        };
        if let Some((_, image)) = picture.checked_sub(1).and_then(|i| self.pictures.0.get(i)) {
            made.base_color_texture = Some(image.clone());
            made.alpha_mode = AlphaMode::Mask(0.5);
        }
        if veil > 0 && key.0 != 2 && key.2 != MIST {
            made.base_color.set_alpha(1.0 - veil as f32 / VEILS);
            made.alpha_mode = AlphaMode::Blend;
        }
        let m = materials.add(made);
        self.materials.insert(whole, m.clone());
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
        for (surface, mesh) in sculpt.meshes(&mut easel.pictures, &mut easel.masonry, images) {
            let material = easel.material(Paint::Own.key(surface), materials, images);
            for piece in apart(mesh, PIECE) {
                let mut e = commands.spawn((Built, Mesh3d(meshes.add(piece)), MeshMaterial3d(material.clone()), Transform::default()));
                if airy(surface) {
                    e.insert((NotShadowCaster, NotShadowReceiver));
                }
            }
        }
    }
    for (name, sculpt) in std::mem::take(&mut easel.fresh) {
        let shapes = sculpt.meshes(&mut easel.pictures, &mut easel.masonry, images).into_iter().map(|(s, m)| (s, meshes.add(m))).collect();
        if easel.shapes.contains_key(&name) {
            easel.forget(&name);
        }
        easel.shapes.insert(name, shapes);
    }
}

/// How something is painted where so much of the light gets to. What shines loses nothing.
fn dimmed(how: Paint, light: f32, surface: Stuff) -> Paint {
    if light > 0.995 || airy(surface) {
        return how;
    }
    match how {
        Paint::Own => Paint::Tint(Vec3::splat(light)),
        Paint::Tint(c) => Paint::Tint(c * light),
        Paint::Metal(c) => Paint::Metal(c * light),
        shines => shines,
    }
}

/// Turns what was asked for this frame into things on the screen.
#[allow(clippy::too_many_arguments)]
fn paint(
    mut commands: Commands,
    mut easel: ResMut<Easel>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut walls: ResMut<Assets<BrickMaterial>>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<Built>>,
    mut drawn: Query<(Entity, &Drawn, &Mesh3d, &mut Transform, &mut Visibility), (Without<Lamp>, Without<Eye>, Without<Bone>, Without<Beamer>)>,
    skins: Query<&Bones>,
    mut bones: Query<&mut Transform, (With<Bone>, Without<Beamer>)>,
    mut rests: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut lamps: Query<(&mut PointLight, &mut Transform, &mut Visibility), (With<Lamp>, Without<Eye>, Without<Bone>, Without<Beamer>)>,
    mut eyes: Query<&mut Transform, (With<Eye>, Without<Bone>, Without<Beamer>)>,
    mut beamers: Query<(&mut SpotLight, &mut Transform), With<Beamer>>,
    settings: Res<Settings>,
) {
    hang(&mut commands, &mut easel, &mut meshes, &mut materials, &mut images, &old);
    let mut free: HashMap<(AssetId<Mesh>, Key), Vec<Entity>> = HashMap::new();
    for (e, d, mesh, ..) in &drawn {
        free.entry((mesh.0.id(), d.0)).or_default().push(e);
    }
    for (name, at, how, shadow, veil, light) in std::mem::take(&mut easel.queue) {
        let Some(shapes) = easel.shapes.get(&name).cloned() else { continue };
        if !at.is_finite() {
            continue;
        }
        for (surface, mesh) in shapes {
            let mut key = dimmed(how, light, surface).key(surface);
            key.2 |= veil << VEIL_BIT;
            if !shadow {
                key.0 |= 128;
            }
            if let Some(e) = free.get_mut(&(mesh.id(), key)).and_then(Vec::pop) {
                if let Ok((.., mut t, mut seen)) = drawn.get_mut(e) {
                    t.set_if_neq(at);
                    seen.set_if_neq(Visibility::Inherited);
                }
                continue;
            }
            if surface & BRICK_BIT != 0 {
                let Some(material) = easel.masonry.material((key.0 & 127, key.1, key.2), &mut walls) else { continue };
                let mut e = commands.spawn((Drawn(key), Mesh3d(mesh), MeshMaterial3d(material), at));
                if !shadow || surface & 3 == Through::Sheer as u32 {
                    e.insert(NotShadowCaster);
                }
                continue;
            }
            let material = easel.material((key.0 & 127, key.1, key.2), &mut materials, &mut images);
            let mut e = commands.spawn((Drawn(key), Mesh3d(mesh), MeshMaterial3d(material), at));
            if !shadow || airy(surface) || matches!(how, Paint::Light(_) | Paint::Haze(_)) {
                e.insert((NotShadowCaster, NotShadowReceiver));
            }
        }
    }
    for (name, at, how, shadow, veil, light, pose) in std::mem::take(&mut easel.bent) {
        let Some(shapes) = easel.shapes.get(&name).cloned() else { continue };
        if !at.is_finite() || pose.iter().any(|b| !b.is_finite()) {
            continue;
        }
        for (surface, mesh) in shapes {
            let mut key = dimmed(how, light, surface).key(surface);
            key.2 |= veil << VEIL_BIT;
            if !shadow {
                key.0 |= 128;
            }
            if let Some(e) = free.get_mut(&(mesh.id(), key)).and_then(Vec::pop) {
                if let Ok((.., mut t, mut seen)) = drawn.get_mut(e) {
                    *t = at;
                    seen.set_if_neq(Visibility::Inherited);
                }
                for (b, to) in skins.get(e).into_iter().flat_map(|b| &b.0).zip(&pose) {
                    if let Ok(mut t) = bones.get_mut(*b) {
                        *t = *to;
                    }
                }
                continue;
            }
            let material = easel.material((key.0 & 127, key.1, key.2), &mut materials, &mut images);
            let rest = easel.rests.entry(pose.len()).or_insert_with(|| rests.add(SkinnedMeshInverseBindposes::from(vec![Mat4::IDENTITY; pose.len()]))).clone();
            // (Where a skin is seen follows its bones, not where it was made.)
            let e = commands.spawn((Drawn(key), Mesh3d(mesh), MeshMaterial3d(material), at, NoFrustumCulling)).id();
            let joints: Vec<Entity> = pose.iter().map(|b| commands.spawn((Bone, *b, ChildOf(e))).id()).collect();
            commands.entity(e).insert((Bones(joints.clone()), SkinnedMesh { inverse_bindposes: rest, joints }));
            if !shadow || airy(surface) || matches!(how, Paint::Light(_) | Paint::Haze(_)) {
                commands.entity(e).insert((NotShadowCaster, NotShadowReceiver));
            }
        }
    }
    // Those left over wait out of sight; when there are many, they go.
    let dropped = std::mem::take(&mut easel.dropped);
    for ((mesh, _), spare) in free {
        for (i, e) in spare.into_iter().enumerate() {
            if i > 24 || dropped.contains(&mesh) {
                commands.entity(e).despawn();
            } else if let Ok((.., mut seen)) = drawn.get_mut(e) {
                seen.set_if_neq(Visibility::Hidden);
            }
        }
    }
    let eye = easel.eye;
    for mut t in &mut eyes {
        // (The sky needs the near end some way off; so the eye stands back as far.)
        t.set_if_neq(easel.flat.map_or(eye, |tall| eye * Transform::from_xyz(0.0, 0.0, tall * FLAT_NEAR)));
    }
    let mut lit = std::mem::take(&mut easel.lamps);
    let worth = |l: &Lit| l.power * l.color.max_element() / (4.0 + l.at.distance_squared(eye.translation + eye.forward() * 4.0));
    lit.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
    let mut lit = lit.into_iter().take(LAMPS_AT[settings.pick("quality").min(3)]);
    for (mut light, mut at, mut seen) in &mut lamps {
        match lit.next() {
            Some(l) => {
                seen.set_if_neq(Visibility::Inherited);
                at.translation = l.at;
                (light.color, light.intensity, light.range) = (linear(l.color), l.power * 1000.0, l.reach);
            }
            // (Out is not enough: a dark lamp is still reckoned with on all it could reach.)
            None => { seen.set_if_neq(Visibility::Hidden); }
        }
    }
    let shadows = settings.on("shadows") && settings.pick("quality") > 1;
    let mut spots = std::mem::take(&mut easel.spots).into_iter();
    for (mut light, mut at) in &mut beamers {
        match spots.next() {
            Some((l, to, wide)) => {
                *at = facing(l.at, to - l.at);
                (light.color, light.intensity, light.range) = (linear(l.color), l.power * 1000.0, l.reach);
                (light.outer_angle, light.inner_angle) = (wide, wide * 0.7);
                if light.shadow_maps_enabled != shadows {
                    light.shadow_maps_enabled = shadows;
                }
            }
            None if light.intensity > 0.0 => (light.intensity, light.shadow_maps_enabled) = (0.0, false),
            None => {}
        }
    }
}

const LAMPS: usize = 14;
/// Where a flat view begins, in shares of its height.
const FLAT_NEAR: f32 = 1.1;
/// And how many of them burn, by QUALITY: every point near one pays for it.
const LAMPS_AT: [usize; 4] = [4, 7, 10, LAMPS];
/// Lights that throw shadows, besides the sun.
const BEAMERS: usize = 2;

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
            let shapes = sculpt.meshes(&mut easel.pictures, &mut easel.masonry, images).into_iter().map(|(s, m)| (s, meshes.add(m))).collect();
            easel.shapes.insert(name, shapes);
        }
    }
    for (name, at, how, shadow, ..) in queue {
        // (Walls need a material of their own, which the shelf does not have.)
        for (surface, mesh) in easel.shapes.get(&name).cloned().unwrap_or_default().into_iter().filter(|s| s.0 & BRICK_BIT == 0) {
            let material = easel.material(how.key(surface), materials, images);
            let mut e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), at, ChildOf(root)));
            if !shadow || airy(surface) || matches!(how, Paint::Light(_) | Paint::Haze(_)) {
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
        Small,
        Camera3d::default(),
        bevy::core_pipeline::prepass::DepthPrepass,
        Msaa::Off,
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
        commands.spawn((Lamp, PointLight { intensity: 0.0, radius: 0.1, ..default() }, Transform::default(), Visibility::Hidden));
    }
    for _ in 0..BEAMERS {
        commands.spawn((Beamer, SpotLight { intensity: 0.0, radius: 0.1, shadow_depth_bias: 0.02, ..default() }, Transform::default()));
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
    mut had: Local<Option<(String, [f32; 13], bool, bool)>>,
) {
    let done = easel.making.as_ref().and_then(|d| d.try_lock().ok()?.take());
    if let Some((name, maps)) = done {
        easel.skies.insert(name, [images.add(maps.sky), images.add(maps.specular), images.add(maps.diffuse)]);
        easel.making = None;
    }
    let Some(air) = easel.air.clone() else { return };
    if !easel.skies.contains_key(&air.name) && easel.making.is_none() {
        if easel.skies.len() >= SKIES {
            let worn = easel.wearing.clone();
            easel.skies.retain(|name, _| Some(name) == worn.as_ref());
        }
        let desk = Desk::default();
        easel.making = Some(desk.clone());
        let (name, sky) = (air.name.clone(), air.sky.clone());
        std::thread::spawn(move || {
            let maps = sky_maps(&*sky, 320);
            *desk.lock().unwrap_or_else(|e| e.into_inner()) = Some((name, maps));
        });
    }
    // A sky that goes on changing wears the one before while the next is made, but its sun does not wait.
    let family = |name: &str| name.split(' ').next().map(str::to_string);
    let worn = if easel.skies.contains_key(&air.name) { air.name.clone() } else {
        match easel.wearing.clone().filter(|w| family(w) == family(&air.name) && easel.skies.contains_key(w)) {
            Some(w) => w,
            None => return,
        }
    };
    let shadows = settings.on("shadows") && settings.pick("quality") > 0;
    let now = (worn.clone(), air.numbers(), shadows, settings.pick("quality") > 2);
    if had.as_ref() == Some(&now) {
        return;
    }
    *had = Some(now);
    let [sky, specular, diffuse] = easel.skies[&worn].clone();
    easel.wearing = Some(worn);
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
        let fine = settings.pick("quality") > 2;
        if easel.aloof {
            let far = air.shadow_far * if fine { 1.0 } else { 0.75 };
            commands.entity(e).insert(CascadeShadowConfigBuilder { num_cascades: if fine { 2 } else { 1 }, minimum_distance: 4.0, maximum_distance: far, first_cascade_far_bound: if fine { far * 0.5 } else { far }, overlap_proportion: 0.15 }.build());
            continue;
        }
        commands.entity(e).insert(CascadeShadowConfigBuilder { num_cascades: if fine { 3 } else { 1 }, minimum_distance: 0.1, maximum_distance: if fine { air.shadow_far } else { air.shadow_far * 0.4 }, first_cascade_far_bound: if fine { air.shadow_far * 0.12 } else { air.shadow_far * 0.4 }, overlap_proportion: 0.2 }.build());
    }
}

/// The picture settings, as they are changed.
fn develop(
    mut commands: Commands,
    settings: Res<Settings>,
    pixels: Res<Pixels>,
    mut easel: ResMut<Easel>,
    mut eyes: Query<(Entity, &mut Projection, &mut ColorGrading, &mut Camera), With<Eye>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut map: ResMut<DirectionalLightShadowMap>,
    mut light_by: ResMut<Light>,
    mut had: Local<Option<bool>>,
) {
    let Ok(window) = windows.single() else { return };
    easel.aspect = easel.frame.map_or(1.0, |f| f.width() / f.height().max(1e-3)) * window.width() / window.height().max(1.0);
    for (e, mut projection, mut grade, mut camera) in &mut eyes {
        // (A smaller picture has its part in the same place.)
        let whole = if pixels.0.min_element() > 0 { pixels.0 } else { window.physical_size() }.as_vec2();
        let part = easel.frame.map(|f| {
            let (at, size) = ((f.min * whole).as_uvec2(), (f.size() * whole).as_uvec2().max(UVec2::splat(8)));
            let at = at.min(whole.as_uvec2().saturating_sub(size));
            Viewport { physical_position: at, physical_size: size, ..default() }
        });
        let same = match (&part, &camera.viewport) {
            (Some(a), Some(b)) => a.physical_position == b.physical_position && a.physical_size == b.physical_size,
            (None, None) => true,
            _ => false,
        };
        if !same {
            camera.viewport = part;
        }
        let shape = easel.frame.map_or(Vec2::ONE, |f| f.size()) * Vec2::new(window.width(), window.height());
        if let Some(tall) = easel.flat {
            let wanted = OrthographicProjection { near: tall * FLAT_NEAR, far: 2_000.0, scaling_mode: ScalingMode::FixedVertical { viewport_height: tall }, ..OrthographicProjection::default_3d() };
            if !matches!(&*projection, Projection::Orthographic(o) if o.near == wanted.near) {
                *projection = Projection::Orthographic(wanted);
            }
        } else if !matches!(&*projection, Projection::Perspective(_)) {
            *projection = Projection::Perspective(PerspectiveProjection { near: 0.05, far: 4_000.0, ..default() });
        }
        if let Projection::Perspective(p) = &mut *projection {
            // The setting is how wide a 16:9 screen sees; wider screens see more, not less.
            let wide = (settings.get("fov") + easel.wider).clamp(30.0, 140.0).to_radians();
            let tall = 2.0 * ((wide * 0.5).tan() * 9.0 / 16.0).atan();
            let tall = if shape.x < shape.y { 2.0 * ((wide * 0.5).tan() * shape.y / shape.x.max(1.0) * 0.8).atan().min(1.2) } else { tall };
            easel.fov = tall;
            if (p.fov - tall).abs() > 1e-4 {
                p.fov = tall;
            }
        }
        let light = (settings.get("brightness").log2() + (easel.dim.max(0.001)).log2() * 1.4).max(-12.0);
        if grade.global.exposure != light {
            grade.global.exposure = light;
        }
        if settings.is_changed() || *had != Some(easel.corners) {
            *had = Some(easel.corners);
            let q = settings.pick("quality");
            grade.global.post_saturation = 1.1 * settings.get("color");
            if q > 0 {
                commands.entity(e).insert(Hdr);
            } else {
                commands.entity(e).remove::<Hdr>();
            }
            commands.entity(e).insert(if q > 1 { ShadowFilteringMethod::Gaussian } else { ShadowFilteringMethod::Hardware2x2 });
            // (Corners are darkened from what is seen, at the best quality only.)
            let corners = easel.corners && q == 3;
            commands.entity(e).insert(Fxaa { enabled: q > 0, ..default() });
            if corners {
                commands.entity(e).insert(ScreenSpaceAmbientOcclusion { quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Medium, ..default() });
            } else {
                commands.entity(e).remove::<(ScreenSpaceAmbientOcclusion, NormalPrepass)>();
            }
            // (The depth stays: what is hidden is then not lit, a tenth of the frame.)
            commands.entity(e).insert(DepthPrepass);
            if q > 0 && settings.get("bloom") > 0.0 {
                commands.entity(e).insert(glow(0.17 * settings.get("bloom")));
            } else {
                commands.entity(e).remove::<Bloom>();
            }
            map.size = if q == 3 { 2048 } else { 1024 };
            // (Without shadows there is little for the better light to do.)
            light_by.set_if_neq(if q == 0 { Light::Short } else { Light::Swift });
        }
    }
}

/// How many pixels the world gets: SHARPNESS as it is set, and fewer while there is no time for them.
fn pixels(settings: Res<Settings>, mut share: ResMut<Share>) {
    share.set_if_neq(Share { chosen: settings.get("sharpness"), auto: settings.on("smooth") });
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
        let cost = costs.entry(names.get(mesh).cloned().unwrap_or_else(|| format!("(standing) {triangles} each"))).or_default();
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
        app.add_plugins(BricksPlugin).init_resource::<Easel>()
            .insert_resource(GlobalAmbientLight::NONE)
            .add_systems(Startup, set_up)
            .add_plugins((SwiftPlugin, SmallPlugin, FrugalPlugin))
            .add_systems(PreUpdate, (pixels, keep_pace.run_if(playing)))
            .add_systems(PostUpdate, (breathe, develop, paint).before(TransformSystems::Propagate).before(bevy::asset::AssetEventSystems));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
