//! Join codes with no service behind them at all: the BitTorrent "mainline" DHT.
//!
//! The DHT is a phone book kept by millions of ordinary computers, each holding a few
//! entries. Nobody runs it, so nobody can close it or charge for it. Both players look up the
//! same number (stretched from the join code) and leave their address under it; each then
//! finds the other's. The questions go out of the game socket itself, so the address the DHT
//! records is exactly the one the router gave the game (`implied_port`), and the answers also
//! say what that address is, which makes STUN optional too.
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
    collections::HashSet,
    fs,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ENTRY_POINTS: [&str; 4] = ["router.bittorrent.com:6881", "dht.transmissionbt.com:6881", "router.utorrent.com:6881", "dht.libtorrent.org:25401"];
/// Nodes a value is stored on, and nodes we keep in view while closing in.
const CLOSEST: usize = 8;
const KEEP: usize = 80;
const PATIENCE: Duration = Duration::from_millis(1_500);

type Id = [u8; 20];

struct Node {
    id: Option<Id>,
    addr: SocketAddr,
    asked: Option<Instant>,
    answered: bool,
    token: Vec<u8>,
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
    target: Id,
    id: Id,
    nodes: Vec<Node>,
    /// Where the search began: from there again if nobody at all answered (the line was dead just then).
    first: Vec<SocketAddr>,
    next: Instant,
    began: Instant,
    announced: Option<Instant>,
    refreshed: Instant,
    peers: HashSet<SocketAddr>,
    fresh: Vec<SocketAddr>,
    /// Whether to leave our address there, or only to ask.
    announce: bool,
    /// Our address as other nodes see it.
    pub public: Option<SocketAddr>,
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
        let remember = remembered();
        let start = Start::default();
        let mut dht = Self::new(start.clone(), remember.clone());
        dht.side = side;
        let (slot, code, path, keys) = (start, code.to_string(), remember, dht.keys.clone());
        std::thread::spawn(move || {
            let hand_over = |target: Id, more: Vec<SocketAddr>| {
                if let Ok(mut slot) = slot.lock() {
                    slot.get_or_insert((target, Vec::new())).1.extend(more);
                }
            };
            let known: Vec<SocketAddr> = path.and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).take(40).collect();
            let target = crate::rendezvous::lookup_id(&code);
            // (Those known from before at once: asking for the others' names can take half a minute
            // where names are slow or not answered at all.)
            hand_over(target, known);
            if let Ok(mut slot) = keys.lock() {
                *slot = Keys::new(&code);
            }
            for name in ENTRY_POINTS {
                hand_over(target, name.to_socket_addrs().into_iter().flatten().filter(SocketAddr::is_ipv4).collect());
            }
        });
        dht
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
                search.nodes = self.nodes.iter().map(|n| Node { id: n.id, addr: n.addr, asked: None, answered: false, token: Vec::new() }).collect();
                self.notes.push(search);
            }
        }
        for search in self.notes.iter_mut().filter(|n| n.nodes.len() < CLOSEST) {
            for n in self.nodes.iter().filter(|n| n.answered) {
                if !search.nodes.iter().any(|m| m.addr == n.addr) {
                    search.nodes.push(Node { id: n.id, addr: n.addr, asked: None, answered: false, token: Vec::new() });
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
            let _ = socket.send_to(&self.query("put", &extra), node.addr);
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
            start, target: [0; 20], id, nodes: Vec::new(), first: Vec::new(), next: now, began: now, announce: true, announced: None, refreshed: now,
            peers: HashSet::new(), fresh: Vec::new(), public: None, remember,
            call: *b"oz", side: Side::Host, keys: Arc::default(), note: None, notes: Vec::new(), ours: Vec::new(),
        }
    }

    /// Addresses found since the last call. Our own is among them.
    pub fn take_peers(&mut self) -> Vec<SocketAddr> {
        std::mem::take(&mut self.fresh)
    }

    fn query(&self, method: &str, extra: &[u8]) -> Vec<u8> {
        // Keys in a bencoded dictionary are sorted: a, q, ro, t, y.
        let mut out = b"d1:ad2:id20:".to_vec();
        out.extend(self.id);
        out.extend(extra);
        out.extend(format!("e1:q{}:{method}2:roi1e1:t2:", method.len()).as_bytes());
        out.extend(self.call);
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
            self.first.extend(&first);
            self.nodes.extend(first.into_iter().map(|addr| Node { id: None, addr, asked: None, answered: false, token: Vec::new() }));
        }
        // Nodes that never answered make room for ones that do.
        self.nodes.retain(|n| n.answered || n.asked.is_none_or(|at| now - at < PATIENCE));
        if self.nodes.is_empty() {
            self.nodes.extend(self.first.iter().map(|addr| Node { id: None, addr: *addr, asked: None, answered: false, token: Vec::new() }));
        }
        if self.nodes.is_empty() {
            return;
        }
        let target = self.target;
        self.nodes.sort_by_key(|n| n.id.map_or([0xff; 20], |id| distance(&id, &target)));
        self.nodes.truncate(KEEP);

        let (method, what) = if self.note.is_some() { ("get", &b"6:target20:"[..]) } else { ("get_peers", &b"9:info_hash20:"[..]) };
        let packet = self.query(method, &[what, &target].concat());
        let waiting = self.nodes.iter().filter(|n| !n.answered && n.asked.is_some()).count();
        let budget = 6usize.saturating_sub(waiting);
        // Close in: ask whoever is nearest and has not been asked (the unnamed first ones as well).
        let mut asked = 0;
        for node in self.nodes.iter_mut().filter(|n| n.asked.is_none()).take(budget) {
            node.asked = Some(now);
            asked += 1;
            let _ = socket.send_to(&packet, node.addr);
        }
        let settled = self.nodes.iter().filter(|n| n.id.is_some()).take(CLOSEST).filter(|n| n.answered).count();
        let found = self.nodes.iter().filter(|n| n.answered && !n.token.is_empty()).count();
        if settled < CLOSEST.min(found.max(1)) || asked > 0 && found < CLOSEST {
            return;
        }
        // The nearest nodes are known: leave our address with them...
        if self.announce && self.announced.is_none_or(|at| now - at > Duration::from_secs(8 * 60)) {
            self.announced = Some(now);
            let port = socket.local_addr().map_or(0, |a| a.port());
            for node in self.nodes.iter().filter(|n| !n.token.is_empty()).take(CLOSEST) {
                let mut extra = b"12:implied_porti1e9:info_hash20:".to_vec();
                extra.extend(target);
                extra.extend(format!("4:porti{port}e5:token{}:", node.token.len()).as_bytes());
                extra.extend(&node.token);
                let _ = socket.send_to(&self.query("announce_peer", &extra), node.addr);
            }
            self.save();
        }
        // ...and keep asking them who else did, often at first and gently in a long wait.
        let every = if now - self.began < Duration::from_secs(120) { 2 } else { 6 };
        if now - self.refreshed > Duration::from_secs(every) {
            self.refreshed = now;
            for node in self.nodes.iter().filter(|n| n.answered).take(CLOSEST) {
                let _ = socket.send_to(&packet, node.addr);
            }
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
        node.answered = true;
        node.id = answer.get("id").and_then(Value::bytes).and_then(|b| b.try_into().ok()).or(node.id);
        if let Some(token) = answer.get("token").and_then(Value::bytes).filter(|t| t.len() <= 64) {
            node.token = token.to_vec();
        }
        if let Some(ours) = message.get("ip").and_then(Value::bytes).and_then(compact) {
            self.public.get_or_insert(ours);
        }
        for peer in answer.get("values").map(Value::list).unwrap_or_default().iter().filter_map(|v| v.bytes().and_then(compact)) {
            if self.peers.len() < 64 && self.peers.insert(peer) {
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
            if self.nodes.len() < KEEP * 2 && !self.nodes.iter().any(|n| n.addr == addr) {
                self.nodes.push(Node { id: Some(id), addr, asked: None, answered: false, token: Vec::new() });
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

fn remembered() -> Option<PathBuf> {
    let base = ["XDG_CACHE_HOME", "LOCALAPPDATA"].iter().find_map(std::env::var_os).map(PathBuf::from);
    base.or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache"))).map(|dir| dir.join("opnix-zone").join("dht-nodes.txt"))
}

fn distance(a: &Id, b: &Id) -> Id {
    std::array::from_fn(|i| a[i] ^ b[i])
}

/// "Compact" form: four bytes of address, two of port.
fn compact(bytes: &[u8]) -> Option<SocketAddr> {
    let b: [u8; 6] = bytes.try_into().ok()?;
    let port = u16::from_be_bytes([b[4], b[5]]);
    let ip = Ipv4Addr::new(b[0], b[1], b[2], b[3]);
    (port != 0 && !ip.is_unspecified() && !ip.is_multicast() && !ip.is_broadcast()).then(|| SocketAddr::V4(SocketAddrV4::new(ip, port)))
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
    use std::collections::HashMap;

    #[test]
    fn bencode_takes_real_messages_and_rejects_nonsense() {
        let v = parse(b"d1:rd2:id3:abc5:token2:xye1:t2:oz1:y1:re").unwrap();
        assert_eq!(v.get("r").and_then(|r| r.get("token")).and_then(Value::bytes), Some(&b"xy"[..]));
        for bad in [&b"d"[..], b"d1:a", b"i12", b"99:abc", b"dli1ee", b"", b"d1:ai1eee", &[b'l'; 4000]] {
            assert_eq!(parse(bad), None);
        }
    }

    /// A little DHT on this machine: every node knows a few others and answers like a real one.
    fn swarm(count: usize) -> Vec<SocketAddr> {
        swarm_at("127.0.0.1", count)
    }

    /// The internet of `tools/nat_test.sh`: such nodes at an address of their own, for a minute.
    #[test]
    #[ignore = "a part of tools/nat_test.sh"]
    fn a_phone_book_for_others() {
        let at = std::env::var("OZ_SWARM").unwrap();
        fs::write(std::env::var("OZ_NODES").unwrap(), swarm_at(&at, 40).iter().map(|a| format!("{a}\n")).collect::<String>()).unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }

    fn swarm_at(ip: &str, count: usize) -> Vec<SocketAddr> {
        let sockets: Vec<UdpSocket> = (0..count).map(|_| UdpSocket::bind((ip, 0)).unwrap()).collect();
        let nodes: Vec<(Id, SocketAddr)> = sockets
            .iter()
            .map(|s| {
                let mut id = [0u8; 20];
                id[..8].copy_from_slice(&crate::random_u64().to_le_bytes());
                (id, s.local_addr().unwrap())
            })
            .collect();
        for (at, socket) in sockets.into_iter().enumerate() {
            let nodes = nodes.clone();
            std::thread::spawn(move || {
                let mut stored: HashMap<Vec<u8>, Vec<SocketAddr>> = HashMap::new();
                let mut notes: HashMap<Vec<u8>, (i64, Vec<u8>)> = HashMap::new();
                let mut buffer = [0u8; 2048];
                while let Ok((n, from)) = socket.recv_from(&mut buffer) {
                    let query = parse(&buffer[..n]).expect("a well-formed query");
                    let args = query.get("a").unwrap();
                    let bytes = |key: &str| args.get(key).and_then(Value::bytes);
                    let (method, call) = (query.get("q").and_then(Value::bytes).unwrap(), query.get("t").and_then(Value::bytes).unwrap());
                    let hash = if method == b"put" {
                        let place = [bytes("k").unwrap(), bytes("salt").unwrap()].concat();
                        digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, &place).as_ref().to_vec()
                    } else {
                        bytes("info_hash").or(bytes("target")).unwrap().to_vec()
                    };
                    let pack = |a: &SocketAddr| {
                        let SocketAddr::V4(a) = a else { unreachable!() };
                        [&a.ip().octets()[..], &a.port().to_be_bytes()].concat()
                    };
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
                        assert_eq!(args.get("implied_port"), Some(&Value::Int(1)));
                        stored.entry(hash).or_default().push(from);
                    } else {
                        let target: Id = hash.clone().try_into().unwrap();
                        let mut near = nodes.clone();
                        // Each node only knows some of the others, so closing in takes a few hops.
                        near.retain(|(id, _)| !(id[0] as usize + at).is_multiple_of(3));
                        near.sort_by_key(|(id, _)| distance(id, &target));
                        let packed: Vec<u8> = near.iter().take(8).flat_map(|(id, a)| [&id[..], &pack(a)].concat()).collect();
                        body.extend(format!("5:nodes{}:", packed.len()).as_bytes());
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
                            peers.iter().for_each(|p| body.extend([&b"6:"[..], &pack(p)].concat()));
                            body.push(b'e');
                        }
                    }
                    let mut reply = b"d2:ip6:".to_vec();
                    reply.extend(pack(&from));
                    reply.extend(b"1:r");
                    reply.extend(body);
                    reply.extend([b"e1:t2:", call, b"1:y1:re"].concat());
                    let _ = socket.send_to(&reply, from);
                }
            });
        }
        nodes.into_iter().map(|(_, a)| a).collect()
    }

    #[test]
    fn two_players_find_each_other_with_no_service_at_all() {
        let entries = swarm(40);
        let target = [0x5a; 20];
        let player = |entry: SocketAddr| {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket.set_nonblocking(true).unwrap();
            // One dead entry point among the good ones, as in life.
            let start = Arc::new(Mutex::new(Some((target, vec!["127.0.0.1:9".parse().unwrap(), entry]))));
            (socket, Dht::new(start, None))
        };
        let mut players = [player(entries[0]), player(entries[20])];
        let addrs = [players[0].0.local_addr().unwrap(), players[1].0.local_addr().unwrap()];
        let mut found = [HashSet::new(), HashSet::new()];
        // One has no network at first: everything they ask goes unanswered.
        let began = Instant::now();
        let mut nothing = [0u8; 2048];
        while began.elapsed() < PATIENCE * 2 {
            players[0].1.poll(&players[0].0);
            while players[0].0.recv_from(&mut nothing).is_ok() {}
            std::thread::sleep(Duration::from_millis(2));
        }
        let began = Instant::now();
        while !(found[0].contains(&addrs[1]) && found[1].contains(&addrs[0])) {
            for (i, (socket, dht)) in players.iter_mut().enumerate() {
                let mut buffer = [0u8; 2048];
                while let Ok((n, from)) = socket.recv_from(&mut buffer) {
                    assert!(dht.handle(&buffer[..n], from));
                }
                dht.poll(socket);
                found[i].extend(dht.take_peers());
            }
            assert!(began.elapsed() < Duration::from_secs(15), "never met: {found:?}");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(players[0].1.public, Some(addrs[0]), "the DHT also tells us our own address");
    }

    #[test]
    fn notes_say_what_the_address_alone_does_not() {
        let entries = swarm(40);
        let (at_home, over_there): (SocketAddr, SocketAddr) = ("192.168.1.20:27650".parse().unwrap(), "[2001:db8::7]:5000".parse().unwrap());
        let player = |entry: SocketAddr, side: Side, ours: SocketAddr| {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket.set_nonblocking(true).unwrap();
            let mut dht = Dht::new(Arc::new(Mutex::new(Some(([0x5a; 20], vec![entry])))), None);
            dht.side = side;
            dht.keys = Arc::new(Mutex::new(Keys::new("K7Q4MZ")));
            dht.tell(vec![ours]);
            (socket, dht)
        };
        let mut players = [player(entries[3], Side::Host, at_home), player(entries[30], Side::Guest, over_there)];
        let mut found = [HashSet::new(), HashSet::new()];
        let began = Instant::now();
        while !(found[0].contains(&over_there) && found[1].contains(&at_home)) {
            for (i, (socket, dht)) in players.iter_mut().enumerate() {
                let mut buffer = [0u8; 2048];
                while let Ok((n, from)) = socket.recv_from(&mut buffer) {
                    assert!(dht.handle(&buffer[..n], from));
                }
                dht.poll(socket);
                found[i].extend(dht.take_peers());
            }
            assert!(began.elapsed() < Duration::from_secs(20), "no note came: {found:?}");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(!found[0].contains(&at_home), "nobody is told of themselves");
    }
}
