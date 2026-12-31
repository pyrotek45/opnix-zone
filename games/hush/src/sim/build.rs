//! Digs a floor. The shape comes from its region; then the same careful hand adds what
//! every floor needs, always off to the side of what is already joined up, so that whatever
//! is locked, hidden or shut can never cut anything else off.

mod arena;

use super::map::{AROUND, CELL, Floor, Placed, Prop, Snare, Tile, toward};
use crate::data::{
    events::EVENTS,
    foes::{Able, Kind},
    leaves,
    quests::Goal,
    regions::{self, Layout, REGIONS, WANDERERS},
    riddles::RIDDLES,
    story::Who,
};
use crate::sim::save::Save;
use glam::{IVec2, Vec2};
use oz_core::{noise, rng::Rng};

struct Dig {
    w: i32,
    h: i32,
    tiles: Vec<Tile>,
    rng: Rng,
}

type Rect = (IVec2, IVec2);

fn v(x: i32, y: i32) -> IVec2 {
    IVec2::new(x, y)
}

impl Dig {
    fn new(size: i32, rng: Rng, fill: Tile) -> Self {
        Self { w: size, h: size, tiles: vec![fill; (size * size) as usize], rng }
    }
    fn get(&self, c: IVec2) -> Tile {
        if c.x >= 0 && c.y >= 0 && c.x < self.w && c.y < self.h { self.tiles[(c.y * self.w + c.x) as usize] } else { Tile::Rock }
    }
    fn set(&mut self, c: IVec2, tile: Tile) {
        // The outermost ring is never dug.
        if c.x > 0 && c.y > 0 && c.x < self.w - 1 && c.y < self.h - 1 {
            self.tiles[(c.y * self.w + c.x) as usize] = tile;
        }
    }
    fn fill(&mut self, (at, size): Rect, tile: Tile) {
        for y in 0..size.y {
            for x in 0..size.x {
                self.set(at + v(x, y), tile);
            }
        }
    }
    fn int(&mut self, low: i32, high: i32) -> i32 {
        low + self.rng.below((high - low + 1).max(1) as usize) as i32
    }

    /// A way so many cells wide from one place to another, with one bend.
    fn way(&mut self, a: IVec2, b: IVec2, wide: i32, tile: Tile) {
        let bend = if self.rng.chance(0.5) { v(b.x, a.y) } else { v(a.x, b.y) };
        for (from, to) in [(a, bend), (bend, b)] {
            let low = from.min(to) - IVec2::splat((wide - 1) / 2);
            let size = (from - to).abs() + IVec2::splat(wide);
            for y in 0..size.y {
                for x in 0..size.x {
                    let c = low + v(x, y);
                    if !self.get(c).walks() {
                        self.set(c, tile);
                    }
                }
            }
        }
    }

    /// Rooms that do not touch.
    fn rooms(&mut self, area: Rect, tries: usize, small: i32, large: i32, gap: i32) -> Vec<Rect> {
        let mut rooms: Vec<Rect> = Vec::new();
        for _ in 0..tries {
            let size = v(self.int(small, large), self.int(small, large));
            let room = area.1 - size;
            if room.min_element() < 1 {
                continue;
            }
            let at = area.0 + v(self.int(0, room.x), self.int(0, room.y));
            let apart = |(a, s): &Rect| at.x + size.x + gap <= a.x || a.x + s.x + gap <= at.x || at.y + size.y + gap <= a.y || a.y + s.y + gap <= at.y;
            if rooms.iter().all(apart) {
                rooms.push((at, size));
            }
        }
        rooms
    }

    /// Joins every room to its nearest neighbour already joined, and a few more for loops.
    fn join(&mut self, rooms: &[Rect], wide: i32, loops: usize, tile: Tile) {
        let middle = |r: &Rect| r.0 + r.1 / 2;
        let mut joined = vec![0usize];
        let mut left: Vec<usize> = (1..rooms.len()).collect();
        while !left.is_empty() {
            let (mut best, mut pair) = (i32::MAX, (0, 0));
            for (l, room) in left.iter().enumerate() {
                for to in &joined {
                    let d = (middle(&rooms[*room]) - middle(&rooms[*to])).abs().element_sum();
                    if d < best {
                        (best, pair) = (d, (l, *to));
                    }
                }
            }
            let room = left.swap_remove(pair.0);
            self.way(middle(&rooms[room]), middle(&rooms[pair.1]), wide, tile);
            joined.push(room);
        }
        for _ in 0..loops.min(rooms.len()) {
            let a = self.rng.below(rooms.len());
            let mut near: Vec<usize> = (0..rooms.len()).filter(|b| *b != a).collect();
            near.sort_by_key(|b| (middle(&rooms[*b]) - middle(&rooms[a])).abs().element_sum());
            let pick = self.rng.below(near.len().clamp(1, 4));
            if let Some(b) = near.get(pick) {
                self.way(middle(&rooms[a]), middle(&rooms[*b]), wide, tile);
            }
        }
    }

    /// Doors where a narrow way leaves a room.
    fn doors(&mut self, share: f32) {
        for y in 1..self.h - 1 {
            for x in 1..self.w - 1 {
                let c = v(x, y);
                if self.get(c) != Tile::Floor {
                    continue;
                }
                let [n, e, s, w] = AROUND.map(|a| self.get(c + a));
                let across = !n.walks() && !s.walks() && e.walks() && w.walks();
                let along = !e.walks() && !w.walks() && n.walks() && s.walks();
                if !(across || along) || [n, e, s, w].contains(&Tile::Door) {
                    continue;
                }
                // A room begins on one side: the cell beyond is wider than the way.
                let (a, b, side) = if across { (v(1, 0), v(-1, 0), v(0, 1)) } else { (v(0, 1), v(0, -1), v(1, 0)) };
                let wider = |to: IVec2| self.get(c + to + side).walks() && self.get(c + to - side).walks();
                if (wider(a) || wider(b)) && self.rng.chance(share) {
                    self.set(c, Tile::Door);
                }
            }
        }
    }

    /// Smoothed noise: caves.
    fn caves(&mut self, open: f32, rounds: usize) {
        for y in 2..self.h - 2 {
            for x in 2..self.w - 2 {
                if self.rng.chance(open) {
                    self.set(v(x, y), Tile::Floor);
                }
            }
        }
        for _ in 0..rounds {
            let old = self.tiles.clone();
            for y in 1..self.h - 1 {
                for x in 1..self.w - 1 {
                    let near = (-1..=1).flat_map(|j| (-1..=1).map(move |i| (i, j))).filter(|(i, j)| old[((y + j) * self.w + x + i) as usize].walks()).count();
                    self.set(v(x, y), if near >= 5 { Tile::Floor } else { Tile::Rock });
                }
            }
        }
    }

    /// Keeps the largest part one can walk about in and fills the others.
    fn keep_largest(&mut self, fill: Tile) {
        let mut mark = vec![0usize; self.tiles.len()];
        let mut sizes = vec![0usize];
        for start in 0..self.tiles.len() {
            if mark[start] != 0 || !self.tiles[start].opens() {
                continue;
            }
            let id = sizes.len();
            sizes.push(0);
            let mut stack = vec![start];
            mark[start] = id;
            while let Some(i) = stack.pop() {
                sizes[id] += 1;
                let c = v(i as i32 % self.w, i as i32 / self.w);
                for a in AROUND {
                    let n = c + a;
                    if n.x < 0 || n.y < 0 || n.x >= self.w || n.y >= self.h {
                        continue;
                    }
                    let j = (n.y * self.w + n.x) as usize;
                    if mark[j] == 0 && self.tiles[j].opens() {
                        mark[j] = id;
                        stack.push(j);
                    }
                }
            }
        }
        let best = (1..sizes.len()).max_by_key(|i| sizes[*i]).unwrap_or(0);
        for i in 0..self.tiles.len() {
            if mark[i] != 0 && mark[i] != best {
                self.tiles[i] = fill;
            }
        }
    }

    fn lay(&mut self, layout: Layout) {
        let (w, h) = (self.w, self.h);
        let all = (v(3, 3), v(w - 6, h - 6));
        match layout {
            Layout::Rooms => {
                let rooms = self.rooms(all, 260, 3, 8, 2);
                for r in &rooms {
                    self.fill(*r, Tile::Floor);
                }
                self.join(&rooms, 1, rooms.len() / 3, Tile::Floor);
                for r in rooms.iter().filter(|r| r.1.min_element() >= 6) {
                    for c in [v(1, 1), v(r.1.x - 2, 1), v(1, r.1.y - 2), r.1 - 2] {
                        self.set(r.0 + c, Tile::Pillar);
                    }
                }
                self.doors(0.55);
            }
            Layout::Halls => {
                let rooms = self.rooms(all, 160, 7, 13, 3);
                for r in &rooms {
                    self.fill(*r, Tile::Floor);
                }
                self.join(&rooms, 3, rooms.len() / 3, Tile::Floor);
                for r in &rooms {
                    for y in (2..r.1.y - 1).step_by(3) {
                        for x in (2..r.1.x - 1).step_by(3) {
                            self.set(r.0 + v(x, y), Tile::Pillar);
                        }
                    }
                }
                let seed = self.rng.next_u64();
                self.flood(seed, 0.50, Tile::Water);
            }
            Layout::Mirror => {
                let half = (v(3, 3), v(w / 2 - 6, h - 6));
                let rooms = self.rooms(half, 150, 4, 9, 2);
                for r in &rooms {
                    self.fill(*r, Tile::Floor);
                }
                self.join(&rooms, 2, rooms.len() / 3, Tile::Floor);
                for r in rooms.iter().filter(|r| r.1.min_element() >= 7) {
                    self.fill((r.0 + r.1 / 2 - 1, v(2, 2)), Tile::Pillar);
                }
                // The way across, three times, and a long hall down the middle.
                self.fill((v(w / 2 - 2, 5), v(4, h - 10)), Tile::Floor);
                for i in 1..=3 {
                    let y = h * i / 4;
                    let from = rooms.iter().map(|r| r.0 + r.1 / 2).min_by_key(|c| (c.y - y).abs()).unwrap_or(v(w / 3, y));
                    self.way(from, v(w / 2, from.y), 2, Tile::Floor);
                }
                for y in 0..h {
                    for x in 0..w / 2 {
                        self.set(v(w - 1 - x, y), self.get(v(x, y)));
                    }
                }
                self.doors(0.3);
            }
            Layout::Wood => {
                self.caves(0.56, 4);
                self.keep_largest(Tile::Rock);
                self.trees(0.42);
                let seed = self.rng.next_u64();
                self.flood(seed, 0.36, Tile::Water);
            }
            Layout::Foundry => {
                self.caves(0.52, 4);
                let shops = self.rooms((v(4, 4), v(w - 8, h - 8)), 60, 10, 15, 5);
                for r in &shops {
                    self.fill(*r, Tile::Floor);
                    self.fill((r.0 + 2, v(2, 2)), Tile::Pillar);
                    self.fill((r.0 + r.1 - 4, v(2, 2)), Tile::Pillar);
                    self.fill((r.0 + r.1 / 2 - 1, v(3, 2)), Tile::Deep);
                }
                self.join(&shops, 2, 2, Tile::Floor);
                self.keep_largest(Tile::Rock);
            }
            Layout::Streets => {
                self.fill((v(2, 2), v(w - 4, h - 4)), Tile::Path);
                let mut y = 4;
                while y + 5 < h - 4 {
                    let deep = self.int(5, 7);
                    let mut x = 4;
                    while x + 4 < w - 4 {
                        let wide = self.int(4, 8);
                        if x + wide >= w - 4 {
                            break;
                        }
                        let lot = (v(x, y), v(wide, deep.min(h - 4 - y)));
                        match self.rng.below(10) {
                            // A garden.
                            0 | 1 => {
                                self.fill(lot, Tile::Floor);
                                for _ in 0..3 {
                                    let c = lot.0 + v(self.int(1, wide - 2), self.int(1, 3));
                                    self.set(c, Tile::Tree);
                                }
                            }
                            // One to go into, by one or two doors.
                            2..=6 => {
                                self.fill(lot, Tile::House);
                                self.fill((lot.0 + 1, lot.1 - 2), Tile::Floor);
                                let door = v(self.int(1, wide - 2), if self.rng.chance(0.5) { 0 } else { lot.1.y - 1 });
                                self.set(lot.0 + door, Tile::Door);
                                if self.rng.chance(0.4) {
                                    let side = v(if self.rng.chance(0.5) { 0 } else { wide - 1 }, self.int(1, lot.1.y - 2));
                                    self.set(lot.0 + side, Tile::Door);
                                }
                            }
                            _ => self.fill(lot, Tile::House),
                        }
                        x += wide + self.int(1, 3);
                    }
                    y += deep + self.int(2, 3);
                }
            }
            Layout::Naves => {
                let mut y = 5;
                let mut naves = Vec::new();
                while y + 6 < h - 5 {
                    let wide = self.int(5, 7);
                    let long = self.int(w / 2, w - 12);
                    let x = self.int(4, (w - 5 - long).max(4));
                    let nave = (v(x, y), v(long, wide));
                    self.fill(nave, Tile::Floor);
                    for i in (2..long - 1).step_by(3) {
                        self.set(nave.0 + v(i, 1), Tile::Pillar);
                        self.set(nave.0 + v(i, wide - 2), Tile::Pillar);
                    }
                    naves.push(nave);
                    y += wide + self.int(3, 5);
                }
                for pair in naves.clone().windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let (low, high) = (a.0.x.max(b.0.x) + 1, (a.0.x + a.1.x).min(b.0.x + b.1.x) - 3);
                    for _ in 0..3 {
                        let x = self.int(low.min(high), high.max(low));
                        for y in a.0.y + a.1.y..b.0.y {
                            self.fill((v(x, y), v(2, 1)), Tile::Floor);
                        }
                        // Nothing stands in the way out.
                        for end in [a.0.y + a.1.y - 2, b.0.y + 1] {
                            self.fill((v(x, end), v(2, 1)), Tile::Floor);
                        }
                    }
                }
                // Side chapels.
                for r in self.rooms(all, 120, 4, 6, 2) {
                    let touches = (-1..=r.1.y).any(|y| (-1..=r.1.x).any(|x| self.get(r.0 + v(x, y)).opens()));
                    if !touches {
                        self.fill(r, Tile::Floor);
                        let from = r.0 + r.1 / 2;
                        let to = naves.iter().map(|n| v(from.x.clamp(n.0.x + 1, n.0.x + n.1.x - 2), n.0.y + n.1.y / 2)).min_by_key(|c| (*c - from).abs().element_sum()).unwrap_or(from);
                        self.way(from, v(from.x, to.y), 1, Tile::Floor);
                        self.way(v(from.x, to.y), to, 1, Tile::Floor);
                    }
                }
                self.keep_largest(Tile::Rock);
            }
            Layout::Rings => {
                let mid = v(w / 2, h / 2);
                let most = w / 2 - 4;
                for y in 1..h - 1 {
                    for x in 1..w - 1 {
                        let r = (v(x, y) - mid).as_vec2().length();
                        let r = r.round() as i32;
                        if r <= 5 {
                            self.set(v(x, y), Tile::Deep);
                        } else if r <= most && (r - 6) % 6 < 3 {
                            self.set(v(x, y), Tile::Floor);
                        }
                    }
                }
                // Spokes, and two bridges over the shaft.
                for ring in 0..(most - 6) / 6 {
                    for _ in 0..4 + ring {
                        let way = Vec2::from_angle(self.rng.range(0.0, std::f32::consts::TAU));
                        for step in 0..24 {
                            let r = 8.0 + ring as f32 * 6.0 + step as f32 * 0.25;
                            let c = mid + (way * r).round().as_ivec2();
                            self.fill((c, v(2, 2)), Tile::Floor);
                        }
                    }
                }
                self.fill((mid - v(7, 0), v(15, 1)), Tile::Floor);
                self.fill((mid - v(0, 7), v(1, 15)), Tile::Floor);
                self.fill((mid - 1, v(3, 3)), Tile::Floor);
                self.doors(0.0);
            }
            Layout::Islands => {
                let rooms = self.rooms(all, 220, 5, 9, 4);
                for r in &rooms {
                    let middle = r.0.as_vec2() + r.1.as_vec2() / 2.0 - 0.5;
                    for y in 0..r.1.y {
                        for x in 0..r.1.x {
                            let c = r.0 + v(x, y);
                            let off = (c.as_vec2() - middle) / (r.1.as_vec2() / 2.0);
                            if off.length() < 1.08 {
                                self.set(c, Tile::Floor);
                            }
                        }
                    }
                    if r.1.min_element() >= 7 {
                        self.set(r.0 + v(2, 2), Tile::Pillar);
                        self.set(r.0 + r.1 - 3, Tile::Pillar);
                    }
                }
                self.join(&rooms, 1, rooms.len() / 2, Tile::Floor);
                self.keep_largest(Tile::Deep);
            }
            Layout::Snow => {
                self.caves(0.60, 4);
                self.keep_largest(Tile::Rock);
                // Cabins, with room to walk all the way round each.
                for lot in self.rooms((v(5, 5), v(w - 10, h - 10)), 90, 6, 8, 6) {
                    self.fill((lot.0 - 2, lot.1 + 4), Tile::Floor);
                    self.fill(lot, Tile::House);
                    self.fill((lot.0 + 1, lot.1 - 2), Tile::Floor);
                    let doors = [v(lot.1.x / 2, 0), v(lot.1.x / 2, lot.1.y - 1), v(0, lot.1.y / 2), v(lot.1.x - 1, lot.1.y / 2)];
                    let first = self.rng.below(4);
                    self.set(lot.0 + doors[first], Tile::Door);
                    if self.rng.chance(0.4) {
                        self.set(lot.0 + doors[(first + 1) % 4], Tile::Door);
                    }
                }
                self.keep_largest(Tile::Rock);
                self.trees(0.16);
                let seed = self.rng.next_u64();
                self.flood(seed, 0.33, Tile::Water);
            }
            Layout::Flesh => {
                let rooms = self.rooms(all, 260, 6, 12, 2);
                for r in &rooms {
                    self.round(*r, Tile::Floor);
                }
                self.join(&rooms, 2, rooms.len() / 3, Tile::Floor);
                // The ways are chewed at the edges.
                for _ in 0..w * h / 14 {
                    let c = v(self.int(2, w - 3), self.int(2, h - 3));
                    if AROUND.iter().filter(|a| self.get(c + **a).walks()).count() == 1 {
                        self.set(c, Tile::Floor);
                    }
                }
                for r in rooms.iter().filter(|r| r.1.min_element() >= 9) {
                    for c in [v(r.1.x / 2 - 2, r.1.y / 2), v(r.1.x / 2 + 2, r.1.y / 2 + 1)] {
                        self.set(r.0 + c, Tile::Pillar);
                    }
                }
                let seed = self.rng.next_u64();
                self.flood(seed, 0.36, Tile::Water);
            }
            Layout::Stacks => {
                let rooms = self.rooms(all, 200, 9, 16, 2);
                for r in &rooms {
                    self.fill(*r, Tile::Floor);
                }
                self.join(&rooms, 2, rooms.len() / 2, Tile::Floor);
                for r in &rooms {
                    // Shelves in rows, one way or the other, with a gap somewhere in each.
                    let along = self.rng.chance(0.5);
                    let (long, wide) = if along { (r.1.x, r.1.y) } else { (r.1.y, r.1.x) };
                    let turn = |a: i32, b: i32| r.0 + if along { v(a, b) } else { v(b, a) };
                    for b in (2..wide - 2).step_by(3) {
                        let gap = self.int(3, long - 4);
                        for a in (2..long - 2).filter(|a| (*a - gap).abs() > 0) {
                            self.set(turn(a, b), Tile::Rock);
                        }
                    }
                }
                self.keep_largest(Tile::Rock);
                self.doors(0.25);
            }
            Layout::Fair => {
                self.fill((v(3, 3), v(w - 6, h - 6)), Tile::Floor);
                // The edge of the field is not straight.
                for _ in 0..w * 2 {
                    let c = [v(self.int(1, w - 2), 3), v(self.int(1, w - 2), h - 4), v(3, self.int(1, h - 2)), v(w - 4, self.int(1, h - 2))][self.rng.below(4)];
                    self.set(c, Tile::Rock);
                }
                // Lanes, and poles along them every few steps.
                for k in 1..4 {
                    let (x, y) = (w * k / 4, h * k / 4);
                    self.fill((v(x - 1, 4), v(3, h - 8)), Tile::Path);
                    self.fill((v(4, y - 1), v(w - 8, 3)), Tile::Path);
                }
                for k in 1..4 {
                    for i in (8..w - 8).step_by(4) {
                        for c in [v(w * k / 4 + if k % 2 == 0 { 2 } else { -2 }, i), v(i, h * k / 4 + if k % 2 == 0 { 2 } else { -2 })] {
                            if self.get(c) == Tile::Floor {
                                self.set(c, Tile::Pillar);
                            }
                        }
                    }
                }
                for lot in self.rooms((v(5, 5), v(w - 10, h - 10)), 300, 5, 10, 2) {
                    // Nothing is pitched on a lane.
                    let clear = (-1..=lot.1.y).all(|y| (-1..=lot.1.x).all(|x| self.get(lot.0 + v(x, y)) != Tile::Path));
                    if !clear {
                        continue;
                    }
                    self.fill((lot.0 - 1, lot.1 + 2), Tile::Floor);
                    self.fill(lot, Tile::House);
                    self.fill((lot.0 + 1, lot.1 - 2), Tile::Floor);
                    let at = [v(lot.1.x / 2, 0), v(lot.1.x / 2, lot.1.y - 1), v(0, lot.1.y / 2), v(lot.1.x - 1, lot.1.y / 2)];
                    let first = self.rng.below(4);
                    self.set(lot.0 + at[first], Tile::Door);
                    if self.rng.chance(0.5) {
                        self.set(lot.0 + at[(first + 1) % 4], Tile::Door);
                    }
                }
                self.keep_largest(Tile::Rock);
            }
        }
    }

    /// Trees that stand alone, so there is always a way past them.
    fn trees(&mut self, share: f32) {
        for y in 2..self.h - 2 {
            for x in 2..self.w - 2 {
                let c = v(x, y);
                if (-1..=1).all(|j| (-1..=1).all(|i| self.get(c + v(i, j)) == Tile::Floor)) && self.rng.chance(share) {
                    self.set(c, Tile::Tree);
                }
            }
        }
    }

    /// A room with no corners.
    fn round(&mut self, (at, size): Rect, tile: Tile) {
        let middle = size.as_vec2() / 2.0 - 0.5;
        for c in (0..size.x * size.y).map(|i| v(i % size.x, i / size.x)) {
            if ((c.as_vec2() - middle) / (size.as_vec2() / 2.0)).length() < 1.06 {
                self.set(at + c, tile);
            }
        }
    }

    /// Adds a strip nobody has dug along one side.
    fn widen(&mut self, by: i32, fill: Tile) {
        let side = self.rng.below(4);
        let at = [v(0, 0), v(by, 0), v(0, 0), v(0, by)][side];
        let (w, h) = if side < 2 { (self.w + by, self.h) } else { (self.w, self.h + by) };
        let mut tiles = vec![fill; (w * h) as usize];
        for y in 0..self.h {
            for x in 0..self.w {
                tiles[((y + at.y) * w + x + at.x) as usize] = self.get(v(x, y));
            }
        }
        (self.w, self.h, self.tiles) = (w, h, tiles);
    }

    /// Lets the water in where the noise is low.
    fn flood(&mut self, seed: u64, level: f32, water: Tile) {
        for y in 0..self.h {
            for x in 0..self.w {
                if self.get(v(x, y)) == Tile::Floor && noise::fbm(seed, x as f32 * 0.11, y as f32 * 0.11, 3) * 0.5 + 0.5 < level {
                    self.set(v(x, y), water);
                }
            }
        }
    }

    fn undug(&self, c: IVec2) -> bool {
        c.x > 0 && c.y > 0 && c.x < self.w - 1 && c.y < self.h - 1 && matches!(self.get(c), Tile::Rock | Tile::Deep)
    }

    /// Digs a room off to the side, reached only through one cell. Says where the room and
    /// that cell are. `far` picks the farthest of what it finds, by these steps from the start.
    fn pocket(&mut self, size: IVec2, door: Tile, steps: &[u16], far: bool) -> Option<(Rect, IVec2)> {
        let mut best: Option<(u16, Rect, IVec2, IVec2)> = None;
        for _ in 0..if far { 5000 } else { 1500 } {
            let from = v(self.int(2, self.w - 3), self.int(2, self.h - 3));
            let here = (from.y * self.w + from.x) as usize;
            if !matches!(self.get(from), Tile::Floor | Tile::Path | Tile::Water) || steps[here] == u16::MAX {
                continue;
            }
            let way = AROUND[self.rng.below(4)];
            let gate = from + way;
            let side = way.perp();
            // Nothing beside the door is open either.
            if !self.undug(gate) || !self.undug(gate + side) || !self.undug(gate - side) {
                continue;
            }
            let near = gate + way;
            let (long, wide) = (size.y, size.x);
            let slip = self.int(0, wide - 1);
            let corner = near - side * slip;
            let other = corner + side * (wide - 1) + way * (long - 1);
            let (low, high) = (corner.min(other), corner.max(other));
            let free = (low.y - 1..=high.y + 1).all(|y| (low.x - 1..=high.x + 1).all(|x| self.undug(v(x, y))));
            if !free {
                continue;
            }
            let score = steps[here];
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, (low, high - low + 1), gate, way));
            }
            if !far {
                break;
            }
        }
        let (_, room, gate, _) = best?;
        self.fill((room.0 - 1, room.1 + 2), Tile::Rock);
        self.fill(room, Tile::Floor);
        self.set(gate, door);
        for side in AROUND {
            if !self.get(gate + side).opens() {
                self.set(gate + side, Tile::Rock);
            }
        }
        Some((room, gate))
    }
}

/// Puts things down so that no two are on one place.
struct Hand {
    taken: Vec<IVec2>,
    props: Vec<Placed>,
}

impl Hand {
    fn put(&mut self, prop: Prop, cell: IVec2, yaw: f32) {
        self.taken.push(cell);
        self.props.push(Placed { prop, at: Floor::middle(cell), yaw, used: false });
    }
}

/// The seed of a floor: the same until they have slept.
pub fn seed(save: &Save, floor: u16) -> u64 {
    save.seed ^ (u64::from(floor) << 32) ^ (u64::from(save.nights) << 12).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// Builds a floor for this delver. It cannot fail: it digs again until it is right.
pub fn build(save: &Save, number: u16) -> Floor {
    let mut rng = Rng::new(seed(save, number));
    let dig = if regions::vigil_level(number).is_some() { arena::attempt } else { attempt };
    for _ in 0..200 {
        let fork = rng.fork();
        if let Some(floor) = dig(save, number, fork) {
            return floor;
        }
    }
    unreachable!("two hundred tries at floor {number} had no room for a stair")
}

/// Where a guardian stands, the one way in, and which way the back of its hall lies.
struct Hall {
    middle: IVec2,
    gate: IVec2,
    back: IVec2,
    /// Cells from the middle of it to its last row.
    half: i32,
}

/// Cells across a guardian's hall, and the landing before a stair.
const HALL: i32 = 15;
const LANDING: i32 = 7;
/// Metres from its middle to its farthest corner, at the most.
pub const HALL_REACH: f32 = 36.0;

/// Digs a guardian's hall as far from the start as there is room, behind that kind of door.
/// `by_stair` is how far to either side of its back the last bowls stand.
fn hall(dig: &mut Dig, hand: &mut Hand, steps: &[u16], region: usize, door: Tile, by_stair: i32) -> Option<Hall> {
    let side = if region == 3 { HALL + 2 } else { HALL };
    let (room, gate) = dig.pocket(v(side, side), door, steps, true)?;
    let middle = room.0 + room.1 / 2;
    // Pillars down both sides of the way up to it, and bowls between them that nobody has lit.
    let (back, half) = (away(gate, middle), side / 2);
    let (aisle, along) = (half - 2, half - 2);
    for (across, up) in [-aisle, aisle].into_iter().flat_map(|x| [-along, -along / 3, along / 3, along].map(|y| (x, y))) {
        dig.set(middle + back.perp() * across + back * up, Tile::Pillar);
    }
    for (out, up) in [(2, 1 - half), (aisle, -along * 2 / 3), (aisle, 0), (aisle, along * 2 / 3), (by_stair, half - 1)] {
        for across in [-out, out] {
            hand.put(Prop::Brazier, middle + back.perp() * across + back * up, toward(-back.as_vec2()));
        }
    }
    for c in [v(0, 0), v(side - 1, 0), v(0, side - 1), v(side - 1, side - 1)] {
        hand.put(Prop::Lamp, room.0 + c, 0.0);
    }
    Some(Hall { middle, gate, back, half })
}

fn attempt(save: &Save, number: u16, rng: Rng) -> Option<Floor> {
    let region_at = regions::of(number);
    let region = &REGIONS[region_at];
    let lords = regions::is_lords(number);
    // How far down it is, whatever its number, and which region is as far.
    let deep = regions::depth(number);
    let rank = regions::of(deep).min(regions::COUNT - 1);
    let size = 58 + rank as i32 * 4 + i32::from(regions::nth(number)) * 5;
    let fill = if region.layout == Layout::Islands { Tile::Deep } else { Tile::Rock };
    let mut dig = Dig::new(size, rng, fill);
    dig.lay(region.layout);
    // Room beside it all for whatever is large: a hall, or the way down.
    dig.widen(if lords { 22 } else if matches!(number, 5 | 18) { 15 } else { 9 }, fill);
    let walk: Vec<IVec2> = cells(&dig, |t| matches!(t, Tile::Floor | Tile::Path));
    if walk.len() < 260 {
        return None;
    }

    // The start is at an edge of it all; the way on is as far from there as it gets.
    let any = walk[dig.rng.below(walk.len())];
    let steps = steps(&dig, any);
    let far = walk.iter().filter(|c| roomy(&dig, **c)).max_by_key(|c| level(&dig, &steps, **c))?;
    let mut start = *far;
    let steps = self::steps(&dig, start);
    let reach = walk.iter().map(|c| level(&dig, &steps, *c)).max()?;
    if reach < 30 {
        return None;
    }

    let mut hand = Hand { taken: vec![start], props: Vec::new() };
    let mut hall = None;
    // Every other way on is shut until a lever is found.
    let gated = !lords && dig.rng.chance(0.6);
    if lords {
        // (Behind the guardian there is a chest, now and then, that wants the room.)
        let by_stair = if regions::is_aside(number).is_some() { 3 } else { 2 };
        let Hall { middle, gate, back, half } = self::hall(&mut dig, &mut hand, &steps, region_at, Tile::Door, by_stair)?;
        hall = Some((Floor::middle(middle), gate));
        if number == 9 && !save.heartbell {
            hand.put(Prop::Heartbell, middle + back * (half - 1), toward((gate - middle).as_vec2()));
        }
        if let Some(k) = regions::is_aside(number).filter(|_| !save.beaten.contains(&number)) {
            // The first time, there is something of its own behind its guardian.
            hand.put(Prop::Chest { rich: true }, middle + back * (half - 1) + back.perp() * 2, toward((gate - middle).as_vec2()));
            let _ = k;
        }
        if number == regions::BOTTOM {
            hand.put(Prop::SmallBed, middle + back * (half - 1), toward((gate - middle).as_vec2()));
        } else {
            // At the back of the hall; to one side of whatever else is there.
            let aside = if number == 9 && !save.heartbell { back.perp() * 3 } else { IVec2::ZERO };
            hand.put(Prop::Down, middle + back * half + aside, toward(-back.as_vec2()));
        }
    } else {
        // Room to stand one's ground before the stair, if there is any to be had.
        let door = if gated { Tile::Gate } else { Tile::Door };
        let (room, gate) = dig.pocket(IVec2::splat(LANDING), door, &steps, true).or_else(|| dig.pocket(v(5, 5), door, &steps, true))?;
        let half = room.1.x / 2;
        let middle = room.0 + half;
        let back = away(gate, middle);
        hand.put(Prop::Down, middle + back * half, toward(-back.as_vec2()));
        hand.put(Prop::Lamp, room.0, 0.0);
        for across in [-half, half] {
            hand.put(Prop::Brazier, middle + back * (half - 1) + back.perp() * across, toward(-back.as_vec2()));
        }
    }

    // What the story put here.
    let who = match number {
        5 => Some(Who::Rook),
        11 => Some(Who::Vex),
        17 => Some(Who::Orin),
        _ => None,
    };
    if let Some(who) = who.filter(|w| !save.freed.contains(w)) {
        let (room, gate) = dig.pocket(v(4, 4), Tile::Door, &steps, true)?;
        hand.put(Prop::Person(who), room.0 + 1, toward((gate - room.0 - 1).as_vec2()));
        hand.put(Prop::Lamp, room.0 + v(3, 3), 0.0);
    }
    // A stair to somewhere else.
    if let Some(k) = regions::WAYS_ASIDE.iter().position(|f| *f == number) {
        let (room, gate) = dig.pocket(v(4, 4), Tile::Door, &steps, false)?;
        let from = gate - away(gate, room.0 + 1);
        let back = away(from, room.0 + 1);
        hand.put(Prop::Aside(k as u8), room.0 + 1 + back, toward(-back.as_vec2()));
        hand.put(Prop::Lamp, room.0 + v(3, 3), 0.0);
    }
    // The small bell of the region, behind a wall that is not one.
    if number <= regions::BOTTOM && number % 3 == 2 {
        let (room, gate) = dig.pocket(v(3, 4), Tile::Hidden, &steps, false)?;
        let c = room.0 + room.1 / 2;
        hand.put(Prop::Bell(region_at as u8), c, toward((gate - c).as_vec2()));
        hand.props.last_mut()?.used = save.bells.contains(&(region_at as u8));
    }
    // Two old enemies nobody has to find.
    let mut foes = Vec::new();
    if number == 5 && !save.mire_beaten || number == 18 && !save.fifth_beaten && save.falls > 0 {
        let (room, _) = dig.pocket(v(11, 11), Tile::Hidden, &steps, false)?;
        let kind = if number == 5 { Kind::Miremaw } else { Kind::FifthDelver };
        foes.push((kind, Floor::middle(room.0 + room.1 / 2)));
        if number == 5 {
            dig.fill(room, Tile::Water);
        }
        for c in [v(0, 0), v(10, 10)] {
            hand.put(Prop::Lamp, room.0 + c, 0.0);
        }
    }

    // Vaults: locked, one key each, and worth the walk.
    let vaults = 1 + dig.rng.below(2);
    let mut keys = 0;
    for _ in 0..vaults {
        if let Some((room, _)) = dig.pocket(v(4, 4), Tile::Locked, &steps, false) {
            keys += 1;
            hand.put(Prop::Chest { rich: true }, room.0 + v(1, 1), 0.0);
            hand.put(Prop::Chest { rich: false }, room.0 + v(2, 2), 1.5);
            hand.put(Prop::Lamp, room.0 + v(3, 0), 0.0);
        }
    }
    // Secrets.
    for _ in 0..2 + dig.rng.below(2) {
        let size = v(dig.int(3, 4), dig.int(3, 4));
        if let Some((room, _)) = dig.pocket(size, Tile::Hidden, &steps, false) {
            let c = room.0 + 1;
            match dig.rng.below(5) {
                0 => hand.put(Prop::Event(dig.rng.below(EVENTS.len()) as u8), c, 0.0),
                1 => hand.put(Prop::Spring, c, 0.0),
                _ => hand.put(Prop::Chest { rich: dig.rng.chance(0.6) }, c, 0.0),
            }
            hand.put(Prop::Urn, room.0 + room.1 - 1, 0.0);
        }
    }

    // Everything else goes where one can walk from the start with nothing opened.
    let open: Vec<IVec2> = cells(&dig, |t| matches!(t, Tile::Floor | Tile::Path)).into_iter().filter(|c| level(&dig, &steps, *c) != 0).collect();
    let spot = |dig: &mut Dig, hand: &Hand, low: f32, high: f32, wall: bool| -> Option<IVec2> {
        for _ in 0..400 {
            let c = open[dig.rng.below(open.len())];
            let d = f32::from(level(dig, &steps, c)) / f32::from(reach);
            let walls = AROUND.iter().filter(|a| matches!(dig.get(c + **a), Tile::Rock | Tile::House)).count();
            // Never in a narrow way: nothing may stop one passing.
            if d >= low && d <= high && roomy(dig, c) && (!wall || walls > 0) && hand.taken.iter().all(|t| (*t - c).abs().max_element() > 1) {
                return Some(c);
            }
        }
        None
    };
    let face = |dig: &Dig, c: IVec2| AROUND.iter().find(|a| !dig.get(c + **a).opens()).map_or(0.0, |a| toward(-a.as_vec2()));
    if gated {
        let c = spot(&mut dig, &hand, 0.3, 0.9, true)?;
        hand.put(Prop::Lever, c, face(&dig, c));
    }
    for _ in 0..keys {
        let c = spot(&mut dig, &hand, 0.25, 1.0, false)?;
        hand.put(Prop::Key, c, 0.0);
    }
    for errand in save.errands.iter().filter(|e| !e.done) {
        if save.step_of(errand.quest).is_some_and(|s| s.goal == Goal::Find(number)) {
            let c = spot(&mut dig, &hand, 0.5, 1.0, false)?;
            hand.put(Prop::Quest(errand.quest), c, 0.0);
        }
    }
    // A riddle, on most floors: a box held shut, and what lets go of it, not far off.
    if number > 1 && !lords && dig.rng.chance(0.75) {
        riddle(&mut dig, &mut hand, &open, &spot, &face);
    }
    // A mouth in the stone, on every other floor or so.
    if number > 1 && !lords && dig.rng.chance(MOUTHS) && let Some(c) = spot(&mut dig, &hand, 0.25, 1.0, true) {
        let riddle = dig.rng.below(RIDDLES.len()) as u8;
        hand.put(Prop::Mouth(riddle), c, face(&dig, c));
    }
    // A leaf that has not been read yet, off the way.
    let unread: Vec<u8> = (0..leaves::ALL as u8).filter(|l| !save.leaves.contains(l)).collect();
    if !lords && dig.rng.chance(LEAF) && let Some(leaf) = dig.rng.pick(&unread).copied() && let Some(c) = spot(&mut dig, &hand, 0.4, 1.0, true) {
        hand.put(Prop::Leaf(leaf), c, face(&dig, c));
    }
    let area = open.len();
    let some = |per: usize| (area / per).max(1);
    let scatter = |dig: &mut Dig, hand: &mut Hand, many: usize, wall: bool, low: f32, prop: &mut dyn FnMut(&mut Rng) -> Prop| {
        for _ in 0..many {
            if let Some(c) = spot(dig, hand, low, 1.0, wall) {
                let prop = prop(&mut dig.rng);
                let yaw = face(dig, c);
                hand.put(prop, c, yaw);
            }
        }
    };
    scatter(&mut dig, &mut hand, 1, true, 0.3, &mut |_| Prop::Tablet(region_at as u8, regions::nth(number) as u8));
    scatter(&mut dig, &mut hand, 1, true, 0.25, &mut |_| Prop::Spring);
    let mut event = dig.rng.below(EVENTS.len()) as u8;
    scatter(&mut dig, &mut hand, 2, false, 0.2, &mut |_| {
        event = (event + 7) % EVENTS.len() as u8;
        Prop::Event(event)
    });
    scatter(&mut dig, &mut hand, some(190), true, 0.15, &mut |_| Prop::Chest { rich: false });
    scatter(&mut dig, &mut hand, some(55), true, 0.0, &mut |r| if r.chance(0.7) { Prop::Urn } else { Prop::Barrel });
    scatter(&mut dig, &mut hand, some(45), true, 0.0, &mut |_| Prop::Lamp);
    scatter(&mut dig, &mut hand, some(110), false, 0.0, &mut |_| Prop::Bones);
    if region_at == 0 {
        scatter(&mut dig, &mut hand, 10, false, 0.0, &mut |_| Prop::Grave);
    }
    scatter(&mut dig, &mut hand, some(230) + rank / 2, false, 0.15, &mut |r| Prop::Snare(Snare::ALL[r.below(5)]));

    // Who is home: groups, well apart, larger and stranger the deeper.
    let mut camps: Vec<IVec2> = vec![start];
    let camping: Vec<IVec2> = cells(&dig, Tile::walks).into_iter().filter(|c| level(&dig, &steps, *c) != 0).collect();
    let groups = (camping.len() / 74).max(8);
    for n in 0..groups * 40 {
        if camps.len() > groups && foes.len() >= 14 {
            break;
        }
        let c = camping[dig.rng.below(camping.len())];
        let d = level(&dig, &steps, c);
        if d < 9 || !roomy(&dig, c) || camps.iter().any(|o| (*o - c).abs().max_element() < if n < groups * 15 { 5 } else { 3 }) {
            continue;
        }
        camps.push(c);
        let deeper = f32::from(d) / f32::from(reach);
        let many = 1 + usize::from(dig.rng.chance(0.55)) + usize::from(dig.rng.chance(0.25 + deeper * 0.3)) + usize::from(dig.rng.chance(crate::data::depths::at(crate::data::regions::depth(number)).company));
        if dig.rng.chance(0.12) && number > 1 {
            foes.push((WANDERERS[dig.rng.below(WANDERERS.len())], Floor::middle(c)));
            continue;
        }
        // The first floor holds back the worst of them.
        let known = if number == 1 { 2 } else { region.foes.len() };
        let main = region.foes[dig.rng.below(known)];
        for i in 0..many {
            let kind = if i == 0 || dig.rng.chance(0.5) { main } else { region.foes[dig.rng.below(known)] };
            // Never two menders.
            let kind = if kind.can(Able::Mends) && i > 0 { region.foes[0] } else { kind };
            let near = c + v(dig.int(-1, 1), dig.int(-1, 1));
            let at = if dig.get(near).walks() { near } else { c };
            foes.push((kind, Floor::middle(at) + Vec2::new(dig.rng.range(-0.8, 0.8), dig.rng.range(-0.8, 0.8))));
            if kind.can(Able::Bursts) && kind == Kind::SparkMite {
                foes.push((kind, Floor::middle(at)));
            }
        }
    }
    if lords {
        let (middle, _) = hall?;
        foes.push((region.lord, middle));
    }
    if number > 1 {
        let (c, foot) = landing(&mut dig, &hand, start)?;
        dig.set(c, Tile::Floor);
        hand.put(Prop::Up, c, toward((foot - c).as_vec2()));
        start = foot;
    }
    if let Some(c) = beside(&dig, &hand, start) {
        hand.put(Prop::Hand, c, toward((start - c).as_vec2()));
    }

    let look = AROUND.iter().max_by_key(|a| (1..9).take_while(|i| dig.get(start + **a * *i).walks()).count())?;
    Some(Floor {
        number, region: region_at, w: dig.w, h: dig.h, props: hand.props, foes,
        start: Floor::middle(start), start_yaw: toward(look.as_vec2()), hall, left: Vec::new(), tiles: dig.tiles,
    })
}

/// How often there is a mouth on a floor, and a leaf.
const MOUTHS: f32 = 0.55;
const LEAF: f32 = 0.7;

/// The nearest place to the start where something can stand and be walked round.
fn beside(dig: &Dig, hand: &Hand, start: IVec2) -> Option<IVec2> {
    let near = steps(dig, start);
    cells(dig, Tile::walks).into_iter().filter(|c| (2..=9).contains(&level(dig, &near, *c)) && roomy(dig, *c) && !hand.taken.contains(c)).min_by_key(|c| level(dig, &near, *c))
}

/// Where the stair one came by stands, and the cell at its foot: in a niche of its own if
/// there is rock to cut one in; else beside the start, where it is in nobody's way.
fn landing(dig: &mut Dig, hand: &Hand, start: IVec2) -> Option<(IVec2, IVec2)> {
    let near = steps(dig, start);
    let mut feet: Vec<IVec2> = cells(dig, Tile::walks).into_iter().filter(|c| *c == start || (1..=3).contains(&level(dig, &near, *c)) && !hand.taken.contains(c)).collect();
    feet.sort_by_key(|c| level(dig, &near, *c));
    for foot in &feet {
        for way in AROUND {
            let c = *foot + way;
            let inside = c.x > 0 && c.y > 0 && c.x < dig.w - 1 && c.y < dig.h - 1;
            if inside && dig.get(c) == Tile::Rock && [way, way.perp(), -way.perp()].iter().all(|a| dig.get(c + *a) == Tile::Rock) {
                return Some((c, *foot));
            }
        }
    }
    let all = near.iter().filter(|s| **s != u16::MAX).count();
    let mut fallback = None;
    for foot in &feet {
        for c in AROUND.map(|a| *foot + a) {
            let was = dig.get(c);
            if !was.walks() || hand.taken.contains(&c) {
                continue;
            }
            fallback = fallback.or(Some((c, *foot)));
            // With it there, everywhere else can still be walked to.
            dig.set(c, Tile::Rock);
            let still = steps(dig, *foot).iter().filter(|s| **s != u16::MAX).count();
            dig.set(c, was);
            if still + 1 == all {
                return Some((c, *foot));
            }
        }
    }
    fallback
}

type Spot<'a> = dyn Fn(&mut Dig, &Hand, f32, f32, bool) -> Option<IVec2> + 'a;

fn riddle(dig: &mut Dig, hand: &mut Hand, open: &[IVec2], spot: &Spot, face: &dyn Fn(&Dig, IVec2) -> f32) {
    use super::riddle::{CANDLES, QUARTER, TAPERS, WATCHERS, watches};
    let Some(c) = spot(dig, hand, 0.2, 0.9, true) else { return };
    // A third of them each: candles, figures, and bells.
    let which = match dig.rng.below(3) {
        0 => CANDLES,
        1 => WATCHERS,
        _ => dig.rng.below(usize::from(CANDLES)) as u8,
    };
    // Close enough by foot to have them all alight together, far enough to be a walk.
    let steps = steps(dig, c);
    let mut near: Vec<IVec2> = Vec::new();
    for low in [6, 4, 2] {
        for _ in 0..300 {
            let o = open[dig.rng.below(open.len())];
            let d = level(dig, &steps, o);
            let alone = near.iter().chain(&hand.taken).chain([&c]).all(|t| (*t - o).abs().max_element() > 2);
            if near.len() < TAPERS && d >= low && d <= 13 && alone && roomy(dig, o) {
                near.push(o);
            }
        }
    }
    if near.len() < TAPERS {
        return;
    }
    let yaw = face(dig, c);
    hand.put(Prop::Casket(which), c, yaw);
    for (i, o) in near.into_iter().enumerate() {
        match which {
            CANDLES => hand.put(Prop::Taper, o, face(dig, o)),
            WATCHERS => {
                // Turned away: the first of them half round, so that one push is never enough.
                let away = (0..4).map(|q| q as f32 * QUARTER).find(|yaw| watches(Floor::middle(o), *yaw, Floor::middle(c))).unwrap_or(0.0);
                let turns = if i == 0 { 2 } else { 1 + dig.rng.below(3) };
                hand.put(Prop::Watcher, o, away + turns as f32 * QUARTER);
            }
            _ => hand.put(Prop::Chime(i as u8), o, face(dig, o)),
        }
    }
}

fn away(from: IVec2, middle: IVec2) -> IVec2 {
    let d = middle - from;
    if d.x.abs() > d.y.abs() { v(d.x.signum(), 0) } else { v(0, d.y.signum()) }
}

fn cells(dig: &Dig, keep: impl Fn(Tile) -> bool) -> Vec<IVec2> {
    (0..dig.h).flat_map(|y| (0..dig.w).map(move |x| v(x, y))).filter(|c| keep(dig.get(*c))).collect()
}

/// Room to stand and be walked round: open on at least five of eight sides.
fn roomy(dig: &Dig, c: IVec2) -> bool {
    let open = |x, y| dig.get(c + v(x, y)).walks();
    let sides = (-1..=1).flat_map(|y| (-1..=1).map(move |x| (x, y))).filter(|(x, y)| (*x != 0 || *y != 0) && open(*x, *y)).count();
    let door = AROUND.iter().any(|a| dig.get(c + *a).opens() && !dig.get(c + *a).walks());
    sides >= 5 && !door
}

fn steps(dig: &Dig, from: IVec2) -> Vec<u16> {
    let floor = Floor { number: 0, region: 0, w: dig.w, h: dig.h, tiles: dig.tiles.clone(), props: vec![], foes: vec![], start: Vec2::ZERO, start_yaw: 0.0, hall: None, left: Vec::new() };
    floor.distances(from, |t| t.walks() || t == Tile::Door)
}

/// Steps to a cell, 0 where it cannot be reached.
fn level(dig: &Dig, steps: &[u16], c: IVec2) -> u16 {
    let s = steps[(c.y * dig.w + c.x) as usize];
    if s == u16::MAX { 0 } else { s }
}

/// Lets a lever raise the gate it belongs to.
pub fn raise_gates(floor: &mut Floor) -> Vec<Vec2> {
    let mut raised = Vec::new();
    for i in 0..floor.tiles.len() {
        if floor.tiles[i] == Tile::Gate {
            floor.tiles[i] = Tile::Open;
            raised.push(Floor::middle(v(i as i32 % floor.w, i as i32 / floor.w)));
        }
    }
    raised
}

/// Half a cell: how near one must be to touch what stands on it.
pub const REACH: f32 = CELL * 0.8;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "prints how often each floor has to be dug again"]
    fn how_often_it_digs_again() {
        for number in (1..=27).chain([601, 602, 603, 611, 612, 613, 621, 622, 623, 631, 632, 633]) {
            let save = Save::new("A", 0, 0, 5);
            let mut rng = Rng::new(number.into());
            let good: Vec<_> = (0..30).filter_map(|_| attempt(&save, number, rng.fork())).collect();
            let foes = good.iter().map(|f| f.foes.len()).min();
            let open = good.iter().map(|f| f.tiles.iter().filter(|t| t.walks()).count()).min();
            println!("{number}: {} of 30, foes {foes:?}, open {open:?}", good.len());
        }
    }

    /// Every floor of several delvers: the stair, each key, lever, chest and story piece can
    /// be reached, and in the right order.
    #[test]
    fn every_floor_can_be_finished() {
        std::thread::scope(|scope| {
            for part in 0..4u64 {
                scope.spawn(move || {
                    for run in 0..6u64 {
                        let mut save = Save::new("A", 0, 0, run * 4 + part);
                        save.falls = 1;
                        for number in (1..=40u16).chain((0..4).flat_map(|k| (0..3).map(move |f| regions::aside(k) + f))) {
                            let floor = build(&save, number);
                            check(&floor, number);
                        }
                    }
                });
            }
        });
    }

    fn check(floor: &Floor, number: u16) {
        let from = Floor::cell(floor.start);
        let free = floor.distances(from, |t| t.walks() || t == Tile::Door);
        let all = floor.distances(from, Tile::opens);
        let at = |field: &[u16], p: Vec2| field[floor.index(Floor::cell(p)).unwrap()];
        for p in &floor.props {
            assert_ne!(at(&all, p.at), u16::MAX, "floor {number}: {:?} is walled in", p.prop);
            if matches!(p.prop, Prop::Lever | Prop::Key | Prop::Quest(_) | Prop::Person(_)) {
                assert_ne!(at(&free, p.at), u16::MAX, "floor {number}: {:?} is behind what it opens", p.prop);
            }
        }
        for (kind, p) in &floor.foes {
            assert_ne!(at(&all, *p), u16::MAX, "floor {number}: {kind:?} is walled in");
        }
        let locks = floor.tiles.iter().filter(|t| **t == Tile::Locked).count();
        let keys = floor.props.iter().filter(|p| p.prop == Prop::Key).count();
        assert_eq!(locks, keys, "floor {number}");
        assert_eq!(floor.tiles.contains(&Tile::Gate), floor.find(|p| p == Prop::Lever).is_some());
        let on = floor.find(|p| p == if number == regions::BOTTOM { Prop::SmallBed } else { Prop::Down });
        assert!(on.is_some(), "floor {number} has no way on");
        assert_eq!(regions::is_lords(number), floor.hall.is_some());
        assert!(floor.foes.len() >= 12, "floor {number} is empty: {}", floor.foes.len());
        assert!(all.iter().filter(|s| **s != u16::MAX).count() > 300);
    }

    #[test]
    fn the_same_night_gives_the_same_floor_and_sleep_changes_it() {
        let mut save = Save::new("A", 0, 0, 9);
        let (a, b) = (build(&save, 4), build(&save, 4));
        assert!(a.tiles == b.tiles && a.props == b.props);
        save.nights += 1;
        assert!(build(&save, 4).tiles != a.tiles);
    }
}
