//! The sockets under a connection: IPv4 always, IPv6 as well when the machine has it.
//!
//! They stay two separate sockets because each platform has its own idea of what an IPv6
//! socket does with IPv4 traffic. The IPv6 one takes any free port and is advertised with it.

//!
//! # Strict routers
//! Some routers (phones' hotspots, many providers) show every address we write to another port of
//! ours, so what the phone book saw is not where a friend has to knock. If only one of the two has
//! such a router, luck does it: that side writes from [`DOORS`] sockets at once, so it has that many ports
//! open, and the other knocks at ports by chance until it hits one. Nobody knows which side is which,
//! so both do both, and only once the plain way has had its time ([`Wire::search_wide`]).

use std::{
    collections::HashMap,
    io::{self, ErrorKind},
    net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Sockets opened at once. With 256, a knock hits one in 252 times on average.
const DOORS: usize = 256;
/// Knocks a second, from the one socket and from the many: a home router keeps each in mind for
/// half a minute and has room for a few thousand.
const KNOCKS_PER_SECOND: f32 = 100.0;
/// How long an address is tried the plain way first, and when it is given up.
const PLAIN_FIRST: Duration = Duration::from_secs(4);
const GIVE_UP: Duration = Duration::from_secs(58);
/// Ports below this are never given to a program that calls out.
const FIRST_PORT: u64 = 1_024;

/// The many sockets, and which addresses they are for.
struct Wide {
    doors: Vec<Arc<UdpSocket>>,
    /// The next one to write from.
    turn: usize,
    last: Instant,
    owed: f32,
}

pub struct Wire {
    v4: UdpSocket,
    v6: Option<(UdpSocket, SocketAddr)>,
    wide: Option<Wide>,
    /// When each address was first tried.
    since: HashMap<SocketAddr, Instant>,
    /// Who came in by which of the many sockets: the answer has to go out by the same.
    via: Mutex<HashMap<SocketAddr, Arc<UdpSocket>>>,
}

/// An address that means the same to everybody on the internet.
fn is_public(addr: &SocketAddr) -> bool {
    let IpAddr::V4(ip) = addr.ip() else { return false };
    let [a, b, ..] = ip.octets();
    let shared_by_a_provider = a == 100 && (64..128).contains(&b);
    !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_multicast() || ip.is_broadcast() || ip == Ipv4Addr::UNSPECIFIED || shared_by_a_provider)
}

impl Wire {
    pub fn bind(addr: impl ToSocketAddrs) -> io::Result<Self> {
        let v4 = UdpSocket::bind(addr)?;
        v4.set_nonblocking(true)?;
        let open = v4.local_addr().is_ok_and(|a| a.ip().is_unspecified());
        Ok(Self { v4, v6: if open { bind_v6() } else { None }, wide: None, since: HashMap::new(), via: Mutex::default() })
    }

    pub fn v4(&self) -> &UdpSocket {
        &self.v4
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.v4.local_addr()
    }

    pub fn v6_addr(&self) -> Option<SocketAddr> {
        self.v6.as_ref().map(|(_, addr)| *addr)
    }

    pub fn send_to(&self, packet: &[u8], to: SocketAddr) -> io::Result<usize> {
        if let Some(door) = self.via.lock().ok().and_then(|via| via.get(&to).cloned()) {
            return door.send_to(packet, to);
        }
        match (&self.v6, to.is_ipv6() && !self.v4.local_addr()?.is_ipv6()) {
            (Some((v6, _)), true) => v6.send_to(packet, to),
            (None, true) => Err(ErrorKind::AddrNotAvailable.into()),
            _ => self.v4.send_to(packet, to),
        }
    }

    /// Gets through a strict router, on whichever side it is. Call it every frame with everybody who is
    /// wanted and not there yet; `ours` is our own address on the internet.
    pub fn search_wide(&mut self, packet: &[u8], wanted: &[SocketAddr], ours: Option<SocketAddr>) {
        let now = Instant::now();
        self.since.retain(|a, _| wanted.contains(a));
        let targets: Vec<SocketAddr> = wanted
            .iter()
            .filter(|a| is_public(a) && ours.is_none_or(|o| o.ip() != a.ip()))
            .filter(|a| (PLAIN_FIRST..GIVE_UP).contains(&now.duration_since(*self.since.entry(**a).or_insert(now))))
            .copied()
            .collect();
        if targets.is_empty() {
            // (Those somebody came in by are kept in `via`.)
            self.wide = None;
            return;
        }
        let wide = self.wide.get_or_insert_with(|| {
            let open = || {
                let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
                socket.set_nonblocking(true).ok()?;
                Some(Arc::new(socket))
            };
            Wide { doors: (0..DOORS).map_while(|_| open()).collect(), turn: 0, last: now, owed: 0.0 }
        });
        // (After a long frame not everything at once.)
        wide.owed += now.duration_since(wide.last).as_secs_f32().min(0.1) * KNOCKS_PER_SECOND;
        wide.last = now;
        while wide.owed >= 1.0 {
            wide.owed -= 1.0;
            let target = targets[wide.turn / DOORS % targets.len()];
            if let Some(door) = wide.doors.get(wide.turn % DOORS) {
                let _ = door.send_to(packet, target);
            }
            let port = FIRST_PORT + crate::random_u64() % (u64::from(u16::MAX) + 1 - FIRST_PORT);
            let _ = self.v4.send_to(packet, SocketAddr::new(targets[wide.turn % targets.len()].ip(), port as u16));
            wide.turn += 1;
        }
    }

    /// Reads every waiting datagram.
    pub fn drain(&self, mut handle: impl FnMut(&[u8], SocketAddr)) {
        self.drain_plain(&mut handle);
        let mut doors: Vec<Arc<UdpSocket>> = self.wide.iter().flat_map(|w| w.doors.iter().cloned()).collect();
        if let Ok(via) = self.via.lock() {
            for door in via.values() {
                if !doors.iter().any(|d| Arc::ptr_eq(d, door)) {
                    doors.push(door.clone());
                }
            }
        }
        let mut buffer = [0u8; 2048];
        for door in doors {
            // (Errors are of no interest: the others are tried as well.)
            while let Ok((n, from)) = door.recv_from(&mut buffer) {
                if crate::parse(&buffer[..n]).is_none() {
                    continue;
                }
                if let Ok(mut via) = self.via.lock()
                    && (via.contains_key(&from) || via.len() < DOORS)
                {
                    // The first stays: the other side has seen that one.
                    via.entry(from).or_insert_with(|| door.clone());
                }
                handle(&buffer[..n], from);
            }
        }
    }

    fn drain_plain(&self, handle: &mut impl FnMut(&[u8], SocketAddr)) {
        let mut buffer = [0u8; 2048];
        for socket in [Some(&self.v4), self.v6.as_ref().map(|(s, _)| s)].into_iter().flatten() {
            loop {
                match socket.recv_from(&mut buffer) {
                    Ok((n, from)) => handle(&buffer[..n], from),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    // ICMP "port unreachable" from an earlier send shows up here on some systems; skip it.
                    Err(e) if matches!(e.kind(), ErrorKind::ConnectionReset | ErrorKind::ConnectionRefused | ErrorKind::Interrupted) => {}
                    Err(_) => break,
                }
            }
        }
    }
}

/// An IPv6 socket and its internet address, if this machine has a routable one.
pub fn bind_v6() -> Option<(UdpSocket, SocketAddr)> {
    // Connecting a UDP socket sends nothing; it only asks which address would be used.
    let probe = UdpSocket::bind("[::]:0").ok()?;
    probe.connect("[2001:4860:4860::8888]:53").ok()?;
    let IpAddr::V6(ip) = probe.local_addr().ok()?.ip() else { return None };
    // Global unicast (2000::/3) only: private and link-local addresses mean nothing to a friend.
    if ip.segments()[0] & 0xe000 != 0x2000 {
        return None;
    }
    let socket = UdpSocket::bind("[::]:0").ok()?;
    socket.set_nonblocking(true).ok()?;
    let port = socket.local_addr().ok()?.port();
    Some((socket, SocketAddr::new(IpAddr::V6(ip), port)))
}
