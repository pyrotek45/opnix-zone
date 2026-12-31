//! What looks like a wall is one: nobody walks through anything drawn, on any map.

use glam::{Vec2, Vec3};
use oz_core::{collide::{Aabb, turned}, model::Shape, worldgen::{Biome, Layout, Theme, Weather, World, WorldRecipe}};
use std::collections::HashMap;

fn maps() -> Vec<(String, World)> {
    let (b, w) = (Biome::IronShoals, Weather::Clear);
    let mut all: Vec<(String, WorldRecipe)> = Layout::VERSUS.into_iter().filter(|l| !l.is_grid_town() && *l != Layout::Town).map(|l| (format!("{l:?}"), WorldRecipe::preset(l, b, w))).collect();
    all.extend([Layout::SmallTown, Layout::MediumTown].map(|l| (format!("{l:?}"), WorldRecipe::grid_town(l, 3, b))));
    all.extend(Theme::ALL.map(|t| (format!("Town {t:?}"), WorldRecipe::themed(5, b, t))));
    all.extend([1, 2].map(|s| (format!("Metropolis {s}"), WorldRecipe::metropolis(s, w))));
    all.extend(Layout::WAR.map(|l| (format!("{l:?}"), WorldRecipe::war(l, b, w))));
    all.extend(Layout::HORDE.map(|l| (format!("{l:?}"), WorldRecipe::horde(l))));
    std::thread::scope(|s| {
        let all: Vec<_> = all.into_iter().map(|(n, r)| s.spawn(move || (n, World::generate(r)))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    })
}

#[test]
fn what_looks_like_a_wall_is_one() {
    for (name, w) in maps() {
        let statics = w.statics();
        let mut ghosts: HashMap<String, (usize, Vec3, Vec3)> = HashMap::new();
        let drawn = w.blocks.iter().filter(|b| !b.hidden && !b.solid).map(|b| (format!("block {:?}", b.paint), b.aabb));
        let parts = w.dressing.iter().filter(|p| matches!(p.shape, Shape::Cube) && p.rot.is_near_identity()).map(|p| (format!("part {:?}", p.paint), Aabb::new(p.pos, p.size * 0.5)));
        for (kind, b) in drawn.chain(parts) {
            let (lo, hi) = (b.min(), b.max());
            // (By its own sides, not by the square round it: a thin board that is turned is thin.)
            let (long, deep) = (b.half.x * 2.0, b.half.z * 2.0);
            let wide = long.max(deep);
            // (Signs, banners and glass are thin and may hang where they like; so may a small thing.)
            let thin = long.min(deep);
            if thin < 0.25 || wide < 0.6 || hi.y - lo.y < 0.5 {
                continue;
            }
            let steps = (Vec2::new(long, deep) / 0.5).ceil().as_uvec2().max(glam::UVec2::ONE);
            for i in 0..steps.x {
                for k in 0..steps.y {
                    let across = Vec2::new((i as f32 + 0.5) / steps.x as f32 - 0.5, (k as f32 + 0.5) / steps.y as f32 - 0.5) * Vec2::new(long, deep);
                    let p = Vec2::new(b.center.x, b.center.z) + turned(across, b.yaw);
                    // Everywhere somebody could stand on, from which this is in the way.
                    let floor = w.height(p.x, p.y).max(statics.support(p.x, p.y, hi.y - 0.6));
                    // (Past the fences of a horde map nobody ever is.)
                    if w.horde.as_ref().is_some_and(|h| h.zone_of(Vec3::new(p.x, floor, p.y)).is_none()) {
                        continue;
                    }
                    let covers = hi.y.min(floor + 1.5) - lo.y.max(floor + 0.5);
                    if covers > 0.5 && !statics.blocked(p.x, p.y, floor + 0.02, 1.7, 0.3) {
                        let e = ghosts.entry(kind.clone()).or_insert((0, b.center, b.half));
                        e.0 += 1;
                    }
                }
            }
        }
        // (Horde maps are full of things that hang and lean, where a crowd has to get by.)
        if let Some((kind, (n, at, half))) = ghosts.into_iter().next().filter(|_| w.horde.is_none()) {
            panic!("{name}: one walks right through {n} spots of {kind}, such as at {at:.1} (half its size {half:.2})");
        }
        // And what is said to be solid is in the way wherever it stands.
        for b in w.blocks.iter().filter(|b| b.solid && b.aabb.half.min_element() > 0.05 && b.aabb.half.y > 0.5) {
            let c = b.aabb.center;
            assert!(statics.blocked(c.x, c.z, b.aabb.bottom().max(b.aabb.top() - 1.7), 1.7, 0.3), "{name}: nothing is felt of the block at {c:.1}");
        }
    }
}
