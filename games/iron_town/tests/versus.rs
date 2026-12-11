//! Headless versus tests: bots, team scoring, loadouts and a real host + client.

use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, deathmatch_rules};
use oz_sim::{bots::{Noise, Noises}, breakables::Blasts, session::Relaunch};
use oz_sim::{net, prelude::*};
use std::time::{Duration, Instant};

const FRAME: f32 = 1.0 / 30.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
    app
}

fn start(app: &mut App, setup: MatchSetup) {
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(setup);
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(*app.world().resource::<State<MatchPhase>>().get(), MatchPhase::Active);
}

fn lobby(app: &mut App, action: LobbyAction) {
    app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::Lobby(action) });
    app.update();
}

fn phase(app: &App) -> Phase {
    app.world().resource::<MatchState>().phase
}

fn teams(app: &mut App) -> [(usize, usize); 2] {
    let mut out = [(0, 0); 2];
    for (player, bot) in app.world_mut().query::<(&Player, Has<Bot>)>().iter(app.world()) {
        if bot { out[player.team as usize].1 += 1 } else { out[player.team as usize].0 += 1 }
    }
    out
}

#[test]
fn host_can_watch_a_bot_match_and_take_a_player_slot_afterward() {
    let mut app = app();
    let mut rules = deathmatch_rules(83);
    rules.team_size = 2;
    start(&mut app, MatchSetup::offline(rules, "WATCHER"));
    let original_map = app.world().resource::<Map>().0.clone();
    lobby(&mut app, LobbyAction::Observe);
    assert!(std::sync::Arc::ptr_eq(&original_map, &app.world().resource::<Map>().0));
    assert_eq!(app.world().resource::<LocalObserver>().0.name, "WATCHER");
    assert_eq!(teams(&mut app), [(0, 2), (0, 2)]);
    assert!(app.world().resource::<MatchState>().roster.iter().all(|player| player.bot));

    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    assert_eq!(phase(&app), Phase::Live);
    lobby(&mut app, LobbyAction::Observe);
    assert_eq!(teams(&mut app), [(0, 2), (0, 2)], "the observer cannot enter a live game");
    lobby(&mut app, LobbyAction::EndMatch);
    for _ in 0..20 {
        app.update();
    }
    assert_eq!(phase(&app), Phase::Lobby);
    assert_eq!(app.world().resource::<LocalObserver>().0.name, "WATCHER");
    lobby(&mut app, LobbyAction::Observe);
    assert!(!app.world().contains_resource::<LocalObserver>());
    assert_eq!(teams(&mut app), [(1, 1), (0, 2)]);
    assert_eq!(local_player(&mut app).1, "WATCHER");
}

#[test]
fn an_observing_host_keeps_guests_in_their_private_lobby() {
    let (mut host, mut guest) = (app(), app());
    let mut rules = deathmatch_rules(84);
    rules.team_size = 2;
    start(&mut host, net::host_setup(rules, "WATCHER", "127.0.0.1:0", false).unwrap());
    lobby(&mut host, LobbyAction::Observe);
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("missing host connection") };
    let address = link.host.local_addr().unwrap();
    net::join(&mut guest.world_mut().commands(), &address.to_string(), "GUEST");
    guest.world_mut().flush();
    pump(&mut host, &mut guest, "guest joins the observing host", |host, guest| {
        guest.world().get_resource::<MatchState>().is_some_and(|state| state.roster.len() == 4)
            && host.world().resource::<MatchState>().roster.iter().any(|entry| entry.name == "GUEST")
    });
    let seat = local_player(&mut guest);
    assert!(seat.0 > 0);
    assert!(!host.world().resource::<MatchState>().roster.iter().any(|entry| entry.id == 0));
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut guest, "match starts under the observer", |host, guest| phase(host) == Phase::Live && phase(guest) == Phase::Live);
    lobby(&mut host, LobbyAction::EndMatch);
    pump(&mut host, &mut guest, "guest and observer return to the lobby", |host, guest| {
        phase(host) == Phase::Lobby && phase(guest) == Phase::Lobby && host.world().contains_resource::<LocalObserver>()
    });
    assert_eq!(local_player(&mut guest), seat);
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("missing host connection after match") };
    assert_eq!(link.host.local_addr().unwrap(), address);
}

#[test]
fn private_code_spectators_watch_together_and_switch_seats_only_in_the_lobby() {
    use oz_net::rendezvous::MemoryBoard;
    use std::sync::Arc;

    let (mut host, mut guest, mut other) = (app(), app(), app());
    let mut rules = deathmatch_rules(85);
    rules.team_size = 2;
    let board = Arc::new(MemoryBoard::default());
    start(&mut host, net::host_setup_with(rules, "HOST", "127.0.0.1:0", false, Some(board.clone())).unwrap());
    lobby(&mut host, LobbyAction::Observe);
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("missing host connection") };
    let address = link.host.local_addr().unwrap();
    let code = link.join_code().unwrap();
    net::join_code_with_role(&mut guest.world_mut().commands(), &code, "WATCH ONE", 7, net::JoinRole::Spectator, board);
    guest.world_mut().flush();
    net::join_as_role(&mut other.world_mut().commands(), &address.to_string(), "WATCH TWO", 8, net::JoinRole::Spectator);
    other.world_mut().flush();
    let deadline = Instant::now() + Duration::from_secs(20);
    while [&guest, &other].iter().any(|client| client.world().resource::<net::ObserverList>().0 != ["HOST", "WATCH ONE", "WATCH TWO"]) {
        assert!(Instant::now() < deadline, "spectators never received the lobby list");
        host.update();
        guest.update();
        other.update();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(host.world().resource::<NetLink>().remote_guests(), 2);
    assert_eq!(host.world().resource::<NetLink>().remote_players(), 0);
    assert_eq!(teams(&mut host), [(0, 2), (0, 2)]);
    let seat = guest.world().resource::<LocalObserver>().0.clone();
    assert_eq!(seat.name, "WATCH ONE");
    assert!(other.world().contains_resource::<LocalObserver>());
    let request = |app: &mut App, action| {
        app.world_mut().send_event(CommandEvent { player: seat.id, command: PlayerCommand::Lobby(action) });
    };
    let original_map = host.world().resource::<Map>().0.clone();
    request(&mut guest, LobbyAction::Observe);
    pump(&mut host, &mut guest, "guest takes a player slot", |host, guest| {
        host.world().resource::<NetLink>().remote_players() == 1 && !guest.world().contains_resource::<LocalObserver>()
    });
    assert_eq!(local_player(&mut guest).0, seat.id);
    request(&mut guest, LobbyAction::Observe);
    pump(&mut host, &mut guest, "guest frees the player slot", |host, guest| {
        host.world().resource::<NetLink>().remote_players() == 0 && guest.world().contains_resource::<LocalObserver>()
    });
    assert!(Arc::ptr_eq(&original_map, &host.world().resource::<Map>().0));
    assert_eq!(teams(&mut host), [(0, 2), (0, 2)]);

    request(&mut guest, LobbyAction::Start);
    for _ in 0..12 {
        guest.update();
        host.update();
    }
    assert_eq!(host.world().resource::<MatchState>().countdown, 0.0);
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut guest, "observer sees the bot match start", |host, guest| phase(host) == Phase::Live && phase(guest) == Phase::Live);
    let watched = {
        let world = host.world_mut();
        let mut bots = world.query_filtered::<(&Player, &mut Arsenal, &mut Health), With<Bot>>();
        let (bot, mut arsenal, mut health) = bots.iter_mut(world).next().unwrap();
        let slot = usize::from(arsenal.current);
        arsenal.weapons[slot].reserve = 173;
        health.max = 135.0;
        health.hp = 135.0;
        bot.id
    };
    let NetLink::Client(link) = &mut *guest.world_mut().resource_mut::<NetLink>() else { panic!("missing guest connection") };
    link.watch_subject(Some(watched));
    pump(&mut host, &mut guest, "observer sees the host's current ammunition and armor", |_, guest| {
        let world = guest.world_mut();
        world.query::<(&Player, &Arsenal, &Health)>().iter(world).any(|(player, arsenal, health)| {
            player.id == watched && health.max == 135.0 && arsenal.state().is_some_and(|weapon| weapon.reserve == 173)
        })
    });
    request(&mut guest, LobbyAction::Observe);
    for _ in 0..12 {
        guest.update();
        host.update();
    }
    assert_eq!(teams(&mut host), [(0, 2), (0, 2)]);
    assert!(guest.world().contains_resource::<LocalObserver>());
    lobby(&mut host, LobbyAction::EndMatch);
    pump(&mut host, &mut guest, "observer keeps the private lobby", |host, guest| phase(host) == Phase::Lobby && phase(guest) == Phase::Lobby);
    let NetLink::Client(link) = guest.world().resource::<NetLink>() else { panic!("guest disconnected") };
    assert_eq!(link.code.as_deref(), Some(code.as_str()));
    assert_eq!(guest.world().resource::<LocalObserver>().0, seat);

    host.world_mut().resource_mut::<Relaunch>().0 = Some(iron_town::ranked_rules(85));
    pump(&mut host, &mut guest, "observers are seated when the lobby switches to ranked", |host, guest| {
        host.world().resource::<Rules>().ranked && guest.world().resource::<Rules>().ranked
            && !guest.world().contains_resource::<LocalObserver>()
    });
    assert_eq!(local_player(&mut guest).0, seat.id);
}

#[test]
fn ranked_lobbies_refuse_guest_spectators() {
    let (mut host, mut guest) = (app(), app());
    start(&mut host, net::host_setup(iron_town::ranked_rules(86), "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("missing host connection") };
    let address = link.host.local_addr().unwrap();
    net::join_as_role(&mut guest.world_mut().commands(), &address.to_string(), "WATCHER", 9, net::JoinRole::Spectator);
    guest.world_mut().flush();
    pump(&mut host, &mut guest, "ranked observer is refused", |_, guest| {
        *guest.world().resource::<net::JoinStatus>() == net::JoinStatus::Failed("SPECTATORS ARE UNAVAILABLE IN THIS MODE".into())
    });
    assert_eq!(host.world().resource::<NetLink>().remote_guests(), 0);
    assert!(!guest.world().contains_resource::<LocalObserver>());
}

#[test]
fn bots_fill_the_teams_and_fight_to_the_score_limit() {
    let mut app = app();
    let mut rules = deathmatch_rules(4);
    rules.team_size = 3;
    rules.score_limit = 6;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    for _ in 0..20 {
        app.update();
    }
    // The match opens in the lobby: one human on team 0, bots everywhere else.
    assert_eq!(phase(&app), Phase::Lobby);
    assert_eq!(teams(&mut app), [(1, 2), (0, 3)]);
    let roster = app.world().resource::<MatchState>().roster.clone();
    assert_eq!(roster.len(), 6);
    let mut ids: Vec<u8> = roster.iter().map(|r| r.id).collect();
    ids.dedup();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 6, "every player needs a unique id: {roster:?}");
    // The host can resize the teams from the lobby.
    lobby(&mut app, LobbyAction::TeamSize(1));
    for _ in 0..20 {
        app.update();
    }
    assert_eq!(teams(&mut app), [(1, 3), (0, 4)]);
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    assert_eq!(phase(&app), Phase::Live, "the countdown should have launched the match");

    let mut seconds = 0.0;
    while app.world().resource::<MatchState>().phase != Phase::Won {
        app.update();
        seconds += FRAME;
        assert!(seconds < 900.0, "bots never finished the match; scores {:?}", app.world().resource::<MatchState>().scores);
    }
    let state = app.world().resource::<MatchState>().clone();
    assert_eq!(state.scores[state.winner as usize], 6);
    let kills: u32 = state.roster.iter().map(|r| r.kills as u32).sum();
    assert_eq!(kills, state.scores[0] + state.scores[1], "every point is someone's kill");
    println!("match decided {:?} after {seconds:.0} simulated seconds", state.scores);
    // After the post-match screen everyone is back in the lobby.
    for _ in 0..(15.0 / FRAME) as usize {
        app.update();
    }
    assert_eq!(phase(&app), Phase::Lobby);
}

#[test]
fn bots_navigate_the_town() {
    let mut app = app();
    let mut rules = deathmatch_rules(21);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    // Park the human far away so the bot has to travel across the map.
    let world = app.world_mut();
    let human = world.query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(world).unwrap();
    let start = human.translation;
    let bot_start = world.query_filtered::<&Transform, With<Bot>>().single(world).unwrap().translation;
    let mut travelled = 0.0;
    let mut last = bot_start;
    for _ in 0..(25.0 / FRAME) as usize {
        app.update();
        let world = app.world_mut();
        world.query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(world).unwrap().translation = start;
        let now = world.query_filtered::<&Transform, With<Bot>>().single(world).unwrap().translation;
        travelled += now.xz().distance(last.xz());
        last = now;
    }
    println!("bot covered {travelled:.0} m, ended {:.0} m from the human", last.xz().distance(start.xz()));
    assert!(travelled > 40.0, "the bot barely moved ({travelled:.1} m)");
    assert!(last.xz().distance(start.xz()) < bot_start.xz().distance(start.xz()), "the bot should close in");
}

#[test]
fn deaths_in_team_deathmatch_respawn_at_varied_clear_spots() {
    let mut app = app();
    let mut rules = deathmatch_rules(11);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 5.5);
    assert_eq!(phase(&app), Phase::Live);
    let map = app.world().resource::<Map>().0.clone();
    let statics = app.world().resource::<Statics>().0.clone();
    let enemy_at = map.ground(0.0, 0.0);
    {
        let world = app.world_mut();
        let enemy = world.query_filtered::<Entity, With<Bot>>().single(world).unwrap();
        world.entity_mut(enemy).remove::<Bot>().get_mut::<Transform>().unwrap().translation = enemy_at;
    }
    let mut positions: Vec<Vec3> = Vec::new();
    for _ in 0..6 {
        {
            let world = app.world_mut();
            let mut local = world.query_filtered::<(&mut Health, &mut Player), With<LocalPlayer>>();
            let (mut health, mut player) = local.single_mut(world).unwrap();
            health.hp = 0.0;
            player.respawn = 0.03;
        }
        app.update();
        let world = app.world_mut();
        let mut local = world.query_filtered::<(&Player, &Health, &Transform), With<LocalPlayer>>();
        let (player, health, transform) = local.single(world).unwrap();
        let at = transform.translation;
        assert!(health.alive() && player.protect > 0.0);
        assert!(at.distance(enemy_at) >= 10.0 && !oz_sim::player::in_enemy_base(&map, player.team, at));
        assert!(!statics.blocked(at.x, at.z, at.y, stance::height(stance::STAND), 0.3));
        if positions.iter().all(|before| before.distance(at) > 8.0) {
            positions.push(at);
        }
    }
    assert!(positions.len() >= 4, "respawns clustered at {positions:?}");
}

#[test]
fn killstreaks_repeat_and_only_valid_confirmation_consumes_the_reward() {
    use oz_sim::killstreak::{Airstrike, reward};
    let mut app = app();
    let mut rules = deathmatch_rules(9);
    rules.no_bots = true;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    {
        let world = app.world_mut();
        let mut local = world.query_filtered::<&mut Player, With<LocalPlayer>>();
        local.single_mut(world).unwrap().streaks = [reward::ARTILLERY, 0, 0];
        let mut state = world.resource_mut::<MatchState>();
        state.credits.extend([0; 18]);
        state.support_credits.extend([0; 3]);
    }
    app.update();
    let read = |app: &mut App| {
        let world = app.world_mut();
        let player = world.query_filtered::<&Player, With<LocalPlayer>>().single(world).unwrap();
        (player.streak, player.streak_progress, player.rewards)
    };
    let (total, progress, rewards) = read(&mut app);
    assert_eq!((total, progress), (21, 18));
    assert_eq!(rewards, [reward::ARTILLERY, reward::ARTILLERY, 0]);
    let confirm = |app: &mut App, reward, at| {
        app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::TargetStreak { reward, at } });
        app.update();
    };
    confirm(&mut app, reward::UAV, Some(Vec2::ZERO));
    confirm(&mut app, reward::ARTILLERY, Some(Vec2::splat(1000.0)));
    confirm(&mut app, reward::ARTILLERY, None);
    assert_eq!(read(&mut app).2, rewards);
    let target = Vec2::new(12.0, -18.0);
    confirm(&mut app, reward::ARTILLERY, Some(target));
    let world = app.world_mut();
    let strike = world.query::<&Airstrike>().single(world).unwrap();
    assert_eq!(strike.at.xz(), target);
    assert!(strike.barrage);
    assert_eq!(read(&mut app).2, [reward::ARTILLERY, 0, 0]);

    let world = app.world_mut();
    world.query_filtered::<&mut Player, With<LocalPlayer>>().single_mut(world).unwrap().rewards = [reward::AIRSTRIKE, 0, 0];
    let call = |app: &mut App, direction| {
        app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::TargetAirstrike { at: target, direction } });
        app.update();
    };
    call(&mut app, Vec2::ZERO);
    assert_eq!(read(&mut app).2, [reward::AIRSTRIKE, 0, 0]);
    let direction = Vec2::new(0.8, -0.6);
    call(&mut app, direction);
    let world = app.world_mut();
    let strike = world.query::<&Airstrike>().iter(world).find(|strike| !strike.barrage).unwrap();
    assert_eq!(strike.at.xz(), target);
    assert!(strike.dir.xz().distance(direction) < 0.0001);
    assert_eq!(read(&mut app).2, [0; 3]);
}

#[test]
fn the_attack_drone_missile_responds_to_aim_during_descent() {
    let mut app = app();
    let mut rules = deathmatch_rules(9);
    rules.no_bots = true;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    let world = app.world_mut();
    let (mut player, mut input) = world.query_filtered::<(&mut Player, &mut PlayerInput), With<LocalPlayer>>().single_mut(world).unwrap();
    player.rewards = [oz_sim::killstreak::reward::DRONE, 0, 0];
    input.yaw = 0.0;
    world.send_event(CommandEvent { player: 0, command: PlayerCommand::UseStreak });
    run_for(&mut app, 1.4);

    let world = app.world_mut();
    assert_eq!(world.resource::<MatchState>().missile_guidance, [0]);
    let mut rockets = world.query::<&Projectile>();
    assert_eq!(rockets.single(world).unwrap().velocity.x, 0.0);
    let mut local = world.query_filtered::<&mut PlayerInput, With<LocalPlayer>>();
    let mut input = local.single_mut(world).unwrap();
    input.buttons = buttons::AIM;
    input.yaw = -std::f32::consts::FRAC_PI_2;
    input.pitch = -0.12;
    run_for(&mut app, 0.2);

    let velocity = rockets.single(app.world()).unwrap().velocity;
    assert!(velocity.x > 2.0 && velocity.y < 0.0, "the missile should turn toward the reticle while falling: {velocity}");
    local.single_mut(app.world_mut()).unwrap().buttons = 0;
    run_for(&mut app, 0.1);
    assert_eq!(rockets.single(app.world()).unwrap().velocity, velocity);
    run_for(&mut app, 4.0);
    assert!(rockets.iter(app.world()).next().is_none());
    assert!(app.world().resource::<MatchState>().missile_guidance.is_empty());
}

#[test]
fn loadouts_apply_with_perks_and_free_attachments() {
    let mut app = app();
    start(&mut app, MatchSetup::offline(deathmatch_rules(8), "TEST"));
    let order = |app: &mut App, command| {
        app.world_mut().send_event(CommandEvent { player: 0, command });
        app.update();
    };
    // The client switches to its new primary as it sends the class.
    app.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().weapon = 2;
    order(&mut app, PlayerCommand::Loadout(Loadout { primary: 2, secondary: 0, perk: 1, gear: 1, parts: None, streaks: [0; 3] }));
    // A suppressor on the shotgun, then a sniper scope it must refuse.
    order(&mut app, PlayerCommand::EquipPart { weapon: 2, slot: 1, variant: 2 });
    order(&mut app, PlayerCommand::EquipPart { weapon: 2, slot: 0, variant: 4 });
    let world = app.world_mut();
    let (player, arsenal) = world.query_filtered::<(&Player, &Arsenal), With<LocalPlayer>>().single(world).unwrap();
    assert_eq!((arsenal.current, player.perk, player.gear, player.gear_left), (2, 1, 1, 2));
    let owned: Vec<usize> = (0..arsenal.weapons.len()).filter(|i| arsenal.owns(*i)).collect();
    assert_eq!(owned, vec![0, 2], "a class is exactly two weapons");
    assert_eq!(arsenal.weapons[2].equipped[1], 2, "attachments are free in versus");
    assert_eq!(arsenal.weapons[2].equipped[0], 0, "shotguns cannot take sniper scopes");
    // Same weapon twice is not a class.
    order(&mut app, PlayerCommand::Loadout(Loadout { primary: 3, secondary: 3, perk: 0, gear: 0, parts: None, streaks: [0; 3] }));
    let world = app.world_mut();
    assert_eq!(world.query_filtered::<&Arsenal, With<LocalPlayer>>().single(world).unwrap().current, 2);
}

#[test]
fn a_guest_joins_the_other_team_and_replaces_a_bot() {
    let (mut host, mut client) = (app(), app());
    let mut rules = deathmatch_rules(15);
    rules.team_size = 2;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    for _ in 0..20 {
        host.update();
    }
    assert_eq!(teams(&mut host), [(1, 1), (0, 2)]);
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();

    let world = client.world_mut();
    net::join(&mut world.commands(), &addr, "GUEST");
    world.flush();
    let started = Instant::now();
    loop {
        host.update();
        client.update();
        std::thread::sleep(Duration::from_millis(1));
        let joined = *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active;
        let local_team = client.world_mut().query_filtered::<&Player, With<LocalPlayer>>().single(client.world()).map(|p| p.team).ok();
        let seen = client.world_mut().query::<&Player>().iter(client.world()).count();
        if joined && teams(&mut host) == [(1, 1), (1, 1)] && local_team == Some(1) && seen == 4 {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(20), "guest never settled: host teams {:?}, guest team {local_team:?}, guest sees {seen}", teams(&mut host));
    }
}

#[test]
fn guests_see_every_player_where_the_host_has_them() {
    let (mut host, mut client) = (app(), app());
    let mut rules = deathmatch_rules(77);
    rules.team_size = 3;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    let world = client.world_mut();
    net::join(&mut world.commands(), &addr, "GUEST");
    world.flush();
    let started = Instant::now();
    while count_players(&mut client) < 6 {
        host.update();
        client.update();
        std::thread::sleep(Duration::from_millis(1));
        assert!(started.elapsed() < Duration::from_secs(20), "guest never saw everyone");
    }
    lobby(&mut host, LobbyAction::Start);
    for _ in 0..400 {
        host.update();
        client.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    let positions = |app: &mut App| -> Vec<(u8, u8, Vec3)> {
        let mut v: Vec<_> = app.world_mut().query::<(&Player, &Transform)>().iter(app.world()).map(|(p, t)| (p.id, p.team, t.translation)).collect();
        v.sort_by_key(|(id, ..)| *id);
        v
    };
    let (on_host, on_client) = (positions(&mut host), positions(&mut client));
    for (id, team, at) in &on_host {
        let seen = on_client.iter().find(|(cid, ..)| cid == id);
        let Some((_, seen_team, seen_at)) = seen else { panic!("guest is missing player {id}") };
        assert_eq!(team, seen_team, "player {id} is on the wrong team for the guest");
        assert!(at.distance(*seen_at) < 3.0, "player {id} (team {team}) is at {at} on the host but {seen_at} for the guest");
    }
}

#[test]
fn a_late_guest_gets_the_hosts_equipped_weapon_and_injuries_on_spawn() {
    let (mut host, mut client) = (app(), app());
    start(&mut host, net::host_setup(deathmatch_rules(77), "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    let leg = oz_sim::player::limb::LEFT_LEG;
    let carbine = oz_core::kit::gun::CARBINE as u8;
    let parts = {
        let world = host.world_mut();
        let optic = oz_core::arsenal::slot::OPTIC;
        let variable = world.resource::<Content>().attachments[optic].iter()
            .position(|part| part.name == "VARIABLE 12X").unwrap() as u8;
        let mut local = world.query_filtered::<(&mut Player, &mut PlayerInput, &mut Arsenal), With<LocalPlayer>>();
        let (mut player, mut input, mut arsenal) = local.single_mut(world).unwrap();
        player.lost = leg;
        input.weapon = u8::MAX; // Requesting an unavailable slot leaves the carbine equipped.
        input.light = true;
        input.buttons = buttons::AIM;
        input.zoom_step = 2;
        arsenal.current = carbine;
        arsenal.weapons[carbine as usize].equipped[optic] = variable;
        arsenal.weapons[carbine as usize].equipped
    };

    let world = client.world_mut();
    net::join(&mut world.commands(), &addr, "GUEST");
    world.flush();
    pump(&mut host, &mut client, "host first appears on the guest", |_, client| {
        let world = client.world_mut();
        let mut visible = world.query::<(&Player, &PlayerInput)>();
        let Some((player, input)) = visible.iter(world).find(|(player, _)| player.id == 0) else {
            return false;
        };
        assert_eq!(player.lost, leg);
        assert!(input.light);
        assert!(input.held(buttons::AIM));
        assert_eq!(input.zoom_step, 2);
        assert_eq!(input.weapon, carbine);
        let entry = world.resource::<MatchState>().roster.iter().find(|entry| entry.id == 0).unwrap();
        assert_eq!((entry.weapon, entry.parts), (carbine, parts));
        true
    });
}

fn count_players(app: &mut App) -> usize {
    app.world_mut().query::<&Player>().iter(app.world()).count()
}

#[test]
fn lag_compensation_hits_what_the_shooter_saw() {
    use oz_sim::lagcomp::ViewTime;
    let mut app = app();
    let mut rules = deathmatch_rules(5);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    assert_eq!(phase(&app), Phase::Live);

    // Freeze the enemy bot so the test controls it.
    let world = app.world_mut();
    let target = world.query_filtered::<Entity, With<Bot>>().single(world).unwrap();
    world.entity_mut(target).remove::<Bot>();

    // Find an open sightline in the plaza: shooter, target's old spot A, new spot B.
    let statics = app.world().resource::<Statics>().clone();
    let map = app.world().resource::<Map>().clone();
    let clear = |a: Vec3, b: Vec3| statics.raycast(a, (b - a).normalize(), a.distance(b)).is_none();
    let (shooter, a, b) = (-12..12)
        .flat_map(|x| (-12..12).map(move |z| (x as f32 * 1.5, z as f32 * 1.5)))
        .map(|(x, z)| (map.ground(x, z - 9.0), map.ground(x, z), map.ground(x + 6.0, z)))
        .find(|(s, a, b)| clear(*s + Vec3::Y * 1.7, *a + Vec3::Y * 1.0) && clear(*s + Vec3::Y * 1.7, *b + Vec3::Y * 1.0) && (a.y - s.y).abs() < 0.3)
        .expect("an open spot in the plaza");

    let place = |app: &mut App, entity: Entity, at: Vec3| app.world_mut().get_mut::<Transform>(entity).unwrap().translation = at;
    let me = app.world_mut().query_filtered::<Entity, With<LocalPlayer>>().single(app.world()).unwrap();
    place(&mut app, me, shooter);
    place(&mut app, target, a);
    for _ in 0..6 {
        app.update();
    }
    let seen_at = app.world().resource::<Time>().elapsed_secs();
    for _ in 0..6 {
        app.update();
    }
    place(&mut app, target, b);
    for _ in 0..4 {
        app.update();
    }

    // Aim at where the target *was*, and pull the trigger.
    let fire = |app: &mut App, view: Option<f32>| -> f32 {
        let world = app.world_mut();
        world.get_mut::<Health>(target).unwrap().hp = 100.0;
        let to = (a + Vec3::Y * 1.05) - (shooter + Vec3::Y * EYE);
        let mut shooter_entity = world.entity_mut(me);
        match view {
            Some(t) => shooter_entity.insert(ViewTime(t)),
            None => shooter_entity.remove::<ViewTime>(),
        };
        let mut input = world.get_mut::<PlayerInput>(me).unwrap();
        input.yaw = f32::atan2(-to.x, -to.z);
        input.pitch = (to.y / to.length()).asin();
        input.buttons = 0;
        world.get_mut::<Arsenal>(me).unwrap().cooldown = 0.0;
        app.update();
        app.world_mut().get_mut::<PlayerInput>(me).unwrap().buttons = buttons::FIRE;
        app.update();
        app.world_mut().get_mut::<PlayerInput>(me).unwrap().buttons = 0;
        app.update();
        app.world().get::<Health>(target).unwrap().hp
    };
    let rewound = fire(&mut app, Some(seen_at));
    let current = fire(&mut app, None);
    assert!(rewound < 100.0, "a shot at what the shooter saw should land (hp {rewound})");
    assert_eq!(current, 100.0, "without a view time the target has moved and the shot misses");
}

#[test]
fn a_quick_tap_online_still_fires() {
    let (mut host, mut client) = (app(), app());
    let mut rules = deathmatch_rules(31);
    rules.team_size = 1;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    let world = client.world_mut();
    net::join(&mut world.commands(), &addr, "GUEST");
    world.flush();
    let pump = |host: &mut App, client: &mut App, frames: usize| {
        for _ in 0..frames {
            host.update();
            client.update();
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    pump(&mut host, &mut client, 60);
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, (6.5 / FRAME) as usize);
    assert_eq!(phase(&host), Phase::Live);

    let guest = client.world_mut().query_filtered::<&Player, With<LocalPlayer>>().single(client.world()).unwrap().id;
    let shots_on_host = |host: &mut App| host.world_mut().query::<(&Player, &Arsenal)>().iter(host.world()).find(|(p, _)| p.id == guest).map(|(_, a)| a.shots).unwrap();
    let before = shots_on_host(&mut host);
    // Hold the trigger for a single client frame: shorter than one input send.
    let mut input = client.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(client.world_mut()).unwrap();
    input.buttons = buttons::FIRE;
    client.update();
    client.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(client.world_mut()).unwrap().buttons = 0;
    pump(&mut host, &mut client, 30);
    assert_eq!(shots_on_host(&mut host), before + 1, "the tap must reach the host as one shot");
}

#[test]
fn a_dropped_guest_reconnects_into_the_same_seat() {
    let mut host = app();
    let mut rules = deathmatch_rules(31);
    rules.team_size = 2;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    const TOKEN: u64 = 0xfeed_beef;

    // Joins and waits until the host has the guest; returns the guest's id.
    let connect = |host: &mut App, client: &mut App| -> u8 {
        let world = client.world_mut();
        net::join_as(&mut world.commands(), &addr, "GUEST", TOKEN);
        world.flush();
        let started = Instant::now();
        loop {
            host.update();
            client.update();
            std::thread::sleep(Duration::from_millis(1));
            let me = client.world_mut().query_filtered::<&Player, With<LocalPlayer>>().single(client.world()).map(|p| p.id).ok();
            let host_has = |id: u8, host: &mut App| host.world_mut().query::<&Player>().iter(host.world()).filter(|p| p.id == id).count() == 1;
            if let Some(id) = me.filter(|id| host_has(*id, host)) {
                return id;
            }
            assert!(started.elapsed() < Duration::from_secs(20), "guest never joined");
        }
    };
    let mut first = app();
    let id = connect(&mut host, &mut first);
    for _ in 0..10 {
        host.update();
        first.update();
    }
    // Give the guest a score and a weapon state worth keeping.
    let team = {
        let mut query = host.world_mut().query::<&mut Player>();
        let mut guest = query.iter_mut(host.world_mut()).find(|p| p.id == id).unwrap();
        guest.kills = 7;
        guest.deaths = 2;
        guest.team
    };

    // The guest's game dies without saying goodbye, then comes back while the old connection still lingers.
    let mut second = app();
    let again = connect(&mut host, &mut second);
    drop(first);
    for _ in 0..30 {
        host.update();
        second.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(again, id, "came back with a different id");
    let guests: Vec<(u8, u16, u16)> = host.world_mut().query_filtered::<&Player, Without<Bot>>().iter(host.world()).filter(|p| p.id != 0).map(|p| (p.team, p.kills, p.deaths)).collect();
    assert_eq!(guests, vec![(team, 7, 2)], "the seat was not restored exactly once");

    // A guest who misses a relaunch can still join, with fresh match state.
    drop(second);
    let mut idle = app();
    pump(&mut host, &mut idle, "the guest leaves", |host, _| !names(host).iter().any(|name| name == "GUEST"));
    let old_seed = rules_of(&host).recipe.seed;
    lobby(&mut host, LobbyAction::NewMap);
    pump(&mut host, &mut idle, "the host starts a fresh lobby", |host, _| {
        *host.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active && rules_of(host).recipe.seed != old_seed
    });
    let fresh_id = connect(&mut host, &mut idle);
    let world = host.world_mut();
    let mut players = world.query::<&Player>();
    let fresh = players.iter(world).find(|player| player.id == fresh_id).unwrap();
    assert_eq!((fresh.kills, fresh.deaths), (0, 0));
}

#[test]
fn mines_catch_enemies_and_smoke_blocks_sight() {
    use oz_sim::combat::{Mine, SmokeCloud, smoke_between};
    let mut app = app();
    let mut rules = deathmatch_rules(9);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    // Drop an armed mine at the enemy bot's feet.
    let (bot_at, bot_team) = app.world_mut().query_filtered::<(&Transform, &Player), With<Bot>>().iter(app.world()).find(|(_, p)| p.team == 1).map(|(t, p)| (t.translation, p.team)).unwrap();
    app.world_mut().spawn((MatchEntity, Mine { owner: 0, team: 1 - bot_team, damage: 500.0, radius: 4.0, arm: 0.0, life: 30.0 }, Transform::from_translation(bot_at)));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(app.world_mut().query::<&Mine>().iter(app.world()).count(), 0, "the mine never went off");
    assert_eq!(app.world().resource::<MatchState>().scores[0], 1, "the mine kill was not credited");

    // A cloud between two points hides one from the other; off to the side it does not.
    let cloud = (Transform::from_xyz(0.0, 1.5, 0.0), SmokeCloud { radius: 3.0, time: 10.0 });
    let clouds = [(&cloud.0, &cloud.1)];
    assert!(smoke_between(clouds, Vec3::new(-10.0, 1.5, 0.0), Vec3::new(10.0, 1.5, 0.0)));
    assert!(!smoke_between(clouds, Vec3::new(-10.0, 1.5, 8.0), Vec3::new(10.0, 1.5, 8.0)));
}

#[test]
fn thrown_smoke_makes_a_cloud() {
    use oz_sim::combat::SmokeCloud;
    let mut app = app();
    let mut rules = deathmatch_rules(7);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    let smoke = app.world().resource::<Content>().gear.iter().position(|g| g.name == "SMOKE").unwrap() as u8;
    {
        let mut query = app.world_mut().query_filtered::<(&mut Player, &mut PlayerInput), With<LocalPlayer>>();
        let (mut player, mut input) = query.single_mut(app.world_mut()).unwrap();
        player.gear = smoke;
        player.gear_left = 2;
        input.buttons = buttons::GEAR;
    }
    app.update();
    app.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().buttons = 0;
    for _ in 0..(3.0 / FRAME) as usize {
        app.update();
    }
    assert_eq!(app.world_mut().query::<&SmokeCloud>().iter(app.world()).count(), 1);
}

#[test]
fn a_class_saved_in_the_lobby_is_used_at_kickoff() {
    let mut app = app();
    let mut rules = deathmatch_rules(8);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    // Sit in the lobby a while, then save a class.
    for _ in 0..(15.0 / FRAME) as usize {
        app.update();
    }
    let gear = app.world().resource::<Content>().gear.len() as u8 - 1;
    let loadout = Loadout { primary: oz_core::kit::gun::SHOTGUN as u8, secondary: oz_core::kit::gun::PISTOL as u8, perk: 1, gear, parts: None, streaks: [0; 3] };
    app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::Loadout(loadout) });
    app.update();
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    let (player, arsenal) = app.world_mut().query_filtered::<(&Player, &Arsenal), With<LocalPlayer>>().single(app.world()).map(|(p, a)| (p.clone(), a.clone())).unwrap();
    assert_eq!((player.perk, player.gear), (1, gear));
    assert!(arsenal.owns(oz_core::kit::gun::SHOTGUN));
}

#[test]
fn the_helios_fires_a_straight_rocket_from_a_saved_class() {
    let mut app = app();
    let mut rules = deathmatch_rules(8);
    rules.no_bots = true;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    let weapon = iron_town::ROCKET_LAUNCHER as u8;
    // A launcher is a secondary: carried with a primary, never in place of one.
    let loadout = Loadout { primary: oz_core::kit::gun::CARBINE as u8, secondary: weapon, perk: 0, gear: 0, parts: None, streaks: [0; 3] };
    app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::Loadout(loadout) });
    app.update();
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);

    let world = app.world_mut();
    let open = world.resource::<Map>().0.ground(0.0, 0.0) + Vec3::Y * 6.0;
    let mut local = world.query_filtered::<(&Arsenal, &mut PlayerInput, &mut Transform), With<LocalPlayer>>();
    let (arsenal, mut input, _) = local.single_mut(world).unwrap();
    assert!(arsenal.owns(usize::from(weapon)));
    input.weapon = weapon;
    run_for(&mut app, 0.8);

    let (arsenal, mut input, mut transform) = local.single_mut(app.world_mut()).unwrap();
    assert_eq!(arsenal.current, weapon);
    assert_eq!(arsenal.weapons[usize::from(weapon)].ammo, 1);
    input.pitch = 0.5;
    input.buttons = buttons::FIRE;
    transform.translation = open;
    app.update();

    let world = app.world_mut();
    let rocket = world.query::<&Projectile>().single(world).expect("the launcher fires a rocket");
    assert_eq!(rocket.gravity, 0.0);
    assert!((rocket.velocity.length() - 52.0).abs() < 0.01);
    assert_eq!(rocket.splash, 5.0);
}

#[test]
fn a_friend_joins_with_the_code_from_the_lobby() {
    use oz_net::rendezvous::{Board, MemoryBoard};
    use std::sync::Arc;
    let board: Arc<dyn Board> = Arc::new(MemoryBoard::default());
    let (mut host, mut client) = (app(), app());
    let mut rules = deathmatch_rules(12);
    rules.team_size = 2;
    start(&mut host, net::host_setup_with(rules, "HOST", "127.0.0.1:0", false, Some(board.clone())).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let code = oz_net::rendezvous::pretty_code(&link.join_code().expect("a code"));

    let world = client.world_mut();
    net::join_code_with(&mut world.commands(), &code.to_lowercase(), "FRIEND", 5, board);
    world.flush();
    let started = Instant::now();
    loop {
        host.update();
        client.update();
        std::thread::sleep(Duration::from_millis(2));
        let joined = *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active;
        let names: Vec<String> = host.world_mut().query::<&Player>().iter(host.world()).map(|p| p.name.clone()).collect();
        if joined && names.iter().any(|n| n == "FRIEND") {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(20), "never joined by code: {:?}", client.world().resource::<net::JoinStatus>());
    }
}

#[test]
fn killstreaks_are_earned_and_called_in() {
    use oz_sim::killstreak::{Airstrike, Drone, reward};
    let mut app = app();
    let mut rules = deathmatch_rules(21);
    rules.team_size = 2;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    // Five kills in a row: UAV at three, airstrike at five.
    for _ in 0..5 {
        app.world_mut().resource_mut::<MatchState>().credits.push(0);
        app.update();
    }
    let me = |app: &mut App| app.world_mut().query_filtered::<&Player, With<LocalPlayer>>().single(app.world()).unwrap().clone();
    assert_eq!(me(&mut app).streak, 5);
    assert_eq!(me(&mut app).rewards, [reward::UAV, reward::AIRSTRIKE, 0]);

    let call = |app: &mut App| {
        app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::UseStreak });
        app.update();
    };
    // The newest reward goes first: the airstrike, then the UAV.
    call(&mut app);
    assert_eq!(app.world_mut().query::<&Airstrike>().iter(app.world()).count(), 1);
    call(&mut app);
    assert!(app.world().resource::<MatchState>().uav[0] > 25.0, "the UAV did not go up");
    assert_eq!(me(&mut app).rewards, [0; 3]);
    // The jet flies over, the bombs fall, and the strike is over.
    for _ in 0..(7.0 / FRAME) as usize {
        app.update();
    }
    assert_eq!(app.world_mut().query::<&Airstrike>().iter(app.world()).count(), 0);

    // Two more kills: the drone.
    for _ in 0..2 {
        app.world_mut().resource_mut::<MatchState>().credits.push(0);
        app.update();
    }
    call(&mut app);
    assert_eq!(app.world_mut().query::<&Drone>().iter(app.world()).count(), 1);
    // Dying resets the streak but not what was earned.
    {
        let mut query = app.world_mut().query_filtered::<(&mut Health, &mut Player), With<LocalPlayer>>();
        let (mut health, mut player) = query.single_mut(app.world_mut()).unwrap();
        player.rewards = [reward::UAV, 0, 0];
        health.hp = 0.0;
        player.streak = 0;
    }
    assert_eq!(me(&mut app).rewards, [reward::UAV, 0, 0]);
}

#[test]
fn limbs_come_off_hurt_and_grow_back() {
    use oz_sim::player::{limb, part};
    let mut app = app();
    let mut rules = deathmatch_rules(4);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    let walk = |app: &mut App| {
        let at = app.world_mut().query_filtered::<&Transform, With<LocalPlayer>>().single(app.world()).unwrap().translation;
        app.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().movement = Vec2::Y;
        for _ in 0..30 {
            app.update();
        }
        app.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().movement = Vec2::ZERO;
        app.world_mut().query_filtered::<&Transform, With<LocalPlayer>>().single(app.world()).unwrap().translation.xz().distance(at.xz())
    };
    let whole = walk(&mut app);
    // Shoot the left leg off.
    app.world_mut().query_filtered::<&mut Player, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().lost |= limb::LEFT_LEG;
    assert_eq!(limb::of_part(part::LEFT_LEG), Some(limb::LEFT_LEG));
    assert!(limb::aim_penalty(limb::RIGHT_ARM) > 1.5);
    let limping = walk(&mut app);
    assert!(limping < whole * 0.75, "one leg {limping} m vs two legs {whole} m");
    // Dying and respawning restores the chassis.
    {
        let mut query = app.world_mut().query_filtered::<(&mut Health, &mut Player), With<LocalPlayer>>();
        let (mut health, _) = query.single_mut(app.world_mut()).unwrap();
        health.hp = 0.0;
    }
    for _ in 0..(8.0 / FRAME) as usize {
        app.update();
    }
    let player = app.world_mut().query_filtered::<&Player, With<LocalPlayer>>().single(app.world()).unwrap().clone();
    assert_eq!(player.lost, 0);
}

#[test]
fn second_chance_downs_you_with_your_sidearm_until_your_systems_fail() {
    use oz_core::{arsenal::GunClass, content::PerkEffect};
    let mut app = app();
    let mut rules = deathmatch_rules(4);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    let perk = app.world().resource::<Content>().perks.iter().position(|p| matches!(p.effect, PerkEffect::SecondChance)).expect("the perk is offered") as u8;
    // The one enemy is out of the fight: what downs us is fire it started.
    let enemy = {
        let mut query = app.world_mut().query_filtered::<(&Player, &mut Health), Without<LocalPlayer>>();
        let (player, mut health) = query.iter_mut(app.world_mut()).find(|(p, _)| p.team == 1).unwrap();
        health.hp = 0.0;
        player.id
    };
    app.world_mut().query_filtered::<&mut Player, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().perk = perk;
    run_for(&mut app, 0.2);
    {
        let mut query = app.world_mut().query_filtered::<&mut Player, With<LocalPlayer>>();
        let mut me = query.single_mut(app.world_mut()).unwrap();
        assert!(me.second_chance);
        me.burn = 1000.0;
        me.burn_time = 0.2;
        me.burn_by = Some(enemy);
    }
    run_for(&mut app, 0.4);
    let me = local_player(&mut app).0;
    let state = |app: &App| app.world().resource::<MatchState>().clone();
    assert!(state(&app).is_downed(me), "a killing blow downs a Second Chance player");
    let alive = |app: &mut App| app.world_mut().query_filtered::<&Health, With<LocalPlayer>>().single(app.world()).unwrap().alive();
    assert!(alive(&mut app));

    // Down, the sidearm comes out and fires.
    let shots = |app: &mut App| app.world_mut().query_filtered::<&Arsenal, With<LocalPlayer>>().single(app.world()).unwrap().shots;
    let before = shots(&mut app);
    app.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().buttons = oz_sim::player::buttons::FIRE;
    run_for(&mut app, 0.5);
    let weapon = app.world_mut().query_filtered::<&PlayerInput, With<LocalPlayer>>().single(app.world()).unwrap().weapon;
    assert_eq!(app.world().resource::<Content>().weapons[weapon as usize].class, GunClass::Pistol, "the sidearm is in hand");
    assert!(shots(&mut app) > before, "the sidearm fires while down");

    // Nobody comes: the systems fail and it counts as the enemy's kill.
    app.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().buttons = 0;
    run_for(&mut app, oz_sim::revival::LAST_STAND_SECONDS + 1.0);
    assert!(!state(&app).is_downed(me));
    let roster = state(&app).roster;
    assert!(roster.iter().any(|r| r.id == enemy && r.kills >= 1), "{roster:?}");
}

#[test]
fn a_shot_through_shield_does_not_grow_back() {
    let mut app = app();
    let mut rules = deathmatch_rules(4);
    rules.team_size = 1;
    rules.no_bots = true;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    let set = |app: &mut App, hp: f32, max: f32| {
        let mut health = app.world_mut().query_filtered::<&mut Health, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap();
        health.hp = hp;
        health.max = max;
    };
    let health = |app: &mut App| *app.world_mut().query_filtered::<&Health, With<LocalPlayer>>().single(app.world()).unwrap();
    // Armoured (150), knocked to 120: still shielded, and it heals back to the full 150.
    set(&mut app, 120.0, 150.0);
    run_for(&mut app, 15.0);
    assert_eq!(health(&mut app).max, 150.0);
    // Shot through to 60: the shield is gone, and it only heals back to the base 100.
    set(&mut app, 60.0, 150.0);
    run_for(&mut app, 20.0);
    let h = health(&mut app);
    assert_eq!(h.max, oz_sim::player::BASE_HEALTH);
    assert!((h.hp - 100.0).abs() < 0.01, "healed to {}", h.hp);
}

#[test]
fn the_respawn_waits_for_the_kill_cam() {
    let mut app = app();
    let mut rules = deathmatch_rules(4);
    rules.team_size = 1;
    rules.respawn_seconds = 1.0;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    let down = |app: &mut App, watching: bool| {
        let mut query = app.world_mut().query_filtered::<(&mut Health, &mut PlayerInput), With<LocalPlayer>>();
        let (mut health, mut input) = query.single_mut(app.world_mut()).unwrap();
        health.hp = 0.0;
        input.watching = watching;
    };
    let alive = |app: &mut App| app.world_mut().query_filtered::<&Health, With<LocalPlayer>>().single(app.world()).unwrap().alive();
    let watch = |app: &mut App, on: bool| app.world_mut().query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().watching = on;

    // Without a kill cam the one-second respawn comes on time.
    down(&mut app, false);
    run_for(&mut app, 1.5);
    assert!(alive(&mut app), "no kill cam: back after the respawn delay");

    // Watching the kill cam: held past the delay until it ends (or is skipped).
    down(&mut app, true);
    run_for(&mut app, 4.0);
    assert!(!alive(&mut app), "the respawn waits while the kill cam plays");
    watch(&mut app, false);
    run_for(&mut app, 0.3);
    assert!(alive(&mut app), "back at once when the kill cam ends");

    // A kill cam that never says it is over holds the respawn only so long.
    down(&mut app, true);
    run_for(&mut app, 1.0 + oz_sim::player::KILLCAM_HOLD + 0.5);
    assert!(alive(&mut app), "the hold gives up after KILLCAM_HOLD seconds");
}

#[test]
fn ladders_lead_onto_roofs() {
    let mut app = app();
    let mut rules = deathmatch_rules(9);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    let ladder = *app.world().resource::<Map>().ladders.first().expect("the town has ladders");
    {
        let mut query = app.world_mut().query_filtered::<(&mut Transform, &mut PlayerInput), With<LocalPlayer>>();
        let (mut transform, mut input) = query.single_mut(app.world_mut()).unwrap();
        transform.translation = ladder.foot + Vec3::new(ladder.out.x, 0.0, ladder.out.y) * 0.4;
        // Face the wall and push.
        input.yaw = f32::atan2(ladder.out.x, ladder.out.y);
        input.movement = Vec2::Y;
    }
    let mut highest = f32::MIN;
    for _ in 0..(5.0 / FRAME) as usize {
        app.update();
        let y = app.world_mut().query_filtered::<&Transform, With<LocalPlayer>>().single(app.world()).unwrap().translation.y;
        highest = highest.max(y);
    }
    assert!(highest > ladder.top - 0.1, "climbed to {highest}, roof at {}", ladder.top);
}

/// Car windows are glass like any window: a round into a car's side through the glass, or
/// over the bonnet into the windscreen, shatters it for everyone; and a car that burns loses
/// the rest.
#[test]
fn car_windows_shatter() {
    use oz_sim::breakables::Trace;
    let mut app = app();
    let mut rules = deathmatch_rules(14);
    rules.team_size = 1;
    // The suburbs: plenty of parked cars.
    rules.recipe = oz_sim::versus::map_recipe(1, 14, rules.recipe.biome);
    rules.map = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    let map = app.world().resource::<Map>().0.clone();
    let car = map.clutter.iter().position(|c| c.kind == oz_core::worldgen::ClutterKind::Car).expect("a parked car");
    let panes: Vec<usize> = (0..map.windows.len()).filter(|i| map.windows[*i].vehicle == Some(car as u16)).collect();
    assert_eq!(panes.len(), oz_core::worldgen::CAR_WINDOWS.len());
    let spec = map.clutter[car];
    let (c, h) = (spec.center(), spec.half());
    // A side window: the round stops on the car's skin beside the glass, as a hitscan does.
    let side = *panes.iter().find(|i| !map.windows[**i].along_x ^ spec.turned).expect("a side window");
    let pane = map.windows[side];
    let mid = pane.center + Vec3::Y * pane.height * 0.5;
    let axis = if pane.along_x { Vec3::Z } else { Vec3::X };
    let out = axis * (mid - c).dot(axis).signum();
    let skin = (h * axis).length();
    let origin = c + (mid - c) * (Vec3::ONE - axis) + out * (skin + 4.0);
    app.world_mut().send_event(Trace { origin, dir: -out, reach: 4.0, damage: 30.0, by: 0 });
    app.update();
    assert_eq!(app.world().resource::<MatchState>().panes[side], 1, "the side window held");
    // Only that one went.
    assert_eq!(panes.iter().filter(|i| app.world().resource::<MatchState>().panes[**i] == 1).count(), 1);
    // The windscreen, from in front, over the bonnet: the round stops on the car's front.
    let screen = panes[0];
    let pane = map.windows[screen];
    let mid = pane.center + Vec3::Y * pane.height * 0.5;
    let axis = if pane.along_x { Vec3::Z } else { Vec3::X };
    let out = axis * (mid - c).dot(axis).signum();
    let skin = (h * axis).length();
    let origin = c + (mid - c) * (Vec3::ONE - axis) + out * (skin + 6.0);
    app.world_mut().send_event(Trace { origin, dir: -out, reach: 6.0, damage: 30.0, by: 0 });
    app.update();
    assert_eq!(app.world().resource::<MatchState>().panes[screen], 1, "the windscreen held");
    // Set it burning: what glass is left goes.
    app.world_mut().send_event(FxEvent::Explosion { at: c, radius: 3.0 });
    for _ in 0..6 {
        app.update();
    }
    assert!(panes.iter().all(|i| app.world().resource::<MatchState>().panes[*i] == 1), "glass survived the fire");
}

#[test]
fn doors_glass_and_clutter_break() {
    use oz_sim::breakables::{Trace, door};
    let mut app = app();
    let mut rules = deathmatch_rules(14);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    let map = app.world().resource::<Map>().0.clone();
    assert!(!map.doors.is_empty() && !map.windows.is_empty() && !map.clutter.is_empty());

    // A door opens for whoever stands at it and asks.
    let spec = map.doors[0];
    app.world_mut().query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().translation = spec.center + Vec3::new(0.0, 0.0, 0.0);
    app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::Door(0) });
    app.update();
    app.update();
    assert!(door::is_open(app.world().resource::<MatchState>().doors[0]));

    // A round through a window shatters it.
    let pane = map.windows[0];
    let center = pane.center + Vec3::Y * pane.height * 0.5;
    let across = if pane.along_x { Vec3::Z } else { Vec3::X };
    app.world_mut().send_event(Trace { origin: center - across * 3.0, dir: across, reach: 6.0, damage: 30.0, by: 0 });
    app.update();
    assert_eq!(app.world().resource::<MatchState>().panes[0], 1);

    // A barrel blown up takes its neighbourhood with it.
    let barrel = map.clutter.iter().position(|c| c.kind == oz_core::worldgen::ClutterKind::Barrel).expect("a barrel");
    let at = map.clutter[barrel].center();
    app.world_mut().send_event(FxEvent::Explosion { at, radius: 4.0 });
    for _ in 0..4 {
        app.update();
    }
    // It catches fire and smokes first...
    assert_eq!(app.world().resource::<MatchState>().clutter[barrel], oz_sim::breakables::BURNING, "the barrel did not catch fire");
    // ...then goes up.
    for _ in 0..((oz_sim::breakables::COOK_OFF + 1.2) / FRAME) as usize {
        app.update();
    }
    assert_eq!(app.world().resource::<MatchState>().clutter[barrel], 0, "the barrel never cooked off");
}

fn run_for(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / FRAME) as usize {
        app.update();
    }
}

#[test]
fn reload_modes_use_the_right_input_and_never_fire_a_held_semi_auto_trigger() {
    let mut game = app();
    let mut rules = deathmatch_rules(22);
    rules.no_bots = true;
    start(&mut game, MatchSetup::offline(rules, "RELOAD CHECK"));
    lobby(&mut game, LobbyAction::Start);
    run_for(&mut game, 6.0);
    assert_eq!(phase(&game), Phase::Live);
    let world = game.world_mut();
    let player = world.query_filtered::<Entity, With<LocalPlayer>>().single(world).unwrap();
    let weapon = oz_core::kit::gun::REVOLVER;
    assert_eq!(ReloadMode::default(), ReloadMode::OnEmpty);

    for mode in [ReloadMode::OnEmpty, ReloadMode::OnTrigger, ReloadMode::Manual] {
        let world = game.world_mut();
        let mut input = world.get_mut::<PlayerInput>(player).unwrap();
        input.weapon = weapon as u8;
        input.buttons = 0;
        input.reload_mode = mode;
        let mut arsenal = world.get_mut::<Arsenal>(player).unwrap();
        arsenal.weapons[weapon].owned = true;
        arsenal.weapons[weapon].ammo = 1;
        arsenal.weapons[weapon].reserve = 2;
        let shots_before = arsenal.shots;
        run_for(&mut game, 0.65);
        game.world_mut().get_mut::<PlayerInput>(player).unwrap().buttons = buttons::FIRE;
        game.update();
        let arsenal = game.world().get::<Arsenal>(player).unwrap();
        assert_eq!(arsenal.shots, shots_before + 1);
        assert_eq!(arsenal.weapons[weapon].ammo, 0);
        assert_eq!(arsenal.reload > 0.0, mode == ReloadMode::OnEmpty);

        if mode != ReloadMode::OnEmpty {
            game.world_mut().get_mut::<PlayerInput>(player).unwrap().buttons = 0;
            run_for(&mut game, 0.6);
            assert_eq!(game.world().get::<Arsenal>(player).unwrap().reload, 0.0);
            game.world_mut().get_mut::<PlayerInput>(player).unwrap().buttons = buttons::FIRE;
            game.update();
            assert_eq!(game.world().get::<Arsenal>(player).unwrap().reload > 0.0, mode == ReloadMode::OnTrigger);
        }
        if mode == ReloadMode::Manual {
            game.world_mut().get_mut::<PlayerInput>(player).unwrap().buttons |= buttons::RELOAD;
            game.update();
            assert!(game.world().get::<Arsenal>(player).unwrap().reload > 0.0);
        }
        run_for(&mut game, 3.0);
        let arsenal = game.world().get::<Arsenal>(player).unwrap();
        assert_eq!(arsenal.shots, shots_before + 1, "held trigger fired after {mode:?} reload");
        assert_eq!(arsenal.weapons[weapon].ammo, 2);
        assert_eq!(arsenal.weapons[weapon].reserve, 0);
        assert_eq!(arsenal.reload, 0.0);
    }
}

#[test]
fn interrupting_a_shell_reload_keeps_inserted_rounds_and_consumes_the_reload_press() {
    let mut game = app();
    let mut rules = deathmatch_rules(22);
    rules.no_bots = true;
    start(&mut game, MatchSetup::offline(rules, "TUBE CHECK"));
    lobby(&mut game, LobbyAction::Start);
    run_for(&mut game, 6.0);
    let world = game.world_mut();
    let player = world.query_filtered::<Entity, With<LocalPlayer>>().single(world).unwrap();
    let weapon = oz_core::kit::gun::SHOTGUN;
    let mut input = world.get_mut::<PlayerInput>(player).unwrap();
    input.weapon = weapon as u8;
    input.reload_mode = ReloadMode::Manual;
    let mut arsenal = world.get_mut::<Arsenal>(player).unwrap();
    arsenal.weapons[weapon].owned = true;
    arsenal.weapons[weapon].ammo = 1;
    arsenal.weapons[weapon].reserve = 3;
    run_for(&mut game, 0.6);

    let mut events = game.world().resource::<Events<FxEvent>>().get_cursor_current();
    let mut shell_clicks = 0;
    let clicks = |event: &&FxEvent| matches!(event, FxEvent::Sound { sfx: oz_core::synth::Sfx::ShellInsert, .. });
    game.world_mut().get_mut::<PlayerInput>(player).unwrap().buttons = buttons::RELOAD;
    for _ in 0..30 {
        game.update();
        shell_clicks += events.read(game.world().resource::<Events<FxEvent>>()).filter(clicks).count();
        if game.world().get::<Arsenal>(player).unwrap().weapons[weapon].ammo == 2 {
            break;
        }
    }
    let arsenal = game.world().get::<Arsenal>(player).unwrap();
    assert_eq!(arsenal.weapons[weapon].ammo, 2);
    assert_eq!(shell_clicks, 1, "each inserted round makes one sound");
    assert!(arsenal.reload > 0.0, "the next shell should be in progress");

    game.world_mut().get_mut::<PlayerInput>(player).unwrap().buttons |= buttons::FIRE;
    for _ in 0..(1.8 / FRAME) as usize {
        game.update();
        shell_clicks += events.read(game.world().resource::<Events<FxEvent>>()).filter(clicks).count();
    }
    let arsenal = game.world().get::<Arsenal>(player).unwrap();
    assert_eq!(shell_clicks, 1, "the interrupted round was never seated");
    assert_eq!(arsenal.shots, 1);
    assert_eq!(arsenal.weapons[weapon].ammo, 1);
    assert_eq!(arsenal.weapons[weapon].reserve, 2);
    assert_eq!(arsenal.reload, 0.0, "a held reload button restarted the interrupted reload");
}

fn rules_of(app: &App) -> Rules {
    app.world().resource::<Rules>().clone()
}

fn local_player(app: &mut App) -> (u8, String, u8) {
    let world = app.world_mut();
    let player = world.query_filtered::<&Player, With<LocalPlayer>>().single(world).unwrap();
    (player.id, player.name.clone(), player.team)
}

/// Steps the lobby's mode `steps` times (negative: backwards).
fn step_mode(app: &mut App, steps: i32) {
    for _ in 0..steps.abs() {
        lobby(app, LobbyAction::Mode(steps.signum() as i8));
    }
}

#[test]
fn the_host_switches_mode_and_map_from_the_lobby() {
    use oz_core::worldgen::{Layout, Theme};
    let mut app = app();
    let mut rules = deathmatch_rules(11);
    rules.team_size = 2;
    let town = rules.recipe;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    run_for(&mut app, 1.0);
    assert_eq!(teams(&mut app), [(1, 1), (0, 2)]);

    // Terrorist hunt, back from team deathmatch: the same town, held by hostiles.
    // Horde (co-op, last in the list), extraction, search and destroy and domination sit between.
    step_mode(&mut app, -5);
    assert_eq!(app.world().resource::<MatchState>().next_mode, 3, "the pick shows at once");
    assert_eq!(rules_of(&app).mode, 0, "and applies once it settles");
    run_for(&mut app, 3.0);
    let hunt = rules_of(&app);
    assert!(hunt.hunt && hunt.mode == 3, "{hunt:?}");
    assert_eq!(hunt.recipe, town, "changing the mode keeps the map");
    assert_eq!(*app.world().resource::<State<MatchPhase>>().get(), MatchPhase::Active);
    assert_eq!(phase(&app), Phase::Lobby);
    assert_eq!(local_player(&mut app), (0, "TEST".to_string(), 0), "the player keeps their seat and name");
    let squad = app.world().resource::<MatchState>().team_size;
    let [(humans, squad_bots), (_, hostiles)] = teams(&mut app);
    assert_eq!((humans, squad_bots), (1, squad as usize - 1));
    assert_eq!(hostiles, oz_sim::versus::hunt_hostiles(&hunt, squad), "hostiles hold the town");

    // The office tower: a medium map. Stepping the size and the maps only loads the one
    // the host stops on.
    lobby(&mut app, LobbyAction::MapSize(-1));
    assert_eq!(oz_sim::versus::choice_layout(app.world().resource::<MatchState>().next_map), Layout::MediumTown, "a size starts on its random town");
    // A set map instead: the first one of about the same size.
    lobby(&mut app, LobbyAction::MapKind);
    run_for(&mut app, 3.0);
    let tower = rules_of(&app);
    assert_eq!(tower.recipe.layout, Layout::OfficeTower);
    assert_eq!(app.world().resource::<Map>().recipe, tower.recipe, "the world is rebuilt from the new recipe");
    assert!(tower.hunt, "changing the map keeps the mode");

    // Back to team deathmatch in the suburbs (large): the hostiles are gone, bots fill two
    // teams again. Domination, search and destroy, horde and extraction sit between.
    step_mode(&mut app, 5);
    // A set map has no size to change: back to a random town first, then large, then a theme.
    lobby(&mut app, LobbyAction::MapSize(1));
    assert_eq!(oz_sim::versus::choice_layout(app.world().resource::<MatchState>().next_map), Layout::OfficeTower);
    lobby(&mut app, LobbyAction::MapKind);
    assert_eq!(oz_sim::versus::choice_layout(app.world().resource::<MatchState>().next_map), Layout::MediumTown);
    lobby(&mut app, LobbyAction::MapSize(1));
    lobby(&mut app, LobbyAction::Map(1));
    run_for(&mut app, 3.0);
    let tdm = rules_of(&app);
    assert!(!tdm.hunt && tdm.mode == 0);
    assert_eq!(tdm.recipe.layout, Layout::Town);
    assert_eq!(Theme::from_seed(tdm.recipe.seed), Theme::Suburbs);
    let size = app.world().resource::<MatchState>().team_size as usize;
    assert_eq!(teams(&mut app), [(1, size - 1), (0, size)], "bots are made afresh for the new mode");

    // A new roll of the same choice: other streets, same theme.
    lobby(&mut app, LobbyAction::NewMap);
    run_for(&mut app, 2.0);
    let rolled = rules_of(&app);
    assert_ne!(rolled.recipe.seed, tdm.recipe.seed);
    assert_eq!(Theme::from_seed(rolled.recipe.seed), Theme::Suburbs);

    // Ranked keeps the map too.
    lobby(&mut app, LobbyAction::Mode(1));
    lobby(&mut app, LobbyAction::Mode(1));
    run_for(&mut app, 3.0);
    assert!(rules_of(&app).ranked);
    assert_eq!(rules_of(&app).recipe, rolled.recipe);
}

#[test]
fn the_map_size_setting_brings_back_the_small_maps() {
    use oz_core::worldgen::{Layout, MapSize};
    let mut app = app();
    let mut rules = deathmatch_rules(21);
    rules.team_size = 6;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    run_for(&mut app, 1.0);
    assert_eq!(oz_sim::versus::map_size(&rules_of(&app)), MapSize::Large, "large by default");

    // Large wraps round to small: the small random town, with teams cut to fit it.
    lobby(&mut app, LobbyAction::MapSize(1));
    run_for(&mut app, 3.0);
    let small = rules_of(&app);
    assert_eq!(small.recipe.layout, Layout::SmallTown);
    assert_eq!(app.world().resource::<Map>().recipe, small.recipe, "the world is rebuilt small");
    assert!(app.world().resource::<Map>().arena < 60.0);
    assert_eq!(small.team_size, oz_sim::versus::team_cap(MapSize::Small));
    let size = small.team_size as usize;
    assert_eq!(teams(&mut app), [(1, size - 1), (0, size)]);

    // The other kind: the set maps, from the small ones (Crossroads, Dockyard) up; a new roll
    // only means something for a random town.
    let next = |app: &App| oz_sim::versus::choice_layout(app.world().resource::<MatchState>().next_map);
    lobby(&mut app, LobbyAction::MapKind);
    assert_eq!(next(&app), Layout::Crossroads);
    lobby(&mut app, LobbyAction::Map(1));
    assert_eq!(next(&app), Layout::Dockyard);
    lobby(&mut app, LobbyAction::NewMap);
    assert!(!app.world().resource::<MatchState>().reroll, "a set map is the same every time");
    lobby(&mut app, LobbyAction::MapSize(1));
    assert_eq!(next(&app), Layout::Dockyard, "a set map has its own size");
    // Back to a random town: the small one again.
    lobby(&mut app, LobbyAction::MapKind);
    assert_eq!(next(&app), Layout::SmallTown);
    run_for(&mut app, 2.0);
    // A new roll of the small town is new streets, still small.
    lobby(&mut app, LobbyAction::NewMap);
    run_for(&mut app, 2.0);
    let rolled = rules_of(&app);
    assert_eq!(rolled.recipe.layout, Layout::SmallTown);
    assert_ne!(rolled.recipe.seed, small.recipe.seed);
    // And the rematch stays on it.
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    assert_eq!(phase(&app), Phase::Live);
    assert_eq!(app.world().resource::<Map>().recipe, rolled.recipe);
}

#[test]
fn a_coop_mode_starts_from_the_lobby_and_comes_back_to_it() {
    let mut app = app();
    let mut rules = deathmatch_rules(23);
    rules.team_size = 3;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    run_for(&mut app, 1.0);
    let lobby_rules = rules_of(&app);

    // Horde sits at the end of the lobby's mode list; picking it waits in the lobby.
    lobby(&mut app, LobbyAction::Mode(-1));
    lobby(&mut app, LobbyAction::Map(1));
    lobby(&mut app, LobbyAction::TeamSize(1));
    run_for(&mut app, 2.0);
    let state = app.world().resource::<MatchState>().clone();
    assert_eq!(state.next_mode, 6);
    assert_eq!(state.next_map, 1);
    assert_eq!(phase(&app), Phase::Lobby);
    assert_eq!(rules_of(&app).mode, 0, "the lobby itself does not reload on a co-op pick");

    // Start: a countdown, then the horde match on the chosen map with the chosen squad.
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.5);
    let horde = rules_of(&app);
    assert!(horde.horde && horde.mode == 6, "{horde:?}");
    assert_eq!(horde.recipe.layout, oz_core::worldgen::Layout::Blackfen);
    assert_eq!(horde.team_size, 4);
    assert_eq!(local_player(&mut app), (0, "TEST".to_string(), 0));

    // The host takes everyone back to the lobby they left.
    lobby(&mut app, LobbyAction::BackToLobby);
    run_for(&mut app, 1.0);
    assert_eq!(phase(&app), Phase::Lobby);
    let back = rules_of(&app);
    assert_eq!(back.mode, lobby_rules.mode);
    assert_eq!(back.recipe, lobby_rules.recipe);
    assert_eq!(local_player(&mut app).1, "TEST");
    let state = app.world().resource::<MatchState>().clone();
    assert_eq!((state.next_mode, state.next_map), (6, 1), "the lobby still has horde on Blackfen picked, ready to go again");

    // Again, and this time the squad is overrun: after the results everyone is back on their own.
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.5);
    assert!(rules_of(&app).horde);
    app.world_mut().resource_mut::<MatchState>().phase = Phase::Lost;
    run_for(&mut app, 2.0);
    assert!(rules_of(&app).horde, "the results stay up for a while");
    assert!(app.world().resource::<MatchState>().back_in > 0.0);
    run_for(&mut app, oz_sim::versus::COOP_RESULTS);
    assert_eq!(phase(&app), Phase::Lobby);
    assert_eq!(rules_of(&app).recipe, lobby_rules.recipe, "the same lobby");
    assert_eq!(app.world().resource::<MatchState>().next_mode, 6);
}

#[test]
fn the_host_ends_a_match_and_everyone_is_back_in_the_same_lobby() {
    let mut app = app();
    let mut rules = deathmatch_rules(31);
    rules.team_size = 3;
    rules.score_limit = 0;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::TimeLimit(1));
    let lobby_rules = rules_of(&app);
    // Ending needs a match: in the lobby it does nothing.
    lobby(&mut app, LobbyAction::EndMatch);
    run_for(&mut app, 0.5);
    assert_eq!(rules_of(&app), lobby_rules);
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    assert_eq!(phase(&app), Phase::Live);
    let map_before = app.world().resource::<Map>().0.clone();
    lobby(&mut app, LobbyAction::EndMatch);
    run_for(&mut app, 0.5);
    let state = app.world().resource::<MatchState>().clone();
    assert_eq!(state.phase, Phase::Lobby, "straight back to the lobby");
    assert_eq!(rules_of(&app), lobby_rules, "with the same settings");
    assert_eq!(state.team_size, 3);
    assert!(!std::sync::Arc::ptr_eq(&map_before, &app.world().resource::<Map>().0), "on a fresh copy of the map");
    assert_eq!(teams(&mut app), [(1, 2), (0, 3)]);
    assert_eq!(local_player(&mut app), (0, "TEST".to_string(), 0));
}

#[test]
fn lobby_settings_change_the_match() {
    let mut app = app();
    let mut rules = deathmatch_rules(5);
    rules.team_size = 2;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    run_for(&mut app, 1.0);
    lobby(&mut app, LobbyAction::Bots);
    run_for(&mut app, 0.5);
    assert_eq!(teams(&mut app), [(1, 0), (0, 0)], "bots off: humans only");
    lobby(&mut app, LobbyAction::Bots);
    lobby(&mut app, LobbyAction::BotSkill(1));
    lobby(&mut app, LobbyAction::Respawn(-1));
    lobby(&mut app, LobbyAction::ScoreLimit(-1));
    lobby(&mut app, LobbyAction::TimeLimit(1));
    lobby(&mut app, LobbyAction::TimeLimit(1));
    run_for(&mut app, 0.5);
    let rules = rules_of(&app);
    assert_eq!(teams(&mut app), [(1, 1), (0, 2)]);
    assert_eq!(rules.difficulty, 1.35);
    assert_eq!(rules.respawn_seconds, 4.0);
    assert_eq!(rules.score_limit, 20);
    assert_eq!(rules.time_limit, 300.0);
}

#[test]
fn lobby_bots_follow_the_picked_mode_and_team_size() {
    let mut app = app();
    let mut rules = deathmatch_rules(5);
    rules.lobby_all_modes = true;
    rules.team_size = 3;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    run_for(&mut app, 1.0);
    assert_eq!(teams(&mut app), [(1, 2), (0, 3)]);
    let selected = |app: &App| app.world().resource::<MatchState>().selected_rules(app.world().resource::<Rules>()).clone();

    // Terrorist hunt: the hostiles show at once, though the world is only rebuilt at kickoff.
    step_mode(&mut app, -5);
    run_for(&mut app, 1.0);
    let hunt = selected(&app);
    assert!(hunt.hunt, "{hunt:?}");
    let squad = app.world().resource::<MatchState>().team_size;
    assert_eq!(teams(&mut app), [(1, squad as usize - 1), (0, oz_sim::versus::hunt_hostiles(&hunt, squad))]);

    // Back to a versus mode: the hostiles go and the other team is a team again.
    step_mode(&mut app, -2);
    run_for(&mut app, 1.0);
    assert!(selected(&app).pvp && !selected(&app).hunt);
    let size = app.world().resource::<MatchState>().team_size as usize;
    assert_eq!(teams(&mut app), [(1, size - 1), (0, size)]);
    lobby(&mut app, LobbyAction::TeamSize(-1));
    run_for(&mut app, 1.0);
    assert_eq!(teams(&mut app), [(1, size - 2), (0, size - 1)], "a smaller team size takes bots off both sides");

    // Horde (co-op): one squad and nobody on the other side.
    step_mode(&mut app, -2);
    run_for(&mut app, 1.0);
    assert!(!selected(&app).pvp, "{:?}", selected(&app).mode);
    let squad = app.world().resource::<MatchState>().team_size as usize;
    assert_eq!(teams(&mut app), [(1, squad - 1), (0, 0)]);
}

#[test]
fn town_size_is_preserved_during_lobby_edits_and_applied_at_kickoff() {
    use oz_core::worldgen::Layout;
    let mut app = app();
    let mut rules = deathmatch_rules(5);
    rules.lobby_all_modes = true;
    rules.no_bots = true;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    let previous = app.world().resource::<Map>().0.clone();
    let choice = |app: &App| app.world().resource::<MatchState>().selected_rules(app.world().resource::<Rules>()).recipe;

    lobby(&mut app, LobbyAction::MapSize(1));
    assert_eq!(choice(&app).layout, Layout::SmallTown);
    lobby(&mut app, LobbyAction::NewMap);
    assert_ne!(choice(&app).seed, previous.recipe.seed);
    assert_eq!(choice(&app).layout, Layout::SmallTown);
    lobby(&mut app, LobbyAction::MapKind);
    assert_eq!(choice(&app).layout, Layout::Crossroads);
    lobby(&mut app, LobbyAction::MapKind);
    assert_eq!(choice(&app).layout, Layout::SmallTown);
    assert!(std::sync::Arc::ptr_eq(&previous, &app.world().resource::<Map>().0));

    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 7.0);
    assert_eq!(phase(&app), Phase::Live);
    let map = &app.world().resource::<Map>().0;
    assert!(map.arena < previous.arena && map.recipe.half_extent < previous.recipe.half_extent);
}

#[test]
fn a_timed_match_ends_on_the_clock_and_the_rematch_starts_clean() {
    let mut app = app();
    let mut rules = deathmatch_rules(9);
    rules.team_size = 2;
    rules.score_limit = 0;
    rules.time_limit = 25.0;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    assert_eq!(phase(&app), Phase::Live);
    let map_before = app.world().resource::<Map>().0.clone();
    run_for(&mut app, 26.0);
    let state = app.world().resource::<MatchState>().clone();
    assert_eq!(state.phase, Phase::Won, "the clock ends the match");
    let [teal, coral] = state.scores;
    assert_eq!(state.winner, if teal > coral { 0 } else if coral > teal { 1 } else { 2 });
    // After the results everyone is back in the lobby, on a fresh copy of the same map.
    run_for(&mut app, 16.0);
    let state = app.world().resource::<MatchState>().clone();
    assert_eq!(state.phase, Phase::Lobby);
    assert_eq!(state.scores, [0, 0]);
    assert!(state.roster.iter().all(|r| r.kills == 0 && r.deaths == 0), "{:?}", state.roster);
    assert_eq!(state.roster.len(), 4);
    let map_after = app.world().resource::<Map>().0.clone();
    assert!(!std::sync::Arc::ptr_eq(&map_before, &map_after) && map_before.recipe == map_after.recipe);
    let world = app.world_mut();
    assert_eq!(world.query::<&Projectile>().iter(world).count(), 0, "nothing from the last match is left lying around");
    assert_eq!(world.query::<&Player>().iter(world).filter(|p| p.streak > 0 || p.kills > 0).count(), 0);
    assert_eq!(local_player(&mut app).1, "TEST");
}

#[test]
fn restarting_clears_transient_match_queues() {
    let mut app = app();
    start(&mut app, MatchSetup::offline(deathmatch_rules(9), "TEST"));

    for seed in [10, 11] {
        let rules = deathmatch_rules(seed);
        let world = app.world_mut();
        world.resource_mut::<Noises>().0.push(Noise { at: Vec3::ZERO, radius: 10.0, team: 0, shout: false });
        world.resource_mut::<Blasts>().0.push((Vec3::ZERO, 10.0));
        world.resource_mut::<Relaunch>().0 = Some(deathmatch_rules(99));
        world.send_event(CommandEvent { player: 0, command: PlayerCommand::Lobby(LobbyAction::Start) });
        world.send_event(FxEvent::Flash { at: Vec3::ZERO, radius: 8.0, seconds: 2.0 });
        world.resource_mut::<NextState<MatchPhase>>().set(MatchPhase::None);
        app.update();

        let world = app.world();
        assert!(world.resource::<Noises>().0.is_empty());
        assert!(world.resource::<Blasts>().0.is_empty());
        assert!(world.resource::<Relaunch>().0.is_none());
        assert!(world.resource::<Events<CommandEvent>>().is_empty());
        assert!(world.resource::<Events<FxEvent>>().is_empty());

        start(&mut app, MatchSetup::offline(rules, "TEST"));
        assert_eq!(phase(&app), Phase::Lobby);
        assert_eq!(rules_of(&app).recipe.seed, seed);
    }
}

#[test]
fn selecting_a_transport_map_size_keeps_the_map_family_and_waits_for_start() {
    use oz_core::worldgen::{Layout, MapSize, Weather};
    let mut app = app();
    let mut rules = deathmatch_rules(5);
    rules.lobby_all_modes = true;
    rules.no_bots = true;
    rules.recipe = WorldRecipe::preset(Layout::Shipyard, Biome::IronShoals, Weather::Clear);
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    let original = app.world().resource::<Map>().0.clone();
    let selected_layout = |app: &App| {
        let choice = app.world().resource::<MatchState>().next_map;
        oz_sim::versus::choice_layout(choice)
    };

    lobby(&mut app, LobbyAction::MapSize(-1));
    assert_eq!(selected_layout(&app), Layout::ShipyardSmall);
    lobby(&mut app, LobbyAction::MapSize(-1));
    assert_eq!(selected_layout(&app), Layout::ShipyardLarge);
    assert!(std::sync::Arc::ptr_eq(&original, &app.world().resource::<Map>().0));

    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    assert_eq!(phase(&app), Phase::Live);
    let map = app.world().resource::<Map>();
    assert_eq!(map.recipe.layout, Layout::ShipyardLarge);
    assert_eq!(map.recipe.layout.size(), MapSize::Large);
    assert!(map.arena > original.arena);
}

#[test]
fn space_station_respawns_stay_on_reachable_interior_decks() {
    use oz_core::worldgen::{Layout, Weather};
    let mut app = app();
    let mut rules = deathmatch_rules(27);
    rules.no_bots = true;
    rules.respawn_seconds = 1.0;
    rules.recipe = WorldRecipe::preset(Layout::SpaceStation, Biome::IronShoals, Weather::Clear);
    start(&mut app, MatchSetup::offline(rules, "STATION CHECK"));
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    let world = app.world_mut();
    let player = world.query_filtered::<Entity, With<LocalPlayer>>().single(world).unwrap();
    let home = world.get::<Transform>(player).unwrap().translation;
    let height = stance::height(stance::STAND);
    assert!(world.resource::<Map>().allows_spawn(home, height));
    let mut positions = Vec::new();
    for _ in 0..36 {
        app.world_mut().get_mut::<Health>(player).unwrap().hp = 0.0;
        run_for(&mut app, 1.4);
        let world = app.world();
        assert!(world.get::<Health>(player).unwrap().alive());
        let at = world.get::<Transform>(player).unwrap().translation;
        assert!(world.resource::<Map>().allows_spawn(at, height), "spawn escaped the station at {at}");
        assert!(world.resource::<oz_sim::nav::Nav>().reaches(home, at), "spawn is stranded at {at}");
        if !positions.contains(&at) {
            positions.push(at);
        }
    }
    assert!(positions.len() > 1, "the map should still vary interior respawns");
}

#[test]
fn switching_modes_restores_each_modes_lobby_options() {
    let mut app = app();
    start(&mut app, MatchSetup::offline(deathmatch_rules(9), "TEST"));
    let options = |app: &App| {
        let rules = rules_of(app);
        (rules.mode, rules.team_size, rules.score_limit, rules.respawn_seconds)
    };

    lobby(&mut app, LobbyAction::TeamSize(-1));
    lobby(&mut app, LobbyAction::ScoreLimit(1));
    lobby(&mut app, LobbyAction::Respawn(1));
    let deathmatch = options(&app);
    lobby(&mut app, LobbyAction::Mode(1));
    run_for(&mut app, 2.0);
    assert_eq!(options(&app).0, 1);

    lobby(&mut app, LobbyAction::TeamSize(1));
    lobby(&mut app, LobbyAction::ScoreLimit(-1));
    lobby(&mut app, LobbyAction::Respawn(-1));
    let scavenge = options(&app);
    lobby(&mut app, LobbyAction::Mode(-1));
    run_for(&mut app, 2.0);
    assert_eq!(options(&app), deathmatch);

    lobby(&mut app, LobbyAction::Mode(1));
    run_for(&mut app, 2.0);
    assert_eq!(options(&app), scavenge);
}

#[test]
fn casual_team_revives_separate_incapacitation_from_death() {
    use bevy::ecs::system::RunSystemOnce;

    let mut app = app();
    let mut rules = deathmatch_rules(9);
    rules.team_size = 2;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    assert!(rules_of(&app).team_revives);
    lobby(&mut app, LobbyAction::TeamRevives);
    assert!(!rules_of(&app).team_revives);
    lobby(&mut app, LobbyAction::TeamRevives);
    assert!(rules_of(&app).team_revives);
    lobby(&mut app, LobbyAction::Start);
    run_for(&mut app, 6.0);
    assert_eq!(phase(&app), Phase::Live);
    let ally = {
        let world = app.world_mut();
        let mut players = world.query::<(Entity, &Player, &Transform)>();
        let at = players.iter(world).find(|(_, p, _)| p.id == 0).unwrap().2.translation;
        let bots: Vec<_> = players.iter(world).filter(|(_, p, _)| p.id != 0).map(|(entity, player, _)| (entity, player.team)).collect();
        for &(entity, _) in &bots {
            world.entity_mut(entity).remove::<Bot>();
        }
        let ally = bots.iter().find(|(_, team)| *team == 0).unwrap().0;
        world.get_mut::<Transform>(ally).unwrap().translation = at + Vec3::X * 0.75;
        ally
    };
    let damage = |app: &mut App| {
        app.world_mut().run_system_once(
            |mut local: Query<(&mut Player, &mut Health), With<LocalPlayer>>, mut state: ResMut<MatchState>, mut fx: EventWriter<FxEvent>| {
                let (mut player, mut health) = local.single_mut().unwrap();
                player.protect = 0.0;
                oz_sim::player::damage_player(&mut health, &mut player, 130.0, Some(("ENEMY", 1, 1)), &mut state, &mut fx)
            },
        ).unwrap()
    };
    assert!(!damage(&mut app));
    let state = app.world().resource::<MatchState>();
    assert!(state.is_downed(0));
    assert_eq!(state.scores, [0, 0]);

    app.world_mut().get_mut::<PlayerInput>(ally).unwrap().interact = true;
    run_for(&mut app, 3.5);
    assert!(!app.world().resource::<MatchState>().is_downed(0));
    assert_eq!(app.world().resource::<MatchState>().scores, [0, 0]);
    assert!(damage(&mut app), "a revived player cannot be downed again in the same life");
    assert_eq!(app.world().resource::<MatchState>().scores, [0, 1]);
}

#[test]
fn a_downed_guest_can_give_up_and_credits_the_original_attacker() {
    use bevy::ecs::system::RunSystemOnce;

    let (mut host, mut client) = (app(), app());
    let mut rules = deathmatch_rules(9);
    rules.team_revives = true;
    rules.no_bots = true;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    net::join(&mut client.world_mut().commands(), &addr, "GUEST");
    client.world_mut().flush();
    pump(&mut host, &mut client, "the guest joins", |_, client| {
        *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active
    });
    let (guest, _, team) = local_player(&mut client);
    assert_eq!(team, 1);
    client.world_mut().send_event(CommandEvent { player: guest, command: PlayerCommand::Lobby(LobbyAction::SwitchTeam) });
    pump(&mut host, &mut client, "the guest joins the host's team", |_, client| local_player(client).2 == 0);
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, "the match starts", |host, client| phase(host) == Phase::Live && phase(client) == Phase::Live);

    host.world_mut().run_system_once(
        |mut guests: Query<(&mut Player, &mut Health), Without<LocalPlayer>>, mut state: ResMut<MatchState>, mut fx: EventWriter<FxEvent>| {
            let (mut player, mut health) = guests.single_mut().unwrap();
            player.protect = 0.0;
            assert!(!oz_sim::player::damage_player(&mut health, &mut player, 200.0, Some(("OPPONENT", 1, 200)), &mut state, &mut fx));
        },
    ).unwrap();
    pump(&mut host, &mut client, "the guest receives their incapacitation", |_, client| {
        client.world().resource::<MatchState>().is_downed(guest)
    });
    client.world_mut().send_event(CommandEvent { player: guest, command: PlayerCommand::GiveUp });
    pump(&mut host, &mut client, "the guest confirms death", |host, client| {
        host.world().resource::<MatchState>().scores == [0, 1]
            && !client.world().resource::<MatchState>().is_downed(guest)
    });
}

#[test]
fn a_guest_receives_fire_ignition_spread_and_expiry() {
    use oz_core::{collide::{Aabb, StaticWorld}, material::Material};
    use std::sync::Arc;

    let (mut host, mut client) = (app(), app());
    let mut rules = deathmatch_rules(9);
    rules.no_bots = true;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    net::join(&mut client.world_mut().commands(), &addr, "GUEST");
    client.world_mut().flush();
    pump(&mut host, &mut client, "the guest joins", |_, client| {
        *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active
    });
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, "the match starts", |host, client| phase(host) == Phase::Live && phase(client) == Phase::Live);

    let map = host.world().resource::<Map>().0.clone();
    let firing_point = map.ground(0.0, 0.0);
    let wall = firing_point + Vec3::new(0.0, 1.1, -4.0);
    let mut statics = StaticWorld::new(map.recipe.half_extent);
    statics.add_surface(Aabb::new(wall, Vec3::new(0.5, 1.2, 0.09)), Material::Wood);
    statics.add_surface(Aabb::new(wall + Vec3::X * 1.55, Vec3::new(0.3, 1.2, 0.09)), Material::Wood);
    {
        let world = host.world_mut();
        world.insert_resource(Statics(Arc::new(statics)));
        let mut local = world.query_filtered::<(&mut Transform, &mut PlayerInput, &mut Arsenal, &mut Player), With<LocalPlayer>>();
        let (mut transform, mut input, mut arsenal, mut player) = local.single_mut(world).unwrap();
        transform.translation = firing_point;
        input.yaw = 0.0;
        input.pitch = 0.0;
        input.buttons = buttons::FIRE | buttons::AIM;
        player.protect = 0.0;
        let current = arsenal.current as usize;
        input.weapon = arsenal.current;
        arsenal.weapons[current].equipped[slot::AMMO] = 3;
    }
    pump(&mut host, &mut client, "the wooden wall ignites", |_, client| client.world().resource::<MatchState>().fires.len() == 1);
    {
        let world = host.world_mut();
        let mut local = world.query_filtered::<(&mut Transform, &mut PlayerInput), With<LocalPlayer>>();
        let (mut transform, mut input) = local.single_mut(world).unwrap();
        input.buttons = 0;
        transform.translation = map.ground(0.0, -3.55);
    }
    pump(&mut host, &mut client, "the host catches fire and takes damage", |host, client| {
        let world = host.world_mut();
        let health = world.query_filtered::<&Health, With<LocalPlayer>>().single(world).unwrap();
        health.hp < health.max && client.world().resource::<MatchState>().burning_players.contains(&0)
    });
    let mut burn_events = host.world().resource::<Events<FxEvent>>().get_cursor_current();
    {
        let world = host.world_mut();
        world.query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(world).unwrap().translation = firing_point;
    }
    let health = |app: &mut App| {
        let world = app.world_mut();
        world.query_filtered::<&Health, With<LocalPlayer>>().single(world).unwrap().hp
    };
    let hp_at_ignition = health(&mut host);
    for _ in 0..10 {
        host.update();
        client.update();
        assert!(!burn_events.read(host.world().resource::<Events<FxEvent>>()).any(|event| {
            matches!(event, FxEvent::Hurt { player: 0, .. })
        }), "burn ticks must not trigger the shot reaction");
    }
    assert!(health(&mut host) < hp_at_ignition, "the relocated host still takes burn damage");
    pump(&mut host, &mut client, "the fire reaches the next wooden surface", |_, client| client.world().resource::<MatchState>().fires.len() == 2);
    pump(&mut host, &mut client, "the fires and player burn expire", |_, client| {
        let state = client.world().resource::<MatchState>();
        state.fires.is_empty() && state.burning_players.is_empty()
    });
}

#[test]
fn one_private_lobby_can_play_horde_and_return_to_versus() {
    use oz_core::worldgen::{Biome, Layout, Weather, WorldRecipe};

    let (mut host, mut client) = (app(), app());
    let mut rules = deathmatch_rules(9);
    rules.lobby_all_modes = true;
    rules.no_bots = true;
    rules.recipe = WorldRecipe::preset(Layout::Shipyard, Biome::IronShoals, Weather::Clear);
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    let epoch = link.epoch;
    let host_world = host.world().resource::<Map>().0.clone();
    net::join(&mut client.world_mut().commands(), &addr, "GUEST");
    client.world_mut().flush();
    pump(&mut host, &mut client, "the guest joins Shipyard", |_, client| {
        *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active && phase(client) == Phase::Lobby
    });
    let guest = local_player(&mut client).0;
    let selected = |app: &App| app.world().resource::<MatchState>().selected_rules(app.world().resource::<Rules>()).clone();
    lobby(&mut host, LobbyAction::Mode(-1));
    pump(&mut host, &mut client, "both sides see the Horde choice", |host, client| {
        selected(host).horde && selected(client).horde && phase(client) == Phase::Lobby && local_player(client).2 == 0
    });
    assert_eq!(local_player(&mut client).0, guest);
    lobby(&mut host, LobbyAction::Map(1));
    pump(&mut host, &mut client, "the host switches Horde maps", |host, client| {
        selected(host).recipe.layout == Layout::Blackfen && selected(client).recipe.layout == Layout::Blackfen && phase(client) == Phase::Lobby
    });
    for _ in 0..300 {
        host.update();
        client.update();
    }
    assert_eq!(host.world().resource::<MatchState>().horde.round, 0, "the lobby does not start waves");
    assert_eq!(rules_of(&host).recipe.layout, Layout::Shipyard);
    assert_eq!(rules_of(&client).recipe.layout, Layout::Shipyard);
    assert!(std::sync::Arc::ptr_eq(&host_world, &host.world().resource::<Map>().0), "editing settings rebuilt the host world");
    assert!(matches!(host.world().resource::<NetLink>(), NetLink::Host(link) if link.epoch == epoch), "editing settings reloaded the lobby");
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, "the Horde match starts on both sides", |host, client| {
        phase(host) == Phase::Night && phase(client) == Phase::Night
    });
    assert_eq!(rules_of(&host).recipe.layout, Layout::Blackfen);
    assert_eq!(rules_of(&client).recipe.layout, Layout::Blackfen);
    assert!(matches!(host.world().resource::<NetLink>(), NetLink::Host(link) if link.epoch == epoch.wrapping_add(1)), "starting a different mode loaded once");
    let ready = PlayerCommand::Mode(oz_sim::zombies::act::READY);
    host.world_mut().send_event(CommandEvent { player: 0, command: ready.clone() });
    pump(&mut host, &mut client, "a guest sees the host readied up", |_, client| {
        client.world().resource::<MatchState>().horde.survivor(0).is_some_and(|seat| seat.ready)
    });
    assert!(host.world().resource::<MatchState>().horde.rest > oz_sim::zombies::READY_COUNTDOWN, "one vote cannot rush the squad");
    client.world_mut().send_event(CommandEvent { player: guest, command: ready });
    pump(&mut host, &mut client, "both players see the shortened countdown", |host, client| {
        [host, client].into_iter().all(|app| {
            let horde = &app.world().resource::<MatchState>().horde;
            horde.survivor(guest).is_some_and(|s| s.ready) && horde.rest <= oz_sim::zombies::READY_COUNTDOWN
        })
    });
    pump(&mut host, &mut client, "the readiness votes reset when the wave begins", |host, client| {
        [host, client].into_iter().all(|app| {
            let horde = &app.world().resource::<MatchState>().horde;
            horde.round == 1 && horde.survivors.iter().all(|s| !s.ready)
        })
    });
    lobby(&mut host, LobbyAction::ReturnToLobby);
    pump(&mut host, &mut client, "the Horde match returns everyone to the lobby", |host, client| {
        phase(host) == Phase::Lobby && phase(client) == Phase::Lobby && rules_of(client).recipe.layout == Layout::Shipyard
    });
    lobby(&mut host, LobbyAction::Mode(1));
    pump(&mut host, &mut client, "Shipyard and the original guest seat are restored", |host, client| {
        selected(host).recipe.layout == Layout::Shipyard && selected(client).recipe.layout == Layout::Shipyard
            && phase(client) == Phase::Lobby && local_player(client) == (guest, "GUEST".to_string(), 1)
    });
    assert_eq!(rules_of(&host).recipe.layout, Layout::Shipyard);
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, "both sides start a versus match on Shipyard", |host, client| {
        phase(host) == Phase::Live && phase(client) == Phase::Live
            && rules_of(host).recipe.layout == Layout::Shipyard && rules_of(client).recipe.layout == Layout::Shipyard
    });
}

/// Runs host and guest together until `done` holds (or fails after 30 s).
fn pump(host: &mut App, client: &mut App, what: &str, mut done: impl FnMut(&mut App, &mut App) -> bool) {
    let started = Instant::now();
    loop {
        host.update();
        client.update();
        std::thread::sleep(Duration::from_millis(1));
        if done(host, client) {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(30), "timed out waiting for: {what}");
    }
}

#[test]
fn the_host_applies_the_guests_reload_preference_and_replicates_the_result() {
    let (mut host, mut guest) = (app(), app());
    let mut rules = deathmatch_rules(25);
    rules.no_bots = true;
    rules.team_size = 1;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    net::join(&mut guest.world_mut().commands(), &addr, "GUEST");
    guest.world_mut().flush();
    pump(&mut host, &mut guest, "the guest joins", |_, guest| {
        *guest.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active
    });
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut guest, "the match starts", |host, guest| phase(host) == Phase::Live && phase(guest) == Phase::Live);

    let id = local_player(&mut guest).0;
    let guest_world = guest.world_mut();
    let local = guest_world.query_filtered::<Entity, With<LocalPlayer>>().single(guest_world).unwrap();
    let host_world = host.world_mut();
    let remote = host_world.query::<(Entity, &Player)>().iter(host_world).find_map(|(entity, player)| (player.id == id).then_some(entity)).unwrap();
    let weapon = oz_core::kit::gun::PISTOL;
    for mode in [ReloadMode::Manual, ReloadMode::OnTrigger, ReloadMode::OnEmpty] {
        let mut input = guest.world_mut().get_mut::<PlayerInput>(local).unwrap();
        input.weapon = weapon as u8;
        input.buttons = 0;
        input.reload_mode = mode;
        pump(&mut host, &mut guest, "the host receives the guest's preference", |host, _| {
            let arsenal = host.world().get::<Arsenal>(remote).unwrap();
            let input = host.world().get::<PlayerInput>(remote).unwrap();
            input.reload_mode == mode && input.buttons == 0 && arsenal.current == weapon as u8 && arsenal.cooldown <= 0.0
        });
        let mut arsenal = host.world_mut().get_mut::<Arsenal>(remote).unwrap();
        arsenal.weapons[weapon].ammo = 1;
        let shots_before = arsenal.shots;
        guest.world_mut().get_mut::<PlayerInput>(local).unwrap().buttons = buttons::FIRE;
        pump(&mut host, &mut guest, "the last shot and its reload state replicate", |_, guest| {
            guest.world().get::<Arsenal>(local).unwrap().shots == shots_before + 1
        });
        let state = guest.world().get::<Arsenal>(local).unwrap();
        assert_eq!(state.weapons[weapon].ammo, 0);
        assert_eq!(state.reload > 0.0, mode == ReloadMode::OnEmpty);

        if mode == ReloadMode::OnTrigger {
            guest.world_mut().get_mut::<PlayerInput>(local).unwrap().buttons = 0;
            pump(&mut host, &mut guest, "the trigger is released", |host, _| !host.world().get::<Arsenal>(remote).unwrap().trigger);
            guest.world_mut().get_mut::<PlayerInput>(local).unwrap().buttons = buttons::FIRE;
        } else if mode == ReloadMode::Manual {
            guest.world_mut().get_mut::<PlayerInput>(local).unwrap().buttons |= buttons::RELOAD;
        }
        pump(&mut host, &mut guest, "the guest receives the reload progress", |_, guest| guest.world().get::<Arsenal>(local).unwrap().reload > 0.0);
        pump(&mut host, &mut guest, "the guest receives the filled magazine", |_, guest| {
            let arsenal = guest.world().get::<Arsenal>(local).unwrap();
            arsenal.reload == 0.0 && arsenal.weapons[weapon].ammo > 0
        });
        assert_eq!(host.world().get::<Arsenal>(remote).unwrap().shots, shots_before + 1);
    }
}

#[test]
fn muzzle_flash_and_report_replicate_independently() {
    let (mut host, mut guest) = (app(), app());
    let mut rules = deathmatch_rules(26);
    rules.no_bots = true;
    rules.team_size = 1;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let address = link.host.local_addr().unwrap().to_string();
    net::join(&mut guest.world_mut().commands(), &address, "GUEST");
    guest.world_mut().flush();
    pump(&mut host, &mut guest, "the guest joins", |_, guest| {
        *guest.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active
    });
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut guest, "the match starts", |host, guest| phase(host) == Phase::Live && phase(guest) == Phase::Live);

    let world = host.world_mut();
    let shooter = world.query_filtered::<Entity, With<LocalPlayer>>().single(world).unwrap();
    let weapon = oz_core::kit::gun::CARBINE;
    let muzzle = oz_core::arsenal::slot::MUZZLE;
    let parts: Vec<_> = world.resource::<Content>().attachments[muzzle].iter().map(|part| part.name).collect();
    let sound = world.resource::<Content>().weapons[weapon].sound;
    let mut input = world.get_mut::<PlayerInput>(shooter).unwrap();
    input.weapon = weapon as u8;
    input.pitch = 1.3;

    for (part, size, quiet) in [("NONE", 100, false), ("FLASH HIDER", 25, false), ("SUPPRESSOR", 0, true)] {
        host.world_mut().get_mut::<PlayerInput>(shooter).unwrap().buttons = 0;
        pump(&mut host, &mut guest, "the weapon is ready to fire", |host, _| {
            let arsenal = host.world().get::<Arsenal>(shooter).unwrap();
            arsenal.current == weapon as u8 && arsenal.cooldown == 0.0 && !arsenal.trigger
        });
        let mut arsenal = host.world_mut().get_mut::<Arsenal>(shooter).unwrap();
        arsenal.weapons[weapon].equipped[muzzle] = parts.iter().position(|&name| name == part).unwrap() as u8;
        arsenal.loud = 0.0;
        let mut events = guest.world().resource::<Events<FxEvent>>().get_cursor_current();
        host.world_mut().get_mut::<PlayerInput>(shooter).unwrap().buttons = buttons::FIRE;
        host.update();
        host.world_mut().get_mut::<PlayerInput>(shooter).unwrap().buttons = 0;
        pump(&mut host, &mut guest, "the guest receives the shot", |_, guest| {
            events.read(guest.world().resource::<Events<FxEvent>>()).any(|event| {
                if let FxEvent::Shot { by: 0, muzzle_flash, quiet: silent, sound: shot_sound, .. } = event {
                    assert_eq!((*muzzle_flash, *silent, *shot_sound), (size, quiet, sound));
                    true
                } else {
                    false
                }
            })
        });
        assert_eq!(host.world().get::<Arsenal>(shooter).unwrap().loud > 0.0, !quiet);
    }
}

fn names(app: &App) -> Vec<String> {
    app.world().resource::<MatchState>().roster.iter().filter(|r| !r.bot).map(|r| r.name.clone()).collect()
}

/// Host and guest are both in the same lobby: same rules and world, the guest still
/// connected, every player on both machines, and nobody still loading in.
fn together_in_the_lobby(host: &mut App, client: &mut App) -> bool {
    *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active
        && matches!(client.world().resource::<NetLink>(), NetLink::Client(_))
        && rules_of(host).pvp
        && rules_of(client) == rules_of(host)
        && client.world().resource::<Map>().recipe == host.world().resource::<Map>().recipe
        && phase(host) == Phase::Lobby
        && phase(client) == Phase::Lobby
        && count_players(client) == count_players(host)
        && host.world().resource::<MatchState>().roster.iter().all(|r| !r.loading)
}

/// Each human's team as the host has it, and as the guest sees it.
fn human_teams(app: &App) -> Vec<(u8, u8)> {
    app.world().resource::<MatchState>().roster.iter().filter(|r| !r.bot).map(|r| (r.id, r.team)).collect()
}

#[test]
fn host_and_guest_play_match_after_match_and_always_come_back_to_the_same_lobby() {
    let (mut host, mut client) = (app(), app());
    let mut rules = deathmatch_rules(41);
    rules.team_size = 2;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    let world = client.world_mut();
    net::join(&mut world.commands(), &addr, "guest");
    world.flush();
    pump(&mut host, &mut client, "the guest joins", |host, client| {
        *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active && count_players(client) == 4 && names(host).contains(&"GUEST".to_string())
    });
    let (guest, ..) = local_player(&mut client);
    let lobby_rules = rules_of(&host);

    // Match 1, team deathmatch: guests cannot start it, the host can, and ends it early.
    client.world_mut().send_event(CommandEvent { player: guest, command: PlayerCommand::Lobby(LobbyAction::Start) });
    pump(&mut host, &mut client, "a guest's START reaches the host", |_, _| true);
    for _ in 0..30 {
        host.update();
        client.update();
    }
    assert_eq!(host.world().resource::<MatchState>().countdown, 0.0, "only the host starts the match");
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, "match 1 starts for both", |host, client| phase(host) == Phase::Live && phase(client) == Phase::Live);
    lobby(&mut host, LobbyAction::EndMatch);
    pump(&mut host, &mut client, "the host ends match 1: both back in the lobby", together_in_the_lobby);
    assert_eq!(rules_of(&host), lobby_rules, "the same lobby");
    assert_eq!(human_teams(&host), vec![(0, 0), (guest, 1)], "on their two teams");
    assert_eq!(local_player(&mut client).0, guest, "the guest keeps their seat");

    // Match 2, horde: picking it gathers every human on the squad, on both machines.
    lobby(&mut host, LobbyAction::Mode(-1));
    pump(&mut host, &mut client, "the co-op pick gathers the squad", |host, client| {
        human_teams(host) == vec![(0, 0), (guest, 0)] && human_teams(client) == human_teams(host) && client.world().resource::<MatchState>().next_mode == 6
    });
    pump(&mut host, &mut client, "the pick settles", |host, _| host.world().resource::<MatchState>().change_in <= 0.0);
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, "the horde starts for both", |host, client| {
        rules_of(host).horde && rules_of(client) == rules_of(host) && *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active && count_players(client) == count_players(host)
    });
    assert_eq!(local_player(&mut client).2, 0);
    // The squad is overrun: after the results both are back in the lobby, horde still picked.
    host.world_mut().resource_mut::<MatchState>().phase = Phase::Lost;
    pump(&mut host, &mut client, "both come back from the horde", together_in_the_lobby);
    assert_eq!(rules_of(&host), lobby_rules);
    assert_eq!(client.world().resource::<MatchState>().next_mode, 6, "the lobby still shows horde");
    assert_eq!(human_teams(&host), vec![(0, 0), (guest, 0)], "the squad stays together for another go");

    // Match 3, back to versus: the teams are dealt out again, and it ends on its own.
    lobby(&mut host, LobbyAction::Mode(1));
    pump(&mut host, &mut client, "versus deals the humans out to both teams", |host, client| {
        human_teams(host) == vec![(0, 0), (guest, 1)] && human_teams(client) == human_teams(host) && client.world().resource::<MatchState>().next_mode == 0
    });
    pump(&mut host, &mut client, "the pick settles", |host, _| host.world().resource::<MatchState>().change_in <= 0.0);
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, "match 3 starts for both", |host, client| phase(host) == Phase::Live && phase(client) == Phase::Live);
    {
        let mut state = host.world_mut().resource_mut::<MatchState>();
        state.phase = Phase::Won;
        state.winner = 1;
        state.timer = 0.5;
    }
    pump(&mut host, &mut client, "after the results both are back in the lobby", together_in_the_lobby);
    assert_eq!(rules_of(&host), lobby_rules);
    assert_eq!(human_teams(&host), vec![(0, 0), (guest, 1)]);

    // And a fourth: a different mode again (terrorist hunt), started straight away.
    step_mode(&mut host, -5);
    pump(&mut host, &mut client, "both reload on the hunt", |host, client| rules_of(host).hunt && together_in_the_lobby(host, client));
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, "the hunt starts for both", |host, client| phase(host) == Phase::Live && phase(client) == Phase::Live);
    lobby(&mut host, LobbyAction::EndMatch);
    pump(&mut host, &mut client, "and back once more", |host, client| rules_of(host).hunt && together_in_the_lobby(host, client));
    assert!(matches!(client.world().resource::<NetLink>(), NetLink::Client(_)), "the guest was never dropped");
}

#[test]
fn reliable_updates_following_a_relaunch_survive_the_transition() {
    let (mut host, mut client) = (app(), app());
    start(&mut host, net::host_setup(deathmatch_rules(15), "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    let old_epoch = link.epoch;
    net::join(&mut client.world_mut().commands(), &addr, "GUEST");
    client.world_mut().flush();
    pump(&mut host, &mut client, "the guest joins", |_, client| {
        *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active
    });

    // The guest has yet to poll for the relaunch. Queue a reliable effect in the new match.
    lobby(&mut host, LobbyAction::NewMap);
    run_for(&mut host, 2.0);
    let NetLink::Host(link) = &mut *host.world_mut().resource_mut::<NetLink>() else { panic!("not hosting") };
    assert_ne!(old_epoch, link.epoch);
    link.host.broadcast(&net::S2C::Fx {
        epoch: link.epoch,
        effects: vec![FxEvent::Chat { name: "HOST".into(), text: "NEW LOBBY".into() }],
    });
    link.host.flush();
    let mut cursor = client.world().resource::<Events<FxEvent>>().get_cursor_current();
    pump(&mut host, &mut client, "reliable effect arrives after the new world loads", |host, client| {
        if cursor.read(client.world().resource::<Events<FxEvent>>()).any(|event| {
            matches!(event, FxEvent::Chat { text, .. } if text == "NEW LOBBY")
        }) {
            assert_eq!(rules_of(client), rules_of(host));
            return true;
        }
        false
    });
}

#[test]
fn team_signals_go_to_teammates_only() {
    use oz_sim::comms::Signal;
    let (mut host, mut enemy, mut ally) = (app(), app(), app());
    let mut rules = deathmatch_rules(15);
    rules.team_size = 2;
    rules.no_bots = true;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    net::join(&mut enemy.world_mut().commands(), &addr, "ENEMY");
    enemy.world_mut().flush();
    pump(&mut host, &mut enemy, "the opposing guest joins", |_, guest| {
        *guest.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active
    });
    assert_eq!(local_player(&mut enemy).2, 1);
    net::join(&mut ally.world_mut().commands(), &addr, "ALLY");
    ally.world_mut().flush();
    pump(&mut host, &mut ally, "the teammate joins", |_, guest| {
        *guest.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active
    });
    assert_eq!(local_player(&mut ally).2, 0);

    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut ally, "the match starts", |host, ally| phase(host) == Phase::Live && phase(ally) == Phase::Live);
    let mut ally_events = ally.world().resource::<Events<FxEvent>>().get_cursor_current();
    let mut enemy_events = enemy.world().resource::<Events<FxEvent>>().get_cursor_current();
    host.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::Signal(Signal::Ping) });
    pump(&mut host, &mut ally, "the teammate receives the ping", |_, ally| {
        ally_events.read(ally.world().resource::<Events<FxEvent>>()).any(|event| {
            matches!(event, FxEvent::TeamSignal { team: 0, by: 0, signal: Signal::Ping, at } if at.is_finite())
        })
    });
    host.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::Chat("everyone gets this".into()) });
    pump(&mut host, &mut enemy, "the opponent receives public chat", |_, enemy| {
        let mut chat = false;
        for event in enemy_events.read(enemy.world().resource::<Events<FxEvent>>()) {
            assert!(!matches!(event, FxEvent::TeamSignal { .. }));
            chat |= matches!(event, FxEvent::Chat { text, .. } if text == "EVERYONE GETS THIS");
        }
        chat
    });
}

#[test]
fn host_and_guest_change_maps_modes_and_names_together() {
    use oz_core::worldgen::Layout;
    let (mut host, mut client) = (app(), app());
    let mut rules = deathmatch_rules(15);
    rules.team_size = 2;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    let world = client.world_mut();
    net::join(&mut world.commands(), &addr, "guest");
    world.flush();
    pump(&mut host, &mut client, "the guest joins", |host, client| {
        *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active && count_players(client) == 4 && names(host).contains(&"GUEST".to_string())
    });
    let (guest_id, _, guest_team) = local_player(&mut client);
    assert_eq!(guest_team, 1);

    // Names: cleaned up, made unique, and shown to everyone.
    client.world_mut().send_event(CommandEvent { player: guest_id, command: PlayerCommand::Rename("  ace   pilot ".into()) });
    pump(&mut host, &mut client, "the rename reaches everyone", |host, client| names(host).contains(&"ACE PILOT".to_string()) && names(client).contains(&"ACE PILOT".to_string()));
    client.world_mut().send_event(CommandEvent { player: guest_id, command: PlayerCommand::Rename("host".into()) });
    pump(&mut host, &mut client, "a taken name gets a number", |host, client| names(host).contains(&"HOST2".to_string()) && local_player(client).1 == "HOST2");

    // A setting that needs no new world reaches the guest as it changes.
    lobby(&mut host, LobbyAction::ScoreLimit(1));
    lobby(&mut host, LobbyAction::TimeLimit(1));
    pump(&mut host, &mut client, "the guest sees the new limits", |host, client| rules_of(client) == rules_of(host) && rules_of(client).time_limit > 0.0);

    // The space station: both machines build it, and everyone keeps their seat.
    lobby(&mut host, LobbyAction::MapSize(-1));
    lobby(&mut host, LobbyAction::MapKind);
    lobby(&mut host, LobbyAction::Map(1));
    pump(&mut host, &mut client, "both rebuild on the new map", |host, client| {
        let (h, c) = (host.world().resource::<Map>().recipe, client.world().resource::<Map>().recipe);
        h.layout == Layout::SpaceStation && c == h && *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active && count_players(client) == 4 && client.world().resource::<MatchState>().phase == Phase::Lobby
    });
    assert_eq!(rules_of(&client), rules_of(&host));
    assert_eq!(local_player(&mut client), (guest_id, "HOST2".to_string(), guest_team));
    assert_eq!(local_player(&mut host).1, "HOST");
    assert!(names(&host).contains(&"HOST2".to_string()));
    assert!(matches!(client.world().resource::<NetLink>(), NetLink::Client(_)), "the guest stays connected");

    // A command queued before the map change must not affect the new lobby.
    if let NetLink::Client(link) = &mut *client.world_mut().resource_mut::<NetLink>() {
        let previous = link.epoch.wrapping_sub(1);
        for (epoch, message) in [(previous, "previous match"), (link.epoch, "current match")] {
            link.client.send(&net::C2S::Command { epoch, command: PlayerCommand::Chat(message.into()) });
        }
        link.client.flush();
    }
    if let NetLink::Host(link) = &mut *host.world_mut().resource_mut::<NetLink>() {
        link.host.broadcast(&net::S2C::Fx {
            epoch: link.epoch.wrapping_sub(1),
            effects: vec![FxEvent::Chat { name: "HOST".into(), text: "PREVIOUS EFFECT".into() }],
        });
        link.host.flush();
    }
    let mut effects = client.world().resource::<Events<FxEvent>>().get_cursor_current();
    pump(&mut host, &mut client, "only current match chat reaches the guest", |_, client| {
        let mut current_received = false;
        for event in effects.read(client.world().resource::<Events<FxEvent>>()) {
            if let FxEvent::Chat { text, .. } = event {
                assert_ne!(text, "PREVIOUS MATCH");
                assert_ne!(text, "PREVIOUS EFFECT");
                current_received |= text == "CURRENT MATCH";
            }
        }
        current_received
    });

    // Terrorist hunt: everyone keeps their seat while the game reuses the same map.
    let host_map = host.world().resource::<Map>().0.clone();
    let client_map = client.world().resource::<Map>().0.clone();
    step_mode(&mut host, -5);
    pump(&mut host, &mut client, "both switch to the hunt", |host, client| {
        rules_of(host).hunt && rules_of(client) == rules_of(host) && client.world().resource::<Map>().recipe == host.world().resource::<Map>().recipe && local_player(client).2 == 0
    });
    pump(&mut host, &mut client, "the guest sees the hostiles", |host, client| {
        let squad = host.world().resource::<MatchState>().team_size;
        let hostiles = oz_sim::versus::hunt_hostiles(&rules_of(host), squad);
        teams(host)[0].0 == 2 && count_players(client) == count_players(host) && teams(host)[1].1 == hostiles
    });
    assert_eq!(client.world().resource::<Map>().recipe.layout, Layout::SpaceStation);
    assert!(std::sync::Arc::ptr_eq(&host_map, &host.world().resource::<Map>().0));
    assert!(std::sync::Arc::ptr_eq(&client_map, &client.world().resource::<Map>().0));

    // Guests edit their class in the lobby too, and the host applies it to them at once.
    let gear = host.world().resource::<Content>().gear.len() as u8 - 1;
    let loadout = Loadout { primary: oz_core::kit::gun::SHOTGUN as u8, secondary: oz_core::kit::gun::PISTOL as u8, perk: 1, gear, parts: None, streaks: [0; 3] };
    client.world_mut().send_event(CommandEvent { player: guest_id, command: PlayerCommand::Loadout(loadout) });
    pump(&mut host, &mut client, "the host applies the guest's class", |host, _| {
        let world = host.world_mut();
        world.query::<(&Player, &Arsenal)>().iter(world).any(|(p, a)| p.id == guest_id && p.perk == 1 && p.gear == gear && a.owns(oz_core::kit::gun::SHOTGUN))
    });

    // And the match starts for both.
    lobby(&mut host, LobbyAction::Start);
    pump(&mut host, &mut client, "the match starts for the guest", |_, client| client.world().resource::<MatchState>().phase == Phase::Live);
    // Only the host can end the match. The guest remains connected through the return.
    client.world_mut().send_event(CommandEvent { player: guest_id, command: PlayerCommand::Lobby(LobbyAction::ReturnToLobby) });
    client.world_mut().send_event(CommandEvent { player: guest_id, command: PlayerCommand::Chat("still playing".into()) });
    let mut events = host.world().resource::<Events<FxEvent>>().get_cursor_current();
    pump(&mut host, &mut client, "the guest cannot end the match", |host, _| {
        let events = events.read(host.world().resource::<Events<FxEvent>>());
        assert_eq!(phase(host), Phase::Live);
        events.into_iter().any(|event| matches!(event, FxEvent::Chat { text, .. } if text == "STILL PLAYING"))
    });
    lobby(&mut host, LobbyAction::ReturnToLobby);
    pump(&mut host, &mut client, "both return to the same lobby", |host, client| {
        phase(host) == Phase::Lobby && phase(client) == Phase::Lobby
            && *client.world().resource::<State<MatchPhase>>().get() == MatchPhase::Active
            && names(host).contains(&"HOST2".to_string())
    });
    assert_eq!(local_player(&mut client).0, guest_id);
}

#[test]
fn the_fallen_sometimes_drop_ammo_and_always_for_a_killer_running_dry() {
    use oz_sim::loot::{Loot, Pickup};
    let mut app = app();
    let mut rules = deathmatch_rules(8);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    assert_eq!(phase(&app), Phase::Live);
    let boxes = |app: &mut App| -> Vec<Entity> {
        let world = app.world_mut();
        world.query::<(Entity, &Pickup)>().iter(world).filter(|(_, p)| p.loot == Loot::Ammo).map(|(e, _)| e).collect()
    };
    let clear = |app: &mut App| {
        for e in boxes(app) {
            app.world_mut().despawn(e);
        }
    };
    // The victim: a bot, down (so it does not pick its own box up).
    let victim = {
        let world = app.world_mut();
        let (player, mut health) = world.query_filtered::<(&Player, &mut Health), With<Bot>>().iter_mut(world).next().unwrap();
        health.hp = 0.0;
        player.id
    };
    let set_reserve = |app: &mut App, reserve: u16| {
        let world = app.world_mut();
        let mut arsenal = world.query_filtered::<&mut Arsenal, With<LocalPlayer>>().single_mut(world).unwrap();
        for weapon in arsenal.weapons.iter_mut().filter(|w| w.owned) {
            weapon.reserve = reserve;
        }
    };
    let reserve = |app: &mut App| -> u16 {
        let world = app.world_mut();
        world.query_filtered::<&Arsenal, With<LocalPlayer>>().single(world).unwrap().weapons.iter().filter(|w| w.owned).map(|w| w.reserve).sum()
    };
    let world = app.world_mut();
    let me = world.query_filtered::<&Player, With<LocalPlayer>>().single(world).unwrap().id;
    let kill = |app: &mut App| {
        app.world_mut().send_event(FxEvent::Killed { victim, by: me, head: false, blast: false });
        app.update();
    };
    assert!(boxes(&mut app).is_empty(), "team deathmatch has no loot lying about");

    // A killer with plenty of ammo: only sometimes.
    set_reserve(&mut app, 200);
    let mut dropped = 0;
    for _ in 0..40 {
        clear(&mut app);
        kill(&mut app);
        dropped += boxes(&mut app).len();
    }
    assert!((3..=20).contains(&dropped), "{dropped} of 40 kills dropped ammo");

    // A killer running dry: every time, but never a carpet of boxes.
    clear(&mut app);
    set_reserve(&mut app, 0);
    for i in 0..10 {
        kill(&mut app);
        assert_eq!(boxes(&mut app).len(), (i + 1).min(6), "a kill by someone out of ammo drops a box, up to six at once");
    }
    // Walking over one takes it.
    let first = boxes(&mut app)[0];
    let at = app.world().get::<Transform>(first).unwrap().translation;
    let empty = reserve(&mut app);
    let world = app.world_mut();
    world.query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(world).unwrap().translation = at;
    app.update();
    assert!(reserve(&mut app) > empty, "walking over the box should have refilled the guns");
    assert!(boxes(&mut app).len() < 6, "the box should be gone once taken");
}

/// Starts a 1v1 offline match and runs it into live play.
fn live_match(seed: u64) -> App {
    let mut app = app();
    let mut rules = deathmatch_rules(seed);
    rules.team_size = 1;
    start(&mut app, MatchSetup::offline(rules, "TEST"));
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    assert_eq!(phase(&app), Phase::Live);
    app
}

fn perk_index(app: &App, name: &str) -> u8 {
    let content = app.world().resource::<oz_sim::session::Content>();
    content.perks.iter().position(|p| p.name == name).unwrap_or_else(|| panic!("no perk {name}")) as u8
}

#[test]
fn new_killstreaks_sentry_drone_strike_emp_and_advanced_uav_work() {
    use oz_sim::killstreak::{Aircraft, Homing, Sentry, reward};
    let mut app = live_match(21);
    let call = |app: &mut App, id: u8| {
        app.world_mut().query_filtered::<&mut Player, With<LocalPlayer>>().single_mut(app.world_mut()).unwrap().rewards = [id, 0, 0];
        app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::UseStreak });
        app.update();
    };
    let me_at = |app: &mut App| app.world_mut().query_filtered::<&Transform, With<LocalPlayer>>().single(app.world()).unwrap().translation;
    // Hold the enemy bot still, in the open, where we want it, and make it mortal.
    let pin_bot = |app: &mut App, at: Vec3| {
        let world = app.world_mut();
        // We stay untouchable while the bot is a sitting duck: this is about our streaks.
        world.query_filtered::<&mut Player, With<LocalPlayer>>().single_mut(world).unwrap().protect = 99.0;
        let (mut transform, mut player, mut input) = world.query_filtered::<(&mut Transform, &mut Player, &mut PlayerInput), With<Bot>>().single_mut(world).unwrap();
        transform.translation = at;
        player.protect = 0.0;
        input.movement = Vec2::ZERO;
    };
    let bot_hp = |app: &mut App| app.world_mut().query_filtered::<(&Health, &Player), With<Bot>>().single(app.world()).map(|(h, p)| (h.hp, p.deaths)).unwrap();

    // Sentry gun: set down in front of us, it shoots the enemy standing in front of it.
    let here = me_at(&mut app);
    {
        let world = app.world_mut();
        world.query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(world).unwrap().yaw = 0.0;
    }
    call(&mut app, reward::SENTRY);
    let sentry_at = app.world_mut().query_filtered::<&Transform, With<Sentry>>().single(app.world()).expect("a sentry").translation;
    assert!(sentry_at.xz().distance(here.xz()) < 2.0, "the sentry went down where we stand");
    let team = app.world_mut().query::<&Aircraft>().iter(app.world()).find(|a| a.look == ShotLook::Sentry).map(|a| a.team);
    assert_eq!(team, Some(0));
    // (The bot shoots back at it: armour it, so later only our own EMP could take it down.)
    for mut craft in app.world_mut().query_filtered::<&mut Aircraft, With<Sentry>>().iter_mut(app.world_mut()) {
        craft.hp = 1.0e6;
    }
    let (hp_before, deaths_before) = bot_hp(&mut app);
    let target = Vec3::new(sentry_at.x, here.y, sentry_at.z - 6.0);
    for _ in 0..(4.0 / FRAME) as usize {
        pin_bot(&mut app, target);
        app.update();
    }
    let (hp_after, deaths_after) = bot_hp(&mut app);
    assert!(hp_after < hp_before || deaths_after > deaths_before, "the sentry never hit the bot standing in front of it");

    // EMP: the enemy goes dark, and anything of theirs in the air comes down.
    let plane = app.world_mut().spawn((MatchEntity, Aircraft { look: ShotLook::Drone, hp: 100.0, team: 1, owner: 200, radius: 1.0, hit_by: None }, Transform::from_xyz(0.0, 30.0, 0.0))).id();
    call(&mut app, reward::EMP);
    app.update();
    assert!(app.world().resource::<MatchState>().emp[1] > 15.0, "the EMP did not jam the other team");
    assert_eq!(app.world().resource::<MatchState>().emp[0], 0.0, "our own team stays online");
    assert!(app.world().get_entity(plane).is_err(), "the enemy aircraft survived the EMP");
    // Our own sentry is untouched by our EMP.
    assert_eq!(app.world_mut().query::<&Sentry>().iter(app.world()).count(), 1);

    // Advanced UAV: the whole map, Ghosts included, for forty seconds.
    call(&mut app, reward::ADVANCED_UAV);
    assert!(app.world().resource::<MatchState>().sweep[0] > 35.0);

    // Drone strike: dives on the enemy and blows up on them. Nothing else shoots at it.
    let sentries: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<Sentry>>().iter(app.world()).collect();
    for e in sentries {
        app.world_mut().despawn(e);
    }
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    let open = me_at(&mut app) + Vec3::new(8.0, 0.0, 0.0);
    pin_bot(&mut app, open);
    let (_, deaths_before) = bot_hp(&mut app);
    {
        let world = app.world_mut();
        world.query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(world).unwrap().yaw = -std::f32::consts::FRAC_PI_2;
        world.query_filtered::<&mut Health, With<Bot>>().single_mut(world).unwrap().hp = 100.0;
    }
    call(&mut app, reward::DRONE_STRIKE);
    let homing: Vec<Homing> = app.world_mut().query::<&Homing>().iter(app.world()).copied().collect();
    assert_eq!(homing.len(), 1, "no drone strike in the air");
    let bot_id = app.world_mut().query_filtered::<&Player, With<Bot>>().single(app.world()).unwrap().id;
    assert_eq!(homing[0].target, bot_id);
    let mut hit = false;
    for _ in 0..(8.0 / FRAME) as usize {
        pin_bot(&mut app, open);
        app.update();
        let (hp, deaths) = bot_hp(&mut app);
        if hp < 100.0 || deaths > deaths_before {
            hit = true;
            break;
        }
    }
    assert!(hit, "the drone strike never reached the bot");
}

#[test]
fn hardline_bandolier_and_the_other_new_perks_do_what_they_say() {
    use oz_sim::killstreak::reward;
    let mut app = live_match(8);
    let hardline = perk_index(&app, "HARDLINE");
    {
        let world = app.world_mut();
        world.query_filtered::<&mut Player, With<LocalPlayer>>().single_mut(world).unwrap().perk = hardline;
    }
    // Hardline: the UAV after two kills instead of three.
    for _ in 0..2 {
        app.world_mut().resource_mut::<MatchState>().credits.push(0);
        app.update();
    }
    let me = app.world_mut().query_filtered::<&Player, With<LocalPlayer>>().single(app.world()).unwrap().clone();
    assert_eq!((me.streak, me.rewards[0]), (2, reward::UAV));

    // Bandolier: one more piece of gear every life.
    let bandolier = perk_index(&app, "BANDOLIER");
    let count = app.world().resource::<oz_sim::session::Content>().gear[1].count;
    app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::Loadout(Loadout { primary: 2, secondary: 0, perk: bandolier, gear: 1, parts: None, streaks: [0; 3] }) });
    app.update();
    let me = app.world_mut().query_filtered::<&Player, With<LocalPlayer>>().single(app.world()).unwrap().clone();
    assert_eq!((me.perk, me.gear_left), (bandolier, count + 1));

    // Second Wind: health comes back sooner and faster.
    let content = app.world().resource::<oz_sim::session::Content>().clone();
    let mut plain = me.clone();
    plain.perk = 0;
    let mut winded = me.clone();
    winded.perk = perk_index(&app, "SECOND WIND");
    let (slow, fast) = (oz_sim::player::regen(&content, &plain), oz_sim::player::regen(&content, &winded));
    assert!(fast.0 < slow.0 && fast.1 > slow.1, "{slow:?} vs {fast:?}");
    // Dead Silence and Free Runner.
    assert!(oz_sim::player::footstep_volume(&content, perk_index(&app, "DEAD SILENCE")) < 0.5);
    assert_eq!(oz_sim::player::footstep_volume(&content, 0), 1.0);
    let mut runner = me.clone();
    runner.perk = perk_index(&app, "FREE RUNNER");
    assert!(oz_sim::player::climb_speed(&content, &runner) > 1.2);
    // Everyone's perk is on the roster, for radar and footsteps on every machine.
    assert_eq!(app.world().resource::<MatchState>().roster.iter().find(|r| r.id == 0).map(|r| r.perk), Some(bandolier));
    // Bots pick three different killstreaks.
    let picks: Vec<[u8; 3]> = app.world_mut().query_filtered::<&Player, With<Bot>>().iter(app.world()).map(|p| p.streaks).collect();
    assert!(!picks.is_empty());
    for streaks in picks {
        assert!(streaks.iter().all(|id| oz_sim::killstreak::def(*id).is_some()), "{streaks:?}");
        assert!(streaks[0] != streaks[1] && streaks[1] != streaks[2] && streaks[0] != streaks[2], "{streaks:?}");
    }
}

#[test]
fn a_door_swinging_onto_someone_never_traps_them() {
    use oz_sim::breakables::{body_overlaps, door, door_leaf};
    use oz_sim::player::BODY_RADIUS;
    let mut app = live_match(14);
    let map = app.world().resource::<Map>().0.clone();
    // A ground-floor door.
    let (index, spec) = map.doors.iter().enumerate().find(|(_, d)| (d.center.y - map.height(d.center.x, d.center.z)).abs() < 0.6).map(|(i, d)| (i, *d)).expect("a ground-floor door");
    let across = if spec.along_x { Vec3::Z } else { Vec3::X };
    let along = if spec.along_x { Vec3::X } else { Vec3::Z };
    let yaw_toward = |dir: Vec3| f32::atan2(-dir.x, -dir.z);
    let set_me = |app: &mut App, at: Vec3, yaw: f32, movement: Vec2| {
        let world = app.world_mut();
        let (mut transform, mut input) = world.query_filtered::<(&mut Transform, &mut PlayerInput), With<LocalPlayer>>().single_mut(world).unwrap();
        transform.translation = at;
        input.yaw = yaw;
        input.movement = movement;
    };
    let me_at = |app: &mut App| app.world_mut().query_filtered::<&Transform, With<LocalPlayer>>().single(app.world()).unwrap().translation;
    // Keep the bot well away.
    let far = map.team_spawns[1][0];
    let park_bot = |app: &mut App| {
        let world = app.world_mut();
        world.query_filtered::<&mut Transform, With<Bot>>().single_mut(world).unwrap().translation = Vec3::new(far.x, map.height(far.x, far.y), far.y);
    };

    // Stand right where the leaf lands when it swings to the +side, and have it swing there
    // anyway (somebody else threw it open): we are pushed clear, not stuck inside it.
    let (leaf, half) = door_leaf(&spec, door::OPEN);
    let standing = Vec3::new(leaf.x, spec.center.y, leaf.z) + along * 0.1;
    set_me(&mut app, standing, 0.0, Vec2::ZERO);
    park_bot(&mut app);
    app.world_mut().resource_mut::<MatchState>().doors[index] = door::OPEN;
    for _ in 0..10 {
        park_bot(&mut app);
        app.update();
    }
    let at = me_at(&mut app);
    assert!(!body_overlaps(at, 1.8, BODY_RADIUS, leaf, half), "still inside the open door at {at:?} (leaf {leaf:?} {half:?})");

    // Opened by us from the -side: it swings away from us, never into us.
    app.world_mut().resource_mut::<MatchState>().doors[index] = door::CLOSED;
    app.update();
    set_me(&mut app, spec.center - across * 0.9, yaw_toward(across), Vec2::ZERO);
    app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::Door(index as u16) });
    park_bot(&mut app);
    app.update();
    app.update();
    let status = app.world().resource::<MatchState>().doors[index];
    assert_eq!(status, door::OPEN, "pushed open away from the opener");
    let (leaf, half) = door_leaf(&spec, status);
    assert!(!body_overlaps(me_at(&mut app), 1.8, BODY_RADIUS, leaf, half));

    // Shut on ourselves standing in the doorway: pushed out to one side, free to move.
    set_me(&mut app, spec.center, yaw_toward(across), Vec2::ZERO);
    app.world_mut().resource_mut::<MatchState>().doors[index] = door::CLOSED;
    for _ in 0..10 {
        park_bot(&mut app);
        app.update();
    }
    let (closed, closed_half) = door_leaf(&spec, door::CLOSED);
    let at = me_at(&mut app);
    assert!(!body_overlaps(at, 1.8, BODY_RADIUS, closed, closed_half), "stuck in the closed door at {at:?}");

    // And with it open, we walk straight through the doorway.
    app.world_mut().resource_mut::<MatchState>().doors[index] = door::OPEN;
    app.update();
    set_me(&mut app, spec.center - across * 1.2, yaw_toward(across), Vec2::Y);
    for _ in 0..(1.6 / FRAME) as usize {
        park_bot(&mut app);
        let world = app.world_mut();
        world.query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(world).unwrap().movement = Vec2::Y;
        app.update();
    }
    let through = (me_at(&mut app) - spec.center).dot(across);
    assert!(through > 0.8, "did not get through the open door: {through:.2} m past it");
}

// Weapon roles, end to end in a live match: a real shooter, a real target and the real
// firing system (pellet rays, falloff, hit spheres, lag compensation, blasts).

/// A live 1v1 with the enemy bot frozen (no brain) so the test moves it.
fn duel() -> (App, Entity, Entity) {
    let mut app = app();
    let mut rules = deathmatch_rules(5);
    rules.team_size = 1;
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(MatchSetup::offline(rules, "TEST"));
    for _ in 0..4 {
        app.update();
    }
    app.world_mut().send_event(CommandEvent { player: 0, command: PlayerCommand::Lobby(LobbyAction::Start) });
    for _ in 0..(6.0 / FRAME) as usize {
        app.update();
    }
    assert_eq!(app.world().resource::<MatchState>().phase, Phase::Live);
    let world = app.world_mut();
    let target = world.query_filtered::<Entity, With<Bot>>().single(world).unwrap();
    world.entity_mut(target).remove::<Bot>();
    let me = world.query_filtered::<Entity, With<LocalPlayer>>().single(world).unwrap();
    (app, me, target)
}

/// An open, level sightline in the plaza: (shooter's feet, target's feet) `distance` apart.
fn sightline(app: &App, distance: f32) -> (Vec3, Vec3) {
    let statics = app.world().resource::<Statics>().clone();
    let map = app.world().resource::<Map>().clone();
    let clear = |a: Vec3, b: Vec3| statics.raycast(a, (b - a).normalize(), a.distance(b)).is_none();
    (-16..16)
        .flat_map(|x| (-16..16).map(move |z| (x as f32 * 1.5, z as f32 * 1.5)))
        .map(|(x, z)| (map.ground(x, z - distance), map.ground(x, z)))
        .find(|(s, t)| (t.y - s.y).abs() < 0.2 && [0.3, 1.0, 1.62].iter().all(|h| clear(*s + Vec3::Y * EYE, *t + Vec3::Y * *h)))
        .expect("an open sightline")
}

fn place(app: &mut App, entity: Entity, at: Vec3) {
    app.world_mut().get_mut::<Transform>(entity).unwrap().translation = at;
}

fn arm(app: &mut App, me: Entity, weapon: usize) {
    let world = app.world_mut();
    let defs = world.resource::<oz_sim::session::Content>().weapons.clone();
    let mut arsenal = world.get_mut::<Arsenal>(me).unwrap();
    oz_sim::weapons::grant_weapon(&mut arsenal, &defs, weapon);
    arsenal.current = weapon as u8;
    arsenal.reload = 0.0;
    world.get_mut::<PlayerInput>(me).unwrap().weapon = weapon as u8;
}

/// Resets the target to `hp`, aims from `from` at `aim`, pulls the trigger once and lets
/// `settle` seconds pass. Returns the target's health afterwards (0 or less is dead).
#[allow(clippy::too_many_arguments)]
fn shoot(app: &mut App, me: Entity, target: Entity, aim: Vec3, aiming: bool, hp: f32, view: Option<f32>, settle: f32) -> f32 {
    let world = app.world_mut();
    *world.get_mut::<Health>(target).unwrap() = Health { hp, max: hp };
    world.get_mut::<Player>(target).unwrap().protect = 0.0;
    world.get_mut::<Player>(target).unwrap().lost = 0;
    let eye = world.get::<Transform>(me).unwrap().translation + Vec3::Y * EYE;
    let to = aim - eye;
    match view {
        Some(t) => world.entity_mut(me).insert(oz_sim::lagcomp::ViewTime(t)),
        None => world.entity_mut(me).remove::<oz_sim::lagcomp::ViewTime>(),
    };
    let hold = if aiming { buttons::AIM } else { 0 };
    let mut input = world.get_mut::<PlayerInput>(me).unwrap();
    input.yaw = f32::atan2(-to.x, -to.z);
    input.pitch = (to.y / to.length()).asin();
    input.buttons = hold;
    let mut arsenal = world.get_mut::<Arsenal>(me).unwrap();
    arsenal.cooldown = 0.0;
    let current = arsenal.current as usize;
    arsenal.weapons[current].ammo = arsenal.weapons[current].ammo.max(2);
    app.update();
    app.world_mut().get_mut::<PlayerInput>(me).unwrap().buttons = hold | buttons::FIRE;
    app.update();
    app.world_mut().get_mut::<PlayerInput>(me).unwrap().buttons = hold;
    for _ in 0..((settle / FRAME) as usize).max(1) {
        app.update();
    }
    let hp = app.world().get::<Health>(target).unwrap().hp;
    // Back on its feet for the next shot.
    *app.world_mut().get_mut::<Health>(target).unwrap() = Health::full(100.0);
    hp
}

#[test]
fn a_pump_shotgun_one_shots_from_the_hip_across_a_room() {
    let (mut app, me, target) = duel();
    let (shooter, at) = sightline(&app, 6.0);
    place(&mut app, me, shooter);
    place(&mut app, target, at);
    arm(&mut app, me, oz_core::kit::gun::SHOTGUN);
    for _ in 0..4 {
        app.update();
    }
    for attempt in 0..8 {
        let left = shoot(&mut app, me, target, at + Vec3::Y * 1.05, false, 100.0, None, 0.1);
        assert!(left <= 0.0, "blast {attempt} at 6 m left the target on {left:.0}");
    }
}

#[test]
fn every_sniper_takes_a_head_off_in_one_shot_even_lag_compensated() {
    let (mut app, me, target) = duel();
    let (shooter, at) = sightline(&app, 10.0);
    place(&mut app, me, shooter);
    let defs = app.world().resource::<oz_sim::session::Content>().weapons.clone();
    for (index, def) in defs.iter().enumerate().filter(|(_, d)| d.class == oz_core::arsenal::GunClass::Sniper) {
        arm(&mut app, me, index);
        place(&mut app, target, at);
        for _ in 0..12 {
            app.update();
        }
        // Heavy armour, aimed down the sights at the head.
        let live = shoot(&mut app, me, target, at + Vec3::Y * 1.62, true, 150.0, None, 0.1);
        assert!(live <= 0.0, "{} headshot left {live:.0}", def.name);
        // A guest saw it here a moment ago; it has since stepped aside. The rewound shot lands.
        place(&mut app, target, at);
        for _ in 0..4 {
            app.update();
        }
        let seen = app.world().resource::<Time>().elapsed_secs();
        for _ in 0..4 {
            app.update();
        }
        place(&mut app, target, at + Vec3::X * 2.0);
        for _ in 0..3 {
            app.update();
        }
        let rewound = shoot(&mut app, me, target, at + Vec3::Y * 1.62, true, 150.0, Some(seen), 0.1);
        assert!(rewound <= 0.0, "{} lag-compensated headshot left {rewound:.0}", def.name);
    }
}

#[test]
fn a_grenade_at_their_feet_kills_and_the_blast_spares_the_shooter() {
    let (mut app, me, target) = duel();
    let (shooter, at) = sightline(&app, 12.0);
    place(&mut app, me, shooter);
    place(&mut app, target, at);
    arm(&mut app, me, oz_core::kit::gun::LAUNCHER);
    for _ in 0..10 {
        app.update();
    }
    // Into the ground a metre and a half short of them: the blast, not a direct hit, does it.
    let short = at + (shooter - at).normalize() * 1.5 + Vec3::Y * 0.4;
    let left = shoot(&mut app, me, target, short, true, 100.0, None, 1.0);
    assert!(left <= 0.0, "a grenade 1.5 m away left the target on {left:.0}");
    assert!(app.world().get::<Health>(me).unwrap().hp > 99.0, "the shooter is out of the blast");
}
