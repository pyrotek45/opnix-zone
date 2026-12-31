//! Authoritative surface fires. Their position and lifetime travel with match state.

use crate::{
    combat::{Grid, Hit},
    player::{Health, Player},
    session::{Map, Statics},
    sim_dt,
    state::{MatchState, Phase},
    weapons::obstruction,
};
use bevy::prelude::*;
use oz_core::collide::StaticWorld;
use serde::{Deserialize, Serialize};

const MAX_PATCHES: usize = 12;
const CONTACT_RADIUS: f32 = 1.35;
const SPREAD_RADIUS: f32 = 1.6;
const SPREAD_AFTER: f32 = 2.0;
const PULSES_PER_SECOND: f32 = 4.0;

#[derive(Message, Clone, Copy)]
pub struct Ignition {
    pub collider: usize,
    pub at: Vec3,
    pub owner: u8,
    pub team: u8,
    pub damage: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FirePatch {
    pub at: Vec3,
    pub seconds: f32,
    /// How far from `at` it burns.
    pub radius: f32,
    #[serde(skip)]
    collider: usize,
    #[serde(skip)]
    owner: u8,
    #[serde(skip)]
    team: u8,
    #[serde(skip)]
    damage: f32,
    #[serde(skip)]
    spread_at: Option<f32>,
}

impl FirePatch {
    /// A pool of something that burns by itself (napalm), wherever it lies.
    pub fn pool(at: Vec3, radius: f32, seconds: f32, damage: f32, owner: u8, team: u8) -> Self {
        Self { at, seconds, radius, collider: usize::MAX, owner, team, damage, spread_at: None }
    }
}

fn ignite(patches: &mut Vec<FirePatch>, statics: &StaticWorld, source: Ignition, can_spread: bool) {
    if patches.len() >= MAX_PATCHES || patches.iter().any(|fire| fire.at.distance_squared(source.at) < 0.7 * 0.7) {
        return;
    }
    let Some(seconds) = statics.material(source.collider).map(|material| material.surface().ignition_seconds).filter(|seconds| *seconds > 0.0) else {
        return;
    };
    let scale = if can_spread { 1.0 } else { 0.6 };
    patches.push(FirePatch {
        at: source.at,
        seconds: seconds * scale,
        radius: CONTACT_RADIUS,
        collider: source.collider,
        owner: source.owner,
        team: source.team,
        damage: (source.damage * scale).clamp(2.0, 12.0),
        spread_at: can_spread.then_some(seconds - SPREAD_AFTER),
    });
}

pub(crate) fn tick(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    grid: Res<Grid>,
    mut state: ResMut<MatchState>,
    mut ignitions: MessageReader<Ignition>,
    mut players: Query<(&Transform, &Health, &mut Player)>,
    solids: crate::around::Solids,
    mut hits: MessageWriter<Hit>,
) {
    if state.phase == Phase::Lobby || state.over() {
        ignitions.clear();
        state.fires.clear();
        state.burning_players.clear();
        return;
    }
    for source in ignitions.read() {
        ignite(&mut state.fires, &statics, *source, true);
    }
    let dt = sim_dt(&time);
    let visible = |from: Vec3, to: Vec3| {
        let offset = to - from;
        let distance = offset.length();
        distance <= 0.05 || obstruction(&map, &statics, &solids, from, offset / distance, distance) >= distance - 0.03
    };
    let mut spread = Vec::new();
    for patch in &mut state.fires {
        let before = patch.seconds;
        patch.seconds = (before - dt).max(0.0);
        if patch.spread_at.is_some_and(|seconds| patch.seconds <= seconds) {
            patch.spread_at = None;
            let mut closest = None;
            statics.near(patch.at.x, patch.at.z, SPREAD_RADIUS, |index, box_| {
                if index == patch.collider || !statics.material(index).is_some_and(|m| m.surface().ignition_seconds > 0.0) {
                    return;
                }
                let at = patch.at.clamp(box_.min(), box_.max());
                let distance = at.distance(patch.at);
                if (0.7..=SPREAD_RADIUS).contains(&distance) && closest.as_ref().is_none_or(|(best, _, _)| distance < *best) && visible(patch.at, at) {
                    closest = Some((distance, index, at));
                }
            });
            if let Some((_, collider, at)) = closest {
                let at = at + (patch.at - at).normalize_or_zero() * 0.05;
                spread.push(Ignition { collider, at, owner: patch.owner, team: patch.team, damage: patch.damage });
            }
        }
        if (before * PULSES_PER_SECOND).ceil() == (patch.seconds * PULSES_PER_SECOND).ceil() {
            continue;
        }
        for (transform, health, mut player) in &mut players {
            if !health.alive() || player.protect > 0.0 || (player.team == patch.team && player.id != patch.owner) {
                continue;
            }
            let feet = transform.translation;
            let at = feet + Vec3::Y * (patch.at.y - feet.y).clamp(0.25, 1.1);
            if at.distance_squared(patch.at) <= patch.radius * patch.radius && visible(patch.at + Vec3::Y * 0.4, at) {
                ignite_player(&mut player, patch.damage, 0.8, patch.owner);
            }
        }
        grid.for_each_near(patch.at, patch.radius, |enemy| {
            if enemy.pos.distance(patch.at) <= patch.radius && visible(patch.at, enemy.pos) {
                hits.write(Hit::plain(enemy.entity, patch.damage / PULSES_PER_SECOND, None));
            }
        });
    }
    state.fires.retain(|patch| patch.seconds > 0.0);
    for source in spread {
        ignite(&mut state.fires, &statics, source, false);
    }
    state.burning_players.clear();
    state.burning_players.extend(players.iter().filter(|(_, health, player)| health.alive() && player.burn_time > 0.0).map(|(_, _, player)| player.id));
}

pub fn ignite_player(player: &mut Player, damage: f32, seconds: f32, owner: u8) {
    if player.burn_time <= 0.0 || damage >= player.burn {
        player.burn = damage;
        player.burn_by = Some(owner);
        player.burn_time = player.burn_time.max(seconds);
    }
}
