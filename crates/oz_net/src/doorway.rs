//! Finding each other for programs that bring their own transport.
//!
//! [`crate::meet`] hands a game a finished connection of ours. A program that speaks something
//! else over its UDP socket (Sluice sends files over QUIC) only needs the other half: which
//! addresses to try, and what to tell the world about its own. A [`Doorway`] does that for one
//! socket it does not own: feed it the packets that are not yours, poll it now and then.

use crate::{
    dht::{Dht, Side},
    lan::{LEASE, PortStatus, is_internet, open_port},
    meet::candidates,
    rendezvous::{Boards, Rendezvous},
    stun::Stun,
};
use std::{
    net::{SocketAddr, UdpSocket},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub use crate::wire::bind_v6;

/// How far others can find us under our code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    /// Only within this network, or with our address: codes are not looked up.
    #[default]
    Near,
    /// Still telling the world.
    Asking,
    /// Nobody out there answers. This network keeps such questions in, or is offline.
    Unanswered,
    /// We are found, but our router lets in only those whose own router is easy to get through.
    Strict,
    /// From anywhere.
    Anywhere,
}

impl Reach {
    /// From the phone books that were asked, whether a board carries our post, whether there is a
    /// way in that no router closes, and how long it has been.
    pub(crate) fn of(books: &[&Dht], posted: bool, open: bool, waited: Duration) -> Self {
        if posted || books.iter().any(|b| b.is_listed()) {
            if books.iter().any(|b| b.is_strict()) && !open { Self::Strict } else { Self::Anywhere }
        } else if waited > SLOW && !books.iter().any(|b| b.is_answered()) {
            Self::Unanswered
        } else {
            Self::Asking
        }
    }
}

/// Nobody answering for this long is more than being slow.
const SLOW: Duration = Duration::from_secs(15);

pub struct Doorway {
    port: u16,
    v6: Option<SocketAddr>,
    began: Instant,
    /// Whether to ask anybody outside: the phone book nobody owns (see [`crate::dht`]) and public
    /// boards. Without it only friends in the house, or with our address, find us.
    lookup: bool,
    stun: Option<Stun>,
    router: Option<Arc<Mutex<PortStatus>>>,
    router_asked: Instant,
    dht: Option<Dht>,
    /// The same phone book for IPv6, where routers do not change addresses: it often gets
    /// through where IPv4 cannot.
    dht6: Option<Dht>,
    looked: Instant,
    /// Someone else was listed under the code.
    led: bool,
    board: Option<Rendezvous>,
}

impl Doorway {
    /// For the socket on `port`; `v6` is where its IPv6 twin is reached, if there is one.
    pub fn new(port: u16, v6: Option<SocketAddr>, lookup: bool) -> Self {
        Self { port, v6, began: Instant::now(), lookup, stun: lookup.then(Stun::start), router: Some(open_port(port)), router_asked: Instant::now(), dht: None, dht6: None, looked: Instant::now(), led: false, board: None }
    }

    /// Asks nobody outside: for the local network alone, and for tests.
    pub fn quiet(port: u16) -> Self {
        Self { port, v6: None, began: Instant::now(), lookup: false, stun: None, router: None, router_asked: Instant::now(), dht: None, dht6: None, looked: Instant::now(), led: false, board: None }
    }

    /// Lets those who look for `code` find us.
    pub fn host(&mut self, code: &str, boards: Boards) {
        self.look_up(code, Side::Host);
        self.board = self.router.is_some().then(|| Rendezvous::host(self.allowed(boards), code.into()));
    }

    /// Looks for whoever hosts `code`.
    pub fn join(&mut self, code: &str, boards: Boards) {
        self.look_up(code, Side::Guest);
        self.board = self.router.is_some().then(|| Rendezvous::join(self.allowed(boards), code.into()));
    }

    fn allowed(&self, boards: Boards) -> Boards {
        if self.lookup { boards } else { Boards::home() }
    }

    fn look_up(&mut self, code: &str, side: Side) {
        self.dht = self.lookup.then(|| Dht::meet(code, side));
        self.dht6 = (self.lookup && self.v6.is_some()).then(|| Dht::meet_six(code));
        if let Some(dht) = &mut self.dht {
            dht.introduce = self.dht6.is_some();
        }
        (self.looked, self.led) = (Instant::now(), false);
    }

    /// Stops both.
    pub fn rest(&mut self) {
        // (Our address is still worth knowing, for the others in the room.)
        self.dht = self.lookup.then(Dht::mirror);
        self.dht6 = None;
        self.board = None;
    }

    /// Takes a packet that was meant for finding each other.
    pub fn handle(&mut self, packet: &[u8], from: SocketAddr) -> bool {
        self.stun.as_mut().is_some_and(|s| s.handle(packet)) || if from.is_ipv6() { &mut self.dht6 } else { &mut self.dht }.as_mut().is_some_and(|d| d.handle(packet, from))
    }

    /// Whether a packet could be for [`Self::handle`] at all. Cheap: it sees every packet.
    pub fn is_ours(packet: &[u8]) -> bool {
        const STUN_COOKIE: [u8; 4] = [0x21, 0x12, 0xa4, 0x42];
        // (Every message of the DHT is a dictionary that starts with a key of one or two letters.)
        packet.len() >= 20 && (packet[4..8] == STUN_COOKIE && packet[0] < 4 || packet[0] == b'd' && matches!(packet[1], b'1' | b'2') && packet[2] == b':' && packet.last() == Some(&b'e'))
    }

    fn internet(&self) -> Option<SocketAddr> {
        self.stun.as_ref().and_then(|s| s.public).or(self.dht.as_ref().and_then(|d| d.public))
    }

    /// Everywhere this socket might be reached.
    pub fn ours(&self) -> Vec<SocketAddr> {
        let router = self.router.as_ref().and_then(|r| r.lock().ok().map(|r| r.clone()));
        let mut all = candidates(self.port, self.internet(), self.v6, router.as_ref());
        if self.router.is_none() {
            all.push(SocketAddr::from(([127, 0, 0, 1], self.port)));
        }
        all
    }

    /// Whether our address on the internet is known.
    pub fn is_public(&self) -> bool {
        self.is_forwarded() || self.internet().is_some() || self.v6.is_some()
    }

    /// Whether the router lets everyone through to us.
    fn is_forwarded(&self) -> bool {
        self.router.as_ref().is_some_and(|r| r.lock().is_ok_and(|r| matches!(*r, PortStatus::Open(ip) if is_internet(ip))))
    }

    /// Whether friends elsewhere who look for the code would find us now.
    pub fn reach(&self) -> Reach {
        if !self.lookup || self.dht.is_none() {
            return Reach::Near;
        }
        let books: Vec<&Dht> = [&self.dht, &self.dht6].into_iter().flatten().collect();
        Reach::of(&books, self.board.as_ref().is_some_and(Rendezvous::is_listed), self.v6.is_some() || self.is_forwarded(), self.looked.elapsed())
    }

    /// Whether somebody else is, or was a moment ago, listed under the code. If none of their
    /// addresses answers, it is the routers' doing.
    pub fn has_lead(&self) -> bool {
        self.led || self.board.as_ref().is_some_and(Rendezvous::found_host)
    }

    /// Keeps looking, and returns addresses to try. They can come more than once: a friend who
    /// asks again wants to be tried again. `six` is the IPv6 twin of `socket`.
    pub fn poll(&mut self, socket: &UdpSocket, six: Option<&UdpSocket>) -> Vec<SocketAddr> {
        let mut found = Vec::new();
        if let Some(stun) = &mut self.stun {
            stun.poll(socket);
        }
        if self.router.is_some() && self.router_asked.elapsed() > LEASE / 2 {
            // It forgets after a while.
            (self.router, self.router_asked) = (Some(open_port(self.port)), Instant::now());
        }
        let (forwarded, all) = (self.is_forwarded(), self.ours());
        if let Some(dht) = &mut self.dht {
            if forwarded {
                dht.set_forwarded(self.port);
            }
            dht.tell(all);
            dht.poll(socket);
            found.extend(dht.take_peers());
            if let Some(dht6) = &mut self.dht6 {
                dht6.meet_nodes(dht.take_strangers());
            }
        }
        if let (Some(dht6), Some(six)) = (&mut self.dht6, six) {
            dht6.poll(six);
            found.extend(dht6.take_peers());
        }
        let own: Vec<_> = [self.internet(), self.v6].into_iter().flatten().map(|a| a.ip()).collect();
        self.led |= found.iter().any(|a| !own.contains(&a.ip()));
        // A moment for the public address, so the first post already carries it.
        let ours = (self.is_public() || self.began.elapsed() > Duration::from_secs(2)).then(|| self.ours());
        if let Some(board) = &self.board {
            if let Some(ours) = ours {
                board.set_ours(ours);
            }
            found.extend(board.host_addrs());
            found.extend(board.take_joiners().into_iter().flatten());
        }
        let own = [self.internet(), self.v6];
        found.retain(|a| !own.contains(&Some(*a)));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_packets_for_finding_each_other_are_taken() {
        let mut stun = vec![0u8; 20];
        stun[..2].copy_from_slice(&[1, 1]);
        stun[4..8].copy_from_slice(&[0x21, 0x12, 0xa4, 0x42]);
        assert!(Doorway::is_ours(&stun));
        assert!(Doorway::is_ours(b"d1:ad2:id20:aaaaaaaaaaaaaaaaaaaae"));
        assert!(!Doorway::is_ours(b"d1"));
        assert!(!Doorway::is_ours(&[0x40; 1200]));
        assert!(!Doorway::is_ours(&[]));
    }

    #[test]
    fn a_quiet_doorway_says_nothing_and_knows_its_own_machine() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = socket.local_addr().unwrap().port();
        let mut door = Doorway::quiet(port);
        door.host("K7Q4MZ", Boards(Vec::new()));
        assert!(door.poll(&socket, None).is_empty());
        assert!(door.ours().contains(&SocketAddr::from(([127, 0, 0, 1], port))));
    }
}
