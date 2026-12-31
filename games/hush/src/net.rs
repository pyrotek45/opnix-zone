//! Friends, over the shared online system (`oz_net::meet`): a door with a code on it, and
//! somebody knocking. What is said through it is [`crate::sim::far`]'s business.

use crate::sim::{
    Game, Input,
    far::{Guest, Hosting, Up, Word},
    save::Save,
};
use oz_net::{
    ClientEvent, DEFAULT_PORT, HostEvent, PeerId,
    lan::{Beacon, Finder},
    meet::{Attempt, Lobby, Progress},
    rendezvous::{Boards, pretty_code},
};
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Both sides must have been built from rules that say the same things.
pub const VERSION: u32 = 15;
/// Seconds without a word before a line is called quiet. Something is said four times in each.
const QUIET: f32 = 1.5;
/// And before it is given up: by the host, who then has an empty seat, and by a guest, who
/// then knocks again.
const GONE: f32 = 12.0;
const DEAD: f32 = 8.0;
/// How this game is known among the others that answer on a home network.
const GAME: &str = "HUSH";

#[derive(Serialize, Deserialize)]
pub enum Says {
    /// The version comes first and is never moved, so that any two builds can at least
    /// tell each other apart.
    Hello { version: u32, save: Vec<u8> },
    Up(Up),
}

#[derive(Serialize, Deserialize)]
pub enum Hears {
    /// On a vigil, with who they are for as long as it lasts.
    Welcome { version: u32, id: u8, host: String, vigil: Option<Box<Save>> },
    No(String),
    Word(Word),
}

/// The host's door.
pub struct Door {
    lobby: Lobby<Says, Hears>,
    beacon: Option<Beacon>,
    hosting: Hosting,
    seats: Vec<(PeerId, u8)>,
    /// Turned away, and let go once they have been told why.
    leaving: Vec<(PeerId, Instant)>,
    inbox: Vec<(u8, Up)>,
    born: Instant,
}

impl Door {
    pub fn open(boards: Option<Boards>) -> std::io::Result<Self> {
        let home = boards.is_none();
        Ok(Self {
            lobby: Lobby::open(if home { 0 } else { DEFAULT_PORT }, boards)?, beacon: if home { None } else { Beacon::bind() }, hosting: Hosting::default(), seats: Vec::new(), leaving: Vec::new(), inbox: Vec::new(), born: Instant::now(),
        })
    }

    pub fn code(&self) -> Option<String> {
        self.lobby.code().map(pretty_code)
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
    pub fn pings(&self) -> Vec<(u8, u32)> {
        self.seats.iter().map(|(peer, id)| (*id, self.lobby.host.round_trip(*peer).map_or(0, |t| t.as_millis() as u32))).collect()
    }

    pub fn send_home(&mut self, game: &mut Game, id: u8) {
        if let Some((peer, _)) = self.seats.iter().find(|(_, i)| *i == id).copied() {
            self.lobby.host.send(peer, &Hears::No("THEY SENT YOU HOME.".into()));
            self.leaving.push((peer, Instant::now()));
            let who = game.others.iter().find(|o| o.id == id).map(|o| (o.save.name.clone(), o.save.seed));
            self.stand(game, peer);
            if let Some((name, seed)) = who {
                game.is_not_missed(&name, seed);
            }
        }
    }

    fn stand(&mut self, game: &mut Game, peer: PeerId) {
        if let Some(n) = self.seats.iter().position(|(p, _)| *p == peer) {
            let (_, id) = self.seats.remove(n);
            self.inbox.retain(|(i, _)| *i != id);
            self.hosting.part(game, id);
        }
    }

    /// The seat of the same delver, when the line it was on has gone silent: they fell off, and
    /// are at the door again before anyone noticed.
    fn ghost(&self, game: &Game, save: &Save) -> Option<PeerId> {
        self.seats.iter().find(|(peer, id)| {
            let same = game.others.iter().any(|o| o.id == *id && o.save.name == save.name && o.save.seed == save.seed);
            same && self.lobby.host.silent_for(*peer).is_none_or(|t| t.as_secs_f32() > QUIET)
        }).map(|(peer, _)| *peer)
    }

    /// Hears what came. Once a frame, before any steps.
    pub fn poll(&mut self, game: &mut Game) {
        for event in self.lobby.poll() {
            match event {
                HostEvent::Connected(_) => {}
                HostEvent::Disconnected(peer) => self.stand(game, peer),
                HostEvent::Message(peer, Says::Hello { version, save }) => {
                    let said = if version != VERSION {
                        Err("YOUR TWO GAMES ARE NOT THE SAME VERSION. BOTH NEED THE NEWEST.")
                    } else if self.seats.iter().any(|(p, _)| *p == peer) {
                        continue;
                    } else {
                        match bincode::deserialize::<Save>(&save).ok().filter(Save::is_whole) {
                            None => Err("THEIR BOOK COULD NOT READ YOUR DELVER."),
                            Some(save) => {
                                if let Some(old) = self.ghost(game, &save) {
                                    self.stand(game, old);
                                    self.lobby.host.kick(old);
                                }
                                game.admits(save).and_then(|save| self.hosting.welcome(game, save).ok_or("THERE IS NO ROOM. FOUR IS ALL THE STAIR WILL TAKE."))
                            }
                        }
                    };
                    match said {
                        Ok(id) => {
                            let vigil = game.others.iter().find(|o| o.id == id && game.vigil.is_some()).map(|o| Box::new(o.save.clone()));
                            self.lobby.host.send(peer, &Hears::Welcome { version: VERSION, id, host: game.save.name.clone(), vigil });
                            self.seats.push((peer, id));
                        }
                        Err(why) => {
                            self.lobby.host.send(peer, &Hears::No(why.into()));
                            self.leaving.push((peer, Instant::now()));
                        }
                    }
                }
                HostEvent::Message(peer, Says::Up(up)) => {
                    if let Some((_, id)) = self.seats.iter().find(|(p, _)| *p == peer) {
                        self.inbox.push((*id, up));
                    }
                }
            }
        }
        let silent = |peer: &PeerId| self.lobby.host.silent_for(*peer).map_or(f32::MAX, |t| t.as_secs_f32());
        let gone: Vec<PeerId> = self.seats.iter().map(|(peer, _)| *peer).filter(|p| silent(p) > GONE).collect();
        for peer in gone {
            self.stand(game, peer);
            self.lobby.host.kick(peer);
        }
        game.hushed = self.seats.iter().filter(|(peer, _)| self.lobby.host.silent_for(*peer).is_some_and(|t| t.as_secs_f32() > QUIET)).map(|(_, id)| *id).collect();
        let lobby = &mut self.lobby;
        self.leaving.retain(|(peer, since)| {
            let go = since.elapsed().as_secs_f32() > 1.0;
            if go {
                lobby.host.kick(*peer);
            }
            !go
        });
        // (Nobody in the house is shown a door that will not open.)
        if let Some(beacon) = self.beacon.as_ref().filter(|_| !game.is_sealed()) {
            beacon.poll(lobby.port(), &game.save.name, GAME, self.seats.len() as u8 + 1);
        }
    }

    pub fn step(&mut self, game: &mut Game, input: &Input) {
        let now = self.born.elapsed().as_secs_f64();
        self.hosting.before(game, now);
        for (id, up) in std::mem::take(&mut self.inbox) {
            self.hosting.hear(game, id, up, now);
        }
        game.step(input);
        for (id, word, latest) in self.hosting.after(game) {
            let Some((peer, _)) = self.seats.iter().find(|(_, i)| *i == id) else { continue };
            let word = Hears::Word(word);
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
    save: Save,
    guest: Option<Guest>,
    pub host: String,
    /// It is a vigil they were let in to.
    vigil: bool,
    asked: bool,
    shut: Option<String>,
    /// The line went dead, which is not the same as being shown out.
    lost: bool,
    born: Instant,
}

impl Visit {
    /// `target` is a code, an invite, or an address.
    pub fn knock(target: &str, save: Save, boards: Boards) -> std::io::Result<Self> {
        Ok(Self { attempt: Attempt::join(target, boards)?, save, guest: None, host: String::new(), vigil: false, asked: false, shut: None, lost: false, born: Instant::now() })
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

    fn is_kept(&self) -> &'static str {
        if self.vigil { "HOW DEEP YOU CAME IS WRITTEN DOWN." } else { "WHAT YOU FOUND IS STILL YOURS." }
    }

    /// Whether it is worth knocking again at once.
    pub fn is_lost(&self) -> bool {
        self.lost
    }

    /// Hears what came. Gives the game to play in once they are let in.
    pub fn poll(&mut self) -> (Knock, Option<Game>) {
        let mut game = None;
        let now = self.born.elapsed().as_secs_f64();
        for event in self.attempt.poll() {
            match event {
                ClientEvent::Message(Hears::Welcome { version, id, host, vigil }) if version == VERSION && self.guest.is_none() => {
                    let (guest, new) = match vigil.filter(|run| run.is_whole()) {
                        Some(run) => Guest::on_vigil(self.save.clone(), *run, id),
                        None => Guest::new(self.save.clone(), id),
                    };
                    (self.guest, self.host, self.vigil, game) = (Some(guest), host, new.vigil.is_some(), Some(new));
                }
                ClientEvent::Message(Hears::Welcome { .. }) => {}
                ClientEvent::Message(Hears::No(why)) => self.shut = Some(why),
                ClientEvent::Message(Hears::Word(word)) => {
                    if let Some(guest) = &mut self.guest {
                        guest.hear(word, now);
                    }
                }
                ClientEvent::Disconnected => {
                    if self.shut.is_none() {
                        // Someone who leaves says so. A line that fails goes quiet first.
                        self.lost = self.guest.is_some() && self.silence() > QUIET;
                        self.shut = Some(if self.guest.is_some() { format!("{}'S LAMP WENT OUT. {}", self.host, self.is_kept()) } else { "NOBODY CAME TO THE DOOR.".into() });
                    }
                }
            }
        }
        if self.asked && self.shut.is_none() && self.silence() > DEAD {
            self.lost = self.guest.is_some();
            self.shut = Some(if self.lost { format!("NOTHING MORE IS HEARD FROM {}. {}", self.host, self.is_kept()) } else { "NOBODY CAME TO THE DOOR.".into() });
        }
        if let Some(why) = &self.shut {
            return (Knock::Shut(why.clone()), game);
        }
        if self.guest.is_some() {
            return (Knock::In, game);
        }
        let word = match self.attempt.progress() {
            Progress::Failed(why) => return (Knock::Shut(format!("{why}.")), None),
            Progress::LookingUp => "LOOKING FOR THAT DOOR...",
            Progress::Connecting => "KNOCKING...",
            Progress::Connected => {
                if !self.asked {
                    self.asked = true;
                    let save = bincode::serialize(&self.save).unwrap_or_default();
                    self.attempt.client.send(&Says::Hello { version: VERSION, save });
                }
                "SOMEBODY IS COMING..."
            }
        };
        (Knock::Waiting(word), None)
    }

    pub fn step(&mut self, game: &mut Game, input: &Input) {
        game.hushed = if self.silence() > QUIET { vec![0] } else { Vec::new() };
        let Some(guest) = &mut self.guest else { return };
        guest.step(game, input, self.born.elapsed().as_secs_f64());
        for (up, latest) in guest.said() {
            let says = Says::Up(up);
            if latest { self.attempt.client.send_latest(&says) } else { self.attempt.client.send(&says) }
        }
    }

    pub fn flush(&mut self) {
        self.attempt.client.flush();
    }

    /// Before they go: nothing that was on its way to them is lost.
    pub fn settle_up(&mut self, game: &mut Game) {
        if let Some(guest) = &mut self.guest {
            guest.settle_up(game);
        }
    }

    /// Their delver, with what they found, and their own story.
    pub fn keep(&self, game: &Game) -> Save {
        self.guest.as_ref().map_or_else(|| self.save.clone(), |g| g.save(game))
    }
    /// The floor is there to be stood on.
    pub fn is_ready(&self) -> bool {
        self.guest.as_ref().is_some_and(|g| g.ready)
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
        if self.asked.is_none_or(|t| t.elapsed().as_secs_f32() > 2.5) {
            self.finder = Finder::start().ok();
            self.asked = Some(Instant::now());
        }
        if let Some(finder) = &mut self.finder
            && !finder.poll()
        {
            self.doors = finder.found.iter().filter(|f| f.mode == GAME).map(|f| (f.name.clone(), f.players, f.address.to_string())).collect();
            self.finder = None;
        }
    }
}
