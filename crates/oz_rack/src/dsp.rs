//! The pieces modules are made of.

use crate::{BLOCK, Buf, C4};
use std::f32::consts::{PI, TAU};

pub use oz_core::quick::*;

/// Hertz of a pitch in volts.
#[inline]
pub fn hz(volts: f32) -> f32 {
    C4 * exp2(volts.clamp(-9.0, 9.0))
}

/// Soft clipping, close to `tanh` and much cheaper.
#[inline]
pub fn soft(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

#[inline]
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// How much of the way a one-pole goes in one frame.
#[inline]
pub fn pole(hz: f32, sr: f32) -> f32 {
    gone(TAU * hz.clamp(0.001, sr * 0.49) / sr)
}

/// The same from the seconds it takes to get two thirds there.
#[inline]
pub fn glide(seconds: f32, sr: f32) -> f32 {
    gone(1.0 / (seconds.max(1e-5) * sr))
}

/// Sine of a phase in turns.
#[inline]
pub fn sin1(phase: f32) -> f32 {
    // A parabola corrected once: within a tenth of a percent, no table.
    let x = (phase - floor(phase)) * 2.0 - 1.0;
    let y = 4.0 * x * (1.0 - x.abs());
    -(0.224 * (y * y.abs() - y) + y)
}

/// Rounds the step of a saw or pulse so it does not fold back.
#[inline]
pub fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Default)]
pub struct Phase(pub f32);

impl Phase {
    /// Moves on by `step` turns; true when it wraps.
    #[inline]
    pub fn step(&mut self, step: f32) -> bool {
        self.0 += step;
        if self.0 >= 1.0 || self.0 < 0.0 {
            self.0 -= floor(self.0);
            return true;
        }
        false
    }
    #[inline]
    pub fn sin(self) -> f32 {
        sin1(self.0)
    }
    #[inline]
    pub fn saw(self, dt: f32) -> f32 {
        2.0 * self.0 - 1.0 - blep(self.0, dt)
    }
    #[inline]
    pub fn pulse(self, dt: f32, width: f32) -> f32 {
        let fall = self.0 - width;
        let fall = if fall < 0.0 { fall + 1.0 } else { fall };
        (if self.0 < width { 1.0 } else { -1.0 }) + blep(self.0, dt) - blep(fall, dt)
    }
    #[inline]
    pub fn tri(self) -> f32 {
        1.0 - 4.0 * ((self.0 + 0.25).part() - 0.5).abs()
    }
}

/// White noise that every machine hears the same.
#[derive(Clone, Copy)]
pub struct Noise(pub u32);

impl Noise {
    pub fn new(seed: u64) -> Self {
        Self((seed as u32 ^ (seed >> 32) as u32).wrapping_mul(0x9E37_79B9) | 1)
    }
    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as i32 as f32 / 2_147_483_648.0
    }
    #[inline]
    pub fn unit(&mut self) -> f32 {
        self.next() * 0.5 + 0.5
    }
}

/// A number from 0 to 1 that depends only on `seed` and `n`: chance that is the same everywhere.
pub fn dice(seed: u64, n: u64) -> f32 {
    let mut z = seed.wrapping_add(n.wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_add(0xD1B5_4A32_D192_ED03);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / 16_777_216.0
}

/// One-pole low pass; `hp` is what it leaves.
#[derive(Clone, Copy, Default)]
pub struct One(pub f32);

impl One {
    #[inline]
    pub fn lp(&mut self, x: f32, k: f32) -> f32 {
        self.0 += (x - self.0) * k;
        self.0
    }
    #[inline]
    pub fn hp(&mut self, x: f32, k: f32) -> f32 {
        x - self.lp(x, k)
    }
}

/// Two-pole state-variable filter (trapezoidal, stable while swept).
#[derive(Clone, Copy, Default)]
pub struct Svf {
    a: f32,
    b: f32,
}

/// What one frame of [`Svf`] gives.
#[derive(Clone, Copy, Default)]
pub struct Bands {
    pub lp: f32,
    pub bp: f32,
    pub hp: f32,
}

impl Svf {
    /// `g` from [`svf_g`]; `k` is 2 (dull) down to 0 (ringing for ever).
    #[inline]
    pub fn run(&mut self, x: f32, g: f32, k: f32) -> Bands {
        let hp = (x - (g + k) * self.a - self.b) / (1.0 + g * (g + k));
        let bp = g * hp + self.a;
        let lp = g * bp + self.b;
        self.a = g * hp + bp;
        self.b = g * bp + lp;
        // (Keeps a wild sweep from running away without touching normal levels.)
        self.a = self.a.clamp(-60.0, 60.0);
        self.b = self.b.clamp(-60.0, 60.0);
        Bands { lp, bp, hp }
    }
}

#[inline]
pub fn svf_g(hz: f32, sr: f32) -> f32 {
    tan(PI * hz.clamp(8.0, sr * 0.45) / sr)
}

/// Four-pole low pass with a saturating loop.
#[derive(Clone, Copy, Default)]
pub struct Ladder {
    s: [f32; 4],
    last: f32,
}

impl Ladder {
    /// `g` from [`svf_g`], `res` 0 to about 1.1. Volts in, volts out; `taps` are the four stages.
    #[inline]
    pub fn run(&mut self, x: f32, g: f32, res: f32) -> [f32; 4] {
        let k = g / (1.0 + g);
        let mut v = soft((x - res * 4.0 * (self.last - x * 0.35 * res)) * 0.2) * 5.0;
        let mut taps = [0.0; 4];
        for (s, tap) in self.s.iter_mut().zip(&mut taps) {
            let d = (v - *s) * k;
            let y = d + *s;
            *s = y + d;
            v = y;
            *tap = y;
        }
        self.last = soft(v * 0.15) / 0.15;
        taps
    }
}

/// A delay line, read between frames.
pub struct Line {
    buf: Vec<f32>,
    at: usize,
}

impl Line {
    pub fn new(frames: usize) -> Self {
        Self { buf: vec![0.0; frames.max(8).next_power_of_two()], at: 0 }
    }
    pub fn seconds(seconds: f32, sr: f32) -> Self {
        Self::new((seconds * sr) as usize + 8)
    }
    #[inline]
    pub fn push(&mut self, x: f32) {
        self.at = (self.at + 1) & (self.buf.len() - 1);
        self.buf[self.at] = if x.is_finite() { x } else { 0.0 };
    }
    /// What was pushed `back` frames before the newest.
    #[inline]
    pub fn read(&self, back: f32) -> f32 {
        let mask = self.buf.len() - 1;
        let back = back.clamp(0.0, (mask - 2) as f32);
        let whole = back as usize;
        let part = back - whole as f32;
        let a = self.buf[(self.at + self.buf.len() - whole) & mask];
        let b = self.buf[(self.at + self.buf.len() - whole - 1) & mask];
        a + (b - a) * part
    }
    /// Adds what was pushed `back` frames before each of the newest [`BLOCK`], which slides by
    /// `slide` and gets louder by `swell` from one to the next.
    pub fn add(&self, back: f32, slide: f32, gain: f32, swell: f32, out: &mut Buf) {
        let mask = self.buf.len() - 1;
        if slide != 0.0 {
            for (s, o) in out.iter_mut().enumerate() {
                *o += self.read(back + slide * s as f32 + (BLOCK - 1 - s) as f32) * (gain + swell * s as f32);
            }
            return;
        }
        // Standing still, it is the same mix of every two neighbours.
        let back = back.clamp(0.0, (mask - BLOCK - 2) as f32);
        let whole = back as usize;
        let part = back - whole as f32;
        let from = self.at + self.buf.len() - whole - BLOCK;
        let some: [f32; BLOCK + 1] = std::array::from_fn(|s| self.buf[(from + s) & mask]);
        for s in 0..BLOCK {
            out[s] += (some[s + 1] + (some[s] - some[s + 1]) * part) * (gain + swell * s as f32);
        }
    }
    pub fn len(&self) -> usize {
        self.buf.len()
    }
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
    /// Smears sound without changing its colour.
    #[inline]
    pub fn allpass(&mut self, x: f32, frames: f32, g: f32) -> f32 {
        let old = self.read(frames - 1.0);
        let v = x - old * g;
        self.push(v);
        old + v * g
    }
}

/// Rises when a gate goes past a volt and a bit.
#[derive(Clone, Copy, Default)]
pub struct Edge(bool);

impl Edge {
    #[inline]
    pub fn rise(&mut self, v: f32) -> bool {
        let was = self.0;
        self.0 = if was { v > 0.6 } else { v > 1.2 };
        self.0 && !was
    }
    #[inline]
    pub fn high(self) -> bool {
        self.0
    }
}

/// Attack, decay, sustain, release, with curves that feel like capacitors.
#[derive(Clone, Copy, Default)]
pub struct Adsr {
    pub level: f32,
    rising: bool,
    gate: bool,
}

impl Adsr {
    /// `a`, `d`, `r` are per-frame steps from [`glide`]; the level goes from 0 to 1.
    #[inline]
    pub fn run(&mut self, gate: bool, again: bool, a: f32, d: f32, s: f32, r: f32) -> f32 {
        if (gate && !self.gate) || (gate && again) {
            self.rising = true;
        }
        self.gate = gate;
        if !gate {
            self.rising = false;
            self.level += (-0.001 - self.level) * r;
        } else if self.rising {
            self.level += (1.25 - self.level) * a * 1.6;
            if self.level >= 1.0 {
                self.level = 1.0;
                self.rising = false;
            }
        } else {
            self.level += (s - self.level) * d;
        }
        self.level = self.level.clamp(0.0, 1.0);
        self.level
    }
    pub fn idle(&self) -> bool {
        !self.gate && self.level < 1e-4
    }
}

/// Takes rumble and offset away.
#[derive(Clone, Copy, Default)]
pub struct Dc(f32, f32);

impl Dc {
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let y = x - self.0 + 0.9975 * self.1;
        self.0 = x;
        self.1 = y;
        y
    }
}

/// A room: eight delays feeding each other, darker with every turn.
pub struct Hall {
    lines: [Line; 8],
    damp: [One; 8],
    smear: [Line; 4],
    wob: Phase,
    sr: f32,
    /// What it was last asked for, and what follows from that.
    of: [f32; 3],
    dull: f32,
    keep: [f32; 8],
    long: [f32; 8],
    /// How far each line has drifted, and by how much more with each frame: asked for anew only
    /// every so often, as it is slow.
    drift: [f32; 8],
    slide: [f32; 8],
    count: u32,
}

impl Hall {
    pub fn new(sr: f32) -> Self {
        Self { lines: std::array::from_fn(|_| Line::seconds(0.32, sr)), damp: [One(0.0); 8], smear: std::array::from_fn(|_| Line::seconds(0.05, sr)), wob: Phase(0.0), sr, of: [f32::NAN; 3], dull: 0.0, keep: [0.0; 8], long: [0.0; 8], drift: [0.0; 8], slide: [0.0; 8], count: 0 }
    }
    /// `size` 0.1 to 1, `seconds` to fade 60 dB, `bright` in hertz. Returns left and right.
    #[inline]
    pub fn run(&mut self, l: f32, r: f32, size: f32, seconds: f32, bright: f32) -> [f32; 2] {
        const TIMES: [f32; 8] = [0.0891, 0.1013, 0.1153, 0.1319, 0.1491, 0.1669, 0.1831, 0.2033];
        const SMEAR: [f32; 4] = [0.0047, 0.0112, 0.0071, 0.0169];
        const DRIFTS: u32 = 32;
        if self.count == 0 {
            self.count = DRIFTS;
            self.wob.step(0.31 / self.sr * DRIFTS as f32);
            for i in 0..8 {
                let goal = sin1(self.wob.0 + i as f32 * 0.125) * 0.00035 * self.sr;
                self.slide[i] = (goal - self.drift[i]) / DRIFTS as f32;
            }
        }
        self.count -= 1;
        if self.of != [size, seconds, bright] {
            self.of = [size, seconds, bright];
            self.dull = pole(bright, self.sr);
            // (-60 dB after `seconds`.)
            self.long = TIMES.map(|t| t * (0.12 + 0.88 * size) * self.sr);
            self.keep = TIMES.map(|t| exp2(-6.9078 * std::f32::consts::LOG2_E * t * (0.12 + 0.88 * size) / seconds.max(0.05)));
        }
        let k = self.dull;
        let mut x = [l, r];
        for (i, line) in self.smear.iter_mut().enumerate() {
            x[i & 1] = line.allpass(x[i & 1], SMEAR[i] * self.sr * (0.5 + size * 0.5), 0.62);
        }
        let mut v = [0.0; 8];
        let mut sum = 0.0;
        for i in 0..8 {
            self.drift[i] += self.slide[i];
            let y = self.lines[i].read(self.long[i] + self.drift[i]);
            v[i] = self.damp[i].lp(y, k) * self.keep[i];
            sum += v[i];
        }
        let sum = sum * 0.25;
        for i in 0..8 {
            self.lines[i].push(x[i & 1] * 0.5 + v[i] - sum);
        }
        [(v[0] + v[2] - v[4] + v[6]) * 0.7, (v[1] - v[3] + v[5] + v[7]) * 0.7]
    }
}

/// Chromatic distance from C of a scale's notes.
pub const SCALES: &[(&str, &[u8])] = &[
    ("CHROM", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ("MAJOR", &[0, 2, 4, 5, 7, 9, 11]),
    ("MINOR", &[0, 2, 3, 5, 7, 8, 10]),
    ("DORIAN", &[0, 2, 3, 5, 7, 9, 10]),
    ("PENTA", &[0, 3, 5, 7, 10]),
    ("MAJ PEN", &[0, 2, 4, 7, 9]),
    ("BLUES", &[0, 3, 5, 6, 7, 10]),
    ("WHOLE", &[0, 2, 4, 6, 8, 10]),
];

/// The nearest note of a scale, in volts.
pub fn quantize(volts: f32, scale: usize, root: f32) -> f32 {
    let notes = SCALES[scale.min(SCALES.len() - 1)].1;
    let root = root.round();
    let semi = volts * 12.0 - root;
    let octave = (semi / 12.0).floor();
    let within = semi - octave * 12.0;
    let mut best = 0.0;
    let mut gap = f32::MAX;
    for n in notes.iter().map(|n| *n as f32).chain([12.0]) {
        if (n - within).abs() < gap {
            (best, gap) = (n, (n - within).abs());
        }
    }
    (octave * 12.0 + best + root) / 12.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pitch_volt_is_an_octave_and_the_sine_is_one() {
        assert!((hz(1.0) - 2.0 * C4).abs() < 0.01);
        for i in 0..100 {
            let p = i as f32 / 100.0;
            assert!((sin1(p) - (p * TAU).sin()).abs() < 0.002, "{p}");
        }
    }

    #[test]
    fn notes_snap_to_the_scale() {
        assert_eq!(quantize(1.0 / 12.0 * 0.9, 1, 0.0), 0.0);
        assert!((quantize(1.0 / 12.0 * 3.2, 2, 0.0) - 0.25).abs() < 1e-5);
        assert!((quantize(-0.02, 1, 0.0)).abs() < 1e-5);
        assert!((quantize(0.98, 4, 0.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn a_hall_dies_away() {
        let mut hall = Hall::new(48_000.0);
        let mut late = 0.0f32;
        for i in 0..96_000 {
            let x = if i < 100 { 1.0 } else { 0.0 };
            let [l, r] = hall.run(x, x, 0.6, 0.8, 6000.0);
            if i > 90_000 {
                late = late.max(l.abs()).max(r.abs());
            }
        }
        assert!(late < 0.001, "{late}");
    }
}

/// Tiny numbers that never quite reach zero make a processor crawl; this rounds them off, on this thread.
pub fn no_dust() {
    #[cfg(target_arch = "x86_64")]
    #[allow(deprecated)]
    // SAFETY: only sets how this thread rounds very small numbers.
    unsafe {
        use std::arch::x86_64::{_mm_getcsr, _mm_setcsr};
        _mm_setcsr(_mm_getcsr() | 0x8040);
    }
}
