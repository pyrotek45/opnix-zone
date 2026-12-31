//! `oz_arcade` - everything a small game needs around its rules.
//!
//! A game describes itself in one [`game::Game`] (its name, controls, settings, songs, sounds and
//! a few pages of its own), adds its rules as Bevy systems, and calls [`app::run`]. It gets the
//! menus, settings, rebinding, rooms with friends, music, sound in space, lights, particles and
//! numbers on the screen from here.
//!
//! * [`game`] - what a game says about itself.
//! * [`options`], [`save`] - settings in one table, and what is kept between sessions.
//! * [`controls`] - this frame's hands: keys, mouse and pad as named actions.
//! * [`room`] - playing together, or alone: the same path through the rules.
//! * [`shell`], [`ui`] - the screens.
//! * [`easel`], [`sparks`], [`hud`] - ask each frame for what should be seen.
//! * [`speaker`], [`song`], [`sfx`] - what is heard.
//! * [`sky`], [`face`] - pictures and letters made in code.
//! * [`script`] - drives a game without hands.
//! * [`pair`] - a host and a guest in one test.

// `Interaction`: Bevy means to replace it with `Hovered` and `Pressed` in a later version.
#![allow(deprecated)]

pub mod app;
pub mod bricks;
pub mod clipboard;
pub mod controls;
pub mod easel;
pub mod film;
pub mod face;
pub mod game;
pub mod hud;
pub mod options;
pub mod pair;
pub mod robot;
pub mod room;
pub mod save;
pub mod script;
pub mod sfx;
pub mod shell;
pub mod sky;
pub mod song;
pub mod sparks;
pub mod speaker;
pub mod ui;

/// What most files of a game want.
pub mod prelude {
    pub use crate::{
        app::{GameSet, playing},
        controls::{Do, Play},
        easel::{Easel, Eye, Paint, Sculpt},
        game::{Deed, Game, Noise},
        hud::{At, Hud},
        options::{Opt, Shape},
        room::{Blend, Room},
        save::{Profile, Settings},
        sfx::{Mix, semis},
        shell::{Act, Page, Shell},
        sparks::Sparks,
        speaker::Speaker,
        ui::{Column, Item, Line, View, bar, big, gap, line, pair},
    };
    pub use bevy::prelude::*;
    pub use serde::{Deserialize, Serialize};
}
