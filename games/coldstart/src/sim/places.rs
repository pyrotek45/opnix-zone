//! What has been done to the world: doors open and boarded, cupboards emptied, walls put up. Kept by
//! chunk and only where something was done, and asked together with the chunk for what is hard.

use super::{
    bag::Item,
    chunk::{Chunk, OVER},
    make::make,
    world::{CHUNK, World, chunk_of},
};
use crate::data::{recipes::Works, stuff::Heap};
use glam::{IVec2, Vec2, Vec3};
use oz_core::cost;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap, HashSet, VecDeque}, sync::Arc};

/// The most boards that fit over one opening.
pub const BOARDS: u8 = 3;
/// What each of them holds.
pub const BOARD_HEALTH: f32 = 130.0;
const DOOR_HEALTH: f32 = 110.0;
pub(super) const PANE_HEALTH: f32 = 22.0;

/// Half as wide as the way through a doorway somebody built is, and how high.
const DOORWAY: f32 = 0.5;
const LINTEL: f32 = 2.18;

/// How one door or window is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shut {
    pub open: bool,
    pub broken: bool,
    pub boards: u8,
    /// Of whatever is outermost: the top board, or the door or the pane.
    pub health: f32,
}

impl Shut {
    /// As it was found: nobody has been here for years, and somebody has.
    pub fn found(chunk: IVec2, n: usize, door: bool, lived_in: bool) -> Self {
        let chance = oz_core::noise::hash3(chunk.x, n as i32, chunk.y);
        let broken = !lived_in && chance < if door { 0.12 } else { 0.3 };
        Self { open: !lived_in && !broken && door && chance > 0.75, broken, boards: 0, health: if door { DOOR_HEALTH } else { PANE_HEALTH } }
    }
    /// It is in the way.
    pub fn shut(&self) -> bool {
        self.boards > 0 || (!self.open && !self.broken)
    }
    /// It cannot be seen through, and light does not get out.
    pub fn dark(&self, door: bool) -> bool {
        self.boards > 1 || (door && self.shut())
    }
}

/// Something somebody put up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub id: u32,
    pub what: Works,
    pub at: Vec3,
    /// Quarter turns.
    pub turn: u8,
    pub health: f32,
    /// A door is open, a lamp or a fire is lit, an engine runs.
    pub on: bool,
    pub heaps: Vec<Heap>,
    pub items: Vec<Item>,
}

impl Placed {
    /// The hard parts of it: corners.
    pub fn boxes(&self) -> Vec<(Vec3, Vec3)> {
        let f = self.what.facts();
        if !f.solid {
            return Vec::new();
        }
        let half = self.turned(Vec3::from(f.half));
        let low = |h: f32| (self.at - Vec3::new(half.x, 0.0, half.z), self.at + Vec3::new(half.x, h, half.z));
        match self.what {
            Works::Floor | Works::Roof => vec![(self.at - Vec3::new(1.0, 2.0 * half.y, 1.0), self.at + Vec3::new(1.0, 0.0, 1.0))],
            Works::Steps => (0..8).map(|i| {
                let (y, z) = ((i + 1) as f32 * 0.35, -1.0 + i as f32 * 0.25);
                let (a, b) = (self.turned_point(Vec3::new(-1.0, y - 0.2, z)), self.turned_point(Vec3::new(1.0, y, z + 0.26)));
                (self.at + a.min(b), self.at + a.max(b))
            }).collect(),
            Works::Window => vec![low(1.0), (self.at + Vec3::new(-half.x, 2.1, -half.z), self.at + Vec3::new(half.x, 2.8, half.z))],
            Works::Doorway if self.on => [(-1.0, -DOORWAY, 0.0), (DOORWAY, 1.0, 0.0), (-DOORWAY, DOORWAY, LINTEL)].map(|(x0, x1, y)| {
                let (a, b) = (self.turned_point(Vec3::new(x0, y, -f.half[2])), self.turned_point(Vec3::new(x1, 2.0 * f.half[1], f.half[2])));
                (self.at + a.min(b), self.at + a.max(b))
            }).to_vec(),
            _ => vec![low(half.y * 2.0)],
        }
    }
    fn turned(&self, v: Vec3) -> Vec3 {
        if self.turn.is_multiple_of(2) { v } else { Vec3::new(v.z, v.y, v.x) }
    }
    fn turned_point(&self, p: Vec3) -> Vec3 {
        match self.turn % 4 { 0 => p, 1 => Vec3::new(p.z, p.y, -p.x), 2 => Vec3::new(-p.x, p.y, -p.z), _ => Vec3::new(-p.z, p.y, p.x) }
    }
}

/// Everything that is not as it was made.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Changed {
    pub gates: BTreeMap<u16, Shut>,
    /// What was opened, and on which day: things turn up again, after a while.
    pub opened: BTreeMap<u16, u32>,
    pub placed: Vec<Placed>,
    /// Heaps of rubbish cleared, pages taken, cars that were driven off, lamps put out.
    pub cleared: Vec<u16>,
    pub taken: Vec<u16>,
    pub driven: Vec<u16>,
    pub dark: Vec<u16>,
    /// A day on which whoever lived in it was put down.
    pub quiet: Option<u32>,
}

/// What a line hit.
#[derive(Clone, Copy, Debug)]
pub struct Struck {
    pub far: f32,
    pub normal: Vec3,
    pub what: What,
}

/// Which thing it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Ground,
    Wall,
    Gate(IVec2, u16),
    Placed(IVec2, u32),
    /// These two are found by `Game::line` only.
    Car(u32),
    Wagon,
}

/// The part of the world that is in memory.
pub struct Places {
    pub world: World,
    pub made: HashMap<IVec2, Arc<Chunk>>,
    pub changed: HashMap<IVec2, Changed>,
    /// What went to pieces or fell over, by chunk and number, and where it lies if it is still in the way.
    pub fallen: HashMap<(IVec2, u16), Option<(Vec3, Vec3)>>,
    /// How each elevator is that somebody has called so far, by chunk and number.
    pub lifts: HashMap<(IVec2, u8), super::lift::Lift>,
    /// The towers that are held, and how far each has been climbed.
    pub climbs: HashMap<IVec2, super::garrison::Climb>,
}

/// How much of a body's width its feet have: what is under them holds it.
pub const FEET: f32 = 0.8;
/// How far up one steps without jumping.
pub const STEP: f32 = 0.46;

thread_local! {
    /// How many hard things this thread has asked about so far: whoever has only so much time looks at it.
    pub(super) static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Places {
    pub fn new(seed: u64) -> Self {
        Self { world: World::new(seed), made: HashMap::new(), changed: HashMap::new(), fallen: HashMap::new(), lifts: HashMap::new(), climbs: HashMap::new() }
    }

    /// The chunk, made now if nobody has yet.
    pub fn chunk(&mut self, c: IVec2) -> Arc<Chunk> {
        self.made.entry(c).or_insert_with(|| { let _p = cost::part("    made at once"); Arc::new(make(&self.world, c)) }).clone()
    }
    pub fn at(&self, p: Vec3) -> Option<&Arc<Chunk>> {
        self.made.get(&chunk_of(p))
    }

    pub fn shut(&self, c: IVec2, n: u16) -> Shut {
        if let Some(s) = self.changed.get(&c).and_then(|s| s.gates.get(&n)) {
            return *s;
        }
        let Some(chunk) = self.made.get(&c) else { return Shut::found(c, usize::from(n), true, false) };
        let gate = &chunk.gates[usize::from(n)];
        Shut::found(c, usize::from(n), gate.door, chunk.homes[usize::from(gate.home)].sort == super::build::Sort::Home)
    }

    pub fn ground(&self, x: f32, z: f32) -> f32 {
        self.at(Vec3::new(x, 0.0, z)).map_or(0.0, |c| c.height(x, z))
    }

    /// Whether that is a frozen lake.
    pub fn ice(&self, at: Vec3) -> bool {
        self.at(at).is_some_and(|c| {
            let k = (at - c.corner()) / super::world::CELL;
            c.ground.get((k.z as usize).min(31) * 32 + (k.x as usize).min(31)) == Some(&oz_core::model::Paint::Haze) && c.height(at.x, at.z) < -2.5
        })
    }

    /// Everything hard that may touch a box, which goes from one height to another.
    fn near(&self, min: Vec2, max: Vec2, (low, high): (f32, f32), mut each: impl FnMut(Vec3, Vec3, What)) {
        let mut asked = 0;
        // Highways and fences reach a little over the edge of their chunk: so does the search.
        let (lo, hi) = (((min - OVER) / CHUNK).floor().as_ivec2(), ((max + OVER) / CHUNK).floor().as_ivec2());
        for x in lo.x..=hi.x {
            for z in lo.y..=hi.y {
                let c = IVec2::new(x, z);
                if let Some(chunk) = self.made.get(&c) {
                    for s in chunk.near(Vec3::new(min.x, low, min.y), Vec3::new(max.x, high, max.y)) {
                        asked += 1;
                        if s.thing > 0 && !self.fallen.is_empty() && self.fallen.contains_key(&(c, s.thing - 1)) { continue }
                        if s.gate == 0 {
                            each(s.min, s.max, What::Wall);
                        } else if self.shut(c, s.gate - 1).shut() {
                            each(s.min, s.max, What::Gate(c, s.gate - 1));
                        }
                    }
                }
                self.lifts_near(c, (min, max), (low, high), |a, b| each(a, b, What::Wall));
                self.stairs_near(c, (min, max), |a, b| each(a, b, What::Wall));
                for (a, b) in self.fallen.iter().filter(|(k, _)| k.0 == c).filter_map(|(_, lies)| *lies) { each(a, b, What::Wall) }
                if let Some(changed) = self.changed.get(&c) {
                    for p in &changed.placed {
                        if p.at.x + 1.3 > min.x && p.at.x - 1.3 < max.x && p.at.z + 1.3 > min.y && p.at.z - 1.3 < max.y {
                            for (a, b) in p.boxes() {
                                each(a, b, What::Placed(c, p.id));
                            }
                        }
                    }
                }
            }
        }
        cost::count("boxes", asked);
        ASKED.set(ASKED.get() + asked as usize);
    }

    /// All that is hard no further than so many metres off, to be asked many things without looking it up again.
    pub(super) fn around(&self, at: Vec3, far: f32) -> Around<'_> {
        let (p, r) = (Vec2::new(at.x, at.z), Vec2::splat(far));
        let mut hard = Vec::new();
        self.near(p - r, p + r, (f32::MIN, f32::MAX), |a, b, _| hard.push((a, b)));
        Around { places: self, hard }
    }

    /// The highest thing to stand on that is not over `at.y + step`.
    pub fn support(&self, at: Vec3, wide: f32, step: f32) -> f32 {
        let mut best = self.ground(at.x, at.z);
        let r = Vec2::splat(wide);
        let p = Vec2::new(at.x, at.z);
        self.near(p - r, p + r, (best, at.y + step), |a, b, _| {
            if b.y <= at.y + step && b.y > best && a.x < at.x + wide && b.x > at.x - wide && a.z < at.z + wide && b.z > at.z - wide {
                best = b.y;
            }
        });
        best
    }

    /// What is in the way of a body standing at `at`.
    pub fn blocked(&self, at: Vec3, wide: f32, tall: f32) -> Option<What> {
        let mut hit = None;
        let r = Vec2::splat(wide);
        let p = Vec2::new(at.x, at.z);
        self.near(p - r, p + r, (at.y, at.y + tall), |a, b, what| {
            if hit.is_none() && a.x < at.x + wide && b.x > at.x - wide && a.z < at.z + wide && b.z > at.z - wide && a.y < at.y + tall && b.y > at.y + 0.02 {
                hit = Some(what);
            }
        });
        hit
    }

    /// Whether nothing stands at chest height on a straight way along one of the axes: asked at a glance, before
    /// it is walked step by step.
    pub(super) fn looks_free(&self, from: Vec3, to: Vec3, wide: f32) -> bool {
        const CHEST: (f32, f32) = (1.0, 1.6);
        let r = Vec2::splat(wide);
        let (p, q) = (Vec2::new(from.x, from.z), Vec2::new(to.x, to.z));
        let (lo, hi) = (p.min(q) - r, p.max(q) + r);
        let mut free = true;
        self.near(lo, hi, (from.y + CHEST.0, from.y + CHEST.1), |a, b, _| free &= !(a.x < hi.x && b.x > lo.x && a.z < hi.y && b.z > lo.y && a.y < from.y + CHEST.1 && b.y > from.y + CHEST.0));
        free
    }

    /// Whether a body gets so far from a place on foot, looking at no more than so many spots half a stride apart.
    pub fn gets_away(&self, from: Vec3, wide: f32, tall: f32, far: f32, most: usize) -> bool {
        const STRIDE: f32 = 0.4;
        const DROP: f32 = 1.2;
        let spot = |p: Vec3| ((p.x / STRIDE).round() as i32, (p.y / STRIDE).round() as i32, (p.z / STRIDE).round() as i32);
        let (mut seen, mut left) = (HashSet::from([spot(from)]), VecDeque::from([from]));
        while let Some(p) = left.pop_front() {
            if Vec2::new(p.x - from.x, p.z - from.z).length() >= far { return true }
            if seen.len() > most { return false }
            for by in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                let (mut q, hit) = self.walk(p, by * STRIDE, wide, tall, STEP);
                if hit.is_some() { continue }
                q.y = self.support(q, wide, STEP);
                if p.y - q.y < DROP && seen.insert(spot(q)) { left.push_back(q) }
            }
        }
        false
    }

    /// Whether somebody who wakes up there can get out of the house and away from it, once its doors are open.
    pub fn way_out(&self, from: Vec3, wide: f32, tall: f32) -> bool {
        /// Further than any house at home is long, and more spots than one of them has.
        const OUT: f32 = 18.0;
        const SPOTS: usize = 20_000;
        let c = chunk_of(from);
        let mut open = Self { world: self.world, made: self.made.clone(), fallen: self.fallen.clone(), lifts: self.lifts.clone(), climbs: self.climbs.clone(), changed: self.changed.get(&c).map(|k| (c, k.clone())).into_iter().collect() };
        let many = self.made.get(&c).map_or(0, |k| k.gates.len()) as u16;
        let changed = open.changed.entry(c).or_default();
        for n in 0..many { changed.gates.insert(n, Shut { open: true, broken: true, boards: 0, health: 0.0 }); }
        open.gets_away(from, wide, tall, OUT, SPOTS)
    }

    /// The nearest place to `at` where a body has room to stand, and can leave again, no further off than `far`.
    /// Never through a wall, if there is another.
    pub fn free_near(&self, at: Vec3, wide: f32, tall: f32, far: f32) -> Option<Vec3> {
        const WAYS: u16 = 16;
        const RING: f32 = 0.08;
        /// How much higher or lower one may be put, and how far one has to get from there.
        const RISE: f32 = 0.7;
        const AWAY: f32 = 1.4;
        let head = Vec3::Y * 1.4;
        let mut second = None;
        for ring in 0..=(far / RING).ceil() as u16 {
            for way in 0..if ring == 0 { 1 } else { WAYS } {
                let (s, k) = (f32::from(way) * std::f32::consts::TAU / f32::from(WAYS)).sin_cos();
                let p = at + Vec3::new(s, 0.0, k) * f32::from(ring) * RING;
                let p = Vec3::new(p.x, self.support(p, wide, STEP), p.z);
                // On an edge one only hangs by the hip, and slides off it into the wall again.
                let holds = self.support(p, wide * FEET, STEP) > p.y - 0.02;
                if !holds || (p.y - at.y).abs() > RISE || self.blocked(p, wide, tall).is_some() || !self.gets_away(p, wide, tall, AWAY, 80) { continue }
                if ring == 0 || self.sees(at + head, p + head) { return Some(p) }
                second = second.or(Some(p));
            }
        }
        second
    }

    /// Moves a body along the ground, up steps and along walls. Returns where it is, and what
    /// stopped it, if something did.
    pub fn walk(&self, at: Vec3, by: Vec2, wide: f32, tall: f32, step: f32) -> (Vec3, Option<What>) {
        let (mut p, mut hit) = (at, None);
        // What may be met on the way is looked up once, and not with every step.
        let (from, wides) = (Vec2::new(at.x, at.z), Vec2::splat(wide));
        let to = from + by;
        // Everybody who moves comes by here many times in every step, so memory is only asked for where there is a crowd of things.
        const FEW: usize = 32;
        let mut few = [(Vec3::ZERO, Vec3::ZERO); FEW];
        let (mut n, mut many_met) = (0, Vec::new());
        // In small steps, so that nothing thin is stepped through.
        let many = (by.length() / (wide * 0.7)).ceil().max(1.0) as usize;
        // Nothing under the feet matters, for nobody sinks here, and nothing over what every step of it may lift them to: a
        // tower has all its floors over each other.
        let over = at.y + tall + step * (many * 2) as f32;
        self.near(from.min(to) - wides, from.max(to) + wides, (at.y, over), |a, b, _| {
            if b.y <= at.y || a.y >= over { return }
            if n < FEW { few[n] = (a, b) } else { if n == FEW { many_met.extend(few) } many_met.push((a, b)) }
            n += 1;
        });
        let met: &[(Vec3, Vec3)] = if n <= FEW { &few[..n] } else { &many_met };
        let beside = |q: Vec3, a: &Vec3, b: &Vec3| a.x < q.x + wide && b.x > q.x - wide && a.z < q.z + wide && b.z > q.z - wide;
        let blocked = |q: Vec3| met.iter().any(|(a, b)| beside(q, a, b) && a.y < q.y + tall && b.y > q.y + 0.02);
        let part = by / many as f32;
        for _ in 0..many {
            for d in [Vec3::new(part.x, 0.0, 0.0), Vec3::new(0.0, 0.0, part.y)] {
                if d.x == 0.0 && d.z == 0.0 {
                    continue;
                }
                let next = p + d;
                if !blocked(next) { p = next; continue }
                // Up onto it, if it is only a step.
                let up = met.iter().filter(|(a, b)| beside(next, a, b) && b.y <= next.y + step).map(|m| m.1.y).fold(self.ground(next.x, next.z), f32::max);
                let raised = Vec3::new(next.x, up, next.z);
                if up > p.y + 0.02 && up <= p.y + step && !blocked(raised) {
                    p = raised;
                } else {
                    // Which of several it was is for `blocked` to say, so that both always say the same.
                    hit = self.blocked(next, wide, tall);
                }
            }
        }
        (p, hit)
    }

    /// The first hard thing along a line.
    pub fn ray(&self, from: Vec3, dir: Vec3, far: f32) -> Option<Struck> {
        let mut best: Option<Struck> = None;
        let inv = Vec3::ONE / Vec3::new(nudge(dir.x), nudge(dir.y), nudge(dir.z));
        // By pieces along the way, so that only what lies near it is asked.
        let piece = 8.0;
        let mut s = 0.0;
        while s < far {
            let e = (s + piece).min(far);
            let (a, b) = (from + dir * s, from + dir * e);
            let (lo, hi) = (a.min(b), a.max(b));
            self.near(Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z), (lo.y, hi.y), |min, max, what| {
                if let Some((t, normal)) = slab(from, inv, min, max)
                    && t <= far && best.is_none_or(|b| t < b.far) {
                        best = Some(Struck { far: t, normal, what });
                    }
            });
            if best.is_some_and(|b| b.far <= e) {
                break;
            }
            s = e;
        }
        // The ground, by walking along it.
        let far = best.map_or(far, |b| b.far);
        let mut s = 0.0;
        let step = 1.0;
        while s < far {
            let e = (s + step).min(far);
            let p = from + dir * e;
            let h = self.ground(p.x, p.z);
            if p.y < h && from.y + dir.y * s > h - 3.0 {
                let (mut lo, mut hi) = (s, e);
                for _ in 0..8 {
                    let m = (lo + hi) / 2.0;
                    let q = from + dir * m;
                    if q.y < self.ground(q.x, q.z) { hi = m } else { lo = m }
                }
                let q = from + dir * hi;
                let n = Vec3::new(self.ground(q.x - 0.5, q.z) - self.ground(q.x + 0.5, q.z), 1.0, self.ground(q.x, q.z - 0.5) - self.ground(q.x, q.z + 0.5)).normalize();
                return Some(Struck { far: hi, normal: n, what: What::Ground });
            }
            s = e;
        }
        best
    }

    /// So far that way from a place, or as far as there is room: what starts behind a wall would not meet it.
    pub fn before(&self, from: Vec3, dir: Vec3, far: f32) -> Vec3 {
        const ROOM: f32 = 0.12;
        from + dir * self.ray(from, dir, far + ROOM).map_or(far, |w| (w.far - ROOM).clamp(0.0, far))
    }

    /// Nothing hard lies between two places. Glass counts as nothing.
    pub fn sees(&self, a: Vec3, b: Vec3) -> bool {
        let d = b - a;
        let far = d.length();
        if far < 0.05 {
            return true;
        }
        match self.ray(a, d / far, far - 0.05) {
            None => true,
            Some(Struck { what: What::Gate(c, n), .. }) => {
                let pane = self.made.get(&c).is_some_and(|k| !k.gates[usize::from(n)].door) && self.shut(c, n).boards == 0;
                pane && self.ray(b, -d / far, far - 0.05).is_none_or(|s| matches!(s.what, What::Gate(c2, n2) if (c2, n2) == (c, n)))
            }
            Some(_) => false,
        }
    }

    /// How high the topmost thing over a spot is, be it a roof, a bridge or the ground: what comes out
    /// of the sky ends there, and below it is dry.
    pub fn dry_below(&self, x: f32, z: f32) -> f32 {
        self.support(Vec3::new(x, 0.0, z), 0.0, f32::INFINITY)
    }

    /// There is a roof overhead.
    pub fn roofed(&self, at: Vec3) -> bool {
        self.ray(at + Vec3::Y * 1.2, Vec3::Y, 9.0).is_some()
    }
}

fn nudge(v: f32) -> f32 {
    if v.abs() < 1e-6 { 1e-6 } else { v }
}

/// What is hard round a place, looked up once. It says the same as [`Places`] does, but that a pane is as good as a wall.
pub(super) struct Around<'a> {
    places: &'a Places,
    hard: Vec<(Vec3, Vec3)>,
}

impl Around<'_> {
    fn beside(&self, at: Vec3, wide: f32) -> impl Iterator<Item = &(Vec3, Vec3)> {
        self.hard.iter().filter(move |(a, b)| a.x < at.x + wide && b.x > at.x - wide && a.z < at.z + wide && b.z > at.z - wide)
    }
    pub(super) fn support(&self, at: Vec3, wide: f32, step: f32) -> f32 {
        self.beside(at, wide).map(|h| h.1.y).filter(|y| *y <= at.y + step).fold(self.places.ground(at.x, at.z), f32::max)
    }
    pub(super) fn blocked(&self, at: Vec3, wide: f32, tall: f32) -> bool {
        self.beside(at, wide).any(|(a, b)| a.y < at.y + tall && b.y > at.y + 0.02)
    }
    pub(super) fn sees(&self, a: Vec3, b: Vec3) -> bool {
        let far = a.distance(b);
        let dir = (b - a) / far.max(0.01);
        let inv = Vec3::ONE / Vec3::new(nudge(dir.x), nudge(dir.y), nudge(dir.z));
        !self.hard.iter().any(|(lo, hi)| slab(a, inv, *lo, *hi).is_some_and(|h| h.0 < far))
    }
}

fn slab(from: Vec3, inv: Vec3, min: Vec3, max: Vec3) -> Option<(f32, Vec3)> {
    let (a, b) = ((min - from) * inv, (max - from) * inv);
    let (lo, hi) = (a.min(b), a.max(b));
    let (near, far) = (lo.max_element(), hi.min_element());
    if near > far || near < 0.0 {
        return None;
    }
    let normal = if near == lo.x { -Vec3::X * inv.x.signum() } else if near == lo.y { -Vec3::Y * inv.y.signum() } else { -Vec3::Z * inv.z.signum() };
    Some((near, normal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{build::Sort, chunk::Station, world::Land};


    const WIDE: f32 = 0.3;
    const TALL: f32 = 1.75;

    /// Everywhere a body gets to on foot from a place, in half metres, doors taken as open.
    fn reach(places: &Places, from: Vec3, min: Vec3, max: Vec3) -> HashSet<(i32, i32, i32)> {
        let key = |p: Vec3| ((p.x * 2.0).round() as i32, (p.y * 2.0).round() as i32, (p.z * 2.0).round() as i32);
        let mut seen = HashSet::from([key(from)]);
        let mut left = VecDeque::from([from]);
        while let Some(p) = left.pop_front() {
            for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                let to = Vec3::new(((p.x + d.x * 0.5) * 2.0).round() / 2.0, p.y, ((p.z + d.y * 0.5) * 2.0).round() / 2.0);
                let (mut q, _) = places.walk(p, Vec2::new(to.x - p.x, to.z - p.z), WIDE, TALL, STEP);
                if (q - to).length() > 0.6 || Vec2::new(q.x - to.x, q.z - to.z).length() > 0.05 {
                    continue;
                }
                q.y = places.support(q, WIDE, STEP);
                if q.cmplt(min).any() || q.cmpgt(max).any() || p.y - q.y > 1.2 {
                    continue;
                }
                if seen.insert(key(q)) {
                    left.push_back(q);
                }
            }
        }
        seen
    }

    fn open_all(places: &mut Places, c: IVec2) {
        let many = places.chunk(c).gates.len() as u16;
        let changed = places.changed.entry(c).or_default();
        for n in 0..many {
            changed.gates.insert(n, Shut { open: true, broken: true, boards: 0, health: 0.0 });
        }
    }

    #[test]
    fn every_house_can_be_walked_through_to_the_roof() {
        let mut seen_tower = 0;
        let mut seen: HashMap<Sort, usize> = HashMap::new();
        let (mut rooms, mut reached) = (0, 0);
        for seed in 0..5_u64 {
            let mut places = Places::new(seed);
            let d = places.world.downtown;
            for c in [d, d + IVec2::X, d + IVec2::Y, IVec2::X, IVec2::new(-1, 1), IVec2::ZERO] {
                let chunk = places.chunk(c);
                open_all(&mut places, c);
                for h in &chunk.homes {
                    *seen.entry(h.sort).or_default() += 1;
                    let gate = chunk.gates.iter().find(|g| g.door && h.min.x < g.mid.x + 1.0 && h.max.x > g.mid.x - 1.0 && h.min.z < g.mid.z + 1.0 && h.max.z > g.mid.z - 1.0 && g.out != Vec3::ZERO).expect("no door");
                    let start = gate.mid - Vec3::Y * gate.half.y - gate.out * 0.6;
                    let got = reach(&places, start, h.min - Vec3::new(0.0, 1.0, 0.0), h.max + Vec3::new(0.0, 1.0, 0.0));
                    let is = |p: Vec3, near: f32| got.iter().any(|(x, y, z)| (Vec3::new(*x as f32, *y as f32, *z as f32) / 2.0 - p).length() < near);
                    for p in chunk.lairs.iter().filter(|p| p.cmpge(h.min).all() && p.cmple(h.max).all()) {
                        rooms += 1;
                        // In half strides, and where those do not fit, as those who live there look for a way.
                        let there = is(*p, 1.5) || super::super::path::find_within(&places, start, *p, WIDE, TALL, true, 20_000).points.last().is_some_and(|e| e.distance(*p) < 2.0);
                        if !there { println!("no way in: seed {seed} {:?} {p}", h.sort) }
                        reached += usize::from(there);
                    }
                    if let Some(t) = chunk.throne.filter(|t| h.tower && t.cmpge(h.min).all() && t.cmple(h.max).all()) {
                        seen_tower += 1;
                        let top = got.iter().map(|g| g.1).max();
                        assert!(is(t, 2.5), "{top:?} {t} seed {seed} {c}: no way up {} ({} floors, {} places)", h.name, h.floors, got.len());
                    }
                }
            }
        }
        println!("{rooms} rooms, {reached} reached, {seen_tower} towers, {seen:?}");
        assert!(seen_tower >= 5);
        assert!(reached as f32 > rooms as f32 * 0.995, "{reached} of {rooms}");
    }

    #[test]
    fn it_is_dry_in_every_room_and_wet_in_the_street() {
        let (mut rooms, mut wet) = (0, Vec::new());
        for seed in 0..5_u64 {
            let mut places = Places::new(seed);
            let d = places.world.downtown;
            for c in [d, d + IVec2::X, d + IVec2::Y, IVec2::X, IVec2::new(-1, 1), IVec2::ZERO] {
                let chunk = places.chunk(c);
                for h in &chunk.homes {
                    for p in chunk.lairs.iter().filter(|p| p.cmpge(h.min).all() && p.cmple(h.max).all()) {
                        rooms += 1;
                        if places.dry_below(p.x, p.z) < p.y + 1.5 { wet.push((seed, c, h.name.clone(), *p)) }
                    }
                }
            }
        }
        assert!(rooms > 100 && wet.is_empty(), "of {rooms} it rains into {}: {:?}", wet.len(), wet.first());
        let mut places = Places::new(5);
        let out = Vec3::new(700.0, 0.0, 480.0);
        places.chunk(crate::sim::world::chunk_of(out));
        assert!(places.dry_below(out.x, out.z) < places.ground(out.x, out.z) + 0.5);
    }

    #[test]
    fn home_has_what_one_needs() {
        for seed in 0..8 {
            let mut places = Places::new(seed);
            let c = places.chunk(IVec2::ZERO);
            for s in [Station::Fire, Station::Bench, Station::Bed, Station::Stash, Station::Quests, Station::Dummy, Station::Stove, Station::Guitar] {
                assert!(c.stations.iter().any(|k| k.0 == s), "seed {seed}: no {s:?}");
            }
            assert!(c.people.len() >= 8 && c.cars.len() >= 2);
        }
    }

    #[test]
    fn all_lands_can_be_made_and_have_nothing_odd_in_them() {
        let world = World::new(11);
        let mut kinds: HashMap<Land, usize> = HashMap::new();
        let begun = std::time::Instant::now();
        let mut many = 0;
        for x in -24..24 {
            for z in -24..24 {
                let c = IVec2::new(x, z);
                let n = kinds.entry(world.land(c)).or_default();
                *n += 1;
                if *n > 7 {
                    continue;
                }
                let k = make(&world, c);
                many += 1;
                assert!(k.heights.iter().all(|h| h.is_finite()));
                assert!(k.solids.iter().all(|s| s.min.is_finite() && s.max.cmpge(s.min).all()));
                assert!(k.solids.len() < 60_000);
            }
        }
        println!("{:.2} ms each", begun.elapsed().as_secs_f32() * 1000.0 / many as f32);
        assert!(kinds.len() > 8, "{kinds:?}");
    }

    #[test]
    fn an_open_doorway_is_open_only_in_the_middle() {
        for turn in 0..4 {
            let mut places = Places::new(2);
            let at = Vec3::new(101.0, 0.0, 102.0);
            let door = |on| Placed { id: 1, what: Works::Doorway, at, turn, health: 1.0, on, heaps: Vec::new(), items: Vec::new() };
            let along = if turn % 2 == 0 { Vec3::X } else { Vec3::Z };
            places.changed.entry(chunk_of(at)).or_default().placed = vec![door(true)];
            assert!(places.blocked(at, WIDE, TALL).is_none(), "one gets through");
            assert!(places.blocked(at + along * 0.75, WIDE, TALL).is_some() && places.blocked(at - along * 0.75, WIDE, TALL).is_some(), "but not through its planks");
            places.changed.entry(chunk_of(at)).or_default().placed = vec![door(false)];
            assert!(places.blocked(at, WIDE, TALL).is_some());
        }
    }

    #[test]
    fn walls_stop_and_open_doors_do_not() {
        let mut places = Places::new(2);
        let c = IVec2::X;
        let chunk = places.chunk(c);
        let (n, gate) = chunk.gates.iter().enumerate().find(|(_, g)| g.door).unwrap();
        let from = gate.mid - Vec3::Y * gate.half.y + gate.out * 1.2;
        let by = -Vec2::new(gate.out.x, gate.out.z) * 2.0;
        let set = |places: &mut Places, open| places.changed.entry(c).or_default().gates.insert(n as u16, Shut { open, broken: false, boards: 0, health: 1.0 });
        set(&mut places, false);
        let (p, hit) = places.walk(from, by, WIDE, TALL, STEP);
        assert!(p.distance(from) < 1.2 && matches!(hit, Some(What::Gate(..))), "{hit:?}");
        assert!(matches!(places.ray(from + Vec3::Y, -gate.out, 3.0).map(|s| s.what), Some(What::Gate(..))));
        set(&mut places, true);
        let (p, _) = places.walk(from, by, WIDE, TALL, STEP);
        assert!(p.distance(from) > 1.9);
    }
}
