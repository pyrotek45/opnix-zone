//! Every machine's own clock. As in life each has its own tempo and its own play button, and two of
//! them are together only if a cable makes them so: from a clock, or from the SYNC OUT of one into
//! the SYNC of the next. What comes in there is counted in sixteenths. A machine that hears another's
//! clock is exactly where that one is; with anything else (a slow wave, a tape) it counts the ticks.

use crate::{BLOCK, Buf, def::{Beat, Ctl, Def, Form}, face::face};

/// What the jacks are called.
pub const SYNC: &str = "SYNC";
pub const SYNC_OUT: &str = "SYNC OUT";

/// What time is to a module.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Time {
    /// Nothing.
    #[default]
    None,
    /// It has a tempo, and is always running: an echo in time, a light that blinks.
    Tempo,
    /// It plays by itself once it is told to.
    Runs,
    /// It has buttons of its own to run by, and minds a clock only if there is a cable from one.
    Waits,
}

impl Time {
    /// Whether it has a tempo that can be set.
    pub fn has_tempo(self) -> bool {
        matches!(self, Time::Tempo | Time::Runs)
    }
    pub fn runs(self) -> bool {
        self == Time::Runs
    }
}

const RUNS: [&str; 20] = [
    "studio", "divide", "seq8", "trig16", "euclid", "loopluck", "arp", "switch4", "life", "song", "cvrec", "boomer", "crunchbox", "rhythmbox", "circles", "loopads", "acidbox", "groovebox", "beatbox", "computer",
];
const WAITS: [&str; 1] = ["fourtrack"];

/// Asked once for every module while the catalogue is made (`Def::time` is the answer).
pub(crate) fn of(d: &Def) -> Time {
    if RUNS.contains(&d.key) { Time::Runs } else if WAITS.contains(&d.key) { Time::Waits } else if TEMPO.contains(&d.key) { Time::Tempo } else { Time::None }
}

/// Echoes, wobbles and lights that go with the music.
const TEMPO: [&str; 19] = [
    "delay", "stutter", "tremolo", "looper", "lfo", "wobble", "lights", "leadbox", "siren", "musicbox", "guitar", "bassguitar", "u_pump", "x_echo", "pd_wah", "pd_shake", "spot", "laser", "tubes",
];

/// Gives a module the jacks to keep time by, unless it has a CLOCK to step it already.
pub(crate) fn jacks(d: &mut Def) {
    let clocked = d.ctls.iter().any(|c| matches!(c, Ctl::In("CLOCK")));
    if d.time == Time::None || clocked || d.key == "studio" {
        return;
    }
    let wide = face(d).w;
    d.ctls.push(Ctl::In(SYNC));
    // (In a rack a wider one would run into its neighbour where people have put it already.)
    if matches!(d.form, Form::Module) && face(d).w > wide {
        d.ctls.pop();
        return;
    }
    if d.time.runs() && !matches!(d.form, Form::Module) {
        d.ctls.push(Ctl::Out(SYNC_OUT));
    }
}

/// How many sixteenths a tick of a clock's output is counted as, by its name: a machine synced to
/// eighths goes half as fast. None for what is no clock.
pub fn ticks(name: &str) -> Option<f64> {
    Some(match name { "1/4" => 0.25, "1/8" => 0.5, "1/8 T" => 0.75, "1/16" | SYNC_OUT => 1.0, "1/32" => 2.0, "BAR" => 1.0 / 16.0, _ => return None })
}

/// What the ticks of `from` are to who follows them; `swing`: how late every other one is, 0 to 1.
pub fn followed(from: Beat, ticks: f64, swing: f32) -> Beat {
    let late = swing.clamp(0.0, 1.0) as f64 * 0.33;
    let warp = |beat: f64| {
        let b = beat * 4.0 * ticks;
        if late < 1e-6 { return b * 0.25; }
        let pair = (b * 0.5).floor() * 2.0;
        let p = b - pair;
        (pair + if p < 1.0 + late { p / (1.0 + late) } else { 1.0 + (p - 1.0 - late) / (1.0 - late) }) * 0.25
    };
    let beat = warp(from.beat);
    let per_frame = if late < 1e-6 { from.per_frame * ticks } else { (warp(from.beat + from.per_frame * BLOCK as f64) - beat) / BLOCK as f64 };
    Beat { beat, per_frame, bpm: from.bpm * ticks as f32, ..from }
}

/// Counts ticks that come in as a voltage.
#[derive(Clone, Copy, Debug)]
pub struct Pulse {
    high: bool,
    /// Ticks so far, from nought; -1 while nothing comes.
    count: i64,
    /// Frames since the last one, and between the last two.
    age: f64,
    apart: f64,
    known: bool,
}

impl Default for Pulse {
    fn default() -> Self {
        Self { high: false, count: -1, age: 0.0, apart: 6000.0, known: false }
    }
}

/// How near the next tick time comes before that has been heard.
const NEARLY: f64 = 0.2499;

impl Pulse {
    /// Where the music is in this block, as far as the ticks in it tell.
    pub fn follow(&mut self, input: &Buf, sr: f32) -> Beat {
        let edge = input.iter().position(|v| { let up = *v > if self.high { 0.5 } else { 1.5 }; let new = up && !self.high; self.high = up; new });
        // (More than one in a block would be a tone, not a clock.)
        self.high = input[BLOCK - 1] > if self.high { 0.5 } else { 1.5 };
        let mut now = Beat { playing: true, ..Beat::default() };
        if let Some(e) = edge {
            let apart = self.age + e as f64;
            if self.count >= 0 {
                (self.apart, self.known) = (apart.max(BLOCK as f64), true);
            }
            self.count += 1;
            now.per_frame = 0.25 / self.apart;
            now.beat = self.count as f64 * 0.25 - now.per_frame * e as f64;
            self.age = (BLOCK - e) as f64;
        } else {
            let patience = if self.known { self.apart * 2.5 } else { sr as f64 * 4.0 };
            if self.count < 0 || self.age > patience {
                *self = Self { high: self.high, apart: self.apart, ..Self::default() };
                return Beat { bpm: (15.0 * sr as f64 / self.apart) as f32, ..Beat::default() };
            }
            let gone = (self.age * 0.25 / self.apart).min(NEARLY);
            now.per_frame = (0.25 / self.apart).min((NEARLY - gone) / BLOCK as f64);
            now.beat = self.count as f64 * 0.25 + gone;
            self.age += BLOCK as f64;
        }
        now.bpm = (15.0 * sr as f64 / self.apart) as f32;
        now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_counted_and_nothing_runs_ahead_of_them() {
        let (mut p, sr) = (Pulse::default(), 48_000.0);
        let at = |f: usize| if f < 48_000 * 2 && f % 6000 < 600 { 8.0 } else { 0.0 };
        let (mut last, mut steps) = (-1.0f64, Vec::new());
        for block in 0..48_000 * 3 / BLOCK {
            let b = p.follow(&std::array::from_fn(|s| at(block * BLOCK + s)), sr);
            for s in 0..BLOCK {
                if !b.playing { continue }
                let step = ((b.beat + b.per_frame * s as f64) * 4.0 + 1e-6).floor();
                if step != last && step >= 0.0 { steps.push((step as i64, block * BLOCK + s)); last = step }
            }
        }
        // Sixteen ticks in two seconds, each on its frame, and then it stops.
        assert_eq!(steps, (0..16).map(|n| (n, n as usize * 6000)).collect::<Vec<_>>());
        assert!(!p.follow(&[0.0; BLOCK], sr).playing);
        assert!((p.follow(&[0.0; BLOCK], sr).bpm - 120.0).abs() < 0.5);
    }

    #[test]
    fn a_swung_clock_is_late_on_every_other_step() {
        let b = |beat: f64| followed(Beat { beat, per_frame: 1e-5, playing: true, bpm: 120.0 }, 1.0, 1.0).beat;
        assert!((b(0.5) - 0.5).abs() < 1e-9 && b(0.25) < 0.25 && (b(0.25 * 1.33) - 0.25).abs() < 1e-9);
        assert!((followed(Beat { beat: 2.0, ..Beat::default() }, 0.5, 0.0).beat - 1.0).abs() < 1e-12);
    }
}
