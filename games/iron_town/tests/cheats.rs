//! What a guest with a changed program tries, and what honest players do: the referee
//! (`oz_sim::referee`) turns down the first and never the second.
//!
//! The honest ones are bots, who move by the same rules as players: every step they take in
//! real matches of every kind is shown to the referee as if it had come over the line.

use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, battlefield_rules, deathmatch_rules, extraction_rules, horde_rules};
use oz_core::worldgen::{Biome, Layout, Weather, WorldRecipe};
use oz_sim::{
    custom::pads::Pads,
    prelude::*,
    referee::{Field, Pace, Trail},
};
use std::{collections::HashMap, time::Duration};

const FRAME: f32 = 1.0 / 30.0;

fn start(rules: Rules, local: bool) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
    let setup = MatchSetup::offline(rules, "TEST");
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(if local { setup } else { MatchSetup { local_player: None, ..setup } });
    for _ in 0..24 {
        app.update();
    }
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Lobby(LobbyAction::Start) });
    for _ in 0..(6.5 / FRAME) as usize {
        app.update();
    }
    app
}

/// Shows the referee every step of every bot for `seconds`; every so often a bot's reports
/// stay away for a while and then come all at once.
fn all_honest(name: &str, rules: Rules, seconds: f32) {
    const SILENCE: usize = 30;
    let mut app = start(rules, false);
    let mut trails: HashMap<u8, (Trail, bool, Vec<Vec3>)> = HashMap::new();
    let (mut steps, mut metres, mut climbed, mut vaults, mut wrong) = (0, 0.0, 0.0, 0, Vec::new());
    for frame in 0..(seconds / FRAME) as usize {
        app.update();
        let now = frame as f32 * FRAME;
        let world = app.world_mut();
        let mut bodies = world.query::<(&Player, &Transform, &Health, &Mover)>();
        let (map, statics, content, rules, state) = (world.resource::<Map>(), world.resource::<Statics>(), world.resource::<Content>(), world.resource::<Rules>(), world.resource::<MatchState>());
        let field = Field { map, statics, pads: world.get_resource::<Pads>(), doors: state.horde.doors };
        for (player, at, health, mover) in bodies.iter(world) {
            let at = at.translation;
            let (trail, afoot, held) = trails.entry(player.id).or_default();
            // Getting up again, in and out of vehicles, being put somewhere: the host's doing.
            let on = health.alive() && state.war.seat(player.id).is_none();
            let placed = held.last().is_some_and(|p| p.distance(at) > 4.0) || held.is_empty() && trail.last().distance(at) > 4.0 && mover.vault.is_none();
            if !on || !*afoot || placed || player.life < 0.1 {
                trail.reset(at);
                trail.hear(now);
                held.clear();
                *afoot = on;
                continue;
            }
            held.push(at);
            if (frame / SILENCE + player.id as usize).is_multiple_of(7) {
                continue;
            }
            for at in std::mem::take(held) {
                steps += 1;
                let last = trail.last();
                metres += last.xz().distance(at.xz());
                climbed += (at.y - last.y).max(0.0);
                vaults += usize::from(mover.vault.is_some());
                if !trail.accepts(field, Pace::of(content, rules, state, player, last), now, at) {
                    wrong.push(format!("{now:.1} s, {}: {last} -> {at} (ground {:.2}, vault {:?})", player.id, map.height(at.x, at.z), mover.vault.is_some()));
                    trail.reset(at);
                }
            }
        }
    }
    eprintln!("{name}: {steps} steps, {metres:.0} m, {climbed:.0} m up, {vaults} vaulting, {} turned down", wrong.len());
    assert!(metres > 60.0, "{name}: hardly anybody moved, {metres:.0} m in all");
    assert!(wrong.is_empty(), "{name}: honest steps turned down:\n{}", wrong.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

fn on(mut rules: Rules, recipe: WorldRecipe) -> Rules {
    rules.recipe = recipe;
    rules
}

fn arena(layout: Layout) -> Rules {
    let mut rules = deathmatch_rules(5);
    rules.team_size = 8;
    on(rules, WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear))
}

#[test]
fn honest_players_in_a_town_are_believed() {
    all_honest("town", deathmatch_rules(11), 60.0);
}

#[test]
fn honest_players_on_every_versus_map_are_believed() {
    std::thread::scope(|s| {
        for part in Layout::VERSUS.chunks(Layout::VERSUS.len().div_ceil(3)) {
            s.spawn(move || {
                for layout in part {
                    all_honest(&format!("{layout:?}"), arena(*layout), 25.0);
                }
            });
        }
    });
}

#[test]
fn honest_players_on_every_battlefield_are_believed() {
    std::thread::scope(|s| {
        for part in Layout::WAR.chunks(3) {
            s.spawn(move || {
                for layout in part {
                    let mut rules = battlefield_rules(3);
                    rules.team_size = 32;
                    all_honest(&format!("{layout:?}"), on(rules, WorldRecipe::war(*layout, Biome::IronShoals, Weather::Clear)), 40.0);
                }
            });
        }
    });
}

#[test]
fn honest_survivors_are_believed() {
    std::thread::scope(|s| {
        for part in Layout::HORDE.chunks(3) {
            s.spawn(move || {
                for layout in part {
                    all_honest(&format!("{layout:?}"), on(horde_rules(3), WorldRecipe::horde(*layout)), 40.0);
                }
            });
        }
    });
}

/// Behind a door nobody has paid for is no place to be; behind one that is open it is.
#[test]
fn closed_areas_are_closed_to_everyone() {
    for layout in Layout::HORDE {
        let map = GameMap::generate(WorldRecipe::horde(layout));
        let horde = map.horde.as_deref().unwrap();
        let start = map.ground(map.spawn.x, map.spawn.y);
        assert!(!horde.shut_off(start, 0), "{layout:?}: the start is shut off");
        let all = (1u64 << horde.doors.len()) - 1;
        let machines: Vec<Vec3> = horde.machines().map(|m| m.pos).collect();
        assert!(machines.iter().any(|m| horde.shut_off(*m, 0)), "{layout:?}: nothing is shut off");
        assert!(machines.iter().all(|m| !horde.shut_off(*m, all)), "{layout:?}: something stays shut off");
    }
}

#[test]
fn honest_raiders_are_believed() {
    all_honest("extraction", extraction_rules(3), 40.0);
}

/// Guns have a price for the armory's list, nearly always nothing. Without a station to buy
/// at, asking for one all the same gets nobody anything.
#[test]
fn guns_are_not_to_be_had_for_the_asking() {
    for rules in [deathmatch_rules(3), horde_rules(3)] {
        let mut app = start(rules, true);
        let owned = |app: &mut App| {
            let world = app.world_mut();
            world.query_filtered::<&Arsenal, With<LocalPlayer>>().single(world).unwrap().weapons.iter().filter(|w| w.owned).count()
        };
        let before = owned(&mut app);
        for gun in 0..app.world().resource::<Content>().weapons.len() as u8 {
            app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::BuyWeapon(gun) });
        }
        app.update();
        app.update();
        assert_eq!(owned(&mut app), before);
    }
}

/// A class picked early in a life is had at once, but not to fill an empty magazine.
#[test]
fn asking_for_a_class_again_is_no_reload() {
    let mut app = start(deathmatch_rules(3), true);
    let world = app.world_mut();
    let me = world.query_filtered::<Entity, With<LocalPlayer>>().single(world).unwrap();
    let ask = |app: &mut App, primary: u8| {
        let loadout = Loadout { primary, ..class_of(app, me) };
        app.world_mut().get_mut::<Player>(me).unwrap().life = 1.0;
        app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Loadout(loadout) });
        app.update();
        app.update();
        app.world().get::<Arsenal>(me).unwrap().clone()
    };
    let now = app.world().get::<Arsenal>(me).unwrap().current;
    let other = (1..app.world().resource::<Content>().weapons.len() as u8)
        .find(|i| *i != now && { let w = &app.world().resource::<Content>().weapons[*i as usize]; w.frame.is_some() && !w.class.secondary() && w.class != GunClass::Tool })
        .unwrap();
    let mut arsenal = ask(&mut app, other);
    assert!(arsenal.owns(other as usize), "a fresh class is had at once");
    arsenal.weapons[other as usize].ammo = 1;
    *app.world_mut().get_mut::<Arsenal>(me).unwrap() = arsenal;
    assert_eq!(ask(&mut app, other).weapons[other as usize].ammo, 1, "a reload for nothing");
}

/// The class `who` has, for a start.
fn class_of(app: &App, who: Entity) -> Loadout {
    let arsenal = app.world().get::<Arsenal>(who).unwrap();
    let secondary = app.world().resource::<Content>().weapons.iter().enumerate().position(|(i, w)| arsenal.owns(i) && w.class.secondary()).unwrap() as u8;
    Loadout { secondary, ..default() }
}
