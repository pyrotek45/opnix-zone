//! What makes Opnix Zone one program: every game and the shelf share one window ([`frame`]),
//! one loading screen between them ([`curtain`]), one lettering for both ([`typeface`]) and the
//! settings that are about the player rather than a game ([`shared`]).
//!
//! A game started by itself uses the same code; it then has no shelf to go back to.

pub mod card;
pub mod curtain;
pub mod fit;
mod draw;
pub mod frame;
pub mod outside;
#[cfg(feature = "profile")]
pub mod profile;
pub mod shared;
pub mod typeface;

pub use curtain::{Deaf, Leave, ShellPlugin};
pub use frame::{Place, launched, quit_label, window};
pub use shared::Shared;
