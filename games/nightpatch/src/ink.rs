//! A little drawing board for everything printed: panels, screens, signs, posters, floors.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use oz_core::strokes;

/// A colour from `0xRRGGBB`, as light (not as a screen stores it).
pub fn hex(rgb: u32) -> Vec3 {
    let c = |s: u32| {
        let v = (rgb >> s & 0xff) as f32 / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    Vec3::new(c(16), c(8), c(0))
}

fn store(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    ((if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8
}

#[derive(Clone)]
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Vec3>,
    /// Where something was painted, for whoever wants to know.
    pub touched: Option<Vec<[usize; 4]>>,
}

/// How letters stand to the point they are put at.
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

impl Canvas {
    pub fn new(w: usize, h: usize, color: Vec3) -> Self {
        Self { w, h, px: vec![color; w * h], touched: None }
    }

    /// Paints wherever `cover` says so (0 to 1) inside a box.
    pub fn paint(&mut self, from: Vec2, to: Vec2, color: Vec3, cover: impl Fn(Vec2) -> f32) {
        if let Some(t) = &mut self.touched {
            let end = |v: f32, m: usize| (v.max(0.0) as usize).min(m);
            t.push([end(from.x.floor(), self.w), end(from.y.floor(), self.h), end(to.x.ceil(), self.w), end(to.y.ceil(), self.h)]);
        }
        let x = from.x.floor().max(0.0) as usize..(to.x.ceil().max(0.0) as usize).min(self.w);
        for y in from.y.floor().max(0.0) as usize..(to.y.ceil().max(0.0) as usize).min(self.h) {
            for x in x.clone() {
                let k = cover(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if k > 0.0 {
                    let p = &mut self.px[y * self.w + x];
                    *p = p.lerp(color, k);
                }
            }
        }
    }

    /// A box one can see through, evenly.
    pub fn veil(&mut self, mid: Vec2, size: Vec2, round: f32, color: Vec3, alpha: f32) {
        let half = size * 0.5;
        self.paint(mid - half - 1.0, mid + half + 1.0, color, |p| {
            let d = (p - mid).abs() - half + round;
            (0.5 - (d.max(Vec2::ZERO).length() + d.max_element().min(0.0) - round)).min(1.0) * alpha
        });
    }

    /// A box with round corners round `mid`. (With a small `alpha` only its edge is soft; for
    /// something to see through there is [`Canvas::veil`].)
    pub fn slab(&mut self, mid: Vec2, size: Vec2, round: f32, color: Vec3, alpha: f32) {
        let half = size * 0.5;
        self.paint(mid - half - 1.0, mid + half + 1.0, color, |p| {
            let d = (p - mid).abs() - half + round;
            (0.5 - (d.max(Vec2::ZERO).length() + d.max_element().min(0.0) - round)) * alpha
        });
    }

    pub fn disc(&mut self, mid: Vec2, r: f32, color: Vec3, alpha: f32) {
        self.paint(mid - r - 1.0, mid + r + 1.0, color, |p| (r + 0.5 - p.distance(mid)).min(1.0) * alpha);
    }

    pub fn ring(&mut self, mid: Vec2, r: f32, thick: f32, color: Vec3, alpha: f32) {
        let out = r + thick + 1.0;
        self.paint(mid - out, mid + out, color, |p| (thick * 0.5 + 0.5 - (p.distance(mid) - r).abs()).min(1.0) * alpha);
    }

    pub fn line(&mut self, a: Vec2, b: Vec2, thick: f32, color: Vec3, alpha: f32) {
        let ab = b - a;
        let len = ab.length_squared().max(1e-6);
        self.paint(a.min(b) - thick - 1.0, a.max(b) + thick + 1.0, color, |p| {
            let k = ((p - a).dot(ab) / len).clamp(0.0, 1.0);
            (thick * 0.5 + 0.5 - p.distance(a + ab * k)).min(1.0) * alpha
        });
    }

    pub fn path(&mut self, points: &[Vec2], thick: f32, color: Vec3, alpha: f32) {
        for w in points.windows(2) {
            self.line(w[0], w[1], thick, color, alpha);
        }
    }

    /// Capital letters `size` high, their middle line at `at.y`, squeezed to fit `room` if needed.
    pub fn text(&mut self, at: Vec2, words: &str, size: f32, room: f32, side: Side, color: Vec3) {
        let unit = size / 6.0;
        let wide = text_width(words) * unit;
        let squeeze = (room / wide.max(1e-3)).min(1.0);
        let wide = wide * squeeze;
        let mut x = at.x - match side { Side::Left => 0.0, Side::Middle => wide * 0.5, Side::Right => wide };
        let thick = (size * 0.15).max(1.05) * (0.6 + 0.4 * squeeze);
        for ch in words.chars() {
            if let Some(paths) = strokes::paths(ch) {
                for path in paths {
                    let points: Vec<Vec2> = path.into_iter().map(|p| Vec2::new(x + p.x * unit * squeeze, at.y + size * 0.5 - p.y * unit)).collect();
                    if points.len() == 1 {
                        self.disc(points[0], thick * 0.6, color, 1.0);
                    }
                    self.path(&points, thick, color, 1.0);
                }
            }
            x += (strokes::width(ch) + 1.7) * unit * squeeze;
        }
    }

    pub fn image(&self, tiled: bool) -> Image {
        self.finish(tiled, None)
    }

    /// A picture where `clear` says how see-through each point is not.
    pub fn cutout(&self, solid: impl Fn(usize) -> f32) -> Image {
        self.finish(false, Some(&(0..self.px.len()).map(solid).collect::<Vec<_>>()))
    }

    fn finish(&self, tiled: bool, alpha: Option<&[f32]>) -> Image {
        // Smaller and smaller copies, so fine print does not crawl from afar.
        let (mut w, mut h) = (self.w, self.h);
        let mut level: Vec<Vec4> = self.px.iter().enumerate().map(|(n, p)| p.extend(alpha.map_or(1.0, |a| a[n]))).collect();
        let mut data = Vec::with_capacity(w * h * 6);
        let mut mips = 0;
        loop {
            data.extend(level.iter().flat_map(|p| [store(p.x), store(p.y), store(p.z), (p.w * 255.0 + 0.5) as u8]));
            mips += 1;
            if w == 1 && h == 1 {
                break;
            }
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            level = (0..nh * nw)
                .map(|n| {
                    let (x, y) = (n % nw * 2, n / nw * 2);
                    let at = |x: usize, y: usize| level[y.min(h - 1) * w + x.min(w - 1)];
                    (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) * 0.25
                })
                .collect();
            (w, h) = (nw, nh);
        }
        let mut image = Image::new_uninit(Extent3d { width: self.w as u32, height: self.h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        image.data = Some(data);
        image.texture_descriptor.mip_level_count = mips;
        let edge = if tiled { ImageAddressMode::Repeat } else { ImageAddressMode::ClampToEdge };
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: edge, address_mode_v: edge, mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 8, ..default() });
        image
    }

    /// The bumps of a height map (`height` at each point), as a picture a surface takes.
    pub fn bumps(w: usize, h: usize, strong: f32, height: impl Fn(usize, usize) -> f32) -> Image {
        let map: Vec<f32> = (0..w * h).map(|n| height(n % w, n / w)).collect();
        let at = |x: usize, y: usize| map[(y % h) * w + x % w];
        let data = (0..w * h)
            .flat_map(|n| {
                let (x, y) = (n % w, n / w);
                let v = Vec3::new((at(x + w - 1, y) - at(x + 1, y)) * strong, (at(x, y + h - 1) - at(x, y + 1)) * strong, 1.0).normalize() * 0.5 + 0.5;
                [(v.x * 255.0) as u8, (v.y * 255.0) as u8, (v.z * 255.0) as u8, 255]
            })
            .collect();
        let mut image = Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, ..default() });
        image
    }
}

/// In sixths of a letter's height.
pub fn text_width(words: &str) -> f32 {
    (words.chars().map(|c| strokes::width(c) + 1.7).sum::<f32>() - 1.7).max(0.0)
}

/// A number from two others, 0 to 1, always the same.
pub fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ n >> 12).wrapping_mul(0x297a_2d39);
    (n ^ n >> 15) as f32 / u32::MAX as f32
}

/// Soft lumps, repeating every `wrap` in both directions.
pub fn lumps(p: Vec2, wrap: i32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let at = |x: i32, y: i32| hash((i.x as i32 + x).rem_euclid(wrap), (i.y as i32 + y).rem_euclid(wrap));
    let a = at(0, 0) + (at(1, 0) - at(0, 0)) * f.x;
    let b = at(0, 1) + (at(1, 1) - at(0, 1)) * f.x;
    a + (b - a) * f.y
}

/// Lumps on lumps.
pub fn cloud(p: Vec2, wrap: i32, more: u32) -> f32 {
    let (mut sum, mut k, mut p, mut w) = (0.0, 0.5, p, wrap);
    for _ in 0..more {
        sum += lumps(p, w) * k;
        k *= 0.5;
        p *= 2.0;
        w *= 2;
    }
    sum
}
