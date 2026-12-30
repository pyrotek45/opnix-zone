//! The way to the ears: the sound card, and keeping the engine told what the studio is.
//! Without a sound card everything runs just the same, unheard.

use crate::{
    ink::hash,
    studio::{Id, Op, Place, Room, Studio, Thing},
    things::{DECK_CELL, find},
};
use bevy::{prelude::*, platform::cell::SyncCell};
use crate::shared::Say;
use oz_rack::score::{NOWHERE, TRACKS, VOLTS};
use oz_rack::{
    dsp::no_dust,
    Cmd, Engine, Patch, SLOTS, Trash, View,
    def::{Group, Note},
    modules,
    reel::Reel,
    space::{Ears, Stand},
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

/// Noises things make when they are handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fx {
    PlugIn,
    PlugOut,
    Click,
    Tick,
    Put,
    Lift,
    Pop,
    Step,
    Door,
    Meow,
    Coffee,
    Coin,
    Gong,
    Quack,
    Clunk,
    Strum,
    Wave,
    Clap,
    Bounce,
    Whoosh,
}

/// One noise by itself.
pub fn noise(fx: Fx, sr: f32) -> Vec<f32> {
    noises(sr).get(&fx).map(|s| s.to_vec()).unwrap_or_default()
}

fn noises(sr: f32) -> HashMap<Fx, Arc<[f32]>> {
    let make = |secs: f32, f: &dyn Fn(f32, f32) -> f32| -> Arc<[f32]> {
        let n = (secs * sr) as usize;
        (0..n).map(|k| { let t = k as f32 / sr; f(t, hash(k as i32, 77) * 2.0 - 1.0) * ((n - k) as f32 / (0.004 * sr)).min(1.0) }).collect()
    };
    let tau = std::f32::consts::TAU;
    let tone = move |hz: f32, t: f32| (hz * t * tau).sin();
    let clack = move |t: f32, w: f32, hz: f32, k: f32| (tone(hz, t) * 0.6 + w * 0.5) * (-t * k).exp();
    [
        (Fx::PlugIn, make(0.12, &|t, w| clack(t, w, 1500.0, 160.0) * 0.5 + if t > 0.028 { clack(t - 0.028, w, 620.0, 90.0) * 0.8 } else { 0.0 })),
        (Fx::PlugOut, make(0.1, &|t, w| clack(t, w, 520.0, 80.0) * 0.6 + if t > 0.02 { clack(t - 0.02, w, 1900.0, 190.0) * 0.4 } else { 0.0 })),
        (Fx::Click, make(0.05, &|t, w| clack(t, w, 2300.0, 260.0) * 0.5)),
        (Fx::Tick, make(0.02, &|t, w| clack(t, w, 3300.0, 600.0) * 0.25)),
        (Fx::Put, make(0.25, &|t, w| tone(95.0 * (1.0 + (-t * 40.0).exp()), t) * (-t * 22.0).exp() * 0.9 + w * (-t * 90.0).exp() * 0.3)),
        (Fx::Lift, make(0.14, &|t, w| w * (t * 60.0).min(1.0) * (-t * 34.0).exp() * 0.3 + tone(180.0 + t * 900.0, t) * (-t * 26.0).exp() * 0.3)),
        (Fx::Pop, make(0.16, &|t, _| tone(520.0 + 900.0 * t, t) * (-t * 26.0).exp() * 0.5)),
        (Fx::Step, make(0.09, &|t, w| (w * 0.35 + tone(120.0, t)) * (-t * 60.0).exp() * 0.5)),
        (Fx::Door, make(0.7, &|t, _| (tone(523.0, t) * (-t * 5.0).exp() + if t > 0.16 { tone(784.0, t) * (-(t - 0.16) * 5.0).exp() } else { 0.0 }) * 0.35)),
        (Fx::Meow, make(0.5, &|t, _| { let f = 420.0 + 380.0 * (t * 6.0).sin().max(0.0); let v = tone(f, t); (v * 0.6 + (v * 3.0).sin() * 0.25) * (t * 14.0).min(1.0) * (-t * 5.0).exp() })),
        (Fx::Coffee, make(2.4, &|t, w| w * 0.12 * (t * 3.0).min(1.0) * ((2.4 - t) * 2.0).min(1.0) * (0.7 + 0.3 * tone(11.0, t)) + tone(98.0, t) * 0.12 * ((2.4 - t) * 2.0).min(1.0))),
        (Fx::Gong, make(5.0, &|t, w| { let k = |f: f32, d: f32, up: f32| tone(f, t) * (-t * d).exp() * (1.0 - (-t * up).exp()); (k(74.0, 0.5, 60.0) + k(121.3, 0.7, 30.0) * 0.8 + k(187.1, 0.9, 12.0) * 0.6 + k(263.7, 1.1, 6.0) * 0.5 + k(391.0, 1.5, 4.0) * 0.35 + k(547.9, 2.0, 3.0) * 0.22 + w * (-t * 40.0).exp() * 0.4) * 0.3 * ((5.0 - t) * 2.0).min(1.0) })),
        (Fx::Bounce, make(0.2, &|t, w| tone(170.0 + 260.0 * (-t * 30.0).exp(), t) * (-t * 26.0).exp() * 0.8 * (t * 900.0).min(1.0) + w * (-t * 220.0).exp() * 0.15)),
        (Fx::Whoosh, make(0.3, &|t, w| w * (t / 0.3 * std::f32::consts::PI).sin().powi(2) * 0.16)),
        (Fx::Quack, make(0.24, &|t, _| { let p = t * (640.0 - 900.0 * t); let v = (p.fract() * 2.0 - 1.0) * 0.6 + tone(1250.0, t) * (p.fract() * 2.0 - 1.0) * 0.6; v * (t * 90.0).min(1.0) * ((0.24 - t) * 18.0).clamp(0.0, 1.0) * 0.5 })),
        (Fx::Clunk, make(0.75, &|t, w| { let hit = |a: f32| if t > a { (tone(140.0, t - a) * 0.8 + w * 0.5) * (-(t - a) * 34.0).exp() } else { 0.0 }; hit(0.0) * 0.35 + hit(0.22) * 0.5 + hit(0.45) + hit(0.53) * 0.45 })),
        (Fx::Strum, make(2.2, &|t, _| [82.4f32, 123.5, 164.8, 207.7, 246.9, 329.6].iter().enumerate().map(|(k, f)| { let t = t - k as f32 * 0.022; if t < 0.0 { return 0.0 } (1..6).map(|h| tone(f * h as f32, t) * (-t * (1.5 + h as f32 * 1.4)).exp() / h as f32).sum::<f32>() }).sum::<f32>() * 0.11 * ((2.2 - t) * 3.0).min(1.0))),
        (Fx::Coin, make(0.5, &|t, _| if t < 0.08 { tone(988.0, t).signum() } else { tone(1319.0, t).signum() } * 0.14 * (-t * 5.0).exp())),
        (Fx::Wave, make(0.18, &|t, w| w * (t * 30.0).min(1.0) * (-t * 22.0).exp() * 0.2)),
        (Fx::Clap, make(0.16, &|t, w| w * (-(t % 0.012) * 180.0).exp() * (-t * 30.0).exp())),
    ]
    .into()
}

/// How far a sound may lag behind a hand: frames at a time.
pub const BUFFERS: [(&str, u32); 4] = [("TIGHT", 128), ("NORMAL", 256), ("SAFE", 512), ("SAFEST", 1024)];

/// Both ends of the way to the engine.
struct Line {
    tx: rtrb::Producer<Cmd>,
    trash: Option<rtrb::Consumer<Trash>>,
    waiting: VecDeque<Cmd>,
    /// Modules taken out, let go of only once nothing plays them.
    clears: Vec<Cmd>,
    /// No sound card (or a script is playing): the engine is turned by hand, a frame at a time.
    here: Option<(Box<Engine>, rtrb::Consumer<Cmd>)>,
}

#[derive(Resource)]
pub struct Sound {
    /// How much of the time there is for it the sound takes, in thousandths: a real card's only.
    effort: Arc<AtomicU32>,
    line: SyncCell<Line>,
    pub view: Arc<Mutex<View>>,
    pub patch: Patch,
    /// Which well of which machine each cassette is in.
    wells: HashMap<Id, (Id, u16)>,
    pub sr: f32,
    pub card: String,
    lost: Arc<AtomicBool>,
    stop: Option<std::sync::mpsc::Sender<()>>,
    replan: bool,
    /// The music people dance to: that of whatever has been playing first.
    pub now: Clock,
    rolling: HashSet<Id>,
    noises: HashMap<Fx, Arc<[f32]>>,
    pub level: [f32; 2],
    pub recording: Option<String>,
    /// Takes others start are kept here too.
    pub keep_takes: bool,
    /// What is followed now was done here, not by somebody else.
    pub by_me: bool,
    /// How hard the last noises shook a controller.
    pub felt: f32,
    taking: u8,
    vol: f32,
    /// What a script heard, for listening to later.
    pub kept: Option<Vec<f32>>,
    /// A script measures how fast the picture is; the sound, turned by hand, would only be in the way.
    pub paused: bool,
}

/// Where a machine is in its music.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    pub playing: bool,
    pub bpm: f32,
    /// Quarter notes since it began.
    pub beat: f64,
}

impl Sound {
    /// What time it is on every machine, by its own clock or the one it is plugged into.
    pub fn clocks(&self, studio: &Studio) -> HashMap<Id, Clock> {
        let Ok(view) = self.view.lock() else { return HashMap::new() };
        let timed = studio.things.iter().filter(|(_, t)| crate::studio::time_of(&t.key).has_tempo());
        timed.filter_map(|(id, _)| self.patch.slot(*id).and_then(|s| view.looks.get(s)).map(|l| (*id, Clock { playing: l.playing, bpm: l.bpm, beat: l.beat }))).collect()
    }

    pub fn open(frames: u32, by_hand: bool) -> Self {
        let lost = Arc::new(AtomicBool::new(false));
        let (tx, rx) = rtrb::RingBuffer::new(16_384);
        let mut rx = Some(rx);
        #[cfg(feature = "audio")]
        let effort = Arc::new(AtomicU32::new(0));
        #[cfg(feature = "audio")]
        if !by_hand && let Some((sr, card, trash, view, stop)) = card::open(frames, &mut rx, lost.clone(), effort.clone()) {
            let mut all = Self::with(tx, Some(trash), None, view, sr, card, lost, Some(stop));
            all.effort = effort;
            return all;
        }
        let _ = (frames, by_hand);
        let engine = Box::new(Engine::new(48_000.0));
        let view = engine.view.clone();
        // (A card that failed half way may have kept the other end; then nobody listens, and nothing breaks.)
        if by_hand {
            return Self::with(tx, None, rx.map(|rx| (engine, rx)), view, 48_000.0, "NO SOUND CARD".into(), lost, None);
        }
        let stop = rx.and_then(|rx| unheard(engine, rx));
        Self::with(tx, None, None, view, 48_000.0, "NO SOUND CARD".into(), lost, stop)
    }

    #[allow(clippy::too_many_arguments)]
    fn with(tx: rtrb::Producer<Cmd>, trash: Option<rtrb::Consumer<Trash>>, here: Option<(Box<Engine>, rtrb::Consumer<Cmd>)>, view: Arc<Mutex<View>>, sr: f32, card: String, lost: Arc<AtomicBool>, stop: Option<std::sync::mpsc::Sender<()>>) -> Self {
        Self { effort: default(), line: SyncCell::new(Line { tx, trash, waiting: default(), clears: vec![], here }), view, patch: Patch::new(sr), wells: HashMap::new(), sr, card, lost, stop, replan: false, now: default(), rolling: default(), noises: noises(sr), level: [0.0; 2], recording: None, keep_takes: true, by_me: true, felt: 0.0, taking: 0, vol: -1.0, kept: None, paused: false }
    }

    /// How much of the time there is for it the sound takes, 0 to 1 (more: it crackles). 0 without a card.
    pub fn effort(&self) -> f32 {
        self.effort.load(Ordering::Relaxed) as f32 / 1000.0
    }

    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    pub fn send(&mut self, cmd: Cmd) {
        self.line.get().waiting.push_back(cmd);
    }

    pub fn fx(&mut self, fx: Fx, at: Option<Vec3>, gain: f32) {
        // (A controller in the hands feels it too.)
        self.felt = self.felt.max(match fx { Fx::PlugIn => 0.55, Fx::PlugOut | Fx::Put | Fx::Gong => 0.4, Fx::Click | Fx::Lift | Fx::Clunk => 0.22, _ => 0.0 } * (gain * 2.0).min(1.0));
        if let Some(sound) = self.noises.get(&fx).cloned() {
            self.send(Cmd::Shot { sound, at: at.map(|v| v.to_array()), gain });
        }
    }

    pub fn volume(&mut self, v: f32) {
        // (Twice as loud to the ear is ten times the power.)
        if v != self.vol {
            self.vol = v;
            self.send(Cmd::Volume(v * v * 1.4));
        }
    }

    pub fn play_take(&mut self, take: Arc<[f32]>) {
        self.taking = 60;
        self.send(Cmd::Take(Some(take)));
    }
    pub fn hush(&mut self) {
        self.taking = 0;
        self.send(Cmd::Take(None));
    }
    pub fn shooting(&self) -> bool {
        self.taking > 0
    }

    /// Hands over what has gathered, frees what the engine is done with. Once a frame.
    pub fn pump(&mut self, dt: f32) {
        if std::mem::take(&mut self.replan) {
            let plan = self.patch.plan();
            self.send(plan);
        }
        let line = self.line.get();
        line.waiting.extend(line.clears.drain(..));
        while let Some(cmd) = line.waiting.pop_front() {
            if let Err(rtrb::PushError::Full(cmd)) = line.tx.push(cmd) {
                line.waiting.push_front(cmd);
                break;
            }
        }
        if let Some(trash) = &mut line.trash {
            while trash.pop().is_ok() {}
        }
        if let Some((engine, rx)) = line.here.as_mut().filter(|_| !self.paused) {
            while let Ok(cmd) = rx.pop() {
                engine.apply(cmd);
            }
            let mut out = vec![0.0; (dt.clamp(0.0, 0.1) * self.sr) as usize * 2];
            engine.render(&mut out, |_| {});
            if let Some(kept) = &mut self.kept {
                kept.extend(&out);
            }
        }
        if let Ok(view) = self.view.lock() {
            self.level = view.level;
// (It takes a moment before the engine knows.)
            self.taking = if view.taking { 2 } else { self.taking.saturating_sub(1) };
        }
    }

    /// Everything anew, as when a studio is opened.
    pub fn load(&mut self, studio: &Studio) {
        for id in self.patch.ids().collect::<Vec<_>>() {
            let clear = self.patch.remove(id);
                    self.line.get().clears.extend(clear);
        }
        self.patch.keep_cassettes(|_| false);
        self.wells.clear();
        for (id, t) in &studio.things {
            self.add(*id, t);
        }
        for id in studio.things.keys() {
            self.tape(*id, studio);
        }
        for (to, c) in &studio.cables {
            self.patch.plug(c.from, *to);
        }
        self.replan = true;
        self.room(studio);
        for id in studio.things.keys() {
            self.stand(*id, studio);
            self.score(*id, studio);
        }
        self.send(Cmd::Phones(None));
        self.rolling.clear();
        for id in studio.things.keys() {
            self.time(*id, studio);
            self.power(*id, studio);
        }
    }

    /// Starts, stops or paces a machine as the studio says.
    fn time(&mut self, id: Id, studio: &Studio) {
        let (Some(slot), Some(t)) = (self.patch.slot(id), studio.things.get(&id)) else { return };
        if !crate::studio::time_of(&t.key).has_tempo() {
            return;
        }
        // Another tempo goes on from where the music is; pressing play starts it over.
        let start = if t.playing { self.rolling.insert(id) } else { self.rolling.remove(&id); false };
        if start {
            self.score(id, studio);
        }
        self.send(Cmd::Time { slot, playing: t.playing, bpm: t.bpm, beat: start.then_some(0.0) });
    }

    /// Whether it has power, for it and all that is in it.
    fn power(&mut self, id: Id, studio: &Studio) {
        for id in [id].into_iter().chain(studio.inside(id)) {
            if let Some(slot) = self.patch.slot(id) {
                self.send(Cmd::Power { slot, on: studio.powered(id) });
            }
        }
    }

    fn add(&mut self, id: Id, t: &Thing) {
        if let Some(m) = find(&t.key).and_then(|i| i.module())
            && let Some(cmd) = self.patch.add(id, m, &t.params)
        {
            self.send(cmd);
        }
    }

    /// Puts a cassette where the studio says it is: in a machine, or out of it.
    fn tape(&mut self, id: Id, studio: &Studio) {
        let t = studio.things.get(&id).filter(|t| t.key == "tape");
        if t.is_some() {
            self.patch.cassette(id);
        }
        let now = t.and_then(|t| if let Place::Rack { rack, x, .. } = t.place { Some((rack, x)) } else { None });
        let was = self.wells.get(&id).copied();
        if now == was {
            return;
        }
        let out = was.and_then(|(machine, well)| self.patch.insert(machine, well as usize, None));
        let into = now.and_then(|(machine, well)| self.patch.insert(machine, well as usize, Some(id)));
        out.into_iter().chain(into).for_each(|cmd| self.send(cmd));
        match now {
            Some(at) => drop(self.wells.insert(id, at)),
            None => drop(self.wells.remove(&id)),
        }
    }

    /// Gives a computer its song to play. The knobs a song moves are known by name; which they are
    /// depends on what is plugged in.
    fn score(&mut self, id: Id, studio: &Studio) {
        let Some((song, _)) = studio.things.get(&id).and_then(|t| t.shared.as_ref()?.song()) else { return };
        let Some(slot) = self.patch.slot(id) else { return };
        let mut song = song.clone();
        let knobs: Vec<_> = (0..TRACKS).map(|t| crate::computer::knobs(studio, id, t)).collect();
        for p in &mut song.patterns {
            for (t, part) in p.parts.iter_mut().enumerate().take(TRACKS) {
                for l in &mut part.lanes {
                    l.at = if l.knob == crate::computer::MOVE { VOLTS } else { knobs[t].iter().find(|k| k.1 == l.knob).map_or(NOWHERE, |k| k.0) };
                }
            }
        }
        self.send(Cmd::Score { slot, song: Arc::new(song) });
    }

    fn room(&mut self, studio: &Studio) {
        self.send(Cmd::Room(oz_rack::space::Room { size: studio.room.size, soft: studio.softness() }));
        self.send(Cmd::Outside(outside(&studio.room)));
    }

    /// Where a thing's sound comes from.
    fn stand(&mut self, id: Id, studio: &Studio) {
        let (Some(slot), Some(t)) = (self.patch.slot(id), studio.things.get(&id)) else { return };
        let (Place::Room { at, yaw }, Some(item)) = (t.place, find(&t.key)) else { return };
        let speaker = item.module().is_some_and(|m| matches!(modules::all()[m].group, Group::Speaker | Group::Amp));
        let face = if speaker { [yaw.sin(), 0.0, yaw.cos()] } else { [0.0; 3] };
        let up = if item.key == "chimes" { -0.4 } else if item.size[1] > 1.4 { item.size[1] * 0.4 } else { item.size[1] * 0.65 };
        self.send(Cmd::Stand { slot, stand: Stand { at: [at[0] + face[0] * 0.1, at[1] + up, at[2] + face[2] * 0.1], face, hidden: 0.0 } });
    }

    /// Follows a change the studio has already made.
    pub fn follow(&mut self, op: &Op, studio: &Studio) {
        match op {
            Op::Add { id, thing } => {
                self.add(*id, thing);
                self.tape(*id, studio);
                self.replan = true;
                self.stand(*id, studio);
                self.score(*id, studio);
                self.time(*id, studio);
                self.power(*id, studio);
                self.room(studio);
            }
            Op::At { id, say: Say::Song(_) } => self.score(*id, studio),
            Op::Remove { .. } => {
                self.rolling.retain(|id| studio.things.contains_key(id));
                for id in self.wells.keys().filter(|id| !studio.things.contains_key(id)).copied().collect::<Vec<_>>() {
                    self.tape(id, studio);
                }
                for id in self.patch.ids().filter(|id| !studio.things.contains_key(id)).collect::<Vec<_>>() {
                    let clear = self.patch.remove(id);
                    self.line.get().clears.extend(clear);
                }
                self.replan = true;
                self.room(studio);
            }
            Op::Move { id, .. } | Op::Rest { id, .. } => {
                self.tape(*id, studio);
                self.stand(*id, studio);
                self.power(*id, studio);
            }
            Op::Param { id, index, value } => {
                if let Some(slot) = self.patch.slot(*id) {
                    self.send(Cmd::Param { slot, index: *index as usize, value: *value });
                }
                if self.patch.def(*id).is_some_and(|d| d.key == "master") && *index == 0 && (self.keep_takes || *value < 0.5 || self.by_me) {
                    self.record(*id, *value > 0.5, &studio.name);
                }
            }
            Op::Note { id, note, on, vel } => {
                if let Some(slot) = self.patch.slot(*id) {
                    self.send(Cmd::Note { slot, note: Note { note: *note, on: *on, vel: *vel } });
                }
            }
            Op::Fly { .. } => {}
            Op::Near { id, near } => {
                if let Some(slot) = self.patch.slot(*id) {
                    self.send(Cmd::Near { slot, near: *near });
                }
            }
            Op::Plug { from, to, .. } => {
                self.patch.plug(*from, *to);
                self.replan = true;
                self.score(from.0, studio);
            }
            Op::Unplug { to } => {
                self.patch.unplug(*to);
                self.replan = true;
            }
            Op::Room(_) => {
                self.room(studio);
                for id in studio.things.keys() {
                    self.stand(*id, studio);
                }
            }
            Op::Run { id, .. } => {
                self.time(*id, studio);
                self.power(*id, studio);
            }
            // (Handed over in one go, so all of them begin together.)
            Op::Play { playing, .. } => {
                if *playing { self.rolling.clear() }
                studio.things.keys().for_each(|id| self.time(*id, studio));
            }
            Op::Pace(_) => studio.things.keys().for_each(|id| self.time(*id, studio)),
            Op::Switch { id, .. } => {
                self.time(*id, studio);
                self.power(*id, studio);
            }
            Op::Paint { .. } | Op::Name(_) | Op::Write { .. } | Op::At { .. } => {}
        }
    }

    pub fn ears(&mut self, at: Vec3, turn: Quat) {
        self.send(Cmd::Ears(Ears { at: at.to_array(), right: (turn * Vec3::X).to_array(), ahead: (turn * Vec3::NEG_Z).to_array() }));
    }

    pub fn wear(&mut self, station: Option<Id>) {
        let slot = station.and_then(|id| self.patch.slot(id));
        self.send(Cmd::Phones(slot));
    }

    pub fn reel(&self, id: Id) -> Option<Arc<Reel>> {
        self.patch.reel(id).cloned()
    }

    /// A take on this computer, for as long as the button is on.
    fn record(&mut self, id: Id, on: bool, studio: &str) {
        let Some(slot) = self.patch.slot(id) else { return };
        if !on {
            self.recording = None;
            self.send(Cmd::Tap { slot, tap: None });
            return;
        }
        let Some((path, tap)) = crate::save::take(studio, self.sr as u32) else { return };
        self.recording = Some(path);
        self.send(Cmd::Tap { slot, tap: Some(tap) });
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        if let Some(stop) = &self.stop {
            let _ = stop.send(());
        }
    }
}

/// How many processors may help with the sound of a big patch: some, and never all, for the picture
/// is made at the same time.
fn hands() -> usize {
    let all = std::thread::available_parallelism().map_or(1, |n| n.get());
    (all - all / 4).saturating_sub(1).min(7)
}

/// Runs the engine where there is no sound card, on a thread of its own so that nobody waits for
/// it: the lamps go on blinking and the tapes turning.
fn unheard(mut engine: Box<Engine>, mut rx: rtrb::Consumer<Cmd>) -> Option<std::sync::mpsc::Sender<()>> {
    const PART: std::time::Duration = std::time::Duration::from_millis(10);
    let (tx, stop) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("silence".into()).spawn(move || {
        no_dust();
        let mut out = vec![0.0; 960];
        let mut next = std::time::Instant::now();
        while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = stop.recv_timeout(next.saturating_duration_since(std::time::Instant::now())) {
            while let Ok(cmd) = rx.pop() {
                drop(engine.apply(cmd));
            }
            engine.render(&mut out, drop);
            // (After a hiccup it goes on from now, and does not hurry to catch up.)
            next = (next + PART).max(std::time::Instant::now());
        }
    }).ok()?;
    Some(tx)
}

/// Rain, wind, waves, night, city, hum.
fn outside(room: &Room) -> [f32; 6] {
    let open = room.windows.iter().map(|w| *w as f32).sum::<f32>().min(5.0) * 0.12 + if room.windows == [0; 4] { 0.0 } else { 0.2 };
    let all = match room.outside {
        0 => [0.0, 0.1, 0.0, 0.0, 0.8, 0.2],
        1 => [1.0, 0.15, 0.0, 0.0, 0.5, 0.1],
        2 => [0.0, 0.5, 0.0, 0.9, 0.0, 0.0],
        3 => [0.0, 0.25, 1.0, 0.1, 0.0, 0.0],
        4 => [0.0, 0.8, 0.0, 0.0, 0.0, 0.0],
        5 => [0.0, 0.0, 0.0, 0.0, 0.0, 0.8],
        6 => [0.0, 0.6, 0.0, 0.3, 0.0, 0.0],
        7 => [0.0, 0.0, 0.25, 0.0, 0.0, 0.6],
        _ => [0.0, 0.35, 0.0, 0.5, 0.0, 0.0],
    };
    all.map(|v: f32| v * open)
}

/// How wide a panel on a desk is, in metres (for whoever places it).
pub fn deck_width(cells: f32) -> f32 {
    cells * DECK_CELL
}

const _: () = assert!(SLOTS >= crate::studio::MOST_THINGS);

#[cfg(feature = "audio")]
mod card {
    use super::*;
    use cpal::{
        BufferSize, SampleFormat, SizedSample, StreamConfig, SupportedBufferSize,
        traits::{DeviceTrait, HostTrait, StreamTrait},
    };
    use std::{sync::mpsc, time::Duration};

    type Opened = (f32, String, rtrb::Consumer<Trash>, Arc<Mutex<View>>, mpsc::Sender<()>);

    pub fn open(frames: u32, rx: &mut Option<rtrb::Consumer<Cmd>>, lost: Arc<AtomicBool>, effort: Arc<AtomicU32>) -> Option<Opened> {
        // The stream cannot move between threads, so one thread makes it and keeps it.
        let (told, tell) = (mpsc::channel(), mpsc::channel::<()>());
        let device = cpal::default_host().default_output_device()?;
        // 48 kHz everywhere if it can be: then a friend's tape fits as it is.
        let usual = device.default_output_config().ok()?;
        let rate = 48_000;
        let supported = device
            .supported_output_configs()
            .ok()
            .and_then(|mut all| all.find(|c| c.channels() == usual.channels() && c.sample_format() == usual.sample_format() && (c.min_sample_rate()..=c.max_sample_rate()).contains(&rate)))
            .map_or(usual, |c| c.with_sample_rate(rate));
        let rx = rx.take()?;
        let name = device.description().map(|d| d.name().to_uppercase()).unwrap_or_default();
        let tx = told.0;
        let stop = tell.1;
        std::thread::Builder::new()
            .name("sound".into())
            .spawn(move || {
                let mut config: StreamConfig = supported.config();
                if let SupportedBufferSize::Range { min, max } = supported.buffer_size() {
                    config.buffer_size = BufferSize::Fixed(frames.clamp(*min, *max));
                }
                let sr = config.sample_rate as f32;
                let mut engine = Engine::new(sr);
                engine.hire(super::hands(), no_dust);
                let view = engine.view.clone();
                let (trash_tx, trash_rx) = rtrb::RingBuffer::new(8192);
                let stream = match supported.sample_format() {
                    SampleFormat::I16 => run::<i16>(&device, &config, engine, rx, trash_tx, lost, effort),
                    SampleFormat::I32 => run::<i32>(&device, &config, engine, rx, trash_tx, lost, effort),
                    SampleFormat::U16 => run::<u16>(&device, &config, engine, rx, trash_tx, lost, effort),
                    _ => run::<f32>(&device, &config, engine, rx, trash_tx, lost, effort),
                };
                let Some(stream) = stream.filter(|s| s.play().is_ok()) else { return };
                let _ = tx.send((sr, trash_rx, view));
                let _ = stop.recv();
                drop(stream);
            })
            .ok()?;
        let (sr, trash, view) = told.1.recv_timeout(Duration::from_secs(4)).ok()?;
        Some((sr, name, trash, view, tell.0))
    }

    fn run<T: SizedSample + cpal::FromSample<f32>>(device: &cpal::Device, config: &StreamConfig, mut engine: Engine, mut rx: rtrb::Consumer<Cmd>, mut trash: rtrb::Producer<Trash>, lost: Arc<AtomicBool>, effort: Arc<AtomicU32>) -> Option<cpal::Stream> {
        let channels = config.channels as usize;
        let mut buf = vec![0.0f32; 16_384];
        let mut ready = false;
        let (rate, mut took) = (config.sample_rate as f32, 0.0f32);
        device
            .build_output_stream(
                config,
                move |out: &mut [T], _| {
                    let (start, long) = (std::time::Instant::now(), (out.len() / channels).max(1) as f32 / rate);
                    if !ready {
                        no_dust();
                        ready = true;
                    }
                    while let Ok(cmd) = rx.pop() {
                        if let Some(t) = engine.apply(cmd) {
                            let _ = trash.push(t);
                        }
                    }
                    for out in out.chunks_mut(channels * (buf.len() / 2)) {
                        let n = out.len() / channels;
                        let part = &mut buf[..n * 2];
                        engine.render(part, |t| { let _ = trash.push(t); });
                        for (frame, v) in out.chunks_mut(channels).zip(part.chunks(2)) {
                            for (c, o) in frame.iter_mut().enumerate() {
                                *o = T::from_sample(match (channels, c) { (1, _) => (v[0] + v[1]) * 0.5, (_, 0) => v[0], (_, 1) => v[1], _ => 0.0 });
                            }
                        }
                    }
                    // (Up at once, down slowly: what crackles is the worst of them.)
                    let now = start.elapsed().as_secs_f32() / long;
                    took += (now - took) * if now > took { 0.3 } else { 0.01 };
                    effort.store((took * 1000.0) as u32, Ordering::Relaxed);
                },
                move |_| lost.store(true, Ordering::Relaxed),
                None,
            )
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many modules can play at once (`cargo test -r how_many -- --ignored --nocapture`).
    #[test]
    #[ignore = "a measurement"]
    fn how_many_modules_there_can_be() {
        no_dust();
        for (voices, crew) in [(8u32, 0usize), (8, 2), (40, 0), (40, 2), (120, 0), (120, 2)] {
            let mut engine = Engine::new(48_000.0);
            engine.hire(crew, no_dust);
            let mut patch = oz_rack::Patch::new(48_000.0);
            let mut many = 0;
            for v in 0..voices {
                for (n, key) in ["lfo", "vco", "swarm", "ladder", "ad2", "chorus", "tapeecho", "monitor"].iter().enumerate() {
                    let def = oz_rack::modules::find(key).unwrap();
                    engine.apply(patch.add(v * 10 + n as u32, def, &[]).unwrap());
                    many += 1;
                }
                for (from, to) in [(0, 1), (1, 3), (3, 5), (5, 6), (6, 7), (0, 2)] {
                    assert!(patch.plug((v * 10 + from, 0), (v * 10 + to, 0)));
                }
            }
            engine.apply(patch.plan());
            engine.apply(Cmd::Play { playing: true, bpm: 120.0, beat: Some(0.0) });
            let mut out = vec![0.0; 1024];
            let start = std::time::Instant::now();
            for _ in 0..200 {
                engine.render(&mut out, |_| {});
            }
            println!("SOUND {many} modules, {crew} to help: {:.1}% of the time there is", start.elapsed().as_secs_f64() / (200.0 * 512.0 / 48_000.0) * 100.0);
        }
    }

    /// How much of one processor each first studio's sound takes (`cargo test -r how_hard -- --ignored --nocapture`).
    #[test]
    #[ignore = "a measurement"]
    fn how_hard_the_sound_works() {
        no_dust();
        for (name, make) in crate::starts::ALL {
            let studio = make();
            let mut sound = Sound::open(256, true);
            sound.load(&studio);
            sound.send(Cmd::Play { playing: true, bpm: studio.bpm, beat: Some(0.0) });
            for _ in 0..480 {
                sound.pump(1.0 / 60.0);
            }
            #[cfg(feature = "profile")]
            if let Some((engine, _)) = &mut sound.line.get().here {
                engine.took.fill(0);
            }
            let start = std::time::Instant::now();
            for _ in 0..600 {
                sound.pump(1.0 / 60.0);
            }
            println!("SOUND {name}: {:.1}% of one processor", start.elapsed().as_secs_f64() * 10.0);
            #[cfg(feature = "profile")]
            {
                let Some((engine, _)) = &sound.line.get().here else { return };
                let mut all: std::collections::BTreeMap<&str, (u32, u64)> = Default::default();
                for id in sound.patch.ids() {
                    if let (Some(d), Some(slot)) = (sound.patch.def(id), sound.patch.slot(id)) {
                        let e = all.entry(d.key).or_default();
                        *e = (e.0 + 1, e.1 + engine.took[slot]);
                    }
                }
                if let Ok(v) = sound.view.lock() {
                    let loud: Vec<_> = sound.patch.ids().filter_map(|id| { let slot = sound.patch.slot(id)?; let peak = v.looks[slot].outs.iter().fold(0.0f32, |a, b| a.max(*b)); (peak > 1e-5).then(|| format!("{} {peak:.5}", sound.patch.def(id).map_or("", |d| d.key))) }).collect();
                    println!("  awake: {}", loud.join(", "));
                }
                let mut all: Vec<_> = all.into_iter().collect();
                all.sort_by_key(|e| std::cmp::Reverse(e.1.1));
                println!("  modules {:.1}% (voices {:.1}%, the rest of the room {:.1}%): {}", all.iter().map(|e| e.1.1).sum::<u64>() as f64 / 1e8, engine.took[SLOTS] as f64 / 1e8, engine.took[SLOTS + 1] as f64 / 1e8, all.iter().take(26).map(|(k, (n, t))| format!("{k} x{n} {:.2}", *t as f64 / 1e8)).collect::<Vec<_>>().join(", "));
            }
        }
    }
}
