//! What the sound goes through on its way out: desks, loudspeakers, headphones.

use super::kit::*;

/// A cabinet's own voice: `low` and `high` are where it gives up.
fn cabinet(mk: &Make, low: f32, high: f32, bump: f32, loud: f32) -> Run {
    let sr = mk.sr;
    let (mut a, mut b, mut c, mut v) = (Svf::default(), Svf::default(), Svf::default(), 0.0f32);
    let (gl, gh, gb) = (svf_g(low, sr), svf_g(high, sr), svf_g(low * 1.7, sr));
    Box::new(move |io| {
        for s in 0..BLOCK {
            let x = io.i(0, s) * io.p[0];
            io.o(0, s, io.i(0, s));
            let y = b.run(a.run(x, gl, 1.2).hp, gh, 1.3).lp;
            let y = y + c.run(x, gb, 0.8).bp * bump;
            v = (y.abs() * 0.2).max(v * 0.9997);
            io.air[s] = soft(y * 0.2 * loud * 0.6) / 0.6;
        }
        io.leds[0] = v.sqrt().min(1.0);
    })
}

pub fn all() -> Vec<Def> {
    let mut desk: Vec<Ctl> = ["1", "2", "3", "4", "5", "6", "7", "8"].into_iter().map(inp).collect();
    desk.extend([inp("BACK L"), inp("BACK R"), out("LEFT"), out("RIGHT"), out("SEND"), out("PHONES L"), out("PHONES R")]);
    for _ in 0..8 {
        desk.extend([knob("HIGH", -15.0, 15.0, 0.0).unit("dB"), knob("LOW", -15.0, 15.0, 0.0).unit("dB"), amt("SEND", 0.0), att("PAN", 0.0), tog("MUTE", false), Ctl::Slider { name: "LEVEL", min: 0.0, max: 1.2, def: 0.75, unit: "%" }]);
    }
    desk.push(Ctl::Slider { name: "MASTER", min: 0.0, max: 1.2, def: 0.8, unit: "%" });
    for _ in 0..8 {
        desk.push(led("", Tint::Green));
    }
    desk.extend([led("L", Tint::Amber), led("R", Tint::Amber)]);

    // The big one: every channel in, its knobs, three buttons and a fader.
    let mut big: Vec<Ctl> = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24"].into_iter().map(inp).collect();
    big.extend(["RET 1 L", "RET 1 R", "RET 2 L", "RET 2 R", "KEY"].map(inp));
    big.extend(["LEFT", "RIGHT", "AUX 1", "AUX 2", "SUB L", "SUB R", "PHONE L", "PHONE R"].map(out));
    let db = |name, def| knob(name, -15.0, 15.0, def).unit("dB");
    let fader = |name, def| Ctl::Slider { name, min: 0.0, max: 1.2, def, unit: "%" };
    for _ in 0..24 {
        big.extend([knob("GAIN", -20.0, 30.0, 0.0).unit("dB"), db("HIGH", 0.0), db("MID", 0.0), freq("AT", 200.0, 6000.0, 1000.0), db("LOW", 0.0), amt("AUX 1", 0.0), amt("AUX 2", 0.0), att("PAN", 0.0), tog("MUTE", false), tog("SOLO", false), tog("SUB", false), fader("LEVEL", 0.75)]);
    }
    big.extend([knob("GLUE", -36.0, 6.0, 6.0).unit("dB"), amt("SUB GLUE", 0.0), amt("RET 1", 0.8), amt("RET 2", 0.8), amt("PHONES", 0.6), tog("DIM", false), fader("SUB", 0.8), fader("MASTER", 0.8)]);
    big.extend((0..24).map(|_| led("", Tint::Green)));
    big.extend([led("L", Tint::Amber), led("R", Tint::Amber), led("GLUE", Tint::Red)]);
    big.push(Ctl::Screen(Show::Needles));

    let speaker = |key, name, help, make| def(key, name, Speaker, help, &[led("LEVEL", Tint::Blue), knob("LEVEL", 0.0, 1.5, 0.8), inp("IN"), out("THRU")], make);
    vec![
        def("desk", "MIXING DESK", Mix, "Eight channels with tone, a send, a place left to right and a fader. LEFT and RIGHT go to the speakers, SEND to an effect that comes back in BACK.", &desk, |mk| {
            let sr = mk.sr;
            let (mut f, mut g, mut v, mut m) = ([[Svf::default(); 2]; 8], [One(0.0); 8], [0.0f32; 10], One(0.0));
            let (gh, gl, k) = (svf_g(4800.0, sr), svf_g(140.0, sr), glide(0.006, sr));
            Box::new(move |io| {
                let db = |v: f32| 10f32.powf(v / 20.0) - 1.0;
                let ch: [(f32, f32, f32, f32); 8] = std::array::from_fn(|n| { let a = (io.p[n * 6 + 3] + 1.0) * PI * 0.25; (db(io.p[n * 6]), db(io.p[n * 6 + 1]), a.cos() * 1.4, a.sin() * 1.4) });
                for s in 0..BLOCK {
                    let (mut l, mut r, mut send) = (io.i(8, s), io.or(9, s, io.i(8, s)), 0.0);
                    for n in 0..8 {
                        let x = io.i(n, s);
                        let y = x + f[n][0].run(x, gh, 1.4).hp * ch[n].0 + f[n][1].run(x, gl, 1.4).lp * ch[n].1;
                        let fade = io.p[n * 6 + 5];
                        let y = y * g[n].lp(if io.on(n * 6 + 4) { 0.0 } else { fade * fade * 1.5 }, k);
                        v[n] = (y.abs() * 0.2).max(v[n] * 0.9997);
                        l += y * ch[n].2;
                        r += y * ch[n].3;
                        send += y * io.p[n * 6 + 2];
                    }
                    let a = m.lp(io.p[48] * io.p[48] * 1.3, k);
                    let (l, r) = (l * a, r * a);
                    v[8] = (l.abs() * 0.2).max(v[8] * 0.9997);
                    v[9] = (r.abs() * 0.2).max(v[9] * 0.9997);
                    for (o, x) in [l, r, send, l, r].into_iter().enumerate() { io.o(o, s, x) }
                }
                for n in 0..10 { io.leds[n] = v[n].sqrt().min(1.0) }
            })
        }).strips(8).deck(12.4, 10.6),
        def("console", "BIG MIXING DESK", Mix, "Twenty-four channels, each with gain, three bands, two sends, SOLO, MUTE and a long fader. SUB gathers channels under one fader; GLUE is a compressor over everything, and a kick in KEY makes it breathe. Sit down at this one.", &big, |mk| {
            let sr = mk.sr;
            const N: usize = 24;
            const P: usize = 12;
            let (mut f, mut g, mut v, mut m) = ([[Svf::default(); 3]; N], [[One(0.0); 2]; N], [0.0f32; N + 2], [One(0.0); 5]);
            let (mut glue, mut subg, mut slow) = (super::units::Hold::default(), super::units::Hold::default(), [One(0.0); 2]);
            let (gh, gl, k) = (svf_g(5200.0, sr), svf_g(130.0, sr), glide(0.006, sr));
            let (at, rel, vu) = (glide(0.01, sr), glide(0.25, sr), glide(0.13, sr));
            Box::new(move |io| {
                use super::units::{gain, level, needle};
                let q = N * P;
                let solo = (0..N).any(|n| io.on(n * P + 9));
                // (Channels nobody uses cost nothing.)
                let live: [bool; N] = std::array::from_fn(|n| io.has(n) || v[n] > 1e-5);
                struct Ch { gain: f32, hi: f32, mid: f32, at: f32, lo: f32, l: f32, r: f32 }
                let ch: [Ch; N] = std::array::from_fn(|n| { let p = &io.p[n * P..]; let a = (p[7] + 1.0) * PI * 0.25; Ch { gain: gain(p[0]), hi: gain(p[1]) - 1.0, mid: gain(p[2]) - 1.0, at: svf_g(p[3], sr), lo: gain(p[4]) - 1.0, l: a.cos() * 1.4, r: a.sin() * 1.4 } });
                for s in 0..BLOCK {
                    let (mut main, mut sub, mut aux) = ([0.0f32; 2], [0.0f32; 2], [0.0f32; 2]);
                    for n in 0..N {
                        if !live[n] { continue }
                        let (c, p) = (&ch[n], &io.p[n * P..]);
                        let x = io.i(n, s) * c.gain;
                        let x = x + f[n][0].run(x, gh, 1.4).hp * c.hi + f[n][1].run(x, c.at, 1.2).bp * 1.2 * c.mid + f[n][2].run(x, gl, 1.4).lp * c.lo;
                        let open = p[8] < 0.5 && (!solo || p[9] > 0.5);
                        let y = x * g[n][0].lp(if open { p[11] * p[11] * 1.5 } else { 0.0 }, k);
                        let to = g[n][1].lp(p[10], k);
                        v[n] = (y.abs() * 0.2).max(v[n] * 0.9997);
                        aux[0] += y * p[5];
                        aux[1] += y * p[6];
                        let (l, r) = (y * c.l, y * c.r);
                        sub[0] += l * to;
                        sub[1] += r * to;
                        main[0] += l * (1.0 - to);
                        main[1] += r * (1.0 - to);
                    }
                    for c in 0..2 { main[c] += io.or(24 + c, s, io.i(24, s)) * io.p[q + 2] + io.or(26 + c, s, io.i(26, s)) * io.p[q + 3] }
                    let sd = subg.run(level(sub[0].abs().max(sub[1].abs())), -4.0 - io.p[q + 1] * 26.0, 1.0 + io.p[q + 1] * 5.0, 5.0, at, rel);
                    let a = m[0].lp(io.p[q + 6] * io.p[q + 6] * 1.3, k) * gain(sd + io.p[q + 1] * 7.0);
                    for c in 0..2 { sub[c] *= a; main[c] += sub[c] }
                    let hear = if io.has(28) { io.i(28, s) } else { main[0].abs().max(main[1].abs()) };
                    let d = glue.run(level(hear), io.p[q], 3.0, 5.0, at, rel);
                    let a = m[1].lp(io.p[q + 7] * io.p[q + 7] * 1.3, k) * gain(d);
                    let dim = m[2].lp(if io.on(q + 5) { 0.12 } else { 1.0 }, k);
                    for c in 0..2 {
                        let y = main[c] * a;
                        // (Iron at the end of it: loud things round off instead of breaking.)
                        let y = soft(y * 0.09) / 0.09;
                        v[N + c] = (y.abs() * 0.2).max(v[N + c] * 0.9997);
                        slow[c].lp(y.abs(), vu);
                        io.o(c, s, y * dim);
                        io.o(2 + c, s, aux[c]);
                        io.o(4 + c, s, sub[c]);
                        io.o(6 + c, s, y * io.p[q + 4] * io.p[q + 4] * 2.0);
                    }
                    if s == 0 { io.led(26, -d / 8.0) }
                }
                for n in 0..N + 2 { io.leds[n] = v[n].sqrt().min(1.0) }
                for c in 0..2 { io.screen[c] = needle(level(slow[c].0 * 1.6)) }
            })
        }).strips(24).deck(30.6, 16.6),
        def("master", "MASTER RECORDER", Mix, "Writes what goes in to a WAV file on your own computer while REC is on. This is how a night's work leaves the studio.", &[
            BARS, led("REC", Tint::Red), tog("REC", false), knob("LEVEL", 0.0, 2.0, 1.0), inp("LEFT"), inp("RIGHT"), out("LEFT"), out("RIGHT"),
        ], |_| {
            let mut v = [0.0f32; 2];
            Box::new(move |io| {
                for s in 0..BLOCK { for c in 0..2 { let x = if c == 1 { io.or(1, s, io.i(0, s)) } else { io.i(0, s) } * io.p[1]; io.o(c, s, x); v[c] = (x.abs() * 0.2).max(v[c] * 0.99993) } }
                for c in 0..2 { for x in 0..60 { io.screen[c * 68 + x] = ((20.0 * v[c].max(1e-4).log10() + 42.0) / 48.0).clamp(0.0, 1.0) } }
                io.leds[0] = io.p[0] * if (io.beat.beat * 2.0).part() < 0.7 || !io.beat.playing { 1.0 } else { 0.4 };
            })
        }).deck(6.0, 6.4),
        def("phones", "HEADPHONE STATION", Mix, "Look at it and press the headphones key to put a pair on: you hear only what is plugged in here, and nobody else does. Good for working something out before the room gets it.", &[
            led("LEVEL", Tint::Green), knob("LEVEL", 0.0, 2.0, 0.8).big(), inp("LEFT"), inp("RIGHT"), out("LEFT"), out("RIGHT"),
        ], |_| {
            let mut v = 0.0f32;
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let x = [io.i(0, s), io.or(1, s, io.i(0, s))];
                    for c in 0..2 { io.o(c, s, x[c]); io.phones[c][s] = x[c] * io.p[0] * 0.2 }
                    v = (x[0].abs().max(x[1].abs()) * 0.2).max(v * 0.9997);
                }
                io.leds[0] = v.sqrt().min(1.0);
            })
        }).deck(4.4, 5.0),
        speaker("monitor", "DESK MONITOR", "A small honest loudspeaker. One for each ear; turn them to face you.", |mk| cabinet(mk, 58.0, 15_500.0, 0.0, 1.0)).deck(3.4, 3.4),
        speaker("tower", "TOWER SPEAKER", "Big, deep and wide. For parties and for neighbours you do not like.", |mk| cabinet(mk, 34.0, 15_000.0, 0.12, 1.9)).deck(3.4, 3.4),
        speaker("subwoofer", "SUBWOOFER", "Only the bottom, and all of it.", |mk| {
            let sr = mk.sr;
            let (mut a, mut b, mut v) = (Svf::default(), Svf::default(), 0.0f32);
            let g = svf_g(95.0, sr);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let x = io.i(0, s);
                    io.o(0, s, x);
                    let y = b.run(a.run(x * io.p[0], g, 1.4).lp, g, 1.0).lp;
                    v = (y.abs() * 0.2).max(v * 0.9997);
                    io.air[s] = soft(y * 0.35) * 1.9;
                }
                io.leds[0] = v.sqrt().min(1.0);
            })
        }).deck(3.4, 3.4),
        def("amp", "VALVE AMP", Speaker, "Glowing glass and a paper cone. Turn DRIVE up until it complains, then a bit more.", &[
            led("GLOW", Tint::Amber), amt("DRIVE", 0.35), knob("BASS", -12.0, 12.0, 2.0).unit("dB"), knob("TREBLE", -12.0, 12.0, 0.0).unit("dB"), knob("LEVEL", 0.0, 1.5, 0.7), inp("IN"), out("LINE"),
        ], |mk| {
            let sr = mk.sr;
            let (mut a, mut b, mut c, mut d, mut dc) = (Svf::default(), Svf::default(), Svf::default(), Svf::default(), Dc::default());
            let (gl, gh, gc, gp) = (svf_g(180.0, sr), svf_g(2600.0, sr), svf_g(4600.0, sr), svf_g(75.0, sr));
            Box::new(move |io| {
                let (lo, hi) = (10f32.powf(io.p[1] / 20.0) - 1.0, 10f32.powf(io.p[2] / 20.0) - 1.0);
                let g = 0.25 + io.p[0] * io.p[0] * 11.0;
                for s in 0..BLOCK {
                    let x = io.i(0, s);
                    let x = x + a.run(x, gl, 1.4).lp * lo + b.run(x, gh, 1.4).hp * hi;
                    let y = dc.run(soft(soft(x * g + 0.25) * 1.5));
                    let y = d.run(c.run(y, gc, 0.9).lp, gp, 1.1).hp;
                    io.o(0, s, y * 5.0 * io.p[3]);
                    io.air[s] = y * io.p[3] * 1.2;
                }
                io.leds[0] = 0.5 + io.p[0] * 0.5;
            })
        }).deck(7.4, 3.4),
        def("wallbox", "PATCH BOX", Mix, "Eight ways straight through. Put one by the door and one by the rack and keep the floor clear of cables.", &[
            inp("1"), inp("2"), inp("3"), inp("4"), inp("5"), inp("6"), inp("7"), inp("8"), out("1"), out("2"), out("3"), out("4"), out("5"), out("6"), out("7"), out("8"),
        ], |_| Box::new(move |io| for n in 0..8 { io.outs[n] = io.ins[n] })).deck(8.4, 3.2),
    ]
}
