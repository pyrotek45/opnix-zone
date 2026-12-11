//! Robots coming apart.
//!
//! * A limb shot off ([`FxEvent::LimbLost`]) drops from the robot as a loose
//!   part, with sparks; the robot carries on without it.
//! * A normal kill knocks the robot over the way the shot pushed it and
//!   throws one more limb off.
//! * A headshot kill pops the TV head clean off.
//! * An explosion kill blows the whole robot into tumbling pieces.
//!
//! Loose parts are cheap debris: they fly, spin, bounce on the ground and
//! walls with friction, settle, and are cleared after a while. Everything
//! grows back on respawn.

use crate::{
    ClientSet,
    art::{Art, Baked},
    avatar::{PlayerRobot, RobotParts, Rig},
};
use bevy::prelude::*;
use oz_core::arsenal::GunClass;
use oz_sim::{player::limb, prelude::*};

pub const HIDE_HEAD: u8 = 16;
pub const HIDE_ALL: u8 = 32;
const DEBRIS_SECONDS: f32 = 90.0;
const MAX_DEBRIS: usize = 160;

#[derive(Component)]
pub struct Debris {
    velocity: Vec3,
    spin: Vec3,
    life: f32,
    /// Roughly how far the part's centre sits above whatever it lies on.
    radius: f32,
}

#[derive(Clone, Copy)]
struct Wound {
    victim: u8,
    by: u8,
    limb: u8,
    killed: bool,
    head: bool,
    blast: bool,
}

#[derive(Default)]
struct Impacts {
    wounds: Vec<Wound>,
    shots: Vec<(u8, Vec3, Vec3)>,
    blasts: Vec<(Vec3, f32)>,
}

impl Impacts {
    fn source(&self, wound: Wound, chest: Vec3) -> Option<Vec3> {
        if wound.blast {
            return self.blasts.iter().filter_map(|&(at, radius)| {
                let distance = chest.distance_squared(at);
                (distance <= radius * radius).then_some((distance, at))
            }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, at)| at);
        }
        self.shots.iter().filter_map(|&(by, from, to)| {
            if by != wound.by {
                return None;
            }
            let trace = to - from;
            let fraction = ((chest - from).dot(trace) / trace.length_squared().max(1e-5)).clamp(0.0, 1.0);
            let distance = chest.distance_squared(from + trace * fraction);
            (distance < 2.25).then_some((distance, from))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, from)| from)
    }
}

pub struct WreckPlugin;

impl Plugin for WreckPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (break_apart, show_parts, tumble).chain().in_set(ClientSet::Present).after(crate::avatar::AnimateRigs).run_if(in_state(MatchPhase::Active)));
    }
}

/// One part to throw: which mesh, from which joint, and how hard.
pub(crate) fn throw(commands: &mut Commands, art: &Art, baked: &Baked, from: &GlobalTransform, velocity: Vec3, seed: u32, reduced: bool) {
    let mut transform = from.compute_transform();
    transform.scale = Vec3::ONE;
    let r = |k: u32| (((seed.wrapping_mul(2654435761).wrapping_add(k * 40503)) >> 8) % 1000) as f32 / 500.0 - 1.0;
    let spin = Vec3::new(r(1), r(2), r(3)) * 9.0;
    let (velocity, spin, life) = if reduced { (velocity * 0.4, spin * 0.55, 10.0) } else { (velocity, spin, DEBRIS_SECONDS) };
    let entity = commands.spawn((MatchEntity, Debris { velocity, spin, life, radius: 0.12 }, transform)).id();
    art.spawn(commands, entity, baked);
}

#[allow(clippy::too_many_arguments)]
fn break_apart(
    mut commands: Commands,
    mut events: EventReader<FxEvent>,
    art: Res<Art>,
    settings: Res<crate::settings::Settings>,
    parts: Option<Res<RobotParts>>,
    mut robots: Query<(&mut Rig, &Player, &Transform), With<PlayerRobot>>,
    joints: Query<&GlobalTransform>,
    debris: Query<Entity, With<Debris>>,
    fighters: Query<(&Player, &Transform, &PlayerInput)>,
    content: Res<Content>,
    statics: Res<Statics>,
    mut impacts: Local<Impacts>,
) {
    let Some(parts) = parts else { return };
    // Keep the pile bounded: the oldest pieces go first.
    let cap: usize = if settings.reduced_debris { 32 } else { MAX_DEBRIS };
    let count = debris.iter().len();
    for entity in debris.iter().take(count.saturating_sub(cap)) {
        commands.entity(entity).try_despawn();
    }
    let mut remaining = cap.saturating_sub(count);
    impacts.wounds.clear();
    impacts.shots.clear();
    impacts.blasts.clear();
    for event in events.read() {
        match *event {
            FxEvent::LimbLost { player, limb, by } => impacts.wounds.push(Wound { victim: player, by, limb, killed: false, head: false, blast: false }),
            FxEvent::Killed { victim, by, head, blast } => impacts.wounds.push(Wound { victim, by, limb: 0, killed: true, head, blast }),
            FxEvent::Shot { by, from, to, local: false, .. } => impacts.shots.push((by, from, to)),
            FxEvent::Explosion { at, radius } => impacts.blasts.push((at, radius)),
            _ => {}
        }
    }
    for &wound in &impacts.wounds {
        let Wound { victim, by: killer, limb: limbs, killed, head, blast } = wound;
        let Some((mut rig, player, transform)) = robots.iter_mut().find(|(_, p, _)| p.id == victim) else { continue };
        let m = &parts.teams[(rig.team as usize).min(parts.teams.len() - 1)];
        let shooter = fighters.iter().find(|(player, ..)| player.id == killer);
        let chest = transform.translation + Vec3::Y * 0.9;
        let from = impacts.source(wound, chest).or_else(|| shooter.map(|(_, at, _)| at.translation))
            .unwrap_or(chest - transform.forward().as_vec3());
        let push = (chest - from).with_y(0.0).normalize_or(transform.back().as_vec3());
        let shotgun = shooter.and_then(|(_, _, input)| content.weapons.get(usize::from(input.weapon))).is_some_and(|def| def.class == GunClass::Shotgun);
        let range = chest.distance(from);
        let seed = victim as u32 * 7919 + killer as u32 * 31 + player.deaths as u32;
        let up = Vec3::Y;
        // Limbs as (joint, mesh) pairs.
        let (arms, thighs, shins, head_joint, torso, hips) = (rig.arms, rig.thighs, rig.shins, rig.head, rig.torso, rig.hips);
        let limb_parts = |bit: u8| -> Vec<(Entity, &Baked)> {
            match bit {
                limb::LEFT_ARM => vec![(arms[0], &m.arms[0])],
                limb::RIGHT_ARM => vec![(arms[1], &m.arms[1])],
                limb::LEFT_LEG => vec![(thighs[0], &m.thigh), (shins[0], &m.shin)],
                _ => vec![(thighs[1], &m.thigh), (shins[1], &m.shin)],
            }
        };
        let mut thrown: Vec<(Entity, &Baked, Vec3)> = Vec::new();
        if limbs != 0 {
            let impulse = if shotgun { 4.0 } else { 2.5 };
            for (joint, baked) in limb_parts(limbs) {
                thrown.push((joint, baked, push * impulse + up * 2.0));
            }
        }
        let mut hide = 0;
        if killed {
            rig.fall = Vec3::new(push.dot(transform.right().as_vec3()), 0.0, push.dot(transform.back().as_vec3()));
            let knockback = shotgun && range < 12.0 && !settings.reduced_debris;
            let travel = (1.8 - range * 0.1).clamp(0.55, 1.8);
            rig.knockback_travel = if knockback {
                statics.raycast(chest, push, travel + 0.35).map_or(travel, |(distance, _)| (distance - 0.35).max(0.0))
            } else { 0.0 };
            rig.death = if head {
                crate::avatar::death::SLUMP
            } else if knockback {
                crate::avatar::death::KNOCKBACK
            } else if rig.prone > 0.4 {
                crate::avatar::death::PRONE
            } else if rig.fall.x.abs() > 0.6 {
                // Hit from the side: spun round.
                crate::avatar::death::SPIN
            } else if rig.fall.z > 0.5 && seed.is_multiple_of(2) {
                // Hit square in the chest: knocked back off balance.
                crate::avatar::death::STAGGER
            } else {
                crate::avatar::death::CRUMPLE
            };
            if blast {
                // Everything goes, outward and up.
                hide = HIDE_ALL;
                let mut all: Vec<(Entity, &Baked)> = vec![(head_joint, &m.head), (torso, &m.torso), (hips, &m.hips)];
                for bit in [limb::LEFT_ARM, limb::RIGHT_ARM, limb::LEFT_LEG, limb::RIGHT_LEG] {
                    if player.lost & bit == 0 {
                        all.extend(limb_parts(bit));
                    }
                }
                let force = (9.0 / (2.2 + range)).clamp(0.8, 2.5);
                for (i, (joint, baked)) in all.into_iter().enumerate() {
                    let angle = i as f32 * 2.4 + seed as f32;
                    let out = Vec3::new(angle.cos(), 0.0, angle.sin()) * 3.0 + push * (force * 3.0) + up * (3.5 + (i % 3) as f32 * 1.5 + force);
                    thrown.push((joint, baked, out));
                }
            } else if head {
                // The set pops off its neck.
                hide = HIDE_HEAD;
                thrown.push((head_joint, &m.head, push * 3.5 + up * 4.5));
            } else {
                // One more limb comes loose as it goes down.
                let options: Vec<u8> = [limb::LEFT_ARM, limb::RIGHT_ARM, limb::LEFT_LEG, limb::RIGHT_LEG].into_iter().filter(|b| player.lost & b == 0).collect();
                if let Some(bit) = options.get(seed as usize % options.len().max(1)) {
                    hide = *bit;
                    for (joint, baked) in limb_parts(*bit) {
                        thrown.push((joint, baked, push * 2.0 + up * 2.5));
                    }
                }
            }
            rig.hidden |= hide;
        }
        for (i, (joint, baked, velocity)) in thrown.into_iter().take(remaining).enumerate() {
            if let Ok(global) = joints.get(joint) {
                throw(&mut commands, &art, baked, global, velocity, seed.wrapping_add(i as u32 * 97), settings.reduced_debris);
                remaining -= 1;
            }
        }
    }
}

/// Hides what has come off: limbs lost in this life, and what death took.
fn show_parts(mut robots: Query<(&mut Rig, &Player, &Health), With<PlayerRobot>>, mut visibility: Query<&mut Visibility, Without<Rig>>) {
    for (mut rig, player, health) in &mut robots {
        if health.alive() && rig.hidden != 0 && player.lost == 0 {
            // Respawned: a fresh chassis.
            rig.hidden = 0;
        }
        let gone = player.lost | rig.hidden;
        visible_parts(&rig, gone, |entity, hidden| {
            if let Ok(mut v) = visibility.get_mut(entity) {
                let wanted = if hidden { Visibility::Hidden } else { Visibility::Inherited };
                if *v != wanted {
                    *v = wanted;
                }
            }
        });
    }
}

pub(crate) fn visible_parts(rig: &Rig, gone: u8, mut set: impl FnMut(Entity, bool)) {
    set(rig.body, gone & HIDE_ALL != 0);
    set(rig.head, gone & HIDE_HEAD != 0);
    set(rig.arms[0], gone & limb::LEFT_ARM != 0);
    set(rig.arms[1], gone & limb::RIGHT_ARM != 0);
    set(rig.gun, gone & limb::ARMS == limb::ARMS);
    for side in 0..2 {
        let off = gone & [limb::LEFT_LEG, limb::RIGHT_LEG][side] != 0;
        set(rig.thighs[side], off);
        set(rig.shins[side], off);
    }
}

/// Loose parts fly, spin, bounce and settle.
fn tumble(time: Res<Time>, map: Res<Map>, statics: Res<Statics>, mut commands: Commands, mut parts: Query<(Entity, &mut Transform, &mut Debris)>) {
    let dt = time.delta_secs().min(0.05);
    for (entity, mut transform, mut debris) in &mut parts {
        debris.life -= dt;
        if debris.life <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        // Sink away for the last second.
        if debris.life < 1.0 {
            transform.translation.y -= dt * 0.3;
            continue;
        }
        debris.velocity.y -= 16.0 * dt;
        let from = transform.translation;
        let step = debris.velocity * dt;
        // Walls: bounce off.
        let length = step.length();
        let mut to = from + step;
        if length > 1e-4 {
            let direction = step / length;
            if let Some((distance, index)) = statics.raycast(from, direction, length + debris.radius) {
                let contact = from + direction * distance;
                let normal = statics.aabb(index).map_or(-direction, |bounds| bounds.face_normal(contact));
                let into = debris.velocity.dot(normal);
                if into < 0.0 {
                    debris.velocity = (debris.velocity - normal * (1.55 * into)) * 0.72;
                    debris.spin *= 0.6;
                    to = contact + normal * (debris.radius + 0.01);
                }
            }
        }
        let ground = map.height(to.x, to.z).max(statics.support(to.x, to.z, from.y + 0.2)) + debris.radius;
        if to.y <= ground {
            to.y = ground;
            if debris.velocity.y < -1.5 {
                // Bounce, losing most of the energy.
                debris.velocity.y *= -0.32;
                debris.velocity.x *= 0.6;
                debris.velocity.z *= 0.6;
                debris.spin *= 0.55;
            } else {
                // Resting: slide to a stop.
                debris.velocity = Vec3::new(debris.velocity.x * 0.85, 0.0, debris.velocity.z * 0.85);
                debris.spin *= 0.8;
            }
        }
        transform.translation = to;
        let spin = debris.spin * dt;
        transform.rotate(Quat::from_euler(EulerRot::XYZ, spin.x, spin.y, spin.z));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_choose_the_matching_trace_or_the_nearby_blast() {
        let victim = Vec3::new(0.0, 0.9, 0.0);
        let shot = victim + Vec3::X * 3.0;
        let blast = victim - Vec3::Z * 2.0;
        let effects = Impacts {
            shots: vec![(13, victim + Vec3::Z * 2.0, victim), (11, shot, victim), (11, shot + Vec3::Z * 6.0, victim + Vec3::Z * 6.0)],
            blasts: vec![(victim + Vec3::X * 3.5, 2.0), (blast, 4.0)],
            ..default()
        };
        let wound = Wound { victim: 12, by: 11, limb: 0, killed: true, head: false, blast: false };
        assert_eq!(effects.source(wound, victim), Some(shot));
        assert_eq!(effects.source(Wound { blast: true, ..wound }, victim), Some(blast));
    }
}
