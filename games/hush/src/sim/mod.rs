//! The rules. No window, no sound, no clock of its own: [`Game::step`] takes what the
//! buttons say and a sixtieth of a second, and says what happened.

pub mod build;
pub mod doll;
pub mod doors;
pub mod dread;
pub mod far;
pub mod feat;
pub mod flag;
pub mod foe;
pub mod game;
pub mod glory;
pub mod held;
pub mod hero;
pub mod map;
pub mod omen;
pub mod party;
pub mod riddle;
pub mod menu;
pub mod save;
pub mod tidy;
pub mod town;
pub mod trade;
pub mod tricks;
pub mod vigil;
pub mod wardrobe;
pub mod works;
pub mod world;

pub use game::{Fx, Game, Input, Snd};
