//! Block models: every visual asset in the game is a list of painted primitives.
//!
//! A [`BlockModel`] is pure data. The client turns it into meshes; nothing is
//! ever loaded from disk. Parts can carry an [`Anim`] tag so the client can
//! animate them procedurally (walking legs, spinning rotors, recoiling barrels).

use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Cube,
    /// Faceted low-poly sphere; the signature "rock / crystal" primitive.
    Shard,
    Cylinder,
    Cone,
}

/// Shared palette. Keeping colours here gives every game the same look by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Paint {
    Dark, Metal, Gold, Wood, Teal, Coral, Purple, Shell, Bone, Steel, Rock, Leaf, LeafLight,
    Concrete, Rust, Sand, Iron, Copper,
    // Unlit / emissive paints.
    Glow, Spark, Red, Green, Blue, Violet, Aether, White,
    /// A dark, faintly glowing display surface (robot faces, terminals).
    Screen,
    // Interior and street finishes (lit), added after the rest so older indices hold.
    /// Honey-coloured floorboards.
    Planks,
    /// Pale blue-grey floor and wall tiles (kitchens, bathrooms).
    Tile,
    /// Deep wine carpet (bedrooms, offices).
    Carpet,
    /// Sea-green linoleum (shops, halls).
    Lino,
    /// Red-brown brick.
    Brick,
    /// Dark blue-grey stone and slate.
    Slate,
    /// Warm off-white trim, linen and paint.
    Cream,
    /// Dark navy fabric (sofas, upholstery, awnings).
    Navy,
    /// Mustard yellow (cushions, signs, playground paint).
    Mustard,
    /// Pale weathered sandstone (tombs and pyramids).
    Sandstone,
    /// Sandstone carved with glyphs.
    Glyph,
    // Furnishing finishes (lit), for the insides of buildings.
    /// Mid-brown joinery: tables, shelves, doors.
    Oak,
    /// Dark polished joinery.
    Walnut,
    /// Glazed white: baths, sinks, fridges.
    Porcelain,
    /// Oatmeal cloth: bedding, lampshades, curtains.
    Linen,
    /// Pale painted plaster: ceilings and walls.
    Ivory,
    /// Grey-green wallpaper.
    Sage,
    /// Dusty pink wallpaper.
    Blush,
    /// Pale blue wallpaper.
    Haze,
    /// Upholstery: deep blue-green, ochre and dusty rose cloth.
    Petrol,
    Ochre,
    Rose,
    // Weapon finishes (lit).
    /// Blued steel.
    Gunmetal,
    /// Matt black plastic.
    Polymer,
    /// Desert tan coating.
    Tan,
    /// Olive drab coating.
    Olive,
    // Vehicles (lit). The coats get their camouflage, dust and scratches in the shader.
    /// Green armour coat, in woodland camouflage.
    Armour,
    /// The same in sand and brown.
    ArmourSand,
    /// What is left of armour after a fire: soot, ash and rust.
    Burnt,
    /// Tyres, track pads, hoses.
    Rubber,
    /// Tarpaulins, packs and seat covers.
    Canvas,
    /// Dark glass: periscopes, sights, lamps that are off.
    Glass,
    // A dungeon's (lit).
    /// Snow by night: blue, and never quite white.
    Snow,
    /// The inside of something.
    Flesh,
    /// The backs of old books.
    Spines,
    /// Striped canvas, long faded.
    Awning,
    /// Trodden, and wet.
    Mud,
    /// Molten rock and embers (unlit).
    Ember,
    // What the great battlefields and the newer places are made of (lit).
    /// Snow by day.
    Frost,
    /// Lake ice.
    Ice,
    /// Black volcanic rock.
    Basalt,
    /// Straw roofs.
    Thatch,
    /// Log walls.
    Logs,
    /// Grey paving stones.
    Cobble,
    /// White marble.
    Marble,
    /// Moss and lawn.
    Moss,
    /// Mud walls, sun-dried.
    Adobe,
    /// Red desert rock.
    RedRock,
    /// Yellow canes.
    Bamboo,
    // Leaves of more trees than the green ones (lit).
    /// Dusty green, of a dry country.
    Scrub,
    /// Cherry blossom.
    Blossom,
    /// Maple in autumn.
    Maple,
    /// Birch in autumn.
    Amber,
}

impl Paint {
    pub const ALL: [Paint; 80] = [
        Paint::Dark, Paint::Metal, Paint::Gold, Paint::Wood, Paint::Teal, Paint::Coral, Paint::Purple,
        Paint::Shell, Paint::Bone, Paint::Steel, Paint::Rock, Paint::Leaf, Paint::LeafLight,
        Paint::Concrete, Paint::Rust, Paint::Sand, Paint::Iron, Paint::Copper,
        Paint::Glow, Paint::Spark, Paint::Red, Paint::Green, Paint::Blue, Paint::Violet, Paint::Aether, Paint::White,
        Paint::Screen, Paint::Planks, Paint::Tile, Paint::Carpet, Paint::Lino, Paint::Brick, Paint::Slate, Paint::Cream, Paint::Navy,
        Paint::Mustard, Paint::Sandstone, Paint::Glyph, Paint::Oak, Paint::Walnut, Paint::Porcelain, Paint::Linen, Paint::Ivory,
        Paint::Sage, Paint::Blush, Paint::Haze, Paint::Petrol, Paint::Ochre, Paint::Rose,
        Paint::Gunmetal, Paint::Polymer, Paint::Tan, Paint::Olive,
        Paint::Armour, Paint::ArmourSand, Paint::Burnt, Paint::Rubber, Paint::Canvas, Paint::Glass,
        Paint::Snow, Paint::Flesh, Paint::Spines, Paint::Awning, Paint::Mud, Paint::Ember,
        Paint::Frost, Paint::Ice, Paint::Basalt, Paint::Thatch, Paint::Logs, Paint::Cobble, Paint::Marble, Paint::Moss, Paint::Adobe, Paint::RedRock, Paint::Bamboo,
        Paint::Scrub, Paint::Blossom, Paint::Maple, Paint::Amber,
    ];

    /// sRGB colour as `0xRRGGBB`.
    pub fn hex(self) -> u32 {
        match self {
            Paint::Dark => 0x26354b, Paint::Metal => 0x78939b, Paint::Gold => 0xf4ae61,
            Paint::Wood => 0x78504b, Paint::Teal => 0x216d73, Paint::Coral => 0xda7766,
            Paint::Purple => 0x8354a1, Paint::Shell => 0x396b64, Paint::Bone => 0xd7c1a0,
            Paint::Steel => 0x3b4c60, Paint::Rock => 0x637477, Paint::Leaf => 0x26635b,
            Paint::LeafLight => 0x6eaa64, Paint::Concrete => 0xd3a97c, Paint::Rust => 0xba654d,
            Paint::Sand => 0xe3b06e, Paint::Iron => 0x8a8f9c, Paint::Copper => 0xd9824a,
            Paint::Glow => 0xffcb65, Paint::Spark => 0xffedbb, Paint::Red => 0xff535e,
            Paint::Green => 0x7fffa0, Paint::Blue => 0x63ddff, Paint::Violet => 0xc58bff,
            Paint::Aether => 0x9df7e4, Paint::White => 0xffffff, Paint::Screen => 0x0c2430,
            Paint::Planks => 0xb27a45, Paint::Tile => 0xb4cbd0, Paint::Carpet => 0x7a3149, Paint::Lino => 0x4f8a7c,
            Paint::Brick => 0x9a4636, Paint::Slate => 0x4a5562, Paint::Cream => 0xeee0c2, Paint::Navy => 0x2c3a63,
            Paint::Mustard => 0xd9a43a, Paint::Sandstone => 0xc9a46c, Paint::Glyph => 0xb8935e,
            Paint::Oak => 0xa8764a, Paint::Walnut => 0x5e4033, Paint::Porcelain => 0xe9eeec, Paint::Linen => 0xd8cfbb, Paint::Ivory => 0xe9dfc9,
            Paint::Sage => 0x9fb09a, Paint::Blush => 0xd3a998, Paint::Haze => 0x9db7c4,
            Paint::Petrol => 0x2f6a70, Paint::Ochre => 0xc79443, Paint::Rose => 0xb8655c,
            Paint::Gunmetal => 0x4a515c, Paint::Polymer => 0x2b2e35, Paint::Tan => 0xa88f68, Paint::Olive => 0x5f6847,
            Paint::Armour => 0x6f7a50, Paint::ArmourSand => 0xb59a6c, Paint::Burnt => 0x35302d, Paint::Rubber => 0x2a2a2d, Paint::Canvas => 0x8b7e5e, Paint::Glass => 0x24424d,
            Paint::Snow => 0x9fb2c6, Paint::Flesh => 0x7e3a38, Paint::Spines => 0x6a4634, Paint::Awning => 0x9a8468, Paint::Mud => 0x5c4e40, Paint::Ember => 0xff5a1c,
            Paint::Frost => 0xe4eefa, Paint::Ice => 0x9ccbe2, Paint::Basalt => 0x3b3a40, Paint::Thatch => 0xbf9a55, Paint::Logs => 0x86593a,
            Paint::Cobble => 0x8e8a82, Paint::Marble => 0xeae6de, Paint::Moss => 0x5f8040, Paint::Adobe => 0xd2a06a, Paint::RedRock => 0xb0583a, Paint::Bamboo => 0xc4ad62,
            Paint::Scrub => 0x8b9650, Paint::Blossom => 0xe8a3b4, Paint::Maple => 0xb4452e, Paint::Amber => 0xdca03c,
        }
    }

    pub fn rgb(self) -> [f32; 3] {
        let h = self.hex();
        [(h >> 16) as u8 as f32 / 255.0, (h >> 8) as u8 as f32 / 255.0, h as u8 as f32 / 255.0]
    }

    /// How far apart two paints look: distance between their sRGB colours (0..=441).
    pub fn contrast(self, other: Paint) -> f32 {
        let (a, b) = (self.rgb(), other.rgb());
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() * 255.0
    }

    /// The finish drawn on this paint (see [`crate::texture`]). Glowing paints have none.
    pub fn surface(self) -> crate::texture::Surface {
        use crate::texture::Surface as S;
        match self {
            Paint::Brick => S::Brick,
            Paint::Concrete => S::Concrete,
            Paint::Rust => S::Corroded,
            Paint::Steel => S::Sheet,
            Paint::Iron => S::Tread,
            Paint::Metal | Paint::Copper => S::Panel,
            Paint::Dark => S::Grime,
            Paint::Wood | Paint::Planks => S::Planks,
            Paint::Sand | Paint::Mud => S::Ground,
            Paint::Bone | Paint::Cream => S::Plaster,
            Paint::Teal | Paint::Coral | Paint::Purple | Paint::Shell | Paint::Gold | Paint::Mustard => S::Chipped,
            Paint::Tile => S::Tiles,
            Paint::Lino => S::Lino,
            Paint::Carpet | Paint::Navy => S::Fabric,
            Paint::Leaf | Paint::LeafLight | Paint::Scrub | Paint::Blossom | Paint::Maple | Paint::Amber => S::Foliage,
            Paint::Rock | Paint::Slate => S::Stone,
            Paint::Sandstone => S::Sandstone,
            Paint::Glyph => S::Glyphs,
            Paint::Oak | Paint::Walnut => S::Grain,
            Paint::Linen | Paint::Petrol | Paint::Ochre | Paint::Rose => S::Fabric,
            Paint::Porcelain => S::Enamel,
            Paint::Ivory | Paint::Sage | Paint::Blush | Paint::Haze => S::Paper,
            Paint::Snow => S::Sand,
            Paint::Frost => S::Snowpack,
            Paint::Ice => S::Ice,
            Paint::Basalt => S::Basalt,
            Paint::Thatch => S::Thatch,
            Paint::Logs => S::Logs,
            Paint::Cobble => S::Cobble,
            Paint::Marble => S::Marble,
            Paint::Moss => S::Turf,
            Paint::Adobe => S::Adobe,
            Paint::RedRock => S::RedRock,
            Paint::Bamboo => S::Bamboo,
            Paint::Flesh => S::Corroded,
            Paint::Spines => S::Planks,
            Paint::Awning => S::Fabric,
            _ => S::Plain,
        }
    }

    /// Unlit paints ignore lighting and read as glowing, even at night.
    pub fn unlit(self) -> bool {
        matches!(self, Paint::Glow | Paint::Spark | Paint::Red | Paint::Green | Paint::Blue | Paint::Violet | Paint::Aether | Paint::White | Paint::Screen | Paint::Ember)
    }
}

/// Procedural animation hint for a part. Interpreted by the client only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anim {
    None,
    /// Swings back and forth while the owner moves; `phase` offsets the cycle (0..1).
    Leg { phase: f32 },
    /// Continuous spin around local Y, radians per second.
    Spin { speed: f32 },
    /// Gentle scale pulse, used for cores and eyes.
    Pulse,
    /// Vertical hover wobble.
    Bob,
    /// Kicks back along +Z when the owner attacks.
    Recoil,
    /// A weapon's magazine: removed and replaced during reloads.
    Mag,
    /// A weapon's moving action: slide, bolt, pump or charging handle.
    Slide,
}

#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub shape: Shape,
    pub paint: Paint,
    pub pos: Vec3,
    pub size: Vec3,
    pub rot: Quat,
    pub anim: Anim,
}

/// A solid wrapped tight round a cloud of points (OpenSCAD's `hull()`): the way to fuse
/// boxes and cylinders that meet at odd angles into one clean piece, with no gaps or
/// notches where they join. Drawn faceted, in one paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    pub paint: Paint,
    pub points: Vec<Vec3>,
    pub anim: Anim,
}

/// A list of parts in model space: +Y up, -Z forward, origin at the feet.
#[derive(Clone, Debug, Default)]
pub struct BlockModel {
    pub parts: Vec<Part>,
    /// Fused solids (see [`BlockModel::hull`]).
    pub hulls: Vec<Hull>,
}

/// Corner points of a part, in model space (a cylinder's rims, a ball's extremes).
pub fn part_points(part: &Part) -> Vec<Vec3> {
    let local: Vec<Vec3> = match part.shape {
        Shape::Cube => {
            let mut corners = Vec::with_capacity(8);
            for x in [-0.5, 0.5] {
                for y in [-0.5, 0.5] {
                    for z in [-0.5, 0.5] {
                        corners.push(Vec3::new(x, y, z));
                    }
                }
            }
            corners
        }
        Shape::Cylinder | Shape::Cone => {
            // Eight sides, like the drawn primitive; a cone's top is its point.
            let mut rims = Vec::with_capacity(16);
            for i in 0..8 {
                let a = (i as f32 + 0.5) * std::f32::consts::TAU / 8.0;
                let (x, z) = (a.cos() * 0.5, a.sin() * 0.5);
                rims.push(Vec3::new(x, -0.5, z));
                rims.push(if part.shape == Shape::Cone { Vec3::new(0.0, 0.5, 0.0) } else { Vec3::new(x, 0.5, z) });
            }
            rims
        }
        Shape::Shard => vec![Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z],
    };
    local.into_iter().map(|p| part.pos + part.rot * (p * part.size)).collect()
}

/// Outward-facing triangles of the convex hull of `points` (empty if they are flat).
pub fn convex_hull(points: &[Vec3]) -> Vec<[Vec3; 3]> {
    let eps = 1e-6;
    if points.len() < 4 {
        return Vec::new();
    }
    // A starting tetrahedron from extreme points.
    let a = 0;
    let b = (0..points.len()).max_by(|i, j| points[*i].distance_squared(points[a]).total_cmp(&points[*j].distance_squared(points[a]))).unwrap_or(0);
    let line = (points[b] - points[a]).normalize_or_zero();
    let off_line = |p: Vec3| {
        let d = p - points[a];
        (d - line * d.dot(line)).length_squared()
    };
    let c = (0..points.len()).max_by(|i, j| off_line(points[*i]).total_cmp(&off_line(points[*j]))).unwrap_or(0);
    let normal = (points[b] - points[a]).cross(points[c] - points[a]).normalize_or_zero();
    let d = (0..points.len()).max_by(|i, j| (points[*i] - points[a]).dot(normal).abs().total_cmp(&(points[*j] - points[a]).dot(normal).abs())).unwrap_or(0);
    if line == Vec3::ZERO || normal == Vec3::ZERO || (points[d] - points[a]).dot(normal).abs() < 1e-5 {
        return Vec::new();
    }
    let centre = (points[a] + points[b] + points[c] + points[d]) * 0.25;
    let facing = |f: [usize; 3]| (points[f[1]] - points[f[0]]).cross(points[f[2]] - points[f[0]]);
    let outward = |f: [usize; 3]| if facing(f).dot(points[f[0]] - centre) < 0.0 { [f[0], f[2], f[1]] } else { f };
    let mut faces: Vec<[usize; 3]> = [[a, b, c], [a, b, d], [a, c, d], [b, c, d]].into_iter().map(outward).collect();
    for (i, p) in points.iter().enumerate() {
        if [a, b, c, d].contains(&i) {
            continue;
        }
        let sees = |f: &[usize; 3]| facing(*f).normalize_or_zero().dot(*p - points[f[0]]) > eps;
        if !faces.iter().any(sees) {
            continue;
        }
        let (lit, kept): (Vec<[usize; 3]>, Vec<[usize; 3]>) = faces.into_iter().partition(sees);
        // The horizon: edges of the faces this point sees that no other seen face shares.
        let edges: Vec<(usize, usize)> = lit.iter().flat_map(|f| [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])]).collect();
        faces = kept;
        for &(u, v) in &edges {
            if !edges.contains(&(v, u)) {
                faces.push([u, v, i]);
            }
        }
    }
    faces.into_iter().map(|f| [points[f[0]], points[f[1]], points[f[2]]]).collect()
}

impl BlockModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn part(mut self, shape: Shape, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self {
        self.parts.push(Part { shape, paint, pos: pos.into(), size: size.into(), rot: Quat::IDENTITY, anim: Anim::None });
        self
    }

    pub fn cube(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self {
        self.part(Shape::Cube, paint, pos, size)
    }

    pub fn shard(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self {
        self.part(Shape::Shard, paint, pos, size)
    }

    pub fn cylinder(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self {
        self.part(Shape::Cylinder, paint, pos, size)
    }

    pub fn cone(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self {
        self.part(Shape::Cone, paint, pos, size)
    }

    /// A box stretched between two points, like a limb or a strut.
    pub fn segment(mut self, paint: Paint, from: [f32; 3], to: [f32; 3], thickness: f32) -> Self {
        let (from, to) = (Vec3::from(from), Vec3::from(to));
        let span = to - from;
        let length = span.length().max(1e-4);
        self.parts.push(Part {
            shape: Shape::Cube,
            paint,
            pos: from + span * 0.5,
            size: Vec3::new(thickness, length, thickness),
            rot: Quat::from_rotation_arc(Vec3::Y, span / length),
            anim: Anim::None,
        });
        self
    }

    /// A flat bar in the side (YZ) plane at `x`, from `from` to `to` (each `[y, z]`), `width` across
    /// and `thick` deep. The way to draw sloped faces, raked stocks and struts.
    pub fn plate(self, paint: Paint, x: f32, from: [f32; 2], to: [f32; 2], width: f32, thick: f32) -> Self {
        let (dy, dz) = (to[0] - from[0], to[1] - from[1]);
        let length = (dy * dy + dz * dz).sqrt().max(1e-4);
        self.cube(paint, [x, (from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5], [width, thick, length]).rotated([(-dy).atan2(dz).to_degrees(), 0.0, 0.0])
    }

    /// The model's bounding box in model space (min, max), if it has anything in it.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let points = self.parts.iter().flat_map(part_points).chain(self.hulls.iter().flat_map(|h| h.points.iter().copied()));
        points.fold(None, |acc, p| Some(acc.map_or((p, p), |(lo, hi): (Vec3, Vec3)| (lo.min(p), hi.max(p)))))
    }

    /// Keeps only the parts whose animation tag passes `keep`.
    pub fn filtered(&self, keep: impl Fn(Anim) -> bool) -> BlockModel {
        BlockModel { parts: self.parts.iter().copied().filter(|p| keep(p.anim)).collect(), hulls: self.hulls.iter().filter(|h| keep(h.anim)).cloned().collect() }
    }

    /// Fuses the last `count` parts into one solid shrink-wrapped round them, in the first
    /// one's paint (like OpenSCAD's `hull()`). Use it where pieces meet at an angle and leave
    /// a gap or a notch - a stock's comb and toe, a grip and its frame. Only fuse parts that
    /// never move apart: an animated magazine or slide must stay a part of its own.
    pub fn hull(mut self, count: usize) -> Self {
        let from = self.parts.len().saturating_sub(count);
        let taken: Vec<Part> = self.parts.drain(from..).collect();
        if let Some(first) = taken.first() {
            let points = taken.iter().flat_map(part_points).collect();
            self.hulls.push(Hull { paint: first.paint, points, anim: first.anim });
        }
        self
    }

    /// A hull through the given points directly.
    pub fn hull_points(mut self, paint: Paint, points: &[[f32; 3]]) -> Self {
        self.hulls.push(Hull { paint, points: points.iter().map(|p| Vec3::from(*p)).collect(), anim: Anim::None });
        self
    }

    /// A ball, or an egg if its three sizes differ.
    pub fn ball(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self {
        // Three rings between two poles: round enough for something small, and few triangles.
        const ROUND: usize = 8;
        let at = |up: f32, turn: f32| { let out = (1.0 - up * up).sqrt(); [pos[0] + size[0] * 0.5 * out * turn.cos(), pos[1] + size[1] * 0.5 * up, pos[2] + size[2] * 0.5 * out * turn.sin()] };
        let rings = [-0.7, 0.0, 0.7].into_iter().flat_map(|up| (0..ROUND).map(move |n| (up, n as f32 / ROUND as f32 * std::f32::consts::TAU)));
        let points: Vec<[f32; 3]> = [(-1.0, 0.0), (1.0, 0.0)].into_iter().chain(rings).map(|(up, turn)| at(up, turn)).collect();
        self.hull_points(paint, &points)
    }

    /// Rotates the most recently added part (XYZ Euler, degrees).
    pub fn rotated(mut self, degrees: [f32; 3]) -> Self {
        if let Some(part) = self.parts.last_mut() {
            part.rot = Quat::from_euler(EulerRot::YXZ, degrees[1].to_radians(), degrees[0].to_radians(), degrees[2].to_radians());
        }
        self
    }

    /// Tags the most recently added part with an animation.
    pub fn anim(mut self, anim: Anim) -> Self {
        if let Some(part) = self.parts.last_mut() {
            part.anim = anim;
        }
        self
    }

    /// Adds a mirrored pair (±x) of the same part; `phase` staggers leg animation.
    pub fn pair(mut self, shape: Shape, paint: Paint, pos: [f32; 3], size: [f32; 3], anim: Option<f32>) -> Self {
        for (side, offset) in [(1.0, 0.0), (-1.0, 0.5)] {
            let anim = anim.map_or(Anim::None, |phase| Anim::Leg { phase: phase + offset });
            self.parts.push(Part { shape, paint, pos: Vec3::new(pos[0] * side, pos[1], pos[2]), size: size.into(), rot: Quat::IDENTITY, anim });
        }
        self
    }

    /// Appends another model with an offset; handy for composing attachments.
    pub fn merged(mut self, other: &BlockModel, offset: [f32; 3]) -> Self {
        let offset = Vec3::from(offset);
        self.parts.extend(other.parts.iter().map(|p| Part { pos: p.pos + offset, ..*p }));
        self.hulls.extend(other.hulls.iter().map(|h| Hull { points: h.points.iter().map(|p| *p + offset).collect(), ..h.clone() }));
        self
    }

    pub fn scaled(mut self, factor: f32) -> Self {
        for part in &mut self.parts {
            part.pos *= factor;
            part.size *= factor;
        }
        for hull in &mut self.hulls {
            for point in &mut hull.points {
                *point *= factor;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_composes() {
        let m = BlockModel::new().cube(Paint::Dark, [0.0; 3], [1.0; 3]).pair(Shape::Cube, Paint::Metal, [0.5, 0.0, 0.0], [0.1; 3], Some(0.0));
        assert_eq!(m.parts.len(), 3);
        assert_eq!(m.parts[1].pos.x, -m.parts[2].pos.x);
        assert_eq!(Paint::White.rgb(), [1.0; 3]);
    }

    #[test]
    fn hull_wraps_a_cube_in_twelve_triangles_and_fuses_parts() {
        let cube = Part { shape: Shape::Cube, paint: Paint::Dark, pos: Vec3::ZERO, size: Vec3::ONE, rot: Quat::IDENTITY, anim: Anim::None };
        let mut points = part_points(&cube);
        points.push(Vec3::ZERO); // inside: ignored
        let tris = convex_hull(&points);
        assert_eq!(tris.len(), 12);
        for [a, b, c] in tris {
            // Every face points away from the middle.
            assert!((b - a).cross(c - a).dot(a + b + c) > 0.0);
        }
        let m = BlockModel::new().cube(Paint::Wood, [0.0; 3], [1.0; 3]).cube(Paint::Dark, [0.0, 0.0, 2.0], [0.5; 3]).hull(2);
        assert!(m.parts.is_empty());
        assert_eq!(m.hulls.len(), 1);
        assert_eq!(m.hulls[0].paint, Paint::Wood);
        assert!(convex_hull(&m.hulls[0].points).len() >= 12);
    }
}
