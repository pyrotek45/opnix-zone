//! What is heard: sounds where they happen, a few that never stop, and songs that fade into
//! each other with drums that come in as it gets hot.

#[cfg(feature = "audio")]
use crate::{game::game, song::render};
use crate::{game::Noise, sfx::{Mix, space}, song::{Song, wav}};
use std::collections::HashMap;
#[cfg(feature = "audio")]
use bevy::audio::{AudioSinkPlayback, PlaybackMode, Volume};
use crate::{easel::Easel, save::Settings};
use bevy::prelude::*;
#[cfg(feature = "audio")]
use std::sync::{Arc, Mutex};

pub(crate) struct Ask {
    pub sound: usize,
    volume: f32,
    pub pitch: f32,
    pub at: Option<Vec3>,
}

impl Ask {
    /// How much of it reaches an ear there.
    pub fn volume_from(&self, ear: Vec3, carry: f32) -> f32 {
        let far = self.at.map_or(0.0, |p| p.distance(ear));
        self.volume / (1.0 + (far / carry.max(4.0)).powi(2))
    }
}

/// Something tried out in an editor: a file as [`wav`] makes it.
pub struct Trial {
    pub wav: Vec<u8>,
    /// Goes round until something else is tried out in its place.
    pub round: bool,
    /// How loud, of what the player's own volume allows.
    pub volume: f32,
}

/// So many things can be tried out beside each other: a song, and the note one adds to it.
pub const TRIALS: usize = 2;

#[derive(Resource, Default)]
pub struct Speaker {
    /// What is to be tried out next in each place; `Some(None)` ends what is there.
    trials: [Option<Option<Trial>>; TRIALS],
    /// Where what is tried out has got to, in seconds since it began.
    heard: [Option<f32>; TRIALS],
    lost: bool,
    queue: Vec<Ask>,
    hums: Vec<(f32, f32)>,
    /// Which of the game's songs, and how much of its drums (0..1).
    pub song: usize,
    pub drive: f32,
    /// Quieter under menus.
    pub hush: bool,
    /// How far a sound carries, in metres, at half its loudness.
    pub carry: f32,
    learnt: Vec<(usize, Vec<u8>)>,
    songs: HashMap<usize, Song>,
}

impl Speaker {
    /// A sound made while the game runs, as the file [`wav`] makes. Numbers from the end of the
    /// game's own list on; one learnt again is another from now on.
    pub fn learn(&mut self, sound: usize, wav: Vec<u8>) {
        self.learnt.retain(|l| l.0 != sound);
        self.learnt.push((sound, wav));
    }
    /// A song made while the game runs, or changed.
    pub fn learn_song(&mut self, song: usize, what: Song) {
        self.songs.insert(song, what);
    }
    /// Tries something out, in place of what is tried out there now. Only the player's volume has
    /// a say in how loud it is, and not how loud they want music or sounds in a game.
    pub fn audition(&mut self, place: usize, what: Trial) {
        self.trials[place % TRIALS] = Some(Some(what));
    }
    /// Ends what is tried out there.
    pub fn hold(&mut self, place: usize) {
        self.trials[place % TRIALS] = Some(None);
    }
    /// Where what is tried out there has got to, in seconds since it began; none when nothing is.
    pub fn heard(&self, place: usize) -> Option<f32> {
        self.heard[place % TRIALS]
    }
    /// Nothing can be heard at all: there is nothing in this computer to play it.
    pub fn lost(&self) -> bool {
        self.lost
    }
    pub fn play(&mut self, sound: usize) {
        self.ask(sound, 1.0, 1.0, None);
    }
    pub fn play_as(&mut self, sound: usize, volume: f32, pitch: f32) {
        self.ask(sound, volume, pitch, None);
    }
    /// Somewhere: quieter far off, and from its side.
    pub fn at(&mut self, sound: usize, at: Vec3, volume: f32, pitch: f32) {
        self.ask(sound, volume, pitch, Some(at));
    }
    fn ask(&mut self, sound: usize, volume: f32, pitch: f32, at: Option<Vec3>) {
        // (Twenty of one kind at once are one loud one.)
        let same = self.queue.iter().filter(|a| a.sound == sound).count();
        if same < 3 && self.queue.len() < 20 {
            self.queue.push(Ask { sound, volume, pitch, at });
        }
    }
    /// How loud and how high one of the game's endless sounds is, from now on.
    pub fn hum(&mut self, n: usize, volume: f32, pitch: f32) {
        if self.hums.len() <= n {
            self.hums.resize(n + 1, (0.0, 1.0));
        }
        self.hums[n] = (volume, pitch);
    }
    pub fn quiet(&mut self) {
        self.hums.iter_mut().for_each(|h| h.0 = 0.0);
        self.drive = 0.0;
    }
}

/// One sound as a WAV file, for whoever plays it without this game's [`Speaker`].
pub fn clip(noise: &Noise) -> Vec<u8> {
    made(noise, false)
}

fn made(noise: &Noise, looped: bool) -> Vec<u8> {
    let (out, channels) = sounding(noise, looped);
    wav(&out, channels)
}

/// The sound itself, and in how many channels: two, but one for those that never end.
pub(crate) fn sounding(noise: &Noise, looped: bool) -> (Vec<f32>, u16) {
    let over = if looped { 1.25 } else { 1.0 };
    let mut m = Mix::new(noise.seconds * over);
    (noise.make)(&mut m);
    if looped {
        // The end blends into the beginning.
        let n = (noise.seconds * crate::song::RATE as f32) as usize;
        let over = m.out.len() - n;
        let out: Vec<f32> = (0..n).map(|i| if i < over { let k = i as f32 / over as f32; m.out[i] * k.sqrt() + m.out[n + i] * (1.0 - k).sqrt() } else { m.out[i] }).collect();
        return (out, 1);
    }
    (space(&m.out, noise.wet, noise.tail), 2)
}

#[cfg(feature = "audio")]
#[derive(Resource)]
struct Bank(HashMap<usize, Handle<AudioSource>>);
#[cfg(feature = "audio")]
#[derive(Component)]
struct Hum(usize, f32);
#[cfg(feature = "audio")]
#[derive(Component)]
struct Playing {
    song: usize,
    layer: usize,
    level: f32,
}
#[cfg(feature = "audio")]
type Desk = Arc<Mutex<Option<[Vec<u8>; 2]>>>;
#[cfg(feature = "audio")]
#[derive(Resource, Default)]
struct Jukebox {
    /// Songs that came while it ran.
    learnt: HashMap<usize, Song>,
    songs: HashMap<usize, [Handle<AudioSource>; 2]>,
    making: Option<(usize, Desk)>,
}

#[cfg(feature = "audio")]
fn load(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let sounds = game().sounds;
    let bytes: Vec<Vec<u8>> = std::thread::scope(|scope| {
        let hands: Vec<_> = sounds.chunks(sounds.len().div_ceil(4).max(1)).map(|set| scope.spawn(move || set.iter().map(|n| made(n, false)).collect::<Vec<_>>())).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    commands.insert_resource(Bank(bytes.into_iter().map(|b| sources.add(AudioSource { bytes: b.into() })).enumerate().collect()));
    for (i, n) in game().hums.iter().enumerate() {
        commands.spawn((Hum(i, 0.0), AudioPlayer::new(sources.add(AudioSource { bytes: made(n, true).into() })), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))));
    }
}

/// Writes down what is heard while a script films the game.
fn note(speaker: Res<Speaker>, settings: Res<Settings>, easel: Res<Easel>, film: Option<ResMut<crate::film::Film>>) {
    let Some(mut film) = film.filter(|f| f.rolling()) else { return };
    for a in &speaker.queue {
        let way = a.at.map_or(Vec3::ZERO, |p| p - easel.eye.translation);
        let volume = a.volume * settings.get("sound") / (1.0 + (way.length() / speaker.carry.max(4.0)).powi(2));
        film.heard(format_args!("sound {} {volume:.3} {:.3} {:.3}", a.sound, a.pitch, way.normalize_or_zero().dot(*easel.eye.right())));
    }
    for (n, h) in speaker.hums.iter().enumerate() {
        film.heard(format_args!("hum {n} {:.3} {:.3}", h.0 * settings.get("ambience"), h.1));
    }
    film.heard(format_args!("song {} {:.3}", speaker.song, speaker.drive));
}

/// How loud everything is: silent while the player is elsewhere.
#[cfg(feature = "audio")]
fn awake(settings: &Settings, windows: &Query<&Window>) -> f32 {
    if settings.on("quiet_away") && !windows.iter().any(|w| w.focused) { 0.0 } else { settings.get("volume") }
}

#[cfg(feature = "audio")]
fn play(mut commands: Commands, mut bank: ResMut<Bank>, mut sources: ResMut<Assets<AudioSource>>, mut speaker: ResMut<Speaker>, settings: Res<Settings>, easel: Res<Easel>, windows: Query<&Window>) {
    let carry = speaker.carry.max(4.0);
    let level = settings.get("sound") * awake(&settings, &windows);
    for (n, bytes) in std::mem::take(&mut speaker.learnt) {
        bank.0.insert(n, sources.add(AudioSource { bytes: bytes.into() }));
    }
    for ask in std::mem::take(&mut speaker.queue) {
        let volume = ask.volume_from(easel.eye.translation, carry) * level;
        let Some(clip) = bank.0.get(&ask.sound) else { continue };
        if volume < 0.01 {
            continue;
        }
        let how = PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed: ask.pitch.clamp(0.3, 3.0), spatial: ask.at.is_some(), ..default() };
        // How loud is worked out above; the place only says from which side.
        let way = ask.at.map_or(Vec3::ZERO, |p| (p - easel.eye.translation).normalize_or_zero());
        commands.spawn((AudioPlayer::new(clip.clone()), how, Transform::from_translation(easel.eye.translation + way)));
    }
}

/// What is tried out: comes in at once and goes without a click.
#[cfg(feature = "audio")]
#[derive(Component)]
struct Tried {
    place: usize,
    volume: f32,
    level: f32,
    going: bool,
}

#[cfg(feature = "audio")]
fn audition(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>, mut speaker: ResMut<Speaker>, settings: Res<Settings>, windows: Query<&Window>, time: Res<Time<Real>>, mut tried: Query<(Entity, &mut Tried, Option<&mut AudioSink>)>) {
    /// How long it takes to come and to go, in seconds.
    const EDGE: f32 = 0.03;
    let new: Vec<_> = speaker.trials.iter_mut().map(Option::take).collect();
    let loud = awake(&settings, &windows);
    speaker.heard = Default::default();
    for (e, mut t, sink) in &mut tried {
        t.going |= new[t.place].is_some();
        if let Some(mut sink) = sink {
            let step = time.delta_secs() / EDGE;
            t.level = if t.going { t.level - step } else { (t.level + step).min(1.0) };
            sink.set_volume(Volume::Linear(t.level.max(0.0) * t.volume * loud));
            if t.going && t.level <= 0.0 || sink.empty() {
                commands.entity(e).despawn();
            } else if !t.going {
                speaker.heard[t.place] = Some(sink.position().as_secs_f32());
            }
        } else if t.going {
            commands.entity(e).despawn();
        }
    }
    for (place, trial) in new.into_iter().enumerate() {
        let Some(Some(t)) = trial else { continue };
        let mode = if t.round { PlaybackMode::Loop } else { PlaybackMode::Once };
        // (A short sound begins with its loudest part: it is there from the first moment.)
        let level = if t.round { 0.0 } else { 1.0 };
        commands.spawn((Tried { place, volume: t.volume, level, going: false }, AudioPlayer::new(sources.add(AudioSource { bytes: t.wav.into() })), PlaybackSettings { mode, volume: Volume::Linear(level * t.volume * loud), ..default() }));
        speaker.heard[place] = Some(0.0);
    }
}

/// Notices when nothing of what is to be played ever begins: then there is no device for it. What
/// waits is thrown away, or it would pile up for as long as the game runs.
#[cfg(feature = "audio")]
fn listen(mut commands: Commands, mut speaker: ResMut<Speaker>, time: Res<Time<Real>>, mut waited: Local<f32>, dumb: Query<Entity, (With<AudioPlayer>, Without<AudioSink>, Without<SpatialAudioSink>)>, sounding: Query<(), Or<(With<AudioSink>, With<SpatialAudioSink>)>>) {
    /// How long a sound may take to begin, in seconds.
    const PATIENCE: f32 = 3.0;
    if !sounding.is_empty() {
        (*waited, speaker.lost) = (0.0, false);
    } else if !dumb.is_empty() {
        *waited += time.delta_secs().min(0.1);
        if *waited > PATIENCE {
            speaker.lost = true;
            // (Some of them may be going already, in this very frame.)
            dumb.iter().for_each(|e| commands.entity(e).try_despawn());
        }
    }
}

#[cfg(feature = "audio")]
fn hum(speaker: Res<Speaker>, settings: Res<Settings>, windows: Query<&Window>, time: Res<Time<Real>>, mut hums: Query<(&mut Hum, &mut AudioSink)>) {
    let level = settings.get("ambience") * awake(&settings, &windows);
    for (mut h, mut sink) in &mut hums {
        let (want, pitch) = speaker.hums.get(h.0).copied().unwrap_or((0.0, 1.0));
        h.1 += (want - h.1) * (time.delta_secs() * 8.0).min(1.0);
        sink.set_volume(Volume::Linear(h.1 * level));
        sink.set_speed(pitch.clamp(0.3, 3.0));
    }
}

#[cfg(feature = "audio")]
fn jukebox(
    mut commands: Commands,
    mut box_: ResMut<Jukebox>,
    mut sources: ResMut<Assets<AudioSource>>,
    mut speaker: ResMut<Speaker>,
    settings: Res<Settings>,
    windows: Query<&Window>,
    time: Res<Time<Real>>,
    mut playing: Query<(Entity, &mut Playing, Option<&mut AudioSink>)>,
) {
    let done = box_.making.as_ref().and_then(|(song, desk)| Some((*song, desk.try_lock().ok()?.take()?)));
    if let Some((song, layers)) = done {
        box_.songs.insert(song, layers.map(|bytes| sources.add(AudioSource { bytes: bytes.into() })));
        box_.making = None;
    }
    for (n, song) in std::mem::take(&mut speaker.songs) {
        // What plays of the old one goes; the new one is made and comes in.
        box_.songs.remove(&n);
        box_.making = None;
        box_.learnt.insert(n, song);
        playing.iter().filter(|(_, p, _)| p.song == n).for_each(|(e, ..)| commands.entity(e).despawn());
    }
    let (want, on) = (speaker.song, settings.get("music") > 0.0);
    if box_.songs.len() > 2 {
        box_.songs.retain(|s, _| *s == want || playing.iter().any(|(_, p, _)| p.song == *s));
    }
    if on && !box_.songs.contains_key(&want) && box_.making.is_none() && let Some(song) = box_.learnt.get(&want).or_else(|| game().songs.get(want)).copied() {
        let desk = Desk::default();
        box_.making = Some((want, desk.clone()));
        std::thread::spawn(move || {
            let layers = render(&song).map(|s| wav(&s, 2));
            *desk.lock().unwrap_or_else(|e| e.into_inner()) = Some(layers);
        });
    }
    if on && !playing.iter().any(|(_, p, _)| p.song == want) && let Some(layers) = box_.songs.get(&want) {
        for (layer, source) in layers.iter().enumerate() {
            commands.spawn((Playing { song: want, layer, level: 0.0 }, AudioPlayer::new(source.clone()), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))));
        }
    }
    let dt = time.delta_secs().min(0.1);
    let loud = settings.get("music") * 0.62 * awake(&settings, &windows);
    for (e, mut p, sink) in &mut playing {
        let wanted = p.song == want && on;
        let target = if !wanted { 0.0 } else { (if p.layer == 0 { 1.0 } else { speaker.drive.clamp(0.0, 1.0) }) * if speaker.hush { 0.55 } else { 1.0 } };
        p.level += (target - p.level).clamp(-dt * 0.9, dt * 0.7);
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(p.level * loud));
        }
        if !wanted && p.level <= 0.001 {
            commands.entity(e).despawn();
        }
    }
}

/// When what was asked for is taken away.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
struct Emptied;

pub struct SpeakerPlugin;

impl Plugin for SpeakerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Speaker>().add_systems(PostUpdate, note.before(Emptied));
        app.configure_sets(PostUpdate, Emptied);
        #[cfg(feature = "audio")]
        app.init_resource::<Jukebox>().add_systems(Startup, load).add_systems(PostUpdate, (play.in_set(Emptied), hum, jukebox, audition, listen));
        #[cfg(not(feature = "audio"))]
        app.add_systems(PostUpdate, (|mut speaker: ResMut<Speaker>| {
            speaker.queue.clear();
            speaker.learnt.clear();
            speaker.songs.clear();
            speaker.trials = Default::default();
        }).in_set(Emptied));
    }
}

/// For a game's tests: every sound is heard, none breaks up, and songs are written right.
pub fn check(game: &crate::game::Game) {
    for (i, n) in game.sounds.iter().chain(game.hums).enumerate() {
        let mut m = crate::sfx::Mix::new(n.seconds);
        (n.make)(&mut m);
        let peak = m.out.iter().fold(0.0f32, |p, v| p.max(v.abs()));
        assert!(m.out.iter().all(|v| v.is_finite()) && (0.03..4.0).contains(&peak), "sound {i} peaks at {peak}");
    }
    for s in game.songs {
        assert!(s.tune.iter().chain(s.other.iter().flat_map(|o| &o.1)).all(|t| t.len() == 8), "{}", s.name);
    }
    if let Some(dir) = std::env::var_os("SONGS") {
        #[cfg(feature = "audio")]
        for (kind, list, looped) in [("sound", game.sounds, false), ("hum", game.hums, true)] {
            for (i, n) in list.iter().enumerate() {
                let _ = std::fs::write(std::path::Path::new(&dir).join(format!("{}-{kind}-{i}.wav", game.id)), made(n, looped));
            }
        }
        for (i, s) in game.songs.iter().enumerate() {
            let [tune, drive] = crate::song::render(s);
            for (layer, s) in [("tune", &tune), ("drums", &drive)] {
                let _ = std::fs::write(std::path::Path::new(&dir).join(format!("{}-{layer}-{i}.wav", game.id)), crate::song::wav(s, 2));
            }
            let both: Vec<f32> = tune.iter().zip(&drive).map(|(a, b)| (a + b) * 0.6).collect();
            let _ = std::fs::write(std::path::Path::new(&dir).join(format!("{}-{i}.wav", game.id)), crate::song::wav(&both, 2));
        }
    }
}
