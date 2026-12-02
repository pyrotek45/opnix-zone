//! Host/client replication.
//!
//! The model is deliberately simple and cheap:
//!
//! * The host owns the simulation. Clients send their input (and their own
//!   position - movement is owner-authoritative so it feels instant) plus
//!   [`PlayerCommand`]s for anything that changes shared state.
//! * The host broadcasts quantised [`Snapshot`]s (17 bytes per entity) at
//!   20 Hz, dropping to 10 Hz for very large battles. Slow-changing entities
//!   (structures, ore) only travel in periodic "full" snapshots or when the
//!   set changes.
//! * Every snapshot is stamped with the host's clock. Clients keep a
//!   [`ServerClock`] and play remote entities back [`INTERPOLATION`] seconds
//!   behind it from a small buffer, which is smooth even with jitter. Inputs
//!   carry that playback time, so the host can rewind for lag compensation
//!   (see [`crate::lagcomp`]).
//! * Quick taps between input sends are latched so no shot is ever lost, and
//!   both sides drop connections that go silent.
//! * One-shot effects travel as [`FxEvent`] batches, so clients replay the
//!   exact same tracers, explosions and sounds as the host.
//!
//! Clients spawn the same components the host has (`Enemy`, `Structure`,
//! ...), so the presentation layer does not know or care which side it is on.

use crate::{
    combat::{Projectile, Solid},
    enemy::Enemy,
    player::{Arsenal, Health, LocalPlayer, Player, PlayerInput},
    pov,
    session::{Carry, Content, LocalObserver, Map, MatchEntity, MatchSetup, PendingMatch, Seat, player_bundle},
    state::{CommandEvent, FxEvent, LobbyAction, MatchPhase, MatchState, NetRole, Phase, PlayerCommand, Rules},
    structures::{OreNode, Structure},
};
use bevy::{platform::collections::HashMap, prelude::*};
use oz_core::{content::ShotLook, economy::Ore};
use oz_net::{
    Client, ClientEvent, Host, HostEvent, PeerId,
    lan::{Beacon, PortStatus, local_ip, open_port},
    rendezvous::{self, Board, Ntfy, Rendezvous},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    f32::consts::TAU,
    sync::{Arc, Mutex},
    time::Duration,
};

pub const PROTOCOL: u32 = 32;
/// How long the host remembers someone who dropped, so they can reconnect into the same seat.
pub const REJOIN_WINDOW: f32 = 600.0;
/// How far behind the host's clock clients play back remote entities.
pub const INTERPOLATION: f32 = 0.1;
/// How far behind the host plays back remote players' reported positions.
const HOST_INTERPOLATION: f32 = 0.05;
/// Connections silent for this long are treated as gone.
const CLIENT_TIMEOUT: Duration = Duration::from_secs(6);
const HOST_TIMEOUT: Duration = Duration::from_secs(10);
const PING_EVERY: f32 = 1.0;
const INPUT_RATE: f32 = 1.0 / 30.0;
const FULL_SNAPSHOT_EVERY: f32 = 1.0;

/// Stable identity of a replicated entity across machines.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NetId(pub u32);

#[derive(Resource, Default)]
pub struct NetIds {
    last: u32,
}

impl NetIds {
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> NetId {
        self.last += 1;
        NetId(self.last)
    }
}

/// Recent positions of an entity driven over the network: (time, position, yaw), oldest first.
#[derive(Component, Clone, Debug, Default)]
pub struct Remote {
    samples: VecDeque<(f32, Vec3, f32)>,
    /// Players on clients: stance, aim and the rest of the pose, played back on the same
    /// clock as the position so a crouch shows up where (and when) the host had it.
    looks: VecDeque<(f32, Look)>,
    /// Where playback last put the entity (see [`smooth_remote`]); on the host, anything
    /// else having moved a remote player since means the authority teleported them.
    pub placed: Option<Vec3>,
}

/// A remote player's pose bits from a snapshot (see [`EntState`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub flags: u8,
    pub pitch: i8,
    pub aux: u8,
    pub limbs: u8,
    pub extra: u8,
}

/// Host: authority moves of a remote player (respawns, round resets, team swaps). Owner
/// movement is trusted, so without this the guest's next position report would drag them
/// straight back to where they were (where they died). Each move gets a number; the guest
/// jumps there on hearing it and echoes the number back, and until then its reports are ignored.
#[derive(Component, Clone, Copy, Debug)]
pub struct Warp {
    pub seq: u16,
    pub at: Vec3,
    /// The last number the guest has confirmed.
    pub acked: u16,
}

impl Warp {
    pub fn new(at: Vec3) -> Self {
        Self { seq: 1, at, acked: 0 }
    }

    pub fn pending(&self) -> bool {
        self.acked != self.seq
    }
}

/// Host: what a player connected from elsewhere carries on top of [`player_bundle`].
pub fn remote_seat(now: f32, spawn: Vec3) -> impl Bundle {
    (Remote::at(now, spawn, 0.0), crate::lagcomp::ViewTime(now), Warp::new(spawn))
}

impl Remote {
    pub fn at(time: f32, pos: Vec3, yaw: f32) -> Self {
        let mut remote = Self::default();
        remote.push(time, pos, yaw);
        remote
    }

    pub fn push(&mut self, time: f32, pos: Vec3, yaw: f32) {
        // Out-of-order or same-time samples replace the newest instead of reordering.
        if self.samples.back().is_some_and(|(t, ..)| *t >= time) {
            self.samples.pop_back();
        }
        self.samples.push_back((time, pos, yaw));
        while self.samples.len() > 12 {
            self.samples.pop_front();
        }
    }

    pub fn latest(&self) -> Option<(Vec3, f32)> {
        self.samples.back().map(|(_, pos, yaw)| (*pos, *yaw))
    }

    /// Forgets every sample: the entity is at `pos` from `time` on (a teleport).
    pub fn reset(&mut self, time: f32, pos: Vec3, yaw: f32) {
        self.samples.clear();
        self.samples.push_back((time, pos, yaw));
        self.placed = Some(pos);
    }

    pub fn push_look(&mut self, time: f32, look: Look) {
        if self.looks.back().is_some_and(|(t, _)| *t >= time) {
            self.looks.pop_back();
        }
        self.looks.push_back((time, look));
        while self.looks.len() > 12 {
            self.looks.pop_front();
        }
    }

    /// The pose in force at `time`: the newest one sent no later than then.
    pub fn look_at(&self, time: f32) -> Option<Look> {
        self.looks.iter().rev().find(|(t, _)| *t <= time).or(self.looks.front()).map(|(_, look)| *look)
    }

    /// Position and yaw at `time`, interpolated between the samples around it.
    pub fn sample(&self, time: f32) -> Option<(Vec3, f32)> {
        let after = self.samples.iter().position(|(t, ..)| *t >= time);
        match after {
            None => self.latest(),
            Some(0) => self.samples.front().map(|(_, p, y)| (*p, *y)),
            Some(i) => {
                let ((ta, pa, ya), (tb, pb, yb)) = (self.samples[i - 1], self.samples[i]);
                // Teleports (respawns) snap instead of sliding across the map.
                if pa.distance(pb) > 8.0 {
                    return Some((pb, yb));
                }
                let k = ((time - ta) / (tb - ta).max(1e-4)).clamp(0.0, 1.0);
                let turn = (yb - ya + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
                Some((pa.lerp(pb, k), ya + turn * k))
            }
        }
    }
}

/// Client: estimate of the host's clock (`host time = local time + offset`).
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct ServerClock {
    pub offset: f32,
    pub synced: bool,
}

impl ServerClock {
    pub fn now(&self, local: f32) -> f32 {
        local + self.offset
    }

    /// The moment of the world a client is currently showing.
    pub fn view(&self, local: f32) -> f32 {
        self.now(local) - INTERPOLATION
    }

    /// Feeds a snapshot timestamp. Fast arrivals pull the estimate forward at once;
    /// slow ones (network hiccups) only nudge it back, so jitter never makes time jump backwards.
    fn observe(&mut self, server_time: f32, local: f32) {
        let sample = server_time - local;
        if !self.synced || sample > self.offset {
            self.offset = sample;
            self.synced = true;
        } else {
            self.offset += (sample - self.offset) * 0.02;
        }
    }
}

/// Round-trip time to the host in milliseconds (clients), for display.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Ping(pub u16);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum JoinRole {
    #[default]
    Player,
    Spectator,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum C2S {
    /// `token` identifies this install across reconnects (0 = none).
    Hello {
        protocol: u32,
        name: String,
        token: u64,
    },
    /// `view` is the server time of the world the client is showing (for lag compensation).
    /// `warp` is the last [`Warp`] the client has jumped to; `pos` only counts once it is current.
    Input {
        epoch: u32,
        input: PlayerInput,
        pos: Vec3,
        view: f32,
        warp: u16,
    },
    Command { epoch: u32, command: PlayerCommand },
    CameraUpload { epoch: u32, number: u32, clip: Option<pov::CameraClip> },
    /// `sent` comes back in a pong; `rtt` reports the last measured round trip in ms.
    Ping {
        sent: f32,
        rtt: u16,
    },
    SpectatorHello { protocol: u32, name: String, token: u64 },
    WatchSubject { epoch: u32, fighter: Option<u8> },
}

impl JoinRole {
    fn hello(self, name: String, token: u64) -> C2S {
        match self {
            Self::Player => C2S::Hello { protocol: PROTOCOL, name, token },
            Self::Spectator => C2S::SpectatorHello { protocol: PROTOCOL, name, token },
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub enum S2C {
    /// `epoch` counts the host's relaunches; snapshots from any other epoch are stale.
    Welcome { seat: Seat, role: JoinRole, rules: Rules, epoch: u32 },
    /// The lobby is reloading on new rules (a new mode or map, or the rematch): drop this
    /// match, build the world from `rules` and carry on as `team`, on the same connection.
    Relaunch { rules: Rules, team: u8, role: JoinRole, epoch: u32 },
    /// The host changed a setting that needs no new world (score limit, bots, ...).
    Rules { epoch: u32, rules: Rules },
    Refused(String),
    Snapshot(Snapshot),
    You { epoch: u32, private: Private },
    Fx { epoch: u32, effects: Vec<FxEvent> },
    DeathReplay { epoch: u32, replay: crate::replay::DeathClip },
    CameraRequest { epoch: u32, request: pov::CaptureRequest },
    CameraPlayback { epoch: u32, death: pov::CameraDeath },
    Pong { sent: f32 },
    LobbySeat { epoch: u32, seat: Seat, role: JoinRole },
    Observers { epoch: u32, names: Vec<String> },
    ObserverGear { epoch: u32, frame: ObserverGear },
}

/// One watched fighter's equipment at a snapshot timestamp.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ObserverGear {
    time: f32,
    fighter: u8,
    slot: u8,
    weapon: Option<oz_core::arsenal::WeaponState>,
    health: Health,
    shots: u32,
    reload: f32,
    reload_total: f32,
    reload_empty: bool,
    speed: f32,
    vertical: f32,
    grounded: bool,
    climbing: bool,
    sprinting: bool,
    gear: u8,
    gear_left: u8,
    perk: u8,
}

mod kind {
    pub const PLAYER: u8 = 0;
    pub const ENEMY: u8 = 1;
    pub const PROJECTILE: u8 = 2;
    pub const STRUCTURE: u8 = 3;
    pub const ORE: u8 = 4;
    /// Scavenge loot on the ground; sent every snapshot so a taken one vanishes at once.
    pub const PICKUP: u8 = 5;

    pub fn is_static(kind: u8) -> bool {
        kind == STRUCTURE || kind == ORE
    }
}

/// 18 bytes on the wire.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct EntState {
    pub id: u32,
    pub kind: u8,
    /// Player id, enemy kind, projectile look, structure kind or ore type.
    pub sub: u8,
    pub pos: [i16; 3],
    pub yaw: u8,
    /// Look pitch (players), quantised to i8.
    pub pitch: i8,
    /// Health fraction, 0..=255.
    pub hp: u8,
    /// Kind-specific byte: attack / shot counters, current weapon.
    pub aux: u8,
    /// Players: presentation flags (stance, aiming, reloading...).
    pub flags: u8,
    /// Players: limbs shot off (`player::limb` bits).
    pub limbs: u8,
    /// Players: bit 0 = flashlight on, upper bits = optic zoom step.
    pub extra: u8,
}

impl EntState {
    fn apply_player_input(&self, input: &mut PlayerInput) {
        input.weapon = self.aux & 0x3f;
        input.pitch = unpack_pitch(self.pitch);
        input.stance = self.flags & crate::player::flags::STANCE;
        input.buttons = if self.flags & crate::player::flags::AIMING != 0 { crate::player::buttons::AIM } else { 0 };
        input.lean = crate::player::flags::lean(self.flags);
        input.cover = self.limbs >> 4;
        input.light = self.extra & 1 != 0;
        input.zoom_step = self.extra >> 1;
    }

    fn apply_player(&self, player: &mut Player) {
        player.flags = self.flags;
        player.lost = self.limbs & 0x0f;
        player.team = self.aux >> 6;
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Snapshot {
    /// The host's clock when this snapshot was taken.
    pub time: f32,
    /// Which relaunch of the match this belongs to (see [`S2C::Welcome`]).
    pub epoch: u32,
    /// Full snapshots also carry static entities and prune ones that vanished.
    pub full: bool,
    pub state: MatchState,
    pub entities: Vec<EntState>,
}

/// State only its owner needs.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Private {
    pub health: Health,
    pub arsenal: Arsenal,
    pub respawn: f32,
    pub team: u8,
    pub gear_left: u8,
    /// Which gear the class carries.
    pub gear: u8,
    /// Killstreak progress and earned rewards.
    pub streak: u16,
    pub streak_progress: u16,
    pub rewards: [u8; crate::killstreak::STACK],
    pub streaks: [u8; 3],
    /// Limbs shot off, and how much each has left (0..255 of `LIMB_HP`).
    pub lost: u8,
    #[serde(default)]
    pub limbs: [u8; 4],
    /// The active perk, for client-side prediction and presentation.
    pub perk: u8,
    /// The latest authority move of this player ([`Warp`]): its number and where to.
    pub warp: u16,
    pub warp_at: Vec3,
}

/// Position quantisation derived from the map size (about 1 cm on a 320 m map).
#[derive(Clone, Copy)]
struct Quant {
    xz: f32,
}

impl Quant {
    const Y: f32 = 0.01;

    fn new(rules: &Rules) -> Self {
        Self { xz: rules.recipe.half_extent / 32_000.0 }
    }

    fn pack(&self, p: Vec3) -> [i16; 3] {
        [(p.x / self.xz) as i16, (p.y / Self::Y).clamp(-32_000.0, 32_000.0) as i16, (p.z / self.xz) as i16]
    }

    fn unpack(&self, p: [i16; 3]) -> Vec3 {
        Vec3::new(p[0] as f32 * self.xz, p[1] as f32 * Self::Y, p[2] as f32 * self.xz)
    }
}

fn pack_yaw(rotation: Quat) -> u8 {
    let yaw = rotation.to_euler(EulerRot::YXZ).0;
    ((yaw.rem_euclid(TAU) / TAU) * 256.0) as u8
}

fn unpack_yaw(yaw: u8) -> f32 {
    yaw as f32 / 256.0 * TAU
}

fn pack_pitch(pitch: f32) -> i8 {
    (pitch / 1.5 * 127.0).clamp(-127.0, 127.0) as i8
}

fn unpack_pitch(pitch: i8) -> f32 {
    pitch as f32 / 127.0 * 1.5
}

fn fraction(health: &Health) -> u8 {
    if health.alive() { ((health.fraction() * 255.0) as u8).max(1) } else { 0 }
}

pub struct HostLink {
    pub host: Host<C2S, S2C>,
    /// Peer -> player id, once they have said hello.
    pub peers: HashMap<PeerId, u8>,
    observers: HashMap<PeerId, Seat>,
    observer_targets: HashMap<PeerId, u8>,
    send_timer: f32,
    full_timer: f32,
    /// The port players connect to.
    pub port: u16,
    /// Answers "who is hosting?" on the local network.
    beacon: Option<Beacon>,
    /// Automatic router port forwarding, if attempted.
    pub router: Option<Arc<Mutex<PortStatus>>>,
    /// Peer -> reconnect token.
    tokens: HashMap<PeerId, u64>,
    /// Join-code matchmaking through a public board (internet hosts only).
    pub rendezvous: Option<Rendezvous>,
    rendezvous_timer: f32,
    /// Players who dropped recently, kept so they can take their seat back.
    departed: Vec<Departed>,
    /// Players whose connection just dropped: their robot stays in the match for
    /// [`HostLink::grace`] seconds, so a quick reconnect picks up exactly where it left off.
    orphans: Vec<Orphan>,
    /// Seconds a dropped player's robot waits for them before it is taken out of the match.
    pub grace: f32,
    /// Relaunches so far (see [`S2C::Relaunch`]).
    pub epoch: u32,
}

/// How long a dropped guest's robot stays in the match by default.
pub const ORPHAN_GRACE: f32 = 12.0;

/// A player whose connection dropped, still in the match (see [`HostLink::orphans`]).
#[derive(Clone, Copy, Debug)]
struct Orphan {
    token: u64,
    id: u8,
    left_at: f32,
}

/// Everything needed to put a reconnecting player back where they were.
#[derive(Clone, Debug)]
struct Departed {
    token: u64,
    id: u8,
    team: u8,
    kills: u16,
    deaths: u16,
    perk: u8,
    gear: u8,
    loadout: Option<crate::player::Loadout>,
    arsenal: Arsenal,
    left_at: f32,
}

/// Host: tells every guest the lobby is reloading on `rules`, with the team each will be on.
pub fn announce_relaunch(host: &mut HostLink, rules: &Rules, teams: &[(u8, u8)]) {
    host.epoch = host.epoch.wrapping_add(1);
    host.observer_targets.clear();
    // Disconnected guests can rejoin, but their saved combat state belongs to the old match.
    host.departed.clear();
    let peers: Vec<(PeerId, u8)> = host.peers.iter().map(|(peer, id)| (*peer, *id)).collect();
    for (peer, id) in peers {
        let team = teams.iter().find(|(player, _)| *player == id).map_or(0, |(_, team)| *team);
        host.host.send(peer, &S2C::Relaunch { rules: rules.clone(), team, role: JoinRole::Player, epoch: host.epoch });
    }
    for (&peer, seat) in &mut host.observers {
        if rules.hunt || !rules.pvp {
            seat.team = 0;
        }
        host.host.send(peer, &S2C::Relaunch { rules: rules.clone(), team: seat.team, role: JoinRole::Spectator, epoch: host.epoch });
    }
    host.host.flush();
}

pub(crate) fn seat_ranked_guests(host: &mut HostLink) -> impl Iterator<Item = Seat> + '_ {
    host.observers.drain().map(|(peer, seat)| {
        host.peers.insert(peer, seat.id);
        seat
    })
}

pub fn spectators_allowed(rules: &Rules) -> bool {
    !rules.ranked && (rules.pvp || rules.horde && rules.lobby_all_modes)
}

impl HostLink {
    /// Send a full snapshot on the next frame.
    pub fn resend_soon(&mut self) {
        self.send_timer = 0.0;
        self.full_timer = 0.0;
    }

    pub fn router_status(&self) -> Option<PortStatus> {
        self.router.as_ref().and_then(|status| status.lock().ok().map(|s| s.clone()))
    }

    /// The code friends type to join, if this host is reachable that way.
    pub fn join_code(&self) -> Option<String> {
        self.rendezvous.as_ref().map(|r| r.code.clone())
    }

    /// Our address as the internet sees it (from STUN).
    pub fn public_addr(&self) -> Option<std::net::SocketAddr> {
        self.host.public_addr()
    }

    /// Every address a friend might reach us at.
    fn candidates(&self) -> Vec<std::net::SocketAddr> {
        let mut out = Vec::new();
        // Bound to one specific address (tests, multi-homed machines): that one first.
        if let Ok(bound) = self.host.local_addr()
            && !bound.ip().is_unspecified()
        {
            out.push(bound);
        }
        if let Some(ip) = local_ip() {
            out.push(std::net::SocketAddr::new(ip, self.port));
        }
        if let Some(public) = self.host.public_addr() {
            out.push(public);
        }
        if let Some(PortStatus::Open(ip)) = self.router_status() {
            out.push(std::net::SocketAddr::new(ip, self.port));
        }
        out.dedup();
        out
    }
}

pub struct ClientLink {
    pub client: Client<S2C, C2S>,
    pub player: u8,
    pub role: JoinRole,
    /// Where we connected and who we are, for reconnecting.
    pub address: String,
    /// The join code used, if any (reconnects go through it again).
    pub code: Option<String>,
    pub name: String,
    pub token: u64,
    send_timer: f32,
    ping_timer: f32,
    rtt: u16,
    /// Buttons pressed since the last input send, so short taps are never lost.
    latched: u8,
    /// Net id -> (local entity, static?).
    entities: HashMap<u32, (Entity, bool)>,
    /// The host's relaunch count this client is in step with.
    pub epoch: u32,
    /// The last [`Warp`] applied to our own player.
    warp: u16,
    /// The remainder of a receive batch after a welcome or relaunch.
    deferred: Vec<ClientEvent<S2C>>,
    watched: Option<u8>,
    observer_gear: VecDeque<ObserverGear>,
}

impl ClientLink {
    pub fn watch_subject(&mut self, fighter: Option<u8>) {
        if self.role != JoinRole::Spectator || self.watched == fighter {
            return;
        }
        self.watched = fighter;
        self.observer_gear.clear();
        self.client.send(&C2S::WatchSubject { epoch: self.epoch, fighter });
        self.client.flush();
    }
}

#[derive(Resource, Default)]
#[allow(clippy::large_enum_variant)]
pub enum NetLink {
    #[default]
    None,
    Host(HostLink),
    Client(ClientLink),
}

impl NetLink {
    pub fn remote_players(&self) -> usize {
        match self {
            NetLink::Host(link) => link.peers.len(),
            _ => 0,
        }
    }

    pub fn remote_guests(&self) -> usize {
        match self {
            NetLink::Host(link) => link.peers.len() + link.observers.len(),
            _ => 0,
        }
    }
}

/// Opens a listen server and returns a setup ready for [`PendingMatch`].
/// Loopback-only hosts (tests, local experiments) skip LAN discovery and router setup.
pub fn host_setup(rules: Rules, player_name: impl Into<String>, addr: &str, dedicated: bool) -> std::io::Result<MatchSetup> {
    let bound_loopback = addr.starts_with("127.") || addr.starts_with("localhost");
    let board = (!bound_loopback).then(default_board);
    host_setup_with(rules, player_name, addr, dedicated, board)
}

/// The public board join codes go through: ntfy.sh, or `OPNIX_BOARD` if set.
pub fn default_board() -> Arc<dyn Board> {
    let base = std::env::var("OPNIX_BOARD").ok().filter(|b| !b.trim().is_empty()).unwrap_or_else(|| rendezvous::DEFAULT_BOARD.to_string());
    Arc::new(Ntfy { base })
}

/// Like [`host_setup`], with an explicit board for join codes (`None` = no code).
pub fn host_setup_with(rules: Rules, player_name: impl Into<String>, addr: &str, dedicated: bool, board: Option<Arc<dyn Board>>) -> std::io::Result<MatchSetup> {
    let mut host = Host::bind(addr)?;
    let bound = host.local_addr()?;
    let public = !bound.ip().is_loopback();
    if public {
        host.discover_public_address();
    }
    let link = NetLink::Host(HostLink {
        host,
        peers: HashMap::default(),
        observers: HashMap::default(),
        observer_targets: HashMap::default(),
        send_timer: 0.0,
        full_timer: 0.0,
        port: bound.port(),
        beacon: if public { Beacon::bind() } else { None },
        router: public.then(|| open_port(bound.port())),
        tokens: HashMap::default(),
        rendezvous: board.map(|board| Rendezvous::host(board, rendezvous::new_code())),
        rendezvous_timer: 0.0,
        departed: Vec::new(),
        orphans: Vec::new(),
        grace: ORPHAN_GRACE,
        epoch: 0,
    });
    Ok(MatchSetup { rules, role: NetRole::Host, link, player_name: player_name.into(), local_player: (!dedicated).then_some(0), local_team: 0, carry: None })
}

/// A connection that is waiting for the host's welcome.
#[derive(Resource)]
pub struct Joining {
    client: Option<Client<S2C, C2S>>,
    address: String,
    token: u64,
    waited: f32,
    /// Joining by code: the board conversation that finds the host.
    rendezvous: Option<Rendezvous>,
}

/// Set when a client loses its host unexpectedly: where to reconnect.
#[derive(Resource, Clone, Debug)]
pub struct LostHost {
    pub address: String,
    pub code: Option<String>,
    pub name: String,
    pub token: u64,
    pub role: JoinRole,
}

/// Lobby spectators are kept separate from the simulation's fighter roster.
#[derive(Resource, Default, Debug, PartialEq)]
pub struct ObserverList(pub Vec<String>);

/// Outcome of the last join attempt, for menus to display.
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub enum JoinStatus {
    #[default]
    Idle,
    Connecting,
    /// Joining by code; the text says how far it got.
    Finding(String),
    Failed(String),
}

pub fn join(commands: &mut Commands, addr: &str, name: impl Into<String>) {
    join_as(commands, addr, name, 0);
}

/// Joins with a reconnect token: a host that remembers the token gives back the same seat, team and score.
pub fn join_as(commands: &mut Commands, addr: &str, name: impl Into<String>, token: u64) {
    join_as_role(commands, addr, name, token, JoinRole::Player);
}

pub fn join_as_role(commands: &mut Commands, addr: &str, name: impl Into<String>, token: u64, role: JoinRole) {
    match Client::connect(addr) {
        Ok(mut client) => {
            client.send(&role.hello(name.into(), token));
            commands.insert_resource(Joining { client: Some(client), address: addr.to_string(), token, waited: 0.0, rendezvous: None });
            commands.insert_resource(JoinStatus::Connecting);
        }
        Err(error) => commands.insert_resource(JoinStatus::Failed(format!("COULD NOT CONNECT: {error}"))),
    }
}

/// Joins with a code from the host's lobby: finds the host through the public
/// board, then both sides punch through their routers.
pub fn join_code(commands: &mut Commands, code: &str, name: impl Into<String>, token: u64) {
    join_code_role(commands, code, name, token, JoinRole::Player);
}

pub fn join_code_role(commands: &mut Commands, code: &str, name: impl Into<String>, token: u64, role: JoinRole) {
    join_code_with_role(commands, code, name, token, role, default_board());
}

pub fn join_code_with(commands: &mut Commands, code: &str, name: impl Into<String>, token: u64, board: Arc<dyn Board>) {
    join_code_with_role(commands, code, name, token, JoinRole::Player, board);
}

pub fn join_code_with_role(commands: &mut Commands, code: &str, name: impl Into<String>, token: u64, role: JoinRole, board: Arc<dyn Board>) {
    let Some(code) = rendezvous::normalize_code(code) else {
        commands.insert_resource(JoinStatus::Failed("THAT IS NOT A JOIN CODE".into()));
        return;
    };
    match Client::open() {
        Ok(mut client) => {
            client.discover_public_address();
            // Queued now, sent the moment the host answers.
            client.send(&role.hello(name.into(), token));
            let rendezvous = Rendezvous::join(board, code.clone());
            commands.insert_resource(Joining { client: Some(client), address: code, token, waited: 0.0, rendezvous: Some(rendezvous) });
            commands.insert_resource(JoinStatus::Finding("LOOKING UP THE CODE...".into()));
        }
        Err(error) => commands.insert_resource(JoinStatus::Failed(format!("COULD NOT OPEN A SOCKET: {error}"))),
    }
}

pub fn poll_joining(time: Res<Time>, joining: Option<ResMut<Joining>>, mut pending: ResMut<PendingMatch>, mut commands: Commands) {
    let Some(mut joining) = joining else { return };
    joining.waited += time.delta_secs();
    let mut outcome = None;
    // Joining by code: keep the board told where we are, and try wherever the host says it is.
    let joining = &mut *joining;
    if let (Some(rendezvous), Some(client)) = (&joining.rendezvous, &mut joining.client) {
        let mut ours = Vec::new();
        if let Some(ip) = local_ip() {
            ours.push(std::net::SocketAddr::new(ip, client.local_port()));
        }
        // Give STUN a moment so the first post already carries the public address.
        if let Some(public) = client.public_addr() {
            ours.push(public);
        }
        if client.public_addr().is_some() || joining.waited > 2.0 {
            rendezvous.set_ours(ours);
        }
        client.add_candidates(&rendezvous.host_addrs());
        let status = if client.is_established() {
            None
        } else if rendezvous.found_host() {
            Some("FOUND THE HOST - CONNECTING...".to_string())
        } else if let Some(trouble) = rendezvous.trouble() {
            Some(format!("CANNOT REACH THE CODE BOARD ({})", trouble.chars().take(40).collect::<String>().to_uppercase()))
        } else {
            Some("LOOKING UP THE CODE...".to_string())
        };
        if let Some(status) = status {
            commands.insert_resource(JoinStatus::Finding(status));
        }
    }
    let mut events = joining.client.as_mut().map(|client| client.poll()).unwrap_or_default().into_iter();
    for event in events.by_ref() {
        match event {
            ClientEvent::Message(S2C::Welcome { seat, role, rules, epoch }) => {
                outcome = Some(Ok((seat, role, rules, epoch)));
                break;
            }
            ClientEvent::Message(S2C::Refused(why)) => {
                outcome = Some(Err(why));
                break;
            }
            ClientEvent::Disconnected => {
                outcome = Some(Err("HOST CLOSED THE CONNECTION".into()));
                break;
            }
            ClientEvent::Message(_) => {}
        }
    }
    let limit = if joining.rendezvous.is_some() { 30.0 } else { 8.0 };
    if joining.waited > limit && outcome.is_none() {
        outcome = Some(Err(match &joining.rendezvous {
            Some(r) if !r.found_host() => "NO GAME WITH THAT CODE (OR THE CODE BOARD IS UNREACHABLE)".into(),
            Some(_) => "FOUND THE HOST BUT COULD NOT GET THROUGH ITS ROUTER".into(),
            None => "HOST DID NOT ANSWER".into(),
        }));
    }
    let Some(outcome) = outcome else { return };
    commands.remove_resource::<Joining>();
    match outcome {
        Ok((Seat { id: player, name, team }, role, rules, epoch)) => {
            // Take the socket out of the resource we are about to drop.
            let Some(client) = joining.client.take() else {
                return;
            };
            let code = joining.rendezvous.as_ref().map(|r| r.code.clone());
            let address = client.host_addr().map_or(joining.address.clone(), |a| a.to_string());
            let link = NetLink::Client(ClientLink {
                client,
                player,
                role,
                address,
                code,
                name: name.clone(),
                token: joining.token,
                send_timer: 0.0,
                ping_timer: 0.0,
                rtt: 0,
                latched: 0,
                entities: HashMap::default(),
                epoch,
                warp: 0,
                deferred: events.collect(),
                watched: None,
                observer_gear: VecDeque::new(),
            });
            pending.0 = Some(MatchSetup {
                rules, role: NetRole::Client, link, player_name: name, local_player: Some(player), local_team: team,
                carry: Some(Carry { observing: role == JoinRole::Spectator, ..default() }),
            });
            commands.insert_resource(JoinStatus::Idle);
        }
        Err(why) => commands.insert_resource(JoinStatus::Failed(why)),
    }
}

/// Host: accept players, apply their input, forward their commands.
#[allow(clippy::too_many_arguments)]
pub fn host_receive(
    time: Res<Time>,
    mut link: ResMut<NetLink>,
    content: Res<Content>,
    map: Res<Map>,
    rules: Res<Rules>,
    modes: Res<crate::session::Modes>,
    state: Res<MatchState>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut players: Query<(Entity, &mut Player, &mut PlayerInput, &mut Remote, &Arsenal, Option<&mut Warp>)>,
    // Everyone not driven over the network (local player, bots); remote players come from `players`.
    everyone: Query<(&Player, Has<crate::bots::Bot>), Without<Remote>>,
    mut orders: EventWriter<CommandEvent>,
    mut fx: EventWriter<FxEvent>,
    mut camera_uploads: EventWriter<pov::CaptureSubmission>,
) {
    let NetLink::Host(link) = &mut *link else {
        return;
    };
    let now = time.elapsed_secs();
    if let Some(beacon) = &link.beacon {
        let mode = modes.0.get(rules.mode as usize).map_or("MATCH", |m| m.name);
        let host_name = state.roster.iter().find(|r| r.id == 0).map_or("DEDICATED SERVER", |r| r.name.as_str());
        let humans = state.roster.iter().filter(|r| !r.bot).count() as u8;
        beacon.poll(link.port, host_name, mode, humans);
    }
    // Join codes: keep our addresses posted, and punch toward everyone who wants in.
    link.rendezvous_timer -= time.delta_secs();
    if link.rendezvous_timer <= 0.0 {
        link.rendezvous_timer = 1.0;
        let candidates = link.candidates();
        if let Some(rendezvous) = &link.rendezvous {
            rendezvous.set_ours(candidates);
        }
    }
    let joiners = link.rendezvous.as_ref().map(|r| r.take_joiners()).unwrap_or_default();
    for addr in joiners.into_iter().flatten() {
        link.host.punch(addr);
    }
    // A remote player nobody is connected as (a seat carried over a relaunch whose guest
    // never came back): give them the same grace as anyone who drops.
    let seated: Vec<u8> = link.peers.values().copied().chain(link.orphans.iter().map(|o| o.id)).collect();
    for (_, player, ..) in players.iter().filter(|(_, player, ..)| !seated.contains(&player.id)) {
        link.orphans.push(Orphan { token: 0, id: player.id, left_at: now });
    }
    // Dropped players who did not make it back in time leave the match (their seat, team and
    // score are remembered for a while longer in case they still return).
    let grace = link.grace;
    let expired: Vec<Orphan> = link.orphans.iter().copied().filter(|o| now - o.left_at >= grace).collect();
    link.orphans.retain(|o| now - o.left_at < grace);
    for orphan in expired {
        if let Some((entity, player, _, _, arsenal, _)) = players.iter().find(|(_, player, ..)| player.id == orphan.id) {
            fx.write(FxEvent::notice(format!("{} LEFT", player.name)));
            if orphan.token != 0 {
                link.departed.push(Departed::from_player(orphan.token, player, arsenal, now));
            }
            commands.entity(entity).despawn();
        }
    }
    // Peers that went quiet are dropped as if they had disconnected.
    let stale: Vec<PeerId> = link.peers.keys().chain(link.observers.keys()).copied()
        .filter(|peer| link.host.silent_for(*peer).is_some_and(|d| d > HOST_TIMEOUT)).collect();
    let mut events = link.host.poll();
    for peer in stale {
        link.host.kick(peer);
        events.push(HostEvent::Disconnected(peer));
    }
    let may_switch = state.phase == Phase::Lobby && state.countdown <= 0.0
        && spectators_allowed(&rules) && spectators_allowed(state.selected_rules(&rules));
    let mut switched = Vec::new();
    for event in events {
        match event {
            HostEvent::Connected(_) => {}
            HostEvent::Message(peer, hello @ (C2S::Hello { .. } | C2S::SpectatorHello { .. })) => {
                let (protocol, name, token, role) = match hello {
                    C2S::Hello { protocol, name, token } => (protocol, name, token, JoinRole::Player),
                    C2S::SpectatorHello { protocol, name, token } => (protocol, name, token, JoinRole::Spectator),
                    _ => unreachable!(),
                };
                if protocol != PROTOCOL {
                    link.host.send(peer, &S2C::Refused("VERSION MISMATCH".into()));
                    continue;
                }
                if link.peers.contains_key(&peer) || link.observers.contains_key(&peer) {
                    continue;
                }
                let selected = state.selected_rules(&rules);
                if role == JoinRole::Spectator && (!spectators_allowed(&rules) || !spectators_allowed(selected)) {
                    link.host.send(peer, &S2C::Refused("SPECTATORS ARE UNAVAILABLE IN THIS MODE".into()));
                    continue;
                }
                let mut returning_observer = None;
                // The same install connecting again while its old connection lingers: drop the old
                // one, and hand its robot straight over to the new connection below.
                if token != 0 {
                    let old: Vec<PeerId> = link.tokens.iter().filter(|(p, t)| **t == token && **p != peer).map(|(p, _)| *p).collect();
                    for old_peer in old {
                        link.host.kick(old_peer);
                        link.tokens.remove(&old_peer);
                        link.observer_targets.remove(&old_peer);
                        returning_observer = link.observers.remove(&old_peer).or(returning_observer);
                        if let Some(id) = link.peers.remove(&old_peer) {
                            link.orphans.retain(|o| o.id != id);
                            link.orphans.push(Orphan { token, id, left_at: now });
                        }
                    }
                }
                // Back while the robot is still in the match: take it over as it is (where it
                // stands, its health, ammo, score and team), the host jumps the guest there.
                let waiting = (token != 0).then(|| link.orphans.iter().position(|o| o.token == token)).flatten();
                if role == JoinRole::Player && let Some(index) = waiting
                    && let Some((entity, player, mut input, mut remote, _, warp)) = players.iter_mut().find(|(_, player, ..)| player.id == link.orphans[index].id)
                {
                    let orphan = link.orphans.remove(index);
                    let at = remote.placed.or(remote.latest().map(|(at, _)| at)).unwrap_or_default();
                    remote.reset(now, at, input.yaw);
                    input.buttons = 0;
                    match warp {
                        Some(mut warp) => {
                            warp.seq = warp.seq.wrapping_add(1).max(1);
                            warp.at = at;
                        }
                        None => {
                            commands.entity(entity).insert(Warp::new(at));
                        }
                    }
                    commands.entity(entity).insert(crate::lagcomp::ViewTime(now));
                    link.peers.insert(peer, orphan.id);
                    link.tokens.insert(peer, token);
                    link.full_timer = 0.0;
                    let seat = Seat { id: orphan.id, name: player.name.clone(), team: player.team };
                    link.host.send(peer, &S2C::Welcome { seat, role, rules: rules.clone(), epoch: link.epoch });
                    fx.write(FxEvent::notice(format!("{} RECONNECTED", player.name)));
                    continue;
                }
                link.departed.retain(|d| now - d.left_at < REJOIN_WINDOW);
                let back = (token != 0 && role == JoinRole::Player).then(|| link.departed.iter().position(|d| d.token == token)).flatten().map(|i| link.departed.remove(i));
                let held: Vec<u8> = link.orphans.iter().map(|o| o.id).collect();
                let free = |id: u8| !link.peers.values().any(|used| *used == id)
                    && !link.observers.values().any(|seat| seat.id == id) && !held.contains(&id);
                let id = match back.as_ref().map(|d| d.id).or_else(|| returning_observer.as_ref().map(|seat| seat.id)).filter(|id| free(*id)) {
                    Some(id) => id,
                    None => {
                        let Some(id) = (1..crate::bots::FIRST_BOT_ID).find(|id| free(*id)) else {
                            link.host.send(peer, &S2C::Refused("SERVER FULL".into()));
                            continue;
                        };
                        id
                    }
                };
                let mut name = crate::versus::clean_name(&name);
                if name.is_empty() {
                    name = format!("PLAYER {id}");
                }
                // Two players with the same name get told apart.
                let taken: Vec<&str> = everyone.iter().map(|(p, _)| p.name.as_str())
                    .chain(players.iter().map(|(_, p, ..)| p.name.as_str()))
                    .chain(link.observers.values().map(|seat| seat.name.as_str())).collect();
                let name = crate::versus::unique_name(&name, &taken);
                let team = match &back {
                    // (Unless the lobby has switched to a hunt since: then everyone is on the squad.)
                    Some(seat) if selected.pvp && !selected.hunt => seat.team,
                    // Terrorist hunt: every human is on the squad.
                    _ if selected.hunt || !selected.pvp => 0,
                    _ => crate::versus::team_for_newcomer(everyone.iter().map(|(p, bot)| (p.team, bot)).chain(players.iter().map(|(_, p, ..)| (p.team, false)))),
                };
                let seat = Seat { id, name: name.clone(), team };
                if role == JoinRole::Spectator {
                    link.observers.insert(peer, seat.clone());
                    if token != 0 {
                        link.tokens.insert(peer, token);
                    }
                    link.full_timer = 0.0;
                    link.host.send(peer, &S2C::Welcome { seat, role, rules: rules.clone(), epoch: link.epoch });
                    fx.write(FxEvent::notice(format!("{name} JOINED AS SPECTATOR")));
                    continue;
                }
                let bundle = player_bundle(&content, &rules, &map, id, name.clone(), team);
                let spawn = crate::player::spawn_point(&map, id, rules.pvp.then_some(team));
                let entity = commands.spawn((bundle, ids.next(), remote_seat(now, spawn))).id();
                if team != 0 && !rules.pvp {
                    commands.entity(entity).queue(move |mut entity: EntityWorldMut| {
                        if let Some(mut player) = entity.get_mut::<Player>() {
                            player.team = team;
                        }
                    });
                }
                if let Some(seat) = back.clone() {
                    let gear_count = content.gear.get(seat.gear as usize).map_or(0, |g| g.count);
                    commands.entity(entity).queue(move |mut entity: EntityWorldMut| seat.restore(&mut entity, gear_count));
                }
                link.peers.insert(peer, id);
                if token != 0 {
                    link.tokens.insert(peer, token);
                }
                link.full_timer = 0.0;
                link.host.send(peer, &S2C::Welcome { seat, role, rules: rules.clone(), epoch: link.epoch });
                fx.write(FxEvent::notice(if back.is_some() { format!("{name} RECONNECTED") } else { format!("{name} JOINED") }));
            }
            HostEvent::Message(peer, message) => {
                if let Some(seat) = link.observers.get_mut(&peer) {
                    match message {
                        C2S::Ping { sent, .. } => link.host.send_latest(peer, &S2C::Pong { sent }),
                        C2S::WatchSubject { epoch, fighter } if epoch == link.epoch => {
                            if let Some(fighter) = fighter {
                                link.observer_targets.insert(peer, fighter);
                            } else {
                                link.observer_targets.remove(&peer);
                            }
                        }
                        C2S::Command { epoch, command: PlayerCommand::Lobby(LobbyAction::Observe) }
                            if epoch == link.epoch && may_switch && !switched.contains(&peer) =>
                        {
                            let seat = seat.clone();
                            let spawn = crate::player::spawn_point(&map, seat.id, rules.pvp.then_some(seat.team));
                            commands.spawn((player_bundle(&content, &rules, &map, seat.id, seat.name.clone(), seat.team), ids.next(), remote_seat(now, spawn)));
                            link.observers.remove(&peer);
                            link.observer_targets.remove(&peer);
                            link.peers.insert(peer, seat.id);
                            link.host.send(peer, &S2C::LobbySeat { seat, role: JoinRole::Player, epoch: link.epoch });
                            switched.push(peer);
                        }
                        C2S::Command { epoch, command: PlayerCommand::Rename(name) } if epoch == link.epoch => {
                            let name = crate::versus::clean_name(&name);
                            if !name.is_empty() {
                                seat.name = name;
                                link.host.send(peer, &S2C::LobbySeat { seat: seat.clone(), role: JoinRole::Spectator, epoch: link.epoch });
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                let Some(&id) = link.peers.get(&peer) else {
                    continue;
                };
                match message {
                    C2S::Input { epoch, input, pos, view, warp } if epoch == link.epoch => {
                        if let Some((entity, _, mut current, mut remote, _, moved)) = players.iter_mut().find(|(_, player, ..)| player.id == id) {
                            *current = input;
                            // Reports from before the guest heard about a teleport would undo it.
                            let current_warp = match moved {
                                Some(mut moved) => {
                                    moved.acked = warp;
                                    !moved.pending()
                                }
                                None => true,
                            };
                            if pos.is_finite() && current_warp {
                                remote.push(now, pos, input.yaw);
                            }
                            if view.is_finite() {
                                commands.entity(entity).insert(crate::lagcomp::ViewTime(view));
                            }
                        }
                    }
                    C2S::Ping { sent, rtt } => {
                        link.host.send_latest(peer, &S2C::Pong { sent });
                        if let Some((_, mut player, ..)) = players.iter_mut().find(|(_, player, ..)| player.id == id) {
                            player.ping = rtt;
                        }
                    }
                    C2S::Command { epoch, command: PlayerCommand::Lobby(LobbyAction::Observe) } if epoch == link.epoch => {
                        if may_switch && !switched.contains(&peer)
                            && let Some((entity, player, ..)) = players.iter().find(|(_, player, ..)| player.id == id)
                        {
                            let seat = Seat { id, name: player.name.clone(), team: player.team };
                            commands.entity(entity).despawn();
                            link.peers.remove(&peer);
                            link.observers.insert(peer, seat.clone());
                            link.host.send(peer, &S2C::LobbySeat { seat, role: JoinRole::Spectator, epoch: link.epoch });
                            switched.push(peer);
                        }
                    }
                    C2S::Command { epoch, command } if epoch == link.epoch => {
                        orders.write(CommandEvent { player: id, command });
                    }
                    C2S::CameraUpload { epoch, number, clip } if epoch == link.epoch => {
                        camera_uploads.write(pov::CaptureSubmission { killer: id, number, clip });
                    }
                    _ => {}
                }
            }
            HostEvent::Disconnected(peer) => {
                let token = link.tokens.remove(&peer).unwrap_or(0);
                link.observer_targets.remove(&peer);
                if let Some(seat) = link.observers.remove(&peer) {
                    fx.write(FxEvent::notice(format!("{} LEFT", seat.name)));
                    continue;
                }
                let Some(id) = link.peers.remove(&peer) else {
                    continue;
                };
                if let Some((entity, player, mut input, _, arsenal, _)) = players.iter_mut().find(|(_, player, ..)| player.id == id) {
                    if token != 0 && link.grace > 0.0 {
                        // Their robot stands still and waits a little for them to come back.
                        fx.write(FxEvent::notice(format!("{} LOST CONNECTION", player.name)));
                        *input = PlayerInput { yaw: input.yaw, pitch: input.pitch, stance: input.stance, weapon: input.weapon, ..default() };
                        link.orphans.push(Orphan { token, id, left_at: now });
                    } else {
                        fx.write(FxEvent::notice(format!("{} LEFT", player.name)));
                        if token != 0 {
                            link.departed.push(Departed::from_player(token, &player, arsenal, now));
                        }
                        commands.entity(entity).despawn();
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn camera_clips(
    time: Res<Time>,
    mut link: ResMut<NetLink>,
    local: Query<&Player, With<LocalPlayer>>,
    observer: Option<Res<crate::session::LocalObserver>>,
    capture_host: Option<Res<pov::HostCapture>>,
    bots: Query<&Player, With<crate::bots::Bot>>,
    mut kills: EventReader<FxEvent>,
    mut relay: ResMut<pov::Relay>,
    mut requests: EventWriter<pov::CaptureRequest>,
    mut uploads: EventReader<pov::CaptureSubmission>,
    mut playback: ResMut<pov::ReceivedCamera>,
) {
    let me = local.single().ok().map(|player| player.id);
    if let NetLink::Client(client) = &mut *link {
        kills.clear();
        for upload in uploads.read().filter(|upload| Some(upload.killer) == me) {
            client.client.send_bulk(&C2S::CameraUpload { epoch: client.epoch, number: upload.number, clip: upload.clip.clone() });
        }
        return;
    }
    let host = match &mut *link { NetLink::Host(host) => Some(host), _ => None };
    let peer_for = |host: &HostLink, player| host.peers.iter().find_map(|(peer, id)| (*id == player).then_some(*peer));
    let mut host = host;
    let now = time.elapsed_secs();
    for event in kills.read() {
        let FxEvent::Killed { victim, by: killer, .. } = *event else { continue };
        if victim == killer || Some(victim) != me && host.as_deref().and_then(|host| peer_for(host, victim)).is_none() {
            continue;
        }
        let peer = host.as_deref().and_then(|host| peer_for(host, killer));
        let rendered_host = me.is_some() || observer.is_some() || capture_host.is_some();
        let recorded_locally = Some(killer) == me || (rendered_host && bots.iter().any(|bot| bot.id == killer));
        if peer.is_none() && !recorded_locally {
            continue;
        }
        let Some(request) = relay.request(killer, victim, now, recorded_locally && Some(victim) == me) else { continue };
        if let (Some(host), Some(peer)) = (host.as_deref_mut(), peer) {
            host.host.send(peer, &S2C::CameraRequest { epoch: host.epoch, request });
        } else {
            requests.write(request);
        }
    }
    for upload in uploads.read() {
        let Some(death) = relay.receive(upload.clone(), now) else { continue };
        if Some(death.victim) == me {
            playback.0 = Some(death);
        } else if let Some(host) = host.as_deref_mut()
            && let Some(peer) = peer_for(host, death.victim)
        {
            host.host.send_bulk(peer, &S2C::CameraPlayback { epoch: host.epoch, death });
        }
    }
}

/// Host: broadcast snapshots, private state and effects.
#[allow(clippy::too_many_arguments)]
pub fn host_send(
    time: Res<Time>,
    mut link: ResMut<NetLink>,
    rules: Res<Rules>,
    state: Res<MatchState>,
    players: Query<(&NetId, &Player, &Transform, &Health, &Arsenal, &PlayerInput, &crate::player::Mover, Option<&Warp>)>,
    enemies: Query<(&NetId, &Enemy, &Transform, &Health)>,
    (shots, mines, drones, pickups): (Query<(&NetId, &Projectile, &Transform)>, Query<(&NetId, &crate::combat::Mine, &Transform)>, Query<(&NetId, &crate::killstreak::Aircraft, &Transform)>, Query<(&NetId, &crate::loot::Pickup, &Transform)>),
    structures: Query<(&NetId, &Structure, &Transform, &Health)>,
    ores: Query<(&NetId, &OreNode, &Transform)>,
    changed: Query<(), Or<(Added<Structure>, Added<OreNode>)>>,
    mut removed: RemovedComponents<Structure>,
    mut fx: EventReader<FxEvent>,
) {
    let NetLink::Host(link) = &mut *link else {
        fx.clear();
        return;
    };
    let statics_changed = !changed.is_empty() || removed.read().count() > 0;
    if link.peers.is_empty() && link.observers.is_empty() {
        fx.clear();
        return;
    }
    // Settings changed in the lobby reach every guest before anything that follows them.
    if rules.is_changed() {
        link.host.broadcast(&S2C::Rules { epoch: link.epoch, rules: rules.clone() });
    }
    let mut effects = Vec::new();
    let mut team_effects = [Vec::new(), Vec::new()];
    for event in fx.read() {
        if let FxEvent::TeamSignal { team, .. } = event {
            team_effects[usize::from((*team).min(1))].push(event.clone());
        } else {
            effects.push(event.clone());
        }
    }
    if !effects.is_empty() {
        link.host.broadcast(&S2C::Fx { epoch: link.epoch, effects });
    }
    if team_effects.iter().any(|effects| !effects.is_empty()) {
        for (&peer, &id) in &link.peers {
            if let Some(entry) = state.roster.iter().find(|entry| entry.id == id) {
                let effects = &team_effects[usize::from(entry.team.min(1))];
                if !effects.is_empty() {
                    link.host.send(peer, &S2C::Fx { epoch: link.epoch, effects: effects.clone() });
                }
            }
        }
    }

    let dt = time.delta_secs();
    link.send_timer -= dt;
    link.full_timer -= dt;
    if statics_changed {
        link.full_timer = 0.0;
    }
    if link.send_timer > 0.0 {
        return;
    }
    // Big battles halve the rate; interpolation on the client hides it.
    link.send_timer = if enemies.iter().len() > 400 { 0.1 } else { 0.05 };
    let full = link.full_timer <= 0.0;
    if full {
        link.full_timer = FULL_SNAPSHOT_EVERY;
    }

    let q = Quant::new(&rules);
    let mut entities = Vec::with_capacity(players.iter().len() + enemies.iter().len() + shots.iter().len());
    for (id, player, transform, health, arsenal, input, ..) in &players {
        let pitch = pack_pitch(input.pitch);
        entities.push(EntState {
            id: id.0,
            kind: kind::PLAYER,
            sub: player.id,
            pos: q.pack(transform.translation),
            yaw: pack_yaw(transform.rotation),
            pitch,
            hp: fraction(health),
            aux: (arsenal.current & 0x3f) | (player.team << 6),
            flags: player.flags,
            // Low four bits: limbs lost; high four: the cover facing (others see your back to the wall).
            limbs: player.lost | (input.cover & 0x0F) << 4,
            extra: (input.zoom_step.min(127) << 1) | u8::from(input.light),
        });
    }
    for (id, enemy, transform, health) in &enemies {
        entities.push(EntState {
            id: id.0,
            kind: kind::ENEMY,
            sub: enemy.kind as u8,
            pos: q.pack(transform.translation),
            yaw: pack_yaw(transform.rotation),
            pitch: 0,
            hp: fraction(health),
            aux: enemy.attacks,
            flags: 0,
            limbs: 0,
            extra: enemy.melee_progress,
        });
    }
    for (id, shot, transform) in &shots {
        // aux = owner + 1, so clients can hide copies of projectiles they already predicted.
        entities.push(EntState {
            id: id.0,
            kind: kind::PROJECTILE,
            sub: shot.look as u8,
            pos: q.pack(transform.translation),
            yaw: pack_yaw(transform.rotation),
            pitch: 0,
            hp: 255,
            aux: shot.owner.map_or(0, |o| o.saturating_add(1)),
            flags: 0,
            limbs: 0,
            extra: 0,
        });
    }
    // Killstreak aircraft and sentries: their own look, and their team in `flags` (for their paint).
    for (id, craft, transform) in &drones {
        entities.push(EntState {
            id: id.0,
            kind: kind::PROJECTILE,
            sub: craft.look as u8,
            pos: q.pack(transform.translation),
            yaw: pack_yaw(transform.rotation),
            pitch: 0,
            hp: 255,
            aux: 0,
            flags: craft.team,
            limbs: 0,
            extra: 0,
        });
    }
    // Loot: sub = what it is, aux = which gun or gear, a gun's seven parts packed three bits each into hp / limbs / flags.
    for (id, pickup, transform) in &pickups {
        let (sub, aux, packed) = crate::loot::encode(&pickup.loot);
        entities.push(EntState { id: id.0, kind: kind::PICKUP, sub, pos: q.pack(transform.translation), yaw: 0, pitch: 0, hp: packed as u8, aux, flags: (packed >> 16) as u8, limbs: (packed >> 8) as u8, extra: 0 });
    }
    // Mines travel as projectiles that never move.
    for (id, _, transform) in &mines {
        entities.push(EntState { id: id.0, kind: kind::PROJECTILE, sub: ShotLook::Mine as u8, pos: q.pack(transform.translation), yaw: 0, pitch: 0, hp: 255, aux: 0, flags: 0, limbs: 0, extra: 0 });
    }
    if full {
        for (id, structure, transform, health) in &structures {
            entities.push(EntState {
                id: id.0,
                kind: kind::STRUCTURE,
                sub: structure.kind as u8,
                pos: q.pack(transform.translation),
                yaw: pack_yaw(transform.rotation),
                pitch: 0,
                hp: fraction(health),
                aux: structure.shots,
                flags: 0,
                limbs: 0,
                extra: 0,
            });
        }
        for (id, node, transform) in &ores {
            let left = ((node.amount / node.max.max(1.0)) * 255.0).ceil() as u8;
            entities.push(EntState { id: id.0, kind: kind::ORE, sub: node.ore as u8, pos: q.pack(transform.translation), yaw: 0, pitch: 0, hp: left, aux: 0, flags: 0, limbs: 0, extra: 0 });
        }
    }
    let stamp = time.elapsed_secs();
    link.host.broadcast_latest(&S2C::Snapshot(Snapshot { time: stamp, epoch: link.epoch, full, state: state.clone(), entities }));

    if state.phase != Phase::Lobby && spectators_allowed(&rules) {
        let team_only = rules.horde || rules.bomb && state.phase == Phase::Live;
        for (&peer, &id) in &link.observer_targets {
            let Some(seat) = link.observers.get(&peer) else { continue };
            let Some((_, player, _, health, arsenal, input, mover, _)) = players.iter().find(|(_, player, ..)| player.id == id && (!team_only || player.team == seat.team)) else { continue };
            let frame = ObserverGear {
                time: stamp, fighter: id, slot: arsenal.current, weapon: arsenal.state().copied(), health: *health,
                shots: arsenal.shots, reload: arsenal.reload, reload_total: arsenal.reload_total, reload_empty: arsenal.reload_empty,
                speed: mover.speed, vertical: mover.vertical, grounded: mover.grounded, climbing: mover.climbing,
                sprinting: input.held(crate::player::buttons::SPRINT),
                gear: player.gear, gear_left: player.gear_left, perk: player.perk,
            };
            link.host.send_latest(peer, &S2C::ObserverGear { epoch: link.epoch, frame });
        }
    }

    let peers: Vec<(PeerId, u8)> = link.peers.iter().map(|(peer, id)| (*peer, *id)).collect();
    for (peer, id) in peers {
        if let Some((_, player, _, health, arsenal, _, _, warp)) = players.iter().find(|(_, player, ..)| player.id == id) {
            let (warp, warp_at) = warp.map_or((0, Vec3::ZERO), |w| (w.seq, w.at));
            link.host.send_latest(
                peer,
                &S2C::You {
                    epoch: link.epoch,
                    private: Private {
                        health: *health,
                        arsenal: arsenal.clone(),
                        respawn: player.respawn,
                        team: player.team,
                        gear_left: player.gear_left,
                        gear: player.gear,
                        streak: player.streak,
                        streak_progress: player.streak_progress,
                        rewards: player.rewards,
                        streaks: player.streaks,
                        lost: player.lost,
                        limbs: player.limb_hp.map(|hp| (hp / crate::player::LIMB_HP * 255.0).clamp(0.0, 255.0) as u8),
                        perk: player.perk,
                        warp,
                        warp_at,
                    },
                },
            );
        }
    } // Out now rather than on next frame's poll.
    link.host.flush();
}

pub(crate) fn replay_send(
    mut net: ResMut<NetLink>,
    mut deliveries: EventReader<crate::replay::DeliverDeath>,
    mut inbox: ResMut<crate::replay::DeathReplay>,
    local: Query<&Player, With<LocalPlayer>>,
) {
    let local_id = local.single().ok().map(|player| player.id);
    for delivery in deliveries.read() {
        let replay = &delivery.0;
        if local_id == Some(replay.victim) {
            inbox.0 = Some(Arc::clone(replay));
        } else if let NetLink::Host(link) = &mut *net
            && let Some((&peer, _)) = link.peers.iter().find(|(_, player)| **player == replay.victim)
        {
            link.host.send(peer, &S2C::DeathReplay { epoch: link.epoch, replay: (**replay).clone() });
        }
    }
}

pub(crate) fn sync_observers(mut net: ResMut<NetLink>, local: Option<Res<LocalObserver>>, mut list: ResMut<ObserverList>) {
    if matches!(*net, NetLink::Client(_)) {
        return;
    }
    let mut names: Vec<&str> = local.iter().map(|observer| observer.0.name.as_str()).collect();
    if let NetLink::Host(host) = &*net {
        names.extend(host.observers.values().map(|seat| seat.name.as_str()));
    }
    names.sort_unstable();
    let changed = !names.iter().copied().eq(list.0.iter().map(String::as_str));
    if changed {
        list.0 = names.into_iter().map(str::to_owned).collect();
    }
    if let NetLink::Host(host) = &mut *net && (changed || host.full_timer <= 0.0) && (!host.peers.is_empty() || !host.observers.is_empty()) {
        host.host.broadcast(&S2C::Observers { epoch: host.epoch, names: list.0.clone() });
    }
}

/// Client: apply snapshots, private state and effects.
#[allow(clippy::too_many_arguments)]
pub fn client_receive(
    time: Res<Time>,
    mut clock: ResMut<ServerClock>,
    mut ping: ResMut<Ping>,
    mut net: ResMut<NetLink>,
    content: Res<Content>,
    mut rules: ResMut<Rules>,
    mut state: ResMut<MatchState>,
    mut commands: Commands,
    mut local: Query<(Entity, &mut Health, &mut Arsenal, &mut Player, &mut Transform, Option<&mut crate::player::Mover>), With<LocalPlayer>>,
    mut remotes: Query<(&mut Remote, Option<&mut Health>, Option<&mut Enemy>, Option<&mut Structure>, Option<&mut OreNode>, Option<&mut PlayerInput>, Option<&mut Player>), Without<LocalPlayer>>,
    mut fx: EventWriter<FxEvent>,
    mut next: ResMut<NextState<MatchPhase>>,
    mut pending: ResMut<PendingMatch>,
    mut replays: ResMut<crate::replay::DeathReplay>,
    (mut camera_requests, mut camera_playback): (EventWriter<pov::CaptureRequest>, ResMut<pov::ReceivedCamera>),
    (map, mut observers): (Res<Map>, ResMut<ObserverList>),
) {
    let NetLink::Client(link) = &mut *net else {
        return;
    };
    let q = Quant::new(&rules);
    let mut relaunch = None;
    let local_now = time.elapsed_secs();
    let mut events = std::mem::take(&mut link.deferred);
    events.extend(link.client.poll());
    if link.client.silent_for() > CLIENT_TIMEOUT && link.client.is_connected() {
        events.push(ClientEvent::Disconnected);
    }
    let mut events = events.into_iter();
    for event in events.by_ref() {
        match event {
            ClientEvent::Message(S2C::Pong { sent }) => {
                link.rtt = ((local_now - sent).max(0.0) * 1000.0) as u16;
                ping.0 = link.rtt;
            }
            // Left over from before a relaunch (or ahead of one we have not heard about yet).
            ClientEvent::Message(S2C::Snapshot(snapshot)) if snapshot.epoch != link.epoch => {}
            ClientEvent::Message(S2C::Relaunch { rules, team, role, epoch }) if epoch != link.epoch => {
                relaunch = Some((rules, team, role, epoch));
                break;
            }
            ClientEvent::Message(S2C::LobbySeat { epoch, seat, role }) if epoch == link.epoch && seat.id == link.player => {
                let changed = link.role != role;
                link.name = seat.name.clone();
                link.role = role;
                if role == JoinRole::Spectator {
                    if let Ok((entity, ..)) = local.single() {
                        commands.entity(entity).despawn();
                    }
                    commands.insert_resource(LocalObserver(seat));
                } else if changed {
                    commands.remove_resource::<LocalObserver>();
                    commands.spawn((player_bundle(&content, &rules, &map, seat.id, seat.name, seat.team), LocalPlayer));
                    link.warp = 0;
                }
                if changed {
                    link.latched = 0;
                    link.watched = None;
                    link.observer_gear.clear();
                    link.deferred = events.by_ref().collect();
                    break;
                }
            }
            ClientEvent::Message(S2C::Observers { epoch, names }) if epoch == link.epoch => {
                observers.set_if_neq(ObserverList(names));
            }
            ClientEvent::Message(S2C::ObserverGear { epoch, frame }) if epoch == link.epoch
                && link.role == JoinRole::Spectator && link.watched == Some(frame.fighter)
                && frame.time.is_finite() && link.observer_gear.back().is_none_or(|last| last.time < frame.time) =>
            {
                link.observer_gear.push_back(frame);
                if link.observer_gear.len() > 24 {
                    link.observer_gear.pop_front();
                }
            }
            ClientEvent::Message(S2C::Rules { epoch, rules: new }) if epoch == link.epoch => {
                // Only settings that keep the same world; anything else comes as a relaunch.
                if new.mode == rules.mode && new.recipe == rules.recipe && new != *rules {
                    *rules = new;
                }
            }
            ClientEvent::Message(S2C::Snapshot(snapshot)) => {
                clock.observe(snapshot.time, local_now);
                *state = snapshot.state.clone();
                // Our own name as the host has it (after a rename, or made unique on joining).
                if let Some(entry) = snapshot.state.roster.iter().find(|r| r.id == link.player)
                    && entry.name != link.name
                {
                    link.name = entry.name.clone();
                    if let Ok((_, _, _, mut player, ..)) = local.single_mut() {
                        player.name = entry.name.clone();
                    }
                }
                let mut seen = bevy::platform::collections::HashSet::with_capacity(snapshot.entities.len());
                for e in &snapshot.entities {
                    seen.insert(e.id);
                    if e.kind == kind::PLAYER && e.sub == link.player {
                        continue;
                    }
                    let (pos, yaw) = (q.unpack(e.pos), unpack_yaw(e.yaw));
                    if let Some((entity, _)) = link.entities.get(&e.id) {
                        let Ok((mut remote, health, enemy, structure, ore, input, player)) = remotes.get_mut(*entity) else {
                            continue;
                        };
                        remote.push(snapshot.time, pos, yaw);
                        if let Some(mut health) = health {
                            health.hp = health.max * e.hp as f32 / 255.0;
                        }
                        if let Some(mut enemy) = enemy {
                            enemy.attacks = e.aux;
                            enemy.melee_progress = e.extra;
                        }
                        if let Some(mut structure) = structure {
                            structure.shots = e.aux;
                        }
                        if let Some(mut ore) = ore {
                            ore.amount = ore.max * e.hp as f32 / 255.0;
                        }
                        // Players' pose plays back with their position (see `smooth_remote`).
                        if input.is_some() {
                            remote.push_look(snapshot.time, Look { flags: e.flags, pitch: e.pitch, aux: e.aux, limbs: e.limbs, extra: e.extra });
                        }
                        if let Some(mut player) = player {
                            player.team = e.aux >> 6;
                            if let Some(entry) = snapshot.state.roster.iter().find(|r| r.id == player.id)
                                && player.name != entry.name
                            {
                                player.name = entry.name.clone();
                            }
                        }
                        continue;
                    }
                    let mut remote = Remote::at(snapshot.time, pos, yaw);
                    if e.kind == kind::PLAYER {
                        remote.push_look(snapshot.time, Look { flags: e.flags, pitch: e.pitch, aux: e.aux, limbs: e.limbs, extra: e.extra });
                    }
                    let base = (MatchEntity, NetId(e.id), remote, Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)));
                    let hp = e.hp as f32 / 255.0;
                    let entity = match e.kind {
                        kind::PLAYER => {
                            let name = snapshot.state.roster.iter().find(|entry| entry.id == e.sub)
                                .map_or_else(|| format!("PLAYER {}", e.sub as u16 + 1), |entry| entry.name.clone());
                            let mut player = Player::new(e.sub, name, 0);
                            e.apply_player(&mut player);
                            let mut input = PlayerInput::default();
                            e.apply_player_input(&mut input);
                            commands.spawn((base, player, input, Health { hp: 100.0 * hp, max: 100.0 })).id()
                        }
                        kind::ENEMY => {
                            let Some(def) = content.enemies.get(e.sub as usize) else {
                                continue;
                            };
                            commands.spawn((base, Enemy { kind: e.sub as u16, attacks: e.aux, melee_progress: e.extra, ..default() }, Health { hp: def.hp * hp, max: def.hp })).id()
                        }
                        kind::PROJECTILE => {
                            let shot = Projectile {
                                velocity: Vec3::ZERO,
                                gravity: 0.0,
                                damage: 0.0,
                                splash: 0.0,
                                look: ShotLook::from_index(e.sub),
                                owner: e.aux.checked_sub(1),
                                // Killstreak aircraft carry their team in `flags` (for their paint).
                                team: e.flags,
                                life: 1.0,
                                effect: crate::combat::Impact::Blast,
                            };
                            commands.spawn((base, shot)).id()
                        }
                        kind::STRUCTURE => {
                            let Some(def) = content.structures.get(e.sub as usize) else {
                                continue;
                            };
                            let mut structure = Structure::new(e.sub as u16, None);
                            structure.shots = e.aux;
                            commands.spawn((base, structure, Health { hp: def.hp * hp, max: def.hp }, Solid { half: crate::structures::oriented_half(def.half, yaw) })).id()
                        }
                        kind::PICKUP => {
                            let packed = e.hp as u32 | (e.limbs as u32) << 8 | (e.flags as u32) << 16;
                            commands.spawn((base, crate::loot::Pickup { loot: crate::loot::decode(e.sub, e.aux, packed), life: None })).id()
                        }
                        _ => commands.spawn((base, OreNode { ore: Ore::from_index(e.sub), amount: hp, max: 1.0 })).id(),
                    };
                    link.entities.insert(e.id, (entity, kind::is_static(e.kind)));
                }
                link.entities.retain(|id, (entity, is_static)| {
                    let keep = seen.contains(id) || (*is_static && !snapshot.full);
                    if !keep {
                        commands.entity(*entity).try_despawn();
                    }
                    keep
                });
            }
            ClientEvent::Message(S2C::You { epoch, private }) if epoch == link.epoch => {
                if let Ok((_, mut health, mut arsenal, mut player, mut transform, mover)) = local.single_mut() {
                    *health = private.health;
                    *arsenal = private.arsenal;
                    player.respawn = private.respawn;
                    player.team = private.team;
                    player.gear_left = private.gear_left;
                    player.gear = private.gear;
                    player.streak = private.streak;
                    player.streak_progress = private.streak_progress;
                    player.rewards = private.rewards;
                    player.streaks = private.streaks;
                    player.lost = private.lost;
                    player.limb_hp = private.limbs.map(|v| v as f32 / 255.0 * crate::player::LIMB_HP);
                    player.perk = private.perk;
                    // The host moved us (a respawn, a new round): jump there, and say so in our input.
                    if private.warp != link.warp {
                        link.warp = private.warp;
                        transform.translation = private.warp_at;
                        if let Some(mut mover) = mover {
                            mover.vertical = 0.0;
                            mover.vault = None;
                            mover.climbing = false;
                            mover.last = private.warp_at;
                        }
                    }
                }
            }
            ClientEvent::Message(S2C::Fx { epoch, effects }) if epoch == link.epoch => {
                fx.write_batch(effects);
            }
            ClientEvent::Message(S2C::DeathReplay { epoch, replay })
                if epoch == link.epoch && replay.victim == link.player && replay.clip.version() == crate::replay::FORMAT_VERSION =>
            {
                replays.0 = Some(Arc::new(replay));
            }
            ClientEvent::Message(S2C::CameraRequest { epoch, request }) if epoch == link.epoch && request.killer == link.player => {
                camera_requests.write(request);
            }
            ClientEvent::Message(S2C::CameraPlayback { epoch, death }) if epoch == link.epoch && death.victim == link.player && death.clip.valid() => {
                camera_playback.0 = Some(death);
            }
            ClientEvent::Message(_) => {}
            ClientEvent::Disconnected => {
                commands.insert_resource(LostHost { address: link.address.clone(), code: link.code.clone(), name: link.name.clone(), token: link.token, role: link.role });
                let why = if link.client.silent_for() > CLIENT_TIMEOUT { "THE HOST STOPPED RESPONDING" } else { "THE HOST CLOSED THE MATCH" };
                commands.insert_resource(JoinStatus::Failed(why.into()));
                crate::session::end_match(&mut next);
                break;
            }
        }
    }
    // The host is reloading the lobby: take the connection over to the new match.
    if let Some((rules, team, role, epoch)) = relaunch
        && let NetLink::Client(mut link) = std::mem::take(&mut *net)
    {
        link.entities.clear();
        link.epoch = epoch;
        link.role = role;
        link.watched = None;
        link.observer_gear.clear();
        link.latched = 0;
        // The new match numbers its moves from the start again.
        link.warp = 0;
        link.deferred = events.collect();
        let (name, player) = (link.name.clone(), link.player);
        pending.0 = Some(MatchSetup {
            rules,
            role: NetRole::Client,
            link: NetLink::Client(link),
            player_name: name,
            local_player: Some(player),
            local_team: team,
            carry: Some(Carry { observing: role == JoinRole::Spectator, ..default() }),
        });
        crate::session::end_match(&mut next);
    }
}

/// Client: send input at a fixed rate, and commands immediately.
pub fn client_send(time: Res<Time>, clock: Res<ServerClock>, mut link: ResMut<NetLink>, local: Query<(&PlayerInput, &Transform), With<LocalPlayer>>, mut orders: EventReader<CommandEvent>) {
    let NetLink::Client(link) = &mut *link else {
        return;
    };
    for order in orders.read() {
        link.client.send(&C2S::Command { epoch: link.epoch, command: order.command.clone() });
    }
    let now = time.elapsed_secs();
    link.ping_timer -= time.delta_secs();
    if link.ping_timer <= 0.0 {
        link.ping_timer = PING_EVERY;
        link.client.send_latest(&C2S::Ping { sent: now, rtt: link.rtt });
    }
    if let Ok((input, transform)) = local.single() {
        link.latched |= input.buttons;
        link.send_timer -= time.delta_secs();
        if link.send_timer <= 0.0 {
            link.send_timer = INPUT_RATE;
            // Anything pressed since the last send counts, so a quick tap still fires.
            let sent = PlayerInput { buttons: input.buttons | link.latched, ..*input };
            link.latched = 0;
            link.client.send(&C2S::Input { epoch: link.epoch, input: sent, pos: transform.translation, view: clock.view(now), warp: link.warp });
        }
    }
    link.client.flush();
}

/// Keep the observed inventory on the same delayed timeline as the robot's pose.
pub(crate) fn apply_observer_gear(
    time: Res<Time>, clock: Res<ServerClock>, net: Res<NetLink>, mut commands: Commands,
    mut previous: Local<Option<Entity>>,
    mut fighters: Query<(Entity, &mut Player, &mut Health, &mut PlayerInput, Option<&mut Arsenal>, Option<&mut crate::player::Mover>), (With<Remote>, Without<LocalPlayer>)>,
) {
    let frame = match &*net {
        NetLink::Client(link) if link.role == JoinRole::Spectator => {
            let at = clock.view(time.elapsed_secs());
            link.observer_gear.iter().rev().find(|frame| frame.time <= at && frame.time > at - 0.5)
        }
        _ => None,
    };
    let active = frame.and_then(|frame| fighters.iter().find(|(_, player, ..)| player.id == frame.fighter).map(|(entity, ..)| entity));
    if *previous != active {
        if let Some(old) = *previous && let Ok((_, _, mut health, ..)) = fighters.get_mut(old) {
            health.hp = health.fraction() * 100.0;
            health.max = 100.0;
            commands.entity(old).remove::<(Arsenal, crate::player::Mover)>();
        }
        *previous = active;
    }
    let (Some(frame), Some(entity)) = (frame, active) else { return };
    let Ok((_, mut player, mut health, mut input, arsenal, mover)) = fighters.get_mut(entity) else { return };
    let update_arsenal = |arsenal: &mut Arsenal| {
        if let Some(state) = frame.weapon {
            let index = usize::from(frame.slot);
            if arsenal.weapons.len() <= index {
                arsenal.weapons.resize(index + 1, default());
            }
            arsenal.weapons[index] = state;
        }
        arsenal.current = frame.slot;
        arsenal.shots = frame.shots;
        arsenal.reload = frame.reload;
        arsenal.reload_total = frame.reload_total;
        arsenal.reload_empty = frame.reload_empty;
    };
    if let Some(mut arsenal) = arsenal {
        update_arsenal(&mut arsenal);
    } else {
        let mut arsenal = Arsenal::default();
        update_arsenal(&mut arsenal);
        commands.entity(entity).insert(arsenal);
    }
    let motion = crate::player::Mover {
        speed: frame.speed, vertical: frame.vertical, grounded: frame.grounded, climbing: frame.climbing, ..default()
    };
    if let Some(mut mover) = mover {
        *mover = motion;
    } else {
        commands.entity(entity).insert(motion);
    }
    input.weapon = frame.slot;
    if frame.sprinting {
        input.buttons |= crate::player::buttons::SPRINT;
    }
    *health = frame.health;
    player.gear = frame.gear;
    player.gear_left = frame.gear_left;
    player.perk = frame.perk;
}

/// Plays networked entities back from their sample buffers, a little in the past.
/// On clients, other players' stance, aim and flags play back on the same clock, so the
/// body you see (and shoot at) is the one the host had at that moment - which is exactly
/// what lag compensation rewinds to (see [`crate::lagcomp`]).
pub fn smooth_remote(time: Res<Time>, role: Res<NetRole>, clock: Res<ServerClock>, mut remotes: Query<(&mut Transform, &mut Remote, Option<&mut PlayerInput>, Option<&mut Player>)>) {
    let now = time.elapsed_secs();
    let client = *role == NetRole::Client;
    let playback = if client { clock.view(now) } else { now - HOST_INTERPOLATION };
    for (mut transform, mut remote, input, player) in &mut remotes {
        if let Some((pos, yaw)) = remote.sample(playback) {
            transform.translation = pos;
            transform.rotation = Quat::from_rotation_y(yaw);
            remote.placed = Some(pos);
        }
        if !client {
            continue;
        }
        let (Some(mut input), Some(mut player), Some(look)) = (input, player, remote.look_at(playback)) else { continue };
        input.yaw = transform.rotation.to_euler(EulerRot::YXZ).0;
        input.weapon = look.aux & 0x3f;
        input.pitch = unpack_pitch(look.pitch);
        input.stance = look.flags & crate::player::flags::STANCE;
        input.lean = crate::player::flags::lean(look.flags);
        input.cover = look.limbs >> 4;
        input.light = look.extra & 1 != 0;
        input.zoom_step = look.extra >> 1;
        input.buttons = if look.flags & crate::player::flags::AIMING != 0 { crate::player::buttons::AIM } else { 0 };
        if player.flags != look.flags {
            player.flags = look.flags;
        }
        player.lost = look.limbs & 0x0F;
    }
}

/// Host: notices the simulation moving a remote player (a respawn, a round reset, a team
/// swap) and turns it into a [`Warp`] the guest has to acknowledge. Until it does, playback
/// holds them where the authority put them.
pub fn detect_warps(time: Res<Time>, mut players: Query<(&Transform, &mut Remote, &mut Warp, &Player, &Health)>) {
    let now = time.elapsed_secs();
    for (transform, mut remote, mut warp, player, health) in &mut players {
        let at = transform.translation;
        let moved = remote.placed.is_some_and(|placed| placed.distance(at) > 0.3);
        // A respawn on the very spot (or a fresh life anywhere) is a move all the same.
        let reborn = health.alive() && player.life == 0.0 && warp.at.distance(at) > 0.01;
        if !moved && !reborn {
            continue;
        }
        warp.seq = warp.seq.wrapping_add(1).max(1);
        warp.at = at;
        let yaw = transform.rotation.to_euler(EulerRot::YXZ).0;
        remote.reset(now, at, yaw);
    }
}

impl Departed {
    fn from_player(token: u64, player: &Player, arsenal: &Arsenal, now: f32) -> Self {
        Self {
            token,
            id: player.id,
            team: player.team,
            kills: player.kills,
            deaths: player.deaths,
            perk: player.perk,
            gear: player.gear,
            loadout: player.loadout,
            arsenal: arsenal.clone(),
            left_at: now,
        }
    }

    /// Puts the remembered score, class and weapons onto a fresh player.
    fn restore(&self, entity: &mut EntityWorldMut, gear_count: u8) {
        if let Some(mut player) = entity.get_mut::<Player>() {
            player.kills = self.kills;
            player.deaths = self.deaths;
            player.perk = self.perk;
            player.gear = self.gear;
            player.gear_left = gear_count;
            player.loadout = self.loadout;
        }
        let current = self.arsenal.current;
        if let Some(mut arsenal) = entity.get_mut::<Arsenal>() {
            *arsenal = Arsenal { cooldown: 0.0, reload: 0.0, burst: 0, trigger: false, ..self.arsenal.clone() };
        }
        if let Some(mut input) = entity.get_mut::<PlayerInput>() {
            input.weapon = current;
        }
    }
}

/// Dedicated servers: prints the join code, and the public address once STUN answers.
pub fn print_join_code(link: Res<NetLink>, mut said: Local<(bool, bool)>) {
    let NetLink::Host(host) = &*link else { return };
    if !said.0 {
        said.0 = true;
        match host.join_code() {
            Some(code) => println!("JOIN CODE: {}   (friends type this on the Join screen)", rendezvous::pretty_code(&code)),
            None => println!("no join code (local only)"),
        }
    }
    if !said.1
        && let Some(public) = host.public_addr()
    {
        said.1 = true;
        println!("internet address: {public}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_state_is_compact() {
        let state = EntState { id: 1, kind: 1, sub: 2, pos: [1, 2, 3], yaw: 4, pitch: -3, hp: 5, aux: 6, flags: 7, limbs: 9, extra: 1 };
        assert_eq!(bincode::serialize(&state).unwrap().len(), 19);
    }

    #[test]
    fn looks_play_back_on_the_position_clock() {
        let mut remote = Remote::at(0.0, Vec3::ZERO, 0.0);
        remote.push_look(0.0, Look { flags: 1, ..default() });
        remote.push_look(0.1, Look { flags: 2, ..default() });
        assert_eq!(remote.look_at(0.05).unwrap().flags, 1);
        assert_eq!(remote.look_at(0.1).unwrap().flags, 2);
        assert_eq!(remote.look_at(-1.0).unwrap().flags, 1);
        remote.reset(1.0, Vec3::X * 40.0, 0.0);
        assert_eq!(remote.sample(0.5).unwrap().0, Vec3::X * 40.0);
        assert_eq!(remote.placed, Some(Vec3::X * 40.0));
    }

    #[test]
    fn warps_wait_for_the_guest() {
        let mut warp = Warp::new(Vec3::ZERO);
        assert!(warp.pending());
        warp.acked = 1;
        assert!(!warp.pending());
        warp.seq = 2;
        assert!(warp.pending());
    }

    #[test]
    fn remote_playback_interpolates_and_snaps_on_teleport() {
        let mut remote = Remote::at(0.0, Vec3::ZERO, 0.0);
        remote.push(0.1, Vec3::new(1.0, 0.0, 0.0), 6.2);
        let (pos, yaw) = remote.sample(0.05).unwrap();
        assert!((pos.x - 0.5).abs() < 1e-4);
        // The short way round from 0 to 6.2 rad is backwards through zero.
        assert!(yaw < 0.0 && yaw > -0.1);
        remote.push(0.2, Vec3::new(50.0, 0.0, 0.0), 0.0);
        assert_eq!(remote.sample(0.15).unwrap().0.x, 50.0);
        assert_eq!(remote.sample(9.0).unwrap().0.x, 50.0);
    }

    #[test]
    fn server_clock_prefers_fast_arrivals() {
        let mut clock = ServerClock::default();
        clock.observe(10.0, 1.0);
        assert_eq!(clock.offset, 9.0);
        // A late packet barely moves the estimate; an early one wins outright.
        clock.observe(10.5, 1.8);
        assert!(clock.offset < 9.0 && clock.offset > 8.98);
        clock.observe(11.0, 1.9);
        assert!((clock.offset - 9.1).abs() < 1e-4);
    }

    #[test]
    fn quantisation_round_trips() {
        let q = Quant { xz: 160.0 / 32_000.0 };
        let p = Vec3::new(-151.37, 3.21, 88.04);
        assert!(q.unpack(q.pack(p)).distance(p) < 0.02);
        for pitch in [-1.4, 0.0, 0.7] {
            assert!((unpack_pitch(pack_pitch(pitch)) - pitch).abs() < 0.02);
        }
        for yaw in [0.0, 1.0, 3.0, 6.0] {
            let back = unpack_yaw(pack_yaw(Quat::from_rotation_y(yaw)));
            assert!((back - yaw).abs() < TAU / 200.0, "{yaw} -> {back}");
        }
    }
}
