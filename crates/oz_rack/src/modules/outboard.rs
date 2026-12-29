//! Nineteen-inch effects: rooms, echoes, motion and a few things there is no name for.

use super::{kit::*, units::*};

/// Moves pitch without moving time: two taps slide along a line and fade into each other.
pub(super) struct Shift {
    line: Line,
    at: Phase,
    long: f32,
}

impl Shift {
    pub fn new(seconds: f32, sr: f32) -> Self {
        Self { line: Line::seconds(seconds * 1.2, sr), at: Phase(0.0), long: seconds * sr }
    }
    #[inline]
    pub fn run(&mut self, x: f32, ratio: f32) -> f32 {
        self.line.push(x);
        self.at.step((1.0 - ratio) / self.long);
        let tap = |p: f32| { let w = sin1(p * 0.5); self.line.read(2.0 + p * self.long) * w * w };
        tap(self.at.0) + tap((self.at.0 + 0.5).part())
    }
}

/// A steel plate: short, thick and bright, with no echo to be heard in it.
struct Plate {
    smear: [Line; 6],
    hall: Hall,
}

/// Everything one box can do, for the one with a dial of programs.
const PROGRAMS: &[&str] = &["BIG HALL", "SMALL ROOM", "GATED", "REVERSE", "SLAP ECHO", "PING PONG", "CHORUS", "FLANGE", "OCTAVE UP", "OCTAVE DN", "DETUNE", "TREMOLO", "PAN", "WAH", "RADIO", "RING"];

fn time(io: &Io, free: f32, sync: usize) -> f32 {
    if sync == 0 { free } else { [1.0, 0.75, 0.5, 1.0 / 3.0, 0.25][(sync - 1).min(4)] * 60.0 / io.beat.bpm }
}
const SYNC: &[&str] = &["FREE", "1/4", "1/8 D", "1/8", "1/8 T", "1/16"];

pub fn all() -> Vec<Def> {
    let echo = [Ctl::Screen(Show::Number), ON, secs("TIME", 0.005, 2.5, 0.4).big(), sw("SYNC", SYNC, 2), amt("AGAIN", 0.4), freq("TOP", 800.0, 16_000.0, 6000.0), freq("BOTTOM", 16.0, 1200.0, 150.0), amt("SWAY", 0.15), sw("WAY", &["STRAIGHT", "CROSS"], 1), tog("HOLD", false), amt("DUCK", 0.0), amt("MIX", 0.35), L, R, OL, OR];
    vec![
        def("x_hall", "BIG DIGITAL HALL", Effect, "The one on every record with a big room on it. BODY is how large, TIME how long, BEFORE how far away the walls are. HOLD keeps the air still.", &[
            BARS, ON, secs("TIME", 0.2, 30.0, 3.5).big(), amt("BODY", 0.75), secs("BEFORE", 0.001, 0.3, 0.02), freq("TOP", 800.0, 16_000.0, 7000.0), freq("LOW CUT", 16.0, 800.0, 90.0), sw("ROOM", &["CHAMBER", "HALL", "CHURCH", "CANYON"], 1), tog("HOLD", false), amt("SWIM", 0.2), amt("MIX", 0.35), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut hall, mut pre, mut cut, mut w, mut v) = (Hall::new(sr), [Line::seconds(0.33, sr), Line::seconds(0.33, sr)], Tone::default(), Phase(0.0), [0.0f32; 16]);
            let mut n = 0usize;
            stereo(mk, move |io, s, x| {
                let hold = io.on(7);
                let size = [0.35, 0.7, 0.9, 1.0][io.sw(6)] * (0.3 + io.p[2] * 0.7);
                w.step(0.37 / sr);
                let y = cut.cut(x.map(|x| if hold { 0.0 } else { x }), svf_g(io.p[5], sr));
                for c in 0..2 { pre[c].push(y[c]) }
                let back = (io.p[3] + io.sw(6) as f32 * 0.012) * sr + (w.sin() + 1.0) * io.p[8] * 60.0;
                let r = hall.run(pre[0].read(back), pre[1].read(back * 1.03), size, if hold { 1e5 } else { io.p[1] * [0.6, 1.0, 1.5, 2.0][io.sw(6)] }, if hold { 19_000.0 } else { io.p[4] });
                if s == 0 {
                    // The tail as it was a moment ago, bar by bar.
                    n += 1;
                    if n.is_multiple_of(60) { v.rotate_right(1); v[0] = 0.0 }
                    v[0] = v[0].max(r[0].abs().max(r[1].abs()) * 0.3);
                    for k in 0..128 { io.screen[k] = if k % 8 == 7 { 0.0 } else { v[k / 8].sqrt() } }
                }
                std::array::from_fn(|c| mix(x[c], r[c] * 1.5, io.p[9]))
            })
        }).unit(2),
        def("x_plate", "STEEL PLATE", Effect, "A sheet of steel as big as a door, shaken by the sound. Thick at once, no echo. The voice of half the records you love.", &[
            VU, ON, secs("TIME", 0.3, 8.0, 2.2).big(), secs("BEFORE", 0.001, 0.2, 0.01), freq("LOW CUT", 16.0, 1000.0, 180.0), amt("BRIGHT", 0.7), amt("MIX", 0.35), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut p, mut pre, mut cut, mut v) = (Plate { smear: std::array::from_fn(|n| Line::seconds(0.02 + n as f32 * 0.002, sr)), hall: Hall::new(sr) }, Line::seconds(0.22, sr), Tone::default(), One(0.0));
            stereo(mk, move |io, s, x| {
                let y = cut.cut(x, svf_g(io.p[3], sr));
                pre.push((y[0] + y[1]) * 0.6);
                let mut d = [pre.read(io.p[2] * sr); 2];
                for (n, line) in p.smear.iter_mut().enumerate() { d[n & 1] = line.allpass(d[n & 1], [0.0021, 0.0027, 0.0049, 0.0057, 0.0083, 0.0097][n] * sr, 0.66) }
                let r = p.hall.run(d[0], d[1], 0.16, io.p[1], 2500.0 + io.p[4] * 13_000.0);
                let m = v.lp((r[0].abs() + r[1].abs()) * 0.5, glide(0.12, sr));
                if s == 0 { io.screen[0] = needle(level(m * 2.0)) }
                std::array::from_fn(|c| mix(x[c], r[c] * 1.4, io.p[5]))
            })
        }).unit(3),
        def("x_spring", "SPRING TANK", Effect, "Three springs in a steel box. It drips. Hit SHAKE and the whole thing crashes like a tray of cutlery.", &[
            VU, ON, amt("DRIP", 0.6).big(), secs("TIME", 0.5, 5.0, 2.2), att("TONE", 0.0), push("SHAKE"), amt("MIX", 0.35), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut chirp, mut line, mut f, mut lp, mut n, mut hit, mut e, mut v) = (std::array::from_fn::<[Line; 14], 3, _>(|_| std::array::from_fn(|_| Line::new(64))), std::array::from_fn::<Line, 3, _>(|_| Line::seconds(0.09, sr)), Tone::default(), [One(0.0); 3], Noise::new(mk.seed), 0.0f32, Edge::default(), One(0.0));
            stereo(mk, move |io, s, x| {
                if e.rise(io.p[4] * 5.0) { hit = 1.0 }
                hit *= 1.0 - 14.0 / sr;
                let push = (x[0] + x[1]) * 0.5 + n.next() * hit * hit * 9.0;
                let mut y = [0.0f32; 2];
                for k in 0..3 {
                    let back = [0.0371, 0.0453, 0.0567][k] * sr;
                    let keep = (-6.9 * back / sr / io.p[2]).fade();
                    let old = lp[k].lp(line[k].read(back), pole(3600.0 + io.p[3] * 1800.0, sr));
                    // (Low notes arrive after high ones: that is the drip.)
                    let mut z = push + old * keep;
                    for (i, a) in chirp[k].iter_mut().enumerate() { z = a.allpass(z, 6.0 + (i % 5) as f32 + k as f32, 0.62 * io.p[1]) }
                    line[k].push(-z);
                    y[0] += old * [0.8, 0.3, 0.55][k];
                    y[1] += old * [0.3, 0.8, 0.55][k];
                }
                let y = f.cut(y, svf_g(190.0, sr));
                let m = v.lp(y[0].abs(), glide(0.1, sr));
                if s == 0 { io.screen[0] = needle(level(m * 2.0)) }
                std::array::from_fn(|c| mix(x[c], soft(y[c] * 0.15) * 6.6, io.p[5]))
            })
        }).unit(2),
        def("x_gated", "GATED ROOM", Effect, "A huge room, and then nothing. Put one snare through it and it is 1984. BACKWARD lets the room arrive before the hit has left.", &[
            led("OPEN", Tint::Red), ON, secs("LENGTH", 0.05, 1.0, 0.28), amt("SIZE", 0.7), sw("SHAPE", &["GATED", "FADING", "BACKWARD"], 0), freq("TOP", 1000.0, 16_000.0, 9000.0), amt("MIX", 0.5), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut hall, mut e, mut t, mut g) = (Hall::new(sr), [One(0.0); 2], 9.0f32, One(0.0));
            stereo(mk, move |io, s, x| {
                let v = x[0].abs().max(x[1].abs());
                let fast = { let k = if v > e[0].0 { glide(0.0006, sr) } else { glide(0.04, sr) }; e[0].lp(v, k) };
                let slow = e[1].lp(v, glide(0.03, sr));
                t += 1.0 / sr;
                if fast > slow * 1.6 + 0.12 && t > 0.06 { t = 0.0 }
                let long = io.p[1];
                let want = if t > long { 0.0 } else { match io.sw(3) { 0 => 1.0, 1 => 1.0 - t / long, _ => (t / long) * (t / long) } };
                let g = g.lp(want, glide(0.003, sr));
                let r = hall.run(x[0], x[1], 0.15 + io.p[2] * 0.6, 2.6, io.p[4]);
                if s == 0 { io.led(0, g) }
                std::array::from_fn(|c| mix(x[c], r[c] * g * 2.6, io.p[5]))
            })
        }).unit(1),
        def("x_echo", "STUDIO DELAY", Effect, "Clean, wide and exactly in time. DUCK keeps the echoes out of the way until you stop. HOLD goes round for ever.", &echo, |mk| {
            let sr = mk.sr;
            let (mut d, mut lp, mut hp, mut t, mut w, mut e) = ([Line::seconds(5.4, sr), Line::seconds(5.4, sr)], [One(0.0); 2], [One(0.0); 2], 0.4 * sr, Phase(0.0), One(0.0));
            stereo(mk, move |io, s, x| {
                let goal = time(io, io.p[1], io.sw(2)).min(5.2);
                t += (goal * sr - t) * glide(0.12, sr);
                w.step(0.5 / sr);
                if s == 0 { io.screen[0] = goal * 1000.0 }
                let hold = io.on(8);
                let old: [f32; 2] = std::array::from_fn(|c| d[c].read(t + (1.0 + if c == 0 { w.sin() } else { -w.sin() }) * io.p[6] * io.p[6] * 0.004 * sr));
                let loud = x[0].abs().max(x[1].abs());
                let v = { let k = if loud > e.0 { glide(0.01, sr) } else { glide(0.3, sr) }; e.lp(loud, k) };
                let cross = io.sw(7) == 1;
                for c in 0..2 {
                    let y = if hold { old[c] } else {
                        let from = old[if cross { 1 - c } else { c }];
                        let from = lp[c].lp(from, pole(io.p[4], sr));
                        let from = hp[c].hp(from, pole(io.p[5], sr));
                        let feed = if cross { if c == 0 { (x[0] + x[1]) * 0.6 } else { 0.0 } } else { x[c] };
                        soft((feed + from * io.p[3] * 1.04) * 0.08) / 0.08
                    };
                    d[c].push(y);
                }
                let wet = io.p[10] * (1.0 - io.p[9] * (v * 0.5).min(1.0));
                std::array::from_fn(|c| x[c] * (1.0 - io.p[10] * 0.4) + old[c] * wet * 1.2)
            })
        }).unit(2),
        def("x_wide", "FOUR-BUTTON CHORUS", Effect, "No knobs, four buttons. Push one, or push two. Makes anything wider and nothing worse.", &[
            led("", Tint::Red), ON, tog("ONE", true), tog("TWO", false), tog("THREE", false), tog("FOUR", false), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut line, mut w, mut a, mut f) = ([Line::seconds(0.04, sr), Line::seconds(0.04, sr)], Phase(0.0), [One(0.0); 4], [One(0.0); 2]);
            stereo(mk, move |io, s, x| {
                let k = glide(0.03, sr);
                let on: [f32; 4] = std::array::from_fn(|n| a[n].lp(io.p[1 + n], k));
                let deep = on[0] * 0.0009 + on[1] * 0.0014 + on[2] * 0.0021 + on[3] * 0.0032;
                w.step((0.22 + 0.2 * on[1] + 0.35 * on[3]) / sr);
                for c in 0..2 { line[c].push(x[c]) }
                let any = (on[0] + on[1] + on[2] + on[3]).min(1.0);
                if s == 0 { io.led(0, any) }
                let y: [f32; 2] = std::array::from_fn(|c| line[c].read((0.009 + if c == 0 { w.tri() } else { -w.tri() } * deep) * sr));
                // (Each side takes the other's moving copy away: wide, and still whole in one speaker.)
                std::array::from_fn(|c| x[c] + (f[c].hp(y[c], pole(150.0, sr)) - y[1 - c] * 0.35) * 0.8 * any)
            })
        }).unit(1),
        def("x_jet", "JET FLANGER", Effect, "Two tape machines playing the same thing, and a thumb on one of the reels. Goes all the way through the middle and out the other side.", &[
            led("WAY", Tint::Blue), ON, knob("SPEED", 0.02, 4.0, 0.15).unit("Hz"), amt("DEEP", 0.8), att("AGAIN", 0.5), att("THUMB", 0.0), sw("MIX", &["PLUS", "MINUS"], 0), inp("THUMB"), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut a, mut dry, mut w, mut old, mut on) = ([Line::seconds(0.03, sr), Line::seconds(0.03, sr)], [Line::seconds(0.03, sr), Line::seconds(0.03, sr)], Phase(0.0), [0.0f32; 2], One(1.0));
            Box::new(move |io| for s in 0..BLOCK {
                let x = [io.i(1, s), io.or(2, s, io.i(1, s))];
                w.step(io.p[1] / sr);
                let go = on.lp(io.p[0], 0.002);
                for c in 0..2 {
                    dry[c].push(x[c]);
                    a[c].push(x[c] + soft(old[c] * 0.15) * 6.0 * io.p[3]);
                    let v = (w.sin() * io.p[2] * if c == 0 { 1.0 } else { 0.92 } + io.p[4] + io.i(0, s) * 0.2).clamp(-1.0, 1.0);
                    old[c] = a[c].read(1.0 + (0.006 + v * 0.0059) * sr);
                    let straight = dry[c].read(1.0 + 0.0045 * sr);
                    let y = (straight + if io.on(5) { -old[c] } else { old[c] }) * 0.7;
                    io.o(c, s, mix(x[c], y, go));
                }
                if s == 0 { io.led(0, w.sin().max(0.0)) }
            })
        }).unit(1),
        def("x_phase", "TWELVE-STAGE PHASER", Effect, "Deep slow swirls. With a cable in SWEEP it moves to your tune instead of its own.", &[
            led("WAY", Tint::Violet), ON, knob("SPEED", 0.02, 8.0, 0.25).unit("Hz"), amt("DEEP", 0.7), sw("STAGES", &["4", "8", "12"], 2), amt("AGAIN", 0.5), freq("MIDDLE", 150.0, 3000.0, 700.0), inp("SWEEP"), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut z, mut w, mut old, mut on) = ([[0.0f32; 12]; 2], Phase(0.0), [0.0f32; 2], One(1.0));
            Box::new(move |io| for s in 0..BLOCK {
                let x = [io.i(1, s), io.or(2, s, io.i(1, s))];
                w.step(io.p[1] / sr);
                let go = on.lp(io.p[0], 0.002);
                let n = [4, 8, 12][io.sw(3)];
                for c in 0..2 {
                    let v = if io.has(0) { io.i(0, s) * 0.2 } else { sin1(w.0 + c as f32 * 0.2) };
                    let g = svf_g(io.p[5] * (v * io.p[2] * 2.6).two(), sr);
                    let a = (g - 1.0) / (g + 1.0);
                    let mut y = x[c] + soft(old[c] * 0.12) * 7.6 * io.p[4];
                    for q in &mut z[c][..n] { let o = a * y + *q; *q = y - a * o; y = o }
                    old[c] = y;
                    io.o(c, s, mix(x[c], (x[c] + y) * 0.65, go));
                }
                if s == 0 { io.led(0, w.sin().max(0.0)) }
            })
        }).unit(1),
        def("x_pitch", "HARMONY MACHINE", Effect, "Two more of you, higher or lower, each a moment late. AGAIN sends them round to climb for ever.", &[
            led("UP", Tint::Amber), ON, semi("VOICE 1", 24.0).big(), amt("LEVEL 1", 0.7), semi("VOICE 2", 24.0).big(), amt("LEVEL 2", 0.7), knob("FINE", 0.0, 50.0, 8.0).unit("CENTS"), secs("LATE", 0.001, 1.0, 0.012), amt("AGAIN", 0.0), amt("DRY", 0.8), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut a, mut late, mut old, mut lp) = ([Shift::new(0.055, sr), Shift::new(0.055, sr)], [Line::seconds(1.1, sr), Line::seconds(1.1, sr)], [0.0f32; 2], [One(0.0); 2]);
            stereo(mk, move |io, s, x| {
                let m = (x[0] + x[1]) * 0.5;
                let fine = io.p[5] * 0.01;
                let y: [f32; 2] = std::array::from_fn(|c| {
                    let up = io.p[1 + c * 2] + if c == 0 { fine } else { -fine };
                    let z = a[c].run(m + soft(old[c] * 0.1) * 9.0 * io.p[7], (up / 12.0).two());
                    late[c].push(lp[c].lp(z, pole(12_000.0, sr)));
                    late[c].read(io.p[6] * sr)
                });
                old = y;
                if s == 0 { io.led(0, (y[0].abs() + y[1].abs()) * 0.1) }
                let (p, q) = (y[0] * io.p[2], y[1] * io.p[4]);
                [x[0] * io.p[8] + p * 0.9 + q * 0.35, x[1] * io.p[8] + q * 0.9 + p * 0.35]
            })
        }).unit(2),
        def("x_mouth", "TALKING MACHINE", Effect, "Twenty bands that give one sound the mouth of another. A voice or a beat into SPEECH; with nothing in BODY it brings its own choir, played from PITCH.", &[
            BARS, ON, att("MOUTH", 0.0), amt("CRISP", 0.4), secs("SLUR", 0.003, 0.5, 0.02), sw("BODY", &["CHOIR", "SAW", "HISS"], 0), amt("DRY", 0.0), knob("LEVEL", 0.0, 2.0, 1.0), inp("SPEECH"), inp("BODY"), inp("PITCH"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            const N: usize = 20;
            let (mut m, mut f, mut e, mut ph, mut n, mut hp) = ([[Svf::default(); 2]; N], [[Svf::default(); 2]; N], [0.0f32; N], [Phase(0.0); 4], Noise::new(mk.seed), One(0.0));
            let at = |k: usize| 110.0 * (k as f32 * 0.335).two();
            let gm: [f32; N] = std::array::from_fn(|k| svf_g(at(k), sr));
            let (mut on, mut gate) = (One(1.0), 0.0f32);
            Box::new(move |io| {
                let gf: [f32; N] = std::array::from_fn(|k| svf_g(at(k) * (io.p[1] * 0.8).two(), sr));
                let k = glide(io.p[3], sr);
                for s in 0..BLOCK {
                    let x = io.i(0, s);
                    let hiss = n.next();
                    let v = io.i(2, s);
                    let body = if io.has(1) { io.i(1, s) } else if io.sw(4) == 2 { hiss * 5.0 } else {
                        let mut y = 0.0;
                        for (q, p) in ph.iter_mut().enumerate() { let st = (hz(v - 1.0 + if io.sw(4) == 0 { [0.0, 0.583, 1.0, 1.25][q] } else { [0.0, 0.004, -0.005, -1.0][q] }) / sr).min(0.4); p.step(st); y += p.saw(st) }
                        y * 1.6
                    } + hiss * io.p[2] * 1.5;
                    let mut y = [0.0f32; 2];
                    for b in 0..N {
                        let a = m[b][0].run(x, gm[b], 0.3).bp * 0.3;
                        let a = m[b][1].run(a, gm[b], 0.3).bp * 0.3;
                        e[b] += (a.abs() - e[b]) * k;
                        let c = f[b][0].run(body, gf[b], 0.3).bp * 0.3;
                        let c = f[b][1].run(c, gf[b], 0.3).bp * 0.3;
                        y[b & 1] += c * e[b];
                        y[1 - (b & 1)] += c * e[b] * 0.35;
                    }
                    // (The very top of the speech goes through as it is, or nobody would understand it.)
                    let ess = hp.hp(x, pole(6000.0, sr)) * io.p[2] * 0.5;
                    let go = on.lp(io.p[0], 0.002);
                    gate = x.abs().max(gate * 0.9995);
                    for c in 0..2 { io.o(c, s, mix(x, soft((y[c] * 5.5 + ess) * 0.16) * 6.0 * io.p[6] + x * io.p[5], go)) }
                }
                for k in 0..120 { io.screen[k] = if k % 6 == 5 { 0.0 } else { (e[k / 6] * 1.4).min(1.0).sqrt() } }
            })
        }).unit(2),
        def("x_every", "EVERYTHING BOX", Effect, "Sixteen programs and two knobs that mean something else each time. The one that is in every rack, and on every demo.", &[
            led("IN", Tint::Green), led("HOT", Tint::Red), ON, sw("PROGRAM", PROGRAMS, 0), amt("THIS", 0.5), amt("THAT", 0.5), amt("MIX", 0.4), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut hall, mut d, mut f, mut sh, mut w, mut p, mut t, mut e, mut last, mut quiet) = (Hall::new(sr), [Line::seconds(1.1, sr), Line::seconds(1.1, sr)], [Svf::default(); 4], [Shift::new(0.05, sr), Shift::new(0.05, sr)], Phase(0.0), Phase(0.0), 9.0f32, One(0.0), 0usize, One(1.0));
            stereo(mk, move |io, s, x| {
                let (n, a, b) = (io.sw(1), io.p[2], io.p[3]);
                if n != last { last = n; quiet.0 = 0.0 }
                let hush = quiet.lp(1.0, glide(0.02, sr));
                let v = x[0].abs().max(x[1].abs());
                if s == 0 { io.led(0, v * 0.15); io.led(1, v * 0.4 - 3.0) }
                let env = { let k = if v > e.0 { glide(0.002, sr) } else { glide(0.15, sr) }; e.lp(v, k) };
                t += 1.0 / sr;
                w.step((0.05 * (a * 7.0).two()) / sr);
                let old = [d[0].read((0.03 + a * a) * sr), d[1].read((0.03 + a * a) * sr)];
                let feed = match n { 5 => [x[0] + old[1] * b * 0.95, old[0]], 4 => [x[0] + old[0] * b * 0.5, x[1] + old[1] * b * 0.5], _ => x };
                for c in 0..2 { d[c].push(soft(feed[c] * 0.08) / 0.08) }
                let wet: [f32; 2] = match n {
                    0 => hall.run(x[0], x[1], 0.9, 1.0 + a * 9.0, 2000.0 + b * 12_000.0).map(|v| v * 1.5),
                    1 => hall.run(x[0], x[1], 0.12 + a * 0.2, 0.3 + a, 2000.0 + b * 12_000.0).map(|v| v * 1.5),
                    2 | 3 => {
                        if v > env * 0.98 && v > 0.6 && t > 0.1 { t = 0.0 }
                        let long = 0.1 + a * 0.5;
                        let g = if t > long { 0.0 } else if n == 2 { 1.0 } else { (t / long).powi(2) };
                        hall.run(x[0], x[1], 0.6, 2.4, 2000.0 + b * 12_000.0).map(|v| v * g * 2.6)
                    }
                    4 | 5 => old,
                    6 => std::array::from_fn(|c| (x[c] + d[c].read((0.012 + 0.004 * b * if c == 0 { w.sin() } else { -w.sin() }) * sr)) * 0.75),
                    7 => std::array::from_fn(|c| (x[c] + d[c].read((0.0032 + 0.003 * b * w.sin()) * sr)) * 0.75),
                    8 => std::array::from_fn(|c| sh[c].run(x[c], 2.0)),
                    9 => std::array::from_fn(|c| sh[c].run(x[c], 0.5)),
                    10 => std::array::from_fn(|c| sh[c].run(x[c], 1.0 + (0.002 + a * 0.02) * if c == 0 { 1.0 } else { -1.0 })),
                    11 => { let g = 1.0 - b * (0.5 + 0.5 * sin1(w.0 * 4.0)); x.map(|x| x * g) }
                    12 => { let g = w.sin() * b; [x[0] * (1.0 - g), x[1] * (1.0 + g)] }
                    13 => { let g = svf_g(220.0 * (a * 2.5 + (env * 0.35 * b).min(1.0) * 3.2).two(), sr); std::array::from_fn(|c| f[c].run(x[c], g, 0.35).bp * 0.9) }
                    14 => std::array::from_fn(|c| { let y = f[c].run(x[c] * (1.0 + b * 6.0), svf_g(300.0 + a * 900.0, sr), 0.8).hp; soft(f[2 + c].run(y, svf_g(2200.0 + a * 1500.0, sr), 0.8).lp * 0.3) * 3.4 }),
                    _ => { p.step(20.0 * (a * 7.0).two() / sr); x.map(|x| x * p.sin()) }
                };
                let m = io.p[4];
                std::array::from_fn(|c| mix(x[c], wet[c], m * hush))
            })
        }).unit(1),
        def("x_crush", "BROKEN SAMPLER", Effect, "Twelve bits, then eight, then three. Fold it, starve it, and filter what is left the way the old ones did.", &[
            led("GRIT", Tint::Amber), ON, freq("RATE", 500.0, 48_000.0, 14_000.0), knob("BITS", 2.0, 16.0, 10.0), db("PUSH", 0.0, 24.0, 3.0), freq("FILTER", 200.0, 18_000.0, 12_000.0), amt("CRACKLE", 0.0), amt("MIX", 1.0), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut p, mut keep, mut f, mut n) = (Phase(1.0), [0.0f32; 2], [Svf::default(); 2], Noise::new(mk.seed));
            stereo(mk, move |io, s, x| {
                let take = p.step((io.p[1] / sr).min(1.0)) || io.p[1] >= sr * 0.99;
                let steps = (io.p[2] - 1.0).two();
                let dust = if n.unit() < io.p[5] * io.p[5] * 0.002 { n.next() * 6.0 } else { 0.0 };
                if take { for c in 0..2 { let y = (x[c] * gain(io.p[3]) * 0.16 + dust * 0.16).clamp(-1.0, 1.0); keep[c] = (y * steps).near() / steps / 0.16 } }
                if s == 0 { io.led(0, (keep[0] - x[0]).abs() * 0.3) }
                std::array::from_fn(|c| mix(x[c], f[c].run(keep[c], svf_g(io.p[4], sr), 0.9).lp, io.p[6]))
            })
        }).unit(1),
        def("x_spin", "SPINNING SPEAKER", Effect, "A horn and a drum going round in a wooden box, brought indoors and made one unit high. It takes its time to change its mind.", &[
            led("HORN", Tint::Amber), led("DRUM", Tint::Red), ON, sw("SPEED", &["STOP", "SLOW", "FAST"], 1), amt("DRIVE", 0.3), amt("NEAR", 0.6), amt("HORN", 0.6), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut a, mut b, mut va, mut vb, mut f, mut line) = (Phase(0.0), Phase(0.4), 0.8f32, 0.7f32, Svf::default(), [Line::seconds(0.01, sr), Line::seconds(0.01, sr)]);
            stereo(mk, move |io, s, x| {
                let (wa, wb) = [(0.0, 0.0), (0.8, 0.7), (6.7, 5.9)][io.sw(1)];
                va += (wa - va) * glide(0.5, sr);
                vb += (wb - vb) * glide(1.9, sr);
                a.step(va / sr);
                b.step(vb / sr);
                let w = 0.06 + io.p[2] * io.p[2] * 0.5;
                let m = soft((x[0] + x[1]) * 0.5 * w + 0.05) / w;
                let q = f.run(m, svf_g(800.0, sr), 1.4);
                line[0].push(q.hp + q.bp * 0.5);
                line[1].push(q.lp + q.bp * 0.5);
                if s == 0 { io.led(0, a.sin().max(0.0)); io.led(1, b.sin().max(0.0)) }
                let near = io.p[3];
                std::array::from_fn(|c| {
                    let off = c as f32 * 0.25;
                    let (p, q) = (sin1(a.0 + off), sin1(b.0 + off));
                    let hi = line[0].read((0.0012 + p * 0.00055 * near) * sr) * (1.0 + p * 0.55 * near);
                    let lo = line[1].read((0.002 + q * 0.0004 * near) * sr) * (1.0 + q * 0.35 * near);
                    hi * io.p[4] * 1.7 + lo * (1.0 - io.p[4]) * 2.2
                })
            })
        }).unit(1),
        def("x_ring", "SHIFTER", Effect, "Moves every overtone by the same amount, which no instrument has ever done. A few hertz: swirling. A few hundred: another planet. AGAIN makes spirals.", &[
            led("", Tint::Violet), ON, att("SHIFT", 0.1).big(), sw("RANGE", &["10 HZ", "200 HZ", "2 KHZ"], 0), secs("LATE", 0.001, 0.8, 0.06), amt("AGAIN", 0.4), amt("MIX", 0.5), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut p, mut line, mut z) = (Phase(0.0), [Line::seconds(0.9, sr), Line::seconds(0.9, sr)], [[[0.0f32; 4]; 8]; 2]);
            // Two chains of all-passes whose outputs stay a quarter turn apart over the whole range.
            const A: [f32; 4] = [0.692_387_8, 0.936_065_4, 0.988_229_5, 0.998_749_1];
            const B: [f32; 4] = [0.402_192_1, 0.856_171_1, 0.972_290_9, 0.995_288_5];
            let mut was = [0.0f32; 2];
            stereo(mk, move |io, s, x| {
                p.step(io.p[1] * [10.0, 200.0, 2000.0][io.sw(2)] / sr);
                if s == 0 { io.led(0, p.sin().max(0.0)) }
                std::array::from_fn(|c| {
                    let feed = x[c] + soft(line[c].read(io.p[3] * sr) * 0.12) * 7.8 * io.p[4];
                    let mut chain = |k: &[f32; 4], from: usize, mut y: f32| {
                        for (n, k) in k.iter().enumerate() {
                            let q = &mut z[c][from + n];
                            let a = k * k;
                            let o = a * (y + q[3]) - q[1];
                            (q[1], q[0], q[3], q[2]) = (q[0], y, q[2], o);
                            y = o;
                        }
                        y
                    };
                    let i = was[c];
                    was[c] = chain(&A, 0, feed);
                    let q = chain(&B, 4, feed);
                    let y = i * sin1(p.0 + 0.25) - q * p.sin() * if c == 0 { 1.0 } else { -1.0 };
                    line[c].push(y);
                    mix(x[c], y, io.p[5])
                })
            })
        }).unit(2),
        def("x_cloud", "SHIMMER CLOUD", Effect, "Every echo comes back an octave higher until it is only light. Play one chord, then go and make tea.", &[
            led("", Tint::White), ON, secs("TIME", 1.0, 30.0, 8.0), amt("CLIMB", 0.5), sw("BY", &["OCTAVE", "FIFTH", "DOWN"], 0), freq("TOP", 1500.0, 14_000.0, 7000.0), amt("MIX", 0.45), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut hall, mut sh, mut old) = (Hall::new(sr), [Shift::new(0.09, sr), Shift::new(0.09, sr)], [0.0f32; 2]);
            stereo(mk, move |io, s, x| {
                let up = [2.0, 1.4983, 0.5][io.sw(3)];
                let y: [f32; 2] = std::array::from_fn(|c| x[c] + soft(sh[c].run(old[c], up) * 0.12) * 6.0 * io.p[2] * 0.9);
                old = hall.run(y[0], y[1], 0.95, io.p[1], io.p[4]);
                if s == 0 { io.led(0, old[0] * 0.3) }
                std::array::from_fn(|c| mix(x[c], old[c] * 1.5, io.p[5]))
            })
        }).unit(1),
    ]
}
