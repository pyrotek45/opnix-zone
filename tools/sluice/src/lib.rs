//! Sluice: a room for sharing files with friends. Drop something in and everyone there can have it,
//! straight from your computer to theirs, as fast as the line goes.
//!
//! * [`engine`] everything but the screen
//! * [`cli`] the same without a window
//! * [`app`] puts the window together: [`desk`] what it knows, [`act`] what can be done, [`drive`]
//!   keys, mouse and controller, [`home`], [`room`] and [`overs`] what is shown, [`draw`] how

// The older way to know what the pointer is on is what the rest of Opnix Zone uses, too.
#![allow(deprecated)]

pub mod act;
pub mod app;
pub mod browse;
pub mod cli;
pub mod clip;
pub mod desk;
pub mod draw;
pub mod drive;
pub mod engine;
pub mod face;
pub mod field;
pub mod home;
pub mod kit;
#[cfg(target_os = "linux")]
pub mod landing;
pub mod options;
pub mod outside;
pub mod overs;
pub mod plain;
pub mod room;
pub mod shots;
pub mod sound;
pub mod water;

pub use app::run;
