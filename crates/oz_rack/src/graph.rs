//! A patch and what plays it.
//!
//! [`Patch`] lives where the studio is edited. It builds modules, works out in which order they
//! run and hands everything to the [`Engine`] as [`Cmd`]s. The engine lives on the sound thread:
//! it takes commands, never allocates, and gives back what it no longer needs so it can be freed
//! elsewhere.

use crate::{
    BLOCK, Buf, MEM, SCREEN,
    crew::{Crew, Order},
    def::{Beat, Ctl, Def, Form, Group, Io, Make, Note, Param, Run, WELLS},
    dsp::{Noise, One, Svf, glide, pole, soft, svf_g},
    modules,
    reel::Reel,
    score::{Event, FULL, Song},
    space::{Ears, Ring, Room, Stand, Voice},
    time::{Pulse, SYNC, Time, followed},
};
use std::{
    cell::UnsafeCell,
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
    time::Instant,
};

/// Modules in a studio at most.
pub const SLOTS: usize = 1024;
const NOTES: usize = 32;
/// The most jacks a module may have either way (cables are flagged in 64 bits).
pub const JACKS: usize = 48;
const LEDS: usize = 40;
/// Blocks a module plays in one go at most, before the next one does.
const RUN: usize = 32;
/// Above this share of the time there is, more processors are asked to help; below that, they are not.
const HEAVY: f32 = 0.3;
const LIGHT: f32 = 0.08;
/// Seconds on a cassette.
pub const CASSETTE: f32 = 240.0;

/// A module as it runs.
pub struct Node {
    run: Run,
    outs: Vec<Buf>,
    /// Every output over the blocks of this run, after the last one before it: see [`Node::past`].
    past: Vec<Buf>,
    /// What the ears and the room get of it, and in which blocks there is anything.
    far: Vec<([Buf; 2], Buf)>,
    heard: u32,
    #[cfg(feature = "timing")]
    took: u64,
    goal: Vec<f32>,
    now: Vec<f32>,
    smooth: Vec<bool>,
    /// Some knob is not yet where it was turned to.
    turning: bool,
    leds: Vec<f32>,
    mem: [f64; MEM],
    screen: [f32; SCREEN],
    notes: Vec<Note>,
    /// What each input last was and how far it is from what is plugged in now: a cable pulled
    /// or pushed in never clicks.
    last: Vec<f32>,
    fix: Vec<f32>,
    from: Vec<Option<(u16, u16)>>,
    air: Buf,
    phones: [Buf; 2],
    voice: Option<Voice>,
    quiet: u32,
    /// How many blocks nothing went in and nothing came out; whether it may rest then, and whether
    /// it is something that plays by itself while the studio does.
    still: u32,
    may_rest: bool,
    plays: bool,
    stand: Stand,
    near: [f32; 2],
    tapes: [Option<Arc<Reel>>; WELLS],
    /// After a cassette goes: how far what comes out is from what came out before, fading.
    jump: Jump,
    held: Vec<f32>,
    score: Option<Arc<Song>>,
    /// Its own clock, the jack another one comes in by, and where it was in each block of this run (the
    /// first is the last one of the run before).
    time: Time,
    clock: Beat,
    sync: Option<usize>,
    pulse: Pulse,
    beats: Vec<Beat>,
    ran: usize,
    /// What a tick of each output is to those who follow it, and which knob makes them late.
    ticks: Vec<Option<f64>>,
    swing: Option<usize>,
    /// Whether it is switched on, and how far it has come up or gone down: 0 is dark and silent.
    on: bool,
    power: f32,
    /// Which input takes MIDI, which notes came in there and are still down.
    midi: Option<usize>,
    down: u128,
    params: Vec<Param>,
    /// Settings as people left them, and those a song is moving: by number, and how far round.
    own: Vec<f32>,
    moved: [(u8, f32); MOVED],
}

/// Settings of one thing a song can move at once.
pub const MOVED: usize = 8;
/// (No setting has this number: no module has as many.)
pub const NONE: u8 = 255;

impl Node {
    /// Where in `past` an output is in a block; block 0 is the last one of the run before.
    #[inline]
    fn past(port: usize, block: usize) -> usize {
        port * (RUN + 1) + block
    }
    #[inline]
    fn keep(&mut self, block: usize) {
        for (n, out) in self.outs.iter().enumerate() {
            self.past[Self::past(n, block)] = *out;
        }
    }

    fn turn(&mut self, index: usize, value: f32) {
        self.goal[index] = value;
        self.turning = true;
        if !self.smooth[index] {
            self.now[index] = value;
        }
    }

    /// Sets its own clock. What only has a tempo runs whether it is told to or not.
    fn set_time(&mut self, playing: bool, bpm: f32, beat: Option<f64>, sr: f32) {
        if self.time == Time::None {
            return;
        }
        let bpm = bpm.clamp(20.0, 400.0);
        self.clock = Beat { playing: self.time == Time::Tempo || self.time.runs() && playing, bpm, per_frame: bpm as f64 / 60.0 / sr as f64, beat: beat.unwrap_or(self.clock.beat) };
    }

    fn hear(&mut self, e: Event) {
        let mut note = |note: u8, on: bool, vel: f32| {
            if self.notes.len() < NOTES {
                self.notes.push(Note { note, on, vel });
            }
        };
        match e {
            Event::On(n, v) => {
                self.down |= 1 << n;
                note(n, true, v as f32 / 127.0);
            }
            Event::Off(n) => {
                self.down &= !(1 << n);
                note(n, false, 0.0);
            }
            Event::Knob(k, v) => {
                let Some(p) = self.params.get(k as usize).filter(|p| !p.held && k != NONE) else { return };
                let Some(m) = self.moved.iter().position(|m| m.0 == k).or_else(|| self.moved.iter().position(|m| m.0 == NONE)) else { return };
                let t = v as f32 / FULL as f32;
                let value = p.value(t);
                self.moved[m] = (k, t);
                self.turn(k as usize, value);
            }
            Event::Free(k) => {
                if let Some(m) = self.moved.iter().position(|m| m.0 == k && k != NONE) {
                    self.moved[m] = (NONE, 0.0);
                    self.turn(k as usize, self.own[k as usize]);
                }
            }
        }
    }

    /// The cable was pulled: nothing hangs, and every knob is where it was.
    fn unheard(&mut self) {
        while self.down != 0 && self.notes.len() < NOTES {
            self.hear(Event::Off(self.down.trailing_zeros() as u8));
        }
        for m in 0..MOVED {
            if self.moved[m].0 != NONE {
                self.hear(Event::Free(self.moved[m].0));
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Jump {
    Done,
    /// Measured when the next block comes out.
    New,
    Fading,
}

/// The order modules run in and what each input reads.
#[derive(Default)]
pub struct Plan {
    steps: Vec<Step>,
    /// Modules that play together, each lot after those it listens to: one module, or all that listen to
    /// one another in a circle. First and last of them in `steps`.
    lots: Vec<(u32, u32)>,
    order: Order,
}

struct Step {
    slot: u16,
    from: Vec<Option<(u16, u16)>>,
    /// Which inputs hear what was played a block before: they close a circle.
    late: u64,
    /// Whether anybody could notice what it does: it stands in the room, or something does that
    /// listens to it.
    noticed: bool,
}

/// What nobody hears, and what has nothing to do, runs this many times coarser. Its lamps go on
/// blinking and its clock is right, and that is all that is seen of it.
const COARSE: u32 = 8;
/// Seconds of silence before something is said to have nothing to do: longer than any echo here.
const REST: f32 = 7.0;
/// Seconds a machine takes to come on or go off.
const POWER: f32 = 0.012;

/// Sends what a master recorder is given somewhere (a file being written).
pub type Tap = Box<dyn FnMut(f32, f32) + Send>;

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

/// What the engine is done with, for somebody else to free.
pub enum Trash {
    Node(#[allow(dead_code)] Box<Node>),
    Plan(#[allow(dead_code)] Plan),
    Mem(#[allow(dead_code)] Box<[f64; MEM]>),
    Tap(#[allow(dead_code)] Tap),
    Shot(#[allow(dead_code)] Arc<[f32]>),
    Reel(#[allow(dead_code)] Arc<Reel>),
    Score(#[allow(dead_code)] Arc<Song>),
}

/// What can be seen of a running module.
#[derive(Clone)]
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

impl Default for Look {
    fn default() -> Self {
        Self { leds: [0.0; LEDS], outs: [0.0; 40], screen: [0.0; SCREEN], mem: [0.0; MEM], moved: [(NONE, 0.0); MOVED], beat: 0.0, playing: false, bpm: 120.0 }
    }
}

#[derive(Default)]
pub struct View {
    pub looks: Vec<Look>,
    /// How loud it is at the ears, left and right.
    pub level: [f32; 2],
    /// A take is being listened to.
    pub taking: bool,
}

struct Playing {
    sound: Arc<[f32]>,
    pos: usize,
    at: Option<[f32; 3]>,
    gain: f32,
}

/// Where a module is while the sound is being made. Several threads have these, each at another one.
struct Slot(UnsafeCell<Option<Box<Node>>>);

// SAFETY: a module is changed only by whoever plays the lot it is in, and read by others only once that
// is done (`Crew` sees to it); and by the engine itself while nobody plays.
unsafe impl Sync for Slot {}

/// Headphones: what the pair in use gets, block by block. Only the module they are plugged into writes it.
struct Cans(UnsafeCell<Vec<[Buf; 2]>>);

// SAFETY: as for `Slot`.
unsafe impl Sync for Cans {}

pub struct Engine {
    sr: f32,
    nodes: Vec<Slot>,
    plan: Plan,
    crew: Option<Crew>,
    /// What share of the time there is it takes to play, and whether the crew is helping.
    busy: f32,
    helped: bool,
    cans: Cans,
    ears: Ears,
    room: Room,
    ring: Ring,
    phones: Option<usize>,
    /// 0 hearing the room, 1 in headphones.
    worn: f32,
    volume: f32,
    vol: f32,
    limit: f32,
    muffle: [One; 2],
    ghost: [f32; 2],
    shots: Vec<Playing>,
    take: Option<(Arc<[f32]>, usize)>,
    /// 1 while a take is heard, and whether it should be.
    taken: f32,
    taking: bool,
    outside: Outside,
    tap: Option<(usize, Tap)>,
    /// Made and not yet asked for: `used` of `made` frames are gone.
    out: [Vec<f32>; 2],
    used: usize,
    made: usize,
    blocks: u32,
    level: [f32; 2],
    pub view: Arc<Mutex<View>>,
    /// How long each slot has taken, in nanoseconds (for measuring).
    #[cfg(feature = "timing")]
    pub took: Vec<u64>,
}

impl Engine {
    pub fn new(sr: f32) -> Self {
        let view = View { looks: vec![Look::default(); SLOTS], ..Default::default() };
        Self {
            sr,
            nodes: (0..SLOTS).map(|_| Slot(UnsafeCell::new(None))).collect(),
            plan: Plan::default(),
            crew: None,
            busy: 0.0,
            helped: false,
            cans: Cans(UnsafeCell::new(vec![[[0.0; BLOCK]; 2]; RUN])),
            ears: Ears::default(),
            room: Room::default(),
            ring: Ring::new(sr),
            phones: None,
            worn: 0.0,
            volume: 0.8,
            vol: 0.0,
            limit: 1.0,
            muffle: [One(0.0); 2],
            ghost: [0.0; 2],
            shots: Vec::with_capacity(24),
            take: None,
            taken: 0.0,
            taking: false,
            outside: Outside::new(),
            tap: None,
            out: [vec![0.0; BLOCK * RUN], vec![0.0; BLOCK * RUN]],
            used: 0,
            made: 0,
            blocks: 0,
            level: [0.0; 2],
            view: Arc::new(Mutex::new(view)),
            #[cfg(feature = "timing")]
            took: vec![0; SLOTS + 2],
        }
    }

    /// Lets so many more processors help when a patch is much work. `begin` is the first thing each does.
    pub fn hire(&mut self, hands: usize, begin: fn()) {
        self.crew = (hands > 0).then(|| Crew::new(hands, begin)).filter(|c| c.hands() > 0);
    }

    /// Whether other processors are helping just now.
    pub fn is_helped(&self) -> bool {
        self.helped
    }

    fn node(&mut self, slot: usize) -> Option<&mut Node> {
        self.nodes.get_mut(slot)?.0.get_mut().as_deref_mut()
    }

    pub fn apply(&mut self, cmd: Cmd) -> Option<Trash> {
        match cmd {
            Cmd::Node { slot, node } => return self.nodes.get_mut(slot)?.0.get_mut().replace(node).map(Trash::Node),
            Cmd::Clear(slot) => return self.nodes.get_mut(slot)?.0.get_mut().take().map(Trash::Node),
            Cmd::Plan(plan) => {
                for Step { slot, from, .. } in &plan.steps {
                    if let Some(node) = self.node(*slot as usize) {
                        for (n, src) in from.iter().enumerate() {
                            if node.from[n] != *src {
                                node.from[n] = *src;
                                // Marked: the gap is measured when the next block comes in.
                                node.fix[n] = f32::NAN;
                            }
                        }
                    }
                }
                return Some(Trash::Plan(std::mem::replace(&mut self.plan, plan)));
            }
            Cmd::Param { slot, index, value } => {
                let node = self.node(slot)?;
                if value.is_finite() && index < node.goal.len() {
                    node.own[index] = value;
                    node.turn(index, value);
                }
            }
            Cmd::Note { slot, note } => {
                let node = self.node(slot)?;
                if node.notes.len() < NOTES {
                    node.notes.push(note);
                }
            }
            Cmd::Stand { slot, stand } => self.node(slot)?.stand = stand,
            Cmd::Near { slot, near } => self.node(slot)?.near = near,
            Cmd::Mem { slot, mem } => {
                if let Some(node) = self.node(slot) {
                    node.mem = *mem;
                }
                return Some(Trash::Mem(mem));
            }
            Cmd::Tape { slot, well, reel } => {
                let node = self.node(slot)?;
                node.jump = Jump::New;
                return std::mem::replace(node.tapes.get_mut(well)?, reel).map(Trash::Reel);
            }
            Cmd::Score { slot, song } => return self.node(slot)?.score.replace(song).map(Trash::Score),
            Cmd::Ears(ears) => self.ears = ears,
            Cmd::Room(room) => self.room = room,
            Cmd::Phones(slot) => self.phones = slot,
            Cmd::Play { playing, bpm, beat } => {
                let sr = self.sr;
                self.nodes.iter_mut().filter_map(|n| n.0.get_mut().as_mut()).for_each(|n| n.set_time(playing, bpm, beat, sr));
            }
            Cmd::Time { slot, playing, bpm, beat } => {
                let sr = self.sr;
                self.node(slot)?.set_time(playing, bpm, beat, sr);
            }
            Cmd::Power { slot, on } => {
                let node = self.node(slot)?;
                if node.on && !on {
                    // (Nothing hangs when it comes on again.)
                    node.unheard();
                }
                node.on = on;
                node.still = 0;
            }
            Cmd::Volume(v) => self.volume = v.clamp(0.0, 1.5),
            Cmd::Shot { sound, at, gain } => {
                if self.shots.len() == self.shots.capacity() {
                    return Some(Trash::Shot(sound));
                }
                self.shots.push(Playing { sound, pos: 0, at, gain });
            }
            Cmd::Take(None) => self.taking = false,
            Cmd::Take(Some(sound)) => {
                self.taking = true;
                return self.take.replace((sound, 0)).map(|t| Trash::Shot(t.0));
            }
            Cmd::Outside(levels) => self.outside.goal = levels,
            Cmd::Tap { slot, tap } => {
                let old = self.tap.take();
                self.tap = tap.map(|t| (slot, t));
                return old.map(|t| Trash::Tap(t.1));
            }
        }
        None
    }

    /// Fills interleaved stereo. `trash` takes sounds that ended.
    pub fn render(&mut self, out: &mut [f32], mut trash: impl FnMut(Trash)) {
        let mut out = out.as_chunks_mut::<2>().0;
        while !out.is_empty() {
            if self.used == self.made {
                let blocks = out.len().div_ceil(BLOCK).min(RUN);
                self.blocks(blocks, &mut trash);
                (self.used, self.made) = (0, blocks * BLOCK);
            }
            let many = out.len().min(self.made - self.used);
            let (now, later) = std::mem::take(&mut out).split_at_mut(many);
            for (frame, (l, r)) in now.iter_mut().zip(self.out[0][self.used..].iter().zip(&self.out[1][self.used..])) {
                *frame = [*l, *r];
            }
            self.used += many;
            out = later;
        }
    }

    /// Plays so many blocks: every module all of them before the next one does, so that what it needs
    /// is at hand only once, and those that do not hear each other at the same time if there is much to do.
    fn blocks(&mut self, blocks: usize, trash: &mut impl FnMut(Trash)) {
        let start = Instant::now();
        let stage = Stage { nodes: &self.nodes, plan: &self.plan, cans: &self.cans, blocks, first: self.blocks, sr: self.sr, ears: self.ears, room: self.room, phones: self.phones };
        match self.crew.as_ref().filter(|_| self.helped) {
            // SAFETY: the crew gives out every lot once, and after all it listens to.
            Some(crew) => crew.play(&self.plan.order, &|lot| unsafe { stage.lot(lot) }),
            // SAFETY: one after another, in an order where all that is listened to comes first.
            None => (0..self.plan.lots.len()).for_each(|lot| unsafe { stage.lot(lot) }),
        }
        #[cfg(feature = "timing")]
        for n in 0..SLOTS {
            if let Some(node) = self.nodes[n].0.get_mut() {
                self.took[n] += std::mem::take(&mut node.took);
            }
        }
        for k in 0..blocks {
            let (mut air, mut send) = ([[0.0; BLOCK]; 2], [0.0; BLOCK]);
            for step in &self.plan.steps {
                let Some(node) = self.nodes[step.slot as usize].0.get_mut().as_deref().filter(|n| n.heard >> k & 1 == 1) else { continue };
                let (far, ring) = &node.far[k];
                for s in 0..BLOCK {
                    air[0][s] += far[0][s];
                    air[1][s] += far[1][s];
                    send[s] += ring[s];
                }
            }
            if let Some((slot, tap)) = &mut self.tap
                && let Some(node) = self.nodes.get_mut(*slot).and_then(|n| n.0.get_mut().as_deref()).filter(|n| !n.outs.is_empty())
            {
                let (l, r) = (&node.past[Node::past(0, k + 1)], &node.past[Node::past(1.min(node.outs.len() - 1), k + 1)]);
                l.iter().zip(r).for_each(|(l, r)| tap(l * 0.2, r * 0.2));
            }
            let phones = if self.phones.is_some() { self.cans.0.get_mut()[k] } else { [[0.0; BLOCK]; 2] };
            self.mix(k, air, send, phones, trash);
        }
        let share = start.elapsed().as_secs_f32() * self.sr / (blocks * BLOCK) as f32;
        self.busy += (share - self.busy) * if share > self.busy { 0.2 } else { 0.02 };
        self.helped = self.crew.is_some() && self.busy > if self.helped { LIGHT } else { HEAVY };
        self.show(blocks);
    }

    /// What is heard of one block: the room, whatever is outside, headphones, and never too loud.
    fn mix(&mut self, block: usize, mut air: [Buf; 2], send: Buf, phones: [Buf; 2], trash: &mut impl FnMut(Trash)) {
        #[cfg(feature = "timing")]
        let start = std::time::Instant::now();
        let inside = self.room.holds(self.ears.at);
        self.ring.run(&send, &self.room, inside, &mut air);
        for shot in &mut self.shots {
            let (l, r) = shot.at.map_or((1.0, 1.0), |at| {
                let v = [at[0] - self.ears.at[0], at[1] - self.ears.at[1], at[2] - self.ears.at[2]];
                let far = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(0.3);
                let side = (v[0] * self.ears.right[0] + v[2] * self.ears.right[2]) / far;
                let g = 1.0 / (0.6 + far * 0.6);
                (g * (0.65 - 0.35 * side), g * (0.65 + 0.35 * side))
            });
            for s in 0..BLOCK {
                let v = shot.sound.get(shot.pos + s).copied().unwrap_or(0.0) * shot.gain;
                air[0][s] += v * l;
                air[1][s] += v * r;
            }
            shot.pos += BLOCK;
        }
        while let Some(done) = self.shots.iter().position(|s| s.pos >= s.sound.len()) {
            trash(Trash::Shot(self.shots.swap_remove(done).sound));
        }
        self.outside.run(self.sr, inside, &mut air);

        let wear = glide(0.05, self.sr);
        let vol = glide(0.03, self.sr);
        let k = pole(420.0, self.sr);
        let want = if self.phones.is_some() { 1.0 } else { 0.0 };
        for s in 0..BLOCK {
            self.worn += (want - self.worn) * wear;
            self.vol += (self.volume - self.vol) * vol;
            self.taken += (self.taking as u8 as f32 - self.taken) * wear;
            let mut both = [0.0; 2];
            for ear in 0..2 {
                // In headphones the room is far away and dull.
                let room = air[ear][s];
                let leak = self.muffle[ear].lp(room, k) * 0.14;
                let take = self.take.as_ref().and_then(|t| t.0.get(t.1 + s * 2 + ear)).copied().unwrap_or(0.0);
                both[ear] = ((room * (1.0 - self.worn) + (leak + phones[ear][s]) * self.worn) * (1.0 - self.taken) + take * self.taken) * self.vol + self.ghost[ear];
                self.ghost[ear] *= 0.997;
            }
            // Turned down in an instant when it is too much, and back up over a third of a second.
            let peak = both[0].abs().max(both[1].abs()) * self.limit;
            if peak > 0.89 {
                self.limit *= (0.89 / peak).max(0.98);
            } else {
                self.limit += (1.0 - self.limit) * 0.00006;
            }
            for ear in 0..2 {
                let v = both[ear] * self.limit;
                let v = if v.is_finite() { soft_top(v) } else { 0.0 };
                self.out[ear][block * BLOCK + s] = v;
                self.level[ear] = v.abs().max(self.level[ear] * 0.9998);
            }
        }
        if let Some((sound, pos)) = &mut self.take {
            *pos += BLOCK * 2;
            if *pos + (0.2 * self.sr) as usize > sound.len() {
                self.taking = false;
            }
            if !self.taking && self.taken < 0.001 && let Some((sound, _)) = self.take.take() {
                trash(Trash::Shot(sound));
            }
        }
        self.blocks = self.blocks.wrapping_add(1);
        #[cfg(feature = "timing")]
        { self.took[SLOTS + 1] += start.elapsed().as_nanos() as u64; }
    }

    /// Lets the others see how things are.
    fn show(&mut self, since: usize) {
        // About a hundred looks a second, and only when nobody else is looking.
        if self.blocks % ((self.sr / BLOCK as f32 / 100.0) as u32).max(1) < since as u32
            && let Ok(mut view) = self.view.try_lock()
        {
            for Step { slot, .. } in &self.plan.steps {
                if let (Some(node), Some(look)) = (self.nodes[*slot as usize].0.get_mut(), view.looks.get_mut(*slot as usize)) {
                    for (a, b) in look.leds.iter_mut().zip(&node.leds) {
                        *a = *b;
                    }
                    for (a, b) in look.outs.iter_mut().zip(&node.outs) {
                        *a = b.iter().fold(*a * 0.9, |m, v| m.max(v.abs()));
                    }
                    look.screen = node.screen;
                    look.mem = node.mem;
                    look.moved = node.moved;
                    if let Some(b) = node.beats.get(node.ran) {
                        (look.beat, look.playing, look.bpm) = (b.beat + if b.playing { b.per_frame * BLOCK as f64 } else { 0.0 }, b.playing && node.on, b.bpm);
                    }
                }
            }
            view.level = self.level;
            view.taking = self.taking;
        }
    }
}

/// All that playing a run of blocks needs to know.
struct Stage<'a> {
    nodes: &'a [Slot],
    plan: &'a Plan,
    cans: &'a Cans,
    blocks: usize,
    /// The number of the first of them.
    first: u32,
    sr: f32,
    ears: Ears,
    room: Room,
    phones: Option<usize>,
}

impl Slot {
    /// What was played there.
    ///
    /// # Safety
    /// Nobody may be playing it on another thread.
    #[inline]
    unsafe fn past(&self, port: usize, block: usize) -> Option<Buf> {
        // SAFETY: the caller's promise.
        let node = unsafe { (*self.0.get()).as_deref() }?;
        (port < node.outs.len()).then(|| node.past[Node::past(port, block)])
    }
}

impl Slot {
    /// Where the clock there was in a block, for who follows that output of it. None if it is no clock.
    ///
    /// # Safety
    /// As for [`Slot::past`].
    unsafe fn time(&self, port: usize, block: usize) -> Option<Beat> {
        // SAFETY: the caller's promise.
        let node = unsafe { (*self.0.get()).as_deref() }?;
        let ticks = (*node.ticks.get(port)?)?;
        Some(followed(node.beats[block], ticks, node.swing.map_or(0.0, |n| node.now[n])))
    }
}

impl Stage<'_> {
    /// Plays one lot.
    ///
    /// # Safety
    /// Everything it listens to has been played, and nobody else plays or changes it meanwhile.
    unsafe fn lot(&self, lot: usize) {
        let (from, to) = self.plan.lots[lot];
        let steps = &self.plan.steps[from as usize..to as usize];
        for step in steps {
            // SAFETY: the caller's promise; one at a time.
            if let Some(node) = unsafe { (*self.nodes[step.slot as usize].0.get()).as_deref_mut() } {
                node.heard = 0;
                node.keep(0);
                node.beats[0] = node.beats[RUN.min(node.ran)];
                node.ran = self.blocks;
            }
        }
        let knob = glide(0.006, self.sr / BLOCK as f32);
        let fade = 1.0 - glide(0.0025, self.sr);
        let mut ins = [[0.0; BLOCK]; JACKS];
        for k in 0..self.blocks {
            for step in steps {
                // SAFETY: as above.
                unsafe { self.step(step, k, knob, fade, &mut ins) };
            }
        }
    }

    /// One block of one module.
    ///
    /// # Safety
    /// As for [`Stage::lot`].
    unsafe fn step(&self, Step { slot, from, late, noticed }: &Step, k: usize, knob: f32, fade: f32, ins: &mut [Buf; JACKS]) {
        let count = self.first.wrapping_add(k as u32);
        let at = self.nodes[*slot as usize].0.get();
        // SAFETY: the caller's promise.
        let Some(node) = (unsafe { (*at).as_deref_mut() }) else { return };
        // What time it is there: by its own clock, or by the one it is plugged into.
        let lead = node.sync.and_then(|n| from[n].map(|f| (n, f)));
        let mut beat = node.clock;
        let mut counted = None;
        if let Some((n, (s, port))) = lead {
            let block = if late >> n & 1 == 1 { k } else { k + 1 };
            // SAFETY: as for what comes through its cables, below.
            match (s != *slot).then(|| unsafe { self.nodes[s as usize].time(port as usize, block) }).flatten() {
                Some(there) => beat = there,
                None => counted = Some(n),
            }
        } else if node.clock.playing && node.on {
            node.clock.beat += node.clock.per_frame * BLOCK as f64;
        }
        if !node.on && node.power == 0.0 {
            // Switched off: dark, silent, and no work at all.
            node.notes.clear();
            if node.beats[k].playing || node.screen[0] != 0.0 || node.leds.iter().any(|l| *l != 0.0) || node.still != u32::MAX {
                node.outs.fill([0.0; BLOCK]);
                node.leds.fill(0.0);
                node.screen.fill(0.0);
                node.air = [0.0; BLOCK];
                node.held.fill(0.0);
                node.still = u32::MAX;
            }
            node.beats[k + 1] = Beat { playing: false, ..beat };
            node.keep(k + 1);
            if self.phones == Some(*slot as usize) {
                // SAFETY: as below.
                unsafe { (&mut *self.cans.0.get())[k] = [[0.0; BLOCK]; 2] };
            }
            return;
        }
        node.beats[k + 1] = if counted.is_some() { node.beats[k] } else { beat };
        if !noticed && !count.is_multiple_of(COARSE) {
            node.keep(k + 1);
            return;
        }
        let mut plugged = 0u64;
        let mut still = node.notes.is_empty();
        for (n, src) in from.iter().enumerate() {
            let input = &mut ins[n];
            *input = [0.0; BLOCK];
            if src.is_none() && node.last[n] == 0.0 && node.fix[n] == 0.0 && node.midi != Some(n) {
                continue;
            }
            if let Some((s, port)) = src {
                plugged |= 1 << n;
                let (port, block) = (*port as usize, if late >> n & 1 == 1 { k } else { k + 1 });
                let past = if s == slot {
                    node.outs.get(port).map(|_| node.past[Node::past(port, block)])
                } else {
                    // SAFETY: only what was played is read: by a lot that is done, or by another in
                    // this one, which this thread has to itself.
                    unsafe { self.nodes[*s as usize].past(port, block) }
                };
                if let Some(buf) = past {
                    *input = buf;
                }
            }
            if node.midi == Some(n) {
                // (Numbers, not volts: read here, and nobody else ever sees them.)
                if node.fix[n].is_nan() || src.is_none() {
                    node.fix[n] = 0.0;
                    node.unheard();
                }
                for v in input.iter_mut() {
                    if let Some(e) = Event::unpack(std::mem::take(v)) {
                        node.hear(e);
                        still = false;
                    }
                }
                continue;
            }
            // (Said so that the processor can look at many at once, as below.)
            let last = node.last[n];
            still &= !input.iter().fold(false, |moved, v| moved | ((v - last).abs() >= 1e-5));
            let fix = &mut node.fix[n];
            still &= *fix == 0.0;
            if fix.is_nan() {
                *fix = node.last[n] - input[0];
            }
            if *fix != 0.0 {
                for v in input.iter_mut() {
                    *v += *fix;
                    *fix *= fade;
                }
                if fix.abs() < 1e-4 {
                    *fix = 0.0;
                }
            }
            node.last[n] = input[BLOCK - 1];
        }
        if let Some(n) = counted {
            beat = node.pulse.follow(&ins[n], self.sr);
            node.beats[k + 1] = beat;
        }
        if node.turning {
            still = false;
            let mut turning = false;
            for (now, goal) in node.now.iter_mut().zip(&node.goal) {
                let next = *now + (goal - *now) * knob;
                *now = if (goal - next).abs() < 1e-5 { *goal } else { next };
                turning |= *now != *goal;
            }
            node.turning = turning;
        }
        // (Machines that play by themselves may be counting a long rest.)
        let rests = node.may_rest && !(node.plays && beat.playing);
        if !still || !rests || node.jump != Jump::Done {
            node.still = 0;
        }
        let resting = node.still > (REST * self.sr) as u32 / BLOCK as u32;
        if resting && !(count + *slot as u32).is_multiple_of(COARSE) {
            node.still += 1;
            node.keep(k + 1);
            return;
        }
        let coarse = if resting || !noticed { COARSE } else { 1 } as f32;
        let n = node;
        n.air = [0.0; BLOCK];
        let mut io = Io {
            sr: self.sr / coarse,
            ins: &ins[..from.len()],
            plugged,
            outs: &mut n.outs,
            p: &n.now,
            leds: &mut n.leds,
            mem: &mut n.mem,
            screen: &mut n.screen,
            beat: Beat { per_frame: beat.per_frame * coarse as f64, ..beat },
            notes: &n.notes,
            air: &mut n.air,
            phones: &mut n.phones,
            near: n.near,
            tapes: &n.tapes,
            score: n.score.as_deref(),
        };
        #[cfg(feature = "timing")]
        let start = std::time::Instant::now();
        (n.run)(&mut io);
        #[cfg(feature = "timing")]
        { n.took += start.elapsed().as_nanos() as u64; }
        n.notes.clear();
        // Pulling a cassette out in the middle of a note is no click either.
        if n.jump != Jump::Done {
            let mut left = 0.0f32;
            for (out, off) in n.outs.iter_mut().chain([&mut n.air]).zip(&mut n.held) {
                if n.jump == Jump::New {
                    *off -= out[0];
                }
                for v in out.iter_mut() {
                    *v += *off;
                    *off *= fade;
                }
                left = left.max(off.abs());
            }
            n.jump = if left < 1e-4 { Jump::Done } else { Jump::Fading };
        }
        if n.jump == Jump::Done {
            for (out, last) in n.outs.iter().chain([&n.air]).zip(&mut n.held) {
                *last = out[BLOCK - 1];
            }
        }
        // Switched on or off it comes and goes in a moment, not in none.
        let goal = n.on as u8 as f32;
        if n.power != goal {
            let step = (goal - n.power).signum() / (POWER * self.sr);
            let from = n.power;
            n.power = if (goal - from).abs() <= step.abs() * BLOCK as f32 { goal } else { from + step * BLOCK as f32 };
            for buf in n.outs.iter_mut().chain([&mut n.air]).chain(&mut n.phones) {
                buf.iter_mut().enumerate().for_each(|(s, v)| *v *= (from + step * (s + 1) as f32).clamp(0.0, 1.0));
            }
        }
        // The power rails; and nothing that is not a number ever gets further. Asleep only once nothing at
        // all comes out of it; and awake with the first that does.
        let mut loud = 0u32;
        for out in n.outs.iter_mut().chain([&mut n.air]) {
            for v in out.iter_mut() {
                *v = if v.abs() <= f32::MAX { v.clamp(-12.0, 12.0) } else { 0.0 };
                loud |= (v.abs() >= 1e-5) as u32;
            }
        }
        let silent = loud == 0;
        n.still = if silent { n.still.saturating_add(1) } else { 0 };
        if let Some(voice) = &mut n.voice {
            let loud = n.air.iter().any(|v| v.abs() > 1e-5);
            n.quiet = if loud { 0 } else { n.quiet.saturating_add(1) };
            if n.quiet < (0.35 * self.sr) as u32 / BLOCK as u32 {
                let (far, ring) = &mut n.far[k];
                (*far, *ring) = ([[0.0; BLOCK]; 2], [0.0; BLOCK]);
                voice.run(&n.air, &n.stand, &self.ears, &self.room, self.sr, far, ring);
                n.heard |= 1 << k;
            }
        }
        if self.phones == Some(*slot as usize) {
            // SAFETY: there is one such module, and nobody reads it before all have played.
            unsafe {
                let cans = &mut *self.cans.0.get();
                cans[k] = n.phones;
            }
        }
        n.keep(k + 1);
    }
}

/// Untouched up to -3 dB or so, then rounded so it never goes over.
fn soft_top(v: f32) -> f32 {
    let a = v.abs();
    if a < 0.7 { v } else { v.signum() * (0.7 + 0.3 * soft((a - 0.7) / 0.3)) }
}

/// The world beyond the window.
struct Outside {
    goal: [f32; 6],
    now: [f32; 6],
    noise: [Noise; 2],
    bands: [[Svf; 4]; 2],
    slow: f32,
    open: f32,
    shut: [One; 2],
    drops: [f32; 2],
    chirp: f32,
}

impl Outside {
    fn new() -> Self {
        Self { goal: [0.0; 6], now: [0.0; 6], noise: [Noise::new(71), Noise::new(913)], bands: Default::default(), slow: 0.0, open: 0.0, shut: [One(0.0); 2], drops: [0.0; 2], chirp: 0.0 }
    }
    fn run(&mut self, sr: f32, inside: bool, out: &mut [Buf; 2]) {
        for (now, goal) in self.now.iter_mut().zip(self.goal) {
            *now += (goal - *now) * 0.001;
        }
        if self.now.iter().all(|v| *v < 1e-4) {
            return;
        }
        let [rain, wind, waves, night, city, hum] = self.now;
        self.slow += BLOCK as f32 / sr;
        let t = self.slow;
        let gust = 0.55 + 0.3 * (t * 0.37).sin() + 0.15 * (t * 1.13).sin();
        let swell = (0.5 + 0.5 * (t * 0.62).sin()).powi(3);
        self.open += (if inside { 0.0 } else { 1.0 } - self.open) * 0.002;
        let k = pole(500.0 + 9000.0 * self.open, sr);
        let level = 0.35 + 0.65 * self.open;
        let g = [svf_g(260.0 + 320.0 * gust, sr), svf_g(420.0 + 900.0 * swell, sr), svf_g(110.0, sr), svf_g(3000.0, sr)];
        for ear in 0..2 {
            for s in 0..BLOCK {
                let n = self.noise[ear].next();
                let b = &mut self.bands[ear];
                let mut v = b[0].run(n, g[0], 0.6).bp * wind * gust * 0.08;
                v += b[1].run(n, g[1], 1.2).lp * waves * (0.05 + 0.2 * swell);
                v += b[2].run(n, g[2], 0.9).lp * city * 0.22;
                if self.noise[ear].unit() > 0.9994 {
                    self.drops[ear] = 1.0;
                }
                self.drops[ear] *= 0.985;
                v += (b[3].run(n, g[3], 1.4).bp * 0.05 + n * self.drops[ear] * 0.07) * rain;
                let time = t + s as f32 / sr;
                // Crickets: two of them, one each side, taking turns.
                let song = ((time * (3.1 + ear as f32 * 0.4)).fract() < 0.22) as u8 as f32 * (time * 27.0 * std::f32::consts::TAU).sin().max(0.0);
                self.chirp += (song - self.chirp) * 0.01;
                v += (time * (4100.0 + 330.0 * ear as f32) * std::f32::consts::TAU).sin() * self.chirp * night * 0.012;
                v += ((time * 55.0 * std::f32::consts::TAU).sin() + 0.4 * (time * 82.6 * std::f32::consts::TAU).sin()) * hum * 0.018;
                out[ear][s] += self.shut[ear].lp(v, k) * level;
            }
        }
    }
}

/// Whether a module draws what it hears.
fn shows(d: &Def) -> bool {
    d.ctls.iter().any(|c| matches!(c, Ctl::Screen(_)))
}

// ---- Editing -------------------------------------------------------------------------------

#[derive(Clone)]
struct Held {
    slot: usize,
    def: usize,
    ins: usize,
    outs: usize,
    reel: Option<Arc<Reel>>,
}

/// The patch as it is edited. Things are known by the studio's own numbers.
pub struct Patch {
    pub sr: f32,
    held: BTreeMap<u32, Held>,
    /// What each input is plugged into.
    cables: BTreeMap<(u32, u8), (u32, u8)>,
    /// What is on each cassette that has been in a machine, or came with the studio.
    tapes: BTreeMap<u32, Arc<Reel>>,
    free: Vec<usize>,
}

impl Patch {
    pub fn new(sr: f32) -> Self {
        Self { sr, held: BTreeMap::new(), cables: BTreeMap::new(), tapes: BTreeMap::new(), free: (0..SLOTS).rev().collect() }
    }

    /// Builds a module. `None` when the studio is full or it is already there.
    pub fn add(&mut self, id: u32, def: usize, params: &[f32]) -> Option<Cmd> {
        if self.held.contains_key(&id) {
            return None;
        }
        let d: &Def = modules::all().get(def)?;
        let slot = self.free.pop()?;
        let counts = d.counts();
        let reel = d.reel.map(|(tracks, seconds)| Arc::new(Reel::new(tracks, seconds, self.sr)));
        let run = (d.make)(&Make { sr: self.sr, seed: id as u64 * 7919 + 17, reel: reel.clone() });
        let start: Vec<f32> = counts.params.iter().enumerate().map(|(n, p)| params.get(n).copied().filter(|v| v.is_finite()).unwrap_or(p.def).clamp(p.min, p.max)).collect();
        let node = Node {
            run,
            outs: vec![[0.0; BLOCK]; counts.outs.len()],
            past: vec![[0.0; BLOCK]; counts.outs.len() * (RUN + 1)],
            far: if matches!(d.form, Form::Deck { .. }) { vec![([[0.0; BLOCK]; 2], [0.0; BLOCK]); RUN] } else { Vec::new() },
            heard: 0,
            #[cfg(feature = "timing")]
            took: 0,
            goal: start.clone(),
            own: start.clone(),
            now: start,
            score: None,
            midi: counts.ins.iter().position(|n| *n == modules::MIDI),
            down: 0,
            moved: [(NONE, 0.0); MOVED],
            smooth: counts.params.iter().map(|p| p.smooth && p.unit != "st").collect(),
            turning: false,
            leds: vec![0.0; counts.leds.len()],
            mem: [0.0; MEM],
            screen: [0.0; SCREEN],
            notes: Vec::with_capacity(NOTES),
            last: vec![0.0; counts.ins.len()],
            fix: vec![0.0; counts.ins.len()],
            from: vec![None; counts.ins.len()],
            air: [0.0; BLOCK],
            phones: [[0.0; BLOCK]; 2],
            voice: matches!(d.form, Form::Deck { .. }).then(|| Voice::new(self.sr)),
            quiet: u32::MAX,
            still: 0,
            may_rest: reel.is_none() && counts.wells == 0,
            plays: matches!(d.group, Group::Machine | Group::Keys | Group::Seq | Group::Mod | Group::Source | Group::Stage | Group::Tape),
            stand: Stand::default(),
            near: [9.0, 1.0],
            tapes: Default::default(),
            jump: Jump::Done,
            held: vec![0.0; counts.outs.len() + 1],
            time: d.time,
            clock: Beat { bpm: 120.0, per_frame: 2.0 / self.sr as f64, playing: d.time == Time::Tempo, beat: 0.0 },
            sync: counts.ins.iter().position(|n| *n == SYNC).filter(|_| d.time != Time::None),
            pulse: Pulse::default(),
            beats: vec![Beat::default(); RUN + 1],
            ran: 0,
            ticks: counts.outs.iter().map(|n| crate::time::ticks(n).filter(|_| d.time.runs())).collect(),
            swing: (d.key == "studio").then(|| counts.params.iter().position(|p| p.name == "SWING")).flatten(),
            on: true,
            power: 1.0,
            params: counts.params,
        };
        self.held.insert(id, Held { slot, def, ins: counts.ins.len(), outs: counts.outs.len(), reel });
        Some(Cmd::Node { slot, node: Box::new(node) })
    }

    /// Takes a module out with every cable it had. Send [`Patch::plan`] first, then this.
    pub fn remove(&mut self, id: u32) -> Option<Cmd> {
        let held = self.held.remove(&id)?;
        self.cables.retain(|to, from| to.0 != id && from.0 != id);
        // (Used again last, so what still sounds from it is not cut off by a newcomer.)
        self.free.insert(0, held.slot);
        Some(Cmd::Clear(held.slot))
    }

    pub fn plug(&mut self, from: (u32, u8), to: (u32, u8)) -> bool {
        let good = self.held.get(&from.0).is_some_and(|h| (from.1 as usize) < h.outs) && self.held.get(&to.0).is_some_and(|h| (to.1 as usize) < h.ins);
        if good {
            self.cables.insert(to, from);
        }
        good
    }

    pub fn unplug(&mut self, to: (u32, u8)) -> bool {
        self.cables.remove(&to).is_some()
    }

    pub fn slot(&self, id: u32) -> Option<usize> {
        self.held.get(&id).map(|h| h.slot)
    }
    pub fn def(&self, id: u32) -> Option<&'static Def> {
        self.held.get(&id).and_then(|h| modules::all().get(h.def))
    }
    pub fn reel(&self, id: u32) -> Option<&Arc<Reel>> {
        self.held.get(&id).and_then(|h| h.reel.as_ref()).or_else(|| self.tapes.get(&id))
    }

    /// What is on a cassette; a blank one is unwrapped the first time it is asked for.
    pub fn cassette(&mut self, id: u32) -> &Arc<Reel> {
        let sr = self.sr;
        self.tapes.entry(id).or_insert_with(|| Arc::new(Reel::new(4, CASSETTE, sr)))
    }
    /// Cassettes that are not there any more.
    pub fn keep_cassettes(&mut self, keep: impl Fn(u32) -> bool) {
        self.tapes.retain(|id, _| keep(*id));
    }
    pub fn insert(&mut self, machine: u32, well: usize, tape: Option<u32>) -> Option<Cmd> {
        let slot = self.slot(machine)?;
        Some(Cmd::Tape { slot, well, reel: tape.map(|id| self.cassette(id).clone()) })
    }
    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.held.keys().copied()
    }

    /// Every module after the ones it listens to; where cables go in a circle, one of them is a
    /// block late.
    pub fn plan(&self) -> Cmd {
        let mut done: BTreeMap<u32, bool> = BTreeMap::new();
        let mut order = Vec::new();
        for start in self.held.keys() {
            let mut stack = vec![(*start, false)];
            while let Some((id, leaving)) = stack.pop() {
                if leaving {
                    done.insert(id, true);
                    order.push(id);
                    continue;
                }
                if done.contains_key(&id) {
                    continue;
                }
                done.insert(id, false);
                stack.push((id, true));
                for (_, from) in self.cables.range((id, 0)..=(id, u8::MAX)) {
                    if !done.contains_key(&from.0) {
                        stack.push((from.0, false));
                    }
                }
            }
        }
        // Back from everything that is seen or heard to all it hangs on.
        let mut noticed: BTreeSet<u32> = BTreeSet::new();
        let mut look: Vec<u32> = self.held.iter().filter(|(_, h)| h.reel.is_some() || modules::all().get(h.def).is_none_or(|d| matches!(d.form, Form::Deck { .. }) || d.counts().wells > 0 || shows(d))).map(|(id, _)| *id).collect();
        while let Some(id) = look.pop() {
            if noticed.insert(id) {
                look.extend(self.cables.range((id, 0)..=(id, u8::MAX)).map(|(_, from)| from.0));
            }
        }
        let lots = self.lots(&order);
        let lot_of: BTreeMap<u32, (usize, usize)> = lots.iter().enumerate().flat_map(|(n, l)| l.iter().enumerate().map(move |(at, id)| (*id, (n, at)))).collect();
        let (mut steps, mut spans, mut after) = (Vec::new(), Vec::new(), Vec::new());
        for lot in &lots {
            let first = steps.len() as u32;
            let mut needs = BTreeSet::new();
            for id in lot {
                let held = &self.held[id];
                let me = lot_of[id];
                let mut late = 0u64;
                let from = (0..held.ins as u8)
                    .map(|n| {
                        let (s, port) = self.cables.get(&(*id, n))?;
                        let it = lot_of[s];
                        if it.0 != me.0 {
                            needs.insert(it.0);
                        } else if it.1 >= me.1 {
                            late |= 1 << n;
                        }
                        Some((self.held[s].slot as u16, *port as u16))
                    })
                    .collect();
                steps.push(Step { slot: held.slot as u16, from, late, noticed: noticed.contains(id) });
            }
            spans.push((first, steps.len() as u32));
            after.push(needs.into_iter().collect::<Vec<_>>());
        }
        Cmd::Plan(Plan { steps, lots: spans, order: Order::new(&after) })
    }

    /// Modules that listen to one another in a circle together, all others by themselves; every lot
    /// after those it listens to, and in each the modules as they are in `order`.
    fn lots(&self, order: &[u32]) -> Vec<Vec<u32>> {
        #[derive(Clone, Copy)]
        struct Seen {
            at: usize,
            low: usize,
            open: bool,
        }
        let place: BTreeMap<u32, usize> = order.iter().enumerate().map(|(n, id)| (*id, n)).collect();
        let hears = |id: u32| self.cables.range((id, 0)..=(id, u8::MAX)).map(|(_, from)| from.0).collect::<Vec<_>>();
        let mut seen: BTreeMap<u32, Seen> = BTreeMap::new();
        let (mut out, mut open) = (Vec::new(), Vec::new());
        for start in order {
            if seen.contains_key(start) {
                continue;
            }
            // (Tarjan's, without calling itself: what is looked at, what it hears, and how far that got.)
            let mut way: Vec<(u32, Vec<u32>, usize)> = Vec::new();
            let mut go = Some(*start);
            loop {
                if let Some(id) = go.take() {
                    let at = seen.len();
                    seen.insert(id, Seen { at, low: at, open: true });
                    open.push(id);
                    way.push((id, hears(id), 0));
                }
                let Some((id, all, n)) = way.last_mut() else { break };
                let id = *id;
                if let Some(next) = all.get(*n).copied() {
                    *n += 1;
                    match seen.get(&next).copied() {
                        None => go = Some(next),
                        Some(s) if s.open => { if let Some(me) = seen.get_mut(&id) { me.low = me.low.min(s.at) } }
                        Some(_) => {}
                    }
                    continue;
                }
                way.pop();
                let me = seen[&id];
                if let Some((above, ..)) = way.last() && let Some(a) = seen.get_mut(above) {
                    a.low = a.low.min(me.low);
                }
                if me.low == me.at {
                    let from = open.iter().rposition(|o| *o == id).unwrap_or(0);
                    let mut lot = open.split_off(from);
                    lot.iter().for_each(|o| if let Some(s) = seen.get_mut(o) { s.open = false });
                    lot.sort_by_key(|o| place[o]);
                    out.push(lot);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twelve voices, each through a chain to a loudspeaker, with a cable that closes a circle here and there.
    fn busy(crew: usize) -> (Engine, Patch) {
        let (mut e, mut p) = (Engine::new(48_000.0), Patch::new(48_000.0));
        if crew > 0 {
            e.hire(crew, || {});
        }
        let all = modules::all();
        let add = |e: &mut Engine, p: &mut Patch, id: u32, key: &str| {
            let def = all.iter().position(|d| d.key == key).unwrap();
            assert!(e.apply(p.add(id, def, &[]).unwrap()).is_none());
        };
        for v in 0..12u32 {
            for (n, key) in ["lfo", "vco", "ladder", "chorus", "reverb", "monitor"].iter().enumerate() {
                add(&mut e, &mut p, v * 10 + 10 + n as u32, key);
            }
            let id = |n: u32| v * 10 + 10 + n;
            assert!(p.plug((id(0), 0), (id(1), 0)) && p.plug((id(1), 0), (id(2), 0)) && p.plug((id(2), 0), (id(3), 0)) && p.plug((id(3), 0), (id(4), 0)));
            // Every other voice hears the end of the one before it; two of them hear themselves.
            assert!(p.plug((if v % 2 == 1 { id(4) - 10 } else { id(4) }, 0), (id(2), 1)));
            assert!(p.plug((id(4), 0), (id(5), 0)));
        }
        let plan = p.plan();
        e.apply(plan);
        e.apply(Cmd::Play { playing: true, bpm: 120.0, beat: Some(0.0) });
        (e, p)
    }

    #[test]
    fn circles_stay_together_and_all_else_is_apart() {
        let (_, p) = busy(0);
        let Cmd::Plan(plan) = p.plan() else { unreachable!() };
        assert_eq!(plan.steps.len(), 72);
        let long: Vec<u32> = plan.lots.iter().map(|l| l.1 - l.0).filter(|l| *l > 1).collect();
        assert_eq!(long, vec![3; 6]);
        assert!(plan.steps.iter().all(|s| s.late.count_ones() <= 1));
    }

    #[test]
    fn it_sounds_the_same_however_many_play_it_and_however_it_is_asked_for() {
        let mut heard: Vec<Vec<f32>> = Vec::new();
        for (crew, part) in [(0, 512), (0, 16), (0, 37), (1, 512), (3, 512), (3, 100), (6, 1000)] {
            let (mut e, _p) = busy(crew);
            let mut out = vec![0.0; 48_000];
            for o in out.chunks_mut(part * 2) {
                (e.busy, e.helped) = (1.0, crew > 0);
                e.render(o, |_| {});
            }
            assert!(out.iter().any(|v| v.abs() > 0.01));
            heard.push(out);
        }
        for other in &heard[1..] {
            assert!(heard[0] == *other);
        }
    }

    #[test]
    fn help_is_asked_for_only_when_it_is_needed() {
        let mut e = Engine::new(48_000.0);
        e.hire(2, || {});
        e.render(&mut [0.0; 4096], |_| {});
        assert!(!e.is_helped());
    }
}
