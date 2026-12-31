//! A battlefield from straight above, for the lobby and for telling the maps apart: drawn from
//! the lie of the land alone, without building anything.

use super::*;
use crate::worldgen::{WATER_LEVEL, WorldRecipe};

/// How light falls on it: from the north-west, and how much of it is lost in the shade.
const SUN: Vec3 = Vec3::new(-0.55, 0.62, -0.55);

fn recipe(layout: Layout) -> WorldRecipe {
    use crate::worldgen::{Biome, Weather};
    let of = if layout.is_wild() { WorldRecipe::preset } else { WorldRecipe::war };
    of(layout, Biome::IronShoals, Weather::Clear)
}

/// `size` by `size` dots (sRGB, row by row from the north) of one of the [`Layout::WAR`] or [`Layout::WILD`] maps.
pub fn picture(layout: Layout, size: usize) -> Vec<[u8; 3]> {
    let recipe = recipe(layout);
    view(layout, Vec2::ZERO, recipe.half_extent, size)
}

/// The same of the part of it that lies up to `half` metres from `middle`.
pub fn view(layout: Layout, middle: Vec2, half: f32, size: usize) -> Vec<[u8; 3]> {
    let recipe = recipe(layout);
    let (look, g) = (recipe.biome.look(), land(layout));
    let spot = move |x: usize, z: usize| middle - half + (Vec2::new(x as f32, z as f32) + 0.5) * (2.0 * half / size as f32);
    let step = 2.0 * half / size as f32;
    let lit = SUN.normalize();
    let sea = Vec3::from(look.water).powf(1.0 / 2.2);
    let dots = |z: usize| (0..size).map(move |x| {
        let p = spot(x, z);
        let e = (step * 0.5).max(2.0);
        let at = |x: f32, z: f32| height(layout, p.x + x, p.y + z);
        let y = at(0.0, 0.0);
        let normal = Vec3::new(at(-e, 0.0) - at(e, 0.0), 2.0 * e, at(0.0, -e) - at(0.0, e)).normalize();
        let (melt, _) = (g.lava)(p);
        let mut c = Vec3::from(color(layout, p, y, normal.y, WATER_LEVEL));
        if let Some((d, _, w)) = g.lane(p)
            && d < (w * 0.5).max(step * 0.55)
        {
            c = c.lerp(Vec3::splat(0.36), 0.75);
        }
        let shade = 0.55 + 0.85 * (normal.dot(lit) - lit.y + 0.42).max(0.0);
        c = c * shade + Vec3::splat((y * 0.0011).clamp(0.0, 0.1));
        if melt < 0.0 {
            c = Vec3::new(1.0, 0.42, 0.10);
        } else if y < WATER_LEVEL {
            let deep = ((WATER_LEVEL - y) / 7.0).clamp(0.0, 1.0);
            // (Pale over sand, dark over the deep.)
            let shallow = (sea * 1.5).lerp(Vec3::new(0.25, 0.72, 0.74), 0.4);
            c = c.lerp(shallow.lerp(sea, deep.sqrt()), 0.6 + 0.25 * deep.sqrt()) * (1.0 - 0.45 * deep);
        }
        c.clamp(Vec3::ZERO, Vec3::ONE)
    });
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
    let share = size.div_ceil(hands);
    let mut all: Vec<Vec3> = std::thread::scope(|scope| {
        let parts: Vec<_> = (0..hands).map(|h| scope.spawn(move || (h * share..((h + 1) * share).min(size)).flat_map(dots).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).collect()
    });
    all.resize(size * size, Vec3::ZERO);
    // The roofs of its towns.
    if theatre::design(layout).is_some() {
        for (l, roof) in theatre::roofs(layout) {
            let reach = l.half.length();
            let cell = |v: f32| (((v + half) / step).max(0.0) as usize).min(size - 1);
            let (lo, hi) = (l.at - middle - reach, l.at - middle + reach);
            for z in cell(lo.y)..=cell(hi.y) {
                for x in cell(lo.x)..=cell(hi.x) {
                    let p = spot(x, z);
                    if l.outside(p) < step * 0.4 {
                        all[z * size + x] = roof;
                    }
                }
            }
        }
    }
    all.into_iter().map(|c| (c * 255.0).to_array().map(|v| v as u8)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shrunk to the size of a stamp, no country looks like another.
    #[test]
    fn every_map_is_known_by_its_stamp() {
        const STAMP: usize = 24;
        let stamps: Vec<(Layout, Vec<[u8; 3]>)> = Layout::WAR.into_iter().chain(Layout::WILD).chain(Layout::ROAM).map(|l| (l, picture(l, STAMP))).collect();
        for (i, (a, one)) in stamps.iter().enumerate() {
            for (b, other) in stamps[i + 1..].iter().filter(|(b, _)| b.is_wild() == a.is_wild()) {
                let apart = one.iter().zip(other).map(|(p, q)| (0..3).map(|k| (f32::from(p[k]) - f32::from(q[k])).powi(2)).sum::<f32>().sqrt()).sum::<f32>() / one.len() as f32;
                assert!(apart > 38.0, "{a:?} and {b:?} are {apart} apart");
            }
        }
    }
}
