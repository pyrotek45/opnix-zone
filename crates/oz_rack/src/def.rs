//! What a module is.

use crate::{BLOCK, Buf, MEM, SCREEN, reel::Reel};
use std::sync::Arc;

/// Something on a panel. Settings are numbered in order, and so are inputs, outputs and lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ctl {
    Knob { name: &'static str, min: f32, max: f32, def: f32, exp: bool, unit: &'static str, big: bool },
    Slider { name: &'static str, min: f32, max: f32, def: f32, unit: &'static str },
    /// One of a few choices.
    Switch { name: &'static str, opts: &'static [&'static str], def: u8 },
    /// 1 while it is held.
    Button { name: &'static str },
    /// On or off, lit when on.
    Toggle { name: &'static str, def: bool },
    /// `n` toggles in a row, each a setting of its own.
    Steps { name: &'static str, n: u8 },
    In(&'static str),
    Out(&'static str),
    Led(&'static str, Tint),
    /// A screen of [`SCREEN`] points.
    Screen(Show),
    /// Piano keys from a note number up. Pressing them sends notes.
    Keys { from: u8, n: u8 },
    /// Square pads, numbered from 0.
    Pads { n: u8 },
    /// A well a cassette goes in: what is on it is `io.tapes`, by number.
    Well,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Red,
    Amber,
    Green,
    Cyan,
    Blue,
    Violet,
    White,
}

/// How a screen is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// A line through all points, -1 to 1.
    Wave,
    /// Bars from the bottom, 0 to 1.
    Bars,
    /// Pairs of points as x and y.
    Dots,
    /// The first point as a big number, the second picks the words before it.
    Number,
    /// The reel turning, the counter and the levels.
    Tape,
    /// A meter with a needle: the first point is where it is, 0 to 1.
    Needle,
    /// Two of them.
    Needles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Source,
    Drum,
    Filter,
    Mod,
    Seq,
    Tool,
    Fx,
    /// Things that stand in the room.
    Keys,
    Mix,
    Speaker,
    /// Whole machines that need nothing else.
    Machine,
    /// Screens and lights that follow the music.
    Stage,
    /// Nineteen inches wide: what holds the loud down, tone, and tools of the trade.
    Studio,
    /// The same size: rooms, echoes and motion.
    Effect,
    Amp,
    Pedal,
    /// What cassettes go in.
    Tape,
}

impl Group {
    pub const ALL: [Group; 17] = [Group::Machine, Group::Keys, Group::Tape, Group::Mix, Group::Speaker, Group::Studio, Group::Effect, Group::Amp, Group::Pedal, Group::Stage, Group::Source, Group::Drum, Group::Filter, Group::Mod, Group::Seq, Group::Tool, Group::Fx];
    pub fn name(self) -> &'static str {
        ["SOUND SOURCES", "DRUMS", "FILTERS", "MODULATION", "CLOCKS & SEQUENCERS", "TOOLS", "EFFECTS", "KEYS & PADS", "MIXING", "SPEAKERS", "SYNTHS & DRUM MACHINES", "SCREENS & STAGE", "RACK: DYNAMICS & TONE", "RACK: EFFECTS", "GUITARS & AMPS", "PEDALS", "TAPE"][self as usize]
    }
}

/// What kind of body it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// Fits a rack; as wide as its panel needs.
    Module,
    /// Stands on something or on the floor, with a panel this many cells wide and deep.
    Deck { w: f32, h: f32 },
    /// Nineteen inches wide and this many units high, for the racks that carry studio gear.
    Unit { u: u8 },
}

/// The most cassettes a machine takes.
pub const WELLS: usize = 2;

pub type Run = Box<dyn FnMut(&mut Io) + Send>;

/// What a module is told when it is built.
pub struct Make {
    pub sr: f32,
    /// The same on every machine for the same module.
    pub seed: u64,
    pub reel: Option<Arc<Reel>>,
}

#[derive(Clone)]
pub struct Def {
    /// What saved studios call it: never changes.
    pub key: &'static str,
    pub name: &'static str,
    pub group: Group,
    pub help: &'static str,
    pub ctls: Vec<Ctl>,
    pub form: Form,
    /// Tracks and seconds of tape inside.
    pub reel: Option<(usize, f32)>,
    /// Its jacks and knobs are repeated channel by channel, this many times.
    pub strips: u8,
    /// What time is to it: whether it has a tempo and a play button of its own.
    pub time: crate::time::Time,
    pub make: fn(&Make) -> Run,
}

/// The lists a module's code counts by, worked out once.
#[derive(Clone, Debug, Default)]
pub struct Counts {
    pub params: Vec<Param>,
    pub ins: Vec<&'static str>,
    pub outs: Vec<&'static str>,
    pub leds: Vec<Tint>,
    pub wells: usize,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    pub exp: bool,
    pub unit: &'static str,
    pub opts: &'static [&'static str],
    /// Glides when it is turned (knobs do, switches do not).
    pub smooth: bool,
    /// Never saved or shown as a setting: a held button.
    pub held: bool,
}

impl Param {
    /// 0 to 1 along the knob's turn.
    pub fn turn(&self, value: f32) -> f32 {
        if self.max <= self.min {
            return 0.0;
        }
        if self.exp && self.min > 0.0 {
            (value.max(self.min) / self.min).ln() / (self.max / self.min).ln()
        } else {
            (value - self.min) / (self.max - self.min)
        }
        .clamp(0.0, 1.0)
    }
    pub fn value(&self, turn: f32) -> f32 {
        let turn = turn.clamp(0.0, 1.0);
        let v = if self.exp && self.min > 0.0 { self.min * (self.max / self.min).powf(turn) } else { self.min + (self.max - self.min) * turn };
        if self.opts.is_empty() && self.smooth && self.unit != "st" { v } else { v.round() }
    }
    /// As people read it.
    pub fn show(&self, v: f32) -> String {
        if let Some(word) = self.opts.get(v.round().max(0.0) as usize) {
            return word.to_string();
        }
        match self.unit {
            "Hz" if v >= 1000.0 => format!("{:.2} kHz", v / 1000.0),
            "Hz" if v < 10.0 => format!("{v:.2} Hz"),
            "Hz" => format!("{v:.0} Hz"),
            "s" if v < 1.0 => format!("{:.0} ms", v * 1000.0),
            "s" => format!("{v:.2} s"),
            "%" => format!("{:.0}%", v * 100.0),
            "V" => format!("{v:+.2} V"),
            "st" => format!("{v:+.0} semitones"),
            "" if self.max - self.min > 20.0 => format!("{v:.0}"),
            "" => format!("{v:.2}"),
            unit => format!("{v:.1} {unit}"),
        }
    }
}

impl Def {
    pub fn counts(&self) -> Counts {
        let mut c = Counts::default();
        let mut add = |name: String, min: f32, max: f32, def: f32, exp: bool, unit, opts, smooth, held| c.params.push(Param { name, min, max, def, exp, unit, opts, smooth, held });
        for ctl in &self.ctls {
            match *ctl {
                Ctl::Knob { name, min, max, def, exp, unit, .. } => add(name.into(), min, max, def, exp, unit, &[], true, false),
                Ctl::Slider { name, min, max, def, unit } => add(name.into(), min, max, def, false, unit, &[], true, false),
                Ctl::Switch { name, opts, def } => add(name.into(), 0.0, opts.len() as f32 - 1.0, def as f32, false, "", opts, false, false),
                Ctl::Button { name } => add(name.into(), 0.0, 1.0, 0.0, false, "", &["OFF", "ON"], false, true),
                Ctl::Toggle { name, def } => add(name.into(), 0.0, 1.0, def as u8 as f32, false, "", &["OFF", "ON"], false, false),
                Ctl::Steps { name, n } => (0..n).for_each(|i| add(format!("{name} {}", i + 1), 0.0, 1.0, 0.0, false, "", &["OFF", "ON"], false, false)),
                _ => {}
            }
        }
        for ctl in &self.ctls {
            match *ctl {
                Ctl::In(name) => c.ins.push(name),
                Ctl::Out(name) => c.outs.push(name),
                Ctl::Led(_, tint) => c.leds.push(tint),
                Ctl::Well => c.wells += 1,
                _ => {}
            }
        }
        c
    }
}

/// A machine's clock: its own, or the one a cable brings it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Beat {
    /// Quarter notes since play was pressed.
    pub beat: f64,
    pub per_frame: f64,
    pub playing: bool,
    pub bpm: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub note: u8,
    pub on: bool,
    /// 0 to 1.
    pub vel: f32,
}

/// Everything a module sees for one block.
pub struct Io<'a> {
    pub sr: f32,
    pub ins: &'a [Buf],
    /// Which inputs have a cable, a bit each.
    pub plugged: u64,
    pub outs: &'a mut [Buf],
    pub p: &'a [f32],
    pub leds: &'a mut [f32],
    pub mem: &'a mut [f64; MEM],
    pub screen: &'a mut [f32; SCREEN],
    pub beat: Beat,
    pub notes: &'a [Note],
    /// Sound let out into the room from where the thing stands.
    pub air: &'a mut Buf,
    /// What a pair of headphones plugged in here hears.
    pub phones: &'a mut [Buf; 2],
    /// How far away the player is that this instrument listens to, in metres, and how high
    /// their hand is (for things played without touching them).
    pub near: [f32; 2],
    /// The cassettes in its wells.
    pub tapes: &'a [Option<Arc<Reel>>; WELLS],
    /// The song it was given to play.
    pub score: Option<&'a crate::score::Song>,
}

impl Io<'_> {
    #[inline]
    pub fn i(&self, n: usize, s: usize) -> f32 {
        self.ins[n][s]
    }
    #[inline]
    pub fn has(&self, n: usize) -> bool {
        self.plugged >> n & 1 == 1
    }
    /// The input, or `other` with nothing plugged in.
    #[inline]
    pub fn or(&self, n: usize, s: usize, other: f32) -> f32 {
        if self.has(n) { self.ins[n][s] } else { other }
    }
    #[inline]
    pub fn o(&mut self, n: usize, s: usize, v: f32) {
        self.outs[n][s] = v;
    }
    #[inline]
    pub fn sw(&self, n: usize) -> usize {
        (self.p[n].max(0.0) + 0.5) as usize
    }
    #[inline]
    pub fn on(&self, n: usize) -> bool {
        self.p[n] > 0.5
    }
    /// Light `n` as bright as `v`, falling slowly so short flashes are seen.
    #[inline]
    pub fn led(&mut self, n: usize, v: f32) {
        let old = self.leds[n];
        self.leds[n] = v.abs().min(1.0).max(old * 0.992);
    }
    /// Quarter notes at frame `s` of this block.
    #[inline]
    pub fn beat_at(&self, s: usize) -> f64 {
        self.beat.beat + if self.beat.playing { self.beat.per_frame * s as f64 } else { 0.0 }
    }
    /// The loudest an output was in this block.
    pub fn peak(&self, n: usize) -> f32 {
        (0..BLOCK).map(|s| self.outs[n][s].abs()).fold(0.0, f32::max)
    }
}

// ---- Writing entries -----------------------------------------------------------------------

pub fn def(key: &'static str, name: &'static str, group: Group, help: &'static str, ctls: &[Ctl], make: fn(&Make) -> Run) -> Def {
    Def { key, name, group, help, ctls: ctls.to_vec(), form: Form::Module, reel: None, strips: 0, time: Default::default(), make }
}

impl Def {
    pub fn deck(mut self, w: f32, h: f32) -> Self {
        self.form = Form::Deck { w, h };
        self
    }
    pub fn unit(mut self, u: u8) -> Self {
        self.form = Form::Unit { u };
        self
    }
    pub fn tape(mut self, tracks: usize, seconds: f32) -> Self {
        self.reel = Some((tracks, seconds));
        self
    }
    pub fn strips(mut self, n: u8) -> Self {
        self.strips = n;
        self
    }
}

pub const fn knob(name: &'static str, min: f32, max: f32, def: f32) -> Ctl {
    Ctl::Knob { name, min, max, def, exp: false, unit: "", big: false }
}
/// 0 to 1, shown in percent.
pub const fn amt(name: &'static str, def: f32) -> Ctl {
    Ctl::Knob { name, min: 0.0, max: 1.0, def, exp: false, unit: "%", big: false }
}
/// -1 to 1, shown in percent.
pub const fn att(name: &'static str, def: f32) -> Ctl {
    Ctl::Knob { name, min: -1.0, max: 1.0, def, exp: false, unit: "%", big: false }
}
pub const fn freq(name: &'static str, min: f32, max: f32, def: f32) -> Ctl {
    Ctl::Knob { name, min, max, def, exp: true, unit: "Hz", big: false }
}
pub const fn secs(name: &'static str, min: f32, max: f32, def: f32) -> Ctl {
    Ctl::Knob { name, min, max, def, exp: true, unit: "s", big: false }
}
pub const fn semi(name: &'static str, range: f32) -> Ctl {
    Ctl::Knob { name, min: -range, max: range, def: 0.0, exp: false, unit: "st", big: false }
}
pub const fn sw(name: &'static str, opts: &'static [&'static str], def: u8) -> Ctl {
    Ctl::Switch { name, opts, def }
}

impl Ctl {
    /// The one everybody reaches for.
    pub const fn big(self) -> Self {
        match self {
            Ctl::Knob { name, min, max, def, exp, unit, .. } => Ctl::Knob { name, min, max, def, exp, unit, big: true },
            other => other,
        }
    }
    pub const fn unit(self, unit: &'static str) -> Self {
        match self {
            Ctl::Knob { name, min, max, def, exp, big, .. } => Ctl::Knob { name, min, max, def, exp, unit, big },
            other => other,
        }
    }
}
