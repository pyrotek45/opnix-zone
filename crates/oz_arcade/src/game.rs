//! What a game says about itself. One at a time: the shelf may run several, one after another.

use crate::{
    controls::Do,
    options::Opt,
    sfx::Mix,
    shell::Act,
    song::Song,
    ui::{Item, Line, View},
};
use bevy::prelude::*;
use oz_input::bind::Bind;
use std::sync::RwLock;

/// One thing a player can do.
pub struct Deed {
    /// Its name in the settings file.
    pub id: &'static str,
    /// And on the controls screen.
    pub title: &'static str,
    /// What it is good for, on the page that teaches the game. Empty: not taught.
    pub about: &'static str,
    pub keys: [Option<Bind>; 2],
    pub pad: Option<GamepadButton>,
}

/// One sound: how it is made, how much of the place comes back with it, and for how long.
pub struct Noise {
    pub seconds: f32,
    pub make: fn(&mut Mix),
    pub wet: f32,
    pub tail: f32,
}

pub struct Game {
    pub title: &'static str,
    /// Folder of its settings, and what the local network is asked for.
    pub id: &'static str,
    pub tagline: &'static str,
    pub port: u16,
    /// Goes up when old and new games would not understand each other.
    pub version: u16,
    /// The world goes on for good: there is no round to start again or to end from the pause menu.
    pub endless: bool,
    /// Players in a room.
    pub most: usize,
    pub accent: Vec3,
    /// Walking, pausing and talking: [`crate::controls::COMMON`], or the same seven on other keys.
    pub common: &'static [Deed; 7],
    /// The mouse stays a pointer while playing (a game seen from above) instead of turning the view.
    pub pointer: bool,
    /// What the game does, beside the [`crate::controls`] every game has.
    pub deeds: &'static [Deed],
    /// Its own settings; tab 0 is theirs.
    pub options: &'static [Opt],
    /// The first plays in the menus.
    pub songs: &'static [Song],
    pub sounds: &'static [Noise],
    /// Sounds that never stop, heard as loud as [`crate::speaker::Speaker::hum`] says.
    pub hums: &'static [Noise],
    /// Indices into `sounds` for the menus: move, accept, back, deny.
    pub clicks: [usize; 4],
    /// Colors a player can wear.
    pub colors: &'static [Vec3],
    /// What is chosen before playing (mode, level, ...), changed by whoever hosts.
    pub setup: fn(&World) -> Vec<Item<Act>>,
    /// What each player chooses alone, in the same place (a ship, ...).
    pub own: fn(&World) -> Vec<Item<Act>>,
    /// Words about what is chosen.
    pub brief: fn(&World) -> Vec<Line>,
    /// Who plays with whom, as columns of cards beside the list; none: a game without teams.
    pub board: fn(&World) -> Vec<(crate::ui::Column, Vec<Item<Act>>)>,
    /// Pages of its own, by number.
    pub page: fn(&World, u8) -> View<Act>,
    /// More things on the title page.
    pub extras: &'static [(&'static str, Act)],
    /// A choice on one of its pages was pressed (`by` = 0) or turned.
    pub act: fn(&mut World, u16, i32),
    /// The choices as they are sent to everyone in a room, and taken over from there.
    pub pack: fn(&World) -> Vec<u8>,
    pub unpack: fn(&mut World, &[u8]),
}

static GAME: RwLock<Option<&'static Game>> = RwLock::new(None);

/// Call before anything else here, each time a game begins.
pub fn install(game: &'static Game) {
    *GAME.write().unwrap_or_else(|e| e.into_inner()) = Some(game);
}

pub fn game() -> &'static Game {
    GAME.read().unwrap_or_else(|e| e.into_inner()).unwrap_or(&NONE)
}

/// For tests of the shell without a game.
static NONE: Game = EMPTY;
const EMPTY: Game = Game {
    title: "NOTHING",
    id: "nothing",
    tagline: "",
    port: 27_699,
    version: 1,
    endless: false,
    most: 4,
    accent: Vec3::new(1.0, 0.7, 0.2),
    common: &crate::controls::COMMON,
    pointer: false,
    deeds: &[],
    options: &[],
    songs: &[],
    sounds: &[],
    hums: &[],
    clicks: [0; 4],
    colors: &[Vec3::ONE],
    setup: |_| Vec::new(),
    own: |_| Vec::new(),
    brief: |_| Vec::new(),
    board: |_| Vec::new(),
    page: |_, _| View::new("", Vec3::ONE),
    extras: &[],
    act: |_, _, _| {},
    pack: |_| Vec::new(),
    unpack: |_, _| {},
};

pub fn deed(action: Do) -> Option<&'static Deed> {
    let i = action.0 as usize;
    game().common.get(i).or_else(|| game().deeds.get(i.checked_sub(crate::controls::COMMON.len())?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_game_after_another_in_the_same_program() {
        static OTHER: Game = Game { id: "other", ..EMPTY };
        install(&OTHER);
        assert_eq!(game().id, "other");
        install(&NONE);
        assert_eq!(game().id, "nothing");
    }
}
