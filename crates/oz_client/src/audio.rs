//! Sound playback. Every sound is synthesised at startup by `oz_core::synth`.
//!
//! * **Spatial:** sounds with a position are panned between the ears and fade
//!   with distance (full volume within ~12 m, inverse-square beyond).
//! * **Acoustic space:** each positional sound picks a take rendered for where
//!   it happens - open air, a room (short reverb) or far away (dull, with a
//!   long tail). A wall between it and you muffles it further.
//! * **Variety:** busy sounds have several takes plus a little random pitch.
//! * **Ears:** a flashbang leaves everything muffled under a ringing tone.
//! * **Ambience:** surf, wind, rain (thunder now and then), birds by day, a
//!   machine drone at night - mixed by weather, time of day and whether you
//!   are indoors.
//! * **Sound packs:** any sound can be replaced by recordings. Put WAV files
//!   in a `sounds` folder (next to the game, in the working directory, or in
//!   the settings folder) named after the sound - `shot_3.wav`, `step.wav`,
//!   `step_wood.wav`, `explosion.wav`... - and add `_2`, `_3` for extra takes.
//!   See [`file_name`] for the names.

use crate::{ClientSet, fx::PlaySfx, pov_video::{CameraHistory, ClipAudio, VideoPlayback}, settings::Settings, view::WorldCamera};
use bevy::{
    audio::{Decodable, DefaultSpatialScale, Source, SpatialScale, Volume},
    platform::collections::HashMap,
    prelude::*,
};
use oz_core::{
    synth::{self, Sfx, Space},
    worldgen::Weather,
};
use oz_sim::{net::ServerClock, pov::{CameraAmbience, CameraSound}, prelude::*};

const SOUND_REACH: f32 = 160.0;
const SPATIAL_SCALE: f32 = 1.0 / 12.0;
const EAR_SPAN: f32 = 0.35;
const AMBIENCE_LAYERS: [Sfx; 4] = [Sfx::Surf, Sfx::NightDrone, Sfx::Rain, Sfx::Wind];
const AMBIENCE_INTERVAL: f32 = 0.1;

fn dynamic_gain(sound: Sfx, quiet: bool) -> f32 {
    if quiet && matches!(sound, Sfx::Shot(_) | Sfx::EnemyShot | Sfx::Explosion | Sfx::Rumble | Sfx::Crack | Sfx::Jet | Sfx::Thunder | Sfx::Alarm) {
        0.54
    } else {
        1.0
    }
}

#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct RecordAudio;

#[derive(Resource)]
struct SoundBank {
    clips: HashMap<(Sfx, Space), Vec<Handle<AudioSource>>>,
    /// When each sound last played near a spot, to stop a horde stacking one sample fifty times.
    last: HashMap<(Sfx, i32, i32), f32>,
}

#[derive(Component)]
struct Ambience(usize);

#[derive(Resource, Default)]
struct AmbientLevels([f32; AMBIENCE_LAYERS.len()]);

/// A looping sound attached to a moving thing (a rocket's motor, a drone's rotors).
#[derive(Component)]
pub struct Engine;

#[derive(Component)]
struct EngineLoop;

pub struct AudioFxPlugin;

impl Plugin for AudioFxPlugin {
    fn build(&self, app: &mut App) {
        // Full volume within about 12 m, then inverse-square falloff.
        app.insert_resource(DefaultSpatialScale(SpatialScale::new(SPATIAL_SCALE)))
            .init_resource::<AmbientLevels>()
            .add_systems(Startup, setup)
            .configure_sets(Update, RecordAudio.in_set(ClientSet::Present).after(crate::view::FollowPlayer).after(crate::fx::GameSounds))
            .add_systems(Update, (play, record_bots.run_if(in_state(MatchPhase::Active))).in_set(RecordAudio))
            .add_systems(Update, record_ambience.in_set(RecordAudio).after(ambience).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, play_clip.after(VideoPlayback))
            .add_systems(Update, (ambience, thunder, engines, engine_volume, listen));
    }
}

/// The file name a sound pack uses for a sound: `Shot(3)` -> `shot_3`, `StepWood` -> `step_wood`.
pub fn file_name(sfx: Sfx) -> String {
    let debug = format!("{sfx:?}").replace(['(', ')'], "_");
    let mut name = String::new();
    for (i, c) in debug.trim_end_matches('_').chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 && !name.ends_with('_') {
            name.push('_');
        }
        name.push(c.to_ascii_lowercase());
    }
    name
}

/// Folders searched for sound-pack WAV files.
fn pack_folders() -> Vec<std::path::PathBuf> {
    let mut folders = vec![std::path::PathBuf::from("sounds")];
    if let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|p| p.join("sounds"))) {
        folders.push(dir);
    }
    if let Some(dir) = crate::settings::config_dir() {
        folders.push(dir.join("sounds"));
    }
    folders
}

/// Recorded takes for a sound from a sound pack, if any.
fn pack_takes(folders: &[std::path::PathBuf], sfx: Sfx) -> Vec<Vec<u8>> {
    let name = file_name(sfx);
    let mut takes = Vec::new();
    for folder in folders {
        for suffix in std::iter::once(String::new()).chain((1..10).map(|n| format!("_{n}"))) {
            if let Ok(bytes) = std::fs::read(folder.join(format!("{name}{suffix}.wav"))) {
                takes.push(bytes);
            }
        }
        if !takes.is_empty() {
            break;
        }
    }
    takes
}

fn setup(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let mut clips: HashMap<(Sfx, Space), Vec<Handle<AudioSource>>> = HashMap::default();
    let folders = pack_folders();
    for sfx in Sfx::all() {
        // Recordings from a sound pack win over the synthesiser.
        let recorded = pack_takes(&folders, sfx);
        if !recorded.is_empty() {
            info!("sound pack: {} take(s) for {}", recorded.len(), file_name(sfx));
            let takes: Vec<Handle<AudioSource>> = recorded.into_iter().map(|bytes| sources.add(AudioSource { bytes: bytes.into() })).collect();
            for space in [Space::Open, Space::Room, Space::Far] {
                clips.insert((sfx, space), takes.clone());
            }
            continue;
        }
        let spaces: &[Space] = if sfx.spatial_variants() { &[Space::Open, Space::Room, Space::Far] } else { &[Space::Open] };
        for space in spaces {
            let takes = (0..sfx.variants()).map(|take| sources.add(AudioSource { bytes: synth::wav(&synth::render_in(sfx, take, *space)).into() })).collect();
            clips.insert((sfx, *space), takes);
        }
    }
    for (layer, sfx) in AMBIENCE_LAYERS.into_iter().enumerate() {
        commands.spawn((Ambience(layer), AudioPlayer::new(clips[&(sfx, Space::Open)][0].clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))));
    }
    commands.insert_resource(SoundBank { clips, last: HashMap::default() });
}

/// The camera hears: give it ears.
fn listen(mut commands: Commands, cameras: Query<Entity, (With<WorldCamera>, Without<SpatialListener>)>) {
    for camera in &cameras {
        commands.entity(camera).insert(SpatialListener::new(EAR_SPAN));
    }
}

fn footstep(sfx: Sfx) -> bool {
    matches!(sfx, Sfx::Step | Sfx::StepSoft | Sfx::StepHeavy | Sfx::StepWood | Sfx::Crawl | Sfx::Land | Sfx::Jump)
}

/// A one-shot sound from the game: stopped when a match ends so none leaks into the next.
#[derive(Component)]
struct MatchSound;

/// Is there a roof over this point?
fn indoors(statics: &Statics, at: Vec3) -> bool {
    statics.raycast(at + Vec3::Y * 0.3, Vec3::Y, 9.0).is_some()
}

fn acoustics(sfx: Sfx, at: Option<Vec3>, ears: Option<Vec3>, distance: f32, statics: Option<&Statics>, ears_inside: bool) -> (Space, f32) {
    let occluded = match (at, ears, statics) {
        (Some(at), Some(ears), Some(statics)) if distance > 2.0 => {
            let span = at + Vec3::Y * 0.6 - ears;
            statics.raycast(ears, span / distance.max(1e-3), distance - 0.8).is_some()
        }
        _ => false,
    };
    let space = if !sfx.spatial_variants() {
        Space::Open
    } else if distance > 45.0 || (occluded && distance > 15.0) {
        Space::Far
    } else {
        let inside = at.zip(statics).map_or(ears_inside, |(at, statics)| indoors(statics, at));
        if inside { Space::Room } else { Space::Open }
    };
    (space, if occluded { 0.55 } else { 1.0 })
}

/// Uses the same ear spacing and attenuation as live spatial playback.
pub(crate) fn recorded_sound(sfx: Sfx, at: Option<Vec3>, ears: Option<&Transform>, space: Space, take: usize, gain: f32, speed: f32) -> Option<CameraSound> {
    if !CameraSound::recordable(sfx) {
        return None;
    }
    let channels = at.zip(ears).filter(|(at, ears)| at.distance_squared(ears.translation) > 0.25).map_or([gain; 2], |(at, ears)| {
        let span = at - ears.translation;
        let offset = ears.right().as_vec3() * (EAR_SPAN * 0.5);
        let left = (span + offset).length();
        let right = (span - offset).length();
        let ear_gain = |distance: f32, other: f32| {
            let direction = (((distance - other) / EAR_SPAN + 1.0) / 4.0 + 0.5).min(1.0);
            gain * direction * (distance * SPATIAL_SCALE).max(1.0).powi(-2)
        };
        [ear_gain(left, right), ear_gain(right, left)]
    });
    let gain = channels.map(|gain| (gain * 100.0).round().clamp(0.0, 100.0) as u8);
    (gain != [0, 0]).then_some(CameraSound { milliseconds: 0, sfx, space, take: take as u8, gain, speed: (speed * 100.0).round().clamp(50.0, 230.0) as u8 })
}

#[allow(clippy::too_many_arguments)]
fn play(
    mut events: EventReader<PlaySfx>,
    mut bank: ResMut<SoundBank>,
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    statics: Option<Res<Statics>>,
    view: Option<Res<crate::view::ViewState>>,
    listener: Query<&Transform, With<WorldCamera>>,
    mut waiting: Local<Vec<(f32, PlaySfx)>>,
    mut seed: Local<u32>,
    (phase, playing, mut was_active): (Res<State<MatchPhase>>, Query<Entity, With<MatchSound>>, Local<bool>),
    (cam, mut muted): (Res<crate::killcam::KillCam>, Local<bool>),
    (mut history, sim_time, role, clock): (ResMut<CameraHistory>, Res<Time>, Res<NetRole>, Res<ServerClock>),
    (local, state, screen, spectator): (Query<(&Player, &Health), With<LocalPlayer>>, Option<Res<MatchState>>, Res<crate::ui::Screen>, Res<crate::spectate::Spectate>),
) {
    let now = time.elapsed_secs();
    // Leaving a match (or starting a new one) is a clean break: nothing still ringing or
    // waiting to go off carries over from the last game.
    let active = *phase.get() == MatchPhase::Active;
    if active != *was_active {
        *was_active = active;
        waiting.clear();
        for entity in &playing {
            commands.entity(entity).despawn();
        }
        events.clear();
    }
    if cam.video_active {
        if !*muted {
            for entity in &playing {
                commands.entity(entity).try_despawn();
            }
        }
        *muted = true;
        waiting.clear();
        events.clear();
        return;
    }
    *muted = false;
    let listener = listener.single().ok();
    let ears = listener.map(|t| t.translation);
    let recorder = if active && state.is_some_and(|state| matches!(state.phase, Phase::Live | Phase::Won))
        && *screen == crate::ui::Screen::None && !spectator.enabled && !cam.playing()
    {
        local.single().ok().filter(|(_, health)| health.alive()).map(|(player, _)| {
            let now = sim_time.elapsed_secs();
            (player.id, if *role == NetRole::Client { clock.now(now) } else { now })
        })
    } else {
        None
    };
    // Delayed sounds join the queue until they are due.
    for event in events.read() {
        waiting.push((now + event.delay, *event));
    }
    let (due, later): (Vec<_>, Vec<_>) = waiting.drain(..).partition(|(at, _)| *at <= now);
    *waiting = later;
    // A flashbang leaves the world muffled for a while.
    let deafened = view.as_ref().map_or(0.0, |v| v.blind.min(1.0));
    let ears_inside = ears.zip(statics.as_deref()).is_some_and(|(at, s)| indoors(s, at - Vec3::Y * 1.5));

    for (_, event) in due {
        let distance = event.at.zip(ears).map_or(0.0, |(at, ears)| at.distance(ears));
        if distance > SOUND_REACH {
            continue;
        }
        let bucket = event.at.map_or((0, 0), |at| ((at.x / 4.0) as i32, (at.z / 4.0) as i32));
        let key = (event.sfx, bucket.0, bucket.1);
        if bank.last.get(&key).is_some_and(|last| now - last < 0.035) {
            continue;
        }
        let (space, muffle) = acoustics(event.sfx, event.at, ears, distance, statics.as_deref(), ears_inside);
        let Some(takes) = bank.clips.get(&(event.sfx, space)).or_else(|| bank.clips.get(&(event.sfx, Space::Open))) else { continue };
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let take = (*seed >> 16) as usize % takes.len();
        let clip = takes[take].clone();
        bank.last.insert(key, now);

        // Nothing plays at exactly the same level twice.
        let musical = matches!(event.sfx, Sfx::UiMove | Sfx::UiAccept | Sfx::UiDeny | Sfx::Buy | Sfx::Dawn | Sfx::Horn | Sfx::Kill | Sfx::Streak | Sfx::Medal | Sfx::Headshot);
        // Level and pitch from their own scrambles of the seed, so they never move together.
        let mix = |salt: u32| {
            let mut x = seed.wrapping_add(salt).wrapping_mul(0x9e37_79b9);
            x ^= x >> 15;
            x = x.wrapping_mul(0x85eb_ca6b);
            x ^= x >> 13;
            (x & 0xffff) as f32 / 65536.0 - 0.5
        };
        let jitter = mix(0x51ed);
        // Feet are quieter than they were, and no two land alike.
        let level = if musical { 1.0 } else if footstep(event.sfx) { 0.6 * (1.0 + jitter * 0.6) } else { 1.0 + jitter * 0.25 };
        // 0.7 of headroom so a firefight's many layers do not clip when they stack.
        let gain = 0.7 * event.volume * level * muffle * (1.0 - deafened * 0.85);
        // A little random pitch stops repeated sounds from feeling machine-stamped.
        let wobble = mix(0xa3c5);
        let speed = event.pitch * if musical { 1.0 } else { 1.0 + wobble * if footstep(event.sfx) { 0.22 } else { 0.12 } };
        if let Some((player, stamp)) = recorder
            && let Some(sound) = recorded_sound(event.sfx, event.at, listener, space, take, gain, speed)
        {
            history.record_sound(player, stamp, sound);
        }
        let group = if event.sfx == Sfx::Thunder { settings.ambience_volume } else { settings.effects_volume };
        let gain = gain * settings.volume * group * dynamic_gain(event.sfx, settings.quiet_mix);
        if gain < 0.01 {
            continue;
        }
        let playback = PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gain)).with_speed(speed);
        match event.at {
            Some(at) if distance > 0.5 => {
                commands.spawn((MatchSound, AudioPlayer::new(clip), playback.with_spatial(true), Transform::from_translation(at)));
            }
            _ => {
                commands.spawn((MatchSound, AudioPlayer::new(clip), playback));
            }
        }
    }
    bank.last.retain(|_, at| now - *at < 1.0);
}

/// Bots have no physical audio listener. Use the same emitted effects and
/// acoustic model from the camera pose each bot actually aimed from.
fn record_bots(
    mut sounds: EventReader<PlaySfx>, time: Res<Time>, state: Res<MatchState>, statics: Res<Statics>,
    players: Query<(Entity, &Player, &PlayerInput, &Transform, &Health, Option<&oz_sim::bots::Bot>)>,
    observer: Res<crate::spectate::Spectate>,
    bank: Res<SoundBank>, mut history: ResMut<CameraHistory>, mut seed: Local<u32>,
) {
    if !matches!(state.phase, Phase::Live | Phase::Won) {
        sounds.clear();
        return;
    }
    let events: Vec<_> = sounds.read().filter(|event| event.at.is_some() && CameraSound::recordable(event.sfx)).collect();
    if events.is_empty() {
        return;
    }
    let humans: Vec<_> = players.iter().filter_map(|(_, player, _, position, _, bot)| {
        bot.is_none().then_some((player.team, position.translation))
    }).collect();
    let now = time.elapsed_secs();
    for (entity, player, input, transform, health, brain) in &players {
        let Some(brain) = brain else { continue };
        let human_near = humans.iter().any(|(team, position)| {
            *team != player.team && position.distance_squared(transform.translation) < crate::bot_pov::LOOK_RANGE.powi(2)
        });
        let human_focused = brain.focus_target().and_then(|target| players.get(target).ok()).is_some_and(|(.., bot)| bot.is_none());
        let watched = observer.enabled && observer.target == Some(entity);
        let live_mix = health.alive() && (human_near || human_focused || watched);
        if !live_mix && !events.iter().any(|event| event.shooter == Some(player.id)) {
            continue;
        }
        let at = oz_sim::player::eye_point(&statics, transform.translation, input);
        let ears = Transform::from_translation(at).with_rotation(input.look());
        let ears_inside = indoors(&statics, at - Vec3::Y * 1.5);
        for event in &events {
            let own = event.shooter == Some(player.id);
            if !live_mix && !own {
                continue;
            }
            let source = event.at.filter(|_| !own);
            let distance_squared = source.map_or(0.0, |source| source.distance_squared(at));
            if distance_squared > SOUND_REACH * SOUND_REACH {
                continue;
            }
            let distance = distance_squared.sqrt();
            let (space, muffle) = acoustics(event.sfx, source, Some(at), distance, Some(&statics), ears_inside);
            let Some(takes) = bank.clips.get(&(event.sfx, space)).or_else(|| bank.clips.get(&(event.sfx, Space::Open))) else { continue };
            *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let take = (*seed >> 16) as usize % takes.len();
            let jitter = ((*seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 0.12;
            let lead = now + event.delay;
            if let Some(sound) = recorded_sound(event.sfx, source, Some(&ears), space, take, event.volume * 0.7 * muffle, event.pitch * (1.0 + jitter)) {
                history.record_sound(player.id, lead, sound);
            }
        }
    }
}

fn ambient_levels(day: f32, weather: Weather, inside: bool, deafened: f32) -> [f32; AMBIENCE_LAYERS.len()] {
    let roof: f32 = if inside { 0.35 } else { 1.0 };
    let rain = if weather == Weather::Rain { 0.55 * roof.max(0.5) } else { 0.0 };
    let wind = match weather {
        Weather::Rain | Weather::Overcast => 0.35 * roof,
        Weather::Fog => 0.22 * roof,
        Weather::Clear => 0.1 * roof,
    };
    [0.22 * roof, (1.0 - day) * 0.4, rain, wind].map(|gain| gain * (1.0 - deafened * 0.8))
}

fn record_ambience(
    time: Res<Time>, real: Res<Time<Real>>, state: Res<MatchState>, statics: Res<Statics>,
    role: Res<NetRole>, clock: Res<ServerClock>, levels: Res<AmbientLevels>,
    (screen, spectator, cam): (Res<crate::ui::Screen>, Res<crate::spectate::Spectate>, Res<crate::killcam::KillCam>),
    listeners: Query<(Entity, &Player, &Transform, &Health, Has<LocalPlayer>, Has<oz_sim::bots::Bot>)>,
    mut history: ResMut<CameraHistory>, mut next: Local<f32>, mut humans: Local<Vec<(u8, Vec3)>>,
) {
    if !matches!(state.phase, Phase::Live | Phase::Won) {
        return;
    }
    let now = time.elapsed_secs();
    if now + 0.002 < *next {
        return;
    }
    *next = now + AMBIENCE_INTERVAL;
    let phase_ms = (real.elapsed_secs_f64() * 1000.0) as u32;
    let local_camera = *screen == crate::ui::Screen::None && !spectator.enabled && !cam.playing();
    humans.clear();
    humans.extend(listeners.iter().filter_map(|(_, player, at, _, _, bot)| (!bot).then_some((player.team, at.translation))));
    for (entity, player, transform, health, local, bot) in &listeners {
        if !health.alive() {
            continue;
        }
        if local && local_camera {
            let stamp = if *role == NetRole::Client { clock.now(now) } else { now };
            if !matches!(*role, NetRole::Client) || clock.synced {
                history.record_ambience(player.id, stamp, phase_ms, levels.0);
            }
        } else if bot && (spectator.target == Some(entity) || humans.iter().any(|(team, at)| {
            *team != player.team && at.distance_squared(transform.translation) < crate::bot_pov::LOOK_RANGE.powi(2)
        })) {
            let gains = ambient_levels(state.daylight, state.weather, indoors(&statics, transform.translation), 0.0);
            history.record_ambience(player.id, now, phase_ms, gains);
        }
    }
}

struct MonoTake {
    samples: Vec<f32>,
    rate: u32,
}

impl MonoTake {
    fn decode(source: &AudioSource, max_seconds: usize) -> Self {
        let decoder = source.decoder();
        let channels = usize::from(decoder.channels());
        let rate = decoder.sample_rate();
        let samples: Vec<_> = decoder.convert_samples::<f32>().take(max_seconds * rate as usize * channels).collect();
        let samples = samples.chunks_exact(channels).map(|frame| frame.iter().sum::<f32>() / channels as f32).collect();
        Self { samples, rate }
    }

    fn mix(&self, output: &mut [[f32; 2]], sound: &CameraSound, quiet: bool, volume: f32) {
        let start = usize::from(sound.milliseconds) * synth::SAMPLE_RATE as usize / 1000;
        let step = f64::from(self.rate) / f64::from(synth::SAMPLE_RATE) * f64::from(sound.speed) * 0.01;
        let level = 0.01 * dynamic_gain(sound.sfx, quiet) * volume;
        let volume = sound.gain.map(|gain| f32::from(gain) * level);
        for (index, frame) in output.iter_mut().skip(start).enumerate() {
            let position = index as f64 * step;
            let whole = position as usize;
            let Some(&a) = self.samples.get(whole) else { break };
            let b = self.samples.get(whole + 1).copied().unwrap_or(0.0);
            let sample = a + (b - a) * position.fract() as f32;
            frame[0] += sample * volume[0];
            frame[1] += sample * volume[1];
        }
    }

    fn mix_loop(&self, output: &mut [[f32; 2]], samples: &[CameraAmbience], layer: usize, volume: f32) {
        if self.samples.is_empty() || !samples.iter().any(|sample| sample.gains[layer] > 0) {
            return;
        }
        let sample_index = |milliseconds: u16| usize::from(milliseconds) * synth::SAMPLE_RATE as usize / 1000;
        let lengths = self.samples.len() as f64;
        let step = f64::from(self.rate) / f64::from(synth::SAMPLE_RATE);
        let mut position = (f64::from(samples[0].phase_ms) * f64::from(self.rate) / 1000.0) % lengths;
        let level = |sample: &CameraAmbience| f32::from(sample.gains[layer]) * 0.01 * volume;
        for (index, sample) in samples.iter().enumerate() {
            let start = sample_index(sample.milliseconds).min(output.len());
            let next = samples.get(index + 1);
            let end = next.map_or(output.len(), |sample| sample_index(sample.milliseconds).min(output.len()));
            let mut gain = level(sample);
            let slope = next.map_or(0.0, |next| (level(next) - gain) / (end - start).max(1) as f32);
            for frame in &mut output[start..end] {
                let whole = position as usize;
                let a = self.samples[whole];
                let b = self.samples.get(whole + 1).copied().unwrap_or(self.samples[0]);
                let mixed = (a + (b - a) * position.fract() as f32) * gain;
                frame[0] += mixed;
                frame[1] += mixed;
                position += step;
                if position >= lengths {
                    position %= lengths;
                }
                gain += slope;
            }
        }
    }
}

fn play_clip(mut clips: EventReader<ClipAudio>, mut assets: ResMut<Assets<AudioSource>>, bank: Res<SoundBank>, settings: Res<Settings>, mut commands: Commands) {
    if settings.volume < 0.01 || settings.effects_volume.max(settings.ambience_volume) < 0.01 {
        clips.clear();
        return;
    }
    for clip in clips.read() {
        let Ok(mut layer) = commands.get_entity(clip.layer) else { continue };
        let mut takes: HashMap<AssetId<AudioSource>, MonoTake> = HashMap::default();
        let length = usize::from(clip.duration_ms) * synth::SAMPLE_RATE as usize / 1000;
        let mut output = vec![[0.0f32; 2]; length];
        for sound in &clip.sounds {
            let Some(variants) = bank.clips.get(&(sound.sfx, sound.space)).or_else(|| bank.clips.get(&(sound.sfx, Space::Open))) else { continue };
            let Some(handle) = variants.get(usize::from(sound.take) % variants.len()) else { continue };
            let Some(source) = assets.get(handle) else { continue };
            let volume = if sound.sfx == Sfx::Thunder { settings.ambience_volume } else { settings.effects_volume };
            takes.entry(handle.id()).or_insert_with(|| MonoTake::decode(source, 6)).mix(&mut output, sound, settings.quiet_mix, volume);
        }
        if settings.ambience_volume > 0.0 {
            for (layer, sfx) in AMBIENCE_LAYERS.into_iter().enumerate() {
                let Some(source) = bank.clips.get(&(sfx, Space::Open)).and_then(|takes| takes.first()).and_then(|handle| assets.get(handle)) else { continue };
                if clip.ambience.iter().any(|sample| sample.gains[layer] > 0) {
                    MonoTake::decode(source, 60).mix_loop(&mut output, &clip.ambience, layer, settings.ambience_volume);
                }
            }
        }
        // A short fade prevents an abrupt click when the last cue is clipped at the tail.
        for (index, frame) in output.iter_mut().rev().take(128).enumerate() {
            let fade = index as f32 / 128.0;
            *frame = frame.map(|sample| sample * fade);
        }
        let source = assets.add(AudioSource { bytes: synth::stereo_wav(output.as_flattened()).into() });
        layer.with_child((AudioPlayer::new(source), PlaybackSettings::ONCE.with_volume(Volume::Linear(settings.volume))));
    }
}

#[allow(clippy::too_many_arguments)]
fn ambience(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    state: Option<Res<MatchState>>,
    statics: Option<Res<Statics>>,
    phase: Res<State<MatchPhase>>,
    view: Option<Res<crate::view::ViewState>>,
    listener: Query<&Transform, With<WorldCamera>>,
    mut loops: Query<(&Ambience, &mut AudioSink)>,
    mut levels: ResMut<AmbientLevels>,
    screen: Res<crate::ui::Screen>,
    cam: Res<crate::killcam::KillCam>,
) {
    // The world is only heard while you are in it, not behind a menu.
    let playing = !cam.video_active && *phase.get() == MatchPhase::Active && matches!(*screen, crate::ui::Screen::None | crate::ui::Screen::Chat);
    let inside = listener.single().ok().zip(statics.as_deref()).is_some_and(|(t, s)| indoors(s, t.translation - Vec3::Y * 1.5));
    let deafened = view.map_or(0.0, |v| v.blind.min(1.0));
    let wanted = state.filter(|_| playing).map_or([0.0; AMBIENCE_LAYERS.len()], |state| ambient_levels(state.daylight, state.weather, inside, deafened));
    let blend = 1.0 - (-time.delta_secs() * 2.0).exp();
    for (level, wanted) in levels.0.iter_mut().zip(wanted) {
        *level += (wanted - *level) * blend;
    }
    for (ambience, mut sink) in &mut loops {
        let level = if cam.video_active { 0.0 } else { levels.0[ambience.0] };
        sink.set_volume(Volume::Linear(level * settings.volume * settings.ambience_volume));
    }
}

/// Thunder rolls now and then while it rains.
fn thunder(time: Res<Time>, state: Option<Res<MatchState>>, phase: Res<State<MatchPhase>>, mut wait: Local<f32>, mut sounds: EventWriter<PlaySfx>, mut seed: Local<u32>) {
    if *phase.get() != MatchPhase::Active || state.is_none_or(|s| s.weather != Weather::Rain) {
        return;
    }
    *wait -= time.delta_secs();
    if *wait <= 0.0 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *wait = 14.0 + (*seed >> 20) as f32 % 22.0;
        sounds.write(PlaySfx::new(Sfx::Thunder, None).quiet(0.7));
    }
}

/// Rockets and drones carry their own looping motors.
fn engines(mut commands: Commands, bank: Res<SoundBank>, settings: Res<Settings>, shots: Query<(Entity, &Projectile), (Added<Projectile>, Without<Engine>)>) {
    for (entity, shot) in &shots {
        let sfx = match shot.look {
            oz_core::content::ShotLook::Rocket => Sfx::RocketFly,
            oz_core::content::ShotLook::Drone => Sfx::DroneBuzz,
            _ => continue,
        };
        let Some(clip) = bank.clips.get(&(sfx, Space::Open)).and_then(|t| t.first()).cloned() else { continue };
        let volume = 0.5 * settings.volume * settings.effects_volume;
        commands.entity(entity).insert(Engine).with_child((EngineLoop, AudioPlayer::new(clip), PlaybackSettings::LOOP.with_volume(Volume::Linear(volume)).with_spatial(true), Transform::IDENTITY));
    }
}

fn engine_volume(settings: Res<Settings>, cam: Res<crate::killcam::KillCam>, mut loops: Query<&mut SpatialAudioSink, With<EngineLoop>>) {
    let gain = if cam.video_active { 0.0 } else { 0.5 * settings.volume * settings.effects_volume };
    for mut sink in &mut loops {
        sink.set_volume(Volume::Linear(gain));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_pack_names() {
        assert_eq!(file_name(Sfx::Shot(3)), "shot_3");
        assert_eq!(file_name(Sfx::StepWood), "step_wood");
        assert_eq!(file_name(Sfx::Explosion), "explosion");
        assert_eq!(file_name(Sfx::ImpactConcrete), "impact_concrete");
    }

    #[test]
    fn recorded_sound_mix_uses_the_camera_timestamp_and_stereo_gains() {
        let sound = CameraSound { milliseconds: 10, sfx: Sfx::Shot(0), space: Space::Open, take: 0, gain: [80, 30], speed: 100 };
        let take = MonoTake { samples: vec![0.5, -0.5], rate: synth::SAMPLE_RATE };
        let mut output = [[0.0; 2]; 256];
        take.mix(&mut output, &sound, false, 1.0);
        let start = synth::SAMPLE_RATE as usize / 100;
        assert!(output[..start].iter().all(|frame| *frame == [0.0; 2]));
        assert!((output[start][0] - 0.4).abs() < 0.0001);
        assert!((output[start][1] - 0.15).abs() < 0.0001);
        assert_eq!(output[start + 1], output[start].map(|sample| -sample));

        let mut quiet = [[0.0; 2]; 256];
        take.mix(&mut quiet, &sound, true, 1.0);
        for (sample, reference) in quiet[start].iter().zip(output[start]) {
            assert!((*sample - reference * 0.54).abs() < 0.0001);
        }
        assert_eq!(dynamic_gain(Sfx::StepSoft, true), 1.0);
    }

    #[test]
    fn recorded_rain_begins_at_listener_time_and_continues_under_cover() {
        let outside = ambient_levels(0.8, Weather::Rain, false, 0.0);
        let inside = ambient_levels(0.8, Weather::Rain, true, 0.0);
        assert!(outside[2] > inside[2] && inside[2] > 0.0);
        let samples = [
            CameraAmbience { milliseconds: 50, phase_ms: 850, gains: [0, 0, 50, 0] },
            CameraAmbience { milliseconds: 150, phase_ms: 950, gains: [0, 0, 25, 0] },
        ];
        let take = MonoTake { samples: vec![1.0, 1.0], rate: synth::SAMPLE_RATE };
        let mut output = vec![[0.0; 2]; synth::SAMPLE_RATE as usize / 4];
        take.mix_loop(&mut output, &samples, 2, 0.5);
        let sample_at = |milliseconds: usize| output[milliseconds * synth::SAMPLE_RATE as usize / 1000];
        assert_eq!(sample_at(49), [0.0; 2]);
        assert_eq!(sample_at(50), [0.25; 2]);
        assert!(sample_at(100).iter().all(|&channel| (channel - 0.1875).abs() < 0.001));
        assert_eq!(sample_at(150), [0.125; 2]);
        assert_eq!(sample_at(220), [0.125; 2]);
    }
}
