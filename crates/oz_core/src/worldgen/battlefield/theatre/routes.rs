//! Where the roads of a great battlefield go: each looks for the easiest way over the land from
//! one place to the next, takes to a road that is there already wherever it can, and is carried
//! over what it cannot go round.

use super::*;
use std::{cmp::Reverse, collections::BinaryHeap};

/// A grade no road takes.
const STEEPEST: f32 = 0.6;
/// What a metre on an existing road costs, next to one across country; the same over water, on
/// a bridge that is there or a new one: a second crossing beats a long way round to the first.
const ON_ROAD: f32 = 0.4;
const OVER_WATER: f32 = 3.0;
const OVER_SHALLOWS: f32 = 2.2;

/// The highest a bridge lies over water: on bluffs its roads are cut down to it (metres).
const HIGHEST: f32 = 14.0;
/// A road as it was found: its line, how wide it is, and whether it brings its own ground.
pub(super) struct Road {
    pub line: Vec<Vec2>,
    pub width: f32,
    pub dry: bool,
}

impl Road {
    /// Cut and banked into the land.
    pub fn lay(&self, scale: &Scale, levels: &Levels, natural: &dyn Fn(Vec2) -> f32) -> Lane {
        let line = evenly(&self.line, 2.0);
        let raw: Vec<f32> = line.iter().map(|p| levels.over(*p, natural(*p)).max(1.5)).collect();
        let n = line.len() as isize;
        let mut level = raw.clone();
        for _ in 0..2 {
            let was = level.clone();
            for i in 0..n {
                // (Less at the ends, which have to meet whatever is there.)
                let reach = scale.even.min(i).min(n - 1 - i);
                level[i as usize] = (i - reach..=i + reach).map(|k| was[k as usize]).sum::<f32>() / (2 * reach + 1) as f32;
            }
        }
        // No steeper than can be driven: what is too high is cut down to it, from both ends.
        for i in 1..level.len() {
            level[i] = level[i].min(level[i - 1] + scale.grade * line[i].distance(line[i - 1]));
        }
        for i in (0..level.len() - 1).rev() {
            level[i] = level[i].min(level[i + 1] + scale.grade * line[i].distance(line[i + 1]));
        }
        Lane { line, level, width: self.width }
    }
}

/// A line in steps of about `step`.
fn evenly(line: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut out = vec![line[0]];
    for w in line.windows(2) {
        let n = (w[0].distance(w[1]) / step).round().max(1.0) as usize;
        out.extend((1..=n).map(|k| w[0].lerp(w[1], k as f32 / n as f32)));
    }
    out.dedup_by(|a, b| a.distance(*b) < 0.4);
    if out.len() < 2 {
        out.push(line[line.len() - 1] + Vec2::X * 0.5);
    }
    out
}

/// Its corners cut off, twice over.
fn eased(line: &[Vec2]) -> Vec<Vec2> {
    let mut line = line.to_vec();
    for _ in 0..3 {
        if line.len() < 3 {
            break;
        }
        let mut out = vec![line[0]];
        for w in line.windows(2) {
            out.extend([w[0].lerp(w[1], 0.25), w[0].lerp(w[1], 0.75)]);
        }
        out.push(line[line.len() - 1]);
        line = out;
    }
    line
}

/// The road builders' map of the land.
pub(super) struct Works {
    scale: &'static Scale,
    side: usize,
    height: Vec<f32>,
    /// Water or worse, by square, and whether a road is on it already.
    wet: Vec<bool>,
    road: Vec<bool>,
    /// Whether a place is there: roads keep out but where they are let in.
    built: Vec<bool>,
    leaps: Vec<(usize, usize)>,
    pub roads: Vec<Road>,
    pub bridges: Vec<Bridge>,
}

impl Works {
    pub fn new(d: &Design, river: &dyn Fn(Vec2) -> f32, melt: &Melt, levels: &Levels) -> Self {
        let side = (2.0 * d.scale.half_extent / d.scale.survey) as usize + 1;
        let mut w = Self { scale: d.scale, side, height: Vec::new(), wet: Vec::new(), road: vec![false; side * side], built: Vec::new(), leaps: Vec::new(), roads: Vec::new(), bridges: Vec::new() };
        for i in 0..side * side {
            let p = w.spot(i);
            w.height.push(levels.over(p, (d.relief)(p)));
            let wet = (d.shore)(p) < d.scale.road_shore.0 || river(p) < d.scale.road_shore.1 || melt.at(p).0 < d.scale.survey * 1.1;
            w.wet.push(wet && levels.outside(p) > d.scale.survey * 0.8);
            w.built.push(levels.outside(p) < d.scale.survey * 0.6);
        }
        w.leaps = d.leaps.iter().map(|(a, b)| (w.square(Vec2::new(a.0, a.1)), w.square(Vec2::new(b.0, b.1)))).collect();
        w
    }

    fn spot(&self, i: usize) -> Vec2 {
        Vec2::new((i % self.side) as f32, (i / self.side) as f32) * self.scale.survey - self.scale.half_extent
    }

    fn square(&self, p: Vec2) -> usize {
        let at = |v: f32| (((v + self.scale.half_extent) / self.scale.survey).round().max(0.0) as usize).min(self.side - 1);
        at(p.y) * self.side + at(p.x)
    }

    fn mark(&mut self, line: &[Vec2]) {
        for p in evenly(line, 4.0) {
            let i = self.square(p);
            self.road[i] = true;
        }
    }

    /// A straight piece inside a place.
    pub fn straight(&mut self, a: Vec2, b: Vec2, width: f32) {
        self.mark(&[a, b]);
        self.roads.push(Road { line: vec![a, b], width, dry: false });
    }

    /// The nearest spot on a road that is there, if one is close.
    fn nearest(&self, p: Vec2, within: f32) -> Option<Vec2> {
        let near = self.roads.iter().flat_map(|r| r.line.windows(2)).map(|w| {
            let (a, b) = (w[0], w[1]);
            a.lerp(b, ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0))
        });
        near.min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))).filter(|q| q.distance(p) < within)
    }

    /// Joins two places: out of the gate of the one, over the land, and in at the other's.
    pub fn join(&mut self, a: &Stand, b: &Stand, width: f32, dry: bool) {
        let gate = |of: &Stand, to: Vec2| of.board.gates.iter().map(|g| of.world(*g)).min_by(|p, q| p.distance_squared(to).total_cmp(&q.distance_squared(to))).unwrap_or(of.at);
        let (from, to) = (gate(a, b.at), gate(b, a.at));
        let Some(way) = self.search(from, to, dry) else { return };
        // What of it is new: up to where it meets a road, and on from where it leaves it.
        let mut run: Vec<Vec2> = vec![from];
        let mut fresh: Vec<Vec<Vec2>> = Vec::new();
        let last = way.len() - 1;
        for (k, i) in way.iter().enumerate() {
            let p = self.spot(*i);
            let end = k == 0 || k == last;
            if self.road[*i] && !end {
                if run.len() > 1 {
                    run.push(self.nearest(p, self.scale.survey * 2.2).unwrap_or(p));
                    fresh.push(std::mem::take(&mut run));
                }
                run = vec![self.nearest(p, self.scale.survey * 2.2).unwrap_or(p)];
            } else if !end {
                run.push(p);
            }
        }
        run.push(to);
        fresh.push(run);
        for line in fresh {
            let long: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
            if line.len() >= 2 && long > self.scale.survey * 0.4 {
                self.build(&line, width, dry);
            }
        }
    }

    /// Lays a new road along `line`, with a bridge wherever it is over water.
    fn build(&mut self, line: &[Vec2], width: f32, dry: bool) {
        let wet: Vec<bool> = line.iter().map(|p| self.wet[self.square(*p)] && !dry).collect();
        let leap = |a: Vec2, b: Vec2| a.distance(b) > self.scale.survey * 4.0;
        let mut part: Vec<Vec2> = vec![line[0]];
        let mut i = 1;
        while i < line.len() {
            let over = wet[i] || leap(line[i - 1], line[i]);
            if !over || i + 1 == line.len() && !leap(line[i - 1], line[i]) {
                part.push(line[i]);
                i += 1;
                continue;
            }
            // From the last dry spot to the next.
            let mut end = i;
            while end + 1 < line.len() && wet[end] {
                end += 1;
            }
            let (a, b) = (line[i - 1], line[end]);
            // (Not a second one beside one that is there.)
            let twin = self.bridges.iter().flat_map(|o| [(o.a, o.b), (o.b, o.a)]).find(|(p, q)| p.distance(a) < self.scale.same && q.distance(b) < self.scale.same);
            let (a, b) = twin.unwrap_or((a, b));
            let height = |p: Vec2| self.height[self.square(p)];
            let deck = if wet[i] { DECK.max(height(a).min(height(b)).min(HIGHEST)) } else { (height(a) + height(b)) * 0.5 };
            let way = (b - a).normalize_or(Vec2::X);
            // (The roads run up square to it.)
            part.push(a - way * self.scale.run_up);
            part.push(a + way * 1.0);
            self.finish(&mut part, width, dry);
            if twin.is_none() {
                self.bridges.push(Bridge { a, b, width: width.max(self.scale.bridge) + if self.scale.battle { 1.0 } else { 0.0 }, deck });
                self.mark(&[a, b]);
            }
            part = vec![b - way * 1.0, b + way * self.scale.run_up];
            i = end + 1;
        }
        self.finish(&mut part, width, dry);
    }

    fn finish(&mut self, part: &mut Vec<Vec2>, width: f32, dry: bool) {
        let points = std::mem::take(part);
        if points.len() < 2 {
            return;
        }
        // Every other corner is enough: the way between them is a curve.
        let last = points.len() - 1;
        let line: Vec<Vec2> = points.iter().enumerate().filter(|(i, _)| *i < 2 || *i + 1 >= last || i % 2 == 0).map(|(_, p)| *p).collect();
        let line = eased(&line);
        self.mark(&line);
        self.roads.push(Road { line, width, dry });
    }

    /// The cheapest way from one spot to another.
    fn search(&self, from: Vec2, to: Vec2, dry: bool) -> Option<Vec<usize>> {
        const WAYS: [(isize, isize); 16] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1), (2, 1), (-2, 1), (2, -1), (-2, -1), (1, 2), (-1, 2), (1, -2), (-1, -2)];
        let (start, goal) = (self.square(from), self.square(to));
        let mut best = vec![f32::MAX; self.side * self.side];
        let mut back = vec![usize::MAX; self.side * self.side];
        let mut open = BinaryHeap::new();
        let target = self.spot(goal);
        let guess = |i: usize| (self.spot(i).distance(target) * ON_ROAD * 16.0) as u64;
        best[start] = 0.0;
        open.push((Reverse(guess(start)), start));
        while let Some((Reverse(rank), i)) = open.pop() {
            if i == goal {
                let mut way = vec![goal];
                while let Some(b) = way.last().map(|w| back[*w]).filter(|b| *b != usize::MAX) {
                    way.push(b);
                }
                way.reverse();
                return Some(way);
            }
            if rank > (best[i] * 16.0) as u64 + guess(i) + 16 {
                continue;
            }
            let (x, z) = ((i % self.side) as isize, (i / self.side) as isize);
            let step = |j: usize, cost: f32, best: &mut Vec<f32>, back: &mut Vec<usize>, open: &mut BinaryHeap<_>| {
                let total = best[i] + cost;
                if total < best[j] {
                    best[j] = total;
                    back[j] = i;
                    open.push((Reverse((total * 16.0) as u64 + guess(j)), j));
                }
            };
            for (dx, dz) in WAYS {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 4 || nz < 4 || nx >= self.side as isize - 4 || nz >= self.side as isize - 4 {
                    continue;
                }
                let j = nz as usize * self.side + nx as usize;
                let long = self.scale.survey * ((dx * dx + dz * dz) as f32).sqrt();
                let near_end = self.spot(j).distance(from) < self.scale.survey * 2.5 || self.spot(j).distance(to) < self.scale.survey * 2.5;
                let cost = if self.road[j] && self.road[i] {
                    if !self.wet[j] || !self.wet[i] { ON_ROAD } else if dry { OVER_SHALLOWS } else { OVER_WATER }
                } else if self.wet[j] || self.wet[i] {
                    if dry { OVER_SHALLOWS } else { OVER_WATER }
                } else {
                    let grade = (self.height[j] - self.height[i]).abs() / long;
                    if grade > STEEPEST {
                        continue;
                    }
                    1.0 + (grade / self.scale.easy).powi(2) * 1.4 + if self.built[j] && !near_end { 24.0 } else { 0.0 }
                };
                step(j, cost * long, &mut best, &mut back, &mut open);
            }
            for (a, b) in &self.leaps {
                if i == *a || i == *b {
                    let j = if i == *a { *b } else { *a };
                    step(j, self.spot(i).distance(self.spot(j)) * if self.scale.battle { 1.5 } else { ON_ROAD }, &mut best, &mut back, &mut open);
                }
            }
        }
        None
    }
}
