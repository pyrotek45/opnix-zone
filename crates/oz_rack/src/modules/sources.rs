//! Things that make sound by themselves.

use super::kit::*;

/// Fills a module's screen with one turn of a wave.
fn draw(io: &mut Io, mut f: impl FnMut(f32) -> f32) {
    for n in 0..crate::SCREEN {
        io.screen[n] = f(n as f32 / crate::SCREEN as f32);
    }
}

/// Two waves of a table, blended: sine, soft, hollow, bright, voice, bell, reed, harsh.
fn table(shape: f32, p: f32) -> f32 {
    let one = |n: usize| -> f32 {
        match n {
            0 => sin1(p),
            1 => soft(sin1(p) * 2.4 + 0.3) * 1.05,
            2 => sin1(p) + sin1(p * 3.0) * 0.33 + sin1(p * 5.0) * 0.2,
            3 => (1..9).map(|h| sin1(p * h as f32) / h as f32).sum::<f32>() * 0.65,
            4 => sin1(p) * 0.5 + sin1(p * 4.0) * 0.45 * (1.0 - p) + sin1(p * 9.0) * 0.25 * (1.0 - p),
            5 => sin1(p) * 0.6 + sin1(p * 7.0) * 0.3 + sin1(p * 11.0) * 0.2,
            6 => sin1(p + sin1(p * 2.0) * 0.25),
            _ => sin1(p * 1.0 + sin1(p * 5.0) * 0.4) * 0.9,
        }
    };
    let x = shape.clamp(0.0, 1.0) * 6.999;
    let n = x as usize;
    mix(one(n), one(n + 1), x - n as f32)
}

pub fn all() -> Vec<Def> {
    vec![
        def("vco", "OSCILLATOR", Source, "The bread and butter: four waves at once. Patch a keyboard or sequencer into PITCH. FM bends the pitch with another sound, SYNC restarts the wave for tearing tones.", &[
            freq("TUNE", 32.7, 2093.0, 261.63).big(), knob("FINE", -50.0, 50.0, 0.0).unit("ct"), amt("WIDTH", 0.5), amt("FM", 0.0),
            inp("PITCH"), inp("FM"), inp("WIDTH"), inp("SYNC"), out("SINE"), out("TRI"), out("SAW"), out("PULSE"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let (mut ph, mut e) = (Phase(0.0), Edge::default());
            Box::new(move |io| {
                let base = (io.p[0] / crate::C4).log2() + io.p[1] / 1200.0;
                for s in 0..BLOCK {
                    let dt = (hz(base + io.i(0, s) + io.i(1, s) * io.p[3] * io.p[3]) * inv).min(0.45);
                    if e.rise(io.i(3, s)) { ph.0 = 0.0 }
                    ph.step(dt);
                    let w = (io.p[2] * 0.94 + 0.03 + io.i(2, s) * 0.1).clamp(0.03, 0.97);
                    io.o(0, s, ph.sin() * 5.0);
                    io.o(1, s, ph.tri() * 5.0);
                    io.o(2, s, ph.saw(dt) * 5.0);
                    io.o(3, s, ph.pulse(dt, w) * 5.0);
                }
            })
        }),
        def("twin", "TWIN OSC", Source, "Two oscillators in one: detune them for width or lock them for hard sync. RING multiplies them.", &[
            semi("TUNE", 24.0), semi("SECOND", 24.0), knob("DETUNE", -50.0, 50.0, 7.0).unit("ct"), amt("MIX", 0.5), sw("WAVE", &["SAW", "PULSE", "TRI"], 0), tog("SYNC", false),
            inp("PITCH"), inp("PITCH 2"), inp("FM"), out("MIX"), out("ONE"), out("TWO"), out("RING"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let (mut a, mut b) = (Phase(0.0), Phase(0.37));
            Box::new(move |io| {
                let wave = io.sw(4);
                for s in 0..BLOCK {
                    let base = io.i(0, s) + io.p[0] / 12.0 + io.i(2, s) * 0.2;
                    let da = (hz(base) * inv).min(0.45);
                    let db = (hz(base + (io.p[1] + io.p[2] / 100.0) / 12.0 + io.i(1, s)) * inv).min(0.45);
                    let wrap = a.step(da);
                    b.step(db);
                    if wrap && io.on(5) { b.0 = 0.0 }
                    let w = |p: Phase, d: f32| match wave { 0 => p.saw(d), 1 => p.pulse(d, 0.5), _ => p.tri() };
                    let (x, y) = (w(a, da), w(b, db));
                    io.o(0, s, mix(x, y, io.p[3]) * 5.0);
                    io.o(1, s, x * 5.0);
                    io.o(2, s, y * 5.0);
                    io.o(3, s, x * y * 5.0);
                }
            })
        }),
        def("morph", "MORPH WAVES", Source, "Slides through eight wave shapes. Move SHAPE slowly with an LFO and the sound never sits still.", &[
            WAVE, amt("SHAPE", 0.2).big(), semi("TUNE", 24.0), att("BY CV", 0.5), inp("PITCH"), inp("SHAPE"), inp("FM"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let (mut ph, mut one) = (Phase(0.0), [One(0.0); 2]);
            Box::new(move |io| {
                let shape = (io.p[0] + io.i(1, 0) * io.p[2] * 0.2).clamp(0.0, 1.0);
                for s in 0..BLOCK {
                    let f = hz(io.i(0, s) + io.p[1] / 12.0 + io.i(2, s) * 0.2);
                    ph.step((f * inv).min(0.45));
                    // (High notes are kept to shapes with few overtones.)
                    let shape = shape * (1.0 - ((f - 1200.0) / 5000.0).clamp(0.0, 0.8));
                    let l = table(shape, ph.0);
                    let r = table((shape + 0.06).min(1.0), ph.0);
                    let l = one[0].lp(l, 0.75) * 4.5;
                    let r = one[1].lp(r, 0.75) * 4.5;
                    io.o(0, s, l);
                    io.o(1, s, r);
                }
                draw(io, |p| table(shape, p) * 0.8);
            })
        }),
        def("swarm", "SWARM", Source, "Seven detuned saws in stereo: the huge sound of big rooms. SPREAD pulls them apart, BLEND brings them up.", &[
            semi("TUNE", 24.0), amt("SPREAD", 0.35).big(), amt("BLEND", 0.7), inp("PITCH"), inp("SPREAD"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let mut ph: [Phase; 7] = std::array::from_fn(|n| Phase((n as f32 * 0.381).part()));
            const OFF: [f32; 7] = [0.0, -0.11, 0.107, -0.062, 0.063, -0.019, 0.02];
            Box::new(move |io| {
                let spread = (io.p[1] + io.i(1, 0) * 0.1).clamp(0.0, 1.0);
                let spread = spread * spread * 0.9;
                for s in 0..BLOCK {
                    let f = hz(io.i(0, s) + io.p[0] / 12.0) * inv;
                    let (mut l, mut r) = (0.0, 0.0);
                    for n in 0..7 {
                        let dt = (f * (1.0 + OFF[n] * spread)).min(0.45);
                        ph[n].step(dt);
                        let v = ph[n].saw(dt) * if n == 0 { 1.0 } else { io.p[2] };
                        let pan = [0.5, 0.15, 0.85, 0.3, 0.7, 0.42, 0.58][n];
                        l += v * (1.0 - pan);
                        r += v * pan;
                    }
                    io.o(0, s, l * 2.6);
                    io.o(1, s, r * 2.6);
                }
            })
        }),
        def("fm2", "FM PAIR", Source, "One sine bends another. Whole-number RATIOs are musical, odd ones are bells and metal. Put an envelope into INDEX.", &[
            semi("TUNE", 24.0), knob("RATIO", 0.25, 12.0, 2.0).big(), knob("INDEX", 0.0, 8.0, 1.0), amt("FEEDBACK", 0.0), tog("WHOLE", true), inp("PITCH"), inp("INDEX"), inp("RATIO"), out("OUT"), out("MOD"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let (mut c, mut m, mut last) = (Phase(0.0), Phase(0.0), 0.0f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let f = hz(io.i(0, s) + io.p[0] / 12.0) * inv;
                    let mut ratio = io.p[1] + io.i(2, s);
                    if io.on(4) { ratio = if ratio < 0.75 { 0.5 } else { ratio.near() } }
                    m.step((f * ratio.max(0.0)).min(0.49));
                    c.step(f.min(0.49));
                    let v = sin1(m.0 + last * io.p[3] * 0.25);
                    last = v;
                    let index = (io.p[2] + io.i(1, s) * 0.8).max(0.0);
                    io.o(0, s, sin1(c.0 + v * index * 0.16) * 5.0);
                    io.o(1, s, v * 5.0);
                }
            })
        }),
        def("fm4", "FM QUAD", Source, "Four sines in six wirings with an envelope inside: electric pianos, basses, bells. GATE plays it.", &[
            sw("WIRING", &["STACK", "PAIRS", "Y", "FAN", "TRIO", "ORGAN"], 1), knob("RATIO 2", 0.5, 14.0, 1.0), knob("RATIO 3", 0.5, 14.0, 14.0), knob("RATIO 4", 0.5, 14.0, 1.0), amt("BRIGHT", 0.45).big(), secs("DECAY", 0.05, 8.0, 1.4), amt("SUSTAIN", 0.2),
            inp("PITCH"), inp("GATE"), inp("BRIGHT"), out("OUT"),
        ], |mk| {
            let (inv, sr) = (1.0 / mk.sr, mk.sr);
            let mut ph = [Phase(0.0); 4];
            let (mut env, mut bright, mut e, mut fb) = (Adsr::default(), Adsr::default(), Edge::default(), 0.0f32);
            Box::new(move |io| {
                let ratios = [1.0, (io.p[1] * 2.0).near() * 0.5, (io.p[2] * 2.0).near() * 0.5, (io.p[3] * 2.0).near() * 0.5 + 0.003];
                let (a, d, r) = (glide(0.002, sr), glide(io.p[5], sr), glide(0.12, sr));
                let d2 = glide(io.p[5] * 0.45, sr);
                for s in 0..BLOCK {
                    let rise = e.rise(io.i(1, s));
                    let gate = e.high() || !io.has(1);
                    let v = env.run(gate, rise, a, d, io.p[6].max(if io.has(1) { 0.0 } else { 1.0 }), r);
                    let b = bright.run(gate, rise, a, d2, 0.25, r) * (io.p[4] + io.i(2, s) * 0.12).clamp(0.0, 1.4) * 0.45;
                    let f = hz(io.i(0, s)) * inv;
                    for (p, k) in ph.iter_mut().zip(ratios) { p.step((f * k).min(0.49)); }
                    let o4 = sin1(ph[3].0 + fb * 0.05);
                    fb = o4;
                    let y = match io.sw(0) {
                        0 => sin1(ph[0].0 + b * sin1(ph[1].0 + b * sin1(ph[2].0 + b * o4))),
                        1 => (sin1(ph[0].0 + b * o4) + sin1(ph[1].0 + b * 0.6 * sin1(ph[2].0))) * 0.6,
                        2 => sin1(ph[0].0 + b * (sin1(ph[1].0) + sin1(ph[2].0 + b * o4)) * 0.7),
                        3 => (sin1(ph[0].0 + b * o4) + sin1(ph[1].0 + b * o4) + sin1(ph[2].0 + b * o4)) * 0.45,
                        4 => (sin1(ph[0].0) + sin1(ph[1].0) + sin1(ph[2].0 + b * o4)) * 0.45,
                        _ => (sin1(ph[0].0) + sin1(ph[1].0) + sin1(ph[2].0) + o4) * 0.32,
                    };
                    io.o(0, s, y * v * 5.0);
                }
            })
        }),
        def("harm", "HARMONICS", Source, "Eight sliders, eight overtones: draw a sound from pure tones.", &[
            BARS,
            Ctl::Slider { name: "1", min: 0.0, max: 1.0, def: 1.0, unit: "%" }, Ctl::Slider { name: "2", min: 0.0, max: 1.0, def: 0.5, unit: "%" }, Ctl::Slider { name: "3", min: 0.0, max: 1.0, def: 0.33, unit: "%" }, Ctl::Slider { name: "4", min: 0.0, max: 1.0, def: 0.0, unit: "%" },
            Ctl::Slider { name: "5", min: 0.0, max: 1.0, def: 0.2, unit: "%" }, Ctl::Slider { name: "6", min: 0.0, max: 1.0, def: 0.0, unit: "%" }, Ctl::Slider { name: "7", min: 0.0, max: 1.0, def: 0.0, unit: "%" }, Ctl::Slider { name: "8", min: 0.0, max: 1.0, def: 0.1, unit: "%" },
            inp("PITCH"), inp("TILT"), out("OUT"), out("ODD"), out("EVEN"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let mut ph = [Phase(0.0); 8];
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let f = hz(io.i(0, s)) * inv;
                    let tilt = io.i(1, s) * 0.2;
                    let mut sum = [0.0f32; 2];
                    for n in 0..8 {
                        let step = f * (n + 1) as f32;
                        ph[n].step(step.min(0.49));
                        if step < 0.45 {
                            sum[n & 1] += ph[n].sin() * io.p[n] * (1.0 + tilt * (n as f32 - 3.5) * 0.3).max(0.0);
                        }
                    }
                    io.o(0, s, (sum[0] + sum[1]) * 2.6);
                    io.o(1, s, sum[0] * 3.0);
                    io.o(2, s, sum[1] * 3.0);
                }
                for n in 0..crate::SCREEN { io.screen[n] = io.p[n / 16]; }
            })
        }),
        def("drawbar", "TONEWHEEL", Source, "Six drawbars of a wheel organ with key click and a scanner that shakes the pitch. Sounds while GATE is up, or always with nothing in it.", &[
            Ctl::Slider { name: "16", min: 0.0, max: 1.0, def: 0.8, unit: "%" }, Ctl::Slider { name: "5 1/3", min: 0.0, max: 1.0, def: 0.6, unit: "%" }, Ctl::Slider { name: "8", min: 0.0, max: 1.0, def: 0.8, unit: "%" },
            Ctl::Slider { name: "4", min: 0.0, max: 1.0, def: 0.2, unit: "%" }, Ctl::Slider { name: "2 2/3", min: 0.0, max: 1.0, def: 0.0, unit: "%" }, Ctl::Slider { name: "2", min: 0.0, max: 1.0, def: 0.3, unit: "%" },
            amt("SHAKE", 0.3), amt("CLICK", 0.3), inp("PITCH"), inp("GATE"), out("OUT"),
        ], |mk| {
            let (inv, sr) = (1.0 / mk.sr, mk.sr);
            let (mut ph, mut lfo, mut env, mut e, mut click, mut noise) = ([Phase(0.0); 6], Phase(0.0), One(0.0), Edge::default(), 0.0f32, Noise::new(mk.seed));
            const R: [f32; 6] = [0.5, 1.4983, 1.0, 2.0, 2.9966, 4.0];
            Box::new(move |io| {
                let k = glide(0.004, sr);
                for s in 0..BLOCK {
                    lfo.step(6.8 * inv);
                    if e.rise(io.i(1, s)) { click = 1.0 }
                    click *= 0.997;
                    let v = env.lp(if e.high() || !io.has(1) { 1.0 } else { 0.0 }, k);
                    let f = hz(io.i(0, s) + lfo.sin() * io.p[6] * 0.012) * inv;
                    let mut sum = 0.0;
                    for n in 0..6 { ph[n].step((f * R[n]).min(0.49)); sum += ph[n].sin() * io.p[n]; }
                    io.o(0, s, (sum * 1.7 + noise.next() * click * io.p[7] * 2.0) * v);
                }
            })
        }),
        def("noise", "NOISE", Source, "Five colours of hiss: the start of wind, waves, snares and hats.", &[
            led("WHITE", Tint::White), amt("CRACKLE", 0.3), out("WHITE"), out("PINK"), out("BROWN"), out("BLUE"), out("CRACKLE"),
        ], |mk| {
            let (mut n, mut b, mut brown, mut last, mut pop) = (Noise::new(mk.seed), [One(0.0); 3], One(0.0), 0.0f32, 0.0f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let w = n.next();
                    let pink = b[0].lp(w, 0.3) * 0.5 + b[1].lp(w, 0.05) * 1.2 + b[2].lp(w, 0.006) * 3.0;
                    let blue = w - last;
                    last = w;
                    if n.unit() < io.p[0] * io.p[0] * 0.004 { pop = n.next() * 6.0 }
                    pop *= 0.86;
                    io.o(0, s, w * 5.0);
                    io.o(1, s, pink * 5.0);
                    io.o(2, s, brown.lp(w, 0.004) * 45.0);
                    io.o(3, s, blue * 3.0);
                    io.o(4, s, pop);
                }
                io.led(0, 0.5);
            })
        }),
        def("string", "STRING", Source, "A plucked string worked out from physics. PLUCK it with a gate; put any sound into BOW to make the string ring with it.", &[
            semi("TUNE", 24.0), amt("BRIGHT", 0.6), secs("RING", 0.2, 12.0, 4.0).big(), amt("WHERE", 0.2), amt("STIFF", 0.05), inp("PITCH"), inp("PLUCK"), inp("BOW"), inp("BRIGHT"), out("OUT"),
        ], |mk| {
            let sr = mk.sr;
            let (mut line, mut comb, mut lp, mut ap, mut dc) = (Line::seconds(0.06, sr), Line::seconds(0.06, sr), One(0.0), One(0.0), Dc::default());
            let (mut n, mut e, mut burst, mut frames) = (Noise::new(mk.seed), Edge::default(), 0.0f32, 100.0f32);
            let mut soft_n = One(0.0);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let period = sr / hz(io.i(0, s) + io.p[0] / 12.0).max(24.0);
                    if e.rise(io.i(1, s)) { burst = 1.0; frames = period }
                    let bright = (io.p[1] + io.i(3, s) * 0.1).clamp(0.0, 1.0);
                    let k = 0.12 + 0.86 * bright;
                    let mut x = io.i(2, s) * 0.06;
                    if frames > 0.0 { frames -= 1.0; x += soft_n.lp(n.next(), 0.15 + bright * 0.8) * burst * 6.0 }
                    // (The filters in the loop delay it a little: taken off so it stays in tune.)
                    let back = period - (1.0 - k) / k - 1.0 - io.p[4] * 0.9;
                    let y = line.read(back.max(1.0));
                    let y = lp.lp(y, k);
                    let stiff = io.p[4] * 0.45;
                    let v = y - stiff * ap.0;
                    let y = ap.0 + stiff * v;
                    ap.0 = v;
                    let keep = (-6.9 * period / sr / io.p[2]).fade();
                    comb.push(x);
                    let x = x - comb.read(period * (0.02 + io.p[3] * 0.48)) * 0.8;
                    line.push(soft((x + y * keep) * 0.12) / 0.12);
                    io.o(0, s, dc.run(y) * 1.2);
                }
            })
        }),
        def("mallet", "MALLET", Source, "Struck wood, metal and glass. MATERIAL goes from marimba over bell to glass; STRIKE it with a gate or feed it any sound.", &[
            semi("TUNE", 24.0), amt("MATERIAL", 0.15).big(), secs("RING", 0.05, 8.0, 1.2), amt("HARD", 0.5), inp("PITCH"), inp("STRIKE"), inp("SOUND"), inp("MATERIAL"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let sr = mk.sr;
            let (mut bank, mut e, mut n, mut hit, mut one) = ([Svf::default(); 6], Edge::default(), Noise::new(mk.seed), 0.0f32, One(0.0));
            const WOOD: [f32; 6] = [1.0, 3.93, 9.2, 14.1, 18.0, 21.0];
            const BELL: [f32; 6] = [1.0, 2.0, 2.41, 3.02, 4.23, 5.43];
            const GLASS: [f32; 6] = [1.0, 2.32, 4.25, 6.63, 9.38, 12.2];
            Box::new(move |io| {
                let m = (io.p[1] + io.i(3, 0) * 0.1).clamp(0.0, 1.0) * 2.0;
                let f = hz(io.i(0, BLOCK - 1) + io.p[0] / 12.0);
                let mut g = [(0.0, 0.0, 0.0); 6];
                for n in 0..6 {
                    let r = if m < 1.0 { mix(WOOD[n], BELL[n], m) } else { mix(BELL[n], GLASS[n], m - 1.0) };
                    let fr = f * r;
                    let ring = io.p[2] / (1.0 + n as f32 * (0.9 - m * 0.3));
                    let level = if fr > sr * 0.4 { 0.0 } else { 1.0 / (1.0 + n as f32 * (1.4 - m * 0.4)) };
                    g[n] = (svf_g(fr, sr), (2.2 / (fr * ring)).min(1.5), level);
                }
                for s in 0..BLOCK {
                    if e.rise(io.i(1, s)) { hit = 1.0 }
                    hit *= 0.992 - io.p[3] * 0.01;
                    let x = one.lp(n.next() * 0.6 + 0.7, 0.05 + io.p[3] * io.p[3] * 0.8) * hit * 4.0 + io.i(2, s) * 0.15;
                    let (mut l, mut r) = (0.0, 0.0);
                    for n in 0..6 {
                        let y = bank[n].run(x, g[n].0, g[n].1).bp * g[n].2;
                        if n % 2 == 0 { l += y; r += y * 0.6 } else { r += y; l += y * 0.6 }
                    }
                    io.o(0, s, soft(l * 0.16) * 6.0);
                    io.o(1, s, soft(r * 0.16) * 6.0);
                }
            })
        }),
        def("vowel", "VOICE BOX", Source, "A throat and a mouth: AH, EH, EE, OH, OO. Sweep VOWEL and it nearly speaks.", &[
            semi("TUNE", 24.0), amt("VOWEL", 0.1).big(), att("SIZE", 0.0), amt("BREATH", 0.1), amt("VIBRATO", 0.3), inp("PITCH"), inp("VOWEL"), out("OUT"),
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            let (mut ph, mut vib, mut f, mut n, mut tilt) = (Phase(0.0), Phase(0.0), [Svf::default(); 4], Noise::new(mk.seed), One(0.0));
            const V: [[f32; 4]; 5] = [[730.0, 1090.0, 2440.0, 3400.0], [530.0, 1840.0, 2480.0, 3500.0], [270.0, 2290.0, 3010.0, 3600.0], [450.0, 800.0, 2830.0, 3400.0], [300.0, 870.0, 2240.0, 3300.0]];
            Box::new(move |io| {
                let v = (io.p[1] + io.i(1, 0) * 0.2).clamp(0.0, 1.0) * 3.999;
                let (n0, t) = (v as usize, v.part());
                let size = (-io.p[2] * 0.4).two();
                let g: [f32; 4] = std::array::from_fn(|k| svf_g(mix(V[n0][k], V[n0 + 1][k], t) * size, sr));
                for s in 0..BLOCK {
                    vib.step(5.4 * inv);
                    let dt = hz(io.i(0, s) + io.p[0] / 12.0 + vib.sin() * io.p[4] * 0.02) * inv;
                    ph.step(dt.min(0.4));
                    let x = tilt.lp(ph.saw(dt.min(0.4)), 0.35) * (1.0 - io.p[3] * 0.7) + n.next() * io.p[3] * 0.5;
                    let y = f[0].run(x, g[0], 0.12).bp * 0.16 + f[1].run(x, g[1], 0.09).bp * 0.09 + f[2].run(x, g[2], 0.07).bp * 0.05 + f[3].run(x, g[3], 0.07).bp * 0.03;
                    io.o(0, s, soft(y * 1.4) * 5.5);
                }
            })
        }),
        def("bend", "PHASE BEND", Source, "Bends a sine until it is a saw, a pulse or a whistle: the glassy sound of eighties digital synths.", &[
            WAVE, amt("BEND", 0.4).big(), sw("KIND", &["SAW", "PULSE", "PEAK"], 0), semi("TUNE", 24.0), inp("PITCH"), inp("BEND"), out("OUT"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let mut ph = Phase(0.0);
            fn wave(kind: usize, p: f32, b: f32) -> f32 {
                match kind {
                    0 => { let k = 0.5 - b * 0.46; let q = if p < k { p * 0.5 / k } else { 0.5 + (p - k) * 0.5 / (1.0 - k) }; -sin1(q + 0.25) }
                    1 => { let k = 1.0 - b * 0.9; let q = (p * 2.0).part(); let q = (q / k).min(1.0) * 0.5 + if p >= 0.5 { 0.5 } else { 0.0 }; -sin1(q + 0.25) }
                    _ => { let w = 1.0 - p; (1.0 - w) * 0.0 + w * sin1(p * (1.0 + b * 14.0)) * 1.1 - 0.0 }
                }
            }
            Box::new(move |io| {
                let b = (io.p[0] + io.i(1, 0) * 0.12).clamp(0.0, 1.0);
                let kind = io.sw(1);
                for s in 0..BLOCK {
                    let f = hz(io.i(0, s) + io.p[2] / 12.0);
                    ph.step((f * inv).min(0.45));
                    let b = b * (1.0 - ((f - 900.0) / 4000.0).clamp(0.0, 0.85));
                    io.o(0, s, wave(kind, ph.0, b) * 5.0);
                }
                draw(io, |p| wave(kind, p, b) * 0.8);
            })
        }),
        def("coast", "FOLD OSC", Source, "An oscillator that bends itself and folds its own wave: from a flute to a snarl with one knob.", &[
            freq("TUNE", 32.7, 1046.0, 130.8), knob("RATIO", 0.25, 8.0, 1.5), amt("BEND", 0.2), amt("FOLD", 0.3).big(), amt("LEAN", 0.2), inp("PITCH"), inp("BEND"), inp("FOLD"), out("FINAL"), out("SINE"), out("SECOND"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let (mut a, mut b, mut dc, mut sm) = (Phase(0.0), Phase(0.0), Dc::default(), One(0.0));
            Box::new(move |io| {
                let base = (io.p[0] / crate::C4).log2();
                for s in 0..BLOCK {
                    let f = base + io.i(0, s);
                    b.step((hz(f) * io.p[1] * inv).min(0.45));
                    let m = b.sin();
                    let bend = (io.p[2] + io.i(1, s) * 0.12).clamp(0.0, 1.2);
                    a.step((hz(f + m * bend * bend * 2.0) * inv).min(0.45));
                    let sine = a.sin();
                    let drive = 0.25 + (io.p[3] + io.i(2, s) * 0.12).clamp(0.0, 1.2) * 1.6;
                    let y = sin1(sine * drive + io.p[4] * 0.25);
                    io.o(0, s, dc.run(sm.lp(y, 0.6)) * 5.0);
                    io.o(1, s, sine * 5.0);
                    io.o(2, s, m * 5.0);
                }
            })
        }),
        def("sub", "UNDERTONES", Source, "One tone and two more an exact number of times lower: deep chords from below.", &[
            semi("TUNE", 24.0), knob("DOWN 1", 1.0, 16.0, 2.0), knob("DOWN 2", 1.0, 16.0, 3.0), amt("LEVEL 1", 0.7), amt("LEVEL 2", 0.5), inp("PITCH"), inp("DOWN 1"), inp("DOWN 2"), out("ALL"), out("TOP"), out("SUBS"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let mut p = [Phase(0.0); 3];
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let f = hz(io.i(0, s) + io.p[0] / 12.0) * inv;
                    let d = [1.0, (io.p[1] + io.i(1, s)).near().clamp(1.0, 24.0), (io.p[2] + io.i(2, s)).near().clamp(1.0, 24.0)];
                    let mut v = [0.0; 3];
                    for n in 0..3 { let dt = (f / d[n]).min(0.45); p[n].step(dt); v[n] = p[n].saw(dt) }
                    let subs = v[1] * io.p[3] + v[2] * io.p[4];
                    io.o(0, s, (v[0] * 0.8 + subs) * 2.8);
                    io.o(1, s, v[0] * 5.0);
                    io.o(2, s, subs * 3.5);
                }
            })
        }),
        def("pocket", "8-BIT", Source, "A pocket game's sound chip: stepped pulses, a stair triangle and digital noise.", &[
            sw("DUTY", &["1/8", "1/4", "1/2"], 1), semi("TUNE", 24.0), sw("ARP", &["OFF", "OCTAVE", "MAJOR", "MINOR"], 0), freq("SPEED", 4.0, 60.0, 24.0), inp("PITCH"), out("PULSE"), out("STAIRS"), out("NOISE"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let (mut p, mut q, mut a, mut n, mut held, mut np) = (Phase(0.0), Phase(0.0), Phase(0.0), Noise::new(mk.seed), 1.0f32, Phase(0.0));
            let mut step = 0usize;
            Box::new(move |io| {
                let jump: [f32; 3] = [[0.0; 3], [0.0, 12.0, 0.0], [0.0, 4.0, 7.0], [0.0, 3.0, 7.0]][io.sw(2)];
                let width = [0.125, 0.25, 0.5][io.sw(0)];
                for s in 0..BLOCK {
                    if a.step(io.p[3] * inv) { step = (step + 1) % 3 }
                    let f = hz(io.i(0, s) + (io.p[1] + jump[step]) / 12.0) * inv;
                    p.step(f.min(0.45));
                    q.step((f * 0.5).min(0.45));
                    if np.step((f * 8.0).min(0.9)) { held = n.next().signum() }
                    io.o(0, s, p.pulse(f.min(0.45), width) * 4.5);
                    io.o(1, s, (q.tri() * 7.5).near() / 7.5 * 5.0);
                    io.o(2, s, held * 4.0);
                }
            })
        }),
        def("chord", "CHORD", Source, "Whole chords from one pitch. Turn SHAPE through majors, minors, sevenths and stranger things.", &[
            sw("SHAPE", &["MAJOR", "MINOR", "SUS 4", "SUS 2", "MAJ 7", "MIN 7", "DOM 7", "MIN 9", "DIM", "FIFTHS", "OCTAVES"], 5), sw("TURN", &["ROOT", "FIRST", "SECOND"], 0), semi("TUNE", 24.0), amt("WAVE", 0.5), amt("WIDE", 0.3), inp("PITCH"), inp("SHAPE"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let mut ph: [Phase; 8] = std::array::from_fn(|n| Phase(n as f32 * 0.137));
            const C: [[f32; 4]; 11] = [[0.0, 4.0, 7.0, 12.0], [0.0, 3.0, 7.0, 12.0], [0.0, 5.0, 7.0, 12.0], [0.0, 2.0, 7.0, 12.0], [0.0, 4.0, 7.0, 11.0], [0.0, 3.0, 7.0, 10.0], [0.0, 4.0, 7.0, 10.0], [0.0, 3.0, 10.0, 14.0], [0.0, 3.0, 6.0, 9.0], [0.0, 7.0, 14.0, 21.0], [0.0, 12.0, 24.0, -12.0]];
            let mut at = [0.0f32; 4];
            let k = glide(0.008, mk.sr);
            Box::new(move |io| {
                let shape = (io.sw(0) as f32 + io.i(1, 0) * 1.4).near().clamp(0.0, 10.0) as usize;
                let turn = io.sw(1);
                for s in 0..BLOCK {
                    let base = io.i(0, s) + io.p[2] / 12.0;
                    let (mut l, mut r) = (0.0, 0.0);
                    for n in 0..4 {
                        let goal = C[shape][n] + if n < turn { 12.0 } else { 0.0 };
                        at[n] += (goal - at[n]) * k;
                        for side in 0..2 {
                            let dt = (hz(base + at[n] / 12.0) * inv * (1.0 + (side as f32 - 0.5) * io.p[4] * 0.008)).min(0.45);
                            let p = &mut ph[n * 2 + side];
                            p.step(dt);
                            let w = io.p[3];
                            let v = if w < 0.5 { mix(p.sin(), p.tri() * 1.1, w * 2.0) } else { mix(p.tri() * 1.1, p.saw(dt), w * 2.0 - 1.0) };
                            if side == 0 { l += v } else { r += v }
                        }
                    }
                    io.o(0, s, l * 1.9);
                    io.o(1, s, r * 1.9);
                }
            })
        }),
        def("drone", "DRONE", Source, "Six slow voices beating against each other. Set a root, turn it up, close your eyes.", &[
            freq("ROOT", 27.5, 440.0, 55.0).big(), amt("SPREAD", 0.25), amt("BRIGHT", 0.4), amt("DRIFT", 0.4), sw("CHORD", &["UNISON", "FIFTH", "MINOR", "MAJOR", "SUS"], 1), inp("PITCH"), inp("BRIGHT"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            let mut ph: [Phase; 6] = std::array::from_fn(|n| Phase(n as f32 * 0.171));
            let (mut lfo, mut f) = ([Phase(0.0), Phase(0.3), Phase(0.6)], [Svf::default(); 2]);
            const C: [[f32; 3]; 5] = [[0.0; 3], [0.0, 7.0, 12.0], [0.0, 3.0, 7.0], [0.0, 4.0, 7.0], [0.0, 5.0, 7.0]];
            Box::new(move |io| {
                let base = (io.p[0] / crate::C4).log2() + io.i(0, 0);
                for (n, l) in lfo.iter_mut().enumerate() { l.step((0.05 + n as f32 * 0.023) * BLOCK as f32 * inv); }
                let g = svf_g(120.0 * ((io.p[2] + io.i(1, 0) * 0.1 + lfo[0].sin() * io.p[3] * 0.12).clamp(0.0, 1.0) * 6.5).two(), sr);
                let chord = C[io.sw(4)];
                for s in 0..BLOCK {
                    let mut v = [0.0f32; 2];
                    for n in 0..6 {
                        let off = (n as f32 - 2.5) * io.p[1] * 0.006 + lfo[n % 3].sin() * io.p[3] * 0.004;
                        let dt = (hz(base + chord[n % 3] / 12.0 + off - if n == 5 { 1.0 } else { 0.0 }) * inv).min(0.45);
                        ph[n].step(dt);
                        v[n & 1] += ph[n].saw(dt);
                    }
                    for c in 0..2 { let y = f[c].run(v[c], g, 0.9).lp; io.o(c, s, soft(y * 0.5) * 5.0) }
                }
            })
        }),
        def("bytes", "BYTE CODE", Source, "Music from arithmetic: eight tiny formulas count upward and out comes a groove. RATE sets how fast they count.", &[
            sw("FORMULA", &["A", "B", "C", "D", "E", "F", "G", "H"], 0), freq("RATE", 1000.0, 22000.0, 8000.0), knob("X", 1.0, 16.0, 5.0), knob("Y", 1.0, 16.0, 7.0), tog("SMOOTH", true), inp("RESET"), inp("RATE"), inp("X"), out("OUT"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let (mut e, mut dc, mut lp) = (Edge::default(), Dc::default(), One(0.0));
            Box::new(move |io| {
                let x = (io.p[2] + io.i(2, 0)).near().max(1.0) as u32;
                let y = io.p[3].near().max(1.0) as u32;
                for s in 0..BLOCK {
                    if e.rise(io.i(0, s)) { io.mem[0] = 0.0 }
                    io.mem[0] = (io.mem[0] + (io.p[1] * io.i(1, s).clamp(-5.0, 5.0).two() * inv) as f64) % 16_777_216.0;
                    let t = io.mem[0] as u32;
                    let v = match io.sw(0) {
                        0 => t.wrapping_mul((t >> 9 | t >> 13) & (x * 5)) >> 1,
                        1 => (t.wrapping_mul(x) & t >> 7) | (t.wrapping_mul(y) & t >> 10),
                        2 => t.wrapping_mul((t >> 11 & t >> 8) % (x + 3) + 1),
                        3 => (t ^ t >> 8).wrapping_mul(x) & (t >> y),
                        4 => t.wrapping_mul([2, 3, 4, 3][(t >> 13 & 3) as usize]) | t >> x,
                        5 => (t >> 6 | t.wrapping_mul(x) | t >> (y + 4)).wrapping_mul(10) & 127,
                        6 => t.wrapping_mul(x * (t >> 12 & 3) + y) & (t >> 5 | 63),
                        _ => (t % (x * 16 + 31) + t % (y * 16 + 77)) ^ t >> 9,
                    } & 255;
                    let v = v as f32 / 127.5 - 1.0;
                    let v = lp.lp(v, if io.on(4) { 0.3 } else { 1.0 });
                    io.o(0, s, dc.run(v) * 4.0);
                }
            })
        }),
        def("pulsar", "PULSAR", Source, "Trains of tiny sound bursts: slow it is a ticking, fast it is a tone with a voice of its own.", &[
            freq("RATE", 0.5, 1000.0, 110.0), freq("PITCH", 80.0, 8000.0, 700.0).big(), amt("LENGTH", 0.6), amt("CHANCE", 1.0), inp("RATE"), inp("PITCH"), inp("CHANCE"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            let (mut t, mut p, mut n, mut on, mut side) = (Phase(0.0), Phase(0.0), Noise::new(mk.seed), true, 0.5f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let rate = (io.p[0] * io.i(0, s).clamp(-7.0, 7.0).two()).min(4000.0);
                    if t.step(rate * inv) { p.0 = 0.0; on = n.unit() <= io.p[3] + io.i(2, s) * 0.1; side = n.unit() }
                    p.step((io.p[1] * io.i(1, s).clamp(-7.0, 7.0).two() * inv).min(0.45));
                    let len = 0.05 + io.p[2] * 0.95;
                    let w = if t.0 < len && on { sin1(t.0 / len * 0.5) } else { 0.0 };
                    let v = p.sin() * w * w * 5.0;
                    io.o(0, s, v * (1.2 - side * 0.8));
                    io.o(1, s, v * (0.4 + side * 0.8));
                }
            })
        }),
        def("feral", "FERAL", Source, "Two oscillators that bend each other until nobody is in charge. WILD goes from a tone to a storm.", &[
            freq("ONE", 20.0, 2000.0, 110.0), freq("TWO", 20.0, 2000.0, 173.0), amt("WILD", 0.35).big(), amt("TONE", 0.6), inp("PITCH"), inp("WILD"), out("ONE"), out("TWO"), out("BOTH"),
        ], |mk| {
            let (sr, inv) = (mk.sr, 1.0 / mk.sr);
            let (mut a, mut b, mut x, mut y, mut lp) = (Phase(0.0), Phase(0.0), 0.0f32, 0.0f32, [One(0.0); 2]);
            Box::new(move |io| {
                let k = pole(300.0 * (io.p[3] * 6.0).two(), sr);
                for s in 0..BLOCK {
                    let w = (io.p[2] + io.i(1, s) * 0.1).clamp(0.0, 1.0);
                    let w = w * w * 6.0;
                    let up = io.i(0, s).clamp(-6.0, 6.0).two();
                    a.step((io.p[0] * up * (y * w).two() * inv).min(0.4));
                    b.step((io.p[1] * up * (x * w).two() * inv).min(0.4));
                    x = lp[0].lp(a.sin(), k);
                    y = lp[1].lp(b.sin(), k);
                    io.o(0, s, x * 5.0);
                    io.o(1, s, y * 5.0);
                    io.o(2, s, soft(x + y) * 5.0);
                }
            })
        }),
        def("grainosc", "CLOUD OSC", Source, "A cloud of small tones around your note: thick with voices, or a drizzle of single drops.", &[
            semi("TUNE", 24.0), amt("DENSITY", 0.6), amt("SCATTER", 0.15).big(), secs("SIZE", 0.01, 0.6, 0.12), sw("SNAP", &["FREE", "OCTAVES", "FIFTHS", "PENTA"], 1), inp("PITCH"), inp("SCATTER"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let inv = 1.0 / mk.sr;
            #[derive(Clone, Copy, Default)]
            struct Grain { p: Phase, f: f32, t: f32, step: f32, pan: f32 }
            let (mut g, mut n, mut wait) = ([Grain { t: 1.0, ..Default::default() }; 16], Noise::new(mk.seed), 0.0f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    wait -= inv;
                    if wait <= 0.0 {
                        wait = io.p[3] / (1.0 + io.p[1] * 10.0) * (0.6 + 0.8 * n.unit());
                        let far = n.next() * (io.p[2] + io.i(1, s) * 0.1).clamp(0.0, 1.0) * 24.0;
                        let far = match io.sw(4) { 1 => (far / 12.0).near() * 12.0, 2 => [0.0, 7.0, 12.0, -5.0, -12.0, 19.0][(far.abs() as usize) % 6], 3 => quantize(far / 12.0, 4, 0.0) * 12.0, _ => far };
                        let f = hz(io.i(0, s) + (io.p[0] + far) / 12.0) * inv;
                        let (step, pan) = (inv / (io.p[3] * (0.7 + 0.6 * n.unit())), n.unit());
                        if let Some(free) = g.iter_mut().find(|g| g.t >= 1.0) { *free = Grain { p: Phase(0.0), f: f.min(0.45), t: 0.0, step, pan } }
                    }
                    let (mut l, mut r) = (0.0, 0.0);
                    for g in g.iter_mut().filter(|g| g.t < 1.0) {
                        g.p.step(g.f);
                        g.t += g.step;
                        let w = 1.0 - (g.t * 2.0 - 1.0) * (g.t * 2.0 - 1.0);
                        let v = (g.p.sin() + sin1(g.p.0 * 2.0) * 0.3) * w.max(0.0);
                        l += v * (1.0 - g.pan);
                        r += v * g.pan;
                    }
                    io.o(0, s, soft(l * 0.5) * 5.5);
                    io.o(1, s, soft(r * 0.5) * 5.5);
                }
            })
        }),
    ]
}
