//! Clocks, sequencers and everything that decides when.
//!
//! Where a sequence stands is kept in `mem`, so somebody who joins late hears the same step as
//! everyone else.

use super::kit::*;

const RUN: Ctl = inp("CLOCK");
const RESET: Ctl = inp("RESET");

/// Ticks the studio's clock gives: true on every `len` quarter notes.
fn tick(io: &mut Io, s: usize, cell: usize, len: f64) -> bool {
    let now = (io.beat_at(s) / len + 1e-9).down();
    let new = io.beat.playing && now != io.mem[cell] - 1.0;
    io.mem[cell] = if io.beat.playing { now + 1.0 } else { 0.0 };
    new
}

/// Moves a step counter on: by the CLOCK input, or by the studio's sixteenths with nothing in it.
/// The first tick after a reset plays step one.
struct Walk {
    c: Edge,
    r: Edge,
}

impl Walk {
    fn new() -> Self {
        Self { c: Edge::default(), r: Edge::default() }
    }
    /// `mem[0]`: ticks so far. True on a new step.
    fn run(&mut self, io: &mut Io, s: usize, reset: usize) -> bool {
        let was = io.beat.playing;
        if self.r.rise(io.i(reset, s)) {
            io.mem[0] = 0.0;
        }
        if io.has(0) {
            if self.c.rise(io.i(0, s)) {
                io.mem[0] += 1.0;
                return true;
            }
            return false;
        }
        if !was {
            io.mem[0] = 0.0;
        }
        if tick(io, s, 1, 0.25) {
            // Counted from the beat itself, so everyone's sixteenth is the same one.
            io.mem[0] = (io.beat_at(s) * 4.0 + 1e-6).down() + 1.0;
            return true;
        }
        false
    }
    fn step(io: &Io, n: usize) -> usize {
        if io.mem[0] < 1.0 { 0 } else { (io.mem[0] as u64 - 1) as usize % n.max(1) }
    }
    /// Whether the clock is up now (for gates as long as the clock's own).
    fn high(&self, io: &Io, s: usize) -> bool {
        if io.has(0) { self.c.high() } else { io.beat.playing && (io.beat_at(s) * 4.0).part() < 0.5 }
    }
}

fn gate(on: bool) -> f32 {
    if on { GATE } else { 0.0 }
}

pub fn all() -> Vec<Def> {
    const NOTE: [Ctl; 8] = [semi("1", 24.0), semi("2", 24.0), semi("3", 24.0), semi("4", 24.0), semi("5", 24.0), semi("6", 24.0), semi("7", 24.0), semi("8", 24.0)];
    let with = |list: &[&[Ctl]]| list.concat();
    const L8: [Ctl; 8] = [led("1", Tint::Red), led("2", Tint::Red), led("3", Tint::Red), led("4", Tint::Red), led("5", Tint::Red), led("6", Tint::Red), led("7", Tint::Red), led("8", Tint::Red)];
    vec![
        def("studio", "STUDIO CLOCK", Seq, "The studio's own heartbeat: starts, stops and speeds up with the transport, for everybody at once. Patch this into sequencers to keep the whole room together.", &[
            led("BEAT", Tint::Green), led("RUN", Tint::Amber), amt("SWING", 0.0).big(), out("1/4"), out("1/8"), out("1/16"), out("1/32"), out("1/8 T"), out("BAR"), out("RUN"), out("START"),
        ], |mk| {
            let (sr, mut start, mut was) = (mk.sr, 0.0f32, false);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let b = io.beat_at(s);
                    let on = io.beat.playing;
                    if on && !was { start = 0.01 * sr }
                    was = on;
                    start -= 1.0;
                    let half = |len: f64| gate(on && (b / len + 1e-9).part() < 0.5);
                    // Swing: every second sixteenth comes late.
                    let sw = io.p[0] as f64 * 0.33;
                    let swung = |len: f64| { let p = (b / (len * 2.0) + 1e-9).part() * 2.0; gate(on && if p < 1.0 { p < 0.5 } else { p - 1.0 >= sw && p - 1.0 < sw + (1.0 - sw) * 0.5 }) };
                    io.o(0, s, half(1.0));
                    io.o(1, s, swung(0.5));
                    io.o(2, s, swung(0.25));
                    io.o(3, s, half(0.125));
                    io.o(4, s, half(1.0 / 3.0));
                    io.o(5, s, half(4.0));
                    io.o(6, s, gate(on));
                    io.o(7, s, gate(start > 0.0));
                }
                let b = io.beat_at(0).part() as f32;
                io.leds[0] = if io.beat.playing { (1.0 - b * 2.0).max(0.0) } else { 0.0 };
                io.leds[1] = io.beat.playing as u8 as f32;
            })
        }),
        def("clock", "FREE CLOCK", Seq, "A clock of your own, off the studio's grid, with divided outputs.", &[
            led("TICK", Tint::Green), knob("TEMPO", 20.0, 300.0, 120.0).unit("bpm").big(), amt("WIDTH", 0.5), tog("RUN", true), inp("TEMPO"), RESET, out("X4"), out("X1"), out("/2"), out("/4"),
        ], |mk| {
            let (inv, mut e) = (1.0 / mk.sr, Edge::default());
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if e.rise(io.i(1, s)) { io.mem[0] = 0.0 }
                    if io.on(2) { io.mem[0] += (io.p[0] / 60.0 * io.i(0, s).clamp(-4.0, 4.0).two() * inv) as f64 }
                    let w = io.p[1].clamp(0.02, 0.98) as f64;
                    for (n, k) in [4.0, 1.0, 0.5, 0.25].into_iter().enumerate() { io.o(n, s, gate(io.on(2) && (io.mem[0] * k).part() < w)) }
                }
                io.leds[0] = (1.0 - io.mem[0].part() as f32 * 2.0).max(0.0);
            })
        }),
        def("divide", "DIVIDER", Seq, "Takes a clock and gives slower ones: every second, third, fourth, sixth, eighth and sixteenth tick.", &[
            led("/2", Tint::Red), led("/3", Tint::Amber), led("/4", Tint::Green), led("/8", Tint::Blue), RUN, RESET, out("/2"), out("/3"), out("/4"), out("/6"), out("/8"), out("/16"),
        ], |_| {
            let mut w = Walk::new();
            Box::new(move |io| {
                const D: [u64; 6] = [2, 3, 4, 6, 8, 16];
                for s in 0..BLOCK {
                    w.run(io, s, 1);
                    let n = (io.mem[0] as u64).max(1) - 1;
                    for k in 0..6 { io.o(k, s, gate(io.mem[0] > 0.0 && n % D[k] < D[k].div_ceil(2) && (D[k] > 2 || n.is_multiple_of(D[k])))) }
                }
                for (l, k) in [0, 1, 2, 4].into_iter().enumerate() { io.leds[l] = io.outs[k][BLOCK - 1] / GATE }
            })
        }),
        def("multiply", "MULTIPLIER", Seq, "Listens to a clock and plays between its ticks: two, three, four or eight times as fast.", &[
            led("IN", Tint::Green), RUN, out("X2"), out("X3"), out("X4"), out("X8"),
        ], |_| {
            let (mut e, mut since, mut len) = (Edge::default(), 0.0f32, 24_000.0f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    since += 1.0;
                    if e.rise(io.i(0, s)) { len = since.clamp(32.0, 480_000.0); since = 0.0; io.led(0, 1.0) }
                    let p = since / len;
                    for (n, k) in [2.0, 3.0, 4.0, 8.0].into_iter().enumerate() { io.o(n, s, gate(p < 1.0 && (p * k).part() < 0.5)) }
                }
                io.led(0, 0.0);
            })
        }),
        def("seq8", "8 STEPS", Seq, "Eight knobs, eight notes, in semitones. Press a button under one to skip that step. With nothing in CLOCK it walks along with the studio.", &with(&[&L8, &NOTE, &[steps("SKIP", 8)], &[
            knob("LENGTH", 1.0, 8.0, 8.0), sw("WAY", &["FORWARD", "BACK", "TO & FRO", "RANDOM"], 0), secs("GLIDE", 0.001, 0.5, 0.001), RUN, RESET, inp("SHIFT"), out("PITCH"), out("GATE"), out("END"),
        ]]), |mk| {
            let (sr, seed, mut w, mut v) = (mk.sr, mk.seed, Walk::new(), 0.0f32);
            Box::new(move |io| {
                let n = io.p[16].near().clamp(1.0, 8.0) as usize;
                let k = glide(io.p[18], sr);
                let mut at = 0;
                for s in 0..BLOCK {
                    w.run(io, s, 1);
                    let t = Walk::step(io, usize::MAX);
                    at = match io.sw(17) { 0 => t % n, 1 => n - 1 - t % n, 2 => { let r = t % (2 * n - 2).max(1); if r < n { r } else { 2 * n - 2 - r } } _ => (dice(seed, t as u64) * n as f32) as usize % n };
                    let on = io.p[8 + at] < 0.5 && io.mem[0] > 0.0;
                    let goal = io.p[at].near() / 12.0 + io.i(2, s);
                    if on || io.p[18] > 0.002 { v += (goal - v) * if io.p[18] < 0.0015 { 1.0 } else { k } }
                    io.o(0, s, v);
                    io.o(1, s, gate(on && w.high(io, s)));
                    io.o(2, s, gate(t % n == n - 1 && w.high(io, s)));
                }
                for l in 0..8 { io.leds[l] = if l == at && io.mem[0] > 0.0 { 1.0 } else { 0.0 } }
            })
        }),
        def("trig16", "16 STEPS", Seq, "Four tracks of sixteen buttons: click in a beat. Patch each track to a drum.", &with(&[&[led("1", Tint::Red), led("2", Tint::Amber), led("3", Tint::Green), led("4", Tint::Cyan)], &[steps("A", 16), steps("B", 16), steps("C", 16), steps("D", 16)], &[
            knob("LENGTH", 1.0, 16.0, 16.0), amt("CHANCE", 1.0), RUN, RESET, out("A"), out("B"), out("C"), out("D"), out("STEP"),
        ]]), |mk| {
            let (seed, mut w) = (mk.seed, Walk::new());
            Box::new(move |io| {
                let n = io.p[64].near().clamp(1.0, 16.0) as usize;
                for s in 0..BLOCK {
                    w.run(io, s, 1);
                    let at = Walk::step(io, n);
                    let up = w.high(io, s) && io.mem[0] > 0.0;
                    for t in 0..4 { io.o(t, s, gate(up && io.p[t * 16 + at] > 0.5 && dice(seed + t as u64, io.mem[0] as u64) <= io.p[65])) }
                    io.o(4, s, at as f32 * 0.5);
                }
                for t in 0..4 { io.leds[t] = io.outs[t][BLOCK - 1] / GATE }
                io.mem[40] = Walk::step(io, n) as f64 + 1.0;
            })
        }),
        def("euclid", "EUCLID", Seq, "Spreads HITS as evenly as it can over STEPS: half the world's rhythms are in here. Two at once.", &[
            BARS, led("A", Tint::Red), led("B", Tint::Cyan), knob("STEPS A", 1.0, 16.0, 16.0), knob("HITS A", 0.0, 16.0, 4.0), knob("TURN A", 0.0, 15.0, 0.0), knob("STEPS B", 1.0, 16.0, 16.0), knob("HITS B", 0.0, 16.0, 7.0), knob("TURN B", 0.0, 15.0, 2.0), RUN, RESET, inp("HITS A"), inp("HITS B"), out("A"), out("B"), out("REST A"), out("EITHER"),
        ], |_| {
            let mut w = Walk::new();
            fn hit(at: usize, n: usize, k: usize, turn: usize) -> bool { let i = (at + n - turn % n) % n; k > 0 && (i * k) % n < k }
            Box::new(move |io| {
                let get = |io: &Io, t: usize| { let n = io.p[t * 3].near().max(1.0) as usize; (n, ((io.p[t * 3 + 1] + io.i(2 + t, 0) * 2.0).near().max(0.0) as usize).min(n), io.p[t * 3 + 2].near() as usize) };
                let t: [(usize, usize, usize); 2] = [get(io, 0), get(io, 1)];
                for s in 0..BLOCK {
                    w.run(io, s, 1);
                    let up = w.high(io, s) && io.mem[0] > 0.0;
                    let on: [bool; 2] = std::array::from_fn(|k| hit(Walk::step(io, t[k].0), t[k].0, t[k].1, t[k].2));
                    io.o(0, s, gate(up && on[0]));
                    io.o(1, s, gate(up && on[1]));
                    io.o(2, s, gate(up && !on[0]));
                    io.o(3, s, gate(up && (on[0] || on[1])));
                }
                for k in 0..2 { io.leds[k] = io.outs[k][BLOCK - 1] / GATE }
                let at = Walk::step(io, t[0].0);
                for x in 0..crate::SCREEN {
                    let i = x * t[0].0 / crate::SCREEN;
                    let edge = x * t[0].0 % crate::SCREEN < t[0].0;
                    io.screen[x] = if edge { 0.0 } else if hit(i, t[0].0, t[0].1, t[0].2) { if i == at { 1.0 } else { 0.7 } } else if i == at { 0.3 } else { 0.08 };
                }
            })
        }),
        def("loopluck", "LUCKY LOOP", Seq, "A loop of chance. At the middle everything is random; turn LOCK to an end and the melody it has now stays for ever.", &[
            led("BIT", Tint::Amber), amt("LOCK", 0.75).big(), knob("LENGTH", 2.0, 16.0, 8.0), amt("RANGE", 0.4), sw("SCALE", &["CHROM", "MAJOR", "MINOR", "DORIAN", "PENTA", "MAJ PEN", "BLUES", "WHOLE"], 4), RUN, RESET, inp("LOCK"), out("PITCH"), out("GATE"), out("CV"),
        ], |mk| {
            let (seed, mut w) = (mk.seed, Walk::new());
            Box::new(move |io| {
                if io.mem[3] == 0.0 { io.mem[2] = (dice(seed, 5) * 65535.0).down() as f64; io.mem[3] = 1.0 }
                for s in 0..BLOCK {
                    let old = io.mem[0];
                    if w.run(io, s, 1) || io.mem[0] < old {
                        let mut bits = io.mem[2] as u32 & 0xffff;
                        let n = io.p[1].near() as u32;
                        let last = bits >> (n - 1) & 1;
                        // Right: the same again. Left: the same upside down, twice as long.
                        let lock = (io.p[0] + io.i(2, s) * 0.1).clamp(0.0, 1.0);
                        let flip = dice(seed ^ 3, io.mem[4] as u64) > lock;
                        io.mem[4] += 1.0;
                        bits = (bits << 1 | (last ^ flip as u32)) & 0xffff;
                        io.mem[2] = bits as f64;
                    }
                    let v = (io.mem[2] as u32 & 255) as f32 / 255.0;
                    io.o(0, s, quantize(v * io.p[2] * 5.0 - io.p[2], io.sw(3), 0.0));
                    io.o(1, s, gate(io.mem[2] as u32 & 1 == 1 && w.high(io, s)));
                    io.o(2, s, v * 8.0);
                }
                io.leds[0] = io.outs[1][0] / GATE;
            })
        }),
        def("arp", "ARPEGGIO", Seq, "Turns one pitch into a run of notes: up, down, both or shuffled, over as many octaves as you like.", &[
            led("NOTE", Tint::Green), sw("CHORD", &["MAJOR", "MINOR", "MIN 7", "MAJ 7", "SUS", "FIFTHS", "OCTAVE"], 1), sw("WAY", &["UP", "DOWN", "UP DOWN", "SHUFFLE"], 0), knob("OCTAVES", 1.0, 4.0, 2.0), RUN, RESET, inp("PITCH"), inp("GATE"), out("PITCH"), out("GATE"),
        ], |mk| {
            let (seed, mut w, mut e) = (mk.seed, Walk::new(), Edge::default());
            const C: [&[f32]; 7] = [&[0.0, 4.0, 7.0], &[0.0, 3.0, 7.0], &[0.0, 3.0, 7.0, 10.0], &[0.0, 4.0, 7.0, 11.0], &[0.0, 5.0, 7.0], &[0.0, 7.0], &[0.0]];
            Box::new(move |io| {
                let c = C[io.sw(0)];
                let n = c.len() * io.p[2].near() as usize;
                for s in 0..BLOCK {
                    w.run(io, s, 1);
                    e.rise(io.i(3, s));
                    let t = Walk::step(io, usize::MAX);
                    let at = match io.sw(1) { 0 => t % n, 1 => n - 1 - t % n, 2 => { let r = t % (2 * n - 2).max(1); if r < n { r } else { 2 * n - 2 - r } } _ => (dice(seed, t as u64) * n as f32) as usize % n };
                    io.o(0, s, io.i(2, s) + c[at % c.len()] / 12.0 + (at / c.len()) as f32);
                    io.o(1, s, gate((e.high() || !io.has(3)) && io.mem[0] > 0.0 && w.high(io, s)));
                }
                io.leds[0] = io.outs[1][0] / GATE;
            })
        }),
        def("quant", "QUANTIZER", Seq, "Pushes any voltage onto the nearest note of a scale. Random becomes a melody. A trigger comes out with each new note.", &[
            Ctl::Screen(Show::Number), sw("SCALE", &["CHROM", "MAJOR", "MINOR", "DORIAN", "PENTA", "MAJ PEN", "BLUES", "WHOLE"], 2), sw("ROOT", &["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"], 0), semi("SHIFT", 24.0), inp("IN 1"), inp("IN 2"), inp("HOLD"), out("OUT 1"), out("OUT 2"), out("NEW"),
        ], |mk| {
            let (sr, mut e, mut t) = (mk.sr, Edge::default(), 0.0f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let now = e.rise(io.i(2, s)) || !io.has(2);
                    for n in 0..2 {
                        if now {
                            let v = io.i(n, s);
                            let q = quantize(v, io.sw(0), io.sw(1) as f32) as f64;
                            // (A little stickiness, so a wobbly voltage does not trill.)
                            if (v as f64 - io.mem[n]).abs() > 0.052 || io.has(2) { if n == 0 && (q - io.mem[0]).abs() > 1e-4 { t = 0.008 * sr } io.mem[n] = q }
                        }
                        io.o(n, s, io.mem[n] as f32 + io.p[2] / 12.0);
                    }
                    t -= 1.0;
                    io.o(2, s, gate(t > 0.0));
                }
                io.screen[0] = (io.outs[0][0] * 12.0).near() + 60.0;
                io.screen[1] = 1.0;
            })
        }),
        def("coin", "COIN TOSS", Seq, "Every trigger goes one way or the other. ODDS sets which is likelier.", &[
            led("HEADS", Tint::Amber), led("TAILS", Tint::Cyan), amt("ODDS", 0.5).big(), inp("TRIG"), inp("ODDS"), out("HEADS"), out("TAILS"),
        ], |mk| {
            let (seed, mut e) = (mk.seed, Edge::default());
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if e.rise(io.i(0, s)) { io.mem[0] += 1.0; io.mem[1] = (dice(seed, io.mem[0] as u64) < io.p[0] + io.i(1, s) * 0.1) as u8 as f64 }
                    io.o(0, s, gate(e.high() && io.mem[1] > 0.5));
                    io.o(1, s, gate(e.high() && io.mem[1] < 0.5));
                }
                io.led(0, io.outs[0][0]);
                io.led(1, io.outs[1][0]);
            })
        }),
        def("burst", "RATCHET", Seq, "One trigger in, a quick roll out. HITS and SPEED shape it, FADE lets it die down.", &[
            led("HIT", Tint::Red), knob("HITS", 1.0, 12.0, 4.0), secs("SPEED", 0.01, 0.5, 0.07), amt("SQUEEZE", 0.0), amt("FADE", 0.5), inp("TRIG"), inp("HITS"), out("HITS"), out("LEVEL"), out("DONE"),
        ], |mk| {
            let (sr, mut e, mut left, mut t, mut gap, mut n, mut done) = (mk.sr, Edge::default(), 0.0f32, 0.0f32, 0.1f32, 1.0f32, 0.0f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if e.rise(io.i(0, s)) { n = (io.p[0] + io.i(1, s)).near().clamp(1.0, 24.0); left = n; t = 0.0; gap = io.p[1] }
                    let mut g = false;
                    if left > 0.0 {
                        g = t < gap * 0.5;
                        t += 1.0 / sr;
                        if t >= gap { t = 0.0; left -= 1.0; gap *= 1.0 - io.p[2] * 0.3; if left <= 0.0 { done = 0.01 * sr } }
                    }
                    done -= 1.0;
                    io.o(0, s, gate(g));
                    io.o(1, s, 8.0 * (1.0 - io.p[3] * (1.0 - (left / n).clamp(0.0, 1.0))));
                    io.o(2, s, gate(done > 0.0));
                }
                io.led(0, io.outs[0][0]);
            })
        }),
        def("gatedelay", "GATE DELAY", Seq, "Holds a trigger back and gives it a length of its own.", &[
            led("OUT", Tint::Green), secs("DELAY", 0.001, 4.0, 0.1), secs("LENGTH", 0.002, 4.0, 0.1), inp("TRIG"), out("GATE"), out("NOT"),
        ], |mk| {
            let (sr, mut e, mut t) = (mk.sr, Edge::default(), 99.0f32);
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if e.rise(io.i(0, s)) { t = 0.0 }
                    t += 1.0 / sr;
                    let on = t >= io.p[0] && t < io.p[0] + io.p[1];
                    io.o(0, s, gate(on));
                    io.o(1, s, gate(!on));
                }
                io.leds[0] = io.outs[0][0] / GATE;
            })
        }),
        def("logic", "LOGIC", Seq, "AND, OR, XOR and NOT for gates: two simple rhythms make four clever ones.", &[
            led("AND", Tint::Red), led("OR", Tint::Green), led("XOR", Tint::Blue), inp("A"), inp("B"), out("AND"), out("OR"), out("XOR"), out("NOT A"),
        ], |_| Box::new(move |io| {
            for s in 0..BLOCK {
                let (a, b) = (io.i(0, s) > 1.0, io.i(1, s) > 1.0);
                for (n, v) in [a && b, a || b, a != b, !a].into_iter().enumerate() { io.o(n, s, gate(v)) }
            }
            for n in 0..3 { io.leds[n] = io.outs[n][0] / GATE }
        })),
        def("compare", "COMPARATOR", Seq, "A gate while IN is higher than LEVEL. Turns waves into rhythms; the WINDOW output is up while IN is near.", &[
            led("OVER", Tint::Amber), knob("LEVEL", -5.0, 8.0, 1.0).unit("V").big(), knob("WINDOW", 0.0, 5.0, 1.0).unit("V"), inp("IN"), inp("LEVEL"), out("OVER"), out("UNDER"), out("WINDOW"),
        ], |_| {
            let mut on = false;
            Box::new(move |io| {
                for s in 0..BLOCK {
                    let gap = io.i(0, s) - io.p[0] - io.i(1, s);
                    on = if on { gap > -0.05 } else { gap > 0.0 };
                    io.o(0, s, gate(on));
                    io.o(1, s, gate(!on));
                    io.o(2, s, gate(gap.abs() < io.p[1]));
                }
                io.leds[0] = on as u8 as f32;
            })
        }),
        def("switch4", "SWITCHER", Seq, "Steps through four inputs to one output, or one input to four outputs, a step per tick.", &[
            led("1", Tint::Red), led("2", Tint::Amber), led("3", Tint::Green), led("4", Tint::Blue), knob("STEPS", 2.0, 4.0, 4.0), RUN, RESET, inp("IN 1"), inp("IN 2"), inp("IN 3"), inp("IN 4"), inp("ONE IN"), out("ONE OUT"), out("OUT 1"), out("OUT 2"), out("OUT 3"), out("OUT 4"),
        ], |mk| {
            let (mut w, mut g) = (Walk::new(), [One(0.0); 4]);
            let k = glide(0.001, mk.sr);
            Box::new(move |io| {
                let n = io.p[0].near() as usize;
                for s in 0..BLOCK {
                    w.run(io, s, 1);
                    let at = Walk::step(io, n);
                    let mut sum = 0.0;
                    for i in 0..4 { let v = g[i].lp((i == at) as u8 as f32, k); sum += io.i(2 + i, s) * v; let x = io.i(6, s) * v; io.o(i + 1, s, x) }
                    io.o(0, s, sum);
                }
                for i in 0..4 { io.leds[i] = g[i].0 }
            })
        }),
        def("flip", "FLIP-FLOP", Seq, "Each trigger turns it on or off, like a light switch. SET and CLEAR do what they say.", &[
            led("A", Tint::Green), push("FLIP"), inp("TRIG"), inp("SET"), inp("CLEAR"), out("ON"), out("OFF"),
        ], |_| {
            let mut e = [Edge::default(); 4];
            Box::new(move |io| {
                for s in 0..BLOCK {
                    if e[0].rise(io.i(0, s)) | e[3].rise(io.p[0] * 5.0) { io.mem[0] = 1.0 - io.mem[0] }
                    if e[1].rise(io.i(1, s)) { io.mem[0] = 1.0 }
                    if e[2].rise(io.i(2, s)) { io.mem[0] = 0.0 }
                    io.o(0, s, gate(io.mem[0] > 0.5));
                    io.o(1, s, gate(io.mem[0] < 0.5));
                }
                io.leds[0] = io.mem[0] as f32;
            })
        }),
        def("life", "COLONY", Seq, "Cells that live and die by their neighbours, one row a tick. Four of them are gates. Try every RULE.", &[
            BARS, led("1", Tint::Green), led("2", Tint::Green), led("3", Tint::Green), led("4", Tint::Green), knob("RULE", 1.0, 254.0, 90.0).big(), push("SEED"), RUN, RESET, out("1"), out("2"), out("3"), out("4"), out("CROWD"),
        ], |mk| {
            let (seed, mut w, mut b, mut r) = (mk.seed, Walk::new(), Edge::default(), Edge::default());
            Box::new(move |io| {
                let rule = io.p[0].near() as u32;
                for s in 0..BLOCK {
                    let again = b.rise(io.p[1] * 5.0) | r.rise(io.i(1, s));
                    if again || io.mem[2] == 0.0 { io.mem[3] += again as u8 as f64; io.mem[2] = if io.mem[3] == 0.0 { 65536.0 } else { (dice(seed, io.mem[3] as u64) * 4_294_967_000.0).down() as f64 + 1.0 } }
                    if w.run(io, s, 1) {
                        let c = io.mem[2] as u32;
                        let mut n = 0u32;
                        for i in 0..32 { let k = c.rotate_right((i + 31) % 32) & 7; n |= (rule >> k & 1) << i }
                        io.mem[2] = if n == 0 { 65536.0 } else { n as f64 };
                    }
                    let c = io.mem[2] as u32;
                    let up = w.high(io, s);
                    for (n, bit) in [4, 11, 19, 27].into_iter().enumerate() { io.o(n, s, gate(up && c >> bit & 1 == 1)) }
                    io.o(4, s, c.count_ones() as f32 * 0.25);
                }
                for n in 0..4 { io.leds[n] = io.outs[n][0] / GATE }
                let c = io.mem[2] as u32;
                for x in 0..crate::SCREEN { io.screen[x] = if x % 4 == 0 { 0.0 } else { 0.1 + 0.8 * (c >> (x / 4) & 1) as f32 } }
            })
        }),
        def("song", "SONG", Seq, "Counts bars and opens a gate for each part of a song: four parts, each as many bars as you say.", &[
            led("A", Tint::Red), led("B", Tint::Amber), led("C", Tint::Green), led("D", Tint::Blue), knob("BARS A", 0.0, 32.0, 4.0), knob("BARS B", 0.0, 32.0, 4.0), knob("BARS C", 0.0, 32.0, 8.0), knob("BARS D", 0.0, 32.0, 4.0), out("A"), out("B"), out("C"), out("D"), out("LAST BAR"), out("PART"),
        ], |_| Box::new(move |io| {
            let len: [f64; 4] = std::array::from_fn(|n| io.p[n].near() as f64);
            let all = len.iter().sum::<f64>().max(1.0);
            for s in 0..BLOCK {
                let mut bar = (io.beat_at(s) / 4.0) % all;
                let mut part = 0;
                while part < 3 && bar >= len[part] { bar -= len[part]; part += 1 }
                for n in 0..4 { io.o(n, s, gate(io.beat.playing && n == part)) }
                io.o(4, s, gate(io.beat.playing && len[part] - bar <= 1.0));
                io.o(5, s, part as f32 * 2.0);
            }
            for n in 0..4 { io.leds[n] = io.outs[n][0] / GATE }
        })),
        def("cvrec", "CV RECORDER", Seq, "Remembers a knob movement or a melody for up to sixteen steps and plays it round and round.", &[
            led("REC", Tint::Red), tog("RECORD", false), knob("LENGTH", 1.0, 16.0, 16.0), tog("SMOOTH", false), RUN, RESET, inp("CV"), inp("GATE"), out("CV"), out("GATE"),
        ], |mk| {
            let (sr, mut w, mut v) = (mk.sr, Walk::new(), 0.0f32);
            Box::new(move |io| {
                let n = io.p[1].near() as usize;
                for s in 0..BLOCK {
                    w.run(io, s, 1);
                    let at = Walk::step(io, n);
                    if io.on(0) { io.mem[8 + at] = io.i(2, s) as f64; if io.i(3, s) > 1.0 { io.mem[24 + at] = 1.0 } else if w.high(io, s) { io.mem[24 + at] = 0.0 } }
                    v += (io.mem[8 + at] as f32 - v) * if io.on(2) { glide(0.05, sr) } else { 1.0 };
                    io.o(0, s, v);
                    io.o(1, s, gate(io.mem[24 + at] > 0.5 && w.high(io, s)));
                }
                io.leds[0] = io.p[0];
            })
        }),
    ]
}
