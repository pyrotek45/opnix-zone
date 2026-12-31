//! Navigation for AI on every floor: a layered walkability grid built from
//! the map and its static collision, A* search, and line-of-sight path
//! smoothing.
//!
//! Each half-metre column of the map holds one node per surface you can
//! stand on there: the ground, a stair step, an upper floor, a rooftop.
//! Neighbouring nodes connect when the height difference is a step you can
//! walk, so stairs join floors and walls with a floor above them do not.
//!
//! The grid is built once per match on the authority. Searches reuse scratch
//! buffers (generation-stamped, so nothing is cleared between searches) and a
//! per-frame budget keeps a crowd of bots from all searching at once.

use bevy::prelude::*;
use oz_core::{collide::StaticWorld, worldgen::World as GameMap};
use std::{cmp::Reverse, collections::BinaryHeap};

const CELL: f32 = 0.5;
/// The same on the great battlefields, where half a metre would be a hundred million columns.
const COARSE_CELL: f32 = 0.75;
/// Maps wider than this (from the middle) get it.
const COARSE_FROM: f32 = 1000.0;
const CLEARANCE: f32 = 0.3;
/// Tallest height change between neighbouring nodes: two stair steps can fall in one half-metre.
const MAX_RISE: f32 = 0.65;
const HEADROOM: f32 = 1.7;
const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;
const MAX_EXPANDED: usize = 150_000;

#[derive(Resource, Default)]
pub struct Nav {
    half: f32,
    /// How wide a column is.
    cell: f32,
    side: usize,
    /// Nodes of column `c` are `start[c]..start[c + 1]`, lowest first.
    start: Vec<u32>,
    /// Standing height of each node.
    floor: Vec<f32>,
    /// Column of each node.
    column: Vec<u32>,
    /// Ladders: (foot node, roof node, climb cost). Bots climb up them, and come back down
    /// the short ones by dropping off the edge.
    links: Vec<(u32, u32, u32, bool)>,
    /// Which walkable region each node is in (connected without ladders). A search for a
    /// goal no region it can reach holds (a rooftop with no way up) fails at once instead
    /// of flooding the whole grid, which bots chasing someone up there did every frame.
    region: Vec<u32>,
    /// Nodes a ladder leaves from (its foot, or the roof of one you can drop back off), so
    /// a search only looks through the ladders where there is one.
    linked: Vec<bool>,
    /// For each region a ladder leaves from, every region a search could get to from it,
    /// sorted. Any other region reaches only itself.
    reach: std::collections::HashMap<u32, Vec<u32>>,
    /// Very large maps: a sparse web of waypoints, so a walk across the whole map is a search
    /// over a few thousand of them instead of a million half-metre cells.
    web: Option<Web>,
    /// Nodes something put up during the match stands on (field works): no way through.
    shut: Vec<bool>,
    /// The boxes behind `shut`.
    works: Vec<oz_core::collide::Aabb>,
}

/// Waypoints every [`WEB_CELL`] metres, each linked to the neighbours it can walk straight to.
struct Web {
    side: usize,
    /// The grid node of each waypoint (`u32::MAX`: nowhere to stand there).
    node: Vec<u32>,
    /// Which of [`NEIGHBOURS`] each waypoint walks straight to.
    links: Vec<u8>,
}

impl Web {
    /// Drops the waypoints that hang together with only a few others, a walled yard say: they
    /// lead nowhere, and the way out of there is a short search.
    fn forget_pockets(&mut self) {
        const POCKET: usize = 60;
        let mut seen = vec![false; self.node.len()];
        for first in 0..self.node.len() {
            if seen[first] || self.links[first] == 0 {
                continue;
            }
            seen[first] = true;
            let mut group = vec![first];
            let mut next = 0;
            while let Some(&i) = group.get(next) {
                next += 1;
                for (_, (dx, dz)) in NEIGHBOURS.iter().enumerate().filter(|(k, _)| self.links[i] & (1 << k) != 0) {
                    let j = (i as i32 + dz * self.side as i32 + dx) as usize;
                    if !seen[j] {
                        seen[j] = true;
                        group.push(j);
                    }
                }
            }
            if group.len() < POCKET {
                group.into_iter().for_each(|i| self.links[i] = 0);
            }
        }
    }
}

const WEB_CELL: f32 = 5.0;
/// Maps wider than this (from the middle) get a [`Web`].
const WEB_FROM: f32 = 200.0;
/// Walks longer than this go by the web.
const FAR: f32 = 45.0;
const NEIGHBOURS: [(i32, i32); 8] = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];

/// Every walkable floor reachable in each half-metre column (see [`Nav::reach_floors`]): the
/// ground, and on maps with storeys, each floor above it.
#[derive(Clone, Debug, Default)]
pub struct ReachGrid {
    half: f32,
    cell: f32,
    side: usize,
    /// Floors of column `c` are `floors[start[c]..start[c + 1]]`, lowest first.
    start: Vec<u32>,
    floors: Vec<f32>,
}

impl ReachGrid {
    fn columns_near(&self, p: Vec2, radius: f32) -> impl Iterator<Item = &[f32]> + '_ {
        let r = if self.side == 0 { -1 } else { (radius / self.cell).ceil() as i32 };
        let cx = ((p.x + self.half) / self.cell).floor() as i32;
        let cz = ((p.y + self.half) / self.cell).floor() as i32;
        (-r..=r).flat_map(move |dz| (-r..=r).map(move |dx| (cx + dx, cz + dz))).filter(|&(x, z)| x >= 0 && z >= 0 && (x as usize) < self.side && (z as usize) < self.side).map(|(x, z)| {
                let c = z as usize * self.side + x as usize;
                &self.floors[self.start[c] as usize..self.start[c + 1] as usize]
            })
    }

    /// The highest reachable floor within `radius` metres of `p` (`NEG_INFINITY` if none).
    pub fn highest_near(&self, p: Vec2, radius: f32) -> f32 {
        self.columns_near(p, radius).filter_map(|f| f.last().copied()).fold(f32::NEG_INFINITY, f32::max)
    }

    /// Is there a reachable floor within `radius` metres of `p`, between heights `low` and `high`?
    pub fn any_near(&self, p: Vec2, radius: f32, low: f32, high: f32) -> bool {
        self.columns_near(p, radius).flatten().any(|y| (low..=high).contains(y))
    }

    /// The highest reachable floor within `radius` metres of `p` that is no higher than `p`
    /// itself (`NEG_INFINITY` if none): the storey someone standing at `p` is on.
    pub fn highest_below(&self, p: Vec3, radius: f32) -> f32 {
        self.columns_near(p.xz(), radius).flat_map(|f| f.iter().copied().filter(|y| *y <= p.y + 0.05)).fold(f32::NEG_INFINITY, f32::max)
    }
}

/// Reusable A* buffers.
#[derive(Resource, Default)]
pub struct NavScratch {
    stamp: Vec<u32>,
    generation: u32,
    cost: Vec<u32>,
    came: Vec<u32>,
    closed: Vec<u32>,
    open: BinaryHeap<Reverse<(u32, u32)>>,
}

/// Searches there are for a few bots, each frame.
const SEARCHES: u32 = 3;

/// Searches allowed this frame; refilled every frame.
#[derive(Resource)]
pub struct NavBudget(pub u32);

impl Default for NavBudget {
    fn default() -> Self {
        Self(SEARCHES)
    }
}

/// The more bots there are, the more searches they share: none waits long for its way.
pub fn refill_budget(mut budget: ResMut<NavBudget>, bots: Query<(), With<crate::bots::Bot>>) {
    const BOTS_A_SEARCH: u32 = 12;
    budget.0 = (bots.iter().len() as u32).div_ceil(BOTS_A_SEARCH).max(SEARCHES);
}

impl Nav {
    pub fn build(map: &GameMap, statics: &StaticWorld) -> Nav {
        let half = map.recipe.half_extent - 4.0;
        let cell = if half > COARSE_FROM { COARSE_CELL } else { CELL };
        let side = (2.0 * half / cell) as usize;
        // Rows of the map at a time; a big map's are shared out over the cores.
        let survey = |rows: std::ops::Range<usize>| {
            let mut start = Vec::with_capacity(rows.len() * side + 1);
            let mut floor: Vec<f32> = Vec::new();
            let mut column = Vec::new();
            let mut heights: Vec<f32> = Vec::new();
            for z in rows {
                for x in 0..side {
                    start.push(floor.len() as u32);
                    let p = Vec2::new(-half + (x as f32 + 0.5) * cell, -half + (z as f32 + 0.5) * cell);
                    if !map.in_bounds(p.x, p.y) {
                        continue;
                    }
                    // Nobody gets up into the cliffs, nor stands with a shoulder in them.
                    // (A bridge over them is another matter.)
                    let cliff = map.cut_off(p);
                    let terrain = map.height(p.x, p.y);
                    let wade_limit = map.water - oz_core::worldgen::WADE_DEPTH;
                    heights.clear();
                    // (Lava is not walked through; a bridge over it is.)
                    let molten = map.molten(p).filter(|top| terrain < *top);
                    if terrain >= wade_limit && molten.is_none() {
                        heights.push(terrain);
                    }
                    heights.extend(statics.tops_at(p.x, p.y).into_iter().filter(|top| *top >= wade_limit && *top > terrain - 0.05 && molten.is_none_or(|hot| *top > hot)));
                    if cliff {
                        heights.retain(|h| *h > terrain + 1.5);
                    }
                    heights.sort_by(f32::total_cmp);
                    // Surfaces closer together than a step are one surface: you stand on the higher.
                    let mut merged: Vec<f32> = Vec::new();
                    for h in heights.iter().copied() {
                        match merged.last_mut() {
                            Some(last) if h - *last < oz_core::collide::STEP => *last = h,
                            _ => merged.push(h),
                        }
                    }
                    for h in merged {
                        if !statics.blocked(p.x, p.y, h, HEADROOM, CLEARANCE) {
                            floor.push(h);
                            column.push((z * side + x) as u32);
                        }
                    }
                }
            }
            (start, floor, column)
        };
        let hands = if side > 600 { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8) } else { 1 };
        let band = side.div_ceil(hands).max(1);
        let bands: Vec<_> = std::thread::scope(|s| {
            let threads: Vec<_> = (0..hands).map(|k| s.spawn(move || survey((k * band).min(side)..((k + 1) * band).min(side)))).collect();
            threads.into_iter().map(|t| t.join().expect("no survey panics")).collect()
        });
        let mut start = Vec::with_capacity(side * side + 1);
        let (mut floor, mut column) = (Vec::new(), Vec::new());
        for (starts, floors, columns) in bands {
            let base = floor.len() as u32;
            start.extend(starts.into_iter().map(|s: u32| s + base));
            floor.extend(floors);
            column.extend(columns);
        }
        start.push(floor.len() as u32);
        let mut nav = Nav { half, cell, side, start, floor, column, links: Vec::new(), region: Vec::new(), linked: Vec::new(), reach: Default::default(), web: None, shut: Vec::new(), works: Vec::new() };
        nav.shut = vec![false; nav.floor.len()];
        nav.region = nav.regions();
        for ladder in &map.ladders {
            let out = Vec3::new(ladder.out.x, 0.0, ladder.out.y);
            let foot = ladder.foot + out * crate::player::LADDER_STANDOFF;
            let roof = Vec3::new(ladder.foot.x, ladder.top, ladder.foot.z) - out * 0.9;
            let bottom = nav.column_at(foot.xz()).and_then(|c| nav.nodes(c).min_by(|a, b| (nav.floor[*a] - foot.y).abs().total_cmp(&(nav.floor[*b] - foot.y).abs())));
            let top = nav.column_at(roof.xz()).and_then(|c| nav.nodes(c).find(|n| (nav.floor[*n] - ladder.top).abs() < 0.4));
            if let (Some(bottom), Some(top)) = (bottom, top)
                && (nav.floor[bottom] - foot.y).abs() < 0.8
            {
                let climb = ((ladder.top - foot.y).max(0.0) / cell) as u32 * STRAIGHT * 2 + STRAIGHT;
                // Dropping back down is only sensible off a low roof.
                let drop = ladder.top - foot.y < 4.5;
                nav.links.push((bottom as u32, top as u32, climb, drop));
            }
        }
        nav.linked = vec![false; nav.floor.len()];
        for &(bottom, top, _, drop) in &nav.links {
            nav.linked[bottom as usize] = true;
            if drop {
                nav.linked[top as usize] = true;
            }
        }
        let sources: Vec<u32> = nav.links.iter().flat_map(|&(b, t, _, drop)| [Some(nav.region[b as usize]), drop.then_some(nav.region[t as usize])]).flatten().collect();
        for region in sources {
            if !nav.reach.contains_key(&region) {
                let mut set = nav.flood_regions(region);
                set.sort_unstable();
                nav.reach.insert(region, set);
            }
        }
        if half > WEB_FROM {
            nav.web = Some(nav.weave(map.war.as_ref().map_or(&[], |w| &w.bridges)));
        }
        nav
    }

    fn weave(&self, bridges: &[oz_core::worldgen::battlefield::Bridge]) -> Web {
        let side = (2.0 * self.half / WEB_CELL) as usize;
        // The one big region is the outdoors.
        let mut sizes = std::collections::HashMap::<u32, usize>::new();
        for r in &self.region {
            *sizes.entry(*r).or_default() += 1;
        }
        let home = sizes.into_iter().max_by_key(|(r, n)| (*n, *r)).map_or(0, |(r, _)| r);
        let reach = (WEB_CELL / self.cell * 0.4) as i32;
        let node: Vec<u32> = (0..side * side)
            .map(|i| {
                let p = Vec2::new(-self.half + ((i % side) as f32 + 0.5) * WEB_CELL, -self.half + ((i / side) as f32 + 0.5) * WEB_CELL);
                // (On a bridge they keep to its middle line, whichever way it runs.)
                if let Some((deck, on)) = bridges.iter().find_map(|b| b.along(p, WEB_CELL * 2.0).map(|(on, _)| (b.deck, on)))
                    && let Some(n) = self.column_at(on).and_then(|c| self.nodes(c).find(|n| self.region[*n] == home && (self.floor[*n] - deck).abs() < 0.5))
                {
                    return n as u32;
                }
                let Some(c) = self.column_at(p) else { return u32::MAX };
                let (cx, cz) = ((c % self.side) as i32, (c / self.side) as i32);
                let open = |x: i32, z: i32| {
                    (x >= 0 && z >= 0 && x < self.side as i32 && z < self.side as i32).then(|| self.nodes(z as usize * self.side + x as usize).find(|n| self.region[*n] == home)).flatten()
                };
                let mut best = (i32::MIN, u32::MAX);
                for dz in -reach..=reach {
                    for dx in -reach..=reach {
                        let Some(n) = open(cx + dx, cz + dz) else { continue };
                        // The middle of the cell for choice, but clear of whatever stands there.
                        let room = NEIGHBOURS.iter().filter(|(a, b)| open(cx + dx + a * 2, cz + dz + b * 2).is_some_and(|m| (self.floor[m] - self.floor[n]).abs() < 1.4)).count() as i32;
                        let score = room * 6 - dx.abs() - dz.abs();
                        if score > best.0 {
                            best = (score, n as u32);
                        }
                    }
                }
                best.1
            })
            .collect();
        let mut web = Web { side, links: vec![0u8; node.len()], node };
        for i in 0..web.node.len() {
            web.links[i] = self.web_links(&web, i);
        }
        web.forget_pockets();
        web
    }

    /// Which neighbours waypoint `i` walks straight to.
    fn web_links(&self, web: &Web, i: usize) -> u8 {
        let (side, node) = (web.side, &web.node);
        let mut links = 0;
            for (k, (dx, dz)) in NEIGHBOURS.iter().enumerate() {
                let (x, z) = ((i % side) as i32 + dx, (i / side) as i32 + dz);
                if node[i] == u32::MAX || x < 0 || z < 0 || x >= side as i32 || z >= side as i32 {
                    continue;
                }
                let j = z as usize * side + x as usize;
                if node[j] != u32::MAX && self.line_clear(self.center(node[i] as usize), self.center(node[j] as usize)) {
                    links |= 1 << k;
                }
            }
        links
    }

    /// Closes the ground these boxes stand on (and opens what the last lot did): walkers and
    /// waypoints go round them.
    pub fn shut_off(&mut self, works: Vec<oz_core::collide::Aabb>) {
        let before = std::mem::replace(&mut self.works, works);
        let after = std::mem::take(&mut self.works);
        let mut touched: Vec<Vec2> = Vec::new();
        for (boxes, shut) in [(&before, false), (&after, true)] {
            for b in boxes.iter().filter(|b| shut || !after.contains(b)) {
                touched.push(b.center.xz());
                let r = ((b.reach().x.max(b.reach().z) + CLEARANCE) / self.cell).ceil() as i32 + 1;
                let Some(c) = self.column_at(b.center.xz()) else { continue };
                let (cx, cz) = ((c % self.side) as i32, (c / self.side) as i32);
                for (x, z) in (-r..=r).flat_map(|dz| (-r..=r).map(move |dx| (cx + dx, cz + dz))) {
                    if x < 0 || z < 0 || x >= self.side as i32 || z >= self.side as i32 {
                        continue;
                    }
                    let column = z as usize * self.side + x as usize;
                    for n in self.nodes(column) {
                        let p = self.center(n);
                        if b.touches(p.x, p.z, CLEARANCE) && b.bottom() < p.y + HEADROOM && b.top() > p.y + oz_core::collide::STEP {
                            self.shut[n] = shut;
                        }
                    }
                }
            }
        }
        self.works = after;
        if let Some(mut web) = self.web.take() {
            for i in 0..web.node.len() {
                if web.node[i] == u32::MAX {
                    continue;
                }
                let p = self.center(web.node[i] as usize).xz();
                if touched.iter().any(|t| t.distance_squared(p) < 12.0 * 12.0) {
                    web.links[i] = if self.shut[web.node[i] as usize] { 0 } else { self.web_links(&web, i) };
                }
            }
            self.web = Some(web);
        }
    }

    /// The waypoint to join the web at from `p`: the nearest one it can walk straight to, else
    /// just the nearest.
    fn web_near(&self, web: &Web, p: Vec3) -> Option<usize> {
        let (cx, cz) = (((p.x + self.half) / WEB_CELL) as i32, ((p.z + self.half) / WEB_CELL) as i32);
        let mut near: Vec<(f32, usize)> = (-3..=3)
            .flat_map(|dz| (-3..=3).map(move |dx| (cx + dx, cz + dz)))
            .filter(|&(x, z)| x >= 0 && z >= 0 && x < web.side as i32 && z < web.side as i32)
            .map(|(x, z)| z as usize * web.side + x as usize)
            .filter(|i| web.links[*i] != 0)
            .map(|i| (self.center(web.node[i] as usize).distance(p), i))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.iter().take(8).find(|(_, i)| self.line_clear(p, self.center(web.node[*i] as usize))).or(near.first()).map(|(_, i)| *i)
    }

    /// A walk right across a very large map: over the web, with a short search at each end.
    fn path_far(&self, scratch: &mut NavScratch, web: &Web, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
        let (start, goal) = (self.web_near(web, from)?, self.web_near(web, to)?);
        let at = |i: usize| self.center(web.node[i] as usize);
        let end = at(goal);
        let mut cost = vec![f32::MAX; web.node.len()];
        let mut came = vec![u32::MAX; web.node.len()];
        let mut open = BinaryHeap::new();
        cost[start] = 0.0;
        open.push(Reverse((0u32, start as u32)));
        while let Some(Reverse((_, i))) = open.pop() {
            let i = i as usize;
            if i == goal {
                break;
            }
            let here = at(i);
            for (dx, dz) in NEIGHBOURS.iter().enumerate().filter(|(k, _)| web.links[i] & (1 << k) != 0).map(|(_, n)| n) {
                let j = (i as i32 + dz * web.side as i32 + dx) as usize;
                let there = at(j);
                // Uphill is slower going.
                let total = cost[i] + here.distance(there) + (there.y - here.y).max(0.0) * 1.5;
                if total < cost[j] {
                    cost[j] = total;
                    came[j] = i as u32;
                    open.push(Reverse((((total + there.distance(end)) * 16.0) as u32, j as u32)));
                }
            }
        }
        if cost[goal] == f32::MAX {
            return None;
        }
        let mut stops = vec![goal];
        while stops.last() != Some(&start) {
            stops.push(came[*stops.last()?] as usize);
        }
        stops.reverse();
        let mut path = self.path(scratch, from, at(start))?;
        let (mut anchor, mut i) = (at(start), 1);
        while i < stops.len() {
            let furthest = (i..stops.len().min(i + 9)).rev().find(|j| self.line_clear(anchor, at(stops[*j]))).unwrap_or(i);
            anchor = at(stops[furthest]);
            path.push(anchor);
            i = furthest + 1;
        }
        path.extend(self.path(scratch, end, to)?);
        Some(path)
    }

    /// Labels every node with its region: nodes joined by any step a search could take
    /// (in either direction, so a region is never split that a search could cross).
    fn regions(&self) -> Vec<u32> {
        fn root(parent: &mut [u32], mut n: u32) -> u32 {
            while parent[n as usize] != n {
                parent[n as usize] = parent[parent[n as usize] as usize];
                n = parent[n as usize];
            }
            n
        }
        let mut parent: Vec<u32> = (0..self.floor.len() as u32).collect();
        let side = self.side as i32;
        for node in 0..self.floor.len() {
            let c = self.column[node] as usize;
            let (cx, cz) = ((c % self.side) as i32, (c / self.side) as i32);
            for (dx, dz) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                let (x, z) = (cx + dx, cz + dz);
                if x < 0 || z < 0 || x >= side || z >= side {
                    continue;
                }
                let column = (z * side + x) as usize;
                // Both ways round: what this node steps to, and what steps back to it.
                let forward = self.step_into(column, self.floor[node]);
                let back = self.nodes(column).filter(|n| self.step_into(c, self.floor[*n]) == Some(node));
                for other in forward.into_iter().chain(back) {
                    let (a, b) = (root(&mut parent, node as u32), root(&mut parent, other as u32));
                    parent[a.max(b) as usize] = a.min(b);
                }
            }
        }
        (0..parent.len() as u32).map(|n| root(&mut parent, n)).collect()
    }

    /// Could a search get from region `from` to region `to`, walking and taking ladders
    /// (up any, back down the short ones)?
    fn reachable(&self, from: u32, to: u32) -> bool {
        from == to || self.reach.get(&from).is_some_and(|set| set.binary_search(&to).is_ok())
    }

    /// Every region a search could get to from `from` by walking and ladders.
    fn flood_regions(&self, from: u32) -> Vec<u32> {
        let mut seen = vec![from];
        let mut i = 0;
        while let Some(&at) = seen.get(i) {
            for &(bottom, top, _, drop) in &self.links {
                let (low, high) = (self.region[bottom as usize], self.region[top as usize]);
                for next in [(low == at).then_some(high), (drop && high == at).then_some(low)].into_iter().flatten() {
                    if !seen.contains(&next) {
                        seen.push(next);
                    }
                }
            }
            i += 1;
        }
        seen
    }

    /// For every column, every floor anyone standing at `from` can walk to there: the floors a
    /// crowd on foot can reach. Horde uses it to keep players off
    /// perches nothing could ever climb up to.
    pub fn reach_floors(&self, from: Vec3) -> ReachGrid {
        let columns = self.side * self.side;
        let mut start = vec![0u32; columns + 1];
        let mut floors = Vec::new();
        let home = self.nearest(from).map(|n| self.region[n]);
        for c in 0..columns {
            start[c] = floors.len() as u32;
            if let Some(home) = home {
                // Nodes of a column are lowest first already.
                floors.extend(self.nodes(c).filter(|n| self.reachable(home, self.region[*n])).map(|n| self.floor[n]));
            }
        }
        start[columns] = floors.len() as u32;
        ReachGrid { half: self.half, cell: self.cell, side: self.side, start, floors }
    }


    pub fn walkable_cells(&self) -> usize {
        self.floor.len()
    }

    pub(crate) fn roof_routes(&self) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        self.links.iter().map(|&(foot, roof, _, _)| (self.center(foot as usize), self.center(roof as usize)))
    }

    fn column_at(&self, p: Vec2) -> Option<usize> {
        let x = ((p.x + self.half) / self.cell).floor();
        let z = ((p.y + self.half) / self.cell).floor();
        (x >= 0.0 && z >= 0.0 && (x as usize) < self.side && (z as usize) < self.side).then(|| z as usize * self.side + x as usize)
    }

    fn nodes(&self, column: usize) -> std::ops::Range<usize> {
        self.start[column] as usize..self.start[column + 1] as usize
    }

    pub(crate) fn center(&self, node: usize) -> Vec3 {
        let c = self.column[node] as usize;
        Vec3::new(-self.half + ((c % self.side) as f32 + 0.5) * self.cell, self.floor[node], -self.half + ((c / self.side) as f32 + 0.5) * self.cell)
    }

    /// The node in `column` you can step to from height `from`, if any.
    fn step_into(&self, column: usize, from: f32) -> Option<usize> {
        self.nodes(column).filter(|n| !self.shut[*n] && (self.floor[*n] - from).abs() <= MAX_RISE).min_by(|a, b| (self.floor[*a] - from).abs().total_cmp(&(self.floor[*b] - from).abs()))
    }

    /// Can someone standing at `from` walk (and climb ladders) to stand right at `to`: a
    /// surface under it within a step, and a way there? False for a roof with no way up, a
    /// pocket walled off, or a point in the air or inside something.
    pub fn reaches(&self, from: Vec3, to: Vec3) -> bool {
        let (Some(start), Some(goal)) = (self.nearest(from), self.nearest(to)) else { return false };
        let at = self.center(goal);
        at.xz().distance(to.xz()) < self.cell * 1.5 && (self.floor[goal] - to.y).abs() < 0.6 && self.reachable(self.region[start], self.region[goal])
    }

    /// Is there a surface to stand on near this point (at about its height)?
    pub fn walkable(&self, p: Vec3) -> bool {
        self.column_at(p.xz()).is_some_and(|c| self.nodes(c).any(|n| (self.floor[n] - p.y).abs() < 1.0))
    }

    /// The closest node within a few metres, preferring the same floor.
    fn nearest(&self, p: Vec3) -> Option<usize> {
        let c = self.column_at(p.xz())?;
        let (cx, cz) = ((c % self.side) as i32, (c / self.side) as i32);
        let score = |n: usize| {
            let at = self.center(n);
            let dy = at.y - p.y;
            // Being under the point is fine (we fall); being well above it is not.
            at.xz().distance_squared(p.xz()) + if dy > 0.6 { dy * dy * 25.0 } else { dy * dy * 2.0 }
        };
        let mut best: Option<(f32, usize)> = None;
        for radius in 0..12i32 {
            for dz in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs() != radius && dz.abs() != radius {
                        continue;
                    }
                    let (x, z) = (cx + dx, cz + dz);
                    if x < 0 || z < 0 || x >= self.side as i32 || z >= self.side as i32 {
                        continue;
                    }
                    for n in self.nodes(z as usize * self.side + x as usize).filter(|n| !self.shut[*n]) {
                        let s = score(n);
                        if best.is_none_or(|(bs, _)| s < bs) {
                            best = Some((s, n));
                        }
                    }
                }
            }
            // Anything found within this ring beats anything further out.
            if best.is_some_and(|(s, _)| s < ((radius + 1) as f32 * self.cell).powi(2)) {
                break;
            }
        }
        best.map(|(_, n)| n)
    }

    /// Can you walk straight from `a` to `b` (staying on walkable ground, stepping
    /// only up and down steps)?
    pub fn line_clear(&self, a: Vec3, b: Vec3) -> bool {
        let Some(mut node) = self.nearest(a) else { return false };
        let span = b.xz() - a.xz();
        let steps = (span.length() / (self.cell * 0.35)).ceil().max(1.0) as usize;
        for i in 1..=steps {
            let p = a.xz() + span * (i as f32 / steps as f32);
            let Some(column) = self.column_at(p) else { return false };
            if self.column[node] as usize == column {
                continue;
            }
            match self.step_into(column, self.floor[node]) {
                Some(next) => node = next,
                None => return false,
            }
        }
        (self.floor[node] - b.y).abs() < 1.2
    }

    /// A path to `to`, or when nothing walks right up to it (someone up on a crate or a
    /// machine with no way onto it), to the floor beside it that `from` can get to: as close
    /// as possible, and no more than `climb` below it if there is such a floor.
    pub fn path_toward(&self, scratch: &mut NavScratch, from: Vec3, to: Vec3, climb: f32) -> Option<Vec<Vec3>> {
        if let Some(path) = self.path(scratch, from, to) {
            return Some(path);
        }
        let start = self.nearest(from)?;
        let home = self.region[start];
        let c = self.column_at(to.xz())?;
        let (cx, cz) = ((c % self.side) as i32, (c / self.side) as i32);
        let mut best: Option<(f32, usize)> = None;
        for dz in -6..=6i32 {
            for dx in -6..=6i32 {
                let (x, z) = (cx + dx, cz + dz);
                if x < 0 || z < 0 || x >= self.side as i32 || z >= self.side as i32 {
                    continue;
                }
                for n in self.nodes(z as usize * self.side + x as usize) {
                    let gap = to.y - self.floor[n];
                    if gap < -0.3 || !self.reachable(home, self.region[n]) {
                        continue;
                    }
                    let score = self.center(n).xz().distance(to.xz()) + if gap > climb { 10.0 + gap } else { 0.0 };
                    if best.is_none_or(|(s, _)| score < s) {
                        best = Some((score, n));
                    }
                }
            }
        }
        let (_, node) = best?;
        self.path(scratch, from, self.center(node))
    }

    /// A* from `from` to `to`, then smoothed to as few straight legs as possible.
    pub fn path(&self, scratch: &mut NavScratch, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
        let (start, goal) = (self.nearest(from)?, self.nearest(to)?);
        if start == goal {
            return Some(vec![to]);
        }
        if !self.reachable(self.region[start], self.region[goal]) {
            return None;
        }
        let endpoint = self.center(goal);
        if self.line_clear(from, endpoint) {
            // String-pulling would leave this same direct leg. Skip A* in open space.
            let mut path = Vec::with_capacity(2);
            path.push(endpoint);
            if self.walkable(to) && self.line_clear(endpoint, to) {
                path.push(to);
            }
            return Some(path);
        }
        if let Some(web) = &self.web
            && from.xz().distance(to.xz()) > FAR
            && let Some(path) = self.path_far(scratch, web, from, to)
        {
            return Some(path);
        }
        let n = self.floor.len();
        if scratch.stamp.len() != n {
            *scratch = NavScratch { stamp: vec![0; n], cost: vec![0; n], came: vec![0; n], closed: vec![0; n], ..Default::default() };
        }
        scratch.generation = scratch.generation.wrapping_add(1).max(1);
        let generation = scratch.generation;
        let side = self.side as i32;
        let goal_column = self.column[goal] as usize;
        let goal_xz = ((goal_column % self.side) as i32, (goal_column / self.side) as i32);
        let goal_y = self.floor[goal];
        let heuristic = |node: usize| {
            let c = self.column[node] as usize;
            let (dx, dz) = (((c % self.side) as i32 - goal_xz.0).unsigned_abs(), ((c / self.side) as i32 - goal_xz.1).unsigned_abs());
            // Changing floors costs at least the climb.
            let climb = ((self.floor[node] - goal_y).abs() / self.cell * STRAIGHT as f32 * 0.5) as u32;
            STRAIGHT * dx.max(dz) + (DIAGONAL - STRAIGHT) * dx.min(dz) + climb
        };

        scratch.open.clear();
        scratch.stamp[start] = generation;
        scratch.cost[start] = 0;
        scratch.came[start] = start as u32;
        scratch.open.push(Reverse((heuristic(start), start as u32)));
        let mut expanded = 0;
        let mut found = false;
        while let Some(Reverse((_, current))) = scratch.open.pop() {
            let current = current as usize;
            if scratch.closed[current] == generation {
                continue;
            }
            scratch.closed[current] = generation;
            if current == goal {
                found = true;
                break;
            }
            expanded += 1;
            if expanded > MAX_EXPANDED {
                break;
            }
            let here = self.floor[current];
            let c = self.column[current] as usize;
            let (cx, cz) = ((c % self.side) as i32, (c / self.side) as i32);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (x, z) = (cx + dx, cz + dz);
                if x < 0 || z < 0 || x >= side || z >= side {
                    continue;
                }
                let Some(next) = self.step_into((z * side + x) as usize, here) else { continue };
                let diagonal = dx != 0 && dz != 0;
                // No cutting corners past walls.
                if diagonal && (self.step_into((cz * side + x) as usize, here).is_none() || self.step_into((z * side + cx) as usize, here).is_none()) {
                    continue;
                }
                let cost = scratch.cost[current] + if diagonal { DIAGONAL } else { STRAIGHT };
                if scratch.stamp[next] != generation || cost < scratch.cost[next] {
                    scratch.stamp[next] = generation;
                    scratch.cost[next] = cost;
                    scratch.came[next] = current as u32;
                    scratch.open.push(Reverse((cost + heuristic(next), next as u32)));
                }
            }
            // Up a ladder (or back down a short one).
            let ladders: &[(u32, u32, u32, bool)] = if self.linked[current] { &self.links } else { &[] };
            for &(bottom, top, climb, drop) in ladders {
                let next = if bottom as usize == current {
                    top as usize
                } else if drop && top as usize == current {
                    bottom as usize
                } else {
                    continue;
                };
                let cost = scratch.cost[current] + climb;
                if scratch.stamp[next] != generation || cost < scratch.cost[next] {
                    scratch.stamp[next] = generation;
                    scratch.cost[next] = cost;
                    scratch.came[next] = current as u32;
                    scratch.open.push(Reverse((cost + heuristic(next), next as u32)));
                }
            }
        }
        if !found {
            return None;
        }

        let mut nodes = vec![goal];
        let mut at = goal;
        while at != start {
            at = scratch.came[at] as usize;
            nodes.push(at);
        }
        nodes.reverse();

        // String-pull: from each anchor, jump to the furthest node still in straight sight.
        let points: Vec<Vec3> = nodes.iter().map(|n| self.center(*n)).collect();
        let mut smooth = Vec::new();
        let mut anchor = from;
        let mut i = 0;
        while i < points.len() {
            let mut furthest = i;
            for j in (i..points.len()).rev() {
                if self.line_clear(anchor, points[j]) {
                    furthest = j;
                    break;
                }
            }
            anchor = points[furthest];
            smooth.push(anchor);
            i = furthest + 1;
        }
        if self.walkable(to) && smooth.last().is_some_and(|last| self.line_clear(*last, to)) {
            smooth.push(to);
        }
        Some(smooth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_core::{
        collide::Aabb,
        worldgen::{Biome, Layout, WorldRecipe},
    };

    #[test]
    fn crosses_a_whole_battlefield_quickly() {
        cross(Layout::Battlefield);
    }

    #[test]
    fn crosses_the_whole_coast_quickly() {
        cross(Layout::BrokenCoast);
    }

    #[test]
    fn crosses_the_snow() {
        cross(Layout::WhiteRidge);
    }

    #[test]
    fn crosses_the_desert() {
        cross(Layout::DustBasin);
    }

    #[test]
    fn crosses_round_the_volcano() {
        cross(Layout::CinderBay);
    }

    #[test]
    fn crosses_the_atoll() {
        cross(Layout::CoralRing);
    }

    #[test]
    fn crosses_between_the_cities() {
        cross(Layout::TwinCities);
    }

    fn cross(layout: Layout) {
        let map = GameMap::generate(WorldRecipe::war(layout, Biome::IronShoals, oz_core::worldgen::Weather::Clear));
        let mut statics = StaticWorld::new(map.recipe.half_extent);
        for aabb in map.solids() {
            statics.add(aabb);
        }
        let built = std::time::Instant::now();
        let nav = Nav::build(&map, &statics);
        eprintln!("built in {:?}: {} nodes", built.elapsed(), nav.walkable_cells());
        let war = map.war.as_ref().unwrap();
        let ground = |p: Vec2| map.ground(p.x, p.y);
        let mut stops: Vec<(String, Vec3)> = war.points.iter().map(|(n, p)| (n.to_string(), ground(*p))).collect();
        stops.extend([0, 1].map(|t| (format!("base {t}"), ground(map.team_spawns[t][0]))));
        // (A few of the pads of a great map: they stand in rows.)
        stops.extend(war.pads.iter().enumerate().filter(|(i, _)| !layout.is_great() || i % 5 == 0).map(|(i, p)| (format!("pad {i}"), ground(p.at))));
        let mut scratch = NavScratch::default();
        let (mut worst, mut searches, mut total) = (std::time::Duration::ZERO, 0, std::time::Duration::ZERO);
        for (a, from) in &stops {
            for (b, to) in stops.iter().filter(|(b, _)| b != a) {
                let began = std::time::Instant::now();
                let path = nav.path(&mut scratch, *from, *to).unwrap_or_else(|| panic!("no way from {a} to {b}"));
                let took = began.elapsed();
                worst = worst.max(took);
                total += took;
                searches += 1;
                let mut at = *from;
                let mut length = 0.0;
                for p in &path {
                    assert!(nav.line_clear(at, *p) || at.distance(*p) < 1.5, "{a} to {b}: blocked leg {at:?} -> {p:?}");
                    length += at.distance(*p);
                    at = *p;
                }
                assert!(at.xz().distance(to.xz()) < 2.0, "{a} to {b} stops short at {at:?}");
                let straight = from.distance(*to);
                // (The great maps have mesas and mountains to go round.)
                let round = if layout.is_great() { 2.6 } else { 1.9 };
                assert!(length < straight * round + 60.0, "{a} to {b}: {length} m for {straight} m");
            }
        }
        eprintln!("{searches} searches: mean {:?}, worst {worst:?}", total / searches);
    }

    #[test]
    fn finds_a_way_around_a_wall_and_through_the_town() {
        let map = GameMap::generate(WorldRecipe::town(9, Biome::IronShoals));
        let mut statics = StaticWorld::new(map.recipe.half_extent);
        for aabb in map.solids() {
            statics.add(aabb);
        }
        let nav = Nav::build(&map, &statics);
        let mut scratch = NavScratch::default();
        assert!(nav.walkable_cells() > 5_000);
        let ground = |p: Vec2| Vec3::new(p.x, map.height(p.x, p.y), p.y);
        let (a, b) = (ground(map.team_spawns[0][2]), ground(map.team_spawns[1][2]));
        let path = nav.path(&mut scratch, a, b).expect("bases must be connected");
        assert!(path.len() >= 2 && path.last().unwrap().xz().distance(b.xz()) < 1.5);
        // Every leg of the smoothed path is walkable in a straight line.
        let mut at = a;
        for p in &path {
            assert!(nav.line_clear(at, *p) || at.distance(*p) < 1.5, "blocked leg {at:?} -> {p:?}");
            at = *p;
        }

        // A plain wall: the path must go around it.
        let flat = GameMap::generate(WorldRecipe::town(3, Biome::IronShoals));
        let mut walls = StaticWorld::new(flat.recipe.half_extent);
        walls.add(Aabb::span(Vec3::new(-0.5, 0.0, -20.0), Vec3::new(0.5, 6.0, 20.0)));
        let nav = Nav::build(&flat, &walls);
        let at = |x: f32| Vec3::new(x, flat.height(x, 0.0), 0.0);
        let route = nav.path(&mut scratch, at(-6.0), at(6.0)).unwrap();
        assert!(route.iter().any(|p| p.z.abs() > 19.0), "path should detour around the wall end: {route:?}");
    }

    #[test]
    fn bots_can_cross_every_map() {
        use oz_core::worldgen::{Layout, Theme, Weather};
        let mut recipes: Vec<WorldRecipe> = Layout::VERSUS.into_iter().filter(|l| *l != Layout::Town).map(|l| WorldRecipe::preset(l, Biome::IronShoals, Weather::Clear)).collect();
        recipes.extend(Theme::ALL.map(|t| WorldRecipe::themed(21, Biome::IronShoals, t)));
        for recipe in recipes {
            let what = format!("{:?} {:?}", recipe.layout, oz_core::worldgen::Theme::from_seed(recipe.seed));
            let map = GameMap::generate(recipe);
            let mut statics = StaticWorld::new(map.recipe.half_extent);
            for aabb in map.solids() {
                statics.add(aabb);
            }
            let nav = Nav::build(&map, &statics);
            let mut scratch = NavScratch::default();
            let ground = |p: Vec2| Vec3::new(p.x, map.height(p.x, p.y), p.y);
            let (a, b) = (ground(map.team_spawns[0][2]), ground(map.team_spawns[1][2]));
            let path = nav.path(&mut scratch, a, b).unwrap_or_else(|| panic!("{what}: the bases are not connected"));
            assert!(path.last().unwrap().xz().distance(b.xz()) < 1.5, "{what}");
            // Indoors, bots sweep the waypoints: nearly all of them must be reachable.
            if !map.waypoints.is_empty() {
                let mut reached = 0;
                let sample: Vec<Vec3> = map.waypoints.iter().step_by((map.waypoints.len() / 24).max(1)).copied().collect();
                for p in &sample {
                    if nav.path(&mut scratch, a, *p).is_some_and(|path| path.last().unwrap().distance(*p) < 1.5) {
                        reached += 1;
                    }
                }
                assert!(reached * 10 >= sample.len() * 9, "{what}: only {reached} of {} waypoints reachable", sample.len());
            }
        }
    }

    /// Extraction's open country: the squad can walk to every pad and every place with a name.
    #[test]
    fn a_squad_can_walk_to_every_pad() {
        use oz_core::worldgen::{Layout, Weather};
        for layout in Layout::ROAM {
            let map = GameMap::generate(WorldRecipe::extraction(layout, 5, Weather::Clear));
            let nav = Nav::build(&map, &map.statics());
            let mut scratch = NavScratch::default();
            for start in &map.team_spawns[0] {
                let from = map.ground(start.x, start.y);
                for (i, pad) in map.landing_zones.iter().enumerate() {
                    let path = nav.path(&mut scratch, from, *pad).unwrap_or_else(|| panic!("{layout:?}: no way to pad {i} from {start}"));
                    assert!(path.last().unwrap().xz().distance(pad.xz()) < 1.5, "{layout:?}: pad {i}");
                }
            }
            let from = map.ground(map.team_spawns[0][0].x, map.team_spawns[0][0].y);
            for (name, at) in &map.places {
                // (Something may stand on the very middle of a place.)
                let near = (0..60).map(|k| *at + Vec2::from_angle(k as f32 * 2.4) * (k as f32 * 0.3)).any(|p| nav.reaches(from, map.ground(p.x, p.y)));
                assert!(near, "{layout:?}: no way to {name}");
            }
        }
    }

    #[test]
    fn ladders_lead_up_onto_roofs() {
        // Find a town with a ladder, and path from its foot to the roof it reaches.
        for seed in 1..40 {
            let map = GameMap::generate(WorldRecipe::town(seed, Biome::IronShoals));
            let mut statics = StaticWorld::new(map.recipe.half_extent);
            for aabb in map.solids() {
                statics.add(aabb);
            }
            let nav = Nav::build(&map, &statics);
            for ladder in &map.ladders {
                let out = Vec3::new(ladder.out.x, 0.0, ladder.out.y);
                let from = ladder.foot + out * 3.0;
                let to = Vec3::new(ladder.foot.x, ladder.top, ladder.foot.z) - out * 1.5;
                if !nav.walkable(from) || !nav.walkable(to) {
                    continue;
                }
                if let Some(path) = nav.path(&mut NavScratch::default(), from, to)
                    && path.iter().any(|p| p.y > ladder.top - 0.5)
                {
                    return;
                }
            }
        }
        panic!("no town had a usable ladder");
    }

    #[test]
    fn stairs_lead_to_the_upper_floors() {
        let map = GameMap::generate(WorldRecipe::town(9, Biome::IronShoals));
        let mut statics = StaticWorld::new(map.recipe.half_extent);
        for aabb in map.solids() {
            statics.add(aabb);
        }
        let nav = Nav::build(&map, &statics);
        let mut scratch = NavScratch::default();
        // Upper floors: a storey over the ground with a roof still above them.
        let upstairs: Vec<Vec3> = (0..nav.floor.len())
            .filter(|n| {
                let column = nav.nodes(nav.column[*n] as usize);
                let below = column.clone().any(|m| (nav.floor[*n] - nav.floor[m] - 3.2).abs() < 0.2);
                let above = column.clone().any(|m| nav.floor[m] > nav.floor[*n] + 2.5);
                below && above
            })
            .map(|n| nav.center(n))
            .collect();
        assert!(upstairs.len() > 50, "no upper floors in the nav grid");
        let start = map.team_spawns[0][2];
        let start = Vec3::new(start.x, map.height(start.x, start.y), start.y);
        // Most upstairs rooms can be walked to (a few nodes are cut off, like the top of a cupboard).
        let mut reached = 0;
        for target in upstairs.iter().step_by(upstairs.len() / 12) {
            if let Some(path) = nav.path(&mut scratch, start, *target) {
                let end = *path.last().unwrap();
                if end.distance(*target) < 1.0 {
                    reached += 1;
                    // The route climbs: somewhere along it the height goes up a floor.
                    assert!(path.iter().any(|p| p.y > start.y + 2.5));
                }
            }
        }
        assert!(reached >= 6, "only {reached} of 12 upstairs spots were reachable");
    }

    #[test]
    fn a_rooftop_with_no_way_up_fails_fast() {
        let map = GameMap::generate(WorldRecipe::town(9, Biome::IronShoals));
        let nav = Nav::build(&map, &map.statics());
        let mut scratch = NavScratch::default();
        let start = map.team_spawns[0][2];
        let start = Vec3::new(start.x, map.height(start.x, start.y), start.y);
        let home = nav.region[nav.nearest(start).unwrap()];
        // High nodes with nothing over them that no route reaches: roofs without a ladder.
        let cut_off: Vec<Vec3> = (0..nav.floor.len())
            .filter(|n| nav.floor[*n] > 5.0 && nav.nodes(nav.column[*n] as usize).last() == Some(*n) && !nav.reachable(home, nav.region[*n]))
            .map(|n| nav.center(n))
            .collect();
        assert!(!cut_off.is_empty(), "no unreachable rooftop to test with");
        let clock = std::time::Instant::now();
        for goal in cut_off.iter().step_by((cut_off.len() / 20).max(1)) {
            assert!(nav.path(&mut scratch, start, *goal).is_none());
        }
        // Each used to expand up to 150k nodes; a bot repeats it every frame it has no path.
        assert!(clock.elapsed().as_millis() < 20, "{:?} for unreachable searches", clock.elapsed());
    }
}
