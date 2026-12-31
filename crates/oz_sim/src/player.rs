//! Players: input, stances, first-person movement over terrain and
//! buildings, health, burning and respawn.

use crate::{
    bots::Bot,
    session::{Content, Map, Statics},
    sim_dt,
    state::{FxEvent, MatchState, Phase, Rules},
};
use bevy::prelude::*;
use oz_core::{
    arsenal::{WeaponDef, WeaponState, carried_weight, load_speed, resolve},
    collide::StaticWorld,
    content::{Catalog, PerkEffect, UpgradeEffect},
    synth::Sfx,
    worldgen::{SWIM_DEPTH, WADE_DEPTH, World as GameMap},
};
use serde::{Deserialize, Serialize};

/// Standing eye height above the feet.
pub const EYE: f32 = 1.68;
pub const WALK_SPEED: f32 = 5.4;
pub const SPRINT_SPEED: f32 = 8.2;
/// How fast a parachute comes down, metres a second.
pub const CHUTE_FALL: f32 = 6.0;
const JUMP_SPEED: f32 = 6.2;
const GRAVITY: f32 = 15.0;
pub const BODY_RADIUS: f32 = 0.3;
/// How far out from its rungs a climber's body hangs: enough to clear the
/// wall and the floor slabs that stick out of it.
pub const LADDER_STANDOFF: f32 = 0.45;

/// Bit flags for [`PlayerInput::buttons`].
pub mod buttons {
    pub const FIRE: u8 = 1;
    pub const AIM: u8 = 2;
    pub const RELOAD: u8 = 4;
    pub const JUMP: u8 = 8;
    pub const SPRINT: u8 = 16;
    /// Throw / use equipment. Held to cook a grenade, released to throw it.
    pub const GEAR: u8 = 32;
    /// Melee strike (gun butt).
    pub const MELEE: u8 = 64;
    /// Firing blind from cover: only the gun shows past the edge; wild aim.
    pub const BLIND: u8 = 128;
}

/// How a body is holding itself. Stored in [`PlayerInput::stance`].
pub mod stance {
    pub const STAND: u8 = 0;
    pub const CROUCH: u8 = 1;
    pub const PRONE: u8 = 2;

    /// Eye height for a stance.
    pub fn eye(stance: u8) -> f32 {
        [super::EYE, 1.02, 0.42][(stance as usize).min(2)]
    }

    /// Headroom a stance needs.
    pub fn height(stance: u8) -> f32 {
        [1.75, 1.25, 0.6][(stance as usize).min(2)]
    }

    /// Movement speed multiplier: crouching is slow, crawling slower.
    pub fn speed(stance: u8) -> f32 {
        [1.0, 0.5, 0.24][(stance as usize).min(2)]
    }

    /// Spread multiplier: steadier when low, steadiest prone.
    pub fn steadiness(stance: u8) -> f32 {
        [1.0, 0.62, 0.38][(stance as usize).min(2)]
    }

    /// Recoil multiplier: braced positions kick less.
    pub fn recoil(stance: u8) -> f32 {
        [1.0, 0.72, 0.45][(stance as usize).min(2)]
    }
}

/// Presentation bits in [`Player::flags`], replicated so others see what you are doing.
pub mod flags {
    /// Two bits of stance.
    pub const STANCE: u8 = 3;
    pub const AIMING: u8 = 4;
    pub const RELOADING: u8 = 8;
    pub const SPRINTING: u8 = 16;
    /// Fired an unsuppressed weapon recently: shows on enemy radar.
    pub const LOUD: u8 = 32;
    pub const LEAN_LEFT: u8 = 64;
    pub const LEAN_RIGHT: u8 = 128;

    /// The lean direction (-1, 0, 1) encoded in a flags byte.
    pub fn lean(bits: u8) -> i8 {
        (bits & LEAN_RIGHT != 0) as i8 - (bits & LEAN_LEFT != 0) as i8
    }
}

/// How far the head moves out when leaning around cover.
pub const LEAN_REACH: f32 = 0.6;
/// Body roll at full lean, in radians (for presentation).
pub const LEAN_ROLL: f32 = 0.3;

/// Where leaning puts the eye relative to standing straight: sideways,
/// cut short by any wall in the way. Nothing while prone.
pub fn lean_offset(statics: &StaticWorld, feet: Vec3, input: &PlayerInput) -> Vec3 {
    // Blind fire keeps the body behind cover; only the gun goes out (see [`shot_origin`]).
    if input.lean == 0 || input.stance == stance::PRONE || input.held(buttons::BLIND) {
        return Vec3::ZERO;
    }
    let side = Quat::from_rotation_y(input.yaw) * Vec3::X * input.lean.signum() as f32;
    let eye = feet + Vec3::Y * input.eye();
    let reach = statics.raycast(eye, side, LEAN_REACH + 0.2).map_or(LEAN_REACH, |(d, _)| (d - 0.2).max(0.0)).min(LEAN_REACH);
    side * reach - Vec3::Y * 0.08 * (reach / LEAN_REACH)
}

/// The point a player sees and shoots from.
pub fn eye_point(statics: &StaticWorld, feet: Vec3, input: &PlayerInput) -> Vec3 {
    feet + Vec3::Y * input.eye() + lean_offset(statics, feet, input)
}

/// Where shots start. Normally the eye; when firing blind from cover, the gun
/// held out round the corner (`lean` set) or up over the top of low cover.
pub fn shot_origin(statics: &StaticWorld, feet: Vec3, input: &PlayerInput) -> Vec3 {
    if !input.held(buttons::BLIND) {
        return eye_point(statics, feet, input);
    }
    let eye = feet + Vec3::Y * input.eye();
    if input.lean == 0 {
        // Arms up over the top of low cover.
        let up = statics.raycast(eye, Vec3::Y, 0.75).map_or(0.6, |(d, _)| (d - 0.1).max(0.0));
        return eye + Vec3::Y * up;
    }
    let side = Quat::from_rotation_y(input.yaw) * Vec3::X * input.lean.signum() as f32;
    let reach = statics.raycast(eye, side, 0.95).map_or(0.8, |(d, _)| (d - 0.1).max(0.0)).min(0.8);
    eye + side * reach - Vec3::Y * 0.12
}

/// Horde: the highest a robot may stand above the floors the husks can walk to. Anything a
/// husk can claw up at or climb onto is fine; a perch above that (a truck cab, a stack of
/// crates, a wall top) would leave the squad out of reach for good, so you slide off it.
pub const PERCH: f32 = 1.3;

/// Horde: how far from a floor husks can walk to a robot may stand (a husk's claws reach that far).
pub const CLAW: f32 = 1.1;

/// Horde: where the husks can get to, for [`PERCH`].
#[derive(Resource, Clone)]
pub struct Perches {
    pub reach: crate::nav::ReachGrid,
    /// The map's ground: anything up to [`PERCH`] above it is always fine.
    pub ground: f32,
}

impl Perches {
    /// The highest a robot may stand at `p`.
    pub fn limit(&self, p: Vec3) -> f32 {
        self.reach.highest_below(p, 0.75).max(self.ground) + PERCH
    }

    /// May a robot stand at `p`: no perch, and no nook out of every husk's reach either?
    pub fn allows(&self, p: Vec3) -> bool {
        p.y <= self.limit(p) + 0.02 && self.reach.any_near(p.xz(), CLAW, p.y - PERCH - 0.02, p.y + 1.0)
    }

    /// The shortest way off a perch that is too high: a direction that walks off the edge
    /// (with nothing in the way at this height) down to somewhere allowed.
    pub fn way_down(&self, map: &GameMap, statics: &StaticWorld, feet: Vec3) -> Option<Vec2> {
        let mut best: Option<(f32, Vec2)> = None;
        for k in 0..16 {
            let dir = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0);
            let mut d = 0.25;
            while d <= 6.0 {
                let q = feet.xz() + dir * d;
                if !map.in_bounds(q.x, q.y) || statics.blocked(q.x, q.y, feet.y + 0.05, 1.0, BODY_RADIUS * 0.8) {
                    break;
                }
                let below = ground_under(map, statics, q.x, q.y, feet.y + 0.1);
                if below < feet.y - 0.3 && self.allows(Vec3::new(q.x, below, q.y)) {
                    if best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, dir));
                    }
                    break;
                }
                d += 0.25;
            }
        }
        best.map(|(_, dir)| dir)
    }
}

/// Highest obstacle a body can vault (or climb onto), above the feet.
pub const VAULT_HIGH: f32 = 1.4;
const VAULT_LOW: f32 = 0.45;

/// A vault in progress: hands on the obstacle, body over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vault {
    pub from: Vec3,
    pub to: Vec3,
    /// Height of the obstacle's top (the arc clears it).
    pub top: f32,
    pub t: f32,
    pub duration: f32,
}

/// Is there something to vault over (or climb onto) straight ahead along `dir`?
/// Returns where the body lands and the top of what it goes over: a low wall,
/// a window sill, a crate, the lip of a ledge.
pub fn vault_target(map: &GameMap, statics: &StaticWorld, feet: Vec3, dir: Vec3) -> Option<(Vec3, f32)> {
    let dir = Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero();
    if dir == Vec3::ZERO {
        return None;
    }
    // Something in front at knee height, close enough to put hands on.
    let knee = feet + Vec3::Y * 0.35;
    let (d, _) = statics.raycast(knee, dir, 1.3)?;
    let probe = feet + dir * (d + 0.12);
    let top = statics.support(probe.x, probe.z, feet.y + VAULT_HIGH + 0.05);
    let rise = top - feet.y;
    if !(VAULT_LOW..=VAULT_HIGH).contains(&rise) {
        return None;
    }
    // Room for the body to go over the top (a window opening is tall enough).
    if statics.blocked(probe.x, probe.z, top + 0.05, 0.85, 0.22) {
        return None;
    }
    // The body goes from the feet to the landing in a straight line over the top: that
    // whole line has to be clear at the top's height, not just the way it faces (a sharp
    // diagonal through a window would otherwise carry it through the jamb beside it).
    let path_clear = |to: Vec3| {
        let span = (to - feet).xz();
        let steps = (span.length() / 0.12).ceil().max(1.0) as usize;
        (1..=steps).all(|i| {
            let p = feet.xz() + span * (i as f32 / steps as f32);
            !statics.blocked(p.x, p.y, top + 0.05, 0.85, 0.22)
        })
    };
    // Land on the far side as soon as there is somewhere to stand; failing that, on top.
    let mut onto: Option<Vec3> = None;
    let mut k = d + 0.25;
    while k <= d + 2.2 {
        let q = feet + dir * k;
        if statics.blocked(q.x, q.z, top + 0.05, 0.85, 0.22) {
            break;
        }
        let ground = ground_under(map, statics, q.x, q.z, top + 0.1);
        let clear = map.in_bounds(q.x, q.z) && !statics.blocked(q.x, q.z, ground, stance::height(stance::CROUCH), BODY_RADIUS);
        if clear && ground < top - 0.3 && ground > feet.y - 3.0 {
            let at = Vec3::new(q.x, ground, q.z);
            return path_clear(at).then_some((at, top));
        }
        if clear && (ground - top).abs() < 0.08 && k > d + 0.4 && onto.is_none() && path_clear(Vec3::new(q.x, ground, q.z)) {
            onto = Some(Vec3::new(q.x, ground, q.z));
        }
        k += 0.15;
    }
    onto.map(|at| (at, top))
}

#[derive(Component, Clone, Debug)]
pub struct Player {
    pub id: u8,
    pub name: String,
    /// 0 or 1 in versus modes; everyone is team 0 in co-op.
    pub team: u8,
    /// Seconds until respawn; 0 while alive.
    pub respawn: f32,
    /// Seconds the respawn has been held past its delay while this player watches their
    /// kill cam (see [`PlayerInput::watching`]).
    pub watch_hold: f32,
    /// The same for deciding where to come back (see [`PlayerInput::choosing`]).
    pub choice_hold: f32,
    /// Seconds since last damage (for regeneration).
    pub calm: f32,
    /// Seconds since the last (re)spawn.
    pub life: f32,
    pub kills: u16,
    pub deaths: u16,
    /// One incapacitation is available per life in modes with team revives.
    pub down_used: bool,
    /// Carries the Second Chance perk (kept up to date from the catalog by [`vitals`]).
    pub second_chance: bool,
    /// Lobby: ready to start.
    pub ready: bool,
    /// Index into `Catalog::perks`.
    pub perk: u8,
    /// Index into `Catalog::gear`, and uses left this life.
    pub gear: u8,
    pub gear_left: u8,
    pub gear_latch: bool,
    /// Loadout to apply at the next spawn.
    pub loadout: Option<Loadout>,
    /// Burn damage per second, seconds left, and who lit it.
    pub burn: f32,
    pub burn_time: f32,
    pub burn_by: Option<u8>,
    /// See [`flags`].
    pub flags: u8,
    /// Round trip to the host in ms, as the client reports it.
    pub ping: u16,
    /// Seconds of spawn protection left (versus). Firing ends it early.
    pub protect: f32,
    /// Seconds spent in the enemy base (versus): after a short grace it hurts.
    pub trespass: f32,
    /// Kills since the last death (versus killstreaks).
    pub streak: u16,
    pub streak_progress: u16,
    /// Earned, unused killstreak rewards, oldest first (ids of `killstreak::reward`, 0 = empty).
    pub rewards: [u8; crate::killstreak::STACK],
    /// The killstreaks this player's class carries.
    pub streaks: [u8; 3],
    /// Which part the hit being applied right now struck (see [`part`]), for kill credits.
    pub last_hit: u8,
    /// Health left in each limb: left arm, right arm, left leg, right leg.
    pub limb_hp: [f32; 4],
    /// Limbs shot off this life (see [`limb`]).
    pub lost: u8,
    /// Seconds a grenade has been cooking in hand (pin pulled), if one is.
    pub cooking: Option<f32>,
    /// Seconds until the next melee strike, and the button state last frame.
    pub melee: f32,
    pub melee_latch: bool,
    /// A reload press can start a reload or put a grenade pin back once.
    pub reload_held: bool,
    /// What they are walking (or flying) about as: see [`crate::forge::form`].
    pub form: u8,
}

/// Where a hit landed.
pub mod part {
    pub const HEAD: u8 = 0;
    pub const TORSO: u8 = 1;
    pub const LEFT_ARM: u8 = 2;
    pub const RIGHT_ARM: u8 = 3;
    pub const LEFT_LEG: u8 = 4;
    pub const RIGHT_LEG: u8 = 5;
    /// Not a body part: an explosion.
    pub const BLAST: u8 = 6;

    /// Damage multiplier for a hit on this part.
    pub fn multiplier(part: u8) -> f32 {
        match part {
            HEAD => 2.5,
            LEFT_ARM | RIGHT_ARM => 0.7,
            LEFT_LEG | RIGHT_LEG => 0.75,
            _ => 1.0,
        }
    }
}

/// Bits of [`Player::lost`].
pub mod limb {
    pub const LEFT_ARM: u8 = 1;
    pub const RIGHT_ARM: u8 = 2;
    pub const LEFT_LEG: u8 = 4;
    pub const RIGHT_LEG: u8 = 8;
    pub const ARMS: u8 = LEFT_ARM | RIGHT_ARM;
    pub const LEGS: u8 = LEFT_LEG | RIGHT_LEG;

    /// The limb bit for a [`super::part`], if it is a limb.
    pub fn of_part(part: u8) -> Option<u8> {
        (super::part::LEFT_ARM..=super::part::RIGHT_LEG).contains(&part).then(|| 1 << (part - super::part::LEFT_ARM))
    }

    /// Spread multiplier from missing arms.
    pub fn aim_penalty(lost: u8) -> f32 {
        [1.0, 1.7, 2.6][(lost & ARMS).count_ones() as usize]
    }

    /// Movement multiplier from missing legs.
    pub fn speed_penalty(lost: u8) -> f32 {
        [1.0, 0.62, 0.38][(lost & LEGS).count_ones() as usize]
    }
}

/// How much a limb can take before it comes off.
pub const LIMB_HP: f32 = 45.0;

/// Applies damage to a limb; returns true if it just came off.
pub fn wound_limb(player: &mut Player, part: u8, amount: f32, by: u8, fx: &mut MessageWriter<FxEvent>) -> bool {
    let Some(bit) = limb::of_part(part) else {
        return false;
    };
    let slot = (part - part::LEFT_ARM) as usize;
    if player.lost & bit != 0 {
        return false;
    }
    player.limb_hp[slot] -= amount;
    if player.limb_hp[slot] > 0.0 {
        return false;
    }
    player.lost |= bit;
    fx.write(FxEvent::LimbLost { player: player.id, limb: bit, by });
    true
}

impl Player {
    pub fn new(id: u8, name: impl Into<String>, team: u8) -> Self {
        Self {
            id,
            name: name.into(),
            team,
            respawn: 0.0,
            watch_hold: 0.0,
            choice_hold: 0.0,
            calm: 0.0,
            life: 0.0,
            kills: 0,
            deaths: 0,
            down_used: false,
            second_chance: false,
            ready: false,
            perk: 0,
            gear: 0,
            gear_left: 0,
            gear_latch: false,
            loadout: None,
            burn: 0.0,
            burn_time: 0.0,
            burn_by: None,
            flags: 0,
            ping: 0,
            protect: 0.0,
            trespass: 0.0,
            streak: 0,
            streak_progress: 0,
            rewards: [0; crate::killstreak::STACK],
            streaks: crate::killstreak::DEFAULT_STREAKS,
            last_hit: part::TORSO,
            limb_hp: [LIMB_HP; 4],
            lost: 0,
            cooking: None,
            melee: 0.0,
            melee_latch: false,
            reload_held: false,
            form: crate::forge::form::ROBOT,
        }
    }

    pub fn stance(&self) -> u8 {
        self.flags & flags::STANCE
    }
}

/// A versus-mode class: two weapons with their attachments, a perk and a piece of gear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loadout {
    pub primary: u8,
    pub secondary: u8,
    pub perk: u8,
    pub gear: u8,
    /// Attachments for the primary and secondary. `None` keeps whatever the weapons have fitted.
    pub parts: Option<[[u8; oz_core::arsenal::SLOT_COUNT]; 2]>,
    /// Up to three killstreaks (ids of `killstreak::reward`; zeros = the defaults).
    pub streaks: [u8; 3],
}

/// Looks up the active perk's effect, if any.
pub fn perk(catalog: &Catalog, player: &Player) -> Option<PerkEffect> {
    catalog.perks.get(player.perk as usize).map(|perk| perk.effect)
}

/// Kilograms a player carries right now: the gun in hand, one gun slung (the heaviest
/// other one owned, so a shop game's whole armoury never counts), the gear still left and
/// the perk's armour. Runs wherever movement does - on the host for bots, in prediction
/// for the local player - from replicated state, so both agree.
pub fn carried(catalog: &Catalog, player: &Player, arsenal: &Arsenal) -> f32 {
    let weight = |index: usize| {
        catalog.weapons.get(index).zip(arsenal.weapons.get(index)).filter(|(_, state)| state.owned).map_or(0.0, |(def, state)| carried_weight(def, &state.equipped, &catalog.attachments))
    };
    let held = arsenal.current as usize;
    let slung = (0..arsenal.weapons.len()).filter(|i| *i != held).map(weight).fold(0.0, f32::max);
    weight(held) + slung + catalog.load(&[], player.perk, player.gear, player.gear_left)
}

/// Movement speed multiplier for what a player carries (see [`oz_core::arsenal::load_speed`]).
pub fn load_factor(catalog: &Catalog, player: &Player, arsenal: &Arsenal) -> f32 {
    load_speed(carried(catalog, player, arsenal))
}

/// Equips a loadout: exactly the two chosen weapons, full ammo, fresh gear.
pub fn apply_loadout(catalog: &Catalog, player: &mut Player, arsenal: &mut Arsenal, loadout: Loadout) {
    // One primary and one secondary (a sidearm or a launcher), never two primaries.
    let class = |index: u8| catalog.weapons.get(index as usize).map(|w| w.class);
    let (Some(primary), Some(secondary)) = (class(loadout.primary), class(loadout.secondary)) else {
        return;
    };
    if primary.secondary() || !secondary.secondary() {
        return;
    }
    for (index, weapon) in arsenal.weapons.iter_mut().enumerate() {
        weapon.owned = index as u8 == loadout.primary || index as u8 == loadout.secondary;
    }
    // Fit the class's parts; anything that does not fit that gun falls back to its default.
    if let Some(parts) = loadout.parts {
        for (which, index) in [loadout.primary, loadout.secondary].into_iter().enumerate() {
            let (Some(def), Some(weapon)) = (catalog.weapons.get(index as usize), arsenal.weapons.get_mut(index as usize)) else {
                continue;
            };
            for slot in 0..oz_core::arsenal::SLOT_COUNT {
                let wanted = parts[which][slot];
                let fits = oz_core::arsenal::options(def, &catalog.attachments, slot).iter().any(|(i, ..)| *i == wanted as usize);
                weapon.equipped[slot] = if fits { wanted } else { def.defaults[slot] };
            }
        }
    }
    player.perk = loadout.perk.min(catalog.perks.len().saturating_sub(1) as u8);
    player.streaks = crate::killstreak::chosen(loadout.streaks);
    player.gear = loadout.gear.min(catalog.gear.len().saturating_sub(1) as u8);
    arsenal.current = loadout.primary;
    refill(catalog, player, arsenal);
}

/// Full magazines, full reserves and fresh gear, as on every spawn.
pub fn refill(catalog: &Catalog, player: &mut Player, arsenal: &mut Arsenal) {
    for (weapon, def) in arsenal.weapons.iter_mut().zip(&catalog.weapons) {
        if weapon.owned {
            weapon.ammo = tuned(catalog, player, def, weapon).mag;
            weapon.reserve = weapon.reserve.max(def.reserve);
        }
    }
    arsenal.reload = 0.0;
    arsenal.burst = 0;
    player.gear_left = gear_count(catalog, player);
}

/// A gun's numbers with its parts and what the player's perk does to them.
pub fn tuned(catalog: &Catalog, player: &Player, def: &oz_core::arsenal::WeaponDef, state: &oz_core::arsenal::WeaponState) -> oz_core::arsenal::Resolved {
    let mut stats = resolve(def, state, &catalog.attachments);
    match perk(catalog, player) {
        Some(PerkEffect::Reload(scale)) => stats.reload *= scale,
        Some(PerkEffect::Spread(scale)) => stats.spread *= scale,
        Some(PerkEffect::Recoil(scale)) => stats.recoil *= scale,
        Some(PerkEffect::Demolition(scale)) if stats.splash > 0.0 => stats.damage *= scale,
        Some(effect) => stats.mag = effect.magazine(stats.mag),
        None => {}
    }
    stats
}

/// How much harder this player's grenades and mines hit.
pub fn demolition(catalog: &Catalog, player: &Player) -> f32 {
    match perk(catalog, player) {
        Some(PerkEffect::Demolition(scale)) => scale,
        _ => 1.0,
    }
}

/// Unseen by anything that aims itself.
pub fn cold(catalog: &Catalog, player: &Player) -> bool {
    matches!(perk(catalog, player), Some(PerkEffect::ColdBlooded))
}

/// Pieces of gear a player starts each life with: the gear's own count, plus Bandolier's.
pub fn gear_count(catalog: &Catalog, player: &Player) -> u8 {
    let extra = match perk(catalog, player) {
        Some(PerkEffect::ExtraGear(n)) => n,
        _ => 0,
    };
    catalog.gear.get(player.gear as usize).map_or(0, |gear| gear.count.saturating_add(extra))
}

/// How far this player's footsteps carry, as a fraction: Dead Silence all but mutes them.
pub fn footstep_volume(catalog: &Catalog, perk_index: u8) -> f32 {
    match catalog.perks.get(perk_index as usize).map(|p| p.effect) {
        Some(PerkEffect::Quiet) => 0.2,
        _ => 1.0,
    }
}

/// Vault and ladder speed multiplier (Free Runner).
pub fn climb_speed(catalog: &Catalog, player: &Player) -> f32 {
    match perk(catalog, player) {
        Some(PerkEffect::Climber(scale)) => scale,
        _ => 1.0,
    }
}

/// Seconds out of a fight before health comes back, and how fast it does (per second).
pub fn regen(catalog: &Catalog, player: &Player) -> (f32, f32) {
    match perk(catalog, player) {
        Some(PerkEffect::Regen(scale)) if scale > 0.0 => (REGEN_DELAY / scale, REGEN_RATE * scale),
        _ => (REGEN_DELAY, REGEN_RATE),
    }
}

/// Health regeneration: it starts this long after the last hit, at this rate.
pub const REGEN_DELAY: f32 = 5.0;
pub const REGEN_RATE: f32 = 9.0;

/// Hurts a player and handles the kill: score, feed, hit marker. Returns true on a kill.
/// `attacker` is (name, team, id).
pub fn damage_player(health: &mut Health, victim: &mut Player, amount: f32, attacker: Option<(&str, u8, u8)>, state: &mut MatchState, fx: &mut MessageWriter<FxEvent>) -> bool {
    damage_with_reward_credit(health, victim, amount, attacker, true, state, fx)
}

pub(crate) fn damage_with_reward_credit(
    health: &mut Health,
    victim: &mut Player,
    amount: f32,
    attacker: Option<(&str, u8, u8)>,
    earns_reward: bool,
    state: &mut MatchState,
    fx: &mut MessageWriter<FxEvent>,
) -> bool {
    damage(health, victim, amount, attacker, earns_reward, true, state, fx)
}

#[allow(clippy::too_many_arguments)]
fn damage(
    health: &mut Health,
    victim: &mut Player,
    mut amount: f32,
    attacker: Option<(&str, u8, u8)>,
    mut earns_reward: bool,
    impact: bool,
    state: &mut MatchState,
    fx: &mut MessageWriter<FxEvent>,
) -> bool {
    if !health.alive() || state.phase == Phase::Lobby || (victim.protect > 0.0 && attacker.is_some()) {
        return false;
    }
    // Behind armour, only losing the vehicle hurts (its seats are emptied first).
    if !crate::war::crew::exposed(state, victim.id) {
        return false;
    }
    // Custom games: how hard this hit counts, if it counts.
    if state.custom.law.on {
        if state.custom.law.damage <= 0.0 {
            return false;
        }
        let bullet = impact && victim.last_hit != part::BLAST && !state.custom.melee;
        amount *= crate::custom::play::hit_scale(state, attacker.map(|a| a.2), victim.id, victim.last_hit == part::HEAD, bullet);
        if amount <= 0.0 {
            return false;
        }
        if let Some((_, _, by)) = attacker.filter(|a| a.2 != victim.id && a.1 != victim.team)
            && state.custom.law.vampire > 0.0
        {
            let owed = amount.min(health.hp) * state.custom.law.vampire;
            state.custom.owed.push((by, owed));
        }
    }
    health.hp -= amount;
    victim.calm = 0.0;
    if impact {
        fx.write(FxEvent::hurt(victim.id, amount, health.max));
    }
    if !health.alive() && crate::revival::try_down(state, victim, health, attacker, earns_reward) {
        fx.write(FxEvent::tell(victim.id, "SYSTEMS FAILING - FIGHT ON WITH YOUR SIDEARM"));
        if let Some((_, _, id)) = attacker {
            fx.write(FxEvent::HitMarker { player: id, kill: false, head: victim.last_hit == part::HEAD });
        }
        return false;
    }
    let killed = !health.alive();
    let mut downer = None;
    if killed {
        if let Some(index) = state.downed.iter().position(|downed| downed.player == victim.id) {
            let downed = state.downed.swap_remove(index);
            if attacker.is_none() {
                victim.last_hit = downed.body_part;
                earns_reward = downed.earns_reward;
                downer = downed.attacker;
            }
        }
        victim.deaths += 1;
        victim.burn_time = 0.0;
        victim.streak = 0;
        victim.streak_progress = 0;
    }
    let blame = attacker.or_else(|| downer.as_ref().map(|(name, team, id)| (name.as_str(), *team, *id)));
    if killed && state.custom.law.on {
        let melee = state.custom.melee;
        state.custom.fallen.push(crate::custom::Fallen { victim: victim.id, by: blame.map(|b| b.2), melee });
    }
    if let Some((name, team, id)) = blame {
        if impact || killed {
            fx.write(FxEvent::HitMarker { player: id, kill: killed, head: victim.last_hit == part::HEAD });
        }
        if killed && id != victim.id {
            // Objective modes score points and rounds, not kills.
            let own_side = team == victim.team;
            if state.obj.kind == crate::objective::kind::NONE && state.custom.law.kills_score {
                let score = &mut state.scores[(team as usize).min(1)];
                *score = if own_side { score.saturating_sub(1) } else { *score + 1 };
            }
            if own_side {
                // Friendly fire: nothing to be proud of.
            } else if earns_reward {
                state.credits.push(id);
            } else {
                state.support_credits.push(id);
            }
            fx.write(FxEvent::notice(format!("{name}  >  {}", victim.name)));
            fx.write(FxEvent::Killed { victim: victim.id, by: id, head: victim.last_hit == part::HEAD, blast: victim.last_hit == part::BLAST });
        }
    }
    killed
}

/// The player entity controlled by this machine's keyboard / gamepad.
#[derive(Component)]
pub struct LocalPlayer;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReloadMode {
    #[default]
    OnEmpty,
    OnTrigger,
    Manual,
}

/// What a player wants to do this frame. Produced by the client's input layer
/// (or a bot), replicated to the host, consumed by movement and weapons.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerInput {
    /// x = strafe right, y = forward; length <= 1.
    pub movement: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub buttons: u8,
    /// Desired weapon slot.
    pub weapon: u8,
    /// See [`stance`].
    pub stance: u8,
    /// Leaning around cover: -1 left, 0 upright, 1 right.
    pub lean: i8,
    /// In cover (presentation): 0 = no; otherwise 1 + 2 x the direction out of the wall in
    /// eighths of a turn (see [`cover_yaw`]). Others see your back against the wall.
    pub cover: u8,
    /// Flashlight on: everyone sees the beam (and hostiles see you further off in the dark).
    pub light: bool,
    /// Use held down (planting or defusing a bomb).
    #[serde(default)]
    pub interact: bool,
    /// Down and watching the kill cam: the respawn waits for it to end (or be skipped), for
    /// at most [`KILLCAM_HOLD`] seconds past the respawn delay.
    #[serde(default)]
    pub watching: bool,
    /// Down in a battle and still deciding where to come back: the respawn waits for that, for
    /// at most [`CHOICE_HOLD`] seconds past the respawn delay.
    #[serde(default)]
    pub choosing: bool,
    #[serde(default)]
    pub reload_mode: ReloadMode,
    /// Magnification selection on optics with more than one setting.
    #[serde(default)]
    pub zoom_step: u8,
    /// The pause menu is open. When every human in the match has it open, the match pauses.
    #[serde(default)]
    pub paused: bool,
}

/// Mechanical aim movement from firing. Controllers apply this to their look
/// input before sending the next frame of yaw and pitch.
#[derive(Default)]
pub struct AimRecoil {
    shots: Option<u32>,
    climb: oz_core::handling::Climb,
}

impl AimRecoil {
    pub fn step(
        &mut self,
        shots: u32,
        weapon: u8,
        strength: impl FnOnce() -> Option<(oz_core::arsenal::GunClass, f32)>,
        stance: u8,
        aiming: bool,
        dt: f32,
        (mut look, pull_down): (Vec2, f32),
    ) -> Vec2 {
        let fired = self.shots.map_or(0, |seen| shots.saturating_sub(seen)).min(4);
        self.shots = Some(shots);
        if fired > 0 && let Some((class, strength)) = strength() {
            let kick = oz_core::arsenal::shot_kick(class, strength, self::stance::recoil(stance), aiming);
            for _ in 0..fired {
                self.climb.shot(kick, weapon as f32 * 1.37 + 0.4);
            }
        }
        let by = self.climb.step(dt);
        look += Vec2::new(by.x, -by.y);
        if look.y > 0.0 && pull_down > 0.0 {
            self.climb.pulled(pull_down);
        }
        look
    }
}

/// Authority: the match pauses while every human in it has the pause menu open (bots never
/// pause, and a match with nobody in it never does).
pub fn everyone_paused(mut state: ResMut<MatchState>, players: Query<(&PlayerInput, Has<crate::bots::Bot>)>) {
    let mut humans = players.iter().filter(|(_, bot)| !bot).peekable();
    let paused = humans.peek().is_some() && humans.all(|(input, _)| input.paused);
    if state.paused != paused {
        state.paused = paused;
    }
}

/// Longest a respawn waits past its delay for a kill cam to finish.
pub const KILLCAM_HOLD: f32 = 8.0;

/// Longest somebody can take to decide where to come back in a battle, past the respawn delay.
/// Their own game sends them off by itself before that; this is for one that does not.
pub const CHOICE_HOLD: f32 = 60.0;

/// The facing (yaw) of a body with its back to the wall, from [`PlayerInput::cover`].
pub fn cover_yaw(code: u8) -> Option<f32> {
    (code & 1 != 0).then_some(((code >> 1) & 7) as f32 * std::f32::consts::FRAC_PI_4)
}

/// [`PlayerInput::cover`] for a wall whose face points along `normal` (horizontal).
pub fn cover_code(normal: Vec3) -> u8 {
    let yaw = f32::atan2(-normal.x, -normal.z);
    let eighth = (yaw / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.0) as u8;
    1 | (eighth << 1)
}

impl PlayerInput {
    pub fn brace_support(&self, speed: f32, grounded: bool) -> oz_core::arsenal::BraceSupport {
        use oz_core::arsenal::BraceSupport;
        if !grounded || speed > 0.65 || !self.held(buttons::AIM) || self.held(buttons::BLIND) {
            BraceSupport::None
        } else if self.cover != 0 || self.stance == stance::PRONE {
            BraceSupport::Firm
        } else if self.stance == stance::CROUCH {
            BraceSupport::Crouched
        } else {
            BraceSupport::None
        }
    }

    pub fn held(&self, button: u8) -> bool {
        self.buttons & button != 0
    }

    pub fn look(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    pub fn aim_dir(&self) -> Vec3 {
        self.look() * Vec3::NEG_Z
    }

    pub fn eye(&self) -> f32 {
        stance::eye(self.stance)
    }
}

/// Kinematic body state for a walking character.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Mover {
    pub vertical: f32,
    /// Coming down on a parachute.
    pub chute: bool,
    pub grounded: bool,
    /// Horizontal speed last frame (for footsteps and view bob).
    pub speed: f32,
    /// Going over an obstacle right now.
    pub vault: Option<Vault>,
    /// Where the body was last frame (to measure remote players' speed on the host).
    pub last: Vec3,
    /// On a ladder right now (for the climbing animation).
    pub climbing: bool,
    /// The stance in force and how long it has held: changes are rate limited so a body
    /// cannot flicker up and down to dodge shots (see [`limit_stance`]).
    pub stance_was: u8,
    pub stance_age: f32,
    /// Seconds before the next jump is allowed (no bunny hopping).
    pub jump_cd: f32,
    /// Speed a pad threw this body at (or a WARDEN is flying at); wears off.
    pub push: Vec3,
    /// Seconds before a teleporter takes this body again.
    pub pad_rest: f32,
    /// A teleporter turned this body to face this way; whoever steers it takes it from here.
    pub turned: Option<f32>,
    /// The last spot it stood with room round it, and how long it has been jammed since (see
    /// [`Jam`]).
    pub safe: Option<Vec3>,
    pub jammed: f32,
    pub safe_check: f32,
    pub last_at: Vec3,
}

/// Ways a body ends up where it should not be, and how long each is put up with before it is
/// put back where it last stood with room round it. Nothing should ever get in these fixes; if
/// something does, it must not end anybody's run.
struct Jam;

impl Jam {
    /// Inside something solid, up in the cliffs, off the map or out of the husks' reach.
    const WEDGED: f32 = 1.5;
    /// Trying to walk with nowhere at all to go.
    const BOXED_IN: f32 = 3.0;
}

/// Seconds a stance must hold before it can change again.
pub const STANCE_HOLD: f32 = 0.3;

/// Rate limits stance changes for everyone (on the authority this covers remote players
/// too): a change inside [`STANCE_HOLD`] of the last one is held back until it is allowed.
pub fn limit_stance(time: Res<Time>, state: Res<MatchState>, mut players: Query<(&mut PlayerInput, &mut Mover, &Health, &Player)>) {
    let dt = sim_dt(&time);
    for (mut input, mut mover, health, player) in &mut players {
        // Nobody drops to a crouch or flat on their front in mid-jump: the stance waits for
        // the landing. (Vaults set their own stance; ladders count as footing.)
        if health.alive() && mover.vault.is_none() && !mover.grounded && !mover.climbing {
            input.stance = mover.stance_was;
        }
        // No legs: crawl. One leg: no standing up.
        if health.alive() {
            if state.is_downed(player.id) {
                input.stance = stance::PRONE;
                mover.stance_was = stance::PRONE;
                mover.stance_age = 0.0;
                continue;
            }
            if player.lost & limb::LEGS == limb::LEGS {
                input.stance = stance::PRONE;
            } else if player.lost & limb::LEGS != 0 && input.stance == stance::STAND {
                input.stance = stance::CROUCH;
            }
        }
        mover.stance_age += dt;
        mover.jump_cd = (mover.jump_cd - dt).max(0.0);
        if !health.alive() {
            mover.stance_was = stance::STAND;
            continue;
        }
        if input.stance != mover.stance_was {
            if mover.stance_age >= STANCE_HOLD {
                mover.stance_was = input.stance;
                mover.stance_age = 0.0;
            } else {
                input.stance = mover.stance_was;
            }
        }
    }
}

/// Authority: remote players move on their own machines, so measure how fast they are going
/// here (hip-fire bloom and footsteps depend on it).
pub fn measure_remote_speed(time: Res<Time>, mut players: Query<(&Transform, &mut Mover), (Without<LocalPlayer>, Without<Bot>)>) {
    let dt = sim_dt(&time).max(1e-4);
    for (transform, mut mover) in &mut players {
        let moved = (transform.translation - mover.last).xz().length() / dt;
        let moved = if moved > 30.0 { 0.0 } else { moved };
        mover.speed += (moved - mover.speed) * (1.0 - (-dt * 8.0).exp());
        mover.grounded = true;
        mover.last = transform.translation;
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Health {
    pub hp: f32,
    pub max: f32,
}

impl Health {
    pub fn full(max: f32) -> Self {
        Self { hp: max, max }
    }

    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }

    pub fn fraction(&self) -> f32 {
        if self.max > 0.0 { (self.hp / self.max).clamp(0.0, 1.0) } else { 0.0 }
    }
}

/// A player's weapons and firing state.
#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Arsenal {
    /// One entry per catalog weapon.
    pub weapons: Vec<WeaponState>,
    pub current: u8,
    pub cooldown: f32,
    /// The gun last put away before it could fire again, and the seconds it still needs.
    pub resting: (u8, f32),
    /// Seconds of reload remaining; 0 = not reloading.
    pub reload: f32,
    /// Total length of the reload in progress (for animation).
    pub reload_total: f32,
    /// The reload started on an empty gun (the action must be worked).
    pub reload_empty: bool,
    /// Rounds left in the current burst.
    pub burst: u8,
    /// Trigger was held last frame (semi-auto gating).
    pub trigger: bool,
    /// Total shots fired; the client watches this to play recoil and action animations.
    pub shots: u32,
    /// Seconds an unsuppressed shot keeps you on enemy radar.
    pub loud: f32,
}

impl Arsenal {
    pub fn state(&self) -> Option<&WeaponState> {
        self.weapons.get(self.current as usize)
    }

    pub fn owns(&self, weapon: usize) -> bool {
        self.weapons.get(weapon).is_some_and(|w| w.owned)
    }

    /// The next usable owned weapon if the current one has no ammunition anywhere.
    pub fn backup_on_empty(&self, defs: &[WeaponDef]) -> Option<u8> {
        let usable = |(def, weapon): (&WeaponDef, &WeaponState)| {
            weapon.owned && (weapon.ammo > 0 || weapon.reserve > 0 || def.infinite_reserve || def.mag == 0)
        };
        let current = usize::from(self.current);
        if defs.get(current).zip(self.state()).is_some_and(usable) {
            return None;
        }
        defs.iter().zip(&self.weapons).position(usable).and_then(|index| u8::try_from(index).ok())
    }

    pub fn reload_progress(&self) -> Option<f32> {
        (self.reload > 0.0 && self.reload_total > 0.0)
            .then(|| (1.0 - self.reload / self.reload_total).clamp(0.0, 1.0))
    }
}

/// Can a body of `height` with its feet at `feet` stand at (x, z)?
pub fn can_stand(map: &GameMap, statics: &StaticWorld, solids: &crate::around::Solids<Without<Player>>, x: f32, z: f32, feet: f32, height: f32) -> bool {
    let ground = map.height(x, z);
    // Walking further out to sea is blocked, walking back up the beach never is; where the
    // water is deadly, anybody may fall in.
    let wade_limit = map.water - WADE_DEPTH;
    (map.recipe.layout.drowns() || ground >= wade_limit || ground >= feet - 0.02 || statics.support(x, z, feet) >= wade_limit) && has_room(map, statics, solids, x, z, feet, height)
}

/// Out of its depth: whoever came down in the sea (nobody walks in this far) has to swim.
pub fn afloat(map: &GameMap, statics: &StaticWorld, feet: Vec3) -> bool {
    let deep = map.water - WADE_DEPTH;
    // (Where the water is the end of you, nobody swims.)
    !map.recipe.layout.drowns() && feet.y <= deep + 0.05 && map.height(feet.x, feet.z) < deep && statics.support(feet.x, feet.z, feet.y) < deep
}

/// Whether nothing solid is in the way of a body there, however deep the water.
fn has_room(map: &GameMap, statics: &StaticWorld, solids: &crate::around::Solids<Without<Player>>, x: f32, z: f32, feet: f32, height: f32) -> bool {
    if !map.in_bounds(x, z) {
        return false;
    }
    if statics.blocked(x, z, feet, height, BODY_RADIUS) {
        return false;
    }
    solids.near(Vec2::new(x, z), BODY_RADIUS).all(|b| {
        !(feet + height > b.bottom() && feet + oz_core::collide::STEP < b.top() && b.touches(x, z, BODY_RADIUS))
    })
}

/// If a body at `feet` overlaps a solid (a door leaf that just swung onto it, say), the
/// nearest spot just clear of that solid's faces where it can stand. `None` when it is
/// already free (or there is nowhere better).
pub fn depenetrate(map: &GameMap, statics: &StaticWorld, solids: &crate::around::Solids<Without<Player>>, feet: Vec3, height: f32) -> Option<Vec3> {
    let mut candidates: Vec<Vec3> = Vec::new();
    for solid in solids.near(feet.xz(), BODY_RADIUS) {
        // (One standing at an angle: worked out as if it were square, and turned back.)
        let c = solid.center;
        let turn = |p: Vec3, yaw: f32| {
            let d = oz_core::collide::turned(Vec2::new(p.x - c.x, p.z - c.z), yaw);
            Vec3::new(c.x + d.x, p.y, c.z + d.y)
        };
        let feet = turn(feet, -solid.yaw);
        if !crate::breakables::body_overlaps(feet, height, BODY_RADIUS, c - Vec3::Y * solid.half.y, solid.half) {
            continue;
        }
        for extra in [0.03, 0.3, 0.6] {
            let (dx, dz) = (solid.half.x + BODY_RADIUS + extra, solid.half.z + BODY_RADIUS + extra);
            let beside = [Vec3::new(c.x - dx, feet.y, feet.z), Vec3::new(c.x + dx, feet.y, feet.z), Vec3::new(feet.x, feet.y, c.z - dz), Vec3::new(feet.x, feet.y, c.z + dz)];
            // Round the corners, for a body with a wall on its other side.
            let corners = [(-dx, -dz), (dx, -dz), (-dx, dz), (dx, dz)].map(|(x, z)| Vec3::new(c.x + x, feet.y, c.z + z));
            candidates.extend(beside.into_iter().chain(corners).map(|p| turn(p, solid.yaw)));
        }
    }
    if candidates.is_empty() {
        // Inside the map's own geometry (a wall, a piece of furniture) by more than a skin:
        // out to the nearest spot around it where the body fits.
        let low = height.min(stance::height(stance::CROUCH)) - 0.1;
        if !statics.blocked(feet.x, feet.z, feet.y + 0.05, low, 0.18) {
            return None;
        }
        for ring in 1..=5 {
            let r = ring as f32 * 0.2;
            for k in 0..12 {
                let a = k as f32 * std::f32::consts::TAU / 12.0;
                let x = feet.x + a.cos() * r;
                let z = feet.z + a.sin() * r;
                let y = ground_under(map, statics, x, z, feet.y + 0.3);
                if (y - feet.y).abs() < 0.6 && can_stand(map, statics, solids, x, z, y, low + 0.1) {
                    return Some(Vec3::new(x, y, z));
                }
            }
        }
        return None;
    }
    candidates.sort_by(|a, b| a.distance_squared(feet).total_cmp(&b.distance_squared(feet)));
    // Never through a wall to get there, however thin.
    let open = |to: Vec3| {
        let steps = (to.distance(feet) / 0.1).ceil().max(1.0) as usize;
        (1..=steps).map(|i| feet.lerp(to, i as f32 / steps as f32)).all(|p| !statics.blocked(p.x, p.z, p.y, height, 0.18))
    };
    candidates.into_iter().find(|p| can_stand(map, statics, solids, p.x, p.z, p.y, height) && open(*p))
}

/// How fast (m/s) a body overlapping something is pushed out of it.
pub const DEPENETRATE_SPEED: f32 = 6.0;

/// What a walker stands on at (x, z): terrain, shallow sea floor, or a floor / step / crate.
pub fn ground_under(map: &GameMap, statics: &StaticWorld, x: f32, z: f32, feet: f32) -> f32 {
    map.height(x, z).max(map.water - WADE_DEPTH).max(statics.support(x, z, feet))
}

/// Moves every player this machine controls: its own (movement is
/// owner-authoritative so it always feels instant) and, on the authority, bots.
///
/// Standing up needs headroom: under a low ceiling, a stairway or a beam
/// overhead in mid-jump you stay down until there is room.
fn headroom(statics: &StaticWorld, feet: Vec3, input: &mut PlayerInput) {
    let fits = |stance: u8| !statics.blocked(feet.x, feet.z, feet.y + 0.5, stance::height(stance) - 0.5, BODY_RADIUS * 0.7);
    if let Some(room) = (input.stance..=stance::PRONE).find(|s| fits(*s))
        && room != input.stance
    {
        input.stance = room;
    }
}

/// Applies [`headroom`] to stances chosen after movement (bots decide later
/// in the tick), so nobody shoots or is drawn standing with their head in a ceiling.
pub fn enforce_headroom(statics: Res<Statics>, mut players: Query<(&Transform, &mut PlayerInput, &Health)>) {
    for (transform, mut input, health) in &mut players {
        if health.alive() {
            headroom(&statics, transform.translation, &mut input);
        }
    }
}

/// How close two robots' middles may come (a little more than two bodies, so they never
/// stand inside each other).
pub const BODY_GAP: f32 = BODY_RADIUS * 2.0 + 0.06;

/// Robots are solid to one another: the ones this machine moves are eased apart from every
/// other standing robot they overlap (never into a wall or a cliff), so squadmates no longer walk into,
/// through or on top of each other. Bots give way fully; a player is only nudged.
pub fn separate_robots(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    rules: Res<Rules>,
    mut robots: Query<(Entity, &mut Transform, &Health, Option<&Mover>, Has<crate::bots::Bot>, Has<LocalPlayer>, &Player)>,
    state: Res<MatchState>,
    mut bodies: Local<Vec<(Entity, Vec3)>>,
) {
    let dt = sim_dt(&time);
    // (Builders fly through everything, each other too.)
    if dt <= 0.0 || rules.forging {
        return;
    }
    bodies.clear();
    bodies.extend(robots.iter().filter(|(_, _, h, .., p)| h.alive() && state.war.seat(p.id).is_none()).map(|(e, t, ..)| (e, t.translation)));
    for (entity, mut transform, health, mover, bot, local, player) in &mut robots {
        if state.war.seat(player.id).is_some() || !(bot || local) || !health.alive() || mover.is_none_or(|m| m.vault.is_some() || m.climbing) {
            continue;
        }
        let me = transform.translation;
        let mut push = Vec2::ZERO;
        for &(other, at) in bodies.iter() {
            if other == entity || (at.y - me.y).abs() > 1.6 {
                continue;
            }
            let apart = (me - at).xz();
            let distance = apart.length();
            if distance >= BODY_GAP {
                continue;
            }
            // Exactly on top of each other: split them by who is who.
            let away = if distance > 1e-3 { apart / distance } else { Vec2::from_angle(entity.index_u32() as f32 * 2.399) };
            push += away * (BODY_GAP - distance);
        }
        if push == Vec2::ZERO {
            continue;
        }
        let rate = if bot { 12.0 } else { 6.0 };
        let step = push.clamp_length_max(0.5) * (dt * rate).min(1.0);
        // Along each axis on its own, so a body against a wall slides along it.
        for axis in [Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y)] {
            let to = transform.translation + Vec3::new(axis.x, 0.0, axis.y);
            // (Nor up into the rock: nobody is shoved through the foot of a cliff.)
            if map.in_bounds(to.x, to.z) && !statics.blocked(to.x, to.z, to.y, 1.0, BODY_RADIUS * 0.9) && !map.cliff_stops(transform.translation.xz(), to.xz(), to.y) {
                transform.translation = to;
            }
        }
    }
}

pub fn move_players(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    content: Res<Content>,
    mut players: Query<(&mut Transform, &mut PlayerInput, &mut Mover, &Health, &Player, &Arsenal), Or<(With<LocalPlayer>, With<Bot>)>>,
    solids: crate::around::Solids<Without<Player>>,
    state: Res<MatchState>,
    perches: Option<Res<Perches>>,
    rules: Res<Rules>,
    pads: Option<Res<crate::custom::pads::Pads>>,
) {
    let dt = sim_dt(&time);
    let pads = pads.as_deref();
    let (gravity, jump) = match rules.custom.as_ref().filter(|_| !rules.forging) {
        Some(v) => (GRAVITY * v.value(crate::custom::Opt::Gravity), JUMP_SPEED * v.value(crate::custom::Opt::Jump).sqrt()),
        None => (GRAVITY, JUMP_SPEED),
    };
    let battle = rules.battle;
    let perches = perches.as_deref().filter(|_| map.horde.is_some());
    // Horde: a vault may only land in an area that is open (no hopping the fence out of the
    // map, or past a door nobody has paid for).
    let open = map.horde.as_ref().map(|layout| (layout, layout.open_zones(state.horde.doors)));
    let allowed = |to: Vec3| open.is_none_or(|(layout, open)| !map.in_cliff(to) && layout.zone_of(to).is_some_and(|z| open & (1 << z) != 0)) && perches.is_none_or(|p| p.allows(to));
    for (mut transform, mut input, mut mover, health, player, arsenal) in &mut players {
        // A WARDEN flies, through anything; only the edge of the map, the ground and the
        // ceiling of the build space hold it.
        if player.form == crate::forge::form::WARDEN {
            let mut push = mover.push;
            let at = crate::forge::fly(transform.translation, &input, &mut push, input.held(buttons::SPRINT), dt);
            let edge = map.recipe.half_extent - 3.0;
            let (x, z) = (at.x.clamp(-edge, edge), at.z.clamp(-edge, edge));
            let low = map.height(x, z).max(map.water) + 0.15 - stance::eye(stance::STAND);
            transform.translation = Vec3::new(x, at.y.clamp(low, oz_core::forge::CEILING), z);
            transform.rotation = Quat::from_rotation_y(input.yaw);
            *mover = Mover { push, last: transform.translation, ..default() };
            continue;
        }
        // In a vehicle: carried along (see `war::vehicle`).
        if health.alive() && state.war.seat(player.id).is_some() {
            continue;
        }
        let bogged = if state.war.in_wire(transform.translation).is_some() { 0.38 } else { 1.0 };
        // Legless robots crawl; one leg short, they cannot stand.
        if player.lost & limb::LEGS == limb::LEGS {
            input.stance = stance::PRONE;
        } else if player.lost & limb::LEGS != 0 && input.stance == stance::STAND {
            input.stance = stance::CROUCH;
        }
        if !health.alive() {
            mover.speed = 0.0;
            mover.vault = None;
            mover.climbing = false;
            mover.push = Vec3::ZERO;
            // A body never hangs in the air: killed mid-jump, mid-vault or on a ladder, it
            // drops to the floor under it (a step or a deck, not the ground below them).
            let pos = transform.translation;
            let ground = ground_under(&map, &statics, pos.x, pos.z, pos.y);
            if pos.y > ground + 1e-3 {
                mover.grounded = false;
                mover.vertical = (mover.vertical - GRAVITY * dt).max(-30.0);
                transform.translation.y = (pos.y + mover.vertical * dt).max(ground);
            } else {
                mover.vertical = 0.0;
                mover.grounded = true;
            }
            continue;
        }
        // Mid-vault: follow the arc over the obstacle, nothing else.
        if let Some(mut vault) = mover.vault {
            vault.t += dt;
            let k = (vault.t / vault.duration).min(1.0);
            let ease = k * k * (3.0 - 2.0 * k);
            let mut pos = vault.from.lerp(vault.to, ease);
            // An arc that clears the top in the middle of the move.
            let lift = (vault.top + 0.12 - vault.from.y.max(vault.to.y)).max(0.0);
            pos.y += (k * std::f32::consts::PI).sin() * lift;
            // Never dip into the obstacle on the way over.
            // Eased in and out, so a tall obstacle never lifts the body a metre in one tick.
            let guard = ((k - 0.05) / 0.12).clamp(0.0, 1.0) * ((0.95 - k) / 0.12).clamp(0.0, 1.0);
            pos.y += (vault.top + 0.05 - pos.y).max(0.0) * guard;
            mover.speed = (pos - transform.translation).xz().length() / dt.max(1e-4);
            transform.translation = pos;
            input.stance = stance::CROUCH;
            mover.vertical = 0.0;
            mover.grounded = true;
            mover.vault = if k >= 1.0 { None } else { Some(vault) };
            if mover.vault.is_none() {
                input.stance = stance::STAND;
            }
            continue;
        }
        // Whatever went wrong, nobody stays stuck: back to where there was last room to stand.
        {
            let at = transform.translation;
            let height = stance::height(input.stance);
            // (As low as it is now: flat on the sill of a low window is a tight fit, not stuck.)
            let low = stance::height(stance::CROUCH).min(height);
            let room = |r: f32, height: f32| (0..8).filter(|k| {
                let q = at.xz() + Vec2::from_angle(*k as f32 * std::f32::consts::FRAC_PI_4) * r;
                can_stand(&map, &statics, &solids, q.x, q.y, at.y, height) && !map.cliff_stops(at.xz(), q, at.y)
            }).count();
            let gone = !at.is_finite() || at.y < map.height(at.x, at.z).min(map.water - WADE_DEPTH) - 2.0;
            let wedged = gone
                || !map.in_bounds(at.x, at.z)
                || statics.blocked(at.x, at.z, at.y + 0.05, low - 0.1, 0.18)
                || (mover.grounded && (map.in_cliff(at) || perches.is_some_and(|p| !p.allows(at))))
                || (!mover.grounded && !mover.climbing && at.distance_squared(mover.last_at) < 1e-8);
            let boxed = !wedged && !afloat(&map, &statics, at) && input.movement.length() > 0.3 && room(0.35, low) == 0;
            mover.last_at = at;
            mover.jammed = if wedged || boxed { mover.jammed + dt } else { 0.0 };
            mover.safe_check -= dt;
            if gone || mover.jammed > if wedged { Jam::WEDGED } else { Jam::BOXED_IN } {
                let spawn = Vec3::new(map.spawn.x, map.height(map.spawn.x, map.spawn.y), map.spawn.y);
                transform.translation = mover.safe.unwrap_or(spawn);
                mover.vertical = 0.0;
                mover.jammed = 0.0;
                mover.vault = None;
                continue;
            }
            if mover.jammed == 0.0 && mover.grounded && mover.safe_check <= 0.0 {
                mover.safe_check = 0.4;
                if room(0.6, height) >= 6 && can_stand(&map, &statics, &solids, at.x, at.z, at.y, stance::height(stance::STAND)) {
                    mover.safe = Some(at);
                }
            }
        }
        // Never stuck inside a pitched roof: nothing in there holds a body up or lets it out,
        // so anyone who got in is put back on top.
        let at = transform.translation;
        if let Some(top) = statics.roof_over(at.x, at.z, at.y) {
            transform.translation.y = top;
            mover.vertical = 0.0;
            mover.grounded = true;
        }
        // Never stuck inside a door leaf (or any other moving solid): one that swung or shut
        // onto this body pushes it out the shortest way to somewhere it can stand.
        // A firm shove, not a jump: at most a few centimetres a frame.
        if let Some(free) = depenetrate(&map, &statics, &solids, transform.translation, stance::height(input.stance)) {
            let at = transform.translation;
            transform.translation = at + (free - at).clamp_length_max(DEPENETRATE_SPEED * dt);
        }
        headroom(&statics, transform.translation, &mut input);
        let swims = afloat(&map, &statics, transform.translation);
        if swims {
            input.stance = stance::STAND;
        }
        // Jump at something low ahead (a wall, a sill, a crate): vault it instead.
        if mover.grounded && input.held(buttons::JUMP) && input.stance != stance::PRONE {
            let facing = Quat::from_rotation_y(input.yaw) * Vec3::NEG_Z;
            let wish = Quat::from_rotation_y(input.yaw) * Vec3::new(input.movement.x, 0.0, -input.movement.y);
            let dir = if wish.length() > 0.2 { wish } else { facing };
            if let Some((to, top)) = vault_target(&map, &statics, transform.translation, dir).filter(|(to, _)| allowed(*to)) {
                let from = transform.translation;
                let distance = to.xz().distance(from.xz());
                let quick = climb_speed(&content, player).max(0.5);
                let climb = (top + 0.12).max(from.y.max(to.y)) - from.y.min(to.y);
                let duration = (0.38 + distance * 0.12).max(climb / 1.8) / quick;
                mover.vault = Some(Vault { from, to, top, t: 0.0, duration });
                continue;
            }
        }
        let input = &*input;
        let wish = input.movement.clamp_length_max(1.0);
        let standing = input.stance == stance::STAND;
        let leaning = input.lean != 0;
        let limping = player.lost & limb::LEGS != 0;
        let sprinting = standing && !leaning && !limping && input.held(buttons::SPRINT) && wish.y > 0.3 && !input.held(buttons::AIM);
        let perk_speed = match perk(&content, player) {
            Some(PerkEffect::Speed(multiplier)) => multiplier,
            _ => 1.0,
        };
        // Weight slows every gait; aiming a heavy gun slows you a little more on top.
        let load = load_factor(&content, player, arsenal);
        let gait = if sprinting {
            SPRINT_SPEED
        } else if input.held(buttons::AIM) {
            let held = content.weapons.get(arsenal.current as usize).zip(arsenal.state()).map_or(0.0, |(def, state)| resolve(def, state, &content.attachments).weight);
            WALK_SPEED * 0.6 * (1.0 - (held - 4.0).max(0.0) * 0.02).max(0.82)
        } else {
            WALK_SPEED
        };
        let speed = gait * perk_speed * load * stance::speed(input.stance) * if leaning { 0.5 } else { 1.0 } * limb::speed_penalty(player.lost) * bogged
            * crate::custom::speed(&rules, &state, player.id, player.team);
        let step = Quat::from_rotation_y(input.yaw) * Vec3::new(wish.x, 0.0, -wish.y) * speed * dt;
        let height = stance::height(input.stance);
        // Swimming is slow, and the sea carries everybody back to the shore: gently close in,
        // too hard to swim against far out.
        let step = if swims {
            let at = transform.translation;
            let deep = map.water - map.height(at.x, at.z);
            // (Round the great islands the sea goes on for half a kilometre: a strong current there.)
            const CURRENT: f32 = 7.0;
            let far = ((map.offshore(at.xz()) - 10.0) / 100.0).clamp(0.0, 1.0);
            let pull = map.ashore(at.xz()) * (0.7 + 3.0 * ((deep - 4.0) / 5.0).clamp(0.0, 1.0) + CURRENT * far) * dt;
            step * 0.5 + Vec3::new(pull.x, 0.0, pull.y)
        } else {
            step
        };

        let mut pos = transform.translation;
        let before = pos;
        // Along the foot of a cliff...
        let step = match map.along_cliff(pos.xz(), step.xz(), pos.y) {
            Some(along) => Vec3::new(along.x, 0.0, along.y),
            None => step,
        };
        let can_stand = |map: &GameMap, statics: &StaticWorld, solids: &crate::around::Solids<Without<Player>>, x: f32, z: f32, feet: f32, height: f32| {
            !map.cliff_stops(before.xz(), Vec2::new(x, z), feet) && (can_stand(map, statics, solids, x, z, feet, height) || swims && has_room(map, statics, solids, x, z, feet, height))
        };
        // However fast somebody runs and however slow the machine: never further at once than half
        // a body, or a thin wall would be behind them before anybody asked about it.
        let parts = (step.xz().length() / BODY_RADIUS).ceil().max(1.0);
        let step = step / parts;
        for _ in 0..parts as usize {
            // Along a wall that stands at an angle...
            if !can_stand(&map, &statics, &solids, pos.x + step.x, pos.z + step.z, pos.y, height) {
                let near: Vec<_> = solids.near(pos.xz(), 1.5).filter(|b| b.yaw != 0.0 && b.touches(pos.x, pos.z, 1.5)).collect();
                if let Some(along) = statics.slide(pos.xz(), step.xz(), pos.y, height, BODY_RADIUS, &near)
                    && can_stand(&map, &statics, &solids, pos.x + along.x, pos.z + along.y, pos.y, height)
                {
                    pos.x += along.x;
                    pos.z += along.y;
                    continue;
                }
            }
            // ...and axis-separated so the player slides along square ones.
            if can_stand(&map, &statics, &solids, pos.x + step.x, pos.z, pos.y, height) {
                pos.x += step.x;
            }
            if can_stand(&map, &statics, &solids, pos.x, pos.z + step.z, pos.y, height) {
                pos.z += step.z;
            }
        }

        // Thrown along by a pad: in short steps, so no wall is ever skipped.
        if mover.push != Vec3::ZERO {
            let steps = (mover.push.length() * dt / 0.2).ceil().max(1.0);
            let part = mover.push * dt / steps;
            for _ in 0..steps as usize {
                for axis in [Vec3::new(part.x, 0.0, 0.0), Vec3::new(0.0, 0.0, part.z)] {
                    if can_stand(&map, &statics, &solids, pos.x + axis.x, pos.z + axis.z, pos.y, height) {
                        pos += axis;
                    } else if axis.x != 0.0 {
                        mover.push.x = 0.0;
                    } else if axis.z != 0.0 {
                        mover.push.z = 0.0;
                    }
                }
            }
            let drag = if mover.grounded { 5.0 } else { 0.25 };
            mover.push *= (-dt * drag).exp();
            if mover.push.length_squared() < 0.04 {
                mover.push = Vec3::ZERO;
            }
        }

        // Ladders: push into one to climb it; at the top, walk off onto the roof.
        let facing = Vec2::new(-input.yaw.sin(), -input.yaw.cos());
        let ladder = map.ladders.iter().chain(pads.iter().flat_map(|p| &p.ladders)).find(|l| {
            let near = Vec2::new(before.x - l.foot.x, before.z - l.foot.z).length() < 0.8;
            near && before.y < l.top - 0.01 && before.y > l.foot.y - 0.6 && facing.dot(-l.out) > 0.35 && wish.y > 0.3
        });
        if let Some(ladder) = ladder {
            // On the rungs: straight up a line clear of the wall and any ledge on it,
            // no stepping sideways (or through the windows).
            let line = Vec2::new(ladder.foot.x, ladder.foot.z) + ladder.out * LADDER_STANDOFF;
            let pull = (line - before.xz()).clamp_length_max(2.0 * dt);
            pos = before + Vec3::new(pull.x, 0.0, pull.y);
            pos.y = (pos.y + 3.2 * climb_speed(&content, player) * dt).min(ladder.top + 0.02);
            mover.vertical = 0.0;
            mover.grounded = true;
            mover.speed = (pos - before).xz().length() / dt.max(1e-4);
            mover.climbing = true;
            transform.translation = pos;
            transform.rotation = Quat::from_rotation_y(input.yaw);
            continue;
        }
        mover.climbing = false;
        // Pads: thrown up, along, or somewhere else altogether.
        if let Some(pads) = pads
            && let Some((to, yaw)) = pads.act(pos, &mut mover, dt)
        {
            transform.translation = to;
            transform.rotation = Quat::from_rotation_y(yaw);
            mover.turned = Some(yaw);
            mover.vertical = 0.0;
            mover.push = Vec3::ZERO;
            mover.last = to;
            continue;
        }
        let ground = ground_under(&map, &statics, pos.x, pos.z, pos.y);
        // (A swimmer hangs lower in the water than somebody wading stands.)
        let ground = if swims && ground <= map.water - WADE_DEPTH { ground.min(map.height(pos.x, pos.z).max(map.water - SWIM_DEPTH)) } else { ground };
        // Only from standing, and not again straight after landing.
        if mover.grounded && standing && mover.jump_cd <= 0.0 && mover.stance_age > 0.15 && input.held(buttons::JUMP) {
            mover.vertical = jump;
            mover.grounded = false;
            mover.jump_cd = 0.9;
        }
        // (However it came to stand: over a ledge, up a ladder.)
        mover.chute &= !mover.grounded;
        // Standing on the lip of a ledge counts as standing on it.
        let ground = if mover.grounded { ground.max(statics.support_within(pos.x, pos.z, pos.y, BODY_RADIUS * 0.9)) } else { ground };
        if mover.grounded && pos.y - ground < oz_core::collide::STEP {
            // A stair can raise the body into a nearby overhang. Check headroom at
            // the proposed height before committing to the step.
            if ground > pos.y + 0.01 && !can_stand(&map, &statics, &solids, pos.x, pos.z, ground, height) {
                pos = before;
            } else {
                pos.y = ground;
            }
        } else {
            mover.vertical -= gravity * dt;
            // On a battlefield a long fall ends under a parachute.
            if battle {
                mover.chute |= mover.vertical < -7.5 && pos.y - ground > 7.0;
                if mover.chute {
                    mover.vertical += gravity * dt + (-CHUTE_FALL - mover.vertical) * (1.0 - (-dt * 3.5).exp());
                }
            }
            pos.y += mover.vertical * dt;
            mover.grounded = false;
            // Bump heads on ceilings.
            // Bump heads on ceilings, without poking into them.
            if mover.vertical > 0.0 && statics.blocked(pos.x, pos.z, pos.y + 0.5, height - 0.5, BODY_RADIUS * 0.7) {
                mover.vertical = 0.0;
                pos.y = before.y;
            }
            // Land on whatever is under any part of the body, not just its centre:
            // coming down beside a ledge must not sink the body into it.
            let from = pos.y.max(before.y);
            let landing = ground_under(&map, &statics, pos.x, pos.z, from).max(statics.support_within(pos.x, pos.z, from, BODY_RADIUS * 0.9));
            if pos.y <= landing {
                pos.y = landing;
                mover.chute = false;
                mover.vertical = 0.0;
                mover.grounded = true;
            }
            // Still overlapping a wall (drifted sideways into it in mid-air): undo the drift.
            if statics.blocked(pos.x, pos.z, pos.y, height, BODY_RADIUS * 0.9) && !statics.blocked(before.x, before.z, pos.y, height, BODY_RADIUS * 0.9) {
                pos.x = before.x;
                pos.z = before.z;
            }
        }
        // Horde: up somewhere the husks could never reach (jumped from crate to crate onto a
        // truck, say)? You slide off the shortest way down.
        if let Some(perches) = perches
            && mover.grounded
            && !perches.allows(pos)
            && let Some(dir) = perches.way_down(&map, &statics, pos)
        {
            let shove = dir * 4.5 * dt;
            if can_stand(&map, &statics, &solids, pos.x + shove.x, pos.z + shove.y, pos.y, height) {
                pos.x += shove.x;
                pos.z += shove.y;
            }
        }
        mover.speed = (pos - before).xz().length() / dt.max(1e-4);
        transform.translation = pos;
        transform.rotation = Quat::from_rotation_y(input.yaw);
    }
}

/// Authority: what everyone else should see this player doing.
pub fn presentation_flags(mut players: Query<(&mut Player, &PlayerInput, &Arsenal, &Mover)>) {
    for (mut player, input, arsenal, mover) in &mut players {
        let mut bits = input.stance.min(2);
        if input.held(buttons::AIM) {
            bits |= flags::AIMING;
        }
        if arsenal.reload > 0.0 {
            bits |= flags::RELOADING;
        }
        if input.held(buttons::SPRINT) && mover.speed > 6.0 {
            bits |= flags::SPRINTING;
        }
        if arsenal.loud > 0.0 {
            bits |= flags::LOUD;
        }
        bits |= match input.lean {
            l if l < 0 => flags::LEAN_LEFT,
            l if l > 0 => flags::LEAN_RIGHT,
            _ => 0,
        };
        if player.flags != bits {
            player.flags = bits;
        }
    }
}

/// Authority: regeneration, burning, death and respawn.
#[allow(clippy::too_many_arguments)]
pub fn vitals(
    time: Res<Time>,
    map: Res<Map>,
    rules: Res<Rules>,
    content: Res<Content>,
    mut state: ResMut<MatchState>,
    mut players: Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput)>,
    mut fx: MessageWriter<FxEvent>,
    mut noises: ResMut<crate::bots::Noises>,
    statics: Res<crate::session::Statics>,
    (nav, mut spawn_history, mut rng): (Res<crate::nav::Nav>, ResMut<crate::spawning::SpawnHistory>, ResMut<crate::state::SimRng>),
    solids: crate::around::Solids<Without<Player>>,
) {
    let dt = sim_dt(&time);
    let now = time.elapsed_secs();
    let arena_spawns = state.phase == Phase::Live && crate::spawning::arena_respawns(&rules);
    // Where every living fighter is, so respawns can pick the safest spot.
    let mut fighters: Vec<_> = players.iter().filter(|(_, health, ..)| health.alive()).map(|(player, _, transform, arsenal, _)| {
        crate::spawning::Fighter { team: player.team, at: transform.translation, firing: arsenal.loud > 0.0 }
    }).collect();
    // Who can be deployed beside in a battle.
    let mates: Vec<crate::war::Mate> = if rules.battle {
        let up = players.iter().filter(|(p, h, ..)| p.id < crate::bots::FIRST_BOT_ID && h.alive());
        up.map(|(p, _, t, ..)| crate::war::Mate { id: p.id, team: p.team, at: t.translation }).collect()
    } else {
        Vec::new()
    };
    for (mut player, mut health, mut transform, mut arsenal, mut input) in &mut players {
        let second_chance = matches!(perk(&content, &player), Some(PerkEffect::SecondChance));
        if player.second_chance != second_chance {
            player.second_chance = second_chance;
        }
        if health.alive() {
            if state.is_downed(player.id) {
                continue;
            }
            // The other team's base is off limits: no camping where people spawn.
            if rules.pvp && !rules.hunt && !rules.bomb && rules.custom.is_none() && !rules.forging && rules.forge.is_none() && state.phase == Phase::Live && in_enemy_base(&map, player.team, transform.translation) && transform.translation.y < map.height(transform.translation.x, transform.translation.z) + 14.0 {
                if player.trespass == 0.0 {
                    fx.write(FxEvent::tell(player.id, "RESTRICTED AREA - LEAVE THE ENEMY BASE"));
                }
                player.trespass += dt;
                let inside = state.war.vehicles.iter().position(|v| v.seats.iter().enumerate().any(|(s, who)| *who == player.id && v.spec().seats[s].shut));
                if let Some(i) = inside.filter(|_| player.trespass > 2.0) {
                    // Armour is no way round it: that wears away instead.
                    let v = &mut state.war.vehicles[i];
                    v.hp -= v.spec().hp * 0.15 * dt;
                    v.calm = 0.0;
                } else if player.trespass > 2.0 {
                    damage_player(&mut health, &mut player, 40.0 * dt, None, &mut state, &mut fx);
                }
            } else {
                player.trespass = 0.0;
            }
            player.calm += dt;
            player.life += dt;
            player.protect = (player.protect - dt).max(0.0);
            arsenal.loud = (arsenal.loud - dt).max(0.0);
            if player.burn_time > 0.0 {
                player.burn_time -= dt;
                let by = player.burn_by;
                let attacker = by.and_then(|id| state.roster.iter().find(|r| r.id == id).map(|r| (r.name.clone(), r.team, id)));
                let amount = player.burn * dt;
                player.last_hit = part::TORSO;
                damage(&mut health, &mut player, amount, attacker.as_ref().map(|(n, t, i)| (n.as_str(), *t, *i)), true, false, &mut state, &mut fx);
                continue;
            }
            // Health over the base is a shield (armour, plates): once it is shot through, it is
            // gone for this life and regeneration only brings you back to the base. (Horde's
            // perks are part of you and refill.)
            let base = crate::custom::health(&rules, &state, player.id, player.team, BASE_HEALTH);
            if !rules.horde && health.max > base && health.hp < base {
                health.max = base;
            }
            let (delay, rate) = regen(&content, &player);
            let rate = rate * rules.custom.as_ref().map_or(1.0, |v| v.value(crate::custom::Opt::Regen)) * (base / BASE_HEALTH).max(1.0);
            if player.calm > delay && health.hp < health.max {
                health.hp = (health.hp + rate * dt).min(health.max);
            }
            continue;
        }
        if player.respawn <= 0.0 {
            player.respawn = rules.respawn_seconds.max(1.0);
            if arena_spawns {
                spawn_history.remember(transform.translation, now, 28.0);
            }
            // A robot hitting the floor carries: anyone nearby comes to look.
            noises.0.push(crate::bots::Noise { at: transform.translation, radius: 12.0, team: player.team, shout: false });
            if rules.hunt && player.team == 0 && state.phase == Phase::Live {
                state.lives = state.lives.saturating_sub(1);
            }
            if !rules.pvp {
                fx.write(FxEvent::notice(format!("{} IS DOWN", player.name)));
                fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: None });
            }
            continue;
        }
        // Terrorist hunt: hostiles stay down, and the squad only has so many lives.
        if rules.hunt && state.phase == Phase::Live && (player.team == 1 || state.lives == 0) {
            player.respawn = player.respawn.max(0.5);
            continue;
        }
        // Search and destroy: one life per round; the next round brings everyone back.
        if rules.bomb && state.phase == Phase::Live {
            player.respawn = player.respawn.max(0.5);
            continue;
        }
        // Custom games: out of lives until the next round.
        if !crate::custom::play::may_return(&rules, &state, player.id) {
            player.respawn = player.respawn.max(0.5);
            continue;
        }
        player.respawn -= dt;
        // Watching the kill cam: the spawn waits for it, like the countdown never ran out.
        if player.respawn <= 0.0 && input.watching && player.watch_hold < KILLCAM_HOLD && !state.over() {
            player.watch_hold += dt;
            player.respawn = 1e-3;
            continue;
        }
        if player.respawn <= 0.0 && rules.battle && input.choosing && player.choice_hold < CHOICE_HOLD && !state.over() {
            player.choice_hold += dt;
            player.respawn = 1e-3;
            continue;
        }
        if player.respawn <= 0.0 && !state.over() {
            respawn(&content, &map, &rules, &state, &mut player, &mut health, &mut transform, &mut arsenal, &mut input);
            if rules.pvp {
                let near = |foe: bool| fighters.iter().filter(|f| (f.team != player.team) == foe).map(|f| f.at).collect::<Vec<Vec3>>();
                if let Some(at) = crate::custom::play::spawn_spot(&rules, &state, &map, &player, &near(true), &near(false)) {
                    transform.translation = at;
                    fighters.push(crate::spawning::Fighter { team: player.team, at, firing: false });
                    player.protect = 2.0;
                } else if arena_spawns {
                    transform.translation = crate::spawning::position(&map, &statics, &nav, &solids, player.team, &fighters, &state, &mut spawn_history, now, &mut rng);
                    fighters.push(crate::spawning::Fighter { team: player.team, at: transform.translation, firing: false });
                    player.protect = 1.15;
                } else {
                    let enemies: Vec<Vec3> = fighters.iter().filter(|fighter| fighter.team != player.team).map(|fighter| fighter.at).collect();
                    transform.translation = if rules.battle {
                        let landing = crate::war::respawn_at(&map, &statics, &state, player.team.min(1), player.id, &enemies, &mates);
                        let vehicle = landing.aboard.and_then(|(id, seat)| state.war.vehicles.iter_mut().find(|v| v.id == id).map(|v| (v, seat)));
                        if let Some((v, seat)) = vehicle {
                            v.seats[seat] = player.id;
                            v.idle = 0.0;
                        }
                        if let Some(friend) = landing.with {
                            fx.write(FxEvent::tell(friend, format!("{} DEPLOYED WITH YOU", player.name)));
                        } else if let Some(name) = crate::war::deploy::friend(state.war.deploy_choice(player.id)).and_then(|id| state.roster.iter().find(|r| r.id == id)).map(|r| &r.name) {
                            fx.write(FxEvent::tell(player.id, format!("{name} COULD NOT BE REACHED - SET DOWN AS NEAR AS IS SAFE")));
                        }
                        landing.at
                    } else if rules.domination {
                        crate::objective::domination_spawn(&map, &statics, player.team, player.id, &state.obj.points, &enemies)
                    } else {
                        safest_spawn(&map, player.team, &enemies)
                    };
                    player.protect = if rules.hunt { 5.0 } else { 2.5 };
                }
            }
        }
    }
}

/// Brings a player back at their spawn with a fresh life.
#[allow(clippy::too_many_arguments)]
pub fn respawn(
    content: &Catalog,
    map: &GameMap,
    rules: &Rules,
    state: &MatchState,
    player: &mut Player,
    health: &mut Health,
    transform: &mut Transform,
    arsenal: &mut Arsenal,
    input: &mut PlayerInput,
) {
    player.respawn = 0.0;
    player.watch_hold = 0.0;
    player.choice_hold = 0.0;
    player.life = 0.0;
    player.down_used = false;
    player.burn_time = 0.0;
    player.cooking = None;
    // A fresh chassis.
    player.limb_hp = [LIMB_HP; 4];
    player.lost = 0;
    if let Some(loadout) = player.loadout.take() {
        apply_loadout(content, player, arsenal, loadout);
    } else if rules.pvp {
        refill(content, player, arsenal);
    }
    if rules.loot {
        crate::loot::strip(content, player, arsenal);
    }
    crate::custom::play::equip(rules, state, content, player, arsenal);
    health.max = crate::custom::health(rules, state, player.id, player.team, max_health(content, state, player));
    health.hp = health.max;
    transform.translation = spawn_point(map, player.id, rules.pvp.then_some(player.team));
    input.stance = stance::STAND;
}

/// How far round a team's spawn points its base reaches (versus).
pub const BASE_RADIUS: f32 = 14.0;

/// Middle of a team's base.
pub fn base_centre(map: &GameMap, team: u8) -> Option<Vec2> {
    let spawns = &map.team_spawns[(team as usize).min(1)];
    (!spawns.is_empty()).then(|| spawns.iter().copied().sum::<Vec2>() / spawns.len() as f32)
}

/// Is `at` inside the base of `team`'s enemies?
pub fn in_enemy_base(map: &GameMap, team: u8, at: Vec3) -> bool {
    // Everyone for themselves: there are no bases.
    if team >= crate::custom::SOLO {
        return false;
    }
    let other = 1 - team.min(1);
    base_centre(map, other).is_some_and(|c| {
        let reach = map.team_spawns[other as usize].iter().map(|s| s.distance(c)).fold(0.0, f32::max) + BASE_RADIUS * 0.6;
        at.xz().distance(c) < reach.min(BASE_RADIUS * 1.5)
    })
}

/// The team spawn point furthest from the nearest enemy.
pub fn safest_spawn(map: &GameMap, team: u8, enemies: &[Vec3]) -> Vec3 {
    clear_spawn(map, team, 0, enemies, &[])
}

/// The team spawn point furthest from the nearest enemy that nobody is standing on.
/// Enemies further off than [`SAFE_DISTANCE`] all count the same, so with nobody near a
/// player's base, players spread over its spots (by id) instead of stacking on one.
pub fn clear_spawn(map: &GameMap, team: u8, id: u8, enemies: &[Vec3], friends: &[Vec3]) -> Vec3 {
    let spawns = &map.team_spawns[(team as usize).min(1)];
    let count = spawns.len().max(1);
    let score = |(i, at): &(usize, Vec3)| {
        let threat = enemies.iter().map(|e| e.distance(*at)).fold(f32::MAX, f32::min).min(SAFE_DISTANCE);
        let crowded = friends.iter().filter(|f| f.xz().distance(at.xz()) < 1.2).count() as f32;
        // A small, id-based preference among otherwise equal spots.
        let turn = ((i + count - turn_of(map, id) % count) % count) as f32;
        threat - crowded * 50.0 - turn * 0.01
    };
    spawns
        .iter()
        .enumerate()
        .map(|(i, p)| (i, map.spawn_feet(*p)))
        .max_by(|a, b| score(a).total_cmp(&score(b)))
        .map(|(_, at)| at)
        .unwrap_or_else(|| spawn_point(map, id, Some(team)))
}

/// Whose turn it is at a base's spots. Ids alternate between the sides, but for the people of a
/// battle: they are side by side (see [`crate::versus::PARTY`]).
fn turn_of(map: &GameMap, id: u8) -> usize {
    usize::from(if map.war.is_some() && id < crate::bots::FIRST_BOT_ID { id } else { id / 2 })
}

/// Enemies at least this far from a spawn spot make it as safe as it gets.
pub const SAFE_DISTANCE: f32 = 70.0;

/// Everyone's health before armour and perks: what regeneration brings you back to once a
/// shield is spent.
pub const BASE_HEALTH: f32 = 100.0;

pub fn max_health(catalog: &Catalog, state: &MatchState, player: &Player) -> f32 {
    let bonus = match perk(catalog, player) {
        Some(PerkEffect::Health(extra)) => extra,
        _ => 0.0,
    };
    100.0 * catalog.bonus(&state.upgrades, UpgradeEffect::PlayerArmor) + bonus
}

/// Spawn positions: a team base in versus modes, otherwise a fan around the map's spawn.
pub fn spawn_point(map: &GameMap, id: u8, team: Option<u8>) -> Vec3 {
    if let Some(spawns) = team.map(|team| &map.team_spawns[(team as usize).min(1)]).filter(|spawns| !spawns.is_empty()) {
        let p = spawns[turn_of(map, id) % spawns.len()];
        return map.spawn_feet(p);
    }
    // Horde maps start everyone close together in the first zone (bots have big ids).
    let slot = if map.horde.is_none() { id as f32 } else if id >= crate::bots::FIRST_BOT_ID { (id - crate::bots::FIRST_BOT_ID) as f32 + 5.0 } else { (id % 4) as f32 + 1.0 };
    let offset = Vec2::from_angle(slot * 2.4) * (1.2 * slot.sqrt()).min(if map.horde.is_some() { 3.5 } else { f32::MAX });
    let p = map.spawn + offset;
    map.ground(p.x, p.y)
}
