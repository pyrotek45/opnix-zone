//! Turns what a chunk is made of into meshes, on any thread: walls and furniture from their blocks,
//! the ground from its heights, trees and rocks from a few numbers.

use crate::sim::{chunk::{Chunk, Ribbon, Scenery, Stand}, world::{CELL, SIDE}};
use bevy::{math::Affine3A, prelude::*};
use oz_core::{model::{BlockModel, Paint, Part, Shape}, noise::{fbm, hash3}, rng::Rng, texture::Surface};
use oz_engine::art::MeshBuilder;
use std::f32::consts::TAU;

/// What light falls on, and what is a light itself.
#[derive(Default)]
pub struct Built {
    pub lit: MeshBuilder,
    pub glow: MeshBuilder,
}

/// Sides of what is round.
const ROUND: usize = 9;
/// How many parts in a row stand each a hair further out than the last.
const HAIRS: usize = 12;

fn quad(m: &mut MeshBuilder, all: [Vec3; 4], paint: Paint, tints: [f32; 2]) {
    quad_on(m, all, paint, tints, paint.surface());
}

fn quad_on(m: &mut MeshBuilder, [a, b, c, d]: [Vec3; 4], paint: Paint, tints: [f32; 2], surface: Surface) {
    let n = (b - a).cross(c - a).normalize_or_zero();
    for (p, t) in [(a, tints[0]), (b, tints[0]), (c, tints[1]), (a, tints[0]), (c, tints[1]), (d, tints[1])] {
        m.corner_on(p, n, paint, t, surface);
    }
}

impl Built {
    fn of(&mut self, paint: Paint) -> &mut MeshBuilder {
        if paint.unlit() && paint != Paint::Screen { &mut self.glow } else { &mut self.lit }
    }

    pub fn part(&mut self, p: &Part, tint: f32) {
        let at = Affine3A::from_scale_rotation_translation(p.size, p.rot, p.pos);
        // Older toward the ground.
        let (low, high) = if p.shape == Shape::Cube && p.size.y > 1.2 { (tint * 0.72, tint * 1.04) } else { (tint, tint) };
        let m = self.of(p.paint);
        let t = |v: [f32; 3]| at.transform_point3(Vec3::from(v));
        match p.shape {
            Shape::Cube => {
                const H: f32 = 0.5;
                quad(m, [t([-H, -H, H]), t([H, -H, H]), t([H, H, H]), t([-H, H, H])], p.paint, [low, high]);
                quad(m, [t([H, -H, -H]), t([-H, -H, -H]), t([-H, H, -H]), t([H, H, -H])], p.paint, [low, high]);
                quad(m, [t([H, -H, H]), t([H, -H, -H]), t([H, H, -H]), t([H, H, H])], p.paint, [low, high]);
                quad(m, [t([-H, -H, -H]), t([-H, -H, H]), t([-H, H, H]), t([-H, H, -H])], p.paint, [low, high]);
                quad(m, [t([-H, H, H]), t([H, H, H]), t([H, H, -H]), t([-H, H, -H])], p.paint, [high, high]);
                quad(m, [t([-H, -H, -H]), t([H, -H, -H]), t([H, -H, H]), t([-H, -H, H])], p.paint, [low, low]);
            }
            Shape::Cylinder | Shape::Cone | Shape::Shard => {
                let sides = if p.shape == Shape::Shard { 4 } else { ROUND };
                let ring = |i: usize, y: f32, r: f32| { let a = i as f32 / sides as f32 * TAU; t([a.cos() * r, y, a.sin() * r]) };
                for i in 0..sides {
                    match p.shape {
                        Shape::Cylinder => {
                            quad(m, [ring(i + 1, -0.5, 0.5), ring(i, -0.5, 0.5), ring(i, 0.5, 0.5), ring(i + 1, 0.5, 0.5)], p.paint, [low, high]);
                            tri(m, [ring(i + 1, 0.5, 0.5), ring(i, 0.5, 0.5), t([0.0, 0.5, 0.0])], p.paint, high);
                            tri(m, [ring(i, -0.5, 0.5), ring(i + 1, -0.5, 0.5), t([0.0, -0.5, 0.0])], p.paint, low);
                        }
                        Shape::Cone => {
                            tri(m, [ring(i + 1, -0.5, 0.5), ring(i, -0.5, 0.5), t([0.0, 0.5, 0.0])], p.paint, tint);
                            tri(m, [ring(i, -0.5, 0.5), ring(i + 1, -0.5, 0.5), t([0.0, -0.5, 0.0])], p.paint, tint * 0.7);
                        }
                        _ => {
                            tri(m, [ring(i + 1, 0.0, 0.5), ring(i, 0.0, 0.5), t([0.0, 0.5, 0.0])], p.paint, tint);
                            tri(m, [ring(i, 0.0, 0.5), ring(i + 1, 0.0, 0.5), t([0.0, -0.5, 0.0])], p.paint, tint * 0.8);
                        }
                    }
                }
            }

        }
    }

    pub fn model(&mut self, model: &BlockModel) {
        oz_core::cost::count("models made", 1);
        for (i, p) in model.parts.iter().enumerate() {
            // Two faces in one plane fight over it: each part stands a hair further out than the one before.
            let hair = (i % HAIRS) as f32 * (p.size.min_element() * 0.004).min(0.0002);
            let p = &Part { size: p.size + Vec3::splat(hair * 2.0), ..*p };
            // No two boards are the same age.
            self.part(p, 0.88 + 0.22 * hash3(i as i32, (p.pos.x * 10.0) as i32, (p.pos.z * 10.0) as i32));
        }
        for h in &model.hulls { for t in wrapped(&h.points) { tri(self.of(h.paint), t, h.paint, 1.0) } }
    }

    fn ribbon(&mut self, r: &Ribbon, corner: Vec3) {
        let up = Vec3::Y * r.lift;
        let p: Vec<Vec3> = r.points.iter().map(|p| *p - corner + up).collect();
        let side = |i: usize| { let d = p[(i + 1).min(p.len() - 1)] - p[i.max(1) - 1]; Vec3::new(-d.z, 0.0, d.x).normalize_or_zero() * r.half };
        for i in 0..p.len() - 1 {
            let (a, b) = (side(i), side(i + 1));
            // Old asphalt is in patches, and the edges of it have gone.
            let n = |q: Vec3| 0.82 + 0.34 * (0.5 + 0.5 * fbm(5, (q.x + corner.x) / 7.0, (q.z + corner.z) / 7.0, 2));
            let (t0, t1) = (n(p[i]), n(p[i + 1]));
            let surface = if r.paint == Paint::Dark { Surface::Asphalt } else { r.paint.surface() };
            quad_on(self.of(r.paint), [p[i] - a, p[i] + a, p[i + 1] + b, p[i + 1] - b], r.paint, [t0, t1], surface);
            if r.line && i % 2 == 0 && hash3((p[i].x + corner.x) as i32, 3, (p[i].z + corner.z) as i32) > 0.22 {
                let (a, b, y) = (a * 0.022, b * 0.022, Vec3::Y * 0.012);
                let q = p[i].lerp(p[i + 1], 0.75);
                quad(&mut self.lit, [p[i] - a + y, p[i] + a + y, q + b + y, q - b + y], Paint::Mustard, [0.6, 0.6]);
            }
        }
    }
}

impl Built {
    /// Both parts as they are drawn, where there is anything in them.
    pub fn meshes(self) -> [Option<Mesh>; 2] { [self.lit, self.glow].map(|m| (!m.is_empty()).then(|| m.build())) }

    /// One that lies on the ground however that goes up and down, across it as well.
    fn draped(&mut self, r: &Ribbon, c: &Chunk) {
        /// Metres along one piece of it.
        const PIECE: f32 = 1.0;
        let corner = c.corner();
        let flat = |i: usize| (r.points[(i + 1).min(r.points.len() - 1)] - r.points[i.max(1) - 1]).with_y(0.0).normalize_or_zero();
        for i in 0..r.points.len() - 1 {
            let (p, q) = (r.points[i], r.points[i + 1]);
            let many = (p.distance(q) / PIECE).ceil().max(1.0) as usize;
            // Its edge at so much of the way, so far to one side.
            let at = |k: usize, side: f32| {
                let t = k as f32 / many as f32;
                let d = flat(i).lerp(flat(i + 1), t);
                let v = p.lerp(q, t) + Vec3::new(-d.z, 0.0, d.x) * side * r.half;
                Vec3::new(v.x, c.height(v.x, v.z) + r.lift, v.z) - corner
            };
            for k in 0..many {
                let tint = |v: Vec3| 0.82 + 0.34 * (0.5 + 0.5 * fbm(5, (v.x + corner.x) / 7.0, (v.z + corner.z) / 7.0, 2));
                let (t0, t1) = (tint(at(k, 0.0)), tint(at(k + 1, 0.0)));
                for (from, to) in [(-1.0, 0.0), (0.0, 1.0)] { quad(self.of(r.paint), [at(k, from), at(k, to), at(k + 1, to), at(k + 1, from)], r.paint, [t0, t1]) }
            }
        }
    }
}

/// The skin of a solid that is wrapped round these points, however small it is.
pub fn wrapped(points: &[Vec3]) -> Vec<[Vec3; 3]> {
    // What is as large as a bean is wrapped as if it were as large as a crate: tiny faces get lost else.
    let (lo, hi) = points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let size = (hi - lo).max_element();
    if !size.is_finite() || size <= 0.0 { return Vec::new() }
    let large: Vec<Vec3> = points.iter().map(|p| (*p - lo) / size).collect();
    oz_core::model::convex_hull(&large).into_iter().map(|t| t.map(|p| lo + p * size)).collect()
}

fn tri(m: &mut MeshBuilder, [a, b, c]: [Vec3; 3], paint: Paint, tint: f32) {
    let n = (b - a).cross(c - a).normalize_or_zero();
    for p in [a, b, c] {
        m.corner(p, n, paint, tint);
    }
}

/// The rules call the ice of a lake [`Paint::Haze`]; seen it is this blue, and so dark.
const ICE: (Paint, f32) = (Paint::Blue, 0.34);
/// Metres: up to here the ice goes at its edge, and from there up to here lies the snow the wind swept off it.
const ICE_ENDS: f32 = -2.57;
const RIM_ENDS: f32 = -2.05;
/// What is lower than this touches a lake: they are frozen at -2.6.
const LAKE: f32 = -2.55;
/// How much whiter the snow along a lake is.
const RIM_TINT: f32 = 1.25;

/// What the ground is made of where it has this colour: snow that lies is not what is on a roof.
fn lies(land: Paint) -> Surface {
    if land == Paint::Snow { Surface::Snowpack } else { land.surface() }
}

/// A corner of the ground: where, how it lies, and how light it is.
type Corner = (Vec3, Vec3, f32);

/// The part of a flat piece that is above a height, or below it.
fn cut(all: &[Corner], height: f32, above: bool) -> Vec<Corner> {
    let over = |c: &Corner| if above { c.0.y - height } else { height - c.0.y };
    let mut out = Vec::new();
    for (i, a) in all.iter().enumerate() {
        let b = &all[(i + 1) % all.len()];
        let (oa, ob) = (over(a), over(b));
        if oa >= 0.0 { out.push(*a) }
        if (oa > 0.0 && ob < 0.0) || (oa < 0.0 && ob > 0.0) {
            // Always from the lower end, so that two pieces that share an edge cut it at the same place.
            let (lo, hi) = if a.0.y < b.0.y { (a, b) } else { (b, a) };
            let k = (height - lo.0.y) / (hi.0.y - lo.0.y);
            out.push((lo.0.lerp(hi.0, k), lo.1.lerp(hi.1, k).normalize(), lo.2 + (hi.2 - lo.2) * k));
        }
    }
    out
}

/// A piece of the shore: ice, the snow along it, and the land it belongs to.
fn shore(m: &mut MeshBuilder, t: [Corner; 3], land: Paint) {
    let snow = cut(&t, ICE_ENDS, true);
    for (piece, paint, tint, surface) in [
        (cut(&t, ICE_ENDS, false), ICE.0, ICE.1, Surface::Ice),
        (cut(&snow, RIM_ENDS, false), Paint::Snow, RIM_TINT, Surface::Snowpack),
        (cut(&snow, RIM_ENDS, true), land, 1.0, lies(land)),
    ] {
        for i in 1..piece.len().max(2) - 1 {
            for c in [piece[0], piece[i], piece[i + 1]] { m.corner_on(c.0, c.1, paint, c.2 * tint, surface) }
        }
    }
}

/// The ground of a chunk, and the roads on it.
pub fn ground(c: &Chunk) -> Built {
    let mut b = Built::default();
    let corner = c.corner();
    let at = |i: usize, k: usize| Vec3::new(i as f32 * CELL, c.heights[k * SIDE + i], k as f32 * CELL);
    let normal = |i: usize, k: usize| {
        let h = |i: usize, k: usize| c.heights[k.min(SIDE - 1) * SIDE + i.min(SIDE - 1)];
        Vec3::new(h(i.max(1) - 1, k) - h(i + 1, k), 2.0 * CELL, h(i, k.max(1) - 1) - h(i, k + 1)).normalize()
    };
    for k in 0..SIDE - 1 {
        for i in 0..SIDE - 1 {
            let paint = c.ground[k * (SIDE - 1) + i];
            let shade = |i: usize, k: usize| {
                let p = corner + at(i, k);
                0.55 + 0.45 * (0.5 + 0.5 * fbm(77, p.x / 9.0, p.z / 9.0, 3))
            };
            let ice = paint == Paint::Haze;
            let wet = !ice && [(i, k), (i + 1, k), (i, k + 1), (i + 1, k + 1)].iter().any(|(i, k)| c.heights[k * SIDE + i] < LAKE);
            for t in [[(i, k), (i, k + 1), (i + 1, k)], [(i + 1, k + 1), (i + 1, k), (i, k + 1)]] {
                let corners = t.map(|(i, k)| (at(i, k), normal(i, k), shade(i, k)));
                if wet { shore(&mut b.lit, corners, paint); continue }
                let (paint, tint, surface) = if ice { (ICE.0, ICE.1, Surface::Ice) } else { (paint, 1.0, lies(paint)) };
                for (at, n, light) in corners {
                    b.lit.corner_on(at, n, paint, light * tint, surface);
                }
            }
        }
    }
    for r in &c.ribbons {
        if r.line || r.half < 1.0 { b.ribbon(r, corner) } else { b.draped(r, c) }
    }
    b
}

/// The trees, rocks and grass of a chunk: what is large, and what is only seen from close by.
pub fn scenery(c: &Chunk) -> (Built, Built) {
    let (mut large, mut small) = (Built::default(), Built::default());
    for s in &c.scenery {
        let b = if matches!(s.what, Scenery::Grass | Scenery::Reed | Scenery::Crop | Scenery::Bush | Scenery::Stump) { &mut small } else { &mut large };
        stand(b, s, s.at - c.corner());
    }
    (large, small)
}

fn stand(b: &mut Built, s: &Stand, at: Vec3) {
    let mut rng = Rng::new((s.at.x.to_bits() as u64) << 32 | u64::from(s.at.z.to_bits()));
    let turn = Quat::from_rotation_y(s.yaw);
    let z = s.size;
    let mut put = |shape: Shape, paint: Paint, pos: Vec3, size: Vec3, rot: Quat, tint: f32| b.part(&Part { shape, paint, pos: at + turn * (pos * z), size: size * z, rot: turn * rot, anim: oz_core::model::Anim::None }, tint);
    let limb = |from: Vec3, to: Vec3| (from.midpoint(to), Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)), from.distance(to));
    match s.what {
        Scenery::Pine => {
            let tall = rng.range(6.5, 11.0);
            put(Shape::Cylinder, Paint::Walnut, Vec3::Y * tall * 0.3, Vec3::new(0.36, tall * 0.6, 0.36), Quat::IDENTITY, 0.8);
            for i in 0..5 {
                let t = i as f32 / 5.0;
                let y = tall * (0.26 + t * 0.70);
                let wide = (1.0 - t) * 3.5 + 0.7;
                let lean = Quat::from_euler(EulerRot::XYZ, rng.range(-0.1, 0.1), rng.range(0.0, TAU), rng.range(-0.1, 0.1));
                put(Shape::Cone, if s.at.x as i32 % 3 == 0 { Paint::Leaf } else { Paint::Olive }, Vec3::new(rng.range(-0.1, 0.1), y, rng.range(-0.1, 0.1)), Vec3::new(wide, tall * 0.24, wide), lean, 0.5 + 0.22 * t);
            }
        }
        Scenery::Birch | Scenery::DeadTree => {
            let paint = if s.what == Scenery::Birch { Paint::Bone } else { Paint::Burnt };
            let tall = rng.range(4.5, 7.5);
            let top = Vec3::new(rng.range(-0.5, 0.5), tall, rng.range(-0.5, 0.5));
            let (mid, rot, long) = limb(Vec3::ZERO, top);
            put(Shape::Cylinder, paint, mid, Vec3::new(0.26, long, 0.26), rot, 0.75);
            for i in 0..8 {
                let t = 0.38 + 0.07 * i as f32;
                let a = rng.range(0.0, TAU);
                let from = top * t;
                let long = rng.range(0.9, 2.3) * (1.35 - t);
                let to = from + Vec3::new(a.cos() * long, long * rng.range(0.35, 0.9), a.sin() * long);
                let (mid, rot, l) = limb(from, to);
                put(Shape::Cylinder, paint, mid, Vec3::new(0.09, l, 0.09), rot, 0.7);
                let twig = to + Vec3::new((a + 0.8).cos() * 0.6, 0.5, (a + 0.8).sin() * 0.6);
                let (mid, rot, l) = limb(to, twig);
                put(Shape::Cylinder, paint, mid, Vec3::new(0.045, l, 0.045), rot, 0.7);
            }
        }
        Scenery::Snag => {
            let tall = rng.range(1.8, 4.2);
            put(Shape::Cylinder, Paint::Burnt, Vec3::Y * tall / 2.0, Vec3::new(0.46, tall, 0.46), Quat::from_rotation_z(rng.range(-0.12, 0.12)), 0.75);
            put(Shape::Shard, Paint::Burnt, Vec3::Y * tall, Vec3::new(0.42, 1.1, 0.42), Quat::from_rotation_z(rng.range(-0.3, 0.3)), 0.9);
        }
        Scenery::Stump => put(Shape::Cylinder, Paint::Walnut, Vec3::Y * 0.2, Vec3::new(0.7, 0.45, 0.7), Quat::IDENTITY, 0.8),
        Scenery::Rock | Scenery::Boulder => {
            let g = if s.what == Scenery::Rock { 1.0 } else { 2.7 };
            for _ in 0..3 {
                let r = Vec3::new(rng.range(0.7, 1.3), rng.range(0.6, 1.0), rng.range(0.7, 1.3)) * g;
                put(Shape::Cube, Paint::Rock, Vec3::new(rng.range(-0.3, 0.3), 0.22, rng.range(-0.3, 0.3)) * g, r * 0.75, Quat::from_euler(EulerRot::XYZ, rng.range(-0.6, 0.6), rng.range(0.0, TAU), rng.range(-0.6, 0.6)), rng.range(0.6, 0.95));
            }
        }
        Scenery::Bush => {
            for _ in 0..4 {
                let r = rng.range(0.5, 1.0);
                put(Shape::Shard, Paint::Spines, Vec3::new(rng.range(-0.4, 0.4), 0.3, rng.range(-0.4, 0.4)), Vec3::splat(r), Quat::from_euler(EulerRot::XYZ, rng.range(-1.0, 1.0), rng.range(0.0, TAU), 0.0), rng.range(0.6, 1.0));
            }
        }
        Scenery::Grass | Scenery::Reed | Scenery::Crop => {
            let (many, tall, paint) = match s.what { Scenery::Grass => (9, 0.55, Paint::Olive), Scenery::Reed => (11, 1.5, Paint::Tan), _ => (10, 1.15, Paint::Ochre) };
            for _ in 0..many {
                let (h, a) = (tall * rng.range(0.6, 1.2), rng.range(0.0, TAU));
                let from = Vec3::new(rng.range(-0.7, 0.7), 0.0, rng.range(-0.7, 0.7));
                put(Shape::Shard, paint, from + Vec3::new(a.cos() * 0.1, h * 0.42, a.sin() * 0.1), Vec3::new(0.07, h, 0.07), Quat::from_euler(EulerRot::XYZ, a.sin() * 0.3, a, a.cos() * 0.3), rng.range(0.55, 1.0));
            }
        }
        Scenery::Shard => {
            for i in 0..4 {
                let h = rng.range(1.4, 4.4) / (1.0 + i as f32 * 0.4);
                let lean = Quat::from_euler(EulerRot::XYZ, rng.range(-0.35, 0.35), rng.range(0.0, TAU), rng.range(-0.35, 0.35));
                put(Shape::Shard, if i == 0 { Paint::Violet } else { Paint::Purple }, Vec3::new(rng.range(-0.5, 0.5), h * 0.35, rng.range(-0.5, 0.5)), Vec3::new(0.5, h, 0.5), lean, if i == 0 { 0.35 } else { 0.9 });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::{bodies::{self, Stance}, foes::Kind}, sim::shown};
    use bevy::mesh::VertexAttributeValues;

    /// The corners of all that is drawn, three to a face.
    fn faces(m: &BlockModel) -> Vec<[Vec3; 3]> {
        let mut b = Built::default();
        b.model(m);
        [b.lit, b.glow].into_iter().filter(|m| !m.is_empty()).flat_map(|m| {
            let mesh = m.build();
            let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no corners") };
            // Corners that are alike are there once.
            let order: Vec<usize> = mesh.indices().map_or_else(|| (0..at.len()).collect(), |i| i.iter().collect());
            order.as_chunks::<3>().0.iter().map(|t| t.map(|i| Vec3::from(at[i]))).collect::<Vec<_>>()
        }).collect()
    }
    fn drawn(faces: &[[Vec3; 3]], from: Vec3, dir: Vec3) -> bool {
        faces.iter().any(|[a, b, c]| {
            let (e, f) = (b - a, c - a);
            let p = dir.cross(f);
            let det = e.dot(p);
            if det.abs() < 1e-9 { return false }
            let s = from - a;
            let u = s.dot(p) / det;
            let q = s.cross(e);
            let v = dir.dot(q) / det;
            u >= 0.0 && v >= 0.0 && u + v <= 1.0 && f.dot(q) / det > 0.0
        })
    }

    /// What is seen is what can be hit: lines from all sides at everybody there is.
    #[test]
    fn everybody_is_hit_where_they_are_drawn_and_nowhere_else() {
        /// Metres that make no odds.
        const EDGE: f32 = 0.025;
        let mut rng = Rng::new(7);
        let mut wrong = Vec::new();
        for kind in Kind::ALL {
            let b = bodies::of(kind, 1);
            let stance = Stance::default();
            let faces = faces(&b.still(&stance));
            let pieces = shown::pieces(kind, &b, &b.place(&stance), (Vec3::ZERO, Quat::IDENTITY, Vec3::ONE));
            let (lo, hi) = faces.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let (mut seen, mut missed, mut air) = (0, 0, 0);
            for _ in 0..1500 {
                let to = Vec3::new(rng.range(lo.x, hi.x), rng.range(lo.y, hi.y), rng.range(lo.z, hi.z));
                let way = Vec3::new(rng.range(-1.0, 1.0), rng.range(-0.3, 0.3), rng.range(-1.0, 1.0)).normalize_or(Vec3::Z);
                let from = to - way * 20.0;
                let there = drawn(&faces, from, way);
                seen += u32::from(there);
                // As it is drawn, without what is given for free; but what is round here has fewer sides.
                missed += u32::from(there && !pieces.iter().any(|p| p.met(from, way, EDGE).is_some()));
                if !there && pieces.iter().any(|p| p.met(from, way, 0.0).is_some()) {
                    let (x, y) = way.any_orthonormal_pair();
                    air += u32::from(![x, -x, y, -y].iter().any(|o| drawn(&faces, from + *o * EDGE, way)));
                }
            }
            assert!(seen > 100, "{kind:?} was hardly there: {seen}");
            if missed * 200 >= seen || air * 40 >= seen { wrong.push(format!("{kind:?}: {seen} lines meet it, {missed} of them go through, and {air} more hit air")) }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_shore_is_all_there_and_nothing_of_it_twice() {
        let area = |all: &[Corner]| (1..all.len().max(2) - 1).map(|i| (all[i].0 - all[0].0).cross(all[i + 1].0 - all[0].0).length() / 2.0).sum::<f32>();
        for (a, b, c) in [(-2.6, -2.6, -1.0), (-2.6, 0.5, 1.0), (-2.6, -2.6, -2.58), (-2.6, -2.3, -2.1), (-2.0, -1.0, 0.0)] {
            let t = [(Vec3::new(0.0, a, 0.0), Vec3::Y, 1.0), (Vec3::new(0.0, b, 2.0), Vec3::Y, 1.0), (Vec3::new(2.0, c, 0.0), Vec3::Y, 1.0)];
            let snow = cut(&t, ICE_ENDS, true);
            let parts = [cut(&t, ICE_ENDS, false), cut(&snow, RIM_ENDS, false), cut(&snow, RIM_ENDS, true)];
            let sum: f32 = parts.iter().map(|p| area(p)).sum();
            assert!((sum - area(&t)).abs() < 0.001, "{a} {b} {c}: {sum} of {}", area(&t));
        }
    }
}
