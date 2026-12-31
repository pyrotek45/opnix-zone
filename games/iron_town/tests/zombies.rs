//! Headless horde-mode tests: rounds, points and buying, downs and revives, game over, the
//! husks' hunt, and the two horde maps' layouts. Husks only ever turn up outside and come in
//! through the windows; every zone opens up door by door; wall guns fit their chalk frames;
//! bot squads play rounds through on both maps; volt husks burst; power-ups are sure to come;
//! the generator, the arc grates and the relay beacons do what they say.

use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, horde_rules};
use oz_core::{
    collide::StaticWorld,
    worldgen::{Layout, World as GameMap, WorldRecipe},
};
use oz_sim::{
    combat::Hit,
    prelude::*,
    zombies::{self, HordeNav, Husk, act, perk},
};
use std::time::Duration;

const FRAME: f32 = 1.0 / 30.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
    app
}

fn start(layout: Layout, squad: u8) -> App {
    let mut app = app();
    let mut rules = horde_rules(1);
    rules.recipe = WorldRecipe::horde(layout);
    rules.team_size = squad;
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(MatchSetup::offline(rules, "TEST"));
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(*app.world().resource::<State<MatchPhase>>().get(), MatchPhase::Active);
    app
}

fn state(app: &App) -> &MatchState {
    app.world().resource::<MatchState>()
}

/// Every husk standing takes a killing hit from `by`.
fn scrap_husks(app: &mut App, by: Option<u8>) -> usize {
    let world = app.world_mut();
    let husks: Vec<Entity> = world.query_filtered::<Entity, With<Husk>>().iter(world).collect();
    for &husk in &husks {
        world.write_message(Hit::plain(husk, 1.0e7, by));
    }
    husks.len()
}

fn run(app: &mut App, seconds: f32, mut each: impl FnMut(&mut App)) {
    for _ in 0..(seconds / FRAME) as usize {
        each(app);
        app.update();
    }
}

/// Puts the local player at `at`, looking along `look`.
fn place(app: &mut App, at: Vec3, look: Vec3) {
    let world = app.world_mut();
    let (mut transform, mut input) = world.query_filtered::<(&mut Transform, &mut PlayerInput), With<LocalPlayer>>().single_mut(world).unwrap();
    transform.translation = at;
    input.yaw = f32::atan2(-look.x, -look.z);
    input.pitch = 0.0;
}

/// Holds Use for `seconds` (as the client does: a press, then "still held" every frame).
fn hold_use(app: &mut App, seconds: f32) {
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Mode(act::USE) });
    run(app, seconds, |app| {
        app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Mode(act::HOLD) });
        invulnerable(app);
    });
}

/// Stands at a machine, facing it.
fn at_machine(app: &mut App, m: &oz_core::worldgen::HordeMachine) {
    place(app, m.pos, -Vec3::new(m.facing.x, 0.0, m.facing.y));
}

fn use_it(app: &mut App) {
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Mode(act::USE) });
    app.update();
    app.update();
}

fn points(app: &App) -> u32 {
    state(app).horde.survivor(0).map_or(0, |s| s.points)
}

fn local_arsenal(app: &mut App) -> Arsenal {
    let world = app.world_mut();
    world.query_filtered::<&Arsenal, With<LocalPlayer>>().single(world).unwrap().clone()
}

#[test]
fn reforged_weapons_buy_repeatable_levels_in_one_atomic_purchase() {
    use oz_core::weapon_progression::{UpgradeTrack, WeaponProgression};

    let mut app = start(Layout::CinderWorks, 1);
    let catalog = app.world().resource::<Content>().clone();
    let layout = app.world().resource::<Map>().horde.clone().unwrap();
    let forge = layout.forge.unwrap();
    let upgraded = zombies::upgraded(&catalog, oz_core::kit::gun::PISTOL).unwrap();
    {
        let world = app.world_mut();
        let mut local = world.query_filtered::<(&mut Arsenal, &mut PlayerInput), With<LocalPlayer>>();
        let (mut arsenal, mut input) = local.single_mut(world).unwrap();
        oz_sim::weapons::grant_weapon(&mut arsenal, &catalog.weapons, upgraded);
        arsenal.current = upgraded as u8;
        input.weapon = upgraded as u8;
        world.resource_mut::<MatchState>().horde.survivor_mut(0).unwrap().points = 20_000;
    }
    let buy = |app: &mut App| {
        app.world_mut().write_message(CommandEvent {
            player: 0,
            command: PlayerCommand::EnhanceWeapon { weapon: upgraded as u8, track: UpgradeTrack::Firepower, count: 5 },
        });
        app.update();
    };
    let quote = WeaponProgression::default().quote(UpgradeTrack::Firepower, 5).unwrap();
    place(&mut app, forge.pos, -Vec3::new(forge.facing.x, 0.0, forge.facing.y));
    buy(&mut app);
    assert_eq!(points(&app), 20_000, "the machine needs power");
    app.world_mut().resource_mut::<MatchState>().horde.power = true;
    let before = local_arsenal(&mut app).weapons[upgraded];
    buy(&mut app);
    let after = local_arsenal(&mut app).weapons[upgraded];
    assert_eq!(after.progression, Some(quote.after));
    assert_eq!(points(&app), 20_000 - quote.cost);
    let definition = &catalog.weapons[upgraded];
    assert!(resolve(definition, &after, &catalog.attachments).damage > resolve(definition, &before, &catalog.attachments).damage);

    let away = app.world().resource::<Map>().ground(0.0, 0.0);
    place(&mut app, away, Vec3::NEG_Z);
    let funds = points(&app);
    buy(&mut app);
    assert_eq!(points(&app), funds);
    assert_eq!(local_arsenal(&mut app).weapons[upgraded].progression, Some(quote.after));
}

#[test]
fn rounds_advance_as_the_husks_fall_and_kills_pay() {
    let mut app = start(Layout::CinderWorks, 1);
    assert_eq!(state(&app).horde.round, 0);
    assert_eq!(points(&app), zombies::START_POINTS);
    let mut seconds = 0.0;
    let mut killed = 0;
    let mut first_wave_summary = None;
    while state(&app).horde.round < 4 {
        killed += scrap_husks(&mut app, Some(0));
        app.update();
        if state(&app).horde.round == 1 && let Some(summary) = state(&app).horde.cleared {
            first_wave_summary = Some(summary);
        }
        seconds += FRAME;
        assert!(seconds < 400.0, "stuck in round {}", state(&app).horde.round);
    }
    let s = state(&app).horde.survivor(0).unwrap().clone();
    println!("round 4 after {seconds:.0} s, {killed} husks, {} points", s.points);
    // Rounds 1-3 send 6 + 8 + 13 husks.
    assert!(killed >= 27, "only {killed} husks in three rounds");
    let summary = first_wave_summary.expect("the completed first wave has a summary during preparation");
    assert_eq!((summary.number, summary.husks), (1, 6));
    assert!(summary.seconds > 0);
    assert!(s.kills as usize >= 27);
    assert!(s.points >= zombies::START_POINTS + 27 * 60, "kills should pay: {}", s.points);
    assert_eq!(state(&app).phase, Phase::Night, "the run is still on");
}

#[test]
fn wall_buys_doors_power_perks_and_the_reforge() {
    let mut app = start(Layout::CinderWorks, 1);
    let layout = app.world().resource::<Map>().horde.clone().unwrap();
    app.world_mut().resource_mut::<MatchState>().horde.survivor_mut(0).unwrap().points = 30_000;
    let keep_clear = |app: &mut App| {
        scrap_husks(app, None);
    };

    // A wall buy in the courtyard.
    let buy = layout.buys.iter().find(|b| b.zone == 0).copied().unwrap();
    let n = Vec3::new(buy.normal.x, 0.0, buy.normal.y);
    place(&mut app, Vec3::new(buy.pos.x, layout.ground, buy.pos.z) + n * 0.7, -n);
    let before = points(&app);
    use_it(&mut app);
    assert!(local_arsenal(&mut app).owns(buy.weapon as usize), "the wall gun should be ours");
    assert_eq!(points(&app), before - buy.price);
    assert_eq!(local_arsenal(&mut app).current, buy.weapon, "and in hand");

    // The first door.
    let door = layout.doors[0];
    let c = door.aabb.center;
    let n = door.normal() * -0.9;
    let side = Vec3::new(n.x, 0.0, n.y);
    place(&mut app, Vec3::new(c.x, layout.ground, c.z) + side, -side);
    let before = points(&app);
    use_it(&mut app);
    assert!(state(&app).horde.door_open(0), "the door should open");
    assert_eq!(points(&app), before - door.price);
    run(&mut app, 0.2, keep_clear);
    let world = app.world_mut();
    assert_eq!(world.query::<&zombies::DoorBlock>().iter(world).filter(|d| d.0 == 0).count(), 0, "nothing blocks an open door");
    assert_eq!(app.world().resource::<HordeNav>().doors & 1, 1, "the husks' map knows");

    // Perks need the power on.
    let machine = layout.perks.iter().find(|m| m.kind == perk::IRON_HIDE).copied().unwrap();
    let face = -Vec3::new(machine.facing.x, 0.0, machine.facing.y);
    place(&mut app, machine.pos, face);
    use_it(&mut app);
    assert!(!state(&app).horde.survivor(0).unwrap().has(perk::IRON_HIDE), "no power, no perk");
    let power = layout.power.unwrap();
    at_machine(&mut app, &power);
    hold_use(&mut app, zombies::CRANK_SECONDS + 0.5);
    assert!(state(&app).horde.power, "cranking the generator should turn the power on");
    place(&mut app, machine.pos, face);
    use_it(&mut app);
    run(&mut app, 0.2, keep_clear);
    assert!(state(&app).horde.survivor(0).unwrap().has(perk::IRON_HIDE));
    let world = app.world_mut();
    let health = *world.query_filtered::<&Health, With<LocalPlayer>>().single(world).unwrap();
    assert_eq!(health.max, 250.0, "iron hide plates you up");

    // The reforge (up on its deck) takes the gun in hand and hands back its reforged twin.
    let forge = layout.forge.unwrap();
    assert!(forge.pos.y > layout.ground + 2.0);
    place(&mut app, forge.pos, -Vec3::new(forge.facing.x, 0.0, forge.facing.y));
    use_it(&mut app);
    assert_eq!(state(&app).horde.forge_phase, zombies::forge_phase::WORKING);
    run(&mut app, 5.0, keep_clear);
    assert_eq!(state(&app).horde.forge_phase, zombies::forge_phase::OFFER);
    use_it(&mut app);
    let content = app.world().resource::<Content>().clone();
    let up = zombies::upgraded(&content, buy.weapon as usize).unwrap();
    let arsenal = local_arsenal(&mut app);
    assert!(arsenal.owns(up) && !arsenal.owns(buy.weapon as usize), "reforged");
    assert!(content.weapons[up].damage > content.weapons[buy.weapon as usize].damage * 2.0);
    assert_ne!(content.weapons[up].name, content.weapons[buy.weapon as usize].name);

    // The crate: pay, wait, take.
    let spot = layout.crates[0];
    place(&mut app, spot.pos, -Vec3::new(spot.facing.x, 0.0, spot.facing.y));
    let before = points(&app);
    use_it(&mut app);
    assert_eq!(points(&app), before - zombies::CRATE_PRICE);
    run(&mut app, 4.5, keep_clear);
    assert_eq!(state(&app).horde.crate_phase, zombies::crate_phase::OFFER);
    let offered = state(&app).horde.crate_weapon as usize;
    use_it(&mut app);
    assert!(local_arsenal(&mut app).owns(offered), "the crate's gun is ours");
    // Hands are full: two guns, the pistol was swapped for it.
    let owned = local_arsenal(&mut app).weapons.iter().filter(|w| w.owned).count();
    assert_eq!(owned, 2, "two guns without a spare socket");
}

#[test]
fn a_bot_gets_a_downed_player_back_up() {
    let mut app = start(Layout::CinderWorks, 2);
    run(&mut app, 1.0, |_| {});
    let world = app.world_mut();
    assert_eq!(world.query_filtered::<&Player, With<Bot>>().iter(world).count(), 1, "one bot fills the squad");
    // Down the human, as a husk would.
    {
        let mut st = app.world_mut().resource_mut::<MatchState>();
        let s = st.horde.survivor_mut(0).unwrap();
        s.down = true;
        s.bleed = zombies::BLEED;
    }
    let mut seconds = 0.0;
    while state(&app).horde.is_down(0) {
        scrap_husks(&mut app, None);
        app.update();
        seconds += FRAME;
        assert!(seconds < 40.0, "the bot never revived us");
        assert_ne!(state(&app).phase, Phase::Lost);
    }
    let bot = state(&app).horde.survivors.iter().find(|s| s.id != 0).unwrap().clone();
    println!("revived after {seconds:.1} s");
    assert_eq!(bot.revives, 1);
    // While down the player crawled with a pistol; back up, the stance comes back.
    let world = app.world_mut();
    let health = *world.query_filtered::<&Health, With<LocalPlayer>>().single(world).unwrap();
    assert!(health.alive() && health.hp >= health.max * 0.99);
}

#[test]
fn a_downed_survivor_can_call_for_help_and_give_up() {
    let mut app = start(Layout::CinderWorks, 2);
    run(&mut app, 1.0, |_| {});
    let send = |app: &mut App, action| {
        app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Mode(action) });
    };
    send(&mut app, zombies::act::GIVE_UP);
    app.update();
    assert!(!state(&app).horde.survivor(0).unwrap().out);

    {
        let mut state = app.world_mut().resource_mut::<MatchState>();
        let survivor = state.horde.survivor_mut(0).unwrap();
        survivor.down = true;
        survivor.bleed = zombies::BLEED;
        survivor.self_revive = 4.0;
    }
    let mut cursor = app.world().resource::<Messages<FxEvent>>().get_cursor_current();
    send(&mut app, zombies::act::USE);
    send(&mut app, zombies::act::USE);
    app.update();
    let notices = cursor.read(app.world().resource::<Messages<FxEvent>>()).filter(|event| {
        matches!(event, FxEvent::Notice { text, .. } if text.ends_with("NEEDS A REVIVE"))
    }).count();
    assert_eq!(notices, 1);

    send(&mut app, zombies::act::GIVE_UP);
    app.update();
    let survivor = state(&app).horde.survivor(0).unwrap();
    assert!(survivor.out && !survivor.down);
    assert_eq!(survivor.self_revive, 0.0);
    let world = app.world_mut();
    let mut local = world.query_filtered::<(&Player, &Health), With<LocalPlayer>>();
    let (player, health) = local.single(world).unwrap();
    assert!(!health.alive());
    assert_eq!(player.deaths, 1);
}

#[test]
fn a_held_use_revives_and_everyone_down_ends_the_run() {
    let mut app = start(Layout::Blackfen, 2);
    run(&mut app, 1.0, |_| {});
    // Down the bot; the human holds Use on it.
    let bot_id = state(&app).horde.survivors.iter().find(|s| s.id != 0).unwrap().id;
    {
        let mut st = app.world_mut().resource_mut::<MatchState>();
        let s = st.horde.survivor_mut(bot_id).unwrap();
        s.down = true;
        s.bleed = zombies::BLEED;
    }
    let world = app.world_mut();
    let bot_at = world.query::<(&Player, &Transform)>().iter(world).find(|(p, _)| p.id == bot_id).unwrap().1.translation;
    let mut seconds = 0.0;
    while state(&app).horde.is_down(bot_id) {
        place(&mut app, bot_at + Vec3::X * 0.8, -Vec3::X);
        app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Mode(act::HOLD) });
        scrap_husks(&mut app, None);
        app.update();
        seconds += FRAME;
        assert!(seconds < 8.0, "holding Use should revive in about four seconds");
    }
    assert!(seconds > 3.0, "a revive takes a moment ({seconds:.1} s)");
    assert_eq!(state(&app).horde.survivor(0).unwrap().revives, 1);

    // Now both go down: the run is over.
    {
        let mut st = app.world_mut().resource_mut::<MatchState>();
        for s in &mut st.horde.survivors {
            s.down = true;
            s.bleed = zombies::BLEED;
        }
    }
    run(&mut app, 0.3, |_| {});
    assert_eq!(state(&app).phase, Phase::Lost, "everyone down ends it");
}

#[test]
fn a_lone_player_bleeds_out_into_game_over_when_husks_get_through() {
    // Stand still and do nothing: the husks tear in through the boards, find the player and
    // claw it down; alone, that is the end.
    let mut app = start(Layout::CinderWorks, 1);
    let full: u32 = state(&app).horde.planks.iter().map(|p| *p as u32).sum();
    let mut seconds = 0.0;
    let mut torn = false;
    let mut was_down = false;
    while state(&app).phase != Phase::Lost {
        app.update();
        seconds += FRAME;
        torn |= state(&app).horde.planks.iter().map(|p| *p as u32).sum::<u32>() < full;
        was_down |= state(&app).horde.is_down(0);
        assert!(seconds < 240.0, "the husks never got the player (round {}, {} left)", state(&app).horde.round, state(&app).horde.left);
    }
    println!("overrun after {seconds:.0} s");
    assert!(torn, "husks tear boards off the windows");
    assert!(was_down, "the player goes down before the end");
    assert_eq!(state(&app).horde.survivor(0).unwrap().downs, 1);
}

#[test]
fn a_husk_deals_damage_once_at_swipe_impact() {
    let mut app = start(Layout::CinderWorks, 1);
    let health = |app: &mut App| {
        let world = app.world_mut();
        world.query_filtered::<&Health, With<LocalPlayer>>().single(world).unwrap().hp
    };
    let initial_health = health(&mut app);
    let husk = (0..3600).find_map(|_| {
        app.update();
        let world = app.world_mut();
        world.query_filtered::<(Entity, &Enemy), With<Husk>>().iter(world)
            .find(|(_, enemy)| enemy.melee_progress == 1).map(|(entity, _)| entity)
    }).expect("a husk engages the player");
    let world = app.world_mut();
    let others: Vec<Entity> = world.query_filtered::<Entity, With<Husk>>().iter(world).filter(|&entity| entity != husk).collect();
    for entity in others {
        world.despawn(entity);
    }

    let impact = (zombies::SWIPE_IMPACT * 255.0).round() as u8;
    let progress = |app: &App| app.world().get::<Enemy>(husk).unwrap().melee_progress;
    let mut hits = 0;
    let mut previous_health = initial_health;
    assert_eq!(health(&mut app), initial_health);
    for _ in 0..30 {
        app.update();
        let step = progress(&app);
        let hp = health(&mut app);
        if hp < previous_health {
            hits += 1;
            assert!(step >= impact, "damage before the claws reach impact");
        }
        previous_health = hp;
        if step == 0 {
            break;
        }
    }
    assert_eq!(progress(&app), 0, "the swipe finishes recovery");
    assert_eq!(hits, 1, "a complete swipe damages the player once");
}

fn statics(map: &GameMap) -> StaticWorld {
    let mut s = StaticWorld::new(map.recipe.half_extent);
    for b in map.solids() {
        s.add(b);
    }
    s
}

#[test]
fn horde_maps_connect_through_their_doors() {
    for layout in Layout::horde_maps() {
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let lay = map.horde.clone().unwrap();
        let what = format!("{layout:?}");
        let ground = |p: Vec2| Vec3::new(p.x, lay.ground, p.y);
        let start = ground(map.spawn);
        // A zone's middle, on its own storey.
        let floor = |z: usize| lay.zones[z].levels.map_or(lay.ground, |(low, _)| if low == f32::MIN { lay.ground } else { low + 1.0 });
        let center = |z: usize| {
            let p = lay.zones[z].point(0.5, 0.5);
            let y = floor(z);
            // (The ground of a yard rolls.)
            Vec3::new(p.x, if y == lay.ground { y.max(map.height(p.x, p.y)) } else { y }, p.y)
        };
        let reaches = |nav: &mut HordeNav, to: Vec3| nav.path(start, to).is_some_and(|p| p.last().unwrap().xz().distance(to.xz()) < 1.6 && (p.last().unwrap().y - to.y).abs() < 1.0);
        // Doors shut: the start zone is sealed off from the rest.
        let mut shut = HordeNav::build(&map, &lay, 0);
        for z in 1..lay.zones.len() {
            assert!(!reaches(&mut shut, center(z)), "{what}: zone {} reachable with every door shut", lay.zones[z].name);
        }
        // Doors open: everything that matters can be walked to.
        let mut open = HordeNav::build(&map, &lay, u64::MAX);
        let mut spots: Vec<(String, Vec3)> = Vec::new();
        for (i, w) in lay.windows.iter().enumerate() {
            spots.push((format!("window {i}"), w.inside));
        }
        for (i, m) in lay.machines().enumerate() {
            spots.push((format!("machine {i}"), m.pos));
        }
        for (i, t) in lay.traps.iter().enumerate() {
            spots.push((format!("trap {i}"), ground(Vec2::new((t.floor.0 + t.floor.1) * 0.5, (t.floor.2 + t.floor.3) * 0.5))));
        }
        for (i, b) in lay.buys.iter().enumerate() {
            let at = b.pos.xz() + b.normal * 0.7;
            spots.push((format!("wall buy {i}"), Vec3::new(at.x, floor(b.zone as usize), at.y)));
        }
        for z in 0..lay.zones.len() {
            spots.push((lay.zones[z].name.to_string(), center(z)));
        }
        for (name, at) in spots {
            assert!(open.nav.walkable(at) || reaches(&mut open, at), "{what}: {name} at {at:?} is not on the floor");
            assert!(reaches(&mut open, at), "{what}: cannot walk to {name} at {at:?}");
        }
        // The spawn is clear and the budgets are sane.
        let s = statics(&map);
        assert!(!s.blocked(start.x, start.z, start.y, 1.7, 0.35), "{what}: spawn blocked");
        assert!(map.blocks.len() < if layout == Layout::Isle { 7000 } else { 4000 }, "{what}: {} blocks", map.blocks.len());
        println!("{what}: {} blocks, {} windows, {} doors, {} wall buys", map.blocks.len(), lay.windows.len(), lay.doors.len(), lay.buys.len());
    }
}

/// Buying the doors one at a time from the start zone outward opens every zone in turn: each
/// zone is sealed until a door into it is bought, and walkable (with its windows, wall guns
/// and machines) right after. The last zones out hold the reforge and cost the most to reach.
#[test]
fn every_zone_opens_up_door_by_door() {
    for layout in Layout::horde_maps() {
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let lay = map.horde.clone().unwrap();
        let what = format!("{layout:?}");
        let ground = |p: Vec2| Vec3::new(p.x, lay.ground, p.y);
        let start = ground(map.spawn);
        // A zone's middle, on its own storey.
        let floor = |z: usize| lay.zones[z].levels.map_or(lay.ground, |(low, _)| if low == f32::MIN { lay.ground } else { low + 1.0 });
        let center = |z: usize| {
            let p = lay.zones[z].point(0.5, 0.5);
            let y = floor(z);
            // (The ground of a yard rolls.)
            Vec3::new(p.x, if y == lay.ground { y.max(map.height(p.x, p.y)) } else { y }, p.y)
        };
        let reaches = |nav: &mut HordeNav, to: Vec3| nav.path(start, to).is_some_and(|p| p.last().unwrap().xz().distance(to.xz()) < 1.6 && (p.last().unwrap().y - to.y).abs() < 1.0);
        let mut doors = 0u64;
        let mut zones = 1u64;
        let mut nav = HordeNav::build(&map, &lay, 0);
        // Cheapest door out of what is open first, the way a squad would go.
        let mut order = Vec::new();
        loop {
            let next = lay
                .doors
                .iter()
                .enumerate()
                .filter(|(_, d)| (zones >> d.zones.0) & 1 != (zones >> d.zones.1) & 1)
                .min_by_key(|(i, d)| (d.price, *i))
                .map(|(i, d)| (i, *d));
            let Some((i, door)) = next else { break };
            let fresh = if zones & (1 << door.zones.0) != 0 { door.zones.1 } else { door.zones.0 } as usize;
            assert!(!reaches(&mut nav, center(fresh)), "{what}: {} is open before door {i} is bought", lay.zones[fresh].name);
            doors |= 1 << i;
            zones |= 1 << fresh;
            order.push((lay.zones[fresh].name, door.price));
            nav = HordeNav::build(&map, &lay, doors);
            if !reaches(&mut nav, center(fresh)) {
                let c = door.aabb.center - Vec3::Y * door.aabb.half.y;
                let n = Vec3::new(door.normal().x, 0.0, door.normal().y);
                for d in [-12.0, -6.0, -3.0, -1.5, -0.6, 0.0, 0.6, 1.5, 3.0, 6.0] {
                    println!("  {d} m past door {i}: {}", reaches(&mut nav, c + n * d));
                }
            }
            assert!(reaches(&mut nav, center(fresh)), "{what}: door {i} at {:?} should open {} (to {:?})", door.aabb.center, lay.zones[fresh].name, center(fresh));
            let mut spots: Vec<(String, Vec3)> = Vec::new();
            for (k, w) in lay.windows.iter().enumerate().filter(|(_, w)| w.zone as usize == fresh) {
                spots.push((format!("window {k}"), w.inside));
            }
            for (k, b) in lay.buys.iter().enumerate().filter(|(_, b)| b.zone as usize == fresh) {
                let at = b.pos.xz() + b.normal * 0.7;
                spots.push((format!("wall buy {k}"), Vec3::new(at.x, floor(fresh), at.y)));
            }
            for (k, m) in lay.machines().enumerate().filter(|(_, m)| m.zone as usize == fresh) {
                spots.push((format!("machine {k}"), m.pos));
            }
            for (name, at) in spots {
                assert!(reaches(&mut nav, at), "{what}: {name} in {} out of reach once it opens", lay.zones[fresh].name);
            }
        }
        println!("{what}: {order:?}");
        assert_eq!(zones.count_ones() as usize, lay.zones.len(), "{what}: some zone never opens");
        // The reforge is in one of the last zones to open, behind the dearest doors.
        let forge = lay.forge.unwrap().zone as usize;
        let rank = order.iter().position(|(name, _)| *name == lay.zones[forge].name).unwrap();
        assert!(rank + 3 >= order.len(), "{what}: the reforge opens too early ({rank} of {})", order.len());
        let dearest = lay.doors.iter().map(|d| d.price).max().unwrap();
        assert!(lay.doors.iter().filter(|d| d.zones.0 as usize == forge || d.zones.1 as usize == forge).all(|d| d.price == dearest), "{what}: the way to the reforge should cost the most");
        // Loops: more doors than zones, so the door graph has cycles to run round.
        assert!(lay.doors.len() > lay.zones.len(), "{what}: dead ends");
    }
}

#[test]
fn the_generator_arc_grates_and_relay_beacons() {
    for layout in Layout::horde_maps() {
        let what = format!("{layout:?}");
        let mut app = start(layout, 1);
        let lay = app.world().resource::<Map>().horde.clone().unwrap();
        {
            let mut st = app.world_mut().resource_mut::<MatchState>();
            st.horde.doors = u64::MAX;
            st.horde.survivor_mut(0).unwrap().points = 50_000;
        }
        // Without the power a grate stays dead.
        let trap = lay.traps[0];
        at_machine(&mut app, &trap.panel);
        let before = points(&app);
        use_it(&mut app);
        assert_eq!(state(&app).horde.traps[0], 0.0, "{what}: a grate needs power");
        assert_eq!(points(&app), before);

        // The generator: a tap does nothing; it takes a few seconds of cranking.
        let power = lay.power.unwrap();
        at_machine(&mut app, &power);
        use_it(&mut app);
        assert!(!state(&app).horde.power, "{what}: a tap does not restart the generator");
        hold_use(&mut app, zombies::CRANK_SECONDS * 0.5);
        let charge = state(&app).horde.charge;
        assert!(!state(&app).horde.power && charge > 0.3 && charge < 0.7, "{what}: halfway cranked ({charge:.2})");
        hold_use(&mut app, zombies::CRANK_SECONDS * 0.5 + 0.4);
        assert!(state(&app).horde.power, "{what}: cranked long enough, the power comes back");

        // Wait for a husk, then set the grate going and drop the husk on it.
        let mut seconds = 0.0;
        let husk = loop {
            invulnerable(&mut app);
            app.update();
            seconds += FRAME;
            assert!(seconds < 30.0, "{what}: no husk turned up");
            let world = app.world_mut();
            if let Some(e) = world.query_filtered::<Entity, With<Husk>>().iter(world).next() {
                break e;
            }
        };
        at_machine(&mut app, &trap.panel);
        let before = points(&app);
        use_it(&mut app);
        assert!(state(&app).horde.trap(0).0, "{what}: the grate is live");
        assert_eq!(points(&app), before - zombies::TRAP_PRICE);
        let (x0, x1, z0, z1) = trap.floor;
        {
            let world = app.world_mut();
            world.get_mut::<Transform>(husk).unwrap().translation = Vec3::new((x0 + x1) * 0.5, lay.ground, (z0 + z1) * 0.5);
            world.get_mut::<Husk>(husk).unwrap().phase = zombies::Phase2::Hunt;
        }
        run(&mut app, 0.5, invulnerable);
        let world = app.world_mut();
        assert!(world.get::<Health>(husk).is_none_or(|h| !h.alive()), "{what}: the grate fries a husk on it");
        // It runs out, cools down (and will not start again meanwhile), and is ready again.
        run(&mut app, zombies::TRAP_SECONDS, invulnerable);
        let (running, left) = state(&app).horde.trap(0);
        assert!(!running && left > 0.0, "{what}: the grate cools down after its run");
        let before = points(&app);
        use_it(&mut app);
        assert_eq!(points(&app), before, "{what}: no paying for a grate that is cooling");
        run(&mut app, zombies::TRAP_COOLDOWN, invulnerable);
        assert_eq!(state(&app).horde.trap(0), (false, 0.0), "{what}: ready again");

        // Relays: each one pays; the last pays everyone and leaves a power-up.
        let n = lay.relays.len();
        for (i, relay) in lay.relays.iter().enumerate() {
            at_machine(&mut app, relay);
            let (before, drops) = (points(&app), state(&app).horde.drops.len());
            use_it(&mut app);
            assert!(state(&app).horde.relay_on(i), "{what}: relay {i} switches on");
            let gained = points(&app) - before;
            if i + 1 < n {
                assert!(gained >= zombies::RELAY_POINTS, "{what}: relay {i} pays");
            } else {
                assert!(gained >= zombies::RELAY_POINTS + zombies::RELAY_BONUS, "{what}: the whole network pays a bonus");
                assert!(state(&app).horde.drops.len() > drops, "{what}: and leaves a power-up");
            }
            // A second press does nothing.
            let before = points(&app);
            use_it(&mut app);
            assert_eq!(points(&app), before);
        }
    }
}

/// The wonder weapon: the altar will not build it until all three parts are found; then it
/// does, for points, once per robot; and the salvage crate never hands it out.
#[test]
fn wonder_weapons_are_built_from_their_parts() {
    for layout in Layout::horde_maps() {
        let what = format!("{layout:?}");
        let mut app = start(layout, 1);
        let lay = app.world().resource::<Map>().horde.clone().unwrap();
        let wonder = app.world().resource::<Content>().wonder.expect("every horde map has a wonder weapon");
        {
            let mut st = app.world_mut().resource_mut::<MatchState>();
            st.horde.doors = u64::MAX;
            st.horde.survivor_mut(0).unwrap().points = 50_000;
        }
        let altar = lay.altar.unwrap();
        at_machine(&mut app, &altar);
        let before = points(&app);
        use_it(&mut app);
        assert!(!local_arsenal(&mut app).owns(wonder), "{what}: no building it without the parts");
        assert_eq!(points(&app), before);
        for (i, part) in lay.parts.iter().enumerate() {
            at_machine(&mut app, part);
            use_it(&mut app);
            assert!(state(&app).horde.parts & (1 << i) != 0, "{what}: part {i} picked up");
        }
        at_machine(&mut app, &altar);
        use_it(&mut app);
        assert!(local_arsenal(&mut app).owns(wonder), "{what}: built once every part is in");
        assert_eq!(points(&app), before - zombies::WONDER_PRICE);
        let before = points(&app);
        use_it(&mut app);
        assert_eq!(points(&app), before, "{what}: one each");
    }
}

#[test]
fn shooting_every_curio_wakes_the_map() {
    for layout in Layout::horde_maps() {
        let what = format!("{layout:?}");
        let mut app = start(layout, 1);
        let lay = app.world().resource::<Map>().horde.clone().unwrap();
        assert_eq!(lay.curios.len(), 3, "{what}");
        let before = points(&app);
        let shoot = |app: &mut App, from: Vec3, to: Vec3| {
            app.world_mut().write_message(FxEvent::Shot { by: 0, sound: Voice::Pistol, from, to, beam: false, tracer: Paint::Glow, quiet: false, muzzle_flash: 0, local: false });
            app.update();
            app.update();
        };
        // A near miss does nothing.
        let first = lay.curios[0];
        shoot(&mut app, first + Vec3::new(3.0, 0.6, 0.0), first + Vec3::new(-3.0, 0.6, 0.0));
        assert_eq!(state(&app).horde.curios, 0, "{what}: a miss");
        for (i, curio) in lay.curios.iter().enumerate() {
            shoot(&mut app, *curio + Vec3::new(4.0, 1.0, 0.5), *curio - Vec3::new(4.0, 1.0, 0.5));
            assert!(state(&app).horde.curios & (1 << i) != 0, "{what}: curio {i} shot");
            if i + 1 < lay.curios.len() {
                assert_eq!(points(&app), before, "{what}: nothing until the last");
            }
        }
        assert_eq!(points(&app), before + zombies::CURIO_BONUS, "{what}: the reward");
        // The power-ups land at the shooter's feet: picked up at once.
        let h = &state(&app).horde;
        assert!(h.double > 0.0 || h.drops.iter().any(|d| d.kind == zombies::drop::DOUBLE), "{what}: double scrap");
        // Shooting them again pays nothing more.
        shoot(&mut app, lay.curios[0] + Vec3::X * 4.0, lay.curios[0] - Vec3::X * 4.0);
        assert_eq!(points(&app), before + zombies::CURIO_BONUS, "{what}: once only");
    }
}

#[test]
fn both_maps_run_rounds() {
    for layout in Layout::horde_maps() {
        let mut app = start(layout, 1);
        let mut seconds = 0.0;
        while state(&app).horde.round < 2 {
            scrap_husks(&mut app, Some(0));
            app.update();
            seconds += FRAME;
            assert!(seconds < 200.0, "{layout:?}: round 1 never ended");
        }
    }
}

/// Keeps every robot topped up so the husks can be watched all the way in.
fn invulnerable(app: &mut App) {
    let world = app.world_mut();
    for mut health in world.query_filtered::<&mut Health, With<Player>>().iter_mut(world) {
        health.hp = health.max;
    }
    let mut st = world.resource_mut::<MatchState>();
    for s in &mut st.horde.survivors {
        s.down = false;
        s.out = false;
    }
}

/// Watches every husk from the moment it turns up: where it appears, the way it comes in,
/// and whether it gets to the squad. Husks that reach a robot are scrapped (by player 0).
#[derive(Default)]
struct Watch {
    /// Per husk: inside yet, reached a robot yet.
    seen: std::collections::HashMap<Entity, (bool, bool)>,
    spawned: usize,
    reached: usize,
    climbed: usize,
    teleports: usize,
    /// Where each husk was last seen inside (to say where a stuck one got stuck).
    last: std::collections::HashMap<Entity, Vec3>,
}

impl Watch {
    fn step(&mut self, app: &mut App, what: &str) {
        let layout = app.world().resource::<Map>().horde.clone().unwrap();
        let world = app.world_mut();
        let robots: Vec<Vec3> = world.query_filtered::<&Transform, With<Player>>().iter(world).map(|t| t.translation).collect();
        let mut scrap = Vec::new();
        for (entity, transform, husk, enemy) in world.query::<(Entity, &Transform, &Husk, &oz_sim::enemy::Enemy)>().iter(world) {
            let at = transform.translation;
            let inside = layout.zone_at(at.xz()).is_some();
            let fresh = !self.seen.contains_key(&entity);
            // A husk that loses its legs comes back as a crawler right where it fell.
            let crawler = enemy.kind == zombies::kind::CRAWLER;
            if fresh && !crawler {
                self.spawned += 1;
                assert!(!inside, "{what}: a husk appeared inside the walls at {at:?} ({:?})", husk.phase);
                assert!(matches!(husk.phase, zombies::Phase2::Approach { .. }), "{what}: a husk started as {:?}", husk.phase);
                // Out in the open, clear of every building by a margin.
                for z in &layout.zones {
                    assert!(!z.within(at.xz(), 1.0), "{what}: a husk appeared right beside {} at {at:?}", z.name);
                }
            }
            let entry = self.seen.entry(entity).or_insert((crawler, false));
            match husk.phase {
                zombies::Phase2::Approach { .. } | zombies::Phase2::Tear { .. } => {
                    assert!(!inside, "{what}: a husk outside the boards is inside a zone at {at:?}");
                    if entry.0 && !fresh {
                        // In, and then out again: only a stuck husk is put back out.
                        self.teleports += 1;
                        entry.0 = false;
                        println!("{what}: husk stuck near {:?}, put back out", self.last.get(&entity));
                    }
                }
                zombies::Phase2::Climb { .. } => {
                    if !entry.0 {
                        self.climbed += 1;
                    }
                    entry.0 = true;
                }
                zombies::Phase2::Hunt => {
                    assert!(entry.0, "{what}: a husk is hunting inside without having climbed in at {at:?}");
                }
            }
            if inside {
                self.last.insert(entity, at);
            }
            if inside && robots.iter().any(|r| r.distance(at) < 2.2) {
                if !entry.1 {
                    entry.1 = true;
                    if !crawler {
                        self.reached += 1;
                    }
                }
                scrap.push(entity);
            }
        }
        for husk in scrap {
            world.write_message(Hit::plain(husk, 1.0e7, Some(0)));
        }
    }
}

#[test]
fn husks_only_come_in_through_the_windows_and_reach_the_squad() {
    for layout in Layout::horde_maps() {
        for all_open in [false, true] {
            let what = format!("{layout:?}{}", if all_open { " (every door open)" } else { "" });
            let mut app = start(layout, 1);
            if all_open {
                app.world_mut().resource_mut::<MatchState>().horde.doors = u64::MAX;
            }
            let mut watch = Watch::default();
            let mut seconds = 0.0;
            while state(&app).horde.round < 4 {
                invulnerable(&mut app);
                watch.step(&mut app, &what);
                app.update();
                seconds += FRAME;
                assert!(seconds < 600.0, "{what}: stalled in round {} with {} left ({} in, {} reached)", state(&app).horde.round, state(&app).horde.left, watch.climbed, watch.reached);
            }
            println!("{what}: {} husks, {} climbed in, {} reached the player, {} put back out, {seconds:.0} s", watch.spawned, watch.climbed, watch.reached, watch.teleports);
            assert!(watch.spawned >= 27, "{what}: rounds 1-3 send at least 27 husks");
            assert!(watch.climbed * 10 >= watch.spawned * 9, "{what}: most husks climb in through a window");
            assert!(watch.reached * 10 >= watch.spawned * 8, "{what}: most husks find the player");
            assert!(watch.teleports * 10 <= watch.spawned, "{what}: {} husks got stuck and were put back out", watch.teleports);
        }
    }
}

#[test]
fn every_window_leads_husks_to_the_squad() {
    for layout in Layout::horde_maps() {
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let lay = map.horde.clone().unwrap();
        let what = format!("{layout:?}");
        let start = Vec3::new(map.spawn.x, lay.ground, map.spawn.y);
        let mut shut = HordeNav::build(&map, &lay, 0);
        let mut open = HordeNav::build(&map, &lay, u64::MAX);
        let s = statics(&map);
        for (i, w) in lay.windows.iter().enumerate() {
            // The way in from where they turn up is open ground.
            assert!(lay.zone_at(w.spawn.xz()).is_none(), "{what}: window {i} spawns husks inside");
            assert!(!s.blocked(w.spawn.x, w.spawn.z, w.spawn.y + 0.2, 1.4, 0.45), "{what}: window {i}'s spawn is in something");
            assert!(w.spawn.xz().distance(w.outside.xz()) >= 3.0, "{what}: window {i}'s husks turn up right at the boards");
            // Once through, a path to the squad's start.
            let nav = if w.zone == 0 { &mut shut } else { &mut open };
            let path = nav.path(w.inside, start);
            assert!(path.is_some_and(|p| p.last().unwrap().xz().distance(start.xz()) < 1.6), "{what}: no way from window {i} (zone {}) to the start", w.zone);
        }
        let zone0 = lay.windows.iter().filter(|w| w.zone == 0).count();
        assert!(zone0 >= 3, "{what}: the start zone needs a few windows, has {zone0}");
    }
}

#[test]
fn wall_guns_fit_their_chalk_frames() {
    use oz_core::worldgen::{CHALK_FRAME, chalk_fit};
    for layout in Layout::horde_maps() {
        let app = start(layout, 1);
        let lay = app.world().resource::<Map>().horde.clone().unwrap();
        let content = app.world().resource::<Content>().clone();
        for buy in &lay.buys {
            let def = &content.weapons[buy.weapon as usize];
            let model = oz_core::arsenal::assemble(def, &def.defaults);
            let (lo, hi) = model.bounds().expect("a gun has a model");
            let (scale, mid) = chalk_fit(lo, hi);
            // Drawn as (p - mid) * scale round the frame's centre: along the wall is Z, up is Y.
            let (a, b) = ((lo - mid) * scale, (hi - mid) * scale);
            let room = CHALK_FRAME * 0.5;
            assert!(a.z >= -room.x && b.z <= room.x, "{layout:?}: {} runs out of its frame ({:.2}..{:.2} of {:.2})", def.name, a.z, b.z, room.x);
            assert!(a.y >= -room.y && b.y <= room.y, "{layout:?}: {} sticks out of its frame ({:.2}..{:.2} of {:.2})", def.name, a.y, b.y, room.y);
            assert!((a.z + b.z).abs() < 1e-3 && (a.y + b.y).abs() < 1e-3, "{layout:?}: {} is off centre", def.name);
            // Big enough to make out: it fills most of the frame one way or the other.
            let fill = ((b.z - a.z) / CHALK_FRAME.x).max((b.y - a.y) / CHALK_FRAME.y);
            println!("{layout:?}: {} scale {scale:.2} fills {fill:.2}", def.name);
            assert!(fill > 0.65, "{layout:?}: {} is lost in its frame ({fill:.2})", def.name);
        }
    }
}

#[test]
fn a_full_squad_of_bots_plays_rounds_without_stalling() {
    // One human (kept standing, never shooting) and three bots: the bots do the work, on
    // both maps, to round six.
    for layout in Layout::horde_maps() {
        let mut app = start(layout, 4);
        let mut seconds = 0.0;
        while state(&app).horde.round < 6 {
            invulnerable(&mut app);
            app.update();
            seconds += FRAME;
            let match_state = state(&app);
            assert!(!match_state.over(), "{layout:?}: protected squad lost round {}", match_state.horde.round);
            if seconds >= 1200.0 {
                let world = app.world_mut();
                let squad: Vec<_> = world.query::<(&Player, &Transform, &Arsenal, &PlayerInput)>()
                    .iter(world).map(|(p, t, arsenal, input)| {
                        (p.id, t.translation, p.lost, arsenal.current, arsenal.shots, arsenal.reload,
                         arsenal.state().map(|w| (w.ammo, w.reserve)), input.buttons, input.yaw, input.pitch)
                    }).collect();
                let husks: Vec<_> = world.query_filtered::<(&Transform, &oz_sim::enemy::Enemy, &Health), With<Husk>>()
                    .iter(world).map(|(t, enemy, health)| (t.translation, enemy.kind, health.hp)).collect();
                panic!("{layout:?}: stalled in round {} with {} left. Squad {squad:?}. Husks {husks:?}", state(&app).horde.round, state(&app).horde.left);
            }
        }
        let st = state(&app);
        let bots: u32 = st.horde.survivors.iter().filter(|s| s.id != 0).map(|s| s.kills as u32).sum();
        println!("{layout:?}: round 6 after {seconds:.0} s; bots scrapped {bots}, {} in all", st.horde.kills);
        assert!(bots >= 60, "{layout:?}: the bots should do the killing ({bots})");
    }
}

#[test]
fn horde_bots_fill_the_squad_and_hold_without_a_human_leader() {
    for layout in Layout::horde_maps() {
        let mut app = app();
        let mut rules = horde_rules(11);
        rules.recipe = WorldRecipe::horde(layout);
        rules.team_size = 4;
        let mut setup = MatchSetup::offline(rules, "OBSERVER");
        setup.carry = Some(Carry { observing: true, ..Default::default() });
        app.world_mut().resource_mut::<PendingMatch>().0 = Some(setup);
        for _ in 0..10 {
            app.update();
        }
        let match_state = state(&app);
        assert_eq!(match_state.roster.len(), 4, "{layout:?}");
        assert!(match_state.roster.iter().all(|player| player.bot), "{layout:?}");
        for _ in 0..(300.0 / FRAME) as usize {
            if state(&app).horde.round >= 3 {
                break;
            }
            assert!(!state(&app).over(), "{layout:?}: squad lost in round {}", state(&app).horde.round);
            app.update();
        }
        assert!(state(&app).horde.round >= 3, "{layout:?}: squad did not finish two waves");
    }
}

#[test]
fn volt_husks_burst_and_lockdown_boards_up() {
    let mut app = start(Layout::Blackfen, 1);
    // Skip ahead to the first round with volt husks.
    {
        let mut st = app.world_mut().resource_mut::<MatchState>();
        st.horde.round = zombies::VOLT_ROUND - 1;
        st.horde.rest = 0.1;
    }
    let mut volt = None;
    let mut seconds = 0.0;
    while volt.is_none() {
        invulnerable(&mut app);
        app.update();
        seconds += FRAME;
        assert!(seconds < 120.0, "no volt husk in round {}", zombies::VOLT_ROUND);
        let world = app.world_mut();
        volt = world.query::<(Entity, &oz_sim::enemy::Enemy)>().iter(world).find(|(_, e)| e.kind == zombies::kind::VOLT).map(|(e, _)| e);
    }
    // Bring it right up to the player, with a plain husk beside it, and scrap it.
    let world = app.world_mut();
    let me = world.query_filtered::<&Transform, With<LocalPlayer>>().single(world).unwrap().translation;
    let other = world.query::<(Entity, &oz_sim::enemy::Enemy)>().iter(world).find(|(_, e)| e.kind == zombies::kind::HUSK).map(|(e, _)| e);
    world.get_mut::<Transform>(volt.unwrap()).unwrap().translation = me + Vec3::X * 1.5;
    if let Some(other) = other {
        world.get_mut::<Transform>(other).unwrap().translation = me + Vec3::X * 2.5;
    }
    world.write_message(Hit::plain(volt.unwrap(), 1.0e7, Some(0)));
    let before = state(&app).horde.survivor(0).unwrap().kills;
    for _ in 0..4 {
        app.update();
    }
    let world = app.world_mut();
    let health = *world.query_filtered::<&Health, With<LocalPlayer>>().single(world).unwrap();
    assert!(health.hp <= health.max - zombies::VOLT_PLAYER_DAMAGE + 0.1, "the burst hurts a robot close by ({})", health.hp);
    if other.is_some() {
        assert!(state(&app).horde.survivor(0).unwrap().kills >= before + 2, "the burst takes the husk beside it too");
    }

    // A lockdown boards every open window back up.
    {
        let mut st = app.world_mut().resource_mut::<MatchState>();
        for p in &mut st.horde.planks {
            *p = 0;
        }
        st.horde.drops.push(zombies::Drop { kind: zombies::drop::LOCKDOWN, at: me + Vec3::Y * 0.9, ttl: 10.0 });
    }
    place(&mut app, me, Vec3::NEG_Z);
    app.update();
    let lay = app.world().resource::<Map>().horde.clone().unwrap();
    for (i, w) in lay.windows.iter().enumerate() {
        if w.zone == 0 {
            assert!(state(&app).horde.planks[i] >= zombies::PLANKS - 1, "window {i} boarded up again");
        }
    }
}

#[test]
fn power_ups_are_sure_to_come() {
    let mut app = start(Layout::CinderWorks, 1);
    let mut seen = 0;
    let mut kills = 0;
    let mut seconds = 0.0;
    while kills < zombies::drop_every(1) as usize * 3 {
        let before = state(&app).horde.drops.len();
        kills += scrap_husks(&mut app, Some(0));
        app.update();
        seen += state(&app).horde.drops.len().saturating_sub(before);
        seconds += FRAME;
        assert!(seconds < 600.0);
    }
    assert!(seen >= 2, "{kills} kills and only {seen} power-ups");
}

#[test]
fn a_bot_buys_ammo_off_the_wall_with_its_points() {
    let mut app = start(Layout::CinderWorks, 2);
    run(&mut app, 1.0, |_| {});
    let map = app.world().resource::<Map>().0.clone();
    let layout = map.horde.as_deref().unwrap();
    let content = app.world().resource::<Content>().clone();
    let buy = layout.buys.iter().find(|b| b.zone == 0).copied().expect("a wall buy in the first zone");
    let weapon = buy.weapon as usize;
    let world = app.world_mut();
    let (bot, id) = world.query_filtered::<(Entity, &Player), With<Bot>>().iter(world).map(|(e, p)| (e, p.id)).next().unwrap();
    // The bot carries that wall's gun, out of ammo, and has points to spend.
    {
        let mut arsenal = app.world_mut().get_mut::<Arsenal>(bot).unwrap();
        oz_sim::weapons::grant_weapon(&mut arsenal, &content.weapons, weapon);
        arsenal.weapons[weapon].ammo = 0;
        arsenal.weapons[weapon].reserve = 0;
    }
    app.world_mut().resource_mut::<MatchState>().horde.survivor_mut(id).unwrap().points = 5000;
    // The squad stands a few steps from the wall.
    let n = Vec3::new(buy.normal.x, 0.0, buy.normal.y);
    let near = Vec3::new(buy.pos.x, map.height(buy.pos.x, buy.pos.z), buy.pos.z) + n * 3.0;
    place(&mut app, near, -n);
    app.world_mut().get_mut::<Transform>(bot).unwrap().translation = near + n.cross(Vec3::Y) * 1.5;
    let mut seconds = 0.0;
    while app.world().get::<Arsenal>(bot).unwrap().weapons[weapon].reserve == 0 {
        scrap_husks(&mut app, None);
        invulnerable(&mut app);
        app.update();
        seconds += FRAME;
        assert!(seconds < 20.0, "the bot never bought ammo for its empty {}", content.weapons[weapon].name);
    }
    let points = state(&app).horde.survivor(id).unwrap().points;
    println!("bought ammo after {seconds:.1} s, {points} points left");
    assert!(points < 5000, "the ammo was paid for");
}

#[test]
fn a_husk_that_walks_up_to_a_robot_standing_still_hits_it() {
    let mut app = start(Layout::CinderWorks, 1);
    let me = |app: &mut App| {
        let world = app.world_mut();
        let (t, h) = world.query_filtered::<(&Transform, &Health), With<LocalPlayer>>().single(world).unwrap();
        (t.translation, h.hp)
    };
    // Wait for the first husk to come within arm's length of the player, who never moves.
    let close = (0..7200).any(|_| {
        app.update();
        let (at, _) = me(&mut app);
        let world = app.world_mut();
        world.query_filtered::<&Transform, With<Husk>>().iter(world).any(|t| t.translation.xz().distance(at.xz()) < 2.0)
    });
    assert!(close, "no husk ever reached the player");
    let (_, before) = me(&mut app);
    let hit = (0..(4.0 / (1.0 / 30.0)) as usize).any(|_| {
        app.update();
        me(&mut app).1 < before
    });
    assert!(hit, "a husk stood next to the player for four seconds without landing a blow");
}

#[test]
fn the_gun_bench_and_the_mod_bench_upgrade_any_gun_without_power() {
    use oz_core::{arsenal::ModKind, weapon_progression::{UpgradeTrack, WeaponProgression}};
    for layout in Layout::horde_maps() {
        let mut app = start(layout, 1);
        let catalog = app.world().resource::<Content>().clone();
        let map = app.world().resource::<Map>().horde.clone().unwrap();
        let (bench, mod_bench) = (map.bench.expect("a gun bench"), map.mod_bench.expect("a mod bench"));
        assert!(bench.zone == 0 && mod_bench.zone == 0, "both benches are in the starting room");
        let gun = local_arsenal(&mut app).current as usize;
        assert!(!zombies::is_upgraded(&catalog, gun), "a stock gun");
        app.world_mut().resource_mut::<MatchState>().horde.survivor_mut(0).unwrap().points = 50_000;
        assert!(!state(&app).horde.power);

        // The gun bench: no power, no reforge needed.
        at_machine(&mut app, &bench);
        let quote = WeaponProgression::default().quote(UpgradeTrack::Firepower, 5).unwrap();
        app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::EnhanceWeapon { weapon: gun as u8, track: UpgradeTrack::Firepower, count: 5 } });
        app.update();
        assert_eq!(local_arsenal(&mut app).weapons[gun].progression, Some(quote.after), "{layout:?}");
        assert_eq!(points(&app), 50_000 - quote.cost);

        // The mod bench: fit a mod, level it, and only three kinds fit.
        at_machine(&mut app, &mod_bench);
        let fit = |app: &mut App, kind| {
            app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::FitMod { weapon: gun as u8, kind } });
            app.update();
        };
        fit(&mut app, ModKind::Arc);
        fit(&mut app, ModKind::Arc);
        let weapon = local_arsenal(&mut app).weapons[gun];
        assert_eq!(weapon.mod_level(ModKind::Arc), 2, "{layout:?}");
        for kind in [ModKind::Frost, ModKind::Heavy, ModKind::Venom] {
            fit(&mut app, kind);
        }
        let weapon = local_arsenal(&mut app).weapons[gun];
        assert_eq!((weapon.mod_level(ModKind::Frost), weapon.mod_level(ModKind::Heavy), weapon.mod_level(ModKind::Venom)), (1, 1, 0), "three slots");
        // Away from the bench nothing is sold.
        let funds = points(&app);
        at_machine(&mut app, &bench);
        fit(&mut app, ModKind::Frost);
        assert_eq!(points(&app), funds);
    }
}

/// A husk up on a crate or counter whose robot is down on the floor beside it climbs back
/// down and gets to it: it never sinks into the side of the block on the way down and
/// stands there stuck.
#[test]
fn a_husk_climbs_down_off_a_block_to_reach_its_robot() {
    for layout in Layout::horde_maps() {
        let mut app = start(layout, 1);
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let lay = map.horde.clone().unwrap();
        let ground = lay.ground;
        let walls = statics(&map);
        // A waist-high block well inside the map with open floor along one side of it.
        let open = |p: Vec3| !walls.blocked(p.x, p.z, p.y, 1.6, 0.45) && (map.height(p.x, p.z) - ground).abs() < 0.05 && lay.zone_at(p.xz()).is_some();
        let pick = map.solids().filter(|b| {
            let rise = b.top() - ground;
            (0.8..=1.4).contains(&rise) && (b.bottom() - ground).abs() < 0.1 && b.half.x > 0.4 && b.half.z > 0.4 && b.half.x < 2.0 && b.half.z < 2.0
                && walls.tops_at(b.center.x, b.center.z).iter().all(|t| *t <= b.top() + 0.01 || *t > b.top() + 2.5)
                && !walls.blocked(b.center.x, b.center.z, b.top(), 2.0, 0.35)
        }).find_map(|b| {
            [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].into_iter().find_map(|d| {
                let edge = b.center + d * (b.half.x * d.x.abs() + b.half.z * d.z.abs());
                let spots: Vec<Vec3> = (1..=8).map(|i| Vec3::new(edge.x, ground, edge.z) + d * (i as f32 * 0.5)).collect();
                spots.iter().all(|p| open(*p)).then(|| (b, spots[6]))
            })
        });
        let Some((block, stand)) = pick else { panic!("{layout:?}: no waist-high block with open floor beside it") };
        let top = Vec3::new(block.center.x, block.top(), block.center.z);
        // One husk, on top of the block, hunting; the player on the floor 3.5 m off its edge.
        let husk = (0..3600).find_map(|_| {
            app.update();
            let world = app.world_mut();
            world.query_filtered::<Entity, With<Husk>>().iter(world).next()
        }).expect("a husk turns up");
        let world = app.world_mut();
        let others: Vec<Entity> = world.query_filtered::<Entity, With<Husk>>().iter(world).filter(|e| *e != husk).collect();
        for e in others {
            world.despawn(e);
        }
        world.get_mut::<Transform>(husk).unwrap().translation = top;
        world.get_mut::<Husk>(husk).unwrap().phase = zombies::Phase2::Hunt;
        place(&mut app, stand, top - stand);
        let mut closest = f32::MAX;
        let mut embedded = 0;
        run(&mut app, 8.0, |app| {
            invulnerable(app);
            let world = app.world_mut();
            let Some(at) = world.get::<Transform>(husk).map(|t| t.translation) else { return };
            // Keep it the only husk, and keep the player where it was put.
            let others: Vec<Entity> = world.query_filtered::<Entity, With<Husk>>().iter(world).filter(|e| *e != husk).collect();
            for e in others {
                world.despawn(e);
            }
            world.query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(world).unwrap().translation = stand;
            closest = closest.min(at.xz().distance(stand.xz()));
            if walls.blocked(at.x, at.z, at.y, 1.5, 0.25) {
                embedded += 1;
            }
        });
        println!("{layout:?}: block top {:.2} at {:?}, closest {closest:.2}, {embedded} frames inside the block", block.top() - ground, block.center);
        assert!(embedded < 5, "{layout:?}: the husk sank into the block on the way down ({embedded} frames)");
        assert!(closest < 1.6, "{layout:?}: the husk never got down off the block to its robot (closest {closest:.2} m)");
    }
}

/// Every raised spot a robot may stand on (a crate, a counter, a ledge the husks cannot just
/// walk onto) is somewhere a husk gets to: one put on the floor nearby climbs up or claws up
/// and lands a blow. Nowhere on any map is a safe perch.
#[test]
fn husks_reach_every_spot_a_robot_may_stand() {
    for layout in Layout::horde_maps() {
        let mut app = start(layout, 1);
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let lay = map.horde.clone().unwrap();
        let walls = statics(&map);
        let perches = app.world().resource::<oz_sim::player::Perches>().clone();
        // Every door open: a robot only stands somewhere once the squad has bought its way in.
        app.world_mut().resource_mut::<MatchState>().horde.doors = u64::MAX;
        // The floor a husk can walk on at `q`, on the spot's own storey or below it.
        let floor_at = |q: Vec2, top: f32| perches.reach.highest_below(Vec3::new(q.x, top, q.y), 0.2);
        // Raised spots: the middle and the inset corners of every block top a robot may stand on
        // that is not itself floor the husks walk on.
        let mut spots: Vec<Vec3> = Vec::new();
        // (Decks and upper floors are laid as tiles, not drawn themselves: they are floor.)
        for b in map.blocks.iter().filter(|b| b.solid && !b.hidden).map(|b| b.aabb) {
            if b.half.x < 0.3 || b.half.z < 0.3 {
                continue;
            }
            let inset = Vec2::new((b.half.x - 0.35).max(0.0), (b.half.z - 0.35).max(0.0));
            for k in [Vec2::ZERO, Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, -1.0)] {
                let q = b.center.xz() + k * inset;
                let p = Vec3::new(q.x, b.top(), q.y);
                let stands = lay.zone_at(q).is_some()
                    && !walls.blocked(p.x, p.z, p.y, 1.7, 0.3)
                    && (oz_sim::player::ground_under(&map, &walls, p.x, p.z, p.y + 0.1) - p.y).abs() < 0.02;
                if stands && perches.allows(p) && floor_at(q, p.y) < p.y - 0.6 && !spots.iter().any(|s| s.distance(p) < 1.0) {
                    spots.push(p);
                }
            }
        }
        // One husk to send at each.
        let husk = (0..3600).find_map(|_| {
            app.update();
            let world = app.world_mut();
            world.query_filtered::<Entity, With<Husk>>().iter(world).next()
        }).expect("a husk turns up");
        let mut failures = Vec::new();
        for &spot in &spots {
            // Start it on walkable floor 3 to 7 m away.
            let start = (6..=14).flat_map(|r| (0..16).map(move |k| (r, k))).find_map(|(r, k)| {
                let q = spot.xz() + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * (r as f32 * 0.5);
                let y = floor_at(q, spot.y);
                // In sight of the spot: nothing taller than waist height in between.
                let open = (1..20).all(|i| {
                    let m = q.lerp(spot.xz(), i as f32 / 20.0);
                    !walls.blocked(m.x, m.y, spot.y.max(y) + 0.2, 1.2, 0.05)
                });
                (y.is_finite() && y < spot.y - 0.3 && y > spot.y - 3.0 && open && !walls.blocked(q.x, q.y, y, 1.6, 0.4) && lay.zone_at(q).is_some()).then(|| Vec3::new(q.x, y, q.y))
            });
            let Some(start) = start else {
                failures.push(format!("{spot:?}: no floor nearby for a husk to start on"));
                continue;
            };
            let world = app.world_mut();
            world.get_mut::<Transform>(husk).unwrap().translation = start;
            {
                // A runner, as late rounds send: this is about where it can get, not how fast.
                let mut h = world.get_mut::<Husk>(husk).unwrap();
                h.phase = zombies::Phase2::Hunt;
                h.speed = 3.5;
            }
            invulnerable(&mut app);
            let mut hit = false;
            let mut closest = f32::MAX;
            for _ in 0..(20.0 / FRAME) as usize {
                let world = app.world_mut();
                let others: Vec<Entity> = world.query_filtered::<Entity, With<Husk>>().iter(world).filter(|e| *e != husk).collect();
                for e in others {
                    world.despawn(e);
                }
                world.query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(world).unwrap().translation = spot;
                app.update();
                let world = app.world_mut();
                let hp = world.query_filtered::<&Health, With<LocalPlayer>>().single(world).unwrap();
                if hp.hp < hp.max {
                    hit = true;
                    break;
                }
                if let Some(t) = world.get::<Transform>(husk) {
                    closest = closest.min(t.translation.distance(spot));
                }
                invulnerable(&mut app);
            }
            if !hit {
                failures.push(format!("{spot:?} ({:.2} up, husk from {start:?}, closest {closest:.2})", spot.y - lay.ground));
            }
        }
        println!("{layout:?}: {} raised spots, {} out of reach", spots.len(), failures.len());
        for f in &failures {
            println!("  {f}");
        }
        assert!(failures.is_empty(), "{layout:?}: husks never got to {} spots a robot may stand on", failures.len());
    }
}

#[test]
fn every_tenth_round_a_juggernaut_comes_and_pays_when_scrapped() {
    let mut app = start(Layout::CinderWorks, 1);
    {
        let mut st = app.world_mut().resource_mut::<MatchState>();
        st.horde.round = zombies::BOSS_EVERY - 1;
        st.horde.rest = 0.1;
    }
    let mut boss = None;
    let mut seconds = 0.0;
    while boss.is_none() {
        invulnerable(&mut app);
        app.update();
        seconds += FRAME;
        assert!(seconds < 60.0, "no juggernaut in round {}", zombies::BOSS_EVERY);
        let world = app.world_mut();
        boss = world.query::<(Entity, &oz_sim::enemy::Enemy)>().iter(world).find(|(_, e)| e.kind == zombies::kind::JUGGERNAUT).map(|(e, _)| e);
    }
    let boss = boss.unwrap();
    assert_eq!(state(&app).horde.round, zombies::BOSS_EVERY);
    app.update();
    assert!((state(&app).horde.boss - 1.0).abs() < 0.05, "the top bar shows its health ({})", state(&app).horde.boss);
    // A body shot only scratches the armour.
    let full = app.world().get::<Health>(boss).unwrap().hp;
    app.world_mut().write_message(Hit::plain(boss, 100.0, Some(0)));
    app.update();
    let after = app.world().get::<Health>(boss).unwrap().hp;
    assert!(full - after < 100.0 * 0.5 && after < full, "armour soaks body shots ({full} -> {after})");
    // Scrapping it pays the squad and counts.
    let before = points(&app);
    app.world_mut().write_message(Hit::plain(boss, 1.0e9, Some(0)));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(state(&app).horde.bosses, 1);
    assert!(points(&app) >= before + zombies::BOSS_BONUS, "the bounty ({before} -> {})", points(&app));
    assert_eq!(state(&app).horde.boss, 0.0, "the bar goes away");
}

#[test]
fn the_ritual_at_the_altar_blesses_the_squad() {
    let mut app = start(Layout::Necropolis, 1);
    let altar = app.world().resource::<Map>().horde.clone().unwrap().altar.expect("an altar");
    {
        let mut st = app.world_mut().resource_mut::<MatchState>();
        st.horde.quest = zombies::quest::ALTAR;
        st.horde.doors = u64::MAX;
    }
    at_machine(&mut app, &altar);
    use_it(&mut app);
    assert_eq!(state(&app).horde.quest, zombies::quest::RITUAL, "using the altar begins the ritual");
    let at = altar.pos;
    run(&mut app, zombies::RITUAL_SECONDS + 3.0, |app| {
        invulnerable(app);
        let world = app.world_mut();
        world.query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(world).unwrap().translation = at;
    });
    assert_eq!(state(&app).horde.quest, zombies::quest::DONE, "the ritual completes ({:.2})", state(&app).horde.ritual);
    let me = state(&app).horde.survivor(0).unwrap();
    assert!(me.blessed && me.perk_room() == zombies::perk::MAX + 1, "blessed with a fifth perk slot");
}

/// Outside, walking up to their windows, husks stand on whatever floor is there (a pavement,
/// a deck, a platform), not on the bare ground under it: sunk into a floor they looked like
/// crawlers and their bodies sat inside it, where shots could not reach them.
#[test]
fn husks_outside_walk_on_the_floor_not_in_it() {
    for layout in Layout::horde_maps() {
        let mut app = start(layout, 1);
        let mut worst = (0.0f32, Vec3::ZERO);
        let mut checked = 0;
        let mut seconds = 0.0;
        while seconds < 40.0 {
            invulnerable(&mut app);
            app.update();
            seconds += FRAME;
            let map = app.world().resource::<Map>().0.clone();
            let statics = app.world().resource::<oz_sim::session::Statics>().0.clone();
            let world = app.world_mut();
            for (transform, husk) in world.query::<(&Transform, &Husk)>().iter(world) {
                if !matches!(husk.phase, zombies::Phase2::Approach { .. }) {
                    continue;
                }
                let p = transform.translation;
                let floor = oz_sim::player::ground_under(&map, &statics, p.x, p.z, p.y + 0.45);
                checked += 1;
                if floor - p.y > worst.0 {
                    worst = (floor - p.y, p);
                }
            }
        }
        assert!(checked > 0, "{layout:?}: no husk walked up to a window");
        assert!(worst.0 < 0.05, "{layout:?}: a husk walked {:.2} m inside the floor at {:?}", worst.0, worst.1);
    }
}

/// A crawler tearing at a window's boards hauls itself up into the opening, so it can be shot
/// from inside; down on the ground against the wall it was hidden under the sill.
#[test]
fn crawlers_at_the_windows_can_be_shot_from_inside() {
    use oz_sim::enemy::{Enemy, pose};
    for layout in Layout::horde_maps() {
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let lay = map.horde.clone().unwrap();
        let world = statics(&map);
        let mut hidden = 0;
        for (i, w) in lay.windows.iter().enumerate() {
            let out = Vec3::new(w.out.x, 0.0, w.out.y);
            let body = Transform::from_translation(w.outside).looking_to(-out, Vec3::Y);
            // Standing somewhere just inside the window, aiming out through it.
            let eyes: Vec<Vec3> = [0.0, 0.5, 1.0, 1.5].iter().map(|back| w.inside - out * *back + Vec3::Y * 1.5).collect();
            let shootable = |enemy: &Enemy| {
                eyes.iter().any(|eye| {
                    zombies::body_spheres(enemy, &body).iter().skip(1).any(|(c, r)| {
                        let to = *c - *eye;
                        world.raycast(*eye, to.normalize(), to.length() - r).is_none()
                    })
                })
            };
            let tearing = Enemy { kind: zombies::kind::CRAWLER, pose: pose::TEAR, ..default() };
            assert!(shootable(&tearing), "{layout:?} window {i}: a crawler tearing at it can't be shot from inside");
            let legless = Enemy { kind: zombies::kind::HUSK, pose: pose::TEAR | pose::CRAWL, ..default() };
            assert!(shootable(&legless), "{layout:?} window {i}: a legless husk tearing at it can't be shot from inside");
            let crawling = Enemy { kind: zombies::kind::CRAWLER, ..default() };
            hidden += usize::from(!shootable(&crawling));
        }
        assert!(hidden > 0, "{layout:?}: the check should tell a crawler down by the wall from one up in the window");
    }
}

#[test]
fn husks_never_cross_any_shut_door() {
    // (A quarter of the doors each, side by side: it is by far the longest of these tests.)
    std::thread::scope(|scope| {
        for part in 0..4 {
            scope.spawn(move || shut_doors_hold(part));
        }
    });
}

fn shut_doors_hold(part: usize) {
    for layout in Layout::horde_maps() {
        let mut app = start(layout, 1);
        let lay = app.world().resource::<Map>().horde.clone().unwrap();
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let s = statics(&map);
        let mut breaches = Vec::new();
        let mut last: std::collections::HashMap<Entity, Vec3> = Default::default();
        let mut tested = 0;
        app.world_mut().resource_mut::<MatchState>().horde.round = 14;
        for (k, door) in lay.doors.iter().enumerate().filter(|(k, _)| k % 4 == part) {
            let c = door.aabb.center;
            let floor = c.y - door.aabb.half.y;
            let normal = Vec3::new(door.normal().x, 0.0, door.normal().y);
            let Some(at) = [1.0f32, -1.0].into_iter().map(|side| Vec3::new(c.x, floor, c.z) + normal * side * 0.75).find(|p| !s.blocked(p.x, p.z, p.y + 0.2, 1.4, 0.4)) else { continue };
            tested += 1;
            app.world_mut().resource_mut::<MatchState>().horde.doors = !(1 << k);
            last.clear();
            let mut seconds = 0.0;
            while seconds < 20.0 {
                place(&mut app, at, Vec3::new(c.x, at.y, c.z) - at);
                invulnerable(&mut app);
                let world = app.world_mut();
                for (entity, transform, husk, enemy) in world.query::<(Entity, &Transform, &Husk, &oz_sim::enemy::Enemy)>().iter(world) {
                    let p = transform.translation;
                    let inside = |q: Vec3| door.aabb.touches(q.x, q.z, 0.0) && q.y < c.y + door.aabb.half.y && q.y + 1.5 > floor;
                    if let Some(&before) = last.get(&entity) {
                        let side = |q: Vec3| (q - c).dot(normal);
                        let across = side(before).signum() != side(p).signum() && {
                            let t = side(before) / (side(before) - side(p));
                            inside(before.lerp(p, t))
                        };
                        if (across || inside(p)) && matches!(husk.phase, zombies::Phase2::Hunt) {
                            breaches.push(format!("door {k}: {before:.2} -> {p:.2} (kind {}, pose {})", enemy.kind, enemy.pose));
                        }
                    }
                    last.insert(entity, p);
                }
                app.update();
                seconds += FRAME;
            }
        }
        println!("{layout:?}: {tested} doors stood at, round {}", state(&app).horde.round);
        assert!(breaches.is_empty(), "{layout:?}: {} husks went through a shut door: {:#?}", breaches.len(), &breaches[..breaches.len().min(12)]);
    }
}

/// On the hospital the doors upstairs stand right over the ones downstairs: a door bought on
/// the ground floor lets the husks through, though the one over it is still shut.
#[test]
fn husks_use_a_bought_door_under_a_shut_one_upstairs() {
    let mut app = start(Layout::Hospital, 1);
    let lay = app.world().resource::<Map>().horde.clone().unwrap();
    let (k, door) = lay.doors.iter().enumerate().find(|(_, d)| d.zones == (0, 12)).map(|(k, d)| (k, *d)).unwrap();
    let c = door.aabb.center;
    assert!(lay.doors.iter().any(|d| d.zones != door.zones && d.aabb.center.xz().distance(c.xz()) < 0.1), "a door stands over the bought one");
    app.world_mut().resource_mut::<MatchState>().horde.doors = 1 << k;
    // The robot waits in the wing past the bought door.
    let past = {
        let n = door.normal();
        if lay.zones[12].contains(c.xz() + n * 6.0) { n } else { -n }
    };
    let at = Vec3::new(c.x + past.x * 6.0, lay.ground, c.z + past.y * 6.0);
    let mut last: std::collections::HashMap<Entity, Vec3> = Default::default();
    let mut through = 0;
    let mut seconds = 0.0;
    while seconds < 120.0 && through < 3 {
        place(&mut app, at, Vec3::X);
        invulnerable(&mut app);
        let world = app.world_mut();
        for (entity, transform) in world.query_filtered::<(Entity, &Transform), With<Husk>>().iter(world) {
            let p = transform.translation;
            let side = |q: Vec3| (q - c).xz().dot(past);
            if let Some(before) = last.insert(entity, p)
                && side(before) < 0.0 && side(p) >= 0.0 && (p - c).xz().perp_dot(past).abs() < 1.2
            {
                through += 1;
            }
        }
        app.update();
        seconds += FRAME;
    }
    assert!(through >= 3, "only {through} husks came through the bought door in {seconds:.0} s");
}

#[test]
fn self_destruct_ends_a_solo_run() {
    let mut app = start(Layout::CinderWorks, 1);
    run(&mut app, 1.0, |_| {});
    assert_ne!(state(&app).phase, Phase::Lost);
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::SelfDestruct });
    run(&mut app, 0.5, |_| {});
    assert_eq!(state(&app).phase, Phase::Lost);
}

/// The local robot, moved by its own inputs for `seconds` as `drive` says (yaw, buttons).
fn drive(app: &mut App, seconds: f32, mut drive: impl FnMut(usize, Vec3) -> (f32, u32), mut watch: impl FnMut(usize, Vec3)) {
    for i in 0..(seconds / FRAME) as usize {
        let world = app.world_mut();
        let husks: Vec<Entity> = world.query_filtered::<Entity, With<Husk>>().iter(world).collect();
        for e in husks {
            world.despawn(e);
        }
        let (transform, mut input) = world.query_filtered::<(&Transform, &mut oz_sim::player::PlayerInput), With<LocalPlayer>>().single_mut(world).unwrap();
        let (yaw, buttons) = drive(i, transform.translation);
        input.yaw = yaw;
        input.movement = Vec2::Y;
        input.buttons = buttons as _;
        input.stance = oz_sim::player::stance::STAND;
        app.update();
        let world = app.world_mut();
        let at = world.query_filtered::<&Transform, With<LocalPlayer>>().single(world).unwrap().translation;
        watch(i, at);
    }
}

/// A robot running, jumping and vaulting at everything on the map never gets out of it, into
/// anything solid, up into the cliffs, or anywhere it cannot walk out of again.
#[test]
fn nobody_gets_stuck_or_out_of_a_horde_map() {
    use oz_sim::player::buttons;
    for layout in Layout::horde_maps() {
        let mut app = start(layout, 1);
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let lay = map.horde.clone().unwrap();
        let walls = statics(&map);
        let perches = app.world().resource::<oz_sim::player::Perches>().clone();
        app.world_mut().resource_mut::<MatchState>().horde.doors = u64::MAX;
        let mut rng = oz_core::rng::Rng::new(77);
        let mut bad: Vec<String> = Vec::new();
        for zone in 0..lay.zones.len() {
            // Somewhere to stand in each area.
            let from = (0..400).find_map(|_| {
                let q = lay.zones[zone].point(rng.range(0.0, 1.0), rng.range(0.0, 1.0));
                let top = lay.zones[zone].levels.map_or(lay.ground + 1.0, |(low, _)| if low < lay.ground { lay.ground + 1.0 } else { low + 1.3 });
                let y = oz_sim::player::ground_under(&map, &walls, q.x, q.y, top);
                let p = Vec3::new(q.x, y, q.y);
                (perches.allows(p) && !map.cut_off(q) && !walls.blocked(q.x, q.y, y, 1.8, 0.4)).then_some(p)
            });
            let Some(from) = from else {
                bad.push(format!("nowhere to stand in {}", lay.zones[zone].name));
                continue;
            };
            let world = app.world_mut();
            world.query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(world).unwrap().translation = from;
            let (mut yaw, mut hop, mut wrong, mut worst) = (0.0f32, false, 0, 0);
            let (mut anchor, mut still) = (from, 0);
            let mut dice = oz_core::rng::Rng::new(zone as u64 + 5);
            drive(&mut app, 40.0, |i, at| {
                if i % 45 == 0 {
                    yaw = dice.range(0.0, std::f32::consts::TAU);
                    hop = dice.chance(0.6);
                }
                // Every way out of a spot is tried within a few seconds.
                if at.distance(anchor) > 1.0 {
                    anchor = at;
                    still = 0;
                } else {
                    still += 1;
                }
                (yaw, (buttons::SPRINT | if hop && i % 20 < 3 { buttons::JUMP } else { 0 }) as u32)
            }, |_, at| {
                let outside = lay.zone_of(at).is_none() && map.cut_off(at.xz());
                let inside = walls.blocked(at.x, at.z, at.y + 0.1, 0.8, 0.12);
                let under = at.y < map.height(at.x, at.z) - 0.5;
                wrong = if outside || inside || under { wrong + 1 } else { 0 };
                worst = worst.max(wrong);
                if wrong as f32 * FRAME > 2.5 {
                    bad.push(format!("{}: outside {outside} inside {inside} under {under} at {at:?}", lay.zones[zone].name));
                    wrong = 0;
                }
            });
            if still as f32 * FRAME > 12.0 {
                bad.push(format!("{}: stuck at {anchor:?}", lay.zones[zone].name));
            }
        }
        assert!(bad.is_empty(), "{layout:?}:\n{}", bad.join("\n"));
    }
}

/// A husk that ends up inside a wall, under the map, up in the cliffs or outside the world still gets
/// to the squad: the last one of a round never holds the round up.
#[test]
fn a_husk_lost_in_the_scenery_still_turns_up() {
    for layout in Layout::horde_maps() {
        let mut app = start(layout, 1);
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let lay = map.horde.clone().unwrap();
        let player = app.world_mut().query_filtered::<&Transform, With<LocalPlayer>>().single(app.world()).unwrap().translation;
        let half = map.recipe.half_extent;
        let wall = map.blocks.iter().filter(|b| b.solid && b.aabb.half.min_element() > 0.15 && b.aabb.half.y > 1.0).map(|b| b.aabb.center).min_by(|a, b| a.distance(player).total_cmp(&b.distance(player))).unwrap();
        let husk = (0..3600).find_map(|_| {
            app.update();
            let world = app.world_mut();
            world.query_filtered::<Entity, With<Husk>>().iter(world).next()
        }).expect("a husk turns up");
        for (what, at, crawler) in [
            ("in a wall", wall, false),
            ("a crawler in a wall", wall, true),
            ("under the map", player - Vec3::Y * 40.0, false),
            ("off the map", Vec3::new(half + 30.0, 0.0, 0.0), true),
            ("in the cliffs", Vec3::new(half - 9.0, lay.ground + 5.0, half - 9.0), false),
            ("nowhere", Vec3::splat(f32::NAN), false),
        ] {
            let world = app.world_mut();
            world.get_mut::<Transform>(husk).unwrap().translation = at;
            world.get_mut::<Enemy>(husk).unwrap().kind = if crawler { zombies::kind::CRAWLER } else { zombies::kind::HUSK };
            let mut h = world.get_mut::<Husk>(husk).unwrap();
            h.phase = zombies::Phase2::Hunt;
            h.speed = 3.0;
            invulnerable(&mut app);
            let mut took = None;
            for i in 0..(110.0 / FRAME) as usize {
                app.world_mut().resource_mut::<MatchState>().horde.planks.fill(0);
                let world = app.world_mut();
                let others: Vec<Entity> = world.query_filtered::<Entity, With<Husk>>().iter(world).filter(|e| *e != husk).collect();
                for e in others {
                    world.despawn(e);
                }
                world.query_filtered::<&mut Transform, With<LocalPlayer>>().single_mut(world).unwrap().translation = player;
                app.update();
                let world = app.world_mut();
                let hp = world.query_filtered::<&Health, With<LocalPlayer>>().single(world).unwrap();
                if hp.hp < hp.max {
                    took = Some(i as f32 * FRAME);
                    break;
                }
                invulnerable(&mut app);
            }
            assert!(took.is_some(), "{layout:?}: a husk {what} never got to the squad (now at {:?})", app.world().get::<Transform>(husk).map(|t| t.translation));
        }
    }
}
