//! What there is to come across on the way: where each of them stands, and what comes of touching one.
//! How they are built is in `sights.rs`; what each is, in [`crate::data::finds`].
//!
//! Where they stand is settled from the seed alone and before a chunk is made, so that the ground can be
//! level under them and nothing grows in them, and so that a mast can tell of them from far away.

use super::{
    chunk::{Chunk},
    game::{Game, Tell, Who},
    make::{self, trail},
    pastime::MAST,
    world::{CHUNK, HIGHWAY, Land, World, chunk_of, chunk_seed, level_at},
};
use crate::data::{cues::Cue, finds::{Find, Gives, Where}, stuff::{Heap, heap}};
use glam::{IVec2, Quat, Vec2, Vec3};
use oz_core::rng::Rng;
use std::f32::consts::{FRAC_PI_2, PI};

/// Of how many places in the wild where nothing else is one is large, and how many others have a second small one.
const LARGE: f32 = 0.11;
const SECOND: f32 = 0.2;
/// How often what stands by a road is what a place by a road gets, rather than something for anywhere.
const BY_THE_WAY: f32 = 0.6;
/// Of how many blocks in town one lot is one, and how many have a small one besides.
const LOTS: f32 = 0.42;
const IN_TOWN: f32 = 0.6;
/// Metres of level ground round one beyond its own room, and those over which it runs into the rest.
const APRON: f32 = 1.5;
const RUNS_OUT: f32 = 4.5;
/// Metres of verge between a road, rails or a trail and what stands by it, and how far off that may be.
const ROAD: f32 = 5.6;
const RAILS: f32 = super::train::CLEAR;
const TRAIL: f32 = 2.2;
const BESIDE: f32 = 9.0;
/// The most the ground may rise or fall where one is put (m), and the height of what stands in a frozen lake.
const STEEP: f32 = 5.0;
const ISLAND: f32 = -1.9;
const ICE: f32 = -2.4;
/// How many spots are looked at for each.
const TRIES: usize = 14;
/// Those that were touched are kept beside what was opened, from this number on.
const TOUCHED: u16 = MAST + 98;
/// What rides a rope is in no cabin of the great wheel.
pub const ROPE: u8 = u8::MAX;
/// Metres a second down a rope, at most, and seconds until that.
const ROPE_FAST: f32 = 13.0;
const ROPE_STARTS: f32 = 1.4;

/// One that stands somewhere.
#[derive(Clone, Debug)]
pub struct Found {
    pub what: Find,
    pub at: Vec3,
    pub yaw: f32,
    pub room: f32,
    /// The heads of those in it that can turn them.
    pub heads: Vec<Head>,
}

/// Somebody's head, which may still move.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub at: Vec3,
    pub yaw: f32,
    /// How it hangs until something happens.
    pub nods: f32,
    pub paint: u8,
    pub look: u32,
}

impl Found {
    /// A place in it, in the world.
    pub fn to(&self, p: [f32; 3]) -> Vec3 {
        self.at + Quat::from_rotation_y(self.yaw) * Vec3::from(p)
    }
}

/// Where one is to stand, in its chunk's own metres.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub what: Find,
    pub at: Vec2,
    pub yaw: f32,
    pub level: f32,
}

impl Spot {
    /// How level the ground is made at a place: 1 where it stands, 0 where the land goes on as it was.
    pub fn levels(&self, p: Vec2) -> f32 {
        let off = p.distance(self.at) - self.what.facts().room - APRON;
        oz_core::noise::smooth(1.0 - off / RUNS_OUT)
    }
}

/// One of a list, so that neighbours never have the same.
fn turn_of(world: &World, at: IVec2, list: &[Find]) -> Option<Find> {
    const COUNTRY: i32 = 6;
    let shift = chunk_seed(world.seed ^ 0xf1d0, at.div_euclid(IVec2::splat(COUNTRY))) % 97;
    let n = (at.x + 2 * at.y + shift as i32).rem_euclid(list.len().max(1) as i32);
    list.get(n as usize).copied()
}

/// The large one that has a chunk to itself, if there is one. `lonely`: something else does.
pub fn landmark(world: &World, at: IVec2, land: Land, lonely: bool) -> Option<Find> {
    let line = |v: i32| v.rem_euclid(HIGHWAY);
    let beside = |v: i32| matches!(line(v), 0 | 4 | 7);
    if lonely || land.urban() || land == Land::Settlement || world.rail(at) && !super::train::halt(world, at) || beside(at.x) || beside(at.y) || world.corners(at).height_free() { return None }
    let mut rng = Rng::new(chunk_seed(world.seed ^ 0xf1d1, at));
    if !rng.chance(LARGE) { return None }
    rng.pick(&Find::of(land, Where::Alone)).copied()
}

/// Which way a quarter turn looks that looks most nearly along `way`.
fn facing(way: Vec2) -> f32 {
    if way.x.abs() > way.y.abs() { FRAC_PI_2.copysign(way.x) } else if way.y >= 0.0 { 0.0 } else { PI }
}

/// Where the small ones of a chunk out in the country stand.
pub fn plan(world: &World, at: IVec2, land: Land) -> Vec<Spot> {
    let mut out: Vec<Spot> = Vec::new();
    if land.urban() || land == Land::Settlement { return out }
    let mut rng = Rng::new(chunk_seed(world.seed ^ 0xf1d2, at));
    let line = |v: i32| v.rem_euclid(HIGHWAY);
    let road = matches!(line(at.x), 0 | 7) || matches!(line(at.y), 0 | 7);
    let trail = !world.rail(at) && !super::train::halt(world, at) && (line(at.x) == HIGHWAY / 2 || line(at.y) == HIGHWAY / 2);
    let way = if world.rail(at) && !super::train::halt(world, at) { Some(Where::Rails) } else if road { Some(Where::Road) } else if trail { Some(Where::Trail) } else { None };
    for n in 0..if rng.chance(SECOND) { 2 } else { 1 } {
        let first = way.filter(|_| n == 0 && rng.chance(BY_THE_WAY));
        // Where there is no room by the way, there may be some elsewhere.
        let spot = first.into_iter().chain([Where::Open]).find_map(|place| {
            let list = Find::of(land, place);
            // The second is half the list further on.
            let what = turn_of(world, at + IVec2::X * (n * list.len() as i32 / 2), &list)?;
            settles(world, at, place, what, &out, &mut rng)
        });
        out.extend(spot);
    }
    out
}

/// The best of a few spots in a chunk for one of them, if any will do.
fn settles(world: &World, at: IVec2, place: Where, what: Find, others: &[Spot], rng: &mut Rng) -> Option<Spot> {
    let corner = at.as_vec2() * CHUNK;
    let corners = world.corners(at);
    // One along the rails gives way to them; one across them goes on.
    let crosses = |v: i32| v.rem_euclid(HIGHWAY) == HIGHWAY / 2;
    let trails = [crosses(at.x) && !world.rail(at) && !super::train::halt(world, at), crosses(at.y)];
    let r = what.facts().room;
    let edge = r + APRON + RUNS_OUT;
    let mut best: Option<(f32, Spot)> = None;
    for _ in 0..TRIES {
        let p = Vec2::new(rng.range(edge, CHUNK - edge), rng.range(edge, CHUNK - edge));
        let p = if place == Where::Rails { Vec2::new(if p.x < CHUNK / 2.0 { CHUNK / 2.0 - RAILS - r } else { CHUNK / 2.0 + RAILS + r }, p.y) } else { p };
        let q = corner + p;
        let turned = f32::from(rng.below(4) as u8) * FRAC_PI_2;
        // How near the ways are that go by, and where to.
        let [dx, dz] = world.roads_near(q);
        let path = |along_z: bool| { let (along, off, line) = if along_z { (q.y, p.x, at.x) } else { (q.x, p.y, at.y) }; off - CHUNK / 2.0 - trail(world, line, along_z, along) };
        let (tx, tz) = (if trails[0] { path(true) } else { f32::MAX }, if trails[1] { path(false) } else { f32::MAX });
        let rail = if world.rail(at) && !super::train::halt(world, at) { p.x - CHUNK / 2.0 } else { f32::MAX };
        if dx.min(dz) < ROAD + r || tx.abs().min(tz.abs()) < TRAIL + r || rail.abs() < RAILS + r - 0.01 { continue }
        let (far, yaw) = match place {
            Where::Road => {
                // To which side the road is shows a little further on.
                let side = |d: Vec2, n: usize| if world.roads_near(q + d * 2.0)[n] < world.roads_near(q)[n] { d } else { -d };
                if dx < dz { (dx - ROAD - r, facing(side(Vec2::X, 0))) } else { (dz - ROAD - r, facing(side(Vec2::Y, 1))) }
            }
            Where::Rails => (0.0, facing(Vec2::new(-rail, 0.0))),
            Where::Trail => if tx.abs() < tz.abs() { (tx.abs() - TRAIL - r, facing(Vec2::new(-tx, 0.0))) } else { (tz.abs() - TRAIL - r, facing(Vec2::new(0.0, -tz))) },
            _ => (0.0, turned),
        };
        if far > BESIDE || others.iter().any(|o| o.at.distance(p) < o.what.facts().room + r + APRON * 2.0 + RUNS_OUT) { continue }
        let h = |d: Vec2| world.height(&corners, at, q + d * (r + APRON));
        let all = [h(Vec2::ZERO), h(Vec2::X), h(Vec2::NEG_X), h(Vec2::Y), h(Vec2::NEG_Y)];
        let (lo, hi) = all.iter().fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(*h), b.max(*h)));
        // Beside a road or rails it is as low as they are.
        let level = if dx.min(dz) < ROAD + edge + 2.0 || rail.abs() < RAILS + edge { 0.0 } else if all[0] < ICE && !what.on_ice() { ISLAND } else { all[0] };
        let score = hi - lo + far * 0.2;
        if hi - lo < STEEP && best.is_none_or(|b| score < b.0) { best = Some((score, Spot { what, at: p, yaw, level })) }
    }
    best.map(|b| b.1)
}

/// Which lot of a block in town is one, and what: none of the lots that are `taken`.
pub fn lot(world: &World, at: IVec2, land: Land, taken: Option<usize>) -> Option<(usize, Find)> {
    let mut rng = Rng::new(chunk_seed(world.seed ^ 0xf1d3, at));
    if !rng.chance(LOTS) { return None }
    let what = turn_of(world, at, &Find::of(land, Where::Lot))?;
    let n = rng.below(4);
    Some((if taken == Some(n) { (n + 1) % 4 } else { n }, what))
}

/// Puts a small one in a block of town where there is room left.
pub fn in_town(world: &World, c: &mut Chunk) {
    let mut rng = Rng::new(chunk_seed(world.seed ^ 0xf1d4, c.at));
    if world.rail(c.at) && !super::train::halt(world, c.at) && let Some(what) = turn_of(world, c.at, &Find::of(c.land, Where::Rails)) {
        let r = what.facts().room;
        for z in [20.0, 44.0, 32.0] { for side in [-1.0_f32, 1.0] {
            let p = Vec2::new(CHUNK / 2.0 + side * (RAILS + r), z);
            if super::tableaux::free(c, p, r) { build(c, &mut rng, Spot { what, at: p, yaw: facing(Vec2::new(-side, 0.0)), level: 0.0 }); return }
        } }
    }
    if !rng.chance(IN_TOWN) { return }
    let list = Find::of(c.land, Where::Open);
    for n in 0..3 {
        let Some(what) = turn_of(world, c.at + IVec2::X * n, &list) else { return };
        if let Some(p) = super::tableaux::room_for(world, c, &mut rng, what.facts().room) {
            let yaw = f32::from(rng.below(4) as u8) * FRAC_PI_2;
            build(c, &mut rng, Spot { what, at: p, yaw, level: 0.0 });
            return;
        }
    }
}

/// Puts one where it was planned.
pub fn build(c: &mut Chunk, rng: &mut Rng, s: Spot) {
    let w = c.corner();
    // In town the pavement is a little higher than the ground, and the middle of a pad is what it was made.
    let y = c.height(w.x + s.at.x, w.z + s.at.y);
    let at = Vec3::new(s.at.x, y, s.at.y);
    c.finds.push(Found { what: s.what, at: w + at, yaw: s.yaw, room: s.what.facts().room, heads: Vec::new() });
    super::sights::build(c, rng, s.what, at, s.yaw);
    let (p, room) = (Vec2::new(w.x, w.z) + s.at, s.what.facts().room);
    c.open.retain(|o| Vec2::new(o.x, o.z).distance(p) > room + 1.0);
}

/// Whether a place is in the room of one of those that are there already.
pub fn taken(c: &Chunk, at: Vec2, room: f32) -> bool {
    c.finds.iter().any(|f| Vec2::new(f.at.x, f.at.z).distance(at) < f.room + room)
}

impl Game {
    /// The handle of a find: which of the things to touch it is, and where the hand goes.
    pub fn handle(&mut self, c: IVec2, find: usize) -> Option<(super::touch::Spot, Vec3)> {
        self.places.chunk(c).touches.iter().enumerate().find(|(_, t)| t.find == Some(find as u8)).map(|(n, t)| ((c, n as u16), t.aim()))
    }
    /// Somebody touched it at some time, and it shows.
    pub fn touched(&self, c: IVec2, n: usize) -> bool {
        self.places.changed.get(&c).is_some_and(|k| k.opened.contains_key(&(TOUCHED + n as u16)))
    }

    /// For pictures: as if a hand had been on everything round here.
    pub fn touches_all_near(&mut self) {
        let here = chunk_of(self.hero.at);
        for c in (-1..=1).flat_map(|x| (-1..=1).map(move |z| here + IVec2::new(x, z))) {
            for n in 0..self.places.chunk(c).finds.len() { self.places.changed.entry(c).or_default().opened.entry(TOUCHED + n as u16).or_insert(1); }
        }
    }

    /// What the button says at one, if there is anything left to do.
    pub(super) fn find_words(&self, c: IVec2, n: u8) -> Option<String> {
        let t = self.places.made.get(&c)?.finds.get(usize::from(n))?.what.facts().touch?;
        (t.again || self.can_open(c, TOUCHED + u16::from(n))).then(|| t.verb.into())
    }

    /// One presses it: whoever does pays, and rides if there is a rope.
    pub(super) fn uses_find(&mut self, spot: super::touch::Spot, n: u8) {
        let (c, n) = (spot.0, usize::from(n));
        let Some(f) = self.places.chunk(c).finds.get(n).cloned() else { return };
        let Some(t) = f.what.facts().touch else { return };
        let new = self.can_open(c, TOUCHED + n as u16);
        if !new && !t.again { return }
        if let (Some((what, many)), true) = (t.costs, new) {
            let cost = [heap(what, many)];
            if !self.pay(&cost) { self.lack(&cost); return }
        }
        if t.gives.contains(&Gives::Rope) { self.takes_rope(&f) }
        self.lays_hand(spot, super::touch::How::Tap);
    }

    /// What comes of it, for all of them. Whether anything did.
    pub(super) fn find_used(&mut self, who: Who, c: IVec2, n: u8, at: Vec3) -> bool {
        let n = usize::from(n);
        let Some(t) = self.places.chunk(c).finds.get(n).and_then(|f| f.what.facts().touch) else { return false };
        let key = TOUCHED + n as u16;
        let new = self.can_open(c, key);
        if !new && !t.again { return false }
        self.tell(Tell::Cue { cue: t.cue, at });
        if !new { return true }
        let day = self.day();
        self.change(c, |k| { k.opened.insert(key, day); });
        if !t.says.is_empty() { self.tell(Tell::Speech { at: at + Vec3::Y * 0.7, words: t.says.into() }) }
        let level = f32::from(level_at(Vec2::new(at.x, at.z)));
        self.worth_telling(at);
        // One learns something from a large one, and is told what it was.
        let large = self.places.chunk(c).finds.get(n).map(|f| f.what).filter(|f| f.large());
        if let Some(f) = large { self.tell(Tell::Paid { tokens: 12, learned: 50.0 + 8.0 * level, words: f.facts().name.into() }) }
        for g in t.gives { self.gives(who, *g, c, at) }
        true
    }

    /// Whoever is at a large one that still has something to give has enough to do: nothing else comes for them.
    pub(super) fn finds_are_enough(&mut self, ones: &[super::encounters::One]) {
        /// So far from the middle of its room one is still there, in metres.
        const ROUND_IT: f32 = 6.0;
        for o in ones {
            let c = chunk_of(o.at);
            let there = self.places.made.get(&c).into_iter().flat_map(|k| k.finds.iter().enumerate()).find(|(_, f)| f.what.large() && super::body::xz(f.at - o.at).length() < f.room + ROUND_IT).map(|(n, f)| (n, f.at));
            if let Some((n, at)) = there && !self.touched(c, n) { self.worth_telling(at) }
        }
    }

    fn gives(&mut self, who: Who, what: Gives, c: IVec2, at: Vec3) {
        /// Metres within which music and good spirits reach somebody, and from where company comes.
        const REACHES: f32 = 24.0;
        const COMES: (f32, f32) = (26.0, 46.0);
        /// The most of anything that comes out in one heap.
        const HEAP: u16 = 20;
        match what {
            Gives::Thing(least) => self.reward(at, 1, least),
            Gives::Heap(what, many) => { let mut left = many; while left > 0 { let n = left.min(HEAP); left -= n; self.throw(super::loot::Loot::Heap(Heap { what, many: n }), at + Vec3::Y * 0.4, 1.1) } }
            Gives::Places => { let (chunks, found) = self.mast_shows(c); self.tell(Tell::Seen { chunks, found }) }
            Gives::Treasure => self.finds_map(at),
            Gives::Cheer(seconds) => self.cheers(at, REACHES, seconds),
            Gives::Company(many) => self.wave(at, many, COMES.0, COMES.1),
            Gives::Firework => self.tell(Tell::Firework { at: at + Vec3::Y * 22.0 }),
            Gives::Mends(by) => self.tell_one(who, Tell::Mend(by)),
            Gives::Tune => self.tell(Tell::Tune { good: 1.0, at, longer: false }),
            Gives::Rope => {}
        }
    }

    fn takes_rope(&mut self, f: &Found) {
        let (from, to) = super::sights::ROPE_ENDS;
        self.hero.rope = [f.to(from), f.to(to)];
        self.hero.rides = Some((ROPE, 0.0));
    }

    /// Goes down a rope, until the end of it or until one lets go.
    pub(super) fn rides_rope(&mut self, wants_out: bool, dt: f32) -> bool {
        let Some((_, t)) = self.hero.rides else { return false };
        let [from, to] = self.hero.rope;
        let t = t + dt;
        let far = ROPE_FAST * if t < ROPE_STARTS { t * t / (2.0 * ROPE_STARTS) } else { t - ROPE_STARTS / 2.0 };
        let k = far / from.distance(to).max(0.1);
        let vel = (to - from).normalize_or_zero() * ROPE_FAST * (t / ROPE_STARTS).min(1.0);
        if k >= 1.0 || wants_out && t > 0.3 || self.hero.down.is_some() {
            self.hero.rides = None;
            self.hero.at = from.lerp(to, k.min(1.0));
            // Whoever lets go flies on; at the end there is a heap of leaves.
            self.hero.vel = if k >= 1.0 { Vec3::ZERO } else { vel };
            self.hero.shake = self.hero.shake.max(0.3);
            self.cue(Cue::Land);
            return true;
        }
        self.hero.rides = Some((ROPE, t));
        self.hero.at = from.lerp(to, k);
        (self.hero.vel, self.hero.on_ground, self.hero.crouch, self.hero.run) = (Vec3::ZERO, true, false, false);
        true
    }
}

/// Which chunks round one have something large, for what is seen of it from afar.
pub fn landmarks_near(world: &World, at: IVec2, far: i32) -> Vec<(IVec2, Find)> {
    (-far..=far).flat_map(|x| (-far..=far).map(move |z| at + IVec2::new(x, z))).filter_map(|c| make::large_at(world, c).map(|f| (c, f))).collect()
}
