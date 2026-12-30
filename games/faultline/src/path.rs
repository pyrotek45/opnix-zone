//! Finding the way. For every place somebody wants to go there is a field that says, from each
//! tile, how far it still is; everyone going there shares it. Walkers look ahead along it and cut
//! the corners, so nobody moves like on a chessboard. The same on every machine: only sums,
//! products and roots.

use crate::land::Lay;
use glam::{IVec2, Vec2};
use std::collections::HashMap;

const FAR: u16 = u16::MAX;
/// Fields kept; the oldest go first. Which are kept never changes what comes out.
const KEPT: usize = 160;

struct Field {
    far: Vec<u16>,
    used: u32,
    version: u32,
}

/// What stands in the way right now, and the fields made so far.
#[derive(Default)]
pub struct Paths {
    wide: i32,
    tall: i32,
    pub hard: Vec<bool>,
    /// Buildings and ore on each tile.
    pub held: Vec<u8>,
    version: u32,
    fields: HashMap<(i16, i16, u8), Field>,
    clock: u32,
    /// Fields worked out so far, for those who watch the cost.
    pub made: u32,
}

/// The eight ways to go, straight ones first.
const WAYS: [(i32, i32, u16); 8] = [(1, 0, 5), (0, 1, 5), (-1, 0, 5), (0, -1, 5), (1, 1, 7), (-1, 1, 7), (-1, -1, 7), (1, -1, 7)];

impl Paths {
    pub fn new(lay: &Lay) -> Self {
        Self { wide: lay.wide as i32, tall: lay.tall as i32, hard: lay.hard.clone(), held: vec![0; lay.hard.len()], ..Default::default() }
    }

    /// The same ground and the same things on it, with no ways found yet.
    pub fn like(&self) -> Self {
        Self { wide: self.wide, tall: self.tall, hard: self.hard.clone(), held: self.held.clone(), ..Default::default() }
    }

    pub fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.wide && y < self.tall).then(|| (y * self.wide + x) as usize)
    }
    pub fn free(&self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some_and(|i| !self.hard[i] && self.held[i] == 0)
    }
    pub fn free_at(&self, p: Vec2) -> bool {
        self.free(p.x.floor() as i32, p.y.floor() as i32)
    }

    /// A square of tiles is taken or given back.
    pub fn hold(&mut self, from: IVec2, size: u8, taken: bool) {
        for y in from.y..from.y + size as i32 {
            for x in from.x..from.x + size as i32 {
                if let Some(i) = self.index(x, y) {
                    self.held[i] = if taken { self.held[i].saturating_add(1) } else { self.held[i].saturating_sub(1) };
                }
            }
        }
        self.version += 1;
    }

    /// The nearest free place to a point, itself if it is free.
    pub fn nearest(&self, p: Vec2) -> Vec2 {
        if self.free_at(p) {
            return p;
        }
        let c = IVec2::new(p.x.floor() as i32, p.y.floor() as i32);
        let mut best: Option<(f32, Vec2)> = None;
        for r in 1i32..24 {
            for y in -r..=r {
                for x in -r..=r {
                    if x.abs().max(y.abs()) == r && self.free(c.x + x, c.y + y) {
                        let q = Vec2::new((c.x + x) as f32 + 0.5, (c.y + y) as f32 + 0.5);
                        let d = q.distance_squared(p);
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, q));
                        }
                    }
                }
            }
            if let Some((_, q)) = best {
                return q;
            }
        }
        p
    }

    /// Whether someone this wide can go straight from one point to the other.
    pub fn clear(&self, a: Vec2, b: Vec2, wide: f32) -> bool {
        let way = b - a;
        let long = way.length();
        if long < 1e-3 {
            return true;
        }
        let side = Vec2::new(-way.y, way.x) / long * wide;
        let n = (long / 0.3) as i32 + 1;
        (1..=n).all(|i| {
            let p = a + way * (i as f32 / n as f32);
            self.free_at(p + side) && self.free_at(p - side)
        })
    }

    fn field(&mut self, from: IVec2, size: u8) -> &Field {
        let key = (from.x as i16, from.y as i16, size);
        self.clock += 1;
        let (clock, version) = (self.clock, self.version);
        if self.fields.get(&key).is_none_or(|f| f.version != version) {
            if self.fields.len() >= KEPT && let Some(old) = self.fields.iter().min_by_key(|(k, f)| (f.used, **k)).map(|(k, _)| *k) {
                self.fields.remove(&old);
            }
            let far = self.flood(from, size);
            self.made += 1;
            self.fields.insert(key, Field { far, used: clock, version });
        }
        let field = self.fields.entry(key).or_insert_with(|| Field { far: Vec::new(), used: 0, version });
        field.used = clock;
        field
    }

    /// How far every tile is from this square, walking.
    fn flood(&self, from: IVec2, size: u8) -> Vec<u16> {
        let mut far = vec![FAR; self.hard.len()];
        /// Steps cost at most 9, so ten heaps, one for each distance, are enough.
        const HEAPS: usize = 10;
        let mut heaps: [Vec<u32>; HEAPS] = Default::default();
        let mut waiting = 0;
        for y in from.y..from.y + size.max(1) as i32 {
            for x in from.x..from.x + size.max(1) as i32 {
                if let Some(i) = self.index(x, y) {
                    far[i] = 0;
                    heaps[0].push(i as u32);
                    waiting += 1;
                }
            }
        }
        let mut now = 0u16;
        while waiting > 0 {
            let heap = std::mem::take(&mut heaps[now as usize % HEAPS]);
            waiting -= heap.len();
            for i in heap {
                let i = i as usize;
                if far[i] != now {
                    continue;
                }
                let (x, y) = (i as i32 % self.wide, i as i32 / self.wide);
                for (dx, dy, cost) in WAYS {
                    if !self.free(x + dx, y + dy) || dx != 0 && dy != 0 && (!self.free(x + dx, y) || !self.free(x, y + dy)) {
                        continue;
                    }
                    let j = ((y + dy) * self.wide + x + dx) as usize;
                    // (Keeping off the walls is worth a little.)
                    let near = WAYS[..4].iter().any(|(wx, wy, _)| !self.free(x + dx + wx, y + dy + wy));
                    let d = now.saturating_add(cost).saturating_add(near as u16 * 2).min(FAR - 1);
                    if d < far[j] {
                        far[j] = d;
                        heaps[d as usize % HEAPS].push(j as u32);
                        waiting += 1;
                    }
                }
            }
            if now > FAR - 20 {
                break;
            }
            now += 1;
        }
        far
    }

    /// Where to walk to next, on the way from `at` to a square of tiles (or a point: size 1).
    pub fn next(&mut self, at: Vec2, goal: Vec2, from: IVec2, size: u8, wide: f32) -> Vec2 {
        if size <= 1 && self.clear(at, goal, wide) {
            return goal;
        }
        let here = IVec2::new(at.x.floor() as i32, at.y.floor() as i32);
        let Some(mut i) = self.index(here.x, here.y) else { return goal };
        let across = self.wide;
        // The way ahead, tile by tile.
        let mut ahead = [Vec2::ZERO; 12];
        let mut n = 0;
        self.field(from, size);
        let Some(field) = self.fields.get(&(from.x as i16, from.y as i16, size)) else { return goal };
        while n < ahead.len() && field.far[i] != 0 {
            let (x, y) = (i as i32 % across, i as i32 / across);
            let mut best = (field.far[i], i);
            for (dx, dy, _) in WAYS {
                if dx != 0 && dy != 0 && (!self.free(x + dx, y) || !self.free(x, y + dy)) {
                    continue;
                }
                if let Some(j) = self.index(x + dx, y + dy)
                    && field.far[j] < best.0
                {
                    best = (field.far[j], j);
                }
            }
            if best.1 == i {
                break;
            }
            i = best.1;
            ahead[n] = Vec2::new((i as i32 % across) as f32 + 0.5, (i as i32 / across) as f32 + 0.5);
            n += 1;
        }
        if n == 0 {
            return goal;
        }
        // As far along it as can be walked straight.
        for k in [n, n * 3 / 4, n / 2, n / 4] {
            if k > 1 && self.clear(at, ahead[k - 1], wide) {
                return ahead[k - 1];
            }
        }
        ahead[0]
    }

    /// How long the way is, in tiles; nothing if there is none.
    pub fn length(&mut self, at: Vec2, goal: Vec2) -> Option<f32> {
        let i = self.index(at.x.floor() as i32, at.y.floor() as i32)?;
        let g = IVec2::new(goal.x.floor() as i32, goal.y.floor() as i32);
        let d = self.field(g, 1).far[i];
        (d != FAR).then_some(d as f32 / 5.0)
    }

    /// Pushes a round thing out of walls.
    pub fn push_out(&self, p: Vec2, r: f32) -> Vec2 {
        let mut p = p;
        let c = IVec2::new(p.x.floor() as i32, p.y.floor() as i32);
        if !self.free(c.x, c.y) {
            let to = self.nearest(p);
            let way = to - p;
            let d = way.length();
            return if d > 0.25 { p + way / d * 0.25 } else { to };
        }
        for (dx, dy, _) in WAYS {
            let (x, y) = (c.x + dx, c.y + dy);
            if self.free(x, y) {
                continue;
            }
            let near = p.clamp(Vec2::new(x as f32, y as f32), Vec2::new(x as f32 + 1.0, y as f32 + 1.0));
            let off = p - near;
            let d = off.length();
            if d < r && d > 1e-4 {
                p = near + off / d * r;
            }
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::{Land, Lay};

    #[test]
    fn it_walks_around_a_wall_and_not_through_it() {
        let mut land = Land::blank(64, 64);
        for y in 5..64 {
            land.level[y * 64 + 32] = 0;
        }
        let lay = Lay::of(&land);
        let mut paths = Paths::new(&lay);
        let (mut at, goal) = (Vec2::new(20.5, 50.5), Vec2::new(50.5, 50.5));
        let mut walked = 0.0;
        for _ in 0..4000 {
            let next = paths.next(at, goal, goal.floor().as_ivec2(), 1, 0.3);
            let step = (next - at).clamp_length_max(0.15);
            walked += step.length();
            at = paths.push_out(at + step, 0.4);
            assert!(paths.free_at(at));
            if at.distance(goal) < 0.2 {
                break;
            }
        }
        assert!(at.distance(goal) < 0.3, "stuck at {at}");
        assert!(walked < 105.0, "a long way round: {walked}");
        assert!(paths.made == 1);
    }
}
