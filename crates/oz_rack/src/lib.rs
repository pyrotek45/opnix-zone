//! `oz_rack` - a modular studio as plain Rust: no engine, no sound card, no window.
//!
//! * [`def`]: what a module is: its controls, jacks, lights and the code that runs it
//! * [`face`]: where each control sits on the panel, worked out from the module's entry
//! * [`modules`]: the catalogue; adding a module is one entry there
//! * [`dsp`]: oscillators, filters, envelopes and delays the modules share
//! * [`graph`]: a patch being edited, and the running [`graph::Engine`] that plays it
//! * [`crew`]: the patch played on as many processors as it needs
//! * [`space`]: loudspeakers in a room, heard from where somebody stands
//! * [`time`]: every machine's own clock, and how a cable keeps two of them together
//! * [`reel`]: recordings that the sound thread and everyone else can share
//!
//! Signals are volts: audio about 5 V each way, pitch 1 V per octave from C4, gates 0 or 8 V.
//! The engine runs in blocks of [`BLOCK`] frames and allocates nothing while it does.

pub mod crew;
pub mod def;
pub mod dsp;
pub mod face;
pub mod graph;
pub mod modules;
pub mod reel;
pub mod score;
pub mod space;
pub mod time;

pub use crew::Crew;
pub use def::{Ctl, Def, Form, Group, Io, Make, Run};
pub use graph::{Cmd, Engine, Patch, SLOTS, Tap, Trash, View};

/// Frames handled at a time. A cable that closes a loop arrives this much later.
pub const BLOCK: usize = 16;
pub type Buf = [f32; BLOCK];
/// Numbers a module may keep where they can be saved and sent to friends who join late.
pub const MEM: usize = 64;
/// Points of a module's screen.
pub const SCREEN: usize = 128;
pub const GATE: f32 = 8.0;
pub const C4: f32 = 261.625_58;
