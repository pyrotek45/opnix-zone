# `oz_rack`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_rack`

`oz_rack` - a modular studio as plain Rust: no engine, no sound card, no window.

* [`def`]: what a module is: its controls, jacks, lights and the code that runs it
* [`face`]: where each control sits on the panel, worked out from the module's entry
* [`modules`]: the catalogue; adding a module is one entry there
* [`dsp`]: oscillators, filters, envelopes and delays the modules share
* [`graph`]: a patch being edited, and the running [`graph::Engine`] that plays it
* [`crew`]: the patch played on as many processors as it needs
* [`space`]: loudspeakers in a room, heard from where somebody stands
* [`time`]: every machine's own clock, and how a cable keeps two of them together
* [`reel`]: recordings that the sound thread and everyone else can share

Signals are volts: audio about 5 V each way, pitch 1 V per octave from C4, gates 0 or 8 V.
The engine runs in blocks of [`BLOCK`] frames and allocates nothing while it does.

```rust
pub const BLOCK: usize = 16;
```

Frames handled at a time. A cable that closes a loop arrives this much later.

```rust
pub type Buf = [f32; BLOCK];
```

```rust
pub const MEM: usize = 64;
```

Numbers a module may keep where they can be saved and sent to friends who join late.

```rust
pub const SCREEN: usize = 128;
```

Points of a module's screen.

```rust
pub const GATE: f32 = 8.0;
```

```rust
pub const C4: f32 = 261.625_58;
```


## `oz_rack::crew`

Many processors on one patch.

Modules that do not listen to one another can play at the same time. The sound thread lays out
what there is to do ([`Crew::play`]) and does it itself, with as many hands beside it as were
hired: whoever is free takes the next piece all of whose sources are done. Nobody is ever waited
for that has nothing in hand, and nothing is locked or allocated, so should every hand be busy
elsewhere the sound thread simply plays it all alone.

```rust
pub struct Order { /* private fields */ }
```

What has to be done before what.

* `pub fn new(after: &[Vec<usize>]) -> Self` - `after[n]`: what piece `n` needs done first, each once and none twice; all of it comes earlier.

```rust
pub struct Crew { /* private fields */ }
```

The hands beside the sound thread.

* `pub fn new(hands: usize, begin: fn()) -> Self` - Hires so many. `begin` is the first thing each of them does.
* `pub fn hands(&self) -> usize`
* `pub fn play(&self, order: &Order, work: &(dyn Fn(usize) + Sync))` - Does `work` for every piece, each after those it needs, on this thread and the hands. All of it is done when this returns.


## `oz_rack::def`

What a module is.

```rust
pub enum Ctl {
    Knob {
        name: &'static str,
        min: f32,
        max: f32,
        def: f32,
        exp: bool,
        unit: &'static str,
        big: bool,
    },
    Slider { name: &'static str, min: f32, max: f32, def: f32, unit: &'static str },
    /// One of a few choices.
    Switch { name: &'static str, opts: &'static [&'static str], def: u8 },
    /// 1 while it is held.
    Button { name: &'static str },
    /// On or off, lit when on.
    Toggle { name: &'static str, def: bool },
    /// `n` toggles in a row, each a setting of its own.
    Steps { name: &'static str, n: u8 },
    In(&'static str),
    Out(&'static str),
    Led(&'static str, Tint),
    /// A screen of [`SCREEN`] points.
    Screen(Show),
    /// Piano keys from a note number up. Pressing them sends notes.
    Keys { from: u8, n: u8 },
    /// Square pads, numbered from 0.
    Pads { n: u8 },
    /// A well a cassette goes in: what is on it is `io.tapes`, by number.
    Well,
}
```

Something on a panel. Settings are numbered in order, and so are inputs, outputs and lights.

* `pub const fn big(self) -> Self` - The one everybody reaches for.
* `pub const fn unit(self, unit: &'static str) -> Self`

```rust
pub enum Tint {
    Red,
    Amber,
    Green,
    Cyan,
    Blue,
    Violet,
    White,
}
```

```rust
pub enum Show {
    /// A line through all points, -1 to 1.
    Wave,
    /// Bars from the bottom, 0 to 1.
    Bars,
    /// Pairs of points as x and y.
    Dots,
    /// The first point as a big number, the second picks the words before it.
    Number,
    /// The reel turning, the counter and the levels.
    Tape,
    /// A meter with a needle: the first point is where it is, 0 to 1.
    Needle,
    /// Two of them.
    Needles,
}
```

How a screen is drawn.

```rust
pub enum Group {
    Source,
    Drum,
    Filter,
    Mod,
    Seq,
    Tool,
    Fx,
    /// Things that stand in the room.
    Keys,
    Mix,
    Speaker,
    /// Whole machines that need nothing else.
    Machine,
    /// Screens and lights that follow the music.
    Stage,
    /// Nineteen inches wide: what holds the loud down, tone, and tools of the trade.
    Studio,
    /// The same size: rooms, echoes and motion.
    Effect,
    Amp,
    Pedal,
    /// What cassettes go in.
    Tape,
}
```

* `pub const ALL: [Group; 17]`
* `pub fn name(self) -> &'static str`

```rust
pub enum Form {
    /// Fits a rack; as wide as its panel needs.
    Module,
    /// Stands on something or on the floor, with a panel this many cells wide and deep.
    Deck { w: f32, h: f32 },
    /// Nineteen inches wide and this many units high, for the racks that carry studio gear.
    Unit { u: u8 },
}
```

What kind of body it has.

```rust
pub const WELLS: usize = 2;
```

The most cassettes a machine takes.

```rust
pub type Run = Box<dyn FnMut(&mut Io) + Send>;
```

```rust
pub struct Make {
    pub sr: f32,
    /// The same on every machine for the same module.
    pub seed: u64,
    pub reel: Option<Arc<Reel>>,
}
```

What a module is told when it is built.

```rust
pub struct Def {
    /// What saved studios call it: never changes.
    pub key: &'static str,
    pub name: &'static str,
    pub group: Group,
    pub help: &'static str,
    pub ctls: Vec<Ctl>,
    pub form: Form,
    /// Tracks and seconds of tape inside.
    pub reel: Option<(usize, f32)>,
    /// Its jacks and knobs are repeated channel by channel, this many times.
    pub strips: u8,
    /// What time is to it: whether it has a tempo and a play button of its own.
    pub time: crate::time::Time,
    pub make: fn(&Make) -> Run,
}
```

* `pub fn counts(&self) -> Counts`
* `pub fn deck(mut self, w: f32, h: f32) -> Self`
* `pub fn unit(mut self, u: u8) -> Self`
* `pub fn tape(mut self, tracks: usize, seconds: f32) -> Self`
* `pub fn strips(mut self, n: u8) -> Self`

```rust
pub struct Counts {
    pub params: Vec<Param>,
    pub ins: Vec<&'static str>,
    pub outs: Vec<&'static str>,
    pub leds: Vec<Tint>,
    pub wells: usize,
}
```

The lists a module's code counts by, worked out once.

```rust
pub struct Param {
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    pub exp: bool,
    pub unit: &'static str,
    pub opts: &'static [&'static str],
    /// Glides when it is turned (knobs do, switches do not).
    pub smooth: bool,
    /// Never saved or shown as a setting: a held button.
    pub held: bool,
}
```

* `pub fn turn(&self, value: f32) -> f32` - 0 to 1 along the knob's turn.
* `pub fn value(&self, turn: f32) -> f32`
* `pub fn show(&self, v: f32) -> String` - As people read it.

```rust
pub struct Beat {
    /// Quarter notes since play was pressed.
    pub beat: f64,
    pub per_frame: f64,
    pub playing: bool,
    pub bpm: f32,
}
```

A machine's clock: its own, or the one a cable brings it.

```rust
pub struct Note {
    pub note: u8,
    pub on: bool,
    /// 0 to 1.
    pub vel: f32,
}
```

```rust
pub struct Io<'a> {
    pub sr: f32,
    pub ins: &'a [Buf],
    /// Which inputs have a cable, a bit each.
    pub plugged: u64,
    pub outs: &'a mut [Buf],
    pub p: &'a [f32],
    pub leds: &'a mut [f32],
    pub mem: &'a mut [f64; MEM],
    pub screen: &'a mut [f32; SCREEN],
    pub beat: Beat,
    pub notes: &'a [Note],
    /// Sound let out into the room from where the thing stands.
    pub air: &'a mut Buf,
    /// What a pair of headphones plugged in here hears.
    pub phones: &'a mut [Buf; 2],
    /// How far away the player is that this instrument listens to, in metres, and how high
    /// their hand is (for things played without touching them).
    pub near: [f32; 2],
    /// The cassettes in its wells.
    pub tapes: &'a [Option<Arc<Reel>>; WELLS],
    /// The song it was given to play.
    pub score: Option<&'a crate::score::Song>,
}
```

Everything a module sees for one block.

* `pub fn i(&self, n: usize, s: usize) -> f32`
* `pub fn has(&self, n: usize) -> bool`
* `pub fn or(&self, n: usize, s: usize, other: f32) -> f32` - The input, or `other` with nothing plugged in.
* `pub fn o(&mut self, n: usize, s: usize, v: f32)`
* `pub fn sw(&self, n: usize) -> usize`
* `pub fn on(&self, n: usize) -> bool`
* `pub fn led(&mut self, n: usize, v: f32)` - Light `n` as bright as `v`, falling slowly so short flashes are seen.
* `pub fn beat_at(&self, s: usize) -> f64` - Quarter notes at frame `s` of this block.
* `pub fn peak(&self, n: usize) -> f32` - The loudest an output was in this block.

```rust
pub fn def(
    key: &'static str,
    name: &'static str,
    group: Group,
    help: &'static str,
    ctls: &[Ctl],
    make: fn(&Make) -> Run,
) -> Def
```

```rust
pub const fn knob(name: &'static str, min: f32, max: f32, def: f32) -> Ctl
```

```rust
pub const fn amt(name: &'static str, def: f32) -> Ctl
```

0 to 1, shown in percent.

```rust
pub const fn att(name: &'static str, def: f32) -> Ctl
```

-1 to 1, shown in percent.

```rust
pub const fn freq(name: &'static str, min: f32, max: f32, def: f32) -> Ctl
```

```rust
pub const fn secs(name: &'static str, min: f32, max: f32, def: f32) -> Ctl
```

```rust
pub const fn semi(name: &'static str, range: f32) -> Ctl
```

```rust
pub const fn sw(name: &'static str, opts: &'static [&'static str], def: u8) -> Ctl
```


## `oz_rack::dsp`

The pieces modules are made of.

```rust
pub fn hz(volts: f32) -> f32
```

Hertz of a pitch in volts.

```rust
pub fn soft(x: f32) -> f32
```

Soft clipping, close to `tanh` and much cheaper.

```rust
pub fn mix(a: f32, b: f32, t: f32) -> f32
```

```rust
pub fn pole(hz: f32, sr: f32) -> f32
```

How much of the way a one-pole goes in one frame.

```rust
pub fn glide(seconds: f32, sr: f32) -> f32
```

The same from the seconds it takes to get two thirds there.

```rust
pub fn sin1(phase: f32) -> f32
```

Sine of a phase in turns.

```rust
pub fn blep(t: f32, dt: f32) -> f32
```

Rounds the step of a saw or pulse so it does not fold back.

```rust
pub struct Phase(pub f32);
```

* `pub fn step(&mut self, step: f32) -> bool` - Moves on by `step` turns; true when it wraps.
* `pub fn sin(self) -> f32`
* `pub fn saw(self, dt: f32) -> f32`
* `pub fn pulse(self, dt: f32, width: f32) -> f32`
* `pub fn tri(self) -> f32`

```rust
pub struct Noise(pub u32);
```

White noise that every machine hears the same.

* `pub fn new(seed: u64) -> Self`
* `pub fn next(&mut self) -> f32`
* `pub fn unit(&mut self) -> f32`

```rust
pub fn dice(seed: u64, n: u64) -> f32
```

A number from 0 to 1 that depends only on `seed` and `n`: chance that is the same everywhere.

```rust
pub struct One(pub f32);
```

One-pole low pass; `hp` is what it leaves.

* `pub fn lp(&mut self, x: f32, k: f32) -> f32`
* `pub fn hp(&mut self, x: f32, k: f32) -> f32`

```rust
pub struct Svf { /* private fields */ }
```

Two-pole state-variable filter (trapezoidal, stable while swept).

* `pub fn run(&mut self, x: f32, g: f32, k: f32) -> Bands` - `g` from [`svf_g`]; `k` is 2 (dull) down to 0 (ringing for ever).

```rust
pub struct Bands {
    pub lp: f32,
    pub bp: f32,
    pub hp: f32,
}
```

What one frame of [`Svf`] gives.

```rust
pub fn svf_g(hz: f32, sr: f32) -> f32
```

```rust
pub struct Ladder { /* private fields */ }
```

Four-pole low pass with a saturating loop.

* `pub fn run(&mut self, x: f32, g: f32, res: f32) -> [f32; 4]` - `g` from [`svf_g`], `res` 0 to about 1.1. Volts in, volts out; `taps` are the four stages.

```rust
pub struct Line { /* private fields */ }
```

A delay line, read between frames.

* `pub fn new(frames: usize) -> Self`
* `pub fn seconds(seconds: f32, sr: f32) -> Self`
* `pub fn push(&mut self, x: f32)`
* `pub fn read(&self, back: f32) -> f32` - What was pushed `back` frames before the newest.
* `pub fn add(&self, back: f32, slide: f32, gain: f32, swell: f32, out: &mut Buf)` - Adds what was pushed `back` frames before each of the newest [`BLOCK`], which slides by `slide` and gets louder by `swell` from one to the next.
* `pub fn len(&self) -> usize`
* `pub fn is_empty(&self) -> bool`
* `pub fn allpass(&mut self, x: f32, frames: f32, g: f32) -> f32` - Smears sound without changing its colour.

```rust
pub struct Edge(bool);
```

Rises when a gate goes past a volt and a bit.

* `pub fn rise(&mut self, v: f32) -> bool`
* `pub fn high(self) -> bool`

```rust
pub struct Adsr {
    pub level: f32,
    // and private fields
}
```

Attack, decay, sustain, release, with curves that feel like capacitors.

* `pub fn run(&mut self, gate: bool, again: bool, a: f32, d: f32, s: f32, r: f32) -> f32` - `a`, `d`, `r` are per-frame steps from [`glide`]; the level goes from 0 to 1.
* `pub fn idle(&self) -> bool`

```rust
pub struct Dc(f32, f32);
```

Takes rumble and offset away.

* `pub fn run(&mut self, x: f32) -> f32`

```rust
pub struct Hall { /* private fields */ }
```

A room: eight delays feeding each other, darker with every turn.

* `pub fn new(sr: f32) -> Self`
* `pub fn run(&mut self, l: f32, r: f32, size: f32, seconds: f32, bright: f32) -> [f32; 2]` - `size` 0.1 to 1, `seconds` to fade 60 dB, `bright` in hertz. Returns left and right.

```rust
pub const SCALES: &[(&str, &[u8])];
```

Chromatic distance from C of a scale's notes.

```rust
pub fn quantize(volts: f32, scale: usize, root: f32) -> f32
```

The nearest note of a scale, in volts.

```rust
pub fn no_dust()
```

Tiny numbers that never quite reach zero make a processor crawl; this rounds them off, on this thread.


## `oz_rack::face`

Where everything sits on a panel. Nobody places a knob by hand: the entry says what there is
and in what order, and it is laid out the same way every time: name, lights, screen, knobs,
then inputs, then outputs at the bottom.

```rust
pub const ROWS: f32 = 9.0;
```

Cells a rack module is high.

```rust
pub const UNIT_W: f32 = 20.0;
```

A nineteen-inch unit is this wide, and this high for each of its units.

```rust
pub const UNIT_H: f32 = 1.6;
```

```rust
pub const WELL: [f32; 2] = [3.4, 2.3];
```

A cassette in its well, across and down.

```rust
pub enum Spot {
    /// The number of the setting, input, output or light it is.
    Param(usize),
    In(usize),
    Out(usize),
    Led(usize),
    Screen,
    Keys,
    Pads,
    Well(usize),
    /// The switch that gives it power, and the button that starts and stops it.
    Power,
    Play,
}
```

```rust
pub struct Place {
    pub ctl: Ctl,
    pub spot: Spot,
    /// Its middle.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
```

One thing on the panel, in cells from the top left corner.

* `pub fn holds(&self, x: f32, y: f32) -> bool`

```rust
pub struct Face {
    pub w: f32,
    pub h: f32,
    pub places: Vec<Place>,
    /// The plate behind the outputs: x, y, w, h.
    pub plate: Option<[f32; 4]>,
}
```

```rust
pub fn plugs_behind(def: &Def) -> bool
```

A nineteen-inch unit: the name and its lights, a screen, the knobs, then what goes in and out.
Whether a piece of gear has its jacks behind it, as most in a wide rack do. A patch bay is
there to be plugged, and headphones go in at the front.

```rust
pub fn back(def: &Def) -> Option<Face>
```

The back of a wide unit, seen from behind: inputs on the left, outputs on the right.

```rust
pub fn face(def: &Def) -> Face
```

The panel, with its power switch and its play button.


## `oz_rack::graph`

A patch and what plays it.

[`Patch`] lives where the studio is edited. It builds modules, works out in which order they
run and hands everything to the [`Engine`] as [`Cmd`]s. The engine lives on the sound thread:
it takes commands, never allocates, and gives back what it no longer needs so it can be freed
elsewhere.

```rust
pub const SLOTS: usize = 1024;
```

Modules in a studio at most.

```rust
pub const JACKS: usize = 48;
```

The most jacks a module may have either way (cables are flagged in 64 bits).

```rust
pub const CASSETTE: f32 = 240.0;
```

Seconds on a cassette.

```rust
pub struct Node { /* private fields */ }
```

A module as it runs.

```rust
pub const MOVED: usize = 8;
```

Settings of one thing a song can move at once.

```rust
pub const NONE: u8 = 255;
```

(No setting has this number: no module has as many.)

```rust
pub struct Plan { /* private fields */ }
```

The order modules run in and what each input reads.

```rust
pub type Tap = Box<dyn FnMut(f32, f32) + Send>;
```

Sends what a master recorder is given somewhere (a file being written).

```rust
pub enum Cmd {
    Node { slot: usize, node: Box<Node> },
    /// Hands back a module that was taken out.
    Clear(usize),
    Plan(Plan),
    Param { slot: usize, index: usize, value: f32 },
    Note { slot: usize, note: Note },
    Stand { slot: usize, stand: Stand },
    Near { slot: usize, near: [f32; 2] },
    Mem { slot: usize, mem: Box<[f64; MEM]> },
    Ears(Ears),
    Room(Room),
    /// Which headphone station this player is plugged into.
    Phones(Option<usize>),
    Play { playing: bool, bpm: f32, beat: Option<f64> },
    /// One machine's own clock; `Play` is all of them at once.
    Time { slot: usize, playing: bool, bpm: f32, beat: Option<f64> },
    Power { slot: usize, on: bool },
    Volume(f32),
    Shot { sound: Arc<[f32]>, at: Option<[f32; 3]>, gain: f32 },
    /// Listening back to something recorded, left and right by turns; the studio is quiet
    /// meanwhile. None: enough of it.
    Take(Option<Arc<[f32]>>),
    /// Rain, wind, waves, night, city, hum: how much of each there is outside.
    Outside([f32; 6]),
    Tap { slot: usize, tap: Option<Tap> },
    /// A cassette goes into a well, or out of it.
    Tape { slot: usize, well: usize, reel: Option<Arc<Reel>> },
    /// The song the computer plays from now on.
    Score { slot: usize, song: Arc<Song> },
}
```

```rust
pub enum Trash {
    Node(Box<Node>),
    Plan(Plan),
    Mem(Box<[f64; MEM]>),
    Tap(Tap),
    Shot(Arc<[f32]>),
    Reel(Arc<Reel>),
    Score(Arc<Song>),
}
```

What the engine is done with, for somebody else to free.

```rust
pub struct Look {
    pub leds: [f32; LEDS],
    pub outs: [f32; 40],
    pub screen: [f32; SCREEN],
    pub mem: [f64; MEM],
    /// Settings a song moves just now: which, and how far round.
    pub moved: [(u8, f32); MOVED],
    /// Where it is in its music, and whether it is playing: by its own clock or another's.
    pub beat: f64,
    pub playing: bool,
    pub bpm: f32,
}
```

What can be seen of a running module.

```rust
pub struct View {
    pub looks: Vec<Look>,
    /// How loud it is at the ears, left and right.
    pub level: [f32; 2],
    /// A take is being listened to.
    pub taking: bool,
}
```

```rust
pub struct Engine {
    pub view: Arc<Mutex<View>>,
    /// How long each slot has taken, in nanoseconds (for measuring).
    pub took: Vec<u64>,
    // and private fields
}
```

* `pub fn new(sr: f32) -> Self`
* `pub fn hire(&mut self, hands: usize, begin: fn())` - Lets so many more processors help when a patch is much work. `begin` is the first thing each does.
* `pub fn is_helped(&self) -> bool` - Whether other processors are helping just now.
* `pub fn apply(&mut self, cmd: Cmd) -> Option<Trash>`
* `pub fn render(&mut self, out: &mut [f32], mut trash: impl FnMut(Trash))` - Fills interleaved stereo. `trash` takes sounds that ended.

```rust
pub struct Patch {
    pub sr: f32,
    // and private fields
}
```

The patch as it is edited. Things are known by the studio's own numbers.

* `pub fn new(sr: f32) -> Self`
* `pub fn add(&mut self, id: u32, def: usize, params: &[f32]) -> Option<Cmd>` - Builds a module. `None` when the studio is full or it is already there.
* `pub fn remove(&mut self, id: u32) -> Option<Cmd>` - Takes a module out with every cable it had. Send [`Patch::plan`] first, then this.
* `pub fn plug(&mut self, from: (u32, u8), to: (u32, u8)) -> bool`
* `pub fn unplug(&mut self, to: (u32, u8)) -> bool`
* `pub fn slot(&self, id: u32) -> Option<usize>`
* `pub fn def(&self, id: u32) -> Option<&'static Def>`
* `pub fn reel(&self, id: u32) -> Option<&Arc<Reel>>`
* `pub fn cassette(&mut self, id: u32) -> &Arc<Reel>` - What is on a cassette; a blank one is unwrapped the first time it is asked for.
* `pub fn keep_cassettes(&mut self, keep: impl Fn(u32) -> bool)` - Cassettes that are not there any more.
* `pub fn insert(&mut self, machine: u32, well: usize, tape: Option<u32>) -> Option<Cmd>`
* `pub fn ids(&self) -> impl Iterator<Item = u32> + '_`
* `pub fn plan(&self) -> Cmd` - Every module after the ones it listens to; where cables go in a circle, one of them is a block late.


## `oz_rack::modules`

Every module there is. Adding one is one entry in the file of its kind: its panel, jacks,
lights, help and place in the catalogue all come from it.

```rust
pub fn all() -> &'static [Def]
```

The whole catalogue, in the order it is shown.

```rust
pub const MIDI: &str = "MIDI";
```

What that jack is called.

```rust
pub fn find(key: &str) -> Option<usize>
```


## `oz_rack::reel`

Recordings. The sound thread writes and reads them while other threads draw, save or send
them: every sample is its own atomic, so nobody ever waits.

```rust
pub const FULL: f32 = 10.0;
```

Volts of a full-scale sample: headroom above the usual five.

```rust
pub struct Reel {
    pub tracks: usize,
    pub frames: usize,
    pub rate: u32,
    /// Frames of each track that have ever been recorded on, from the start.
    pub used: [AtomicU32; 4],
    // and private fields
}
```

* `pub fn new(tracks: usize, seconds: f32, sr: f32) -> Self`
* `pub fn get(&self, track: usize, frame: usize) -> f32`
* `pub fn at(&self, track: usize, frame: f64) -> f32` - Between two frames, going round at the end.
* `pub fn put(&self, track: usize, frame: usize, volts: f32)`
* `pub fn erase(&self, track: usize)`
* `pub fn copy(&self, track: usize) -> Vec<i16>` - Everything on a track so far, for a file or a friend.
* `pub fn fill(&self, track: usize, from: usize, samples: &[i16])`
* `pub fn outline(&self, track: usize, points: usize) -> Vec<f32>` - The loudest of each of `points` equal pieces, 0 to 1.

```rust
pub fn pack(samples: &[i16]) -> Vec<u8>
```

A quarter the size of 16-bit sound at little cost to the ear: every sample becomes a step on a
scale that follows how lively the sound is (adaptive, four bits each).

```rust
pub fn unpack(bytes: &[u8]) -> Vec<i16>
```


## `oz_rack::score`

Songs as the studio computer keeps them: eight tracks, sixteen patterns, and the order the
patterns come in. Where in a song the music is follows from the shared clock alone, so
everybody in a studio is always at the same note.

```rust
pub const TRACKS: usize = 8;
```

```rust
pub const PATTERNS: usize = 16;
```

```rust
pub const TICKS: u32 = 24;
```

Fine enough for triplets and for playing that is not quite on the grid.

```rust
pub const STEPS: u32 = 16;
```

```rust
pub const BAR: u64 = (TICKS * STEPS) as u64;
```

Ticks in a bar.

```rust
pub const MOST_BARS: u8 = 8;
```

```rust
pub const MOST_NOTES: usize = 512;
```

```rust
pub const MOST_ROWS: usize = 64;
```

```rust
pub const MOST_LANES: usize = 4;
```

```rust
pub const REST: u8 = 255;
```

A step of a lane that says nothing.

```rust
pub const FULL: u8 = 250;
```

The top of a lane.

```rust
pub const VOLTS: u16 = u16::MAX;
```

Where a lane goes that is not a knob: out of the MOTION jack.

```rust
pub const NOWHERE: u16 = u16::MAX - 1;
```

Where a lane goes whose knob is not plugged in.

```rust
pub struct Tone {
    /// Ticks from the start of the pattern.
    pub at: u16,
    pub long: u16,
    pub note: u8,
    /// 1 to 127.
    pub vel: u8,
}
```

```rust
pub struct Lane {
    pub knob: String,
    /// Which setting that is on what is plugged in; worked out anew whenever cables change.
    pub at: u16,
    pub steps: Vec<u8>,
}
```

A knob moved by the song, a value for every step.

```rust
pub struct Part {
    pub notes: Vec<Tone>,
    pub lanes: Vec<Lane>,
}
```

What one track plays in one pattern.

* `pub fn is_empty(&self) -> bool`
* `pub fn fix(&mut self)`

```rust
pub struct Pattern {
    pub bars: u8,
    pub parts: Vec<Part>,
}
```

```rust
pub struct Track {
    pub name: String,
    pub mute: bool,
    /// While any track is solo, only those are heard.
    pub solo: bool,
    /// How hard, in percent.
    pub level: u8,
    /// Semitones up or down.
    pub shift: i8,
    /// How long notes are, in percent of what is written.
    pub gate: u8,
    /// Ticks late, or early.
    pub late: i8,
    /// 0 is a machine, 100 is a friend after midnight.
    pub loose: u8,
    /// How likely a note is played, in percent.
    pub chance: u8,
    /// Repeats that die away, and how many steps apart.
    pub echo: u8,
    pub gap: u8,
    /// A held chord is broken up: see [`ARPS`].
    pub arp: u8,
    /// Which of [`RATES`].
    pub rate: u8,
    /// Over how many octaves.
    pub span: u8,
}
```

A track, and what is done to its notes on their way out. Nothing in the patterns changes.

```rust
pub const ARPS: [&str; 6] = ["OFF", "UP", "DOWN", "UP DOWN", "RANDOM", "CHORDS"];
```

```rust
pub const RATES: [(&str, u32); 6];
```

How fast a chord is broken up, in ticks.

```rust
pub struct Row {
    pub pattern: u8,
    /// How often; 0: over and over until somebody says go on.
    pub times: u8,
    /// Tracks that are silent in it, a bit each.
    pub mutes: u8,
}
```

A stretch of the song.

```rust
pub struct Cue {
    pub song: bool,
    /// The pattern, or the row of the song.
    pub from: u16,
    /// Since this bar.
    pub since: u32,
    /// What comes from which bar on: song or pattern, which one, when.
    pub next: Option<(bool, u16, u32)>,
}
```

Where the music has been sent.

```rust
pub struct Song {
    pub tracks: Vec<Track>,
    pub patterns: Vec<Pattern>,
    pub rows: Vec<Row>,
    /// After the end, from the top.
    pub again: bool,
    /// 0 to 100.
    pub swing: u8,
    /// 0 is C.
    pub key: u8,
    pub scale: u8,
    pub cue: Cue,
}
```

* `pub fn starts(&self, track: usize, at: &At, mut start: impl FnMut(u8, u8, u32))` - Every note a track starts at this moment: which, how hard, for how many ticks.
* `pub fn fixed(mut self) -> Self` - Whatever came in from outside, made fit to play.
* `pub fn at(&self, tick: u64) -> Option<At>` - What plays at a tick since the start.
* `pub fn send(&mut self, song: bool, from: u16, bar: u32, now: u32)` - Sends the music somewhere else from `bar` on; it is `now` now.
* `pub fn rewind(&mut self)` - Back to the start of what was playing, as when play is pressed.
* `pub fn swung(&self, at: u16) -> u32` - When a note sounds: every second step is late when it swings.
* `pub fn in_scale(&self, note: u8) -> bool`

```rust
pub const SCALES: [(&str, &[u8]); 8];
```

```rust
pub struct At {
    pub pattern: usize,
    pub row: Option<usize>,
    /// Within the pattern.
    pub tick: u32,
    pub mutes: u8,
    /// How often this row has come round already.
    pub turn: u64,
    /// The bar this time round the pattern ends.
    pub end: u32,
}
```

Where the music is.

```rust
pub enum Event {
    Off(u8),
    On(u8, u8),
    /// A setting by number, and how far round, 0 to [`FULL`].
    Knob(u8, u8),
    /// The setting is its owner's again.
    Free(u8),
}
```

What a MIDI cable carries, one of these a frame. (Plugged into a loudspeaker it crackles.)

* `pub fn pack(self) -> f32`
* `pub fn unpack(v: f32) -> Option<Self>`


## `oz_rack::space`

Sound in a room, heard by one person. Every loudspeaker reaches the ears straight and off
each wall, a little later at the far ear, duller from behind or through a wall, and feeds the
room's own ringing, which is long in a bare room and short in one full of sofas and foam.

```rust
pub struct Ears {
    pub at: [f32; 3],
    /// Points out of the right ear.
    pub right: [f32; 3],
    pub ahead: [f32; 3],
}
```

Where somebody listens from. Metres; the room is centred on the origin with its floor at 0.

```rust
pub struct Room {
    pub size: [f32; 3],
    /// 0 bare concrete, 1 padded all over.
    pub soft: f32,
}
```

* `pub fn ring(&self) -> f32` - Seconds until the ringing has fallen 60 dB (Sabine's rule).
* `pub fn holds(&self, at: [f32; 3]) -> bool`

```rust
pub struct Stand {
    pub at: [f32; 3],
    /// The way it faces; zero sounds the same all round.
    pub face: [f32; 3],
    /// 0 clear, 1 something solid between it and the ears.
    pub hidden: f32,
}
```

Where a thing that makes sound stands.

```rust
pub struct Voice { /* private fields */ }
```

One thing that makes sound, on its way to two ears.

* `pub fn new(sr: f32) -> Self`
* `pub fn run(&mut self, air: &Buf, stand: &Stand, ears: &Ears, room: &Room, sr: f32, out: &mut [Buf; 2], send: &mut Buf)` - Adds what the ears get to `out`, and what the room gets to `send`.

```rust
pub struct Ring { /* private fields */ }
```

The ringing of the room itself.

* `pub fn new(sr: f32) -> Self`
* `pub fn run(&mut self, send: &Buf, room: &Room, inside: bool, out: &mut [Buf; 2])`


## `oz_rack::time`

Every machine's own clock. As in life each has its own tempo and its own play button, and two of
them are together only if a cable makes them so: from a clock, or from the SYNC OUT of one into
the SYNC of the next. What comes in there is counted in sixteenths. A machine that hears another's
clock is exactly where that one is; with anything else (a slow wave, a tape) it counts the ticks.

```rust
pub const SYNC: &str = "SYNC";
```

What the jacks are called.

```rust
pub const SYNC_OUT: &str = "SYNC OUT";
```

```rust
pub enum Time {
    /// Nothing.
    None,
    /// It has a tempo, and is always running: an echo in time, a light that blinks.
    Tempo,
    /// It plays by itself once it is told to.
    Runs,
    /// It has buttons of its own to run by, and minds a clock only if there is a cable from one.
    Waits,
}
```

What time is to a module.

* `pub fn has_tempo(self) -> bool` - Whether it has a tempo that can be set.
* `pub fn runs(self) -> bool`

```rust
pub fn ticks(name: &str) -> Option<f64>
```

How many sixteenths a tick of a clock's output is counted as, by its name: a machine synced to
eighths goes half as fast. None for what is no clock.

```rust
pub fn followed(from: Beat, ticks: f64, swing: f32) -> Beat
```

What the ticks of `from` are to who follows them; `swing`: how late every other one is, 0 to 1.

```rust
pub struct Pulse { /* private fields */ }
```

Counts ticks that come in as a voltage.

* `pub fn follow(&mut self, input: &Buf, sr: f32) -> Beat` - Where the music is in this block, as far as the ticks in it tell.

