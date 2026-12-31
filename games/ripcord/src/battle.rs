//! What happens in a dish. Every machine that watches a battle runs it: the host's is the truth,
//! the others run ahead from what it last said, so nobody waits for the line.
//!
//! Three moves beat each other: a DASH hurts whoever is not ready for it, a GUARD put up just in
//! time turns a dash back, and a SLAM breaks a guard - and leaves open whoever misses with it.

use crate::{
    arenas::{Arena, Feature, arena, planet},
    kit::{Card, Kit},
    rules::{BEAT, CALM_SECONDS, COMBO_SECONDS, Effect, LOW, ON_BEAT, Trigger, Twist},
};
use bevy::prelude::Vec2;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Seconds of one step, and how many are caught up with at once at most.
const H: f32 = 1.0 / 120.0;
const MOST_STEPS: u32 = 240;
const GRAVITY: f32 = 9.5;

const DASH_SECONDS: f32 = 0.20;
const DASH_SPEED: f32 = 6.4;
const DASH_WIND: f32 = 30.0;
const SLAM_WIND: f32 = 34.0;
const SLAM_UP: f32 = 3.6;
const SLAM_REACH: f32 = 0.42;
/// What holding a guard takes, a second.
const GUARD_WIND: f32 = 22.0;
/// A guard has to be down this long before it can turn a blow back again.
const GUARD_REST: f32 = 0.35;
const SMASH: f32 = 10.5;
const SLAM: f32 = 13.0;
const TOUCH: f32 = 2.2;
/// The part of a blow that goes into the spin; all of it goes into the lock.
const INTO_SPIN: f32 = 0.62;
/// How fast it has to go to get over the lip of a gate, m/s.
const LIP: f32 = 3.5;
/// Clear of everything on the floor.
const ALOFT: f32 = 0.34;
const PICKUP_EVERY: f32 = 6.5;
const PICKUPS: usize = 2;
/// Rules set each other off, but not without end.
const DEEPEST: u8 = 3;
const PAST_EVERY: f32 = 0.25;
const PAST_KEPT: usize = 12;
const LOG_KEPT: usize = 24;
/// After this long everybody tires faster.
pub const LATE: f32 = 45.0;

/// How long the needle takes there and back, and how long everybody has.
pub const NEEDLE: f32 = 1.15;
pub const RIP_SECONDS: f32 = 4.5;
const FALL_SECONDS: f32 = 2.4;
/// The first of these seconds go by at this speed.
const SLOW_SECONDS: f32 = 0.32;
const SLOW: f32 = 0.3;
pub const OVER_SECONDS: f32 = 4.0;
/// Points to win.
pub const NEED: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    Player(u8),
    Trainer(u8),
    /// Someone who fills a place.
    Bot(u8),
    Giant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Against one of the town, this one; at stake is one of their parts.
    Trainer(u8),
    /// Two friends.
    Friends,
    /// Everybody for themselves.
    Open,
    /// All together against the BIG ONE, so many times beaten before.
    Giant(u8),
    /// In a cup: which, and which round of it.
    Cup(u8, u8),
    /// On the way down: which floor.
    Deep(u8),
    /// Against a dummy that never tires, for nothing but to try a top out.
    Practice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Rip,
    Fight,
    /// Somebody won the round: the seat, and the points.
    Fall(u8, u8),
    /// This side won it all.
    Over(u8),
}

/// How a top went down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    Stopped,
    Out,
    Burst,
}

impl End {
    pub fn points(self) -> u8 {
        match self {
            End::Stopped => 1,
            End::Out | End::Burst => 2,
        }
    }
    pub fn told(self) -> &'static str {
        match self {
            End::Stopped => "SPUN OUT",
            End::Out => "RING OUT",
            End::Burst => "BURST",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hands {
    /// In the dish's own directions, at most 1 long.
    pub steer: Vec2,
    pub guard: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Press {
    /// Before the round: let go of the cord. In it: dash.
    Dash,
    Slam,
    Power,
    Trick,
}

/// What a player did in a battle, for rewards and bounties.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    pub smashes: u16,
    pub parries: u16,
    pub slams: u16,
    pub dodges: u16,
    pub bursts: u16,
    pub outs: u16,
    pub perfects: u16,
    pub powers: u16,
    pub pickups: u16,
    /// The longest row of blows.
    pub combo: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Top {
    pub who: Who,
    /// So many times the spin of its parts: more than one only for the giants.
    pub gift: f32,
    pub card: Card,
    pub team: u8,
    pub hands: Hands,
    pub pos: Vec2,
    pub vel: Vec2,
    /// Over the floor, and how fast upwards.
    pub y: f32,
    pub vy: f32,
    pub spin: f32,
    /// 0 is tight; at 100 it bursts.
    pub lock: f32,
    pub charge: f32,
    pub wind: f32,
    /// Seconds left of a dash, and where to.
    pub dash: f32,
    pub way: Vec2,
    /// How long the guard has been up, or how long until it is good again (below zero).
    pub guard: f32,
    pub slamming: bool,
    pub stun: f32,
    pub haste: f32,
    pub ghost: f32,
    pub heavy: f32,
    pub big: f32,
    pub anchor: f32,
    pub burn: f32,
    pub chill: f32,
    pub might: f32,
    pub plates: u8,
    /// Dashes still to come by themselves.
    pub rush: u8,
    pub leap: f32,
    /// Seconds its lock still rusts.
    pub rust: f32,
    /// Blows in a row, and how long until that is forgotten.
    pub combo: u8,
    pub combo_left: f32,
    /// Since somebody last touched it.
    pub calm: f32,
    /// The special goes off again in so many seconds.
    encore: f32,
    pub ripped: bool,
    pub risen: bool,
    pub end: Option<End>,
    pub ended: f32,
    pub tally: Tally,
    cool: Vec<f32>,
    /// Until another plain touch counts.
    touch: f32,
    dodged: f32,
    past: Vec<(Vec2, f32, f32)>,
    by: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gift {
    Spin,
    Charge,
    Might,
    Shield,
    Haste,
}

pub const GIFTS: [Gift; 5] = [Gift::Spin, Gift::Charge, Gift::Might, Gift::Shield, Gift::Haste];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stuff {
    Pickup(Gift),
    Fire,
    Ice,
    Mine,
    /// Where on the circle it is, radians.
    Shard(f32),
    Saw(f32),
    Well,
    Decoy,
    Wave,
    /// Strikes when its time is up.
    Echo,
    /// Lightning, soon.
    Bolt,
    Bloom,
    Turret,
    /// What a turret spits.
    Seed,
    Hedge,
    /// A ring that widens.
    Toll,
}

/// Something in the dish that is not a top.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    pub what: Stuff,
    pub owner: u8,
    pub at: Vec2,
    pub vel: Vec2,
    pub left: f32,
    pub power: f32,
    pub r: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum What {
    Rip,
    Perfect,
    Go,
    Touch,
    Smash,
    Block,
    Parry,
    Plate,
    Jump,
    Land,
    Slam,
    Wall,
    Bumper,
    Dash,
    Dodge,
    Nova,
    Bolt,
    Boom,
    Wave,
    Burst,
    Rise,
    Out,
    Stopped,
    Power,
    Trick,
    Pickup,
    Leech,
    Blink,
    Won,
    /// Time stands still for somebody.
    Stop,
    Hook,
    Toll,
    Bloom,
    /// The third blow in a row, or more: how many.
    Combo,
    /// Blown out from the middle.
    Pulse,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fx {
    pub what: What,
    /// Whose doing.
    pub who: u8,
    pub at: Vec2,
    pub to: Vec2,
    pub k: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Battle {
    /// Which of the city's dishes, and what lies in it.
    pub site: u8,
    pub arena: u8,
    pub kind: Kind,
    pub stage: Stage,
    /// Seconds of this stage, and of this round's fight.
    pub t: f32,
    pub clock: f32,
    pub round: u8,
    pub tops: Vec<Top>,
    pub things: Vec<Thing>,
    /// By team.
    pub score: [u8; 4],
    /// The last few things that happened, numbered.
    pub log: Vec<(u32, Fx)>,
    count: u32,
    /// A blow stops everything for a blink.
    pub still: f32,
    pickup: f32,
    dice: u64,
    left: f32,
    #[serde(skip)]
    kits: Vec<std::sync::Arc<Kit>>,
}

/// Seeds a pod spits each second, and how fast a ring of sound widens in m/s.
const TURRET_RATE: f32 = 1.1;
const TOLL_SPEED: f32 = 3.6;
/// Every so many floors somebody waits who does not let everybody by.
pub const BOSS_EVERY: u8 = 10;
pub fn boss(floor: u8) -> bool {
    floor > 0 && floor.is_multiple_of(BOSS_EVERY)
}

/// How much heavier each of those makes it.
const GIFT_WEIGHS: f32 = 0.42;
/// How much more spin the BIG ONE has, for up to four at once.
const GIANT_GIFT: f32 = 13.0;
/// And the first of all tops, which is faced alone.
const FIRST_GIFT: f32 = 2.6;

/// Whether this moment of a round is on the beat.
pub fn on_beat(clock: f32) -> bool {
    clock.rem_euclid(BEAT) < ON_BEAT
}
/// The way from one to the other.
fn toward(from: Vec2, to: Vec2) -> Vec2 {
    (to - from).normalize_or(Vec2::X)
}

impl Top {
    pub fn up(&self) -> bool {
        self.end.is_none()
    }
    pub fn guarding(&self) -> bool {
        self.guard > 0.0
    }
    pub fn aloft(&self) -> bool {
        self.y > ALOFT
    }
    /// 0..1 of what it began with.
    pub fn share(&self, kit: &Kit) -> f32 {
        (self.spin / (kit.spin * self.gift)).clamp(0.0, 1.0)
    }
}

impl Battle {
    pub fn new(site: u8, arena: u8, kind: Kind, players: Vec<(Who, Card, u8)>, seed: u64) -> Self {
        let tops = players
            .into_iter()
            .map(|(who, card, team)| Top {
                who, gift: match (who, kind) { (Who::Giant, Kind::Deep(_)) => FIRST_GIFT, (Who::Giant, _) => GIANT_GIFT, _ => 1.0 }, card, team, hands: Hands::default(), pos: Vec2::ZERO, vel: Vec2::ZERO, y: 0.0, vy: 0.0, spin: 100.0, lock: 0.0, charge: 0.0, wind: 100.0, dash: 0.0, way: Vec2::X, guard: 0.0, slamming: false, stun: 0.0, haste: 0.0, ghost: 0.0, heavy: 0.0, big: 0.0,
                anchor: 0.0, burn: 0.0, chill: 0.0, might: 0.0, plates: 0, rush: 0, leap: 0.0, rust: 0.0, combo: 0, combo_left: 0.0, calm: 0.0, encore: 0.0, ripped: false, risen: false, end: None, ended: 0.0, tally: Tally::default(), cool: Vec::new(), touch: 0.0, dodged: 0.0, past: Vec::new(), by: 255,
            })
            .collect();
        let mut b = Self { site, arena, kind, stage: Stage::Rip, t: 0.0, clock: 0.0, round: 0, tops, things: Vec::new(), score: [0; 4], log: Vec::new(), count: 0, still: 0.0, pickup: PICKUP_EVERY * 0.6, dice: seed | 1, left: 0.0, kits: Vec::new() };
        b.ready();
        b.line_up();
        b
    }

    /// Works out the numbers of every top again: they do not go over the wire.
    pub fn ready(&mut self) {
        self.kits = self.tops.iter().map(|t| std::sync::Arc::new(Kit::of(&t.card))).collect();
    }
    /// The same, from one that has them already.
    pub fn ready_like(&mut self, other: &Battle) {
        if self.tops.len() == other.tops.len() && other.kits.len() == self.tops.len() && self.tops.iter().zip(&other.tops).all(|(a, b)| a.card == b.card) {
            self.kits = other.kits.clone();
        } else {
            self.ready();
        }
    }

    pub fn arena(&self) -> &'static Arena {
        arena(self.arena)
    }
    pub fn kit(&self, i: usize) -> &Kit {
        &self.kits[i]
    }
    pub fn seat(&self, who: Who) -> Option<usize> {
        self.tops.iter().position(|t| t.who == who)
    }
    pub fn over(&self) -> bool {
        matches!(self.stage, Stage::Over(_)) && self.t > OVER_SECONDS
    }
    pub fn need(&self) -> u8 {
        match self.kind {
            Kind::Giant(_) | Kind::Deep(crate::doings::FIRST_FLOOR) => 1,
            Kind::Deep(floor) => if boss(floor) { NEED } else { 2 },
            _ => NEED,
        }
    }
    /// How far up the needle is, 0..1.
    pub fn needle(&self) -> f32 {
        0.5 - 0.5 * (self.t / NEEDLE * TAU).cos()
    }
    pub fn radius(&self, i: usize) -> f32 {
        let t = &self.tops[i];
        self.kits[i].radius * self.grown(i, 0.006) * if t.big > 0.0 { 1.5 } else { 1.0 } * if t.who == Who::Giant { 2.1 } else { 1.0 }
    }
    fn mass(&self, i: usize) -> f32 {
        let t = &self.tops[i];
        self.kits[i].mass * self.grown(i, 0.022) * if t.heavy > 0.0 { 3.0 } else { 1.0 } * if t.big > 0.0 { 1.4 } else { 1.0 } * (1.0 + (t.gift - 1.0) * GIFT_WEIGHS) * if t.guarding() { 2.2 } else { 1.0 }
    }
    /// What a sapling has put on by now.
    fn grown(&self, i: usize, a_second: f32) -> f32 {
        if self.kits[i].has(Twist::Sapling) { 1.0 + self.clock.min(35.0) * a_second } else { 1.0 }
    }
    /// How far the blast that destroys worlds reaches, and other blasts.
    pub fn reach(power: f32) -> f32 {
        1.0 + power * 0.035
    }

    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        (self.dice >> 40) as f32 / (1u64 << 24) as f32
    }

    fn fx(&mut self, what: What, who: usize, at: Vec2, to: Vec2, k: f32) {
        self.count += 1;
        self.log.push((self.count, Fx { what, who: who as u8, at, to, k }));
        if self.log.len() > LOG_KEPT {
            self.log.remove(0);
        }
    }

    /// Everybody at the rim, across from each other.
    fn line_up(&mut self) {
        let (n, r) = (self.tops.len(), self.arena().radius);
        self.things.clear();
        self.clock = 0.0;
        self.pickup = PICKUP_EVERY * 0.6;
        for i in 0..n {
            let at = self.place(i);
            let spin = self.kits[i].spin * self.tops[i].gift;
            let rules = self.kits[i].rules.len();
            let t = &mut self.tops[i];
            (t.pos, t.vel, t.y, t.vy) = (at * r * 0.72, Vec2::ZERO, 0.9, 0.0);
            (t.spin, t.lock, t.wind, t.dash, t.guard, t.slamming) = (spin, 0.0, 100.0, 0.0, 0.0, false);
            (t.stun, t.haste, t.ghost, t.heavy, t.big, t.anchor, t.burn, t.chill, t.might) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            (t.rust, t.combo, t.combo_left, t.calm, t.encore) = (0.0, 0, 0.0, 0.0, 0.0);
            (t.plates, t.rush, t.leap, t.ripped, t.end, t.ended, t.touch, t.dodged, t.by) = (0, 0, 0.0, false, None, 0.0, 0.0, 0.0, 255);
            t.way = -at;
            // What was charged up is worth something in the next round too.
            t.charge *= 0.5;
            t.cool = vec![0.0; rules];
            t.past.clear();
        }
    }
    /// The side of the dish that is this one's, as a direction.
    pub fn place(&self, i: usize) -> Vec2 {
        if self.tops[i].who == Who::Giant {
            return Vec2::ZERO;
        }
        let n = self.tops.iter().filter(|t| t.who != Who::Giant).count().max(1);
        let k = self.tops[..i].iter().filter(|t| t.who != Who::Giant).count();
        Vec2::from_angle(TAU * 0.25 + k as f32 / n as f32 * TAU)
    }

    // ---- Time ---------------------------------------------------------------------------------

    /// The moment somebody falls, seen slowly.
    pub fn slow(&self) -> bool {
        matches!(self.stage, Stage::Fall(..) | Stage::Over(_)) && self.t < SLOW_SECONDS
    }

    pub fn step(&mut self, dt: f32) {
        self.left += dt * if self.slow() { SLOW } else { 1.0 };
        for _ in 0..MOST_STEPS {
            if self.left < H {
                return;
            }
            self.left -= H;
            self.tick();
        }
        self.left = 0.0;
    }

    fn tick(&mut self) {
        if self.still > 0.0 {
            self.still -= H;
            return;
        }
        self.t += H;
        match self.stage {
            Stage::Rip => {
                // (A dummy keeps nobody waiting.)
                if self.kind == Kind::Practice && self.t > 0.3 {
                    self.rip(1, 0.5);
                }
                if self.t >= RIP_SECONDS {
                    for i in 0..self.tops.len() {
                        self.rip(i, 0.35);
                    }
                }
                if self.tops.iter().all(|t| t.ripped) {
                    self.begin();
                }
            }
            Stage::Fight => {
                self.clock += H;
                self.wind_dummy();
                self.fight();
                self.judge();
            }
            Stage::Fall(..) => {
                self.fight();
                if self.t > FALL_SECONDS {
                    self.round += 1;
                    (self.stage, self.t) = (Stage::Rip, 0.0);
                    self.line_up();
                }
            }
            Stage::Over(_) => self.fight(),
        }
    }

    /// The dummy gets back what it loses, so there is time to try things; only a blow that ends it
    /// ends it.
    fn wind_dummy(&mut self) {
        const BACK_EACH_SECOND: f32 = 7.0;
        if self.kind != Kind::Practice {
            return;
        }
        let full = self.kits[1].spin;
        let dummy = &mut self.tops[1];
        if dummy.up() {
            dummy.spin = (dummy.spin + BACK_EACH_SECOND * H).min(full);
        }
    }

    fn begin(&mut self) {
        (self.stage, self.t) = (Stage::Fight, 0.0);
        self.fx(What::Go, 0, Vec2::ZERO, Vec2::ZERO, 1.0);
        for i in 0..self.tops.len() {
            let perfect = self.tops[i].might > 0.0;
            self.tops[i].might = 0.0;
            self.fire(i, Trigger::Launch, None, 0);
            let own = self.score[self.tops[i].team as usize % 4];
            if self.score.iter().any(|s| *s > own) {
                self.fire(i, Trigger::Behind, None, 0);
            }
            if perfect {
                self.fire(i, Trigger::Perfect, None, 0);
            }
        }
    }

    /// Lets go of the cord with the needle this high. (Whoever plays from far away saw their own needle.)
    pub fn rip(&mut self, i: usize, k: f32) {
        let k = k.clamp(0.0, 1.0);
        if self.stage != Stage::Rip || self.tops.get(i).is_none_or(|t| t.ripped) {
            return;
        }
        let kit = self.kits[i].clone();
        let perfect = k >= 1.0 - kit.golden;
        let t = &mut self.tops[i];
        t.ripped = true;
        t.spin *= if perfect { 1.08 } else { 0.78 + 0.22 * k };
        let to = if t.hands.steer.length() > 0.3 { t.hands.steer.normalize() } else { t.way };
        t.vel = to * (1.4 + k * 1.8);
        // (Remembered until the round begins.)
        t.might = perfect as u8 as f32;
        if perfect {
            t.tally.perfects += 1;
            t.charge = (t.charge + 15.0).min(kit.full);
        }
        let at = t.pos;
        self.fx(if perfect { What::Perfect } else { What::Rip }, i, at, to, k);
    }

    /// One side is left, or none.
    fn judge(&mut self) {
        let mut sides: Vec<u8> = self.tops.iter().filter(|t| t.up()).map(|t| t.team).collect();
        sides.dedup();
        sides.sort_unstable();
        sides.dedup();
        if sides.len() > 1 {
            return;
        }
        // The last to go decides what it is worth.
        let last = self.tops.iter().filter_map(|t| t.end.map(|e| (e, t.ended))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(End::Stopped, |e| e.0);
        let Some(team) = sides.first().copied() else {
            // Both at once: nobody gets anything.
            (self.stage, self.t) = (Stage::Fall(255, 0), 0.0);
            return;
        };
        let points = last.points();
        let need = self.need();
        let score = &mut self.score[team as usize % 4];
        *score = (*score + points).min(need);
        let done = *score >= self.need();
        self.t = 0.0;
        self.stage = if done { Stage::Over(team) } else { Stage::Fall(team, points) };
        self.fx(What::Won, team as usize, Vec2::ZERO, Vec2::ZERO, points as f32);
    }
    // ---- What players do ------------------------------------------------------------------------

    pub fn press(&mut self, i: usize, press: Press) {
        if self.stage == Stage::Rip {
            if press == Press::Dash && self.t > 0.25 {
                self.rip(i, self.needle());
            }
            return;
        }
        let Some(t) = self.tops.get(i) else { return };
        if self.stage != Stage::Fight || !t.up() || t.stun > 0.0 {
            return;
        }
        let kit = self.kits[i].clone();
        match press {
            Press::Dash => {
                let cost = DASH_WIND * if kit.has(Twist::LightFeet) { 0.5 } else { 1.0 };
                if t.wind >= cost && t.dash <= 0.0 && !t.aloft() {
                    let way = if t.hands.steer.length() > 0.25 { t.hands.steer.normalize() } else { self.nearest(i).map_or(t.way, |f| toward(t.pos, self.tops[f].pos)) };
                    self.tops[i].wind -= cost;
                    self.dash(i, way);
                }
            }
            Press::Slam => {
                let cost = SLAM_WIND * if kit.has(Twist::HighJumper) { 0.5 } else { 1.0 };
                if t.wind >= cost && t.y < 0.05 {
                    let at = t.pos;
                    let t = &mut self.tops[i];
                    t.wind -= cost;
                    (t.vy, t.slamming, t.guard, t.dash) = (SLAM_UP, true, 0.0, 0.0);
                    self.fx(What::Jump, i, at, at, 1.0);
                }
            }
            Press::Power => {
                if t.charge >= kit.full - 0.01 {
                    let (at, to) = (t.pos, t.way);
                    self.tops[i].charge = 0.0;
                    self.tops[i].tally.powers += 1;
                    self.still = 0.16;
                    self.fx(What::Power, i, at, to, 1.0);
                    self.fire(i, Trigger::Power, None, 0);
                    if kit.has(Twist::Encore) {
                        self.tops[i].encore = 1.1;
                    }
                }
            }
            Press::Trick => {
                let trick = t.card.trick();
                if t.charge >= trick.cost {
                    let at = t.pos;
                    self.tops[i].charge -= trick.cost;
                    self.fx(What::Trick, i, at, at, 1.0);
                    for e in trick.does {
                        self.act(i, *e, None, 0);
                    }
                    self.fire(i, Trigger::Trick, None, 0);
                }
            }
        }
    }

    fn dash(&mut self, i: usize, way: Vec2) {
        let kit = self.kits[i].clone();
        let t = &mut self.tops[i];
        (t.dash, t.way, t.guard) = (DASH_SECONDS, way, -GUARD_REST * 0.5);
        t.vel = way * DASH_SPEED * (kit.push / 6.2).clamp(0.85, 1.35) * if t.chill > 0.0 { 0.75 } else { 1.0 } * if t.who == Who::Giant { 0.75 } else { 1.0 };
        let at = t.pos;
        self.fx(What::Dash, i, at, way, 1.0);
        self.fire(i, Trigger::Dash, None, 0);
    }

    /// The nearest of the others, a false one included only for aim.
    pub fn nearest(&self, i: usize) -> Option<usize> {
        let me = &self.tops[i];
        (0..self.tops.len()).filter(|j| *j != i && self.tops[*j].up() && self.tops[*j].team != me.team).min_by(|a, b| self.tops[*a].pos.distance_squared(me.pos).total_cmp(&self.tops[*b].pos.distance_squared(me.pos)))
    }

    // ---- What parts do ----------------------------------------------------------------------------

    fn fire(&mut self, i: usize, on: Trigger, foe: Option<usize>, deep: u8) {
        if deep >= DEEPEST {
            return;
        }
        let kit = self.kits[i].clone();
        for (n, rule) in kit.rules.iter().enumerate().filter(|(_, r)| r.on == on) {
            let ready = self.tops[i].cool.get(n).is_none_or(|c| *c <= 0.0);
            if ready && (self.tops[i].up() || on == Trigger::Low) {
                if let Some(c) = self.tops[i].cool.get_mut(n) {
                    *c = if on == Trigger::Low { f32::INFINITY } else { rule.wait };
                }
                self.act(i, rule.then, foe, deep + 1);
            }
        }
    }

    fn act(&mut self, i: usize, effect: Effect, foe: Option<usize>, deep: u8) {
        let effect = match effect {
            Effect::Fire(n) if self.kits[i].has(Twist::Arsonist) => Effect::Fire(n * 1.5),
            Effect::Burn(s) if self.kits[i].has(Twist::Arsonist) => Effect::Burn(s * 1.5),
            other => other,
        };
        let foe = foe.filter(|f| self.tops[*f].up()).or_else(|| self.nearest(i));
        let (at, way, r) = (self.tops[i].pos, self.tops[i].way, self.radius(i));
        let kit = self.kits[i].clone();
        let full = kit.spin * self.tops[i].gift;
        // (A giant's hands are too large for gardening.)
        let lasts = if kit.has(Twist::Gardener) { 2.0 } else { 1.0 };
        let thing = |what, left: f32, power: f32, r: f32| Thing { what, owner: i as u8, at, vel: Vec2::ZERO, left, power, r };
        let t = &mut self.tops[i];
        match effect {
            Effect::Spin(n) => t.spin = (t.spin + n).min(full * 1.1),
            Effect::Charge(n) => t.charge = (t.charge + n).min(kit.full),
            Effect::Bloom(n) => {
                // (Never where it already is: one has to fetch it.)
                let turn = Vec2::from_angle(self.roll() * TAU) * (0.7 + self.roll() * 0.5);
                let at = (at + turn).clamp_length_max(self.arena().radius * 0.75);
                self.fx(What::Bloom, i, at, at, n);
                self.throw(Thing { at, ..thing(Stuff::Bloom, 8.0 * lasts, n, 0.26) });
            }
            Effect::Turret(n) => {
                self.fx(What::Bloom, i, at, at, n);
                self.throw(Thing { at: at - way * (r + 0.1), ..thing(Stuff::Turret, 6.5 * lasts, n, 0.2) });
            }
            Effect::Hedge(s) => self.throw(Thing { at: at - way * (r + 0.35), ..thing(Stuff::Hedge, s * lasts, 0.0, 0.3) }),
            Effect::Stop(s) => {
                let foes: Vec<usize> = (0..self.tops.len()).filter(|f| self.foes(i, *f)).collect();
                for f in foes {
                    let k = if self.tops[f].who == Who::Giant { 0.35 } else { 1.0 };
                    let t = &mut self.tops[f];
                    if t.stun <= 0.0 {
                        (t.stun, t.vel, t.dash, t.rush) = (s * k, Vec2::ZERO, 0.0, 0);
                        let to = t.pos;
                        self.fx(What::Stop, i, at, to, s);
                    }
                }
            }
            Effect::Hook(n) => {
                if let Some(f) = foe && self.tops[f].ghost <= 0.0 {
                    let to = self.tops[f].pos;
                    self.fx(What::Hook, i, at, to, n);
                    let k = if self.tops[f].who == Who::Giant { 0.2 } else { 1.0 };
                    self.tops[f].vel = (at - to).clamp_length_max(2.2) * 2.6 * k;
                    self.tops[f].dash = 0.0;
                    self.hurt(i, f, n, 0.3, false, deep);
                }
            }
            Effect::Toll(n) => {
                self.fx(What::Toll, i, at, at, n);
                self.throw(thing(Stuff::Toll, 0.75, n, 0.3));
            }
            Effect::Rust(s) => if let Some(f) = foe { self.tops[f].rust = self.tops[f].rust.max(s) },
            Effect::Tax(n) => if let Some(f) = foe { self.tops[f].wind = (self.tops[f].wind - n).max(0.0) },
            Effect::Drain(n) => {
                if let Some(f) = foe {
                    let n = n.min(self.tops[f].charge);
                    self.tops[f].charge -= n;
                    self.tops[i].charge = (self.tops[i].charge + n * 0.5).min(kit.full);
                }
            }
            Effect::Gamble(n) => {
                let k = (self.roll() * 6.0) as usize;
                let what = [Effect::Spin(n), Effect::Charge(n * 3.0), Effect::Might(n * 7.0), Effect::Shield(1.0), Effect::Nova(n * 1.3), Effect::Haste(n * 0.4)][k % 6];
                self.act(i, what, foe, deep + 1);
            }
            Effect::Wind(n) => t.wind = (t.wind + n).min(100.0),
            Effect::Mend(n) => t.lock = (t.lock - n).max(0.0),
            Effect::Shield(n) => t.plates = (t.plates + n.round() as u8).min(5),
            Effect::Might(n) => t.might = (t.might + n / 100.0).min(2.5),
            Effect::Haste(s) => t.haste = t.haste.max(s),
            Effect::Ghost(s) => t.ghost = t.ghost.max(s),
            Effect::Heavy(s) => t.heavy = t.heavy.max(s),
            Effect::Big(s) => t.big = t.big.max(s),
            Effect::Anchor(s) => t.anchor = t.anchor.max(s),
            Effect::Purge => (t.burn, t.chill, t.stun) = (0.0, 0.0, 0.0),
            Effect::Nova(n) => {
                self.fx(What::Nova, i, at, at, n);
                self.blast(i, at, n, Battle::reach(n) + r, deep);
            }
            Effect::Bolt(n) => {
                if let Some(f) = foe {
                    self.bolt(i, f, n, deep);
                }
            }
            Effect::Storm(n) => {
                for k in 0..n.round() as usize {
                    self.throw(thing(Stuff::Bolt, 0.25 + k as f32 * 0.38, 8.5, 0.1));
                }
            }
            Effect::Fire(n) => self.throw(thing(Stuff::Fire, 5.0, n, 0.42)),
            Effect::Ice(s) => self.throw(thing(Stuff::Ice, s, 0.0, 0.8)),
            Effect::Mine(n) => self.throw(Thing { at: at - way * (r + 0.1), ..thing(Stuff::Mine, 14.0, n, 0.16) }),
            Effect::Shards(n) => {
                let had = self.things.iter().filter(|x| matches!(x.what, Stuff::Shard(_)) && x.owner == i as u8).count();
                for k in 0..(n.round() as usize).min(8usize.saturating_sub(had)) {
                    self.throw(thing(Stuff::Shard((had + k) as f32 * TAU * 0.382), 14.0, 6.0, 0.12));
                }
            }
            Effect::Saw(n) => {
                let start = at.to_angle();
                self.throw(thing(Stuff::Saw(start), 4.5, n, 0.2));
            }
            Effect::Well(s) => self.throw(thing(Stuff::Well, s, 5.5, 2.4)),
            Effect::Decoy(s) => {
                let turn = Vec2::from_angle(self.roll() * TAU);
                self.throw(Thing { vel: turn * 1.6, ..thing(Stuff::Decoy, s, 9.0, 0.32) });
            }
            Effect::Wave(n) => self.throw(Thing { at: at + way * r, vel: way * 6.0, ..thing(Stuff::Wave, 0.9, n, 0.34) }),
            Effect::Burn(s) => if let Some(f) = foe { self.tops[f].burn = self.tops[f].burn.max(s) },
            Effect::Chill(s) => if let Some(f) = foe { self.tops[f].chill = self.tops[f].chill.max(s) },
            Effect::Stun(s) => {
                if let Some(f) = foe {
                    // (No daze can be stretched for ever, and a giant shrugs most of it off.)
                    let k = if self.tops[f].who == Who::Giant { 0.4 } else { 1.0 };
                    let t = &mut self.tops[f];
                    if t.stun <= 0.0 && t.ghost <= 0.0 {
                        t.stun = s * k;
                    }
                }
            }
            Effect::Leech(n) => {
                if let Some(f) = foe {
                    let n = n.min(self.tops[f].spin);
                    self.tops[f].spin -= n;
                    self.tops[f].by = i as u8;
                    self.tops[i].spin = (self.tops[i].spin + n * 0.8).min(full * 1.1);
                    let to = self.tops[f].pos;
                    self.fx(What::Leech, i, to, at, n);
                }
            }
            Effect::Echo(n) => {
                let at = foe.map_or(at, |f| self.tops[f].pos);
                self.throw(Thing { at, ..thing(Stuff::Echo, 0.45, n, 0.75) });
            }
            Effect::Rattle(n) => {
                if let Some(f) = foe {
                    self.tops[f].lock += n / self.kits[f].guard * if kit.has(Twist::Locksmith) { 1.33 } else { 1.0 };
                    self.check(f, i);
                }
            }
            Effect::Blink => {
                if let Some(f) = foe {
                    let (to, back) = (self.tops[f].pos, toward(self.tops[i].pos, self.tops[f].pos));
                    let far = self.radius(f) + r + 0.25;
                    let mut spot = to + back * far;
                    if spot.length() > self.arena().radius * 0.8 {
                        spot = to - back * far;
                    }
                    let t = &mut self.tops[i];
                    (t.pos, t.way, t.vel) = (spot, toward(spot, to), Vec2::ZERO);
                    t.ghost = t.ghost.max(0.12);
                    self.fx(What::Blink, i, at, spot, 1.0);
                }
            }
            Effect::Rush(n) => t.rush = (t.rush + n.round() as u8).min(6),
            Effect::Leap(n) => {
                (t.vy, t.leap, t.slamming, t.dash) = (SLAM_UP * 1.35, n, true, 0.0);
                t.ghost = t.ghost.max(0.3);
                self.fx(What::Jump, i, at, at, 2.0);
            }
            Effect::Rewind => {
                if let Some((pos, spin, lock)) = t.past.first().copied() {
                    (t.pos, t.vel) = (pos, Vec2::ZERO);
                    (t.spin, t.lock) = (t.spin.max(spin), t.lock.min(lock));
                    self.fx(What::Blink, i, at, pos, 1.0);
                }
            }
            Effect::Swap => {
                if let Some(f) = foe {
                    let to = self.tops[f].pos;
                    (self.tops[i].pos, self.tops[f].pos) = (to, at);
                    self.fx(What::Blink, i, at, to, 1.0);
                }
            }
        }
    }

    fn throw(&mut self, thing: Thing) {
        const MOST: usize = 60;
        if self.things.len() < MOST {
            self.things.push(thing);
        }
    }

    fn bolt(&mut self, i: usize, f: usize, n: f32, deep: u8) {
        let (from, to) = (self.tops[i].pos, self.tops[f].pos);
        let n = if self.kits[i].has(Twist::Stormcaller) { n * 1.5 } else { n };
        self.fx(What::Bolt, i, from, to, n);
        self.hurt(i, f, n, 0.3, false, deep);
    }

    fn blast(&mut self, i: usize, at: Vec2, power: f32, reach: f32, deep: u8) {
        for f in 0..self.tops.len() {
            let far = self.tops[f].pos.distance(at);
            if self.foes(i, f) && far < reach + self.radius(f) && self.tops[f].y < 1.0 {
                let near = 1.0 - 0.5 * far / reach;
                self.hurt(i, f, power * near, 0.4, false, deep);
                self.push(f, toward(at, self.tops[f].pos), power * 0.16 * near);
            }
        }
    }

    fn foes(&self, i: usize, f: usize) -> bool {
        i != f && self.tops[f].up() && self.tops[i].team != self.tops[f].team && self.tops[f].ghost <= 0.0
    }

    fn push(&mut self, f: usize, way: Vec2, speed: f32) {
        let k = speed / self.mass(f);
        self.tops[f].vel += way * k;
    }

    /// Damage from one to another. `hard`: it can burst what it strikes. Gives back what got through.
    fn hurt(&mut self, i: usize, f: usize, base: f32, spin: f32, hard: bool, deep: u8) -> f32 {
        if !self.tops[f].up() || self.tops[f].ghost > 0.0 {
            return 0.0;
        }
        let (ki, kf) = (self.kits[i].clone(), self.kits[f].clone());
        let me = &self.tops[i];
        let mut n = base * ki.attack;
        if ki.has(Twist::Berserk) {
            n *= 1.0 + 0.6 * (1.0 - me.share(&ki));
        }
        if ki.has(Twist::SlowBurner) {
            n *= 1.0 + (self.clock * 0.014).min(0.55);
        }
        if ki.has(Twist::Glass) { n *= 1.33 }
        if kf.has(Twist::Glass) { n *= 1.33 }
        if me.who == Who::Giant { n *= 1.35 }
        if ki.has(Twist::Metronome) && on_beat(self.clock) { n *= 1.5 }
        if ki.has(Twist::Executioner) && self.tops[f].share(&kf) < 0.4 { n *= 1.5 }
        if ki.has(Twist::Opportunist) && self.tops[f].stun > 0.0 { n *= 1.5 }
        n /= kf.guard;
        if self.tops[f].guarding() {
            n *= if ki.has(Twist::Piercing) { 0.62 } else { 0.28 };
        }
        if self.tops[f].plates > 0 && base > TOUCH * 2.0 {
            self.tops[f].plates -= 1;
            let at = self.tops[f].pos;
            self.fx(What::Plate, f, at, at, 1.0);
            if deep < DEEPEST {
                self.fire(f, Trigger::Plate, Some(i), deep + 1);
            }
            return 0.0;
        }
        let t = &mut self.tops[f];
        t.spin -= n * (INTO_SPIN * 0.6 + spin);
        t.calm = 0.0;
        t.lock = (t.lock + n * if hard { 1.0 } else { 0.55 } * if ki.has(Twist::Locksmith) { 1.33 } else { 1.0 }).min(if hard { 200.0 } else { 99.0 });
        t.by = i as u8;
        if ki.has(Twist::Vampire) {
            let full = ki.spin * self.tops[i].gift;
            self.tops[i].spin = (self.tops[i].spin + n * 0.2).min(full);
        }
        if hard {
            self.check(f, i);
        }
        if deep < DEEPEST && base > TOUCH * 2.0 {
            self.fire(f, Trigger::Hurt, Some(i), deep + 1);
        }
        n
    }

    /// Has its lock gone?
    fn check(&mut self, f: usize, by: usize) {
        if self.tops[f].lock < 100.0 || !self.tops[f].up() {
            return;
        }
        let at = self.tops[f].pos;
        // (What a giant is held together by cannot be broken.)
        if self.tops[f].who == Who::Giant {
            self.tops[f].lock = 40.0;
            self.tops[f].stun = 1.6;
            self.tops[f].spin -= 26.0;
            self.fx(What::Boom, by, at, at, 20.0);
            return;
        }
        if self.kits[f].has(Twist::Phoenix) && !self.tops[f].risen {
            let spin = self.kits[f].spin * 0.4;
            let t = &mut self.tops[f];
            (t.risen, t.lock, t.ghost) = (true, 0.0, 1.5);
            t.spin = t.spin.max(spin);
            self.fx(What::Rise, f, at, at, 1.0);
            return;
        }
        self.finish(f, End::Burst);
        self.tops[by].tally.bursts += 1;
    }

    fn finish(&mut self, f: usize, end: End) {
        if !self.tops[f].up() || !matches!(self.stage, Stage::Fight) {
            return;
        }
        let clock = self.clock;
        let t = &mut self.tops[f];
        (t.end, t.ended) = (Some(end), clock);
        let (at, way, by) = (t.pos, t.vel, t.by as usize);
        if end == End::Out && by < self.tops.len() && by != f {
            self.tops[by].tally.outs += 1;
        }
        self.still = if end == End::Stopped { 0.08 } else { 0.24 };
        self.fx(match end { End::Stopped => What::Stopped, End::Out => What::Out, End::Burst => What::Burst }, f, at, way, 1.0);
        self.things.retain(|x| x.owner != f as u8 || matches!(x.what, Stuff::Pickup(_)));
    }

    // ---- One step -----------------------------------------------------------------------------------

    fn fight(&mut self) {
        let live = self.stage == Stage::Fight;
        for i in 0..self.tops.len() {
            if self.tops[i].up() {
                self.drive(i, live);
            }
        }
        for i in 0..self.tops.len() {
            for f in i + 1..self.tops.len() {
                self.meet(i, f);
            }
        }
        self.run_things(live);
        for i in 0..self.tops.len() {
            if self.tops[i].up() {
                self.bounds(i);
            }
        }
        if !live {
            return;
        }
        self.pickup -= H;
        if self.pickup <= 0.0 {
            self.pickup = PICKUP_EVERY;
            if self.things.iter().filter(|t| matches!(t.what, Stuff::Pickup(_))).count() < PICKUPS {
                let gift = GIFTS[(self.roll() * GIFTS.len() as f32) as usize % GIFTS.len()];
                let a = self.arena();
                let far = (a.rest + (self.roll() - 0.3) * 1.6).clamp(0.9, a.radius * 0.72);
                let at = Vec2::from_angle(self.roll() * TAU) * far;
                self.throw(Thing { what: Stuff::Pickup(gift), owner: 255, at, vel: Vec2::ZERO, left: 12.0, power: 1.0, r: 0.22 });
            }
        }
        for i in 0..self.tops.len() {
            if self.tops[i].up() && self.tops[i].spin <= 0.0 {
                self.finish(i, End::Stopped);
            }
        }
    }

    fn drive(&mut self, i: usize, live: bool) {
        let kit = self.kits[i].clone();
        let a = self.arena();
        let share = self.tops[i].share(&kit);
        let lean = a.lean(self.clock);
        let magnet = kit.has(Twist::Magnet).then(|| self.nearest(i)).flatten().map(|f| toward(self.tops[i].pos, self.tops[f].pos));
        let mut icy = a.features.iter().any(|f| matches!(f, Feature::Ice { r } if self.tops[i].pos.length() < *r));
        icy |= self.things.iter().any(|t| t.what == Stuff::Ice && t.at.distance(self.tops[i].pos) < t.r);
        let clock = self.clock;
        let t = &mut self.tops[i];
        for c in &mut t.cool {
            *c -= H;
        }
        t.combo_left -= H;
        if t.combo_left <= 0.0 {
            t.combo = 0;
        }
        let was_calm = t.calm;
        t.calm += H;
        let calmed = live && was_calm < CALM_SECONDS && t.calm >= CALM_SECONDS;
        if calmed {
            // (And again after as long.)
            t.calm = 0.0;
        }
        for x in [&mut t.stun, &mut t.haste, &mut t.ghost, &mut t.heavy, &mut t.big, &mut t.anchor, &mut t.chill, &mut t.touch, &mut t.dodged] {
            *x = (*x - H).max(0.0);
        }
        // The guard goes up and down.
        let able = live && t.stun <= 0.0 && t.dash <= 0.0 && !t.aloft();
        if t.hands.guard && able && t.wind > 1.0 && (t.guard > 0.0 || t.guard > -1e-3) {
            t.guard = t.guard.max(0.0) + H;
            if !kit.has(Twist::Patient) {
                t.wind = (t.wind - GUARD_WIND * H).max(0.0);
            }
        } else if t.guard > 0.0 {
            t.guard = -GUARD_REST;
        } else {
            t.guard = (t.guard + H).min(0.0);
        }
        if t.guard <= 0.0 && t.dash <= 0.0 {
            t.wind = (t.wind + kit.breath * H).min(100.0);
        }
        // Moving.
        let ice_born = kit.has(Twist::IceBorn);
        if t.dash > 0.0 {
            t.dash -= H;
            if t.dash <= 0.0 {
                t.vel *= 0.55;
            }
        } else {
            let mut push = kit.push * (0.6 + 0.4 * share);
            if t.haste > 0.0 { push *= 1.45 }
            if t.chill > 0.0 { push *= if ice_born { 1.2 } else { 0.5 } }
            if icy && ice_born { push *= 1.35 }
            if t.guarding() { push *= 0.25 }
            if t.stun > 0.0 || !live { push = 0.0 }
            let steer = t.hands.steer.clamp_length_max(1.0);
            let drag = if icy && !ice_born { kit.drag * 0.35 } else if t.guarding() { kit.drag * 2.5 } else { kit.drag };
            if icy && !ice_born { push *= 0.55 }
            t.vel += steer * push * H;
            t.vel *= 1.0 - drag * H;
            // A top never runs quite straight.
            let turn = if kit.has(Twist::LeftSpin) { -1.0 } else { 1.0 };
            t.vel = Vec2::from_angle(turn * 0.30 * H).rotate(t.vel);
            if let Some(m) = magnet { t.vel += m * 1.6 * H }
            if t.y < 0.05 && t.anchor <= 0.0 { t.vel += lean * H }
        }
        if t.y < 0.05 {
            // Down to the lowest circle.
            let r = t.pos.length();
            t.vel -= t.pos.normalize_or_zero() * (r - a.rest) * a.pull * H;
        }
        if t.vel.length() > 0.4 && t.hands.steer.length() > 0.2 {
            t.way = t.hands.steer.normalize();
        }
        // Up and down.
        let mut landed = false;
        if t.y > 0.0 || t.vy > 0.0 {
            t.vy -= GRAVITY * H * if t.slamming && t.vy < 0.0 { 1.7 } else { 1.0 };
            t.y += t.vy * H;
            if t.y <= 0.0 {
                landed = true;
                (t.y, t.vy) = (0.0, 0.0);
            }
        }
        t.pos += t.vel * H;
        if t.leap > 0.0 && t.aloft()
            && let Some(f) = self.nearest(i) {
                let to = self.tops[f].pos;
                let t = &mut self.tops[i];
                t.vel = (to - t.pos) * 5.0;
            }
        let t = &mut self.tops[i];
        if live {
            // Tiring.
            let calm = if kit.has(Twist::Perpetual) && share > 0.5 { 0.45 } else { 1.0 };
            let late = 1.0 + ((clock - LATE) * 0.06).max(0.0);
            t.spin -= kit.decay * calm * late * H * if t.who == Who::Giant { 0.8 } else { 1.0 };
            t.lock = (t.lock - if kit.has(Twist::Evergreen) { 3.5 } else { 1.0 } * H).max(0.0);
            if t.rust > 0.0 {
                t.rust -= H;
                t.lock = (t.lock + 5.0 * H / kit.guard).min(99.0);
            }
            let was_full = t.charge >= kit.full - 0.01;
            t.charge = (t.charge + 1.6 * H * if kit.has(Twist::QuickCharge) { 2.5 } else { 1.0 }).min(kit.full);
            let filled = !was_full && t.charge >= kit.full - 0.01;
            let encore = t.encore > 0.0 && t.encore <= H;
            t.encore -= H;
            if t.burn > 0.0 {
                t.burn -= H;
                t.spin += if kit.has(Twist::FireEater) { 2.0 } else { -3.2 } * H;
            }
            // Where it was.
            if ((clock - H) / PAST_EVERY) as u32 != (clock / PAST_EVERY) as u32 {
                t.past.push((t.pos, t.spin, t.lock));
                if t.past.len() > PAST_KEPT {
                    t.past.remove(0);
                }
            }
            for (n, r) in kit.rules.iter().enumerate() {
                if let Trigger::Every(s) = r.on
                    && ((clock - H) / s) as u32 != (clock / s) as u32
                    && self.tops[i].cool.get(n).is_some()
                {
                    self.act(i, r.then, None, 1);
                }
            }
            if filled {
                self.fire(i, Trigger::Full, None, 0);
            }
            if calmed {
                self.fire(i, Trigger::Calm, None, 0);
            }
            if encore {
                let at = self.tops[i].pos;
                self.fx(What::Power, i, at, at, 0.5);
                for r in kit.rules.iter().filter(|r| r.on == Trigger::Power) {
                    self.act(i, r.then.times(0.5), None, 1);
                }
            }
            if self.tops[i].share(&kit) < LOW {
                self.fire(i, Trigger::Low, None, 0);
            }
            if self.tops[i].rush > 0 && self.tops[i].dash <= 0.0 && self.tops[i].stun <= 0.0 && !self.tops[i].aloft() && self.tops[i].touch <= 0.0 {
                self.tops[i].rush -= 1;
                self.tops[i].touch = 0.12;
                if let Some(f) = self.nearest(i) {
                    let way = toward(self.tops[i].pos, self.tops[f].pos);
                    self.dash(i, way);
                }
            }
        }
        if landed && live {
            self.land(i);
        }
    }

    fn land(&mut self, i: usize) {
        let kit = self.kits[i].clone();
        let t = &mut self.tops[i];
        let (at, leap, slamming) = (t.pos, std::mem::take(&mut t.leap), std::mem::take(&mut t.slamming));
        if !slamming {
            self.fx(What::Land, i, at, at, 0.4);
            return;
        }
        let power = if leap > 0.0 { leap } else { SLAM };
        let reach = self.radius(i) + SLAM_REACH * if kit.has(Twist::HighJumper) { 1.5 } else { 1.0 } * if leap > 0.0 { 1.5 } else { 1.0 };
        let mut struck = None;
        for f in 0..self.tops.len() {
            if !self.foes(i, f) || self.tops[f].y > ALOFT || self.tops[f].pos.distance(at) > reach + self.radius(f) {
                continue;
            }
            // Straight through a guard, and worse for it.
            let broken = self.tops[f].guarding();
            if broken {
                (self.tops[f].guard, self.tops[f].stun) = (-1.2, 0.75);
            }
            let k = if broken { 1.35 } else { 1.0 } * (1.0 + self.tops[i].might);
            self.hurt(i, f, power * k, 0.25, true, 0);
            self.push(f, toward(at, self.tops[f].pos), 2.8);
            struck = Some(f);
            self.fx(What::Slam, i, self.tops[f].pos, at, if broken { 1.5 } else { 1.0 });
        }
        match struck {
            Some(f) => {
                self.still = 0.09;
                let t = &mut self.tops[i];
                t.might = 0.0;
                t.tally.slams += 1;
                t.charge = (t.charge + 14.0).min(kit.full);
                self.row(i, f, at);
                self.fire(i, Trigger::Slam, Some(f), 0);
            }
            None => {
                // Open for a moment.
                self.tops[i].stun = self.tops[i].stun.max(0.28);
                self.fx(What::Land, i, at, at, 1.0);
            }
        }
    }

    /// One more blow in a row.
    fn row(&mut self, i: usize, f: usize, at: Vec2) {
        let t = &mut self.tops[i];
        (t.combo, t.combo_left) = (t.combo.saturating_add(1), COMBO_SECONDS);
        let n = t.combo;
        t.tally.combo = t.tally.combo.max(n as u16);
        // (Whoever is struck loses count.)
        self.tops[f].combo = 0;
        if n >= 2 {
            self.fx(What::Combo, i, at, at, n as f32);
        }
        if n >= 3 && n.is_multiple_of(3) {
            self.fire(i, Trigger::Combo, Some(f), 0);
        }
    }

    /// Two tops and whatever happens between them.
    fn meet(&mut self, i: usize, f: usize) {
        let (a, b) = (&self.tops[i], &self.tops[f]);
        if !a.up() || !b.up() || (a.y - b.y).abs() > ALOFT {
            return;
        }
        let (gap, touch) = (b.pos - a.pos, self.radius(i) + self.radius(f));
        let far = gap.length();
        let friends = a.team == b.team;
        // A dash that only just missed is worth something to whoever got out of its way.
        for (x, y) in [(i, f), (f, i)] {
            let (d, o) = (&self.tops[x], &self.tops[y]);
            if !friends && d.dash > 0.0 && d.dash < DASH_SECONDS * 0.5 && o.dodged <= 0.0 && (o.ghost > 0.0 || far > touch && far < touch + 0.30) && o.dash + o.vel.length() > 1.2 && (o.pos - d.pos).dot(d.vel) < 0.0 {
                self.tops[y].dodged = 0.6;
                self.tops[y].tally.dodges += 1;
                self.tops[y].charge = (self.tops[y].charge + 8.0).min(self.kits[y].full);
                let at = self.tops[y].pos;
                self.fx(What::Dodge, y, at, at, 1.0);
                self.fire(y, Trigger::Dodge, Some(x), 0);
            }
        }
        let (a, b) = (&self.tops[i], &self.tops[f]);
        if far >= touch || a.ghost > 0.0 || b.ghost > 0.0 {
            return;
        }
        let n = gap.normalize_or(Vec2::X);
        let (ma, mb) = (self.mass(i), self.mass(f));
        // Apart first.
        let into = touch - far;
        self.tops[i].pos -= n * into * mb / (ma + mb);
        self.tops[f].pos += n * into * ma / (ma + mb);
        let closing = (self.tops[i].vel - self.tops[f].vel).dot(n);
        if closing <= 0.0 {
            return;
        }
        let (di, df) = (self.tops[i].dash > 0.0 && self.tops[i].vel.dot(n) > 1.0, self.tops[f].dash > 0.0 && self.tops[f].vel.dot(n) < -1.0);
        // (Of a dash most goes into the blow, not into the throw.)
        let bounce = closing * if di || df { 0.85 } else { 1.7 } / (1.0 / ma + 1.0 / mb);
        self.tops[i].vel -= n * bounce / ma;
        self.tops[f].vel += n * bounce / mb;
        // Two spins grinding on each other throw sideways too.
        let side = n.perp() * 0.35 * closing.min(3.0);
        self.tops[i].vel -= side / ma;
        self.tops[f].vel += side / mb;
        let at = self.tops[i].pos + n * self.radius(i);
        if friends {
            return;
        }
        if di || df {
            if di { self.smash(i, f, n, at, df) }
            if df && self.tops[i].up() { self.smash(f, i, -n, at, di) }
            return;
        }
        if self.tops[i].touch > 0.0 && self.tops[f].touch > 0.0 {
            return;
        }
        (self.tops[i].touch, self.tops[f].touch) = (0.22, 0.22);
        let k = (0.5 + closing * 0.35).min(1.8);
        self.hurt(i, f, TOUCH * k, 0.5, false, DEEPEST);
        self.hurt(f, i, TOUCH * k, 0.5, false, DEEPEST);
        self.fx(What::Touch, i, at, n, k);
        for (x, y) in [(i, f), (f, i)] {
            self.tops[x].charge = (self.tops[x].charge + 2.0).min(self.kits[x].full);
            if self.kits[x].has(Twist::LeftSpin) != self.kits[y].has(Twist::LeftSpin) && self.kits[x].has(Twist::LeftSpin) {
                self.act(x, Effect::Leech(1.2), Some(y), DEEPEST);
            }
            // (The faster one counts as the one who touched.)
            if self.tops[x].vel.length() * 1.15 >= self.tops[y].vel.length() {
                self.fire(x, Trigger::Hit, Some(y), 0);
            }
        }
    }

    /// A dash from one lands on another.
    fn smash(&mut self, i: usize, f: usize, n: Vec2, at: Vec2, both: bool) {
        self.tops[i].dash = 0.0;
        self.tops[i].touch = 0.2;
        let (ki, kf) = (self.kits[i].clone(), self.kits[f].clone());
        let guard = self.tops[f].guard;
        if guard > 0.0 && guard < kf.parry {
            // Turned back.
            let t = &mut self.tops[f];
            (t.wind, t.charge) = ((t.wind + 25.0).min(100.0), (t.charge + 22.0).min(kf.full));
            t.tally.parries += 1;
            let k = if self.tops[i].who == Who::Giant { 0.45 } else { 1.0 };
            let t = &mut self.tops[i];
            (t.stun, t.might, t.rush) = (0.85 * k, 0.0, 0);
            t.vel = -n * 2.6 * k;
            self.still = 0.13;
            self.fx(What::Parry, f, at, -n, 1.0);
            self.hurt(f, i, SMASH * 0.55, 0.3, false, 1);
            self.fire(f, Trigger::Parry, Some(i), 0);
            return;
        }
        let blocked = guard > 0.0;
        let k = (1.0 + self.tops[i].might) * if both { 0.6 } else { 1.0 } * if self.tops[f].stun > 0.0 { 1.3 } else { 1.0 };
        self.tops[i].might = 0.0;
        let went = self.hurt(i, f, SMASH * k, 0.25, !blocked, 0);
        // The attacker is thrown back a little, the other a lot, the more the looser it is.
        let loose = 0.5 + self.tops[f].lock * 0.012;
        self.push(f, n, if blocked { 0.9 } else { 2.7 * loose * k.min(1.6) * ki.attack.sqrt() * if ki.has(Twist::Bulldozer) { 1.5 } else { 1.0 } });
        self.tops[i].vel = self.tops[i].vel * 0.3 - n * if blocked { 1.6 } else { 0.7 };
        if blocked {
            self.tops[f].wind = (self.tops[f].wind - 14.0).max(0.0);
            self.fx(What::Block, f, at, n, 1.0);
            if kf.has(Twist::Thorns) {
                self.hurt(f, i, SMASH * 0.5, 0.4, false, 1);
            }
            self.fire(f, Trigger::Guard, Some(i), 0);
            return;
        }
        self.still = self.still.max(0.05 + 0.03 * k + 0.02 * self.tops[i].combo.min(4) as f32);
        self.tops[i].tally.smashes += 1;
        self.row(i, f, at);
        self.tops[i].charge = (self.tops[i].charge + 9.0).min(ki.full);
        self.tops[f].charge = (self.tops[f].charge + 5.0).min(kf.full);
        self.fx(What::Smash, i, at, n, k * (0.7 + went * 0.02));
        self.fire(i, Trigger::Smash, Some(f), 0);
    }

    fn run_things(&mut self, live: bool) {
        let a = self.arena();
        let mut n = 0;
        while n < self.things.len() {
            let mut t = self.things[n];
            t.left -= H;
            let own = t.owner as usize;
            let mut gone = t.left <= 0.0;
            // (Who of those here it could do something to.)
            let touched = |b: &Self, at: Vec2, r: f32| (0..b.tops.len()).find(|f| own < b.tops.len() && b.foes(own, *f) && b.tops[*f].y < ALOFT && b.tops[*f].pos.distance(at) < r + b.radius(*f));
            match t.what {
                Stuff::Pickup(gift) => {
                    let by = (0..self.tops.len()).find(|i| self.tops[*i].up() && self.tops[*i].who != Who::Giant && self.tops[*i].y < ALOFT && self.tops[*i].pos.distance(t.at) < t.r + self.radius(*i));
                    if let Some(i) = by.filter(|_| live) {
                        gone = true;
                        let k = if self.kits[i].has(Twist::Greedy) { 2.0 } else { 1.0 };
                        self.act(i, match gift { Gift::Spin => Effect::Spin(9.0 * k), Gift::Charge => Effect::Charge(28.0 * k), Gift::Might => Effect::Might(50.0 * k), Gift::Shield => Effect::Shield(k), Gift::Haste => Effect::Haste(3.0 * k) }, None, 1);
                        self.tops[i].tally.pickups += 1;
                        self.fx(What::Pickup, i, t.at, t.at, GIFTS.iter().position(|g| *g == gift).unwrap_or(0) as f32);
                        self.fire(i, Trigger::Pickup, None, 0);
                    }
                }
                Stuff::Fire => {
                    for f in 0..self.tops.len() {
                        if live && self.tops[f].up() && self.tops[f].y < 0.1 && self.tops[f].ghost <= 0.0 && self.tops[f].pos.distance(t.at) < t.r + self.radius(f) * 0.6 {
                            if self.kits[f].has(Twist::FireEater) {
                                self.tops[f].spin += 2.0 * H;
                            } else if self.foes(own, f) {
                                self.tops[f].spin -= t.power * H;
                                self.tops[f].by = t.owner;
                            }
                        }
                    }
                }
                Stuff::Ice => {}
                Stuff::Bloom => {
                    let near = |b: &Self, f: usize| b.tops[f].up() && b.tops[f].y < ALOFT && b.tops[f].pos.distance(t.at) < t.r + b.radius(f);
                    let by = (0..self.tops.len()).find(|f| near(self, *f) && self.tops[*f].team == self.tops[own].team);
                    if let Some(i) = by.filter(|_| live) {
                        gone = true;
                        self.act(i, Effect::Spin(t.power), None, 1);
                        self.fx(What::Bloom, i, t.at, t.at, t.power);
                    } else if live && let Some(f) = (0..self.tops.len()).find(|f| near(self, *f) && self.foes(own, *f)) {
                        // (Others can only trample it.)
                        gone = true;
                        self.fx(What::Touch, f, t.at, Vec2::X, 1.0);
                    }
                }
                Stuff::Turret => {
                    let beat = (t.left * TURRET_RATE) as i32 != ((t.left + H) * TURRET_RATE) as i32;
                    if live && beat && self.tops[own].up() {
                        let to = (0..self.tops.len()).filter(|f| self.foes(own, *f)).min_by(|x, y| self.tops[*x].pos.distance(t.at).total_cmp(&self.tops[*y].pos.distance(t.at)));
                        if let Some(f) = to {
                            let way = toward(t.at, self.tops[f].pos + self.tops[f].vel * 0.2);
                            self.throw(Thing { what: Stuff::Seed, at: t.at + way * 0.2, vel: way * 4.2, left: 1.2, power: t.power, r: 0.1, owner: t.owner });
                        }
                    }
                    if live && touched(self, t.at, t.r).is_some_and(|f| self.tops[f].vel.length() > 2.2) {
                        gone = true;
                        self.fx(What::Boom, own, t.at, t.at, 1.0);
                    }
                }
                Stuff::Seed => {
                    t.at += t.vel * H;
                    gone |= t.at.length() > a.radius;
                    if let Some(f) = touched(self, t.at, t.r) {
                        gone = true;
                        self.fx(What::Touch, own, t.at, t.vel, 1.2);
                        self.hurt(own, f, t.power, 0.3, false, 1);
                        self.push(f, t.vel.normalize_or_zero(), 0.5);
                    }
                }
                Stuff::Hedge => {
                    for f in 0..self.tops.len() {
                        if self.foes(own, f) && self.tops[f].y < ALOFT && self.tops[f].pos.distance(t.at) < t.r + self.radius(f) {
                            self.bump(f, t.at, t.r, false);
                        }
                    }
                }
                Stuff::Toll => {
                    let was = t.r;
                    t.r += H * TOLL_SPEED;
                    if live {
                        for f in 0..self.tops.len() {
                            let far = self.tops[f].pos.distance(t.at);
                            if self.foes(own, f) && self.tops[f].y < ALOFT && far >= was && far < t.r {
                                let way = toward(t.at, self.tops[f].pos);
                                self.hurt(own, f, t.power, 0.45, false, 1);
                                self.push(f, way, 0.8 + t.power * 0.08);
                                self.fx(What::Touch, own, self.tops[f].pos, way, 1.5);
                            }
                        }
                    }
                }
                Stuff::Mine => {
                    if t.left < 13.4 && let Some(_) = touched(self, t.at, t.r) {
                        gone = true;
                        self.fx(What::Boom, own, t.at, t.at, t.power);
                        self.blast(own, t.at, t.power, 0.8, 1);
                    }
                }
                Stuff::Shard(at) => {
                    let at = at + H * 4.6;
                    t.what = Stuff::Shard(at);
                    t.at = self.tops[own].pos + Vec2::from_angle(at) * (self.radius(own) + 0.34);
                    if let Some(f) = touched(self, t.at, t.r) {
                        gone = true;
                        self.hurt(own, f, t.power, 0.3, false, 1);
                        self.push(f, toward(self.tops[own].pos, self.tops[f].pos), 0.8);
                        self.fx(What::Touch, own, t.at, Vec2::X, 1.4);
                    }
                }
                Stuff::Saw(at) => {
                    let at = at + H * 2.6;
                    t.what = Stuff::Saw(at);
                    t.at = Vec2::from_angle(at) * (a.radius - 0.25);
                    if let Some(f) = touched(self, t.at, t.r) {
                        gone = true;
                        self.fx(What::Boom, own, t.at, t.at, t.power);
                        self.hurt(own, f, t.power, 0.3, false, 1);
                        self.push(f, -self.tops[f].pos.normalize_or_zero(), 3.0);
                    }
                }
                Stuff::Well => {
                    for f in 0..self.tops.len() {
                        let far = self.tops[f].pos.distance(t.at);
                        if self.foes(own, f) && far < t.r && far > 0.1 {
                            let pull = toward(self.tops[f].pos, t.at) * t.power * H / self.mass(f).sqrt();
                            self.tops[f].vel += pull;
                            self.tops[f].spin -= 1.5 * H;
                        }
                    }
                }
                Stuff::Decoy => {
                    t.at += t.vel * H;
                    if t.at.length() > a.radius * 0.7 {
                        t.vel = (t.vel - t.at.normalize() * 2.0 * t.vel.dot(t.at.normalize()).max(0.0)).normalize_or(Vec2::X) * 1.6;
                    }
                    t.vel = Vec2::from_angle(H * 0.9).rotate(t.vel);
                    if let Some(f) = touched(self, t.at, t.r) {
                        gone = true;
                        self.fx(What::Boom, own, t.at, t.at, t.power);
                        self.hurt(own, f, t.power, 0.3, false, 1);
                        self.push(f, toward(t.at, self.tops[f].pos), 2.0);
                    }
                }
                Stuff::Wave => {
                    t.at += t.vel * H;
                    gone |= t.at.length() > a.radius;
                    if let Some(f) = touched(self, t.at, t.r) {
                        gone = true;
                        self.fx(What::Wave, own, t.at, t.vel, t.power);
                        self.hurt(own, f, t.power, 0.3, false, 1);
                        self.push(f, t.vel.normalize_or_zero(), t.power * 0.13);
                    }
                }
                Stuff::Echo => {
                    if gone {
                        self.fx(What::Boom, own, t.at, t.at, t.power);
                        self.blast(own, t.at, t.power, t.r, 1);
                    }
                }
                Stuff::Bolt => {
                    if gone && self.tops[own].up() && let Some(f) = self.nearest(own) {
                        self.bolt(own, f, t.power, 1);
                    }
                }
            }
            // (Something may have ended whoever this belonged to, and taken it along.)
            if n < self.things.len() && self.things[n].what_is(&t) {
                if gone {
                    self.things.remove(n);
                } else {
                    self.things[n] = t;
                    n += 1;
                }
            } else {
                n += 1;
            }
        }
    }

    /// What stands in the dish, and its rim.
    fn bounds(&mut self, i: usize) {
        let a = self.arena();
        let kit = self.kits[i].clone();
        let (clock, r) = (self.clock, self.radius(i));
        let live = self.stage == Stage::Fight;
        for feature in a.features {
            let t = &mut self.tops[i];
            let low = t.y < ALOFT;
            match *feature {
                Feature::Bumper { at, r: big } => self.bump(i, at, big, live),
                Feature::Planet { far, r: big, speed, start } => self.bump(i, planet(far, speed, start, clock), big, live),
                Feature::Rail { r: rail } => {
                    if t.y < 0.05 && (t.pos.length() - rail).abs() < 0.16 && t.dash <= 0.0 {
                        let along = t.pos.normalize_or(Vec2::X).perp() * if kit.has(Twist::LeftSpin) { -1.0 } else { 1.0 };
                        if t.vel.dot(along) > 0.4 && t.vel.dot(along) < 4.6 {
                            t.vel += along * 9.0 * H;
                            t.charge = (t.charge + 5.0 * H).min(kit.full);
                        }
                    }
                }
                Feature::Pit { r: hole } => {
                    if live && t.y < 0.05 && t.pos.length() < hole {
                        if t.anchor > 0.0 {
                            t.vel = t.pos.normalize_or(Vec2::X) * 3.0;
                        } else {
                            self.finish(i, End::Out);
                            return;
                        }
                    }
                }
                Feature::Lava { at, r: hot } => {
                    if live && low && t.pos.distance(at) < hot && t.ghost <= 0.0 {
                        t.spin += if kit.has(Twist::FireEater) { 2.5 } else { -4.5 } * H;
                    }
                }
                Feature::Spring { at, r: wide } => {
                    if live && t.y < 0.02 && t.pos.distance(at) < wide && t.vy <= 0.0 {
                        (t.vy, t.slamming, t.dash) = (SLAM_UP * 1.15, true, 0.0);
                        self.fx(What::Jump, i, at, at, 1.0);
                    }
                }
                Feature::Doors { a: one, b: two, r: wide } => {
                    for (from, to) in [(one, two), (two, one)] {
                        let t = &mut self.tops[i];
                        if low && t.pos.distance(from) < wide && t.vel.dot(from - t.pos) > 0.0 {
                            let out = t.vel.normalize_or(-to.normalize());
                            // (It comes out ahead of the door, never into it again.)
                            t.pos = to + if out.dot(to) > 0.0 { -out } else { out } * (wide + 0.02);
                            if out.dot(to) > 0.0 { t.vel = -t.vel }
                            t.way = t.vel.normalize_or(t.way);
                            self.fx(What::Blink, i, from, to, 1.0);
                            break;
                        }
                    }
                }
                Feature::Arm { long, speed } => {
                    let bar = Vec2::from_angle(clock * speed);
                    let (along, across) = (t.pos.dot(bar), t.pos.dot(bar.perp()));
                    if low && along > 0.0 && along < long && across.abs() < r + 0.06 && t.ghost <= 0.0 {
                        let side = if across >= 0.0 { 1.0 } else { -1.0 };
                        t.pos += bar.perp() * side * (r + 0.06 - across.abs());
                        let sweep = speed * along;
                        if (sweep - t.vel.dot(bar.perp())) * side > 0.0 {
                            t.vel += bar.perp() * (sweep * 1.6 + side * 0.8 - t.vel.dot(bar.perp()));
                        }
                    }
                }
                Feature::Ice { .. } | Feature::Wind { .. } | Feature::Tilt { .. } | Feature::Closing => {}
            }
        }
        // The rim.
        let t = &mut self.tops[i];
        let far = t.pos.length();
        if far + r < a.radius {
            return;
        }
        let out = t.pos / far.max(1e-3);
        let speed = t.vel.dot(out);
        let high = t.y > 0.55;
        if live && (a.open(out.to_angle(), clock) || high) {
            let lip = LIP * if kit.has(Twist::DeepRoots) { 1.7 } else { 1.0 } * if t.guarding() { 1.35 } else { 1.0 } * if t.who == Who::Giant { 3.0 } else { 1.0 };
            if t.anchor <= 0.0 && (speed > lip || high || far > a.radius) {
                if far > a.radius + r * 0.4 {
                    self.finish(i, End::Out);
                }
                return;
            }
        }
        t.pos = out * (a.radius - r);
        if speed <= 0.0 {
            return;
        }
        let rider = kit.has(Twist::RimRider);
        t.vel -= out * speed * if rider { 1.95 } else { 1.65 };
        if speed > 1.3 && t.touch <= 0.0 {
            t.touch = 0.15;
            let at = out * a.radius;
            if rider {
                t.vel *= 1.35;
            } else if live {
                t.spin -= speed * 0.35;
                t.lock = (t.lock + speed * 0.8).min(99.0);
            }
            self.fx(What::Wall, i, at, -out, speed / 4.0);
            if live {
                self.fire(i, Trigger::Rim, None, 0);
            }
        }
    }

    fn bump(&mut self, i: usize, at: Vec2, big: f32, live: bool) {
        let r = self.radius(i);
        let t = &mut self.tops[i];
        let far = t.pos.distance(at);
        if far >= r + big || t.y > 0.6 {
            return;
        }
        let n = toward(at, t.pos);
        t.pos = at + n * (r + big);
        let into = -t.vel.dot(n);
        if into > 0.0 {
            t.vel += n * (into * 1.9 + 1.2);
            t.dash = 0.0;
            if t.touch <= 0.0 && live {
                t.touch = 0.15;
                self.fx(What::Bumper, i, at + n * big, n, into / 4.0);
                self.fire(i, Trigger::Rim, None, 0);
            }
        }
    }
}

impl Thing {
    /// The same one a moment later.
    fn what_is(&self, t: &Thing) -> bool {
        std::mem::discriminant(&self.what) == std::mem::discriminant(&t.what) && self.owner == t.owner && (self.left - t.left - H).abs() < 1e-3
    }
}
