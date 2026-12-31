//! Loudness, mixing, switching, looking: the plumbing.

use super::kit::*;

/// Catches a rising wave so a screen stands still.
struct Trace {
    buf: [f32; 128],
    at: usize,
    wait: usize,
    last: f32,
    skip: usize,
}

impl Trace {
    fn new() -> Self {
        Self { buf: [0.0; 128], at: 128, wait: 0, last: 0.0, skip: 0 }
    }
    /// True when a full picture is ready in `buf`.
    fn push(&mut self, x: f32, every: usize) -> bool {
        self.skip += 1;
        if self.skip < every {
            return false;
        }
        self.skip = 0;
        if self.at >= 128 {
            self.wait += 1;
            if (x > 0.0 && self.last <= 0.0) || self.wait > 600 {
                self.at = 0;
                self.wait = 0;
            }
        }
        self.last = x;
        if self.at < 128 {
            self.buf[self.at] = x;
            self.at += 1;
            return self.at == 128;
        }
        false
    }
}

pub fn all() -> Vec<Def> {
    vec![
        def("vca", "VCA", Tool, "A volume knob that a voltage turns. An envelope into CV makes notes out of a drone.", &[
            led("OPEN", Tint::Green), amt("LEVEL", 0.0).big(), att("CV", 1.0), sw("CURVE", &["STRAIGHT", "ROUND"], 1), inp("IN"), inp("CV"), out("OUT"),
        ], |mk| {
            let (k, mut g) = (glide(0.0008, mk.sr), One(0.0));
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let v = (io.p[0] + io.i(1, s) * io.p[1] * 0.125).clamp(0.0, 1.5);
                    let v = g.lp(if io.sw(2) == 1 { v * v } else { v }, k);
                    let x = io.i(0, s) * v;
                    io.o(0, s, x);
                }
                io.leds[0] = g.0.min(1.0);
            })
        }),
        def("vca4", "QUAD VCA", Tool, "Four of them, each also mixed into the outputs after it until you take one out by hand.", &[
            led("1", Tint::Green), led("2", Tint::Green), led("3", Tint::Green), led("4", Tint::Green), amt("1", 0.0), amt("2", 0.0), amt("3", 0.0), amt("4", 0.0), inp("IN 1"), inp("IN 2"), inp("IN 3"), inp("IN 4"), inp("CV 1"), inp("CV 2"), inp("CV 3"), inp("CV 4"), out("1"), out("2"), out("3"), out("4"), out("MIX"),
        ], |mk| {
            let (k, mut g) = (glide(0.0008, mk.sr), [One(0.0); 4]);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let mut sum = 0.0;
                    for n in 0..4 {
                        let v = (io.p[n] + io.i(4 + n, s) * 0.125).clamp(0.0, 1.4);
                        let x = io.i(n, s) * g[n].lp(v * v, k);
                        io.o(n, s, x);
                        sum += x;
                    }
                    io.o(4, s, sum);
                }
                for n in 0..4 { io.leds[n] = g[n].0.min(1.0) }
            })
        }),
        def("mix4", "MIXER", Tool, "Four sounds or voltages into one.", &[
            amt("1", 0.8), amt("2", 0.8), amt("3", 0.8), amt("4", 0.8), amt("ALL", 1.0), inp("IN 1"), inp("IN 2"), inp("IN 3"), inp("IN 4"), out("MIX"), out("UPSIDE"),
        ], |_| Box::new(move |io| {
            for s in 0..BLOCK {
                let sum = (0..4).map(|n| io.i(n, s) * io.p[n]).sum::<f32>() * io.p[4];
                io.o(0, s, sum);
                io.o(1, s, -sum);
            }
        })),
        def("mixst", "STEREO MIXER", Tool, "Four sounds placed left to right, with a SEND for an effect.", &[
            amt("LEVEL 1", 0.7), amt("LEVEL 2", 0.7), amt("LEVEL 3", 0.7), amt("LEVEL 4", 0.7), att("PAN 1", 0.0), att("PAN 2", 0.0), att("PAN 3", 0.0), att("PAN 4", 0.0), amt("SEND 1", 0.0), amt("SEND 2", 0.0), amt("SEND 3", 0.0), amt("SEND 4", 0.0),
            inp("IN 1"), inp("IN 2"), inp("IN 3"), inp("IN 4"), inp("BACK L"), inp("BACK R"), out("LEFT"), out("RIGHT"), out("SEND"),
        ], |_| Box::new(move |io| {
            let pan: [(f32, f32); 4] = std::array::from_fn(|n| { let a = (io.p[4 + n] + 1.0) * PI * 0.25; (a.cos() * 1.3, a.sin() * 1.3) });
            for s in 0..BLOCK {
                let (mut l, mut r, mut send) = (io.i(4, s), io.or(5, s, io.i(4, s)), 0.0);
                for n in 0..4 { let x = io.i(n, s) * io.p[n]; l += x * pan[n].0; r += x * pan[n].1; send += x * io.p[8 + n] }
                io.o(0, s, l);
                io.o(1, s, r);
                io.o(2, s, send);
            }
        })),
        def("atten", "SCALER", Tool, "Four voltages turned down, up or upside down, and moved. An empty input is a steady 5 volts, so it makes voltages too.", &[
            att("BY 1", 1.0), att("BY 2", 1.0), att("BY 3", 1.0), att("BY 4", 1.0), knob("PLUS 1", -5.0, 5.0, 0.0).unit("V"), knob("PLUS 2", -5.0, 5.0, 0.0).unit("V"), knob("PLUS 3", -5.0, 5.0, 0.0).unit("V"), knob("PLUS 4", -5.0, 5.0, 0.0).unit("V"), inp("IN 1"), inp("IN 2"), inp("IN 3"), inp("IN 4"), out("1"), out("2"), out("3"), out("4"),
        ], |_| Box::new(move |io| for s in 0..BLOCK { for n in 0..4 { let x = io.or(n, s, 5.0) * io.p[n] + io.p[4 + n]; io.o(n, s, x) } })),
        def("mult", "COPIES", Tool, "One in, four the same out. Twice.", &[inp("IN A"), inp("IN B"), out("A"), out("A"), out("A"), out("A"), out("B"), out("B"), out("B"), out("B")], |_| Box::new(move |io| {
            for s in 0..BLOCK { let (a, b) = (io.i(0, s), io.or(1, s, io.i(0, s))); for n in 0..4 { io.o(n, s, a); io.o(n + 4, s, b) } }
        })),
        def("octave", "TRANSPOSE", Tool, "Moves a pitch by octaves and semitones, exactly.", &[
            knob("OCTAVE", -4.0, 4.0, 0.0).unit("st").big(), semi("SEMI", 12.0), knob("FINE", -50.0, 50.0, 0.0).unit("ct"), inp("PITCH"), inp("PLUS"), out("PITCH"), out("OCT UP"), out("FIFTH"),
        ], |_| Box::new(move |io| for s in 0..BLOCK {
            let v = io.i(0, s) + io.i(1, s) + io.p[0].near() + io.p[1].near() / 12.0 + io.p[2] / 1200.0;
            io.o(0, s, v);
            io.o(1, s, v + 1.0);
            io.o(2, s, v + 7.0 / 12.0);
        })),
        def("ring", "RING MOD", Tool, "Multiplies two sounds: robots, bells and broken radios. A tone inside if B is empty.", &[
            freq("TONE", 1.0, 4000.0, 220.0), amt("MIX", 1.0), inp("A"), inp("B"), out("OUT"), out("TONE"),
        ], |mk| {
            let (inv, mut p) = (1.0 / mk.sr, Phase(0.0));
            Box::new(move |io| for s in 0..BLOCK {
                p.step(io.p[0] * inv);
                let (a, t) = (io.i(0, s), p.sin() * 5.0);
                let b = io.or(1, s, t);
                io.o(0, s, mix(a, a * b * 0.2, io.p[1]));
                io.o(1, s, t);
            })
        }),
        def("xfade", "CROSSFADER", Tool, "From A to B, in stereo, by hand or by voltage.", &[
            Ctl::Slider { name: "A - B", min: 0.0, max: 1.0, def: 0.5, unit: "%" }, inp("A L"), inp("A R"), inp("B L"), inp("B R"), inp("CV"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let (k, mut g) = (glide(0.002, mk.sr), One(0.5));
            Box::new(move |io| for s in 0..BLOCK {
                let t = g.lp((io.p[0] + io.i(4, s) * 0.1).clamp(0.0, 1.0), k) * PI * 0.5;
                let (a, b) = (t.cos(), t.sin());
                io.o(0, s, io.i(0, s) * a + io.i(2, s) * b);
                io.o(1, s, io.or(1, s, io.i(0, s)) * a + io.or(3, s, io.i(2, s)) * b);
            })
        }),
        def("pan", "PANNER", Tool, "Puts a sound left, right or anywhere between, and can swing it there by itself.", &[
            att("PAN", 0.0).big(), amt("SWING", 0.0), freq("SPEED", 0.05, 20.0, 0.5), inp("IN"), inp("PAN"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let (inv, mut p) = (1.0 / mk.sr, Phase(0.0));
            Box::new(move |io| for s in 0..BLOCK {
                p.step(io.p[2] * inv);
                let a = ((io.p[0] + io.i(1, s) * 0.2 + p.sin() * io.p[1]).clamp(-1.0, 1.0) + 1.0) * 0.25;
                let x = io.i(0, s) * 1.25;
                io.o(0, s, x * sin1(a * 0.5 + 0.25));
                io.o(1, s, x * sin1(a * 0.5));
            })
        }),
        def("mutes", "MUTES", Tool, "Six switches to bring parts in and out. No clicks.", &[
            tog("1", true), tog("2", true), tog("3", true), tog("4", true), tog("5", true), tog("6", true), inp("1"), inp("2"), inp("3"), inp("4"), inp("5"), inp("6"), out("1"), out("2"), out("3"), out("4"), out("5"), out("6"),
        ], |mk| {
            let (k, mut g) = (glide(0.004, mk.sr), [One(1.0); 6]);
            Box::new(move |io| for s in 0..BLOCK { for n in 0..6 { let x = io.i(n, s) * g[n].lp(io.p[n], k); io.o(n, s, x) } })
        }),
        def("mathv", "VOLT MATHS", Tool, "Plus, minus, higher, lower, and the always-positive half: arithmetic for voltages.", &[
            inp("A"), inp("B"), out("A+B"), out("A-B"), out("HIGHER"), out("LOWER"), out("|A|"), out("UPPER"), out("LOWER H"),
        ], |_| Box::new(move |io| for s in 0..BLOCK {
            let (a, b) = (io.i(0, s), io.i(1, s));
            for (n, v) in [a + b, a - b, a.max(b), a.min(b), a.abs(), a.max(0.0), a.min(0.0)].into_iter().enumerate() { io.o(n, s, v) }
        })),
        def("midside", "MID & SIDE", Tool, "Splits stereo into middle and edges, and puts it together again with WIDTH.", &[
            knob("WIDTH", 0.0, 2.0, 1.0).big(), inp("LEFT"), inp("RIGHT"), inp("MID"), inp("SIDE"), out("MID"), out("SIDE"), out("LEFT"), out("RIGHT"),
        ], |_| Box::new(move |io| for s in 0..BLOCK {
            let (l, r) = (io.i(0, s), io.or(1, s, io.i(0, s)));
            let (m, d) = ((l + r) * 0.5, (l - r) * 0.5);
            io.o(0, s, m);
            io.o(1, s, d);
            let (m, d) = (io.or(2, s, m), io.or(3, s, d) * io.p[0]);
            io.o(2, s, m + d);
            io.o(3, s, m - d);
        })),
        def("duck", "DUCKER", Tool, "Pushes a sound down each time the kick hits, and lets it swell back. The pumping of dance music.", &[
            led("DUCK", Tint::Violet), amt("AMOUNT", 0.8).big(), secs("HOLD", 0.001, 0.3, 0.02), secs("RETURN", 0.03, 1.5, 0.22), inp("LEFT"), inp("RIGHT"), inp("TRIG"), out("LEFT"), out("RIGHT"), out("CV"),
        ], |mk| {
            let (sr, mut e, mut t, mut g) = (mk.sr, Edge::default(), 9.0f32, One(1.0));
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if e.rise(io.i(2, s)) { t = 0.0 }
                    t += 1.0 / sr;
                    let x = ((t - io.p[1]) / io.p[2]).clamp(0.0, 1.0);
                    let v = g.lp(1.0 - io.p[0] * (1.0 - x * x * (3.0 - 2.0 * x)), 0.02);
                    io.o(0, s, io.i(0, s) * v);
                    io.o(1, s, io.or(1, s, io.i(0, s)) * v);
                    io.o(2, s, v * 8.0);
                }
                io.leds[0] = 1.0 - g.0;
            })
        }),
        def("scope", "SCOPE", Tool, "See the sound. What goes in comes out again unchanged.", &[
            WAVE, knob("TIME", 1.0, 40.0, 4.0), knob("SIZE", 0.2, 4.0, 1.0), inp("IN"), out("THRU"),
        ], |_| {
            let mut t = Trace::new();
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let x = io.i(0, s);
                    io.o(0, s, x);
                    if t.push(x, io.p[0].near() as usize) { for n in 0..128 { io.screen[n] = (t.buf[n] * io.p[1] * 0.15).clamp(-1.0, 1.0) } }
                }
            })
        }),
        def("orbit", "ORBITS", Tool, "Draws left against right. Stereo music blooms, two oscillators tie knots.", &[
            DOTS, knob("SIZE", 0.2, 4.0, 1.0), inp("X"), inp("Y"), out("X"), out("Y"),
        ], |_| {
            let mut n = 0usize;
            Box::new(move |io| for s in 0..BLOCK {
                let (x, y) = (io.i(0, s), io.i(1, s));
                io.o(0, s, x);
                io.o(1, s, y);
                n += 1;
                if n.is_multiple_of(11) { let k = n / 11 % 64 * 2; io.screen[k] = (x * io.p[0] * 0.16).clamp(-1.0, 1.0); io.screen[k + 1] = (y * io.p[0] * 0.16).clamp(-1.0, 1.0) }
            })
        }),
        def("spectrum", "SPECTRUM", Tool, "See which pitches are in a sound, low on the left, high on the right.", &[
            BARS, knob("GAIN", 0.2, 6.0, 1.5), inp("IN"), out("THRU"),
        ], |mk| {
            let (mut f, mut v) = ([Svf::default(); 32], [0.0f32; 32]);
            let g: [f32; 32] = std::array::from_fn(|n| svf_g(40.0 * (n as f32 * 0.275).two(), mk.sr));
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let x = io.i(0, s);
                    io.o(0, s, x);
                    for n in 0..32 { v[n] = (f[n].run(x, g[n], 0.18).bp.abs() * 0.1).max(v[n] * 0.9997) }
                }
                for x in 0..crate::SCREEN { io.screen[x] = if x % 4 == 3 { 0.0 } else { (v[x / 4] * io.p[0] * (1.0 + x as f32 * 0.02)).sqrt().min(1.0) } }
            })
        }),
        def("tuner", "TUNER", Tool, "Names the note that is coming in and how far off it is.", &[
            Ctl::Screen(Show::Number), led("FLAT", Tint::Red), led("TRUE", Tint::Green), led("SHARP", Tint::Red), inp("IN"), out("THRU"), out("A 440"),
        ], |mk| {
            let (sr, mut a, mut b, mut last, mut t, mut hz_now, mut p) = (mk.sr, One(0.0), One(0.0), 0.0f32, 0.0f32, 0.0f32, Phase(0.0));
            let mut peak = 0.0f32;
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let x = io.i(0, s);
                    io.o(0, s, x);
                    p.step(440.0 / sr);
                    io.o(1, s, p.sin() * 5.0);
                    let low = b.lp(a.lp(x, 0.06), 0.06);
                    peak = low.abs().max(peak * 0.9999);
                    t += 1.0;
                    if last <= peak * 0.1 && low > peak * 0.1 && t > sr / 2500.0 && peak > 0.02 {
                        let f = sr / t;
                        hz_now = if (f / hz_now.max(1.0) - 1.0).abs() > 0.08 { f } else { hz_now + (f - hz_now) * 0.1 };
                        t = 0.0;
                    }
                    last = low;
                }
                let note = if hz_now > 20.0 && t < sr * 0.5 { 69.0 + 12.0 * (hz_now / 440.0).log2() } else { 0.0 };
                io.screen[0] = note;
                io.screen[1] = if note > 0.0 { 1.0 } else { 0.0 };
                let off = note - note.near();
                for (n, on) in [off < -0.06, off.abs() <= 0.06, off > 0.06].into_iter().enumerate() { io.leds[n] = (on && note > 0.0) as u8 as f32 }
            })
        }),
        def("meter", "BIG METER", Tool, "Two bars of light that dance. Zero is where the red begins.", &[
            BARS, led("LEFT", Tint::Red), led("RIGHT", Tint::Red), inp("LEFT"), inp("RIGHT"), out("LEFT"), out("RIGHT"),
        ], |_| {
            let mut v = [0.0f32; 2];
            Box::new(move |io| {
                for s in 0..BLOCK { for c in 0..2 { let x = if c == 1 { io.or(1, s, io.i(0, s)) } else { io.i(0, s) }; io.o(c, s, x); v[c] = (x.abs() * 0.2).max(v[c] * 0.99993) } }
                for c in 0..2 {
                    let db = ((20.0 * v[c].max(1e-4).log10() + 42.0) / 48.0).clamp(0.0, 1.0);
                    for x in 0..60 { io.screen[c * 68 + x] = db }
                    io.led(c, if v[c] > 1.0 { 1.0 } else { 0.0 });
                }
            })
        }),
        def("lights", "LIGHT SHOW", Tool, "Eight bright lamps that follow a sound or a beat. Does nothing for the music and everything for the mood.", &[
            led("1", Tint::Red), led("2", Tint::Amber), led("3", Tint::Green), led("4", Tint::Cyan), led("5", Tint::Blue), led("6", Tint::Violet), led("7", Tint::White), led("8", Tint::Red), sw("SHOW", &["CHASE", "LEVEL", "SPARKLE"], 0), inp("IN"), out("THRU"),
        ], |mk| {
            let (mut v, mut e, seed) = (0.0f32, Edge::default(), mk.seed);
            Box::new(move |io| {
                for s in 0..BLOCK { let x = io.i(0, s); io.o(0, s, x); v = (x.abs() * 0.16).max(v * 0.9998); if e.rise(x) { io.mem[0] += 1.0 } }
                let t = if io.has(0) { io.mem[0] } else { (io.beat_at(0) * 2.0).down() };
                for n in 0..8 {
                    let on = match io.sw(0) { 0 => (t as i64).rem_euclid(8) == n as i64, 1 => v * 8.0 > n as f32, _ => dice(seed + n as u64, t as u64) > 0.6 };
                    io.led(n, on as u8 as f32);
                }
            })
        }),
        def("blank", "BLANK PANEL", Tool, "Covers a hole. Has a small light, because a rack should never be quite dark.", &[led("GLOW", Tint::Amber)], |_| Box::new(|io| io.leds[0] = 0.35)),
    ]
}
