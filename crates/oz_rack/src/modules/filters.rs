//! Things that take parts of a sound away, or make them ring.

use super::kit::*;

const PITCHED: Ctl = inp("CUTOFF");

/// A cutoff knob moved by its CV input through its CV knob.
fn cut(io: &Io, knob: usize, cv: usize, by: usize, s: usize) -> f32 {
    io.p[knob] * (io.i(cv, s) * io.p[by]).clamp(-10.0, 10.0).two()
}

pub fn all() -> Vec<Def> {
    let mut list = vec![
        def("ladder", "LADDER", Filter, "Four fat poles in a row. Warm and heavy; past three quarters RESONANCE sings by itself.", &[
            freq("CUTOFF", 20.0, 16000.0, 900.0).big(), amt("RESONANCE", 0.25), amt("DRIVE", 0.2), att("CV", 0.6), inp("IN"), PITCHED, inp("KEY"), inp("RES"), out("LOW 24"), out("LOW 12"), out("BAND"),
        ], |mk| {
            let sr = mk.sr;
            let mut f = Ladder::default();
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let g = svf_g(cut(io, 0, 1, 3, s) * io.i(2, s).clamp(-6.0, 6.0).two(), sr);
                    let res = (io.p[1] + io.i(3, s) * 0.1).clamp(0.0, 1.0) * 1.12;
                    let t = f.run(io.i(0, s) * (0.7 + io.p[2] * 4.0), g, res);
                    let back = 1.0 / (0.7 + io.p[2] * 2.4);
                    io.o(0, s, t[3] * 1.5 * back);
                    io.o(1, s, t[1] * 1.3 * back);
                    io.o(2, s, (t[1] - t[3]) * 2.0 * back);
                }
            })
        }),
        def("svf", "MULTIFILTER", Filter, "Low, band, high and notch, all at once. Clean, quick and always useful.", &[
            freq("CUTOFF", 20.0, 18000.0, 1200.0).big(), amt("RESONANCE", 0.2), att("CV", 0.6), inp("IN"), PITCHED, inp("KEY"), inp("RES"), out("LOW"), out("BAND"), out("HIGH"), out("NOTCH"),
        ], |mk| {
            let sr = mk.sr;
            let mut f = Svf::default();
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let g = svf_g(cut(io, 0, 1, 2, s) * io.i(2, s).clamp(-6.0, 6.0).two(), sr);
                    let r = (io.p[1] + io.i(3, s) * 0.1).clamp(0.0, 1.0);
                    let b = f.run(io.i(0, s) * (1.0 - r * 0.4), g, 2.0 - r * 1.96);
                    io.o(0, s, b.lp);
                    io.o(1, s, b.bp);
                    io.o(2, s, b.hp);
                    io.o(3, s, b.lp + b.hp);
                }
            })
        }),
        def("acid", "ACID FILTER", Filter, "The squelch. An envelope lives inside: a gate opens it, ACCENT opens it further.", &[
            freq("CUTOFF", 40.0, 6000.0, 320.0).big(), amt("RESONANCE", 0.7), amt("ENVELOPE", 0.6), secs("DECAY", 0.05, 2.5, 0.35), amt("ACCENT", 0.5), inp("IN"), PITCHED, inp("GATE"), inp("ACCENT"), out("OUT"), out("ENV"),
        ], |mk| {
            let sr = mk.sr;
            let (mut f, mut e, mut env, mut acc, mut hp) = (Ladder::default(), Edge::default(), 0.0f32, 0.0f32, One(0.0));
            Box::new(move |io| {
                let d = (-1.0 / (io.p[3] * sr * 0.5)).fade();
                for s in 0..BLOCK {
                    if e.rise(io.i(2, s)) { env = 1.0; if io.i(3, s) > 1.0 { acc = io.p[4] } }
                    env *= d;
                    acc *= 0.99985;
                    let open = env * io.p[2] * 4.5 + acc * 1.6 * env + io.i(1, s) * 0.6;
                    let g = svf_g(io.p[0] * open.clamp(-8.0, 9.0).two(), sr);
                    let t = f.run(io.i(0, s) * 1.4, g, 0.2 + io.p[1] * 0.92);
                    let y = hp.hp(t[2] * 0.7 + t[3], 0.006);
                    io.o(0, s, soft(y * (0.24 + acc * 0.25)) * 5.5);
                    io.o(1, s, env * 8.0);
                }
            })
        }),
        def("twinpeak", "TWIN PEAK", Filter, "Two filters side by side. SPREAD pulls them apart into vowels and phasing.", &[
            freq("CENTRE", 60.0, 8000.0, 700.0).big(), knob("SPREAD", 0.0, 4.0, 1.2).unit("oct"), amt("RESONANCE", 0.5), att("CV", 0.5), sw("KIND", &["LOW-LOW", "BAND-BAND", "LOW-HIGH"], 1), inp("IN"), PITCHED, inp("SPREAD"), out("BOTH"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let sr = mk.sr;
            let mut f = [Svf::default(); 2];
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let c = cut(io, 0, 1, 3, s);
                    let d = (io.p[1] + io.i(2, s) * 0.4).clamp(-4.0, 4.0) * 0.5;
                    let k = 2.0 - io.p[2] * 1.94;
                    let a = f[0].run(io.i(0, s), svf_g(c * (-d).two(), sr), k);
                    let b = f[1].run(io.i(0, s), svf_g(c * d.two(), sr), k);
                    let (l, r) = match io.sw(4) { 0 => (a.lp, b.lp), 1 => (a.bp * 1.2, b.bp * 1.2), _ => (a.lp, b.hp) };
                    io.o(0, s, (l + r) * 0.7);
                    io.o(1, s, l);
                    io.o(2, s, r);
                }
            })
        }),
        def("comb", "COMB", Filter, "Copies a sound onto itself a moment later: hollow, metallic, and with FEEDBACK up, a string.", &[
            freq("TUNE", 30.0, 4000.0, 220.0).big(), att("FEEDBACK", 0.7), amt("DULL", 0.3), amt("MIX", 0.7), inp("IN"), inp("PITCH"), inp("FEEDBACK"), out("OUT"),
        ], |mk| {
            let sr = mk.sr;
            let (mut line, mut lp, mut dc) = (Line::seconds(0.08, sr), One(0.0), Dc::default());
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let back = sr / (io.p[0] * io.i(1, s).clamp(-5.0, 5.0).two()).clamp(14.0, 9000.0);
                    let fb = (io.p[1] + io.i(2, s) * 0.1).clamp(-0.99, 0.99);
                    let y = lp.lp(line.read(back - 1.0), 1.0 - io.p[2] * 0.85);
                    let x = io.i(0, s);
                    line.push(soft((x + y * fb) * 0.1) * 10.0);
                    io.o(0, s, dc.run(mix(x, x * 0.5 + y, io.p[3])));
                }
            })
        }),
        def("formant", "MOUTH", Filter, "Makes anything speak: five vowels to sweep through.", &[
            amt("VOWEL", 0.3).big(), att("SIZE", 0.0), amt("SHARP", 0.6), amt("MIX", 1.0), inp("IN"), inp("VOWEL"), out("OUT"),
        ], |mk| {
            let sr = mk.sr;
            let mut f = [Svf::default(); 3];
            const V: [[f32; 3]; 5] = [[730.0, 1090.0, 2440.0], [530.0, 1840.0, 2480.0], [270.0, 2290.0, 3010.0], [450.0, 800.0, 2830.0], [300.0, 870.0, 2240.0]];
            Box::new(move |io| {
                let v = (io.p[0] + io.i(1, 0) * 0.1).clamp(0.0, 1.0) * 3.999;
                let (n, t, size) = (v as usize, v.part(), (-io.p[1] * 0.5).two());
                let g: [f32; 3] = std::array::from_fn(|k| svf_g(mix(V[n][k], V[n + 1][k], t) * size, sr));
                let k = 0.5 - io.p[2] * 0.44;
                for s in 0..BLOCK {
                    let x = io.i(0, s);
                    let y = f[0].run(x, g[0], k).bp * 1.0 + f[1].run(x, g[1], k).bp * 0.8 + f[2].run(x, g[2], k).bp * 0.5;
                    io.o(0, s, mix(x, soft(y * k * 0.3) * 6.0, io.p[3]));
                }
            })
        }),
        def("howl", "HOWLER", Filter, "Rude on purpose. The resonance is distorted inside the loop, so it screams instead of whistling.", &[
            freq("CUTOFF", 40.0, 12000.0, 800.0).big(), amt("SCREAM", 0.6), amt("GRIT", 0.5), att("CV", 0.6), sw("KIND", &["LOW", "BAND", "HIGH"], 0), inp("IN"), PITCHED, out("OUT"),
        ], |mk| {
            let sr = mk.sr;
            let (mut a, mut b) = (One(0.0), One(0.0));
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let g = svf_g(cut(io, 0, 1, 3, s), sr * 2.0).min(0.9);
                    let mut y = 0.0;
                    // Twice a frame: the clipping inside makes overtones that would fold back.
                    for _ in 0..2 {
                        let fb = soft((a.0 - b.0) * (0.4 + io.p[2] * 2.0)) * io.p[1] * 5.2;
                        let x = io.i(0, s) * 0.8 + fb;
                        a.0 += (x - a.0) * g;
                        b.0 += (a.0 - b.0) * g;
                        y = match io.sw(4) { 0 => b.0, 1 => (a.0 - b.0) * 1.6, _ => x - a.0 };
                    }
                    io.o(0, s, soft(y * 0.17) * 6.0);
                }
            })
        }),
        def("lpg", "LOW GATE", Filter, "Closes loudness and brightness together, slowly, like a struck drum of light. PING it with a trigger.", &[
            led("OPEN", Tint::Amber), amt("OPEN", 0.0).big(), secs("FALL", 0.03, 2.0, 0.25), sw("KIND", &["BOTH", "VOLUME", "TONE"], 0), att("CV", 0.8), inp("IN"), inp("CV"), inp("PING"), out("OUT"),
        ], |mk| {
            let sr = mk.sr;
            let (mut v, mut e, mut f, mut hit) = (0.0f32, Edge::default(), Svf::default(), 0.0f32);
            Box::new(move |io| {
                let (up, down) = (glide(0.003, sr), glide(io.p[1], sr));
                for s in 0..BLOCK {
                    if e.rise(io.i(2, s)) { hit = 1.0 }
                    hit = (hit - 1.0 / (0.004 * sr)).max(0.0);
                    let want = (io.p[0] + io.i(1, s) * io.p[3] * 0.125 + if hit > 0.0 { 1.0 } else { 0.0 }).clamp(0.0, 1.0);
                    // The lower it gets the slower it falls.
                    v += (want - v) * if want > v { up } else { down * (0.25 + v) };
                    let x = io.i(0, s);
                    let y = if io.sw(2) == 1 { x } else { f.run(x, svf_g(30.0 * (v * 9.3).two(), sr), 1.6).lp };
                    io.o(0, s, if io.sw(2) == 2 { y } else { y * v });
                }
                io.leds[0] = v;
            })
        }),
        def("eq", "EQUALISER", Filter, "Bass, mids and treble, up or down 15 dB, with a middle you can move.", &[
            knob("BASS", -15.0, 15.0, 0.0).unit("dB"), knob("MIDS", -15.0, 15.0, 0.0).unit("dB"), knob("TREBLE", -15.0, 15.0, 0.0).unit("dB"), freq("MID AT", 200.0, 6000.0, 1000.0), inp("LEFT"), inp("RIGHT"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let sr = mk.sr;
            let mut f = [[Svf::default(); 3]; 2];
            Box::new(move |io| {
                let db = |v: f32| 10f32.powf(v / 20.0) - 1.0;
                let (b, m, t) = (db(io.p[0]), db(io.p[1]), db(io.p[2]));
                let g = [svf_g(130.0, sr), svf_g(io.p[3], sr), svf_g(5200.0, sr)];
                for s in 0..BLOCK {
                    for c in 0..2 {
                        let x = if c == 1 { io.or(1, s, io.i(0, s)) } else { io.i(0, s) };
                        let y = x + f[c][0].run(x, g[0], 1.4).lp * b + f[c][1].run(x, g[1], 1.0).bp * m + f[c][2].run(x, g[2], 1.4).hp * t;
                        io.o(c, s, y);
                    }
                }
            })
        }),
        def("isolator", "ISOLATOR", Filter, "Three bands you can kill completely, for the big moment before the drop.", &[
            knob("LOW", 0.0, 1.5, 1.0), knob("MID", 0.0, 1.5, 1.0), knob("HIGH", 0.0, 1.5, 1.0), tog("KILL LO", false), tog("KILL MID", false), tog("KILL HI", false), inp("LEFT"), inp("RIGHT"), out("LEFT"), out("RIGHT"),
        ], |mk| {
            let sr = mk.sr;
            let (mut f, mut lvl) = ([[Svf::default(); 2]; 2], [One(1.0); 3]);
            Box::new(move |io| {
                let g = [svf_g(260.0, sr), svf_g(2600.0, sr)];
                for s in 0..BLOCK {
                    let k: [f32; 3] = std::array::from_fn(|n| lvl[n].lp(if io.on(n + 3) { 0.0 } else { io.p[n] }, 0.003));
                    for c in 0..2 {
                        let x = if c == 1 { io.or(1, s, io.i(0, s)) } else { io.i(0, s) };
                        let low = f[c][0].run(x, g[0], 1.41);
                        let high = f[c][1].run(x, g[1], 1.41);
                        io.o(c, s, low.lp * k[0] + (x - low.lp - high.hp) * k[1] + high.hp * k[2]);
                    }
                }
            })
        }),
        def("bank", "FILTER BANK", Filter, "Eight narrow bands with a slider each, odd ones left, even ones right.", &[
            Ctl::Slider { name: "80", min: 0.0, max: 1.0, def: 0.5, unit: "%" }, Ctl::Slider { name: "160", min: 0.0, max: 1.0, def: 0.5, unit: "%" }, Ctl::Slider { name: "320", min: 0.0, max: 1.0, def: 0.5, unit: "%" }, Ctl::Slider { name: "640", min: 0.0, max: 1.0, def: 0.5, unit: "%" },
            Ctl::Slider { name: "1.2K", min: 0.0, max: 1.0, def: 0.5, unit: "%" }, Ctl::Slider { name: "2.5K", min: 0.0, max: 1.0, def: 0.5, unit: "%" }, Ctl::Slider { name: "5K", min: 0.0, max: 1.0, def: 0.5, unit: "%" }, Ctl::Slider { name: "10K", min: 0.0, max: 1.0, def: 0.5, unit: "%" },
            inp("IN"), out("ALL"), out("ODD"), out("EVEN"),
        ], |mk| {
            let sr = mk.sr;
            let mut f = [Svf::default(); 8];
            let g: [f32; 8] = std::array::from_fn(|n| svf_g(80.0 * (n as f32).two(), sr));
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let x = io.i(0, s);
                    let mut v = [0.0f32; 2];
                    for n in 0..8 { v[n & 1] += f[n].run(x, g[n], 0.7).bp * io.p[n] * 1.6 }
                    io.o(0, s, (v[0] + v[1]) * 0.8);
                    io.o(1, s, v[0] * 1.2);
                    io.o(2, s, v[1] * 1.2);
                }
            })
        }),
        def("tilt", "TILT", Filter, "One knob from dark to bright. The quickest way to make two sounds share a room.", &[
            att("TILT", 0.0).big(), freq("PIVOT", 200.0, 4000.0, 900.0), inp("IN"), inp("TILT"), out("OUT"),
        ], |mk| {
            let sr = mk.sr;
            let mut one = One(0.0);
            Box::new(move |io| {
                let k = pole(io.p[1], sr);
                for s in 0..BLOCK {
                    let t = (io.p[0] + io.i(1, s) * 0.1).clamp(-1.0, 1.0) * 2.2;
                    let x = io.i(0, s);
                    let low = one.lp(x, k);
                    io.o(0, s, low * (-t).two() + (x - low) * t.two());
                }
            })
        }),
    ];
    list.push(def("resonator", "RESONATOR", Filter, "Five tuned strings that ring along with whatever you feed them. Drums become chords.", &[
        semi("ROOT", 24.0), sw("CHORD", &["MINOR", "MAJOR", "SUS", "FIFTHS", "MIN 7"], 0), secs("RING", 0.1, 10.0, 2.0).big(), amt("BRIGHT", 0.6), amt("MIX", 0.6), inp("LEFT"), inp("RIGHT"), inp("ROOT"), out("LEFT"), out("RIGHT"),
    ], |mk| {
        let sr = mk.sr;
        let (mut line, mut lp): ([Line; 5], _) = (std::array::from_fn(|_| Line::seconds(0.06, sr)), [One(0.0); 5]);
        let mut dc = [Dc::default(); 2];
        const C: [[f32; 5]; 5] = [[-12.0, 0.0, 3.0, 7.0, 12.0], [-12.0, 0.0, 4.0, 7.0, 12.0], [-12.0, 0.0, 5.0, 7.0, 14.0], [-12.0, -5.0, 0.0, 7.0, 14.0], [-12.0, 0.0, 3.0, 10.0, 15.0]];
        Box::new(move |io| {
            let k = 0.15 + io.p[3] * 0.8;
            let base = io.i(2, 0) + io.p[0] / 12.0;
            for s in 0..BLOCK {
                let (l, r) = (io.i(0, s), io.or(1, s, io.i(0, s)));
                let mut v = [0.0f32; 2];
                for n in 0..5 {
                    let period = sr / hz(base + C[io.sw(1)][n] / 12.0).max(18.0);
                    let y = lp[n].lp(line[n].read(period - 1.0 - (1.0 - k) / k), k);
                    line[n].push(if n & 1 == 0 { l } else { r } * 0.12 + y * (-6.9 * period / sr / io.p[2]).fade());
                    v[n & 1] += y;
                    v[1 - (n & 1)] += y * 0.4;
                }
                io.o(0, s, mix(l, soft(dc[0].run(v[0]) * 0.16) * 6.0, io.p[4]));
                io.o(1, s, mix(r, soft(dc[1].run(v[1]) * 0.16) * 6.0, io.p[4]));
            }
        })
    }));
    list
}
