//! Gapworks: build a contraption on a workbench, wire it up yourself, drive it over the gap.
// `Interaction`: Bevy means to replace it in a later version. It works as ever in this one.
#![allow(dead_code, deprecated)]

mod art;
mod bench;
mod controls;
mod drive;
mod font;
mod fx;
mod game;
mod hud;
mod lobby;
mod maker;
#[cfg(test)]
mod monkey;
mod maker_view;
mod net;
mod panels;
mod pieces;
mod play;
mod save;
mod scene;
mod scenery;
mod shapes;
pub mod shelf;
mod shots;
#[cfg(feature = "audio")]
mod sound;
mod table;
mod tags;
mod textures;
mod tunes;
mod tutor;
mod ui;

use bevy::prelude::*;

/// Runs the game until it is left.
pub fn run() {
    App::new()
        .add_plugins((oz_shell::frame::plugins(oz_shell::window("Gapworks"), default()), oz_shell::ShellPlugin))
        .add_plugins((scene::plugin, shots::plugin, drive::plugin, fx::plugin, oz_engine::swift::SwiftPlugin, oz_engine::small::SmallPlugin, oz_engine::frugal::FrugalPlugin, #[cfg(feature = "audio")] sound::plugin))
        .run();
}
