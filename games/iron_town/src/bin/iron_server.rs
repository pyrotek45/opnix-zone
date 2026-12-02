//! Dedicated Iron Town server with the simulation-only runner.

use bevy::{log::LogPlugin, prelude::*, state::app::StatesPlugin};

fn main() {
    iron_town::server::run(|app, runner, _| {
        app.add_plugins((MinimalPlugins.set(runner), LogPlugin::default(), StatesPlugin));
    });
}
