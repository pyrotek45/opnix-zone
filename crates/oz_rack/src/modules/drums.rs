//! Drums made from nothing. Every one is hit by a gate; ACCENT makes a hit louder.

use super::kit::*;

/// A hit: its strength and the seconds since.
#[derive(Default)]
struct Hit {
    e: Edge,
    b: Edge,
    t: f32,
    v: f32,
}

impl Hit {
    /// `button` is the setting that hits it by hand. True as it lands.
    fn run(&mut self, io: &Io, s: usize, button: usize, dt: f32) -> bool {
        self.t += dt;
        let hand = self.b.rise(io.p[button] * 5.0);
        if self.e.rise(io.i(0, s)) || hand {
            self.t = 0.0;
            self.v = if io.has(1) { 0.55 + io.i(1, s).clamp(0.0, 8.0) * 0.08 } else { 0.85 };
            return true;
        }
        false
    }
}

const TRIG: Ctl = inp("TRIG");
const ACC: Ctl = inp("ACCENT");
const HIT: Ctl = push("HIT");
const LIT: Ctl = led("HIT", Tint::Red);

pub fn all() -> Vec<Def> {
    vec![
        def("kick", "KICK", Drum, "A bass drum. PUNCH is how far it falls, CLICK the beater, DRIVE makes it angry.", &[
            LIT, freq("TUNE", 28.0, 120.0, 48.0).big(), secs("DECAY", 0.08, 3.0, 0.5), amt("PUNCH", 0.5), amt("CLICK", 0.3), amt("DRIVE", 0.2), HIT, TRIG, ACC, inp("TUNE"), out("OUT"),
        ], |mk| {
            let dt = 1.0 / mk.sr;
            let (mut h, mut p, mut n, mut lvl, mut lp) = (Hit { t: 9.0, ..Default::default() }, Phase(0.0), Noise::new(mk.seed), One(0.0), One(0.0));
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if h.run(io, s, 5, dt) { p.0 = 0.0; io.led(0, 1.0) }
                    let fall = (-h.t * 38.0).fade() * io.p[2] * 3.4 + (-h.t * 240.0).fade() * io.p[2] * 1.6;
                    p.step((io.p[0] * (fall + io.i(2, s) * 0.5).clamp(-4.0, 8.0).two() * dt).min(0.4));
                    let env = lvl.lp((-h.t * 4.6 / io.p[1]).fade() * h.v, 0.12);
                    let click = lp.lp(n.next(), 0.4) * (-h.t * 420.0).fade() * io.p[3] * 1.6;
                    let x = (p.sin() + click) * env;
                    let d = 1.0 + io.p[4] * 7.0;
                    io.o(0, s, soft(x * d) / soft(d * 0.75).max(0.6) * 6.0);
                }
                io.led(0, 0.0);
            })
        }),
        def("snare", "SNARE", Drum, "Skin and wires. TONE balances the drum against the rattle, SNAP sharpens it.", &[
            LIT, freq("TUNE", 110.0, 420.0, 185.0), secs("DECAY", 0.05, 1.2, 0.2), amt("RATTLE", 0.6).big(), amt("SNAP", 0.5), freq("BRIGHT", 1200.0, 9000.0, 4200.0), HIT, TRIG, ACC, out("OUT"),
        ], |mk| {
            let (sr, dt) = (mk.sr, 1.0 / mk.sr);
            let (mut h, mut a, mut b, mut n, mut f, mut g2) = (Hit { t: 9.0, ..Default::default() }, Phase(0.0), Phase(0.0), Noise::new(mk.seed), Svf::default(), Svf::default());
            Box::new(move |io| {
                let (g, low) = (svf_g(io.p[4], sr), svf_g(700.0, sr));
                for s in 0..BLOCK {
                    if h.run(io, s, 5, dt) { a.0 = 0.0; b.0 = 0.0; io.led(0, 1.0) }
                    let bend = 1.0 + (-h.t * 60.0).fade() * 0.7 * io.p[3];
                    a.step(io.p[0] * bend * dt);
                    b.step(io.p[0] * 1.78 * bend * dt);
                    let skin = (a.sin() + b.sin() * 0.6) * (-h.t * 6.0 / io.p[1]).fade();
                    let w = n.next();
                    let wires = g2.run(f.run(w, g, 0.9).bp * 1.3 + w * 0.3, low, 1.0).hp * ((-h.t * 5.0 / io.p[1]).fade() + (-h.t * 160.0).fade() * io.p[3]);
                    io.o(0, s, soft((skin * (1.1 - io.p[2]) + wires * io.p[2] * 1.5) * h.v) * 6.0);
                }
                io.led(0, 0.0);
            })
        }),
        def("hat", "HI-HAT", Drum, "Six clashing squares through a sharp filter. A gate into OPEN lets it ring; the next closed one cuts it off.", &[
            LIT, amt("TONE", 0.6), secs("CLOSED", 0.01, 0.25, 0.05), secs("OPEN", 0.08, 2.0, 0.45), amt("METAL", 0.6), HIT, TRIG, ACC, inp("OPEN"), out("OUT"),
        ], |mk| {
            let (sr, dt) = (mk.sr, 1.0 / mk.sr);
            let (mut h, mut o, mut ph, mut n, mut f, mut g2, mut open, mut lvl) = (Hit { t: 9.0, ..Default::default() }, Edge::default(), [Phase(0.0); 6], Noise::new(mk.seed), Svf::default(), Svf::default(), false, One(0.0));
            const F: [f32; 6] = [317.0, 465.0, 541.0, 769.0, 823.0, 1163.0];
            Box::new(move |io| {
                let (g, hi) = (svf_g(5200.0 + io.p[0] * 6500.0, sr), svf_g(4200.0 + io.p[0] * 3500.0, sr));
                for s in 0..BLOCK {
                    if h.run(io, s, 4, dt) { open = false; io.led(0, 1.0) }
                    if o.rise(io.i(2, s)) { open = true; h.t = 0.0; h.v = 0.85; io.led(0, 1.0) }
                    let mut m = 0.0;
                    for k in 0..6 { ph[k].step(F[k] * 1.7 * dt); m += if ph[k].0 < 0.5 { 0.3 } else { -0.3 } }
                    let x = mix(n.next(), m, io.p[3]);
                    let y = g2.run(f.run(x, g, 0.7).bp, hi, 0.8).hp;
                    let env = lvl.lp((-h.t * 5.0 / if open { io.p[2] } else { io.p[1] }).fade() * h.v, 0.25);
                    io.o(0, s, soft(y * env * 1.8) * 5.5);
                }
                io.led(0, 0.0);
            })
        }),
        def("clap", "CLAP", Drum, "A few hands not quite together, and the room they stand in.", &[
            LIT, freq("TONE", 600.0, 2600.0, 1150.0), secs("ROOM", 0.05, 1.2, 0.22), amt("LOOSE", 0.4), HIT, TRIG, ACC, out("OUT"),
        ], |mk| {
            let (sr, dt) = (mk.sr, 1.0 / mk.sr);
            let (mut h, mut n, mut f, mut hp) = (Hit { t: 9.0, ..Default::default() }, Noise::new(mk.seed), Svf::default(), Svf::default());
            Box::new(move |io| {
                let (g, low) = (svf_g(io.p[0], sr), svf_g(450.0, sr));
                let gap = 0.006 + io.p[2] * 0.014;
                for s in 0..BLOCK {
                    if h.run(io, s, 3, dt) { io.led(0, 1.0) }
                    let k = (h.t / gap).min(3.0).down();
                    let since = h.t - k * gap;
                    let env = if k < 3.0 { (-since * 260.0).fade() } else { (-since * 160.0).fade() * 0.7 + (-since * 6.0 / io.p[1]).fade() * 0.45 };
                    let y = hp.run(f.run(n.next(), g, 0.55).bp, low, 1.0).hp;
                    io.o(0, s, soft(y * env * h.v * 1.7) * 5.5);
                }
                io.led(0, 0.0);
            })
        }),
        def("tom", "TOM", Drum, "Three toms in one. PITCH plays it like an instrument.", &[
            LIT, freq("TUNE", 60.0, 330.0, 110.0).big(), secs("DECAY", 0.08, 1.6, 0.35), amt("BEND", 0.35), amt("SKIN", 0.25), HIT, TRIG, ACC, inp("PITCH"), out("OUT"),
        ], |mk| {
            let dt = 1.0 / mk.sr;
            let (mut h, mut a, mut b, mut n, mut lp, mut lvl) = (Hit { t: 9.0, ..Default::default() }, Phase(0.0), Phase(0.0), Noise::new(mk.seed), One(0.0), One(0.0));
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if h.run(io, s, 4, dt) { a.0 = 0.0; b.0 = 0.0; io.led(0, 1.0) }
                    let f = io.p[0] * (io.i(2, s) + (-h.t * 22.0).fade() * io.p[2]).clamp(-4.0, 6.0).two() * dt;
                    a.step(f.min(0.4));
                    b.step((f * 1.59).min(0.4));
                    let env = lvl.lp((-h.t * 5.0 / io.p[1]).fade() * h.v, 0.15);
                    let skin = lp.lp(n.next(), 0.12) * (-h.t * 45.0).fade() * io.p[3] * 3.0;
                    io.o(0, s, soft((a.sin() + b.sin() * 0.3 * (-h.t * 14.0).fade() + skin) * env * 1.2) * 6.0);
                }
                io.led(0, 0.0);
            })
        }),
        def("bell", "COWBELL", Drum, "Two squares that argue. More of it.", &[
            LIT, freq("TUNE", 300.0, 1200.0, 562.0), secs("DECAY", 0.04, 1.0, 0.25), amt("CLANG", 0.5), HIT, TRIG, ACC, inp("PITCH"), out("OUT"),
        ], |mk| {
            let (sr, dt) = (mk.sr, 1.0 / mk.sr);
            let (mut h, mut a, mut b, mut f) = (Hit { t: 9.0, ..Default::default() }, Phase(0.0), Phase(0.0), Svf::default());
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if h.run(io, s, 3, dt) { io.led(0, 1.0) }
                    let k = io.p[0] * io.i(2, s).clamp(-3.0, 3.0).two();
                    let (da, db) = ((k * dt).min(0.4), (k * (1.35 + io.p[2] * 0.3) * dt).min(0.4));
                    a.step(da);
                    b.step(db);
                    let y = f.run(a.pulse(da, 0.5) + b.pulse(db, 0.5), svf_g(k * 2.4, sr), 0.6).bp;
                    let env = (-h.t * 5.0 / io.p[1]).fade() * 0.6 + (-h.t * 70.0).fade() * 0.5;
                    io.o(0, s, soft(y * env * h.v) * 5.0);
                }
                io.led(0, 0.0);
            })
        }),
        def("rim", "RIM & CLAVE", Drum, "A stick on a rim, or two sticks on each other.", &[
            LIT, freq("TUNE", 400.0, 3000.0, 1700.0), secs("DECAY", 0.01, 0.3, 0.04), amt("WOOD", 0.5), HIT, TRIG, ACC, out("OUT"),
        ], |mk| {
            let (sr, dt) = (mk.sr, 1.0 / mk.sr);
            let (mut h, mut f, mut kick, mut n) = (Hit { t: 9.0, ..Default::default() }, [Svf::default(); 2], 0.0f32, Noise::new(mk.seed));
            Box::new(move |io| {
                let k = 1.6 / (io.p[0] * io.p[1]);
                let g = [svf_g(io.p[0], sr), svf_g(io.p[0] * mix(0.41, 1.52, io.p[2]), sr)];
                for s in 0..BLOCK {
                    if h.run(io, s, 3, dt) { kick = 1.0; io.led(0, 1.0) }
                    let x = kick * (0.6 + 0.4 * n.next()) * h.v;
                    kick *= 0.9;
                    let y = f[0].run(x, g[0], k).bp + f[1].run(x, g[1], k * 1.4).bp * 0.7;
                    io.o(0, s, soft(y * 0.9) * 6.0);
                }
                io.led(0, 0.0);
            })
        }),
        def("cymbal", "CYMBAL", Drum, "A crash or a ride. Long, bright and never the same twice.", &[
            LIT, amt("TONE", 0.5), secs("DECAY", 0.3, 8.0, 2.2).big(), amt("BELL", 0.3), HIT, TRIG, ACC, out("LEFT"), out("RIGHT"),
        ], |mk| {
            let (sr, dt) = (mk.sr, 1.0 / mk.sr);
            let (mut h, mut ph, mut n, mut f) = (Hit { t: 99.0, ..Default::default() }, [Phase(0.0); 8], Noise::new(mk.seed), [[Svf::default(); 2]; 2]);
            const F: [f32; 8] = [211.0, 347.0, 433.0, 587.0, 701.0, 911.0, 1153.0, 1429.0];
            Box::new(move |io| {
                let (hi, bell) = (svf_g(2600.0 + io.p[0] * 5000.0, sr), svf_g(1900.0, sr));
                for s in 0..BLOCK {
                    if h.run(io, s, 3, dt) { io.led(0, 1.0) }
                    let mut m = [0.0f32; 2];
                    for k in 0..8 { ph[k].step(F[k] * 2.31 * dt); m[k & 1] += if ph[k].0 < 0.5 { 0.25 } else { -0.25 } }
                    let env = (-h.t * 5.0 / io.p[1]).fade();
                    let ping = (-h.t * 9.0 / io.p[1]).fade() * io.p[2];
                    for c in 0..2 {
                        let x = m[c] + m[1 - c] * 0.4 + n.next() * (0.35 + (-h.t * 12.0).fade() * 0.6);
                        let y = f[c][0].run(x, hi, 0.9).hp * env + f[c][1].run(m[c], bell, 0.25).bp * ping;
                        io.o(c, s, soft(y * h.v * 1.3) * 5.0);
                    }
                }
                io.led(0, 0.0);
            })
        }),
        def("shaker", "SHAKER", Drum, "Beads in a box. Feed it sixteenths and let ACCENT do the dancing.", &[
            LIT, freq("SIZE", 2000.0, 9000.0, 5500.0), secs("LENGTH", 0.01, 0.4, 0.07), amt("GRAIN", 0.4), HIT, TRIG, ACC, out("OUT"),
        ], |mk| {
            let (sr, dt) = (mk.sr, 1.0 / mk.sr);
            let (mut h, mut n, mut f, mut bead) = (Hit { t: 9.0, ..Default::default() }, Noise::new(mk.seed), Svf::default(), 0.0f32);
            Box::new(move |io| {
                let g = svf_g(io.p[0], sr);
                for s in 0..BLOCK {
                    if h.run(io, s, 3, dt) { io.led(0, 1.0) }
                    if n.unit() < mix(0.6, 0.02, io.p[2]) { bead = n.next() * mix(1.0, 4.0, io.p[2]) }
                    bead *= 0.7;
                    let x = h.t / io.p[1];
                    let env = if x < 0.3 { x / 0.3 } else { (-(x - 0.3) * 2.6).fade() };
                    io.o(0, s, soft(f.run(bead, g, 0.7).bp * env * h.v * 1.6) * 5.0);
                }
                io.led(0, 0.0);
            })
        }),
        def("zap", "FM DRUM", Drum, "Any drum that never existed: two sines, two envelopes. Zaps, tablas, glass, lasers.", &[
            LIT, freq("TUNE", 40.0, 1200.0, 160.0).big(), knob("RATIO", 0.1, 9.0, 1.41), amt("METAL", 0.4), att("SWEEP", 0.3), secs("DECAY", 0.03, 2.0, 0.25), amt("DUST", 0.0), HIT, TRIG, ACC, inp("PITCH"), out("OUT"),
        ], |mk| {
            let dt = 1.0 / mk.sr;
            let (mut h, mut c, mut m, mut n, mut lvl) = (Hit { t: 9.0, ..Default::default() }, Phase(0.0), Phase(0.0), Noise::new(mk.seed), One(0.0));
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if h.run(io, s, 6, dt) { c.0 = 0.0; m.0 = 0.0; io.led(0, 1.0) }
                    let f = io.p[0] * (io.i(2, s) + io.p[3] * 4.0 * (-h.t * 18.0).fade()).clamp(-5.0, 6.0).two() * dt;
                    m.step((f * io.p[1]).min(0.45));
                    c.step(f.min(0.45));
                    let index = io.p[2] * io.p[2] * 1.6 * (-h.t * 3.0 / io.p[4]).fade();
                    let env = lvl.lp((-h.t * 5.0 / io.p[4]).fade() * h.v, 0.2);
                    let y = sin1(c.0 + m.sin() * index) + n.next() * io.p[5] * (-h.t * 12.0 / io.p[4]).fade();
                    io.o(0, s, soft(y * env * 1.1) * 6.0);
                }
                io.led(0, 0.0);
            })
        }),
        def("kit", "DRUM VOICES", Drum, "Four drums on one panel with a mixed output: a whole beat in little space.", &[
            led("KICK", Tint::Red), led("SNARE", Tint::Amber), led("HAT", Tint::Green), led("PERC", Tint::Cyan), amt("KICK", 0.8), amt("SNARE", 0.7), amt("HAT", 0.5), amt("PERC", 0.6), amt("DECAY", 0.4), amt("TONE", 0.5), inp("KICK"), inp("SNARE"), inp("HAT"), inp("PERC"), out("MIX"), out("KICK"), out("SNARE"), out("HAT"), out("PERC"),
        ], |mk| {
            let (sr, dt) = (mk.sr, 1.0 / mk.sr);
            let (mut e, mut t, mut p, mut n, mut f) = ([Edge::default(); 4], [9.0f32; 4], [Phase(0.0); 4], Noise::new(mk.seed), [Svf::default(); 2]);
            Box::new(move |io| {
                let len = 0.4 + io.p[4] * 1.8;
                let tone = (io.p[5] - 0.5) * 1.5;
                let (gs, gh) = (svf_g(3000.0 * tone.two(), sr), svf_g(8200.0 * (tone * 0.4).two(), sr));
                for s in 0..BLOCK {
                    for k in 0..4 { t[k] += dt; if e[k].rise(io.i(k, s)) { t[k] = 0.0; p[k].0 = 0.0; io.led(k, 1.0) } }
                    p[0].step(46.0 * ((-t[0] * 40.0).fade() * 2.6 + tone * 0.3).two() * dt);
                    p[1].step(190.0 * (tone * 0.4 + (-t[1] * 60.0).fade() * 0.5).two() * dt);
                    p[3].step(420.0 * (tone + (-t[3] * 35.0).fade() * 0.8).two() * dt);
                    let w = n.next();
                    let v = [
                        soft(p[0].sin() * (-t[0] * 9.0 / len).fade() * 1.6),
                        soft(p[1].sin() * (-t[1] * 22.0 / len).fade() * 0.7 + f[0].run(w, gs, 0.9).bp * (-t[1] * 16.0 / len).fade()),
                        f[1].run(w, gh, 0.5).bp * (-t[2] * 60.0 / len).fade() * 1.1,
                        p[3].sin() * (-t[3] * 20.0 / len).fade(),
                    ];
                    let mut sum = 0.0;
                    for k in 0..4 { io.o(k + 1, s, v[k] * 5.5); sum += v[k] * io.p[k] }
                    io.o(0, s, soft(sum * 0.9) * 6.0);
                }
                for k in 0..4 { io.led(k, 0.0) }
            })
        }),
    ]
}
