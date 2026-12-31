//! `oz_engine` - what any game here is built on: a window, a fast picture, sculpted and jointed
//! creatures, words and sound. It knows nothing of any game, nor of shooting: the shooters' kit is
//! `oz_client`.
//!
//! Begin with [`start::EnginePlugin`].
//!
//! Making things to look at, all of them from code:
//! * [`art`] - block models and hand-built meshes ([`art::MeshBuilder`]).
//! * [`net`] - closed forms: turned, cut out, drawn, bent, painted, and cut into one another.
//! * [`sculpt`] - soft bodies, cloth, blades and rope, shaped rather than put together.
//! * [`rig`], [`skeleton`] - creatures in six pieces, given two dozen springy joints and poses.
//! * [`surfaces`] - one material for every kind of ground, wall and metal.
//! * [`canvas`], [`typeface`] - words, bars and maps drawn in real pixels; [`omens`] - what says that somebody is about to strike.
//!
//! Showing them, quickly:
//! * [`eye`] - a camera that looks after its own size and detail.
//! * [`present`] - a small picture of the world, and what lies over it, on the screen in one go.
//! * [`lean`] - the light on everything; [`retro`] - few colours, grain and outlines.
//! * [`swift`] - Bevy's own light for less, in every game that is drawn with `StandardMaterial`.
//! * `small` (feature `ui`) - the world drawn with fewer pixels, under words that stay sharp.
//! * [`lod`], [`pace`] - no more detail than can be seen, or than the machine can manage.
//! * [`gauge`] - how fast it all goes, and what holds it up.
//! * [`frugal`] - what the graphics card is spared; [`warmup`] - when everything can be drawn.
//!
//! And:
//! * [`speaker`] - what `oz_sound` makes, to the ears.
//! * [`files`], [`clipboard`] - what is the user's.
//! * [`cost`] - what each system takes, for whoever makes it quicker.
//! * [`capture`] - pictures and timings. Where a frame goes: `oz_shell`'s feature `profile`.

pub mod art;
pub mod canvas;
pub mod capture;
pub mod clipboard;
pub mod cost;
pub mod eye;
pub mod files;
pub mod frugal;
pub mod gauge;
pub mod lean;
pub mod lod;
pub mod net;
pub mod omens;
pub mod pace;
pub mod present;
pub mod retro;
pub mod rig;
pub mod sculpt;
pub mod skeleton;
#[cfg(feature = "ui")]
pub mod small;
#[cfg(feature = "audio")]
pub mod speaker;
pub mod start;
pub mod surfaces;
pub mod swift;
pub mod turns;
pub mod typeface;
pub mod warmup;
pub mod volume;
