//! REFLEX: eighteen keepers took the lamps, and you have a mirror. First person, one to four
//! players.
//!
//! The rules are plain structs that know nothing of a window: [`plays`] reads the keepers'
//! [`book`], [`shards`] says where everything that flies is, [`hall`] is what the host runs and
//! [`warden`] what every player runs for themselves. [`round`] ties them to the room; [`scene`],
//! [`board`] and [`heard`] show and sound them.

pub mod board;
pub mod book;
pub mod hall;
pub mod heard;
pub mod keepers;
pub mod pages;
pub mod panes;
pub mod plays;
pub mod round;
pub mod scene;
pub mod shards;
pub mod warden;

use bevy::{input::gamepad::GamepadButton as G, prelude::*};
use oz_arcade::{
    app::{self, GameSet, playing},
    game::{Deed, Game},
    options::{Opt, Shape, slide, switch},
    shell::{Act, Page},
};
use oz_input::bind::Bind;

pub static GAME: Game = Game {
    title: "REFLEX",
    id: "reflex",
    tagline: "EIGHTEEN KEEPERS TOOK THE LAMPS. YOU HAVE A MIRROR",
    port: 27_671,
    version: 1,
    endless: false,
    most: 4,
    accent: Vec3::new(1.0, 0.66, 0.2),
    common: &oz_arcade::controls::COMMON,
    pointer: false,
    deeds: &[
        Deed { id: "ward", title: "WARD AND PARRY", about: "TAP JUST AS A SHARD ARRIVES: IT GOES BACK, GOLD OR RED. HOLD: GOLD BOUNCES OFF, RED DOES NOT", keys: [Some(Bind::Mouse(MouseButton::Left)), Some(Bind::Key(KeyCode::KeyJ))], pad: Some(G::RightTrigger2) },
        Deed { id: "dash", title: "DASH", about: "NOTHING HURTS DURING ONE, AND IT CUTS WEBS", keys: [Some(Bind::Key(KeyCode::ShiftLeft)), Some(Bind::Key(KeyCode::KeyK))], pad: Some(G::East) },
        Deed { id: "flare", title: "FLARE", about: "FILLED BY WHAT YOU SEND BACK: EVERYTHING NEAR YOU GOES BACK AT ONCE", keys: [Some(Bind::Mouse(MouseButton::Right)), Some(Bind::Key(KeyCode::KeyE))], pad: Some(G::LeftTrigger2) },
        Deed { id: "jump", title: "JUMP", about: "OVER WHAT COMES LOW ALONG THE FLOOR", keys: [Some(Bind::Key(KeyCode::Space)), None], pad: Some(G::South) },
    ],
    options: &[
        switch("threats", 0, "WARN OF WHAT COMES FROM BEHIND", true, "MARKS AROUND THE MIDDLE POINT TO SHARDS YOU DO NOT SEE"),
        switch("numbers", 0, "NUMBERS WHERE YOU HIT", true, "HOW MUCH EACH SHARD YOU SENT BACK HAS DONE"),
        Opt { id: "hand", tab: 0, title: "THE MIRROR IS IN THE", about: "WHICH HAND HOLDS IT", shape: Shape::Pick(&["LEFT HAND", "RIGHT HAND"]), usual: 0.0 },
        slide("ward_glass", 0, "GLASS OF THE WARD", (0.0, 2.0, 0.25), 1.0, "HOW MUCH OF IT YOU SEE WHILE IT IS UP"),
    ],
    songs: heard::SONGS,
    sounds: heard::SOUNDS,
    hums: heard::HUMS,
    clicks: [heard::S::MOVE as usize, heard::S::ACCEPT as usize, heard::S::BACK as usize, heard::S::DENY as usize],
    colors: &[Vec3::new(0.35, 0.6, 1.0), Vec3::new(1.0, 0.45, 0.25), Vec3::new(0.4, 1.0, 0.5), Vec3::new(1.0, 0.85, 0.3), Vec3::new(0.85, 0.45, 1.0), Vec3::new(0.3, 0.95, 0.95), Vec3::new(1.0, 0.5, 0.75), Vec3::new(0.9, 0.9, 0.95)],
    setup: pages::setup,
    own: |_| Vec::new(),
    brief: pages::brief,
    board: |_| Vec::new(),
    page: pages::page,
    extras: &[("THE KEEPERS", Act::Go(Page::Game(pages::BOOK)))],
    act: pages::act,
    pack: pages::pack,
    unpack: pages::unpack,
};

pub fn run() {
    app::run(&GAME, |app| {
        app.init_resource::<hall::Plan>()
            .init_resource::<round::Round>()
            .init_resource::<scene::Scene>()
            .add_systems(Update, (round::run.run_if(playing), round::after, scene::draw, heard::play).chain().in_set(GameSet));
        let mut words = oz_arcade::script::Words::default();
        // `bot`: it plays by itself. `keeper 7`: practice with that one. `act 2`.
        words.0.push(("bot", |w, _| w.resource_mut::<round::Round>().bot = Some(default())));
        words.0.push(("keeper", |w, n| *w.resource_mut::<hall::Plan>() = hall::Plan { mode: hall::Mode::Practice, keeper: n.first().map_or(0, |k| *k as u8), ..default() }));
        words.0.push(("show", |w, n| w.resource_mut::<scene::Scene>().show = n.first().map(|k| *k as u8)));
        // `hurry`: whatever stands there is as good as beaten.
        words.0.push(("hurry", |w, _| {
            if let Some(h) = &mut w.resource_mut::<round::Round>().host {
                (h.hall.left, h.hall.boss.life) = (0, h.hall.boss.life.min(1.0));
                h.hall.foes.clear();
                h.hall.boss.phase = 3;
            }
        }));
        words.0.push(("act", |w, n| *w.resource_mut::<hall::Plan>() = hall::Plan { act: n.first().map_or(0, |k| *k as u8), ..default() }));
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
