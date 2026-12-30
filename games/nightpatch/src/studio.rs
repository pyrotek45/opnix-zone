//! The studio as plain data: a room, what stands in it, and the cables between. Every change is
//! an [`Op`]: the same list of ops makes the same studio on every machine.

use crate::shared::{Say, Shared};
use crate::things::{COLORS, GLOWS, On, What, find};
use bevy::math::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The top bits say who made it, so two people never make the same one.
pub type Id = u32;
pub const MOST_THINGS: usize = 900;
pub const MOST_CABLES: usize = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Place {
    /// Standing (or hanging) in the room.
    Room { at: [f32; 3], yaw: f32 },
    /// In a rack: which row (or unit) from the top, and how many half cells from the left.
    /// A cassette in a machine: `rack` is the machine, `x` which well.
    Rack { rack: Id, row: u8, x: u16 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    pub key: String,
    pub place: Place,
    pub color: u8,
    /// Lamps shine, tricks play, machines have power.
    pub on: bool,
    /// Whether it plays, and how fast: every machine has a play button of its own. Nought for what has no tempo.
    #[serde(default)]
    pub playing: bool,
    #[serde(default)]
    pub bpm: f32,
    /// In the order the module lists them.
    pub params: Vec<f32>,
    /// Which way it lies, when it does not stand upright: things get dropped.
    #[serde(default)]
    pub lean: Option<[f32; 4]>,
    /// What is written on it.
    #[serde(default)]
    pub words: String,
    /// The song on a computer, the game on a table, and who sits there.
    #[serde(default)]
    pub shared: Option<Box<Shared>>,
}

/// Beats a minute.
pub const SLOWEST: f32 = 20.0;
pub const FASTEST: f32 = 300.0;
/// How long a line of machines clocked by one another is followed.
const MOST_LEADERS: usize = 32;

/// What time is to a thing: whether it has a tempo and a play button.
pub fn time_of(key: &str) -> oz_rack::time::Time {
    find(key).and_then(|i| i.module()).map_or_else(Default::default, |m| oz_rack::modules::all()[m].time)
}

/// The most letters a board holds.
pub const MOST_WORDS: usize = 320;

impl Thing {
    /// A beat to begin with, for a drum machine somebody has just taken: silence behind a play button
    /// looks broken. (Not in [`Thing::new`]: what is saved counts from there.)
    pub fn with_a_beat(mut self) -> Self {
        const BEAT: [(&str, &[usize]); 4] = [("KICK", &[1, 7, 11]), ("SNARE", &[5, 13]), ("HAT", &[1, 3, 5, 7, 9, 11, 13]), ("OPEN", &[15])];
        if let Some(m) = find(&self.key).filter(|_| time_of(&self.key).runs()).and_then(|i| i.module()) {
            let names = &crate::reach::counts()[m].params;
            for (line, steps) in BEAT {
                for step in steps {
                    let name = format!("{line} {step}");
                    if let Some(n) = names.iter().position(|p| p.name == name && p.max == 1.0) { self.params[n] = 1.0 }
                }
            }
        }
        self
    }

    /// Whether it has steps to light, and none of them is.
    pub fn is_blank(&self) -> bool {
        let Some(m) = find(&self.key).and_then(|i| i.module()) else { return false };
        let steps: Vec<usize> = oz_rack::face::face(&oz_rack::modules::all()[m]).places.iter().filter(|p| matches!(p.ctl, oz_rack::Ctl::Steps { .. })).filter_map(|p| if let oz_rack::face::Spot::Param(n) = p.spot { Some(n) } else { None }).collect();
        steps.len() > 16 && steps.iter().all(|n| self.params.get(*n).is_none_or(|v| *v < 0.5))
    }

    /// Starts or stops it. A song starts from the top.
    fn run(&mut self, playing: bool) {
        if playing && !self.playing && let Some(crate::shared::What::Song(song, _)) = self.shared.as_mut().map(|s| &mut s.what) {
            song.rewind();
        }
        self.playing = playing;
    }

    /// As it comes from the shop.
    pub fn new(key: &str, place: Place) -> Self {
        let item = find(key);
        let params = item.and_then(|i| i.module()).map(|m| crate::reach::counts()[m].params.iter().map(|p| p.def).collect()).unwrap_or_default();
        Self { key: key.into(), place, color: item.map_or(0, |i| i.color), on: true, playing: false, bpm: 0.0, params, lean: None, words: String::new(), shared: crate::shared::new(key) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cable {
    pub from: (Id, u8),
    pub color: u8,
}

pub const WALLS: [&str; 7] = ["PLASTER", "BRICK", "WOOD SLATS", "CONCRETE", "PANELS", "STARS", "TILES"];
pub const FLOORS: [&str; 6] = ["OAK BOARDS", "DARK BOARDS", "CONCRETE", "CARPET", "CHECKERS", "PARQUET"];
pub const WINDOWS: [&str; 4] = ["NONE", "WINDOW", "WIDE", "ALL GLASS"];
pub const OUTSIDE: [&str; 9] = ["NIGHT CITY", "RAINY CITY", "FOREST", "BEACH", "SNOW", "SPACE", "DESERT", "DEEP SEA", "MEADOW"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    /// Width (x), height, depth (z).
    pub size: [f32; 3],
    pub wall: u8,
    pub wall_color: u8,
    pub floor: u8,
    /// North (-z), east (+x), south, west.
    pub windows: [u8; 4],
    pub outside: u8,
    /// Ceiling light.
    pub light: f32,
    /// Colour of the strip round the ceiling, and how bright.
    pub strip: u8,
    pub strip_light: f32,
    /// How bright letters and lamps on panels are.
    pub panel_light: f32,
}

impl Default for Room {
    fn default() -> Self {
        Self { size: [9.0, 3.2, 7.5], wall: 0, wall_color: 7, floor: 0, windows: [2, 0, 0, 0], outside: 0, light: 0.35, strip: 11, strip_light: 0.6, panel_light: 0.6 }
    }
}

impl Room {
    pub const LEAST: [f32; 3] = [4.0, 2.6, 4.0];
    pub const MOST: [f32; 3] = [20.0, 6.0, 20.0];
    pub fn fixed(mut self) -> Self {
        for n in 0..3 {
            self.size[n] = if self.size[n].is_finite() { self.size[n].clamp(Self::LEAST[n], Self::MOST[n]) } else { Self::LEAST[n] };
        }
        self.wall %= WALLS.len() as u8;
        self.wall_color %= COLORS.len() as u8;
        self.floor %= FLOORS.len() as u8;
        self.windows = self.windows.map(|w| w % WINDOWS.len() as u8);
        self.outside %= OUTSIDE.len() as u8;
        self.strip %= GLOWS.len() as u8;
        for v in [&mut self.light, &mut self.strip_light, &mut self.panel_light] {
            *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op {
    Add { id: Id, thing: Thing },
    Remove { id: Id },
    Move { id: Id, place: Place },
    /// Where something that was let go of ended up, whichever way round.
    Rest { id: Id, at: [f32; 3], turn: [f32; 4] },
    /// On its way there, or in somebody's hand: only to be seen.
    Fly { id: Id, who: u8, at: [f32; 3], turn: [f32; 4], speed: [f32; 3], spin: [f32; 3], held: bool },
    Paint { id: Id, color: u8 },
    Switch { id: Id, on: bool },
    Param { id: Id, index: u16, value: f32 },
    /// Words on a board, a music stand, or the best score on a cabinet.
    Write { id: Id, words: String },
    Note { id: Id, note: u8, on: bool, vel: f32 },
    /// A hand near an instrument that is played without touching it: metres away, and how high.
    Near { id: Id, near: [f32; 2] },
    Plug { from: (Id, u8), to: (Id, u8), color: u8 },
    Unplug { to: (Id, u8) },
    Room(Room),
    /// One machine starts or stops, or plays at another tempo.
    Run { id: Id, playing: bool, bpm: f32 },
    /// Every machine in the room at once: all from the top, or all of them stop.
    Play { playing: bool },
    /// One tempo for all of them, and for what is put here later.
    Pace(f32),
    Name(String),
    /// Something said at a thing people sit down at.
    At { id: Id, say: Say },
}

impl Op {
    /// Heard and gone: nothing to save, nothing to undo.
    pub fn fleeting(&self) -> bool {
        matches!(self, Op::Note { .. } | Op::Fly { .. } | Op::Near { .. } | Op::At { say: Say::View(_) | Say::Sit(_) | Say::Leave(_) | Say::Pass | Say::Play { .. } | Say::Frame(_) | Say::Hands { .. }, .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Studio {
    pub name: String,
    pub room: Room,
    pub things: BTreeMap<Id, Thing>,
    /// By the jack they end in: an input takes one cable, an output any number.
    pub cables: BTreeMap<(Id, u8), Cable>,
    /// How fast what is put here is to begin with.
    pub bpm: f32,
}

impl Default for Studio {
    fn default() -> Self {
        Self { name: "NEW STUDIO".into(), room: Room::default(), things: BTreeMap::new(), cables: BTreeMap::new(), bpm: 110.0 }
    }
}

fn good(v: &[f32]) -> bool {
    v.iter().all(|x| x.is_finite() && x.abs() < 1000.0)
}

/// What puts something back the way it is now.
fn back(id: Id, t: &Thing) -> Op {
    match (t.place, t.lean) {
        (Place::Room { at, .. }, Some(turn)) => Op::Rest { id, at, turn },
        (place, _) => Op::Move { id, place },
    }
}

fn tidy_words(words: &str) -> String {
    words.chars().filter(|c| *c == '\n' || !c.is_control()).take(MOST_WORDS).collect()
}

impl Studio {
    /// Whether a module this wide has room there (`but`: not counting this one).
    pub fn fits(&self, key: &str, rack: Id, row: u8, x: u16, but: Option<Id>) -> bool {
        let Some(holder) = self.things.get(&rack).and_then(|t| find(&t.key)) else { return false };
        let taken = |hit: &dyn Fn(u8, u16, &str) -> bool| self.things.iter().any(|(id, t)| matches!(t.place, Place::Rack { rack: r, row, x } if r == rack && Some(*id) != but && hit(row, x, &t.key)));
        if key == "tape" {
            return row == 0 && (x as usize) < wells(holder) && !taken(&|_, other, _| other == x);
        }
        if let What::Bay { units, .. } = holder.what {
            let Some(high) = units_of(key) else { return false };
            return x == 0 && row as u16 + high as u16 <= units as u16 && !taken(&|other, _, k| units_of(k).is_some_and(|o| row < other + o && other < row + high));
        }
        let What::Rack { rows, cells, .. } = holder.what else { return false };
        let Some(wide) = halves(key) else { return false };
        row < rows
            && x + wide <= cells * 2
            && !self.things.iter().any(|(id, t)| match t.place {
                Place::Rack { rack: r, row: w, x: other } if r == rack && w == row && Some(*id) != but => halves(&t.key).is_some_and(|o| x < other + o && other < x + wide),
                _ => false,
            })
    }

    /// The first place in a rack a module goes, nearest to `x` of `row` first.
    pub fn slot(&self, key: &str, rack: Id, row: u8, x: u16, but: Option<Id>) -> Option<Place> {
        let holder = self.things.get(&rack).and_then(|t| find(&t.key))?;
        let near = |most: u16, from: u16| (0..=most).flat_map(move |d| [from.checked_sub(d), from.checked_add(d)]).flatten();
        if key == "tape" {
            return near(wells(holder) as u16, x).find(|x| self.fits(key, rack, 0, *x, but)).map(|x| Place::Rack { rack, row: 0, x });
        }
        let most = match holder.what {
            What::Bay { units, .. } => return near(units as u16, row as u16).find(|r| self.fits(key, rack, *r as u8, 0, but)).map(|r| Place::Rack { rack, row: r as u8, x: 0 }),
            What::Rack { cells, .. } => cells * 2,
            _ => return None,
        };
        near(most, x).find(|x| self.fits(key, rack, row, *x, but)).map(|x| Place::Rack { rack, row, x })
    }

    fn placeable(&self, key: &str, place: &Place, but: Option<Id>) -> bool {
        let Some(item) = find(key) else { return false };
        match (item.what, place) {
            (What::Module(_) | What::Unit(_), Place::Rack { rack, row, x }) => self.fits(key, *rack, *row, *x, but),
            (_, Place::Rack { rack, row, x }) if key == "tape" => self.fits(key, *rack, *row, *x, but),
            (What::Module(_) | What::Unit(_), _) | (_, Place::Rack { .. }) => false,
            (_, Place::Room { at, yaw }) => {
                let [w, h, d] = self.room.size;
                good(at) && good(&[*yaw]) && at[0].abs() <= w * 0.5 + 0.1 && at[2].abs() <= d * 0.5 + 0.1 && at[1] >= -0.01 && at[1] <= h + 0.01
            }
        }
    }

    /// The most jacks out and in.
    fn jacks(&self, id: Id) -> (usize, usize) {
        self.things.get(&id).and_then(|t| find(&t.key)?.module()).map_or((0, 0), |m| {
            let c = &crate::reach::counts()[m];
            (c.outs.len(), c.ins.len())
        })
    }

    /// Does it, or says no and changes nothing.
    pub fn apply(&mut self, op: &Op) -> bool {
        match op {
            Op::Add { id, thing } => {
                if self.things.contains_key(id) || self.things.len() >= MOST_THINGS || thing.key == "tape" && self.things.values().filter(|t| t.key == "tape").count() >= MOST_TAPES || !self.placeable(&thing.key, &thing.place, None) || !thing.params.iter().all(|v| v.is_finite()) {
                    return false;
                }
                let mut thing = thing.clone();
                // Whatever settings came along, there are as many as the module has, all in range.
                if let Some(m) = find(&thing.key).and_then(|i| i.module()) {
                    let params = &crate::reach::counts()[m].params;
                    thing.params = params.iter().enumerate().map(|(n, p)| if p.held { 0.0 } else { thing.params.get(n).copied().unwrap_or(p.def).clamp(p.min, p.max) }).collect();
                } else {
                    thing.params.clear();
                }
                thing.color %= COLORS.len() as u8;
                thing.words = tidy_words(&thing.words);
                thing.lean = thing.lean.map(Quat::from_array).filter(|q| q.is_finite() && (0.5..2.0).contains(&q.length())).map(|q| q.normalize().to_array());
                thing.shared = match thing.shared.take() { Some(s) => s.fixed(&thing.key).map(Box::new), None => crate::shared::new(&thing.key) };
                thing.shared.iter_mut().for_each(|s| s.queue.clear());
                let time = time_of(&thing.key);
                thing.bpm = if !time.has_tempo() { 0.0 } else if thing.bpm.is_finite() && thing.bpm > 0.0 { thing.bpm.clamp(SLOWEST, FASTEST) } else { self.bpm };
                thing.playing &= time.runs();
                self.things.insert(*id, thing);
                true
            }
            Op::Remove { id } => {
                if self.things.remove(id).is_none() {
                    return false;
                }
                let inside: Vec<Id> = self.inside(*id);
                self.things.retain(|i, _| !inside.contains(i));
                self.cables.retain(|to, c| ![to.0, c.from.0].iter().any(|i| i == id || inside.contains(i)));
                true
            }
            Op::Move { id, place } => {
                let Some(key) = self.things.get(id).map(|t| t.key.clone()) else { return false };
                let ok = self.placeable(&key, place, Some(*id));
                if ok && let Some(t) = self.things.get_mut(id) {
                    (t.place, t.lean) = (*place, None);
                }
                ok
            }
            Op::Rest { id, at, turn } => {
                let Some(key) = self.things.get(id).map(|t| t.key.clone()) else { return false };
                let turn = Quat::from_array(*turn);
                if !turn.is_finite() || !(0.5..2.0).contains(&turn.length()) || find(&key).is_none_or(|i| i.on != On::Floor) {
                    return false;
                }
                let turn = turn.normalize();
                let place = Place::Room { at: *at, yaw: turn.to_euler(EulerRot::YXZ).0 };
                let ok = self.placeable(&key, &place, Some(*id));
                if ok && let Some(t) = self.things.get_mut(id) {
                    (t.place, t.lean) = (place, ((turn * Vec3::Y).y < 0.9999).then_some(turn.to_array()));
                }
                ok
            }
            Op::Fly { id, at, turn, speed, spin, .. } => good(at) && good(turn) && good(speed) && good(spin) && turn.iter().map(|t| t * t).sum::<f32>() > 0.2 && self.things.contains_key(id),
            Op::Paint { id, color } => self.things.get_mut(id).map(|t| t.color = color % COLORS.len() as u8).is_some(),
            Op::Switch { id, on } => {
                // (What has no power has stopped, and does not go on by itself when it is back.)
                self.things.get_mut(id).map(|t| (t.on, t.playing) = (*on, t.playing && *on)).is_some()
            }
            Op::Write { id, words } => self.things.get_mut(id).map(|t| t.words = tidy_words(words)).is_some(),
            Op::Param { id, index, value } => {
                let Some(t) = self.things.get_mut(id) else { return false };
                let Some(m) = find(&t.key).and_then(|i| i.module()) else { return false };
                let c = &crate::reach::counts()[m];
                let (Some(p), true) = (c.params.get(*index as usize), value.is_finite()) else { return false };
                t.params[*index as usize] = value.clamp(p.min, p.max);
                true
            }
            Op::Note { id, vel, .. } => vel.is_finite() && self.things.get(id).is_some_and(|t| find(&t.key).is_some_and(|i| i.module().is_some())),
            Op::Near { id, near } => good(near) && self.things.contains_key(id),
            Op::Plug { from, to, color } => {
                let ok = (from.1 as usize) < self.jacks(from.0).0 && (to.1 as usize) < self.jacks(to.0).1 && (self.cables.len() < MOST_CABLES || self.cables.contains_key(to));
                if ok {
                    self.cables.insert(*to, Cable { from: *from, color: *color });
                }
                ok
            }
            Op::Unplug { to } => self.cables.remove(to).is_some(),
            Op::Room(room) => {
                self.room = room.clone().fixed();
                let [w, h, d] = self.room.size;
                // A smaller room pushes things in with its walls.
                for t in self.things.values_mut() {
                    let Some(item) = find(&t.key) else { continue };
                    if let Place::Room { at, .. } = &mut t.place {
                        at[0] = at[0].clamp(-w * 0.5, w * 0.5);
                        at[2] = at[2].clamp(-d * 0.5, d * 0.5);
                        at[1] = if item.on == On::Ceiling { h } else { at[1].min(h - 0.3) };
                    }
                }
                true
            }
            Op::Play { playing } => {
                for t in self.things.values_mut().filter(|t| t.on && time_of(&t.key).runs()) {
                    if *playing { t.playing = false }
                    t.run(*playing);
                }
                true
            }
            Op::Pace(bpm) => {
                if !bpm.is_finite() {
                    return false;
                }
                self.bpm = bpm.clamp(SLOWEST, FASTEST);
                self.things.values_mut().filter(|t| time_of(&t.key).has_tempo()).for_each(|t| t.bpm = self.bpm);
                true
            }
            Op::Run { id, playing, bpm } => {
                let Some(t) = self.things.get_mut(id).filter(|t| bpm.is_finite() && time_of(&t.key).has_tempo()) else { return false };
                t.bpm = bpm.clamp(SLOWEST, FASTEST);
                if time_of(&t.key).runs() {
                    // (Pressing play switches it on.)
                    t.on |= *playing;
                    t.run(*playing);
                }
                true
            }
            Op::Name(name) => {
                self.name = name.chars().filter(|c| !c.is_control()).take(24).collect();
                true
            }
            Op::At { id, say } => self.things.get_mut(id).and_then(|t| t.shared.as_mut()).is_some_and(|s| s.apply(say)),
        }
    }

    /// Whether it has power: its own switch is on, and so is that of the rack it is in.
    pub fn powered(&self, id: Id) -> bool {
        self.things.get(&id).is_some_and(|t| t.on && match t.place { Place::Rack { rack, .. } if t.key != "tape" => self.things.get(&rack).is_none_or(|r| r.on), _ => true })
    }

    /// What tells it when: whatever its SYNC or CLOCK is plugged into.
    pub fn clocked_by(&self, id: Id) -> Option<Id> {
        let m = find(&self.things.get(&id)?.key)?.module()?;
        let jack = crate::reach::counts()[m].ins.iter().position(|n| matches!(*n, oz_rack::time::SYNC | "CLOCK"))?;
        self.cables.get(&(id, jack as u8)).map(|c| c.from.0)
    }

    /// The one to start or stop for this to play: itself, what it is clocked by in the end, or in a
    /// rack, for what has no time of its own, the first clock there.
    pub fn starter(&self, id: Id) -> Option<Id> {
        let mut at = id;
        for _ in 0..MOST_LEADERS {
            match self.clocked_by(at) {
                Some(by) if by != id => at = by,
                _ => break,
            }
        }
        let runs = |id: Id| self.things.get(&id).is_some_and(|t| time_of(&t.key).runs());
        if runs(at) {
            return Some(at);
        }
        let rack = match self.things.get(&id)? { Thing { place: Place::Rack { rack, .. }, .. } => *rack, t if matches!(find(&t.key)?.what, What::Rack { .. }) => id, _ => return None };
        let inside = || self.things.iter().filter(move |(i, t)| matches!(t.place, Place::Rack { rack: r, .. } if r == rack) && runs(**i));
        inside().find(|(_, t)| t.key == "studio").or_else(|| inside().find(|(i, _)| self.clocked_by(**i).is_none())).map(|(i, _)| *i)
    }

    /// Whether anything plays at all.
    pub fn plays(&self) -> bool {
        self.things.values().any(|t| t.playing)
    }

    /// What is in a rack or a machine, and in what is in that.
    pub fn inside(&self, rack: Id) -> Vec<Id> {
        let mut all: Vec<Id> = self.things.iter().filter(|(_, t)| matches!(t.place, Place::Rack { rack: r, .. } if r == rack)).map(|(id, _)| *id).collect();
        for n in 0..all.len() {
            // (Only machines and racks hold anything, and neither goes in its own kind.)
            if self.things.get(&all[n]).is_some_and(|t| t.key != "tape") {
                all.extend(self.inside(all[n]));
            }
        }
        all
    }

    /// Whether it is this player's place to say that: whose turn it is, who has the mouse.
    pub fn allows(&self, who: u8, op: &Op) -> bool {
        match op {
            Op::At { id, say } => self.things.get(id).and_then(|t| t.shared.as_ref()).is_some_and(|s| s.allows(who, say)),
            _ => true,
        }
    }

    /// What would put things back after `op`. Ask before doing it.
    pub fn undo(&self, op: &Op) -> Vec<Op> {
        let old = |id: &Id| self.things.get(id);
        match op {
            Op::Add { id, .. } => vec![Op::Remove { id: *id }],
            Op::Remove { id } => {
                let mut out = Vec::new();
                let mut all = vec![*id];
                all.extend(self.inside(*id));
                for id in &all {
                    if let Some(t) = old(id) {
                        out.push(Op::Add { id: *id, thing: t.clone() });
                    }
                }
                out.extend(self.cables.iter().filter(|(to, c)| all.contains(&to.0) || all.contains(&c.from.0)).map(|(to, c)| Op::Plug { from: c.from, to: *to, color: c.color }));
                out
            }
            Op::Move { id, .. } | Op::Rest { id, .. } => old(id).map(|t| back(*id, t)).into_iter().collect(),
            Op::Paint { id, .. } => old(id).map(|t| Op::Paint { id: *id, color: t.color }).into_iter().collect(),
            Op::Switch { id, .. } => old(id).map(|t| Op::Switch { id: *id, on: t.on }).into_iter().collect(),
            Op::Write { id, .. } => old(id).map(|t| Op::Write { id: *id, words: t.words.clone() }).into_iter().collect(),
            Op::Param { id, index, .. } => old(id).and_then(|t| Some(Op::Param { id: *id, index: *index, value: *t.params.get(*index as usize)? })).into_iter().collect(),
            Op::Plug { to, .. } | Op::Unplug { to } => match self.cables.get(to) {
                Some(c) => vec![Op::Plug { from: c.from, to: *to, color: c.color }],
                None => vec![Op::Unplug { to: *to }],
            },
            Op::Room(_) => {
                let mut out = vec![Op::Room(self.room.clone())];
                out.extend(self.things.iter().filter(|(_, t)| matches!(t.place, Place::Room { .. })).map(|(id, t)| back(*id, t)));
                out
            }
            Op::At { id, say } => old(id).and_then(|t| t.shared.as_ref()?.undo(say)).map(|say| Op::At { id: *id, say }).into_iter().collect(),
            Op::Run { id, .. } => old(id).map(|t| Op::Run { id: *id, playing: t.playing, bpm: t.bpm }).into_iter().collect(),
            Op::Play { .. } | Op::Pace(_) | Op::Name(_) | Op::Note { .. } | Op::Fly { .. } | Op::Near { .. } => vec![],
        }
    }

    /// How padded the room is, 0 to 1.
    pub fn softness(&self) -> f32 {
        let [w, h, d] = self.room.size;
        let skin = 2.0 * (w * h + w * d + h * d);
        let floor = if self.room.floor == 3 { w * d * 0.45 } else { 0.0 };
        let wall = if self.room.wall == 4 { (w + d) * h * 0.4 } else { 0.0 };
        let soft: f32 = self.things.values().filter_map(|t| find(&t.key)).map(|i| i.soft).sum();
        ((soft + floor + wall) / skin * 1.7 + 0.08).clamp(0.0, 1.0)
    }
}

/// Cassettes are long: this many in one studio.
pub const MOST_TAPES: usize = 24;

/// How many cassettes a machine takes.
pub fn wells(item: &crate::things::Item) -> usize {
    item.module().map_or(0, |m| crate::reach::counts()[m].wells)
}

/// How many units a piece of studio gear is high.
pub fn units_of(key: &str) -> Option<u8> {
    match (find(key)?.what, find(key)?.module().map(|m| oz_rack::modules::all()[m].form)) {
        (What::Unit(_), Some(oz_rack::Form::Unit { u })) => Some(u),
        _ => None,
    }
}

/// How many half cells a module takes in a rack.
pub fn halves(key: &str) -> Option<u16> {
    match find(key)?.what {
        What::Module(m) => Some((crate::reach::faces()[m].w * 2.0).round() as u16),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32) -> Place {
        Place::Room { at: [x, 0.0, z], yaw: 0.0 }
    }

    fn studio() -> Studio {
        let mut s = Studio::default();
        assert!(s.apply(&Op::Add { id: 1, thing: Thing::new("rack_tall", at(0.0, 0.0)) }));
        assert!(s.apply(&Op::Add { id: 2, thing: Thing::new("vco", Place::Rack { rack: 1, row: 0, x: 0 }) }));
        let place = s.slot("ladder", 1, 0, 0, None).unwrap();
        assert!(s.apply(&Op::Add { id: 3, thing: Thing::new("ladder", place) }));
        assert!(s.apply(&Op::Plug { from: (2, 0), to: (3, 0), color: 1 }));
        s
    }

    #[test]
    fn nonsense_is_turned_down() {
        let mut s = studio();
        let was = s.clone();
        for op in [
            Op::Add { id: 9, thing: Thing::new("vco", Place::Rack { rack: 1, row: 0, x: 0 }) },
            Op::Add { id: 9, thing: Thing::new("vco", at(0.0, 0.0)) },
            Op::Add { id: 9, thing: Thing::new("nothing", at(0.0, 0.0)) },
            Op::Add { id: 9, thing: Thing::new("sofa", at(f32::NAN, 0.0)) },
            Op::Add { id: 1, thing: Thing::new("sofa", at(0.0, 0.0)) },
            Op::Plug { from: (2, 99), to: (3, 0), color: 0 },
            Op::Plug { from: (77, 0), to: (3, 0), color: 0 },
            Op::Param { id: 2, index: 999, value: 0.0 },
            Op::Param { id: 2, index: 0, value: f32::INFINITY },
            Op::Move { id: 3, place: Place::Rack { rack: 1, row: 0, x: 1 } },
            Op::Unplug { to: (2, 0) },
            Op::Remove { id: 55 },
        ] {
            assert!(!s.apply(&op), "{op:?}");
        }
        assert_eq!(s, was);
    }

    /// Everybody in the room has a machine of their own, and a cable is what ties two together.
    #[test]
    fn every_machine_has_a_play_button_and_a_switch() {
        let mut s = studio();
        for (id, key, x) in [(4, "boomer", 1.0), (5, "crunchbox", 2.0), (6, "poly", 3.0)] {
            assert!(s.apply(&Op::Add { id, thing: Thing { playing: true, ..Thing::new(key, at(x, 0.0)) } }));
        }
        assert_eq!((s.starter(4), s.starter(5), s.starter(6), s.starter(3)), (Some(4), Some(5), None, None));
        assert!(s.apply(&Op::Play { playing: false }) && !s.plays());
        assert!(s.apply(&Op::Run { id: 4, playing: true, bpm: 90.0 }));
        assert!(s.things[&4].playing && !s.things[&5].playing && (s.things[&4].bpm, s.things[&5].bpm) == (90.0, s.bpm));
        assert!(!s.apply(&Op::Run { id: 3, playing: true, bpm: 90.0 }) && !s.apply(&Op::Run { id: 4, playing: true, bpm: f32::NAN }));
        // In time by cable: the button of either is the first one's.
        let jack = |s: &Studio, id: Id, out: bool| { let c = &crate::reach::counts()[find(&s.things[&id].key).unwrap().module().unwrap()]; (id, if out { &c.outs } else { &c.ins }.iter().position(|n| n.starts_with("SYNC")).unwrap() as u8) };
        assert!(s.apply(&Op::Plug { from: jack(&s, 4, true), to: jack(&s, 5, false), color: 0 }));
        assert_eq!((s.clocked_by(5), s.starter(5)), (Some(4), Some(4)));
        // Round in a circle nobody waits for ever.
        assert!(s.apply(&Op::Plug { from: jack(&s, 5, true), to: jack(&s, 4, false), color: 0 }));
        assert!(s.starter(5).is_some());
        // Off: it stops, and does not go on by itself when power is back.
        assert!(s.apply(&Op::Switch { id: 4, on: false }) && !s.things[&4].playing && !s.powered(4));
        assert!(s.apply(&Op::Switch { id: 4, on: true }) && !s.things[&4].playing);
        assert!(s.apply(&Op::Run { id: 4, playing: true, bpm: 90.0 }) && s.powered(4));
        // One switch for all that is in a rack.
        assert!(s.powered(2) && s.apply(&Op::Switch { id: 1, on: false }) && !s.powered(2) && !s.powered(3));
        // A tempo of its own is kept; playing is not.
        let back = crate::save::from_text(&crate::save::to_text(&s)).unwrap();
        assert!(!back.plays() && back.things[&4].bpm == 90.0 && back.things[&5].bpm == s.bpm && !back.powered(2));
    }

    #[test]
    fn everything_can_be_taken_back() {
        let start = studio();
        for op in [
            Op::Remove { id: 1 },
            Op::Remove { id: 2 },
            Op::Move { id: 1, place: at(1.0, 1.0) },
            Op::Param { id: 2, index: 0, value: 100.0 },
            Op::Unplug { to: (3, 0) },
            Op::Plug { from: (2, 1), to: (3, 0), color: 4 },
            Op::Paint { id: 1, color: 9 },
            Op::Add { id: 7, thing: Thing::new("sofa", at(1.0, 0.0)) },
            Op::Room(Room { size: [5.0, 3.0, 5.0], wall: 3, ..Default::default() }),
        ] {
            let mut s = start.clone();
            let back = s.undo(&op);
            assert!(s.apply(&op), "{op:?}");
            assert_ne!(s, start);
            for b in &back {
                assert!(s.apply(b), "{b:?}");
            }
            assert_eq!(s, start, "{op:?}");
        }
    }

    #[test]
    fn a_rack_takes_its_modules_and_their_cables_with_it() {
        let mut s = studio();
        assert!(s.apply(&Op::Remove { id: 1 }));
        assert!(s.things.is_empty() && s.cables.is_empty());
    }

    #[test]
    fn studio_gear_stands_over_each_other_and_tapes_go_in_machines() {
        let mut s = Studio::default();
        assert!(s.apply(&Op::Add { id: 1, thing: Thing::new("bay_low", at(0.0, 0.0)) }));
        for (id, key) in [(2, "u_bus"), (3, "u_mu"), (4, "x_hall")] {
            let place = s.slot(key, 1, 0, 0, None).unwrap();
            assert!(s.apply(&Op::Add { id, thing: Thing::new(key, place) }), "{key}");
        }
        assert!(!s.apply(&Op::Add { id: 9, thing: Thing::new("vco", Place::Rack { rack: 1, row: 9, x: 0 }) }), "a module is no unit");
        assert!(!s.apply(&Op::Move { id: 4, place: Place::Rack { rack: 1, row: 0, x: 0 } }), "taken");
        assert!(!s.apply(&Op::Move { id: 4, place: Place::Rack { rack: 1, row: 10, x: 0 } }), "under the floor");
        assert!(s.apply(&Op::Add { id: 5, thing: Thing::new("cassette", at(1.0, 0.0)) }));
        let well = Place::Rack { rack: 5, row: 0, x: 0 };
        for id in [6, 7] { assert!(s.apply(&Op::Add { id, thing: Thing::new("tape", at(1.0, 1.0)) })) }
        assert!(s.apply(&Op::Move { id: 6, place: well }));
        assert!(!s.apply(&Op::Move { id: 7, place: well }), "one at a time");
        assert!(!s.apply(&Op::Move { id: 7, place: Place::Rack { rack: 1, row: 9, x: 0 } }), "a rack plays no tapes");
        let (was, back) = (s.clone(), s.undo(&Op::Remove { id: 5 }));
        assert!(s.apply(&Op::Remove { id: 5 }) && !s.things.contains_key(&6));
        back.iter().for_each(|op| assert!(s.apply(op), "{op:?}"));
        assert_eq!(s, was);
    }

    #[test]
    fn sofas_and_foam_make_a_room_quieter() {
        let mut s = Studio::default();
        let bare = s.softness();
        for n in 0..10 {
            s.apply(&Op::Add { id: n, thing: Thing::new("panel_cloth", at(0.0, 0.0)) });
        }
        assert!(s.softness() > bare + 0.05);
    }
}
