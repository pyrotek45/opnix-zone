//! The map. It is baked from the land itself, chunk by chunk and on a thread of its own: the roads wind
//! where they wind, a roof is where a house is, a dark spot is a tree. The page and the little map in
//! the corner draw the same picture, only nearer or turned.

use crate::{
    data::bodies::INKS,
    sim::{Game, black, body::flat, build::Sort, chunk::{Chunk, Scenery}, game::{DAY_SECONDS, GREY_SECONDS}, make::make, world::{CHUNK, HIGHWAY, Land, ROAD_HALF, World, chunk_of, corner_of}},
};
use bevy::prelude::*;
use oz_core::noise::{fbm, value};
use oz_engine::canvas::{Canvas, Ink, PALE, mix};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, mpsc::{Receiver, Sender, channel}},
};

/// Dots along one side of a chunk, seen from near and from far.
const FINE: usize = 64;
const ROUGH: usize = 16;
/// Pixels a chunk has to be wide for its houses to be drawn.
const FINE_FROM: f32 = 22.0;
/// How many are kept from near, and how many may be on their way.
const MOST_FINE: usize = 700;
const MOST_ASKED: usize = 24;
/// Pixels the front of the black is wide on the map.
const BLACK_EDGE: f32 = 2.0;
/// Metres over which the known fades into the unknown.
const FADES: f32 = 22.0;
/// Metres off the way at which another is looked for, and seconds between two looks.
const LOST: f32 = 70.0;
const LOOKS_AGAIN: f32 = 2.0;

/// The colour somebody goes by.
pub fn ink(paint: u8) -> Ink {
    let c = INKS[usize::from(paint) % 8];
    [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]
}
pub fn paint_of(g: &Game, who: u8) -> u8 {
    if who == g.me { g.hero.life.paint } else { g.mates.iter().find(|m| m.id == who).map_or(0, |m| m.paint) }
}

fn land_ink(l: Land) -> Ink {
    let [r, g, b] = match l {
        Land::Kindling => [84, 66, 46], Land::Settlement => [88, 74, 50], Land::City => [58, 58, 70], Land::Homes => [54, 60, 56], Land::Works => [66, 54, 48], Land::Woods => [32, 54, 44],
        Land::Hills => [66, 70, 62], Land::Farms => [76, 72, 44], Land::Marsh => [36, 58, 58], Land::Ash => [58, 42, 42], Land::Snow => [128, 138, 154], Land::Glass => [44, 80, 94],
    };
    [r, g, b, 255]
}
const ICE: Ink = [86, 124, 146, 255];
const SHORE: Ink = [46, 66, 80, 255];
const GREAT_ROAD: Ink = [196, 164, 108, 255];
const STREET: Ink = [118, 112, 104, 255];
const TRAIL: Ink = [120, 98, 66, 255];
const VERGE: Ink = [28, 27, 30, 255];
const RAIL: Ink = [188, 92, 62, 255];
const WALL: Ink = [24, 21, 24, 255];

/// Which part of the world is shown where, and which way is up.
#[derive(Clone, Copy)]
pub struct View {
    pub mid: Vec2,
    /// Pixels to a metre.
    pub scale: f32,
    pub at: [i32; 4],
    /// Which way up is, as somebody would look that way; 0 is north.
    pub yaw: f32,
    pub round: bool,
}

impl View {
    fn middle(&self) -> (i32, i32) {
        (self.at[0] + self.at[2] / 2, self.at[1] + self.at[3] / 2)
    }
    pub fn to(&self, p: Vec2) -> (i32, i32) {
        let (d, ahead, (x, y)) = ((p - self.mid) * self.scale, flat(self.yaw), self.middle());
        (x + d.dot(Vec2::new(-ahead.y, ahead.x)).round() as i32, y - d.dot(ahead).round() as i32)
    }
    pub fn from(&self, (x, y): (i32, i32)) -> Vec2 {
        let (ahead, m) = (flat(self.yaw), self.middle());
        self.mid + (Vec2::new(-ahead.y, ahead.x) * (x - m.0) as f32 - ahead * (y - m.1) as f32) / self.scale
    }
    pub fn holds(&self, (x, y): (i32, i32)) -> bool {
        if self.round { let m = self.middle(); return Vec2::new((x - m.0) as f32, (y - m.1) as f32).length() <= self.at[2] as f32 / 2.0 }
        x >= self.at[0] && y >= self.at[1] && x < self.at[0] + self.at[2] && y < self.at[1] + self.at[3]
    }
    /// The same place, or its edge on the way there; and whether it is really on it.
    pub fn held(&self, p: Vec2, edge: i32) -> (i32, i32, bool) {
        let (x, y) = self.to(p);
        let m = self.middle();
        let d = Vec2::new((x - m.0) as f32, (y - m.1) as f32);
        let half = Vec2::new((self.at[2] / 2 - edge) as f32, (self.at[3] / 2 - edge) as f32);
        let k = if self.round { half.x / d.length().max(1e-3) } else { (half.x / d.x.abs().max(1e-3)).min(half.y / d.y.abs().max(1e-3)) };
        if k >= 1.0 { return (x, y, true) }
        (m.0 + (d.x * k) as i32, m.1 + (d.y * k) as i32, false)
    }
}

/// What is baked of one chunk.
struct Tile {
    rough: Vec<Ink>,
    fine: Option<Vec<Ink>>,
}

/// What is to be drawn. A piece of land that is there already is not made a second time for it.
enum Job { Rough(IVec2), Fine(IVec2, Option<Arc<Chunk>>), Way(Vec2, Vec2) }
enum Done { Rough(IVec2, Vec<Ink>), Fine(IVec2, Vec<Ink>), Way(Vec2, Vec<Vec2>) }

/// Whoever draws the map, off the thread of the picture. It stops by itself when nobody asks any more.
struct Drawer { seed: u64, ask: Sender<Job>, done: Mutex<Receiver<Done>> }

impl Drawer {
    fn new(world: World) -> Option<Self> {
        let (ask, jobs) = channel();
        let (tell, done) = channel();
        std::thread::Builder::new().name("map".into()).spawn(move || {
            while let Ok(job) = jobs.recv() {
                let said = match job { Job::Rough(c) => Done::Rough(c, rough(&world, c)), Job::Fine(c, k) => Done::Fine(c, fine(&world, &k.unwrap_or_else(|| Arc::new(make(&world, c))))), Job::Way(from, to) => Done::Way(to, crate::sim::world::way(&world, from, to)) };
                if tell.send(said).is_err() { return }
            }
        }).ok()?;
        Some(Self { seed: world.seed, ask, done: Mutex::new(done) })
    }
}

/// Everything drawn so far, and the way to where one wants to go.
#[derive(Default)]
pub struct Atlas {
    tiles: HashMap<IVec2, Tile>,
    drawer: Option<Drawer>,
    asked: HashSet<(IVec2, bool)>,
    /// Along roads, from where it was asked for, and where it goes.
    pub way: Vec<Vec2>,
    goal: Option<Vec2>,
    since: f32,
    looks: bool,
}

fn wild(world: &World, c: IVec2) -> [[Land; 3]; 3] {
    std::array::from_fn(|z| std::array::from_fn(|x| world.land(c + IVec2::new(x as i32 - 1, z as i32 - 1))))
}
/// The colour of the bare ground: lands run into each other, slopes away from the light are darker.
fn soil(world: &World, around: &[[Land; 3]; 3], c: IVec2, p: Vec2, h: f32, slope: Vec2) -> Ink {
    let bend = Vec2::new(value(world.seed ^ 61, p.x / 15.0, p.y / 15.0), value(world.seed ^ 62, p.x / 15.0, p.y / 15.0)) * 17.0;
    let q = ((p + bend) / CHUNK).floor().as_ivec2() - c + 1;
    let own = around[1][1];
    let l = around[q.y.clamp(0, 2) as usize][q.x.clamp(0, 2) as usize];
    // A town ends where its last street does.
    let l = if l.urban() || own.urban() { own } else { l };
    if h < -2.45 { return if h < -2.56 { mix(ICE, PALE, (fbm(world.seed ^ 64, p.x / 9.0, p.y / 30.0, 2) * 0.22).max(0.0)) } else { SHORE } }
    let grain = value(world.seed ^ 63, p.x / 3.1, p.y / 3.1) * 0.09 + fbm(world.seed ^ 65, p.x / 40.0, p.y / 40.0, 2) * 0.16;
    let lit = 1.0 + grain + (slope.x + slope.y).clamp(-0.7, 0.7) * 0.75;
    let line = if h > 4.0 && (h / 8.0).fract() < slope.length().max(0.03) / 8.0 * 1.6 { 0.80 } else { 1.0 };
    // Nothing of the ground can be seen through.
    let [r, g, b, _] = land_ink(l).map(|v| (f32::from(v) * lit * line).clamp(0.0, 255.0) as u8);
    [r, g, b, 255]
}

fn rough(world: &World, c: IVec2) -> Vec<Ink> {
    let (around, corners, lo) = (wild(world, c), world.corners(c), corner_of(c));
    let step = CHUNK / ROUGH as f32;
    let town = around[1][1].urban();
    let hs: Vec<f32> = (0..(ROUGH + 1) * (ROUGH + 1)).map(|i| world.height(&corners, c, lo + Vec2::new((i % (ROUGH + 1)) as f32, (i / (ROUGH + 1)) as f32) * step)).collect();
    (0..ROUGH * ROUGH).map(|i| {
        let (x, z) = (i % ROUGH, i / ROUGH);
        let p = lo + (Vec2::new(x as f32, z as f32) + 0.5) * step;
        let h = |x: usize, z: usize| hs[z * (ROUGH + 1) + x];
        let slope = Vec2::new(h(x + 1, z) - h(x, z), h(x, z + 1) - h(x, z)) / step;
        let to = world.roads_near(p);
        if to[0].min(to[1]) < ROAD_HALF + 1.0 { return GREAT_ROAD }
        if world.rail(c) && (p.x - lo.x - CHUNK / 2.0).abs() < step * 0.6 { return RAIL }
        let off = (p - lo).min(CHUNK - (p - lo)).min_element();
        if town && off < step { return mix(STREET, land_ink(around[1][1]), 0.35) }
        soil(world, &around, c, p, h(x, z), slope)
    }).collect()
}

/// From near: everything that is really there, a metre to a dot.
fn fine(world: &World, k: &Chunk) -> Vec<Ink> {
    let (c, lo) = (k.at, corner_of(k.at));
    let around = wild(world, c);
    let mut dots: Vec<Ink> = (0..FINE * FINE).map(|i| {
        let p = lo + Vec2::new((i % FINE) as f32, (i / FINE) as f32) + 0.5;
        let h = k.height(p.x, p.y);
        soil(world, &around, c, p, h, Vec2::new(k.height(p.x + 1.0, p.y) - h, k.height(p.x, p.y + 1.0) - h))
    }).collect();
    let mut dot = |x: i32, z: i32, how: &dyn Fn(Ink) -> Ink| if (0..FINE as i32).contains(&x) && (0..FINE as i32).contains(&z) { let d = &mut dots[z as usize * FINE + x as usize]; *d = how(*d) };
    // Roads and trails, each with a dark edge. A chunk has only its near edges; the map needs all four.
    let mut roads: Vec<(Vec<Vec2>, f32, Ink)> = k.ribbons.iter().filter(|r| r.half > 1.0 && r.half < 1.8).map(|r| (r.points.iter().map(|p| Vec2::new(p.x, p.z) - lo).collect(), r.half, TRAIL)).collect();
    for far in 0..2 { for across_x in [true, false] {
        let line = if across_x { c.x + far } else { c.y + far };
        let beside = c + if across_x { IVec2::new(far * 2 - 1, 0) } else { IVec2::new(0, far * 2 - 1) };
        let great = line.rem_euclid(HIGHWAY) == 0;
        if !great && !k.land.urban() && !world.land(beside).urban() { continue }
        let points = (0..=16).map(|s| {
            let along = s as f32 * 4.0;
            let off = far as f32 * CHUNK + if great { world.wander(line, across_x, along + if across_x { lo.y } else { lo.x }) } else { 0.0 };
            if across_x { Vec2::new(off, along) } else { Vec2::new(along, off) }
        }).collect();
        roads.push((points, ROAD_HALF, if great { GREAT_ROAD } else { STREET }));
    } }
    roads.sort_by_key(|r| (r.2 == GREAT_ROAD, r.2 == STREET));
    for (pass, (points, half, inked)) in (0..2).flat_map(|pass| roads.iter().map(move |r| (pass, r))) {
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            let wide = half + if pass == 0 { 1.2 } else { 0.0 };
            let (min, max) = (a.min(b) - wide, a.max(b) + wide);
            for z in min.y.floor().max(0.0) as i32..=max.y.ceil().min(63.0) as i32 {
                for x in min.x.floor().max(0.0) as i32..=max.x.ceil().min(63.0) as i32 {
                    let p = Vec2::new(x as f32, z as f32) + 0.5;
                    let d = b - a;
                    let t = ((p - a).dot(d) / d.length_squared().max(1e-4)).clamp(0.0, 1.0);
                    if (a + d * t).distance(p) < wide { dot(x, z, &|was| if pass == 0 { mix(was, VERGE, 0.55) } else { *inked }) }
                }
            }
        }
    }
    if world.rail(c) { for z in 0..FINE as i32 { for x in 30..34 { dot(x, z, &|was| if x == 30 || x == 33 { RAIL } else if z % 3 == 0 { mix(was, RAIL, 0.55) } else { was }) } } }
    // What stands about: fences, walls, wrecks.
    for s in &k.solids {
        let size = s.max - s.min;
        if size.y < 0.7 || size.x * size.z > 60.0 { continue }
        let (a, b) = (s.min - k.corner(), s.max - k.corner());
        for z in a.z.floor() as i32..=(b.z - 0.01).floor() as i32 { for x in a.x.floor() as i32..=(b.x - 0.01).floor() as i32 { dot(x, z, &|was| mix(was, [150, 140, 126, 255], 0.35)) } }
    }
    for t in &k.scenery {
        let (r, i): (i32, Ink) = match t.what { Scenery::Pine => (2, [22, 46, 38, 255]), Scenery::Birch => (2, [64, 84, 54, 255]), Scenery::DeadTree | Scenery::Snag => (1, [46, 40, 40, 255]), Scenery::Boulder => (1, [112, 114, 116, 255]), Scenery::Shard => (1, [112, 206, 220, 255]), Scenery::Bush => (0, [42, 64, 44, 255]), Scenery::Crop => (0, [150, 128, 66, 255]), _ => continue };
        let (x, z) = ((t.at.x - lo.x) as i32, (t.at.z - lo.y) as i32);
        for dz in -r..=r { for dx in -r..=r { if dx * dx + dz * dz <= r * r + 1 { dot(x + dx, z + dz, &|_| if dx + dz < 0 { mix(i, PALE, 0.16) } else { i }) } } }
    }
    for h in &k.homes {
        let (a, b) = (h.min - k.corner(), h.max - k.corner());
        let (x0, z0, x1, z1) = (a.x.round() as i32, a.z.round() as i32, b.x.round() as i32 - 1, b.z.round() as i32 - 1);
        let roof: Ink = if h.tower { [218, 186, 128, 255] } else { match h.sort { Sort::Barn => [142, 76, 60, 255], Sort::House | Sort::Cabin => [150, 124, 104, 255], Sort::Garage => [104, 128, 138, 255], _ => [138, 134, 138, 255] } };
        // A shadow the longer the higher it is, then the roof with its ridge.
        let long = i32::from(h.floors).clamp(1, 6);
        for d in 1..=long { for z in z0..=z1 { dot(x1 + d, z + d, &|was| mix(was, WALL, 0.5)) } for x in x0..=x1 { dot(x + d, z1 + d, &|was| mix(was, WALL, 0.5)) } }
        let across = x1 - x0 > z1 - z0;
        for z in z0..=z1 { for x in x0..=x1 {
            let edge = x == x0 || x == x1 || z == z0 || z == z1;
            let far = if across { z * 2 > z0 + z1 } else { x * 2 > x0 + x1 };
            dot(x, z, &|_| if edge { WALL } else if far { mix(roof, WALL, 0.26) } else { roof });
        } }
        if h.tower { let (mx, mz) = ((x0 + x1) / 2, (z0 + z1) / 2); for d in -3..=3 { dot(mx + d, mz, &|_| WALL); dot(mx, mz + d, &|_| WALL) } }
    }
    // Where one can work: a small hammer, light on dark.
    for (_, at) in k.stations.iter().filter(|(s, _)| *s == crate::sim::chunk::Station::Bench) {
        let (x, z) = ((at.x - lo.x) as i32, (at.z - lo.y) as i32);
        for dz in -2..=3 { for dx in -2..=2 { dot(x + dx, z + dz, &|_| WALL) } }
        for (dx, dz) in [(-1, -1), (0, -1), (1, -1), (0, 0), (0, 1), (0, 2)] { dot(x + dx, z + dz, &|_| [250, 196, 92, 255]) }
    }
    dots
}
impl Atlas {
    /// Takes in what was drawn, and looks after the way to the mark. Once a frame.
    pub fn tick(&mut self, g: &Game, dt: f32) {
        let world = g.places.world;
        if self.drawer.as_ref().is_none_or(|d| d.seed != world.seed) { *self = Self { drawer: Drawer::new(world), ..Self::default() } }
        let Some(d) = &self.drawer else { return };
        let all: Vec<Done> = d.done.lock().map_or_else(|_| Vec::new(), |r| r.try_iter().collect());
        for done in all {
            match done {
                Done::Rough(c, rough) => { self.asked.remove(&(c, false)); self.tiles.entry(c).or_insert(Tile { rough: Vec::new(), fine: None }).rough = rough }
                Done::Fine(c, fine) => { self.asked.remove(&(c, true)); self.tiles.entry(c).or_insert(Tile { rough: Vec::new(), fine: None }).fine = Some(fine) }
                Done::Way(to, way) => { self.looks = false; if self.goal == Some(to) { self.way = way } }
            }
        }
        self.since += dt;
        let me = Vec2::new(g.hero.at.x, g.hero.at.z);
        let goal = g.marks.iter().find(|m| m.0 == g.me).map(|m| Vec2::new(m.1.x, m.1.z));
        let Some(to) = goal else { (self.goal, self.way) = (None, Vec::new()); return };
        // What lies behind is forgotten.
        while self.way.len() > 2 && me.distance(self.way[1]) < me.distance(self.way[0]) { self.way.remove(0); }
        let off = self.way.first().map_or(f32::MAX, |p| p.distance(me));
        if !self.looks && (self.goal != goal || off > LOST && self.since > LOOKS_AGAIN) {
            if self.goal != goal { self.way.clear() }
            (self.goal, self.since) = (goal, 0.0);
            self.looks = d.ask.send(Job::Way(me, to)).is_ok();
        }
    }

    fn ask(&mut self, g: &Game, mut wanted: Vec<(i32, IVec2, bool)>, view: &View) {
        let Some(d) = &self.drawer else { return };
        wanted.sort_unstable_by_key(|w| w.0);
        for (_, c, fine) in wanted {
            if self.asked.len() >= MOST_ASKED { break }
            if self.asked.insert((c, fine)) { let _ = d.ask.send(if fine { Job::Fine(c, g.places.made.get(&c).cloned()) } else { Job::Rough(c) }); }
        }
        if self.tiles.values().filter(|t| t.fine.is_some()).count() > MOST_FINE {
            let far = view.at[2].max(view.at[3]) as f32 / view.scale + CHUNK * 4.0;
            for (c, t) in &mut self.tiles { if crate::sim::world::middle_of(*c).distance(view.mid) > far { t.fine = None } }
        }
    }

    /// The land, as far as it is known.
    pub fn land(&mut self, c: &mut Canvas, g: &Game, v: &View) {
        let near = CHUNK * v.scale >= FINE_FROM;
        let [x0, y0, w, h] = v.at;
        let ends = [(x0, y0), (x0 + w, y0), (x0, y0 + h), (x0 + w, y0 + h)].map(|p| v.from(p));
        let lo = (ends.iter().fold(ends[0], |a, b| a.min(*b)) / CHUNK).floor().as_ivec2();
        let hi = (ends.iter().fold(ends[0], |a, b| a.max(*b)) / CHUNK).floor().as_ivec2();
        let wide = hi.x - lo.x + 1;
        let me = chunk_of(Vec3::new(v.mid.x, 0.0, v.mid.y));
        let mut wanted = Vec::new();
        struct Piece<'a> { dots: Option<(&'a [Ink], usize)>, flat: Ink, open: [bool; 4], fades: bool }
        for z in lo.y..=hi.y { for x in lo.x..=hi.x {
            let k = IVec2::new(x, z);
            if !g.seen.contains(&k) { continue }
            let t = self.tiles.get(&k);
            let far = (k - me).length_squared();
            if t.is_none_or(|t| t.rough.is_empty()) { wanted.push((far, k, false)) }
            if near && t.is_none_or(|t| t.fine.is_none()) { wanted.push((far + 2, k, true)) }
        } }
        self.ask(g, wanted, v);
        let pieces: Vec<Option<Piece>> = (lo.y..=hi.y).flat_map(|z| (lo.x..=hi.x).map(move |x| IVec2::new(x, z))).map(|k| {
            if !g.seen.contains(&k) { return None }
            let t = self.tiles.get(&k);
            let dots = t.and_then(|t| t.fine.as_ref().filter(|_| near).map(|f| (&f[..], FINE)).or_else(|| (!t.rough.is_empty()).then_some((&t.rough[..], ROUGH))));
            let open = [IVec2::X, -IVec2::X, IVec2::Y, -IVec2::Y].map(|d| !g.seen.contains(&(k + d)));
            Some(Piece { dots, flat: if dots.is_none() { land_ink(g.places.world.land(k)) } else { VERGE }, open, fades: open.contains(&true) })
        }).collect();
        let (origin, right, down) = (v.from((x0, y0)), v.from((x0 + 1, y0)) - v.from((x0, y0)), v.from((x0, y0 + 1)) - v.from((x0, y0)));
        let r2 = (w as f32 / 2.0).powi(2);
        let at_middle = black::since(g.clock, Vec3::ZERO) as f32;
        for j in 0..h {
            // How far to either side the round one goes in this row.
            let half = if v.round { (r2 - (j as f32 + 0.5 - h as f32 / 2.0).powi(2)).max(0.0).sqrt() } else { w as f32 / 2.0 };
            for i in (w as f32 / 2.0 - half - 0.5).ceil() as i32..=(w as f32 / 2.0 + half - 0.5).floor() as i32 {
                let p = (origin + right * i as f32 + down * j as f32) / CHUNK;
                let (cx, cz) = (p.x.floor(), p.y.floor());
                let n = (cz as i32 - lo.y) * wide + cx as i32 - lo.x;
                let Some(Some(k)) = usize::try_from(n).ok().and_then(|n| pieces.get(n)) else { continue };
                let (u, t) = (p.x - cx, p.y - cz);
                let mut ink = k.dots.map_or(k.flat, |(d, side)| d[(t * side as f32) as usize * side + (u * side as f32) as usize]);
                if k.fades {
                    let to = [(1.0 - u, 0), (u, 1), (1.0 - t, 2), (t, 3)].iter().filter(|e| k.open[e.1]).map(|e| e.0 * CHUNK / FADES).fold(1.0, f32::min);
                    // Broken up into dots, as ink runs out.
                    let grain = ((i * 7 + j * 13) % 5) as f32 / 5.0;
                    if to < 1.0 { ink[3] = ((to * 1.5 - grain * 0.5).clamp(0.0, 1.0) * 255.0) as u8 }
                }
                // The black lies over it where it is now, with a red edge in front.
                let since = (at_middle - p.y * CHUNK / black::PACE as f32).rem_euclid(DAY_SECONDS as f32);
                if since >= GREY_SECONDS as f32 {
                    let edge = (since - GREY_SECONDS as f32) * (black::PACE as f32) * v.scale < BLACK_EDGE;
                    for (c, to) in ink.iter_mut().zip(if edge { [196_u16, 40, 30] } else { [6, 4, 9] }) { *c = ((u16::from(*c) * if edge { 1 } else { 2 } + to * 6) / if edge { 7 } else { 8 }) as u8 }
                }
                c.dot(x0 + i, y0 + j, ink);
            }
        }
        // What somebody built.
        if near { for (k, what) in &g.places.changed { if (corner_of(*k) - v.mid).length() * v.scale < (w + h) as f32 { for p in &what.placed { for (a, b) in p.boxes() {
            let (a, b) = (v.to(Vec2::new(a.x, a.z)), v.to(Vec2::new(b.x, b.z)));
            for y in a.1.min(b.1)..=a.1.max(b.1) { for x in a.0.min(b.0)..=a.0.max(b.0) { if v.holds((x, y)) { c.dot(x, y, [236, 178, 96, 255]) } } }
        } } } } }
    }

    /// The way to one's own mark: dashes that run toward it.
    pub fn way_on(&self, c: &mut Canvas, g: &Game, v: &View, now: f32) {
        if self.way.is_empty() { return }
        let i = ink(g.hero.life.paint);
        let me = Vec2::new(g.hero.at.x, g.hero.at.z);
        let mut run = -now * 14.0;
        let mut last = v.to(me);
        for p in &self.way {
            let to = v.to(*p);
            let (dx, dy) = ((to.0 - last.0) as f32, (to.1 - last.1) as f32);
            let long = dx.abs().max(dy.abs());
            // What is far off the paper is not walked dot by dot.
            let out = |p: (i32, i32)| (p.0 - v.at[0] - v.at[2] / 2).abs() > v.at[2] * 2 || (p.1 - v.at[1] - v.at[3] / 2).abs() > v.at[3] * 2;
            if !(out(last) && out(to)) && long < 4000.0 {
                for k in 0..long as i32 {
                    let (x, y) = (last.0 + (dx * k as f32 / long) as i32, last.1 + (dy * k as f32 / long) as i32);
                    if !v.holds((x, y)) { continue }
                    c.rect(x - 1, y - 1, 3, 3, [10, 10, 14, 120]);
                }
                for k in 0..long as i32 {
                    let (x, y) = (last.0 + (dx * k as f32 / long) as i32, last.1 + (dy * k as f32 / long) as i32);
                    if v.holds((x, y)) && (run + k as f32).rem_euclid(7.0) < 4.5 { c.rect(x, y, 2, 2, i) }
                }
            }
            run += long;
            last = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_where_the_map_says_whichever_way_it_is_turned() {
        for yaw in [0.0, 0.7, -2.1, 3.0] {
            for round in [false, true] {
                let v = View { mid: Vec2::new(130.0, -44.0), scale: 0.8, at: [20, 30, 120, 120], yaw, round };
                let ahead = v.mid + flat(yaw) * 40.0;
                let (x, y) = v.to(ahead);
                assert!((x - 80).abs() <= 1 && (y - 58).abs() <= 1, "what is ahead is up: {x} {y}");
                assert!(v.from(v.to(ahead)).distance(ahead) < 1.5);
                let (x, y, on) = v.held(v.mid + flat(yaw) * 900.0, 4);
                assert!(!on && (x - 80).abs() <= 1 && (y - 34).abs() <= 1, "{x} {y}");
            }
        }
    }

    #[test]
    fn the_map_shows_the_roads_and_the_roofs_that_are_there() {
        let world = World::new(1);
        let k = make(&world, IVec2::new(1, 0));
        let dots = fine(&world, &k);
        let h = k.homes.first().expect("a house beside home");
        let mid = (h.min + h.max) / 2.0 - k.corner();
        let there = dots[mid.z as usize * FINE + mid.x as usize];
        assert_ne!(there, land_ink(k.land));
        // A highway out in the country is found from far and from near.
        let c = (10..60).map(|z| IVec2::new(HIGHWAY, z)).find(|c| world.land(*c) == Land::Woods).expect("woods on a highway");
        // It winds, so some of it may lie on the far side of the line it follows.
        let west = c - IVec2::X;
        for both in [[rough(&world, west), rough(&world, c)], [fine(&world, &make(&world, west)), fine(&world, &make(&world, c))]] {
            let on = both.iter().flatten().filter(|d| **d == GREAT_ROAD).count();
            assert!(on * 40 > both[0].len(), "{on} of {} at {c}", both[0].len());
        }
    }

    #[test]
    fn a_way_keeps_to_the_roads_and_gets_there() {
        let world = World::new(1);
        let (from, to) = (Vec2::new(32.0, 40.0), Vec2::new(2900.0, 1700.0));
        let all = crate::sim::world::way(&world, from, to);
        assert_eq!(all.last(), Some(&to));
        assert!(all[0].distance(from) < CHUNK);
        assert!(all[..all.len() - 1].windows(2).all(|w| w[0].distance(w[1]) < 40.0));
        let on = all.iter().filter(|p| world.roads_near(**p).iter().any(|d| *d < 6.0)).count();
        assert!(on * 10 > all.len() * 6, "{on} of {}", all.len());
    }
}
