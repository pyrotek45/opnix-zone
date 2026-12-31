# `oz_net`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_net`

`oz_net` - a small host/client message transport over UDP.

The engine only needs "send typed messages to peers, receive typed messages
back", so that is the whole API: [`Host`] accepts connections and
[`Client`] joins one. Both are non-blocking and are polled once per frame.
Messages are any `serde` types, encoded with bincode.

Underneath is one UDP socket per side with three lanes:

* **Reliable, ordered** ([`Host::send`], [`Client::send`]): a byte stream
  cut into numbered segments, acknowledged with a cumulative ack plus a
  32-bit selective bitmap, resent on a round-trip-based timeout. Used for
  commands, effects and anything that must arrive.
* **Bulk** ([`Host::send_bulk`], [`Client::send_bulk`]): a separately ordered
  stream and bounded send window for large recordings.
* **Latest-only** ([`Host::send_latest`], ...): fragmented if large, never
  resent, and older messages are dropped if a newer one already arrived.
  Used for snapshots and pings, where only the newest state matters.

UDP is what makes playing over the internet without a server or VPN
possible: both sides learn their public address from a public
phone book nobody owns (`dht`, [`Host::discover_public_address`]), swap addresses through
the same (message boards of one's own too, [`rendezvous`]), and fire packets at each other
([`Host::punch`]) so both routers let the other side in.

```rust
pub const DEFAULT_PORT: u16 = 27_650;
```

```rust
pub type PeerId = u32;
```

```rust
pub fn random_u64() -> u64
```

A random 64-bit number nobody can guess: join codes and connection ids are made from these.

```rust
pub enum HostEvent<In> {
    Connected(PeerId),
    Disconnected(PeerId),
    Message(PeerId, In),
}
```

```rust
pub struct Host<In, Out> { /* private fields */ }
```

The listening side. `In` is what clients send, `Out` is what the host sends.

* `pub fn bind(addr: impl ToSocketAddrs) -> io::Result<Self>`
* `pub fn local_addr(&self) -> io::Result<SocketAddr>`
* `pub fn v6_addr(&self) -> Option<SocketAddr>` - Our IPv6 address on the internet, if this machine has one. IPv6 has no address translation, so it gets through where IPv4 hole punching cannot.
* `pub fn peer_count(&self) -> usize`
* `pub fn meet_by_code(&mut self, code: &str)` - Meets the other side under a join code through the DHT, which nobody runs (see `dht`).
* `pub fn tell(&mut self, ours: &[SocketAddr])` - Where we can be reached, for the note beside our address in the DHT: what it cannot see by itself. Call it every frame.
* `pub fn discover_public_address(&mut self)` - Finds out what this socket looks like from the internet: the DHT and a few public servers say it.
* `pub fn public_addr(&self) -> Option<SocketAddr>` - This host's address as the internet sees it, once somebody has said so.
* `pub fn punch(&mut self, addr: SocketAddr)` - Fires packets at `addr` for a few seconds so this side's router lets it in.
* `pub fn punch_for(&mut self, addr: SocketAddr, time: Duration)`
* `pub fn simulate_loss(&mut self, fraction: f32)` - Test hook: drop this fraction of every outgoing datagram.
* `pub fn poll(&mut self) -> Vec<HostEvent<In>>` - Accepts connections, reads messages, sends what is queued. Call once per frame.
* `pub fn send(&mut self, peer: PeerId, message: &Out)`
* `pub fn send_bulk(&mut self, peer: PeerId, message: &Out)` - Sends a bounded large message on a separate reliable stream so gameplay messages can arrive even when the transfer needs retransmissions.
* `pub fn send_latest(&mut self, peer: PeerId, message: &Out)` - Sends a message where only the newest copy matters (it may be dropped, never resent).
* `pub fn broadcast(&mut self, message: &Out)` - Serialises once and sends reliably to every peer.
* `pub fn broadcast_latest(&mut self, message: &Out)` - Serialises once and sends latest-only to every peer.
* `pub fn flush(&mut self)` - Sends anything queued since the last poll right away.
* `pub fn silent_for(&self, peer: PeerId) -> Option<Duration>` - How long since this peer last sent anything.
* `pub fn silent(&self, limit: Duration) -> Vec<PeerId>` - Everyone not heard from for this long: crashed, asleep, or off the network. (Nobody is dropped for it by itself; that is for the game to say, with `kick`.)
* `pub fn carried(&self) -> u64` - Bytes sent so far to all who are here, as the line counts them.
* `pub fn round_trip(&self, peer: PeerId) -> Option<Duration>` - Smoothed round trip to a peer.
* `pub fn kick(&mut self, peer: PeerId)`

```rust
pub enum ClientEvent<In> {
    Message(In),
    Disconnected,
}
```

```rust
pub struct Client<In, Out> { /* private fields */ }
```

The joining side. `In` is what the host sends, `Out` is what this client sends.

A client can be created before it knows where the host is ([`Client::open`])
and given addresses later ([`Client::add_candidates`]); it says hello to all
of them until one answers.

* `pub fn connect(addr: impl ToSocketAddrs) -> io::Result<Self>` - Starts joining `addr` (any form `ToSocketAddrs` takes).
* `pub fn open() -> io::Result<Self>` - A client with no host yet.
* `pub fn add_candidates(&mut self, addrs: &[SocketAddr])` - More places the host might be reachable (LAN, public, forwarded).
* `pub fn meet_by_code(&mut self, code: &str)` - Meets the other side under a join code through the DHT, which nobody runs (see `dht`).
* `pub fn tell(&mut self, ours: &[SocketAddr])` - Where we can be reached, for the note beside our address in the DHT: what it cannot see by itself. Call it every frame.
* `pub fn discover_public_address(&mut self)` - Finds out what this socket looks like from the internet: the DHT and a few public servers say it.
* `pub fn public_addr(&self) -> Option<SocketAddr>`
* `pub fn v6_addr(&self) -> Option<SocketAddr>` - See [`Host::v6_addr`].
* `pub fn local_port(&self) -> u16`
* `pub fn simulate_loss(&mut self, fraction: f32)`
* `pub fn poll(&mut self) -> Vec<ClientEvent<In>>`
* `pub fn send(&mut self, message: &Out)`
* `pub fn send_bulk(&mut self, message: &Out)` - Sends a bounded large message independently of normal gameplay messages.
* `pub fn send_latest(&mut self, message: &Out)`
* `pub fn flush(&mut self)`
* `pub fn carried(&self) -> u64` - Bytes sent so far, as the line counts them.
* `pub fn silent_for(&self) -> Duration` - How long since the host last sent anything.
* `pub fn is_connected(&self) -> bool`
* `pub fn has_candidates(&self) -> bool` - Some address to try is known.
* `pub fn is_established(&self) -> bool` - The host answered and the connection is up.
* `pub fn host_addr(&self) -> Option<SocketAddr>` - Where the host answered from.

```rust
pub fn normalize_address(input: &str) -> String
```

Accepts `host`, `host:port` or `ip:port`; fills in [`DEFAULT_PORT`] when missing.


## `oz_net::doorway`

Finding each other for programs that bring their own transport.

[`crate::meet`] hands a game a finished connection of ours. A program that speaks something
else over its UDP socket (Sluice sends files over QUIC) only needs the other half: which
addresses to try, and what to tell the world about its own. A [`Doorway`] does that for one
socket it does not own: feed it the packets that are not yours, poll it now and then.

```rust
pub enum Reach {
    /// Only within this network, or with our address: codes are not looked up.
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
```

How far others can find us under our code.

```rust
pub struct Doorway { /* private fields */ }
```

* `pub fn new(port: u16, v6: Option<SocketAddr>, lookup: bool) -> Self` - For the socket on `port`; `v6` is where its IPv6 twin is reached, if there is one.
* `pub fn quiet(port: u16) -> Self` - Asks nobody outside: for the local network alone, and for tests.
* `pub fn host(&mut self, code: &str, boards: Boards)` - Lets those who look for `code` find us.
* `pub fn join(&mut self, code: &str, boards: Boards)` - Looks for whoever hosts `code`.
* `pub fn rest(&mut self)` - Stops both.
* `pub fn handle(&mut self, packet: &[u8], from: SocketAddr) -> bool` - Takes a packet that was meant for finding each other.
* `pub fn is_ours(packet: &[u8]) -> bool` - Whether a packet could be for [`Self::handle`] at all. Cheap: it sees every packet.
* `pub fn ours(&self) -> Vec<SocketAddr>` - Everywhere this socket might be reached.
* `pub fn is_public(&self) -> bool` - Whether our address on the internet is known.
* `pub fn reach(&self) -> Reach` - Whether friends elsewhere who look for the code would find us now.
* `pub fn has_lead(&self) -> bool` - Whether somebody else is, or was a moment ago, listed under the code. If none of their addresses answers, it is the routers' doing.
* `pub fn poll(&mut self, socket: &UdpSocket, six: Option<&UdpSocket>) -> Vec<SocketAddr>` - Keeps looking, and returns addresses to try. They can come more than once: a friend who asks again wants to be tried again. `six` is the IPv6 twin of `socket`.


## `oz_net::fetch`

A large file from the web, onto the disk, on a thread of its own.

```rust
pub struct Fetch(Arc<State>);
```

A file on its way. Letting go of it gives it up.

* `pub fn begin(address: &str, to: &Path) -> Self` - Begins to fetch an `https` address into a file. Until all of it is there it has another name, so that half a file is never taken for a whole one.
* `pub fn share(&self) -> Option<f32>` - How much of it is here, 0 to 1; nothing if nobody said how large it is.
* `pub fn end(&self) -> Option<Result<PathBuf, String>>` - Where it is, or what went wrong, once it is over.


## `oz_net::lan`

Finding games and getting reachable without any cloud service.

* [`Beacon`] answers "is anyone hosting?" broadcasts on the local network.
* [`Finder`] sends that broadcast and collects the answers.
* [`local_ip`] is the address friends on the same network type in.
* [`open_port`] asks the router (UPnP) to forward the game port, in the
  background, and reports the internet address friends elsewhere use.

```rust
pub const DISCOVERY_PORT: u16 = 27_651;
```

```rust
pub struct Found {
    pub address: SocketAddr,
    pub name: String,
    pub mode: String,
    pub players: u8,
    /// Which hosting game answered (random per game). Two hosts can share a name and the
    /// default port; one host answering on two addresses has the same id on both.
    pub host: u64,
}
```

A host advertised on the local network.

```rust
pub struct Beacon { /* private fields */ }
```

Host side: replies to discovery broadcasts. Poll once per frame.

* `pub fn bind() -> Option<Self>` - Fails quietly (returns `None`) if another game on this machine already owns the port.
* `pub fn bind_for(game: &'static str) -> Option<Self>` - Only answers those looking for this game.
* `pub fn poll(&self, game_port: u16, name: &str, mode: &str, players: u8)` - Answers any pending queries with this game's details.

```rust
pub struct Finder {
    pub found: Vec<Found>,
    // and private fields
}
```

Client side: broadcasts a query and gathers replies for a moment.

* `pub fn start() -> std::io::Result<Self>`
* `pub fn start_for(game: &str) -> std::io::Result<Self>`
* `pub fn poll(&mut self) -> bool` - Reads replies. Returns false once the search window has closed.

```rust
pub fn local_ip() -> Option<IpAddr>
```

This machine's address on the local network (what LAN friends type in).

```rust
pub enum PortStatus {
    Trying,
    /// The router forwarded the port; this is the internet address to share.
    Open(IpAddr),
    /// No UPnP router answered or it refused. Manual forwarding or a VPN is needed for internet play.
    Unavailable(String),
}
```

Progress of an automatic router port-forward.

```rust
pub const LEASE: Duration = Duration::from_secs(4 * 3600);
```

How long a router is asked to forward a port.

```rust
pub fn is_internet(ip: IpAddr) -> bool
```

Whether an address can be reached from the internet. A router behind another router (or behind
the provider's) has one that cannot, whatever it forwards.

```rust
pub fn open_port(port: u16) -> Arc<Mutex<PortStatus>>
```

Asks the router to forward `port` (UDP) to this machine, in a background thread.


## `oz_net::meet`

Everything it takes for two players to find each other, in one place: a game opens a
[`Lobby`] or an [`Attempt`], polls it every frame, and is handed a working connection.

A lobby is reachable by join code over the internet, by address, and on the local network,
all at once and all peer to peer. No server belongs to the game.

```rust
pub fn candidates(
    port: u16,
    public: Option<SocketAddr>,
    v6: Option<SocketAddr>,
    router: Option<&PortStatus>,
) -> Vec<SocketAddr>
```

Every address a friend might reach a socket at.

```rust
pub fn write_invite(addrs: &[SocketAddr]) -> String
```

Addresses as pasteable text: `OZ-` and hex, with a check byte so a cut-off paste is noticed.

```rust
pub fn read_invite(text: &str) -> Option<Vec<SocketAddr>>
```

```rust
pub struct Lobby<In, Out> {
    pub host: Host<In, Out>,
    // and private fields
}
```

The hosting side.

* `pub fn open(port: u16, boards: Option<Boards>) -> io::Result<Self>` - Opens a lobby on `port`, or on any free one if that is taken. `boards` = `None` skips the internet entirely (local play, tests).
* `pub fn open_as(port: u16, boards: Option<Boards>, code: Option<&str>) -> io::Result<Self>` - The same under a code of before, so friends who have it find the way back.
* `pub fn code(&self) -> Option<&str>` - The code friends type.
* `pub fn reach(&self) -> Reach` - Whether friends elsewhere who type the code would find us now. Say it on the screen: a code nobody can find looks like any other.
* `pub fn port(&self) -> u16`
* `pub fn invite(&self) -> Option<String>` - This lobby's addresses as text to paste to a friend: joining with it looks nothing up anywhere. `None` until the internet address is known.
* `pub fn accept_reply(&mut self, text: &str) -> bool` - Lets in the friend whose game showed this reply. False if it is not one.
* `pub fn poll(&mut self) -> Vec<HostEvent<In>>` - Call once per frame.

```rust
pub enum Progress {
    LookingUp,
    /// The host is there; getting through the routers.
    Connecting,
    Connected,
    Failed(&'static str),
}
```

How far joining has got.

```rust
pub struct Attempt<In, Out> {
    pub client: Client<In, Out>,
    // and private fields
}
```

The joining side.

* `pub fn join(target: &str, boards: Boards) -> io::Result<Self>` - `target` is a join code, a direct invite, or an address (`ip` or `ip:port`).
* `pub fn reply(&self) -> Option<String>` - Joining with an invite and not through yet: the text to send back to the host, whose router may need to be told to expect us (see [`Lobby::accept_reply`]).
* `pub fn progress(&self) -> Progress`
* `pub fn poll(&mut self) -> Vec<ClientEvent<In>>` - Call once per frame.


## `oz_net::rendezvous`

Join codes, and the message boards that are their second way to work.

**Two ways at once, and either is enough.** [`crate::dht`] belongs to no one and cannot close.
Public boards answer sooner, carry every address a player has (IPv6 and forwarded ports as
well) and cover networks that block the DHT. They were left out once, and friends stopped
finding each other: so they stay, several of them, each run by somebody else. If all of them
closed, codes would still work. Within one house a board of our own does ([`crate::house`]).
`OPNIX_BOARD` names other boards instead, or `none`.

A host gets a short code like `K7Q4MZ`. Host and joiner both post where
they can be reached (LAN address, the public address STUN reported, a
UPnP-forwarded port, IPv6) under a topic derived from the code on public
message boards. Each reads the other's post and starts sending packets to
every address it lists; the host "punches" toward the joiner so its router
lets the joiner's packets in. After that the boards are not needed: the
game traffic goes directly between players.

**Several boards at once.** Both sides use every board in the list, and one
that works is enough (see [`Boards::chosen`]).

**Light on the boards.** Nothing polls. Each side holds one connection per
board that the board pushes messages down, posts only when an address
changes, and backs off when a board is in trouble. A lobby open all evening
costs a board one idle connection and a handful of short posts.

**Private.** Posts carry addresses, so they are encrypted with a key
stretched from the code, and the topic name does not give the code away.
Never game data.

All of it happens on background threads, so a slow network never stalls a frame.

```rust
pub trait Board: Send + Sync + 'static {
    /// Posts a line to a topic. A later post in the same `slot` replaces the earlier one on
    /// boards that can do that.
    fn post(&self, topic: &str, slot: &str, message: &str) -> io::Result<()>;
    /// Hands over every recent line on `topic`, then new ones as they come, until `stop`.
    /// Returns an error when the board is unreachable; the caller waits and tries again.
    fn follow(
        &self,
        topic: &str,
        stop: &dyn Fn() -> bool,
        line: &mut dyn FnMut(String),
    ) -> io::Result<()>;
    /// Takes back the post in `slot`, on boards that keep posts until told otherwise.
    fn retract(&self, _topic: &str, _slot: &str);
    /// Whether it reaches further than our own network.
    fn is_outside(&self) -> bool;
}
```

A public message board.

```rust
pub struct Ntfy {
    pub base: String,
}
```

An ntfy server (<https://ntfy.sh> or self-hosted).

```rust
pub struct Broker {
    pub address: String,
}
```

An MQTT broker, `host:port`.

```rust
pub struct MemoryBoard(Arc<Mutex<Vec<(String, String)>>>);
```

An in-process board, for tests and same-machine play.

```rust
pub struct Boards(pub Vec<Arc<dyn Board>>);
```

The boards to meet on. Any one of them working is enough.

* `pub fn chosen() -> Self` - The local network ([`crate::house`]) and the public boards, or the comma-separated `OPNIX_BOARD` list instead of those if it is set (`https://ntfy.example.org,mqtt://broker.example.org:1883`; `none` for nothing outside).
* `pub fn home() -> Self` - The local network alone.
* `pub fn parse(list: &str) -> Self`

```rust
pub fn new_code() -> String
```

A fresh random join code.

```rust
pub fn normalize_code(text: &str) -> Option<String>
```

Uppercases and strips spaces and dashes; `None` if it cannot be a code.

```rust
pub fn pretty_code(code: &str) -> String
```

Shown to players as `K7Q-4MZ`.

```rust
pub struct Rendezvous {
    pub code: String,
    // and private fields
}
```

One side of a rendezvous; dropping it stops the board thread.

* `pub fn host(boards: impl Into<Boards>, code: String) -> Self` - Host side: publishes our addresses under `code` and collects joiners to punch toward.
* `pub fn join(boards: impl Into<Boards>, code: String) -> Self` - Joiner side: posts our addresses and watches for the host's.
* `pub fn set_ours(&self, addrs: Vec<SocketAddr>)` - Tells the board thread where we can be reached.
* `pub fn host_addrs(&self) -> Vec<SocketAddr>` - Joiner: the host's addresses, once its post is found.
* `pub fn is_listed(&self) -> bool` - Whether friends elsewhere can read where we are.
* `pub fn found_host(&self) -> bool`
* `pub fn take_joiners(&self) -> Vec<Vec<SocketAddr>>` - Host: joiners who announced themselves since the last call.
* `pub fn trouble(&self) -> Option<String>` - What is wrong, if every board has a problem. One that works is all it takes.


## `oz_net::small`

Messages that say much in few bytes, for what is sent many times a second.

Most of what is told of a thing is nothing: no name, no wound, no shield, a number that could be large and is three.
Written plainly each nothing takes as much room as something. Here numbers take as many bytes as they need, and of
eight bytes only those are sent that are not nought, with one before them that says which.

A message with half the bytes also comes through more often: what is sent as the newest only is lost if any of the
packets it was cut into is.

```rust
pub fn pack<T: Serialize>(what: &T) -> Option<Vec<u8>>
```

Writes something down in as few bytes as that goes without looking at it for long. Nothing, if it cannot be written.

```rust
pub fn unpack<T: DeserializeOwned>(from: &[u8]) -> Option<T>
```

Reads what [`pack`] wrote. Nothing, if that is not what it is.

