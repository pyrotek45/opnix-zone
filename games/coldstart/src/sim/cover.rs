//! What stops a shot, a blast and a look besides walls: cars and the wagons of the train. And what a
//! blast breaks. [`Places`](super::places::Places) knows only what stands still.

use super::{
    car::{BATTERY, BODY, Car, DEAD, TYRES},
    chunk::CarKind,
    game::{Ask, Game, News},
    places::{Struck, What},
    world::{chunk_of, train},
};
use crate::data::{cues::Cue, recipes::Works};
use glam::{IVec2, Vec3};
use oz_core::model::Paint;

/// How much worse a shot leaves the body of a car, and a tyre: they are thinner.
const SHOT_DENTS: f32 = 0.008;
const SHOT_FLATTENS: f32 = 0.03;
/// Of the body, for each point of what a blow of one of them would do to somebody.
const BLOW_DENTS: f32 = 0.004;
/// Of the body, what a blast right beside it takes.
const BLAST_DENTS: f32 = 0.12;
/// What a blast does to a door, a pane or a wall somebody built, for each square metre of its reach. A pipe
/// bomb takes a door with it, a rocket a pane and half a board.
const BREAKS: f32 = 8.0;
/// Where the axles are, in shares of half the length of a car, and how high a wheel is, in shares of half
/// its height.
const AXLES: (f32, f32) = (0.5, 0.82);
const WHEEL_HIGH: f32 = 0.75;
/// Seconds the lamps of a car burn on a full battery when the engine is off.
const LAMPS_LAST: f32 = 900.0;
/// Steps between two looks at that.
pub(super) const LAMPS_EVERY: u64 = 60;

/// Of its harm, what is left of a round on the other side of a plank; how many it goes through; how far past the face of
/// one it is looked for again (m), and how often that is done.
pub(super) const PLANK_LEAVES: f32 = 0.8;
const PLANKS_MOST: usize = 3;
const PAST_A_PLANK: f32 = 0.09;
const PLANK_LOOKS: usize = 24;

type Solid = (Vec3, Vec3);
const fn s(a: [f32; 3], b: [f32; 3]) -> Solid { (Vec3::from_array(a), Vec3::from_array(b)) }
/// The parts of each kind of car a shot does not go through, as they are drawn, in the car's own directions.
/// The windows have no glass. A bike is no cover.
fn solids(kind: CarKind) -> &'static [Solid] {
    static HATCH: [Solid; 2] = [s([-0.86, 0.08, -1.95], [0.86, 0.82, 1.95]), s([-0.7, 1.36, -0.5], [0.7, 1.44, 1.3])];
    static PICKUP: [Solid; 2] = [s([-0.95, 0.1, -2.45], [0.95, 1.11, 2.45]), s([-0.8, 1.66, -0.85], [0.8, 1.74, 0.2])];
    static VAN: [Solid; 3] = [s([-0.98, 0.1, -2.5], [0.98, 1.14, 2.54]), s([-1.0, 1.14, -0.95], [1.0, 2.1, 2.54]), s([-0.98, 2.02, -1.75], [0.98, 2.1, -0.95])];
    static TRUCK: [Solid; 3] = [s([-1.16, 0.2, -3.7], [1.16, 1.4, 3.6]), s([-1.12, 1.4, -1.8], [1.12, 2.7, -1.7]), s([-1.12, 2.65, -3.5], [1.12, 2.75, -1.7])];
    match kind { CarKind::Hatch => &HATCH, CarKind::Pickup => &PICKUP, CarKind::Van => &VAN, CarKind::Truck => &TRUCK, CarKind::Bike => &[] }
}

/// Where a line enters a box, and out of which side.
fn enters(from: Vec3, dir: Vec3, (min, max): Solid) -> Option<(f32, Vec3)> {
    let inv = dir.map(|v| if v.abs() < 1e-6 { 1e6 } else { 1.0 / v });
    let (a, b) = ((min - from) * inv, (max - from) * inv);
    let (lo, hi) = (a.min(b), a.max(b));
    let near = lo.max_element();
    if near < 0.0 || near > hi.min_element() { return None }
    let side = if near == lo.x { Vec3::X } else if near == lo.y { Vec3::Y } else { Vec3::Z };
    Some((near, -side * dir.dot(side).signum()))
}

/// Whether somebody is in it, or on the back of it: then it is not in their way.
fn holds(c: &Car, p: Vec3) -> bool {
    let q = c.lies().turned().inverse() * (p - c.at);
    let h = c.half();
    q.x.abs() < h.x + 0.05 && q.z.abs() < h.z + 0.05 && q.y > -0.1 && q.y < h.y * 2.0 + 0.3
}

fn meets(c: &Car, from: Vec3, dir: Vec3) -> Option<(f32, Vec3)> {
    let turned = c.lies().turned();
    let (p, d) = (turned.inverse() * (from - c.at), turned.inverse() * dir);
    solids(c.kind).iter().filter_map(|b| enters(p, d, *b)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(t, n)| (t, turned * n))
}

impl Game {
    /// The first car or wagon on a line. One that somebody at the near end sits in is not in the way, and
    /// nor is one at the far end, if this is `to` somebody.
    fn metal(&self, from: Vec3, dir: Vec3, far: f32, but: Option<u32>, to: bool) -> Option<Struck> {
        let end = from + dir * far;
        let mut best: Option<Struck> = None;
        for c in &self.cars {
            let along = (c.at - from).dot(dir).clamp(0.0, far);
            if Some(c.id) == but || (from + dir * along).distance_squared(c.at) > 25.0 || holds(c, from) || to && holds(c, end) { continue }
            if let Some((t, normal)) = meets(c, from, dir) && t < best.map_or(far, |b| b.far) { best = Some(Struck { far: t, normal, what: What::Car(c.id) }) }
        }
        // The line of rails nearest to here, if this gets anywhere near it.
        if self.places.world.rail(chunk_of(from)) || self.places.world.rail(chunk_of(end)) {
            for (i, (mid, _)) in train::near(from, self.clock).enumerate() {
                if enters(from, dir, (mid - train::WAGON - Vec3::splat(0.6), mid + train::WAGON + Vec3::splat(0.6))).is_none() && (from - mid).abs().cmpgt(train::WAGON + Vec3::splat(0.6)).any() { continue }
                for (lo, hi) in train::solid(i % train::WAGONS == 0, if i < train::WAGONS { 1.0 } else { -1.0 }) { if let Some((t, normal)) = enters(from, dir, (mid + lo, mid + hi)) && t < best.map_or(far, |b| b.far) { best = Some(Struck { far: t, normal, what: What::Wagon }) } }
            }
        }
        best
    }

    /// The first hard thing on a line, whatever it is.
    pub fn line(&self, from: Vec3, dir: Vec3, far: f32) -> Option<Struck> {
        self.line_past(from, dir, far, None)
    }
    /// The same, for whoever looks at a car they are in themselves.
    pub fn line_past(&self, from: Vec3, dir: Vec3, far: f32, but: Option<u32>) -> Option<Struck> {
        let wall = self.places.ray(from, dir, far);
        self.metal(from, dir, wall.map_or(far, |w| w.far), but, false).or(wall)
    }
    /// The first thing on a line that stops a round, and the planks it goes through before that, the nearest first: boards
    /// over a door or a window, a wooden door, and whatever somebody built of wood.
    pub fn line_through(&self, from: Vec3, dir: Vec3, far: f32) -> (Option<Struck>, Vec<Struck>) {
        let mut planks: Vec<Struck> = Vec::new();
        let mut gone = 0.0;
        for _ in 0..PLANK_LOOKS {
            let Some(w) = self.line(from + dir * gone, dir, far - gone) else { return (None, planks) };
            let w = Struck { far: w.far + gone, ..w };
            if !self.is_plank(&w.what) { return (Some(w), planks) }
            // The same board is met again until the round is out of it.
            if planks.last().is_none_or(|p| p.what != w.what) {
                if planks.len() == PLANKS_MOST { return (Some(w), planks) }
                planks.push(w);
            }
            gone = w.far + PAST_A_PLANK;
            if gone >= far { return (None, planks) }
        }
        (None, planks)
    }
    /// Wood no thicker than a hand: a round goes through it.
    fn is_plank(&self, what: &What) -> bool {
        match *what {
            What::Gate(c, n) => self.places.shut(c, n).boards > 0 || self.places.made.get(&c).is_some_and(|k| k.gates[usize::from(n)].door),
            What::Placed(c, id) => self.places.changed.get(&c).and_then(|k| k.placed.iter().find(|p| p.id == id)).is_some_and(|p| matches!(p.what, Works::Wall | Works::Doorway | Works::Window | Works::Fence)),
            _ => false,
        }
    }

    /// Nothing hard lies between two places. Glass counts as nothing.
    pub fn sees(&self, a: Vec3, b: Vec3) -> bool {
        let far = a.distance(b);
        self.places.sees(a, b) && (far < 0.05 || self.metal(a, (b - a) / far, far - 0.05, None, true).is_none())
    }
    /// What is between two places, glass as well: a hand does not reach through it.
    pub fn between(&self, a: Vec3, b: Vec3) -> Option<Struck> {
        let far = a.distance(b);
        if far < 0.05 { return None }
        let dir = (b - a) / far;
        let wall = self.places.ray(a, dir, far - 0.05);
        self.metal(a, dir, wall.map_or(far - 0.05, |w| w.far), None, true).or(wall)
    }

    /// What flies up where something is hit.
    pub fn made_of(&self, w: &Struck, at: Vec3) -> Paint {
        match w.what {
            What::Ground => self.surface(at),
            What::Gate(c, n) => if self.places.made.get(&c).is_some_and(|k| k.gates[usize::from(n)].door) || self.places.shut(c, n).boards > 0 { Paint::Wood } else { Paint::Glass },
            What::Placed(c, id) => self.places.changed.get(&c).and_then(|k| k.placed.iter().find(|p| p.id == id)).map_or(Paint::Concrete, |p| p.what.facts().paint),
            What::Car(_) | What::Wagon => Paint::Steel,
            What::Wall => Paint::Concrete,
        }
    }

    /// A shot has hit a car.
    pub(super) fn shot_dents(&mut self, id: u32, at: Vec3) {
        let Some(c) = self.cars.iter().find(|c| c.id == id) else { return };
        let (q, h) = (c.lies().turned().inverse() * (at - c.at), c.half());
        let tyre = q.y < h.y * WHEEL_HIGH && (AXLES.0..AXLES.1).contains(&(q.z.abs() / h.z)) && q.x.abs() > h.x * 0.8;
        let (part, by) = if tyre { (TYRES, SHOT_FLATTENS) } else { (BODY, SHOT_DENTS) };
        self.ask(Ask::Dent { car: id, part: part as u8, by });
    }

    /// Whether the car somebody sits in takes a blow for them: a closed one does, for as long as its body lasts.
    pub(super) fn car_takes(&mut self, harm: f32) -> bool {
        let Some(c) = self.my_car() else { return false };
        if c.kind == CarKind::Bike || c.parts[BODY] <= DEAD { return false }
        let (car, at) = (c.id, c.at + Vec3::Y);
        self.news.push(News::CueAt(Cue::Clang, at));
        self.news.push(News::Struck { at, normal: Vec3::Y, paint: Paint::Steel });
        self.hero.shake = self.hero.shake.max(0.25);
        self.ask(Ask::Dent { car, part: BODY as u8, by: harm * BLOW_DENTS });
        true
    }

    /// Where the world is kept: a part of a car is that much worse.
    pub(super) fn dent(&mut self, id: u32, part: u8, by: f32) {
        let Some(c) = self.cars.iter_mut().find(|c| c.id == id) else { return };
        let Some(p) = c.parts.get_mut(usize::from(part)) else { return };
        let was = *p;
        *p = (*p - by).max(0.0);
        if was != *p { self.show_car(id) }
    }

    /// Where the world is kept: a blast breaks what it reaches.
    pub fn breaks(&mut self, at: Vec3, reach: f32) {
        if !self.keeps || !at.is_finite() || !(0.0..=30.0).contains(&reach) { return }
        let mut gates: Vec<(IVec2, u16, f32)> = Vec::new();
        let mut built: Vec<(IVec2, u32, f32)> = Vec::new();
        let share = |off: f32| BREAKS * reach * reach * (1.0 - 0.6 * off / reach);
        let hits = |to: Vec3, what: What| { let d = to - at; let far = d.length(); far < 0.05 || self.line(at, d / far, far + 0.02).is_none_or(|w| w.what == what || w.far > far - 0.02) };
        let c = chunk_of(at);
        for x in -1..=1 { for z in -1..=1 {
            let c = c + IVec2::new(x, z);
            if let Some(k) = self.places.made.get(&c) {
                for (n, g) in k.gates.iter().enumerate() {
                    let to = at.clamp(g.mid - g.half, g.mid + g.half);
                    let off = to.distance(at);
                    if off < reach && self.places.shut(c, n as u16).shut() && hits(to, What::Gate(c, n as u16)) { gates.push((c, n as u16, share(off))) }
                }
            }
            for p in self.places.changed.get(&c).iter().flat_map(|k| &k.placed) {
                let to = p.at + Vec3::Y * p.what.facts().half[1];
                let off = (to.distance(at) - p.what.facts().half[0].max(p.what.facts().half[2])).max(0.0);
                if off < reach && hits(to, What::Placed(c, p.id)) { built.push((c, p.id, share(off))) }
            }
        } }
        let cars: Vec<(u32, f32)> = self.cars.iter().map(|c| (c.id, ((c.at + Vec3::Y * 0.6).distance(at) - c.half().z).max(0.0))).filter(|c| c.1 < reach).collect();
        for (c, n, harm) in gates { self.batter(c, n, harm, false) }
        for (c, id, harm) in built { self.damage(c, id, harm) }
        for (id, off) in cars { self.dent(id, BODY as u8, BLAST_DENTS * (1.0 - 0.6 * off / reach)) }
    }

    /// Where the world is kept: lamps left on drink the battery, and go out with it.
    pub(super) fn lamps_drink(&mut self) {
        if !self.keeps { return }
        let by = LAMPS_EVERY as f32 / 60.0 / LAMPS_LAST;
        let mut out = Vec::new();
        for c in self.cars.iter_mut().filter(|c| c.lamps && !(c.runs() && c.seats[0].is_some())) {
            c.parts[BATTERY] = (c.parts[BATTERY] - by).max(0.0);
            if c.parts[BATTERY] <= DEAD { c.lamps = false; out.push(c.id) }
        }
        for id in out { self.show_car(id) }
    }
}
