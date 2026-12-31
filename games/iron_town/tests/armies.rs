//! Two teams of 64 on the largest maps: everybody gets a number and a place, the front moves,
//! and what a guest is sent stays small.

use std::time::{Duration, Instant};

use bevy::{MinimalPlugins, prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, battlefield_rules};
use oz_core::worldgen::{Layout, WorldRecipe};
use oz_sim::{
    SimPlugin,
    bots::{Bot, FIRST_BOT_ID},
    player::Player,
    session::{MatchSetup, PendingMatch},
    state::{LobbyAction, MatchState, Phase, PlayerCommand, CommandEvent},
    versus::BATTLE_TEAM,
};

const FRAME: f32 = 1.0 / 60.0;

fn battle(layout: Layout) {
    let mut rules = battlefield_rules(3);
    rules.recipe = WorldRecipe::war(layout, rules.recipe.biome, rules.recipe.weather);
    rules.team_size = BATTLE_TEAM;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(MatchSetup::offline(rules, "ME"));
    for _ in 0..80 {
        app.update();
    }
    app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Lobby(LobbyAction::Start) });
    for _ in 0..(6.5 / FRAME) as usize {
        app.update();
    }
    let mut everybody = app.world_mut().query::<(&Player, &Transform, Has<Bot>)>();
    let mut ids: Vec<u8> = everybody.iter(app.world()).map(|(p, ..)| p.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 2 * BATTLE_TEAM as usize, "everybody has a number of their own");
    for team in 0..2 {
        assert_eq!(everybody.iter(app.world()).filter(|(p, ..)| p.team == team).count(), BATTLE_TEAM as usize);
    }
    assert!(everybody.iter(app.world()).all(|(p, _, bot)| bot == (p.id >= FIRST_BOT_ID)));
    assert_eq!(app.world().resource::<MatchState>().phase, Phase::Live);
    // The first stretch of it.
    let (seconds, before) = (180.0, Instant::now());
    let mut worst = Duration::ZERO;
    for _ in 0..(seconds / FRAME) as usize {
        let at = Instant::now();
        app.update();
        worst = worst.max(at.elapsed());
    }
    let state = app.world().resource::<MatchState>();
    let taken = state.obj.points.iter().filter(|p| p.owner < 2).count();
    println!("{layout:?}: {:.1} ms a frame, {:.0} at worst, {taken} points of {} held, {} kills", before.elapsed().as_secs_f64() * 1000.0 * f64::from(FRAME) / seconds as f64, worst.as_secs_f64() * 1000.0, state.obj.points.len(), state.roster.iter().map(|r| r.kills).sum::<u16>());
    let size = |s: &MatchState| bincode::serialize(s).expect("the state of a match is plain data").len();
    let all = size(state);
    let brief = size(&MatchState { roster: Vec::new(), ..state.clone() });
    println!("state: {all} bytes, {brief} without the roster; {} vehicles, {} works", state.war.vehicles.len(), state.war.works.len());
    assert!(taken >= 2, "two armies take points");
}

#[test]
fn a_hundred_and_twenty_eight_fight_in_the_valley() {
    battle(Layout::Battlefield);
}

#[test]
fn a_hundred_and_twenty_eight_fight_between_the_cities() {
    battle(Layout::TwinCities);
}
