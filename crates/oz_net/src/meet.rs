//! Everything it takes for two players to find each other, in one place: a game opens a
//! [`Lobby`] or an [`Attempt`], polls it every frame, and is handed a working connection.
//!
//! A lobby is reachable by join code over the internet, by address, and on the local network,
//! all at once and all peer to peer. No server belongs to the game.

use crate::{
    Client, ClientEvent, Host, HostEvent,
    doorway::Reach,
    lan::{PortStatus, is_internet, local_ip, open_port},
    rendezvous::{Boards, Rendezvous, new_code, normalize_code},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    io,
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Every address a friend might reach a socket at.
pub fn candidates(port: u16, public: Option<SocketAddr>, v6: Option<SocketAddr>, router: Option<&PortStatus>) -> Vec<SocketAddr> {
    let mut out = Vec::new();
    out.extend(local_ip().map(|ip| SocketAddr::new(ip, port)));
    out.extend(v6);
    out.extend(public);
    // (The router may show another port than one that was opened by hand.)
    out.extend(public.map(|a| SocketAddr::new(a.ip(), port)));
    if let Some(PortStatus::Open(ip)) = router {
        out.push(SocketAddr::new(*ip, port));
    }
    let mut unique = Vec::new();
    for addr in out {
        if !unique.contains(&addr) {
            unique.push(addr);
        }
    }
    unique
}

const INVITE: &str = "OZ-";

/// Addresses as pasteable text: `OZ-` and hex, with a check byte so a cut-off paste is noticed.
pub fn write_invite(addrs: &[SocketAddr]) -> String {
    let mut bytes = Vec::new();
    for addr in addrs.iter().take(5) {
        match addr {
            SocketAddr::V4(a) => {
                bytes.push(4);
                bytes.extend(a.ip().octets());
            }
            SocketAddr::V6(a) => {
                bytes.push(6);
                bytes.extend(a.ip().octets());
            }
        }
        bytes.extend(addr.port().to_be_bytes());
    }
    bytes.push(check(&bytes));
    INVITE.to_string() + &bytes.iter().map(|b| format!("{b:02X}")).collect::<String>()
}

pub fn read_invite(text: &str) -> Option<Vec<SocketAddr>> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_uppercase();
    let digits = text.strip_prefix(INVITE).filter(|d| d.len() % 2 == 0 && d.is_ascii() && d.len() < 400)?;
    let bytes: Vec<u8> = (0..digits.len()).step_by(2).map(|i| u8::from_str_radix(&digits[i..i + 2], 16).ok()).collect::<Option<_>>()?;
    let (sum, mut rest) = bytes.split_last()?;
    if check(rest) != *sum {
        return None;
    }
    let mut addrs = Vec::new();
    while let Some((kind, tail)) = rest.split_first() {
        let length = if *kind == 4 { 4 } else { 16 };
        let (ip, tail) = tail.split_at_checked(length)?;
        let (port, tail) = tail.split_at_checked(2)?;
        let ip: IpAddr = match *kind {
            4 => <[u8; 4]>::try_from(ip).ok()?.into(),
            6 => <[u8; 16]>::try_from(ip).ok()?.into(),
            _ => return None,
        };
        addrs.push(SocketAddr::new(ip, u16::from_be_bytes([port[0], port[1]])));
        rest = tail;
    }
    (!addrs.is_empty()).then_some(addrs)
}

fn check(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0x5a, |sum: u8, b| sum.rotate_left(3) ^ b)
}

type Router = Option<Arc<Mutex<PortStatus>>>;

fn router_status(router: &Router) -> Option<PortStatus> {
    router.as_ref().and_then(|status| status.lock().ok().map(|s| s.clone()))
}

/// The hosting side.
pub struct Lobby<In, Out> {
    pub host: Host<In, Out>,
    router: Router,
    rendezvous: Option<Rendezvous>,
    port: u16,
    opened: Instant,
}

impl<In: DeserializeOwned, Out: Serialize> Lobby<In, Out> {
    /// Opens a lobby on `port`, or on any free one if that is taken. `boards` = `None` skips
    /// the internet entirely (local play, tests).
    pub fn open(port: u16, boards: Option<Boards>) -> io::Result<Self> {
        Self::open_as(port, boards, None)
    }

    /// The same under a code of before, so friends who have it find the way back.
    pub fn open_as(port: u16, boards: Option<Boards>, code: Option<&str>) -> io::Result<Self> {
        let Some(boards) = boards else {
            let host = Host::bind(("127.0.0.1", port)).or_else(|_| Host::bind("127.0.0.1:0"))?;
            let port = host.local_addr()?.port();
            return Ok(Self { host, router: None, rendezvous: None, port, opened: Instant::now() });
        };
        let mut host = Host::bind(("0.0.0.0", port)).or_else(|_| Host::bind("0.0.0.0:0"))?;
        host.discover_public_address();
        let port = host.local_addr()?.port();
        let code = code.and_then(normalize_code).unwrap_or_else(new_code);
        host.meet_by_code(&code);
        Ok(Self { host, router: Some(open_port(port)), rendezvous: Some(Rendezvous::host(boards, code)), port, opened: Instant::now() })
    }

    /// The code friends type.
    pub fn code(&self) -> Option<&str> {
        self.rendezvous.as_ref().map(|r| r.code.as_str())
    }

    /// Whether friends elsewhere who type the code would find us now. Say it on the screen: a code
    /// nobody can find looks like any other.
    pub fn reach(&self) -> Reach {
        let Some(rendezvous) = &self.rendezvous else { return Reach::Near };
        let forwarded = matches!(router_status(&self.router), Some(PortStatus::Open(ip)) if is_internet(ip));
        self.host.reach(rendezvous.is_listed(), forwarded || self.host.v6_addr().is_some(), self.opened.elapsed())
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// This lobby's addresses as text to paste to a friend: joining with it looks nothing up
    /// anywhere. `None` until the internet address is known.
    pub fn invite(&self) -> Option<String> {
        let router = router_status(&self.router);
        let reachable = self.host.public_addr().is_some() || self.host.v6_addr().is_some() || matches!(router, Some(PortStatus::Open(_)));
        (self.rendezvous.is_some() && reachable).then(|| write_invite(&candidates(self.port, self.host.public_addr(), self.host.v6_addr(), router.as_ref())))
    }

    /// Lets in the friend whose game showed this reply. False if it is not one.
    pub fn accept_reply(&mut self, text: &str) -> bool {
        let addrs = read_invite(text).unwrap_or_default();
        for addr in &addrs {
            // They may take a while to come back to their game.
            self.host.punch_for(*addr, Duration::from_secs(300));
        }
        !addrs.is_empty()
    }

    /// Call once per frame.
    pub fn poll(&mut self) -> Vec<HostEvent<In>> {
        if let Some(rendezvous) = &self.rendezvous {
            let router = router_status(&self.router);
            let ours = candidates(self.port, self.host.public_addr(), self.host.v6_addr(), router.as_ref());
            self.host.tell(&ours);
            rendezvous.set_ours(ours);
            for addr in rendezvous.take_joiners().into_iter().flatten() {
                self.host.punch(addr);
            }
        }
        self.host.poll()
    }
}

/// How far joining has got.
#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    LookingUp,
    /// The host is there; getting through the routers.
    Connecting,
    Connected,
    Failed(&'static str),
}

/// The joining side.
pub struct Attempt<In, Out> {
    pub client: Client<In, Out>,
    router: Router,
    rendezvous: Option<Rendezvous>,
    /// Joining with a direct invite: the host may still have to type our reply.
    invited: bool,
    started: Instant,
}

impl<In: DeserializeOwned, Out: Serialize> Attempt<In, Out> {
    /// `target` is a join code, a direct invite, or an address (`ip` or `ip:port`).
    pub fn join(target: &str, boards: Boards) -> io::Result<Self> {
        if let Some(addrs) = read_invite(target) {
            let mut client = Client::open()?;
            client.discover_public_address();
            client.add_candidates(&addrs);
            let router = Some(open_port(client.local_port()));
            return Ok(Self { client, router, rendezvous: None, invited: true, started: Instant::now() });
        }
        if let Some(code) = normalize_code(target) {
            let mut client = Client::open()?;
            client.discover_public_address();
            client.meet_by_code(&code);
            let router = Some(open_port(client.local_port()));
            return Ok(Self { client, router, rendezvous: Some(Rendezvous::join(boards, code)), invited: false, started: Instant::now() });
        }
        Ok(Self { client: Client::connect(crate::normalize_address(target))?, router: None, rendezvous: None, invited: false, started: Instant::now() })
    }

    /// Joining with an invite and not through yet: the text to send back to the host, whose
    /// router may need to be told to expect us (see [`Lobby::accept_reply`]).
    pub fn reply(&self) -> Option<String> {
        (self.invited && !self.client.is_established() && (self.client.public_addr().is_some() || self.started.elapsed() > Duration::from_secs(3)))
            .then(|| write_invite(&candidates(self.client.local_port(), self.client.public_addr(), self.client.v6_addr(), router_status(&self.router).as_ref())))
    }

    pub fn progress(&self) -> Progress {
        let waited = self.started.elapsed();
        match &self.rendezvous {
            _ if self.client.is_established() => Progress::Connected,
            None if self.invited && waited > Duration::from_secs(600) => Progress::Failed("THE HOST DID NOT ANSWER"),
            None if self.invited => Progress::Connecting,
            None if waited > Duration::from_secs(8) => Progress::Failed("THE HOST DID NOT ANSWER"),
            // (The DHT can take a while to search.)
            Some(_) if waited > Duration::from_secs(60) => Progress::Failed(if self.client.has_candidates() { "FOUND THE HOST, BUT THE ROUTERS BLOCK IT. LET THE OTHER ONE OPEN THE ROOM, OR TRY A PHONE'S HOTSPOT" } else { "NOBODY FOUND WITH THAT CODE. IS THE ROOM STILL OPEN, AND THE CODE RIGHT?" }),
            Some(_) if !self.client.has_candidates() => Progress::LookingUp,
            _ => Progress::Connecting,
        }
    }

    /// Call once per frame.
    pub fn poll(&mut self) -> Vec<ClientEvent<In>> {
        if let Some(rendezvous) = &self.rendezvous
            && !self.client.is_established()
        {
            // Give STUN a moment, so the first post already carries the public address.
            if self.client.public_addr().is_some() || self.started.elapsed() > Duration::from_secs(2) {
                let router = router_status(&self.router);
                let ours = candidates(self.client.local_port(), self.client.public_addr(), self.client.v6_addr(), router.as_ref());
                self.client.tell(&ours);
                rendezvous.set_ours(ours);
            }
            self.client.add_candidates(&rendezvous.host_addrs());
        } else {
            // Connected: the boards have done their job.
            self.rendezvous = None;
        }
        self.client.poll()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rendezvous::{Board, MemoryBoard};

    #[test]
    fn invites_survive_pasting_and_reject_damage() {
        let addrs: Vec<SocketAddr> = ["192.168.1.20:27650", "203.0.113.9:40123", "[2001:db8::7]:5000"].map(|a| a.parse().unwrap()).to_vec();
        let text = write_invite(&addrs);
        assert_eq!(read_invite(&format!(" {} \n", text.to_lowercase())), Some(addrs));
        assert_eq!(read_invite(&text[..text.len() - 2]), None);
        for other in ["K7Q-4MZ", "10.0.0.2:27650", "OZ-", "OZ-ZZ", "OZ-é1"] {
            assert_eq!(read_invite(other), None);
        }
    }

    #[test]
    fn an_invite_and_its_reply_connect_with_nothing_in_between() {
        let mut lobby: Lobby<u32, u32> = Lobby::open(0, Some(Boards(Vec::new()))).unwrap();
        let invite = write_invite(&[SocketAddr::from(([127, 0, 0, 1], lobby.port()))]);
        let mut guest: Attempt<u32, u32> = Attempt::join(&invite, Boards(Vec::new())).unwrap();
        assert!(lobby.accept_reply(&write_invite(&[SocketAddr::from(([127, 0, 0, 1], guest.client.local_port()))])));
        let start = Instant::now();
        while guest.progress() != Progress::Connected {
            lobby.poll();
            guest.poll();
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(guest.reply(), None);
    }

    #[test]
    fn a_lobby_and_an_attempt_meet_by_code() {
        let board: Arc<dyn Board> = Arc::new(MemoryBoard::default());
        let mut lobby: Lobby<u32, u32> = Lobby::open(0, Some(board.clone().into())).unwrap();
        let mut guest: Attempt<u32, u32> = Attempt::join(lobby.code().unwrap(), board.into()).unwrap();
        guest.client.send(&5);
        let start = Instant::now();
        while !lobby.poll().into_iter().any(|e| matches!(e, HostEvent::Message(_, 5))) {
            guest.poll();
            assert!(!matches!(guest.progress(), Progress::Failed(_)) && start.elapsed() < Duration::from_secs(20), "{:?}", guest.progress());
            std::thread::sleep(Duration::from_millis(2));
        }
        guest.poll();
        assert_eq!(guest.progress(), Progress::Connected);
    }

    /// One player of `tools/nat_test.sh`, in a house of their own: hosts, or joins.
    #[test]
    #[ignore = "a part of tools/nat_test.sh"]
    fn one_side_of_two_houses() {
        const CODE: &str = "K7Q4MZ";
        let start = Instant::now();
        if std::env::var("OZ_SIDE").unwrap() == "host" {
            let mut lobby: Lobby<u32, u32> = Lobby::open_as(27_681, Some(Boards::chosen()), Some(CODE)).unwrap();
            while start.elapsed() < Duration::from_secs(40) {
                if lobby.poll().into_iter().any(|e| matches!(e, HostEvent::Message(_, 5))) {
                    println!("HOST: SOMEBODY IS IN");
                }
                std::thread::sleep(Duration::from_millis(16));
            }
            return;
        }
        let mut guest: Attempt<u32, u32> = Attempt::join(CODE, Boards::chosen()).unwrap();
        guest.client.send(&5);
        while guest.progress() != Progress::Connected {
            guest.poll();
            assert!(start.elapsed() < Duration::from_secs(25), "NOT THROUGH: {:?}", guest.progress());
            std::thread::sleep(Duration::from_millis(16));
        }
        println!("GUEST: IN AFTER {:.1} s, AT {:?}", start.elapsed().as_secs_f32(), guest.client.host_addr());
    }
}
