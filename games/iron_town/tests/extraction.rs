//! Headless tests for extraction: the drop, looting into the bag, a pickup taking the squad
//! out, the shop, the next round going in by itself, harder, with the kit bought, and the
//! run ending when nobody gets out.

use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, extraction_rules};
use oz_sim::{
    extraction::{self, ability, shop, valuable, zone},
    loot::{Loot, Pickup},
    prelude::*,
};
use std::time::Duration;

const FRAME: f32 = 1.0 / 30.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
    app
}

fn run(app: &mut App, seconds: f32, mut each: impl FnMut(&mut App)) {
    for _ in 0..(seconds / FRAME).ceil() as usize {
        each(app);
        app.update();
    }
}

fn state(app: &App) -> &MatchState {
    app.world().resource::<MatchState>()
}

fn start(app: &mut App, rules: Rules) {
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(MatchSetup::offline(rules, "TEST"));
    run(app, 2.0, |_| {});
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Lobby(LobbyAction::Start) });
    run(app, 6.0, |_| {});
    assert_eq!(state(app).phase, Phase::Live);
}

/// The squad cannot be hurt, so a test is about the rules, not the firefight.
fn shielded(app: &mut App) {
    let world = app.world_mut();
    for (player, mut health) in world.query::<(&Player, &mut Health)>().iter_mut(world) {
        if player.team == 0 && health.hp > 0.0 {
            health.hp = health.max;
        }
    }
}

fn squad(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    world.query::<(Entity, &Player)>().iter(world).filter(|(_, p)| p.team == 0).map(|(e, _)| e).collect()
}

fn put(app: &mut App, who: Entity, at: Vec3) {
    app.world_mut().get_mut::<Transform>(who).unwrap().translation = at;
}

fn local(app: &mut App) -> Entity {
    let world = app.world_mut();
    world.query_filtered::<Entity, With<LocalPlayer>>().single(world).unwrap()
}

/// Brings the first pickup in, puts the whole squad on its pad and waits for it to lift off.
fn extract_all(app: &mut App) {
    app.world_mut().resource_mut::<MatchState>().extract.clock = zone::OPENS[0] - 0.5;
    let pad = state(app).extract.zones[0].at + Vec3::Y * 0.1;
    let crew = squad(app);
    let mut seconds = 0.0;
    while state(app).phase == Phase::Live {
        shielded(app);
        if state(app).extract.zones[0].state >= zone::DOWN {
            for (i, who) in crew.iter().enumerate() {
                if !state(app).extract.out.iter().any(|(id, _)| app.world().get::<Player>(*who).is_some_and(|p| p.id == *id)) {
                    put(app, *who, pad + Vec3::new(i as f32 * 1.2 - 2.0, 0.0, 0.0));
                }
            }
        }
        app.update();
        seconds += FRAME;
        assert!(seconds < 90.0, "the pickup never took the squad out ({:?})", state(app).extract.zones[0]);
    }
}

#[test]
fn loot_a_city_get_out_shop_and_go_again_harder() {
    let mut app = app();
    let rules = extraction_rules(7);
    let hostiles_round_one = oz_sim::versus::hunt_hostiles(&rules, rules.team_size);
    start(&mut app, rules);
    run(&mut app, 1.0, shielded);
    let x = &state(&app).extract;
    assert!(x.started, "the round is set up");
    assert_eq!(x.zones.len(), 3, "three pickups");
    assert_eq!(state(&app).lives, 0, "no respawns: the squad has to get out");
    assert_eq!(x.run.round(), 1);
    // The squad goes in with a pistol and an SMG, no more.
    let me = local(&mut app);
    let arsenal = app.world().get::<Arsenal>(me).unwrap().clone();
    let owned: Vec<usize> = (0..arsenal.weapons.len()).filter(|i| arsenal.owns(*i)).collect();
    assert_eq!(owned, vec![0, oz_core::kit::gun::SMG], "the starting kit");
    // Valuables lie about the city.
    let valuables: Vec<(Vec3, Loot)> = {
        let world = app.world_mut();
        world.query::<(&Transform, &Pickup)>().iter(world).filter(|(_, p)| matches!(p.loot, Loot::Valuable { .. })).map(|(t, p)| (t.translation, p.loot)).collect()
    };
    assert!(valuables.len() >= 26, "only {} valuables", valuables.len());
    // Walk onto one: it goes in the bag.
    let (at, loot) = valuables.iter().find(|(_, l)| matches!(l, Loot::Valuable { kind, .. } if *kind != valuable::CORE)).copied().unwrap();
    let Loot::Valuable { value, .. } = loot else { unreachable!() };
    put(&mut app, me, at);
    run(&mut app, 0.5, |app| {
        shielded(app);
        put(app, me, at);
    });
    let bag = state(&app).extract.bag(0);
    assert_eq!(bag.value, value as u32, "the valuable is in the bag");
    // Savings from earlier rounds, so the bots have something to shop with.
    for id in squad(&mut app).into_iter().map(|e| app.world().get::<Player>(e).unwrap().id).collect::<Vec<_>>() {
        app.world_mut().resource_mut::<MatchState>().extract.run.kit_mut(id).cash += 3000;
    }
    // Everyone out on the first pickup: the haul is banked and shared, and the shop opens.
    extract_all(&mut app);
    let x = &state(&app).extract;
    assert_eq!(state(&app).phase, Phase::Won);
    assert!(x.shopping && !x.run_over, "extracted: shopping");
    assert!(x.haul >= value as u32, "the bag was banked (and whatever the bots picked up)");
    assert_eq!(x.offers.len(), 3, "three contracts to pick from");
    let cash = x.run.kit(0).unwrap().cash;
    assert!(cash > 0, "the haul was shared out");
    // Buy: armour, and an ability; then ready up.
    app.world_mut().resource_mut::<MatchState>().extract.run.kit_mut(0).cash += 5000;
    for item in [shop::ARMOUR, shop::ABILITY + ability::JUMP_JET] {
        app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Mode(item) });
        app.update();
    }
    let kit = state(&app).extract.run.kit(0).unwrap().clone();
    assert_eq!((kit.armour, kit.ability), (1, ability::JUMP_JET), "bought");
    // Bots shopped by themselves.
    assert!(state(&app).extract.run.crew.iter().filter(|k| k.id != 0).all(|k| k.armour > 0 || k.primary != oz_core::kit::gun::SMG as u8), "bots spend their share");
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Mode(extraction::act::CONTRACT + 2) });
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Mode(extraction::act::READY) });
    // The next round goes in on its own, on a new city.
    let mut seconds = 0.0;
    while !(state(&app).phase == Phase::Live && state(&app).extract.run.round() == 2) {
        app.update();
        seconds += FRAME;
        assert!(seconds < 30.0, "round 2 never started ({:?})", state(&app).phase);
    }
    run(&mut app, 0.5, shielded);
    let rules = app.world().resource::<Rules>().clone();
    assert_eq!(rules.run.round, 2);
    assert!(oz_sim::versus::hunt_hostiles(&rules, rules.team_size) >= hostiles_round_one, "never fewer hostiles");
    let me = local(&mut app);
    let health = *app.world().get::<Health>(me).unwrap();
    assert_eq!(health.max, 100.0 + extraction::ARMOUR_HP[1], "the armour bought goes in with you");
    // The jump jet throws you up.
    let feet = app.world().get::<Transform>(me).unwrap().translation;
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Mode(extraction::act::ABILITY) });
    run(&mut app, 0.5, shielded);
    let up = app.world().get::<Transform>(me).unwrap().translation.y - feet.y;
    assert!(up > 2.0, "the jump jet lifts you ({up:.2} m)");
    assert!(state(&app).extract.charge(0).cooldown > 0.0, "and needs to recharge");
}

#[test]
fn nobody_out_ends_the_run_and_everyone_goes_back_to_the_lobby() {
    let mut app = app();
    start(&mut app, extraction_rules(11));
    run(&mut app, 1.0, |_| {});
    for who in squad(&mut app) {
        app.world_mut().get_mut::<Health>(who).unwrap().hp = 0.0;
    }
    // Downed robots bleed out; give it time.
    let mut seconds = 0.0;
    while state(&app).phase == Phase::Live {
        let world = app.world_mut();
        for (player, mut health) in world.query::<(&Player, &mut Health)>().iter_mut(world) {
            if player.team == 0 {
                health.hp = 0.0;
            }
        }
        app.world_mut().resource_mut::<MatchState>().downed.clear();
        app.update();
        seconds += FRAME;
        assert!(seconds < 30.0, "the run never ended");
    }
    assert!(state(&app).extract.run_over, "nobody out: the run is over");
    assert_eq!(state(&app).winner, 1);
    back_in_the_lobby(&mut app);
}

/// After the run's summary everyone lands in the lobby, and the next run starts from scratch.
fn back_in_the_lobby(app: &mut App) {
    let mut seconds = 0.0;
    while state(app).phase != Phase::Lobby {
        app.update();
        seconds += FRAME;
        assert!(seconds < extraction::RUN_OVER + 10.0, "never went back to the lobby");
    }
    run(app, 6.0, |_| {});
    assert_eq!(state(app).phase, Phase::Lobby, "the lobby waits for the host to start");
    let rules = app.world().resource::<Rules>();
    assert!(rules.extract && rules.run.round == 0, "a fresh run: {:?}", rules.run);
}

#[test]
fn when_every_player_is_lost_the_run_ends_though_bots_live_on() {
    let mut app = app();
    start(&mut app, extraction_rules(13));
    run(&mut app, 1.0, |_| {});
    let me = local(&mut app);
    let my_id = app.world().get::<Player>(me).unwrap().id;
    let mut seconds = 0.0;
    while state(&app).phase == Phase::Live {
        app.world_mut().get_mut::<Health>(me).unwrap().hp = 0.0;
        app.world_mut().resource_mut::<MatchState>().downed.retain(|d| d.player != my_id);
        app.update();
        seconds += FRAME;
        assert!(seconds < 30.0, "the run went on without any player");
    }
    let world = app.world_mut();
    let bots_alive = world.query::<(&Player, &Health)>().iter(world).any(|(p, h)| p.team == 0 && p.id != my_id && h.alive());
    assert!(bots_alive, "the bots were still up");
    assert!(state(&app).extract.run_over);
    back_in_the_lobby(&mut app);
}

#[test]
fn the_dead_drop_their_bag_and_a_teammate_carries_it_out() {
    let mut app = app();
    start(&mut app, extraction_rules(5));
    run(&mut app, 1.0, shielded);
    // A bot fills its bag, then dies.
    let crew = squad(&mut app);
    let me = local(&mut app);
    let mate = *crew.iter().find(|e| **e != me).unwrap();
    let mate_id = app.world().get::<Player>(mate).unwrap().id;
    let worth = {
        let mut st = app.world_mut().resource_mut::<MatchState>();
        st.extract.stash(mate_id, valuable::GOLD, 400, 2).unwrap();
        st.extract.bag(mate_id).value
    };
    let at = app.world().get::<Transform>(mate).unwrap().translation;
    app.world_mut().get_mut::<Health>(mate).unwrap().hp = 0.0;
    app.world_mut().resource_mut::<MatchState>().downed.retain(|d| d.player != mate_id);
    run(&mut app, 0.5, |app| {
        app.world_mut().get_mut::<Health>(mate).unwrap().hp = 0.0;
        shielded(app);
    });
    let bag = {
        let world = app.world_mut();
        world.query::<(&Transform, &Pickup)>().iter(world).find(|(_, p)| matches!(p.loot, Loot::Valuable { kind: valuable::BAG, .. })).map(|(t, p)| (t.translation, p.loot))
    };
    let (bag_at, Loot::Valuable { value, .. }) = bag.expect("the fallen dropped their bag") else { unreachable!() };
    assert!(bag_at.distance(at) < 3.0);
    assert_eq!(value as u32, worth);
    // Picked up by the player.
    run(&mut app, 0.5, |app| {
        shielded(app);
        put(app, me, bag_at);
    });
    assert_eq!(state(&app).extract.bag(0).value, worth, "carried on");
}

/// The open country plays like the city: loot lies about it, hostiles hold it, the helicopters
/// come, and the squad gets out.
#[test]
fn the_open_country_can_be_looted_and_left() {
    for layout in oz_core::worldgen::Layout::ROAM {
        let mut app = app();
        let mut rules = extraction_rules(7);
        rules.recipe = oz_core::worldgen::WorldRecipe::extraction(layout, 7, oz_core::worldgen::Weather::Clear);
        start(&mut app, rules);
        run(&mut app, 1.0, shielded);
        let x = &state(&app).extract;
        assert_eq!((x.started, x.zones.len()), (true, 3), "{layout:?}");
        assert_eq!(oz_sim::extraction::contract::layout(x.run.district), layout, "the run is named after where it is");
        let world = app.world_mut();
        let valuables = world.query::<&Pickup>().iter(world).filter(|p| matches!(p.loot, Loot::Valuable { .. })).count();
        assert!(valuables >= 26, "{layout:?}: only {valuables} valuables");
        let hostiles = world.query::<&Player>().iter(world).filter(|p| p.team == 1).count();
        assert!(hostiles >= 8, "{layout:?}: only {hostiles} hostiles");
        extract_all(&mut app);
        assert_eq!(state(&app).phase, Phase::Won, "{layout:?}");
    }
}
