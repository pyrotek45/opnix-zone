//! FAULTLINE: five peoples and what lies under the ground they stand on. Real-time strategy for
//! one to six, against each other, against bots, or all together against what comes out of the
//! fault.
//!
//! **The battle** is exact and runs alike on every machine: [`data`] (all numbers and stories),
//! [`land`] (maps), [`maps`] (those that come with it), [`path`] (finding ways), [`world`] (what
//! happens), [`rules`] (what it is about), [`mind`] (bots), [`plans`] (build orders), [`odds`]
//! (who beats whom) and [`proving`] (battles fought only to see whether it is fair).
//!
//! **The game around it**: [`round`] keeps machines in step, [`table`] is what is chosen before,
//! [`desk`] the player's hands, [`stage`], [`actors`] and [`models`] the picture, [`panel`] what
//! stands around it, [`pages`] the menus, [`heard`] the sound, [`editor`] where maps are made.

pub mod actors;
pub mod advice;
pub mod data;
pub mod desk;
pub mod editor;
mod gale;
pub mod heard;
pub mod land;
pub mod maps;
pub mod mind;
pub mod models;
pub mod oddities;
pub mod odds;
pub mod pages;
pub mod panel;
pub mod path;
pub mod plans;
pub mod proving;
pub mod round;
pub mod rules;
pub mod stage;
mod staging;
mod toll;
pub mod table;
pub mod world;

use bevy::{input::gamepad::GamepadButton as G, prelude::*};
use oz_arcade::{
    app::{self, GameSet, playing},
    game::{Deed, Game},
    options::{slide, switch},
    shell::{Act, Page},
};
use oz_input::bind::Bind;
use std::sync::atomic::{AtomicU64, Ordering};

const fn key(k: KeyCode) -> [Option<Bind>; 2] {
    [Some(Bind::Key(k)), None]
}
/// A place on the order card. (On a controller they are reached with the card's own button.)
const fn place(id: &'static str, title: &'static str, k: KeyCode) -> Deed {
    Deed { id, title, about: "", keys: key(k), pad: None }
}
const fn herd(id: &'static str, title: &'static str, k: KeyCode) -> Deed {
    Deed { id, title, about: "", keys: key(k), pad: None }
}

/// What every game has, on keys that leave the letters to the order card.
static COMMON: [Deed; 7] = [
    Deed { id: "forward", title: "VIEW UP", about: "", keys: key(KeyCode::ArrowUp), pad: None },
    Deed { id: "back", title: "VIEW DOWN", about: "", keys: key(KeyCode::ArrowDown), pad: None },
    Deed { id: "left", title: "VIEW LEFT", about: "", keys: key(KeyCode::ArrowLeft), pad: None },
    Deed { id: "right", title: "VIEW RIGHT", about: "", keys: key(KeyCode::ArrowRight), pad: None },
    Deed { id: "pause", title: "PAUSE", about: "", keys: [Some(Bind::Key(KeyCode::F10)), Some(Bind::Key(KeyCode::Pause))], pad: Some(G::Start) },
    Deed { id: "talk", title: "CHAT", about: "", keys: key(KeyCode::Enter), pad: Some(G::LeftThumb) },
    Deed { id: "board", title: "WHO IS PLAYING", about: "", keys: key(KeyCode::Backquote), pad: Some(G::Select) },
];

pub static GAME: Game = Game {
    title: "FAULTLINE",
    id: "faultline",
    tagline: "FIVE PEOPLES, ONE CRACK IN THE WORLD, AND EVERYTHING IN IT",
    port: 27_681,
    version: 8,
    endless: false,
    most: 8,
    accent: Vec3::new(1.0, 0.62, 0.22),
    common: &COMMON,
    pointer: true,
    deeds: &[
        place("q", "ORDER 1 (TOP ROW)", KeyCode::KeyQ),
        place("w", "ORDER 2", KeyCode::KeyW),
        place("e", "ORDER 3", KeyCode::KeyE),
        place("r", "ORDER 4", KeyCode::KeyR),
        place("t", "ORDER 5", KeyCode::KeyT),
        place("a", "ORDER 6 (ATTACK)", KeyCode::KeyA),
        place("s", "ORDER 7 (STOP)", KeyCode::KeyS),
        place("d", "ORDER 8 (HOLD)", KeyCode::KeyD),
        place("f", "ORDER 9 (PATROL)", KeyCode::KeyF),
        place("g", "ORDER 10 (MOVE)", KeyCode::KeyG),
        place("z", "ORDER 11 (LAST ROW)", KeyCode::KeyZ),
        place("x", "ORDER 12", KeyCode::KeyX),
        place("c", "ORDER 13", KeyCode::KeyC),
        place("v", "ORDER 14", KeyCode::KeyV),
        place("b", "ORDER 15 (BUILD)", KeyCode::KeyB),
        Deed { id: "choose", title: "CHOOSE", about: "ONE, OR HOLD AND DRAG A BOX. TWICE: ALL LIKE IT", keys: [Some(Bind::Mouse(MouseButton::Left)), None], pad: Some(G::South) },
        Deed { id: "act", title: "GO THERE", about: "WALK, STRIKE, GATHER, MEND: WHATEVER FITS. DRAG: STAND IN A LINE", keys: [Some(Bind::Mouse(MouseButton::Right)), None], pad: Some(G::West) },
        Deed { id: "cancel", title: "NEVER MIND", about: "DROPS WHAT YOU WERE ABOUT TO DO, OR THE LAST THING ORDERED", keys: key(KeyCode::Escape), pad: Some(G::East) },
        Deed { id: "army", title: "WHOLE ARMY", about: "ALL WHO FIGHT. TWICE: LOOK AT THEM", keys: key(KeyCode::F2), pad: Some(G::North) },
        Deed { id: "worker", title: "A WORKER", about: "THE NEXT WHO HAS NOTHING TO DO, OR ELSE ONE FROM THE ORE", keys: key(KeyCode::F1), pad: Some(G::DPadLeft) },
        Deed { id: "next", title: "NEXT KIND", about: "WHOSE ORDERS ARE SHOWN, AMONG THOSE CHOSEN", keys: key(KeyCode::Tab), pad: Some(G::DPadRight) },
        Deed { id: "home", title: "NEXT BASE", about: "YOUR HEADQUARTERS, ONE AFTER ANOTHER", keys: key(KeyCode::Backspace), pad: Some(G::DPadDown) },
        Deed { id: "alarm", title: "WHERE IT HAPPENED", about: "LOOK AT THE LAST ATTACK OR PING", keys: key(KeyCode::Space), pad: Some(G::DPadUp) },
        Deed { id: "queue", title: "ONE AFTER ANOTHER", about: "HOLD IT: ORDERS ARE DONE IN TURN, CHOOSING ADDS", keys: [Some(Bind::Key(KeyCode::ShiftLeft)), Some(Bind::Key(KeyCode::ShiftRight))], pad: Some(G::LeftTrigger) },
        Deed { id: "groups", title: "GROUPS", about: "WITH 1 TO 0: KEEP A GROUP. ON A PAD HOLD THIS AND PRESS A BUTTON; LONG TO KEEP", keys: [Some(Bind::Key(KeyCode::ControlLeft)), Some(Bind::Key(KeyCode::ControlRight))], pad: Some(G::LeftTrigger2) },
        Deed { id: "card", title: "ORDER CARD", about: "ON A PAD: HOLD IT, MOVE ON THE CARD AND PRESS", keys: [None, None], pad: Some(G::RightTrigger2) },
        Deed { id: "charge", title: "ATTACK HERE", about: "AT ONCE, WHERE THE POINTER IS", keys: [Some(Bind::Mouse(MouseButton::Back)), None], pad: Some(G::RightTrigger) },
        Deed { id: "ping", title: "POINT AT IT", about: "SHOWS YOUR FRIENDS A PLACE", keys: key(KeyCode::KeyH), pad: Some(G::RightThumb) },
        herd("one", "GROUP 1", KeyCode::Digit1),
        herd("two", "GROUP 2", KeyCode::Digit2),
        herd("three", "GROUP 3", KeyCode::Digit3),
        herd("four", "GROUP 4", KeyCode::Digit4),
        herd("five", "GROUP 5", KeyCode::Digit5),
        herd("six", "GROUP 6", KeyCode::Digit6),
        herd("seven", "GROUP 7", KeyCode::Digit7),
        herd("eight", "GROUP 8", KeyCode::Digit8),
        herd("nine", "GROUP 9", KeyCode::Digit9),
        herd("ten", "GROUP 10", KeyCode::Digit0),
    ],
    options: &[
        slide("pan", 0, "SPEED OF THE VIEW", (0.4, 2.5, 0.1), 1.0, "HOW FAST THE VIEW GOES WITH KEYS, EDGES AND THE RIGHT STICK"),
        switch("edges", 0, "EDGES MOVE THE VIEW", true, "THE MOUSE AT THE EDGE OF THE SCREEN TAKES THE VIEW ALONG"),
        slide("hand", 0, "SPEED OF THE PAD'S POINTER", (0.5, 2.0, 0.1), 1.0, "HOW FAST THE LEFT STICK MOVES THE POINTER"),
        switch("advice", 0, "SAY WHAT IS MISSING", true, "ONE LINE ON WHAT TO SEE TO NEXT, AGAINST EASY AND MEDIUM BOTS"),
        switch("bars", 0, "BARS OVER EVERYONE", false, "OFF: ONLY OVER THOSE WHO ARE HURT OR CHOSEN"),
        switch("aims", 0, "MARK WHO IS SHOT AT", true, "RED CORNERS AROUND WHOEVER THE CHOSEN UNITS ARE STRIKING"),
    ],
    songs: heard::SONGS,
    sounds: heard::SOUNDS,
    hums: heard::HUMS,
    clicks: [heard::S::MOVE as usize, heard::S::ACCEPT as usize, heard::S::BACK as usize, heard::S::DENY as usize],
    colors: &[Vec3::new(0.2, 0.6, 1.0), Vec3::new(1.0, 0.5, 0.1), Vec3::new(0.95, 0.16, 0.14), Vec3::new(0.85, 0.35, 0.95), Vec3::new(0.25, 0.85, 0.35), Vec3::new(1.0, 0.85, 0.2), Vec3::new(0.15, 0.85, 0.8), Vec3::new(0.92, 0.94, 1.0)],
    setup: pages::setup,
    own: pages::own,
    brief: pages::brief,
    board: pages::board,
    page: pages::page,
    extras: &[
        ("UNITS AND STORIES", Act::Go(Page::Game(pages::UNITS))),
        ("BUILD ORDERS", Act::Go(Page::Game(pages::ORDERS))),
        ("MAP MAKER", Act::Own(pages::EDIT_ACT)),
        ("WATCH THE LAST GAME", Act::Own(pages::WATCH_ACT)),
    ],
    act: pages::act,
    pack: pages::pack,
    unpack: pages::unpack,
};

/// Where the game keeps its maps and the last battle.
pub fn folder() -> Option<std::path::PathBuf> {
    oz_arcade::save::home()
}

/// For scripts: battles that come out the same. 0: by the clock.
static SEED: AtomicU64 = AtomicU64::new(0);
pub fn seed() -> Option<u64> {
    Some(SEED.load(Ordering::Relaxed)).filter(|s| *s > 0)
}

pub fn run() {
    app::run(&GAME, |app| {
        app.init_resource::<round::Round>()
            .init_resource::<table::Table>()
            .init_resource::<stage::Stage>()
            .init_resource::<actors::Actors>()
            .init_resource::<desk::Desk>()
            .init_resource::<panel::Panel>()
            .init_resource::<panel::Portraits>()
            .init_resource::<pages::Shown>()
            .init_resource::<editor::Editor>()
            .add_systems(Update, (table::run, round::run.run_if(playing), round::demo, desk::run, editor::run, stage::build, actors::draw, stage::lift, desk::marks, panel::show, panel::paint, pages::pictures, heard::play).chain().in_set(GameSet));
        let mut words = oz_arcade::script::Words::default();
        script(&mut words);
        staging::words(&mut words);
        app.insert_resource(words);
    });
}

/// Words for scripts: `map 3`, `seed 7`, `people 1`, `foe 2 3` (people, level), `skip 200`
/// (seconds, played at once), `lookat 40 50 30` (place, distance), `both` (a bot plays for me too),
/// `hand 3` (the same online), `state` (says in the log how the battle stands).
fn script(words: &mut oz_arcade::script::Words) {
    let n = |n: &[f32], i: usize, or: f32| n.get(i).copied().unwrap_or(or);
    let _ = n;
    words.0.push(("seed", |_, n| SEED.store(n.first().map_or(1, |k| *k as u64), Ordering::Relaxed)));
    words.0.push(("map", |w, n| {
        w.resource_scope(|w, mut t: Mut<table::Table>| {
            let i = n.first().map_or(0, |k| *k as usize) % t.maps();
            t.sort = table::Sort::ALL.into_iter().find(|s| *s != table::Sort::Practice && t.fitting(*s).contains(&i)).unwrap_or_default();
            t.map = i;
            t.fill(w.resource::<oz_arcade::room::Room>());
        });
    }));
    words.0.push(("people", |w, n| {
        w.resource_scope(|w, mut t: Mut<table::Table>| {
            if let Some(i) = t.mine(w.resource::<oz_arcade::room::Room>()) {
                t.places[i].people = n.first().map_or(0, |k| *k as u8);
                t.places[i].plan = n.get(1).map_or(table::ANY, |k| *k as u8);
            }
        });
    }));
    words.0.push(("foe", |w, n| {
        for p in w.resource_mut::<table::Table>().places.iter_mut().filter(|p| matches!(p.who, table::Who::Bot(_))) {
            p.people = n.first().map_or(0, |k| *k as u8);
            p.who = table::Who::Bot(mind::Level::ALL[n.get(1).map_or(1, |k| *k as usize) % 5]);
        }
    }));
    // Any act of the game's own, as if pressed: `own 7`.
    words.0.push(("own", |w, n| pages::act(w, n.first().map_or(0, |k| *k as u16), n.get(1).map_or(0, |k| *k as i32))));
    words.0.push(("both", |w, _| {
        let mut r = w.resource_mut::<round::Round>();
        if let (Some(m), Some(b)) = (r.me, r.world.as_mut()) {
            b.players[m as usize].bot = Some(Box::new(mind::Mind::new(mind::Level::Brutal, 0, 5)));
        }
    }));
    // The same online: its orders go over the line as mine do. `hand 3`: which way of playing.
    words.0.push(("hand", |w, n| {
        w.resource_mut::<round::Round>().hand = Some(Box::new(mind::Mind::new(mind::Level::Brutal, 0, n.first().map_or(5, |k| *k as u64))));
    }));
    words.0.push(("state", |w, _| {
        let told = w.resource::<round::Round>().told();
        let room = w.resource::<oz_arcade::room::Room>();
        eprintln!("STATE {told} mending {} here {}", room.mending(), room.here().count());
    }));
    words.0.push(("skip", |w, n| {
        let mut r = w.resource_mut::<round::Round>();
        if let Some(b) = r.world.as_mut() {
            for _ in 0..n.first().map_or(60, |k| *k as u32) * data::TICKS {
                b.step(Vec::new());
            }
        }
    }));
    words.0.push(("lookat", |w, n| {
        let mut d = w.resource_mut::<desk::Desk>();
        if let [x, y, ..] = *n {
            d.look_at(Vec2::new(x, y));
        }
        if let Some(far) = n.get(2) {
            d.far_from(*far);
        }
    }));
    // Where the most is going on.
    words.0.push(("fight", |w, _| {
        let at = w.resource::<round::Round>().world.as_ref().and_then(|b| {
            let hot: Vec<_> = b.bodies.iter().filter(|x| x.kind.is_army() && b.tick.saturating_sub(x.hurt) < 60 && x.hurt > 0).map(|x| x.at).collect();
            hot.iter().copied().max_by_key(|p| hot.iter().filter(|q| q.distance(*p) < 8.0).count())
        });
        if let Some(p) = at {
            w.resource_mut::<desk::Desk>().look_at(p);
        }
    }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_sounds_right() {
        oz_arcade::speaker::check(&super::GAME);
    }
}
