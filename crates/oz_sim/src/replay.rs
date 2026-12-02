//! Bounded, versioned recordings taken from the authoritative simulation.

pub mod archive;

use crate::{
    combat::Projectile,
    net::NetId,
    player::{Arsenal, Health, Mover, Player, PlayerInput},
    session::{Map, Statics},
    state::{FxEvent, MatchState, Phase, Rules},
};
use bevy::prelude::*;
use oz_core::arsenal::WeaponState;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, sync::Arc};

pub const FORMAT_VERSION: u16 = 4;
pub const SAMPLE_INTERVAL: f32 = 1.0 / 20.0;
pub const HISTORY_SECONDS: f32 = 9.0;
const DEATH_BEFORE: f32 = crate::pov::SECONDS;
const DEATH_AFTER: f32 = 0.5;
const MAX_EVENTS: usize = 4096;
const MAX_PROJECTILES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FighterFrame {
    pub id: u8,
    pub team: u8,
    pub feet: Vec3,
    /// Latest network position used by the server's lag compensation.
    pub rewind_feet: Vec3,
    pub world_delay: f32,
    pub velocity: Vec3,
    pub input: PlayerInput,
    pub grounded: bool,
    pub speed: f32,
    pub health: Health,
    pub downed: bool,
    pub limbs_lost: u8,
    pub limb_health: [f32; 4],
    pub flags: u8,
    pub equipped_slot: u8,
    pub equipped: Option<WeaponState>,
    pub shots: u32,
    pub reload: f32,
    pub reload_total: f32,
    pub reload_empty: bool,
    pub perk: u8,
    pub gear: u8,
    pub gear_left: u8,
}

impl FighterFrame {
    /// Smooth the recorded position and aim across two adjacent samples. Keep
    /// discrete state at the earlier sample and never blend across a respawn.
    pub fn interpolate(self, next: Self, fraction: f32) -> Self {
        if self.feet.distance_squared(next.feet) > 36.0 || self.health.alive() != next.health.alive() {
            return self;
        }
        let fraction = fraction.clamp(0.0, 1.0);
        let turn = (next.input.yaw - self.input.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        Self {
            feet: self.feet.lerp(next.feet, fraction),
            rewind_feet: if self.rewind_feet.distance_squared(next.rewind_feet) <= 16.0 {
                self.rewind_feet.lerp(next.rewind_feet, fraction)
            } else {
                self.rewind_feet
            },
            world_delay: self.world_delay + (next.world_delay - self.world_delay) * fraction,
            velocity: self.velocity.lerp(next.velocity, fraction),
            input: PlayerInput {
                yaw: self.input.yaw + turn * fraction,
                pitch: self.input.pitch + (next.input.pitch - self.input.pitch) * fraction,
                ..self.input
            },
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectileFrame {
    pub id: u32,
    pub at: Vec3,
    pub velocity: Vec3,
    pub look: u8,
    pub owner: Option<u8>,
    pub team: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Frame {
    pub time: f32,
    pub fighters: Vec<FighterFrame>,
    pub projectiles: Vec<ProjectileFrame>,
    pub state: MatchState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EventAt {
    pub time: f32,
    pub event: FxEvent,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    version: u16,
    match_number: u32,
    rules: Rules,
    frames: Vec<Frame>,
    events: Vec<EventAt>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeathClip {
    pub victim: u8,
    pub killer: u8,
    pub death: f32,
    pub clip: Clip,
}

/// The latest replay delivered to this machine's player.
#[derive(Resource, Default)]
pub struct DeathReplay(pub Option<Arc<DeathClip>>);

#[derive(Event)]
pub struct DeliverDeath(pub Arc<DeathClip>);

#[derive(Clone, Copy)]
struct Death {
    victim: u8,
    killer: u8,
    time: f32,
}

impl Clip {
    pub fn version(&self) -> u16 {
        self.version
    }

    pub fn match_number(&self) -> u32 {
        self.match_number
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    pub fn events(&self) -> &[EventAt] {
        &self.events
    }

    pub fn frame_at(&self, time: f32) -> Option<&Frame> {
        let after = self.frames.partition_point(|frame| frame.time <= time);
        self.frames.get(after.checked_sub(1)?)
    }

    /// Samples a fighter using only recorded state. A teleport, death or
    /// respawn holds the earlier pose until the next recorded frame.
    pub fn fighter_at(&self, id: u8, time: f32) -> Option<FighterFrame> {
        let after = self.frames.partition_point(|frame| frame.time <= time);
        let earlier = self.frames.get(after.checked_sub(1)?)?;
        let first = earlier.fighters[earlier.fighters.binary_search_by_key(&id, |fighter| fighter.id).ok()?];
        let Some(later) = self.frames.get(after) else { return Some(first) };
        let Some(second) = later.fighters.binary_search_by_key(&id, |f| f.id).ok().and_then(|i| later.fighters.get(i)) else { return Some(first) };
        Some(first.interpolate(*second, (time - earlier.time) / (later.time - earlier.time)))
    }

    /// The pose the viewer could aim at, with the hit or death applied at its recorded time.
    pub fn fighter_seen_at(&self, id: u8, time: f32, delay: f32) -> Option<FighterFrame> {
        let live = self.fighter_at(id, time)?;
        if delay <= 0.0 {
            return Some(live);
        }
        let mut body = self.fighter_at(id, time - delay)?;
        body.feet = body.rewind_feet;
        body.health = live.health;
        body.limbs_lost = live.limbs_lost;
        body.limb_health = live.limb_health;
        Some(body)
    }
}

#[derive(Resource, Default)]
pub struct Recorder {
    frames: VecDeque<Frame>,
    events: VecDeque<EventAt>,
    rules: Option<Rules>,
    match_number: u32,
    next_sample: f32,
    deaths: VecDeque<Death>,
}

impl Recorder {
    pub fn clip(&self, from: f32, to: f32) -> Option<Clip> {
        let rules = self.rules.as_ref()?;
        if !from.is_finite() || !to.is_finite() || to < from {
            return None;
        }
        let start = self.frames.partition_point(|frame| frame.time < from).saturating_sub(1);
        let end = self.frames.partition_point(|frame| frame.time <= to);
        if start >= end {
            return None;
        }
        Some(Clip {
            version: FORMAT_VERSION,
            match_number: self.match_number,
            rules: rules.clone(),
            frames: self.frames.range(start..end).cloned().collect(),
            events: self.events.iter().filter(|record| (from..=to).contains(&record.time)).cloned().collect(),
        })
    }
}

pub(crate) fn record(
    time: Res<Time>,
    rules: Res<Rules>,
    state: Res<MatchState>,
    map: Res<Map>,
    statics: Res<Statics>,
    mut recording: ResMut<Recorder>,
    mut events: EventReader<FxEvent>,
    players: Query<(&Player, &PlayerInput, &Transform, &Health, &Arsenal, &Mover, Option<&crate::net::Remote>, Option<&crate::lagcomp::ViewTime>, Has<crate::bots::Bot>)>,
    shots: Query<(&NetId, &Projectile, &Transform)>,
    enemies: Query<(&NetId, &crate::enemy::Enemy, &Transform, &Health)>,
    pickups: Query<(&NetId, &crate::loot::Pickup, &Transform)>,
    mut deliver: EventWriter<DeliverDeath>,
    mut archive: Option<ResMut<archive::ArchiveCapture>>,
) {
    if state.phase == Phase::Lobby {
        if let Some(capture) = &mut archive {
            capture.reset(state.phase);
        }
        recording.frames.clear();
        recording.events.clear();
        recording.deaths.clear();
        recording.rules = None;
        events.clear();
        return;
    }
    let now = time.elapsed_secs();
    if recording.rules.is_none() {
        recording.rules = Some(rules.clone());
        recording.match_number = recording.match_number.wrapping_add(1);
        recording.next_sample = now;
        if let Some(capture) = &mut archive {
            capture.begin(&rules, now);
        }
    }
    let writing = archive.as_ref().is_some_and(|capture| capture.writing());
    let closing = writing && state.over();
    let mut file_events = Vec::new();
    let mut death_frame = false;
    for event in events.read() {
        // Team orders and individual UI messages are private to their recipients.
        match event {
            FxEvent::TeamSignal { .. } | FxEvent::Cue { .. } | FxEvent::HitMarker { .. } | FxEvent::Hurt { .. } => continue,
            FxEvent::Notice { to, .. } if *to != 255 => continue,
            FxEvent::Shot { local: true, .. } => continue,
            _ => {
                let entry = EventAt { time: now, event: event.clone() };
                if writing && !matches!(event, FxEvent::Chat { .. }) {
                    file_events.push(entry.clone());
                }
                recording.events.push_back(entry);
            }
        }
        if let FxEvent::Killed { victim, by: killer, .. } = event
            && victim != killer
            && players.iter().any(|(player, .., bot)| player.id == *victim && !bot)
            && players.iter().any(|(player, ..)| player.id == *killer)
        {
            death_frame = true;
            recording.deaths.push_back(Death { victim: *victim, killer: *killer, time: now });
        }
    }
    if !file_events.is_empty() && let Some(capture) = &mut archive {
        capture.send(archive::Packet::Events(file_events));
    }
    while recording.events.len() > MAX_EVENTS || recording.events.front().is_some_and(|event| event.time < now - HISTORY_SECONDS) {
        recording.events.pop_front();
    }
    let scheduled = now + 0.0001 >= recording.next_sample;
    if (!scheduled && !death_frame && !closing) || recording.frames.back().is_some_and(|frame| frame.time >= now) {
        if closing && let Some(capture) = &mut archive {
            capture.end(state.phase);
        }
        return;
    }
    if scheduled {
        let late = (now - recording.next_sample).max(0.0);
        recording.next_sample += (1.0 + (late / SAMPLE_INTERVAL).floor()) * SAMPLE_INTERVAL;
    }
    let previous = recording.frames.back();
    let mut fighters: Vec<_> = players.iter().map(|(player, input, transform, health, arsenal, mover, remote, view, _)| {
        let feet = transform.translation;
        let velocity = previous.and_then(|frame| frame.fighters.iter().find(|prior| prior.id == player.id).map(|prior| {
            let delta = feet - prior.feet;
            if delta.length_squared() > 36.0 || health.alive() != prior.health.alive() { Vec3::ZERO } else { delta / (now - frame.time) }
        })).unwrap_or_default();
        let grounded = if remote.is_some() {
            (feet.y - crate::player::ground_under(&map, &statics, feet.x, feet.z, feet.y)).abs() < 0.08
        } else {
            mover.grounded
        };
        FighterFrame {
            id: player.id,
            team: player.team,
            feet,
            rewind_feet: remote.and_then(|sample| sample.latest()).map_or(feet, |(at, _)| at),
            world_delay: view.map_or(0.0, |view| (now - view.0).clamp(0.0, crate::lagcomp::MAX_REWIND)),
            velocity,
            input: *input,
            grounded,
            speed: mover.speed,
            health: *health,
            downed: state.is_downed(player.id) || state.horde.survivors.iter().any(|seat| seat.id == player.id && seat.down),
            limbs_lost: player.lost,
            limb_health: player.limb_hp,
            flags: player.flags,
            equipped_slot: arsenal.current,
            equipped: arsenal.state().copied(),
            shots: arsenal.shots,
            reload: arsenal.reload,
            reload_total: arsenal.reload_total,
            reload_empty: arsenal.reload_empty,
            perk: player.perk,
            gear: player.gear,
            gear_left: player.gear_left,
        }
    }).collect();
    fighters.sort_unstable_by_key(|fighter| fighter.id);
    let mut projectiles: Vec<_> = shots.iter().map(|(id, shot, transform)| ProjectileFrame {
        id: id.0, at: transform.translation, velocity: shot.velocity, look: shot.look as u8, owner: shot.owner, team: shot.team,
    }).collect();
    projectiles.sort_unstable_by_key(|shot| shot.id);
    projectiles.truncate(MAX_PROJECTILES);
    let mut public_state = state.clone();
    public_state.credits.clear();
    public_state.support_credits.clear();
    let frame = Frame { time: now, fighters, projectiles, state: public_state };
    if let Some(capture) = &mut archive
        && capture.writing()
    {
        let mut enemies: Vec<_> = enemies.iter().map(|(id, enemy, transform, health)| archive::EnemyFrame {
            id: id.0,
            kind: enemy.kind,
            position: transform.translation,
            rotation: transform.rotation,
            health: *health,
            attacks: enemy.attacks,
            melee_progress: enemy.melee_progress,
        }).collect();
        enemies.sort_unstable_by_key(|enemy| enemy.id);
        let mut pickups: Vec<_> = pickups.iter().map(|(id, pickup, transform)| archive::PickupFrame {
            id: id.0, position: transform.translation, rotation: transform.rotation, pickup: *pickup,
        }).collect();
        pickups.sort_unstable_by_key(|pickup| pickup.id);
        capture.send(archive::Packet::Scene(archive::SceneFrame { frame: frame.clone(), enemies, pickups }));
        if closing {
            capture.end(state.phase);
        }
    }
    recording.frames.push_back(frame);
    while recording.frames.front().is_some_and(|frame| frame.time < now - HISTORY_SECONDS) {
        recording.frames.pop_front();
    }
    while recording.deaths.front().is_some_and(|death| now >= death.time + DEATH_AFTER) {
        let Some(death) = recording.deaths.pop_front() else { break };
        if let Some(clip) = recording.clip(death.time - DEATH_BEFORE - crate::lagcomp::MAX_REWIND, death.time + DEATH_AFTER) {
            deliver.write(DeliverDeath(Arc::new(DeathClip { victim: death.victim, killer: death.killer, death: death.time, clip })));
        }
    }
}
