//! Nineteen-inch studio gear: what holds the loud down, tone, warmth and tools of the trade.
//! 0 dB is five volts, about as loud as things leave an oscillator.

use super::kit::*;

pub(super) const L: Ctl = inp("LEFT");
pub(super) const R: Ctl = inp("RIGHT");
pub(super) const OL: Ctl = out("LEFT");
pub(super) const OR: Ctl = out("RIGHT");
pub(super) const KEY: Ctl = inp("KEY");
pub(super) const ON: Ctl = tog("ON", true);
pub(super) const VU: Ctl = Ctl::Screen(Show::Needle);
pub(super) const VUS: Ctl = Ctl::Screen(Show::Needles);

pub(super) fn db(name: &'static str, min: f32, max: f32, def: f32) -> Ctl {
    knob(name, min, max, def).unit("dB")
}

/// Volts to decibels, 0 at five volts.
#[inline]
pub(super) fn level(volts: f32) -> f32 {
    6.020_6 * log2((volts.abs() * 0.2).max(1e-5))
}
#[inline]
pub(super) fn gain(db: f32) -> f32 {
    (db * 0.166_096_4).two()
}

/// A stereo box: `f` makes the new sound from the old. Its first setting is always ON, and
/// switching that is a crossfade, so A and B can be compared without a click.
pub(super) fn stereo(mk: &Make, mut f: impl FnMut(&mut Io, usize, [f32; 2]) -> [f32; 2] + Send + 'static) -> Run {
    let (mut on, k) = (One(1.0), glide(0.008, mk.sr));
    Box::new(move |io| {
        for s in 0..BLOCK {
            let x = [io.i(0, s), io.or(1, s, io.i(0, s))];
            // (However far the knobs are turned up, no more than a hundred volts of it.)
            let y = f(io, s, x).map(|y| soft(y * 0.01) * 100.0);
            let a = on.lp(io.p[0], k);
            io.o(0, s, mix(x[0], y[0], a));
            io.o(1, s, mix(x[1], y[1], a));
        }
    })
}

/// Where a loudness meter stands at a level in dB, and one of how much is taken away.
#[inline]
pub(super) fn needle(db: f32) -> f32 {
    ((db + 30.0) / 36.0).clamp(0.0, 1.0)
}

/// Follows how much too loud something is and says by how much to turn it down.
#[derive(Clone, Copy, Default)]
pub(super) struct Hold {
    pub down: f32,
    slow: f32,
}

impl Hold {
    /// `ratio` 1 and up; `knee` in dB; `a` and `r` are steps from [`glide`]. Returns dB, 0 or less.
    #[inline]
    pub fn run(&mut self, loud: f32, threshold: f32, ratio: f32, knee: f32, a: f32, r: f32) -> f32 {
        let over = loud - threshold;
        let over = if over < -knee { 0.0 } else if over < knee { (over + knee) * (over + knee) / (4.0 * knee.max(0.01)) } else { over };
        let want = -over * (1.0 - 1.0 / ratio);
        self.down += (want - self.down) * if want < self.down { a } else { r };
        self.down
    }
    /// The same, letting go quickly after a hit and slowly after a long loud part.
    #[inline]
    pub fn auto(&mut self, loud: f32, threshold: f32, ratio: f32, knee: f32, a: f32, sr: f32) -> f32 {
        let held = self.slow;
        let d = self.run(loud, threshold, ratio, knee, a, if self.down < held { glide(0.08, sr) } else { glide(1.4, sr) });
        self.slow += (d - self.slow) * glide(0.9, sr);
        d
    }
}

/// Low and high shelves and a bell, each side its own.
#[derive(Clone, Copy, Default)]
pub(super) struct Tone([Svf; 2]);

#[derive(Clone, Copy)]
pub(super) enum Curve {
    Low,
    High,
    Bell,
}

impl Tone {
    /// `g` from [`svf_g`], `more` is gain minus 1, `k` how wide (2 wide, 0.3 narrow).
    #[inline]
    pub fn run(&mut self, x: [f32; 2], kind: Curve, g: f32, more: f32, k: f32) -> [f32; 2] {
        std::array::from_fn(|c| {
            let b = self.0[c].run(x[c], g, k);
            x[c] + more * match kind { Curve::Low => b.lp, Curve::High => b.hp, Curve::Bell => b.bp * k }
        })
    }
    #[inline]
    pub fn cut(&mut self, x: [f32; 2], g: f32) -> [f32; 2] {
        std::array::from_fn(|c| self.0[c].run(x[c], g, 1.4).hp)
    }
}

/// Loudest of both, or what the key says.
#[inline]
fn listen(io: &Io, n: usize, s: usize, x: [f32; 2]) -> f32 {
    if io.has(n) { io.i(n, s).abs() } else { x[0].abs().max(x[1].abs()) }
}

fn meter(io: &mut Io, down: f32) {
    io.screen[0] = (1.0 + down / 20.0).clamp(0.0, 1.0);
}

pub fn all() -> Vec<Def> {
    let mut graph: Vec<Ctl> = vec![ON];
    graph.extend(["31", "62", "125", "250", "500", "1K", "2K", "4K", "8K", "16K"].map(|name| Ctl::Slider { name, min: -12.0, max: 12.0, def: 0.0, unit: "dB" }));
    graph.extend([db("LEVEL", -12.0, 12.0, 0.0), L, R, OL, OR]);
    let mut four: Vec<Ctl> = vec![ON, freq("LOW CUT", 16.0, 400.0, 16.0)];
    four.extend([freq("LOW", 30.0, 400.0, 100.0), db("LOW +", -15.0, 15.0, 0.0), freq("LO MID", 120.0, 2000.0, 400.0), db("LO MID +", -15.0, 15.0, 0.0), amt("LO WIDTH", 0.5), freq("HI MID", 600.0, 8000.0, 2500.0), db("HI MID +", -15.0, 15.0, 0.0), amt("HI WIDTH", 0.5), freq("HIGH", 2500.0, 16_000.0, 9000.0), db("HIGH +", -15.0, 15.0, 0.0), db("LEVEL", -12.0, 12.0, 0.0), L, R, OL, OR]);
    vec![
        def("u_bus", "BUS COMPRESSOR", Studio, "Glue for a whole mix: put everything through it and look for two or three dB on the needle. A kick in KEY makes everything pump; LOW CUT keeps the bass from doing it.", &[
            VU, ON, db("THRESHOLD", -36.0, 6.0, -14.0).big(), sw("RATIO", &["1.5:1", "2:1", "4:1", "10:1"], 1), sw("ATTACK", &["0.1 MS", "1 MS", "3 MS", "10 MS", "30 MS"], 3), sw("RELEASE", &["0.1 S", "0.3 S", "0.6 S", "1.2 S", "AUTO"], 4), freq("LOW CUT", 16.0, 500.0, 60.0), db("MAKE UP", 0.0, 18.0, 2.0), amt("MIX", 1.0), L, R, KEY, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut h, mut hp) = (Hold::default(), One(0.0));
            stereo(mk, move |io, s, x| {
                let a = glide([0.0001, 0.001, 0.003, 0.01, 0.03][io.sw(3)], sr);
                let key = hp.hp(if io.has(2) { io.i(2, s) } else { let m = x[0] + x[1]; m * 0.5 + (x[0] - x[1]) * 0.35 }, pole(io.p[5], sr));
                let (t, ratio) = (io.p[1], [1.5, 2.0, 4.0, 10.0][io.sw(2)]);
                let d = if io.sw(4) == 4 { h.auto(level(key), t, ratio, 4.0, a, sr) } else { h.run(level(key), t, ratio, 4.0, a, glide([0.1, 0.3, 0.6, 1.2][io.sw(4)], sr)) };
                if s == 0 { meter(io, d) }
                let g = gain(d + io.p[6]);
                x.map(|x| mix(x, soft(x * g * 0.1) * 10.0, io.p[7]))
            })
        }).unit(2),
        def("u_fast", "FAST COMPRESSOR", Studio, "Grabs before you hear it. INPUT pushes sound into it, OUTPUT brings it back. Wonderful on drums and voices; ALL is rude on purpose.", &[
            VU, ON, db("INPUT", 0.0, 40.0, 16.0).big(), db("OUTPUT", -30.0, 6.0, -10.0).big(), secs("ATTACK", 0.000_02, 0.003, 0.0004), secs("RELEASE", 0.04, 1.2, 0.18), sw("RATIO", &["4", "8", "12", "20", "ALL"], 0), L, R, KEY, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let mut h = Hold::default();
            stereo(mk, move |io, s, x| {
                let push = gain(io.p[1]);
                let all = io.sw(5) == 4;
                let d = h.run(level(listen(io, 2, s, x) * push), if all { -16.0 } else { -10.0 }, [4.0, 8.0, 12.0, 20.0, 40.0][io.sw(5)], 2.0, glide(io.p[3], sr), glide(io.p[4], sr));
                if s == 0 { meter(io, d) }
                let g = push * gain(d);
                let hot = if all { 0.35 } else { 0.1 };
                x.map(|x| soft(x * g * hot) / hot * gain(io.p[2]))
            })
        }).unit(2),
        def("u_light", "LIGHT LEVELLER", Studio, "A lamp shines on a cell that turns the sound down: slow, kind, and there is nothing to get wrong. Two knobs. For voices, bass and tired ears.", &[
            VU, ON, amt("LESS", 0.45).big(), db("GAIN", 0.0, 30.0, 6.0).big(), sw("MODE", &["LEVEL", "LIMIT"], 0), amt("GLOW", 0.3), L, R, KEY, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut h, mut cell) = (Hold::default(), One(0.0));
            stereo(mk, move |io, s, x| {
                let ratio = if io.sw(3) == 1 { 12.0 } else { 3.2 };
                // (The longer it has been bright the slower the cell forgets.)
                let d = h.run(level(listen(io, 2, s, x)), 4.0 - io.p[1] * 40.0, ratio, 8.0, glide(0.012, sr), glide(0.06 + cell.0 * 0.25, sr));
                cell.lp(-d, glide(0.8, sr));
                if s == 0 { meter(io, d) }
                let g = gain(d + io.p[2]);
                let w = 0.04 + io.p[4] * 0.16;
                x.map(|x| { let y = x * g; soft(y * w + w * 0.6) / w - soft(w * 0.6) / w })
            })
        }).unit(2),
        def("u_mu", "WARM VALVE COMPRESSOR", Studio, "Twelve valves that lean on the sound the more it leans on them. Makes a mix sound like a record. TIME one is quick, six is a whole song.", &[
            VUS, ON, db("INPUT", -12.0, 24.0, 6.0).big(), db("THRESHOLD", -36.0, 6.0, -12.0).big(), db("OUTPUT", -18.0, 12.0, -3.0).big(), sw("TIME", &["ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX"], 1), amt("HEAT", 0.4), sw("LINK", &["APART", "BOTH"], 1), L, R, KEY, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut h, mut dc) = ([Hold::default(); 2], [Dc::default(); 2]);
            stereo(mk, move |io, s, x| {
                let push = gain(io.p[1]);
                let x = x.map(|x| x * push);
                let (a, r) = [(0.0002, 0.3), (0.0004, 0.8), (0.0008, 2.0), (0.003, 5.0), (0.002, 1.2), (0.006, 9.0)][io.sw(4)];
                let both = x[0].abs().max(x[1].abs());
                std::array::from_fn(|c| {
                    let loud = level(if io.has(2) { io.i(2, s) } else if io.sw(6) == 1 { both } else { x[c] });
                    // (More of it the harder it is pushed, up to ten to one.)
                    let ratio = (1.6 + (loud - io.p[2]).max(0.0) * 0.22).min(10.0);
                    let d = h[c].run(loud, io.p[2], ratio, 6.0, glide(a, sr), glide(r, sr));
                    if s == 0 { io.screen[c] = (1.0 + d / 20.0).clamp(0.0, 1.0) }
                    let w = 0.06 + io.p[5] * 0.14;
                    dc[c].run(soft(x[c] * gain(d) * w + 0.22) / w) * gain(io.p[3]) * 1.08
                })
            })
        }).unit(3),
        def("u_twin", "TWIN COMPRESSOR", Studio, "Two of them for the price of one, each with a KEY of its own: a kick into KEY 1 and the bass ducks out of its way.", &[
            led("1", Tint::Red), led("2", Tint::Red), ON, db("LEVEL 1", -40.0, 6.0, -18.0), knob("RATIO 1", 1.0, 20.0, 4.0), db("GAIN 1", 0.0, 18.0, 3.0), db("LEVEL 2", -40.0, 6.0, -18.0), knob("RATIO 2", 1.0, 20.0, 4.0), db("GAIN 2", 0.0, 18.0, 3.0), sw("SPEED", &["FAST", "MIDDLE", "SLOW"], 1), inp("IN 1"), inp("IN 2"), inp("KEY 1"), inp("KEY 2"), out("OUT 1"), out("OUT 2"),
        ], |mk| {
            let sr = mk.sr;
            let mut h = [Hold::default(); 2];
            stereo(mk, move |io, s, x| {
                let (a, r) = [(0.0005, 0.08), (0.006, 0.2), (0.02, 0.7)][io.sw(7)];
                std::array::from_fn(|c| {
                    let q = 1 + c * 3;
                    let d = h[c].run(level(io.or(2 + c, s, x[c])), io.p[q], io.p[q + 1], 3.0, glide(a, sr), glide(r, sr));
                    if s == 0 { io.led(c, -d / 12.0) }
                    x[c] * gain(d + io.p[q + 2])
                })
            })
        }).unit(1),
        def("u_bands", "THREE-BAND COMPRESSOR", Studio, "Splits the sound in three and holds each part by itself, so the bass can no longer push the cymbals around. The last word on a whole mix.", &[
            BARS, ON, freq("LOW/MID", 60.0, 800.0, 200.0), freq("MID/HIGH", 1000.0, 10_000.0, 3000.0), db("LOW", -40.0, 6.0, -16.0), db("MID", -40.0, 6.0, -18.0), db("HIGH", -40.0, 6.0, -22.0), knob("RATIO", 1.0, 12.0, 3.0), amt("SPEED", 0.5), db("LOW +", -12.0, 12.0, 2.0), db("MID +", -12.0, 12.0, 2.0), db("HIGH +", -12.0, 12.0, 2.0), L, R, KEY, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut f, mut h) = ([[Svf::default(); 4]; 2], [Hold::default(); 3]);
            stereo(mk, move |io, s, x| {
                let (g1, g2) = (svf_g(io.p[1], sr), svf_g(io.p[2], sr));
                let bands: [[f32; 3]; 2] = std::array::from_fn(|c| {
                    let a = f[c][0].run(x[c], g1, 1.4);
                    let rest = x[c] - a.lp;
                    let b = f[c][1].run(rest, g2, 1.4);
                    [a.lp, rest - b.hp, b.hp]
                });
                let fast = (1.0 - io.p[7]) * 3.0;
                let mut y = [0.0; 2];
                for n in 0..3 {
                    let slow = [3.0, 1.0, 0.4][n] * fast.two();
                    let loud = level(if io.has(2) { io.i(2, s) } else { bands[0][n].abs().max(bands[1][n].abs()) });
                    let d = h[n].run(loud, io.p[3 + n], io.p[6], 4.0, glide(0.003 * slow, sr), glide(0.05 * slow, sr));
                    let g = gain(d + io.p[8 + n]);
                    for c in 0..2 { y[c] += bands[c][n] * g }
                    if s == 0 { let v = 1.0 + d / 24.0; for x in 0..38 { io.screen[n * 43 + 3 + x] = v } }
                }
                y
            })
        }).unit(2),
        def("u_ess", "ESS TAMER", Studio, "Finds the sharp S in a voice, or a hat that hurts, and holds down only that.", &[
            led("ESS", Tint::Amber), ON, freq("WHERE", 2000.0, 12_000.0, 6000.0), amt("LESS", 0.5), db("MOST", 2.0, 24.0, 10.0), sw("HEAR", &["ALL", "ONLY S"], 0), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut f, mut h) = ([Svf::default(); 2], Hold::default());
            stereo(mk, move |io, s, x| {
                let g = svf_g(io.p[1], sr);
                let hi: [f32; 2] = std::array::from_fn(|c| f[c].run(x[c], g, 1.0).hp);
                let d = h.run(level(hi[0].abs().max(hi[1].abs())), -8.0 - io.p[2] * 36.0, 8.0, 3.0, glide(0.0006, sr), glide(0.05, sr)).max(-io.p[3]);
                if s == 0 { io.led(0, -d / 10.0) }
                let less = gain(d) - 1.0;
                std::array::from_fn(|c| if io.on(4) { hi[c] } else { x[c] + hi[c] * less })
            })
        }).unit(1),
        def("u_gate", "TWO GATES", Studio, "Shut until it is loud enough. Takes the ring off drums and the hum off amps; a rhythm in KEY chops anything into it.", &[
            led("1", Tint::Green), led("2", Tint::Green), ON, db("OPEN 1", -60.0, 6.0, -32.0), secs("HOLD 1", 0.005, 1.0, 0.06), secs("CLOSE 1", 0.005, 2.0, 0.12), db("OPEN 2", -60.0, 6.0, -32.0), secs("HOLD 2", 0.005, 1.0, 0.06), secs("CLOSE 2", 0.005, 2.0, 0.12), db("SHUT", -80.0, 0.0, -80.0), inp("IN 1"), inp("IN 2"), inp("KEY 1"), inp("KEY 2"), out("OUT 1"), out("OUT 2"),
        ], |mk| {
            let sr = mk.sr;
            let (mut g, mut wait) = ([0.0f32; 2], [0.0f32; 2]);
            stereo(mk, move |io, s, x| std::array::from_fn(|c| {
                let q = 1 + c * 3;
                let loud = level(io.or(2 + c, s, x[c]));
                // (Closes a little lower than it opens, so it never chatters.)
                if loud > io.p[q] - if wait[c] > 0.0 { 4.0 } else { 0.0 } { wait[c] = io.p[q + 1] } else { wait[c] -= 1.0 / sr }
                let open = wait[c] > 0.0;
                g[c] += (open as u8 as f32 - g[c]) * if open { glide(0.0008, sr) } else { glide(io.p[q + 2] * 0.5, sr) };
                if s == 0 { io.led(c, g[c]) }
                x[c] * mix(if io.p[7] <= -79.5 { 0.0 } else { gain(io.p[7]) }, 1.0, g[c])
            }))
        }).unit(1),
        def("u_wall", "BRICK WALL", Studio, "Looks ahead, so nothing gets past CEILING. Push INPUT until it is as loud as you dare. Last in line, before the recorder.", &[
            led("LIMIT", Tint::Red), led("HOT", Tint::Amber), ON, db("INPUT", 0.0, 24.0, 3.0), db("CEILING", -24.0, 0.0, -1.0), secs("RELEASE", 0.01, 1.0, 0.12), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut line, mut g, mut held, mut wait) = ([Line::seconds(0.01, sr), Line::seconds(0.01, sr)], One(1.0), 1.0f32, 0.0f32);
            stereo(mk, move |io, s, x| {
                let (push, top) = (gain(io.p[1]), 5.0 * gain(io.p[2]));
                let x = x.map(|x| x * push);
                let want = (top / x[0].abs().max(x[1].abs()).max(1e-3)).min(1.0);
                if want <= held { held = want; wait = 0.006 } else if wait > 0.0 { wait -= 1.0 / sr } else { held += (want - held) * glide(io.p[3], sr) }
                let a = g.lp(held, glide(0.0011, sr));
                if s == 0 { io.led(0, (1.0 - a) * 3.0); io.led(1, ((1.0 - a) - 0.4) * 3.0) }
                std::array::from_fn(|c| { let old = line[c].read(0.005 * sr); line[c].push(x[c]); (old * a).clamp(-top, top) })
            })
        }).unit(1),
        def("u_punch", "PUNCH & TAIL", Studio, "More or less of the hit, more or less of what follows it, however loud it is. A dead drum gets a room, a boomy one gets none.", &[
            led("PUNCH", Tint::Red), led("TAIL", Tint::Cyan), ON, att("PUNCH", 0.4), att("TAIL", 0.0), db("LEVEL", -12.0, 12.0, 0.0), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let mut e = [One(0.0); 4];
            let follow = |e: &mut One, v: f32, a: f32, r: f32| { let k = if v > e.0 { a } else { r }; e.lp(v, k) };
            stereo(mk, move |io, s, x| {
                let v = x[0].abs().max(x[1].abs());
                let fast = follow(&mut e[0], v, glide(0.0008, sr), glide(0.03, sr));
                let slow = follow(&mut e[1], v, glide(0.025, sr), glide(0.03, sr));
                let long = follow(&mut e[2], v, glide(0.002, sr), glide(0.35, sr));
                let hit = ((fast - slow) / (fast + 0.05)).clamp(0.0, 1.0);
                let tail = ((long - fast) / (long + 0.05)).clamp(0.0, 1.0);
                if s == 0 { io.led(0, hit); io.led(1, tail) }
                let g = e[3].lp(gain(hit * io.p[1] * 15.0 + tail * io.p[2] * 18.0 + io.p[3]), glide(0.0006, sr));
                x.map(|x| x * g)
            })
        }).unit(1),
        def("u_pump", "PUMP", Studio, "Ducks everything in time, with no kick needed: EVERY says how often. Or give it one in KEY and it follows that.", &[
            led("DOWN", Tint::Violet), ON, amt("DEPTH", 0.7), sw("EVERY", &["1/4", "1/2", "1/8", "BAR"], 0), amt("LENGTH", 0.6), amt("SHAPE", 0.4), L, R, KEY, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut e, mut t, mut g) = (Edge::default(), 9.0f32, One(1.0));
            stereo(mk, move |io, s, x| {
                let every = [1.0, 2.0, 0.5, 4.0][io.sw(2)];
                let long = every * 60.0 / io.beat.bpm;
                if io.has(2) { if e.rise(io.i(2, s)) { t = 0.0 } t += 1.0 / sr } else { t = if io.beat.playing { (io.beat_at(s) / every as f64).part() as f32 * long } else { 9.0 } }
                let up = (t / (long * (0.15 + io.p[3] * 0.85))).min(1.0);
                let v = g.lp(1.0 - io.p[1] * (1.0 - up.powf(0.5 + io.p[4] * 3.0)), glide(0.002, sr));
                if s == 0 { io.led(0, 1.0 - v) }
                x.map(|x| x * v)
            })
        }).unit(1),
        def("u_eq", "FOUR-BAND EQ", Studio, "The surgeon's one: find it, set how wide, take it out or bring it up.", &four, |mk| {
            let sr = mk.sr;
            let mut f = [Tone::default(); 5];
            stereo(mk, move |io, _, x| {
                let w = |v: f32| 1.9 - v.clamp(0.0, 1.0) * 1.65;
                let x = f[0].cut(x, svf_g(io.p[1], sr));
                let x = f[1].run(x, Curve::Low, svf_g(io.p[2], sr), gain(io.p[3]) - 1.0, 1.4);
                let x = f[2].run(x, Curve::Bell, svf_g(io.p[4], sr), gain(io.p[5]) - 1.0, w(1.0 - io.p[6]));
                let x = f[3].run(x, Curve::Bell, svf_g(io.p[7], sr), gain(io.p[8]) - 1.0, w(1.0 - io.p[9]));
                let x = f[4].run(x, Curve::High, svf_g(io.p[10], sr), gain(io.p[11]) - 1.0, 1.4);
                x.map(|x| x * gain(io.p[12]))
            })
        }).unit(2),
        def("u_air", "BOOST & CUT EQ", Studio, "Big old knobs and valves. Boost and cut the same low note at once: it should cancel out and it does not, and that is the trick.", &[
            ON, sw("LOW", &["20 HZ", "30 HZ", "60 HZ", "100 HZ"], 2), amt("LOW BOOST", 0.0).big(), amt("LOW CUT", 0.0).big(), sw("HIGH", &["3K", "5K", "8K", "10K", "12K", "16K"], 3), amt("HIGH BOOST", 0.0).big(), amt("SHARP", 0.4), sw("CUT AT", &["5K", "10K", "20K"], 1), amt("HIGH CUT", 0.0), amt("VALVE", 0.3), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let mut f = [Tone::default(); 4];
            stereo(mk, move |io, _, x| {
                let low = [20.0, 30.0, 60.0, 100.0][io.sw(1)];
                let x = f[0].run(x, Curve::Low, svf_g(low * 1.3, sr), gain(io.p[2] * 13.0) - 1.0, 1.6);
                // (The cut sits higher than the boost: together they leave a dip above a hill.)
                let x = f[1].run(x, Curve::Low, svf_g(low * 3.2, sr), gain(io.p[3] * -15.0) - 1.0, 1.9);
                let x = f[2].run(x, Curve::Bell, svf_g([3000.0, 5000.0, 8000.0, 10_000.0, 12_000.0, 16_000.0][io.sw(4)], sr), gain(io.p[5] * 14.0) - 1.0, 1.9 - io.p[6] * 1.4);
                let x = f[3].run(x, Curve::High, svf_g([5000.0, 10_000.0, 18_000.0][io.sw(7)], sr), gain(io.p[8] * -16.0) - 1.0, 1.4);
                let w = 0.03 + io.p[9] * io.p[9] * 0.2;
                x.map(|x| (soft(x * w + w) - soft(w)) / w)
            })
        }).unit(3),
        def("u_ten", "TEN-BAND EQ", Studio, "Draw the tone you want with your finger.", &graph, |mk| {
            let sr = mk.sr;
            let mut f = [Tone::default(); 10];
            let g: [f32; 10] = std::array::from_fn(|n| svf_g(31.25 * (n as f32).two(), sr));
            stereo(mk, move |io, _, mut x| {
                for n in 0..10 { if io.p[1 + n].abs() > 0.01 { x = f[n].run(x, Curve::Bell, g[n], gain(io.p[1 + n]) - 1.0, 1.3) } }
                x.map(|x| x * gain(io.p[11]))
            })
        }).unit(3),
        def("u_sweep", "SWEEP FILTER", Studio, "One knob: left takes the top away, right the bottom. Everybody grabs it at the big moment.", &[
            led("LOW", Tint::Blue), led("HIGH", Tint::Red), ON, att("SWEEP", 0.0).big(), amt("PEAK", 0.3), inp("SWEEP"), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut a, mut b) = ([Svf::default(); 2], [Svf::default(); 2]);
            // (Inputs count in the order they are listed: the voltage is first, so sound is 1 and 2.)
            let (mut on, k) = (One(1.0), glide(0.008, sr));
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let x = [io.i(1, s), io.or(2, s, io.i(1, s))];
                    let v = (io.p[1] + io.i(0, s) * 0.2).clamp(-1.0, 1.0);
                    let q = 1.4 - io.p[2] * 1.15;
                    let (lo, hi) = (svf_g(20_000.0 * (v.min(0.0) * 8.5).two(), sr), svf_g(16.0 * (v.max(0.0) * 9.2).two(), sr));
                    let m = on.lp(io.p[0], k);
                    for c in 0..2 {
                        let y = a[c].run(x[c], lo, if v < -0.02 { q } else { 1.4 }).lp;
                        let y = b[c].run(y, hi, if v > 0.02 { q } else { 1.4 }).hp;
                        io.o(c, s, mix(x[c], y, m));
                    }
                    if s == 0 { io.led(0, (-v).max(0.0)); io.led(1, v.max(0.0)) }
                }
            })
        }).unit(2),
        def("u_spark", "SPARKLE & WEIGHT", Studio, "Adds overtones that were never there: air on top, weight below. A little goes a long way; take it out after an hour and be surprised.", &[
            led("AIR", Tint::White), led("BIG", Tint::Amber), ON, freq("AIR FROM", 1500.0, 10_000.0, 4000.0), amt("AIR", 0.35), freq("BIG BELOW", 50.0, 200.0, 100.0), amt("BIG", 0.25), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let mut f = [[Svf::default(); 4]; 2];
            stereo(mk, move |io, s, x| {
                let (gh, gl) = (svf_g(io.p[1], sr), svf_g(io.p[3], sr));
                let mut lit = [0.0f32; 2];
                let y = std::array::from_fn(|c| {
                    let hi = f[c][0].run(x[c], gh, 1.2).hp;
                    let air = f[c][1].run(soft(hi * 0.9 + 0.35) * 2.6 + hi, gh, 1.2).hp * io.p[2];
                    let lo = f[c][2].run(x[c], gl, 1.2).lp;
                    let big = f[c][3].run(soft(lo * 0.55 + 0.4) * 4.0 - soft(0.4) * 4.0 + lo * 0.5, svf_g(io.p[3] * 3.0, sr), 1.4).lp * io.p[4];
                    lit = [air, big];
                    x[c] + air * 0.7 + big * 0.8
                });
                if s == 0 { io.led(0, lit[0] * 0.5); io.led(1, lit[1] * 0.3) }
                y
            })
        }).unit(1),
        def("u_wide", "WIDE & DEEP", Studio, "Pulls left and right apart, or together, and keeps the bass in the middle where the floor is.", &[
            led("WIDE", Tint::Cyan), ON, knob("WIDTH", 0.0, 2.0, 1.3).unit(""), freq("MONO BELOW", 16.0, 400.0, 120.0), amt("SPREAD", 0.0), att("BALANCE", 0.0), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut lo, mut line) = (Svf::default(), Line::seconds(0.03, sr));
            stereo(mk, move |io, s, x| {
                let (m, d) = ((x[0] + x[1]) * 0.5, (x[0] - x[1]) * 0.5);
                line.push(m);
                // (What is the same on both sides gets a little of its own past, one way left, the other way right.)
                let d = d * io.p[1] + (line.read(0.0113 * sr) - line.read(0.0191 * sr)) * 0.4 * io.p[3];
                let d = lo.run(d, svf_g(io.p[2], sr), 1.4).hp;
                if s == 0 { io.led(0, d * 0.4) }
                let b = io.p[4];
                [(m + d) * (1.0 - b).min(1.0), (m - d) * (1.0 + b).min(1.0)]
            })
        }).unit(1),
        def("u_pre", "VALVE PREAMP", Studio, "Two channels of iron and glass. Turn GAIN up and OUTPUT down until it starts to sing.", &[
            VUS, ON, db("GAIN 1", -6.0, 36.0, 6.0).big(), db("OUTPUT 1", -30.0, 6.0, -4.0), db("GAIN 2", -6.0, 36.0, 6.0).big(), db("OUTPUT 2", -30.0, 6.0, -4.0), sw("LOW CUT", &["OFF", "80 HZ", "160 HZ"], 0), sw("FEEL", &["CLEAN", "WARM", "ANGRY"], 1), inp("IN 1"), inp("IN 2"), out("OUT 1"), out("OUT 2"),
        ], |mk| {
            let sr = mk.sr;
            let (mut hp, mut dc, mut lp, mut v) = ([Svf::default(); 2], [Dc::default(); 2], [One(0.0); 2], [One(0.0); 2]);
            let ks = glide(0.12, sr);
            stereo(mk, move |io, s, x| std::array::from_fn(|c| {
                let cut = io.sw(5);
                let y = if cut > 0 { hp[c].run(x[c], svf_g([80.0, 160.0][cut - 1], sr), 1.4).hp } else { x[c] };
                let (w, lean) = [(0.05, 0.05), (0.13, 0.3), (0.3, 0.45)][io.sw(6)];
                let y = soft(y * gain(io.p[1 + c * 2]) * w + lean) / w;
                let y = lp[c].lp(dc[c].run(if io.sw(6) == 2 { soft(y * 0.3) / 0.3 } else { y }), pole(17_000.0 - io.sw(6) as f32 * 3500.0, sr)) * gain(io.p[2 + c * 2]);
                let m = v[c].lp(y.abs(), ks);
                if s == 0 { io.screen[c] = needle(level(m * 1.6)) }
                y
            }))
        }).unit(2),
        def("u_strip", "CHANNEL STRIP", Studio, "All a voice needs, in the order it needs it: drive, a gate, a compressor, tone. One of these and you can start.", &[
            VU, ON, db("DRIVE", 0.0, 30.0, 4.0), freq("LOW CUT", 16.0, 400.0, 60.0), db("GATE", -70.0, 0.0, -70.0), db("COMP", -40.0, 6.0, -16.0), knob("RATIO", 1.0, 12.0, 3.0), sw("SPEED", &["FAST", "MIDDLE", "SLOW"], 1), db("LOW", -15.0, 15.0, 0.0), db("MID", -15.0, 15.0, 0.0), freq("MID AT", 200.0, 6000.0, 1200.0), db("HIGH", -15.0, 15.0, 0.0), db("LEVEL", -24.0, 18.0, 0.0), L, R, KEY, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut f, mut h, mut g) = ([Tone::default(); 4], Hold::default(), One(1.0));
            stereo(mk, move |io, s, x| {
                let w = 0.09;
                let push = gain(io.p[1]);
                let x = f[0].cut(x.map(|x| soft(x * push * w) / w), svf_g(io.p[2], sr));
                let loud = level(listen(io, 2, s, x));
                let open = g.lp((loud > io.p[3] || io.p[3] < -69.0) as u8 as f32, if loud > io.p[3] { glide(0.001, sr) } else { glide(0.12, sr) });
                let (a, r) = [(0.0008, 0.07), (0.008, 0.2), (0.025, 0.6)][io.sw(6)];
                let d = h.run(loud, io.p[4], io.p[5], 5.0, glide(a, sr), glide(r, sr));
                if s == 0 { meter(io, d) }
                let x = f[1].run(x, Curve::Low, svf_g(130.0, sr), gain(io.p[7]) - 1.0, 1.4);
                let x = f[2].run(x, Curve::Bell, svf_g(io.p[9], sr), gain(io.p[8]) - 1.0, 1.1);
                let x = f[3].run(x, Curve::High, svf_g(6500.0, sr), gain(io.p[10]) - 1.0, 1.4);
                let v = open * gain(d + io.p[11]);
                x.map(|x| x * v)
            })
        }).unit(2),
        def("u_warmth", "TAPE WARMTH", Studio, "What a good machine does to a mix without anyone pressing record: rounder tops, thicker middles, a breath of hiss.", &[
            VUS, ON, db("INTO TAPE", -6.0, 24.0, 6.0).big(), sw("SPEED", &["SLOW", "MIDDLE", "FAST"], 1), amt("BUMP", 0.4), amt("WOBBLE", 0.1), amt("HISS", 0.1), db("LEVEL", -18.0, 6.0, -4.0), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut line, mut lp, mut bump, mut n, mut w, mut fl, mut v, mut kept) = ([Line::seconds(0.03, sr), Line::seconds(0.03, sr)], [Svf::default(); 2], Tone::default(), Noise::new(mk.seed), Phase(0.0), Phase(0.3), [One(0.0); 2], [0.0f32; 2]);
            let ks = glide(0.12, sr);
            stereo(mk, move |io, s, x| {
                w.step(0.7 / sr);
                fl.step(6.3 / sr);
                let sp = io.sw(2);
                let back = 0.004 * sr + (w.sin() * 40.0 + fl.sin() * 5.0) * io.p[4] * io.p[4] + 45.0 * io.p[4] * io.p[4];
                let (top, low) = ([7500.0, 13_000.0, 18_000.0][sp], [55.0, 75.0, 110.0][sp]);
                let y = std::array::from_fn(|c| {
                    let hot = x[c] * gain(io.p[1]) * 0.13;
                    // (Tape remembers a little of where it was.)
                    kept[c] = mix(soft(hot + kept[c] * 0.12), kept[c], 0.08);
                    line[c].push(kept[c] / 0.13 + n.next() * 0.05 * io.p[5]);
                    lp[c].run(line[c].read(back), svf_g(top, sr), 1.3).lp
                });
                let y = bump.run(y, Curve::Bell, svf_g(low, sr), io.p[3] * 0.9, 1.3).map(|y| y * gain(io.p[6]));
                for c in 0..2 { let m = v[c].lp(y[c].abs(), ks); if s == 0 { io.screen[c] = needle(level(m * 1.6)) } }
                y
            })
        }).unit(2),
        def("u_quiet", "HISS & HUM TRAP", Studio, "Cleans up after old machines: closes the top when nothing bright is there to hide the hiss, and cuts out the hum of the wall socket.", &[
            led("OPEN", Tint::Green), ON, amt("HISS", 0.5), sw("HUM", &["OFF", "50 HZ", "60 HZ"], 0), db("FLOOR", -80.0, -20.0, -80.0), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut hum, mut lp, mut hi, mut e, mut g) = ([[Svf::default(); 3]; 2], [Svf::default(); 2], Svf::default(), One(0.0), One(1.0));
            stereo(mk, move |io, s, x| {
                let mains = io.sw(2);
                let mut y = x;
                if mains > 0 { for c in 0..2 { for n in 0..3 { let k = 0.05; y[c] -= hum[c][n].run(y[c], svf_g([50.0, 60.0][mains - 1] * (n + 1) as f32, sr), k).bp * k } } }
                let v = hi.run(y[0] + y[1], svf_g(3500.0, sr), 1.0).hp.abs();
                let v = { let k = if v > e.0 { glide(0.002, sr) } else { glide(0.12, sr) }; e.lp(v, k) };
                let open = (v * 6.0).min(1.0);
                let top = 20_000.0 * (-(1.0 - open) * io.p[1] * 3.6).two();
                let loud = level(y[0].abs().max(y[1].abs()));
                let shut = io.p[3] > -79.0 && loud < io.p[3];
                let a = g.lp(!shut as u8 as f32, if shut { glide(0.25, sr) } else { glide(0.002, sr) });
                if s == 0 { io.led(0, open) }
                std::array::from_fn(|c| lp[c].run(y[c], svf_g(top, sr), 1.4).lp * a)
            })
        }).unit(1),
        def("u_line", "LINE MIXER", Studio, "Eight more ways in, one unit high. When the desk is full.", &[
            led("L", Tint::Green), led("R", Tint::Green), amt("1", 0.7), amt("2", 0.7), amt("3", 0.7), amt("4", 0.7), amt("5", 0.7), amt("6", 0.7), inp("1"), inp("2"), inp("3"), inp("4"), inp("5"), inp("6"), OL, OR,
        ], |_| Box::new(move |io| {
            for s in 0..BLOCK {
                let mut y = [0.0; 2];
                // Odd ones left, even ones right; one alone goes to both.
                for n in 0..6 { let v = io.i(n, s) * io.p[n] * io.p[n] * 1.6; let pair = io.has(n ^ 1); if n % 2 == 0 || !pair { y[0] += v }
                        if n % 2 == 1 || !pair { y[1] += v } }
                for c in 0..2 { io.o(c, s, y[c]); io.led(c, y[c] * 0.18) }
            }
        })).unit(1),
        def("u_bay", "PATCH BAY", Studio, "Everything that matters, in one row at eye height. In above, out below, straight through.", &[
            inp("1"), inp("2"), inp("3"), inp("4"), inp("5"), inp("6"), inp("7"), inp("8"), inp("9"), inp("10"), inp("11"), inp("12"), inp("13"), inp("14"), out("1"), out("2"), out("3"), out("4"), out("5"), out("6"), out("7"), out("8"), out("9"), out("10"), out("11"), out("12"), out("13"), out("14"),
        ], |_| Box::new(move |io| for n in 0..14 { io.outs[n] = io.ins[n] })).unit(2),
        def("u_loud", "LOUDNESS METERS", Studio, "Two big needles in warm light. Zero is where the red begins; a little into it is fine.", &[
            VUS, led("OVER", Tint::Red), led("OVER", Tint::Red), db("ZERO AT", -18.0, 6.0, 0.0), sw("NEEDLE", &["SLOW", "QUICK"], 0), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let mut v = [One(0.0); 2];
            Box::new(move |io| {
                let k = glide([0.13, 0.02][io.sw(1)], sr);
                for s in 0..BLOCK { for c in 0..2 { let x = if c == 1 { io.or(1, s, io.i(0, s)) } else { io.i(0, s) }; io.o(c, s, x); v[c].lp(x.abs(), k); if x.abs() > 9.5 { io.led(c, 1.0) } else if s == 0 { io.led(c, 0.0) } } }
                for c in 0..2 { io.screen[c] = needle(level(v[c].0 * 1.6) - io.p[0]) }
            })
        }).unit(3),
        def("u_see", "ANALYSER", Studio, "Thirty-one bars from the lowest rumble to the last bat. If two things fight, you see where.", &[
            BARS, amt("SLOW", 0.5), amt("TILT", 0.5), L, R, OL, OR,
        ], |mk| {
            let sr = mk.sr;
            let (mut f, mut v) = ([[Svf::default(); 2]; 32], [0.0f32; 32]);
            let g: [f32; 32] = std::array::from_fn(|n| svf_g(28.0 * (n as f32 * 0.305).two(), sr));
            Box::new(move |io| {
                let fall = 1.0 - glide(0.05 + io.p[0] * 0.9, sr);
                for s in 0..BLOCK {
                    let (l, r) = (io.i(0, s), io.or(1, s, io.i(0, s)));
                    io.o(0, s, l);
                    io.o(1, s, r);
                    let x = (l + r) * 0.5;
                    for n in 0..32 { let y = f[n][0].run(x, g[n], 0.25).bp * 0.25; let y = f[n][1].run(y, g[n], 0.25).bp * 0.25; v[n] = y.abs().max(v[n] * fall) }
                }
                for n in 0..32 { let d = level(v[n]) + (n as f32 - 12.0) * io.p[1] * 0.9; for k in 0..4 { io.screen[n * 4 + k] = if k == 3 { 0.0 } else { ((d + 48.0) / 52.0).clamp(0.0, 1.0) } } }
            })
        }).unit(3),
        def("u_phones", "HEADPHONE AMP", Studio, "Sends one mix four ways, each as loud as it likes: a station for every pair of ears in the room.", &[
            led("1", Tint::Green), led("2", Tint::Green), led("3", Tint::Green), led("4", Tint::Green), amt("1", 0.6), amt("2", 0.6), amt("3", 0.6), amt("4", 0.6), L, R, out("L 1"), out("R 1"), out("L 2"), out("R 2"), out("L 3"), out("R 3"), out("L 4"), out("R 4"),
        ], |_| Box::new(move |io| {
            for s in 0..BLOCK { let x = [io.i(0, s), io.or(1, s, io.i(0, s))]; for n in 0..4 { let g = io.p[n] * io.p[n] * 2.0; for c in 0..2 { io.o(n * 2 + c, s, x[c] * g) } io.led(n, x[0] * g * 0.2) } }
        })).unit(1),
        def("u_drums", "DRUM BRAIN", Studio, "Eight drums waiting for a trigger. Patch a sequencer or pads to it: small box, enormous kit.", &[
            led("1", Tint::Red), led("2", Tint::Red), led("3", Tint::Red), led("4", Tint::Red), led("5", Tint::Red), led("6", Tint::Red), led("7", Tint::Red), led("8", Tint::Red), sw("KIT", &["DEEP", "STUDIO", "TIN", "GIANT", "TOY"], 1), semi("TUNE", 12.0), amt("SNAP", 0.5), amt("ROOM", 0.25), knob("LEVEL", 0.0, 1.5, 0.9),
            inp("KICK"), inp("SNARE"), inp("HAT"), inp("OPEN"), inp("CLAP"), inp("TOM"), inp("CRASH"), inp("BELL"), OL, OR, out("KICK"), out("SNARE"),
        ], |mk| {
            let sr = mk.sr;
            let mut d: [super::keys::Drum; 8] = std::array::from_fn(|n| super::keys::Drum::new(mk.seed + n as u64));
            let (mut e, mut hall) = ([Edge::default(); 8], Hall::new(sr));
            const KIND: [usize; 8] = [0, 1, 2, 3, 4, 6, 9, 11];
            Box::new(move |io| {
                let (tune, real) = [(0.72, 0.0), (1.0, 1.0), (1.7, 0.1), (0.5, 0.8), (2.3, 0.6)][io.sw(0)];
                let tune = tune * (io.p[1] / 12.0).two();
                for n in io.notes.iter().filter(|n| n.on) {
                    let k = n.note as usize % 8;
                    d[k].hit(0.4 + 0.6 * n.vel);
                    io.led(k, 1.0);
                    if k == 2 { d[3].hush() }
                }
                for s in 0..BLOCK {
                    let mut y = [0.0f32; 2];
                    for k in 0..8 {
                        if e[k].rise(io.i(k, s)) { d[k].hit(0.6 + 0.4 * (io.i(k, s) / 8.0).min(1.0)); io.led(k, 1.0); if k == 2 { d[3].hush() } }
                        let v = d[k].run(KIND[k], sr, tune, real) * [1.1, 0.85, 0.45, 0.45, 0.6, 0.8, 0.5, 0.4][k];
                        let v = soft(v * (1.0 + io.p[2])) * 0.9;
                        if k < 2 { io.o(2 + k, s, v * 5.0 * io.p[4]) }
                        let pan = [0.5, 0.5, 0.65, 0.65, 0.4, 0.35, 0.7, 0.25][k];
                        y[0] += v * (1.0 - pan);
                        y[1] += v * pan;
                    }
                    if s == 0 { for k in 0..8 { io.led(k, 0.0) } }
                    let r = hall.run(y[0], y[1], 0.35, 0.9, 6500.0);
                    for c in 0..2 { io.o(c, s, soft((y[c] + r[c] * io.p[3] * 0.9) * 0.9) * 7.0 * io.p[4]) }
                }
            })
        }).unit(2),
        def("u_bells", "CRYSTAL MODULE", Studio, "Eight voices of digital bells, electric pianos and glass basses in one thin box, straight from the year everything was teal. Patch PITCH and GATE, or play it from any keyboard.", &[
            led("VOICE", Tint::Cyan), sw("SOUND", &["E-PIANO", "BELLS", "GLASS BASS", "MARIMBA", "SLOW PAD", "BRASS"], 0), amt("BRIGHT", 0.5), secs("FADE", 0.05, 6.0, 1.6), amt("CHORUS", 0.5), knob("LEVEL", 0.0, 1.5, 0.8), inp("PITCH"), inp("GATE"), inp("PITCH 2"), inp("PITCH 3"), OL, OR,
        ], |mk| {
            let sr = mk.sr;
            #[derive(Clone, Copy, Default)]
            struct V { key: u8, hz: f32, t: f32, a: Phase, b: Phase, c: Phase, env: f32, on: bool }
            let (mut v, mut e, mut next, mut line, mut lfo) = ([V { t: 99.0, ..V::default() }; 9], Edge::default(), 0usize, [Line::seconds(0.04, sr), Line::seconds(0.04, sr)], Phase(0.0));
            Box::new(move |io| {
                // How fast the shaker turns, how hard it shakes, how fast that fades, a third wave, how slowly it swells.
                let (m, deep, fall, third, slow) = [(1.0, 0.24, 2.2, 14.0, 0.0), (3.5, 0.42, 0.9, 7.0, 0.0), (0.5, 0.5, 5.0, 2.0, 0.0), (4.0, 0.2, 22.0, 9.2, 0.0), (1.004, 0.14, 0.0, 2.01, 0.6), (1.0, 0.36, -3.0, 1.0, 0.07)][io.sw(0)];
                let deep = deep * io.p[1] * 2.0;
                for n in io.notes {
                    if n.on {
                        v[next] = V { key: n.note, hz: hz((n.note as f32 - 60.0) / 12.0), on: true, ..V::default() };
                        next = (next + 1) % 9;
                        io.led(0, 1.0);
                    } else {
                        for v in v.iter_mut().filter(|v| v.key == n.note) { v.on = false }
                    }
                }
                let (near, swell, sink, last) = (glide(0.0015, sr), glide(slow, sr), glide(slow.max(0.3), sr), 3.0 / io.p[2]);
                for s in 0..BLOCK {
                    if e.rise(io.i(1, s)) {
                        for n in [0usize, 2, 3] { if n == 0 || io.has(n) { v[next] = V { key: 255, hz: hz(io.i(n, s)), on: true, ..V::default() }; next = (next + 1) % 9; io.led(0, 1.0) } }
                    }
                    if !e.high() { for v in v.iter_mut().filter(|v| v.key == 255) { v.on = false } }
                    let mut y = 0.0;
                    for v in v.iter_mut().filter(|v| v.t < 30.0) {
                        v.t += 1.0 / sr;
                        let st = v.hz / sr;
                        v.a.step(st);
                        v.b.step((st * m).min(0.45));
                        v.c.step((st * third).min(0.45));
                        let want = if slow > 0.0 { v.on as u8 as f32 } else { (-v.t * last).fade() * if v.on { 1.0 } else { (-v.t * 0.5).fade() } };
                        v.env += (want - v.env) * if slow > 0.0 { if v.on { swell } else { sink } } else { near };
                        if v.env < 1e-4 && v.t > 0.2 && !(v.on && slow > 0.0) { v.t = 99.0 }
                        let shake = deep * if fall < 0.0 { 1.0 - (v.t * fall).fade() } else { (-v.t * fall).fade() * 0.8 + 0.2 };
                        let tick = sin1(v.c.0) * (-v.t * 14.0).fade() * 0.18 * io.p[1];
                        y += (sin1(v.a.0 + sin1(v.b.0) * shake) + tick) * v.env;
                    }
                    if s == 0 { io.led(0, 0.0) }
                    lfo.step(0.6 / sr);
                    for c in 0..2 {
                        line[c].push(y);
                        let w = line[c].read((0.012 + 0.0035 * if c == 0 { lfo.sin() } else { -lfo.sin() }) * sr);
                        io.o(c, s, soft((y + w * io.p[3]) * 0.34) * 6.5 * io.p[4]);
                    }
                }
            })
        }).unit(1),
    ]
}
