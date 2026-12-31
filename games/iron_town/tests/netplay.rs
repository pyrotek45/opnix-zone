//! A real host and a real guest in one process, talking over loopback through a
//! proxy that delays every packet (so about 120 ms of round trip), on real time.
//!
//! * A guest who dies comes back at their base, on the host and on their own screen,
//!   not where they fell.
//! * A guest shooting at a moving player where its own screen shows them hits on the
//!   host (lag compensation rewinds to what the guest saw).

use bevy::{prelude::*, state::app::StatesPlugin};
use iron_town::{IronTownPlugin, battlefield_rules, deathmatch_rules, horde_rules, hunt_rules};
use oz_sim::{net, prelude::*};
use std::{
    collections::VecDeque,
    net::{SocketAddr, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// The guest's reconnect token (an install's identity, see `oz_client::settings`).
const TOKEN: u64 = 0x5eed_cafe;

/// Each way, so the round trip is twice this.
const ONE_WAY: Duration = Duration::from_millis(60);

/// A UDP relay between one guest and the host that holds every datagram for a while.
struct Lag {
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Lag {
    fn new(host: SocketAddr, delay: Duration) -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let addr = socket.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut guest: Option<SocketAddr> = None;
            let mut queue: VecDeque<(Instant, SocketAddr, Vec<u8>)> = VecDeque::new();
            let mut buffer = [0u8; 2048];
            while !quit.load(Ordering::Relaxed) {
                while let Ok((n, from)) = socket.recv_from(&mut buffer) {
                    let to = if from == host {
                        match guest {
                            Some(guest) => guest,
                            None => continue,
                        }
                    } else {
                        guest = Some(from);
                        host
                    };
                    queue.push_back((Instant::now() + delay, to, buffer[..n].to_vec()));
                }
                let now = Instant::now();
                while queue.front().is_some_and(|(due, ..)| *due <= now) {
                    let (_, to, data) = queue.pop_front().unwrap();
                    let _ = socket.send_to(&data, to);
                }
                std::thread::sleep(Duration::from_micros(500));
            }
        });
        Self { addr, stop, thread: Some(thread) }
    }
}

impl Drop for Lag {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Real time: what the network delays has to line up with what the game clocks say.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app
}

struct Game {
    host: App,
    guest: App,
    _lag: Lag,
}

impl Game {
    /// A host and a guest on opposite teams, no bots, the match live.
    fn new(seed: u64, respawn: f32) -> Self {
        let mut rules = deathmatch_rules(seed);
        rules.team_size = 1;
        rules.no_bots = true;
        rules.respawn_seconds = respawn;
        rules.score_limit = 200;
        Self::with(rules)
    }

    fn with(rules: Rules) -> Self {
        Self::named(rules, "HOST", "GUEST")
    }

    fn named(rules: Rules, host_name: &str, guest_name: &str) -> Self {
        let mut host = app();
        host.world_mut().resource_mut::<PendingMatch>().0 = Some(net::host_setup(rules, host_name, "127.0.0.1:0", false).unwrap());
        for _ in 0..4 {
            host.update();
        }
        let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
        let lag = Lag::new(link.host.local_addr().unwrap(), ONE_WAY);
        let mut game = Self { host, guest: app(), _lag: lag };
        game.connect_as(TOKEN, guest_name);
        // Co-op runs start straight away; versus goes through the lobby.
        if !game.host.world().resource::<Rules>().pvp {
            game.run(0.5);
            return game;
        }
        game.host.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Lobby(LobbyAction::Start) });
        let started = Instant::now();
        while game.host.world().resource::<MatchState>().phase != Phase::Live {
            game.frame();
            assert!(started.elapsed() < Duration::from_secs(30), "the match never started");
        }
        game.run(1.0);
        game
    }

    /// A fresh guest game joins (through the lag) with `token` and waits until it is in.
    fn connect(&mut self, token: u64) {
        self.connect_as(token, "GUEST");
    }

    fn connect_as(&mut self, token: u64, name: &str) {
        self.guest = app();
        let world = self.guest.world_mut();
        net::join_as(&mut world.commands(), &self._lag.addr.to_string(), name, token);
        world.flush();
        let started = Instant::now();
        loop {
            self.frame();
            if let Some((_, id, _)) = self.guest_me()
                && self.players(true).iter().any(|p| p.1 == id)
                && self.players(false).len() == self.players(true).len()
            {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "the guest never joined");
        }
    }

    /// The guest's game dies without a word (a crash, a cable pulled).
    fn crash_guest(&mut self) {
        self.guest = app();
    }

    fn frame(&mut self) {
        self.host.update();
        self.guest.update();
        std::thread::sleep(Duration::from_millis(4));
    }

    fn run(&mut self, seconds: f32) {
        let until = Instant::now() + Duration::from_secs_f32(seconds);
        while Instant::now() < until {
            self.frame();
        }
    }

    /// (entity, id, team, feet, alive) for every player on the host or the guest.
    fn players(&mut self, on_host: bool) -> Vec<(Entity, u8, u8, Vec3, bool)> {
        let app = if on_host { &mut self.host } else { &mut self.guest };
        app.world_mut().query::<(Entity, &Player, &Transform, &Health)>().iter(app.world()).map(|(e, p, t, h)| (e, p.id, p.team, t.translation, h.alive())).collect()
    }

    /// The guest's own player, on the guest.
    fn guest_me(&mut self) -> Option<(Entity, u8, u8)> {
        let world = self.guest.world_mut();
        world.query_filtered::<(Entity, &Player), With<LocalPlayer>>().single(world).ok().map(|(e, p)| (e, p.id, p.team))
    }

    /// The host puts the guest somewhere, as it does for a respawn, and the guest goes there.
    /// (A guest who puts itself there is taken for a cheat, and rightly.)
    fn put_guest(&mut self, at: Vec3) {
        let (me, id, _) = self.guest_me().unwrap();
        let on_host = self.host_entity(id);
        let now = self.host.world().resource::<Time>().elapsed_secs();
        let world = self.host.world_mut();
        world.get_mut::<net::Remote>(on_host).unwrap().reset(now, at, 0.0);
        let mut warp = world.get_mut::<net::Warp>(on_host).unwrap();
        warp.seq = warp.seq.wrapping_add(1).max(1);
        warp.at = at;
        let started = Instant::now();
        while self.guest.world().get::<Transform>(me).unwrap().translation.distance(at) > 1.0 || self.host.world().get::<net::Warp>(on_host).unwrap().pending() {
            self.frame();
            assert!(started.elapsed() < Duration::from_secs(5), "the guest never came to {at}");
        }
    }

    fn host_entity(&mut self, id: u8) -> Entity {
        self.players(true).iter().find(|p| p.1 == id).map(|p| p.0).unwrap()
    }
}

/// An open spot near `around` with nothing overhead and level ground.
fn open_spot(map: &GameMap, statics: &oz_core::collide::StaticWorld, around: Vec2, clear: impl Fn(Vec3) -> bool) -> Option<Vec3> {
    (0..30).flat_map(|r| (0..16).map(move |k| (r, k))).find_map(|(r, k)| {
        let p = around + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * r as f32 * 1.5;
        let at = map.ground(p.x, p.y);
        (map.in_bounds(p.x, p.y) && !statics.blocked(at.x, at.z, at.y + 0.05, 1.8, 0.5) && statics.raycast(at + Vec3::Y * 30.0, Vec3::NEG_Y, 28.0).is_none() && clear(at)).then_some(at)
    })
}

/// Puts player `id` out at a spot `k` far from its base, kills it there, and checks that
/// it comes back at the authority's spawn on both machines, then stays there.
/// Hunt still uses the squad's base. Team deathmatch can choose any safe spawn.
fn die_and_respawn(game: &mut Game, id: u8, k: usize) {
    let guest_id = game.guest_me().unwrap().1;
    let map = game.host.world().resource::<Map>().clone();
    let statics = game.host.world().resource::<Statics>().clone();
    let on_host = game.host_entity(id);
    let team = game.host.world().get::<Player>(on_host).unwrap().team;
    let spawns: Vec<Vec3> = map.team_spawns[team as usize].iter().map(|p| map.ground(p.x, p.y)).collect();
    let at_base = |at: Vec3| spawns.iter().any(|s| s.xz().distance(at.xz()) < 2.0);
    let on_guest = |game: &mut Game| game.players(false).iter().find(|p| p.1 == id).map(|p| p.0).unwrap();

    // Out into the open (a different spot each time), far from the base. Whoever owns the
    // body moves it: the guest its own, the host everyone else.
    let middle = (player_base(&map, 0) + player_base(&map, 1)) * 0.5 + Vec2::new(k as f32 * 7.0, 0.0);
    let fell = open_spot(&map, &statics, middle, |at| spawns.iter().all(|s| s.distance(at) > 25.0)).expect("an open spot mid-map");
    if id == guest_id {
        game.put_guest(fell);
    }
    let started = Instant::now();
    loop {
        if id != guest_id {
            game.host.world_mut().get_mut::<Transform>(on_host).unwrap().translation = fell;
        }
        game.frame();
        let seen = on_guest(game);
        let seen = game.guest.world().get::<Transform>(seen).unwrap().translation;
        if game.host.world().get::<Transform>(on_host).unwrap().translation.distance(fell) < 1.0 && seen.distance(fell) < 1.0 {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(5), "player {id} never got out to {fell}");
    }

    // Shot dead there.
    game.host.world_mut().get_mut::<Health>(on_host).unwrap().hp = 0.0;
    let started = Instant::now();
    while !game.host.world().get::<Health>(on_host).unwrap().alive() {
        game.frame();
        assert!(started.elapsed() < Duration::from_secs(8), "player {id} never respawned");
    }
    let spawn = game.host.world().get::<Transform>(on_host).unwrap().translation;
    let hunt = game.host.world().resource::<Rules>().hunt;
    assert!(spawn.distance(fell) > 12.0, "player {id} respawned near where they fell");
    if hunt {
        assert!(at_base(spawn), "the hunt squad must respawn at its base");
    }
    let near_spawn = |at: Vec3| spawn.xz().distance(at.xz()) < 1.4;
    // Within a couple of round trips the guest has them at the authority's spawn.
    let back = Instant::now();
    loop {
        game.frame();
        let seen = on_guest(game);
        let seen = game.guest.world().get::<Transform>(seen).unwrap().translation;
        if near_spawn(seen) {
            break;
        }
        assert!(back.elapsed() < Duration::from_millis(800), "player {id} is at {seen} on the guest's screen, expected host spawn {spawn} (fell at {fell})");
    }
    // ...and they stay there: no stale report drags them back.
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        game.frame();
        let host_view = game.host.world().get::<Transform>(on_host).unwrap().translation;
        let guest = on_guest(game);
        let guest_view = game.guest.world().get::<Transform>(guest).unwrap().translation;
        assert!(game.guest.world().get::<Health>(guest).unwrap().alive(), "alive again on the guest");
        assert!(near_spawn(host_view), "host has player {id} at {host_view}, expected host spawn {spawn} (fell at {fell})");
        assert!(near_spawn(guest_view), "the guest has player {id} at {guest_view}, expected host spawn {spawn} (fell at {fell})");
        assert!(host_view.distance(guest_view) < 0.6, "host {host_view} and guest {guest_view} disagree on player {id}");
    }
}

#[test]
fn a_guest_who_dies_respawns_where_the_host_placed_them() {
    let mut game = Game::new(11, 1.0);
    let guest = game.guest_me().unwrap().1;
    // Again and again, and the host too.
    for k in 0..3 {
        die_and_respawn(&mut game, guest, k);
    }
    for k in 0..2 {
        die_and_respawn(&mut game, 0, k);
    }
}

#[test]
fn terrorist_hunt_squad_respawns_at_base_online() {
    let mut rules = hunt_rules(13);
    rules.respawn_seconds = 1.0;
    let mut game = Game::with(rules);
    // Hostiles hold still so nobody else is shooting.
    let world = game.host.world_mut();
    let bots: Vec<Entity> = world.query_filtered::<Entity, With<Bot>>().iter(world).collect();
    for bot in bots {
        world.entity_mut(bot).remove::<Bot>();
    }
    let guest = game.guest_me().unwrap().1;
    for k in 0..2 {
        die_and_respawn(&mut game, guest, k);
    }
    die_and_respawn(&mut game, 0, 0);
}

#[test]
fn horde_a_guest_who_bled_out_comes_back_with_the_squad_next_round() {
    let mut rules = horde_rules(1);
    rules.team_size = 2;
    let mut game = Game::with(rules);
    let (me, id, _) = game.guest_me().unwrap();
    let map = game.host.world().resource::<Map>().clone();
    let statics = game.host.world().resource::<Statics>().clone();
    let home = map.spawn;
    // A few steps off into the first zone, somewhere the body fits.
    let on_host = game.host_entity(id);
    let start_y = game.host.world().get::<Transform>(on_host).unwrap().translation.y;
    let fell = (8..40)
        .flat_map(|r| (0..16).map(move |k| home + Vec2::from_angle(k as f32 * 0.39) * r as f32 * 0.25))
        .map(|p| Vec3::new(p.x, oz_sim::player::ground_under(&map, &statics, p.x, p.y, start_y + 0.5), p.y))
        .find(|at| (at.y - start_y).abs() < 0.3 && !statics.blocked(at.x, at.z, at.y + 0.05, 1.8, 0.5) && at.xz().distance(home) > 6.0)
        .expect("room to step away from the start");
    let husks = |game: &mut Game| {
        let world = game.host.world_mut();
        let husks: Vec<Entity> = world.query_filtered::<Entity, With<oz_sim::zombies::Husk>>().iter(world).collect();
        for husk in husks {
            world.write_message(oz_sim::combat::Hit::plain(husk, 1.0e7, Some(0)));
        }
    };
    game.put_guest(fell);
    let started = Instant::now();
    while game.host.world().get::<Transform>(on_host).unwrap().translation.distance(fell) > 0.5 {
        husks(&mut game);
        game.frame();
        assert!(started.elapsed() < Duration::from_secs(5), "the host never saw the guest step away");
    }
    // Bled out there: sits out the rest of the round.
    let round = game.host.world().resource::<MatchState>().horde.round;
    game.host.world_mut().get_mut::<Health>(on_host).unwrap().hp = 0.0;
    if let Some(s) = game.host.world_mut().resource_mut::<MatchState>().horde.survivor_mut(id) {
        s.out = true;
    }
    // The squad clears the round (twice if it had not begun); the next one brings them back.
    let started = Instant::now();
    while game.host.world().resource::<MatchState>().horde.round < round.max(1) + 1 || !game.host.world().get::<Health>(on_host).unwrap().alive() {
        husks(&mut game);
        game.frame();
        assert!(started.elapsed() < Duration::from_secs(60), "the next round never came (round {})", game.host.world().resource::<MatchState>().horde.round);
    }
    let back = Instant::now();
    let near_start = |at: Vec3| at.xz().distance(home) < 4.0;
    loop {
        husks(&mut game);
        game.frame();
        if near_start(game.guest.world().get::<Transform>(me).unwrap().translation) {
            break;
        }
        assert!(back.elapsed() < Duration::from_millis(800), "the guest is still at {} after coming back (fell at {fell})", game.guest.world().get::<Transform>(me).unwrap().translation);
    }
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        husks(&mut game);
        game.frame();
        let host_view = game.host.world().get::<Transform>(on_host).unwrap().translation;
        let own_view = game.guest.world().get::<Transform>(me).unwrap().translation;
        assert!(near_start(host_view) && near_start(own_view), "back at {host_view} (host) / {own_view} (guest), fell at {fell}, start {home}");
        assert!(host_view.distance(own_view) < 0.6);
    }
}

fn player_base(map: &GameMap, team: u8) -> Vec2 {
    oz_sim::player::base_centre(map, team).unwrap()
}

#[test]
fn a_guest_hits_a_moving_player_where_its_screen_shows_them() {
    let mut game = Game::new(23, 2.0);
    let (me, id, _) = game.guest_me().unwrap();
    let map = game.host.world().resource::<Map>().clone();
    let statics = game.host.world().resource::<Statics>().clone();
    let target = game.host_entity(0);
    let shooter_on_host = game.host_entity(id);

    // A lane in the open: the target runs 8 m back and forth across the guest's view, 14 m off.
    let middle = (player_base(&map, 0) + player_base(&map, 1)) * 0.5;
    let sees = |a: Vec3, b: Vec3| statics.raycast(a, (b - a).normalize(), a.distance(b)).is_none() && map.raycast(a, (b - a).normalize(), a.distance(b)) >= a.distance(b) - 0.1;
    let lane = |shooter: Vec3, k: f32| map.ground(shooter.x - 4.0 + 8.0 * k, shooter.z - 14.0);
    let shooter = open_spot(&map, &statics, middle, |s| {
        (0..=8).all(|i| {
            let p = lane(s, i as f32 / 8.0);
            (p.y - s.y).abs() < 0.4 && !statics.blocked(p.x, p.z, p.y + 0.05, 1.8, 0.5) && sees(s + Vec3::Y * EYE, p + Vec3::Y * 1.1)
        })
    })
    .expect("an open lane mid-map");
    game.put_guest(shooter);
    let place_target = |game: &mut Game, t: f32| {
        // 8 m every 1.6 s: 5 m/s, a jog.
        let k = (t / 1.6).rem_euclid(2.0);
        let k = if k > 1.0 { 2.0 - k } else { k };
        let world = game.host.world_mut();
        world.get_mut::<Transform>(target).unwrap().translation = lane(shooter, k);
        let mut player = world.get_mut::<Player>(target).unwrap();
        player.protect = 0.0;
        world.get_mut::<Health>(target).unwrap().hp = 100.0;
    };
    let started = Instant::now();
    while game.host.world().get::<Transform>(shooter_on_host).unwrap().translation.distance(shooter) > 1.0 {
        place_target(&mut game, started.elapsed().as_secs_f32());
        game.frame();
        assert!(started.elapsed() < Duration::from_secs(5), "the host never saw the guest move");
    }
    game.run(0.5);

    let shots_before = game.host.world().get::<Arsenal>(shooter_on_host).unwrap().shots;
    let (mut hits, mut lead, mut aimed) = (0, 0.0, 0);
    let mut last_tap = Instant::now();
    let clock = Instant::now();
    while clock.elapsed() < Duration::from_secs(6) {
        let t = started.elapsed().as_secs_f32();
        place_target(&mut game, t);
        // The guest aims at the target's chest where its own screen has it.
        let seen = game.players(false).iter().find(|p| p.1 == 0).map(|p| p.3).unwrap();
        let truth = game.host.world().get::<Transform>(target).unwrap().translation;
        let world = game.guest.world_mut();
        let feet = world.get::<Transform>(me).unwrap().translation;
        let mut input = world.get_mut::<PlayerInput>(me).unwrap();
        let to = seen + Vec3::Y * 1.05 - oz_sim::player::shot_origin(&statics, feet, &input);
        input.yaw = f32::atan2(-to.x, -to.z);
        input.pitch = (to.y / to.length()).asin();
        input.buttons = buttons::AIM;
        if last_tap.elapsed() > Duration::from_millis(350) {
            last_tap = Instant::now();
            input.buttons |= buttons::FIRE;
            lead += truth.distance(seen);
            aimed += 1;
        }
        game.frame();
        if game.host.world().get::<Health>(target).unwrap().hp < 100.0 {
            hits += 1;
        }
    }
    let shots = game.host.world().get::<Arsenal>(shooter_on_host).unwrap().shots.wrapping_sub(shots_before);
    let lead = lead / aimed.max(1) as f32;
    assert!(shots >= 10, "only {shots} shots reached the host");
    // The guest's screen really is behind the host (else this proves nothing)...
    assert!(lead > 0.6, "the guest saw the target only {lead:.2} m behind the host");
    // ...and its shots land anyway.
    assert!(hits as f32 >= shots as f32 * 0.7, "{hits} of {shots} shots hit (target drawn {lead:.2} m behind where the host has it)");
}

#[test]
fn a_dropped_guest_gets_their_robot_back_or_rejoins_at_their_base_with_their_score() {
    let mut game = Game::new(37, 2.0);
    let (_, id, team) = game.guest_me().unwrap();
    let map = game.host.world().resource::<Map>().clone();
    let spawns: Vec<Vec3> = map.team_spawns[team as usize].iter().map(|p| map.ground(p.x, p.y)).collect();
    let at_base = |at: Vec3| spawns.iter().any(|s| s.xz().distance(at.xz()) < 2.0);
    let robot = game.host_entity(id);
    game.host.world_mut().get_mut::<Player>(robot).unwrap().kills = 5;

    // A blip: gone for a moment, back while the robot still waits. Same robot, same everything.
    game.crash_guest();
    game.run(1.5);
    assert_eq!(game.host_entity(id), robot, "the robot waits for its guest");
    game.connect(TOKEN);
    let (me, again, again_team) = game.guest_me().unwrap();
    assert_eq!((again, again_team), (id, team));
    assert_eq!(game.host_entity(id), robot, "came back to the same robot");
    game.run(1.0);
    let host_view = game.host.world().get::<Transform>(robot).unwrap().translation;
    let own_view = game.guest.world().get::<Transform>(me).unwrap().translation;
    assert!(host_view.distance(own_view) < 0.5, "host {host_view} and guest {own_view} disagree after the blip");

    // Shot dead out in the open, then the game crashes and stays away too long.
    let statics = game.host.world().resource::<Statics>().clone();
    let middle = (player_base(&map, 0) + player_base(&map, 1)) * 0.5;
    let fell = open_spot(&map, &statics, middle, |at| spawns.iter().all(|s| s.distance(at) > 25.0)).unwrap();
    game.put_guest(fell);
    game.run(1.0);
    game.host.world_mut().get_mut::<Health>(robot).unwrap().hp = 0.0;
    game.run(0.3);
    game.crash_guest();
    if let NetLink::Host(link) = &mut *game.host.world_mut().resource_mut::<NetLink>() {
        link.grace = 1.0;
    }
    // The host has to notice the silence first (a crash says no goodbye), then wait out the grace.
    let started = Instant::now();
    while game.players(true).iter().any(|p| p.1 == id) {
        game.frame();
        assert!(started.elapsed() < Duration::from_secs(20), "the dropped guest's robot was never cleaned up");
    }
    game.run(0.5);
    assert_eq!(game.host.world().resource::<MatchState>().phase, Phase::Live, "the match carries on without them");

    game.connect(TOKEN);
    let (me, again, again_team) = game.guest_me().unwrap();
    assert_eq!((again, again_team), (id, team), "back in the same seat on the same team");
    game.run(1.5);
    let robot = game.host_entity(id);
    let world = game.host.world();
    assert_eq!(world.get::<Player>(robot).unwrap().kills, 5, "the score was kept");
    let host_view = world.get::<Transform>(robot).unwrap().translation;
    let own_view = game.guest.world().get::<Transform>(me).unwrap().translation;
    assert!(at_base(host_view) && at_base(own_view), "back at {host_view} (host) / {own_view} (guest), not at a team {team} spawn; fell at {fell}");
    assert!(host_view.distance(own_view) < 0.5);
}

#[test]
fn a_guest_with_the_hosts_name_still_joins() {
    let mut rules = deathmatch_rules(4);
    rules.team_size = 1;
    rules.no_bots = true;
    let mut game = Game::named(rules, "OPERATOR", "OPERATOR");
    let names: Vec<String> = game.host.world_mut().query::<&Player>().iter(game.host.world()).map(|p| p.name.clone()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names[0] != names[1], "the two are told apart: {names:?}");
    game.run(1.0);
}

#[test]
fn the_match_pauses_only_when_everyone_has_paused() {
    let mut game = Game::new(6, 3.0);
    let set_paused = |app: &mut App, on: bool| {
        app.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().paused = on;
    };
    let paused = |app: &App| app.world().resource::<MatchState>().paused;
    // The host alone pausing does not stop a guest's game.
    set_paused(&mut game.host, true);
    game.run(0.5);
    assert!(!paused(&game.host));
    // Both: the match pauses, and the guest hears it.
    set_paused(&mut game.guest, true);
    let started = Instant::now();
    while !(paused(&game.host) && paused(&game.guest)) {
        set_paused(&mut game.guest, true);
        game.frame();
        assert!(started.elapsed() < Duration::from_secs(5), "the match never paused");
    }
    // Either one coming back unpauses it.
    let started = Instant::now();
    while paused(&game.guest) {
        set_paused(&mut game.guest, false);
        game.frame();
        assert!(started.elapsed() < Duration::from_secs(5), "the match never unpaused");
    }
    assert!(!paused(&game.host));
}

/// What a husk looks like on the host (a torn-off arm, dazed by a flash) shows on the
/// guest too: its limbs and pose ride along in every snapshot.
#[test]
fn horde_husk_wounds_and_daze_reach_the_guest() {
    use oz_sim::{enemy::pose, player::limb, zombies::Husk};
    let mut rules = horde_rules(1);
    rules.team_size = 2;
    let mut game = Game::with(rules);
    let started = Instant::now();
    loop {
        {
            let world = game.host.world_mut();
            for (mut enemy, mut husk) in world.query::<(&mut Enemy, &mut Husk)>().iter_mut(world) {
                enemy.limbs |= limb::LEFT_ARM;
                husk.daze = 5.0;
            }
        }
        game.frame();
        let world = game.guest.world_mut();
        let looks: Vec<(u8, u8)> = world.query::<&Enemy>().iter(world).map(|e| (e.limbs, e.pose)).collect();
        if looks.len() >= 2 && looks.iter().all(|(limbs, pose)| limbs & limb::LEFT_ARM != 0 && pose & pose::DAZED != 0) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(30), "the guest's husks never showed the wounds and daze: {looks:?}");
    }
}

/// A guest climbs into a jeep, drives it, changes seats, builds and gets out: at every moment
/// their screen and the host agree on where they are, near enough, and nothing jerks about.
#[test]
fn battlefield_a_guest_drives_builds_and_gets_out() {
    use oz_sim::war::{WarOrder, WorkKind, vehicle::{Kind, VehicleBody}};
    let mut rules = battlefield_rules(3);
    rules.team_size = 1;
    rules.no_bots = true;
    let mut game = Game::with(rules);
    let (me, id, team) = game.guest_me().unwrap();
    let on_host = game.host_entity(id);
    let map = game.host.world().resource::<Map>().clone();
    let war = |game: &Game, host: bool| if host { &game.host } else { &game.guest }.world().resource::<MatchState>().war.clone();
    let place = |game: &mut Game, host: bool, vehicle: u16| {
        let world = if host { game.host.world_mut() } else { game.guest.world_mut() };
        world.query::<(&VehicleBody, &Transform)>().iter(world).find(|(b, _)| b.id == vehicle).map(|(_, t)| t.translation)
    };
    assert_eq!(war(&game, true).vehicles.len(), map.war.as_ref().unwrap().pads.len());
    assert_eq!(war(&game, false).vehicles.len(), war(&game, true).vehicles.len(), "the guest does not know the vehicles");
    // Through the link, as a guest's own orders go.
    let order = |game: &mut Game, order: WarOrder| {
        game.guest.world_mut().write_message(CommandEvent { player: id, command: PlayerCommand::War(order) });
    };
    let wait = |game: &mut Game, what: &str, done: &dyn Fn(&Game) -> bool| {
        let started = Instant::now();
        while !done(game) {
            game.frame();
            assert!(started.elapsed() < Duration::from_secs(4), "{what} never happened");
        }
    };
    let jeep = war(&game, true).vehicles.iter().find(|v| v.kind == Kind::Jeep && v.team == team).unwrap().clone();
    // Out in the open, with 75 m of level going ahead.
    let clear = game.host.world().resource::<Statics>().clone();
    let open = (0..120 * 90)
        .map(|i| map.ground(-225.0 + (i % 120) as f32 * 3.7, -180.0 + (i / 120) as f32 * 4.6))
        .find(|g| {
            (-1..=18).flat_map(|k| [-7.0, -3.5, 0.0, 3.5, 7.0].map(|x| (x, k))).map(|(x, k)| map.ground(g.x + x, g.z - k as f32 * 4.0)).all(|q| q.y > map.water + 0.3 && (q.y - g.y).abs() < 1.3 && !clear.blocked(q.x, q.z, q.y + 0.4, 2.0, 2.4))
        })
        .expect("a stretch of open ground");
    for v in &mut game.host.world_mut().resource_mut::<MatchState>().war.vehicles {
        if v.id == jeep.id {
            (v.pos, v.yaw, v.turret) = (open, 0.0, 0.0);
        }
    }
    game.run(0.5);
    let jeep = war(&game, true).vehicle(jeep.id).unwrap().clone();
    let beside = jeep.pos + Quat::from_rotation_y(jeep.yaw) * Vec3::X * 1.9;
    game.put_guest(beside);
    wait(&mut game, "walking up to the jeep", &|g| g.host.world().get::<Transform>(on_host).unwrap().translation.distance(beside) < 0.6);
    order(&mut game, WarOrder::Enter(jeep.id));
    wait(&mut game, "getting in", &|g| war(g, false).seat(id).is_some());

    // Off they go, weaving a little.
    let (mut worst, mut jerk, mut last) = (0.0f32, 0.0f32, None::<(Vec3, Instant)>);
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(4) {
        let t = started.elapsed().as_secs_f32();
        game.guest.world_mut().get_mut::<PlayerInput>(me).unwrap().movement = Vec2::new((t * 1.5).sin() * 0.3, 1.0);
        game.frame();
        let (h, g) = (place(&mut game, true, jeep.id).unwrap(), place(&mut game, false, jeep.id).unwrap());
        worst = worst.max(h.distance(g));
        if let Some((was, when)) = last {
            jerk = jerk.max((g.distance(was) - 22.0 * when.elapsed().as_secs_f32()).max(0.0));
        }
        last = Some((g, Instant::now()));
        let own = game.guest.world().get::<Transform>(me).unwrap().translation;
        assert!(own.distance(g) < 1.6, "the guest sits {} m from their jeep", own.distance(g));
    }
    let gone = place(&mut game, true, jeep.id).unwrap().distance(jeep.pos);
    eprintln!("drove {gone:.0} m, host and guest at most {worst:.1} m apart, worst jump {jerk:.2} m");
    assert!(gone > 35.0, "the guest's jeep only got {gone:.1} m on the host");
    // 120 ms of round trip at 18 m/s is two metres; anything much over is them disagreeing.
    assert!(worst < 5.5, "host and guest {worst:.1} m apart");
    assert!(jerk < 0.8, "the jeep jumps {jerk:.2} m on the guest's screen");

    // Brake, change seats, and out.
    game.guest.world_mut().get_mut::<PlayerInput>(me).unwrap().movement = Vec2::ZERO;
    game.guest.world_mut().get_mut::<PlayerInput>(me).unwrap().buttons = buttons::JUMP;
    game.run(1.5);
    let apart = place(&mut game, true, jeep.id).unwrap().distance(place(&mut game, false, jeep.id).unwrap());
    assert!(apart < 0.4, "at rest the jeep is {apart:.2} m off on the guest's screen");
    order(&mut game, WarOrder::Shift);
    wait(&mut game, "changing seats", &|g| war(g, false).seat(id).is_some_and(|(_, s)| s == 1));
    order(&mut game, WarOrder::Leave);
    wait(&mut game, "getting out", &|g| war(g, false).seat(id).is_none());
    game.guest.world_mut().get_mut::<PlayerInput>(me).unwrap().buttons = 0;
    game.run(0.7);
    let (host_view, own_view) = (game.host.world().get::<Transform>(on_host).unwrap().translation, game.guest.world().get::<Transform>(me).unwrap().translation);
    assert!(host_view.distance(own_view) < 0.5, "out at {host_view} (host) / {own_view} (guest)");
    let at = place(&mut game, true, jeep.id).unwrap();
    assert!((1.0..5.0).contains(&host_view.xz().distance(at.xz())), "got out {} m from the jeep", host_view.distance(at));

    // Sandbags, ordered by the guest, are solid on both machines.
    let boxes = game.guest.world().resource::<Statics>().boxes().len();
    game.host.world_mut().resource_mut::<MatchState>().war.earn(id, 500);
    let statics = game.host.world().resource::<Statics>().clone();
    let state = war(&game, true);
    let (spot, yaw) = (0..32)
        .map(|k| k as f32 * std::f32::consts::TAU / 32.0)
        .find_map(|yaw| {
            let p = own_view.xz() + Vec2::new(-yaw.sin(), -yaw.cos()) * 2.4;
            oz_sim::war::site(WorkKind::Sandbags, &map, &statics, &state, team, p, own_view.y, yaw).ok().map(|s| (s, yaw))
        })
        .expect("room for sandbags beside the road");
    order(&mut game, WarOrder::Build { kind: WorkKind::Sandbags, at: spot, turn: (yaw / std::f32::consts::TAU * 256.0) as u8 });
    wait(&mut game, "building", &|g| war(g, false).works.iter().any(|w| w.ready()));
    game.run(0.2);
    assert_eq!(game.guest.world().resource::<Statics>().boxes().len(), boxes + WorkKind::Sandbags.def().parts.len(), "the guest walks through the sandbags");
    // (More is earned all the time: the guest hears of it a moment later.)
    wait(&mut game, "the same funds on both machines", &|g| war(g, true).funds(id) == war(g, false).funds(id));
}

/// A guest whose program says it is somewhere else, runs at four times the speed or asks for
/// every gun: the host does not have it, and puts them back; honest walking goes on as before.
#[test]
fn a_guest_who_cheats_gets_nowhere() {
    let mut game = Game::new(31, 2.0);
    let (me, id, _) = game.guest_me().unwrap();
    let on_host = game.host_entity(id);
    let host_at = |game: &Game| game.host.world().get::<Transform>(on_host).unwrap().translation;
    let own_at = |game: &Game| game.guest.world().get::<Transform>(me).unwrap().translation;
    let home = host_at(&game);

    // Straight into the enemy's base.
    let map = game.host.world().resource::<Map>().clone();
    let theirs = player_base(&map, 0);
    let theirs = if theirs.distance(home.xz()) > 30.0 { theirs } else { player_base(&map, 1) };
    let there = map.ground(theirs.x, theirs.y);
    let mut nearest = f32::MAX;
    for _ in 0..60 {
        game.guest.world_mut().get_mut::<Transform>(me).unwrap().translation = there;
        game.frame();
        nearest = nearest.min(host_at(&game).distance(there));
    }
    assert!(nearest > 25.0, "the host had the guest {nearest:.1} m from the enemy base");
    game.run(0.6);
    assert!(own_at(&game).distance(host_at(&game)) < 0.5, "the guest was not put back");
    assert!(host_at(&game).distance(home) < 3.0);

    // Every gun, please.
    let guns = |game: &Game| game.host.world().get::<Arsenal>(on_host).unwrap().weapons.iter().filter(|w| w.owned).count();
    let had = guns(&game);
    for gun in 0..20 {
        game.guest.world_mut().write_message(CommandEvent { player: id, command: PlayerCommand::BuyWeapon(gun) });
    }
    game.run(0.4);
    assert_eq!(guns(&game), had);

    // Honest walking, whichever way there is room: both agree, and nobody is pulled back.
    let seq = game.host.world().get::<net::Warp>(on_host).unwrap().seq;
    let from = own_at(&game);
    let mut got = 0.0f32;
    for turn in 0..4 {
        {
            let mut input = game.guest.world_mut().get_mut::<PlayerInput>(me).unwrap();
            input.yaw = turn as f32 * std::f32::consts::FRAC_PI_2;
            input.movement = Vec2::Y;
            input.buttons = buttons::SPRINT;
        }
        game.run(0.8);
        got = got.max(own_at(&game).distance(from));
    }
    game.guest.world_mut().get_mut::<PlayerInput>(me).unwrap().movement = Vec2::ZERO;
    game.run(0.5);
    assert!(got > 3.0, "the guest walked only {got:.1} m");
    assert_eq!(game.host.world().get::<net::Warp>(on_host).unwrap().seq, seq, "an honest guest was pulled back");
    assert!(own_at(&game).distance(host_at(&game)) < 0.3);
}
