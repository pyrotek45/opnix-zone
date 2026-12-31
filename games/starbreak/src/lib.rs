//! STARBREAK: ten skies between you and the star. A ship from behind, one to four pilots.
//!
//! [`book`] lists what there is, [`battle`] is what the host keeps, [`pilot`] flies one ship.
//! [`round`] ties them to the room; [`skies`], [`models`], [`scene`], [`board`] and [`heard`]
//! show and sound them.

pub mod battle;
pub mod board;
pub mod book;
pub mod heard;
pub mod models;
pub mod pages;
pub mod pilot;
pub mod round;
pub mod scene;
pub mod skies;

use bevy::{input::gamepad::GamepadButton as G, prelude::*};
use oz_arcade::{
    app::{self, GameSet, playing},
    game::{Deed, Game},
    options::{slide, switch},
    shell::{Act, Page},
};
use oz_input::bind::Bind;

pub static GAME: Game = Game {
    title: "STARBREAK",
    id: "starbreak",
    tagline: "TEN SKIES BETWEEN YOU AND THE STAR. BRING FRIENDS",
    port: 27_673,
    version: 1,
    endless: false,
    most: 4,
    accent: Vec3::new(0.35, 0.85, 1.0),
    common: &oz_arcade::controls::COMMON,
    pointer: false,
    deeds: &[
        Deed { id: "fire", title: "FIRE", about: "HOLD IT. SHOTS GO WHERE THE SIGHT IS", keys: [Some(Bind::Mouse(MouseButton::Left)), Some(Bind::Key(KeyCode::KeyJ))], pad: Some(G::RightTrigger2) },
        Deed { id: "roll", title: "ROLL", about: "NOTHING TOUCHES YOU WHILE IT LASTS. TO THE SIDE YOU ARE GOING", keys: [Some(Bind::Key(KeyCode::Space)), Some(Bind::Mouse(MouseButton::Right))], pad: Some(G::South) },
        Deed { id: "pulse", title: "PULSE", about: "CLEARS THE SKY OF BOLTS AND HURTS ALL THAT IS NEAR. THIRTY NEAR MISSES FILL ONE", keys: [Some(Bind::Key(KeyCode::KeyE)), Some(Bind::Mouse(MouseButton::Middle))], pad: Some(G::West) },
        Deed { id: "swap", title: "NARROW OR WIDE", about: "ONE THIN STREAM FOR WHAT IS BIG, A FAN FOR SWARMS", keys: [Some(Bind::Key(KeyCode::ShiftLeft)), Some(Bind::Key(KeyCode::KeyQ))], pad: Some(G::LeftTrigger2) },
    ],
    options: &[
        switch("auto", 0, "FIRES BY ITSELF", false, "THE GUNS FIRE ALWAYS; THE BUTTON HOLDS THEM"),
        switch("chase", 0, "SHIP FOLLOWS THE SIGHT", false, "THE SHIP FLIES WHERE YOU AIM: ONE HAND IS ENOUGH"),
        switch("rings", 0, "WARNING RINGS", true, "MARKS WHERE A BOLT WILL PASS CLOSE TO YOU"),
        slide("back", 0, "HOW FAR BEHIND", (7.0, 16.0, 1.0), 10.0, "HOW FAR BEHIND THE SHIP YOU LOOK FROM"),
    ],
    songs: heard::SONGS,
    sounds: heard::SOUNDS,
    hums: heard::HUMS,
    clicks: [heard::S::MOVE as usize, heard::S::ACCEPT as usize, heard::S::BACK as usize, heard::S::DENY as usize],
    colors: &[Vec3::new(0.25, 0.75, 1.0), Vec3::new(1.0, 0.62, 0.15), Vec3::new(0.35, 0.95, 0.45), Vec3::new(0.8, 0.45, 1.0), Vec3::new(1.0, 0.9, 0.35), Vec3::new(0.9, 0.92, 1.0), Vec3::new(0.2, 0.9, 0.8), Vec3::new(1.0, 0.55, 0.8)],
    setup: pages::setup,
    own: pages::own,
    brief: pages::brief,
    page: pages::page,
    extras: &[("THE HANGAR", Act::Go(Page::Game(pages::HANGAR))), ("WHO COMES", Act::Go(Page::Game(pages::BOOK)))],
    board: |_| Vec::new(),
    act: pages::act,
    pack: pages::pack,
    unpack: pages::unpack,
};

pub fn run() {
    app::run(&GAME, |app| {
        app.insert_resource(battle::Plan { hard: 1, ..default() })
            .init_resource::<round::Round>()
            .init_resource::<scene::Scene>()
            .add_systems(Update, (round::run.run_if(playing), scene::draw, board::show, heard::play).chain().in_set(GameSet));
        let mut words = oz_arcade::script::Words::default();
        // `bot`: it plays by itself. `level 3`, `mode 1`, `hard 2`: what is played. `ship 2`: in what.
        words.0.push(("bot", |w, _| w.resource_mut::<round::Round>().bot = Some(pilot::Bot::new(4))));
        words.0.push(("level", |w, n| w.resource_mut::<battle::Plan>().sky = n.first().map_or(0, |k| *k as u8 % 10)));
        words.0.push(("hard", |w, n| w.resource_mut::<battle::Plan>().hard = n.first().map_or(1, |k| *k as u8 % 3)));
        words.0.push(("mode", |w, n| w.resource_mut::<battle::Plan>().mode = [battle::Mode::Way, battle::Mode::Bosses, battle::Mode::Endless][n.first().map_or(0, |k| *k as usize % 3)]));
        words.0.push(("ship", |w, n| {
            let mut p = w.resource_mut::<oz_arcade::save::Profile>();
            p.set("bosses", 10);
            p.set("ship", n.first().map_or(0, |k| *k as i64));
        }));
        // `boss 4`: that one, now. `pod`: shot down.
        words.0.push(("boss", |w, n| w.resource_mut::<round::Round>().battle.call(n.first().map_or(0, |k| *k as u8 % 10))));
        words.0.push(("fits", |w, _| {
            let mut r = w.resource_mut::<round::Round>();
            for f in book::Fit::ALL {
                r.me.put_on(f);
            }
        }));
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
