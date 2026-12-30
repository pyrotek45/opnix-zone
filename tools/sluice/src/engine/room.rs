//! The room: who is in it, what they share and say, and how they stay connected.
//!
//! Everybody is connected to everybody, and nobody is special. Whoever has been here longest keeps
//! the code findable; when they leave, the next one does, so a room lasts as long as anyone is
//! in it. Two who cannot reach each other (both behind strict routers) go through a third.
//!
//! One task ([`run`]) owns all of it and takes [`Note`]s from the interface, the network and the
//! downloads. The interface sees a [`View`] of it.

use super::{
    disk::{self, Sharer, Store, clean, clean_text},
    flow::{self, Hold, Link, Progress},
    line::{Open, Other, plain, probe},
    trust::{self, Caller, Code},
    words::{self, Bits, FileId, Known, Line, MAX_SAY, MAX_TEXT, Offer, PeerId, Profile, Say},
};
use oz_net::{
    doorway::{Doorway, Reach},
    lan::{Beacon, Finder, Found},
    meet::{read_invite, write_invite},
    rendezvous::Boards,
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    net::SocketAddr,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

/// What looks for us on the local network says this.
const GAME: &str = "sluice";
const PORT: u16 = 27_660;
const TICK: Duration = Duration::from_millis(40);
/// How often an address is tried, at first and later.
const TRY: Duration = Duration::from_millis(120);
const TRY_LATER: Duration = Duration::from_millis(1_000);
const EAGER: Duration = Duration::from_secs(8);
/// How long an address is tried, and one of a friend who dropped out.
const HOPE: Duration = Duration::from_secs(40);
const LOST_HOPE: Duration = Duration::from_secs(15 * 60);
const MOST_TARGETS: usize = 64;
/// Addresses that answer at about the same time are compared before one is dialed.
const COMPARE: Duration = Duration::from_millis(35);
/// How long to look for a room.
const LOOK: Duration = Duration::from_secs(90);
const MOST_PEOPLE: usize = 32;
const MOST_CARDS: usize = 5_000;
const MOST_LINES: usize = 500;
/// Wrong codes that are taken for typing mistakes; after that everyone waits their turn.
const FREE_GUESSES: u32 = 8;
const GUESS_WAIT: Duration = Duration::from_secs(4);
/// Someone hidden behind a third must be named again by them at least this often.
const RATE_EVERY: Duration = Duration::from_millis(250);
const TYPING: Duration = Duration::from_secs(3);

/// What the interface asks for.
#[derive(Debug, Clone)]
pub enum Cmd {
    /// Opens a room, a new one or one from before.
    Open(Option<Code>),
    /// A code, or a code with addresses (see [`Target`]).
    Join(Target),
    /// Asks a room on this network to be let in.
    Knock(SocketAddr),
    /// Lets the nth one at the door in, or not.
    Door(u64, bool),
    Leave,
    /// Shares files and folders, with everyone or one.
    Share(Vec<PathBuf>, Option<PeerId>),
    /// Takes something back.
    Unshare(FileId),
    Get(FileId),
    GetAll,
    Pause(FileId),
    /// Stops, and throws away what there is of it.
    Cancel(FileId),
    /// No longer shows something.
    Hide(FileId),
    Chat(String, Option<PeerId>),
    Heart(u128),
    Typing,
    Nudge(PeerId),
    Lock(bool),
    Setup(Setup),
}

/// What the player set, as far as it matters here.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub name: String,
    pub color: u8,
    pub downloads: PathBuf,
    /// Fetches everything that is shared, up to this size (0: not at all).
    pub auto: u64,
    /// Bytes a second, 0 for no limit.
    pub upload: u64,
    /// Rooms on this network can be seen and knocked at.
    pub nearby: bool,
    /// Codes may be looked up in the phone book nobody owns.
    pub lookup: bool,
    pub secret: [u8; 32],
    /// Stays within this machine: for tests.
    pub inside: bool,
}

/// Where a friend is.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub code: Code,
    /// Known already: nothing needs to be looked up.
    pub addrs: Vec<SocketAddr>,
}

impl Target {
    /// `K7Q-4MZ-P2XA`, or an invite: the same with addresses behind a slash. Surrounding words
    /// do no harm, so a whole pasted message will do.
    pub fn read(text: &str) -> Option<Self> {
        let one = |word: &str| {
            let (code, addrs) = word.split_once('/').map_or((word, None), |(c, a)| (c, Some(a)));
            Some(Self { code: Code::read(code)?, addrs: addrs.and_then(read_invite).unwrap_or_default() })
        };
        one(text.trim()).or_else(|| text.split_whitespace().filter(|w| w.contains('-')).find_map(one))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Phase {
    #[default]
    Out,
    /// Nobody found yet; for how many seconds.
    Looking(u32),
    /// Someone was found; getting through the routers.
    Connecting(u32),
    /// At a door, with digits that must be the same on the other side.
    Knocking(Option<u16>),
    In,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Me,
    /// On the same network.
    Near,
    Far,
    /// Through someone else.
    Through(PeerId),
    /// Gone without a word; may come back.
    Lost,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub id: PeerId,
    pub name: String,
    pub color: u8,
    pub way: Way,
    /// Milliseconds there and back.
    pub ping: u32,
    pub up: f32,
    pub down: f32,
    pub typing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Ours.
    Mine,
    New,
    /// Wanted, but nobody who has it is here.
    Waiting(f32),
    Getting(f32),
    Paused(f32),
    Failed(String),
    Done(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Card {
    pub offer: Arc<Offer>,
    pub state: State,
    /// How many could give it.
    pub sources: usize,
    /// Bytes a second and seconds left.
    pub speed: f32,
    pub left: f32,
    /// How many times it went out in full.
    pub sent: f32,
    /// Where it is on our disk, if it is there.
    pub place: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtDoor {
    pub id: u64,
    pub name: String,
    pub check: u16,
}

/// Everything there is to see.
#[derive(Debug, Clone, Default)]
pub struct View {
    pub phase: Phase,
    pub code: Option<Code>,
    /// The code with our addresses.
    pub invite: Option<String>,
    /// Whether friends elsewhere can find us by now.
    pub reach: Reach,
    pub locked: bool,
    pub people: Vec<Person>,
    pub cards: Vec<Card>,
    pub chat: Vec<Line>,
    /// How many hearts something has, and whether one is ours.
    pub hearts: HashMap<u128, (u32, bool)>,
    pub door: Vec<AtDoor>,
    pub nearby: Vec<Found>,
    pub up: f32,
    pub down: f32,
    /// Files being made ready to share.
    pub preparing: usize,
    /// Changes whenever anything but numbers did.
    pub change: u64,
}

/// Something that happened, to be heard and shown.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Entered,
    Joined(String),
    Left(String),
    Offered { name: String, by: String },
    Shared(String),
    Done { name: String, place: PathBuf },
    Trouble(String),
    Said { by: String, text: String },
    Nudged(String),
    Knocked(String),
}

/// Everything that reaches the room's task.
pub enum Note {
    Cmd(Cmd),
    Linked { id: PeerId, profile: Profile, addrs: Vec<SocketAddr>, line: quinn::Connection, streams: (quinn::SendStream, quinn::RecvStream) },
    NoLink { to: SocketAddr, why: String },
    AtDoor { name: String, check: u16, line: quinn::Connection, to: quinn::SendStream },
    Check(u16),
    Admitted(Result<Target, String>),
    Heard(PeerId, usize, Box<Say>),
    Gone(PeerId, usize, bool),
    Ready(Box<Result<Store, String>>, Option<PeerId>),
    Fetched(FileId, Box<Result<(PathBuf, Store), String>>),
    Changed(FileId),
    /// The end; answered once friends have been told.
    Quit(tokio::sync::oneshot::Sender<()>),
}

#[derive(Debug, Default)]
struct Meter {
    before: u64,
    rate: f32,
}

impl Meter {
    /// Smooth enough to read, quick enough to believe.
    fn take(&mut self, now: u64, seconds: f32) {
        let rate = now.saturating_sub(self.before) as f32 / seconds.max(0.01);
        self.before = now;
        self.rate += (rate - self.rate) * if rate > self.rate || rate == 0.0 { 0.5 } else { 0.3 };
        if self.rate < 200.0 {
            self.rate = 0.0;
        }
    }
}

struct Member {
    profile: Profile,
    addrs: Vec<SocketAddr>,
    link: Option<Arc<Link>>,
    lost: Option<Instant>,
    /// Who says they are connected to them.
    known_by: HashSet<PeerId>,
    typing: Option<Instant>,
    up: Meter,
    down: Meter,
}

struct Job {
    task: tokio::task::JoinHandle<()>,
    progress: Arc<Progress>,
    meter: Meter,
}

struct Item {
    offer: Arc<Offer>,
    mine: bool,
    /// The path it was shared from.
    origin: Option<PathBuf>,
    place: Option<PathBuf>,
    job: Option<Job>,
    /// How far it got, when it is not going on; and why not.
    rest: Option<f32>,
    trouble: Option<String>,
}

struct Aim {
    since: Instant,
    last: Option<Instant>,
    hope: Duration,
}

/// What an attempt to get in is about.
struct Seeking {
    since: Instant,
    found: bool,
    knocking: bool,
    check: Option<u16>,
}

pub type Shown = Arc<Mutex<Arc<View>>>;
pub type Events = Arc<Mutex<VecDeque<Event>>>;

struct Room {
    me: PeerId,
    since: u64,
    setup: Setup,
    notes: UnboundedSender<Note>,
    open: Arc<Open>,
    door: Doorway,
    hosting: Option<bool>,
    code: Option<Code>,
    seeking: Option<Seeking>,
    failed: Option<String>,
    locked: bool,
    lock: Arc<AtomicBool>,
    members: HashMap<PeerId, Member>,
    aims: HashMap<SocketAddr, Aim>,
    /// Who answered, from where, and since when.
    heard: HashMap<PeerId, (Instant, Vec<SocketAddr>)>,
    dialing: HashSet<SocketAddr>,
    /// Addresses that turned out not to be friends.
    wrong: HashMap<SocketAddr, Instant>,
    items: Vec<(FileId, Item)>,
    chat: Vec<Line>,
    hearts: HashMap<u128, HashSet<PeerId>>,
    waiting: Vec<(AtDoor, quinn::Connection, quinn::SendStream, Instant)>,
    beacon: Option<Beacon>,
    finder: Option<(Finder, Instant)>,
    nearby: Vec<Found>,
    hold: Arc<Hold>,
    preparing: usize,
    rated: Instant,
    told: Instant,
    /// Pieces last told to others, for each download.
    have: HashMap<FileId, usize>,
    change: u64,
    dirty: bool,
    shown: Shown,
    events: Events,
    gate: Gate,
    accepting: Option<tokio::task::JoinHandle<()>>,
}

/// What those who come in are held against, shared with the task that answers the door.
#[derive(Clone, Default)]
struct Gate {
    code: Arc<Mutex<Option<Code>>>,
    wrong: Arc<AtomicU32>,
    /// One at a time once there were too many wrong ones.
    turn: Arc<tokio::sync::Mutex<()>>,
}

fn millis() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn is_near(addr: SocketAddr) -> bool {
    match plain(addr).ip() {
        std::net::IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        std::net::IpAddr::V6(ip) => ip.is_loopback() || ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80,
    }
}

/// An address worth sending anything to.
fn worth(addr: SocketAddr) -> bool {
    addr.port() != 0 && !addr.ip().is_unspecified() && !addr.ip().is_multicast() && !matches!(addr.ip(), std::net::IpAddr::V4(ip) if ip.is_broadcast())
}

/// The room's task. It ends when everyone who could send notes is gone.
pub async fn run(setup: Setup, notes: UnboundedSender<Note>, mut inbox: UnboundedReceiver<Note>, shown: Shown, events: Events) {
    let (others, mut packets) = unbounded_channel();
    let open = match Open::new(others, if setup.inside { 0 } else { PORT }, setup.inside) {
        Ok(open) => Arc::new(open),
        Err(e) => {
            if let Ok(mut shown) = shown.lock() {
                *shown = Arc::new(View { phase: Phase::Failed(format!("No network: {e}")), change: 1, ..Default::default() });
            }
            return;
        }
    };
    let mut room = Room {
        me: oz_net::random_u64(),
        since: 0,
        door: Doorway::quiet(open.port),
        hosting: None,
        code: None,
        seeking: None,
        failed: None,
        locked: false,
        lock: Arc::default(),
        members: HashMap::new(),
        aims: HashMap::new(),
        heard: HashMap::new(),
        dialing: HashSet::new(),
        wrong: HashMap::new(),
        items: Vec::new(),
        chat: Vec::new(),
        hearts: HashMap::new(),
        waiting: Vec::new(),
        beacon: None,
        finder: None,
        nearby: Vec::new(),
        hold: Arc::default(),
        preparing: 0,
        rated: Instant::now(),
        told: Instant::now(),
        have: HashMap::new(),
        change: 1,
        dirty: true,
        gate: Gate::default(),
        accepting: None,
        setup,
        notes,
        open,
        shown,
        events,
    };
    room.hold.limit.rate.store(room.setup.upload, Ordering::Relaxed);
    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            note = inbox.recv() => match note {
                Some(Note::Quit(done)) => {
                    room.leave();
                    room.open.quic.wait_idle().await;
                    let _ = done.send(());
                    break;
                }
                Some(note) => room.take(note),
                None => break,
            },
            Some(packet) = packets.recv() => room.packet(packet),
            _ = tick.tick() => room.tick(),
        }
    }
}

impl Room {
    fn event(&self, event: Event) {
        if let Ok(mut events) = self.events.lock() {
            // (Nobody may be looking, as on the command line.)
            if events.len() < 1_000 {
                events.push_back(event);
            }
        }
    }

    fn changed(&mut self) {
        self.change += 1;
        self.dirty = true;
    }

    fn profile(&self) -> Profile {
        Profile { name: self.setup.name.clone(), color: self.setup.color, since: self.since }
    }

    fn is_in(&self) -> bool {
        self.code.is_some() && self.seeking.is_none()
    }

    fn item(&mut self, id: FileId) -> Option<&mut Item> {
        self.items.iter_mut().find(|(i, _)| *i == id).map(|(_, item)| item)
    }

    // Coming and going.

    fn enter(&mut self, code: Code, seeking: Option<Seeking>, aims: Vec<SocketAddr>) {
        self.leave();
        self.since = millis();
        self.door = if self.setup.inside { Doorway::quiet(self.open.port) } else { Doorway::new(self.open.port, self.open.v6_addr, self.setup.lookup) };
        if let Ok(mut slot) = self.gate.code.lock() {
            *slot = Some(code.clone());
        }
        self.gate.wrong.store(0, Ordering::Relaxed);
        if seeking.is_some() {
            self.door.join(code.lookup(), Boards::chosen());
        }
        self.code = Some(code);
        for addr in aims {
            self.aim(addr, LOOK);
        }
        let inside = seeking.is_none();
        self.seeking = seeking;
        self.look_around();
        self.accept();
        if inside {
            self.entered();
        }
        self.changed();
    }

    fn entered(&mut self) {
        self.seeking = None;
        self.finder = None;
        if self.setup.nearby && !self.setup.inside {
            self.beacon = Beacon::bind_for(GAME);
        }
        self.event(Event::Entered);
        self.keep();
        self.changed();
    }

    fn leave(&mut self) {
        for (_, item) in &self.items {
            if let Some(job) = &item.job {
                job.task.abort();
            }
        }
        for member in self.members.values() {
            if let Some(link) = &member.link {
                link.line.close(0u32.into(), b"bye");
            }
        }
        for (_, line, ..) in self.waiting.drain(..) {
            line.close(0u32.into(), b"bye");
        }
        if let Some(task) = self.accepting.take() {
            task.abort();
        }
        if let Ok(mut slot) = self.gate.code.lock() {
            *slot = None;
        }
        self.items.clear();
        self.members.clear();
        self.aims.clear();
        self.heard.clear();
        self.dialing.clear();
        self.wrong.clear();
        self.chat.clear();
        self.hearts.clear();
        self.have.clear();
        self.hold = Arc::default();
        self.hold.limit.rate.store(self.setup.upload, Ordering::Relaxed);
        self.door = Doorway::quiet(self.open.port);
        (self.code, self.seeking, self.failed, self.hosting, self.beacon) = (None, None, None, None, None);
        self.locked = false;
        self.lock.store(false, Ordering::Relaxed);
        self.changed();
    }

    fn fail(&mut self, why: String) {
        self.leave();
        self.failed = Some(why);
    }

    /// Answers the door.
    fn accept(&mut self) {
        let (quic, gate, notes, lock) = (self.open.quic.clone(), self.gate.clone(), self.notes.clone(), self.lock.clone());
        let (me, profile, nearby) = (self.me, self.profile(), self.setup.nearby || self.setup.inside);
        let addrs = self.door.ours();
        self.accepting = Some(tokio::spawn(async move {
            while let Some(incoming) = quic.accept().await {
                let (gate, notes, profile, addrs, lock) = (gate.clone(), notes.clone(), profile.clone(), addrs.clone(), lock.clone());
                tokio::spawn(async move {
                    let _turn = if gate.wrong.load(Ordering::Relaxed) > FREE_GUESSES {
                        let turn = gate.turn.lock().await;
                        tokio::time::sleep(GUESS_WAIT).await;
                        Some(turn)
                    } else {
                        None
                    };
                    let Ok(line) = incoming.await else { return };
                    let Some(code) = gate.code.lock().ok().and_then(|c| c.clone()) else { return };
                    match trust::answer(&line, &code).await {
                        Ok((Caller::Friend, _)) if lock.load(Ordering::Relaxed) => line.close(3u32.into(), trust::LOCKED.as_bytes()),
                        Ok((Caller::Friend, streams)) => greet(line, streams, me, profile, addrs, &notes).await,
                        Ok((Caller::Stranger { name, check }, (to, _))) if nearby && is_near(line.remote_address()) && !lock.load(Ordering::Relaxed) => {
                            let _ = notes.send(Note::AtDoor { name, check, line, to });
                        }
                        Ok(_) => line.close(4u32.into(), b"no"),
                        Err(e) => {
                            if e.to_string() == trust::WRONG_CODE {
                                gate.wrong.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                });
            }
        }));
    }

    /// Whoever has been here longest keeps the code findable.
    fn keep(&mut self) {
        let Some(code) = self.code.clone().filter(|_| self.is_in()) else { return };
        let first = self.members.iter().filter(|(_, m)| m.link.is_some()).map(|(id, m)| (m.profile.since, *id)).min();
        let keeper = first.is_none_or(|first| (self.since, self.me) < first);
        if self.hosting != Some(keeper) {
            self.hosting = Some(keeper);
            if keeper {
                self.door.host(code.lookup(), Boards::chosen());
            } else {
                self.door.rest();
            }
        }
    }

    fn look_around(&mut self) {
        if !self.setup.inside
            && let Ok(finder) = Finder::start_for(GAME)
        {
            self.finder = Some((finder, Instant::now()));
        }
    }

    // Finding each other.

    fn aim(&mut self, addr: SocketAddr, hope: Duration) {
        let addr = plain(addr);
        if !worth(addr) || self.wrong.contains_key(&addr) || self.members.values().any(|m| m.link.as_ref().is_some_and(|l| plain(l.line.remote_address()) == addr)) {
            return;
        }
        if let Some(aim) = self.aims.get_mut(&addr) {
            // Wanted again: once it has cooled down, eagerly so.
            if aim.since.elapsed() > EAGER {
                (aim.since, aim.hope) = (Instant::now(), aim.hope.max(hope));
            }
        } else if self.aims.len() < MOST_TARGETS {
            self.aims.insert(addr, Aim { since: Instant::now(), last: None, hope });
        }
    }

    fn packet(&mut self, packet: Other) {
        match packet {
            Other::Finding { from, packet } => {
                self.door.handle(&packet, from);
            }
            Other::Probe { from, by, answer } if by != self.me && self.code.is_some() => {
                // Only those inside answer, so two who are looking do not find each other.
                if !answer && self.is_in() {
                    self.open.send(&probe(self.me, true), from);
                }
                // Whoever asks may be somewhere nobody knew of (their router's doing).
                if !answer && self.members.get(&by).is_some_and(|m| m.link.is_none()) {
                    self.aim(from, HOPE);
                }
                let linked = self.members.get(&by).is_some_and(|m| m.link.is_some());
                let mine_to_dial = if self.is_in() { self.me < by } else { true };
                if answer && !linked && mine_to_dial && !self.wrong.contains_key(&from) {
                    let heard = self.heard.entry(by).or_insert_with(|| (Instant::now(), Vec::new()));
                    if !heard.1.contains(&from) && heard.1.len() < 8 {
                        heard.1.push(from);
                    }
                    if let Some(seeking) = &mut self.seeking
                        && !seeking.found
                    {
                        seeking.found = true;
                        self.changed();
                    }
                }
            }
            Other::Probe { .. } => {}
        }
    }

    fn dial(&mut self, to: SocketAddr) {
        let Some(code) = self.code.clone().filter(|_| self.dialing.insert(to)) else { return };
        let (open, notes, me, profile, addrs) = (self.open.clone(), self.notes.clone(), self.me, self.profile(), self.door.ours());
        tokio::spawn(async move {
            let attempt = async {
                let line = open.dial(to).await?;
                let streams = trust::call(&line, &code, &profile.name).await?;
                std::io::Result::Ok((line, streams))
            };
            match attempt.await {
                Ok((line, streams)) => greet(line, streams, me, profile, addrs, &notes).await,
                Err(e) => {
                    let _ = notes.send(Note::NoLink { to, why: e.to_string() });
                }
            }
        });
    }

    fn tick(&mut self) {
        let now = Instant::now();
        if self.code.is_some() {
            for addr in self.door.poll(&self.open.v4, self.open.v6.as_ref()) {
                self.aim(addr, HOPE);
            }
            self.probe(now);
            self.sort_people(now);
        } else if self.finder.as_ref().is_none_or(|(_, at)| at.elapsed() > Duration::from_secs(4)) {
            self.look_around();
        }
        if let Some((finder, _)) = &mut self.finder {
            finder.poll();
            if self.nearby != finder.found && (!finder.found.is_empty() || self.finder.as_ref().is_some_and(|(_, at)| at.elapsed() > Duration::from_millis(1_200))) {
                self.nearby = self.finder.as_ref().map(|(f, _)| f.found.clone()).unwrap_or_default();
                self.changed();
            }
            if self.code.is_some() && self.seeking.as_ref().is_some_and(|s| !s.knocking) {
                // One of them may be the room; the code will tell.
                for addr in self.nearby.iter().map(|f| f.address).collect::<Vec<_>>() {
                    self.aim(addr, HOPE);
                }
            }
        }
        if let Some(beacon) = &self.beacon
            && !self.locked
        {
            beacon.poll(self.open.port, &self.setup.name, &crate::plain::count(self.items.len(), "file", "files"), (self.members.values().filter(|m| m.link.is_some()).count() + 1) as u8);
        }
        if let Some(seeking) = &self.seeking {
            self.dirty = true;
            if seeking.since.elapsed() > LOOK && !seeking.knocking {
                let why = self.why_not();
                self.fail(why.into());
            }
        }
        let before = self.waiting.len();
        self.waiting.retain(|(_, line, _, since)| since.elapsed() < trust::DOOR && line.close_reason().is_none());
        if self.waiting.len() != before {
            self.changed();
        }
        let since = now - self.rated;
        if since >= RATE_EVERY {
            self.rated = now;
            self.rate(since.as_secs_f32());
            self.dirty = true;
        }
        if self.told.elapsed() > Duration::from_millis(200) {
            self.told = now;
            self.tell_pieces();
        }
        if self.dirty {
            self.dirty = false;
            self.show();
        }
    }

    fn probe(&mut self, now: Instant) {
        self.aims.retain(|_, a| a.since.elapsed() < a.hope);
        self.wrong.retain(|_, at| at.elapsed() < Duration::from_secs(60));
        let packet = probe(self.me, false);
        for (addr, aim) in &mut self.aims {
            let every = if aim.since.elapsed() < EAGER { TRY } else { TRY_LATER };
            if aim.last.is_none_or(|at| now - at >= every) {
                aim.last = Some(now);
                self.open.send(&packet, *addr);
            }
        }
        // The nearest of those that answered: within the house beats out through the router and back.
        let ready: Vec<PeerId> = self.heard.iter().filter(|(_, (at, _))| at.elapsed() > COMPARE).map(|(id, _)| *id).collect();
        for id in ready {
            let Some((_, addrs)) = self.heard.remove(&id) else { continue };
            if self.members.get(&id).is_some_and(|m| m.link.is_some()) {
                continue;
            }
            if let Some(best) = addrs.into_iter().min_by_key(|a| (!a.ip().is_loopback(), !is_near(*a), a.is_ipv4())) {
                self.dial(best);
            }
        }
    }

    /// Lets go of those who are really gone and looks for those who are not.
    fn sort_people(&mut self, now: Instant) {
        let gone: Vec<PeerId> = self.members.iter().filter(|(_, m)| m.link.is_none() && m.known_by.is_empty() && m.lost.is_none_or(|at| now - at > LOST_HOPE)).map(|(id, _)| *id).collect();
        for id in gone {
            self.forget(id);
        }
        for member in self.members.values_mut() {
            if member.typing.is_some_and(|at| now - at > TYPING) {
                member.typing = None;
                self.dirty = true;
            }
        }
        let aims: Vec<(SocketAddr, Duration)> = self.members.values().filter(|m| m.link.is_none()).flat_map(|m| m.addrs.iter().map(|a| (*a, if m.lost.is_some() { LOST_HOPE } else { HOPE }))).collect();
        for (addr, hope) in aims {
            if !self.aims.contains_key(&addr) {
                self.aim(addr, hope);
            }
        }
    }

    fn forget(&mut self, id: PeerId) {
        let Some(member) = self.members.remove(&id) else { return };
        for addr in &member.addrs {
            self.aims.remove(addr);
        }
        self.heard.remove(&id);
        self.event(Event::Left(member.profile.name));
        self.without(id);
        self.changed();
    }

    /// Nothing can be had from them any more.
    fn without(&mut self, id: PeerId) {
        if let Ok(mut sources) = self.hold.sources.write() {
            sources.values_mut().for_each(|s| {
                s.remove(&id);
            });
            sources.retain(|_, s| !s.is_empty());
        }
        let hold = self.hold.clone();
        let has = |file: &FileId| hold.sources.read().is_ok_and(|s| s.contains_key(file));
        // What nobody has and nobody here wants is no longer on offer. A download waits.
        let people = &self.members;
        self.items.retain(|(file, item)| item.mine || item.place.is_some() || item.job.is_some() || item.rest.is_some() || has(file) || people.contains_key(&item.offer.owner));
    }

    fn rate(&mut self, seconds: f32) {
        for member in self.members.values_mut() {
            let (up, down) = member.link.as_ref().map_or((member.up.before, member.down.before), |l| (l.up.load(Ordering::Relaxed), l.down.load(Ordering::Relaxed)));
            member.up.take(up, seconds);
            member.down.take(down, seconds);
        }
        for (_, item) in &mut self.items {
            if let Some(job) = &mut item.job {
                job.meter.take(job.progress.done.load(Ordering::Relaxed), seconds);
            }
        }
    }

    // Saying things.

    fn send(&self, to: PeerId, say: &Say) {
        let Some(member) = self.members.get(&to) else { return };
        if let Some(link) = &member.link {
            let _ = link.say.send(words::encode(say));
        } else if let Some(link) = self.hold.way(to).map(|(link, _)| link) {
            let _ = link.say.send(words::encode(&Say::Relay { to, say: Box::new(say.clone()) }));
        }
    }

    fn broadcast(&self, say: &Say) {
        for id in self.members.keys() {
            self.send(*id, say);
        }
    }

    fn roster(&self) -> Say {
        let known = |(id, m): (&PeerId, &Member)| {
            let link = m.link.as_ref()?;
            let mut addrs = m.addrs.clone();
            // Where they really came from is the best address of all.
            let seen = plain(link.line.remote_address());
            addrs.retain(|a| *a != seen);
            addrs.insert(0, seen);
            Some(Known { id: *id, profile: m.profile.clone(), addrs, linked: true })
        };
        Say::Roster(self.members.iter().filter_map(known).collect())
    }

    /// Who can be reached through whom.
    fn map_routes(&mut self) {
        let routes: HashMap<PeerId, PeerId> = self.members.iter().filter(|(_, m)| m.link.is_none()).filter_map(|(id, m)| Some((*id, *m.known_by.iter().filter(|by| self.members.get(by).is_some_and(|m| m.link.is_some())).min()?))).collect();
        if let Ok(mut slot) = self.hold.routes.write() {
            *slot = routes;
        }
    }

    /// The offers and pieces we could give someone.
    fn introduce(&self, to: PeerId) {
        let Ok(private) = self.hold.private.read().map(|p| p.clone()) else { return };
        for (id, item) in &self.items {
            if (item.mine || item.place.is_some()) && private.get(id).is_none_or(|only| *only == to) {
                self.send(to, &Say::Share((*item.offer).clone()));
            } else if item.job.is_some()
                && let Some(pieces) = self.hold.stores.read().ok().and_then(|s| s.get(id).and_then(|s| s.have.lock().ok().map(|h| h.bytes().to_vec())))
                && !pieces.is_empty()
            {
                self.send(to, &Say::Have { file: *id, pieces });
            }
        }
        for (on, by) in &self.hearts {
            if by.contains(&self.me) {
                self.send(to, &Say::Heart { on: *on, set: true });
            }
        }
    }

    /// Those who are downloading tell each other what they already have.
    fn tell_pieces(&mut self) {
        let mut news = Vec::new();
        for (id, _) in self.items.iter().filter(|(_, i)| i.job.is_some() && !i.offer.private) {
            let Some(store) = self.hold.stores.read().ok().and_then(|s| s.get(id).cloned()) else { continue };
            let Ok(have) = store.have.lock() else { continue };
            // (The first word, that we have nothing yet, tells them to share the work.)
            let new = !self.have.contains_key(id);
            let told = self.have.entry(*id).or_default();
            // (For very large files the list itself is large: only now and then.)
            let step = 1.max(have.bytes().len() / 200);
            if (new || have.have() >= *told + step) && !have.is_full() {
                *told = have.have();
                news.push(Say::Have { file: *id, pieces: have.bytes().to_vec() });
            }
        }
        if self.members.len() > 1 {
            news.iter().for_each(|say| self.broadcast(say));
        }
    }

    // What arrives.

    fn take(&mut self, note: Note) {
        match note {
            Note::Cmd(cmd) => self.obey(cmd),
            Note::Linked { id, profile, addrs, line, streams } => self.linked(id, profile, addrs, line, streams),
            Note::NoLink { to, why } => {
                self.dialing.remove(&to);
                if [trust::WRONG_CODE, trust::LOCKED, trust::OTHER_VERSION].contains(&why.as_str()) {
                    self.wrong.insert(to, Instant::now());
                    self.aims.remove(&to);
                    // (Another room on this network is not the end of the search, a locked one is.)
                    if self.seeking.is_some() && (why != trust::WRONG_CODE || !self.nearby.iter().any(|f| f.address == to)) {
                        self.fail(why);
                    }
                }
            }
            Note::AtDoor { name, check, line, to } => {
                if self.is_in() && self.waiting.len() < 4 {
                    let name = if name.is_empty() { "Someone".into() } else { name };
                    self.event(Event::Knocked(name.clone()));
                    self.waiting.push((AtDoor { id: oz_net::random_u64(), name, check }, line, to, Instant::now()));
                    self.changed();
                } else {
                    line.close(4u32.into(), b"no");
                }
            }
            Note::Check(check) => {
                if let Some(seeking) = &mut self.seeking {
                    seeking.check = Some(check);
                    self.changed();
                }
            }
            Note::Admitted(result) => {
                if self.seeking.as_ref().is_some_and(|s| s.knocking) {
                    match result {
                        Ok(target) => self.obey(Cmd::Join(target)),
                        Err(why) => self.fail(why),
                    }
                }
            }
            Note::Heard(from, line, say) => {
                if self.members.get(&from).and_then(|m| m.link.as_ref()).is_some_and(|l| l.line.stable_id() == line) {
                    self.hear(from, *say, true);
                }
            }
            Note::Gone(id, line, bye) => self.gone(id, line, bye),
            Note::Ready(result, only) => self.ready(*result, only),
            Note::Fetched(id, result) => self.fetched(id, *result),
            Note::Quit(_) => {}
            Note::Changed(id) => {
                // The file is another one now: so is the offer.
                if let Some(origin) = self.item(id).filter(|i| i.mine).and_then(|i| i.origin.clone()) {
                    let only = self.hold.private.read().ok().and_then(|p| p.get(&id).copied());
                    self.obey(Cmd::Unshare(id));
                    self.obey(Cmd::Share(vec![origin], only));
                }
            }
        }
    }

    fn linked(&mut self, id: PeerId, profile: Profile, addrs: Vec<SocketAddr>, line: quinn::Connection, streams: (quinn::SendStream, quinn::RecvStream)) {
        let from = plain(line.remote_address());
        self.dialing.remove(&from);
        self.aims.remove(&from);
        if id == self.me || self.code.is_none() {
            line.close(0u32.into(), b"bye");
            return;
        }
        if self.members.len() >= MOST_PEOPLE && !self.members.contains_key(&id) {
            line.close(5u32.into(), b"full");
            return;
        }
        let first = self.seeking.is_some();
        let (say, saying) = unbounded_channel();
        let link = Arc::new(Link { id, line: line.clone(), say, up: Default::default(), down: Default::default() });
        talk(link.clone(), streams, saying, self.notes.clone());
        tokio::spawn(flow::serve(self.hold.clone(), link.clone(), self.notes.clone()));
        let profile = tidy(profile);
        let new = !self.members.contains_key(&id);
        let member = self.members.entry(id).or_insert_with(|| Member { profile: profile.clone(), addrs: Vec::new(), link: None, lost: None, known_by: HashSet::new(), typing: None, up: Meter::default(), down: Meter::default() });
        if let Some(old) = member.link.replace(link.clone()) {
            // They came back before we noticed that they were gone.
            old.line.close(0u32.into(), b"again");
        }
        (member.up.before, member.down.before) = (0, 0);
        member.lost = None;
        member.addrs = addrs.into_iter().filter(|a| worth(*a)).take(10).collect();
        if !member.addrs.contains(&from) {
            member.addrs.push(from);
        }
        let earlier = self.since < profile.since;
        member.profile = profile.clone();
        if let Ok(mut links) = self.hold.links.write() {
            links.insert(id, link);
        }
        self.map_routes();
        if first {
            self.entered();
        }
        if new && !first {
            self.event(Event::Joined(profile.name));
        }
        if earlier {
            let open: Vec<Line> = {
                let all: Vec<&Line> = self.chat.iter().filter(|l| !l.private).collect();
                all[all.len().saturating_sub(200)..].iter().map(|l| (*l).clone()).collect()
            };
            if !open.is_empty() {
                self.send(id, &Say::History(open));
            }
            self.send(id, &Say::Lock(self.locked));
        }
        self.introduce(id);
        self.broadcast(&self.roster());
        self.keep();
        self.changed();
    }

    fn gone(&mut self, id: PeerId, line: usize, bye: bool) {
        let Some(member) = self.members.get_mut(&id) else { return };
        // (An old line that was replaced says nothing about the new one.)
        if member.link.as_ref().is_none_or(|l| l.line.stable_id() != line) {
            return;
        }
        member.link = None;
        member.lost = Some(Instant::now());
        if let Ok(mut links) = self.hold.links.write() {
            links.remove(&id);
        }
        for m in self.members.values_mut() {
            m.known_by.remove(&id);
        }
        if bye {
            self.forget(id);
        }
        self.map_routes();
        self.broadcast(&self.roster());
        self.keep();
        self.changed();
    }

    /// `direct`: they said it themselves, not through someone else.
    fn hear(&mut self, from: PeerId, say: Say, direct: bool) {
        match say {
            Say::Me { profile, addrs } => {
                if let Some(member) = self.members.get_mut(&from) {
                    let since = member.profile.since;
                    member.profile = Profile { since, ..tidy(profile) };
                    if !addrs.is_empty() {
                        member.addrs = addrs.into_iter().filter(|a| worth(*a)).take(10).collect();
                    }
                    self.changed();
                }
            }
            Say::Roster(known) if direct => {
                for (id, m) in &mut self.members {
                    if !known.iter().any(|k| k.id == *id) {
                        m.known_by.remove(&from);
                    }
                }
                let me = self.me;
                for k in known.into_iter().filter(|k| k.id != me && k.linked).take(MOST_PEOPLE) {
                    if !self.members.contains_key(&k.id) {
                        if self.members.len() >= MOST_PEOPLE {
                            break;
                        }
                        let profile = tidy(k.profile);
                        self.event(Event::Joined(profile.name.clone()));
                        self.members.insert(k.id, Member { profile, addrs: Vec::new(), link: None, lost: None, known_by: HashSet::new(), typing: None, up: Meter::default(), down: Meter::default() });
                        // They hear of us the same way; until we are connected this one passes it on.
                        self.members.entry(k.id).and_modify(|m| {
                            m.known_by.insert(from);
                        });
                        self.map_routes();
                        self.introduce(k.id);
                    }
                    if let Some(m) = self.members.get_mut(&k.id) {
                        m.known_by.insert(from);
                        if m.link.is_none() {
                            m.lost = None;
                            for addr in k.addrs.into_iter().filter(|a| worth(*a)).take(10) {
                                if !m.addrs.contains(&addr) && m.addrs.len() < 16 {
                                    m.addrs.push(addr);
                                }
                            }
                        }
                    }
                }
                self.map_routes();
                self.changed();
            }
            Say::Share(offer) => self.offered(from, offer),
            Say::Unshare(id) => {
                if self.item(id).is_some_and(|i| !i.mine && i.offer.owner == from) {
                    if let Some(job) = self.item(id).and_then(|i| i.job.take()) {
                        job.task.abort();
                        let name = self.item(id).map(|i| i.offer.name.clone()).unwrap_or_default();
                        self.event(Event::Trouble(format!("{name} was taken back")));
                        self.discard(id);
                    }
                    self.drop_item(id);
                    self.changed();
                }
            }
            Say::Have { file, pieces } => {
                let Some(count) = self.item(file).map(|i| i.offer.pieces()) else { return };
                let bits = if pieces.is_empty() { Some(Bits::full(count)) } else { Bits::from_bytes(pieces, count) };
                if let Some(bits) = bits {
                    self.source(file, from, bits);
                }
            }
            Say::Dropped(file) => {
                if let Ok(mut sources) = self.hold.sources.write()
                    && let Some(s) = sources.get_mut(&file)
                {
                    s.remove(&from);
                }
                self.without(0);
                self.changed();
            }
            Say::Chat(line) => {
                if let Some(line) = self.tidy_line(line).filter(|l| l.from == from) {
                    self.event(Event::Said { by: line.by.clone(), text: line.text.clone() });
                    if let Some(m) = self.members.get_mut(&from) {
                        m.typing = None;
                    }
                    self.line(line);
                }
            }
            Say::History(lines) => {
                for line in lines.into_iter().take(MOST_LINES) {
                    if let Some(line) = self.tidy_line(line).filter(|l| !l.private) {
                        self.line(line);
                    }
                }
            }
            Say::Heart { on, set } => {
                if set && (self.hearts.len() < 10_000 || self.hearts.contains_key(&on)) {
                    self.hearts.entry(on).or_default().insert(from);
                } else if let Some(by) = self.hearts.get_mut(&on) {
                    by.remove(&from);
                }
                self.changed();
            }
            Say::Typing => {
                if let Some(m) = self.members.get_mut(&from) {
                    m.typing = Some(Instant::now());
                    self.dirty = true;
                }
            }
            Say::Nudge => {
                if let Some(m) = self.members.get(&from) {
                    self.event(Event::Nudged(m.profile.name.clone()));
                }
            }
            Say::Lock(on) => {
                if self.locked != on {
                    self.locked = on;
                    self.lock.store(on, Ordering::Relaxed);
                    self.changed();
                }
            }
            Say::Relay { to, say } if direct => {
                // One hop only, and only to someone we are connected to ourselves.
                if let Some(link) = self.hold.link(to)
                    && !matches!(*say, Say::Relay { .. } | Say::Relayed { .. } | Say::Roster(_))
                {
                    let _ = link.say.send(words::encode(&Say::Relayed { from, say }));
                }
            }
            Say::Relayed { from: origin, say } if direct => {
                // Believed only from someone who is known to be connected to them.
                if origin != self.me && self.members.get(&origin).is_some_and(|m| m.known_by.contains(&from)) {
                    self.hear(origin, *say, false);
                }
            }
            Say::Roster(_) | Say::Relay { .. } | Say::Relayed { .. } => {}
        }
    }

    fn tidy_line(&self, mut line: Line) -> Option<Line> {
        let trick = |c: char| c.is_control() && !matches!(c, '\n' | '\t') || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
        if line.text.len() > MAX_TEXT || self.chat.iter().any(|l| l.id == line.id) {
            return None;
        }
        line.text.retain(|c| !trick(c));
        line.by = clean_text(&line.by, 24);
        (!line.text.trim().is_empty()).then_some(line)
    }

    fn line(&mut self, line: Line) {
        let at = self.chat.partition_point(|l| l.at <= line.at);
        self.chat.insert(at, line);
        if self.chat.len() > MOST_LINES {
            self.chat.remove(0);
        }
        self.changed();
    }

    // Files.

    fn source(&mut self, file: FileId, who: PeerId, bits: Bits) {
        if let Ok(mut sources) = self.hold.sources.write() {
            sources.entry(file).or_default().insert(who, Arc::new(bits));
        }
        self.dirty = true;
    }

    fn offered(&mut self, from: PeerId, mut offer: Offer) {
        if !offer.sound() || !super::seal::is_offer(&offer) || offer.owner == self.me {
            return;
        }
        offer.name = clean(&offer.name);
        offer.by = clean_text(&offer.by, 24);
        let (id, pieces) = (offer.id, offer.pieces());
        if let Some(item) = self.item(id) {
            // The same thing from someone else, or from its owner who is back. Anything else under
            // the same number is not what it says.
            if item.offer.list != offer.list || item.offer.size != offer.size {
                return;
            }
            if !item.mine && offer.owner == from {
                item.offer = Arc::new(offer);
            }
        } else {
            if self.items.len() >= MOST_CARDS {
                return;
            }
            self.event(Event::Offered { name: offer.name.clone(), by: offer.by.clone() });
            let rest = disk::unfinished(&self.setup.downloads, &offer);
            let auto = self.setup.auto > 0 && offer.size <= self.setup.auto;
            self.items.push((id, Item { offer: Arc::new(offer), mine: false, origin: None, place: None, job: None, rest, trouble: None }));
            if auto {
                self.get(id);
            }
        }
        self.source(id, from, Bits::full(pieces));
        self.changed();
    }

    fn get(&mut self, id: FileId) {
        let (hold, notes, downloads, me) = (self.hold.clone(), self.notes.clone(), self.setup.downloads.clone(), self.me);
        // With others about, everyone starts somewhere else, to have something to swap.
        let shift = self.members.len() > 1;
        let downloading = self.setup.downloads.clone();
        let Some(item) = self.item(id).filter(|i| !i.mine && i.job.is_none() && i.place.is_none()) else { return };
        // (What was there before is not what comes in now.)
        let before = disk::unfinished(&downloading, &item.offer);
        let progress = Arc::new(Progress::default());
        let (offer, watched) = ((*item.offer).clone(), progress.clone());
        let task = tokio::spawn(async move {
            let result = flow::fetch(hold, offer, downloads, shift, me, watched).await;
            let _ = notes.send(Note::Fetched(id, Box::new(result)));
        });
        (item.trouble, item.rest) = (None, None);
        let meter = Meter { before: (before.unwrap_or(0.0) as f64 * item.offer.size as f64) as u64, rate: 0.0 };
        item.job = Some(Job { task, progress, meter });
        self.changed();
    }

    fn fetched(&mut self, id: FileId, result: Result<(PathBuf, Store), String>) {
        let Some(item) = self.item(id) else { return };
        item.job = None;
        let name = item.offer.name.clone();
        match result {
            Ok((place, store)) => {
                item.place = Some(place.clone());
                if let Ok(mut stores) = self.hold.stores.write() {
                    stores.insert(id, Arc::new(store));
                }
                self.event(Event::Done { name, place });
                if let Some(offer) = self.item(id).map(|i| (*i.offer).clone()).filter(|o| !o.private) {
                    self.broadcast(&Say::Share(offer));
                }
            }
            Err(why) => {
                item.trouble = Some(why.clone());
                self.unstore(id);
                self.event(Event::Trouble(format!("{name}: {why}")));
            }
        }
        self.have.remove(&id);
        self.changed();
    }

    fn ready(&mut self, result: Result<Store, String>, only: Option<PeerId>) {
        self.preparing = self.preparing.saturating_sub(1);
        self.changed();
        if !self.is_in() {
            return;
        }
        let store = match result {
            Ok(store) => store,
            Err(why) => return self.event(Event::Trouble(why)),
        };
        let offer = store.offer.clone();
        if self.item(offer.id).is_some_and(|i| i.mine) {
            return self.event(Event::Trouble(format!("{} is already here", offer.name)));
        }
        self.event(Event::Shared(offer.name.clone()));
        let origin = store.origin.clone();
        if let Ok(mut stores) = self.hold.stores.write() {
            stores.insert(offer.id, Arc::new(store));
        }
        if let (Some(only), Ok(mut private)) = (only, self.hold.private.write()) {
            private.insert(offer.id, only);
        }
        self.items.retain(|(id, _)| *id != offer.id);
        self.items.push((offer.id, Item { offer: Arc::new(offer.clone()), mine: true, place: Some(origin.clone()), origin: Some(origin), job: None, rest: None, trouble: None }));
        match only {
            Some(only) => self.send(only, &Say::Share(offer)),
            None => self.broadcast(&Say::Share(offer)),
        }
    }

    fn unstore(&mut self, id: FileId) {
        if let Ok(mut stores) = self.hold.stores.write() {
            stores.remove(&id);
        }
    }

    fn drop_item(&mut self, id: FileId) {
        self.unstore(id);
        if let Ok(mut sources) = self.hold.sources.write() {
            sources.remove(&id);
        }
        if let Ok(mut private) = self.hold.private.write() {
            private.remove(&id);
        }
        self.items.retain(|(i, _)| *i != id);
    }

    /// Throws away what there is of a download, once everything that writes to it has stopped.
    fn discard(&self, id: FileId) {
        let downloads = self.setup.downloads.clone();
        let store = self.hold.stores.read().ok().and_then(|s| s.get(&id).cloned());
        tokio::spawn(async move {
            // (Whatever holds the download open lets go within moments of its task ending.)
            let held = store.as_ref().map(Arc::downgrade);
            drop(store);
            for _ in 0..50 {
                tokio::time::sleep(Duration::from_millis(50)).await;
                if held.as_ref().is_none_or(|w| w.strong_count() == 0) {
                    break;
                }
            }
            let _ = tokio::task::spawn_blocking(move || disk::forget(&downloads, id)).await;
        });
    }

    fn obey(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Open(code) => self.enter(code.unwrap_or_else(Code::fresh), None, Vec::new()),
            Cmd::Join(target) => self.enter(target.code, Some(Seeking { since: Instant::now(), found: false, knocking: false, check: None }), target.addrs),
            Cmd::Knock(at) => {
                self.leave();
                self.seeking = Some(Seeking { since: Instant::now(), found: true, knocking: true, check: None });
                let (open, notes, name) = (self.open.clone(), self.notes.clone(), self.setup.name.clone());
                tokio::spawn(async move {
                    let attempt = async {
                        let line = open.dial(at).await?;
                        let code = trust::knock(&line, &name, |check| {
                            let _ = notes.send(Note::Check(check));
                        })
                        .await?;
                        line.close(0u32.into(), b"bye");
                        std::io::Result::Ok(Target { code, addrs: vec![at] })
                    };
                    let result = attempt.await.map_err(|e| if e.kind() == std::io::ErrorKind::TimedOut { "Nobody answered".into() } else { e.to_string() });
                    let _ = notes.send(Note::Admitted(result));
                });
                self.changed();
            }
            Cmd::Door(id, yes) => {
                if let Some(at) = self.waiting.iter().position(|(w, ..)| w.id == id) {
                    let (_, line, mut to, _) = self.waiting.remove(at);
                    let code = self.code.clone().filter(|_| yes);
                    tokio::spawn(async move {
                        let _ = trust::admit(&mut to, code.as_ref()).await;
                        line.close(0u32.into(), b"bye");
                    });
                    self.changed();
                }
            }
            Cmd::Leave => self.leave(),
            Cmd::Share(paths, only) => {
                if !self.is_in() {
                    return;
                }
                let who = Sharer { id: self.me, name: self.setup.name.clone(), secret: self.setup.secret };
                self.preparing += paths.len();
                let notes = self.notes.clone();
                // One after the other: many at once would only fight over the disk.
                tokio::task::spawn_blocking(move || {
                    for path in paths {
                        let result = disk::share(&path, &who, only.is_some()).map_err(|e| format!("Cannot share {}: {e}", path.file_name().map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy())));
                        let _ = notes.send(Note::Ready(Box::new(result), only));
                    }
                });
                self.changed();
            }
            Cmd::Unshare(id) => {
                if self.item(id).is_some_and(|i| i.mine) {
                    self.drop_item(id);
                    self.broadcast(&Say::Unshare(id));
                    self.changed();
                }
            }
            Cmd::Get(id) => self.get(id),
            Cmd::GetAll => {
                let all: Vec<FileId> = self.items.iter().filter(|(_, i)| !i.mine && i.place.is_none() && i.job.is_none()).map(|(id, _)| *id).collect();
                all.into_iter().for_each(|id| self.get(id));
            }
            Cmd::Pause(id) => {
                let done = self.item(id).map(|i| share_done(i)).unwrap_or_default();
                if let Some(item) = self.item(id)
                    && let Some(job) = item.job.take()
                {
                    job.task.abort();
                    item.rest = Some(done);
                    self.unstore(id);
                    self.broadcast(&Say::Dropped(id));
                    self.changed();
                }
            }
            Cmd::Cancel(id) => {
                if let Some(item) = self.item(id).filter(|i| !i.mine && i.place.is_none()) {
                    if let Some(job) = item.job.take() {
                        job.task.abort();
                    }
                    (item.rest, item.trouble) = (None, None);
                    self.discard(id);
                    self.unstore(id);
                    self.broadcast(&Say::Dropped(id));
                    self.without(0);
                    self.changed();
                }
            }
            Cmd::Hide(id) => {
                if self.item(id).is_some_and(|i| !i.mine && i.job.is_none()) {
                    self.drop_item(id);
                    self.broadcast(&Say::Dropped(id));
                    self.changed();
                }
            }
            Cmd::Chat(text, only) => {
                let line = Line { id: oz_net::random_u64(), from: self.me, by: self.setup.name.clone(), color: self.setup.color, at: millis(), text, private: only.is_some() };
                if let Some(line) = self.tidy_line(line).filter(|_| self.is_in()) {
                    match only {
                        Some(only) => self.send(only, &Say::Chat(line.clone())),
                        None => self.broadcast(&Say::Chat(line.clone())),
                    }
                    self.line(line);
                }
            }
            Cmd::Heart(on) => {
                let me = self.me;
                let by = self.hearts.entry(on).or_default();
                let set = by.insert(me);
                if !set {
                    by.remove(&me);
                }
                self.broadcast(&Say::Heart { on, set });
                self.changed();
            }
            Cmd::Typing => self.broadcast(&Say::Typing),
            Cmd::Nudge(who) => self.send(who, &Say::Nudge),
            Cmd::Lock(on) => {
                self.locked = on;
                self.lock.store(on, Ordering::Relaxed);
                self.broadcast(&Say::Lock(on));
                self.changed();
            }
            Cmd::Setup(setup) => {
                let person = (setup.name.clone(), setup.color) != (self.setup.name.clone(), self.setup.color);
                let nearby = setup.nearby;
                self.setup = setup;
                self.hold.limit.rate.store(self.setup.upload, Ordering::Relaxed);
                if self.code.is_some() && person {
                    self.broadcast(&Say::Me { profile: self.profile(), addrs: Vec::new() });
                    if let Some(task) = self.accepting.take() {
                        task.abort();
                    }
                    self.accept();
                }
                if self.is_in() && !self.setup.inside {
                    if !nearby {
                        self.beacon = None;
                    } else if self.beacon.is_none() {
                        self.beacon = Beacon::bind_for(GAME);
                    }
                }
                self.changed();
            }
        }
    }

    // Showing it.

    /// Whoever keeps the code findable knows best whether it is; the others go by their address.
    fn reach(&self) -> Reach {
        if self.setup.lookup && self.hosting == Some(false) && self.door.is_public() { Reach::Anywhere } else { self.door.reach() }
    }

    /// What a search that led nowhere ends with.
    fn why_not(&self) -> &'static str {
        if self.seeking.as_ref().is_some_and(|s| s.found) || self.door.has_lead() {
            "Your friend's room is there, but the routers in between do not let you through. If one of you switches to another network, such as a phone's hotspot, it may work."
        } else if self.door.reach() == Reach::Unanswered {
            "This network does not let codes be looked up. Ask your friend for an invite instead (they press Ctrl I), or try another network."
        } else {
            "No room with that code. Is it still open?"
        }
    }

    fn show(&self) {
        let phase = match (&self.seeking, &self.failed) {
            (Some(s), _) if s.knocking => Phase::Knocking(s.check),
            (Some(s), _) if s.found => Phase::Connecting(s.since.elapsed().as_secs() as u32),
            (Some(s), _) => Phase::Looking(s.since.elapsed().as_secs() as u32),
            (None, Some(why)) => Phase::Failed(why.clone()),
            (None, None) if self.code.is_some() => Phase::In,
            _ => Phase::Out,
        };
        let mut people = vec![Person { id: self.me, name: self.setup.name.clone(), color: self.setup.color, way: Way::Me, ping: 0, up: 0.0, down: 0.0, typing: false }];
        let mut others: Vec<(&PeerId, &Member)> = self.members.iter().collect();
        others.sort_by_key(|(id, m)| (m.profile.since, **id));
        let routes = self.hold.routes.read().map(|r| r.clone()).unwrap_or_default();
        people.extend(others.into_iter().map(|(id, m)| {
            let way = match &m.link {
                Some(link) if is_near(link.line.remote_address()) => Way::Near,
                Some(_) => Way::Far,
                None => routes.get(id).map_or(Way::Lost, |by| Way::Through(*by)),
            };
            Person { id: *id, name: m.profile.name.clone(), color: m.profile.color, way, ping: m.link.as_ref().map_or(0, |l| l.line.rtt().as_millis() as u32), up: m.up.rate, down: m.down.rate, typing: m.typing.is_some() }
        }));
        let sent = self.hold.sent.lock().map(|s| s.clone()).unwrap_or_default();
        let sources = self.hold.sources.read().map(|s| s.iter().map(|(id, s)| (*id, s.len())).collect::<HashMap<_, _>>()).unwrap_or_default();
        let cards = self.items.iter().map(|(id, item)| {
            let sources = sources.get(id).copied().unwrap_or(0);
            let done = share_done(item);
            let speed = item.job.as_ref().map_or(0.0, |j| j.meter.rate);
            let state = match (&item.job, &item.trouble, item.rest) {
                _ if item.mine => State::Mine,
                (Some(_), ..) if sources == 0 => State::Waiting(done),
                (Some(_), ..) => State::Getting(done),
                (None, Some(why), _) => State::Failed(why.clone()),
                _ if item.place.is_some() => State::Done(item.place.clone().unwrap_or_default()),
                (None, None, Some(done)) => State::Paused(done),
                _ => State::New,
            };
            let left = if speed > 0.0 { (1.0 - done) * item.offer.size as f32 / speed } else { f32::INFINITY };
            Card { offer: item.offer.clone(), state, sources, speed, left, sent: sent.get(id).map_or(0.0, |s| *s as f32 / item.offer.size.max(1) as f32), place: item.place.clone() }
        });
        let ours = self.door.ours();
        let view = View {
            phase,
            invite: self.code.as_ref().filter(|_| self.is_in() && !ours.is_empty()).map(|c| format!("{}/{}", c.pretty(), write_invite(&ours))),
            code: self.code.clone(),
            reach: self.reach(),
            locked: self.locked,
            up: people.iter().map(|p| p.up).sum(),
            down: people.iter().map(|p| p.down).sum(),
            people,
            cards: cards.collect(),
            chat: self.chat.clone(),
            hearts: self.hearts.iter().filter(|(_, by)| !by.is_empty()).map(|(on, by)| (*on, (by.len() as u32, by.contains(&self.me)))).collect(),
            door: self.waiting.iter().map(|(w, ..)| w.clone()).collect(),
            nearby: self.nearby.clone(),
            preparing: self.preparing,
            change: self.change,
        };
        if let Ok(mut shown) = self.shown.lock() {
            *shown = Arc::new(view);
        }
    }
}

/// How much of a download is here, 0 to 1.
fn share_done(item: &Item) -> f32 {
    match &item.job {
        Some(job) => (job.progress.done.load(Ordering::Relaxed) as f64 / item.offer.size.max(1) as f64).min(1.0) as f32,
        None => item.rest.unwrap_or(0.0),
    }
}

fn tidy(profile: Profile) -> Profile {
    let name = clean_text(&profile.name, 24);
    Profile { name: if name.is_empty() { "Someone".into() } else { name }, ..profile }
}

/// Both sides say who they are, then the room hears of the new connection.
async fn greet(line: quinn::Connection, mut streams: (quinn::SendStream, quinn::RecvStream), me: PeerId, profile: Profile, addrs: Vec<SocketAddr>, notes: &UnboundedSender<Note>) {
    let hello = async {
        // (Being heard matters more than any file.)
        let _ = streams.0.set_priority(10);
        words::send(&mut streams.0, &(me, profile, addrs)).await?;
        words::read::<(PeerId, Profile, Vec<SocketAddr>)>(&mut streams.1, 64 * 1024).await
    };
    let to = plain(line.remote_address());
    let note = match tokio::time::timeout(Duration::from_secs(8), hello).await {
        Ok(Ok((id, profile, addrs))) => Note::Linked { id, profile, addrs, line, streams },
        _ => Note::NoLink { to, why: "no answer".into() },
    };
    let _ = notes.send(note);
}

/// Carries words to and fro until the connection ends.
fn talk(link: Arc<Link>, (mut to, mut from): (quinn::SendStream, quinn::RecvStream), mut saying: UnboundedReceiver<Vec<u8>>, notes: UnboundedSender<Note>) {
    let (id, number, line) = (link.id, link.line.stable_id(), link.line.clone());
    tokio::spawn(async move {
        use tokio::io::AsyncWriteExt;
        while let Some(body) = saying.recv().await {
            let mut all = (body.len() as u32).to_le_bytes().to_vec();
            all.extend(body);
            if AsyncWriteExt::write_all(&mut to, &all).await.is_err() {
                break;
            }
        }
    });
    tokio::spawn(async move {
        let why = loop {
            match words::read::<Say>(&mut from, MAX_SAY).await {
                Ok(say) => drop(notes.send(Note::Heard(id, number, Box::new(say)))),
                Err(why) => break why,
            }
        };
        // Someone who talks nonsense is not a friend. One who just stopped is about to say why.
        if why.kind() == std::io::ErrorKind::InvalidData || tokio::time::timeout(Duration::from_secs(2), line.closed()).await.is_err() {
            line.close(6u32.into(), b"nonsense");
        }
        let bye = matches!(line.closed().await, quinn::ConnectionError::ApplicationClosed(why) if &*why.reason == b"bye");
        let _ = notes.send(Note::Gone(id, number, bye));
    });
}
