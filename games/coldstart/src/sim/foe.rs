//! The others: how they look for you, come for you, strike, and break. Thought about only on the
//! machine that keeps the world; everywhere else they are shown as it says.

use super::{
    arrive::Comes,
    body::{flat, toward, xz},
    game::{Blow, Game, Phase, Shot, ShotKind, Tell, Who, Whose},
    path::{Search, Way, looks_for},
    places::What,
};
use crate::data::{
    cues::Cue,
    foes::{Attack, Build, Habit, How, Kind, Twist},
    stuff::Element,
};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// Who it is for, and who against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    /// Against everybody.
    Wild,
    /// Against you, and against those.
    Rustler,
    Friend,
}

/// What somebody who goes along was told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Heel {
    /// To come along.
    #[default]
    Follows,
    /// To wait there. When everybody has gone they go home.
    Waits,
    /// They are on their way home.
    Leaves,
}

/// What it is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Mood { Idle, Walk, Look, Hunt, Wind, Act, Rest, Stagger, Dead }

/// Metres they reach into a car, to whoever sits there.
const LEANS_IN: f32 = 0.25;

/// Whom it is after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Hero(Who),
    Foe(u32),
}

/// What it has in its head. Never leaves the machine that keeps the world.
#[derive(Clone, Debug, Default)]
pub struct Mind {
    pub target: Option<Target>,
    pub goal: Option<Vec3>,
    /// Seconds since the target was last seen.
    pub lost: f32,
    pub way: Way,
    way_for: Vec3,
    way_age: f32,
    think: f32,
    stuck: f32,
    /// Seconds it has been in somebody else and could not get out of them.
    pub(super) pressed: f32,
    /// How shaken it is, against its poise.
    pub shake: f32,
    push: Vec2,
    fall: f32,
    /// Seconds until it may strike again.
    pub wait: f32,
    turns: f32,
    /// It came for you, out of the dark, and does not go home.
    pub hunter: bool,
    pub leader: Who,
    swinging_at: Option<What>,
    done: bool,
    /// It has what it came for, and wants to be somewhere else.
    pub flees: bool,
    /// Tokens it carries that were somebody's, or ought to be.
    pub holds: u16,
    /// It is on its way somewhere and minds nobody, until somebody minds it.
    pub calm: bool,
    /// It has been stood up again once: it leaves nothing, and stays down the next time.
    pub raised: bool,
    /// There is no end of it: made by the dozen, or got up again. Nobody learns anything from it.
    pub again: bool,
    /// It has got up again once, and how many it has seen fall.
    rose: bool,
    mourned: u8,
    /// Where it last left a fire.
    lit: Vec3,
    /// Whose fire or acid clings to it.
    lit_by: Option<Who>,
    /// It came out of the gates of the Pit.
    pub pit: bool,
    /// Where it was before it noticed anybody, and that it is on its way back there.
    pub home: Option<Vec3>,
    pub returns: bool,
    /// Seconds it has been after somebody without getting near them, and for how many of these they were too far off.
    chases: f32,
    apart: f32,
    /// Seconds for which it has had enough of running after what is far off.
    pub tired: f32,
    /// What its sirens have taken.
    horns: f32,
    /// How often it has lost its temper.
    fury: u8,
}

/// The last thing that hit somebody, as everybody is to see it: how they flinch, and how they go down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Felt {
    /// How many there were, so that one tells a new one.
    pub count: u8,
    /// Which way it threw them, on the ground.
    pub way: Vec2,
    /// How high up it was, from the feet at 0 to the top at 1, and how far to their right in metres.
    pub high: f32,
    pub aside: f32,
    /// How hard, for what stands so fast: 1 throws them back.
    pub hard: f32,
    pub head: bool,
}

/// How hard a hit has to be, for somebody it kills, to take off what it hit.
pub const TAKES_OFF: f32 = 0.7;

/// One of them.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Foe {
    pub id: u32,
    pub kind: Kind,
    pub twist: Option<Twist>,
    pub level: u8,
    pub side: Side,
    pub at: Vec3,
    pub yaw: f32,
    pub health: f32,
    pub most: f32,
    /// What is left of its plate, from 0 to 1.
    pub plate: f32,
    pub mood: Mood,
    pub t: f32,
    pub attack: u8,
    /// Where a beam points.
    pub aim: Vec3,
    /// Seconds left of each [`Element`].
    pub ills: [f32; 5],
    pub name: Option<String>,
    pub quest: Option<u32>,
    /// How many of its sirens are broken.
    pub broken: u8,
    #[serde(skip)]
    pub mind: Mind,
    /// How it came into the world, and seconds since.
    pub comes: Comes,
    pub age: f32,
    /// What hit it last.
    pub felt: Felt,
    /// Somebody beats time for it: seconds left of going faster.
    pub spurred: f32,
    /// What one that is a friend was told to do, and the seat of a car it sits in.
    pub heel: Heel,
    pub rides: Option<(u32, u8)>,
}

/// How many places are looked at in one step by all who look for a way: a millisecond's worth at the most. After so
/// many steps without going on with it somebody has given it up, and they begin anew when the goal has moved so far (m).
const LOOKS_A_STEP: usize = 45;
const SEEKS_ALONE: u64 = 8;
const TURNS_ROUND: f32 = 6.0;
/// Seconds until somebody who found no way looks for one again.
const NO_WAY_WAITS: f32 = 1.8;
/// How much room one that flies asks for from its feet up, in metres.
const FLIES_TALL: f32 = 1.5;
/// Seconds one lies there before it is gone.
const LIES: f32 = 9.0;
/// How fast one falls, in metres a second for each second; from how many metres a second on that is heard; and
/// how soon one that lies there slides no further, a second.
const FALLS: f32 = 15.0;
const HEARD_TO_FALL: f32 = 4.0;
const LIES_STILL: f32 = 3.5;
/// Metres behind at which a friend stops looking for somebody, and at which it leaves a fight.
const FOLLOWS_ON: f32 = 12.0;
const LETS_GO: f32 = 26.0;
/// Metres a friend keeps behind, how near is in the way, and how far they look after somebody.
const KEEPS_BEHIND: f32 = 4.6;
const STEPS_BACK: f32 = 1.9;
const SEES_OFF: f32 = 9.0;
/// Seconds a friend sits it out.
const FRIEND_SITS: f32 = 22.0;
/// Seconds a lunge lasts, unless it goes further than this fast in metres a second; and a beam.
const LUNGE: f32 = 0.3;
const LUNGE_PACE: f32 = 20.0;
/// From how many metres on it is a charge: whoever runs into a wall like that needs a moment.
const CHARGE: f32 = 8.0;
/// Metres to everybody from which a thief has got away with it.
const AWAY: f32 = 62.0;
/// Metres further those go who only pass, while somebody still sees them.
const GOES_ON: f32 = 24.0;
/// How near one may come to those who are only passing.
const BUMPED: f32 = 1.5;
/// What a parcel falls with, in metres a second for each second.
const PARCEL_FALLS: f32 = 13.0;
const BEAM: f32 = 1.5;
/// Degrees a second it turns while it is about to strike: this is what stepping aside is for.
const TURNS: f32 = 2.6;
/// For how much of the time before a blow it still turns after whom it is meant for.
const AIMS_FOR: f32 = 0.75;
/// How far one that has lost you still looks, in seconds.
const FORGETS: f32 = 9.0;
/// How much of a noise comes through a wall, and how much better those hear who see nothing.
const THROUGH_WALLS: f32 = 0.5;
const BLIND_HEARS: f32 = 1.8;
/// How much further than others a noise reaches one of these.
fn ears(k: Kind) -> f32 { if k.has(Habit::Blind) { BLIND_HEARS } else { k.senses().ears } }
/// Metres from which it matters whether a wall is between two of them.
const HANDS_REACH: f32 = 12.0;
/// How wide and tall the large ones are where there is room (m); those are never met in a house. After so many seconds without
/// getting on they squeeze through.
const BROAD: f32 = 1.0;
const HIGH: f32 = 3.0;
const SQUEEZES_AFTER: f32 = 1.2;
/// How near somebody has to be for it to mind them whatever happened before (m).
const STILL_MINDS: f32 = 12.0;
/// Seconds one that is too far off is still run after; seconds without getting near them until it is enough; how far from
/// where it lives it lets itself be led, of how far it follows; and seconds until it runs after anybody far off again.
const GIVES_UP_AFTER: f32 = 1.8;
const CHASES_FOR: f32 = 22.0;
const STRAYS: f32 = 2.2;
const TIRED_FOR: f32 = 12.0;
/// How much further and longer those go who came out of the black for somebody, and from how far off (m) they do not guess any more.
const HUNTERS_FURTHER: f32 = 1.5;
const HUNTS_TO: f32 = 75.0;
/// How fast one goes home, of how fast it runs; seconds after which a stroll is over, wherever it has got; how often one
/// outside goes further than round the corner.
const BACK_AT: f32 = 0.4;
const STROLLS_FOR: f32 = 60.0;
const ROAMS: f32 = 0.4;
/// Seconds one as tall as a house only calls at whom it has found, before it does anything else.
const CRIER_STANDS: f32 = 2.5;
/// How much more of them there is to a great one than stands in its facts, and how much harder each of the others makes it
/// that are here: they are to be worth calling somebody for.
const GREAT_HEALTH: f32 = 1.5;
const GREAT_PARTY: f32 = 0.6;
/// Shares of its health at which a great one loses its temper; how much faster it goes and does everything each time; how
/// far it throws those who stand near it then, how hard, and how many it calls.
pub const FURIES: [f32; 2] = [0.66, 0.33];
const FURY_FASTER: f32 = 0.16;
const FURY_THROWS: (f32, f32) = (9.0, 9.0);
const FURY_CALLS: usize = 3;
/// Seconds it stands and roars before it goes on.
const FURY_ROARS: f32 = 1.3;
/// Metres from which a great one that is after somebody is met, and one as tall as a house; how much everything shakes for
/// it; and how many of them are remembered.
const MEETS_GREAT: f32 = 45.0;
const MEETS_GIANT: f32 = 110.0;
const MEETS_SHAKES: f32 = 0.8;
const MEETS_KEPT: usize = 32;
/// Metres one as tall as a house goes at a time.
const CRIER_STROLLS: (f32, f32) = (45.0, 100.0);
/// What one siren takes until it breaks, of all the health it has.
const SIREN_TAKES: f32 = 0.16;
/// Share of its health the least hurt of them has when a nurse still bothers, and what she gives back.
const HURT_ENOUGH: f32 = 0.75;
const MENDS: f32 = 0.35;
/// Seconds after which not even she can do anything for one that fell.
const TOO_LATE: f32 = 6.5;
/// How much faster one goes that is driven on, and for how many seconds.
const SPURRED: f32 = 1.4;
const SPUR_SECONDS: f32 = 7.0;
/// Seconds between the fall of one that goes up and when it does; it beeps for as long.
const GOES_UP_AFTER: f32 = 1.3;
/// Share of a hit that comes through where something shelters them.
const SHELTERED: f32 = 0.42;
/// How easily somebody is seen below whom nobody finds them behind glass, or knows which room they are in.
pub(super) const HIDDEN: f32 = 0.1;
/// Metres before a window at which they stand and look in.
const AT_THE_WINDOW: f32 = 1.3;
/// What is left of a hit on one that steps aside.
const ASIDE_TAKES: f32 = 0.5;
/// How often one of those who do steps aside from a bullet, and how fast, in metres a second.
const STEPS_ASIDE: f32 = 0.45;
const ASIDE: f32 = 11.0;
/// What each one that falls near makes of an undertaker, how often, and within how many metres.
const MOURNS: f32 = 1.16;
const MOURNS_MOST: u8 = 8;
const MOURNS_FROM: f32 = 22.0;
/// Share of its health what grows back gets a second.
const GROWS_BACK: f32 = 0.05;
/// Metres between two fires on the ground, and how long each burns.
const FIRES_APART: f32 = 2.2;
const FIRE_SECONDS: f32 = 3.5;
/// From this far the blind one knows anyway.
const SMELLS: f32 = 2.4;
/// Further than this from everybody they are only thought about now and then.
const NEAR: f32 = 60.0;

impl Foe {
    pub fn new(id: u32, kind: Kind, level: u8, at: Vec3) -> Self {
        let most = kind.facts().health * if kind.facts().great { GREAT_HEALTH } else { 1.0 } * 1.15_f32.powi(i32::from(level.max(1)) - 1);
        Self { id, kind, twist: None, level: level.max(1), side: if kind == Kind::Rustler { Side::Rustler } else { Side::Wild }, at, yaw: 0.0, health: most, most, plate: 1.0, mood: Mood::Idle, t: 0.0, comes: Comes::Before, age: 0.0, felt: Felt::default(), attack: 0, aim: at, ills: [0.0; 5], name: None, quest: None, broken: 0, mind: Mind::default(), spurred: 0.0, heel: Heel::default(), rides: None }
    }
    pub fn twisted(mut self, twist: Option<Twist>) -> Self {
        self.twist = twist;
        if let Some(Twist::Swollen) = twist { self.most *= 2.2; self.health = self.most }
        if let Some(Twist::Plated) = twist { self.most *= 1.3; self.health = self.most }
        self
    }
    /// How much harder one of this level hits.
    pub fn strength(level: u8) -> f32 {
        1.085_f32.powi(i32::from(level.max(1)) - 1)
    }
    pub fn alive(&self) -> bool {
        self.mood != Mood::Dead
    }
    /// How often it has lost its temper by now: never, for most of them.
    pub fn fury(&self) -> u8 {
        if !self.kind.facts().great { return 0 }
        FURIES.iter().filter(|share| self.health < self.most * **share).count() as u8
    }
    /// How much quicker it is in everything for that.
    fn furious(&self) -> f32 {
        1.0 + FURY_FASTER * f32::from(self.fury())
    }
    /// It is not a friend.
    pub fn wild(&self) -> bool {
        self.side != Side::Friend
    }
    pub fn middle(&self) -> Vec3 {
        let f = self.kind.facts();
        self.at + Vec3::Y * (self.lift() + if f.build == Build::Tripod { f.tall - 0.6 } else { f.tall * 0.58 })
    }
    pub fn facing(&self) -> Vec2 {
        flat(self.yaw)
    }
    pub fn staggered(&self) -> bool {
        self.mood == Mood::Stagger
    }
    /// It knows somebody is there.
    pub fn awake(&self) -> bool {
        !matches!(self.mood, Mood::Idle | Mood::Walk)
    }
    pub fn hunts(&self) -> bool {
        matches!(self.mood, Mood::Hunt | Mood::Wind | Mood::Act | Mood::Rest)
    }
    /// It has something of somebody's in its claws.
    pub fn mind_holds(&self) -> bool {
        self.kind == Kind::Magpie && self.awake()
    }
    /// A nurse would do something for it.
    fn wants_mending(&self) -> bool {
        self.wild() && if self.alive() { self.health < self.most * HURT_ENOUGH } else { self.t < TOO_LATE && !self.mind.raised && !self.kind.facts().great }
    }
    /// Where its head is, and how large.
    pub fn head(&self) -> (Vec3, f32) {
        let (up, wide) = self.kind.head();
        let f = self.facing() * self.kind.head_ahead();
        (self.at + Vec3::new(f.x, up + self.lift(), f.y), wide)
    }
    /// What one press on somebody who goes along tells them, in words.
    pub(super) fn asks_of(&self) -> String {
        let name = self.name.as_deref().unwrap_or("YOUR FRIEND");
        if self.heel == Heel::Follows { format!("TELL {name} TO WAIT") } else { format!("TAKE {name} ALONG") }
    }
    pub fn attack(&self) -> Option<&'static Attack> {
        self.kind.facts().attacks.get(usize::from(self.attack))
    }
    pub fn fall(&mut self) {
        (self.mood, self.t, self.health, self.mind.done) = (Mood::Dead, 0.0, 0.0, false);
    }

    /// Where a line meets it, and whether in the head.
    pub fn met_by(&self, from: Vec3, dir: Vec3) -> Option<(f32, bool)> {
        let f = self.kind.facts();
        let (head, wide) = self.head();
        let ball = |mid: Vec3, r: f32| {
            let t = (mid - from).dot(dir);
            let off = (mid - from - dir * t).length_squared();
            (t > 0.0 && off < r * r).then(|| t - (r * r - off).sqrt())
        };
        let head_at = if wide > 0.0 { ball(head, wide) } else { None };
        // The rest is a post, or two of them end to end for those on all fours.
        let post = |foot: Vec3, r: f32, tall: f32| {
            let (d, o) = (xz(dir), xz(from - foot));
            let a = d.length_squared();
            if a < 1e-6 { return None }
            let b = o.dot(d);
            let c = o.length_squared() - r * r;
            let k = b * b - a * c;
            if k < 0.0 { return None }
            let t = (-b - k.sqrt()) / a;
            let y = from.y + dir.y * t - foot.y;
            (t > 0.0 && y > -0.05 && y < tall).then_some(t)
        };
        let body = match f.build {
            Build::Beast => { let (d, r) = (self.facing() * f.wide, f.wide * 0.72); [post(self.at + Vec3::new(d.x, 0.0, d.y), r, f.tall), post(self.at - Vec3::new(d.x, 0.0, d.y), r, f.tall)].into_iter().flatten().min_by(f32::total_cmp) }
            Build::Tripod => (0..3).filter_map(|i| { let a = self.yaw + i as f32 * TAU / 3.0; post(self.at + Vec3::new(a.sin() * 1.5, 0.0, a.cos() * 1.5), 0.22, f.tall - 1.0) }).chain(ball(self.at + Vec3::Y * (f.tall - 1.2), 1.0)).min_by(f32::total_cmp),
            Build::Flyer => ball(self.at + Vec3::Y * f.tall * 0.5, f.wide),
            _ => post(self.at, f.wide * 0.95, f.tall - 0.1),
        };
        match (head_at, body) {
            (Some(h), Some(b)) if h > b + 0.25 => Some((b, false)),
            (Some(h), _) => Some((h, true)),
            (None, Some(b)) => Some((b, false)),
            _ => None,
        }
    }
}

/// Whoever could be gone for, as they are this step.
#[derive(Clone, Copy)]
struct Prey {
    who: Target,
    side: Side,
    at: Vec3,
    eye: Vec3,
    vel: Vec3,
    wide: f32,
    seen: f32,
    noise: f32,
    /// The way they look, for those who mind being looked at.
    look: Vec3,
    down: bool,
    safe: bool,
}

/// What came of thinking, done once nobody is being thought about any more.
#[derive(Default)]
struct Out {
    tells: Vec<Tell>,
    hits: Vec<(u32, u32, f32)>,
    /// Whom fire or acid finished, and whose it was.
    burnt: Vec<(u32, Option<Who>)>,
    batters: Vec<(What, f32)>,
    /// What went off, and how far that reaches.
    blasts: Vec<(Vec3, f32)>,
    noises: Vec<(Vec3, f32)>,
    gone: Vec<u32>,
    /// Who mends, where, and how far round.
    mends: Vec<(u32, Vec3, f32)>,
    /// Small ones let out: how many, of what level, where.
    broods: Vec<(u8, u8, Vec3)>,
    /// Who drives the others on, where, and how far round.
    rallies: Vec<(u32, Vec3, f32)>,
    /// Where one of those passing was bumped into.
    woken: Vec<Vec3>,
}

impl Game {
    pub fn spawn(&mut self, kind: Kind, level: u8, at: Vec3) -> &mut Foe {
        let id = self.new_id();
        let mut foe = Foe::new(id, kind, level, at);
        let party = 1.0 + if kind.facts().great { GREAT_PARTY } else { 0.35 } * (self.players() - 1) as f32;
        foe.most *= party;
        foe.health = foe.most;
        foe.yaw = self.rng.range(0.0, TAU);
        foe.at.y = if kind.aloft() > 0.0 { self.places.ground(at.x, at.z).max(at.y) + kind.aloft() } else { self.places.support(at + Vec3::Y * 0.4, 0.3, 0.6) };
        foe.mind.think = self.rng.unit() * 0.3;
        foe.at = self.place_near(kind, foe.at);
        self.foes.push(foe);
        let n = self.foes.len() - 1;
        &mut self.foes[n]
    }

    /// A noise: whatever hears it comes to look.
    pub fn heard(&mut self, at: Vec3, metres: f32) {
        let places = &self.places;
        for f in self.foes.iter_mut().filter(|f| f.alive() && f.wild() && !f.kind.poses() && !f.mind.calm && !f.mind.flees) {
            let far = f.at.distance(at);
            // Whoever has just given up does not start again for something far away.
            if f.mind.tired > 0.0 && far > STILL_MINDS { continue }
            if far < metres * ears(f.kind) && f.mind.target.is_none() && (far < metres * ears(f.kind) * THROUGH_WALLS || places.sees(f.at + Vec3::Y * 1.2, at + Vec3::Y)) {
                f.mind.returns = false;
                f.mind.goal = Some(at + Vec3::new((f.id as f32 * 1.7).sin(), 0.0, (f.id as f32 * 2.3).cos()) * (far * 0.12).min(5.0));
                f.mind.lost = 0.0;
                if !f.awake() { (f.mood, f.t) = (Mood::Look, 0.0) }
            }
        }
    }

    fn prey(&self) -> Vec<Prey> {
        let h = &self.hero;
        let mut all = Vec::with_capacity(1 + self.mates.len() + self.foes.len());
        all.push(Prey { who: Target::Hero(self.me), side: Side::Friend, at: h.at, eye: h.eye(), vel: h.vel, wide: 0.3, seen: h.seen, noise: h.noise, look: h.dir(), down: h.down.is_some(), safe: h.unseen > 0.0 || Self::in_sanctuary(h.at) });
        for m in &self.mates {
            let p = &m.pose;
            all.push(Prey { who: Target::Hero(m.id), side: Side::Friend, at: m.at, eye: m.at + Vec3::Y * if m.down { 0.5 } else if p.crouch { super::body::EYE_LOW } else { super::body::EYE }, vel: p.vel, wide: 0.3, seen: p.seen, noise: p.noise, look: super::body::look(p.yaw, p.pitch), down: m.down, safe: Self::in_sanctuary(m.at) });
        }
        for f in self.foes.iter().filter(|f| f.alive()) {
            all.push(Prey { who: Target::Foe(f.id), side: f.side, at: f.at, eye: f.middle(), vel: Vec3::ZERO, wide: f.kind.facts().wide, seen: 0.7, noise: 0.0, look: Vec3::ZERO, down: false, safe: false });
        }
        all
    }

    pub(super) fn foes_step(&mut self, dt: f32) {
        let prey = self.prey();
        self.director.wounded = self.foes.iter().filter(|f| f.wants_mending()).map(|f| (f.id, f.at)).collect();
        let mut foes = std::mem::take(&mut self.foes);
        let mut out = Out::default();
        // Whoever was looking for a way and is no more leaves it to the others.
        if self.seeking.as_ref().is_some_and(|s| self.steps > s.2 + SEEKS_ALONE) { self.seeking = None }
        let mut looks = LOOKS_A_STEP;
        for f in &mut foes {
            let near = self.everybody().map(|p| xz(p - f.at).length()).fold(f32::MAX, f32::min);
            let dt = if near > NEAR {
                if !(self.steps + u64::from(f.id)).is_multiple_of(4) { continue }
                dt * 4.0
            } else { dt };
            self.think(f, &prey, dt, &mut out, &mut looks);
        }
        foes.append(&mut self.foes);
        self.foes = foes;
        for t in out.tells { self.tell(t) }
        for (at, metres) in out.noises { self.heard(at, metres) }
        for (from, to, harm) in out.hits { self.hits_foe(from, to, harm) }
        for (id, by) in out.burnt { self.burns_out(id, by) }
        for (what, harm) in out.batters {
            match what { What::Gate(c, n) => self.batter(c, n, harm, false), What::Placed(c, id) => self.damage(c, id, harm), _ => {} }
        }
        for (at, r) in out.blasts { self.breaks(at, r) }
        for (by, at, r) in out.mends { self.mends_others(by, at, r) }
        for (many, level, at) in out.broods {
            for i in 0..many {
                if self.foes.len() >= super::director::MOST_FOES { break }
                let a = i as f32 * TAU / f32::from(many) + at.x;
                let p = at + Vec3::new(a.sin(), 0.2, a.cos()) * 1.6;
                let p = if self.places.blocked(p, 0.25, 0.4).is_some() { at + Vec3::Y * 0.2 } else { p };
                let f = self.comes_by(Comes::Out, Kind::Tick, level, p);
                (f.mood, f.mind.goal, f.mind.push) = (Mood::Hunt, Some(at), Vec2::new(a.sin(), a.cos()) * 7.0);
                // There is no end of them, so there is nothing on them.
                (f.mind.raised, f.mind.again) = (true, true);
            }
        }
        for (by, at, r) in out.rallies {
            let mut some = Vec::new();
            for f in self.foes.iter_mut().filter(|f| f.id != by && f.alive() && f.wild() && !f.mind.calm && f.at.distance(at) < r) { f.spurred = SPUR_SECONDS; some.push(f.at) }
            for at in some.into_iter().take(8) { self.tell(Tell::Rises { at, good: false }) }
        }
        for at in out.woken { self.wake_all(at) }
        self.foes.retain(|f| !out.gone.contains(&f.id));
        self.keeps_apart();
        self.out_of_walls();
        self.friends_step();
        self.beams();
    }

    /// Everybody round a nurse is better for it, and those who fell a moment ago get up.
    fn mends_others(&mut self, by: u32, at: Vec3, reach: f32) {
        let mut done = Vec::new();
        for f in self.foes.iter_mut().filter(|f| f.id != by && f.at.distance(at) < reach && f.wants_mending()) {
            if f.alive() { f.health = (f.health + f.most * MENDS).min(f.most) } else {
                (f.mood, f.t, f.health, f.quest) = (Mood::Stagger, 0.0, f.most * 0.45, None);
                (f.mind.raised, f.mind.again) = (true, true);
            }
            done.push(f.at);
        }
        for at in done.into_iter().take(6) { self.tell(Tell::Rises { at, good: false }) }
    }

    /// Those who only pass, near here, have noticed somebody.
    pub fn wake_all(&mut self, at: Vec3) {
        for f in self.foes.iter_mut().filter(|f| f.alive() && f.mind.calm && f.at.distance(at) < 30.0) {
            f.mind.calm = false;
            (f.mood, f.t, f.mind.goal, f.mind.lost) = (Mood::Look, 0.0, Some(at), 0.0);
        }
    }

    /// The hero in somebody's beam.
    pub(super) fn beams(&mut self) {
        if !self.steps.is_multiple_of(12) || self.hero.down.is_some() { return }
        let mid = self.hero.at + Vec3::Y * 0.9;
        let mut burnt = None;
        for f in self.foes.iter().filter(|f| f.mood == Mood::Act && f.attack().is_some_and(|a| a.how == How::Beam)) {
            let head = f.head().0;
            let dir = (f.aim - head).normalize_or(Vec3::NEG_Y);
            let t = (mid - head).dot(dir).clamp(0.0, 44.0);
            if (head + dir * t - mid).length() < 0.9 && self.sees(head, mid) {
                burnt = f.attack().map(|a| (f.id, a.harm * 0.3 * Foe::strength(f.level), head));
            }
        }
        if let Some((id, harm, from)) = burnt { self.taken(Some(id), harm, Element::Fire, false, from) }
    }

    /// A friend's or a turret's hit.
    pub fn hits_foe(&mut self, from: u32, to: u32, harm: f32) {
        let Some(f) = self.foes.iter().find(|f| f.id == to) else { return };
        let at = f.middle();
        self.struck_by(Whose::Foe(from), &Blow { foe: to, harm, shake: harm / 22.0, element: Element::None, takes: false, push: Vec2::ZERO, head: false, at, blade: false });
    }

    /// Fire or acid takes the last of it: that is the doing of whoever set it alight.
    fn burns_out(&mut self, id: u32, by: Option<Who>) {
        const LAST_OF_IT: f32 = 9.0;
        let Some(by) = by else { self.hits_foe(id, id, LAST_OF_IT); return };
        let Some(at) = self.foes.iter().find(|f| f.id == id).map(Foe::middle) else { return };
        self.struck_by(Whose::Hero(by), &Blow { foe: id, harm: LAST_OF_IT, shake: 0.0, element: Element::None, takes: false, push: Vec2::ZERO, head: false, at, blade: false });
    }

    pub fn struck(&mut self, who: Who, b: &Blow) {
        self.struck_by(Whose::Hero(who), b);
    }

    pub(super) fn struck_by(&mut self, by: Whose, b: &Blow) {
        let from = match by { Whose::Hero(w) => Some((Target::Hero(w), self.of(w))), Whose::Foe(id) => self.foes.iter().find(|f| f.id == id).map(|f| (Target::Foe(id), f.at)) };
        let shelters: Vec<(u32, Vec3, f32)> = self.foes.iter().filter(|f| f.alive() && f.wild()).filter_map(|f| f.kind.habit(|h| if let Habit::Shelters(r) = h { Some((f.id, f.at, *r)) } else { None })).collect();
        let quick = !b.blade && self.rng.chance(STEPS_ASIDE);
        let Some(f) = self.foes.iter_mut().find(|f| f.id == b.foe && f.alive()) else { return };
        let sheltered = f.wild() && f.kind.habit(|h| matches!(h, Habit::Shelters(_)).then_some(())).is_none() && shelters.iter().any(|(id, at, r)| *id != f.id && at.distance(f.at) < *r);
        let facts = f.kind.facts();
        let kind = f.kind;
        let mut harm = b.harm * if f.ills[Element::Acid as usize] > 0.0 { 1.25 } else { 1.0 };
        if f.twist == Some(Twist::Plated) && b.element != Element::Acid { harm *= 0.75 }
        if sheltered { harm *= SHELTERED }
        // It is half out of the way already.
        let aside = quick && f.kind.has(Habit::StepsAside) && f.mood != Mood::Stagger;
        if aside { harm *= ASIDE_TAKES }
        if !harm.is_finite() { return }
        f.health -= harm;
        f.mind.push += b.push / (0.6 + facts.poise * 0.12);
        if let Some((_, from)) = from {
            let way = if b.push.length_squared() > 1e-4 { b.push } else { xz(f.at - from) }.normalize_or(f.facing());
            let right = Vec2::new(-f.facing().y, f.facing().x);
            f.felt = Felt {
                count: f.felt.count.wrapping_add(1), way, head: b.head,
                high: ((b.at.y - f.at.y - f.lift()) / facts.tall.max(0.1)).clamp(0.0, 1.0),
                aside: right.dot(xz(b.at - f.at)).clamp(-facts.wide, facts.wide),
                hard: (b.harm / (facts.health * 0.45) * if b.head { 1.4 } else { 1.0 }).clamp(0.15, 1.5),
            };
        }
        if b.takes && b.element != Element::None {
            f.ills[b.element as usize] = 4.0;
            if matches!(b.element, Element::Fire | Element::Acid) { f.mind.lit_by = if let Whose::Hero(w) = by { Some(w) } else { None } }
            match b.element { Element::Acid => f.plate = 0.0, Element::Shock => f.mind.shake += facts.poise * 0.5, _ => {} }
        }
        f.mind.shake += b.shake;
        let mut broke = None;
        if b.head && f.kind.sirens() > 0 {
            f.mind.horns += harm;
            if f.broken < f.kind.sirens() && f.mind.horns > f.most * SIREN_TAKES * f32::from(f.broken + 1) {
                f.broken += 1;
                (f.mood, f.t, f.mind.shake) = (Mood::Stagger, -1.2, 0.0);
                broke = Some((f.head().0, f.kind.sirens() - f.broken));
            }
        }
        if f.mind.shake > facts.poise && f.mood != Mood::Stagger {
            f.mind.shake = 0.0;
            (f.mood, f.t) = (Mood::Stagger, 0.0);
        }
        // A great one that is losing does not fall over for it. It gets angry.
        let rages = (f.fury() > f.mind.fury && f.health > 0.0 && f.wild()).then(|| {
            f.mind.fury = f.fury();
            (f.mood, f.t, f.mind.shake, f.mind.wait) = (Mood::Rest, 0.0, 0.0, FURY_ROARS);
            (f.at, f.kind, f.mind.fury)
        });
        if let Some((who, at)) = from {
            if f.mind.target.is_none() || matches!(who, Target::Hero(_)) && f.mind.lost > 1.0 { f.mind.target = Some(who); f.mind.goal = Some(at); f.mind.lost = 0.0 }
            // Being shot at from afar is another matter than hearing somebody drive off.
            (f.mind.tired, f.mind.chases, f.mind.returns) = (0.0, 0.0, false);
            if !f.awake() { (f.mood, f.t) = (Mood::Hunt, 0.0) }
        }
        if aside && f.mood != Mood::Stagger && let Some((_, from)) = from {
            let to = xz(f.at - from).normalize_or(Vec2::X);
            f.mind.push = Vec2::new(-to.y, to.x) * if f.id.is_multiple_of(2) == (f.t.fract() > 0.5) { ASIDE } else { -ASIDE };
        }
        if f.mind.calm { let at = f.at; self.wake_all(at) }
        if let Some((at, left)) = broke {
            self.tell(Tell::Blast { at, reach: 2.4, element: Element::Shock });
            self.tell(Tell::Toast(match (kind, left) {
                (Kind::Watchman, _) => "ITS LAMP IS OUT. IT CAN ONLY FEEL FOR YOU NOW.".into(),
                (Kind::Outage, 0) => "THE LAST OF ITS GLASS IS BROKEN. NOTHING RUNS THROUGH IT ANY MORE.".into(),
                (Kind::Outage, _) => "ITS GLASS BREAKS. ONE MORE.".into(),
                (_, 0) => "ITS LAST SIREN IS BROKEN. IT HAS NO VOICE LEFT.".into(),
                (_, 1) => "A SIREN BREAKS. ONE IS LEFT.".to_string(),
                (_, n) => format!("A SIREN BREAKS. {n} ARE LEFT."),
            }));
        }
        if let Some((at, kind, fury)) = rages {
            self.tell(Tell::Cue { cue: call(kind), at });
            self.tell(Tell::Blast { at: at + Vec3::Y * 0.5, reach: FURY_THROWS.0 * 0.7, element: Element::None });
            self.tell(Tell::Shoved { at, reach: FURY_THROWS.0, harm: 0.0, push: Vec3::Y * FURY_THROWS.1 * 0.3, away: FURY_THROWS.1 });
            self.tell(Tell::Toast(if fury == 1 { format!("{} LOSES ITS TEMPER.", kind.facts().name) } else { format!("{} HAS NOTHING LEFT TO LOSE.", kind.facts().name) }));
            if self.foes.len() < super::director::MOST_FOES { self.director.owed.push((at, FURY_CALLS)) }
        }
        let Some(f) = self.foes.iter_mut().find(|f| f.id == b.foe) else { return };
        if f.health > 0.0 { return }
        if f.kind.has(Habit::GetsUp) && !f.mind.rose && !b.blade && !b.head {
            // Not like that.
            f.mind.rose = true;
            (f.mood, f.t, f.health, f.mind.shake) = (Mood::Stagger, -1.4, f.most * 0.45, 0.0);
            let at = f.at;
            self.tell(Tell::Rises { at, good: false });
            return;
        }
        let (id, at, kind, level, friend) = (f.id, f.at, f.kind, f.level, f.side == Side::Friend);
        f.fall();
        if friend {
            self.tell(Tell::Toast("YOUR FRIEND IS DOWN. THEY WILL GET UP.".into()));
            return;
        }
        let f = f.clone();
        self.tell(Tell::Died { foe: id, at, kind, by, blade: b.blade, level, again: f.mind.again });
        if !f.mind.again { self.did_deed(super::pastime::Deed::Fell, 1); if kind.facts().great { self.did_deed(super::pastime::Deed::Great, 1) } }
        if !f.mind.raised {
            self.leaves(&f);
            self.one_less(f.id);
            if facts_great(f.kind) { self.great_fell(at, by) }
        }
        self.quest_kill(&f);
        // Those who grow with it.
        for o in self.foes.iter_mut().filter(|o| o.alive() && o.id != id && o.mind.mourned < MOURNS_MOST && o.kind.has(Habit::Mourns) && o.at.distance(at) < MOURNS_FROM) {
            o.mind.mourned += 1;
            (o.most, o.health, o.spurred) = (o.most * MOURNS, o.health * MOURNS + o.most * 0.1, 4.0);
        }
        if let Some((what, many)) = kind.habit(|h| if let Habit::Splits(k, n) = h { Some((*k, *n)) } else { None }) {
            for i in 0..many {
                let a = f32::from(i) * TAU / f32::from(many) + at.z;
                let out = Vec3::new(a.sin(), 0.0, a.cos());
                let p = at + out * 0.5 + Vec3::Y * 0.2;
                let p = if self.places.blocked(p, 0.2, 0.4).is_some() { at + Vec3::Y * 0.2 } else { p };
                let pit = f.mind.pit;
                let one = self.comes_by(Comes::Out, what, level, p);
                (one.mood, one.mind.goal, one.mind.push, one.mind.pit, one.mind.raised) = (Mood::Hunt, Some(at), xz(out) * 6.0, pit, pit);
            }
        }
        if f.twist == Some(Twist::Twin) {
            for s in [-1.0, 1.0] {
                let two = self.comes_by(Comes::Out, Kind::Crawler, level, at + Vec3::new(s * 0.7, 0.2, 0.0));
                (two.mood, two.mind.goal) = (Mood::Hunt, Some(at));
            }
        }
    }

    /// The first time a great one comes for anybody here is a moment of its own.
    pub(super) fn meets_great(&mut self) {
        if !self.steps.is_multiple_of(10) { return }
        let me = self.hero.at;
        for f in self.foes.iter().filter(|f| f.alive() && f.wild() && f.hunts() && f.kind.facts().great) {
            if self.met_great.contains(&f.id) || f.at.distance(me) > if f.kind.giant() { MEETS_GIANT } else { MEETS_GREAT } { continue }
            self.met_great.push(f.id);
            self.hero.shake = self.hero.shake.max(MEETS_SHAKES);
            self.news.push(super::game::News::Meets { kind: f.kind, at: f.head().0 });
        }
        if self.met_great.len() > MEETS_KEPT { self.met_great.remove(0); }
    }

    /// One's blow was turned aside: it is wide open.
    pub fn parried(&mut self, foe: u32) {
        if let Some(f) = self.foes.iter_mut().find(|f| f.id == foe && f.alive()) {
            if f.kind.facts().great { f.mind.shake += 8.0; f.mind.wait = 1.0; (f.mood, f.t) = (Mood::Rest, 0.0) } else { (f.mood, f.t, f.mind.shake) = (Mood::Stagger, -0.5, 0.0) }
        }
    }

    /// Whether something shot by one of them meets another of them.
    pub fn shot_meets(&mut self, s: &Shot, dir: Vec3, far: f32) -> bool {
        let Whose::Foe(id) = s.whose else { return false };
        let side = self.foes.iter().find(|f| f.id == id).map_or(Side::Wild, |f| f.side);
        let hit = self.foes.iter().filter(|f| f.alive() && f.side != side && f.at.distance(s.at) < far + 4.0).find(|f| f.met_by(s.at, dir).is_some_and(|m| m.0 < far)).map(|f| f.id);
        hit.is_some_and(|h| { self.hits_foe(id, h, s.harm * 1.8); true })
    }

    fn think(&mut self, f: &mut Foe, all: &[Prey], dt: f32, out: &mut Out, looks: &mut usize) {
        let facts = f.kind.facts();
        f.t += dt;
        f.age += dt;
        if f.rides.is_some() && f.alive() { return }
        if !f.alive() {
            self.falls_down(f, dt, out);
            if f.side == Side::Friend && f.t > FRIEND_SITS {
                (f.mood, f.t, f.health) = (Mood::Idle, 0.0, f.most * 0.6);
            } else if f.side != Side::Friend && f.t > LIES { out.gone.push(f.id) }
            if f.kind.has(Habit::GoesUp) && f.t >= GOES_UP_AFTER && !f.mind.done {
                f.mind.done = true;
                if let Some((n, a)) = facts.attacks.iter().enumerate().find(|(_, a)| matches!(a.how, How::LastBreath(_))) && let How::LastBreath(r) = a.how {
                    out.tells.push(Tell::Blast { at: f.at + Vec3::Y * 0.8, reach: r, element: a.element });
                    out.tells.push(Tell::Judge { foe: f.id, attack: n as u8, at: f.at, way: f.facing() });
                    // It makes no difference between you and them.
                    for p in all.iter().filter(|p| p.at.distance(f.at) < r) { if let Target::Foe(id) = p.who { out.hits.push((f.id, id, a.harm * 3.0 * Foe::strength(f.level))) } }
                    out.noises.push((f.at, 50.0));
                    out.blasts.push((f.at + Vec3::Y * 0.8, r));
                }
            }
            return;
        }
        // Whoever is still on the way has no hands free.
        if f.climbs() { f.t = 0.0; f.mind.push = Vec2::ZERO; return }
        // What clings to it.
        for i in &mut f.ills { *i = (*i - dt).max(0.0) }
        let hot = f.kind.has(Habit::LeavesFire);
        let clings = f.ills[Element::Fire as usize] > 0.0 || f.ills[Element::Acid as usize] > 0.0;
        let stands_in = if hot || f.kind.aloft() > 0.0 { None } else { self.patches.iter().find(|p| p.what == crate::data::stuff::Stuff::Firebomb && p.at.distance(f.at) < 2.4) };
        let burns = !hot && f.ills[Element::Fire as usize] > 0.0 || stands_in.is_some();
        if burns || f.ills[Element::Acid as usize] > 0.0 {
            f.health -= dt * f.most.min(400.0 * Foe::strength(f.level)) * if burns { 0.07 } else { 0.035 };
            if f.health <= 1.0 {
                f.health = 1.0;
                let by = f.mind.lit_by.filter(|_| clings).or(stands_in.and_then(|p| p.by));
                out.burnt.push((f.id, by));
            }
        }
        if f.kind.has(Habit::GrowsBack) && f.ills.iter().all(|i| *i <= 0.0) { f.health = (f.health + f.most * GROWS_BACK * dt).min(f.most) }
        if hot && f.hunts() && f.at.distance(f.mind.lit) > FIRES_APART && self.patches.len() < 40 {
            f.mind.lit = f.at;
            out.tells.push(Tell::Patch(super::game::Patch { at: f.at, what: crate::data::stuff::Stuff::Firebomb, left: FIRE_SECONDS, harm: 8.0 * Foe::strength(f.level), by: None }));
        }
        let slow = if f.ills[Element::Frost as usize] > 0.0 { 0.5 } else { 1.0 };
        let fevered = if f.twist == Some(Twist::Fevered) { 1.2 } else { 1.0 } * if f.spurred > 0.0 { SPURRED } else { 1.0 } * if f.kind.has(Habit::Rages) { 1.0 + 0.8 * (1.0 - f.health / f.most) } else { 1.0 } * f.furious();
        f.spurred = (f.spurred - dt).max(0.0);
        let m = &mut f.mind;
        m.shake = (m.shake - facts.poise * 0.22 * dt).max(0.0);
        m.wait = (m.wait - dt).max(0.0);
        m.way_age += dt;
        m.lost += dt;
        m.tired = (m.tired - dt).max(0.0);
        m.think -= dt;
        if m.calm && all.iter().any(|p| matches!(p.who, Target::Hero(_)) && !p.down && p.at.distance(f.at) < facts.wide + BUMPED) { out.woken.push(f.at) }
        let m = &mut f.mind;
        if m.think <= 0.0 && !m.calm {
            m.think = 0.22 + (f.id % 7) as f32 * 0.012;
            self.senses(f, all);
        }
        // Whoever is after somebody is after them where they are.
        let prey = f.mind.target.and_then(|t| all.iter().find(|p| p.who == t)).copied();
        if prey.is_none_or(|p| p.down || (p.safe && f.wild())) && f.mind.target.is_some() {
            f.mind.target = None;
            f.mind.goal = None;
            if f.hunts() && f.mood != Mood::Act { (f.mood, f.t) = (Mood::Look, 0.0) }
        }
        let seen = f.mind.lost < 0.6;
        // Whoever goes with somebody does not go looking when those have gone on.
        let behind = Self::behind(f, all);
        if matches!(f.mood, Mood::Look | Mood::Hunt) && behind > if seen && prey.is_some() { LETS_GO } else { FOLLOWS_ON } {
            (f.mood, f.t, f.mind.target, f.mind.goal) = (Mood::Idle, 0.0, None, None);
        }
        // What it was doing, for when this is over.
        if !f.awake() && !f.mind.returns { f.mind.home = Some(f.at) }
        if f.mood == Mood::Hunt && f.wild() && !f.mind.pit && let Some(p) = prey && self.has_enough(f, p, dt) { goes_home(f) }
        let mut go = Vec2::ZERO;
        let mut face: Option<f32> = None;
        // Those who only come while nobody looks.
        let (shy, eyes) = (f.kind.has(Habit::Shy), f.kind.has(Habit::WantsEyes));
        if (shy || eyes) && f.mood != Mood::Stagger {
            let watched = all.iter().any(|p| matches!(p.who, Target::Hero(_)) && !p.down && { let d = f.middle() - p.eye; d.length() < 45.0 && p.look.dot(d.normalize_or_zero()) > 0.62 && self.places.sees(p.eye, f.middle()) });
            // A blow it had begun waits as well: nobody is struck by one that never was seen to come.
            if watched == shy { f.t -= dt; if f.kind.aloft() == 0.0 { self.moves(f, Vec2::ZERO, dt) } return }
        }
        if f.mind.flees && !matches!(f.mood, Mood::Stagger) {
            // Off with it, and never in a straight line.
            f.mood = Mood::Hunt;
            let near = all.iter().filter(|p| matches!(p.who, Target::Hero(_))).map(|p| xz(f.at - p.at)).min_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(Vec2::X);
            if near.length() > AWAY && !self.witnessed(f.at) { out.gone.push(f.id); return }
            let weave = (f.t * 1.9 + f.id as f32).sin() * 0.7 + if f.mind.stuck > 0.3 { 1.5 } else { 0.0 };
            go = Vec2::from_angle(weave).rotate(near.normalize_or(Vec2::X)) * facts.run * if near.length() < 14.0 { 1.0 } else { 0.72 };
        } else { match f.mood {
            Mood::Dead => {}
            Mood::Stagger => if f.t > 0.95 { (f.mood, f.t) = (Mood::Hunt, 0.0) },
            Mood::Idle | Mood::Walk => {
                if f.side == Side::Friend { self.follow(f, all, &mut go, &mut face, looks); }
                else if let Some(goal) = f.mind.goal {
                    if self.goes(f, goal, &mut go, looks, dt) { if f.mind.calm {
                        // It goes on for as long as anybody looks after it.
                        if self.witnessed(f.at) { let on = f.facing() * GOES_ON; let p = xz(f.at) + on; f.mind.goal = Some(Vec3::new(p.x, self.places.ground(p.x, p.y), p.y)) } else { out.gone.push(f.id) }
                        return;
                    } f.mind.goal = None; f.mind.returns = false; f.mood = Mood::Idle; f.mind.wait = 2.0 + self.rng.unit() * 6.0 }
                    go *= if f.mind.returns { facts.walk.max(facts.run * BACK_AT) } else { facts.walk };
                    // There is no getting there: it is as well off here.
                    if f.t > STROLLS_FOR { f.mind.goal = None; f.mind.returns = false; f.mood = Mood::Idle }
                } else if f.kind.giant() && f.mind.wait <= 0.0 {
                    // It has the whole land to go about in.
                    let a = f.yaw + self.rng.range(-1.2, 1.2) + if f.mind.stuck > 0.3 { PI } else { 0.0 };
                    let way = flat(a) * self.rng.range(CRIER_STROLLS.0, CRIER_STROLLS.1);
                    let to = f.at + Vec3::new(way.x, 0.0, way.y);
                    let to = to.with_y(self.places.ground(to.x, to.z));
                    f.mind.wait = 1.0;
                    if !Self::in_sanctuary(to) { f.mind.goal = Some(to); (f.mood, f.t) = (Mood::Walk, 0.0) } else { f.yaw += 1.0 }
                } else if facts.walk > 0.0 && f.mind.wait <= 0.0 {
                    // A turn round the room, or the street.
                    let a = self.rng.range(0.0, TAU);
                    // Those outside now and then have somewhere to be.
                    let outside = f.kind.aloft() == 0.0 && self.places.at(f.at).is_some_and(|k| k.home(f.at + Vec3::Y * 0.5).is_none());
                    let far = if outside && self.rng.chance(ROAMS) { self.rng.range(10.0, 28.0) } else { self.rng.range(2.0, 7.0) };
                    let to = f.at + Vec3::new(a.cos() * far, 0.0, a.sin() * far);
                    let to = if outside { to.with_y(self.places.ground(to.x, to.z)) } else { to };
                    f.mind.wait = self.rng.range(3.0, 9.0);
                    if self.places.sees(f.at + Vec3::Y * 0.6, to + Vec3::Y * 0.6) && !(f.wild() && Self::in_sanctuary(to)) { f.mind.goal = Some(to); (f.mood, f.t) = (Mood::Walk, 0.0) }
                }
            }
            Mood::Look => {
                // Something was heard over there.
                if f.mind.target.is_some() && seen { (f.mood, f.t) = (Mood::Hunt, 0.0); out.tells.push(Tell::Cue { cue: call(f.kind), at: f.at }); if let Some(words) = found_out(f.kind) { f.mind.wait = CRIER_STANDS; out.tells.push(Tell::Toast(words.into())) } }
                else if let Some(goal) = f.mind.goal {
                    if f.t > 0.5 && self.goes(f, goal, &mut go, looks, dt) { f.mind.goal = None }
                    go *= facts.walk.max(0.6) + (facts.run - facts.walk) * if f.mind.hunter { 0.55 } else { 0.3 };
                } else {
                    f.mind.turns += dt;
                    face = Some(f.yaw + (f.mind.turns * 1.3).sin() * dt * 60.0 * 0.03);
                    if f.mind.hunter && f.t > 3.0 { self.hunts_on(f, all) } else if f.t > FORGETS { goes_home(f); f.mind.tired = 0.0 }
                }
            }
            Mood::Hunt => self.chase(f, prey, seen, &mut go, &mut face, out, looks, dt),
            Mood::Wind => {
                let Some(a) = f.attack() else { f.mood = Mood::Hunt; return };
                if let Some(p) = prey {
                    if f.t < a.wind * AIMS_FOR { let want = toward(xz(p.at - f.at)); f.yaw += turn(f.yaw, want).clamp(-TURNS * dt, TURNS * dt) }
                    if a.how == How::Beam { f.aim += (p.at - f.aim) * (1.0 - (-3.0 * dt).exp()) }
                }
                if f.t >= a.wind { (f.mood, f.t, f.mind.done) = (Mood::Act, 0.0, false) }
            }
            Mood::Act => self.acts(f, prey, out, dt),
            Mood::Rest => {
                let rest = f.attack().map_or(0.6, |a| a.rest) / f.furious();
                if f.t >= rest { (f.mood, f.t) = (Mood::Hunt, 0.0) }
            }
        } }
        // Now the legs.
        let mut vel = go * slow * fevered;
        f.mind.push *= (-7.0 * dt).exp();
        if vel.length() > 0.05 && face.is_none() { face = Some(toward(vel)) }
        if let Some(y) = face { f.yaw += turn(f.yaw, y).clamp(-7.0 * dt, 7.0 * dt) }
        vel += f.mind.push;
        self.moves(f, vel, dt);
        if f.wild() && f.quest.is_none() && let Some(mid) = Self::safe_middle(f.at) {
            let out_of_it = xz(f.at) - mid;
            f.mind.target = None;
            f.mind.goal = Some(f.at + { let d = out_of_it.normalize_or(Vec2::X) * 30.0; Vec3::new(d.x, 0.0, d.y) });
            if f.awake() { f.mood = Mood::Walk }
        }
    }

    /// Whatever has fallen comes down to what is under it, wherever it was, and stays there.
    fn falls_down(&mut self, f: &mut Foe, dt: f32, out: &mut Out) {
        let facts = f.kind.facts();
        let (wide, tall) = (facts.wide.min(0.45), facts.tall.min(1.0));
        f.mind.push *= (-LIES_STILL * dt).exp();
        if f.mind.push.length_squared() > 0.01 { f.at = self.places.walk(f.at, f.mind.push * dt, wide, tall, 0.3).0 }
        let floor = self.places.support(f.at, wide * 0.5, 0.3);
        if f.at.y <= floor + 0.02 {
            f.at.y = floor;
            if f.mind.fall > HEARD_TO_FALL { out.tells.push(Tell::Cue { cue: Cue::Fall, at: f.at }) }
            f.mind.fall = 0.0;
            return;
        }
        f.mind.fall += FALLS * dt;
        f.at.y = (f.at.y - f.mind.fall * dt).max(floor);
    }

    fn moves(&mut self, f: &mut Foe, vel: Vec2, dt: f32) {
        let facts = f.kind.facts();
        let (mut wide, mut tall) = (facts.wide.min(0.45), facts.tall.min(1.95));
        // What is as broad as a wardrobe does not walk with half of it in a wall.
        if (facts.wide > wide || f.kind.strides()) && f.mind.stuck < SQUEEZES_AFTER && f.kind.aloft() == 0.0 {
            let (w, t) = (facts.wide.min(BROAD), if f.kind.strides() { HIGH } else { tall });
            if self.places.blocked(f.at + Vec3::Y * 0.6, w, t - 0.6).is_none() { (wide, tall) = (w, t) }
        }
        let aloft = f.kind.aloft();
        if aloft > 0.0 {
            let tall = facts.tall.min(FLIES_TALL);
            let (at, _) = self.places.walk(f.at, vel * dt, wide, tall, 0.3);
            f.mind.stuck = if vel.length() > 0.8 && xz(at - f.at).length() < vel.length() * dt * 0.25 { f.mind.stuck + dt } else { (f.mind.stuck - dt * 2.0).max(0.0) };
            let under = self.places.support(at, 0.2, 0.3);
            let bob = (f.t * 1.7 + f.id as f32).sin() * 0.25;
            let to = Vec3::new(at.x, at.y + (under + aloft + bob - at.y) * (1.0 - (-2.0 * dt).exp()), at.z);
            // Under a roof it keeps below the ceiling.
            f.at = if self.places.blocked(to, wide, tall).is_none() || self.places.blocked(at, wide, tall).is_some() { to } else { at };
            return;
        }
        let was = f.at;
        let (mut at, _) = if vel.length_squared() > 1e-4 { self.places.walk(f.at, vel * dt, wide, tall, if f.kind.strides() { 1.6 } else { 0.5 }) } else { (f.at, None) };
        // Round a car, not through it, though they do lean in. One that is driven stops at the heaviest instead.
        for c in self.cars.iter().filter(|c| !f.kind.strides() && !(f.stands_fast() && c.seats[0].is_some())) {
            let mut to = at;
            super::body::push_from(c, &mut to, tall, wide - LEANS_IN);
            if to != at && self.places.blocked(to, wide, tall).is_none() { at = to }
        }
        let mut floor = self.places.support(at, wide * 0.8, 0.5);
        // Up on an edge where only the hip would hold it: it stays below, or it would climb and fall for ever.
        if at.y > was.y + 0.05 && at.y > floor + 0.55 { at = was; floor = self.places.support(at, wide * 0.8, 0.5) }
        if at.y > floor + 0.55 {
            f.mind.fall += FALLS * dt;
            at.y = (at.y - f.mind.fall * dt).max(floor);
        } else {
            f.mind.fall = 0.0;
            at.y = floor;
        }
        let moved = xz(at - was).length();
        f.mind.stuck = if vel.length() > 0.8 && moved < vel.length() * dt * 0.25 { f.mind.stuck + dt } else { (f.mind.stuck - dt * 2.0).max(0.0) };
        f.at = at;
    }

    /// Looks and listens.
    fn senses(&mut self, f: &mut Foe, all: &[Prey]) {
        let facts = f.kind.facts();
        let hunting = f.hunts();
        let eye = f.head().0;
        let friend = f.side == Side::Friend;
        let mut best: Option<(f32, Prey)> = None;
        for p in all {
            let foe_of = match f.side { Side::Friend => p.side != Side::Friend, s => p.side != s };
            if !foe_of || p.down || (p.safe && !friend) || p.who == Target::Foe(f.id) { continue }
            let d = p.at - f.at;
            let far = d.length();
            if f.mind.tired > 0.0 && far > STILL_MINDS { continue }
            if matches!(p.who, Target::Foe(_)) && !friend && far > 14.0 { continue }
            let blind = f.kind.has(Habit::Blind);
            let shows = if f.kind.has(Habit::SeesInTheDark) { 1.0 } else if f.kind.has(Habit::LovesLight) { p.seen * p.seen * 1.6 } else { p.seen };
            let mut sees = facts.sees.max(if friend { 22.0 } else { 0.0 }) * (0.3 + 0.95 * shows) * self.omen().map_or(1.0, |n| n.facts().sees);
            if hunting && f.mind.target == Some(p.who) { sees *= 1.6 }
            // Somebody beside it or behind it is not seen until it is after them: only felt, close by.
            let own = f.kind.senses();
            let ahead = f.facing().dot(xz(d).normalize_or_zero());
            if !hunting && ahead < own.to_the_side.to_radians().cos() { sees = sees.min(own.near) }
            if blind { sees = SMELLS }
            // A wall between them takes half of a noise.
            let reach = p.noise * ears(f.kind);
            let heard = p.noise > 0.0 && far < reach && !friend && (far < reach * THROUGH_WALLS || self.places.sees(eye, p.eye));
            // What it hears it knows as well as others know what they see.
            if blind && heard && matches!(p.who, Target::Hero(_)) { sees = facts.sees }
            if far < sees && self.sees(eye, p.eye) && !(f.wild() && !blind && f.mind.target != Some(p.who) && self.is_hidden(eye, p)) {
                let mut worth = far;
                if f.mind.target == Some(p.who) { worth *= 0.7 }
                if best.as_ref().is_none_or(|b| worth < b.0) { best = Some((worth, *p)) }
            } else if heard && f.mind.target.is_none() && !f.kind.poses() {
                f.mind.goal = Some(p.at);
                if !f.awake() { (f.mood, f.t) = (Mood::Look, 0.0) }
            }
        }
        if let Some((_, p)) = best {
            f.mind.target = Some(p.who);
            f.mind.goal = Some(p.at);
            f.mind.lost = 0.0;
            f.mind.returns = false;
            if f.kind.has(Habit::Runs) { f.mind.flees = true }
            if !f.awake() { (f.mood, f.t) = (if friend { Mood::Hunt } else { Mood::Look }, 0.0) }
        }
        // A light on the ground, a tune: better than you. A light for those who see it, a tune for whoever hears.
        let lures = |p: &super::game::Patch| match p.what {
            crate::data::stuff::Stuff::Flare => !f.kind.has(Habit::Blind) && self.sees(eye, p.at + Vec3::Y * 0.3),
            crate::data::stuff::Stuff::MusicBox => true,
            _ => false,
        };
        if f.wild() && !facts.great && !f.kind.poses() && let Some(p) = self.patches.iter().find(|p| p.at.distance(f.at) < 26.0 && lures(p)) {
            f.mind.target = None;
            f.mind.goal = Some(p.at);
            if f.mood != Mood::Look { (f.mood, f.t) = (Mood::Look, 0.5) }
        }
    }

    /// Whether it has run after somebody for long enough: they are too far off, or it simply does not get any nearer.
    fn has_enough(&self, f: &mut Foe, p: Prey, dt: f32) -> bool {
        let far = xz(p.at - f.at).length();
        let m = &mut f.mind;
        if far < STILL_MINDS || m.lost < 0.6 && f.kind.facts().attacks.iter().any(|a| a.how.far_off() && far < a.from) { (m.chases, m.apart) = (0.0, 0.0); return false }
        let to = f.kind.follows_to() * if m.hunter { HUNTERS_FURTHER } else { 1.0 };
        m.chases += dt;
        m.apart = if far > to { m.apart + dt } else { 0.0 };
        let strayed = m.home.is_some_and(|h| xz(h - f.at).length() > to * STRAYS);
        m.apart > GIVES_UP_AFTER || m.chases > if m.hunter { CHASES_FOR * HUNTERS_FURTHER } else { CHASES_FOR } || strayed
    }

    /// One that came for you, and lost you: it guesses again. The darker and the quieter you are the
    /// worse it guesses.
    fn hunts_on(&mut self, f: &mut Foe, all: &[Prey]) {
        let near = all.iter().filter(|p| matches!(p.who, Target::Hero(_)) && !p.down && !p.safe).min_by(|a, b| a.at.distance(f.at).total_cmp(&b.at.distance(f.at)));
        let Some(p) = near else { (f.mood, f.t) = (Mood::Idle, 0.0); return };
        // They have gone, and it is one of those who walk about here now.
        if p.at.distance(f.at) > HUNTS_TO { goes_home(f); return }
        f.mind.goal = Some(self.guess(p.at, p.seen));
        (f.mood, f.t) = (Mood::Look, 0.0);
    }

    /// Where those who come for somebody think they are: the harder they are to see, the further off that is.
    /// Whoever sits still in the dark behind shut windows is not found, only looked for from outside.
    pub fn guess(&mut self, at: Vec3, seen: f32) -> Vec3 {
        let wrong = 4.0 + 34.0 * (1.0 - seen).powi(2);
        let a = self.rng.range(0.0, TAU);
        let to = at + Vec3::new(a.cos(), 0.0, a.sin()) * wrong * self.rng.unit().sqrt();
        let to = Vec3::new(to.x, if wrong < 7.0 { at.y } else { self.places.ground(to.x, to.z) }, to.z);
        if seen >= HIDDEN { return to }
        let Some(k) = self.places.at(at) else { return to };
        let Some((n, home)) = k.home(at + Vec3::Y * 0.3) else { return to };
        let inside = to.cmpge(home.min - 1.0).all() && to.cmple(home.max + 1.0).all();
        let front: Vec<Vec3> = k.gates.iter().filter(|g| usize::from(g.home) == n && g.out != Vec3::ZERO && g.mid.y - home.min.y < 2.6).map(|g| g.mid + g.out * AT_THE_WINDOW).collect();
        if !inside && self.rng.chance(0.4) { return to }
        let Some(p) = self.rng.pick(&front).copied() else { return to };
        Vec3::new(p.x, self.places.ground(p.x, p.z), p.z)
    }

    /// Somebody in the dark who sits behind glass, and does not stir, is not made out from the other side of it.
    fn is_hidden(&self, eye: Vec3, p: &Prey) -> bool {
        if p.seen >= HIDDEN || !matches!(p.who, Target::Hero(_)) { return false }
        let d = p.eye - eye;
        self.places.ray(eye, d.normalize_or(Vec3::Y), d.length()).is_some_and(|w| matches!(w.what, What::Gate(..)))
    }

    /// Goes to a place, one way or another. True once it is there.
    fn goes(&mut self, f: &mut Foe, to: Vec3, go: &mut Vec2, looks: &mut usize, dt: f32) -> bool {
        let d = to - f.at;
        let flat_far = xz(d).length();
        if flat_far < 0.9 && d.y.abs() < 1.6 { return true }
        let facts = f.kind.facts();
        let direct = flat_far < 40.0 && d.y.abs() < 1.2 && f.mind.stuck < 0.3 && self.places.sees(f.at + Vec3::Y * 0.55, to + Vec3::Y * 0.55);
        if direct || f.kind.aloft() > 0.0 || f.kind.strides() {
            f.mind.way = Way::default();
            *go = xz(d).normalize_or_zero();
            if f.mind.stuck > 0.6 {
                // Round whatever it is.
                *go = Vec2::from_angle(if f.id.is_multiple_of(2) { 1.2 } else { -1.2 }).rotate(*go);
            }
            return false;
        }
        let stale = f.mind.way_for.distance(to) > 2.5 || (f.mind.way.points.is_empty() && f.mind.way.through.is_none()) || f.mind.stuck > 0.8;
        // A way is looked for a little at a time, one after another: all at once it would hold up the picture.
        let mine = self.seeking.as_ref().is_some_and(|s| s.0 == f.id);
        if stale && f.mind.way_age > 0.7 && *looks > 0 && (mine || self.seeking.is_none()) {
            // Something a long way off is gone toward first.
            let part = if flat_far > 26.0 { f.at + d * (24.0 / flat_far) } else { to };
            let mut s = self.seeking.take().map(|s| s.1).filter(|s| s.to().distance(part) < TURNS_ROUND).unwrap_or_else(|| Search::new(f.at, part, facts.wide, facts.tall, f.wild(), looks_for(f.at, part)));
            if s.go_on(&self.places, looks) {
                f.mind.way = s.way();
                // Where there is no way, one is not looked for again at once: it costs as much as all else together.
                let none = f.mind.way.points.len() < 2 && f.mind.way.through.is_none();
                (f.mind.way_for, f.mind.way_age, f.mind.stuck) = (to, self.rng.unit() * 0.3 - if none { NO_WAY_WAITS } else { 0.0 }, 0.0);
                // It has gone on meanwhile: where it began to look is behind it.
                if f.mind.way.points.len() > 1 { f.mind.way.points.remove(0); }
            } else { self.seeking = Some((f.id, s, self.steps)) }
        }
        while let Some(p) = f.mind.way.points.first() {
            if xz(*p - f.at).length() < 0.45 { f.mind.way.points.remove(0); } else { break }
        }
        // Corners are cut where nothing is in the way.
        if f.mind.way.points.len() > 2 && (f.mind.way.points[2].y - f.at.y).abs() < 0.3 && (self.steps + u64::from(f.id)).is_multiple_of(9) && self.places.sees(f.at + Vec3::Y * 0.4, f.mind.way.points[2] + Vec3::Y * 0.4) { f.mind.way.points.remove(0); }
        if let Some(p) = f.mind.way.points.first() {
            let p = *p;
            *go = xz(p - f.at).normalize_or_zero();
            if f.mind.stuck > 0.25 && let Some(past) = self.window_past(f.at, p) {
                // In at the window.
                f.at = past;
                (f.mood, f.t, f.mind.wait, f.mind.stuck) = (Mood::Rest, 0.0, 0.7, 0.0);
            }
        } else if f.mind.way.through.is_some() && f.wild() {
            f.mind.swinging_at = f.mind.way.through;
            if f.mind.wait <= 0.0 { (f.mood, f.t, f.attack) = (Mood::Wind, 0.0, 0) }
        } else { *go = xz(d).normalize_or_zero() * 0.5 }
        let _ = dt;
        false
    }

    /// The other side of a window that is open, on the way from one place to another.
    fn window_past(&self, at: Vec3, to: Vec3) -> Option<Vec3> {
        let c = super::world::chunk_of(at);
        let k = self.places.made.get(&c)?;
        let (n, g) = k.gates.iter().enumerate().find(|(_, g)| !g.door && xz(g.mid - at).length() < 1.5 && (g.mid.y - at.y) < 2.4 && g.mid.y > at.y)?;
        if self.places.shut(c, n as u16).shut() { return None }
        let across = if g.half.x < g.half.z { Vec3::X } else { Vec3::Z };
        let (a, b) = ((at - g.mid).dot(across), (to - g.mid).dot(across));
        if a * b >= 0.0 { return None }
        let q = g.mid + across * 0.85 * b.signum();
        let y = self.places.support(Vec3::new(q.x, at.y + 0.5, q.z), 0.25, 0.6);
        let past = Vec3::new(q.x, y, q.z);
        self.places.blocked(past + Vec3::Y * 0.05, 0.25, 1.4).is_none().then_some(past)
    }

    #[allow(clippy::too_many_arguments)]
    fn chase(&mut self, f: &mut Foe, prey: Option<Prey>, seen: bool, go: &mut Vec2, face: &mut Option<f32>, out: &mut Out, looks: &mut usize, dt: f32) {
        let facts = f.kind.facts();
        f.mind.swinging_at = None;
        let Some(p) = prey else {
            let goal = f.mind.goal;
            if let Some(g) = goal && !self.goes(f, g, go, looks, dt) { *go *= facts.run * 0.7; return }
            f.mind.goal = None;
            (f.mood, f.t) = (if f.side == Side::Friend { Mood::Idle } else { Mood::Look }, 0.0);
            return;
        };
        if f.mind.lost > FORGETS { f.mind.target = None; return }
        if f.mind.lost < 1.2 { f.mind.goal = Some(p.at) }
        let d = p.at - f.at;
        let far = xz(d).length() - p.wide;
        let level = d.y.abs() < facts.tall.max(2.2);
        if seen && f.mind.wait <= 0.0 {
            // Everything it could do from here.
            // But no blow at what it cannot turn round to in time: it would run past, turn, and miss again for ever.
            let off = turn(f.yaw, toward(xz(d))).abs();
            // Nor with the hand at somebody behind a wall. A pane or a board is something else: that breaks.
            let chest = f.at + Vec3::Y * (facts.tall * 0.6).min(1.2);
            let walled = || self.places.ray(chest, (p.at + Vec3::Y - chest).normalize_or(Vec3::Y), chest.distance(p.at + Vec3::Y)).is_some_and(|w| !matches!(w.what, What::Gate(..) | What::Placed(..)));
            let walled = far < HANDS_REACH && walled();
            let can: Vec<u8> = facts.attacks.iter().enumerate().filter(|(_, a)| !(walled && a.how.by_hand())).filter(|(_, a)| !matches!(a.how, How::Swipe | How::Lunge(_)) || off < a.wind * AIMS_FOR * TURNS).filter(|(_, a)| match a.how {
                // Without a siren it has nothing to call with.
                how if f.broken >= f.kind.sirens() && f.kind.needs_sirens(how) => false,
                How::Swipe => far < a.from && level,
                How::Lunge(_) => far < a.from && far > 1.5 && level && d.y.abs() < 1.2,
                How::Snatch(_) => far < a.from && matches!(p.who, Target::Hero(_)),
                How::Mend(r) => self.director.wounded.iter().any(|(id, at)| *id != f.id && at.distance(f.at) < r),
                How::Brood(_) | How::Flash(_) => far < a.from,
                How::Lob(r) => far < a.from && far > r + 2.5,
                How::Slam(_) | How::Blast(_) => far < a.from && level,
                How::Shot(_) | How::Beam => far < a.from && (far > 3.0 || facts.attacks.len() == 1 || f.kind == Kind::Kite),
                How::Scream => far < a.from,
                How::Volley(..) => far < a.from && far > 2.5,
                How::Pull(_) => far < a.from && far > 3.5,
                How::Blink(_) => far < a.from && far > 5.0 && matches!(p.who, Target::Hero(_)),
                How::Rally(_) => far < a.from && f.spurred <= 0.0,
                How::LastBreath(_) => false,
            }).map(|(i, _)| i as u8).collect();
            if let Some(n) = self.rng.pick(&can).copied() {
                (f.mood, f.t, f.attack) = (Mood::Wind, 0.0, n);
                f.aim = p.at;
                let cue = match facts.attacks[usize::from(n)].how { How::Beam | How::Slam(_) => Cue::Servo, How::Blast(_) | How::Flash(_) => Cue::Beep, How::Shot(_) if f.kind == Kind::Rustler => return, _ => Cue::WindUp };
                out.tells.push(Tell::Cue { cue, at: f.at });
                return;
            }
        }
        let likes = f.kind.habit(|h| if let Habit::Keeps(m) = h { Some(*m) } else { None });
        let shoots = likes.is_some() || f.kind != Kind::Vendor && !facts.great && facts.attacks.iter().any(|a| a.how.far_off());
        let keeps = if let Some(m) = likes { m } else if shoots { 9.0 } else { facts.wide + 0.75 };
        if seen && far < keeps {
            // Close enough: round it, or a step back.
            let to = xz(d).normalize_or_zero();
            let side = Vec2::new(-to.y, to.x) * if (f.t * 0.4 + f.id as f32).sin() > 0.0 { 1.0 } else { -1.0 };
            *go = if shoots { side * 0.7 - to * if far < keeps * 0.6 { 0.7 } else { 0.0 } } else if facts.build == Build::Beast { side } else { Vec2::ZERO } * facts.run * 0.5;
            *face = Some(toward(to));
        } else if let Some(goal) = f.mind.goal {
            if self.goes(f, goal, go, looks, dt) && !seen { f.mind.goal = None; f.mind.lost = f.mind.lost.max(FORGETS - 3.0) }
            *go *= facts.run;
            // Fast ones come in curves.
            if facts.run > 6.0 && seen && far > 4.0 { *go = Vec2::from_angle((f.t * 2.2 + f.id as f32).sin() * 0.55).rotate(*go) }
        } else {
            *face = Some(f.yaw + dt * 2.0);
        }
    }

    fn acts(&mut self, f: &mut Foe, prey: Option<Prey>, out: &mut Out, dt: f32) {
        let Some(a) = f.attack().copied() else { f.mood = Mood::Hunt; return };
        let way = f.facing();
        let (id, attack, level) = (f.id, f.attack, f.level);
        let over = |f: &mut Foe| { (f.mood, f.t) = (Mood::Rest, 0.0); f.mind.wait = 0.15 + (f.id % 5) as f32 * 0.09 };
        // A door, not a person.
        if let Some(what) = f.mind.swinging_at.take() {
            out.batters.push((what, a.harm.max(10.0) * 1.1 * Foe::strength(level) * if f.kind.facts().poise > 10.0 { 2.5 } else { 1.0 }));
            over(f);
            f.mind.way_age = f.mind.way_age.max(0.5);
            return;
        }
        let judge = |f: &Foe| Tell::Judge { foe: id, attack, at: f.at, way };
        match a.how {
            How::Swipe => { out.tells.push(judge(f)); self.sweep(f, a, a.from, out); over(f) }
            How::Lunge(metres) | How::Snatch(metres) => {
                let long = LUNGE.max(metres / LUNGE_PACE);
                let share = (1.0 - f.t / long).clamp(0.0, 1.0);
                let was = f.at;
                self.moves(f, way * metres / long * (0.5 + share), dt);
                if metres >= CHARGE && f.t > dt * 1.5 && xz(f.at - was).length() < metres / long * dt * 0.2 {
                    // Straight into the wall: now it is your turn.
                    out.tells.push(Tell::Blast { at: f.at + Vec3::new(way.x, 0.6, way.y), reach: 1.6, element: Element::None });
                    out.tells.push(Tell::Cue { cue: Cue::Crash, at: f.at });
                    (f.mood, f.t, f.mind.shake) = (Mood::Stagger, -1.6, 0.0);
                    return;
                }
                let near = prey.is_some_and(|p| xz(p.at - f.at).length() < f.kind.facts().wide + p.wide + 0.75);
                if !f.mind.done && (near || f.t >= long) { f.mind.done = true; out.tells.push(judge(f)); self.sweep(f, a, 1.6, out) }
                if f.t >= long { over(f) }
            }
            How::Volley(many, speed) => {
                let from = self.places.before(f.head().0, Vec3::new(way.x, -0.2, way.y).normalize_or(Vec3::NEG_Y), 0.5);
                let to = prey.map_or(from + Vec3::new(way.x, 0.0, way.y) * 10.0, |p| p.at + Vec3::Y * 0.9);
                // A fan of them, with room between for whoever stands still and sees where.
                for i in 0..many {
                    let off = (f32::from(i) - f32::from(many - 1) * 0.5) * 0.16;
                    let dir = glam::Quat::from_rotation_y(off) * (to - from).normalize_or(Vec3::NEG_Z);
                    out.tells.push(Tell::Shot(Shot { id: self.new_shot_id(), whose: Whose::Foe(f.id), at: from, vel: dir * speed, gravity: 0.0, kind: ShotKind::Bolt, harm: a.harm * Foe::strength(level), reach: 0.0, element: a.element, left: 3.0, level }));
                }
                out.tells.push(Tell::Cue { cue: Cue::Zap, at: from });
                over(f);
            }
            How::Pull(_) => { out.tells.push(judge(f)); out.tells.push(Tell::Cue { cue: Cue::Lob, at: f.at }); over(f); f.mind.wait = 0.1 }
            How::Blink(behind) => {
                if let Some(p) = prey {
                    let back = xz(p.look).normalize_or(way);
                    let to = p.at - Vec3::new(back.x, 0.0, back.y) * behind;
                    let to = Vec3::new(to.x, self.places.support(to + Vec3::Y * 0.5, 0.3, 0.8), to.z);
                    if (to.y - p.at.y).abs() < 1.5 && self.places.blocked(to + Vec3::Y * 0.1, 0.35, 1.7).is_none() && self.places.sees(p.eye, to + Vec3::Y) {
                        out.tells.push(Tell::Rises { at: f.at, good: false });
                        out.tells.push(Tell::Rises { at: to, good: false });
                        out.tells.push(Tell::Cue { cue: Cue::Dodge, at: to });
                        f.at = to;
                        f.yaw = toward(back);
                    }
                }
                // It lets you turn round. That is the trick.
                over(f);
                f.mind.wait = 0.45;
            }
            How::Rally(r) => {
                out.rallies.push((f.id, f.at, r));
                out.tells.push(Tell::Cue { cue: Cue::Horn, at: f.at });
                f.spurred = SPUR_SECONDS;
                over(f);
            }
            How::LastBreath(_) => over(f),
            How::Slam(r) => {
                out.tells.push(judge(f));
                out.tells.push(Tell::Blast { at: f.at, reach: r * 0.8, element: Element::None });
                self.sweep(f, a, r, out);
                over(f);
            }
            How::Blast(r) => {
                out.blasts.push((f.at + Vec3::Y, r));
                out.tells.push(Tell::Blast { at: f.at + Vec3::Y, reach: r, element: a.element });
                out.tells.push(judge(f));
                self.sweep(f, a, r, out);
                out.noises.push((f.at, 60.0));
                out.hits.push((f.id, f.id, f.most * 4.0));
                over(f);
            }
            How::Shot(speed) => {
                let from = self.places.before(f.head().0, Vec3::new(way.x, -0.15, way.y).normalize_or(Vec3::NEG_Y), 0.5);
                let Some(p) = prey else { over(f); return };
                let mid = p.at + Vec3::Y * 1.0;
                let time = from.distance(mid) / speed;
                let lead = mid + p.vel * time * if f.kind == Kind::Rustler { 0.5 } else { 0.7 };
                let miss = from.distance(mid) * if f.kind == Kind::Rustler { 0.045 } else { 0.02 } * (1.4 - p.seen * 0.6);
                let to = lead + Vec3::new(self.rng.range(-miss, miss), self.rng.range(-miss, miss) * 0.6, self.rng.range(-miss, miss));
                let shot = Shot {
                    id: self.new_shot_id(), whose: Whose::Foe(f.id), at: from, vel: (to - from).normalize_or(Vec3::NEG_Y) * speed, gravity: 0.0, kind: if f.kind == Kind::Rustler { ShotKind::Bullet } else { ShotKind::Bolt }, harm: a.harm * Foe::strength(level), reach: 0.0,
                    element: if a.element == Element::None { f.twist.map_or(Element::None, Twist::element) } else { a.element }, left: 4.0, level,
                };
                out.tells.push(Tell::Shot(shot));
                out.tells.push(Tell::Cue { cue: if f.kind == Kind::Rustler { Cue::Smg } else { Cue::Zap }, at: from });
                over(f);
            }
            How::Beam => {
                if let Some(p) = prey { let step = (p.at - f.aim).clamp_length_max(3.4 * dt); f.aim += step }
                if f.t >= BEAM { over(f) }
            }
            How::Mend(r) => {
                out.mends.push((f.id, f.at, r));
                out.tells.push(Tell::Cue { cue: Cue::Heal, at: f.at });
                over(f);
            }
            How::Brood(many) => {
                out.broods.push((many, level, f.at));
                out.tells.push(Tell::Cue { cue: Cue::Hatch, at: f.at });
                over(f);
                f.mind.wait = 5.0;
            }
            How::Flash(_) => { out.tells.push(judge(f)); over(f); f.mind.wait = 0.3 }
            How::Lob(reach) => {
                let Some(p) = prey else { over(f); return };
                let from = f.at + Vec3::Y * f.kind.facts().tall * 1.05;
                let time = (from.distance(p.at) / 13.0).clamp(1.2, 2.3);
                let to = p.at + p.vel * time * 0.55 + Vec3::new(self.rng.range(-1.0, 1.0), 0.0, self.rng.range(-1.0, 1.0));
                let vel = (to - from) / time + Vec3::Y * 0.5 * PARCEL_FALLS * time;
                let shot = Shot { id: self.new_shot_id(), whose: Whose::Foe(f.id), at: from, vel, gravity: PARCEL_FALLS, kind: ShotKind::Parcel, harm: a.harm * Foe::strength(level), reach, element: a.element, left: 6.0, level };
                out.tells.push(Tell::Shot(shot));
                out.tells.push(Tell::Cue { cue: Cue::Lob, at: from });
                over(f);
            }
            How::Scream => {
                out.tells.push(Tell::Cue { cue: if f.kind == Kind::Crier { Cue::Crier } else { Cue::Scream }, at: f.at });
                out.noises.push((prey.map_or(f.at, |p| p.at), 70.0));
                let at = f.at;
                if self.foes.len() < super::director::MOST_FOES { self.director.owed.push((at, 2 + usize::from(self.phase_at(at) == Phase::Curfew) * 2)) }
                over(f);
                f.mind.wait = 9.0;
            }
        }
    }

    /// What a blow does to the others in its way who are not on its side.
    fn sweep(&mut self, f: &Foe, a: Attack, reach: f32, out: &mut Out) {
        let round = !matches!(a.how, How::Swipe | How::Lunge(_));
        // `self.foes` is empty while they think: whom it is after is all it can hit.
        let Some(Target::Foe(id)) = f.mind.target else { return };
        let _ = (round, reach);
        out.hits.push((f.id, id, a.harm * Foe::strength(f.level) * if f.side == Side::Friend { 2.6 } else { 1.6 }));
    }

    /// How far it is from whom it goes with, if it goes with anybody.
    fn behind(f: &Foe, all: &[Prey]) -> f32 {
        if f.side != Side::Friend { return 0.0 }
        all.iter().find(|p| p.who == Target::Hero(f.mind.leader)).or(all.first()).map_or(0.0, |p| p.at.distance(f.at))
    }

    fn follow(&mut self, f: &mut Foe, all: &[Prey], go: &mut Vec2, face: &mut Option<f32>, looks: &mut usize) {
        if let Some(p) = all.iter().find(|p| p.who == Target::Hero(f.mind.leader)).or(all.first()) {
            let d = p.at - f.at;
            let far = d.length();
            f.health = (f.health + f.most * 0.02 / 60.0).min(f.most);
            if f.heel != Heel::Follows { if far > 0.5 && far < SEES_OFF { *face = Some(toward(xz(d))) } return }
            if far > KEEPS_BEHIND {
                self.goes(f, p.at, go, looks, 1.0 / 60.0);
                *go *= if far > 9.0 { f.kind.facts().run * 1.35 } else { f.kind.facts().walk * 2.4 };
            } else if far < STEPS_BACK {
                // Out of the way, and to the side.
                let from = -xz(d).normalize_or(Vec2::X);
                *go = (from + Vec2::new(-from.y, from.x) * 0.6).normalize_or(from) * f.kind.facts().walk * 2.0;
                *face = Some(toward(xz(d)));
            } else { *face = Some(toward(xz(d))) }
        }
    }
}

/// How far round it is from one way to another, the short way.
pub fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// It leaves off, and goes back to where it was and what it did there.
fn goes_home(f: &mut Foe) {
    let m = &mut f.mind;
    (m.target, m.goal, m.lost, m.hunter) = (None, m.home, 0.0, false);
    (m.returns, m.chases, m.apart, m.tired) = (m.home.is_some(), 0.0, 0.0, TIRED_FOR);
    m.way = Way::default();
    (f.mood, f.t) = (if m.home.is_some() { Mood::Walk } else { Mood::Idle }, 0.0);
}

/// What one is told when one as tall as a house has seen one.
fn found_out(kind: Kind) -> Option<&'static str> {
    Some(match kind {
        Kind::Crier => "THE CRIER HAS SEEN YOU. SHOOT ITS SIRENS, OR GET INSIDE.",
        Kind::Watchman => "ITS LAMP IS ON YOU. SHOOT IT OUT, OR GET OUT OF THE LIGHT.",
        Kind::Outage => "THE OUTAGE HAS SEEN YOU. BREAK ITS GLASS. KEEP AWAY FROM ITS FEET.",
        Kind::WavingMan => "HE WAVES AT YOU. HE WAVES HARDER THE LESS IS LEFT OF HIM.",
        _ => return None,
    })
}
fn facts_great(k: Kind) -> bool {
    k.facts().great
}

/// What it says when it sees you.
fn call(kind: Kind) -> Cue {
    match kind { Kind::Crier => Cue::Crier, Kind::Watchman => Cue::Horn, Kind::Outage => Cue::MastHum, Kind::WavingMan => Cue::TubeRoar, Kind::Hound => Cue::Bark, Kind::Screamer | Kind::Runner => Cue::Shriek, Kind::Hauler | Kind::Foreman | Kind::Collector | Kind::Boiler => Cue::Growl, Kind::Strider => Cue::Horn, Kind::Tick | Kind::Kite | Kind::Photographer => Cue::Beep, Kind::Magpie => Cue::Caw, Kind::Matron => Cue::Hatch, Kind::Vendor | Kind::Champion => Cue::Bell, Kind::Plough | Kind::Teddy | Kind::Undertaker => Cue::Growl, Kind::Commuter | Kind::Scarecrow | Kind::Barber => Cue::Shriek, Kind::Moth | Kind::Wasp | Kind::Angel | Kind::Owl => Cue::Beep, Kind::DrumMajor | Kind::Locomotive | Kind::Conductor => Cue::Horn, Kind::Chandelier | Kind::Ballerina | Kind::Carousel | Kind::LostProperty => Cue::Bell, Kind::PiggyBank => Cue::Bark, _ => Cue::Groan }
}
