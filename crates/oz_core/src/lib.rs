//! `oz_core` - engine-agnostic building blocks for Opnix Zone shooters.
//!
//! Nothing in here depends on Bevy. Everything is plain data plus pure
//! functions, so it can be unit-tested headlessly and shared between the
//! authoritative simulation, the client, and any future tooling.
//!
//! * [`rng`], [`noise`] - deterministic randomness.
//! * [`collide`] - static collision boxes for walls, floors and props.
//! * [`model`] - block models: every visual asset is a list of painted primitives.
//! * [`worldgen`] - procedural maps (heightfield, props, ore, spawn points): co-op
//!   archipelagos, themed random towns, and fixed maps indoors and out.
//! * [`arsenal`] - weapons, attachments, mods and the stat pipeline.
//! * [`content`] - enemy / structure / upgrade definitions and the [`content::Catalog`].
//! * [`kit`] - a ready-made arsenal games can reuse.
//! * [`economy`] - shared stock and costs.
//! * [`synth`] - procedural sound effects.
//! * [`lighting`] - light behaviours, sky rigs, flares and the light budget.



pub mod arsenal;
pub mod collide;
pub mod content;
pub mod economy;
pub mod kit;
pub mod lighting;
pub mod material;
pub mod model;
pub mod noise;
pub mod rng;
pub mod sights;
pub mod synth;
pub mod particles;
pub mod texture;
pub mod weapon_progression;

pub mod worldgen;

pub use glam;
