//! Sound playback. Every sound is synthesised by `oz_core::synth`, on background threads while
//! the game starts (what the menu needs first), so nobody waits for it.
//!
//! * **Distance:** a sound with a position is panned between the ears, fades as far as it
//!   carries ([`Sfx::carry`]: feet a dozen metres, guns across the valley), loses its edge on
//!   the way, and takes its time: a blast 300 m off is seen before it is heard.
//! * **Place:** a shot is only the shot; what comes back of it ([`Sfx::Tail`]) depends on
//!   where you stand - a room, a street or open country. A wall in between muffles.
//! * **Mix:** levels are made in the synthesiser. Blasts and gunfire push the surroundings
//!   down for a moment, a flashbang or a near miss leaves the ears dull and ringing, and when
//!   there is more going on than anyone could tell apart, the quietest is left out.
//! * **Variety:** busy sounds have several takes plus a little random pitch.
//! * **Ambience:** wind, rain (on the roof, when there is one), surf by the sea, birds by day,
//!   a machine drone at night, the quiet of rooms - and music in the menus.
//! * **Sound packs:** any sound can be replaced by recordings. Put WAV files
//!   in a `sounds` folder (next to the game, in the working directory, or in
//!   the settings folder) named after the sound - `shot_3.wav`, `step.wav`,
//!   `step_wood.wav`, `explosion.wav`... - and add `_2`, `_3` for extra takes.
//!   See [`file_name`] for the names.

use crate::{ClientSet, fx::PlaySfx, settings::Settings, underfoot::indoors, view::WorldCamera};
use bevy::{
    audio::{DefaultSpatialScale, SpatialScale, Volume},
    platform::collections::HashMap,
    prelude::*,
};
use oz_core::{
    synth::{self, Sfx, Space},
    worldgen::Weather,
};
use oz_sim::prelude::*;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
    mpsc::{Receiver, channel},
};

/// Sounds further off than this are never heard...
const SOUND_REACH: f32 = 160.0;
/// ...but for the big ones.
const LOUD_REACH: f32 = 900.0;
const SPATIAL_SCALE: f32 = 1.0 / 12.0;
const EAR_SPAN: f32 = 0.35;
/// Metres a second.
const SOUND_SPEED: f32 = 343.0;
/// One-shots at once before the quieter ones are left out, and at most.
const VOICES: (usize, usize) = (36, 64);
const AMBIENCE_LAYERS: [Sfx; 7] = [Sfx::Surf, Sfx::NightDrone, Sfx::Rain, Sfx::RainRoof, Sfx::Wind, Sfx::RoomTone, Sfx::Theme];
const THEME: usize = AMBIENCE_LAYERS.len() - 1;

fn dynamic_gain(sound: Sfx, quiet: bool) -> f32 {
    if quiet && (sound.loud() || sound == Sfx::Alarm) { 0.54 } else { 1.0 }
}

/// How loud something is `far` metres off, for something that carries `carry` metres.
pub(crate) fn fade(far: f32, carry: f32) -> f32 {
    (1.0 + (far / carry).powi(2)).powf(-0.8)
}

/// The mixer sets volumes by inverse square past 12 m: where to put a sound so that it comes
/// out at `gain`.
fn stand_in(gain: f32) -> f32 {
    1.0 / SPATIAL_SCALE / gain.clamp(1e-4, 1.0).sqrt()
}

#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct RecordAudio;

#[derive(Resource)]
struct SoundBank {
    clips: HashMap<(Sfx, Space), Vec<Handle<AudioSource>>>,
    /// When each sound last played near a spot, to stop a horde stacking one sample fifty times.
    last: HashMap<(Sfx, i32, i32), f32>,
    /// Which take of each was heard last: never the same one twice running.
    heard: HashMap<Sfx, usize>,
    /// Sounds still being made, as they are finished.
    coming: Mutex<Receiver<Made>>,
}

/// A sound for one place: every take of it.
type Made = (Sfx, Space, Vec<Vec<u8>>);

impl SoundBank {
    /// The takes for `space`, or the nearest thing to it.
    fn takes(&self, sfx: Sfx, space: Space) -> Option<&Vec<Handle<AudioSource>>> {
        self.clips.get(&(sfx, space)).or_else(|| self.takes(sfx, space.next_best()?))
    }
}

/// What has just been loud: it covers what is not, and lets go again.
#[derive(Resource, Default)]
struct Ducking {
    /// 0 nothing, 1 all you can hear is that.
    cover: f32,
    /// How dull the ears are after a blast close by.
    dull: f32,
    /// How many loud sounds have just begun: together they take a little less each, or the
    /// lot would be cut off at the top.
    crowd: f32,
    /// When they last rang.
    rang: f32,
}

/// Where the ears are, looked at now and then.
#[derive(Resource)]
struct Surroundings {
    place: Space,
    /// How near the sea is, 0..1.
    sea: f32,
    next: f32,
}

impl Default for Surroundings {
    fn default() -> Self {
        Self { place: Space::Open, sea: 0.0, next: 0.0 }
    }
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
            .init_resource::<Ducking>()
            .init_resource::<Surroundings>()
            .add_systems(Startup, setup)
            .add_systems(Update, (receive, surroundings.run_if(in_state(MatchPhase::Active))))
            .add_systems(Update, birds.run_if(in_state(MatchPhase::Active)))
            .configure_sets(Update, RecordAudio.in_set(ClientSet::Present).after(crate::view::FollowPlayer).after(crate::fx::GameSounds))
            .add_systems(Update, play.in_set(RecordAudio))
            .add_systems(Update, (ambience, thunder, engines, engine_volume, listen))
            .add_systems(Update, motors.run_if(in_state(MatchPhase::Active)).run_if(oz_sim::war::battle));
    }
}

/// The file name a sound pack uses for a sound: the carbine -> `shot_3`, `StepWood` -> `step_wood`.
pub fn file_name(sfx: Sfx) -> String {
    let debug = match sfx {
        // Guns go by their number: sound packs made before they had names still fit.
        Sfx::Shot(voice) => format!("Shot_{}", u8::from(voice)),
        Sfx::ShotQuiet(voice) => format!("ShotQuiet_{}", u8::from(voice)),
        _ => format!("{sfx:?}").replace(['(', ')'], "_"),
    };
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

/// Every take of a sound for each place it is made for: recordings from a sound pack if there
/// are any, else synthesised.
fn make(folders: &[std::path::PathBuf], sfx: Sfx, mut done: impl FnMut(Made)) {
    let recorded = pack_takes(folders, sfx);
    if !recorded.is_empty() {
        info!("sound pack: {} take(s) for {}", recorded.len(), file_name(sfx));
        done((sfx, Space::Open, recorded));
        return;
    }
    for space in sfx.spaces() {
        done((sfx, *space, (0..sfx.takes(*space)).map(|take| synth::render_in(sfx, take, *space).wav()).collect()));
    }
}

fn setup(mut commands: Commands) {
    let (send, coming) = channel();
    let work = Arc::new((Sfx::all(), AtomicUsize::new(0), pack_folders()));
    // Not every core: the game is starting on them too.
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    for _ in 0..hands {
        let (work, send) = (work.clone(), send.clone());
        let hand = std::thread::Builder::new().name("sounds".into()).spawn(move || {
            let (all, next, folders) = &*work;
            while let Some(sfx) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                // (Nobody listening any more: the game has closed.)
                let mut heard = true;
                make(folders, *sfx, |made| heard &= send.send(made).is_ok());
                if !heard {
                    break;
                }
            }
        });
        if let Err(error) = hand {
            warn!("no thread to make sounds on: {error}");
        }
    }
    commands.insert_resource(SoundBank { clips: HashMap::default(), last: HashMap::default(), heard: HashMap::default(), coming: Mutex::new(coming) });
}

/// Takes in the sounds that are ready.
fn receive(mut commands: Commands, mut bank: ResMut<SoundBank>, mut sources: ResMut<Assets<AudioSource>>) {
    let made: Vec<Made> = bank.coming.get_mut().map(|coming| coming.try_iter().take(24).collect()).unwrap_or_default();
    for (sfx, space, takes) in made {
        let takes: Vec<_> = takes.into_iter().map(|bytes| sources.add(AudioSource { bytes: bytes.into() })).collect();
        if let (Some(layer), Some(clip)) = (AMBIENCE_LAYERS.iter().position(|l| *l == sfx), takes.first()) {
            commands.spawn((Ambience(layer), AudioPlayer::new(clip.clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))));
        }
        bank.clips.insert((sfx, space), takes);
    }
}

/// The camera hears: give it ears.
fn listen(mut commands: Commands, cameras: Query<Entity, (With<WorldCamera>, Without<SpatialListener>)>) {
    for camera in &cameras {
        commands.entity(camera).insert(SpatialListener::new(EAR_SPAN));
    }
}

/// A one-shot sound from the game: stopped when a match ends so none leaks into the next.
#[derive(Component)]
struct MatchSound;

/// Any take but the one heard last.
fn next_take(before: Option<usize>, count: usize, roll: usize) -> usize {
    match before.filter(|_| count > 1) {
        Some(before) => (before + 1 + roll % (count - 1)) % count,
        None => roll % count,
    }
}

/// Is something solid between the ears and there?
pub(crate) fn behind(statics: &Statics, ears: Vec3, at: Vec3) -> bool {
    let span = at + Vec3::Y * 0.6 - ears;
    let distance = span.length();
    distance > 2.0 && statics.raycast(ears, span / distance, distance - 0.8).is_some()
}

/// Which way of hearing `sfx` it is, from `distance` metres.
pub(crate) fn heard_as(sfx: Sfx, distance: f32, hidden: bool, roofed: bool, around: Space) -> Space {
    let (mid, far) = (sfx.carry() * 0.9, sfx.carry() * 3.0);
    if distance > far || (hidden && distance > mid) {
        Space::Far
    } else if distance > mid || (hidden && distance > 4.0) {
        // (Through a wall it is only dull, whatever is behind it.)
        Space::Mid
    } else if roofed {
        Space::Room
    } else if around == Space::Room {
        Space::Open
    } else {
        around
    }
}

/// Looks round: a roof, walls on most sides, or nothing at all; and the sea, if there is one.
fn surroundings(time: Res<Time<Real>>, statics: Option<Res<Statics>>, map: Option<Res<Map>>, ears: Query<&Transform, With<WorldCamera>>, mut around: ResMut<Surroundings>) {
    let (Ok(ears), Some(statics)) = (ears.single(), statics) else { return };
    around.next -= time.delta_secs();
    if around.next > 0.0 {
        return;
    }
    around.next = 0.25;
    let at = ears.translation;
    const WAYS: usize = 10;
    let ways = (0..WAYS).map(|k| Quat::from_rotation_y(k as f32 / WAYS as f32 * std::f32::consts::TAU) * Vec3::NEG_Z);
    around.place = if indoors(&statics, at - Vec3::Y * 1.5) {
        Space::Room
    } else if ways.clone().filter(|way| statics.raycast(at + Vec3::Y, *way, 32.0).is_some()).count() * 2 >= WAYS {
        Space::Street
    } else {
        Space::Open
    };
    let Some(map) = map else { return };
    let half = map.recipe.half_extent;
    let wet = |far: f32| ways.clone().filter(|way| {
        let p = at + *way * far;
        p.x.abs() < half && p.z.abs() < half && map.height(p.x, p.z) < map.water - 0.1
    }).count() as f32 / WAYS as f32;
    around.sea = (wet(12.0) * 0.6 + wet(30.0) * 0.6 + wet(70.0) * 0.7).min(1.0);
}

#[allow(clippy::too_many_arguments)]
fn play(
    mut events: MessageReader<PlaySfx>,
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
    (mut ducking, around): (ResMut<Ducking>, Res<Surroundings>),
    mut log: Local<Option<bool>>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    ducking.cover *= (-dt * 2.2).exp();
    ducking.dull = (ducking.dull - dt * 0.5).max(0.0);
    ducking.crowd *= (-dt * 7.0).exp();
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
        (ducking.cover, ducking.dull) = (0.0, 0.0);
    }
    let ears = listener.single().ok().map(|t| t.translation);
    let far = |event: &PlaySfx| event.at.zip(ears).map_or(0.0, |(at, ears)| at.distance(ears));
    // Delayed sounds join the queue until they are due, and what is far off takes its time.
    for event in events.read() {
        let distance = far(event);
        let travel = if event.sfx.loud() && distance > 25.0 { (distance / SOUND_SPEED).min(2.0) } else { 0.0 };
        waiting.push((now + event.delay + travel, *event));
    }
    let (mut due, later): (Vec<_>, Vec<_>) = waiting.drain(..).partition(|(at, _)| *at <= now);
    *waiting = later;
    // A flashbang leaves the world muffled for a while; so does a blast at your feet.
    let deafened = view.as_ref().map_or(0.0, |v| v.blind.min(1.0)).max(ducking.dull);
    let mut voices = playing.iter().len();

    // What answers a shot goes with it (and waits for nothing).
    let mut n = 0;
    while n < due.len() {
        let event = due[n].1;
        n += 1;
        let distance = far(&event);
        let reach = if event.sfx.loud() { LOUD_REACH } else { SOUND_REACH };
        if distance > reach {
            continue;
        }
        let answer = matches!(event.sfx, Sfx::Tail(_));
        let bucket = event.at.map_or((0, 0), |at| ((at.x / 4.0) as i32, (at.z / 4.0) as i32));
        let key = (event.sfx, bucket.0, bucket.1);
        // (A burst is one long roll, not an echo for each round.)
        if bank.last.get(&key).is_some_and(|last| now - last < if answer { 0.12 } else { 0.035 }) {
            continue;
        }
        let place = event.at.zip(ears).zip(statics.as_deref());
        let hidden = distance > 2.0 && place.is_some_and(|((at, ears), s)| behind(s, ears, at));
        let space = if answer {
            around.place
        } else {
            let roofed = if event.at.is_none() || distance < 1.5 { around.place == Space::Room } else { event.sfx.spaces().contains(&Space::Room) && place.is_some_and(|((at, _), s)| indoors(s, at)) };
            heard_as(event.sfx, distance, hidden, roofed, around.place)
        };

        let musical = event.sfx.musical();
        // Level and pitch from their own scrambles of the seed, so they never move together.
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mix = |salt: u32| {
            let mut x = seed.wrapping_add(salt).wrapping_mul(0x9e37_79b9);
            x ^= x >> 15;
            x = x.wrapping_mul(0x85eb_ca6b);
            x ^= x >> 13;
            (x & 0xffff) as f32 / 65536.0 - 0.5
        };
        // Nothing plays at exactly the same level twice, and no two feet land alike.
        let level = if musical { 1.0 } else { 1.0 + mix(0x51ed) * if event.sfx.footfall() { 0.6 } else { 0.2 } };
        let faded = fade(distance, event.sfx.carry());
        // What a wall leaves (on top of being duller), and what is covered by something louder.
        let through = if hidden { 0.6 } else { 1.0 };
        let covered = if event.sfx.loud() || musical { 1.0 } else { 1.0 - 0.45 * ducking.cover };
        let group = if matches!(event.sfx, Sfx::Thunder | Sfx::Birds) { settings.ambience_volume } else { settings.effects_volume };
        let gain = event.volume * level * through * covered * (1.0 - deafened * 0.85) * dynamic_gain(event.sfx, settings.quiet_mix);
        // How loud it will seem, before the player's own volume.
        let seems = event.sfx.level() + 20.0 * (gain * faded).max(1e-5).log10();
        let floor = if voices >= VOICES.1 { -20.0 } else if voices >= VOICES.0 { -36.0 } else { -54.0 };
        // 0.8 of headroom so a firefight's many layers do not clip when they stack.
        let gain = 0.8 * gain * settings.volume * group / if event.sfx.loud() { 1.0 + 0.12 * ducking.crowd } else { 1.0 };
        if seems < floor || gain < 0.002 {
            continue;
        }
        let before = bank.heard.get(&event.sfx).copied();
        let Some((take, clip)) = bank.takes(event.sfx, space).filter(|t| !t.is_empty()).map(|takes| {
            let take = next_take(before, takes.len(), (*seed >> 16) as usize);
            (take, takes[take].clone())
        }) else {
            continue;
        };
        bank.heard.insert(event.sfx, take);
        bank.last.insert(key, now);
        if *log.get_or_insert_with(|| std::env::var_os("OPNIX_SOUNDS").is_some()) {
            info!("SOUND {:?} {space:?} take {take}, {distance:.0} m, {seems:.0} dB", event.sfx);
        }

        if event.sfx.loud() {
            ducking.crowd += 10.0f32.powf((seems + 9.0) / 20.0).min(1.5);
        }
        if event.sfx.loud() && !answer {
            ducking.cover = ducking.cover.max(((seems + 24.0) / 16.0).clamp(0.0, 1.0));
            let blast = matches!(event.sfx, Sfx::Explosion | Sfx::CannonShot);
            if let Some(size) = if blast { Some(3) } else if let Sfx::Shot(voice) = event.sfx { voice.powder().then(|| voice.answer()) } else { None }
                && distance < 90.0
            {
                due.push((now, PlaySfx { sfx: Sfx::Tail(size), delay: 0.0, ..event }));
            }
            // Near enough to hurt the ears.
            if event.sfx == Sfx::Explosion && event.at.is_some() && distance < 7.0 && !hidden && now - ducking.rang > 5.0 {
                ducking.rang = now;
                ducking.dull = 0.75;
                due.push((now, PlaySfx::new(Sfx::FlashRing, None).quiet(0.45)));
            }
        }
        // A little random pitch stops repeated sounds from feeling machine-stamped.
        let speed = event.pitch * if musical { 1.0 } else { 1.0 + mix(0xa3c5) * if event.sfx.footfall() { 0.16 } else { 0.06 } };
        let playback = PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gain)).with_speed(speed);
        voices += 1;
        match event.at.zip(ears) {
            Some((at, ears)) if distance > 0.5 => {
                let at = ears + (at - ears) / distance * stand_in(faded);
                commands.spawn((MatchSound, AudioPlayer::new(clip), playback.with_spatial(true), Transform::from_translation(at)));
            }
            _ => {
                commands.spawn((MatchSound, AudioPlayer::new(clip), playback));
            }
        }
    }
    bank.last.retain(|_, at| now - *at < 1.0);
}

/// How loud each layer is wanted ([`AMBIENCE_LAYERS`]; the music is not among them).
fn ambient_levels(day: f32, weather: Weather, inside: bool, sea: f32, deafened: f32) -> [f32; AMBIENCE_LAYERS.len()] {
    let roof: f32 = if inside { 0.3 } else { 1.0 };
    let rain = if weather == Weather::Rain { 0.5 } else { 0.0 };
    let wind = match weather {
        Weather::Rain | Weather::Overcast => 0.34 * roof,
        Weather::Fog => 0.2 * roof,
        Weather::Clear => 0.15 * roof,
    };
    [0.5 * sea * roof, (1.0 - day) * 0.5, rain * if inside { 0.12 } else { 1.0 }, if inside { rain } else { 0.0 }, wind, if inside { 0.6 } else { 0.0 }, 0.0].map(|gain| gain * (1.0 - deafened * 0.8))
}

#[allow(clippy::too_many_arguments)]
fn ambience(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    state: Option<Res<MatchState>>,
    around: Res<Surroundings>,
    ducking: Res<Ducking>,
    phase: Res<State<MatchPhase>>,
    view: Option<Res<crate::view::ViewState>>,
    mut loops: Query<(&Ambience, &mut AudioSink)>,
    mut levels: ResMut<AmbientLevels>,
    screen: Res<crate::ui::Screen>,
) {
    // The world is only heard while you are in it, not behind a menu.
    let active = *phase.get() == MatchPhase::Active;
    let playing = active && matches!(*screen, crate::ui::Screen::None | crate::ui::Screen::Chat);
    let deafened = view.map_or(0.0, |v| v.blind.min(1.0)).max(ducking.dull);
    let lobby = active && state.as_ref().is_some_and(|s| s.phase == Phase::Lobby);
    let mut wanted = state.filter(|_| playing && !lobby).map_or([0.0; AMBIENCE_LAYERS.len()], |state| ambient_levels(state.daylight, state.weather, around.place == Space::Room, around.sea, deafened));
    wanted[THEME] = if !active { 1.0 } else if lobby { 0.55 } else { 0.0 };
    for (n, (level, wanted)) in levels.0.iter_mut().zip(wanted).enumerate() {
        // Music comes up slowly and gets out of the way at once.
        let quick = if n != THEME { 2.0 } else if wanted > *level { 0.5 } else { 2.5 };
        *level += (wanted - *level) * (1.0 - (-time.delta_secs() * quick).exp());
    }
    for (ambience, mut sink) in &mut loops {
        let group = if ambience.0 == THEME { settings.music_volume } else { settings.ambience_volume * (1.0 - 0.6 * ducking.cover) };
        sink.set_volume(Volume::Linear(levels.0[ambience.0] * settings.volume * group));
    }
}

/// Birds, by day and in the open, when nobody has just been shooting.
fn birds(time: Res<Time>, state: Option<Res<MatchState>>, map: Option<Res<Map>>, around: Res<Surroundings>, ducking: Res<Ducking>, ears: Query<&Transform, With<WorldCamera>>, mut wait: Local<f32>, mut seed: Local<u32>, mut sounds: MessageWriter<PlaySfx>) {
    let (Some(state), Some(map), Ok(ears)) = (state, map, ears.single()) else { return };
    *wait -= time.delta_secs();
    let layout = map.recipe.layout;
    if *wait > 0.0 || state.daylight < 0.5 || state.weather == Weather::Rain || state.phase == Phase::Lobby || layout.is_horde() || layout.is_indoor() {
        return;
    }
    let mut roll = || {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 8) as f32 / (1u32 << 24) as f32
    };
    *wait = 2.5 + roll() * 9.0;
    if ducking.cover > 0.12 {
        // They have gone quiet, and take a while to start again.
        *wait += 6.0;
        return;
    }
    let at = ears.translation + Quat::from_rotation_y(roll() * std::f32::consts::TAU) * Vec3::new(0.0, 5.0 + roll() * 6.0, -14.0 - roll() * 26.0);
    sounds.write(PlaySfx::new(Sfx::Birds, Some(at)).quiet((0.5 + roll() * 0.5) * if around.place == Space::Room { 0.35 } else { 1.0 }));
}

/// Thunder rolls now and then while it rains.
fn thunder(time: Res<Time>, state: Option<Res<MatchState>>, phase: Res<State<MatchPhase>>, mut wait: Local<f32>, mut sounds: MessageWriter<PlaySfx>, mut seed: Local<u32>) {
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
            oz_core::content::ShotLook::Rocket | oz_core::content::ShotLook::Warhead | oz_core::content::ShotLook::Missile => Sfx::RocketFly,
            oz_core::content::ShotLook::Drone | oz_core::content::ShotLook::Heli => Sfx::DroneBuzz,
            _ => continue,
        };
        let Some(clip) = bank.clips.get(&(sfx, Space::Open)).and_then(|t| t.first()).cloned() else { continue };
        let volume = 0.5 * settings.volume * settings.effects_volume;
        commands.entity(entity).insert(Engine).with_child((EngineLoop, AudioPlayer::new(clip), PlaybackSettings::LOOP.with_volume(Volume::Linear(volume)).with_spatial(true), Transform::IDENTITY));
    }
}

fn engine_volume(settings: Res<Settings>, mut loops: Query<&mut SpatialAudioSink, (With<EngineLoop>, Without<Motor>)>) {
    let gain = 0.5 * settings.volume * settings.effects_volume;
    for mut sink in &mut loops {
        sink.set_volume(Volume::Linear(gain));
    }
}

/// One of the loops a running vehicle makes.
#[derive(Component)]
struct Motor {
    vehicle: Entity,
    part: Part,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// Its engine as recorded at one of three speeds; they blend into each other.
    Engine(usize),
    Tracks,
    /// Rotors, or a jet.
    Air,
}

/// How a vehicle's engine runs (see [`synth::engines`]).
struct Running {
    gears: synth::engines::Gearbox,
    /// How far it has faded in, or out again once switched off.
    gain: f32,
    speed: f32,
    yaw: f32,
    revs: f32,
    /// How hard it pulls, smoothed: speeds arrive in steps.
    push: f32,
    /// Seconds since it was started.
    since: f32,
}

/// The nearest vehicles with somebody at the wheel run: started up first, then through the
/// gears with the speed, straining under load; tracks clatter as fast as they go round.
#[allow(clippy::too_many_arguments)]
fn motors(
    mut commands: Commands,
    time: Res<Time>,
    (bank, settings, state): (Res<SoundBank>, Res<Settings>, Res<MatchState>),
    (view, ducking): (Option<Res<crate::view::ViewState>>, Res<Ducking>),
    ears: Query<&Transform, With<WorldCamera>>,
    vehicles: Query<(Entity, &oz_sim::war::vehicle::VehicleBody, &Transform), Without<WorldCamera>>,
    mut loops: Query<(Entity, &Motor, Option<&mut SpatialAudioSink>)>,
    mut running: Local<HashMap<Entity, Running>>,
    mut sounds: MessageWriter<PlaySfx>,
) {
    use oz_sim::war::vehicle::{EMPTY, Kind};
    use std::f32::consts::{PI, TAU};
    // (What flies is heard from much further off.)
    let heard = |kind: Kind| if kind.spec().air.is_some() { 320.0 } else { 110.0 };
    const RUNNING: usize = 6;
    let Ok(ears) = ears.single() else { return };
    let dt = time.delta_secs().clamp(1e-3, 0.1);
    let on = |body: &oz_sim::war::vehicle::VehicleBody| !state.paused && body.hp > 0.0 && body.kind.mobile() && (body.power > 0.03 || state.war.vehicle(body.id).is_some_and(|v| v.seats[0] != EMPTY));
    let mut near: Vec<(f32, Entity, Kind)> = vehicles.iter().filter(|(_, b, _)| on(b)).map(|(e, b, t)| (t.translation.distance(ears.translation), e, b.kind)).filter(|(far, _, kind)| *far < heard(*kind)).collect();
    near.sort_by(|a, b| (a.0 / heard(a.2)).total_cmp(&(b.0 / heard(b.2))));
    near.truncate(RUNNING);
    let deafened = view.map_or(0.0, |v| v.blind.min(1.0)).max(ducking.dull);
    let loudness = settings.volume * settings.effects_volume * (1.0 - deafened * 0.85) * (1.0 - 0.3 * ducking.cover) * 0.8;
    // Its engine, how many gears it has, and what turning it over sounds like.
    let engine = |kind: Kind| match kind {
        Kind::Jeep => (Sfx::EngineLight, 5, Sfx::StartLight),
        Kind::Tank => (Sfx::EngineTank, 4, Sfx::StartHeavy),
        _ => (Sfx::EngineDiesel, 5, Sfx::StartHeavy),
    };
    running.retain(|vehicle, run| {
        let Ok((_, body, _)) = vehicles.get(*vehicle) else { return false };
        let going = near.iter().any(|(_, e, _)| e == vehicle);
        let speed = body.speed.abs();
        let pull = ((speed - run.speed) / dt / body.kind.spec().accel.max(1.0)).clamp(0.0, 1.2);
        run.push += (pull.min(1.0) - run.push) * (1.0 - (-dt * 5.0).exp());
        let turned = ((body.yaw - run.yaw + PI).rem_euclid(TAU) - PI).abs() / dt;
        (run.speed, run.yaw) = (speed, body.yaw);
        run.since += dt;
        if body.kind.spec().air.is_none() {
            let (sfx, gears, _) = engine(body.kind);
            let round = if body.kind.spec().tracks { (turned / body.kind.spec().turn.max(0.1)).min(1.0) } else { 0.0 };
            run.gears.step(&synth::engines::rig(sfx), gears, speed / body.kind.spec().speed.max(1.0), run.push, round, dt);
        }
        // (The starter grinds first.)
        let wanted = f32::from(u8::from(going && run.since > 0.6));
        run.gain += (wanted - run.gain) * (1.0 - (-dt * if going { 3.5 } else { 2.6 }).exp());
        going || run.gain > 0.02
    });
    for (entity, motor, sink) in &mut loops {
        let (Some(run), Ok((_, b, at))) = (running.get_mut(&motor.vehicle), vehicles.get(motor.vehicle)) else {
            commands.entity(entity).despawn();
            continue;
        };
        let Some(mut sink) = sink else { continue };
        let k = (run.speed / b.kind.spec().speed.max(1.0)).min(1.2);
        // What comes towards you sounds higher than what goes away.
        let along = if b.kind.spec().air.is_some() { b.vel } else { Quat::from_rotation_y(b.yaw) * Vec3::NEG_Z * b.speed };
        let towards = along.dot((ears.translation - at.translation).normalize_or_zero()) / 340.0;
        let pitch = 1.0 / (1.0 - towards.clamp(-0.3, 0.3));
        let (speed, gain) = match motor.part {
            Part::Engine(take) => {
                let (speed, share) = synth::engines::rig(engine(b.kind).0).blend(run.gears.rpm)[take];
                (speed, share * (0.5 + 0.5 * run.gears.load + 0.15 * k) * if b.kind == Kind::Tank { 1.15 } else { 0.95 })
            }
            Part::Tracks => {
                // (Turning on the spot they go round too.)
                run.revs += (k.max(run.gears.load * 0.3).min(1.0) - run.revs) * (1.0 - (-dt * 6.0).exp());
                (0.65 + 0.6 * run.revs, 0.7 * (run.revs * 2.0).min(1.0))
            }
            Part::Air => {
                // Rotors wind up, and beat harder when they climb.
                let work = (b.vel.y.max(0.0) * 0.02).min(0.12);
                let jet = b.kind == Kind::Jet;
                let revs = 0.35 + 0.65 * b.power + if jet { 0.35 * k } else { 0.06 * k } + work;
                run.revs += (revs - run.revs) * (1.0 - (-dt * 5.0).exp());
                (run.revs, b.power * (if jet { 0.7 + 0.7 * k } else { 0.8 + 0.2 * k + work * 2.0 }) * 1.7)
            }
        };
        sink.set_speed((speed * pitch).clamp(0.2, 2.5));
        sink.set_volume(Volume::Linear(gain * run.gain * loudness));
    }
    for (_, vehicle, kind) in near {
        if running.contains_key(&vehicle) {
            continue;
        }
        let Ok((_, body, at)) = vehicles.get(vehicle) else { continue };
        let flies = kind.spec().air.is_some();
        let (sfx, _, start) = engine(kind);
        // Somebody has just got in at a stand: it is started. One that comes by is running.
        let fresh = !flies && body.speed.abs() < 0.5;
        running.insert(vehicle, Running { gears: synth::engines::Gearbox::new(&synth::engines::rig(sfx)), gain: 0.0, speed: body.speed.abs(), yaw: body.yaw, revs: if flies { 0.35 } else { 0.0 }, push: 0.0, since: if fresh { 0.0 } else { 9.0 } });
        if fresh {
            sounds.write(PlaySfx::new(start, Some(at.translation + Vec3::Y)).quiet(0.8));
        }
        let parts: &[(Sfx, usize, Part)] = &match kind {
            Kind::Scout => vec![(Sfx::RotorLight, 0, Part::Air)],
            Kind::Gunship | Kind::Transport => vec![(Sfx::RotorHeavy, 0, Part::Air)],
            Kind::Jet => vec![(Sfx::JetEngine, 0, Part::Air)],
            _ => (0..3).map(|take| (sfx, take, Part::Engine(take))).chain(kind.spec().tracks.then_some((Sfx::Tracks, 0, Part::Tracks))).collect(),
        };
        for (sfx, take, part) in parts {
            // (A sound pack may have fewer takes.)
            let Some(clip) = bank.clips.get(&(*sfx, Space::Open)).and_then(|t| t.get(*take).or(t.last())).cloned() else { continue };
            commands.spawn((EngineLoop, Motor { vehicle, part: *part }, AudioPlayer::new(clip), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)).with_spatial(true), Transform::from_xyz(0.0, 0.8, 0.0), ChildOf(vehicle)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_pack_names() {
        assert_eq!(file_name(Sfx::Shot(Voice::Carbine)), "shot_3");
        assert_eq!(file_name(Sfx::StepWood), "step_wood");
        assert_eq!(file_name(Sfx::Explosion), "explosion");
        assert_eq!(file_name(Sfx::ImpactConcrete), "impact_concrete");
        assert_eq!(file_name(Sfx::ShotQuiet(Voice::Carbine)), "shot_quiet_3");
    }

    /// Guns carry, feet do not, and nothing gets louder on its way.
    #[test]
    fn what_is_far_is_faint() {
        for sfx in [Sfx::Step, Sfx::Shot(Voice::Carbine), Sfx::Explosion] {
            let heard: Vec<f32> = (0..80).map(|m| fade(m as f32 * 5.0, sfx.carry())).collect();
            assert!(heard.windows(2).all(|w| w[1] < w[0]) && heard[0] > 0.99, "{sfx:?}: {heard:?}");
        }
        let db = |sfx: Sfx, far: f32| sfx.level() + 20.0 * fade(far, sfx.carry()).log10();
        assert!(db(Sfx::Shot(Voice::Carbine), 200.0) > -45.0, "a rifle across the valley");
        assert!(db(Sfx::Explosion, 500.0) > -40.0, "a shell on the next hill");
        assert!(db(Sfx::Step, 14.0) > -36.0 && db(Sfx::Step, 60.0) < -44.0, "somebody coming, and nobody a street away");
        // And the mixer really gives what is asked of it.
        for gain in [1.0f32, 0.5, 0.1, 0.01] {
            assert!(((12.0 / stand_in(gain)).powi(2) - gain).abs() < 1e-4);
        }
    }

    #[test]
    fn no_take_twice_running() {
        for count in 2..6 {
            for roll in 0..50 {
                for before in 0..count {
                    let next = next_take(Some(before), count, roll);
                    assert!(next < count && next != before);
                }
            }
        }
        assert_eq!(next_take(Some(3), 1, 7), 0);
    }

    #[test]
    fn walls_and_distance_dull_a_shot() {
        let shot = Sfx::Shot(Voice::Carbine);
        assert_eq!(heard_as(shot, 5.0, false, false, Space::Street), Space::Street);
        assert_eq!(heard_as(shot, 5.0, false, true, Space::Open), Space::Room);
        assert_eq!(heard_as(shot, 12.0, true, true, Space::Open), Space::Mid);
        assert_eq!(heard_as(shot, 60.0, false, false, Space::Open), Space::Mid);
        assert_eq!(heard_as(shot, 300.0, false, false, Space::Open), Space::Far);
    }

}
