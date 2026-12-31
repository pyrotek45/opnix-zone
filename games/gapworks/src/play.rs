//! A run in progress, as the screen needs it: where everything is now and was a moment ago.
//! The same type is fed by a local simulation or by frames from a multiplayer host.

use crate::save::Settings;
use bevy::math::{Quat, Vec3};
use oz_brick::{
    build::Build,
    control::Pad,
    designs::{Design, Style},
    fighters::{self, Trigger},
    level::{Level, Sport},
    levels, racers,
    sim::{Event, Out, Pose, RATE, RopeView, Sim},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snap {
    pub time: f32,
    /// By machine, by body.
    pub bodies: Vec<Vec<Pose>>,
    pub props: Vec<Pose>,
    /// Props not known to be where they began.
    pub moved: Vec<bool>,
    pub movers: Vec<Pose>,
    pub ropes: Vec<Vec<RopeView>>,
    /// By machine, by part: what its device was told or says.
    pub inputs: Vec<Vec<f32>>,
    pub pressed: Vec<bool>,
    pub finished: Vec<Option<f32>>,
    pub fell: Vec<bool>,
    /// The receiver.
    pub focus: Vec<Vec3>,
    pub speed: Vec<f32>,
    pub charge: Vec<f32>,
    /// In a battle: what is left of each machine (0 to 1), how long it has not moved, why it is
    /// out, and which halves of its parts are in other bodies than at the start.
    pub health: Vec<f32>,
    pub idle: Vec<f32>,
    pub out: Vec<Option<Out>>,
    pub halves: Vec<Halves>,
    /// By machine: checkpoints passed and gold studs picked up; and which of those are gone.
    pub checks: Vec<u8>,
    pub coins: Vec<u8>,
    pub taken: Vec<bool>,
    /// Laps, points and places, where that is what it is about.
    pub board: Option<Board>,
}

/// The state of a contest: small enough to go over the network as it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub over: Option<f32>,
    /// When the bell rings.
    pub bell: f32,
    pub laps: u8,
    pub rows: Vec<Row>,
    /// Machines, best first, and those that have won.
    pub order: Vec<u8>,
    pub winners: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub points: f32,
    pub way: i16,
    pub since: f32,
    pub last: f32,
    pub best: f32,
    /// Seconds without getting on: time to say how to be put back.
    pub lag: f32,
}

impl Board {
    fn of(s: &Sim) -> Option<Self> {
        let c = s.contest.as_ref()?;
        Some(Self {
            over: c.over, bell: c.bell, laps: s.level.road.laps, order: s.standings().into_iter().map(|m| m as u8).collect(), winners: if c.over.is_some() { s.winners().into_iter().map(|m| m as u8).collect() } else { Vec::new() },
            rows: c.runners.iter().map(|r| Row { points: r.points, way: r.way.clamp(-9999, 9999) as i16, since: r.since, last: r.last, best: r.best, lag: r.lag.max(r.tipped * 2.0) }).collect(),
        })
    }
    pub fn place(&self, m: usize) -> usize {
        self.order.iter().position(|k| *k as usize == m).unwrap_or(0)
    }
}

/// (part, half, body)
pub type Halves = Vec<(u16, u8, u16)>;

impl Snap {
    pub fn of(s: &Sim) -> Self {
        let n = 0..s.machines.len();
        Self {
            time: s.time,
            bodies: n.clone().map(|m| s.body_poses(m).collect()).collect(),
            props: s.prop_poses().collect(),
            moved: (0..s.prop_poses().count()).map(|i| s.prop_moved(i)).collect(),
            movers: s.mover_poses().collect(),
            ropes: n.clone().map(|m| s.rope_views(m).collect()).collect(),
            inputs: s.machines.iter().map(|m| m.states.iter().map(|d| if d.output != 0.0 { d.output } else { d.input }).collect()).collect(),
            pressed: s.pressed.clone(),
            finished: s.machines.iter().enumerate().map(|(i, m)| m.finished.or(s.ending().filter(|e| e.winner == Some(i)).map(|e| e.time))).collect(),
            fell: s.machines.iter().map(|m| m.fell || m.wounds.out.is_some()).collect(),
            focus: n.clone().map(|m| s.receiver_at(m).unwrap_or(s.level.start)).collect(),
            speed: n.clone().map(|m| s.velocity(m).length()).collect(),
            charge: s.machines.iter().map(|m| m.charge).collect(),
            health: if s.is_battle() { n.clone().map(|m| s.health(m)).collect() } else { Vec::new() },
            idle: if s.is_battle() { s.machines.iter().map(|m| m.wounds.idle).collect() } else { Vec::new() },
            out: s.machines.iter().map(|m| m.wounds.out.map(|o| o.1)).collect(),
            halves: n.map(|m| s.scattered(m)).collect(),
            checks: s.machines.iter().map(|m| m.check as u8).collect(),
            coins: s.machines.iter().map(|m| m.coins.min(255) as u8).collect(),
            taken: s.taken.clone(),
            board: Board::of(s),
        }
    }
}

/// A snap squeezed for the network: a forty-eighth of a stud is close enough to look right.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub time: f32,
    bodies: Vec<Vec<[i16; 7]>>,
    /// Only those that something has touched.
    props: Vec<(u16, [i16; 7])>,
    movers: Vec<[i16; 7]>,
    ropes: Vec<Vec<([i16; 6], u16, bool)>>,
    inputs: Vec<Vec<i8>>,
    pressed: Vec<bool>,
    finished: Vec<Option<f32>>,
    fell: Vec<bool>,
    focus: Vec<[i16; 3]>,
    speed: Vec<u8>,
    charge: Vec<u8>,
    health: Vec<u8>,
    idle: Vec<u8>,
    out: Vec<u8>,
    halves: Vec<Halves>,
    checks: Vec<u8>,
    coins: Vec<u8>,
    taken: Vec<bool>,
    pub board: Option<Board>,
    pub events: Vec<Noise>,
}

/// An event worth hearing, for the network.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Noise {
    pub kind: u8,
    pub at: [i16; 3],
    pub force: u8,
    /// Where it went, if it went anywhere.
    pub to: [i16; 3],
}

/// Courses run a long way along x, but only one way: counting from out here, all of the
/// longest fits.
const MIDWAY: Vec3 = Vec3::new(540.0, 0.0, 0.0);

fn point(v: Vec3) -> [i16; 3] {
    (v - MIDWAY).to_array().map(|c| (c * 48.0).round() as i16)
}
fn unpoint(v: [i16; 3]) -> Vec3 {
    Vec3::from_array(v.map(|c| c as f32 / 48.0)) + MIDWAY
}
fn pose(p: &Pose) -> [i16; 7] {
    let (a, q) = (point(p.at), p.rot.to_array().map(|c| (c * 32767.0) as i16));
    [a[0], a[1], a[2], q[0], q[1], q[2], q[3]]
}
fn unpose(v: &[i16; 7]) -> Pose {
    let q = Quat::from_xyzw(v[3] as f32, v[4] as f32, v[5] as f32, v[6] as f32);
    Pose { at: unpoint([v[0], v[1], v[2]]), rot: if q.length_squared() > 0.0 { q.normalize() } else { Quat::IDENTITY } }
}

impl Frame {
    pub fn of(s: &Snap, events: &[Event]) -> Self {
        Self {
            time: s.time,
            bodies: s.bodies.iter().map(|m| m.iter().map(pose).collect()).collect(),
            props: s.props.iter().enumerate().filter(|(i, _)| s.moved.get(*i) != Some(&false)).map(|(i, p)| (i as u16, pose(p))).collect(),
            movers: s.movers.iter().map(pose).collect(),
            ropes: s.ropes.iter().map(|m| m.iter().map(|r| { let (a, b) = (point(r.a), point(r.b)); ([a[0], a[1], a[2], b[0], b[1], b[2]], (r.length * 64.0).clamp(0.0, 65535.0) as u16, r.bungee) }).collect()).collect(),
            inputs: s.inputs.iter().map(|m| m.iter().map(|v| (v * 100.0) as i8).collect()).collect(),
            pressed: s.pressed.clone(),
            finished: s.finished.clone(),
            fell: s.fell.clone(),
            focus: s.focus.iter().map(|f| point(*f)).collect(),
            speed: s.speed.iter().map(|v| (v * 4.0) as u8).collect(),
            charge: s.charge.iter().map(|v| (v * 100.0) as u8).collect(),
            health: s.health.iter().map(|v| (v * 250.0).ceil() as u8).collect(),
            idle: s.idle.iter().map(|v| (v * 10.0).min(250.0) as u8).collect(),
            out: s.out.iter().map(|o| match o { None => 0, Some(Out::Broken) => 1, Some(Out::Gone) => 2, Some(Out::Still) => 3 }).collect(),
            halves: s.halves.clone(),
            checks: s.checks.clone(),
            coins: s.coins.clone(),
            taken: s.taken.clone(),
            board: s.board.clone(),
            events: {
                // When there is too much going on, scraping goes first.
                let mut all: Vec<Noise> = events.iter().filter_map(noise).collect();
                all.sort_by_key(|n| matches!(n.kind, 0 | 6));
                all.truncate(16);
                all
            },
        }
    }

    /// `was` tells where the things are that this frame does not mention.
    pub fn snap(&self, was: &Snap) -> Snap {
        let (mut props, mut moved) = (was.props.clone(), was.moved.clone());
        for (i, p) in &self.props {
            if let Some(at) = props.get_mut(*i as usize) { *at = unpose(p) }
            if let Some(m) = moved.get_mut(*i as usize) { *m = true }
        }
        Snap {
            time: self.time,
            bodies: self.bodies.iter().map(|m| m.iter().map(unpose).collect()).collect(),
            props,
            moved,
            movers: self.movers.iter().map(unpose).collect(),
            ropes: self.ropes.iter().map(|m| m.iter().map(|(p, l, bungee)| RopeView { a: unpoint([p[0], p[1], p[2]]), b: unpoint([p[3], p[4], p[5]]), length: *l as f32 / 64.0, bungee: *bungee }).collect()).collect(),
            inputs: self.inputs.iter().map(|m| m.iter().map(|v| *v as f32 / 100.0).collect()).collect(),
            pressed: self.pressed.clone(),
            finished: self.finished.clone(),
            fell: self.fell.clone(),
            focus: self.focus.iter().map(|f| unpoint(*f)).collect(),
            speed: self.speed.iter().map(|v| *v as f32 / 4.0).collect(),
            charge: self.charge.iter().map(|v| *v as f32 / 100.0).collect(),
            health: self.health.iter().map(|v| *v as f32 / 250.0).collect(),
            idle: self.idle.iter().map(|v| *v as f32 / 10.0).collect(),
            out: self.out.iter().map(|v| match v { 1 => Some(Out::Broken), 2 => Some(Out::Gone), 3 => Some(Out::Still), _ => None }).collect(),
            halves: self.halves.clone(),
            checks: self.checks.clone(),
            coins: self.coins.clone(),
            taken: self.taken.clone(),
            board: self.board.clone(),
        }
    }
}

fn noise(e: &Event) -> Option<Noise> {
    let mut end = Vec3::ZERO;
    let (kind, at, force) = match e {
        Event::Hit { at, force, .. } if *force > 3.0 => (0, *at, *force),
        Event::Splash { at } => (1, *at, 1.0),
        Event::Grapple { at, .. } => (2, *at, 1.0),
        Event::Rocket { at } => (3, *at, 1.0),
        Event::Kick { at } => (4, *at, 1.0),
        Event::Button { down, .. } => (5, Vec3::ZERO, *down as u8 as f32),
        Event::Spark { at, force } => (6, *at, *force),
        Event::Break { at, machine } => (7, *at, *machine as f32),
        Event::Out { at, machine } => (8, *at, *machine as f32),
        Event::Shot { from, to, hit } => { end = *to; (9, *from, *hit as u8 as f32) }
        Event::Zap { from, to } => { end = *to; (10, *from, 1.0) }
        Event::Check { at, machine } => (11, *at, *machine as f32),
        Event::Rescue { at, machine } => (12, *at, *machine as f32),
        Event::Coin { at, machine } => (13, *at, *machine as f32),
        Event::Lap { at, machine, .. } => (14, *at, *machine as f32),
        Event::Boost { at, machine } => (15, *at, *machine as f32),
        Event::Goal { at, team } => (16, *at, *team as f32),
        Event::Whistle => (17, Vec3::ZERO, 1.0),
        _ => return None,
    };
    Some(Noise { kind, at: point(at), force: force.min(255.0) as u8, to: point(end) })
}

impl Noise {
    pub fn event(self) -> Event {
        let at = unpoint(self.at);
        match self.kind {
            0 => Event::Hit { at, force: self.force as f32, ground: None },
            1 => Event::Splash { at },
            2 => Event::Grapple { at, hit: true },
            3 => Event::Rocket { at },
            4 => Event::Kick { at },
            6 => Event::Spark { at, force: self.force as f32 },
            7 => Event::Break { machine: self.force as usize, at },
            8 => Event::Out { machine: self.force as usize, at },
            9 => Event::Shot { from: at, to: unpoint(self.to), hit: self.force > 0 },
            10 => Event::Zap { from: at, to: unpoint(self.to) },
            11 => Event::Check { machine: self.force as usize, at },
            12 => Event::Rescue { machine: self.force as usize, at },
            13 => Event::Coin { machine: self.force as usize, at },
            14 => Event::Lap { machine: self.force as usize, at, time: 0.0 },
            15 => Event::Boost { machine: self.force as usize, at },
            16 => Event::Goal { team: self.force as usize, at },
            17 => Event::Whistle,
            _ => Event::Button { index: 0, down: self.force > 0 },
        }
    }
}

/// A best run to race against.
#[derive(Clone)]
pub struct Trace {
    pub build: Build,
    pub body_of: Vec<Vec<usize>>,
    pub time: f32,
    /// One entry every `EVERY` ticks.
    pub poses: Vec<Vec<Pose>>,
}

pub const EVERY: usize = 4;

impl Trace {
    /// Where one of its bodies was at this time.
    pub fn body(&self, i: usize, time: f32) -> Option<Pose> {
        let k = (time * RATE / EVERY as f32).max(0.0);
        let at = (k as usize).min(self.poses.len().checked_sub(1)?);
        let (a, b) = (self.poses[at].get(i)?, self.poses[(at + 1).min(self.poses.len() - 1)].get(i)?);
        Some(lerp(*a, *b, k.fract()))
    }
}

/// Who drives when a machine that is known to work is shown.
#[derive(Clone)]
pub enum Pilot {
    Proven(Design, Style),
    /// The answer to a puzzle.
    Answer(fn(&Sim, usize) -> Pad),
}

impl Pilot {
    pub fn pad(&self, sim: &Sim, m: usize) -> Pad {
        match self { Self::Proven(d, s) => d.pad(*s, sim, m), Self::Answer(f) => f(sim, m) }
    }
}

pub struct Play {
    /// Changes when the scene has to be built again.
    pub id: u64,
    pub level: usize,
    pub course: Arc<Level>,
    /// Which set to stand it in; differs for every version of a level of the player's own.
    pub stage: usize,
    pub builds: Vec<Build>,
    pub body_of: Vec<Vec<Vec<usize>>>,
    /// The same before anything broke.
    whole: Vec<Vec<Vec<usize>>>,
    /// What `body_of` was last made from.
    grouped: Vec<Halves>,
    /// Goes up when parts come off.
    pub breaks: u32,
    /// Real seconds of standing still and of slow motion that are left, and how long until
    /// the next break may stop everything again.
    hold: f32,
    slow: f32,
    rest: f32,
    /// Machines that drive themselves in a battle, and when they use their weapon.
    pub robots: Vec<(usize, Trigger)>,
    /// How well they drive, 0 to 1.
    pub skill: f32,
    /// Seconds until "go".
    pub wait: f32,
    pub me: usize,
    pub before: Snap,
    pub now: Snap,
    /// 0 = `before`, 1 = `now`.
    pub mix: f32,
    pub sim: Option<Sim>,
    left_over: f32,
    /// Someone from the prover's table at the wheel.
    pub pilot: Option<Pilot>,
    pub events: Vec<Event>,
    pub paused: bool,
    /// Dev mode: advance this many ticks while paused.
    pub nudge: usize,
    pub trace: Vec<Vec<Pose>>,
    ticks: usize,
    /// Seconds since it was over.
    pub over: f32,
    /// Did not begin on the mat, so arriving proves nothing.
    pub late: bool,
    /// How long the last tick took to work out, in milliseconds.
    pub cost: f32,
}

impl Play {
    pub fn new(id: u64, level: usize, builds: Vec<(Build, f32)>, me: usize, bump: bool) -> Self {
        Self::on(id, level, level, Arc::new(levels::number(level).clone()), builds, me, bump)
    }

    pub fn on(id: u64, level: usize, stage: usize, course: Arc<Level>, builds: Vec<(Build, f32)>, me: usize, bump: bool) -> Self {
        let mut sim = Sim::new((*course).clone());
        let ring = course.sport != Sport::Cross;
        if ring { sim.open() } else { sim.set_bump(bump) }
        crate::scenery::around(&course, stage as u32).solidify(&mut sim);
        for (i, (b, lane)) in builds.iter().enumerate() {
            if ring { sim.enter(b.clone(), i, builds.len().max(2)); } else { sim.add_machine(b.clone(), *lane); }
        }
        let now = Snap::of(&sim);
        let whole: Vec<Vec<Vec<usize>>> = sim.machines.iter().map(|m| m.body_of.clone()).collect();
        Self {
            id, level, course, stage, body_of: whole.clone(), whole, grouped: Vec::new(), breaks: 0, hold: 0.0, slow: 0.0, rest: 0.0, robots: Vec::new(), skill: 0.7, wait: 0.0, builds: builds.into_iter().map(|b| b.0).collect(), me, before: now.clone(), now, mix: 1.0, sim: Some(sim), left_over: 0.0,
            pilot: None, events: Vec::new(), paused: false, nudge: 0, trace: Vec::new(), ticks: 0, over: 0.0, late: false, cost: 0.0,
        }
    }

    /// Begins at a checkpoint instead of on the mat.
    pub fn skip_to(&mut self, check: usize) {
        let Some(sim) = &mut self.sim else { return };
        sim.skip_to(self.me, check);
        self.now = Snap::of(sim);
        self.before = self.now.clone();
        self.late = check > 0;
    }

    /// Someone else simulates; we only watch and send our controller.
    pub fn remote(id: u64, level: usize, builds: Vec<Build>, me: usize) -> Self {
        let mut p = Self::new(id, level, builds.into_iter().map(|b| (b, 0.0)).collect(), me, false);
        p.sim = None;
        p
    }

    pub fn remote_on(id: u64, level: usize, stage: usize, course: Arc<Level>, builds: Vec<Build>, me: usize) -> Self {
        let mut p = Self::on(id, level, stage, course, builds.into_iter().map(|b| (b, 0.0)).collect(), me, false);
        p.sim = None;
        p
    }

    pub fn is_battle(&self) -> bool {
        self.course.sport == Sport::Battle
    }

    /// Laps, gold, the hill, sumo or football.
    pub fn is_contest(&self) -> bool {
        self.now.board.is_some()
    }

    /// How long it takes and how many times round.
    pub fn terms(&mut self, bell: f32, laps: u8) {
        let Some(sim) = &mut self.sim else { return };
        sim.level.road.laps = laps.max(1);
        if let Some(c) = &mut sim.contest { c.bell = bell }
        self.now = Snap::of(sim);
        self.before = self.now.clone();
    }

    /// Over for everybody, or at least for the one we look at.
    fn done(&self) -> bool {
        self.now.fell.get(self.me) == Some(&true) || self.now.finished.get(self.me).is_some_and(Option::is_some) || self.now.board.as_ref().is_some_and(|b| b.over.is_some())
    }

    /// Parts that came off belong to other bodies from now on.
    fn regroup(&mut self) {
        self.grouped.resize(self.now.halves.len(), Halves::new());
        for (m, halves) in self.now.halves.iter().enumerate() {
            if self.grouped[m] == *halves { continue }
            self.grouped[m].clone_from(halves);
            let (Some(at), Some(whole)) = (self.body_of.get_mut(m), self.whole.get(m)) else { continue };
            at.clone_from(whole);
            for (part, half, body) in halves { if let Some(b) = at.get_mut(*part as usize).and_then(|p| p.get_mut(*half as usize)) { *b = *body as usize } }
            self.breaks += 1;
        }
    }

    pub fn is_remote(&self) -> bool {
        self.sim.is_none()
    }

    /// Moves time on. Events since last time are in `events`.
    pub fn advance(&mut self, dt: f32, pad: Pad) {
        if self.sim.is_some() && (self.over > 0.0 || self.done()) { self.over += dt }
        if self.wait > 0.0 && self.sim.is_some() {
            if !self.paused { self.wait -= dt }
            return;
        }
        let Some(sim) = &mut self.sim else { return };
        // Everything holds its breath when something breaks, and goes slowly when somebody is out.
        let pace = if self.hold > 0.0 { 0.06 } else if self.slow > 0.0 { 0.28 } else { 1.0 };
        if !self.paused { (self.hold, self.slow) = ((self.hold - dt).max(0.0), (self.slow - dt).max(0.0)) }
        let dt = dt * pace;
        let steps = if self.paused { std::mem::take(&mut self.nudge) } else {
            self.left_over = (self.left_over + dt).min(0.1);
            let n = (self.left_over * RATE) as usize;
            self.left_over -= n as f32 / RATE;
            n
        };
        for _ in 0..steps {
            let begun = std::time::Instant::now();
            if let Some(m) = sim.machines.get(self.me) {
                // The mat holds it for a moment, so autopilots do not start mid-air.
                let auto = self.pilot.as_ref().filter(|_| m.build.receiver().is_some()).map(|d| if self.ticks < 20 { Pad::default() } else { d.pad(sim, self.me) });
                sim.machines[self.me].pad = auto.unwrap_or(pad);
            }
            for (m, trigger) in &self.robots {
                if *m >= sim.machines.len() { continue }
                if sim.contest.is_some() {
                    sim.machines[*m].pad = if self.ticks < 30 { Pad::default() } else { racers::play(sim, *m, self.skill - 0.05 * *m as f32) };
                    racers::mind(sim, *m);
                } else { sim.machines[*m].pad = if self.ticks < 40 { Pad::default() } else { fighters::hunt(sim, *m, *trigger) } }
            }
            sim.step();
            for e in &sim.events {
                match e {
                    Event::Break { .. } if self.rest <= 0.0 => (self.hold, self.rest) = (0.07, 0.9),
                    Event::Out { .. } => self.slow = 1.3,
                    _ => {}
                }
            }
            self.rest -= 1.0 / RATE;
            self.events.append(&mut sim.events);
            self.before = std::mem::replace(&mut self.now, Snap::of(sim));
            if self.ticks.is_multiple_of(EVERY) && self.trace.len() < 60 * 60 * 5 / EVERY {
                self.trace.push(self.now.bodies.get(self.me).cloned().unwrap_or_default());
            }
            self.ticks += 1;
            self.cost = self.cost * 0.95 + begun.elapsed().as_secs_f32() * 1000.0 * 0.05;
        }
        self.mix = if self.paused { 1.0 } else { self.left_over * RATE };
        self.regroup();
    }

    /// A frame from the host.
    pub fn receive(&mut self, frame: &Frame) {
        // Late, or meant for other machines than those standing here.
        let n = self.builds.len();
        if frame.time.is_nan() || frame.time < self.now.time || [frame.bodies.len(), frame.finished.len(), frame.fell.len(), frame.focus.len()] != [n; 4] || !(frame.health.is_empty() || frame.health.len() == n) {
            return;
        }
        // Start from what is on screen, so a late frame never jumps back.
        self.before = self.blend();
        self.now = frame.snap(&self.before);
        self.mix = 0.0;
        self.regroup();
        self.events.extend(frame.events.iter().map(|n| n.event()));
    }

    pub fn glide(&mut self, dt: f32) {
        self.mix = (self.mix + dt * crate::net::FRAMES).min(1.0);
    }

    pub fn blend(&self) -> Snap {
        let mut s = self.now.clone();
        let mix = |a: &[Pose], b: &mut [Pose]| for (a, b) in a.iter().zip(b) { *b = lerp(*a, *b, self.mix) };
        for (a, b) in self.before.bodies.iter().zip(&mut s.bodies) { mix(a, b) }
        mix(&self.before.props, &mut s.props);
        mix(&self.before.movers, &mut s.movers);
        s.time = self.before.time + (self.now.time - self.before.time) * self.mix;
        s
    }

    pub fn body(&self, machine: usize, body: usize) -> Pose {
        pick(self.before.bodies.get(machine), self.now.bodies.get(machine), body, self.mix)
    }

    pub fn prop(&self, i: usize) -> Pose {
        pick(Some(&self.before.props), Some(&self.now.props), i, self.mix)
    }

    pub fn mover(&self, i: usize) -> Pose {
        pick(Some(&self.before.movers), Some(&self.now.movers), i, self.mix)
    }

    pub fn focus(&self, machine: usize) -> Vec3 {
        let start = self.course.start;
        let (a, b) = (self.before.focus.get(machine).copied().unwrap_or(start), self.now.focus.get(machine).copied().unwrap_or(start));
        a.lerp(b, self.mix)
    }

    pub fn trace(&self, time: f32) -> Trace {
        Trace { build: self.builds[self.me].clone(), body_of: self.body_of[self.me].clone(), time, poses: self.trace.clone() }
    }
}

pub fn lerp(a: Pose, b: Pose, t: f32) -> Pose {
    Pose { at: a.at.lerp(b.at, t), rot: a.rot.slerp(b.rot, t) }
}

fn pick(a: Option<&Vec<Pose>>, b: Option<&Vec<Pose>>, i: usize, t: f32) -> Pose {
    match (a.and_then(|a| a.get(i)), b.and_then(|b| b.get(i))) {
        (Some(a), Some(b)) => lerp(*a, *b, t),
        (_, Some(b)) => *b,
        _ => Pose { at: Vec3::new(0.0, -500.0, 0.0), rot: Quat::IDENTITY },
    }
}

/// Ready to go on the mat? Says why not.
pub fn may_start(build: &Build, level: &Level) -> Result<(), String> {
    if let Some(p) = build.problems().into_iter().find(|p| p.serious && !p.text.contains("no button")) {
        return Err(p.text);
    }
    if let Some(why) = level.limit.refuses(build) { return Err(why) }
    let room = level.room;
    let (lo, hi) = build.bounds().unwrap_or_default();
    let size = (hi - lo).as_vec3() + 1.0;
    for (axis, name) in ["long", "tall", "wide"].iter().enumerate() {
        if size[axis] > room[axis] {
            return Err(format!("Too {name} for the starting mat: {} studs, at most {}.", size[axis], room[axis]));
        }
    }
    Ok(())
}

pub fn speed_of(s: &Settings) -> f32 {
    s.game_speed.clamp(0.3, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_carry_a_run_faithfully() {
        let (level, design, style) = &oz_brick::proven::all()[0];
        let mut p = Play::new(1, *level as usize, vec![(design.build(*level), 0.0)], 0, false);
        p.pilot = Some(Pilot::Proven(design.clone(), *style));
        for _ in 0..60 {
            p.advance(1.0 / 60.0, Pad::default());
        }
        let f = Frame::of(&p.now, &[]);
        let s = f.snap(&p.now);
        for (a, b) in p.now.bodies[0].iter().zip(&s.bodies[0]) {
            assert!(a.at.distance(b.at) < 0.02 && a.rot.angle_between(b.rot) < 0.01);
        }
        let mut r = Play::remote(2, *level as usize, p.builds.clone(), 0);
        r.receive(&f);
        for _ in 0..30 { r.glide(1.0 / 60.0) }
        assert!(r.focus(0).distance(p.now.focus[0]) < 0.05);
    }

    #[test]
    fn autopilot_wins_and_leaves_a_trace() {
        let (level, design, style) = oz_brick::proven::all().remove(0);
        let mut p = Play::new(1, level as usize, vec![(design.build(level), 0.0)], 0, false);
        p.pilot = Some(Pilot::Proven(design, style));
        for _ in 0..60 * 40 {
            p.advance(1.0 / 60.0, Pad::default());
            if p.now.finished[0].is_some() { break }
        }
        assert!(p.now.finished[0].is_some());
        assert!(p.trace.len() > 10);
    }

    #[test]
    fn a_battle_looks_the_same_from_afar() {
        let arena = oz_brick::levels::arenas::FIRST;
        let builds: Vec<Build> = [0, 5].map(|i| fighters::ALL[i].build()).into();
        let mut p = Play::new(1, arena, builds.iter().map(|b| (b.clone(), 0.0)).collect(), usize::MAX, true);
        p.robots = vec![(0, Trigger::Always), (1, Trigger::Always)];
        let mut far = Play::remote(2, arena, builds, 0);
        for _ in 0..60 * 40 {
            p.advance(1.0 / 60.0, Pad::default());
            let bytes = Frame::of(&p.now, &std::mem::take(&mut p.events));
            far.receive(&bytes);
            assert_eq!(far.body_of, p.body_of);
            if p.breaks > 3 { break }
        }
        assert!(p.breaks > 0 && far.breaks > 0, "nothing came off");
        for _ in 0..30 { far.glide(1.0 / 60.0) }
        let last = p.body_of[0].iter().flatten().max().copied().unwrap();
        assert!(far.body(0, last).at.distance(p.now.bodies[0][last].at) < 0.05);
        assert!((far.now.health[1] - p.now.health[1]).abs() < 0.02 && p.now.health.iter().any(|h| *h < 1.0));
    }
}
