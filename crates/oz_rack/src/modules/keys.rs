//! Instruments: things with keys, pads, bars and strings that stand in the room.
//!
//! The ones that would be heard without a cable (a piano, a drum kit, a marimba) let their sound
//! out into the room; the rest need a speaker, though most have a small one inside.

use super::kit::*;

/// Shares voices out among held keys: a free one, or the oldest.
pub(super) struct Pool<const N: usize> {
    note: [u8; N],
    pub held: [bool; N],
    age: [u32; N],
    pub vel: [f32; N],
    pub hit: [bool; N],
    clock: u32,
}

impl<const N: usize> Pool<N> {
    pub fn new() -> Self {
        Self { note: [60; N], held: [false; N], age: [0; N], vel: [0.0; N], hit: [false; N], clock: 0 }
    }
    pub fn take(&mut self, notes: &[Note]) {
        self.hit = [false; N];
        for n in notes {
            self.clock += 1;
            if n.on {
                let v = (0..N).find(|v| self.note[*v] == n.note && self.held[*v]).or_else(|| (0..N).filter(|v| !self.held[*v]).min_by_key(|v| self.age[*v])).or_else(|| (0..N).min_by_key(|v| self.age[*v])).unwrap_or(0);
                self.note[v] = n.note;
                self.vel[v] = n.vel;
                self.held[v] = true;
                self.hit[v] = true;
                self.age[v] = self.clock;
            } else {
                for v in 0..N {
                    if self.note[v] == n.note && self.held[v] {
                        self.held[v] = false;
                        self.age[v] = self.clock;
                    }
                }
            }
        }
    }
    pub fn volts(&self, v: usize) -> f32 {
        (self.note[v] as f32 - 60.0) / 12.0
    }
}

/// Sixteen drums for the machines that carry their own.
pub struct Drum {
    t: f32,
    vel: f32,
    ph: [Phase; 4],
    n: Noise,
    f: [Svf; 2],
    lvl: One,
    /// For how long nothing has been heard of it.
    faint: f32,
}

impl Drum {
    pub fn new(seed: u64) -> Self {
        Self { t: 99.0, vel: 0.0, ph: [Phase(0.0); 4], n: Noise::new(seed), f: [Svf::default(); 2], lvl: One(0.0), faint: 0.0 }
    }
    pub fn hit(&mut self, vel: f32) {
        self.t = 0.0;
        self.faint = 0.0;
        self.vel = vel;
        self.ph[0].0 = 0.0;
    }
    /// Silent at once, as an open hat is when the pedal comes down.
    pub fn hush(&mut self) {
        self.t = 99.0;
    }
    /// `real`: 0 a machine, 1 wood and skin.
    #[inline]
    pub fn run(&mut self, kind: usize, sr: f32, tune: f32, real: f32) -> f32 {
        if self.t > 6.0 {
            return 0.0;
        }
        let dt = 1.0 / sr;
        self.t += dt;
        let t = self.t;
        let d = |k: f32| (-t * k).fade();
        let w = self.n.next();
        let mut osc = |n: usize, hz: f32| {
            self.ph[n].step((hz * tune * dt).min(0.45));
            self.ph[n]
        };
        let y = match kind {
            0 => osc(0, mix(47.0, 58.0, real) * (d(38.0) * 2.4).two()).sin() * d(mix(6.5, 11.0, real)) * 1.3 + w * d(300.0) * 0.5 * (0.4 + real),
            1 => osc(0, 188.0 * (1.0 + d(60.0) * 0.5)).sin() * d(24.0) * 0.6 + self.f[0].run(w, svf_g(mix(3600.0, 2400.0, real) * tune, sr), 0.9).bp * d(mix(17.0, 11.0, real)) * 1.1,
            2 | 3 | 9 | 10 | 12 => {
                let mut m = 0.0;
                for (n, f) in [521.0, 807.0, 1163.0, 1489.0].into_iter().enumerate() {
                    m += if osc(n, f * 2.7).0 < 0.5 { 0.25 } else { -0.25 };
                }
                let (hz, fall, noise) = match kind { 2 => (8800.0, 52.0, 0.6), 3 => (8200.0, 7.5, 0.6), 9 => (4600.0, 2.0, 0.9), 10 => (6200.0, 3.2, 0.4), _ => (6200.0, 38.0, 1.0) };
                let x = self.f[0].run(m * (1.0 - noise) + w * noise, svf_g(hz, sr), 0.8).hp;
                let env = if kind == 12 { (t * 45.0).min(1.0) * d(fall) } else { d(fall) };
                x * env * if kind == 9 || kind == 10 { 0.75 } else { 0.85 } + if kind == 10 { self.ph[2].sin() * d(26.0) * 0.2 } else { 0.0 }
            }
            4 => {
                let k = (t / 0.011).min(3.0).down();
                let s = t - k * 0.011;
                self.f[0].run(w, svf_g(1150.0 * tune, sr), 0.6).bp * if k < 3.0 { (-s * 240.0).fade() } else { (-s * 22.0).fade() } * 1.5
            }
            5..=7 => {
                let f = [88.0, 128.0, 180.0][kind - 5];
                osc(0, f * (1.0 + d(22.0) * 0.45)).sin() * d(mix(7.5, 6.0, real)) + osc(1, f * 1.59).sin() * d(18.0) * 0.3 + w * d(70.0) * 0.25
            }
            8 => self.f[0].run(if t < 0.0012 { w + 1.0 } else { 0.0 }, svf_g(1700.0 * tune, sr), 0.09).bp * 1.6,
            11 => self.f[0].run(if osc(0, 562.0).0 < 0.5 { 0.5 } else { -0.5 } + if osc(1, 845.0).0 < 0.5 { 0.5 } else { -0.5 }, svf_g(1500.0 * tune, sr), 0.6).bp * d(14.0),
            13 => osc(0, 240.0 * (1.0 + d(40.0) * 0.25)).sin() * d(11.0) + self.f[0].run(w, svf_g(900.0, sr), 0.4).bp * d(60.0) * 0.6,
            14 => osc(0, 160.0 * (d(16.0) * 4.0).two()).sin() * d(13.0),
            _ => soft(osc(0, 41.0 * (1.0 + d(30.0))).sin() * 1.8) * d(2.2),
        };
        let v = self.lvl.lp(self.vel, 0.3);
        // (Most are over in a tenth of a second, and then cost nothing.)
        self.faint = if (y * v).abs() > 2e-5 { 0.0 } else { self.faint + dt };
        if self.faint > 0.03 {
            self.t = 99.0;
        }
        soft(y * v * 1.1)
    }
}

const FIVE: [f32; 5] = [0.0, 3.0, 5.0, 7.0, 10.0];

pub fn all() -> Vec<Def> {
    let grid: Vec<Ctl> = ["KICK", "SNARE", "HAT", "OPEN", "CLAP", "TOM", "RIM", "PERC"].into_iter().map(|n| steps(n, 16)).collect();
    vec![
        def("keys", "KEYBOARD", Keys, "Four octaves that make no sound of their own: they play whatever you patch them to. MONO follows the last key, POLY gives four keys a pitch and gate each.", &[
            sw("MODE", &["MONO", "POLY"], 0), knob("OCTAVE", -3.0, 3.0, 0.0).unit("st"), secs("GLIDE", 0.001, 1.0, 0.001), tog("HOLD", false), amt("BEND", 0.0), out("PITCH"), out("GATE"), out("FORCE"), out("PITCH 2"), out("GATE 2"), out("PITCH 3"), out("GATE 3"), out("PITCH 4"), out("GATE 4"), Ctl::Keys { from: 36, n: 49 },
        ], |mk| {
            let sr = mk.sr;
            let mut held: [u8; 16] = [0; 16];
            let (mut n, mut pool, mut now, mut goal, mut again, mut vel) = (0usize, Pool::<4>::new(), [0.0f32; 4], [0.0f32; 4], [0.0f32; 4], 0.0f32);
            let mut latched = false;
            Box::new(move |io| {
                let poly = io.sw(0) == 1;
                pool.take(io.notes);
                for e in io.notes {
                    if let Some(i) = held[..n].iter().position(|k| *k == e.note) { held.copy_within(i + 1..n, i); n -= 1 }
                    if e.on && n < 16 { held[n] = e.note; n += 1; vel = e.vel; again[0] = 0.002 * sr; latched = true }
                }
                let up = io.p[1].near() + io.p[4];
                if poly { for v in 0..4 { goal[v] = pool.volts(v) + up; if pool.hit[v] { again[v] = 0.002 * sr; vel = pool.vel[v] } } } else if n > 0 { goal[0] = (held[n - 1] as f32 - 60.0) / 12.0 + up }
                if !io.on(3) { latched = false }
                let k = if io.p[2] < 0.0015 { 1.0 } else { glide(io.p[2] * 0.4, sr) };
                for s in 0..BLOCK {
                    for v in 0..4 {
                        now[v] += (goal[v] - now[v]) * k;
                        again[v] -= 1.0;
                        let on = if poly { pool.held[v] } else { v == 0 && (n > 0 || latched) };
                        let (p, g) = if v == 0 { (0, 1) } else { (v * 2 + 1, v * 2 + 2) };
                        io.o(p, s, now[v]);
                        io.o(g, s, if on && again[v] <= 0.0 { GATE } else { 0.0 });
                    }
                    io.o(2, s, vel * 8.0);
                }
            })
        }).deck(28.4, 7.4),
        def("stage", "STAGE PIANO", Keys, "An electric piano: tines struck by hammers, warm when you play softly, barking when you do not.", &[
            amt("BARK", 0.45), amt("BELL", 0.35), secs("RING", 0.5, 8.0, 3.0), amt("TREMOLO", 0.3), freq("SPEED", 0.5, 10.0, 4.5), amt("CHORUS", 0.3), knob("LEVEL", 0.0, 1.5, 0.9), amt("SPEAKER", 0.4), out("LEFT"), out("RIGHT"), Ctl::Keys { from: 36, n: 61 },
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const N: usize = 10;
            let (mut p, mut t, mut a, mut c, mut m, mut b) = (Pool::<N>::new(), [99.0f32; N], [One(0.0); N], [Phase(0.0); N], [Phase(0.0); N], [Phase(0.0); N]);
            let (mut lfo, mut ch, mut d) = (Phase(0.0), Phase(0.0), Line::seconds(0.04, sr));
            Box::new(move |io| {
                p.take(io.notes);
                let damp = glide(0.07, sr);
                for v in 0..N { if p.hit[v] { t[v] = 0.0 } }
                for s in 0..BLOCK {
                    lfo.step(io.p[4] * inv);
                    ch.step(0.55 * inv);
                    let mut sum = 0.0;
                    for v in 0..N {
                        if t[v] > 20.0 { continue }
                        t[v] += inv;
                        let f = hz(p.volts(v)) * inv;
                        c[v].step(f);
                        m[v].step(f);
                        b[v].step((f * 14.02).min(0.45));
                        let low = 1.0 / (1.0 + p.volts(v).max(0.0) * 0.5);
                        let vel = p.vel[v];
                        let env = (-t[v] * 2.4 / (io.p[2] * low)).fade() * (0.25 + 0.75 * vel);
                        let goal = if p.held[v] || t[v] < 0.02 { env } else { 0.0 };
                        let g = if goal > a[v].0 { a[v].lp(goal, 0.03) } else { a[v].lp(goal, damp) };
                        if !p.held[v] && g < 1e-4 && t[v] > 0.1 { t[v] = 99.0 }
                        let bark = io.p[0] * vel * vel * 0.36 * (-t[v] * 2.2).fade() + 0.03;
                        let bell = b[v].sin() * io.p[1] * vel * 0.3 * (-t[v] * 11.0).fade();
                        sum += (sin1(c[v].0 + m[v].sin() * bark) + bell) * g;
                    }
                    let x = soft(sum * 0.42) * 5.2 * io.p[6];
                    d.push(x);
                    let wet = |q: f32| d.read((0.012 + sin1(q) * 0.0022) * sr);
                    let l = x + (wet(ch.0) - x * 0.3) * io.p[5] * 0.7;
                    let r = x + (wet(ch.0 + 0.25) - x * 0.3) * io.p[5] * 0.7;
                    let w = lfo.sin() * io.p[3] * 0.6;
                    io.o(0, s, l * (1.0 - w));
                    io.o(1, s, r * (1.0 + w));
                    io.air[s] = x * io.p[7] * 0.16;
                }
            })
        }).deck(34.4, 7.4),
        def("poly", "NIGHT POLY", Keys, "Eight warm voices with a filter each. Pads, brass, basses, bells: it does what a big old synth does, in tune.", &[
            sw("WAVE", &["SAW", "PULSE", "BOTH", "SOFT"], 2), amt("DETUNE", 0.3), amt("SUB", 0.3), freq("CUTOFF", 60.0, 14000.0, 900.0).big(), amt("RESONANCE", 0.2), amt("ENVELOPE", 0.45), secs("ATTACK", 0.002, 5.0, 0.01), secs("DECAY", 0.02, 6.0, 0.6), amt("SUSTAIN", 0.6), secs("RELEASE", 0.01, 8.0, 0.5), amt("ENSEMBLE", 0.5), knob("LEVEL", 0.0, 1.5, 0.8), amt("SPEAKER", 0.3), inp("CUTOFF"), inp("PITCH"), out("LEFT"), out("RIGHT"), Ctl::Keys { from: 36, n: 61 },
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const N: usize = 8;
            let (mut p, mut a, mut o, mut f) = (Pool::<N>::new(), [Adsr::default(); N], [[Phase(0.0), Phase(0.4), Phase(0.7)]; N], [Ladder::default(); N]);
            let (mut d, mut ch, mut pw) = ([Line::seconds(0.05, sr), Line::seconds(0.05, sr)], Phase(0.0), Phase(0.0));
            Box::new(move |io| {
                p.take(io.notes);
                let (at, de, re) = (glide(io.p[6], sr), glide(io.p[7] * 0.4, sr), glide(io.p[9] * 0.4, sr));
                let mut again = p.hit;
                let up = io.i(0, 0);
                // How far its waves are apart, and where each voice is: worked out once a block, or
                // for each frame where something bends the pitch.
                let det = io.p[1] * io.p[1] * 0.02 + 0.0006;
                let bent = io.has(1);
                let step = |base: f32| [(hz(base + det) * inv).min(0.4), (hz(base - det) * inv).min(0.4), (hz(base - 1.0) * inv).min(0.4)];
                let bases: [f32; N] = std::array::from_fn(|v| p.volts(v) + (v as f32 - 3.5) * 0.0004);
                let steps = bases.map(step);
                let (wave, mut cuts) = (io.sw(0), [0.0f32; N]);
                for s in 0..BLOCK {
                    ch.step(0.43 * inv);
                    pw.step(0.21 * inv);
                    let mut sum = [0.0f32; 2];
                    for v in 0..N {
                        if a[v].idle() && !p.held[v] { continue }
                        let e = a[v].run(p.held[v], again[v], at, de, io.p[8], re);
                        again[v] = false;
                        let base = bases[v] + io.i(1, s);
                        let [x, y, z] = if bent { step(base) } else { steps[v] };
                        o[v][0].step(x);
                        o[v][1].step(y);
                        o[v][2].step(z);
                        let w = 0.5 + pw.sin() * 0.25;
                        let q = match wave { 0 => o[v][0].saw(x) + o[v][1].saw(y), 1 => o[v][0].pulse(x, w) + o[v][1].pulse(y, 1.0 - w), 2 => o[v][0].saw(x) + o[v][1].pulse(y, w), _ => o[v][0].tri() * 1.4 + o[v][1].sin() } + o[v][2].pulse(z, 0.5) * io.p[2];
                        // (Its filter follows twelve thousand times a second, which is as smooth as can be heard.)
                        if s & 3 == 0 || cuts[v] == 0.0 {
                            cuts[v] = svf_g(io.p[3] * (e * io.p[5] * 5.0 * (0.5 + p.vel[v] * 0.5) + up * 0.5 + base * 0.35).clamp(-6.0, 8.0).two(), sr);
                        }
                        let t = f[v].run(q * 2.2, cuts[v], io.p[4] * 1.02);
                        let y = t[3] * e * (0.35 + 0.65 * p.vel[v]);
                        let pan = 0.5 + (v as f32 - 3.5) * 0.06;
                        sum[0] += y * (1.0 - pan);
                        sum[1] += y * pan;
                    }
                    for c in 0..2 {
                        let x = soft(sum[c] * 0.22) * 5.4 * io.p[11];
                        d[c].push(x);
                        let q = ch.0 + c as f32 * 0.5;
                        let wet = d[c].read((0.011 + sin1(q) * 0.0019) * sr) + d[1 - c].read((0.017 + sin1(q * 1.0 + 0.33) * 0.0024) * sr);
                        sum[c] = x * (1.0 - io.p[10] * 0.35) + wet * io.p[10] * 0.5;
                        io.o(c, s, sum[c]);
                    }
                    io.air[s] = (sum[0] + sum[1]) * io.p[12] * 0.08;
                }
            })
        }).deck(34.4, 8.4),
        def("piano", "UPRIGHT PIANO", Keys, "Strings, hammers and wood. It fills the room by itself; its two microphones can go to the tape.", &[
            amt("LID", 0.6), amt("SOFT", 0.2), tog("PEDAL", false), knob("MICS", 0.0, 2.0, 1.0), out("MIC L"), out("MIC R"), Ctl::Keys { from: 28, n: 73 },
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const N: usize = 14;
            const H: usize = 9;
            let (mut p, mut t, mut ph, mut amp, mut damp, mut n, mut thump) = (Pool::<N>::new(), [99.0f32; N], [[Phase(0.0); H]; N], [[0.0f32; H]; N], [1.0f32; N], Noise::new(mk.seed), One(0.0));
            let mut hall = [Line::seconds(0.03, sr), Line::seconds(0.03, sr)];
            let mut fade = [[1.0f32; H]; N];
            let mut step = [[0.0f32; H]; N];
            Box::new(move |io| {
                p.take(io.notes);
                let bright = 0.5 + io.p[0] * 0.8 - io.p[1] * 0.6;
                for v in 0..N {
                    if !p.hit[v] { continue }
                    t[v] = 0.0;
                    damp[v] = 1.0;
                    let f = hz(p.volts(v));
                    let stiff = 0.0001 * (1.0 + (p.volts(v) + 2.0).max(0.0) * 1.5);
                    for h in 0..H {
                        let k = (h + 1) as f32;
                        step[v][h] = f * k * (1.0 + stiff * k * k).sqrt() * inv;
                        // Harder is brighter, the hammer sits an eighth along and silences every eighth.
                        let fall = (-(k - 1.0) * (1.05 - 0.55 * p.vel[v] * bright)).fade();
                        let place = (PI * k * 0.12).sin().abs() * 1.5;
                        amp[v][h] = if step[v][h] < 0.42 { fall * place * p.vel[v].powf(1.3) } else { 0.0 };
                        fade[v][h] = (-(0.35 + k * 0.32) * (1.0 + (p.volts(v) + 1.0).max(0.0) * 1.3) * inv).fade();
                    }
                }
                for s in 0..BLOCK {
                    let mut sum = [0.0f32; 2];
                    let mut knock = 0.0;
                    for v in 0..N {
                        if t[v] > 25.0 { continue }
                        t[v] += inv;
                        if !p.held[v] && !io.on(2) { damp[v] *= 1.0 - 9.0 * inv; if damp[v] < 1e-3 { t[v] = 99.0; continue } }
                        let mut y = 0.0;
                        for h in 0..H { ph[v][h].step(step[v][h]); amp[v][h] *= fade[v][h]; y += ph[v][h].sin() * amp[v][h] }
                        let y = y * damp[v] * (t[v] * 700.0).min(1.0);
                        if t[v] < 0.03 { knock += n.next() * (-t[v] * 190.0).fade() * p.vel[v] * 0.5 }
                        let pan = (0.5 + p.volts(v) * 0.09).clamp(0.2, 0.8);
                        sum[0] += y * (1.0 - pan);
                        sum[1] += y * pan;
                    }
                    let k = thump.lp(knock, 0.12);
                    for c in 0..2 {
                        let x = soft((sum[c] + k) * 0.75) * 5.0;
                        hall[c].push(x);
                        let body = x + hall[c].read(0.0071 * sr) * 0.18 - hall[1 - c].read(0.0113 * sr) * 0.14;
                        sum[c] = body;
                        io.o(c, s, body * io.p[3]);
                    }
                    io.air[s] = (sum[0] + sum[1]) * (0.12 + io.p[0] * 0.1);
                }
            })
        }).deck(41.6, 7.4),
        def("strings", "STRING MACHINE", Keys, "A whole orchestra that only knows one sound, and it is the right one. Slow in, slow out, shimmering.", &[
            amt("VIOLINS", 0.7), amt("CELLOS", 0.6), amt("CHOIR", 0.0), secs("ATTACK", 0.01, 4.0, 0.4), secs("RELEASE", 0.05, 6.0, 1.0), amt("SHIMMER", 0.7), knob("LEVEL", 0.0, 1.5, 0.8), amt("SPEAKER", 0.3), out("LEFT"), out("RIGHT"), Ctl::Keys { from: 36, n: 49 },
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const N: usize = 10;
            let (mut p, mut a, mut o, mut d, mut l, mut tone, mut form) = (Pool::<N>::new(), [Adsr::default(); N], [[Phase(0.0); 2]; N], Line::seconds(0.05, sr), [Phase(0.0), Phase(0.0)], One(0.0), [Svf::default(); 2]);
            Box::new(move |io| {
                p.take(io.notes);
                let (at, re) = (glide(io.p[3] * 0.6, sr), glide(io.p[4] * 0.4, sr));
                let g = [svf_g(620.0, sr), svf_g(1150.0, sr)];
                for s in 0..BLOCK {
                    let (mut hi, mut lo) = (0.0, 0.0);
                    for v in 0..N {
                        if a[v].idle() && !p.held[v] { continue }
                        let e = a[v].run(p.held[v], false, at, 0.001, 1.0, re);
                        let f = (hz(p.volts(v)) * inv).min(0.2);
                        o[v][0].step(f * 2.0);
                        o[v][1].step(f);
                        hi += o[v][0].saw(f * 2.0) * e;
                        lo += o[v][1].saw(f) * e;
                    }
                    let x = tone.lp(hi * io.p[0] * 0.6 + lo * io.p[1], 0.35);
                    let mouth = (form[0].run(lo, g[0], 0.2).bp + form[1].run(lo, g[1], 0.2).bp * 0.6) * 0.35;
                    let x = soft((x + mouth * io.p[2]) * 0.32) * 5.0 * io.p[6];
                    d.push(x);
                    l[0].step(0.61 * inv);
                    l[1].step(5.9 * inv);
                    let tap = |k: f32| d.read((0.011 + (sin1(l[0].0 + k) * 0.0021 + sin1(l[1].0 + k) * 0.00022) * io.p[5]) * sr);
                    let (a, b, c) = (tap(0.0), tap(0.333), tap(0.667));
                    io.o(0, s, a * 0.8 + b * 0.5);
                    io.o(1, s, c * 0.8 + b * 0.5);
                    io.air[s] = (a + b + c) * io.p[7] * 0.06;
                }
            })
        }).deck(28.4, 7.4),
        def("pads", "PAD BOX", Keys, "Sixteen pads with a drum each. Every hit also comes out as a trigger, so a pad can play anything in your racks.", &[
            sw("KIT", &["MACHINE", "WOOD", "TINY", "GIANT"], 0), semi("TUNE", 12.0), knob("LEVEL", 0.0, 1.5, 0.9), amt("SPEAKER", 0.5), out("LEFT"), out("RIGHT"), out("ANY"), out("PITCH"), out("PAD 1"), out("PAD 2"), out("PAD 3"), out("PAD 4"), out("PAD 5"), out("PAD 6"), out("PAD 7"), out("PAD 8"), Ctl::Pads { n: 16 },
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut t, mut pitch): ([Drum; 16], _, _) = (std::array::from_fn(|n| Drum::new(mk.seed + n as u64)), [0.0f32; 16], 0.0f32);
            let mut any = 0.0f32;
            Box::new(move |io| {
                for n in io.notes.iter().filter(|n| n.on) { let k = n.note as usize % 16; d[k].hit(n.vel); t[k] = 0.012 * sr; any = 0.012 * sr; pitch = FIVE[k % 5] / 12.0 + (k / 5) as f32 }
                let (tune, real) = [(1.0, 0.0), (1.0, 1.0), (2.1, 0.3), (0.55, 0.6)][io.sw(0)];
                let tune = tune * (io.p[1] / 12.0).two();
                for s in 0..BLOCK {
                    let (mut l, mut r) = (0.0, 0.0);
                    for (k, d) in d.iter_mut().enumerate() { let y = d.run(k, sr, tune, real); let pan = [0.5, 0.5, 0.65, 0.65, 0.45, 0.3, 0.45, 0.6, 0.4, 0.75, 0.25, 0.7, 0.3, 0.35, 0.5, 0.5][k]; l += y * (1.0 - pan); r += y * pan }
                    let (l, r) = (soft(l * 1.3) * 6.0 * io.p[2], soft(r * 1.3) * 6.0 * io.p[2]);
                    io.o(0, s, l);
                    io.o(1, s, r);
                    any -= 1.0;
                    io.o(2, s, if any > 0.0 { GATE } else { 0.0 });
                    io.o(3, s, pitch);
                    for k in 0..8 { t[k] -= 1.0; io.o(4 + k, s, if t[k] > 0.0 { GATE } else { 0.0 }) }
                    io.air[s] = (l + r) * io.p[3] * 0.1;
                }
            })
        }).deck(8.4, 10.6),
        def("beatbox", "BEAT MACHINE", Keys, "Eight drums, sixteen steps, one great evening. Plays by itself, or by what is in SYNC; every drum has its own way out.", &[
            &grid[..],
            &[sw("KIT", &["MACHINE", "WOOD", "TINY", "GIANT"], 0), amt("SWING", 0.0), semi("TUNE", 12.0), amt("KICK", 0.9), amt("SNARE", 0.7), amt("HATS", 0.5), amt("REST", 0.6), knob("LEVEL", 0.0, 1.5, 0.9), amt("SPEAKER", 0.4), out("LEFT"), out("RIGHT"), out("KICK"), out("SNARE"), out("HAT"), out("OPEN"), out("CLAP"), out("TOM"), out("RIM"), out("PERC")],
        ].concat(), |mk| {
            let sr = mk.sr;
            let mut d: [Drum; 8] = std::array::from_fn(|n| Drum::new(mk.seed + n as u64));
            const KIND: [usize; 8] = [0, 1, 2, 3, 4, 6, 8, 13];
            let mut last = -1i64;
            Box::new(move |io| {
                let (tune, real) = [(1.0, 0.0), (1.0, 1.0), (2.1, 0.3), (0.55, 0.6)][io.sw(128)];
                let tune = tune * (io.p[130] / 12.0).two();
                for s in 0..BLOCK {
                    let b = io.beat_at(s) * 4.0 + 1e-6;
                    let late = if (b.down() as i64) & 1 == 1 { io.p[129] as f64 * 0.33 } else { 0.0 };
                    let now = if !io.beat.playing { -1 } else if b.part() >= late { b.down() as i64 } else { b.down() as i64 - 1 };
                    if now != last && now >= 0 {
                        let at = (now % 16) as usize;
                        for k in 0..8 { if io.p[k * 16 + at] > 0.5 { d[k].hit(if at.is_multiple_of(4) { 0.95 } else { 0.78 }); if k == 2 { d[3].t = 99.0 } } }
                        io.mem[40] = at as f64 + 1.0;
                    }
                    if now < 0 { io.mem[40] = 0.0 }
                    last = now;
                    let (mut l, mut r) = (0.0, 0.0);
                    for k in 0..8 {
                        let y = d[k].run(KIND[k], sr, tune, real);
                        io.o(2 + k, s, y * 5.5);
                        let y = y * io.p[131 + [0, 1, 2, 2, 1, 3, 3, 3][k]] * 1.2;
                        let pan = [0.5, 0.5, 0.62, 0.62, 0.42, 0.35, 0.7, 0.28][k];
                        l += y * (1.0 - pan);
                        r += y * pan;
                    }
                    let (l, r) = (soft(l * 1.2) * 6.0 * io.p[135], soft(r * 1.2) * 6.0 * io.p[135]);
                    io.o(0, s, l);
                    io.o(1, s, r);
                    io.air[s] = (l + r) * io.p[136] * 0.1;
                }
            })
        }).deck(12.4, 10.4),
        def("drumkit", "DRUM KIT", Keys, "A real kit to hit: kick, snare, hats, toms and cymbals. Loud. Microphones included.", &[
            semi("TUNE", 7.0), knob("MICS", 0.0, 2.0, 1.0), out("MIC L"), out("MIC R"), out("KICK"), out("SNARE"), Ctl::Pads { n: 8 },
        ], |mk| {
            let sr = mk.sr;
            let mut d: [Drum; 8] = std::array::from_fn(|n| Drum::new(mk.seed + n as u64));
            const KIND: [usize; 8] = [0, 1, 2, 3, 5, 7, 9, 10];
            Box::new(move |io| {
                for n in io.notes.iter().filter(|n| n.on) { let k = n.note as usize % 8; d[k].hit(n.vel); if k == 2 { d[3].t = 99.0 } }
                let tune = (io.p[0] / 12.0).two();
                for s in 0..BLOCK {
                    let (mut l, mut r, mut all) = (0.0, 0.0, 0.0);
                    for k in 0..8 {
                        let y = d[k].run(KIND[k], sr, tune, 1.0);
                        if k < 2 { io.o(2 + k, s, y * 5.0 * io.p[1]) }
                        let pan = [0.5, 0.45, 0.7, 0.7, 0.35, 0.6, 0.75, 0.2][k];
                        l += y * (1.0 - pan);
                        r += y * pan;
                        all += y;
                    }
                    io.o(0, s, soft(l * 1.2) * 6.0 * io.p[1]);
                    io.o(1, s, soft(r * 1.2) * 6.0 * io.p[1]);
                    io.air[s] = soft(all * 0.8) * 1.1;
                }
            })
        }).deck(9.0, 5.8),
        def("marimba", "MARIMBA", Keys, "Rosewood bars over tubes. Soft mallets, warm evenings.", &[
            amt("MALLETS", 0.35), secs("RING", 0.2, 4.0, 1.1), knob("MICS", 0.0, 2.0, 1.0), out("MIC L"), out("MIC R"), Ctl::Keys { from: 48, n: 37 },
        ], |mk| {
            let inv = 1.0 / mk.sr;
            const N: usize = 12;
            let (mut p, mut t, mut ph, mut n) = (Pool::<N>::new(), [99.0f32; N], [[Phase(0.0); 3]; N], Noise::new(mk.seed));
            Box::new(move |io| {
                p.take(io.notes);
                for v in 0..N { if p.hit[v] { t[v] = 0.0; ph[v] = [Phase(0.0); 3] } }
                for s in 0..BLOCK {
                    let (mut l, mut r) = (0.0, 0.0);
                    for v in 0..N {
                        if t[v] > 8.0 { continue }
                        t[v] += inv;
                        let f = hz(p.volts(v)) * inv;
                        for (q, k) in ph[v].iter_mut().zip([1.0, 3.98, 9.6]) { q.step((f * k).min(0.45)); }
                        let k = 4.2 / io.p[1] * (1.0 + (p.volts(v) + 1.0).max(0.0) * 0.8);
                        let hard = io.p[0] * (0.4 + p.vel[v] * 0.8);
                        let y = ph[v][0].sin() * (-t[v] * k).fade() + ph[v][1].sin() * (-t[v] * k * 4.0).fade() * hard * 0.6 + ph[v][2].sin() * (-t[v] * k * 9.0).fade() * hard * 0.35 + n.next() * (-t[v] * 400.0).fade() * hard * 0.4;
                        let y = y * (0.25 + 0.75 * p.vel[v]) * (t[v] * 1500.0).min(1.0);
                        let pan = (0.5 + p.volts(v) * 0.15).clamp(0.15, 0.85);
                        l += y * (1.0 - pan);
                        r += y * pan;
                    }
                    io.o(0, s, soft(l * 1.1) * 5.0 * io.p[2]);
                    io.o(1, s, soft(r * 1.1) * 5.0 * io.p[2]);
                    io.air[s] = soft((l + r) * 0.7);
                }
            })
        }).deck(21.6, 7.4),
        def("theremin", "AIR HARP", Keys, "Played without touching it: hold it and move your hand, sideways for the note, up for louder. SNAP keeps you in key.", &[
            led("NEAR", Tint::Violet), tog("ON", true), sw("SNAP", &["OFF", "MINOR", "PENTA", "WHOLE"], 2), semi("LOW NOTE", 12.0), knob("RANGE", 1.0, 5.0, 3.0).unit("oct"), amt("TONE", 0.4), amt("VIBRATO", 0.3), amt("SPEAKER", 0.7), out("OUT"), out("PITCH"), out("LOUD"),
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            let (mut ph, mut vib, mut v, mut g) = (Phase(0.0), Phase(0.0), 0.0f32, 0.0f32);
            Box::new(move |io| {
                let near = (1.0 - (io.near[0] - 0.5) / 2.2).clamp(0.0, 1.0);
                let raw = near * io.p[3] - 1.0 + io.p[2] / 12.0;
                let goal = match io.sw(1) { 1 => quantize(raw, 2, 0.0), 2 => quantize(raw, 4, 0.0), 3 => quantize(raw, 7, 0.0), _ => raw };
                let loud = if io.on(0) && near > 0.0 { io.near[1].clamp(0.0, 1.0) * (near * 8.0).min(1.0) } else { 0.0 };
                let (kv, kg) = (glide(0.035, sr), glide(0.06, sr));
                for s in 0..BLOCK {
                    v += (goal - v) * kv;
                    g += (loud - g) * kg;
                    vib.step(5.6 * inv);
                    ph.step((hz(v + vib.sin() * io.p[5] * 0.03) * inv).min(0.45));
                    let y = sin1(ph.0 + sin1(ph.0) * io.p[4] * 0.16) * g;
                    io.o(0, s, y * 5.0);
                    io.o(1, s, v);
                    io.o(2, s, g * 8.0);
                    io.air[s] = y * io.p[6] * 0.6;
                }
                io.leds[0] = g;
            })
        }).deck(6.0, 5.4),
        def("turntable", "TURNTABLE", Keys, "Four records nobody else has: they are made up as they play and never end. Something for when nobody feels like working.", &[
            led("SPIN", Tint::Red), tog("PLAY", false), sw("RECORD", &["LATE TRAIN", "ROOFTOPS", "KELP", "SNOW DAY"], 0), knob("SPEED", 0.5, 1.5, 1.0), amt("DUST", 0.4), knob("LEVEL", 0.0, 1.5, 0.9), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let (sr, inv, seed) = (mk.sr, 1.0 / mk.sr, mk.seed);
            let mut d: [Drum; 4] = std::array::from_fn(|n| Drum::new(mk.seed + n as u64));
            let (mut ph, mut env, mut chord, mut bass, mut eb, mut lead, mut el, mut lp, mut n, mut pop, mut spin, mut wow) = ([Phase(0.0); 4], 0.0f32, [0.0f32; 4], Phase(0.0), 0.0f32, Phase(0.0), 0.0f32, [Svf::default(); 2], Noise::new(mk.seed), 0.0f32, 0.0f32, Phase(0.0));
            let (mut nb, mut nl) = (0.0f32, 0.0f32);
            // Root in semitones and the chord above it.
            const SONG: [[(f32, [f32; 4]); 4]; 4] = [
                [(-3.0, [0.0, 3.0, 7.0, 10.0]), (2.0, [0.0, 3.0, 7.0, 10.0]), (-5.0, [0.0, 4.0, 7.0, 10.0]), (0.0, [0.0, 4.0, 7.0, 11.0])],
                [(0.0, [0.0, 4.0, 7.0, 11.0]), (-3.0, [0.0, 3.0, 7.0, 10.0]), (5.0, [0.0, 4.0, 7.0, 11.0]), (-5.0, [0.0, 4.0, 7.0, 10.0])],
                [(-4.0, [0.0, 7.0, 11.0, 14.0]), (-2.0, [0.0, 7.0, 10.0, 14.0]), (0.0, [0.0, 3.0, 7.0, 14.0]), (0.0, [0.0, 3.0, 10.0, 14.0])],
                [(5.0, [0.0, 4.0, 7.0, 11.0]), (4.0, [0.0, 3.0, 7.0, 10.0]), (2.0, [0.0, 3.0, 7.0, 10.0]), (0.0, [0.0, 4.0, 7.0, 11.0])],
            ];
            Box::new(move |io| {
                let r = io.sw(1);
                let bpm = [82.0, 96.0, 68.0, 76.0][r];
                let g = svf_g([2600.0, 3800.0, 1900.0, 3000.0][r], sr);
                for s in 0..BLOCK {
                    // (The platter takes a moment to turn, and to stop.)
                    spin += (io.p[0] * io.p[2] - spin) * if io.on(0) { 2.2 } else { 1.4 } * inv;
                    wow.step(0.555 * inv);
                    let speed = spin * (1.0 + wow.sin() * 0.0025);
                    let was = (io.mem[0] * 4.0).down();
                    io.mem[0] += (bpm / 60.0 * speed * inv) as f64;
                    let now = (io.mem[0] * 4.0).down();
                    let mut sum = 0.0;
                    if spin > 0.02 {
                        let step = now as u64;
                        let bar = (step / 16) as usize;
                        let (root, notes) = SONG[r][bar % 4];
                        if now != was {
                            let at = (step % 16) as usize;
                            let odd = dice(seed + r as u64, step);
                            if r != 2 && (at == 0 || at == 10 || (at == 7 && odd > 0.6)) { d[0].hit(0.9) }
                            if r != 2 && (at == 4 || at == 12) { d[1].hit(0.7) }
                            if at.is_multiple_of(2) || odd > 0.85 { d[2].hit(if at.is_multiple_of(4) { 0.45 } else { 0.3 }) }
                            if at == 0 || (at == 6 && r < 2) || (at == 11 && odd > 0.5) { env = 1.0; for k in 0..4 { chord[k] = (root + notes[k]) / 12.0 } }
                            if at == 0 || at == 10 || (at.is_multiple_of(2) && odd > 0.72) { eb = 1.0; nb = root / 12.0 - 2.0 + if odd > 0.85 { 7.0 / 12.0 } else { 0.0 } }
                            if odd > 0.62 && !(bar / 4).is_multiple_of(3) { el = 1.0; nl = (root + notes[(odd * 977.0) as usize % 4]) / 12.0 + if odd > 0.9 { 2.0 } else { 1.0 } }
                        }
                        env *= 1.0 - [1.6, 2.4, 0.6, 1.2][r] * inv;
                        eb *= 1.0 - 3.0 * inv;
                        el *= 1.0 - 4.2 * inv;
                        let mut c = 0.0;
                        for k in 0..4 { ph[k].step(hz(chord[k]) * speed * inv); c += sin1(ph[k].0 + ph[k].sin() * 0.16 * env) }
                        bass.step(hz(nb) * speed * inv);
                        lead.step(hz(nl) * speed * inv);
                        let drums = d[0].run(0, sr, speed.max(0.1), 1.0) + d[1].run(1, sr, speed.max(0.1), 1.0) * 0.6 + d[2].run(2, sr, speed.max(0.1), 1.0) * 0.4;
                        sum = c * 0.14 * env * (spin * 4.0).min(1.0) + soft(bass.sin() * 1.4) * 0.34 * eb + lead.sin() * 0.14 * el + drums * 0.6;
                    }
                    if n.unit() < io.p[3] * 0.0004 * spin { pop = n.next() * 0.3 }
                    pop *= 0.75;
                    let dust = pop + n.next() * 0.006 * io.p[3] * spin.min(1.0);
                    let y = soft(lp[0].run(sum, g, 1.2).lp * 1.2) * 0.9 + dust;
                    let z = lp[1].run(sum * 0.96 + el * lead.tri() * 0.05, g, 1.3).lp * 1.05 + dust;
                    io.o(0, s, y * 5.5 * io.p[4]);
                    io.o(1, s, z * 5.5 * io.p[4]);
                }
                io.leds[0] = spin.min(1.0) * 0.7;
                io.mem[5] += (spin * BLOCK as f32 * inv) as f64;
            })
        }).deck(10.4, 8.6),
        def("chimes", "WIND CHIMES", Keys, "Hang it by the window. BREEZE decides how often it speaks; a trigger makes it.", &[
            amt("BREEZE", 0.35), sw("TUNING", &["MINOR", "MAJOR", "PENTA"], 2), inp("RING"), out("OUT"),
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            let (mut n, mut ph, mut a, mut e) = (Noise::new(mk.seed), [[Phase(0.0); 2]; 6], [0.0f32; 6], Edge::default());
            Box::new(move |io| {
                let scale = [2, 1, 4][io.sw(1)];
                for s in 0..BLOCK {
                    if e.rise(io.i(0, s)) || n.unit() < io.p[0] * io.p[0] * 2.5 / sr { let k = (n.unit() * 5.99) as usize; a[k] = 0.3 + n.unit() * 0.5 }
                    let mut y = 0.0;
                    for k in 0..6 {
                        if a[k] < 1e-4 { continue }
                        a[k] *= 1.0 - 0.9 * inv;
                        let f = hz(quantize(2.0 + k as f32 * 0.21, scale, 0.0)) * inv;
                        ph[k][0].step(f);
                        ph[k][1].step(f * 2.76);
                        y += (ph[k][0].sin() + ph[k][1].sin() * a[k] * 0.5) * a[k];
                    }
                    io.o(0, s, soft(y * 0.6) * 4.0);
                    io.air[s] = soft(y * 0.35) * 0.5;
                }
            })
        }).deck(2.6, 2.9),
    ]
}
