//! Whole machines: synths, grooveboxes and curiosities that make music with nothing else plugged
//! in, and screens and stage lights that follow whatever is.

use super::{
    keys::{Drum, Pool},
    kit::*,
};

const MINOR: [f32; 7] = [0.0, 2.0, 3.0, 5.0, 7.0, 8.0, 10.0];

/// A step of the minor scale, any number of octaves up or down, in semitones.
fn minor(step: i64) -> f32 {
    MINOR[step.rem_euclid(7) as usize] + step.div_euclid(7) as f32 * 12.0
}

/// Which sixteenth it is at frame `s`, and whether it has only just begun. None: the clock stands.
fn sixteenth(io: &Io, s: usize, last: &mut i64) -> (Option<i64>, bool) {
    let now = if io.beat.playing { (io.beat_at(s) * 4.0 + 1e-6).down() as i64 } else { -1 };
    let new = now != *last && now >= 0;
    *last = now;
    ((now >= 0).then_some(now), new)
}

/// What a screen or light hears: a wave from the left and one from the right to draw, how loud it
/// is, how low and how bright.
struct Hear {
    n: usize,
    skip: usize,
    env: [f32; 3],
    lp: [One; 2],
    buf: [f32; crate::SCREEN],
}

impl Hear {
    fn new() -> Self {
        Self { n: 0, skip: 0, env: [0.0; 3], lp: [One(0.0); 2], buf: [0.0; crate::SCREEN] }
    }
    /// Loud, low, high: 0 to 1.
    fn run(&mut self, io: &mut Io, sr: f32) -> [f32; 3] {
        let (up, down, low) = (glide(0.004, sr), glide(0.13, sr), pole(160.0, sr));
        for s in 0..BLOCK {
            let l = io.i(0, s) * 0.2;
            let r = io.or(1, s, io.i(0, s)) * 0.2;
            let m = (l + r) * 0.5;
            let bass = self.lp[0].lp(m, low);
            let high = m - self.lp[1].lp(m, low * 14.0);
            for (e, v) in self.env.iter_mut().zip([m, bass * 1.5, high * 2.0]) {
                *e += (v.abs() - *e) * if v.abs() > *e { up } else { down };
            }
            self.skip += 1;
            if self.skip >= 6 {
                self.skip = 0;
                // Waits for the wave to come up through nothing, so the picture stands still.
                if self.n > 0 || l >= 0.0 {
                    self.buf[self.n] = l.clamp(-1.0, 1.0);
                    self.buf[self.n + 64] = r.clamp(-1.0, 1.0);
                    self.n += 1;
                    if self.n == 64 {
                        self.n = 0;
                        *io.screen = self.buf;
                    }
                }
            }
        }
        self.env.map(|e| (e * 2.2).min(1.0))
    }
}

fn television(mk: &Make) -> Run {
    let sr = mk.sr;
    let mut h = Hear::new();
    Box::new(move |io| {
        let e = h.run(io, sr);
        for (n, v) in e.into_iter().enumerate() {
            io.leds[n] = v;
        }
        for s in 0..BLOCK {
            io.o(0, s, io.i(0, s));
            io.o(1, s, io.or(1, s, io.i(0, s)));
        }
    })
}

/// How bright and in what colour a stage light should be now: `leds[0]` and `leds[1]`.
fn stage_light(mk: &Make) -> Run {
    let sr = mk.sr;
    let mut h = Hear::new();
    let mut soft = 0.0f32;
    Box::new(move |io| {
        let [loud, bass, _] = h.run(io, sr);
        let beat = io.beat.beat;
        let kick = if io.beat.playing { (1.0 - beat.part() as f32).powi(2) } else { 0.6 };
        let cv = if io.has(2) { (io.i(2, 0) * 0.2).clamp(0.0, 1.0) } else { 1.0 };
        let want = match io.sw(0) { 0 => 1.0, 1 => loud.max(bass), 2 => kick, 3 => 0.55 + 0.45 * sin1((beat * 0.0625).part() as f32), _ => if io.beat.playing && (beat as i64) & 1 == 1 { 1.0 } else { 0.06 } };
        soft += (want * cv - soft) * 0.12;
        let hue = io.p[1] + if io.has(3) { io.i(3, 0) * 0.1 } else { 0.0 } + if io.on(3) { (beat * 0.05).part() as f32 } else { 0.0 };
        io.leds[0] = soft * io.p[2];
        io.leds[1] = hue.rem_euclid(1.0);
        for s in 0..BLOCK {
            io.o(0, s, soft * 5.0);
        }
    })
}

const TV: [&str; 9] = ["SIGNAL", "CIRCLES", "TUNNEL", "PLASMA", "NIGHT DRIVE", "AQUARIUM", "BOUNCE", "FIREWORKS", "COMPUTER"];
const SHINE: [&str; 5] = ["STEADY", "SOUND", "PULSE", "BREATHE", "BLINK"];

/// Keys that are down, the last one on top.
#[derive(Default)]
struct Down {
    all: [u8; 8],
    n: usize,
}

impl Down {
    fn put(&mut self, note: u8) {
        if self.n == self.all.len() {
            self.all.copy_within(1.., 0);
            self.n -= 1;
        }
        self.all[self.n] = note;
        self.n += 1;
    }
    fn retain_not(&mut self, note: u8) {
        if let Some(k) = self.all[..self.n].iter().position(|n| *n == note) {
            self.all.copy_within(k + 1..self.n, k);
            self.n -= 1;
        }
    }
    fn last(&self) -> Option<u8> {
        self.n.checked_sub(1).map(|n| self.all[n])
    }
}

pub fn all() -> Vec<Def> {
    let tv = [sw("CHANNEL", &TV, 0), amt("HUE", 0.5), amt("SPEED", 0.5), tog("POWER", true), led("", Tint::Green), led("", Tint::Red), led("", Tint::Blue), WAVE, inp("LEFT"), inp("RIGHT"), out("LEFT"), out("RIGHT")];
    let light = [sw("MODE", &SHINE, 1), amt("COLOUR", 0.8), amt("BRIGHT", 0.8), tog("RAINBOW", false), led("", Tint::White), led("", Tint::White), inp("LEFT"), inp("RIGHT"), inp("DIM"), inp("HUE"), out("LEVEL")];
    let slides: Vec<Ctl> = (0..16).map(|_| Ctl::Slider { name: "", min: -12.0, max: 12.0, def: 0.0, unit: "st" }).collect();
    let bars: Vec<Ctl> = ["16", "5 1/3", "8", "4", "2 2/3", "2", "1 3/5", "1 1/3", "1"].into_iter().zip([0.8, 0.4, 0.9, 0.5, 0.0, 0.2, 0.0, 0.0, 0.3]).map(|(name, def)| Ctl::Slider { name, min: 0.0, max: 1.0, def, unit: "%" }).collect();
    let hums: Vec<Ctl> = [0.8, 0.6, 0.5, 0.35, 0.25, 0.15].into_iter().zip(["ROOT", "FIFTH", "OCTAVE", "THIRD", "NINTH", "HIGH"]).map(|(def, name)| Ctl::Slider { name, min: 0.0, max: 1.0, def, unit: "%" }).collect();
    vec![
        def("leadbox", "LEAD SYNTH", Machine, "One loud voice: two oscillators, noise, a growling filter and an arpeggio that keeps time with the studio. Hold a chord and turn CUTOFF.", &[
            sw("WAVE", &["SAW", "PULSE", "BOTH"], 0), semi("SECOND", 24.0), knob("DETUNE", 0.0, 50.0, 9.0).unit("ct"), amt("NOISE", 0.0), amt("SUB", 0.4), freq("CUTOFF", 40.0, 14000.0, 700.0).big(), amt("RESONANCE", 0.35), amt("ENVELOPE", 0.5), amt("DRIVE", 0.3), secs("ATTACK", 0.001, 3.0, 0.004), secs("DECAY", 0.02, 4.0, 0.35), amt("SUSTAIN", 0.4), secs("RELEASE", 0.01, 5.0, 0.2), secs("GLIDE", 0.001, 1.0, 0.02),
            sw("ARPEGGIO", &["OFF", "UP", "DOWN", "UP & DOWN", "CHANCE"], 0), sw("RATE", &["1/4", "1/8", "1/16", "1/32"], 2), sw("OCTAVES", &["1", "2", "3"], 1), tog("HOLD", false), knob("LEVEL", 0.0, 1.5, 0.8), amt("SPEAKER", 0.3),
            inp("PITCH"), inp("GATE"), inp("CUTOFF"), out("OUT"), out("PITCH"), out("GATE"), Ctl::Keys { from: 36, n: 37 },
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            let (mut a, mut f, mut n, mut l) = ([Phase(0.0), Phase(0.3), Phase(0.0)], Ladder::default(), Noise::new(mk.seed), [One(0.0); 2]);
            let (mut amp, mut held, mut volts, mut goal) = (Adsr::default(), Vec::<u8>::with_capacity(16), 0.0f32, 0.0f32);
            let (mut last, mut open, mut turn, mut seed) = (-1i64, false, 0i64, mk.seed);
            let mut fingers = 0usize;
            Box::new(move |io| {
                let arp = io.sw(14);
                let mut again = false;
                for k in io.notes {
                    if k.on {
                        if fingers == 0 && io.on(17) { held.clear() }
                        fingers += 1;
                        if !held.contains(&k.note) && held.len() < 16 { held.push(k.note) }
                        if arp == 0 { goal = (k.note as f32 - 60.0) / 12.0; again = true }
                    } else {
                        fingers = fingers.saturating_sub(1);
                        if !(io.on(17) && arp > 0) { held.retain(|h| *h != k.note) }
                        if arp == 0 && let Some(h) = held.last() { goal = (*h as f32 - 60.0) / 12.0 }
                    }
                }
                if fingers == 0 && !(io.on(17) && arp > 0) { held.clear() }
                let (at, de, re, gl) = (glide(io.p[9], sr), glide(io.p[10] * 0.4, sr), glide(io.p[12] * 0.4, sr), glide(io.p[13] * 0.4, sr));
                let drive = 1.0 + io.p[8] * io.p[8] * 9.0;
                for s in 0..BLOCK {
                    let mut gate = !held.is_empty();
                    if arp > 0 {
                        let rate = [1.0, 2.0, 4.0, 8.0][io.sw(15)];
                        let b = if io.beat.playing { io.beat_at(s) * rate + 1e-6 } else { io.mem[0] };
                        io.mem[0] += rate * io.beat.bpm.max(20.0) as f64 / 60.0 / sr as f64;
                        let now = b.down() as i64;
                        if now != last {
                            last = now;
                            if gate {
                                let mut all = [0u8; 16];
                                let c = held.len();
                                all[..c].copy_from_slice(&held);
                                all[..c].sort_unstable();
                                let long = (c * (io.sw(16) + 1)) as i64;
                                let k = match arp {
                                    1 => turn.rem_euclid(long),
                                    2 => long - 1 - turn.rem_euclid(long),
                                    3 => { let r = (long * 2 - 2).max(1); let t = turn.rem_euclid(r); if t < long { t } else { r - t } }
                                    _ => { seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407); (seed >> 33) as i64 % long }
                                } as usize;
                                goal = (all[k % c] as f32 - 60.0) / 12.0 + (k / c) as f32;
                                turn += 1;
                                again = true;
                            } else { turn = 0 }
                        }
                        gate &= b.part() < 0.62;
                    }
                    if io.has(1) { let g = io.i(1, s) > 1.0; if g && !open { again = true } gate |= g; open = g }
                    let want = goal + io.i(0, s);
                    volts += (want - volts) * gl;
                    let e = amp.run(gate, again, at, de, io.p[11], re);
                    again = false;
                    let (x, y) = ((hz(volts) * inv).min(0.4), (hz(volts + (io.p[1] + io.p[2] * 0.01) / 12.0) * inv).min(0.4));
                    a[0].step(x); a[1].step(y); a[2].step(x * 0.5);
                    let v = match io.sw(0) { 0 => a[0].saw(x) + a[1].saw(y), 1 => a[0].pulse(x, 0.5) + a[1].pulse(y, 0.32), _ => a[0].saw(x) + a[1].pulse(y, 0.42) } + a[2].pulse(x * 0.5, 0.5) * io.p[4] + n.next() * io.p[3];
                    let cut = io.p[5] * (e * io.p[7] * 6.0 + io.i(2, s) * 0.6 + volts * 0.4).clamp(-6.0, 8.0).two();
                    let y = f.run(soft(v * drive * 0.5) * 3.0 / drive.sqrt(), svf_g(cut, sr), io.p[6] * 1.05)[3];
                    let y = soft(y * l[0].lp(e, 0.02) * 0.6) * 6.0 * io.p[18];
                    io.o(0, s, y);
                    io.o(1, s, volts);
                    io.o(2, s, if gate { GATE } else { 0.0 });
                    io.air[s] = y * io.p[19] * 0.14;
                }
            })
        }).deck(28.4, 9.4),
        def("acidbox", "SQUELCH MACHINE", Machine, "A bass line that talks. Draw the notes with the sliders, choose which play, slide and shout, then keep a hand on CUTOFF. PATTERN has a few to begin with.", &[
            &[sw("PATTERN", &["MINE", "RUBBER", "NIGHT BUS", "ALARM"], 1), sw("WAVE", &["SAW", "SQUARE"], 0), semi("TUNE", 12.0), freq("CUTOFF", 80.0, 6000.0, 420.0).big(), amt("RESONANCE", 0.72), amt("ENVELOPE", 0.5), secs("DECAY", 0.04, 1.5, 0.22), amt("ACCENT", 0.6), amt("DRIVE", 0.4), knob("LEVEL", 0.0, 1.5, 0.8), amt("SPEAKER", 0.35)],
            &slides[..], &[steps("PLAY", 16), steps("SHOUT", 16), steps("SLIDE", 16), inp("PITCH"), inp("CUTOFF"), out("OUT"), out("PITCH"), out("GATE"), out("ACCENT")],
        ].concat(), |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            // (note, plays, shouts, slides)
            type Line16 = [(i8, u8); 16];
            const RUBBER: Line16 = [(-12, 1), (0, 0), (0, 3), (-12, 1), (0, 0), (3, 5), (-12, 1), (0, 1), (-12, 3), (0, 0), (-2, 5), (-12, 1), (7, 1), (0, 0), (10, 7), (-12, 1)];
            const BUS: Line16 = [(-12, 3), (0, 0), (0, 0), (-12, 1), (0, 0), (0, 0), (-9, 5), (-7, 1), (0, 0), (0, 0), (-12, 1), (0, 0), (-5, 3), (0, 0), (-7, 5), (-9, 1)];
            const ALARM: Line16 = [(0, 1), (12, 3), (0, 1), (0, 1), (12, 5), (0, 1), (10, 3), (0, 1), (0, 5), (12, 1), (7, 3), (0, 1), (12, 5), (10, 1), (7, 5), (3, 3)];
            let (mut ph, mut f, mut last) = (Phase(0.0), Ladder::default(), -1i64);
            let (mut env, mut amp, mut gate, mut slide, mut shout, mut volts, mut goal, mut hot) = (0.0f32, One(0.0), 0.0f32, false, false, -1.0f32, -1.0f32, 0.0f32);
            let (mut down, mut led) = (Down::default(), false);
            Box::new(move |io| {
                let step = |io: &Io, k: usize| -> (f32, bool, bool, bool) {
                    let set = match io.sw(0) { 1 => &RUBBER, 2 => &BUS, 3 => &ALARM, _ => return (io.p[11 + k].near(), io.on(27 + k), io.on(43 + k), io.on(59 + k)) };
                    let (n, b) = set[k];
                    (n as f32, b & 1 == 1, b & 2 == 2, b & 4 == 4)
                };
                // Told what to play from outside, it leaves its own line alone until the music stops.
                // Held over, notes slide; hit hard, they shout.
                for q in io.notes {
                    down.retain_not(q.note);
                    if q.on {
                        slide = down.n > 0;
                        down.put(q.note);
                        shout = q.vel > 0.82;
                        if !slide { env = 1.0 }
                        led = true;
                    }
                    if let Some(n) = down.last() { goal = (n as f32 - 60.0 + io.p[2]) / 12.0 }
                }
                led &= io.beat.playing || down.n > 0;
                let gl = glide(0.022, sr);
                let fall = (-inv / (io.p[6] * 0.45)).fade();
                for s in 0..BLOCK {
                    let (now, new) = sixteenth(io, s, &mut last);
                    if led {
                        gate = (down.n > 0) as u8 as f32;
                    } else if new && let Some(now) = now {
                        let k = (now % 16) as usize;
                        let (note, plays, loud, _) = step(io, k);
                        let tied = step(io, (k + 15) % 16);
                        slide = tied.3 && tied.1;
                        if plays {
                            goal = (note + io.p[2]) / 12.0 - 1.0;
                            if !slide { env = 1.0 }
                            shout = loud;
                            gate = 1.0;
                        } else { gate = 0.0 }
                        io.mem[40] = k as f64 + 1.0;
                    }
                    if now.is_none() && !led { gate = 0.0; io.mem[40] = 0.0 }
                    let into = (io.beat_at(s) * 4.0).part();
                    let k = now.map_or(0, |n| (n % 16) as usize);
                    if !led && gate > 0.0 && into > 0.55 && !step(io, k).3 { gate = 0.0 }
                    let want = goal + io.i(0, s);
                    if slide { volts += (want - volts) * gl } else { volts = want }
                    env *= fall;
                    hot += ((shout as u8 as f32) * io.p[7] - hot) * 0.002;
                    let dt = (hz(volts) * inv).min(0.4);
                    ph.step(dt);
                    let x = if io.sw(1) == 0 { ph.saw(dt) } else { ph.pulse(dt, 0.48) };
                    let cut = io.p[3] * (env * (io.p[5] * 4.5 + hot * 1.6) + io.i(1, s) * 0.6).clamp(-4.0, 7.0).two();
                    let y = f.run(x * 2.4, svf_g(cut, sr), io.p[4] * 1.03)[3];
                    let y = y * amp.lp(gate, if gate > 0.0 { 0.03 } else { 0.004 }) * (0.75 + hot * 0.7);
                    let d = 1.0 + io.p[8] * io.p[8] * 12.0;
                    let y = soft(y * d * 0.5) * 5.4 * (0.4 + 0.6 / d.sqrt()) * io.p[9];
                    io.o(0, s, y);
                    io.o(1, s, volts);
                    io.o(2, s, if gate > 0.0 { GATE } else { 0.0 });
                    io.o(3, s, if gate > 0.0 && shout { GATE } else { 0.0 });
                    io.air[s] = y * io.p[10] * 0.14;
                }
            })
        }).deck(12.4, 15.4),
        def("glassbox", "GLASS SYNTH", Machine, "Eight voices of ringing metal, glass and wood: one wave shaking another. Bells, electric pianos, basses, and things without a name.", &[
            sw("SOUND", &["BELLS", "TINES", "GLASS", "BASS", "BRASS", "WOOD"], 1), amt("BRIGHT", 0.5).big(), secs("ATTACK", 0.001, 4.0, 0.002), secs("RING", 0.05, 8.0, 1.6), secs("RELEASE", 0.02, 6.0, 0.4), amt("MOVE", 0.3), amt("WIDE", 0.5), amt("GRIT", 0.0), knob("LEVEL", 0.0, 1.5, 0.8), amt("SPEAKER", 0.3), inp("PITCH"), inp("BRIGHT"), out("LEFT"), out("RIGHT"), Ctl::Keys { from: 36, n: 49 },
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const N: usize = 8;
            // Ratio and depth of the two shakers, how fast they fall, how much the note stays.
            const SET: [([f32; 2], [f32; 2], [f32; 2], f32); 6] = [([3.5, 7.02], [3.2, 1.2], [1.0, 5.0], 0.0), ([1.0, 14.0], [1.8, 0.7], [1.4, 14.0], 0.0), ([2.0, 5.41], [1.4, 1.6], [0.4, 0.7], 0.25), ([1.0, 2.0], [3.0, 1.6], [5.0, 9.0], 0.35), ([1.0, 1.003], [2.6, 1.0], [0.5, 0.2], 0.8), ([3.98, 9.2], [2.6, 1.6], [16.0, 34.0], 0.0)];
            let (mut p, mut a, mut c, mut m, mut t) = (Pool::<N>::new(), [Adsr::default(); N], [Phase(0.0); N], [[Phase(0.0); 2]; N], [99.0f32; N]);
            let (mut lfo, mut d) = (Phase(0.0), Line::seconds(0.05, sr));
            Box::new(move |io| {
                p.take(io.notes);
                let (ratio, deep, fall, stay) = SET[io.sw(0)];
                let (at, de, re) = (glide(io.p[2], sr), glide(io.p[3] * 0.4, sr), glide(io.p[4] * 0.4, sr));
                let mut again = p.hit;
                for v in 0..N { if again[v] { t[v] = 0.0 } }
                for s in 0..BLOCK {
                    lfo.step(0.37 * inv);
                    let (mut l, mut r) = (0.0, 0.0);
                    let bright = (io.p[1] + io.i(1, s) * 0.1).clamp(0.0, 1.3);
                    for v in 0..N {
                        if a[v].idle() && !p.held[v] { continue }
                        let e = a[v].run(p.held[v], again[v], at, de, stay, re);
                        again[v] = false;
                        t[v] += inv;
                        let dt = hz(p.volts(v) + io.i(0, s)) * inv;
                        c[v].step(dt.min(0.45));
                        let mut push = 0.0;
                        for k in 0..2 {
                            // (What would fold back over the top is turned down instead.)
                            let step = dt * ratio[k] * (1.0 + (k as f32 * 0.0007));
                            m[v][k].step(step.min(0.45));
                            let tame = (1.0 - step * 2.6).clamp(0.0, 1.0);
                            push += m[v][k].sin() * deep[k] * bright * bright * 1.5 * tame * mix((-t[v] * fall[k]).fade(), 1.0, stay * 0.6) * (0.4 + 0.6 * p.vel[v]);
                        }
                        push *= 1.0 + lfo.sin() * io.p[5] * 0.5;
                        let y = (c[v].sin() * (1.0 - io.p[7] * 0.5) + soft(sin1(c[v].0 + push * 0.159) * (1.0 + io.p[7] * 5.0))) * 0.6 * e * (0.3 + 0.7 * p.vel[v]);
                        let pan = 0.5 + ((v * 5 % 8) as f32 - 3.5) * 0.1 * io.p[6];
                        l += y * (1.0 - pan);
                        r += y * pan;
                    }
                    d.push(l + r);
                    let wide = d.read((0.013 + lfo.sin() * 0.002) * sr) * io.p[6] * 0.35;
                    let (l, r) = (soft((l + wide) * 0.8) * 5.0 * io.p[8], soft((r - wide) * 0.8) * 5.0 * io.p[8]);
                    io.o(0, s, l);
                    io.o(1, s, r);
                    io.air[s] = (l + r) * io.p[9] * 0.09;
                }
            })
        }).deck(28.4, 8.4),
        def("organ", "TONEWHEEL ORGAN", Machine, "Nine bars to pull for nine sets of pipes, a click when you press and a horn that spins: slow for the verse, fast for the shout.", &[
            &bars[..], &[amt("CLICK", 0.3), sw("SPIN", &["STILL", "SLOW", "FAST"], 1), amt("DRIVE", 0.3), knob("LEVEL", 0.0, 1.5, 0.8), amt("SPEAKER", 0.4), inp("PITCH"), out("LEFT"), out("RIGHT"), Ctl::Keys { from: 36, n: 61 }],
        ].concat(), |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const N: usize = 12;
            const R: [f32; 9] = [0.5, 1.498_3, 1.0, 2.0, 2.996_6, 4.0, 5.039_7, 5.993_2, 8.0];
            let (mut p, mut ph, mut e, mut n) = (Pool::<N>::new(), [[Phase(0.0); 9]; N], [One(0.0); N], Noise::new(mk.seed));
            let (mut horn, mut speed, mut d, mut tick, mut cap) = (Phase(0.0), 0.7f32, Line::seconds(0.02, sr), 0.0f32, One(0.0));
            Box::new(move |io| {
                p.take(io.notes);
                if p.hit.iter().any(|h| *h) { tick = 1.0 }
                let k = pole(3800.0, sr);
                for s in 0..BLOCK {
                    speed += ([0.0, 0.75, 6.4][io.sw(10)] - speed) * inv * 1.6;
                    horn.step(speed * inv);
                    let mut y = 0.0;
                    for v in 0..N {
                        let g = e[v].lp(p.held[v] as u8 as f32, 0.006);
                        if g < 1e-4 { continue }
                        let dt = hz(p.volts(v) + io.i(0, s)) * inv;
                        for b in 0..9 {
                            // The highest pipes fold back an octave, as they do.
                            let mut q = dt * R[b];
                            while q > 0.12 { q *= 0.5 }
                            ph[v][b].step(q);
                            y += ph[v][b].sin() * io.p[b] * io.p[b] * g;
                        }
                    }
                    tick *= 1.0 - 260.0 * inv;
                    y += cap.lp(n.next(), k) * tick * io.p[9] * 2.0;
                    let g = 1.0 + io.p[11] * io.p[11] * 7.0;
                    let y = soft(y * 0.2 * g) / g.powf(0.6);
                    d.push(y);
                    let far = horn.sin();
                    let turn = if speed < 0.02 { 0.0 } else { 1.0 };
                    let l = d.read((0.004 + 0.0007 * far * turn) * sr) * (1.0 - 0.3 * far * turn);
                    let r = d.read((0.004 - 0.0007 * far * turn) * sr) * (1.0 + 0.3 * far * turn);
                    io.o(0, s, l * 6.5 * io.p[12]);
                    io.o(1, s, r * 6.5 * io.p[12]);
                    io.air[s] = (l + r) * io.p[13] * io.p[12] * 0.55;
                }
            })
        }).deck(34.4, 10.6),
        def("groovebox", "GROOVE MACHINE", Machine, "Drums, bass and chords in one box, all in one key. SONG plays a groove at once; turn it to MINE and switch the steps yourself. The big knob closes the filter one way and thins it out the other.", &[
            sw("SONG", &["MINE", "HOUSE", "HALF TIME", "BROKEN"], 1), sw("KEY", &["C", "D", "E", "F", "G", "A", "B"], 5), knob("FILTER", -1.0, 1.0, 0.0).big(), amt("SPACE", 0.3), amt("DRUMS", 0.9), amt("BASS", 0.8), amt("CHORDS", 0.6), knob("LEVEL", 0.0, 1.5, 0.8), amt("SPEAKER", 0.35),
            steps("KICK", 16), steps("SNARE", 16), steps("HAT", 16), steps("BASS", 16), steps("CHORD", 16), out("LEFT"), out("RIGHT"), out("DRUMS"), out("BASS"), out("CHORDS"), out("KICK"),
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const SONGS: [[u16; 5]; 3] = [[0x1111, 0x1010, 0x4444, 0xb6da, 0x0848], [0x0401, 0x0100, 0x5555, 0x0c25, 0x0011], [0x0409, 0x1010, 0xd5b5, 0x2492, 0x1088]];
            let mut d: [Drum; 3] = std::array::from_fn(|n| Drum::new(mk.seed + n as u64));
            let (mut b, mut bf, mut be, mut bv) = ([Phase(0.0), Phase(0.0)], Svf::default(), 0.0f32, -2.0f32);
            let (mut c, mut cf, mut ce, mut cv) = ([[Phase(0.0), Phase(0.37)]; 4], [Svf::default(); 2], 0.0f32, [0.0f32; 4]);
            let (mut f, mut echo, mut last, mut trig, mut soften) = ([Svf::default(); 2], [Line::seconds(1.6, sr), Line::seconds(1.6, sr)], -1i64, 0.0f32, [One(0.0); 2]);
            Box::new(move |io| {
                let song = io.sw(0);
                let on = |io: &Io, row: usize, k: usize| if song == 0 { io.on(9 + row * 16 + k) } else { SONGS[song - 1][row] >> k & 1 == 1 };
                let root = [0.0, 2.0, 4.0, 5.0, 7.0, -3.0, -1.0][io.sw(1)];
                let fv = io.p[2];
                let (g, k) = if fv < 0.0 { (svf_g(18_000.0 * (fv * 7.4).two(), sr), 0.75) } else { (svf_g(20.0 * (fv * 7.6).two(), sr), 0.75) };
                let (bd, cd) = ((-inv * 5.5).fade(), (-inv * 3.2).fade());
                let mut low = 0.0f32;
                for s in 0..BLOCK {
                    let (now, new) = sixteenth(io, s, &mut last);
                    if new && let Some(now) = now {
                        let (k, bar) = ((now % 16) as usize, now / 16);
                        for r in 0..3 { if on(io, r, k) { d[r].hit(if k.is_multiple_of(4) { 0.95 } else { 0.75 }); if r == 0 { trig = 0.012 * sr } } }
                        let degree = [0, 5, 3, 4][(bar % 4) as usize];
                        if on(io, 3, k) {
                            let hop = [0, 0, 7, 0, 2, 0, 4, 7][(dice(mk_seed(k), 3) * 7.99) as usize];
                            bv = (minor(degree + hop) + root) / 12.0 - 2.0;
                            if degree > 3 { bv -= 1.0 }
                            be = 1.0;
                        }
                        if on(io, 4, k) {
                            for (n, up) in [0, 2, 4, 6].into_iter().enumerate() { cv[n] = (minor(degree + up - if degree > 2 { 7 } else { 0 }) + root) / 12.0 }
                            ce = 1.0;
                        }
                        io.mem[40] = k as f64 + 1.0;
                    }
                    if now.is_none() { io.mem[40] = 0.0 }
                    let kick = d[0].run(0, sr, 1.0, 0.1);
                    let beat = kick * 1.1 + d[1].run(if song == 1 { 4 } else { 1 }, sr, 1.0, 0.4) * 0.65 + d[2].run(2, sr, 1.0, 0.2) * 0.4;
                    low = low.max(kick.abs());
                    be *= bd;
                    ce *= cd;
                    let dt = hz(bv) * inv;
                    b[0].step(dt); b[1].step(dt * 0.5);
                    let bass = bf.run(b[0].saw(dt) * 0.7 + b[1].sin() * 0.7, svf_g(120.0 * (be * 3.6).two(), sr), 0.55).lp * be.powf(0.6).min(1.0);
                    let mut ch = [0.0f32; 2];
                    for n in 0..4 {
                        for side in 0..2 {
                            let dt = hz(cv[n] + (side as f32 - 0.5) * 0.008) * inv;
                            c[n][side].step(dt);
                            ch[side] += c[n][side].saw(dt);
                        }
                    }
                    let duck = 1.0 - (io.mem[41] as f32).min(0.6);
                    let mut both = [0.0f32; 2];
                    for side in 0..2 {
                        let x = cf[side].run(ch[side] * 0.3, svf_g(300.0 * (ce * 3.4).two(), sr), 0.5).lp * ce.sqrt();
                        ch[side] = x;
                        let mut y = beat * io.p[4] + (bass * io.p[5] * 0.95 + x * io.p[6] * 0.9) * duck;
                        let back = echo[1 - side].read(((0.75 * 60.0 / io.beat.bpm.max(40.0)) * sr).min(1.55 * sr));
                        echo[side].push(soften[side].lp(x * io.p[6] * 0.8 + beat * 0.08 + back * 0.55, 0.3));
                        y += back * io.p[3];
                        let q = f[side].run(y, g, k);
                        y = if fv < -0.01 { q.lp } else if fv > 0.01 { q.hp } else { y };
                        both[side] = soft(y * 0.85) * 5.6 * io.p[7];
                        io.o(side, s, both[side]);
                    }
                    io.o(2, s, beat * 5.0);
                    io.o(3, s, bass * 5.0);
                    io.o(4, s, (ch[0] + ch[1]) * 2.5);
                    trig -= 1.0;
                    io.o(5, s, if trig > 0.0 { GATE } else { 0.0 });
                    io.air[s] = (both[0] + both[1]) * io.p[8] * 0.1;
                }
                io.mem[41] = (io.mem[41] * 0.985).max(low as f64 * 0.7);
            })
        }).deck(8.9, 13.0),
        def("humbox", "DRONE MACHINE", Machine, "Six notes that never end. Slide them in and out, let them drift, and stand in the middle of it. Good at two in the morning.", &[
            &hums[..], &[semi("KEY", 12.0), sw("SOUND", &["STRINGS", "REEDS", "PIPES", "GLASS"], 0), freq("COLOUR", 100.0, 9000.0, 1300.0).big(), amt("DRIFT", 0.4), amt("SPACE", 0.5), knob("LEVEL", 0.0, 1.5, 0.7), amt("SPEAKER", 0.0), inp("PITCH"), inp("COLOUR"), out("LEFT"), out("RIGHT")],
        ].concat(), |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const N: [f32; 6] = [-24.0, -17.0, -12.0, -9.0, 2.0, 12.0];
            let (mut ph, mut w, mut lvl, mut f, mut hall) = ([[Phase(0.1), Phase(0.6), Phase(0.3)]; 6], [Phase(0.0); 6], [One(0.0); 6], [Svf::default(); 2], Hall::new(sr));
            for (n, w) in w.iter_mut().enumerate() { w.0 = n as f32 * 0.17 }
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let mut both = [0.0f32; 2];
                    for v in 0..6 {
                        w[v].step((0.05 + v as f32 * 0.013) * inv);
                        let g = lvl[v].lp(io.p[v] * io.p[v] * (1.0 - io.p[9] * 0.5 * (0.5 + 0.5 * w[v].sin())), 0.0006);
                        if g < 1e-4 { continue }
                        let base = (N[v] + io.p[6]) / 12.0 + io.i(0, s) + w[v].sin() * io.p[9] * 0.003;
                        for k in 0..3 {
                            let dt = hz(base + (k as f32 - 1.0) * 0.0045) * inv;
                            ph[v][k].step(dt);
                            let p = ph[v][k];
                            let y = match io.sw(7) { 0 => p.saw(dt) * 0.6, 1 => p.pulse(dt, 0.28 + 0.1 * w[v].sin()) * 0.5, 2 => p.sin() + sin1(p.0 * 2.0) * 0.4 + sin1(p.0 * 3.0) * 0.2, _ => sin1(p.0 + sin1(p.0 * 4.0) * 0.12) } * g;
                            both[0] += y * [0.8, 0.5, 0.2][k];
                            both[1] += y * [0.2, 0.5, 0.8][k];
                        }
                    }
                    let gf = svf_g(io.p[8] * (io.i(1, s) * 0.6).two(), sr);
                    let x: [f32; 2] = std::array::from_fn(|c| f[c].run(both[c] * 0.5, gf, 1.1).lp);
                    let wet = hall.run(x[0], x[1], 0.95, 6.5, 4200.0);
                    let out: [f32; 2] = std::array::from_fn(|c| soft((x[c] * (1.0 - io.p[10] * 0.5) + wet[c] * io.p[10]) * 1.1) * 5.0 * io.p[11]);
                    io.o(0, s, out[0]);
                    io.o(1, s, out[1]);
                    io.air[s] = (out[0] + out[1]) * io.p[12] * 0.1;
                }
            })
        }).deck(8.4, 8.6),
        def("siren", "DUB SIREN", Machine, "Hold a button, flood the room. Everybody's favourite way to end an argument.", &[
            push("WAIL"), push("LASER"), push("HORN"), push("DROP"), freq("PITCH", 80.0, 1600.0, 420.0), freq("SPEED", 0.3, 18.0, 4.0), amt("ECHO", 0.6), amt("AGAIN", 0.6), knob("LEVEL", 0.0, 1.5, 0.7), amt("SPEAKER", 0.5), inp("TRIG"), out("OUT"),
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            let (mut a, mut w, mut t, mut g, mut d, mut lp, mut e, mut h) = ([Phase(0.0); 4], Phase(0.0), [9.0f32; 4], [One(0.0); 4], Line::seconds(1.2, sr), One(0.0), [Edge::default(); 4], Dc::default());
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let mut y = 0.0;
                    w.step(io.p[5] * inv);
                    for k in 0..4 {
                        let hold = io.on(k) || k == 0 && io.i(0, s) > 1.0;
                        if e[k].rise(if hold { 8.0 } else { 0.0 }) { t[k] = 0.0 }
                        t[k] += inv;
                        let v = g[k].lp(hold as u8 as f32, 0.003);
                        if v < 1e-4 { continue }
                        let f = match k { 0 => io.p[4] * (w.tri() * 0.7).two(), 1 => io.p[4] * 5.0 * (-(t[k] * io.p[5]).part() * 4.0).two(), 2 => io.p[4] * 0.75, _ => io.p[4] * 2.0 * (-t[k] * 1.6).two() };
                        let dt = (f.max(20.0) * inv).min(0.4);
                        a[k].step(dt);
                        y += v * match k { 0 => a[k].pulse(dt, 0.5) * 0.7, 1 => a[k].saw(dt), 2 => soft((a[k].saw(dt) + sin1(a[k].0 * 1.5) + sin1(a[k].0 * 2.02)) * 1.6), _ => a[k].sin() * 1.4 };
                    }
                    let back = d.read(0.375 * 2.0 * 60.0 / io.beat.bpm.clamp(50.0, 240.0) * sr);
                    d.push(lp.lp(soft(y * 0.7 + back * io.p[7] * 1.02), 0.32));
                    let y = h.run(soft(y * 0.6 + back * io.p[6]) * 5.0 * io.p[8]);
                    io.o(0, s, y);
                    io.air[s] = y * io.p[9] * 0.2;
                }
            })
        }).deck(6.4, 5.6),
        def("thumbs", "THUMB PIANO", Machine, "Eight tongues of steel on a wooden box. Every note goes with every other, so nobody can play it wrong.", &[
            semi("TUNE", 12.0), amt("RING", 0.5), amt("BUZZ", 0.2), knob("MICS", 0.0, 2.0, 1.0), out("MIC"), Ctl::Pads { n: 8 },
        ], |mk| {
            let inv = 1.0 / mk.sr;
            const NOTE: [f32; 8] = [0.0, 3.0, 5.0, 7.0, 10.0, 12.0, 15.0, 17.0];
            let (mut ph, mut t, mut v, mut n) = ([[Phase(0.0); 3]; 8], [99.0f32; 8], [0.0f32; 8], Noise::new(mk.seed));
            let mut lv = [One(0.0); 8];
            Box::new(move |io| {
                for k in io.notes.iter().filter(|k| k.on) { let i = k.note as usize % 8; t[i] = 0.0; v[i] = k.vel }
                for s in 0..BLOCK {
                    let mut y = 0.0;
                    for i in 0..8 {
                        if t[i] > 6.0 { continue }
                        t[i] += inv;
                        let f = hz((NOTE[i] + io.p[0]) / 12.0) * inv;
                        let g = lv[i].lp(v[i], 0.02);
                        let slow = 1.1 / (0.25 + io.p[1] * 1.6);
                        for (q, r) in [1.0, 5.4, 11.2].into_iter().enumerate() { ph[i][q].step((f * r).min(0.45)); }
                        let x = ph[i][0].sin() * (-t[i] * 2.2 * slow).fade() + ph[i][1].sin() * (-t[i] * 14.0).fade() * 0.25 + ph[i][2].sin() * (-t[i] * 40.0).fade() * 0.1;
                        y += (x + n.next() * (ph[i][0].sin() * 0.5).max(0.0) * io.p[2] * 0.3 * (-t[i] * 5.0).fade()) * g;
                    }
                    let y = soft(y * 0.7);
                    io.o(0, s, y * 5.0 * io.p[3]);
                    io.air[s] = y * 0.6;
                }
            })
        }).deck(5.4, 6.6),
        def("bowls", "SINGING BOWLS", Machine, "Four bronze bowls. Strike one, wait, strike another. The room does the rest.", &[
            semi("TUNE", 12.0), secs("RING", 1.0, 20.0, 8.0), knob("MICS", 0.0, 2.0, 1.0), inp("STRIKE"), out("MIC L"), out("MIC R"), Ctl::Pads { n: 4 },
        ], |mk| {
            let inv = 1.0 / mk.sr;
            const NOTE: [f32; 4] = [-12.0, -5.0, 0.0, 2.0];
            const PART: [(f32, f32, f32); 4] = [(1.0, 1.0, 1.0), (2.71, 0.5, 1.7), (5.12, 0.28, 3.0), (8.1, 0.13, 6.0)];
            let (mut ph, mut t, mut v, mut lv, mut e, mut next) = ([[[Phase(0.0); 2]; 4]; 4], [99.0f32; 4], [0.0f32; 4], [One(0.0); 4], Edge::default(), 0usize);
            Box::new(move |io| {
                for k in io.notes.iter().filter(|k| k.on) { let i = k.note as usize % 4; t[i] = 0.0; v[i] = k.vel }
                for s in 0..BLOCK {
                    if e.rise(io.i(0, s)) { next = (next + 3) % 4; t[next] = 0.0; v[next] = 0.7 }
                    let mut y = [0.0f32; 2];
                    for i in 0..4 {
                        if t[i] > io.p[1] * 1.6 { continue }
                        t[i] += inv;
                        let f = hz((NOTE[i] + io.p[0]) / 12.0) * inv;
                        let g = lv[i].lp(v[i], 0.002) * (t[i] * 140.0).min(1.0);
                        for (q, (r, k, fast)) in PART.into_iter().enumerate() {
                            let env = (-t[i] * fast * 5.0 / io.p[1]).fade() * k * g;
                            // Each part is two that are not quite the same: it beats.
                            for c in 0..2 {
                                ph[i][q][c].step((f * r + (c as f32 * 0.9 + q as f32 * 0.23) * inv).min(0.45));
                                y[(c + i) & 1] += ph[i][q][c].sin() * env;
                                y[(c + i + 1) & 1] += ph[i][q][c].sin() * env * 0.5;
                            }
                        }
                    }
                    let y = y.map(|y| soft(y * 0.34));
                    io.o(0, s, y[0] * 5.0 * io.p[2]);
                    io.o(1, s, y[1] * 5.0 * io.p[2]);
                    io.air[s] = (y[0] + y[1]) * 0.45;
                }
            })
        }).deck(5.4, 6.6),
        def("musicbox", "MUSIC BOX", Machine, "A drum with pins and a comb of steel teeth. WIND it up and it plays; put the pins where you like and it plays you.", &[
            tog("WIND", false), sw("TUNE", &["MINE", "SNOW", "ATTIC", "LULLABY"], 1), sw("PACE", &["SLOW", "WALK", "RUN"], 1), semi("KEY", 12.0), knob("MICS", 0.0, 2.0, 1.0), steps("C2", 16), steps("G", 16), steps("F", 16), steps("D#", 16), steps("D", 16), steps("C", 16), steps("G1", 16), steps("C1", 16), out("MIC"), out("PITCH"), out("TRIG"),
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const NOTE: [f32; 8] = [12.0, 7.0, 5.0, 3.0, 2.0, 0.0, -5.0, -12.0];
            // Which teeth each pin row plucks, a bit each.
            const SONGS: [[u8; 16]; 3] = [[0xa1, 0x02, 0x08, 0x02, 0x41, 0x04, 0x08, 0x10, 0xa2, 0x08, 0x01, 0x08, 0x50, 0x08, 0x20, 0x00], [0xa0, 0, 0x08, 0x10, 0x20, 0, 0x42, 0, 0x84, 0, 0x02, 0x04, 0x48, 0, 0x10, 0], [0x82, 0, 0, 0x04, 0x48, 0, 0x04, 0, 0xa1, 0, 0, 0x02, 0x44, 0x08, 0x10, 0]];
            let (mut ph, mut t, mut last, mut v, mut trig) = ([[Phase(0.0); 3]; 8], [99.0f32; 8], -1i64, 0.0f32, 0.0f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let rate = [1.0, 2.0, 4.0][io.sw(2)];
                    if io.on(0) {
                        let b = if io.beat.playing { io.beat_at(s) * rate + 1e-6 } else { io.mem[0] };
                        io.mem[0] += rate * io.beat.bpm.max(20.0) as f64 / 60.0 / sr as f64;
                        let now = b.down() as i64;
                        if now != last {
                            last = now;
                            let k = now.rem_euclid(16) as usize;
                            let song = io.sw(1);
                            for i in 0..8 {
                                if if song == 0 { io.on(5 + i * 16 + k) } else { SONGS[song - 1][k] >> i & 1 == 1 } { t[i] = 0.0; v = (NOTE[i] + io.p[3]) / 12.0; trig = 0.012 * sr }
                            }
                            io.mem[40] = k as f64 + 1.0;
                        }
                    } else { io.mem[40] = 0.0 }
                    let mut y = 0.0;
                    for i in 0..8 {
                        if t[i] > 4.0 { continue }
                        t[i] += inv;
                        let f = hz((NOTE[i] + io.p[3]) / 12.0 + 1.0) * inv;
                        for (q, r) in [1.0, 6.27, 17.5].into_iter().enumerate() { ph[i][q].step((f * r).min(0.45)); }
                        let up = (t[i] * 900.0).min(1.0);
                        y += up * (ph[i][0].sin() * (-t[i] * 2.4).fade() + ph[i][1].sin() * (-t[i] * 11.0).fade() * 0.2 + ph[i][2].sin() * (-t[i] * 60.0).fade() * 0.08);
                    }
                    let y = soft(y * 0.45);
                    io.o(0, s, y * 5.0 * io.p[4]);
                    io.o(1, s, v);
                    trig -= 1.0;
                    io.o(2, s, if trig > 0.0 { GATE } else { 0.0 });
                    io.air[s] = y * 0.5;
                }
            })
        }).deck(8.6, 10.4),
        def("radio", "RADIO", Machine, "Five stations that do not exist, with hiss between them: slow lights, a dance floor, tiny games, late chords and the numbers. Plug it into something and steal from it.", &[
            tog("POWER", true), knob("DIAL", 88.0, 108.0, 98.0).unit("MHz").big(), amt("TONE", 0.7), amt("SPEAKER", 0.4), led("ON AIR", Tint::Amber), out("OUT"),
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            const AT: [f32; 5] = [90.0, 94.0, 98.0, 102.0, 106.0];
            let (mut n, mut ph, mut f, mut lp, mut time, mut lv, mut drum) = (Noise::new(mk.seed), [Phase(0.0); 8], [Svf::default(); 3], [One(0.0); 3], 0.0f64, [One(0.0); 3], [Drum::new(3), Drum::new(4)]);
            let mut last = -1i64;
            Box::new(move |io| {
                let near = (0..5).min_by(|a, b| (AT[*a] - io.p[1]).abs().total_cmp(&(AT[*b] - io.p[1]).abs())).unwrap_or(0);
                let clear = (1.25 - (AT[near] - io.p[1]).abs()).clamp(0.0, 1.0);
                for s in 0..BLOCK {
                    time += inv as f64;
                    let t = time * [0.25, 2.1, 4.4, 0.9, 2.6][near];
                    let now = t.down() as i64;
                    let into = t.part() as f32;
                    let new = now != last;
                    last = now;
                    let d = |k: u64| dice(now as u64 ^ 0x51 ^ (near as u64) << 40, k);
                    let mut osc = |i: usize, v: f32, kind: u8| { let dt = hz(v) * inv; ph[i].step(dt); match kind { 0 => ph[i].sin(), 1 => ph[i].saw(dt), _ => ph[i].pulse(dt, 0.25) } };
                    let y = match near {
                        0 => { let bar = [0i64, 3, 5, 4][(now & 3) as usize]; (0..4).map(|i| osc(i, minor(bar + i as i64 * 2) / 12.0 - 1.0 + i as f32 * 0.002, 1)).sum::<f32>() * 0.16 * (into * PI).sin().max(0.0).sqrt() }
                        1 => {
                            if new { drum[0].hit(0.9) }
                            if new && now & 1 == 1 { drum[1].hit(0.7) }
                            let off = (into - 0.5).max(0.0) * 2.0;
                            drum[0].run(0, sr, 1.0, 0.0) * 0.9 + drum[1].run(4, sr, 1.0, 0.0) * 0.4 + (0..3).map(|i| osc(i, minor([0, 0, 5, 3][(now >> 3 & 3) as usize] + i as i64 * 2) / 12.0, 1)).sum::<f32>() * 0.16 * if into > 0.5 { (-off * 5.0).fade() } else { 0.0 }
                        }
                        2 => osc(0, minor((d(1) * 10.0) as i64) / 12.0 + 1.0, 2) * 0.35 * (-into * 3.0).fade() + osc(1, minor([0, 3, 4, 2][(now >> 3 & 3) as usize]) / 12.0 - 1.0, 2) * 0.25,
                        3 => { let bar = [1i64, 4, 0, 5][(now >> 1 & 3) as usize]; (0..4).map(|i| osc(i, minor(bar + i as i64 * 2) / 12.0, 0)).sum::<f32>() * 0.22 * (-into * 1.4).fade() + osc(4, minor(bar + (d(2) * 9.0) as i64) / 12.0 + 1.0, 0) * 0.3 * (-into * 2.6).fade() }
                        _ => {
                            let word = now % 6 < 4;
                            let v = [(700.0, 1200.0), (400.0, 2100.0), (450.0, 850.0), (320.0, 2500.0), (640.0, 1750.0)][(d(3) * 4.99) as usize];
                            let x = osc(0, -0.9 + d(4) * 0.12 - into * 0.1, 1);
                            (f[0].run(x, svf_g(v.0, sr), 0.12).bp * 0.5 + f[1].run(x, svf_g(v.1, sr), 0.1).bp * 0.3) * if word { (into * PI).sin().max(0.0) } else { 0.0 }
                        }
                    };
                    let on = lv[0].lp(io.on(0) as u8 as f32, 0.002);
                    let c = lv[1].lp(clear, 0.002);
                    let hiss = f[2].run(n.next(), svf_g(2600.0, sr), 0.7);
                    let x = y * c + (hiss.bp * 0.35 + hiss.lp * 0.1) * (1.0 - c).powf(1.4) + hiss.bp * 0.012;
                    // Small and round, like all of them.
                    let x = lp[0].lp(x, pole(1500.0 + io.p[2] * 7000.0, sr));
                    let x = x - lp[1].lp(x, pole(140.0, sr));
                    let y = soft(x * 1.5) * on * 4.6;
                    io.o(0, s, y);
                    io.air[s] = y * io.p[3] * 0.18;
                }
                io.leds[0] = clear * io.p[0];
            })
        }).deck(5.6, 5.0),
        def("tv", "TELEVISION", Stage, "Plug in some sound and it draws it, in eight ways. With nothing plugged in it still finds something to show. The ninth channel is the studio computer.", &tv, television).deck(8.4, 5.4),
        def("oldtv", "OLD TELEVISION", Stage, "The same channels, with legs and an aerial. It has seen things.", &tv, television).deck(8.4, 5.4),
        def("wallscreen", "BIG SCREEN", Stage, "The television, for the whole wall. Dim the lights first.", &tv, television).deck(8.4, 5.4),
        def("projector", "PROJECTOR", Stage, "Throws the television on the wall behind it: the further away, the bigger. Stand it on a table and dim the lights. On channel 9 everybody can follow what is done at the computer.", &tv, television).deck(8.4, 5.4),
        def("spot", "STAGE LIGHT", Stage, "A lamp with ears. On SOUND it follows what is plugged in; PULSE and BLINK keep time with the clock. DIM and HUE take any voltage.", &light, stage_light).deck(5.4, 5.4),
        def("laser", "LASER FAN", Stage, "Beams that open and close with the music.", &light, stage_light).deck(5.4, 5.4),
        def("tubes", "LIGHT TUBES", Stage, "Five tubes of light that dance to what they hear.", &light, stage_light).deck(5.4, 5.4),
    ]
}

/// The groove machine's bass always hops the same way.
fn mk_seed(k: usize) -> u64 {
    k as u64 * 7919 + 11
}
