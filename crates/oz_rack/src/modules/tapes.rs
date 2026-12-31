//! What cassettes go in, and what is made of tape itself. A cassette holds four minutes on four
//! tracks: most machines use two of them, the four-track all. It is a thing of its own: what is
//! on it goes where it is carried.

use super::{kit::*, units::{VU, level, needle}};
use crate::reel::Reel;
use std::sync::OnceLock;

/// Reads as silence; for wells with nothing in them.
fn blank() -> &'static Reel {
    static NONE: OnceLock<Reel> = OnceLock::new();
    NONE.get_or_init(|| Reel::new(4, 0.001, 48_000.0))
}

/// Notices when another cassette is put in.
#[derive(Default)]
struct Seen(Option<[usize; 2]>);

impl Seen {
    fn another(&mut self, io: &Io, well: usize) -> bool {
        let now = std::array::from_fn(|n| io.tapes[n].as_ref().map_or(0, |r| std::sync::Arc::as_ptr(r) as usize));
        let was = self.0.replace(now);
        // (The first look is no change: a guest who comes in late is told where the tape is.)
        well == 0 && was.is_some_and(|w| w[0] != now[0]) || well == 1 && was.is_some_and(|w| w[1] != now[1])
    }
}

fn length(r: &Reel) -> f64 {
    r.used.iter().take(r.tracks).map(|u| u.load(std::sync::atomic::Ordering::Relaxed)).max().unwrap_or(0) as f64
}

const STOP: u8 = 0;
const PLAY: u8 = 1;
const REC: u8 = 2;
const BACK: u8 = 3;

/// The motor, the heads and what wears them out. State lives in `io.mem`: 0 what it does,
/// 1 where the tape is.
struct Deck {
    e: [Edge; 4],
    roll: One,
    lv: One,
    wow: Phase,
    n: Noise,
    lp: [One; 2],
    seen: Seen,
    v: [f32; 2],
}

/// How a deck is asked to run in this block.
struct Ask {
    /// REC, PLAY, STOP, REWIND.
    press: [f32; 4],
    speed: f32,
    around: bool,
    wobble: f32,
    hiss: f32,
}

impl Deck {
    fn new(mk: &Make) -> Self {
        Self { e: Default::default(), roll: One(0.0), lv: One(0.0), wow: Phase(0.0), n: Noise::new(mk.seed), lp: [One(0.0); 2], seen: Seen::default(), v: [0.0; 2] }
    }

    fn begin(&mut self, io: &mut Io) {
        if self.seen.another(io, 0) {
            io.mem[0] = 0.0;
            io.mem[1] = 0.0;
            self.roll.0 = 0.0;
        }
    }

    /// One frame: what comes off the tape, or what goes on it.
    #[inline]
    fn run(&mut self, io: &mut Io, x: [f32; 2], ask: &Ask) -> [f32; 2] {
        let sr = io.sr;
        let press: [bool; 4] = std::array::from_fn(|b| self.e[b].rise(ask.press[b] * 5.0));
        let tapes = io.tapes;
        let Some(reel) = tapes[0].as_deref() else {
            io.mem[0] = 0.0;
            return [0.0; 2];
        };
        let long = length(reel);
        let mut st = io.mem[0] as u8;
        if press[0] { st = if st == REC { STOP } else { REC } }
        if press[1] { if io.mem[1] >= long { io.mem[1] = 0.0 } st = PLAY }
        if press[2] { st = STOP }
        if press[3] { st = BACK }
        let turn = self.roll.lp((st == PLAY) as u8 as f32, 12.0 / sr);
        let hold = self.lv.lp((st == REC) as u8 as f32, 0.004);
        self.wow.step(0.9 / sr);
        let mut y = [0.0f32; 2];
        let at = io.mem[1];
        if hold > 1e-3 && st != PLAY {
            for c in 0..2 {
                let hot = soft(x[c] * 0.16) / 0.16;
                reel.put(c, at as usize, mix(reel.get(c, at as usize), hot, hold));
                y[c] = x[c] * hold;
            }
            io.mem[1] += 1.0;
            if io.mem[1] >= reel.frames as f64 - 2.0 { st = STOP }
        } else if st == BACK {
            io.mem[1] = (io.mem[1] - 60.0).max(0.0);
            if io.mem[1] <= 0.0 { st = STOP }
        } else if turn > 0.001 && long > 1.0 {
            let shake = 60.0 * ask.wobble * ask.wobble;
            let p = (at + (self.wow.sin() * shake + shake) as f64).min(long - 1.0);
            // (Round the splice it fades, or it would click.)
            let edge = if ask.around { (at.min(long - at) as f32 / 160.0).clamp(0.0, 1.0) } else { ((long - at) as f32 / 160.0).clamp(0.0, 1.0) };
            let k = pole(11_000.0, sr);
            for c in 0..2 { y[c] = self.lp[c].lp(reel.at(c, p) * edge, k) * turn.sqrt() + self.n.next() * ask.hiss * ask.hiss * 0.12 * turn }
            io.mem[1] += (ask.speed * turn) as f64;
            if io.mem[1] >= long { io.mem[1] = 0.0; if !ask.around { st = STOP; self.roll.0 = 0.0 } }
        }
        io.mem[0] = st as f64;
        for c in 0..2 { self.v[c] = (y[c].abs() * 0.2).max(self.v[c] * 0.9997) }
        y
    }

    fn show(&self, io: &mut Io) {
        io.screen[0] = io.mem[1] as f32 / io.sr;
        io.screen[1] = crate::graph::CASSETTE;
        io.screen[2] = io.mem[0] as f32;
        for c in 0..4 { io.screen[3 + c] = self.v[c / 2].sqrt().min(1.0) }
    }
}

pub fn all() -> Vec<Def> {
    let mut four: Vec<Ctl> = vec![Ctl::Screen(Show::Tape), Ctl::Well, led("REC", Tint::Red), led("PLAY", Tint::Green), inp("IN 1"), inp("IN 2"), inp("IN 3"), inp("IN 4"), out("1"), out("2"), out("3"), out("4"), out("LEFT"), out("RIGHT")];
    four.extend([push("REC"), push("PLAY"), push("STOP"), push("REWIND"), push("BACK 10"), tog("ARM 1", true), tog("ARM 2", false), tog("ARM 3", false), tog("ARM 4", false), tog("WITH CLOCK", false)]);
    four.extend([amt("LEVEL 1", 0.8), amt("LEVEL 2", 0.8), amt("LEVEL 3", 0.8), amt("LEVEL 4", 0.8), att("PAN 1", 0.0), att("PAN 2", 0.0), att("PAN 3", 0.0), att("PAN 4", 0.0), knob("SPEED", 0.5, 2.0, 1.0), amt("WARMTH", 0.35), amt("WOBBLE", 0.15)]);
    let reels = Ctl::Screen(Show::Tape);
    let (well, rec, play) = (Ctl::Well, led("REC", Tint::Red), led("PLAY", Tint::Green));
    let (l, r, ol, or) = (inp("LEFT"), inp("RIGHT"), out("LEFT"), out("RIGHT"));
    vec![
        def("cassette", "CASSETTE DECK", Tape, "Put a cassette in, plug something in, press REC. Then take it out and carry it wherever you like: it plays in every machine with a well. SPEED does what you hope it does.", &[
            reels, well, rec, play, push("REC"), push("PLAY"), push("STOP"), push("REWIND"), tog("LOOP", true), knob("SPEED", 0.25, 2.0, 1.0), amt("WOBBLE", 0.2), amt("HISS", 0.15), knob("LEVEL", 0.0, 1.5, 1.0), amt("SPEAKER", 0.4), l, r, ol, or,
        ], |mk| {
            let mut d = Deck::new(mk);
            Box::new(move |io| {
                d.begin(io);
                let ask = Ask { press: [io.p[0], io.p[1], io.p[2], io.p[3]], around: io.on(4), speed: io.p[5], wobble: io.p[6], hiss: io.p[7] };
                for s in 0..BLOCK {
                    let y = d.run(io, [io.i(0, s), io.or(1, s, io.i(0, s))], &ask);
                    for c in 0..2 { io.o(c, s, y[c] * io.p[8]) }
                    io.air[s] = if io.mem[0] as u8 == REC { 0.0 } else { (y[0] + y[1]) * io.p[8] * io.p[9] * 0.09 };
                }
                io.leds[0] = (io.mem[0] as u8 == REC) as u8 as f32;
                io.leds[1] = (io.mem[0] as u8 == PLAY) as u8 as f32;
                d.show(io);
            })
        }).deck(11.4, 7.2),
        def("fourtrack", "FOUR-TRACK TAPE", Tape, "Needs a cassette. ARM the tracks you want, press REC and play: four minutes, four tracks, and you can always play along with what is there. SPEED bends time; STOP slows the reels like real ones.", &four, |mk| {
            let sr = mk.sr;
            let mut seen = Seen::default();
            let (mut e, mut arm, mut wow, mut flut, mut n, mut lp, mut v) = ([Edge::default(); 6], [One(0.0); 4], Phase(0.0), Phase(0.0), Noise::new(mk.seed), [One(0.0); 4], [0.0f32; 4]);
            let mut last = usize::MAX;
            // mem: 0 (0 stopped, 1 playing, 2 recording, 3 rewinding), 1 place in frames, 2 speed now
            Box::new(move |io| {
                let k = pole(15_000.0 - 8000.0 * io.p[19], sr);
                let clock = io.on(9);
                if seen.another(io, 0) { io.mem[0] = 0.0; io.mem[1] = 0.0; io.mem[2] = 0.0 }
                let none = blank();
                let reel: &Reel = io.tapes[0].as_deref().unwrap_or(none);
                if io.tapes[0].is_none() { io.mem[0] = 0.0 }
                for s in 0..BLOCK {
                    let press: [bool; 5] = std::array::from_fn(|b| e[b].rise(io.p[b] * 5.0));
                    let mut st = io.mem[0] as u8;
                    if press[0] { st = if st == 2 { 1 } else { 2 } }
                    if press[1] { st = 1 }
                    if press[2] { st = 0 }
                    if press[3] { st = 3 }
                    if press[4] { io.mem[1] = (io.mem[1] - 10.0 * sr as f64).max(0.0) }
                    if clock {
                        let was = e[5].high();
                        if e[5].rise(if io.beat.playing { 8.0 } else { 0.0 }) { if st != 2 { st = 1 } io.mem[1] = io.beat_at(s) * 60.0 / io.beat.bpm as f64 * sr as f64 }
                        if was && !e[5].high() && st != 3 { st = 0 }
                    }
                    let want = match st { 0 => 0.0, 3 => -18.0, _ => io.p[18] } as f64;
                    io.mem[2] += (want - io.mem[2]) * if st == 0 { 7.0 } else { 14.0 } / sr as f64;
                    if io.mem[2].abs() < 1e-3 && st == 0 { io.mem[2] = 0.0 }
                    let speed = io.mem[2] as f32;
                    let shake = if st == 2 { 0.0 } else { io.p[20] * io.p[20] };
                    wow.step(0.8 / sr);
                    flut.step(7.1 / sr);
                    let pos = io.mem[1] + ((wow.sin() * 90.0 + flut.sin() * 7.0) * shake * speed.clamp(-1.0, 1.0)) as f64;
                    let (mut l, mut r) = (0.0, 0.0);
                    let roll = speed.abs().min(1.0);
                    let at = io.mem[1] as usize;
                    for t in 0..4 {
                        let mut y = if roll > 0.0 { reel.at(t, pos.max(0.0)) } else { 0.0 } * roll;
                        y = lp[t].lp(y + n.next() * 0.004 * roll * io.p[19], k);
                        let rec = arm[t].lp((st == 2 && io.on(5 + t)) as u8 as f32, 0.004);
                        let x = io.i(t, s);
                        if rec > 1e-3 && at != last {
                            let warm = 1.0 + io.p[19] * 1.6;
                            let hot = soft(x * 0.13 * warm) / (0.13 * warm);
                            reel.put(t, at, mix(reel.get(t, at), hot, rec));
                        }
                        // Armed tracks let you hear what you play.
                        let heard = if io.on(5 + t) { mix(y, x, rec.max(if st == 0 { 1.0 } else { rec })) } else { y };
                        v[t] = (heard.abs() * 0.2).max(v[t] * 0.9997);
                        io.o(t, s, heard);
                        let a = (io.p[14 + t] + 1.0) * PI * 0.25;
                        l += heard * io.p[10 + t] * a.cos() * 1.4;
                        r += heard * io.p[10 + t] * a.sin() * 1.4;
                    }
                    last = at;
                    io.o(4, s, l);
                    io.o(5, s, r);
                    io.mem[1] += io.mem[2];
                    if io.mem[1] <= 0.0 { io.mem[1] = 0.0; if st == 3 { st = 0; io.mem[2] = 0.0 } }
                    if io.mem[1] >= reel.frames as f64 - 2.0 { io.mem[1] = reel.frames as f64 - 2.0; st = 0 }
                    io.mem[0] = st as f64;
                }
                io.leds[0] = (io.mem[0] == 2.0) as u8 as f32;
                io.leds[1] = (io.mem[0] == 1.0 || io.mem[0] == 2.0) as u8 as f32;
                io.screen[0] = (io.mem[1] / sr as f64) as f32;
                io.screen[1] = reel.frames as f32 / sr;
                io.screen[2] = io.mem[0] as f32;
                for t in 0..4 { io.screen[3 + t] = v[t].sqrt().min(1.0) }
            })
        }).deck(12.4, 10.2),
        def("dubdeck", "TWIN TAPE DECK", Tape, "Two wells. DUB copies the left cassette onto the right one, as everybody's older brother did. With both playing, BLEND goes from one to the other.", &[
            well, well, rec, play, push("DUB"), push("PLAY A"), push("PLAY B"), push("STOP"), push("REWIND"), knob("SPEED A", 0.5, 2.0, 1.0), knob("SPEED B", 0.5, 2.0, 1.0), amt("BLEND", 0.5), knob("LEVEL", 0.0, 1.5, 1.0), ol, or,
        ], |mk| {
            let sr = mk.sr;
            let (mut e, mut roll, mut seen, mut lp, mut hold) = ([Edge::default(); 5], [One(0.0); 2], Seen::default(), [[One(0.0); 2]; 2], One(0.0));
            // mem: 0 and 1 where each tape is, 2 what runs: 1 A, 2 B, 4 copying
            Box::new(move |io| {
                let was = seen.0;
                let _ = seen.another(io, 0);
                if let (Some(a), Some(b)) = (was, seen.0) { for n in 0..2 { if a[n] != b[n] { io.mem[n] = 0.0; io.mem[2] = 0.0; roll[n].0 = 0.0 } } }
                let none = blank();
                let tapes = io.tapes;
                let reel = [tapes[0].as_deref().unwrap_or(none), tapes[1].as_deref().unwrap_or(none)];
                let there = [tapes[0].is_some(), tapes[1].is_some()];
                let k = pole(12_000.0, sr);
                for s in 0..BLOCK {
                    let press: [bool; 5] = std::array::from_fn(|b| e[b].rise(io.p[b] * 5.0));
                    let mut st = io.mem[2] as u8;
                    if press[0] && there == [true; 2] { io.mem[0] = 0.0; io.mem[1] = 0.0; st = 5 }
                    if press[1] { st = if st & 4 > 0 { 1 } else { st ^ 1 } }
                    if press[2] { st = if st & 4 > 0 { 2 } else { st ^ 2 } }
                    if press[3] { st = 0 }
                    if press[4] { st = 0; io.mem[0] = 0.0; io.mem[1] = 0.0 }
                    let mut y = [0.0f32; 2];
                    for n in 0..2 {
                        let long = length(reel[n]);
                        let on = st >> n & 1 == 1 && there[n];
                        let turn = roll[n].lp(on as u8 as f32, 12.0 / sr);
                        if turn < 0.001 || long < 2.0 { continue }
                        let at = io.mem[n];
                        let edge = ((long - at) as f32 / 160.0).clamp(0.0, 1.0) * turn.sqrt();
                        let g = if st & 4 > 0 { 1.0 } else { ((if n == 0 { 1.0 - io.p[7] } else { io.p[7] }) * PI * 0.5).sin() };
                        for c in 0..2 { y[c] += lp[n][c].lp(reel[n].at(c, at.min(long - 1.0)), k) * edge * g }
                        io.mem[n] += if st & 4 > 0 { 1.0 } else { (io.p[5 + n] * turn) as f64 };
                        if io.mem[n] >= long { io.mem[n] = 0.0; roll[n].0 = 0.0; if st & 4 > 0 { io.mem[1] = 0.0; st = 0 } else { st &= !(1 << n) } }
                    }
                    let h = hold.lp((st & 4 > 0) as u8 as f32, 0.004);
                    if st & 4 > 0 { let at = io.mem[1] as usize; for c in 0..2 { reel[1].put(c, at, mix(reel[1].get(c, at), soft(y[c] * 0.12) / 0.12, h)) } io.mem[1] += 1.0; if io.mem[1] >= reel[1].frames as f64 - 2.0 { st = 0 } }
                    io.mem[2] = st as f64;
                    for c in 0..2 { io.o(c, s, y[c] * io.p[8]) }
                }
                io.leds[0] = (io.mem[2] >= 4.0) as u8 as f32;
                io.leds[1] = (io.mem[2] > 0.0) as u8 as f32;
            })
        }).deck(9.4, 6.4),
        def("player", "POCKET PLAYER", Tape, "Take your tape for a walk. Runs from two small batteries and good intentions; the LEFT and RIGHT holes are for headphones, or anything else.", &[
            well, play, push("PLAY"), push("STOP"), push("REWIND"), tog("LOOP", false), knob("SPEED", 0.5, 1.5, 1.0), amt("VOLUME", 0.6), amt("SPEAKER", 0.3), ol, or,
        ], |mk| {
            let (mut d, mut hp) = (Deck::new(mk), One(0.0));
            let k = pole(420.0, mk.sr);
            Box::new(move |io| {
                d.begin(io);
                let ask = Ask { press: [0.0, io.p[0], io.p[1], io.p[2]], around: io.on(3), speed: io.p[4], wobble: 0.35, hiss: 0.25 };
                for s in 0..BLOCK {
                    let y = d.run(io, [0.0; 2], &ask);
                    let g = io.p[5] * io.p[5] * 2.0;
                    for c in 0..2 { io.o(c, s, y[c] * g) }
                    io.air[s] = soft(hp.hp((y[0] + y[1]) * g, k) * 0.12) * io.p[6];
                }
                io.leds[0] = (io.mem[0] as u8 == PLAY) as u8 as f32;
            })
        }).deck(5.4, 6.7),
        def("boombox", "BOOM BOX", Tape, "Two small speakers, a handle and a tape. Plays a cassette or whatever is plugged in, and REC catches either. Sounds like a kitchen in summer.", &[
            well, led("L", Tint::Green), led("R", Tint::Red), push("REC"), push("PLAY"), push("STOP"), push("REWIND"), knob("LEVEL", 0.0, 1.5, 0.8), amt("BASS", 0.5), l, r, ol, or,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut a, mut b, mut c3, mut v) = (Deck::new(mk), Svf::default(), Svf::default(), Svf::default(), [0.0f32; 2]);
            let (gl, gh, gb) = (svf_g(120.0, sr), svf_g(9500.0, sr), svf_g(130.0, sr));
            Box::new(move |io| {
                d.begin(io);
                let ask = Ask { press: [io.p[0], io.p[1], io.p[2], io.p[3]], around: true, speed: 1.0, wobble: 0.25, hiss: 0.2 };
                for s in 0..BLOCK {
                    let x = [io.i(0, s), io.or(1, s, io.i(0, s))];
                    let y = d.run(io, x, &ask);
                    let y = if io.mem[0] as u8 == REC { x } else { [x[0] + y[0], x[1] + y[1]] };
                    for c in 0..2 { v[c] = (y[c].abs() * 0.2).max(v[c] * 0.9997); io.o(c, s, y[c]) }
                    let m = (y[0] + y[1]) * 0.5 * io.p[4];
                    let z = b.run(a.run(m, gl, 1.0).hp, gh, 1.4).lp + c3.run(m, gb, 0.7).bp * io.p[5];
                    io.air[s] = soft(z * 0.26);
                }
                for c in 0..2 { io.leds[c] = v[c].sqrt().min(1.0) }
            })
        }).deck(9.4, 5.7),
        def("tapekeys", "TAPE KEYBOARD", Tape, "Every key plays the cassette in it from the start, higher or lower. Record a voice, a kettle or the whole band, put the tape in here, and play chords of it.", &[
            well, play, secs("FROM", 0.001, 60.0, 0.001), secs("ATTACK", 0.002, 1.0, 0.01), secs("LET GO", 0.02, 3.0, 0.2), amt("WOBBLE", 0.25), freq("TOP", 500.0, 16_000.0, 9000.0), knob("LEVEL", 0.0, 1.5, 0.9), amt("SPEAKER", 0.4), ol, or, Ctl::Keys { from: 48, n: 25 },
        ], |mk| {
            let sr = mk.sr;
            #[derive(Clone, Copy, Default)]
            struct V { note: u8, on: bool, at: f64, env: f32, vel: f32, w: f32 }
            let (mut v, mut lp, mut n, mut rest) = ([V::default(); 10], [Svf::default(); 2], Noise::new(mk.seed), [0.0f32; 2]);
            Box::new(move |io| {
                for q in io.notes {
                    if q.on {
                        let k = v.iter().position(|v| v.env < 1e-3 && !v.on).or_else(|| (0..10).min_by(|a, b| v[*a].env.total_cmp(&v[*b].env))).unwrap_or(0);
                        v[k] = V { note: q.note, on: true, at: 0.0, env: 0.0, vel: 0.4 + q.vel * 0.6, w: n.unit() };
                    } else { for v in v.iter_mut().filter(|v| v.note == q.note) { v.on = false } }
                }
                let tapes = io.tapes;
                let none = blank();
                let reel = tapes[0].as_deref().unwrap_or(none);
                let long = length(reel);
                let from = (io.p[0] * sr) as f64;
                let (ka, kr, g) = (glide(io.p[1] * 0.5, sr), glide(io.p[2] * 0.4, sr), svf_g(io.p[4], sr));
                for s in 0..BLOCK {
                    let mut y = [0.0f32; 2];
                    for v in v.iter_mut().filter(|v| v.on || v.env > 1e-4) {
                        let at = from + v.at;
                        let left = (long - at) as f32;
                        if left < 2.0 { v.env = 0.0; v.on = false; continue }
                        v.env += (v.on as u8 as f32 - v.env) * if v.on { ka } else { kr };
                        v.w += 1.3 / sr;
                        let e = v.env * v.vel * (left / 200.0).min(1.0);
                        for c in 0..2 { y[c] += reel.at(c, at) * e }
                        v.at += (((v.note as f32 - 60.0) / 12.0).two() * (1.0 + sin1(v.w.part()) * 0.006 * io.p[3])) as f64;
                    }
                    // (With the cassette gone in the middle of a note, the last of it dies away.)
                    if tapes[0].is_none() { y = rest; rest = rest.map(|r| r * 0.992) } else { rest = y }
                    for c in 0..2 { y[c] = lp[c].run(y[c], g, 1.3).lp * io.p[5] * 0.8; io.o(c, s, y[c]) }
                    io.air[s] = soft((y[0] + y[1]) * 0.1) * io.p[6];
                }
                io.leds[0] = v.iter().any(|v| v.on) as u8 as f32;
            })
        }).deck(15.4, 10.2),
        def("tapedelay", "TAPE DELAY MACHINE", Tape, "A loop of tape running past three heads and a spring in the bottom of the box. MODE picks the heads, INTENSITY how often it comes round. Past the red line it plays by itself: ride it with ECHO SPEED.", &[
            VU, led("PEAK", Tint::Red), sw("MODE", &["1", "2", "3", "1+2", "2+3", "1+3", "ALL", "SPRING"], 3), secs("ECHO SPEED", 0.05, 0.8, 0.22).big(), knob("INTENSITY", 0.0, 1.25, 0.5).big(), knob("INPUT", 0.0, 2.0, 1.0), amt("ECHO", 0.6), amt("SPRING", 0.25), db("BASS", 0.0), db("TREBLE", 0.0), amt("OLD TAPE", 0.35), tog("STRAIGHT", true), l, r, inp("SPEED"), inp("RIDE"), ol, or, out("ECHO ONLY"),
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut t, mut lp, mut hp, mut tone, mut w, mut n, mut v, mut spring, mut slip, mut old) = (Line::seconds(3.0, sr), 0.22 * sr, [One(0.0); 2], One(0.0), [super::units::Tone::default(); 2], [Phase(0.0), Phase(0.2), Phase(0.7)], Noise::new(mk.seed), One(0.0), Hall::new(sr), One(0.0), 0.0f32);
            use super::units::{Curve, gain};
            Box::new(move |io| {
                let mode = io.sw(0);
                let heads = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.8, 0.8, 0.0], [0.0, 0.8, 0.8], [0.8, 0.0, 0.8], [0.65, 0.65, 0.65], [0.0; 3]][mode];
                let age = io.p[8];
                let k = pole(9000.0 - age * 6000.0, sr);
                let (heavy, thin, low, high, slow) = (glide(0.28, sr), pole(85.0, sr), svf_g(160.0, sr), svf_g(3000.0, sr), glide(0.12, sr));
                let (bass, treble) = (gain(io.p[6]) - 1.0, gain(io.p[7]) - 1.0);
                for s in 0..BLOCK {
                    for (n, hz) in [0.43, 5.1, 11.7].into_iter().enumerate() { w[n].step(hz / sr); }
                    // The motor is heavy: it takes its time, and the pitch goes along.
                    let goal = io.p[1] * (-io.i(2, s) * 0.2).clamp(-2.0, 1.5).two() * sr;
                    t += (goal - t) * heavy;
                    let rough = slip.lp(n.next(), 3.0 / sr);
                    let sway = (w[0].sin() * 0.0022 + w[1].sin() * 0.00035 + w[2].sin() * 0.00012 + rough * 0.02) * age;
                    let tap = |k: f32, head: f32| if head > 0.0 { d.read((t * k * (1.0 + sway)).max(4.0)) * head } else { 0.0 };
                    let y = tap(1.0, heads[0]) + tap(2.0, heads[1]) + tap(3.0, heads[2]);
                    let x = (io.i(0, s) + io.or(1, s, io.i(0, s))) * 0.5 * io.p[3];
                    let again = (io.p[2] + io.i(3, s) * 0.12).clamp(0.0, 1.3);
                    let onto = hp.hp(x + old * again * 1.12, thin);
                    // (Loud goes round, not over: it can feed itself for ever and never run away.)
                    let hot = soft((onto + n.next() * 0.01 * age) * 0.13);
                    d.push(lp[0].lp(hot / 0.13, k));
                    old = lp[1].lp(y, k);
                    let q = tone[0].run([old, 0.0], Curve::Low, low, bass, 1.4);
                    let q = tone[1].run(q, Curve::High, high, treble, 1.4)[0];
                    let m = v.lp((onto.abs()).min(20.0), slow);
                    if s == 0 { io.screen[0] = needle(level(m * 1.6)); io.led(0, hot.abs() * 2.5 - 1.2) }
                    let sp = spring.run(x + q * 0.4, x + q * 0.4, 0.1, 1.8, 2900.0);
                    for c in 0..2 {
                        let dry = if io.on(9) { io.or(c, s, io.i(0, s)) * io.p[3] } else { 0.0 };
                        io.o(c, s, dry + q * io.p[4] * 1.2 + sp[c] * io.p[5] * 1.8);
                    }
                    io.o(2, s, q);
                }
            })
        }).deck(12.4, 9.4),
        def("longloop", "TWO-MACHINE LOOP", Tape, "A tape goes from one machine to another across the room and takes its time. What you play comes back many seconds later, again and again, a little darker. Play slowly, then wait.", &[
            reels, led("IN", Tint::Green), secs("LENGTH", 1.0, 20.0, 6.0).big(), amt("STAYS", 0.85).big(), amt("DARKER", 0.3), amt("WOBBLE", 0.2), tog("LISTEN", true), push("WIPE"), amt("MIX", 0.7), amt("SPEAKER", 0.0), l, r, ol, or,
        ], |mk| {
            let sr = mk.sr;
            let (mut d, mut t, mut lp, mut hp, mut w, mut open, mut wipe, mut v, mut run) = ([Line::seconds(20.4, sr), Line::seconds(20.4, sr)], 6.0 * sr, [One(0.0); 2], [One(0.0); 2], Phase(0.0), One(1.0), One(1.0), 0.0f32, 0.0f32);
            Box::new(move |io| {
                let k = pole(15_000.0 * (-io.p[2] * 4.0).two(), sr);
                for s in 0..BLOCK {
                    t += (io.p[0] * sr - t).clamp(-0.7, 0.7) * 0.9;
                    w.step(0.23 / sr);
                    let listen = open.lp(io.p[4], glide(0.02, sr));
                    let keep = wipe.lp(1.0 - io.p[5].min(1.0), glide(0.05, sr));
                    let mut out = 0.0;
                    for c in 0..2 {
                        let x = if c == 1 { io.or(1, s, io.i(0, s)) } else { io.i(0, s) };
                        let old = d[c].read(t + (w.sin() + 1.0) * io.p[3] * io.p[3] * 60.0);
                        let old = hp[c].hp(lp[c].lp(old, k), pole(45.0, sr));
                        d[c].push(soft((x * listen + old * io.p[1] * keep) * 0.09) / 0.09);
                        let y = x * (1.0 - io.p[6] * 0.3) + old * io.p[6] * keep;
                        io.o(c, s, y);
                        out += y;
                        v = (old.abs() * 0.2).max(v * 0.9998);
                    }
                    io.air[s] = soft(out * 0.1) * io.p[7];
                    if s == 0 { io.led(0, io.i(0, s) * 0.3 * listen) }
                }
                run = (run + BLOCK as f32 / sr) % io.p[0];
                io.screen[0] = run;
                io.screen[1] = io.p[0];
                io.screen[2] = 1.0;
                for c in 0..4 { io.screen[3 + c] = v.sqrt().min(1.0) }
            })
        }).deck(11.4, 7.6),
    ]
}

fn db(name: &'static str, def: f32) -> Ctl {
    knob(name, -12.0, 12.0, def).unit("dB")
}
