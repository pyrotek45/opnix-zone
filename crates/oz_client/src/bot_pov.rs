//! Recorded bot POV uses a second camera rendering the live match. One render
//! target is shared during the match. Spare targets capture simultaneous
//! killing updates and remain inactive the rest of the time.

use crate::{
    art::{Art, Baked},
    avatar::PlayerRobot,
    hud::{ScopeImages, spawn_scope_mask},
    pov_video::{ScheduledCapture, queue_bot_frame},
    retro::Retro,
    settings::Settings,
    view::{BASE_FOV, GUN_POS, GUN_SCALE, ads_pose, ViewState, ViewSubject, WorldCamera, WorldTarget, animate_gun, first_person_gun_models, muzzle_flash_pose, target_image},
};
use bevy::{
    core_pipeline::{Skybox, tonemapping::Tonemapping},
    diagnostic::FrameCount,
    pbr::NotShadowCaster,
    prelude::*,
    render::{camera::RenderTarget, view::{VisibilitySystems, VisibleEntities}},
};
use oz_core::arsenal::{Resolved, SLOT_COUNT, WeaponState, shot_kick, sight_line};
use oz_sim::{bots::{Bot, FIRST_BOT_ID}, player::eye_point, pov::{self, CaptureRequest}, prelude::*};
use std::collections::BTreeMap;

const SAMPLE_PERIOD: f32 = 1.0 / pov::FRAME_RATE as f32;
const BACKGROUND_INTERVAL: f32 = 0.35;
const RECENT_HUMAN_CONTACT: f32 = 1.25;
const TERMINAL_CAMERAS: usize = 4;
pub(crate) const LOOK_RANGE: f32 = 125.0;

#[derive(Component)]
pub(crate) struct BotCamera {
    slot: usize,
    subject: Option<Entity>,
    target: Handle<Image>,
    gun: Entity,
    flash: Entity,
    pieces: [Entity; 4],
    scope_root: Entity,
    scope_image: Entity,
    scope_kind: u8,
    appearance: Option<(u8, [u8; SLOT_COUNT], u8)>,
}

#[derive(Default)]
struct ViewMotion {
    seen: f32,
    sampled: Option<f32>,
    shots: u32,
    last_shot: Option<f32>,
    last_human_contact: Option<f32>,
    ads: f32,
    recoil: f32,
    cycle: f32,
    eye: f32,
    weapon: Option<(u8, WeaponState, Resolved)>,
}

#[derive(Resource, Default)]
pub(crate) struct BotViews {
    motion: BTreeMap<u8, ViewMotion>,
    weapons: BTreeMap<(u8, [u8; SLOT_COUNT], u8), [Baked; 4]>,
    capture_due: f32,
    last_update: Option<f32>,
    samples: u32,
}

pub struct BotPovPlugin;

impl Plugin for BotPovPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BotViews>()
            .add_systems(OnEnter(MatchPhase::Active), spawn)
            .add_systems(OnExit(MatchPhase::Active), |mut views: ResMut<BotViews>| *views = BotViews::default())
            .add_systems(PostUpdate, (tag_meshes, hide_in_first_person).chain()
                .after(VisibilitySystems::CheckVisibility).run_if(in_state(MatchPhase::Active)));
    }
}

fn capture_size(size: UVec2, dedicated: bool) -> UVec2 {
    if dedicated || size.max_element() <= 480 { return size; }
    (size.as_vec2() * (480.0 / size.max_element() as f32)).round().as_uvec2().max(UVec2::ONE)
}

fn spawn(role: Res<NetRole>, server: Option<Res<crate::ServerCapture>>, scopes: Res<ScopeImages>, world: Res<WorldTarget>, settings: Res<Settings>, art: Res<Art>, mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    if *role == NetRole::Client {
        return;
    }
    let Some(size) = images.get(&world.0).map(Image::size) else { return };
    for slot in 0..TERMINAL_CAMERAS {
        let size = if slot == 0 { capture_size(size, server.is_some()) } else { UVec2::ONE };
        let target = images.add(target_image(size.x, size.y));
        let gun = commands.spawn((Transform::from_scale(Vec3::splat(GUN_SCALE)), Visibility::Inherited)).id();
        let flash = commands.spawn((
            Mesh3d(art.primitive(Shape::Shard)), MeshMaterial3d(art.paint(Paint::Spark)),
            Transform::default(), Visibility::Hidden, NotShadowCaster,
        )).id();
        let pieces = std::array::from_fn(|_| commands.spawn((Transform::default(), Visibility::Inherited, ChildOf(gun))).id());
        let (scope_root, scope_image) = spawn_scope_mask(&mut commands, scopes.image(2));
        let camera = commands.spawn((
            MatchEntity, Camera3d::default(),
            Camera { target: RenderTarget::Image(target.clone().into()), is_active: false, order: -2 - slot as isize, ..default() },
            Msaa::Off, Tonemapping::Reinhard, Visibility::Inherited,
            Retro { enabled: u8::from(settings.dither) as f32, ..default() },
            BotCamera { slot, subject: None, target, gun, flash, pieces, appearance: None, scope_root, scope_image, scope_kind: 0 },
        )).id();
        commands.entity(gun).insert(ChildOf(camera));
        commands.entity(flash).insert(ChildOf(camera));
        commands.entity(scope_root).insert(bevy::ui::UiTargetCamera(camera));
    }
}

#[derive(Component)]
enum PovMesh {
    Body(Entity),
    Hands(Entity),
    Recorded,
    LiveEffect,
}

fn tag_meshes(
    added: Query<Entity, Added<Mesh3d>>,
    parents: Query<&ChildOf>,
    players: Query<(), With<PlayerRobot>>,
    cameras: Query<(), Or<(With<WorldCamera>, With<BotCamera>)>>,
    recorded: Query<(), With<crate::death_scene::Recorded>>,
    live: Query<(), Or<(With<Projectile>, With<oz_sim::killstreak::Aircraft>, With<crate::fx::Particle>, With<crate::wreck::Debris>, With<crate::fx::BulletHole>, With<oz_sim::combat::SmokeCloud>)>>,
    mut commands: Commands,
) {
    for mesh in &added {
        for ancestor in std::iter::once(mesh).chain(parents.iter_ancestors(mesh)) {
            if recorded.contains(ancestor) { commands.entity(mesh).insert(PovMesh::Recorded); break; }
            if live.contains(ancestor) { commands.entity(mesh).insert(PovMesh::LiveEffect); break; }
            if players.contains(ancestor) {
                commands.entity(mesh).insert(PovMesh::Body(ancestor));
                break;
            }
            if cameras.contains(ancestor) {
                commands.entity(mesh).insert(PovMesh::Hands(ancestor));
                break;
            }
        }
    }
}

fn hide_in_first_person(
    cam: Res<crate::killcam::KillCam>, subject: Res<ViewSubject>, view: Res<ViewState>, spectate: Res<crate::spectate::Spectate>,
    local: Query<Entity, With<LocalPlayer>>,
    mut cameras: Query<(Entity, &Camera, &mut VisibleEntities, Option<&BotCamera>), Or<(With<WorldCamera>, With<BotCamera>)>>,
    meshes: Query<&PovMesh>,
) {
    let local_subject = subject.0.or_else(|| {
        (view.third <= 0.4 && !spectate.enabled).then(|| local.single().ok()).flatten()
    });
    for (camera, state, mut visible, bot) in &mut cameras {
        if !state.is_active {
            continue;
        }
        let recorded = cam.scene_active && bot.is_none();
        let head = bot.map_or(local_subject, |bot| bot.subject);
        for list in visible.entities.values_mut() {
            list.retain(|&mesh| match meshes.get(mesh) {
                Ok(PovMesh::Recorded) => recorded,
                Ok(PovMesh::LiveEffect) => !recorded,
                Ok(PovMesh::Body(owner)) => !recorded && head != Some(*owner),
                Ok(PovMesh::Hands(owner)) => *owner == camera,
                Err(_) => true,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn record(
    time: Res<Time>, state: Res<MatchState>, screen: Res<crate::ui::Screen>, content: Res<Content>,
    (statics, settings, awards, server, link): (Res<Statics>, Res<Settings>, Res<crate::killcam::KillCam>, Option<Res<crate::ServerCapture>>, Res<NetLink>),
    players: Query<(Entity, &Player, &PlayerInput, &Transform, &Health, &Arsenal, &Mover, Option<&Bot>)>,
    main: Query<(&Skybox, &DistanceFog), With<WorldCamera>>,
    mut cameras: Query<(Entity, &mut BotCamera, &mut Camera, &mut Transform, &mut Projection), (Without<Player>, Without<WorldCamera>)>,
    mut hands: Query<(&mut Transform, &mut Visibility), (Without<Player>, Without<BotCamera>, Without<WorldCamera>)>,
    pending: Query<(Entity, &ScheduledCapture)>,
    mut requests: EventReader<CaptureRequest>,
    mut views: ResMut<BotViews>,
    (art, scopes, mut meshes): (Res<Art>, Res<ScopeImages>, ResMut<Assets<Mesh>>),
    (world, mut images, frame): (Res<WorldTarget>, ResMut<Assets<Image>>, Res<FrameCount>),
    mut commands: Commands,
) {
    if cameras.is_empty() {
        return;
    }
    for (_, _, mut camera, ..) in &mut cameras {
        if camera.is_active {
            camera.is_active = false;
        }
    }
    if server.is_some() && link.remote_players() == 0 {
        requests.clear();
        return;
    }
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    if !matches!(state.phase, Phase::Live | Phase::Won) {
        *views = BotViews::default();
        requests.clear();
        return;
    }
    // Each terminal camera gets the timestamp of its own kill. Multiple
    // victims of one bot can share its image from that update.
    let mut urgent = [None; TERMINAL_CAMERAS];
    for request in requests.read().filter(|request| request.killer >= FIRST_BOT_ID && (now - request.death).abs() <= 0.001) {
        queue_terminal(&mut urgent, request.killer, request.death);
    }
    if let Some(award) = awards.request.as_ref().filter(|request| request.killer >= FIRST_BOT_ID && request.stamp == now) {
        queue_terminal(&mut urgent, award.killer, award.stamp);
    }
    let terminal = urgent[0].is_some();
    if !terminal && (state.phase != Phase::Live || *screen == crate::ui::Screen::Pause) {
        return;
    }

    if !terminal && (now + 0.001 < views.capture_due || awards.scene_active && matches!(*link, NetLink::None)) { return; }
    let elapsed = views.last_update.map_or(dt, |last| now - last).clamp(0.0, 0.3);
    views.last_update = Some(now);
    let dt = elapsed;
    let recoil_decay = (-dt * 12.0).exp();
    let eye_blend = 1.0 - (-dt * 10.0).exp();
    let mut chosen = None;
    let mut final_views = [None; TERMINAL_CAMERAS];
    let reserve_for_background = views.samples % 3 == 0;
    let mut priority = (false, false, f32::NEG_INFINITY);
    for (entity, player, input, transform, health, arsenal, mover, bot) in &players {
        let Some(bot) = bot else { continue };
        let killing = urgent.iter().position(|request| request.is_some_and(|(killer, _)| killer == player.id));
        if !health.alive() && killing.is_none() {
            continue;
        }
        let motion = views.motion.entry(player.id).or_default();
        let weapon = usize::from(arsenal.current);
        let Some((def, fitted)) = content.weapons.get(weapon).zip(arsenal.weapons.get(weapon)) else { continue };
        let stats = match motion.weapon {
            Some((index, parts, stats)) if index == arsenal.current && parts.equipped == fitted.equipped
                && parts.mods == fitted.mods && parts.progression == fitted.progression && !content.is_changed() => stats,
            _ => {
                let stats = resolve(def, fitted, &content.attachments);
                motion.weapon = Some((arsenal.current, *fitted, stats));
                stats
            }
        };
        let aiming = input.held(buttons::AIM) && arsenal.reload <= 0.0;
        motion.ads += (f32::from(aiming as u8) - motion.ads) * (1.0 - (-dt * 15.0 * stats.handling).exp());
        if motion.shots != arsenal.shots {
            motion.last_shot = Some(now);
            let recoil = stats.with_support(input.brace_support(mover.speed, mover.grounded)).recoil;
            motion.recoil = shot_kick(def.class, recoil, stance::recoil(input.stance), aiming);
            motion.cycle = 1.0;
        }
        motion.shots = arsenal.shots;
        motion.recoil *= recoil_decay;
        motion.cycle = (motion.cycle - dt / stats.interval.max(0.04)).max(0.0);
        let height = eye_point(&statics, transform.translation, input).y - transform.translation.y;
        if motion.seen == 0.0 {
            motion.eye = height;
        }
        motion.eye += (height - motion.eye) * eye_blend;
        motion.seen = now;
        let candidate = (entity, player, input, transform, arsenal, def, fitted, stats);
        if let Some(slot) = killing {
            final_views[slot] = Some(candidate);
            continue;
        }
        let sees_human = bot.focus_target().and_then(|target| players.get(target).ok()).is_some_and(|(_, _, _, _, life, _, _, bot)| {
            bot.is_none() && life.alive()
        });
        if sees_human {
            motion.last_human_contact = Some(now);
        }
        let fighting_human = motion.last_human_contact.is_some_and(|seen| now - seen < RECENT_HUMAN_CONTACT);
        let hot = fighting_human && motion.last_shot.is_some_and(|fired| now - fired < 0.8);
        let boost = if hot { 0.42 } else if fighting_human { 0.18 } else { 0.0 };
        let age = now - motion.sampled.unwrap_or(now - 0.6);
        // Every third slot can refresh an idle camera whose latest image is
        // getting old. A bot ducking behind cover keeps its combat priority.
        let background_due = reserve_for_background && age >= BACKGROUND_INTERVAL && !fighting_human;
        let rank = (background_due, fighting_human, age + boost);
        if rank >= priority {
            priority = rank;
            chosen = Some(candidate);
        }
    }
    views.motion.retain(|_, motion| now - motion.seen < 7.0);
    let terminal = final_views.iter().any(Option::is_some);
    if !terminal {
        final_views[0] = chosen;
    }
    if final_views.iter().all(Option::is_none) {
        return;
    }
    let mut in_flight = 0;
    for (capture_entity, capture) in pending.iter().filter(|(_, capture)| capture.player >= FIRST_BOT_ID) {
        if now - capture.queued < 0.8 {
            in_flight += 1;
        } else {
            commands.entity(capture_entity).try_despawn();
        }
    }
    if in_flight >= 3 && !terminal {
        return;
    }
    let mut rendered = 0;
    for (camera_entity, mut view, mut camera, mut pose, mut projection) in &mut cameras {
        let Some((entity, player, input, transform, arsenal, def, fitted, stats)) = final_views[view.slot] else { continue };
        let motion = views.motion.get_mut(&player.id).expect("bot motion recorded for each candidate");
        motion.sampled = Some(now);
        if let Some(size) = images.get(&world.0).map(|i| capture_size(i.size(), server.is_some()))
            && images.get(&view.target).is_some_and(|target| target.size() != size)
        {
            images.insert(view.target.id(), target_image(size.x, size.y));
        }
        let mut eye = eye_point(&statics, transform.translation, input);
        eye.y = transform.translation.y + motion.eye;
        *pose = Transform::from_translation(eye).with_rotation(Quat::from_euler(EulerRot::YXZ, input.yaw, input.pitch, 0.0));
        let fov = settings.fov * (1.0 + (stats.ads_fov_at(input.zoom_step) / BASE_FOV - 1.0) * motion.ads);
        *projection = PerspectiveProjection { fov: fov.to_radians(), near: 0.09, far: 600.0, ..default() }.into();
        if let Ok((sky, fog)) = main.single() {
            commands.entity(camera_entity).insert((sky.clone(), fog.clone()));
        }
        let reload = arsenal.reload_progress();
        let animation = animate_gun(def, reload, arsenal.reload_empty, motion.cycle);
        let scoped = stats.scope > 0 && motion.ads > 0.9 && def.mag > 0;
        let scope_kind = if scoped { stats.scope } else { 0 };
        if scope_kind != view.scope_kind {
            view.scope_kind = scope_kind;
            commands.entity(view.scope_root).insert(if scoped { Visibility::Inherited } else { Visibility::Hidden });
            if scoped {
                commands.entity(view.scope_image).insert(ImageNode::new(scopes.image(scope_kind)));
            }
        }
        let gun_pose = if let Ok((mut gun, mut visibility)) = hands.get_mut(view.gun) {
            let hip = 1.0 - motion.ads * motion.ads * (3.0 - 2.0 * motion.ads);
            let equip = GUN_POS.lerp(ads_pose(&sight_line(def, &fitted.equipped), 0.32).translation, 1.0 - hip);
            gun.translation = equip + Vec3::new(0.0, -animation.dip * hip, 0.085 * motion.recoil)
                + Vec3::new(-0.10, 0.025, -0.06) * animation.reload_pose;
            gun.rotation = Quat::from_rotation_x((0.1 * motion.recoil + animation.tilt) * hip)
                * Quat::from_rotation_z(animation.roll * hip);
            *visibility = if scoped { Visibility::Hidden } else { Visibility::Inherited };
            *gun
        } else {
            Transform::IDENTITY
        };
        if let Ok((mut pose, mut visibility)) = hands.get_mut(view.flash) {
            let flash = motion.last_shot.map_or(0.0, |fired| (0.05 - (now - fired)).max(0.0));
            let strength = f32::from(stats.muzzle_flash) * 0.01;
            *visibility = if flash > 0.0 && strength > 0.0 && !scoped { Visibility::Inherited } else { Visibility::Hidden };
            *pose = muzzle_flash_pose(&gun_pose, stats.length, flash, strength, motion.shots);
        }
        let parts = [
            (Vec3::ZERO, true),
            (animation.mag, !animation.mag_hidden),
            (animation.slide, true),
            (animation.shell.unwrap_or(Vec3::ZERO), animation.shell.is_some()),
        ];
        for (part, (position, shown)) in view.pieces.into_iter().zip(parts) {
            if let Ok((mut pose, mut visibility)) = hands.get_mut(part) {
                pose.translation = position;
                *visibility = if shown { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        let appearance = fitted.progression.map_or(0, |value| value.appearance());
        let current = (arsenal.current, fitted.equipped, appearance);
        if view.appearance != Some(current) {
            view.appearance = Some(current);
            let model = views.weapons.entry(current).or_insert_with(|| {
                first_person_gun_models(def, fitted, appearance).map(|model| art.bake(&model, &mut meshes))
            });
            for (part, baked) in view.pieces.into_iter().zip(model) {
                commands.entity(part).despawn_related::<Children>();
                for (mesh, material) in [(&baked.lit, &art.lit), (&baked.unlit, &art.unlit)] {
                    if let Some(mesh) = mesh {
                        commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster, ChildOf(part)));
                    }
                }
            }
        }
        camera.is_active = true;
        view.subject = Some(entity);
        let final_frame = urgent[view.slot].filter(|(killer, _)| *killer == player.id);
        if final_frame.is_some() {
            debug!(killer = player.id, now, "Capturing the bot's killing frame");
        }
        if let Some(image) = images.get(&view.target) {
            queue_bot_frame(&mut commands, player.id, final_frame.map_or(now, |(_, at)| at), final_frame.is_some(), settings.dither, view.target.clone(), image, frame.0);
            rendered += 1;
        }
    }
    if rendered > 0 {
        views.samples = views.samples.wrapping_add(rendered);
        // Leave several whole gameplay frames between secondary draws when the
        // renderer is slow. A fixed cap would schedule another draw every frame.
        let interval = if server.is_some() { SAMPLE_PERIOD } else if priority.1 {
            let budget = if time.delta_secs() > 1.0 / 30.0 { 4.0 } else { 2.0 };
            (time.delta_secs() * budget).max(SAMPLE_PERIOD)
        } else { (time.delta_secs() * 6.0).max(0.125) };
        views.capture_due = now + interval;
    }
}

fn queue_terminal(requests: &mut [Option<(u8, f32)>; TERMINAL_CAMERAS], killer: u8, at: f32) {
    if requests.iter().flatten().any(|(id, _)| *id == killer) {
        return;
    }
    if let Some(slot) = requests.iter_mut().find(|slot| slot.is_none()) {
        *slot = Some((killer, at));
    }
}
