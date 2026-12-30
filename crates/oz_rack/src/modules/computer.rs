//! The studio computer's box of jacks: a song goes in, and out come notes, gates and moving
//! knobs for everything that is plugged into it.

use super::kit::*;
use crate::score::{BAR, Event, NOWHERE, REST, TICKS, TRACKS, VOLTS};

const HANDS: &[&str] = &["1", "2", "3", "4", "5", "6", "7", "8"];
/// Notes that sound at once, on all tracks together.
const MOST: usize = 96;
const NEVER: u64 = u64::MAX;

#[derive(Clone, Copy)]
struct Sounding {
    track: u8,
    note: u8,
    off: u64,
}

/// What still has to go down a cable: sixteen a block fit.
struct Queue {
    all: [Event; 128],
    n: usize,
}

impl Queue {
    fn put(&mut self, e: Event) {
        if self.n < self.all.len() {
            self.all[self.n] = e;
            self.n += 1;
        }
    }
}

struct Player {
    last: Option<u64>,
    on: [Sounding; MOST],
    n: usize,
    out: [Queue; TRACKS],
    pitch: [f32; TRACKS],
    again: [bool; TRACKS],
    motion: [f32; TRACKS],
    slew: [f32; TRACKS],
    /// Knobs that are being moved, by track.
    moved: [[u16; 4]; TRACKS],
}

impl Player {
    fn start(&mut self, track: usize, note: u8, vel: u8, off: u64) {
        self.end(|s| s.track as usize == track && s.note == note);
        if self.n < MOST {
            self.on[self.n] = Sounding { track: track as u8, note, off };
            self.n += 1;
            self.out[track].put(Event::On(note, vel));
            self.pitch[track] = (note as f32 - 60.0) / 12.0;
            self.again[track] = true;
        }
    }

    fn end(&mut self, which: impl Fn(&Sounding) -> bool) {
        let mut k = 0;
        while k < self.n {
            if which(&self.on[k]) {
                let s = self.on[k];
                self.out[s.track as usize].put(Event::Off(s.note));
                self.n -= 1;
                self.on[k] = self.on[self.n];
            } else {
                k += 1;
            }
        }
    }

    fn free(&mut self, track: usize, but: impl Fn(u16) -> bool) {
        for k in &mut self.moved[track] {
            if *k != NOWHERE && !but(*k) {
                self.out[track].put(Event::Free(*k as u8));
                *k = NOWHERE;
            }
        }
    }
}

pub fn all() -> Vec<Def> {
    let mut ctls: Vec<Ctl> = (0..TRACKS).map(|n| led(HANDS[n], [Tint::Red, Tint::Amber, Tint::Green, Tint::Cyan, Tint::Blue, Tint::Violet, Tint::White, Tint::Amber][n])).collect();
    ctls.extend(["MIDI 1", "MIDI 2", "MIDI 3", "MIDI 4", "MIDI 5", "MIDI 6", "MIDI 7", "MIDI 8"].map(out));
    ctls.extend(["PITCH 1", "PITCH 2", "PITCH 3", "PITCH 4", "PITCH 5", "PITCH 6", "PITCH 7", "PITCH 8"].map(out));
    ctls.extend(["GATE 1", "GATE 2", "GATE 3", "GATE 4", "GATE 5", "GATE 6", "GATE 7", "GATE 8"].map(out));
    ctls.extend(["MOVE 1", "MOVE 2", "MOVE 3", "MOVE 4", "MOVE 5", "MOVE 6", "MOVE 7", "MOVE 8"].map(out));
    ctls.extend([out("CLOCK"), out("START"), sw("HANDS PLAY", HANDS, 0)]);
    vec![def("computer", "STUDIO COMPUTER", Machine, "Plays everything you plug into it. Draw patterns, put them in order, and the whole room is in your song: MIDI to synths and drum machines, PITCH and GATE to a rack, MOVE to anything with a knob.", &ctls, |_| {
        let mut p = Player {
            last: None, on: [Sounding { track: 0, note: 0, off: 0 }; MOST], n: 0, out: std::array::from_fn(|_| Queue { all: [Event::Off(0); 128], n: 0 }),
            pitch: [0.0; TRACKS], again: [false; TRACKS], motion: [0.0; TRACKS], slew: [0.0; TRACKS], moved: [[NOWHERE; 4]; TRACKS],
        };
        Box::new(move |io| {
            // Hands first: what somebody plays at the computer goes to the track they are on.
            for n in io.notes {
                if n.on {
                    p.start(io.sw(0).min(TRACKS - 1), n.note, (n.vel * 127.0).clamp(1.0, 127.0) as u8, NEVER);
                } else {
                    p.end(|s| s.note == n.note && s.off == NEVER);
                }
            }
            let now = (io.beat.beat * (TICKS * 4) as f64 + 1e-6).max(0.0) as u64;
            let song = io.score.filter(|_| io.beat.playing);
            if let Some(song) = song {
                // (After a jump it goes on from there, without playing all that was skipped.)
                let from = match p.last { Some(l) if l <= now && now - l < 64 => l + 1, _ => now };
                for tick in from..=now {
                    p.end(|s| s.off <= tick);
                    let at = song.at(tick);
                    if tick % TICKS as u64 == 0 {
                        for t in 0..TRACKS {
                            let lanes = at.and_then(|a| song.patterns.get(a.pattern)?.parts.get(t)).map_or(&[][..], |p| &p.lanes);
                            p.free(t, |k| lanes.iter().any(|l| l.at == k));
                            let Some(a) = at else { continue };
                            for l in lanes {
                                let v = l.steps.get((a.tick / TICKS) as usize).copied().unwrap_or(REST);
                                match l.at {
                                    _ if v == REST => {}
                                    VOLTS => p.motion[t] = v as f32 / 50.0,
                                    k if k < 256 => {
                                        p.out[t].put(Event::Knob(k as u8, v));
                                        if !p.moved[t].contains(&k) && let Some(free) = p.moved[t].iter_mut().find(|m| **m == NOWHERE) {
                                            *free = k;
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    let Some(at) = at else { continue };
                    let solo = song.tracks.iter().any(|t| t.solo);
                    for t in 0..TRACKS {
                        if at.mutes >> t & 1 == 1 || song.tracks.get(t).is_some_and(|t| t.mute || solo && !t.solo) {
                            p.end(|s| s.track as usize == t && s.off != NEVER);
                            continue;
                        }
                        song.starts(t, &at, |note, vel, long| p.start(t, note, vel, tick + long as u64));
                    }
                }
                p.last = Some(now);
            } else if p.last.take().is_some() {
                p.end(|s| s.off != NEVER);
                (0..TRACKS).for_each(|t| p.free(t, |_| false));
            }
            for t in 0..TRACKS {
                let any = p.on[..p.n].iter().any(|s| s.track as usize == t);
                let again = std::mem::take(&mut p.again[t]);
                let q = &mut p.out[t];
                for s in 0..BLOCK {
                    let v = if s < q.n { q.all[s].pack() } else { 0.0 };
                    io.o(t, s, v);
                    io.o(TRACKS + t, s, p.pitch[t]);
                    // (Down for a moment before a new note, so an envelope starts again.)
                    io.o(TRACKS * 2 + t, s, if any && !(again && s < BLOCK / 2) { GATE } else { 0.0 });
                    p.slew[t] += (p.motion[t] - p.slew[t]) * 0.004;
                    io.o(TRACKS * 3 + t, s, p.slew[t]);
                }
                let gone = q.n.min(BLOCK);
                q.all.copy_within(gone..q.n, 0);
                q.n -= gone;
                io.led(t, any as u8 as f32);
            }
            let play = io.beat.playing;
            for s in 0..BLOCK {
                let b = io.beat_at(s) * 4.0;
                io.o(TRACKS * 4, s, if play && b.part() < 0.5 { GATE } else { 0.0 });
                io.o(TRACKS * 4 + 1, s, if play && b < 0.5 { GATE } else { 0.0 });
            }
            // Where it is, for whoever draws it.
            io.mem[0] = if play { now as f64 } else { -1.0 };
            io.mem[1] = song.and_then(|s| s.at(now)).map_or(-1.0, |a| a.end as f64 * BAR as f64);
        })
    }).deck(8.4, 8.4)]
}
