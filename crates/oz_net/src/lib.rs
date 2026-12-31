//! `oz_net` - a small host/client message transport over UDP.
//!
//! The engine only needs "send typed messages to peers, receive typed messages
//! back", so that is the whole API: [`Host`] accepts connections and
//! [`Client`] joins one. Both are non-blocking and are polled once per frame.
//! Messages are any `serde` types, encoded with bincode.
//!
//! Underneath is one UDP socket per side with three lanes:
//!
//! * **Reliable, ordered** ([`Host::send`], [`Client::send`]): a byte stream
//!   cut into numbered segments, acknowledged with a cumulative ack plus a
//!   32-bit selective bitmap, resent on a round-trip-based timeout. Used for
//!   commands, effects and anything that must arrive.
//! * **Bulk** ([`Host::send_bulk`], [`Client::send_bulk`]): a separately ordered
//!   stream and bounded send window for large recordings.
//! * **Latest-only** ([`Host::send_latest`], ...): fragmented if large, never
//!   resent, and older messages are dropped if a newer one already arrived.
//!   Used for snapshots and pings, where only the newest state matters.
//!
//! UDP is what makes playing over the internet without a server or VPN
//! possible: both sides learn their public address from a public
//! phone book nobody owns (`dht`, [`Host::discover_public_address`]), swap addresses through
//! the same (message boards of one's own too, [`rendezvous`]), and fire packets at each other
//! ([`Host::punch`]) so both routers let the other side in.

mod dht;
pub mod doorway;
pub mod fetch;
mod house;
pub mod lan;
pub mod meet;
mod mqtt;
pub mod rendezvous;
pub mod small;
mod stun;
mod wire;

use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    io::{self, ErrorKind},
    marker::PhantomData,
    net::{SocketAddr, ToSocketAddrs},
    time::{Duration, Instant},
};
use dht::{Dht, Side};
use stun::Stun;
use wire::Wire;

pub const DEFAULT_PORT: u16 = 27_650;
/// Frames larger than this are treated as a protocol violation.
const MAX_FRAME: usize = 4 * 1024 * 1024;
const MAX_BULK_FRAME: usize = 17 * 1024 * 1024;
/// Payload bytes per reliable segment or latest-only fragment; keeps datagrams under common MTUs.
const SEGMENT: usize = 1_100;
const DATAGRAM: usize = 1_200;
/// Reliable segments in flight before the sender waits for acks.
const WINDOW: usize = 1_024;
const BULK_WINDOW: usize = 256;
const BULK_ACK_WORDS: usize = BULK_WINDOW / u32::BITS as usize;
const BULK_BURST: usize = 72;
/// Latest-only messages larger than this many fragments go reliable instead.
const MAX_FRAGMENTS: usize = 64;
const KEEPALIVE: Duration = Duration::from_millis(250);
const HELLO_EVERY: Duration = Duration::from_millis(100);
/// How long a host keeps opening its router toward one joiner. A joiner tries for 30 s, and
/// its post can take a few seconds to arrive, so this outlasts the whole attempt.
const PUNCH_FOR: Duration = Duration::from_secs(90);
/// Punch targets and join candidates come from outside: never fire at more than this many.
const MAX_TARGETS: usize = 48;

const MAGIC: [u8; 2] = *b"OZ";
const VERSION: u8 = 2;
mod kind {
    pub const HELLO: u8 = 1;
    pub const WELCOME: u8 = 2;
    pub const DATA: u8 = 3;
    pub const BYE: u8 = 4;
    pub const PUNCH: u8 = 5;
}
const RELIABLE: u8 = 0;
const LATEST: u8 = 1;
const BULK: u8 = 2;

pub type PeerId = u32;

fn header(kind: u8, conn: u64) -> Vec<u8> {
    let mut packet = Vec::with_capacity(DATAGRAM);
    packet.extend_from_slice(&MAGIC);
    packet.push(VERSION);
    packet.push(kind);
    packet.extend_from_slice(&conn.to_le_bytes());
    packet
}

/// (kind, connection id, body) of one of our datagrams.
fn parse(packet: &[u8]) -> Option<(u8, u64, &[u8])> {
    if packet.len() < 12 || packet[..2] != MAGIC || packet[2] != VERSION {
        return None;
    }
    Some((packet[3], u64::from_le_bytes(packet[4..12].try_into().ok()?), &packet[12..]))
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    }
}

/// A random 64-bit number nobody can guess: join codes and connection ids are made from these.
pub fn random_u64() -> u64 {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0; 8];
    if SystemRandom::new().fill(&mut bytes).is_err() {
        // (A system without randomness; the hasher's own is all that is left.)
        use std::hash::{BuildHasher, Hasher};
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        bytes = hasher.finish().to_le_bytes();
    }
    u64::from_le_bytes(bytes).max(1)
}

struct Sent {
    data: Vec<u8>,
    first: Instant,
    last: Instant,
    resent: bool,
}

struct Partial {
    parts: Vec<Option<Vec<u8>>>,
    have: usize,
}

/// An ordered byte stream with its own resend window and acknowledgments.
#[derive(Default)]
struct Reliable {
    stream: VecDeque<u8>,
    next_seq: u32,
    peer_expected: u32,
    unacked: BTreeMap<u32, Sent>,
    expected: u32,
    early: BTreeMap<u32, Vec<u8>>,
    inbox: Vec<u8>,
    need_ack: bool,
}

impl Reliable {
    fn queue(&mut self, body: &[u8]) {
        self.stream.extend((body.len() as u32).to_le_bytes());
        self.stream.extend(body);
    }

    fn write_ack(&self, packet: &mut Vec<u8>, words: usize) {
        packet.extend_from_slice(&self.expected.to_le_bytes());
        for word in 0..words {
            let mut bits = 0u32;
            let start = self.expected.wrapping_add(1 + word as u32 * u32::BITS);
            for offset in 0..u32::BITS {
                if self.early.contains_key(&start.wrapping_add(offset)) {
                    bits |= 1 << offset;
                }
            }
            packet.extend_from_slice(&bits.to_le_bytes());
        }
    }

    fn acknowledge(&mut self, ack: u32, words: &[u32], now: Instant, srtt: &mut Option<f32>) {
        if (ack.wrapping_sub(self.peer_expected) as i32) > 0 {
            self.peer_expected = ack;
        }
        let acked = |seq, unacked: &mut BTreeMap<u32, Sent>, srtt: &mut Option<f32>| {
            if let Some(sent) = unacked.remove(&seq)
                && !sent.resent {
                let sample = now.duration_since(sent.first).as_secs_f32();
                *srtt = Some(srtt.map_or(sample, |s| s * 0.875 + sample * 0.125));
            }
        };
        let done: Vec<u32> = self.unacked.range(..ack).map(|(seq, _)| *seq).collect();
        for seq in done {
            acked(seq, &mut self.unacked, srtt);
        }
        for (index, mut bits) in words.iter().copied().enumerate() {
            let start = ack.wrapping_add(1 + index as u32 * u32::BITS);
            while bits != 0 {
                let offset = bits.trailing_zeros();
                acked(start.wrapping_add(offset), &mut self.unacked, srtt);
                bits &= bits - 1;
            }
        }
    }

    fn receive(&mut self, seq: u32, data: &[u8], window: usize) {
        self.need_ack = true;
        if (seq.wrapping_sub(self.expected) as usize) < window {
            self.early.entry(seq).or_insert_with(|| data.to_vec());
        }
        while let Some(data) = self.early.remove(&self.expected) {
            self.inbox.extend_from_slice(&data);
            self.expected = self.expected.wrapping_add(1);
        }
    }

    /// Complete messages become visible independently of the other lane.
    fn deliver<T: DeserializeOwned>(&mut self, max_frame: usize, out: &mut impl FnMut(T)) -> bool {
        let mut cursor = 0;
        while self.inbox.len() - cursor >= 4 {
            let length = u32::from_le_bytes(self.inbox[cursor..cursor + 4].try_into().unwrap()) as usize;
            if length > max_frame {
                return false;
            }
            if self.inbox.len() - cursor - 4 < length {
                break;
            }
            let Ok(message) = bincode::deserialize(&self.inbox[cursor + 4..cursor + 4 + length]) else { return false };
            out(message);
            cursor += 4 + length;
        }
        self.inbox.drain(..cursor);
        true
    }

    fn packets(&mut self, tag: u8, window: usize, mut budget: usize, now: Instant, rto: Duration, entries: &mut Vec<Vec<u8>>) {
        let segment = |seq: u32, data: &[u8]| {
            let mut entry = Vec::with_capacity(data.len() + 7);
            entry.push(tag);
            entry.extend_from_slice(&seq.to_le_bytes());
            entry.extend_from_slice(&(data.len() as u16).to_le_bytes());
            entry.extend_from_slice(data);
            entry
        };
        for (seq, sent) in self.unacked.iter_mut() {
            if budget == 0 {
                return;
            }
            if now.duration_since(sent.last) >= rto {
                sent.last = now;
                sent.resent = true;
                entries.push(segment(*seq, &sent.data));
                budget -= 1;
            }
        }
        while budget > 0 && !self.stream.is_empty() && (self.next_seq.wrapping_sub(self.peer_expected) as usize) < window {
            let take = self.stream.len().min(SEGMENT);
            let data: Vec<u8> = self.stream.drain(..take).collect();
            let seq = self.next_seq;
            self.next_seq = self.next_seq.wrapping_add(1);
            entries.push(segment(seq, &data));
            self.unacked.insert(seq, Sent { data, first: now, last: now, resent: false });
            budget -= 1;
        }
    }
}

fn read_ack<const WORDS: usize>(reader: &mut Reader<'_>) -> Option<(u32, [u32; WORDS])> {
    let sequence = reader.u32()?;
    let mut bits = [0; WORDS];
    for word in &mut bits {
        *word = reader.u32()?;
    }
    Some((sequence, bits))
}

/// One end of a connection: reliable messages, bulk data, and latest snapshots.
struct Session {
    addr: SocketAddr,
    conn: u64,
    reliable: Reliable,
    bulk: Reliable,
    // Latest-only lane.
    next_msg: u32,
    outgoing: Vec<Vec<u8>>,
    partial: HashMap<u32, Partial>,
    newest: Option<u32>,
    latest_in: Vec<Vec<u8>>,
    // Timing.
    heard: Instant,
    last_sent: Instant,
    /// Bytes sent so far, with what every packet has round it on its way (28 of UDP and IP).
    carried: u64,
    srtt: Option<f32>,
    closed: bool,
    /// Test hook: fraction of outgoing datagrams to drop.
    loss: f32,
    loss_state: u64,
}

impl Session {
    fn new(addr: SocketAddr, conn: u64) -> Self {
        let now = Instant::now();
        Self {
            addr,
            conn,
            reliable: Reliable::default(),
            bulk: Reliable::default(),
            next_msg: 0,
            outgoing: Vec::new(),
            partial: HashMap::new(),
            newest: None,
            latest_in: Vec::new(),
            heard: now,
            last_sent: now,
            carried: 0,
            srtt: None,
            closed: false,
            loss: 0.0,
            loss_state: conn,
        }
    }

    fn rto(&self) -> Duration {
        Duration::from_secs_f32(self.srtt.map_or(0.2, |rtt| (rtt * 2.0 + 0.03).clamp(0.06, 1.0)))
    }

    fn queue(&mut self, body: &[u8]) {
        self.reliable.queue(body);
    }

    fn queue_bulk(&mut self, body: &[u8]) {
        if body.len() <= MAX_BULK_FRAME && self.bulk.stream.len() + body.len() <= MAX_BULK_FRAME {
            self.bulk.queue(body);
        }
    }

    fn queue_latest(&mut self, body: &[u8]) {
        let count = body.len().div_ceil(SEGMENT).max(1);
        if count > MAX_FRAGMENTS {
            self.queue(body);
            return;
        }
        let msg = self.next_msg;
        self.next_msg = self.next_msg.wrapping_add(1);
        for (index, chunk) in body.chunks(SEGMENT).enumerate().chain(body.is_empty().then_some((0, &[][..]))) {
            let mut entry = Vec::with_capacity(chunk.len() + 11);
            entry.push(LATEST);
            entry.extend_from_slice(&msg.to_le_bytes());
            entry.extend_from_slice(&(index as u16).to_le_bytes());
            entry.extend_from_slice(&(count as u16).to_le_bytes());
            entry.extend_from_slice(&(chunk.len() as u16).to_le_bytes());
            entry.extend_from_slice(chunk);
            self.outgoing.push(entry);
        }
    }

    /// Handles one DATA body from the other side.
    fn receive(&mut self, body: &[u8]) {
        self.heard = Instant::now();
        let mut r = Reader(body);
        let now = Instant::now();
        let Some((ack, bits)) = read_ack::<1>(&mut r) else { return };
        let Some((bulk_ack, bulk_bits)) = read_ack::<BULK_ACK_WORDS>(&mut r) else { return };
        self.reliable.acknowledge(ack, &bits, now, &mut self.srtt);
        self.bulk.acknowledge(bulk_ack, &bulk_bits, now, &mut None);
        while let Some(tag) = r.u8() {
            match tag {
                RELIABLE | BULK => {
                    let (Some(seq), Some(len)) = (r.u32(), r.u16()) else { return };
                    let Some(data) = r.take(len as usize) else { return };
                    let (lane, window) = if tag == BULK { (&mut self.bulk, BULK_WINDOW) } else { (&mut self.reliable, WINDOW) };
                    lane.receive(seq, data, window);
                }
                LATEST => {
                    let (Some(msg), Some(index), Some(count), Some(len)) = (r.u32(), r.u16(), r.u16(), r.u16()) else { return };
                    let Some(data) = r.take(len as usize) else { return };
                    let (index, count) = (index as usize, count as usize);
                    if self.newest.is_some_and(|newest| msg.wrapping_sub(newest) as i32 <= 0) || index >= count {
                        continue;
                    }
                    let partial = self.partial.entry(msg).or_insert_with(|| Partial { parts: vec![None; count], have: 0 });
                    if partial.parts.len() != count || partial.parts[index].is_some() {
                        continue;
                    }
                    partial.parts[index] = Some(data.to_vec());
                    partial.have += 1;
                    if partial.have == count {
                        let parts = self.partial.remove(&msg).map(|p| p.parts).unwrap_or_default();
                        self.latest_in.push(parts.into_iter().flatten().flatten().collect());
                        self.newest = Some(msg);
                        self.partial.retain(|id, _| id.wrapping_sub(msg) as i32 > 0);
                    }
                }
                _ => return,
            }
        }
    }

    fn deliver<T: DeserializeOwned>(&mut self, mut out: impl FnMut(T)) {
        if !self.reliable.deliver(MAX_FRAME, &mut out) || !self.bulk.deliver(MAX_BULK_FRAME, &mut out) {
            self.closed = true;
            return;
        }
        for body in std::mem::take(&mut self.latest_in) {
            if let Ok(message) = bincode::deserialize(&body) {
                out(message);
            }
        }
    }

    fn send_raw(&mut self, socket: &Wire, packet: &[u8]) {
        self.last_sent = Instant::now();
        self.carried += packet.len() as u64 + 28;
        if self.loss > 0.0 {
            // xorshift: deterministic pseudo-random loss for tests.
            self.loss_state ^= self.loss_state << 13;
            self.loss_state ^= self.loss_state >> 7;
            self.loss_state ^= self.loss_state << 17;
            if (self.loss_state % 1000) as f32 / 1000.0 < self.loss {
                return;
            }
        }
        let _ = socket.send_to(packet, self.addr);
    }

    /// Sends resends, new segments and latest-only fragments, packed into datagrams.
    fn flush(&mut self, socket: &Wire) {
        let now = Instant::now();
        let rto = self.rto();
        let mut entries = Vec::new();
        self.reliable.packets(RELIABLE, WINDOW, usize::MAX, now, rto, &mut entries);
        entries.append(&mut self.outgoing);
        self.bulk.packets(BULK, BULK_WINDOW, BULK_BURST, now, rto, &mut entries);

        let start = |session: &Session| {
            let mut packet = header(kind::DATA, session.conn);
            session.reliable.write_ack(&mut packet, 1);
            session.bulk.write_ack(&mut packet, BULK_ACK_WORDS);
            packet
        };
        let packet_header = start(self);
        let mut packet = packet_header.clone();
        let empty = packet.len();
        for entry in entries {
            if packet.len() + entry.len() > DATAGRAM && packet.len() > empty {
                self.send_raw(socket, &packet);
                packet.clone_from(&packet_header);
            }
            packet.extend_from_slice(&entry);
        }
        if packet.len() > empty || self.reliable.need_ack || self.bulk.need_ack || now.duration_since(self.last_sent) > KEEPALIVE {
            self.send_raw(socket, &packet);
            self.reliable.need_ack = false;
            self.bulk.need_ack = false;
        }
    }

    fn bye(&mut self, socket: &Wire) {
        let packet = header(kind::BYE, self.conn);
        for _ in 0..3 {
            let _ = socket.send_to(&packet, self.addr);
        }
    }
}

pub enum HostEvent<In> {
    Connected(PeerId),
    Disconnected(PeerId),
    Message(PeerId, In),
}

/// The listening side. `In` is what clients send, `Out` is what the host sends.
pub struct Host<In, Out> {
    socket: Wire,
    peers: Vec<(PeerId, Session)>,
    next_id: PeerId,
    /// Addresses to fire packets at (hole punching), until a deadline.
    punches: Vec<(SocketAddr, Instant)>,
    punch_timer: Instant,
    stun: Option<Stun>,
    dht: Option<Dht>,
    loss: f32,
    _marker: PhantomData<fn(In, Out)>,
}

impl<In: DeserializeOwned, Out: Serialize> Host<In, Out> {
    pub fn bind(addr: impl ToSocketAddrs) -> io::Result<Self> {
        Ok(Self { socket: Wire::bind(addr)?, peers: Vec::new(), next_id: 1, punches: Vec::new(), punch_timer: Instant::now(), stun: None, dht: None, loss: 0.0, _marker: PhantomData })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// Our IPv6 address on the internet, if this machine has one. IPv6 has no address
    /// translation, so it gets through where IPv4 hole punching cannot.
    pub fn v6_addr(&self) -> Option<SocketAddr> {
        self.socket.v6_addr()
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    /// Meets the other side under a join code through the DHT, which nobody runs (see `dht`).
    pub fn meet_by_code(&mut self, code: &str) {
        self.dht = Some(Dht::meet(code, Side::Host));
    }

    /// Where we can be reached, for the note beside our address in the DHT: what it cannot see by
    /// itself. Call it every frame.
    pub fn tell(&mut self, ours: &[SocketAddr]) {
        if let Some(dht) = &mut self.dht {
            dht.tell(ours.to_vec());
        }
    }

    /// See [`meet::Lobby::reach`].
    fn reach(&self, posted: bool, open: bool, waited: Duration) -> doorway::Reach {
        doorway::Reach::of(&self.dht.iter().collect::<Vec<_>>(), posted, open, waited)
    }

    /// Finds out what this socket looks like from the internet: the DHT and a few public servers say it.
    pub fn discover_public_address(&mut self) {
        self.stun.get_or_insert_with(Stun::start);
        self.dht.get_or_insert_with(Dht::mirror);
    }

    /// This host's address as the internet sees it, once somebody has said so.
    pub fn public_addr(&self) -> Option<SocketAddr> {
        self.stun.as_ref().and_then(|stun| stun.public).or(self.dht.as_ref().and_then(|dht| dht.public))
    }

    /// Fires packets at `addr` for a few seconds so this side's router lets it in.
    pub fn punch(&mut self, addr: SocketAddr) {
        self.punch_for(addr, PUNCH_FOR);
    }

    pub fn punch_for(&mut self, addr: SocketAddr, time: Duration) {
        let until = Instant::now() + time;
        match self.punches.iter_mut().find(|(a, _)| *a == addr) {
            Some(entry) => entry.1 = entry.1.max(until),
            None => {
                self.punches.push((addr, until));
                // Full: the ones that have been at it longest give way.
                if self.punches.len() > MAX_TARGETS {
                    self.punches.remove(0);
                }
            }
        }
    }

    /// Test hook: drop this fraction of every outgoing datagram.
    pub fn simulate_loss(&mut self, fraction: f32) {
        self.loss = fraction;
        for (_, session) in &mut self.peers {
            session.loss = fraction;
        }
    }

    /// Accepts connections, reads messages, sends what is queued. Call once per frame.
    pub fn poll(&mut self) -> Vec<HostEvent<In>> {
        let mut events = Vec::new();
        let (socket, peers, stun) = (&self.socket, &mut self.peers, &mut self.stun);
        let dht = &mut self.dht;
        let mut welcomes = Vec::new();
        socket.drain(|packet, from| {
            if let Some(stun) = stun.as_mut()
                && stun.handle(packet) {
                    return;
                }
            if dht.as_mut().is_some_and(|dht| dht.handle(packet, from)) {
                return;
            }
            let Some((kind, conn, body)) = parse(packet) else { return };
            let existing = peers.iter().position(|(_, s)| s.addr == from);
            // The number is a secret of 64 bits: who knows it is that player, wherever they write from.
            let known = peers.iter().position(|(_, s)| s.conn == conn);
            match kind {
                kind::HELLO => {
                    match existing {
                        // (Two ways lead here, or many doors: still one player.)
                        _ if known.is_some() || welcomes.iter().any(|(_, c)| *c == conn) => {}
                        Some(i) => {
                            // Same address, new game session: the old one is gone.
                            events.push(HostEvent::Disconnected(peers[i].0));
                            peers.remove(i);
                            welcomes.push((from, conn));
                        }
                        None => welcomes.push((from, conn)),
                    }
                    let _ = socket.send_to(&header(kind::WELCOME, conn), from);
                }
                kind::DATA => {
                    if let Some(i) = known {
                        // Their router gave them another port, or they changed from cable to
                        // wireless, or they liked another way better than the one we took.
                        peers[i].1.addr = from;
                        peers[i].1.receive(body);
                    }
                }
                kind::BYE => {
                    if let Some(i) = known {
                        peers[i].1.closed = true;
                    }
                }
                _ => {}
            }
        });
        for (addr, conn) in welcomes {
            if !self.peers.iter().any(|(_, s)| s.addr == addr) {
                let mut session = Session::new(addr, conn);
                session.loss = self.loss;
                self.peers.push((self.next_id, session));
                events.push(HostEvent::Connected(self.next_id));
                self.next_id += 1;
            }
        }
        for (id, session) in &mut self.peers {
            session.deliver(|message| events.push(HostEvent::Message(*id, message)));
            if session.closed {
                events.push(HostEvent::Disconnected(*id));
            } else {
                session.flush(&self.socket);
            }
        }
        self.peers.retain(|(_, s)| !s.closed);

        if let Some(dht) = &mut self.dht {
            dht.poll(self.socket.v4());
            for addr in dht.take_peers() {
                if self.public_addr() != Some(addr) {
                    self.punch(addr);
                }
            }
        }
        let now = Instant::now();
        self.punches.retain(|(_, until)| *until > now);
        if now >= self.punch_timer && !self.punches.is_empty() {
            self.punch_timer = now + Duration::from_millis(150);
            for (addr, _) in &self.punches {
                let _ = self.socket.send_to(&header(kind::PUNCH, 0), *addr);
            }
        }
        // (Who is in already need not be looked for.)
        let wanted: Vec<SocketAddr> = self.punches.iter().map(|(a, _)| *a).filter(|a| !self.peers.iter().any(|(_, s)| s.addr.ip() == a.ip())).collect();
        let ours = self.public_addr();
        self.socket.search_wide(&header(kind::PUNCH, 0), &wanted, ours);
        if let Some(stun) = &mut self.stun {
            stun.poll(self.socket.v4());
        }
        events
    }

    pub fn send(&mut self, peer: PeerId, message: &Out) {
        let Ok(body) = bincode::serialize(message) else { return };
        if let Some((_, session)) = self.peers.iter_mut().find(|(id, _)| *id == peer) {
            session.queue(&body);
        }
    }

    /// Sends a bounded large message on a separate reliable stream so gameplay
    /// messages can arrive even when the transfer needs retransmissions.
    pub fn send_bulk(&mut self, peer: PeerId, message: &Out) {
        let Ok(body) = bincode::serialize(message) else { return };
        if let Some((_, session)) = self.peers.iter_mut().find(|(id, _)| *id == peer) {
            session.queue_bulk(&body);
        }
    }

    /// Sends a message where only the newest copy matters (it may be dropped, never resent).
    pub fn send_latest(&mut self, peer: PeerId, message: &Out) {
        let Ok(body) = bincode::serialize(message) else { return };
        if let Some((_, session)) = self.peers.iter_mut().find(|(id, _)| *id == peer) {
            session.queue_latest(&body);
        }
    }

    /// Serialises once and sends reliably to every peer.
    pub fn broadcast(&mut self, message: &Out) {
        let Ok(body) = bincode::serialize(message) else { return };
        for (_, session) in &mut self.peers {
            session.queue(&body);
        }
    }

    /// Serialises once and sends latest-only to every peer.
    pub fn broadcast_latest(&mut self, message: &Out) {
        let Ok(body) = bincode::serialize(message) else { return };
        for (_, session) in &mut self.peers {
            session.queue_latest(&body);
        }
    }

    /// Sends anything queued since the last poll right away.
    pub fn flush(&mut self) {
        for (_, session) in &mut self.peers {
            session.flush(&self.socket);
        }
    }

    /// How long since this peer last sent anything.
    pub fn silent_for(&self, peer: PeerId) -> Option<Duration> {
        self.peers.iter().find(|(id, _)| *id == peer).map(|(_, s)| s.heard.elapsed())
    }

    /// Everyone not heard from for this long: crashed, asleep, or off the network. (Nobody is
    /// dropped for it by itself; that is for the game to say, with `kick`.)
    pub fn silent(&self, limit: Duration) -> Vec<PeerId> {
        self.peers.iter().filter(|(_, s)| s.heard.elapsed() > limit).map(|(id, _)| *id).collect()
    }

    /// Bytes sent so far to all who are here, as the line counts them.
    pub fn carried(&self) -> u64 {
        self.peers.iter().map(|(_, s)| s.carried).sum()
    }

    /// Smoothed round trip to a peer.
    pub fn round_trip(&self, peer: PeerId) -> Option<Duration> {
        self.peers.iter().find(|(id, _)| *id == peer).and_then(|(_, s)| s.srtt).map(Duration::from_secs_f32)
    }

    pub fn kick(&mut self, peer: PeerId) {
        if let Some((_, session)) = self.peers.iter_mut().find(|(id, _)| *id == peer) {
            session.flush(&self.socket);
            session.bye(&self.socket);
        }
        self.peers.retain(|(id, _)| *id != peer);
    }
}

impl<In, Out> Drop for Host<In, Out> {
    fn drop(&mut self) {
        for (_, session) in &mut self.peers {
            session.bye(&self.socket);
        }
    }
}

pub enum ClientEvent<In> {
    Message(In),
    Disconnected,
}

/// The joining side. `In` is what the host sends, `Out` is what this client sends.
///
/// A client can be created before it knows where the host is ([`Client::open`])
/// and given addresses later ([`Client::add_candidates`]); it says hello to all
/// of them until one answers.
pub struct Client<In, Out> {
    socket: Wire,
    candidates: Vec<SocketAddr>,
    session: Session,
    established: bool,
    hello_timer: Instant,
    reported_close: bool,
    stun: Option<Stun>,
    dht: Option<Dht>,
    _marker: PhantomData<fn(In, Out)>,
}

impl<In: DeserializeOwned, Out: Serialize> Client<In, Out> {
    /// Starts joining `addr` (any form `ToSocketAddrs` takes).
    pub fn connect(addr: impl ToSocketAddrs) -> io::Result<Self> {
        let targets: Vec<SocketAddr> = addr.to_socket_addrs()?.collect();
        if targets.is_empty() {
            return Err(io::Error::new(ErrorKind::InvalidInput, "address did not resolve"));
        }
        let mut client = Self::open()?;
        client.add_candidates(&targets);
        Ok(client)
    }

    /// A client with no host yet.
    pub fn open() -> io::Result<Self> {
        let socket = Wire::bind("0.0.0.0:0")?;
        let placeholder = SocketAddr::from(([0, 0, 0, 0], 0));
        Ok(Self {
            socket,
            candidates: Vec::new(),
            session: Session::new(placeholder, random_u64()),
            established: false,
            hello_timer: Instant::now(),
            reported_close: false,
            stun: None, dht: None,
            _marker: PhantomData,
        })
    }

    /// More places the host might be reachable (LAN, public, forwarded).
    pub fn add_candidates(&mut self, addrs: &[SocketAddr]) {
        for addr in addrs {
            // Loopback stands in for "this machine" when the host advertised 0.0.0.0.
            let addr = if addr.ip().is_unspecified() { SocketAddr::from(([127, 0, 0, 1], addr.port())) } else { *addr };
            if !self.candidates.contains(&addr) {
                // (The oldest give way: under a code used before, those are from earlier evenings.)
                if self.candidates.len() >= MAX_TARGETS {
                    self.candidates.remove(0);
                }
                self.candidates.push(addr);
                self.hello_timer = Instant::now();
            }
        }
    }

    /// Meets the other side under a join code through the DHT, which nobody runs (see `dht`).
    pub fn meet_by_code(&mut self, code: &str) {
        self.dht = Some(Dht::meet(code, Side::Guest));
    }

    /// Where we can be reached, for the note beside our address in the DHT: what it cannot see by
    /// itself. Call it every frame.
    pub fn tell(&mut self, ours: &[SocketAddr]) {
        if let Some(dht) = &mut self.dht {
            dht.tell(ours.to_vec());
        }
    }

    /// Finds out what this socket looks like from the internet: the DHT and a few public servers say it.
    pub fn discover_public_address(&mut self) {
        self.stun.get_or_insert_with(Stun::start);
        self.dht.get_or_insert_with(Dht::mirror);
    }

    pub fn public_addr(&self) -> Option<SocketAddr> {
        self.stun.as_ref().and_then(|stun| stun.public).or(self.dht.as_ref().and_then(|dht| dht.public))
    }

    /// See [`Host::v6_addr`].
    pub fn v6_addr(&self) -> Option<SocketAddr> {
        self.socket.v6_addr()
    }

    pub fn local_port(&self) -> u16 {
        self.socket.local_addr().map_or(0, |a| a.port())
    }

    pub fn simulate_loss(&mut self, fraction: f32) {
        self.session.loss = fraction;
    }

    pub fn poll(&mut self) -> Vec<ClientEvent<In>> {
        let mut events = Vec::new();
        let (socket, session, stun) = (&self.socket, &mut self.session, &mut self.stun);
        let dht = &mut self.dht;
        let established = &mut self.established;
        let mut punched_from = Vec::new();
        socket.drain(|packet, from| {
            if let Some(stun) = stun.as_mut()
                && stun.handle(packet) {
                    return;
                }
            if dht.as_mut().is_some_and(|dht| dht.handle(packet, from)) {
                return;
            }
            let Some((kind, conn, body)) = parse(packet) else { return };
            match kind {
                // The connection id is a 64-bit secret, so a welcome carrying it is genuine even
                // from an address we did not list (routers can remap the host's port).
                kind::WELCOME if conn == session.conn && !*established => {
                    session.addr = from;
                    session.heard = Instant::now();
                    *established = true;
                }
                // The host's router gave it a port nobody could predict (a "symmetric" NAT), but
                // its punch got through to us: answer the address it really came from.
                kind::PUNCH if !*established && punched_from.len() < 4 => punched_from.push(from),
                kind::DATA if *established && conn == session.conn => {
                    session.addr = from;
                    session.receive(body);
                }
                kind::BYE if *established && conn == session.conn => session.closed = true,
                _ => {}
            }
        });
        self.add_candidates(&punched_from);
        if self.established {
            // Found each other: no more questions.
            self.dht = None;
        } else if let Some(dht) = &mut self.dht {
            dht.poll(self.socket.v4());
            let mut found = dht.take_peers();
            // (Our own address is under the code too. It is not the host's.)
            let own = self.public_addr();
            found.retain(|a| Some(*a) != own);
            self.add_candidates(&found);
        }
        if self.established {
            self.session.deliver(|message| events.push(ClientEvent::Message(message)));
            if !self.session.closed {
                self.session.flush(&self.socket);
            }
        } else if Instant::now() >= self.hello_timer {
            self.hello_timer = Instant::now() + HELLO_EVERY;
            let hello = header(kind::HELLO, self.session.conn);
            for addr in &self.candidates {
                let _ = self.socket.send_to(&hello, *addr);
            }
        }
        let ours = self.public_addr();
        let wanted: &[SocketAddr] = if self.established { &[] } else { &self.candidates };
        self.socket.search_wide(&header(kind::HELLO, self.session.conn), wanted, ours);
        if let Some(stun) = &mut self.stun {
            stun.poll(self.socket.v4());
        }
        if self.session.closed && !self.reported_close {
            self.reported_close = true;
            events.push(ClientEvent::Disconnected);
        }
        events
    }

    pub fn send(&mut self, message: &Out) {
        if let Ok(body) = bincode::serialize(message) {
            self.session.queue(&body);
        }
    }

    /// Sends a bounded large message independently of normal gameplay messages.
    pub fn send_bulk(&mut self, message: &Out) {
        if let Ok(body) = bincode::serialize(message) {
            self.session.queue_bulk(&body);
        }
    }

    pub fn send_latest(&mut self, message: &Out) {
        if let Ok(body) = bincode::serialize(message) {
            self.session.queue_latest(&body);
        }
    }

    pub fn flush(&mut self) {
        if self.established {
            self.session.flush(&self.socket);
        }
    }

    /// Bytes sent so far, as the line counts them.
    pub fn carried(&self) -> u64 {
        self.session.carried
    }

    /// How long since the host last sent anything.
    pub fn silent_for(&self) -> Duration {
        self.session.heard.elapsed()
    }

    pub fn is_connected(&self) -> bool {
        !self.session.closed
    }

    /// Some address to try is known.
    pub fn has_candidates(&self) -> bool {
        !self.candidates.is_empty()
    }

    /// The host answered and the connection is up.
    pub fn is_established(&self) -> bool {
        self.established
    }

    /// Where the host answered from.
    pub fn host_addr(&self) -> Option<SocketAddr> {
        self.established.then_some(self.session.addr)
    }
}

impl<In, Out> Drop for Client<In, Out> {
    fn drop(&mut self) {
        if self.established {
            self.session.bye(&self.socket);
        }
    }
}

/// Accepts `host`, `host:port` or `ip:port`; fills in [`DEFAULT_PORT`] when missing.
pub fn normalize_address(input: &str) -> String {
    let input = input.trim();
    if input.is_empty() {
        format!("127.0.0.1:{DEFAULT_PORT}")
    } else if input.rsplit_once(':').is_some_and(|(_, port)| port.parse::<u16>().is_ok()) {
        input.to_string()
    } else {
        format!("{input}:{DEFAULT_PORT}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use std::net::UdpSocket;

    #[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
    enum Up {
        Hello(String),
        Blob(Vec<u8>),
        Count(u32),
    }

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct Down(u32);

    fn pump<T>(mut step: impl FnMut() -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(value) = step() {
                return value;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "timed out");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A router that gives a line another port in the middle of a game.
    #[test]
    fn a_player_whose_address_changes_stays_the_same_player() {
        let mut host: Host<Up, Down> = Host::bind("127.0.0.1:0").unwrap();
        let there = host.local_addr().unwrap();
        // Two ways lead to the client at once, as with a home address and an outside one.
        let mut client: Client<Down, Up> = Client::connect(there).unwrap();
        let second = UdpSocket::bind("127.0.0.1:0").unwrap();
        second.send_to(&header(kind::HELLO, client.session.conn), there).unwrap();
        let mut joined = 0;
        let (mut left, mut heard) = (0, Vec::new());
        let start = Instant::now();
        let mut moved = false;
        client.send(&Up::Count(1));
        while start.elapsed() < Duration::from_secs(5) && heard.len() < 2 {
            for event in host.poll() {
                match event {
                    HostEvent::Connected(_) => joined += 1,
                    HostEvent::Disconnected(_) => left += 1,
                    HostEvent::Message(_, m) => heard.push(m),
                }
            }
            client.poll();
            if heard.len() == 1 && !moved {
                moved = true;
                client.socket = Wire::bind("127.0.0.1:0").unwrap();
                client.send(&Up::Count(2));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!((joined, left, heard), (1, 0, vec![Up::Count(1), Up::Count(2)]));
        host.send(1, &Down(7));
        pump(|| {
            host.poll();
            client.poll().into_iter().find_map(|e| matches!(e, ClientEvent::Message(Down(7))).then_some(()))
        });
    }

    #[test]
    fn round_trip_including_large_frames() {
        let mut host: Host<Up, Down> = Host::bind("127.0.0.1:0").unwrap();
        let mut client: Client<Down, Up> = Client::connect(host.local_addr().unwrap()).unwrap();
        let big = vec![7u8; 300_000];
        client.send(&Up::Hello("ada".into()));
        client.send(&Up::Blob(big.clone()));

        let mut seen = Vec::new();
        let peer = pump(|| {
            client.poll();
            for event in host.poll() {
                match event {
                    HostEvent::Connected(_) => {}
                    HostEvent::Message(id, message) => seen.push((id, message)),
                    HostEvent::Disconnected(_) => panic!("unexpected disconnect"),
                }
            }
            (seen.len() == 2).then(|| seen[0].0)
        });
        assert_eq!(seen[0].1, Up::Hello("ada".into()));
        assert_eq!(seen[1].1, Up::Blob(big));

        host.send(peer, &Down(1));
        host.broadcast(&Down(2));
        let mut got = Vec::new();
        pump(|| {
            host.poll();
            for event in client.poll() {
                if let ClientEvent::Message(m) = event {
                    got.push(m);
                }
            }
            (got.len() == 2).then_some(())
        });
        assert_eq!(got, vec![Down(1), Down(2)]);

        drop(client);
        pump(|| host.poll().into_iter().any(|e| matches!(e, HostEvent::Disconnected(id) if id == peer)).then_some(()));
        assert_eq!(host.peer_count(), 0);
    }

    #[test]
    fn reliable_messages_survive_heavy_loss_in_order() {
        let mut host: Host<Up, Down> = Host::bind("127.0.0.1:0").unwrap();
        let mut client: Client<Down, Up> = Client::connect(host.local_addr().unwrap()).unwrap();
        host.simulate_loss(0.3);
        client.simulate_loss(0.3);
        for i in 0..500 {
            client.send(&Up::Count(i));
        }
        client.send(&Up::Blob(vec![3; 40_000]));
        let mut got = Vec::new();
        pump(|| {
            client.poll();
            for event in host.poll() {
                if let HostEvent::Message(_, m) = event {
                    got.push(m);
                }
            }
            (got.len() == 501).then_some(())
        });
        let expected: Vec<Up> = (0..500).map(Up::Count).chain([Up::Blob(vec![3; 40_000])]).collect();
        assert_eq!(got, expected);
    }

    #[test]
    fn a_large_recording_cannot_hold_up_gameplay_messages() {
        let mut host: Host<Up, Down> = Host::bind("127.0.0.1:0").unwrap();
        let mut client: Client<Down, Up> = Client::connect(host.local_addr().unwrap()).unwrap();
        host.simulate_loss(0.03);
        client.simulate_loss(0.03);
        let large = Up::Blob(vec![19; MAX_FRAME + 72_000]);
        client.send_bulk(&large);
        client.send(&Up::Count(42));
        client.send_latest(&Up::Count(43));
        let mut got = Vec::new();
        pump(|| {
            client.poll();
            for event in host.poll() {
                if let HostEvent::Message(_, message) = event {
                    got.push(message);
                }
            }
            got.contains(&large).then_some(())
        });
        assert!(got.iter().position(|message| *message == Up::Count(42)).unwrap() < got.iter().position(|message| *message == large).unwrap());
        // Latest-only delivery can legitimately be lost. When received, it
        // also arrives without waiting for the big reliable transfer.
        if let Some(index) = got.iter().position(|message| *message == Up::Count(43)) {
            assert!(index < got.iter().position(|message| *message == large).unwrap());
        }
    }

    #[test]
    fn latest_only_messages_arrive_newest_wins() {
        let mut host: Host<Up, Down> = Host::bind("127.0.0.1:0").unwrap();
        let mut client: Client<Down, Up> = Client::connect(host.local_addr().unwrap()).unwrap();
        let peer = pump(|| {
            client.poll();
            host.poll().into_iter().find_map(|e| if let HostEvent::Connected(id) = e { Some(id) } else { None })
        });
        // A big latest-only message is fragmented and reassembled.
        let big = Up::Blob(vec![9; 20_000]);
        client.send_latest(&big);
        let got = pump(|| {
            client.poll();
            host.poll().into_iter().find_map(|e| if let HostEvent::Message(_, m) = e { Some(m) } else { None })
        });
        assert_eq!(got, big);
        // Several in one frame: they arrive in order and none is older than the last.
        for i in 0..5 {
            host.send_latest(peer, &Down(i));
        }
        let mut last = None;
        pump(|| {
            host.poll();
            for event in client.poll() {
                if let ClientEvent::Message(Down(n)) = event {
                    assert!(last.is_none_or(|l| n > l));
                    last = Some(n);
                }
            }
            (last == Some(4)).then_some(())
        });
    }

    #[test]
    fn a_client_finds_the_host_among_candidates() {
        let mut host: Host<Up, Down> = Host::bind("127.0.0.1:0").unwrap();
        let port = host.local_addr().unwrap().port();
        let mut client: Client<Down, Up> = Client::open().unwrap();
        // Wrong guesses first, like an internet address that does not route back home.
        client.add_candidates(&["127.0.0.1:1".parse().unwrap(), SocketAddr::from(([127, 0, 0, 1], port))]);
        client.send(&Up::Hello("x".into()));
        pump(|| {
            client.poll();
            host.poll().into_iter().any(|e| matches!(e, HostEvent::Message(_, Up::Hello(_)))).then_some(())
        });
        assert!(client.is_established());
    }

    #[test]
    fn addresses_get_a_default_port() {
        assert_eq!(normalize_address(""), format!("127.0.0.1:{DEFAULT_PORT}"));
        assert_eq!(normalize_address("example.org"), format!("example.org:{DEFAULT_PORT}"));
        assert_eq!(normalize_address(" 10.0.0.2:9000 "), "10.0.0.2:9000");
    }
}
