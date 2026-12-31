//! What a hand can be laid on is a box: a door of a car, a fridge, a drawer, somebody. What the eye looks at
//! is the one whose box the middle of the view hits, or passes very near; and that is what is outlined
//! and what the button uses. Nothing is chosen for being near.

use super::{
    car::{Car, Part as Lid},
    chunk::{CarKind, Chunk},
    deeds::Thing,
    game::Game,
    places::Struck,
    touch::{Spot, Touch},
};
use crate::data::{cabins::BAGS, touch::{Drawn, Touchy}, touch_shapes::{pivot, shape}};
use glam::{IVec2, Quat, Vec3};
use oz_core::model::Part;

/// A box anywhere, turned any way about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub at: Vec3,
    pub turn: Quat,
    pub half: Vec3,
}

/// How a look goes by a box.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Radians the box lies beside the middle of the view: none when it is hit.
    pub off: f32,
    /// Metres from the eye to where it is looked at, and that place.
    pub far: f32,
    pub at: Vec3,
}

/// How often the nearest place of a box to a look is searched for: each time is nearer.
const SEARCHES: usize = 4;

impl Section {
    pub fn new(at: Vec3, turn: Quat, half: Vec3) -> Self { Self { at, turn, half } }
    /// One that is square with the world.
    pub fn square(at: Vec3, half: Vec3) -> Self { Self { at, turn: Quat::IDENTITY, half } }
    /// The same box, so much larger to every side.
    pub fn grown(self, by: f32) -> Self { Self { half: self.half + by, ..self } }
    /// The place in it that is nearest to another.
    pub fn nearest(&self, p: Vec3) -> Vec3 {
        let own = self.turn.inverse() * (p - self.at);
        self.at + self.turn * own.clamp(-self.half, self.half)
    }
    /// Metres along a look to where it goes in: none when it starts inside.
    pub fn hit(&self, eye: Vec3, dir: Vec3) -> Option<f32> {
        let back = self.turn.inverse();
        let (from, way) = (back * (eye - self.at), back * dir);
        let (mut lo, mut hi) = (0.0f32, f32::INFINITY);
        for k in 0..3 {
            if way[k].abs() < 1e-6 { if from[k].abs() > self.half[k] { return None } else { continue } }
            let (a, b) = ((-self.half[k] - from[k]) / way[k], (self.half[k] - from[k]) / way[k]);
            (lo, hi) = (lo.max(a.min(b)), hi.min(a.max(b)));
        }
        (lo <= hi).then_some(lo)
    }
    /// How a look from `eye` goes by it.
    pub fn looked(&self, eye: Vec3, dir: Vec3) -> Look {
        if let Some(far) = self.hit(eye, dir) { return Look { off: 0.0, far, at: eye + dir * far } }
        let mut at = self.nearest(eye + dir * (self.at - eye).dot(dir).max(0.0));
        for _ in 0..SEARCHES { at = self.nearest(eye + dir * (at - eye).dot(dir).max(0.0)) }
        let d = at - eye;
        Look { off: dir.angle_between(d.normalize_or(dir)), far: d.length(), at }
    }
    /// Its eight corners.
    pub fn corners(&self) -> [Vec3; 8] {
        std::array::from_fn(|i| self.at + self.turn * (self.half * Vec3::new(if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { -1.0 } else { 1.0 }, if i & 4 == 0 { -1.0 } else { 1.0 })))
    }
}

// ---- Cars ----

/// The parts of a car that do something, and there are no others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CarPart {
    /// The way to the seat of that number, and to no other.
    Door(u8),
    Back,
    Cap,
    Bonnet,
}

/// How thick what is only a side of something counts as, half of it (m).
const THIN: f32 = 0.05;

/// The boxes of a kind of car, as it sees them itself: its front is to -z and its middle on the ground. They are
/// those of the doors and lids that are drawn ([`crate::data::cabins`]), so that what one points at is what moves.
pub fn car_parts(kind: CarKind) -> Vec<(CarPart, Section)> {
    let thick = |half: Vec3| half.max(Vec3::splat(THIN));
    let mut all: Vec<_> = kind.doors().iter().map(|d| (CarPart::Door(d.seat), Section::square(d.mid, thick(d.half)))).collect();
    for (part, is) in [(CarPart::Back, Lid::Back), (CarPart::Cap, Lid::Cap), (CarPart::Bonnet, Lid::Bonnet)] {
        // One of two leaves is one thing all the same.
        let mut leaves = kind.panels().iter().filter(|p| p.part == is);
        let Some(first) = leaves.next() else { continue };
        let (lo, hi) = leaves.fold((first.mid - first.half, first.mid + first.half), |(lo, hi), p| (lo.min(p.mid - p.half), hi.max(p.mid + p.half)));
        // On a bike it is all that hangs there, and not only the lid of it.
        let (lo, hi) = if kind == CarKind::Bike && part == CarPart::Back { (lo.min(BAGS[0]), hi.max(BAGS[1])) } else { (lo, hi) };
        all.push((part, Section::square((lo + hi) / 2.0, thick((hi - lo) / 2.0))));
    }
    all
}

/// Whether two seats are in one space, so that one gets from one to the other without getting out.
pub fn one_space(kind: CarKind, a: u8, b: u8) -> bool { a == b || kind.beside(a).any(|n| n == b) }

impl Car {
    /// Where a part of it is now.
    pub fn part(&self, part: CarPart) -> Option<Section> {
        car_parts(self.kind).into_iter().find(|p| p.0 == part).map(|p| self.placed(p.1))
    }
    fn placed(&self, s: Section) -> Section { Section { at: self.out(s.at), turn: self.lies().turned() * s.turn, half: s.half } }
    /// All of it, as one box.
    pub fn whole(&self) -> Section {
        let h = self.half();
        Section { at: self.out(Vec3::Y * h.y), turn: self.lies().turned(), half: h }
    }
}

// ---- What stands in the land ----

/// A thing that was put down whole: which parts of which layer are its own, and its box.
#[derive(Clone, Copy, Debug)]
pub struct Stood {
    pub layer: u32,
    pub from: u32,
    pub to: u32,
    pub section: Section,
}

/// Where something to use is, and what of the land is it, to be outlined.
#[derive(Clone, Debug)]
pub struct Lying {
    pub section: Section,
    pub layer: u32,
    pub parts: Vec<u32>,
}

/// The boxes of a chunk's things, by their numbers there.
#[derive(Clone, Debug, Default)]
pub struct Lies {
    pub holds: Vec<Lying>,
    pub stations: Vec<Lying>,
    pub touches: Vec<Lying>,
    pub lamps: Vec<Lying>,
}

/// What is larger than this is a place and not a thing (m).
const LARGE: Vec3 = Vec3::new(4.9, 3.2, 4.9);
/// How far outside of its box the place may be where something was said to be (m).
const BESIDE: f32 = 0.35;
/// Of what was not put down by itself: what lies as near as this to it is part of it, if it is no larger than that (m).
const TOUCHES: f32 = 0.2;
const PIECE: f32 = 1.5;
/// Where nothing is found at all: half a box about the place (m).
const ABOUT: f32 = 0.24;
/// Nothing is harder to look at than a box half as thick as this (m).
const LEAST: f32 = 0.05;

/// Half of what a turned part takes up, square with the world.
fn spread(p: &Part) -> Vec3 {
    let m = glam::Mat3::from_quat(p.rot);
    (m.x_axis.abs() * p.size.x + m.y_axis.abs() * p.size.y + m.z_axis.abs() * p.size.z) / 2.0
}

/// Finds the box of everything in a chunk that can be used. Once, when all of it is there.
pub fn settle(c: &mut Chunk) {
    let corner = c.corner();
    let mut small: Option<Vec<(u32, u32, Vec3, Vec3)>> = None;
    let mut find = |c: &Chunk, at: Vec3, foot: Option<Vec3>| -> Lying {
        let fits = |s: &&Stood| { let size = s.section.half * 2.0; size.cmple(LARGE).all() && s.section.grown(BESIDE).nearest(at).distance(at) < 0.001 };
        let volume = |s: &Stood| s.section.half.max(Vec3::splat(LEAST)).element_product() + s.section.nearest(at).distance(at);
        // A note by a large stone stands in the box of the stone too, and is not the stone: the smallest is it.
        let own = foot.and_then(|f| c.stood.iter().filter(fits).filter(|s| { let d = s.section.nearest(f) - f; (d.x * d.x + d.z * d.z).sqrt() < 0.02 && d.y.abs() < BESIDE }).min_by(|a, b| volume(a).total_cmp(&volume(b))));
        if let Some(s) = own.or_else(|| c.stood.iter().filter(fits).min_by(|a, b| volume(a).total_cmp(&volume(b)))) {
            return Lying { section: Section { half: s.section.half.max(Vec3::splat(LEAST)), ..s.section }, layer: s.layer, parts: (s.from..s.to).collect() };
        }
        // It is a piece of something large: what is right there is it.
        let small = small.get_or_insert_with(|| c.layers.iter().enumerate().flat_map(|(l, layer)| layer.model.parts.iter().enumerate().filter_map(move |(n, p)| { let h = spread(p); (h.max_element() * 2.0 < PIECE).then_some((l as u32, n as u32, p.pos + corner, h)) })).collect());
        let near: Vec<_> = small.iter().filter(|(_, _, p, h)| ((*p - at).abs() - *h).max(Vec3::ZERO).length() < TOUCHES).collect();
        let Some(layer) = near.first().map(|n| n.0) else { return Lying { section: Section::square(at, Vec3::splat(ABOUT)), layer: 0, parts: Vec::new() } };
        let (mut lo, mut hi) = (at - LEAST, at + LEAST);
        for (_, _, p, h) in near.iter().filter(|n| n.0 == layer) { (lo, hi) = (lo.min(*p - *h), hi.max(*p + *h)) }
        Lying { section: Section::square((lo + hi) / 2.0, (hi - lo) / 2.0), layer, parts: near.iter().filter(|n| n.0 == layer).map(|n| n.1).collect() }
    };
    let holds = c.holds.iter().map(|h| find(c, h.at, None)).collect();
    let stations = c.stations.iter().map(|s| find(c, s.1, None)).collect();
    let touches = c.touches.iter().map(|t| match t.what.row().drawn {
        Drawn::Live => Lying { section: own_box(t), layer: 0, parts: Vec::new() },
        _ => {
            let mut l = find(c, t.aim(), Some(t.foot));
            if t.what == Touchy::Sofa {
                // Of a sofa only the half one would sit on.
                let half = l.section.half.x / 2.0;
                let side = (Quat::from_rotation_y(-t.yaw) * (t.foot - l.section.at)).x.signum();
                l.section.at += Quat::from_rotation_y(t.yaw) * Vec3::X * half * side;
                l.section.half.x = half;
                l.parts.clear();
            }
            l
        }
    }).collect();
    let lamps = c.lamps.iter().map(|l| find(c, l.at, None)).collect();
    c.lies = Lies { holds, stations, touches, lamps };
}

/// What begins higher above its foot than this is out of reach: it is used from below (m).
const OVERHEAD: f32 = 4.0;
/// Half of what is looked at instead, about the place where one would lay hands on it (m).
const BELOW: Vec3 = Vec3::new(0.75, 1.0, 0.75);

/// The box of what is drawn by itself, from its own shape.
fn own_box(t: &Touch) -> Section {
    let turn = Quat::from_rotation_y(t.yaw);
    if pivot(t.what)[1] > OVERHEAD { return Section { at: t.foot + Vec3::Y * BELOW.y, turn, half: BELOW } }
    let (lo, hi) = shape(t.what, t.look).bounds().unwrap_or((Vec3::splat(-ABOUT), Vec3::splat(ABOUT)));
    Section { at: t.foot + turn * (Vec3::from(pivot(t.what)) + (lo + hi) / 2.0), turn, half: ((hi - lo) / 2.0).max(Vec3::splat(LEAST)) }
}

// ---- The look ----

/// Radians beside the middle of the view something may be and still be meant: anything, and what lies
/// on the ground, which is seldom looked at straight.
pub const NEAR_MISS: f32 = 0.13;
pub const LOW_MISS: f32 = 0.5;
/// How much a radian beside it counts, and a metre further; and what was looked at a moment ago is let go of only for something
/// that is so much better.
const OFF_COUNTS: f32 = 3.0;
const FAR_COUNTS: f32 = 0.14;
const STICKS: f32 = 0.12;
/// Metres in front of a box in which something hard is still part of what it is of.
const OWN: f32 = 0.09;

/// What might be meant.
#[derive(Clone, Copy, Debug)]
pub struct Meant {
    pub thing: Thing,
    pub section: Section,
    pub look: Look,
    pub worth: f32,
}

/// Collects what might be meant by one look.
pub struct Looks {
    pub eye: Vec3,
    pub dir: Vec3,
    before: Option<Thing>,
    pub all: Vec<Meant>,
}

impl Looks {
    pub fn new(eye: Vec3, dir: Vec3, before: Option<Thing>) -> Self { Self { eye, dir, before, all: Vec::new() } }
    /// One more: its box, from how near, how far beside it one may look, and how much more it matters than others.
    pub fn offer(&mut self, thing: Thing, section: Section, reach: f32, miss: f32, matters: f32) {
        // Most of what there is is nowhere near.
        if self.eye.distance_squared(section.at) > (reach + section.half.length()).powi(2) { return }
        let look = section.looked(self.eye, self.dir);
        if look.far > reach || look.off > miss { return }
        let stays = if self.before == Some(thing) { STICKS } else { 0.0 };
        self.all.push(Meant { thing, section, look, worth: look.off * OFF_COUNTS + look.far * FAR_COUNTS - matters - stays });
    }
}

impl Game {
    /// Whether nothing stands between the eye and where a box is looked at.
    pub fn is_open_to(&self, eye: Vec3, m: &Meant) -> bool {
        let d = m.look.at - eye;
        let far = d.length();
        if far < OWN { return true }
        let dir = d / far;
        // A part of a car is on a side of it: from the other side it is not seen.
        let own_car = match m.thing { Thing::Car(id, _) | Thing::Hood(id) | Thing::Boot(id) | Thing::Cap(id) => Some(id), _ => None };
        if own_car.is_none() && !matches!(m.thing, Thing::Drop(_)) && self.cars.iter().any(|c| c.at.distance(eye) < far + CAR_LONG && c.whole().hit(eye, dir).is_some_and(|h| h > 0.05 && h < far - OWN)) { return false }
        match self.places.ray(eye, dir, far - 0.01) {
            None => true,
            Some(Struck { far: hit, .. }) => { let p = eye + dir * hit; m.section.nearest(p).distance(p) < OWN }
        }
    }
    /// The box of something in the land that has a number.
    pub fn lies_there(&self, c: IVec2, of: impl Fn(&Lies) -> Option<&Lying>) -> Option<&Lying> { self.places.made.get(&c).and_then(|k| of(&k.lies)) }
    /// The box of something to touch, where it is now: it may have rolled.
    pub fn touch_box(&self, s: Spot, t: &Touch) -> Section {
        let b = self.lies_there(s.0, |l| l.touches.get(usize::from(s.1))).map_or_else(|| Section::square(t.aim(), Vec3::splat(ABOUT)), |l| l.section);
        Section { at: b.at + self.touches.get(&s).map_or(Vec3::ZERO, |s| s.off), ..b }
    }
}
/// No part of a car is further from its middle (m).
const CAR_LONG: f32 = 4.5;
/// The box about a place of which nothing more is known.
pub fn about(at: Vec3) -> Section { Section::square(at, Vec3::splat(ABOUT)) }

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [CarKind; 5] = [CarKind::Hatch, CarKind::Pickup, CarKind::Van, CarKind::Truck, CarKind::Bike];

    #[test]
    fn a_look_hits_a_box_or_goes_by_it() {
        let s = Section::new(Vec3::new(0.0, 1.0, -3.0), Quat::from_rotation_y(0.4), Vec3::new(0.5, 0.5, 0.1));
        let eye = Vec3::Y;
        let l = s.looked(eye, Vec3::NEG_Z);
        assert!(l.off == 0.0 && (l.far - 2.9).abs() < 0.05, "{l:?}");
        let by = s.looked(eye, Vec3::new(0.5, 0.0, -1.0).normalize());
        assert!(by.off > 0.1 && by.off < 0.4, "{by:?}");
        assert!(s.looked(eye, Vec3::Z).off > 1.5);
    }

    /// Every seat has a door of its own and every car one of each other part; none lies in another.
    #[test]
    fn a_car_has_one_box_for_each_thing_and_no_more() {
        for kind in KINDS {
            let all = car_parts(kind);
            let seats = kind.facts().seats.len();
            assert_eq!(all.len(), seats + 3, "{kind:?}");
            for n in 0..seats { assert_eq!(all.iter().filter(|p| p.0 == CarPart::Door(n as u8)).count(), 1) }
            for (i, (a, s)) in all.iter().enumerate() {
                for (b, o) in &all[i + 1..] {
                    let apart = ((s.at - o.at).abs() - s.half - o.half).max_element();
                    assert!(apart > -0.03 || kind == CarKind::Bike && apart > -0.12, "{kind:?}: {a:?} and {b:?}: {apart}");
                }
            }
        }
    }
}
