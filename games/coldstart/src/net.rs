//! Friends, over the shared online system (`oz_net::meet`): a door with a code on it, and somebody
//! knocking. What is said through it is [`crate::sim::far`]'s business.

use crate::sim::{
    Game, Input,
    body::Life,
    far::{Begin, Hosting, Up, Visiting, Word},
    game::Who,
};
use oz_net::{
    small,
    ClientEvent, DEFAULT_PORT, HostEvent, PeerId,
    doorway::Reach,
    lan::{Beacon, Finder},
    meet::{Attempt, Lobby, Progress},
    rendezvous::{Boards, pretty_code},
};
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Both sides must have been built from rules that say the same things.
pub const VERSION: u32 = 12;
/// Seconds without a word before a line is called quiet.
const QUIET: f32 = 1.5;
/// And before it is given up: by the host, who then has an empty seat, and by a guest, who then
/// knocks again.
const GONE: f32 = 12.0;
const DEAD: f32 = 8.0;
/// Seconds somebody who is turned away has to hear why.
const HEARS_WHY: f32 = 1.0;
/// Seconds between two looks round the house for open doors.
const LOOKS: f32 = 2.5;
/// How this game is known among the others that answer on a home network.
const GAME: &str = "COLD START";

#[derive(Serialize, Deserialize)]
pub enum Says {
    /// The version comes first and is never moved, so that any two builds can at least tell each
    /// other apart.
    Hello { version: u32, life: Vec<u8> },
    /// An [`Up`], made small.
    Up(Vec<u8>),
}

#[derive(Serialize, Deserialize)]
pub enum Hears {
    Welcome { version: u32, host: String, begin: Begin },
    No(String),
    /// A [`Word`], made small.
    Word(Vec<u8>),
}

/// The door of whoever keeps the world.
pub struct Door {
    lobby: Lobby<Says, Hears>,
    beacon: Option<Beacon>,
    hosting: Hosting,
    seats: Vec<(PeerId, Who)>,
    /// Turned away, and let go once they have been told why.
    leaving: Vec<(PeerId, Instant)>,
    inbox: Vec<(Who, Up)>,
    /// Whose line has gone quiet.
    pub quiet: Vec<Who>,
}

impl Door {
    /// Bytes sent so far to all who are along.
    #[must_use]
    pub fn carried(&self) -> u64 { self.lobby.host.carried() }
    pub fn open(boards: Option<Boards>) -> std::io::Result<Self> {
        Self::open_as(boards, None)
    }
    /// The same under a code of before.
    pub fn open_as(boards: Option<Boards>, code: Option<&str>) -> std::io::Result<Self> {
        let home = boards.is_none();
        Ok(Self {
            lobby: Lobby::open_as(if home { 0 } else { DEFAULT_PORT }, boards, code)?, beacon: if home { None } else { Beacon::bind() }, hosting: Hosting::default(), seats: Vec::new(), leaving: Vec::new(), inbox: Vec::new(), quiet: Vec::new(),
        })
    }

    pub fn code(&self) -> Option<String> {
        self.lobby.code().map(pretty_code)
    }
    /// Whether friends elsewhere would find the code now.
    pub fn reach(&self) -> Reach {
        self.lobby.reach()
    }
    pub fn invite(&self) -> Option<String> {
        self.lobby.invite()
    }
    pub fn accept_reply(&mut self, text: &str) -> bool {
        self.lobby.accept_reply(text)
    }
    pub fn port(&self) -> u16 {
        self.lobby.port()
    }
    pub fn simulate_loss(&mut self, share: f32) {
        self.lobby.host.simulate_loss(share);
    }
    /// Milliseconds there and back to each guest.
    pub fn pings(&self) -> Vec<(Who, u32)> {
        self.seats.iter().map(|(peer, id)| (*id, self.lobby.host.round_trip(*peer).map_or(0, |t| t.as_millis() as u32))).collect()
    }

    pub fn send_home(&mut self, game: &mut Game, id: Who) {
        if let Some((peer, _)) = self.seats.iter().find(|(_, i)| *i == id).copied() {
            self.lobby.host.send(peer, &Hears::No("THEY SENT YOU HOME.".into()));
            self.leaving.push((peer, Instant::now()));
            self.stand(game, peer);
        }
    }
    /// Everybody goes home: the door is shut.
    pub fn shut(&mut self, game: &mut Game) {
        for (_, id) in self.seats.clone() { self.send_home(game, id) }
        self.flush();
    }

    fn stand(&mut self, game: &mut Game, peer: PeerId) {
        if let Some(n) = self.seats.iter().position(|(p, _)| *p == peer) {
            let (_, id) = self.seats.remove(n);
            self.inbox.retain(|(i, _)| *i != id);
            self.hosting.part(game, id);
        }
    }

    fn silent(&self, peer: PeerId) -> f32 {
        self.lobby.host.silent_for(peer).map_or(f32::MAX, |t| t.as_secs_f32())
    }

    /// Hears what came. Once a frame, before any steps.
    pub fn poll(&mut self, game: &mut Game) {
        for event in self.lobby.poll() {
            match event {
                HostEvent::Connected(_) => {}
                HostEvent::Disconnected(peer) => self.stand(game, peer),
                HostEvent::Message(peer, Says::Hello { version, life }) => {
                    if self.seats.iter().any(|(p, _)| *p == peer) { continue }
                    let said = if version != VERSION {
                        Err("YOUR TWO GAMES ARE NOT THE SAME VERSION. BOTH NEED THE NEWEST.")
                    } else {
                        match bincode::deserialize::<Life>(&life).ok().filter(Life::is_whole) {
                            None => Err("THEIR WORLD COULD NOT READ WHO YOU ARE."),
                            Some(life) => {
                                // The same one, whose line has gone silent, is at the door again.
                                let ghost = self.seats.iter().find(|(p, id)| game.name_of(*id) == life.name && self.silent(*p) > QUIET).map(|s| s.0);
                                if let Some(old) = ghost { self.stand(game, old); self.lobby.host.kick(old) }
                                self.hosting.welcome(game, &life).ok_or("THERE IS NO ROOM. FOUR IS ALL WHO CAN GO.")
                            }
                        }
                    };
                    match said {
                        Ok(who) => {
                            let begin = Begin { who, seed: game.places.world.seed, clock: game.clock, at: game.hero.at };
                            self.lobby.host.send(peer, &Hears::Welcome { version: VERSION, host: game.hero.life.name.clone(), begin });
                            self.seats.push((peer, who));
                        }
                        Err(why) => { self.lobby.host.send(peer, &Hears::No(why.into())); self.leaving.push((peer, Instant::now())) }
                    }
                }
                HostEvent::Message(peer, Says::Up(up)) => if let (Some((_, id)), Some(up)) = (self.seats.iter().find(|(p, _)| *p == peer), small::unpack::<Up>(&up)) { self.inbox.push((*id, up)) },
            }
        }
        let gone: Vec<PeerId> = self.seats.iter().map(|(peer, _)| *peer).filter(|p| self.silent(*p) > GONE).collect();
        for peer in gone { self.stand(game, peer); self.lobby.host.kick(peer) }
        self.quiet = self.seats.iter().filter(|(peer, _)| self.silent(*peer) > QUIET).map(|(_, id)| *id).collect();
        let lobby = &mut self.lobby;
        self.leaving.retain(|(peer, since)| {
            let go = since.elapsed().as_secs_f32() > HEARS_WHY;
            if go { lobby.host.kick(*peer) }
            !go
        });
        if let Some(beacon) = &self.beacon { beacon.poll(lobby.port(), &game.hero.life.name, GAME, self.seats.len() as u8 + 1) }
    }

    pub fn step(&mut self, game: &mut Game, input: &Input) {
        { let _part = oz_core::cost::part("  heard"); for (id, up) in std::mem::take(&mut self.inbox) { self.hosting.hear(game, id, up) } }
        game.step(input);
        let _part = oz_core::cost::part("  told");
        for (id, word, latest) in self.hosting.after(game) {
            let Some((peer, _)) = self.seats.iter().find(|(_, i)| *i == id) else { continue };
            let Some(word) = small::pack(&word).map(Hears::Word) else { continue };
            if latest { self.lobby.host.send_latest(*peer, &word) } else { self.lobby.host.send(*peer, &word) }
        }
    }

    /// Sends what the steps made. Once a frame, after them.
    pub fn flush(&mut self) {
        self.lobby.host.flush();
    }
}

/// How knocking goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Knock {
    Waiting(&'static str),
    In,
    Shut(String),
}

/// A guest, from the first knock until they go home.
pub struct Visit {
    attempt: Attempt<Hears, Says>,
    life: Life,
    visiting: Option<Visiting>,
    pub host: String,
    asked: bool,
    shut: Option<String>,
    lost: bool,
    waiting: Vec<Word>,
}

impl Visit {
    /// Bytes sent so far.
    #[must_use]
    pub fn carried(&self) -> u64 { self.attempt.client.carried() }
    /// `target` is a code, an invite, or an address.
    pub fn knock(target: &str, life: Life, boards: Boards) -> std::io::Result<Self> {
        Ok(Self { attempt: Attempt::join(target, boards)?, life, visiting: None, host: String::new(), asked: false, shut: None, lost: false, waiting: Vec::new() })
    }
    /// What to send back to whoever sent the invite.
    pub fn reply(&self) -> Option<String> {
        self.attempt.reply()
    }
    pub fn simulate_loss(&mut self, share: f32) {
        self.attempt.client.simulate_loss(share);
    }
    /// Seconds since anything was heard.
    pub fn silence(&self) -> f32 {
        self.attempt.client.silent_for().as_secs_f32()
    }
    pub fn is_quiet(&self) -> bool {
        self.silence() > QUIET
    }
    /// The line went dead, which is not the same as being shown out: worth knocking again at once.
    pub fn is_lost(&self) -> bool {
        self.lost
    }

    /// Hears what came. Gives the game to play in once they are let in.
    pub fn poll(&mut self) -> (Knock, Option<Game>) {
        let mut game = None;
        for event in self.attempt.poll() {
            match event {
                ClientEvent::Message(Hears::Welcome { version, host, begin }) if version == VERSION && self.visiting.is_none() => {
                    let mut g = Game::guest(begin.seed, begin.clock, begin.who, self.life.clone());
                    // Beside whoever let them in.
                    g.comes_beside(begin.at);
                    (self.visiting, self.host, game) = (Some(Visiting::default()), host, Some(g));
                }
                ClientEvent::Message(Hears::Welcome { .. }) => {}
                ClientEvent::Message(Hears::No(why)) => self.shut = Some(why),
                ClientEvent::Message(Hears::Word(word)) => self.waiting.extend(small::unpack::<Word>(&word)),
                ClientEvent::Disconnected => if self.shut.is_none() {
                    // Someone who leaves says so. A line that fails goes quiet first.
                    self.lost = self.visiting.is_some() && self.is_quiet();
                    self.shut = Some(if self.visiting.is_some() { format!("{} WENT HOME. WHAT YOU FOUND IS STILL YOURS.", self.host) } else { "NOBODY CAME TO THE DOOR.".into() });
                },
            }
        }
        if self.asked && self.shut.is_none() && self.silence() > DEAD {
            self.lost = self.visiting.is_some();
            self.shut = Some(if self.lost { format!("NOTHING MORE IS HEARD FROM {}. WHAT YOU FOUND IS STILL YOURS.", self.host) } else { "NOBODY CAME TO THE DOOR.".into() });
        }
        if let Some(why) = &self.shut { return (Knock::Shut(why.clone()), game) }
        if self.visiting.is_some() { return (Knock::In, game) }
        let word = match self.attempt.progress() {
            Progress::Failed(why) => return (Knock::Shut(if why.ends_with('?') { why.into() } else { format!("{why}.") }), None),
            Progress::LookingUp => "LOOKING FOR THEM...",
            Progress::Connecting => "KNOCKING...",
            Progress::Connected => {
                if !self.asked {
                    self.asked = true;
                    self.attempt.client.send(&Says::Hello { version: VERSION, life: bincode::serialize(&self.life).unwrap_or_default() });
                }
                "SOMEBODY IS COMING..."
            }
        };
        (Knock::Waiting(word), None)
    }

    pub fn step(&mut self, game: &mut Game, input: &Input) {
        let Some(v) = &mut self.visiting else { return };
        { let _part = oz_core::cost::part("  heard"); for w in self.waiting.drain(..) { v.hear(game, w) } }
        game.step(input);
        for (up, latest) in v.after(game) {
            let Some(says) = small::pack(&up).map(Says::Up) else { continue };
            if latest { self.attempt.client.send_latest(&says) } else { self.attempt.client.send(&says) }
        }
    }
    pub fn flush(&mut self) {
        self.attempt.client.flush();
    }
}

/// Doors in the same house. Asks again every few seconds.
#[derive(Default)]
pub struct Near {
    finder: Option<Finder>,
    asked: Option<Instant>,
    /// Whose, how many are in, and the address to knock at.
    pub doors: Vec<(String, u8, String)>,
}

impl Near {
    pub fn poll(&mut self) {
        if self.asked.is_none_or(|t| t.elapsed().as_secs_f32() > LOOKS) {
            self.finder = Finder::start().ok();
            self.asked = Some(Instant::now());
        }
        if let Some(finder) = &mut self.finder && !finder.poll() {
            self.doors = finder.found.iter().filter(|f| f.mode == GAME).map(|f| (f.name.clone(), f.players, f.address.to_string())).collect();
            self.finder = None;
        }
    }
}
