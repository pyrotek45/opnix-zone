//! Safe, varied respawns for free-roaming team matches.

use crate::{
    nav::Nav,
    player::{can_stand, in_enemy_base, safest_spawn, stance},
    session::{Map, Statics},
    state::{FxEvent, MatchState, Phase, Rules, SimRng},
    weapons::obstruction,
};
use bevy::prelude::*;
use std::collections::VecDeque;

const MEMORY_SECONDS: f32 = 18.0;
const MEMORY_LIMIT: usize = 48;
const SAMPLES: usize = 48;
const CHOICES: usize = 5;
const REUSE_RANGE: f32 = 12.0;

#[derive(Clone, Copy)]
pub(crate) struct Fighter {
    pub team: u8,
    pub at: Vec3,
    pub firing: bool,
}

struct Recent {
    at: Vec3,
    time: f32,
    weight: f32,
}

#[derive(Resource, Default)]
pub struct SpawnHistory {
    recent: VecDeque<Recent>,
}

impl SpawnHistory {
    pub(crate) fn remember(&mut self, at: Vec3, now: f32, weight: f32) {
        while self.recent.len() >= MEMORY_LIMIT || self.recent.front().is_some_and(|event| now - event.time > MEMORY_SECONDS) {
            self.recent.pop_front();
        }
        self.recent.push_back(Recent { at, time: now, weight });
    }

    fn penalty(&self, at: Vec3, now: f32) -> f32 {
        self.recent.iter().map(|event| {
            let fade = (1.0 - (now - event.time) / MEMORY_SECONDS).clamp(0.0, 1.0);
            let near = (1.0 - at.distance(event.at) / REUSE_RANGE).max(0.0);
            near * fade * event.weight
        }).sum()
    }
}

pub(crate) fn arena_respawns(rules: &Rules) -> bool {
    rules.pvp && !rules.bomb && !rules.domination && !rules.hunt
}

pub(crate) fn mark_blasts(
    time: Res<Time>,
    rules: Res<Rules>,
    state: Res<MatchState>,
    mut effects: MessageReader<FxEvent>,
    mut history: ResMut<SpawnHistory>,
) {
    if state.phase != Phase::Live || !arena_respawns(&rules) {
        effects.clear();
        return;
    }
    let now = time.elapsed_secs();
    for event in effects.read() {
        if let FxEvent::Explosion { at, .. } = event {
            history.remember(*at, now, 12.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn position(
    map: &Map,
    statics: &Statics,
    nav: &Nav,
    solids: &crate::around::Solids<Without<crate::player::Player>>,
    team: u8,
    fighters: &[Fighter],
    state: &MatchState,
    history: &mut SpawnHistory,
    now: f32,
    rng: &mut SimRng,
) -> Vec3 {
    let enemies: Vec<_> = fighters.iter().filter(|fighter| fighter.team != team).collect();
    let fallback: Vec<_> = enemies.iter().map(|fighter| fighter.at).collect();
    let home = safest_spawn(map, team, &fallback);
    if nav.walkable_cells() == 0 {
        return home;
    }
    let mut ranked = Vec::with_capacity(CHOICES + 1);
    let extent = map.arena - 2.0;
    let height = stance::height(stance::STAND);
    for _ in 0..SAMPLES {
        let at = nav.center(rng.0.below(nav.walkable_cells()));
        if at.x.abs().max(at.z.abs()) > extent || in_enemy_base(map, team, at)
            || !map.allows_spawn(at, height) || !nav.reaches(home, at)
            || map.in_cliff(at)
            || !can_stand(map, statics, solids, at.x, at.z, at.y, height)
            || state.fires.iter().any(|fire| fire.at.distance_squared(at) < 4.0 * 4.0)
        {
            continue;
        }
        let exits = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].into_iter().filter(|dir| {
            let end = at + *dir * 1.75;
            map.allows_spawn(end, height) && nav.walkable(end) && can_stand(map, statics, solids, end.x, end.z, at.y, height)
        }).count();
        if exits < 2 {
            continue;
        }
        let nearest_player = fighters.iter().map(|fighter| fighter.at.distance(at)).fold(f32::INFINITY, f32::min);
        let nearest_enemy = enemies.iter().min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)));
        let nearest_enemy_dist = nearest_enemy.map_or(32.0, |enemy| enemy.at.distance(at));
        if nearest_player < 3.0 || nearest_enemy_dist < 10.0 {
            continue;
        }
        let mut exposure = 0.0;
        for enemy in enemies.iter().filter(|fighter| fighter.at.distance_squared(at) < 42.0 * 42.0) {
            let origin = enemy.at + Vec3::Y * 1.4;
            let offset = at + Vec3::Y - origin;
            let distance = offset.length();
            if obstruction(map, statics, solids, origin, offset / distance, distance) >= distance - 0.1 {
                exposure += (1.0 - distance / 50.0) * if enemy.firing { 28.0 } else { 18.0 };
            }
        }
        let score = nearest_enemy_dist.min(34.0) + exits as f32 * 2.0
            + nearest_player.min(10.0) * 0.6 - exposure - history.penalty(at, now);
        let place = ranked.partition_point(|(better, _)| *better > score);
        if place < CHOICES {
            ranked.insert(place, (score, at));
            ranked.truncate(CHOICES);
        }
    }
    let at = if let Some(&(best, _)) = ranked.first() {
        let similar = ranked.partition_point(|(score, _)| *score >= best - 6.0);
        ranked[rng.0.below(similar)].1
    } else {
        home
    };
    history.remember(at, now, 18.0);
    at
}
