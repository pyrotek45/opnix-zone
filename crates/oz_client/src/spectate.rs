//! Spectator camera: watch other players over the shoulder.
//!
//! Toggle with V (Select on a pad is taken, so V or `--spectate` at launch).
//! B switches between over the shoulder and through their own eyes
//! (`--spectate-fp` starts in first person): their gun, recoil, aiming and
//! reloads, exactly as they see it.
//! The camera cuts to whoever is in a firefight, holds each shot for a few
//! seconds, and never clips through walls. Useful for watching bots play,
//! recording matches, and as the base for kill-cams later.

use crate::{ClientSet, ui::Screen, view::WorldCamera};
use bevy::{platform::collections::HashMap, prelude::*};
use oz_sim::prelude::*;

#[derive(Resource, Default)]
pub struct Spectate {
    pub enabled: bool,
    pub target: Option<Entity>,
    pub name: String,
    pub observing: bool,
    /// Through the subject's eyes instead of over the shoulder.
    pub first_person: bool,
    hold: f32,
    last_shot: HashMap<u8, f32>,
    was_dead: bool,
    /// The spectator camera's own pose. The first-person camera rewrites the
    /// camera every frame, so smoothing must start from here, not from it.
    position: Option<Vec3>,
    rotation: Option<Quat>,
}

impl Spectate {
    pub(crate) fn pin(&mut self, target: Entity, name: &str) {
        self.target = Some(target);
        self.name = name.to_owned();
        self.hold = f32::INFINITY;
        self.position = None;
        self.rotation = None;
    }
}

/// Label for the spectator camera; name tags run after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Spectating;

pub struct SpectatePlugin;

impl Plugin for SpectatePlugin {
    fn build(&self, app: &mut App) {
        let first_person = std::env::args().any(|a| a == "--spectate-fp");
        let enabled = first_person || std::env::args().any(|a| a == "--spectate");
        app.insert_resource(Spectate { enabled, first_person, ..default() })
            .add_systems(OnExit(MatchPhase::Active), reset_camera)
            .add_systems(Update, (follow, watch_network).chain().in_set(Spectating).in_set(ClientSet::Present).after(crate::view::FollowPlayer).run_if(in_state(MatchPhase::Active)));
    }
}

fn watch_network(spectate: Res<Spectate>, screen: Res<Screen>, players: Query<&Player>, mut link: ResMut<NetLink>) {
    let NetLink::Client(link) = &mut *link else { return };
    let target = (spectate.enabled && *screen == Screen::None).then_some(spectate.target).flatten()
        .and_then(|entity| players.get(entity).ok()).map(|player| player.id);
    link.watch_subject(target);
}

fn reset_camera(mut spectate: ResMut<Spectate>, mut subject: ResMut<crate::view::ViewSubject>) {
    *spectate = Spectate {
        enabled: spectate.enabled && !spectate.observing,
        first_person: spectate.first_person,
        ..default()
    };
    subject.0 = None;
}

#[allow(clippy::too_many_arguments)]
fn follow(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    statics: Res<Statics>,
    mut spectate: ResMut<Spectate>,
    mut events: EventReader<FxEvent>,
    players: Query<(Entity, &Player, &Transform, &PlayerInput, &Health), Without<LocalPlayer>>,
    mut cameras: Query<(&mut Transform, &mut Projection), (With<WorldCamera>, Without<Player>)>,
    (local, mut death, state): (Query<(&Health, &Player), With<LocalPlayer>>, ResMut<crate::fx::DeathInfo>, Res<MatchState>),
    (mut subject, killcam): (ResMut<crate::view::ViewSubject>, Res<crate::killcam::KillCam>),
    (rules, controls, screen): (Res<Rules>, Res<crate::input::Controls>, Res<Screen>),
    observer: Option<Res<LocalObserver>>,
    equipped: Query<(), (With<Arsenal>, With<Mover>)>,
) {
    let now = time.elapsed_secs();
    for event in events.read() {
        if let FxEvent::Shot { by, .. } = event {
            spectate.last_shot.insert(*by, now);
        }
    }
    let alive = local.single().is_ok_and(|(h, _)| h.alive());
    let can_switch = *screen == Screen::None;
    let theater = *screen == Screen::Theater;
    let watching = theater || observer.is_some();
    if watching {
        spectate.enabled = true;
        if !spectate.observing {
            if !theater {
                spectate.first_person = true;
            }
            spectate.hold = 0.0;
        }
    } else if spectate.observing || rules.ranked && alive {
        spectate.enabled = false;
    } else if can_switch && keys.just_pressed(KeyCode::KeyV) {
        spectate.enabled = !spectate.enabled;
        spectate.hold = 0.0;
        spectate.position = None;
        spectate.rotation = None;
    }
    spectate.observing = watching;
    // A kill cam replay owns the camera (and hides the live robots) while it plays; the
    // live shot of the killer picks up again from scratch afterwards.
    if killcam.playing() {
        subject.0 = None;
        spectate.position = None;
        spectate.rotation = None;
        return;
    }
    // While dead, watch whoever got you until you are back in.
    let dead = local.single().is_ok_and(|(h, _)| !h.alive());
    // Search and destroy: out for the round, so watch a teammate who is still in it.
    let my_team = local.single().map_or_else(|_| observer.as_ref().map_or(0, |observer| observer.0.team), |(_, player)| player.team);
    // Horde: down until the next round, so watch the squad (and flick between them).
    let one_life = (state.obj.kind == oz_sim::objective::kind::BOMB && state.phase == Phase::Live) || rules.horde;
    let team_watch = (dead || observer.is_some()) && (one_life || rules.ranked);
    let watchable = |p: &Player| !team_watch || p.team == my_team;
    if !dead {
        death.killer = None;
    }
    let killer = death.killer.filter(|_| dead && !team_watch && !spectate.enabled)
        .and_then(|id| players.iter().find(|(_, p, .., h)| p.id == id && h.alive()).map(|(e, ..)| e));
    if dead != spectate.was_dead {
        spectate.was_dead = dead;
        spectate.position = None;
        spectate.rotation = None;
    }
    if !spectate.enabled && killer.is_none() && !team_watch {
        subject.0 = None;
        return;
    }
    if can_switch && (keys.just_pressed(KeyCode::KeyB) || controls.gamepad && controls.weapon_step > 0) {
        spectate.first_person = !spectate.first_person;
        spectate.position = None;
        spectate.rotation = None;
    }
    let dt = time.delta_secs().min(0.05);
    spectate.hold -= dt;
    if let Some(killer) = killer {
        if spectate.target != Some(killer) {
            spectate.position = None;
            spectate.rotation = None;
        }
        spectate.target = Some(killer);
        spectate.hold = 1.0;
    }

    if team_watch || theater {
        spectate.hold = spectate.hold.max(1.0);
    }
    let previous = controls.ui.left;
    let next = controls.ui.right || team_watch && (controls.fire_pressed || controls.jump_pressed);
    if can_switch && (spectate.enabled || team_watch) && (next || previous) {
        let current = spectate.target.and_then(|entity| players.get(entity).ok()).map(|(_, p, ..)| p.id);
        let chosen = players.iter().filter(|(_, p, .., health)| health.alive() && watchable(p))
            .min_by_key(|(_, p, ..)| {
                if previous {
                    (current.is_some_and(|id| p.id >= id), u8::MAX - p.id)
                } else {
                    (current.is_some_and(|id| p.id <= id), p.id)
                }
            });
        if let Some((entity, player, ..)) = chosen {
            spectate.pin(entity, &player.name);
        }
    }
    // Cut when the shot has run long or the subject went down; prefer whoever is shooting.
    let current = spectate.target.and_then(|e| players.get(e).ok()).filter(|(_, p, .., health)| health.alive() && watchable(p));
    if current.is_none() || spectate.hold <= 0.0 {
        let busiest = players
            .iter()
            .filter(|(_, p, .., health)| health.alive() && watchable(p))
            .filter(|(entity, ..)| Some(*entity) != spectate.target || current.is_none())
            .max_by(|a, b| {
                let last_shot = &spectate.last_shot;
                last_shot.get(&a.1.id).unwrap_or(&-99.0).total_cmp(last_shot.get(&b.1.id).unwrap_or(&-99.0))
            });
        if let Some((entity, player, ..)) = busiest {
            if spectate.target != Some(entity) {
                spectate.position = None;
                spectate.rotation = None;
            }
            spectate.target = Some(entity);
            spectate.name = player.name.clone();

            spectate.hold = 7.0;
        } else if current.is_none() {
            spectate.target = None;
            spectate.name.clear();
            subject.0 = None;
            return;
        }
    }
    let Some((target, _, transform, input, _)) = spectate.target.and_then(|e| players.get(e).ok()) else { return };

    // Through their eyes: the first-person view takes them as its subject.
    let first_person = spectate.first_person && equipped.contains(target);
    subject.0 = first_person.then_some(target);
    if first_person {
        return;
    }
    let Ok((mut camera, mut projection)) = cameras.single_mut() else { return };

    // Over the right shoulder; if a wall is in the way, rise up and look down instead.
    let yaw = transform.rotation.to_euler(EulerRot::YXZ).0;
    let forward = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    // A prone body lies ahead of its feet.
    let body = transform.translation + if input.stance == stance::PRONE { forward * 0.6 } else { Vec3::ZERO };
    let head = body + Vec3::Y * (stance::eye(input.stance) + 0.25);
    let look = Quat::from_euler(EulerRot::YXZ, yaw, input.pitch * 0.7 - 0.12, 0.0);
    let candidates = [Vec3::new(1.1, 0.45, 3.3), Vec3::new(-1.1, 0.45, 3.3), Vec3::new(0.6, 1.8, 2.8), Vec3::new(0.0, 3.4, 1.8)];
    // Take the first clear view; failing that (indoors), the clearest one pulled in to the wall.
    let mut best: Option<(f32, Vec3)> = None;
    for local in candidates {
        let offset = Quat::from_rotation_y(yaw) * local;
        let distance = offset.length();
        let reach = statics.raycast(head, offset / distance, distance + 0.3).map_or(distance, |(d, _)| (d - 0.3).max(0.0)).min(distance);
        let spot = head + offset / distance * reach.max(0.5);
        if reach >= distance * 0.8 {
            best = Some((f32::MAX, spot));
            break;
        }
        if best.is_none_or(|(r, _)| reach / distance > r) {
            best = Some((reach / distance, spot));
        }
    }
    let wanted = best.map_or(head, |(_, spot)| spot);
    let blend = 1.0 - (-dt * 7.0).exp();
    let position = spectate.position.map_or(wanted, |p| p.lerp(wanted, blend));
    spectate.position = Some(position);
    camera.translation = position;

    // Aim past the subject so it sits left of centre with the fight ahead of it.
    let aim = head + look * Vec3::new(1.1, -0.2, -14.0);
    let target = Transform::from_translation(position).looking_at(aim, Vec3::Y).rotation;
    let rotation = spectate.rotation.map_or(target, |r| r.slerp(target, (blend * 1.5).min(1.0)));
    spectate.rotation = Some(rotation);
    camera.rotation = rotation;
    if let Projection::Perspective(perspective) = &mut *projection {
        perspective.fov = 72f32.to_radians();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::ViewSubject;

    #[test]
    fn match_exit_clears_spectator_camera_state() {
        let mut app = App::new();
        let target = app.world_mut().spawn_empty().id();
        app.add_plugins(SpectatePlugin)
            .insert_resource(ViewSubject(Some(target)))
            .insert_resource(Spectate {
                observing: false,
                enabled: true,
                first_person: true,
                target: Some(target),
                name: "PREVIOUS PLAYER".into(),
                hold: 5.0,
                last_shot: [(1, 42.0)].into_iter().collect(),
                was_dead: true,
                position: Some(Vec3::ONE),
                rotation: Some(Quat::IDENTITY),
            });
        app.world_mut().run_schedule(OnExit(MatchPhase::Active));

        let state = app.world().resource::<Spectate>();
        assert!(state.enabled && state.first_person);
        assert_eq!(state.target, None);
        assert!(state.name.is_empty());
        assert!(state.last_shot.is_empty());
        assert_eq!(state.hold, 0.0);
        assert!(!state.was_dead);
        assert_eq!(state.position, None);
        assert_eq!(state.rotation, None);
        assert_eq!(app.world().resource::<ViewSubject>().0, None);
    }
}
