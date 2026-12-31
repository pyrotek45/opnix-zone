//! Small pictures of things for the pages, made from their real models: seen from the side, each part
//! filled flat, farthest first.

use super::{easel::key, props};
use crate::{data::{recipes::Works, stuff::Stuff}, sim::bag::Item};
use bevy::prelude::*;
use oz_core::model::{BlockModel, Paint, Part, Shape};
use oz_engine::canvas::{Canvas, Ink};
use std::collections::HashMap;

/// How many are kept.
const MOST: usize = 500;

pub struct Icon {
    w: i32,
    h: i32,
    dots: Vec<Ink>,
}

#[derive(Default)]
pub struct Icons(HashMap<u64, Icon>);

/// Light comes from above and a little from the front.
const LIGHT: Vec3 = Vec3::new(0.46, 0.80, -0.38);
/// A picture is drawn so many times as large, and each dot takes the colour most of it has.
const FINER: i32 = 3;
/// Sides of what is round.
const SIDES: usize = 12;
/// Shades there are between dark and lit: few, as if picked by hand.
const SHADES: f32 = 5.0;

/// The faces of one part, each with which way it looks.
fn faces(p: &Part) -> Vec<(Vec<Vec3>, Vec3)> {
    let mut all = Vec::new();
    let mut face = |f: Vec<Vec3>, n: Vec3| all.push((f, n));
    let ring = |i: usize, y: f32, r: f32| { let a = i as f32 / SIDES as f32 * std::f32::consts::TAU; Vec3::new(a.cos() * r, y, a.sin() * r) };
    match p.shape {
        Shape::Cylinder | Shape::Cone => {
            let top = if p.shape == Shape::Cone { 0.0 } else { 0.5 };
            for i in 0..SIDES {
                let mid = ring(i, 0.0, 1.0) + ring(i + 1, 0.0, 1.0);
                let n = if p.shape == Shape::Cone { mid.normalize() + Vec3::Y * 0.6 } else { mid.normalize() };
                face(vec![ring(i, -0.5, 0.5), ring(i + 1, -0.5, 0.5), ring(i + 1, 0.5, top), ring(i, 0.5, top)], n);
            }
            if top > 0.0 { face((0..SIDES).map(|i| ring(i, 0.5, 0.5)).collect(), Vec3::Y) }
            face((0..SIDES).map(|i| ring(i, -0.5, 0.5)).collect(), -Vec3::Y);
        }
        Shape::Shard => for i in 0..6 {
            let at = |i: usize| { let a = i as f32 / 6.0 * std::f32::consts::TAU; Vec3::new(a.cos() * 0.5, 0.0, a.sin() * 0.5) };
            for y in [0.5, -0.5] { face(vec![at(i), at(i + 1), Vec3::Y * y], (at(i) + at(i + 1)).normalize() + Vec3::Y * y.signum() * 0.5) }
        },
        _ => for (n, u, v) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] {
            for s in [0.5, -0.5] { face(vec![n * s - u * 0.5 - v * 0.5, n * s + u * 0.5 - v * 0.5, n * s + u * 0.5 + v * 0.5, n * s - u * 0.5 + v * 0.5], n * s.signum()) }
        },
    }
    all
}

/// Draws a model into so many pixels, looked at along -X, turned a little so that it has depth.
fn picture(m: &BlockModel, w: i32, h: i32, turn: Quat) -> Icon {
    let mut dots = vec![[0; 4]; (w * h) as usize];
    let mut parts: Vec<(Paint, Vec<(Vec<Vec3>, Vec3)>)> = m.parts.iter().map(|p| (p.paint, faces(p).into_iter().map(|(f, n)| {
        let n = turn * p.rot * (n / p.size.max(Vec3::splat(1e-3)));
        (f.into_iter().map(|c| turn * (p.pos + p.rot * (c * p.size))).collect(), n.normalize_or_zero())
    }).collect())).collect();
    parts.extend(m.hulls.iter().map(|h| (h.paint, super::shapes::wrapped(&h.points).into_iter().map(|t| { let [a, b, c] = t.map(|p| turn * p); (vec![a, b, c], (b - a).cross(c - a).normalize_or_zero()) }).collect())));
    let (mut lo, mut hi) = (Vec3::splat(1e9), Vec3::splat(-1e9));
    for c in parts.iter().flat_map(|p| p.1.iter().flat_map(|f| f.0.iter())) { (lo, hi) = (lo.min(*c), hi.max(*c)) }
    if lo.x > hi.x { return Icon { w, h, dots } }
    // Across is -z (what points ahead points right), up is y, and x is how near it is.
    let (fw, fh) = (w * FINER, h * FINER);
    let each = ((hi.z - lo.z) / (fw - 2 * FINER) as f32).max((hi.y - lo.y) / (fh - 2 * FINER) as f32).max(1e-5);
    let mid = (lo + hi) / 2.0;
    let mut finer = vec![[0; 4]; (fw * fh) as usize];
    let mut deep = vec![-1e9_f32; finer.len()];
    for (paint, faces) in &parts {
        let glows = matches!(paint, Paint::Glow | Paint::Spark | Paint::Aether | Paint::Red | Paint::Green | Paint::Blue | Paint::Violet);
        let metal = matches!(paint, Paint::Steel | Paint::Iron | Paint::Metal | Paint::Gold | Paint::Copper | Paint::Gunmetal | Paint::Dark);
        for (f, n) in faces {
            if n.x <= 0.0 { continue }
            let lit = n.dot(LIGHT.normalize()).max(0.0);
            let level = ((0.30 + 0.70 * lit) * SHADES).round() / SHADES;
            let shine = if metal && lit > 0.86 { 0.16 } else { 0.0 };
            // What is dark leans to blue, what is lit to the lamp.
            let tint = if glows { [1.25; 3] } else { [0.92 + 0.42 * level, 0.95 + 0.33 * level, 1.10 + 0.14 * level].map(|t| t * (0.36 + 0.92 * level)) };
            let c = paint.rgb();
            let ink: Ink = std::array::from_fn(|i| if i == 3 { 255 } else { ((c[i].max(0.06) * tint[i] + shine) * 255.0).clamp(0.0, 255.0) as u8 });
            let flat: Vec<Vec3> = f.iter().map(|q| Vec3::new((mid.z - q.z) / each + fw as f32 / 2.0, (mid.y - q.y) / each + fh as f32 / 2.0, q.x)).collect();
            for i in 1..flat.len() - 1 { fill(&mut finer, &mut deep, fw, fh, [flat[0], flat[i], flat[i + 1]], ink) }
        }
    }
    // Each dot: the colour that most of it has, or nothing when most of it is empty.
    let mut depth = vec![-1e9_f32; dots.len()];
    for y in 0..h { for x in 0..w {
        let mut seen: Vec<(Ink, u8)> = Vec::new();
        let (mut empty, mut far) = (0, -1e9_f32);
        for j in 0..FINER { for i in 0..FINER {
            let n = ((y * FINER + j) * fw + x * FINER + i) as usize;
            if finer[n][3] == 0 { empty += 1; continue }
            far = far.max(deep[n]);
            if let Some(s) = seen.iter_mut().find(|s| s.0 == finer[n]) { s.1 += 1 } else { seen.push((finer[n], 1)) }
        } }
        if empty > FINER * FINER * 6 / 10 { continue }
        if let Some(s) = seen.iter().max_by_key(|s| s.1) { dots[(y * w + x) as usize] = s.0; depth[(y * w + x) as usize] = far }
    } }
    // A lit upper edge, a line where one thing is before another, and a dark one round it all.
    let (full, reach) = (dots.clone(), (hi.x - lo.x).max(1e-3));
    for y in 0..h { for x in 0..w {
        let at = |x: i32, y: i32| (x >= 0 && y >= 0 && x < w && y < h).then(|| (y * w + x) as usize).filter(|n| full[*n][3] > 0);
        let n = (y * w + x) as usize;
        if at(x, y).is_some() {
            let mixed = |to: Ink, k: f32| oz_engine::canvas::mix(full[n], to, k);
            if at(x, y - 1).is_none() { dots[n] = mixed([255, 244, 220, 255], 0.30) } else if at(x, y + 1).is_none() { dots[n] = mixed([8, 8, 20, 255], 0.30) }
            if [at(x - 1, y), at(x, y - 1)].into_iter().flatten().any(|o| depth[o] - depth[n] > reach * 0.16) { dots[n] = mixed([8, 8, 20, 255], 0.38) }
        } else if let Some(o) = [at(x + 1, y), at(x - 1, y), at(x, y + 1), at(x, y - 1)].into_iter().flatten().next() { dots[n] = oz_engine::canvas::mix([6, 6, 12, 255], full[o], 0.16) }
    } }
    Icon { w, h, dots }
}

fn fill(dots: &mut [Ink], deep: &mut [f32], w: i32, h: i32, t: [Vec3; 3], ink: Ink) {
    let area = (t[1] - t[0]).truncate().perp_dot((t[2] - t[0]).truncate());
    if area.abs() < 1e-4 { return }
    let (x0, x1) = (t.iter().map(|p| p.x).fold(f32::MAX, f32::min).floor().max(0.0) as i32, t.iter().map(|p| p.x).fold(f32::MIN, f32::max).ceil().min(w as f32) as i32);
    let (y0, y1) = (t.iter().map(|p| p.y).fold(f32::MAX, f32::min).floor().max(0.0) as i32, t.iter().map(|p| p.y).fold(f32::MIN, f32::max).ceil().min(h as f32) as i32);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let k = |a: Vec3, b: Vec3| (b.truncate() - a.truncate()).perp_dot(p - a.truncate()) / area;
            let (a, b, c) = (k(t[1], t[2]), k(t[2], t[0]), k(t[0], t[1]));
            if a < -0.02 || b < -0.02 || c < -0.02 { continue }
            let d = a * t[0].z + b * t[1].z + c * t[2].z;
            let n = (y * w + x) as usize;
            if d > deep[n] { (deep[n], dots[n]) = (d, ink) }
        }
    }
}

/// What is put up is seen a little from above: a rug from the side is a line.
fn works_turn() -> Quat {
    Quat::from_rotation_z(0.35) * Quat::from_rotation_y(-0.8)
}

impl Icons {
    fn draw(&mut self, c: &mut Canvas, k: u64, at: [i32; 4], share: f32, turn: Quat, model: impl FnOnce() -> BlockModel) {
        if self.0.len() > MOST { self.0.clear() }
        let i = self.0.entry(key((k, at[2], at[3]))).or_insert_with(|| picture(&model(), at[2], at[3], turn));
        for y in 0..i.h {
            for x in 0..i.w {
                let ink = i.dots[(y * i.w + x) as usize];
                if ink[3] > 0 { c.dot(at[0] + x, at[1] + y, oz_engine::canvas::fade(ink, share)) }
            }
        }
    }
    pub fn item(&mut self, c: &mut Canvas, i: &Item, at: [i32; 4], share: f32) {
        // A blade lies down; a plate and a core look at one.
        let turn = match i { Item::Blade { .. } => Quat::from_rotation_x(-1.25) * Quat::from_rotation_y(0.7), Item::Gun { .. } => Quat::from_rotation_y(-0.22) * Quat::from_rotation_z(0.12), _ => Quat::from_rotation_y(-1.1) * Quat::from_rotation_z(0.1) };
        self.draw(c, key(("item", i.look())), at, share, turn, || props::item(i));
    }
    pub fn stuff(&mut self, c: &mut Canvas, s: Stuff, at: [i32; 4], share: f32) {
        self.draw(c, key(("stuff", s)), at, share, Quat::from_rotation_z(0.45) * Quat::from_rotation_y(-0.8), || props::stuff(s));
    }
    pub fn works(&mut self, c: &mut Canvas, w: Works, at: [i32; 4], share: f32) {
        self.draw(c, key(("works", w)), at, share, works_turn(), || props::works(w, true));
    }
    pub fn car(&mut self, c: &mut Canvas, car: &crate::sim::car::Car, at: [i32; 4]) {
        let (kind, paint) = (car.kind, car.paint.paint());
        self.draw(c, key(("car", kind, paint)), at, 1.0, Quat::from_rotation_z(0.22) * Quat::from_rotation_y(-0.55), || super::vehicles::whole(kind, paint, false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_thing_has_a_picture() {
        for s in Stuff::ALL { assert!(picture(&props::stuff(s), 20, 16, Quat::IDENTITY).dots.iter().filter(|d| d[3] == 255).count() > 12, "{s:?}") }
        for w in Works::ALL { assert!(picture(&props::works(w, true), 30, 30, works_turn()).dots.iter().filter(|d| d[3] == 255).count() > 30, "{w:?}") }
    }
}
