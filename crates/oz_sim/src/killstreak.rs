//! Killstreaks (versus modes).
//!
//! Each class picks up to three of these; kills without dying earn them:
//!
//! | Kills | Reward | What it does |
//! |------:|--------|--------------|
//! | 3 | Smoke screen | a wall of smoke across the spot you mark |
//! | 3 | Recon UAV | 30 s of every enemy showing on your team's radar |
//! | 4 | Supply drop | your whole team healed and rearmed, gear included |
//! | 4 | Mortar team | six quick shells on one spot |
//! | 4 | Counter UAV | the enemy's radar shows nothing for 30 s |
//! | 5 | Airstrike | a jet drops a line of bombs where you are aiming |
//! | 7 | Attack drone | launches a guided missile, then shoots enemies it can see |
//! | 5 | Drone strike | a kamikaze drone dives on the enemy nearest where you aim |
//! | 6 | Heavy armor | a 150-point plate shield on you |
//! | 6 | Sentry gun | a turret set down in front of you that guards the spot for 45 s |
//! | 7 | Napalm strike | a line of fire that burns for 12 s |
//! | 8 | EMP | the enemy team's radar and minimap go dark for 20 s; their aircraft and sentries drop |
//! | 9 | Artillery barrage | shells rain down around where you aim for several seconds |
//! | 9 | Stealth bomber | a long line of 14 bombs, and the enemy is not warned |
//! | 10 | Attack helicopter | circles where you mark for 35 s, shooting what it sees |
//! | 10 | Advanced UAV | 40 s of every enemy on your radar - Ghosts too - from too high for most guns |
//! | 11 | Drone swarm | six kamikaze drones, each after a different enemy |
//! | 20 | Tactical nuke | ten seconds later every enemy is gone |
//!
//! The Hardline perk takes one kill off every streak.
//!
//! Earned rewards go on a stack of at most three; calling one in (a key /
//! button that sends [`PlayerCommand::UseStreak`]) uses the newest first.
//! Streaks reset on death; earned rewards wait until used. Reward kills count
//! on the scoreboard and do not earn replacements.

use crate::{
    combat::{Impact, Projectile, SmokeCloud, smoke_between, spawn_projectile},
    net::NetIds,
    player::{Arsenal, Health, Player, PlayerInput, buttons, damage_with_reward_credit, eye_point},
    session::{Content, Map, MatchEntity, Statics},
    sim_dt,
    state::{CommandEvent, FxEvent, MatchState, Phase, PlayerCommand, Rules},
};
use bevy::prelude::*;
use oz_core::{content::ShotLook, synth::{Sfx, Voice}};

/// Reward ids (0 = none).
pub mod reward {
    pub const UAV: u8 = 1;
    pub const SUPPLY: u8 = 2;
    pub const AIRSTRIKE: u8 = 3;
    pub const DRONE: u8 = 4;
    pub const ARTILLERY: u8 = 5;
    pub const DRONE_STRIKE: u8 = 6;
    pub const SENTRY: u8 = 7;
    pub const EMP: u8 = 8;
    pub const ADVANCED_UAV: u8 = 9;
    pub const SMOKE: u8 = 10;
    pub const MORTAR: u8 = 11;
    pub const COUNTER_UAV: u8 = 12;
    pub const ARMOR: u8 = 13;
    pub const NAPALM: u8 = 14;
    pub const STEALTH: u8 = 15;
    pub const HELICOPTER: u8 = 16;
    pub const SWARM: u8 = 17;
    pub const NUKE: u8 = 18;
}

pub struct StreakDef {
    pub kills: u16,
    pub id: u8,
    pub name: &'static str,
    pub blurb: &'static str,
}

/// Every reward, cheapest first.
pub const STREAKS: [StreakDef; 18] = [
    StreakDef { kills: 3, id: reward::UAV, name: "RECON UAV", blurb: "Every enemy shows on your team's radar for 30 seconds (Ghosts excepted)" },
    StreakDef { kills: 3, id: reward::SMOKE, name: "SMOKE SCREEN", blurb: "A 32-metre wall of smoke across the spot you mark, for 16 seconds" },
    StreakDef { kills: 4, id: reward::SUPPLY, name: "SUPPLY DROP", blurb: "Heals and rearms your whole team, gear included" },
    StreakDef { kills: 4, id: reward::MORTAR, name: "MORTAR TEAM", blurb: "Six quick shells on one spot" },
    StreakDef { kills: 4, id: reward::COUNTER_UAV, name: "COUNTER UAV", blurb: "The enemy's radar shows nothing but static for 30 seconds" },
    StreakDef { kills: 5, id: reward::AIRSTRIKE, name: "AIRSTRIKE", blurb: "A jet drops a line of bombs where you aim" },
    StreakDef { kills: 5, id: reward::DRONE_STRIKE, name: "DRONE STRIKE", blurb: "A kamikaze drone dives on the enemy nearest where you aim" },
    StreakDef { kills: 6, id: reward::SENTRY, name: "SENTRY GUN", blurb: "A turret in front of you guards the spot for 45 seconds" },
    StreakDef { kills: 6, id: reward::ARMOR, name: "HEAVY ARMOR", blurb: "A 150-point plate shield on you. It does not grow back." },
    StreakDef { kills: 7, id: reward::NAPALM, name: "NAPALM STRIKE", blurb: "A jet lays a line of fire that burns for 12 seconds" },
    StreakDef { kills: 7, id: reward::DRONE, name: "ATTACK DRONE", blurb: "Hold Aim to guide its missile. The drone then covers you for 30 seconds." },
    StreakDef { kills: 8, id: reward::EMP, name: "EMP", blurb: "Enemy radar and minimap go dark for 20 seconds; their aircraft and sentries drop" },
    StreakDef { kills: 9, id: reward::ARTILLERY, name: "ARTILLERY BARRAGE", blurb: "Shells rain down around where you aim" },
    StreakDef { kills: 9, id: reward::STEALTH, name: "STEALTH BOMBER", blurb: "A long line of 14 bombs. The enemy gets no warning." },
    StreakDef { kills: 10, id: reward::ADVANCED_UAV, name: "ADVANCED UAV", blurb: "40 seconds of every enemy on radar - Ghosts too - flying too high for most guns" },
    StreakDef { kills: 10, id: reward::HELICOPTER, name: "ATTACK HELICOPTER", blurb: "Circles the spot you mark for 35 seconds and shoots every enemy it sees" },
    StreakDef { kills: 11, id: reward::SWARM, name: "DRONE SWARM", blurb: "Six kamikaze drones, each after a different enemy" },
    StreakDef { kills: 20, id: reward::NUKE, name: "TACTICAL NUKE", blurb: "Ten seconds later, every enemy on the map is gone" },
];

/// What a strike from the sky brings, and how it comes down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    Bombs,
    /// Artillery: shells scattered around the mark over several seconds.
    Shells,
    /// A mortar's quick, close group.
    Mortar,
    Napalm,
    /// The stealth bomber's long line.
    Carpet,
    /// Smoke canisters in a line.
    Smoke,
}

impl Load {
    /// Flown in by a jet that drops them in a line (otherwise fired from out of sight).
    pub fn flown(self) -> bool {
        matches!(self, Load::Bombs | Load::Napalm | Load::Carpet)
    }
    /// How many, seconds between them, and metres between them (or how far they scatter).
    fn plan(self) -> (u8, f32, f32) {
        match self {
            Load::Bombs => (BOMBS, 0.12, BOMB_SPACING),
            Load::Shells => (SHELLS, 0.38, SHELL_SPREAD),
            Load::Mortar => (6, 0.32, 4.5),
            Load::Napalm => (6, 0.12, 5.4),
            Load::Carpet => (14, 0.09, 4.4),
            Load::Smoke => (5, 0.12, 6.4),
        }
    }
    fn radius(self) -> f32 {
        match self {
            Load::Bombs | Load::Shells | Load::Carpet => BOMB_RADIUS,
            Load::Mortar => 6.5,
            Load::Napalm => NAPALM_RADIUS,
            Load::Smoke => 5.5,
        }
    }
}

const NAPALM_RADIUS: f32 = 3.4;
pub const NAPALM_SECONDS: f32 = 12.0;
/// Health a second in the fire.
const NAPALM_DAMAGE: f32 = 34.0;
pub const JAM_SECONDS: f32 = 30.0;
/// On top of everyone's health.
pub const ARMOR_PLATES: f32 = 150.0;
pub const HELI_SECONDS: f32 = 35.0;
pub const HELI_HP: f32 = 620.0;
const HELI_HEIGHT: f32 = 26.0;
const HELI_ORBIT: f32 = 17.0;
const HELI_RANGE: f32 = 62.0;
const HELI_DAMAGE: f32 = 17.0;
const HELI_RATE: f32 = 0.24;
/// It flies off over its last seconds.
const HELI_LEAVES: f32 = 5.0;
pub const SWARM_SIZE: usize = 6;
pub const NUKE_SECONDS: f32 = 10.0;
/// The most circles [`target_footprints`] gives.
pub const MAX_FOOTPRINTS: usize = 14;

/// The nuke on its way.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Nuke {
    pub team: u8,
    pub by: u8,
    pub seconds: f32,
}

/// The three streaks a class carries when it does not choose.
pub const DEFAULT_STREAKS: [u8; 3] = [reward::UAV, reward::AIRSTRIKE, reward::DRONE];

/// How many rewards can wait to be used.
pub const STACK: usize = 3;

pub fn def(id: u8) -> Option<&'static StreakDef> {
    STREAKS.iter().find(|s| s.id == id)
}

pub fn name(id: u8) -> &'static str {
    def(id).map_or("REWARD", |s| s.name)
}

/// Kills in a row a streak takes; Hardline takes one off (never below two).
pub fn kills_needed(def: &StreakDef, hardline: bool) -> u16 {
    if hardline { def.kills.saturating_sub(1).max(2) } else { def.kills }
}

/// Does this player carry the Hardline perk?
pub fn hardline(content: &oz_core::content::Catalog, player: &Player) -> bool {
    matches!(crate::player::perk(content, player), Some(oz_core::content::PerkEffect::Hardline))
}

fn cycle_length(choices: &[u8; 3], hardline: bool) -> u16 {
    choices.iter().filter_map(|id| def(*id)).map(|reward| kills_needed(reward, hardline)).max().unwrap_or(1)
}

/// What a kill earns: every chosen streak that takes just this many.
pub fn earned_at(choices: &[u8; 3], progress: u16, hardline: bool) -> impl Iterator<Item = &'static StreakDef> {
    let step = progress.checked_sub(1).map_or(0, |p| p % cycle_length(choices, hardline) + 1);
    STREAKS.iter().filter(move |reward| step > 0 && choices.contains(&reward.id) && kills_needed(reward, hardline) == step)
}

pub fn next_reward(choices: &[u8; 3], progress: u16, hardline: bool) -> Option<(&'static StreakDef, u16)> {
    let steps = progress % cycle_length(choices, hardline);
    STREAKS.iter().find(|reward| choices.contains(&reward.id) && kills_needed(reward, hardline) > steps)
        .map(|reward| (reward, kills_needed(reward, hardline) - steps))
}

/// A class's chosen streaks, made valid: known ids, no repeats, at least one.
pub fn chosen(streaks: [u8; 3]) -> [u8; 3] {
    let mut out = [0u8; 3];
    let mut n = 0;
    for id in streaks {
        if def(id).is_some() && !out.contains(&id) {
            out[n] = id;
            n += 1;
        }
    }
    if n == 0 { DEFAULT_STREAKS } else { out }
}

/// The reward the next call-in will use: the newest one earned.
pub fn next(rewards: &[u8; STACK]) -> Option<&'static StreakDef> {
    rewards.iter().rev().find(|id| **id != 0).and_then(|id| def(*id))
}

/// Puts a freshly earned reward on top of the stack; a full stack drops its oldest.
pub fn push(rewards: &mut [u8; STACK], id: u8) {
    if let Some(slot) = rewards.iter().position(|r| *r == 0) {
        rewards[slot] = id;
    } else {
        rewards.rotate_left(1);
        rewards[STACK - 1] = id;
    }
}

/// Takes the newest reward off the stack.
pub fn pop(rewards: &mut [u8; STACK]) -> Option<u8> {
    let slot = rewards.iter().rposition(|r| *r != 0)?;
    Some(std::mem::take(&mut rewards[slot]))
}

/// Killstreak aircraft are real things in the sky: drawn, replicated, and shootable by the
/// other team. Destroying one ends the reward early (a downed jet drops nothing more, a
/// downed radar plane takes the UAV with it).
#[derive(Component, Clone, Copy, Debug)]
pub struct Aircraft {
    pub look: oz_core::content::ShotLook,
    pub hp: f32,
    pub team: u8,
    pub owner: u8,
    /// Hit sphere radius.
    pub radius: f32,
    /// Who hurt it last (for the shoot-down notice).
    pub hit_by: Option<u8>,
}

/// The recon UAV's radar plane, circling the town.
#[derive(Component, Clone, Copy, Debug)]
pub struct Recon {
    pub life: f32,
    pub angle: f32,
    /// The advanced UAV: flies higher, sees everyone (and shrugs off an EMP).
    pub advanced: bool,
    /// The counter UAV: shows its side nothing, but blinds the other's radar.
    pub jammer: bool,
}

/// A killstreak sentry gun: stands where it was set down and shoots enemies it can see.
#[derive(Component, Clone, Copy, Debug)]
pub struct Sentry {
    pub owner: u8,
    pub team: u8,
    pub life: f32,
    pub cooldown: f32,
}

/// A drone strike: steers its projectile onto `target` (a player id).
#[derive(Component, Clone, Copy, Debug)]
pub struct Homing {
    pub target: u8,
    pub speed: f32,
    /// Radians per second it can turn.
    pub turn: f32,
}

const JET_HP: f32 = 260.0;
const JET_SPEED: f32 = 48.0;
const JET_HEIGHT: f32 = 30.0;
const RECON_HP: f32 = 240.0;
const RECON_HEIGHT: f32 = 90.0;
const RECON_ORBIT: f32 = 55.0;
const DRONE_HP: f32 = 130.0;
/// Seconds a bomb takes to fall from the jet.
const BOMB_FALL: f32 = 1.1;

const SHELLS: u8 = 16;
const SHELL_SPREAD: f32 = 13.0;
pub const ARTILLERY_RADIUS: f32 = SHELL_SPREAD + BOMB_RADIUS;
const BARRAGE_DELAY: f32 = 3.0;
const UAV_SECONDS: f32 = 30.0;
const STRIKE_DELAY: f32 = 2.6;
const BOMBS: u8 = 7;
const BOMB_SPACING: f32 = 3.6;
const BOMB_DAMAGE: f32 = 170.0;
const BOMB_RADIUS: f32 = 9.0;
const DRONE_SECONDS: f32 = 30.0;
pub const SENTRY_SECONDS: f32 = 45.0;
const SENTRY_HP: f32 = 200.0;
pub const SENTRY_RANGE: f32 = 38.0;
const SENTRY_DAMAGE: f32 = 12.0;
const SENTRY_RATE: f32 = 0.3;
/// The sentry's gun sits this high above its feet (also the centre of its hit sphere).
pub const SENTRY_HEIGHT: f32 = 0.9;
pub const EMP_SECONDS: f32 = 20.0;
pub const SWEEP_SECONDS: f32 = 40.0;
const SWEEP_HP: f32 = 520.0;
const SWEEP_HEIGHT: f32 = 140.0;
const STRIKE_SPEED: f32 = 34.0;
const STRIKE_DAMAGE: f32 = 200.0;
const STRIKE_SPLASH: f32 = 6.0;

pub fn uses_target_map(reward: u8) -> bool {
    matches!(reward, reward::ARTILLERY | reward::DRONE_STRIKE | reward::MORTAR | reward::HELICOPTER) || is_line(reward)
}

/// Does it come down in a line that can be turned on the target map?
pub fn is_line(reward: u8) -> bool {
    load(reward).is_some_and(|l| !matches!(l, Load::Shells | Load::Mortar))
}

fn load(reward: u8) -> Option<Load> {
    Some(match reward {
        reward::AIRSTRIKE => Load::Bombs,
        reward::ARTILLERY => Load::Shells,
        reward::MORTAR => Load::Mortar,
        reward::NAPALM => Load::Napalm,
        reward::STEALTH => Load::Carpet,
        reward::SMOKE => Load::Smoke,
        _ => return None,
    })
}

/// Which way a line runs for someone looking along `look`: smoke goes across, the rest away.
pub fn line_direction(reward: u8, look: Vec2) -> Vec2 {
    let look = look.normalize_or(Vec2::NEG_Y);
    if reward == reward::SMOKE { look.perp() } else { look }
}

/// The ground footprints shown by the client before it sends a call-in.
pub fn target_footprints(reward: u8) -> impl Iterator<Item = (f32, f32)> {
    let (count, spacing, radius) = match reward {
        reward::DRONE_STRIKE => (1, 0.0, STRIKE_SPLASH),
        reward::HELICOPTER => (1, 0.0, HELI_ORBIT + 14.0),
        _ => match load(reward) {
            Some(l @ (Load::Shells | Load::Mortar)) => (1, 0.0, l.plan().2 + l.radius()),
            Some(l) => (l.plan().0, l.plan().2, l.radius()),
            None => (0, 0.0, 0.0),
        },
    };
    (0..count).map(move |index| ((f32::from(index) - f32::from(count - 1) * 0.5) * spacing, radius))
}

pub fn aim_point(map: &Map, statics: &Statics, transform: &Transform, input: &PlayerInput) -> Vec3 {
    let eye = eye_point(statics, transform.translation, input);
    let dir = input.aim_dir();
    let reach = map.raycast(eye, dir, 150.0);
    let reach = statics.raycast(eye, dir, reach).map_or(reach, |(distance, _)| distance);
    eye + dir * reach
}

/// Ground contact for a reward placed relative to the operator.
pub fn placement(reward: u8, map: &Map, statics: &Statics, feet: Vec3, yaw: f32) -> Option<Vec3> {
    let forward = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let (spot, reach) = match reward {
        reward::SENTRY => {
            let blocked = statics.raycast(feet + Vec3::Y * 0.6, forward, 1.9).is_some();
            (if blocked { feet } else { feet + forward * 1.6 }, 0.5)
        }
        reward::SUPPLY => (feet + forward * 5.0, 1.0),
        _ => return None,
    };
    let ground = map.height(spot.x, spot.z).max(statics.support(spot.x, spot.z, feet.y + reach));
    Some(Vec3::new(spot.x, ground, spot.z))
}
const STRIKE_HEIGHT: f32 = 45.0;
const DRONE_RANGE: f32 = 45.0;
const DRONE_DAMAGE: f32 = 13.0;
const DRONE_RATE: f32 = 0.32;
const MISSILE_DROP: f32 = 28.0;
const MISSILE_DESCENT: f32 = 14.0;
const MISSILE_LATERAL_SPEED: f32 = 24.0;
/// A sentinel shooter id for drone tracers, so the owner's client does not
/// mistake them for its own predicted shots.
pub const DRONE_SHOOTER: u8 = crate::objective::NOBODY;

#[derive(Component, Clone, Copy, Debug)]
pub struct Airstrike {
    pub at: Vec3,
    pub dir: Vec3,
    pub owner: u8,
    pub team: u8,
    pub timer: f32,
    pub flown: bool,
    pub dropped: u8,
    pub load: Load,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Drone {
    pub owner: u8,
    pub team: u8,
    pub life: f32,
    pub cooldown: f32,
    /// Where it circles, around the owner.
    pub orbit: f32,
    /// An attack helicopter: the spot it circles (a drone circles its owner).
    pub guard: Option<Vec3>,
    missile: Option<f32>,
}

/// The player can nudge a descending drone missile with their current aim.
#[derive(Component)]
pub struct GuidedMissile;

/// A cargo plane on its way to drop supplies at `at`.
#[derive(Component, Clone, Copy, Debug)]
pub struct Cargo {
    pub at: Vec3,
    pub dir: Vec3,
    pub team: u8,
    pub owner: u8,
    pub dropped: bool,
}

/// A supply crate: falls under its parachute, then resupplies each teammate who reaches it once.
#[derive(Component, Clone, Debug)]
pub struct SupplyCrate {
    pub team: u8,
    pub ground: f32,
    pub used: Vec<u8>,
}

const CARGO_HP: f32 = 300.0;
const CARGO_SPEED: f32 = 36.0;
const CARGO_HEIGHT: f32 = 38.0;
/// Seconds from the call to the drop.
const CARGO_DELAY: f32 = 4.0;
/// How fast a crate comes down under its chute (m/s), and how long it stays once landed.
const CHUTE_SPEED: f32 = 4.5;
const CRATE_LIFE: f32 = 60.0;
/// Resupplies in one crate: press Use at it to take one.
pub const CRATE_USES: u8 = 2;

/// Authority: flies cargo planes, drops their crates, lands them and hands out supplies.
#[allow(clippy::too_many_arguments)]
pub fn run_supply(
    time: Res<Time>,
    content: Res<Content>,
    mut commands: Commands,
    mut ids: ResMut<NetIds>,
    mut planes: Query<(Entity, &mut Cargo, &mut Transform), (Without<SupplyCrate>, Without<Player>)>,
    mut crates: Query<(Entity, &crate::net::NetId, &mut SupplyCrate, &mut Transform, &mut crate::loot::Pickup), (Without<Cargo>, Without<Player>)>,
    mut players: Query<(&Transform, &mut Player, &mut Health, &mut Arsenal), (Without<Cargo>, Without<SupplyCrate>)>,
    mut orders: MessageReader<CommandEvent>,
    mut fx: MessageWriter<FxEvent>,
) {
    let dt = sim_dt(&time);
    for (entity, mut cargo, mut transform) in &mut planes {
        transform.translation += cargo.dir * CARGO_SPEED * dt;
        let past = (transform.translation - cargo.at).xz().dot(cargo.dir.xz());
        if !cargo.dropped && past >= 0.0 {
            cargo.dropped = true;
            commands.spawn((
                MatchEntity,
                ids.next(),
                SupplyCrate { team: cargo.team, ground: cargo.at.y, used: Vec::new() },
                crate::loot::Pickup { loot: crate::loot::Loot::Supply { team: cargo.team, uses: CRATE_USES }, life: Some(CRATE_LIFE) },
                Transform::from_translation(transform.translation - Vec3::Y * 2.5),
            ));
        }
        if past > 220.0 {
            commands.entity(entity).despawn();
        }
    }
    let requests: Vec<_> = orders.read().filter_map(|event| match event.command {
        PlayerCommand::Resupply(id) => Some((event.player, id)),
        _ => None,
    }).collect();
    for (entity, net, mut supply, mut transform, mut pickup) in &mut crates {
        if transform.translation.y > supply.ground + 0.01 {
            // Under the chute: a slow, slightly swaying descent.
            transform.translation.y = (transform.translation.y - CHUTE_SPEED * dt).max(supply.ground);
            continue;
        }
        let life = pickup.life.unwrap_or(0.0) - dt;
        pickup.life = Some(life);
        if life <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let at = transform.translation;
        let crate::loot::Loot::Supply { team, uses } = pickup.loot else { continue };
        if uses == 0 {
            // Emptied: it stays a little while as an open, empty box, then goes.
            pickup.life = Some(life.min(8.0));
            continue;
        }
        if requests.is_empty() { continue; }
        for (body, mut mate, mut health, mut arsenal) in &mut players {
            // Walk up and press Use to open it and take a resupply (once each).
            if mate.team != supply.team || !health.alive() || !requests.contains(&(mate.id, net.0)) || supply.used.contains(&mate.id) || body.translation.distance(at) > 2.2 {
                continue;
            }
            let crate::loot::Loot::Supply { uses, .. } = pickup.loot else { break };
            if uses == 0 {
                break;
            }
            pickup.loot = crate::loot::Loot::Supply { team, uses: uses - 1 };
            supply.used.push(mate.id);
            health.hp = health.max;
            mate.burn_time = 0.0;
            crate::weapons::top_up(&mut arsenal, &content.weapons);
            mate.gear_left = crate::player::gear_count(&content, &mate).max(mate.gear_left);
            fx.write(FxEvent::tell(mate.id, "RESUPPLIED"));
            fx.write(FxEvent::Sound { sfx: Sfx::Buy, at: Some(at) });
        }
    }
}

/// Authority: turns call-in commands into rewards.
#[allow(clippy::too_many_arguments)]
pub fn use_streaks(
    mut orders: MessageReader<CommandEvent>,
    rules: Res<Rules>,
    map: Res<Map>,
    statics: Res<Statics>,
    mut state: ResMut<MatchState>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut players: Query<(&mut Player, &Transform, &PlayerInput, &mut Health, Has<crate::bots::Bot>)>,
    mut aircraft: Query<(&mut Aircraft, Option<&Recon>)>,
    content: Res<Content>,
    mut fx: MessageWriter<FxEvent>,
) {
    for order in orders.read() {
        let (expected, target, heading) = match order.command {
            PlayerCommand::UseStreak => (None, None, None),
            PlayerCommand::TargetStreak { reward, at } => (Some(reward), at, None),
            PlayerCommand::TargetAirstrike { at, direction } => (None, Some(at), Some(direction)),
            _ => continue,
        };
        let targets: Vec<_> = players.iter().map(|(player, transform, _, health, _)| {
            (player.team, health.alive() && player.protect <= 0.0 && !crate::player::cold(&content, player), player.id, transform.translation + Vec3::Y * 1.1)
        }).collect();
        let Some((mut player, transform, input, mut health, bot)) = players.iter_mut().find(|(p, ..)| p.id == order.player) else {
            continue;
        };
        let Some(def) = next(&player.rewards).filter(|_| rules.pvp && health.alive() && !state.is_downed(player.id) && state.phase == Phase::Live) else {
            fx.write(FxEvent::Cue { to: order.player, sfx: Sfx::UiDeny });
            continue;
        };
        let invalid = expected.is_some_and(|reward| reward != def.id || (reward == reward::ARTILLERY && target.is_none()))
            || target.is_some_and(|at| !uses_target_map(def.id) || !at.is_finite() || !map.in_bounds(at.x, at.y) || at.abs().max_element() > map.arena)
            || heading.is_some_and(|dir| !is_line(def.id) || !dir.is_finite() || !(0.9..=1.1).contains(&dir.length_squared()));
        if invalid {
            fx.write(FxEvent::Cue { to: order.player, sfx: Sfx::UiDeny });
            continue;
        }
        pop(&mut player.rewards);
        let team = player.team;
        let engineer = matches!(crate::player::perk(&content, &player), Some(oz_core::content::PerkEffect::Engineer));
        let (name, id) = (player.name.clone(), player.id);
        let aim = || {
            let dir = input.aim_dir();
            let at = target.map_or_else(|| aim_point(&map, &statics, transform, input), |point| {
                let mut ground = map.ground(point.x, point.y);
                ground.y = ground.y.max(statics.support(point.x, point.y, 80.0));
                ground
            });
            let direction = heading.map_or_else(|| line_direction(def.id, dir.xz()), Vec2::normalize);
            (at, Vec3::new(direction.x, 0.0, direction.y))
        };
        match def.id {
            reward::UAV | reward::ADVANCED_UAV | reward::COUNTER_UAV => {
                let (advanced, jammer) = (def.id == reward::ADVANCED_UAV, def.id == reward::COUNTER_UAV);
                let (seconds, height, hp) = if advanced { (SWEEP_SECONDS, SWEEP_HEIGHT, SWEEP_HP) } else { (UAV_SECONDS, RECON_HEIGHT, RECON_HP) };
                if jammer {
                    state.jam[1 - (team as usize).min(1)] = JAM_SECONDS;
                } else if advanced {
                    state.sweep[(team as usize).min(1)] = seconds;
                } else {
                    state.uav[(team as usize).min(1)] = seconds;
                }
                let angle = transform.translation.x.atan2(transform.translation.z);
                let at = Vec3::new(angle.sin() * RECON_ORBIT, height, angle.cos() * RECON_ORBIT);
                commands.spawn((
                    MatchEntity,
                    ids.next(),
                    Recon { life: seconds, angle, advanced, jammer },
                    Aircraft { look: oz_core::content::ShotLook::RadarPlane, hp, team, owner: id, radius: 4.0, hit_by: None },
                    Transform::from_translation(at),
                ));
            }
            reward::EMP => {
                // The other team goes dark; whatever they have up in the air (or set down) falls.
                let enemy = 1 - (team as usize).min(1);
                state.emp[enemy] = EMP_SECONDS;
                state.uav[enemy] = 0.0;
                for (mut craft, recon) in &mut aircraft {
                    if craft.team != team && !recon.is_some_and(|r| r.advanced) {
                        craft.hp = 0.0;
                        craft.hit_by = Some(id);
                    }
                }
                fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: None });
            }
            reward::SENTRY => {
                // Set down a couple of steps ahead (or at your feet if there is no room there).
                let forward = Vec3::new(-input.yaw.sin(), 0.0, -input.yaw.cos());
                let at = placement(def.id, &map, &statics, transform.translation, input.yaw).unwrap() + Vec3::Y * SENTRY_HEIGHT;
                commands.spawn((
                    MatchEntity,
                    ids.next(),
                    Sentry { owner: id, team, life: SENTRY_SECONDS * if engineer { 2.0 } else { 1.0 }, cooldown: 1.2 },
                    Aircraft { look: oz_core::content::ShotLook::Sentry, hp: SENTRY_HP, team, owner: id, radius: 0.8, hit_by: None },
                    Transform::from_translation(at).looking_to(forward, Vec3::Y),
                ));
                fx.write(FxEvent::tell(id, "SENTRY GUN DEPLOYED"));
            }
            reward::DRONE_STRIKE => {
                // Comes down out of the sky over where you aim and steers itself onto the
                // enemy nearest that spot (or the nearest one to you, if nobody is near it).
                let (at, flat) = aim();
                let me = transform.translation;
                let score = |p: Vec3| p.distance(at).min(25.0) * 4.0 + p.distance(me) * 0.05;
                let target = targets.iter().filter(|t| t.0 != team && t.1 && target.is_none_or(|_| t.3.distance(at) < 18.0))
                    .min_by(|a, b| score(a.3).total_cmp(&score(b.3))).map(|t| t.2);
                let from = Vec3::new(at.x, at.y.max(me.y) + STRIKE_HEIGHT, at.z) - flat * 12.0;
                let velocity = (at - from).normalize_or(Vec3::NEG_Y) * STRIKE_SPEED;
                let shot = crate::combat::Projectile { velocity, gravity: 0.0, damage: STRIKE_DAMAGE, splash: STRIKE_SPLASH, look: oz_core::content::ShotLook::Drone, owner: Some(id), team, life: 9.0, effect: crate::combat::Impact::Blast };
                let entity = commands.spawn((MatchEntity, ids.next(), shot, Transform::from_translation(from).looking_to(velocity, Vec3::Y))).id();
                if let Some(target) = target {
                    commands.entity(entity).insert(Homing { target, speed: STRIKE_SPEED, turn: 2.6 });
                }
                fx.write(FxEvent::Flyby { from: from + Vec3::Y * 20.0, to: at });
            }
            reward::SUPPLY => {
                // A cargo plane flies over and drops a crate on a parachute a few steps
                // ahead of you; teammates walk up to it to heal and rearm.
                let forward = Vec3::new(-input.yaw.sin(), 0.0, -input.yaw.cos());
                let at = placement(def.id, &map, &statics, transform.translation, input.yaw).unwrap();
                let start = at + Vec3::Y * CARGO_HEIGHT - forward * CARGO_SPEED * CARGO_DELAY;
                commands.spawn((
                    MatchEntity,
                    ids.next(),
                    Cargo { at, dir: forward, team, owner: id, dropped: false },
                    Aircraft { look: oz_core::content::ShotLook::RadarPlane, hp: CARGO_HP, team, owner: id, radius: 4.0, hit_by: None },
                    Transform::from_translation(start).looking_to(forward, Vec3::Y),
                ));
                fx.write(FxEvent::Sound { sfx: Sfx::Buy, at: None });
                fx.write(FxEvent::tell(id, "SUPPLY DROP INBOUND"));
            }
            reward::ARTILLERY | reward::MORTAR | reward::SMOKE => {
                let (at, dir) = aim();
                let load = load(def.id).unwrap_or(Load::Shells);
                let timer = match load {
                    Load::Shells => BARRAGE_DELAY,
                    Load::Mortar => 1.6,
                    _ => 0.8,
                };
                commands.spawn((MatchEntity, Airstrike { at, dir, owner: id, team, timer, flown: true, dropped: 0, load }));
            }
            reward::ARMOR => {
                health.max = crate::player::BASE_HEALTH + ARMOR_PLATES;
                health.hp = health.max;
                fx.write(FxEvent::Sound { sfx: Sfx::Buy, at: Some(transform.translation) });
                fx.write(FxEvent::tell(id, "HEAVY ARMOR ON"));
            }
            reward::HELICOPTER => {
                let (at, flat) = aim();
                commands.spawn((
                    MatchEntity,
                    ids.next(),
                    Drone { owner: id, team, life: HELI_SECONDS, cooldown: 1.0, orbit: 0.0, missile: None, guard: Some(at) },
                    Aircraft { look: ShotLook::Heli, hp: HELI_HP, team, owner: id, radius: 3.0, hit_by: None },
                    Transform::from_translation(at - flat * 110.0 + Vec3::Y * (HELI_HEIGHT + 14.0)).looking_to(flat, Vec3::Y),
                ));
            }
            reward::SWARM => {
                // One each for the enemies nearest you; any left over come down where you aim.
                let (at, _) = aim();
                let me = transform.translation;
                let mut prey: Vec<_> = targets.iter().filter(|t| t.0 != team && t.1).collect();
                prey.sort_by(|a, b| a.3.distance_squared(me).total_cmp(&b.3.distance_squared(me)));
                for k in 0..SWARM_SIZE {
                    let on = prey.get(k);
                    let side = Vec3::new((k as f32 * 2.4).cos(), 0.0, (k as f32 * 2.4).sin());
                    let to = on.map_or(at + side * 6.0, |t| t.3);
                    // Higher ones land later: they do not all go off at once.
                    let from = to + side * 14.0 + Vec3::Y * (STRIKE_HEIGHT + k as f32 * 9.0);
                    let velocity = (to - from).normalize_or(Vec3::NEG_Y) * STRIKE_SPEED;
                    let shot = Projectile { velocity, gravity: 0.0, damage: STRIKE_DAMAGE, splash: STRIKE_SPLASH, look: ShotLook::Drone, owner: Some(id), team, life: 12.0, effect: Impact::Blast };
                    let drone = commands.spawn((MatchEntity, ids.next(), shot, Transform::from_translation(from).looking_to(velocity, Vec3::Y))).id();
                    if let Some(t) = on {
                        commands.entity(drone).insert(Homing { target: t.2, speed: STRIKE_SPEED, turn: 2.6 });
                    }
                }
                fx.write(FxEvent::Flyby { from: at + Vec3::Y * 60.0, to: at });
            }
            reward::NUKE => {
                // (A second one waits its turn: the first is already on its way.)
                if state.nuke.is_none() {
                    state.nuke = Some(Nuke { team, by: id, seconds: NUKE_SECONDS });
                    fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: None });
                }
            }
            reward::AIRSTRIKE | reward::NAPALM | reward::STEALTH => {
                // Bombs fall along the line you are looking down, centred where you aim.
                let (at, flat) = aim();
                let load = load(def.id).unwrap_or(Load::Bombs);
                let (look, hp) = if load == Load::Carpet { (ShotLook::Bomber, JET_HP * 2.0) } else { (ShotLook::Jet, JET_HP) };
                let start = at + Vec3::Y * JET_HEIGHT - flat * JET_SPEED * STRIKE_DELAY;
                commands.spawn((
                    MatchEntity,
                    ids.next(),
                    Airstrike { at, dir: flat, owner: id, team, timer: STRIKE_DELAY, flown: false, dropped: 0, load },
                    Aircraft { look, hp, team, owner: id, radius: 3.4, hit_by: None },
                    Transform::from_translation(start).looking_to(flat, Vec3::Y),
                ));
            }
            _ => {
                let missile = (!bot).then_some(1.2);
                let at = transform.translation + Vec3::Y * if bot { 4.5 } else { 8.0 };
                commands.spawn((
                    MatchEntity,
                    ids.next(),
                    Drone { owner: id, team, life: DRONE_SECONDS, cooldown: 1.0, orbit: 0.0, missile, guard: None },
                    Aircraft { look: oz_core::content::ShotLook::Drone, hp: DRONE_HP, team, owner: id, radius: 0.9, hit_by: None },
                    Transform::from_translation(at),
                ));
            }
        }
        fx.write(FxEvent::StreakUsed { name, team, reward: def.id });
    }
}

pub(crate) fn steer_missiles(
    time: Res<Time>, map: Res<Map>, statics: Res<Statics>, mut state: ResMut<MatchState>,
    players: Query<(&Player, &Health, &PlayerInput, &Transform)>,
    mut missiles: Query<(&mut Projectile, &Transform), With<GuidedMissile>>,
) {
    state.missile_guidance.clear();
    if state.phase != Phase::Live {
        return;
    }
    let dt = sim_dt(&time);
    for (mut missile, pose) in &mut missiles {
        let Some(owner) = missile.owner else { continue };
        let Some((_, _, input, operator)) = players.iter().find(|(player, hp, ..)| {
            player.id == owner && hp.alive() && !state.is_downed(owner)
        }) else { continue };
        if !state.missile_guidance.contains(&owner) {
            state.missile_guidance.push(owner);
        }
        if !input.held(buttons::AIM) {
            continue;
        }
        let eye = eye_point(&statics, operator.translation, input);
        let forward = input.aim_dir();
        let terrain = map.raycast(eye, forward, 65.0);
        let distance = statics.raycast(eye, forward, terrain).map_or(terrain, |(distance, _)| distance);
        let aim = eye + forward * distance;
        let target = aim.xz().clamp(Vec2::splat(-map.arena), Vec2::splat(map.arena));
        let remaining = ((pose.translation.y - aim.y) / MISSILE_DESCENT).clamp(0.2, 2.0);
        let desired = ((target - pose.translation.xz()) / remaining).clamp_length_max(MISSILE_LATERAL_SPEED);
        let change = (desired - missile.velocity.xz()).clamp_length_max(52.0 * dt);
        missile.velocity.x += change.x;
        missile.velocity.z += change.y;
    }
}

/// Authority: UAV timers, falling bombs and hunting drones.
#[allow(clippy::too_many_arguments)]
pub fn run_streaks(
    time: Res<Time>,
    content: Res<Content>,
    map: Res<Map>,
    statics: Res<Statics>,
    mut state: ResMut<MatchState>,
    mut commands: Commands,
    mut strikes: Query<(Entity, &mut Airstrike, Option<&mut Transform>), (Without<Drone>, Without<Player>, Without<Recon>, Without<Sentry>)>,
    mut recons: Query<(Entity, &mut Recon, &mut Transform), (Without<Drone>, Without<Player>, Without<Airstrike>, Without<Sentry>)>,
    mut ids: ResMut<NetIds>,
    mut drones: Query<(Entity, &mut Drone, &mut Transform), (Without<Player>, Without<Airstrike>, Without<Recon>, Without<Sentry>)>,
    mut sentries: Query<(Entity, &mut Sentry, &mut Transform), (Without<Player>, Without<Airstrike>, Without<Recon>, Without<Drone>)>,
    mut players: Query<(&Transform, &mut Health, &mut Player, &PlayerInput), (Without<crate::combat::Projectile>, Without<crate::structures::Structure>, Without<Drone>, Without<Sentry>)>,
    smokes: Query<(&Transform, &SmokeCloud), (Without<Player>, Without<Drone>, Without<Airstrike>, Without<Recon>, Without<Sentry>)>,
    solids: crate::around::Solids<(crate::combat::Barriers, Without<Player>, Without<Drone>, Without<Airstrike>, Without<Recon>, Without<Sentry>)>,
    mut fx: MessageWriter<FxEvent>,
) {
    let dt = sim_dt(&time);
    let state_ref = &mut *state;
    for uav in state_ref.uav.iter_mut().chain(state_ref.sweep.iter_mut()).chain(state_ref.emp.iter_mut()).chain(state_ref.jam.iter_mut()) {
        *uav = (*uav - dt).max(0.0);
    }
    let name_of = |state: &MatchState, id: u8| state.roster.iter().find(|r| r.id == id).map_or(String::new(), |r| r.name.clone());

    // The nuke: an alarm every second, then nobody on the other side is left standing.
    if state.phase != Phase::Live {
        state.nuke = None;
    }
    if let Some(mut nuke) = state.nuke {
        let before = nuke.seconds;
        nuke.seconds -= dt;
        state.nuke = (nuke.seconds > 0.0).then_some(nuke);
        if nuke.seconds > 0.0 {
            if before.ceil() != nuke.seconds.ceil() {
                fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: None });
            }
        } else {
            let name = name_of(&state, nuke.by);
            fx.write(FxEvent::Nuke { team: nuke.team });
            for (_, mut health, mut player, _) in &mut players {
                if player.team != nuke.team && health.alive() {
                    player.last_hit = crate::player::part::BLAST;
                    damage_with_reward_credit(&mut health, &mut player, 1.0e4, Some((&name, nuke.team, nuke.by)), false, &mut state, &mut fx);
                }
            }
        }
    }

    for (entity, mut strike, mut transform) in &mut strikes {
        strike.timer -= dt;
        // The jet flies straight over the target; the engines are heard as it comes in.
        if strike.load.flown() {
            if let Some(transform) = transform.as_mut() {
                // Over the target as the first bombs land; the bombs keep the jet's speed as they fall.
                transform.translation = strike.at + Vec3::Y * JET_HEIGHT - strike.dir * JET_SPEED * strike.timer;
            }
            if !strike.flown && strike.timer <= if strike.load == Load::Carpet { 0.7 } else { 1.6 } {
                strike.flown = true;
                let high = strike.at + Vec3::Y * JET_HEIGHT;
                fx.write(FxEvent::Flyby { from: high - strike.dir * 160.0, to: high + strike.dir * 160.0 });
            }
        }
        // Bombs leave the jet one after another, timed to land in a line across the target;
        // artillery shells come down out of the sky, slower and scattered.
        let (count, gap, spacing) = strike.load.plan();
        let scattered = matches!(strike.load, Load::Shells | Load::Mortar);
        let lead = if strike.load.flown() { BOMB_FALL } else { 0.0 };
        while strike.dropped < count && strike.timer <= lead - (strike.dropped as f32) * gap {
            let p = if scattered {
                // A sunflower scatter: even cover of the target area, no two shells alike.
                let k = strike.dropped as f32 + 0.5;
                let r = spacing * (k / count as f32).sqrt();
                let angle = k * 2.399 + strike.at.x;
                strike.at + Vec3::new(angle.cos() * r, 0.0, angle.sin() * r)
            } else {
                strike.at + strike.dir * (strike.dropped as f32 - (count - 1) as f32 * 0.5) * spacing
            };
            let ground = map.height(p.x, p.z).max(statics.support(p.x, p.z, p.y + 0.5));
            let target = Vec3::new(p.x, ground.max(p.y - 3.0), p.z);
            let (from, look, gravity, fall) = if strike.load == Load::Smoke {
                (target + Vec3::new(9.0, 40.0, 9.0), oz_core::content::ShotLook::Canister, 20.0, 1.2)
            } else if scattered {
                (target + Vec3::new(4.0, 70.0, 0.0), oz_core::content::ShotLook::Shell, 20.0, 1.6)
            } else {
                (transform.as_ref().map_or(target + Vec3::Y * JET_HEIGHT, |t| t.translation - Vec3::Y * 1.2), oz_core::content::ShotLook::Bomb, 14.0, BOMB_FALL)
            };
            // Launch so it lands on `target` after `fall` seconds under gravity.
            let velocity = (target - from) / fall + Vec3::Y * 0.5 * gravity * fall;
            let radius = strike.load.radius();
            let (damage, splash, effect) = match strike.load {
                Load::Napalm => (0.0, 0.0, Impact::Burn { damage: NAPALM_DAMAGE, radius, seconds: NAPALM_SECONDS }),
                Load::Smoke => (0.0, 0.0, Impact::Smoke { radius, seconds: 16.0 }),
                Load::Mortar => (140.0, radius, Impact::Blast),
                _ => (BOMB_DAMAGE, radius, Impact::Blast),
            };
            // (A canister goes off when its time is up, not on a bounce.)
            let life = if strike.load == Load::Smoke { fall } else { fall + 2.0 };
            let shot = crate::combat::Projectile { velocity, gravity, damage, splash, look, owner: Some(strike.owner), team: strike.team, life, effect };
            crate::combat::spawn_projectile(&mut commands, &mut ids, from, shot);
            strike.dropped += 1;
        }
        // Done once everything is away and the jet has flown off.
        if strike.dropped >= count && strike.timer < -2.5 {
            commands.entity(entity).despawn();
        }
    }

    // The radar plane circles the town until the UAV runs out.
    for (entity, mut recon, mut transform) in &mut recons {
        recon.life -= dt;
        recon.angle += dt * 0.22;
        let height = if recon.advanced { SWEEP_HEIGHT } else { RECON_HEIGHT };
        let at = Vec3::new(recon.angle.sin() * RECON_ORBIT, height, recon.angle.cos() * RECON_ORBIT);
        let heading = Vec3::new(recon.angle.cos(), 0.0, -recon.angle.sin());
        transform.translation = at;
        transform.look_to(heading, Vec3::Y);
        if recon.life <= 0.0 || state.phase != Phase::Live {
            commands.entity(entity).despawn();
        }
    }

    // Sentry guns: turn to the nearest enemy in sight and fire short bursts.
    for (entity, mut sentry, mut transform) in &mut sentries {
        sentry.life -= dt;
        if sentry.life <= 0.0 || state.phase != Phase::Live {
            fx.write(FxEvent::Explosion { at: transform.translation, radius: 1.5 });
            commands.entity(entity).despawn();
            continue;
        }
        sentry.cooldown -= dt;
        let at = transform.translation + Vec3::Y * 0.25;
        let target = players
            .iter()
            .filter(|(_, h, p, _)| p.team != sentry.team && h.alive() && p.protect <= 0.0 && !crate::player::cold(&content, p))
            .map(|(t, _, p, _)| (p.id, t.translation + Vec3::Y * 1.1))
            .filter(|(_, chest)| {
                let span = *chest - at;
                let d = span.length();
                d < SENTRY_RANGE && crate::combat::clear_shot(&map, &statics, &solids, at, *chest) && !smoke_between(smokes, at, *chest)
            })
            .min_by(|a, b| a.1.distance_squared(at).total_cmp(&b.1.distance_squared(at)));
        let Some((victim, chest)) = target else {
            continue;
        };
        let level = transform.translation.y;
        transform.look_at(Vec3::new(chest.x, level, chest.z), Vec3::Y);
        if sentry.cooldown > 0.0 {
            continue;
        }
        sentry.cooldown = SENTRY_RATE;
        fx.write(FxEvent::Shot { by: DRONE_SHOOTER, sound: Voice::Smg, from: at, to: chest, beam: false, tracer: oz_core::model::Paint::Gold, quiet: false, muzzle_flash: 100, local: false });
        let name = name_of(&state, sentry.owner);
        if let Some((_, mut health, mut player, _)) = players.iter_mut().find(|(_, _, p, _)| p.id == victim) {
            crate::player::damage_player(&mut health, &mut player, SENTRY_DAMAGE, Some((&name, sentry.team, sentry.owner)), &mut state, &mut fx);
        }
    }

    for (entity, mut drone, mut transform) in &mut drones {
        drone.life -= dt;
        let owner = players.iter().find(|(_, _, player, _)| player.id == drone.owner).map(|(pose, health, _, input)| (pose.translation, health.alive(), input.aim_dir()));
        if drone.life <= 0.0 && drone.guard.is_some() {
            // Long gone over the horizon.
            commands.entity(entity).despawn();
            continue;
        }
        if drone.life <= 0.0 || owner.is_none() || state.phase != Phase::Live {
            fx.write(FxEvent::Explosion { at: transform.translation, radius: 1.5 });
            commands.entity(entity).despawn();
            continue;
        }
        // Circle above the owner (or where they fell).
        drone.orbit += dt * if drone.guard.is_some() { 0.42 } else { 0.9 };
        let (owner_at, alive, aim) = owner.unwrap_or((transform.translation, false, Vec3::NEG_Z));
        if let Some(countdown) = drone.missile {
            let ahead = (owner_at.xz() + aim.xz().normalize_or_zero() * 13.0).clamp(Vec2::splat(-map.arena), Vec2::splat(map.arena));
            let roof = statics.support(ahead.x, ahead.y, 95.0).max(map.height(ahead.x, ahead.y));
            let flight = Vec3::new(ahead.x, roof + MISSILE_DROP, ahead.y);
            transform.translation = transform.translation.lerp(flight, 1.0 - (-dt * 5.0).exp());
            drone.missile = (alive && countdown > dt).then_some(countdown - dt);
            if alive && drone.missile.is_none() {
                let shot = Projectile {
                    velocity: Vec3::NEG_Y * MISSILE_DESCENT, gravity: 0.0,
                    damage: 125.0, splash: 6.5, look: ShotLook::Rocket,
                    owner: Some(drone.owner), team: drone.team, life: 4.0, effect: Impact::Blast,
                };
                let missile = spawn_projectile(&mut commands, &mut ids, transform.translation - Vec3::Y * 0.6, shot);
                commands.entity(missile).insert(GuidedMissile);
                fx.write(FxEvent::Sound { sfx: Sfx::Shot(Voice::Launcher), at: Some(transform.translation) });
            }
            continue;
        }
        let (sin, cos) = drone.orbit.sin_cos();
        if let Some(guard) = drone.guard {
            // Round its mark, clear of the roofs; then away over the horizon, climbing.
            let gone = (HELI_LEAVES - drone.life).max(0.0);
            let out = Vec3::new(cos, 0.0, sin);
            let over = guard + out * HELI_ORBIT;
            let floor = guard.y.max(statics.support(over.x, over.z, 95.0)).max(map.height(over.x, over.z));
            let wanted = Vec3::new(over.x, floor + HELI_HEIGHT, over.z) + (out * 34.0 + Vec3::Y * 9.0) * gone;
            let from = transform.translation;
            let speed = if gone > 0.0 { 36.0 } else { 30.0 };
            transform.translation = from + ((wanted - from) * (1.0 - (-dt * 1.6).exp())).clamp_length_max(speed * dt);
            let going = (transform.translation - from).with_y(0.0);
            if going.length_squared() > 1e-8 {
                let nose = transform.looking_to(going, Vec3::Y).rotation;
                transform.rotation = transform.rotation.slerp(nose, 1.0 - (-dt * 1.5).exp());
            }
            if gone > 0.0 {
                continue;
            }
        } else {
            let wanted = owner_at + Vec3::new(cos * 2.5, 4.5, sin * 2.5);
            transform.translation = transform.translation.lerp(wanted, 1.0 - (-dt * 2.5).exp());
        }
        let at = transform.translation;

        drone.cooldown -= dt;
        // Nearest enemy it can actually see.
        let target = players
            .iter()
            .filter(|(_, h, p, _)| p.team != drone.team && h.alive() && p.protect <= 0.0 && !crate::player::cold(&content, p))
            .map(|(t, _, p, _)| (p.id, t.translation + Vec3::Y * 1.1))
            .filter(|(_, chest)| {
                let span = *chest - at;
                let d = span.length();
                d < if drone.guard.is_some() { HELI_RANGE } else { DRONE_RANGE } && crate::combat::clear_shot(&map, &statics, &solids, at, *chest) && !smoke_between(smokes, at, *chest)
            })
            .min_by(|a, b| a.1.distance_squared(at).total_cmp(&b.1.distance_squared(at)));
        let Some((victim, chest)) = target else {
            continue;
        };
        let face = transform.looking_at(Vec3::new(chest.x, at.y, chest.z), Vec3::Y).rotation;
        // (The helicopter swings round; the gun under its nose does the rest.)
        transform.rotation = if drone.guard.is_some() { transform.rotation.slerp(face, 1.0 - (-dt * 3.0).exp()) } else { face };
        if drone.cooldown > 0.0 {
            continue;
        }
        let (rate, damage, below) = if drone.guard.is_some() { (HELI_RATE, HELI_DAMAGE, 1.5) } else { (DRONE_RATE, DRONE_DAMAGE, 0.3) };
        drone.cooldown = rate;
        fx.write(FxEvent::Shot { by: DRONE_SHOOTER, sound: Voice::Smg, from: at - Vec3::Y * below, to: chest, beam: false, tracer: oz_core::model::Paint::Red, quiet: false, muzzle_flash: 100, local: false });
        let name = name_of(&state, drone.owner);
        if let Some((_, mut health, mut player, _)) = players.iter_mut().find(|(_, _, p, _)| p.id == victim) {
            damage_with_reward_credit(&mut health, &mut player, damage, Some((&name, drone.team, drone.owner)), false, &mut state, &mut fx);
        }
    }
}

/// Authority: steers drone strikes onto their targets (straight on once a target is gone).
pub fn steer_strikes(time: Res<Time>, mut shots: Query<(&mut crate::combat::Projectile, &Transform, &Homing)>, players: Query<(&Player, &Transform, &Health)>) {
    let dt = sim_dt(&time);
    for (mut shot, transform, homing) in &mut shots {
        let Some(chest) = players.iter().find(|(p, _, h)| p.id == homing.target && h.alive()).map(|(_, t, _)| t.translation + Vec3::Y * 1.0) else {
            continue;
        };
        shot.velocity = steer(shot.velocity, chest - transform.translation, homing.speed, homing.turn * dt);
    }
}

/// Authority: a Martyr lets go of a live grenade as they fall.
pub fn martyrs(content: Res<Content>, rules: Res<Rules>, mut fx: MessageReader<FxEvent>, players: Query<(&Player, &Transform)>, mut ids: ResMut<NetIds>, mut commands: Commands) {
    for event in fx.read() {
        let FxEvent::Killed { victim, .. } = event else { continue };
        let Some((player, at)) = players.iter().find(|(p, _)| p.id == *victim) else { continue };
        let frag = content.gear.iter().find(|g| matches!(g.kind, oz_core::content::GearKind::Frag { .. })).and_then(|g| crate::combat::throw(&g.kind, Vec3::NEG_Y));
        if rules.pvp
            && matches!(crate::player::perk(&content, player), Some(oz_core::content::PerkEffect::Martyr))
            && let Some((_, shot)) = frag
        {
            let shot = Projectile { velocity: Vec3::Y * 1.5, owner: Some(player.id), team: player.team, life: MARTYR_FUSE, damage: 150.0, splash: 6.0, ..shot };
            spawn_projectile(&mut commands, &mut ids, at.translation + Vec3::Y * 0.6, shot);
        }
    }
}

/// Seconds to get away from a Martyr's body.
const MARTYR_FUSE: f32 = 2.2;

/// Turns `velocity` toward `to` by at most `max_turn` radians, at `speed`.
pub fn steer(velocity: Vec3, to: Vec3, speed: f32, max_turn: f32) -> Vec3 {
    let now = velocity.normalize_or(Vec3::NEG_Y);
    let want = to.normalize_or(now);
    let angle = now.angle_between(want);
    let dir = if angle <= max_turn || angle < 1e-4 {
        want
    } else {
        let axis = now.cross(want).normalize_or(Vec3::X);
        Quat::from_axis_angle(axis, max_turn) * now
    };
    dir * speed
}

/// Authority: bots call in what they earn - strikes while they are in a firefight, the rest
/// as soon as they have it (a sentry where they stand, an EMP or a radar plane any time).
pub fn bots_call_in(state: Res<MatchState>, bots: Query<(&Player, &PlayerInput, &Health), With<crate::bots::Bot>>, mut orders: MessageWriter<CommandEvent>) {
    if state.phase != Phase::Live {
        return;
    }
    for (player, input, health) in &bots {
        let Some(def) = next(&player.rewards) else {
            continue;
        };
        let fighting = input.held(crate::player::buttons::FIRE);
        if health.alive() && (!uses_target_map(def.id) || fighting) {
            orders.write(CommandEvent { player: player.id, command: PlayerCommand::UseStreak });
        }
    }
}

/// A bot's killstreak picks: three different ones, cheapest first.
pub fn bot_streaks(rng: &mut oz_core::rng::Rng) -> [u8; 3] {
    // (Nobody wants to lose a match to a bot's nuke.)
    let mut ids: Vec<u8> = STREAKS.iter().map(|s| s.id).filter(|id| *id != reward::NUKE).collect();
    let mut out = [0u8; 3];
    for slot in &mut out {
        let pick = ids.remove(rng.below(ids.len()));
        *slot = pick;
    }
    out.sort_by_key(|id| def(*id).map_or(0, |d| d.kills));
    out
}

/// Authority: rockets and grenades that reach an enemy aircraft hurt it (bullets are handled in
/// `weapons`), and anything shot down falls out of the sky.
#[allow(clippy::too_many_arguments)]
pub fn shoot_down(
    mut commands: Commands,
    mut state: ResMut<MatchState>,
    shots: Query<(Entity, &Transform, &crate::combat::Projectile), Without<Aircraft>>,
    mut aircraft: Query<(Entity, &Transform, &mut Aircraft, Option<&Recon>)>,
    mut fx: MessageWriter<FxEvent>,
) {
    use oz_core::content::ShotLook;
    for (shot_entity, at, shot) in &shots {
        if shot.owner.is_none() || shot.damage <= 0.0 || matches!(shot.look, ShotLook::Bomb | ShotLook::Shell | ShotLook::Drone) {
            continue;
        }
        for (_, plane, mut craft, _) in &mut aircraft {
            if craft.team != shot.team && craft.hp > 0.0 && plane.translation.distance(at.translation) < craft.radius + 0.6 {
                craft.hp -= shot.damage.max(120.0);
                craft.hit_by = shot.owner;
                fx.write(FxEvent::Explosion { at: at.translation, radius: shot.splash.max(2.0) });
                commands.entity(shot_entity).despawn();
                break;
            }
        }
    }
    for (entity, plane, craft, recon) in &mut aircraft {
        if craft.hp > 0.0 {
            continue;
        }
        let what = match craft.look {
            ShotLook::Jet => "AIRSTRIKE JET",
            ShotLook::Bomber => "STEALTH BOMBER",
            ShotLook::Heli => "ATTACK HELICOPTER",
            ShotLook::RadarPlane if recon.is_none() => "SUPPLY PLANE",
            ShotLook::RadarPlane if recon.is_some_and(|r| r.jammer) => "COUNTER UAV",
            ShotLook::RadarPlane if recon.is_some_and(|r| r.advanced) => "ADVANCED UAV",
            ShotLook::RadarPlane => "RADAR PLANE",
            ShotLook::Sentry => "SENTRY GUN",
            _ => "ATTACK DRONE",
        };
        let by = craft.hit_by.and_then(|id| state.roster.iter().find(|r| r.id == id)).map_or(String::new(), |r| format!("{} SHOT DOWN ", r.name));
        fx.write(FxEvent::notice(format!("{by}{what}")));
        fx.write(FxEvent::Explosion { at: plane.translation, radius: if matches!(craft.look, ShotLook::Drone | ShotLook::Sentry) { 3.0 } else { 7.0 } });
        match recon {
            Some(r) if r.jammer => state.jam[1 - (craft.team as usize).min(1)] = 0.0,
            Some(r) if r.advanced => state.sweep[(craft.team as usize).min(1)] = 0.0,
            Some(_) => state.uav[(craft.team as usize).min(1)] = 0.0,
            None => {}
        }
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewards_stack_newest_first_and_hold_three() {
        let mut stack = [0u8; STACK];
        assert!(next(&stack).is_none());
        push(&mut stack, reward::UAV);
        push(&mut stack, reward::AIRSTRIKE);
        assert_eq!(next(&stack).map(|s| s.id), Some(reward::AIRSTRIKE));
        push(&mut stack, reward::DRONE);
        push(&mut stack, reward::ARTILLERY);
        // Full: the oldest (the UAV) fell off.
        assert_eq!(stack, [reward::AIRSTRIKE, reward::DRONE, reward::ARTILLERY]);
        assert_eq!(pop(&mut stack), Some(reward::ARTILLERY));
        assert_eq!(pop(&mut stack), Some(reward::DRONE));
        assert_eq!(name(reward::DRONE), "ATTACK DRONE");
        assert_eq!(chosen([0, 0, 0]), DEFAULT_STREAKS);
        assert_eq!(chosen([reward::SUPPLY, reward::SUPPLY, 99]), [reward::SUPPLY, 0, 0]);
    }
}
