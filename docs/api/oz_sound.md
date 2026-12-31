# `oz_sound`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_sound`

`oz_sound` - everything heard, made from nothing while the game runs. No recordings, no
Bevy: `oz_engine::speaker` plays it.

* [`tone`] - draws sounds: noise, strings, struck things, throats, onto a [`tone::Tape`].
* [`band`] - three dozen instruments made with it.
* [`score`] - music as data, played live and changing with how much is going on.
* [`shelf`] - a game's own sounds, made in the background when first wanted.
* [`mixer`] - puts it all left, right, behind walls and in a room.


## `oz_sound::band`

Who plays the music: each instrument drawn once at a few pitches, and played from there.

```rust
pub struct Sample {
    pub data: Vec<i16>,
    pub note: f32,
    /// Where it goes round, for those that hold.
    pub round: Option<(usize, usize)>,
}
```

A sound that has been made, and the note it was made at.

```rust
pub enum Instrument {
    Strings,
    Shiver,
    Cello,
    Bass,
    Viol,
    Choir,
    Child,
    Men,
    Organ,
    Reed,
    Brass,
    Glass,
    Drone,
    Saw,
    Piano,
    Box,
    Bell,
    Lute,
    Harp,
    Wail,
    Taiko,
    Frame,
    Heart,
    Stick,
    Bones,
    Anvil,
    Chain,
    Tick,
    Boom,
    Creak,
    Drip,
    Rise,
    Breath,
}
```

Everyone who can play. Those from `Taiko` on are struck or blown and have no note.

* `pub fn playing(self) -> Playing`
* `pub fn trim(self) -> f32` - How loud each is let be. The low ones are felt before they are heard, and hide the rest. What it is multiplied by to be as loud as the others.

```rust
pub struct Playing {
    /// Sounds for as long as the note is held, rather than dying away by itself.
    pub holds: bool,
    pub tuned: bool,
    /// Seconds to come in, and to let go.
    pub up: f32,
    pub down: f32,
    /// How much of it goes to the room.
    pub wet: f32,
}
```

How an instrument behaves.

```rust
pub struct Band { /* private fields */ }
```

* `pub fn gather(hands: usize) -> Self` - Draws them all, as many at once as there are hands for it.
* `pub fn near(&self, who: Instrument, note: f32) -> Option<&Arc<Sample>>` - The sample made nearest to this note.
* `pub fn weigh(&self) -> usize` - Bytes of memory it takes.


## `oz_sound::mixer`

Where it all comes together, live: voices placed left and right and behind walls, the
room they are in, and the music, which is played note by note as it is needed.

```rust
pub const BLOCK: usize = 128;
```

Frames worked out at a time: 4 ms.

```rust
pub enum Bus {
    /// What the player does, and what is done to them.
    Player,
    /// Everything else in the world. It has a volume of its own.
    World,
    /// Menus: never slowed or muffled with the world.
    Menu,
}
```

What each sound answers to: its own volume, and what it gives way to.

```rust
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
```

A sound played once.

```rust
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
```

What the mixer can be told, from any thread.

```rust
pub const LOOPS: usize = 6;
```

How many [`Command::Loop`]s there are.

```rust
pub struct Mixer { /* private fields */ }
```

An endless stream of samples, left and right in turn, at [`RATE`]. Hand it to whatever
plays sound and keep the other end of the channel.

* `pub fn new(ears: Receiver<Command>) -> Self`


## `oz_sound::score`

Music that is played as the game runs. A [`Piece`] says who plays, what they play, and how
much has to be going on before they come in; a [`Deck`] plays it, a little differently every
time, as notes for the [`crate::mixer`].

```rust
pub enum Plays {
    /// Holds this many notes of the chord, bar after bar.
    Pad(u8),
    /// One low note held under everything: which step of the scale.
    Under(i8),
    /// A bar of steps: 0 to 7 is a note of the chord from the bottom up, `-` holds, `.` rests.
    Turn(&'static str),
    /// A tune in steps of the scale, over this many bars. `'` is up and `,` down an octave.
    Tune(&'static str, u32),
    /// Now and then, a note of the scale, with nobody asking: how likely each beat.
    Stray(f32),
    /// A bar of blows: `X` hard, `x` soft, `o` hardly.
    Beat(&'static str),
    /// Once every so many bars, one note of the scale.
    Toll(u32, i8),
    /// Backwards, so that it arrives on the first beat of every so many bars.
    Into(u32),
}
```

What a player does.

```rust
pub struct Line {
    pub who: Instrument,
    /// How much has to be going on: it comes in at the first and is gone after the second.
    pub intensity: (f32, f32),
    pub gain: f32,
    pub pan: f32,
    pub octave: i8,
    /// Which stretches of eight bars it plays in, going round (`x.xx`); empty is all of them.
    pub when: &'static str,
    pub plays: Plays,
}
```

One player's part in a [`Piece`]. Begin with [`play`] and say what is out of the ordinary.

* `pub const fn gain(mut self, gain: f32) -> Self` - How loud; most are between 0.1 and 0.5.
* `pub const fn pan(mut self, pan: f32) -> Self` - -1 is the left ear, 1 the right.
* `pub const fn octave(mut self, octave: i8) -> Self`
* `pub const fn when(mut self, when: &'static str) -> Self` - Which stretches of eight bars it plays in, going round: `x.xx` rests in the second.
* `pub const fn from(mut self, intensity: f32) -> Self` - Comes in once this much is going on.
* `pub const fn until(mut self, intensity: f32) -> Self` - Goes quiet above this.

```rust
pub struct Piece {
    pub name: &'static str,
    /// Beats a minute.
    pub beat: f32,
    /// Beats in a bar.
    pub bar: u32,
    /// The note everything stands on (69 is the A everyone tunes to).
    pub root: i8,
    /// How far above the root each step of its scale is.
    pub mode: [i8; 7],
    /// One to a bar: how far above the root, and what is on it.
    pub chords: &'static [(i8, &'static [i8])],
    pub lines: &'static [Line],
    /// Begins at once, over whatever was there.
    pub sudden: bool,
}
```

```rust
pub const MINOR: [i8; 7] = [0, 2, 3, 5, 7, 8, 10];
```

Scales: how far each step is above the root.

```rust
pub const HARMONIC: [i8; 7] = [0, 2, 3, 5, 7, 8, 11];
```

```rust
pub const PHRYGIAN: [i8; 7] = [0, 1, 3, 5, 7, 8, 10];
```

```rust
pub const DORIAN: [i8; 7] = [0, 2, 3, 5, 7, 9, 10];
```

```rust
pub const LOCRIAN: [i8; 7] = [0, 1, 3, 5, 6, 8, 10];
```

```rust
pub const HUNGARIAN: [i8; 7] = [0, 2, 3, 6, 7, 8, 11];
```

```rust
pub const MINOR_CHORD: &[i8] = &[0, 3, 7, 12];
```

Chords: the notes on top of a root, from the bottom up.

```rust
pub const MAJOR_CHORD: &[i8] = &[0, 4, 7, 12];
```

```rust
pub const DIMINISHED: &[i8] = &[0, 3, 6, 9];
```

```rust
pub const SUSPENDED: &[i8] = &[0, 5, 7, 12];
```

```rust
pub const SECOND: &[i8] = &[0, 2, 7, 14];
```

```rust
pub const SEVENTH: &[i8] = &[0, 4, 7, 10];
```

```rust
pub const MINOR_NINTH: &[i8] = &[0, 3, 10, 14];
```

```rust
pub const MINOR_MAJOR_SEVENTH: &[i8] = &[0, 3, 7, 11];
```

```rust
pub const FLAT_SECOND: &[i8] = &[0, 1, 7, 13];
```

```rust
pub const FIFTH: &[i8] = &[0, 7, 12, 19];
```

```rust
pub const CLUSTER: &[i8] = &[0, 1, 6, 7];
```

```rust
pub const fn play(who: Instrument, plays: Plays) -> Line
```

A line for `who`, in the middle, in the octave of the root, all the way through.

```rust
pub const EMPTY: Piece;
```

A piece in four at sixty beats a minute with nobody in it yet, to build others on.

```rust
pub struct Note {
    pub who: Instrument,
    pub note: f32,
    pub gain: f32,
    pub pan: f32,
    pub hold: f32,
    pub wait: f32,
    pub line: usize,
}
```

A note about to be played.

```rust
pub struct Stepped { /* private fields */ }
```

A step of a tune: where it falls and how long it lasts, in steps, and how far above the root.

```rust
pub fn read_tune(tune: &str, mode: &[i8; 7]) -> (Vec<Stepped>, u32)
```

Reads a [`Plays::Tune`]; also gives how many steps it has.

```rust
pub struct Deck {
    pub piece: &'static Piece,
    pub id: u32,
    pub ending: bool,
    pub gain: f32,
    /// How loud each line is, now.
    pub lines: Vec<f32>,
    // and private fields
}
```

A piece being played.

* `pub fn new(piece: &'static Piece, seed: u32, id: u32, wait: f32) -> Self`
* `pub fn step(&mut self, secs: f32, intensity: f32, out: &mut Vec<Note>)` - Goes on by this many seconds, and says what is to be played in them.

```rust
pub fn check(piece: &'static Piece)
```

Panics where a piece has a tune that does not fit its bars, is silent, or goes out of reach.
For the tests of games that bring their own music.


## `oz_sound::shelf`

Sounds that are made when they are first wanted, on other threads, so that nothing has to be
waited for. A game says what its sounds are ([`Cue`]) and how each is made.

```rust
pub trait Cue: Copy + Eq + Hash + Send + Sync + 'static {
    /// How many ways of making it there are, so that none is heard twice together.
    fn takes(self) -> u32;
    /// Makes one of them, at [`crate::tone::RATE`]; see [`crate::tone::Tape`].
    fn draw(self, take: u32) -> Vec<i16>;
}
```

The name of a sound: usually an enum of everything a game can make heard.

```rust
pub struct Shelf<C>(Arc<Bench<C>>);
```

Sounds, made by other hands when they are first wanted, and kept.

The threads that make them stop when it is dropped.

* `pub fn open(hands: usize) -> Arc<Self>` - With this many threads making them.
* `pub fn want(&self, cues: &[C])` - Has these made, in this order.
* `pub fn take(&self, cue: C, chance: u32) -> Option<Arc<Sample>>` - One of the ways it can sound; nothing, if it has not been made yet, but it soon will be.


## `oz_sound::tone`

Making sound out of nothing: noise, strings, struck things, and throats. Everything the
game plays is drawn here, a sample at a time, onto a [`Tape`]. There are no recordings.

```rust
pub const RATE: u32 = 32_000;
```

```rust
pub struct Dice(u32);
```

Small, quick chance; the same seed makes the same sound.

* `pub fn new(seed: u32) -> Self`
* `pub fn unit(&mut self) -> f32`
* `pub fn both(&mut self) -> f32`
* `pub fn range(&mut self, a: f32, b: f32) -> f32`

```rust
pub struct Filter { /* private fields */ }
```

A filter that gives low, band and high at once, and can be swept.

* `pub fn run(&mut self, x: f32, hz: f32, q: f32) -> (f32, f32, f32)`

```rust
pub fn saw(p: f32, step: f32) -> f32
```

A saw without the edge that folds back.

```rust
pub fn pluck(t: f32, a: f32, half: f32) -> f32
```

Up in `a` seconds, and away by half every `half`.

```rust
pub fn swell(t: f32, long: f32, up: f32, down: f32) -> f32
```

Up, held, and down again.

```rust
pub fn slide(a: f32, b: f32, k: f32) -> f32
```

From one to the other as the ear counts it.

```rust
pub fn along(line: &[(f32, f32)], t: f32) -> f32
```

Reads a line drawn through points.

```rust
pub type Mouth = [f32; 3];
```

Where the mouth is: the first three of its hollows, in hertz.

```rust
pub const AH: Mouth = [730.0, 1090.0, 2440.0];
```

```rust
pub const OH: Mouth = [500.0, 860.0, 2410.0];
```

```rust
pub const OO: Mouth = [310.0, 870.0, 2240.0];
```

```rust
pub const EE: Mouth = [290.0, 2290.0, 3010.0];
```

```rust
pub const EH: Mouth = [540.0, 1840.0, 2480.0];
```

```rust
pub const UR: Mouth = [470.0, 1190.0, 1520.0];
```

```rust
pub struct Throat<'a> {
    /// Hertz, by seconds.
    pub pitch: &'a [(f32, f32)],
    pub mouths: &'a [(f32, Mouth)],
    /// How large the head is: 1 is someone; more is worse.
    pub size: f32,
    /// How torn it is, how much of it is air, and how it shakes.
    pub rough: f32,
    pub air: f32,
    pub shake: (f32, f32),
}
```

```rust
pub struct Tape {
    pub s: Vec<f32>,
    pub dice: Dice,
}
```

What sound is put down on.

* `pub fn new(secs: f32, seed: u32) -> Self`
* `pub fn put(&mut self, at: f32, long: f32, mut f: impl FnMut(f32, &mut Dice) -> f32) -> &mut Self` - Anything at all, by seconds since it began.
* `pub fn air(&mut self, at: f32, long: f32, hz: (f32, f32), q: f32, up: f32, half: f32, gain: f32) -> &mut Self` - Air: noise heard through a gap that moves from one pitch to another.
* `pub fn whoosh(&mut self, at: f32, long: f32, hz: (f32, f32, f32), q: f32, peak: f32, gain: f32) -> &mut Self` - A swell of air: up to the middle, and past.
* `pub fn thump(&mut self, at: f32, hz: (f32, f32), fall: f32, half: f32, gain: f32) -> &mut Self` - A low blow: a sine that falls.
* `pub fn ring(&mut self, at: f32, hz: f32, parts: &[(f32, f32, f32)], gain: f32) -> &mut Self` - Something struck that rings: how high each part is, how loud, and how long to halve.
* `pub fn grains(&mut self, at: f32, long: f32, many: u32, hz: (f32, f32), half: (f32, f32), gain: f32) -> &mut Self` - Many small breakings: embers, gristle, gravel, rain.
* `pub fn growl(&mut self, at: f32, long: f32, hz: (f32, f32), cut: (f32, f32), wide: f32, env: (f32, f32), gain: f32) -> &mut Self` - A saw or a few, through a filter: brass, engines, a drone.
* `pub fn throat(&mut self, at: f32, long: f32, v: &Throat, up: f32, down: f32, gain: f32) -> &mut Self` - Something with a mouth.
* `pub fn low(&mut self, hz: f32) -> &mut Self`
* `pub fn high(&mut self, hz: f32) -> &mut Self`
* `pub fn lift(&mut self, hz: f32, q: f32, by: f32) -> &mut Self` - Lifts what is near this pitch.
* `pub fn drive(&mut self, k: f32) -> &mut Self`
* `pub fn room(&mut self, secs: f32, wet: f32) -> &mut Self` - A few near walls.
* `pub fn turned(&mut self) -> &mut Self`
* `pub fn mix(&mut self, other: &Tape, at: f32, gain: f32) -> &mut Self`
* `pub fn looped(mut self, over: f32) -> Self` - The end laid over the beginning, so that it can go round without a seam.
* `pub fn done(&mut self, peak: f32) -> Vec<i16>` - As loud as this at its loudest, with nothing left at the ends.
* `pub fn level(&mut self, peak: f32) -> &mut Self`
* `pub fn ink(&self) -> Vec<i16>`

```rust
pub fn hertz(note: f32) -> f32
```

Hertz of a note, where 69 is the A everyone tunes to.

