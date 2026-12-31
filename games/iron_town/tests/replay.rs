use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, deathmatch_rules};
use oz_sim::{comms::Signal, prelude::*, replay::{FORMAT_VERSION, HISTORY_SECONDS, Recorder}};
use std::{fs, path::{Path, PathBuf}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

fn archive_directory() -> PathBuf {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("iron-town-replay-{}-{stamp}", std::process::id()))
}

fn finished_archive(directory: &Path) -> PathBuf {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let found = fs::read_dir(directory).ok().into_iter().flatten().filter_map(Result::ok)
            .find(|entry| entry.path().extension().is_some_and(|suffix| suffix == "opnix-replay"));
        if let Some(found) = found {
            return found.path();
        }
        assert!(Instant::now() < deadline, "archive writer did not publish a finished file");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_match_archive_preserves_the_beginning_after_the_rolling_history_expires() {
    use oz_sim::replay::archive::{ARCHIVE_FORMAT_VERSION, ArchiveCapture, ArchiveReader, ArchiveTimeline, Packet, SceneFrame};

    let directory = archive_directory();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(ArchiveCapture::new(directory.clone()));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)));
    let mut rules = deathmatch_rules(12);
    rules.no_bots = true;
    rules.score_limit = 1;
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(MatchSetup::offline(rules, "ARCHIVE"));
    for _ in 0..4 {
        app.update();
    }
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Lobby(LobbyAction::Start) });
    while app.world().resource::<MatchState>().phase == Phase::Lobby {
        app.update();
        assert!(app.world().resource::<Time>().elapsed_secs() < 8.0);
    }
    let start = app.world().resource::<Time>().elapsed_secs();
    let early = FxEvent::Sound { sfx: Sfx::Horn, at: Some(Vec3::X) };
    app.world_mut().write_message(early.clone());
    app.world_mut().write_message(FxEvent::Chat { name: "ARCHIVE".into(), text: "TEAM MESSAGE".into() });
    for _ in 0..(30 * 14) {
        app.update();
    }
    let now = app.world().resource::<Time>().elapsed_secs();
    let rolling = app.world().resource::<Recorder>().clip(start, now).unwrap();
    assert!(rolling.frames()[0].time > start + 2.0);

    app.world_mut().resource_mut::<MatchState>().scores = [1, 0];
    app.update();
    assert_eq!(app.world().resource::<MatchState>().phase, Phase::Won);
    let file = finished_archive(&directory);
    let mut replay = ArchiveReader::open(&file).unwrap();
    assert_eq!(replay.header.format, ARCHIVE_FORMAT_VERSION);
    assert_eq!(replay.header.rules.recipe.seed, 12);
    let mut first_frame = None;
    let mut previous = start;
    let mut heard = false;
    let mut ended = false;
    while let Some(packet) = replay.next_packet().unwrap() {
        match packet {
            Packet::Frame(frame) | Packet::Scene(SceneFrame { frame, .. }) | Packet::Posed(SceneFrame { frame, .. }, _) => {
                first_frame.get_or_insert(frame.time);
                assert!(frame.time >= previous);
                previous = frame.time;
            }
            Packet::Events(events) => {
                heard |= events.iter().any(|event| event.event == early);
                assert!(events.iter().all(|event| !matches!(event.event, FxEvent::Chat { .. })));
            }
            Packet::End(phase) => {
                assert_eq!(phase, Phase::Won);
                ended = true;
            }
        }
    }
    assert!(first_frame.unwrap() <= start + 0.1 && previous >= now);
    assert!(heard && ended);
    drop(replay);
    let mut timeline = ArchiveTimeline::open(file).unwrap();
    let (first, last) = timeline.range();
    let final_index = timeline.frame_index(last);
    assert_eq!(timeline.phase, Phase::Won);
    assert_eq!(timeline.frame(final_index).unwrap().unwrap().frame.state.scores, [1, 0]);
    assert_eq!(timeline.frame(timeline.frame_index(first)).unwrap().unwrap().frame.state.scores, [0, 0]);
    assert!(timeline.events_between(first - 0.1, first + 0.3).unwrap().iter().any(|event| event.event == early));
    drop(timeline);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn horde_archives_keep_the_enemies_which_enter_the_match() {
    use oz_sim::{loot::{Loot, Pickup}, replay::archive::{ArchiveCapture, ArchiveTimeline}};

    let directory = archive_directory();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(ArchiveCapture::new(directory.clone()));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)));
    let mut rules = iron_town::horde_rules(12);
    rules.team_size = 1;
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(MatchSetup::offline(rules, "ARCHIVE"));
    let expected = loop {
        app.update();
        let world = app.world_mut();
        if let Some((id, mut enemy, health)) = world.query::<(&NetId, &mut Enemy, &Health)>().iter_mut(world).next() {
            // A lost arm, which the archive must keep (the pose is rewritten by the husk's brain).
            enemy.limbs = oz_sim::player::limb::LEFT_ARM;
            break (id.0, enemy.kind, health.max);
        }
        assert!(world.resource::<Time>().elapsed_secs() < 45.0, "no Horde enemy entered the match");
    };
    let pickup_id = u32::MAX - 16;
    let pickup = Pickup { loot: Loot::Ammo, life: None };
    let pickup_at = app.world().resource::<Map>().ground(13.0, -8.0);
    app.world_mut().spawn((NetId(pickup_id), pickup, Transform::from_translation(pickup_at)));
    for _ in 0..4 {
        app.update();
    }
    app.world_mut().resource_mut::<NextState<MatchPhase>>().set(MatchPhase::None);
    app.update();

    let mut timeline = ArchiveTimeline::open(finished_archive(&directory)).unwrap();
    let (first, last) = timeline.range();
    assert!(timeline.frame(timeline.frame_index(first)).unwrap().unwrap().enemies.is_empty());
    let scene = timeline.frame(timeline.frame_index(last)).unwrap().unwrap();
    let enemy = scene.enemies.iter().find(|enemy| enemy.id == expected.0).expect("the live enemy is recorded");
    assert_eq!((enemy.kind, enemy.health.max), (expected.1, expected.2));
    let index = scene.enemies.iter().position(|enemy| enemy.id == expected.0).unwrap();
    assert_eq!(scene.looks[index].limbs, oz_sim::player::limb::LEFT_ARM, "lost limbs are recorded");
    assert!(enemy.position.is_finite() && enemy.rotation.is_finite());
    let stored = scene.pickups.iter().find(|pickup| pickup.id == pickup_id).unwrap();
    assert_eq!((stored.pickup, stored.position), (pickup, pickup_at));
    drop(timeline);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn replay_records_equipped_state_and_keeps_clips_after_lobby_reset() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)));
    let mut rules = deathmatch_rules(11);
    rules.no_bots = true;
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(MatchSetup::offline(rules, "RECORDER"));
    for _ in 0..4 {
        app.update();
    }
    let lobby = |app: &mut App, action| {
        app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Lobby(action) });
        app.update();
    };
    lobby(&mut app, LobbyAction::Start);
    for _ in 0..(30 * 16) {
        app.update();
    }
    assert_eq!(app.world().resource::<MatchState>().phase, Phase::Live);
    let now = app.world().resource::<Time>().elapsed_secs();
    let history = app.world().resource::<Recorder>().clip(0.0, now).unwrap();
    assert!(history.frames().first().unwrap().time >= now - HISTORY_SECONDS - 0.05);
    assert!((170..=181).contains(&history.frames().len()));

    let (equipped, parts) = {
        let world = app.world_mut();
        let mut local = world.query_filtered::<(&mut Player, &mut PlayerInput, &Arsenal, &mut Transform), With<LocalPlayer>>();
        let (mut player, mut input, arsenal, mut transform) = local.single_mut(world).unwrap();
        player.lost = oz_sim::player::limb::LEFT_ARM;
        input.weapon = arsenal.current.wrapping_add(20);
        input.yaw = 0.6;
        transform.translation.y += 3.0;
        (arsenal.current, arsenal.state().unwrap().equipped)
    };
    let shot = FxEvent::Shot {
        by: 0, sound: Voice::Pistol, from: Vec3::ZERO, to: Vec3::Z, beam: false, tracer: Paint::Glow, quiet: false, muzzle_flash: 25, local: false,
    };
    app.world_mut().write_message(shot.clone());
    app.world_mut().write_message(FxEvent::TeamSignal { team: 0, by: 0, signal: Signal::Follow, at: Vec3::ZERO });
    for _ in 0..5 {
        app.update();
    }
    let end = app.world().resource::<Time>().elapsed_secs();
    let clip = app.world().resource::<Recorder>().clip(now, end).unwrap();
    assert_eq!(clip.version(), FORMAT_VERSION);
    let player = clip.fighter_at(0, end).unwrap();
    assert_eq!(player.equipped_slot, equipped);
    assert_eq!(player.equipped.unwrap().equipped, parts);
    assert_eq!(player.limbs_lost, oz_sim::player::limb::LEFT_ARM);
    assert!(!player.grounded);
    assert!(player.velocity.y < 0.0);
    assert!((player.input.yaw - 0.6).abs() < 0.001);
    assert!(clip.events().iter().any(|entry| entry.event == shot && entry.time > now && entry.time <= end));
    assert!(!clip.events().iter().any(|entry| matches!(entry.event, FxEvent::TeamSignal { .. })));

    lobby(&mut app, LobbyAction::ReturnToLobby);
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(app.world().resource::<MatchState>().phase, Phase::Lobby);
    assert!(app.world().resource::<Recorder>().clip(0.0, end).is_none());
    assert_eq!(clip.fighter_at(0, end), Some(player));
}
