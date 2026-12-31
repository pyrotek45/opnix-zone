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
//!   lines, rivets and plank gaps catch the light;
//! * **gloss** (the detail map's alpha): how polished each texel is, so glazed tiles, bare
//!   metal, varnished boards, wet mud and puddles in the asphalt catch the lamps while
//!   grout, rust and dry dirt stay matt.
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
    /// Wind-rippled sand.
    Sand,
    /// Speckled vinyl flooring, scuffed and polished.
    Lino,
    /// Planed, varnished joinery: a fine grain, no gaps.
    Grain,
    /// Glazed enamel and porcelain.
    Enamel,
    /// Papered or painted walls: a faint stripe.
    Paper,
    /// Fine soil, trodden and stony in patches: quiet enough to be seen from high above.
    Soil,
    /// Snow packed by the wind, with a crust.
    Snowpack,
    /// Lake ice: smooth, cracked, bubbles under it.
    Ice,
    /// Cooled lava: a black crust broken into plates.
    Basalt,
    /// Straw or palm leaves laid in rows.
    Thatch,
    /// Round logs, one on the other.
    Logs,
    /// Rounded paving stones, no two alike.
    Cobble,
    /// Polished stone with veins.
    Marble,
    /// Short grass and moss.
    Turf,
    /// Mud plaster with straw in it, smoothed by hand.
    Adobe,
    /// Desert rock in bands, worn by the wind.
    RedRock,
    /// Canes side by side, with their joints.
    Bamboo,
    /// Bare rock of a hillside: slabs and splits, no two alike.
    Crag,
    /// Fine sand the sea has washed flat, with shells and wrack in it.
    Strand,
    /// Fallen leaves, needles and twigs over dark earth.
    Litter,
    /// Loose stones of every size.
    Scree,
}

impl Surface {
    pub const ALL: [Surface; 40] = [
        Surface::Plain, Surface::Brick, Surface::Concrete, Surface::Corroded, Surface::Sheet, Surface::Tread, Surface::Panel,
        Surface::Grime, Surface::Planks, Surface::Ground, Surface::Plaster, Surface::Chipped, Surface::Tiles, Surface::Fabric,
        Surface::Foliage, Surface::Stone, Surface::Sandstone, Surface::Glyphs, Surface::Asphalt, Surface::Sand, Surface::Lino,
        Surface::Grain, Surface::Enamel, Surface::Soil, Surface::Paper, Surface::Snowpack, Surface::Ice, Surface::Basalt, Surface::Thatch, Surface::Logs,
        Surface::Cobble, Surface::Marble, Surface::Turf, Surface::Adobe, Surface::RedRock, Surface::Bamboo,
        Surface::Crag, Surface::Strand, Surface::Litter, Surface::Scree,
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
            Surface::Fabric => 0.5,
            Surface::Foliage => 1.5,
            Surface::Stone => 3.0,
            Surface::Sandstone => 4.0,
            Surface::Glyphs => 2.0,
            Surface::Asphalt => 4.0,
            Surface::Sand => 6.0,
            Surface::Lino => 2.0,
            Surface::Grain => 1.6,
            Surface::Enamel => 2.0,
            Surface::Paper => 1.6,
            Surface::Soil => 11.0,
            Surface::Snowpack | Surface::Ice => 7.0,
            Surface::Basalt | Surface::RedRock => 6.0,
            Surface::Thatch => 1.8,
            Surface::Logs => 1.6,
            Surface::Cobble => 2.4,
            Surface::Marble => 4.0,
            Surface::Turf => 4.0,
            Surface::Adobe => 3.0,
            Surface::Bamboo => 1.4,
            Surface::Crag => 6.0,
            Surface::Strand | Surface::Scree => 5.0,
            Surface::Litter => 3.2,
        }
    }

    /// It has no courses, boards or seams: pieces of it may lie anywhere, so that no two places have
    /// the same stain. What is laid in rows has to stay in them.
    pub fn loose(self) -> bool {
        matches!(self, Surface::Corroded | Surface::Grime | Surface::Ground | Surface::Plaster | Surface::Chipped | Surface::Asphalt | Surface::Snowpack | Surface::Ice)
    }

    /// How deep its relief reads (scales the normal map).
    fn relief(self) -> f32 {
        match self {
            Surface::Plain => 0.0,
            Surface::Brick | Surface::Stone | Surface::Sandstone | Surface::Glyphs => 5.0,
            Surface::Sheet => 3.5,
            Surface::Tread | Surface::Panel | Surface::Tiles | Surface::Planks => 4.0,
            Surface::Sand => 0.8,
            Surface::Basalt | Surface::Logs | Surface::Cobble | Surface::RedRock | Surface::Bamboo | Surface::Thatch => 5.0,
            Surface::Crag | Surface::Scree => 3.6,
            Surface::Strand => 1.0,
            Surface::Litter => 1.8,
            Surface::Snowpack => 1.4,
            Surface::Marble | Surface::Ice => 0.6,
            Surface::Soil => 1.6,
            Surface::Foliage => 3.0,
            Surface::Enamel | Surface::Paper => 0.5,
            Surface::Grime | Surface::Asphalt => 1.2,
            Surface::Grain => 1.0,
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
    crate::noise::smooth((x - edge0) / (edge1 - edge0))
}

/// Distance to the edge of a cell `(cell_u, cell_v)` wide, in cell units (0 at the edge,
/// 0.5 in the middle).
fn edge(u: f32, v: f32) -> f32 {
    let (fu, fv) = (u.fract(), v.fract());
    fu.min(1.0 - fu).min(fv).min(1.0 - fv)
}

/// Irregular cells, `period` across the tile (wrapping): distance to the nearest edge between
/// two (0 on it), and a number for the cell itself.
fn cells(u: f32, v: f32, period: i32, seed: u32) -> (f32, f32) {
    let (x, y) = (u * period as f32, v * period as f32);
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (mut first, mut second, mut id) = (f32::MAX, f32::MAX, 0.0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (ix + dx, iy + dy);
            let (wx, wy) = (cx.rem_euclid(period), cy.rem_euclid(period));
            let at = (cx as f32 + 0.15 + 0.7 * hash(wx, wy, seed), cy as f32 + 0.15 + 0.7 * hash(wx, wy, seed + 1));
            let d = ((at.0 - x).powi(2) + (at.1 - y).powi(2)).sqrt();
            if d < first {
                (second, first, id) = (first, d, hash(wx, wy, seed + 2));
            } else if d < second {
                second = d;
            }
        }
    }
    (second - first, id)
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
            // Scratches are in the grime only, not in what is under it: seen, but not felt.
            let scratch = cracks(u, v, 5, 72, 0.006) * 0.10;
            (grey(1.05 - blot * 0.3 + scratch), 0.5 - blot * 0.1)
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
        Surface::Soil => {
            let broad = fbm(u, v, 5, 5, 201);
            let grit = noise(u, v, 90, 202);
            // Stones lie in some places and not in others.
            let stony = smooth(0.45, 0.7, fbm(u, v, 4, 3, 203));
            let stone = smooth(0.74, 0.86, noise(u, v, 46, 204)) * stony;
            let crack = cracks(u, v, 7, 205, 0.012) * (1.0 - stony) * 0.6;
            (grey((0.84 + broad * 0.26 + (grit - 0.5) * 0.12) * (1.0 + stone * 0.28) * (1.0 - crack * 0.35)), broad * 0.35 + grit * 0.12 + stone * 0.45 - crack * 0.25)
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
            let (iu, iv) = (tu.floor() as i32, tv.floor() as i32);
            let id = hash(iu, iv, 121);
            let dirt = fbm(u, v, 4, 3, 122) * 0.15;
            // Grime gathers in the grout; a few tiles are cracked, a few stained.
            let grime = (1.0 - grout) * (0.25 + fbm(u, v, 16, 2, 123) * 0.35);
            let cracked = if id > 0.86 { cracks(tu.fract() * 0.5 + id, tv.fract() * 0.5, 2, 124 + iu as u32 * 3 + iv as u32, 0.03) * grout } else { 0.0 };
            let stain = if hash(iu, iv, 125) > 0.8 { smooth(0.4, 0.9, fbm(u, v, 6, 3, 126)) * 0.2 } else { 0.0 };
            let tone = (0.62 + 0.4 * grout) * (0.95 + id * 0.1) - dirt - grime - cracked * 0.35 - stain;
            (Vec3::new(1.0, 1.0 - stain * 0.3, 1.0 - stain * 0.6) * tone, 0.2 + 0.6 * grout - cracked * 0.3)
        }
        Surface::Fabric => {
            // A coarse basket weave you can see, worn shiny in patches, with the odd stain.
            let (a, b) = ((u * 32.0 * std::f32::consts::PI).sin(), (v * 32.0 * std::f32::consts::PI).sin());
            let over = ((u * 16.0).floor() as i32 + (v * 16.0).floor() as i32) % 2 == 0;
            let weave = if over { a.abs() * 0.7 + 0.3 } else { b.abs() * 0.7 + 0.3 };
            let wear = smooth(0.5, 0.85, fbm(u, v, 4, 3, 131)) * 0.18;
            let stain = smooth(0.7, 0.75, fbm(u, v, 3, 4, 132)) * 0.25;
            let fuzz = (hash((u * 128.0) as i32, (v * 128.0) as i32, 133) - 0.5) * 0.08;
            (grey(0.9 + weave * 0.13 - wear * 0.6 - stain * 0.35 + fuzz), 0.3 + weave * 0.5 - wear)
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
            // Only here and there: a road is not a net.
            let crack = cracks(u, v, 3, 163, 0.008) * smooth(0.5, 0.65, fbm(u, v, 2, 2, 164));
            let puddle = puddles(u, v);
            (grey((0.85 + n * 0.2 + (speck - 0.5) * 0.14 - crack * 0.35) * (1.0 - puddle * 0.3)), 0.5 + (speck - 0.5) * 0.2 * (1.0 - puddle) - crack * 0.06 - puddle * 0.1)
        }
        Surface::Sand => {
            // Ripples that wander, drifted grains, the odd shell or pebble.
            let warp = fbm(u, v, 3, 3, 171) * 2.5;
            let ripple = ((v * 14.0 + warp + u * 1.5) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let grain = hash((u * 128.0) as i32, (v * 128.0) as i32, 172);
            let drift = fbm(u, v, 5, 4, 173);
            let pebble = smooth(0.8, 0.84, noise(u, v, 24, 174));
            let tone = 0.9 + ripple * 0.1 + (grain - 0.5) * 0.12 + drift * 0.12 - pebble * 0.25;
            (Vec3::new(1.02, 1.0, 0.96) * tone, ripple * 0.55 + drift * 0.2 + pebble * 0.3)
        }
        Surface::Grain => {
            let warp = fbm(u, v, 3, 3, 201);
            let ring = ((v * 9.0 + warp * 5.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let fibre = fbm(u * 0.25, v, 48, 2, 202);
            (grey(0.9 + ring * 0.09 + fibre * 0.12), 0.45 + ring * 0.1 + fibre * 0.1)
        }
        Surface::Snowpack => {
            // Drifts, a crust with shallow scoops in it, and here and there a glint.
            let drift = fbm(u, v, 3, 4, 301);
            let scoop = fbm(u * 0.6 + drift * 0.2, v, 10, 3, 302);
            let glint = if hash((u * 128.0) as i32, (v * 128.0) as i32, 303) > 0.985 { 0.1 } else { 0.0 };
            let blue = smooth(0.35, 0.65, drift);
            (Vec3::new(0.9, 0.95, 1.02).lerp(Vec3::splat(1.03), blue) * (0.94 + scoop * 0.1) + glint, 0.3 + drift * 0.4 + scoop * 0.25)
        }
        Surface::Ice => {
            let crack = cracks(u, v, 3, 311, 0.012).max(cracks(u, v, 6, 312, 0.008) * 0.6);
            let bubbles = smooth(0.7, 0.8, noise(u, v, 36, 313)) * smooth(0.5, 0.7, fbm(u, v, 3, 2, 314));
            let cloud = fbm(u, v, 3, 4, 315);
            (Vec3::new(0.82, 0.93, 1.0) * (0.85 + cloud * 0.25) + Vec3::splat(crack * 0.35 + bubbles * 0.18), 0.55 - crack * 0.35)
        }
        Surface::Basalt => {
            // Plates of crust with deep seams, their faces pocked by old bubbles.
            let (seam, id) = cells(u, v, 5, 321);
            let plate = smooth(0.02, 0.16, seam);
            let pock = smooth(0.66, 0.76, noise(u, v, 48, 324));
            let n = fbm(u, v, 12, 3, 325);
            (grey((0.72 + id * 0.35 + n * 0.25 - pock * 0.2) * (0.45 + 0.55 * plate)), 0.15 + 0.6 * plate + n * 0.2 - pock * 0.25)
        }
        Surface::Thatch => {
            // Rows of straw, the end of each lying over the next.
            let row = v * 5.0;
            let (at, k) = (row.fract(), row.floor() as i32);
            let ragged = noise(u, 0.5, 40, 331 + k as u32) * 0.2;
            let straw = noise(u, v * 0.06, 90, 334);
            let lip = smooth(0.0, 0.16, at + ragged - 0.1);
            let tone = hash((u * 60.0) as i32, k, 335) * 0.22;
            (Vec3::new(1.0, 0.97, 0.88) * (0.62 + straw * 0.4 + tone) * (0.55 + 0.45 * lip), 0.15 + lip * 0.35 + (1.0 - at) * 0.2 + straw * 0.3)
        }
        Surface::Logs => {
            let log = v * 5.0;
            let (at, k) = (log.fract() - 0.5, log.floor() as i32);
            let round = (1.0 - (at * 2.0).powi(2)).max(0.0).sqrt();
            let grain = fbm(u * 0.3 + hash(k, 3, 341), v * 2.0, 24, 3, 342);
            let knot = {
                let c = hash(k, 7, 343);
                let d = (((u - c) * 7.0).powi(2) + (at * 2.4).powi(2)).sqrt();
                1.0 - smooth(0.1, 0.32, d)
            };
            (Vec3::new(1.0, 0.97, 0.93) * (0.8 + hash(k, 9, 344) * 0.2 + grain * 0.2 - knot * 0.35) * (0.42 + 0.58 * smooth(0.0, 0.55, round)), round * 0.8 + grain * 0.12)
        }
        Surface::Cobble => {
            let (seam, id) = cells(u, v, 9, 351);
            let stone = smooth(0.04, 0.3, seam);
            let n = fbm(u, v, 20, 3, 354);
            (Vec3::new(1.0, 0.99, 0.97).lerp(Vec3::new(0.93, 0.98, 1.05), id) * (0.76 + hash((id * 999.0) as i32, 1, 355) * 0.34 + n * 0.12) * (0.42 + 0.58 * stone), stone * 0.75 + n * 0.12)
        }
        Surface::Marble => {
            let slab = smooth(0.0, 0.008, edge(u * 2.0, v * 2.0));
            let vein = cracks(u + 0.3 * v, v, 2, 361, 0.03).max(cracks(u, v, 5, 362, 0.014) * 0.6);
            let cloud = fbm(u, v, 3, 4, 363);
            (Vec3::new(0.97, 0.98, 1.0) * (0.9 + cloud * 0.14 - vein * 0.32) * (0.72 + 0.28 * slab), 0.5 * slab + 0.1)
        }
        Surface::Turf => {
            // Blades every way, clumps, and moss in the hollows.
            let blade = noise(u + v * 0.35, v, 100, 371).max(noise(u - v * 0.3, v * 0.6, 84, 372) * 0.95);
            let clump = fbm(u, v, 7, 4, 373);
            let dry = smooth(0.58, 0.78, fbm(u, v, 4, 3, 374));
            (Vec3::new(0.94, 1.03, 0.88).lerp(Vec3::new(1.14, 1.04, 0.8), dry) * (0.62 + blade * 0.34 + clump * 0.3), blade * 0.45 + clump * 0.45)
        }
        Surface::Adobe => {
            let hand = fbm(u * 0.5, v, 5, 4, 381);
            let straw = cracks(u * 0.4, v, 14, 382, 0.012);
            let crack = cracks(u, v, 3, 383, 0.008);
            let worn = smooth(0.66, 0.72, fbm(u, v, 3, 4, 384));
            (Vec3::new(1.02, 0.99, 0.94) * (0.88 + hand * 0.22 + straw * 0.12 - crack * 0.35) * (1.0 - worn * 0.16), 0.5 + hand * 0.3 - crack * 0.4 - worn * 0.2)
        }
        Surface::RedRock => {
            let warp = fbm(u, v, 3, 3, 391) * 0.16;
            let k = ((v + warp).rem_euclid(1.0)) * 9.0;
            let (band, lip) = (hash(k.floor() as i32 % 9, 0, 392), smooth(0.0, 0.14, k.fract()));
            let n = fbm(u, v, 12, 4, 393);
            let split = cracks(u * 1.0, v * 0.5, 6, 394, 0.012);
            (Vec3::new(1.05, 0.9, 0.82).lerp(Vec3::new(1.12, 1.08, 1.0), band) * (0.74 + n * 0.3 - split * 0.3) * (0.7 + 0.3 * lip), 0.2 + band * 0.4 + lip * 0.2 + n * 0.2 - split * 0.3)
        }
        Surface::Crag => {
            // Leaning slabs, each at its own height, split across; lichen on what is exposed.
            let bend = fbm(u, v, 3, 3, 401) * 0.35;
            let (gap, id) = cells(u + bend * 0.4, v * 0.6 + bend, 5, 402);
            let (chip, small) = cells(u, v + bend, 14, 405);
            let grain = fbm(u, v, 20, 3, 408);
            let split = 1.0 - smooth(0.0, 0.07, gap);
            let nick = 1.0 - smooth(0.0, 0.05, chip);
            let lichen = smooth(0.58, 0.72, fbm(u, v, 5, 4, 409)) * (1.0 - split);
            let tone = 0.8 + id * 0.2 + small * 0.1 + grain * 0.18 - split * 0.42 - nick * 0.14;
            (Vec3::splat(tone).lerp(Vec3::new(1.0, 1.06, 0.84) * (tone + 0.12), lichen * 0.6), 0.2 + id * 0.42 + small * 0.14 + grain * 0.14 - split * 0.3 - nick * 0.1)
        }
        Surface::Strand => {
            let grain = hash((u * 128.0) as i32, (v * 128.0) as i32, 411);
            let tide = fbm(u, v * 2.0, 3, 4, 412);
            let line = cracks(u * 0.5, v, 3, 413, 0.018);
            let shell = smooth(0.86, 0.9, noise(u, v, 36, 414));
            (Vec3::new(1.02, 1.0, 0.97) * (0.93 + tide * 0.12 + (grain - 0.5) * 0.1 - line * 0.14 + shell * 0.2), 0.4 + tide * 0.35 + shell * 0.4)
        }
        Surface::Litter => {
            // Leaf over leaf, each with its own colour, dark where the earth shows between.
            let (mut col, mut high) = (Vec3::new(0.62, 0.58, 0.54) * (0.8 + 0.4 * fbm(u, v, 12, 3, 421)), 0.12);
            for layer in 0..3u32 {
                let (gap, id) = cells(u + 0.31 * layer as f32, v + 0.17 * layer as f32, 15 + 5 * layer as i32, 422 + layer * 7);
                if hash((id * 9973.0) as i32, layer as i32, 440) > 0.45 && gap > 0.1 {
                    let turn = id * std::f32::consts::TAU;
                    let rib = (((u * turn.cos() + v * turn.sin()) * 90.0).sin() * 0.5 + 0.5) * 0.08;
                    col = Vec3::new(0.92, 0.96, 0.78).lerp(Vec3::new(1.36, 1.04, 0.72), id) * (0.84 + 0.26 * smooth(0.1, 0.5, gap) - rib);
                    high = 0.3 + 0.2 * layer as f32 + 0.16 * smooth(0.1, 0.4, gap);
                }
            }
            let twig = cracks(u, v * 0.7, 6, 451, 0.012);
            (col.lerp(Vec3::new(0.7, 0.6, 0.5), twig * 0.8), high + twig * 0.25)
        }
        Surface::Scree => {
            let (gap, id) = cells(u, v, 9, 461);
            let (fine, small) = cells(u, v, 22, 464);
            let stone = smooth(0.02, 0.3, gap);
            let big = id > 0.35;
            let (body, tone) = if big { (stone, id) } else { (0.55 * smooth(0.02, 0.3, fine), small) };
            (Vec3::splat(0.62 + body * 0.38 + (tone - 0.5) * 0.24 + fbm(u, v, 24, 2, 467) * 0.12), body * 0.8)
        }
        Surface::Bamboo => {
            let cane = u * 10.0;
            let (at, k) = (cane.fract() - 0.5, cane.floor() as i32);
            let round = (1.0 - (at * 2.0).powi(2)).max(0.0).sqrt();
            let joint = ((v * 3.0 + hash(k, 1, 401)).fract() - 0.5).abs();
            let ring = 1.0 - smooth(0.0, 0.035, joint);
            (Vec3::new(1.0, 1.0, 0.92) * (0.82 + hash(k, 2, 402) * 0.24 + fbm(u, v * 0.3, 30, 2, 403) * 0.1 - ring * 0.32) * (0.4 + 0.6 * smooth(0.0, 0.5, round)), round * 0.75 + ring * 0.2)
        }
        Surface::Enamel => (grey(0.98 + fbm(u, v, 3, 3, 211) * 0.04), 0.5),
        Surface::Paper => {
            let stripe = smooth(0.42, 0.5, (u * 8.0).fract()) * (1.0 - smooth(0.92, 1.0, (u * 8.0).fract()));
            let fibre = hash((u * 128.0) as i32, (v * 128.0) as i32, 221) * 0.03;
            (grey(0.97 + stripe * 0.045 + fibre - fbm(u, v, 2, 3, 222) * 0.05), 0.5 + stripe * 0.05)
        }
        Surface::Lino => {
            // Large sheets with welded seams, speckle, scuffs and a worn lane.
            let seam = smooth(0.0, 0.006, edge(u, v * 0.5));
            let speck = hash((u * 128.0) as i32, (v * 128.0) as i32, 181);
            let fleck = if speck > 0.88 { 1.22 } else if speck < 0.1 { 0.74 } else { 1.0 };
            let scuff = cracks(u * 0.6 + v * 0.2, v, 6, 182, 0.008);
            let wear = smooth(0.45, 0.8, fbm(u, v, 3, 3, 183));
            (grey((0.94 + fbm(u, v, 12, 2, 184) * 0.1) * fleck * (1.0 - scuff * 0.25) * (1.0 - wear * 0.12) * (0.75 + 0.25 * seam)), 0.5 - (1.0 - seam) * 0.3)
        }
    }
}

/// Low wide hollows where rain collects (0 dry, 1 standing water), for asphalt and ground.
fn puddles(u: f32, v: f32) -> f32 {
    smooth(0.62, 0.7, fbm(u, v, 2, 4, 191))
}

/// How polished a texel is (0 matt .. 1 glassy).
fn gloss(surface: Surface, u: f32, v: f32, height: f32) -> f32 {
    match surface {
        Surface::Plain => 0.1,
        Surface::Ice => 0.85 * smooth(0.35, 0.5, height),
        Surface::Marble => 0.42 * smooth(0.3, 0.5, height),
        Surface::Snowpack => 0.18,
        Surface::Strand => 0.12 * smooth(0.5, 0.8, fbm(u, v, 3, 3, 415)),
        Surface::Crag | Surface::Litter | Surface::Scree => 0.02,
        Surface::Thatch | Surface::Logs | Surface::Turf | Surface::Adobe | Surface::RedRock => 0.0,
        Surface::Basalt | Surface::Bamboo => 0.22 * smooth(0.4, 0.7, height),
        Surface::Cobble => 0.25 * smooth(0.5, 0.8, height),
        // Glazed tiles shine, the grout (low) does not.
        Surface::Tiles => 0.75 * smooth(0.45, 0.6, height),
        // Bare metal shines where it is not rusted or grimed.
        Surface::Sheet => 0.55 * (1.0 - smooth(0.6, 0.75, fbm(u, v, 4, 4, 42))),
        Surface::Tread => 0.25 + 0.45 * smooth(0.5, 0.8, height),
        Surface::Panel => 0.4 * (0.6 + 0.4 * fbm(u, v, 8, 3, 62)),
        Surface::Grime => 0.22 * (1.0 - smooth(0.4, 0.75, fbm(u, v, 3, 5, 71))),
        Surface::Corroded => 0.35 * (1.0 - smooth(0.5, 0.62, fbm(u, v, 4, 5, 31))),
        Surface::Chipped => 0.35 * (1.0 - smooth(0.68, 0.72, fbm(u, v, 5, 5, 111))),
        // Varnished boards, dull in the gaps.
        Surface::Planks => 0.3 * smooth(0.3, 0.6, height),
        Surface::Lino => 0.5 * (1.0 - smooth(0.45, 0.8, fbm(u, v, 3, 3, 183)) * 0.6),
        // Wet mud in the damp hollows.
        Surface::Ground => 0.55 * smooth(0.6, 0.85, fbm(u, v, 3, 3, 93)),
        Surface::Asphalt => 0.12 + 0.38 * puddles(u, v),
        Surface::Foliage => 0.3,
        Surface::Grain => 0.32,
        Surface::Enamel => 0.75,
        Surface::Paper => 0.02,
        Surface::Concrete | Surface::Plaster | Surface::Fabric | Surface::Brick | Surface::Stone | Surface::Sandstone | Surface::Glyphs | Surface::Sand | Surface::Soil => 0.03,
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
            let (u, v) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            let shine = (gloss(surface, u, v, heights[y * n + x]).clamp(0.0, 1.0) * 255.0).round() as u8;
            detail.push([k(c.x), k(c.y), k(c.z), shine]);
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
        assert_eq!(Surface::Scree.layer() as usize, Surface::ALL.len() - 1);
        // Glazed tiles and puddles shine; plaster does not.
        let shine = |s: Surface| generate(s).detail.iter().map(|p| p[3] as f32).sum::<f32>() / (SIZE * SIZE) as f32;
        assert!(shine(Surface::Tiles) > 80.0 && shine(Surface::Plaster) < 20.0 && shine(Surface::Asphalt) > shine(Surface::Concrete));
        assert!(shine(Surface::Ice) > 120.0 && shine(Surface::Snowpack) < 60.0);
    }

    #[test]
    fn nothing_lies_on_a_road_or_on_snow_that_is_not_there() {
        // How far a normal leans over: ropes and ridges stood out of what should be flat.
        for surface in [Surface::Grime, Surface::Asphalt, Surface::Snowpack, Surface::Ice] {
            let leans = generate(surface).normal.iter().map(|n| (f32::from(n[2]) / 127.5 - 1.0).clamp(-1.0, 1.0).acos().to_degrees()).fold(0.0, f32::max);
            assert!(leans < 35.0, "{surface:?} has walls in it: {leans}");
        }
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
