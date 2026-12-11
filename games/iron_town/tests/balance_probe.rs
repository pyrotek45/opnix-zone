//! A balance probe, not a test of rules: a squad of four bots plays each horde map alone for
//! ten minutes of game time, and what happened is printed (round reached, kills, grenades,
//! limbs torn off, husks dazed). Run with `cargo test -p iron_town --test balance_probe --
//! --ignored --nocapture` before and after changing husks, weapons or bots.
use bevy::{platform::collections::HashMap, prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, horde_rules};
use oz_core::worldgen::{Layout, WorldRecipe};
use oz_sim::{enemy::Enemy, prelude::*};
use std::time::Duration;

const FRAME: f32 = 1.0 / 30.0;

#[test]
#[ignore]
fn bot_squads_alone_on_every_horde_map() {
    for layout in Layout::HORDE {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
        let mut rules = horde_rules(7);
        rules.recipe = WorldRecipe::horde(layout);
        rules.team_size = 4;
        let mut setup = MatchSetup::offline(rules, "PROBE");
        setup.carry = Some(Carry { observing: true, ..Default::default() });
        app.world_mut().resource_mut::<PendingMatch>().0 = Some(setup);
        let mut cursor = app.world().resource::<Events<FxEvent>>().get_cursor();
        let (mut blasts, mut downs) = (0, 0);
        let mut limbs: HashMap<Entity, u8> = HashMap::new();
        let mut dazed: HashMap<Entity, ()> = HashMap::new();
        let mut seconds = 0.0;
        let mut perks = 0;
        while seconds < 600.0 {
            app.update();
            seconds += FRAME;
            let world = app.world_mut();
            let events = world.resource::<Events<FxEvent>>();
            for event in cursor.read(events) {
                match event {
                    FxEvent::Explosion { .. } => blasts += 1,
                    FxEvent::Notice { text, .. } if text.contains("DOWN") => downs += 1,
                    _ => {}
                }
            }
            for (entity, enemy) in world.query::<(Entity, &Enemy)>().iter(world) {
                if enemy.limbs != 0 {
                    limbs.insert(entity, enemy.limbs);
                }
                if enemy.pose & oz_sim::enemy::pose::DAZED != 0 {
                    dazed.insert(entity, ());
                }
            }
            let st = world.resource::<MatchState>();
            perks = perks.max(st.horde.survivors.iter().map(|s| s.perks.count_ones()).sum::<u32>());
            if st.over() {
                break;
            }
        }
        let st = app.world().resource::<MatchState>();
        let torn: u32 = limbs.values().map(|l| l.count_ones()).sum();
        println!(
            "{layout:?}: round {} after {seconds:.0} s (over: {}), {} kills, {blasts} blasts, {downs} downs, {torn} limbs off ({} husks), {} dazed, {perks} perks held at most",
            st.horde.round,
            st.over(),
            st.horde.kills,
            limbs.len(),
            dazed.len()
        );
    }
}

/// What a late round costs the simulation: four (unkillable) bots on the big island from
/// round 22, with the husk cap reached, timing every tick.
#[test]
#[ignore]
fn late_round_tick_cost_on_the_island() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
    let mut rules = horde_rules(7);
    rules.recipe = WorldRecipe::horde(Layout::Isle);
    rules.team_size = 4;
    let mut setup = MatchSetup::offline(rules, "PROBE");
    setup.carry = Some(Carry { observing: true, ..Default::default() });
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(setup);
    for _ in 0..10 {
        app.update();
    }
    {
        let mut st = app.world_mut().resource_mut::<MatchState>();
        st.horde.round = 21;
        st.horde.rest = 0.1;
    }
    let (mut ticks, mut most) = (Vec::new(), 0);
    for frame in 0..(90.0 / FRAME) as usize {
        {
            let world = app.world_mut();
            for mut health in world.query_filtered::<&mut Health, With<Player>>().iter_mut(world) {
                health.hp = health.max;
            }
        }
        let started = std::time::Instant::now();
        app.update();
        if frame > 300 {
            ticks.push(started.elapsed().as_secs_f32() * 1000.0);
        }
        let world = app.world_mut();
        most = most.max(world.query::<&Enemy>().iter(world).count());
    }
    ticks.sort_by(f32::total_cmp);
    let mean = ticks.iter().sum::<f32>() / ticks.len() as f32;
    println!(
        "round {}: up to {most} husks, tick {mean:.2} ms mean, {:.2} ms p95, {:.2} ms p99, {:.2} ms worst",
        app.world().resource::<MatchState>().horde.round,
        ticks[ticks.len() * 95 / 100],
        ticks[ticks.len() * 99 / 100],
        ticks[ticks.len() - 1]
    );
}
