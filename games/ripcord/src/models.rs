//! What things are made of: every part from its numbers, every dish from its features, and
//! whatever else moves. (The town itself is in [`crate::build`].)

use crate::{
    arenas::{ARENAS, Arena, Feature},
    city::{DISH_ROOM, DISH_Y},
    kit::{Build, RADIUS},
    parts::{Id, Slot},
    rules::{Rare, Tribe, Twist},
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::PrimitiveTopology,
};
use bevy::math::Vec3Swizzles;
use oz_arcade::{easel::{Surface, around}, prelude::*};
use oz_core::{rng::Rng, strokes};
use std::f32::consts::{PI, TAU};

const STEEL: Vec3 = Vec3::new(0.50, 0.53, 0.58);
const DARK: Vec3 = Vec3::new(0.07, 0.075, 0.09);
/// How high the wall of a dish is.
pub const WALL: f32 = 0.34;

fn flat(at: Vec2, y: f32) -> Vec3 {
    Vec3::new(at.x, y, at.y)
}
fn polar(a: f32, r: f32, y: f32) -> Vec3 {
    Vec3::new(a.cos() * r, y, a.sin() * r)
}

/// Triangles with an edge of their own each.
#[derive(Default)]
struct Facets(Vec<Vec3>);

impl Facets {
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.0.extend([a, b, c, a, c, d]);
    }
    /// A band between two outlines: `f(angle)` gives a point of each.
    fn band(&mut self, n: usize, from: f32, to: f32, low: impl Fn(f32) -> Vec3, high: impl Fn(f32) -> Vec3) {
        for i in 0..n {
            let (a, b) = (from + (to - from) * i as f32 / n as f32, from + (to - from) * (i + 1) as f32 / n as f32);
            self.quad(low(a), high(a), high(b), low(b));
        }
    }
    fn mesh(self) -> Mesh {
        let normals: Vec<[f32; 3]> = self.0.chunks(3).flat_map(|t| [(t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y).to_array(); 3]).collect();
        let points: Vec<[f32; 3]> = self.0.iter().map(|p| p.to_array()).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    }
}

/// Something round and flat with any outline: a hole of `hole` in it, its upper edge broken.
fn disc(n: usize, outline: &dyn Fn(f32) -> f32, hole: f32, low: f32, high: f32, bevel: f32) -> Mesh {
    let mut f = Facets::default();
    let mid = low + (high - low) * 0.45;
    f.band(n, 0.0, TAU, |a| polar(a, hole, high), |a| polar(a, hole, low));
    f.band(n, 0.0, TAU, |a| polar(a, hole, low), |a| polar(a, (outline(a) - bevel).max(hole), low));
    f.band(n, 0.0, TAU, |a| polar(a, (outline(a) - bevel).max(hole), low), |a| polar(a, outline(a), mid));
    f.band(n, 0.0, TAU, |a| polar(a, outline(a), mid), |a| polar(a, (outline(a) - bevel).max(hole), high));
    f.band(n, 0.0, TAU, |a| polar(a, (outline(a) - bevel).max(hole), high), |a| polar(a, hole, high));
    f.mesh()
}

// ---- Tops ------------------------------------------------------------------------------------------

/// The outline of a blade, 0..1 of its reach: each tribe has a hand of its own.
fn edge(tribe: Tribe, n: usize, a: f32) -> f32 {
    let wings = [3, 5, 2, 4, 6, 3, 8][(n * 3 + tribe as usize) % 7] as f32;
    let u = (a * wings / TAU).fract();
    let tent = 1.0 - (2.0 * u - 1.0).abs();
    match tribe {
        Tribe::Ember => 0.60 + 0.40 * u.powf(1.7) - 0.10 * (u * PI * 3.0).sin().max(0.0) * (1.0 - u),
        Tribe::Frost => 0.58 + 0.42 * tent.powf(1.5),
        Tribe::Volt => if u < 0.5 { 0.72 + 0.56 * u } else { 0.62 + 0.40 * (u - 0.5) },
        Tribe::Stone => if u < 0.66 { 0.98 } else { 0.78 },
        Tribe::Gale => 0.64 + 0.36 * (PI * u * u).sin(),
        Tribe::Void => if u < 0.22 { 0.99 } else { 0.56 + 0.40 * ((u - 0.22) / 0.78).powi(3) },
        // Petals, and the teeth of a clock.
        Tribe::Bloom => 0.62 + 0.38 * (u * PI).sin().abs().sqrt(),
        Tribe::Chime => if (0.12..0.40).contains(&((u * 2.0).fract())) { 1.0 } else { 0.80 - 0.10 * tent },
    }
}

/// How strongly the lights of a part shine.
fn shine(rare: Rare) -> f32 {
    [0.0, 0.7, 1.2, 1.9, 2.6, 3.4][rare as usize]
}
fn metal(p: Rare, tribe: Tribe) -> Vec3 {
    let c = tribe.color();
    match p {
        Rare::Common => STEEL * 0.8 + c * 0.06,
        Rare::Uncommon => STEEL * 0.55 + c * 0.30,
        Rare::Rare => STEEL * 0.35 + c * 0.55,
        Rare::Epic => Vec3::new(0.16, 0.13, 0.24) + c * 0.42,
        Rare::Legendary => Vec3::new(0.80, 0.46, 0.12) * 0.75 + c * 0.22,
        // (Nearly black, so that its lights are what one sees.)
        Rare::Mythic => Vec3::new(0.10, 0.08, 0.16) + c * 0.30,
    }
}

/// The names of the two shapes of a part: what it is made of, and what shines.
fn names(id: Id) -> [String; 2] {
    [format!("part{}", id.0), format!("part{} light", id.0)]
}

/// A part as it sits in a top: y is up, 0 is the floor.
fn part(id: Id) -> [Sculpt; 2] {
    let p = id.part();
    let n = id.0 as usize % 1000;
    let (mut s, mut g) = (Sculpt::new(), Sculpt::new());
    let (body, light, power) = (metal(p.rare, p.tribe), p.tribe.color().lerp(p.rare.color(), if p.rare >= Rare::Legendary { 0.5 } else { 0.0 }), shine(p.rare));
    let glows = power > 0.0;
    g.glow(power.max(0.1));
    let still = Transform::IDENTITY;
    let mut rng = Rng::new(id.0 as u64 * 71 + 3);
    match id.slot() {
        Slot::Blade => {
            let big = if p.twists.contains(&Twist::Giant) { 1.0 } else { 0.98 };
            let r = move |a: f32| RADIUS * big * edge(p.tribe, n, a);
            s.add(disc(96, &r, 0.13, 0.165, 0.245, 0.028), still, body);
            // A second, darker layer turned against it.
            let turned = rng.range(0.2, 0.7);
            s.add(disc(64, &move |a: f32| RADIUS * 0.80 * edge(p.tribe, n + 1, a + turned), 0.12, 0.225, 0.268, 0.018), still, body * 0.5 + DARK);
            if glows {
                // The edge itself.
                g.add(disc(96, &move |a: f32| r(a) + 0.004, 0.24, 0.196, 0.206, 0.0), still, light);
            }
            if p.rare >= Rare::Rare {
                let k = 3 + rng.below(3);
                for (a, _) in around(k) {
                    g.ball(polar(a, 0.205, 0.268), Vec3::new(0.022, 0.014, 0.022), light);
                }
            }
        }
        Slot::Disc => {
            let teeth = [0, 6, 8, 12, 3, 4, 10][n % 7] as f32;
            let r = move |a: f32| 0.262 + if teeth > 0.0 { 0.024 * (a * teeth).sin().signum() } else { 0.0 };
            s.add(disc(72, &r, 0.10, 0.105, 0.162, 0.02), still, body * 0.75 + DARK * 0.3);
            for (a, _) in around(if n.is_multiple_of(2) { 6 } else { 4 }) {
                s.rod(polar(a, 0.19, 0.10), polar(a, 0.19, 0.168), 0.026, 0.026, DARK * 1.5);
            }
            if glows {
                g.ring(Vec3::Y * 0.134, Vec3::Y, 0.292, 0.006, light);
            }
        }
        Slot::Tip => {
            s.rod(Vec3::Y * 0.055, Vec3::Y * 0.12, 0.07, 0.15, body * 0.6 + DARK);
            match n % 5 {
                0 => s.rod(Vec3::ZERO, Vec3::Y * 0.06, 0.012, 0.06, STEEL),
                1 => s.rod(Vec3::ZERO, Vec3::Y * 0.06, 0.055, 0.06, DARK * 1.6),
                2 => s.ball(Vec3::Y * 0.045, Vec3::splat(0.045), STEEL),
                3 => {
                    for (a, _) in around(3) {
                        s.rod(polar(a, 0.035, 0.0), polar(a, 0.05, 0.065), 0.014, 0.024, STEEL);
                    }
                    &mut s
                }
                _ => s.rod(Vec3::ZERO, Vec3::Y * 0.06, 0.03, 0.03, body),
            };
            if glows {
                g.ring(Vec3::Y * 0.075, Vec3::Y, 0.088, 0.007, light);
            }
        }
        Slot::Crest => {
            let k = [0.0, 6.0, 3.0, 5.0, 8.0, 4.0][n % 6];
            let r = move |a: f32| 0.128 + if k > 0.0 { 0.012 * (a * k).cos() } else { 0.0 };
            s.add(disc(48, &r, 0.055, 0.25, 0.32, 0.028), still, p.tribe.color() * 0.55 + 0.05);
            // Its face: a few raised bars, never twice the same.
            let bars = 3 + rng.below(4);
            for (a, _) in around(bars) {
                let place = Transform::from_translation(polar(a, 0.088, 0.312)).with_rotation(Quat::from_rotation_y(-a + rng.range(-0.1, 0.1)));
                s.block_at(place, Vec3::new(0.05, 0.022, 0.016 + (n % 3) as f32 * 0.006), body * 1.1);
            }
            if glows {
                g.ring(Vec3::Y * 0.32, Vec3::Y, 0.064, 0.006, light);
            }
        }
        Slot::Core => {
            s.rod(Vec3::Y * 0.10, Vec3::Y * 0.30, 0.058, 0.058, DARK * 1.4);
            // (Every core shines: it is what the special comes from.)
            g.glow(power.max(0.9) * 1.2);
            match n % 4 {
                0 => g.ball(Vec3::Y * 0.315, Vec3::new(0.046, 0.034, 0.046), light),
                1 => g.gem(Vec3::Y * 0.325, Vec3::new(0.046, 0.05, 0.046), light),
                2 => {
                    for (a, _) in around(3) {
                        g.gem(polar(a, 0.026, 0.32), Vec3::new(0.02, 0.036, 0.02), light);
                    }
                    &mut g
                }
                _ => g.rod(Vec3::Y * 0.30, Vec3::Y * 0.335, 0.044, 0.024, light),
            };
        }
        // The cord with its handle: held, not part of the top.
        Slot::Cord => {
            s.rod(Vec3::new(-0.11, 0.0, 0.0), Vec3::new(0.11, 0.0, 0.0), 0.026, 0.026, body);
            s.ball(Vec3::new(-0.11, 0.0, 0.0), Vec3::splat(0.034), DARK * 2.0).ball(Vec3::new(0.11, 0.0, 0.0), Vec3::splat(0.034), DARK * 2.0);
            for i in 0..14 {
                s.block(Vec3::new(0.012 * (i % 2) as f32, -0.04 - i as f32 * 0.032, 0.0), Vec3::new(0.034, 0.024, 0.012), STEEL * 0.7);
            }
            s.block(Vec3::new(0.0, -0.26, 0.0), Vec3::new(0.02, 0.48, 0.008), body * 0.6);
            if glows {
                g.ring(Vec3::ZERO, Vec3::X, 0.032, 0.008, light);
            }
        }
    }
    [s, g]
}

/// Puts one part where it is asked for, making it first if nobody saw it yet.
pub fn put_part(easel: &mut Easel, id: Id, at: Transform) {
    let [body, light] = names(id);
    if !easel.knows(&body) {
        let [b, l] = part(id);
        easel.shape(body.clone(), b);
        easel.shape(light.clone(), l);
    }
    // (Crests and cores are lacquer, everything else is metal.)
    let how = if matches!(id.slot(), Slot::Crest) { Paint::Own } else { Paint::Metal(Vec3::ONE) };
    easel.put(&body, at, how);
    easel.put_light(&light, at, Paint::Own);
}

/// A whole top, its tip at `at`, turned by `spin`; `apart` pulls its layers away from each other.
pub fn put_top(easel: &mut Easel, build: &Build, at: Transform, spin: f32, apart: f32) {
    for (slot, up) in [(Slot::Tip, 0.0), (Slot::Disc, 0.7), (Slot::Blade, 1.6), (Slot::Crest, 2.6), (Slot::Core, 3.6)] {
        // (Blade and disc turn at the same speed; seen apart they seem to turn against each other.)
        let place = at * Transform::from_xyz(0.0, up * apart * 0.12, 0.0).with_rotation(Quat::from_rotation_y(spin));
        put_part(easel, build.part(slot), place);
    }
}

// ---- Dishes ----------------------------------------------------------------------------------------

fn floor_band(a: &Arena, r0: f32, r1: f32) -> Mesh {
    let mut f = Facets::default();
    f.band(72, 0.0, TAU, |t| polar(t, r1, a.floor(r1)), |t| polar(t, r0, a.floor(r0)));
    // (Round, not in facets: it shines, and one would see every edge.)
    let normals: Vec<[f32; 3]> = f.0.iter().map(|p| {
        let r = p.xz().length();
        let steep = (a.floor(r + 0.01) - a.floor((r - 0.01).max(0.0))) / 0.02;
        Vec3::new(-p.x / r.max(1e-3) * steep, 1.0, -p.z / r.max(1e-3) * steep).normalize().to_array()
    }).collect();
    f.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

/// How high the rim is over the street.
pub fn rim(a: &Arena) -> f32 {
    a.floor(a.radius)
}

/// The dish: floor, wall, gates and what stands in it. The middle of its floor plane is 0.
fn dish(a: &Arena) -> Sculpt {
    let mut s = Sculpt::new();
    let [ground, ink] = a.ink.map(Vec3::from);
    // (Dark floors, so that what shines on them is seen.)
    let ground = ground * 0.30;
    let hole = a.features.iter().find_map(|f| if let Feature::Pit { r } = f { Some(*r) } else { None }).unwrap_or(0.02);
    let icy = a.features.iter().any(|f| matches!(f, Feature::Ice { .. }));
    // Rings of floor, with painted ones between.
    const RINGS: usize = 16;
    for i in 0..RINGS {
        let r = |k: usize| hole + (a.radius - hole) * k as f32 / RINGS as f32;
        let tint = match i {
            _ if i == RINGS - 1 => ink * 0.4,
            _ if i == RINGS / 2 => ground.lerp(ink, 0.35),
            0 | 1 => ground.lerp(ink, 0.22),
            _ if i % 2 == 0 => ground,
            _ => ground * 1.18,
        };
        s.wet(if icy { Surface::Tiles } else { Surface::Enamel }).add(floor_band(a, r(i), r(i + 1)), Transform::IDENTITY, tint);
    }
    let high = rim(a);
    // Fine lines let into the floor: spokes, a scale along the rim, and a star in the middle.
    let line = |s: &mut Sculpt, angle: f32, from: f32, to: f32, wide: f32| {
        const STEPS: usize = 6;
        for k in 0..STEPS {
            let r = |k: usize| from + (to - from) * k as f32 / STEPS as f32;
            let (r0, r1) = (r(k), r(k + 1));
            let mut f = Facets::default();
            let p = |r: f32, side: f32| polar(angle, r, a.floor(r) + 0.006) + Vec3::new(-angle.sin(), 0.0, angle.cos()) * side * wide;
            f.quad(p(r0, -1.0), p(r0, 1.0), p(r1, 1.0), p(r1, -1.0));
            f.quad(p(r1, -1.0), p(r1, 1.0), p(r0, 1.0), p(r0, -1.0));
            s.add(f.mesh(), Transform::IDENTITY, ink);
        }
    };
    s.glow(0.42);
    let free = hole.max(a.radius * 0.17);
    for k in 0..12 {
        let angle = k as f32 / 12.0 * TAU;
        if k % 2 == 0 {
            line(&mut s, angle, free, a.radius * 0.48, 0.008);
        }
        line(&mut s, angle, a.radius * 0.56, a.radius * 0.90, 0.008);
    }
    s.glow(0.9);
    for k in 0..72 {
        line(&mut s, k as f32 / 72.0 * TAU, a.radius * if k % 6 == 0 { 0.945 } else { 0.965 }, a.radius * 0.99, 0.011);
    }
    s.ring(Vec3::Y * (a.floor(a.radius * 0.52) + 0.004), Vec3::Y, a.radius * 0.52, 0.010, ink).ring(Vec3::Y * (a.floor(free) + 0.004), Vec3::Y, free, 0.012, ink);
    // The wall, in pieces, with the gates left out.
    const PIECES: usize = 72;
    for i in 0..PIECES {
        let (from, to) = (i as f32 / PIECES as f32 * TAU, (i + 1) as f32 / PIECES as f32 * TAU);
        let open = a.open((from + to) * 0.5, 0.0);
        let mut f = Facets::default();
        let (r, out) = (a.radius, a.radius + 0.16);
        let top = if open { high + 0.015 } else { high + WALL };
        f.band(1, from, to, |t| polar(t, r, high - 0.02), |t| polar(t, r, top));
        f.band(1, from, to, |t| polar(t, r, top), |t| polar(t, out, top));
        f.band(1, from, to, |t| polar(t, out + 0.06, -DISH_Y), |t| polar(t, out, top));
        let mesh = f.mesh();
        if open {
            s.of(Surface::Panel).add(mesh, Transform::IDENTITY, Vec3::new(0.10, 0.05, 0.05));
            let mut f = Facets::default();
            f.band(1, from, to, |t| polar(t, r - 0.10, high + 0.012), |t| polar(t, r + 0.02, high + 0.02));
            f.band(1, from, to, |t| polar(t, r + 0.02, high + 0.02), |t| polar(t, out + 0.01, high + 0.02));
            f.band(1, from, to, |t| polar(t, out + 0.03, high - 0.10), |t| polar(t, out + 0.02, high + 0.02));
            s.glow(1.5).add(f.mesh(), Transform::IDENTITY, Vec3::new(1.0, 0.16, 0.05));
        } else {
            s.of(Surface::Panel).add(mesh, Transform::IDENTITY, ground * 0.6 + 0.05);
            let mut f = Facets::default();
            f.band(1, from, to, |t| polar(t, r + 0.02, top + 0.02), |t| polar(t, r + 0.09, top + 0.02));
            s.glow(1.3).add(f.mesh(), Transform::IDENTITY, ink);
        }
    }
    // An apron around it, for whoever flies out.
    let mut f = Facets::default();
    let edge = DISH_ROOM - 0.1;
    f.band(48, 0.0, TAU, |t| polar(t, edge, -DISH_Y + 0.10), |t| polar(t, a.radius + 0.16, -DISH_Y + 0.12));
    f.band(48, 0.0, TAU, |t| polar(t, edge, -DISH_Y), |t| polar(t, edge, -DISH_Y + 0.10));
    s.of(Surface::Concrete).add(f.mesh(), Transform::IDENTITY, Vec3::splat(0.13));
    s.glow(0.9).ring(Vec3::Y * (-DISH_Y + 0.11), Vec3::Y, edge - 0.12, 0.025, ink);
    for f in a.features {
        let at = |p: Vec2, up: f32| flat(p, a.floor(p.length()) + up);
        match *f {
            Feature::Bumper { at: p, r } => bumper(&mut s, at(p, 0.0), r, ink),
            Feature::Rail { r } => {
                s.glow(1.6).ring(Vec3::Y * (a.floor(r) + 0.01), Vec3::Y, r, 0.03, Vec3::new(1.0, 0.7, 0.15));
            }
            Feature::Pit { r } => {
                s.plain().rod(Vec3::Y * (a.floor(r) - 0.36), Vec3::Y * (a.floor(r) - 0.35), r, r, Vec3::ZERO);
                s.glow(2.0).ring(Vec3::Y * a.floor(r), Vec3::Y, r, 0.035, Vec3::new(1.0, 0.12, 0.06));
            }
            Feature::Lava { at: p, r } => {
                for k in 0..4 {
                    let k = k as f32 / 4.0;
                    let y = a.floor(p.length()).max(a.floor(p.length() + r)) * 0.0 + a.floor(p.length()) + 0.012 + k * 0.004;
                    s.glow(0.8 + k * 1.6).rod(flat(p, y - 0.02), flat(p, y), r * (1.0 - k * 0.8), r * (1.0 - k * 0.8), Vec3::new(1.0, 0.14 + k * 0.4, 0.02));
                }
            }
            Feature::Spring { at: p, r } => {
                s.of(Surface::Tread).rod(at(p, 0.0), at(p, 0.03), r, r * 0.92, STEEL * 0.6);
                s.glow(1.8).ring(at(p, 0.035), Vec3::Y, r * 0.75, 0.025, Vec3::new(0.3, 1.0, 0.45)).ring(at(p, 0.035), Vec3::Y, r * 0.4, 0.02, Vec3::new(0.3, 1.0, 0.45));
            }
            Feature::Doors { a: one, b: two, r } => {
                for p in [one, two] {
                    let hue = if one.y == 0.0 { Vec3::new(0.7, 0.3, 1.0) } else { Vec3::new(0.2, 0.8, 1.0) };
                    s.glow(2.0).ring(at(p, 0.02), Vec3::Y, r, 0.03, hue);
                    s.glow(0.5).rod(at(p, 0.0), at(p, 0.012), r * 0.92, r * 0.92, hue);
                }
            }
            _ => {}
        }
    }
    s
}

fn bumper(s: &mut Sculpt, at: Vec3, r: f32, ink: Vec3) {
    s.of(Surface::Enamel).rod(at - Vec3::Y * 0.1, at + Vec3::Y * 0.34, r, r * 0.88, Vec3::new(0.75, 0.75, 0.78));
    s.glow(2.0).ring(at + Vec3::Y * 0.20, Vec3::Y, r * 0.96, 0.035, ink);
    s.plain().ball(at + Vec3::Y * 0.34, Vec3::new(r * 0.86, 0.09, r * 0.86), ink * 0.6);
}

/// Everything that is put up anew each frame.
pub fn shapes(easel: &mut Easel) {
    for (n, a) in ARENAS.iter().enumerate() {
        easel.shape(format!("dish{n}"), dish(a));
    }
    let mut make = |name: &str, f: &dyn Fn(&mut Sculpt)| {
        let mut s = Sculpt::new();
        f(&mut s);
        easel.shape(name, s);
    };
    make("planet", &|s| {
        s.of(Surface::Enamel).ball(Vec3::ZERO, Vec3::splat(1.0), Vec3::new(0.7, 0.6, 0.35));
        s.glow(1.4).ring(Vec3::ZERO, Vec3::new(0.3, 1.0, 0.1), 1.35, 0.06, Vec3::new(1.0, 0.8, 0.4));
    });
    // (A metre long, to be stretched.)
    make("arm", &|s| {
        s.of(Surface::Sheet).block(Vec3::new(0.5, 0.17, 0.0), Vec3::new(1.0, 0.16, 0.11), Vec3::new(0.7, 0.5, 0.15));
        s.glow(1.8).block(Vec3::new(0.5, 0.26, 0.0), Vec3::new(1.0, 0.025, 0.05), Vec3::new(1.0, 0.7, 0.2));
    });
    // A swirl for a top that turns too fast to be seen.
    make("swirl", &|s| {
        for k in 0..3 {
            let mut f = Facets::default();
            let from = k as f32 * TAU / 3.0;
            f.band(14, from, from + 1.5, |a| polar(a, 0.80 + (a - from) * 0.05, 0.0), |a| polar(a, 0.80 + (a - from) * 0.05 + 0.12 * ((a - from) / 1.5), 0.0));
            s.glow(1.0).add(f.mesh(), Transform::IDENTITY, Vec3::ONE);
        }
    });
    make("shell", &|s| {
        s.glow(1.0).ball(Vec3::ZERO, Vec3::ONE, Vec3::ONE);
    });
    make("shard", &|s| {
        s.glow(1.8).gem(Vec3::ZERO, Vec3::new(0.07, 0.13, 0.05), Vec3::ONE);
    });
    make("mine", &|s| {
        s.of(Surface::Grime).ball(Vec3::Y * 0.05, Vec3::new(0.12, 0.08, 0.12), Vec3::splat(0.2));
        for (_, d) in around(6) {
            s.gem(d * 0.12 + Vec3::Y * 0.06, Vec3::splat(0.035), Vec3::splat(0.35));
        }
        s.glow(3.0).ball(Vec3::Y * 0.13, Vec3::splat(0.03), Vec3::new(1.0, 0.1, 0.05));
    });
    // What grows in a dish: petals around a heart of light.
    make("flower", &|s| {
        s.of(Surface::Foliage).rod(Vec3::ZERO, Vec3::Y * 0.10, 0.014, 0.01, Vec3::new(0.10, 0.34, 0.12));
        for (_, d) in around(3) {
            s.block_at(Transform::from_translation(d * 0.10 + Vec3::Y * 0.025).looking_to(d + Vec3::Y * 0.3, Vec3::Y), Vec3::new(0.05, 0.01, 0.14), Vec3::new(0.10, 0.36, 0.12));
        }
        s.of(Surface::Enamel);
        for (k, (_, d)) in around(6).enumerate() {
            s.block_at(Transform::from_translation(d * 0.085 + Vec3::Y * 0.125).looking_to(d + Vec3::Y * 0.55, Vec3::Y), Vec3::new(0.075, 0.014, 0.12), if k % 2 == 0 { Vec3::new(0.95, 0.25, 0.50) } else { Vec3::new(0.98, 0.52, 0.66) });
        }
    });
    make("flower light", &|s| {
        s.glow(2.0).ball(Vec3::Y * 0.13, Vec3::splat(0.04), Vec3::ONE);
    });
    // A pod with a mouth, that spits (towards -z).
    make("pod", &|s| {
        s.of(Surface::Foliage).rod(Vec3::ZERO, Vec3::new(0.0, 0.13, 0.03), 0.03, 0.022, Vec3::new(0.12, 0.38, 0.12));
        s.of(Surface::Enamel).ball(Vec3::new(0.0, 0.18, 0.0), Vec3::new(0.095, 0.09, 0.11), Vec3::new(0.55, 0.16, 0.42));
        s.rod(Vec3::new(0.0, 0.18, -0.07), Vec3::new(0.0, 0.19, -0.15), 0.045, 0.06, Vec3::new(0.70, 0.22, 0.45));
        for (_, d) in around(4) {
            s.of(Surface::Foliage).block_at(Transform::from_translation(d * 0.09 + Vec3::Y * 0.02).looking_to(d + Vec3::Y * 0.4, Vec3::Y), Vec3::new(0.07, 0.012, 0.13), Vec3::new(0.12, 0.42, 0.14));
        }
    });
    make("pod light", &|s| {
        s.glow(1.6).ball(Vec3::new(0.0, 0.19, -0.135), Vec3::new(0.042, 0.042, 0.02), Vec3::ONE);
        for x in [-0.05, 0.05] {
            s.ball(Vec3::new(x, 0.235, -0.05), Vec3::splat(0.014), Vec3::ONE);
        }
    });
    // A round hedge, one across and one high; thorns out of it.
    make("hedge", &|s| {
        s.of(Surface::Foliage);
        for k in 0..11 {
            let a = k as f32 * 2.4;
            let far = 0.72 * (k as f32 / 11.0).sqrt();
            s.ball(Vec3::new(a.cos() * far, 0.42 + 0.2 * (k as f32 * 1.7).sin(), a.sin() * far), Vec3::new(0.42, 0.5, 0.42), Vec3::new(0.10 + 0.04 * (k % 3) as f32, 0.40, 0.14));
        }
        s.glow(1.2);
        for (k, (_, d)) in around(8).enumerate() {
            s.ball(d * 0.9 + Vec3::Y * (0.3 + 0.35 * (k % 2) as f32), Vec3::splat(0.07), Vec3::new(1.0, 0.35, 0.6));
        }
    });
    make("saw", &|s| {
        s.of(Surface::Sheet).add(disc(60, &|a| 0.2 * (0.8 + 0.2 * (a * 10.0 / TAU).fract()), 0.04, 0.08, 0.11, 0.01), Transform::IDENTITY, Vec3::splat(0.7));
        s.glow(1.4).ring(Vec3::Y * 0.1, Vec3::Y, 0.12, 0.012, Vec3::new(1.0, 0.4, 0.1));
    });
    make("ice", &|s| {
        let edge = |a: f32| 0.93 + 0.05 * (a * 3.0).sin() + 0.03 * (a * 7.0 + 1.0).sin();
        s.wet(Surface::Plain).add(disc(40, &edge, 0.0, 0.0, 0.012, 0.03), Transform::IDENTITY, Vec3::new(0.10, 0.30, 0.42));
        let mut rim = Facets::default();
        rim.band(40, 0.0, TAU, |a| polar(a, edge(a), 0.014), |a| polar(a, edge(a) - 0.035, 0.016));
        s.glow(0.8).add(rim.mesh(), Transform::IDENTITY, Vec3::new(0.45, 0.85, 1.0));
        // Cracks, from the middle out.
        for k in 0..5 {
            let a = k as f32 * 1.27 + 0.4;
            let (p, q, r) = (polar(a, 0.08, 0.014), polar(a + 0.25, 0.42, 0.014), polar(a - 0.05, 0.80, 0.014));
            s.glow(0.45).rod(p, q, 0.008, 0.008, Vec3::new(0.55, 0.9, 1.0)).rod(q, r, 0.008, 0.004, Vec3::new(0.55, 0.9, 1.0));
        }
    });
    make("cog", &|s| {
        s.glow(1.4).add(disc(64, &|a| 0.16 + 0.03 * (a * 8.0).sin().signum(), 0.07, 0.0, 0.05, 0.012), Transform::IDENTITY, Vec3::ONE);
    });
    make("spring", &|s| {
        // Five turns of wire.
        let at = |k: f32| Vec3::new((k * TAU).cos() * 0.15, (k - 2.5) * 0.085, (k * TAU).sin() * 0.15);
        for k in 0..50 {
            s.glow(1.4).rod(at(k as f32 / 10.0), at((k + 1) as f32 / 10.0), 0.026, 0.026, Vec3::ONE);
        }
    });
    make("pillar", &|s| {
        s.glow(1.0).rod(Vec3::ZERO, Vec3::Y * 60.0, 0.5, 0.35, Vec3::ONE);
    });
    make("crate", &|s| {
        s.of(Surface::Planks).block(Vec3::Y * 0.35, Vec3::new(0.95, 0.62, 0.66), Vec3::new(0.45, 0.28, 0.14));
        s.of(Surface::Sheet);
        for x in [-0.38, 0.38] {
            s.block(Vec3::new(x, 0.35, 0.0), Vec3::new(0.09, 0.67, 0.71), Vec3::new(0.35, 0.33, 0.30));
        }
        s.glow(2.2).block(Vec3::new(0.0, 0.42, 0.34), Vec3::new(0.16, 0.16, 0.03), Vec3::new(1.0, 0.75, 0.25)).block(Vec3::new(0.0, 0.42, -0.34), Vec3::new(0.16, 0.16, 0.03), Vec3::new(1.0, 0.75, 0.25));
        s.plain();
    });
    make("empty crate", &|s| {
        s.of(Surface::Planks).block(Vec3::Y * 0.2, Vec3::new(0.95, 0.38, 0.66), Vec3::new(0.30, 0.19, 0.10));
        s.plain().block(Vec3::Y * 0.385, Vec3::new(0.85, 0.02, 0.56), Vec3::splat(0.01));
        s.of(Surface::Planks).block_at(Transform::from_xyz(0.0, 0.3, -0.5).with_rotation(Quat::from_rotation_x(1.1)), Vec3::new(0.95, 0.06, 0.66), Vec3::new(0.34, 0.21, 0.11));
    });
    // A pack: foil, crimped at both ends. Tinted when put.
    make("pack", &|s| {
        s.of(Surface::Enamel).ball(Vec3::ZERO, Vec3::new(0.30, 0.40, 0.075), Vec3::splat(0.8));
        for y in [-0.42, 0.42] {
            s.of(Surface::Sheet).block(Vec3::new(0.0, y, 0.0), Vec3::new(0.60, 0.09, 0.025), Vec3::splat(0.6));
        }
        s.block(Vec3::ZERO, Vec3::new(0.6, 0.78, 0.03), Vec3::splat(0.7));
    });
    make("pack light", &|s| {
        s.glow(2.0).ring(Vec3::Z * 0.076, Vec3::Z, 0.13, 0.014, Vec3::ONE).gem(Vec3::Z * 0.085, Vec3::new(0.055, 0.085, 0.02), Vec3::ONE);
        s.ring(Vec3::Z * -0.076, Vec3::Z, 0.13, 0.014, Vec3::ONE);
    });
    // Where things are looked at closely, high over the town.
    make("stage", &|s| {
        s.of(Surface::Tiles).rod(Vec3::Y * -0.16, Vec3::ZERO, 1.35, 1.25, Vec3::new(0.10, 0.11, 0.15));
        s.of(Surface::Sheet).rod(Vec3::Y * -0.5, Vec3::Y * -0.16, 0.7, 1.35, Vec3::new(0.16, 0.16, 0.2));
        s.glow(1.6).ring(Vec3::Y * 0.0, Vec3::Y, 1.12, 0.018, Vec3::new(1.0, 0.45, 0.12)).ring(Vec3::Y * 0.0, Vec3::Y, 0.6, 0.01, Vec3::new(0.25, 0.7, 1.0));
    });
    // Somebody too far away to be looked at: one shape instead of forty.
    make("far one", &|s| {
        s.plain();
        for x in [-0.13, 0.13] {
            s.block(Vec3::new(x, 0.42, 0.0), Vec3::new(0.16, 0.84, 0.2), Vec3::splat(0.35));
        }
        s.block(Vec3::Y * 1.12, Vec3::new(0.52, 0.55, 0.34), Vec3::ONE).block(Vec3::Y * 1.62, Vec3::new(0.42, 0.34, 0.36), Vec3::ONE);
        for x in [-0.35, 0.35] {
            s.block(Vec3::new(x, 1.05, 0.0), Vec3::new(0.14, 0.62, 0.17), Vec3::splat(0.6));
        }
    });
    make("far face", &|s| {
        s.glow(1.6).block(Vec3::new(0.0, 1.64, -0.185), Vec3::new(0.3, 0.14, 0.02), Vec3::ONE);
    });
}

// ---- The city --------------------------------------------------------------------------------------

/// Words made of light, readable from +Z of `at`, centred there.
pub fn sign(s: &mut Sculpt, words: &str, at: Transform, tall: f32, thick: f32, ink: Vec3) {
    let unit = tall / 6.0;
    let wide: f32 = words.chars().map(|c| if c == ' ' { 3.0 } else { strokes::width(c) + 1.6 }).sum::<f32>() - 1.6;
    let mut x = -wide * 0.5;
    for c in words.chars() {
        if c != ' ' && let Some(paths) = strokes::paths(c) {
            for path in paths {
                let p = |v: Vec2| at.transform_point(Vec3::new((x + v.x) * unit, (v.y - 3.0) * unit, 0.0));
                for w in path.windows(2) {
                    s.rod(p(w[0]), p(w[1]), thick, thick, ink);
                }
            }
        }
        x += if c == ' ' { 3.0 } else { strokes::width(c) + 1.6 };
    }
}

