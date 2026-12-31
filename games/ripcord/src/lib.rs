//! RIPCORD: spinning tops in the streets of Iron Town's neighbour, Whirl City. One to eight
//! players walk about, play its people for their parts, and build tops nobody has seen before.
//!
//! [`rules`], [`parts`] and [`kit`] say what a top can do, [`battle`] lets them fight in one of the
//! [`arenas`], [`pilot`] plays for whoever has no hands here. [`city`] and [`folk`] are the town,
//! [`walker`] walks it, [`story`] is what happens in it, [`purse`] keeps what was won. [`town`] ties all this to the room;
//! [`scene`], [`models`], [`board`], [`pages`] and [`heard`] show and sound it.

pub mod arenas;
pub mod battle;
pub mod below;
pub mod board;
pub mod build;
pub mod chart;
pub mod city;
pub mod doings;
pub mod extras;
pub mod fitter;
pub mod folk;
pub mod heard;
pub mod life;
pub mod kit;
pub mod models;
pub mod pages;
pub mod parts;
pub mod party;
pub mod pilot;
pub mod purse;
pub mod rules;
pub mod scene;
pub mod story;
pub mod town;
pub mod walker;

use bevy::{input::gamepad::GamepadButton as G, prelude::*};
use oz_arcade::{
    app::{self, GameSet, playing},
    game::{Deed, Game},
    options::switch,
    save::Profile,
    shell::{Page, Shell},
};
use oz_input::bind::Bind;

pub static GAME: Game = Game {
    title: "RIPCORD",
    id: "ripcord",
    tagline: "PULL THE CORD. THE LAST TOP SPINNING TAKES A PART",
    port: 27_676,
    version: 1,
    endless: true,
    most: 8,
    accent: Vec3::new(1.0, 0.42, 0.16),
    common: &oz_arcade::controls::COMMON,
    pointer: false,
    deeds: &[
        Deed { id: "dash", title: "DASH, JUMP", about: "AT THE START: PULL THE CORD WHEN THE NEEDLE IS IN THE GOLD. THEN: RAM THEM. THE HARDER THE LOOSER THEIR LOCK", keys: [Some(Bind::Key(KeyCode::Space)), Some(Bind::Mouse(MouseButton::Left))], pad: Some(G::South) },
        Deed { id: "guard", title: "GUARD, RUN", about: "TAKES THE EDGE OFF A BLOW. RAISED JUST BEFORE A DASH LANDS IT TURNS IT BACK AND DAZES THEM", keys: [Some(Bind::Key(KeyCode::ShiftLeft)), Some(Bind::Mouse(MouseButton::Right))], pad: Some(G::East) },
        Deed { id: "slam", title: "SLAM, TALK", about: "UP, AND DOWN ON THEM: IT BREAKS A GUARD. MISS, AND YOU ARE OPEN. IN TOWN: TALK, BUY, OPEN, WATCH", keys: [Some(Bind::Key(KeyCode::KeyE)), None], pad: Some(G::North) },
        Deed { id: "power", title: "SPECIAL", about: "WHAT THE CORE OF YOUR TOP DOES, ONCE ITS CHARGE IS FULL. FIGHTING WELL FILLS IT", keys: [Some(Bind::Key(KeyCode::KeyQ)), None], pad: Some(G::West) },
        Deed { id: "trick", title: "TRICK, WAVE", about: "A SMALL MOVE OF YOUR OWN, FOR SOME OF THE CHARGE. IN TOWN: WAVE, OR SAY YES TO A FRIEND", keys: [Some(Bind::Key(KeyCode::KeyF)), None], pad: Some(G::RightTrigger) },
        Deed { id: "bag", title: "THE BAG", about: "YOUR TOPS, PARTS, TALENTS, TRICKS, DISHES AND TASKS", keys: [Some(Bind::Key(KeyCode::KeyB)), None], pad: Some(G::DPadDown) },
        Deed { id: "map", title: "THE MAP", about: "SEE THE TOWN, MARK THE WAY, AND RIDE THE TRAM TO WHERE YOU HAVE BEEN", keys: [Some(Bind::Key(KeyCode::KeyM)), None], pad: Some(G::DPadLeft) },
        Deed { id: "party", title: "FRIENDS", about: "WHERE THEY ARE, GO TO THEM, WATCH THEM, TALK TO THEM IN ONE PRESS", keys: [Some(Bind::Key(KeyCode::KeyG)), None], pad: Some(G::DPadRight) },
        Deed { id: "point", title: "POINT AT IT", about: "A MARK WHERE YOU LOOK, FOR ALL TO SEE", keys: [Some(Bind::Key(KeyCode::KeyC)), Some(Bind::Mouse(MouseButton::Middle))], pad: Some(G::LeftTrigger) },
    ],
    options: &[
        switch("signs", 0, "SIGNS IN THE STREET", true, "MARKS THAT SHOW THE WAY: THE STORY, A PARCEL, WHAT FRIENDS POINT AT"),
        switch("map_turns", 0, "THE MAP TURNS WITH YOU", false, "OFF: NORTH STAYS UP"),
        switch("tap_run", 0, "RUN WITHOUT HOLDING", false, "PRESS ONCE TO RUN, UNTIL YOU STAND STILL"),
        switch("tap_guard", 0, "GUARD WITHOUT HOLDING", false, "PRESS ONCE TO GUARD, AGAIN TO STOP. ANY OTHER MOVE STOPS IT TOO"),
        switch("numbers", 0, "NUMBERS THAT FLY OFF", true, "HOW MUCH SPIN A BLOW TOOK"),
        switch("boast", 0, "TELL FRIENDS WHAT YOU FIND", true, "RARE PARTS, NEW NAMES AND HIDDEN COURTS ARE SAID FOR YOU"),
    ],
    songs: heard::SONGS,
    sounds: heard::SOUNDS,
    hums: heard::HUMS,
    clicks: [heard::S::MOVE as usize, heard::S::ACCEPT as usize, heard::S::BACK as usize, heard::S::DENY as usize],
    colors: &[Vec3::new(1.0, 0.45, 0.15), Vec3::new(0.25, 0.5, 1.0), Vec3::new(0.3, 0.9, 0.4), Vec3::new(1.0, 0.8, 0.25), Vec3::new(0.75, 0.4, 1.0), Vec3::new(0.25, 0.9, 0.9), Vec3::new(1.0, 0.4, 0.65), Vec3::new(0.85, 0.87, 0.92)],
    setup: pages::setup,
    own: |_| Vec::new(),
    brief: pages::brief,
    page: pages::page,
    extras: &[],
    board: |_| Vec::new(),
    act: pages::act,
    pack: |_| Vec::new(),
    unpack: |_, _| {},
};

pub fn run() {
    app::run(&GAME, |app| {
        app.init_resource::<town::Town>().init_resource::<pages::Pages>().init_resource::<scene::Scene>().add_systems(Update, (town::run.run_if(playing), pages::look, scene::draw, board::show, heard::play).chain().in_set(GameSet));
        let mut words = oz_arcade::script::Words::default();
        // `bot 0.8`: it plays its battles by itself. `go x z yaw`: stand there. `open 1 2`: a page and
        // its tab. `duel 7`: against somebody at once. `join 0`: at that dish. `rich`: everything.
        words.0.push(("bot", |w, n| w.resource_mut::<town::Town>().bot = Some(pilot::Mind::new(n.first().copied().unwrap_or(0.8), 4))));
        words.0.push(("go", |w, n| {
            let mut t = w.resource_mut::<town::Town>();
            if let [x, z, yaw, ..] = *n {
                (t.me.at, t.me.look.x, t.me.yaw) = (Vec3::new(x, 0.0, z), yaw, yaw);
            }
        }));
        words.0.push(("open", |w, n| {
            w.resource_mut::<pages::Pages>().tab = n.get(1).map_or(0, |t| *t as usize);
            w.resource_mut::<Shell>().show(&[Page::Game(n.first().map_or(1, |p| *p as u8))]);
        }));
        words.0.push(("duel", |w, n| {
            let foe = n.first().map_or(0, |k| *k as u8);
            let arena = n.get(1).map_or(0, |k| *k as u8);
            w.resource_mut::<oz_arcade::room::Room>().say(&town::Say::Duel { foe, beaten: 0, arena });
        }));
        words.0.push(("dish", |w, n| {
            let site = n.first().map_or(1, |k| *k as u8);
            w.resource_mut::<oz_arcade::room::Room>().say(&town::Say::Join { site, arena: n.get(1).map_or(0, |k| *k as u8) });
        }));
        words.0.push(("meet", |w, n| w.resource_mut::<town::Town>().talk = Some(town::Near::Folk(n.first().map_or(0, |k| *k as u8)))));
        words.0.push(("rich", |w, _| {
            let mut p = w.resource_mut::<Profile>();
            purse::begin(&mut p, 0);
            purse::earn(&mut p, 9_000);
            p.set("xp", 6_000);
            for (n, id) in parts::all().enumerate() {
                if n % 2 == 0 {
                    purse::gain(&mut p, id);
                }
            }
        }));
        // `gear 2 7`: a fine top of this tribe. `brawl 1 14 5 30`: four of level 30 at that dish, in that
        // arena. `titan 3`: the BIG ONE against three. `cam ...`: see `scene::filmed`.
        words.0.push(("gear", |w, n| {
            let [tribe, seed, ..] = *n else { return };
            let mut p = w.resource_mut::<Profile>();
            for id in folk::card_like(purse::TOP_LEVEL, folk::HOMES[tribe as usize % folk::PEOPLES], seed as u64, true).build.parts {
                purse::gain(&mut p, id);
                purse::fit(&mut p, id);
            }
        }));
        words.0.push(("brawl", |w, n| {
            let [site, arena, seed, level, ..] = *n else { return };
            let who = (0..4).map(|k| (battle::Who::Bot(k * 9 + seed as u8 % 9), folk::card_like(level as u8, folk::HOMES[(k as usize * 5 + seed as usize) % folk::PEOPLES], seed as u64 * 9 + k as u64, true), k)).collect();
            w.resource_mut::<town::Town>().put_on(site as u8, arena as u8, battle::Kind::Open, who);
        }));
        words.0.push(("titan", |w, n| {
            let seed = n.first().map_or(0, |k| *k as u64);
            let mut who: Vec<_> = (0..3).map(|k| (battle::Who::Bot(k * 9 + 2), folk::card_like(purse::TOP_LEVEL, folk::HOMES[(k as usize * 2 + 1) % folk::PEOPLES], seed * 9 + k as u64, true), 0)).collect();
            who.push((battle::Who::Giant, folk::card_like(purse::TOP_LEVEL, folk::HOMES[5], seed + 40, true), 1));
            w.resource_mut::<town::Town>().put_on(0, arenas::GRAND, battle::Kind::Giant(1), who);
        }));
        // `tale 13`: at that chapter, told already. `deep 7`: on that floor. `run`: a parcel. `cast`: a line.
        words.0.push(("tale", |w, n| {
            let mut p = w.resource_mut::<Profile>();
            p.set("chapter", n.first().map_or(0, |k| *k as i64));
            p.set("chapter_told", 1);
            if story::now(&p) > story::LIFT_OPENS {
                p.set("below", 1);
            }
        }));
        words.0.push(("deep", |w, n| w.resource_mut::<oz_arcade::room::Room>().say(&town::Say::Down { floor: n.first().map_or(1, |k| *k as u8) })));
        words.0.push(("run", |w, n| {
            let mut t = w.resource_mut::<town::Town>();
            let job = doings::parcel(&Profile::default(), Vec2::new(t.me.at.x, t.me.at.z), n.first().map_or(1, |k| *k as u64));
            t.job = Some(job);
        }));
        words.0.push(("cast", |w, _| {
            let mut t = w.resource_mut::<town::Town>();
            t.line = Some(doings::Line::cast(Vec2::new(t.me.at.x, t.me.at.z), 3));
        }));
        words.0.push(("seed", |w, n| w.resource_mut::<town::Town>().seed(n.first().map_or(1, |k| *k as u64))));
        words.0.push(("cam", |w, n| {
            let mut s = w.resource_mut::<scene::Scene>();
            (s.film, s.film_from) = (n.to_vec(), s.time);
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
