//! Match-scoped requests for a recording of the killer's rendered game camera.
//! The simulation can relay clips without a renderer or a video decoder.

use bevy::prelude::*;
use oz_core::synth::{Sfx, Space};
use serde::{Deserialize, Serialize};

pub const SECONDS: f32 = 5.0;
pub const FRAME_RATE: usize = 60;
pub const MAX_FRAMES: usize = FRAME_RATE * SECONDS as usize + 1;
pub const MAX_DIMENSION: u32 = 8192;
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_CLIP_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_LOCAL_CLIP_BYTES: usize = 112 * 1024 * 1024;
pub const MAX_SOUNDS: usize = 320;
pub const MAX_AMBIENCE_SAMPLES: usize = 64;
pub const SOUND_TAIL_MS: u16 = 300;
const MAX_SESSIONS: usize = 16;
const REQUEST_TIMEOUT: f32 = 12.0;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Event)]
pub struct CaptureRequest {
    pub number: u32,
    pub killer: u8,
    pub death: f32,
    pub local_playback: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CameraFrame {
    pub milliseconds: u16,
    #[serde(serialize_with = "serialize_webp", deserialize_with = "deserialize_webp")]
    pub webp: std::sync::Arc<Vec<u8>>,
    pub sight: CameraSight,
}

fn serialize_webp<S: serde::Serializer>(bytes: &std::sync::Arc<Vec<u8>>, serializer: S) -> Result<S::Ok, S::Error> {
    bytes.as_ref().serialize(serializer)
}

fn deserialize_webp<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<std::sync::Arc<Vec<u8>>, D::Error> {
    Vec::deserialize(deserializer).map(std::sync::Arc::new)
}

/// The human shooter's scope HUD, captured alongside the world framebuffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraSight {
    pub mask: u8,
    pub power: u8,
}

/// A sound heard from the recorded camera, with the take and listener-space mix.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraSound {
    pub milliseconds: u16,
    pub sfx: Sfx,
    pub space: Space,
    pub take: u8,
    /// Left and right channel gains in hundredths.
    pub gain: [u8; 2],
    /// Playback rate in hundredths.
    pub speed: u8,
}

impl CameraSound {
    pub fn recordable(sfx: Sfx) -> bool {
        !sfx.looping() && !matches!(sfx, Sfx::UiMove | Sfx::UiAccept | Sfx::UiDeny)
    }

    fn valid(&self) -> bool {
        Self::recordable(self.sfx) && self.take < 8 && self.gain != [0, 0] && self.gain.iter().all(|&gain| gain <= 100)
            && (50..=230).contains(&self.speed)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CameraClip {
    /// Set when the frames share an unscaled pixel grid and one dither setting.
    pub native_dither: Option<bool>,
    pub duration_ms: u16,
    pub frames: Vec<CameraFrame>,
    pub sounds: Vec<CameraSound>,
    pub ambience: Vec<CameraAmbience>,
}

/// Gains for surf, machine hum, rain and wind on the recorded listener's timeline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraAmbience {
    pub milliseconds: u16,
    pub phase_ms: u32,
    pub gains: [u8; 4],
}

impl CameraClip {
    pub fn valid(&self) -> bool {
        self.valid_for(MAX_CLIP_BYTES)
    }

    pub fn valid_for(&self, byte_limit: usize) -> bool {
        (2..=MAX_FRAMES).contains(&self.frames.len())
            && self.duration_ms > 0
            && f32::from(self.duration_ms) <= SECONDS * 1000.0
            && self.frames.first().is_some_and(|frame| frame.milliseconds == 0)
            && self.frames.last().is_some_and(|frame| frame.milliseconds <= self.duration_ms)
            && self.frames.windows(2).all(|frames| frames[0].milliseconds < frames[1].milliseconds)
            && self.frames.iter().all(|frame| frame.webp.len() <= MAX_FRAME_BYTES
                && frame.webp.starts_with(b"RIFF") && frame.webp.get(8..16) == Some(b"WEBPVP8L")
                && frame.sight.mask <= 2 && frame.sight.power <= 24)
            && self.frames.iter().map(|frame| frame.webp.len()).sum::<usize>() <= byte_limit
            && self.sounds.len() <= MAX_SOUNDS
            && self.sounds.iter().all(|sound| sound.milliseconds <= self.duration_ms && sound.valid())
            && self.sounds.windows(2).all(|pair| pair[0].milliseconds <= pair[1].milliseconds)
            && self.ambience.len() <= MAX_AMBIENCE_SAMPLES
            && self.ambience.iter().all(|sample| sample.milliseconds <= self.duration_ms && sample.gains.iter().all(|&gain| gain <= 100))
            && self.ambience.windows(2).all(|pair| pair[0].milliseconds < pair[1].milliseconds)
    }
}

#[derive(Clone, Debug, Event)]
pub struct CaptureSubmission {
    pub killer: u8,
    pub number: u32,
    pub clip: Option<CameraClip>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CameraDeath {
    pub victim: u8,
    pub request: CaptureRequest,
    pub clip: CameraClip,
}

#[derive(Resource, Default)]
pub struct ReceivedCamera(pub Option<CameraDeath>);

/// The dedicated authority has a renderer for its bots' camera recordings.
#[derive(Resource)]
pub struct HostCapture;

struct Grant {
    request: CaptureRequest,
    victim: u8,
    expires: f32,
}

#[derive(Resource, Default)]
pub(crate) struct Relay {
    next: u32,
    pending: Vec<Grant>,
}

impl Relay {
    pub(crate) fn request(&mut self, killer: u8, victim: u8, time: f32, local_playback: bool) -> Option<CaptureRequest> {
        self.pending.retain(|grant| grant.victim != victim && grant.expires >= time);
        if self.pending.len() >= MAX_SESSIONS {
            return None;
        }
        self.next = self.next.wrapping_add(1);
        let request = CaptureRequest { number: self.next, killer, death: time, local_playback };
        self.pending.push(Grant { request, victim, expires: time + REQUEST_TIMEOUT });
        Some(request)
    }

    pub(crate) fn receive(&mut self, upload: CaptureSubmission, now: f32) -> Option<CameraDeath> {
        self.pending.retain(|grant| grant.expires >= now);
        let index = self.pending.iter().position(|grant| grant.request.number == upload.number && grant.request.killer == upload.killer)?;
        let grant = self.pending.swap_remove(index);
        let limit = if grant.request.local_playback { MAX_LOCAL_CLIP_BYTES } else { MAX_CLIP_BYTES };
        let clip = upload.clip.filter(|clip| clip.valid_for(limit))?;
        Some(CameraDeath { victim: grant.victim, request: grant.request, clip })
    }
}

pub(crate) fn reset(
    mut relay: ResMut<Relay>,
    mut incoming: ResMut<ReceivedCamera>,
    mut requests: ResMut<Events<CaptureRequest>>,
    mut submissions: ResMut<Events<CaptureSubmission>>,
) {
    *relay = Relay::default();
    incoming.0 = None;
    requests.clear();
    submissions.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_grant_is_bound_to_the_killer_victim_and_time() {
        let mut relay = Relay::default();
        let request = relay.request(200, 1, 15.0, false).unwrap();
        let upload = |killer| CaptureSubmission {
            killer, number: request.number, clip: Some(CameraClip { native_dither: None,
                duration_ms: 5000,
                frames: [0, 4950].map(|milliseconds| CameraFrame {
                    milliseconds, webp: b"RIFF\0\0\0\0WEBPVP8L".to_vec().into(), sight: CameraSight::default(),
                }).into(),
                sounds: Vec::new(),
                ambience: Vec::new(),
            }),
        };
        assert!(relay.receive(upload(0), 15.2).is_none());
        let clip = relay.receive(upload(200), 15.2).unwrap();
        assert_eq!(clip.victim, 1);
        assert_eq!(clip.request.death, 15.0);
        assert!(relay.receive(upload(200), 15.3).is_none());

        let late = relay.request(200, 1, 15.4, false).unwrap();
        assert!(relay.receive(CaptureSubmission { number: late.number, ..upload(200) }, 28.0).is_none());
    }
}
