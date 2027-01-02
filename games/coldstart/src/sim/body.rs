//! Somebody: walking, tiring, freezing, learning, and getting up again.

use super::{
    bag::{Bag, CARRY, Item},
    car::Car,
    game::{Ask, Game, News, STEP},
    places::{FEET, STEP as UP},
};
use crate::data::{
    blades::{Blade, BladeKind, BladeSeed},
    cues::Cue,
    guns::{Gun, GunKind, GunSeed, Maker},
    skills::{Boost, Perk, SKILL_MOST, Skill, level_next, skill_next},
    stuff::{Heap, Rare, Stuff, heap},
    worn::{Core, Plate},
};
use glam::{Vec2, Vec3};
use oz_core::{arsenal::Resolved, model::Paint};
use serde::{Deserialize, Serialize};

pub const WALK: f32 = 5.4;
pub const RUN: f32 = 8.2;
/// How much slower one goes with a gun at the eye.
const AIMING_SLOWS: f32 = 0.4;
/// Seconds after a shot before one runs again.
const SHOT_WALKS: f32 = 0.22;
/// How much of a pace is left in a blow before it lands, and after; and how much hold the feet have.
const STRIKES_AT: (f32, f32) = (0.35, 0.55);
const STRIKE_GRIP: f32 = 6.0;
const GRIP: f32 = 13.0;
const STOPS: f32 = 16.0;
const AIR_GRIP: f32 = 2.6;
const CREEP: f32 = 2.5;
const JUMP: f32 = 6.2;
pub const GRAVITY: f32 = 15.0;
/// The share of it that is left for those who float.
const FLOATS: f32 = 0.22;
pub const EYE: f32 = 1.68;
pub(super) const EYE_LOW: f32 = 1.05;
pub const TALL: f32 = 1.78;
const TALL_LOW: f32 = 1.2;
/// On the way through a window: from where to where, how high its sill is, and which share of it is done.
#[derive(Clone, Copy, Debug)]
pub(super) struct Vault { from: Vec3, to: Vec3, sill: f32, t: f32 }
/// How near a window has to be, how far past it one comes down, how high its sill may be over the feet, and how deep it may go
/// down behind it (m); how straight one has to look at it; how long it takes (s); and how far over the sill the feet go (m).
const VAULT_REACH: f32 = 1.25;
const VAULT_PAST: f32 = 0.8;
const VAULT_LOW: f32 = 0.4;
const VAULT_HIGH: f32 = 1.5;
const VAULT_DROP: f32 = 4.5;
const VAULT_LOOKS: f32 = 0.55;
const VAULT_SECONDS: f32 = 0.55;
const VAULT_CLEARS: f32 = 0.04;
/// The shares of the way at which the feet are up on the sill, and leave it again.
const VAULT_UP: f32 = 0.4;
const VAULT_DOWN: f32 = 0.62;
/// How soon the eye is as high as the floor is on the whole; how far off that may be before it is no stair (m); how long
/// a tread is (m), and where round about the floor is felt, in treads; how wide a place that is (m); and how near feet are to
/// the land when they stand on it (m).
const SOFTENS: f32 = 13.2;
const SOFT_MOST: f32 = 0.75;
const TREAD_LONG: f32 = 0.5;
const ROUND_ABOUT: [(f32, f32); 9] = [(0.0, 0.0), (0.5, 0.0), (-0.5, 0.0), (0.0, 0.5), (0.0, -0.5), (0.25, 0.25), (-0.25, 0.25), (0.25, -0.25), (-0.25, -0.25)];
const THIN: f32 = 0.02;
const OF_LAND: f32 = 0.05;
/// How high somebody is who lies there.
const LIES_TALL: f32 = 0.6;
pub const WIDE: f32 = 0.3;
/// Half of how wide somebody is who stands about.
const SOMEBODY: f32 = 0.25;
/// Metres over or under the roof of a car within which the feet find it.
const ROOF_HOLDS: f32 = 0.35;
/// Metres somebody is in a car before they are put out on another side of it.
const DEEP: f32 = 0.1;
/// Metres somebody is put to the side at most when there is no room where they are.
const MOVES_ASIDE: f32 = 3.0;
/// How long a press is remembered.
pub const REMEMBER: f32 = 0.22;
/// A dodge, from HUSH: how long, how much of it nothing can touch, how fast it sets off and slows.
pub const DODGE: f32 = 0.42;
pub const SAFE: f32 = 0.27;
const DODGE_PACE: f32 = 12.5;
const DODGE_SLOWS: f32 = 1.3;
const DODGE_BREATH: f32 = 18.0;
const RUN_BREATH: f32 = 6.0;
const BREATH_BACK: f32 = 34.0;
const BREATH_WAITS: f32 = 0.55;
/// Seconds somebody lies there before it is over, with friends about and without.
pub const BLEED: f32 = 45.0;
/// From what speed on (m/s) somebody who jumps off something slides, how soon that is over (1/s), and from which on it
/// hurts: less for whoever rolls.
const SLIDES_FROM: f32 = 1.5;
const SLIDES_OUT: f32 = 2.6;
const JUMPS_OFF: f32 = 11.0;
/// How much of their health a spare fuse gives whoever it gets up.
const FUSE_GIVES: f32 = 0.5;
const BLEED_ALONE: f32 = 6.0;
/// What an engine that runs near by gives back.
const POWER_A_SECOND: f32 = 0.2;
/// What a whole day of being up and about takes from a charge of 100.
const CHARGE_A_SECOND: f32 = 100.0 / 1700.0;
/// Running takes so many times as much.
const RUNNING_TAKES: f32 = 2.2;
/// And the cold, out in it at night with nothing on.
const COLD_A_SECOND: f32 = 100.0 / 520.0;
/// How much faster both go for whoever stands out in the black, away from every light and every fire.
const BLACK_TAKES: (f32, f32) = (2.6, 3.0);
/// Under this much of warmth or charge it is felt, and under that it is bad; under the last of a charge nobody runs.
pub const LOW: f32 = 40.0;
pub const BAD: f32 = 15.0;
/// From here on it does one good, and by how much: one moves, strikes and gets one's breath back better for each of the two.
pub const FULL: f32 = 70.0;
const FULL_GIVES: f32 = 0.03;
/// How much worse one is at everything for each that is low, and for each that is bad; how much wider one shoots with the cold in
/// one's hands; and what being empty or frozen costs a second.
const LOW_COSTS: f32 = 0.06;
const BAD_COSTS: f32 = 0.16;
pub(super) const SHIVERS: f32 = 0.5;
const TAKES_A_SECOND: f32 = 1.5;
/// How dark it has to be for the black to get at somebody.
const BLACK_BELOW: f32 = 0.22;
/// Of comfort, what each thing in a home that makes it one is worth: seconds of it that stay, health, the share learned faster, and
/// how much better one is at everything; how much slower one gets cold and empty with it; and how many things count at most.
const COMFORT_SECONDS: f32 = 100.0;
pub const COMFORT_HEALTH: f32 = 5.0;
pub const COMFORT_LEARNS: f32 = 0.03;
const COMFORT_SPIRITS: f32 = 0.01;
const COMFORT_SPARES: f32 = 0.6;
pub const COMFORT_MOST: u8 = 10;
/// From how many on a place is a home; and what it teaches for each of them to have sat out the black in it.
pub const HOME_FROM: u8 = 3;
const SAT_OUT: f32 = 16.0;
/// What a car that runs gives back a second to those inside it: it has a heater, and a socket.
const HEATER_A_SECOND: f32 = 1.2;
const SOCKET_A_SECOND: f32 = 0.12;
const WARM_A_SECOND: f32 = 5.5;

/// What the player asks of their body, this step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// To the right, and ahead.
    pub go: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub jump: bool,
    pub run: bool,
    pub crouch: bool,
    pub fire: bool,
    pub fire_held: bool,
    pub aim: bool,
    pub melee: bool,
    pub dodge: bool,
    pub reload: bool,
    pub swap: i8,
    pub slot: Option<u8>,
    pub throw: bool,
    pub item: i8,
    pub tap: bool,
    /// The second button of what is looked at.
    pub other: bool,
    pub lamp: bool,
    pub ping: bool,
    /// Of a car: go and brake, from 0 to 1, and the horn.
    pub gas: f32,
    pub brake: f32,
    pub horn: bool,
}

/// What is in the hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hand {
    Gun(u8),
    Blade,
}

/// What the body is busy with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    Stand,
    Strike { n: u8, heavy: bool, landed: bool },
    Dodge { way: Vec2 },
    Stagger { long: f32 },
}

/// What was pressed a moment ago.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Light,
    Heavy,
    Dodge,
    Jump,
    Fire,
}

/// All that is kept of somebody from one evening to the next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Life {
    pub name: String,
    pub paint: u8,
    pub level: u8,
    pub learned: f32,
    pub points: u8,
    pub perks: Vec<Perk>,
    pub skills: Vec<(u8, f32)>,
    pub guns: [Option<Item>; 2],
    pub blade: Item,
    pub plate: Option<Item>,
    pub core: Option<Item>,
    pub hand: Hand,
    pub bag: Bag,
    pub item: Stuff,
    pub health: f32,
    pub charge: f32,
    pub warmth: f32,
    /// Seconds of having eaten well, and of music.
    pub cheer: f32,
    pub tune: f32,
    /// Pages found, and days lived through.
    pub pages: Vec<u16>,
    pub felled: u32,
    pub nights: u32,
    pub walked: f32,
    pub driven: f32,
    pub deaths: u32,
}

/// The least that perks leave of what they make less of.
const LEAST_SPARED: f32 = 0.2;
/// Share of their health somebody has who was helped up, or left the world while they were down.
pub(super) const GETS_UP_WITH: f32 = 0.35;
/// Seconds after waking in bed in which nobody comes for them, as long as they start nothing.
pub const WAKES_UNSEEN: f32 = 25.0;

impl Life {
    pub fn new(name: &str) -> Self {
        let mut bag = Bag::new();
        for h in [heap(Stuff::Light, 60), heap(Stuff::Wood, 20), heap(Stuff::Scrap, 8), heap(Stuff::Cloth, 3), heap(Stuff::Patch, 2), heap(Stuff::Tin, 2), heap(Stuff::Flare, 2), heap(Stuff::Token, 40)] {
            bag.put(h);
        }
        let gun = GunSeed { seed: 0x1a57, maker: Maker::Junction, kind: GunKind::Pistol, rare: Rare::Plain, level: 1, worked: crate::data::fits::Worked::NOT };
        Self {
            name: name.into(), paint: 0, level: 1, learned: 0.0, points: 0, perks: Vec::new(), skills: vec![(0, 0.0); Skill::ALL.len()], guns: [Some(Item::gun(gun)), None], blade: Item::Blade { seed: BladeSeed { seed: 7, kind: BladeKind::Pipe, rare: Rare::Plain, level: 1 }, wear: 0.0 },
            plate: None, core: None, hand: Hand::Gun(0), bag, item: Stuff::Patch, health: 100.0, charge: 90.0, warmth: 90.0, cheer: 0.0, tune: 0.0, pages: Vec::new(), felled: 0, nights: 0, walked: 0.0, driven: 0.0, deaths: 0,
        }
    }
    /// What can be put right about what they carry is, rather than losing all of it: numbers that are none,
    /// more rounds in a gun than go in, parts nobody ever made.
    pub fn put_right(&mut self) {
        self.bag.items.retain(|i| !matches!(i, Item::Fit { fit, .. } if !fit.is_real()));
        self.bag.items.iter_mut().chain(self.guns.iter_mut().flatten()).chain([&mut self.blade]).chain(&mut self.plate).chain(&mut self.core).for_each(Item::put_right);
    }
    /// Nothing in it that would break anything: it may come from a file, or from a stranger.
    pub fn is_whole(&self) -> bool {
        self.skills.len() == Skill::ALL.len() && self.skills.iter().all(|s| s.0 <= SKILL_MOST && s.1.is_finite()) && self.bag.items.len() < super::bag::THINGS_EVER && self.name.len() < 40 && self.level >= 1 && [self.health, self.charge, self.warmth, self.cheer, self.tune, self.learned].iter().all(|v| v.is_finite())
            && matches!(self.blade, Item::Blade { .. }) && self.guns.iter().flatten().all(|g| matches!(g, Item::Gun { .. })) && self.plate.is_none_or(|p| matches!(p, Item::Plate { .. })) && self.core.is_none_or(|p| matches!(p, Item::Core { .. }))
    }
}

/// How the gun in hand is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Arms {
    /// Seconds until it can fire again.
    pub cool: f32,
    /// How far into a reload, in seconds.
    pub reload: Option<f32>,
    /// Rounds of a burst still to come, and until the next one.
    pub burst: u8,
    pub burst_in: f32,
    /// Seconds the trigger has been held for.
    pub held: f32,
    /// Seconds since the last shot.
    pub since: f32,
    /// Since it was taken in hand.
    pub drawn: f32,
    /// How far up it is to the eye, from 0 to 1.
    pub aim: f32,
    /// Whether it is on its way there.
    pub aims: bool,
    pub bloom: f32,
    pub fresh: bool,
    /// Rounds that fill themselves in, by parts.
    pub fills: f32,
    pub jammed: bool,
    pub shots: u32,
    /// The reload was begun with nothing in it: its action has to be worked at the end.
    pub empty: bool,
    /// What the shots do to the aim.
    pub climb: oz_core::handling::Climb,
}

impl Arms {
    /// Another gun is in hand: what was begun with the one before is not gone on with.
    pub(super) fn other_gun(&mut self) {
        *self = Self { drawn: 0.0, since: 9.0, aim: 0.0, aims: false, reload: None, burst: 0, jammed: false, fresh: false, ..*self };
    }
}

/// The one who is played on this machine.
pub struct Hero {
    pub life: Life,
    pub at: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    /// Metres the eye is over or under where the feet have it, so that it goes up a stair as up a slope.
    pub soft: f32,
    /// On the way through a window.
    pub(super) vaults: Option<Vault>,
    pub crouch: bool,
    pub run: bool,
    pub now: Do,
    pub t: f32,
    pub asked: [f32; 5],
    /// Which blow of the string is next, and how long ago the last one was.
    pub next: u8,
    pub idle: f32,
    /// Set by a clean dodge or a parry: how long the answer to it is still open.
    pub answer: f32,
    pub block: Option<f32>,
    pub light_for: f32,
    pub arms: Arms,
    pub built: [Option<Gun>; 2],
    pub blade: Blade,
    pub plate: Option<Plate>,
    pub core: Option<Core>,
    pub guard: f32,
    pub guard_waits: f32,
    pub breath: f32,
    pub breath_waits: f32,
    /// Seconds left, lying there.
    pub down: Option<f32>,
    /// How far a friend has got with getting them up.
    pub getting_up: f32,
    pub wind_left: bool,
    pub lamp: bool,
    pub seat: Option<(u32, u8)>,
    /// On the way into that seat, or out of it.
    pub board: Option<super::car::Board>,
    /// They start the engine as soon as they sit.
    pub starts: bool,
    /// They are only on their way over to the other seat to get out by its door.
    pub leaves: bool,
    /// What of a car they have open and their hands in.
    pub opens: Option<(u32, super::car::Part)>,
    /// How fast what they stand on goes, or stood on when they jumped.
    pub borne: Vec2,
    /// A cabin of the big wheel, and for how long.
    pub rides: Option<(u8, f32)>,
    /// What they sit on.
    pub perch: Option<super::touch::Perch>,
    /// The seat in a train they have taken.
    pub bench: Option<super::train::Seated>,
    /// The two ends of the rope one goes down, when it is that.
    pub rope: [Vec3; 2],
    /// What they do for the others to see.
    pub emote: Option<super::game::Emote>,
    pub resting: bool,
    /// Metres from which they can be heard, right now.
    pub noise: f32,
    /// How easily they are found, from 0 to 1, and how closed the place is they are in.
    pub seen: f32,
    pub shelter: f32,
    pub roofed: bool,
    pub lit: f32,
    pub fire_near: bool,
    /// An engine runs near enough to be plugged into.
    pub power_near: bool,
    /// How many things round about make this a home; what somebody took along of that when they were last at one, and for how
    /// many seconds more.
    pub cosy: u8,
    pub comfort: u8,
    pub comfort_left: f32,
    /// Climbs of the aim still to be handed to the eye: pitch and yaw, in radians.
    pub kick: Vec2,
    pub shake: f32,
    pub hitstop: f32,
    /// How much of every hit gets through to them: a setting of their own, and not kept with a life.
    pub mercy: f32,
    pub stride: f32,
    pub mending: f32,
    pub ills: [f32; 5],
    /// Whether locks and the like ask for a steady hand: a setting of their own, as [`Self::mercy`] is.
    pub needles: bool,
    pub since_hurt: f32,
    /// Seconds left in which nobody wild minds them: they have only just been put back together.
    pub unseen: f32,
    pub thrown_wait: f32,
    /// What was thrown or swallowed last, and seconds that takes.
    pub used: Option<(Stuff, f32)>,
    /// Seconds of seeing nothing but white, and of weighing next to nothing.
    pub blind: f32,
    pub floats: f32,
    /// How warm one has fought oneself, of 100; seconds left of running hot; and since anything added to it.
    pub heat: f32,
    pub hot: f32,
    pub since_warm: f32,
    /// Health everybody has more, for what the great fire is.
    pub hearth: f32,
    pub swing_heavy_after: bool,
    /// How long this blow's wind-up is, as a share of the usual one.
    pub quick: f32,
}

impl Hero {
    pub fn new(life: Life, at: Vec3) -> Self {
        let blade = BladeSeed { seed: 7, kind: BladeKind::Pipe, rare: Rare::Plain, level: 1 }.build();
        let mut h = Self {
            life, at, vel: Vec3::ZERO, yaw: 0.0, pitch: 0.0, on_ground: true, soft: 0.0, vaults: None, crouch: false, run: false, now: Do::Stand, t: 0.0, asked: [9.0; 5], next: 0, idle: 9.0, answer: 0.0, block: None, light_for: 0.0, arms: Arms::default(), built: [None, None], blade, plate: None, core: None,
            guard: 0.0, guard_waits: 0.0, breath: 100.0, breath_waits: 0.0, down: None, getting_up: 0.0, wind_left: true, lamp: true, seat: None, board: None, starts: false, leaves: false, opens: None, perch: None, bench: None, borne: Vec2::ZERO, rides: None, rope: [Vec3::ZERO; 2], emote: None, resting: false, noise: 0.0, seen: 0.3, shelter: 0.0, roofed: false, lit: 0.0, fire_near: false, power_near: false, cosy: 0, comfort: 0, comfort_left: 0.0, kick: Vec2::ZERO, shake: 0.0, hitstop: 0.0, mercy: 1.0, stride: 0.0,
            mending: 0.0, ills: [0.0; 5], needles: true, since_hurt: 9.0, unseen: 0.0, thrown_wait: 0.0, used: None, blind: 0.0, floats: 0.0, heat: 0.0, hot: 0.0, since_warm: 9.0, hearth: 0.0, swing_heavy_after: false, quick: 1.0,
        };
        h.dress();
        h.guard = h.guard_most();
        h
    }

    /// Builds what is worn and held again: after anything of it changed.
    pub fn dress(&mut self) {
        for i in 0..2 {
            self.built[i] = match self.life.guns[i] { Some(Item::Gun { seed, .. }) => if self.built[i].as_ref().is_some_and(|b| b.seed == seed) { self.built[i].take() } else { Some(seed.build()) }, _ => None };
        }
        if let Item::Blade { seed, .. } = self.life.blade { self.blade = seed.build() }
        self.plate = match self.life.plate { Some(Item::Plate { seed, .. }) => Some(seed.build()), _ => None };
        self.core = match self.life.core { Some(Item::Core { seed }) => Some(seed.build()), _ => None };
        self.guard = self.guard.min(self.guard_most());
        if let Hand::Gun(n) = self.life.hand
            && self.life.guns[usize::from(n)].is_none()
        {
            self.life.hand = if self.life.guns[usize::from(1 - n)].is_some() { Hand::Gun(1 - n) } else { Hand::Blade };
        }
    }

    /// How often somebody has a perk: once learned, and once more in a core.
    pub fn perk(&self, p: Perk) -> f32 {
        f32::from(u8::from(self.life.perks.contains(&p)) + u8::from(self.core.as_ref().is_some_and(|c| c.gives.contains(&p))))
    }
    /// How much more of that somebody has by all of their perks, learned and worn.
    pub fn boost(&self, what: Boost) -> f32 {
        Perk::ALL.iter().filter_map(|p| p.boost().filter(|b| b.0 == what).map(|b| b.1 * self.perk(*p))).sum()
    }
    /// What is left of something that perks make less of: two of a kind never make it nothing.
    pub fn spared(&self, what: Boost) -> f32 {
        (1.0 - self.boost(what)).max(LEAST_SPARED)
    }
    pub fn skill(&self, s: Skill) -> f32 {
        f32::from(self.life.skills[s as usize].0)
    }
    pub fn most(&self) -> f32 {
        100.0 + 5.0 * self.skill(Skill::Body) + 7.0 * f32::from(self.life.level - 1) + self.hearth + self.boost(Boost::Health) + COMFORT_HEALTH * f32::from(self.comfort)
    }
    pub fn guard_most(&self) -> f32 {
        let wear = self.life.plate.map_or(0.0, |p| p.wear());
        self.plate.as_ref().map_or(0.0, |p| p.guard) * (1.0 - 0.5 * wear) * (1.0 + self.boost(Boost::Plate))
    }
    pub fn breath_most(&self) -> f32 {
        (100.0 + 3.0 * self.skill(Skill::Body)) * (1.0 + self.boost(Boost::Breath))
    }
    pub fn carries(&self) -> f32 {
        CARRY * (1.0 + 0.5 * self.perk(Perk::Pockets)) + 3.0 * self.skill(Skill::Body) + self.boost(Boost::Carry)
    }
    pub fn laden(&self) -> bool {
        self.life.bag.kilograms() + self.life.guns.iter().flatten().chain([&self.life.blade]).chain(&self.life.plate).map(Item::kilograms).sum::<f32>() > self.carries()
    }
    /// They sit on something that is not a car.
    pub fn sits(&self) -> bool { self.perch.is_some() || self.bench.is_some() }
    pub fn eye(&self) -> Vec3 {
        let up = if self.down.is_some() { 0.5 } else if self.crouch { EYE_LOW } else { EYE } - if self.sits() { super::touch::SITS_LOW } else { 0.0 };
        self.at + Vec3::Y * (up + self.soft)
    }
    /// How high one is as one stands now, in metres.
    pub fn tall(&self) -> f32 {
        if self.crouch || self.down.is_some() { TALL_LOW } else { TALL }
    }
    pub fn dir(&self) -> Vec3 {
        look(self.yaw, self.pitch)
    }
    pub fn gun(&self) -> Option<(&Gun, &Item)> {
        let Hand::Gun(n) = self.life.hand else { return None };
        self.built[usize::from(n)].as_ref().zip(self.life.guns[usize::from(n)].as_ref())
    }
    pub fn stats(&self) -> Option<&Resolved> {
        self.gun().map(|g| &g.0.stats)
    }
    pub fn loaded(&self) -> u16 {
        match self.gun() { Some((_, Item::Gun { loaded, .. })) => *loaded, _ => 0 }
    }
    pub fn loaded_mut(&mut self) -> Option<&mut u16> {
        let Hand::Gun(n) = self.life.hand else { return None };
        match &mut self.life.guns[usize::from(n)] { Some(Item::Gun { loaded, .. }) => Some(loaded), _ => None }
    }
    pub fn asks(&mut self, a: Asked) -> bool {
        if self.asked[a as usize] < REMEMBER {
            self.asked[a as usize] = 9.0;
            return true;
        }
        false
    }
    pub fn begin(&mut self, now: Do) {
        (self.now, self.t) = (now, 0.0);
    }
    pub fn spend(&mut self, breath: f32) -> bool {
        if self.breath <= 0.0 {
            return false;
        }
        self.breath -= breath;
        self.breath_waits = BREATH_WAITS;
        true
    }
    pub fn busy(&self) -> bool {
        self.down.is_some() || self.seat.is_some() || self.resting
    }
    /// How good somebody is feeling: well fed, warm, sung to.
    pub fn spirits(&self) -> f32 {
        1.0 + 0.06 * f32::from(u8::from(self.life.cheer > 0.0)) + 0.06 * f32::from(u8::from(self.life.tune > 0.0)) + COMFORT_SPIRITS * f32::from(self.comfort) + has(self.life.charge) + has(self.life.warmth)
    }
    /// How well one walks: as one's spirits are, but being warm and charged makes nobody faster. What counts on how fast
    /// somebody is (stairs, things that shy from a run) would go wrong by it.
    pub fn legs(&self) -> f32 {
        self.spirits() - has(self.life.charge).max(0.0) - has(self.life.warmth).max(0.0)
    }
}

/// How much better or worse somebody is at everything for what they have left of something.
fn has(left: f32) -> f32 { if left < BAD { -BAD_COSTS } else if left < LOW { -LOW_COSTS } else if left >= FULL { FULL_GIVES } else { 0.0 } }

/// Which way somebody looks. Yaw 0 is toward -z, and it grows to the left.
pub fn look(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos())
}
pub fn flat(yaw: f32) -> Vec2 {
    Vec2::new(-yaw.sin(), -yaw.cos())
}
/// The yaw that looks along a way.
pub fn toward(d: Vec2) -> f32 {
    (-d.x).atan2(-d.y)
}
pub fn xz(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

impl Game {
    /// The black has gone by, and somebody sat it out in a home of their own.
    pub(super) fn sat_it_out(&mut self) {
        let cosy = self.hero.cosy;
        if cosy < HOME_FROM || self.hero.down.is_some() { return }
        self.grow(SAT_OUT * f32::from(cosy) * (1.0 + 0.15 * f32::from(self.hero.life.level)));
        self.news.push(News::Toast("IT WENT BY OUTSIDE. YOUR HOME HELD.".into()));
        self.cue(Cue::QuestDone);
    }

    /// Somebody got better at something.
    pub fn learn(&mut self, s: Skill, by: f32) {
        let more = 1.0 + 0.25 * self.near_campfire_stories();
        let slot = &mut self.hero.life.skills[s as usize];
        if slot.0 >= SKILL_MOST {
            return;
        }
        slot.1 += by * more;
        let mut up = false;
        while slot.0 < SKILL_MOST && slot.1 >= skill_next(slot.0) {
            slot.1 -= skill_next(slot.0);
            slot.0 += 1;
            up = true;
        }
        let level = slot.0;
        if up {
            self.news.push(News::Learned(s, level));
            self.cue(Cue::Skill);
            self.grow(24.0 + 6.0 * f32::from(level));
        }
    }

    /// And at being who they are.
    pub fn grow(&mut self, by: f32) {
        let by = by * self.hearth_learns() * (1.0 + self.hero.boost(Boost::Learns) + COMFORT_LEARNS * f32::from(self.hero.comfort));
        let life = &mut self.hero.life;
        life.learned += by;
        let mut up = false;
        while life.level < 60 && life.learned >= level_next(life.level) {
            life.learned -= level_next(life.level);
            life.level += 1;
            life.points += 1;
            up = true;
        }
        if up {
            self.hero.life.health = self.hero.most();
            let level = self.hero.life.level;
            self.news.push(News::Level(level));
            self.cue(Cue::LevelUp);
        }
    }

    fn near_campfire_stories(&self) -> f32 {
        if !self.hero.fire_near {
            return 0.0;
        }
        self.hero.perk(Perk::Campfire) + self.mates.iter().filter(|m| m.stories && m.at.distance(self.hero.at) < 12.0).count() as f32
    }

    /// Takes note of what was asked for.
    pub(super) fn listen(&mut self, input: &Input) {
        let h = &mut self.hero;
        for (a, on) in [(Asked::Light, input.fire), (Asked::Heavy, input.melee), (Asked::Dodge, input.dodge), (Asked::Jump, input.jump), (Asked::Fire, input.fire)] {
            h.asked[a as usize] = if on { 0.0 } else { h.asked[a as usize] + STEP };
        }
        h.light_for = if input.fire_held { h.light_for + STEP } else { 0.0 };
        (h.yaw, h.pitch) = (input.yaw, input.pitch.clamp(-1.5, 1.5));
    }

    pub(super) fn body_step(&mut self, input: &Input, dt: f32) {
        self.needs(dt);
        if self.hero.down.is_some() {
            // Nobody stays up there who cannot hold on.
            self.rides_wheel(true, dt);
            self.stands_up();
            self.lying(dt);
            return;
        }
        if self.hero.seat.is_some() {
            let h = &mut self.hero;
            h.now = Do::Stand;
            h.block = None;
            self.ride();
            return;
        }
        if self.rides_wheel(input.jump || input.dodge, dt) || self.perches(input, dt) || self.sits_in_train(input, dt) { return }
        if input.go.length() > 0.4 || input.jump || input.dodge {
            self.hero.resting = false;
        }
        if self.hero.resting {
            return;
        }
        let h = &mut self.hero;
        h.t += dt;
        h.idle += dt;
        h.answer = (h.answer - dt).max(0.0);
        if let Do::Dodge { .. } = h.now
            && h.t >= DODGE
        {
            h.begin(Do::Stand);
        }
        if let Do::Stagger { long } = h.now
            && h.t >= long
        {
            h.begin(Do::Stand);
        }
        self.walk(input, dt);
    }

    fn walk(&mut self, input: &Input, dt: f32) {
        if self.vault_step(dt) { return }
        // A door that shut on somebody, a crate put down where they stood, the edge of a ledge they slid
        // off: whoever is inside something is let out of it.
        let (at, tall) = (self.hero.at, self.hero.tall());
        // Kerbs and steps are none of that: the feet go up those by themselves.
        if self.places.blocked(at + Vec3::Y * UP, WIDE, tall - UP).is_some()
            && let Some(p) = self.places.free_near(at, WIDE, tall, MOVES_ASIDE) { self.hero.at = p }
        let laden = self.hero.laden();
        let h = &mut self.hero;
        let ahead = flat(h.yaw);
        let right = Vec2::new(-ahead.y, ahead.x);
        let mut go = ahead * input.go.y + right * input.go.x;
        if go.length() > 1.0 {
            go = go.normalize();
        }
        // Standing up needs the room for it.
        if input.crouch {
            h.crouch = true;
        } else if h.crouch && self.places.blocked(h.at + Vec3::Y * 0.05, WIDE, TALL).is_none() {
            h.crouch = false;
        }
        let stride = 1.0 + 0.10 * h.perk(Perk::LongStride);
        let slowed = if h.ills[4] > 0.0 { 0.6 } else { 1.0 };
        // Aiming and firing end a run at once, and it goes on by itself after them.
        let shoots = matches!(h.life.hand, Hand::Gun(_)) && (input.fire_held && h.loaded() > 0 || h.arms.since < SHOT_WALKS);
        let can_run = input.run && input.go.y > 0.3 && !h.crouch && !laden && h.breath > 0.0 && h.life.charge > 0.0 && h.block.is_none() && !input.aim && !shoots && matches!(h.now, Do::Stand | Do::Dodge { .. });
        h.run = can_run && go.length() > 0.4;
        if h.run && h.on_ground && h.hot <= 0.0 {
            h.breath -= RUN_BREATH * dt / stride;
            h.breath_waits = 0.3;
        }
        let striking = matches!(h.now, Do::Strike { .. });
        let mut pace = if h.crouch { CREEP } else if h.run { RUN } else { WALK } * stride * slowed * h.legs().max(0.75) * (1.0 + super::ember::WARM_PACE * h.heat / 100.0);
        pace *= 1.0 - AIMING_SLOWS * h.arms.aim;
        if h.block.is_some() { pace *= 0.6 }
        if let Do::Strike { landed, .. } = h.now { pace *= if landed { STRIKES_AT.1 } else { STRIKES_AT.0 } }
        if laden { pace *= 0.55 }
        if matches!(h.now, Do::Stagger { .. }) { pace *= 0.25 }

        // A dodge can be made out of nearly anything.
        if h.on_ground && !matches!(h.now, Do::Dodge { .. } | Do::Stagger { .. }) && h.asked[Asked::Dodge as usize] < REMEMBER && !(striking && h.t < 0.05) && h.spend(DODGE_BREATH * h.spared(Boost::Effort)) {
            h.asked[Asked::Dodge as usize] = 9.0;
            let way = if go.length() > 0.2 { go.normalize() } else { -ahead };
            h.begin(Do::Dodge { way });
            h.block = None;
            h.arms.reload = None;
            self.cue(Cue::Dodge);
            self.learn(Skill::Body, 0.6);
        }
        let h = &mut self.hero;
        let mut flat_vel = Vec2::new(h.vel.x, h.vel.z);
        if let Do::Dodge { way } = h.now {
            flat_vel = way * (DODGE_PACE * (1.0 - h.t / DODGE * DODGE_SLOWS * 0.72)).max(2.0);
        } else {
            // The step into a blow is the feet's own: little changes it.
            let grip = if !h.on_ground { AIR_GRIP } else if striking { STRIKE_GRIP } else if go == Vec2::ZERO { STOPS } else { GRIP };
            flat_vel += (go * pace - flat_vel) * (1.0 - (-grip * dt).exp());
        }
        if h.on_ground && !matches!(h.now, Do::Dodge { .. } | Do::Stagger { .. }) && h.asked[Asked::Jump as usize] < REMEMBER {
            h.asked[Asked::Jump as usize] = 9.0;
            if self.vaults() { return }
            let h = &mut self.hero;
            if !laden {
                h.vel.y = JUMP;
                h.on_ground = false;
                self.cue(Cue::Jump);
            }
        }
        let h = &mut self.hero;
        let tall = h.tall();
        let was = h.at;
        let step = if h.on_ground { UP } else { 0.12 };
        let (mut at, _) = self.places.walk(h.at, flat_vel * dt, WIDE, tall, step);
        // The rest of what is hard: cars, and a train.
        let carried = self.push_out(&mut at, tall);
        let h = &mut self.hero;
        if carried.is_none() && dt > 0.0 {
            // What a wall stopped is not carried on.
            let real = Vec2::new(at.x - was.x, at.z - was.z) / dt;
            if real.length() < flat_vel.length() * 0.9 {
                flat_vel = real;
            }
        }
        h.vel.y -= GRAVITY * if h.floats > 0.0 { FLOATS } else { 1.0 } * dt;
        at.y += h.vel.y * dt;
        let floor = self.places.support(Vec3::new(at.x, was.y.max(at.y), at.z), WIDE * FEET, if h.on_ground { UP } else { 0.05 }).max(carried.map_or(f32::MIN, |c| c.0));
        if h.on_ground && h.vel.y <= 0.0 && at.y > floor && at.y - floor < 0.5 {
            // Down steps and slopes the feet stay on the ground.
            at.y = floor;
        }
        let head = h.vel.y > 0.0 && self.places.blocked(Vec3::new(at.x, at.y, at.z), WIDE * 0.9, tall).is_some();
        if head {
            at.y = was.y;
            h.vel.y = 0.0;
        }
        let mut landed = 0.0;
        if at.y <= floor {
            if !h.on_ground {
                landed = -h.vel.y;
            }
            at.y = floor;
            h.vel.y = 0.0;
            h.on_ground = true;
        } else if at.y > floor + 0.02 {
            h.on_ground = false;
        }
        self.softens(was, at, dt);
        let h = &mut self.hero;
        let went = xz(at - was).length();
        // What carried somebody carries them on for as long as they are in the air over it.
        let mut thrown = 0.0;
        if let Some((_, by)) = carried { h.borne = by } else if h.on_ground {
            // Whoever jumps off something that goes fast slides on for a while, and it hurts.
            if landed > 0.0 { thrown = h.borne.length() }
            h.borne = if h.borne.length() > SLIDES_FROM { h.borne * (-SLIDES_OUT * dt).exp() } else { Vec2::ZERO };
        }
        if h.borne != Vec2::ZERO {
            let (to, hit) = self.places.walk(at, h.borne * dt, WIDE, tall, 0.12);
            at = to;
            if hit.is_some() { h.borne = Vec2::ZERO }
        }
        h.at = at;
        (h.vel.x, h.vel.z) = (flat_vel.x, flat_vel.y);
        h.life.walked += went;
        let run = h.run;
        if thrown > JUMPS_OFF {
            h.shake = h.shake.max(0.5);
            let rolls = if matches!(h.now, Do::Dodge { .. }) { 0.4 } else { 1.0 };
            let hurts = (thrown - JUMPS_OFF) * 1.3 * rolls * self.hero.spared(Boost::Falls);
            self.hurt(hurts, at);
        }
        let h = &mut self.hero;
        if landed > 3.0 {
            h.shake = h.shake.max((landed * 0.03).min(0.5));
            self.cue(Cue::Land);
            if landed > 14.5 {
                self.hurt((landed - 14.5) * 9.0 * self.hero.spared(Boost::Falls), at);
            }
        }
        if went > 0.0 && self.hero.on_ground && !matches!(self.hero.now, Do::Dodge { .. }) {
            self.learn(Skill::Body, went * if run { 0.02 } else { 0.008 });
            self.hero.stride += went;
            let long = if run { 2.5 } else { 1.9 };
            if self.hero.stride > long {
                self.hero.stride = 0.0;
                self.footstep();
            }
        }
    }

    /// The window right ahead one could go through, and where that would lead: none that has boards, none with a drop
    /// that would kill, and none with something behind it.
    pub fn window_ahead(&self) -> Option<(glam::IVec2, u16, Vec3, f32)> {
        let h = &self.hero;
        let ahead = flat(h.yaw);
        let near = |c: glam::IVec2, k: &super::chunk::Chunk| k.gates.iter().enumerate().filter(|(_, g)| !g.door && g.out != Vec3::ZERO).filter_map(|(n, g)| {
            let out = xz(g.out);
            let off = xz(h.at - g.mid);
            let far = off.dot(out);
            let side = Vec2::new(-out.y, out.x);
            let aside = off.dot(side);
            let half = g.half.x.max(g.half.z) - WIDE;
            let sill = g.mid.y - g.half.y - h.at.y;
            let way = -out * far.signum();
            if far.abs() > VAULT_REACH || aside.abs() > half + WIDE || way.dot(ahead) < VAULT_LOOKS || !(VAULT_LOW..=VAULT_HIGH).contains(&sill) || self.places.shut(c, n as u16).boards > 0 { return None }
            let to = xz(g.mid) + side * aside.clamp(-half.max(0.0), half.max(0.0)) + way * VAULT_PAST;
            let from = h.at.y + UP;
            let floor = self.places.support(Vec3::new(to.x, from, to.y), WIDE * FEET, 0.1);
            let to = Vec3::new(to.x, floor.max(h.at.y - VAULT_HIGH), to.y);
            (h.at.y - floor < VAULT_DROP && self.places.blocked(to + Vec3::Y * 0.05, WIDE, TALL_LOW).is_none()).then_some((c, n as u16, to, g.mid.y - g.half.y))
        }).next();
        let c = super::world::chunk_of(h.at);
        (-1..=1).flat_map(|x| (-1..=1).map(move |z| c + glam::IVec2::new(x, z))).find_map(|c| self.places.made.get(&c).and_then(|k| near(c, k)))
    }
    /// Goes through the window ahead, if there is one. A shut pane goes to pieces, and that is heard.
    fn vaults(&mut self) -> bool {
        let Some((chunk, gate, to, sill)) = self.window_ahead() else { return false };
        if self.places.shut(chunk, gate).shut() { self.ask(super::game::Ask::Batter { chunk, gate, harm: super::places::PANE_HEALTH * 2.0 }) }
        let h = &mut self.hero;
        h.vaults = Some(Vault { from: h.at, to, sill, t: 0.0 });
        h.crouch = true;
        h.on_ground = false;
        h.vel = Vec3::ZERO;
        self.cue(Cue::Jump);
        true
    }
    /// Over the sill and down on the other side. Whether one is on the way through.
    fn vault_step(&mut self, dt: f32) -> bool {
        let Some(mut v) = self.hero.vaults.take() else { return false };
        v.t += dt / VAULT_SECONDS;
        let k = v.t.min(1.0);
        let on = k * k * (3.0 - 2.0 * k);
        let mut at = v.from.lerp(v.to, on);
        // The feet are over the sill for all of the time that they are near it.
        let up = |k: f32| k * k * (3.0 - 2.0 * k);
        let over = v.sill + VAULT_CLEARS;
        at.y = if k < VAULT_UP { v.from.y + (over - v.from.y) * up(k / VAULT_UP) } else if k < VAULT_DOWN { over } else { over + (v.to.y - over) * up((k - VAULT_DOWN) / (1.0 - VAULT_DOWN)) };
        let h = &mut self.hero;
        h.soft *= 1.0 - k;
        h.at = at;
        if k < 1.0 { h.vaults = Some(v); return true }
        let way = xz(v.to - v.from).normalize_or_zero() * WALK;
        h.vel = Vec3::new(way.x, 0.0, way.y);
        h.shake = h.shake.max(0.06);
        self.cue(Cue::Land);
        self.learn(Skill::Body, 0.6);
        true
    }

    /// Feet go up a stair by treads, a head does not: it goes by how high the floor is on the whole, a tread's
    /// length round about, and a little after that.
    fn softens(&mut self, was: Vec3, at: Vec3, dt: f32) {
        let h = &self.hero;
        let share = 1.0 - (-SOFTENS * dt).exp();
        let soft = if h.on_ground {
            // On something that is no part of the land, a car or a train, there is no stair.
            let of_land = (self.places.support(at, WIDE * FEET, UP) - at.y).abs() < OF_LAND;
            let under = |(x, z): &(f32, f32)| self.places.support(at + Vec3::new(*x, 0.0, *z) * TREAD_LONG, THIN, UP).max(at.y - UP);
            let mean = if of_land { ROUND_ABOUT.iter().map(under).sum::<f32>() / ROUND_ABOUT.len() as f32 } else { at.y };
            let eye = was.y + h.soft;
            eye + (mean - eye) * share - at.y
        } else { h.soft * (1.0 - share) };
        self.hero.soft = if soft.abs() > SOFT_MOST { 0.0 } else { soft };
    }

    fn footstep(&mut self) {
        let h = &self.hero;
        let quiet = 1.0 / (1.0 + h.perk(Perk::LightFeet));
        let loud = if h.crouch { 1.5 } else if h.run { 15.0 } else { 6.5 } * quiet;
        let ground = self.surface(h.at);
        self.make_noise(loud);
        self.news.push(News::Step { surface: ground, loud: if self.hero.crouch { 0.25 } else if self.hero.run { 1.0 } else { 0.6 } });
    }

    /// What it is that is stood on.
    pub fn surface(&self, at: Vec3) -> Paint {
        let Some(c) = self.places.at(at) else { return Paint::Mud };
        if at.y > c.height(at.x, at.z) + 0.05 {
            return if let Some((_, h)) = c.home(at) { if h.tower { Paint::Carpet } else { Paint::Planks } } else if c.land.urban() { Paint::Slate } else { Paint::Metal };
        }
        let near = self.places.world.roads_near(xz(at)).iter().any(|d| *d < 5.0);
        if near || c.land.urban() {
            return Paint::Slate;
        }
        let k = c.corner();
        let (i, j) = (((at.x - k.x) / 2.0) as usize, ((at.z - k.z) / 2.0) as usize);
        c.ground.get(j.min(31) * 32 + i.min(31)).copied().unwrap_or(Paint::Mud)
    }

    /// Being alive takes something.
    fn needs(&mut self, dt: f32) {
        let curfew = self.phase().curfew();
        let snow = self.places.at(self.hero.at).is_some_and(|c| c.land == super::world::Land::Snow);
        let wall_warm = self.home_warmth();
        let resting = self.hero.resting || self.hero.sits();
        let insulated = 1.0 / (1.0 + self.hero.perk(Perk::Insulated));
        // On a bike there is only wind.
        let sheltered = self.my_car().is_some_and(|c| c.kind != super::chunk::CarKind::Bike);
        let running = sheltered && self.my_car().is_some_and(super::car::Car::runs);
        let h = &mut self.hero;
        let was = (h.life.charge, h.life.warmth);
        // Out there in it, away from every light, it takes all there is in somebody.
        let in_the_black = curfew && !sheltered && h.lit < BLACK_BELOW && !h.fire_near && (!h.roofed || h.shelter < 0.5);
        let takes = if in_the_black { BLACK_TAKES } else { (1.0, 1.0) };
        let away = if h.seat.is_some() { 1.0 - h.boost(Boost::Away).min(1.0) } else { 1.0 } * if h.comfort_left > 0.0 { COMFORT_SPARES } else { 1.0 };
        // What makes a place a home goes along with whoever leaves it, for a while.
        if h.cosy >= HOME_FROM && h.cosy >= h.comfort {
            if h.comfort < h.cosy && h.comfort_left <= 0.0 { self.news.push(News::Comfort(h.cosy)) }
            h.comfort = h.cosy;
            h.comfort_left = h.comfort_left.max(COMFORT_SECONDS * f32::from(h.cosy) * (1.0 + h.boost(Boost::Comfort)));
        } else {
            h.comfort_left = (h.comfort_left - dt).max(0.0);
            if h.comfort_left == 0.0 { h.comfort = 0 }
        }
        let slow = if resting { 0.5 } else if h.run && h.seat.is_none() { RUNNING_TAKES } else { 1.0 } * h.spared(Boost::Charge) * takes.1 * away;
        let l = &mut h.life;
        let plugged = if h.power_near { POWER_A_SECOND } else if running { SOCKET_A_SECOND } else { 0.0 };
        l.charge = (l.charge + (plugged - CHARGE_A_SECOND * slow) * dt).clamp(0.0, 100.0);
        let coat = h.plate.as_ref().map_or(0.0, |p| p.warm);
        let warm = h.fire_near;
        if warm {
            l.warmth = (l.warmth + WARM_A_SECOND * dt).min(100.0);
        } else if running {
            l.warmth = (l.warmth + HEATER_A_SECOND * dt).min(100.0);
        } else {
            let out = if h.roofed { 0.28 * (1.0 - 0.7 * h.shelter) / wall_warm } else { 1.0 };
            let night = if curfew { 1.0 } else { 0.5 } * if snow { 1.7 } else { 1.0 };
            let ride = if sheltered { 0.35 } else { 1.0 };
            l.warmth = (l.warmth - COLD_A_SECOND * dt * out * night * ride * (1.0 - coat) * insulated * takes.0 * away).max(0.0);
        }
        l.cheer = (l.cheer - dt).max(0.0);
        l.tune = (l.tune - dt).max(0.0);
        h.since_hurt += dt;
        h.unseen = (h.unseen - dt).max(0.0);
        h.blind = (h.blind - dt).max(0.0);
        h.floats = (h.floats - dt).max(0.0);
        for i in &mut h.ills {
            *i = (*i - dt).max(0.0);
        }
        h.breath_waits = (h.breath_waits - dt).max(0.0);
        if h.breath_waits <= 0.0 {
            let back = BREATH_BACK * if h.block.is_some() { 0.5 } else { 1.0 } * h.spirits();
            h.breath = (h.breath + back * dt).min(h.breath_most());
        }
        h.guard_waits = (h.guard_waits - dt).max(0.0);
        let most = h.guard_most();
        if h.guard_waits <= 0.0 && h.guard < most {
            h.guard = (h.guard + most * 0.45 * (1.0 + h.boost(Boost::PlateSoon)) * dt).min(most);
        }
        // A patched one mends over some seconds; everybody mends a little when they are fed and warm.
        let top = h.most();
        if h.mending > 0.0 {
            let by = (16.0 * dt).min(h.mending);
            h.mending -= by;
            h.life.health = (h.life.health + by).min(top);
        } else if h.since_hurt > 8.0 && h.life.charge > LOW && h.life.warmth > LOW {
            let share = if h.resting { 3.0 } else if warm { 1.6 } else { 0.7 };
            h.life.health = (h.life.health + share * (1.0 + h.boost(Boost::Mends)) * dt).min(top);
        }
        // Empty or frozen: it goes, slowly, but never the last of it.
        if (h.life.charge <= 0.0 || h.life.warmth <= 0.0) && h.life.health > 12.0 {
            h.life.health -= TAKES_A_SECOND * dt;
        }
        // It is said once, each time it gets worse.
        let fell = |was: f32, now: f32, to: f32| was >= to && now < to;
        let (charge, warmth) = (h.life.charge, h.life.warmth);
        let words = if fell(was.1, warmth, BAD) { Some("YOU ARE FREEZING. YOUR HANDS SHAKE. GET TO A FIRE.") } else if fell(was.1, warmth, LOW) { Some("YOU ARE COLD. NOTHING HEALS UNTIL YOU ARE WARM.") } else if fell(was.0, charge, BAD) { Some("NEARLY EMPTY. EAT, OR STAND BY AN ENGINE THAT RUNS.") } else if fell(was.0, charge, LOW) { Some("YOU RUN LOW. EAT SOMETHING.") } else { None };
        if let Some(w) = words { self.news.push(News::Toast(w.into())); self.news.push(News::Cue(Cue::Sleep)) }
        let h = &mut self.hero;
        if h.ills[1] > 0.0 && h.down.is_none() {
            h.life.health -= 5.0 * dt;
            if h.life.health <= 0.0 {
                self.fall();
            }
        }
    }

    /// Something hurts. Plate first, then whoever is behind it.
    pub fn hurt(&mut self, harm: f32, from: Vec3) {
        if self.hero.down.is_some() || harm <= 0.0 || self.hero.life.health <= 0.0 {
            return;
        }
        let h = &mut self.hero;
        h.since_hurt = 0.0;
        h.resting = false;
        let harm = harm * h.mercy * (1.0 + 0.2 * h.perk(Perk::GlassJaw)) * h.spared(Boost::Hide);
        let held = harm.min(h.guard);
        h.guard -= held;
        h.guard_waits = h.plate.as_ref().map_or(5.0, |p| p.waits) * h.spared(Boost::PlateSoon);
        if let Some(w) = h.life.plate.as_mut().and_then(Item::wear_mut) {
            *w = (*w + held * 0.0006).min(1.0);
        }
        let through = harm - held;
        h.life.health -= through;
        h.shake = h.shake.max((0.15 + harm * 0.012).min(0.8));
        self.news.push(News::Hurt { amount: harm, through, from });
        self.cue(if through > 0.0 { Cue::Hurt } else { Cue::Clang });
        if self.hero.life.health <= 0.0 {
            self.fall();
        }
    }

    fn fall(&mut self) {
        let h = &mut self.hero;
        h.life.health = 0.0;
        if h.wind_left && h.perk(Perk::SecondWind) > 0.0 {
            h.wind_left = false;
            h.life.health = h.most() * 0.4;
            h.guard = h.guard_most();
            self.news.push(News::Toast("SECOND WIND".into()));
            self.cue(Cue::Up);
            return;
        }
        let alone = self.mates.iter().all(|m| m.down) && self.friends_near(40.0) == 0;
        let h = &mut self.hero;
        h.down = Some(if alone { BLEED_ALONE } else { BLEED } * (1.0 + h.boost(Boost::Lasts)));
        h.getting_up = 0.0;
        h.begin(Do::Stand);
        (h.block, h.arms.reload, h.arms.aim) = (None, None, 0.0);
        if h.seat.is_some() {
            self.out_at_once();
        }
        self.cue(Cue::Down);
        self.news.push(News::Down);
    }

    fn lying(&mut self, dt: f32) {
        let floor = self.places.support(self.hero.at + Vec3::Y * 0.3, WIDE, UP);
        let h = &mut self.hero;
        h.at.y = h.at.y + (floor - h.at.y) * 0.3;
        h.vel = Vec3::ZERO;
        // No car stands on them.
        let mut at = h.at;
        self.push_out(&mut at, LIES_TALL);
        self.hero.at = at;
        let h = &mut self.hero;
        // For as long as somebody is at it nothing gets worse.
        h.getting_up = self.helps.iter().find(|n| n.who == self.me).map_or(0.0, |n| n.k);
        if h.getting_up > 0.0 { return }
        let Some(left) = &mut self.hero.down else { return };
        *left -= dt;
        if *left <= 0.0 {
            // Whoever has nobody to get them up has a fuse for it, perhaps.
            if self.mates.iter().all(|m| m.down) && self.hero.life.bag.pay(&[heap(Stuff::Fuse, 1)]) { self.get_up(FUSE_GIVES); self.toast("THE SPARE FUSE HOLDS"); return }
            self.over();
        }
    }

    /// Back on their feet, with so much of their health.
    pub fn get_up(&mut self, share: f32) {
        let h = &mut self.hero;
        h.down = None;
        h.getting_up = 0.0;
        h.life.health = h.most() * (share * (1.0 + 0.5 * h.boost(Boost::Lasts))).min(1.0);
        h.guard = h.guard_most() * 0.5;
        h.since_hurt = 0.0;
        self.cue(Cue::Up);
        self.news.push(News::Toast("BACK ON YOUR FEET".into()));
    }

    /// It is over, for now: what was carried loose stays where they fell, and they wake up in bed.
    fn over(&mut self) {
        let at = self.hero.at;
        let mut left: Vec<Heap> = Vec::new();
        for s in Stuff::ALL {
            // Half of what is loose, but an ember always: nobody wakes up with one in their hand.
            let many = if s == Stuff::Ember { self.hero.life.bag.has(s) } else { self.hero.life.bag.has(s) / 2 };
            if many > 0 {
                let h = heap(s, many);
                self.hero.life.bag.pay(&[h]);
                left.push(h);
            }
        }
        self.ask(Ask::Leave { at, heaps: left });
        self.hero.life.deaths += 1;
        (self.hero.heat, self.hero.hot) = (0.0, 0.0);
        self.hero.life.charge = self.hero.life.charge.max(50.0);
        self.hero.life.warmth = 80.0;
        let bed = self.bed();
        self.move_to(bed);
        self.face_the_room();
        // Whole, and with a moment to get away: otherwise the next death is only a minute off, and the one after it.
        self.get_up(1.0);
        self.hero.unseen = WAKES_UNSEEN;
        self.news.push(News::Died);
    }

    /// Puts the hero somewhere else altogether.
    pub fn move_to(&mut self, at: Vec3) {
        self.need_land(at);
        if self.hero.seat.is_some() { self.ask(Ask::Rise) }
        let h = &mut self.hero;
        h.seat = None;
        h.at = at;
        (h.vel, h.borne) = (Vec3::ZERO, Vec2::ZERO);
        let y = self.places.support(at + Vec3::Y * 0.6, WIDE, 0.8);
        self.hero.at.y = y;
        // Beds, benches and walls stand differently in every world: where there is no room, beside it.
        if let Some(p) = self.places.free_near(self.hero.at, WIDE, TALL, MOVES_ASIDE) { self.hero.at = p }
        self.hero.on_ground = true;
        self.news.push(News::Moved);
    }

    /// Out of cars and wagons. Returns the height to stand on and how fast it goes, when on one.
    fn push_out(&mut self, at: &mut Vec3, tall: f32) -> Option<(f32, Vec2)> {
        let mut on = None;
        for c in &self.cars {
            let mut to = *at;
            if let Some(top) = push_from(c, &mut to, tall, WIDE) { on = Some((top, c.vel)); continue }
            // Not into a wall, nor out on its other side.
            if self.places.blocked(to + Vec3::Y * UP, WIDE, tall - UP).is_none() { *at = to } else {
                // It has come all over them, and there is a wall: out on another side of it.
                let mut deep = *at;
                push_from(c, &mut deep, tall, -DEEP);
                if deep != *at && let Some(p) = self.beside_cars(*at, WIDE, tall) { *at = p }
            }
        }
        // Whoever lives here is walked round, not through. A wall behind one counts for more.
        let here = super::world::chunk_of(*at);
        for p in self.places.made.get(&here).into_iter().flat_map(|k| &k.people) {
            let (off, room) = (Vec2::new(at.x - p.at.x, at.z - p.at.z), WIDE + SOMEBODY);
            if off.length() >= room || (at.y - p.at.y).abs() > TALL { continue }
            let to = off.try_normalize().unwrap_or(Vec2::X) * room;
            let to = Vec3::new(p.at.x + to.x, at.y, p.at.z + to.y);
            if self.places.blocked(to, WIDE, tall).is_none() { *at = to }
        }
        use super::world::train;
        let near = (at.x / 64.0 - 4.5).rem_euclid(16.0);
        if near.min(16.0 - near) * 64.0 > train::CLEAR + 1.0 {
            return on;
        }
        let met = train::meets(at, WIDE, tall, self.hero.borne, self.clock);
        if let Some((top, pace)) = met.on { on = Some((top, Vec2::Y * pace)) }
        if let Some(mid) = met.hit { self.hurt(400.0, mid) }
        on
    }
}

/// Keeps a body out of a car, or on top of it: then it says how high that is.
pub(super) fn push_from(c: &Car, at: &mut Vec3, tall: f32, wide: f32) -> Option<f32> {
    let half = c.half();
    let d = *at - c.at;
    let top = c.at.y + half.y * 2.0;
    if d.length_squared() > 30.0 || at.y > top + ROOF_HOLDS || at.y + tall < c.at.y { return None }
    let (s, k) = c.yaw.sin_cos();
    // The car's own directions: to its right, and back.
    let (x, z) = (d.x * k - d.z * s, d.x * s + d.z * k);
    let feet = wide * FEET;
    if at.y > top - ROOF_HOLDS && x.abs() < half.x + feet && z.abs() < half.z + feet { return Some(top) }
    let (hx, hz) = (half.x + wide, half.z + wide);
    if at.y < top - 0.05 && x.abs() < hx && z.abs() < hz {
        let (x, z) = if hx - x.abs() < hz - z.abs() { (hx.copysign(x), z) } else { (x, hz.copysign(z)) };
        at.x = c.at.x + x * k + z * s;
        at.z = c.at.z - x * s + z * k;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{chunk::{CarKind, Chunk}, world::{Land, train}};

    const DT: f32 = 1.0 / 60.0;

    /// Somebody on nothing but flat ground, round the rails.
    fn plain() -> Game {
        let mut g = Game::open(crate::sim::game::WorldSave::default(), Life::new("X"));
        g.places.made.clear();
        for x in 0..=8 { for z in -3..=3 { let at = glam::IVec2::new(x, z); let mut k = Chunk::new(at, Land::Farms, 1); k.sort(); g.places.made.insert(at, std::sync::Arc::new(k)); } }
        g.cars.clear();
        g
    }

    #[test]
    fn a_car_can_be_stood_on() {
        let mut g = plain();
        let mid = Vec3::new(100.0, 0.0, 30.0);
        let c = Car::new(7, CarKind::Van, mid, 0.4, 1.0);
        let top = c.half().y * 2.0;
        g.cars = vec![c];
        g.hero.at = mid + Vec3::Y * (top + 1.0);
        g.hero.on_ground = false;
        for _ in 0..90 { g.walk(&Input::default(), DT) }
        assert!((g.hero.at - mid - Vec3::Y * top).length() < 0.05 && g.hero.on_ground, "{}", g.hero.at);
        // It goes, and takes them along.
        g.cars[0].vel = Vec2::new(4.0, 0.0);
        for _ in 0..60 { g.cars[0].at.x += 4.0 * DT; g.walk(&Input::default(), DT) }
        assert!((g.hero.at.x - g.cars[0].at.x).abs() < 0.2, "{} {}", g.hero.at, g.cars[0].at);
    }

    #[test]
    fn a_car_pushes_nobody_into_a_wall() {
        let mut g = plain();
        let mut k = Chunk::new(glam::IVec2::new(1, 0), Land::Farms, 1);
        k.solid(Vec3::new(100.0, 0.0, 10.0), Vec3::new(100.24, 3.0, 50.0), 0);
        k.sort();
        g.places.made.insert(glam::IVec2::new(1, 0), std::sync::Arc::new(k));
        let wide = CarKind::Van.facts().half.x;
        g.hero.at = Vec3::new(99.65, 0.0, 30.0);
        g.cars = vec![Car::new(7, CarKind::Van, Vec3::new(97.0, 0.0, 30.0), 0.0, 1.0)];
        for _ in 0..120 { g.cars[0].at.x = (g.cars[0].at.x + 2.0 * DT).min(100.0 - wide); g.walk(&Input::default(), DT); assert!(g.hero.at.x < 100.0, "through it: {}", g.hero.at) }
    }

    #[test]
    fn on_the_roof_of_the_train_one_can_jump_and_walk_ahead() {
        let mut g = plain();
        // Half way between two halts, where it is as fast as it gets.
        let line = Vec3::new(4.5 * 64.0, 0.0, 544.0);
        // Where the second wagon passes by, going fast.
        while { let (w, pace) = train::near(line, g.clock).nth(1).expect("a train"); (w.z - line.z).abs() > 20.0 || pace < train::FAST * 0.9 } { g.clock += 0.25 }
        let wagon = |g: &Game, n: usize| train::near(g.hero.at, g.clock).nth(n).expect("a train").0;
        let top = train::MIDDLE + train::WAGON.y;
        g.hero.at = wagon(&g, 1).with_y(top);
        g.hero.yaw = std::f32::consts::PI;
        g.walk(&Input::default(), DT);
        g.clock += f64::from(DT);
        let begun = g.hero.at.z - wagon(&g, 1).z;
        g.hero.asked[Asked::Jump as usize] = 0.0;
        for _ in 0..60 { g.walk(&Input::default(), DT); g.clock += f64::from(DT) }
        assert!((g.hero.at.z - wagon(&g, 1).z - begun).abs() < 0.5 && g.hero.at.y > top - 0.1, "left behind: {}", g.hero.at);
        // Ahead, over the gap.
        for _ in 0..60 * 3 { g.walk(&Input { go: Vec2::Y, ..Input::default() }, DT); g.clock += f64::from(DT) }
        assert!(g.hero.at.y > top - 0.1 && (g.hero.at.z - wagon(&g, 0).z).abs() < train::WAGON.z + 0.4, "not over: {} {}", g.hero.at, wagon(&g, 0));
    }

    /// Up a stair and down again the eye goes as on a slope: no tread is felt in it, and it never is far from where it belongs.
    #[test]
    fn a_stair_is_walked_as_a_slope() {
        let mut g = Game::open(crate::sim::game::WorldSave { seed: 44, ..Default::default() }, Life::new("X"));
        // THE KITCHEN in Kindling has two floors, and its front is to the south.
        let house = g.places.chunk(glam::IVec2::ZERO).homes.iter().find(|h| h.name == "THE KITCHEN").expect("it stands there").clone();
        let (x, floor, front) = (house.max.x - 0.85, house.min.y + 0.45, house.max.z);
        let (foot, top) = (Vec3::new(x, floor, front - 1.2), Vec3::new(x, floor + 3.2, front - 2.0 - super::super::build::RUN - 0.6));
        for (from, to) in [(foot, top), (top, foot)] {
            g.move_to(from);
            let yaw = if to.z < from.z { 0.0 } else { std::f32::consts::PI };
            let (mut was, mut worst) = (g.hero.eye().y, 0.0_f32);
            for n in 0..400 {
                if (g.hero.at.z - to.z).abs() < 0.2 { break }
                g.foes.clear();
                g.step(&Input { go: Vec2::Y, yaw, run: true, ..Input::default() });
                let eye = g.hero.eye().y;
                if n > 2 { worst = worst.max((eye - was).abs()) }
                assert!((eye - g.hero.at.y - EYE).abs() < 0.65, "{} from where it belongs", eye - g.hero.at.y - EYE);
                was = eye;
            }
            assert!((g.hero.at.y - to.y).abs() < 0.3, "from {from} to {to}: only to {}", g.hero.at);
            println!("the eye goes {worst} m in a step at the most");
            assert!(worst < 0.09, "the eye jumps {worst} m in a step");
        }
    }
}
