//! Echoes, rooms, motion and damage.

use super::kit::*;
use crate::reel::Reel;

const L: Ctl = inp("LEFT");
const R: Ctl = inp("RIGHT");
const OL: Ctl = out("LEFT");
const OR: Ctl = out("RIGHT");

/// The right input, or the left one again when only one cable is in.
#[inline]
fn stereo(io: &Io, s: usize) -> [f32; 2] {
    [io.i(0, s), io.or(1, s, io.i(0, s))]
}

pub fn all() -> Vec<Def> {
    vec![
        def("delay", "ECHO", Fx, "Says it again, quieter each time. SYNC makes the echoes fall on the studio's beat; CROSS bounces them left and right.", &[
            secs("TIME", 0.005, 2.5, 0.375).big(), amt("AGAIN", 0.45), amt("MIX", 0.35), amt("DULL", 0.3), sw("SYNC", &["FREE", "1/4", "1/8 D", "1/8", "1/8 T", "1/16"], 0), tog("CROSS", true), L, R, inp("TIME"), inp("AGAIN"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut lp, mut hp, mut t) = ([Line::seconds(5.3, sr), Line::seconds(5.3, sr)], [One(0.0); 2], [One(0.0); 2], 0.375 * sr);
            Box::new(move |io| {
                let sync = io.sw(4);
                let goal = if sync > 0 { [1.0, 0.75, 0.5, 1.0 / 3.0, 0.25][sync - 1] * 60.0 / io.beat.bpm } else { io.p[0] };
                let k = pole(16_000.0 * (-io.p[3] * 4.5).two(), sr);
                for s in 0..BLOCK {
                    t += ((goal * (io.i(2, s) * 0.2).clamp(-3.0, 1.0).two() * sr).min(5.2 * sr) - t) * 0.0004;
                    let x = stereo(io, s);
                    let fb = (io.p[1] + io.i(3, s) * 0.1).clamp(0.0, 1.05);
                    let y: [f32; 2] = std::array::from_fn(|c| { let v = lp[c].lp(d[c].read(t), k); hp[c].hp(v, 0.006) });
                    for c in 0..2 {
                        let from = if io.on(5) { 1 - c } else { c };
                        let dry = if io.on(5) && c == 1 { 0.0 } else { x[c] };
                        d[c].push(soft((dry + y[from] * fb) * 0.12) / 0.12);
                        io.o(c, s, x[c] + (y[c] - x[c] * 0.35) * io.p[2] * 1.2);
                    }
                }
            })
        }),
        def("tapeecho", "TAPE ECHO", Fx, "Three heads on a worn loop of tape. It wobbles, it saturates, and past the end of AGAIN it takes over.", &[
            led("HOT", Tint::Red), secs("TIME", 0.05, 1.2, 0.3).big(), knob("AGAIN", 0.0, 1.25, 0.5), amt("MIX", 0.4), amt("WEAR", 0.35), amt("HEAD 1", 0.0), amt("HEAD 2", 0.0), amt("HEAD 3", 1.0), L, R, inp("SPEED"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut lp, mut hp, mut w, mut f, mut t, mut n) = (Line::seconds(2.6, sr), One(0.0), One(0.0), Phase(0.0), Phase(0.0), 0.3 * sr, Noise::new(mk.seed));
            let mut slow = One(0.0);
            Box::new(move |io| {
                let k = pole(7500.0 - 5000.0 * io.p[3], sr);
                for s in 0..BLOCK {
                    t += ((io.p[0] * (-io.i(2, s) * 0.2).clamp(-2.0, 1.0).two()) * sr - t) * 0.00012;
                    w.step(0.7 / sr);
                    f.step(8.3 / sr);
                    let wear = io.p[3] * io.p[3];
                    let flut = 1.0 + (w.sin() * 0.006 + f.sin() * 0.0012 + slow.lp(n.next(), 0.0005) * 0.12) * wear;
                    let x = stereo(io, s);
                    let h = [d.read(t * flut * 0.333), d.read(t * flut * 0.667), d.read(t * flut)];
                    let sum = h[0] * io.p[4] + h[1] * io.p[5] + h[2] * io.p[6];
                    let y = hp.hp(lp.lp(sum, k), 0.012);
                    let v = (x[0] + x[1]) * 0.5 + y * io.p[1] + n.next() * wear * 0.01;
                    d.push(soft(v * 0.2) * 5.2);
                    io.led(0, if v.abs() > 6.0 { 1.0 } else { 0.0 });
                    let (l, r) = (h[0] * io.p[4] * 0.6 + y, h[1] * io.p[5] * 0.6 + y);
                    io.o(0, s, mix(x[0], x[0] * 0.6 + l, io.p[2]));
                    io.o(1, s, mix(x[1], x[1] * 0.6 + r, io.p[2]));
                }
            })
        }),
        def("reverb", "ROOMS", Fx, "From a cupboard to a cathedral. FREEZE holds the air still for as long as you like.", &[
            amt("SIZE", 0.6), secs("DECAY", 0.2, 30.0, 2.5).big(), amt("MIX", 0.3), freq("BRIGHT", 800.0, 16000.0, 6500.0), secs("BEFORE", 0.001, 0.25, 0.015), tog("FREEZE", false), L, R, inp("MIX"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut h, mut pre, mut open) = (Hall::new(sr), [Line::seconds(0.3, sr), Line::seconds(0.3, sr)], One(1.0));
            Box::new(move |io| {
                let hold = io.on(5);
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    let g = open.lp(if hold { 0.0 } else { 1.0 }, 0.001);
                    for c in 0..2 { pre[c].push(x[c] * g) }
                    let y = h.run(pre[0].read(io.p[4] * sr), pre[1].read(io.p[4] * sr), 0.15 + io.p[0] * 0.85, if hold { 600.0 } else { io.p[1] }, if hold { 20_000.0 } else { io.p[3] });
                    let m = (io.p[2] + io.i(2, s) * 0.1).clamp(0.0, 1.0);
                    for c in 0..2 { io.o(c, s, x[c] * (1.0 - m * 0.7) + y[c] * m * 1.3) }
                }
            })
        }),
        def("shimmer", "SHIMMER", Fx, "A room whose echoes climb an octave each time round until they are light.", &[
            amt("SHINE", 0.5).big(), secs("DECAY", 1.0, 30.0, 7.0), amt("MIX", 0.4), sw("CLIMB", &["OCTAVE", "FIFTH", "DOWN"], 0), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut h, mut d, mut p, mut back, mut dc) = (Hall::new(sr), Line::seconds(0.2, sr), Phase(0.0), 0.0f32, Dc::default());
            Box::new(move |io| {
                let ratio = [2.0, 1.4983, 0.5][io.sw(3)];
                let len = 0.09 * sr;
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    let y = h.run(x[0] + back, x[1] + back, 0.85, io.p[1], 7000.0);
                    d.push((y[0] + y[1]) * 0.5);
                    p.step((1.0 - ratio) / len);
                    let q = (p.0 + 0.5).part();
                    let v = d.read(p.0 * len + 2.0) * sin1(p.0 * 0.5) + d.read(q * len + 2.0) * sin1(q * 0.5);
                    back = soft(dc.run(v) * io.p[0] * 0.09) * 5.0;
                    for c in 0..2 { io.o(c, s, x[c] * (1.0 - io.p[2] * 0.7) + y[c] * io.p[2] * 1.3) }
                }
            })
        }),
        def("spring", "SPRINGS", Fx, "Two springs in a tin. Splashy on snares, perfect on guitars. KICK it.", &[
            amt("MIX", 0.35), amt("TENSION", 0.5), secs("DECAY", 0.3, 5.0, 1.8), push("KICK"), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let mut ap: Vec<[f32; 2]> = vec![[0.0; 2]; 160];
            let (mut d, mut lp, mut hp, mut e, mut n, mut bang) = ([Line::seconds(0.09, sr), Line::seconds(0.09, sr)], [One(0.0); 2], One(0.0), Edge::default(), Noise::new(mk.seed), 0.0f32);
            Box::new(move |io| {
                let a = 0.45 + io.p[1] * 0.25;
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    if e.rise(io.p[3] * 5.0) { bang = 1.0 }
                    bang *= 0.9985;
                    let mut v = hp.hp((x[0] + x[1]) * 0.5, 0.02) + n.next() * bang * 5.0;
                    // Low notes get through a spring sooner than high ones: that is the chirp.
                    for z in ap.iter_mut() { let y = z[0] - a * v; z[0] = z[1]; z[1] = v + a * y; v = y }
                    let mut y = [0.0; 2];
                    for c in 0..2 {
                        let t = [0.0371, 0.0453][c];
                        let w = lp[c].lp(d[c].read(t * sr), 0.4);
                        d[c].push(v - w * (-6.9 * t / io.p[2]).fade());
                        y[c] = w;
                    }
                    io.o(0, s, mix(x[0], x[0] * 0.5 + y[0] * 1.4 + y[1] * 0.4, io.p[0]));
                    io.o(1, s, mix(x[1], x[1] * 0.5 + y[1] * 1.4 + y[0] * 0.4, io.p[0]));
                }
            })
        }),
        def("chorus", "CHORUS", Fx, "Makes one player sound like three. Wide, warm and a bit seasick at the end.", &[
            freq("RATE", 0.05, 8.0, 0.6), amt("DEPTH", 0.4).big(), amt("MIX", 0.5), sw("VOICES", &["2", "4", "6"], 1), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut p) = ([Line::seconds(0.06, sr), Line::seconds(0.06, sr)], Phase(0.0));
            Box::new(move |io| {
                let voices = [1, 2, 3][io.sw(3)];
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    p.step(io.p[0] / sr);
                    for c in 0..2 {
                        d[c].push(x[c]);
                        let mut v = 0.0;
                        for k in 0..voices {
                            let a = p.0 * (1.0 + k as f32 * 0.31) + c as f32 * 0.25 + k as f32 * 0.37;
                            v += d[c].read((0.009 + k as f32 * 0.0045 + (sin1(a) + 1.0) * io.p[1] * io.p[1] * 0.006) * sr);
                        }
                        io.o(c, s, mix(x[c], x[c] * 0.55 + v / (voices as f32).sqrt() * 0.8, io.p[2]));
                    }
                }
            })
        }),
        def("flanger", "FLANGER", Fx, "Jet planes. MANUAL sweeps it by hand, FEEDBACK sharpens it.", &[
            freq("RATE", 0.02, 5.0, 0.15), amt("DEPTH", 0.6), amt("MANUAL", 0.3).big(), att("FEEDBACK", 0.6), L, R, inp("SWEEP"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut p, mut last, mut sm) = ([Line::seconds(0.03, sr), Line::seconds(0.03, sr)], Phase(0.0), [0.0f32; 2], One(0.3));
            Box::new(move |io| for s in 0..BLOCK {
                let x = stereo(io, s);
                p.step(io.p[0] / sr);
                let m = sm.lp((io.p[2] + io.i(2, s) * 0.1).clamp(0.0, 1.0), 0.003);
                for c in 0..2 {
                    let w = (m + (sin1(p.0 + c as f32 * 0.12) * 0.5) * io.p[1]).clamp(0.0, 1.0);
                    d[c].push(soft((x[c] + last[c] * io.p[3] * 0.92) * 0.1) * 10.0);
                    let y = d[c].read((0.0003 + w * w * 0.0085) * sr);
                    last[c] = y;
                    io.o(c, s, (x[c] + y) * 0.7);
                }
            })
        }),
        def("phaser", "PHASER", Fx, "Slow liquid notches moving through the sound. Four, eight or twelve stages of it.", &[
            freq("RATE", 0.02, 8.0, 0.3), amt("DEPTH", 0.7), freq("CENTRE", 120.0, 4000.0, 700.0).big(), amt("FEEDBACK", 0.4), sw("STAGES", &["4", "8", "12"], 1), L, R, inp("SWEEP"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut z, mut p, mut last) = ([[0.0f32; 12]; 2], Phase(0.0), [0.0f32; 2]);
            Box::new(move |io| {
                let n = [4, 8, 12][io.sw(4)];
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    p.step(io.p[0] / sr);
                    for c in 0..2 {
                        let f = io.p[2] * (sin1(p.0 + c as f32 * 0.2) * io.p[1] * 1.8 + io.i(2, s) * 0.4).clamp(-6.0, 6.0).two();
                        let g = svf_g(f, sr);
                        let a = (g - 1.0) / (g + 1.0);
                        let mut v = x[c] + last[c] * io.p[3] * 0.85;
                        for k in &mut z[c][..n] { let y = a * v + *k; *k = v - a * y; v = y }
                        last[c] = soft(v * 0.12) / 0.12;
                        io.o(c, s, (x[c] + v) * 0.7);
                    }
                }
            })
        }),
        def("drive", "DRIVE", Fx, "From a warm glow to a wall of noise. Four kinds of breaking.", &[
            amt("DRIVE", 0.4).big(), sw("KIND", &["WARM", "HARD", "FUZZ", "TUBE"], 0), amt("TONE", 0.6), amt("MIX", 1.0), knob("LEVEL", 0.0, 2.0, 1.0), L, R, inp("DRIVE"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut lp, mut dc, mut last) = ([One(0.0); 2], [Dc::default(); 2], [0.0f32; 2]);
            Box::new(move |io| {
                let k = pole(700.0 * (io.p[2] * 4.8).two(), sr);
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    let d = (io.p[0] + io.i(2, s) * 0.1).clamp(0.0, 1.2);
                    let g = 1.0 + d * d * 40.0;
                    for c in 0..2 {
                        let f = |v: f32| match io.sw(1) { 0 => soft(v), 1 => v.clamp(-1.0, 1.0), 2 => { let v = v * 2.0; v.signum() * (1.0 - (-v.abs() * 2.2).fade()) } _ => soft(v + 0.35) - 0.33 };
                        // Two halves of a frame: half the folding back for nearly nothing.
                        let now = x[c] * 0.2 * g;
                        let y = (f((now + last[c]) * 0.5) + f(now)) * 0.5;
                        last[c] = now;
                        let y = dc[c].run(lp[c].lp(y, k)) * 5.0 / (1.0 + d * 0.6);
                        io.o(c, s, mix(x[c], y, io.p[3]) * io.p[4]);
                    }
                }
            })
        }),
        def("folder", "WAVE FOLDER", Fx, "Bends the tops of a wave back down, again and again: more overtones the harder you push. Loves plain sines.", &[
            amt("FOLD", 0.3).big(), att("LEAN", 0.0), inp("IN"), inp("FOLD"), out("OUT"),
        ], |_| {
            let (mut dc, mut lp) = (Dc::default(), One(0.0));
            Box::new(move |io| for s in 0..BLOCK {
                let g = 0.3 + (io.p[0] + io.i(1, s) * 0.12).clamp(0.0, 1.2) * 3.2;
                let v = sin1(io.i(0, s) * 0.2 * g + io.p[1] * 0.25);
                io.o(0, s, dc.run(lp.lp(v, 0.7)) * 5.0);
            })
        }),
        def("crush", "CRUSHER", Fx, "Fewer bits, fewer samples: old games, old samplers, telephones.", &[
            knob("BITS", 1.0, 16.0, 8.0).big(), freq("RATE", 200.0, 48000.0, 12000.0), amt("MIX", 1.0), L, R, inp("RATE"), OL, OR,
        ], |mk| {
            let (sr, mut t, mut h) = (mk.sr, 1.0f32, [0.0f32; 2]);
            Box::new(move |io| {
                let q = (io.p[0] - 1.0).two();
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    t += io.p[1] * (io.i(2, s) * 0.5).clamp(-6.0, 6.0).two() / sr;
                    if t >= 1.0 { t = t.part(); for c in 0..2 { h[c] = (x[c] * 0.2 * q).near() / q * 5.0 } }
                    for c in 0..2 { io.o(c, s, mix(x[c], h[c], io.p[2])) }
                }
            })
        }),
        def("comp", "COMPRESSOR", Fx, "Holds the loud down so the quiet can come up. A cable in KEY lets one sound push another.", &[
            BARS, knob("THRESHOLD", -40.0, 0.0, -18.0).unit("dB").big(), knob("RATIO", 1.0, 20.0, 4.0), secs("ATTACK", 0.0005, 0.2, 0.01), secs("RELEASE", 0.02, 2.0, 0.15), knob("GAIN", 0.0, 24.0, 4.0).unit("dB"), amt("MIX", 1.0), L, R, inp("KEY"), OL, OR,
        ], |mk| {
            let (sr, mut env) = (mk.sr, 0.0f32);
            Box::new(move |io| {
                let (a, r) = (glide(io.p[2], sr), glide(io.p[3], sr));
                let up = 10f32.powf(io.p[4] / 20.0);
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    let k = if io.has(2) { io.i(2, s).abs() } else { x[0].abs().max(x[1].abs()) } * 0.2;
                    let over = (6.020_6 * log2(k.max(1e-5)) - io.p[0]).max(0.0) * (1.0 - 1.0 / io.p[1]);
                    env += (over - env) * if over > env { a } else { r };
                    let g = 10f32.powf(-env / 20.0) * up;
                    for c in 0..2 { io.o(c, s, x[c] * mix(1.0, g, io.p[5])) }
                }
                for n in 0..crate::SCREEN { io.screen[n] = (1.0 - env / 24.0).clamp(0.0, 1.0) }
            })
        }),
        def("limit", "LIMITER", Fx, "The last thing before the tape. Nothing gets past CEILING.", &[
            led("WORKING", Tint::Red), knob("PUSH", 0.0, 24.0, 3.0).unit("dB").big(), knob("CEILING", -12.0, 0.0, -1.0).unit("dB"), secs("RELEASE", 0.01, 1.0, 0.1), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut g) = ([Line::seconds(0.01, sr), Line::seconds(0.01, sr)], 1.0f32);
            let look = 0.0015 * sr;
            Box::new(move |io| {
                let (up, top) = (10f32.powf(io.p[0] / 20.0), 10f32.powf(io.p[1] / 20.0) * 5.0);
                let (a, r) = (glide(0.0004, sr), glide(io.p[2], sr));
                for s in 0..BLOCK {
                    let x = stereo(io, s).map(|v| v * up);
                    let want = (top / x[0].abs().max(x[1].abs()).max(1e-4)).min(1.0);
                    g += (want - g) * if want < g { a } else { r };
                    for c in 0..2 { d[c].push(x[c]); let y = d[c].read(look) * g; io.o(c, s, y.clamp(-top, top)) }
                }
                io.leds[0] = ((1.0 - g) * 2.0).min(1.0);
            })
        }),
        def("gatefx", "NOISE GATE", Fx, "Shuts when it is quiet. With a rhythm in KEY it chops a pad into a pattern.", &[
            led("OPEN", Tint::Green), amt("THRESHOLD", 0.1), secs("HOLD", 0.001, 0.5, 0.03), secs("RELEASE", 0.002, 1.0, 0.05), amt("FLOOR", 0.0), L, R, inp("KEY"), OL, OR,
        ], |mk| {
            let (sr, mut v, mut hold, mut g) = (mk.sr, 0.0f32, 0.0f32, 0.0f32);
            Box::new(move |io| {
                let (a, r) = (glide(0.001, sr), glide(io.p[2], sr));
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    let k = if io.has(2) { io.i(2, s).abs() } else { x[0].abs().max(x[1].abs()) };
                    v = k.max(v * 0.9995);
                    if v > io.p[0] * 5.0 + 0.01 { hold = io.p[1] * sr }
                    hold -= 1.0;
                    let want = if hold > 0.0 { 1.0 } else { io.p[3] };
                    g += (want - g) * if want > g { a } else { r };
                    for c in 0..2 { io.o(c, s, x[c] * g) }
                }
                io.leds[0] = g;
            })
        }),
        def("grains", "GRAINS", Fx, "Keeps the last few seconds and scatters them again in small pieces: stretched, shuffled, sparkling. FREEZE stops time.", &[
            BARS, amt("WHERE", 0.1), secs("SIZE", 0.01, 1.0, 0.15), amt("DENSITY", 0.5).big(), semi("PITCH", 24.0), amt("SCATTER", 0.3), amt("MIX", 0.6), tog("FREEZE", false), tog("BACKWARD", false), L, R, inp("WHERE"), inp("PITCH"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            #[derive(Clone, Copy)]
            struct G { back: f32, rate: f32, t: f32, step: f32, pan: f32 }
            let (mut d, mut g, mut n, mut wait) = ([Line::seconds(5.0, sr), Line::seconds(5.0, sr)], [G { back: 0.0, rate: 0.0, t: 1.0, step: 0.0, pan: 0.0 }; 20], Noise::new(mk.seed), 0.0f32);
            Box::new(move |io| {
                let hold = io.on(6);
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    if !hold { d[0].push(x[0]); d[1].push(x[1]) }
                    wait -= 1.0;
                    if wait <= 0.0 {
                        let len = io.p[1] * sr;
                        wait = len / (0.7 + io.p[2] * io.p[2] * 14.0) * (1.0 + n.next() * io.p[4]);
                        let rate = (io.i(3, s) + io.p[3] / 12.0).clamp(-4.0, 3.0).two() * if io.on(7) { -1.0 } else { 1.0 };
                        let span = d[0].len() as f32 - len * 3.0 - 8.0;
                        let at = (io.p[0] + io.i(2, s) * 0.1 + n.next() * io.p[4] * 0.2).clamp(0.0, 1.0);
                        let back = at * span * 0.9 + if rate > 0.0 { len * rate.max(1.0) } else { 4.0 };
                        let pan = 0.5 + n.next() * 0.5 * io.p[4];
                        if let Some(free) = g.iter_mut().find(|g| g.t >= 1.0) { *free = G { back, rate, t: 0.0, step: 1.0 / len, pan } }
                    }
                    let mut y = [0.0f32; 2];
                    for g in g.iter_mut().filter(|g| g.t < 1.0) {
                        let w = sin1(g.t * 0.5);
                        let w = w * w;
                        g.t += g.step;
                        g.back += if hold { -g.rate } else { 1.0 - g.rate };
                        y[0] += d[0].read(g.back.max(0.0)) * w * (1.0 - g.pan) * 1.4;
                        y[1] += d[1].read(g.back.max(0.0)) * w * g.pan * 1.4;
                    }
                    let k = 1.0 / (0.8 + io.p[2] * 1.4);
                    for c in 0..2 { io.o(c, s, mix(x[c], soft(y[c] * k * 0.15) / 0.15, io.p[5])) }
                }
                let span = d[0].len() as f32;
                for v in io.screen.iter_mut() { *v *= 0.9 }
                for g in g.iter().filter(|g| g.t < 1.0) { let i = ((1.0 - g.back / span) * 127.0).clamp(0.0, 127.0) as usize; io.screen[i] = sin1(g.t * 0.5).max(io.screen[i]) }
            })
        }),
        def("pitch", "PITCH SHIFT", Fx, "Everything higher or lower without changing speed. A little of it makes giants and mice.", &[
            semi("SHIFT", 24.0).big(), knob("FINE", -50.0, 50.0, 0.0).unit("ct"), amt("MIX", 1.0), secs("GRAIN", 0.02, 0.2, 0.06), L, R, inp("SHIFT"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut p) = ([Line::seconds(0.5, sr), Line::seconds(0.5, sr)], Phase(0.0));
            Box::new(move |io| for s in 0..BLOCK {
                let x = stereo(io, s);
                let ratio = (io.p[0] / 12.0 + io.p[1] / 1200.0 + io.i(2, s)).clamp(-3.0, 3.0).two();
                let len = io.p[3] * sr * 2.0;
                p.step((1.0 - ratio) / len);
                let q = (p.0 + 0.5).part();
                for c in 0..2 {
                    d[c].push(x[c]);
                    let (a, b) = (sin1(p.0 * 0.5), sin1(q * 0.5));
                    let y = d[c].read(p.0 * len + 2.0) * a * a + d[c].read(q * len + 2.0) * b * b;
                    io.o(c, s, mix(x[c], y, io.p[2]));
                }
            })
        }),
        def("stutter", "STUTTER", Fx, "Catches the last moment and repeats it while the gate or button is held. Every live set needs one.", &[
            led("CAUGHT", Tint::Red), push("HOLD"), sw("LENGTH", &["1/4", "1/8", "1/16", "1/32", "1/64"], 2).big(), amt("FADE", 0.0), semi("DROP", 12.0), L, R, inp("HOLD"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut e, mut held, mut t, mut m, mut lvl) = ([Line::seconds(2.6, sr), Line::seconds(2.6, sr)], Edge::default(), false, 0.0f32, One(0.0), 1.0f32);
            let mut drop = 0.0f32;
            Box::new(move |io| {
                let len = ([1.0, 0.5, 0.25, 0.125, 0.0625][io.sw(1)] * 60.0 / io.beat.bpm * sr).clamp(64.0, 2.4 * sr);
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    if e.rise(io.i(2, s) + io.p[0] * 8.0) { t = 0.0; lvl = 1.0; drop = 0.0 }
                    held = e.high();
                    let w = m.lp(held as u8 as f32, 0.01);
                    let mut y = [0.0; 2];
                    if held || w > 0.001 {
                        t += (drop / 12.0).two();
                        if t >= len { t -= len; lvl *= 1.0 - io.p[2] * 0.5; drop += io.p[3] }
                        let edge = (t.min(len - t) / 90.0).clamp(0.0, 1.0);
                        y = std::array::from_fn(|c| d[c].read(len - t) * edge * lvl);
                    } else { for c in 0..2 { d[c].push(x[c]) } }
                    for c in 0..2 { io.o(c, s, mix(x[c], y[c], w)) }
                }
                io.leds[0] = held as u8 as f32;
            })
        }),
        def("lofi", "OLD RECORD", Fx, "Dust, crackle, wobble and a small speaker: everything your music lost when it became perfect.", &[
            amt("WOBBLE", 0.35), amt("DUST", 0.3), amt("AGE", 0.5).big(), amt("MIX", 1.0), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut w, mut f, mut a, mut b, mut n, mut pop, mut hiss) = ([Line::seconds(0.05, sr), Line::seconds(0.05, sr)], Phase(0.0), Phase(0.0), [Svf::default(); 2], [One(0.0); 2], Noise::new(mk.seed), 0.0f32, One(0.0));
            Box::new(move |io| {
                let g = svf_g(16_000.0 * (-io.p[2] * 2.8).two(), sr);
                let low = pole(30.0 + io.p[2] * 260.0, sr);
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    w.step(0.555 / sr);
                    f.step(5.1 / sr);
                    let t = (0.008 + (w.sin() * 0.0022 + f.sin() * 0.00012) * io.p[0]) * sr;
                    if n.unit() < io.p[1] * io.p[1] * 0.0007 { pop = n.next() * 2.4 }
                    pop *= 0.72;
                    let dust = pop + hiss.lp(n.next(), 0.35) * io.p[1] * 0.12;
                    for c in 0..2 {
                        d[c].push(x[c]);
                        let v = soft(d[c].read(t) * (0.2 + io.p[2] * 0.15)) * 5.0;
                        let v = b[c].hp(a[c].run(v, g, 1.1).lp, low) + dust;
                        io.o(c, s, mix(x[c], v, io.p[3]));
                    }
                }
            })
        }),
        def("rotary", "ROTARY", Fx, "A horn and a drum spinning in a wooden box. FAST takes a moment to get there, as it should.", &[
            led("SPIN", Tint::Amber), tog("FAST", false), amt("DEPTH", 0.7), amt("DRIVE", 0.2), L, R, inp("FAST"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut split, mut d, mut h, mut l, mut sh, mut sl) = (One(0.0), Line::seconds(0.03, sr), Phase(0.0), Phase(0.0), 0.8f32, 0.7f32);
            Box::new(move |io| {
                let fast = io.on(0) || io.i(2, 0) > 1.0;
                let k = pole(800.0, sr);
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    let v = soft((x[0] + x[1]) * 0.1 * (1.0 + io.p[2] * 5.0)) * 5.0;
                    sh += (if fast { 6.7 } else { 0.8 } - sh) * 1.4 / sr;
                    sl += (if fast { 5.7 } else { 0.7 } - sl) * 0.5 / sr;
                    h.step(sh / sr);
                    l.step(sl / sr);
                    let low = split.lp(v, k);
                    d.push(v - low);
                    for c in 0..2 {
                        let a = h.0 + c as f32 * 0.3;
                        let horn = d.read((0.0022 + sin1(a) * 0.0009 * io.p[1]) * sr) * (1.0 + sin1(a + 0.25) * 0.45 * io.p[1]);
                        io.o(c, s, horn + low * (1.0 + sin1(l.0 + c as f32 * 0.25) * 0.3 * io.p[1]));
                    }
                }
                io.leds[0] = h.sin() * 0.5 + 0.5;
            })
        }),
        def("tremolo", "TREMOLO", Fx, "Shakes the loudness, in time or not, together or from side to side.", &[
            freq("RATE", 0.2, 20.0, 5.0), amt("DEPTH", 0.6).big(), amt("SIDES", 0.0), amt("HARD", 0.0), sw("SYNC", &["FREE", "1/4", "1/8", "1/8 T", "1/16"], 0), L, R, OL, OR,
        ], |mk| {
            let (inv, mut g) = (1.0 / mk.sr, [One(1.0); 2]);
            Box::new(move |io| for s in 0..BLOCK {
                let x = stereo(io, s);
                let sync = io.sw(4);
                let p = if sync > 0 && io.beat.playing { (io.beat_at(s) / [1.0, 0.5, 1.0 / 3.0, 0.25][sync - 1]).part() } else { io.mem[0] = (io.mem[0] + (io.p[0] * inv) as f64).part(); io.mem[0] } as f32;
                for c in 0..2 {
                    let w = sin1(p + 0.25 + c as f32 * 0.5 * io.p[2]);
                    let w = soft(w * (1.0 + io.p[3] * 20.0)) * mix(1.25, 1.0, io.p[3]).min(1.2);
                    io.o(c, s, x[c] * g[c].lp(1.0 - io.p[1] * (0.5 - 0.5 * w.clamp(-1.0, 1.0)), 0.05));
                }
            })
        }),
        def("vocoder", "VOCODER", Fx, "Gives one sound the mouth of another. A voice or drums into SPEECH, a fat chord into SYNTH.", &[
            amt("SHARP", 0.6), secs("FOLLOW", 0.002, 0.3, 0.02), att("SHIFT", 0.0), amt("HISS", 0.3), knob("LEVEL", 0.0, 4.0, 1.5), inp("SPEECH"), inp("SYNTH"), out("OUT"),
        ], |mk| {
            let sr = mk.sr;
            const N: usize = 16;
            let (mut a, mut b, mut v, mut n, mut hp) = ([[Svf::default(); 2]; N], [[Svf::default(); 2]; N], [0.0f32; N], Noise::new(mk.seed), One(0.0));
            let f: [f32; N] = std::array::from_fn(|n| 110.0 * (n as f32 * 0.4).two());
            let ga: [f32; N] = f.map(|f| svf_g(f, sr));
            Box::new(move |io| {
                let q = 0.7 - io.p[0] * 0.55;
                let (up, down) = (glide(io.p[1] * 0.3, sr), glide(io.p[1], sr));
                let gb = f.map(|f| svf_g(f * (io.p[2] * 1.2).two(), sr));
                for s in 0..BLOCK {
                    let (x, c) = (io.i(0, s), io.i(1, s));
                    let mut sum = 0.0;
                    for k in 0..N {
                        let first = a[k][0].run(x, ga[k], q).bp * q;
                        let e = a[k][1].run(first, ga[k], q).bp.abs() * q;
                        v[k] += (e - v[k]) * if e > v[k] { up } else { down };
                        let first = b[k][0].run(c, gb[k], q).bp * q;
                        sum += b[k][1].run(first, gb[k], q).bp * q * v[k] * 2.6;
                    }
                    let air = hp.hp(n.next(), 0.6) * v[N - 1] * io.p[3] * 6.0;
                    io.o(0, s, soft((sum + air) * io.p[4] * 0.2) * 5.5);
                }
            })
        }),
        def("widen", "WIDENER", Fx, "Makes mono into stereo and stereo into more.", &[amt("WIDE", 0.5).big(), L, R, OL, OR], |mk| {
            let sr = mk.sr;
            let (mut a, mut b) = (Line::seconds(0.03, sr), Line::seconds(0.03, sr));
            Box::new(move |io| for s in 0..BLOCK {
                let x = stereo(io, s);
                let (m, d) = ((x[0] + x[1]) * 0.5, (x[0] - x[1]) * 0.5);
                let v = b.allpass(a.allpass(m, 0.0113 * sr, 0.6), 0.0067 * sr, 0.6);
                let side = d * (1.0 + io.p[0]) + v * io.p[0] * 0.6;
                io.o(0, s, m + side);
                io.o(1, s, m - side);
            })
        }),
        def("looper", "LOOPER", Fx, "REC once to start, again to close the loop and hear it round and round; OVER adds another layer. Up to a minute. SNAP rounds it to whole bars.", &[
            BARS, led("REC", Tint::Red), led("PLAY", Tint::Green), push("REC"), push("OVER"), push("STOP"), push("CLEAR"), knob("LEVEL", 0.0, 1.5, 1.0), amt("KEEP", 1.0), sw("SPEED", &["1/2", "1", "2", "BACK"], 1), tog("SNAP", true), L, R, inp("REC"), OL, OR,
        ], |mk| {
            let (sr, reel) = (mk.sr, mk.reel.clone().unwrap_or_else(|| Reel::new(2, 1.0, mk.sr).into()));
            let (mut e, mut g, mut over) = ([Edge::default(); 5], One(0.0), One(0.0));
            // mem: 0 state (0 empty, 1 first take, 2 playing, 3 adding, 4 stopped), 1 place, 2 length
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let x = stereo(io, s);
                    let press = [e[0].rise(io.p[0] * 5.0) | e[4].rise(io.i(2, s)), e[1].rise(io.p[1] * 5.0), e[2].rise(io.p[2] * 5.0), e[3].rise(io.p[3] * 5.0)];
                    let mut st = io.mem[0] as u8;
                    if press[0] {
                        st = match st {
                            0 => { io.mem[1] = 0.0; 1 }
                            1 => {
                                let bar = 240.0 / io.beat.bpm as f64 * sr as f64;
                                let len = if io.on(7) { ((io.mem[1] / bar).near().max(1.0) * bar).min(reel.frames as f64) } else { io.mem[1].max(64.0) };
                                io.mem[2] = len;
                                io.mem[1] %= len;
                                2
                            }
                            2 => 3,
                            _ => 2,
                        }
                    }
                    if press[1] { st = match st { 2 | 4 => 3, 3 => 2, other => other } }
                    if press[2] && st > 1 { st = if st == 4 { 2 } else { 4 }; if st == 2 { io.mem[1] = 0.0 } }
                    if press[3] { st = 0; io.mem[2] = 0.0 }
                    io.mem[0] = st as f64;
                    let mut y = [0.0; 2];
                    let len = io.mem[2];
                    if st == 1 {
                        let at = io.mem[1] as usize;
                        for c in 0..2 { reel.put(c, at, x[c]) }
                        io.mem[1] += 1.0;
                        if io.mem[1] as usize >= reel.frames { io.mem[2] = reel.frames as f64; io.mem[1] = 0.0; io.mem[0] = 2.0 }
                    }
                    let on = g.lp((st == 2 || st == 3) as u8 as f32, 0.002);
                    let rec = over.lp((st == 3) as u8 as f32, 0.002);
                    if len > 0.0 && on > 1e-4 {
                        let at = io.mem[1];
                        let take = (reel.used[0].load(std::sync::atomic::Ordering::Relaxed) as f64).max(1.0);
                        for c in 0..2 {
                            // The seam is crossed gently.
                            let edge = (at.min(len - at) / 200.0).clamp(0.0, 1.0) as f32;
                            y[c] = if at < take { reel.at(c, at) } else { 0.0 } * edge;
                            if rec > 1e-3 { let i = at as usize; reel.put(c, i, mix(reel.get(c, i), reel.get(c, i) * io.p[5] + x[c], rec)) }
                        }
                        let step = [0.5, 1.0, 2.0, -1.0][io.sw(6)];
                        io.mem[1] = (at + step).rem_euclid(len);
                    }
                    for c in 0..2 { io.o(c, s, x[c] + y[c] * on * io.p[4]) }
                }
                io.leds[0] = (io.mem[0] == 1.0 || io.mem[0] == 3.0) as u8 as f32;
                io.leds[1] = (io.mem[0] == 2.0 || io.mem[0] == 3.0) as u8 as f32;
                let at = if io.mem[2] > 0.0 { io.mem[1] / io.mem[2] } else { io.mem[1] / reel.frames as f64 };
                for n in 0..crate::SCREEN { io.screen[n] = if (n as f64) < at * 128.0 { 0.9 } else { 0.12 } }
            })
        }).tape(2, 62.0),
        def("sampler", "SAMPLER", Fx, "Hold REC and play something into it, then play that back at any pitch. START and END cut it; LOOP keeps it going.", &[
            BARS, led("REC", Tint::Red), led("PLAY", Tint::Green), push("REC"), push("PLAY"), semi("TUNE", 24.0), amt("START", 0.0), amt("END", 1.0), secs("FADE", 0.002, 4.0, 0.02), tog("LOOP", false), tog("BACKWARD", false), inp("IN"), inp("REC"), inp("PLAY"), inp("PITCH"), inp("START"), out("OUT"),
        ], |mk| {
            let (sr, reel) = (mk.sr, mk.reel.clone().unwrap_or_else(|| Reel::new(1, 1.0, mk.sr).into()));
            let (mut e, mut v, mut going, mut old, mut fade) = ([Edge::default(); 2], One(0.0), false, 0.0f32, 0.0f32);
            Box::new(move |io| {
                let len = io.mem[2];
                for s in 0..BLOCK {
                    if e[0].rise(io.p[0] * 5.0 + io.i(1, s)) { reel.erase(0); io.mem[1] = 0.0; going = false }
                    if e[0].high() {
                        reel.put(0, io.mem[1] as usize, io.i(0, s));
                        io.mem[1] += 1.0;
                        io.mem[2] = io.mem[1].min(reel.frames as f64);
                        continue;
                    }
                    let a = ((io.p[3] + io.i(4, s) * 0.1).clamp(0.0, 0.99) as f64) * len;
                    let b = (io.p[4] as f64 * len).max(a + 64.0).min(len);
                    if e[1].rise(io.p[1] * 5.0 + io.i(2, s)) { going = true; fade = old; io.mem[0] = if io.on(7) { b - 1.0 } else { a } }
                    let held = e[1].high() || !io.on(6);
                    let g = v.lp((going && held) as u8 as f32, if held { 0.02 } else { glide(io.p[5], sr) });
                    let mut y = 0.0;
                    if going && len > 64.0 {
                        let at = io.mem[0];
                        let near = ((at - a).min(b - at) / 80.0).clamp(0.0, 1.0) as f32;
                        y = reel.at(0, at) * near * g;
                        let step = (io.i(3, s) + io.p[2] / 12.0).clamp(-4.0, 4.0).two() as f64;
                        io.mem[0] += if io.on(7) { -step } else { step };
                        if io.mem[0] >= b || io.mem[0] < a { if io.on(6) { io.mem[0] = if io.on(7) { b - 1.0 } else { a } } else { going = false } }
                    }
                    fade *= 0.99;
                    old = y + fade;
                    io.o(0, s, old);
                }
                io.leds[0] = e[0].high() as u8 as f32;
                io.leds[1] = going as u8 as f32;
                let at = if len > 0.0 { (io.mem[if e[0].high() { 1 } else { 0 }] / len.max(1.0) * 128.0) as usize } else { 0 };
                for n in 0..crate::SCREEN { let u = n as f32 / 128.0; io.screen[n] = if len <= 0.0 { 0.05 } else if n == at { 1.0 } else if u >= io.p[3] && u <= io.p[4] { 0.5 } else { 0.1 } }
            })
        }).tape(1, 30.0),
    ]
}
