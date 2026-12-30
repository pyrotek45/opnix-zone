//! The studio everybody is in, and the one way to change it: say an [`Op`], see it happen.
//!
//! Everybody has the whole studio and hears it with their own ears; only what people *do* is
//! sent. The host puts everything in one order, and that order is what is true. What you turn or
//! play yourself is heard at once, before the host has said a word.

use crate::{
    midi::Link,
    people::{Pose, Style},
    save::{self, Tape, tidy},
    shared::Say,
    sound::Sound,
    studio::{Id, Op, Studio},
};
use bevy::{platform::{cell::SyncCell, collections::HashMap}, prelude::*};
use oz_net::{
    ClientEvent, HostEvent,
    lan::Beacon,
    meet::{Attempt, Lobby, Progress},
    rendezvous::Boards,
};
use oz_rack::{Cmd, MEM};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const PORT: u16 = 27_680;
/// Goes up when old and new games would not understand each other.
const VERSION: u16 = 4;
pub const MOST: usize = 8;
/// What the local network is asked for.
pub const GAME: &str = " NIGHTPATCH";
/// Things made by one player are numbered in their own block, so two never make the same one.
pub const BLOCK: u32 = 1 << 20;
/// Not a word for this long: a guest tries to get back in, and later the host gives them up.
const LOST: Duration = Duration::from_secs(8);
const GIVEN_UP: Duration = Duration::from_secs(15);

/// What guests may do.
pub const RIGHTS: [&str; 3] = ["LISTEN", "PLAY & PATCH", "EVERYTHING"];

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Person {
    pub who: u8,
    pub name: String,
    pub style: Style,
    pub ping: u16,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Up {
    Hello { version: u16, name: String, style: Style },
    Op(Op),
    Pose(Pose),
    Chat(String),
    Style { name: String, style: Style },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Down {
    Welcome { you: u8, studio: Studio, mems: Vec<(Id, Vec<f64>)>, rights: u8 },
    Sorry(String),
    Op { by: u8, op: Op },
    /// That was not possible. A knob gets its place back.
    No { knob: Option<(Id, u16, f32)> },
    People(Vec<Person>),
    Poses(Vec<(u8, Pose)>),
    Say { by: u8, name: String, text: String },
    /// Where the music of every machine that plays by its own clock is, right now, over there.
    Beats(Vec<(Id, f64)>),
    Tape(Tape),
    Rights(u8),
}

struct Peer {
    id: u32,
    /// None: at the door, not in yet.
    who: Option<u8>,
    tapes: Vec<Tape>,
}

struct Hosting {
    lobby: Lobby<Up, Down>,
    beacon: Option<Beacon>,
    peers: Vec<Peer>,
    /// To be cut off once they have heard why.
    out: Vec<(u32, f32)>,
}

struct Visiting {
    attempt: Attempt<Down, Up>,
    target: String,
    said_hello: bool,
    inside: bool,
    again: u32,
}

#[derive(Default)]
enum Line {
    #[default]
    Alone,
    Host(Box<Hosting>),
    Guest(Box<Visiting>),
}

/// How things stand with the others.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Standing {
    #[default]
    Alone,
    Hosting,
    Joining(String),
    Visiting,
    /// It ended, and why.
    Over(String),
}

#[derive(Resource)]
pub struct Session {
    /// What time it is on every machine.
    pub clocks: std::collections::HashMap<Id, crate::sound::Clock>,
    /// What plugged-in keyboards and controllers play and turn here.
    pub links: Vec<Link>,
    pub studio: Studio,
    /// Goes up with every change to what stands where.
    pub version: u32,
    /// How often this player has moved in somewhere. Every studio numbers its things from the same
    /// start: whoever remembers one by its number has to forget it when this changes.
    pub visit: u32,
    /// Goes up with every change worth keeping.
    pub edits: u32,
    /// This player's number: the host is 0.
    pub me: u8,
    pub name: String,
    pub style: Style,
    pub people: Vec<Person>,
    pub poses: Vec<(u8, Pose)>,
    /// Who said what, and when (seconds).
    pub talk: Vec<(String, String, f32)>,
    /// Things to tell this player, once.
    pub notes: Vec<String>,
    /// What guests may do here, or what this player may do there.
    pub rights: u8,
    /// Keys and pads that are down, by anybody.
    pub held: HashMap<Id, [u64; 2]>,
    /// Notes since a computer last listened.
    pub heard: Vec<Op>,
    /// Things that were thrown, or are being carried by somebody.
    pub flung: Vec<Op>,
    pub standing: Standing,
    /// A studio has just been moved into.
    pub moved_in: bool,
    line: SyncCell<Line>,
    next: u32,
    undo: Vec<Vec<Op>>,
    redo: Vec<Vec<Op>>,
    /// Knobs this player turned that the host has yet to confirm.
    waiting: HashMap<(Id, u16), u32>,
    clock: f32,
    told_pose: f32,
    told_beat: f32,
    told_people: f32,
    steer: HashMap<Id, i8>,
    pub code: Option<String>,
    pub invite: Option<String>,
    pub reply: Option<String>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            links: vec![], studio: Studio::default(), version: 0, visit: 0, edits: 0, me: 0, name: "PLAYER".into(), style: Style::default(), people: vec![], poses: vec![], talk: vec![], notes: vec![], rights: 2, heard: vec![], flung: vec![], held: HashMap::default(), standing: Standing::Alone, moved_in: false,
            line: SyncCell::new(Line::Alone), next: 1, undo: vec![], redo: vec![], waiting: HashMap::default(), clock: 0.0, told_pose: 0.0, told_beat: 0.0, told_people: 0.0, steer: HashMap::default(), clocks: default(), code: None, invite: None, reply: None,
        }
    }
}

/// What someone typed, fit to be shown.
fn clean(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(120).collect::<String>().trim().to_string()
}

/// How much a guest must be allowed for this.
fn needs(op: &Op, studio: &Studio) -> u8 {
    match op {
        // Putting a cassette in is playing, not building.
        Op::Move { id, .. } if studio.things.get(id).is_some_and(|t| t.key == "tape") => 1,
        // Neither is turning something round on its spot, to get at the plugs.
        Op::Move { id, place: crate::studio::Place::Room { at, .. } } if studio.things.get(id).is_some_and(|t| matches!(t.place, crate::studio::Place::Room { at: was, .. } if was == *at)) => 1,
        // A mug may be thrown by anybody; gear only by those who may build.
        Op::Rest { id, .. } | Op::Fly { id, .. } if studio.things.get(id).and_then(|t| crate::things::find(&t.key)).is_none_or(|i| crate::tumble::light(i) && i.module().is_none() || i.key == "tape") => 1,
        Op::Note { .. } | Op::Near { .. } | Op::Param { .. } | Op::Plug { .. } | Op::Unplug { .. } | Op::Play { .. } | Op::Write { .. } | Op::At { .. } => 1,
        _ => 2,
    }
}

impl Session {
    /// Moves into a studio.
    pub fn enter(&mut self, studio: Studio, me: u8, sound: &mut Sound) {
        self.me = me;
        self.next = studio.things.keys().filter(|id| *id / BLOCK == me as u32).max().map_or(me as u32 * BLOCK + 1, |id| id + 1);
        self.links.clear();
        self.studio = studio;
        for t in self.studio.things.values_mut() {
            t.shared = match t.shared.take() { Some(s) => s.fixed(&t.key).map(Box::new), None => crate::shared::new(&t.key) };
        }
        self.version += 1;
        self.visit += 1;
        self.heard.clear();
        self.flung.clear();
        self.edits = 0;
        self.undo.clear();
        self.redo.clear();
        self.waiting.clear();
        self.held.clear();
        self.steer.clear();
        self.clocks.clear();
        self.moved_in = true;
        self.people = vec![Person { who: me, name: self.name.clone(), style: self.style, ping: 0 }];
        self.poses.clear();
        sound.load(&self.studio);
    }

    pub fn new_id(&mut self) -> Id {
        while self.studio.things.contains_key(&self.next) {
            self.next += 1;
        }
        self.next += 1;
        self.next - 1
    }

    /// The first of what was last given numbers by [`Session::new_id`], if a cassette came with it or not.
    pub fn newest(&self, key: &str) -> Option<Id> {
        self.studio.things.iter().filter(|(id, t)| **id < self.next && *id / BLOCK == self.next / BLOCK && t.key == key).map(|(id, _)| *id).next_back()
    }

    /// What time it is on a machine. One that goes by its own clock has done what it was told already.
    pub fn time(&self, id: Id) -> crate::sound::Clock {
        let heard = self.clocks.get(&id).copied().unwrap_or_default();
        match self.studio.things.get(&id) {
            Some(t) if self.studio.clocked_by(id).is_none() => crate::sound::Clock { playing: t.playing && self.studio.powered(id), bpm: t.bpm, ..heard },
            _ => heard,
        }
    }

    pub fn clock(&self) -> f32 {
        self.clock
    }

    pub fn is_guest(&self) -> bool {
        matches!(self.standing, Standing::Visiting | Standing::Joining(_))
    }

    /// Whether this player may do such a thing here.
    pub fn may(&self, level: u8) -> bool {
        !self.is_guest() || self.rights >= level
    }

    /// Something that has been decided: done here, and heard.
    fn take(&mut self, op: &Op, sound: &mut Sound) -> bool {
        if !self.studio.apply(op) {
            return false;
        }
        match op {
            Op::Note { id, note, on, .. } => {
                let keys = self.held.entry(*id).or_default();
                let bit = 1 << (note % 64);
                if *on { keys[*note as usize / 64 % 2] |= bit } else { keys[*note as usize / 64 % 2] &= !bit }
                if self.heard.len() < 256 {
                    self.heard.push(op.clone());
                }
            }
            Op::Fly { .. } if self.flung.len() < 256 => self.flung.push(op.clone()),
            Op::Remove { id } => drop(self.held.remove(id)),
            _ => {}
        }
        if !op.fleeting() {
            self.edits += 1;
            if !matches!(op, Op::Param { .. } | Op::Play { .. } | Op::At { .. }) {
                self.version += 1;
            }
        }
        sound.follow(op, &self.studio);
        true
    }

    /// What this player does. True when it is possible.
    pub fn act(&mut self, op: Op, sound: &mut Sound) -> bool {
        sound.by_me = true;
        let done = self.act_now(op, sound);
        sound.by_me = false;
        done
    }

    fn act_now(&mut self, op: Op, sound: &mut Sound) -> bool {
        if !self.studio.allows(self.me, &op) {
            return false;
        }
        match self.line.get() {
            Line::Alone => self.take(&op, sound),
            Line::Host(_) => {
                let done = self.take(&op, sound);
                if done {
                    self.tell_all(None, 0, op);
                }
                done
            }
            Line::Guest(v) if v.inside => {
                if self.rights < needs(&op, &self.studio) {
                    if !op.fleeting() {
                        self.notes.push(if needs(&op, &self.studio) == 2 { "THE HOST ALLOWS PLAYING HERE, NOT BUILDING" } else { "THE HOST ALLOWS LISTENING ONLY" }.into());
                    }
                    return false;
                }
                v.attempt.client.send(&Up::Op(op.clone()));
                match &op {
                    Op::Param { id, index, .. } => {
                        *self.waiting.entry((*id, *index)).or_insert(0) += 1;
                        self.take(&op, sound)
                    }
                    Op::Note { .. } | Op::Fly { .. } | Op::Near { .. } | Op::At { say: Say::View(_) | Say::Song(_) | Say::Frame(_) | Say::Hands { .. }, .. } => self.take(&op, sound),
                    // The rest happens when the host says so.
                    _ => true,
                }
            }
            Line::Guest(_) => false,
        }
    }

    /// Does all of it, and can take it back in one go.
    pub fn act_kept(&mut self, ops: Vec<Op>, sound: &mut Sound) -> bool {
        let mut back = Vec::new();
        let mut dry = self.studio.clone();
        for op in ops {
            let undo = dry.undo(&op);
            if dry.apply(&op) && self.act(op, sound) {
                back.splice(0..0, undo);
            }
        }
        let any = !back.is_empty();
        self.keep(back);
        any
    }

    /// Remembers how to take something back.
    pub fn keep(&mut self, back: Vec<Op>) {
        if !back.is_empty() {
            self.undo.push(back);
            self.redo.clear();
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
    }

    pub fn step_back(&mut self, redo: bool, sound: &mut Sound) -> bool {
        let Some(ops) = (if redo { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let mut back = Vec::new();
        let mut dry = self.studio.clone();
        for op in ops {
            let undo = dry.undo(&op);
            if dry.apply(&op) && self.act(op, sound) {
                back.splice(0..0, undo);
            }
        }
        if redo { self.undo.push(back) } else { self.redo.push(back) }
        true
    }

    /// The whole song on a computer, to send once more.
    fn whole(&self, id: Id) -> Option<Op> {
        let song = self.studio.things.get(&id)?.shared.as_ref()?.song()?.0.clone();
        Some(Op::At { id, say: Say::Song(crate::shared::Edit::All(Box::new(song))) })
    }

    /// To everyone who is in, but one.
    fn tell_all(&mut self, but: Option<u32>, by: u8, op: Op) {
        if let Line::Host(h) = self.line.get() {
            let message = Down::Op { by, op };
            for p in h.peers.iter().filter(|p| p.who.is_some() && Some(p.id) != but) {
                h.lobby.host.send(p.id, &message);
            }
        }
    }

    // ---- Doors ------------------------------------------------------------------------------

    /// Opens the door: friends can come in.
    pub fn host(&mut self, code: &str, local: bool) {
        let boards = (!local).then(Boards::chosen);
        match Lobby::open_as(PORT, boards, (!code.is_empty()).then_some(code)) {
            Ok(lobby) => {
                self.code = lobby.code().map(String::from);
                *self.line.get() = Line::Host(Box::new(Hosting { lobby, beacon: Beacon::bind_for(GAME), peers: vec![], out: vec![] }));
                self.standing = Standing::Hosting;
                self.rights = 2;
            }
            Err(e) => self.notes.push(format!("COULD NOT OPEN THE DOOR: {e}").to_uppercase()),
        }
    }

    /// The port friends on this computer or network would use.
    pub fn port(&mut self) -> Option<u16> {
        match self.line.get() {
            Line::Host(h) => Some(h.lobby.port()),
            _ => None,
        }
    }

    pub fn join(&mut self, target: &str) {
        self.shut("THE HOST CLOSED THE STUDIO");
        match Attempt::join(target, Boards::chosen()) {
            Ok(attempt) => {
                *self.line.get() = Line::Guest(Box::new(Visiting { attempt, target: target.into(), said_hello: false, inside: false, again: 0 }));
                self.standing = Standing::Joining("LOOKING FOR THE STUDIO".into());
            }
            Err(e) => self.standing = Standing::Over(format!("{e}").to_uppercase()),
        }
    }

    /// Leaves, or closes the door behind everyone.
    pub fn shut(&mut self, why: &str) {
        if let Line::Host(h) = self.line.get() {
            for p in &h.peers {
                h.lobby.host.send(p.id, &Down::Sorry(why.into()));
            }
            h.lobby.host.flush();
        }
        *self.line.get() = Line::Alone;
        (self.code, self.invite, self.reply) = (None, None, None);
        self.standing = Standing::Alone;
        self.rights = 2;
        self.people.retain(|p| p.who == self.me);
        self.poses.clear();
    }

    pub fn accept_reply(&mut self, text: &str) -> bool {
        match self.line.get() {
            Line::Host(h) => h.lobby.accept_reply(text),
            _ => false,
        }
    }

    pub fn kick(&mut self, who: u8) {
        if let Line::Host(h) = self.line.get()
            && let Some(p) = h.peers.iter().find(|p| p.who == Some(who))
        {
            h.lobby.host.send(p.id, &Down::Sorry("THE HOST ASKED YOU TO LEAVE".into()));
            h.out.push((p.id, 0.5));
        }
    }

    pub fn allow(&mut self, rights: u8) {
        self.rights = rights.min(2);
        if let Line::Host(h) = self.line.get() {
            for p in &h.peers {
                h.lobby.host.send(p.id, &Down::Rights(self.rights));
            }
        }
    }

    /// Sends what is on a cassette to everybody who is here.
    pub fn share_tape(&mut self, id: Id, reel: &oz_rack::reel::Reel) {
        if let Line::Host(h) = self.line.get() {
            let all = save::pieces(id, reel);
            h.peers.iter_mut().filter(|p| p.who.is_some()).for_each(|p| p.tapes.extend(all.iter().cloned()));
        }
    }

    pub fn say(&mut self, text: &str) {
        let text = clean(text);
        if text.is_empty() {
            return;
        }
        let (me, name) = (self.me, self.name.clone());
        match self.line.get() {
            Line::Guest(v) => v.attempt.client.send(&Up::Chat(text)),
            Line::Host(h) => {
                let m = Down::Say { by: me, name: name.clone(), text: text.clone() };
                h.peers.iter().filter(|p| p.who.is_some()).for_each(|p| h.lobby.host.send(p.id, &m));
                self.hear_say(name, text);
            }
            Line::Alone => self.hear_say(name, text),
        }
    }

    fn hear_say(&mut self, name: String, text: String) {
        self.talk.push((name, text, self.clock));
        if self.talk.len() > 40 {
            self.talk.remove(0);
        }
    }

    /// Someone changed their name or looks.
    pub fn dress(&mut self, name: &str, style: Style) {
        (self.name, self.style) = (tidy(name), style.fixed());
        let me = self.me;
        if let Some(p) = self.people.iter_mut().find(|p| p.who == me) {
            (p.name, p.style) = (self.name.clone(), self.style);
        }
        let hello = Up::Style { name: self.name.clone(), style: self.style };
        match self.line.get() {
            Line::Guest(v) if v.inside => v.attempt.client.send(&hello),
            Line::Host(_) => self.told_people = -9.0,
            _ => {}
        }
    }

    fn tell_people(&mut self) {
        let clock = self.clock;
        if let Line::Host(h) = self.line.get() {
            for p in &mut self.people {
                if let Some(id) = h.peers.iter().find(|x| x.who == Some(p.who)).map(|x| x.id) {
                    p.ping = h.lobby.host.round_trip(id).map_or(0, |d| d.as_millis().min(9999) as u16);
                }
            }
            let m = Down::People(self.people.clone());
            h.peers.iter().filter(|p| p.who.is_some()).for_each(|p| h.lobby.host.send(p.id, &m));
        }
        self.told_people = clock;
    }

    // ---- Every frame ------------------------------------------------------------------------

    pub fn tick(&mut self, dt: f32, pose: &Pose, sound: &mut Sound) {
        self.clock += dt;
        self.clocks = sound.clocks(&self.studio);
        sound.now = self.studio.things.keys().filter(|id| self.studio.clocked_by(**id).is_none()).find_map(|id| self.clocks.get(id).filter(|c| c.playing && crate::studio::time_of(&self.studio.things[id].key).runs())).copied().unwrap_or_default();
        let mut line = std::mem::take(self.line.get());
        match &mut line {
            Line::Alone => {}
            Line::Host(h) => self.keep_house(h, pose, sound),
            Line::Guest(v) => self.visit(v, pose, sound),
        }
        // (Whatever was decided meanwhile stands: a guest who was sent away is alone.)
        if !matches!(self.standing, Standing::Over(_)) {
            *self.line.get() = line;
        }
        if matches!(self.standing, Standing::Hosting) && self.clock - self.told_people > 2.0 {
            self.tell_people();
        }
    }

    fn keep_house(&mut self, h: &mut Hosting, pose: &Pose, sound: &mut Sound) {
        self.invite = h.lobby.invite();
        if let Some(b) = &h.beacon {
            b.poll(h.lobby.port(), &self.studio.name, "", self.people.len() as u8);
        }
        let mut changed = false;
        let mut left = Vec::new();
        for e in h.lobby.poll() {
            match e {
                HostEvent::Connected(id) => h.peers.push(Peer { id, who: None, tapes: vec![] }),
                HostEvent::Disconnected(id) => left.push(id),
                HostEvent::Message(id, up) => {
                    let who = h.peers.iter().find(|p| p.id == id).and_then(|p| p.who);
                    match (who, up) {
                        (None, Up::Hello { version, name, style }) => {
                            let taken: Vec<u8> = h.peers.iter().filter_map(|p| p.who).collect();
                            let free = (1..MOST as u8).find(|n| !taken.contains(n));
                            let (true, Some(you)) = (version == VERSION, free) else {
                                h.lobby.host.send(id, &Down::Sorry(if version == VERSION { "THE STUDIO IS FULL" } else { "ONE OF YOU HAS ANOTHER VERSION OF THE GAME" }.into()));
                                h.out.push((id, 0.5));
                                continue;
                            };
                            let mut name = tidy(&name);
                            if self.people.iter().any(|p| p.name == name) {
                                name = format!("{} {}", name.chars().take(12).collect::<String>(), you + 1);
                            }
                            let mems = sound.view.lock().map(|v| self.studio.things.keys().filter_map(|id| Some((*id, v.looks.get(sound.patch.slot(*id)?)?.mem.to_vec()))).filter(|m| m.1.iter().any(|x| *x != 0.0)).collect()).unwrap_or_default();
                            // (One lane for all of it, or changes would arrive before what they change.)
                            h.lobby.host.send(id, &Down::Welcome { you, studio: self.studio.clone(), mems, rights: self.rights });
                            let tapes = self.studio.things.keys().filter_map(|id| Some((*id, sound.reel(*id)?))).flat_map(|(id, r)| save::pieces(id, &r)).collect();
                            if let Some(p) = h.peers.iter_mut().find(|p| p.id == id) {
                                (p.who, p.tapes) = (Some(you), tapes);
                            }
                            self.people.push(Person { who: you, name: name.clone(), style: style.fixed(), ping: 0 });
                            self.notes.push(format!("{name} CAME IN"));
                            changed = true;
                        }
                        (Some(who), Up::Op(op)) => {
                            let knob = match &op {
                                Op::Param { id, index, .. } => self.studio.things.get(id).and_then(|t| Some((*id, *index, *t.params.get(*index as usize)?))),
                                _ => None,
                            };
                            // Notes only for what they hold; room for one more only if it is theirs to number.
                            let fine = self.studio.allows(who, &op) && self.rights >= needs(&op, &self.studio) && !matches!(&op, Op::Add { id, .. } if id / BLOCK >= MOST as u32);
                            if fine && self.take(&op, sound) {
                                // (When the mouse changes hands everybody gets the whole song: whoever let go
                                // may have drawn a last note that came too late.)
                                let whole = match &op { Op::At { id, say: Say::Pass | Say::Leave(_) } => self.whole(*id), _ => None };
                                for op in [Some((who, op)), whole.map(|w| (0, w))].into_iter().flatten() {
                                    let m = Down::Op { by: op.0, op: op.1 };
                                    h.peers.iter().filter(|p| p.who.is_some()).for_each(|p| h.lobby.host.send(p.id, &m));
                                }
                            } else if !op.fleeting() {
                                h.lobby.host.send(id, &Down::No { knob });
                            }
                        }
                        (Some(who), Up::Pose(p)) if p.is_sound() => {
                            self.poses.retain(|x| x.0 != who);
                            self.poses.push((who, p));
                        }
                        (Some(who), Up::Chat(text)) => {
                            let (name, text) = (self.people.iter().find(|p| p.who == who).map_or_else(String::new, |p| p.name.clone()), clean(&text));
                            if !text.is_empty() {
                                let m = Down::Say { by: who, name: name.clone(), text: text.clone() };
                                h.peers.iter().filter(|p| p.who.is_some()).for_each(|p| h.lobby.host.send(p.id, &m));
                                self.hear_say(name, text);
                            }
                        }
                        (Some(who), Up::Style { name, style }) => {
                            if let Some(p) = self.people.iter_mut().find(|p| p.who == who) {
                                (p.name, p.style) = (tidy(&name), style.fixed());
                            }
                            changed = true;
                        }
                        _ => {}
                    }
                }
            }
        }
        left.extend(h.lobby.host.silent(GIVEN_UP));
        for (id, t) in &mut h.out {
            *t -= 1.0 / 60.0;
            if *t < 0.0 {
                left.push(*id);
            }
        }
        for id in left {
            h.lobby.host.kick(id);
            h.out.retain(|o| o.0 != id);
            let Some(n) = h.peers.iter().position(|p| p.id == id) else { continue };
            if let Some(who) = h.peers.remove(n).who {
                if let Some(p) = self.people.iter().find(|p| p.who == who) {
                    self.notes.push(format!("{} LEFT", p.name));
                }
                self.people.retain(|p| p.who != who);
                self.poses.retain(|p| p.0 != who);
                // Their chairs are free again.
                let sat: Vec<Id> = self.studio.things.iter().filter(|(_, t)| t.shared.as_ref().is_some_and(|s| s.seat(who).is_some())).map(|(id, _)| *id).collect();
                for id in sat {
                    let op = Op::At { id, say: Say::Leave(who) };
                    self.take(&op, sound);
                    let m = Down::Op { by: 0, op };
                    h.peers.iter().filter(|p| p.who.is_some()).for_each(|p| h.lobby.host.send(p.id, &m));
                }
                changed = true;
            }
        }
        // Tapes trickle over while people already play.
        for p in &mut h.peers {
            if let Some(t) = p.tapes.pop() {
                h.lobby.host.send_bulk(p.id, &Down::Tape(t));
            }
        }
        if changed {
            self.told_people = -9.0;
        }
        if self.clock - self.told_pose > 0.05 {
            self.told_pose = self.clock;
            let mut all = self.poses.clone();
            all.push((0, *pose));
            let m = Down::Poses(all);
            h.peers.iter().filter(|p| p.who.is_some()).for_each(|p| h.lobby.host.send_latest(p.id, &m));
        }
        if self.clock - self.told_beat > 0.5 && self.studio.plays() {
            self.told_beat = self.clock;
            let clocks = sound.clocks(&self.studio);
            let beats: Vec<_> = self.studio.things.iter().filter(|(id, t)| t.playing && self.studio.clocked_by(**id).is_none()).filter_map(|(id, _)| clocks.get(id).filter(|c| c.playing).map(|c| (*id, *c))).collect();
            for p in h.peers.iter().filter(|p| p.who.is_some()) {
                let late = h.lobby.host.round_trip(p.id).map_or(0.0, |d| d.as_secs_f64() * 0.5);
                h.lobby.host.send(p.id, &Down::Beats(beats.iter().map(|(id, c)| (*id, c.beat + late * c.bpm as f64 / 60.0)).collect()));
            }
        }
        h.lobby.host.flush();
    }

    fn visit(&mut self, v: &mut Visiting, pose: &Pose, sound: &mut Sound) {
        self.reply = v.attempt.reply();
        let events = v.attempt.poll();
        let mut lost = v.inside && v.attempt.client.silent_for() > LOST;
        if !v.inside {
            match v.attempt.progress() {
                Progress::LookingUp => self.standing = Standing::Joining("LOOKING FOR THE STUDIO".into()),
                Progress::Connecting => self.standing = Standing::Joining("KNOCKING".into()),
                Progress::Connected => {
                    self.standing = Standing::Joining("COMING IN".into());
                    if !v.said_hello {
                        v.said_hello = true;
                        v.attempt.client.send(&Up::Hello { version: VERSION, name: self.name.clone(), style: self.style });
                    }
                }
                Progress::Failed(why) => {
                    self.standing = Standing::Over(why.into());
                    return;
                }
            }
        }
        for e in events {
            match e {
                ClientEvent::Disconnected => lost = true,
                ClientEvent::Message(m) => self.hear(m, v, sound),
            }
            if matches!(self.standing, Standing::Over(_)) {
                return;
            }
        }
        if lost {
            // The line broke. Knock again, a few times, from the same spot.
            v.again += 1;
            match (v.again < 4).then(|| Attempt::join(&v.target, Boards::chosen())) {
                Some(Ok(attempt)) => {
                    (v.attempt, v.said_hello, v.inside) = (attempt, false, false);
                    self.standing = Standing::Joining("THE LINE BROKE, COMING BACK".into());
                }
                _ => self.standing = Standing::Over("THE CONNECTION WAS LOST".into()),
            }
            return;
        }
        if v.inside && self.clock - self.told_pose > 0.05 {
            self.told_pose = self.clock;
            v.attempt.client.send_latest(&Up::Pose(*pose));
        }
        v.attempt.client.flush();
    }

    fn hear(&mut self, m: Down, v: &mut Visiting, sound: &mut Sound) {
        match m {
            Down::Welcome { you, studio, mems, rights } => {
                // (It came from outside: everything goes through the same checks as a file.)
                self.enter(studio, you, sound);
                for (id, m) in mems {
                    if let (Some(slot), Ok(mem)) = (sound.patch.slot(id), <Box<[f64; MEM]>>::try_from(m.into_boxed_slice()))
                        && mem.iter().all(|x| x.is_finite())
                    {
                        sound.send(Cmd::Mem { slot, mem });
                    }
                }
                self.rights = rights.min(2);
                (v.inside, v.again) = (true, 0);
                self.standing = Standing::Visiting;
            }
            Down::Sorry(why) => self.standing = Standing::Over(clean(&why)),
            Down::Op { by, op } => match &op {
                Op::Param { id, index, .. } => {
                    let key = (*id, *index);
                    let mine = by == self.me;
                    match self.waiting.get_mut(&key) {
                        Some(n) if mine => {
                            *n -= 1;
                            if *n == 0 {
                                self.waiting.remove(&key);
                            }
                        }
                        // Ours was later: it stays.
                        Some(_) => {}
                        None if !mine => drop(self.take(&op, sound)),
                        None => {}
                    }
                }
                Op::Note { .. } | Op::Fly { .. } | Op::Near { .. } | Op::At { say: Say::View(_) | Say::Song(_) | Say::Frame(_) | Say::Hands { .. }, .. } if by == self.me => {}
                _ => drop(self.take(&op, sound)),
            },
            Down::No { knob } => match knob {
                Some((id, index, value)) => {
                    self.waiting.remove(&(id, index));
                    self.take(&Op::Param { id, index, value }, sound);
                }
                None => self.notes.push("THAT DID NOT WORK".into()),
            },
            Down::People(all) => {
                let here: Vec<u8> = self.people.iter().map(|p| p.who).collect();
                for p in all.iter().filter(|p| !here.contains(&p.who) && here.len() > 1) {
                    self.notes.push(format!("{} CAME IN", tidy(&p.name)));
                }
                self.people = all.into_iter().take(MOST).map(|p| Person { name: tidy(&p.name), style: p.style.fixed(), ..p }).collect();
            }
            Down::Poses(all) => {
                let me = self.me;
                self.poses = all.into_iter().filter(|p| p.0 != me && p.1.is_sound()).take(MOST).collect();
            }
            Down::Say { name, text, .. } => self.hear_say(tidy(&name), clean(&text)),
            Down::Beats(all) => {
                let clocks = sound.clocks(&self.studio);
                for (id, there) in all {
                    if let Some(here) = clocks.get(&id) { self.keep_time(id, there, here.beat, sound) }
                }
            }
            Down::Tape(t) => {
                if let Some(r) = sound.reel(t.id) {
                    save::wind(&r, &t);
                }
            }
            Down::Rights(r) => {
                self.rights = r.min(2);
                self.notes.push(format!("YOU MAY NOW: {}", RIGHTS[self.rights as usize]));
            }
        }
    }

    /// Two clocks never run quite alike: a little faster or slower until they agree, a jump only
    /// when they are far apart.
    fn keep_time(&mut self, id: Id, there: f64, here: f64, sound: &mut Sound) {
        let Some(slot) = sound.patch.slot(id) else { return };
        let Some(bpm) = self.studio.things.get(&id).filter(|t| t.playing).map(|t| t.bpm).filter(|_| there.is_finite() && (0.0..1e9).contains(&there)) else { return };
        let off = there - here;
        let steer = self.steer.entry(id).or_default();
        if off.abs() > 0.5 {
            *steer = 0;
            sound.send(Cmd::Time { slot, playing: true, bpm, beat: Some(there) });
            return;
        }
        let want = if off > 0.012 { 1 } else if off < -0.012 { -1 } else if off.abs() < 0.004 { 0 } else { *steer };
        if want != *steer {
            *steer = want;
            sound.send(Cmd::Time { slot, playing: true, bpm: bpm * (1.0 + 0.008 * want as f32), beat: None });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{starts, studio::{Place, Thing}};

    struct Seat {
        s: Session,
        sound: Sound,
    }

    impl Seat {
        fn new(name: &str) -> Self {
            Self { s: Session { name: name.into(), ..default() }, sound: Sound::open(0, true) }
        }
        fn tick(&mut self) {
            self.s.tick(1.0 / 60.0, &Pose::default(), &mut self.sound);
            self.sound.pump(1.0 / 60.0);
        }
    }

    fn run(all: &mut [&mut Seat], frames: usize) {
        for _ in 0..frames {
            all.iter_mut().for_each(|s| s.tick());
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn until(all: &mut [&mut Seat], what: &str, done: impl Fn(&[&mut Seat]) -> bool) {
        for _ in 0..1500 {
            if done(all) {
                return;
            }
            run(all, 1);
        }
        panic!("never: {what}");
    }

    /// Three people in one studio, all pulling at the same rack: they end up with the same one.
    #[test]
    fn everybody_has_the_same_studio() {
        let (mut a, mut b, mut c) = (Seat::new("ANNA"), Seat::new("BO"), Seat::new("CY"));
        a.s.enter(starts::night(), 0, &mut a.sound);
        // Something on tape before they come.
        let tape = *a.s.studio.things.iter().find(|t| t.1.key == "tape").unwrap().0;
        a.sound.reel(tape).unwrap().fill(2, 0, &[9000; 30_000]);
        a.s.host("", true);
        let port = a.s.port().unwrap();
        for g in [&mut b, &mut c] {
            g.s.join(&format!("127.0.0.1:{port}"));
        }
        until(&mut [&mut a, &mut b, &mut c], "all in", |s| s[1..].iter().all(|g| g.s.standing == Standing::Visiting && g.s.people.len() == 3));
        assert_eq!(b.s.studio.things, a.s.studio.things);
        until(&mut [&mut a, &mut b, &mut c], "tape came over", |s| s[1..].iter().all(|g| g.sound.reel(tape).is_some_and(|r| (r.get(2, 20_000) - a_volts()).abs() < 0.3)));

        let mugs = |s: &Seat| s.s.studio.things.values().filter(|t| t.key == "mug").count();
        let before = mugs(&a);
        let vco = *a.s.studio.things.iter().find(|t| t.1.key == "twin").unwrap().0;
        let cables: Vec<(Id, u8)> = a.s.studio.cables.keys().copied().collect();
        for n in 0..60usize {
            // Everybody at the same knob, pulling and plugging, building.
            for (k, s) in [&mut a, &mut b, &mut c].into_iter().enumerate() {
                s.s.act(Op::Param { id: vco, index: 0, value: (n * (k + 1)) as f32 % 24.0 }, &mut s.sound);
                if n % 5 == k {
                    let to = cables[(n * 7 + k * 13) % cables.len()];
                    let from = cables[(n * 3 + k) % cables.len()].0;
                    s.s.act_kept(vec![Op::Unplug { to }], &mut s.sound);
                    s.s.act_kept(vec![Op::Plug { from: (from, 0), to, color: k as u8 }], &mut s.sound);
                }
                if n % 9 == k {
                    let id = s.s.new_id();
                    s.s.act_kept(vec![Op::Add { id, thing: Thing::new("mug", Place::Room { at: [n as f32 * 0.05, 0.0, 1.0], yaw: 0.0 }) }], &mut s.sound);
                }
            }
            run(&mut [&mut a, &mut b, &mut c], 2);
        }
        b.s.step_back(false, &mut b.sound);
        c.s.say("  lovely\n");
        until(&mut [&mut a, &mut b, &mut c], "the same everywhere", |s| s[1..].iter().all(|g| g.s.studio == s[0].s.studio && g.s.waiting.is_empty()));
        // (What was taken back was a cable: the last thing they did.)
        assert_eq!(mugs(&a), before + 21);
        until(&mut [&mut a, &mut b, &mut c], "heard what CY said", |s| s.iter().all(|s| s.s.talk.last().is_some_and(|t| t.0 == "CY" && t.1 == "lovely")));
        // And in time with each other.
        run(&mut [&mut a, &mut b, &mut c], 200);
        assert!(!a.s.studio.plays(), "it is quiet until somebody plays");
        let clock = *a.s.studio.things.iter().find(|t| t.1.key == "studio").unwrap().0;
        assert!(b.s.act(Op::Run { id: clock, playing: true, bpm: 97.0 }, &mut b.sound));
        run(&mut [&mut a, &mut b, &mut c], 300);
        assert!([&a, &b, &c].iter().all(|s| s.s.studio.things[&clock].playing && s.s.time(clock).bpm == 97.0));
        let beat = |s: &Seat| s.s.clocks[&clock].beat;
        assert!((beat(&a) - beat(&b)).abs() < 0.3, "{} {}", beat(&a), beat(&b));

        // Only listening: nothing they do comes through, and their knob goes back.
        a.s.allow(0);
        until(&mut [&mut a, &mut b, &mut c], "told", |s| s[1].s.rights == 0);
        assert!(!b.s.act(Op::Remove { id: tape }, &mut b.sound));
        a.s.kick(2);
        until(&mut [&mut a, &mut b, &mut c], "gone", |s| s[0].s.people.len() == 2 && matches!(s[2].s.standing, Standing::Over(_)));
        a.s.shut("BYE");
        until(&mut [&mut a, &mut b], "closed", |s| matches!(s[1].s.standing, Standing::Over(_)));
    }

    /// Taking turns at the computer, and throwing things to each other.
    #[test]
    fn two_share_a_song_and_a_ball() {
        use crate::shared::{Edit, Say};
        use oz_rack::score::Tone;
        let (mut a, mut b) = (Seat::new("ANNA"), Seat::new("BO"));
        a.s.enter(starts::big_room(), 0, &mut a.sound);
        a.s.host("", true);
        let port = a.s.port().unwrap();
        b.s.join(&format!("127.0.0.1:{port}"));
        until(&mut [&mut a, &mut b], "in", |s| s[1].s.standing == Standing::Visiting && s[1].s.people.len() == 2);
        let find = |s: &Seat, key: &str| *s.s.studio.things.iter().find(|t| t.1.key == key).unwrap().0;
        let (pc, ball) = (find(&a, "computer"), find(&a, "ball"));
        a.s.act(Op::At { id: pc, say: Say::Sit(0) }, &mut a.sound);
        run(&mut [&mut a, &mut b], 10);
        let me = b.s.me;
        b.s.act(Op::At { id: pc, say: Say::Sit(me) }, &mut b.sound);
        let queue = |s: &Seat| s.s.studio.things[&pc].shared.as_ref().unwrap().queue.clone();
        until(&mut [&mut a, &mut b], "both sit", |s| s.iter().all(|s| queue(s) == [0, me]));
        let note = |at: u16| Op::At { id: pc, say: Say::Song(Edit::Add { pattern: 5, track: 3, notes: vec![Tone { at, long: 24, note: 60, vel: 90 }] }) };
        assert!(!b.s.act(note(0), &mut b.sound), "it is not their turn");
        a.s.act(Op::At { id: pc, say: Say::Pass }, &mut a.sound);
        until(&mut [&mut a, &mut b], "handed on", |s| s.iter().all(|s| queue(s) == [me, 0]));
        for k in 0..16 { assert!(b.s.act_kept(vec![note(k * 24)], &mut b.sound)) }
        assert!(b.s.step_back(false, &mut b.sound));
        let many = |s: &Seat| s.s.studio.things[&pc].shared.as_ref().unwrap().song().unwrap().0.patterns[5].parts[3].notes.len();
        until(&mut [&mut a, &mut b], "one song", |s| s.iter().all(|s| many(s) == 15));
        // A guest who may only play may throw a ball, but no synthesizer.
        a.s.allow(1);
        until(&mut [&mut a, &mut b], "told", |s| s[1].s.rights == 1);
        let fly = |id: Id, who: u8| Op::Fly { id, who, at: [0.0, 1.0, 0.0], turn: [0.0, 0.0, 0.0, 1.0], speed: [1.0, 2.0, 0.0], spin: [0.0; 3], held: false };
        let rest = |id: Id| Op::Rest { id, at: [1.0, 0.0, 2.0], turn: [0.6, 0.0, 0.0, 0.8] };
        a.s.flung.clear();
        assert!(b.s.act(fly(ball, me), &mut b.sound) && b.s.act_kept(vec![rest(ball)], &mut b.sound));
        until(&mut [&mut a, &mut b], "caught", |s| s.iter().all(|s| s.s.studio.things[&ball].lean.is_some()));
        assert_eq!(a.s.flung.len(), 1);
        let synth = a.s.studio.things.iter().find(|(_, t)| matches!(t.place, Place::Room { .. }) && crate::things::find(&t.key).is_some_and(|i| i.module().is_some() && i.on == crate::things::On::Floor)).map(|t| *t.0).unwrap();
        assert!(!b.s.act(rest(synth), &mut b.sound));
        until(&mut [&mut a, &mut b], "the same", |s| s[0].s.studio == s[1].s.studio);
        a.s.shut("BYE");
    }

    fn a_volts() -> f32 {
        9000.0 / 32_768.0 * oz_rack::reel::FULL
    }

    #[test]
    fn whatever_is_done_can_be_undone_and_done_again() {
        let mut a = Seat::new("ANNA");
        a.s.enter(starts::night(), 0, &mut a.sound);
        let was = a.s.studio.clone();
        let rack = *was.things.iter().find(|t| t.1.key == "rack_wall").unwrap().0;
        assert!(a.s.act_kept(vec![Op::Remove { id: rack }], &mut a.sound));
        let after = a.s.studio.clone();
        assert!(after.things.len() + 40 < was.things.len());
        assert!(a.s.step_back(false, &mut a.sound));
        assert_eq!(a.s.studio, was);
        assert!(a.s.step_back(true, &mut a.sound));
        assert_eq!(a.s.studio, after);
        run(&mut [&mut a], 30);
    }
}
