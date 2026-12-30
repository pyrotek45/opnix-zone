//! Tries out whether two computers find each other, the way every game does it, without a game:
//!
//! ```text
//! cargo run -p oz_net --example meet              opens a room and says its code
//! cargo run -p oz_net --example meet -- K7Q4MZ    joins it from somewhere else
//! ```

use oz_net::{
    ClientEvent, HostEvent,
    meet::{Attempt, Lobby},
    rendezvous::Boards,
};
use std::time::{Duration, Instant};

const PORT: u16 = 27_650;
const FRAME: Duration = Duration::from_millis(16);
const PATIENCE: Duration = Duration::from_secs(90);

fn main() -> std::io::Result<()> {
    match std::env::args().nth(1) {
        Some(code) => join(&code),
        None => host(),
    }
}

fn host() -> std::io::Result<()> {
    let mut lobby: Lobby<String, String> = Lobby::open(PORT, Some(Boards::chosen()))?;
    println!("Room {}", lobby.code().unwrap_or_default());
    loop {
        for event in lobby.poll() {
            match event {
                HostEvent::Connected(id) => println!("{id} came in"),
                HostEvent::Message(id, text) => println!("{id} says {text}"),
                HostEvent::Disconnected(id) => println!("{id} left"),
            }
        }
        std::thread::sleep(FRAME);
    }
}

fn join(code: &str) -> std::io::Result<()> {
    let began = Instant::now();
    let mut attempt: Attempt<String, String> = Attempt::join(code, Boards::chosen())?;
    while began.elapsed() < PATIENCE {
        for event in attempt.poll() {
            if let ClientEvent::Disconnected = event {
                println!("Lost again");
            }
        }
        if attempt.progress() == oz_net::meet::Progress::Connected {
            println!("CONNECTED after {:.1} s", began.elapsed().as_secs_f32());
            return Ok(());
        }
        std::thread::sleep(FRAME);
    }
    println!("NOT CONNECTED: {:?}", attempt.progress());
    std::process::exit(1)
}
