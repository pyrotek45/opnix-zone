//! Command-line shortcuts past the menu, shared by every game binary.
//!
//! ```text
//! game                      open the main menu
//! game --solo [--mode N]    jump straight into an offline match
//! game --host [--mode N]    host a match on the default port
//! game --join CODE          join a host by the code it shows, or by its address
//! game --forge [NAME]       build a map: an empty one, or a saved or ready-made one
//! game --custom NAME        a custom game (`"ARMS RACE"`, `"MOON SNIPERS"`, one of yours)
//! ```
//! (`--forge SHOWCASE` has one of every prop, to see them all.)
//! `--forged NAME` plays the custom game on that forged map. `--host` works with both.
//! `--seed N` fixes the map and `--teams N` sets the team size in versus modes.
//! `--map NAME` picks a map by name (`CROSSROADS`, `SUBURBS`, `SMALLTOWN`, a horde map...)
//! and `--size small|medium|large` the random town of that size.

use crate::settings::Settings;
use bevy::prelude::*;
use oz_net::{DEFAULT_PORT, normalize_address};
use oz_core::worldgen::MapSize;
use oz_sim::{net, prelude::*, share::Creation, versus};

/// Add as a `Startup` system.
pub fn launch_from_args(mut commands: Commands, modes: Res<Modes>, settings: Res<Settings>, mut pending: ResMut<PendingMatch>) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let seed = value("--seed").and_then(|s| s.parse().ok()).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64));
    let library = crate::forge::files::Library::read();
    let squeeze = |s: &str| s.replace([' ', '-', '_'], "").to_ascii_uppercase();
    let forged = |name: &str| library.maps.iter().map(|s| &s.map).find(|m| squeeze(&m.name) == squeeze(name)).cloned().or_else(|| (squeeze(name) == "SHOWCASE").then(oz_core::forge::file::showcase));
    let own_rules = || {
        let building = has("--forge");
        let at = crate::custom_ui::modes_at(&modes, building)?;
        let mut rules = (modes.0[at].rules)(seed);
        rules.mode = at as u8;
        let map = if building { value("--forge").filter(|n| !n.starts_with("--")) } else { value("--forged") };
        if let Some(name) = map {
            match forged(&name) {
                Some(map) => {
                    rules.recipe = map.recipe;
                    rules.forge = Some(std::sync::Arc::new(map));
                }
                None => error!("no forged map called {name}"),
            }
        }
        if let Some(name) = value("--custom") {
            match oz_sim::custom::presets().iter().map(|v| Creation::game(v.clone())).chain(library.games.iter().cloned()).find(|c| c.game.as_ref().is_some_and(|v| squeeze(&v.name) == squeeze(&name))) {
                Some(game) => oz_sim::share::put_on(game, &mut rules),
                None => error!("no custom game called {name}"),
            }
        }
        if let Some(size) = value("--teams").and_then(|t| t.parse::<u8>().ok()) {
            rules.team_size = size.clamp(1, 6);
        }
        Some(rules)
    };
    let own = has("--forge") || has("--custom");
    let rules = || {
        if own {
            return own_rules();
        }
        let index = value("--mode").and_then(|m| m.parse::<usize>().ok()).unwrap_or(0);
        let mode = modes.0.get(index).filter(|mode| mode.playable)?;
        let mut rules = (mode.rules)(seed);
        rules.mode = index as u8;
        if let Some(layout) = value("--map").and_then(|m| oz_core::worldgen::Layout::HORDE.into_iter().find(|l| l.title().replace(' ', "").eq_ignore_ascii_case(&m.replace(' ', ""))))
            && rules.horde
        {
            rules.recipe = oz_core::worldgen::WorldRecipe::horde(layout);
        }
        // Versus: a map by name (a theme, a fixed map, SMALLTOWN...), or the random town of a size.
        let squash = |m: &str| m.replace([' ', '-', '_', '\''], "").to_ascii_uppercase();
        let choice = value("--map")
            .and_then(|m| (0..versus::MAPS).chain((0..oz_core::worldgen::Layout::WAR.len() as u8).map(|i| versus::BATTLE_MAP + i)).chain((0..oz_core::worldgen::Layout::EXTRACT.len() as u8).map(|i| versus::EXTRACT_MAP + i)).find(|c| squash(versus::map_title(*c)) == squash(&m)))
            .or_else(|| value("--size").and_then(|s| MapSize::ALL.into_iter().find(|size| size.title().eq_ignore_ascii_case(&s))).map(|size| versus::maps_of_size(size)[0]));
        if let Some(choice) = choice
            && rules.recipe.layout.is_town()
            && !rules.horde
            && rules.battle == versus::is_battle_map(choice)
            && rules.extract == versus::is_extract_map(choice)
        {
            rules.recipe = versus::map_recipe(choice, seed, rules.recipe.biome);
            rules.map = if choice <= oz_core::worldgen::Theme::ALL.len() as u8 { choice } else { 0 };
        }
        if let Some(weather) = value("--weather").and_then(|w| oz_core::worldgen::Weather::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(&w))) {
            rules.recipe.weather = weather;
        }
        if let Some(limit) = value("--score").and_then(|t| t.parse::<u32>().ok()) {
            rules.score_limit = limit.max(1);
        }
        if let Some(size) = value("--teams").and_then(|t| t.parse::<u8>().ok()) {
            rules.team_size = size.clamp(1, versus::seats(&rules).max(versus::MAX_TEAM));
        } else if rules.battle {
            rules.team_size = versus::army(rules.recipe.layout);
        }
        if let Some(size) = value("--squad").and_then(|t| t.parse::<u8>().ok()) {
            rules.team_size = size.clamp(1, 4);
        }
        Some(rules)
    };
    if let Some(address) = value("--join") {
        if oz_net::rendezvous::normalize_code(&address).is_some() {
            net::join_code(&mut commands, &address, settings.callsign.clone(), settings.token);
        } else {
            net::join_as(&mut commands, &normalize_address(&address), settings.callsign.clone(), settings.token);
        }
    } else if has("--host") {
        match rules().map(|rules| net::host_setup(rules, settings.callsign.clone(), &format!("0.0.0.0:{DEFAULT_PORT}"), false)) {
            Some(Ok(setup)) => pending.0 = Some(setup),
            Some(Err(error)) => error!("could not host: {error}"),
            None => error!("that mode is not playable"),
        }
    } else if (has("--solo") || own)
        && let Some(rules) = rules() {
            pending.0 = Some(MatchSetup::offline(rules, settings.callsign.clone()));
        }
}
