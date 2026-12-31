//! Finding each other for programs that bring their own transport.
//!
//! [`crate::meet`] hands a game a finished connection of ours. A program that speaks something
//! else over its UDP socket (Sluice sends files over QUIC) only needs the other half: which
//! addresses to try, and what to tell the world about its own. A [`Doorway`] does that for one
//! socket it does not own: feed it the packets that are not yours, poll it now and then.

use crate::{
    dht::{Dht, Side},
    lan::{PortStatus, open_port},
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

pub struct Doorway {
    port: u16,
    v6: Option<SocketAddr>,
    began: Instant,
    /// Whether to ask the phone book nobody owns (see [`crate::dht`]). Without it only friends
    /// with our address find us.
    lookup: bool,
    stun: Option<Stun>,
    router: Option<Arc<Mutex<PortStatus>>>,
    dht: Option<Dht>,
    board: Option<Rendezvous>,
}

impl Doorway {
    /// For the socket on `port`; `v6` is where its IPv6 twin is reached, if there is one.
    pub fn new(port: u16, v6: Option<SocketAddr>, lookup: bool) -> Self {
        Self { port, v6, began: Instant::now(), lookup, stun: lookup.then(Stun::start), router: Some(open_port(port)), dht: None, board: None }
    }

    /// Asks nobody outside: for the local network alone, and for tests.
    pub fn quiet(port: u16) -> Self {
        Self { port, v6: None, began: Instant::now(), lookup: false, stun: None, router: None, dht: None, board: None }
    }

    /// Lets those who look for `code` find us.
    pub fn host(&mut self, code: &str, boards: Boards) {
        self.dht = self.lookup.then(|| Dht::meet(code, Side::Host));
        self.board = self.router.is_some().then(|| Rendezvous::host(boards, code.into()));
    }

    /// Looks for whoever hosts `code`.
    pub fn join(&mut self, code: &str, boards: Boards) {
        self.dht = self.lookup.then(|| Dht::meet(code, Side::Guest));
        self.board = self.router.is_some().then(|| Rendezvous::join(boards, code.into()));
    }

    /// Stops both.
    pub fn rest(&mut self) {
        // (Our address is still worth knowing, for the others in the room.)
        self.dht = self.lookup.then(Dht::mirror);
        self.board = None;
    }

    /// Takes a packet that was meant for finding each other.
    pub fn handle(&mut self, packet: &[u8], from: SocketAddr) -> bool {
        self.stun.as_mut().is_some_and(|s| s.handle(packet)) || self.dht.as_mut().is_some_and(|d| d.handle(packet, from))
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
        let router = self.router.as_ref().is_some_and(|r| r.lock().is_ok_and(|r| matches!(*r, PortStatus::Open(_))));
        router || self.internet().is_some() || self.v6.is_some()
    }

    /// Keeps looking, and returns addresses to try. They can come more than once: a friend who
    /// asks again wants to be tried again. `socket` is the IPv4 one.
    pub fn poll(&mut self, socket: &UdpSocket) -> Vec<SocketAddr> {
        let mut found = Vec::new();
        if let Some(stun) = &mut self.stun {
            stun.poll(socket);
        }
        let all = self.ours();
        if let Some(dht) = &mut self.dht {
            dht.tell(all);
            dht.poll(socket);
            found.extend(dht.take_peers());
        }
        // A moment for the public address, so the first post already carries it.
        let ours = (self.is_public() || self.began.elapsed() > Duration::from_secs(2)).then(|| self.ours());
        if let Some(board) = &self.board {
            if let Some(ours) = ours {
                board.set_ours(ours);
            }
            found.extend(board.host_addrs());
            found.extend(board.take_joiners().into_iter().flatten());
        }
        let own = self.internet();
        found.retain(|a| Some(*a) != own);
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
        assert!(door.poll(&socket).is_empty());
        assert!(door.ours().contains(&SocketAddr::from(([127, 0, 0, 1], port))));
    }
}
