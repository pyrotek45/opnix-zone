//! Join codes, and the message boards that are their second way to work.
//!
//! **Two ways at once, and either is enough.** [`crate::dht`] belongs to no one and cannot close.
//! Public boards answer sooner, carry every address a player has (IPv6 and forwarded ports as
//! well) and cover networks that block the DHT. They were left out once, and friends stopped
//! finding each other: so they stay, several of them, each run by somebody else. If all of them
//! closed, codes would still work. Within one house a board of our own does ([`crate::house`]).
//! `OPNIX_BOARD` names other boards instead, or `none`.
//!
//! A host gets a short code like `K7Q4MZ`. Host and joiner both post where
//! they can be reached (LAN address, the public address STUN reported, a
//! UPnP-forwarded port, IPv6) under a topic derived from the code on public
//! message boards. Each reads the other's post and starts sending packets to
//! every address it lists; the host "punches" toward the joiner so its router
//! lets the joiner's packets in. After that the boards are not needed: the
//! game traffic goes directly between players.
//!
//! **Several boards at once.** Both sides use every board in the list, and one
//! that works is enough (see [`Boards::chosen`]).
//!
//! **Light on the boards.** Nothing polls. Each side holds one connection per
//! board that the board pushes messages down, posts only when an address
//! changes, and backs off when a board is in trouble. A lobby open all evening
//! costs a board one idle connection and a handful of short posts.
//!
//! **Private.** Posts carry addresses, so they are encrypted with a key
//! stretched from the code, and the topic name does not give the code away.
//! Never game data.
//!
//! All of it happens on background threads, so a slow network never stalls a frame.

use crate::mqtt::Mqtt;
use ring::{aead, pbkdf2};
use std::{
    collections::HashSet,
    io::{self, BufRead, BufReader},
    net::SocketAddr,
    num::NonZeroU32,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Unambiguous characters (no 0/O, 1/I/L).
const ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
const CODE_LEN: usize = 6;
/// A host's post is refreshed this often, well inside the boards' message lifetime.
const REFRESH: Duration = Duration::from_secs(3 * 3600);
/// Boards outside that anyone may use. Any one of them working is enough.
const PUBLIC_BOARDS: &str = "https://ntfy.sh,mqtt://broker.hivemq.com:1883,mqtt://broker.emqx.io:1883";
/// When a joiner repeats its post, in case the host was not listening yet.
const JOINER_REPEATS: [u64; 3] = [2, 8, 18];

/// A public message board.
pub trait Board: Send + Sync + 'static {
    /// Posts a line to a topic. A later post in the same `slot` replaces the earlier one on
    /// boards that can do that.
    fn post(&self, topic: &str, slot: &str, message: &str) -> io::Result<()>;
    /// Hands over every recent line on `topic`, then new ones as they come, until `stop`.
    /// Returns an error when the board is unreachable; the caller waits and tries again.
    fn follow(&self, topic: &str, stop: &dyn Fn() -> bool, line: &mut dyn FnMut(String)) -> io::Result<()>;
    /// Takes back the post in `slot`, on boards that keep posts until told otherwise.
    fn retract(&self, _topic: &str, _slot: &str) {}
    /// Whether it reaches further than our own network.
    fn is_outside(&self) -> bool {
        true
    }
}

/// An ntfy server (<https://ntfy.sh> or self-hosted).
pub struct Ntfy {
    pub base: String,
}

/// Asks with ring's sealing (the newer kind needs a C compiler for each system it is built for), and gives up on a board that is silent for `patience`.
#[allow(deprecated)]
pub(crate) fn caller(patience: Duration) -> ureq::Agent {
    let sealing = ureq::tls::TlsConfig::builder().unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider())).build();
    ureq::Agent::config_builder().tls_config(sealing).timeout_connect(Some(Duration::from_secs(8))).timeout_per_read(Some(patience)).build().into()
}

impl Board for Ntfy {
    fn post(&self, topic: &str, _: &str, message: &str) -> io::Result<()> {
        caller(Duration::from_secs(8)).post(format!("{}/{topic}", self.base.trim_end_matches('/'))).send(message).map(|_| ()).map_err(io::Error::other)
    }

    fn follow(&self, topic: &str, stop: &dyn Fn() -> bool, line: &mut dyn FnMut(String)) -> io::Result<()> {
        // One long-lived response. The server sends a blank line every 45 s to show it is alive.
        let url = format!("{}/{topic}/raw?since=6h", self.base.trim_end_matches('/'));
        let body = caller(Duration::from_secs(100)).get(&url).call().map_err(io::Error::other)?.into_body().into_reader();
        for text in BufReader::new(body).lines() {
            if stop() {
                return Ok(());
            }
            let text = text?;
            if !text.is_empty() {
                line(text);
            }
        }
        Err(io::ErrorKind::UnexpectedEof.into())
    }
}

/// An MQTT broker, `host:port`.
pub struct Broker {
    pub address: String,
}

impl Broker {
    fn path(topic: &str, slot: &str) -> String {
        format!("opnix-zone/{topic}/{slot}")
    }
}

impl Board for Broker {
    fn post(&self, topic: &str, slot: &str, message: &str) -> io::Result<()> {
        let mut link = Mqtt::connect(&self.address)?;
        link.publish(&Self::path(topic, slot), message)?;
        link.close();
        Ok(())
    }

    fn follow(&self, topic: &str, stop: &dyn Fn() -> bool, line: &mut dyn FnMut(String)) -> io::Result<()> {
        let mut link = Mqtt::connect(&self.address)?;
        link.subscribe(&Self::path(topic, "#"))?;
        while !stop() {
            if let Some((_, text)) = link.receive()?
                && !text.is_empty()
            {
                line(text);
            }
        }
        link.close();
        Ok(())
    }

    fn retract(&self, topic: &str, slot: &str) {
        let _ = self.post(topic, slot, "");
    }
}

/// An in-process board, for tests and same-machine play.
#[derive(Clone, Default)]
pub struct MemoryBoard(Arc<Mutex<Vec<(String, String)>>>);

impl Board for MemoryBoard {
    fn post(&self, topic: &str, _: &str, message: &str) -> io::Result<()> {
        self.0.lock().map_err(|_| io::Error::other("poisoned"))?.push((topic.into(), message.into()));
        Ok(())
    }

    fn follow(&self, topic: &str, stop: &dyn Fn() -> bool, line: &mut dyn FnMut(String)) -> io::Result<()> {
        let mut at = 0;
        while !stop() {
            let fresh: Vec<_> = self.0.lock().map_err(|_| io::Error::other("poisoned"))?.iter().skip(at).cloned().collect();
            at += fresh.len();
            fresh.into_iter().filter(|(t, _)| t == topic).for_each(|(_, m)| line(m));
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }
}

/// The boards to meet on. Any one of them working is enough.
#[derive(Clone)]
pub struct Boards(pub Vec<Arc<dyn Board>>);

impl From<Arc<dyn Board>> for Boards {
    fn from(board: Arc<dyn Board>) -> Self {
        Self(vec![board])
    }
}

impl Boards {
    /// The local network ([`crate::house`]) and the public boards, or the comma-separated
    /// `OPNIX_BOARD` list instead of those if it is set
    /// (`https://ntfy.example.org,mqtt://broker.example.org:1883`; `none` for nothing outside).
    pub fn chosen() -> Self {
        let list = std::env::var("OPNIX_BOARD").unwrap_or_else(|_| PUBLIC_BOARDS.into());
        let outside = if list == "none" { Vec::new() } else { Self::parse(&list).0 };
        Self(Self::home().0.into_iter().chain(outside).collect())
    }

    /// The local network alone.
    pub fn home() -> Self {
        Self(vec![Arc::new(crate::house::House::default())])
    }

    pub fn parse(list: &str) -> Self {
        let board = |entry: &str| -> Arc<dyn Board> {
            match entry.strip_prefix("mqtt://") {
                Some(address) if address.contains(':') => Arc::new(Broker { address: address.into() }),
                Some(address) => Arc::new(Broker { address: format!("{address}:1883") }),
                None => Arc::new(Ntfy { base: entry.into() }),
            }
        };
        Self(list.split(',').map(str::trim).filter(|e| !e.is_empty()).map(board).collect())
    }
}

/// A fresh random join code.
pub fn new_code() -> String {
    let mut x = super::random_u64();
    (0..CODE_LEN)
        .map(|_| {
            let c = ALPHABET[(x % ALPHABET.len() as u64) as usize] as char;
            x /= ALPHABET.len() as u64;
            c
        })
        .collect()
}

/// Uppercases and strips spaces and dashes; `None` if it cannot be a code.
pub fn normalize_code(text: &str) -> Option<String> {
    let code: String = text.chars().filter(|c| !matches!(c, ' ' | '-')).map(|c| c.to_ascii_uppercase()).collect();
    (code.len() == CODE_LEN && code.bytes().all(|b| ALPHABET.contains(&b))).then_some(code)
}

/// Shown to players as `K7Q-4MZ`.
pub fn pretty_code(code: &str) -> String {
    if code.len() == CODE_LEN { format!("{}-{}", &code[..3], &code[3..]) } else { code.to_string() }
}

/// The number both sides look a code up under in the DHT (see [`crate::dht`]). Slow on
/// purpose, like the other secrets here.
pub(crate) fn lookup_id(code: &str) -> [u8; 20] {
    stretched(code, b"opnix-zone-dht-v2")
}

/// Bytes made from a code, slowly; others for each purpose.
pub(crate) fn stretched<const N: usize>(code: &str, purpose: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, NonZeroU32::new(60_000).unwrap(), purpose, code.as_bytes(), &mut out);
    out
}

/// What a code turns into: the topic to meet on and the key posts are sealed with.
pub(crate) struct Secret {
    topic: String,
    key: aead::LessSafeKey,
}

impl Secret {
    /// Deliberately slow (tens of milliseconds): someone reading a public board cannot try
    /// every code to find the one behind a topic.
    pub(crate) fn new(code: &str) -> Self {
        let mut out = [0u8; 48];
        let rounds = NonZeroU32::new(60_000).unwrap();
        pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, rounds, b"opnix-zone-meet-v2", code.as_bytes(), &mut out);
        let key = aead::UnboundKey::new(&aead::CHACHA20_POLY1305, &out[16..]).expect("a 32-byte key");
        Self { topic: format!("oz2{}", hex(&out[..16])), key: aead::LessSafeKey::new(key) }
    }

    pub(crate) fn seal(&self, text: &str) -> String {
        let mut nonce = [0u8; 12];
        nonce[..8].copy_from_slice(&super::random_u64().to_le_bytes());
        nonce[8..].copy_from_slice(&super::random_u64().to_le_bytes()[..4]);
        let mut body = text.as_bytes().to_vec();
        if self.key.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(nonce), aead::Aad::empty(), &mut body).is_err() {
            return String::new();
        }
        hex(&nonce) + &hex(&body)
    }

    pub(crate) fn open(&self, line: &str) -> Option<String> {
        let bytes = unhex(line.trim())?;
        let (nonce, body) = bytes.split_at_checked(12)?;
        let mut body = body.to_vec();
        let plain = self.key.open_in_place(aead::Nonce::try_assume_unique_for_key(nonce).ok()?, aead::Aad::empty(), &mut body).ok()?;
        String::from_utf8(plain.to_vec()).ok()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect();
    digits.filter(|d| d.len() % 2 == 0).map(|d| d.chunks(2).map(|p| p[0] << 4 | p[1]).collect())
}

pub(crate) fn list(addrs: &[SocketAddr]) -> String {
    addrs.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

pub(crate) fn parse_list(text: &str) -> Vec<SocketAddr> {
    text.split(',').filter_map(|a| a.trim().parse().ok()).collect()
}

/// What the game thread and the board thread share.
#[derive(Default)]
struct Shared {
    /// Where we can be reached (set by the game).
    ours: Vec<SocketAddr>,
    /// Where the other side says it can be reached (set by the board thread).
    theirs: Vec<SocketAddr>,
    /// Joiners announced since the last take (host side).
    joiners: Vec<Vec<SocketAddr>>,
    /// The last problem with each board (`None` = fine or not tried yet), for the UI.
    trouble: Vec<Option<String>>,
    /// A board that reaches beyond this network has our addresses.
    listed: bool,
    /// The host's post was found (joiner side).
    found: bool,
    stop: bool,
}

/// One side of a rendezvous; dropping it stops the board thread.
pub struct Rendezvous {
    pub code: String,
    shared: Arc<Mutex<Shared>>,
}

impl Rendezvous {
    /// Host side: publishes our addresses under `code` and collects joiners to punch toward.
    pub fn host(boards: impl Into<Boards>, code: String) -> Self {
        Self::start(boards.into(), code, "h".into(), |line, shared, seen| {
            // Every distinct post counts, a joiner's repeats too: each reopens our router for it.
            if let Some(rest) = line.strip_prefix("OZC ")
                && seen.insert(rest.to_string())
                && let Some((_, addrs)) = rest.split_once(' ')
            {
                shared.joiners.push(parse_list(addrs));
            }
        })
    }

    /// Joiner side: posts our addresses and watches for the host's.
    pub fn join(boards: impl Into<Boards>, code: String) -> Self {
        let slot = format!("c{:x}", super::random_u64());
        Self::start(boards.into(), code, slot, |line, shared, _| {
            if let Some(rest) = line.strip_prefix("OZH ") {
                // Boards can disagree (one may still show an older post): try everything.
                for addr in parse_list(rest) {
                    if !shared.theirs.contains(&addr) {
                        shared.theirs.push(addr);
                    }
                }
                shared.found = true;
            }
        })
    }

    fn start(boards: Boards, code: String, slot: String, handle: fn(&str, &mut Shared, &mut HashSet<String>)) -> Self {
        let shared = Arc::new(Mutex::new(Shared { trouble: vec![None; boards.0.len()], ..Default::default() }));
        let (outer, name) = (shared.clone(), code.clone());
        std::thread::spawn(move || {
            let secret = Arc::new(Secret::new(&name));
            let sealer = secret.clone();
            // Shared by the boards, so one post read on three boards counts once.
            let seen = Arc::new(Mutex::new(HashSet::new()));
            for (index, board) in boards.0.into_iter().enumerate() {
                let (shared, secret, seen, reader) = (outer.clone(), secret.clone(), seen.clone(), board.clone());
                std::thread::spawn(move || {
                    let stop = || shared.lock().map_or(true, |s| s.stop);
                    let mut wait = Backoff::default();
                    while !stop() {
                        let began = Instant::now();
                        let result = reader.follow(&secret.topic, &stop, &mut |line| {
                            if let Some(text) = secret.open(&line)
                                && let (Ok(mut s), Ok(mut seen)) = (shared.lock(), seen.lock())
                            {
                                handle(&text, &mut s, &mut seen);
                            }
                        });
                        // A connection that held for a while was fine; it just ended.
                        if began.elapsed() > Duration::from_secs(60) {
                            wait = Backoff::default();
                        } else if let Err(e) = result {
                            report(&shared, index, Some(format!("{e}")));
                        }
                        wait.sleep(&stop);
                    }
                });
                let (shared, secret, slot) = (outer.clone(), sealer.clone(), slot.clone());
                std::thread::spawn(move || post_loop(&shared, &secret, &*board, index, &slot));
            }
        });
        Self { code, shared }
    }

    /// Tells the board thread where we can be reached.
    pub fn set_ours(&self, addrs: Vec<SocketAddr>) {
        if let Ok(mut s) = self.shared.lock()
            && s.ours != addrs {
                s.ours = addrs;
            }
    }

    /// Joiner: the host's addresses, once its post is found.
    pub fn host_addrs(&self) -> Vec<SocketAddr> {
        self.shared.lock().map(|s| s.theirs.clone()).unwrap_or_default()
    }

    /// Whether friends elsewhere can read where we are.
    pub fn is_listed(&self) -> bool {
        self.shared.lock().is_ok_and(|s| s.listed)
    }

    pub fn found_host(&self) -> bool {
        self.shared.lock().is_ok_and(|s| s.found)
    }

    /// Host: joiners who announced themselves since the last call.
    pub fn take_joiners(&self) -> Vec<Vec<SocketAddr>> {
        self.shared.lock().map(|mut s| std::mem::take(&mut s.joiners)).unwrap_or_default()
    }

    /// What is wrong, if every board has a problem. One that works is all it takes.
    pub fn trouble(&self) -> Option<String> {
        let shared = self.shared.lock().ok()?;
        (!shared.trouble.is_empty() && shared.trouble.iter().all(Option::is_some)).then(|| shared.trouble.first().cloned().flatten()).flatten()
    }
}

impl Drop for Rendezvous {
    fn drop(&mut self) {
        if let Ok(mut s) = self.shared.lock() {
            s.stop = true;
        }
    }
}

fn report(shared: &Mutex<Shared>, board: usize, trouble: Option<String>) {
    if let Ok(mut s) = shared.lock() {
        s.trouble[board] = trouble;
    }
}

/// Waits longer after each failure, so a board in trouble is never hammered.
#[derive(Default)]
struct Backoff(u32);

impl Backoff {
    fn sleep(&mut self, stop: &dyn Fn() -> bool) {
        let seconds = (3u64 << self.0.min(6)).min(120);
        self.0 += 1;
        // Up to a quarter more, so lobbies that lost a board together do not return together.
        let millis = seconds * 1000 + super::random_u64() % (seconds * 250);
        let until = Instant::now() + Duration::from_millis(millis);
        while Instant::now() < until && !stop() {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Keeps one board told where we are: on every change, and rarely otherwise.
fn post_loop(shared: &Mutex<Shared>, secret: &Secret, board: &dyn Board, index: usize, slot: &str) {
    let hosting = slot == "h";
    let mut posted: Option<(String, Instant)> = None;
    let mut began: Option<Instant> = None;
    let mut repeats = 0;
    let mut wait = Backoff::default();
    let stop = || shared.lock().map_or(true, |s| s.stop);
    loop {
        let (ours, stopped) = shared.lock().map_or((Vec::new(), true), |s| (s.ours.clone(), s.stop));
        if stopped {
            if posted.is_some() {
                board.retract(&secret.topic, slot);
            }
            return;
        }
        let addrs = list(&ours);
        let due = match (&posted, began) {
            (Some((last, at)), Some(began)) => {
                let repeat = !hosting && JOINER_REPEATS.get(repeats).is_some_and(|s| began.elapsed() > Duration::from_secs(*s));
                repeats += repeat as usize;
                *last != addrs || repeat || hosting && at.elapsed() > REFRESH
            }
            _ => true,
        };
        if !ours.is_empty() && due {
            began.get_or_insert_with(Instant::now);
            // (The repeat number makes each of a joiner's posts a new one to the host.)
            let message = if hosting { format!("OZH {addrs}") } else { format!("OZC {slot}.{repeats} {addrs}") };
            match board.post(&secret.topic, slot, &secret.seal(&message)) {
                Ok(()) => {
                    posted = Some((addrs, Instant::now()));
                    wait = Backoff::default();
                    report(shared, index, None);
                    if board.is_outside()
                        && let Ok(mut s) = shared.lock()
                    {
                        s.listed = true;
                    }
                }
                Err(e) => {
                    report(shared, index, Some(format!("{e}")));
                    wait.sleep(&stop);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Client, Host, HostEvent};
    use std::time::Instant;

    #[test]
    fn codes_are_short_unambiguous_and_forgiving() {
        let code = new_code();
        assert_eq!(code.len(), CODE_LEN);
        assert_eq!(normalize_code(&pretty_code(&code).to_lowercase()), Some(code.clone()));
        assert_eq!(normalize_code("k7q 4mz"), Some("K7Q4MZ".into()));
        assert_eq!(normalize_code("192.168.1.4"), None);
        assert_eq!(normalize_code("IOU0L1"), None);
    }

    #[test]
    fn a_join_code_connects_two_players() {
        let board: Arc<dyn Board> = Arc::new(MemoryBoard::default());
        let mut host: Host<u32, u32> = Host::bind("127.0.0.1:0").unwrap();
        let host_side = Rendezvous::host(board.clone(), new_code());
        // The host advertises a dead address first, then the real one.
        host_side.set_ours(vec!["127.0.0.1:9".parse().unwrap(), host.local_addr().unwrap()]);

        let mut client: Client<u32, u32> = Client::open().unwrap();
        let joiner = Rendezvous::join(board, host_side.code.clone());
        joiner.set_ours(vec![SocketAddr::from(([127, 0, 0, 1], client.local_port()))]);
        client.send(&7);

        let start = Instant::now();
        let (mut punched, mut delivered) = (0, false);
        loop {
            client.add_candidates(&joiner.host_addrs());
            for addrs in host_side.take_joiners() {
                for addr in addrs {
                    host.punch(addr);
                    punched += 1;
                }
            }
            client.poll();
            delivered |= host.poll().into_iter().any(|e| matches!(e, HostEvent::Message(_, 7)));
            // (Either may get through first: ours to the host's posted address, or its punch to us.)
            if delivered && punched > 0 && client.is_established() {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "never met");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn posts_are_sealed_and_topics_hide_the_code() {
        let (ours, other) = (Secret::new("K7Q4MZ"), Secret::new("K7Q4MY"));
        let post = ours.seal("OZH 203.0.113.9:27650");
        assert!(!post.contains("203") || !post.contains("113.9"));
        assert!(!ours.topic.to_ascii_uppercase().contains("K7Q4MZ"));
        assert_eq!(ours.open(&post).as_deref(), Some("OZH 203.0.113.9:27650"));
        assert_eq!(other.open(&post), None);
        assert_eq!(ours.open("not a post"), None);
        assert_ne!(ours.topic, other.topic);
    }

    /// A stand-in for ntfy.sh that counts what it is asked for.
    fn fake_ntfy() -> (String, Arc<Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (requests, posts) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::<String>::new())));
        let log = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (mut stream, log, posts) = (stream.unwrap(), log.clone(), posts.clone());
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let (mut first, mut length) = (String::new(), 0);
                    reader.read_line(&mut first).unwrap();
                    loop {
                        let mut header = String::new();
                        reader.read_line(&mut header).unwrap();
                        if let Some(n) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                            length = n.trim().parse().unwrap();
                        }
                        if header.trim().is_empty() {
                            break;
                        }
                    }
                    log.lock().unwrap().push(first.clone());
                    if first.starts_with("POST") {
                        let mut body = vec![0; length];
                        reader.read_exact(&mut body).unwrap();
                        posts.lock().unwrap().push(String::from_utf8(body).unwrap());
                        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        return;
                    }
                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
                    let mut at = 0;
                    loop {
                        let fresh: Vec<String> = posts.lock().unwrap()[at..].to_vec();
                        at += fresh.len();
                        for post in fresh {
                            if stream.write_all(format!("{:x}\r\n{post}\n\r\n", post.len() + 1).as_bytes()).is_err() {
                                return;
                            }
                        }
                        std::thread::sleep(Duration::from_millis(20));
                    }
                });
            }
        });
        (base, requests)
    }

    fn meet(boards: Boards, idle: Duration) {
        let code = new_code();
        let host = Rendezvous::host(boards.clone(), code.clone());
        host.set_ours(vec!["203.0.113.1:27650".parse().unwrap()]);
        std::thread::sleep(idle);
        let joiner = Rendezvous::join(boards, code);
        joiner.set_ours(vec!["203.0.113.2:40000".parse().unwrap()]);
        let start = Instant::now();
        let mut joined = Vec::new();
        while !(joiner.found_host() && !joined.is_empty()) {
            joined.extend(host.take_joiners());
            assert!(start.elapsed() < Duration::from_secs(15), "never met: {:?} {:?}", host.trouble(), joiner.trouble());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(joiner.host_addrs(), vec!["203.0.113.1:27650".parse().unwrap()]);
        assert_eq!(joined[0], vec!["203.0.113.2:40000".parse().unwrap()]);
        assert_eq!(host.trouble(), None);
    }

    /// The old code polled every 1.5 s for as long as a lobby was open. An idle lobby must
    /// cost the board nothing, and a dead board must not get in the way.
    #[test]
    fn meeting_costs_a_board_four_requests_however_long_the_lobby_waits() {
        let (base, requests) = fake_ntfy();
        meet(Boards::parse(&format!("mqtt://127.0.0.1:9,{base}")), Duration::from_secs(4));
        let requests = requests.lock().unwrap();
        assert_eq!(requests.len(), 4, "two listeners and two posts, not {requests:?}");
    }

    /// Against a real broker: `OPNIX_TEST_BOARD=mqtt://127.0.0.1:1883 cargo test -p oz_net -- --ignored`.
    #[test]
    #[ignore = "needs a message board to talk to"]
    fn meets_on_a_real_board() {
        meet(Boards::parse(&std::env::var("OPNIX_TEST_BOARD").expect("OPNIX_TEST_BOARD")), Duration::from_secs(1));
    }
}
