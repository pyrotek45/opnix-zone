//! Keeps the game smooth on big screens and small graphics cards: when frames come too slowly the
//! world is drawn with fewer pixels (the HUD stays sharp), and with more again once there is time
//! for them. How that is decided is in [`oz_engine::pace`].

use crate::{settings::Settings, view::WorldCamera};
use bevy::{
    prelude::*,
    window::{Monitor, PrimaryWindow},
};
pub use oz_engine::pace::Pace;
use oz_engine::pace::goal;
use oz_sim::prelude::*;

pub struct PacePlugin;

impl Plugin for PacePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pace>().add_systems(Update, keep_pace.run_if(in_state(MatchPhase::Active)));
    }
}

fn keep_pace(time: Res<Time<Real>>, settings: Res<Settings>, state: Option<Res<MatchState>>, windows: Query<&Window, With<PrimaryWindow>>, monitors: Query<&Monitor>, cameras: Query<(), With<WorldCamera>>, mut pace: ResMut<Pace>) {
    let Ok(window) = windows.single() else { return };
    // Retro pixels are a look, not a speed.
    if !settings.auto_resolution || settings.pixel_size > 1 {
        if pace.share != 1.0 {
            *pace = Pace::default();
        }
        return;
    }
    let pixels = (window.physical_width() * window.physical_height()) as f32 * settings.render_scale * settings.render_scale;
    pace.fit(pixels);
    if cameras.is_empty() || !window.focused || state.is_none_or(|s| s.paused) {
        pace.rest();
        return;
    }
    let was = pace.share;
    pace.frame(time.delta_secs(), goal(&monitors));
    if pace.share != was {
        debug!("world drawn at {:.0}% ({:.1} million pixels)", pace.share * 100.0, pixels * pace.share * pace.share / 1e6);
    }
}
