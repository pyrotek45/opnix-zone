//! What guardians do before everybody: the leap, the rain, the rings, the spokes, the slices
//! and the beams; and the
//! marks on the floor that say where it is about to come down.
//!
//! Every feat is the same each time it is seen. A circle says how long there is to be out of it;
//! a ring runs, and is dodged through. Neither can be blocked, and a pillar is something to
//! stand behind.

use super::{
    foe::{Foe, State},
    game::{Fx, Game, Snd},
    hero::WIDE,
    map::ahead,
};
use crate::data::{
    arms::Element,
    foes::Kind,
    lords::{self, Feat},
};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// How near somebody has to be before a guardian does any of this for them, in metres.
pub(super) const SEEN_FROM: f32 = 15.0;

/// How fast a ring runs out, in metres a second, and how much of it there is to be hit by.
pub const RING_PACE: f32 = 8.5;
const RING_THICK: f32 = 0.45;
/// Seconds a mark is still there after it has come down, to be seen.
pub const LINGERS: f32 = 0.5;

/// The leap: seconds until it is off the floor, in the air, and between two of them; when in the
/// air it settles on where; and how wide it comes down.
const CROUCH: f32 = 0.75;
const ALOFT: f32 = 1.55;
const BETWEEN_FALLS: f32 = 0.65;
const PICKS_AT: f32 = 0.45;
const CRASH: f32 = 3.5;
/// How near it nobody is left standing when it has come down, in metres, and how fast they go.
const CLEAR_OF_IT: f32 = 1.5;
const THROWN: f32 = 7.0;
/// How high it goes, in metres: out of the light.
const OUT_OF_SIGHT: f32 = 16.0;
/// How far the ring of a crash runs.
const CRASH_RING: f32 = 9.0;

/// The rain: seconds until the first of it, between one fall and the next, how many in the first
/// part of a fight and how many more with each change; how long each is marked for, and how wide.
const RAIN_FROM: f32 = 1.0;
const RAIN_EVERY: f32 = 0.45;
const RAIN: usize = 5;
const MORE_RAIN: usize = 2;
const DROP_MARKED: f32 = 1.0;
const DROP: f32 = 2.1;
/// How many fall about the room beside those that are meant for somebody.
const STRAY: usize = 2;

/// The rings: seconds until the first, between them, how many, and how far each runs.
const RINGS_FROM: f32 = 0.95;
const RINGS_EVERY: f32 = 1.0;
const RINGS: usize = 2;
const RING_REACH: f32 = 15.0;

/// The spokes: seconds until the first, between one set and the next, how many sets and how many
/// lines in each; how far apart the circles of a line are, how many, how wide, how long they are
/// marked for and how much later each is than the last.
const SPOKES_FROM: f32 = 0.9;
const SPOKES_EVERY: f32 = 1.15;
const SETS: usize = 2;
const LINES: usize = 5;
const STEP_OUT: f32 = 2.2;
const STEPS_OUT: usize = 6;
const STEP_WIDE: f32 = 1.25;
const STEP_MARKED: f32 = 0.95;
const STEP_LATER: f32 = 0.11;

/// The slices: seconds until the first set, between one and the next, how many sets; how many are
/// lit at once with as many dark between them, how far they reach and how long they are marked.
const SLICES_FROM: f32 = 0.8;
const SLICES_EVERY: f32 = 1.75;
const SLICE_SETS: usize = 2;
const SLICES: usize = 5;
const SLICE_REACH: f32 = 16.0;
const SLICE_MARKED: f32 = 1.5;

/// The beams: seconds until they are seen, and from then until they move; how fast they go round,
/// in radians a second, for how long, how far they reach and how thick they are to half.
const BEAMS_FROM: f32 = 0.7;
pub const BEAM_WAITS: f32 = 1.0;
const BEAM_TURNS: f32 = 0.95;
const BEAM_LASTS: f32 = 3.7;
const BEAM_REACH: f32 = 20.0;
const BEAM_THICK: f32 = 0.35;

/// In the last of a fight the roof comes down on them, whatever else it is doing: seconds between
/// one fall and the next, and how long each is marked for.
const STORM_EVERY: f32 = 4.6;
const STORM_MARKED: f32 = 1.15;

/// Seconds from the last of it until it is over.
const SETTLES: f32 = 0.45;

/// The share of a plain blow of its owner each of them takes.
const CRASH_HARM: f32 = 1.25;
const RING_HARM: f32 = 0.75;
const DROP_HARM: f32 = 0.9;
const SPOKE_HARM: f32 = 0.85;
const SLICE_HARM: f32 = 1.0;
const BEAM_HARM: f32 = 0.85;
const STORM_HARM: f32 = 0.6;

/// How a mark on the floor becomes a blow.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    /// It comes down on all of this, so many seconds after it was marked.
    Circle { radius: f32, wait: f32 },
    /// It runs out from here as far as this.
    Ring { reach: f32 },
    /// It comes down on a slice of the floor: which way its middle lies, and how far to each side
    /// of that it goes, as angles.
    Slice { way: f32, half: f32, reach: f32, wait: f32 },
    /// It stands for [`BEAM_WAITS`], and then goes round: so many radians a second, so long.
    Beam { way: f32, turns: f32, reach: f32, lasts: f32 },
}

/// The smallest turn from one angle to another.
fn between(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// A place that is about to be struck.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peril {
    /// 0 until it is told of to somebody far off.
    pub id: u32,
    pub at: Vec2,
    pub shape: Shape,
    /// Seconds since it was marked.
    pub t: f32,
    pub harm: f32,
    pub element: Element,
    /// Whose it is: it is drawn in their light.
    pub kind: Kind,
    /// Which delvers have been through it already, a bit for each.
    pub got: u8,
}

impl Peril {
    /// How far out the front of a ring is.
    pub fn front(&self) -> f32 {
        self.t * RING_PACE
    }

    /// Seconds until it would strike somebody who stays there, if it would.
    pub fn strikes_in(&self, at: Vec2) -> Option<f32> {
        let far = at.distance(self.at);
        match self.shape {
            Shape::Circle { radius, wait } => (far < radius + WIDE && self.t < wait).then_some(wait - self.t),
            Shape::Ring { reach } => (far < reach && self.front() < far).then(|| (far - self.front()) / RING_PACE),
            Shape::Slice { wait, .. } => (self.t < wait && self.lies_in(at)).then_some(wait - self.t),
            Shape::Beam { turns, reach, lasts, .. } => {
                let ahead = (between(self.beam_at(self.t), (at - self.at).to_angle()) * turns.signum()).rem_euclid(std::f32::consts::TAU);
                let left = (BEAM_WAITS - self.t).max(0.0) + ahead / turns.abs();
                (far < reach && self.t + left < BEAM_WAITS + lasts).then_some(left)
            }
        }
    }

    /// Which way a beam points, so many seconds in.
    pub fn beam_at(&self, t: f32) -> f32 {
        if let Shape::Beam { way, turns, lasts, .. } = self.shape { way + turns * (t - BEAM_WAITS).clamp(0.0, lasts) } else { 0.0 }
    }

    /// Whether a slice of the floor has that place in it.
    fn lies_in(&self, at: Vec2) -> bool {
        let Shape::Slice { way, half, reach, .. } = self.shape else { return false };
        let to = at - self.at;
        let off = between(way, to.to_angle()).abs();
        // At its very point there is nowhere to stand but in it: that is the guardian's own place.
        to.length() < reach && off < half
    }

    /// The nearest way out of what is marked, if it is a thing one walks out of.
    pub fn way_out(&self, at: Vec2) -> Option<Vec2> {
        let to = at - self.at;
        match self.shape {
            Shape::Circle { .. } => Some(to.normalize_or(Vec2::X)),
            Shape::Slice { way, .. } => Some(to.perp().normalize_or(Vec2::X) * between(way, to.to_angle()).signum()),
            Shape::Ring { .. } | Shape::Beam { .. } => None,
        }
    }

    fn over(&self) -> bool {
        match self.shape {
            Shape::Circle { wait, .. } | Shape::Slice { wait, .. } => self.t > wait + LINGERS,
            Shape::Beam { lasts, .. } => self.t > BEAM_WAITS + lasts,
            Shape::Ring { reach } => self.front() > reach + RING_THICK,
        }
    }

    /// Whether it comes to a delver there in the step that has just been taken, from `was`.
    fn strikes(&self, was: f32, at: Vec2) -> bool {
        let far = at.distance(self.at);
        match self.shape {
            Shape::Circle { radius, wait } => (was..self.t).contains(&wait) && far < radius + WIDE * 0.5,
            Shape::Ring { reach } => far < reach && far < self.front() + WIDE * 0.5 && far > was * RING_PACE - RING_THICK,
            Shape::Slice { wait, .. } => (was..self.t).contains(&wait) && self.lies_in(at),
            Shape::Beam { reach, lasts, .. } => {
                let to = at - self.at;
                let way = Vec2::from_angle(self.beam_at(self.t));
                self.t > BEAM_WAITS && self.t < BEAM_WAITS + lasts && far < reach && to.dot(way) > 0.0 && to.perp_dot(way).abs() < BEAM_THICK + WIDE * 0.5
            }
        }
    }
}

/// How many times a feat does what it does, in this part of a fight.
fn times(feat: Feat, part: usize) -> usize {
    match feat {
        Feat::Fall => 1 + part,
        Feat::Rain => RAIN + MORE_RAIN * part,
        Feat::Rings => RINGS + part,
        Feat::Spokes => SETS + part.min(1),
        Feat::Slices => SLICE_SETS + part.min(1),
        Feat::Beams => 1,
    }
}

/// Seconds in at which it does it for the first time, and between that and the next.
fn beat(feat: Feat) -> (f32, f32) {
    match feat {
        Feat::Fall => (CROUCH, ALOFT + BETWEEN_FALLS),
        Feat::Rain => (RAIN_FROM, RAIN_EVERY),
        Feat::Rings => (RINGS_FROM, RINGS_EVERY),
        Feat::Spokes => (SPOKES_FROM, SPOKES_EVERY),
        Feat::Slices => (SLICES_FROM, SLICES_EVERY),
        Feat::Beams => (BEAMS_FROM, BEAM_WAITS + BEAM_LASTS),
    }
}

/// How long all of it takes.
pub fn length(feat: Feat, part: usize) -> f32 {
    let (first, every) = beat(feat);
    first + every * (times(feat, part) - 1) as f32 + SETTLES + match feat {
        Feat::Fall => ALOFT,
        Feat::Slices => SLICE_MARKED,
        Feat::Beams => BEAM_WAITS + BEAM_LASTS,
        _ => 0.0,
    }
}

/// Where in a feat it is: how many times it has done what it does, and how far it is from the
/// last to the next, 0 to 1.
pub fn beats(feat: Feat, part: usize, t: f32) -> (usize, f32) {
    let (first, every) = beat(feat);
    if t < first {
        return (0, t / first);
    }
    let n = ((t - first) / every).floor();
    ((n as usize + 1).min(times(feat, part)), ((t - first) / every - n).clamp(0.0, 1.0))
}

impl Foe {
    /// Seconds it has been in the air, and how many in all, if it is.
    fn flight(&self) -> Option<f32> {
        let State::Feat { feat: Feat::Fall, t, .. } = self.state else { return None };
        let (first, every) = beat(Feat::Fall);
        let into = (t - first).rem_euclid(every);
        (t >= first && into < ALOFT && t < first + every * times(Feat::Fall, self.part) as f32).then_some(into)
    }

    /// Whether it has gone up out of reach.
    pub fn airborne(&self) -> bool {
        self.flight().is_some()
    }

    /// Metres it is over the floor: up at once, and down faster.
    pub fn aloft(&self) -> f32 {
        const UP: f32 = 0.40;
        const DOWN: f32 = 0.22;
        self.flight().map_or(0.0, |t| {
            let (up, down) = ((t / UP).min(1.0), ((ALOFT - t) / DOWN).min(1.0));
            OUT_OF_SIGHT * (1.0 - (1.0 - up).powi(2)).min(down)
        })
    }
}

impl Game {
    /// A guardian begins its next feat.
    pub(super) fn begin_feat(&mut self, i: usize) {
        let foe = &mut self.foes[i];
        let Some(e) = lords::entrance(foe.kind) else { return foe.feat_wait = lords::FEAT_EVERY[0] };
        let feat = e.feat(foe.part, foe.feats);
        self.show_feat(i, feat);
    }

    /// It does this one, now.
    pub fn show_feat(&mut self, i: usize, feat: Feat) {
        let foe = &mut self.foes[i];
        foe.feats += 1;
        foe.feat_wait = lords::FEAT_EVERY[foe.part.min(2)] + length(feat, foe.part);
        foe.pace = Vec2::ZERO;
        foe.state = State::Feat { feat, t: 0.0, long: length(feat, foe.part) };
        let at = foe.at;
        self.sound_at(Snd::Gather, at);
    }

    pub(super) fn feat_step(&mut self, i: usize, feat: Feat, (was, t, long): (f32, f32, f32)) {
        let hero = self.body.at;
        let foe = &mut self.foes[i];
        foe.state = State::Feat { feat, t, long };
        foe.pace = Vec2::ZERO;
        let (at, part) = (foe.at, foe.part);
        if !foe.airborne() && !matches!(feat, Feat::Beams) {
            foe.yaw = super::map::toward(hero - at);
        }
        let (first, every) = beat(feat);
        for n in 0..times(feat, part) {
            let when = first + every * n as f32;
            let now = |more: f32| (was..t).contains(&(when + more));
            match feat {
                Feat::Fall => {
                    if now(0.0) {
                        self.sound_at(Snd::BigSwing, at);
                        self.fx.push(Fx::Wave { at, radius: 3.0, element: Element::None });
                        self.fx.push(Fx::Chips { at, high: 0.2, element: Element::None, many: 30, from: Vec2::ZERO });
                        self.quake(at, 0.7);
                    }
                    if now(PICKS_AT) {
                        // It is over them before they know it, and stays where it said it would be.
                        let wide = self.foes[i].wide().min(1.2);
                        let to = self.floor.slide(hero, wide, false);
                        self.foes[i].at = to;
                        self.mark(i, to, Shape::Circle { radius: CRASH, wait: ALOFT - PICKS_AT }, CRASH_HARM);
                    }
                    if now(ALOFT) {
                        let at = self.foes[i].at;
                        self.throws_back(at, self.foes[i].wide() + CLEAR_OF_IT);
                        self.mark(i, at, Shape::Ring { reach: CRASH_RING }, RING_HARM);
                        self.sound_at(Snd::Crash, at);
                        self.quake(at, 1.3);
                    }
                }
                Feat::Rain if now(0.0) => {
                    let under: Vec<Vec2> = self.bodies().filter(|(_, _, up)| *up).map(|(_, b, _)| b.at).collect();
                    // The rest walk about it in a spiral that never changes.
                    let stray = (0..STRAY).map(|k| {
                        let step = (n * STRAY + k) as f32;
                        at + Vec2::from_angle(step * 2.4) * (3.0 + (step * 1.7) % 7.0)
                    });
                    for to in under.into_iter().chain(stray).collect::<Vec<_>>() {
                        if self.floor.tile_at(to).walks() {
                            self.mark(i, to, Shape::Circle { radius: DROP, wait: DROP_MARKED }, DROP_HARM);
                        }
                    }
                }
                Feat::Rings if now(0.0) => {
                    self.mark(i, at, Shape::Ring { reach: RING_REACH }, RING_HARM);
                    self.sound_at(Snd::Crash, at);
                    self.quake(at, 0.8);
                }
                Feat::Spokes if now(0.0) => {
                    let lines = LINES + part;
                    // The first at whoever it is looking at, the next between those.
                    let aim = ahead(self.foes[i].yaw).to_angle() + if n % 2 == 1 { std::f32::consts::PI / lines as f32 } else { 0.0 };
                    for line in 0..lines {
                        let way = Vec2::from_angle(aim + line as f32 * std::f32::consts::TAU / lines as f32);
                        for k in 0..STEPS_OUT {
                            let to = at + way * STEP_OUT * (k + 1) as f32;
                            if !self.floor.sees(at, to) || !self.floor.tile_at(to).walks() {
                                break;
                            }
                            self.mark(i, to, Shape::Circle { radius: STEP_WIDE, wait: STEP_MARKED + STEP_LATER * k as f32 }, SPOKE_HARM);
                        }
                    }
                    self.sound_at(Snd::Slam, at);
                    self.quake(at, 0.5);
                }
                Feat::Slices => {
                    if now(0.0) {
                        let each = std::f32::consts::PI / SLICES as f32;
                        // First the one somebody stands in; the next between those.
                        let aim = ahead(self.foes[i].yaw).to_angle();
                        let aim = if n == 0 { aim } else { self.perils.iter().find_map(|p| if let Shape::Slice { way, .. } = p.shape { Some(way + each) } else { None }).unwrap_or(aim) };
                        for k in 0..SLICES {
                            let way = aim + k as f32 * each * 2.0;
                            self.mark(i, at, Shape::Slice { way, half: each * 0.5, reach: SLICE_REACH, wait: SLICE_MARKED }, SLICE_HARM);
                        }
                        self.sound_at(Snd::Gather, at);
                    }
                    if now(SLICE_MARKED) {
                        self.sound_at(Snd::Crash, at);
                        self.quake(at, 1.0);
                    }
                }
                Feat::Beams => {
                    if now(0.0) {
                        let many = 1 + part;
                        // Away from whoever it looks at first, so that there is time to see them.
                        let round = if self.foes[i].feats.is_multiple_of(2) { BEAM_TURNS } else { -BEAM_TURNS };
                        let aim = ahead(self.foes[i].yaw).to_angle() - round.signum() * 1.2;
                        for k in 0..many {
                            let way = aim - round.signum() * k as f32 * std::f32::consts::TAU / many as f32;
                            self.mark(i, at, Shape::Beam { way, turns: round, reach: BEAM_REACH, lasts: BEAM_LASTS }, BEAM_HARM);
                        }
                        self.sound_at(Snd::Gather, at);
                    }
                    if now(BEAM_WAITS) {
                        self.sound_at(Snd::Crash, at);
                        self.quake(at, 0.7);
                    }
                }
                _ => {}
            }
        }
        if t >= long {
            self.foes[i].state = State::Rest { t: lords::SPENT };
        }
    }

    /// The last of a fight: whatever else it is at, the roof does not hold.
    pub(super) fn storm_step(&mut self, i: usize, dt: f32) {
        let foe = &mut self.foes[i];
        if !foe.kind.is_lord() || foe.part < 2 || matches!(foe.state, State::Idle | State::Show { .. } | State::Feat { .. } | State::Reel { .. } | State::Dead { .. }) {
            return;
        }
        foe.storm -= dt;
        if foe.storm > 0.0 {
            return;
        }
        foe.storm = STORM_EVERY;
        let under: Vec<Vec2> = self.bodies().filter(|(_, _, up)| *up).map(|(_, b, _)| b.at).collect();
        for to in under {
            self.mark(i, to, Shape::Circle { radius: DROP, wait: STORM_MARKED }, STORM_HARM);
        }
    }

    /// Nobody stays where something that large has come down.
    fn throws_back(&mut self, at: Vec2, near: f32) {
        self.everyone(|g| {
            let away = g.body.at - at;
            if g.far || g.down.is_some() || away.length() > near {
                return;
            }
            // From under the very middle of it, one goes out backwards.
            let way = if away.length() > 0.05 { away.normalize() } else { -ahead(g.body.yaw) };
            g.body.at = g.floor.go(g.body.at, way * (near - away.length()), WIDE, false);
            g.body.pace += way * THROWN;
        });
    }

    /// Everybody feels it, those who are near the most.
    fn quake(&mut self, at: Vec2, much: f32) {
        const FELT_FROM: f32 = 22.0;
        self.everyone(|g| {
            let k = much * (1.0 - g.body.at.distance(at) / FELT_FROM).clamp(0.0, 1.0);
            if !g.far && k > 0.05 {
                g.fx.push(Fx::Shake(k));
                g.fx.push(Fx::Rumble(k.min(1.0), k.min(1.0) * 0.6, 0.12 + 0.25 * k));
            }
        });
    }

    fn mark(&mut self, i: usize, at: Vec2, shape: Shape, share: f32) {
        let foe = &self.foes[i];
        let element = lords::entrance(foe.kind).map_or(Element::Light, lords::Entrance::element);
        self.perils.push(Peril { id: 0, at, shape, t: 0.0, harm: foe.harm * share, element, kind: foe.kind, got: 0 });
    }

    /// What is marked comes down, and what runs, runs. Each machine says what became of its own.
    pub(super) fn perils_step(&mut self, dt: f32) {
        let mut heard = false;
        for n in 0..self.perils.len() {
            let was = self.perils[n].t;
            self.perils[n].t += dt;
            let p = self.perils[n];
            if let Shape::Circle { radius, wait } = p.shape && (was..p.t).contains(&wait) && !self.away {
                // (A guest is told of these.)
                self.fx.push(Fx::Wave { at: p.at, radius, element: p.element });
                self.fx.push(Fx::Chips { at: p.at, high: 0.2, element: p.element, many: 8, from: Vec2::ZERO });
                if !heard {
                    heard = true;
                    self.sound_at(Snd::Strike, p.at);
                }
            }
            let mut got = p.got;
            self.everyone(|g| {
                let bit = 1u8 << (g.me % 8);
                if got & bit != 0 || g.far || g.down.is_some() || !p.strikes(was, g.body.at) || !g.floor.sees(p.at, g.body.at) {
                    return;
                }
                got |= bit;
                g.take_blow(None, p.harm, true, p.at, true);
            });
            self.perils[n].got = got;
        }
        self.perils.retain(|p| !p.over());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(t: f32) -> Peril {
        Peril { id: 1, at: Vec2::ZERO, shape: Shape::Ring { reach: 10.0 }, t, harm: 1.0, element: Element::Light, kind: Kind::Choirless, got: 0 }
    }

    #[test]
    fn a_ring_comes_to_everybody_once_and_to_nobody_out_of_its_reach() {
        const DT: f32 = 1.0 / 60.0;
        // Standing, running from it, and running at it.
        for (from, pace) in [(4.0f32, 0.0f32), (3.0, 6.9), (8.0, -6.9)] {
            let mut hits = 0;
            let mut p = ring(0.0);
            let mut near = false;
            for i in 0..90 {
                let was = p.t;
                p.t += DT;
                let hit = p.strikes(was, Vec2::X * (from + pace * i as f32 * DT));
                hits += u32::from(hit && !near);
                near = hit;
            }
            let reached = from + pace < 10.0 || pace <= 0.0;
            assert!(hits <= 1 && (hits == 1) == reached || pace > 0.0, "{from} {pace}: {hits}");
        }
        let mut p = ring(1.4);
        p.t += DT;
        assert!(!p.strikes(1.4, Vec2::X * 12.0));
    }

    #[test]
    fn there_is_time_to_walk_out_of_every_circle() {
        for (wide, marked) in [(CRASH, ALOFT - PICKS_AT), (DROP, DROP_MARKED), (STEP_WIDE, STEP_MARKED)] {
            // From the very middle, with a quarter of a second to see it.
            assert!((marked - 0.25) * super::super::hero::WALK > wide * 0.95, "{wide} m in {marked} s");
        }
    }

    #[test]
    fn there_is_time_to_walk_out_of_every_slice_and_dark_beside_it() {
        let each = std::f32::consts::PI / SLICES as f32;
        assert!((SLICE_MARKED - 0.25) * super::super::hero::WALK > SLICE_REACH * (each * 0.5).sin());
        const { assert!(SLICES_EVERY > SLICE_MARKED && SLICES_EVERY < SLICE_MARKED + LINGERS, "the next set knows where the last was") };
        let mut p = Peril { shape: Shape::Slice { way: 0.0, half: each * 0.5, reach: SLICE_REACH, wait: SLICE_MARKED }, ..ring(SLICE_MARKED + 0.001) };
        let was = SLICE_MARKED - 0.01;
        assert!(p.strikes(was, Vec2::X * 9.0) && !p.strikes(was, Vec2::from_angle(each) * 9.0) && !p.strikes(was, Vec2::X * 17.0));
        // Walking the way it says, one is out in time.
        for (r, a) in [(15.5f32, 0.02f32), (9.0, -0.2), (4.0, 0.1)] {
            let mut at = Vec2::from_angle(a) * r;
            p.t = 0.25;
            for _ in 0..((SLICE_MARKED - 0.25) * 60.0) as u32 {
                at += p.way_out(at).unwrap() * super::super::hero::WALK / 60.0;
            }
            assert!(!p.lies_in(at), "{r} {a}: {at:?}");
        }
    }

    #[test]
    fn a_beam_comes_round_when_it_said() {
        let mut p = Peril { shape: Shape::Beam { way: 0.0, turns: BEAM_TURNS, reach: 20.0, lasts: BEAM_LASTS }, ..ring(0.0) };
        let at = Vec2::from_angle(1.5) * 8.0;
        let said = p.strikes_in(at).unwrap();
        let mut came = None;
        while !p.over() {
            let was = p.t;
            p.t += 1.0 / 60.0;
            if came.is_none() && p.strikes(was, at) {
                came = Some(p.t);
            }
        }
        assert!((came.unwrap() - said).abs() < 0.12, "{came:?} {said}");
        // What is out of its way is never struck.
        assert!(Peril { t: 0.0, ..p }.strikes_in(Vec2::from_angle(-1.5) * 8.0).is_none());
    }

    #[test]
    fn what_goes_up_comes_down_when_it_said() {
        let mut foe = Foe::new(1, Kind::LanternStag, Vec2::ZERO, 0.0, 3.0);
        foe.part = 1;
        let long = length(Feat::Fall, 1);
        let up = |foe: &mut Foe, t: f32| {
            foe.state = State::Feat { feat: Feat::Fall, t, long };
            foe.aloft()
        };
        assert_eq!(up(&mut foe, CROUCH - 0.01), 0.0);
        assert!(up(&mut foe, CROUCH + 0.6) > OUT_OF_SIGHT * 0.9 && !foe.solid());
        assert!(up(&mut foe, CROUCH + ALOFT - 0.01) < 1.0);
        assert!(up(&mut foe, CROUCH + ALOFT + 0.01) == 0.0 && foe.solid());
        // And again, and then no more.
        assert!(up(&mut foe, CROUCH + ALOFT + BETWEEN_FALLS + 0.6) > 10.0);
        assert_eq!(up(&mut foe, long), 0.0);
    }
}
