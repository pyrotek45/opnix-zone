//! Slow things that move other things.

use super::kit::*;

pub fn all() -> Vec<Def> {
    vec![
        def("adsr", "ENVELOPE", Mod, "The shape of a note. ATTACK rises, DECAY falls to SUSTAIN while the gate is held, RELEASE lets go.", &[
            led("LEVEL", Tint::Green), secs("ATTACK", 0.001, 6.0, 0.005), secs("DECAY", 0.005, 8.0, 0.25), amt("SUSTAIN", 0.6), secs("RELEASE", 0.005, 10.0, 0.3), push("TEST"), inp("GATE"), inp("AGAIN"), out("ENV"), out("UPSIDE"), out("END"),
        ], |mk| {
            let sr = mk.sr;
            let (mut a, mut e, mut r, mut done) = (Adsr::default(), Edge::default(), Edge::default(), 0.0f32);
            Box::new(move |io| {
                let (at, de, re) = (glide(io.p[0], sr), glide(io.p[1] * 0.4, sr), glide(io.p[3] * 0.4, sr));
                for s in 0..BLOCK {
                    e.rise(io.i(0, s) + io.p[4] * 8.0);
                    let again = r.rise(io.i(1, s));
                    let was = a.level > 0.002;
                    let v = a.run(e.high(), again, at, de, io.p[2], re);
                    if was && v <= 0.002 { done = 0.01 * sr }
                    done -= 1.0;
                    io.o(0, s, v * 8.0);
                    io.o(1, s, -v * 8.0);
                    io.o(2, s, if done > 0.0 { GATE } else { 0.0 });
                }
                io.leds[0] = a.level;
            })
        }),
        def("ad2", "TWO SHAPES", Mod, "Two quick rise-and-fall envelopes for drums and plucks. The second is hit by the first if nothing is plugged in.", &[
            led("A", Tint::Amber), led("B", Tint::Cyan), secs("RISE A", 0.001, 2.0, 0.002), secs("FALL A", 0.01, 6.0, 0.3), secs("RISE B", 0.001, 2.0, 0.002), secs("FALL B", 0.01, 6.0, 1.0), inp("TRIG A"), inp("TRIG B"), out("A"), out("B"),
        ], |mk| {
            let sr = mk.sr;
            let (mut e, mut v, mut up) = ([Edge::default(); 2], [0.0f32; 2], [false; 2]);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    for n in 0..2 {
                        let t = if n == 1 { io.or(1, s, io.i(0, s)) } else { io.i(0, s) };
                        if e[n].rise(t) { up[n] = true }
                        if up[n] { v[n] += 1.0 / (io.p[n * 2] * sr); if v[n] >= 1.0 { v[n] = 1.0; up[n] = false } } else { v[n] *= 1.0 - 4.6 / (io.p[n * 2 + 1] * sr) }
                        io.o(n, s, v[n] * 8.0);
                    }
                }
                io.leds[0] = v[0];
                io.leds[1] = v[1];
            })
        }),
        def("slope", "SLOPE", Mod, "A rise and a fall with a curve: an envelope, an LFO when it LOOPs, a glide for whatever goes into IN.", &[
            led("LEVEL", Tint::Violet), secs("RISE", 0.001, 12.0, 0.1), secs("FALL", 0.001, 12.0, 0.4), att("CURVE", 0.0), tog("LOOP", false), inp("TRIG"), inp("IN"), inp("RISE"), inp("FALL"), out("OUT"), out("AT TOP"), out("AT END"),
        ], |mk| {
            let sr = mk.sr;
            let (mut e, mut x, mut up, mut slid, mut top, mut end) = (Edge::default(), 0.0f32, false, 0.0f32, 0.0f32, 0.0f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if e.rise(io.i(0, s)) || (io.on(3) && !up && x <= 0.0) { up = true }
                    let rise = 1.0 / (io.p[0] * (-io.i(2, s) * 0.5).two() * sr);
                    let fall = 1.0 / (io.p[1] * (-io.i(3, s) * 0.5).two() * sr);
                    if up { x += rise; if x >= 1.0 { x = 1.0; up = false; top = 0.005 * sr } } else if x > 0.0 { x -= fall; if x <= 0.0 { x = 0.0; end = 0.005 * sr } }
                    top -= 1.0;
                    end -= 1.0;
                    let c = io.p[2];
                    let y = if c >= 0.0 { x.powf(1.0 + c * 3.0) } else { 1.0 - (1.0 - x).powf(1.0 - c * 3.0) };
                    let goal = io.i(1, s);
                    slid += (goal - slid).clamp(-8.0 * fall, 8.0 * rise);
                    io.o(0, s, if io.has(1) { slid } else { y * 8.0 });
                    io.o(1, s, if top > 0.0 { GATE } else { 0.0 });
                    io.o(2, s, if end > 0.0 { GATE } else { 0.0 });
                }
                io.leds[0] = if io.has(1) { slid.abs() / 8.0 } else { x };
            })
        }),
        def("lfo", "LFO", Mod, "A slow wave to move knobs with. SYNC ties it to the studio's tempo.", &[
            led("WAVE", Tint::Cyan), freq("RATE", 0.02, 40.0, 1.0).big(), amt("DEPTH", 1.0), sw("SYNC", &["FREE", "4 BARS", "2 BARS", "1 BAR", "1/2", "1/4", "1/8", "1/16"], 0), tog("ABOVE 0", false), inp("RATE"), inp("RESET"), out("SINE"), out("TRI"), out("SAW"), out("SQUARE"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let mut e = Edge::default();
            Box::new(move |io| {
                let mut last = 0.0;
                let sync = io.sw(2);
                for s in 0..BLOCK {
                    if e.rise(io.i(1, s)) { io.mem[0] = 0.0 }
                    let p = if sync > 0 && io.beat.playing {
                        (io.beat_at(s) / [16.0, 8.0, 4.0, 2.0, 1.0, 0.5, 0.25][sync - 1]).part() as f32
                    } else {
                        let rate = if sync > 0 { io.beat.bpm / 60.0 / [16.0, 8.0, 4.0, 2.0, 1.0, 0.5, 0.25][sync - 1] } else { io.p[0] };
                        io.mem[0] = (io.mem[0] + (rate * io.i(0, s).clamp(-8.0, 6.0).two() * inv) as f64).part();
                        io.mem[0] as f32
                    };
                    let up = if io.on(3) { 1.0 } else { 0.0 };
                    let k = io.p[1] * if io.on(3) { 4.0 } else { 5.0 };
                    let q = Phase(p);
                    let v = [q.sin(), q.tri(), 1.0 - 2.0 * p, if p < 0.5 { 1.0 } else { -1.0 }];
                    for n in 0..4 { io.o(n, s, (v[n] + up) * k) }
                    last = v[0];
                }
                io.leds[0] = last * 0.5 + 0.5;
            })
        }),
        def("lfo4", "FOUR WAVES", Mod, "Four slow waves, each a little slower than the last. Everything in the patch can breathe at its own pace.", &[
            led("1", Tint::Red), led("2", Tint::Amber), led("3", Tint::Green), led("4", Tint::Blue), freq("RATE", 0.01, 20.0, 0.3).big(), knob("APART", 1.0, 4.0, 1.6), amt("SHAPE", 0.0), inp("RATE"), out("1"), out("2"), out("3"), out("4"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            Box::new(move |io| {
                let rate = io.p[0] * io.i(0, 0).clamp(-6.0, 6.0).two();
                for n in 0..4 {
                    let step = (rate / io.p[1].powi(n as i32) * inv) as f64;
                    let mut v = 0.0;
                    for s in 0..BLOCK {
                        io.mem[n] = (io.mem[n] + step).part();
                        let p = Phase(io.mem[n] as f32);
                        v = mix(p.sin(), p.tri().signum() * (1.0 - (-p.tri().abs() * 30.0).fade()), io.p[2]);
                        io.o(n, s, v * 5.0);
                    }
                    io.leds[n] = v * 0.5 + 0.5;
                }
            })
        }),
        def("wobble", "WOBBLE", Mod, "The studio's tempo as a wave, with dotted and triplet times and a shape you can lean. Straight into a filter for the obvious.", &[
            led("WAVE", Tint::Violet), sw("TIME", &["1 BAR", "1/2", "1/4", "1/4 T", "1/8", "1/8 T", "1/16", "1/16 T", "1/32"], 4).big(), amt("LEAN", 0.5), amt("ROUND", 0.7), amt("DEPTH", 0.8), inp("TIME"), out("OUT"), out("UPSIDE"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let mut one = One(0.0);
            Box::new(move |io| {
                const T: [f64; 9] = [4.0, 2.0, 1.0, 2.0 / 3.0, 0.5, 1.0 / 3.0, 0.25, 1.0 / 6.0, 0.125];
                let t = T[(io.sw(0) as f32 + io.i(0, 0)).near().clamp(0.0, 8.0) as usize];
                let mut v = 0.0;
                for s in 0..BLOCK {
                    let p = if io.beat.playing { (io.beat_at(s) / t).part() } else { io.mem[0] = (io.mem[0] + (io.beat.bpm / 60.0 * inv) as f64 / t).part(); io.mem[0] } as f32;
                    let k = io.p[1].clamp(0.02, 0.98);
                    let x = if p < k { p / k } else { (1.0 - p) / (1.0 - k) };
                    let y = mix(if x > 0.5 { 1.0 } else { 0.0 }, x * x * (3.0 - 2.0 * x), io.p[2]);
                    v = one.lp(y, 0.02);
                    io.o(0, s, v * 8.0 * io.p[3]);
                    io.o(1, s, (1.0 - v) * 8.0 * io.p[3]);
                }
                io.leds[0] = v;
            })
        }),
        def("random", "RANDOM", Mod, "Chance, smooth and stepped, at the RATE you set or on your own clock. Everyone in the studio gets the same luck.", &[
            led("STEP", Tint::Amber), freq("RATE", 0.05, 40.0, 2.0), amt("SPREAD", 1.0), amt("GLIDE", 0.5), inp("CLOCK"), out("STEPS"), out("SMOOTH"), out("GATE"),
        ], |mk| {
            let (sr, inv, seed) = (mk.sr, 1.0 / mk.sr, mk.seed);
            let mut e = Edge::default();
            let mut sm = 0.0f32;
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let tick = if io.has(0) { e.rise(io.i(0, s)) } else { io.mem[0] += (io.p[0] * inv) as f64; io.mem[0] >= 1.0 };
                    if tick { io.mem[0] = 0.0; io.mem[1] += 1.0 }
                    let v = (dice(seed, io.mem[1] as u64) * 2.0 - 1.0) * io.p[1] * 5.0;
                    sm += (v - sm) * glide(0.001 + io.p[2] * io.p[2] * 1.2, sr);
                    io.o(0, s, v);
                    io.o(1, s, sm);
                    io.o(2, s, if dice(seed ^ 77, io.mem[1] as u64) > 0.5 && (if io.has(0) { e.high() } else { io.mem[0] < 0.5 }) { GATE } else { 0.0 });
                }
                io.leds[0] = (io.outs[0][0] * 0.1 + 0.5).clamp(0.0, 1.0);
            })
        }),
        def("chaos", "BUTTERFLY", Mod, "Weather in a box: three voltages that circle two points and never repeat.", &[
            DOTS, freq("SPEED", 0.02, 200.0, 0.8).big(), knob("STORM", 14.0, 60.0, 28.0), inp("SPEED"), out("X"), out("Y"), out("Z"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let mut count = 0usize;
            Box::new(move |io| {
                if io.mem[0] == 0.0 && io.mem[1] == 0.0 { io.mem[0] = 1.0; io.mem[1] = 1.2; io.mem[2] = 20.0 }
                let dt = ((io.p[0] * io.i(0, 0).clamp(-6.0, 6.0).two()).min(600.0) * inv) as f64;
                for s in 0..BLOCK {
                    let (x, y, z) = (io.mem[0], io.mem[1], io.mem[2]);
                    io.mem[0] = (x + 10.0 * (y - x) * dt).clamp(-90.0, 90.0);
                    io.mem[1] = (y + (x * (io.p[1] as f64 - z) - y) * dt).clamp(-90.0, 90.0);
                    io.mem[2] = (z + (x * y - 8.0 / 3.0 * z) * dt).clamp(0.0, 120.0);
                    io.o(0, s, io.mem[0] as f32 * 0.25);
                    io.o(1, s, io.mem[1] as f32 * 0.2);
                    io.o(2, s, io.mem[2] as f32 * 0.2 - 5.0);
                }
                count += 1;
                if count.is_multiple_of(24) {
                    io.screen.copy_within(2.., 0);
                    io.screen[126] = io.mem[0] as f32 / 24.0;
                    io.screen[127] = io.mem[2] as f32 / 26.0 - 1.0;
                }
            })
        }),
        def("sah", "SAMPLE & HOLD", Mod, "Catches a voltage at each trigger and holds it. The second one follows while its gate is up. Noise inside if IN is empty.", &[
            led("A", Tint::Green), secs("GLIDE", 0.001, 2.0, 0.001), inp("IN A"), inp("TRIG A"), inp("IN B"), inp("GATE B"), out("HELD A"), out("HELD B"),
        ], |mk| {
            let (sr, mut e, mut n, mut a) = (mk.sr, [Edge::default(); 2], Noise::new(mk.seed), 0.0f32);
            Box::new(move |io| {
                let k = glide(io.p[0], sr);
                for s in 0..BLOCK {
                    let w = n.next() * 5.0;
                    if e[0].rise(io.i(1, s)) { io.mem[0] = io.or(0, s, w) as f64; io.led(0, 1.0) }
                    e[1].rise(io.i(3, s));
                    if e[1].high() { io.mem[1] = io.or(2, s, w) as f64 }
                    a += (io.mem[0] as f32 - a) * k;
                    io.o(0, s, a);
                    io.o(1, s, io.mem[1] as f32);
                }
                io.led(0, 0.0);
            })
        }),
        def("slew", "GLIDE", Mod, "Smooths jumps: portamento for pitches, softness for anything. Up and down apart if you like.", &[
            secs("UP", 0.001, 5.0, 0.08), secs("DOWN", 0.001, 5.0, 0.08), tog("LINKED", true), inp("IN"), inp("IN 2"), out("OUT"), out("OUT 2"),
        ], |mk| {
            let (sr, mut v) = (mk.sr, [0.0f32; 2]);
            Box::new(move |io| {
                let (u, d) = (glide(io.p[0], sr), glide(if io.on(2) { io.p[0] } else { io.p[1] }, sr));
                for s in 0..BLOCK {
                    for n in 0..2 { let x = io.i(n, s); v[n] += (x - v[n]) * if x > v[n] { u } else { d }; io.o(n, s, v[n]) }
                }
            })
        }),
        def("follow", "FOLLOWER", Mod, "Listens to a sound and gives out how loud it is, and a gate when it is loud enough.", &[
            led("LEVEL", Tint::Green), led("GATE", Tint::Red), knob("GAIN", 0.0, 8.0, 1.5), secs("ATTACK", 0.001, 0.3, 0.005), secs("RELEASE", 0.01, 2.0, 0.15), amt("THRESHOLD", 0.3), inp("IN"), out("LEVEL"), out("UPSIDE"), out("GATE"),
        ], |mk| {
            let (sr, mut v, mut open) = (mk.sr, 0.0f32, false);
            Box::new(move |io| {
                let (a, r) = (glide(io.p[1], sr), glide(io.p[2], sr));
                for s in 0..BLOCK {
                    let x = (io.i(0, s) * io.p[0]).abs().min(10.0);
                    v += (x - v) * if x > v { a } else { r };
                    let at = io.p[3] * 8.0;
                    open = if open { v > at * 0.8 } else { v > at };
                    io.o(0, s, v.min(8.0));
                    io.o(1, s, 8.0 - v.min(8.0));
                    io.o(2, s, if open { GATE } else { 0.0 });
                }
                io.leds[0] = v / 8.0;
                io.leds[1] = open as u8 as f32;
            })
        }),
        def("macro", "HANDS", Mod, "Four big knobs that are just voltages. Patch them to what matters and play the whole rack.", &[
            amt("ONE", 0.0).big(), amt("TWO", 0.0).big(), amt("THREE", 0.0).big(), amt("FOUR", 0.0).big(), sw("RANGE", &["0 TO 8", "-5 TO 5"], 0), out("1"), out("2"), out("3"), out("4"),
        ], |_| Box::new(move |io| {
            for n in 0..4 {
                let v = if io.sw(4) == 0 { io.p[n] * 8.0 } else { io.p[n] * 10.0 - 5.0 };
                io.outs[n] = [v; BLOCK];
            }
        })),
        def("stick", "XY PAD", Mod, "Two sliders and a wandering point. DRIFT lets it move by itself around where you left it.", &[
            DOTS, Ctl::Slider { name: "X", min: -5.0, max: 5.0, def: 0.0, unit: "V" }, Ctl::Slider { name: "Y", min: -5.0, max: 5.0, def: 0.0, unit: "V" }, amt("DRIFT", 0.0), freq("SPEED", 0.05, 5.0, 0.4), out("X"), out("Y"), out("-X"), out("-Y"), out("FAR"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            Box::new(move |io| {
                io.mem[0] += (io.p[3] * inv) as f64 * BLOCK as f64;
                let t = io.mem[0] as f32;
                let x = io.p[0] + (sin1(t) + sin1(t * 1.618)) * io.p[2] * 2.2;
                let y = io.p[1] + (sin1(t * 1.27 + 0.3) + sin1(t * 0.71)) * io.p[2] * 2.2;
                for (n, v) in [x, y, -x, -y, (x * x + y * y).sqrt()].into_iter().enumerate() { io.outs[n] = [v; BLOCK] }
                io.screen.fill(0.0);
                for k in 0..64 { let a = k as f32 / 64.0; io.screen[k * 2] = x / 6.0 + sin1(a) * 0.05; io.screen[k * 2 + 1] = y / 6.0 + sin1(a + 0.25) * 0.09 }
            })
        }),
        def("bounce", "BOUNCING BALLS", Mod, "Drop three balls. Each landing is a trigger, each height a voltage. GRAVITY and SPRING do the rest.", &[
            BARS, led("1", Tint::Red), led("2", Tint::Green), led("3", Tint::Blue), knob("GRAVITY", 0.5, 20.0, 5.0), amt("SPRING", 0.8), push("DROP"), tog("FOREVER", false), inp("DROP"), out("LAND 1"), out("LAND 2"), out("LAND 3"), out("HEIGHT 1"), out("HEIGHT 2"), out("HEIGHT 3"),
        ], |mk| {
            let (sr, inv, mut e, mut b, mut hit) = (mk.sr, 1.0 / mk.sr, Edge::default(), Edge::default(), [0.0f32; 3]);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let by_hand = b.rise(io.p[2] * 5.0);
                    if e.rise(io.i(0, s)) || by_hand { for n in 0..3 { io.mem[n * 2] = 0.55 + n as f64 * 0.21; io.mem[n * 2 + 1] = 0.0 } }
                    for n in 0..3 {
                        let (mut h, mut v) = (io.mem[n * 2], io.mem[n * 2 + 1]);
                        if h > 0.0 || v > 0.0 {
                            v -= (io.p[0] * inv) as f64;
                            h += v * inv as f64;
                            if h <= 0.0 {
                                h = 0.0;
                                v = -v * if io.on(3) { 1.0 } else { 0.35 + 0.6 * io.p[1] as f64 };
                                hit[n] = 0.006 * sr;
                                io.led(n, 1.0);
                                if v < 0.05 { v = 0.0 }
                            }
                        }
                        io.mem[n * 2] = h;
                        io.mem[n * 2 + 1] = v;
                        hit[n] -= 1.0;
                        io.o(n, s, if hit[n] > 0.0 { GATE } else { 0.0 });
                        io.o(n + 3, s, h as f32 * 8.0);
                    }
                }
                io.screen.fill(0.0);
                for n in 0..3 { io.led(n, 0.0); for k in 0..24 { io.screen[14 + n * 38 + k] = io.mem[n * 2] as f32 } }
            })
        }),
        def("drift", "DRIFT", Mod, "Four voltages that wander like old machines warming up. A little into every pitch and the patch comes alive.", &[
            freq("SPEED", 0.01, 5.0, 0.2), amt("RANGE", 0.3), out("1"), out("2"), out("3"), out("4"),
        ], |mk| {
            let (inv, seed) = (1.0 / mk.sr, mk.seed);
            Box::new(move |io| {
                io.mem[0] += (io.p[0] * inv) as f64 * BLOCK as f64;
                for n in 0..4 {
                    let x = io.mem[0] * (1.0 + n as f64 * 0.17);
                    let (a, t) = (x.down() as u64, x.part() as f32);
                    let k = seed ^ (n as u64 * 991);
                    let v = mix(dice(k, a), dice(k, a + 1), t * t * (3.0 - 2.0 * t)) * 2.0 - 1.0;
                    io.outs[n] = [v * io.p[1] * 5.0; BLOCK];
                }
            })
        }),
    ]
}
