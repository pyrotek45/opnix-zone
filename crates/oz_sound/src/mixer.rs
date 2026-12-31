//! Where it all comes together, live: voices placed left and right and behind walls, the
//! room they are in, and the music, which is played note by note as it is needed.

use crate::{
    band::{Band, Sample},
    score::{Deck, Note, Piece},
    tone::RATE,
};
use std::sync::{Arc, mpsc::Receiver};

/// Frames worked out at a time: 4 ms.
pub const BLOCK: usize = 128;
/// Voices at once; after that the quietest gives up its place.
const MOST: usize = 56;
const R: f32 = RATE as f32;

/// Notes at once.
const MOST_NOTES: usize = 90;

/// What each sound answers to: its own volume, and what it gives way to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    /// What the player does, and what is done to them.
    Player,
    /// Everything else in the world. It has a volume of its own.
    World,
    /// Menus: never slowed or muffled with the world.
    Menu,
}

/// A sound played once.
#[derive(Clone)]
pub struct OneShot {
    pub sample: Arc<Sample>,
    pub gain: f32,
    /// -1 is the left ear, 1 the right.
    pub pan: f32,
    /// How fast it is played: 2 is an octave up.
    pub rate: f32,
    /// What is above this many hertz does not get here: walls, distance.
    pub cutoff_hz: f32,
    /// How much of it the room gives back.
    pub wet: f32,
    pub bus: Bus,
    /// Seconds before it begins.
    pub delay: f32,
}

/// What the mixer can be told, from any thread.
pub enum Command {
    Play(OneShot),
    /// Something that goes on (wind, rain, a heartbeat): what one of the [`LOOPS`] should be now.
    /// It fades from what it was.
    Loop { slot: usize, sample: Option<Arc<Sample>>, gain: f32, pan: f32, rate: f32 },
    /// The instruments have been made; there is no music before this.
    Band(Arc<Band>),
    /// The piece to play, and what makes this playing of it different from the last.
    Music(Option<&'static Piece>, u32),
    /// How much is going on: 0 calm, 1 uneasy, 2 a fight. Each line of a piece says when it joins.
    Intensity(f32),
    Levels { all: f32, music: f32, world: f32 },
    /// How many seconds the place rings, how dull its walls are, and how much it says back.
    Room { seconds: f32, dull: f32, wet: f32 },
    /// How fast the world goes, and how muffled it is (0 to 1).
    World { speed: f32, muffled: f32 },
    /// The music steps back for a moment, by this much.
    Duck(f32),
    /// Everything but the music, at once.
    StopAll,
}

/// How many [`Command::Loop`]s there are.
pub const LOOPS: usize = 6;

struct Voice {
    sample: Arc<Sample>,
    at: f64,
    rate: f32,
    gain: [f32; 2],
    low: f32,
    held: [f32; 2],
    wet: f32,
    bus: Bus,
    wait: usize,
}

struct Bed {
    sample: Option<Arc<Sample>>,
    next: Option<Arc<Sample>>,
    at: f64,
    gain: f32,
    want: f32,
    pan: f32,
    rate: f32,
    want_rate: f32,
}

/// A note of the music, sounding.
struct Tone {
    sample: Arc<Sample>,
    at: f64,
    rate: f32,
    gain: f32,
    pan: f32,
    wet: f32,
    line: usize,
    deck: u32,
    wait: usize,
    /// Seconds left before it is let go, and how it comes and goes.
    hold: f32,
    level: f32,
    up: f32,
    down: f32,
    tilt: f32,
    lp: f32,
}

/// The room: eight long ways round it, each handing on to all the others.
struct Room {
    lines: [Vec<f32>; 8],
    at: [usize; 8],
    dull: [f32; 8],
    ease: [Vec<f32>; 4],
    ease_at: [usize; 4],
    back: [f32; 8],
    damp: f32,
    wet: f32,
    want: f32,
}

const WAYS: [f32; 8] = [0.0297, 0.0371, 0.0411, 0.0437, 0.0530, 0.0599, 0.0667, 0.0731];

impl Room {
    fn new() -> Self {
        let mut room = Self {
            lines: WAYS.map(|s| vec![0.0; (s * 1.35 * R) as usize]), at: [0; 8], dull: [0.0; 8],
            ease: [0.0051, 0.0077, 0.0100, 0.0126].map(|s: f32| vec![0.0; (s * R) as usize]), ease_at: [0; 4], back: [0.0; 8], damp: 0.4, wet: 0.0, want: 0.25,
        };
        room.set(2.0, 0.4, 0.25);
        room
    }
    fn set(&mut self, long: f32, dull: f32, wet: f32) {
        for (b, l) in self.back.iter_mut().zip(&self.lines) {
            *b = 0.001f32.powf(l.len() as f32 / R / long);
        }
        self.damp = (1.0 - dull).clamp(0.05, 1.0);
        self.want = wet;
    }
    fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut x = [l, r];
        for (i, line) in self.ease.iter_mut().enumerate() {
            let at = &mut self.ease_at[i];
            let (y, v) = (line[*at], &mut x[i % 2]);
            let w = *v + y * 0.6;
            line[*at] = w;
            *v = y - w * 0.6;
            *at = if *at + 1 == line.len() { 0 } else { *at + 1 };
        }
        let mut out = [0.0f32; 8];
        let mut sum = 0.0;
        for i in 0..8 {
            let y = self.lines[i][self.at[i]];
            self.dull[i] += (y - self.dull[i]) * self.damp;
            out[i] = self.dull[i] * self.back[i];
            sum += out[i];
        }
        sum *= 0.25;
        for i in 0..8 {
            let line = &mut self.lines[i];
            line[self.at[i]] = x[i % 2] + out[i] - sum + 1e-18;
            self.at[i] = if self.at[i] + 1 == line.len() { 0 } else { self.at[i] + 1 };
        }
        ((out[0] - out[2] + out[4] - out[6]) * 0.5, (out[1] - out[3] + out[5] - out[7]) * 0.5)
    }
}

/// An endless stream of samples, left and right in turn, at [`RATE`]. Hand it to whatever
/// plays sound and keep the other end of the channel.
pub struct Mixer {
    ears: Receiver<Command>,
    voices: Vec<Voice>,
    beds: [Bed; LOOPS],
    band: Option<Arc<Band>>,
    decks: Vec<Deck>,
    tones: Vec<Tone>,
    wanted: Option<(&'static Piece, u32)>,
    count: u32,
    heat: f32,
    want_heat: f32,
    levels: [f32; 3],
    now: [f32; 3],
    slow: f32,
    want_slow: f32,
    dull: f32,
    want_dull: f32,
    muffled: [f32; 4],
    duck: f32,
    room: Room,
    squeeze: f32,
    block: [f32; BLOCK * 2],
    next: usize,
    notes: Vec<Note>,
}

impl Mixer {
    pub fn new(ears: Receiver<Command>) -> Self {
        Self {
            ears, voices: Vec::with_capacity(MOST), beds: std::array::from_fn(|_| Bed { sample: None, next: None, at: 0.0, gain: 0.0, want: 0.0, pan: 0.0, rate: 1.0, want_rate: 1.0 }),
            band: None, decks: Vec::new(), tones: Vec::with_capacity(MOST_NOTES), wanted: None, count: 0, heat: 0.0, want_heat: 0.0, levels: [0.8, 0.6, 0.8], now: [0.0; 3],
            slow: 1.0, want_slow: 1.0, dull: 0.0, want_dull: 0.0, muffled: [0.0; 4], duck: 0.0, room: Room::new(), squeeze: 0.0, block: [0.0; BLOCK * 2], next: BLOCK * 2, notes: Vec::new(),
        }
    }

    fn hear(&mut self) {
        while let Ok(said) = self.ears.try_recv() {
            match said {
                Command::Play(s) => {
                    if self.voices.len() >= MOST {
                        // The quietest gives up its place.
                        if let Some(i) = (0..self.voices.len()).min_by(|a, b| { let g = |v: &Voice| v.gain[0] + v.gain[1]; g(&self.voices[*a]).total_cmp(&g(&self.voices[*b])) }) {
                            self.voices.swap_remove(i);
                        }
                    }
                    let a = (s.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
                    self.voices.push(Voice {
                        at: 0.0, rate: s.rate, gain: [a.cos() * s.gain * 1.3, a.sin() * s.gain * 1.3], low: 1.0 - (-std::f32::consts::TAU * s.cutoff_hz / R).exp(), held: [0.0; 2], wet: s.wet, bus: s.bus,
                        wait: (s.delay * R) as usize, sample: s.sample,
                    });
                }
                Command::Loop { slot, sample, gain, pan, rate } => {
                    let Some(b) = self.beds.get_mut(slot) else { continue };
                    let same = match (&b.sample, &sample) { (Some(a), Some(b)) => Arc::ptr_eq(a, b), (None, None) => true, _ => false };
                    b.next = if same { None } else { sample };
                    b.want = if same { gain } else { 0.0 };
                    if !same {
                        // What it goes to is said again once the old one has gone.
                        b.want_rate = rate;
                        if b.sample.is_none() || b.gain < 1e-3 {
                            (b.sample, b.at, b.gain, b.want, b.rate) = (b.next.take(), 0.0, 0.0, gain, rate);
                        }
                    }
                    (b.pan, b.want_rate) = (pan, rate);
                }
                Command::Band(band) => self.band = Some(band),
                Command::Music(piece, seed) => self.wanted = piece.map(|p| (p, seed)),
                Command::Intensity(h) => self.want_heat = h,
                Command::Levels { all, music, world } => self.levels = [all, music, world],
                Command::Room { seconds, dull, wet } => self.room.set(seconds, dull, wet),
                Command::World { speed, muffled } => (self.want_slow, self.want_dull) = (speed, muffled),
                Command::Duck(d) => self.duck = self.duck.max(d),
                Command::StopAll => {
                    self.voices.clear();
                    self.beds.iter_mut().for_each(|b| b.want = 0.0);
                }
            }
        }
    }

    fn conduct(&mut self) {
        let Some(band) = self.band.clone() else { return };
        let playing = self.decks.iter().find(|d| !d.ending).map(|d| d.piece);
        let same = match (playing, self.wanted) { (Some(a), Some((b, _))) => std::ptr::eq(a, b), (None, None) => true, _ => false };
        if !same {
            for d in &mut self.decks {
                d.ending = true;
            }
            if let Some((piece, seed)) = self.wanted {
                self.count += 1;
                self.decks.push(Deck::new(piece, seed, self.count, if playing.is_some() && !piece.sudden { 1.6 } else { 0.05 }));
            }
        }
        let secs = BLOCK as f32 / R;
        // It grows quickly and dies away slowly, as fear does.
        self.heat += (self.want_heat - self.heat) * secs * if self.want_heat > self.heat { 1.9 } else { 0.32 };
        let tones = &mut self.tones;
        for d in &mut self.decks {
            self.notes.clear();
            d.step(secs, self.heat, &mut self.notes);
            for n in &self.notes {
                let Some(sample) = band.near(n.who, n.note) else { continue };
                let way = n.who.playing();
                tones.push(Tone {
                    rate: if way.tuned { 2f32.powf((n.note - sample.note) / 12.0) } else { 1.0 }, at: 0.0, gain: n.gain * n.who.trim(), pan: n.pan, wet: way.wet, line: n.line, deck: d.id, wait: (n.wait * R) as usize,
                    hold: if way.holds { n.hold } else { 1e9 }, level: if way.holds { 0.0 } else { 1.0 }, up: 1.0 / (way.up * R), down: 1.0 / (way.down * R), tilt: (0.45 + n.gain * 2.0).min(1.0), lp: 0.0, sample: sample.clone(),
                });
            }
        }
        self.decks.retain(|d| !d.ending || d.gain > 0.001);
        while self.tones.len() > MOST_NOTES {
            self.tones.remove(0);
        }
    }

    fn fill(&mut self) {
        self.hear();
        self.conduct();
        let mut dry = [[0.0f32; 2]; BLOCK];
        let mut dark = [[0.0f32; 2]; BLOCK];
        let mut wet = [[0.0f32; 2]; BLOCK];
        let mut song = [[0.0f32; 2]; BLOCK];
        let ease = 0.06;
        for i in 0..3 {
            self.now[i] += (self.levels[i] - self.now[i]) * ease;
        }
        self.slow += (self.want_slow - self.slow) * 0.09;
        self.dull += (self.want_dull - self.dull) * 0.03;
        self.duck *= 0.9945;

        let slow = self.slow;
        self.voices.retain_mut(|v| {
            let rate = f64::from(v.rate * if v.bus == Bus::Menu { 1.0 } else { slow });
            let data = &v.sample.data;
            let dest = if v.bus == Bus::World { &mut dark } else { &mut dry };
            for i in 0..BLOCK {
                if v.wait > 0 {
                    v.wait -= 1;
                    continue;
                }
                let n = v.at as usize;
                if n + 1 >= data.len() {
                    return false;
                }
                let k = (v.at - n as f64) as f32;
                let x = (f32::from(data[n]) * (1.0 - k) + f32::from(data[n + 1]) * k) / 32_768.0;
                v.held[0] += (x - v.held[0]) * v.low;
                v.held[1] += (v.held[0] - v.held[1]) * v.low;
                let y = v.held[1];
                dest[i][0] += y * v.gain[0];
                dest[i][1] += y * v.gain[1];
                wet[i][0] += y * v.gain[0] * v.wet;
                wet[i][1] += y * v.gain[1] * v.wet;
                v.at += rate;
            }
            true
        });

        for b in &mut self.beds {
            if b.next.is_some() && b.gain < 2e-3 {
                (b.sample, b.at) = (b.next.take(), 0.0);
            }
            let Some(s) = &b.sample else { continue };
            let (from, to) = (b.gain, b.gain + (b.want - b.gain) * 0.006);
            b.gain = to;
            b.rate += (b.want_rate - b.rate) * 0.02;
            if to < 1e-4 && from < 1e-4 {
                continue;
            }
            let a = (b.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            let (l, r) = (a.cos() * 1.3, a.sin() * 1.3);
            let half = s.data.len() / 2;
            for i in 0..BLOCK {
                let n = b.at as usize;
                let k = (b.at - n as f64) as f32;
                let read = |n: usize| f32::from(s.data[n % s.data.len()]) / 32_768.0;
                let g = from + (to - from) * i as f32 / BLOCK as f32;
                // The other ear hears another part of it, which makes it wide.
                let x = read(n) * (1.0 - k) + read(n + 1) * k;
                let y = read(n + half) * (1.0 - k) + read(n + half + 1) * k;
                dark[i][0] += (x * 0.8 + y * 0.35) * g * l;
                dark[i][1] += (y * 0.8 + x * 0.35) * g * r;
                b.at += f64::from(b.rate * slow);
                if b.at >= s.data.len() as f64 {
                    b.at -= s.data.len() as f64;
                }
            }
        }

        let decks = &self.decks;
        self.tones.retain_mut(|t| {
            let Some(d) = decks.iter().find(|d| d.id == t.deck) else { return false };
            let g = d.gain * d.lines[t.line] * t.gain;
            let a = (t.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            let (l, r) = (a.cos() * g * 1.3, a.sin() * g * 1.3);
            let data = &t.sample.data;
            t.hold -= BLOCK as f32 / R;
            for i in 0..BLOCK {
                if t.wait > 0 {
                    t.wait -= 1;
                    continue;
                }
                let n = t.at as usize;
                let (n1, end) = match t.sample.round {
                    Some((from, to)) if n + 1 >= to => (from, true),
                    None if n + 1 >= data.len() => return false,
                    _ => (n + 1, false),
                };
                let k = (t.at - n as f64) as f32;
                let x = (f32::from(data[n.min(data.len() - 1)]) * (1.0 - k) + f32::from(data[n1]) * k) / 32_768.0;
                t.level = if t.hold > 0.0 { (t.level + t.up).min(1.0) } else { t.level - t.down };
                if t.level <= 0.0 {
                    return false;
                }
                t.lp += (x - t.lp) * t.tilt;
                let y = t.lp * t.level * t.level * (3.0 - 2.0 * t.level);
                song[i][0] += y * l;
                song[i][1] += y * r;
                wet[i][0] += y * l * t.wet * self.now[1];
                wet[i][1] += y * r * t.wet * self.now[1];
                t.at += f64::from(t.rate);
                if end && let Some((from, to)) = t.sample.round {
                    t.at -= (to - from) as f64;
                }
            }
            true
        });

        let give = 1.0 - self.duck.min(0.9);
        let cut = 1.0 - (-std::f32::consts::TAU * (15_000.0 * 0.03f32.powf(self.dull)) / R).exp();
        self.room.wet += (self.room.want - self.room.wet) * 0.02;
        for i in 0..BLOCK {
            let mut out = [0.0f32; 2];
            let w = self.room.run(wet[i][0], wet[i][1]);
            let w = [w.0 * self.room.wet * 1.5, w.1 * self.room.wet * 1.5];
            for c in 0..2 {
                let world = dry[i][c] + dark[i][c] * self.now[2] * (1.0 - self.duck * 0.5) + w[c];
                let m = &mut self.muffled[c * 2..c * 2 + 2];
                m[0] += (world - m[0]) * cut;
                m[1] += (m[0] - m[1]) * cut;
                out[c] = (m[1] + song[i][c] * self.now[1] * give * (1.0 - self.dull * 0.45)) * self.now[0] * 1.1;
            }
            // Never more than there is room for.
            let most = out[0].abs().max(out[1].abs());
            self.squeeze = if most > self.squeeze { self.squeeze + (most - self.squeeze) * 0.08 } else { self.squeeze * 0.99985 };
            let g = if self.squeeze > 0.6 { (0.6 + (self.squeeze - 0.6) * 0.35) / self.squeeze } else { 1.0 };
            for c in 0..2 {
                let x = out[c] * g;
                self.block[i * 2 + c] = if x.abs() > 0.7 { x.signum() * (0.7 + 0.3 * ((x.abs() - 0.7) / 0.3).tanh()) } else { x };
            }
        }
        self.next = 0;
    }
}

impl Iterator for Mixer {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.next >= self.block.len() {
            self.fill();
        }
        self.next += 1;
        Some(self.block[self.next - 1])
    }
}
