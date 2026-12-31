//! Launchers that look for aircraft. Point one at something enemy in the sky and hold it there:
//! once it has a lock the missile will go, and it follows. Pilots are told, and can throw
//! flares: whatever is after them loses its way, and nothing can lock on until they are out.

use crate::{
    combat::{Projectile, clear_shot, smoke_between},
    killstreak::{Aircraft, steer},
    player::{Health, Player, PlayerInput, buttons},
    prelude::*,
    session::{Map, Statics},
    state::MatchState,
    war::vehicle::{EMPTY, Vehicle, VehicleBody},
};
use bevy::prelude::*;
use oz_core::{arsenal::{WeaponDef, Warhead}, content::ShotLook, synth::Sfx};
use serde::{Deserialize, Serialize};

/// Seconds on target for a lock, how far off, and how far from the middle of the view (more
/// once it has begun).
pub const LOCK_SECONDS: f32 = 1.3;
pub const LOCK_REACH: f32 = 340.0;
const CONE: (f32, f32) = (0.10, 0.17);
/// A missile gathers speed after it has left the tube, up to this; how sharply it turns.
pub const MISSILE_SPEED: f32 = 150.0;
const MISSILE_PUSH: f32 = 95.0;
const MISSILE_TURN: f32 = 1.75;
/// Seconds between two lots of flares, and how long one lot burns.
pub const FLARE_WAIT: f32 = 18.0;
pub const FLARE_BURN: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Prey {
    Vehicle(u16),
    /// Killstreak aircraft, by net id.
    Craft(u32),
}

/// Somebody is aiming a seeker at something. Sent with every snapshot: the shooter sees how far
/// along it is, the pilot that it is happening.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lock {
    pub by: u8,
    pub on: Prey,
    /// Where that is, for whoever is not showing it (killstreak planes fly high).
    pub at: Vec3,
    /// 0..=1.
    pub t: f32,
}

impl Lock {
    pub fn ready(&self) -> bool {
        self.t >= 1.0
    }
}

/// On a missile in the air: what it follows (nothing once it has been fooled).
#[derive(Component, Clone, Copy, Debug)]
pub struct Seeker(pub Option<Prey>);

impl Vehicle {
    /// Its flares are burning: nothing can see it for them.
    pub fn flaring(&self) -> bool {
        self.flares > FLARE_WAIT - FLARE_BURN
    }
}

pub fn seeks(def: &WeaponDef) -> bool {
    def.warhead == Warhead::Seeker
}

fn enemy(a: u8, b: u8) -> bool {
    a != b
}

/// Authority: who is holding a seeker on what.
#[allow(clippy::too_many_arguments)]
pub fn aim_locks(
    time: Res<Time>,
    (map, statics, content): (Res<Map>, Res<Statics>, Res<Content>),
    mut state: ResMut<MatchState>,
    players: Query<(&Player, &Health, &Transform, &PlayerInput, &Arsenal)>,
    bodies: Query<(&VehicleBody, &Transform), Without<Player>>,
    craft: Query<(&NetId, &Aircraft, &Transform), Without<Player>>,
    solids: crate::around::Solids<(crate::combat::Barriers, Without<Player>, Without<VehicleBody>)>,
    smokes: Query<(&Transform, &crate::combat::SmokeCloud), Without<Player>>,
    missiles: Query<&Seeker>,
) {
    let dt = sim_dt(&time);
    // (Nothing to do is the usual case: leave the match alone then.)
    let carried = |arsenal: &Arsenal| content.weapons.get(arsenal.current as usize).is_some_and(seeks);
    let mut locks = Vec::new();
    for (me, health, transform, input, arsenal) in &players {
        if !carried(arsenal) || !health.alive() || state.is_downed(me.id) || state.war.seat(me.id).is_some() {
            continue;
        }
        let ready = arsenal.reload <= 0.0 && arsenal.state().is_some_and(|w| w.ammo > 0) && input.held(buttons::AIM);
        let was = state.war.locks.iter().find(|l| l.by == me.id).copied();
        let eye = transform.translation + Vec3::Y * input.eye();
        let look = input.aim_dir();
        let off = |at: Vec3| look.angle_between((at - eye).normalize_or(Vec3::Y));
        let seen = |at: Vec3| at.distance(eye) < LOCK_REACH && clear_shot(&map, &statics, &solids, eye, at) && !smoke_between(&smokes, eye, at);
        let cone = |prey: Prey| if was.is_some_and(|l| l.on == prey) { CONE.1 } else { CONE.0 };
        let vehicles = bodies.iter().filter_map(|(body, place)| {
            let v = state.war.vehicle(body.id)?;
            let there = v.aloft && v.hp > 0.0 && v.crewed() && enemy(v.team, me.team.min(1)) && !v.flaring();
            there.then(|| (Prey::Vehicle(v.id), place.translation + Vec3::Y * v.spec().half.y))
        });
        let planes = craft.iter().filter(|(_, a, _)| a.hp > 0.0 && enemy(a.team, me.team) && a.look != ShotLook::Sentry).map(|(id, _, t)| (Prey::Craft(id.0), t.translation));
        // (What it has already begun on, then whatever is nearest the middle.)
        let best = ready
            .then(|| {
                vehicles
                    .chain(planes)
                    .map(|(prey, at)| (prey, at, off(at)))
                    .filter(|(prey, at, off)| *off < cone(*prey) && seen(*at))
                    .min_by(|a, b| (a.2 - if cone(a.0) > CONE.0 { 1.0 } else { 0.0 }).total_cmp(&(b.2 - if cone(b.0) > CONE.0 { 1.0 } else { 0.0 })))
            })
            .flatten();
        match (best, was) {
            (Some((on, at, _)), was) => {
                let t = was.filter(|l| l.on == on).map_or(0.0, |l| l.t);
                locks.push(Lock { by: me.id, on, at, t: (t + dt / LOCK_SECONDS).min(1.0) });
            }
            // A moment behind a tree is not the end of it.
            (None, Some(l)) if ready && l.t - dt * 2.5 > 0.0 => locks.push(Lock { t: l.t.min(0.99) - dt * 2.5, ..l }),
            _ => {}
        }
    }
    if state.war.locks != locks {
        state.war.locks = locks;
    }
    let mut hunted: Vec<Prey> = missiles.iter().filter_map(|s| s.0).collect();
    hunted.sort_unstable_by_key(|p| match p { Prey::Vehicle(id) => (0, u32::from(*id)), Prey::Craft(id) => (1, *id) });
    hunted.dedup();
    if state.war.hunted != hunted {
        state.war.hunted = hunted;
    }
}

/// Authority: flares go out, missiles follow what they were sent after.
pub fn steer_seekers(
    time: Res<Time>,
    mut state: ResMut<MatchState>,
    mut missiles: Query<(&mut Projectile, &Transform, &mut Seeker)>,
    bodies: Query<(&VehicleBody, &Transform)>,
    craft: Query<(&NetId, &Aircraft, &Transform)>,
    pilots: Query<(&Player, &PlayerInput)>,
    mut fx: MessageWriter<FxEvent>,
) {
    let dt = sim_dt(&time);
    if state.war.vehicles.iter().any(|v| v.kind.flies() && (v.flares > 0.0 || v.aloft)) {
        for v in state.war.vehicles.iter_mut().filter(|v| v.kind.flies()) {
            v.flares = (v.flares - dt).max(0.0);
            let asked = v.aloft && v.seats[0] != EMPTY && pilots.iter().any(|(p, i)| p.id == v.seats[0] && i.held(buttons::MELEE));
            if asked && v.flares == 0.0 && v.hp > 0.0 {
                v.flares = FLARE_WAIT;
                fx.write(FxEvent::Sound { sfx: Sfx::Flares, at: Some(v.pos) });
            }
        }
    }
    for (mut shot, transform, mut seeker) in &mut missiles {
        let here = transform.translation;
        let speed = (shot.velocity.length() + MISSILE_PUSH * dt).min(MISSILE_SPEED);
        let target = match seeker.0 {
            Some(Prey::Vehicle(id)) => state.war.vehicle(id).filter(|v| v.hp > 0.0 && !v.flaring()).and_then(|v| {
                let (body, place) = bodies.iter().find(|(b, _)| b.id == id)?;
                Some((place.translation + Vec3::Y * body.kind.spec().half.y, if v.aloft { v.vel } else { Vec3::ZERO }))
            }),
            Some(Prey::Craft(id)) => craft.iter().find(|(n, a, _)| n.0 == id && a.hp > 0.0).map(|(_, _, t)| (t.translation, Vec3::ZERO)),
            None => None,
        };
        let Some((at, velocity)) = target else {
            seeker.0 = None;
            // Lost: on it goes, and slowly down.
            shot.velocity = shot.velocity.normalize_or(Vec3::NEG_Z) * speed;
            shot.gravity = 9.0;
            continue;
        };
        // To where it will be by then.
        let ahead = (at.distance(here) / speed).min(1.5);
        shot.velocity = steer(shot.velocity, at + velocity * ahead - here, speed, MISSILE_TURN * dt * if at.distance(here) < 22.0 { 2.2 } else { 1.0 });
    }
}
