//! The music of the trailer, written to a file: `cargo run -p coldstart --example trailer_music -- music.wav`.
//! Two seconds to a bar, so that every cut falls on a beat, and eight bars to each part of the film.

use oz_sound::{band::{Band, Instrument::*}, mixer::{Command, Mixer}, score::{Plays::*, *}, tone::RATE};
use std::sync::{Arc, mpsc::channel};

/// What the last station still sends, as in the game, and its answer.
const TUNE: &str = "1 - 3 5 | 4 - 3 - | 2 - 4 3 | 1 - - - | 1 - 3 5 | 6 - 5 - | 4 3 2 7, | 1 - - -";
const ANSWER: &str = "5 - 1' 7 | 6 - 5 - | 4 - 6 5 | 3 - - - | 5 - 1' 7 | 2' - 1' - | 6 5 4 2 | 1 - - -";
/// As long as the film.
const SECONDS: usize = 104;

/// Its parts: the dark, the fight, the road, friends, the night, all of it, and the name.
static TRAILER: Piece = Piece {
    name: "COLD START", beat: 120.0, root: 38, mode: DORIAN, chords: &[(0, MINOR_CHORD), (10, MAJOR_CHORD), (5, MAJOR_CHORD), (0, MINOR_CHORD), (3, MAJOR_CHORD), (10, MAJOR_CHORD), (5, MAJOR_CHORD), (0, MINOR_CHORD)],
    lines: &[
        play(Drone, Under(1)).gain(0.26),
        play(Boom, Toll(2, 1)).gain(0.42).when("x...x.."),
        play(Boom, Toll(8, 1)).gain(0.62).when(".xxx.xx"),
        play(Piano, Tune(TUNE, 8)).gain(0.32).pan(-0.1).octave(1).when("x...x.x"),
        play(Heart, Beat("X x . .")).gain(0.30).when("x...x.."),
        play(Tick, Beat("x . o . x . o .")).gain(0.09).pan(0.5).when("x...x.."),
        play(Shiver, Pad(2)).gain(0.10).pan(-0.5).octave(1).when("x...x.."),
        play(Strings, Pad(3)).gain(0.15).pan(-0.3).octave(1).when(".xxx.xx"),
        play(Choir, Pad(3)).gain(0.17).pan(0.2).octave(1).when(".....xx"),
        play(Bass, Turn("0 . 0 0 0 . 0 0")).gain(0.34).when(".xxx.x."),
        play(Saw, Turn("0 0 . 0 0 . 0 . 0 0 . 0 1 . 0 .")).gain(0.24).pan(0.25).when(".x...x."),
        play(Cello, Turn("0 0 1 0 2 0 1 0 0 0 1 0 3 2 1 0")).gain(0.27).pan(-0.35).octave(1).when(".xx..x."),
        play(Lute, Turn("0 1 2 0 3 1 2 1")).gain(0.32).pan(0.4).octave(1).when("..xx..."),
        play(Harp, Turn("0 . 1 . 2 . 3 .")).gain(0.18).pan(-0.4).octave(1).when("...x..x"),
        play(Brass, Tune(TUNE, 8)).gain(0.27).pan(-0.15).octave(1).when(".x...x."),
        play(Viol, Tune(ANSWER, 8)).gain(0.22).pan(0.3).octave(1).when("..xx.x."),
        play(Taiko, Beat("X . . x . . X . X . . x . x X x")).gain(0.58).when(".xx..x."),
        play(Taiko, Beat("X . . . x . . . X . . x x . . .")).gain(0.40).when("...x..."),
        play(Frame, Beat("x . X o x . X x")).gain(0.24).pan(0.2).when("..xx.x."),
        play(Anvil, Beat(". . . . X . . . . . . . X . . x")).gain(0.17).pan(-0.4).when(".x...x."),
        play(Rise, Into(8)).gain(0.34).when("x.xxx.."),
    ], ..EMPTY
};

fn main() -> std::io::Result<()> {
    check(&TRAILER);
    let to = std::env::args().nth(1).unwrap_or_else(|| "trailer_music.wav".into());
    let (say, ears) = channel();
    for c in [Command::Band(Arc::new(Band::gather(4))), Command::Levels { all: 0.8, music: 0.8, world: 0.0 }, Command::Room { seconds: 2.2, dull: 0.4, wet: 0.35 }, Command::Music(Some(&TRAILER), 7)] { say.send(c).ok(); }
    let many = SECONDS * RATE as usize * 2;
    let bytes = (many * 2) as u32;
    let mut out = Vec::with_capacity(many * 2 + 44);
    // The few numbers a sound file begins with: two ears, sixteen bits.
    out.extend(b"RIFF"); out.extend((bytes + 36).to_le_bytes()); out.extend(b"WAVEfmt "); out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); out.extend(2u16.to_le_bytes()); out.extend(RATE.to_le_bytes()); out.extend((RATE * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes()); out.extend(16u16.to_le_bytes()); out.extend(b"data"); out.extend(bytes.to_le_bytes());
    out.extend(Mixer::new(ears).take(many).flat_map(|x| ((x.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes()));
    std::fs::write(to, out)
}
