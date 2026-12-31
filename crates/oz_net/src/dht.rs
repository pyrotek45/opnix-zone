//! Join codes with no service behind them at all: the BitTorrent "mainline" DHT.
//!
//! The DHT is a phone book kept by millions of ordinary computers, each holding a few
//! entries. Nobody runs it, so nobody can close it or charge for it. Both players look up the
//! same number (stretched from the join code) and leave their address under it; each then
//! finds the other's. The questions go out of the game socket itself, so the address the DHT
//! records is exactly the one the router gave the game (`implied_port`), and the answers also
//! say what that address is, which makes STUN optional too.
//!
//! Computers in it come and go all the time, and packets get lost. So nothing here is done only once:
//! our address is left again until a node confirms it, nodes that stopped answering are replaced,
//! and when nobody answers at all the search starts over.
//!
//! We only ask, never store for others (`ro`, BEP 43): a player comes and goes too quickly to
//! be a useful member. The first contacts are a few well-known entry points; nodes met along
//! the way are remembered on disk, so later sessions do not even need those.
//!
//! **What the address alone does not say** goes in a note beside it (BEP 44: a signed entry whose key
//! comes from the code): the address at home, the IPv6 one, a port the router opened. Without it two
//! behind one router, or one behind a router that gives every line another port, find each other
//! and still never get through. Notes are sealed like every post (see [`crate::rendezvous`]).

use crate::rendezvous::{Secret, list, parse_list, stretched};
use ring::{digest, signature::{Ed25519KeyPair, KeyPair}};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ENTRY_POINTS: [&str; 4] = ["router.bittorrent.com:6881", "dht.transmissionbt.com:6881", "router.utorrent.com:6881", "dht.libtorrent.org:25401"];
/// Nodes a value is stored on, and nodes we keep in view while closing in.
const CLOSEST: usize = 8;
const KEEP: usize = 80;
/// Questions on their way at once.
const AT_ONCE: usize = 10;
const PATIENCE: Duration = Duration::from_millis(1_500);
/// A node that did not answer is not believed in for this long, whoever still recommends it.
const DEAD_FOR: Duration = Duration::from_secs(120);
/// Unanswered questions in a row after which a node that did answer once counts as gone.
const MISSES: u8 = 3;
/// Our address is left again this often; nodes forget it after half an hour or so.
const ANNOUNCE_AGAIN: Duration = Duration::from_secs(5 * 60);
/// The same when a node did not confirm that it took it, for packets get lost. Each time twice as long.
const ANNOUNCE_RETRY: Duration = Duration::from_secs(3);
/// With nobody answering for this long, everything starts over from the first contacts.
const SILENCE: Duration = Duration::from_secs(12);
/// An address that is still listed is handed out again this often: its owner may be trying anew.
const PEER_AGAIN: Duration = Duration::from_secs(12);
const MOST_PEERS: usize = 64;
/// Answers in a row that must agree before we believe that our own address changed.
const AGREE: usize = 3;
/// What a packet that leaves our address is called, to know its answer from the others.
const TAKEN: [u8; 2] = *b"oa";

type Id = [u8; 20];

struct Node {
    id: Option<Id>,
    addr: SocketAddr,
    asked: Option<Instant>,
    answered: bool,
    /// Questions since its last answer.
    missed: u8,
    token: Vec<u8>,
    announced: Option<Instant>,
    /// How often it was told without a word back.
    tries: u32,
    /// It said that it took our address.
    confirmed: bool,
}

impl Node {
    fn new(id: Option<Id>, addr: SocketAddr) -> Self {
        Self { id, addr, asked: None, answered: false, missed: 0, token: Vec::new(), announced: None, tries: 0, confirmed: false }
    }
}

/// Which of the two sides of a code we are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Host,
    Guest,
}

/// Where the host leaves its note, and the places guests share: each takes one by chance.
const HOST_NOTE: &str = "h";
const GUEST_NOTES: [&str; 3] = ["a", "b", "c"];
/// How often a note is left again, and how soon after the first time (a packet may be lost).
const NOTE_AGAIN: Duration = Duration::from_secs(5 * 60);
const NOTE_TWICE: Duration = Duration::from_secs(6);

/// What a note is signed and sealed with. Both sides make the same from the code.
struct Keys {
    pair: Ed25519KeyPair,
    secret: Secret,
}

impl Keys {
    fn new(code: &str) -> Option<Self> {
        let seed: [u8; 32] = stretched(code, b"opnix-zone-note-v1");
        Some(Self { pair: Ed25519KeyPair::from_seed_unchecked(&seed).ok()?, secret: Secret::new(code) })
    }
    /// The number a note is kept under.
    fn place(&self, salt: &str) -> Id {
        let all = [self.pair.public_key().as_ref(), salt.as_bytes()].concat();
        digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, &all).as_ref().try_into().unwrap_or_default()
    }
}

/// One note that is looked for, or left, with the same search as an address.
struct Note {
    salt: &'static str,
    /// The newest there was: later ones have a higher number.
    seq: i64,
    /// What we leave there, and when we did.
    ours: Option<Vec<u8>>,
    left: Vec<Instant>,
    /// What somebody else left there, once.
    fresh: Option<Vec<u8>>,
}

/// What the background thread works out: the number to look up and the first nodes to ask.
type Start = Arc<Mutex<Option<(Id, Vec<SocketAddr>)>>>;

pub struct Dht {
    start: Start,
    /// What to look up the first nodes with again. (Tests bring their own nodes instead.)
    code: Option<String>,
    first: Vec<SocketAddr>,
    /// Asks the DHT's IPv6 half, which is a separate one (BEP 32).
    six: bool,
    target: Id,
    id: Id,
    nodes: Vec<Node>,
    dead: HashMap<SocketAddr, Instant>,
    next: Instant,
    began: Instant,
    refreshed: Instant,
    /// When a node last answered, and when we last began from the first contacts.
    heard: Option<Instant>,
    started: Option<Instant>,
    /// Everyone listed under our number, and when each was last handed out.
    peers: HashMap<SocketAddr, Instant>,
    fresh: Vec<SocketAddr>,
    /// Whether to leave our address there, or only to ask.
    announce: bool,
    /// A port the router forwards to us, left there as well.
    forwarded: Option<u16>,
    /// Asks for IPv6 nodes as well, for our twin on the other half.
    pub introduce: bool,
    strangers: Vec<(Id, SocketAddr)>,
    /// Our address as other nodes see it, and what the last few of them said.
    pub public: Option<SocketAddr>,
    seen_as: VecDeque<SocketAddr>,
    remember: Option<PathBuf>,
    /// What our packets are called, to know whose the answers are.
    call: [u8; 2],
    side: Side,
    keys: Arc<Mutex<Option<Keys>>>,
    /// The note this search is about, if it is not about addresses.
    note: Option<Note>,
    /// Searches for notes beside this one.
    notes: Vec<Dht>,
    /// Where we can be reached, as last told.
    ours: Vec<SocketAddr>,
}

impl Dht {
    /// Meets under `code`.
    pub fn meet(code: &str, side: Side) -> Self {
        let mut dht = Self::open(code, false);
        dht.side = side;
        let (slot, code) = (dht.keys.clone(), code.to_string());
        // (Slow on purpose, so on a thread of its own.)
        std::thread::spawn(move || {
            let keys = Keys::new(&code);
            if let Ok(mut slot) = slot.lock() {
                *slot = keys;
            }
        });
        dht
    }

    /// The same among the nodes that speak IPv6. [`Self::poll`] then needs an IPv6 socket.
    /// (No notes there: an IPv6 address is the same for everybody, so it says enough.)
    pub fn meet_six(code: &str) -> Self {
        Self::open(code, true)
    }

    fn open(code: &str, six: bool) -> Self {
        let mut dht = Self::new(Start::default(), remembered(six));
        dht.code = Some(code.into());
        dht.six = six;
        dht.begin();
        dht
    }

    /// Finds the first nodes to ask, on a thread of its own: looking up names can take a while.
    fn begin(&mut self) {
        self.started = Some(Instant::now());
        self.nodes.clear();
        self.dead.clear();
        let Some(code) = self.code.clone() else {
            let first = self.first.clone();
            self.nodes.extend(first.into_iter().map(|addr| Node::new(None, addr)));
            return;
        };
        let (slot, path, six) = (self.start.clone(), self.remember.clone(), self.six);
        std::thread::spawn(move || {
            let known = path.and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default();
            let target = crate::rendezvous::lookup_id(&code);
            let bring = move |slot: &Start, addrs: Vec<SocketAddr>| {
                if let Ok(mut slot) = slot.lock() {
                    slot.get_or_insert_with(|| (target, Vec::new())).1.extend(addrs.into_iter().filter(|a| a.is_ipv6() == six));
                }
            };
            bring(&slot, known.lines().filter_map(|l| l.parse().ok()).take(40).collect());
            // Side by side: one name that takes its time must not hold up the others.
            for name in ENTRY_POINTS {
                let slot = slot.clone();
                std::thread::spawn(move || bring(&slot, name.to_socket_addrs().map(Iterator::collect).unwrap_or_default()));
            }
        });
    }

    /// Where we can be reached, for the note we leave. Call it as often as you like.
    pub fn tell(&mut self, ours: Vec<SocketAddr>) {
        self.ours = ours;
    }

    fn about(note: Note, target: Id, call: [u8; 2]) -> Self {
        Self { target, call, note: Some(note), announce: false, ..Self::new(Start::default(), None) }
    }

    /// Starts looking for the other side's notes, and leaves ours, once there are keys.
    fn mind_notes(&mut self, socket: &UdpSocket) {
        let Ok(keys) = self.keys.clone().lock().map(|mut k| k.take()) else { return };
        let Some(keys) = keys else { return };
        if self.notes.is_empty() {
            let mine = GUEST_NOTES[super::random_u64() as usize % GUEST_NOTES.len()];
            let salts: Vec<&'static str> = if self.side == Side::Host { [HOST_NOTE].into_iter().chain(GUEST_NOTES).collect() } else { vec![HOST_NOTE, mine] };
            for (i, salt) in salts.into_iter().enumerate() {
                let mut search = Self::about(Note { salt, seq: 0, ours: None, left: Vec::new(), fresh: None }, keys.place(salt), [b'n', b'0' + i as u8]);
                search.nodes = self.nodes.iter().map(|n| Node::new(n.id, n.addr)).collect();
                self.notes.push(search);
            }
        }
        for search in self.notes.iter_mut().filter(|n| n.nodes.len() < CLOSEST) {
            for n in self.nodes.iter().filter(|n| n.answered) {
                if !search.nodes.iter().any(|m| m.addr == n.addr) {
                    search.nodes.push(Node::new(n.id, n.addr));
                }
            }
        }
        let head = if self.side == Side::Host { "OZH " } else { "OZC " };
        for (i, search) in self.notes.iter_mut().enumerate() {
            // (Ours is the host's place for a host and the last one for a guest.)
            let Some(note) = &mut search.note else { continue };
            if (note.salt == HOST_NOTE) == (self.side == Side::Host) && (self.side == Side::Host && i == 0 || self.side == Side::Guest) && !self.ours.is_empty() {
                let text = format!("{head}{}", list(&self.ours));
                let same = note.ours.as_ref().and_then(|o| keys.secret.open(std::str::from_utf8(o).ok()?)).as_deref() == Some(text.as_str());
                if !same {
                    (note.ours, note.left) = (Some(keys.secret.seal(&text).into_bytes()), Vec::new());
                }
            } else if let Some(text) = note.fresh.take().and_then(|b| keys.secret.open(std::str::from_utf8(&b).ok()?)) {
                let theirs = if self.side == Side::Host { "OZC " } else { "OZH " };
                self.fresh.extend(text.strip_prefix(theirs).map(parse_list).unwrap_or_default());
            }
            search.poll(socket);
            search.leave_note(&keys, socket);
        }
        if let Ok(mut slot) = self.keys.lock() {
            *slot = Some(keys);
        }
    }

    /// Whether the nodes nearest to the number are known, and have said how to leave something.
    fn settled(&self) -> bool {
        let settled = self.nodes.iter().filter(|n| n.id.is_some()).take(CLOSEST).filter(|n| n.answered).count();
        let found = self.nodes.iter().filter(|n| n.answered && !n.token.is_empty()).count();
        found > 0 && settled >= CLOSEST.min(found)
    }

    fn leave_note(&mut self, keys: &Keys, socket: &UdpSocket) {
        if !self.settled() {
            return;
        }
        let now = Instant::now();
        let Some(note) = &mut self.note else { return };
        let Some(body) = note.ours.clone() else { return };
        let due = match note.left.last() {
            None => true,
            Some(last) => now - *last > if note.left.len() < 3 { NOTE_TWICE } else { NOTE_AGAIN },
        };
        if !due {
            return;
        }
        // (The clock, so that it is newer than one from before; or one more than what is there.)
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.as_secs() as i64);
        note.seq = clock.max(note.seq + 1);
        note.left.push(now);
        let salt = note.salt;
        let value = [format!("{}:", body.len()).as_bytes(), &body].concat();
        let signed = [format!("4:salt{}:{salt}3:seqi{}e1:v", salt.len(), note.seq).as_bytes(), &value].concat();
        let (signature, seq) = (keys.pair.sign(&signed), note.seq);
        for node in self.nodes.iter().filter(|n| n.answered && !n.token.is_empty()).take(CLOSEST) {
            let mut extra = b"1:k32:".to_vec();
            extra.extend(keys.pair.public_key().as_ref());
            extra.extend(format!("4:salt{}:{salt}3:seqi{seq}e3:sig64:", salt.len()).as_bytes());
            extra.extend(signature.as_ref());
            extra.extend(format!("5:token{}:", node.token.len()).as_bytes());
            extra.extend(&node.token);
            extra.extend(b"1:v");
            extra.extend(&value);
            let _ = socket.send_to(&self.query("put", self.call, &extra), node.addr);
        }
    }

    /// Meets nobody and leaves nothing behind: only finds out our own address, which every
    /// answer mentions.
    pub fn mirror() -> Self {
        let mut dht = Self::meet(&format!("{:x}", super::random_u64()), Side::Guest);
        dht.announce = false;
        dht.keys = Arc::default();
        dht
    }

    fn new(start: Start, remember: Option<PathBuf>) -> Self {
        let mut id = [0u8; 20];
        for chunk in id.chunks_mut(8) {
            let bytes = super::random_u64().to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
        let now = Instant::now();
        Self {
            start, code: None, first: Vec::new(), six: false, target: [0; 20], id, nodes: Vec::new(), dead: HashMap::new(), next: now, began: now,
            refreshed: now, heard: None, started: None, peers: HashMap::new(), fresh: Vec::new(), announce: true, forwarded: None, introduce: false,
            strangers: Vec::new(), public: None, seen_as: VecDeque::new(), remember,
            call: *b"oz", side: Side::Host, keys: Arc::default(), note: None, notes: Vec::new(), ours: Vec::new(),
        }
    }

    /// Addresses found since the last call, our own among them. One that stays listed comes
    /// again now and then, so a friend who failed and tries once more is tried once more.
    pub fn take_peers(&mut self) -> Vec<SocketAddr> {
        std::mem::take(&mut self.fresh)
    }

    /// Nodes of the other half that ours told us about.
    pub fn take_strangers(&mut self) -> Vec<(Id, SocketAddr)> {
        std::mem::take(&mut self.strangers)
    }

    /// Nodes someone else heard of.
    pub fn meet_nodes(&mut self, nodes: Vec<(Id, SocketAddr)>) {
        for (id, addr) in nodes {
            self.hear_of(id, addr);
        }
    }

    /// The router lets `port` through to us: friends can come in there too.
    pub fn set_forwarded(&mut self, port: u16) {
        if self.forwarded != Some(port) {
            self.forwarded = Some(port);
            self.nodes.iter_mut().for_each(|n| n.announced = None);
        }
    }

    /// Whether anyone at all answers here.
    pub fn is_answered(&self) -> bool {
        self.heard.is_some_and(|at| at.elapsed() < SILENCE)
    }

    /// Whether others can find us: a node said that it keeps our address.
    pub fn is_listed(&self) -> bool {
        self.is_answered() && self.nodes.iter().any(|n| n.confirmed)
    }

    /// Whether our router shows a different port to everyone we talk to. Friends then cannot
    /// know where to knock (a "symmetric" router).
    pub fn is_strict(&self) -> bool {
        let ports: HashSet<u16> = self.public.map(|own| self.seen_as.iter().filter(|a| a.ip() == own.ip()).map(SocketAddr::port).collect()).unwrap_or_default();
        ports.len() >= AGREE
    }

    fn query(&self, method: &str, mark: [u8; 2], extra: &[u8]) -> Vec<u8> {
        // Keys in a bencoded dictionary are sorted: a, q, ro, t, y.
        let mut out = b"d1:ad2:id20:".to_vec();
        out.extend(self.id);
        out.extend(extra);
        out.extend(format!("e1:q{}:{method}2:roi1e1:t2:", method.len()).as_bytes());
        out.extend(mark);
        out.extend(b"1:y1:qe");
        out
    }

    pub fn poll(&mut self, socket: &UdpSocket) {
        let now = Instant::now();
        if now < self.next {
            return;
        }
        self.next = now + Duration::from_millis(100);
        if !self.nodes.is_empty() {
            self.mind_notes(socket);
        }
        if let Some((target, first)) = self.start.lock().ok().and_then(|mut s| s.take()) {
            self.target = target;
            self.started = Some(now);
            self.nodes.extend(first.iter().map(|addr| Node::new(None, *addr)));
            self.first.extend(first);
        }
        // The network was not up yet, or went away, or the first contacts were busy: again.
        if self.started.is_some_and(|at| now - at > SILENCE) && self.heard.is_none_or(|at| now - at > SILENCE) {
            self.begin();
        }
        self.dead.retain(|_, at| now - *at < DEAD_FOR);
        // Nodes that do not answer make room for ones that do.
        let dead = &mut self.dead;
        self.nodes.retain(|n| {
            let gone = if n.answered { n.missed > MISSES } else { n.asked.is_some_and(|at| now - at >= PATIENCE) };
            if gone {
                dead.insert(n.addr, now);
            }
            !gone
        });
        if self.nodes.is_empty() {
            return;
        }
        let target = self.target;
        self.nodes.sort_by_key(|n| n.id.map_or([0xff; 20], |id| distance(&id, &target)));
        self.nodes.truncate(KEEP);

        let (method, what) = if self.note.is_some() { ("get", &b"6:target20:"[..]) } else { ("get_peers", &b"9:info_hash20:"[..]) };
        let mut ask = what.to_vec();
        ask.extend(target);
        if self.introduce {
            ask.extend(b"4:wantl2:n42:n6e");
        }
        let packet = self.query(method, self.call, &ask);
        let waiting = self.nodes.iter().filter(|n| !n.answered && n.asked.is_some()).count();
        // Close in: ask whoever is nearest and has not been asked (the unnamed first ones as well).
        let mut asked = 0;
        for node in self.nodes.iter_mut().filter(|n| n.asked.is_none()).take(AT_ONCE.saturating_sub(waiting)) {
            node.asked = Some(now);
            asked += 1;
            let _ = socket.send_to(&packet, node.addr);
        }
        // Keep asking the nearest who else is there, often at first and gently in a long wait.
        // This also shows which of them are still there, and brings fresh tokens.
        let every = if now - self.began < Duration::from_secs(120) { 2 } else { 6 };
        if now - self.refreshed > Duration::from_secs(every) {
            self.refreshed = now;
            for node in self.nodes.iter_mut().filter(|n| n.answered && n.id.is_some()).take(CLOSEST) {
                node.missed += 1;
                let _ = socket.send_to(&packet, node.addr);
            }
        }
        let settled = self.nodes.iter().filter(|n| n.id.is_some()).take(CLOSEST).filter(|n| n.answered).count();
        let found = self.nodes.iter().filter(|n| n.answered && !n.token.is_empty()).count();
        if settled < CLOSEST.min(found.max(1)) || asked > 0 && found < CLOSEST {
            return;
        }
        // The nearest nodes are known: leave our address with each of them, until it says it has it.
        if self.announce {
            let port = socket.local_addr().map_or(0, |a| a.port());
            let mut told = 0;
            for at in (0..self.nodes.len()).filter(|i| !self.nodes[*i].token.is_empty()).take(CLOSEST).collect::<Vec<_>>() {
                let node = &self.nodes[at];
                let wait = if node.confirmed { ANNOUNCE_AGAIN } else { (ANNOUNCE_RETRY * (1 << node.tries.saturating_sub(1).min(7))).min(ANNOUNCE_AGAIN) };
                if node.announced.is_some_and(|last| now - last < wait) {
                    continue;
                }
                // (Implied: "the port you see me at", which is the one the router gave us.)
                for (implied, port) in [Some((1, port)), self.forwarded.map(|port| (0, port))].into_iter().flatten() {
                    let mut extra = format!("12:implied_porti{implied}e9:info_hash20:").into_bytes();
                    extra.extend(target);
                    extra.extend(format!("4:porti{port}e5:token{}:", node.token.len()).as_bytes());
                    extra.extend(&node.token);
                    let _ = socket.send_to(&self.query("announce_peer", TAKEN, &extra), node.addr);
                }
                self.nodes[at].announced = Some(now);
                self.nodes[at].tries += 1;
                told += 1;
            }
            if told > 0 {
                self.save();
            }
        }
    }

    fn hear_of(&mut self, id: Id, addr: SocketAddr) {
        if self.nodes.len() < KEEP * 2 && addr.is_ipv6() == self.six && !self.dead.contains_key(&addr) && !self.nodes.iter().any(|n| n.addr == addr) {
            self.nodes.push(Node::new(Some(id), addr));
        }
    }

    /// Someone tells us which address our packets come from.
    fn seen_from(&mut self, ours: SocketAddr) {
        self.seen_as.push_back(ours);
        if self.seen_as.len() > CLOSEST {
            self.seen_as.pop_front();
        }
        // The first is believed, a different one only once several agree (or a strict router's
        // many ports would make it change all the time).
        if self.public.is_none() || self.seen_as.len() >= AGREE && self.seen_as.iter().rev().take(AGREE).all(|a| *a == ours) {
            self.public = Some(ours);
        }
    }

    /// Takes a datagram if it belongs to the DHT.
    pub fn handle(&mut self, packet: &[u8], from: SocketAddr) -> bool {
        if packet.first() != Some(&b'd') || packet.last() != Some(&b'e') {
            return false;
        }
        let Some(message) = parse(packet) else { return false };
        if let Some(call) = message.get("t").and_then(Value::bytes)
            && let Some(search) = self.notes.iter_mut().find(|n| n.call == call)
        {
            return search.handle(packet, from);
        }
        let Some(answer) = message.get("r") else { return true };
        let Some(node) = self.nodes.iter_mut().find(|n| n.addr == from) else { return true };
        let now = Instant::now();
        self.heard = Some(now);
        node.answered = true;
        node.missed = 0;
        node.id = answer.get("id").and_then(Value::bytes).and_then(|b| b.try_into().ok()).or(node.id);
        if message.get("t").and_then(Value::bytes) == Some(&TAKEN[..]) {
            node.confirmed = true;
        }
        if let Some(token) = answer.get("token").and_then(Value::bytes).filter(|t| t.len() <= 64) {
            node.token = token.to_vec();
        }
        if let Some(ours) = message.get("ip").and_then(Value::bytes).and_then(compact) {
            self.seen_from(ours);
        }
        for peer in answer.get("values").map(Value::list).unwrap_or_default().iter().filter_map(|v| v.bytes().and_then(compact)) {
            if self.peers.len() >= MOST_PEERS && !self.peers.contains_key(&peer) {
                // Full: those who are no longer listed give way.
                self.peers.retain(|_, at| now - *at < PEER_AGAIN * 2);
                if self.peers.len() >= MOST_PEERS {
                    break;
                }
            }
            if self.peers.get(&peer).is_none_or(|at| now - *at > PEER_AGAIN) {
                self.peers.insert(peer, now);
                self.fresh.push(peer);
            }
        }
        if let Some(note) = &mut self.note
            && let (Some(Value::Int(seq)), Some(body)) = (answer.get("seq"), answer.get("v").and_then(Value::bytes))
            && *seq > note.seq
        {
            (note.seq, note.fresh) = (*seq, Some(body.to_vec()));
        }
        for entry in answer.get("nodes").and_then(Value::bytes).unwrap_or_default().as_chunks::<26>().0 {
            let (Ok(id), Some(addr)) = (entry[..20].try_into(), compact(&entry[20..])) else { continue };
            self.hear_of(id, addr);
        }
        for entry in answer.get("nodes6").and_then(Value::bytes).unwrap_or_default().as_chunks::<38>().0 {
            let (Ok(id), Some(addr)) = (entry[..20].try_into(), compact(&entry[20..])) else { continue };
            if self.six {
                self.hear_of(id, addr);
            } else if self.introduce && self.strangers.len() < KEEP {
                self.strangers.push((id, addr));
            }
        }
        true
    }

    fn save(&self) {
        let Some(path) = &self.remember else { return };
        let list: String = self.nodes.iter().filter(|n| n.answered).take(40).map(|n| format!("{}\n", n.addr)).collect();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(path, list);
    }
}

fn remembered(six: bool) -> Option<PathBuf> {
    let base = ["XDG_CACHE_HOME", "LOCALAPPDATA"].iter().find_map(std::env::var_os).map(PathBuf::from);
    let name = if six { "dht-nodes6.txt" } else { "dht-nodes.txt" };
    base.or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache"))).map(|dir| dir.join("opnix-zone").join(name))
}

fn distance(a: &Id, b: &Id) -> Id {
    std::array::from_fn(|i| a[i] ^ b[i])
}

/// "Compact" form: four bytes of address, or sixteen for IPv6, and two of port.
fn compact(bytes: &[u8]) -> Option<SocketAddr> {
    let (ip, port) = bytes.split_last_chunk::<2>()?;
    let port = u16::from_be_bytes(*port);
    let ip = match ip.len() {
        4 => IpAddr::V4(<[u8; 4]>::try_from(ip).ok()?.into()),
        16 => IpAddr::V6(<[u8; 16]>::try_from(ip).ok()?.into()),
        _ => return None,
    };
    let broadcast = matches!(ip, IpAddr::V4(ip) if ip.is_broadcast());
    (port != 0 && !ip.is_unspecified() && !ip.is_multicast() && !broadcast).then(|| SocketAddr::new(ip, port))
}

/// Bencode, the DHT's data format.
#[derive(Debug, PartialEq)]
enum Value<'a> {
    Int(i64),
    Bytes(&'a [u8]),
    List(Vec<Value<'a>>),
    Dict(Vec<(&'a [u8], Value<'a>)>),
}

impl<'a> Value<'a> {
    fn get(&self, key: &str) -> Option<&Value<'a>> {
        match self {
            Value::Dict(entries) => entries.iter().find(|(k, _)| *k == key.as_bytes()).map(|(_, v)| v),
            _ => None,
        }
    }
    fn bytes(&self) -> Option<&'a [u8]> {
        if let Value::Bytes(b) = self { Some(b) } else { None }
    }
    fn list(&self) -> &[Value<'a>] {
        if let Value::List(l) = self { l } else { &[] }
    }
}

fn parse(packet: &[u8]) -> Option<Value<'_>> {
    let mut rest = packet;
    value(&mut rest, 0).filter(|_| rest.is_empty())
}

fn value<'a>(rest: &mut &'a [u8], depth: u8) -> Option<Value<'a>> {
    let until = |rest: &mut &'a [u8], end: u8| -> Option<&'a str> {
        let at = rest.iter().take(24).position(|b| *b == end)?;
        let text = std::str::from_utf8(&rest[..at]).ok()?;
        *rest = &rest[at + 1..];
        Some(text)
    };
    if depth > 6 {
        return None;
    }
    match *rest.first()? {
        b'i' => {
            *rest = &rest[1..];
            until(rest, b'e')?.parse().ok().map(Value::Int)
        }
        b'l' => {
            *rest = &rest[1..];
            let mut items = Vec::new();
            while *rest.first()? != b'e' {
                items.push(value(rest, depth + 1)?);
            }
            *rest = &rest[1..];
            Some(Value::List(items))
        }
        b'd' => {
            *rest = &rest[1..];
            let mut entries = Vec::new();
            while *rest.first()? != b'e' {
                let key = value(rest, 6)?.bytes()?;
                entries.push((key, value(rest, depth + 1)?));
            }
            *rest = &rest[1..];
            Some(Value::Dict(entries))
        }
        b'0'..=b'9' => {
            let length: usize = until(rest, b':')?.parse().ok()?;
            let (head, tail) = rest.split_at_checked(length)?;
            *rest = tail;
            Some(Value::Bytes(head))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn bencode_takes_real_messages_and_rejects_nonsense() {
        let v = parse(b"d1:rd2:id3:abc5:token2:xye1:t2:oz1:y1:re").unwrap();
        assert_eq!(v.get("r").and_then(|r| r.get("token")).and_then(Value::bytes), Some(&b"xy"[..]));
        for bad in [&b"d"[..], b"d1:a", b"i12", b"99:abc", b"dli1ee", b"", b"d1:ai1eee", &[b'l'; 4000]] {
            assert_eq!(parse(bad), None);
        }
    }

    /// What is wrong with a [`swarm`].
    #[derive(Default)]
    struct Life {
        /// Every node ignores the first time somebody leaves an address with it.
        loses_first: bool,
        /// This many of the nodes that are recommended do not exist (any more).
        dead: usize,
        six: bool,
        /// Where it is, if not on this machine alone.
        at: Option<String>,
        /// Nobody answers while this is set.
        silent: Arc<AtomicBool>,
    }

    fn pack(a: &SocketAddr) -> Vec<u8> {
        let mut out = match a.ip() {
            IpAddr::V4(ip) => ip.octets().to_vec(),
            IpAddr::V6(ip) => ip.octets().to_vec(),
        };
        out.extend(a.port().to_be_bytes());
        out
    }

    /// A little DHT on this machine: every node knows a few others and answers like a real one.
    fn swarm(count: usize, life: &Life) -> Vec<SocketAddr> {
        let home = life.at.as_ref().map_or(if life.six { "[::1]:0".to_string() } else { "127.0.0.1:0".to_string() }, |ip| format!("{ip}:0"));
        let sockets: Vec<UdpSocket> = (0..count).map(|_| UdpSocket::bind(&home).unwrap()).collect();
        let nodes: Vec<(Id, SocketAddr)> = sockets
            .iter()
            .map(|s| {
                let mut id = [0u8; 20];
                id[..8].copy_from_slice(&crate::random_u64().to_le_bytes());
                (id, s.local_addr().unwrap())
            })
            .collect();
        for (at, socket) in sockets.into_iter().enumerate().skip(life.dead) {
            let (nodes, silent, loses_first, six) = (nodes.clone(), life.silent.clone(), life.loses_first, life.six);
            std::thread::spawn(move || {
                let mut stored: HashMap<Vec<u8>, HashSet<SocketAddr>> = HashMap::new();
                let mut lost = HashSet::new();
                let mut notes: HashMap<Vec<u8>, (i64, Vec<u8>)> = HashMap::new();
                let mut buffer = [0u8; 2048];
                while let Ok((n, from)) = socket.recv_from(&mut buffer) {
                    if silent.load(Ordering::Relaxed) {
                        continue;
                    }
                    let query = parse(&buffer[..n]).expect("a well-formed query");
                    let args = query.get("a").unwrap();
                    let bytes = |key: &str| args.get(key).and_then(Value::bytes);
                    let method = query.get("q").and_then(Value::bytes).unwrap();
                    let hash = if method == b"put" {
                        let place = [bytes("k").unwrap(), bytes("salt").unwrap()].concat();
                        digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, &place).as_ref().to_vec()
                    } else {
                        bytes("info_hash").or(bytes("target")).unwrap().to_vec()
                    };
                    let mark = query.get("t").and_then(Value::bytes).unwrap();
                    let mut body = b"d2:id20:".to_vec();
                    body.extend(nodes[at].0);
                    if method == b"put" {
                        // As real nodes do: only what is signed, and newer than what is there.
                        let (salt, value, Some(Value::Int(seq))) = (bytes("salt").unwrap(), bytes("v").unwrap(), args.get("seq")) else { panic!("no number") };
                        let signed = [format!("4:salt{}:", salt.len()).as_bytes(), salt, format!("3:seqi{seq}e1:v{}:", value.len()).as_bytes(), value].concat();
                        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, bytes("k").unwrap()).verify(&signed, bytes("sig").unwrap()).expect("signed");
                        assert!(value.len() < 1_000 && bytes("token") == Some(b"tk"));
                        if notes.get(&hash).is_none_or(|n| n.0 < *seq) {
                            notes.insert(hash, (*seq, value.to_vec()));
                        }
                    } else if method == b"announce_peer" {
                        assert_eq!(args.get("token").and_then(Value::bytes), Some(&b"tk"[..]));
                        if loses_first && lost.insert(from) {
                            continue;
                        }
                        let peer = match (args.get("implied_port"), args.get("port")) {
                            (Some(Value::Int(0)), Some(Value::Int(port))) => SocketAddr::new(from.ip(), *port as u16),
                            _ => from,
                        };
                        stored.entry(hash).or_default().insert(peer);
                    } else {
                        let target: Id = hash.clone().try_into().unwrap();
                        let mut near = nodes.clone();
                        // Each node only knows some of the others, so closing in takes a few hops.
                        near.retain(|(id, _)| !(id[0] as usize + at).is_multiple_of(3));
                        near.sort_by_key(|(id, _)| distance(id, &target));
                        let packed: Vec<u8> = near.iter().take(8).flat_map(|(id, a)| [&id[..], &pack(a)].concat()).collect();
                        body.extend(format!("{}{}:", if six { "6:nodes6" } else { "5:nodes" }, packed.len()).as_bytes());
                        body.extend(packed);
                        if let Some((seq, _)) = notes.get(&hash) {
                            body.extend(format!("3:seqi{seq}e").as_bytes());
                        }
                        body.extend(b"5:token2:tk");
                        if let Some((_, v)) = notes.get(&hash) {
                            body.extend([format!("1:v{}:", v.len()).as_bytes(), v].concat());
                        }
                        if let Some(peers) = stored.get(&hash) {
                            body.extend(b"6:valuesl");
                            peers.iter().map(pack).for_each(|p| body.extend([format!("{}:", p.len()).as_bytes(), &p].concat()));
                            body.push(b'e');
                        }
                    }
                    let ip = pack(&from);
                    let mut reply = format!("d2:ip{}:", ip.len()).into_bytes();
                    reply.extend(ip);
                    reply.extend(b"1:r");
                    reply.extend(body);
                    reply.extend(b"e1:t2:");
                    reply.extend(mark);
                    reply.extend(b"1:y1:re");
                    let _ = socket.send_to(&reply, from);
                }
            });
        }
        nodes.into_iter().skip(life.dead).map(|(_, a)| a).collect()
    }

    /// The internet of `tools/nat_test.sh`: such nodes at an address of their own, for a minute.
    #[test]
    #[ignore = "a part of tools/nat_test.sh"]
    fn a_phone_book_for_others() {
        let life = Life { at: std::env::var("OZ_SWARM").ok(), ..Default::default() };
        fs::write(std::env::var("OZ_NODES").unwrap(), swarm(40, &life).iter().map(|a| format!("{a}\n")).collect::<String>()).unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }

    struct Player {
        socket: UdpSocket,
        dht: Dht,
        found: Vec<SocketAddr>,
    }

    impl Player {
        /// One dead entry point among the good ones, as in life.
        fn new(entry: SocketAddr) -> Self {
            let (home, nobody) = if entry.is_ipv6() { ("[::1]:0", "[::1]:9") } else { ("127.0.0.1:0", "127.0.0.1:9") };
            let socket = UdpSocket::bind(home).unwrap();
            socket.set_nonblocking(true).unwrap();
            let mut dht = Dht::new(Arc::new(Mutex::new(Some(([0x5a; 20], vec![nobody.parse().unwrap(), entry])))), None);
            dht.six = entry.is_ipv6();
            Self { socket, dht, found: Vec::new() }
        }

        fn addr(&self) -> SocketAddr {
            self.socket.local_addr().unwrap()
        }

        fn step(&mut self) {
            let mut buffer = [0u8; 2048];
            while let Ok((n, from)) = self.socket.recv_from(&mut buffer) {
                assert!(self.dht.handle(&buffer[..n], from));
            }
            self.dht.poll(&self.socket);
            self.found.extend(self.dht.take_peers());
        }
    }

    #[track_caller]
    fn until(players: &mut [Player], seconds: u64, done: impl Fn(&[Player]) -> bool) {
        let began = Instant::now();
        while !done(players) {
            players.iter_mut().for_each(Player::step);
            assert!(began.elapsed() < Duration::from_secs(seconds), "waited too long");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn met(players: &[Player]) -> bool {
        players[0].found.contains(&players[1].addr()) && players[1].found.contains(&players[0].addr())
    }

    #[test]
    fn two_players_find_each_other_with_no_service_at_all() {
        let entries = swarm(40, &Life::default());
        let mut players = [Player::new(entries[0]), Player::new(entries[20])];
        until(&mut players, 15, met);
        assert_eq!(players[0].dht.public, Some(players[0].addr()), "the DHT also tells us our own address");
        until(&mut players, 5, |p| p.iter().all(|p| p.dht.is_listed()));
        assert!(!players[0].dht.is_strict());
    }

    #[test]
    fn they_meet_although_packets_are_lost_and_nodes_are_gone() {
        let entries = swarm(60, &Life { loses_first: true, dead: 25, ..Default::default() });
        let mut players = [Player::new(entries[0]), Player::new(entries[20])];
        until(&mut players, 30, met);
    }

    #[test]
    fn they_meet_over_ipv6() {
        if UdpSocket::bind("[::1]:0").is_err() {
            return; // This machine has none.
        }
        let entries = swarm(40, &Life { six: true, ..Default::default() });
        let mut players = [Player::new(entries[0]), Player::new(entries[20])];
        until(&mut players, 15, met);
    }

    /// (The one above needs IPv6 on this machine; this needs none.)
    #[test]
    fn what_ipv6_nodes_say_is_understood() {
        let node: SocketAddr = "[2001:db8::1]:6881".parse().unwrap();
        let other: SocketAddr = "[2001:db8::2]:6882".parse().unwrap();
        let friend: SocketAddr = "[2001:db8::3]:27660".parse().unwrap();
        let ours: SocketAddr = "[2001:db8::4]:5".parse().unwrap();
        let mut packet = b"d2:ip18:".to_vec();
        packet.extend(pack(&ours));
        packet.extend(b"1:rd2:id20:aaaaaaaaaaaaaaaaaaaa6:nodes638:bbbbbbbbbbbbbbbbbbbb");
        packet.extend(pack(&other));
        packet.extend(b"5:token2:tk6:valuesl18:");
        packet.extend(pack(&friend));
        packet.extend(b"ee1:t2:oz1:y1:re");
        let mut six = Dht::new(Start::default(), None);
        six.six = true;
        six.meet_nodes(vec![([1; 20], node), ([2; 20], "192.0.2.1:1".parse().unwrap())]);
        assert_eq!(six.nodes.len(), 1, "each half keeps to itself");
        assert!(six.handle(&packet, node));
        assert_eq!((six.public, six.take_peers(), six.nodes[1].addr), (Some(ours), vec![friend], other));
        // The other half passes such nodes on instead.
        let mut four = Dht::new(Start::default(), None);
        four.introduce = true;
        let at = "192.0.2.1:1".parse().unwrap();
        four.meet_nodes(vec![([1; 20], at)]);
        assert!(four.handle(&packet, at));
        assert_eq!((four.nodes.len(), four.take_strangers()), (1, vec![(*b"bbbbbbbbbbbbbbbbbbbb", other)]));
    }

    #[test]
    fn a_friend_who_is_still_listed_is_handed_out_again() {
        let entries = swarm(20, &Life::default());
        let mut players = [Player::new(entries[0]), Player::new(entries[10])];
        until(&mut players, 15, met);
        players[0].found.clear();
        until(&mut players, 25, met);
    }

    #[test]
    fn a_silent_network_is_asked_again_and_a_lost_one_noticed() {
        let life = Life::default();
        life.silent.store(true, Ordering::Relaxed);
        let entries = swarm(20, &life);
        let mut players = [Player::new(entries[0]), Player::new(entries[10])];
        // Longer than the first contacts are waited for.
        let began = Instant::now();
        until(&mut players, 10, |_| began.elapsed() > Duration::from_secs(4));
        assert!(!players[0].dht.is_answered());
        life.silent.store(false, Ordering::Relaxed);
        until(&mut players, 30, met);
        until(&mut players, 10, |p| p[0].dht.is_listed());
        life.silent.store(true, Ordering::Relaxed);
        until(&mut players, 20, |p| !p[0].dht.is_listed());
    }

    #[test]
    fn a_forwarded_port_is_left_there_too() {
        let entries = swarm(20, &Life::default());
        let mut players = [Player::new(entries[0]), Player::new(entries[10])];
        players[0].dht.set_forwarded(4_321);
        until(&mut players, 15, |p| p[1].found.iter().any(|a| a.port() == 4_321) && met(p));
    }

    #[test]
    fn a_strict_router_is_told_from_a_new_address() {
        let mut dht = Dht::new(Start::default(), None);
        let at = |port| SocketAddr::from(([192, 0, 2, 7], port));
        dht.seen_from(at(1));
        (2..5).for_each(|p| dht.seen_from(at(p)));
        assert_eq!((dht.public, dht.is_strict()), (Some(at(1)), true));
        let moved = SocketAddr::from(([198, 51, 100, 9], 5));
        (0..CLOSEST).for_each(|_| dht.seen_from(moved));
        assert_eq!((dht.public, dht.is_strict()), (Some(moved), false));
    }

    #[test]
    fn notes_say_what_the_address_alone_does_not() {
        let entries = swarm(40, &Life::default());
        let (at_home, over_there): (SocketAddr, SocketAddr) = ("192.168.1.20:27650".parse().unwrap(), "[2001:db8::7]:5000".parse().unwrap());
        let mut players = [(3, Side::Host, at_home), (30, Side::Guest, over_there)].map(|(entry, side, ours)| {
            let mut player = Player::new(entries[entry]);
            player.dht.side = side;
            player.dht.keys = Arc::new(Mutex::new(Keys::new("K7Q4MZ")));
            player.dht.tell(vec![ours]);
            player
        });
        until(&mut players, 20, |p| p[0].found.contains(&over_there) && p[1].found.contains(&at_home));
        assert!(!players[0].found.contains(&at_home), "nobody is told of themselves");
    }
}
