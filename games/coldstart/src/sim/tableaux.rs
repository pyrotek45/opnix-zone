//! Places that tell something without a word, or with very few: a queue before a shut door, a cake with
//! one candle lit, four deck chairs turned to where the sun was. Every land has its own.

use super::{build::Sort, chunk::{Chunk, Hold, Holds, Lamp, Layer, Station}, make::{KERB, KERB_TALL, Ways}, world::{CHUNK, Land, REGION, ROAD_HALF, World, middle_of}};
use crate::data::{bodies::{self, Stance}, foes::Kind, stuff::Rare};
use glam::{IVec2, Quat, Vec2, Vec3};
use oz_core::{model::{Anim, BlockModel, Paint as P, Part, Shape}, rng::Rng, strokes};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How near the small things of one have to be to be drawn: outside, and in a room.
const REACH_OUT: f32 = 74.0;
const REACH_IN: f32 = 22.0;
/// Of how many chunks one has one.
const OUTSIDE: f32 = 0.62;
/// And of how many houses.
const INSIDE: f32 = 0.55;

/// Metres somebody is high at least who is in the way, and half of how wide.
const UPRIGHT: f32 = 0.6;
const BODY: f32 = 0.2;

/// Words in blocks, read from +z: so high, as thick as that, the middle of them at nothing.
pub fn letters(words: &str, paint: P, high: f32, thick: f32) -> BlockModel {
    let unit = high / 6.0;
    let wide: f32 = words.chars().map(|c| if c == ' ' { 3.0 } else { strokes::width(c) + 1.6 }).sum::<f32>() - 1.6;
    let mut m = BlockModel::new();
    let mut x = -wide / 2.0;
    for ch in words.chars() {
        if ch == ' ' { x += 3.0; continue }
        for path in strokes::paths(ch).into_iter().flatten() {
            for w in path.windows(2) {
                let (a, b) = ((w[0] + Vec2::new(x, -3.0)) * unit, (w[1] + Vec2::new(x, -3.0)) * unit);
                let d = b - a;
                m.parts.push(Part { shape: Shape::Cube, paint, pos: ((a + b) / 2.0).extend(0.0), size: Vec3::new(d.length() + thick, thick, thick * 0.6), rot: Quat::from_rotation_z(d.y.atan2(d.x)), anim: Anim::None });
            }
        }
        x += strokes::width(ch) + 1.6;
    }
    m
}

fn b() -> BlockModel { BlockModel::new() }

/// How high what one stands on out of doors is: the ground, or the pavement on it.
fn footing(c: &Chunk, x: f32, z: f32) -> f32 {
    let w = c.corner();
    let kerb = ROAD_HALF + 0.2..KERB;
    let edge = x.min(z).min(CHUNK - x).min(CHUNK - z);
    c.height(w.x + x, w.z + z) + if c.land.urban() && kerb.contains(&edge) { KERB_TALL } else { 0.0 }
}

/// A place in a chunk to put one in: everything is given from its middle, -z being ahead.
pub(super) struct Set<'a> {
    pub(super) c: &'a mut Chunk,
    pub(super) rng: &'a mut Rng,
    pub(super) layer: usize,
    pub(super) at: Vec3,
    pub(super) yaw: f32,
}

impl Set<'_> {
    pub(super) fn to(&self, p: Vec3) -> Vec3 {
        self.at + Quat::from_rotation_y(self.yaw) * p
    }
    /// Where the ground is, below a place of the set.
    pub(super) fn lay(&self, p: Vec3) -> Vec3 {
        let q = self.to(p);
        if self.layer == usize::MAX { return q }
        if self.c.layers[self.layer].reach < 30.0 { q } else { Vec3::new(q.x, footing(self.c, q.x, q.z).max(q.y - p.y - 0.7) + p.y, q.z) }
    }
    pub(super) fn put(&mut self, m: &BlockModel, p: [f32; 3], yaw: f32) {
        let at = self.lay(Vec3::from(p));
        self.c.put(self.layer, m, at, self.yaw + yaw);
    }
    pub(super) fn body(&mut self, body: &bodies::Body, s: &Stance, p: [f32; 3], yaw: f32) {
        let m = body.still(s);
        self.put(&m, p, yaw);
        // Whoever does not lie there is walked round.
        if let Some((_, hi)) = m.bounds() && hi.y > UPRIGHT { self.hard(p, [BODY, BODY], hi.y) }
        let (foot, turn) = (self.lay(Vec3::from(p)) + self.c.corner(), self.yaw + yaw);
        self.c.offers(crate::data::touch::Touchy::Frozen, foot, turn).twin = true;
    }
    /// Somebody who had clothes and a name.
    pub(super) fn one(&mut self, s: &Stance, p: [f32; 3], yaw: f32) {
        let (paint, look) = (self.rng.below(8) as u8, self.rng.below(7) as u32);
        let mut n = bodies::person(paint, look);
        // The light has gone out of them.
        for l in &mut n.limbs { for p in &mut l.model.parts { if p.paint == P::Glow { p.paint = P::Dark } } }
        self.body(&n, s, p, yaw);
    }
    pub(super) fn child(&mut self, s: &Stance, p: [f32; 3], yaw: f32) {
        let mut n = bodies::person(self.rng.below(8) as u8, 2);
        n.size = 0.62;
        self.body(&n, s, p, yaw);
    }
    pub(super) fn husk(&mut self, s: &Stance, p: [f32; 3], yaw: f32) {
        let n = bodies::of(Kind::Husk, self.rng.below(4) as u32);
        self.body(&n, s, p, yaw);
    }
    pub(super) fn lamp(&mut self, p: [f32; 3], rgb: [f32; 3], power: f32, reach: f32, flickers: bool) {
        let at = self.lay(Vec3::from(p)) + self.c.corner();
        self.c.lamps.push(Lamp { at, rgb, power, reach, flickers });
    }
    pub(super) fn hard(&mut self, p: [f32; 3], half: [f32; 2], tall: f32) {
        let at = self.lay(Vec3::from(p)) + self.c.corner();
        self.c.turned(at - Vec3::Y * 0.1, Vec2::from(half), tall + 0.1, self.yaw);
    }
    pub(super) fn hold(&mut self, p: [f32; 3], kind: Holds, least: Rare) {
        let at = self.lay(Vec3::from(p)) + self.c.corner();
        self.c.holds.push(Hold { at, kind, locked: false, least });
    }
    pub(super) fn page(&mut self, p: [f32; 3]) {
        let at = self.lay(Vec3::from(p)) + self.c.corner();
        let n = page_anywhere(self.rng);
        self.c.pages.push((at, n));
    }
    pub(super) fn does(&mut self, s: Station, p: [f32; 3]) {
        let at = self.lay(Vec3::from(p)) + self.c.corner();
        self.c.stations.push((s, at));
    }
    pub(super) fn paint(&mut self) -> P {
        *self.rng.pick(&[P::Rose, P::Petrol, P::Mustard, P::Coral, P::Teal, P::Olive]).unwrap_or(&P::Rose)
    }
    pub(super) fn suitcase(&mut self, p: [f32; 3], yaw: f32) {
        let paint = self.paint();
        self.put(&b().cube(paint, [0.0, 0.27, 0.0], [0.62, 0.46, 0.22]).cube(P::Walnut, [0.0, 0.53, 0.0], [0.2, 0.05, 0.05]).cube(P::Walnut, [-0.18, 0.27, 0.0], [0.05, 0.47, 0.235]).cube(P::Walnut, [0.18, 0.27, 0.0], [0.05, 0.47, 0.235]), p, yaw);
    }
    pub(super) fn candle(&mut self, p: [f32; 3]) {
        self.put(&b().cylinder(P::Cream, [0.0, 0.07, 0.0], [0.05, 0.14, 0.05]).cone(P::Glow, [0.0, 0.18, 0.0], [0.03, 0.07, 0.03]), p, 0.0);
    }
    pub(super) fn sign(&mut self, words: &str, p: [f32; 3], yaw: f32, board: P, ink: P) {
        let wide = words.len() as f32 * 0.135 + 0.2;
        let m = b().cube(P::Wood, [0.0, 0.6, -0.03], [0.07, 1.2, 0.05]).cube(board, [0.0, 1.32, 0.0], [wide, 0.36, 0.04]).merged(&letters(words, ink, 0.17, 0.026), [0.0, 1.32, 0.026]);
        self.put(&m, p, yaw);
    }
}

pub(super) fn chair(paint: P) -> BlockModel {
    b().cube(paint, [0.0, 0.46, 0.0], [0.42, 0.05, 0.42]).cube(paint, [0.0, 0.78, 0.19], [0.42, 0.5, 0.05]).cube(P::Iron, [-0.17, 0.51, 0.19], [0.035, 0.1, 0.035]).cube(P::Iron, [0.17, 0.51, 0.19], [0.035, 0.1, 0.035]).cube(P::Iron, [-0.18, 0.22, -0.18], [0.04, 0.44, 0.04]).cube(P::Iron, [0.18, 0.22, -0.18], [0.04, 0.44, 0.04]).cube(P::Iron, [-0.18, 0.22, 0.18], [0.04, 0.44, 0.04]).cube(P::Iron, [0.18, 0.22, 0.18], [0.04, 0.44, 0.04])
}
pub(super) fn deck_chair(cloth: P) -> BlockModel {
    b().segment(P::Wood, [-0.3, 0.0, 0.5], [-0.3, 1.0, 0.5], 0.05).segment(P::Wood, [0.3, 0.0, 0.5], [0.3, 1.0, 0.5], 0.05).segment(cloth, [0.0, 0.35, -0.45], [0.0, 0.95, 0.48], 0.06).cube(cloth, [0.0, 0.62, 0.0], [0.56, 0.04, 1.1]).rotated([-33.0, 0.0, 0.0]).segment(P::Wood, [-0.3, 0.0, -0.5], [-0.3, 0.5, 0.3], 0.05).segment(P::Wood, [0.3, 0.0, -0.5], [0.3, 0.5, 0.3], 0.05)
}
pub(super) fn table(paint: P, w: f32, d: f32) -> BlockModel {
    let (x, z) = (w / 2.0 - 0.08, d / 2.0 - 0.08);
    b().cube(paint, [0.0, 0.74, 0.0], [w, 0.05, d]).cube(paint, [-x, 0.36, -z], [0.06, 0.72, 0.06]).cube(paint, [x, 0.36, -z], [0.06, 0.72, 0.06]).cube(paint, [-x, 0.36, z], [0.06, 0.72, 0.06]).cube(paint, [x, 0.36, z], [0.06, 0.72, 0.06])
}
pub(super) fn pram(paint: P) -> BlockModel {
    b().cube(paint, [0.0, 0.62, 0.0], [0.42, 0.3, 0.72]).cube(paint, [0.0, 0.88, 0.2], [0.44, 0.3, 0.34]).segment(P::Iron, [-0.18, 0.7, -0.36], [-0.18, 1.0, -0.62], 0.03).segment(P::Iron, [0.18, 0.7, -0.36], [0.18, 1.0, -0.62], 0.03).cube(P::Iron, [0.0, 1.0, -0.62], [0.4, 0.04, 0.04]).cylinder(P::Iron, [0.24, 0.2, 0.25], [0.4, 0.03, 0.4]).rotated([0.0, 0.0, 90.0]).cylinder(P::Iron, [-0.24, 0.2, 0.25], [0.4, 0.03, 0.4]).rotated([0.0, 0.0, 90.0]).cylinder(P::Iron, [0.24, 0.2, -0.25], [0.4, 0.03, 0.4]).rotated([0.0, 0.0, 90.0]).cylinder(P::Iron, [-0.24, 0.2, -0.25], [0.4, 0.03, 0.4]).rotated([0.0, 0.0, 90.0])
}
pub(super) fn bear() -> BlockModel {
    b().shard(P::Oak, [0.0, 0.12, 0.0], [0.2, 0.24, 0.18]).shard(P::Oak, [0.0, 0.29, 0.0], [0.17, 0.16, 0.16]).shard(P::Oak, [-0.07, 0.37, 0.0], [0.06, 0.06, 0.05]).shard(P::Oak, [0.07, 0.37, 0.0], [0.06, 0.06, 0.05]).shard(P::Oak, [-0.09, 0.05, -0.1], [0.09, 0.09, 0.16]).shard(P::Oak, [0.09, 0.05, -0.1], [0.09, 0.09, 0.16]).cube(P::Dark, [0.0, 0.29, -0.08], [0.09, 0.02, 0.02])
}

/// What can be come across outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum Out {
    Queue, BusStop, Sunset, Birthday, School, Wedding, Roadblock, Crash, OneApart, Shrine, ChalkSun, Protest, Booth, Piano, Phone, Dog, Laundry, Swing, ThisWay, Bulbs, Chess, Boat, Photo, Dancers,
}
impl Out {
    pub const ALL: [Out; 24] = {
        use Out::*;
        [Queue, BusStop, Sunset, Birthday, School, Wedding, Roadblock, Crash, OneApart, Shrine, ChalkSun, Protest, Booth, Piano, Phone, Dog, Laundry, Swing, ThisWay, Bulbs, Chess, Boat, Photo, Dancers]
    };
    /// It belongs in a street, out in the country, or anywhere.
    fn fits(self, l: Land) -> bool {
        use Out::*;
        match self { Queue | BusStop | Protest | Booth | Phone | Roadblock | Crash | ChalkSun => l.urban(), Wedding | Piano | Boat | Bulbs | OneApart | Sunset => !l.urban(), Swing | Laundry => l != Land::City, _ => true }
    }
    /// Where in a town it is: a car that ran into something is on the street, and those who wait for a bus beside it.
    fn spot(self) -> Spot {
        match self { Out::Roadblock | Out::Crash => Spot::Street, Out::BusStop => Spot::Pavement, _ => Spot::Yard }
    }
    /// The room it needs round its middle.
    fn room(self) -> f32 {
        use Out::*;
        match self { Queue | School | Wedding | ThisWay | Roadblock => 3.6, Phone | Dog | Chess | Piano | Boat | Dancers => 2.0, _ => 2.8 }
    }
}

/// Which part of a chunk a scene is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spot { Street, Pavement, Yard }

fn outside(s: &mut Set, what: Out) {
    use bodies::{dances, holds, kneels, lies, looks_up, reaches, sits, slumps, stands};
    match what {
        Out::Queue => {
            s.put(&b().cube(P::Concrete, [0.0, 1.3, 0.0], [2.6, 2.6, 0.4]).cube(P::Iron, [0.5, 1.05, 0.21], [0.95, 2.1, 0.05]).cube(P::Dark, [-0.7, 1.4, 0.21], [0.8, 0.6, 0.05]).cube(P::Iron, [-0.7, 1.4, 0.24], [0.8, 0.04, 0.03]).cube(P::Red, [0.5, 2.25, 0.22], [0.3, 0.08, 0.04]).merged(&letters("NEXT PLEASE", P::Cream, 0.2, 0.03), [0.0, 2.45, 0.22]), [0.0, 0.0, -3.0], 0.0);
            s.hard([0.0, 0.0, -3.0], [1.3, 0.2], 2.6);
            for i in 0..5 { let x = 0.5 + s.rng.range(-0.12, 0.12); if i == 3 { s.child(&stands(), [x, 0.0, -2.2 + i as f32 * 0.95], 0.1) } else { s.husk(&if i == 4 { looks_up() } else { stands() }, [x, 0.0, -2.2 + i as f32 * 0.95], s.yaw * 0.0 + 0.06) } }
            s.suitcase([1.05, 0.0, 1.5], 0.3);
            s.hold([1.05, 0.5, 1.5], Holds::Bag, Rare::Plain);
            s.lamp([0.5, 2.2, -2.5], [1.0, 0.2, 0.14], 0.45, 8.0, true);
        }
        Out::BusStop => {
            s.put(&b().cube(P::Iron, [-1.4, 1.2, 0.5], [0.08, 2.4, 0.08]).cube(P::Iron, [1.4, 1.2, 0.5], [0.08, 2.4, 0.08]).cube(P::Slate, [0.0, 2.42, 0.1], [3.1, 0.08, 1.3]).cube(P::Tile, [0.0, 1.35, 0.52], [2.7, 1.6, 0.03]).cube(P::Oak, [0.0, 0.46, 0.2], [2.4, 0.06, 0.4]).cube(P::Iron, [-1.0, 0.22, 0.2], [0.06, 0.44, 0.3]).cube(P::Iron, [1.0, 0.22, 0.2], [0.06, 0.44, 0.3]).cube(P::Aether, [0.0, 2.36, 0.1], [1.6, 0.03, 0.12]), [0.0, 0.0, 0.0], 0.0);
            s.hard([0.0, 0.0, 0.5], [1.5, 0.08], 2.4);
            // Holding hands since the last one left.
            s.one(&sits().set(3, 0.5, 0.0, 0.25), [-0.28, 0.0, 0.18], 0.06);
            s.one(&sits().set(5, 0.5, 0.0, -0.25), [0.3, 0.0, 0.18], -0.08);
            s.put(&b().cube(P::Iron, [0.0, 1.3, 0.0], [0.07, 2.6, 0.07]).cube(P::Cream, [0.0, 2.4, 0.03], [0.7, 0.42, 0.04]).merged(&letters("LAST BUS", P::Coral, 0.11, 0.02), [0.0, 2.48, 0.056]).merged(&letters("9 YRS LATE", P::Dark, 0.075, 0.014), [0.0, 2.3, 0.056]), [2.1, 0.0, -0.5], PI);
            s.lamp([0.0, 2.2, 0.0], [0.7, 0.88, 1.0], 0.75, 10.0, true);
        }
        Out::Sunset => {
            // They face where it was: so does the whole set.
            for (i, x) in [-1.9_f32, -0.85, 0.2, 1.15].into_iter().enumerate() {
                let p = s.paint();
                let small = if i == 3 { 0.62 } else { 1.0 };
                s.put(&deck_chair(p).scaled(small), [x, 0.0, 0.0], 0.05 * i as f32 - 0.08);
            }
            s.one(&sits().set(bodies::man::HIPS, 0.35, 0.0, 0.0), [-0.85, -0.05, 0.1], -0.03);
            s.put(&b().cube(P::Teal, [0.0, 0.2, 0.0], [0.6, 0.4, 0.4]).cube(P::Cream, [0.0, 0.43, 0.0], [0.62, 0.08, 0.42]), [-2.6, 0.0, 0.2], 0.4);
            s.hold([-2.6, 0.5, 0.2], Holds::Fridge, Rare::Plain);
            s.put(&b().segment(P::Wood, [0.0, 1.2, 0.0], [0.4, 0.0, 0.3], 0.04).segment(P::Wood, [0.0, 1.2, 0.0], [-0.4, 0.0, 0.3], 0.04).segment(P::Wood, [0.0, 1.2, 0.0], [0.0, 0.0, -0.45], 0.04).segment(P::Gold, [0.0, 1.15, 0.35], [0.0, 1.45, -0.5], 0.11), [2.0, 0.0, -0.6], 0.0);
        }
        Out::Birthday => {
            s.put(&table(P::Cream, 2.0, 0.9), [0.0, 0.0, 0.0], 0.0);
            s.hard([0.0, 0.0, 0.0], [1.0, 0.45], 0.8);
            for (x, z, y) in [(-0.6, 0.75, 0.0), (0.0, 0.75, 0.0), (0.6, 0.75, 0.0), (-0.6, -0.75, PI), (0.6, -0.75, PI)] { let p = s.paint(); let t = s.rng.range(-0.2, 0.2); s.put(&chair(p), [x, 0.0, z], y + t) }
            s.one(&sits().set(bodies::man::HEAD, -0.2, 0.0, 0.0), [0.0, 0.0, 0.72], 0.0);
            s.put(&b().cylinder(P::Rose, [0.0, 0.07, 0.0], [0.42, 0.14, 0.42]).cylinder(P::Cream, [0.0, 0.17, 0.0], [0.3, 0.07, 0.3]), [0.0, 0.77, 0.0], 0.0);
            s.candle([0.0, 0.97, 0.0]);
            for i in 0..6 { let a = i as f32; s.put(&b().cone([P::Coral, P::Teal, P::Mustard][i % 3], [0.0, 0.0, 0.0], [0.12, 0.2, 0.12]), [(a * 0.35) - 0.88, 0.86, if i % 2 == 0 { 0.3 } else { -0.3 }], 0.0) }
            // Flags on a string that hangs through.
            let hangs = |x: f32| 2.36 - 0.25 * (1.0 - (x / 1.75_f32).powi(2));
            for i in 0..9 { let x = i as f32 * 0.4 - 1.6; s.put(&b().cone([P::Coral, P::Mustard, P::Teal, P::Cream][i % 4], [0.0, 0.0, 0.0], [0.2, 0.24, 0.02]).rotated([180.0, 0.0, 0.0]), [x, hangs(x) - 0.11, -1.3], 0.0) }
            s.put(&b().cube(P::Wood, [-1.75, 1.2, 0.0], [0.06, 2.4, 0.06]).cube(P::Wood, [1.75, 1.2, 0.0], [0.06, 2.4, 0.06]), [0.0, 0.0, -1.3], 0.0);
            for i in 0..7 { let (x, to) = (i as f32 * 0.5 - 1.75, i as f32 * 0.5 - 1.25); s.put(&b().segment(P::Linen, [x, hangs(x), 0.0], [to, hangs(to), 0.0], 0.02), [0.0, 0.0, -1.3], 0.0) }
            s.lamp([0.0, 1.3, 0.0], [1.0, 0.62, 0.26], 0.6, 8.0, true);
            s.page([0.7, 0.8, 0.1]);
        }
        Out::School => {
            s.put(&b().cube(P::Wood, [-0.9, 0.9, 0.0], [0.07, 1.8, 0.07]).cube(P::Wood, [0.9, 0.9, 0.0], [0.07, 1.8, 0.07]).cube(P::Slate, [0.0, 1.4, 0.0], [2.2, 1.1, 0.06]).merged(&letters("TODAY: WARM", P::Cream, 0.16, 0.022), [0.0, 1.68, 0.04]).merged(&letters("WHAT WAS IT LIKE", P::Cream, 0.13, 0.018), [0.0, 1.32, 0.04]), [0.0, 0.0, -2.6], 0.0);
            s.hard([0.0, 0.0, -2.6], [1.1, 0.08], 1.9);
            s.one(&reaches(), [-1.5, 0.0, -2.0], PI + 0.7);
            for i in 0..6 {
                let (x, z) = ((i % 3) as f32 * 1.2 - 1.2, (i / 3) as f32 * 1.4 - 0.5);
                s.put(&table(P::Oak, 0.7, 0.45).scaled(0.8), [x, 0.0, z], 0.0);
                if i != 4 { s.child(&Stance { up: Vec3::new(0.0, -0.3, 0.0), ..sits() }, [x, 0.0, z + 0.5], 0.0) } else { s.put(&bear(), [x, 0.6, z], 0.0) }
            }
            s.page([0.0, 0.65, -0.5]);
        }
        Out::Wedding => {
            s.put(&b().segment(P::Cream, [-0.9, 0.0, 0.0], [-0.9, 2.1, 0.0], 0.09).segment(P::Cream, [0.9, 0.0, 0.0], [0.9, 2.1, 0.0], 0.09).segment(P::Cream, [-0.9, 2.1, 0.0], [0.0, 2.7, 0.0], 0.09).segment(P::Cream, [0.9, 2.1, 0.0], [0.0, 2.7, 0.0], 0.09).shard(P::Rose, [-0.8, 2.15, 0.0], [0.4, 0.35, 0.3]).shard(P::Rose, [0.75, 2.2, 0.05], [0.42, 0.3, 0.3]).shard(P::Blush, [0.0, 2.7, 0.0], [0.5, 0.3, 0.3]).shard(P::Leaf, [-0.9, 1.3, 0.0], [0.25, 0.5, 0.25]).shard(P::Leaf, [0.9, 1.1, 0.0], [0.25, 0.6, 0.25]), [0.0, 0.0, -2.4], 0.0);
            s.one(&reaches().set(bodies::man::ARM_R, 1.0, 0.2, 0.0), [-0.36, 0.0, -2.3], -FRAC_PI_2);
            let mut bride = bodies::person(5, 6);
            bride.limbs[0].model = std::mem::take(&mut bride.limbs[0].model).cone(P::Linen, [0.0, -0.4, 0.0], [0.95, 0.95, 0.95]);
            s.body(&bride, &stands().set(bodies::man::ARM_L, 1.0, -0.2, 0.0), [0.36, 0.0, -2.3], FRAC_PI_2);
            for i in 0..8 { let (x, z) = (if i % 2 == 0 { -1.0 } else { 1.0 } * if i % 4 < 2 { 0.9 } else { 1.5 }, (i / 4) as f32 * 1.1 - 0.4); s.put(&chair(P::Cream), [x, 0.0, z], 0.0); if i == 5 { s.one(&sits(), [x, 0.0, z], 0.0) } }
            for _ in 0..16 { let (x, z) = (s.rng.range(-0.5, 0.5), s.rng.range(-2.0, 1.6)); s.put(&b().cube(P::Rose, [0.0, 0.0, 0.0], [0.07, 0.01, 0.05]), [x, 0.02, z], x * 9.0) }
            for x in [-1.2, 1.2] { s.candle([x, 0.0, -2.2]); s.lamp([x, 0.6, -2.1], [1.0, 0.66, 0.34], 0.35, 7.0, true) }
        }
        Out::Roadblock => {
            for i in 0..7 { let x = i as f32 * 0.62 - 1.9; s.put(&b().shard(P::Canvas, [0.0, 0.14, 0.0], [0.75, 0.32, 0.42]).shard(P::Canvas, [0.3, 0.4, 0.0], [0.72, 0.3, 0.4]), [x, 0.0, -1.0], 0.0) }
            s.hard([0.0, 0.0, -1.0], [2.2, 0.25], 0.65);
            s.put(&b().cube(P::Mustard, [0.0, 0.95, 0.0], [3.4, 0.16, 0.08]).cube(P::Dark, [-0.9, 0.95, 0.0], [0.35, 0.165, 0.09]).cube(P::Dark, [0.3, 0.95, 0.0], [0.35, 0.165, 0.09]).cube(P::Dark, [1.4, 0.95, 0.0], [0.35, 0.165, 0.09]).cube(P::Concrete, [-1.7, 0.5, 0.0], [0.3, 1.0, 0.3]), [2.4, 0.0, 0.8], 0.5);
            s.put(&b().cube(P::Cream, [0.0, 1.5, 0.0], [2.1, 0.9, 0.05]).cube(P::Iron, [-0.8, 0.6, -0.04], [0.06, 1.2, 0.06]).cube(P::Iron, [0.8, 0.6, -0.04], [0.06, 1.2, 0.06]).cube(P::Red, [0.0, 2.02, 0.0], [0.2, 0.14, 0.12]).merged(&letters("CURFEW", P::Coral, 0.26, 0.045), [0.0, 1.7, 0.03]).merged(&letters("GO HOME. IF ANY.", P::Dark, 0.12, 0.02), [0.0, 1.32, 0.03]), [-1.2, 0.0, 0.4], 0.0);
            let w = bodies::of(Kind::Warden, 0);
            let mut dark = w;
            for l in &mut dark.limbs { for p in &mut l.model.parts { if p.paint.unlit() { p.paint = P::Dark } } }
            s.body(&dark, &slumps(), [0.6, 0.0, -0.45], PI);
            s.hold([-2.2, 0.6, -0.3], Holds::Locker, Rare::Plain);
            s.put(&b().cube(P::Olive, [0.0, 0.3, 0.0], [0.9, 0.6, 0.5]).cube(P::Iron, [0.0, 0.62, 0.0], [0.94, 0.06, 0.54]), [-2.2, 0.0, -0.3], 0.2);
            s.lamp([-1.2, 2.1, 0.6], [1.0, 0.24, 0.14], 0.6, 11.0, true);
        }
        Out::Crash => {
            s.put(&b().cube(P::Teal, [0.0, 0.62, 0.0], [1.8, 0.55, 4.0]).cube(P::Teal, [0.0, 1.12, 0.3], [1.6, 0.55, 2.0]).cube(P::Dark, [0.0, 1.14, 0.3], [1.63, 0.36, 1.8]).cube(P::Rust, [0.0, 0.72, -1.9], [1.5, 0.5, 0.5]).rotated([24.0, 0.0, 0.0]).cube(P::Teal, [1.4, 0.7, 0.5], [1.0, 0.7, 0.06]).rotated([0.0, 40.0, 0.0]).cube(P::Rubber, [0.85, 0.3, 1.3], [0.22, 0.6, 0.6]).cube(P::Rubber, [-0.85, 0.3, 1.3], [0.22, 0.6, 0.6]).cube(P::Spark, [-0.6, 0.7, -2.0], [0.25, 0.14, 0.05]), [0.0, -0.05, -0.6], 0.0);
            s.hard([0.0, 0.0, -0.6], [0.95, 2.0], 1.4);
            // Somebody small got out, and walked.
            let mut p = Vec2::new(1.9, 0.2);
            for i in 0..14 { let a = 0.9 + (i as f32 * 0.5).sin() * 0.4; p += Vec2::new(a.sin(), a.cos()) * 0.26; s.put(&b().cube(P::Dark, [if i % 2 == 0 { 0.06 } else { -0.06 }, 0.0, 0.0], [0.07, 0.012, 0.13]), [p.x, 0.015, p.y], a) }
            s.put(&bear(), [p.x + 0.4, 0.0, p.y + 0.3], 2.0);
            s.suitcase([1.8, -0.12, 1.4], 1.0);
            s.suitcase([2.4, -0.1, -0.4], 2.4);
            s.hold([1.8, 0.4, 1.4], Holds::Bag, Rare::Plain);
            s.lamp([-0.6, 0.8, -3.0], [1.0, 0.75, 0.4], 0.5, 9.0, true);
        }
        Out::OneApart => {
            for i in 0..9 { let a = i as f32 / 9.0 * TAU; s.put(&b().shard(P::Rock, [0.0, 0.1, 0.0], [0.32, 0.26, 0.3]), [a.cos() * 0.65, 0.0, a.sin() * 0.65], a) }
            s.put(&b().segment(P::Burnt, [-0.4, 0.06, 0.1], [0.4, 0.12, -0.1], 0.12).segment(P::Burnt, [0.1, 0.1, 0.4], [-0.1, 0.12, -0.4], 0.1).shard(P::Spark, [0.0, 0.08, 0.0], [0.12, 0.05, 0.12]), [0.0, 0.0, 0.0], 0.0);
            for a in [0.2_f32, 1.4, 2.6] { let p = s.paint(); s.put(&chair(p), [a.cos() * 1.7, 0.0, a.sin() * 1.7], FRAC_PI_2 - a) }
            s.one(&slumps(), [1.4_f32.cos() * 1.9 - 0.8, 0.0, 1.4_f32.sin() * 2.1], 0.4);
            // And one that is turned the other way, a little further off.
            s.put(&chair(P::Oak), [-0.3, 0.0, -3.1], 0.1);
            s.one(&sits().set(bodies::man::HEAD, -0.5, 0.0, 0.0), [-0.3, 0.0, -3.1], 0.1);
            s.does(Station::Guitar, [1.4, 0.6, 0.3]);
            s.put(&b().cube(P::Iron, [0.0, 0.08, 0.0], [0.24, 0.16, 0.26]).cube(P::Oak, [0.0, 0.34, 0.0], [0.36, 0.4, 0.1]).cube(P::Oak, [0.0, 0.6, 0.0], [0.27, 0.24, 0.1]).cube(P::Walnut, [0.0, 0.94, 0.0], [0.06, 0.6, 0.04]), [1.4, 0.0, 0.3], 1.0);
            s.page([-0.8, 0.05, -2.9]);
            s.lamp([0.0, 0.4, 0.0], [1.0, 0.36, 0.12], 0.25, 6.0, true);
        }
        Out::Shrine => {
            s.put(&b().cube(P::Brick, [0.0, 0.9, 0.0], [3.4, 1.8, 0.25]).merged(&letters("WE KEPT YOUR PLACE", P::Cream, 0.17, 0.028), [0.0, 1.55, 0.14]), [0.0, 0.0, -1.2], 0.0);
            s.hard([0.0, 0.0, -1.2], [1.7, 0.15], 1.8);
            for i in 0..14 { let (x, y) = ((i % 7) as f32 * 0.44 - 1.32, 0.55 + (i / 7) as f32 * 0.42); let tilt = s.rng.range(-0.05, 0.05); s.put(&b().cube(P::Bone, [0.0, y, 0.0], [0.26, 0.32, 0.015]).cube([P::Sage, P::Blush, P::Haze, P::Slate][i % 4], [tilt * 0.3, y + 0.03, 0.01], [0.2, 0.22, 0.01]).cube(P::Dark, [0.0, y + 0.03, 0.017], [0.08, 0.11, 0.006]), [x, 0.0, -1.06], 0.0) }
            for i in 0..11 { let x = i as f32 * 0.3 - 1.5; let z = -0.8 + s.rng.range(-0.08, 0.25); s.candle([x, 0.0, z]) }
            s.one(&kneels(), [0.2, 0.0, 0.3], 0.0);
            s.put(&b().shard(P::Rose, [0.0, 0.1, 0.0], [0.2, 0.18, 0.2]).shard(P::Coral, [0.15, 0.08, 0.05], [0.14, 0.14, 0.14]).cone(P::Leaf, [0.05, 0.05, 0.05], [0.3, 0.1, 0.3]), [0.9, 0.0, -0.45], 0.0);
            s.lamp([-0.7, 0.7, -0.5], [1.0, 0.6, 0.26], 0.55, 8.0, true);
            s.lamp([0.8, 0.7, -0.5], [1.0, 0.6, 0.26], 0.55, 8.0, true);
            s.page([-1.0, 0.05, 0.0]);
        }
        Out::ChalkSun => {
            for i in 0..20 { let (a, k) = (i as f32 / 20.0 * TAU, (i + 1) as f32 / 20.0 * TAU); s.put(&b().segment(P::Mustard, [a.cos() * 1.1, 0.0, a.sin() * 1.1], [k.cos() * 1.1, 0.0, k.sin() * 1.1], 0.05), [0.0, 0.02, 0.0], 0.0); if i % 2 == 0 { s.put(&b().segment(P::Mustard, [a.cos() * 1.35, 0.0, a.sin() * 1.35], [a.cos() * 1.9, 0.0, a.sin() * 1.9], 0.05), [0.0, 0.02, 0.0], 0.0) } }
            s.put(&b().cube(P::Mustard, [-0.35, 0.0, -0.3], [0.1, 0.03, 0.18]).cube(P::Mustard, [0.35, 0.0, -0.3], [0.1, 0.03, 0.18]).segment(P::Mustard, [-0.45, 0.0, 0.3], [0.0, 0.0, 0.55], 0.05).segment(P::Mustard, [0.45, 0.0, 0.3], [0.0, 0.0, 0.55], 0.05), [0.0, 0.02, 0.0], 0.0);
            let mut words = letters("COME BACK", P::Cream, 0.42, 0.055);
            for p in &mut words.parts { p.pos = Vec3::new(p.pos.x, 0.0, -p.pos.y); p.rot = Quat::from_rotation_x(-FRAC_PI_2) * p.rot }
            s.put(&words, [0.0, 0.02, 2.5], 0.0);
            s.child(&kneels(), [1.7, 0.0, 1.9], 0.9);
            s.put(&b().cube(P::Mustard, [0.0, 0.03, 0.0], [0.05, 0.04, 0.12]).cube(P::Cream, [0.15, 0.03, 0.05], [0.05, 0.04, 0.12]).cube(P::Coral, [0.05, 0.03, 0.2], [0.05, 0.04, 0.12]), [1.3, 0.0, 2.3], 0.4);
        }
        Out::Protest => {
            for (i, w) in ["LEAVE IT ON", "WARM IS A RIGHT", "NOT MY SUNSET", "ASK THE BOTS"].into_iter().enumerate() {
                let (x, z) = (i as f32 * 1.4 - 2.1, s.rng.range(-1.0, 1.0));
                if i == 1 { s.sign(w, [x, 0.0, z], 0.2, P::Cream, P::Coral); s.one(&holds(), [x, 0.0, z - 0.35], PI) } else { let m = b().cube(P::Wood, [0.0, 0.0, 0.0], [0.06, 0.05, 1.3]).cube(P::Cream, [0.0, 0.03, -0.75], [w.len() as f32 * 0.12 + 0.15, 0.03, 0.42]); let t = s.rng.range(-0.9, 0.9); s.put(&m, [x, 0.03, z], t) }
            }
            for i in 0..10 { let (x, z) = (s.rng.range(-3.0, 3.0), s.rng.range(-2.0, 2.0)); s.put(&b().cube(P::Bone, [0.0, 0.0, 0.0], [0.2, 0.01, 0.28]), [x, 0.02, z], i as f32) }
            s.put(&b().cube(P::Coral, [0.0, 0.5, 0.0], [0.5, 0.35, 0.35]).cone(P::Cream, [0.0, 0.5, -0.3], [0.4, 0.3, 0.4]).rotated([90.0, 0.0, 0.0]), [1.5, -0.3, -1.5], 1.2);
            s.page([0.5, 0.04, 0.8]);
        }
        Out::Booth => {
            s.put(&b().cube(P::Haze, [0.0, 1.15, 0.7], [2.2, 2.3, 0.08]).cube(P::Haze, [-1.1, 1.15, 0.0], [0.08, 2.3, 1.4]).cube(P::Haze, [0.0, 2.34, 0.0], [2.4, 0.1, 1.6]).cube(P::Dark, [0.0, 2.7, -0.7], [2.4, 0.6, 0.1]).merged(&letters("KEEP A PART OF YOURSELF", P::Aether, 0.13, 0.022), [0.0, 0.0, 0.0]), [0.0, 0.0, 0.0], 0.0);
            let words = letters("KEEP A PART OF YOU", P::Aether, 0.17, 0.028);
            s.put(&words, [0.0, 2.7, -0.77], PI);
            s.hard([0.0, 0.0, 0.7], [1.1, 0.1], 2.3);
            s.put(&chair(P::Carpet), [-0.35, 0.0, 0.1], 0.0);
            s.put(&b().cylinder(P::Steel, [0.0, 1.55, 0.0], [0.42, 0.26, 0.42]).segment(P::Iron, [0.0, 1.68, 0.0], [0.0, 2.3, 0.2], 0.05).segment(P::Copper, [0.1, 1.6, 0.1], [0.9, 1.2, 0.4], 0.03).cube(P::Metal, [0.9, 0.7, 0.4], [0.5, 1.4, 0.5]).cube(P::Screen, [0.9, 1.1, 0.14], [0.36, 0.26, 0.02]).cube(P::Aether, [0.9, 0.8, 0.14], [0.3, 0.03, 0.02]), [-0.35, 0.0, 0.1], 0.0);
            // What the others were waiting for: bodies, still in their wrapping.
            for i in 0..3 { let n = bodies::of(Kind::Mannequin, 1); s.body(&n, &stands(), [1.6, 0.0, i as f32 * 0.7 - 0.6], -FRAC_PI_2); s.put(&b().cylinder(P::Tile, [0.0, 0.7, 0.0], [0.6, 0.5, 0.6]), [1.6, 0.0, i as f32 * 0.7 - 0.6], 0.0) }
            s.lamp([0.0, 2.1, -0.2], [0.5, 0.85, 1.0], 0.7, 9.0, true);
            s.page([-0.3, 0.55, -0.1]);
        }
        Out::Piano => {
            s.put(&b().cube(P::Walnut, [0.0, 0.62, 0.0], [1.5, 1.24, 0.5]).cube(P::Walnut, [0.0, 0.72, -0.4], [1.5, 0.08, 0.36]).cube(P::Cream, [0.0, 0.77, -0.42], [1.36, 0.025, 0.22]).cube(P::Dark, [0.0, 0.785, -0.37], [1.3, 0.025, 0.1]).cube(P::Bone, [0.0, 1.05, -0.27], [0.5, 0.36, 0.02]).shard(P::Leaf, [0.6, 1.3, 0.1], [0.5, 0.2, 0.4]).shard(P::Leaf, [-0.7, 0.3, 0.2], [0.3, 0.7, 0.4]), [0.0, 0.0, 0.0], 0.0);
            s.hard([0.0, 0.0, 0.0], [0.75, 0.3], 1.25);
            s.put(&b().cube(P::Walnut, [0.0, 0.44, 0.0], [0.7, 0.08, 0.34]).cube(P::Walnut, [-0.28, 0.2, 0.0], [0.06, 0.4, 0.3]).cube(P::Walnut, [0.28, 0.2, 0.0], [0.06, 0.4, 0.3]), [0.0, 0.0, -1.0], 0.0);
            s.one(&sits().set(bodies::man::ARM_L, 0.9, 0.0, -0.05).set(bodies::man::ARM_R, 0.9, 0.0, 0.05), [0.0, 0.0, -1.0], PI);
            s.candle([0.5, 1.25, -0.1]);
            s.candle([-0.45, 1.25, -0.1]);
            s.does(Station::Piano, [0.6, 1.0, -0.5]);
            s.lamp([0.0, 1.7, -0.3], [1.0, 0.64, 0.3], 0.45, 8.0, true);
        }
        Out::Phone => {
            s.put(&b().cube(P::Coral, [-0.45, 1.2, 0.45], [0.08, 2.4, 0.08]).cube(P::Coral, [0.45, 1.2, 0.45], [0.08, 2.4, 0.08]).cube(P::Coral, [-0.45, 1.2, -0.45], [0.08, 2.4, 0.08]).cube(P::Coral, [0.45, 1.2, -0.45], [0.08, 2.4, 0.08]).cube(P::Coral, [0.0, 2.45, 0.0], [1.06, 0.16, 1.06]).cube(P::Glow, [0.0, 2.35, 0.0], [0.7, 0.03, 0.7]).cube(P::Tile, [0.0, 1.2, 0.45], [0.84, 2.1, 0.03]).cube(P::Tile, [-0.45, 1.2, 0.0], [0.03, 2.1, 0.84]).cube(P::Iron, [0.0, 1.4, 0.36], [0.4, 0.6, 0.16]).cube(P::Dark, [0.12, 0.7, 0.2], [0.07, 0.24, 0.07]).segment(P::Dark, [0.1, 1.3, 0.3], [0.12, 0.8, 0.2], 0.025).cube(P::Red, [-0.1, 1.55, 0.27], [0.05, 0.05, 0.02]), [0.0, 0.0, 0.0], 0.0);
            s.hard([0.0, 0.0, 0.45], [0.5, 0.05], 2.4);
            s.one(&slumps(), [0.75, 0.0, 0.1], 0.5);
            s.lamp([0.0, 2.1, -0.2], [1.0, 0.72, 0.45], 0.7, 9.0, true);
            s.page([0.0, 0.03, 0.05]);
        }
        Out::Dog => {
            s.put(&b().shard(P::Mud, [0.0, 0.05, 0.0], [1.0, 0.4, 0.8]).segment(P::Wood, [0.0, 0.0, -0.6], [0.0, 0.8, -0.6], 0.06).segment(P::Wood, [-0.25, 0.55, -0.6], [0.25, 0.55, -0.6], 0.06).merged(&letters("GOOD BOY", P::Cream, 0.09, 0.016), [0.0, 0.72, -0.55]).shard(P::Coral, [0.3, 0.26, 0.1], [0.12, 0.12, 0.12]), [0.0, 0.0, 0.0], 0.0);
            let mut dog = bodies::of(Kind::Hound, 2);
            for l in &mut dog.limbs { for p in &mut l.model.parts { if p.paint == P::Red { p.paint = P::Dark } } }
            let mut lie = Stance { up: Vec3::new(0.0, -0.42, 0.0), ..Stance::default() };
            for l in [4, 6, 8, 10] { lie = lie.set(l, 1.3, 0.0, 0.0).set(l + 1, -2.4, 0.0, 0.0) }
            s.body(&dog, &lie.set(1, -0.5, 0.0, 0.0), [1.0, 0.0, 0.2], 1.3);
        }
        Out::Laundry => {
            s.put(&b().cube(P::Wood, [-2.4, 1.05, 0.0], [0.09, 2.1, 0.09]).cube(P::Wood, [2.4, 1.05, 0.0], [0.09, 2.1, 0.09]).segment(P::Linen, [-2.4, 2.0, 0.0], [0.0, 1.85, 0.0], 0.02).segment(P::Linen, [0.0, 1.85, 0.0], [2.4, 2.0, 0.0], 0.02), [0.0, 0.0, 0.0], 0.0);
            for i in 0..7 { let x = i as f32 * 0.62 - 1.9; let p = s.paint(); let small = if i % 3 == 0 { 0.6 } else { 1.0 }; let t = s.rng.range(-0.12, 0.12); s.put(&b().cube(p, [0.0, -0.28 * small, 0.0], [0.42 * small, 0.5 * small, 0.03]).cube(p, [0.0, -0.1 * small, 0.0], [0.68 * small, 0.16 * small, 0.03]), [x, 1.87, 0.0], t) }
            s.put(&b().cylinder(P::Oak, [0.0, 0.16, 0.0], [0.6, 0.32, 0.6]).shard(P::Linen, [0.0, 0.34, 0.0], [0.5, 0.2, 0.5]), [1.4, 0.0, 0.7], 0.0);
            s.one(&reaches().set(bodies::man::ARM_L, 2.6, 0.0, 0.1).set(bodies::man::ARM_R, 2.6, 0.0, -0.1), [0.65, 0.0, 0.42], 0.0);
        }
        Out::Swing => {
            s.put(&b().segment(P::Mustard, [-1.7, 2.3, 0.0], [-1.9, 0.0, 0.8], 0.09).segment(P::Mustard, [-1.7, 2.3, 0.0], [-1.9, 0.0, -0.8], 0.09).segment(P::Mustard, [1.7, 2.3, 0.0], [1.9, 0.0, 0.8], 0.09).segment(P::Mustard, [1.7, 2.3, 0.0], [1.9, 0.0, -0.8], 0.09).segment(P::Mustard, [-1.75, 2.3, 0.0], [1.75, 2.3, 0.0], 0.1), [0.0, 0.0, 0.0], 0.0);
            for (x, z) in [(-0.7_f32, 0.0_f32), (0.7, -0.75)] { let y = if z == 0.0 { 0.45 } else { 0.68 }; s.put(&b().segment(P::Iron, [-0.22, 2.3, 0.0], [-0.22, y, z], 0.018).segment(P::Iron, [0.22, 2.3, 0.0], [0.22, y, z], 0.018).cube(P::Coral, [0.0, y, z], [0.5, 0.05, 0.22]), [x, 0.0, 0.0], 0.0) }
            // It has been pushing for a long time. There is nobody on it.
            s.one(&reaches().set(bodies::man::ARM_L, 1.2, 0.0, 0.0).set(bodies::man::ARM_R, 1.2, 0.0, 0.0), [0.7, 0.0, 0.1], 0.0);
            s.put(&b().cube(P::Dark, [0.0, 0.0, 0.0], [0.5, 0.02, 1.6]), [0.7, 0.01, -0.5], 0.0);
            s.put(&bear(), [-0.7, 0.48, 0.0], 0.1);
        }
        Out::ThisWay => {
            s.sign("THIS WAY", [-1.4, 0.0, -2.6], 0.0, P::Olive, P::Cream);
            s.one(&reaches().set(bodies::man::ARM_R, 1.5, -1.2, 0.0), [-0.4, 0.0, -2.4], PI);
            for i in 0..4 { let p = s.paint(); let (x, z) = (s.rng.range(-0.8, 0.8), i as f32 * 1.35 - 1.2); let t = s.rng.range(-0.4, 0.4); s.put(&pram(p), [x, 0.0, z], PI + t); if i % 2 == 0 { s.husk(&stands().set(bodies::man::ARM_L, 0.8, 0.0, 0.0).set(bodies::man::ARM_R, 0.8, 0.0, 0.0), [x, 0.0, z + 0.85], 0.0) } }
            s.suitcase([1.5, 0.0, 0.2], 0.6);
            s.suitcase([1.8, 0.0, 1.6], 1.9);
            s.hold([1.8, 0.5, 1.6], Holds::Bag, Rare::Plain);
        }
        Out::Bulbs => {
            s.put(&b().segment(P::Wood, [0.0, 0.0, 0.0], [0.1, 1.9, 0.0], 0.34).segment(P::Wood, [0.1, 1.8, 0.0], [1.1, 3.2, 0.3], 0.16).segment(P::Wood, [0.1, 1.7, 0.0], [-0.9, 3.0, -0.3], 0.18).segment(P::Wood, [0.1, 1.9, 0.0], [0.2, 3.6, -0.7], 0.14).segment(P::Wood, [0.1, 1.9, 0.0], [-0.1, 3.4, 0.9], 0.14).segment(P::Wood, [0.1, 1.8, 0.0], [0.1, 3.5, 0.0], 0.12), [0.0, 0.0, 0.0], 0.0);
            s.hard([0.0, 0.0, 0.0], [0.2, 0.2], 3.0);
            for i in 0..18 { let a = i as f32 * 2.4; let r = 0.4 + 0.9 * (i as f32 / 18.0); let y = 2.9 - (i % 5) as f32 * 0.28; s.put(&b().segment(P::Dark, [0.0, 0.0, 0.0], [0.1 - a.cos() * r, 3.4 - y, -a.sin() * r], 0.012).shard([P::Glow, P::Glow, P::Rose, P::Aether][i % 4], [0.0, -0.04, 0.0], [0.09, 0.13, 0.09]), [a.cos() * r, y, a.sin() * r], 0.0) }
            s.sign("STILL HERE", [1.5, 0.0, 0.6], 0.3, P::Oak, P::Cream);
            s.put(&b().cube(P::Coral, [0.0, 0.3, 0.0], [0.8, 0.55, 0.5]).cube(P::Iron, [0.0, 0.6, 0.0], [0.84, 0.05, 0.54]).segment(P::Dark, [0.0, 0.4, 0.3], [1.2, 0.02, 0.5], 0.03), [-1.5, 0.0, -0.4], 0.2);
            s.lamp([0.0, 2.6, 0.4], [1.0, 0.7, 0.36], 0.9, 14.0, false);
        }
        Out::Chess => {
            s.put(&table(P::Concrete, 0.8, 0.8).cube(P::Cream, [0.0, 0.775, 0.0], [0.5, 0.02, 0.5]).cube(P::Dark, [-0.12, 0.787, -0.12], [0.13, 0.006, 0.13]).cube(P::Dark, [0.12, 0.787, 0.12], [0.13, 0.006, 0.13]).cone(P::Cream, [0.15, 0.83, 0.02], [0.05, 0.1, 0.05]).cone(P::Dark, [-0.1, 0.83, 0.12], [0.05, 0.1, 0.05]).cone(P::Dark, [0.02, 0.84, -0.15], [0.06, 0.13, 0.06]).cone(P::Cream, [-0.18, 0.83, -0.05], [0.05, 0.1, 0.05]), [0.0, 0.0, 0.0], 0.0);
            s.hard([0.0, 0.0, 0.0], [0.4, 0.4], 0.8);
            for (z, y) in [(0.75, 0.0), (-0.75, PI)] { s.put(&b().cylinder(P::Concrete, [0.0, 0.23, 0.0], [0.42, 0.46, 0.42]), [0.0, 0.0, z], y) }
            s.one(&sits().set(bodies::man::HEAD, -0.35, 0.0, 0.0).set(bodies::man::ARM_R, 0.9, 0.2, 0.0), [0.0, 0.0, 0.75], 0.0);
            s.one(&sits().set(bodies::man::HEAD, -0.1, 0.0, 0.0), [0.0, 0.0, -0.75], PI);
            // It has been the other one's move for a while.
            s.put(&b().shard(P::Leaf, [0.0, 1.3, 0.0], [0.5, 0.3, 0.4]).shard(P::Leaf, [0.12, 0.5, 0.1], [0.4, 0.4, 0.4]).shard(P::LeafLight, [-0.16, 1.0, -0.1], [0.3, 0.4, 0.26]), [0.0, 0.0, -0.8], 0.0);
        }
        Out::Boat => {
            s.put(&b().cube(P::Oak, [0.0, 0.16, 0.0], [0.9, 0.08, 2.6]).cube(P::Teal, [-0.5, 0.38, 0.0], [0.07, 0.46, 2.6]).cube(P::Teal, [0.5, 0.38, 0.0], [0.07, 0.46, 2.6]).cube(P::Teal, [0.0, 0.38, 1.3], [1.0, 0.46, 0.07]).cube(P::Teal, [0.26, 0.42, -1.55], [0.07, 0.5, 0.75]).rotated([0.0, 40.0, 0.0]).cube(P::Teal, [-0.26, 0.42, -1.55], [0.07, 0.5, 0.75]).rotated([0.0, -40.0, 0.0]).cube(P::Oak, [0.0, 0.46, 0.3], [0.95, 0.06, 0.3]).cube(P::Oak, [0.0, 0.46, -0.7], [0.95, 0.06, 0.3]).segment(P::Wood, [0.5, 0.6, 0.0], [1.5, 0.1, 0.9], 0.05), [0.0, 0.0, 0.0], 0.0);
            s.hard([0.0, 0.0, 0.0], [0.5, 1.3], 0.6);
            s.one(&sits().set(bodies::man::ARM_R, 1.1, 0.0, 0.0), [0.0, 0.05, 0.3], -1.0);
            s.put(&b().segment(P::Wood, [0.0, 0.0, 0.0], [0.0, 1.1, -1.7], 0.025).segment(P::Linen, [0.0, 1.1, -1.7], [0.0, -1.0, -2.2], 0.008), [0.45, 1.1, 0.1], -1.0);
            s.put(&b().cube(P::Olive, [0.0, 0.12, 0.0], [0.4, 0.24, 0.26]), [0.0, 0.2, -0.3], 0.3);
            s.hold([0.0, 0.6, -0.3], Holds::Toolbox, Rare::Plain);
        }
        Out::Photo => {
            s.put(&b().segment(P::Wood, [0.0, 1.35, 0.0], [0.4, 0.0, 0.3], 0.035).segment(P::Wood, [0.0, 1.35, 0.0], [-0.4, 0.0, 0.3], 0.035).segment(P::Wood, [0.0, 1.35, 0.0], [0.0, 0.0, -0.45], 0.035).cube(P::Walnut, [0.0, 1.48, 0.0], [0.26, 0.26, 0.3]).cylinder(P::Gold, [0.0, 1.48, -0.18], [0.14, 0.08, 0.14]).rotated([90.0, 0.0, 0.0]).cube(P::White, [0.24, 1.66, 0.0], [0.14, 0.1, 0.05]), [0.0, 0.0, 1.6], 0.0);
            s.one(&reaches().set(bodies::man::HEAD, -0.1, 0.0, 0.0), [0.1, 0.0, 2.2], 0.0);
            s.one(&stands().set(bodies::man::ARM_R, 0.3, 0.0, 0.9), [-0.5, 0.0, -1.6], PI + 0.1);
            s.one(&stands(), [0.5, 0.0, -1.6], PI - 0.1);
            s.child(&looks_up(), [0.0, 0.0, -1.2], PI);
            // There was one more of them.
            s.put(&b().cube(P::Dark, [0.0, 0.0, 0.0], [0.34, 0.012, 0.24]), [1.25, 0.015, -1.5], 0.1);
            s.lamp([0.3, 1.8, 1.4], [0.9, 0.95, 1.0], 0.5, 8.0, true);
        }
        Out::Dancers => {
            s.one(&dances(), [0.0, 0.0, 0.26], 0.0);
            s.one(&dances(), [0.0, 0.0, -0.26], PI);
            s.put(&b().cube(P::Walnut, [0.0, 0.4, 0.0], [0.6, 0.8, 0.45]).cylinder(P::Dark, [0.0, 0.82, 0.0], [0.38, 0.03, 0.38]).cone(P::Gold, [0.1, 1.2, 0.1], [0.5, 0.5, 0.5]).rotated([150.0, 0.0, 20.0]), [1.5, 0.0, -0.6], 0.5);
            for i in 0..8 { let a = i as f32 / 8.0 * TAU; s.candle([a.cos() * 1.5, 0.0, a.sin() * 1.5]) }
            // By its candles, not in those who dance.
            s.lamp([1.0, 0.6, 1.0], [1.0, 0.6, 0.3], 0.5, 8.0, true);
        }
    }
    let _ = lies;
}

/// What can be come across in a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum In { Camp, TwoPlates, Crib, Boxes, HoldingOn, TrainSet, Machine, Watching, String_, Candles, Mirror, Blocks }

fn indoors(s: &mut Set, what: In) {
    use bodies::{kneels, lies, looks_up, sits, slumps, stands};
    match what {
        In::Camp => {
            s.put(&b().cube(P::Olive, [0.0, 0.06, 0.0], [0.7, 0.12, 1.8]).cube(P::Linen, [0.0, 0.14, 0.7], [0.5, 0.1, 0.3]).cylinder(P::Metal, [0.6, 0.07, 0.4], [0.09, 0.14, 0.09]).cylinder(P::Metal, [0.7, 0.07, 0.25], [0.09, 0.14, 0.09]).cylinder(P::Metal, [0.58, 0.045, 0.1], [0.09, 0.14, 0.09]).rotated([0.0, 0.0, 90.0]), [0.0, 0.0, 0.0], 0.0);
            s.candle([0.65, 0.0, 0.65]);
            // Days.
            s.put(&b().cube(P::Slate, [0.0, 0.45, 0.0], [0.9, 0.7, 0.04]).rotated([-14.0, 0.0, 0.0]), [-0.1, 0.0, -0.95], 0.0);
            for i in 0..18 { s.put(&b().cube(P::Cream, [0.0, 0.0, 0.0], [0.014, 0.1, 0.01]), [-0.46 + (i % 9) as f32 * 0.085, 0.62 - (i / 9) as f32 * 0.17, -0.94 + (i / 9) as f32 * 0.04], 0.0) }
            s.lamp([0.6, 0.5, 0.6], [1.0, 0.62, 0.28], 0.35, 6.0, true);
            s.page([0.3, 0.15, 0.2]);
        }
        In::TwoPlates => {
            s.put(&table(P::Oak, 0.9, 0.8).cylinder(P::Porcelain, [0.0, 0.775, 0.22], [0.26, 0.02, 0.26]).cylinder(P::Porcelain, [0.0, 0.775, -0.22], [0.26, 0.02, 0.26]).cylinder(P::Tile, [0.3, 0.83, 0.1], [0.06, 0.13, 0.06]).cylinder(P::Tile, [0.3, 0.83, -0.12], [0.06, 0.13, 0.06]), [0.0, 0.0, 0.0], 0.0);
            s.hard([0.0, 0.0, 0.0], [0.45, 0.4], 0.78);
            for (z, y) in [(0.62, 0.0), (-0.62, PI)] { s.put(&chair(P::Walnut), [0.0, 0.0, z], y) }
            s.one(&sits(), [0.0, 0.0, 0.6], 0.0);
            s.candle([-0.25, 0.77, 0.0]);
            s.lamp([-0.25, 1.15, 0.0], [1.0, 0.64, 0.3], 0.4, 6.0, true);
        }
        In::Crib => {
            let mut m = b().cube(P::Cream, [0.0, 0.35, 0.0], [0.6, 0.06, 1.0]).cube(P::Haze, [0.0, 0.42, 0.0], [0.54, 0.08, 0.94]);
            for i in 0..7 { let z = i as f32 * 0.16 - 0.48; m = m.cube(P::Cream, [-0.3, 0.55, z], [0.025, 0.5, 0.025]).cube(P::Cream, [0.3, 0.55, z], [0.025, 0.5, 0.025]) }
            for (x, z) in [(-0.3, -0.5), (0.3, -0.5), (-0.3, 0.5), (0.3, 0.5)] { m = m.cube(P::Cream, [x, 0.41, z], [0.05, 0.82, 0.05]) }
            s.put(&m.cube(P::Cream, [0.0, 0.82, 0.5], [0.6, 0.04, 0.04]).cube(P::Cream, [-0.3, 0.82, 0.0], [0.04, 0.04, 1.02]).cube(P::Cream, [0.3, 0.82, 0.0], [0.04, 0.04, 1.02]).segment(P::Iron, [0.0, 0.8, 0.5], [0.0, 1.5, 0.45], 0.02).segment(P::Iron, [0.0, 1.5, 0.45], [0.0, 1.5, 0.0], 0.02).shard(P::Mustard, [0.0, 1.25, 0.0], [0.13, 0.13, 0.13]).segment(P::Linen, [0.0, 1.5, 0.0], [0.0, 1.3, 0.0], 0.006).shard(P::Aether, [0.15, 1.3, 0.1], [0.05, 0.05, 0.05]).shard(P::Aether, [-0.14, 1.34, -0.1], [0.05, 0.05, 0.05]), [0.0, 0.0, 0.0], 0.0);
            s.hard([0.0, 0.0, 0.0], [0.33, 0.52], 0.85);
            s.one(&bodies::holds(), [0.75, 0.0, 0.0], FRAC_PI_2);
            s.put(&bear(), [0.0, 0.46, 0.2], 0.0);
        }
        In::Boxes => {
            for (w, p, y) in [("KEEP", [0.0, 0.0, 0.0], 0.1), ("GIVE AWAY", [0.05, 0.5, 0.05], -0.12), ("HIS", [0.85, 0.0, 0.1], 0.3)] { s.put(&b().cube(P::Tan, [0.0, 0.25, 0.0], [0.8, 0.5, 0.55]).cube(P::Linen, [0.0, 0.25, 0.0], [0.82, 0.08, 0.57]).merged(&letters(w, P::Dark, 0.09, 0.018), [0.0, 0.38, 0.28]), p, y) }
            s.hard([0.0, 0.0, 0.0], [0.42, 0.3], 1.0);
            s.hold([0.05, 1.0, 0.3], Holds::Crate, Rare::Plain);
            s.one(&sits(), [0.9, 0.05, 0.1], PI);
        }
        In::HoldingOn => {
            s.one(&lies(), [0.0, 0.12, 0.2], 0.0);
            s.put(&b().cube(P::Linen, [0.0, 0.05, -0.1], [0.75, 0.1, 1.9]).cube(P::Rose, [0.0, 0.22, 0.5], [0.72, 0.16, 1.0]), [0.0, 0.0, 0.1], 0.0);
            s.one(&kneels(), [0.75, 0.0, -0.1], FRAC_PI_2);
            s.candle([-0.6, 0.0, -0.6]);
            s.lamp([-0.55, 0.5, -0.5], [1.0, 0.6, 0.3], 0.35, 6.0, true);
        }
        In::TrainSet => {
            for i in 0..16 { let (a, k) = (i as f32 / 16.0 * TAU, (i + 1) as f32 / 16.0 * TAU); s.put(&b().segment(P::Steel, [a.cos() * 0.75, 0.02, a.sin() * 0.55], [k.cos() * 0.75, 0.02, k.sin() * 0.55], 0.05), [0.0, 0.0, 0.0], 0.0) }
            s.put(&b().cube(P::Coral, [0.0, 0.1, 0.0], [0.1, 0.12, 0.22]).cube(P::Dark, [0.0, 0.19, 0.05], [0.1, 0.08, 0.1]).cylinder(P::Gold, [0.0, 0.2, -0.07], [0.04, 0.08, 0.04]).cube(P::Glow, [0.0, 0.1, -0.115], [0.03, 0.03, 0.01]), [0.75, 0.02, 0.0], 0.0);
            s.put(&b().cube(P::Teal, [0.0, 0.1, 0.0], [0.1, 0.1, 0.2]), [0.7, 0.02, 0.25], 0.35);
            s.put(&b().cube(P::Cream, [0.0, 0.12, 0.0], [0.3, 0.24, 0.2]).merged(&letters("9:40", P::Dark, 0.07, 0.014), [0.0, 0.17, 0.105]), [0.0, 0.0, 0.0], 0.0);
            s.child(&kneels(), [-1.0, 0.0, 0.3], -FRAC_PI_2);
        }
        In::Machine => {
            // One of them sat down here. The other one got up; or did not.
            s.put(&chair(P::Carpet), [-0.5, 0.0, 0.0], FRAC_PI_2);
            s.put(&b().cube(P::Metal, [0.0, 0.5, 0.0], [0.4, 1.0, 0.4]).cube(P::Screen, [0.0, 0.8, -0.21], [0.3, 0.2, 0.02]).cube(P::Aether, [0.0, 0.62, -0.21], [0.26, 0.02, 0.02]).cube(P::Red, [0.12, 0.55, -0.21], [0.03, 0.03, 0.02]), [0.0, 0.0, 0.5], 0.0);
            s.hard([0.0, 0.0, 0.5], [0.2, 0.2], 1.0);
            s.put(&b().cylinder(P::Steel, [0.0, 0.0, 0.0], [0.34, 0.2, 0.34]).segment(P::Copper, [0.0, 0.1, 0.0], [0.5, -0.2, 0.6], 0.025), [-0.5, 0.6, 0.0], 0.0);
            s.husk(&sits().set(bodies::man::HEAD, -0.7, 0.0, 0.0), [0.6, 0.05, 0.0], FRAC_PI_2 * 3.0);
            s.put(&chair(P::Iron), [0.6, 0.0, 0.0], -FRAC_PI_2);
            s.put(&b().segment(P::Copper, [0.0, 0.8, 0.5], [0.6, 1.2, 0.05], 0.025).cube(P::Navy, [-0.5, 0.52, 0.0], [0.3, 0.05, 0.34]).cube(P::Walnut, [-0.7, 0.04, 0.12], [0.1, 0.08, 0.26]).cube(P::Walnut, [-0.7, 0.04, -0.12], [0.1, 0.08, 0.26]), [0.0, 0.0, 0.0], 0.0);
            s.lamp([0.0, 1.2, 0.1], [0.45, 0.85, 1.0], 0.4, 6.0, true);
            s.page([-0.45, 0.56, 0.0]);
        }
        In::Watching => {
            s.put(&b().cube(P::Walnut, [0.0, 0.25, 0.0], [0.9, 0.5, 0.4]).cube(P::Dark, [0.0, 0.78, 0.0], [0.7, 0.55, 0.4]).cube(P::Aether, [-0.05, 0.8, 0.205], [0.48, 0.38, 0.01]).segment(P::Iron, [0.0, 1.05, 0.0], [0.25, 1.4, 0.0], 0.015).segment(P::Iron, [0.0, 1.05, 0.0], [-0.22, 1.38, 0.0], 0.015), [0.0, 0.0, -0.75], 0.0);
            s.hard([0.0, 0.0, -0.75], [0.45, 0.2], 1.05);
            let sat = Stance { up: Vec3::new(0.0, -0.8, 0.0), ..sits() }.set(bodies::man::LEG_L, 1.7, 0.4, -0.5).set(bodies::man::LEG_R, 1.7, -0.4, 0.5);
            s.child(&sat, [-0.35, 0.0, 0.55], 0.0);
            s.one(&sat, [0.3, 0.0, 0.65], 0.06);
            s.lamp([0.0, 0.85, -0.2], [0.55, 0.8, 1.0], 0.5, 6.5, true);
        }
        In::String_ => {
            s.put(&b().cube(P::Oak, [0.0, 1.2, 0.0], [1.5, 1.1, 0.04]).cube(P::Wood, [-0.7, 0.85, -0.03], [0.06, 1.7, 0.05]).cube(P::Wood, [0.7, 0.85, -0.03], [0.06, 1.7, 0.05]).cube(P::Bone, [-0.5, 1.45, 0.03], [0.24, 0.3, 0.01]).cube(P::Haze, [0.1, 1.5, 0.03], [0.3, 0.22, 0.01]).cube(P::Bone, [0.5, 1.3, 0.03], [0.22, 0.28, 0.01]).cube(P::Cream, [-0.2, 1.0, 0.03], [0.3, 0.2, 0.01]).cube(P::Blush, [0.35, 0.9, 0.03], [0.2, 0.24, 0.01]).segment(P::Red, [-0.5, 1.5, 0.045], [0.1, 1.5, 0.045], 0.01).segment(P::Red, [0.1, 1.5, 0.045], [0.5, 1.35, 0.045], 0.01).segment(P::Red, [0.5, 1.35, 0.045], [-0.2, 1.02, 0.045], 0.01).segment(P::Red, [-0.2, 1.02, 0.045], [0.35, 0.92, 0.045], 0.01).merged(&letters("WHO TURNED IT OFF", P::Coral, 0.08, 0.016), [0.0, 1.68, 0.035]), [0.0, 0.0, -0.5], 0.0);
            s.hard([0.0, 0.0, -0.5], [0.75, 0.06], 1.75);
            s.one(&looks_up().set(bodies::man::ARM_R, 1.7, 0.1, 0.0), [-0.15, 0.0, 0.35], 0.0);
            s.page([0.5, 0.05, 0.2]);
        }
        In::Candles => {
            for i in 0..9 { let a = i as f32 / 9.0 * TAU; s.candle([a.cos() * 0.65, 0.0, a.sin() * 0.65]) }
            s.put(&b().cube(P::Gold, [0.0, 0.18, 0.0], [0.26, 0.34, 0.03]).cube(P::Haze, [0.0, 0.18, 0.02], [0.2, 0.28, 0.01]).cube(P::Mustard, [0.0, 0.22, 0.03], [0.09, 0.09, 0.005]).rotated([0.0, 0.0, 45.0]), [0.0, 0.0, 0.0], 0.2);
            s.one(&slumps(), [0.0, 0.0, 1.05], 0.0);
            s.lamp([0.0, 0.6, 0.0], [1.0, 0.58, 0.26], 0.5, 7.0, true);
        }
        In::Mirror => {
            s.put(&b().cube(P::Gold, [0.0, 0.95, 0.0], [0.75, 1.9, 0.05]).cube(P::Tile, [0.0, 0.98, 0.03], [0.62, 1.7, 0.01]).merged(&letters("THIS IS YOU", P::Coral, 0.08, 0.016), [0.0, 1.5, 0.045]).merged(&letters("IT IS OK", P::Coral, 0.08, 0.016), [0.0, 1.3, 0.045]), [0.0, 0.0, -0.6], 0.0);
            s.hard([0.0, 0.0, -0.6], [0.38, 0.05], 1.9);
            s.husk(&stands().set(bodies::man::ARM_R, 1.5, 0.3, 0.0).set(bodies::man::FORE_R, 0.7, 0.0, 0.0), [0.0, 0.0, 0.3], 0.0);
        }
        In::Blocks => {
            for (i, p) in [P::Coral, P::Mustard, P::Teal, P::Cream, P::Rose, P::Olive].into_iter().enumerate() { let (x, y) = [(0.0, 0.0), (0.2, 0.0), (0.4, 0.0), (0.1, 0.18), (0.3, 0.18), (0.2, 0.36)][i]; s.put(&b().cube(p, [0.0, 0.09, 0.0], [0.18, 0.18, 0.18]), [x - 0.2, y, 0.0], 0.06 * i as f32) }
            s.put(&b().merged(&letters("HOME", P::Dark, 0.1, 0.02), [0.0, 0.08, 0.11]), [0.0, 0.0, 0.0], 0.0);
            s.child(&kneels(), [0.0, 0.0, 0.6], 0.0);
            s.put(&bear(), [0.6, 0.0, 0.2], -0.7);
        }
    }
}

/// Which page lies in a house of a kind: letters at home, memos in an office. Any other is one of those
/// that could lie anywhere.
pub(super) fn page_in(sort: Sort, rng: &mut Rng) -> u16 {
    let own: &[u16] = match sort {
        Sort::House | Sort::Flats | Sort::Cabin | Sort::Home => &[4, 15, 36, 37, 41, 47, 0, 1, 2, 3],
        Sort::Clinic => &[5, 6, 7, 8, 9, 10, 46],
        Sort::Offices => &[23, 24, 25, 28, 29, 30],
        Sort::Hotel => &[22, 38, 39],
        Sort::Barn => &[18, 19],
        Sort::Garage | Sort::Warehouse => &[42, 25, 26, 27, 43],
        Sort::Shop | Sort::Diner => &[31, 37, 21, 11, 12],
    };
    if rng.chance(0.6) { own[rng.below(own.len())] } else { page_anywhere(rng) }
}

/// One that does not say itself where it was found.
pub(super) fn page_anywhere(rng: &mut Rng) -> u16 {
    /// The letter on a fridge, the guest book, the farmer's almanacs, what is written on walls, the black box.
    const ELSEWHERE: [u16; 8] = [4, 14, 18, 19, 22, 32, 33, 45];
    loop {
        let n = rng.below(crate::data::lore::NOTES.len()) as u16;
        if !ELSEWHERE.contains(&n) { return n }
    }
}

const ROOMS: [In; 12] = [In::Camp, In::TwoPlates, In::Crib, In::Boxes, In::HoldingOn, In::TrainSet, In::Machine, In::Watching, In::String_, In::Candles, In::Mirror, In::Blocks];

/// What people have written on walls, and what others wrote under it.
const WALLS: [&str; 26] = [
    "WE WENT NORTH", "IT WAS TUESDAY", "ALL BOTS WELCOME", "NO HEAT NO RENT", "MIRA CALL ME", "DO NOT WAKE THEM", "THEY COUNT US", "SUN SOLD OUT", "I WAS A DENTIST", "KNOCK TWICE", "LIGHTS OFF AT 13", "WARM SOUP 2 TOKENS", "WHO AM I NOW",
    "STAY OFF THE LINE", "GOD IS A TIMER", "TEN MORE MINUTES", "THE TOWER LIES", "FEED THE CAT", "NOT EMPTY", "WE LEFT THE KEY", "LAST ONE OUT", "BOARD YOUR WINDOWS", "DAD WAS HERE", "IT SMILED AT ME", "MARROW KNOWS", "REMEMBER ORANGES",
];

pub(super) fn free(c: &Chunk, at: Vec2, room: f32) -> bool {
    let w = c.corner();
    let p = at + Vec2::new(w.x, w.z);
    // A kerb is stepped over.
    let low = c.height(p.x, p.y) + 0.2;
    c.solids.iter().all(|s| s.max.y < low || s.min.x > p.x + room || s.max.x < p.x - room || s.min.z > p.y + room || s.max.z < p.y - room) && c.holds.iter().all(|h| Vec2::new(h.at.x, h.at.z).distance(p) > room + 0.6) && !super::finds::taken(c, p, room)
}

/// Puts what there is to be come across into a chunk that is finished otherwise.
pub fn tell(world: &World, c: &mut Chunk, rng: &mut Rng) {
    if !matches!(c.land, Land::Kindling | Land::Settlement) {
        if rng.chance(OUTSIDE) { somewhere(world, c, rng) }
        walls(c, rng);
        rooms(c, rng);
    }
    signpost(world, c, rng);
}

/// What is so wide there would reach onto the pavement of a town.
fn in_street(p: Vec2, r: f32) -> bool {
    p.min(Vec2::splat(CHUNK) - p).min_element() < KERB + r
}

/// Somewhere level in a chunk that is finished, off the road and out of the houses, with so much room.
pub(super) fn room_for(world: &World, c: &Chunk, rng: &mut Rng, r: f32) -> Option<Vec2> {
    let (w, ways) = (c.corner(), Ways::of(world, c));
    (0..30).find_map(|_| {
        let p = Vec2::new(rng.range(4.5, CHUNK - 4.5), rng.range(4.5, CHUNK - 4.5));
        let h = |d: Vec2| c.height(w.x + p.x + d.x, w.z + p.y + d.y);
        let (a, b) = [h(Vec2::ZERO), h(Vec2::X * r), h(Vec2::NEG_X * r), h(Vec2::Y * r), h(Vec2::NEG_Y * r)].into_iter().fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(h), b.max(h)));
        let road = ways.off(world, c, p) < r || c.land.urban() && in_street(p, r);
        let indoors = c.homes.iter().any(|h| p.x + w.x > h.min.x - 0.6 && p.x + w.x < h.max.x + 0.6 && p.y + w.z > h.min.z - 0.6 && p.y + w.z < h.max.z + 0.6);
        (b - a <= 0.4 && a > -2.2 && !road && free(c, p, r) && !indoors).then_some(p)
    })
}

fn somewhere(world: &World, c: &mut Chunk, rng: &mut Rng) {
    // Nobody sits in a boat where there was never any water.
    let water = c.land == Land::Marsh || c.ground.contains(&P::Haze);
    let all: Vec<Out> = Out::ALL.into_iter().filter(|o| o.fits(c.land) && (*o != Out::Boat || water)).collect();
    let Some(what) = rng.pick(&all).copied() else { return };
    let (w, ways) = (c.corner(), Ways::of(world, c));
    for _ in 0..30 {
        // Along the street in front of the chunk, or anywhere in it. `ahead` is toward the street.
        let (mut p, mut ahead) = (Vec2::new(rng.range(4.5, CHUNK - 4.5), rng.range(4.5, CHUNK - 4.5)), rng.below(4) as f32 * FRAC_PI_2);
        let deep = match what.spot() { Spot::Street => 2.4, Spot::Pavement => 6.55, Spot::Yard => 0.0 };
        if what.spot() != Spot::Yard {
            let along = rng.range(13.0, CHUNK - 13.0);
            (p, ahead) = if rng.chance(0.5) { (Vec2::new(along, deep), 0.0) } else { (Vec2::new(deep, along), FRAC_PI_2) };
        }
        let h = |d: Vec2| c.height(w.x + p.x + d.x, w.z + p.y + d.y);
        let r = what.room();
        let (a, b) = [h(Vec2::ZERO), h(Vec2::X * r), h(Vec2::NEG_X * r), h(Vec2::Y * r), h(Vec2::NEG_Y * r)].into_iter().fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(h), b.max(h)));
        let road = match what.spot() { Spot::Yard => ways.off(world, c, p) < r - 0.6 || c.land.urban() && in_street(p, r), _ => world.rail(c.at) && (p.x - CHUNK / 2.0).abs() < super::train::CLEAR + if c.at.y.rem_euclid(super::train::HALTS) == 0 { 5.0 } else { 0.0 } + r };
        if b - a > 0.55 || a < -2.2 || road || !free(c, p, r) || c.homes.iter().any(|h| p.x + w.x > h.min.x - 0.6 && p.x + w.x < h.max.x + 0.6 && p.y + w.z > h.min.z - 0.6 && p.y + w.z < h.max.z + 0.6) { continue }
        c.layers.push(Layer { model: BlockModel::new(), reach: REACH_OUT, middle: Vec3::new(p.x, a, p.y) });
        let layer = c.layers.len() - 1;
        // Whoever watches for the sun looks to where it was.
        let yaw = if what == Out::Sunset { 0.68 } else { (rng.below(4) as f32) * FRAC_PI_2 + if matches!(what, Out::Queue | Out::Shrine | Out::Booth | Out::BusStop | Out::Crash | Out::Piano) { 0.0 } else { rng.range(-0.5, 0.5) } };
        let yaw = match what { Out::BusStop => ahead, Out::Roadblock => ahead + FRAC_PI_2, Out::Crash => ahead + FRAC_PI_2 + rng.range(-0.3, 0.3), _ => yaw };
        let ground = footing(c, p.x, p.y);
        outside(&mut Set { c, rng, layer, at: Vec3::new(p.x, ground, p.y), yaw }, what);
        super::furnish::scene(c, Vec3::new(p.x, ground, p.y), yaw, super::furnish::of_out(what));
        // It is worth coming closer.
        c.open.retain(|o| Vec2::new(o.x - w.x, o.z - w.z).distance(p) > r + 1.0);
        return;
    }
}

/// Metres round the middle of a room that are free where something is to be come across.
const SCENE_ROOM: f32 = 1.65;

fn rooms(c: &mut Chunk, rng: &mut Rng) {
    let w = c.corner();
    for h in 0..c.homes.len() {
        if !rng.chance(INSIDE) { continue }
        let home = c.homes[h].clone();
        let mut put = 0;
        let spots: Vec<Vec3> = c.lairs.iter().copied().filter(|l| l.cmpge(home.min).all() && l.cmple(home.max).all()).collect();
        for _ in 0..if home.tower { 6 } else { 3 } {
            let Some(at) = rng.pick(&spots).copied() else { break };
            if put >= if home.tower { 3 } else { 1 } { break }
            let clear = |r: f32| c.solids.iter().all(|s| s.max.y < at.y + 0.1 || s.min.y > at.y + 1.6 || s.min.x > at.x + r || s.max.x < at.x - r || s.min.z > at.z + r || s.max.z < at.z - r);
            if !clear(SCENE_ROOM) || c.throne.is_some_and(|t| t.distance(at) < 4.0) || c.gates.iter().any(|g| g.mid.distance(at + Vec3::Y) < 2.4) { continue }
            let what = ROOMS[rng.below(ROOMS.len())];
            c.layers.push(Layer { model: BlockModel::new(), reach: REACH_IN, middle: at - w });
            let layer = c.layers.len() - 1;
            let yaw = rng.below(4) as f32 * FRAC_PI_2;
            // What lay there before would lie in the middle of it.
            c.mess.retain(|m| m.distance(at) > SCENE_ROOM + 0.5);
            c.pages.retain(|p| p.0.distance(at) > SCENE_ROOM + 0.3);
            put += 1;
            indoors(&mut Set { c, rng, layer, at: at - w, yaw }, what);
            super::furnish::scene(c, at - w, yaw, super::furnish::of_in(what));
            c.lairs.retain(|l| l.distance(at) > 1.6);
        }
    }
}

/// What people had to write with, and how much lighter or darker than the wall it has to be (0 to 1).
const INKS: [P; 5] = [P::Cream, P::Coral, P::Mustard, P::Teal, P::Rubber];
const STANDS_OUT: f32 = 0.28;

/// How much lighter or darker one paint is than another: in bad light that is all one sees of a colour.
fn stands_out(a: P, b: P) -> f32 {
    let light = |p: P| { let [r, g, b] = p.rgb(); 0.30 * r + 0.59 * g + 0.11 * b };
    (light(a) - light(b)).abs()
}

/// Something on the outside of a house.
fn walls(c: &mut Chunk, rng: &mut Rng) {
    let w = c.corner();
    for h in 0..c.homes.len() {
        let home = &c.homes[h];
        if !rng.chance(0.34) || home.sort == super::build::Sort::Cabin { continue }
        let words = WALLS[rng.below(WALLS.len())];
        let (lo, hi) = (home.min - w, home.max - w);
        let long = words.len() as f32 * 0.3;
        let side = rng.below(4);
        let (mid, out, wide) = match side { 0 => (Vec2::new((lo.x + hi.x) / 2.0, lo.z), Vec2::NEG_Y, hi.x - lo.x), 1 => (Vec2::new((lo.x + hi.x) / 2.0, hi.z), Vec2::Y, hi.x - lo.x), 2 => (Vec2::new(lo.x, (lo.z + hi.z) / 2.0), Vec2::NEG_X, hi.z - lo.z), _ => (Vec2::new(hi.x, (lo.z + hi.z) / 2.0), Vec2::X, hi.z - lo.z) };
        // Over the door of what sold something hangs its sign.
        let front = c.gates.iter().find(|g| g.door && usize::from(g.home) == h).map(|g| g.out);
        let sells = matches!(home.sort, Sort::Shop | Sort::Diner | Sort::Hotel | Sort::Garage | Sort::Clinic);
        if wide < long + 1.0 || sells && front.is_some_and(|f| Vec2::new(f.x, f.z).dot(out) > 0.5) { continue }
        let at = mid + out * 0.03;
        let y = lo.y + 0.3 + 2.72;
        let mut paint = *rng.pick(&INKS).unwrap_or(&P::Cream);
        // Nobody writes on a red wall with red.
        let spot = Vec3::new(at.x, y, at.y);
        if let Some(wall) = c.layers.iter().flat_map(|l| &l.model.parts).filter(|p| p.size.y > 1.0 && ((p.pos - spot).abs() - p.size / 2.0).max_element() < 0.3).max_by(|a, b| (a.size.x * a.size.y * a.size.z).total_cmp(&(b.size.x * b.size.y * b.size.z))).map(|p| p.paint)
            && stands_out(paint, wall) < STANDS_OUT { paint = INKS.into_iter().max_by(|a, b| stands_out(*a, wall).total_cmp(&stands_out(*b, wall))).unwrap_or(paint) }
        let m = letters(words, paint, 0.32, 0.05);
        c.put(0, &m, Vec3::new(at.x, y, at.y), out.x.atan2(out.y));
    }
}

/// Metres a signpost is high, up to its boards.
const POST: f32 = 1.81;

/// Where the next people are.
fn people_near(world: &World, at: IVec2) -> Option<IVec2> {
    let here = middle_of(at);
    let region = at.div_euclid(IVec2::splat(REGION));
    (-1..=1).flat_map(|x| (-1..=1).map(move |z| region + IVec2::new(x, z))).map(|r| world.settlement(r)).chain([IVec2::ZERO]).filter(|s| *s != at && matches!(world.land(*s), Land::Settlement | Land::Kindling)).min_by(|a, b| middle_of(*a).distance(here).total_cmp(&middle_of(*b).distance(here)))
}

/// A post on the road that says so.
fn signpost(world: &World, c: &mut Chunk, rng: &mut Rng) {
    let here = middle_of(c.at);
    let Some(to) = people_near(world, c.at) else { return };
    let far = middle_of(to).distance(here);
    if far > 460.0 || !rng.chance(0.4) { return }
    let w = c.corner();
    let words = if to == IVec2::ZERO { "KINDLING".to_string() } else { super::make::settlement_name(world, to) };
    let wide = words.len() as f32 * 0.17 + 0.9;
    for _ in 0..24 {
        let p = Vec2::new(rng.range(2.0, 62.0), rng.range(2.0, 62.0));
        let road = world.roads_near(p + Vec2::new(w.x, w.z)).iter().fold(f32::MAX, |a, d| a.min(*d));
        if !(ROAD_HALF + 0.4..7.6).contains(&road) || !free(c, p, 0.4 + wide / 2.0) { continue }
        let d = middle_of(to) - (p + Vec2::new(w.x, w.z));
        // The board lies along the way there, so that its arrow points at it.
        let m = d.normalize_or(Vec2::X);
        let yaw = (-m.y).atan2(m.x);
        let wide = words.len() as f32 * 0.17 + 0.9;
        let text = format!("{} M", (far / 10.0).round() as i32 * 10);
        // The post ends under the boards, and only a thin rod goes on inside of them: the words are on both sides.
        let mut post = b().cube(P::Iron, [0.0, POST / 2.0, 0.0], [0.09, POST, 0.09]).cube(P::Iron, [0.0, 2.2, 0.0], [0.03, 0.8, 0.03]).cube(P::Olive, [0.3, 2.35, 0.0], [wide, 0.42, 0.06]).cone(P::Olive, [0.3 + wide / 2.0 + 0.14, 2.35, 0.0], [0.42, 0.3, 0.06]).rotated([0.0, 0.0, -90.0]).cube(P::Cream, [0.3, 1.95, 0.0], [1.0, 0.28, 0.05]);
        for (z, turn) in [(0.045, 0.0_f32), (-0.045, 180.0)] {
            let q = Quat::from_rotation_y(turn.to_radians());
            for (m, y) in [(letters(&words, P::Cream, 0.2, 0.034), 2.35), (letters(&text, P::Dark, 0.15, 0.026), 1.95)] { post.parts.extend(m.parts.into_iter().map(|p| Part { pos: q * p.pos + Vec3::new(0.3, y, z), rot: q * p.rot, ..p })) }
        }
        let y = c.height(w.x + p.x, w.z + p.y);
        c.put(0, &post, Vec3::new(p.x, y, p.y), yaw);
        let q = w + Vec3::new(p.x, y, p.y);
        c.solid(q - Vec3::new(0.08, 0.0, 0.08), q + Vec3::new(0.08, 2.6, 0.08), 0);
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::make::make;

    #[test]
    fn every_one_of_them_can_be_put_somewhere() {
        let w = World { seed: 4, downtown: World::new(4).downtown };
        for what in Out::ALL {
            let mut c = make(&w, IVec2::new(9, 9));
            c.layers.push(Layer { model: BlockModel::new(), reach: REACH_OUT, middle: Vec3::ZERO });
            let layer = c.layers.len() - 1;
            let mut rng = Rng::new(3);
            outside(&mut Set { c: &mut c, rng: &mut rng, layer, at: Vec3::new(32.0, 0.0, 32.0), yaw: 0.0 }, what);
            assert!(!c.layers[layer].model.parts.is_empty());
            assert!(c.layers[layer].model.parts.iter().all(|p| p.pos.is_finite() && p.pos.distance(Vec3::new(32.0, 0.0, 32.0)) < 9.0), "{what:?}");
        }
    }

    #[test]
    fn bunting_hangs_below_its_string() {
        let w = World { seed: 4, downtown: World::new(4).downtown };
        let mut c = make(&w, IVec2::new(9, 9));
        c.layers.push(Layer { model: BlockModel::new(), reach: REACH_OUT, middle: Vec3::ZERO });
        let (layer, mut rng) = (c.layers.len() - 1, Rng::new(3));
        let at = Vec3::new(32.0, c.height(32.0 + c.corner().x, 32.0 + c.corner().z), 32.0);
        outside(&mut Set { c: &mut c, rng: &mut rng, layer, at, yaw: 0.0 }, Out::Birthday);
        let high = |s: Shape| c.layers[layer].model.parts.iter().filter(|p| p.shape == s).map(|p| p.pos.y).fold(f32::MIN, f32::max);
        assert!(high(Shape::Cone) < high(Shape::Cube) + 1.3, "{} {}", high(Shape::Cone), high(Shape::Cube));
    }

    #[test]
    fn those_who_wait_are_walked_round_and_the_air_beside_the_sandbags_is_not() {
        let set = |what: Out, yaw: f32| {
            let at = IVec2::new(9, 9);
            let mut c = Chunk::new(at, Land::Homes, 1);
            c.layers.push(Layer { model: BlockModel::new(), reach: REACH_OUT, middle: Vec3::ZERO });
            let mut rng = Rng::new(3);
            outside(&mut Set { c: &mut c, rng: &mut rng, layer: 1, at: Vec3::new(32.0, 0.0, 32.0), yaw }, what);
            c.sort();
            let foot = c.corner() + Vec3::new(32.0, 0.0, 32.0);
            let mut places = crate::sim::places::Places::new(4);
            places.made.insert(at, std::sync::Arc::new(c));
            (places, foot)
        };
        let (places, foot) = set(Out::Queue, 0.0);
        for i in 0..5 { assert!(places.blocked(foot + Vec3::new(0.5, 0.0, -2.2 + i as f32 * 0.95), 0.3, 1.75).is_some(), "number {i} is air") }
        let (places, foot) = set(Out::Roadblock, 0.5);
        let turn = Quat::from_rotation_y(0.5);
        assert!(places.blocked(foot + turn * Vec3::new(1.5, 0.0, -1.0), 0.3, 1.75).is_some());
        assert!(places.blocked(foot + turn * Vec3::new(1.2, 0.0, -1.9), 0.3, 1.75).is_none());
    }

    #[test]
    fn a_signpost_points_where_it_says_and_nothing_stands_before_its_words() {
        let mut found = 0;
        for seed in 0..12 {
            let w = World::new(seed);
            for at in (-6..6).flat_map(|x| (-6..6).map(move |z| IVec2::new(x, z))) {
                let mut c = Chunk::new(at, w.land(at), 1);
                signpost(&w, &mut c, &mut Rng::new(seed * 977 + 5));
                let parts = &c.layers[0].model.parts;
                let (Some(tip), Some(post)) = (parts.iter().find(|p| p.shape == Shape::Cone), parts.first()) else { continue };
                found += 1;
                let points = Vec2::new(tip.pos.x - post.pos.x, tip.pos.z - post.pos.z).normalize();
                let way = (middle_of(people_near(&w, at).expect("somebody")) - Vec2::new(post.pos.x + c.corner().x, post.pos.z + c.corner().z)).normalize();
                assert!(points.dot(way) > 0.99, "seed {seed} {at}: points {points}, should {way}");
                let board = parts[2].pos.y - 0.45;
                assert!(post.pos.y + post.size.y / 2.0 < board, "the post stands before the words");
            }
        }
        assert!(found > 20, "{found}");
    }

    #[test]
    fn what_is_written_on_a_wall_can_be_read() {
        for wall in [P::Cream, P::Sage, P::Haze, P::Blush, P::Ivory, P::Brick, P::Teal, P::Petrol, P::Coral, P::Mustard, P::Concrete, P::Slate, P::Navy, P::Rust, P::Steel, P::Rose, P::Olive, P::Wood] {
            let best = INKS.into_iter().map(|i| stands_out(i, wall)).fold(0.0, f32::max);
            assert!(best >= STANDS_OUT, "{wall:?}: {best}");
        }
    }

    #[test]
    fn letters_are_as_high_as_asked() {
        let m = letters("HELLO", P::Cream, 1.0, 0.1);
        let (lo, hi) = m.bounds().expect("something");
        assert!((hi.y - lo.y - 1.1).abs() < 0.1 && (lo.x + hi.x).abs() < 0.2);
    }
}
