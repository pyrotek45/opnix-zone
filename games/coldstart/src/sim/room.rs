//! Room for everybody: nobody comes into the world inside somebody else, a wall or a car, and whoever
//! gets too near to another gives way.

use super::{
    body::{TALL, WIDE, push_from, xz},
    car::Car,
    foe::{Foe, Mood},
    game::{Game, STEP},
};
use crate::data::foes::{Habit, Kind};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::TAU;

/// Metres round a place that are looked at for a free spot, how far those are apart, and in how many directions.
const LOOKS: f32 = 6.0;
const LOOKS_EVERY: f32 = 0.5;
const WAYS: usize = 12;
/// Metres the ground may be higher or lower there.
const RISE: f32 = 1.2;
/// How wide somebody who lives here is (m), and what one keeps from a player when one comes.
const FOLK_WIDE: f32 = 0.35;
const FROM_PLAYERS: f32 = 0.6;
/// The share of how wide two are that stays free between their middles: shoulders may touch.
const SHOULDERS: f32 = 0.9;
/// Metres one gives way in a step at the most.
const GIVES_WAY: f32 = 0.12;
/// Metres a step from which on it counts that one cannot give way, and seconds until something is done about it.
const PRESSED: f32 = 0.05;
const PRESSED_FOR: f32 = 0.6;
/// Metres somebody who is squeezed steps away at the most.
const STEPS_OUT: f32 = 3.0;
/// No wall is asked for more room than this (m): great ones are drawn wider than they walk.
const BODY_WIDE: f32 = 0.45;
const BODY_TALL: f32 = 1.95;
/// Metres a shoulder may be over the side of a car, how much is left of the narrow ones, how wide those are that step
/// over cars, and how near a car has to be to be looked at.
const LEANS_IN: f32 = 0.2;
const LEANS_LEAST: f32 = 0.08;
/// So near to a car one does not stand in it yet (m).
const TOUCHES: f32 = 0.02;
const GREAT_WIDE: f32 = 0.8;
const CAR_NEAR: f32 = 9.0;
/// Steps between two looks at whether somebody is in a wall, the share of them that has to be in it, and metres one
/// is put aside at the most.
const WALLS_EVERY: u64 = 12;
const DEEP_IN: f32 = 0.5;
const OUT_OF_WALLS: f32 = 3.0;
/// Metres that are left free beside it.
const CLEAR: f32 = 0.05;

/// Metres somebody who comes to another stands from them, and metres two who play go apart in a step at the
/// most: more than one walks, or two who want to the same place would stand in each other.
const BESIDE: f32 = 0.9;
const STEPS_ASIDE: f32 = 0.09;

impl Foe {
    /// It takes up room where others stand.
    fn is_solid(&self) -> bool {
        self.alive() && self.rides.is_none()
    }
    /// So tall on its three legs that the others go under it.
    fn is_over(&self) -> bool {
        self.kind.strides()
    }
    /// It stands on top of one there, or that one on it.
    fn level_with(&self, y: f32, tall: f32) -> bool {
        self.at.y < y + tall && y < self.at.y + self.kind.facts().tall
    }
}

/// How far apart two have to be.
fn between(a: &Foe, b: &Foe) -> f32 {
    (a.kind.facts().wide + b.kind.facts().wide) * SHOULDERS
}

impl Game {
    /// Whether one of a kind could stand there and touch nobody.
    pub fn has_place(&self, kind: Kind, at: Vec3) -> bool {
        let f = kind.facts();
        let (wide, tall) = (f.wide.min(BODY_WIDE), f.tall.min(BODY_TALL));
        let free = || self.places.blocked(at + Vec3::Y * 0.05, wide, tall - 0.05).is_none();
        if kind.strides() { return free() }
        let near = |p: Vec3, r: f32, up: f32| xz(p - at).length() < r && at.y < p.y + up && p.y < at.y + f.tall;
        !self.foes.iter().any(|o| o.is_solid() && near(o.at, (o.kind.facts().wide + f.wide) * SHOULDERS, o.kind.facts().tall))
            && !self.everybody().any(|p| near(p, f.wide + FROM_PLAYERS, 1.8))
            && !self.places.at(at).is_some_and(|k| k.people.iter().any(|p| near(p.at, f.wide + FOLK_WIDE, 1.8)))
            && !self.cars.iter().any(|c| { let mut to = at; push_from(c, &mut to, tall, wide).is_some() || to != at })
            // What takes longest comes last.
            && free()
    }

    /// Puts the hero beside whoever stands there, and not into them, a wall or the next room.
    pub fn comes_beside(&mut self, whom: Vec3) {
        self.need_land(whom);
        let rings = (LOOKS / LOOKS_EVERY) as usize;
        let to = (0..rings).flat_map(|r| (0..WAYS).map(move |w| Vec2::from_angle(w as f32 * TAU / WAYS as f32) * (BESIDE + r as f32 * LOOKS_EVERY)))
            .map(|o| { let p = whom + Vec3::new(o.x, 0.4, o.y); Vec3::new(p.x, self.places.support(p, WIDE, 0.6), p.z) })
            .find(|p| (p.y - whom.y).abs() < RISE && self.places.blocked(*p + Vec3::Y * CLEAR, WIDE, TALL - CLEAR).is_none() && self.places.sees(whom + Vec3::Y, *p + Vec3::Y) && self.beside_cars(*p, WIDE, TALL).is_none());
        self.move_to(to.unwrap_or(whom));
    }

    /// Two who play do not stand in each other: each of them goes a little aside, on their own machine. Whoever is down
    /// can be stepped over, and whoever helps is where that is done.
    pub(super) fn mates_apart(&mut self) {
        let h = &self.hero;
        if h.seat.is_some() || h.down.is_some() || h.resting || h.sits() || self.fiddle.is_some() || self.helper(self.me).is_some() { return }
        let mut by = Vec2::ZERO;
        for m in self.mates.iter().filter(|m| !m.down && m.pose.seat.is_none() && !m.pose.resting && (m.at.y - h.at.y).abs() < TALL) {
            let (d, want) = (xz(h.at - m.at), WIDE * 2.0 * SHOULDERS);
            let gap = want - d.length();
            // In the very same place each has a way of their own.
            if gap > 0.0 { by += d.try_normalize().unwrap_or_else(|| Vec2::from_angle(f32::from(self.me) * 2.4)) * gap * 0.5 }
        }
        if by.length_squared() < 1e-8 { return }
        self.hero.at = self.places.walk(h.at, by.clamp_length_max(STEPS_ASIDE), WIDE, if h.crouch { TALL * 0.6 } else { TALL }, 0.3).0;
    }

    /// The place nearest to this one where one of a kind has room; this one, when there is none.
    pub(super) fn place_near(&self, kind: Kind, at: Vec3) -> Vec3 {
        self.place_within(kind, at, LOOKS)
    }
    fn place_within(&self, kind: Kind, at: Vec3, far: f32) -> Vec3 {
        if self.has_place(kind, at) { return at }
        let aloft = kind.aloft() > 0.0;
        for ring in 1..=(far / LOOKS_EVERY) as usize {
            for way in 0..WAYS {
                let (s, k) = ((way as f32 + 0.5 * (ring % 2) as f32) * TAU / WAYS as f32).sin_cos();
                let p = at + Vec3::new(s, 0.0, k) * ring as f32 * LOOKS_EVERY;
                let p = if aloft { p } else { Vec3::new(p.x, self.places.support(p + Vec3::Y * 0.4, 0.3, 0.6), p.z) };
                // On the same floor, on this side of the wall.
                if (p.y - at.y).abs() < RISE && self.has_place(kind, p) && self.places.sees(at + Vec3::Y, p + Vec3::Y) { return p }
            }
        }
        at
    }

    /// Whoever stands in another gives way, and so does whoever stands in a player or in somebody who lives here.
    pub(super) fn keeps_apart(&mut self) {
        let mut by = vec![Vec2::ZERO; self.foes.len()];
        // Those who may not be seen to move, and those nothing moves.
        let stays: Vec<bool> = self.foes.iter().map(|f| f.stands_fast() || f.climbs() || f.kind.has(Habit::Shy) && self.witnessed(f.at)).collect();
        for i in 0..self.foes.len() {
            let a = &self.foes[i];
            if !a.is_solid() { continue }
            for j in i + 1..self.foes.len() {
                let b = &self.foes[j];
                if !b.is_solid() || a.is_over() != b.is_over() { continue }
                let (d, want) = (xz(a.at - b.at), between(a, b));
                if d.x.abs() > want || d.y.abs() > want || !a.level_with(b.at.y, b.kind.facts().tall) { continue }
                let gap = want - d.length();
                if gap <= 0.0 { continue }
                // Two in the very same place part each in a way of its own.
                let way = d.try_normalize().unwrap_or_else(|| Vec2::from_angle(a.id as f32 * 2.4 + b.id as f32));
                let (x, y) = match (stays[i], stays[j]) { (true, false) => (0.0, 1.0), (false, true) => (1.0, 0.0), _ => (0.5, 0.5) };
                by[i] += way * gap * x;
                by[j] -= way * gap * y;
            }
            // Whoever strikes comes as near as that takes.
            if a.mood != Mood::Act && !stays[i] && !a.is_over() {
                let mut from = |p: Vec3, wide: f32| {
                    let (d, want) = (xz(a.at - p), (a.kind.facts().wide + wide) * SHOULDERS);
                    let gap = want - d.length();
                    if gap > 0.0 && a.level_with(p.y, 1.8) { by[i] += d.try_normalize().unwrap_or_else(|| Vec2::from_angle(a.id as f32 * 2.4)) * gap }
                };
                if self.hero.seat.is_none() { from(self.hero.at, WIDE) }
                for m in self.mates.iter().filter(|m| m.pose.seat.is_none()) { from(m.at, WIDE) }
                if let Some(k) = self.places.at(a.at) { for p in &k.people { from(p.at, FOLK_WIDE) } }
            }
        }
        let mut squeezed = Vec::new();
        for (f, by) in self.foes.iter_mut().zip(by) {
            if by.length_squared() < 1e-8 { f.mind.pressed = 0.0; continue }
            let facts = f.kind.facts();
            let by = by.clamp_length_max(GIVES_WAY);
            let (wide, tall) = (facts.wide.min(BODY_WIDE), facts.tall.min(BODY_TALL));
            // Mostly there is nothing in the way, and then nothing has to be worked out: a crowd does this in every step.
            let goes = |by: Vec2| {
                let to = f.at + Vec3::new(by.x, 0.0, by.y);
                if self.places.blocked(to + Vec3::Y * CLEAR, wide, tall - CLEAR).is_none() { to } else { self.places.walk(f.at, by, wide, tall, if f.kind.aloft() > 0.0 { 0.3 } else { 0.5 }).0 }
            };
            let to = goes(by);
            // Against a wall: along it, one way or the other.
            let along = if xz(to - f.at).length() < by.length() * 0.3 { [by.perp(), -by.perp()].into_iter().map(goes).max_by(|a, b| a.distance(f.at).total_cmp(&b.distance(f.at))) } else { None };
            let to = along.unwrap_or(to);
            f.mind.pressed = if by.length() > PRESSED && xz(to - f.at).length() < by.length() * 0.5 { f.mind.pressed + STEP } else { (f.mind.pressed - STEP).max(0.0) };
            f.at = to;
            if f.mind.pressed > PRESSED_FOR { squeezed.push(f.id) }
        }
        // In a doorway neither can give way: then one of them steps out to where there is room.
        for id in squeezed.into_iter().take(1) {
            let Some(n) = self.foes.iter().position(|f| f.id == id) else { continue };
            let to = self.place_within(self.foes[n].kind, self.foes[n].at, STEPS_OUT);
            (self.foes[n].at, self.foes[n].mind.pressed) = (to, 0.0);
        }
        self.out_of_cars(None);
    }

    /// The nearest place that is neither in a wall nor in a car, on this side of the wall if there is one.
    fn free_of_all(&self, at: Vec3, wide: f32, tall: f32) -> Option<Vec3> {
        let mut second = None;
        let round = self.places.around(at, OUT_OF_WALLS + wide);
        for ring in 0..=(OUT_OF_WALLS / LOOKS_EVERY) as usize {
            for way in 0..if ring == 0 { 1 } else { WAYS } {
                let o = Vec2::from_angle(way as f32 * TAU / WAYS as f32) * ring as f32 * LOOKS_EVERY;
                let p = at + Vec3::new(o.x, 0.4, o.y);
                let p = Vec3::new(p.x, round.support(p, wide, 0.6), p.z);
                let in_car = |c: &Car| { let mut to = p; push_from(c, &mut to, tall, wide); to != p };
                if (p.y - at.y).abs() > RISE || round.blocked(p + Vec3::Y * CLEAR, wide, tall - CLEAR) || self.cars.iter().any(in_car) { continue }
                if round.sees(at + Vec3::Y, p + Vec3::Y) { return Some(p) }
                second = second.or(Some(p));
            }
        }
        second
    }

    /// Nobody stays in a wall, however they came there: pushed by a car, out of its door, or from a stair.
    pub(super) fn out_of_walls(&mut self) {
        for n in 0..self.foes.len() {
            let f = &self.foes[n];
            let facts = f.kind.facts();
            if !(self.steps + u64::from(f.id)).is_multiple_of(WALLS_EVERY) || !f.is_solid() || f.climbs() || facts.wide >= GREAT_WIDE { continue }
            let (wide, tall) = (facts.wide.min(BODY_WIDE), facts.tall.min(BODY_TALL));
            // Somebody on stilts is in a wall with what is up there as well.
            let in_wall = |tall: f32| self.places.blocked(f.at + Vec3::Y * tall * 0.35, facts.wide * DEEP_IN, tall * 0.3).is_some();
            let high = in_wall(facts.tall);
            if !high && !in_wall(tall) { continue }
            if let Some(to) = (if high { self.free_of_all(f.at, wide, facts.tall) } else { None }).or_else(|| self.free_of_all(f.at, wide, tall)) { self.foes[n].at = to }
        }
    }

    /// Where there is room for a body beside the car it is in, as near as can be: not in a wall, nor in the next car.
    pub(super) fn beside_cars(&self, at: Vec3, wide: f32, tall: f32) -> Option<Vec3> {
        let near = |c: &&Car| (c.at - at).length_squared() < CAR_NEAR * CAR_NEAR;
        let inside = |p: Vec3| self.cars.iter().filter(near).any(|c| { let mut to = p; push_from(c, &mut to, tall, wide); to != p });
        let c = self.cars.iter().filter(near).find(|c| { let mut to = at; push_from(c, &mut to, tall, wide); to != at })?;
        let (h, to) = (c.half() + Vec3::new(wide, 0.0, wide) + Vec3::new(CLEAR, 0.0, CLEAR), Quat::from_rotation_y(-c.yaw) * (at - c.at));
        let (x, z) = (to.x.clamp(-h.x, h.x), to.z.clamp(-h.z, h.z));
        let mut all = vec![];
        for s in [-1.0, 1.0] { all.extend([(s * h.x, z), (x, s * h.z), (s * h.x, h.z), (s * h.x, -h.z), (s * h.x, 0.0)]) }
        all.iter().map(|(x, z)| { let p = c.at + Quat::from_rotation_y(c.yaw) * Vec3::new(*x, 0.0, *z); Vec3::new(p.x, self.places.support(p.with_y(at.y) + Vec3::Y * 0.4, wide, 0.5), p.z) })
            .filter(|p| (p.y - at.y).abs() < RISE * 2.0 && self.places.blocked(*p + Vec3::Y * 0.05, wide, tall - 0.05).is_none() && !inside(*p))
            .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
    }

    /// Nobody stands in a car, whatever they are doing and whichever of the two came there: they are beside it.
    /// `only` one of the cars, or all of them.
    pub(super) fn out_of_cars(&mut self, only: Option<u32>) {
        for n in 0..self.foes.len() {
            let f = &self.foes[n];
            let facts = f.kind.facts();
            // The great ones step over them, and stop one that is driven.
            if !f.is_solid() || f.climbs() || facts.wide >= GREAT_WIDE { continue }
            let (at, wide, tall) = (f.at, (facts.wide.min(BODY_WIDE) - LEANS_IN).max(LEANS_LEAST), facts.tall.min(BODY_TALL));
            let mut to = at;
            for c in self.cars.iter().filter(|c| only.is_none_or(|o| o == c.id) && (c.at - at).length_squared() < CAR_NEAR * CAR_NEAR) { push_from(c, &mut to, tall, wide); }
            if to == at { continue }
            // Between a car and a wall there is no room, nor between two cars that each push toward the other: on another side then.
            let pinned = self.cars.iter().any(|c| { let mut p = to; push_from(c, &mut p, tall, wide - TOUCHES); p != to });
            if pinned || self.places.blocked(to + Vec3::Y * 0.05, wide, tall - 0.05).is_some() { to = self.beside_cars(at, wide, tall).or_else(|| self.free_of_all(at, facts.wide.min(BODY_WIDE), tall)).unwrap_or(to) }
            self.foes[n].at = to;
        }
    }
}
