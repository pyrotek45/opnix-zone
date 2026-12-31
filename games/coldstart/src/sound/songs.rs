//! The music. It is played as one goes: calm lines step back when something is after you, and
//! others come in. One tune runs under all of it: what the last station still sends.

use oz_sound::{band::Instrument::*, score::{Plays::*, *}};

/// What the station sends. Eight bars of four.
const TUNE: &str = "1 - 3 5 | 4 - 3 - | 2 - 4 3 | 1 - - - | 1 - 3 5 | 6 - 5 - | 4 3 2 7, | 1 - - -";
/// Its answer, for when somebody else is there to hear it.
const ANSWER: &str = "5 - 1' 7 | 6 - 5 - | 4 - 6 5 | 3 - - - | 5 - 1' 7 | 2' - 1' - | 6 5 4 2 | 1 - - -";

/// A line that goes no further than this keeps out of a fight.
const CALM: f32 = 1.3;

pub static TITLE: Piece = Piece {
    name: "STILL SENDING", beat: 72.0, root: 38, mode: DORIAN, chords: &[(0, MINOR_CHORD), (10, MAJOR_CHORD), (5, MAJOR_CHORD), (0, MINOR_CHORD), (3, MAJOR_CHORD), (10, MAJOR_CHORD), (5, MAJOR_CHORD), (0, SECOND)],
    lines: &[
        play(Drone, Under(1)).gain(0.24),
        play(Lute, Turn("0 . 1 2 . 3 2 1")).gain(0.30).pan(0.3),
        play(Piano, Tune(TUNE, 8)).gain(0.28).pan(-0.1).octave(1).when(".x.x"),
        play(Lute, Tune(ANSWER, 8)).gain(0.22).pan(-0.4).octave(1).when("..x."),
        play(Cello, Tune("1 - - - | 7, - - - | 4, - - - | 1 - - - | 3 - - - | 2 - - - | 4, - - - | 1 - - -", 8)).gain(0.20).pan(0.35).octave(1).when(".xxx"),
        play(Strings, Pad(3)).gain(0.12).pan(-0.35).octave(1).when("..xx"),
        play(Frame, Beat("X . . o . . x .")).gain(0.13).pan(0.2).when("..xx"),
        play(Wail, Stray(0.02)).gain(0.07).pan(0.7).octave(1),
    ], ..EMPTY
};
/// Kindling, and anywhere with a lit window.
pub static HOME: Piece = Piece {
    name: "THE LAST LIT WINDOW", beat: 80.0, root: 43, mode: DORIAN, chords: &[(0, MINOR_CHORD), (0, MINOR_CHORD), (5, MAJOR_CHORD), (5, MAJOR_CHORD), (3, MAJOR_CHORD), (10, MAJOR_CHORD), (0, MINOR_CHORD), (0, SECOND)],
    lines: &[
        play(Lute, Turn("0 . 2 1 . 3 1 2")).gain(0.30).pan(0.35),
        play(Bass, Turn("0 - - . 0 - . .")).gain(0.24),
        play(Reed, Tune(TUNE, 8)).gain(0.16).pan(-0.3).when(".x.x"),
        play(Piano, Tune(ANSWER, 8)).gain(0.20).pan(0.1).when("..xx"),
        play(Frame, Beat("x . o . x o . o")).gain(0.12).pan(0.2).when(".xxx"),
        play(Strings, Pad(3)).gain(0.09).pan(-0.4).octave(1).when("...x"),
    ], ..EMPTY
};
pub static STREETS: Piece = Piece {
    name: "NOBODY AT THE CROSSING", beat: 66.0, root: 36, mode: MINOR, chords: &[(0, MINOR_NINTH), (0, MINOR_NINTH), (8, MINOR_MAJOR_SEVENTH), (5, MINOR_CHORD), (0, MINOR_NINTH), (3, MAJOR_CHORD), (1, MAJOR_CHORD), (0, FIFTH)],
    lines: &[
        play(Drone, Under(1)).gain(0.28),
        play(Piano, Tune("1 - - 5 | b3 - - - | . . 4 3 | 2 - - - | 1 - - 5 | 6 - - - | . . 5 4 | 1 - - -", 8)).gain(0.24).pan(0.2).octave(1).when("x.x.").until(CALM),
        play(Glass, Pad(2)).gain(0.10).pan(-0.5).octave(2).when(".x.x"),
        play(Chain, Stray(0.03)).gain(0.06).pan(0.7).until(CALM),
        play(Lute, Turn("0 . . 2 . . 1 .")).gain(0.18).pan(0.4).when("..xx").until(CALM),
        play(Bass, Turn("0 - . 0 0 - . 0")).gain(0.32).from(0.7),
        play(Tick, Beat("X x x x X x x x")).gain(0.09).pan(-0.4).from(0.7),
        play(Shiver, Pad(2)).gain(0.12).pan(-0.4).octave(1).from(0.8),
        play(Saw, Turn("0 0 . 0 0 . 0 . 0 0 . 0 1 . 0 .")).gain(0.22).pan(0.2).from(1.4),
        play(Taiko, Beat("X . . x . . X . X . . x . x X x")).gain(0.52).from(1.4),
        play(Anvil, Beat(". . . . X . . . . . . . X . . x")).gain(0.12).pan(0.5).from(1.4),
        play(Brass, Tune("1 - - - | - - - - | b2 - - - | 1 - - - | 3 - - - | 2 - - - | b2 - - - | 1 - - -", 8)).gain(0.18).pan(-0.3).when(".x").from(1.5),
        play(Rise, Into(4)).gain(0.17).from(1.0),
    ], ..EMPTY
};
/// Woods, hills and fields: a guitar, and room round it.
pub static ROADS: Piece = Piece {
    name: "MORE ROAD THAN MAP", beat: 76.0, root: 40, mode: DORIAN, chords: &[(0, MINOR_CHORD), (10, MAJOR_CHORD), (5, MAJOR_CHORD), (0, MINOR_CHORD), (0, MINOR_CHORD), (3, MAJOR_CHORD), (10, SUSPENDED), (0, SECOND)],
    lines: &[
        play(Lute, Turn("0 . 1 . 3 2 . 1")).gain(0.28).pan(0.3).when("xx.x").until(CALM),
        play(Viol, Tune("5 - - - | 4 - 3 - | 2 - - - | 1 - - - | 3 - 5 - | 6 - 5 - | 4 - 2 - | 1 - - -", 8)).gain(0.12).pan(-0.4).octave(1).when(".x.x").until(CALM),
        play(Harp, Turn("0 . . 1 . . 2 .")).gain(0.14).pan(-0.2).octave(1).when("..xx"),
        play(Drone, Under(1)).gain(0.17),
        play(Creak, Stray(0.02)).gain(0.07).pan(-0.8).until(CALM),
        play(Bass, Turn("0 - . 0 . 0 0 .")).gain(0.30).from(0.7),
        play(Frame, Beat("X . x . . x X .")).gain(0.24).pan(0.1).from(0.7),
        play(Lute, Turn("0 1 2 0 3 1 2 1 0 1 2 0 3 2 1 0")).gain(0.32).pan(0.4).from(1.4),
        play(Taiko, Beat("X . x . . X . x X . x . X x . x")).gain(0.50).from(1.4),
        play(Cello, Turn("0 0 1 0 2 0 1 0 0 0 1 0 3 2 1 0")).gain(0.28).pan(-0.3).octave(1).from(1.4),
        play(Rise, Into(4)).gain(0.17).from(1.0),
    ], ..EMPTY
};
/// The ash, the glass, the white: where nothing was meant to be left.
pub static WASTES: Piece = Piece {
    name: "WHERE THE SKY CAME DOWN", beat: 52.0, root: 34, mode: PHRYGIAN, chords: &[(0, FIFTH), (0, FIFTH), (1, MAJOR_CHORD), (0, FIFTH), (8, MAJOR_CHORD), (0, FLAT_SECOND), (1, CLUSTER), (0, FIFTH)],
    lines: &[
        play(Drone, Under(1)).gain(0.34),
        play(Glass, Pad(3)).gain(0.14).pan(0.4).octave(2),
        play(Choir, Tune("5 - - - | - - 4 - | b2 - - - | 1 - - - | - - - - | 6 - - - | 5 - - - | - - - -", 8)).gain(0.10).octave(1).when(".x.x"),
        play(Bell, Toll(8, 1)).gain(0.13).pan(-0.5).until(CALM),
        play(Wail, Stray(0.04)).gain(0.09).pan(0.7).octave(1),
        play(Heart, Beat("X . . .")).gain(0.36).from(0.7),
        play(Bass, Turn("0 - 0 - . . 0 0")).gain(0.32).from(0.7),
        play(Saw, Turn("0 . 0 0 . 0 1 .")).gain(0.24).from(1.4),
        play(Taiko, Beat("X . X . . x . x")).gain(0.55).from(1.4),
        play(Men, Turn("0 - . . 1 - . .")).gain(0.24).pan(-0.2).octave(1).from(1.5),
        play(Rise, Into(4)).gain(0.18).from(1.0),
    ], ..EMPTY
};
/// Behind boards, with the lamp out.
pub static CURFEW: Piece = Piece {
    name: "KEEP LOW, KEEP QUIET", beat: 58.0, root: 35, mode: LOCRIAN, chords: &[(0, DIMINISHED), (0, DIMINISHED), (1, MAJOR_CHORD), (0, CLUSTER), (0, DIMINISHED), (6, FIFTH), (1, FLAT_SECOND), (0, DIMINISHED)],
    lines: &[
        play(Drone, Under(1)).gain(0.32),
        play(Heart, Beat("X x . .")).gain(0.26),
        play(Tick, Beat("x . . . o . . .")).gain(0.07).pan(0.5).until(CALM),
        play(Shiver, Pad(2)).gain(0.09).pan(-0.5).octave(1).when(".x.x"),
        play(Bones, Stray(0.05)).gain(0.08).pan(-0.7),
        play(Box, Tune("1 - . . | . . 3 - | . . . . | 2 - . . | . . . . | 1 - . . | . . . . | . . . .", 8)).gain(0.13).pan(0.3).octave(3).when("..x.").until(CALM),
        play(Bass, Turn("0 . 0 . . 0 . 0")).gain(0.34).from(0.7),
        play(Saw, Turn("0 0 . 0 1 . 0 0 0 0 . 0 1 . 2 1")).gain(0.24).pan(0.25).from(1.4),
        play(Taiko, Beat("X . x X . x X . X . x X . x X x")).gain(0.56).from(1.4),
        play(Anvil, Beat(". . X . . . X . . . X . . X . X")).gain(0.13).pan(-0.5).from(1.4),
        play(Brass, Tune("1 - - - | b2 - - - | 1 - - - | b5 - - - | 1 - - - | b2 - - - | 3 - b2 - | 1 - - -", 8)).gain(0.20).pan(-0.2).from(1.5),
        play(Rise, Into(4)).gain(0.20).from(0.9),
    ], ..EMPTY
};
/// Going up.
pub static TOWER: Piece = Piece {
    name: "STAIRS, ALL THE WAY", beat: 88.0, root: 38, mode: HUNGARIAN, chords: &[(0, MINOR_CHORD), (0, MINOR_CHORD), (8, MAJOR_CHORD), (7, SEVENTH), (0, MINOR_CHORD), (3, MAJOR_CHORD), (8, MAJOR_CHORD), (7, SEVENTH)],
    lines: &[
        play(Drone, Under(1)).gain(0.24),
        play(Box, Turn("0 . 1 . 2 . 3 .")).gain(0.18).pan(0.4).octave(2).when("x.xx").until(CALM),
        play(Tick, Beat("X . x . X . x .")).gain(0.08).pan(-0.5),
        play(Cello, Tune("1 - 2 - | 3 - - - | 6, - 7, - | 1 - - - | 1 - 2 - | 3 - 5 - | 6 - 5 - | 7, - - -", 8)).gain(0.18).pan(0.3).octave(1).when(".x.x"),
        play(Bass, Turn("0 . 0 . 0 . 1 .")).gain(0.32).from(0.7),
        play(Shiver, Turn("0 1 2 1 3 1 2 1")).gain(0.18).pan(-0.3).octave(1).from(1.3),
        play(Taiko, Beat("X . . X . . X . X . x X . x X x")).gain(0.52).from(1.4),
        play(Brass, Turn("0 - . 0 1 - . 0")).gain(0.20).pan(-0.2).when(".x").from(1.5),
        play(Rise, Into(4)).gain(0.18).from(1.0),
    ], ..EMPTY
};
/// One of the great ones is here.
pub static GREAT: Piece = Piece {
    name: "SOMETHING THAT SIZE", beat: 116.0, root: 33, mode: PHRYGIAN, chords: &[(0, FIFTH), (0, FIFTH), (1, FIFTH), (0, FIFTH), (3, FIFTH), (1, FIFTH), (0, FIFTH), (6, CLUSTER)],
    sudden: true,
    lines: &[
        play(Saw, Turn("0 0 . 0 0 . 0 0 . 0 0 . 1 . 0 .")).gain(0.27).pan(0.2),
        play(Taiko, Beat("X . x . X x . x X . x X . x X x")).gain(0.58),
        play(Bass, Turn("0 - . 0 0 - . 0")).gain(0.34),
        play(Anvil, Beat(". . . . X . . . . . . . X . x .")).gain(0.15).pan(-0.5),
        play(Brass, Tune("1 - - - | 1 - b2 - | 3 - - - | b2 - - - | 5 - - - | 4 - 3 - | b2 - - - | 1 - - -", 8)).gain(0.24).pan(-0.2).when(".xxx"),
        play(Men, Turn("0 - - - 1 - 0 -")).gain(0.20).octave(1).when("..xx"),
        play(Rise, Into(4)).gain(0.20),
    ], ..EMPTY
};
/// Behind the wheel.
pub static DRIVE: Piece = Piece {
    name: "WINDOWS DOWN", beat: 112.0, root: 40, mode: DORIAN, chords: &[(0, MINOR_CHORD), (0, MINOR_CHORD), (10, MAJOR_CHORD), (5, MAJOR_CHORD), (0, MINOR_CHORD), (3, MAJOR_CHORD), (10, MAJOR_CHORD), (5, MAJOR_CHORD)],
    lines: &[
        play(Bass, Turn("0 0 . 0 0 . 0 1")).gain(0.34),
        play(Lute, Turn("0 . 2 3 . 2 1 .")).gain(0.30).pan(0.35),
        play(Frame, Beat("X . o . x . o o")).gain(0.24),
        play(Stick, Beat("x o x o x o x o")).gain(0.09).pan(-0.4),
        play(Lute, Tune(TUNE, 8)).gain(0.24).pan(-0.3).octave(1).when(".x.x"),
        play(Reed, Tune(ANSWER, 8)).gain(0.14).pan(0.1).octave(1).when("..x."),
        play(Strings, Pad(3)).gain(0.11).pan(-0.4).octave(1).when("..xx"),
        play(Taiko, Beat("X . . x X . . .")).gain(0.40).from(1.3),
    ], ..EMPTY
};
/// By a fire, with others.
pub static CAMP: Piece = Piece {
    name: "WHO HAS THE NEXT WATCH", beat: 64.0, bar: 3, root: 43, mode: DORIAN, chords: &[(0, MINOR_CHORD), (5, MAJOR_CHORD), (10, MAJOR_CHORD), (0, MINOR_CHORD), (3, MAJOR_CHORD), (10, MAJOR_CHORD), (5, MAJOR_CHORD), (0, SECOND)],
    lines: &[
        play(Lute, Turn("0 1 2 3 2 1")).gain(0.28).pan(0.3),
        play(Reed, Tune("5 - 3 | 4 - - | 2 - 4 | 1 - - | 3 - 5 | 2 - - | 4 3 2 | 1 - -", 8)).gain(0.13).pan(-0.3).when(".x.x"),
        play(Cello, Tune("1 - - | 4, - - | 7, - - | 1 - - | 3 - - | 7, - - | 4, - - | 1 - -", 8)).gain(0.16).pan(0.1).octave(1).when("..xx"),
        play(Drone, Under(1)).gain(0.10),
    ], ..EMPTY
};
pub static DOWN: Piece = Piece {
    name: "LOW CHARGE", beat: 46.0, root: 36, chords: &[(0, MINOR_CHORD), (8, MAJOR_CHORD), (5, MINOR_CHORD), (7, SUSPENDED)],
    sudden: true,
    lines: &[
        play(Drone, Under(1)).gain(0.32),
        play(Heart, Beat("X x . .")).gain(0.36),
        play(Piano, Tune("5 - - 3 | 4 - - - | 2 - - 1 | 7, - - -", 4)).gain(0.24).octave(1),
        play(Glass, Pad(2)).gain(0.10).octave(2),
    ], ..EMPTY
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_can_be_played() {
        for piece in [&TITLE, &HOME, &STREETS, &ROADS, &WASTES, &CURFEW, &TOWER, &GREAT, &DRIVE, &CAMP, &DOWN] { oz_sound::score::check(piece) }
    }
}
