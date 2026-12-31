//! Playing together. One machine is host and runs the only simulation; the others send their
//! controller and show the frames that come back. Transport, codes and routers: `oz_net`.
//!
//! `Party` is the referee: plain state with messages in and out, so tests can play whole
//! matches over the loopback without a window.

use crate::{play::{Frame, Play}, save::Settings};
use oz_brick::{build::Build, control::Pad, designs::{Design, Style}, level::{Level, Sport}, fighters, levels::{self, custom::Plan}, racers};
use oz_net::{ClientEvent, HostEvent, meet::{Attempt, Lobby, Progress}, rendezvous::Boards};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const PORT: u16 = 27_690;
/// Frames a second from the host.
pub const FRAMES: f32 = 20.0;
pub const MOST: usize = 8;
const VERSION: u16 = 7;
/// `Rules::level` and `Room::level` for a level the host made.
pub const HOMEMADE: u8 = 255;
/// Robots have numbers from here on.
pub const ROBOTS: u64 = 1 << 40;
const NAMES: [&str; 10] = ["Rusty", "Bolt", "Sprocket", "Clank", "Pixel", "Widget", "Turbo", "Noodle", "Gizmo", "Pebble"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Lobby,
    Build,
    Drive,
    Score,
    Final,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Match {
    /// Points for getting there first, and for getting furthest.
    Race,
    /// Points for using few parts.
    Thrifty,
    /// Everyone wins when everyone is across.
    Together,
    /// Machines break each other in an arena; the last one going wins.
    Battle,
    /// Laps round a track.
    Prix,
    Gold,
    Hill,
    Sumo,
    Football,
}

impl Match {
    pub const ALL: [Match; 9] = [Match::Race, Match::Prix, Match::Battle, Match::Gold, Match::Hill, Match::Sumo, Match::Football, Match::Thrifty, Match::Together];
    pub fn name(self) -> &'static str {
        match self {
            Match::Race => "Race to the flag",
            Match::Thrifty => "Fewest parts",
            Match::Together => "Co-op",
            Match::Battle => "Battle",
            Match::Prix => "Grand prix",
            Match::Gold => "Gold rush",
            Match::Hill => "King of the hill",
            Match::Sumo => "Sumo",
            Match::Football => "Football",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Match::Race => "First over the gap wins the round.",
            Match::Thrifty => "Get across with fewer parts than the others.",
            Match::Together => "Everyone has to get across. Tow, push and carry each other.",
            Match::Battle => "Break the other machines. Out when your receiver breaks, when you leave the arena, or when you do not move for twelve seconds.",
            Match::Prix => "Laps round a small racetrack. Shoving is allowed.",
            Match::Gold => "Pick up more gold studs than the others before the bell.",
            Match::Hill => "Stand closest to the middle of the hill. Thirty seconds up there win.",
            Match::Sumo => "Push the others off the table. The last one on it wins.",
            Match::Football => "Two teams and a ball. Five goals win.",
        }
    }
    /// What kind of place it is played in.
    pub fn sport(self) -> Sport {
        match self {
            Match::Race | Match::Thrifty | Match::Together => Sport::Cross,
            Match::Battle => Sport::Battle,
            Match::Prix => Sport::Laps,
            Match::Gold => Sport::Gold,
            Match::Hill => Sport::Hill,
            Match::Sumo => Sport::Sumo,
            Match::Football => Sport::Football,
        }
    }
    /// The one played in such a place.
    pub fn of(sport: Sport) -> Self {
        Match::ALL.into_iter().find(|m| m.sport() == sport).unwrap_or(Match::Race)
    }
}

/// What is played in a level. The host's own are always crossings.
pub fn sport_of(level: u8) -> Sport {
    if level == HOMEMADE { Sport::Cross } else { levels::number(level as usize).sport }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    pub kind: Match,
    /// Levels of the rounds; 0 = a surprise, `HOMEMADE` = the host's own.
    pub level: u8,
    pub rounds: u8,
    pub build_time: u16,
    pub drive_time: u16,
    /// Every part, or only what the level's story place has.
    pub all_parts: bool,
    pub bump: bool,
    /// Grand prix: how many times round.
    pub laps: u8,
}

impl Default for Rules {
    fn default() -> Self {
        Self { kind: Match::Race, level: 0, rounds: 5, build_time: 240, drive_time: 60, all_parts: false, bump: false, laps: 3 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub id: u64,
    pub name: String,
    pub paint: u8,
    pub ready: bool,
    pub score: u16,
    /// This round's points and result.
    pub gained: u16,
    pub time: Option<f32>,
    pub reach: f32,
    pub parts: u16,
    /// Which machine in the arena is theirs.
    pub machine: Option<u8>,
    /// Milliseconds there and back to the host.
    pub ping: u16,
    /// Rounds won so far.
    pub wins: u8,
    /// In a battle: how long it lasted, damage done, machines put out, and how much was left.
    pub lasted: f32,
    pub dealt: u16,
    pub kills: u8,
    pub left: u8,
    /// In a contest: gold studs, seconds or goals.
    pub points: u16,
}

impl Player {
    pub fn robot(&self) -> bool {
        self.id >= ROBOTS
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub phase: Phase,
    pub rules: Rules,
    pub round: u8,
    pub level: u8,
    pub left: f32,
    pub players: Vec<Player>,
    pub won: bool,
    /// Name of the host's own level, if that is what is played.
    pub homemade: Option<String>,
}

impl Room {
    /// Best first.
    pub fn table(&self) -> Vec<&Player> {
        let mut t: Vec<&Player> = self.players.iter().collect();
        t.sort_by(|a, b| b.score.cmp(&a.score).then(b.wins.cmp(&a.wins)).then(a.id.cmp(&b.id)));
        t
    }

    /// People who still have to say they are ready.
    pub fn waiting(&self) -> usize {
        self.players.iter().filter(|p| !p.ready && !p.robot()).count()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Say {
    Hello { version: u16, name: String, paint: u8 },
    Ready(Option<Build>),
    /// The work in progress, so time running out never means an empty mat.
    Draft(Build),
    Pad([u8; 20]),
    Cheer(u8),
    Chat(String),
    /// A machine for everybody in the room to look at and keep.
    Blueprint(Build),
    Paint(u8),
    /// Stuck, or on its roof: back to the last checkpoint.
    Rescue,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Tell {
    Welcome(u64),
    Refused(String),
    Room(Room),
    Machines(Vec<Build>),
    Frame(Frame),
    Cheer(u64, u8),
    Chat(u64, String),
    Blueprint(u64, Build),
    /// The host's own level, before it is played.
    Course(Plan),
}

pub const CHEERS: [&str; 6] = ["Nice!", "Oops", "Wait for me", "Ready?", "How?!", "Good game"];

/// The referee.
pub struct Party {
    pub room: Room,
    builds: Vec<(u64, Build)>,
    pads: Vec<(u64, Pad)>,
    pub arena: Option<Play>,
    pub out: Vec<(Option<u64>, Tell)>,
    seed: u64,
    changed: bool,
    since_frame: f32,
    since_room: f32,
    runs: u64,
    /// Where each receiver began.
    starts: Vec<f32>,
    homemade: Option<(Plan, Arc<Level>)>,
    robots: Vec<Robot>,
    made: u64,
}

struct Robot {
    id: u64,
    /// In a battle: which of the ready-made robots it brings.
    fighter: Option<usize>,
    plan: Option<(Design, Style)>,
    /// Seconds it takes to wake up after "go".
    sleepy: f32,
}

/// The host's own number.
pub const HOST: u64 = 0;

impl Party {
    pub fn new(name: &str, paint: u8, seed: u64) -> Self {
        let mut p = Self { room: Room::default(), builds: Vec::new(), pads: Vec::new(), arena: None, out: Vec::new(), seed, changed: true, since_frame: 0.0, since_room: 0.0, runs: 1, starts: Vec::new(), homemade: None, robots: Vec::new(), made: 0 };
        p.join(HOST, name, paint);
        p
    }

    fn join(&mut self, id: u64, name: &str, paint: u8) {
        let mut name = oz_client::settings::sanitize(name, 16).trim().to_string();
        // Two friends who never chose a name can still be told apart.
        if self.room.players.iter().any(|p| p.name == name) { name = (2..).map(|n| format!("{name} {n}")).find(|n| !self.room.players.iter().any(|p| p.name == *n)).unwrap_or_default() }
        // Colours nobody has yet come first.
        let taken = |c: u8| self.room.players.iter().any(|p| p.paint == c);
        let paint = (0..8).map(|k| (paint % 8 + k) % 8).find(|c| !taken(*c)).unwrap_or(paint % 8);
        self.room.players.push(Player { id, name: if name.is_empty() { format!("Player {}", self.room.players.len() + 1) } else { name }, paint, ready: id >= ROBOTS, score: 0, gained: 0, time: None, reach: 0.0, parts: 0, machine: None, ping: 0, wins: 0, lasted: 0.0, dealt: 0, kills: 0, left: 0, points: 0 });
        self.changed = true;
    }

    fn player(&mut self, id: u64) -> Option<&mut Player> {
        self.room.players.iter_mut().find(|p| p.id == id)
    }

    pub fn leave(&mut self, id: u64) {
        // Their machine stays, but nobody holds the throttle any more.
        if let (Some(m), Some(sim)) = (self.player(id).and_then(|p| p.machine), self.arena.as_mut().and_then(|a| a.sim.as_mut())) && let Some(m) = sim.machines.get_mut(m as usize) { m.pad = Pad::default() }
        self.pads.retain(|p| p.0 != id);
        self.room.players.retain(|p| p.id != id);
        self.builds.retain(|b| b.0 != id);
        self.robots.retain(|r| r.id != id);
        self.changed = true;
    }

    /// A robot takes a seat. It builds machines known to win and drives them itself.
    pub fn add_robot(&mut self) -> bool {
        if self.room.players.len() >= MOST || self.room.phase != Phase::Lobby { return false }
        self.made += 1;
        let id = ROBOTS + self.made;
        let start = (self.seed >> 7) as usize;
        let name = (0..NAMES.len()).map(|i| NAMES[(start + i) % NAMES.len()]).find(|n| !self.room.players.iter().any(|p| p.name == **n)).unwrap_or("Robot");
        self.join(id, name, (self.made * 3) as u8);
        self.robots.push(Robot { id, fighter: None, plan: None, sleepy: 0.4 });
        true
    }

    /// Makes one of the host's own levels the one that is played.
    pub fn set_homemade(&mut self, mut plan: Plan) {
        if self.room.phase != Phase::Lobby { return }
        plan.tidy();
        self.room.homemade = Some(plan.name.clone());
        self.room.rules.level = HOMEMADE;
        self.out.push((None, Tell::Course(plan.clone())));
        self.homemade = Some((plan.clone(), Arc::new(plan.level())));
        self.changed = true;
    }

    fn course(&self) -> &Level {
        match &self.homemade { Some((_, l)) if self.room.level == HOMEMADE => l, _ => levels::number(self.room.level as usize) }
    }

    fn roll(&mut self) -> usize {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.seed >> 33) as usize
    }

    /// Every robot builds something that has been seen to win here, if the parts allow it.
    fn robots_build(&mut self) {
        let sport = self.room.rules.kind.sport();
        if sport != Sport::Cross {
            let from = self.roll();
            for i in 0..self.robots.len() {
                let (id, k) = (self.robots[i].id, (from + i * if sport == Sport::Battle { 4 } else { 1 }) % racers::count(sport));
                let mut b = racers::ready(sport, k);
                crate::game::dress(&mut b, id);
                self.robots[i].fighter = self.hand_in(id, b).then_some(k);
            }
            return;
        }
        let all = levels_winners(self.room.level, self.homemade.as_ref().and_then(|h| h.0.winner));
        for i in 0..self.robots.len() {
            let (id, from) = (self.robots[i].id, self.roll());
            self.robots[i].sleepy = 0.35 + (from % 100) as f32 * 0.012;
            self.robots[i].plan = None;
            for k in 0..all.len() {
                let (n, d, s) = &all[(from / 100 + k) % all.len()];
                let mut b = d.build(*n);
                crate::game::dress(&mut b, id);
                if self.hand_in(id, b) { self.robots[i].plan = Some((d.clone(), *s)); break }
            }
        }
    }

    pub fn set_rules(&mut self, change: impl FnOnce(&mut Rules)) {
        if self.room.phase == Phase::Lobby {
            let was = self.room.rules.kind;
            change(&mut self.room.rules);
            let r = &mut self.room.rules;
            // Battles have places of their own, and everything goes there.
            let sport = r.kind.sport();
            if r.level != 0 && sport != sport_of(r.level) { r.level = 0 }
            if r.kind != was && sport != was.sport() {
                r.all_parts |= sport != Sport::Cross;
                r.drive_time = match sport { Sport::Cross => 60, Sport::Laps => 240, Sport::Battle | Sport::Hill => 120, Sport::Gold => 90, Sport::Sumo => 75, Sport::Football => 150 };
            }
            if self.room.rules.level != HOMEMADE { self.room.homemade = None }
            self.changed = true;
        }
    }

    pub fn hear(&mut self, from: u64, say: Say) {
        let known = self.room.players.iter().any(|p| p.id == from);
        match say {
            Say::Hello { version, name, paint } if !known => {
                let why = if version != VERSION { "Different versions of the game" } else if self.room.players.len() >= MOST { "The room is full" } else { "" };
                if why.is_empty() {
                    self.join(from, &name, paint);
                    self.out.push((Some(from), Tell::Welcome(from)));
                    // Where they are comes before what stands there.
                    self.out.push((Some(from), Tell::Room(self.room.clone())));
                    if let Some((p, _)) = &self.homemade { self.out.push((Some(from), Tell::Course(p.clone()))) }
                    if let Some(a) = &self.arena { self.out.push((Some(from), Tell::Machines(a.builds.clone()))) }
                } else {
                    self.out.push((Some(from), Tell::Refused(why.into())));
                }
            }
            _ if !known => {}
            Say::Hello { .. } => {}
            Say::Ready(build) => {
                let ok = match build { Some(b) => self.hand_in(from, b), None => self.room.phase != Phase::Build || self.builds.iter().any(|b| b.0 == from) };
                if let Some(p) = self.player(from) { p.ready = ok && !p.ready }
                self.changed = true;
            }
            Say::Draft(b) => { self.hand_in(from, b); }
            Say::Pad(p) => match self.pads.iter_mut().find(|q| q.0 == from) {
                Some(q) => q.1 = Pad::unpack(p),
                None => self.pads.push((from, Pad::unpack(p))),
            },
            Say::Chat(text) => {
                let text = oz_client::settings::sanitize(&text, 120);
                if !text.trim().is_empty() { self.out.push((None, Tell::Chat(from, text.trim().into()))) }
            }
            Say::Blueprint(mut b) => if b.tidy() && !b.parts.is_empty() && self.room.players.iter().any(|p| p.id == from) { self.out.push((None, Tell::Blueprint(from, b))) },
            Say::Paint(c) => if self.room.phase == Phase::Lobby && !self.room.players.iter().any(|p| p.paint == c) && c < 8 {
                if let Some(p) = self.player(from) { p.paint = c }
                self.changed = true;
            },
            Say::Rescue => {
                let m = self.room.players.iter().find(|p| p.id == from).and_then(|p| p.machine);
                if let (Some(m), Phase::Drive, Some(sim)) = (m, self.room.phase, self.arena.as_mut().and_then(|a| a.sim.as_mut())) && (m as usize) < sim.machines.len() { sim.rescue(m as usize) }
            }
            Say::Cheer(c) => self.out.push((None, Tell::Cheer(from, c % CHEERS.len() as u8))),
        }
    }

    /// Only machines that could have been built here are let in.
    fn hand_in(&mut self, from: u64, mut b: Build) -> bool {
        let owned = self.parts_level();
        let fair = self.room.phase == Phase::Build && b.tidy() && b.parts.iter().all(|p| p.def().unlock < owned) && crate::play::may_start(&b, self.course()).is_ok();
        if fair {
            self.builds.retain(|x| x.0 != from);
            self.builds.push((from, b));
        }
        fair
    }

    /// Parts with `unlock` below this may be used.
    pub fn parts_level(&self) -> u8 {
        parts_level(&self.room)
    }

    /// Host presses start (lobby), or everyone goes on.
    pub fn start(&mut self) {
        if matches!(self.room.phase, Phase::Lobby | Phase::Final) {
            for p in &mut self.room.players { (p.score, p.wins) = (0, 0) }
            self.room.round = 0;
            self.next_round();
        }
    }

    pub fn to_lobby(&mut self) {
        self.room.phase = Phase::Lobby;
        self.arena = None;
        for p in &mut self.room.players { p.ready = p.robot() }
        self.changed = true;
    }

    fn next_round(&mut self) {
        self.room.round += 1;
        self.arena = None;
        self.builds.clear();
        self.pads.clear();
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let count = levels::STORY as u64;
        // Surprises climb: early rounds early levels.
        let spread = (count / self.room.rules.rounds.max(1) as u64).max(1);
        let sport = self.room.rules.kind.sport();
        self.room.level = if sport != Sport::Cross {
            // One place after the other, from the chosen one or from anywhere.
            let all = levels::places(sport);
            let at = |n: u8| all.iter().position(|k| *k == n as usize).unwrap_or(0);
            let next = if self.room.rules.level != 0 { at(self.room.rules.level) + self.room.round as usize - 1 } else if self.room.round == 1 { (self.seed >> 33) as usize } else { at(self.room.level) + 1 };
            all[next % all.len()] as u8
        } else if self.room.rules.level == HOMEMADE { HOMEMADE } else if self.room.rules.level == 0 { ((self.room.round as u64 - 1) * spread + (self.seed >> 33) % spread + 1).min(count) as u8 } else { (self.room.rules.level as u64 + self.room.round as u64 - 2).min(if self.room.rules.level as usize > levels::STORY { levels::all().len() as u64 } else { count } - 1) as u8 + 1 };
        self.phase(Phase::Build, self.room.rules.build_time as f32);
        for p in &mut self.room.players { (p.gained, p.time, p.reach, p.machine) = (0, None, 0.0, None); (p.lasted, p.dealt, p.kills, p.left, p.points) = (0.0, 0, 0, 0, 0); }
        self.robots_build();
    }

    fn phase(&mut self, phase: Phase, time: f32) {
        (self.room.phase, self.room.left) = (phase, time);
        for p in &mut self.room.players { p.ready = p.robot() }
        self.changed = true;
    }

    pub fn tick(&mut self, dt: f32) {
        self.room.left -= dt;
        let everyone = self.room.players.iter().all(|p| p.ready);
        match self.room.phase {
            Phase::Lobby | Phase::Final => {}
            Phase::Build => {
                if everyone { self.room.left = self.room.left.min(0.0) }
                if self.room.left <= 0.0 { self.line_up() }
            }
            Phase::Drive => self.drive(dt),
            Phase::Score => {
                if everyone || self.room.left <= 0.0 {
                    if self.room.round >= self.room.rules.rounds { self.phase(Phase::Final, 0.0) } else { self.next_round() }
                }
            }
        }
        self.since_room += dt;
        if self.changed || self.since_room > 1.0 {
            self.changed = false;
            self.since_room = 0.0;
            self.out.push((None, Tell::Room(self.room.clone())));
        }
    }

    fn line_up(&mut self) {
        let bump = self.room.rules.bump || self.room.rules.kind == Match::Together;
        let n = self.builds.len();
        // Nobody built anything: on to the next one.
        if n == 0 { return self.score() }
        // Up to three abreast; without bumping they stand closer, so all can be seen.
        let lane = |i: usize| if bump { ((i % 3) as f32 - (n.min(3) - 1) as f32 * 0.5) * 8.0 } else { (i as f32 - (n - 1) as f32 * 0.5) * (12.0 / (n - 1).max(1) as f32).min(5.0) };
        let teams = self.room.rules.kind == Match::Football;
        for (i, b) in self.builds.iter_mut().enumerate() { if teams { crate::game::shirt(&mut b.1, i) } }
        let start: Vec<(Build, f32)> = self.builds.iter().enumerate().map(|(i, b)| (b.1.clone(), lane(i))).collect();
        for (i, (id, b)) in self.builds.clone().iter().enumerate() {
            if let Some(p) = self.player(*id) { (p.machine, p.parts) = (Some(i as u8), b.parts.len() as u16) }
        }
        self.out.push((None, Tell::Machines(start.iter().map(|b| b.0.clone()).collect())));
        self.runs += 1;
        // The machines beyond the third wait their turn behind; without room they pass through each other.
        let bump = bump && n <= 3;
        self.arena = Some(match &self.homemade {
            Some((_, l)) if self.room.level == HOMEMADE => Play::on(self.runs, crate::maker::OWN, crate::maker::OWN, l.clone(), start, usize::MAX, bump),
            _ => Play::new(self.runs, self.room.level as usize, start, usize::MAX, bump),
        });
        let (bell, laps) = (self.drive_time(), self.room.rules.laps);
        if let Some(a) = self.arena.as_mut().filter(|a| a.is_contest()) { a.terms(bell, laps) }
        self.starts = self.arena.iter().flat_map(|a| a.now.focus.iter().map(|f| f.x)).collect();
        self.phase(Phase::Drive, self.drive_time() + COUNTDOWN);
    }

    /// A long course needs longer, whatever the rules say.
    fn drive_time(&self) -> f32 {
        (self.room.rules.drive_time as f32).max(if self.room.rules.kind.sport() != Sport::Cross { 0.0 } else { self.course().length() * 0.3 })
    }

    fn drive(&mut self, dt: f32) {
        let time = self.drive_time();
        let Some(arena) = &mut self.arena else { return self.phase(Phase::Score, 1.0) };
        // Machines stand still until "go", so everybody's clock starts together.
        let gone = time - self.room.left;
        if gone > 0.0 {
            if let Some(sim) = &mut arena.sim {
                for p in &self.room.players {
                    let Some(m) = p.machine.map(|m| m as usize).filter(|m| *m < sim.machines.len()) else { continue };
                    let robot = self.robots.iter().find(|r| r.id == p.id);
                    if sim.contest.is_some() && robot.is_some() {
                        sim.machines[m].pad = if gone > 0.3 { racers::play(sim, m, 0.85 - 0.05 * m as f32) } else { Pad::default() };
                        racers::mind(sim, m);
                        continue;
                    }
                    sim.machines[m].pad = match robot {
                        Some(Robot { fighter: Some(f), .. }) => if gone > 0.5 { fighters::hunt(sim, m, fighters::ALL[*f].trigger) } else { Pad::default() },
                        Some(r) => r.plan.as_ref().filter(|_| gone > r.sleepy && arena.now.finished[m].is_none()).map_or(Pad::default(), |(d, s)| d.pad(*s, sim, m)),
                        None => self.pads.iter().find(|q| q.0 == p.id).map_or(Pad::default(), |q| q.1),
                    };
                }
            }
            arena.advance(dt, Pad::default());
        }
        self.since_frame += dt;
        if self.since_frame >= 1.0 / FRAMES {
            self.since_frame %= 1.0 / FRAMES;
            self.out.push((None, Tell::Frame(Frame::of(&arena.now, &std::mem::take(&mut arena.events)))));
        }
        for p in &mut self.room.players {
            let Some(m) = p.machine.map(|m| m as usize) else { continue };
            p.reach = p.reach.max(arena.now.focus[m].x - self.starts.get(m).copied().unwrap_or_default());
            if p.time.is_none() && let Some(t) = arena.now.finished[m] {
                p.time = Some(t);
                self.changed = true;
            }
        }
        if let Some(sim) = arena.sim.as_ref().filter(|s| s.is_battle()) {
            for p in &mut self.room.players {
                let Some(m) = p.machine.map(|m| m as usize).filter(|m| *m < sim.machines.len()) else { continue };
                let w = &sim.machines[m].wounds;
                let kills = w.kills as u8;
                self.changed |= p.kills != kills;
                (p.lasted, p.dealt, p.kills, p.left) = (w.out.map_or(sim.time, |o| o.0), w.dealt.min(60_000.0) as u16, kills, (sim.health(m) * 100.0).ceil() as u8);
            }
            // A moment to look at what is left. Alone there is nothing to wait for.
            let end = sim.ending().map(|e| e.time).or((sim.machines.len() == 1).then_some(1.0));
            if self.room.left <= 0.0 || end.is_some_and(|t| sim.time > t + 3.0) { self.score() }
            return;
        }
        if let Some(board) = &arena.now.board {
            for p in &mut self.room.players {
                let Some((m, row)) = p.machine.and_then(|m| Some((m, board.rows.get(m as usize)?))) else { continue };
                (p.points, p.reach) = (row.points as u16, if sport_of(self.room.level) == Sport::Laps { row.way.max(0) as f32 * 2.0 } else { p.reach });
                if board.winners.contains(&m) && p.time.is_none() { p.time = board.over }
            }
            let over = board.over;
            if self.room.left <= -4.0 || over.is_some_and(|t| arena.now.time > t + 3.5) { self.score() }
            return;
        }
        let done = self.room.players.iter().filter_map(|p| p.machine).all(|m| arena.now.finished[m as usize].is_some() || arena.now.fell[m as usize]);
        if self.room.left <= 0.0 || done {
            self.score();
        }
    }

    fn score(&mut self) {
        let kind = self.room.rules.kind;
        let board = self.arena.as_ref().and_then(|a| a.now.board.clone());
        let players = &mut self.room.players;
        let racers = players.iter().filter(|p| p.machine.is_some()).count();
        self.room.won = racers > 0 && players.iter().all(|p| p.machine.is_none() || p.time.is_some());
        if kind == Match::Together {
            let gain = if self.room.won { 10 } else { 0 };
            for p in players.iter_mut() { p.gained = gain; p.score += gain; p.wins += (gain > 0) as u8; }
        } else if let Some(board) = board {
            let sport = kind.sport();
            for p in players.iter_mut() {
                let Some(m) = p.machine else { continue };
                let (place, won) = (board.place(m as usize), board.winners.contains(&m));
                p.gained = match sport {
                    // A team wins, loses or draws together.
                    Sport::Football => if won { 10 } else if board.winners.is_empty() { 4 } else { 1 },
                    Sport::Gold | Sport::Hill if p.points == 0 => 0,
                    Sport::Laps if p.time.is_none() => u16::from(p.reach > 50.0) * 2,
                    _ if won => 10,
                    _ => [8, 7, 5, 4, 3, 2, 2, 1][place.min(7)],
                };
                p.score += p.gained;
                p.wins += won as u8;
            }
        } else if kind == Match::Battle {
            // The last one going, then who lasted longest; at the bell, who is in the best shape.
            let mut order: Vec<usize> = (0..players.len()).filter(|i| players[*i].machine.is_some()).collect();
            order.sort_by(|a, b| { let (a, b) = (&players[*a], &players[*b]); b.time.is_some().cmp(&a.time.is_some()).then(b.lasted.total_cmp(&a.lasted)).then(b.left.cmp(&a.left)).then(b.dealt.cmp(&a.dealt)) });
            for (place, i) in order.into_iter().enumerate() {
                let p = &mut players[i];
                let alive = p.left > 0;
                p.gained = if place == 0 && alive { 10 } else { [6, 5, 4, 3, 2, 1, 1, 1][place.min(7)] } + 2 * p.kills as u16;
                p.score += p.gained;
                p.wins += (place == 0 && alive) as u8;
            }
        } else {
            // Those who arrived come first, then by distance.
            let mut order: Vec<usize> = (0..players.len()).filter(|i| players[*i].machine.is_some()).collect();
            let key = |p: &Player| match (p.time, kind) {
                (Some(t), Match::Thrifty) => (0, p.parts as f32 + t * 0.001),
                (Some(t), _) => (0, t),
                (None, _) => (1, -p.reach),
            };
            order.sort_by(|a, b| key(&players[*a]).partial_cmp(&key(&players[*b])).unwrap_or(std::cmp::Ordering::Equal));
            for (place, i) in order.into_iter().enumerate() {
                let p = &mut players[i];
                p.gained = if p.time.is_some() { [10, 7, 5, 4, 3, 2, 2, 2][place.min(7)] } else { u16::from(p.reach > 5.0) };
                p.score += p.gained;
                p.wins += (place == 0 && p.time.is_some()) as u8;
            }
        }
        self.phase(Phase::Score, 12.0);
    }
}

pub const COUNTDOWN: f32 = 3.0;

/// Machines seen to win a level, with the level they were made for.
fn levels_winners(level: u8, homemade: Option<usize>) -> Vec<(u8, Design, Style)> {
    let all = oz_brick::proven::all();
    if level == HOMEMADE {
        // On an unknown road: what won it before, or a few all-rounders.
        return match homemade.and_then(|w| all.get(w)) { Some(w) => vec![w.clone()], None => all.iter().filter(|w| [5, 9, 14].contains(&w.0)).cloned().collect() };
    }
    all.into_iter().filter(|w| w.0 == level).collect()
}

pub fn parts_level(room: &Room) -> u8 {
    if room.rules.all_parts || room.rules.kind.sport() != Sport::Cross || room.level == 0 || room.level == HOMEMADE || crate::game::is_puzzle(room.level as usize) { u8::MAX } else { levels::means(room.level).max(6) }
}

pub enum Link {
    Host(Box<Lobby<Say, Tell>>, Box<Party>),
    Guest(Box<Attempt<Tell, Say>>, bool),
}

/// A seat at the table, host or guest.
pub struct Online {
    pub link: Link,
    pub room: Room,
    pub me: u64,
    pub trouble: Option<String>,
    /// Who said what, their colour, and how long ago.
    pub talk: Vec<(String, u8, String, f32)>,
    /// Blueprints shared in this room, newest first, and by whom.
    pub gifts: Vec<(String, Build)>,
    /// Grows with every new line.
    pub said: usize,
    pub course: Option<Plan>,
    since_ping: f32,
    /// Set when machines are on the mat and a scene is wanted.
    pub machines: Option<Vec<Build>>,
    pub frames: Vec<Frame>,
    since_pad: f32,
    since_draft: f32,
    peers: Vec<(u64, oz_net::PeerId)>,
    next: u64,
}

impl Online {
    pub fn host(s: &Settings) -> Result<Self, String> {
        let boards = s.public_lobby.then(Boards::chosen);
        let lobby = Lobby::open(PORT, boards).map_err(|e| format!("Could not open a room: {e}"))?;
        Ok(Self::with(lobby, s))
    }

    fn with(lobby: Lobby<Say, Tell>, s: &Settings) -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64);
        let party = Party::new(&s.name, s.paint, seed);
        Self { room: party.room.clone(), link: Link::Host(Box::new(lobby), Box::new(party)), me: HOST, trouble: None, talk: Vec::new(), gifts: Vec::new(), said: 0, course: None, since_ping: 0.0, machines: None, frames: Vec::new(), since_pad: 0.0, since_draft: 0.0, peers: Vec::new(), next: 1 }
    }

    /// A room on this computer only, with robots to race.
    pub fn practice(s: &Settings, robots: usize) -> Result<Self, String> {
        let lobby = Lobby::open(0, None).map_err(|e| format!("Could not open a room: {e}"))?;
        let mut o = Self::with(lobby, s);
        if let Some(p) = o.party() { for _ in 0..robots { p.add_robot(); } }
        Ok(o)
    }

    /// The host sends somebody away.
    pub fn kick(&mut self, id: u64) {
        let Link::Host(lobby, party) = &mut self.link else { return };
        if id == HOST { return }
        if let Some(i) = self.peers.iter().position(|p| p.0 == id) {
            let peer = self.peers.remove(i).1;
            lobby.host.send(peer, &Tell::Refused("The host took you out of the room".into()));
            lobby.host.flush();
            lobby.host.kick(peer);
        }
        party.leave(id);
    }

    pub fn join(target: &str) -> Result<Self, String> {
        let attempt = Attempt::join(target.trim(), Boards::chosen()).map_err(|e| format!("That did not work: {e}"))?;
        Ok(Self { link: Link::Guest(Box::new(attempt), false), room: Room::default(), me: u64::MAX, trouble: None, talk: Vec::new(), gifts: Vec::new(), said: 0, course: None, since_ping: 0.0, machines: None, frames: Vec::new(), since_pad: 0.0, since_draft: 0.0, peers: Vec::new(), next: 1 })
    }

    pub fn is_host(&self) -> bool {
        matches!(self.link, Link::Host(..))
    }

    pub fn code(&self) -> Option<String> {
        match &self.link { Link::Host(l, _) => Some(l.code().map_or_else(|| format!("127.0.0.1:{}", l.port()), str::to_string)), Link::Guest(..) => None }
    }

    pub fn status(&self) -> String {
        match &self.link {
            Link::Host(..) => "Waiting for friends".into(),
            Link::Guest(a, _) => match a.progress() {
                Progress::LookingUp => "Looking for the room...".into(),
                Progress::Connecting => "Found it. Connecting...".into(),
                Progress::Connected => "Connected".into(),
                Progress::Failed(why) => { let low = why.to_lowercase(); let mut low = low.chars(); low.next().map_or(String::new(), |c| c.to_uppercase().chain(low).collect()) }
            },
        }
    }

    pub fn mine(&self) -> Option<&Player> {
        self.room.players.iter().find(|p| p.id == self.me)
    }

    pub fn say(&mut self, say: Say) {
        match &mut self.link {
            Link::Host(_, party) => party.hear(HOST, say),
            Link::Guest(a, _) => if matches!(say, Say::Pad(_)) { a.client.send_latest(&say) } else { a.client.send(&say) },
        }
    }

    pub fn party(&mut self) -> Option<&mut Party> {
        match &mut self.link { Link::Host(_, p) => Some(p), Link::Guest(..) => None }
    }

    /// Once a frame. `pad` is this player's controller, `draft` their bench.
    pub fn update(&mut self, dt: f32, pad: Pad, draft: Option<&Build>, s: &Settings) {
        self.since_pad += dt;
        self.since_draft += dt;
        if self.room.phase == Phase::Drive && self.since_pad > 1.0 / 30.0 {
            self.since_pad = 0.0;
            self.say(Say::Pad(pad.pack()));
        }
        if self.room.phase == Phase::Build && self.since_draft > 5.0 && let Some(b) = draft {
            self.since_draft = 0.0;
            self.say(Say::Draft(b.clone()));
        }
        self.talk.iter_mut().for_each(|c| c.3 += dt);
        self.since_ping += dt;
        if self.since_ping > 2.0 && let Link::Host(lobby, party) = &mut self.link {
            self.since_ping = 0.0;
            for (id, peer) in &self.peers {
                if let (Some(t), Some(p)) = (lobby.host.round_trip(*peer), party.room.players.iter_mut().find(|p| p.id == *id)) { p.ping = t.as_millis().min(9999) as u16 }
            }
            party.changed = true;
        }
        let mut heard = Vec::new();
        match &mut self.link {
            Link::Host(lobby, party) => {
                for e in lobby.poll() {
                    match e {
                        HostEvent::Connected(peer) => { self.peers.push((self.next, peer)); self.next += 1; }
                        HostEvent::Disconnected(peer) => if let Some(i) = self.peers.iter().position(|p| p.1 == peer) { party.leave(self.peers.remove(i).0) },
                        HostEvent::Message(peer, say) => if let Some(p) = self.peers.iter().find(|p| p.1 == peer) { party.hear(p.0, say) },
                    }
                }
                party.tick(dt);
                for (to, tell) in std::mem::take(&mut party.out) {
                    let latest = matches!(tell, Tell::Frame(_));
                    for (id, peer) in &self.peers {
                        if to.is_none_or(|t| t == *id) && party.room.players.iter().any(|p| p.id == *id) || matches!(tell, Tell::Refused(_)) && to == Some(*id) {
                            if latest { lobby.host.send_latest(*peer, &tell) } else { lobby.host.send(*peer, &tell) }
                        }
                    }
                    if to.is_none_or(|t| t == HOST) { heard.push(tell) }
                }
                lobby.host.flush();
            }
            Link::Guest(a, greeted) => {
                for e in a.poll() {
                    match e {
                        ClientEvent::Message(t) => heard.push(t),
                        ClientEvent::Disconnected => self.trouble = Some("The host has left".into()),
                    }
                }
                if !*greeted && a.progress() == Progress::Connected {
                    *greeted = true;
                    a.client.send(&Say::Hello { version: VERSION, name: s.name.clone(), paint: s.paint });
                }
                if let Progress::Failed(_) = a.progress() && self.trouble.is_none() {
                    self.trouble = Some(self.status_text());
                }
                if let Link::Guest(a, _) = &mut self.link { a.client.flush() }
            }
        }
        for t in heard {
            match t {
                Tell::Welcome(id) => self.me = id,
                Tell::Refused(why) => self.trouble = Some(why),
                Tell::Room(r) => {
                    // Comings and goings are news; everybody works them out for themselves.
                    if !self.room.players.is_empty() {
                        let old = std::mem::take(&mut self.room.players);
                        for p in &r.players { if !p.robot() && !old.iter().any(|o| o.id == p.id) { self.line(String::new(), p.paint, format!("{} sits down", p.name)) } }
                        for o in &old { if !o.robot() && !r.players.iter().any(|p| p.id == o.id) { self.line(String::new(), o.paint, format!("{} has left", o.name)) } }
                    }
                    self.room = r;
                }
                Tell::Course(mut p) => { p.tidy(); self.course = Some(p) }
                Tell::Chat(who, text) => { let (name, paint) = self.who(who); self.line(name, paint, text) }
                Tell::Blueprint(who, mut b) => if b.tidy() {
                    let (name, paint) = self.who(who);
                    b.name = oz_client::settings::sanitize(&b.name, 24);
                    self.line(name.clone(), paint, format!("shared the blueprint \"{}\"", b.name));
                    self.gifts.retain(|g| g.1.name != b.name || g.0 != name);
                    self.gifts.insert(0, (name, b));
                    self.gifts.truncate(12);
                }
                Tell::Machines(mut m) => if m.iter_mut().all(Build::tidy) { self.machines = Some(m) },
                Tell::Frame(f) => self.frames.push(f),
                Tell::Cheer(who, what) => {
                    let (name, paint) = self.who(who);
                    self.line(name, paint, CHEERS[what as usize % CHEERS.len()].into());
                }
            }
        }
    }

    fn who(&self, id: u64) -> (String, u8) {
        self.room.players.iter().find(|p| p.id == id).map_or((String::new(), 0), |p| (p.name.clone(), p.paint))
    }

    fn line(&mut self, who: String, paint: u8, what: String) {
        self.talk.push((who, paint, what, 0.0));
        self.said += 1;
        if self.talk.len() > 30 { self.talk.remove(0); }
    }

    fn status_text(&self) -> String {
        self.status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_brick::{control::Ctl, proven};

    fn settings(name: &str) -> Settings {
        Settings { name: name.into(), ..Settings::default() }
    }

    #[test]
    fn a_friend_finds_the_room_by_nothing_but_its_code() {
        let (a, b) = (settings("Ann"), settings("Bo"));
        let mut host = Online::with(Lobby::open(0, Some(Boards::chosen())).unwrap(), &a);
        let code = host.code().unwrap();
        assert!(oz_net::rendezvous::normalize_code(&code).is_some(), "{code} is a code, not an address");
        let mut guest = Online::join(&code).unwrap();
        let start = std::time::Instant::now();
        while host.room.players.len() < 2 || guest.mine().is_none() {
            host.update(0.01, Pad::default(), None, &a);
            guest.update(0.01, Pad::default(), None, &b);
            assert!(start.elapsed().as_secs() < 30, "{} {}", host.status(), guest.status());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn two_players_build_race_and_score_over_the_network() {
        let mut host = Online::with(Lobby::open(0, None).unwrap(), &settings("Ann"));
        let mut guest = Online::join(&host.code().unwrap()).unwrap();
        let (a, b) = (settings("Ann"), settings("Bo"));
        let mut pads = [Pad::default(); 2];
        let mut frames = 0;
        let mut seen = Vec::new();
        for i in 0..40_000 {
            host.update(1.0 / 60.0, pads[0], None, &a);
            guest.update(1.0 / 60.0, pads[1], None, &b);
            if guest.room.phase != *seen.last().unwrap_or(&Phase::Final) { seen.push(guest.room.phase) }
            match host.room.phase {
                Phase::Lobby if host.room.players.len() == 2 => {
                    let p = host.party().unwrap();
                    p.set_rules(|r| { r.level = 1; r.rounds = 1; r.drive_time = 20; });
                    p.start();
                }
                Phase::Build if i % 30 == 0 => {
                    let win = proven::all()[0].1.build(1);
                    if host.mine().is_some_and(|p| !p.ready) { host.say(Say::Ready(Some(win.clone()))) }
                    if guest.room.phase == Phase::Build && guest.mine().is_some_and(|p| !p.ready) { guest.say(Say::Ready(Some(win))) }
                }
                Phase::Drive => {
                    // Bo holds the throttle, Ann forgets to.
                    pads[1] = Pad::default().with(Ctl::LUp, 1.0);
                    frames += guest.frames.len();
                    guest.frames.clear();
                    host.frames.clear();
                }
                Phase::Final => break,
                _ => {}
            }
            if i % 4 == 0 { std::thread::sleep(std::time::Duration::from_millis(1)) }
        }
        assert_eq!(host.room.phase, Phase::Final, "saw {seen:?}");
        for _ in 0..200 { host.update(0.02, pads[0], None, &a); guest.update(0.02, pads[1], None, &b); std::thread::sleep(std::time::Duration::from_millis(1)); }
        assert!(frames > 20, "{frames} frames");
        let score = |n: &str| guest.room.players.iter().find(|p| p.name == n).unwrap().score;
        assert!(score("Bo") == 10 && score("Ann") == 0, "Bo {} Ann {}", score("Bo"), score("Ann"));
    }

    #[test]
    fn robots_build_drive_and_win_without_help() {
        let mut o = Online::practice(&settings("Ann"), 3).unwrap();
        let s = settings("Ann");
        let p = o.party().unwrap();
        p.set_rules(|r| { r.level = 3; r.rounds = 1; r.build_time = 30; r.drive_time = 40 });
        assert_eq!(p.room.players.len(), 4);
        p.start();
        assert_eq!(p.builds.len(), 3, "each has built something");
        o.say(Say::Ready(Some(oz_brick::proven::all()[0].1.build(1))));
        for _ in 0..60 * 60 { o.update(1.0 / 60.0, Pad::default(), None, &s); if o.room.phase == Phase::Score { break } }
        assert_eq!(o.room.phase, Phase::Score);
        assert!(o.room.players.iter().filter(|p| p.robot() && p.time.is_some()).count() >= 2, "{:?}", o.room.players);
        let first = o.room.table()[0];
        assert!(first.robot() && first.score == 10 && first.wins == 1);
        // Nobody who watched needs to press anything for them.
        assert_eq!(o.room.waiting(), 1);
    }

    #[test]
    fn a_homemade_level_travels_to_guests_and_is_raced() {
        let mut host = Online::with(Lobby::open(0, None).unwrap(), &settings("Ann"));
        let mut guest = Online::join(&host.code().unwrap()).unwrap();
        let (a, b) = (settings("Ann"), settings("Ann"));
        host.party().unwrap().set_homemade(Plan { name: "Round the houses".into(), ..Plan::default() });
        for i in 0..4000 {
            host.update(0.02, Pad::default(), None, &a);
            guest.update(0.02, Pad::default(), None, &b);
            if i == 1500 { guest.say(Say::Chat("hello there".into())); guest.say(Say::Blueprint(oz_brick::proven::all()[0].1.build(40))); host.party().unwrap().start(); }
            if host.room.phase == Phase::Drive { break }
            if i > 1500 && host.room.phase == Phase::Build { for o in [&mut host, &mut guest] { if o.mine().is_some_and(|p| !p.ready) { o.say(Say::Ready(Some(oz_brick::proven::all()[0].1.build(1)))) } } }
            std::thread::sleep(std::time::Duration::from_micros(300));
        }
        assert_eq!((host.room.phase, host.room.level), (Phase::Drive, HOMEMADE));
        assert_eq!(guest.course.as_ref().map(|p| p.name.as_str()), Some("Round the houses"));
        assert_eq!(guest.mine().unwrap().name, "Ann 2", "the same name twice gets a number");
        assert_ne!(guest.room.players[0].paint, guest.room.players[1].paint);
        assert!(host.talk.iter().any(|t| t.0 == "Ann 2" && t.2 == "hello there"));
        assert!(host.gifts.len() == 1 && host.gifts[0].0 == "Ann 2" && guest.gifts.len() == 1, "blueprints reach everyone");
        // The host may send people away.
        let id = guest.me;
        host.kick(id);
        for _ in 0..100 { host.update(0.02, Pad::default(), None, &a); guest.update(0.02, Pad::default(), None, &b); std::thread::sleep(std::time::Duration::from_millis(1)) }
        assert_eq!(host.room.players.len(), 1);
        assert!(guest.trouble.is_some());
    }

    #[test]
    fn the_referee_turns_away_what_is_not_fair() {
        let mut p = Party::new("Ann", 0, 1);
        p.set_rules(|r| r.level = 1);
        p.start();
        assert_eq!(p.room.level, 1);
        let mut b = proven::all()[0].1.build(1);
        assert!(p.hand_in(HOST, b.clone()));
        b.parts[0].kind = oz_brick::catalog::kind("rocket");
        assert!(!p.hand_in(HOST, b), "rockets are not out yet on level 1");
        assert!(!p.hand_in(HOST, Build::default()), "an empty mat is no machine");
        // A stranger's messages are ignored until they say hello.
        p.hear(9, Say::Ready(None));
        p.hear(9, Say::Hello { version: 99, name: "x".into(), paint: 0 });
        assert_eq!(p.room.players.len(), 1);
    }

    #[test]
    fn a_match_climbs_through_its_rounds() {
        let mut p = Party::new("Ann", 0, 5);
        p.set_rules(|r| { r.rounds = 3; r.build_time = 1; r.drive_time = 2; });
        p.start();
        let mut levels = Vec::new();
        for _ in 0..60 * 60 {
            if levels.last() != Some(&p.room.level) { levels.push(p.room.level) }
            p.tick(1.0 / 60.0);
            p.out.clear();
            if p.room.phase == Phase::Final { break }
        }
        assert_eq!(p.room.phase, Phase::Final);
        assert!(levels.windows(2).all(|w| w[0] < w[1]) && levels.len() == 3, "{levels:?}");
    }

    #[test]
    fn robots_fight_until_one_is_left() {
        let mut p = Party::new("Ann", 0, 11);
        p.set_rules(|r| { r.kind = Match::Battle; r.rounds = 1; r.build_time = 1; r.drive_time = 60; });
        assert!(p.room.rules.all_parts && p.room.rules.level == 0);
        for _ in 0..3 { assert!(p.add_robot()) }
        p.start();
        assert!(p.room.level as usize >= oz_brick::levels::arenas::FIRST);
        for _ in 0..80 * 30 {
            p.tick(1.0 / 30.0);
            p.out.clear();
            if p.room.phase == Phase::Score { break }
        }
        assert_eq!(p.room.phase, Phase::Score);
        let robots: Vec<&Player> = p.room.players.iter().filter(|q| q.robot()).collect();
        assert!(robots.iter().all(|r| r.machine.is_some() && r.lasted > 1.0));
        assert!(robots.iter().map(|r| r.dealt as u32).sum::<u32>() > 100);
        assert!(robots.iter().any(|r| r.gained >= 6));
        // Back to racing, and the arenas are gone again.
        p.to_lobby();
        p.set_rules(|r| r.level = 203);
        assert_eq!(p.room.rules.level, 203);
        p.set_rules(|r| r.kind = Match::Race);
        assert_eq!(p.room.rules.level, 0);
    }

    #[test]
    fn every_kind_of_game_is_played_and_scored_among_robots() {
        for kind in [Match::Prix, Match::Gold, Match::Hill, Match::Sumo, Match::Football] {
            let mut p = Party::new("Ann", 0, 7);
            p.set_rules(|r| { r.kind = kind; });
            p.set_rules(|r| { r.rounds = 1; r.build_time = 1; r.drive_time = if kind == Match::Prix { 200 } else { 60 }; r.laps = 1; });
            for _ in 0..3 { assert!(p.add_robot()) }
            p.start();
            assert_eq!(sport_of(p.room.level), kind.sport());
            for _ in 0..260 * 30 {
                p.tick(1.0 / 30.0);
                p.out.clear();
                if p.room.phase == Phase::Score { break }
            }
            assert_eq!(p.room.phase, Phase::Score, "{kind:?} never ends");
            let robots: Vec<&Player> = p.room.players.iter().filter(|q| q.robot()).collect();
            assert!(robots.iter().all(|r| r.machine.is_some()), "{kind:?}");
            assert!(robots.iter().map(|r| r.gained as u32).sum::<u32>() > 0, "{kind:?}: nobody gets anything");
            if matches!(kind, Match::Prix) { assert!(robots.iter().any(|r| r.time.is_some()), "nobody got round") }
            // Back to crossing gaps: the level goes back as well.
            p.to_lobby();
            p.set_rules(|r| r.kind = Match::Race);
            assert_eq!(p.room.rules.level, 0);
        }
    }

    #[test]
    fn whoever_leaves_lets_go_of_the_throttle() {
        let mut p = Party::new("Ann", 0, 3);
        p.hear(5, Say::Hello { version: VERSION, name: "Bob".into(), paint: 255 });
        assert!(p.room.players[1].paint < 8);
        // Where everybody is has to be known before the machines arrive.
        let told: Vec<&Tell> = p.out.iter().filter(|o| o.0 == Some(5)).map(|o| &o.1).collect();
        assert!(matches!(told[..], [Tell::Welcome(5), Tell::Room(_), ..]));
        p.set_rules(|r| { r.level = 1; r.drive_time = 60; });
        p.start();
        let build = proven::all()[0].1.build(1);
        for id in [HOST, 5] { p.hear(id, Say::Ready(Some(build.clone()))) }
        p.tick(0.02);
        assert_eq!(p.room.phase, Phase::Drive);
        for _ in 0..300 { p.hear(5, Say::Pad([255; 20])); p.tick(1.0 / 60.0); }
        let pads = |p: &Party| p.arena.as_ref().unwrap().sim.as_ref().unwrap().machines.iter().filter(|m| m.pad != Pad::default()).count();
        assert_eq!(pads(&p), 1);
        p.leave(5);
        p.tick(1.0 / 60.0);
        assert_eq!(pads(&p), 0);
    }

    /// Messages in any order from people who may not even be in the room, and people coming and
    /// going at the worst moment.
    #[test]
    fn nothing_anybody_says_upsets_the_referee() {
        std::thread::scope(|s| for seed in 1..=8_u64 { s.spawn(move || {
            let mut l = crate::monkey::Luck(seed * 7_368_787);
            let mut p = Party::new("Ann", 0, seed);
            p.set_rules(|r| { r.kind = Match::ALL[l.roll(9)]; r.rounds = 2; r.build_time = 2; r.drive_time = 4; });
            let good = proven::all()[0].1.build(1);
            for _ in 0..1200 {
                let from = l.roll(11) as u64;
                let mut b = good.clone();
                match l.roll(9) {
                    0 => b.next = u32::MAX, 1 => b.channels.clear(), 2 => b.parts[0].tune = f32::NAN, 3 => b.wires[0].from = oz_brick::build::Source::Channel(200), 4 => { b.parts[1].id = b.parts[0].id }, 5 => b.parts[0].at.x = i32::MAX, 6 => b.parts[0].rot = 77, 7 => b = Build::default(), _ => {}
                }
                let say = match l.roll(14) {
                    0 | 1 => Say::Hello { version: VERSION - (l.roll(8) == 0) as u16, name: ["", "Ann", "\u{202e}\n日本", "a very long name that goes on and on and on"][l.roll(4)].into(), paint: l.number() as u8 },
                    2 | 3 => Say::Ready(Some(b)), 4 => Say::Ready(None), 5 => Say::Draft(b), 6 | 7 => Say::Pad([l.number() as u8; 20]), 8 => Say::Cheer(l.number() as u8), 9 => Say::Chat("\u{0}x".repeat(l.roll(300))), 10 => Say::Blueprint(b), 11 => Say::Paint(l.number() as u8), _ => Say::Rescue,
                };
                p.hear(from, say);
                match l.roll(60) { 0 => p.leave(1 + l.roll(10) as u64), 1 => p.start(), 2 => p.to_lobby(), 3 => { p.add_robot(); } _ => {} }
                p.tick([0.0, 1.0 / 60.0, 0.1, 0.5][l.roll(4)]);
                assert!(p.room.players.len() <= MOST && p.room.players.iter().any(|q| q.id == HOST));
                for (_, tell) in p.out.drain(..) {
                    if let Tell::Machines(m) = tell { for mut b in m { let was = b.clone(); assert!(b.tidy() && b == was, "nothing odd is handed on") } }
                }
            }
        }); });
    }

    #[test]
    fn a_frame_for_other_machines_is_left_alone() {
        let build = proven::all()[0].1.build(1);
        let one = Play::new(1, 1, vec![(build.clone(), 0.0)], 0, false);
        let mut two = Play::remote(2, 1, vec![build.clone(), build], 0);
        let was = two.now.clone();
        let mut f = Frame::of(&one.now, &[]);
        f.time = 9.0;
        two.receive(&f);
        two.receive(&Frame::default());
        assert_eq!(two.now, was);
    }
}
