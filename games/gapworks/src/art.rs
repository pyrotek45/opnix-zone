//! Small pictures drawn in code: stickers, and icons of parts, machines and levels made by a
//! little software renderer from the same shapes the 3D scene uses.

use crate::{font, shapes::{Shape, Skin, skin}};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use oz_brick::{build::{Build, Part}, level::{Form, Level}};
use std::f32::consts::{FRAC_PI_2, TAU};

pub fn picture(size: usize, data: Vec<u8>) -> Image {
    Image::new(Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

// ---------------------------------------------------------------------------- stickers

pub const STICKERS: usize = oz_brick::build::STICKERS as usize;
const N: usize = 96;

pub fn sticker_name(i: u8) -> String {
    const NAMES: [&str; 24] = ["Star", "Heart", "Bolt", "Flame", "Smile", "Angry face", "Eye", "Skull", "Target", "Checkers", "Stripes", "Hazard", "Arrow", "Cross", "Moon", "Sun", "Flower", "Gear", "Paw", "Drop", "Crown", "Note", "Shark mouth", "Dice"];
    match i { 0..24 => NAMES[i as usize].into(), 24..34 => format!("Number {}", i - 24), _ => format!("Letter {}", (b'A' + (i - 34) % 26) as char) }
}

fn cover(d: f32) -> f32 {
    (0.5 - d * N as f32 * 0.5).clamp(0.0, 1.0)
}

fn over(under: [f32; 4], c: [f32; 3], a: f32) -> [f32; 4] {
    let out = a + under[3] * (1.0 - a);
    if out <= 0.0 { return under }
    let m = |i: usize| (c[i] * a + under[i] * under[3] * (1.0 - a)) / out;
    [m(0), m(1), m(2), out]
}

fn poly(p: Vec2, pts: &[Vec2]) -> f32 {
    // Signed distance to a polygon.
    let mut d = f32::MAX;
    let mut inside = false;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        d = d.min(segment(p, a, b));
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { inside = !inside }
    }
    if inside { -d } else { d }
}

fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (ab, ap) = (b - a, p - a);
    let t = if ab.length_squared() > 0.0 { (ap.dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    ap.distance(ab * t)
}

fn star(p: Vec2, points: usize, outer: f32, inner: f32) -> f32 {
    let pts: Vec<Vec2> = (0..points * 2).map(|i| Vec2::from_angle(FRAC_PI_2 + i as f32 * TAU / (points * 2) as f32) * if i % 2 == 0 { outer } else { inner }).collect();
    poly(p, &pts)
}

const RED: [f32; 3] = [0.87, 0.16, 0.13];
const GOLD: [f32; 3] = [1.0, 0.76, 0.15];
const WHITE: [f32; 3] = [0.97, 0.97, 0.95];
const INK: [f32; 3] = [0.07, 0.07, 0.09];
const BLUE: [f32; 3] = [0.2, 0.52, 0.93];
const GREEN: [f32; 3] = [0.22, 0.66, 0.34];

/// Layers of (distance, colour), bottom first. `p` runs -1 to 1, y up.
fn layers(i: u8, p: Vec2) -> Vec<(f32, [f32; 3])> {
    let c = |x: f32, y: f32, r: f32| p.distance(vec2(x, y)) - r;
    let v = |l: &[(f32, f32)]| poly(p, &l.iter().map(|q| vec2(q.0, q.1)).collect::<Vec<_>>());
    let boxed = |w: f32, h: f32| (p.x.abs() - w).max(p.y.abs() - h);
    let line = |a: (f32, f32), b: (f32, f32), r: f32| segment(p, vec2(a.0, a.1), vec2(b.0, b.1)) - r;
    match i {
        0 => vec![(star(p, 5, 0.92, 0.4), INK), (star(p, 5, 0.78, 0.33), GOLD)],
        1 => { let q = vec2(p.x.abs(), p.y); let h = (q.distance(vec2(0.36, 0.28)) - 0.42).min(poly(q, &[vec2(-0.1, 0.4), vec2(0.7, 0.05), vec2(0.0, -0.8), vec2(-0.1, -0.7)])); vec![(h - 0.09, WHITE), (h, RED)] }
        2 => { let d = v(&[(0.15, 0.9), (-0.55, -0.1), (-0.05, -0.1), (-0.2, -0.9), (0.55, 0.2), (0.05, 0.2)]); vec![(d - 0.09, INK), (d, GOLD)] }
        3 => { let f = |k: f32| v(&[(0.0, 0.9 * k), (0.25 * k, 0.4 * k), (0.5 * k, 0.6 * k), (0.62 * k, -0.1 * k), (0.4 * k, -0.7 * k), (-0.4 * k, -0.7 * k), (-0.62 * k, -0.1 * k), (-0.35 * k, 0.45 * k), (-0.2 * k, 0.2 * k)]); vec![(f(1.0), RED), (f(0.68), [1.0, 0.5, 0.1]), (f(0.38), GOLD)] }
        4 => vec![(c(0., 0., 0.9), INK), (c(0., 0., 0.8), GOLD), (c(-0.3, 0.22, 0.12), INK), (c(0.3, 0.22, 0.12), INK), ((c(0., 0., 0.5)).abs().max(p.y + 0.12) - 0.07, INK)],
        5 => vec![(c(0., 0., 0.9), INK), (c(0., 0., 0.8), RED), (c(-0.3, 0.1, 0.13), WHITE), (c(0.3, 0.1, 0.13), WHITE), (line((-0.5, 0.45), (-0.15, 0.25), 0.07), INK), (line((0.5, 0.45), (0.15, 0.25), 0.07), INK), (line((-0.3, -0.4), (0.3, -0.4), 0.08), INK)],
        6 => vec![(c(0., 0., 0.88), INK), (c(0., 0., 0.78), WHITE), (c(0.08, 0., 0.46), BLUE), (c(0.1, 0., 0.26), INK), (c(0.25, 0.18, 0.1), WHITE)],
        7 => vec![(c(0., 0.15, 0.68).min(boxed(0.36, 0.78).max(p.y)), WHITE), (c(-0.27, 0.12, 0.2), INK), (c(0.27, 0.12, 0.2), INK), (v(&[(0.0, -0.08), (0.1, -0.28), (-0.1, -0.28)]), INK), (line((-0.12, -0.5), (-0.12, -0.78), 0.03), INK), (line((0.12, -0.5), (0.12, -0.78), 0.03), INK)],
        8 => vec![(c(0., 0., 0.9), RED), (c(0., 0., 0.66), WHITE), (c(0., 0., 0.42), RED), (c(0., 0., 0.18), WHITE)],
        9 => { let q = ((p + 1.0) * 2.0).floor(); vec![(boxed(0.95, 0.95), WHITE), (if (q.x + q.y) as i32 % 2 == 0 { boxed(0.95, 0.95) } else { 1.0 }, INK)] }
        10 => vec![(line((-0.3, -0.95), (-0.3, 0.95), 0.18).max(boxed(0.95, 0.95)), RED), (line((0.3, -0.95), (0.3, 0.95), 0.18).max(boxed(0.95, 0.95)), RED)],
        11 => { let s = ((p.x + p.y) * 1.6).rem_euclid(1.0); vec![(boxed(0.95, 0.95), GOLD), (if s < 0.5 { boxed(0.95, 0.95) } else { 1.0 }, INK)] }
        12 => { let d = v(&[(0.85, 0.0), (0.1, 0.7), (0.1, 0.3), (-0.8, 0.3), (-0.8, -0.3), (0.1, -0.3), (0.1, -0.7)]); vec![(d - 0.07, INK), (d, WHITE)] }
        13 => vec![(line((-0.6, -0.6), (0.6, 0.6), 0.22), INK), (line((-0.6, 0.6), (0.6, -0.6), 0.22), INK), (line((-0.6, -0.6), (0.6, 0.6), 0.13), RED), (line((-0.6, 0.6), (0.6, -0.6), 0.13), RED)],
        14 => vec![(c(0., 0., 0.8).max(-c(0.38, 0.2, 0.68)), GOLD)],
        15 => vec![(star(p, 12, 0.92, 0.6), [1.0, 0.55, 0.1]), (c(0., 0., 0.52), GOLD)],
        16 => { let mut l: Vec<(f32, [f32; 3])> = (0..6).map(|k| { let a = Vec2::from_angle(k as f32 * TAU / 6.0) * 0.52; (p.distance(a) - 0.33, [0.95, 0.45, 0.7]) }).collect(); l.push((c(0., 0., 0.28), GOLD)); l }
        17 => { let teeth = (p.to_angle() * 8.0).cos() * 0.1; vec![((p.length() - 0.72 - teeth.clamp(-0.07, 0.07)).max(-c(0., 0., 0.3)), [0.5, 0.54, 0.6])] }
        18 => vec![(c(0., -0.25, 0.42), INK), (c(-0.55, 0.15, 0.19), INK), (c(-0.2, 0.5, 0.2), INK), (c(0.2, 0.5, 0.2), INK), (c(0.55, 0.15, 0.19), INK)],
        19 => { let d = c(0., -0.25, 0.55).min(v(&[(0.0, 0.9), (0.46, 0.05), (-0.46, 0.05)])); vec![(d, BLUE), (c(-0.2, -0.3, 0.12), WHITE)] }
        20 => { let d = v(&[(-0.8, -0.55), (0.8, -0.55), (0.85, 0.5), (0.4, 0.05), (0.0, 0.75), (-0.4, 0.05), (-0.85, 0.5)]); vec![(d - 0.06, INK), (d, GOLD), (c(0., -0.25, 0.12), RED)] }
        21 => vec![(c(-0.35, -0.5, 0.26), INK), (line((-0.12, -0.5), (-0.12, 0.7), 0.07), INK), (line((-0.12, 0.7), (0.5, 0.4), 0.1), INK)],
        22 => { let mouth = boxed(0.95, 0.5); let tooth = ((p.x * 3.0).rem_euclid(1.0) - 0.5).abs() * 0.7; vec![(mouth, INK), (mouth.max(-(p.y - 0.12 - tooth)), WHITE), (mouth.max(p.y + 0.12 + tooth), WHITE)] }
        23 => vec![(boxed(0.72, 0.72) - 0.14, INK), (boxed(0.68, 0.68) - 0.1, WHITE), (c(-0.4, 0.4, 0.15), INK), (c(0.4, 0.4, 0.15), INK), (c(0., 0., 0.15), INK), (c(-0.4, -0.4, 0.15), INK), (c(0.4, -0.4, 0.15), INK)],
        _ => {
            let ch = if i < 34 { (b'0' + i - 24) as char } else { (b'A' + (i - 34) % 26) as char };
            let strokes = font::strokes(ch).unwrap_or_default();
            let wide = strokes.iter().flatten().map(|q| q.x).fold(0.0, f32::max) + 0.5;
            let q = vec2(p.x * 4.3 + wide * 0.5, p.y * 4.3 + 3.5);
            let d = strokes.iter().flat_map(|s| s.windows(2)).map(|w| segment(q, w[0], w[1])).fold(f32::MAX, f32::min) / 4.3;
            vec![(d - 0.24, INK), (d - 0.13, [WHITE, GOLD, WHITE][i as usize % 3])]
        }
    }
}

pub fn sticker(i: u8) -> Image {
    let mut data = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let p = vec2((x as f32 + 0.5) / N as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / N as f32 * 2.0);
            let mut c = [1.0, 1.0, 1.0, 0.0];
            for (d, colour) in layers(i, p) {
                c = over(c, colour, cover(d));
            }
            data.extend(c.map(|v| (v * 255.0) as u8));
        }
    }
    picture(N, data)
}

const _: [f32; 3] = GREEN;

// ---------------------------------------------------------------------------- icons

/// Everything to draw: shapes with a colour that multiplies theirs.
pub type Pile = Vec<(Shape, [f32; 3], bool)>;

fn linear(c: [u8; 3]) -> [f32; 3] {
    let l = Color::srgb_u8(c[0], c[1], c[2]).to_linear();
    [l.red, l.green, l.blue]
}

pub fn part_pile(part: &Part, out: &mut Pile) {
    let place = Transform::from_translation(part.at.as_vec3()).with_rotation(part.orient().quat());
    for l in &part.def().looks {
        let (skin, tint) = skin(l.tint);
        let colour = match skin {
            Skin::Paint => linear(part.colour),
            Skin::Metal => [0.42, 0.45, 0.5],
            Skin::Flat => [1.0; 3],
            Skin::Glow(h) => linear([(h >> 16) as u8, (h >> 8) as u8, h as u8]),
        };
        let mut s = Shape::new();
        s.tint(tint).at(place * Transform::from_translation(l.at).with_rotation(l.rot)).prim(l.prim);
        out.push((s, colour, matches!(skin, Skin::Glow(_))));
    }
}

pub fn build_pile(b: &Build) -> Pile {
    let mut out = Vec::new();
    for p in b.parts.iter().take(300) { part_pile(p, &mut out) }
    out
}

/// A machine drawn on blue squared paper.
pub fn blueprint(b: &Build) -> Image {
    const SIZE: usize = 150;
    let ink = icon(&build_pile(b), SIZE, FRONT);
    let mut out = Vec::with_capacity(ink.len());
    for (i, px) in ink.chunks(4).enumerate() {
        let (x, y) = (i % SIZE, i / SIZE);
        let paper = if x.is_multiple_of(50) || y.is_multiple_of(50) { [92.0, 142.0, 204.0] } else if x.is_multiple_of(10) || y.is_multiple_of(10) { [52.0, 104.0, 172.0] } else { [36.0, 86.0, 154.0] };
        let a = px[3] as f32 / 255.0;
        out.extend([0, 1, 2].map(|c| (px[c] as f32 * a + paper[c] * (1.0 - a)) as u8));
        out.push(255);
    }
    picture(SIZE, out)
}

pub fn level_pile(l: &Level) -> Pile {
    let mut out = Vec::new();
    let hex = |h: u32| linear([(h >> 16) as u8, (h >> 8) as u8, h as u8]);
    let mut put = |b: &oz_brick::level::Block| {
        // Legs and cabinets down to the floor are cut short.
        let mut b = *b;
        let low = b.at.y - b.size.y * 0.5;
        if b.rot == Quat::IDENTITY && low < l.goal.lo.y.min(0.0) - 9.0 && b.form == Form::Box {
            let top = b.at.y + b.size.y * 0.5;
            let bottom = (l.goal.lo.y.min(0.0) - 9.0).min(top - 0.5);
            (b.at.y, b.size.y) = ((top + bottom) * 0.5, top - bottom);
        }
        let mut s = Shape::new();
        block_shape(&mut s, &b, Transform::from_translation(b.at).with_rotation(b.rot));
        out.push((s, hex(b.colour), false));
    };
    l.blocks.iter().for_each(&mut put);
    l.props.iter().for_each(|p| put(&p.block));
    l.movers.iter().for_each(|p| put(&p.block));
    for w in &l.water {
        let mut s = Shape::new();
        s.at(Transform::from_translation((w.lo + w.hi) * 0.5 + Vec3::Y * ((w.hi.y - w.lo.y) * 0.5 - 0.1))).block(Vec3::new(w.hi.x - w.lo.x, 0.2, w.hi.z - w.lo.z), 0.05);
        out.push((s, [0.05, 0.3, 0.5], false));
    }
    if l.goal.hi.x <= l.goal.lo.x { return out }
    let mut s = Shape::new();
    s.at(Transform::from_xyz(l.goal.lo.x + 1.0, l.goal.lo.y + 6.0, -8.0)).block(Vec3::new(0.6, 12.0, 0.6), 0.1);
    s.at(Transform::from_xyz(l.goal.lo.x + 4.4, l.goal.lo.y + 9.5, -8.0)).block(Vec3::new(6.0, 4.0, 0.4), 0.1);
    out.push((s, [0.8, 0.08, 0.05], true));
    out
}

/// The shape of a level block about its middle.
pub fn block_shape(s: &mut Shape, b: &oz_brick::level::Block, at: Transform) {
    match b.form {
        Form::Box => { s.at(at).block(b.size, 0.12); }
        Form::Ball => { s.at(at).ball(b.size.x * 0.5); }
        Form::Drum => { s.at(at * Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2))).disc(b.size.x * 0.5, b.size.y); }
        Form::Ramp => { s.at(at).ramp(b.size, 1.0); }
    }
}

/// Draws a pile from the front left, a little above, fitted to a square picture.
pub fn icon(pile: &Pile, size: usize, from: Vec3) -> Vec<u8> {
    let ss = size * 2;
    let view = Quat::from_mat3(&Mat3::from_cols({  Vec3::Y.cross(from).normalize() }, { let r = Vec3::Y.cross(from).normalize(); from.normalize().cross(r) }, from.normalize())).inverse();
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (s, ..) in pile {
        for p in &s.pos {
            let q = view * Vec3::from_array(*p);
            (lo, hi) = (lo.min(q), hi.max(q));
        }
    }
    let mid = (lo + hi) * 0.5;
    let scale = ss as f32 * 0.92 / (hi - lo).truncate().max_element().max(0.01);
    let mut depth = vec![f32::MIN; ss * ss];
    let mut colour = vec![[0.0_f32; 4]; ss * ss];
    let sun = vec3(-0.35, 0.75, 0.6).normalize();
    for (s, tint, glow) in pile {
        let pts: Vec<Vec3> = s.pos.iter().map(|p| { let q = view * Vec3::from_array(*p) - mid; vec3(q.x * scale + ss as f32 * 0.5, ss as f32 * 0.5 - q.y * scale, q.z) }).collect();
        for t in s.idx.chunks(3) {
            let (a, b, c) = (pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
            let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if area.abs() < 1e-6 { continue }
            let (x0, x1) = (a.x.min(b.x).min(c.x).floor().max(0.0) as usize, (a.x.max(b.x).max(c.x).ceil() as usize).min(ss - 1));
            let (y0, y1) = (a.y.min(b.y).min(c.y).floor().max(0.0) as usize, (a.y.max(b.y).max(c.y).ceil() as usize).min(ss - 1));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
                    let w1 = ((p.x - a.x) * (c.y - a.y) - (p.y - a.y) * (c.x - a.x)) / area;
                    let w2 = ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) / area;
                    let w0 = 1.0 - w1 - w2;
                    if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 { continue }
                    let z = a.z * w0 + b.z * w1 + c.z * w2;
                    let i = y * ss + x;
                    if z <= depth[i] { continue }
                    depth[i] = z;
                    let n = (view * (Vec3::from_array(s.nor[t[0] as usize]) * w0 + Vec3::from_array(s.nor[t[1] as usize]) * w1 + Vec3::from_array(s.nor[t[2] as usize]) * w2)).normalize_or_zero();
                    let v = s.col[t[0] as usize];
                    let light = if *glow { 1.1 } else { 0.32 + 0.3 * n.y.max(-0.3) + 0.75 * n.dot(sun).max(0.0) };
                    let shine = if *glow { 0.0 } else { n.dot((sun + Vec3::Z).normalize()).max(0.0).powf(40.0) * 0.35 };
                    colour[i] = [v[0] * tint[0] * light + shine, v[1] * tint[1] * light + shine, v[2] * tint[2] * light + shine, 1.0];
                }
            }
        }
    }
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let mut sum = Vec4::ZERO;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { sum += Vec4::from_array(colour[(y * 2 + dy) * ss + x * 2 + dx]) }
            let c = if sum.w > 0.0 { sum.truncate() / sum.w } else { Vec3::ZERO };
            let s = Color::linear_rgb(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0)).to_srgba().to_u8_array();
            out.extend([s[0], s[1], s[2], (sum.w * 63.75) as u8]);
        }
    }
    out
}

pub const FRONT: Vec3 = Vec3::new(-0.55, 0.62, 0.9);

pub fn part_icon(kind: u16) -> Image {
    let mut pile = Vec::new();
    let d = oz_brick::catalog::def(kind);
    // Wheels and gears are drawn face on.
    let turn = if d.id.starts_with("saw_") || matches!(d.family, oz_brick::part::Family::Wheels | oz_brick::part::Family::Drive) && !d.id.starts_with("tread") { oz_brick::designs::along_z(true) } else { oz_brick::grid::Orient(0) };
    part_pile(&Part::new(kind, IVec3::ZERO, turn), &mut pile);
    picture(96, icon(&pile, 96, FRONT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sticker_and_part_has_a_picture() {
        for i in 0..STICKERS as u8 {
            let img = sticker(i);
            let ink = img.data.unwrap().chunks(4).filter(|p| p[3] > 128).count();
            assert!(ink > N * N / 30, "sticker {} is blank", sticker_name(i));
        }
        for k in 0..oz_brick::catalog::all().len() as u16 {
            let img = part_icon(k);
            let ink = img.data.unwrap().chunks(4).filter(|p| p[3] > 128).count();
            assert!(ink > 60, "{} is blank", oz_brick::catalog::def(k).id);
        }
    }

    /// `GAPWORKS_SHEET=out.ppm cargo test sheet` writes every icon on one page to look at.
    #[test]
    fn sheet() {
        let Some(path) = std::env::var_os("GAPWORKS_SHEET") else { return };
        let pics: Vec<Vec<u8>> = (0..oz_brick::catalog::all().len() as u16).map(|k| part_icon(k).data.unwrap()).chain((0..STICKERS as u8).map(|i| sticker(i).data.unwrap())).chain(oz_brick::levels::all().iter().map(|l| icon(&level_pile(l), 96, vec3(-0.2, 0.45, 0.9)))).collect();
        let (cols, rows) = (16, pics.len().div_ceil(16));
        let mut out = format!("P6 {} {} 255\n", cols * 96, rows * 96).into_bytes();
        for y in 0..rows * 96 {
            for x in 0..cols * 96 {
                let px = pics.get(y / 96 * cols + x / 96).map_or([0, 0, 0, 0], |p| { let i = ((y % 96) * 96 + x % 96) * 4; [p[i], p[i + 1], p[i + 2], p[i + 3]] });
                let a = px[3] as f32 / 255.0;
                out.extend([0, 1, 2].map(|i| (px[i] as f32 * a + [52.0, 60.0, 74.0][i] * (1.0 - a)) as u8));
            }
        }
        std::fs::write(path, out).unwrap();
    }

    /// `GAPWORKS_SHOTS=folder cargo test shots` draws machines on their levels, large.
    #[test]
    fn shots() {
        let Some(dir) = std::env::var_os("GAPWORKS_SHOTS").map(std::path::PathBuf::from) else { return };
        let save = |name: &str, pile: &Pile, from: Vec3| {
            let size = 1000;
            let px = icon(pile, size, from);
            let mut out = format!("P6 {size} {size} 255\n").into_bytes();
            for p in px.chunks(4) {
                let a = p[3] as f32 / 255.0;
                out.extend([0, 1, 2].map(|i| (p[i] as f32 * a + [52.0, 60.0, 74.0][i] * (1.0 - a)) as u8));
            }
            std::fs::write(dir.join(format!("{name}.ppm")), out).unwrap();
        };
        for (i, page) in crate::tutor::pages().iter().enumerate() {
            let Some(make) = page.example else { continue };
            let mut b = make();
            crate::game::dress(&mut b, i as u64);
            save(&format!("machine{i:02}"), &build_pile(&b), FRONT);
        }
        for n in [1, 13, 18, 23, 28, 32, 37, 40] {
            let level = &oz_brick::levels::all()[n - 1];
            let (_, design, _) = oz_brick::proven::all().into_iter().find(|w| w.0 as usize == n).unwrap();
            let mut b = design.build(n as u8);
            crate::game::dress(&mut b, n as u64);
            let at = oz_brick::sim::Sim::spawn_pose(level, &b, 0.0).at;
            let mut pile = level_pile(level);
            for mut part in build_pile(&b) {
                for p in &mut part.0.pos { *p = (Vec3::from_array(*p) + at).to_array(); }
                pile.push(part);
            }
            save(&format!("level{n:02}"), &pile, vec3(-0.75, 0.55, 0.8));
        }
    }
}
