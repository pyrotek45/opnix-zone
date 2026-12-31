//! `oz_sim` - the authoritative, headless game simulation.
//!
//! This crate knows nothing about rendering, windows or audio. It runs the
//! same way inside a single-player game, a listen server ("host"), a
//! dedicated server, or a unit test. Clients run it too, but with
//! [`NetRole::Client`]: the authority systems switch off and entities are
//! driven by snapshots instead.
//!
//! Games compose a shooter out of these parts:
//!
//! * [`bots`] - AI players that drive the very same controller as humans.
//! * [`player`] - input, first-person movement, health and respawn.
//! * [`weapons`] - data-driven firing: hitscan, projectiles, beams, mods.
//! * [`combat`] - hits, splash, projectiles and the spatial grid.
//! * [`enemy`] - catalog-driven AI (melee, ranged, flyers).
//! * [`structures`] - turrets, walls, drills and ore deposits.
//! * [`orders`] - every purchase / build / upgrade is a validated [`state::PlayerCommand`].
//! * [`lagcomp`] - host-side rewind so remote players hit what they saw.
//! * [`nav`] - walkability grid and A* pathfinding for AI.
//! * [`versus`] - lobby, teams, bot backfill, scoring and rematches.
//! * [`objective`] - domination points and search and destroy's bomb and rounds.
//! * [`net`] - host/client replication on top of `oz_net`.
//! * [`session`] - starting and tearing down a match.
//! * [`zombies`] - the horde mode: rounds of husks, points, perks, doors, downs and revives.
//! * [`custom`] - custom games: twelve games, every rule on a dial, pads on forged maps.
//! * [`forge`] - building maps together, live, flying or on foot.
//! * [`share`] - giving custom games and maps to each other, in a lobby or as text.
//! * [`extraction`] - loot a neon city and get out by helicopter, round after round.
//!
//! A game mode is "a catalog + rules + a director plugin" (see `games/iron_town`).

pub mod around;
pub mod bots;
pub mod breakables;
pub mod combat;
pub mod comms;
pub mod custom;
pub mod enemy;
pub mod extraction;
pub mod fire;
pub mod forge;
pub mod homing;
pub mod killstreak;
pub mod lagcomp;
pub mod loader;
pub mod loot;
pub mod nav;
pub mod net;
pub mod objective;
pub mod orders;
pub mod player;
mod profile;
pub mod referee;
pub mod replay;
pub mod revival;
pub mod session;
pub mod share;
pub mod spawning;
pub mod state;
pub mod structures;
pub mod versus;
pub mod war;
pub mod weapons;
pub mod zombies;

use bevy::prelude::*;

pub mod prelude {
    pub use crate::bots::Bot;
    pub use crate::around::Solids;
    pub use crate::combat::{Grid, Hit, Mine, Projectile, SmokeCloud, Solid, smoke_between, smoke_scale};
    pub use crate::enemy::{Enemy, spawn_enemy};
    pub use crate::net::{NetId, NetLink};
    pub use crate::player::{Arsenal, EYE, Health, Loadout, LocalPlayer, Mover, Player, PlayerInput, ReloadMode, buttons, flags, stance};
    pub use crate::session::{Carry, Content, LocalObserver, Map, MatchEntity, MatchSetup, ModeDef, Modes, PendingMatch, Relaunch, Relaunched, Seat, Statics, Station, end_match};
    pub use crate::state::{CommandEvent, FxEvent, LobbyAction, MatchPhase, MatchState, NetRole, Phase, PlayerCommand, RosterEntry, Rules, SimRng};
    pub use crate::structures::{OreNode, Structure};
    pub use crate::{SimPlugin, SimSet, authority, sim_dt};
    pub use oz_core::{
        arsenal::*,
        content::*,
        economy::*,
        model::*,
        rng::Rng,
        synth::{Sfx, Voice},
        worldgen::{Biome, World as GameMap, WorldRecipe},
    };
}

/// Frame ordering for everything that touches the simulation.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum SimSet {
    /// Receive network traffic.
    Receive,
    /// Authority: process player commands (purchases, builds).
    Orders,
    /// Authority: mode directors, AI, weapons, structures.
    Logic,
    /// Authority: apply hits, deaths, rewards.
    Resolve,
    /// Send snapshots / inputs.
    Send,
}

/// Run condition: true on machines that own the simulation (offline, host, dedicated).
pub fn authority(role: Res<state::NetRole>) -> bool {
    *role != state::NetRole::Client
}

/// Clamped frame delta so a hitch never tunnels entities through the world.
pub fn sim_dt(time: &Time) -> f32 {
    time.delta_secs().min(0.05)
}

pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        use state::MatchPhase::Active;
        app.init_state::<state::MatchPhase>()
            .init_resource::<state::NetRole>()
            .init_resource::<session::Modes>()
            .init_resource::<session::PendingMatch>()
            .init_resource::<loader::WorldLoader>()
            .init_resource::<session::Relaunch>()
            .init_resource::<session::Relaunched>()
            .init_resource::<versus::LobbyReturn>()
            .init_resource::<versus::LobbyModeSettings>()
            .init_resource::<net::NetLink>()
            .init_resource::<nav::NavScratch>()
            .init_resource::<lagcomp::LagHistory>()
            .init_resource::<net::ServerClock>()
            .init_resource::<net::Ping>()
            .init_resource::<nav::NavBudget>()
            .init_resource::<bots::hazards::Avoidance>()
            .add_systems(Update, bots::hazards::evade.in_set(SimSet::Logic).after(bots::drive_bots).before(player::enforce_headroom))
            .add_message::<state::FxEvent>()
            .add_message::<state::CommandEvent>()
            .add_message::<combat::Hit>()
            .add_message::<share::Gift>()
            .add_message::<breakables::Trace>()
            .add_message::<combat::Burst>()
            .add_message::<fire::Ignition>()
            .init_resource::<around::SolidGrid>()
            .init_resource::<war::parking::Motors>()
            .add_systems(Update, war::parking::find_places.after(session::start_pending_match).before(SimSet::Receive).run_if(in_state(Active)))
            .add_systems(Update, around::track_solids.before(SimSet::Receive).after(session::start_pending_match).run_if(in_state(Active)))
            .init_resource::<breakables::Blasts>()
            .init_resource::<bots::Noises>()
            .init_resource::<comms::TeamSignals>()
            .init_resource::<replay::Recorder>()
            .init_resource::<spawning::SpawnHistory>()
            .init_resource::<net::ObserverList>()
            .configure_sets(Update, (SimSet::Receive, SimSet::Orders, SimSet::Logic, SimSet::Resolve, SimSet::Send).chain())
            .configure_sets(Update, (SimSet::Orders, SimSet::Logic, SimSet::Resolve).run_if(in_state(Active)).run_if(authority))
            .add_systems(Update, (net::poll_joining, session::start_pending_match).chain().before(SimSet::Receive))
            .add_systems(Update, (net::host_receive, net::client_receive).in_set(SimSet::Receive).run_if(in_state(Active)))
            .add_systems(Update, (orders::process_commands, killstreak::use_streaks, breakables::work_doors).chain().in_set(SimSet::Orders))
            .add_systems(Update, comms::send_signals.in_set(SimSet::Orders))
            .add_systems(Update, player::everyone_paused.run_if(authority).run_if(in_state(Active)))
            .add_systems(Update, revival::constrain_input.after(SimSet::Receive).before(player::move_players).run_if(in_state(Active)))
            .add_systems(Update, revival::tick.in_set(SimSet::Orders).after(orders::process_commands))
            .add_systems(OnEnter(Active), (breakables::spawn_breakables, session::announce_arrival))
            .add_systems(Update, session::mark_arrived.in_set(SimSet::Orders).before(orders::process_commands))
            .add_systems(Update, breakables::sync_breakables.run_if(in_state(Active)))
            .add_systems(Update, (session::choose_local_role, versus::run_versus, custom::play::seat_players, versus::fill_teams, custom::play::run_games.run_if(custom::play::custom), session::relaunch, objective::run_objectives.run_if(objective::objective_mode)).chain().in_set(SimSet::Orders).after(orders::process_commands).run_if(versus::versus))
            .add_systems(Update, (custom::play::read_law, custom::pads::read_pads, forge::follow_changes.run_if(resource_exists::<forge::Forged>)).chain().after(SimSet::Receive).before(player::move_players).run_if(in_state(Active)))
            .add_systems(Update, share::hand_round.in_set(SimSet::Orders).after(orders::process_commands).run_if(authority).run_if(in_state(Active)))
            .add_systems(Update, share::take_gifts.after(SimSet::Receive))
            .add_systems(Update, forge::run_forge.in_set(SimSet::Orders).after(orders::process_commands).run_if(resource_exists::<forge::Forged>))
            .add_systems(Update, forge::send_changes.in_set(SimSet::Send).before(net::host_send).run_if(in_state(Active)).run_if(resource_exists::<forge::Forged>))
            .add_systems(Update, custom::pads::hear_pads.in_set(SimSet::Logic).before(weapons::fire_weapons))
            .add_systems(Update, custom::pads::place_offers.in_set(SimSet::Logic).before(loot::run_loot))
            .add_systems(Update, custom::play::tend.in_set(SimSet::Resolve).after(combat::resolve_hits).before(versus::update_roster))
            .add_systems(Update, loader::build_ahead.in_set(SimSet::Orders).after(versus::run_versus).run_if(versus::versus))
            // Co-op matches started from the lobby go back to it.
            .add_systems(Update, (versus::back_to_lobby, session::relaunch).chain().in_set(SimSet::Orders).after(orders::process_commands).run_if(not(versus::versus)))
            .add_systems(
                Update,
                (
                    combat::rebuild_grid,
                    lagcomp::record_history,
                    nav::refill_budget,
                    player::limit_stance,
                    player::vitals,
                    player::measure_remote_speed,
                    bots::drive_bots,
                    player::enforce_headroom,
                    (homing::aim_locks.run_if(versus::versus), weapons::fire_weapons).chain(),
                    enemy::think,
                    enemy::act,
                    structures::run_structures,
                    (killstreak::steer_strikes, homing::steer_seekers.run_if(versus::versus)),
                    (killstreak::steer_missiles, killstreak::martyrs),
                    combat::fly_projectiles,
                    killstreak::shoot_down,
                    combat::run_mines,
                    killstreak::run_streaks,
                    killstreak::run_supply,
                    killstreak::bots_call_in,
                )
                    .chain()
                    .in_set(SimSet::Logic),
            )
            .add_systems(Update, (loot::place_spots.run_if(loot::scavenge), loot::run_loot.run_if(loot::lying_about)).chain().in_set(SimSet::Logic).after(weapons::fire_weapons))
            .add_systems(Update, (loot::take_dropped_ammo.in_set(SimSet::Logic).after(weapons::fire_weapons).run_if(not(loot::lying_about)), loot::drop_ammo.in_set(SimSet::Resolve).after(combat::resolve_hits)).run_if(loot::ammo_drops))
            .add_systems(Update, (breakables::collect_blasts, breakables::break_things, fire::tick, combat::resolve_hits, player::presentation_flags, versus::update_roster).chain().in_set(SimSet::Resolve))
            .add_systems(Update, replay::record.in_set(SimSet::Resolve).after(versus::update_roster))
            .add_systems(Update, spawning::mark_blasts.in_set(SimSet::Resolve).after(combat::resolve_hits))
            .add_systems(Update, (player::move_players, (net::smooth_remote, net::apply_observer_gear).chain()).after(SimSet::Receive).before(SimSet::Orders).run_if(in_state(Active)))
            .add_systems(Update, player::separate_robots.after(player::move_players).before(net::smooth_remote).before(SimSet::Orders).run_if(in_state(Active)))
            .add_systems(Update, (net::detect_warps.run_if(authority), net::sync_observers, net::host_send, net::client_send).chain().in_set(SimSet::Send).run_if(in_state(Active)))
            .add_systems(Update, combat::tick_smoke.run_if(in_state(Active)))
            // Battlefield: works and vehicles.
            .add_systems(Update, war::sync_works.before(SimSet::Receive).run_if(in_state(Active)).run_if(war::battle))
            .add_systems(Update, war::vehicle::drive_vehicles.after(player::separate_robots).after(player::move_players).after(net::apply_observer_gear).before(SimSet::Orders).run_if(in_state(Active)).run_if(war::motorised))
            .add_systems(Update, war::war_orders.in_set(SimSet::Orders).after(orders::process_commands).run_if(war::motorised))
            .add_systems(Update, war::crew::crew_bots.in_set(SimSet::Logic).after(bots::drive_bots).after(bots::hazards::evade).before(player::enforce_headroom).run_if(war::motorised))
            .add_systems(Update, war::vehicle::fire_guns.in_set(SimSet::Logic).after(weapons::fire_weapons).before(combat::fly_projectiles).run_if(war::motorised))
            .add_systems(Update, war::crush.in_set(SimSet::Resolve).after(breakables::collect_blasts).before(breakables::break_things).run_if(war::motorised))
            .add_systems(Update, war::burn.in_set(SimSet::Resolve).after(combat::resolve_hits).before(war::run_war).before(versus::update_roster).run_if(in_state(Active)).run_if(authority))
            .add_systems(Update, (war::vehicle::wear_vehicles, war::run_war, war::vehicle::set_down).chain().in_set(SimSet::Resolve).after(combat::resolve_hits).before(versus::update_roster).run_if(war::motorised))
            .add_systems(OnExit(Active), (replay::archive::close, session::cleanup_match).chain());
        profile::install(app);
    }
}
