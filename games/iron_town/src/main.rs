//! Iron Town client. Launch shortcuts are described in `oz_client::launch`.

// Release builds on Windows open no console window behind the game.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use bevy::prelude::*;
use iron_town::IronTownPlugin;
use oz_client::{ClientPlugin, launch::launch_from_args, menu::LobbyFirstMenu, theater::{Theater, TheaterPlugin}};
use oz_sim::prelude::*;
use std::{io, path::Path};

fn main() {
    if let Some(path) = std::env::args_os().skip_while(|arg| arg != "--replay-info").nth(1) {
        if let Err(error) = replay_info(Path::new(&path)) {
            eprintln!("Could not read replay ({error})");
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().any(|arg| arg == "--server-capture") {
        iron_town::server::run(|app, runner, width| {
            let resolution = UVec2::new(width, width * 9 / 16);
            app.insert_resource(oz_client::ServerCapture(resolution))
                .add_plugins((runner, ClientPlugin { title: "IRON TOWN SERVER".into() }));
            println!("Recording bot cameras at {}x{}", resolution.x, resolution.y);
        });
        return;
    }
    let mut app = App::new();
    if let Some(path) = std::env::args_os().skip_while(|arg| arg != "--theater").nth(1) {
        match Theater::open(Path::new(&path)) {
            Ok(theater) => { app.insert_resource(theater); }
            Err(error) => {
                eprintln!("Could not open replay ({error})");
                std::process::exit(1);
            }
        }
    } else {
        if let Some(archive) = oz_sim::replay::archive::ArchiveCapture::from_args() {
            app.insert_resource(archive);
        }
        app.add_systems(Startup, launch_from_args);
    }
    app.insert_resource(LobbyFirstMenu)
        .add_plugins((ClientPlugin { title: "IRON TOWN".into() }, SimPlugin, IronTownPlugin, oz_client::zombies_hud::HordeHudPlugin))
        .add_plugins(TheaterPlugin)
        .run();
}

fn replay_info(path: &Path) -> io::Result<()> {
    use oz_sim::replay::archive::{ArchiveReader, Packet};
    let mut replay = ArchiveReader::open(path)?;
    let mut latest = replay.header.started_at;
    let mut frames = 0;
    let mut events = 0;
    while let Some(packet) = replay.next_packet()? {
        match packet {
            Packet::Frame(frame) | Packet::Scene(oz_sim::replay::archive::SceneFrame { frame, .. }) => {
                frames += 1;
                latest = latest.max(frame.time);
            }
            Packet::Events(batch) => events += batch.len(),
            Packet::End(phase) => {
                let duration = latest - replay.header.started_at;
                let map = replay.header.rules.recipe.layout.title();
                println!("{map} | {duration:.1} s | {frames} state frames | {events} events | {phase:?}");
            }
        }
    }
    Ok(())
}
