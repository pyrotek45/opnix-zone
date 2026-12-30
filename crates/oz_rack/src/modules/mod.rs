//! Every module there is. Adding one is one entry in the file of its kind: its panel, jacks,
//! lights, help and place in the catalogue all come from it.

mod amps;
mod beats;
mod boxes;
mod computer;
mod drums;
mod filters;
mod fx;
mod gear;
mod keys;
mod modulation;
mod outboard;
mod seq;
mod sources;
mod tapes;
mod tools;
mod units;

use crate::def::Def;
use std::sync::OnceLock;

/// The whole catalogue, in the order it is shown.
pub fn all() -> &'static [Def] {
    static ALL: OnceLock<Vec<Def>> = OnceLock::new();
    ALL.get_or_init(|| [sources::all(), drums::all(), filters::all(), modulation::all(), seq::all(), tools::all(), fx::all(), keys::all(), boxes::all(), computer::all(), beats::all(), tapes::all(), gear::all(), units::all(), outboard::all(), amps::all()].into_iter().flatten().map(listening).map(timed).collect())
}

/// Whatever has keys, pads or knobs worth moving also takes MIDI: notes and settings come in
/// through one jack, and the graph makes notes and knobs of them (no module does that itself).
fn listening(mut d: Def) -> Def {
    use crate::def::{Ctl, Group};
    let played = d.ctls.iter().any(|c| matches!(c, Ctl::Keys { .. } | Ctl::Pads { .. }));
    let gear = matches!(d.group, Group::Studio | Group::Effect) && crate::face::plugs_behind(&d);
    if d.key != "computer" && d.key != "keys" && (played || gear || d.group == Group::Machine) {
        d.ctls.push(Ctl::In(MIDI));
    }
    d
}

/// What keeps time says so, and has a jack to be kept in time by.
fn timed(mut d: Def) -> Def {
    d.time = crate::time::of(&d);
    crate::time::jacks(&mut d);
    d
}

/// What that jack is called.
pub const MIDI: &str = "MIDI";

pub fn find(key: &str) -> Option<usize> {
    all().iter().position(|d| d.key == key)
}

/// What nearly every module file wants.
mod kit {
    pub use crate::{BLOCK, GATE, def::*, dsp::*};
    pub use Group::*;
    pub const PI: f32 = std::f32::consts::PI;

    pub const fn led(name: &'static str, tint: Tint) -> Ctl {
        Ctl::Led(name, tint)
    }
    pub const fn inp(name: &'static str) -> Ctl {
        Ctl::In(name)
    }
    pub const fn out(name: &'static str) -> Ctl {
        Ctl::Out(name)
    }
    pub const fn push(name: &'static str) -> Ctl {
        Ctl::Button { name }
    }
    pub const fn tog(name: &'static str, def: bool) -> Ctl {
        Ctl::Toggle { name, def }
    }
    pub const fn steps(name: &'static str, n: u8) -> Ctl {
        Ctl::Steps { name, n }
    }
    pub const WAVE: Ctl = Ctl::Screen(Show::Wave);
    pub const BARS: Ctl = Ctl::Screen(Show::Bars);
    pub const DOTS: Ctl = Ctl::Screen(Show::Dots);
}
