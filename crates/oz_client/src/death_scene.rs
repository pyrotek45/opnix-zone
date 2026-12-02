//! Replay the killer's recorded world through the normal first-person renderer.
//! Recorded actors are presentation entities. They never participate in movement,
//! damage, targeting, or the server's other players' camera recordings.
use crate::{
    ClientSet,
    art::Art,
    avatar::{self, GunCache, Pose, Rig, RobotParts},
    hud::ScopeImages,
    input::Controls,
    killcam::KillCam,
    pov_video::{self, Video},
    settings::Settings,
    view::{FollowPlayer, ViewState, WorldTarget},
};
use bevy::{pbr::NotShadowCaster, platform::collections::HashMap, prelude::*};
use oz_core::content::ShotLook;
use oz_sim::{
    pov::{self, CameraClip, CameraSight, ReceivedCamera},
    prelude::*,
    replay::{DeathClip, DeathReplay, FighterFrame},
};
use std::sync::Arc;

#[derive(Component)]
pub(crate) struct Recorded;

#[derive(Component)]
pub(crate) struct RecordedProjectile {
    pub look: ShotLook,
    pub team: u8,
}

#[derive(Component)]
struct EndsAt(f32);

pub(crate) struct Subject {
    pub player: Player,
    pub health: Health,
    pub mover: Mover,
    pub input: PlayerInput,
    pub arsenal: Arsenal,
    pub position: Transform,
}

impl Subject {
    fn update(&mut self, frame: FighterFrame) {
        crate::theater::update_fighter(&mut self.player, &mut self.health, &mut self.arsenal,
            &mut self.mover, &mut self.input, &mut self.position, frame);
    }
}

struct Playback {
    source: Arc<DeathClip>,
    subject: Subject,
    start: f32,
    at: f32,
    end: f32,
    started: f64,
    last_event: usize,
    layer: Entity,
    world: Entity,
    scope: [Entity; 3],
    sight: CameraSight,
    bodies: HashMap<u8, Entity>,
    projectiles: HashMap<u32, Entity>,
}

#[derive(Resource, Default)]
pub(crate) struct DeathScene {
    last_death: Option<f32>,
    active: Option<Playback>,
    audio_source: Option<oz_sim::pov::CameraDeath>,
}

impl DeathScene {
    pub(crate) fn subject(&self) -> Option<&Subject> {
        self.active.as_ref().map(|play| &play.subject)
    }

    fn close(&mut self, cam: &mut KillCam, video: &mut Video, view: &mut ViewState, commands: &mut Commands) {
        if let Some(play) = self.active.take() {
            commands.entity(play.layer).try_despawn();
            commands.entity(play.world).try_despawn();
            *view = ViewState::default();
        }
        cam.scene_active = false;
        video.scene_sample = None;
    }
}

pub(crate) struct DeathScenePlugin;

impl Plugin for DeathScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DeathScene>()
            .add_systems(OnExit(MatchPhase::Active), |mut scene: ResMut<DeathScene>| *scene = DeathScene::default())
            .add_systems(Update, (select, animate).chain().in_set(ClientSet::Present)
                .before(FollowPlayer).before(avatar::AnimateRigs).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, scope.after(FollowPlayer).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

// A recorded picture is usable as-is only when it has the viewer's native
// pixels and a consistent, real frame cadence, including the killing frame.
fn matches_view(clip: &CameraClip, size: UVec2, dither: bool) -> bool {
    clip.native_dither == Some(dither) && clip.frames.len() >= 2 && clip.duration_ms > 0
        && clip.frames.last().is_some_and(|last| last.milliseconds == clip.duration_ms)
        && (clip.frames.len() - 1) * 1000 >= usize::from(clip.duration_ms) * 27
        && clip.frames.windows(2).all(|w| w[1].milliseconds.saturating_sub(w[0].milliseconds) <= 65)
        && clip.frames.iter().all(|frame| {
            image::ImageReader::with_format(std::io::Cursor::new(frame.webp.as_slice()), image::ImageFormat::WebP)
                .into_dimensions().ok() == Some((size.x, size.y))
        })
}

#[allow(clippy::too_many_arguments)]
fn select(
    time: Res<Time<Real>>, controls: Res<Controls>, state: Res<MatchState>, mut commands: Commands,
    (mut incoming, source): (ResMut<ReceivedCamera>, Res<DeathReplay>),
    (target, images, settings): (Res<WorldTarget>, Res<Assets<Image>>, Res<Settings>),
    mut scene: ResMut<DeathScene>, mut cam: ResMut<KillCam>, mut video: ResMut<Video>, mut view: ResMut<ViewState>,
    scopes: Res<ScopeImages>, content: Res<Content>,
    #[cfg(feature = "audio")] history: Res<pov_video::CameraHistory>,
    #[cfg(feature = "audio")] mut audio: EventWriter<pov_video::ClipAudio>,
) {
    if !matches!(state.phase, Phase::Live | Phase::Won) {
        scene.close(&mut cam, &mut video, &mut view, &mut commands);
        scene.audio_source = None;
        incoming.0 = None;
        return;
    }
    let skip = controls.jump_pressed || controls.ui.accept || controls.ui.back || controls.fire_pressed;
    if scene.active.as_ref().is_some_and(|play| play.at >= play.end || skip) {
        scene.close(&mut cam, &mut video, &mut view, &mut commands);
    }
    if let Some(recording) = incoming.0.take()
        && scene.last_death.is_none_or(|last| recording.request.death > last)
    {
        if images.get(&target.0).is_some_and(|image| matches_view(&recording.clip, image.size(), settings.dither)) {
            scene.close(&mut cam, &mut video, &mut view, &mut commands);
            scene.last_death = Some(recording.request.death);
            video.queue_death(recording.request.killer, recording.request.death, recording.clip);
        } else {
            scene.audio_source = Some(recording);
        }
    }
    let Some(source) = source.0.as_ref().filter(|source| scene.last_death.is_none_or(|last| source.death > last)) else { return };
    let Some(first) = source.clip.frames().iter().find(|frame| frame.fighters.iter().any(|p| p.id == source.killer)) else { return };
    let start = first.time.max(source.death - pov::SECONDS);
    let Some(sample) = source.clip.fighter_at(source.killer, start) else { return };
    let end = source.clip.frames().last().map_or(source.death, |f| f.time.min(source.death + 0.30));
    scene.close(&mut cam, &mut video, &mut view, &mut commands);
    video.stop(&mut commands);
    cam.video_active = false;
    let name = first.state.roster.iter().find(|r| r.id == source.killer).or_else(|| state.roster.iter().find(|r| r.id == source.killer))
        .map_or("OPPONENT", |r| r.name.as_str());
    let (layer, scope) = pov_video::overlay(&mut commands, &scopes, target.0.clone(), 100.0, 100.0, name, None, controls.gamepad);
    let world = commands.spawn((MatchEntity, Recorded, Transform::IDENTITY, Visibility::Inherited)).id();
    let mut subject = Subject {
        player: Player::new(source.killer, name, sample.team), health: sample.health, mover: Mover::default(),
        input: sample.input, arsenal: oz_sim::session::new_arsenal(&content, source.clip.rules()), position: Transform::default(),
    };
    subject.update(sample);
    view.set_recorded_subject(&sample);
    #[cfg(feature = "audio")]
    {
        let (mut sounds, mut ambience) = history.audio(source.killer, start, source.death);
        if let Some(recording) = scene.audio_source.take().filter(|r| r.request.killer == source.killer && r.request.death == source.death) {
            // A renderer can begin its recording later than the simulation.
            // Align both tracks to the same killing tick.
            let offset = ((source.death - start) * 1000.0).round() as i32 - i32::from(recording.clip.duration_ms);
            let shift = |ms: u16| u16::try_from(i32::from(ms) + offset).ok();
            if !recording.clip.sounds.is_empty() {
                sounds = recording.clip.sounds.into_iter().filter_map(|mut s| { s.milliseconds = shift(s.milliseconds)?; Some(s) }).collect();
            }
            if !recording.clip.ambience.is_empty() {
                ambience = recording.clip.ambience.into_iter().filter_map(|mut s| { s.milliseconds = shift(s.milliseconds)?; Some(s) }).collect();
            }
        }
        if sounds.is_empty() { sounds = replay_sounds(source, start, end); }
        audio.write(pov_video::ClipAudio { layer, sounds, ambience, duration_ms: ((end - start) * 1000.0).round() as u16 });
    }
    scene.audio_source = None;
    cam.scene_active = true;
    scene.last_death = Some(source.death);
    let last_event = source.clip.events().partition_point(|event| event.time < start);
    scene.active = Some(Playback { source: Arc::clone(source), subject, start, at: start, end,
        started: time.elapsed_secs_f64(), last_event, layer, world, scope, sight: CameraSight::default(),
        bodies: HashMap::default(), projectiles: HashMap::default() });
}

#[cfg(feature = "audio")]
fn replay_sounds(source: &DeathClip, start: f32, end: f32) -> Vec<pov::CameraSound> {
    use oz_core::synth::{Sfx, Space};
    source.clip.events().iter().filter(|event| (start..=end).contains(&event.time)).filter_map(|event| {
        let ear = source.clip.fighter_at(source.killer, event.time)?;
        let listener = Transform::from_translation(ear.feet + Vec3::Y * ear.input.eye()).with_rotation(ear.input.look());
        let (sfx, at, gain) = match event.event {
            FxEvent::Shot { sound, by, from, quiet, .. } => (Sfx::Shot(sound), (by != source.killer).then_some(from), if quiet { 0.28 } else { 0.70 }),
            FxEvent::Explosion { at, .. } => (Sfx::Explosion, Some(at), 0.85),
            FxEvent::Killed { victim, .. } => (Sfx::LimbOff, Some(source.clip.fighter_at(victim, event.time)?.feet), 0.60),
            _ => return None,
        };
        let mut sound = crate::audio::recorded_sound(sfx, at, Some(&listener), Space::Open, 0, gain, 1.0)?;
        sound.milliseconds = ((event.time - start) * 1000.0).round() as u16;
        Some(sound)
    }).collect()
}

#[allow(clippy::too_many_arguments)]
fn animate(
    time: Res<Time<Real>>, mut scene: ResMut<DeathScene>, mut video: ResMut<Video>, mut commands: Commands,
    art: Res<Art>, content: Res<Content>, parts: Res<RobotParts>, mut cache: ResMut<GunCache>, mut meshes: ResMut<Assets<Mesh>>,
    mut bodies: Query<(&mut Transform, &mut Rig, &mut Pose)>,
    mut shots: Query<&mut Transform, (With<RecordedProjectile>, Without<Rig>)>, effects: Query<(Entity, &EndsAt)>,
) {
    let Some(play) = &mut scene.active else { return };
    let clip = &play.source.clip;
    play.at = (play.start + (time.elapsed_secs_f64() - play.started) as f32).min(play.end);
    let sample = clip.fighter_at(play.source.killer, play.at);
    if let Some(sample) = sample { play.subject.update(sample); }
    video.scene_sample = Some((play.source.killer, play.source.death, ((play.at - play.start) * 1000.0).round() as u16));
    let after = clip.frames().partition_point(|frame| frame.time <= play.at);
    let Some(frame) = after.checked_sub(1).and_then(|i| clip.frames().get(i)) else { return };
    let next = clip.frames().get(after);
    let fraction = next.map_or(0.0, |next| ((play.at - frame.time) / (next.time - frame.time)).clamp(0.0, 1.0));
    play.bodies.retain(|id, entity| {
        let keep = frame.fighters.binary_search_by_key(id, |s| s.id).is_ok();
        if !keep { commands.entity(*entity).try_despawn(); }
        keep
    });
    for fighter in frame.fighters.iter().filter(|fighter| fighter.id != play.source.killer) {
        let s = clip.fighter_seen_at(fighter.id, play.at, sample.map_or(0.0, |f| f.world_delay)).unwrap_or(*fighter);
        let transform = Transform::from_translation(s.feet).with_rotation(Quat::from_rotation_y(s.input.yaw));
        let pose = Pose {
            speed: if s.input.movement.y < -0.1 { -s.speed } else { s.speed },
            stance: s.input.stance, pitch: s.input.pitch, aiming: s.input.held(buttons::AIM),
            reloading: s.reload > 0.0, sprinting: s.input.held(buttons::SPRINT), dead: !s.health.alive(),
            lean: f32::from(s.input.lean), blind: s.input.held(buttons::BLIND), ..default()
        };
        if let Some((mut at, mut rig, mut current)) = play.bodies.get(&s.id).and_then(|e| bodies.get_mut(*e).ok()) {
            *at = transform;
            *current = pose;
            fit(&mut commands, &art, &content, &mut cache, &mut meshes, &mut rig, &s);
        } else {
            let root = commands.spawn((transform, Visibility::Inherited, ChildOf(play.world))).id();
            let mut rig = avatar::spawn_robot(&mut commands, &art, &parts, root, s.team, None);
            fit(&mut commands, &art, &content, &mut cache, &mut meshes, &mut rig, &s);
            commands.entity(root).insert((rig, pose));
            play.bodies.insert(s.id, root);
        }
    }
    play.projectiles.retain(|id, e| {
        let keep = frame.projectiles.iter().any(|p| p.id == *id);
        if !keep { commands.entity(*e).try_despawn(); }
        keep
    });
    for p in &frame.projectiles {
        let at = next.and_then(|f| f.projectiles.iter().find(|q| q.id == p.id)).map_or(p.at, |q| p.at.lerp(q.at, fraction));
        let mut transform = Transform::from_translation(at);
        if let Some(dir) = p.velocity.try_normalize() { transform.look_to(dir, Vec3::Y); }
        if let Some(mut shot) = play.projectiles.get(&p.id).and_then(|e| shots.get_mut(*e).ok()) {
            *shot = transform;
        } else {
            let root = commands.spawn((RecordedProjectile { team: p.team, look: ShotLook::from_index(p.look) },
                transform, Visibility::Inherited, ChildOf(play.world))).id();
            play.projectiles.insert(p.id, root);
        }
    }
    for (entity, end) in &effects {
        if end.0 < play.at { commands.entity(entity).try_despawn(); }
    }
    let end = clip.events().partition_point(|event| event.time <= play.at);
    for event in &clip.events()[play.last_event..end] {
        let (shape, paint, transform, life) = match event.event {
            FxEvent::Shot { from, to, beam, tracer, .. } => {
                let span = to - from;
                let Some(dir) = span.try_normalize() else { continue };
                let width = if beam { 0.05 } else { 0.019 };
                (Shape::Cube, tracer, Transform::from_translation(from + span * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Z, dir))
                    .with_scale(Vec3::new(width, width, span.length())), 0.075)
            }
            FxEvent::Explosion { at, radius } => (Shape::Shard, Paint::Glow, Transform::from_translation(at)
                .with_scale(Vec3::splat(radius * 0.45)), 0.14),
            _ => continue,
        };
        if event.time + life >= play.at {
            commands.spawn((EndsAt(event.time + life), Mesh3d(art.primitive(shape)), MeshMaterial3d(art.paint(paint)),
                transform, NotShadowCaster, ChildOf(play.world)));
        }
    }
    play.last_event = end;
}

fn fit(commands: &mut Commands, art: &Art, content: &Content, cache: &mut GunCache, meshes: &mut Assets<Mesh>, rig: &mut Rig, sample: &FighterFrame) {
    if let Some(w) = sample.equipped {
        avatar::equip_rig(commands, art, content, cache, meshes, rig,
            (sample.equipped_slot, w.equipped, w.progression.map_or(0, |p| p.appearance())));
    }
    if rig.hidden != sample.limbs_lost {
        rig.hidden = sample.limbs_lost;
        crate::wreck::visible_parts(rig, sample.limbs_lost, |part, hidden| {
            commands.entity(part).insert(if hidden { Visibility::Hidden } else { Visibility::Inherited });
        });
    }
}

fn scope(mut scene: ResMut<DeathScene>, view: Res<ViewState>, scopes: Res<ScopeImages>, mut commands: Commands) {
    let Some(play) = &mut scene.active else { return };
    let sight = if view.scoped > 0.5 { CameraSight { mask: view.scope_kind, power: view.scope_power.unwrap_or(0) } } else { CameraSight::default() };
    pov_video::set_sight(&mut play.sight, play.scope, sight, &scopes, &mut commands);
}
