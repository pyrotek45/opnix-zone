//! Optional teammate revives for casual matches. The authority owns the timer,
//! line-of-sight check and final score. Clients use the same crawl restrictions.

use crate::{player::damage_player, prelude::*, weapons::obstruction};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const BLEED_SECONDS: f32 = 18.0;
/// Second Chance with nobody on the team to come for you: a short last stand.
pub const LAST_STAND_SECONDS: f32 = 12.0;
const REVIVE_SECONDS: f32 = 3.0;
const REVIVE_RANGE: f32 = 2.1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Downed {
    pub player: u8,
    pub seconds: f32,
    pub progress: f32,
    #[serde(skip)]
    pub(crate) attacker: Option<(String, u8, u8)>,
    #[serde(skip)]
    pub(crate) body_part: u8,
    #[serde(skip)]
    pub(crate) earns_reward: bool,
}

pub fn supported(rules: &Rules) -> bool {
    rules.extract || rules.pvp && !rules.bomb && !rules.ranked && !rules.hunt
}

pub fn can_reach(map: &Map, statics: &Statics, solids: &crate::around::Solids, feet: Vec3, patient: Vec3) -> bool {
    let eye = feet + Vec3::Y * 0.9;
    let to = patient + Vec3::Y * 0.4 - eye;
    let distance = to.length();
    distance < REVIVE_RANGE && obstruction(map, statics, solids, eye, to.normalize_or_zero(), distance) >= distance - 0.05
}

pub(crate) fn try_down(
    state: &mut MatchState,
    player: &mut Player,
    health: &mut Health,
    attacker: Option<(&str, u8, u8)>,
    earns_reward: bool,
) -> bool {
    if state.phase != Phase::Live || player.down_used || attacker.is_none() {
        return false;
    }
    let can_rescue = state.roster.iter().any(|teammate| {
        teammate.id != player.id && teammate.team == player.team && teammate.alive && !state.is_downed(teammate.id)
    });
    // Team revives (a lobby setting) need someone to come; Second Chance goes down anyway.
    let revives = state.team_revives && can_rescue;
    if !revives && !player.second_chance {
        return false;
    }
    player.down_used = true;
    player.protect = 0.0;
    player.burn_time = 0.0;
    player.cooking = None;
    health.hp = health.max * 0.25;
    state.downed.push(Downed {
        player: player.id,
        seconds: if can_rescue { BLEED_SECONDS } else { LAST_STAND_SECONDS },
        progress: 0.0,
        attacker: attacker.map(|(name, team, id)| (name.to_string(), team, id)),
        body_part: player.last_hit,
        earns_reward,
    });
    true
}

/// Down: crawling, out of cover, nothing but the sidearm - aim, fire and reload it (a
/// downed player without one can only crawl).
pub fn constrain_input(state: Res<MatchState>, content: Res<Content>, mut players: Query<(&Player, &mut PlayerInput, &Arsenal)>) {
    if state.downed.is_empty() {
        return;
    }
    for (player, mut input, arsenal) in &mut players {
        if state.is_downed(player.id) {
            input.stance = stance::PRONE;
            input.movement = input.movement.clamp_length_max(0.65);
            input.cover = 0;
            input.lean = 0;
            input.interact = false;
            match sidearm(&content, arsenal) {
                Some(slot) => {
                    input.weapon = slot;
                    input.buttons &= buttons::FIRE | buttons::AIM | buttons::RELOAD;
                }
                None => input.buttons = 0,
            }
        }
    }
}

/// The pistol a downed player fights on with: the first one they own.
pub fn sidearm(content: &Content, arsenal: &Arsenal) -> Option<u8> {
    (0..arsenal.weapons.len())
        .find(|i| arsenal.owns(*i) && content.weapons.get(*i).is_some_and(|w| w.class == oz_core::arsenal::GunClass::Pistol))
        .map(|i| i as u8)
}

pub fn tick(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    mut state: ResMut<MatchState>,
    mut players: Query<(&mut Player, &Transform, &mut Health, &PlayerInput, Option<&Bot>)>,
    solids: crate::around::Solids,
    mut commands: MessageReader<CommandEvent>,
    mut effects: MessageWriter<FxEvent>,
) {
    if state.over() || state.phase == Phase::Lobby { commands.clear(); return; }
    let dt = sim_dt(&time);
    for command in commands.read().filter(|command| matches!(command.command, PlayerCommand::GiveUp | PlayerCommand::SelfDestruct)) {
        // Giving up is for the badly hurt; self-destruct always works.
        let anyway = command.command == PlayerCommand::SelfDestruct;
        if let Some(downed) = state.downed.iter_mut().find(|p| p.player == command.player) {
            downed.seconds = 0.0;
        } else if let Some((mut me, _, mut hp, ..)) = players.iter_mut().find(|(me, _, hp, ..)| me.id == command.player && hp.alive()) {
            let injured = anyway || me.lost & crate::player::limb::LEGS != 0;
            if let Some(s) = state.horde.survivor_mut(me.id) {
                if s.down || injured { s.down = true; s.bleed = 0.0; s.self_revive = 0.0; }
            } else if injured {
                // (Out of the seat first: inside armour nothing would come of it.)
                for v in &mut state.war.vehicles {
                    for seat in v.seats.iter_mut().filter(|s| **s == me.id) {
                        *seat = crate::war::vehicle::EMPTY;
                    }
                }
                let remaining = hp.hp;
                damage_player(&mut hp, &mut me, remaining, None, &mut state, &mut effects);
            }
        }
    }
    if state.downed.is_empty() { return; }
    let mut finish = Vec::new();
    let mut revived = Vec::new();
    let rescuing: Vec<u8> = players.iter().filter_map(|(helper, origin, health, input, bot)| {
        if !health.alive() || state.is_downed(helper.id) || !bot.map_or(input.interact, |bot| !bot.has_target()) {
            return None;
        }
        players.iter().filter(|(patient, at, hp, ..)| {
            patient.team == helper.team && hp.alive() && state.is_downed(patient.id)
                && can_reach(&map, &statics, &solids, origin.translation, at.translation)
        }).min_by(|(a, at, ..), (b, bt, ..)| {
            origin.translation.distance_squared(at.translation).total_cmp(&origin.translation.distance_squared(bt.translation)).then(a.id.cmp(&b.id))
        }).map(|(patient, ..)| patient.id)
    }).collect();
    for downed in &mut state.downed {
        let Some((patient, _, health, ..)) = players.iter().find(|(p, ..)| p.id == downed.player) else {
            finish.push(downed.player);
            continue;
        };
        if !health.alive() || downed.seconds <= 0.0 {
            finish.push(patient.id);
            continue;
        }
        if rescuing.contains(&patient.id) {
            downed.progress += dt / REVIVE_SECONDS;
            if downed.progress >= 1.0 {
                revived.push(patient.id);
            }
        } else {
            downed.progress = 0.0;
            downed.seconds -= dt;
            if downed.seconds <= 0.0 {
                finish.push(patient.id);
            }
        }
    }
    for id in revived {
        state.downed.retain(|downed| downed.player != id);
        if let Some((mut player, _, mut health, ..)) = players.iter_mut().find(|(player, ..)| player.id == id) {
            health.hp = health.max * 0.55;
            player.calm = 0.0;
            player.protect = 0.5;
            player.burn_time = 0.0;
            effects.write(FxEvent::tell(id, "REVIVED"));
        }
    }
    for id in finish {
        if let Some((mut player, _, mut health, ..)) = players.iter_mut().find(|(player, _, health, ..)| player.id == id && health.alive()) {
            let damage = health.hp;
            damage_player(&mut health, &mut player, damage, None, &mut state, &mut effects);
        }
        state.downed.retain(|downed| downed.player != id);
    }
}
