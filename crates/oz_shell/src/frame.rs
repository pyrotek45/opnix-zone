//! The one window, and what is in it now.

use crate::{Shared, draw::DrawPlugin};
use bevy::{
    app::PluginGroupBuilder,
    log::LogPlugin,
    prelude::*,
    render::RenderPlugin,
    window::{PresentMode, WindowMode},
};
use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicU32, Ordering},
};

const TITLE: &str = "Opnix Zone";

/// Somewhere the window can show: the shelf or a game.
#[derive(Clone, Copy)]
pub struct Place {
    /// For [`note`]; empty for the shelf.
    pub id: &'static str,
    pub title: &'static str,
    /// On the loading screen (sRGB).
    pub accent: [f32; 3],
    /// Builds its app and runs it.
    pub run: fn(),
}

static HOME: OnceLock<Place> = OnceLock::new();
static HERE: Mutex<Option<Place>> = Mutex::new(None);
static MOVES: AtomicU32 = AtomicU32::new(0);

/// The shelf says that games can come back to it.
pub fn open_at(home: Place) {
    let home = *HOME.get_or_init(|| home);
    go(home);
}

pub(crate) fn home() -> Option<Place> {
    HOME.get().copied()
}

/// Where the window is now, if it is the shelf's window at all.
pub(crate) fn here() -> Option<Place> {
    *HERE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the window was already there before this app.
pub(crate) fn moved() -> bool {
    MOVES.load(Ordering::Relaxed) > 1
}

pub(crate) fn go(place: Place) {
    MOVES.fetch_add(1, Ordering::Relaxed);
    *HERE.lock().unwrap_or_else(|e| e.into_inner()) = Some(place);
    note(place.id);
}

/// Whether there is a shelf to go back to.
pub fn launched() -> bool {
    home().is_some()
}

/// The last entry of a game's main menu: where leaving the game leads.
pub fn quit_label() -> &'static str {
    label(launched())
}

fn label(launched: bool) -> &'static str {
    if launched { "BACK TO ALL GAMES" } else { "QUIT" }
}

/// Set for the program with the window: a file that holds the game being played, so whoever
/// started it can tell what stopped.
pub const NOTE: &str = "OPNIX_ZONE_NOTE";

fn note(id: &str) {
    if let Some(path) = std::env::var_os(NOTE) {
        let _ = std::fs::write(path, id);
    }
}

/// A Windows program without a console of its own prints nowhere, not even when started from
/// one. Before anything is printed this borrows the caller's, if there is one.
pub fn console() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn AttachConsole(process: u32) -> i32;
        }
        const PARENT: u32 = u32::MAX;
        // SAFETY: takes a plain number and touches no memory of ours; without a console it fails
        // and changes nothing.
        unsafe { AttachConsole(PARENT) };
    }
}

pub fn mode(fullscreen: bool) -> WindowMode {
    if fullscreen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed }
}

/// The window a game asks for. With a shelf it is the one that is already there, under its one
/// name; `title` is for a game started by itself.
pub fn window(title: &str) -> Window {
    let shared = Shared::load();
    let title = if launched() { TITLE } else { title };
    Window {
        title: title.into(),
        name: Some(title.to_ascii_lowercase().replace(' ', "-")),
        resolution: (1280, 720).into(),
        mode: mode(shared.fullscreen),
        present_mode: if shared.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync },
        // No frames wait in line to be shown: what the hand does is on the screen one frame sooner.
        desired_maximum_frame_latency: std::num::NonZero::new(1),
        ..default()
    }
}

/// Bevy's plugins with this window. The log can only be set up once, by whichever is first.
pub fn plugins(window: Window, log: LogPlugin) -> PluginGroupBuilder {
    static LOGGED: OnceLock<()> = OnceLock::new();
    #[cfg(feature = "profile")]
    let log = crate::profile::listen(log);
    // (With OpenGL there is a line in every frame on a guess that does no harm.)
    let log = LogPlugin { filter: format!("{},wgpu_hal::gles=off", log.filter), ..log };
    let plugins = DefaultPlugins.build().set(WindowPlugin { primary_window: Some(window), ..default() });
    let plugins = plugins.add_before::<RenderPlugin>(DrawPlugin).disable::<RenderPlugin>();
    #[cfg(feature = "profile")]
    let plugins = plugins.add(bevy::render::diagnostic::RenderDiagnosticsPlugin);
    if LOGGED.set(()).is_ok() { plugins.set(log) } else { plugins.disable::<LogPlugin>() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn leaving_is_called_what_it_does() {
        assert_eq!(super::label(false), "QUIT");
        assert_ne!(super::label(true), "QUIT");
    }
}
