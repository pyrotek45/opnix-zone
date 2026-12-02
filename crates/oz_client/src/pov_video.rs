//! Records the rendered in-game camera into a short rolling buffer. The
//! framebuffer contains the world and viewmodel without desktop or chat UI.

use crate::{ClientSet, hud::{ScopeImages, spawn_scope_mask}, input::Controls, killcam::KillCam, ui::{self, Screen}, view::{ViewState, WorldCamera, WorldTarget}};
use bevy::{
    asset::RenderAssetUsages, diagnostic::FrameCount, image::ImageSampler, prelude::*,
    render::{gpu_readback::{Readback, ReadbackComplete}, renderer::RenderDevice, render_resource::{Extent3d, TextureDimension, TextureFormat}},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once}, window::PrimaryWindow,
};
use image::{ExtendedColorType, ImageFormat, ImageEncoder, ImageReader, Limits, codecs::webp::WebPEncoder};
use oz_sim::{pov::{self, CameraAmbience, CameraClip, CameraFrame, CameraSight, CameraSound, CaptureRequest, CaptureSubmission}, prelude::*};
use std::{collections::{BTreeMap, VecDeque}, io::Cursor, sync::Arc};

const DECODE_AHEAD: usize = 3;
const ENCODE_JOBS: usize = 8;
const HISTORY_BYTES: usize = 160 * 1024 * 1024;

struct DecodeQueue {
    clip: Arc<CameraClip>,
    next: usize,
    jobs: VecDeque<(usize, Task<Option<Image>>)>,
}

impl DecodeQueue {
    fn new(clip: CameraClip) -> Self {
        let mut queue = Self { clip: Arc::new(clip), next: 0, jobs: VecDeque::new() };
        queue.fill();
        queue
    }

    fn fill(&mut self) {
        while self.jobs.len() < DECODE_AHEAD && self.next < self.clip.frames.len() {
            let index = self.next;
            let clip = Arc::clone(&self.clip);
            self.jobs.push_back((index, AsyncComputeTaskPool::get().spawn(async move { decode(&clip.frames[index]) })));
            self.next += 1;
        }
    }

    fn take_ready(&mut self, due: usize) -> Option<(usize, Image)> {
        let mut latest = None;
        while let Some((index, task)) = self.jobs.front_mut() {
            if *index > due {
                break;
            }
            let Some(image) = block_on(poll_once(task)) else { break };
            if let Some(image) = image {
                latest = Some((*index, image));
            }
            self.jobs.pop_front();
        }
        self.next = self.next.max(due);
        self.fill();
        latest
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) struct ScheduledCapture {
    native_dither: Option<bool>,
    pub(crate) player: u8,
    pub(crate) stamp: f32,
    pub(crate) queued: f32,
    final_frame: bool,
    sight: CameraSight,
}

#[derive(Component, Clone, Copy)]
struct CaptureTexture {
    frame: u32,
    width: u32,
    height: u32,
    format: TextureFormat,
}

struct Capture {
    native_dither: Option<bool>,
    time: f32,
    webp: Arc<Vec<u8>>,
    sight: CameraSight,
}

#[derive(Resource, Default)]
pub(crate) struct CameraHistory {
    next: f32,
    footage: BTreeMap<u8, Footage>,
    waiting: Vec<(CaptureRequest, f32)>,
    encoding: Vec<(ScheduledCapture, Task<Option<Vec<u8>>>)>,
}

#[derive(Default)]
struct Footage {
    frames: VecDeque<Capture>,
    sounds: VecDeque<(f32, CameraSound)>,
    ambience: VecDeque<(f32, CameraAmbience)>,
    frame_bytes: usize,
}

#[cfg(feature = "audio")]
impl CameraHistory {
    pub(crate) fn audio(&self, killer: u8, start: f32, death: f32) -> (Vec<CameraSound>, Vec<CameraAmbience>) {
        self.footage.get(&killer).map_or_else(Default::default, |footage| footage.audio(start, death))
    }
    pub(crate) fn record_sound(&mut self, player: u8, stamp: f32, sound: CameraSound) {
        let sounds = &mut self.footage.entry(player).or_default().sounds;
        sounds.push_back((stamp, sound));
        while sounds.len() > pov::MAX_SOUNDS * 2 {
            sounds.pop_front();
        }
    }

    pub(crate) fn record_ambience(&mut self, player: u8, stamp: f32, phase_ms: u32, gains: [f32; 4]) {
        let samples = &mut self.footage.entry(player).or_default().ambience;
        let gains = gains.map(|gain| (gain.clamp(0.0, 1.0) * 100.0).round() as u8);
        samples.push_back((stamp, CameraAmbience { milliseconds: 0, phase_ms, gains }));
        if samples.len() > pov::MAX_AMBIENCE_SAMPLES {
            samples.pop_front();
        }
    }
}

impl Footage {
    fn has_frame(&self, time: f32) -> bool {
        let index = self.frames.partition_point(|frame| frame.time < time);
        self.frames.get(index).is_some_and(|frame| frame.time == time)
    }

    fn store_frame(&mut self, frame: Capture) {
        let index = self.frames.partition_point(|previous| previous.time < frame.time);
        if self.frames.get(index).is_some_and(|previous| previous.time == frame.time) {
            return;
        }
        self.frame_bytes += frame.webp.len();
        self.frames.insert(index, frame);
        while self.frame_bytes > pov::MAX_LOCAL_CLIP_BYTES {
            self.thin();
        }
    }

    fn thin(&mut self) -> usize {
        let index = (1..self.frames.len().saturating_sub(1)).min_by(|&a, &b| {
            let span = |i: usize| self.frames[i + 1].time - self.frames[i - 1].time;
            span(a).total_cmp(&span(b))
        }).unwrap_or(0);
        let bytes = self.frames.remove(index).unwrap().webp.len();
        self.frame_bytes -= bytes;
        bytes
    }

    fn expire_before(&mut self, cutoff: f32) {
        while self.frames.front().is_some_and(|frame| frame.time < cutoff) {
            self.frame_bytes -= self.frames.pop_front().unwrap().webp.len();
        }
        while self.sounds.front().is_some_and(|(at, _)| *at < cutoff) {
            self.sounds.pop_front();
        }
        while self.ambience.get(1).is_some_and(|(at, _)| *at <= cutoff) {
            self.ambience.pop_front();
        }
        if self.ambience.front().is_some_and(|(at, _)| *at + 0.2 < cutoff) {
            self.ambience.pop_front();
        }
    }

    fn clip(&self, death: f32, byte_limit: usize) -> Option<CameraClip> {
        let end = self.frames.partition_point(|frame| frame.time <= death);
        let newest = self.frames.get(end.checked_sub(1)?)?;
        if newest.time < death - 0.5 {
            return None;
        }
        let start = (death - pov::SECONDS).max(self.frames.front()?.time);
        let first = self.frames.partition_point(|frame| frame.time <= start).saturating_sub(1);
        let available = end - first;
        if available < 2 {
            return None;
        }
        // Keep both ends of the clip. If a demanding render exceeds the
        // transfer budget, use fewer complete frames over the same time span.
        let mut count = available.min(pov::MAX_FRAMES);
        let mut frames = loop {
            let samples = (0..count).map(|index| &self.frames[first + index * (available - 1) / (count - 1)]);
            let bytes = samples.clone().map(|frame| frame.webp.len()).sum::<usize>();
            if bytes <= byte_limit {
                break samples.map(|frame| CameraFrame {
                    milliseconds: ((frame.time - start).max(0.0) * 1000.0).round() as u16,
                    webp: frame.webp.clone(),
                    sight: frame.sight,
                }).collect::<Vec<_>>();
            }
            if count == 2 {
                return None;
            }
            count = (count * byte_limit / bytes).clamp(2, count - 1);
        };
        frames.dedup_by_key(|frame| frame.milliseconds);
        let duration_ms = ((death - start) * 1000.0).round() as u16;
        let (sounds, ambience) = self.audio(start, death);
        let native_dither = self.frames[first].native_dither.filter(|dither| self.frames.range(first..end).all(|frame| frame.native_dither == Some(*dither)));
        let clip = CameraClip { native_dither, duration_ms, frames, sounds, ambience };
        clip.valid_for(byte_limit).then_some(clip)
    }
    fn audio(&self, start: f32, death: f32) -> (Vec<CameraSound>, Vec<CameraAmbience>) {
        let duration_ms = ((death - start) * 1000.0).round() as u16;
        let mut sounds: Vec<_> = self.sounds.iter().filter_map(|&(stamp, mut sound)| {
            (start..=death).contains(&stamp).then(|| {
                sound.milliseconds = ((stamp - start) * 1000.0).round() as u16;
                sound
            })
        }).collect();
        if sounds.len() > pov::MAX_SOUNDS {
            // Preserve the killing update even when older sounds are louder.
            sounds.sort_by_key(|sound| std::cmp::Reverse((sound.milliseconds == duration_ms, sound.gain[0].max(sound.gain[1]))));
            sounds.truncate(pov::MAX_SOUNDS);
        }
        sounds.sort_by_key(|sound| sound.milliseconds);
        let first_sample = self.ambience.partition_point(|(stamp, _)| *stamp <= start).saturating_sub(1);
        let mut ambience: Vec<_> = self.ambience.iter().skip(first_sample).take_while(|(stamp, _)| *stamp <= death)
            .map(|&(stamp, mut sample)| {
                sample.phase_ms = sample.phase_ms.saturating_add(((start - stamp).max(0.0) * 1000.0).round() as u32);
                sample.milliseconds = ((stamp - start).max(0.0) * 1000.0).round() as u16;
                sample
            }).collect();
        ambience.dedup_by_key(|sample| sample.milliseconds);
        (sounds, ambience)
    }

}

struct Playback {
    decoder: DecodeQueue,
    death: Option<(u8, f32)>,
    cursor: usize,
    started: f64,
    end_ms: f64,
    image: Handle<Image>,
    layer: Entity,
    scope: [Entity; 3],
    sight: CameraSight,
}

impl Playback {
    fn advance(&mut self, milliseconds: f64) -> Option<(Image, CameraSight)> {
        let due = self.decoder.clip.frames.partition_point(|frame| f64::from(frame.milliseconds) <= milliseconds).saturating_sub(1);
        if due == self.cursor {
            return None;
        }
        let (next, image) = self.decoder.take_ready(due)?;
        self.cursor = next;
        if next == self.decoder.clip.frames.len() - 1 {
            // The last image can be the killing shot at the exact clip
            // boundary. Leave it on screen for one recording frame period.
            self.end_ms = self.end_ms.max(milliseconds + 1000.0 / pov::FRAME_RATE as f64);
        }
        Some((image, self.decoder.clip.frames[next].sight))
    }

    fn show_sight(&mut self, sight: CameraSight, scopes: &ScopeImages, commands: &mut Commands) {
        set_sight(&mut self.sight, self.scope, sight, scopes, commands);
    }
}

pub(crate) fn set_sight(previous: &mut CameraSight, scope: [Entity; 3], sight: CameraSight, scopes: &ScopeImages, commands: &mut Commands) {
        if *previous == sight {
            return;
        }
        *previous = sight;
        let [mask, glass, power] = scope;
        commands.entity(mask).insert(if sight.mask == 0 { Visibility::Hidden } else { Visibility::Inherited });
        if sight.mask != 0 {
            commands.entity(glass).insert(ImageNode::new(scopes.image(sight.mask)));
            commands.entity(power).insert(Text::new(if sight.power > 0 { format!("{}X", sight.power) } else { String::new() }));
        }
}

#[derive(Resource, Default)]
pub(crate) struct Video {
    pub(crate) scene_sample: Option<(u8, f32, u16)>,
    waiting: Option<QueuedVideo>,
    active: Option<Playback>,
}

struct QueuedVideo {
    killer: u8,
    title: Option<String>,
    death: Option<(u8, f32)>,
    decoder: DecodeQueue,
}

impl Video {
    pub(crate) fn queue_death(&mut self, killer: u8, stamp: f32, clip: CameraClip) {
        self.waiting = Some(QueuedVideo { killer, title: None, death: Some((killer, stamp)), decoder: DecodeQueue::new(clip) });
    }
    pub(crate) fn stop(&mut self, commands: &mut Commands) {
        self.waiting = None;
        if let Some(play) = self.active.take() { commands.entity(play.layer).try_despawn(); }
    }
    pub(crate) fn position_ms(&self) -> Option<u16> {
        if let Some((_, _, time)) = self.scene_sample { return Some(time); }
        let playback = self.active.as_ref()?;
        Some(playback.decoder.clip.frames.get(playback.cursor)?.milliseconds)
    }

    pub(crate) fn death_sample(&self) -> Option<(u8, f32, u16)> {
        if self.scene_sample.is_some() { return self.scene_sample; }
        let (killer, death) = self.active.as_ref()?.death?;
        Some((killer, death, self.position_ms()?))
    }
}

#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct VideoPlayback;

#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct DeliverRecording;

#[cfg(feature = "audio")]
#[derive(Event)]
pub(crate) struct ClipAudio {
    pub layer: Entity,
    pub sounds: Vec<CameraSound>,
    pub ambience: Vec<CameraAmbience>,
    pub duration_ms: u16,
}

pub struct CameraRecordingPlugin;

impl Plugin for CameraRecordingPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::death_scene::DeathScenePlugin).init_resource::<CameraHistory>()
            .init_resource::<Video>()
            .add_systems(First, disarm_readbacks)
            .add_systems(OnExit(MatchPhase::Active), reset)
            .add_systems(Update, (capture, crate::bot_pov::record, finish_encoding, deliver.in_set(DeliverRecording), finish_highlight, expire_history, play.in_set(VideoPlayback), live_camera).chain().in_set(ClientSet::Present)
                .after(crate::view::FollowPlayer).after(crate::killcam::RecordAwards).run_if(in_state(MatchPhase::Active)));
        #[cfg(feature = "audio")]
        app.add_event::<ClipAudio>().configure_sets(Update, crate::audio::RecordAudio.before(DeliverRecording));
    }
}

fn disarm_readbacks(frame: Res<FrameCount>, requests: Query<(Entity, &CaptureTexture), With<Readback>>, mut commands: Commands) {
    for (entity, capture) in &requests {
        if capture.frame != frame.0 {
            commands.entity(entity).remove::<Readback>();
        }
    }
}

fn reset(
    mut history: ResMut<CameraHistory>, mut video: ResMut<Video>,
    pending: Query<Entity, With<ScheduledCapture>>, mut commands: Commands,
) {
    *history = CameraHistory::default();
    *video = Video::default();
    for entity in &pending {
        commands.entity(entity).try_despawn();
    }
}

#[allow(clippy::too_many_arguments)]
fn capture(
    time: Res<Time>, role: Res<NetRole>, clock: Res<oz_sim::net::ServerClock>,
    (state, settings): (Res<MatchState>, Res<crate::settings::Settings>), screen: Res<Screen>, target: Res<WorldTarget>, cam: Res<KillCam>, view: Res<ViewState>,
    spectator: Res<crate::spectate::Spectate>, local: Query<(&Player, &Health), With<LocalPlayer>>,
    (frame, images): (Res<FrameCount>, Res<Assets<Image>>),
    mut history: ResMut<CameraHistory>, pending: Query<(Entity, &ScheduledCapture)>, mut commands: Commands,
) {
    let now = time.elapsed_secs();
    if !matches!(state.phase, Phase::Live | Phase::Won) {
        history.footage.clear();
        history.waiting.clear();
        history.encoding.clear();
        for (entity, _) in &pending {
            commands.entity(entity).try_despawn();
        }
        return;
    }
    let Ok((player, health)) = local.single() else { return };
    let stamp = if *role == NetRole::Client { clock.now(now) } else { now };
    let highlight = cam.request.as_ref().is_some_and(|request| request.killer == player.id && request.stamp == stamp);
    if (state.phase != Phase::Live && !highlight) || *screen != Screen::None || spectator.enabled || cam.playing()
        || (!health.alive() && !highlight) || (now < history.next && !highlight)
    {
        return;
    }
    let mut in_flight = history.encoding.iter().filter(|(capture, _)| capture.player == player.id).count();
    for (entity, capture) in pending.iter().filter(|(_, capture)| capture.player == player.id) {
        if now - capture.queued < 1.0 {
            in_flight += 1;
        } else {
            commands.entity(entity).try_despawn();
        }
    }
    if in_flight >= 4 && !highlight {
        return;
    }
    let interval = if *role == NetRole::Offline {
        let budget = if time.delta_secs() > 1.0 / 30.0 { 4.0 } else { 2.0 };
        (time.delta_secs() * budget).max(1.0 / 30.0)
    } else { time.delta_secs().max(1.0 / pov::FRAME_RATE as f32) };
    history.next = now + interval;
    let sight = if view.scoped > 0.5 {
        CameraSight { mask: view.scope_kind, power: view.scope_power.unwrap_or(0) }
    } else {
        CameraSight::default()
    };
    if let Some(image) = images.get(&target.0) {
        queue_frame(&mut commands, ScheduledCapture { native_dither: Some(settings.dither), player: player.id, stamp, queued: now, final_frame: highlight, sight }, target.0.clone(), image, frame.0);
    }
}

pub(crate) fn queue_bot_frame(commands: &mut Commands, player: u8, stamp: f32, final_frame: bool, dither: bool, target: Handle<Image>, image: &Image, frame: u32) {
    queue_frame(commands, ScheduledCapture { native_dither: Some(dither), player, stamp, queued: stamp, final_frame, sight: CameraSight::default() }, target, image, frame);
}

fn queue_frame(commands: &mut Commands, stamp: ScheduledCapture, target: Handle<Image>, image: &Image, frame: u32) {
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 || width.max(height) > pov::MAX_DIMENSION {
        return;
    }
    let texture = CaptureTexture { frame, width, height, format: image.texture_descriptor.format };
    commands.spawn((stamp, texture, Readback::texture(target))).observe(store);
}

fn store(mut trigger: Trigger<ReadbackComplete>, captured: Query<(&ScheduledCapture, &CaptureTexture)>, mut history: ResMut<CameraHistory>, mut commands: Commands) {
    let Ok((&stamp, &texture)) = captured.get(trigger.target()) else { return };
    commands.entity(trigger.target()).try_despawn();
    if stamp.final_frame {
        debug!(killer = stamp.player, time = stamp.stamp, "Killing frame finished GPU readback");
    }
    // Under load drop the oldest unfinished encode so a forced final shot can
    // still get through. The worker owns the pixels until it finishes.
    if history.encoding.len() >= ENCODE_JOBS {
        if let Some(index) = history.encoding.iter().position(|(old, _)| !old.final_frame) {
            drop(history.encoding.remove(index));
        } else if !stamp.final_frame {
            return;
        } else {
            drop(history.encoding.remove(0));
        }
    }
    let mut pixels = std::mem::take(&mut trigger.event_mut().0);
    history.encoding.push((stamp, AsyncComputeTaskPool::get().spawn(async move {
        let row = texture.width as usize * 4;
        let stride = RenderDevice::align_copy_bytes_per_row(row);
        let height = texture.height as usize;
        if pixels.len() != stride * height {
            return None;
        }
        if row != stride {
            for y in 1..height {
                pixels.copy_within(y * stride..y * stride + row, y * row);
            }
            pixels.truncate(row * height);
        }
        encode(pixels, texture.width, texture.height, texture.format)
    })));
}

fn finish_encoding(time: Res<Time>, mut history: ResMut<CameraHistory>) {
    let CameraHistory { encoding, footage, .. } = &mut *history;
    encoding.retain_mut(|(stamp, job)| {
        let Some(result) = block_on(poll_once(job)) else { return time.elapsed_secs() - stamp.queued < 0.9 };
        if let Some(webp) = result {
            if stamp.final_frame {
                debug!(killer = stamp.player, time = stamp.stamp, bytes = webp.len(), "Killing frame finished encoding");
            }
            footage.entry(stamp.player).or_default().store_frame(Capture { native_dither: stamp.native_dither, time: stamp.stamp, webp: Arc::new(webp), sight: stamp.sight });
        }
        false
    });
}

fn encode(mut pixels: Vec<u8>, width: u32, height: u32, format: TextureFormat) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width.max(height) > pov::MAX_DIMENSION
        || pixels.len() != width as usize * height as usize * 4
    {
        return None;
    }
    match format {
        TextureFormat::Bgra8UnormSrgb | TextureFormat::Bgra8Unorm => {
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
        }
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm => {}
        _ => return None,
    }
    let mut bytes = Vec::new();
    WebPEncoder::new_lossless(&mut bytes).write_image(&pixels, width, height, ExtendedColorType::Rgba8).ok()?;
    (bytes.len() <= pov::MAX_FRAME_BYTES).then_some(bytes)
}

fn deliver(
    time: Res<Time>, mut history: ResMut<CameraHistory>, mut requests: EventReader<CaptureRequest>,
    pending: Query<&ScheduledCapture>, mut uploads: EventWriter<CaptureSubmission>,
) {
    let now = time.elapsed_secs();
    history.waiting.extend(requests.read().map(|request| (*request, now + 0.40)));
    let CameraHistory { footage, waiting, encoding, .. } = &mut *history;
    waiting.retain(|(request, until)| {
        let source = footage.get(&request.killer);
        let is_terminal = |capture: &ScheduledCapture| capture.final_frame && capture.player == request.killer && capture.stamp == request.death;
        let terminal_in_flight = encoding.iter().any(|(capture, _)| is_terminal(capture)) || pending.iter().any(is_terminal);
        let exact = source.is_some_and(|source| source.has_frame(request.death));
        if !exact {
            let first_deadline = now < *until && (terminal_in_flight
                || source.and_then(|source| source.frames.back()).is_none_or(|frame| frame.time < request.death));
            if first_deadline || (terminal_in_flight && now < *until + 0.55) {
                return true;
            }
        }
        let limit = if request.local_playback { pov::MAX_LOCAL_CLIP_BYTES } else { pov::MAX_CLIP_BYTES };
        let clip = source.and_then(|source| source.clip(request.death, limit));
        debug!(killer = request.killer, death = request.death,
            last = source.and_then(|buffer| buffer.frames.back()).map(|frame| frame.time),
            "Delivering recording");
        uploads.write(CaptureSubmission { killer: request.killer, number: request.number, clip });
        false
    });
}

fn expire_history(time: Res<Time>, role: Res<NetRole>, clock: Res<oz_sim::net::ServerClock>, cam: Res<KillCam>, mut history: ResMut<CameraHistory>) {
    let now = if *role == NetRole::Client { clock.now(time.elapsed_secs()) } else { time.elapsed_secs() };
    let CameraHistory { footage, waiting, .. } = &mut *history;
    footage.retain(|id, buffer| {
        let highlight = cam.request.as_ref().filter(|request| request.killer == *id).map(|request| request.stamp);
        let end = waiting.iter().filter(|(request, _)| request.killer == *id)
            .map(|(request, _)| request.death).chain(highlight).fold(now, f32::min);
        buffer.expire_before(end - pov::SECONDS);
        !buffer.frames.is_empty() || !buffer.sounds.is_empty() || !buffer.ambience.is_empty()
    });
    let mut total = footage.values().map(|buffer| buffer.frame_bytes).sum::<usize>();
    while total > HISTORY_BYTES {
        let Some(buffer) = footage.values_mut().filter(|buffer| !buffer.frames.is_empty())
            .max_by_key(|buffer| (buffer.frames.len() > 2, buffer.frame_bytes)) else { break };
        // Thin the most memory-intensive camera first. Keep the endpoints.
        total -= buffer.thin();
    }
}

fn finish_highlight(time: Res<Time>, history: Res<CameraHistory>, mut cam: ResMut<KillCam>, mut dirty: ResMut<ui::UiDirty>, screen: Res<Screen>) {
    let Some(request) = cam.request.as_ref() else { return };
    let clip = history.footage.get(&request.killer).filter(|buffer| buffer.has_frame(request.stamp))
        .and_then(|buffer| buffer.clip(request.stamp, pov::MAX_LOCAL_CLIP_BYTES));
    if let Some(clip) = clip {
        let request = cam.request.take().expect("highlight request is present");
        cam.save_highlight(request, clip);
        if *screen == Screen::GameOver {
            dirty.0 = true;
        }
    } else if time.elapsed_secs() >= request.deadline {
        cam.request = None;
    }
}

fn decode(frame: &CameraFrame) -> Option<Image> {
    let mut reader = ImageReader::with_format(Cursor::new(frame.webp.as_slice()), ImageFormat::WebP);
    let mut limits = Limits::default();
    limits.max_image_width = Some(pov::MAX_DIMENSION);
    limits.max_image_height = Some(pov::MAX_DIMENSION);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let pixels = reader.decode().ok()?.into_rgba8();
    let (width, height) = pixels.dimensions();
    let mut image = Image::new(Extent3d { width, height, depth_or_array_layers: 1 }, TextureDimension::D2,
        pixels.into_raw(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::nearest();
    Some(image)
}

pub(crate) fn overlay(commands: &mut Commands, scopes: &ScopeImages, image: Handle<Image>, fit_width: f32, fit_height: f32, name: &str, title: Option<&str>, gamepad: bool) -> (Entity, [Entity; 3]) {
        let canvas = commands.spawn((ImageNode::new(image.clone()), Node {
            width: Val::Percent(fit_width), height: Val::Percent(fit_height), ..default()
        })).id();
        let (scope_root, glass) = spawn_scope_mask(commands, scopes.image(2));
        commands.entity(scope_root).insert((ChildOf(canvas), GlobalZIndex(101)));
        let mut power = Entity::PLACEHOLDER;
        commands.entity(scope_root).with_children(|overlay| {
            overlay.spawn(Node {
                position_type: PositionType::Absolute, width: Val::Percent(100.0), bottom: Val::Percent(20.0),
                justify_content: JustifyContent::Center, ..default()
            }).with_children(|row| {
                power = row.spawn((Text::new(""), TextFont { font_size: 18.0, ..default() }, TextColor(ui::TEXT))).id();
            });
        });
        
        let layer = commands.spawn((MatchEntity, GlobalZIndex(100), BackgroundColor(Color::BLACK), Node {
            position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0),
            justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default()
        })).with_children(|root| {
            root.spawn((GlobalZIndex(102), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.72)), Node {
                position_type: PositionType::Absolute, top: Val::Px(20.0), left: Val::Px(20.0),
                padding: UiRect::all(Val::Px(12.0)), flex_direction: FlexDirection::Column, ..default()
            })).with_children(|label| {
                let heading = if title.is_some() { "PLAY OF THE MATCH" } else { "KILLCAM" };
                ui::label(label, format!("{heading}  |  {name}"), 22.0, ui::TEXT);
                if let Some(title) = title {
                    ui::label(label, title, 16.0, ui::TEXT);
                }
                ui::label(label, if gamepad { "A TO SKIP" } else { "CLICK OR ENTER TO SKIP" }, 15.0, ui::ACCENT);
            });
        }).id();
        commands.entity(canvas).insert(ChildOf(layer));
        (layer, [scope_root, glass, power])
}

#[allow(clippy::too_many_arguments)]
fn play(
    time: Res<Time<Real>>, controls: Res<Controls>, state: Res<MatchState>,
    mut video: ResMut<Video>, mut cam: ResMut<KillCam>,
    mut images: ResMut<Assets<Image>>, mut commands: Commands,
    windows: Query<&Window, With<PrimaryWindow>>, scopes: Res<ScopeImages>,
    (screen, mut actions): (Res<Screen>, EventReader<ui::ActEvent>),
    #[cfg(feature = "audio")] mut audio: EventWriter<ClipAudio>,
) {
    let watch = actions.read().any(|action| action.0 == ui::Act::WatchPlay) && *screen == Screen::GameOver;
    let skip = cam.video_active && !watch && (controls.jump_pressed || controls.ui.accept || controls.ui.back || controls.fire_pressed);
    if skip || !matches!(state.phase, Phase::Live | Phase::Won) {
        if let Some(previous) = video.active.take() {
            commands.entity(previous.layer).try_despawn();
        }
        video.waiting = None;
        cam.video_active = false;
        return;
    }
    if watch && let Some(highlight) = &cam.highlight {
        video.waiting = Some(QueuedVideo { killer: highlight.killer, title: Some(highlight.title.clone()), death: None, decoder: DecodeQueue::new(highlight.clip.clone()) });
    }
    if let Some(waiting) = &mut video.waiting
        && let Some((_, first)) = waiting.decoder.take_ready(0)
    {
        let QueuedVideo { killer, title, death, decoder } = video.waiting.take().unwrap();
        if let Some(previous) = video.active.take() {
            commands.entity(previous.layer).try_despawn();
        }
        let aspect = first.width() as f32 / first.height() as f32;
        let window_aspect = windows.single().map_or(aspect, |window| window.width() / window.height().max(1.0));
        let fit_width = (100.0 * aspect / window_aspect).min(100.0);
        let fit_height = (100.0 * window_aspect / aspect).min(100.0);
        let image = images.add(first);
        let name = state.roster.iter().find(|entry| entry.id == killer).map_or("OPPONENT", |entry| entry.name.as_str());
        let (layer, scope) = overlay(&mut commands, &scopes, image.clone(), fit_width, fit_height, name, title.as_deref(), controls.gamepad);
        let end_ms = decoder.clip.duration_ms;
        #[cfg(feature = "audio")]
        let end_ms = if decoder.clip.sounds.is_empty() && decoder.clip.ambience.is_empty() {
            end_ms
        } else {
            let duration_ms = decoder.clip.sounds.last().map_or(end_ms, |last| end_ms.max(last.milliseconds + pov::SOUND_TAIL_MS));
            audio.write(ClipAudio { layer, sounds: decoder.clip.sounds.clone(), ambience: decoder.clip.ambience.clone(), duration_ms });
            duration_ms
        };
        let first_sight = decoder.clip.frames[0].sight;
        let mut playback = Playback {
            end_ms: f64::from(end_ms),
            decoder, death, cursor: 0, started: time.elapsed_secs_f64(), image, layer,
            scope, sight: CameraSight::default(),
        };
        playback.show_sight(first_sight, &scopes, &mut commands);
        video.active = Some(playback);
    }
    if video.waiting.as_ref().is_some_and(|waiting| waiting.decoder.jobs.front().is_none_or(|(index, _)| *index > 0)) {
        video.waiting = None;
    }
    let Some(play) = &mut video.active else { cam.video_active = false; return };
    let milliseconds = (time.elapsed_secs_f64() - play.started) * 1000.0;
    if let Some((decoded, sight)) = play.advance(milliseconds) {
        images.insert(play.image.id(), decoded);
        play.show_sight(sight, &scopes, &mut commands);
    }
    let last_pending = play.cursor + 1 < play.decoder.clip.frames.len();
    cam.video_active = milliseconds < play.end_ms || (last_pending && milliseconds < play.end_ms + 750.0);
    if !cam.video_active {
        commands.entity(play.layer).try_despawn();
        video.active = None;
    }
}

fn live_camera(cam: Res<KillCam>, stage: Res<crate::showroom::Stage>, server: Option<Res<crate::ServerCapture>>, mut world: Query<&mut Camera, With<WorldCamera>>) {
    let active = !cam.video_active && *stage == crate::showroom::Stage::Hidden && server.is_none();
    if let Ok(mut camera) = world.single_mut()
        && camera.is_active != active
    {
        camera.is_active = active;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn world_camera_sleeps_during_playback_and_offscreen_capture() {
        let mut world = World::new();
        world.init_resource::<KillCam>();
        world.init_resource::<crate::showroom::Stage>();
        let camera = world.spawn((WorldCamera, Camera::default())).id();
        world.run_system_once(live_camera).unwrap();
        assert!(world.get::<Camera>(camera).unwrap().is_active);

        world.insert_resource(crate::showroom::Stage::Lineup);
        world.run_system_once(live_camera).unwrap();
        assert!(!world.get::<Camera>(camera).unwrap().is_active);

        world.insert_resource(crate::showroom::Stage::Hidden);
        world.resource_mut::<KillCam>().video_active = true;
        world.run_system_once(live_camera).unwrap();
        assert!(!world.get::<Camera>(camera).unwrap().is_active);

        world.resource_mut::<KillCam>().video_active = false;
        world.insert_resource(crate::ServerCapture(UVec2::new(320, 180)));
        world.run_system_once(live_camera).unwrap();
        assert!(!world.get::<Camera>(camera).unwrap().is_active);
    }

    #[test]
    fn highlight_waits_for_its_exact_camera_frame() {
        let mut world = World::new();
        world.init_resource::<Time>();
        world.init_resource::<CameraHistory>();
        world.init_resource::<KillCam>();
        world.init_resource::<ui::UiDirty>();
        world.insert_resource(Screen::GameOver);
        world.resource_mut::<KillCam>().request = Some(crate::killcam::HighlightRequest {
            killer: 200, stamp: 6.0, title: "HEADSHOT".to_string(), score: 3.5, deadline: 6.8,
        });
        for (stamp, byte) in [(1.0, 1), (5.95, 2)] {
            world.resource_mut::<CameraHistory>().footage.entry(200).or_default()
                .store_frame(Capture { native_dither: None, time: stamp, webp: sample_webp(byte), sight: CameraSight::default() });
        }
        world.run_system_once(finish_highlight).unwrap();
        assert!(world.resource::<KillCam>().highlight.is_none());
        assert!(world.resource::<KillCam>().request.is_some());

        world.resource_mut::<CameraHistory>().footage.get_mut(&200).unwrap()
            .store_frame(Capture { native_dither: None, time: 6.0, webp: sample_webp(3), sight: CameraSight::default() });
        world.run_system_once(finish_highlight).unwrap();
        let cam = world.resource::<KillCam>();
        let highlight = cam.highlight.as_ref().unwrap();
        assert_eq!(highlight.clip.duration_ms, 5000);
        assert_eq!(highlight.clip.frames.last().unwrap().webp[16], 3);
        assert_eq!(cam.best_play(), Some((200, "HEADSHOT")));
        assert!(world.resource::<ui::UiDirty>().0);
    }

    #[test]
    fn gpu_readback_can_finish_after_the_match_resets() {
        let mut world = World::new();
        world.init_resource::<CameraHistory>();
        world.init_resource::<Video>();
        world.run_system_once(|mut commands: Commands| {
            let image = Image::default();
            queue_bot_frame(&mut commands, 200, 10.0, false, true, Handle::default(), &image, 12);
            queue_bot_frame(&mut commands, 201, 10.0, false, true, Handle::default(), &image, 12);
        }).unwrap();
        let mut captures = world.query_filtered::<Entity, With<ScheduledCapture>>();
        let entities: Vec<_> = captures.iter(&world).collect();
        let [reading, queued] = entities[..] else { panic!("expected two captures") };
        world.insert_resource(FrameCount(13));
        world.run_system_once(disarm_readbacks).unwrap();
        assert!(!world.entity(reading).contains::<Readback>());
        assert!(world.entity(reading).contains::<ScheduledCapture>());

        world.run_system_once(reset).unwrap();
        assert!(world.get_entity(queued).is_err());
        assert!(world.get_entity(reading).is_err());
        world.trigger_targets(ReadbackComplete(vec![0; 256]), reading);
        assert!(world.resource::<CameraHistory>().encoding.is_empty());
    }

    fn sample_webp(marker: u8) -> Arc<Vec<u8>> {
        let mut bytes = b"RIFF\0\0\0\0WEBPVP8L".to_vec();
        bytes.push(marker);
        Arc::new(bytes)
    }

    #[test]
    fn footage_waits_for_the_killing_frame_when_a_later_readback_finishes_first() {
        let mut world = World::new();
        world.init_resource::<CameraHistory>();
        world.init_resource::<Time>();
        world.init_resource::<Events<CaptureRequest>>();
        world.init_resource::<Events<CaptureSubmission>>();
        world.resource_mut::<Time>().advance_by(std::time::Duration::from_secs(10));
        let request = CaptureRequest { number: 1, killer: 200, death: 10.0, local_playback: true };
        world.send_event(request);
        world.spawn(ScheduledCapture { native_dither: None,
            player: 200, stamp: 10.0, queued: 10.0, final_frame: true, sight: CameraSight::default(),
        });
        let frame = |time| Capture { native_dither: None, time, webp: sample_webp(1), sight: CameraSight::default() };
        {
            let mut history = world.resource_mut::<CameraHistory>();
            let footage = history.footage.entry(200).or_default();
            for time in [5.0, 9.99, 10.02] {
                footage.store_frame(frame(time));
            }
        }
        let deliver = world.register_system(deliver);
        world.run_system(deliver).unwrap();
        assert!(world.resource::<Events<CaptureSubmission>>().is_empty());
        assert_eq!(world.resource::<CameraHistory>().waiting.len(), 1);

        let terminal = frame(10.0);
        let pixels = Arc::clone(&terminal.webp);
        world.resource_mut::<CameraHistory>().footage.get_mut(&200).unwrap().store_frame(terminal);
        world.run_system(deliver).unwrap();
        let upload = world.resource_mut::<Events<CaptureSubmission>>().drain().next().unwrap();
        let clip = upload.clip.unwrap();
        assert_eq!(clip.frames.last().unwrap().milliseconds, 5000);
        assert!(Arc::ptr_eq(&pixels, &clip.frames.last().unwrap().webp));
    }

    #[test]
    fn a_camera_frame_round_trips_at_its_rendered_size_without_pixel_loss() {
        let (width, height) = (773u32, 427u32);
        let pixels: Vec<u8> = (0..width * height).flat_map(|i| {
            [i.wrapping_mul(37) as u8, (i / 11) as u8, (i % 157) as u8, 255]
        }).collect();
        let rendered = Image::new(Extent3d { width, height, depth_or_array_layers: 1 }, TextureDimension::D2,
            pixels.clone(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        let webp = encode(rendered.data.unwrap(), width, height, TextureFormat::Rgba8UnormSrgb).unwrap().into();
        let recovered = decode(&CameraFrame { milliseconds: 0, webp, sight: CameraSight::default() }).unwrap();
        assert_eq!(recovered.size(), UVec2::new(width, height));
        assert_eq!(recovered.data.unwrap(), pixels);
    }

    #[test]
    fn clip_stops_at_the_recorded_kill_and_keeps_the_full_five_second_window() {
        let footage = Footage {
            frames: (0..=60).map(|frame| Capture { native_dither: None,
                time: frame as f32 * 0.1,
                webp: sample_webp(frame),
                sight: CameraSight::default(),
            }).collect(),
            ambience: [
                (0.4, CameraAmbience { phase_ms: 300, gains: [20, 10, 40, 30], ..default() }),
                (0.5, CameraAmbience { phase_ms: 400, gains: [8, 5, 20, 12], ..default() }),
                (5.5, CameraAmbience { phase_ms: 5400, gains: [0; 4], ..default() }),
            ].into(),
            ..default()
        };
        let clip = footage.clip(5.45, pov::MAX_CLIP_BYTES).unwrap();
        assert_eq!(clip.duration_ms, 5000);
        assert_eq!(clip.frames[0].webp[16], 4);
        assert_eq!(clip.frames.last().unwrap().webp[16], 54);
        assert!(clip.frames.last().unwrap().milliseconds < 5000);
        assert_eq!(clip.ambience.len(), 2);
        assert_eq!(clip.ambience[0], CameraAmbience { milliseconds: 0, phase_ms: 350, gains: [20, 10, 40, 30] });
        assert_eq!(clip.ambience[1].milliseconds, 50);
        assert!(footage.clip(7.0, pov::MAX_CLIP_BYTES).is_none());
    }

    #[test]
    fn a_sample_budget_overrun_keeps_the_final_shot() {
        let death = 5.25;
        let mut footage = Footage {
            frames: (0..pov::MAX_FRAMES).map(|frame| Capture { native_dither: None,
                time: 0.25 + frame as f32 * (5.0 / pov::MAX_FRAMES as f32),
                webp: sample_webp(frame as u8),
                sight: CameraSight::default(),
            }).collect(),
            ..default()
        };
        footage.frames.push_back(Capture { native_dither: None, time: death, webp: sample_webp(99), sight: CameraSight { mask: 2, power: 8 } });
        let loud = CameraSound { milliseconds: 0, sfx: Sfx::Explosion, space: oz_core::synth::Space::Open, take: 0, gain: [100, 100], speed: 100 };
        footage.sounds.extend((0..pov::MAX_SOUNDS).map(|_| (4.75, loud)));
        footage.sounds.push_back((death, CameraSound { sfx: Sfx::Shot(0), gain: [9, 5], ..loud }));
        let clip = footage.clip(death, pov::MAX_CLIP_BYTES).unwrap();
        assert_eq!(clip.frames.len(), pov::MAX_FRAMES);
        assert_eq!(clip.frames.last().unwrap().milliseconds, 5000);
        assert_eq!(clip.frames.last().unwrap().webp[16], 99);
        assert_eq!(clip.frames.last().unwrap().sight, CameraSight { mask: 2, power: 8 });
        assert_eq!(clip.frames[0].webp[16], 0);
        assert_eq!(clip.sounds.len(), pov::MAX_SOUNDS);
        assert_eq!(clip.sounds.last().map(|sound| (sound.milliseconds, sound.sfx)), Some((5000, Sfx::Shot(0))));
    }

    #[test]
    fn sixty_frames_per_second_fit_in_the_five_second_ring() {
        let mut footage = Footage::default();
        for i in 0..=600 {
            let time = i as f32 / 60.0;
            footage.store_frame(Capture { native_dither: None, time, webp: sample_webp(i as u8), sight: CameraSight::default() });
            footage.expire_before(time - pov::SECONDS);
        }
        let clip = footage.clip(10.0, pov::MAX_LOCAL_CLIP_BYTES).unwrap();
        assert_eq!(clip.duration_ms, 5000);
        assert_eq!(clip.frames.len(), 301);
        assert_eq!(clip.frames.last().unwrap().milliseconds, 5000);
        assert!((5.0..=10.0).contains(&footage.frames.front().unwrap().time));
        footage.expire_before(11.0);
        assert!(footage.frames.is_empty());
        assert_eq!(footage.frame_bytes, 0);
    }

    #[test]
    fn playback_displays_the_killing_frame_even_when_an_update_misses_the_boundary() {
        use bevy::tasks::TaskPool;
        AsyncComputeTaskPool::get_or_init(TaskPool::new);
        let frames = [0, 4940, 5000].map(|milliseconds| {
            let image = Image::new_fill(Extent3d { width: 2, height: 2, depth_or_array_layers: 1 },
                TextureDimension::D2, &[47, 101, 175, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
            CameraFrame { milliseconds, webp: encode(image.data.unwrap(), 2, 2, TextureFormat::Rgba8UnormSrgb).unwrap().into(), sight: CameraSight::default() }
        }).into();
        let decoder = DecodeQueue::new(CameraClip { native_dither: None, duration_ms: 5000, frames, sounds: Vec::new(), ambience: Vec::new() });
        let mut play = Playback {
            decoder, death: None, cursor: 0, started: 0.0, end_ms: 5000.0, image: Handle::default(), layer: Entity::PLACEHOLDER,
            scope: [Entity::PLACEHOLDER; 3], sight: CameraSight::default(),
        };
        for (at, cursor) in [(4960.0, 1), (5032.0, 2)] {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while play.cursor < cursor {
                play.advance(at);
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            assert_eq!(play.cursor, cursor);
        }
        assert_eq!(play.end_ms, 5032.0 + 1000.0 / pov::FRAME_RATE as f64);
        assert!(play.advance(5090.0).is_none());
    }
}
