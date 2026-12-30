//! A message board that is only your own network: computers in one house answer each other.
//!
//! The DHT (see `dht`) knows players by their address on the internet. Two behind the same router
//! have the same one, and many routers do not lead back to it from inside. So each side also
//! calls out on the local network and answers whoever asks for the same code, with the address it
//! has there. Nothing leaves the house, nothing is needed for it, and it works without internet.
//! What is said is sealed like every post (see [`crate::rendezvous`]).

use crate::rendezvous::Board;
use std::{
    io::{self, ErrorKind},
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::Mutex,
    time::{Duration, Instant},
};

/// One for each program on the same computer.
const PORTS: std::ops::RangeInclusive<u16> = 27_655..=27_658;
const ASK: &str = "OPNIX@?";
const POST: &str = "OPNIX@!";
/// How often it is asked again, and for how long: longer than anyone tries to join.
const AGAIN: Duration = Duration::from_secs(2);
const ASKING: Duration = Duration::from_secs(90);
/// The longest line taken.
const LONGEST: usize = 1_400;

#[derive(Default)]
pub struct House {
    socket: Mutex<Option<UdpSocket>>,
    /// (Topic, slot, line): what we answer with.
    posts: Mutex<Vec<(String, String, String)>>,
}

impl House {
    fn socket(&self) -> io::Result<UdpSocket> {
        let mut slot = self.socket.lock().map_err(|_| io::Error::other("poisoned"))?;
        if slot.is_none() {
            // Without one of the known ports nobody finds us, but we still find them.
            let socket = PORTS.into_iter().find_map(|p| UdpSocket::bind(("0.0.0.0", p)).ok()).map_or_else(|| UdpSocket::bind("0.0.0.0:0"), Ok)?;
            socket.set_broadcast(true)?;
            socket.set_read_timeout(Some(Duration::from_millis(200)))?;
            *slot = Some(socket);
        }
        slot.as_ref().ok_or(ErrorKind::NotFound)?.try_clone()
    }

    fn call(socket: &UdpSocket, text: &str) {
        for port in PORTS {
            for to in [Ipv4Addr::BROADCAST, Ipv4Addr::LOCALHOST] {
                // (No network at all is no reason to complain.)
                let _ = socket.send_to(text.as_bytes(), (to, port));
            }
        }
    }

    fn answer(&self, socket: &UdpSocket, topic: &str, to: SocketAddr) {
        let Ok(posts) = self.posts.lock() else { return };
        for (_, _, line) in posts.iter().filter(|(t, ..)| t == topic) {
            let _ = socket.send_to(format!("{POST}|{topic}|{line}").as_bytes(), to);
        }
    }
}

impl Board for House {
    fn post(&self, topic: &str, slot: &str, message: &str) -> io::Result<()> {
        if let Ok(mut posts) = self.posts.lock() {
            posts.retain(|(t, s, _)| t != topic || s != slot);
            posts.push((topic.into(), slot.into(), message.into()));
        }
        Self::call(&self.socket()?, &format!("{POST}|{topic}|{message}"));
        Ok(())
    }

    fn follow(&self, topic: &str, stop: &dyn Fn() -> bool, line: &mut dyn FnMut(String)) -> io::Result<()> {
        let socket = self.socket()?;
        let (began, mut asked) = (Instant::now(), None::<Instant>);
        let mut buffer = [0; LONGEST];
        while !stop() {
            if began.elapsed() < ASKING && asked.is_none_or(|at| at.elapsed() > AGAIN) {
                asked = Some(Instant::now());
                Self::call(&socket, &format!("{ASK}|{topic}"));
            }
            let (n, from) = match socket.recv_from(&mut buffer) {
                Ok(got) => got,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => continue,
                Err(_) => {
                    // (Some systems report here that an earlier packet found nobody.)
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
            };
            let Ok(text) = std::str::from_utf8(&buffer[..n]) else { continue };
            let mut parts = text.splitn(3, '|');
            match (parts.next(), parts.next(), parts.next()) {
                (Some(ASK), Some(t), None) if t == topic => self.answer(&socket, topic, from),
                (Some(POST), Some(t), Some(post)) if t == topic => line(post.into()),
                _ => {}
            }
        }
        Ok(())
    }

    fn is_outside(&self) -> bool {
        false
    }

    fn retract(&self, topic: &str, slot: &str) {
        if let Ok(mut posts) = self.posts.lock() {
            posts.retain(|(t, s, _)| t != topic || s != slot);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::rendezvous::{Boards, Rendezvous, new_code};
    use std::time::{Duration, Instant};

    #[test]
    fn two_in_one_house_find_each_other_with_nothing_outside() {
        let code = new_code();
        let (host_at, guest_at) = ("192.168.1.20:27650".parse().unwrap(), "192.168.1.30:5000".parse().unwrap());
        let host = Rendezvous::host(Boards::home(), code.clone());
        host.set_ours(vec![host_at]);
        // (The other way round, too: whoever comes second finds the first.)
        std::thread::sleep(Duration::from_millis(300));
        let guest = Rendezvous::join(Boards::home(), code);
        guest.set_ours(vec![guest_at]);
        let stranger = Rendezvous::join(Boards::home(), new_code());
        let start = Instant::now();
        let mut joiners = Vec::new();
        while guest.host_addrs().is_empty() || joiners.is_empty() {
            joiners.extend(host.take_joiners());
            assert!(start.elapsed() < Duration::from_secs(15), "{:?} {joiners:?}", guest.host_addrs());
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!((guest.host_addrs(), joiners[0].clone()), (vec![host_at], vec![guest_at]));
        assert!(!stranger.found_host());
    }
}
