//! What every game begins with: the one window of Opnix Zone, its loading screen, and the engine's
//! own drawing. Leave with `oz_shell::Leave`, never with `AppExit`.

use crate::{art::ArtPlugin, capture::{CapturePlugin, window_size}, eye::EyePlugin, frugal, lod::LodPlugin, retro::RetroPlugin, surfaces::SurfacesPlugin, warmup::WarmupPlugin};
use bevy::{
    log::{BoxedLayer, LogPlugin},
    prelude::*,
    render::settings::WgpuSettings,
    window::PresentMode,
};
use oz_shell::{Shared, ShellPlugin, frame};

pub use oz_shell::frame::mode as window_mode;

/// Bevy with the engine's own drawing on top of it, and a window: the shelf's, when it was picked there. Add one of
/// [`crate::present::PresentPlugin`] and [`crate::present::PresentOverPlugin`] to it, and
/// `oz_input`'s `InputPlugin`.
pub struct EnginePlugin {
    /// What the window is called when the game is started by itself.
    pub title: String,
    /// Waits for the screen, so that no picture is torn.
    pub vsync: bool,
    pub fullscreen: bool,
    /// No window is opened and nothing is drawn: to measure or to test what else there is.
    pub unseen: bool,
    /// Where else what is logged should go.
    pub log: fn(&mut App) -> Option<BoxedLayer>,
}

impl EnginePlugin {
    /// With the window as the player likes it in every game.
    pub fn new(title: impl Into<String>) -> Self {
        let shared = Shared::load();
        Self { title: title.into(), vsync: shared.vsync, fullscreen: shared.fullscreen, unseen: false, log: |_| None }
    }

    fn window(&self) -> Window {
        Window {
            resolution: window_size().into(),
            present_mode: present_mode(self.vsync),
            mode: window_mode(self.fullscreen),
            ..frame::window(&self.title)
        }
    }
}

pub fn present_mode(vsync: bool) -> PresentMode {
    if vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync }
}

fn log_layer(app: &mut App) -> Option<BoxedLayer> {
    let layer = app.world().get_resource::<GameLog>()?.0;
    layer(app)
}

#[derive(Resource)]
struct GameLog(fn(&mut App) -> Option<BoxedLayer>);

impl Plugin for EnginePlugin {
    fn build(&self, app: &mut App) {
        let mut plugins = frame::plugins(self.window(), LogPlugin { custom_layer: log_layer, ..default() }).set(ImagePlugin::default_nearest()).set(frugal::meshes());
        if self.unseen {
            plugins = plugins.disable::<bevy::winit::WinitPlugin>().set(bevy::render::RenderPlugin { render_creation: WgpuSettings { backends: None, ..default() }.into(), ..default() });
        }
        app.insert_resource(GameLog(self.log)).add_plugins((
            plugins,
            ShellPlugin,
            ArtPlugin,
            SurfacesPlugin,
            RetroPlugin,
            WarmupPlugin,
            LodPlugin,
            EyePlugin,
            CapturePlugin,
        ));
    }
}
