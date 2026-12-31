//! Films a game from a script (see [`crate::script`]): `film name` writes every frame from then on
//! to `name.rgb` and everything heard to `name.txt`, `cut` ends it, `caption WORDS` puts words over
//! the picture. Frames are as many pixels as the window, three bytes each, thirty a second; a pipe
//! of that name works too, so a film need not fit on the disk before it is made small.

use crate::{app::GameSet, hud::{At, Hud}};
use bevy::{prelude::*, render::view::screenshot::{Screenshot, ScreenshotCaptured}};
use std::{fs::File, io::Write, path::Path, sync::{Arc, Mutex}};

/// Seconds a caption takes to land.
const LANDS: f32 = 0.16;

struct Reel {
    frames: Arc<Mutex<File>>,
    heard: File,
}

/// What is being filmed, and the words over it.
#[derive(Resource, Default)]
pub struct Film {
    reel: Option<Reel>,
    caption: String,
    size: f32,
    age: f32,
}

impl Film {
    pub fn rolling(&self) -> bool {
        self.reel.is_some()
    }
    /// Starts a film in this folder.
    pub fn roll(&mut self, dir: &Path, name: &str) {
        let open = |end: &str| File::options().write(true).create(true).truncate(false).open(dir.join(format!("{name}.{end}"))).map_err(|e| error!("{name}.{end}: {e}")).ok();
        self.reel = open("rgb").zip(open("txt")).map(|(f, heard)| Reel { frames: Arc::new(Mutex::new(f)), heard });
    }
    pub fn cut(&mut self) {
        self.reel = None;
    }
    /// Words over the picture from now on; none takes them away.
    pub fn say(&mut self, words: String, size: f32) {
        (self.caption, self.size, self.age) = (words, size, 0.0);
    }
    /// A line on what is heard in this frame.
    pub(crate) fn heard(&mut self, line: std::fmt::Arguments) {
        if let Some(r) = &mut self.reel {
            let _ = writeln!(r.heard, "{line}");
        }
    }
    /// Takes a picture of the frame that is being made.
    pub(crate) fn frame(&mut self, commands: &mut Commands) {
        let Some(r) = &mut self.reel else { return };
        let _ = writeln!(r.heard, "frame");
        let frames = r.frames.clone();
        commands.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
            if let Ok(picture) = shot.image.clone().try_into_dynamic() && let Ok(mut file) = frames.lock() {
                let _ = file.write_all(picture.to_rgb8().as_raw());
            }
        });
    }
}

fn captions(mut film: ResMut<Film>, mut hud: ResMut<Hud>, time: Res<Time<Real>>) {
    film.age += time.delta_secs();
    if film.caption.is_empty() {
        return;
    }
    // It comes at the viewer, then hardly moves.
    let k = (1.0 - film.age / LANDS).max(0.0);
    let size = film.size * (1.0 + k * k * 1.4 + film.age * 0.02);
    let lines: Vec<&str> = film.caption.split('/').map(str::trim).collect();
    for (i, words) in lines.iter().enumerate() {
        let y = (i as f32 - (lines.len() - 1) as f32 * 0.5) * film.size * 1.15;
        hud.write(At::Middle, Vec2::new(0.0, y + 4.0), size, Vec3::ZERO, 1.0 - k, *words, true);
        hud.write(At::Middle, Vec2::new(0.0, y), size, Vec3::ONE, 1.0 - k, *words, true);
    }
}

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Film>().add_systems(Update, captions.after(GameSet));
}
