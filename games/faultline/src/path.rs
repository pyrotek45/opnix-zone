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
    /// (With a border of one tile around the map, like `Paths::open`.)
    far: Vec<u16>,
    /// Tiles still to look at, by how far they are, and how far has been looked at so far.
    heaps: [Vec<u32>; HEAPS],
    waiting: usize,
    now: u16,
    used: u32,
    version: u32,
}

/// Steps cost at most 9, so ten heaps, one for each distance, are enough.
const HEAPS: usize = 10;

/// What stands in the way right now, and the fields made so far.
#[derive(Default)]
pub struct Paths {
    wide: i32,
    tall: i32,
    pub hard: Vec<bool>,
    /// Buildings and ore on each tile.
    pub held: Vec<u8>,
    /// For each tile, with a border of one around all of them: 0 if nobody can go there, 1 if they
    /// can, 3 next to a wall (two dearer).
    open: Vec<u8>,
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
        Self { wide: lay.wide as i32, tall: lay.tall as i32, hard: lay.hard.clone(), held: vec![0; lay.hard.len()], ..Default::default() }.surveyed()
    }

    /// The same ground and the same things on it, with no ways found yet.
    pub fn like(&self) -> Self {
        Self { wide: self.wide, tall: self.tall, hard: self.hard.clone(), held: self.held.clone(), ..Default::default() }.surveyed()
    }

    fn surveyed(mut self) -> Self {
        self.open = vec![0; ((self.wide + 2) * (self.tall + 2)) as usize];
        self.survey(IVec2::ZERO, IVec2::new(self.wide, self.tall));
        self
    }
    /// Looks again at where one can go, from one corner to the other.
    fn survey(&mut self, from: IVec2, to: IVec2) {
        for y in from.y.max(0)..to.y.min(self.tall) {
            for x in from.x.max(0)..to.x.min(self.wide) {
                let near = WAYS[..4].iter().any(|(wx, wy, _)| !self.free(x + wx, y + wy));
                let i = self.inner(x, y);
                self.open[i] = if !self.free(x, y) { 0 } else if near { 3 } else { 1 };
            }
        }
    }
    /// Where a tile is among those with a border.
    fn inner(&self, x: i32, y: i32) -> usize {
        ((y + 1) * (self.wide + 2) + x + 1) as usize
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
        let all = IVec2::splat(size as i32 + 1);
        self.survey(from - 1, from + all);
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

    /// The field around a square, worked out at least as far as to the one who asks.
    fn field(&mut self, from: IVec2, size: u8, asker: usize) -> &Field {
        let key = (from.x as i16, from.y as i16, size);
        self.clock += 1;
        let (clock, version) = (self.clock, self.version);
        let mut field = match self.fields.remove(&key) {
            Some(f) if f.version == version => f,
            _ => {
                if self.fields.len() >= KEPT && let Some(old) = self.fields.iter().min_by_key(|(k, f)| (f.used, **k)).map(|(k, _)| *k) {
                    self.fields.remove(&old);
                }
                self.made += 1;
                self.sown(from, size)
            }
        };
        self.flood(&mut field, asker);
        field.used = clock;
        self.fields.entry(key).insert_entry(field).into_mut()
    }

    /// A field of which only the square itself is known.
    fn sown(&self, from: IVec2, size: u8) -> Field {
        let mut field = Field { far: vec![FAR; self.open.len()], heaps: Default::default(), waiting: 0, now: 0, used: 0, version: self.version };
        for y in from.y..from.y + size.max(1) as i32 {
            for x in from.x..from.x + size.max(1) as i32 {
                if self.index(x, y).is_some() {
                    let i = self.inner(x, y);
                    field.far[i] = 0;
                    field.heaps[0].push(i as u32);
                    field.waiting += 1;
                }
            }
        }
        field
    }

    /// Works out how far tiles are from the square, walking, until that is certain for the one who
    /// asks. (Then it is certain for all that are nearer, too, and nobody looks at others.)
    fn flood(&self, field: &mut Field, asker: usize) {
        let row = self.wide as isize + 2;
        let ways = WAYS.map(|(dx, dy, cost)| (dx as isize, dy as isize * row, cost));
        let open = &self.open;
        while field.waiting > 0 && field.far[asker] >= field.now && field.now <= FAR - 20 {
            let now = field.now;
            let mut heap = std::mem::take(&mut field.heaps[now as usize % HEAPS]);
            field.waiting -= heap.len();
            for i in heap.drain(..) {
                let i = i as usize;
                if field.far[i] != now {
                    continue;
                }
                // (Whoever begins in a building at the border has no tiles beyond it.)
                let at = |by: isize| i.wrapping_add_signed(by);
                for (dx, dy, cost) in ways {
                    let j = at(dx + dy);
                    let ground = open[j];
                    if ground == 0 || dx != 0 && dy != 0 && (open[at(dx)] == 0 || open[at(dy)] == 0) {
                        continue;
                    }
                    let d = now + cost + ground as u16 - 1;
                    if d < field.far[j] {
                        field.far[j] = d;
                        field.heaps[d as usize % HEAPS].push(j as u32);
                        field.waiting += 1;
                    }
                }
            }
            // (Its room is used again.)
            field.heaps[now as usize % HEAPS] = heap;
            field.now += 1;
        }
    }

    /// Where to walk to next, on the way from `at` to a square of tiles (or a point: size 1).
    pub fn next(&mut self, at: Vec2, goal: Vec2, from: IVec2, size: u8, wide: f32) -> Vec2 {
        if size <= 1 && self.clear(at, goal, wide) {
            return goal;
        }
        let here = IVec2::new(at.x.floor() as i32, at.y.floor() as i32);
        if self.index(here.x, here.y).is_none() {
            return goal;
        }
        let mut i = self.inner(here.x, here.y);
        let row = self.wide + 2;
        // The way ahead, tile by tile.
        let mut ahead = [Vec2::ZERO; 12];
        let mut n = 0;
        self.field(from, size, i);
        let Some(field) = self.fields.get(&(from.x as i16, from.y as i16, size)) else { return goal };
        while n < ahead.len() && field.far[i] != 0 {
            let at = |by: i32| i.wrapping_add_signed(by as isize);
            let mut best = (field.far[i], i);
            for (dx, dy, _) in WAYS {
                if dx != 0 && dy != 0 && (self.open[at(dx)] == 0 || self.open[at(dy * row)] == 0) {
                    continue;
                }
                let j = at(dx + dy * row);
                if field.far[j] < best.0 {
                    best = (field.far[j], j);
                }
            }
            if best.1 == i {
                break;
            }
            i = best.1;
            ahead[n] = Vec2::new((i as i32 % row) as f32 - 0.5, (i as i32 / row) as f32 - 0.5);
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
        let here = IVec2::new(at.x.floor() as i32, at.y.floor() as i32);
        self.index(here.x, here.y)?;
        let i = self.inner(here.x, here.y);
        let g = IVec2::new(goal.x.floor() as i32, goal.y.floor() as i32);
        let d = self.field(g, 1, i).far[i];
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
