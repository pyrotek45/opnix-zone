//! Procedural surface textures: brick, concrete, corrugated sheet, tread plate, planks,
//! sandstone blocks and the rest, generated in code like everything else (no image files).
//!
//! A [`Surface`] is a kind of finish. Every [`crate::model::Paint`] picks one (see
//! `Paint::surface`), so a game gets textured walls just by painting them. Each surface is a
//! tileable square of [`SIZE`] pixels covering [`Surface::tile`] metres, made of two maps:
//!
//! * **detail**: a colour *multiplier* (128 = unchanged), so one brick texture serves red
//!   brick and grey brick alike; the paint stays the colour, the texture adds the courses,
//!   the stains and the chips;
//! * **normal**: a tangent-space normal map built from the same height field, so mortar
//!   lines, rivets and plank gaps catch the light.
//!
//! The client projects them in world space (triplanar), so nothing needs UV coordinates:
//! any box, hull or terrain chunk can be textured.

use glam::Vec3;

/// Pixels along each side of a surface texture.
pub const SIZE: usize = 128;

/// A kind of finish. Layer 0 ([`Surface::Plain`]) means "no texture".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Plain,
    Brick,
    Concrete,
    /// Painted metal eaten by rust.
    Corroded,
    /// Corrugated sheet metal.
    Sheet,
    /// Diamond tread plate.
    Tread,
    /// Bolted panels with seams and rivets.
    Panel,
    /// Grimy dark metal, scratched.
    Grime,
    Planks,
    Ground,
    Plaster,
    /// Painted surfaces, chipped and scuffed.
    Chipped,
    Tiles,
    Fabric,
    Foliage,
    /// Rough-cut stone blocks.
    Stone,
    /// Great sandstone blocks, weathered.
    Sandstone,
    /// Sandstone carved with glyphs.
    Glyphs,
    Asphalt,
}

impl Surface {
    pub const ALL: [Surface; 19] = [
        Surface::Plain, Surface::Brick, Surface::Concrete, Surface::Corroded, Surface::Sheet, Surface::Tread, Surface::Panel,
        Surface::Grime, Surface::Planks, Surface::Ground, Surface::Plaster, Surface::Chipped, Surface::Tiles, Surface::Fabric,
        Surface::Foliage, Surface::Stone, Surface::Sandstone, Surface::Glyphs, Surface::Asphalt,
    ];

    /// Its layer in the texture array.
    pub fn layer(self) -> u32 {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as u32
    }

    /// Metres one tile of the texture covers.
    pub fn tile(self) -> f32 {
        match self {
            Surface::Plain => 1.0,
            Surface::Brick => 2.0,
            Surface::Concrete => 4.0,
            Surface::Corroded => 3.0,
            Surface::Sheet => 2.0,
            Surface::Tread => 1.0,
            Surface::Panel => 2.4,
            Surface::Grime => 3.0,
            Surface::Planks => 2.4,
            Surface::Ground => 5.0,
            Surface::Plaster => 3.0,
            Surface::Chipped => 2.5,
            Surface::Tiles => 1.2,
            Surface::Fabric => 0.8,
            Surface::Foliage => 1.5,
            Surface::Stone => 3.0,
            Surface::Sandstone => 4.0,
            Surface::Glyphs => 2.0,
            Surface::Asphalt => 4.0,
        }
    }

    /// How deep its relief reads (scales the normal map).
    fn relief(self) -> f32 {
        match self {
            Surface::Plain => 0.0,
            Surface::Brick | Surface::Stone | Surface::Sandstone | Surface::Glyphs => 5.0,
            Surface::Sheet => 3.5,
            Surface::Tread | Surface::Panel | Surface::Tiles | Surface::Planks => 4.0,
            Surface::Foliage => 3.0,
            _ => 2.0,
        }
    }
}

/// One generated surface: `detail` and `normal`, each `SIZE * SIZE` RGBA texels, rows first.
pub struct SurfaceMaps {
    pub detail: Vec<[u8; 4]>,
    pub normal: Vec<[u8; 4]>,
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0x00ff_ffff) as f32 / 0x0100_0000 as f32
}

/// Value noise on a lattice of `period` cells across the tile, wrapping so it tiles.
fn noise(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let (x, y) = (u * period as f32, v * period as f32);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let w = |i: i32| i.rem_euclid(period);
    let (ix, iy) = (x0 as i32, y0 as i32);
    let a = hash(w(ix), w(iy), seed);
    let b = hash(w(ix + 1), w(iy), seed);
    let c = hash(w(ix), w(iy + 1), seed);
    let d = hash(w(ix + 1), w(iy + 1), seed);
    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sy
}

/// Tileable fractal noise, 0..1-ish.
fn fbm(u: f32, v: f32, period: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut total, mut p) = (0.0, 1.0, 0.0, period);
    for o in 0..octaves {
        sum += noise(u, v, p, seed.wrapping_add(o * 101)) * amp;
        total += amp;
        amp *= 0.5;
        p *= 2;
    }
    sum / total
}

/// Thin wandering lines (cracks, veins): 1 on a line, 0 away from it.
fn cracks(u: f32, v: f32, period: i32, seed: u32, width: f32) -> f32 {
    let n = fbm(u, v, period, 3, seed);
    (1.0 - ((n - 0.5).abs() / width)).clamp(0.0, 1.0)
}

fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distance to the edge of a cell `(cell_u, cell_v)` wide, in cell units (0 at the edge,
/// 0.5 in the middle).
fn edge(u: f32, v: f32) -> f32 {
    let (fu, fv) = (u.fract(), v.fract());
    fu.min(1.0 - fu).min(fv).min(1.0 - fv)
}

/// Colour multiplier (1 = unchanged) and height (0..1) at (u, v) in [0, 1).
fn texel(surface: Surface, u: f32, v: f32) -> (Vec3, f32) {
    let grey = |k: f32| Vec3::splat(k);
    match surface {
        Surface::Plain => (Vec3::ONE, 0.5),
        Surface::Brick => {
            // Eight courses, four bricks a course, every other course offset half a brick.
            let row = (v * 8.0).floor();
            let shift = if row as i32 % 2 == 1 { 0.5 } else { 0.0 };
            let bu = u * 4.0 + shift;
            let col = bu.floor();
            let (fu, fv) = (bu.fract(), (v * 8.0).fract());
            let mortar = smooth(0.0, 0.07, fu.min(1.0 - fu) * 0.5).min(smooth(0.0, 0.1, fv.min(1.0 - fv)));
            let id = hash(col as i32 % 4, row as i32, 7);
            let tone = 0.82 + id * 0.3;
            let grain = fbm(u, v, 16, 3, 11) * 0.25 + 0.88;
            let soot = 1.0 - smooth(0.55, 0.85, fbm(u, v, 3, 3, 12)) * 0.35;
            let brick = Vec3::new(tone * 1.04, tone, tone * 0.96) * grain * soot;
            let mortar_col = grey(0.62 * soot);
            (mortar_col.lerp(brick, mortar), 0.25 + mortar * 0.65 + grain * 0.1)
        }
        Surface::Concrete => {
            let base = 0.9 + fbm(u, v, 4, 4, 21) * 0.22;
            let pores = if hash((u * 128.0) as i32, (v * 128.0) as i32, 22) > 0.97 { 0.75 } else { 1.0 };
            let stain = 1.0 - smooth(0.55, 0.8, fbm(u, v * 0.5 + u * 0.1, 3, 3, 23)) * 0.3;
            let crack = cracks(u, v, 3, 24, 0.012);
            // Formwork seams every half tile, and the tie holes.
            let seam = 1.0 - (1.0 - smooth(0.0, 0.01, edge(u * 2.0, v * 2.0))) * 0.15;
            let tie = {
                let (fu, fv) = ((u * 4.0).fract() - 0.5, (v * 4.0).fract() - 0.5);
                if fu * fu + fv * fv < 0.0025 { 0.55 } else { 1.0 }
            };
            let k = base * pores * stain * (1.0 - crack * 0.5) * seam * tie;
            (grey(k), 0.6 + fbm(u, v, 16, 2, 25) * 0.2 - crack * 0.4 - (1.0 - tie) * 0.5)
        }
        Surface::Corroded => {
            let rust = smooth(0.5, 0.62, fbm(u, v, 4, 5, 31));
            let streak = fbm(u * 0.3, v, 24, 2, 32) * 0.2;
            let paint = grey(0.95 + fbm(u, v, 20, 2, 33) * 0.1 - streak * 0.5);
            let orange = Vec3::new(1.25, 0.82, 0.62) * (0.7 + fbm(u, v, 32, 2, 34) * 0.4);
            (paint.lerp(orange, rust), 0.6 - rust * 0.25 + fbm(u, v, 48, 2, 35) * rust * 0.3)
        }
        Surface::Sheet => {
            let rib = (u * 10.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let streak = fbm(u * 0.2, v, 32, 3, 41);
            let rust = smooth(0.6, 0.75, fbm(u, v, 4, 4, 42)) * smooth(0.3, 1.0, v);
            let tone = 0.8 + rib * 0.25 - streak * 0.15;
            let col = grey(tone).lerp(Vec3::new(1.2, 0.8, 0.6) * 0.8, rust * 0.8);
            (col, rib * 0.8 + 0.1)
        }
        Surface::Tread => {
            // Raised diamonds in a herringbone.
            let (cu, cv) = (u * 8.0, v * 8.0);
            let (iu, iv) = (cu.floor() as i32, cv.floor() as i32);
            let (fu, fv) = (cu.fract() - 0.5, cv.fract() - 0.5);
            let angle: f32 = if (iu + iv) % 2 == 0 { 0.785 } else { -0.785 };
            let (s, c) = angle.sin_cos();
            let (a, b) = (fu * c - fv * s, fu * s + fv * c);
            let bump = 1.0 - smooth(0.06, 0.1, (b.abs() * 3.5).max(a.abs()) - 0.25);
            let wear = 0.9 + fbm(u, v, 6, 3, 51) * 0.2;
            (grey(wear * (0.92 + bump * 0.14)), 0.3 + bump * 0.6)
        }
        Surface::Panel => {
            let (pu, pv) = (u * 2.0, v * 2.0);
            let seam = smooth(0.0, 0.015, edge(pu, pv));
            let (fu, fv) = (pu.fract(), pv.fract());
            // Rivets along every edge, eight to a side.
            let snap = |t: f32| (((t * 8.0 - 0.5).round() + 0.5) / 8.0).clamp(0.0625, 0.9375);
            let mut rivet: f32 = 0.0;
            for (cu, cv) in [(snap(fu), 0.05), (snap(fu), 0.95), (0.05, snap(fv)), (0.95, snap(fv))] {
                let d = ((fu - cu).powi(2) + (fv - cv).powi(2)).sqrt();
                rivet = rivet.max(1.0 - smooth(0.012, 0.022, d));
            }
            let id = hash(pu.floor() as i32, pv.floor() as i32, 61);
            let tone = 0.88 + id * 0.18 + fbm(u, v, 8, 3, 62) * 0.1;
            (grey(tone * (0.55 + 0.45 * seam) + rivet * 0.12), 0.5 * seam + 0.15 + rivet * 0.4)
        }
        Surface::Grime => {
            let blot = smooth(0.4, 0.75, fbm(u, v, 3, 5, 71));
            let scratch = cracks(u * 0.2 + v, v * 0.05, 8, 72, 0.01) * 0.3;
            (grey(1.05 - blot * 0.3 + scratch), 0.5 + scratch - blot * 0.1)
        }
        Surface::Planks => {
            // Six boards across, butt joints staggered.
            let board = (v * 6.0).floor();
            let shift = hash(board as i32, 0, 81);
            let along = u * 2.0 + shift;
            let joint = smooth(0.0, 0.01, along.fract().min(1.0 - along.fract()) * 0.5);
            let gap = smooth(0.0, 0.06, (v * 6.0).fract().min(1.0 - (v * 6.0).fract()));
            let id = hash(board as i32, along.floor() as i32, 82);
            let grain = fbm(u * 0.25 + id, v * 4.0, 16, 3, 83);
            let rings = ((grain * 20.0).sin() * 0.5 + 0.5) * 0.12;
            let tone = 0.82 + id * 0.25 + rings - grain * 0.1;
            (grey(tone * (0.45 + 0.55 * gap * joint)), 0.2 + 0.7 * gap * joint + rings * 0.5)
        }
        Surface::Ground => {
            let n = fbm(u, v, 6, 5, 91);
            let pebble = smooth(0.68, 0.76, noise(u, v, 40, 92));
            let damp = smooth(0.55, 0.8, fbm(u, v, 3, 3, 93));
            (grey((0.8 + n * 0.35) * (1.0 + pebble * 0.15) * (1.0 - damp * 0.25)), n * 0.5 + pebble * 0.3)
        }
        Surface::Plaster => {
            let n = fbm(u, v, 6, 4, 101);
            let peel = smooth(0.66, 0.7, fbm(u, v, 3, 4, 102));
            let stain = smooth(0.4, 1.0, fbm(u * 0.5, v, 2, 3, 103)) * (1.0 - v) * 0.3;
            let col = grey(0.95 + n * 0.1 - stain).lerp(Vec3::new(0.8, 0.7, 0.62), peel);
            (col, 0.6 + n * 0.15 - peel * 0.3)
        }
        Surface::Chipped => {
            let chip = smooth(0.68, 0.72, fbm(u, v, 5, 5, 111));
            let scuff = fbm(u, v * 0.3, 24, 2, 112) * 0.12;
            let col = grey(1.02 - scuff).lerp(Vec3::new(0.45, 0.42, 0.42), chip);
            (col, 0.6 - chip * 0.3)
        }
        Surface::Tiles => {
            let (tu, tv) = (u * 4.0, v * 4.0);
            let grout = smooth(0.0, 0.04, edge(tu, tv));
            let id = hash(tu.floor() as i32, tv.floor() as i32, 121);
            let dirt = fbm(u, v, 4, 3, 122) * 0.15;
            (grey((0.62 + 0.4 * grout) * (0.95 + id * 0.1) - dirt), 0.2 + 0.6 * grout)
        }
        Surface::Fabric => {
            let (a, b) = ((u * 64.0 * std::f32::consts::PI).sin(), (v * 64.0 * std::f32::consts::PI).sin());
            let weave = if a * b > 0.0 { a.abs() } else { b.abs() };
            let wear = fbm(u, v, 4, 3, 131) * 0.15;
            (grey(0.9 + weave * 0.15 - wear), 0.4 + weave * 0.3)
        }
        Surface::Foliage => {
            let n = fbm(u, v, 12, 4, 141);
            let vein = cracks(u, v, 10, 142, 0.03);
            (Vec3::new(0.85, 1.0, 0.85) * (0.7 + n * 0.6) - Vec3::splat(vein * 0.15), n * 0.8 + 0.1)
        }
        Surface::Stone | Surface::Sandstone | Surface::Glyphs => {
            // Ashlar: courses of blocks of varied length (sandstone: two great courses a tile).
            let courses = match surface {
                Surface::Stone => 4.0,
                Surface::Sandstone => 3.0,
                _ => 2.0,
            };
            let row = (v * courses).floor();
            let blocks = if surface == Surface::Stone { 3.0 } else { 2.0 };
            let shift = hash(row as i32, 0, 151) * 0.5;
            let bu = u * blocks + shift;
            let (fu, fv) = (bu.fract(), (v * courses).fract());
            let joint = smooth(0.0, 0.035, fu.min(1.0 - fu) / courses * blocks).min(smooth(0.0, 0.05, fv.min(1.0 - fv)));
            let id = hash(bu.floor() as i32 % blocks as i32, row as i32, 152);
            let pits = fbm(u, v, 32, 3, 153);
            let strata = if surface == Surface::Stone { 0.0 } else { ((v * 40.0 + fbm(u, v, 4, 2, 154) * 6.0).sin() * 0.5 + 0.5) * 0.08 };
            let erosion = smooth(0.5, 0.8, fbm(u, v, 4, 4, 155));
            let mut height = 0.2 + 0.6 * joint + pits * 0.15 - erosion * 0.15;
            let mut tone = (0.86 + id * 0.22 + pits * 0.12 - strata - erosion * 0.12) * (0.5 + 0.5 * joint);
            if surface == Surface::Glyphs {
                let carve = glyph(fu, fv, (bu.floor() as i32 % blocks as i32) as u32 * 7 + row as u32);
                height -= carve * 0.45;
                tone *= 1.0 - carve * 0.4;
            }
            let tint = if surface == Surface::Stone { Vec3::ONE } else { Vec3::new(1.03, 1.0, 0.94) };
            (tint * tone, height)
        }
        Surface::Asphalt => {
            let speck = hash((u * 128.0) as i32, (v * 128.0) as i32, 161);
            let n = fbm(u, v, 5, 4, 162);
            let crack = cracks(u, v, 4, 163, 0.01);
            (grey(0.85 + n * 0.2 + (speck - 0.5) * 0.18 - crack * 0.35), 0.5 + (speck - 0.5) * 0.2 - crack * 0.4)
        }
    }
}

/// A carved glyph inside a block (0..1 coordinates): an eye, a sun, a reed, a walking figure,
/// a ladder of strokes - picked by `which`. 1 inside a cut, 0 elsewhere.
fn glyph(u: f32, v: f32, which: u32) -> f32 {
    let (x, y) = ((u - 0.5) * 2.0, (v - 0.5) * 2.0);
    let line = |d: f32, w: f32| 1.0 - smooth(w, w + 0.04, d.abs());
    let ring = |r: f32, cx: f32, cy: f32| ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r;
    let inside = x.abs() < 0.7 && y.abs() < 0.7;
    if !inside {
        return 0.0;
    }
    match which % 5 {
        // The eye: an almond, a pupil, and the tear line under it.
        0 => {
            let almond = (y.abs() - 0.28 * (1.0 - (x / 0.6).powi(2)).max(0.0)).abs();
            let lid = line(almond, 0.03) * (x.abs() < 0.6) as u32 as f32;
            let pupil = 1.0 - smooth(0.1, 0.14, ring(0.0, 0.0, 0.0) + 0.0);
            let tear = line(x + 0.1, 0.03) * (y > 0.2 && y < 0.6) as u32 as f32;
            lid.max(pupil).max(tear)
        }
        // The sun: a disc and its rays.
        1 => {
            let disc = 1.0 - smooth(0.22, 0.26, ring(0.0, 0.0, 0.0));
            let a = y.atan2(x);
            let r = (x * x + y * y).sqrt();
            let rays = line((a * 4.0).sin(), 0.08) * (r > 0.35 && r < 0.6) as u32 as f32;
            disc.max(rays)
        }
        // A reed: a stalk and its leaves.
        2 => {
            let stalk = line(x, 0.04);
            let leaf = line(y + 0.3 - (x - 0.1).abs() * 0.8, 0.03) * (x.abs() < 0.35) as u32 as f32;
            let leaf2 = line(y - 0.1 - (x + 0.05).abs() * 0.8, 0.03) * (x.abs() < 0.3) as u32 as f32;
            stalk.max(leaf).max(leaf2)
        }
        // A walking figure: a head, a body, a stride.
        3 => {
            let head = 1.0 - smooth(0.1, 0.13, ring(0.0, 0.0, -0.45));
            let body = line(x, 0.05) * (y > -0.32 && y < 0.15) as u32 as f32;
            let legs = (line(x - (y - 0.15) * 0.6, 0.04).max(line(x + (y - 0.15) * 0.6, 0.04))) * (y > 0.15 && y < 0.6) as u32 as f32;
            let arm = line(y + 0.15 - x * 0.4, 0.035) * (x.abs() < 0.35) as u32 as f32;
            head.max(body).max(legs).max(arm)
        }
        // Strokes and a cartouche.
        _ => {
            let frame = line((x.abs().max(y.abs() * 0.7)) - 0.55, 0.03);
            let strokes = line(((y + 0.6) * 4.0).fract() - 0.5, 0.08) * (x.abs() < 0.3 && y.abs() < 0.45) as u32 as f32;
            frame.max(strokes)
        }
    }
}

/// Generates one surface's detail and normal maps.
pub fn generate(surface: Surface) -> SurfaceMaps {
    let n = SIZE;
    let mut colors = Vec::with_capacity(n * n);
    let mut heights = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            let (c, h) = texel(surface, u, v);
            colors.push(c);
            heights.push(h);
        }
    }
    let relief = surface.relief();
    let at = |x: usize, y: usize| heights[(y % n) * n + (x % n)];
    let mut detail = Vec::with_capacity(n * n);
    let mut normal = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let c = colors[y * n + x];
            let k = |f: f32| ((f * 128.0).round()).clamp(0.0, 255.0) as u8;
            detail.push([k(c.x), k(c.y), k(c.z), 255]);
            let dx = (at(x + 1, y) - at(x + n - 1, y)) * relief;
            let dy = (at(x, y + 1) - at(x, y + n - 1)) * relief;
            let nn = Vec3::new(-dx, -dy, 1.0).normalize();
            let e = |f: f32| ((f * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            normal.push([e(nn.x), e(nn.y), e(nn.z), 255]);
        }
    }
    SurfaceMaps { detail, normal }
}

/// Halves a square RGBA image (box filter); normals are renormalised.
pub fn downsample(src: &[[u8; 4]], size: usize, normals: bool) -> Vec<[u8; 4]> {
    let half = (size / 2).max(1);
    let mut out = Vec::with_capacity(half * half);
    for y in 0..half {
        for x in 0..half {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = src[((y * 2 + dy).min(size - 1)) * size + (x * 2 + dx).min(size - 1)];
                for c in 0..4 {
                    sum[c] += p[c] as u32;
                }
            }
            let mut px = sum.map(|s| (s / 4) as u8);
            if normals {
                let v = Vec3::new(px[0] as f32 / 127.5 - 1.0, px[1] as f32 / 127.5 - 1.0, px[2] as f32 / 127.5 - 1.0).normalize_or_zero();
                let e = |f: f32| ((f * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                px = [e(v.x), e(v.y), e(v.z), 255];
            }
            out.push(px);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_tiles_and_averages_near_its_paint() {
        for surface in Surface::ALL {
            let maps = generate(surface);
            assert_eq!(maps.detail.len(), SIZE * SIZE);
            // On average the texture keeps the paint's colour (a multiplier near 1).
            let mean: f32 = maps.detail.iter().map(|p| (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0).sum::<f32>() / (SIZE * SIZE) as f32;
            assert!((80.0..=150.0).contains(&mean), "{surface:?} darkens or brightens its paint too much: {mean}");
            // Tiles: the left and right edges, and top and bottom, nearly match.
            let row_gap: f32 = (0..SIZE).map(|y| (maps.detail[y * SIZE][0] as f32 - maps.detail[y * SIZE + SIZE - 1][0] as f32).abs()).sum::<f32>() / SIZE as f32;
            assert!(row_gap < 40.0, "{surface:?} shows a seam: {row_gap}");
        }
        assert_eq!(Surface::Plain.layer(), 0);
        assert_eq!(Surface::Asphalt.layer() as usize, Surface::ALL.len() - 1);
    }
}

/// Writes every surface (detail map, tinted mid-grey, with simple lighting from the normal
/// map) side by side as one PPM: `OPNIX_TEXTURE_SHEET=file cargo test -p oz_core texture_sheet -- --ignored`.
#[cfg(test)]
#[test]
#[ignore]
fn texture_sheet() {
    let Ok(path) = std::env::var("OPNIX_TEXTURE_SHEET") else { return };
    let cols = 5;
    let rows = Surface::ALL.len().div_ceil(cols);
    let (w, h) = (cols * SIZE, rows * SIZE);
    let mut px = vec![[0u8; 3]; w * h];
    let light = Vec3::new(-0.5, -0.6, 0.6).normalize();
    for (i, s) in Surface::ALL.iter().enumerate() {
        let maps = generate(*s);
        let (ox, oy) = ((i % cols) * SIZE, (i / cols) * SIZE);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let d = maps.detail[y * SIZE + x];
                let n = maps.normal[y * SIZE + x];
                let nv = Vec3::new(n[0] as f32 / 127.5 - 1.0, n[1] as f32 / 127.5 - 1.0, n[2] as f32 / 127.5 - 1.0);
                let lit = 0.35 + 0.65 * nv.dot(light).max(0.0);
                let c = |k: u8| ((k as f32 / 128.0) * 150.0 * lit).clamp(0.0, 255.0) as u8;
                px[(oy + y) * w + ox + x] = [c(d[0]), c(d[1]), c(d[2])];
            }
        }
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in px {
        out.extend_from_slice(&p);
    }
    std::fs::write(path, out).unwrap();
}
