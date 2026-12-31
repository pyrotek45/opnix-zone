//! Horde: round-based co-op survival against husks - scrap robots that gather out in the
//! dark and claw their way in through the barricaded windows (the only way in).
//!
//! The squad (humans, plus bots for any empty seats) starts in one zone of a horde map
//! (`worldgen::HordeLayout`) with a pistol and 500 points. Points come from hits and kills
//! (more for headshots and melee) and from boarding windows back up, and buy everything:
//! guns chalked on the walls (and ammo for them), doors and rubble into the rest of the map,
//! perks from machines once the power is on, a gamble at the salvage crate, a trip through
//! the reforge for a much better gun, and arc grates that fry husks for a while.
//!
//! The power is off at the start: someone has to crank the generator back to life (hold Use
//! on it for a few seconds) before the perk machines, the reforge and the grates work. Relay
//! beacons are dotted round each map: switch every one of them on for a bonus.
//!
//! Rounds escalate: more husks, tougher ones, faster ones, brutes every fifth round, volt husks
//! that burst when scrapped from the sixth, and husks that lose their legs keep coming on
//! their hands. The last few of a round break into a run. Kills now and then (and surely,
//! every so many) drop power-ups. A player who
//! goes down crawls with a pistol until a teammate holds Use on them, or bleeds out and sits
//! out the round. When everyone is down at once, the run is over.
//!
//! Everything the clients need to draw it travels in [`MatchState::horde`]; the husks are
//! ordinary replicated `Enemy` entities whose kind picks the model.

use crate::{
    SimSet,
    bots::{Bot, FIRST_BOT_ID},
    combat::{Grid, GridItem, Hit, clear_shot},
    nav::{Nav, NavScratch},
    net::NetIds,
    player::{AimRecoil, Arsenal, Health, LocalPlayer, Player, PlayerInput, ReloadMode, buttons, ground_under, stance},
    session::{Content, Map, MatchEntity, Statics, player_bundle},
    sim_dt,
    state::{CommandEvent, FxEvent, MatchPhase, MatchState, Phase, PlayerCommand, Rules, SimRng},
    weapons::grant_weapon,
};
use bevy::{platform::collections::HashMap, prelude::*};
use std::collections::VecDeque;
use oz_core::{
    arsenal::{GunClass, ModKind, WeaponState},
    collide::{Aabb, StaticWorld},
    content::Catalog,
    kit::gun,
    synth::Sfx,
    worldgen::{HordeLayout, World as GameMap},
};
use serde::{Deserialize, Serialize};

pub use oz_core::worldgen::perk_id as perk_ids;

/// Perks: ids, names and prices. The effects live in [`perk_effects`] and around the module.
pub mod perk {
    use oz_core::model::Paint;
    pub use oz_core::worldgen::perk_id::*;
    pub const COUNT: usize = 7;
    pub const NAMES: [&str; COUNT] = ["IRON HIDE", "QUICKFIX", "HAIR TRIGGER", "PATCH-UP", "FLEETFOOT", "SPARE SOCKET", "SCRAP MAGNET"];
    pub const BLURBS: [&str; COUNT] = [
        "Plating: take two and a half times the punishment",
        "Reload nearly twice as fast",
        "Fire a third faster, hit a fifth harder",
        "Revive teammates twice as fast. Alone: get yourself back up",
        "Run and walk faster",
        "Carry a third gun",
        "Kills pay half again; power-ups turn up twice as often",
    ];
    pub const PRICES: [u32; COUNT] = [2500, 3000, 2000, 1500, 2000, 4000, 2500];
    /// Two-letter badges for the HUD.
    pub const SHORT: [&str; COUNT] = ["IH", "QF", "HT", "PU", "FF", "SS", "SM"];
    pub const COLORS: [Paint; COUNT] = [Paint::Red, Paint::Green, Paint::Gold, Paint::Blue, Paint::Coral, Paint::Violet, Paint::Teal];
    /// Most perks one robot can hold.
    pub const MAX: u32 = 4;
}

/// `PlayerCommand::Mode` codes the horde director understands.
pub mod act {
    /// Use whatever you are at: buy, open, take, switch on.
    pub const USE: u8 = 40;
    /// Use is held (sent a few times a second): revive, rebuild boards.
    pub const HOLD: u8 = 41;
    /// Downed survivor ends their current life.
    pub const GIVE_UP: u8 = 42;
    /// Toggle readiness for the next wave.
    pub const READY: u8 = 43;
}

/// The mods the mod bench sells (repair and scavenger belong to the other game).
pub const HORDE_MODS: [ModKind; 9] = [ModKind::Heavy, ModKind::Capacitor, ModKind::Arc, ModKind::Frost, ModKind::Venom, ModKind::Split, ModKind::Blaze, ModKind::Drum, ModKind::Quickdraw];

/// Points for the next level of a mod already at `level` (0: fitting it).
pub fn mod_price(level: u8) -> u32 {
    [1500, 3000, 5000].get(level as usize).copied().unwrap_or(5000)
}

/// Catalog enemy indices the horde mode expects.
pub mod kind {
    pub const HUSK: u16 = 0;
    pub const BRUTE: u16 = 1;
    pub const CRAWLER: u16 = 2;
    /// Overcharged: sprints, and bursts when scrapped (hurting robots and husks close by).
    pub const VOLT: u16 = 3;
    /// Lanky and quick: climbs anything, and pounces from a few metres out.
    pub const LEAPER: u16 = 4;
    /// Hangs back and lobs globs of burning acid.
    pub const SPITTER: u16 = 5;
    /// Its scream whips every husk near it into a frenzy.
    pub const SHRIEKER: u16 = 6;
    /// The boss every tenth round: a hulking armoured husk with a screen for a weak point,
    /// that slams the floor when robots crowd it.
    pub const JUGGERNAUT: u16 = 7;
    /// How many kinds the horde mode knows.
    pub const COUNT: u16 = 8;
    /// Names for the HUD.
    pub const NAMES: [&str; COUNT as usize] = ["HUSK", "SLAG BRUTE", "CRAWLER", "VOLT HUSK", "LEAPER", "SPITTER", "SHRIEKER", "JUGGERNAUT"];

    /// The big, heavy kinds: no stagger, hard to shove, slow to swing.
    pub fn heavy(kind: u16) -> bool {
        kind == BRUTE || kind == JUGGERNAUT
    }
}

/// Every this many rounds, the juggernaut comes.
pub const BOSS_EVERY: u16 = 10;
/// The juggernaut's slam: how far it reaches, what it does at the middle, and how often.
pub const SLAM_RADIUS: f32 = 4.5;
pub const SLAM_DAMAGE: f32 = 55.0;
const SLAM_EVERY: (f32, f32) = (5.5, 7.5);
/// What every survivor earns when a juggernaut falls.
pub const BOSS_BONUS: u32 = 1500;

/// Special rounds: now and then from round 8, a round with a twist (never two in a row,
/// never on a brute or boss round).
pub mod special {
    pub const NONE: u8 = 0;
    /// The lights fail: darker than ever.
    pub const BLACKOUT: u8 = 1;
    /// Half as many again, all leapers and crawlers, frailer.
    pub const SWARM: u8 = 2;
    /// Every husk is a volt husk.
    pub const VOLTAGE: u8 = 3;
    /// They come in already frenzied.
    pub const FRENZY: u8 = 4;
    pub const COUNT: u8 = 5;
    pub const NAMES: [&str; COUNT as usize] = ["", "BLACKOUT", "SWARM", "VOLTAGE", "FRENZY"];
    pub const BLURBS: [&str; COUNT as usize] = ["", "THE LIGHTS ARE OUT", "LEAPERS AND CRAWLERS, AND LOTS OF THEM", "EVERY HUSK IS OVERCHARGED", "THEY COME IN SCREAMING"];
}
/// The first round a special round can be.
pub const SPECIAL_ROUND: u16 = 8;

/// The map's quest, after its curios are woken: a ritual at the altar, held against the
/// horde, that blesses the squad.
pub mod quest {
    /// Curios still sleeping.
    pub const CURIOS: u8 = 0;
    /// Curios woken: the altar waits for someone to start the ritual.
    pub const ALTAR: u8 = 1;
    /// The ritual is running: stand by the altar until it fills.
    pub const RITUAL: u8 = 2;
    /// Blessed.
    pub const DONE: u8 = 3;
}
/// How long the ritual takes with someone at the altar, and how near they must stand.
pub const RITUAL_SECONDS: f32 = 45.0;
pub const RITUAL_RADIUS: f32 = 5.0;
/// What the blessing pays each survivor.
pub const BLESSING_POINTS: u32 = 5000;

/// The round each special husk first turns up.
pub const LEAPER_ROUND: u16 = 3;
pub const SPITTER_ROUND: u16 = 4;
pub const SHRIEKER_ROUND: u16 = 7;
/// A spitter's glob: how far its splash reaches, and what it does.
pub const ACID_RADIUS: f32 = 1.8;
pub const ACID_DAMAGE: f32 = 26.0;
const ACID_GRAVITY: f32 = 9.0;
/// A shriek: how far it carries, and how long the frenzy lasts.
pub const SHRIEK_RADIUS: f32 = 14.0;
pub const FRENZY_SECONDS: f32 = 6.0;
/// A leaper's pounce: from how far, and its claws on landing.
pub const POUNCE_RANGE: (f32, f32) = (3.0, 8.5);

/// A volt husk's burst: reach, and what it does to robots and to other husks.
pub const VOLT_RADIUS: f32 = 3.2;
pub const VOLT_PLAYER_DAMAGE: f32 = 45.0;
pub const VOLT_HUSK_DAMAGE: f32 = 900.0;

/// Power-ups husks drop.
pub mod drop {
    pub const AMMO: u8 = 0;
    pub const DOUBLE: u8 = 1;
    pub const INSTA: u8 = 2;
    pub const NUKE: u8 = 3;
    /// Every window boarded up again, and points for the trouble.
    pub const LOCKDOWN: u8 = 4;
    /// Points for everyone.
    pub const HAUL: u8 = 5;
    /// The salvage crate for next to nothing, for a while.
    pub const CLEARANCE: u8 = 6;
    /// Flashbangs instead of frags, for the rest of the round: husks caught facing one reel about dazed.
    pub const FLASH: u8 = 7;
    pub const COUNT: u8 = 8;
    pub const NAMES: [&str; COUNT as usize] = ["FULL LOAD", "DOUBLE SCRAP", "KILLSWITCH", "MELTDOWN", "LOCKDOWN", "SCRAP HAUL", "CLEARANCE", "FLASH PACK"];
    /// What each does, for the pickup notice.
    pub const BLURBS: [&str; COUNT as usize] = [
        "every gun topped up",
        "points count double",
        "every hit is a kill",
        "every husk scrapped",
        "every window boarded",
        "500 points each",
        "the crate for 10 points",
        "flashbangs for everyone this round",
    ];
    /// How often each turns up (relative).
    pub const WEIGHTS: [u32; COUNT as usize] = [4, 3, 2, 2, 2, 2, 1, 3];
}

pub const START_POINTS: u32 = 500;
pub const CRATE_PRICE: u32 = 950;
/// The crate's price while a clearance runs.
pub const SALE_PRICE: u32 = 10;
pub const FORGE_PRICE: u32 = 5000;
pub const UPGRADED_AMMO: u32 = 2500;
pub const PLANKS: u8 = 6;
/// Seconds of holding Use on the generator to bring the power back.
pub const CRANK_SECONDS: f32 = 5.0;
/// Arc grates: price, how long one runs, how long it then needs to cool down, and what it
/// does to a husk standing on it (per second).
pub const TRAP_PRICE: u32 = 1000;
pub const TRAP_SECONDS: f32 = 25.0;
pub const TRAP_COOLDOWN: f32 = 45.0;
pub const TRAP_DPS: f32 = 2500.0;
/// Relay beacons: points for switching one on, and for everyone once all of them are.
pub const RELAY_POINTS: u32 = 250;
pub const RELAY_BONUS: u32 = 1500;
/// Seconds a downed robot lasts without help.
pub const BLEED: f32 = 30.0;
const REVIVE: f32 = 4.0;
const REST: f32 = 10.0;
pub const READY_COUNTDOWN: f32 = 2.0;
/// How light the horde night is: dark enough for torches, light enough to see the husks coming.
const NIGHT_LIGHT: f32 = 0.3;
const FIRST_REST: f32 = 6.0;
const POWERUP_SECONDS: f32 = 30.0;
const REPAIR_EVERY: f32 = 0.9;
const REPAIR_CAP: u32 = 500;
/// Crate phases.
pub mod crate_phase {
    pub const IDLE: u8 = 0;
    pub const ROLLING: u8 = 1;
    pub const OFFER: u8 = 2;
    pub const LEAVING: u8 = 3;
}
/// Reforge phases.
pub mod forge_phase {
    pub const IDLE: u8 = 0;
    pub const WORKING: u8 = 1;
    pub const OFFER: u8 = 2;
}
/// Crate roll result meaning "it moves".
pub const MOVES: u8 = 255;
pub const NOBODY: u8 = 255;

/// One player's run: points, stats, perks and whether they are down.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Survivor {
    pub id: u8,
    pub points: u32,
    pub kills: u16,
    pub headshots: u16,
    pub downs: u16,
    pub revives: u16,
    /// Bitmask of [`perk`] ids.
    pub perks: u8,
    pub down: bool,
    /// Seconds of bleeding left while down.
    pub bleed: f32,
    /// Revive progress, 0..1, and who is doing it.
    pub revive: f32,
    pub reviver: u8,
    /// Bled out: back next round.
    pub out: bool,
    /// Patch-up alone: seconds until the robot gets itself up.
    pub self_revive: f32,
    pub self_revives: u8,
    /// Weapon in hand when it went down, and whether the pistol it was given is borrowed.
    pub held: u8,
    pub borrowed: bool,
    /// The gun the spare socket holds (lost with the perk).
    pub third: Option<u8>,
    /// Points from boarding windows this round (capped).
    pub repaired: u32,
    /// Ready to finish preparing and start the next wave.
    pub ready: bool,
    /// Limbs shot off husks, for the run's summary.
    pub limbs: u16,
    /// Blessed by the map's ritual: room for one more perk.
    pub blessed: bool,
}

impl Survivor {
    pub fn new(id: u8) -> Self {
        Self { id, points: START_POINTS, reviver: NOBODY, held: gun::PISTOL as u8, ..default() }
    }

    pub fn has(&self, perk: u8) -> bool {
        self.perks & (1 << perk) != 0
    }

    /// How many perks this survivor has room for.
    pub fn perk_room(&self) -> u32 {
        perk::MAX + self.blessed as u32
    }
}

/// A power-up lying where a husk fell.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Drop {
    pub kind: u8,
    pub at: Vec3,
    pub ttl: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaveSummary {
    pub number: u16,
    pub husks: u16,
    pub seconds: u32,
}

/// The replicated horde state (part of [`MatchState`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HordeState {
    pub round: u16,
    /// Seconds until the next round (between rounds); 0 while one is on.
    pub rest: f32,
    /// Husks still to come this round plus those standing.
    pub left: u16,
    pub survivors: Vec<Survivor>,
    /// Bitmask of opened doors.
    pub doors: u64,
    /// Boards left on each window.
    pub planks: Vec<u8>,
    pub power: bool,
    pub crate_at: u8,
    pub crate_phase: u8,
    pub crate_timer: f32,
    pub crate_weapon: u8,
    pub crate_for: u8,
    pub forge_phase: u8,
    pub forge_timer: f32,
    /// The upgraded weapon being made (catalog index).
    pub forge_weapon: u8,
    pub forge_for: u8,
    pub drops: Vec<Drop>,
    /// Seconds of double points and of one-hit kills left.
    pub double: f32,
    pub insta: f32,
    /// Seconds of the crate on clearance left.
    pub sale: f32,
    pub kills: u32,
    /// How far the generator has been cranked (0..1) while the power is still off.
    pub charge: f32,
    /// Per arc grate: seconds of running left (> 0), of cooling down (< 0), or ready (0).
    pub traps: Vec<f32>,
    /// Bitmask of relay beacons switched on.
    pub relays: u8,
    /// Bitmask of the wonder weapon's parts picked up.
    pub parts: u8,
    /// Bitmask of the map's hidden curios shot so far.
    pub curios: u8,
    pub cleared: Option<WaveSummary>,
    /// This round's twist (see [`special`]).
    pub special: u8,
    /// Where the map's quest stands (see [`quest`]), and the ritual's progress (0..1).
    pub quest: u8,
    pub ritual: f32,
    /// The juggernauts' health left, together (0..1), while any is up; 0 otherwise.
    pub boss: f32,
    /// Juggernauts scrapped this run.
    pub bosses: u16,
}

impl HordeState {
    pub fn survivor(&self, id: u8) -> Option<&Survivor> {
        self.survivors.iter().find(|s| s.id == id)
    }

    pub fn survivor_mut(&mut self, id: u8) -> Option<&mut Survivor> {
        self.survivors.iter_mut().find(|s| s.id == id)
    }

    pub fn is_down(&self, id: u8) -> bool {
        self.survivor(id).is_some_and(|s| s.down)
    }

    pub fn door_open(&self, index: usize) -> bool {
        self.doors & (1 << index) != 0
    }

    pub fn relay_on(&self, index: usize) -> bool {
        self.relays & (1 << index) != 0
    }

    /// An arc grate's state: (running, seconds left of running or cooling).
    pub fn trap(&self, index: usize) -> (bool, f32) {
        let t = self.traps.get(index).copied().unwrap_or(0.0);
        (t > 0.0, t.abs())
    }

    /// What the salvage crate costs right now.
    pub fn crate_price(&self) -> u32 {
        if self.sale > 0.0 { SALE_PRICE } else { CRATE_PRICE }
    }

    /// Points, doubled while the power-up lasts.
    pub fn earn(&mut self, id: u8, base: u32) {
        let amount = if self.double > 0.0 { base.saturating_mul(2) } else { base };
        if let Some(s) = self.survivor_mut(id) {
            s.points = s.points.saturating_add(amount);
        }
    }

    fn pay(&mut self, id: u8, price: u32) -> bool {
        match self.survivor_mut(id) {
            Some(s) if s.points >= price => {
                s.points -= price;
                true
            }
            _ => false,
        }
    }
}

/// Run condition: a horde match is on.
pub fn horde(rules: Option<Res<Rules>>) -> bool {
    rules.is_some_and(|r| r.horde)
}

fn playing(state: Option<Res<MatchState>>) -> bool {
    state.is_some_and(|state| state.phase != Phase::Lobby)
}

/// The upgraded twin of a base weapon (catalogs for this mode hold the base guns, then their
/// reforged versions in the same order).
pub fn upgraded(catalog: &Catalog, weapon: usize) -> Option<usize> {
    let half = catalog.weapons.len() / 2;
    (weapon < half).then_some(weapon + half)
}

pub fn is_upgraded(catalog: &Catalog, weapon: usize) -> bool {
    weapon >= catalog.weapons.len() / 2
}

/// The base gun of a weapon (itself if it is not upgraded).
pub fn base_of(catalog: &Catalog, weapon: usize) -> usize {
    let half = catalog.weapons.len() / 2;
    if weapon >= half { weapon - half } else { weapon }
}

/// How many husks a round sends, for `players` in the squad.
pub fn round_size(round: u16, players: usize) -> u32 {
    let base = match round {
        0 => 0.0,
        1 => 6.0,
        2 => 8.0,
        3 => 13.0,
        4 => 18.0,
        5 => 24.0,
        r => 24.0 + 5.0 * (r - 5) as f32,
    };
    (base * (1.0 + 0.5 * players.saturating_sub(1) as f32)).min(240.0) as u32
}

/// A husk's health in a round.
pub fn husk_health(round: u16) -> f32 {
    if round < 10 { 150.0 + 100.0 * (round.max(1) - 1) as f32 } else { 950.0 * 1.1f32.powi(round as i32 - 9) }
}

/// Most husks up at once.
fn max_alive(players: usize) -> usize {
    (16 + 4 * players).min(32)
}

/// What a husk is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase2 {
    /// Walking up to a window from outside.
    Approach { window: u8 },
    /// Tearing boards off a window.
    Tear { window: u8 },
    /// Climbing in through a window.
    Climb { window: u8, t: f32 },
    /// Inside: after the nearest robot.
    Hunt,
}

/// The fraction of the swipe animation where the claws hit.
pub const SWIPE_IMPACT: f32 = 0.6;

#[derive(Clone, Copy, Debug)]
struct Swipe {
    target: Entity,
    progress: f32,
}

/// A husk's brain (authority only; clients see an `Enemy`).
#[derive(Component, Clone, Debug)]
pub struct Husk {
    pub phase: Phase2,
    pub speed: f32,
    path: VecDeque<Vec3>,
    repath: f32,
    target: Option<Entity>,
    retarget: f32,
    swipe: Option<Swipe>,
    cooldown: f32,
    /// Stuck check: where it was, and when it was last checked.
    last: Vec3,
    check: f32,
    tear: f32,
    /// Damage soaked by the legs: enough and it goes down to its hands.
    legs: f32,
    pub crawl: bool,
    /// Where along the window it stands to tear at the boards (metres off the middle).
    lane: f32,
    /// Stuck on a corner: seconds of stepping sideways left, and which way.
    dodge: f32,
    dodge_side: f32,
    /// Hauling itself up onto something its robot stands on: from, to, the top it goes
    /// over, and how far along (0..1).
    scale: Option<(Vec3, Vec3, f32, f32)>,
    /// A leaper's pounce: from, to, its target, and how far along (below 0: coiling).
    pounce: Option<(Vec3, Vec3, Entity, f32)>,
    /// Seconds until its special move (pounce, spit, shriek) is ready again.
    ability: f32,
    /// Seconds of frenzy left (a shrieker's scream): faster, and swinging sooner.
    pub frenzy: f32,
    /// Damage soaked by each limb (left arm, right arm, left leg, right leg): enough and it
    /// comes off.
    wounds: [f32; 4],
    /// Seconds rocked back on its heels by a heavy hit, and the shove still carrying it.
    stagger: f32,
    shove: Vec2,
    /// Seconds reeling, blinded by a flash.
    pub daze: f32,
    /// Seconds left of its special move's animation (a spit, a shriek, a slam).
    cast: f32,
    /// A juggernaut's slam on its way down: seconds until it lands.
    slam: f32,
    /// The watchdog: where it was when it last got anywhere (or landed a blow), seconds since,
    /// and how many times it has been helped along since its last blow.
    anchor: Vec3,
    pub idle: f32,
    helped: u8,
}

/// Seconds a husk may get nowhere before it is helped: with a robot close by, it goes over
/// whatever is between them; far off, it comes in again elsewhere. So no husk is ever stuck for
/// good (a round always ends), and no corner of a map is out of their reach.
pub const HUSK_LUNGE: f32 = 7.0;
pub const HUSK_GIVE_UP: f32 = 13.0;
/// The same for one outside, tearing at a window (others may be ahead of it).
pub const HUSK_WAIT: f32 = 50.0;

/// Highest thing a husk hauls itself up onto, above its feet (a little more than a robot
/// can vault, so wherever a robot can climb, a husk can follow).
pub const HUSK_CLIMB: f32 = 1.5;

/// Tallest step a husk walks straight up, the same as the nav grid's (so every path it plans,
/// it can walk).
pub const HUSK_STEP: f32 = 0.65;

impl Husk {
    fn new(phase: Phase2, speed: f32) -> Self {
        Self { phase, speed, path: VecDeque::new(), repath: 0.0, target: None, retarget: 0.0, swipe: None, cooldown: 0.5, last: Vec3::ZERO, check: 4.0, tear: 0.6, legs: 0.0, crawl: false, lane: 0.0, dodge: 0.0, dodge_side: 1.0, scale: None, pounce: None, ability: 2.0, frenzy: 0.0, wounds: [0.0; 4], stagger: 0.0, shove: Vec2::ZERO, daze: 0.0, cast: 0.0, slam: 0.0, anchor: Vec3::ZERO, idle: 0.0, helped: 0 }
    }
}

/// A bot squadmate's brain (alongside the engine's `Bot`, whose inputs it overrides).
#[derive(Component, Default)]
pub struct HordeBot {
    path: VecDeque<Vec3>,
    repath: f32,
    goal: Vec3,
    unreachable: Option<(Vec3, f32)>,
    aim: Vec2,
    look: crate::bots::BotLook,
    recoil: AimRecoil,
    pulse: bool,
    /// Seconds before it presses Use at a wall buy again.
    use_wait: f32,
    /// A grenade on its way: seconds of cooking left, where it goes, and how long until it
    /// thinks about throwing another.
    throw: f32,
    throw_at: Vec3,
    throw_wait: f32,
    /// Seconds spent at an errand's spot without it being usable from there.
    fumble: f32,
    /// The husk it is shooting at: it finishes one before turning to the next.
    mark: Option<Entity>,
    /// Where it was last frame, seconds of trying to walk and getting nowhere, and which side
    /// it steps round to.
    last: Vec3,
    stuck: f32,
    side: f32,
    /// The rest (round number) it last bought a door in.
    door_round: u16,
}

/// A husk as the bots see it: where it stands, its body to shoot at, and what it is up to.
struct Mark {
    entity: Entity,
    at: Vec3,
    body: [(Vec3, f32); 3],
    pose: u8,
}

/// Something for a bot squadmate to go and use: stand at `at`, look along `-face`, and press
/// (or hold) Use on `want` - with `weapon` in hand, or buying an `enhance` level at the bench.
#[derive(Clone, Copy, Debug)]
struct Errand {
    at: Vec3,
    face: Vec2,
    want: Interact,
    hold: bool,
    weapon: Option<u8>,
    enhance: Option<oz_core::weapon_progression::UpgradeTrack>,
}

/// Where a closed door stands (on every machine), and the boards on a window.
#[derive(Component)]
pub struct DoorBlock(pub usize);

#[derive(Component)]
pub struct WindowBlock(pub usize);

/// The husks' navigation grid, rebuilt as doors open (authority).
#[derive(Resource)]
pub struct HordeNav {
    pub nav: Nav,
    pub doors: u64,
    scratch: NavScratch,
}

impl HordeNav {
    pub fn build(map: &GameMap, layout: &HordeLayout, doors: u64) -> Self {
        let mut statics = StaticWorld::new(map.recipe.half_extent);
        for aabb in map.solids() {
            statics.add(aabb);
        }
        for (i, door) in layout.doors.iter().enumerate() {
            if doors & (1 << i) == 0 {
                statics.add(door.aabb);
            }
        }
        Self { nav: Nav::build(map, &statics), doors, scratch: NavScratch::default() }
    }

    pub fn path(&mut self, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
        self.nav.path(&mut self.scratch, from, to)
    }

    /// A husk's path: right to its robot, or when its robot is up on something nothing walks
    /// onto, to the floor beside it, close enough to climb up or claw.
    pub fn hunt(&mut self, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
        self.nav.path_toward(&mut self.scratch, from, to, HUSK_CLIMB)
    }
}

/// A spitter's glob of acid in flight.
#[derive(Clone, Copy, Debug)]
struct Glob {
    at: Vec3,
    velocity: Vec3,
    life: f32,
}

/// The special husks a round sends, by kind: none before each one's first round, then a
/// growing share of the round.
pub fn special_counts(round: u16, size: u32) -> [(u16, u32); 3] {
    let share = |first: u16, start: f32, step: f32, most: f32| -> u32 {
        if round < first {
            0
        } else {
            ((size as f32 * (start + step * (round - first) as f32).min(most)).round() as u32).max(1)
        }
    };
    let shriekers = if round < SHRIEKER_ROUND { 0 } else { 1 + (round - SHRIEKER_ROUND) as u32 / 5 };
    [(kind::LEAPER, share(LEAPER_ROUND, 0.05, 0.012, 0.14)), (kind::SPITTER, share(SPITTER_ROUND, 0.04, 0.01, 0.1)), (kind::SHRIEKER, shriekers)]
}

/// Authority bookkeeping that never leaves the host.
#[derive(Resource, Default)]
pub struct Horde {
    /// Husks (and brutes) still to send this round.
    queue: u32,
    brutes: u32,
    spawn_timer: f32,
    /// Seconds each player's Use counts as held.
    hold: HashMap<u8, f32>,
    repair_timer: HashMap<u8, f32>,
    help_requested: HashMap<u8, f32>,
    crate_rolls: u32,
    /// What the crate's current roll was paid (refunded if it moves on).
    crate_paid: u32,
    drops: u8,
    /// Kills since the last power-up (one is sure to come after enough of them).
    since_drop: u32,
    last_drop: u8,
    /// Volt husks still to send this round.
    volts: u32,
    /// Bursts to set off (where, and whose kill set it off).
    bursts: Vec<(Vec3, Option<u8>)>,
    /// Special husks (leapers, spitters, shriekers) still to send this round.
    specials: Vec<u16>,
    /// Acid globs in flight (the replicated projectile is only their look).
    globs: Vec<Glob>,
    /// Shrieks this frame: everything near them goes into a frenzy.
    shrieks: Vec<Vec3>,
    bots: bool,
    /// Juggernauts still to send this round, and the slams going off this frame.
    bosses: u32,
    slams: Vec<Vec3>,
    /// Juggernauts' health together when they came, for the HUD's bar.
    boss_max: f32,
    /// The round whose start has been handled (respawns, grenades).
    started: u16,
    wave_size: u16,
    wave_started_at: f32,
}

impl Horde {
    /// A bot holding Use (bots have no keyboard).
    pub fn hold(&mut self, id: u8) {
        self.hold.insert(id, 0.3);
    }

    fn holding(&self, id: u8) -> bool {
        self.hold.get(&id).is_some_and(|t| *t > 0.0)
    }
}

pub struct HordePlugin;

impl Plugin for HordePlugin {
    fn build(&self, app: &mut App) {
        use crate::{bots, combat, enemy, lagcomp, player, weapons};
        let authority = crate::authority;
        app.init_resource::<Horde>()
            .add_systems(OnEnter(MatchPhase::Active), (setup_horde, spawn_blocks).chain().run_if(horde))
            .add_systems(Update, (sync_blocks, downed_controls.after(SimSet::Receive).before(player::move_players)).run_if(in_state(MatchPhase::Active)).run_if(horde))
            .add_systems(Update, horde_commands.in_set(SimSet::Orders).after(crate::orders::process_commands).run_if(horde).run_if(playing))
            .add_systems(Update, hit_spheres.in_set(SimSet::Logic).after(combat::rebuild_grid).before(lagcomp::record_history).run_if(horde))
            .add_systems(Update, horde_bots.in_set(SimSet::Logic).after(bots::drive_bots).before(bots::hazards::evade).run_if(horde).run_if(playing))
            .add_systems(Update, (rounds, survivors, husk_reactions, husk_brains).chain().in_set(SimSet::Logic).after(enemy::act).run_if(horde).run_if(playing))
            .add_systems(Update, perk_effects.in_set(SimSet::Logic).after(weapons::fire_weapons).run_if(horde))
            .add_systems(Update, score_hits.in_set(SimSet::Resolve).before(combat::resolve_hits).run_if(horde).run_if(authority))
            .add_systems(Update, curios.in_set(SimSet::Logic).after(weapons::fire_weapons).run_if(horde).run_if(playing).run_if(authority))
            .add_systems(Update, ritual.in_set(SimSet::Logic).run_if(horde).run_if(playing).run_if(authority));
    }
}

/// Authority: a fresh run.
fn setup_horde(mut commands: Commands, role: Res<crate::state::NetRole>, map: Res<Map>, mut state: ResMut<MatchState>, mut horde: ResMut<Horde>) {
    let Some(layout) = map.horde.as_deref() else { return };
    *horde = Horde { last_drop: NOBODY, ..default() };
    // Every machine moves its own robots, so every machine knows where they may stand.
    let everywhere = HordeNav::build(&map, layout, u64::MAX);
    let from = Vec3::new(map.spawn.x, layout.ground, map.spawn.y);
    commands.insert_resource(crate::player::Perches { reach: everywhere.nav.reach_floors(from), ground: layout.ground });
    if *role == crate::state::NetRole::Client {
        return;
    }
    state.horde = HordeState { rest: FIRST_REST, planks: vec![PLANKS; layout.windows.len()], traps: vec![0.0; layout.traps.len()], crate_for: NOBODY, forge_for: NOBODY, ..default() };
    if state.phase != Phase::Lobby {
        state.phase = Phase::Night;
    }
    state.daylight = NIGHT_LIGHT;
    commands.insert_resource(HordeNav::build(&map, layout, 0));
}

/// Every machine: what blocks closed doors and windows (collision only; the client dresses them).
fn spawn_blocks(mut commands: Commands, map: Res<Map>) {
    let Some(layout) = map.horde.as_deref() else { return };
    for (i, door) in layout.doors.iter().enumerate() {
        let base = door.aabb.center - Vec3::Y * door.aabb.half.y;
        commands.spawn((MatchEntity, DoorBlock(i), crate::combat::Solid { half: door.aabb.half, yaw: door.aabb.yaw }, Transform::from_translation(base)));
    }
    for (i, window) in layout.windows.iter().enumerate() {
        let b = window.blocker();
        let base = b.center - Vec3::Y * b.half.y;
        commands.spawn((MatchEntity, WindowBlock(i), crate::combat::Solid { half: b.half, yaw: b.yaw }, Transform::from_translation(base)));
    }
}

/// Every machine: opened doors stop blocking.
fn sync_blocks(mut commands: Commands, state: Res<MatchState>, doors: Query<(Entity, &DoorBlock)>) {
    for (entity, door) in &doors {
        if state.horde.door_open(door.0) {
            commands.entity(entity).despawn();
        }
    }
}

/// Every machine, for the robots it moves: a downed robot crawls with its pistol; a new gun
/// comes straight to hand; after a revive, the gun it had comes back.
fn downed_controls(state: Res<MatchState>, content: Res<Content>, mut players: Query<(&Player, &mut PlayerInput, &Arsenal), Or<(With<LocalPlayer>, With<Bot>)>>, mut seen: Local<HashMap<u8, (bool, u8, u128)>>) {
    for (player, mut input, arsenal) in &mut players {
        let down = state.horde.is_down(player.id);
        let owned = arsenal.weapons.iter().enumerate().filter(|(_, w)| w.owned).fold(0u128, |m, (i, _)| m | (1 << i.min(127)));
        let (was_down, before, was_owned) = seen.get(&player.id).copied().unwrap_or((false, arsenal.current, owned));
        if down {
            input.stance = stance::PRONE;
            input.buttons &= !(buttons::SPRINT | buttons::JUMP | buttons::GEAR);
            input.weapon = gun::PISTOL as u8;
            seen.insert(player.id, (true, if was_down { before } else { arsenal.current }, owned));
            continue;
        }
        if was_down {
            // Up again: the gun it had, or whatever the host handed back.
            input.weapon = if arsenal.owns(before as usize) { before } else { arsenal.current };
            input.stance = stance::STAND;
        } else {
            let fresh = owned & !was_owned;
            if fresh != 0 {
                input.weapon = (127 - fresh.leading_zeros()) as u8;
            }
        }
        if !arsenal.owns(input.weapon as usize) && arsenal.owns(arsenal.current as usize) {
            input.weapon = arsenal.current;
        }
        let _ = &content;
        seen.insert(player.id, (false, input.weapon, owned));
    }
}

/// Husks are tall: the engine's grid holds one sphere at the feet, so add the chest and head.
fn hit_spheres(mut grid: ResMut<Grid>, husks: Query<(Entity, &Transform, &Enemy)>) {
    for (entity, transform, enemy) in &husks {
        for (center, radius) in body_spheres(enemy, transform).into_iter().skip(1) {
            grid.insert(GridItem { entity, pos: center, radius });
        }
    }
}

use crate::enemy::{Enemy, pose};

/// A husk's hit spheres: legs, chest, head (centre, radius), following what its body is
/// doing (the client draws it the same way): crouched to pounce, hopping on one leg, or
/// down on its hands.
pub fn body_spheres(enemy: &Enemy, transform: &Transform) -> [(Vec3, f32); 3] {
    use crate::player::limb;
    // At a window everything rears up into the opening to claw at the boards (a crawler hauls
    // itself up the wall; a legless husk props itself on the sill), so it can be shot through
    // the window rather than hiding under the sill. Climbing through, a legless husk is upright
    // too. Otherwise a husk on its hands is as low as a crawler.
    let tearing = enemy.pose & pose::TEAR != 0;
    let climbing = enemy.pose & pose::CLIMB != 0;
    let kind = if tearing && enemy.kind == kind::CRAWLER {
        kind::HUSK
    } else if enemy.pose & pose::CRAWL != 0 && !tearing && !climbing {
        kind::CRAWLER
    } else {
        enemy.kind
    };
    let mut spheres = standing_spheres(kind, transform);
    let forward = transform.rotation * Vec3::NEG_Z;
    let right = transform.rotation * Vec3::X;
    let shift = if enemy.pose & pose::COIL != 0 {
        // Crouched low and leaning in.
        Vec3::Y * -0.3 + forward * 0.15
    } else {
        // Missing a leg: down a little and leaning over the missing side.
        match enemy.limbs & limb::LEGS {
            limb::LEFT_LEG => Vec3::Y * -0.08 - right * 0.12,
            limb::RIGHT_LEG => Vec3::Y * -0.08 + right * 0.12,
            _ => Vec3::ZERO,
        }
    };
    if kind != kind::CRAWLER {
        spheres[1].0 += shift;
        spheres[2].0 += shift * 1.3;
    }
    spheres
}

fn standing_spheres(kind: u16, transform: &Transform) -> [(Vec3, f32); 3] {
    let p = transform.translation;
    let forward = transform.rotation * Vec3::NEG_Z;
    match kind {
        kind::BRUTE => [(p + Vec3::Y * 0.6, 0.6), (p + Vec3::Y * 1.55 + forward * 0.1, 0.62), (p + Vec3::Y * 2.25 + forward * 0.25, 0.3)],
        // A brute half as big again (the client draws it at 2.0 to the brute's 1.4).
        kind::JUGGERNAUT => [(p + Vec3::Y * 0.86, 0.86), (p + Vec3::Y * 2.2 + forward * 0.14, 0.88), (p + Vec3::Y * 3.2 + forward * 0.36, 0.42)],
        kind::CRAWLER => [(p + Vec3::Y * 0.35, 0.4), (p + Vec3::Y * 0.4 + forward * 0.45, 0.32), (p + Vec3::Y * 0.5 + forward * 0.9, 0.24)],
        _ => [(p + Vec3::Y * 0.42, 0.42), (p + Vec3::Y * 1.12 + forward * 0.08, 0.36), (p + Vec3::Y * 1.58 + forward * 0.18, 0.23)],
    }
}

/// Where a ray goes through a husk: its head, its legs, or neither; and which limb it
/// clipped, if any (a `limb` bit: a leg for a legs shot, an arm for a shot through the
/// edge of the chest).
fn struck_part(enemy: &Enemy, transform: &Transform, eye: Vec3, dir: Vec3) -> (bool, bool, u8) {
    use crate::player::limb;
    let [legs, chest, head] = body_spheres(enemy, transform);
    let hits = |(c, r): (Vec3, f32), grow: f32| crate::combat::ray_sphere(eye, dir, c, r + grow).is_some();
    let head_hit = hits(head, 0.06);
    let legs_hit = hits(legs, 0.0) && !hits(chest, 0.0);
    // Which side of the body the ray passes: its closest approach to the body's middle line.
    let side_of = |(c, _): (Vec3, f32)| {
        let along = (c - eye).dot(dir).max(0.0);
        let closest = eye + dir * along;
        (closest - c).dot(transform.rotation * Vec3::X)
    };
    let part = if head_hit {
        0
    } else if legs_hit {
        if side_of(legs) < 0.0 { limb::LEFT_LEG } else { limb::RIGHT_LEG }
    } else if hits(chest, 0.0) {
        let side = side_of(chest);
        if side.abs() > chest.1 * 0.5 {
            if side < 0.0 { limb::LEFT_ARM } else { limb::RIGHT_ARM }
        } else {
            0
        }
    } else {
        0
    };
    (head_hit, legs_hit, part)
}

/// Something to use, near a player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Interact {
    WallBuy(usize),
    Door(usize),
    Perk(usize),
    Crate,
    CrateTake,
    Forge,
    ForgeTake,
    /// The gun bench: endless upgrades for the gun in hand.
    Bench,
    /// The mod bench: fit and level up mods on the gun in hand.
    ModBench,
    /// Hold: crank the generator.
    Power,
    /// Switch an arc grate on.
    Trap(usize),
    /// Switch a relay beacon on.
    Relay(usize),
    /// Pick up a part of the wonder weapon.
    Part(usize),
    /// Put the wonder weapon together (or take another), at the altar.
    Wonder,
    /// Start the map's ritual at the altar (once its curios are woken).
    Ritual,
    /// Hold: board a window back up.
    Repair(usize),
    /// Hold: get a downed teammate up.
    Revive(u8),
}

impl Interact {
    pub fn held(self) -> bool {
        matches!(self, Interact::Repair(_) | Interact::Revive(_) | Interact::Power)
    }
}

/// The thing a player at `feet` looking along `look` would use, if any. Shared by the host
/// (to act on Use) and the client (to show the prompt). `downed`: teammates that are down.
pub fn interaction(layout: &HordeLayout, state: &HordeState, me: u8, feet: Vec3, look: Vec3, downed: &[(u8, Vec3)]) -> Option<Interact> {
    if state.is_down(me) {
        return None;
    }
    let flat = Vec2::new(look.x, look.z).normalize_or_zero();
    // Candidates by tier (a downed teammate first, boards last), then by how well placed.
    let mut found: Vec<(u8, f32, Interact)> = Vec::new();
    let mut consider = |tier: u8, anchor: Vec3, reach: f32, what: Interact| {
        let to = anchor.xz() - feet.xz();
        let distance = to.length();
        if distance > reach || (anchor.y - feet.y).abs() > 1.6 {
            return;
        }
        // Roughly facing it (very close always counts).
        let facing = if distance < 0.9 { 1.0 } else { flat.dot(to / distance) };
        if facing < 0.1 {
            return;
        }
        found.push((tier, distance - facing, what));
    };
    for (id, at) in downed {
        if *id != me {
            consider(0, *at, 2.0, Interact::Revive(*id));
        }
    }
    let open = layout.open_zones(state.doors);
    let zone_open = |zone: u8| open & (1 << zone) != 0;
    for (i, buy) in layout.buys.iter().enumerate() {
        let n = Vec3::new(buy.normal.x, 0.0, buy.normal.y);
        let anchor = Vec3::new(buy.pos.x, feet.y, buy.pos.z) + n * 0.6;
        if zone_open(buy.zone) {
            consider(1, anchor, 1.7, Interact::WallBuy(i));
        }
    }
    for (i, door) in layout.doors.iter().enumerate() {
        if !state.door_open(i) {
            let c = door.aabb.center;
            consider(1, Vec3::new(c.x, feet.y, c.z), 2.3, Interact::Door(i));
        }
    }
    for (i, machine) in layout.perks.iter().enumerate() {
        consider(1, machine.pos, 1.6, Interact::Perk(i));
    }
    if let Some(spot) = layout.crates.get(state.crate_at as usize)
        && state.crate_phase != crate_phase::LEAVING
        && state.crate_phase != crate_phase::ROLLING
    {
        let take = state.crate_phase == crate_phase::OFFER;
        if !take || state.crate_for == me {
            consider(1, spot.pos, 1.7, if take { Interact::CrateTake } else { Interact::Crate });
        }
    }
    if let Some(forge) = layout.forge.as_ref() {
        match state.forge_phase {
            forge_phase::IDLE => consider(1, forge.pos, 1.7, Interact::Forge),
            forge_phase::OFFER if state.forge_for == me => consider(1, forge.pos, 1.7, Interact::ForgeTake),
            _ => {}
        }
    }
    if let Some(bench) = layout.bench.as_ref() {
        consider(1, bench.pos, 1.6, Interact::Bench);
    }
    if let Some(bench) = layout.mod_bench.as_ref() {
        consider(1, bench.pos, 1.6, Interact::ModBench);
    }
    if let Some(power) = layout.power.as_ref()
        && !state.power
    {
        consider(1, power.pos, 1.6, Interact::Power);
    }
    for (i, trap) in layout.traps.iter().enumerate() {
        if zone_open(trap.zone) {
            consider(1, trap.panel.pos, 1.6, Interact::Trap(i));
        }
    }
    for (i, relay) in layout.relays.iter().enumerate() {
        if zone_open(relay.zone) && !state.relay_on(i) {
            consider(1, relay.pos, 1.6, Interact::Relay(i));
        }
    }
    for (i, part) in layout.parts.iter().enumerate() {
        if zone_open(part.zone) && state.parts & (1 << i) == 0 {
            consider(1, part.pos, 1.7, Interact::Part(i));
        }
    }
    if let Some(altar) = layout.altar.as_ref()
        && zone_open(altar.zone)
    {
        // Once the curios are woken, the altar's first use is the ritual.
        consider(if state.quest == quest::ALTAR { 0 } else { 1 }, altar.pos, 1.7, if state.quest == quest::ALTAR { Interact::Ritual } else { Interact::Wonder });
    }
    for (i, window) in layout.windows.iter().enumerate() {
        if state.planks.get(i).is_some_and(|p| *p < PLANKS) && zone_open(window.zone) {
            consider(2, window.inside, 1.9, Interact::Repair(i));
        }
    }
    found.into_iter().min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))).map(|(_, _, what)| what)
}

/// What the prompt says for an interaction, and its price (if it costs anything).
pub fn describe(layout: &HordeLayout, state: &HordeState, catalog: &Catalog, me: u8, arsenal: &Arsenal, what: Interact, names: impl Fn(u8) -> String) -> (String, Option<u32>) {
    let survivor = state.survivor(me);
    let has = |p: u8| survivor.is_some_and(|s| s.has(p));
    let weapon_name = |i: usize| catalog.weapons.get(i).map_or("?", |w| w.name).to_string();
    match what {
        Interact::WallBuy(i) => {
            let buy = &layout.buys[i];
            let w = buy.weapon as usize;
            let up = upgraded(catalog, w);
            if up.is_some_and(|u| arsenal.owns(u)) {
                (format!("{} AMMO", weapon_name(up.unwrap_or(w))), Some(UPGRADED_AMMO))
            } else if buy.price == 0 {
                // The free pistol in the starting room: free to take, and free to refill.
                (format!("{} {} - FREE", if arsenal.owns(w) { "REFILL" } else { "TAKE" }, weapon_name(w)), None)
            } else if arsenal.owns(w) {
                (format!("{} AMMO", weapon_name(w)), Some(buy.price / 2))
            } else {
                (format!("BUY {}", weapon_name(w)), Some(buy.price))
            }
        }
        Interact::Door(i) => {
            let door = &layout.doors[i];
            (if door.debris { "CLEAR RUBBLE".to_string() } else { "OPEN DOOR".to_string() }, Some(door.price))
        }
        Interact::Perk(i) => {
            let p = layout.perks[i].kind;
            let name = perk::NAMES[p as usize];
            if has(p) {
                (format!("{name} - YOURS"), None)
            } else if !state.power && p != perk::PATCH_UP {
                (format!("{name} - NEEDS POWER"), None)
            } else if let Some(s) = survivor.filter(|s| s.perks.count_ones() >= s.perk_room()) {
                (format!("{name} - {} PERKS MAX", s.perk_room()), None)
            } else {
                (format!("{name} - {}", perk::BLURBS[p as usize]), Some(perk::PRICES[p as usize]))
            }
        }
        Interact::Crate => (if state.sale > 0.0 { "SALVAGE CRATE - CLEARANCE".to_string() } else { "SALVAGE CRATE".to_string() }, Some(state.crate_price())),
        Interact::CrateTake => (format!("TAKE {}", weapon_name(state.crate_weapon as usize)), None),
        Interact::Forge => {
            let current = arsenal.current as usize;
            if !state.power {
                ("REFORGE - NEEDS POWER".to_string(), None)
            } else if !arsenal.owns(current) {
                ("REFORGE - BRING A STOCK GUN".to_string(), None)
            } else if is_upgraded(catalog, current) {
                (format!("ENHANCE {}", weapon_name(current)), None)
            } else {
                (format!("REFORGE {}", weapon_name(current)), Some(FORGE_PRICE))
            }
        }
        Interact::ForgeTake => (format!("TAKE {}", weapon_name(state.forge_weapon as usize)), None),
        Interact::Bench => {
            let current = arsenal.current as usize;
            if arsenal.owns(current) { (format!("GUN BENCH - UPGRADE {}", weapon_name(current)), None) } else { ("GUN BENCH - HOLD A GUN".to_string(), None) }
        }
        Interact::ModBench => {
            let current = arsenal.current as usize;
            if arsenal.owns(current) { (format!("MOD BENCH - MODS FOR {}", weapon_name(current)), None) } else { ("MOD BENCH - HOLD A GUN".to_string(), None) }
        }
        Interact::Power => {
            if state.charge > 0.0 {
                (format!("CRANK THE GENERATOR - {:.0}%", state.charge * 100.0), None)
            } else {
                ("CRANK THE GENERATOR - RESTORES POWER".to_string(), None)
            }
        }
        Interact::Trap(i) => {
            let (running, left) = state.trap(i);
            if !state.power {
                ("ARC GRATE - NEEDS POWER".to_string(), None)
            } else if running {
                (format!("ARC GRATE - LIVE {:.0}", left.ceil()), None)
            } else if left > 0.0 {
                (format!("ARC GRATE - COOLING {:.0}", left.ceil()), None)
            } else {
                ("ARC GRATE - FRIES HUSKS ON IT".to_string(), Some(TRAP_PRICE))
            }
        }
        Interact::Relay(_) => {
            let on = state.relays.count_ones();
            (format!("SWITCH ON RELAY - {on}/{} ONLINE", layout.relays.len()), None)
        }
        Interact::Part(i) => (format!("TAKE {} - PART {} OF {}", PART_NAMES[i.min(2)], i + 1, layout.parts.len()), None),
        Interact::Ritual => ("BEGIN THE RITUAL - HOLD THE ALTAR AGAINST THE HORDE".to_string(), None),
        Interact::Wonder => {
            let found = state.parts.count_ones() as usize;
            let Some(wonder) = catalog.wonder else { return ("A STRANGE ALTAR".to_string(), None) };
            let name = weapon_name(wonder);
            if found < layout.parts.len() {
                (format!("{name} - {found}/{} PARTS FOUND", layout.parts.len()), None)
            } else if owns_wonder(catalog, arsenal) {
                (format!("{name} - YOURS"), None)
            } else {
                (format!("BUILD {name}"), Some(WONDER_PRICE))
            }
        }
        Interact::Repair(_) => ("REBUILD BARRICADE".to_string(), None),
        Interact::Revive(id) => (format!("REVIVE {}", names(id)), None),
    }
}

/// Puts a gun in a robot's hands, dropping the one held if its hands are full.
pub fn give_weapon(catalog: &Catalog, survivor: &mut Survivor, arsenal: &mut Arsenal, weapon: usize) {
    if weapon >= arsenal.weapons.len() {
        return;
    }
    let limit = if survivor.has(perk::SPARE_SOCKET) { 3 } else { 2 };
    let owned: Vec<usize> = (0..arsenal.weapons.len()).filter(|i| arsenal.owns(*i)).collect();
    let borrowed = survivor.borrowed && arsenal.current as usize == gun::PISTOL;
    if owned.len() >= limit && !borrowed {
        let drop = if arsenal.owns(arsenal.current as usize) { arsenal.current as usize } else { owned[owned.len() - 1] };
        arsenal.weapons[drop] = WeaponState::fresh(&catalog.weapons[drop]);
        if survivor.third == Some(drop as u8) {
            survivor.third = None;
        }
    } else if owned.len() + 1 == 3 {
        survivor.third = Some(weapon as u8);
    }
    arsenal.weapons[weapon] = WeaponState::fresh(&catalog.weapons[weapon]);
    grant_weapon(arsenal, &catalog.weapons, weapon);
    arsenal.current = weapon as u8;
    arsenal.reload = 0.0;
    arsenal.burst = 0;
}

/// Authority: acts on Use and keeps track of Use being held.
#[allow(clippy::too_many_arguments)]
fn horde_commands(
    time: Res<Time>,
    mut orders: MessageReader<CommandEvent>,
    map: Res<Map>,
    content: Res<Content>,
    mut state: ResMut<MatchState>,
    mut horde: ResMut<Horde>,
    mut rng: ResMut<SimRng>,
    mut players: Query<(&Player, &Transform, &PlayerInput, &mut Arsenal, &Health)>,
    mut fx: MessageWriter<FxEvent>,
) {
    let Some(layout) = map.horde.as_deref() else { return };
    let downed: Vec<(u8, Vec3)> = players.iter().filter(|(p, ..)| state.horde.is_down(p.id)).map(|(p, t, ..)| (p.id, t.translation)).collect();
    for order in orders.read() {
        let id = order.player;
        if state.over() {
            continue;
        }
        let mut fitting = None;
        let enhancement = match order.command {
            PlayerCommand::Mode(act::READY) => {
                let h = &mut state.horde;
                if h.rest > READY_COUNTDOWN && id < FIRST_BOT_ID
                    && players.iter().any(|(player, _, _, _, health)| player.id == id && health.alive())
                    && let Some(survivor) = h.survivor_mut(id).filter(|s| !s.down && !s.out)
                {
                    survivor.ready = !survivor.ready;
                }
                continue;
            }
            PlayerCommand::Mode(act::HOLD) => {
                horde.hold(id);
                continue;
            }
            PlayerCommand::Mode(act::GIVE_UP) => {
                if let Some(survivor) = state.horde.survivor_mut(id).filter(|survivor| survivor.down) {
                    survivor.bleed = 0.0;
                    survivor.self_revive = 0.0;
                }
                continue;
            }
            PlayerCommand::Mode(act::USE) => None,
            PlayerCommand::EnhanceWeapon { weapon, track, count } => Some((weapon, track, count)),
            PlayerCommand::FitMod { weapon, kind } => {
                fitting = Some((weapon, kind));
                None
            }
            _ => continue,
        };
        let Some((player, transform, input, mut arsenal, health)) = players.iter_mut().find(|(p, ..)| p.id == id) else { continue };
        if !health.alive() {
            continue;
        }
        if state.horde.is_down(id) {
            if enhancement.is_some() || fitting.is_some() {
                continue;
            }
            let now = time.elapsed_secs();
            if horde.help_requested.get(&id).is_none_or(|last| now - last >= 4.0) {
                horde.help_requested.insert(id, now);
                fx.write(FxEvent::notice(format!("{} NEEDS A REVIVE", player.name)));
            }
            continue;
        }
        horde.hold(id);
        let feet = transform.translation;
        let Some(what) = interaction(layout, &state.horde, id, feet, input.aim_dir(), &downed) else { continue };
        let deny = |fx: &mut MessageWriter<FxEvent>, why: &str| {
            fx.write(FxEvent::tell(id, why));
            fx.write(FxEvent::Cue { to: id, sfx: Sfx::UiDeny });
        };
        let bought = |fx: &mut MessageWriter<FxEvent>, at: Vec3| {
            fx.write(FxEvent::Cue { to: id, sfx: Sfx::Buy });
            fx.write(FxEvent::Sound { sfx: Sfx::Buy, at: Some(at) });
        };
        let h = &mut state.horde;
        if let Some((weapon, kind)) = fitting {
            let current = arsenal.current as usize;
            if what != Interact::ModBench || arsenal.current != weapon || !arsenal.owns(current) || !HORDE_MODS.contains(&kind) {
                deny(&mut fx, "TAKE THE GUN IN YOUR HANDS TO THE MOD BENCH");
                continue;
            }
            let level = arsenal.weapons[current].mod_level(kind);
            let mut trial = arsenal.weapons[current];
            if !trial.add_mod(kind) {
                deny(&mut fx, if level > 0 { "MOD AT MAX LEVEL" } else { "ALL THREE MOD SLOTS ARE FULL" });
                continue;
            }
            if !h.pay(id, mod_price(level)) {
                deny(&mut fx, "NOT ENOUGH POINTS");
                continue;
            }
            arsenal.weapons[current] = trial;
            bought(&mut fx, feet);
            fx.write(FxEvent::tell(id, format!("{} MOD LEVEL {}", kind.name(), level + 1)));
            continue;
        }
        if let Some((weapon, track, count)) = enhancement {
            let current = arsenal.current as usize;
            // The gun bench upgrades any gun; the reforge press only the reforged ones, with power.
            let at_bench = what == Interact::Bench;
            let at_press = what == Interact::Forge && h.power && is_upgraded(&content, current);
            if !(at_bench || at_press) || arsenal.current != weapon || !arsenal.owns(current) {
                deny(&mut fx, "TAKE THE GUN IN YOUR HANDS TO THE GUN BENCH");
                continue;
            }
            let current_level = arsenal.weapons[current].progression.unwrap_or_default();
            let Some(quote) = current_level.quote(track, count) else {
                deny(&mut fx, "NO UPGRADE AT THIS PRICE");
                continue;
            };
            if !h.pay(id, quote.cost) {
                deny(&mut fx, "NOT ENOUGH POINTS");
                continue;
            }
            arsenal.weapons[current].progression = Some(quote.after);
            bought(&mut fx, feet);
            fx.write(FxEvent::tell(id, format!("{} LEVEL {}", track.name(), quote.after.level(track))));
            continue;
        }
        match what {
            Interact::WallBuy(i) => {
                let buy = layout.buys[i];
                let w = buy.weapon as usize;
                let up = upgraded(&content, w).filter(|u| arsenal.owns(*u));
                if let Some(owned) = up.or(arsenal.owns(w).then_some(w)) {
                    let def = &content.weapons[owned];
                    let state_w = &arsenal.weapons[owned];
                    if state_w.reserve >= def.reserve {
                        deny(&mut fx, "AMMO FULL");
                        continue;
                    }
                    let price = if up.is_some() { UPGRADED_AMMO } else { buy.price / 2 };
                    if !h.pay(id, price) {
                        deny(&mut fx, "NOT ENOUGH POINTS");
                        continue;
                    }
                    arsenal.weapons[owned].reserve = def.reserve;
                    bought(&mut fx, buy.pos);
                } else {
                    if !h.pay(id, buy.price) {
                        deny(&mut fx, "NOT ENOUGH POINTS");
                        continue;
                    }
                    let Some(survivor) = h.survivor_mut(id) else { continue };
                    give_weapon(&content, survivor, &mut arsenal, w);
                    bought(&mut fx, buy.pos);
                }
            }
            Interact::Door(i) => {
                let door = layout.doors[i];
                if !h.pay(id, door.price) {
                    deny(&mut fx, "NOT ENOUGH POINTS");
                    continue;
                }
                h.doors |= 1 << i;
                fx.write(FxEvent::Sound { sfx: if door.debris { Sfx::Debris } else { Sfx::Build }, at: Some(door.aabb.center) });
                fx.write(FxEvent::Cue { to: id, sfx: Sfx::Buy });
            }
            Interact::Perk(i) => {
                let p = layout.perks[i].kind;
                let Some(s) = h.survivor(id) else { continue };
                if s.has(p) {
                    continue;
                }
                if !h.power && p != perk::PATCH_UP {
                    deny(&mut fx, "THE POWER IS OFF");
                    continue;
                }
                if s.perks.count_ones() >= s.perk_room() {
                    deny(&mut fx, "NO ROOM FOR ANOTHER PERK");
                    continue;
                }
                if !h.pay(id, perk::PRICES[p as usize]) {
                    deny(&mut fx, "NOT ENOUGH POINTS");
                    continue;
                }
                if let Some(s) = h.survivor_mut(id) {
                    s.perks |= 1 << p;
                }
                fx.write(FxEvent::tell(id, perk::NAMES[p as usize]));
                fx.write(FxEvent::Cue { to: id, sfx: Sfx::Streak });
                fx.write(FxEvent::Sound { sfx: Sfx::Buy, at: Some(layout.perks[i].pos) });
            }
            Interact::Crate => {
                if h.crate_phase != crate_phase::IDLE {
                    continue;
                }
                let price = h.crate_price();
                if !h.pay(id, price) {
                    deny(&mut fx, "NOT ENOUGH POINTS");
                    continue;
                }
                horde.crate_rolls += 1;
                horde.crate_paid = price;
                // It never wanders off while on clearance.
                let moves = layout.crates.len() > 1 && horde.crate_rolls > 3 && h.sale <= 0.0 && rng.0.chance(0.18);
                let h = &mut state.horde;
                h.crate_phase = crate_phase::ROLLING;
                h.crate_timer = 4.2;
                h.crate_for = id;
                h.crate_weapon = if moves { MOVES } else { roll_crate(&content, &arsenal, &mut rng) };
                if moves {
                    horde.crate_rolls = 0;
                }
                let at = layout.crates[h.crate_at as usize].pos;
                fx.write(FxEvent::Sound { sfx: Sfx::Medal, at: Some(at) });
            }
            Interact::CrateTake => {
                let weapon = h.crate_weapon as usize;
                if h.crate_phase != crate_phase::OFFER || h.crate_for != id || weapon >= content.weapons.len() {
                    continue;
                }
                h.crate_phase = crate_phase::IDLE;
                h.crate_for = NOBODY;
                let Some(survivor) = h.survivor_mut(id) else { continue };
                give_weapon(&content, survivor, &mut arsenal, weapon);
                fx.write(FxEvent::Cue { to: id, sfx: Sfx::Swap });
            }
            Interact::Forge => {
                let current = arsenal.current as usize;
                if !h.power {
                    deny(&mut fx, "THE POWER IS OFF");
                    continue;
                }
                let Some(up) = upgraded(&content, current).filter(|_| arsenal.owns(current)) else {
                    deny(&mut fx, "THAT GUN CANNOT BE REFORGED");
                    continue;
                };
                if !h.pay(id, FORGE_PRICE) {
                    deny(&mut fx, "NOT ENOUGH POINTS");
                    continue;
                }
                // The gun goes into the press.
                arsenal.weapons[current] = WeaponState::fresh(&content.weapons[current]);
                if let Some(next) = (0..arsenal.weapons.len()).find(|i| arsenal.owns(*i)) {
                    arsenal.current = next as u8;
                }
                h.forge_phase = forge_phase::WORKING;
                h.forge_timer = 4.5;
                h.forge_weapon = up as u8;
                h.forge_for = id;
                if let Some(forge) = layout.forge {
                    fx.write(FxEvent::Sound { sfx: Sfx::Build, at: Some(forge.pos) });
                }
            }
            // Use at a bench opens its menu on the player's own screen; buying comes as its own command.
            Interact::Bench | Interact::ModBench => {}
            Interact::ForgeTake => {
                if h.forge_phase != forge_phase::OFFER || h.forge_for != id {
                    continue;
                }
                let weapon = h.forge_weapon as usize;
                h.forge_phase = forge_phase::IDLE;
                h.forge_for = NOBODY;
                let Some(survivor) = h.survivor_mut(id) else { continue };
                give_weapon(&content, survivor, &mut arsenal, weapon);
                fx.write(FxEvent::Cue { to: id, sfx: Sfx::Streak });
            }
            Interact::Trap(i) => {
                let Some(trap) = layout.traps.get(i) else { continue };
                if !h.power {
                    deny(&mut fx, "THE POWER IS OFF");
                    continue;
                }
                if h.traps.get(i).is_none_or(|t| *t != 0.0) {
                    deny(&mut fx, "NOT READY");
                    continue;
                }
                if !h.pay(id, TRAP_PRICE) {
                    deny(&mut fx, "NOT ENOUGH POINTS");
                    continue;
                }
                h.traps[i] = TRAP_SECONDS;
                fx.write(FxEvent::tell(id, "ARC GRATE LIVE"));
                fx.write(FxEvent::Sound { sfx: Sfx::Radar, at: Some(trap.panel.pos) });
                fx.write(FxEvent::Cue { to: id, sfx: Sfx::Buy });
            }
            Interact::Relay(i) => {
                let Some(relay) = layout.relays.get(i).copied() else { continue };
                if h.relay_on(i) {
                    continue;
                }
                h.relays |= 1 << i;
                h.earn(id, RELAY_POINTS);
                let on = h.relays.count_ones() as usize;
                let all = layout.relays.len();
                fx.write(FxEvent::Sound { sfx: Sfx::Medal, at: Some(relay.pos) });
                if on < all {
                    fx.write(FxEvent::notice(format!("RELAY {on} OF {all} ONLINE")));
                } else {
                    // The whole network: points for everyone, and a power-up at the last beacon.
                    let ids: Vec<u8> = h.survivors.iter().map(|s| s.id).collect();
                    for who in ids {
                        h.earn(who, RELAY_BONUS);
                    }
                    let kind = pick_drop(horde.last_drop, &mut rng);
                    horde.last_drop = kind;
                    let h = &mut state.horde;
                    h.drops.push(Drop { kind, at: relay.pos + Vec3::new(relay.facing.x, 0.0, relay.facing.y) * 2.0 + Vec3::Y * 0.9, ttl: 40.0 });
                    fx.write(FxEvent::notice(format!("RELAY NETWORK ONLINE - {RELAY_BONUS} POINTS EACH")));
                    fx.write(FxEvent::Sound { sfx: Sfx::Streak, at: None });
                }
            }
            Interact::Part(i) => {
                let Some(part) = layout.parts.get(i).copied() else { continue };
                if h.parts & (1 << i) != 0 {
                    continue;
                }
                h.parts |= 1 << i;
                let found = h.parts.count_ones() as usize;
                fx.write(FxEvent::Sound { sfx: Sfx::Medal, at: Some(part.pos) });
                let name = content.wonder.and_then(|w| content.weapons.get(w)).map_or("THE WONDER WEAPON", |w| w.name);
                if found < layout.parts.len() {
                    fx.write(FxEvent::notice(format!("{} FOUND - {found} OF {} PARTS OF {name}", PART_NAMES[i.min(2)], layout.parts.len())));
                } else {
                    fx.write(FxEvent::notice(format!("EVERY PART FOUND - BUILD {name} AT THE ALTAR")));
                    fx.write(FxEvent::Sound { sfx: Sfx::Streak, at: None });
                }
            }
            Interact::Ritual => {
                if h.quest != quest::ALTAR {
                    continue;
                }
                h.quest = quest::RITUAL;
                h.ritual = 0.0;
                // The horde smells it: more of them, now.
                horde.queue += 8 + 2 * h.round as u32;
                fx.write(FxEvent::notice("THE RITUAL BEGINS - STAY BY THE ALTAR UNTIL IT IS DONE".to_string()));
                fx.write(FxEvent::Sound { sfx: Sfx::Horn, at: None });
            }
            Interact::Wonder => {
                let Some(wonder) = content.wonder else { continue };
                if (h.parts.count_ones() as usize) < layout.parts.len() {
                    deny(&mut fx, "PARTS ARE STILL MISSING");
                    continue;
                }
                if owns_wonder(&content, &arsenal) {
                    deny(&mut fx, "YOU ALREADY CARRY ONE");
                    continue;
                }
                if !h.pay(id, WONDER_PRICE) {
                    deny(&mut fx, "NOT ENOUGH POINTS");
                    continue;
                }
                let Some(survivor) = h.survivor_mut(id) else { continue };
                give_weapon(&content, survivor, &mut arsenal, wonder);
                fx.write(FxEvent::Cue { to: id, sfx: Sfx::Swap });
                if let Some(altar) = layout.altar {
                    fx.write(FxEvent::Explosion { at: altar.pos + Vec3::Y * 1.2, radius: 1.5 });
                    fx.write(FxEvent::Sound { sfx: Sfx::Streak, at: Some(altar.pos) });
                }
                let name = content.weapons[wonder].name;
                fx.write(FxEvent::notice(format!("THE {name} IS BUILT")));
            }
            // Held: the generator, boards and revives are worked in `survivors`.
            Interact::Power | Interact::Repair(_) | Interact::Revive(_) => {}
        }
    }
}

/// What every survivor earns for waking a map's curios.
pub const CURIO_BONUS: u32 = 2000;

/// What each map whispers as its curios are shot, and what it says when the last one goes.
pub fn curio_lines(map: &str) -> (&'static str, &'static str) {
    match map {
        "CINDER WORKS" => ("A SLAG IDOL CRACKS AND HISSES", "THE FURNACE GODS ARE PLEASED"),
        "BLACKFEN STATION" => ("SOMETHING CROAKS IN A JAR", "THE FEN GIVES UP ITS TREASURE"),
        "DUSKFALL PYRAMID" => ("A GOLDEN SCARAB SKITTERS AWAY", "THE PHARAOH'S BLESSING IS UPON YOU"),
        "HOLLOWMERE HOSPITAL" => ("A CHILD GIGGLES SOMEWHERE", "THE DOLLS ARE SLEEPING NOW"),
        "HOLLOWMOON FAIR" => ("SOMEWHERE A CRANK TURNS BY ITSELF", "THE SHOW GOES ON: TAKE A BOW"),
        "WHITEOUT LODGE" => ("IT SNOWS INSIDE THE GLASS", "THE MOUNTAIN LETS YOU BREATHE"),
        "WRAITHWATER ISLE" => ("A BELL TOLLS UNDER THE WAVES", "THE DROWNED CREW SALUTES YOU"),
        _ => ("SOMETHING STIRS", "THE MAP REMEMBERS"),
    }
}

/// How close a shot must pass to a curio to set it off.
const CURIO_RADIUS: f32 = 0.3;

/// Authority: a shot (or a blast) that strikes one of the map's hidden curios sets it off; the
/// last one wakes the map, which pays everyone and leaves a full load and double scrap at the
/// feet of whoever shot it.
fn curios(
    map: Res<Map>,
    mut state: ResMut<MatchState>,
    mut events: ResMut<Messages<FxEvent>>,
    mut cursor: Local<bevy::ecs::message::MessageCursor<FxEvent>>,
    players: Query<(&Player, &Transform)>,
) {
    let Some(layout) = map.horde.as_deref() else { return };
    if layout.curios.is_empty() {
        return;
    }
    let near_segment = |p: Vec3, a: Vec3, b: Vec3| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        p.distance(a + ab * t)
    };
    let mut struck: Vec<(usize, u8)> = Vec::new();
    for event in cursor.read(&events) {
        for (i, curio) in layout.curios.iter().enumerate() {
            let hit = match event {
                FxEvent::Shot { by, from, to, .. } if near_segment(*curio, *from, *to) < CURIO_RADIUS => Some(*by),
                FxEvent::Explosion { at, radius } if at.distance(*curio) < 0.6 + radius * 0.25 => Some(255),
                _ => None,
            };
            if let Some(by) = hit {
                struck.push((i, by));
            }
        }
    }
    let total = layout.curios.len();
    let (line, last) = curio_lines(layout.name);
    for (i, by) in struck {
        let h = &mut state.horde;
        if h.curios & (1 << i) != 0 || h.curios.count_ones() as usize >= total {
            continue;
        }
        h.curios |= 1 << i;
        let found = h.curios.count_ones() as usize;
        let at = layout.curios[i];
        // (The client bursts it in its own colours when it sees the bit set.)
        events.write(FxEvent::Sound { sfx: Sfx::Medal, at: Some(at) });
        if found < total {
            events.write(FxEvent::notice(format!("{line} - {found} OF {total}")));
            continue;
        }
        let ids: Vec<u8> = h.survivors.iter().map(|s| s.id).collect();
        for id in ids {
            h.earn(id, CURIO_BONUS);
        }
        // The reward lands at the shooter's feet (or by the last curio when a stray blast did it).
        let feet = players.iter().find(|(p, _)| p.id == by).map_or(Vec3::new(at.x, layout.ground, at.z), |(_, t)| t.translation);
        for (k, kind) in [drop::AMMO, drop::DOUBLE].into_iter().enumerate() {
            let side = if k == 0 { -0.8 } else { 0.8 };
            h.drops.push(Drop { kind, at: feet + Vec3::new(side, 0.9, 0.0), ttl: 40.0 });
        }
        events.write(FxEvent::notice(format!("{last} - {CURIO_BONUS} POINTS EACH")));
        events.write(FxEvent::Sound { sfx: Sfx::Streak, at: None });
        if layout.altar.is_some() && h.quest == quest::CURIOS {
            h.quest = quest::ALTAR;
            events.write(FxEvent::notice("THE ALTAR STIRS - BEGIN THE RITUAL THERE".to_string()));
        }
    }
}

/// What each map says when its ritual is done.
pub fn blessing_line(map: &str) -> &'static str {
    match map {
        "CINDER WORKS" => "THE FURNACE GODS FORGE YOU ANEW",
        "BLACKFEN STATION" => "THE FEN'S OLD THING SLEEPS AGAIN",
        "DUSKFALL PYRAMID" => "THE SUN KING RISES IN YOU",
        "HOLLOWMERE HOSPITAL" => "THE LAST PATIENT IS DISCHARGED",
        "HOLLOWMOON FAIR" => "THE RINGMASTER TIPS HIS HAT TO YOU",
        "WHITEOUT LODGE" => "THE LONG WINTER BREAKS",
        "WRAITHWATER ISLE" => "THE DROWNED CREW SAILS AT LAST",
        _ => "THE RITUAL IS DONE",
    }
}

/// Authority: the ritual fills while anyone of the squad stands by the altar (and slips back
/// while nobody does); when it is full, the squad is blessed.
fn ritual(time: Res<Time>, map: Res<Map>, mut state: ResMut<MatchState>, players: Query<(&Player, &Transform, &Health)>, mut fx: MessageWriter<FxEvent>) {
    if state.horde.quest != quest::RITUAL {
        return;
    }
    let Some(layout) = map.horde.as_deref() else { return };
    let Some(altar) = layout.altar else { return };
    let dt = sim_dt(&time);
    let h = &mut state.horde;
    let held = players.iter().any(|(p, t, health)| health.alive() && !h.is_down(p.id) && t.translation.distance(altar.pos) < RITUAL_RADIUS);
    let before = h.ritual;
    h.ritual = if held { h.ritual + dt / RITUAL_SECONDS } else { (h.ritual - dt / RITUAL_SECONDS * 0.5).max(0.0) }.min(1.0);
    // A chime each quarter of the way.
    if (before * 4.0).floor() < (h.ritual * 4.0).floor() && h.ritual < 1.0 {
        fx.write(FxEvent::Sound { sfx: Sfx::Medal, at: Some(altar.pos) });
    }
    if h.ritual < 1.0 {
        return;
    }
    h.quest = quest::DONE;
    let ids: Vec<u8> = h.survivors.iter().map(|s| s.id).collect();
    for id in ids {
        h.earn(id, BLESSING_POINTS);
        if let Some(s) = h.survivor_mut(id) {
            s.blessed = true;
        }
    }
    for (k, kind) in [drop::AMMO, drop::NUKE].into_iter().enumerate() {
        let side = if k == 0 { -0.9 } else { 0.9 };
        h.drops.push(Drop { kind, at: altar.pos + Vec3::new(side, 0.9, 0.0), ttl: 60.0 });
    }
    fx.write(FxEvent::Explosion { at: altar.pos + Vec3::Y * 1.2, radius: 2.5 });
    fx.write(FxEvent::notice(format!("{} - {BLESSING_POINTS} POINTS EACH AND ROOM FOR ANOTHER PERK", blessing_line(layout.name))));
    fx.write(FxEvent::Sound { sfx: Sfx::Streak, at: None });
}

/// What building the wonder weapon costs (once every part is found).
pub const WONDER_PRICE: u32 = 2500;
/// What the three parts of every wonder weapon are called.
pub const PART_NAMES: [&str; 3] = ["THE CORE", "THE FOCUS", "THE GRIP"];

/// Whether a robot already carries the map's wonder weapon (or its reforged twin).
pub fn owns_wonder(catalog: &Catalog, arsenal: &Arsenal) -> bool {
    catalog.wonder.is_some_and(|w| arsenal.owns(w) || upgraded(catalog, w).is_some_and(|u| arsenal.owns(u)))
}

/// A random gun from the crate: any stock gun but the pistol (and never the wonder weapon,
/// which is built), and none the robot carries.
fn roll_crate(catalog: &Catalog, arsenal: &Arsenal, rng: &mut SimRng) -> u8 {
    let half = catalog.weapons.len() / 2;
    let pool: Vec<usize> = (0..half).filter(|i| *i != gun::PISTOL && Some(*i) != catalog.wonder && !arsenal.owns(*i) && upgraded(catalog, *i).is_none_or(|u| !arsenal.owns(u))).collect();
    rng.0.pick(&pool).copied().unwrap_or(gun::SMG) as u8
}

/// Authority: the round clock, spawning, power-ups, the crate and the reforge.
#[allow(clippy::too_many_arguments)]
fn rounds(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    content: Res<Content>,
    rules: Res<Rules>,
    mut state: ResMut<MatchState>,
    mut horde: ResMut<Horde>,
    nav: Option<ResMut<HordeNav>>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    husks: Query<(Entity, &Transform), With<Husk>>,
    mut players: Query<(&mut Player, &Transform, &Health, &mut Arsenal), Without<Husk>>,
    mut hits: MessageWriter<Hit>,
    mut fx: MessageWriter<FxEvent>,
) {
    let Some(layout) = map.horde.as_deref() else { return };
    let dt = sim_dt(&time);
    let dark = if state.horde.special == special::BLACKOUT && state.horde.rest <= 0.0 { NIGHT_LIGHT * 0.3 } else { NIGHT_LIGHT };
    state.daylight += (dark - state.daylight) * (dt * 0.5).min(1.0);
    for t in horde.hold.values_mut() {
        *t -= dt;
    }
    if let Some(mut nav) = nav
        && nav.doors != state.horde.doors
    {
        *nav = HordeNav::build(&map, layout, state.horde.doors);
    }
    if state.over() {
        return;
    }
    let h = &mut state.horde;
    h.double = (h.double - dt).max(0.0);
    h.insta = (h.insta - dt).max(0.0);
    h.sale = (h.sale - dt).max(0.0);

    // The crate and the reforge.
    match h.crate_phase {
        crate_phase::ROLLING => {
            h.crate_timer -= dt;
            if h.crate_timer <= 0.0 {
                if h.crate_weapon == MOVES {
                    h.crate_phase = crate_phase::LEAVING;
                    h.crate_timer = 7.0;
                    let who = h.crate_for;
                    if let Some(s) = h.survivor_mut(who) {
                        s.points += horde.crate_paid;
                    }
                    fx.write(FxEvent::notice("THE CRATE HAS MOVED ON"));
                    fx.write(FxEvent::Sound { sfx: Sfx::Growl, at: layout.crates.get(h.crate_at as usize).map(|c| c.pos) });
                } else {
                    h.crate_phase = crate_phase::OFFER;
                    h.crate_timer = 9.0;
                }
            }
        }
        crate_phase::OFFER => {
            h.crate_timer -= dt;
            if h.crate_timer <= 0.0 {
                h.crate_phase = crate_phase::IDLE;
                h.crate_for = NOBODY;
            }
        }
        crate_phase::LEAVING => {
            h.crate_timer -= dt;
            if h.crate_timer <= 0.0 && layout.crates.len() > 1 {
                let mut next = rng.0.below(layout.crates.len() - 1) as u8;
                if next >= h.crate_at {
                    next += 1;
                }
                h.crate_at = next;
                h.crate_phase = crate_phase::IDLE;
                h.crate_for = NOBODY;
            }
        }
        _ => {}
    }
    match h.forge_phase {
        forge_phase::WORKING => {
            h.forge_timer -= dt;
            if h.forge_timer <= 0.0 {
                h.forge_phase = forge_phase::OFFER;
                h.forge_timer = 10.0;
                if let Some(forge) = layout.forge {
                    fx.write(FxEvent::Sound { sfx: Sfx::Medal, at: Some(forge.pos) });
                }
            }
        }
        forge_phase::OFFER => {
            h.forge_timer -= dt;
            if h.forge_timer <= 0.0 {
                h.forge_phase = forge_phase::IDLE;
                h.forge_for = NOBODY;
            }
        }
        _ => {}
    }

    // Arc grates: fry whatever stands on a live one, then cool down.
    for (i, trap) in layout.traps.iter().enumerate() {
        let Some(t) = h.traps.get_mut(i) else { continue };
        if *t > 0.0 {
            *t -= dt;
            for (entity, transform) in &husks {
                let at = transform.translation;
                if trap.covers(at.xz()) && at.y < layout.ground + 1.2 {
                    hits.write(Hit::plain(entity, TRAP_DPS * dt, None));
                }
            }
            if *t <= 0.0 {
                *t = -TRAP_COOLDOWN;
                fx.write(FxEvent::Sound { sfx: Sfx::DryFire, at: Some(trap.panel.pos) });
            }
        } else if *t < 0.0 {
            *t = (*t + dt).min(0.0);
        }
    }

    // Power-ups: blink out after a while, or get picked up.
    let mut taken = Vec::new();
    if !h.drops.is_empty() {
        let pickers: Vec<Vec3> = players.iter().filter(|(p, _, health, _)| health.alive() && !h.is_down(p.id)).map(|(_, t, ..)| t.translation).collect();
        let closed = closed_doors(layout, h);
        h.drops.retain_mut(|d| {
            d.ttl -= dt;
            if d.ttl <= 0.0 {
                return false;
            }
            if pickers.iter().any(|p| p.distance_squared(d.at - Vec3::Y * 0.9) < 1.6 * 1.6
                && clear_segment(*p + Vec3::Y * 0.9, d.at, &statics, &closed)) {
                taken.push(d.kind);
                return false;
            }
            true
        });
    }
    for kind in taken {
        fx.write(FxEvent::notice(format!("{} - {}", drop::NAMES[kind as usize], drop::BLURBS[kind as usize].to_uppercase())));
        fx.write(FxEvent::Sound { sfx: Sfx::Streak, at: None });
        match kind {
            drop::AMMO => {
                for (_, _, _, mut arsenal) in &mut players {
                    for (weapon, def) in arsenal.weapons.iter_mut().zip(&content.weapons) {
                        if weapon.owned {
                            weapon.reserve = weapon.reserve.max(def.reserve);
                        }
                    }
                }
            }
            drop::DOUBLE => state.horde.double = POWERUP_SECONDS,
            drop::INSTA => state.horde.insta = POWERUP_SECONDS,
            drop::CLEARANCE => state.horde.sale = POWERUP_SECONDS,
            drop::LOCKDOWN => {
                let open = layout.open_zones(state.horde.doors);
                for (i, w) in layout.windows.iter().enumerate() {
                    if open & (1 << w.zone) != 0
                        && let Some(p) = state.horde.planks.get_mut(i)
                    {
                        *p = PLANKS;
                    }
                }
                let ids: Vec<u8> = state.horde.survivors.iter().map(|s| s.id).collect();
                for id in ids {
                    state.horde.earn(id, 200);
                }
            }
            drop::FLASH => {
                // The catalog's second gear, when the game has one.
                if content.gear.len() > 1 {
                    for (mut player, ..) in &mut players {
                        player.gear = 1;
                        player.gear_left = player.gear_left.max(3);
                    }
                }
            }
            drop::HAUL => {
                let ids: Vec<u8> = state.horde.survivors.iter().map(|s| s.id).collect();
                for id in ids {
                    state.horde.earn(id, 500);
                }
            }
            _ => {
                for (entity, transform) in &husks {
                    hits.write(Hit::plain(entity, 1e9, None));
                    fx.write(FxEvent::Sound { sfx: Sfx::Explosion, at: Some(transform.translation) });
                }
                let ids: Vec<u8> = state.horde.survivors.iter().map(|s| s.id).collect();
                for id in ids {
                    state.horde.earn(id, 400);
                }
            }
        }
    }

    // Bots for the empty seats, once.
    let humans = players.iter().filter(|(p, ..)| p.id < FIRST_BOT_ID).count();
    if !horde.bots && !rules.no_bots {
        horde.bots = true;
        for i in 0..usize::from(rules.team_size.min(crate::versus::COOP_SQUAD)).saturating_sub(humans) {
            let id = FIRST_BOT_ID + i as u8;
            let name = format!("{} [BOT]", ["VEGA", "ONYX", "RIGGS", "FLINT"][i]);
            commands.spawn((player_bundle(&content, &rules, &map, id, name, 0), ids.next(), Bot::default(), HordeBot::default()));
        }
    }

    // The round clock.
    let mut alive = husks.iter().len() as u32;
    let squad = players.iter().count().max(1);
    let h = &mut state.horde;
    if h.rest > 0.0 {
        let mut preparing = players.iter().filter(|(p, _, health, _)| p.id < FIRST_BOT_ID && health.alive())
            .filter_map(|(p, _, _, _)| h.survivor(p.id).filter(|seat| !seat.out && !seat.down)).peekable();
        if h.rest > READY_COUNTDOWN && preparing.peek().is_some() && preparing.all(|seat| seat.ready) {
            h.rest = READY_COUNTDOWN;
        }
        h.rest -= dt;
        h.left = 0;
        if h.rest <= 0.0 {
            h.rest = 0.0;
            h.round += 1;
            let round = h.round;
            let size = round_size(round, squad);
            horde.wave_size = size as u16;
            horde.wave_started_at = time.elapsed_secs();
            horde.brutes = if round.is_multiple_of(5) { (1 + round as u32 / 10) * (1 + squad as u32 / 3) } else { 0 };
            horde.volts = if content.enemies.len() > kind::VOLT as usize { volt_count(round, size) } else { 0 };
            horde.specials.clear();
            if content.enemies.len() >= kind::COUNT as usize {
                for (k, count) in special_counts(round, size) {
                    for _ in 0..count {
                        horde.specials.push(k);
                    }
                }
            }
            // Leave room for the ordinary husks: specials are spice, not the meal.
            let keep = (size.saturating_sub(horde.brutes + horde.volts) / 2) as usize;
            horde.specials.truncate(keep);
            for i in (1..horde.specials.len()).rev() {
                let j = rng.0.below(i + 1);
                horde.specials.swap(i, j);
            }
            horde.queue = size.saturating_sub(horde.brutes + horde.volts + horde.specials.len() as u32);
            // Every tenth round the juggernaut comes (one for every two in the squad), with
            // half the usual escort; otherwise, now and then, a round with a twist.
            let previous = h.special;
            h.special = special::NONE;
            horde.bosses = 0;
            horde.boss_max = 0.0;
            h.boss = 0.0;
            let full = content.enemies.len() >= kind::COUNT as usize;
            if full && round.is_multiple_of(BOSS_EVERY) {
                horde.bosses = 1 + (squad as u32 - 1) / 2;
                horde.queue /= 2;
                let half = horde.specials.len() / 2;
                horde.specials.truncate(half);
            } else if full && round >= SPECIAL_ROUND && !round.is_multiple_of(5) && previous == special::NONE && rng.0.chance(0.3) {
                h.special = 1 + rng.0.below(special::COUNT as usize - 1) as u8;
                match h.special {
                    special::SWARM => horde.queue = horde.queue * 3 / 2,
                    special::VOLTAGE => {
                        horde.volts += horde.queue;
                        horde.queue = 0;
                    }
                    _ => {}
                }
            }
            let size = horde.queue + horde.brutes + horde.volts + horde.specials.len() as u32 + horde.bosses;
            horde.wave_size = size as u16;
            horde.spawn_timer = 1.5;
            horde.drops = 0;
            h.left = size as u16;
            h.cleared = None;
            for s in &mut h.survivors {
                s.repaired = 0;
                s.ready = false;
            }
            let twist = h.special;
            state.day = round as u32;
            fx.write(FxEvent::notice(match round {
                r if horde.bosses > 0 => format!("ROUND {r} - THE JUGGERNAUT: SHOOT THE SCREEN, KEEP YOUR DISTANCE"),
                r if twist != special::NONE => format!("ROUND {r} - {}: {}", special::NAMES[twist as usize], special::BLURBS[twist as usize]),
                r if r % 5 == 0 => format!("ROUND {r} - BRUTES ON THE PROWL"),
                VOLT_ROUND => format!("ROUND {VOLT_ROUND} - VOLT HUSKS: SCRAP THEM AT A DISTANCE"),
                LEAPER_ROUND => format!("ROUND {LEAPER_ROUND} - LEAPERS: THEY POUNCE, AND THEY CLIMB"),
                SPITTER_ROUND => format!("ROUND {SPITTER_ROUND} - SPITTERS: GET OUT OF THE ACID"),
                SHRIEKER_ROUND => format!("ROUND {SHRIEKER_ROUND} - SHRIEKERS: SILENCE THEM FIRST"),
                r => format!("ROUND {r}"),
            }));
            fx.write(FxEvent::Sound { sfx: Sfx::Horn, at: None });
        }
        return;
    }
    if h.round == 0 {
        return;
    }
    // Send husks while there is room: at most one a frame (the loop is only there so a
    // spawn with nowhere to go can bail out with `break`).
    horde.spawn_timer -= dt;
    let room = max_alive(squad) as u32;
    #[allow(clippy::never_loop)]
    while horde.spawn_timer <= 0.0 && horde.queue + horde.brutes + horde.volts + horde.specials.len() as u32 + horde.bosses > 0 && alive < room {
        horde.spawn_timer += (2.0 * 0.92f32.powi(h.round as i32 - 1)).max(0.35);
        let specials = horde.specials.len() as u32;
        // The juggernaut lumbers in a few seconds after the round starts.
        let boss = horde.bosses > 0 && time.elapsed_secs() - horde.wave_started_at > 6.0;
        let brute = !boss && horde.brutes > 0 && (horde.queue + horde.volts + specials == 0 || rng.0.chance(0.15));
        let volt = !brute && horde.volts > 0 && (horde.queue + specials == 0 || rng.0.chance(horde.volts as f32 / (horde.queue + horde.volts + specials) as f32));
        let special = !brute && !volt && specials > 0 && (horde.queue == 0 || rng.0.chance(specials as f32 / (horde.queue + specials) as f32));
        let swarm = state.horde.special == special::SWARM;
        let kind = if boss {
            kind::JUGGERNAUT
        } else if brute {
            kind::BRUTE
        } else if volt {
            kind::VOLT
        } else if special {
            *horde.specials.last().unwrap_or(&kind::HUSK)
        } else if swarm {
            if rng.0.chance(0.5) { kind::LEAPER } else { kind::CRAWLER }
        } else {
            kind::HUSK
        };
        let targets: Vec<Vec3> = players.iter().filter(|(_, _, health, _)| health.alive()).map(|(_, t, ..)| t.translation).collect();
        let Some((phase, at)) = pick_spawn(layout, &state.horde, &targets, &mut rng) else { break };
        if boss {
            horde.bosses -= 1;
        } else if brute {
            horde.brutes -= 1;
        } else if volt {
            horde.volts -= 1;
        } else if special {
            horde.specials.pop();
        } else {
            horde.queue -= 1;
        }
        let round = state.horde.round;
        let (hp, speed) = match kind {
            // A squad's worth of punishment: it grows with the squad and the rounds.
            kind::JUGGERNAUT => (husk_health(round) * (24.0 + 8.0 * squad as f32), 2.3 + 0.02 * round as f32),
            kind::BRUTE => (husk_health(round) * 5.0, gait(round, true, &mut rng)),
            // Fragile, and in a hurry.
            kind::VOLT => (husk_health(round) * 0.6, rng.0.range(4.4, 5.2)),
            kind::LEAPER => (husk_health(round) * 0.7, rng.0.range(3.9, 4.6)),
            kind::SPITTER => (husk_health(round) * 0.9, rng.0.range(1.7, 2.1)),
            kind::SHRIEKER => (husk_health(round) * 1.3, rng.0.range(2.0, 2.4)),
            _ => (husk_health(round), gait(round, false, &mut rng)),
        };
        // A swarm is many and frail.
        let hp = if swarm && kind != kind::JUGGERNAUT { hp * 0.5 } else { hp };
        if kind == kind::JUGGERNAUT {
            horde.boss_max += hp;
            fx.write(FxEvent::Sound { sfx: Sfx::Horn, at: Some(at) });
        }
        let husk = spawn_husk(&mut commands, &mut ids, &content, kind, at, phase, hp, speed, &mut rng);
        if state.horde.special == special::FRENZY {
            commands.entity(husk).entry::<Husk>().and_modify(|mut h| h.frenzy = 1.0e6);
        }
        alive += 1;
        break;
    }
    let h = &mut state.horde;
    h.left = (horde.queue + horde.brutes + horde.volts + horde.specials.len() as u32 + horde.bosses + alive) as u16;
    if horde.queue + horde.brutes + horde.volts + horde.specials.len() as u32 + horde.bosses == 0 && alive == 0 {
        h.rest = REST;
        h.cleared = Some(WaveSummary {
            number: h.round,
            husks: horde.wave_size,
            seconds: (time.elapsed_secs() - horde.wave_started_at).round().max(0.0) as u32,
        });
        fx.write(FxEvent::notice(format!("ROUND {} SURVIVED", h.round)));
        fx.write(FxEvent::Sound { sfx: Sfx::Dawn, at: None });
    }
}

/// How fast a husk moves this round: shamblers first, then joggers, then runners.
fn gait(round: u16, brute: bool, rng: &mut SimRng) -> f32 {
    if brute {
        return 2.6 + 0.04 * round as f32;
    }
    let r = round as f32;
    let roll = rng.0.unit();
    let sprint = ((r - 4.0) * 0.12).clamp(0.0, 0.7);
    let jog = ((r - 1.5) * 0.3).clamp(0.0, 1.0);
    let base = if roll < sprint {
        5.0
    } else if roll < sprint + jog * (1.0 - sprint) {
        2.7
    } else {
        1.3
    };
    base * rng.0.range(0.9, 1.1)
}

/// The first round volt husks come in.
pub const VOLT_ROUND: u16 = 6;

/// How many of a round's husks are volt husks: none before [`VOLT_ROUND`], then a growing
/// share (a fifth at most).
pub fn volt_count(round: u16, size: u32) -> u32 {
    if round < VOLT_ROUND {
        return 0;
    }
    let share = (0.06 + 0.02 * (round - VOLT_ROUND) as f32).min(0.2);
    ((size as f32 * share).round() as u32).max(1)
}

/// Where the next husk comes from: out in the open beyond a window of an open zone (never
/// inside; every husk has to tear its way in), favouring windows near the squad.
pub fn pick_spawn(layout: &HordeLayout, state: &HordeState, targets: &[Vec3], rng: &mut SimRng) -> Option<(Phase2, Vec3)> {
    let open = layout.open_zones(state.doors);
    let near = |p: Vec3| targets.iter().map(|t| t.distance(p)).fold(f32::MAX, f32::min);
    let mut spots: Vec<(f32, Phase2, Vec3)> = Vec::new();
    for (i, w) in layout.windows.iter().enumerate() {
        if open & (1 << w.zone) != 0 {
            let side = Vec3::new(-w.out.y, 0.0, w.out.x) * rng.0.range(-w.spread, w.spread.max(1e-3));
            spots.push((near(w.inside), Phase2::Approach { window: i as u8 }, w.spawn + side));
        }
    }
    if spots.is_empty() {
        return None;
    }
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    let keep = spots.iter().filter(|s| s.0 < 30.0).count().max(4).min(spots.len());
    let (_, phase, at) = spots[rng.0.below(keep)];
    Some((phase, at))
}

#[allow(clippy::too_many_arguments)]
fn spawn_husk(commands: &mut Commands, ids: &mut NetIds, content: &Content, kind: u16, at: Vec3, phase: Phase2, hp: f32, speed: f32, rng: &mut SimRng) -> Entity {
    let def = &content.enemies[kind as usize];
    let entity = crate::enemy::spawn_enemy(commands, ids, content, kind, at, hp / def.hp.max(1.0), rng);
    // The engine's own enemy brain never thinks for a husk: it has its own.
    let lane = rng.0.range(-0.45, 0.45);
    commands.entity(entity).insert((Enemy { kind, think: f32::MAX, ..default() }, Husk { lane, ..Husk::new(phase, speed) }));
    entity
}

/// Authority: survivors join, go down, bleed, get revived, board windows; the run ends.
#[allow(clippy::too_many_arguments)]
fn survivors(
    time: Res<Time>,
    map: Res<Map>,
    rules: Res<Rules>,
    content: Res<Content>,
    mut state: ResMut<MatchState>,
    mut horde: ResMut<Horde>,
    mut players: Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput), Without<Husk>>,
    mut fx: MessageWriter<FxEvent>,
) {
    let Some(layout) = map.horde.as_deref() else { return };
    let dt = sim_dt(&time);
    // Whoever has left for good is nobody's to pick up (and their seat is somebody else's).
    state.horde.survivors.retain(|s| players.iter().any(|(p, ..)| p.id == s.id));
    for (player, ..) in &players {
        if state.horde.survivor(player.id).is_none() {
            state.horde.survivors.push(Survivor::new(player.id));
        }
    }
    if state.over() {
        return;
    }
    let solo = players.iter().count() <= 1;

    // A new round: the fallen come back with a pistol, everyone gets grenades.
    if horde.started != state.horde.round && state.horde.rest <= 0.0 {
        horde.started = state.horde.round;
        for (mut player, mut health, mut transform, mut arsenal, mut input) in &mut players {
            // A flash pack lasts the round it was found in.
            if player.gear != 0 {
                player.gear = 0;
                player.gear_left = 0;
            }
            player.gear_left = (player.gear_left + 2).min(4);
            if health.alive() {
                continue;
            }
            crate::player::respawn(&content, &map, &rules, &state, &mut player, &mut health, &mut transform, &mut arsenal, &mut input);
            for (i, weapon) in arsenal.weapons.iter_mut().enumerate() {
                *weapon = WeaponState::fresh(&content.weapons[i]);
            }
            grant_weapon(&mut arsenal, &content.weapons, gun::PISTOL);
            arsenal.current = gun::PISTOL as u8;
            input.weapon = gun::PISTOL as u8;
            if let Some(s) = state.horde.survivor_mut(player.id) {
                s.out = false;
                s.perks = 0;
                s.third = None;
            }
            fx.write(FxEvent::notice(format!("{} IS BACK", player.name)));
        }
    }

    let where_: Vec<(u8, Vec3, bool, bool)> = players.iter().map(|(p, h, t, ..)| (p.id, t.translation, h.alive(), state.horde.is_down(p.id))).collect();
    // Held Use: revive a teammate, or board up a window.
    let mut revivers: HashMap<u8, u8> = HashMap::new();
    for &(id, at, alive, down) in &where_ {
        if !alive || down || !horde.holding(id) {
            continue;
        }
        let close = where_.iter().filter(|(o, p, a, d)| *o != id && *a && *d && p.distance(at) < 2.2).min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)));
        if let Some((patient, ..)) = close {
            revivers.insert(*patient, id);
            continue;
        }
        // The generator: cranked a little more every moment Use is held on it.
        if let Some(power) = layout.power.as_ref()
            && !state.horde.power
            && power.pos.xz().distance(at.xz()) < 1.8
            && (power.pos.y - at.y).abs() < 1.6
        {
            let before = state.horde.charge;
            state.horde.charge = (before + dt / CRANK_SECONDS).min(1.0);
            if (before * 4.0).floor() != (state.horde.charge * 4.0).floor() {
                fx.write(FxEvent::Sound { sfx: Sfx::Build, at: Some(power.pos + Vec3::Y) });
            }
            if state.horde.charge >= 1.0 {
                state.horde.power = true;
                fx.write(FxEvent::notice("POWER RESTORED - PERKS, THE REFORGE AND THE GRATES ARE LIVE"));
                fx.write(FxEvent::Sound { sfx: Sfx::Radar, at: None });
            }
            continue;
        }
        // Boards: one every so often, points for each (capped per round).
        let window = layout.windows.iter().enumerate().filter(|(i, w)| state.horde.planks.get(*i).is_some_and(|p| *p < PLANKS) && w.inside.distance(at) < 2.0).map(|(i, _)| i).next();
        let Some(window) = window else { continue };
        let timer = horde.repair_timer.entry(id).or_insert(REPAIR_EVERY);
        *timer -= dt;
        if *timer > 0.0 {
            continue;
        }
        *timer = REPAIR_EVERY;
        state.horde.planks[window] += 1;
        let give = state.horde.survivor(id).is_some_and(|s| s.repaired < REPAIR_CAP);
        if give {
            state.horde.earn(id, 10);
            if let Some(s) = state.horde.survivor_mut(id) {
                s.repaired += 10;
            }
        }
        fx.write(FxEvent::Sound { sfx: Sfx::Build, at: Some(layout.windows[window].center + Vec3::Y * 1.6) });
    }

    let mut everyone_down = true;
    let mut anyone = false;
    for (mut player, mut health, _, mut arsenal, mut input) in &mut players {
        anyone = true;
        let id = player.id;
        let Some(s) = state.horde.survivor(id).cloned() else { continue };
        if !health.alive() {
            continue;
        }
        if !s.down {
            everyone_down = false;
            continue;
        }
        health.hp = health.max * 0.3;
        if arsenal.current as usize != gun::PISTOL {
            arsenal.current = gun::PISTOL as u8;
        }
        input.weapon = gun::PISTOL as u8;
        let mut s = s;
        let reviver = revivers.get(&id).copied().filter(|_| s.bleed > 0.0);
        let mut up = false;
        if let Some(by) = reviver {
            let quick = state.horde.survivor(by).is_some_and(|r| r.has(perk::PATCH_UP));
            s.revive += dt / if quick { REVIVE * 0.5 } else { REVIVE };
            s.reviver = by;
            up = s.revive >= 1.0;
        } else {
            s.revive = 0.0;
            s.reviver = NOBODY;
            s.bleed -= dt;
        }
        if s.self_revive > 0.0 {
            everyone_down = false;
            s.self_revive -= dt;
            if s.self_revive <= 0.0 {
                up = true;
            }
        }
        if up {
            s.down = false;
            s.revive = 0.0;
            s.reviver = NOBODY;
            s.self_revive = 0.0;
            health.hp = health.max;
            if s.borrowed {
                arsenal.weapons[gun::PISTOL] = WeaponState::fresh(&content.weapons[gun::PISTOL]);
                s.borrowed = false;
            }
            arsenal.current = if arsenal.owns(s.held as usize) { s.held } else { (0..arsenal.weapons.len()).find(|i| arsenal.owns(*i)).unwrap_or(0) as u8 };
            input.weapon = arsenal.current;
            input.stance = stance::STAND;
            if let Some(by) = reviver
                && let Some(r) = state.horde.survivor_mut(by)
            {
                r.revives += 1;
            }
            fx.write(FxEvent::notice(format!("{} IS BACK UP", player.name)));
            everyone_down = false;
        } else if s.bleed <= 0.0 {
            // Bled out: the robot falls apart and sits out the rest of the round.
            s.down = false;
            s.out = true;
            s.perks = 0;
            s.borrowed = false;
            health.hp = 0.0;
            player.deaths += 1;
            fx.write(FxEvent::notice(format!("{} BLED OUT", player.name)));
        } else if reviver.is_some() {
            everyone_down = false;
        }
        if let Some(slot) = state.horde.survivor_mut(id) {
            *slot = s;
        }
    }
    let _ = solo;
    if anyone && everyone_down {
        state.phase = Phase::Lost;
        state.kills = state.horde.kills;
        state.day = state.horde.round as u32;
        fx.write(FxEvent::notice(format!("OVERRUN - YOU SURVIVED {} ROUNDS", state.horde.round.saturating_sub(1))));
        fx.write(FxEvent::Sound { sfx: Sfx::Dusk, at: None });
    }
}

/// Takes a robot down (instead of killing it).
fn go_down(state: &mut HordeState, content: &Catalog, player: &Player, health: &mut Health, arsenal: &mut Arsenal, solo: bool, fx: &mut MessageWriter<FxEvent>) {
    let Some(s) = state.survivor_mut(player.id) else { return };
    if s.down {
        return;
    }
    s.down = true;
    s.downs += 1;
    s.bleed = BLEED;
    s.revive = 0.0;
    s.reviver = NOBODY;
    if solo && s.has(perk::PATCH_UP) && s.self_revives < 3 {
        s.self_revive = 4.0;
        s.self_revives += 1;
    }
    // Perks are lost, and the spare socket's gun with them.
    if s.has(perk::SPARE_SOCKET)
        && let Some(third) = s.third.take()
        && arsenal.owns(third as usize)
        && arsenal.weapons.iter().filter(|w| w.owned).count() > 2
    {
        arsenal.weapons[third as usize] = WeaponState::fresh(&content.weapons[third as usize]);
        if arsenal.current == third {
            arsenal.current = (0..arsenal.weapons.len()).find(|i| arsenal.owns(*i)).unwrap_or(0) as u8;
        }
    }
    s.perks = 0;
    s.held = arsenal.current;
    s.borrowed = !arsenal.owns(gun::PISTOL);
    if s.borrowed {
        grant_weapon(arsenal, &content.weapons, gun::PISTOL);
    }
    arsenal.current = gun::PISTOL as u8;
    arsenal.reload = 0.0;
    health.max = 100.0;
    health.hp = 30.0;
    fx.write(FxEvent::notice(format!("{} IS DOWN", player.name)));
    fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: None });
}

/// Authority: husks climb in, hunt, and claw.
#[allow(clippy::too_many_arguments)]
fn husk_brains(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    content: Res<Content>,
    grid: Res<Grid>,
    nav: Option<ResMut<HordeNav>>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut husks: Query<(Entity, &mut Transform, &mut Enemy, &mut Husk, &Health)>,
    mut players: Query<(Entity, &mut Player, &Transform, &mut Health, &mut Arsenal), Without<Husk>>,
    mut horde: ResMut<Horde>,
    mut hits: MessageWriter<Hit>,
    mut fx: MessageWriter<FxEvent>,
) {
    let Some(layout) = map.horde.as_deref() else { return };
    let Some(mut nav) = nav else { return };
    let dt = sim_dt(&time);
    let solo = players.iter().count() <= 1;

    // A juggernaut's fists hit the floor: everyone close gets thrown about and hurt, worse
    // the nearer they stood.
    for at in std::mem::take(&mut horde.slams) {
        fx.write(FxEvent::Explosion { at: at + Vec3::Y * 0.3, radius: SLAM_RADIUS * 0.6 });
        fx.write(FxEvent::Sound { sfx: Sfx::Rumble, at: Some(at) });
        let damage = SLAM_DAMAGE + (state.horde.round as f32).min(40.0);
        for (_, mut player, transform, mut health, mut arsenal) in &mut players {
            let away = transform.translation.distance(at);
            if !health.alive() || state.horde.is_down(player.id) || away > SLAM_RADIUS || (transform.translation.y - at.y).abs() > 1.5 {
                continue;
            }
            player.calm = 0.0;
            let player = player.clone();
            let hurt = damage * (1.0 - 0.6 * away / SLAM_RADIUS);
            health.hp -= hurt;
            fx.write(FxEvent::hurt(player.id, hurt, health.max));
            if health.hp <= 0.0 {
                go_down(&mut state.horde, &content, &player, &mut health, &mut arsenal, solo, &mut fx);
            }
        }
    }
    // Volt husks scrapped last frame go off: robots close by get hurt, husks close by get
    // torn apart (on the account of whoever set it off).
    for (at, by) in std::mem::take(&mut horde.bursts) {
        fx.write(FxEvent::Explosion { at: at + Vec3::Y * 0.9, radius: VOLT_RADIUS });
        fx.write(FxEvent::Sound { sfx: Sfx::Explosion, at: Some(at) });
        for (_, mut player, transform, mut health, mut arsenal) in &mut players {
            if !health.alive() || state.horde.is_down(player.id) || transform.translation.distance(at) > VOLT_RADIUS {
                continue;
            }
            player.calm = 0.0;
            let player = player.clone();
            health.hp -= VOLT_PLAYER_DAMAGE;
            fx.write(FxEvent::Hurt { player: player.id, strength: (VOLT_PLAYER_DAMAGE / health.max.max(1.0) * 255.0).clamp(0.0, 255.0) as u8 });
            if health.hp <= 0.0 {
                go_down(&mut state.horde, &content, &player, &mut health, &mut arsenal, solo, &mut fx);
            }
        }
        for (entity, transform, _, _, health) in &husks {
            if health.alive() && transform.translation.distance(at) < VOLT_RADIUS {
                hits.write(Hit::plain(entity, VOLT_HUSK_DAMAGE, by));
            }
        }
    }
    // Shrieks: every husk in earshot goes into a frenzy.
    for at in std::mem::take(&mut horde.shrieks) {
        for (_, transform, _, mut husk, health) in &mut husks {
            if health.alive() && transform.translation.distance(at) < SHRIEK_RADIUS {
                husk.frenzy = FRENZY_SECONDS;
            }
        }
    }
    // Acid in flight: it bursts on the first robot, wall or floor it meets.
    let mut splashes = Vec::new();
    let robots: Vec<Vec3> = players.iter().filter(|(_, p, _, h, _)| h.alive() && !state.horde.is_down(p.id)).map(|(_, _, t, ..)| t.translation).collect();
    horde.globs.retain_mut(|glob| {
        glob.velocity.y -= ACID_GRAVITY * dt;
        glob.life -= dt;
        let step = glob.velocity * dt;
        let length = step.length().max(1e-4);
        if let Some((d, _)) = statics.raycast(glob.at, step / length, length) {
            splashes.push(glob.at + step / length * (d - 0.05).max(0.0));
            return false;
        }
        glob.at += step;
        let floor = ground_under(&map, &statics, glob.at.x, glob.at.z, glob.at.y + 0.2);
        if glob.life <= 0.0 || glob.at.y <= floor || robots.iter().any(|r| (*r + Vec3::Y).distance(glob.at) < 0.8) {
            splashes.push(glob.at);
            return false;
        }
        true
    });
    for at in splashes {
        fx.write(FxEvent::Sound { sfx: Sfx::Spit, at: Some(at) });
        fx.write(FxEvent::Smoke { at, radius: 1.2, seconds: 1.6 });
        let damage = ACID_DAMAGE + (state.horde.round as f32 * 0.6).min(20.0);
        for (_, mut player, transform, mut health, mut arsenal) in &mut players {
            let to = transform.translation + Vec3::Y * 0.9 - at;
            if !health.alive() || state.horde.is_down(player.id) || to.length() > ACID_RADIUS {
                continue;
            }
            player.calm = 0.0;
            let player = player.clone();
            health.hp -= damage;
            fx.write(FxEvent::hurt(player.id, damage, health.max));
            if health.hp <= 0.0 {
                go_down(&mut state.horde, &content, &player, &mut health, &mut arsenal, solo, &mut fx);
            }
        }
    }
    // Last few of a round: they stop shambling.
    let hurry = state.horde.round >= 2 && state.horde.left <= 3;
    // One husk at a time climbs through a window.
    let mut climbing: Vec<u8> = husks.iter().filter_map(|(_, _, _, h, _)| if let Phase2::Climb { window, .. } = h.phase { Some(window) } else { None }).collect();
    let targets: Vec<(Entity, Vec3)> = players.iter().filter(|(_, p, _, h, _)| h.alive() && !state.horde.is_down(p.id)).map(|(e, _, t, ..)| (e, t.translation)).collect();
    let closed = closed_doors(layout, &state.horde);
    // Husks step up anything the nav grid calls a step (`HUSK_STEP`): anything lower than that
    // under their feet is a step, not a wall, or the paths it plans run them into the side of
    // a stair they could have taken.
    let free = |p: Vec3| !statics.blocked(p.x, p.z, p.y + HUSK_STEP - oz_core::collide::STEP, 1.5 - (HUSK_STEP - oz_core::collide::STEP), 0.28) && !closed.iter().any(|b| door_in_the_way(b, p, 0.28)) && map.in_bounds(p.x, p.z) && !map.in_cliff(p);
    let mut searches = 4;
    let mut crawlers = Vec::new();
    for (entity, mut transform, mut enemy, mut husk, health) in &mut husks {
        if !health.alive() {
            continue;
        }
        let def = &content.enemies[enemy.kind as usize];
        let here = transform.translation;
        // The watchdog.
        let lost = !here.is_finite() || here.y < map.height(here.x, here.z).min(layout.ground) - 4.0 || !map.in_bounds(here.x, here.z);
        if here.distance_squared(husk.anchor) > 2.2 * 2.2 || targets.is_empty() || husk.daze > 0.0 {
            husk.anchor = here;
            husk.idle = 0.0;
        } else {
            husk.idle += dt;
        }
        let near = targets.iter().map(|(_, at)| *at).min_by(|a, b| a.distance_squared(here).total_cmp(&b.distance_squared(here)));
        // (Kept from a robot by the crowd round it, not by the map.)
        let queueing = state.horde.left > 4 && near.is_some_and(|at| at.xz().distance(here.xz()) < 6.0 && nav.nav.line_clear(here, at));
        let hunting = matches!(husk.phase, Phase2::Hunt) && husk.scale.is_none() && husk.pounce.is_none();
        if lost || husk.idle > if hunting { HUSK_LUNGE } else { HUSK_WAIT } && !(hunting && queueing) {
            // (Not through a shut door, unless coming in again elsewhere was no help.)
            let goal = near.filter(|at| !lost && hunting && (husk.helped > 0 || !closed.iter().any(|d| {
                let (from, way) = (here + Vec3::Y, *at - here);
                d.ray(from, way.normalize_or(Vec3::X), way.length()).is_some()
            })));
            // Over whatever is in the way, right up to the robot.
            let beside = goal.filter(|at| at.xz().distance(here.xz()) < 7.0 && (at.y - here.y).abs() < 5.0).map(|at| {
                let back = (here - at).xz().normalize_or(Vec2::X);
                (0..8).map(|k| {
                    let turn = (k as f32 * 0.5).ceil() * std::f32::consts::FRAC_PI_4 * if k % 2 == 0 { 1.0 } else { -1.0 };
                    let q = at.xz() + Vec2::from_angle(turn).rotate(back) * 0.95;
                    Vec3::new(q.x, ground_under(&map, &statics, q.x, q.y, at.y + 0.3), q.y)
                }).find(|q| (q.y - at.y).abs() < 1.1 && free(*q)).unwrap_or(at)
            });
            if let Some(to) = beside {
                husk.scale = Some((here, to, here.y.max(to.y) + 0.6, 0.0));
                husk.path.clear();
                husk.idle = 0.0;
                husk.anchor = to;
                fx.write(FxEvent::Sound { sfx: Sfx::ImpactMetal, at: Some(here + Vec3::Y) });
                continue;
            }
            if lost || !hunting || husk.idle > HUSK_GIVE_UP {
                let targets_at: Vec<Vec3> = targets.iter().map(|(_, p)| *p).collect();
                // Been round before and still got nowhere: onto a floor near its robot it can
                // walk from.
                let close = (husk.helped >= 2).then_some(near).flatten().and_then(|at| {
                    (0..48).map(|k| at.xz() + Vec2::from_angle(k as f32 * 2.4) * (9.0 - k as f32 * 0.14)).map(|q| Vec3::new(q.x, ground_under(&map, &statics, q.x, q.y, at.y + 0.3), q.y)).find(|q| {
                        (q.y - at.y).abs() < 1.5 && free(*q) && nav.nav.reaches(*q, at)
                    })
                });
                let to = close.map(|at| (Phase2::Hunt, at)).or_else(|| pick_spawn(layout, &state.horde, &targets_at, &mut rng));
                if let Some((phase, at)) = to {
                    transform.translation = at;
                    husk.phase = phase;
                    husk.path.clear();
                    husk.scale = None;
                    husk.pounce = None;
                    husk.swipe = None;
                    husk.shove = Vec2::ZERO;
                    husk.idle = 0.0;
                    husk.anchor = at;
                    husk.helped = husk.helped.saturating_add(1);
                    continue;
                }
            }
        }
        let slow = if enemy.slow > 0.0 { 0.5 } else { 1.0 };
        enemy.think = f32::MAX;
        husk.stagger = (husk.stagger - dt).max(0.0);
        husk.daze = (husk.daze - dt).max(0.0);
        husk.cast = (husk.cast - dt).max(0.0);
        husk.shove *= (-dt * 5.0).exp();
        if husk.crawl && enemy.kind == kind::HUSK {
            crawlers.push((entity, here, transform.rotation, health.fraction(), enemy.limbs));
            continue;
        }
        let face = |transform: &mut Transform, dir: Vec2, dt: f32| {
            if dir.length_squared() > 1e-4 {
                let want = Quat::from_rotation_y(f32::atan2(-dir.x, -dir.y));
                transform.rotation = transform.rotation.slerp(want, (dt * 7.0).min(1.0));
            }
        };
        let lane = |w: &oz_core::worldgen::HordeWindow, lane: f32| w.outside + Vec3::new(-w.out.y, 0.0, w.out.x) * lane;
        let reach = def.radius + 0.75;
        let swipe_time = if enemy.kind == kind::JUGGERNAUT { 1.25 } else if kind::heavy(enemy.kind) { 1.0 } else { 0.72 };
        // The swing is traced at shoulder height: waist-high cover (a counter, sandbags, a
        // sill) between a husk and a robot does not stop it, only a real wall or door does.
        let claw_height = if enemy.kind == kind::CRAWLER { 0.43 } else { 1.35 };
        // Mid-swing at a window: let the swing play out below.
        let swinging = husk.swipe.is_some();
        match husk.phase {
            Phase2::Tear { .. } if swinging => {}
            Phase2::Approach { window } => {
                let w = layout.windows[window as usize];
                let to = (lane(&w, husk.lane) - here).xz();
                if to.length() < 0.35 {
                    husk.phase = Phase2::Tear { window };
                    continue;
                }
                let step = to.normalize() * (husk.speed.min(4.5) * slow * dt).min(to.length());
                transform.translation += Vec3::new(step.x, 0.0, step.y);
                transform.translation.y = map.height(transform.translation.x, transform.translation.z).max(layout.ground);
                face(&mut transform, to, dt);
                continue;
            }
            Phase2::Tear { window } => {
                let w = layout.windows[window as usize];
                face(&mut transform, -w.out, dt);
                // A robot right behind the window gets clawed through it instead.
                if husk.cooldown <= 0.0
                    && let Some(&(target, _)) = targets.iter().find(|(_, at)| swipe_reaches(here, *at, claw_height, reach + 0.4, &statics, &closed))
                {
                    husk.swipe = Some(Swipe { target, progress: 0.0 });
                    husk.cooldown = swipe_time * SWIPE_IMPACT + def.attack_interval;
                    enemy.attacks = enemy.attacks.wrapping_add(1);
                    enemy.melee_progress = 1;
                    continue;
                }
                let planks = state.horde.planks.get(window as usize).copied().unwrap_or(0);
                if planks == 0 {
                    // Through the gap one at a time.
                    if !climbing.contains(&window) {
                        climbing.push(window);
                        husk.phase = Phase2::Climb { window, t: 0.0 };
                    }
                    continue;
                }
                husk.tear -= dt;
                if husk.tear <= 0.0 {
                    husk.tear = if enemy.kind == kind::JUGGERNAUT { 0.15 } else if kind::heavy(enemy.kind) { 0.6 } else { 1.0 } * rng.0.range(0.85, 1.2);
                    state.horde.planks[window as usize] = planks - 1;
                    enemy.attacks = enemy.attacks.wrapping_add(1);
                    fx.write(FxEvent::Sound { sfx: Sfx::Debris, at: Some(w.center + Vec3::Y * 1.6) });
                }
                continue;
            }
            Phase2::Climb { window, t } => {
                let w = layout.windows[window as usize];
                let t = t + dt / if enemy.kind == kind::VOLT { 0.7 } else { 1.1 };
                let k = t.min(1.0);
                let mut p = lane(&w, husk.lane).lerp(w.inside, k);
                p.y += (k * std::f32::consts::PI).sin() * 1.05;
                transform.translation = p;
                face(&mut transform, -w.out, dt);
                husk.phase = if t >= 1.0 { Phase2::Hunt } else { Phase2::Climb { window, t } };
                continue;
            }
            Phase2::Hunt => {}
        }
        // Mid-climb onto a crate, a counter, a ledge: follow the arc, nothing else.
        if let Some((from, to, top, t)) = husk.scale {
            let t = t + dt / if matches!(enemy.kind, kind::VOLT | kind::LEAPER) { 0.5 } else { 0.9 };
            let k = t.min(1.0);
            let mut p = from.lerp(to, k * k * (3.0 - 2.0 * k));
            p.y = p.y.max(from.y + (top + 0.1 - from.y) * (k * 1.6).min(1.0));
            transform.translation = p;
            face(&mut transform, (to - from).xz(), dt);
            husk.scale = (t < 1.0).then_some((from, to, top, t));
            continue;
        }
        // Mid-pounce: a crouch to coil, then a flying arc onto its robot.
        if let Some((from, to, target, t)) = husk.pounce {
            let t = t + dt / 0.5;
            face(&mut transform, (to - from).xz(), dt);
            if t < 0.0 {
                husk.pounce = Some((from, to, target, t));
                continue;
            }
            let k = t.min(1.0);
            let mut p = from.lerp(to, k);
            p.y += (k * std::f32::consts::PI).sin() * 1.1;
            transform.translation = p;
            if t < 1.0 {
                husk.pounce = Some((from, to, target, t));
                continue;
            }
            husk.pounce = None;
            husk.cooldown = 0.7;
            fx.write(FxEvent::Sound { sfx: Sfx::Land, at: Some(to) });
            if let Ok((_, mut player, robot, mut health, mut arsenal)) = players.get_mut(target)
                && health.alive()
                && !state.horde.is_down(player.id)
                && robot.translation.distance(to) < reach + 0.7
            {
                let damage = def.damage * 1.2;
                health.hp -= damage;
                player.calm = 0.0;
                fx.write(FxEvent::hurt(player.id, damage, health.max));
                fx.write(FxEvent::Sound { sfx: Sfx::ImpactMetal, at: Some(robot.translation + Vec3::Y) });
                if health.hp <= 0.0 {
                    go_down(&mut state.horde, &content, &player, &mut health, &mut arsenal, solo, &mut fx);
                }
            }
            continue;
        }

        // Blinded by a flash: it reels on the spot, clawing at nothing.
        if husk.daze > 0.0 {
            husk.swipe = None;
            enemy.melee_progress = 0;
            husk.frenzy = 0.0;
            let wobble = Quat::from_rotation_y((husk.daze * 3.1).sin() * 1.6 * dt);
            transform.rotation = wobble * transform.rotation;
            continue;
        }
        // A committed swipe stays on its original target, even during a dodge.
        let frenzied = husk.frenzy > 0.0;
        husk.frenzy = (husk.frenzy - dt).max(0.0);
        husk.ability -= dt;
        husk.cooldown -= dt * if frenzied { 1.6 } else { 1.0 };
        if let Some(mut swipe) = husk.swipe {
            let previous = swipe.progress;
            swipe.progress += dt / swipe_time;
            enemy.melee_progress = (swipe.progress * 255.0).round().clamp(1.0, 255.0) as u8;
            if let Ok((_, mut player, target, mut health, mut arsenal)) = players.get_mut(swipe.target) {
                let goal = target.translation;
                if previous < SWIPE_IMPACT {
                    face(&mut transform, (goal - here).xz(), dt);
                }
                if previous < SWIPE_IMPACT && swipe.progress >= SWIPE_IMPACT
                    && health.alive() && !state.horde.is_down(player.id)
                    && swipe_reaches(here, goal, claw_height, reach + 0.45, &statics, &closed)
                {
                    husk.idle = 0.0;
                    husk.helped = 0;
                    // Missing an arm (or both: just teeth) takes the weight out of it.
                    let damage = def.damage * (1.0 - 0.3 * (enemy.limbs & crate::player::limb::ARMS).count_ones() as f32);
                    health.hp -= damage;
                    fx.write(FxEvent::hurt(player.id, damage, health.max));
                    player.calm = 0.0;
                    fx.write(FxEvent::Sound { sfx: Sfx::ImpactMetal, at: Some(goal + Vec3::Y) });
                    if health.hp <= 0.0 {
                        go_down(&mut state.horde, &content, &player, &mut health, &mut arsenal, solo, &mut fx);
                    }
                }
            }
            if swipe.progress >= 1.0 {
                husk.swipe = None;
                enemy.melee_progress = 0;
            } else {
                husk.swipe = Some(swipe);
            }
            continue;
        }

        // Hunting: pick the nearest robot now and then.
        husk.retarget -= dt;
        if husk.retarget <= 0.0 || husk.target.is_none_or(|e| !targets.iter().any(|(t, _)| *t == e)) {
            husk.retarget = 0.6;
            husk.target = targets.iter().min_by(|a, b| a.1.distance_squared(here).total_cmp(&b.1.distance_squared(here))).map(|(e, _)| *e);
        }
        let Some(&(target, goal)) = husk.target.and_then(|e| targets.iter().find(|(t, _)| *t == e)) else {
            continue;
        };
        let to_goal = goal - here;
        let distance = to_goal.xz().length();
        // (Rock counts too: no spitting or screaming at a robot through a cliff.)
        let sees = || {
            let (from, to) = (here + Vec3::Y * 1.4, goal + Vec3::Y * 1.2);
            let span = to - from;
            clear_segment(from, to, &statics, &closed) && map.raycast(from, span.normalize_or(Vec3::NEG_Z), span.length()) >= span.length() - 0.1
        };
        // Special moves: the leaper's pounce, the spitter's acid, the shrieker's scream.
        let mut hold = false;
        // Rocked back by a hit: no special move until it has its feet again.
        // A slam on its way down: stand and let it land.
        if husk.slam > 0.0 {
            husk.slam -= dt;
            face(&mut transform, to_goal.xz(), dt);
            if husk.slam <= 0.0 {
                horde.slams.push(here + (transform.rotation * Vec3::NEG_Z) * 1.2);
            }
            continue;
        }
        match if husk.stagger > 0.0 { u16::MAX } else { enemy.kind } {
            kind::JUGGERNAUT if husk.ability <= 0.0 && distance < SLAM_RADIUS - 1.0 && (goal.y - here.y).abs() < 1.2 && sees() => {
                husk.slam = 0.75;
                husk.cast = 1.1;
                husk.ability = rng.0.range(SLAM_EVERY.0, SLAM_EVERY.1);
                enemy.attacks = enemy.attacks.wrapping_add(1);
                fx.write(FxEvent::Sound { sfx: Sfx::Shriek, at: Some(here + Vec3::Y * 3.0) });
                continue;
            }
            kind::LEAPER if husk.ability <= 0.0 && distance > POUNCE_RANGE.0 && distance < POUNCE_RANGE.1 && (goal.y - here.y).abs() < 0.8 && sees() && nav.nav.line_clear(here, goal) => {
                let dir = to_goal.xz().normalize_or_zero();
                let land = goal.xz() - dir * 0.9;
                let to = Vec3::new(land.x, ground_under(&map, &statics, land.x, land.y, goal.y + 0.3), land.y);
                if free(to) {
                    husk.pounce = Some((here, to, target, -0.35));
                    husk.ability = rng.0.range(4.5, 6.5);
                    husk.path.clear();
                    enemy.attacks = enemy.attacks.wrapping_add(1);
                    fx.write(FxEvent::Sound { sfx: Sfx::Pounce, at: Some(here + Vec3::Y) });
                    continue;
                }
                husk.ability = 0.5;
            }
            kind::SPITTER if distance > 4.0 && distance < 17.0 && sees() => {
                // Keeps its distance while it has a clear lob, closes in otherwise.
                hold = distance < 13.0;
                if husk.ability <= 0.0 {
                    let forward = (transform.rotation * Vec3::NEG_Z).normalize_or_zero();
                    let from = here + Vec3::Y * 1.55 + forward * 0.3;
                    let aim = goal + Vec3::Y * 0.9;
                    let flight = (distance / 12.0).clamp(0.45, 1.3);
                    let velocity = (aim - from) / flight + Vec3::Y * 0.5 * ACID_GRAVITY * flight;
                    horde.globs.push(Glob { at: from, velocity, life: flight + 0.6 });
                    crate::combat::spawn_projectile(&mut commands, &mut ids, from, crate::combat::Projectile {
                        velocity,
                        gravity: ACID_GRAVITY,
                        damage: 0.0,
                        splash: 0.0,
                        look: oz_core::content::ShotLook::Acid,
                        owner: None,
                        team: 255,
                        life: flight + 0.6,
                        effect: crate::combat::Impact::Blast,
                    });
                    fx.write(FxEvent::Sound { sfx: Sfx::Spit, at: Some(from) });
                    husk.cast = 0.65;
                    husk.ability = rng.0.range(3.0, 4.5);
                    enemy.attacks = enemy.attacks.wrapping_add(1);
                }
            }
            kind::SHRIEKER if husk.ability <= 0.0 && distance < 22.0 && sees() => {
                horde.shrieks.push(here);
                husk.ability = rng.0.range(10.0, 13.0);
                husk.frenzy = FRENZY_SECONDS;
                husk.cast = 1.2;
                enemy.attacks = enemy.attacks.wrapping_add(1);
                fx.write(FxEvent::Sound { sfx: Sfx::Shriek, at: Some(here + Vec3::Y * 1.6) });
            }
            _ => {}
        }
        if husk.cooldown <= 0.0 && husk.stagger <= 0.0 && husk.cast <= 0.0 && swipe_reaches(here, goal, claw_height, reach, &statics, &closed) {
            husk.swipe = Some(Swipe { target, progress: 0.0 });
            husk.cooldown = swipe_time * SWIPE_IMPACT + def.attack_interval;
            enemy.attacks = enemy.attacks.wrapping_add(1);
            enemy.melee_progress = 1;
            continue;
        }

        // Its robot is up on something (a crate, a counter, a low roof)? Close by, haul
        // itself up after it, the way a robot vaults.
        if goal.y - here.y > 0.45 && distance < 3.2 && !husk.crawl {
            let dir = Vec3::new(to_goal.x, 0.0, to_goal.z);
            if let Some((to, top)) = crate::player::vault_target(&map, &statics, here, dir)
                && top - here.y <= HUSK_CLIMB
                && to.y > here.y + 0.3
                && !closed.iter().any(|b| door_in_the_way(b, to, 0.3))
            {
                husk.scale = Some((here, to, top, 0.0));
                husk.path.clear();
                fx.write(FxEvent::Sound { sfx: Sfx::ImpactMetal, at: Some(here + Vec3::Y) });
                continue;
            }
        }
        // Where to step: straight at the robot when the way is clear, else along a path.
        husk.repath -= dt;
        let direct = distance < 16.0 && nav.nav.line_clear(here, goal);
        let mut aim = goal;
        if !direct {
            if (husk.path.is_empty() || husk.repath <= 0.0) && searches > 0 {
                searches -= 1;
                husk.repath = rng.0.range(1.2, 2.0);
                husk.path = nav.hunt(here, goal).unwrap_or_default().into();
            }
            while let Some(p) = husk.path.front() {
                let gap = p.xz().distance_squared(here.xz());
                let cuts = || husk.path.get(1).is_none_or(|next| nav.nav.line_clear(here, *next));
                if gap < AT_WAYPOINT * AT_WAYPOINT || gap < NEAR_WAYPOINT * NEAR_WAYPOINT && cuts() {
                    husk.path.pop_front();
                } else {
                    break;
                }
            }
            if let Some(next) = husk.path.front() {
                aim = *next;
            }
        } else {
            husk.path.clear();
        }
        let mut dir = (aim - here).xz().normalize_or_zero();
        if husk.dodge > 0.0 {
            husk.dodge -= dt;
            dir = (Vec2::new(-dir.y, dir.x) * husk.dodge_side + dir * 0.4).normalize_or_zero();
        }
        let pace = if hurry { husk.speed.max(if enemy.kind == kind::CRAWLER { 1.7 } else { 3.0 }) } else { husk.speed } * if frenzied { 1.45 } else { 1.0 };
        // Close in until well inside claw reach (stopping just outside it left husks standing
        // next to a robot that never moved, never swinging).
        // Staggered, or screaming, it stands its ground (while a shove still carries it).
        let speed = if hold || husk.stagger > 0.0 || husk.cast > 0.0 || (direct && distance < reach * 0.7) { 0.0 } else { pace * slow };
        let mut step = dir * speed + husk.shove;
        // Shoulder past other husks instead of stacking up.
        let mut push = Vec2::ZERO;
        grid.for_each_near(here, def.radius + 1.2, |other| {
            if other.entity != entity {
                let away = (here - other.pos).xz();
                let gap = away.length();
                let overlap = def.radius + other.radius.min(0.45) - gap;
                if overlap > 0.0 && gap > 1e-3 {
                    push += away / gap * overlap;
                }
            }
        });
        step += push.clamp_length_max(1.0) * 2.5;
        let delta = step * dt;
        // (Along the foot of a cliff, when one is in the way.)
        let delta = map.along_cliff(here.xz(), delta, here.y).unwrap_or(delta);
        let mut p = here;
        // Somehow inside something (shouldered in by the crowd, landed on an edge): step out
        // to the nearest clear spot rather than stand there jammed for good.
        if !free(p) {
            let out = [0.12f32, 0.25, 0.4, 0.6].into_iter().find_map(|r| {
                (0..8).map(|k| p + (Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_4) * Vec3::X) * r).find(|q| free(*q))
            });
            if let Some(out) = out {
                p = out;
            }
        }
        // Along a wall that stands at an angle, when one is in the way.
        let lift = HUSK_STEP - oz_core::collide::STEP;
        let ahead = Vec3::new(p.x + delta.x, p.y, p.z + delta.y);
        let along = (!free(ahead)).then(|| statics.slide(p.xz(), delta, p.y + lift, 1.5 - lift, 0.28, &closed)).flatten().map(|s| Vec3::new(p.x + s.x, p.y, p.z + s.y)).filter(|q| free(*q));
        let (start, delta) = (p, if along.is_some() { Vec2::ZERO } else { delta });
        p = along.unwrap_or(start);
        let tryx = Vec3::new(p.x + delta.x, p.y, p.z);
        if free(tryx) {
            p = tryx;
        }
        let tryz = Vec3::new(p.x, p.y, p.z + delta.y);
        if free(tryz) {
            p = tryz;
        }
        let mut y = ground_under(&map, &statics, p.x, p.z, p.y + HUSK_STEP - 0.12).max(layout.ground - 0.5);
        if y < here.y - 0.6 {
            y = here.y - (here.y - y).min(8.0 * dt);
        }
        // Off a ledge: only drop once the whole body is past the edge. Dropping as soon as
        // its middle cleared sank it into the side of the block, where it stuck.
        if y < p.y && !free(Vec3::new(p.x, y, p.z)) {
            y = p.y;
        }
        p.y = y;
        transform.translation = p;
        face(&mut transform, if distance < 3.0 { to_goal.xz() } else { dir }, dt);

        // Stuck: try a new path, round the other side. (Still stuck after that: the watchdog.)
        husk.check -= dt;
        if husk.check <= 0.0 {
            husk.check = 4.0;
            // (A spitter keeping its distance to lob acid is standing still on purpose.)
            if hold {
                husk.idle = 0.0;
            }
            if husk.last.distance(p) < 0.6 && distance > 3.0 && !hold {
                husk.path.clear();
                husk.repath = 0.0;
                husk.dodge = 0.9;
                husk.dodge_side = if rng.0.chance(0.5) { 1.0 } else { -1.0 };
            }
            husk.last = p;
        }
    }
    // The juggernauts' health together, for everyone's boss bar.
    let boss_left: f32 = husks.iter().filter(|(_, _, e, _, h)| e.kind == kind::JUGGERNAUT && h.alive()).map(|(.., h)| h.hp.max(0.0)).sum();
    let boss = if horde.boss_max > 0.0 { (boss_left / horde.boss_max).clamp(0.0, 1.0) } else { 0.0 };
    if (state.horde.boss - boss).abs() > 0.004 || (boss == 0.0 && state.horde.boss != 0.0) {
        state.horde.boss = boss;
    }
    // What each is doing, for every client's animation.
    for (_, _, mut enemy, husk, health) in &mut husks {
        if !health.alive() {
            continue;
        }
        let mut bits = 0;
        if husk.crawl {
            bits |= pose::CRAWL;
        }
        if let Some((.., t)) = husk.pounce {
            bits |= if t < 0.0 { pose::COIL } else { pose::LEAP };
        }
        if husk.scale.is_some() || matches!(husk.phase, Phase2::Climb { .. }) {
            bits |= pose::CLIMB;
        }
        if matches!(husk.phase, Phase2::Tear { .. }) && husk.swipe.is_none() {
            bits |= pose::TEAR;
        }
        if husk.cast > 0.0 {
            bits |= pose::CAST;
        }
        if husk.daze > 0.0 {
            bits |= pose::DAZED;
        }
        if husk.frenzy > 0.0 {
            bits |= pose::FRENZY;
        }
        if enemy.pose != bits {
            enemy.pose = bits;
        }
    }
    // Husks that lost their legs come back on their hands.
    for (entity, at, rotation, fraction, limbs) in crawlers {
        commands.entity(entity).despawn();
        let hp = husk_health(state.horde.round) * fraction.max(0.05);
        let crawler = spawn_husk(&mut commands, &mut ids, &content, kind::CRAWLER, at, Phase2::Hunt, hp, 1.0, &mut rng);
        // An arm it lost before stays lost.
        let limbs = limbs & crate::player::limb::ARMS;
        commands.entity(crawler).insert((Transform::from_translation(at).with_rotation(rotation), Enemy { kind: kind::CRAWLER, think: f32::MAX, limbs, ..default() }));
        fx.write(FxEvent::Sound { sfx: Sfx::LimbOff, at: Some(at + Vec3::Y * 0.5) });
    }
}

fn swipe_reaches(here: Vec3, goal: Vec3, claw_height: f32, reach: f32, statics: &Statics, closed: &[Aabb]) -> bool {
    let difference = goal - here;
    // Claws reach up at legs on a ledge a little higher than down at a robot below.
    if difference.xz().length_squared() > reach * reach || difference.y > 1.45 || difference.y < -1.2 {
        return false;
    }
    let from = here + Vec3::Y * claw_height;
    let to = goal + Vec3::Y * claw_height.max(0.55);
    clear_segment(from, to, statics, closed)
}

#[cfg(test)]
#[test]
fn a_swing_carries_over_waist_high_cover() {
    use oz_core::collide::StaticWorld;
    use std::sync::Arc;
    let mut world = StaticWorld::new(10.0);
    // A counter 1.1 m high between them.
    world.add(Aabb::new(Vec3::new(0.5, 0.55, 0.0), Vec3::new(0.15, 0.55, 0.6)));
    assert!(swipe_reaches(Vec3::ZERO, Vec3::X, 1.35, 1.2, &Statics(Arc::new(world)), &[]));
}

/// Metres from a place on the way at which a husk is there, and at which it may already make
/// for the next.
const AT_WAYPOINT: f32 = 0.18;
const NEAR_WAYPOINT: f32 = 0.6;

/// Does a shut door stand in the way of a body `radius` wide with its feet at `feet`? Only on
/// its own storey: a door upstairs does not block the open doorway right under it.
fn door_in_the_way(door: &Aabb, feet: Vec3, radius: f32) -> bool {
    door.touches(feet.x, feet.z, radius) && feet.y < door.center.y + door.half.y && feet.y + 1.5 > door.center.y - door.half.y
}

fn closed_doors(layout: &HordeLayout, state: &HordeState) -> Vec<Aabb> {
    layout.doors.iter().enumerate().filter(|(i, _)| !state.door_open(*i)).map(|(_, door)| door.aabb).collect()
}

fn clear_segment(from: Vec3, to: Vec3, statics: &StaticWorld, closed: &[Aabb]) -> bool {
    let offset = to - from;
    let distance = offset.length();
    if distance <= 1e-4 {
        return true;
    }
    let direction = offset / distance;
    statics.raycast(from, direction, distance).is_none()
        && !closed.iter().any(|door| door.ray(from, direction, distance).is_some())
}

#[cfg(test)]
#[test]
fn shots_through_a_husk_find_the_limb_they_clip() {
    use crate::player::limb;
    // A husk at the origin facing -Z (its right is +X), shot at from in front.
    let husk = Transform::default();
    let enemy = Enemy { kind: kind::HUSK, ..default() };
    let shoot = |x: f32, y: f32| struck_part(&enemy, &husk, Vec3::new(x, y, -6.0), Vec3::Z);
    assert_eq!(shoot(0.0, 1.62), (true, false, 0), "the head");
    assert_eq!(shoot(0.0, 1.1), (false, false, 0), "the middle of the chest");
    assert_eq!(shoot(0.26, 1.1).2, limb::RIGHT_ARM, "the right edge of the chest");
    assert_eq!(shoot(-0.26, 1.1).2, limb::LEFT_ARM, "the left edge of the chest");
    assert_eq!(shoot(-0.12, 0.3), (false, true, limb::LEFT_LEG), "the left leg");
    assert_eq!(shoot(0.12, 0.3), (false, true, limb::RIGHT_LEG), "the right leg");
    // Coiled to pounce, its head is lower: a shot where it stood tall misses the head.
    let coiled = Enemy { kind: kind::HUSK, pose: pose::COIL, ..default() };
    assert!(!struck_part(&coiled, &husk, Vec3::new(0.0, 1.62, -6.0), Vec3::Z).0);
    assert!(struck_part(&coiled, &husk, Vec3::new(0.0, 1.25, -6.0), Vec3::Z).0);
    // Down on its hands, it is shot low.
    let crawling = Enemy { kind: kind::HUSK, pose: pose::CRAWL, ..default() };
    assert_eq!(body_spheres(&crawling, &husk), standing_spheres(kind::CRAWLER, &husk));
}

#[cfg(test)]
#[test]
fn swipe_cannot_reach_through_walls_closed_doors_or_between_floors() {
    use oz_core::collide::StaticWorld;
    use std::sync::Arc;

    let here = Vec3::ZERO;
    let target = Vec3::X;
    let blocker = Aabb::new(Vec3::new(0.5, 1.0, 0.0), Vec3::new(0.1, 1.0, 0.5));
    let clear = Statics(Arc::new(StaticWorld::new(10.0)));
    assert!(swipe_reaches(here, target, 1.0, 1.2, &clear, &[]));
    assert!(!swipe_reaches(here, target + Vec3::Y * 2.0, 1.0, 1.2, &clear, &[]));
    assert!(!swipe_reaches(here, target, 1.0, 1.2, &clear, &[blocker]));
    let mut walled = StaticWorld::new(10.0);
    walled.add(blocker);
    assert!(!swipe_reaches(here, target, 1.0, 1.2, &Statics(Arc::new(walled)), &[]));
}

/// Seconds a husk right beside a flashbang stays dazed (heavies half that, the boss a quarter).
pub const FLASH_DAZE: f32 = 12.0;

/// Flashes leave husks that saw them reeling; blasts throw the ones close by off their feet.
fn husk_reactions(mut events: MessageReader<FxEvent>, statics: Res<Statics>, mut husks: Query<(&Transform, &Enemy, &mut Husk, &Health)>) {
    for event in events.read() {
        match *event {
            FxEvent::Flash { at, radius, seconds } => {
                for (transform, enemy, mut husk, health) in &mut husks {
                    let eye = transform.translation + Vec3::Y * if enemy.kind == kind::CRAWLER { 0.5 } else { 1.5 };
                    let to = at - eye;
                    let distance = to.length();
                    if !health.alive() || distance > radius * 1.2 || statics.raycast(eye, to / distance.max(1e-3), distance).is_some() {
                        continue;
                    }
                    // Long enough to really matter: a husk right by the bang reels for
                    // `FLASH_DAZE` seconds, one at the edge of its reach for half that.
                    let strength = (1.0 - distance / (radius * 1.2)).clamp(0.5, 1.0);
                    husk.daze = husk.daze.max(FLASH_DAZE.max(seconds) * strength * if enemy.kind == kind::JUGGERNAUT { 0.25 } else if kind::heavy(enemy.kind) { 0.5 } else { 1.0 });
                }
            }
            FxEvent::Explosion { at, radius } => {
                for (transform, enemy, mut husk, health) in &mut husks {
                    let away = (transform.translation - at).xz();
                    let distance = away.length();
                    if !health.alive() || distance > radius * 1.4 || husk.pounce.is_some() || husk.scale.is_some() {
                        continue;
                    }
                    let force = (1.0 - distance / (radius * 1.4)) * if enemy.kind == kind::JUGGERNAUT { 0.0 } else if kind::heavy(enemy.kind) { 2.0 } else { 6.0 };
                    husk.shove += away.normalize_or(Vec2::X) * force;
                    husk.stagger = husk.stagger.max(0.35 + 0.4 * force / 6.0);
                }
            }
            _ => {}
        }
    }
}

/// Authority (before hits are applied): points, headshots, melee, crawlers, power-up drops.
#[allow(clippy::too_many_arguments)]
fn score_hits(
    mut hits: MessageReader<Hit>,
    map: Res<Map>,
    statics: Res<Statics>,
    mut nav: ResMut<HordeNav>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    mut players: Query<(&mut Player, &Transform, &PlayerInput, &Health)>,
    mut husks: Query<(&Transform, &mut Enemy, &mut Health, &mut Husk), Without<Player>>,
    mut pending: Local<HashMap<Entity, f32>>,
    mut paid: Local<Vec<(Entity, u8)>>,
    mut horde: ResMut<Horde>,
    mut fx: MessageWriter<FxEvent>,
) {
    let Some(layout) = map.horde.as_deref() else { return };
    pending.clear();
    paid.clear();
    for hit in hits.read() {
        let Ok((transform, mut enemy, mut health, mut husk)) = husks.get_mut(hit.target) else { continue };
        let hp = *pending.entry(hit.target).or_insert(health.hp);
        if hp <= 0.0 {
            continue;
        }
        let shooter = hit.by.and_then(|id| players.iter().find(|(p, ..)| p.id == id).map(|(p, t, input, _)| (p.id, t.translation + Vec3::Y * input.eye(), input.aim_dir(), p.melee > 0.7)));
        let (head, legs, melee, part, shot_dir) = match shooter {
            Some((_, eye, dir, melee)) => {
                let (head, legs, part) = struck_part(&enemy, transform, eye, dir);
                (head && !melee, legs && !melee, melee, if melee { 0 } else { part }, dir)
            }
            None => (false, false, false, 0, Vec3::ZERO),
        };
        // Headshots hurt three times as much; the killswitch drops anything in one.
        let bonus = if state.horde.insta > 0.0 && hit.by.is_some() {
            hp * 10.0
        } else if head {
            hit.amount * 2.0
        } else {
            0.0
        };
        // The juggernaut's plating soaks most of what does not hit its screen.
        let armour = if enemy.kind == kind::JUGGERNAUT && !head && state.horde.insta <= 0.0 { hit.amount * 0.6 } else { 0.0 };
        let bonus = bonus - armour;
        if bonus != 0.0 {
            health.hp = (health.hp - bonus).max(0.01);
        }
        let left = hp - hit.amount - bonus;
        pending.insert(hit.target, left);
        if legs && left > 0.0 && enemy.kind == kind::HUSK {
            husk.legs += hit.amount;
            if husk.legs > health.max * 0.45 && rng.0.chance(0.5) {
                husk.crawl = true;
            }
        }
        // Limbs come off: a leg leaves it limping (both, crawling), an arm takes the weight
        // out of its swing.
        if left > 0.0 && part != 0 && enemy.kind != kind::CRAWLER {
            use crate::player::limb;
            let index = part.trailing_zeros() as usize;
            husk.wounds[index] += hit.amount + bonus;
            // Only a plain husk can lose both legs (it goes down on its hands); the others
            // keep one to hop on.
            let last_leg = part & limb::LEGS != 0 && enemy.limbs & limb::LEGS != 0 && enemy.kind != kind::HUSK;
            if husk.wounds[index] > health.max * 0.25 && enemy.limbs & part == 0 && !last_leg && enemy.kind != kind::JUGGERNAUT && rng.0.chance(0.7) {
                enemy.limbs |= part;
                if let Some(s) = hit.by.and_then(|id| state.horde.survivor_mut(id)) {
                    s.limbs += 1;
                }
                if part & limb::LEGS != 0 {
                    husk.speed *= 0.72;
                    husk.stagger = husk.stagger.max(0.6);
                    if enemy.limbs & limb::LEGS == limb::LEGS || (enemy.kind == kind::HUSK && rng.0.chance(0.35)) {
                        husk.crawl = enemy.kind == kind::HUSK;
                    }
                }
            }
        }
        // A heavy hit rocks it back on its heels, shoved along the shot.
        let weight = (hit.amount + bonus) / health.max.max(1.0);
        if left > 0.0 && weight > 0.18 && !melee && !kind::heavy(enemy.kind) {
            husk.stagger = husk.stagger.max((0.2 + weight * 0.6).min(0.55));
            husk.shove += shot_dir.xz().normalize_or_zero() * (weight * 5.0).min(2.5);
        } else if melee && left > 0.0 {
            husk.stagger = husk.stagger.max(0.3);
            husk.shove += shot_dir.xz().normalize_or_zero() * if enemy.kind == kind::JUGGERNAUT { 0.0 } else if kind::heavy(enemy.kind) { 0.6 } else { 2.2 };
        }
        // A volt husk scrapped by someone goes off (a meltdown just switches it off).
        if left <= 0.0 && enemy.kind == kind::VOLT && hit.by.is_some() {
            horde.bursts.push((transform.translation, hit.by));
        }
        let Some(id) = hit.by else { continue };
        let magnet = state.horde.survivor(id).is_some_and(|s| s.has(perk::SCRAP_MAGNET));
        if left <= 0.0 {
            let points = if melee {
                130
            } else if head {
                100
            } else {
                60
            };
            state.horde.earn(id, if magnet { points * 3 / 2 } else { points });
            state.horde.kills += 1;
            // A juggernaut down: everyone is paid, and it leaves a full load and a killswitch.
            if enemy.kind == kind::JUGGERNAUT {
                state.horde.bosses += 1;
                let ids: Vec<u8> = state.horde.survivors.iter().map(|s| s.id).collect();
                for survivor in ids {
                    state.horde.earn(survivor, BOSS_BONUS);
                }
                let at = transform.translation;
                for (k, kind) in [drop::AMMO, drop::INSTA].into_iter().enumerate() {
                    let side = if k == 0 { -1.0 } else { 1.0 };
                    let spot = drop_position(at + Vec3::X * side, at, &map, layout, &statics, &mut nav, &state.horde).unwrap_or(at + Vec3::Y * 0.9);
                    state.horde.drops.push(Drop { kind, at: spot, ttl: 40.0 });
                }
                fx.write(FxEvent::notice(format!("THE JUGGERNAUT IS SCRAP - {BOSS_BONUS} POINTS EACH")));
                fx.write(FxEvent::Sound { sfx: Sfx::Streak, at: None });
            }
            if let Some(s) = state.horde.survivor_mut(id) {
                s.kills += 1;
                s.headshots += head as u16;
            }
            if let Some((mut player, ..)) = players.iter_mut().find(|(p, ..)| p.id == id) {
                player.kills = player.kills.saturating_add(1);
            }
            // Now and then a husk leaves something behind, and surely after enough kills.
            horde.since_drop += 1;
            let due = horde.since_drop >= drop_every(state.horde.round);
            if horde.drops < 4 && (due || rng.0.chance(if magnet { 0.07 } else { 0.035 })) {
                let at = transform.translation;
                let survivor = players.iter().filter(|(p, _, _, hp)| hp.alive() && !state.horde.is_down(p.id))
                    .map(|(_, t, _, _)| t.translation)
                    .min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at)));
                if let Some(from) = survivor {
                    let position = drop_position(at, from, &map, layout, &statics, &mut nav, &state.horde)
                        .or_else(|| due.then(|| drop_position(from, from, &map, layout, &statics, &mut nav, &state.horde)).flatten());
                    if let Some(at) = position {
                        let kind = pick_drop(horde.last_drop, &mut rng);
                        horde.last_drop = kind;
                        horde.since_drop = 0;
                        horde.drops += 1;
                        state.horde.drops.push(Drop { kind, at, ttl: 26.0 });
                    }
                }
            }
        } else if !paid.contains(&(hit.target, id)) {
            paid.push((hit.target, id));
            state.horde.earn(id, 10);
        }
    }
}

fn drop_position(at: Vec3, from: Vec3, map: &GameMap, layout: &HordeLayout, statics: &StaticWorld, nav: &mut HordeNav, state: &HordeState) -> Option<Vec3> {
    let open = layout.open_zones(state.doors);
    let closed = closed_doors(layout, state);
    let mut place = |offset: Vec2| {
        let (x, z) = (at.x + offset.x, at.z + offset.y);
        let feet = ground_under(map, statics, x, z, at.y);
        let p = Vec3::new(x, feet, z);
        if !map.in_bounds(x, z)
            || !layout.zones.iter().enumerate().any(|(i, zone)| open & (1 << i) != 0 && zone.holds(p))
            || !nav.nav.walkable(p)
            || statics.blocked(x, z, feet, 1.4, 0.32)
            || closed.iter().any(|door| door_in_the_way(door, Vec3::new(x, feet, z), 0.32))
            || (!nav.nav.line_clear(from, p) && nav.path(from, p).is_none())
        {
            return None;
        }
        Some(p + Vec3::Y * 0.9)
    };
    if let Some(p) = place(Vec2::ZERO) {
        return Some(p);
    }
    for radius in [0.75, 1.5, 2.25, 3.0] {
        for spoke in 0..8 {
            let direction = Vec2::from_angle(spoke as f32 * std::f32::consts::FRAC_PI_4);
            if let Some(p) = place(radius * direction) {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(test)]
#[test]
fn horde_drops_require_open_walkable_ground_connected_to_a_survivor() {
    use oz_core::worldgen::{Layout, WorldRecipe};

    let map = GameMap::generate(WorldRecipe::horde(Layout::CinderWorks));
    let layout = map.horde.as_ref().unwrap();
    let mut statics = StaticWorld::new(map.recipe.half_extent);
    for solid in map.solids() {
        statics.add(solid);
    }
    let state = HordeState::default();
    let mut nav = HordeNav::build(&map, layout, state.doors);
    let from = map.ground(map.spawn.x, map.spawn.y);
    let placed = drop_position(from, from, &map, layout, &statics, &mut nav, &state).expect("the starting zone can hold drops");
    assert!(layout.zones[0].contains(placed.xz()));
    assert!(nav.nav.walkable(placed - Vec3::Y * 0.9));

    let middle = layout.zones[1].point(0.5, 0.5);
    let closed_zone = map.ground(middle.x, middle.y);
    assert!(drop_position(closed_zone, from, &map, layout, &statics, &mut nav, &state).is_none());
    let outside = Vec3::X * (map.recipe.half_extent + 10.0);
    assert!(drop_position(outside, from, &map, layout, &statics, &mut nav, &state).is_none());
}

/// Kills between sure power-ups: often early on, less so as the rounds swell.
pub fn drop_every(round: u16) -> u32 {
    (20 + 3 * round as u32).min(70)
}

/// A power-up by weight, never the same one twice running.
fn pick_drop(last: u8, rng: &mut SimRng) -> u8 {
    let total: u32 = (0..drop::COUNT).filter(|k| *k != last).map(|k| drop::WEIGHTS[k as usize]).sum();
    let mut roll = rng.0.below(total.max(1) as usize) as u32;
    for k in (0..drop::COUNT).filter(|k| *k != last) {
        let w = drop::WEIGHTS[k as usize];
        if roll < w {
            return k;
        }
        roll -= w;
    }
    drop::AMMO
}

/// Authority: what the perks do.
fn perk_effects(time: Res<Time>, state: Res<MatchState>, mut players: Query<(&mut Player, &mut Health, &mut Arsenal)>) {
    let dt = sim_dt(&time);
    for (mut player, mut health, mut arsenal) in &mut players {
        let Some(s) = state.horde.survivor(player.id) else { continue };
        if s.down || !health.alive() {
            continue;
        }
        let max = if s.has(perk::IRON_HIDE) { 250.0 } else { 100.0 };
        if health.max != max {
            let gained = max > health.max;
            health.max = max;
            health.hp = if gained { max } else { health.hp.min(max) };
        }
        let fleet = s.has(perk::FLEETFOOT) as u8;
        if player.perk != fleet {
            player.perk = fleet;
        }
        if s.has(perk::QUICKFIX) && arsenal.reload > 0.0 {
            arsenal.reload = (arsenal.reload - dt * 0.85).max(0.001);
        }
        // Hair Trigger works on every gun for as long as the perk is held, and takes no slots.
        let hair = s.has(perk::HAIR_TRIGGER);
        if arsenal.weapons.iter().any(|w| w.hair != hair) {
            arsenal.weapons.iter_mut().for_each(|w| w.hair = hair);
        }
    }
}

/// Authority: bot squadmates defend their room, shoot husks they can see, pick up the
/// fallen, and run errands near the squad when nothing needs shooting.
#[allow(clippy::too_many_arguments)]
fn horde_bots(
    time: Res<Time>,
    statics: Res<Statics>,
    content: Res<Content>,
    map: Res<Map>,
    state: Res<MatchState>,
    nav: Option<ResMut<HordeNav>>,
    mut horde: ResMut<Horde>,
    mut rng: ResMut<SimRng>,
    mut bots: Query<(&Player, &Transform, &mut PlayerInput, &mut Arsenal, &Health, &mut HordeBot, Option<&mut crate::combat::Stunned>), With<Bot>>,
    people: Query<(&Player, &Transform, &Health), Without<HordeBot>>,
    husks: Query<(Entity, &Transform, &Enemy), With<Husk>>,
    solids: crate::around::Solids<(crate::combat::Barriers, Without<Player>)>,
    smokes: Query<(&Transform, &crate::combat::SmokeCloud), Without<Player>>,
    mut orders: MessageWriter<CommandEvent>,
) {
    let Some(mut nav) = nav else { return };
    // Could a shot get from here to there? The same test the bullets take.
    let clear = |a: Vec3, b: Vec3| clear_shot(&map, &statics, &solids, a, b) && !crate::combat::smoke_between(&smokes, a, b);
    let dt = sim_dt(&time);
    let now = time.elapsed_secs();
    let mut downed: Vec<(u8, Vec3)> = people.iter().chain(bots.iter().map(|(p, t, _, _, h, ..)| (p, t, h))).filter(|(p, _, h)| h.alive() && state.horde.is_down(p.id)).map(|(p, t, _)| (p.id, t.translation)).collect();
    let leader = people.iter().filter(|(p, _, h)| h.alive() && !state.horde.is_down(p.id)).map(|(_, t, _)| t.translation).next();
    let enemies: Vec<(Vec3, u16)> = husks.iter().map(|(_, t, e)| (t.translation, e.kind)).collect();
    // Where to shoot each (its body as it is now: crouched, crawling...), and what it is up to.
    let marks: Vec<Mark> = husks.iter().map(|(entity, t, e)| Mark { entity, at: t.translation, body: body_spheres(e, t), pose: e.pose }).collect();
    // Power-ups lying about: the closest bot goes for each.
    let mut fetch: HashMap<u8, Vec3> = HashMap::new();
    for drop in &state.horde.drops {
        let closest = bots.iter()
            .filter(|(p, _, _, _, h, ..)| h.alive() && !state.horde.is_down(p.id) && !fetch.contains_key(&p.id))
            .map(|(p, t, ..)| (p.id, t.translation.distance(drop.at)))
            .filter(|(_, d)| *d < 22.0 && *d < drop.ttl * 4.0)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        // A person right by it takes it themselves.
        let theirs = people.iter().any(|(p, t, h)| h.alive() && !state.horde.is_down(p.id) && t.translation.distance(drop.at) < 5.0);
        if let Some((id, _)) = closest.filter(|_| !theirs) {
            fetch.insert(id, Vec3::new(drop.at.x, drop.at.y - 0.9, drop.at.z));
        }
    }
    downed.sort_unstable_by_key(|(id, _)| *id);
    let mut rescue = HashMap::new();
    for &(patient, at) in &downed {
        let human_reviver = state.horde.survivor(patient).is_some_and(|s| {
            people.iter().any(|(player, _, health)| player.id == s.reviver && health.alive())
        });
        if human_reviver {
            continue;
        }
        let closest = bots.iter()
            .filter(|(p, _, _, _, h, ..)| h.alive() && !state.horde.is_down(p.id) && !rescue.contains_key(&p.id))
            .map(|(p, t, ..)| (p.id, t.translation.distance_squared(at)))
            .filter(|(_, distance)| *distance < 40.0 * 40.0)
            .min_by(|(a_id, a), (b_id, b)| a.total_cmp(b).then(a_id.cmp(b_id)));
        if let Some((bot, _)) = closest {
            rescue.insert(bot, at);
        }
    }
    let round = state.horde.round;
    // Teammates who are busy (cranking, boarding up, reviving, at a bench): worth covering.
    let layout_ref = map.horde.as_deref();
    let busy: Vec<Vec3> = people
        .iter()
        .filter(|(p, _, h)| h.alive() && !state.horde.is_down(p.id))
        .filter(|(p, t, _)| {
            horde.holding(p.id)
                || layout_ref.is_some_and(|l| {
                    l.bench.iter().chain(l.mod_bench.iter()).chain(l.forge.iter()).chain(l.power.iter()).any(|m| m.pos.xz().distance(t.translation.xz()) < 1.8 && (m.pos.y - t.translation.y).abs() < 1.6)
                })
        })
        .map(|(_, t, _)| t.translation)
        .collect();
    // Each bot keeps its own spot round whoever it is with, so they spread out.
    let mut squad: Vec<u8> = bots.iter().map(|(p, ..)| p.id).collect();
    squad.sort_unstable();
    // One bot (the closest) cranks the generator, unless a person already is.
    let cranker = layout_ref.and_then(|layout| {
        let power = layout.power.as_ref().filter(|_| !state.horde.power)?;
        if layout.open_zones(state.horde.doors) & (1 << power.zone) == 0 {
            return None;
        }
        let human_on_it = people.iter().any(|(p, t, h)| h.alive() && !state.horde.is_down(p.id) && t.translation.xz().distance(power.pos.xz()) < 2.0);
        if human_on_it {
            return None;
        }
        bots.iter()
            .filter(|(p, _, _, _, h, ..)| h.alive() && !state.horde.is_down(p.id) && !rescue.contains_key(&p.id))
            .map(|(p, t, ..)| (p.id, t.translation.distance(power.pos)))
            .filter(|(_, d)| *d < 60.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    });
    // What the bots have already set off to do this frame (so two never chase one relay).
    let mut claimed: Vec<Interact> = Vec::new();
    for (player, transform, mut input, mut arsenal, health, mut brain, stunned) in &mut bots {
        if !health.alive() {
            input.buttons = 0;
            input.movement = Vec2::ZERO;
            brain.look = Default::default();
            brain.recoil = Default::default();
            brain.path.clear();
            brain.unreachable = None;
            continue;
        }
        let me = transform.translation;
        let down = state.horde.is_down(player.id);
        input.lean = 0;
        input.cover = 0;
        input.light = state.daylight < 0.5;
        input.stance = if down { stance::PRONE } else { stance::STAND };
        input.interact = false;
        input.reload_mode = ReloadMode::OnTrigger;
        if let Some(mut stun) = stunned
            && stun.0 > 0.0
        {
            stun.0 -= dt;
            input.buttons = 0;
            input.movement = Vec2::ZERO;
            brain.look = Default::default();
            brain.recoil = Default::default();
            continue;
        }
        let kick = brain.recoil.step(
            arsenal.shots, arsenal.current,
            || content.weapons.get(arsenal.current as usize).zip(arsenal.state())
                .map(|(gun, parts)| (gun.class, oz_core::arsenal::resolve(gun, parts, &content.attachments).recoil)),
            input.stance, input.held(buttons::AIM), dt, (Vec2::ZERO, 0.0),
        );
        input.yaw -= kick.x;
        input.pitch = (input.pitch - kick.y).clamp(-1.45, 1.45);
        let mut held = 0u8;
        // How good a gun is to a bot: its class, and better again reforged.
        let tier = |w: usize| content.weapons.get(w).map_or(0.0, |d| crate::bots::gun_value(d.class)) + if is_upgraded(&content, w) { 1.5 } else { 0.0 };
        let loaded = |arsenal: &Arsenal, w: usize| content.weapons.get(w).is_some_and(|d| d.infinite_reserve || arsenal.weapons[w].ammo > 0 || arsenal.weapons[w].reserve > 0);
        let best_owned = (0..arsenal.weapons.len()).filter(|i| arsenal.owns(*i)).map(tier).fold(0.0f32, f32::max);
        // Bots buy their guns and ammo off the walls with their points (below). Only a
        // bot that has fallen well behind the rounds is handed something to keep up.
        let wanted = match round {
            0..=4 => gun::PISTOL,
            5..=7 => gun::SMG,
            8..=11 => gun::CARBINE,
            12..=16 => gun::MINIGUN,
            _ => upgraded(&content, gun::CARBINE).unwrap_or(gun::CARBINE),
        };
        if !down && wanted < arsenal.weapons.len() && tier(wanted) > best_owned + 0.1 {
            for (i, weapon) in arsenal.weapons.iter_mut().enumerate() {
                if i != gun::PISTOL && tier(i) < tier(wanted) {
                    *weapon = WeaponState::fresh(&content.weapons[i]);
                }
            }
            grant_weapon(&mut arsenal, &content.weapons, wanted);
            arsenal.current = wanted as u8;
        }
        if !down {
            // The sidearm never runs dry (everything else is bought off the walls).
            if let (Some(w), Some(def)) = (arsenal.weapons.get_mut(gun::PISTOL), content.weapons.get(gun::PISTOL))
                && w.owned
                && w.reserve < def.mag
            {
                w.reserve = def.reserve.max(def.mag);
            }
            // The best gun carried that still has rounds in it.
            let pick = (0..arsenal.weapons.len()).filter(|i| arsenal.owns(*i) && loaded(&arsenal, *i)).max_by(|a, b| tier(*a).total_cmp(&tier(*b)));
            input.weapon = pick.map_or(arsenal.current, |i| i as u8);
        }
        brain.use_wait -= dt;

        let eye = me + Vec3::Y * input.eye();
        // A pack of husks bunched up a little way off: a grenade into the middle of them.
        brain.throw_wait -= dt;
        let throwable = content.gear.get(player.gear as usize).is_some_and(|g| crate::combat::throw(&g.kind, Vec3::NEG_Z).is_some());
        if brain.throw <= 0.0 && brain.throw_wait <= 0.0 && !down && player.gear_left > 0 && throwable {
            brain.throw_wait = 1.0;
            let crowd = marks
                .iter()
                .filter(|m| (7.0..18.0).contains(&m.at.distance(me)))
                .map(|m| {
                    let near: Vec<Vec3> = marks.iter().map(|o| o.at).filter(|o| o.distance(m.at) < 3.5).collect();
                    (near.len(), near.iter().copied().sum::<Vec3>() / near.len() as f32)
                })
                .filter(|(count, _)| *count >= 4)
                .max_by_key(|(count, _)| *count)
                .map(|(_, centre)| centre)
                .filter(|centre| {
                    clear(eye, *centre + Vec3::Y)
                        // Not with a teammate in the middle of them.
                        && !people.iter().any(|(_, t, h)| h.alive() && t.translation.distance(*centre) < 5.0)
                });
            if let Some(centre) = crowd {
                brain.throw = 0.6;
                brain.throw_at = centre;
                brain.throw_wait = rng.0.range(9.0, 14.0);
            }
        }
        if brain.throw > 0.0 {
            brain.throw -= dt;
            let to = brain.throw_at - eye;
            let yaw = f32::atan2(-to.x, -to.z);
            let pitch = crate::bots::lob_pitch(to.xz().length()) + ((to.y / to.length().max(1e-3)).asin() * 0.5).clamp(-0.3, 0.3);
            brain.look.steer(&mut input, yaw, pitch, 9.0, dt);
            // Held while it cooks; let go to throw.
            if brain.throw > 0.05 {
                held |= buttons::GEAR;
            }
        }
        // Shoot the husk that matters most in sight: the nearest, but sooner one about to
        // pounce or whipped into a frenzy, and later one reeling blind from a flash.
        // Only ones it really has a line to: through a wall, a cliff or a door nobody has
        // opened, a husk is somebody else's problem until it comes round.
        let reach = match content.weapons.get(input.weapon as usize).map(|d| d.class) {
            Some(GunClass::Shotgun) => 16.0,
            Some(GunClass::Rifle | GunClass::Sniper | GunClass::Lmg) => 40.0,
            _ => 30.0,
        };
        let mut candidates: Vec<(f32, f32, &Mark)> = marks
            .iter()
            .map(|m| {
                let aim = m.body[1].0;
                let d = aim.distance(eye);
                let urgency = if m.pose & (pose::COIL | pose::LEAP | pose::FRENZY) != 0 { -4.0 } else { 0.0 } + if m.pose & pose::DAZED != 0 && d > 3.0 { 10.0 } else { 0.0 };
                // Watching someone's back: whatever is closing on a busy or downed teammate first.
                let guarding = busy.iter().chain(downed.iter().map(|(_, at)| at)).any(|b| b.distance(aim) < 7.0);
                let urgency = urgency + if guarding { -6.0 } else { 0.0 } + if brain.mark == Some(m.entity) { -3.0 } else { 0.0 };
                (d + urgency, d, m)
            })
            .filter(|(_, d, _)| *d < reach)
            .collect();
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The head when there is time to take it (it pays, and later husks take a lot of
        // chest shots), else the middle of the body - or whichever of the two is in the open.
        let calm = candidates.first().is_none_or(|c| c.1 > 4.0) && candidates.iter().filter(|c| c.1 < 9.0).count() < 3;
        let target = if brain.throw > 0.0 { None } else {
            candidates.iter().take(16).find_map(|(_, d, m)| {
                let (head, body) = (m.body[2].0, m.body[1].0);
                let order = if calm && *d < 18.0 && m.pose & (pose::LEAP | pose::CRAWL) == 0 { [head, body] } else { [body, head] };
                order.into_iter().find(|p| clear(eye, *p)).map(|p| (m.entity, p))
            })
        };
        brain.mark = target.map(|(entity, _)| entity);
        let target = target.map(|(_, aim)| aim);
        if let Some(aim) = target {
            let wobble = Vec2::new(rng.0.range(-1.0, 1.0), rng.0.range(-1.0, 1.0)) * 0.03;
            let drift = (wobble - brain.aim) * (dt * 2.0).min(1.0);
            brain.aim += drift;
            let to = aim - eye;
            let distance = to.length().max(1e-3);
            let dir = to / distance;
            let yaw = f32::atan2(-dir.x, -dir.z) + brain.aim.x;
            let pitch = dir.y.clamp(-1.0, 1.0).asin() + brain.aim.y;
            let error = brain.look.steer(&mut input, yaw, pitch, 7.0, dt).abs();
            // On target: within a body's width of it, however far off it is, and with nothing
            // in front of the muzzle on the way (a window frame the gun is still swinging past).
            let slack = (0.45 / distance).clamp(0.03, 0.12);
            let on = error.x < slack && error.y < slack
                && crate::weapons::obstruction(&map, &statics, &solids, crate::player::shot_origin(&statics, me, &input), input.aim_dir(), distance) >= distance - 0.4;
            let auto = content.weapons.get(input.weapon as usize).is_some_and(|d| d.auto());
            if distance > 12.0 && !enemies.iter().any(|(p, _)| p.distance(me) < 6.0) {
                held |= buttons::AIM;
            }
            brain.pulse = !brain.pulse;
            if on && (auto || brain.pulse) {
                held |= buttons::FIRE;
            }
        }
        if let Some(w) = arsenal.state()
            && (w.ammo == 0
                // A lull: top the magazine up now rather than in the next wave's face.
                || (target.is_none() && content.weapons.get(arsenal.current as usize).is_some_and(|d| w.ammo * 5 < d.mag * 3)
                    && !enemies.iter().any(|(p, _)| p.distance(me) < 10.0)))
        {
            held |= buttons::RELOAD;
        }

        // Where to go: a downed teammate, else the leader.
        let mut wish = Vec2::ZERO;
        if !down {
            let patient = rescue.get(&player.id).copied();
            let threat = enemies.iter().any(|(p, _)| p.distance(me) < 2.5);
            let avoid = brain.unreachable.filter(|(_, until)| *until > now).map(|(at, _)| at);
            let available = |at: Vec3| avoid.is_none_or(|blocked| at.distance_squared(blocked) > 2.25);
            // Boards down on a window close to the squad, and nothing to shoot: fix them.
            let resting = state.horde.rest > 0.0;
            let reach = if resting { 22.0 } else { 9.0 };
            let repair = map.horde.as_deref().filter(|_| target.is_none() && !threat).and_then(|layout| {
                let open = layout.open_zones(state.horde.doors);
                layout
                    .windows
                    .iter()
                    .enumerate()
                    .filter(|(i, w)| open & (1 << w.zone) != 0 && state.horde.planks.get(*i).is_some_and(|p| *p < PLANKS))
                    .map(|(_, w)| w.inside)
                    // Between rounds there is time to go further for it.
                    .filter(|at| available(*at) && at.distance(me) < reach && leader.is_none_or(|l| l.distance(*at) < reach + 3.0))
                    .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)))
            });
            // Points to spend and nothing in its face: a better gun off the wall, or ammo for
            // the one it has running low - at a wall buy near the squad.
            let points = state.horde.survivor(player.id).map_or(0, |s| s.points);
            let calm = target.is_none() || !enemies.iter().any(|(p, _)| p.distance(me) < 8.0);
            let shop = map.horde.as_deref().filter(|_| calm && !threat).and_then(|layout| {
                let open = layout.open_zones(state.horde.doors);
                layout
                    .buys
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| open & (1 << b.zone) != 0)
                    .filter_map(|(i, b)| {
                        let w = b.weapon as usize;
                        let up = upgraded(&content, w).filter(|u| arsenal.owns(*u));
                        let value = match up.or(arsenal.owns(w).then_some(w)) {
                            Some(owned) => {
                                let def = content.weapons.get(owned)?;
                                let price = if up.is_some() { UPGRADED_AMMO } else { b.price / 2 };
                                (arsenal.weapons[owned].reserve < def.mag * 2 && points >= price).then_some(3.0)?
                            }
                            None => (points >= b.price && tier(w) > best_owned + 0.3).then(|| tier(w) - best_owned + 1.0)?,
                        };
                        let n = Vec3::new(b.normal.x, 0.0, b.normal.y);
                        let anchor = Vec3::new(b.pos.x, b.pos.y - 1.2, b.pos.z) + n * 0.6;
                        let d = anchor.distance(me);
                        (available(anchor) && d < 35.0 && leader.is_none_or(|l| l.distance(anchor) < 30.0)).then_some((i, anchor, n, value - d / 20.0))
                    })
                    .max_by(|a, b| a.3.total_cmp(&b.3))
            });
            // Points to spare once the guns are seen to: a perk, at a machine in an open room
            // (most need the power on). Keeps enough back for ammo.
            let survivor = state.horde.survivor(player.id);
            let perk_stop = map.horde.as_deref().filter(|_| calm && !threat && shop.is_none()).and_then(|layout| {
                let s = survivor?;
                if s.perks.count_ones() >= s.perk_room() {
                    return None;
                }
                let open = layout.open_zones(state.horde.doors);
                layout
                    .perks
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| open & (1 << m.zone) != 0 && !s.has(m.kind) && (state.horde.power || m.kind == perk::PATCH_UP))
                    .filter(|(_, m)| s.points >= perk::PRICES[m.kind as usize] + 1000)
                    .filter(|(_, m)| available(m.pos) && m.pos.distance(me) < 40.0 && leader.is_none_or(|l| l.distance(m.pos) < 30.0))
                    .min_by(|a, b| a.1.pos.distance(me).total_cmp(&b.1.pos.distance(me)))
                    .map(|(i, m)| (i, m.pos, m.facing))
            });
            // Jobs round the map: the generator, relays, parts, grates, the reforge and the
            // gun bench - and, between rounds, a door into more of the map.
            let points_now = survivor.map_or(0, |s| s.points);
            let far = if resting { 45.0 } else { 25.0 };
            let near_squad = |at: Vec3| available(at) && at.distance(me) < far + 10.0 && leader.is_none_or(|l| l.distance(at) < far);
            let machine = |m: &oz_core::worldgen::HordeMachine, want: Interact| Errand { at: m.pos, face: m.facing, want, hold: false, weapon: None, enhance: None };
            let errand = map.horde.as_deref().filter(|_| patient.is_none() && calm && !threat && shop.is_none() && perk_stop.is_none()).and_then(|layout| {
                let open = layout.open_zones(state.horde.doors);
                let zone_open = |z: u8| open & (1 << z) != 0;
                let free = |want: &Interact| !claimed.contains(want);
                // The reforge has our gun ready: fetch it.
                if let Some(forge) = layout.forge.as_ref()
                    && state.horde.forge_phase == forge_phase::OFFER
                    && state.horde.forge_for == player.id
                {
                    return Some(machine(forge, Interact::ForgeTake));
                }
                if cranker == Some(player.id)
                    && let Some(power) = layout.power.as_ref()
                {
                    return Some(Errand { hold: true, ..machine(power, Interact::Power) });
                }
                let nearest = |items: Vec<Errand>| items.into_iter().filter(|e| near_squad(e.at) && free(&e.want)).min_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me)));
                // Parts of the wonder weapon and relays: free, so always worth a detour.
                let parts = layout.parts.iter().enumerate().filter(|(i, p)| zone_open(p.zone) && state.horde.parts & (1 << i) == 0).map(|(i, p)| machine(p, Interact::Part(i))).collect();
                if let Some(e) = nearest(parts) {
                    return Some(e);
                }
                let relays = layout.relays.iter().enumerate().filter(|(i, r)| zone_open(r.zone) && !state.horde.relay_on(*i)).map(|(i, r)| machine(r, Interact::Relay(i))).collect();
                if let Some(e) = nearest(relays) {
                    return Some(e);
                }
                // A pack of husks crossing an arc grate that is ready: throw the switch.
                if state.horde.power && points_now >= TRAP_PRICE + 1500 {
                    let traps = layout.traps.iter().enumerate()
                        .filter(|(i, t)| zone_open(t.zone) && state.horde.trap(*i) == (false, 0.0) && enemies.iter().filter(|(p, _)| t.covers(p.xz())).count() >= 3)
                        .map(|(i, t)| machine(&t.panel, Interact::Trap(i)))
                        .filter(|e| e.at.distance(me) < 15.0)
                        .collect();
                    if let Some(e) = nearest(traps) {
                        return Some(e);
                    }
                }
                // Every part found: build the wonder weapon.
                if let Some(altar) = layout.altar.as_ref()
                    && content.wonder.is_some()
                    && zone_open(altar.zone)
                    && state.horde.parts.count_ones() as usize >= layout.parts.len()
                    && !owns_wonder(&content, &arsenal)
                    && points_now >= WONDER_PRICE + 800
                    && near_squad(altar.pos)
                {
                    return Some(machine(altar, Interact::Wonder));
                }
                // The guns it carries, best first: one into the reforge, or a level at the bench.
                let mut carried: Vec<usize> = (0..arsenal.weapons.len()).filter(|i| arsenal.owns(*i) && *i != gun::PISTOL).collect();
                carried.sort_by(|a, b| tier(*b).total_cmp(&tier(*a)));
                if let Some(forge) = layout.forge.as_ref()
                    && state.horde.power
                    && state.horde.forge_phase == forge_phase::IDLE
                    && zone_open(forge.zone)
                    && points_now >= FORGE_PRICE + 1500
                    && near_squad(forge.pos)
                    && let Some(&w) = carried.iter().find(|w| upgraded(&content, **w).is_some() && tier(**w) >= tier(gun::SMG))
                {
                    return Some(Errand { weapon: Some(w as u8), ..machine(forge, Interact::Forge) });
                }
                if let Some(bench) = layout.bench.as_ref()
                    && zone_open(bench.zone)
                    && near_squad(bench.pos)
                    && let Some(&w) = carried.first()
                {
                    use oz_core::weapon_progression::UpgradeTrack as Track;
                    let level = arsenal.weapons[w].progression.unwrap_or_default();
                    // Damage first, then how fast it fires and how much it holds.
                    let pick = [Track::Firepower, Track::Cadence, Track::Capacity, Track::Reload]
                        .into_iter()
                        .filter_map(|t| level.quote(t, 1).map(|q| (t, q.cost + level.level(t) * 150)))
                        .min_by_key(|(_, weighed)| *weighed);
                    if let Some((track, _)) = pick
                        && level.quote(track, 1).is_some_and(|q| points_now >= q.cost + if resting { 1500 } else { 3000 })
                    {
                        return Some(Errand { weapon: Some(w as u8), enhance: Some(track), ..machine(bench, Interact::Bench) });
                    }
                }
                // Between rounds, with plenty to spare: open up a door from where the squad is.
                if resting && brain.door_round != round {
                    let doors = layout.doors.iter().enumerate()
                        .filter(|(i, d)| !state.horde.door_open(*i) && zone_open(d.zones.0) != zone_open(d.zones.1) && points_now >= d.price + 2500)
                        .filter_map(|(i, d)| {
                            let c = d.aabb.center;
                            let normal = d.normal();
                            // Stand on the open side, facing the door.
                            [normal, -normal].into_iter().find_map(|n| {
                                let stand = c.xz() + n * 1.3;
                                layout.zone_at(stand).filter(|z| zone_open(*z)).map(|_| Errand { at: Vec3::new(stand.x, me.y, stand.y), face: n, want: Interact::Door(i), hold: false, weapon: None, enhance: None })
                            })
                        })
                        .collect();
                    if let Some(e) = nearest(doors) {
                        return Some(e);
                    }
                }
                None
            });
            if let Some(e) = errand {
                claimed.push(e.want);
            }
            // Who to stay with: a teammate busy at something (cover them), else the leader.
            let slot = squad.iter().position(|id| *id == player.id).unwrap_or(0);
            let spot = |centre: Vec3, radius: f32| {
                let angle = slot as f32 * std::f32::consts::TAU / squad.len().max(1) as f32 + 0.7;
                let at = centre + Vec3::new(angle.cos(), 0.0, angle.sin()) * radius;
                if nav.nav.walkable(at) && nav.nav.line_clear(centre, at) { at } else { centre }
            };
            let guard = busy.iter().copied().filter(|b| b.distance(me) < 30.0).min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
            if errand.is_none() {
                brain.fumble = 0.0;
            }
            let goal = match (patient, leader) {
                (Some(at), _) if available(at) => {
                    if at.distance(me) < 1.6 && !threat {
                        horde.hold(player.id);
                        None
                    } else {
                        Some((at, 0.8))
                    }
                }
                // A power-up on the floor will not wait: run for it.
                _ if fetch.get(&player.id).is_some_and(|at| available(*at) && !threat) => {
                    fetch.get(&player.id).map(|at| (*at, 0.2))
                }
                _ if shop.is_some() => {
                    let (i, anchor, n, _) = shop.unwrap_or((0, me, Vec3::Z, 0.0));
                    if anchor.xz().distance(me.xz()) < 0.9 {
                        // Face the wall and buy.
                        input.yaw = f32::atan2(n.x, n.z);
                        input.pitch = 0.0;
                        let look = Vec3::new(-input.yaw.sin(), 0.0, -input.yaw.cos());
                        let at_it = map.horde.as_deref().and_then(|layout| interaction(layout, &state.horde, player.id, me, look, &downed));
                        if at_it == Some(Interact::WallBuy(i)) && brain.use_wait <= 0.0 {
                            brain.use_wait = 1.0;
                            orders.write(CommandEvent { player: player.id, command: PlayerCommand::Mode(act::USE) });
                        }
                        None
                    } else {
                        Some((anchor, 0.3))
                    }
                }
                _ if perk_stop.is_some() => {
                    let (i, at, facing) = perk_stop.unwrap_or((0, me, Vec2::Y));
                    if at.xz().distance(me.xz()) < 0.8 {
                        // Face the machine (it faces us) and buy.
                        input.yaw = f32::atan2(facing.x, facing.y);
                        input.pitch = 0.0;
                        let look = Vec3::new(-input.yaw.sin(), 0.0, -input.yaw.cos());
                        let at_it = map.horde.as_deref().and_then(|layout| interaction(layout, &state.horde, player.id, me, look, &downed));
                        if at_it == Some(Interact::Perk(i)) && brain.use_wait <= 0.0 {
                            brain.use_wait = 1.0;
                            orders.write(CommandEvent { player: player.id, command: PlayerCommand::Mode(act::USE) });
                        } else if brain.use_wait <= -3.0 {
                            // Could not get at it from here: leave it a while.
                            brain.unreachable = Some((at, now + 20.0));
                            brain.use_wait = 0.0;
                        }
                        None
                    } else {
                        Some((at, 0.3))
                    }
                }
                _ if errand.is_some() => {
                    let e = errand.unwrap_or(Errand { at: me, face: Vec2::Y, want: Interact::Crate, hold: false, weapon: None, enhance: None });
                    if let Some(w) = e.weapon {
                        input.weapon = w;
                    }
                    if e.at.xz().distance(me.xz()) < 0.8 && (e.at.y - me.y).abs() < 1.4 {
                        // Face it (a machine faces whoever uses it) and use it.
                        input.yaw = f32::atan2(e.face.x, e.face.y);
                        input.pitch = 0.0;
                        let look = Vec3::new(-input.yaw.sin(), 0.0, -input.yaw.cos());
                        let at_it = map.horde.as_deref().and_then(|layout| interaction(layout, &state.horde, player.id, me, look, &downed));
                        let in_hand = e.weapon.is_none_or(|w| arsenal.current == w);
                        if at_it == Some(e.want) && in_hand {
                            brain.fumble = 0.0;
                            if e.hold {
                                horde.hold(player.id);
                            } else if brain.use_wait <= 0.0 {
                                brain.use_wait = 0.8;
                                let command = match e.enhance {
                                    Some(track) => PlayerCommand::EnhanceWeapon { weapon: arsenal.current, track, count: 1 },
                                    None => PlayerCommand::Mode(act::USE),
                                };
                                if matches!(e.want, Interact::Door(_)) {
                                    brain.door_round = round;
                                }
                                orders.write(CommandEvent { player: player.id, command });
                            }
                        } else {
                            brain.fumble += dt;
                            if brain.fumble > 3.0 {
                                // Could not get at it from here: leave it a while.
                                brain.unreachable = Some((e.at, now + 20.0));
                                brain.fumble = 0.0;
                            }
                        }
                        None
                    } else {
                        Some((e.at, 0.3))
                    }
                }
                _ if repair.is_some() => {
                    let at = repair.unwrap_or(me);
                    if at.distance(me) < 1.3 {
                        horde.hold(player.id);
                        None
                    } else {
                        Some((at, 0.5))
                    }
                }
                // Someone busy close by: stand guard beside them, facing out.
                _ if guard.is_some() => {
                    let at = guard.unwrap_or(me);
                    Some((spot(at, 2.4), 0.9))
                }
                // With the leader: each at its own spot round them, never in a heap.
                (_, Some(at)) if available(at) => {
                    let post = spot(at, 2.8);
                    Some((post, if post == at { 3.5 } else { 1.2 }))
                }
                _ if target.is_none() => {
                    // When the squad has no human to follow, investigate a husk's
                    // approach and hold inside the room where it will emerge.
                    map.horde.as_deref().and_then(|layout| {
                        let open = layout.open_zones(state.horde.doors);
                        let approach = enemies.iter().min_by(|a, b| a.0.distance_squared(me).total_cmp(&b.0.distance_squared(me)))?.0;
                        layout.windows.iter().filter(|window| open & (1 << window.zone) != 0)
                            .map(|window| window.inside - Vec3::new(window.out.x, 0.0, window.out.y) * 2.0)
                            .filter(|at| available(*at) && nav.nav.walkable(*at))
                            .min_by(|a, b| a.distance_squared(approach).total_cmp(&b.distance_squared(approach)))
                            .map(|post| (post, 2.0))
                    })
                }
                _ => None,
            };
            if let Some((goal, stop)) = goal
                && goal.distance(me) > stop
            {
                brain.repath -= dt;
                if brain.repath <= 0.0 || brain.goal.distance_squared(goal) > 3.0 * 3.0 {
                    brain.repath = 1.0;
                    brain.goal = goal;
                    brain.path = nav.path(me, goal).unwrap_or_else(|| {
                        brain.unreachable = Some((goal, now + 3.0));
                        Vec::new()
                    }).into();
                }
                while brain.path.front().is_some_and(|p| p.xz().distance_squared(me.xz()) < 0.6 * 0.6) {
                    brain.path.pop_front();
                }
                if let Some(next) = brain.path.front().copied().or_else(|| nav.nav.line_clear(me, goal).then_some(goal)) {
                    wish = (next - me).xz().normalize_or_zero();
                }
            }
            // Nothing to shoot and a way to go: run. (Bots used to amble after a sprinting squad.)
            let ahead = brain.path.back().copied().unwrap_or(brain.goal);
            if target.is_none() && brain.throw <= 0.0 && held & buttons::RELOAD == 0 && wish != Vec2::ZERO && ahead.distance(me) > 4.0 {
                held |= buttons::SPRINT;
            }
            // Getting nowhere: hop whatever it is caught on, then step round it, then back off
            // and find another way.
            let moved = me.xz().distance(brain.last.xz()) / dt.max(1e-4);
            brain.last = me;
            if wish != Vec2::ZERO && moved < 0.6 {
                let before = brain.stuck;
                brain.stuck += dt;
                if before <= 0.5 && brain.stuck > 0.5 {
                    brain.side = if brain.side > 0.0 { -1.0 } else { 1.0 };
                    brain.repath = 0.0;
                }
                if (0.5..crate::bots::UNSTICK_SIDESTEP).contains(&brain.stuck) {
                    held |= buttons::JUMP;
                }
                if brain.stuck > crate::bots::UNSTICK_GIVE_UP {
                    brain.unreachable = Some((brain.goal, now + 6.0));
                    brain.path.clear();
                    brain.stuck = 0.0;
                }
            } else {
                brain.stuck = (brain.stuck - dt * 1.5).max(0.0);
            }
            let step = crate::bots::unstick(wish, brain.stuck, brain.side);
            if step != wish {
                wish = step;
                held &= !buttons::SPRINT;
            }
            // Back away while firing. Change sides when a wall or another husk cuts off the retreat.
            // Several closing in: start giving ground sooner.
            let pack = enemies.iter().filter(|(p, _)| p.distance(me) < 8.0).count();
            // Badly hurt: more room still, until it has mended.
            let keep = if pack >= 3 { 6.5 } else { 4.5 } + if health.fraction() < 0.45 { 2.5 } else { 0.0 };
            if let Some((p, _)) = enemies.iter().filter(|(p, _)| p.distance(me) < keep).min_by(|a, b| a.0.distance(me).total_cmp(&b.0.distance(me))) {
                let away = (me - *p).xz().normalize_or(Vec2::X);
                let urgency = if p.distance(me) < 2.2 { 1.5 } else { 0.8 };
                let side = if player.id % 2 == 0 { 0.4 } else { -0.4 };
                let escape = (wish + away * urgency).normalize_or(away);
                wish = [escape + away.perp() * side, escape - away.perp() * side, away.perp() * side.signum(), away.perp() * -side.signum()]
                    .into_iter()
                    .map(Vec2::normalize_or_zero)
                    .find(|step| {
                        let next = me + Vec3::new(step.x, 0.0, step.y) * 1.4;
                        nav.nav.line_clear(me, next) && enemies.iter().all(|(enemy, _)| enemy.distance_squared(next) > 1.3 * 1.3)
                    }).unwrap_or(escape);
            }
            if target.is_none() && wish.length() > 0.1 {
                brain.look.steer(&mut input, f32::atan2(-wish.x, -wish.y), 0.0, 6.0, dt);
            }
        }
        let local = Quat::from_rotation_y(-input.yaw) * Vec3::new(wish.x, 0.0, wish.y);
        input.movement = Vec2::new(local.x, -local.z).clamp_length_max(1.0);
        input.buttons = held;
    }
}
