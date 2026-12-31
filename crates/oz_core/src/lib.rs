//! `oz_core` - engine-agnostic building blocks for Opnix Zone shooters.
//!
//! Nothing in here depends on Bevy. Everything is plain data plus pure
//! functions, so it can be unit-tested headlessly and shared between the
//! authoritative simulation, the client, and any future tooling.
//!
//! * [`rng`], [`noise`] - deterministic randomness.
//! * [`body`] - what creatures are built like.
//! * [`collide`] - static collision boxes for walls, floors and props.
//! * [`model`] - block models: every visual asset is a list of painted primitives.
//! * [`robot`] - the robot with a television for a head.
//! * [`worldgen`] - procedural maps (heightfield, props, ore, spawn points): co-op
//!   archipelagos, themed random towns, and fixed maps indoors and out.
//! * [`arsenal`] - weapons, attachments, mods and the stat pipeline.
//! * [`content`] - enemy / structure / upgrade definitions and the [`content::Catalog`].
//! * [`cost`] - what each part of a program costs.
//! * [`history`] - undo with branches.
//! * [`kit`] - a ready-made arsenal games can reuse.
//! * [`economy`] - shared stock and costs.
//! * [`forge`] - maps players build: the prop catalogue and the map format.
//! * [`synth`] - procedural sound effects.
//! * [`letters`] - letters to read, as fonts; [`strokes`] - letters for show; [`ttf`] - font files.
//! * [`named`] - names for what was a bare number, still one byte in saves.
//! * [`launcher`] - how a game knows the launcher started it.
//! * [`legible`] - whether writing can be read on what is behind it.
//! * [`lighting`] - light behaviours, sky rigs, flares and the light budget.



pub mod arsenal;
pub mod body;
pub mod collide;
pub mod content;
pub mod cost;
pub mod economy;
pub mod flush;
pub mod forge;
pub mod handling;
pub mod history;
pub mod inside;
pub mod kit;
pub mod letters;
pub mod legible;
pub mod lighting;
pub mod material;
pub mod model;
pub mod named;
pub mod noise;
pub mod quick;
pub mod rng;
pub mod robot;
pub mod sights;
pub mod spread;
pub mod spring;
pub mod strokes;
pub mod swing;
pub mod synth;
pub mod particles;
pub mod texture;
pub mod ttf;
pub mod weapon_progression;

pub mod worldgen;

pub use glam;
