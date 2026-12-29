//! What is seen through the windows: nine places to have a studio in. The shapes are made here;
//! what they look like up close is worked out in `outside.wesl`.

use crate::{
    ink::{cloud, hash, hex},
    shape::*,
    studio::Room,
};
use bevy::{
    asset::{RenderAssetUsages, uuid_handle},
    camera::visibility::{NoFrustumCulling, RenderLayers},
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};
use oz_engine::lod::{AsItIs, Elsewhere};
use std::f32::consts::{PI, TAU};

const SHADER: Handle<Shader> = uuid_handle!("6e1c0b7a-52d3-4f0e-9a4d-0c1f6b7e2d91");

// (What the derive writes has a function nobody calls.)
#[allow(dead_code)]
mod scene {
    use bevy::{math::Vec4, render::render_resource::ShaderType};

    /// The light and air of a place, as the shader knows it.
    #[derive(ShaderType, Clone, Copy, Debug, Default)]
    pub struct Scene {
        pub sun: Vec4,
        pub sun_color: Vec4,
        pub up: Vec4,
        pub mid: Vec4,
        pub down: Vec4,
        pub what: Vec4,
    }
}
pub use scene::Scene;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct Outside {
    #[uniform(0)]
    scene: Scene,
    blend: bool,
}

impl Material for Outside {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.blend { AlphaMode::Blend } else { AlphaMode::Opaque }
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialPipeline, pipe: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        pipe.primitive.cull_mode = None;
        Ok(())
    }
}

/// Something that wants to look like part of a [`Scene`].
#[derive(Component, Clone, Copy)]
pub struct Wants(Scene, bool);

pub fn install(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Outside>::default()).add_systems(PostUpdate, dress);
    // (For pictures: the shader as it is on the disk now, to try things without building.)
    let words = std::env::var("NIGHTPATCH_WGSL").ok().filter(|_| crate::shots::wanted()).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_else(|| include_str!("outside.wesl").into());
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&SHADER, Shader::from_wesl(words, "outside.wesl"));
}

fn dress(mut commands: Commands, new: Query<(Entity, &Wants), Added<Wants>>, mut all: ResMut<Assets<Outside>>) {
    for (e, w) in &new {
        commands.entity(e).try_insert(MeshMaterial3d(all.add(Outside { scene: w.0, blend: w.1 })));
    }
}

/// Only the player's own eyes see this: not the camera that takes catalogue pictures.
pub const LAYER: usize = 1;
/// And this one is of what falls past them, which moves and so is never painted.
pub const FALLING: usize = 2;

/// What is drawn, as `outside.wesl` counts it.
const SKY: f32 = 0.0;
const FACADE: f32 = 1.0;
const GROUND: f32 = 2.0;
const WATER: f32 = 3.0;
const GREEN: f32 = 4.0;
const STREET: f32 = 5.0;
const PLANET: f32 = 6.0;
const RINGS: f32 = 7.0;
const SOLID: f32 = 8.0;

/// The light and air of a place.
pub struct View {
    pub sky: Vec3,
    /// How much of the sky gets into the room.
    pub spill: f32,
    pub sun: Vec3,
    pub sun_light: f32,
    /// How high the sun or moon stands, radians.
    pub high: f32,
    pub haze: Vec3,
    pub far: f32,
    /// From straight up, over the horizon, to straight down.
    dome: [u32; 3],
    /// How strong the sun is out there, how big it looks, how cloudy it is, how far one sees.
    air: [f32; 4],
}

pub fn look(kind: u8) -> View {
    let v = |sky, spill, sun, sun_light, high, haze, far, dome, air| View { sky: hex(sky), spill, sun: hex(sun), sun_light, high, haze: hex(haze), far, dome, air };
    match kind {
        0 => v(0x7f8cff, 0.5, 0xb9c6ff, 60.0, 0.42, 0x1a1a38, 420.0, [0x0c1430, 0x5c4c5c, 0x16141c], [0.10, 0.026, 0.46, 620.0]),
        1 => v(0x7f9ac0, 0.45, 0x8fa6c8, 0.0, 0.8, 0x1b2532, 190.0, [0x1c2430, 0x5a5254, 0x14161c], [0.03, 0.0, 1.0, 270.0]),
        2 => v(0x9fd0c0, 0.9, 0xffdca8, 2600.0, 0.5, 0x5a7068, 130.0, [0x3a70b0, 0xc4d2cc, 0x3c4a38], [2.3, 0.013, 0.5, 380.0]),
        3 => v(0xffb48a, 1.5, 0xffb878, 5200.0, 0.26, 0xe08a6a, 700.0, [0x2f5ea8, 0xf2c4a0, 0x6a7a80], [2.2, 0.017, 0.5, 1700.0]),
        4 => v(0x9fc0ff, 0.9, 0xc4d4ff, 420.0, 0.5, 0x3a4a6a, 220.0, [0x0a1226, 0x2c3c5e, 0x222c44], [0.34, 0.026, 0.34, 900.0]),
        5 => v(0x8a9cff, 0.35, 0xfff0dc, 2600.0, 0.55, 0x000000, 4000.0, [0x010104, 0x020206, 0x010104], [2.0, 0.010, 0.0, 1.0e7]),
        6 => v(0xffb37a, 1.1, 0xffbe84, 3400.0, 0.24, 0xc98a6a, 600.0, [0x3a5a9c, 0xf0bc90, 0x9a7458], [2.3, 0.017, 0.36, 1300.0]),
        7 => v(0x2fb8e0, 0.9, 0x9fe8ff, 700.0, 1.2, 0x06384a, 75.0, [0x2a9ab8, 0x0a4a62, 0x031a28], [0.55, 0.0, 0.0, 34.0]),
        _ => v(0xbfe0ff, 2.2, 0xfff0d4, 9000.0, 0.72, 0xb8d4e6, 800.0, [0x2f6ac0, 0xbcd8ea, 0x7a8a6a], [2.7, 0.012, 0.54, 1500.0]),
    }
}

/// The way to the sun: always in at the first window there is.
pub fn sun_way(room: &Room, high: f32) -> Vec3 {
    let n = room.windows.iter().position(|w| *w > 0).unwrap_or(0);
    let flat = [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X][n];
    let side = flat.cross(Vec3::Y);
    ((flat + side * 0.42).normalize() * high.cos() + Vec3::Y * high.sin()).normalize()
}

/// Falls (or rises) for ever, `high` metres round and round.
#[derive(Component)]
pub struct Weather {
    pub speed: f32,
    pub high: f32,
    pub sway: f32,
}

/// Turns slowly.
#[derive(Component)]
pub struct Drift(pub Vec3, pub f32);

pub fn weather(time: Res<Time>, mut falling: Query<(&Weather, &mut Transform), Without<Drift>>, mut drifting: Query<(&Drift, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (w, mut at) in &mut falling {
        at.translation.y = -(t * w.speed).rem_euclid(w.high);
        at.translation.x = (t * 0.7).sin() * w.sway;
    }
    for (d, mut at) in &mut drifting {
        at.rotation *= Quat::from_axis_angle(d.0, d.1 * time.delta_secs());
    }
}

/// Somewhere round the room, never in it: `n`th of many, between two distances.
fn around(n: i32, near: f32, far: f32, seed: i32) -> Vec3 {
    let a = n as f32 * 2.399_963 + hash(n, seed) * 0.8;
    let r = near + (far - near) * hash(n, seed + 1).powf(0.7);
    Vec3::new(a.cos() * r, 0.0, a.sin() * r)
}

/// Corners, one after another, for whatever needs its own.
#[derive(Default)]
struct Raw {
    at: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Raw {
    fn quad(&mut self, c: [Vec3; 4], n: Vec3, uv: [[f32; 2]; 4], color: [f32; 4]) {
        let i = self.at.len() as u32;
        self.at.extend(c.map(|p| p.to_array()));
        self.normal.extend([n.to_array(); 4]);
        self.uv.extend(uv);
        self.color.extend([color; 4]);
        self.index.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    /// A card with leaves on it, `side` and `up` from its foot or middle.
    fn card(&mut self, foot: Vec3, side: Vec3, up: Vec3, n: Vec3, color: Vec3, seed: f32, sort: f32) {
        self.quad([foot - side, foot + side, foot + side + up, foot - side + up], n, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], [color.x, color.y, seed, sort]);
    }
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
            .with_inserted_indices(Indices::U32(self.index))
    }
}

/// Sorts of green, as the shader tells them apart.
const LEAVES: f32 = 1.0;
const NEEDLES: f32 = 0.6;
const GRASS: f32 = 0.2;

/// Rolling ground, finer near the house.
fn land(reach: f32, cells: i32, height: &dyn Fn(Vec2) -> f32) -> Mesh {
    let f = |v: i32| { let t = v as f32 / cells as f32 * 2.0 - 1.0; t.abs().powf(2.2) * t.signum() * reach };
    let mut raw = Raw::default();
    let n = cells + 1;
    for i in 0..n {
        for k in 0..n {
            let q = Vec2::new(f(i), f(k));
            raw.at.push([q.x, height(q), q.y]);
        }
    }
    let p = |i: i32, k: i32| Vec3::from(raw.at[(i.clamp(0, cells) * n + k.clamp(0, cells)) as usize]);
    for i in 0..n {
        for k in 0..n {
            raw.normal.push((p(i, k + 1) - p(i, k - 1)).cross(p(i + 1, k) - p(i - 1, k)).normalize_or(Vec3::Y).to_array());
        }
    }
    for i in 0..cells {
        for k in 0..cells {
            let a = (i * n + k) as u32;
            let n = n as u32;
            raw.index.extend([a, a + 1, a + n + 1, a, a + n + 1, a + n]);
        }
    }
    raw.uv = vec![[0.0; 2]; raw.at.len()];
    raw.color = vec![[1.0; 4]; raw.at.len()];
    raw.mesh()
}

/// Crests and valleys, 0 to about 1.
fn ridge(p: Vec2) -> f32 {
    let (mut sum, mut k, mut p, mut w) = (0.0, 0.55, p + 300.0, 1.0f32);
    for _ in 0..5 {
        let r = 1.0 - (cloud(p, 1 << 20, 1) * 4.0 - 1.0).abs();
        sum += r * r * k * w;
        w = (r * 1.4).clamp(0.2, 1.0);
        k *= 0.5;
        p = p * 2.07 + 11.0;
    }
    sum
}

fn any_way(n: i32, k: i32) -> Vec3 {
    let y = hash(n, k * 3 + 1) * 2.0 - 1.0;
    let a = hash(n, k * 3 + 2) * TAU;
    let r = (1.0 - y * y).max(0.0).sqrt();
    Vec3::new(a.cos() * r, y, a.sin() * r)
}

/// A tree with leaves.
fn leafy(s: &mut Shape, green: &mut Raw, p: Vec3, high: f32, tone: Vec3, n: i32, near: bool) {
    let bark = hex(0x6b5442);
    let lean = Vec3::new(hash(n, 60) - 0.5, 0.0, hash(n, 61) - 0.5) * high * 0.12;
    s.tube(Matte, &[p - Vec3::Y * 0.3, p + lean * 0.3 + Vec3::Y * high * 0.3, p + lean + Vec3::Y * high * 0.72], |t| high * 0.03 * (1.25 - t), 8, bark);
    let mid = p + lean + Vec3::Y * high * 0.66;
    for k in 0..if near { 7 } else { 3 } {
        let d = any_way(n, k + 40);
        let from = p + lean * 0.6 + Vec3::Y * high * (0.32 + 0.05 * k as f32);
        s.stick(Matte, from, mid + Vec3::new(d.x, d.y * 0.4, d.z) * high * 0.24, high * 0.008, bark);
    }
    // Clumps make a crown, cards make a clump.
    let (clumps, cards, wide) = if near { (13, 13, 0.095) } else { (7, 7, 0.17) };
    for c in 0..clumps {
        let d = any_way(n, c);
        let o = Vec3::new(d.x * 0.27, d.y.max(-0.55) * 0.24, d.z * 0.27) * high;
        for k in 0..cards {
            let q = any_way(n * 31 + c, k);
            let at = mid + o + q * high * 0.115;
            let normal = (at - (mid - Vec3::Y * high * 0.12)).normalize_or(Vec3::Y);
            let face = (q + normal * 0.5).normalize_or(Vec3::Y);
            let side = face.any_orthonormal_vector();
            let up = face.cross(side);
            let size = high * wide * (0.8 + 0.5 * hash(n + c, k));
            let t = tone * (0.75 + 0.5 * hash(c, n));
            green.card(at - up * size, side * size, up * size * 2.0, normal, t, hash(k, c + n), LEAVES);
        }
    }
}

/// A fir.
fn fir(s: &mut Shape, green: &mut Raw, p: Vec3, high: f32, tone: Vec3, n: i32, near: bool) {
    s.stick(Matte, p - Vec3::Y * 0.3, p + Vec3::Y * high * 0.97, high * 0.011, hex(0x4a382c));
    let (layers, arms) = if near { (17, 9) } else { (10, 6) };
    for l in 0..layers {
        let t = l as f32 / layers as f32;
        let y = high * (0.13 + 0.85 * t);
        let long = high * (0.25 * (1.0 - t).powf(0.85) + 0.018) * (0.85 + 0.3 * hash(n, l));
        for k in 0..arms {
            let a = (k as f32 + hash(l, n)) / arms as f32 * TAU + l as f32 * 0.7;
            let out = Vec3::new(a.cos(), -0.16 - 0.34 * (1.0 - t) + 0.5 * t * t, a.sin()).normalize() * long * (0.8 + 0.4 * hash(k, n + l));
            let side = out.cross(Vec3::Y).normalize_or(Vec3::X) * long * if near { 0.34 } else { 0.5 };
            green.card(p + Vec3::Y * y, side, out, (Vec3::Y * 0.7 + out.normalize()).normalize(), tone * (0.7 + 0.5 * hash(l, k + n)), hash(k, l), NEEDLES);
        }
    }
}

fn palm(s: &mut Shape, green: &mut Raw, p: Vec3, bend: Vec3, high: f32, n: i32) {
    let line: Vec<Vec3> = (0..=14).map(|k| { let t = k as f32 / 14.0; p + bend * t * t + Vec3::Y * high * t }).collect();
    s.tube(Matte, &line, |t| 0.17 - 0.07 * t + if (t * 14.0).fract() < 0.5 { 0.012 } else { 0.0 }, 10, hex(0x8a7058));
    let top = line[14];
    for k in 0..19 {
        let a = k as f32 * 2.399_963;
        let lift = 1.05 - k as f32 * 0.085;
        let mut dir = Vec3::new(a.cos(), lift, a.sin()).normalize();
        let mut at = top;
        let long = 2.6 + 0.7 * hash(n, k);
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        for q in 0..5 {
            let up = dir * long / 5.0;
            let wide = 0.48 * ((q as f32 + 0.7) / 5.0 * PI).sin().max(0.2);
            let tone = hex(0x5c8a38) * (0.55 + 0.5 * hash(k, n)) + if k > 15 { Vec3::new(0.10, 0.05, 0.0) } else { Vec3::ZERO };
            // Folded along its middle.
            for f in [-1.0, 1.0] {
                let out = (side * f - Vec3::Y * 0.45).normalize();
                green.quad([at, at + out * wide, at + up + out * wide, at + up], (Vec3::Y + dir).normalize(), [[0.5, 0.0], [0.5 + 0.5 * f, 0.0], [0.5 + 0.5 * f, 0.5], [0.5, 0.5]], [tone.x, tone.y, hash(k, q), NEEDLES]);
            }
            at += up;
            dir = (dir - Vec3::Y * 0.30).normalize();
        }
    }
    for k in 0..5 {
        s.ball(Matte, top + any_way(n, k + 9) * 0.22 - Vec3::Y * 0.18, Vec3::splat(0.24), hex(0x5a3f24));
    }
}

fn turf(green: &mut Raw, count: i32, near: f32, far: f32, high: f32, tone: Vec3, height: &dyn Fn(Vec2) -> f32) {
    for n in 0..count {
        let p = around(n, near, far, 141);
        let p = p.with_y(height(p.xz()) - 0.03);
        let a = hash(n, 3) * PI;
        let h = high * (0.6 + 0.8 * hash(n, 4));
        let t = tone * (0.7 + 0.6 * cloud(p.xz() * 0.4, 1 << 20, 2));
        for b in [a, a + 1.57] {
            green.card(p, Vec3::new(b.cos(), 0.0, b.sin()) * h * 0.75, Vec3::Y * h, Vec3::Y, t, hash(n, 5), GRASS);
        }
    }
}

/// How streets divide a town, as the shader knows it, and how far down they are.
const BLOCK: Vec2 = Vec2::new(78.0, 62.0);
const FOOT: f32 = -95.0;

fn tower(m: &mut Raw, mid: Vec3, size: Vec2, foot: f32, top: f32, seed: i32, style: f32) {
    for (n, (out, along, l, b)) in [(Vec3::Z, Vec3::X, size.x, size.y), (Vec3::NEG_Z, Vec3::NEG_X, size.x, size.y), (Vec3::X, Vec3::NEG_Z, size.y, size.x), (Vec3::NEG_X, Vec3::Z, size.y, size.x)].into_iter().enumerate() {
        let p = mid.with_y(0.0) + out * b * 0.5;
        let c = [p - along * l * 0.5 + Vec3::Y * foot, p + along * l * 0.5 + Vec3::Y * foot, p + along * l * 0.5 + Vec3::Y * top, p - along * l * 0.5 + Vec3::Y * top];
        let u = n as f32 * 210.0;
        m.quad(c, out, [[u, foot - FOOT], [u + l, foot - FOOT], [u + l, top - FOOT], [u, top - FOOT]], [(seed.rem_euclid(4096)) as f32 / 4095.0, style, 0.0, 1.0]);
    }
}

fn town(s: &mut Shape, m: &mut Raw, ahead: Vec3, own: Vec2) {
    // Where the tall ones are: out of the first window, a few streets away.
    let middle = (ahead * 270.0 + ahead.cross(Vec3::Y) * 60.0).xz();
    for i in -13..=13i32 {
        for k in -15..=15i32 {
            if i == 0 && k == 0 {
                tower(m, Vec3::ZERO, own, FOOT, -0.8, 77, 0.4);
                continue;
            }
            let seed = i * 97 + k * 389;
            let block = Vec2::new(i as f32, k as f32) * BLOCK;
            let lot = BLOCK - 21.0;
            if hash(seed, 1) > 0.95 {
                // Now and then a square with trees.
                for t in 0..14 {
                    let p = block + Vec2::new(hash(seed, t) - 0.5, hash(t, seed) - 0.5) * lot;
                    s.ball(Matte, Vec3::new(p.x, FOOT + 4.0, p.y), Vec3::new(8.0, 7.0, 8.0), hex(0x2a3a20));
                }
                continue;
            }
            let split = [(1, 1), (2, 1), (2, 2), (3, 2), (2, 2), (3, 1)][(hash(seed, 2) * 5.99) as usize];
            for a in 0..split.0 {
                for b in 0..split.1 {
                    let n = seed * 11 + a * 3 + b * 7;
                    let cell = lot / Vec2::new(split.0 as f32, split.1 as f32);
                    let size = cell - 1.0 - 4.0 * Vec2::new(hash(n, 3), hash(n, 4)) * (cell / 24.0).min(Vec2::ONE);
                    let at = block - lot * 0.5 + cell * (Vec2::new(a as f32, b as f32) + 0.5);
                    let tall = (-(at - middle).length_squared() / (210.0f32 * 210.0)).exp();
                    let r = hash(n, 5);
                    let mut high = 16.0 + 62.0 * r.powf(1.5) + tall * (30.0 + 130.0 * hash(n, 6).powf(1.7));
                    if size.min_element() < 15.0 { high = high.min(74.0) }
                    if at.length() < 105.0 { high = high.min(70.0 + 50.0 * hash(n, 7).powi(3)) }
                    let style = if high > 105.0 { 0.45 + 0.55 * hash(n, 8) } else { hash(n, 8) * 0.8 };
                    let mid = Vec3::new(at.x, 0.0, at.y);
                    let near = at.length() < 330.0;
                    // Tall ones step back as they climb.
                    let steps = if high > 80.0 && hash(n, 9) > 0.35 { 3 } else if high > 45.0 && hash(n, 9) > 0.5 { 2 } else { 1 };
                    let (mut foot, mut sz) = (FOOT, size);
                    for q in 0..steps {
                        let top = FOOT + high * [[1.0, 1.0, 1.0], [0.72, 1.0, 1.0], [0.5, 0.82, 1.0]][steps - 1][q];
                        tower(m, mid, sz, foot, top, n, style);
                        s.slab(Matte, mid.with_y(top - 0.3), Vec3::new(sz.x + 0.5, 0.8, sz.y + 0.5), 0.0, hex(0x3a3a3e) * (0.6 + 0.6 * hash(n, 10)));
                        if q + 1 == steps {
                            let roof = hex(0x4a4a4e);
                            for j in 0..if near { 5 } else { 1 } {
                                let o = Vec2::new(hash(n, 20 + j) - 0.5, hash(n, 30 + j) - 0.5) * sz * 0.66;
                                let b = Vec3::new(1.6 + 3.5 * hash(n, 40 + j), 1.2 + 2.6 * hash(n, 50 + j), 1.6 + 3.0 * hash(n, 60 + j));
                                s.slab(Matte, mid + Vec3::new(o.x, top + b.y * 0.5, o.y), b, 0.0, roof * (0.6 + 0.7 * hash(j, n)));
                            }
                            if near && style < 0.28 {
                                // A water tank on legs.
                                let o = mid + Vec3::new(sz.x * 0.28, top, -sz.y * 0.25);
                                for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { s.stick(Matte, o + Vec3::new(x, 0.0, z), o + Vec3::new(x, 2.4, z), 0.12, roof); }
                                s.lathe(Matte, o + Vec3::Y * 2.4, &[(0.0, 0.0), (1.7, 0.0), (1.7, 3.0), (0.0, 4.2)], 14, 0.0, hex(0x5b4030));
                            }
                            if high > 112.0 {
                                let c = hex([0xfff1df, 0xffb066, 0x7fb2ff, 0xff4dc4, 0x3dffb0][(hash(n, 12) * 4.99) as usize]) * 1.3;
                                if hash(n, 11) > 0.45 {
                                    for (x, z, sx, sz2) in [(0.0, 1.0, 1.0, 0.0), (0.0, -1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 1.0), (-1.0, 0.0, 0.0, 1.0)] {
                                        s.slab(Glow, mid + Vec3::new(x * (sz.x * 0.5 + 0.35), top - 1.4, z * (sz.y * 0.5 + 0.35)), Vec3::new(sx * sz.x + 0.3, 0.45, sz2 * sz.y + 0.3), 0.0, c);
                                    }
                                }
                                let mast = 10.0 + 22.0 * hash(n, 13);
                                s.stick(Matte, mid.with_y(top), mid.with_y(top + mast * 0.6), 0.45, roof).stick(Matte, mid.with_y(top + mast * 0.6), mid.with_y(top + mast), 0.16, roof);
                                for y in [0.6, 1.0] { far_dot(s, mid.with_y(top + mast * y), 0.42, hex(0xff2a2a) * 1.5); }
                            }
                            // A sign on the roof of a low one, facing us.
                            if near && high < 88.0 && hash(n, 14) > 0.93 {
                                let way = -mid.normalize();
                                let c = hex([0xff4dc4, 0x2fe6ff, 0xff8a3a, 0xff3040, 0x3dffb0][(hash(n, 15) * 4.99) as usize]);
                                s.with(Transform::from_translation(mid.with_y(top + 4.5)).looking_to(-way, Vec3::Y), |s| {
                                    for x in [-3.6, 0.0, 3.6] { s.stick(Matte, Vec3::new(x, -4.6, -1.2), Vec3::new(x, 1.8, -0.2), 0.1, roof); }
                                    let pts = |w: f32, h: f32| [(-w, -h), (w, -h), (w, h), (-w, h), (-w, -h)].map(|(x, y)| Vec3::new(x, y, 0.0));
                                    s.tube(Glow, &pts(4.6, 2.0), |_| 0.13, 6, c * 0.9);
                                    for j in 0..5 { let x = -3.4 + j as f32 * 1.7; let y = 1.1; match (hash(n, 70 + j) * 4.0) as u8 { 0 => { s.tube(Glow, &[Vec3::new(x - 0.5, -y, 0.0), Vec3::new(x, y, 0.0), Vec3::new(x + 0.5, -y, 0.0)], |_| 0.14, 6, c); } 1 => { s.tube(Glow, &(0..=12).map(|q| { let a = q as f32 / 12.0 * TAU; Vec3::new(x + a.cos() * 0.55, a.sin() * y, 0.0) }).collect::<Vec<_>>(), |_| 0.14, 6, c); } 2 => { s.tube(Glow, &[Vec3::new(x + 0.5, y, 0.0), Vec3::new(x - 0.5, y, 0.0), Vec3::new(x - 0.5, -y, 0.0), Vec3::new(x + 0.5, -y, 0.0)], |_| 0.14, 6, c); } _ => { s.tube(Glow, &[Vec3::new(x - 0.5, -y, 0.0), Vec3::new(x - 0.5, y, 0.0), Vec3::new(x + 0.5, -y, 0.0), Vec3::new(x + 0.5, y, 0.0)], |_| 0.14, 6, c); } } }
                                });
                            }
                        }
                        foot = top;
                        sz *= 0.76;
                    }
                }
            }
        }
    }
}

/// Puts it up: what may be painted once and for all goes to `root`, what falls and swims to `live`.
pub fn raise(commands: &mut Commands, root: Entity, live: Entity, room: &Room, looks: &Looks, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    if room.windows == [0; 4] {
        return;
    }
    let kind = room.outside;
    let view = look(kind);
    let sun = sun_way(room, view.high);
    let [strong, disc, cloudy, sees] = view.air;
    let dome = view.dome.map(hex);
    let scene = |what: f32, own: f32| Scene { sun: sun.extend(strong), sun_color: view.sun.extend(disc), up: dome[0].extend(cloudy), mid: dome[1].extend(sees), down: dome[2].extend(kind as f32), what: Vec4::new(what, own, 0.0, 0.0) };
    let quiet = || (NotShadowCaster, NotShadowReceiver, NoFrustumCulling, AsItIs, Elsewhere);
    let first = room.windows.iter().position(|w| *w > 0).unwrap_or(0);
    let ahead = [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X][first];
    commands.spawn((Mesh3d(meshes.add(Sphere::new(1400.0).mesh().uv(24, 16))), Wants(scene(SKY, 0.0), false), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
    let [w, h, d] = room.size;
    let near = (w * w + d * d).sqrt() * 0.5 + 1.5;
    let mut s = Shape::default();
    let mut green = Raw::default();
    let mut soil: Option<Mesh> = None;
    match kind {
        0 | 1 => {
            let mut m = Raw::default();
            town(&mut s, &mut m, ahead, Vec2::new(w + 9.0, d + 9.0));
            commands.spawn((Mesh3d(meshes.add(m.mesh())), Wants(scene(FACADE, 0.0), false), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
            commands.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(3000.0, 3000.0))), Wants(scene(STREET, 0.0), false), Transform::from_xyz(0.0, FOOT, 0.0), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
            // The roof we stand on.
            s.slab(Matte, Vec3::new(0.0, -0.4, 0.0), Vec3::new(w + 9.0, 0.7, d + 9.0), 0.05, hex(0x2a2c33));
            for (x, z, sx, sz) in [(0.0, -1.0, 1.0, 0.0), (0.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 1.0), (-1.0, 0.0, 0.0, 1.0)] {
                let (hx, hz) = (w * 0.5 + 4.2, d * 0.5 + 4.2);
                s.slab(Metal, Vec3::new(x * hx, 0.95, z * hz), Vec3::new(sx * hx * 2.0 + 0.05, 0.05, sz * hz * 2.0 + 0.05), 0.02, hex(0x3b3e47));
                for k in -4..=4 {
                    let k = k as f32 / 4.0;
                    s.slab(Metal, Vec3::new(x * hx + sx * k * hx, 0.45, z * hz + sz * k * hz), Vec3::new(0.04, 1.0, 0.04), 0.01, hex(0x3b3e47));
                }
            }
        }
        2 | 4 | 8 => {
            let (snow, open) = (kind == 4, kind == 8);
            let hills = move |p: Vec2| {
                let r = p.length();
                let k = ((r - near) / 30.0).clamp(0.0, 1.0);
                let far = ((r - if open { 230.0 } else { 120.0 }) / 420.0).clamp(0.0, 1.0);
                (cloud(p * 0.021 + 60.0, 1 << 20, 4) - 0.47) * if open { 20.0 } else { 15.0 } * k + (cloud(p * 0.17 + 9.0, 1 << 20, 3) - 0.45) * 1.1 * k + far.powf(1.25) * (ridge(p * 0.0034) * if open { 190.0 } else { 270.0 } + 12.0) - 0.22
            };
            soil = Some(land(1100.0, 210, &hills));
            let count = if open { 46 } else if snow { 260 } else { 330 };
            for n in 0..count {
                let p = if open { around(n, near + 13.0, 230.0, 121) } else { around(n, near + 3.5, 130.0, 41) };
                let close = p.length() < 52.0;
                let p = p.with_y(hills(p.xz()));
                if !open && (snow || hash(n, 5) > 0.45) {
                    fir(&mut s, &mut green, p, 7.0 + 11.0 * hash(n, 3), hex(0x3f6a40) * (0.45 + 0.5 * hash(n, 4)), n, close);
                } else {
                    let tone = if open { hex(0x6a9a3c) } else { hex([0x5f8f38, 0x7a9a3a, 0xa8943a][(hash(n, 9) * 2.6) as usize]) };
                    leafy(&mut s, &mut green, p, 7.0 + 7.0 * hash(n, 3), tone * (0.6 + 0.4 * hash(n, 4)), n, close);
                }
            }
            for n in 0..34 {
                let p = around(n, near + 2.0, 60.0, 51);
                let r = 0.35 + 1.1 * hash(n, 3).powi(2);
                let p = p.with_y(hills(p.xz()) + r * 0.1);
                s.with(Transform::from_translation(p).with_rotation(Quat::from_rotation_y(n as f32)).with_scale(Vec3::new(1.3, 0.75, 1.0) * r), |s| { s.lathe(Matte, Vec3::ZERO, &[(0.0, -0.7), (0.75, -0.5), (1.0, 0.0), (0.8, 0.5), (0.35, 0.75), (0.0, 0.8)], 9, 0.13, if snow { Vec3::splat(0.62) } else { hex(0x7a7770) }); });
            }
            if !snow {
                turf(&mut green, if open { 9000 } else { 4200 }, near + 0.4, 27.0, if open { 0.42 } else { 0.3 }, if open { hex(0x76913f) } else { hex(0x587838) }, &hills);
            }
            if open {
            for n in 0..900 {
                let p = around(n, near + 0.6, 26.0, 111);
                let p = p.with_y(hills(p.xz()));
                let c = [0xff5f6a, 0xffe04a, 0xffffff, 0xb48aff, 0xff9ad0][(hash(n, 3) * 4.99) as usize];
                let y = 0.3 + 0.25 * hash(n, 4);
                s.stick(Matte, p, p + Vec3::Y * y, 0.006, hex(0x4d7a34)).ball(Matte, p + Vec3::Y * y, Vec3::new(0.1, 0.05, 0.1), hex(c));
            }
            }
            if snow {
                // A cabin with its lights on, down in the valley.
                let p = Vec3::new(-24.0, 0.0, -34.0);
                let y = hills(p.xz());
                s.with(Transform::from_translation(p.with_y(y)).with_rotation(Quat::from_rotation_y(0.6)), |s| {
                    s.slab(Wood, Vec3::Y * 1.5, Vec3::new(7.0, 3.0, 5.0), 0.05, hex(0x4a3020));
                    for x in [-1.0, 1.0] {
                        s.with(Transform::from_xyz(0.0, 3.9, x * 1.5).with_rotation(Quat::from_rotation_x(x * 0.72)), |s| { s.slab(Matte, Vec3::ZERO, Vec3::new(8.0, 0.3, 4.2), 0.05, Vec3::splat(0.8)); });
                        s.slab(Glow, Vec3::new(x * 1.8, 1.7, 2.52), Vec3::new(1.2, 1.1, 0.05), 0.02, hex(0xffb066) * 0.8);
                    }
                });
            }
        }
        3 => {
            let way = Vec3::new(sun.x, 0.0, sun.z).normalize();
            let side = way.cross(Vec3::Y);
            let capes = [(way * 620.0 + side * 420.0, 150.0, 90.0), (way * 760.0 - side * 560.0, 210.0, 120.0), (side * 420.0 - way * 60.0, 190.0, 80.0)];
            let shore = move |p: Vec2| {
                let a = p.dot(way.xz());
                let base = (-(a - near - 12.0) * 0.075).clamp(-9.0, 0.0) + (cloud(p * 0.12 + 90.0, 1 << 20, 3) - 0.45) * 0.7 * ((p.length() - near) / 8.0).clamp(0.0, 1.0) + ((-a - 20.0) * 0.12).clamp(0.0, 40.0) - 0.2;
                base + capes.iter().map(|(at, wide, high)| (-(p - at.xz()).length_squared() / (wide * wide)).exp() * high * (0.35 + ridge(p * 0.008))).sum::<f32>() * ((p.length() - 50.0) / 150.0).clamp(0.0, 1.0)
            };
            soil = Some(land(1100.0, 210, &shore));
            commands.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(2700.0, 2700.0))), Wants(scene(WATER, near + 22.0), false), Transform::from_xyz(0.0, -0.95, 0.0), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
            for n in 0..34 {
                let p = around(n, near + 2.5, 60.0, 71);
                if p.xz().dot(way.xz()) > near + 9.0 {
                    continue;
                }
                let bend = Vec3::new(hash(n, 1) - 0.5, 0.0, hash(n, 2) - 0.5) * 3.0 + way * 1.4;
                palm(&mut s, &mut green, p.with_y(shore(p.xz()) - 0.1), bend, 5.5 + 3.5 * hash(n, 3), n);
            }
            turf(&mut green, 1500, near + 1.0, 40.0, 0.5, hex(0x9a9a52), &|p| if p.dot(way.xz()) > 4.0 { -9.0 } else { shore(p) });
            // A boat, a long way out.
            s.with(Transform::from_translation(way * 150.0 + way.cross(Vec3::Y) * 40.0 - Vec3::Y * 0.9), |s| {
                s.slab(Matte, Vec3::Y * 0.7, Vec3::new(9.0, 1.6, 2.6), 0.4, hex(0xe9dfc8));
                s.tri(Matte, [Vec3::new(-0.4, 1.8, 0.0), Vec3::new(4.0, 2.0, 0.0), Vec3::new(-0.2, 13.0, 0.0)], Vec3::splat(0.8)).tri(Matte, [Vec3::new(4.0, 2.0, 0.0), Vec3::new(-0.4, 1.8, 0.0), Vec3::new(-0.2, 13.0, 0.0)], Vec3::splat(0.8));
            });
        }
        5 => {
            // (Its own sun, to the side, so there is something to see.)
            let aside = (ahead.cross(Vec3::Y) * 0.8 - ahead * 0.55 + Vec3::Y * 0.3).normalize();
            let lit = |what: f32, own: f32| Scene { sun: aside.extend(strong), ..scene(what, own) };
            let at = ahead * 330.0 + ahead.cross(Vec3::Y) * -95.0 + Vec3::Y * 24.0;
            commands.spawn((Mesh3d(meshes.add(Sphere::new(95.0).mesh().uv(96, 64))), Wants(lit(PLANET, 0.0), false), Transform::from_translation(at).with_rotation(Quat::from_rotation_z(0.25) * Quat::from_rotation_x(-1.25)), Drift(Vec3::Z, 0.004), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
            let mut ring = Raw::default();
            let tilt = Quat::from_euler(EulerRot::XYZ, 0.32, 0.0, 0.25);
            let c = (at + 500.0) / 1000.0;
            for k in 0..160 {
                let p = |k: i32, r: f32| { let a = k as f32 / 160.0 * TAU; at + tilt * Vec3::new(a.cos() * r, 0.0, a.sin() * r) };
                ring.quad([p(k, 118.0), p(k + 1, 118.0), p(k + 1, 205.0), p(k, 205.0)], tilt * Vec3::Y, [[0.0, 0.0], [0.0, 0.0], [1.0, 0.0], [1.0, 0.0]], [c.x, c.y, c.z, 1.0]);
            }
            commands.spawn((Mesh3d(meshes.add(ring.mesh())), Wants(lit(RINGS, 95.0), true), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
            s.ball(Matte, at + ahead.cross(Vec3::Y) * 250.0 + Vec3::Y * 70.0 - ahead * 60.0, Vec3::splat(24.0), hex(0xb0aaa4));
            for n in 0..60 {
                let p = around(n, near + 30.0, 170.0, 81).with_y((hash(n, 1) - 0.5) * 90.0);
                s.with(Transform::from_translation(p).with_rotation(Quat::from_euler(EulerRot::XYZ, hash(n, 2) * 6.0, hash(n, 3) * 6.0, 0.0)), |s| { s.lathe(Matte, Vec3::ZERO, &[(0.0, -1.0), (0.8, -0.5), (1.0, 0.2), (0.5, 0.9), (0.0, 1.0)], 7, 0.15, hex(0x6a6470) * (0.5 + hash(n, 4))); });
            }
            // The rest of the station.
            for (a, long) in [(0.9, 26.0), (2.6, 34.0), (4.4, 22.0)] {
                let o = Vec3::new(f32::cos(a), -0.1, f32::sin(a));
                s.stick(Metal, o * (near + 1.0) - Vec3::Y * 1.5, o * (near + long) - Vec3::Y * 1.5, 0.35, hex(0x9aa0aa));
                for side in [-1.0, 1.0] {
                    let c = o * (near + long - 6.0) + o.cross(Vec3::Y) * side * 5.5 - Vec3::Y * 1.4;
                    s.with(Transform::from_translation(c).looking_to(o, Vec3::Y), |s| { s.slab(Gloss, Vec3::ZERO, Vec3::new(9.0, 0.08, 4.6), 0.02, hex(0x1c2f6a)); (-4..=4).for_each(|k| { s.slab(Metal, Vec3::new(k as f32 * 1.05, 0.05, 0.0), Vec3::new(0.05, 0.02, 4.6), 0.0, hex(0xc9ccd2)); }); });
                }
            }
        }
        6 => {
            let dunes = move |p: Vec2| {
                let r = ((p.length() - near) / 30.0).clamp(0.0, 1.0);
                let q = p + Vec2::new(cloud(p * 0.013 + 30.0, 1 << 20, 3), cloud(p * 0.013 + 70.0, 1 << 20, 3)) * 60.0;
                let x = (q.x * 0.024 + q.y * 0.009).rem_euclid(1.0);
                // Gentle up the wind side, steep down the other.
                let crest = if x < 0.72 { (x / 0.72).powf(1.5) } else { 1.0 - ((x - 0.72) / 0.28).powf(0.8) };
                (crest * 8.0 * (0.5 + cloud(p * 0.01 + 5.0, 1 << 20, 2)) - 2.4) * r - 0.2
            };
            soil = Some(land(1100.0, 230, &dunes));
            for n in 0..17 {
                let p = around(n, 210.0, 760.0, 91);
                let r = 30.0 + 60.0 * hash(n, 1);
                let high = 40.0 + 90.0 * hash(n, 2);
                let tone = hex(0xa85a3a) * (0.75 + 0.4 * hash(n, 3));
                for q in 0..3 {
                    let o = Vec3::new(hash(n, q + 10) - 0.5, 0.0, hash(n, q + 20) - 0.5) * r * 1.5 * (q.min(1)) as f32;
                    let (r, high) = (r * [1.0, 0.6, 0.35][q as usize], high * [1.0, 0.82, 0.9][q as usize]);
                    s.with(Transform::from_translation(p + o - Vec3::Y * 4.0).with_rotation(Quat::from_rotation_y(n as f32 * 1.7 + q as f32)).with_scale(Vec3::new(1.0 + 0.6 * hash(n, 5), 1.0, 1.0)), |s| { s.lathe(Matte, Vec3::ZERO, &[(r * 1.75, 0.0), (r * 1.35, high * 0.2), (r * 1.12, high * 0.38), (r * 1.04, high * 0.42), (r * 1.0, high * 0.68), (r * 0.93, high * 0.71), (r * 0.9, high * 0.95), (r * 0.82, high), (0.0, high * 1.01)], 34, 0.09, tone); });
                }
            }
            for n in 0..30 {
                let p = around(n, near + 3.0, 60.0, 95);
                let p = p.with_y(dunes(p.xz()) - 0.1);
                let high = 1.6 + 2.6 * hash(n, 4);
                let green = hex(0x4d6b3a);
                s.lathe(Matte, p, &[(0.2, 0.0), (0.24, high * 0.4), (0.21, high * 0.9), (0.0, high)], 14, 0.12, green);
                for side in [-1.0, 1.0] {
                    if hash(n, 5 + side as i32) > 0.35 {
                        let y = high * (0.35 + 0.2 * hash(n, 8));
                        s.tube(Matte, &[p + Vec3::Y * y, p + Vec3::new(side * 0.45, y + 0.05, 0.0), p + Vec3::new(side * 0.62, y + 0.3, 0.0), p + Vec3::new(side * 0.62, y + 0.9, 0.0)], |_| 0.13, 10, green);
                    }
                }
            }
        }
        _ => {
            let bed = move |p: Vec2| (cloud(p * 0.09 + 10.0, 1 << 20, 4) - 0.45) * 5.0 * ((p.length() - near) / 9.0).clamp(0.0, 1.0) - 1.1 + ridge(p * 0.02) * 9.0 * ((p.length() - 22.0) / 30.0).clamp(0.0, 1.0);
            soil = Some(land(150.0, 150, &bed));
            for n in 0..130 {
                let p = around(n, near + 1.2, 42.0, 101);
                let p = p.with_y(bed(p.xz()) - 0.1);
                match n % 4 {
                    0 => {
                        let high = 4.0 + 8.0 * hash(n, 2);
                        let line: Vec<Vec3> = (0..=14).map(|k| { let t = k as f32 / 14.0; p + Vec3::new((t * 5.0 + n as f32).sin() * 0.45, high * t, (t * 4.0).cos() * 0.4) }).collect();
                        for q in line.iter().skip(1) {
                            for k in 0..2 {
                                let a = hash(k, (q.y * 9.0) as i32) * TAU;
                                s.leaf(*q, Vec3::new(a.cos(), 0.8, a.sin()), 0.9, 0.2, 0.4, hex(0x3a7a4a) * (0.6 + 0.6 * hash(n, k)));
                            }
                        }
                    }
                    1 => {
                        let c = hex([0xff6a7a, 0xffa860, 0xc77aff, 0xff5fc0][(hash(n, 3) * 3.99) as usize]);
                        for k in 0..9 {
                            let a = k as f32 / 9.0 * TAU;
                            let o = Vec3::new(a.cos() * (0.3 + 0.5 * hash(k, n)), 0.7 + 0.8 * hash(n, k), a.sin() * (0.3 + 0.5 * hash(k, n)));
                            s.stick(Matte, p, p + o, 0.05, c * 0.7).ball(Glow, p + o, Vec3::splat(0.12), c * 0.25);
                        }
                    }
                    2 => { s.ball(Matte, p, Vec3::new(1.6, 1.0, 1.3) * (0.5 + hash(n, 6)), hex(0x3a5560)); }
                    _ => {
                        for k in 0..6 {
                            s.leaf(p, Vec3::new(hash(n, k) - 0.5, 1.5, hash(k, n) - 0.5), 1.1, 0.12, 0.2, hex(0x8a3a5a));
                        }
                    }
                }
            }
            let mut school = Shape::default();
            for n in 0..150 {
                let a = n as f32 / 150.0 * TAU + hash(n, 1) * 0.3;
                let r = near + 8.0 + 7.0 * hash(n, 2);
                let c = hex(if n % 5 == 0 { 0xffc04a } else { 0x9fd8e8 });
                school.with(Transform::from_xyz(a.cos() * r, 1.0 + 3.5 * hash(n, 3), a.sin() * r).with_rotation(Quat::from_rotation_y(-a + PI * 0.5)), |s| {
                    s.ball(Satin, Vec3::ZERO, Vec3::new(0.34, 0.15, 0.07), c).tri(Satin, [Vec3::new(-0.14, 0.0, 0.0), Vec3::new(-0.27, 0.09, 0.0), Vec3::new(-0.27, -0.09, 0.0)], c).tri(Satin, [Vec3::new(-0.14, 0.0, 0.0), Vec3::new(-0.27, -0.09, 0.0), Vec3::new(-0.27, 0.09, 0.0)], c);
                });
            }
            let e = commands.spawn((Transform::IDENTITY, Visibility::Inherited, Drift(Vec3::Y, 0.045), ChildOf(live))).id();
            school.meshes(meshes).spawn(commands, looks, e);
        }
    }
    if let Some(m) = soil {
        commands.spawn((Mesh3d(meshes.add(m)), Wants(scene(GROUND, 0.0), false), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
    }
    if !green.at.is_empty() {
        commands.spawn((Mesh3d(meshes.add(green.mesh())), Wants(scene(GREEN, 0.0), false), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
    }
    for (finish, mesh) in s.meshes(meshes).0 {
        if finish == Glow {
            commands.spawn((Mesh3d(mesh), MeshMaterial3d(looks.finish[Glow as usize].clone()), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
        } else {
            commands.spawn((Mesh3d(mesh), Wants(scene(SOLID, 0.0), false), quiet(), RenderLayers::layer(LAYER), ChildOf(root)));
        }
    }
    // Rain, snow, bubbles, dust: never inside.
    let (count, long, thick, tone, speed, sway) = match kind { 1 => (2600, 0.5, 0.004, hex(0xbfd4ff) * 0.35, 9.5, 0.0), 4 => (2600, 0.035, 0.03, Vec3::splat(0.6), 1.0, 0.7), 7 => (700, 0.04, 0.035, hex(0xbff4ff) * 0.5, -0.7, 0.25), 5 | 0 => (0, 0.0, 0.0, Vec3::ZERO, 0.0, 0.0), _ => (350, 0.012, 0.012, hex(0xffe9b8) * 0.5, 0.06, 0.4) };
    if count > 0 {
        let high = h.max(3.0) + 9.0;
        let mut s = Shape::default();
        for n in 0..count {
            let p = Vec3::new((hash(n, 1) - 0.5) * (w + 34.0), hash(n, 2) * high * 2.0 - 3.0, (hash(n, 3) - 0.5) * (d + 34.0));
            if p.x.abs() < w * 0.5 + 0.8 + sway && p.z.abs() < d * 0.5 + 0.8 {
                continue;
            }
            // (Each is drawn twice, one height apart, so going round does not show.)
            let p = p.with_y(p.y.rem_euclid(high) - 3.0);
            let side = Vec3::new(p.z, 0.0, -p.x).normalize_or(Vec3::X) * thick * 0.5;
            for y in [0.0, high] {
                let p = p + Vec3::Y * y;
                s.quad(Matte, [p - side, p + side, p + side + Vec3::Y * long, p - side + Vec3::Y * long], tone);
            }
        }
        let drops = materials.add(StandardMaterial { unlit: true, cull_mode: None, ..default() });
        commands.spawn((Mesh3d(s.one(meshes)), MeshMaterial3d(drops), Weather { speed, high, sway }, quiet(), RenderLayers::layer(FALLING), ChildOf(live)));
    }
}

fn far_dot(s: &mut Shape, at: Vec3, r: f32, c: Vec3) {
    s.slab(Glow, at, Vec3::splat(r * 2.0), r * 0.5, c);
}
