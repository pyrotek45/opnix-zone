//! Custom games played out by bots, on the game's own maps and on forged ones; building in
//! Forge, alone and over a real connection.

use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, custom_rules, deathmatch_rules, forge_rules};
use oz_core::forge::{ForgeMap, ForgeObject, canvas, prop};
use oz_core::worldgen::Layout;
use oz_sim::{
    custom::{Game, OPTIONS, Opt, SOLO, Variant, mark, presets},
    forge::{ForgeOrder, Forged, form},
    net,
    prelude::*,
    state::CustomOrder,
    war::{WarOrder, vehicle::Kind},
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const FRAME: f32 = 1.0 / 30.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
    app
}

fn start(app: &mut App, setup: MatchSetup) {
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(setup);
    run(app, 0.2);
    assert_eq!(*app.world().resource::<State<MatchPhase>>().get(), MatchPhase::Active);
}

fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / FRAME).ceil() as usize {
        app.update();
    }
}

fn order(app: &mut App, command: PlayerCommand) {
    app.world_mut().write_message(CommandEvent { player: 0, command });
    app.update();
}

fn state(app: &App) -> &MatchState {
    app.world().resource::<MatchState>()
}

/// Plays until `done` or the time is up; returns how long it took.
fn until(app: &mut App, seconds: f32, mut done: impl FnMut(&App) -> bool) -> Option<f32> {
    for i in 0..(seconds / FRAME) as usize {
        if done(app) {
            return Some(i as f32 * FRAME);
        }
        app.update();
    }
    None
}

fn kick_off(app: &mut App) {
    run(app, 1.5);
    order(app, PlayerCommand::Lobby(LobbyAction::Start));
    assert!(until(app, 8.0, |app| state(app).phase == Phase::Live).is_some(), "the match never started");
    run(app, 0.2);
}

fn variant(game: Game, set: &[(Opt, &str)]) -> Variant {
    let mut v = Variant::of(game);
    for (opt, label) in set {
        for _ in 0..OPTIONS[*opt as usize].values.len() {
            if v.label(*opt) == *label {
                break;
            }
            v.step(*opt, 1);
        }
        assert_eq!(v.label(*opt), *label);
    }
    v
}

/// A small walled yard with everything a game could want on it.
fn yard() -> ForgeMap {
    let mut map = ForgeMap::blank("YARD", canvas(Layout::ProvingField));
    let mut put = |id: &str, x: f32, z: f32, team: u8, channel: u8| {
        let mut o = ForgeObject::new(prop(id).unwrap_or_else(|| panic!("no prop {id}")), Vec3::new(x, 0.0, z));
        o.id = map.free_id().unwrap();
        (o.team, o.channel) = (team, channel);
        map.objects.push(o);
    };
    for i in 0..4 {
        put("spawn", -20.0, -6.0 + i as f32 * 4.0, 0, 0);
        put("spawn", 20.0, -6.0 + i as f32 * 4.0, 1, 0);
    }
    put("flag_stand", -16.0, 0.0, 0, 0);
    put("flag_stand", 16.0, 0.0, 1, 0);
    put("hill", 0.0, 0.0, 2, 0);
    put("hill", 0.0, 14.0, 2, 0);
    put("hill", 0.0, -14.0, 2, 0);
    put("core_stand", 0.0, 6.0, 2, 0);
    put("race_gate", -8.0, 10.0, 2, 0);
    put("race_gate", 8.0, 10.0, 2, 1);
    put("race_gate", 8.0, -10.0, 2, 2);
    put("bomb_site", 10.0, 8.0, 2, 0);
    put("bomb_site", 10.0, -8.0, 2, 0);
    map
}

fn bots(variant: Variant, map: Option<ForgeMap>, team_size: u8) -> App {
    let mut rules = Rules { team_size, ..custom_rules(3) };
    variant.apply(&mut rules);
    if let Some(map) = map {
        rules.recipe = map.recipe;
        rules.forge = Some(Arc::new(map));
    }
    let mut app = app();
    start(&mut app, MatchSetup { local_player: None, ..MatchSetup::offline(rules, "SERVER") });
    kick_off(&mut app);
    app
}

fn over(app: &App) -> bool {
    state(app).phase == Phase::Won
}

#[test]
fn free_for_all_has_no_teams_and_one_winner() {
    let mut app = bots(variant(Game::FreeForAll, &[(Opt::Score, "5")]), Some(yard()), 3);
    let teams: Vec<u8> = state(&app).roster.iter().map(|r| r.team).collect();
    assert_eq!(teams.len(), 6);
    assert!(teams.iter().all(|t| *t >= SOLO), "{teams:?}");
    assert!(teams.iter().enumerate().all(|(i, t)| !teams[..i].contains(t)), "each on their own side: {teams:?}");
    assert!(until(&mut app, 200.0, over).is_some(), "nobody won: {:?}", state(&app).custom.tally);
    let s = state(&app);
    let champion = s.custom.champion.expect("someone won");
    assert!(s.custom.points(champion) >= 5);
    assert_eq!(s.scores, [0, 0], "teams score nothing");
}

#[test]
fn bots_carry_flags_home() {
    let mut app = bots(variant(Game::Flag, &[(Opt::Score, "1")]), Some(yard()), 3);
    let flags: Vec<_> = state(&app).custom.marks.iter().filter(|m| m.kind == mark::FLAG).map(|m| m.home).collect();
    assert!(flags[0].x < -15.0 && flags[1].x > 15.0, "the flags stand where they were put: {flags:?}");
    let mut carried = false;
    let done = until(&mut app, 240.0, |app| {
        carried |= state(app).custom.marks.iter().any(|m| m.state == mark::CARRIED);
        over(app)
    });
    assert!(carried, "nobody ever took a flag");
    assert!(done.is_some(), "no flag got home: {:?} {:?}", state(&app).scores, state(&app).custom.marks);
}

#[test]
fn a_hill_is_held_and_moves() {
    let mut app = bots(variant(Game::Hill, &[(Opt::Score, "25"), (Opt::Teams, "ON"), (Opt::HillMove, "EVERY 20 S")]), Some(yard()), 3);
    let first = state(&app).custom.marks[0].at;
    let mut moved = false;
    let done = until(&mut app, 240.0, |app| {
        moved |= state(app).custom.marks.first().is_some_and(|m| m.at != first);
        over(app)
    });
    assert!(moved && done.is_some(), "moved {moved}, scores {:?}", state(&app).scores);
}

#[test]
fn the_core_scores_for_whoever_keeps_it() {
    let mut app = bots(variant(Game::Core, &[(Opt::Score, "25")]), Some(yard()), 3);
    // (Bots take it off each other all the time, so a winner is a while coming.)
    assert!(until(&mut app, 360.0, over).is_some(), "{:?}", state(&app).custom.tally);
}

#[test]
fn infection_spreads_until_nobody_is_left_and_rounds_follow() {
    let mut app = bots(variant(Game::Infection, &[(Opt::Rounds, "2"), (Opt::Time, "1 MIN")]), Some(yard()), 4);
    let count = |app: &App, team: u8| state(app).roster.iter().filter(|r| r.team == team).count();
    assert_eq!((count(&app, 0), count(&app, 1)), (7, 1), "one starts infected");
    let mut most = 1;
    let done = until(&mut app, 200.0, |app| {
        most = most.max(count(app, 1));
        over(app)
    });
    assert!(most > 1, "nobody was ever caught");
    assert!(done.is_some(), "round {} never ended the match", state(&app).custom.round);
    assert_eq!(state(&app).custom.round, 2);
}

#[test]
fn an_arms_race_hands_out_the_next_gun() {
    let mut app = bots(variant(Game::ArmsRace, &[]), Some(yard()), 3);
    let rungs = state(&app).custom.rungs;
    assert!(rungs > 8, "a long enough ladder: {rungs}");
    assert!(until(&mut app, 240.0, |app| state(app).custom.leader().is_some_and(|(_, n)| n >= 4)).is_some(), "{:?}", state(&app).custom.tally);
    // Everyone alive holds the gun their kills have got them to.
    let content = app.world().resource::<Content>().clone();
    let guns = oz_sim::custom::play::ladder(&content);
    run(&mut app, 0.1);
    let tally = state(&app).custom.clone();
    let world = app.world_mut();
    for (player, arsenal, health) in world.query::<(&Player, &Arsenal, &Health)>().iter(world) {
        if health.alive() {
            assert_eq!(arsenal.current, guns[tally.points(player.id) as usize], "{}", player.name);
        }
    }
}

#[test]
fn whoever_kills_the_titan_becomes_it() {
    let mut app = bots(variant(Game::Titan, &[(Opt::Score, "10"), (Opt::TitanHealth, "200%")]), Some(yard()), 3);
    let first = state(&app).custom.titan.expect("there is a titan");
    let world = app.world_mut();
    let health = world.query::<(&Player, &Health)>().iter(world).find(|(p, _)| p.id == first).unwrap().1.max;
    assert!(health >= 200.0, "{health}");
    assert!(until(&mut app, 200.0, |app| state(app).custom.titan != Some(first)).is_some(), "the titan never fell");
    assert_eq!(state(&app).roster.iter().filter(|r| r.team == 1).count(), 1, "one titan at a time");
    assert!(until(&mut app, 240.0, over).is_some(), "{:?}", state(&app).custom.tally);
}

#[test]
fn the_last_one_standing_takes_the_round() {
    let mut app = bots(variant(Game::LastStanding, &[(Opt::Rounds, "2"), (Opt::Lives, "1")]), Some(yard()), 2);
    assert!(until(&mut app, 300.0, over).is_some(), "round {}, lives {:?}", state(&app).custom.round, state(&app).custom.lives);
    let s = state(&app);
    assert_eq!(s.custom.points(s.custom.champion.unwrap()), 2);
}

#[test]
fn bots_race_through_the_gates() {
    let mut app = bots(variant(Game::Race, &[(Opt::Laps, "2")]), Some(yard()), 2);
    assert_eq!(state(&app).custom.marks.len(), 3);
    assert!(until(&mut app, 200.0, over).is_some(), "{:?}", state(&app).custom.tally);
    let s = state(&app);
    assert_eq!(s.custom.points(s.custom.champion.unwrap()), 6);
}

#[test]
fn domination_and_the_bomb_use_forged_places() {
    let app = bots(Variant::of(Game::Domination), Some(yard()), 2);
    assert!(state(&app).obj.points.iter().all(|p| p.at.x.abs() < 0.1), "{:?}", state(&app).obj.points);
    let mut app = bots(Variant::of(Game::Demolition), Some(yard()), 2);
    run(&mut app, 1.0);
    assert!(state(&app).obj.points.iter().all(|p| (p.at.x - 10.0).abs() < 0.1), "{:?}", state(&app).obj.points);
}

/// Every ready-made game starts and plays on one of the game's own maps, bots and all.
#[test]
fn every_preset_plays_on_a_town() {
    let all = presets();
    std::thread::scope(|scope| {
        for part in all.chunks(all.len().div_ceil(4)) {
            scope.spawn(move || {
                for v in part {
                    let name = v.name.clone();
                    let mut app = bots(v.clone(), None, 2);
                    run(&mut app, 12.0);
                    let s = state(&app);
                    assert!(matches!(s.phase, Phase::Live | Phase::Won), "{name}: {:?}", s.phase);
                    assert_eq!(s.roster.len(), 4, "{name}");
                    if matches!(v.game, Game::Flag | Game::Hill | Game::Core | Game::Race) {
                        assert!(!s.custom.marks.is_empty(), "{name} has nowhere to play");
                    }
                }
            });
        }
    });
}

/// Two humans' worth of rules, checked by hand: what a hit does.
#[test]
fn the_rules_of_a_hit() {
    let hurt = |v: Variant, head: bool, melee: bool, friend: bool| -> (f32, MatchState) {
        let mut rules = custom_rules(3);
        v.apply(&mut rules);
        let mut state = MatchState { phase: Phase::Live, ..default() };
        state.custom.law = v.law();
        state.custom.melee = melee;
        let mut victim = Player::new(2, "B", if friend { 0 } else { 1 });
        victim.last_hit = if head { oz_sim::player::part::HEAD } else { oz_sim::player::part::TORSO };
        let mut health = Health::full(100.0);
        let mut app = App::new();
        app.add_message::<FxEvent>();
        let mut writer = bevy::ecs::system::SystemState::<MessageWriter<FxEvent>>::new(app.world_mut());
        let mut fx = writer.get_mut(app.world_mut()).unwrap();
        oz_sim::player::damage_player(&mut health, &mut victim, 40.0, Some(("A", 0, 1)), &mut state, &mut fx);
        (health.hp, state)
    };
    assert_eq!(hurt(Variant::default(), false, false, false).0, 60.0);
    assert_eq!(hurt(variant(Game::TeamBattle, &[(Opt::Damage, "50%")]), false, false, false).0, 80.0);
    let (hp, state) = hurt(variant(Game::TeamBattle, &[(Opt::Damage, "ONE HIT")]), false, false, false);
    assert!(hp <= 0.0 && state.scores == [1, 0] && state.custom.fallen.len() == 1);
    let heads = variant(Game::TeamBattle, &[(Opt::HeadsOnly, "ON")]);
    assert_eq!(hurt(heads.clone(), false, false, false).0, 100.0, "a body shot is nothing");
    assert_eq!(hurt(heads.clone(), true, false, false).0, 60.0);
    assert_eq!(hurt(heads, false, true, false).0, 60.0, "a fist still counts");
    let (_, state) = hurt(variant(Game::TeamBattle, &[(Opt::Vampire, "50%")]), false, false, false);
    assert_eq!(state.custom.owed, vec![(1, 20.0)]);
    let (_, state) = hurt(variant(Game::TeamBattle, &[(Opt::Damage, "ONE HIT"), (Opt::Friendly, "ON")]), false, false, true);
    assert_eq!(state.scores, [0, 0], "no points for your own side");
    assert!(state.credits.is_empty());
}

fn local(app: &mut App) -> (Entity, Vec3, u8) {
    let world = app.world_mut();
    world.query_filtered::<(Entity, &Transform, &Player), With<LocalPlayer>>().single(world).map(|(e, t, p)| (e, t.translation, p.form)).unwrap()
}

fn object(id: &str, at: Vec3) -> ForgeObject {
    ForgeObject::new(prop(id).unwrap(), at)
}

fn forge(app: &mut App, wish: ForgeOrder) {
    order(app, PlayerCommand::Forge(wish));
    app.update();
}

#[test]
fn a_builder_flies_places_undoes_and_walks_on_it() {
    let mut app = app();
    start(&mut app, MatchSetup::offline(forge_rules(1), "BUILDER"));
    assert_eq!(state(&app).phase, Phase::Live, "building starts at once");
    let (me, at, shape) = local(&mut app);
    assert_eq!(shape, form::WARDEN);
    // Up and away.
    {
        let mut input = app.world_mut().get_mut::<PlayerInput>(me).unwrap();
        input.movement = Vec2::Y;
        input.pitch = 0.6;
    }
    run(&mut app, 1.0);
    let (_, up, _) = local(&mut app);
    assert!(up.y > at.y + 3.0 && up.distance(at) > 7.0, "flew from {at} to {up}");
    app.world_mut().get_mut::<PlayerInput>(me).unwrap().movement = Vec2::ZERO;
    run(&mut app, 1.0);
    let (_, still, _) = local(&mut app);
    run(&mut app, 1.0);
    assert!(local(&mut app).1.distance(still) < 0.05, "a WARDEN hangs in the air");

    // A block under it, taken back, and put there again.
    let ground = app.world().resource::<Map>().height(still.x, still.z);
    let block = object("block_4x1x4", Vec3::new(still.x, ground, still.z));
    let count = |app: &App| app.world().resource::<Forged>().map.objects.len();
    let top = |app: &App| app.world().resource::<Statics>().support(still.x, still.z, still.y);
    forge(&mut app, ForgeOrder::Place(vec![block]));
    assert_eq!(count(&app), 1);
    assert!(top(&app) > ground + 0.9, "it can be stood on: {} over {ground}", top(&app));
    forge(&mut app, ForgeOrder::Undo);
    assert_eq!(count(&app), 0);
    assert!(top(&app) < ground + 0.1);
    forge(&mut app, ForgeOrder::Redo);
    assert_eq!(count(&app), 1);
    // Down onto it as a robot.
    forge(&mut app, ForgeOrder::Fly(false));
    run(&mut app, 3.0);
    let (_, feet, shape) = local(&mut app);
    assert_eq!(shape, form::ROBOT);
    assert!((feet.y - top(&app)).abs() < 0.1, "standing on the block: {feet}");

    // And off to play on it.
    forge(&mut app, ForgeOrder::Rename("MY PLACE".into()));
    order(&mut app, PlayerCommand::Custom(CustomOrder::Play));
    run(&mut app, 1.0);
    let rules = app.world().resource::<Rules>().clone();
    assert!(!rules.forging && rules.custom.is_some());
    assert_eq!(rules.forge.as_ref().map(|f| (f.name.as_str(), f.objects.len())), Some(("MY PLACE", 1)));
    assert_eq!(state(&app).phase, Phase::Lobby);
    // And back to build some more.
    order(&mut app, PlayerCommand::Custom(CustomOrder::Edit));
    run(&mut app, 1.0);
    assert!(app.world().resource::<Rules>().forging);
    assert_eq!(count(&app), 1);
}

#[test]
fn the_budget_and_the_edge_of_the_map_hold() {
    let mut app = app();
    start(&mut app, MatchSetup::offline(forge_rules(1), "BUILDER"));
    forge(&mut app, ForgeOrder::Place(vec![object("block_4x1x4", Vec3::new(5000.0, 0.0, 0.0))]));
    let map = |app: &App| app.world().resource::<Forged>().map.clone();
    assert!(map(&app).objects.is_empty());
    for _ in 0..80 {
        forge(&mut app, ForgeOrder::Place(vec![object("block_4x1x4", Vec3::ZERO); 128]));
    }
    let map = map(&app);
    assert!(map.objects.len() <= oz_core::forge::MAX_OBJECTS && map.spent() <= oz_core::forge::BUDGET);
    assert!(map.objects.len() > 500);
    let mut ids: Vec<u16> = map.objects.iter().map(|o| o.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), map.objects.len(), "no two objects share an id");
}

/// Pads do what they say to a robot standing on them.
#[test]
fn pads_throw_lift_and_teleport() {
    let mut map = yard();
    let mut add = |id: &str, x: f32, z: f32, channel: u8, turn: u8| {
        let mut o = object(id, Vec3::new(x, 0.0, z));
        o.id = map.free_id().unwrap();
        (o.channel, o.turn) = (channel, turn);
        map.objects.push(o);
    };
    add("jump_pad", -4.0, 24.0, 0, 0);
    add("cannon", 4.0, 24.0, 0, 0);
    add("teleporter", 10.0, 24.0, 4, 0);
    add("teleporter", -26.0, -26.0, 4, 0);
    add("kill_field", 24.0, 24.0, 0, 0);
    let mut rules = Rules { team_size: 1, no_bots: true, ..custom_rules(3) };
    Variant::default().apply(&mut rules);
    rules.recipe = map.recipe;
    rules.forge = Some(Arc::new(map.clone()));
    let mut app = app();
    start(&mut app, MatchSetup::offline(rules, "TESTER"));
    kick_off(&mut app);
    let (me, ..) = local(&mut app);
    let stand = |app: &mut App, x: f32, z: f32, seconds: f32| {
        app.world_mut().get_mut::<Transform>(me).unwrap().translation = Vec3::new(x, 0.0 + 0.2, z);
        *app.world_mut().get_mut::<Mover>(me).unwrap() = Mover::default();
        let (mut top, mut far) = (f32::MIN, 0.0f32);
        for _ in 0..(seconds / FRAME) as usize {
            app.update();
            let at = local(app).1;
            (top, far) = (top.max(at.y), far.max(at.xz().distance(Vec2::new(x, z))));
        }
        (top - 0.0, far, local(app).1)
    };
    let (top, far, _) = stand(&mut app, -4.0, 24.0, 1.5);
    assert!(top > 3.5 && far < 0.5, "jump pad: up {top}, along {far}");
    let (top, far, _) = stand(&mut app, 4.0, 24.0, 2.5);
    assert!(top > 2.5 && far > 9.0, "cannon: up {top}, along {far}");
    let (_, _, at) = stand(&mut app, 10.0, 24.0, 0.5);
    assert!(at.xz().distance(Vec2::new(-26.0, -26.0)) < 1.0, "teleported to {at}");
    let (_, _, at) = stand(&mut app, -26.0, -26.0, 0.1);
    assert!(at.xz().distance(Vec2::new(10.0, 24.0)) < 1.0, "and back: {at}");
    stand(&mut app, 24.0, 24.0, 0.2);
    assert!(!app.world().get::<Health>(me).unwrap().alive(), "a kill field kills");
}

/// Vehicles marked in Forge stand there, are driven by whoever gets in, and go back to being
/// anybody's; one that is lost comes back when its timer says so.
#[test]
fn vehicles_placed_in_forge_are_driven_and_come_back() {
    let mut map = yard();
    for (id, x, team, timer) in [("park_jeep", -6.0, 2, 0), ("park_tank", 8.0, 1, 7)] {
        let mut o = object(id, Vec3::new(x, 0.0, 26.0));
        o.id = map.free_id().unwrap();
        (o.team, o.timer) = (team, timer);
        map.objects.push(o);
    }
    let mut rules = Rules { team_size: 1, no_bots: true, ..custom_rules(3) };
    Variant::default().apply(&mut rules);
    rules.recipe = map.recipe;
    rules.forge = Some(Arc::new(map));
    let mut app = app();
    start(&mut app, MatchSetup::offline(rules, "TESTER"));
    kick_off(&mut app);
    let (me, _, team) = local(&mut app);
    let jeep = |app: &App| state(app).war.vehicles[0].clone();
    assert_eq!(state(&app).war.vehicles.iter().map(|v| (v.kind, v.team)).collect::<Vec<_>>(), [(Kind::Jeep, 2), (Kind::Tank, 1)]);
    app.world_mut().get_mut::<Transform>(me).unwrap().translation = jeep(&app).pos + Vec3::new(-1.6, 0.1, 0.4);
    let id = jeep(&app).id;
    order(&mut app, PlayerCommand::War(WarOrder::Enter(id)));
    run(&mut app, 0.2);
    assert_eq!((jeep(&app).seats.contains(&0), jeep(&app).team), (true, team), "in it, and it is ours");
    let from = jeep(&app).pos;
    app.world_mut().get_mut::<PlayerInput>(me).unwrap().movement = Vec2::Y;
    run(&mut app, 1.5);
    assert!(jeep(&app).pos.distance(from) > 4.0, "it drives");
    app.world_mut().get_mut::<PlayerInput>(me).unwrap().movement = Vec2::ZERO;
    order(&mut app, PlayerCommand::War(WarOrder::Leave));
    run(&mut app, 1.0);
    assert_eq!((jeep(&app).crewed(), jeep(&app).team), (false, 2), "anybody's again");
    // Both are lost: the jeep is back after its ten seconds (and the wreck before that), the
    // tank stays gone.
    for v in &mut app.world_mut().resource_mut::<MatchState>().war.vehicles {
        v.hp = 0.0;
    }
    assert!(until(&mut app, 40.0, |app| jeep(app).hp > 0.0 && jeep(app).pos.distance(from) < 1.0).is_some(), "the jeep never came back");
    run(&mut app, 30.0);
    assert!(state(&app).war.vehicles[1].hp <= 0.0);
}

/// The option for ordinary maps: wherever there is room, each side has the same, out in the
/// open; and nobody gets any with it off.
#[test]
fn a_custom_game_brings_vehicles_to_any_map_with_room() {
    let mut with = Vec::new();
    for choice in 0..oz_sim::versus::MAPS {
        let layout = oz_sim::versus::choice_layout(choice);
        let mut rules = Rules { team_size: 1, no_bots: true, ..custom_rules(3) };
        variant(Game::TeamBattle, &[(Opt::Vehicles, "ALL KINDS")]).apply(&mut rules);
        rules.recipe = oz_sim::versus::map_recipe(choice, 5, rules.recipe.biome);
        let mut app = app();
        start(&mut app, MatchSetup::offline(rules, "TESTER"));
        let places = &app.world().resource::<oz_sim::war::parking::Motors>().places;
        let side = |team: u8| places.iter().filter(|p| p.team == team).count();
        println!("{layout:?}: {} and {}", side(0), side(1));
        if side(0) > 0 && side(1) > 0 {
            with.push(choice);
        }
    }
    assert!(with.len() * 2 >= oz_sim::versus::MAPS as usize, "only {} maps have room", with.len());
}

/// Bots get in and drive where there are places to take, in ordinary games too; and nothing
/// breaks where everyone is on their own.
#[test]
fn bots_drive_in_custom_games() {
    let map = || oz_core::forge::starters::starters().pop().expect("the last starter map has vehicles");
    let mut app = bots(variant(Game::Domination, &[(Opt::Vehicles, "AS ON THE MAP")]), Some(map()), 6);
    assert_eq!(state(&app).war.vehicles.len(), 8);
    let mut ridden = std::collections::HashSet::new();
    let mut far = 0.0f32;
    for _ in 0..(120.0 / FRAME) as usize {
        app.update();
        for v in state(&app).war.vehicles.iter().filter(|v| v.crewed()) {
            ridden.insert(v.id);
            far = far.max(v.home.map_or(0.0, |h| h.0.distance(v.pos)));
        }
    }
    assert!(ridden.len() >= 2 && far > 20.0, "{ridden:?} went {far} m at most");
    let mut app = bots(variant(Game::FreeForAll, &[(Opt::Vehicles, "ALL KINDS")]), Some(map()), 4);
    assert!(state(&app).war.vehicles.len() > 8 && state(&app).war.vehicles.iter().all(|v| v.team == 2));
    run(&mut app, 60.0);
}

/// Host and guest over a real socket: the guest gets the map, builds on it, both agree; then
/// both play on it.
#[test]
fn building_together_and_playing_it_online() {
    let mut host = app();
    let mut rules = forge_rules(1);
    rules.recipe = canvas(Layout::ProvingField);
    rules.lobby_all_modes = true;
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    // More than fits in one packet, before anyone joins.
    for i in 0..4 {
        let row = (0..100).map(|k| object("block_1x1x1", Vec3::new(k as f32 * 0.5 - 25.0, 1.0, i as f32 * 3.0))).collect();
        forge(&mut host, ForgeOrder::Place(row));
    }
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    let mut guest = app();
    net::join(&mut guest.world_mut().commands(), &addr, "GUEST");
    guest.world_mut().flush();
    let both = |host: &mut App, guest: &mut App, what: &str, done: &mut dyn FnMut(&App, &App) -> bool| {
        let from = Instant::now();
        while !done(host, guest) {
            host.update();
            guest.update();
            std::thread::sleep(Duration::from_millis(2));
            assert!(from.elapsed() < Duration::from_secs(20), "timed out: {what}");
        }
    };
    let same = |h: &App, g: &App| {
        let map = |a: &App| a.world().get_resource::<Forged>().map(|f| f.map.clone());
        map(g).is_some() && map(h) == map(g)
    };
    both(&mut host, &mut guest, "the guest gets the map", &mut |h, g| same(h, g) && g.world().resource::<Forged>().map.objects.len() == 400);
    assert_eq!(local(&mut guest).2, form::WARDEN);
    let id = guest.world_mut().query_filtered::<&Player, With<LocalPlayer>>().single(guest.world()).unwrap().id;
    guest.world_mut().write_message(CommandEvent { player: id, command: PlayerCommand::Forge(ForgeOrder::Place(vec![object("lamp_post", Vec3::new(0.0, 0.0, 30.0))])) });
    both(&mut host, &mut guest, "the guest builds", &mut |h, g| same(h, g) && h.world().resource::<Forged>().map.objects.len() == 401);
    // Only the host may clear the map.
    guest.world_mut().write_message(CommandEvent { player: id, command: PlayerCommand::Forge(ForgeOrder::Clear) });
    let from = Instant::now();
    both(&mut host, &mut guest, "a while", &mut |_, _| from.elapsed() > Duration::from_millis(300));
    assert_eq!(host.world().resource::<Forged>().map.objects.len(), 401);
    // To the lobby with it, everyone.
    host.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Custom(CustomOrder::Play) });
    both(&mut host, &mut guest, "both in the lobby", &mut |h, g| {
        [h, g].iter().all(|a| a.world().get_resource::<Rules>().is_some_and(|r| r.custom.is_some() && !r.forging && r.forge.as_ref().is_some_and(|f| f.objects.len() == 401)) && a.world().resource::<State<MatchPhase>>().get() == &MatchPhase::Active)
    });
    let everyone = [&host, &guest].map(|a| a.world().resource::<Map>().blocks.len());
    assert_eq!(everyone[0], everyone[1]);
    // Another game, picked in the lobby; the guest hears of it without the map being sent again.
    let ffa = variant(Game::FreeForAll, &[(Opt::Gravity, "50%")]);
    host.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Custom(CustomOrder::Variant(ffa.clone())) });
    both(&mut host, &mut guest, "the guest sees the game", &mut |_, g| {
        let r = g.world().resource::<Rules>();
        g.world().resource::<MatchState>().selected_rules(r).custom.as_ref() == Some(&ffa)
    });
    let seen = guest.world().resource::<MatchState>().lobby_rules.clone().unwrap();
    assert_eq!(seen.forge.as_ref().map(|f| f.objects.len()), Some(0), "no objects in the snapshots");
    host.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Lobby(LobbyAction::Start) });
    both(&mut host, &mut guest, "the match", &mut |_, g| g.world().resource::<MatchState>().phase == Phase::Live && g.world().resource::<Rules>().custom.as_ref() == Some(&ffa));
    both(&mut host, &mut guest, "everyone on their own", &mut |_, g| {
        let roster = &g.world().resource::<MatchState>().roster;
        roster.len() > 1 && roster.iter().all(|r| r.team >= SOLO)
    });
}

/// The lobby: a custom game, then the plain one again, puts everyone back on two teams; and a
/// forged map is put away by picking another.
#[test]
fn the_lobby_goes_in_and_out_of_custom_games() {
    let mut app = app();
    let rules = Rules { lobby_all_modes: true, team_size: 2, ..deathmatch_rules(4) };
    start(&mut app, MatchSetup::offline(rules, "HOST"));
    let selected = |app: &App| state(app).selected_rules(app.world().resource::<Rules>()).clone();
    order(&mut app, PlayerCommand::Custom(CustomOrder::Map(Some(yard()))));
    run(&mut app, 0.3);
    assert_eq!(selected(&app).forge.map(|f| f.name.clone()).as_deref(), Some("YARD"), "team deathmatch takes a forged map");
    for _ in 0..12 {
        if selected(&app).custom.is_some() {
            break;
        }
        order(&mut app, PlayerCommand::Lobby(LobbyAction::Mode(1)));
        run(&mut app, 0.2);
        assert!(!selected(&app).forging, "Forge is no lobby mode");
    }
    order(&mut app, PlayerCommand::Custom(CustomOrder::Variant(Variant::of(Game::FreeForAll))));
    run(&mut app, 0.3);
    assert!(state(&app).roster.iter().all(|r| r.team >= SOLO), "{:?}", state(&app).roster);
    // Through every other mode, one squad or two teams, back to the first.
    for _ in 0..12 {
        order(&mut app, PlayerCommand::Lobby(LobbyAction::Mode(1)));
        run(&mut app, 0.5);
        assert!(selected(&app).custom.is_some() || state(&app).roster.iter().all(|r| r.team < 2), "{:?}", state(&app).roster);
        if state(&app).next_mode == 0 {
            break;
        }
    }
    let teams: Vec<u8> = state(&app).roster.iter().map(|r| r.team).collect();
    assert_eq!(teams.iter().filter(|t| **t == 0).count(), 2, "{teams:?}");
    assert_eq!(teams.iter().filter(|t| **t == 1).count(), 2, "{teams:?}");
    order(&mut app, PlayerCommand::Custom(CustomOrder::Map(Some(yard()))));
    run(&mut app, 0.2);
    order(&mut app, PlayerCommand::Lobby(LobbyAction::Map(1)));
    run(&mut app, 0.5);
    assert!(selected(&app).forge.is_none());
    assert!(!oz_core::forge::is_canvas(selected(&app).recipe.layout));
}

/// Friends in one lobby: a guest's own game on their own map is picked and played, another map
/// is sent to everyone and to who joins later, and the host can keep the picking to themselves.
#[test]
fn guests_bring_and_send_what_they_made() {
    use oz_sim::share::{Creation, Gift, ShareOrder};
    #[derive(Resource, Default)]
    struct Got(Vec<Gift>);
    let listening = || {
        let mut app = app();
        app.init_resource::<Got>().add_systems(Last, |mut new: MessageReader<Gift>, mut got: ResMut<Got>| got.0.extend(new.read().cloned()));
        app
    };
    let mut host = listening();
    let rules = Rules { lobby_all_modes: true, team_size: 2, ..deathmatch_rules(4) };
    start(&mut host, net::host_setup(rules, "HOST", "127.0.0.1:0", false).unwrap());
    let NetLink::Host(link) = host.world().resource::<NetLink>() else { panic!("not hosting") };
    let addr = link.host.local_addr().unwrap().to_string();
    let join = |name: &str| {
        let mut guest = listening();
        net::join(&mut guest.world_mut().commands(), &addr, name);
        guest.world_mut().flush();
        guest
    };
    let until = |apps: &mut [&mut App], what: &str, done: &dyn Fn(&[&mut App]) -> bool| {
        let from = Instant::now();
        while !done(apps) {
            apps.iter_mut().for_each(|a| a.update());
            std::thread::sleep(Duration::from_millis(2));
            assert!(from.elapsed() < Duration::from_secs(20), "timed out: {what}");
        }
    };
    let inside = |a: &App| a.world().resource::<State<MatchPhase>>().get() == &MatchPhase::Active;
    let picked = |a: &App| a.world().resource::<MatchState>().selected_rules(a.world().resource::<Rules>()).clone();
    let id = |a: &mut App| a.world_mut().query_filtered::<&Player, With<LocalPlayer>>().single(a.world()).unwrap().id;
    let mut sam = join("SAM");
    until(&mut [&mut host, &mut sam], "SAM joins", &|a| inside(a[1]));
    let sam_id = id(&mut sam);
    let say = |a: &mut App, player: u8, command: PlayerCommand| {
        a.world_mut().write_message(CommandEvent { player, command });
    };

    // From team deathmatch straight to SAM's own game, on SAM's own map.
    let mut game = variant(Game::FreeForAll, &[(Opt::Gravity, "50%")]);
    game.name = "MOON FIGHT".into();
    let mut big = yard();
    for i in 0..6 {
        big.objects.extend((0..100).map(|k| ForgeObject { id: 1000 + i * 100 + k, ..object("block_1x1x1", Vec3::new(k as f32 * 0.5 - 25.0, 0.0, 30.0 + i as f32)) }));
    }
    let made = Creation { game: Some(game.clone()), map: Some(big) }.sane().unwrap();
    say(&mut sam, sam_id, PlayerCommand::Custom(CustomOrder::Bring(made.clone())));
    until(&mut [&mut host, &mut sam], "it is picked", &|a| picked(a[0]).custom.as_ref() == Some(&game) && picked(a[1]).custom.as_ref() == Some(&game));
    assert_eq!(picked(&host).forge.as_deref(), made.map.as_ref(), "all of the map got to the host");
    // The guest who picked nothing can have it whole, before the match loads it.
    say(&mut sam, sam_id, PlayerCommand::Share(ShareOrder::Ask));
    until(&mut [&mut host, &mut sam], "asked for", &|a| a[1].world().resource::<Got>().0.iter().any(|g| g.asked && g.what == made));

    // A map for everyone here; the sender does not get it back.
    let sent = Creation::map(yard()).sane().unwrap();
    until(&mut [&mut host, &mut sam], "a moment", &{ let from = Instant::now(); move |_| from.elapsed() > Duration::from_millis(2100) });
    say(&mut sam, sam_id, PlayerCommand::Share(ShareOrder::Send(sent.clone())));
    until(&mut [&mut host, &mut sam], "the host gets it", &|a| a[0].world().resource::<Got>().0.iter().any(|g| g.what == sent && g.from == "SAM"));
    // Someone who comes later gets it too.
    let mut kim = join("KIM");
    until(&mut [&mut host, &mut sam, &mut kim], "KIM gets it", &|a| a[2].world().resource::<Got>().0.iter().any(|g| g.what == sent && g.from == "SAM"));
    assert!(!sam.world().resource::<Got>().0.iter().any(|g| g.what == sent), "not back to the sender");
    let kim_id = id(&mut kim);

    // Only the host picks now.
    say(&mut host, 0, PlayerCommand::Lobby(LobbyAction::HostPicks));
    until(&mut [&mut host, &mut sam, &mut kim], "the lock", &|a| picked(a[2]).host_picks);
    say(&mut kim, kim_id, PlayerCommand::Custom(CustomOrder::Bring(Creation::game(Variant::of(Game::Race)))));
    until(&mut [&mut host, &mut sam, &mut kim], "a while", &{ let from = Instant::now(); move |_| from.elapsed() > Duration::from_millis(400) });
    assert_eq!(picked(&host).custom.as_ref(), Some(&game), "a guest got past the lock");

    // And it plays, the same world for everyone.
    say(&mut host, 0, PlayerCommand::Lobby(LobbyAction::Start));
    until(&mut [&mut host, &mut sam, &mut kim], "the match", &|a| a.iter().all(|a| inside(a) && a.world().resource::<MatchState>().phase == Phase::Live && a.world().resource::<Rules>().forge.as_deref() == made.map.as_ref()));
    let blocks = [&host, &sam, &kim].map(|a| a.world().resource::<Map>().blocks.len());
    assert!(blocks.iter().all(|b| *b == blocks[0] && *b >= 600), "{blocks:?}");
}

/// A ranked match is what it is: no guest brings rules or a map of their own.
#[test]
fn guests_bring_nothing_to_a_ranked_match() {
    use oz_sim::share::Creation;
    let mut app = app();
    start(&mut app, MatchSetup::offline(Rules { ranked: true, lobby_all_modes: true, team_size: 2, ..deathmatch_rules(4) }, "HOST"));
    for what in [Creation::game(Variant::of(Game::Titan)), Creation::map(yard())] {
        app.world_mut().write_message(CommandEvent { player: 1, command: PlayerCommand::Custom(CustomOrder::Bring(what)) });
        run(&mut app, 0.2);
        let rules = state(&app).selected_rules(app.world().resource::<Rules>());
        assert!(rules.custom.is_none() && rules.forge.is_none());
    }
}

/// Built alone, played with friends later: from any mode a saved game brings its map along, a
/// map alone keeps the mode, and picking one of the game's own maps puts it away again.
#[test]
fn a_saved_game_brings_its_map_to_any_lobby() {
    use oz_sim::share::Creation;
    let mut app = app();
    start(&mut app, MatchSetup::offline(Rules { lobby_all_modes: true, team_size: 2, ..deathmatch_rules(4) }, "HOST"));
    let selected = |app: &App| state(app).selected_rules(app.world().resource::<Rules>()).clone();
    let modes = app.world().resource::<Modes>().0.len();
    let made = Creation { game: Some(variant(Game::Hill, &[(Opt::Score, "25")])), map: Some(yard()) }.sane().unwrap();
    for steps in 0..modes {
        order(&mut app, PlayerCommand::Custom(CustomOrder::Bring(Creation::map(yard()))));
        run(&mut app, 0.2);
        let before = selected(&app);
        assert!(before.forge.is_some() && (before.takes_forge() || before.custom.is_some()), "a map alone, {steps}");
        order(&mut app, PlayerCommand::Custom(CustomOrder::Bring(made.clone())));
        run(&mut app, 0.2);
        let now = selected(&app);
        assert_eq!((now.custom, now.forge.as_deref()), (made.game.clone(), made.map.as_ref()), "from mode {steps}");
        assert_eq!(state(&app).next_mode, now.mode);
        order(&mut app, PlayerCommand::Lobby(LobbyAction::Map(1)));
        for _ in 0..=steps {
            order(&mut app, PlayerCommand::Lobby(LobbyAction::Mode(1)));
            run(&mut app, 0.1);
        }
        assert!(selected(&app).forge.is_none());
    }
    order(&mut app, PlayerCommand::Custom(CustomOrder::Bring(made.clone())));
    run(&mut app, 0.2);
    order(&mut app, PlayerCommand::Lobby(LobbyAction::Start));
    // (The world is built on a thread of its own: give it real time.)
    let from = Instant::now();
    while state(&app).phase != Phase::Live || app.world().resource::<Rules>().forge.as_deref() != made.map.as_ref() {
        app.update();
        std::thread::sleep(Duration::from_millis(1));
        assert!(from.elapsed() < Duration::from_secs(20), "{:?} {:?} {}", state(&app).phase, state(&app).countdown, app.world().resource::<Rules>().forge.is_some());
    }
}

/// Ember Hollow has lava and no vehicles: what runs there burns all the same.
#[test]
fn lava_burns_where_there_are_no_vehicles() {
    use oz_core::worldgen::{Biome, Weather, WorldRecipe};
    let mut app = app();
    let recipe = WorldRecipe::preset(Layout::EmberHollow, Biome::IronShoals, Weather::Clear);
    let mut rules = deathmatch_rules(0);
    rules.recipe = recipe;
    start(&mut app, MatchSetup::offline(rules, "SOMEBODY"));
    kick_off(&mut app);
    let hot = {
        let map = app.world().resource::<Map>();
        let reach = map.arena as i32;
        (-reach..reach).flat_map(|z| (-reach..reach).map(move |x| Vec2::new(x as f32, z as f32))).find_map(|p| map.molten(p).filter(|top| map.height(p.x, p.y) < top - 0.2).map(|_| map.ground(p.x, p.y))).expect("no lava")
    };
    let mut players = app.world_mut().query::<(&mut Transform, &Health)>();
    let (mut at, health) = players.iter_mut(app.world_mut()).next().unwrap();
    at.translation = hot;
    let before = health.hp;
    run(&mut app, 0.5);
    let after = players.iter(app.world()).next().unwrap().1.hp;
    assert!(after < before - 10.0, "{before} -> {after}");
}
