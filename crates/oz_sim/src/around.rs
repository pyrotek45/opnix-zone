//! What stands near a place: things of a map sorted into squares, so that on a map with
//! thousands of doors, cars and crates nobody has to look at all of them.

use bevy::{ecs::{query::QueryFilter, system::SystemParam}, platform::collections::HashMap, prelude::*};
use oz_core::collide::Aabb;

use crate::combat::Solid;

/// Metres along a square.
const CELL: f32 = 8.0;
/// A thing counts as standing this much wider than it does (metres): what drives may be that
/// far on before it is sorted again.
const SLACK: f32 = 2.0;
/// With so few solid things about, looking at all of them is quicker.
const FEW: usize = 96;

fn cell(p: Vec2) -> IVec2 {
    (p / CELL).floor().as_ivec2()
}

/// Things sorted by the squares they stand in.
#[derive(Clone, Debug)]
pub struct Cells<T> {
    squares: HashMap<IVec2, Vec<T>>,
}

impl<T> Default for Cells<T> {
    fn default() -> Self {
        Self { squares: HashMap::default() }
    }
}

impl<T: Copy + PartialEq> Cells<T> {
    /// Puts `thing` in every square between two corners.
    pub fn insert(&mut self, (from, to): (IVec2, IVec2), thing: T) {
        for x in from.x..=to.x {
            for y in from.y..=to.y {
                self.squares.entry(IVec2::new(x, y)).or_default().push(thing);
            }
        }
    }

    fn remove(&mut self, (from, to): (IVec2, IVec2), thing: T) {
        for x in from.x..=to.x {
            for y in from.y..=to.y {
                if let Some(square) = self.squares.get_mut(&IVec2::new(x, y)) {
                    square.retain(|t| *t != thing);
                }
            }
        }
    }

    /// Everything within `reach` of `at`, and some that is a little further off. (What stands in
    /// several squares comes several times.)
    pub fn near(&self, at: Vec2, reach: f32) -> impl Iterator<Item = T> + '_ {
        self.near_in(at, reach).map(|(_, thing)| thing)
    }

    /// The same with the square each was found in.
    fn near_in(&self, at: Vec2, reach: f32) -> impl Iterator<Item = (IVec2, T)> + '_ {
        let (from, to) = (cell(at - reach), cell(at + reach));
        (from.x..=to.x)
            .flat_map(move |x| (from.y..=to.y).filter_map(move |y| self.squares.get_key_value(&IVec2::new(x, y))))
            .flat_map(|(square, things)| things.iter().map(move |t| (*square, *t)))
    }

    /// Everything a ray may touch, nearest squares first, and some that it does not. (What
    /// stands in several squares comes several times.)
    pub fn along(&self, from: Vec2, dir: Vec2, range: f32) -> impl Iterator<Item = T> + '_ {
        // From one side of a square to the next, whichever comes first.
        let mut at = cell(from);
        let ahead = dir.signum().as_ivec2();
        let inverse = Vec2::new(1.0 / dir.x.abs().max(1e-9), 1.0 / dir.y.abs().max(1e-9));
        let side = |p: f32, d: f32, c: i32| if d > 0.0 { (c + 1) as f32 * CELL - p } else { p - c as f32 * CELL };
        let mut next = Vec2::new(side(from.x, dir.x, at.x), side(from.y, dir.y, at.y)) * inverse;
        let mut more = true;
        std::iter::from_fn(move || {
            if !more {
                return None;
            }
            let here = at;
            more = next.min_element() <= range;
            if next.x < next.y {
                at.x += ahead.x;
                next.x += CELL * inverse.x;
            } else {
                at.y += ahead.y;
                next.y += CELL * inverse.y;
            }
            Some(self.squares.get(&here))
        })
        .flatten()
        .flatten()
        .copied()
    }
}

/// The squares a box stands in.
pub fn squares_of(b: &Aabb, slack: f32) -> (IVec2, IVec2) {
    let (sin, cos) = b.yaw.sin_cos();
    let reach = Vec2::new(b.half.x * cos.abs() + b.half.z * sin.abs(), b.half.x * sin.abs() + b.half.z * cos.abs()) + slack;
    (cell(b.center.xz() - reach), cell(b.center.xz() + reach))
}

/// Every [`Solid`] of the match by where it stands. Kept by [`track_solids`].
#[derive(Resource, Default)]
pub struct SolidGrid {
    cells: Cells<Entity>,
    placed: HashMap<Entity, (IVec2, IVec2)>,
}

impl SolidGrid {
    /// The solid things a ray may touch, each once.
    pub fn along(&self, from: Vec3, dir: Vec3, range: f32) -> Vec<Entity> {
        let mut out: Vec<Entity> = self.cells.along(from.xz(), dir.xz(), range + SLACK).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The solid things about a place, each once.
    pub fn near(&self, at: Vec3, reach: f32) -> Vec<Entity> {
        let mut out: Vec<Entity> = self.cells.near(at.xz(), reach).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Every machine, first thing: sorts in what is new or has moved.
pub fn track_solids(mut grid: ResMut<SolidGrid>, moved: Query<(Entity, &Transform, &Solid), Or<(Changed<Transform>, Changed<Solid>)>>, mut gone: RemovedComponents<Solid>, solids: Query<(), With<Solid>>) {
    let grid = &mut *grid;
    for entity in gone.read().filter(|e| !solids.contains(*e)) {
        if let Some(squares) = grid.placed.remove(&entity) {
            grid.cells.remove(squares, entity);
        }
    }
    for (entity, transform, solid) in &moved {
        let squares = squares_of(&solid.aabb(transform), SLACK);
        let before = grid.placed.insert(entity, squares);
        if before != Some(squares) {
            if let Some(before) = before {
                grid.cells.remove(before, entity);
            }
            grid.cells.insert(squares, entity);
        }
    }
}

/// The solid things of a kind, to be asked for by place. Use this and not a bare query for
/// anything a player, bot or shot does.
#[derive(SystemParam)]
pub struct Solids<'w, 's, F: QueryFilter + 'static = ()> {
    grid: Res<'w, SolidGrid>,
    all: Query<'w, 's, (&'static Transform, &'static Solid), F>,
}

impl<F: QueryFilter + 'static> Solids<'_, '_, F> {
    fn few(&self) -> bool {
        self.grid.placed.len() <= FEW
    }

    /// What stands within `reach` of a place, and some that is a little further off.
    pub fn near(&self, at: Vec2, reach: f32) -> impl Iterator<Item = Aabb> + '_ {
        let few = self.few();
        let all = few.then(|| self.all.iter()).into_iter().flatten();
        // (Each once: in the first of the squares asked for that it stands in.)
        let first = cell(at - reach);
        let some = (!few)
            .then(|| self.grid.cells.near_in(at, reach).filter(move |(square, e)| self.grid.placed.get(e).is_some_and(|(from, _)| from.max(first) == *square)).filter_map(|(_, e)| self.all.get(e).ok()))
            .into_iter()
            .flatten();
        all.chain(some).map(|(t, s)| s.aabb(t))
    }

    /// What a ray may touch, and some that it does not.
    pub fn along(&self, from: Vec3, dir: Vec3, range: f32) -> impl Iterator<Item = Aabb> + '_ {
        let few = self.few();
        let all = few.then(|| self.all.iter()).into_iter().flatten();
        let some = (!few).then(|| self.grid.cells.along(from.xz(), dir.xz(), range).filter_map(|e| self.all.get(e).ok())).into_iter().flatten();
        all.chain(some).map(|(t, s)| s.aabb(t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_core::rng::Rng;

    #[test]
    fn squares_miss_nothing_that_is_in_the_way() {
        let mut rng = Rng::new(5);
        let boxes: Vec<Aabb> = (0..600)
            .map(|_| Aabb::new(Vec3::new(rng.range(-200.0, 200.0), 1.0, rng.range(-200.0, 200.0)), Vec3::new(rng.range(0.1, 5.0), 2.0, rng.range(0.1, 9.0))).turned(rng.range(-3.0, 3.0)))
            .collect();
        let mut cells = Cells::default();
        for (i, b) in boxes.iter().enumerate() {
            cells.insert(squares_of(b, 0.0), i);
        }
        let mut found = 0;
        for k in 0..800 {
            let from = Vec3::new(rng.range(-220.0, 220.0), 1.0, rng.range(-220.0, 220.0));
            // (Along the axes as well, where a side is never reached.)
            let dir = if k % 5 == 0 { [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::Y][k / 5 % 5] } else { Vec3::new(rng.range(-1.0, 1.0), rng.range(-0.02, 0.02), rng.range(-1.0, 1.0)).normalize() };
            let range = rng.range(1.0, 300.0);
            let hit: Vec<usize> = cells.along(from.xz(), dir.xz(), range).collect();
            let close: Vec<usize> = cells.near(from.xz(), 3.0).collect();
            for (i, b) in boxes.iter().enumerate() {
                if b.ray(from, dir, range).is_some() {
                    found += 1;
                    assert!(hit.contains(&i), "missed by a ray from {from} along {dir}");
                }
                assert!(!b.touches(from.x, from.z, 3.0 * 0.7) || close.contains(&i), "missed near {from}");
            }
        }
        assert!(found > 500);
    }
}
