//! Everybody and everything that moves or has been changed: asked for anew every frame, from what the
//! rules say of them.

use super::{Play, finds, pastimes, easel::{Easel, key}, fx::Fx, poses::{self, Falls, Grips, Hands, Held, Moves, Swing}, props, riders, vehicles, sheet, wrecks, treads::{Goes, Tread}, scene::{Beam, Shine}, sky::Eye};
use crate::{
    data::{blades::Path, bodies::{self, Body, Stance, bend, man::*}, foes::{Build, Habit, How, Kind, Twist}, happenings::Prop, guns::{Gun, GunKind, GunSeed, Maker}, fits::Worked, lore::Scene, rig, recipes::Works, stuff::{Element, Rare, Stuff}},
    sim::{
        Game, body::flat, shown, car::Car, chunk::{CarKind, Job}, director::{Event, Stage},
        arrive::Comes, foe::{Foe, Mood, Side, turn}, game::{EATS, EMOTES_FROM, MENDS, Mate, News, Pose, ShotKind, THROWS, Whose}, loot::Loot, world::{CHUNK, chunk_of, train},
    },
};
use bevy::prelude::*;
use oz_core::{model::{BlockModel, Paint}, noise::{hash3, smooth}};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

/// Metres before his feet at which the watchman's lamp meets the ground.
const WATCHES_AT: f32 = 9.0;
/// Metres to which each sort of thing is drawn: doors and boards, small things, and what somebody built.
const DOORS: f32 = 62.0;
const SMALL: f32 = 38.0;
/// How soon what is looted swings open (1/s).
const OPENS: f32 = 7.0;
/// Metres behind the eye to which creatures are kept, for the light of some reaches that far ahead of
/// it, and to which everything else is.
const LIT_BEHIND: f32 = 24.0;
const SEEN_BEHIND: f32 = 7.0;
const BUILT: f32 = 120.0;
/// Seconds one that has fallen takes to sink away at the end.
const SINKS: f32 = 1.6;

/// How somebody goes, from one frame to the next.
#[derive(Clone, Copy)]
pub(super) struct Gait {
    pub at: Vec3,
    pub yaw: f32,
    /// How far into a stride, and how fast, smoothed.
    pub phase: f32,
    pub pace: f32,
    /// How fast it turns, in radians a second, smoothed, and when it was first shown.
    turns: f32,
    since: f32,
    seen: f32,
}

/// How soon somebody shown is where they are, in shares a second.
const FOLLOWS: f32 = 34.0;
/// A stance held by somebody is left for the next one this fast, in shares a second; and when a blow lands.
const EASES: f32 = 15.0;
const SNAPS: f32 = 38.0;
/// Metres the feet go for each radian one turns on the spot, and how far one leans into a bend.
const SHUFFLE: f32 = 0.55;
const BANKS: f32 = 0.022;
const BANKS_MOST: f32 = 0.16;
/// Seconds until a hole in the ice has frozen over.
const HOLE_STAYS: f32 = 40.0;
/// Links left of the chain a chandelier hung on.
const CHAIN: usize = 7;
/// Seconds a friend who comes into the world takes, and what stands by the road to come and to go.
const JOINS: f32 = 0.7;
const PROP_EASES: f32 = 0.45;

#[derive(Resource, Default)]
pub struct Cast {
    /// The world they are all in: what is remembered of one is of no use in another.
    seed: Option<u64>,
    gaits: HashMap<u64, Gait>,
    /// For how long somebody has sat.
    pub(super) sits: HashMap<u64, f32>,
    pub(super) bodies: HashMap<u64, Body>,
    doors: HashMap<(IVec2, u16), f32>,
    /// How far open what was looted stands.
    opens: HashMap<(IVec2, u16), f32>,
    /// Bodies that are on their way.
    ahead: super::ahead::Ahead,
    /// What the things to come across have moved by.
    finds: finds::Kept,
    /// Who was hit: the hit, how many there were, and how much of it is still felt.
    flinch: HashMap<u32, (crate::sim::foe::Felt, f32)>,
    /// What lies about and has been seen.
    known: std::collections::HashSet<u32>,
    /// How each held itself a moment ago.
    pub(super) held: HashMap<u64, Stance>,
    /// What stands by the road, and how much of it is there.
    by_road: HashMap<u32, (Event, f32)>,
    /// What came one's way, as it is shown.
    pub(super) meets: HashMap<u32, super::encounters::Shown>,
    /// Everybody on two legs, from one frame to the next.
    pub(super) people: HashMap<u64, Walker>,
    /// How each gun is held.
    pub(super) grips: HashMap<GunSeed, (Gun, Grips)>,
    /// Where the muzzle is of whoever aims, for what comes out of it.
    pub(super) muzzles: HashMap<u8, Vec3>,
    /// Which shots have been seen leaving a hand.
    thrown: std::collections::HashSet<u32>,
    sheets: Vec<sheet::Motion>,
    /// Where the ice broke, how long what went through is, and when.
    holes: HashMap<u32, (Vec3, f32, f32)>,
}

/// What is remembered of how somebody on two legs moves.
#[derive(Clone, Copy, Default)]
pub(super) struct Walker {
    tread: Tread,
    /// Eased: how much one runs, is crouched, aims, guards; how far what one holds is drawn; how much one was just kicked.
    runs: f32,
    low: f32,
    aim: f32,
    guard: f32,
    drawn: f32,
    kick: f32,
    pitch: f32,
    heads: Vec2,
    /// What is in the hands, to know when it is something else.
    holds: u64,
    /// Seconds since the last shot, and where that went.
    fired: Option<(f32, Vec3)>,
    /// Seconds since something was thrown.
    threw: Option<f32>,
    /// What sort of thing one does, how one held oneself, and how much of that is still seen.
    does: u8,
    last: Stance,
    from: Stance,
    fades: f32,
    /// How one stood when one fell, and which way that goes.
    fell: Option<(Stance, Falls)>,
    /// How far one is with helping, and with being helped, and how much one does.
    helps: f32,
    raised: f32,
    seen: f32,
}

/// How soon each of these follows, in shares a second.
const RUNS_IN: f32 = 7.0;
const CROUCHES: f32 = 11.0;
const AIMS: f32 = 15.0;
const GUARDS: f32 = 20.0;
const KICKS: f32 = 13.0;
/// Seconds somebody keeps a gun up after a shot, to draw what one holds, and to throw.
const STAYS_UP: f32 = 1.2;
const DRAWS_IN: f32 = 0.28;
const THROWS_IN: f32 = 0.75;
/// What share of a throw is over when the thing leaves the hand.
const LEAVES_HAND: f32 = 0.55;
/// Seconds from one sort of doing to another.
const FADES: f32 = 0.22;
/// Seconds getting up takes to be seen, after somebody is up.
const GETS_UP: f32 = 0.9;
/// Metres beyond which nobody sees what a foot stands on.
const FEET_SEEN: f32 = 38.0;
/// Seconds for which those who are not seen any more are remembered.
const FORGOTTEN: f32 = 3.0;

/// Seconds eating and mending take.
const EATS_IN: f32 = 0.9;

fn ease(v: &mut f32, to: f32, fast: f32, dt: f32) { *v += (to - *v) * (1.0 - (-fast * dt).exp()) }

/// Whoever helps, whoever is helped, and how far they are with it (0 to 1), if somebody is one of the two. THE ONE
/// PLACE that decides this. It is what whoever keeps the world counts, so everybody sees the same.
fn helped(game: &Game, who: u8) -> Option<(u8, u8, f32)> {
    game.helper(who).or_else(|| game.helped(who)).map(|h| (h.by, h.who, h.k))
}

impl Walker {
    /// Somebody who held themself like that a moment ago, seeing to something that is no business of ours.
    pub(super) fn was(stance: Stance, now: f32) -> Self { Self { last: stance, from: stance, fades: 1.0, seen: now, ..Self::default() } }
    /// How they held themself.
    pub(super) fn stance(&self) -> Stance { self.last }
    /// Goes on, and says how it goes. `legs` is how long they are next to those of somebody of 1.8 metres.
    #[allow(clippy::too_many_arguments)]
    fn goes(&mut self, game: &Game, g: &Gait, size: f32, legs: f32, home: [Vec2; 2], aloft: bool, drags: f32, near: bool, dt: f32, now: f32) -> Moves {
        let strafes = poses::strafes(self.heads);
        let w = Goes { at: g.at, yaw: g.yaw + strafes, legs, home, aloft, drags, borne: Vec3::ZERO };
        // Up a stair, but not onto what is higher than a knee.
        if near { self.tread.goes(&w, |p| game.places.support(p + Vec3::Y * 0.05, 0.03, 0.42 * legs), dt) } else { self.tread.goes(&w, |_| g.at.y, dt) }
        ease(&mut self.runs, self.tread.runs(legs), RUNS_IN, dt);
        self.heads = self.tread.heads(g.yaw);
        self.seen = now;
        Moves { tread: self.tread, soles: poses::soles(&self.tread, g.at, g.yaw, size), runs: self.runs, low: self.low, heads: self.heads, pitch: self.pitch, strafes, dodges: None, now }
    }
    /// From one sort of doing to another by way of what lies between.
    fn fades(&mut self, does: u8, mut s: Stance, dt: f32) -> Stance {
        if self.does != does { (self.does, self.from, self.fades) = (does, self.last, 1.0); if does == UPRIGHT { self.drawn = 0.0 } }
        self.fades = (self.fades - dt / FADES).max(0.0);
        if self.fades > 0.0 { s = self.from.toward(&s, smooth(1.0 - self.fades)) }
        self.last = s;
        s
    }
}
/// The sorts of doing there are, as far as going over from one to another is concerned.
const UPRIGHT: u8 = 0;
const LIES_DOWN: u8 = 1;
const CRAWLS: u8 = 2;
const RESTS: u8 = 3;
const HELPS: u8 = 4;
const EMOTES_ON: u8 = 5;

impl Gait {
    /// How fast the feet go, in metres a second.
    fn steps(&self) -> f32 {
        self.pace.max(self.turns.abs() * SHUFFLE)
    }
    /// How far it leans over into the bend it runs through.
    fn bank(&self) -> f32 {
        (self.turns * self.pace * BANKS).clamp(-BANKS_MOST, BANKS_MOST)
    }
}

impl Cast {
    /// Where somebody is shown, on the way to where they are.
    pub(super) fn goes(&mut self, id: u64, at: Vec3, yaw: f32, stride: f32, dt: f32, now: f32) -> Gait {
        let g = self.gaits.entry(id).or_insert(Gait { at, yaw, phase: hash3(id as i32, 1, 2) * TAU, pace: 0.0, turns: 0.0, since: now, seen: now });
        let k = 1.0 - (-FOLLOWS * dt).exp();
        let was = g.at;
        if g.at.distance(at) > 5.0 { g.at = at } else { g.at += (at - g.at) * k }
        let turned = turn(g.yaw, yaw) * (1.0 - (-14.0 * dt).exp());
        g.yaw += turned;
        g.turns += ((turned / dt.max(1e-4)).clamp(-9.0, 9.0) - g.turns) * (1.0 - (-9.0 * dt).exp());
        let pace = Vec2::new(g.at.x - was.x, g.at.z - was.z).length() / dt.max(1e-4);
        g.pace += (pace.min(12.0) - g.pace) * (1.0 - (-10.0 * dt).exp());
        // Nobody turns on the spot without lifting their feet.
        g.phase += g.steps() * dt * stride;
        g.seen = now;
        *g
    }

    /// Somebody one meets: as they stand while they stand, on their own feet while they go. `looks` is whose body, and
    /// `size` how much larger it is drawn than it is made.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn walks(&mut self, game: &Game, who: u64, looks: u64, g: &Gait, still: Stance, size: f32, dt: f32, now: f32) -> Stance {
        let goes = g.pace > 0.35;
        let s = self.eased(who, if goes { bodies::stands() } else { still }, 12.0, dt);
        let b = &self.bodies[&looks];
        let w = self.people.entry(who).or_default();
        let on = w.goes(game, g, b.size * size, rig::long(b, rig::Limb::FootL) * size / LEG, poses::EASY, false, 0.0, true, dt, now);
        ease(&mut w.guard, f32::from(u8::from(goes)), EASES, dt);
        // Whoever sits, lies or kneels has feet of their own.
        if s.up.y.abs() > 0.06 && w.guard < 0.5 { return s }
        let c = poses::carries(&on);
        let mut s = s.toward(&Stance { up: s.up.lerp(c.up, w.guard), ..c }, w.guard);
        poses::stands_on(b, &mut s, &on.soles);
        s
    }

    /// The stance they get to this frame, from the one they had.
    pub(super) fn eased(&mut self, who: u64, to: Stance, fast: f32, dt: f32) -> Stance {
        let s = self.held.entry(who).or_insert(to);
        *s = s.toward(&to, 1.0 - (-fast * dt).exp());
        *s
    }
}

/// The turns of legs and arms in the middle of a stride.
pub(super) fn stride(phase: f32, pace: f32, mut s: Stance, arms: f32) -> Stance {
    let a = (pace / 3.6).min(1.0) * 0.72 + if pace > 4.5 { 0.18 } else { 0.0 };
    let (l, r) = (phase.sin() * a, -phase.sin() * a);
    let lift = |p: f32| -(p.cos().max(0.0) * a * 1.35) - a * 0.18;
    s = s.set(LEG_L, l, 0.0, -0.02).set(LEG_R, r, 0.0, 0.02).set(SHIN_L, lift(phase), 0.0, 0.0).set(SHIN_R, lift(phase + PI), 0.0, 0.0);
    s.turns[ARM_L] *= bend(-l * arms, 0.0, 0.0);
    s.turns[ARM_R] *= bend(-r * arms, 0.0, 0.0);
    s.turns[CHEST] *= bend(-a * 0.12 - if pace > 4.5 { 0.16 } else { 0.0 }, phase.sin() * a * 0.14, 0.0);
    s.up.y -= (phase * 2.0).cos().abs() * a * 0.035;
    s
}

/// How far one goes from what is done with by the road before it is taken away, in metres.
const LEFT_BEHIND: f32 = 45.0;
/// How near another may come before what is left there makes room for it, in metres.
const ROOM: f32 = 5.0;

/// What stands by the road stays when it is over, unless it was used up, turned into something or came along:
/// things until one has gone on, people until one looks away.
fn stays(e: &Event, game: &Game) -> bool {
    use crate::data::happenings::Turn;
    if !matches!(e.stage, Stage::Over(_)) { return true }
    if matches!(e.turn, Turn::Mimic | Turn::Bang | Turn::Follows) { return false }
    match e.facts().prop {
        Prop::Bike | Prop::Spilt | Prop::Balloon | Prop::Rockets | Prop::Pinned => false,
        Prop::Drum if e.turn == Turn::Parade => false,
        Prop::Stranger | Prop::Camper | Prop::Small if matches!(e.turn, Turn::Duel | Turn::Ambush | Turn::Thief) => false,
        Prop::Stranger | Prop::Camper | Prop::Small => game.witnessed(e.at),
        _ => game.everybody().any(|p| p.distance(e.at) < LEFT_BEHIND),
    }
}

/// Out of the ground: the arms come first and feel for something to hold on to, then it pulls.
fn climbing(s: Stance, k: f32, now: f32) -> Stance {
    let feels = (now * 11.0).sin() * 0.35;
    let reach = s.set(ARM_L, 2.9 + feels, 0.0, -0.25).set(ARM_R, 2.9 - feels, 0.0, 0.25).set(FORE_L, 0.25 - feels, 0.0, 0.0).set(FORE_R, 0.25 + feels, 0.0, 0.0).set(HEAD, 0.45, 0.0, 0.3 * feels);
    let pull = s.set(CHEST, -0.7, 0.35 * feels, 0.0).set(ARM_L, 1.1 + 0.4 * feels, 0.0, -0.75).set(ARM_R, 1.1 - 0.4 * feels, 0.0, 0.75).set(FORE_L, 0.1, 0.0, 0.0).set(FORE_R, 0.1, 0.0, 0.0).set(HEAD, 0.7, 0.0, 0.0).set(LEG_L, 1.1, 0.0, 0.0).set(SHIN_L, -1.2, 0.0, 0.0);
    reach.toward(&pull, smooth(((k - 0.35) / 0.25).clamp(0.0, 1.0))).toward(&s, smooth(((k - 0.72) / 0.28).clamp(0.0, 1.0)))
}

/// The ground round one that climbs out of it.
fn comes_up(fx: &mut Fx, f: &Foe, k: f32, dt: f32) {
    let wide = f.kind.facts().wide.max(0.35);
    let edge = f.at + Vec3::new((k * 90.0).sin(), 0.05, (k * 77.0).cos()) * wide;
    fx.dust(edge, 0.26 + 0.2 * wide, dt * 20.0 * (1.2 - k));
    // Clods, thickest where it breaks through.
    let thick = if k < 0.25 { 34.0 } else { 9.0 };
    let many = usize::from(hash3((k * 400.0) as i32, f.id as i32, 9) < thick * dt);
    fx.pieces(edge + Vec3::Y * 0.1, Vec3::Y * 1.6, many * 3, 0.9 + 0.5 * wide, &[Paint::Mud, Paint::Concrete, Paint::Mud], false);
}

/// How one on two legs holds itself, for what it is doing.
fn foe_stance(f: &Foe, now: f32) -> Stance {
    let id = f.id as f32;
    let t = f.t;
    let kind = f.kind;
    let shamble = matches!(kind, Kind::Husk | Kind::Screamer);
    let sway = (now * 1.3 + id).sin();
    let mut s = bodies::stands();
    if shamble {
        // One shoulder low, the head to one side: nobody ever taught it to stand.
        let side = if f.id.is_multiple_of(2) { 1.0 } else { -1.0 };
        s = s.set(HIPS, -0.05, 0.0, 0.05 * side).set(CHEST, -0.18, 0.12 * side, 0.09 * side).set(HEAD, 0.12, 0.2 * sway, -0.24 * side).set(ARM_L, 0.28, 0.0, -0.05).set(ARM_R, 0.1, 0.0, 0.05);
    }
    if kind == Kind::Scarecrow && !f.awake() && f.mood != Mood::Dead { return s.set(ARM_L, 0.0, 0.0, -1.45).set(ARM_R, 0.0, 0.0, 1.45).set(FORE_L, 0.0, 0.0, 0.1).set(FORE_R, 0.0, 0.0, -0.1).set(HEAD, -0.35, 0.0, 0.2) }
    if matches!(kind, Kind::Lamphead | Kind::Vendor) && !f.awake() { if kind == Kind::Vendor && f.mood != Mood::Dead { return folded(s) } return s.set(ARM_L, 0.0, 0.0, 0.0).set(ARM_R, 0.0, 0.0, 0.0) }
    if kind == Kind::Mannequin && f.mood != Mood::Dead {
        // Another pose each time it is not looked at.
        let n = (f.at.x * 0.7).floor() as i32 + (f.at.z * 0.7).floor() as i32;
        let h = |k: i32| hash3(n, f.id as i32, k) * 2.0 - 1.0;
        let reach = if f.awake() { 1.0 } else { 0.25 };
        s = s.set(ARM_L, 0.5 + h(1) * 1.3 * reach + reach * 0.5, 0.0, -0.2 - 0.2 * h(2)).set(ARM_R, 0.5 + h(3) * 1.3 * reach + reach * 0.5, 0.0, 0.2 + 0.2 * h(4)).set(FORE_L, 0.4 + 0.4 * h(5), 0.0, 0.0).set(FORE_R, 0.4 + 0.4 * h(6), 0.0, 0.0).set(HEAD, h(7) * 0.2, h(8) * 0.5, h(9) * 0.3).set(LEG_L, h(10) * 0.35, 0.0, 0.0).set(LEG_R, -h(10) * 0.35, 0.0, 0.0);
        if !matches!(f.mood, Mood::Wind | Mood::Act) { return s }
    }
    if f.awake() && matches!(kind, Kind::Husk | Kind::Runner | Kind::Boiler | Kind::Collector) {
        s = s.set(ARM_L, 1.15 + 0.12 * sway, 0.12, -0.08).set(ARM_R, 0.95 - 0.12 * sway, -0.12, 0.08).set(FORE_L, 0.35, 0.0, 0.0).set(FORE_R, 0.5, 0.0, 0.0).set(HEAD, 0.15, 0.0, 0.2 * sway);
    }
    let armed = kind == Kind::Rustler || (f.side == Side::Friend && kind != Kind::Hound);
    if armed && f.awake() { s = s.set(ARM_R, 1.35, -0.12, 0.0).set(FORE_R, 0.15, 0.0, 0.0).set(ARM_L, 1.25, 0.55, 0.0).set(FORE_L, 0.25, 0.0, 0.0) }
    if kind == Kind::Doorman { s = s.set(ARM_L, 1.0, 0.0, 0.0).set(FORE_L, 0.3, 0.0, 0.0).set(ARM_R, 0.35, 0.0, 0.15).set(FORE_R, 0.7, 0.0, 0.0).set(HEAD, -0.05, 0.1 * sway, 0.0) }
    if kind == Kind::Champion && f.awake() { let bob = (now * 5.0).sin() * 0.08; s = s.set(ARM_L, 1.15 + bob, 0.3, -0.1).set(FORE_L, 1.35, 0.0, 0.0).set(ARM_R, 0.95 - bob, -0.3, 0.1).set(FORE_R, 1.55, 0.0, 0.0).set(CHEST, -0.15, -0.25, 0.0) }
    match kind {
        // Beats time on what hangs before him.
        Kind::DrumMajor => { let beat = (now * if f.spurred > 0.0 || f.awake() { 9.0 } else { 4.0 }).sin(); s = s.set(ARM_L, 0.55, -0.2, 0.0).set(ARM_R, 0.55, 0.2, 0.0).set(FORE_L, 0.9 + 0.35 * beat, 0.0, 0.0).set(FORE_R, 0.9 - 0.35 * beat, 0.0, 0.0) }
        // Comes on the tips of her toes, turning.
        Kind::Ballerina => { let turned = if f.awake() { 0.0 } else { now * 1.4 }; s = s.set(HIPS, 0.0, turned, 0.0).set(ARM_L, 0.6, 0.0, -1.1).set(ARM_R, 0.6, 0.0, 1.1).set(FORE_L, 0.3, 0.0, 0.7).set(FORE_R, 0.3, 0.0, -0.7) }
        // Arms wide open.
        Kind::Teddy if f.awake() => s = s.set(ARM_L, 1.2, 0.0, -0.75 + 0.1 * sway).set(ARM_R, 1.2, 0.0, 0.75 - 0.1 * sway).set(FORE_L, 0.3, 0.0, 0.0).set(FORE_R, 0.3, 0.0, 0.0),
        // The head goes from side to side, and it is not looking.
        Kind::Tuner => s = s.set(HEAD, -0.1, 0.7 * (now * 0.8 + id).sin(), 0.3 * sway).set(CHEST, -0.2, 0.0, 0.0).set(ARM_R, 0.7, 0.0, 0.0),
        Kind::Wallflower => s = s.set(ARM_L, 0.0, 0.0, -0.3).set(ARM_R, 0.0, 0.0, 0.3).set(HEAD, 0.0, 0.0, 0.3 * (f.at.x + f.at.z).sin()),
        Kind::Commuter if f.awake() => s = s.set(CHEST, -0.25, 0.0, 0.0).set(ARM_R, 1.3, 0.0, 0.0).set(FORE_R, 1.0, 0.0, 0.0),
        Kind::Cook | Kind::Janitor | Kind::Lamplighter | Kind::Undertaker | Kind::Angler | Kind::Fireman | Kind::Gardener => s = s.set(ARM_R, 0.5, 0.0, 0.05).set(FORE_R, 0.9, 0.0, 0.0),
        Kind::Barber | Kind::Conductor if f.awake() => s = s.set(ARM_L, 0.9 + 0.2 * sway, 0.0, -0.4).set(ARM_R, 0.9 - 0.2 * sway, 0.0, 0.4).set(FORE_L, 0.9, 0.0, 0.0).set(FORE_R, 0.9, 0.0, 0.0),
        _ => {}
    }
    if kind == Kind::Crier {
        // Bent a little under what it carries, the arms hanging; it listens with its head to one side.
        let lists = if f.awake() { 0.05 } else { 0.22 * (now * 0.35 + id).sin() };
        s = s.set(CHEST, -0.26, 0.0, 0.0).set(HEAD, if f.awake() { -0.05 } else { 0.12 }, 0.5 * (now * 0.3 + id).sin() * f32::from(u8::from(!f.awake())), lists).set(ARM_L, 0.16 + 0.05 * (now * 0.6).sin(), 0.0, -0.10).set(ARM_R, 0.10 - 0.05 * (now * 0.6).sin(), 0.0, 0.10).set(FORE_L, 0.22, 0.0, 0.0).set(FORE_R, 0.30, 0.0, 0.0);
    }
    if kind == Kind::Watchman {
        // He bends down to look into every window, and turns his lamp from side to side.
        let looks = if f.awake() { 0.0 } else { 0.55 * (now * 0.45 + id).sin() };
        s = s.set(CHEST, -0.22, 0.0, 0.0).set(HEAD, -0.20, looks, 0.0).set(ARM_L, 0.12, 0.0, -0.10).set(FORE_L, 0.35, 0.0, 0.0).set(ARM_R, 0.45, 0.0, 0.14).set(FORE_R, 0.55, 0.0, 0.0);
    }
    if kind == Kind::Outage {
        // Steel does not bend much. It leans into every step, and what hangs from it swings.
        s = s.set(CHEST, -0.12, 0.05 * (now * 0.7).sin(), 0.05 * (now * 0.9 + id).sin()).set(HEAD, -0.1, 0.35 * (now * 0.4 + id).sin(), 0.0).set(ARM_L, 0.30 + 0.06 * (now * 0.8).sin(), 0.0, -0.34).set(ARM_R, 0.26 - 0.06 * (now * 0.8).sin(), 0.0, 0.34).set(FORE_L, 0.5, 0.0, 0.1).set(FORE_R, 0.45, 0.0, -0.1);
    }
    if kind == Kind::WavingMan {
        // The wind does it. Nothing in him has a say, and there is more of it the less is left of him.
        let pace = 1.0 + 1.2 * (1.0 - f.health / f.most.max(1.0));
        let t = now * pace + id * 1.7;
        let (a, c) = ((t * 2.3).sin() + 0.5 * (t * 5.1).sin(), (t * 2.9 + 1.0).sin() + 0.5 * (t * 4.3).sin());
        s = s.set(HIPS, 0.10 * (t * 1.9).sin(), 0.0, 0.12 * (t * 2.3).sin()).set(CHEST, 0.24 * (t * 2.3 - 0.8).sin(), 0.3 * (t * 1.3).sin(), 0.26 * (t * 2.7 - 0.8).sin()).set(HEAD, 0.30 * (t * 2.3 - 1.6).sin(), 0.0, 0.34 * (t * 2.7 - 1.6).sin())
            .set(ARM_L, 0.3 * c, 0.0, -2.35 + 0.55 * a).set(ARM_R, 0.3 * a, 0.0, 2.35 + 0.55 * c).set(FORE_L, 0.0, 0.0, 0.9 * (t * 3.7 - 1.2).sin()).set(FORE_R, 0.0, 0.0, 0.9 * (t * 3.3 - 1.2).sin());
    }
    if kind == Kind::Postmaster { s = s.set(ARM_L, 0.55, 0.2, 0.0).set(FORE_L, 1.0, 0.0, 0.0) }
    if kind == Kind::Warden { s = s.set(ARM_L, 0.95, 0.35, 0.0).set(FORE_L, 0.35, 0.0, 0.0).set(ARM_R, 0.5, 0.0, 0.1).set(FORE_R, 0.7, 0.0, 0.0) }
    if kind.facts().build == Build::Crawl {
        s = Stance::default().set(HIPS, -1.36, 0.0, 0.0).set(CHEST, 0.42, 0.0, 0.0).set(HEAD, 0.85, 0.12 * sway, 0.1).set(ARM_L, 2.3, 0.0, -0.3).set(ARM_R, 2.3, 0.0, 0.3).set(FORE_L, 0.3, 0.0, 0.0).set(FORE_R, 0.3, 0.0, 0.0);
        s.up = Vec3::new(0.0, -0.78, 0.45);
    }
    let a = f.attack();
    match f.mood {
        Mood::Wind => {
            let k = smooth((t / a.map_or(0.6, |a| a.wind)).clamp(0.0, 1.0) * 1.15);
            let up = match a.map(|a| a.how) {
                // Blows are worked out from the shoulder: see `poses::bare_hands`.
                Some(How::Slam(_)) => s,
                Some(How::Lunge(_)) => { let mut s = s.set(HIPS, -0.35, 0.0, 0.0).set(ARM_L, -0.7, 0.0, -0.3).set(ARM_R, -0.7, 0.0, 0.3).set(LEG_L, 0.9, 0.0, 0.0).set(SHIN_L, -1.2, 0.0, 0.0).set(LEG_R, 0.5, 0.0, 0.0).set(SHIN_R, -1.2, 0.0, 0.0).set(HEAD, 0.4, 0.0, 0.0); s.up.y -= 0.24; s }
                Some(How::Scream | How::Blast(_)) => s.set(ARM_L, 0.5, 0.0, -1.1).set(ARM_R, 0.5, 0.0, 1.1).set(CHEST, 0.4, 0.0, 0.0).set(HEAD, 0.5, 0.0, 0.1 * (now * 50.0).sin()),
                Some(How::Mend(_)) => s.set(ARM_L, 2.6, 0.0, -0.5).set(ARM_R, 2.6, 0.0, 0.5).set(HEAD, 0.5, 0.0, 0.0).set(CHEST, 0.2 + 0.05 * (now * 14.0).sin(), 0.0, 0.0),
                Some(How::Lob(_)) => s.set(ARM_L, 2.9, 0.0, 0.0).set(FORE_L, 0.4, 0.0, 0.0).set(CHEST, 0.4, 0.4, 0.0),
                Some(How::Flash(_)) => s.set(HIPS, -0.12, 0.0, 0.0).set(ARM_L, 1.7, 0.5, 0.0).set(FORE_L, 1.3, 0.0, 0.0).set(ARM_R, 1.7, -0.5, 0.0).set(FORE_R, 1.3, 0.0, 0.0),
                Some(How::Volley(..) | How::Rally(_)) => s.set(ARM_L, 2.7, 0.0, -0.4).set(ARM_R, 2.7, 0.0, 0.4).set(FORE_L, 0.3, 0.0, 0.0).set(FORE_R, 0.3, 0.0, 0.0).set(HEAD, 0.35, 0.0, 0.0),
                Some(How::Blink(_)) => { let mut s = s.set(HIPS, 0.0, k * 9.0, 0.0).set(ARM_L, 1.3, -0.9, 0.0).set(ARM_R, 1.3, 0.9, 0.0); s.up.y -= 0.12; s }
                Some(How::Pull(_)) => s.set(ARM_R, 2.9, 0.0, 0.2).set(FORE_R, 0.7, 0.0, 0.0).set(CHEST, 0.3, -0.4, 0.0),
                Some(How::Shot(_) | How::Beam) => s.set(ARM_R, 1.55, 0.0, 0.0).set(FORE_R, 0.0, 0.0, 0.0).set(CHEST, 0.05, -0.2, 0.0),
                _ => s,
            };
            s = s.toward(&up, k);
        }
        Mood::Act | Mood::Rest => {
            let rest = a.map_or(0.6, |a| a.rest);
            let k = if f.mood == Mood::Act { 1.0 } else { 1.0 - smooth((t / rest).clamp(0.0, 1.0)) };
            let out = match a.map(|a| a.how) {
                Some(How::Slam(_)) => s,
                Some(How::Lunge(_)) => s.set(HIPS, -0.55, 0.0, 0.0).set(ARM_L, 2.0, 0.0, 0.1).set(ARM_R, 2.0, 0.0, -0.1).set(HEAD, 0.6, 0.0, 0.0).set(LEG_L, -0.4, 0.0, 0.0).set(LEG_R, 0.5, 0.0, 0.0),
                Some(How::Scream | How::Blast(_)) => s.set(ARM_L, 0.3, 0.0, -1.4).set(ARM_R, 0.3, 0.0, 1.4).set(HEAD, 0.6, 0.0, 0.15 * (now * 60.0).sin()),
                Some(How::Mend(_)) => s.set(ARM_L, 1.6, 0.0, -1.3).set(ARM_R, 1.6, 0.0, 1.3),
                Some(How::Lob(_)) => s.set(ARM_L, 1.0, 0.0, 0.0).set(CHEST, -0.4, -0.2, 0.0),
                Some(How::Flash(_)) => s.set(ARM_L, 1.7, 0.5, 0.0).set(FORE_L, 1.3, 0.0, 0.0).set(ARM_R, 1.7, -0.5, 0.0).set(FORE_R, 1.3, 0.0, 0.0),
                Some(How::Shot(_) | How::Pull(_)) => s.set(ARM_R, 1.8, 0.0, 0.0),
                Some(How::Volley(..) | How::Rally(_)) => s.set(ARM_L, 1.4, 0.0, -0.7).set(ARM_R, 1.4, 0.0, 0.7).set(CHEST, -0.2, 0.0, 0.0),
                Some(How::Blink(_)) => s,
                Some(How::Beam) => s.set(ARM_R, 1.55, 0.0, 0.0).set(HEAD, 0.0, 0.0, 0.05 * (now * 40.0).sin()),
                _ => s,
            };
            s = s.toward(&out, k);
        }
        Mood::Stagger => {
            let k = (1.0 - t * 0.8).clamp(0.3, 1.0);
            let back = s.set(CHEST, 0.45, 0.25, 0.1).set(HEAD, 0.4, 0.0, 0.3).set(ARM_L, -0.5, 0.0, -0.8).set(ARM_R, -0.4, 0.0, 0.8).set(LEG_L, 0.4, 0.0, 0.0).set(SHIN_L, -0.5, 0.0, 0.0).set(HIPS, 0.12, 0.0, 0.0);
            s = s.toward(&back, k);
        }
        Mood::Look => s.turns[HEAD] *= bend(0.0, (now * 1.7 + id).sin() * 0.8, 0.0),
        Mood::Dead => {
            // How it falls is seen to by whoever knows how it stood.
        }
        _ => {}
    }
    s
}

/// A machine that waits for somebody to be thirsty: everything tucked in.
fn folded(s: Stance) -> Stance {
    let mut s = s.set(ARM_L, 0.0, 0.0, 0.0).set(ARM_R, 0.0, 0.0, 0.0).set(FORE_L, 0.0, 0.0, 0.0).set(FORE_R, 0.0, 0.0, 0.0).set(LEG_L, 1.5, 0.0, 0.0).set(LEG_R, 1.5, 0.0, 0.0).set(SHIN_L, -3.0, 0.0, 0.0).set(SHIN_R, -3.0, 0.0, 0.0);
    s.up.y -= 0.52;
    s
}

/// The same for what is not built like a man.
fn odd_stance(f: &Foe, g: &Gait, now: f32, n: usize) -> Stance {
    let mut s = Stance::default();
    let (p, a) = (g.phase, (g.steps() / 4.0).min(1.0));
    let wind = if f.mood == Mood::Wind { smooth((f.t / f.attack().map_or(0.6, |a| a.wind)).clamp(0.0, 1.0)) } else { 0.0 };
    let act = if f.mood == Mood::Act { 1.0 } else { 0.0 };
    match f.kind.facts().build {
        Build::Beast => {
            for i in 0..4 {
                // A trot; a bound when it runs.
                let q = p + if g.pace > 4.0 { (if i < 2 { 0.0 } else { 2.4 }) + (i % 2) as f32 * 0.3 } else if i == 0 || i == 3 { 0.0 } else { PI };
                s = s.set(4 + i * 2, q.sin() * 0.8 * a - 0.3 * wind + if i < 2 { 0.9 * act } else { -0.8 * act }, 0.0, 0.0).set(5 + i * 2, -q.cos().max(0.0) * a - 0.1, 0.0, 0.0);
            }
            s = s.set(0, 0.05 * (p * 1.0).sin() * a - 0.18 * wind, 0.0, 0.0).set(1, 0.1 * (now * 1.1 + f.id as f32).sin() + if f.awake() { -0.1 } else { 0.0 }, if f.awake() { 0.0 } else { 0.5 * (now * 0.7 + f.id as f32).sin() }, 0.0).set(2, -0.1 - 0.5 * (wind + act) - if f.awake() { 0.12 * (now * 13.0).sin().abs() } else { 0.0 }, 0.0, 0.0).set(3, 0.3, (now * if f.side == Side::Friend { 11.0 } else { 2.0 }).sin() * 0.6, 0.0);
            s.up = Vec3::Y * ((p * 1.0).sin().abs() * 0.05 * a - 0.12 * wind);
        }
        Build::Mite => { for i in 1..n { let q = p * 2.4 + (i % 2) as f32 * PI + i as f32 * 0.4; s = s.set(i, q.cos() * 0.5 * a, q.sin() * 0.5 * a, 0.2 * act) } s.up = Vec3::Y * (0.02 * (p * 3.0).sin() + 0.25 * act - 0.05 * wind) }
        Build::Tripod => {
            for i in 0..3 {
                let q = p * 0.55 + i as f32 * TAU / 3.0;
                let out = i as f32 * TAU / 3.0 + 0.5;
                let axis = Quat::from_rotation_y(out) * Vec3::X;
                let lift = q.sin().max(0.0) * a * 0.32;
                s.turns[2 + i * 2] = Quat::from_axis_angle(axis, -lift) * Quat::from_rotation_y(q.cos() * 0.14 * a);
                s.turns[3 + i * 2] = Quat::from_axis_angle(axis, lift * 1.2);
            }
            let look = f.aim - (f.at + Vec3::Y * 6.4);
            let up = if f.awake() { look.y.atan2(Vec2::new(look.x, look.z).length()).clamp(-1.2, 0.3) } else { -0.5 };
            s = s.set(0, 0.02 * (now * 0.9).sin(), 0.0, 0.02 * (now * 0.7).cos()).set(1, up, if f.awake() { 0.0 } else { 0.9 * (now * 0.5 + f.id as f32).sin() }, 0.0);
            s.up = Vec3::Y * (0.08 * (now * 1.1).sin());
        }
        Build::Flyer => {
            let aloft = Vec3::Y * 0.12 * (now * 2.3 + f.id as f32).sin();
            s.up = aloft;
            if matches!(f.kind, Kind::Choir | Kind::Chandelier) {
                for i in 1..n { let a = now * (0.5 + 0.9 * (wind + act)) + i as f32 * TAU / (n - 1) as f32; s = s.set(i, 0.0, a, 0.0) }
                s = s.set(0, 0.08 * (now * 0.8).sin(), now * 0.2, 0.0);
            } else if n == 3 {
                // Two wings: it beats them harder the faster it wants to be gone.
                let beat = if f.mood == Mood::Act { 0.9 } else { (now * (if f.kind == Kind::Wasp { 60.0 } else if f.kind == Kind::Angel { 3.5 } else { 9.0 } + g.pace * 1.6) + f.id as f32).sin() };
                s = s.set(1, 0.0, 0.25 * act, -0.15 - 0.85 * beat).set(2, 0.0, -0.25 * act, 0.15 + 0.85 * beat);
                s.up -= Vec3::Y * (0.07 * beat + 1.0 * act);
                s = s.set(0, 0.25 * wind - 0.5 * act - 0.03 * g.pace, 0.0, 0.12 * (now * 1.7).sin());
            } else {
                for i in 1..n { s = s.set(i, 0.0, now * 42.0 * if i % 2 == 0 { 1.0 } else { -1.0 }, 0.0) }
                s = s.set(0, -0.10 * g.pace.min(5.0) - 0.3 * wind, 0.0, 0.1 * (now * 1.9).sin());
            }
        }
        _ => {}
    }
    if f.mood == Mood::Dead {
        let k = smooth((f.t * 1.6).clamp(0.0, 1.0)).powi(2);
        match f.kind.facts().build {
            Build::Tripod => { s.up.y -= 5.0 * k; s.turns[0] = bend(0.5 * k, 0.0, 0.35 * k); for i in 0..3 { let out = i as f32 * TAU / 3.0 + 0.5; let axis = Quat::from_rotation_y(out) * Vec3::X; s.turns[2 + i * 2] = Quat::from_axis_angle(axis, -0.4 * k); s.turns[3 + i * 2] = Quat::from_axis_angle(axis, -0.9 * k) } }
            Build::Flyer => s.turns[0] = bend(2.2 * k, 0.6 * k, 1.1 * k),
            _ => { s.turns[0] = bend(0.0, 0.0, 1.5 * k); s.up.y -= 0.42 * k * f.kind.facts().tall }
        }
    }
    s
}

/// Where a lamp hangs on a chest: on the left, under the shoulder.
const LAMP: Vec3 = Vec3::new(-0.145, 0.405, -0.172);

/// The gun such a one carries: always the same for the same one.
fn carried_gun(f: &Foe) -> GunSeed {
    let kinds = [GunKind::Lever, GunKind::Rifle, GunKind::Shotgun, GunKind::Double];
    GunSeed { seed: f.id.wrapping_mul(0x9e37_79b9), maker: Maker::ALL[f.id as usize % Maker::ALL.len()], kind: kinds[f.id as usize / 3 % kinds.len()], rare: Rare::Plain, level: 1, worked: Worked::NOT }
}

/// One of those on two legs, alive: what it does with its trunk and arms on top of how it goes, and its feet where they stand.
#[allow(clippy::too_many_arguments)]
fn foe_goes(w: &mut Walker, b: &Body, game: &Game, f: &Foe, g: &Gait, grips: Option<&Grips>, size: f32, near: bool, dt: f32, now: f32) -> Held {
    let kind = f.kind;
    let whole = b.size * size;
    let legs = rig::long(b, rig::Limb::FootL) * size / LEG;
    let base = foe_stance(f, now);
    let fast = if f.mood == Mood::Act { SNAPS } else { EASES };
    let base = if w.seen == 0.0 { base } else { w.last.toward(&base, 1.0 - (-fast * dt).exp()) };
    w.last = base;
    let only = |stance: Stance| Held { stance, thing: None, palms: [None; 2], mag: poses::Mag::In };
    if kind.facts().build == Build::Crawl {
        let m = w.goes(game, g, whole, 0.8 * size, poses::PALMS, false, 0.4, near, dt, now);
        let mut s = poses::crawls(b, &m.soles, m.tread.phase, now + f.id as f32);
        if matches!(f.mood, Mood::Wind | Mood::Act) { for l in [CHEST, HEAD, ARM_R, FORE_R, ARM_L, FORE_L] { s.turns[l] = s.turns[l].slerp(base.turns[l], 0.8) } }
        return only(s);
    }
    // Some hang, fold up, stand on a pole or whirl round: they are as they are.
    let whirls = matches!(f.attack().map(|a| a.how), Some(How::Blink(_))) && f.mood == Mood::Wind;
    let own = f.climbs() || whirls || !f.awake() && matches!(kind, Kind::Vendor | Kind::Ballerina);
    let leaps = f.mood == Mood::Act && matches!(f.attack().map(|a| a.how), Some(How::Lunge(_)));
    let shambles = if matches!(kind, Kind::Husk | Kind::Screamer) { 0.75 } else { 0.0 };
    let m = w.goes(game, g, whole, legs, *home_of(kind, grips.is_some()), leaps, shambles, near, dt, now);
    if own { return only(base) }
    if let Some(gun) = grips {
        let to = f.aim - g.at;
        let up = if f.awake() { (to.y - 1.4 * whole).atan2(to.xz().length().max(0.5)).clamp(-0.9, 0.9) } else { 0.0 };
        ease(&mut w.pitch, up, AIMS, dt);
        ease(&mut w.aim, f32::from(u8::from(f.awake() && (w.runs < 0.6 || matches!(f.mood, Mood::Wind | Mood::Act)))), AIMS, dt);
        if f.mood == Mood::Act && f.t < dt * 1.5 { w.kick = 1.0 }
        w.kick *= (-KICKS * dt).exp();
        let mut h = poses::upright(b, &Moves { pitch: w.pitch, ..m }, &Hands::Gun { gun, aim: w.aim, reload: None, kick: w.kick, to: None, drawn: 1.0 });
        if f.mood == Mood::Stagger { h.stance.turns[HEAD] *= bend(0.3, 0.0, 0.3) }
        w.last = h.stance;
        return h;
    }
    let mut s = foe_stands(b, f, base, &m);
    if near { this_side(b, &mut s, game, g, size) }
    only(s)
}

/// Metres a hand or a head keeps from a wall.
const FROM_WALL: f32 = 0.07;

/// Nothing of it reaches through a wall, however it leans and strikes: hands stop at it, and it stands up straighter before it.
fn this_side(b: &Body, s: &mut Stance, game: &Game, g: &Gait, size: f32) {
    let turn = Quat::from_rotation_y(g.yaw);
    let world = |p: Vec3| g.at + turn * (p * size);
    // From over its feet, where it is known to stand free.
    let wall = |to: Vec3| {
        let from = Vec3::new(g.at.x, to.y, g.at.z);
        let d = to - from;
        let far = d.length();
        if far < 0.05 { return None }
        game.places.ray(from, d / far, far + FROM_WALL).map(|h| from + d / far * (h.far - FROM_WALL).max(0.0))
    };
    if wall(world(b.at(s, HEAD).0)).is_some() || wall(world(b.at(s, HEAD).0 + Vec3::NEG_Z * 0.14 * b.size)).is_some() {
        for l in [HIPS, CHEST] { s.turns[l] = s.turns[l].slerp(Quat::IDENTITY, 0.85) }
    }
    for limb in [rig::Limb::HandL, rig::Limb::HandR] {
        let end = rig::end(b, s, limb).0;
        if let Some(at) = wall(world(end)) {
            let to = turn.inverse() * (at - g.at) / size;
            // It gives at the elbow, down and out.
            let out = if limb == rig::Limb::HandL { -0.8 } else { 0.8 };
            rig::reach(b, s, limb, to, Vec3::new(out, -0.6, 0.5));
        }
    }
}

/// The same with nothing in its hands: its trunk and arms on top of how it goes, and its feet where they are.
fn foe_stands(b: &Body, f: &Foe, base: Stance, m: &Moves) -> Stance {
    let c = poses::carries(m);
    let mut s = base;
    s.up += c.up;
    s.turns[HIPS] = c.turns[HIPS] * s.turns[HIPS];
    s.turns[CHEST] *= c.turns[CHEST];
    let arms = if matches!(f.mood, Mood::Wind | Mood::Act | Mood::Rest) { 0.0 } else if f.awake() && m.runs < 0.5 { 0.3 } else { 0.8 };
    for l in [ARM_L, ARM_R, FORE_L, FORE_R] { s.turns[l] *= Quat::IDENTITY.slerp(c.turns[l], arms) }
    if f.mood == Mood::Wind && matches!(f.attack().map(|a| a.how), Some(How::Lunge(_))) { s.up.y -= 0.10 * smooth((f.t * 3.0).min(1.0)) }
    // It is thrown back and catches itself: the knees give.
    if f.mood == Mood::Stagger { s.up.y -= 0.10 * (-f.t * 3.0).exp() }
    let blow = blow(f);
    if let Some((w, of)) = &blow { poses::bare_trunk(&mut s, w, if shielded(f.kind) { *of * 0.35 } else { *of }) }
    poses::stands_on(b, &mut s, &m.soles);
    if let Some((w, of)) = &blow { poses::bare_hands(b, &mut s, w, *of, shielded(f.kind).then_some(BESIDE_SHIELD)) } else { poses::frees(b, &mut s) }
    if shielded(f.kind) { poses::shields(b, &mut s) }
    s
}

/// What was hit gives way first: the head snaps back, the chest turns with the shoulder, a leg folds.
fn flinches_there(s: &mut Stance, felt: &crate::sim::foe::Felt, k: f32) {
    let aside = felt.aside.clamp(-0.3, 0.3) / 0.3;
    if felt.head { s.turns[HEAD] *= bend(0.75 * k, 0.35 * aside * k, -0.2 * aside * k); s.turns[CHEST] *= bend(0.18 * k, 0.0, 0.0) }
    else if felt.high > 0.45 { s.turns[CHEST] *= bend(0.22 * k, -0.55 * aside * k, 0.0); s.turns[HEAD] *= bend(-0.25 * k, 0.0, 0.0) }
    else {
        let (leg, shin) = if aside >= 0.0 { (LEG_R, SHIN_R) } else { (LEG_L, SHIN_L) };
        s.turns[leg] *= bend(0.55 * k, 0.0, 0.0);
        s.turns[shin] *= bend(-0.95 * k, 0.0, 0.0);
        s.turns[CHEST] *= bend(-0.35 * k, 0.0, 0.12 * aside * k);
    }
}

/// Puts down one that fell: its lights go out, and what came off lies beside it.
#[allow(clippy::too_many_arguments)]
fn fallen(easel: &mut Easel, meshes: &mut Assets<Mesh>, b: &Body, who: u64, looks: u64, root: Transform, stance: &Stance, f: &Foe) -> Vec<(Vec3, Quat)> {
    let placed = b.place(stance);
    let (lit, off) = (wrecks::lit(f), wrecks::off(f));
    let stood = b.place(&bodies::stands());
    for (i, (l, (at, q))) in b.limbs.iter().zip(&placed).enumerate() {
        if l.model.parts.is_empty() { continue }
        let mut t = Transform { translation: root.transform_point(*at), rotation: root.rotation * *q, scale: root.scale * b.size };
        if off.contains(&i) {
            // From where it was while it stood, away from what hit it.
            let from = Vec3::new(0.0, stood[i].0.y * root.scale.y, 0.0) + Quat::from_rotation_y(f.yaw) * Vec3::new(stood[i].0.x, 0.0, stood[i].0.z);
            let (by, turn) = wrecks::flown(f, from.y);
            (t.translation, t.rotation) = (Vec3::new(root.translation.x, f.at.y, root.translation.z) + from + by, turn * Quat::from_rotation_y(f.yaw) * stood[i].1);
        }
        easel.put(meshes, key((who, i)), if lit { key(("limb", looks, i)) } else { key(("dark limb", looks, i)) }, t, || if lit { l.model.clone() } else { wrecks::dark(l.model.clone()) });
    }
    placed
}

/// How far apart its feet stand.
fn home_of(kind: Kind, armed: bool) -> &'static [Vec2; 2] { if armed || shielded(kind) || kind == Kind::Champion { &poses::BRACED } else { &poses::EASY } }

/// Metres from the middle to where a hand is beside a shield, of one of 1.8 metres.
const BESIDE_SHIELD: f32 = 0.46;
/// Those with a shield, or a door, on the left arm.
fn shielded(kind: Kind) -> bool { matches!(kind, Kind::Warden | Kind::Doorman) }

/// The blow it is in the middle of, by the clock it strikes by, and with which hand: every other one with the left, a heavy one with both.
fn blow(f: &Foe) -> Option<(Swing, f32)> {
    let a = f.attack()?;
    let (path, of) = match a.how {
        How::Swipe if shielded(f.kind) => (Path::Over, 1.0),
        How::Slam(_) if shielded(f.kind) => (Path::Slam, 1.0),
        How::Swipe if f.attack.is_multiple_of(2) => (Path::Right, 1.0),
        How::Swipe => (Path::Right, -1.0),
        How::Slam(_) => (Path::Slam, 0.0),
        _ => return None,
    };
    let t = match f.mood { Mood::Wind => f.t.min(a.wind), Mood::Act => a.wind + f.t, Mood::Rest => a.wind + f.t, _ => return None };
    Some((Swing { path, t, wind: a.wind, rest: a.rest, heavy: false }, of))
}

/// One of its blows from the wind-up until it has caught itself again, or how it is thrown back when there is no such blow:
/// how it stands after so long.
pub fn strikes(b: &Body, kind: Kind, attack: u8, t: f32) -> Stance {
    let mut f = Foe::new(1, kind, 3, Vec3::ZERO);
    f.attack = attack;
    let m = Moves::stands(home_of(kind, false), 0.0);
    let m = Moves { soles: m.soles.map(|o| poses::Sole { at: o.at * b.size, ..o }), ..m };
    f.mood = Mood::Hunt;
    let mut base = foe_stance(&f, 0.0);
    let dt = 1.0 / 60.0;
    for n in 0..=(t / dt).round() as usize {
        let t = n as f32 * dt;
        (f.mood, f.t) = match f.attack() {
            None => (Mood::Stagger, t),
            Some(a) if t < a.wind => (Mood::Wind, t),
            Some(a) => { let lands = if blow(&f).is_some() { dt } else { LANDS }; if t < a.wind + lands { (Mood::Act, t - a.wind) } else { (Mood::Rest, t - a.wind - lands) } }
        };
        base = base.toward(&foe_stance(&f, t), 1.0 - (-(if f.mood == Mood::Act { SNAPS } else { EASES }) * dt).exp());
    }
    foe_stands(b, &f, base, &m)
}
/// Seconds it is out, of whatever is not a blow of the hand: those are over as soon as they have hit.
const LANDS: f32 = 0.18;

/// How long the legs of somebody of 1.8 metres are, from the hip to the ankle.
const LEG: f32 = 0.84;

/// The same of one that is dead: it falls the way it was hit, and lies on the ground there.
fn foe_falls(w: &mut Walker, b: &Body, f: &Foe, now: f32) -> Stance {
    w.seen = now;
    if f.kind.facts().build == Build::Crawl {
        // It is down there already: only what held it up gives.
        let k = smooth((f.t * 2.4).min(1.0));
        let mut s = w.fell.get_or_insert((w.last, Falls::Front)).0;
        s = s.toward(&poses::crawls(b, &Moves::stands(&poses::PALMS, 0.0).soles, 0.25, 0.0), k);
        s.turns[HEAD] *= bend(-0.55 * k, 0.0, 0.5 * k);
        poses::above_ground(b, &mut s);
        return s;
    }
    let (from, falls) = *w.fell.get_or_insert_with(|| {
        // From before it goes on its back, from behind or with a leg gone on its face; and if nobody knows, one or the other.
        (w.last, if f.felt.count > 0 { if wrecks::on_its_face(f) { Falls::Front } else { Falls::Back } } else if f.id.is_multiple_of(3) { Falls::Front } else { Falls::Back })
    });
    if f.side == Side::Friend { return poses::slumped(b, &from, f.t) }
    poses::falls(b, &from, falls, if f.id.is_multiple_of(2) { 1.0 } else { -1.0 }, f.t, b.deep())
}

/// Somebody who plays, on their own feet or down. `help` is who gets them up or whom they get up, seen from them:
/// where that one is and which way they look, whether they are the one who helps, and how far that is.
#[allow(clippy::too_many_arguments)]
fn mate_goes(w: &mut Walker, b: &Body, game: &Game, p: &Pose, g: &Gait, grips: Option<&Grips>, help: Option<(bool, f32)>, dt: f32, now: f32) -> Held {
    let only = |stance: Stance| Held { stance, thing: None, palms: [None; 2], mag: poses::Mag::In };
    let near = true;
    if p.resting {
        let s = poses::sleeps(b, now);
        w.seen = now;
        return only(w.fades(RESTS, s, dt));
    }
    let raising = match help { Some((false, k)) => Some(k), _ => None };
    if p.down.is_some() || w.raised > 0.0 {
        let clasps = poses::clasp(w.raised);
        if p.down.is_some() {
            if g.pace > 0.25 {
                let m = w.goes(game, g, 1.0, 0.8, poses::PALMS, false, 0.4, near, dt, now);
                let s = poses::crawls(b, &m.soles, m.tread.phase, now);
                return only(w.fades(CRAWLS, s, dt));
            }
            ease(&mut w.helps, f32::from(u8::from(raising.is_some())), 8.0, dt);
            // Under way they come up a little with every bit of it, and all the way at the end.
            ease(&mut w.raised, raising.map_or(0.0, |k| k * 0.55), 9.0, dt);
            w.seen = now;
            let s = if w.raised > 0.01 { poses::raised(b, now, Some(clasps), w.raised) } else { poses::down(b, now, Some((clasps, w.helps))) };
            return only(w.fades(LIES_DOWN, s, dt));
        }
        w.raised += dt / GETS_UP;
        w.seen = now;
        let s = poses::raised(b, now, None, w.raised.min(1.0));
        if w.raised < 1.0 && g.pace < 1.5 { return only(w.fades(LIES_DOWN, s, dt)) }
        (w.raised, w.helps) = (0.0, 0.0);
    }
    if let Some((true, k)) = help {
        ease(&mut w.helps, 1.0, 8.0, dt);
        ease(&mut w.raised, 0.0, 9.0, dt);
        let k = k * 0.55;
        let (hand, shoulder) = poses::from_beside(k);
        w.seen = now;
        let s = poses::helps(b, now, hand, shoulder, w.helps, k);
        return only(w.fades(HELPS, s, dt));
    }
    if p.doing < EMOTES_FROM { w.helps = 0.0 }
    let aloft = p.vel.y.abs() > 0.6 && g.at.y - game.places.support(g.at, 0.25, 0.3) > 0.22;
    ease(&mut w.low, f32::from(u8::from(p.crouch && !aloft)), CROUCHES, dt);
    // Where one looks is never late: the muzzle goes with it.
    w.pitch = p.pitch;
    if p.doing >= EMOTES_FROM {
        let home = poses::EASY;
        let m = w.goes(game, g, 1.0, 1.0, home, false, 0.0, near, dt, now);
        let _ = m;
        return only(w.fades(EMOTES_ON, pastimes::emote_stance(p.doing, p.t), dt));
    }
    let striking = matches!(p.doing, 1 | 3);
    let blade = p.blade.filter(|_| striking || p.gun.is_none());
    let gun = grips.filter(|_| blade.is_none() && p.gun.is_some());
    let holds = key((p.gun.filter(|_| gun.is_some()), blade));
    if w.holds != holds { w.holds = holds; w.drawn = if striking { 1.0 } else { 0.0 } }
    w.drawn = (w.drawn + dt / DRAWS_IN).min(1.0);
    if let Some(t) = &mut w.fired { t.0 += dt; if t.0 > STAYS_UP { w.fired = None } }
    if let Some(t) = &mut w.threw { *t += dt; if *t > THROWS_IN { w.threw = None } }
    w.kick *= (-KICKS * dt).exp();
    ease(&mut w.aim, if w.fired.is_some() { 1.0 } else if p.doing == 2 { 0.0 } else { p.aim }, if w.fired.is_some() { 60.0 } else { AIMS }, dt);
    ease(&mut w.guard, f32::from(u8::from(p.doing == 3)), GUARDS, dt);
    let home = if gun.is_some() || striking { poses::BRACED } else { poses::EASY };
    let m = w.goes(game, g, 1.0, 1.0, home, aloft, 0.0, near, dt, now);
    // The thing itself says when it leaves the hand; whoever does not see it yet goes by what they are told.
    let throws = w.threw.map(|t| t / THROWS_IN).or((p.doing == THROWS).then_some(LEAVES_HAND + p.t / THROWS_IN)).filter(|k| *k < 1.0);
    let hands = if let Some(k) = throws { Hands::Throws(k.min(1.0)) }
        else if p.doing == EATS { Hands::Eats((p.t / EATS_IN).min(1.0)) }
        else if p.doing == MENDS { Hands::Mends((p.t / EATS_IN).min(1.0)) }
        else if let Some(gun) = gun {
            let to = w.fired.map(|(_, to)| Quat::from_rotation_y(-g.yaw) * (to - g.at)).filter(|to| to.length() > 2.5);
            // After a shot it stays on what was hit, unless one looks elsewhere by now.
            let to = to.filter(|to| (to.normalize() - Quat::from_rotation_x(p.pitch) * Vec3::NEG_Z).length() < 0.25);
            Hands::Gun { gun, aim: w.aim, reload: (p.doing == 4).then_some(p.t / gun.reload), kick: w.kick, to, drawn: w.drawn }
        }
        else if let Some(seed) = blade {
            let blow = (p.doing == 1).then(|| {
                let heavy = p.blow >= HEAVY;
                let made = seed.build();
                let (blow, wind, rest) = made.blow(usize::from(p.blow % HEAVY), heavy, 1.0);
                Swing { path: blow.path, t: p.t, wind, rest, heavy }
            });
            Hands::Blade { kind: seed.kind, blow, guard: w.guard, drawn: w.drawn }
        }
        else { Hands::Free };
    let mut h = poses::upright(b, &Moves { dodges: (p.doing == 2).then_some(p.t / crate::sim::body::DODGE), ..m }, &hands);
    h.stance = w.fades(UPRIGHT, h.stance, dt);
    h
}
/// From here on the number of a blow in a [`Pose`] is that of a heavy one.
const HEAVY: u8 = 100;

/// Puts a body down, limb by limb.
#[allow(clippy::too_many_arguments)]
pub(super) fn body(easel: &mut Easel, meshes: &mut Assets<Mesh>, b: &Body, who: u64, looks: u64, root: Transform, stance: &Stance) -> Vec<(Vec3, Quat)> {
    let placed = b.place(stance);
    for (i, (l, (at, q))) in b.limbs.iter().zip(&placed).enumerate() {
        if l.model.parts.is_empty() { continue }
        let t = Transform { translation: root.transform_point(*at), rotation: root.rotation * *q, scale: root.scale * b.size };
        easel.put(meshes, key((who, i)), key(("limb", looks, i)), t, || l.model.clone());
    }
    placed
}

fn cube(p: Paint) -> impl FnOnce() -> BlockModel {
    move || BlockModel::new().cube(p, [0.0; 3], [1.0; 3])
}
fn shard(p: Paint) -> impl FnOnce() -> BlockModel {
    move || BlockModel::new().shard(p, [0.0; 3], [1.0; 3])
}

impl Cast {
    /// What somebody feels of what hit them: they are thrown back, and right themselves. It goes by what
    /// everybody was told of them, so everybody sees it.
    fn flinches(&mut self, f: &Foe) -> (crate::sim::foe::Felt, f32) {
        let had = self.flinch.entry(f.id).or_insert((f.felt, 0.0));
        if had.0.count != f.felt.count { *had = (f.felt, (had.1 + f.felt.hard.max(0.25)).min(1.3)) }
        *had
    }
}

/// The number nobody who plays has: for whoever goes along of their own.
const NO_ONES: u8 = u8::MAX;

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn act(time: Res<Time>, mut play: ResMut<Play>, eye: Res<Eye>, mut cast: ResMut<Cast>, mut easel: ResMut<Easel>, mut fx: ResMut<Fx>, mut meshes: ResMut<Assets<Mesh>>) {
    let Play { game: Some(game), shines, film, rolling, limbs: drawn, between, beams, outside, news: play_news, .. } = &mut *play else { cast.gaits.clear(); return };
    let game: &Game = game;
    let (dt, now) = (time.delta_secs().min(0.05), time.elapsed_secs());
    let seed = Some(game.places.world.seed);
    if cast.seed != seed { *cast = Cast { seed, bodies: std::mem::take(&mut cast.bodies), ahead: std::mem::take(&mut cast.ahead), ..Cast::default() } }
    let (cast, easel, meshes) = (&mut *cast, &mut *easel, &mut *meshes);
    shines.clear();
    beams.clear();
    drawn.clear();
    cast.flinch.retain(|id, f| { f.1 *= (-11.0 * dt).exp(); game.foes.iter().any(|o| o.id == *id) });
    let near = |p: Vec3, m: f32| p.distance(eye.at) < m;
    let ahead = |p: Vec3, wide: f32| (p - eye.at).dot(eye.dir()) > -wide;

    let part = oz_core::cost::part("  a:foes");
    // ---- Whoever is out there ----
    cast.ahead.go_on(&game.foes, &mut cast.bodies, easel, meshes);
    for f in &game.foes {
        if !near(f.at, eye.far + 12.0) || !ahead(f.at, LIT_BEHIND) { continue }
        let facts = f.kind.facts();
        let person = f.side == Side::Friend && matches!(f.kind, Kind::Usher | Kind::Rustler);
        let look = f.id % bodies::LOOKS;
        let looks = super::ahead::looks_of(f);
        if cast.ahead.waits(looks) { continue }
        let who = key(("foe", f.id));
        // Somebody who goes along and sits in a car sits in it as anybody else does.
        let seat = f.rides.and_then(|(id, seat)| game.cars.iter().find(|c| c.id == id).map(|c| riders::shown(rolling, c, NO_ONES, seat, Vec2::new(c.yaw, 0.0), None)));
        let g = cast.goes(who, rolling.foe(f), f.yaw, if facts.build == Build::Tripod { 0.9 } else { 2.9 / (facts.tall / 1.8).max(0.5) }, dt, now);
        let (felt, hit) = cast.flinches(f);
        let b = cast.bodies.entry(looks).or_insert_with(|| if person { bodies::person((look + 3) as u8, look + 2) } else { bodies::of(f.kind, look) });
        let mut size = if f.twist == Some(Twist::Swollen) { 1.28 } else { 1.0 } * f.grown();
        let mut at = g.at + Vec3::Y * f.lift();
        if f.mood == Mood::Dead && f.side != Side::Friend { let k = ((f.t - (9.0 - SINKS)) / SINKS).clamp(0.0, 1.0); at.y -= 0.6 * k; size *= 1.0 - 0.3 * k }
        if f.kind.aloft() > 0.0 && f.mood == Mood::Dead { at.y = at.y.min(f.at.y) }
        let shakes = if f.mood == Mood::Stagger { Vec3::new((now * 60.0).sin(), 0.0, (now * 71.0).cos()) * 0.015 } else { Vec3::ZERO };
        // A hit leans it back, and makes it wider for as long as it is felt.
        let way = Vec3::new(felt.way.x, 0.0, felt.way.y);
        let lean = if facts.great { 0.06 } else { 0.24 };
        let thrown = Quat::from_axis_angle(Vec3::Y.cross(way).normalize_or(Vec3::X), hit * lean);
        let dead = f.mood == Mood::Dead;
        let mut lies = Quat::IDENTITY;
        if dead && facts.build != Build::Flyer {
            // What lies on a slope lies along it. That it comes down to it is up to the rules.
            let floor = game.places.support(f.at, 0.15, 0.3);
            if facts.build != Build::Tripod {
                let along = Quat::from_rotation_y(g.yaw) * Vec3::NEG_Z * (facts.tall * 0.4);
                let rise = game.places.ground(f.at.x + along.x, f.at.z + along.z) - game.places.ground(f.at.x - along.x, f.at.z - along.z);
                if floor - game.places.ground(f.at.x, f.at.z) < 0.05 { lies = Quat::from_rotation_x(rise.atan2(facts.tall * 0.8).clamp(-0.7, 0.7) * smooth((f.t * 1.4).min(1.0))) }
            }
        }
        let root = Transform { translation: at + shakes + Vec3::new(way.x, 0.0, way.z) * hit * 0.09, rotation: thrown * Quat::from_rotation_y(g.yaw) * lies * Quat::from_rotation_z(if dead { 0.0 } else { g.bank() }), scale: Vec3::new(1.0 + 0.10 * hit, 1.0 - 0.07 * hit, 1.0 + 0.10 * hit) * size };
        let root = seat.as_ref().map_or(root, |s| s.root);
        let two = bodies::walks_on_two(f.kind);
        let mut stance = if two { Stance::default() } else { odd_stance(f, &g, now, b.limbs.len()) };
        let mut held: Option<(GunSeed, Held)> = None;
        if two {
            let w = cast.people.entry(who).or_default();
            if let Some(s) = &seat {
                stance = s.rides.stance;
                *w = Walker { last: stance, seen: now, ..Walker::default() };
            } else if dead { stance = foe_falls(w, b, f, now) } else {
                let armed = person || f.kind == Kind::Rustler;
                let seed = armed.then(|| carried_gun(f));
                if let Some(s) = seed { cast.grips.entry(s).or_insert_with(|| { let g = s.build(); let at = Grips::of(&g); (g, at) }); }
                let grips = seed.and_then(|s| cast.grips.get(&s)).map(|g| &g.1);
                let h = foe_goes(w, b, game, f, &g, grips, size, near(f.at, FEET_SEEN), dt, now);
                stance = h.stance;
                held = seed.map(|s| (s, h));
            }
        }
        if f.comes == Comes::Ground && let Some(k) = f.coming() {
            if two { stance = climbing(stance, k, now + f.id as f32) }
            comes_up(&mut fx, f, k, dt);
        }
        // From one thing to the next by way of what lies between. What whirls is let be.
        if facts.build != Build::Flyer && !two {
            let fast = if f.mood == Mood::Act { SNAPS } else { EASES };
            stance = match cast.held.get(&who) { Some(s) => s.toward(&stance, 1.0 - (-fast * dt).exp()), None => stance };
            cast.held.insert(who, stance);
        }
        if two && hit > 0.01 { flinches_there(&mut stance, &felt, hit * if facts.great { 0.3 } else { 1.0 }) }
        let b = &cast.bodies[&looks];
        let placed = if f.alive() { body(easel, meshes, b, who, looks, root, &stance) } else { fallen(easel, meshes, b, who, looks, root, &stance, f) };
        if f.alive() {
            // What is seen is what can be hit.
            drawn.insert(f.id, shown::pieces(f.kind, b, &placed, (root.translation, root.rotation, root.scale)));
        }
        // What it carries.
        if let Some((seed, h)) = &held && let Some((gun, _)) = cast.grips.get(seed) { sheet::gun_drawn(easel, meshes, who, gun, h, root) }
        if !f.alive() && f.kind.has(Habit::GoesUp) && f.t < 1.3 { let k = f.t / 1.3; shines.push(Shine { at: f.at + Vec3::Y * 0.5, rgb: [0.55, 1.0, 0.2], power: 2.6 * k * (0.5 + 0.5 * (now * (14.0 + 40.0 * k)).sin()), reach: 10.0 }); fx.smoke(f.at + Vec3::Y * 0.3, 0.25, 1.0, dt * 22.0) }
        if !f.alive() { continue }
        let head = f.head().0 + (g.at - f.at);
        // What is different about it goes round it.
        if let Some(t) = f.twist {
            let p = match t.element() { Element::None => match t { Twist::Plated => Paint::Steel, Twist::Quiet => Paint::Dark, _ => Paint::Violet }, e => e.paint() };
            for i in 0..4 { let a = now * 1.6 + i as f32 * TAU / 4.0; easel.light(meshes, key((who, "twist", i)), key(("shard", p)), Transform { translation: f.middle() + (g.at - f.at) + Vec3::new(a.sin(), 0.25 * (now * 2.0 + i as f32).sin(), a.cos()) * (facts.wide + 0.32), rotation: Quat::from_rotation_y(a), scale: Vec3::new(0.09, 0.26, 0.09) }, shard(p)) }
        }
        // It is about to call the others, or to mend them: a spark that grows. A blow has a mark on the screen.
        if f.mood == Mood::Wind && f.wild() && let Some(a) = f.attack().filter(|a| a.how.omen().is_none()) {
            let k = (f.t / a.wind).clamp(0.0, 1.0);
            let p = Paint::Red;
            let grown = if k > 0.72 { 0.24 } else { 0.07 + 0.08 * k };
            easel.light(meshes, key((who, "omen")), key(("shard", p)), Transform { translation: head + Vec3::Y * (0.38 * (facts.tall / 1.8).min(2.0)), rotation: Quat::from_rotation_y(now * 9.0), scale: Vec3::new(grown * 0.5, grown * 1.7, grown * 0.5) }, shard(p));
        }
        match f.kind {
            Kind::Crier => {
                // The eyes: pale while it goes about, and red from the moment it has found somebody. They are what one sees of it first.
                let awake = f.awake();
                let ahead = Vec3::new(f.facing().x, -0.1, f.facing().y);
                let flickers = if awake { 0.8 + 0.2 * (now * 23.0).sin() } else { 0.75 + 0.25 * (now * 1.1 + f.id as f32).sin() };
                let rgb = if awake { [1.0, 0.10, 0.05] } else { [1.0, 0.86, 0.62] };
                // Far enough before the face that it falls on the ground and on you, and leaves the face itself black.
                shines.push(Shine { at: head + ahead * 5.0 - Vec3::Y * 1.5, rgb, power: if awake { 1.5 } else { 0.7 } * flickers, reach: 26.0 });
                let (at, q) = placed[HEAD];
                for x in [-1.0_f32, 1.0] {
                    let eye_at = root.transform_point(at + q * (Vec3::new(0.0195 * x, 0.147, -0.091) * b.size));
                    let paint = if awake { Paint::Red } else { Paint::White };
                    // From far off they are larger than they are, as any light is.
                    let wide = 0.16 * (1.0 + eye_at.distance(eye.at) * 0.012) * (0.85 + 0.15 * flickers);
                    easel.light(meshes, key((who, "eye", x as i32, awake)), key(("shard", paint)), Transform { translation: eye_at, rotation: Quat::IDENTITY, scale: Vec3::splat(wide) }, shard(paint));
                }
                if f.broken > 0 { let n = fx.due(dt * 9.0 * f32::from(f.broken)); fx.sparks(head, Vec3::NEG_Y, n, [1.0, 0.7, 0.3], 2.6); fx.smoke(head, 0.3, 0.9, dt * 2.0 * f32::from(f.broken)) }
                // Rings of air in front of the horns while they sound.
                if f.broken < f.kind.sirens() && matches!(f.mood, Mood::Wind | Mood::Act) && matches!(f.attack().map(|a| a.how), Some(How::Scream | How::Volley(..))) { fx.dust(head + ahead * 2.2, 0.22, dt * 9.0) }
            }
            Kind::Watchman => {
                // His light goes over the ground before him, and stays where it has found somebody.
                let awake = f.awake();
                let side = if awake { 0.0 } else { 0.55 * (now * 0.45 + f.id as f32).sin() };
                let way = Vec2::from_angle(-side).rotate(f.facing());
                if f.broken == 0 {
                    let rgb = if awake { [1.0, 0.30, 0.10] } else { [1.0, 0.80, 0.42] };
                    let to = f.at + Vec3::new(way.x, 0.0, way.y) * WATCHES_AT;
                    shines.push(Shine { at: to.with_y(game.places.ground(to.x, to.z) + 2.6), rgb, power: 1.7, reach: 15.0 });
                    shines.push(Shine { at: head + Vec3::new(way.x, -0.3, way.y) * 1.6, rgb, power: 1.2, reach: 20.0 });
                    let wide = 0.5 * (1.0 + head.distance(eye.at) * 0.012);
                    let paint = if awake { Paint::Spark } else { Paint::Glow };
                    easel.light(meshes, key((who, "lamp", awake)), key(("shard", paint)), Transform { translation: head, rotation: Quat::from_rotation_y(now * 0.6), scale: Vec3::splat(wide) }, shard(paint));
                } else { let n = fx.due(dt * 12.0); fx.sparks(head, Vec3::NEG_Y, n, [1.0, 0.7, 0.3], 2.6); fx.smoke(head, 0.4, 1.0, dt * 4.0) }
            }
            Kind::Outage => {
                // What runs through it jumps from wire to wire, and now and then to the ground.
                let left = f.kind.sirens().saturating_sub(f.broken);
                let jumps = ((now * 7.0 + f.id as f32).sin() * (now * 2.3).sin()).max(0.0);
                shines.push(Shine { at: f.middle() + Vec3::new(f.facing().x, 0.0, f.facing().y) * 3.0, rgb: [0.35, 0.75, 1.0], power: (0.5 + 1.3 * jumps) * (0.3 + 0.35 * f32::from(left)), reach: 24.0 });
                let n = fx.due(dt * (6.0 + 30.0 * jumps));
                let a = now * 3.1 + f.id as f32;
                fx.sparks(f.at + Vec3::new(a.sin() * facts.wide * 1.6, facts.tall * (0.35 + 0.35 * (a * 1.7).sin().abs()), a.cos() * facts.wide * 1.6), Vec3::NEG_Y, n, [0.5, 0.85, 1.0], 3.0);
                shines.push(Shine { at: head + Vec3::Y * 0.8, rgb: [1.0, 0.1, 0.05], power: if (now * 0.8).fract() < 0.5 { 0.9 } else { 0.0 }, reach: 12.0 });
            }
            // The lamps of the car lot, which he took with him.
            Kind::WavingMan => shines.push(Shine { at: f.at + Vec3::new(f.facing().x * 3.0, facts.tall * 0.3, f.facing().y * 3.0), rgb: if f.awake() { [1.0, 0.22, 0.12] } else { [1.0, 0.72, 0.40] }, power: 1.1, reach: 20.0 }),
            Kind::Lamphead => shines.push(Shine { at: head + Vec3::new(f.facing().x, -0.4, f.facing().y) * 1.5, rgb: if f.awake() { [1.0, 0.25, 0.12] } else { [1.0, 0.75, 0.42] }, power: 0.42, reach: 13.0 }),
            Kind::Strider | Kind::Collector | Kind::Choir => shines.push(Shine { at: head + Vec3::new(f.facing().x, -0.8, f.facing().y) * 1.3, rgb: if f.kind == Kind::Strider { [1.0, 0.18, 0.1] } else { [0.3, 0.9, 1.0] }, power: 0.8, reach: 17.0 }),
            Kind::Magpie if f.alive() => { if f.mind_holds() { let n = fx.due(dt * 18.0); fx.sparks(f.middle() - Vec3::Y * 0.2, Vec3::NEG_Y, n, [1.0, 0.8, 0.3], 1.4) } shines.push(Shine { at: f.middle(), rgb: [1.0, 0.75, 0.3], power: 0.22, reach: 5.0 }) }
            Kind::Nurse => { let k = if f.mood == Mood::Wind { 0.8 + 0.7 * f.t } else { 0.2 }; if f.mood == Mood::Wind { fx.mote(f.at + Vec3::Y * 0.2, [0.3, 1.0, 0.45], dt * 30.0) } shines.push(Shine { at: f.middle() - Vec3::new(f.facing().x, 0.0, f.facing().y) * 0.6, rgb: [0.3, 1.0, 0.45], power: k, reach: 7.0 + 4.0 * k }) }
            Kind::Vendor => shines.push(Shine { at: f.middle() + Vec3::new(f.facing().x, 0.1, f.facing().y) * 0.9, rgb: if f.awake() { [1.0, 0.3, 0.2] } else { [1.0, 0.8, 0.55] }, power: 0.6, reach: 8.0 }),
            Kind::Photographer if f.mood == Mood::Wind && matches!(f.attack().map(|a| a.how), Some(How::Flash(_))) => shines.push(Shine { at: head + Vec3::new(f.facing().x, 0.3, f.facing().y) * 0.4, rgb: [0.9, 0.95, 1.0], power: 0.4 + 2.2 * f.t * f.t, reach: 12.0 }),
            Kind::Plough => { fx.smoke(f.at + Vec3::new(0.0, 1.8, 0.0) - Vec3::new(f.facing().x, 0.0, f.facing().y) * 0.6, 0.12, 0.6, dt * 5.0); let on = (now * 5.0 + f.id as f32).sin().max(0.0); shines.push(Shine { at: f.at + Vec3::Y * 2.1, rgb: [1.0, 0.55, 0.12], power: 1.1 * on, reach: 14.0 }) }
            Kind::Matron => shines.push(Shine { at: f.middle() + Vec3::Y * 0.4, rgb: [1.0, 0.3, 0.55], power: 0.8 + 0.3 * (now * 2.2).sin() + if f.mood == Mood::Wind { f.t } else { 0.0 }, reach: 13.0 }),
            Kind::Champion => shines.push(Shine { at: f.middle() + Vec3::new(f.facing().x * 1.6, 0.6, f.facing().y * 1.6), rgb: [1.0, 0.72, 0.3], power: 0.6, reach: 9.0 }),
            Kind::Boiler => { fx.smoke(head + Vec3::Y * 0.2, 0.16, 0.5, dt * 6.0); shines.push(Shine { at: f.middle(), rgb: [1.0, 0.42, 0.12], power: 0.4 + if f.mood == Mood::Wind { f.t } else { 0.0 }, reach: 8.0 }) }
            Kind::Tuner => shines.push(Shine { at: head, rgb: [0.3, 0.9, 1.0], power: 0.3, reach: 5.0 }),
            Kind::Moth | Kind::Owl | Kind::Commuter => shines.push(Shine { at: head + Vec3::new(f.facing().x, 0.0, f.facing().y) * 0.7, rgb: [1.0, 0.86, 0.6], power: 0.35, reach: 7.0 }),
            Kind::Gasman => { fx.smoke(f.middle() + Vec3::Y * 0.3, 0.1, 0.4, dt * 3.0); shines.push(Shine { at: f.middle() - Vec3::new(f.facing().x, 0.0, f.facing().y) * 0.6, rgb: [0.5, 1.0, 0.25], power: 0.18, reach: 6.0 }) }
            Kind::Lamplighter => { fx.flame(head + Vec3::Y * 0.05, 0.12, dt * 0.6); shines.push(Shine { at: head + Vec3::Y * 0.2, rgb: [1.0, 0.55, 0.2], power: 0.9, reach: 11.0 }) }
            Kind::Angel | Kind::Chandelier => {
                // What it shelters hangs on it by a thread of light.
                let reach = f.kind.habit(|h| if let Habit::Shelters(r) = h { Some(*r) } else { None }).unwrap_or(0.0);
                for o in game.foes.iter().filter(|o| o.alive() && o.wild() && o.id != f.id && o.at.distance(f.at) < reach).take(8) {
                    let d = o.middle() - f.middle();
                    let w = 0.02 + 0.012 * (now * 9.0 + o.id as f32).sin();
                    easel.light(meshes, key((who, "thread", o.id)), key(("cube", Paint::Aether)), Transform { translation: f.middle() + d * 0.5, rotation: Quat::from_rotation_arc(Vec3::Z, d.normalize_or(Vec3::Z)), scale: Vec3::new(w, w, d.length()) }, cube(Paint::Aether));
                }
                if f.kind == Kind::Chandelier {
                    // The chain it once hung on goes with it, and still has a spark in the end.
                    let mut from = f.middle() + (g.at - f.at) + Vec3::Y * 0.75;
                    for i in 0..CHAIN {
                        let sway = (0.10 + 0.05 * i as f32) * Vec3::new((now * 1.7 - i as f32 * 0.5).sin(), 0.0, (now * 1.3 - i as f32 * 0.4).cos());
                        let to = from + (Vec3::Y * 0.26 + sway * 0.5);
                        easel.put(meshes, key((who, "chain", i)), key("chain link"), Transform { translation: (from + to) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)) * Quat::from_rotation_y(i as f32 * PI / 2.0), scale: Vec3::ONE }, || BlockModel::new().cube(Paint::Copper, [0.0; 3], [0.07, 0.25, 0.025]));
                        from = to;
                    }
                    let n = fx.due(dt * 2.0) * 6;
                    fx.sparks(from, Vec3::Y, n, [1.0, 0.8, 0.4], 2.6);
                }
                shines.push(if f.kind == Kind::Angel { Shine { at: f.middle() + Vec3::Y * 0.5, rgb: [0.6, 0.9, 1.0], power: 0.6, reach: 9.0 } } else { Shine { at: f.middle(), rgb: [1.0, 0.74, 0.36], power: 1.5 + 0.2 * (now * 6.0).sin(), reach: 18.0 } });
            }
            Kind::Magician | Kind::Undertaker => shines.push(Shine { at: head + Vec3::new(f.facing().x, -0.3, f.facing().y) * 0.8, rgb: [0.72, 0.42, 1.0], power: 0.16 + if f.mood == Mood::Wind { f.t } else { 0.0 }, reach: 7.0 }),
            Kind::Scarecrow if f.awake() => shines.push(Shine { at: head + Vec3::new(f.facing().x, 0.0, f.facing().y) * 0.5, rgb: [1.0, 0.45, 0.12], power: 0.6, reach: 7.0 }),
            Kind::Conductor => shines.push(Shine { at: f.middle() + Vec3::Y * 0.8, rgb: [0.45, 0.8, 1.0], power: 0.5, reach: 14.0 }),
            Kind::Locomotive => { fx.smoke(f.at + Vec3::Y * 3.2, 0.35, 1.0, dt * 9.0); let d = Vec3::new(f.facing().x, 0.0, f.facing().y); shines.push(Shine { at: f.at + Vec3::Y * 2.2 + d * 3.4, rgb: [1.0, 0.88, 0.62], power: 2.0, reach: 22.0 }) }
            _ => {}
        }
        // Gone up in a moment: it says so.
        if f.spurred > 0.0 && f.wild() { let n = fx.due(dt * 24.0); fx.sparks(f.at + Vec3::Y * 0.1, Vec3::Y, n, [1.0, 0.4, 0.2], 1.6) }
        if let Some(a) = f.attack() && (f.mood == Mood::Act || f.mood == Mood::Wind) && a.how == How::Beam {
            let hot = f.mood == Mood::Act;
            let d = f.aim - head;
            let far = d.length();
            let w = if hot { 0.13 + 0.03 * (now * 50.0).sin() } else { 0.018 };
            easel.light(meshes, key((who, "beam")), key(("cube", Paint::Red)), Transform { translation: head + d * 0.5, rotation: Quat::from_rotation_arc(Vec3::Z, d.normalize_or(Vec3::Z)), scale: Vec3::new(w, w, far) }, cube(Paint::Red));
            if hot { shines.push(Shine { at: f.aim + Vec3::Y * 0.3, rgb: [1.0, 0.25, 0.1], power: 1.0, reach: 9.0 }); fx.sparks(f.aim, Vec3::Y, 2, Element::Fire.rgb(), 4.0) }
        }
        for (i, e) in [(1, Element::Fire), (2, Element::Shock), (3, Element::Acid), (4, Element::Frost)] { if f.ills[i] > 0.0 { fx.ill(f.middle() + (g.at - f.at), facts.wide, facts.tall, e, dt) } }
    }

    drop(part);
    let part = oz_core::cost::part("  a:friends");
    // ---- What one carries ----
    if game.carries() > 0 && game.hero.down.is_none() { let d = crate::sim::body::look(game.hero.yaw, 0.0); shines.push(Shine { at: game.hero.at + Vec3::Y * 1.1 + d * 0.9, rgb: [1.0, 0.56, 0.2], power: 1.5 + 0.12 * (now * 7.0).sin(), reach: 17.0 }) }
    if let Some(b) = game.bout && b.wait == 0.0 { shines.push(Shine { at: crate::sim::pit::MIDDLE + Vec3::Y * 7.0, rgb: [1.0, 0.84, 0.62], power: 1.6, reach: 30.0 }) }

    // ---- Those who play ----
    // Whoever is played is there as well, when they are looked at from outside.
    let me = (film.shows_me || *outside).then(|| Mate { id: game.me, name: String::new(), paint: game.hero.life.paint, level: 0, pose: game.pose(), at: game.hero.at, down: false, stories: false, back_to_back: false, since: 0.0 });
    for n in play_news.iter() {
        // A shot is seen in the arms of whoever fired it.
        if let News::Fired { who, to, .. } = n && let Some(w) = cast.people.get_mut(&key(("mate", *who))) { w.fired = Some((0.0, *to)); w.kick = 1.0; w.aim = w.aim.max(0.8) }
    }
    for s in game.shots.iter().filter(|s| matches!(s.kind, ShotKind::Thrown(_))) {
        if let Whose::Hero(by) = s.whose && cast.thrown.insert(s.id) && let Some(w) = cast.people.get_mut(&key(("mate", by))) { w.threw = Some(THROWS_IN * LEAVES_HAND) }
    }
    if game.shots.is_empty() { cast.thrown.clear() }
    cast.people.retain(|_, w| now - w.seen < FORGOTTEN);
    cast.muzzles.clear();
    let mates: Vec<(u8, Vec3, f32)> = game.mates.iter().chain(&me).map(|m| (m.id, m.at, m.pose.yaw)).chain((me.is_none()).then_some((game.me, game.hero.at, game.hero.yaw))).collect();
    for m in game.mates.iter().chain(&me) {
        let who = key(("mate", m.id));
        let looks = key(("mate", m.paint, m.id));
        let mut g = cast.goes(who, m.at, m.pose.yaw, 2.9, dt, now);
        // Whoever gets somebody up is beside them, where their hands are; and nowhere else, for nobody's arms are longer.
        let mut role = None;
        if let Some((by, whom, k)) = helped(game, m.id) && m.pose.seat.is_none() {
            if whom == m.id { role = Some((false, k)) }
            if by == m.id && let Some((_, at, yaw)) = mates.iter().find(|o| o.0 == whom) {
                role = Some((true, k));
                let on = cast.people.get(&who).map_or(0.0, |w| w.helps);
                let to = *at + Quat::from_rotation_y(*yaw) * poses::BESIDE;
                g.at = g.at.lerp(Vec3::new(to.x, g.at.y, to.z), smooth(on));
                g.yaw += turn(g.yaw, yaw + poses::BESIDE_YAW) * smooth(on);
            }
        }
        cast.bodies.entry(looks).or_insert_with(|| bodies::person(m.paint, u32::from(m.id) * 2 + 1));
        // Whoever has a seat is drawn as they sit in it.
        let aboard = m.pose.seat.and_then(|(id, seat)| game.cars.iter().find(|c| c.id == id).map(|c| (c, seat)));
        if let Some((c, seat)) = aboard.filter(|_| m.pose.down.is_none()) {
            let at = riders::rider(easel, meshes, cast, rolling, c, m, seat, dt, now);
            if m.pose.ember { shines.push(Shine { at: at + Vec3::Y * 1.2, rgb: [1.0, 0.55, 0.18], power: 1.5, reach: 16.0 }) }
            continue;
        }
        if cast.sits.remove(&who).is_some() { cast.held.remove(&who); }
        let (at, yaw) = (g.at, g.yaw);
        // Whoever comes along comes with a little light, and is not simply there.
        let here = if film.plays() || m.id == game.me { 1.0 } else { ((now - g.since) / JOINS).clamp(0.0, 1.0) };
        if here < 1.0 { fx.mote(at + Vec3::Y * 0.9, [1.0, 0.72, 0.36], dt * 60.0) }
        let bank = g.bank();
        let root = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(bank)).with_scale(Vec3::splat(0.4 + 0.6 * smooth(here)));
        if let Some(s) = m.pose.gun { cast.grips.entry(s).or_insert_with(|| { let g = s.build(); let at = Grips::of(&g); (g, at) }); }
        let grips = m.pose.gun.and_then(|s| cast.grips.get(&s)).map(|g| &g.1);
        let h = mate_goes(cast.people.entry(who).or_default(), &cast.bodies[&looks], game, &m.pose, &g, grips, role, dt, now);
        let stance = h.stance;
        let b = &cast.bodies[&looks];
        body(easel, meshes, b, who, looks, root, &stance);
        if let Some((place, size)) = h.thing {
            let w = cast.people.get(&who).copied().unwrap_or_default();
            let throws = w.threw.is_some() || matches!(m.pose.doing, THROWS | EATS);
            let blade = m.pose.blade.filter(|_| matches!(m.pose.doing, 1 | 3) || m.pose.gun.is_none());
            if throws {
                let what = Stuff::ALL.get(usize::from(m.pose.blow)).copied().filter(|_| matches!(m.pose.doing, THROWS | EATS)).unwrap_or(Stuff::Pipebomb);
                easel.put(meshes, key((who, "hand")), key(("stuff", what)), Transform { translation: root.transform_point(place.at + place.turn * Vec3::NEG_Y * 0.07), rotation: root.rotation * place.turn, scale: root.scale * size }, || props::stuff(what));
            } else if let Some(blade) = blade {
                easel.put(meshes, key((who, "hand")), key(("blade", blade.kind, blade.rare)), Transform { translation: root.transform_point(place.at), rotation: root.rotation * place.turn, scale: root.scale * size }, || props::blade(blade.kind, blade.rare));
            } else if let Some((gun, grips)) = m.pose.gun.and_then(|s| cast.grips.get(&s)) {
                sheet::gun_drawn(easel, meshes, who, gun, &h, root);
                if w.aim > 0.75 { cast.muzzles.insert(m.id, root.transform_point(place.out(grips.muzzle * size))); }
            }
        }
        // The lamp hangs on the chest, and its light comes from there.
        let (chest, turned) = b.at(&stance, CHEST);
        let lamp = Transform { translation: root.transform_point(chest + turned * LAMP), rotation: root.rotation * turned, scale: root.scale };
        easel.put(meshes, key((who, "lamp")), key("a lamp on a strap"), lamp, || BlockModel::new().cube(Paint::Dark, [0.0; 3], [0.075, 0.075, 0.05]).cylinder(Paint::Steel, [0.0, 0.0, -0.032], [0.066, 0.022, 0.066]).rotated([90.0, 0.0, 0.0]));
        if m.pose.lamp { easel.light(meshes, key((who, "lit")), key("a lit lens"), lamp, || BlockModel::new().cylinder(Paint::Glow, [0.0, 0.0, -0.047], [0.05, 0.012, 0.05]).rotated([90.0, 0.0, 0.0])) }
        if m.pose.ember { shines.push(Shine { at: at + Vec3::Y * 1.2, rgb: [1.0, 0.55, 0.18], power: 1.5, reach: 16.0 }); fx.mote(at + Vec3::Y, [1.0, 0.6, 0.2], dt * 12.0) }
        if m.pose.hot { let n = fx.due(dt * 30.0); fx.sparks(at + Vec3::Y * 0.9, Vec3::Y, n, [1.0, 0.5, 0.15], 1.6) }
        if m.pose.lamp { let d = crate::sim::body::look(m.pose.yaw, m.pose.pitch - 0.12); shines.push(Shine { at: at + Vec3::Y * 1.7 + d * 2.4, rgb: [1.0, 0.86, 0.66], power: 0.45, reach: 11.0 }) }
    }

    // Whoever waves or dances sees themself do it.
    if let Some(e) = game.hero.emote {
        let looks = key(("oneself", game.hero.life.paint));
        let b = cast.bodies.entry(looks).or_insert_with(|| bodies::person(game.hero.life.paint, u32::from(game.me) * 2 + 1));
        body(easel, meshes, b, key("oneself"), looks, Transform::from_translation(game.hero.at).with_rotation(Quat::from_rotation_y(e.yaw)), &pastimes::emote_stance(EMOTES_FROM + e.what, e.t));
    }
    // And whoever stands before a mirror; it waves back.
    if let Some((root, t)) = super::touch::reflection(game) {
        let looks = key(("oneself", game.hero.life.paint));
        let b = cast.bodies.entry(looks).or_insert_with(|| bodies::person(game.hero.life.paint, u32::from(game.me) * 2 + 1));
        let up = if t < 3.0 { smooth((t * 3.0 - 0.6).clamp(0.0, 1.0)) * smooth(((3.0 - t) * 3.0).clamp(0.0, 1.0)) } else { 0.0 };
        body(easel, meshes, b, key("mirrored"), looks, root, &bodies::stands().set(ARM_R, 0.0, 0.0, 0.1 + up * (2.4 + 0.25 * (t * 9.0).sin())).set(FORE_R, 0.0, 0.0, up * 0.3));
    }
    drop(part);
    let part = oz_core::cost::part("  a:touch");
    super::touch::draw(game, easel, meshes, shines, fx.as_mut(), eye.at, dt, now);
    drop(part);
    let part = oz_core::cost::part("  a:encounters");
    super::encounters::draw(game, easel, meshes, shines, fx.as_mut(), cast, eye.at, dt, now);
    drop(part);
    let part = oz_core::cost::part("  a:pastimes");
    pastimes::draw(game, easel, meshes, shines, fx.as_mut(), &mut cast.doors, eye.at, dt, now);
    drop(part);
    let part = oz_core::cost::part("  a:finds");
    finds::draw(game, easel, meshes, shines, fx.as_mut(), &mut cast.finds, eye.at, dt, now);

    drop(part);
    let part = oz_core::cost::part("  a:cars");
    // ---- What is driven ----
    // Where one went through the ice there is a hole for a while.
    for c in &game.cars {
        let level = game.places.ground(c.at.x, c.at.z);
        if near(c.at, 90.0) && c.at.y < level - 0.3 && game.places.ice(c.at) { cast.holes.insert(c.id, (Vec3::new(c.at.x, level, c.at.z), c.half().z, now)); }
    }
    cast.holes.retain(|_, h| now - h.2 < HOLE_STAYS);
    for (id, (at, long, since)) in &cast.holes {
        let there = 1.0 - smooth((now - since - HOLE_STAYS + 6.0) / 6.0);
        easel.put(meshes, key(("hole", *id)), key("a hole in the ice"), Transform::from_translation(*at).with_scale(Vec3::new(long * there, 1.0, long * there)), hole);
        // They ride low in the water, each in a time of its own.
        for i in 0..FLOES {
            let (a, own) = (i as f32 * 1.9, now * (0.9 + 0.13 * i as f32) + i as f32 * 2.1);
            let place = Vec3::new(a.sin() * 0.62, 0.0, a.cos() * 0.66) * long * there + Vec3::Y * (0.012 + own.sin() * BOBS);
            let turn = Quat::from_euler(EulerRot::YXZ, i as f32 * 0.9 + 0.12 * (own * 0.3).sin(), 0.07 * (own * 0.8).cos(), 0.08 * own.sin());
            easel.put(meshes, key(("floe", *id, i)), key("a floe"), Transform { translation: *at + place, rotation: turn, scale: Vec3::splat((long * 0.5 * there).max(0.01)) }, floe);
        }
    }
    for c in game.cars.iter().filter(|c| near(c.at, eye.far + 20.0)) { car(game, rolling, easel, meshes, (shines, beams), fx.as_mut(), c, game.is_sinking(c), dt, now) }
    for (i, (at, _)) in train::near(eye.at, game.clock).enumerate().filter(|(_, w)| near(w.0, eye.far + 30.0)) {
        let (n, way) = (i % train::WAGONS, if i < train::WAGONS { 1.0 } else { -1.0 });
        let first = n == 0;
        easel.put(meshes, key(("train", i)), key(("train", first, n % 3)), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(if way < 0.0 { PI } else { 0.0 })), move || wagon(first, n));
        if first { shines.push(Shine { at: at + Vec3::new(0.0, 0.2, 11.0 * way), rgb: [1.0, 0.85, 0.6], power: 2.0, reach: 34.0 }) }
        // One lamp in each is enough for what is inside, and a little falls out of the windows.
        if near(at, 55.0) { shines.push(Shine { at: at + Vec3::Y * 1.1, rgb: if n % 3 == 1 { [0.75, 0.9, 1.0] } else { [1.0, 0.68, 0.36] }, power: 0.9, reach: 9.0 }) }
    }

    drop(part);
    let part = oz_core::cost::part("  a:lies about");
    // ---- What lies about ----
    for d in game.drops.iter().filter(|d| near(d.at, 55.0) && ahead(d.at, SEEN_BEHIND)) {
        let who = key(("drop", d.id));
        let bob = if d.rests { 0.05 + 0.03 * (now * 2.2 + d.id as f32).sin() } else { 0.0 };
        match d.what {
            Loot::Heap(h) => easel.light(meshes, who, key(("stuff", h.what)), Transform::from_translation(d.at + Vec3::Y * bob).with_rotation(Quat::from_rotation_y(d.id as f32)), || props::stuff(h.what)),
            Loot::Item(i) => {
                let (r, p) = (i.rare(), i.rare().paint());
                let glow = r.ink().map(|v| (f32::from(v) / 255.0).powf(2.2));
                // The first time it is seen it says how good it is.
                if cast.known.insert(d.id) && d.age < 1.0 { fx.shows_up(d.at, [glow[0], glow[1], glow[2]], r as u8 as f32 / 4.0) }
                if r >= Rare::Good { fx.mote(d.at + Vec3::Y * 0.3, [glow[0], glow[1], glow[2]], dt * (2.0 + 5.0 * r as u8 as f32)) }
                easel.light(meshes, who, key(("item", i.look())), Transform::from_translation(d.at + Vec3::Y * (0.28 + bob)).with_rotation(Quat::from_rotation_y(now * 0.8 + d.id as f32) * Quat::from_rotation_z(0.25)), || props::item(&i));
                // How good it is can be seen from across the street.
                let tall = [0.35, 0.9, 1.5, 2.6, 5.0, 8.0, 12.0, 18.0][r as usize];
                // Never thinner than a pixel, or it is a broken line that crawls.
                let wide = (0.012 + 0.004 * r as u8 as f32).max(d.at.distance(eye.at) * 0.0016);
                easel.light(meshes, key((who, "beam")), key(("cube", p)), Transform::from_translation(d.at + Vec3::Y * tall * 0.5).with_scale(Vec3::new(wide, tall, wide)), cube(p));
                if r >= Rare::Fine { let k = r.ink().map(|v| (f32::from(v) / 255.0).powf(2.2)); shines.push(Shine { at: d.at + Vec3::Y * 0.5, rgb: k, power: 0.25 + 0.12 * f32::from((r as u8).saturating_sub(3)), reach: 5.0 }) }
            }
        }
    }
    for s in &game.shots {
        let way = s.vel.normalize_or(Vec3::NEG_Z);
        // Where it is now, not where the last step left it.
        let at = s.at + s.vel * crate::sim::game::STEP * *between;
        let t = Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, way));
        match s.kind {
            ShotKind::Thrown(w) => easel.light(meshes, key(("shot", s.id)), key(("stuff", w)), t.with_rotation(Quat::from_rotation_x(now * 11.0)).with_scale(Vec3::splat(0.8)), || props::stuff(w)),
            ShotKind::Rocket => { easel.light(meshes, key(("shot", s.id)), key("a rocket"), t, || BlockModel::new().cylinder(Paint::Olive, [0.0; 3], [0.09, 0.4, 0.09]).rotated([90.0, 0.0, 0.0]).shard(Paint::Spark, [0.0, 0.0, 0.24], [0.12, 0.12, 0.3])); fx.smoke(at, 0.14, 0.7, dt * 60.0); shines.push(Shine { at, rgb: [1.0, 0.6, 0.25], power: 0.8, reach: 10.0 }) }
            ShotKind::Parcel | ShotKind::Star => {
                let star = s.kind == ShotKind::Star;
                let rgb = if star { [0.55, 0.75, 1.0] } else { [1.0, 0.45, 0.16] };
                if star {
                    easel.light(meshes, key(("shot", s.id)), key("a star"), t.with_scale(Vec3::new(1.0, 1.0, 3.6)), || BlockModel::new().shard(Paint::White, [0.0; 3], [0.7, 0.7, 0.9]).shard(Paint::Aether, [0.0, 0.0, 0.5], [0.5, 0.5, 1.3]));
                    let n = fx.due(dt * 180.0);
                    fx.sparks(at, -way * 3.0, n, rgb, 2.0);
                    shines.push(Shine { at, rgb, power: 1.2, reach: 16.0 });
                } else {
                    easel.put(meshes, key(("shot", s.id)), key("a parcel"), t.with_rotation(Quat::from_euler(EulerRot::YXZ, now * 5.0, now * 7.0, 0.0)), || BlockModel::new().cube(Paint::Oak, [0.0; 3], [0.36, 0.3, 0.36]).cube(Paint::Cream, [0.0; 3], [0.08, 0.31, 0.37]).cube(Paint::Cream, [0.0; 3], [0.37, 0.31, 0.08]).cube(Paint::Red, [0.1, 0.16, 0.1], [0.08, 0.02, 0.08]));
                    let n = fx.due(dt * 60.0);
                    fx.sparks(at, -way, n, rgb, 1.0);
                }
                // Where it comes down: a ring as wide as it reaches, that closes as it falls.
                let (to, left) = game.will_land(s);
                let paint = if star { Paint::Aether } else { Paint::Spark };
                let ring = move || { let mut m = BlockModel::new(); for i in 0..36 { let a = i as f32 * TAU / 36.0; m = m.cube(paint, [a.sin(), 0.0, a.cos()], [0.11, 0.03, 0.02]).rotated([0.0, a.to_degrees(), 0.0]) } m };
                let lies = |r: f32| Transform::from_translation(to + Vec3::Y * 0.06).with_scale(Vec3::new(r, 1.0, r));
                easel.light(meshes, key(("lands", s.id)), key(("ring", star)), lies(s.reach), ring);
                easel.light(meshes, key(("closes", s.id)), key(("ring", star)), lies(s.reach * (left / 2.2).clamp(0.05, 1.0)), ring);
                shines.push(Shine { at: to + Vec3::Y * 0.5, rgb, power: 0.5 + 0.5 * (now * 16.0).sin().abs(), reach: 7.0 });
            }
            _ => { let p = if s.element == Element::None { Paint::Spark } else { s.element.paint() }; easel.light(meshes, key(("shot", s.id)), key(("shard", p)), t.with_scale(Vec3::new(0.07, 0.07, if s.kind == ShotKind::Bolt { 0.5 } else { 0.8 })), shard(p)); if s.kind == ShotKind::Bolt { shines.push(Shine { at: s.at, rgb: s.element.rgb(), power: 0.4, reach: 7.0 }) } }
        }
    }
    for p in &game.patches {
        match p.what {
            Stuff::Flare => { fx.sparks(p.at + Vec3::Y * 0.1, Vec3::Y, 2, [1.0, 0.25, 0.15], 2.4); shines.push(Shine { at: p.at + Vec3::Y * 0.5, rgb: [1.0, 0.16, 0.10], power: 0.9 + 0.2 * (now * 23.0).sin(), reach: 16.0 }) }
            Stuff::Firebomb => { for i in 0..5 { let a = i as f32 * 1.26 + p.left; fx.flame(p.at + Vec3::new(a.sin(), 0.0, a.cos()) * 1.3, 0.5, dt * 0.6) } shines.push(Shine { at: p.at + Vec3::Y * 0.8, rgb: [1.0, 0.45, 0.13], power: 1.3 + 0.3 * (now * 17.0).sin(), reach: 13.0 }) }
            _ => shines.push(Shine { at: p.at + Vec3::Y * 0.4, rgb: [0.8, 0.5, 1.0], power: 0.4, reach: 7.0 }),
        }
    }

    drop(part);
    let part = oz_core::cost::part("  a:by the road");
    // ---- What happens by the road ----
    // Whatever stands there comes and goes by way of the ground; it is never just gone.
    for (e, k) in cast.by_road.values_mut() {
        let now = game.events.iter().find(|o| o.id == e.id);
        if let Some(o) = now { *e = *o }
        // One that nobody answered goes with its hour; one that is over stays a while.
        let still = (now.is_some() || matches!(e.stage, Stage::Over(_))) && stays(e, game);
        // The next one needs the room.
        let still = still && !(now.is_none() && game.events.iter().any(|o| o.at.distance(e.at) < ROOM));
        *k = (*k + if still { dt } else { -dt } / PROP_EASES).clamp(0.0, 1.0);
        if !still && *k > 0.0 { fx.dust(e.at + Vec3::Y * 0.2, 0.3, dt * 40.0) }
    }
    cast.by_road.retain(|_, (_, k)| *k > 0.0);
    for e in game.events.iter().filter(|e| stays(e, game)) { cast.by_road.entry(e.id).or_insert((*e, 0.01)); }
    for (e, k) in cast.by_road.values().filter(|(e, _)| near(e.at, 110.0)) {
        let there = smooth(*k);
        let p = e.facts().prop;
        let wave = if matches!(p, Prop::Stranger | Prop::Small) { 0.04 * (now * 3.0).sin() } else { 0.0 };
        easel.put(meshes, key(("event", e.id)), key(("prop", p as u8)), Transform::from_translation(e.at - Vec3::Y * 0.5 * (1.0 - there)).with_rotation(Quat::from_rotation_y(e.yaw) * Quat::from_rotation_z(wave)).with_scale(Vec3::new(1.0, there.max(0.02), 1.0)), || props::event(p));
        let (rgb, power) = match p { Prop::Camper => ([1.0, 0.5, 0.18], 0.9 + 0.15 * (now * 9.0).sin()), Prop::Television => ([0.7, 0.8, 1.0], 0.5 + 0.2 * hash3((now * 9.0) as i32, 1, 1)), Prop::Phone | Prop::Vending | Prop::Carousel | Prop::Lift | Prop::Door => ([1.0, 0.76, 0.45], 0.7), Prop::IceCream | Prop::Radio => ([1.0, 0.76, 0.45], 0.2), Prop::Burning => ([1.0, 0.45, 0.14], 1.1 + 0.2 * (now * 11.0).sin()), _ => ([1.0, 0.72, 0.42], 0.3) };
        if p.is_lit() { shines.push(Shine { at: e.at + Vec3::new(0.0, if p == Prop::Phone { 2.2 } else { 0.9 }, 0.0) - Vec3::new(flat(e.yaw + PI).x, 0.0, flat(e.yaw + PI).y) * if p == Prop::Camper { 1.3 } else { 0.7 }, rgb, power, reach: 9.0 }); }
        if p == Prop::Burning && there > 0.9 && !matches!(e.stage, Stage::Over(_)) { fx.flame(e.at + Vec3::new((now * 3.0).sin() * 0.4, 0.85, (now * 2.3).cos() * 0.2), 0.45, dt) }
        if p == Prop::Camper { let f = flat(e.yaw); fx.flame(e.at + Vec3::new(f.x, 0.05, f.y) * 1.3, 0.3, dt) }
        if e.turn == crate::data::happenings::Turn::Rain && matches!(e.stage, Stage::Runs(_)) { shines.push(Shine { at: e.at + Vec3::Y * 5.0, rgb: [1.0, 0.8, 0.4], power: 1.6, reach: 18.0 }); fx.mote(e.at + Vec3::Y * 5.0, [1.0, 0.8, 0.4], dt * 20.0) }
        if let Stage::Race(_) = e.stage { easel.light(meshes, key(("goal", e.id)), key(("cube", Paint::Glow)), Transform::from_translation(e.goal + Vec3::Y * 20.0).with_scale(Vec3::new(0.3, 40.0, 0.3)), cube(Paint::Glow)) }
    }

    // ---- Where the long story has been, and where it goes ----
    for (at, what) in game.scenes().filter(|s| near(s.0, 90.0)) {
        let who = key(("scene", at.x as i32, at.z as i32));
        let up = |y: f32| at + Vec3::Y * y;
        match what {
            Scene::Marrow => {
                // Whoever comes is seen from far off, waved at, and then looked in the face.
                let to = game.everybody().min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).unwrap_or(eye.at) - at;
                let far = Vec2::new(to.x, to.z).length();
                let g = cast.goes(who, at, if far < 40.0 { crate::sim::body::toward(Vec2::new(to.x, to.z)) } else { 0.0 }, 2.9, dt, now);
                let home = at.distance(crate::sim::story::BY_THE_HEARTH) < 1.0;
                let waves = !home && far > 3.5 && far < 60.0;
                let mut s = if waves { pastimes::emote_stance(EMOTES_FROM, 0.5 + (now * 0.9).rem_euclid(1.4)) } else { bodies::stands().set(ARM_L, 0.35, 0.0, -0.12).set(FORE_L, 0.9, 0.0, 0.0).set(ARM_R, 0.35 + 0.12 * (now * 1.3).sin(), 0.0, 0.12).set(FORE_R, 0.9 + 0.25 * (now * 2.1).sin(), 0.0, 0.0).set(HEAD, 0.06 * (now * 1.7).sin(), 0.10 * (now * 0.6).sin(), 0.05 * (now * 0.9).sin()) };
                s.turns[CHEST] *= bend(0.02 * (now * 1.4).sin(), 0.0, 0.0);
                let s = cast.eased(who, s, EASES, dt);
                let b = cast.bodies.entry(key("marrow")).or_insert_with(bodies::marrow);
                body(easel, meshes, b, who, key("marrow"), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(g.yaw)), &s);
                shines.push(Shine { at: up(2.3) + Vec3::new(g.yaw.sin(), 0.0, g.yaw.cos()) * 0.5, rgb: [1.0, 0.74, 0.38], power: 0.5 + 0.05 * (now * 8.0).sin(), reach: 15.0 });
            }
            _ => {
                // Turned to whoever came first, and then it stays like that.
                let to = game.hero.at - at;
                let yaw = cast.gaits.entry(who).and_modify(|g| g.seen = now).or_insert(Gait { at, yaw: crate::sim::body::toward(Vec2::new(to.x, to.z)), phase: 0.0, pace: 0.0, turns: 0.0, since: now, seen: now }).yaw;
                let yaw = if what == Scene::Lookout { crate::sim::story::lamp_looks(game, at) } else { yaw };
                let q = Quat::from_rotation_y(yaw);
                let up = |y: f32, off: Vec3| at + Vec3::Y * y + q * off;
                easel.put(meshes, who, key(("scene", what)), Transform::from_translation(at).with_rotation(q), || props::scene(what));
                match what {
                    Scene::Letter => { fx.smoke(up(0.8, Vec3::X * -0.95), 0.07, 0.2, dt * 5.0); shines.push(Shine { at: up(0.9, Vec3::new(-0.4, 0.0, -0.6)), rgb: [1.0, 0.62, 0.28], power: 0.32 + 0.05 * (now * 9.0).sin(), reach: 9.0 }) }
                    Scene::Lookout => shines.push(Shine { at: up(1.4, Vec3::Z * 0.6), rgb: [1.0, 0.8, 0.5], power: 0.7, reach: 16.0 }),
                    Scene::Counter => shines.push(Shine { at: up(1.4, Vec3::Z * -0.7), rgb: [1.0, 0.76, 0.4], power: 0.34 + 0.3 * f32::from(u8::from((now * 0.5).fract() < 0.08)), reach: 10.0 }),
                    Scene::Core => { fx.mote(up(0.4, Vec3::ZERO), [0.5, 1.0, 0.9], dt * 5.0); shines.push(Shine { at: up(0.7, Vec3::ZERO), rgb: [0.5, 1.0, 0.9], power: 0.8 + 0.3 * (now * 1.8).sin(), reach: 9.0 }) }
                    Scene::Tape => shines.push(Shine { at: up(0.7, Vec3::Z * -0.4), rgb: [1.0, 0.74, 0.4], power: 0.45, reach: 8.0 }),
                    Scene::Relay => { shines.push(Shine { at: up(0.8, Vec3::Z * -0.7), rgb: [1.0, 0.72, 0.36], power: 0.6, reach: 10.0 }); shines.push(Shine { at: up(5.7, Vec3::ZERO), rgb: [1.0, 0.16, 0.1], power: 1.3 * f32::from(u8::from((now * 0.8).fract() < 0.5)), reach: 22.0 }) }
                    Scene::Photo => { shines.push(Shine { at: up(1.0, Vec3::Z * -0.3), rgb: [1.0, 0.62, 0.28], power: 0.5 + 0.07 * (now * 9.0).sin(), reach: 7.0 }) }
                    Scene::Lantern => shines.push(Shine { at: up(0.9, Vec3::ZERO), rgb: [1.0, 0.70, 0.34], power: 1.1 + 0.06 * (now * 7.0).sin(), reach: 17.0 }),
                    Scene::Siren => { fx.smoke(up(0.9, Vec3::Z * -0.9), 0.1, 0.3, dt * 4.0); shines.push(Shine { at: up(1.2, Vec3::Z * 1.0), rgb: [1.0, 0.18, 0.1], power: 0.8 * f32::from(u8::from((now * 0.4).fract() < 0.3)) + 0.2, reach: 12.0 }) }
                    Scene::Switch => shines.push(Shine { at: up(1.6, Vec3::new(1.15, 0.0, -0.2)), rgb: [1.0, 0.82, 0.5], power: 0.8, reach: 9.0 }),
                    Scene::Cores | Scene::Marrow => { fx.mote(up(0.3, Vec3::new((now * 3.1).sin(), 0.0, (now * 2.3).cos()) * 2.2), [1.0, 0.8, 0.45], dt * 22.0); shines.push(Shine { at: up(1.4, Vec3::ZERO), rgb: [1.0, 0.8, 0.5], power: 1.5 + 0.5 * (now * 1.8).sin(), reach: 22.0 }) }
                }
            }
        }
    }

    drop(part);
    let part = oz_core::cost::part("  a:houses");
    // ---- What is in the houses, and what has been done to them ----
    let here = chunk_of(eye.at);
    for x in -2..=2 {
        for z in -2..=2 {
            let c = here + IVec2::new(x, z);
            let Some(k) = game.places.made.get(&c) else { continue };
            let changed = game.places.changed.get(&c);
            let lo = c.as_vec2() * CHUNK;
            let p = Vec2::new(eye.at.x, eye.at.z);
            let off = p.distance(p.clamp(lo, lo + CHUNK));
            if off < DOORS {
                for (n, g) in k.gates.iter().enumerate().filter(|(_, g)| near(g.mid, if g.door { DOORS } else { DOORS * 0.7 }) && ahead(g.mid, SEEN_BEHIND)) {
                    let s = game.places.shut(c, n as u16);
                    let who = key(("gate", c, n));
                    let size = g.half.to_array().map(|v| (v * 50.0) as i32);
                    if !s.broken || s.boards > 0 {
                        // A door swings about its edge.
                        let want = if s.open && s.boards == 0 { 1.0 } else { 0.0 };
                        let a = cast.doors.entry((c, n as u16)).or_insert(want);
                        *a += (want - *a) * (1.0 - (-9.0 * dt).exp());
                        if !s.broken {
                            let paint = [Paint::Teal, Paint::Coral, Paint::Oak, Paint::Slate, Paint::Mustard, Paint::Bone][(hash3(c.x, i32::from(g.home), c.y) * 5.99) as usize];
                            let along = g.half.x > g.half.z;
                            let edge = if along { Vec3::X * g.half.x } else { Vec3::Z * g.half.z };
                            let swing = Quat::from_rotation_y(if g.door { *a * 1.75 } else { 0.0 });
                            easel.put(meshes, who, key(("gate", size, g.door, paint)), Transform { translation: g.mid - edge + swing * edge, rotation: swing, scale: Vec3::ONE }, || props::gate(g.half, g.door, paint));
                            if !g.door { easel.put(meshes, key((who, "sash")), key(("sash", size)), Transform::from_translation(g.mid + Vec3::Y * *a * g.half.y * props::SASH_LIFTS), || props::sash(g.half, -1.0)) }
                        }
                    }
                    if s.boards > 0 { easel.put(meshes, key((who, "boards")), key(("boards", size, s.boards)), Transform::from_translation(g.mid), || props::boards(g.half, s.boards)) }
                }
            }
            if off < super::growths::SEEN_FROM {
                for f in game.places.shut_stairs(c).filter(|f| ((f.min.y + f.max.y) / 2.0 - eye.at.y).abs() < 7.0) { super::growths::show(easel, meshes, f, eye.at, now) }
            }
            if off < super::lifts::SEEN_FROM {
                for n in 0..k.shafts.len() as u8 { if let Some((s, l)) = game.places.lift(c, n) { super::lifts::show(easel, meshes, shines, (c, n), &s, &l, eye.at) } }
            }
            if off < SMALL {
                // What was looted stands open until there is something in it again.
                if let Some(changed) = changed {
                    for n in changed.opened.keys().copied() {
                        let Some((hold, lies)) = k.holds.get(usize::from(n)).zip(k.lies.holds.get(usize::from(n))) else { continue };
                        if !near(lies.section.at, SMALL) || game.can_open(c, n) { continue }
                        let s = lies.section;
                        let paint = k.layers.get(lies.layer as usize).and_then(|l| lies.parts.iter().filter_map(|p| l.model.parts.get(*p as usize)).max_by(|a, b| a.size.element_product().total_cmp(&b.size.element_product()))).map_or(Paint::Walnut, |p| p.paint);
                        let a = cast.opens.entry((c, n)).or_insert(0.0);
                        *a += (1.0 - *a) * (1.0 - (-OPENS * dt).exp());
                        let looks = (hold.kind as u8, s.half.to_array().map(|v| (v * 100.0) as i32), paint);
                        for (i, leaf) in super::opened::hinges(hold.kind, s.half).iter().enumerate() {
                            let (at, turn) = leaf.at(*a);
                            easel.put(meshes, key(("opened", c, n, i)), key(("opened", looks, i)), Transform { translation: s.at + s.turn * at, rotation: s.turn * turn, scale: Vec3::ONE }, || super::opened::leaf(hold.kind, s.half, paint, i));
                        }
                    }
                }
                for (n, at) in k.mess.iter().enumerate().filter(|(n, at)| near(**at, SMALL) && !changed.is_some_and(|k| k.cleared.contains(&(*n as u16)))) { easel.light(meshes, key(("mess", c, n)), key(("mess", n % 7)), Transform::from_translation(*at), || props::mess(n as u32 % 7)) }
                for (n, (at, _)) in k.pages.iter().enumerate().filter(|(n, p)| near(p.0, SMALL) && !changed.is_some_and(|k| k.taken.contains(&(*n as u16)))) {
                    easel.light(meshes, key(("page", c, n)), key("page"), Transform::from_translation(*at + Vec3::Y * (0.14 + 0.02 * (now * 1.8).sin())).with_rotation(Quat::from_rotation_y((eye.at.x - at.x).atan2(eye.at.z - at.z) + PI) * Quat::from_rotation_x(0.3)), props::page);
                    fx.mote(*at + Vec3::Y * 0.3, [1.0, 0.86, 0.6], dt * 1.5);
                }
            }
            for (n, p) in k.people.iter().enumerate().filter(|(_, p)| near(p.at, 75.0) && ahead(p.at, SEEN_BEHIND)) {
                let who = key(("person", c, n));
                let looks = key(("person", p.seed % 8, p.seed % 7));
                let b = cast.bodies.entry(looks).or_insert_with(|| bodies::person((p.seed % 8) as u8, p.seed));
                let d = game.hero.at - p.at;
                let mind = d.length() < 6.0;
                let look = if mind { turn(p.yaw, (-d.x).atan2(-d.z)).clamp(-1.1, 1.1) } else { 0.5 * (now * 0.4 + p.seed as f32).sin() };
                let breath = (now * 1.5 + p.seed as f32).sin();
                let mut s = match p.job { Job::Mechanic => bodies::kneels(), Job::Cook => bodies::stands().set(ARM_R, 1.1, 0.3 * (now * 2.0).sin(), 0.0).set(FORE_R, 0.5, 0.0, 0.0), Job::Resident if p.seed.is_multiple_of(3) => bodies::looks_up(), Job::Trader => bodies::stands().set(ARM_L, 0.5, 0.4, 0.0).set(ARM_R, 0.5, -0.4, 0.0).set(FORE_L, 1.2, 0.0, 0.0).set(FORE_R, 1.2, 0.0, 0.0), _ => bodies::stands() };
                if mind && d.length() > 3.2 && matches!(p.job, Job::Trader | Job::Friend | Job::Keeper) { s = s.set(ARM_R, 2.7, 0.0, 0.35 * (now * 7.0).sin()).set(FORE_R, 0.3, 0.0, 0.0) }
                s.turns[HEAD] = bend(0.03 * breath, look, 0.0) * s.turns[HEAD];
                s.turns[CHEST] *= bend(0.015 * breath, look * 0.2, 0.0);
                body(easel, meshes, b, who, looks, Transform::from_translation(p.at).with_rotation(Quat::from_rotation_y(p.yaw)), &s);
            }
            for p in changed.iter().flat_map(|k| &k.placed).filter(|p| near(p.at, BUILT)) {
                let on = p.on;
                easel.put(meshes, key(("placed", c, p.id)), key(("works", p.what, on)), Transform::from_translation(p.at).with_rotation(Quat::from_rotation_y(f32::from(p.turn) * PI / 2.0)), || props::works(p.what, on));
                if !on { continue }
                match p.what {
                    Works::Fire => { fx.flame(p.at + Vec3::Y * 0.1, 0.34, dt); shines.push(Shine { at: p.at + Vec3::Y * 0.7, rgb: [1.0, 0.5, 0.17], power: 1.0 + 0.16 * (now * 11.0).sin() * (now * 7.3).sin(), reach: 13.0 }) }
                    Works::Lamp => shines.push(Shine { at: p.at + Vec3::Y * 1.5, rgb: [1.0, 0.74, 0.42], power: 0.7, reach: 10.0 }),
                    Works::Bench => shines.push(Shine { at: p.at + Vec3::Y * 1.9, rgb: [1.0, 0.76, 0.46], power: 0.25, reach: 5.0 }),
                    Works::Generator => fx.smoke(p.at + Vec3::Y * 1.0, 0.1, 0.4, dt * 3.0),
                    _ => {}
                }
            }
        }
    }
    drop(part);
    // What is on fire in the land itself.
    for (at, large) in super::scene::fires(game, here) { if near(at, 60.0) { { let step = f32::from(game.fire_step()); fx.flame(at, if large { 0.55 + 0.1 * step } else { 0.32 }, dt); if large && step > 0.0 { for i in 0..game.fire_step().min(6) { let a = f32::from(i) * 2.4 + now * 0.2; fx.flame(at + Vec3::new(a.sin(), 0.0, a.cos()) * (0.35 + 0.05 * step), 0.3 + 0.03 * step, dt * 0.5) } shines.push(Shine { at: at + Vec3::Y * (1.6 + 0.2 * step), rgb: [1.0, 0.56, 0.2], power: 0.35 * step * (0.92 + 0.08 * (now * 8.0).sin()), reach: 22.0 + 3.0 * step }) } } } }

    if cast.known.len() > 3000 { cast.known.clear() }
    cast.gaits.retain(|_, g| now - g.seen < 3.0);
    let gaits = &cast.gaits;
    cast.held.retain(|who, _| gaits.contains_key(who));
    if cast.doors.len() > 600 { cast.doors.clear() }
    sheet::draw(&mut play, easel, meshes, &mut cast.sheets);
}

#[allow(clippy::too_many_arguments)]
fn car(game: &Game, rolling: &super::glide::Rolling, easel: &mut Easel, meshes: &mut Assets<Mesh>, (shines, beams): (&mut Vec<Shine>, &mut Vec<Beam>), fx: &mut Fx, c: &Car, sinks: bool, dt: f32, now: f32) {
    let lies = rolling.lies(c);
    let mine = game.hero.seat.is_some_and(|s| s.0 == c.id);
    let turned = lies.turned();
    let runs = c.runs() && c.seats[0].is_some();
    // It hums, but not round the ears of whoever looks out of it.
    let hum = if runs && !mine { Vec3::Y * 0.0015 * (now * 31.0).sin() } else { Vec3::ZERO };
    let root = Transform::from_translation(lies.at + hum).with_rotation(turned);
    riders::car(easel, meshes, rolling, c, root);
    let bike = c.kind == CarKind::Bike;
    let (wheels, ..) = vehicles::wheels(c.kind);
    let f = c.kind.facts();
    // Water puts them out.
    if c.lamps && c.parts[2] > 0.08 && !sinks {
        // Two beams that cross the road far ahead, and a little of it spilt on what is near.
        let (mid, aside) = vehicles::lamps_at(c.kind);
        let steer = if bike { riders::lamps_turn(c, rolling) } else { Quat::IDENTITY };
        for (n, s) in [-1.0, 1.0].into_iter().enumerate() {
            // The glass of it burns: light comes from something.
            if n == 0 || !bike {
                let own = mid + Vec3::new(aside * s, 0.0, -0.012);
                let own = if bike { vehicles::FORK_AT + steer * (own - vehicles::FORK_AT) } else { own };
                easel.light(meshes, key(("lamp", c.id, n)), key(("cube", Paint::Glow)), root * Transform::from_translation(own).with_rotation(steer).with_scale(LAMP_GLASS), cube(Paint::Glow));
            }
            beams.push(Beam { at: root.transform_point(mid + Vec3::new(aside * s, BEAM_HIGH - mid.y, 0.0)), turn: turned * steer * Quat::from_rotation_y(-s * BEAM_ASIDE) * Quat::from_rotation_x(-BEAM_DOWN), mine });
        }
        shines.push(Shine { at: root.transform_point(mid + Vec3::new(0.0, -0.15, -1.2)), rgb: [1.0, 0.86, 0.62], power: 0.05, reach: 7.0 });
        shines.push(Shine { at: root.transform_point(Vec3::new(0.0, f.half.y * 0.9, f.half.z + 1.8)), rgb: [1.0, 0.1, 0.06], power: 0.3, reach: 4.0 });
    }
    // Under the roof a small lamp burns for as long as somebody is in there: friends want to be seen, and the wheel.
    if !bike && c.parts[2] > 0.08 && !sinks && c.seats.iter().enumerate().any(|(n, s)| s.is_some() && c.kind.place(n as u8).space.is_closed()) {
        let at = Vec3::new(0.0, c.kind.cabin().roof - 0.02, c.kind.place(0).hips.z - 0.05);
        easel.light(meshes, key(("cabin", c.id)), key(("cube", Paint::Glow)), root * Transform::from_translation(at).with_scale(Vec3::new(0.16, 0.022, 0.10)), cube(Paint::Glow));
        shines.push(Shine { at: root.transform_point(at - Vec3::Y * 0.14), rgb: [1.0, 0.76, 0.48], power: CABIN_LAMP, reach: 2.6 });
    }
    if runs { fx.smoke(root.transform_point(Vec3::new(f.half.x * 0.5, 0.3, f.half.z + 0.1)), 0.09, 0.5, dt * if c.parts[0] < 0.4 { 14.0 } else { 4.0 }) }
    let pace = c.pace().abs();
    let ground = game.surface(c.at);
    if pace > 5.0 { for p in wheels.iter().filter(|p| p.z > 0.0) { fx.thrown_up(ground, root.transform_point(Vec3::new(p.x, 0.05, p.z)), 0.16 + 0.2 * c.skids.min(1.0), dt * (pace * 0.35 + c.skids * 14.0), c.skids > 0.5) } }
}

/// Metres over the road the light of lamps comes from, and radians they squint outward and look down. From as low as
/// lamps are, all but the first metres of a road would stay dark while whoever stands on it is blinding.
const BEAM_HIGH: f32 = 4.0;
const BEAM_DOWN: f32 = 0.10;
const BEAM_ASIDE: f32 = 0.12;
/// How large what burns in a lamp is.
const LAMP_GLASS: Vec3 = Vec3::new(0.12, 0.11, 0.012);
/// How bright the lamp under a roof is: enough to know a face by, and not to take the night out of the windows.
const CABIN_LAMP: f32 = 0.02;

/// Black water a metre across, and the broken edge of the ice round it, hanging half into it.
fn hole() -> BlockModel {
    let mut m = BlockModel::new().cylinder(Paint::Dark, [0.0, 0.015, 0.0], [2.3, 0.03, 2.3]);
    for i in 0..14 {
        let (a, r) = (i as f32 * TAU / 14.0, 1.10 + 0.16 * hash3(i, 3, 1));
        m = m.cube(Paint::Haze, [a.sin() * r, 0.02, a.cos() * r], [0.30 + 0.2 * hash3(i, 1, 7), 0.07, 0.26]).rotated([10.0 * (hash3(i, 5, 2) - 0.5), a.to_degrees(), 12.0 * (hash3(i, 9, 4) - 0.3)]);
    }
    m
}

/// One piece of ice that is loose.
fn floe() -> BlockModel {
    BlockModel::new().cube(Paint::Haze, [0.0, 0.0, 0.0], [0.62, 0.09, 0.46]).cube(Paint::Haze, [0.2, 0.0, 0.12], [0.4, 0.08, 0.5]).rotated([0.0, 34.0, 0.0])
}
/// How many of them are in a hole, and how many metres they go up and down.
const FLOES: usize = 5;
const BOBS: f32 = 0.028;

/// A wagon of the train; its middle is at the middle of it, and it goes toward +Z. Its doors stand open, and what is
/// inside is where [`train`] says one walks.
fn wagon(first: bool, n: usize) -> BlockModel {
    use Paint as P;
    let h = train::WAGON;
    let floor = train::FLOOR - train::MIDDLE;
    let paint = [P::Navy, P::Carpet, P::Olive][n % 3];
    let (door, low, high) = (0.8, floor + 0.95, h.y - 0.95);
    let mut m = BlockModel::new().cube(P::Planks, [0.0, floor - 0.09, 0.0], [2.7, 0.18, h.z * 2.0]).cube(P::Dark, [0.0, -h.y + 0.08, 0.0], [2.3, 0.3, h.z * 2.0 - 0.3]);
    // The roof, a little round, and what is on it.
    m = m.cube(P::Slate, [0.0, h.y - 0.125, 0.0], [h.x * 2.0, 0.25, h.z * 2.0]).cube(P::Iron, [0.0, h.y - 0.02, 0.0], [0.9, 0.05, h.z * 1.8]).cube(P::Bone, [0.0, h.y - 0.27, 0.0], [h.x * 2.0 - 0.3, 0.04, h.z * 2.0 - 0.3]);
    let spans = [(-h.z, train::DOORS[0] - door), (train::DOORS[0] + door, train::DOORS[1] - door), (train::DOORS[1] + door, h.z)];
    for s in [-1.0_f32, 1.0] {
        let x = s * (h.x - 0.06);
        for (a, b) in spans {
            let (mid, long) = ((a + b) / 2.0, b - a);
            m = m.cube(paint, [x, (low + floor - 0.3) / 2.0, mid], [0.12, low - floor + 0.3, long]).cube(paint, [x, (high + h.y - 0.25) / 2.0, mid], [0.12, h.y - 0.25 - high, long]).cube(P::Cream, [s * (h.x + 0.012), low - 0.16, mid], [0.03, 0.09, long]).cube(P::Planks, [s * 1.575, floor - 0.06, mid], [0.45, 0.12, long]);
            // Posts between the windows, one of which has no glass left.
            let many = (long / 1.5).round().max(1.0) as i32;
            for i in 0..=many { let z = (a + 0.09) + (long - 0.18) * i as f32 / many as f32; m = m.cube(paint, [x, (low + high) / 2.0, z], [0.13, high - low + 0.04, 0.18]) }
        }
        for d in train::DOORS {
            // A step, a bar to hold on to, and the door itself, slid aside along the wall.
            m = m.cube(P::Mustard, [s * 1.575, 0.46 - train::MIDDLE - 0.04, d], [0.44, 0.08, door * 2.0 - 0.06]).segment(P::Gold, [s * 1.62, floor + 0.1, d + door - 0.12], [s * 1.62, floor + 2.0, d + door - 0.12], 0.05)
                .cube(P::Steel, [s * (h.x + 0.05), floor + 1.1, d + door + 0.8], [0.05, 2.3, 1.5]).cube(P::Cream, [s * (h.x + 0.05), h.y - 0.5, d + 0.8], [0.07, 0.07, 3.3]);
        }
        // Benches along the windows, straps over them.
        m = m.cube(if n % 2 == 0 { P::Carpet } else { P::Teal }, [s * 1.33, floor + 0.40, 0.0], [0.7, 0.12, 6.4]).cube(P::Walnut, [s * 1.4, floor + 0.17, 0.0], [0.5, 0.34, 6.2]).cube(if n % 2 == 0 { P::Carpet } else { P::Teal }, [s * 1.63, floor + 0.7, 0.0], [0.1, 0.46, 6.4]).segment(P::Steel, [s * 0.85, h.y - 0.6, -3.2], [s * 0.85, h.y - 0.6, 3.2], 0.04);
        for i in 0..6 { let z = i as f32 * 1.1 - 2.75; m = m.cube(P::Oak, [s * 0.85, h.y - 0.86, z], [0.03, 0.42, 0.05]).cube(P::Cream, [s * 0.85, h.y - 1.1, z], [0.04, 0.05, 0.2]) }
        // The ends, with a way through.
        for end in [-1.0_f32, 1.0] {
            let z = end * (h.z - 0.06);
            m = m.cube(paint, [s * 1.2, (low + floor - 0.3) / 2.0, z], [1.2, low - floor + 0.3, 0.12]).cube(paint, [s * 1.2, (high + h.y - 0.25) / 2.0, z], [1.2, h.y - 0.25 - high, 0.12]).cube(paint, [s * 0.68, 0.0, z], [0.16, high - low + 0.3, 0.13]).cube(paint, [s * 1.7, 0.0, z], [0.18, high - low + 0.3, 0.13]);
        }
    }
    for z in [-4.0, 0.0, 4.0] { m = m.cube(if z == 0.0 && n % 3 == 2 { P::Dark } else { P::Glow }, [0.0, h.y - 0.32, z], [0.3, 0.06, 1.5]) }
    // The plates from one wagon to the next, and the wheels.
    for end in [-1.0_f32, 1.0] { m = m.cube(P::Iron, [0.0, floor - 0.07, end * (h.z + 0.24)], [1.2, 0.1, 0.5]) }
    for z in [-6.2, -4.6, 4.6, 6.2] { for x in [-0.75, 0.75] { m = m.cylinder(P::Iron, [x, 0.46 - train::MIDDLE, z], [0.92, 0.14, 0.92]).rotated([0.0, 0.0, 90.0]) } }
    for z in [-5.4, 5.4] { m = m.cube(P::Dark, [0.0, 0.5 - train::MIDDLE, z], [1.3, 0.24, 2.4]) }
    if first {
        // The one that sees: a closed front with a lamp, a plough, and its name.
        m = m.cube(paint, [0.0, 0.0, h.z - 0.06], [1.24, h.y * 2.0 - 0.6, 0.12]).cylinder(P::White, [0.0, -0.1, h.z + 0.06], [0.7, 0.12, 0.7]).rotated([90.0, 0.0, 0.0]).cube(P::Cream, [0.0, 1.42, h.z + 0.03], [1.5, 0.42, 0.06])
            .cube(P::Glow, [-1.2, -0.95, h.z + 0.03], [0.34, 0.2, 0.06]).cube(P::Glow, [1.2, -0.95, h.z + 0.03], [0.34, 0.2, 0.06]).cube(P::Iron, [0.0, 0.5 - train::MIDDLE, h.z + 0.26], [3.0, 0.5, 0.4]).cube(P::Mustard, [0.0, 0.84 - train::MIDDLE, h.z + 0.2], [3.1, 0.14, 0.3])
            .merged(&{ let mut t = crate::sim::tableaux::letters("9:40", P::Dark, 0.3, 0.05); for p in &mut t.parts { p.pos.z += 0.08 } t }, [0.0, 1.27, h.z]);
    }
    m
}
