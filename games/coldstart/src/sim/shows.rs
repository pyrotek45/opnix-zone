//! What goes on by itself of what somebody turned on: programmes, songs, voices, and telephones that ring.
//! Only what is on and on which channel goes over the line; the rest every machine tells from the clock they share.

use super::{
    game::{Game, News, STEP, Tell},
    touch::{How, Spot, State},
};
use crate::data::{
    cues::Cue,
    shows::{CALLS, LINE, LULLABY, REST, RINGS, SAYS, SONGS, Show, Song, Station},
    touch::Touchy,
};
use glam::Vec3;

/// Metres within which a set is listened to.
const EARS: f32 = 17.0;
/// What a telephone's channel is while it rings; while somebody talks it is the number of the call, from one on.
pub const RINGING: u8 = 200;
/// Seconds it rings until whoever it is gives up, and seconds between two tries at having one ring near somebody.
const RINGS_FOR: f32 = 15.0;
const TRIES_EVERY: f32 = 50.0;
/// How often such a try succeeds, and how near to somebody it has to be, and how far (m).
const RINGS_CHANCE: f32 = 0.45;
const RINGS_NEAR: (f32, f32) = (3.0, 22.0);
/// How far a telephone is heard by what listens (m).
const RINGS_FAR: f32 = 24.0;
/// So many words are said with one breath of the little loudspeaker, in seconds.
const BREATH: f64 = 1.5;

/// Whether that is a telephone that rings, or is talked on.
pub fn is_phone(what: Touchy) -> bool { matches!(what, Touchy::Telephone | Touchy::PhoneBox) }

/// Whether a moment every so many seconds lies between then and now.
fn passes(was: f64, now: f64, every: f64) -> bool { (was / every).floor() != (now / every).floor() }

/// The note of a song that begins between then and now: how much faster it is played than it was recorded.
fn note(s: &Song, was: f64, now: f64) -> Option<(f32, bool)> {
    if !passes(was, now, s.beat) { return None }
    let beat = (now / s.beat).floor() as usize % s.notes.len();
    let n = s.notes[beat];
    (n != REST).then(|| (s.up * 2.0_f32.powf(f32::from(n) / 12.0), beat.is_multiple_of(8)))
}

impl Game {
    /// Every step, on every machine.
    pub(super) fn shows_step(&mut self) {
        let (now, was) = (self.clock, self.clock - f64::from(STEP));
        let me = self.hero.at;
        let on: Vec<(Spot, State)> = self.touches.iter().filter(|(_, s)| s.on && !s.broken).map(|(k, s)| (*k, *s)).collect();
        for (spot, s) in on {
            let Some(t) = self.touch(spot) else { continue };
            let at = t.aim();
            if at.distance(me) > EARS { continue }
            match t.what {
                Touchy::Television => {
                    let show = Show::on(s.turn);
                    let (rate, behind) = show.voice();
                    self.speaks(show.lines(), at, rate, (was, now), s.t);
                    if let Some(cue) = behind && passes(was - 4.1, now - 4.1, LINE) { self.here(News::Played { cue, at, rate: 1.0 }) }
                }
                Touchy::Radio => {
                    let station = Station::on(s.turn);
                    if let Some(song) = station.song() { self.plays(song, at, (was, now)) }
                    self.speaks(station.lines(), at, 0.9, (was, now), s.t);
                    if station == Station::Numbers && passes(was, now, LINE / 2.0) { self.here(News::Played { cue: Cue::Static, at, rate: 1.1 }) }
                }
                Touchy::Jukebox => self.plays(&SONGS[usize::from(s.turn) % SONGS.len()], at, (was, now)),
                Touchy::MusicBox => self.plays(&LULLABY, at, (was, now)),
                w if is_phone(w) && s.turn == RINGING => if passes(was, now, RINGS) || s.t <= STEP { self.here(News::Played { cue: Cue::Phone, at, rate: 1.0 }) },
                w if is_phone(w) && s.turn > 0 => {
                    let said = |t: f32| (t / SAYS) as usize;
                    let call = CALLS[usize::from(s.turn - 1) % CALLS.len()];
                    if said(s.t) != said(s.t - STEP) && let Some(words) = call.get(said(s.t)) { self.says_on(at, words, 1.1) }
                }
                _ => {}
            }
        }
        if self.keeps && self.steps.is_multiple_of((TRIES_EVERY / STEP) as u64) && self.steps > 0 && self.rng.chance(RINGS_CHANCE) { self.somebody_rings(); }
    }

    /// The line that is said just now, when it begins; and at once when it has only just been turned on.
    fn speaks(&mut self, lines: &[&'static str], at: Vec3, rate: f32, (was, now): (f64, f64), since: f32) {
        if lines.is_empty() { return }
        let n = (now / LINE).floor() as usize;
        let words = lines[n % lines.len()];
        if words.is_empty() { return }
        let into = now - (now / LINE).floor() * LINE;
        // Turned on in the last moment of a line, it waits for the next.
        let begins = passes(was, now, LINE) || since > 0.15 && since - STEP <= 0.15 && into < LINE - 1.5;
        if begins { self.says_on(at, words, rate) }
        else if passes(was, now, BREATH) && into < words.len() as f64 * 0.055 { self.here(News::Played { cue: Cue::Telly, at, rate }) }
    }
    fn says_on(&mut self, at: Vec3, words: &str, rate: f32) {
        self.here(News::Speech { at: at + Vec3::Y * 0.45, words: words.into() });
        self.here(News::Played { cue: Cue::Telly, at, rate });
    }
    fn plays(&mut self, song: &Song, at: Vec3, (was, now): (f64, f64)) {
        let Some((rate, first)) = note(song, was, now) else { return };
        self.here(News::Played { cue: Cue::Note, at, rate });
        if first { self.here(News::Played { cue: Cue::Thunk, at, rate: 0.7 }) }
    }

    /// A telephone somewhere near one of them begins to ring.
    pub fn somebody_rings(&mut self) -> bool {
        if !self.at_leisure() || self.phase().curfew() { return false }
        let all: Vec<Vec3> = self.everybody().collect();
        let me = all[self.rng.below(all.len())];
        let near: Vec<Spot> = self.touches_near(me, RINGS_NEAR.1).into_iter().filter(|(s, t)| is_phone(t.what) && t.aim().distance(me) > RINGS_NEAR.0 && !self.touches.contains_key(s)).map(|(s, _)| s).collect();
        let Some(spot) = self.rng.pick(&near).copied() else { return false };
        self.rings(spot);
        true
    }
    /// That one rings. On the machine that keeps the world.
    pub fn rings(&mut self, spot: Spot) {
        let Some(t) = self.touch(spot) else { return };
        let s = State { on: true, turn: RINGING, left: RINGS_FOR, ..State::default() };
        self.touches.insert(spot, s);
        self.tell(Tell::Touched { chunk: spot.0, n: spot.1, how: How::Rests, state: s, words: String::new() });
        self.heard(t.aim(), RINGS_FAR);
    }
    /// Somebody lifts one that rings, or puts one down that was talked on: how it is then, and what is said first.
    pub(super) fn lifted(&mut self, s: &mut State) -> String {
        s.t = 0.0;
        if s.turn != RINGING { (s.on, s.turn, s.left) = (false, 0, 0.8); return String::new() }
        let call = self.rng.below(CALLS.len());
        (s.on, s.turn, s.left) = (true, call as u8 + 1, SAYS * (CALLS[call].len() as f32 + 0.4));
        CALLS[call][0].into()
    }
}
