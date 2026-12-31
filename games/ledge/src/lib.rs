//! LEDGE: late again, and the roofs are the only way to work. First person, one to eight players.
//!
//! [`way`] lays the roofs from a seed, [`runner`] runs on them, [`race`] is what the host keeps.
//! [`round`] ties them to the room; [`scene`], [`board`] and [`heard`] show and sound them.

pub mod board;
pub mod heard;
pub mod hours;
pub mod pages;
pub mod race;
pub mod round;
pub mod runner;
pub mod scene;
pub mod way;

use bevy::{input::gamepad::GamepadButton as G, prelude::*};
use oz_arcade::{
    app::{self, GameSet, playing},
    game::{Deed, Game},
    options::{slide, switch},
};
use oz_input::bind::Bind;

pub static GAME: Game = Game {
    title: "LEDGE",
    id: "ledge",
    tagline: "LATE AGAIN. ONE ROBOT, ONE BRIEFCASE, AND NOT ONE BUS",
    port: 27_672,
    version: 1,
    endless: false,
    most: 8,
    accent: Vec3::new(1.0, 0.76, 0.25),
    common: &oz_arcade::controls::COMMON,
    pointer: false,
    deeds: &[
        Deed { id: "jump", title: "JUMP", about: "TAP: A HOP. HOLD: A LEAP. IN THE LAST METRE AND A HALF OF A ROOF IT IS A LAST STEP", keys: [Some(Bind::Key(KeyCode::Space)), Some(Bind::Mouse(MouseButton::Left))], pad: Some(G::South) },
        Deed { id: "slide", title: "SLIDE", about: "UNDER A GIRDER. HELD WHILE YOU LAND FROM HIGH UP, YOU ROLL AND KEEP YOUR SPEED", keys: [Some(Bind::Key(KeyCode::ShiftLeft)), Some(Bind::Mouse(MouseButton::Right))], pad: Some(G::East) },
        Deed { id: "back", title: "BACK TO THE ROOF", about: "GIVE UP THIS JUMP AND STAND ON THE LAST ROOF AGAIN", keys: [Some(Bind::Key(KeyCode::KeyR)), None], pad: Some(G::North) },
    ],
    options: &[
        switch("himself", 0, "HE RUNS BY HIMSELF", false, "HE RUNS AND FINDS THE WAY. YOU HOP, LEAP AND SLIDE, AND LEAN TO CHOOSE A SIDE"),
        switch("paper", 0, "GOLD PAPER", true, "MARKS THE NEXT ROOF"),
        slide("lean", 4, "LEANING", (0.0, 2.0, 0.25), 1.0, "HOW FAR THE VIEW LEANS INTO TURNS"),
    ],
    songs: heard::SONGS,
    sounds: heard::SOUNDS,
    hums: heard::HUMS,
    clicks: [heard::S::MOVE as usize, heard::S::ACCEPT as usize, heard::S::BACK as usize, heard::S::DENY as usize],
    colors: &[Vec3::new(0.25, 0.45, 0.95), Vec3::new(0.95, 0.3, 0.22), Vec3::new(0.3, 0.85, 0.4), Vec3::new(1.0, 0.8, 0.25), Vec3::new(0.75, 0.4, 0.95), Vec3::new(0.25, 0.85, 0.85), Vec3::new(1.0, 0.5, 0.7), Vec3::new(0.85, 0.85, 0.9)],
    setup: pages::setup,
    own: |_| Vec::new(),
    brief: pages::brief,
    page: pages::page,
    extras: &[],
    board: |_| Vec::new(),
    act: pages::act,
    pack: pages::pack,
    unpack: pages::unpack,
};

pub fn run() {
    app::run(&GAME, |app| {
        app.init_resource::<race::Plan>()
            .init_resource::<round::Round>()
            .init_resource::<scene::Scene>()
            .add_systems(Update, (round::run.run_if(playing), scene::draw, board::show, heard::play).chain().in_set(GameSet));
        let mut words = oz_arcade::script::Words::default();
        // `bot`: it plays by itself. `level 7`, `mode 2`: what is played.
        words.0.push(("bot", |w, _| w.resource_mut::<round::Round>().bot = Some(runner::Bot::new(4))));
        words.0.push(("level", |w, n| w.resource_mut::<race::Plan>().level = n.first().map_or(0, |k| *k as u8)));
        words.0.push(("mode", |w, n| w.resource_mut::<race::Plan>().mode = [race::Mode::Race, race::Mode::Together, race::Mode::Overtime][n.first().map_or(0, |k| *k as usize % 3)]));
        app.insert_resource(words);
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_sounds_right() {
        oz_arcade::speaker::check(&super::GAME);
    }
}
