//! What sound effects are made of: decaying tones, bells, moving noise, and the place they
//! are heard in.

use crate::song::RATE;
use oz_core::rng::Rng;
use std::f32::consts::TAU;

pub struct Mix {
    pub out: Vec<f32>,
    pub rng: Rng,
}

impl Mix {
    pub fn new(seconds: f32) -> Self {
        Self { out: vec![0.0; (seconds * RATE as f32) as usize], rng: Rng::new(9) }
    }

    pub fn each(&mut self, from: f32, f: impl Fn(f32, f32) -> f32) {
        let start = (from * RATE as f32) as usize;
        let step = 1.0 / RATE as f32;
        for (i, o) in self.out.iter_mut().enumerate().skip(start) {
            let noise = self.rng.range(-1.0, 1.0);
            *o += f((i - start) as f32 * step, noise);
        }
    }

    /// A struck thing: tones dying at their own speeds.
    pub fn strike(&mut self, from: f32, gain: f32, tones: &[(f32, f32, f32)]) {
        for (hz, level, decay) in tones.iter().copied() {
            self.each(from, |t, _| (TAU * hz * t).sin() * level * gain * (-t * decay).exp() * (t * 2500.0).min(1.0));
        }
    }

    pub fn bell(&mut self, from: f32, hz: f32, gain: f32, decay: f32) {
        self.each(from, |t, _| {
            let m = (TAU * hz * 2.76 * t).sin() * 1.4 * (-t * decay * 2.5).exp();
            (TAU * hz * t + m).sin() * gain * (-t * decay).exp() * (t * 900.0).min(1.0)
        });
    }

    /// Noise through a moving window: `centre(t)` in hertz.
    pub fn sweep(&mut self, from: f32, gain: impl Fn(f32) -> f32, centre: impl Fn(f32) -> f32, ring: f32) {
        let start = (from * RATE as f32) as usize;
        let (mut low, mut band) = (0.0, 0.0);
        for i in start..self.out.len() {
            let t = (i - start) as f32 / RATE as f32;
            let noise = self.rng.range(-1.0, 1.0);
            let f = 2.0 * (std::f32::consts::PI * (centre(t).max(20.0) / RATE as f32).min(0.16)).sin();
            let high = noise - low - ring * band;
            band += f * high;
            low += f * band;
            self.out[i] += band * gain(t);
        }
    }
}

/// Where a sound happens: the first echoes off what is near, then a short tail, wider than it began.
pub fn space(dry: &[f32], wet: f32, tail: f32) -> Vec<f32> {
    let n = dry.len() + (tail * RATE as f32) as usize;
    let early = [(311usize, 0.42, -0.8), (557, 0.34, 0.7), (839, 0.26, -0.4), (1_153, 0.20, 0.5)];
    let sizes = [1_123usize, 1_289, 1_433, 1_609];
    let mut lines = sizes.map(|n| vec![0.0f32; n]);
    let (mut at, mut low) = ([0usize; 4], [0.0f32; 4]);
    let feed = 10f32.powf(-3.0 * 1_360.0 / RATE as f32 / tail.max(0.05));
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let x = |back: usize| i.checked_sub(back).and_then(|i| dry.get(i)).copied().unwrap_or(0.0);
        let (mut l, mut r) = (x(0), x(0));
        for (back, k, pan) in early {
            let v = x(back) * k * wet;
            l += v * (0.5 - pan * 0.5);
            r += v * (0.5 + pan * 0.5);
        }
        for j in 0..4 {
            low[j] += (lines[j][at[j]] - low[j]) * 0.45;
        }
        let taps = low;
        let sum = taps.iter().sum::<f32>() * 0.5;
        for j in 0..4 {
            lines[j][at[j]] = x(0) * 0.4 + (taps[j] - sum) * feed;
            at[j] = (at[j] + 1) % sizes[j];
        }
        l += (taps[0] - taps[2]) * wet;
        r += (taps[1] - taps[3]) * wet;
        let end = ((n - i) as f32 / (RATE as f32 * 0.03)).min(1.0);
        // Loud ones lean into it instead of breaking.
        out.extend([l, r].map(|v| (v * 1.15).tanh() * 0.92 * end));
    }
    out
}

pub const C5: f32 = 523.25;

pub fn semis(n: f32) -> f32 {
    C5 * (n / 12.0).exp2()
}
