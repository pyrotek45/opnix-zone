//! Faces that lie in one plane. Two overlapping faces of different paint at the same depth
//! flicker against each other as the camera moves (z-fighting): neither is in front.
//! [`fights`] finds every such pair in a set of parts, and [`separate`] settles them, by
//! growing the smaller piece (the plate on the casing, the cap on the barrel, the trim on
//! the wall) just far enough that it is drawn in front.
//!
//! Everything drawn goes through here: guns, robots and props when they are baked, and a
//! map's blocks, dressing and props together before they are merged into tiles.

use crate::model::{BlockModel, Part, Shape};
use glam::Vec3;
use std::collections::{HashMap, HashSet};

/// How far apart faces of a hand-held model are kept (metres): enough for the depth buffer
/// at arm's length and across a street, too little to see.
pub const MODEL_GAP: f32 = 0.0004;
/// The same for a map, seen from much further away.
pub const WORLD_GAP: f32 = 0.0012;

/// What a depth may be off by for how big a number it is.
const ROUNDING: f32 = 2.5e-7;

/// Overlaps narrower than this do not show.
const SLIVER: f32 = 0.0008;

/// A flat side of a part.
#[derive(Clone, Copy)]
struct Face {
    part: u32,
    /// Local axis it faces along, and which way.
    axis: u8,
    out: f32,
    normal: Vec3,
    /// Distance of its plane from the origin along the normal.
    depth: f32,
    center: Vec3,
    sides: [Vec3; 2],
    half: [f32; 2],
}

fn faces_of(index: usize, part: &Part, out: &mut Vec<Face>) {
    let axes: &[(u8, f32)] = match part.shape {
        Shape::Cube => &[(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0)],
        Shape::Cylinder => &[(1, 1.0), (1, -1.0)],
        Shape::Cone => &[(1, -1.0)],
        Shape::Shard => &[],
    };
    for &(axis, sign) in axes {
        let (a, u, v) = (axis as usize, (axis as usize + 1) % 3, (axis as usize + 2) % 3);
        let unit = |i: usize| {
            let mut e = Vec3::ZERO;
            e[i] = 1.0;
            part.rot * e
        };
        let normal = unit(a) * sign;
        let center = part.pos + normal * part.size[a] * 0.5;
        // A round cap covers about this much of its square.
        let round = if part.shape == Shape::Cube { 0.5 } else { 0.44 };
        out.push(Face { part: index as u32, axis, out: sign, normal, depth: center.dot(normal), center, sides: [unit(u), unit(v)], half: [part.size[u] * round, part.size[v] * round] });
    }
}

fn overlap(a: &Face, b: &Face) -> bool {
    let between = b.center - a.center;
    // Separating axes: the sides of both rectangles.
    [a.sides[0], a.sides[1], b.sides[0], b.sides[1]].into_iter().all(|axis| {
        let reach = |f: &Face| f.sides[0].dot(axis).abs() * f.half[0] + f.sides[1].dot(axis).abs() * f.half[1];
        between.dot(axis).abs() < reach(a) + reach(b) - SLIVER
    })
}

/// Pairs of overlapping faces, of different paint and facing the same way, whose planes are
/// closer than `gap`. With `moved`, only the pairs one of those parts is in.
fn clashes(parts: &[Part], gap: f32, moved: Option<&[bool]>) -> Vec<(Face, Face)> {
    let mut faces = Vec::with_capacity(parts.len() * 6);
    for (i, part) in parts.iter().enumerate() {
        faces_of(i, part, &mut faces);
    }
    let stirred = |f: &Face| moved.is_none_or(|m| m[f.part as usize]);
    // Only faces turned the same way at nearly the same depth can meet: sort them into bins
    // two gaps deep, and big sets by place too.
    let deep = gap * 2.0;
    let key = |f: &Face| {
        let n = (f.normal * 256.0).round();
        (n.x as i32, n.y as i32, n.z as i32)
    };
    let bin = |f: &Face| (key(f), (f.depth / deep).floor() as i64);
    // Where a moved part has a face, or could meet one.
    let near: Option<HashSet<((i32, i32, i32), i64)>> = moved.map(|_| faces.iter().filter(|f| stirred(f)).flat_map(|f| { let (n, d) = bin(f); [(n, d - 1), (n, d), (n, d + 1)] }).collect());
    let mut bins: HashMap<((i32, i32, i32), i64), Vec<u32>> = HashMap::with_capacity(if moved.is_some() { 0 } else { faces.len() });
    for (i, f) in faces.iter().enumerate() {
        let at = bin(f);
        if near.as_ref().is_none_or(|n| n.contains(&at)) {
            bins.entry(at).or_default().push(i as u32);
        }
    }
    let check = |out: &mut Vec<(Face, Face)>, a: u32, b: u32| {
        let (a, b) = (&faces[a as usize], &faces[b as usize]);
        if a.part != b.part
            && (stirred(a) || stirred(b))
            && parts[a.part as usize].paint != parts[b.part as usize].paint
            && (a.depth - b.depth).abs() < gap * 0.98
            && overlap(a, b)
        {
            out.push((*a, *b));
        }
    };
    let mut order: Vec<_> = bins.keys().copied().collect();
    order.sort_unstable();
    let sweep = |out: &mut Vec<(Face, Face)>, (n, d): ((i32, i32, i32), i64)| {
        let mut here: Vec<(f32, f32, u32, bool)> = Vec::new();
        for (bin, mine) in [(d, true), (d + 1, false)] {
            for i in bins.get(&(n, bin)).into_iter().flatten() {
                // Sweep along whichever way the plane does not face.
                let f = &faces[*i as usize];
                let across = if f.normal.x.abs() < 0.7 { Vec3::X } else { Vec3::Z };
                let reach = f.sides[0].dot(across).abs() * f.half[0] + f.sides[1].dot(across).abs() * f.half[1];
                let at = f.center.dot(across);
                here.push((at - reach, at + reach, *i, mine));
            }
        }
        here.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        for (k, a) in here.iter().enumerate() {
            for b in here[k + 1..].iter().take_while(|b| b.0 < a.1) {
                if a.3 || b.3 {
                    check(out, a.2, b.2);
                }
            }
        }
    };
    // Small sets on the spot; a map's on every core, in the same order either way.
    let hands = if order.len() > 20_000 || parts.len() > 20_000 && moved.is_none() { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8) } else { 1 };
    if hands == 1 {
        let mut out = Vec::new();
        order.into_iter().for_each(|at| sweep(&mut out, at));
        return out;
    }
    // Neighbouring planes cost alike (all the ground is in a few of them), so they are dealt
    // out in small hands rather than one long run each.
    let deals: Vec<&[_]> = order.chunks(64).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut found: Vec<(usize, Vec<(Face, Face)>)> = std::thread::scope(|s| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(deal) = deals.get(i) else { return mine };
                let mut out = Vec::new();
                deal.iter().for_each(|at| sweep(&mut out, *at));
                mine.push((i, out));
            }
        };
        let threads: Vec<_> = (0..hands).map(|_| s.spawn(work)).collect();
        threads.into_iter().flat_map(|t| t.join().expect("no sweep panics")).collect()
    });
    found.sort_by_key(|(i, _)| *i);
    found.into_iter().flat_map(|(_, out)| out).collect()
}

/// Every pair of parts with faces that would flicker against each other.
pub fn fights(parts: &[Part], gap: f32) -> Vec<(usize, usize)> {
    clashes(parts, gap, None).into_iter().map(|(a, b)| (a.part as usize, b.part as usize)).collect()
}

/// Moves faces that share a plane `gap` apart: the smaller of the two comes forward.
pub fn separate(parts: &mut [Part], gap: f32) {
    // A stack of plates settles one layer at a time.
    // After the first round only what moved can have come into a new plane.
    let mut moved: Option<Vec<bool>> = None;
    for _ in 0..24 {
        let mut found = clashes(parts, gap, moved.as_deref());
        if found.is_empty() {
            return;
        }
        let area = |f: &Face| f.half[0] * f.half[1];
        for (a, b) in &mut found {
            if area(b) > area(a) || (area(b) == area(a) && b.part < a.part) {
                std::mem::swap(a, b);
            }
        }
        // The smaller, second face goes forward of the larger; each face once a round, by
        // the most anything asks of it.
        let mut wanted: HashMap<(u32, u8, bool), (f32, Face)> = HashMap::new();
        for (under, over) in &found {
            // (A little more far from the middle of a map, where a position is only so exact.)
            let step = under.depth + gap + under.depth.abs() * ROUNDING - over.depth;
            let slot = wanted.entry((over.part, over.axis, over.out > 0.0)).or_insert((0.0, *over));
            slot.0 = slot.0.max(step);
        }
        let mut stirred = vec![false; parts.len()];
        for (step, face) in wanted.into_values() {
            stirred[face.part as usize] = true;
            let part = &mut parts[face.part as usize];
            part.pos += face.normal * step * 0.5;
            part.size[face.axis as usize] += step;
        }
        moved = Some(stirred);
    }
}

/// A model ready to be drawn: no two faces of different paint in one plane.
pub fn settled(model: &BlockModel) -> Vec<Part> {
    let mut parts = model.parts.clone();
    separate(&mut parts, MODEL_GAP);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Paint;

    #[test]
    fn plates_caps_and_stacks_come_apart() {
        let model = BlockModel::new()
            .cube(Paint::Dark, [0.0, 0.0, 0.0], [0.1, 0.1, 0.1])
            // A plate sunk flush into the front, another across both, and a round cap turned
            // to face the same way.
            .cube(Paint::Gold, [0.0, 0.0, -0.045], [0.06, 0.06, 0.01])
            .cube(Paint::Teal, [0.02, 0.0, -0.045], [0.04, 0.02, 0.01])
            .cylinder(Paint::Metal, [0.0, 0.0, -0.04], [0.03, 0.02, 0.03])
            .rotated([90.0, 0.0, 0.0])
            // Off to the side: nothing to settle.
            .cube(Paint::Red, [0.3, 0.0, 0.0], [0.1, 0.1, 0.1]);
        assert!(fights(&model.parts, MODEL_GAP).len() >= 4);
        let parts = settled(&model);
        assert!(fights(&parts, MODEL_GAP).is_empty());
        for (a, b) in model.parts.iter().zip(&parts) {
            assert!(a.pos.distance(b.pos) < 0.003 && (a.size - b.size).length() < 0.005);
        }
        assert!(model.parts[4].pos == parts[4].pos && model.parts[4].size == parts[4].size);
    }

    /// Every gun with every part it takes.
    #[test]
    fn no_gun_flickers() {
        let table = crate::arsenal::standard_attachments();
        for gun in crate::kit::standard_guns() {
            for slot in 0..crate::arsenal::SLOT_COUNT {
                for (variant, ..) in crate::arsenal::options(&gun, &table, slot) {
                    let mut parts = gun.defaults;
                    parts[slot] = variant as u8;
                    let left = fights(&settled(&crate::arsenal::assemble(&gun, &parts)), MODEL_GAP);
                    assert!(left.is_empty(), "{} {parts:?}: {left:?}", gun.name);
                }
            }
        }
    }

    /// Every map: its blocks and dressing, as drawn.
    #[test]
    fn no_map_flickers() {
        use crate::worldgen::{Biome, Layout, Weather, World, WorldRecipe};
        let mut maps: Vec<WorldRecipe> = Layout::VERSUS.into_iter().map(|l| WorldRecipe::preset(l, Biome::IronShoals, Weather::Clear)).collect();
        maps.extend(Layout::HORDE.into_iter().map(WorldRecipe::horde));
        maps.extend(Layout::EXTRACT.into_iter().map(|l| WorldRecipe::extraction(l, 5, Weather::Clear)));
        maps.extend((1..5).map(|seed| WorldRecipe::town(seed, Biome::IronShoals)));
        maps.extend(Layout::WAR.into_iter().map(|l| WorldRecipe::war(l, Biome::IronShoals, Weather::Clear)));
        for recipe in maps {
            let layout = recipe.layout;
            let world = World::generate(recipe);
            let clock = std::time::Instant::now();
            let drawn = world.drawn();
            let took = clock.elapsed();
            let left = fights(drawn, WORLD_GAP);
            println!("{layout:?}: {} parts settled in {took:.1?}", drawn.len());
            assert!(left.is_empty(), "{layout:?}: {} left, e.g. {:?}", left.len(), left.first().map(|(a, b)| (drawn[*a], drawn[*b])));
        }
    }
}
