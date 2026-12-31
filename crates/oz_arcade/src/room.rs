//! Playing together, straight from one computer to another - or alone, which is hosting with
//! nobody else in the room. A game never asks which: it [`Room::say`]s what its player did,
//! the host [`Room::hear`]s it, [`Room::tell`]s everyone what came of it, and
//! [`Room::publish`]es all it knows a few times a second.

use crate::{
    game::game,
    save::{Settings, clean_name},
};
use bevy::prelude::*;
use oz_net::{
    ClientEvent, HostEvent, PeerId,
    lan::{Beacon, Finder, Found},
    meet::{Attempt, Lobby, Progress},
    rendezvous::Boards,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::HashMap, time::Duration};

/// How often a body and the shared world are sent, and how far behind others are shown.
const POSE_EVERY: f64 = 1.0 / 30.0;
const WORLD_EVERY: f64 = 1.0 / 12.0;
const BEHIND: f64 = 0.1;
/// Not a word for this long: a guest tries to get back in, and later the host gives them up.
const LOST: Duration = Duration::from_secs(8);
const GIVEN_UP: Duration = Duration::from_secs(14);
/// How long a guest keeps trying after a line broke.
const MENDING: f32 = 40.0;
/// The same when the host said goodbye: they may only have opened the room anew.
const AFTER_GOODBYE: f32 = 12.0;
const TALK_KEPT: usize = 40;
const LONGEST_LINE: usize = 90;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub id: u8,
    pub name: String,
    pub color: u8,
    pub ready: bool,
    /// False while their line is broken.
    pub here: bool,
    /// Milliseconds there and back.
    pub ping: u16,
}

/// What everyone in the room knows about it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Shared {
    seats: Vec<Seat>,
    setup: Vec<u8>,
    round: u32,
    playing: bool,
    /// When this round began, by the host's clock.
    started: f64,
}

#[derive(Serialize, Deserialize)]
enum Up {
    Hello { version: u16, name: String, color: u8, token: u64 },
    Ready(bool),
    Suit(String, u8),
    Say(u32, Vec<u8>),
    Pose(f64, Vec<u8>),
    Talk(String),
    Ping(f64),
}

#[derive(Serialize, Deserialize)]
enum Down {
    Welcome(u8),
    No(String),
    Room(Shared),
    Told(u32, Vec<u8>),
    World(u32, f64, Vec<u8>),
    Poses(Vec<(u8, f64, Vec<u8>)>),
    Talk(u8, String),
    Pong(f64, f64),
}

// (There is only ever one of these.)
#[allow(clippy::large_enum_variant)]
#[derive(Default)]
enum Line {
    #[default]
    Alone,
    Host {
        lobby: Lobby<Up, Down>,
        beacon: Option<Beacon>,
        guests: HashMap<PeerId, (u8, u64)>,
    },
    Joining(Box<Attempt<Down, Up>>),
    Guest(Box<Attempt<Down, Up>>),
}

/// Can be shown between two moments.
pub trait Blend: Clone {
    fn blend(&self, to: &Self, k: f32) -> Self;
}

#[derive(Resource, Default)]
pub struct Room {
    line: Line,
    shared: Shared,
    pub me: u8,
    /// This machine's idea of the host's clock.
    clock: f64,
    known: bool,
    heard: Vec<(u8, Vec<u8>)>,
    told: Vec<Vec<u8>>,
    world: Option<(f64, Vec<u8>)>,
    poses: HashMap<u8, Vec<(f64, Vec<u8>)>>,
    posed: f64,
    spread: f64,
    published: f64,
    pinged: f64,
    dirty: bool,
    /// Alone and in a menu: the clock stands still.
    pub paused: bool,
    /// Who said what, and how long ago.
    pub talk: Vec<(String, String, f32)>,
    /// Something to tell the player.
    pub note: Option<String>,
    target: String,
    mending: f32,
    /// The line that broke: if the network comes back soon, it goes on as if nothing had been.
    old: Option<Box<Attempt<Down, Up>>>,
    /// Where the host was: tried first, before anybody is asked.
    last_seen: Option<std::net::SocketAddr>,
    retry: f32,
    finder: Option<Finder>,
    pub found: Vec<Found>,
    token: u64,
    tokens: HashMap<u8, u64>,
}

/// This color, or the next that nobody else wears.
fn free_color(seats: &[Seat], id: u8, want: u8) -> u8 {
    let n = game().colors.len().max(1) as u8;
    (0..n).map(|k| (want % n + k) % n).find(|c| !seats.iter().any(|s| s.id != id && s.color % n == *c)).unwrap_or(want)
}

fn pack<T: Serialize>(v: &T) -> Vec<u8> {
    bincode::serialize(v).unwrap_or_default()
}

impl Room {
    // ---- What games use -----------------------------------------------------------------

    /// This machine runs what is shared.
    pub fn hosting(&self) -> bool {
        matches!(self.line, Line::Alone | Line::Host { .. })
    }
    pub fn online(&self) -> bool {
        !matches!(self.line, Line::Alone)
    }
    pub fn joining(&self) -> bool {
        matches!(self.line, Line::Joining(_))
    }
    pub fn seats(&self) -> &[Seat] {
        &self.shared.seats
    }
    pub fn seat(&self, id: u8) -> Option<&Seat> {
        self.shared.seats.iter().find(|s| s.id == id)
    }
    /// Those whose line holds, me too.
    pub fn here(&self) -> impl Iterator<Item = u8> {
        self.shared.seats.iter().filter(|s| s.here).map(|s| s.id)
    }
    pub fn name(&self, id: u8) -> String {
        self.seat(id).map_or_else(|| "SOMEONE".into(), |s| s.name.clone())
    }
    pub fn color(&self, id: u8) -> Vec3 {
        let colors = game().colors;
        // (Before a room is opened there are no seats: the first color.)
        colors[self.seat(id).map_or(0, |s| s.color as usize) % colors.len().max(1)]
    }
    /// Goes up with every start; a game sets everything out anew when it changes.
    pub fn round(&self) -> u32 {
        self.shared.round
    }
    pub fn playing(&self) -> bool {
        self.shared.playing
    }
    /// Seconds since this round began, the same for everybody. Below zero: not yet.
    pub fn time(&self) -> f64 {
        self.clock - self.shared.started
    }

    /// Something my player did that others must know.
    pub fn say<T: Serialize>(&mut self, what: &T) {
        let bytes = pack(what);
        match &mut self.line {
            Line::Guest(g) => g.client.send(&Up::Say(self.shared.round, bytes)),
            Line::Joining(_) => {}
            _ => self.heard.push((self.me, bytes)),
        }
    }
    /// The host: what players said since last time.
    pub fn hear<T: DeserializeOwned>(&mut self) -> Vec<(u8, T)> {
        self.heard.drain(..).filter_map(|(id, b)| Some((id, bincode::deserialize(&b).ok()?))).collect()
    }
    /// The host: to everyone, me too.
    pub fn tell<T: Serialize>(&mut self, what: &T) {
        let bytes = pack(what);
        if let Line::Host { lobby, .. } = &mut self.line {
            // (First which round it is: what is told of one that nobody has heard of is thrown away.)
            if std::mem::take(&mut self.dirty) {
                lobby.host.broadcast(&Down::Room(self.shared.clone()));
            }
            lobby.host.broadcast(&Down::Told(self.shared.round, bytes.clone()));
        }
        self.told.push(bytes);
    }
    pub fn news<T: DeserializeOwned>(&mut self) -> Vec<T> {
        self.told.drain(..).filter_map(|b| bincode::deserialize(&b).ok()).collect()
    }
    /// Where my player is. Call every frame; it is sent as often as it needs to be.
    pub fn pose<T: Serialize>(&mut self, what: &T) {
        if self.clock - self.posed < POSE_EVERY || matches!(self.line, Line::Alone) {
            return;
        }
        self.posed = self.clock;
        let bytes = pack(what);
        match &mut self.line {
            Line::Guest(g) => g.client.send_latest(&Up::Pose(self.clock, bytes)),
            Line::Host { .. } => keep(&mut self.poses, self.me, self.clock, bytes),
            _ => {}
        }
    }
    /// The last that each of the others sent with [`Room::pose`], as it came.
    pub fn newest<T: DeserializeOwned>(&self) -> Vec<(u8, T)> {
        let mut out: Vec<(u8, T)> = self.here().filter(|id| *id != self.me).filter_map(|id| Some((id, bincode::deserialize(&self.poses.get(&id)?.last()?.1).ok()?))).collect();
        out.sort_by_key(|(id, _)| *id);
        out
    }
    /// Everyone else, smoothed.
    pub fn others<T: Blend + DeserializeOwned>(&self) -> Vec<(u8, T)> {
        let at = self.clock - BEHIND;
        let mut out: Vec<(u8, T)> = Vec::new();
        for id in self.here().filter(|id| *id != self.me) {
            let Some(line) = self.poses.get(&id) else { continue };
            let after = line.iter().position(|(t, _)| *t >= at).unwrap_or(line.len());
            let read = |i: usize| bincode::deserialize::<T>(&line[i].1).ok();
            let pose = match (after.checked_sub(1), after < line.len()) {
                (Some(a), true) => match (read(a), read(after)) {
                    (Some(from), Some(to)) => {
                        let (t0, t1) = (line[a].0, line[after].0);
                        Some(from.blend(&to, ((at - t0) / (t1 - t0).max(1e-6)) as f32))
                    }
                    _ => None,
                },
                (Some(a), false) => read(a),
                (None, true) => read(after),
                (None, false) => None,
            };
            out.extend(pose.map(|p| (id, p)));
        }
        out.sort_by_key(|(id, _)| *id);
        out
    }
    /// The host: all there is to know. Asked for only when it is time to send it.
    pub fn publish<T: Serialize>(&mut self, all: impl FnOnce() -> T) {
        if self.clock - self.published < WORLD_EVERY {
            return;
        }
        self.published = self.clock;
        if let Line::Host { lobby, guests, .. } = &mut self.line
            && !guests.is_empty()
        {
            lobby.host.broadcast_latest(&Down::World(self.shared.round, self.clock, pack(&all())));
        }
    }
    /// A guest: the newest of those, once each, and how old it is.
    pub fn learn<T: DeserializeOwned>(&mut self) -> Option<(f32, T)> {
        let (t, bytes) = self.world.take()?;
        Some(((self.clock - t).max(0.0) as f32, bincode::deserialize(&bytes).ok()?))
    }

    // ---- What the menus use -------------------------------------------------------------

    /// Alone in a room, or first in one that friends can join.
    fn sit_down(&mut self, settings: &Settings) {
        self.shared = Shared { round: self.shared.round, seats: vec![Seat { id: 0, name: settings.shown_name(), color: settings.color, ready: false, here: true, ping: 0 }], ..default() };
        self.me = 0;
        self.known = true;
        self.token = settings.token;
        self.poses.clear();
        self.talk.clear();
        self.mending = 0.0;
        self.forget();
    }

    fn forget(&mut self) {
        self.heard.clear();
        self.told.clear();
        self.world = None;
    }

    pub fn alone(&mut self, settings: &Settings) {
        self.line = Line::Alone;
        (self.old, self.mending) = (None, 0.0);
        self.sit_down(settings);
    }

    /// `local`: only this computer (tests).
    pub fn open(&mut self, settings: &mut Settings, local: bool) -> bool {
        self.line = Line::Alone;
        (self.old, self.mending) = (None, 0.0);
        let boards = (!local).then(Boards::chosen);
        match Lobby::open_as(game().port, boards, Some(&settings.room_code).filter(|c| !c.is_empty()).map(|c| c.as_str())) {
            Ok(lobby) => {
                if let Some(code) = lobby.code() {
                    settings.room_code = code.into();
                }
                self.line = Line::Host { lobby, beacon: (!local).then(|| Beacon::bind_for(game().id)).flatten(), guests: default() };
                self.sit_down(settings);
                true
            }
            Err(_) => {
                self.note = Some("COULD NOT OPEN A ROOM ON THIS COMPUTER".into());
                self.sit_down(settings);
                false
            }
        }
    }

    pub fn join(&mut self, target: &str, settings: &mut Settings) {
        self.forget();
        (self.old, self.mending) = (None, 0.0);
        self.known = false;
        self.token = settings.token;
        self.target = target.trim().into();
        match Attempt::join(&self.target, Boards::chosen()) {
            Ok(attempt) => {
                self.line = Line::Joining(Box::new(attempt));
                settings.last_room = self.target.clone();
            }
            Err(_) => self.note = Some("THAT IS NOT A CODE OR AN ADDRESS".into()),
        }
    }

    pub fn code(&self) -> Option<&str> {
        match &self.line {
            Line::Host { lobby, .. } => lobby.code(),
            Line::Guest(_) | Line::Joining(_) => Some(&self.target),
            Line::Alone => None,
        }
    }
    pub fn port(&self) -> Option<u16> {
        match &self.line {
            Line::Host { lobby, .. } => Some(lobby.port()),
            _ => None,
        }
    }
    /// How joining gets on.
    pub fn progress(&self) -> Option<&'static str> {
        match &self.line {
            Line::Joining(a) => Some(match a.progress() {
                Progress::LookingUp => "LOOKING FOR THE ROOM...",
                Progress::Connecting => "FOUND IT. GETTING THROUGH...",
                Progress::Connected => "COMING IN...",
                Progress::Failed(why) => why,
            }),
            _ if self.mending > 0.0 => Some("THE LINE BROKE. MENDING IT..."),
            _ => None,
        }
    }
    pub fn look_around(&mut self) {
        self.found.clear();
        self.finder = Finder::start_for(game().id).ok();
    }
    pub fn leave(&mut self) {
        self.line = Line::Alone;
        self.shared.playing = false;
        self.shared.seats.clear();
        self.mending = 0.0;
        self.old = None;
        self.forget();
    }
    /// The host changed what will be played. Everyone has to be ready anew.
    pub fn set_up(&mut self, setup: Vec<u8>) {
        if self.shared.setup != setup {
            self.shared.setup = setup;
            self.dirty = true;
        }
    }
    pub fn setup(&self) -> &[u8] {
        &self.shared.setup
    }
    pub fn ready(&mut self, yes: bool) {
        let me = self.me;
        if let Line::Guest(g) = &mut self.line {
            g.client.send(&Up::Ready(yes));
        } else if let Some(s) = self.shared.seats.iter_mut().find(|s| s.id == me) {
            s.ready = yes;
            self.dirty = true;
        }
    }
    pub fn am_ready(&self) -> bool {
        self.seat(self.me).is_some_and(|s| s.ready)
    }
    /// Everyone else said they are.
    pub fn all_ready(&self) -> bool {
        self.shared.seats.iter().filter(|s| s.here && s.id != self.me).all(|s| s.ready)
    }
    pub fn dress(&mut self, settings: &Settings) {
        let me = self.me;
        if let Line::Guest(g) = &mut self.line {
            g.client.send(&Up::Suit(settings.shown_name(), settings.color));
        } else if let Some(s) = self.shared.seats.iter_mut().find(|s| s.id == me) {
            (s.name, s.color) = (settings.shown_name(), settings.color);
            self.dirty = true;
        }
    }
    /// The host: begin, so many seconds from now.
    pub fn start(&mut self, wait: f64) {
        self.forget();
        self.shared.seats.retain(|s| s.here);
        self.shared.round += 1;
        self.shared.playing = true;
        self.shared.started = self.clock + wait;
        self.published = 0.0;
        self.dirty = true;
        self.paused = false;
    }
    /// The host: back to the room, everybody.
    pub fn finish(&mut self) {
        self.shared.playing = false;
        self.shared.seats.retain(|s| s.here);
        for s in &mut self.shared.seats {
            s.ready = false;
        }
        self.dirty = true;
    }
    /// The host: sends somebody out of the room.
    pub fn send_away(&mut self, id: u8) {
        if let Line::Host { lobby, guests, .. } = &mut self.line {
            let theirs: Vec<PeerId> = guests.iter().filter(|(_, g)| g.0 == id).map(|(p, _)| *p).collect();
            for peer in theirs {
                lobby.host.send(peer, &Down::No("THE HOST SENT YOU OUT OF THE ROOM".into()));
                lobby.host.kick(peer);
                guests.remove(&peer);
            }
            self.shared.seats.retain(|s| s.id != id || s.id == self.me);
            self.poses.remove(&id);
            self.dirty = true;
        }
    }
    pub fn chat(&mut self, text: &str) {
        let text: String = text.trim().chars().filter(|c| !c.is_control()).take(LONGEST_LINE).collect();
        if text.is_empty() {
            return;
        }
        if let Line::Guest(g) = &mut self.line {
            g.client.send(&Up::Talk(text));
        } else {
            self.relay(self.me, text);
        }
    }
    fn relay(&mut self, from: u8, text: String) {
        if let Line::Host { lobby, .. } = &mut self.line {
            lobby.host.broadcast(&Down::Talk(from, text.clone()));
        }
        let name = self.name(from);
        self.said(name, text);
    }
    fn said(&mut self, name: String, text: String) {
        self.talk.push((name, text, 0.0));
        if self.talk.len() > TALK_KEPT {
            self.talk.remove(0);
        }
    }

    // ---- Every frame --------------------------------------------------------------------

    pub fn poll(&mut self, dt: f32, settings: &Settings) {
        if !(self.paused && matches!(self.line, Line::Alone)) {
            self.clock += dt as f64;
        }
        self.talk.iter_mut().for_each(|t| t.2 += dt);
        if let Some(finder) = &mut self.finder {
            let more = finder.poll();
            self.found = finder.found.clone();
            if !more {
                self.finder = None;
            }
        }
        match std::mem::take(&mut self.line) {
            Line::Alone => {}
            Line::Host { lobby, beacon, guests } => self.poll_host(lobby, beacon, guests),
            Line::Joining(attempt) => self.poll_joining(attempt, settings),
            Line::Guest(attempt) => self.poll_guest(attempt),
        }
        // A line that broke in the middle of things.
        if self.mending > 0.0 {
            // (Trying counts too, or a room that is gone would be looked for for minutes.)
            self.mending -= dt;
            self.retry -= dt;
            if self.the_old_line_lives() {
                return;
            }
            if self.mending <= 0.0 {
                self.leave();
                self.note = Some("THE ROOM IS GONE".into());
            } else if self.retry <= 0.0 && matches!(self.line, Line::Alone) {
                self.retry = 10.0;
                if let Ok(mut a) = Attempt::join(&self.target, Boards::chosen()) {
                    a.client.add_candidates(self.last_seen.as_slice());
                    self.line = Line::Joining(Box::new(a));
                }
            }
        }
    }

    fn poll_host(&mut self, mut lobby: Lobby<Up, Down>, beacon: Option<Beacon>, mut guests: HashMap<PeerId, (u8, u64)>) {
        if let Some(b) = &beacon {
            b.poll(lobby.port(), &self.name(self.me), game().title, guests.len() as u8 + 1);
        }
        let mut talk = Vec::new();
        let mut gone = lobby.host.silent(GIVEN_UP);
        for event in lobby.poll() {
            match event {
                HostEvent::Connected(_) => {}
                HostEvent::Disconnected(peer) => gone.push(peer),
                HostEvent::Message(peer, Up::Hello { version, name, color, token }) => {
                    if version != game().version {
                        lobby.host.send(peer, &Down::No("YOU HAVE ANOTHER VERSION OF THE GAME".into()));
                        continue;
                    }
                    // Someone from before, or a free chair.
                    let old = self.tokens.iter().find(|(id, t)| **t == token && self.shared.seats.iter().any(|s| s.id == **id)).map(|(id, _)| *id);
                    if let Some(id) = old {
                        // (Their old line, if it is still there, is not to hear a word more.)
                        let before: Vec<PeerId> = guests.iter().filter(|(p, g)| g.0 == id && **p != peer).map(|(p, _)| *p).collect();
                        before.into_iter().for_each(|p| lobby.host.kick(p));
                        guests.retain(|_, g| g.0 != id);
                    }
                    let Some(id) = old.or_else(|| (0..game().most as u8).find(|id| self.seat(*id).is_none())) else {
                        lobby.host.send(peer, &Down::No("THE ROOM IS FULL".into()));
                        continue;
                    };
                    let mut name = clean_name(&name);
                    if name.is_empty() {
                        name = "PLAYER".into();
                    }
                    while self.shared.seats.iter().any(|s| s.id != id && s.name == name) {
                        name = format!("{} {}", name.chars().take(9).collect::<String>().trim_end(), id + 1);
                        if name.len() > 14 { break }
                    }
                    self.shared.seats.retain(|s| s.id != id);
                    let color = free_color(&self.shared.seats, id, color);
                    self.shared.seats.push(Seat { id, name, color, ready: false, here: true, ping: 0 });
                    self.shared.seats.sort_by_key(|s| s.id);
                    self.tokens.insert(id, token);
                    guests.insert(peer, (id, token));
                    lobby.host.send(peer, &Down::Welcome(id));
                    if old.is_none() {
                        talk.push((id, "IS HERE".to_string()));
                    }
                    self.dirty = true;
                }
                HostEvent::Message(peer, message) => {
                    let Some((id, _)) = guests.get(&peer).copied() else { continue };
                    match message {
                        Up::Say(round, bytes) if round == self.shared.round => self.heard.push((id, bytes)),
                        Up::Pose(t, bytes) => keep(&mut self.poses, id, t.min(self.clock + 0.5), bytes),
                        Up::Ping(sent) => lobby.host.send_latest(peer, &Down::Pong(sent, self.clock)),
                        Up::Talk(text) => talk.push((id, text.chars().take(LONGEST_LINE).collect::<String>())),
                        Up::Ready(yes) => {
                            if let Some(s) = self.shared.seats.iter_mut().find(|s| s.id == id) {
                                s.ready = yes;
                                self.dirty = true;
                            }
                        }
                        Up::Suit(name, color) => {
                            let color = free_color(&self.shared.seats, id, color);
                            if let Some(s) = self.shared.seats.iter_mut().find(|s| s.id == id) {
                                (s.name, s.color) = (clean_name(&name), color);
                                self.dirty = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        for peer in gone {
            if let Some((id, _)) = guests.remove(&peer) {
                lobby.host.kick(peer);
                self.said(self.name(id), "LEFT".into());
                self.poses.remove(&id);
                if self.shared.playing {
                    if let Some(s) = self.shared.seats.iter_mut().find(|s| s.id == id) {
                        s.here = false;
                    }
                } else {
                    self.shared.seats.retain(|s| s.id != id);
                }
                self.dirty = true;
            }
        }
        // Bodies go round, and once a second how good each line is.
        let spread = self.clock - self.spread > POSE_EVERY * 0.9;
        if self.clock - self.pinged > 1.0 {
            self.pinged = self.clock;
            for (peer, (id, _)) in &guests {
                let ms = lobby.host.round_trip(*peer).map_or(0, |d| d.as_millis().min(9_999) as u16);
                if let Some(s) = self.shared.seats.iter_mut().find(|s| s.id == *id)
                    && s.ping.abs_diff(ms) > 5
                {
                    s.ping = ms;
                    self.dirty = true;
                }
            }
        }
        if spread && !guests.is_empty() {
            self.spread = self.clock;
            let newest: Vec<_> = self.poses.iter().filter_map(|(id, l)| l.last().map(|(t, b)| (*id, *t, b.clone()))).collect();
            if !newest.is_empty() {
                lobby.host.broadcast_latest(&Down::Poses(newest));
            }
        }
        if std::mem::take(&mut self.dirty) {
            lobby.host.broadcast(&Down::Room(self.shared.clone()));
        }
        lobby.host.flush();
        self.line = Line::Host { lobby, beacon, guests };
        for (id, text) in talk {
            self.relay(id, text);
        }
    }

    fn poll_joining(&mut self, mut attempt: Box<Attempt<Down, Up>>, settings: &Settings) {
        let was = attempt.client.is_established();
        let mut events = attempt.poll().into_iter();
        while let Some(event) = events.next() {
            if let ClientEvent::Message(m) = event {
                match m {
                    Down::Welcome(id) => {
                        self.me = id;
                        self.old = None;
                        self.mending = 0.0;
                        self.pinged = 0.0;
                        self.poses.clear();
                        // (The room itself often comes in the same breath.)
                        self.guest(attempt, events.collect());
                        return;
                    }
                    Down::No(why) => {
                        self.leave();
                        self.note = Some(why);
                        return;
                    }
                    _ => {}
                }
            }
        }
        if !was && attempt.client.is_established() {
            attempt.client.send(&Up::Hello { version: game().version, name: settings.shown_name(), color: settings.color, token: self.token });
        }
        if let Progress::Failed(why) = attempt.progress() {
            if self.mending <= 0.0 {
                self.note = Some(why.into());
                self.leave();
            }
            return;
        }
        attempt.client.flush();
        self.line = Line::Joining(attempt);
    }

    fn the_old_line_lives(&mut self) -> bool {
        if matches!(&self.line, Line::Joining(new) if new.client.is_established()) {
            // (The host has given our chair to the new one already.)
            return false;
        }
        let Some(mut old) = self.old.take() else { return false };
        let events = old.poll();
        if events.iter().any(|e| matches!(e, ClientEvent::Disconnected)) || !old.client.is_connected() {
            // (The host has given us up. We need a new one.)
            return false;
        }
        if old.client.silent_for() < LOST {
            self.mending = 0.0;
            self.guest(old, events);
            return true;
        }
        self.old = Some(old);
        false
    }

    fn poll_guest(&mut self, mut attempt: Box<Attempt<Down, Up>>) {
        let events = attempt.poll();
        self.guest(attempt, events);
    }

    fn guest(&mut self, mut attempt: Box<Attempt<Down, Up>>, events: Vec<ClientEvent<Down>>) {
        let mut broken = attempt.client.silent_for() > LOST;
        let mut patience = MENDING;
        for event in events {
            let message = match event {
                ClientEvent::Message(m) => m,
                ClientEvent::Disconnected => {
                    (broken, patience) = (true, AFTER_GOODBYE);
                    continue;
                }
            };
            match message {
                Down::Room(shared) => {
                    if shared.round != self.shared.round {
                        self.forget();
                    }
                    self.shared = shared;
                }
                Down::Told(round, bytes) if round == self.shared.round => self.told.push(bytes),
                Down::World(round, t, bytes) if round == self.shared.round => self.world = Some((t, bytes)),
                Down::Poses(all) => {
                    for (id, t, bytes) in all {
                        keep(&mut self.poses, id, t, bytes);
                    }
                }
                Down::Talk(id, text) => self.said(self.name(id), text),
                Down::Pong(sent, now) => {
                    let trip = (self.clock - sent).max(0.0);
                    let off = now + trip * 0.5 - self.clock;
                    // (Small corrections are eased in, so nothing in flight jumps.)
                    if !self.known || off.abs() > 0.25 {
                        self.clock += off;
                        self.known = true;
                    } else {
                        self.clock += off * 0.1;
                    }
                }
                Down::No(why) => {
                    self.leave();
                    self.note = Some(why);
                    return;
                }
                _ => {}
            }
        }
        if broken {
            self.mending = patience;
            self.retry = 0.5;
            self.line = Line::Alone;
            self.last_seen = attempt.client.host_addr();
            self.old = attempt.client.is_connected().then_some(attempt);
            return;
        }
        if (self.clock - self.pinged).abs() > if self.known { 0.5 } else { 0.1 } {
            self.pinged = self.clock;
            attempt.client.send_latest(&Up::Ping(self.clock));
        }
        attempt.client.flush();
        self.line = Line::Guest(attempt);
    }

    /// The clock is right (a guest needs a moment to find out).
    pub fn settled(&self) -> bool {
        self.known
    }
    pub fn mending(&self) -> bool {
        self.mending > 0.0
    }
}

fn keep(poses: &mut HashMap<u8, Vec<(f64, Vec<u8>)>>, id: u8, t: f64, bytes: Vec<u8>) {
    let line = poses.entry(id).or_default();
    if line.last().is_none_or(|(last, _)| *last < t || *last > t + 1.0) {
        if line.last().is_some_and(|(last, _)| *last > t) {
            line.clear();
        }
        line.push((t, bytes));
        if line.len() > 24 {
            line.remove(0);
        }
    }
}

pub fn poll(mut room: ResMut<Room>, settings: Res<Settings>, time: Res<Time<Real>>) {
    room.poll(time.delta_secs().min(0.25), &settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Blend for f32 {
        fn blend(&self, to: &f32, k: f32) -> f32 {
            self + (to - self) * k
        }
    }

    #[track_caller]
    fn run(host: &mut Room, guest: &mut Room, s: &Settings, until: impl Fn(&Room, &Room) -> bool) {
        for _ in 0..4000 {
            host.poll(0.002, s);
            guest.poll(0.002, s);
            if until(host, guest) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("never happened: {:?} {:?} known {} note {:?} {:?}", host.shared, guest.shared, guest.known, guest.note, guest.progress());
    }

    #[test]
    fn two_play_a_round_and_a_broken_line_mends() {
        let (mut a, mut b) = (Settings::fresh(), Settings::fresh());
        (a.name, b.name) = ("ANNA".into(), "ANNA".into());
        let (mut host, mut guest) = (Room::default(), Room::default());
        assert!(host.open(&mut a, true));
        // (So that the two clocks have nothing in common.)
        host.clock = 500.0;
        host.set_up(vec![7]);
        guest.join(&format!("127.0.0.1:{}", host.port().unwrap()), &mut b);
        run(&mut host, &mut guest, &b, |h, g| h.seats().len() == 2 && g.seats().len() == 2 && g.known);
        assert_eq!((guest.me, guest.setup()), (1, &[7][..]));
        assert_ne!(host.name(0), host.name(1), "told apart");
        guest.ready(true);
        run(&mut host, &mut guest, &b, |h, _| h.all_ready());
        // What is told in the breath of the start is not lost.
        host.start(0.0);
        host.tell(&40u32);
        run(&mut host, &mut guest, &b, |_, g| g.playing() && !g.told.is_empty());
        assert_eq!(guest.news::<u32>(), vec![40]);
        assert!((host.time() - guest.time()).abs() < 0.05, "{} {}", host.time(), guest.time());
        guest.say(&41u32);
        run(&mut host, &mut guest, &b, |h, _| !h.heard.is_empty());
        assert_eq!(host.hear::<u32>(), vec![(1, 41)]);
        host.tell(&42u32);
        host.published = 0.0;
        host.publish(|| 3.5f32);
        run(&mut host, &mut guest, &b, |_, g| !g.told.is_empty() && g.world.is_some());
        assert_eq!((guest.news::<u32>(), guest.learn::<f32>().unwrap().1), (vec![42], 3.5));
        for _ in 0..200 {
            let t = guest.time() as f32;
            guest.pose(&t);
            host.poll(0.002, &a);
            guest.poll(0.002, &b);
            std::thread::sleep(Duration::from_millis(2));
        }
        let seen = host.others::<f32>();
        assert!(seen.len() == 1 && (seen[0].1 as f64 - (host.time() - BEHIND)).abs() < 0.08, "{seen:?} at {}", host.time());
        // The guest's computer loses the line in the middle of it and finds its own chair again.
        guest.line = Line::Alone;
        guest.mending = MENDING;
        guest.retry = 0.0;
        run(&mut host, &mut guest, &b, |h, g| matches!(g.line, Line::Guest(_)) && h.seats().iter().all(|s| s.here) && g.playing());
        assert_eq!((guest.me, host.seats().len()), (1, 2));
        host.finish();
        run(&mut host, &mut guest, &b, |_, g| !g.playing());
        // The host goes: the guest is told soon, however long looking for somebody takes.
        host.leave();
        let mut seconds = 0.0;
        while guest.note.is_none() && seconds < 60.0 {
            guest.poll(0.1, &b);
            seconds += 0.1;
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(guest.note.is_some() && seconds < AFTER_GOODBYE + 5.0, "{seconds} {:?}", guest.note);
    }

    #[test]
    fn alone_is_hosting() {
        let s = Settings::fresh();
        let mut room = Room::default();
        room.alone(&s);
        room.start(1.0);
        room.say(&1u8);
        assert_eq!(room.hear::<u8>(), vec![(0, 1)]);
        room.tell(&2u8);
        assert_eq!(room.news::<u8>(), vec![2]);
        room.poll(0.5, &s);
        assert_eq!(room.time(), -0.5);
        room.paused = true;
        room.poll(0.5, &s);
        assert_eq!(room.time(), -0.5);
    }
}
