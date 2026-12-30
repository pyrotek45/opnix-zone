//! Films made by a script: `roll name` keeps every frame from here on and `cut` ends it. The
//! frames go to `name.rgb`, one after the other without a header (which may be a pipe that an
//! encoder reads), and what the [`Speaker`] played goes to `name.wav`, frame for frame, however
//! long each frame took to draw. Music is left out: it would jump at every cut.

use crate::{
    easel::Easel,
    game::game,
    save::Settings,
    song::{RATE, wav},
    speaker::{Speaker, sounding},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use std::{
    collections::BTreeMap,
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc::{Sender, channel},
    thread::JoinHandle,
};

/// Frames in a second of film.
pub const FRAMES: u32 = 30;
/// How much of a sound reaches the ear on its far side.
const FAR_EAR: f32 = 0.35;

struct Heard {
    frame: u32,
    sound: usize,
    pitch: f32,
    left: f32,
    right: f32,
}

/// What is being filmed.
#[derive(Resource)]
pub struct Film {
    path: PathBuf,
    frame: u32,
    send: Sender<(u32, Vec<u8>)>,
    writer: JoinHandle<()>,
    heard: Vec<Heard>,
    /// Loudness and pitch of each endless sound, frame by frame.
    hums: Vec<Vec<(f32, f32)>>,
}

impl Film {
    pub fn roll(dir: &Path, name: &str) -> Self {
        let path = dir.join(name);
        let (send, get) = channel::<(u32, Vec<u8>)>();
        let to = path.with_extension("rgb");
        // (Pictures come back from the graphics card a little later, and not always in order.)
        let writer = std::thread::spawn(move || {
            let mut file = match std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&to) {
                Ok(f) => f,
                Err(e) => return error!("{}: {e}", to.display()),
            };
            let (mut early, mut next) = (BTreeMap::new(), 0);
            for (n, bytes) in get {
                early.insert(n, bytes);
                while let Some(bytes) = early.remove(&next) {
                    if let Err(e) = file.write_all(&bytes) {
                        return error!("{}: {e}", to.display());
                    }
                    next += 1;
                }
            }
        });
        Self { path, frame: 0, send, writer, heard: Vec::new(), hums: Vec::new() }
    }

    /// One more frame.
    pub fn shoot(&mut self, commands: &mut Commands) {
        let (n, send) = (self.frame, self.send.clone());
        self.frame += 1;
        commands.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
            if let Ok(picture) = shot.image.clone().try_into_dynamic() {
                let _ = send.send((n, picture.to_rgb8().into_raw()));
            }
        });
    }

    /// Writes what was heard. The frames are all there when the thread this gives back is done.
    pub fn cut(self) -> JoinHandle<()> {
        let Film { path, frame, send, writer, heard, hums } = self;
        drop(send);
        let sound = mix(frame, &heard, &hums);
        let path = path.with_extension("wav");
        if let Err(e) = std::fs::write(&path, wav(&sound, 2)) {
            error!("{}: {e}", path.display());
        }
        writer
    }
}

/// Everything in its place, in two channels.
fn mix(frames: u32, heard: &[Heard], hums: &[Vec<(f32, f32)>]) -> Vec<f32> {
    let step = RATE as usize / FRAMES as usize;
    let long = frames as usize * step;
    let mut out = vec![0.0f32; long * 2];
    let mut bank: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
    for h in heard {
        let Some(noise) = game().sounds.get(h.sound) else { continue };
        let clip = bank.entry(h.sound).or_insert_with(|| sounding(noise, false).0);
        let start = h.frame as usize * step;
        for i in 0..long.saturating_sub(start) {
            let (n, part) = split(i as f64 * h.pitch as f64);
            let Some([l0, r0, l1, r1]) = clip.get(n * 2..n * 2 + 4) else { break };
            out[(start + i) * 2] += (l0 + (l1 - l0) * part) * h.left;
            out[(start + i) * 2 + 1] += (r0 + (r1 - r0) * part) * h.right;
        }
    }
    for (n, noise) in game().hums.iter().enumerate() {
        let loop_ = sounding(noise, true).0;
        let (mut at, mut loud) = (0.0f64, 0.0f32);
        for i in 0..long {
            let (want, pitch) = hums.get(i / step).and_then(|f| f.get(n)).copied().unwrap_or((0.0, 1.0));
            loud += (want - loud) * 8.0 / RATE as f32;
            let v = loop_[at as usize % loop_.len()] * loud;
            at += pitch as f64;
            out[i * 2] += v;
            out[i * 2 + 1] += v;
        }
    }
    // Loud moments bend instead of breaking.
    out.iter_mut().for_each(|v| *v = v.tanh());
    out
}

fn split(at: f64) -> (usize, f32) {
    (at as usize, at.fract() as f32)
}

/// Writes down what the [`Speaker`] is about to play.
pub fn listen(film: Option<ResMut<Film>>, speaker: Res<Speaker>, easel: Res<Easel>, settings: Res<Settings>) {
    let Some(mut film) = film else { return };
    let frame = film.frame.saturating_sub(1);
    let (sound, ambience) = (settings.get("sound"), settings.get("ambience"));
    for ask in speaker.asked() {
        let volume = ask.volume_from(easel.eye.translation, speaker.carry) * sound;
        if volume < 0.01 {
            continue;
        }
        let side = ask.at.map_or(0.0, |p| (p - easel.eye.translation).normalize_or_zero().dot(*easel.eye.right()));
        let ear = |s: f32| volume * (1.0 - (1.0 - FAR_EAR) * s.max(0.0));
        film.heard.push(Heard { frame, sound: ask.sound, pitch: ask.pitch.clamp(0.3, 3.0), left: ear(side), right: ear(-side) });
    }
    let hums = speaker.humming().iter().map(|(v, p)| (v * ambience, p.clamp(0.3, 3.0))).collect();
    film.hums.push(hums);
}
