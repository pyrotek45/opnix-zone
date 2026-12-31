//! Sparks, smoke, rings, streaks and lightning: thousands of small things as one mesh.

use crate::{easel::Easel, save::Settings};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use oz_core::rng::Rng;
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub struct Spark {
    pub at: Vec3,
    pub vel: Vec3,
    pub color: Vec3,
    pub size: f32,
    /// How much it grows over its life (1: to twice the size).
    pub grow: f32,
    pub life: f32,
    pub fall: f32,
    pub drag: f32,
    /// Drawn out along its way: seconds of it.
    pub tail: f32,
    /// Covers what is behind it instead of adding light.
    pub smoke: bool,
}

impl Default for Spark {
    fn default() -> Self {
        Self { at: Vec3::ZERO, vel: Vec3::ZERO, color: Vec3::ONE, size: 0.1, grow: 0.0, life: 0.5, fall: 0.0, drag: 0.6, tail: 0.0, smoke: false }
    }
}

struct Live {
    s: Spark,
    age: f32,
}

#[derive(Clone, Copy)]
struct Hoop {
    at: Vec3,
    axis: Vec3,
    color: Vec3,
    reach: f32,
    life: f32,
    age: f32,
}

#[derive(Resource)]
pub struct Sparks {
    live: Vec<Live>,
    hoops: Vec<Hoop>,
    /// Only for this frame: ends, color, width.
    lines: Vec<(Vec3, Vec3, Vec3, f32)>,
    /// Only for this frame: middle, reach, color, how dark.
    marks: Vec<(Vec3, f32, Vec3, f32)>,
    pub rng: Rng,
}

impl Default for Sparks {
    fn default() -> Self {
        Self { live: Vec::new(), hoops: Vec::new(), lines: Vec::new(), marks: Vec::new(), rng: Rng::new(4) }
    }
}

const MOST: usize = 2600;

impl Sparks {
    pub fn way(&mut self) -> Vec3 {
        let y = self.rng.range(-1.0, 1.0);
        let a = self.rng.unit() * TAU;
        let r = (1.0 - y * y).sqrt();
        Vec3::new(a.cos() * r, y, a.sin() * r)
    }
    pub fn add(&mut self, s: Spark) {
        if self.live.len() < MOST {
            self.live.push(Live { s, age: 0.0 });
        }
    }
    /// Flies apart in all directions.
    pub fn burst(&mut self, at: Vec3, color: Vec3, count: usize, speed: f32) {
        for _ in 0..count {
            let s = Spark { at, vel: self.way() * speed * self.rng.range(0.2, 1.0), color, size: self.rng.range(0.03, 0.09), life: self.rng.range(0.25, 0.7), fall: 6.0, tail: 0.05, ..default() };
            self.add(s);
        }
    }
    /// Along a direction, in a cone.
    pub fn spray(&mut self, at: Vec3, way: Vec3, color: Vec3, count: usize, speed: f32, wide: f32) {
        for _ in 0..count {
            let s = Spark { at, vel: (way.normalize_or_zero() + self.way() * wide) * speed * self.rng.range(0.4, 1.0), color, size: self.rng.range(0.03, 0.08), life: self.rng.range(0.2, 0.6), fall: 5.0, tail: 0.05, ..default() };
            self.add(s);
        }
    }
    pub fn puff(&mut self, at: Vec3, color: Vec3, count: usize, size: f32) {
        for _ in 0..count {
            let s = Spark { at: at + self.way() * size * 0.4, vel: self.way() * size * 1.6, color, size: size * self.rng.range(0.6, 1.2), grow: 1.5, life: self.rng.range(0.5, 1.3), fall: -0.4, drag: 2.0, smoke: true, ..default() };
            self.add(s);
        }
    }
    /// A ball of light, there and gone.
    pub fn flash(&mut self, at: Vec3, color: Vec3, size: f32, life: f32) {
        self.add(Spark { at, color, size, grow: 0.6, life, ..default() });
    }
    /// Fire, smoke and pieces.
    pub fn blast(&mut self, at: Vec3, color: Vec3, size: f32) {
        self.flash(at, color * 2.0 + 1.0, size * 1.6, 0.18);
        for _ in 0..14 {
            let s = Spark { at: at + self.way() * size * 0.3, vel: self.way() * size * 2.2, color: color * self.rng.range(0.8, 2.0), size: size * self.rng.range(0.25, 0.6), grow: 1.0, life: self.rng.range(0.25, 0.6), drag: 2.5, ..default() };
            self.add(s);
        }
        self.puff(at, Vec3::splat(0.05), 6, size * 0.6);
        self.burst(at, color * 2.0, 22, size * 9.0);
        self.hoop(at, Vec3::Y, color * 1.5, size * 2.6, 0.4);
    }
    /// A circle running outwards.
    pub fn hoop(&mut self, at: Vec3, axis: Vec3, color: Vec3, reach: f32, life: f32) {
        self.hoops.push(Hoop { at, axis, color, reach, life, age: 0.0 });
    }
    /// Only this frame: a soft line.
    pub fn line(&mut self, from: Vec3, to: Vec3, color: Vec3, width: f32) {
        self.lines.push((from, to, color, width));
    }
    /// Only this frame: a stain on level ground that fades towards its edge. `strength` 1 covers it.
    pub fn mark(&mut self, at: Vec3, reach: f32, color: Vec3, strength: f32) {
        self.marks.push((at, reach, color, strength));
    }
    /// Only this frame: a crooked one.
    pub fn bolt(&mut self, from: Vec3, to: Vec3, color: Vec3, width: f32) {
        let n = 7;
        let mut last = from;
        for i in 1..=n {
            let k = i as f32 / n as f32;
            let next = from.lerp(to, k) + if i < n { self.way() * from.distance(to) * 0.05 } else { Vec3::ZERO };
            self.line(last, next, color, width);
            last = next;
        }
    }
    pub fn clear(&mut self) {
        self.live.clear();
        self.hoops.clear();
    }
}

#[derive(Component)]
struct Cloud(bool);

fn empty() -> Mesh {
    fill([vec![[0.0; 3]; 3], vec![[0.0; 3]; 3]], vec![[0.0; 2]; 3], vec![[0.0; 4]; 3], vec![0, 1, 2])
}

fn fill([p, n]: [Vec<[f32; 3]>; 2], uv: Vec<[f32; 2]>, c: Vec<[f32; 4]>, i: Vec<u32>) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c)
        .with_inserted_indices(Indices::U32(i))
}

fn set_up(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    const N: usize = 64;
    let mut soft = Vec::new();
    for y in 0..N {
        for x in 0..N {
            let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let k = (1.0 - d.length()).clamp(0.0, 1.0);
            soft.extend([255, 255, 255, (k * k * 255.0) as u8]);
        }
    }
    let soft = images.add(Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, soft, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD));
    for smoke in [true, false] {
        commands.spawn((
            Cloud(smoke),
            Mesh3d(meshes.add(empty())),
            MeshMaterial3d(materials.add(StandardMaterial { base_color_texture: Some(soft.clone()), unlit: true, fog_enabled: smoke, alpha_mode: if smoke { AlphaMode::Blend } else { AlphaMode::Add }, cull_mode: None, double_sided: true, ..default() })),
            Transform::default(),
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

fn drift(mut sparks: ResMut<Sparks>, easel: Res<Easel>, settings: Res<Settings>, time: Res<Time>, clouds: Query<(&Cloud, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    let dt = time.delta_secs().min(0.05);
    let share = settings.get("particles");
    let most = (MOST as f32 * share) as usize;
    sparks.live.retain_mut(|l| {
        l.age += dt;
        l.s.vel.y -= l.s.fall * dt;
        l.s.vel *= (1.0 - l.s.drag * dt).max(0.0);
        l.s.at += l.s.vel * dt;
        l.age < l.s.life
    });
    sparks.hoops.retain_mut(|h| {
        h.age += dt;
        h.age < h.life
    });
    let eye = easel.eye;
    let (right, up) = (eye.right().as_vec3(), eye.up().as_vec3());
    let lines = std::mem::take(&mut sparks.lines);
    let marks = std::mem::take(&mut sparks.marks);
    for (cloud, mesh) in &clouds {
        let (mut p, mut uv, mut c, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut quad = |at: [Vec3; 4], color: Vec3, a: f32| {
            let first = p.len() as u32;
            p.extend(at.map(|v| v.to_array()));
            uv.extend([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
            let color = if cloud.0 { color } else { crate::easel::deep(color) };
            c.extend([[color.x, color.y, color.z, a]; 4]);
            idx.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        };
        let along = |a: Vec3, b: Vec3, w: f32| {
            let way = (b - a).normalize_or(Vec3::Y);
            let side = way.cross((a + b) * 0.5 - eye.translation).normalize_or(right) * w;
            [a - side - way * w, a + side - way * w, b + side + way * w, b - side + way * w]
        };
        // (The ones on the ground first: smoke is above them.)
        for (at, reach, color, strength) in marks.iter().filter(|_| cloud.0) {
            let (x, z) = (Vec3::X * *reach, Vec3::Z * *reach);
            quad([*at - x - z, *at + x - z, *at + x + z, *at - x + z], *color, *strength);
        }
        for l in sparks.live.iter().filter(|l| l.s.smoke == cloud.0).take(most) {
            let k = l.age / l.s.life;
            let size = l.s.size * (1.0 + l.s.grow * k);
            let a = if l.s.smoke { (1.0 - k) * (k * 8.0).min(1.0) * 0.7 } else { (1.0 - k) * (1.0 - k * 0.5) };
            // Not in the player's eyes.
            let near = ((l.s.at.distance(eye.translation) - size * 0.5) / 0.8).clamp(0.0, 1.0);
            if l.s.tail > 0.0 {
                quad(along(l.s.at - l.s.vel * l.s.tail, l.s.at, size), l.s.color, a * near);
            } else {
                let (r, u) = (right * size, up * size);
                quad([l.s.at - r - u, l.s.at + r - u, l.s.at + r + u, l.s.at - r + u], l.s.color, a * near);
            }
        }
        if !cloud.0 {
            for h in &sparks.hoops {
                let k = h.age / h.life;
                let r = h.reach * (1.0 - (1.0 - k) * (1.0 - k));
                let (x, y) = h.axis.normalize_or(Vec3::Y).any_orthonormal_pair();
                const N: usize = 40;
                let at = |i: usize| {
                    let a = i as f32 / N as f32 * TAU;
                    h.at + (x * a.cos() + y * a.sin()) * r
                };
                let w = (h.reach * 0.06 * (1.0 - k)).max(0.02);
                for i in 0..N {
                    quad(along(at(i), at(i + 1), w), h.color, (1.0 - k) * 0.9);
                }
            }
            for (a, b, color, w) in &lines {
                quad(along(*a, *b, *w), *color, 1.0);
            }
        }
        let made = if p.is_empty() { empty() } else { fill([p.clone(), vec![[0.0, 1.0, 0.0]; p.len()]], uv, c, idx) };
        if let Some(mut m) = meshes.get_mut(&mesh.0) {
            *m = made;
        }
    }
}

pub struct SparksPlugin;

impl Plugin for SparksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sparks>().add_systems(Startup, set_up).add_systems(PostUpdate, drift.before(bevy::asset::AssetEventSystems));
    }
}
