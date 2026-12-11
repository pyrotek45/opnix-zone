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
//! * [`extraction`] - loot a neon city and get out by helicopter, round after round.
//!
//! A game mode is "a catalog + rules + a director plugin" (see `games/ember_atoll`).

pub mod bots;
pub mod breakables;
pub mod combat;
pub mod comms;
pub mod enemy;
pub mod extraction;
pub mod fire;
pub mod killstreak;
pub mod lagcomp;
pub mod loot;
pub mod nav;
pub mod net;
pub mod objective;
pub mod orders;
pub mod player;
mod profile;
pub mod replay;
pub mod revival;
pub mod session;
pub mod spawning;
pub mod state;
pub mod structures;
pub mod versus;
pub mod weapons;
pub mod zombies;

use bevy::prelude::*;

pub mod prelude {
    pub use crate::bots::Bot;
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
        synth::Sfx,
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
            .add_event::<state::FxEvent>()
            .add_event::<state::CommandEvent>()
            .add_event::<combat::Hit>()
            .add_event::<breakables::Trace>()
            .add_event::<fire::Ignition>()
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
            .add_systems(Update, (session::choose_local_role, versus::run_versus, versus::fill_teams, session::relaunch, objective::run_objectives.run_if(objective::objective_mode)).chain().in_set(SimSet::Orders).after(orders::process_commands).run_if(versus::versus))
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
                    weapons::fire_weapons,
                    enemy::think,
                    enemy::act,
                    structures::run_structures,
                    killstreak::steer_strikes,
                    killstreak::steer_missiles,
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
            .add_systems(Update, (loot::place_spots, loot::run_loot).chain().in_set(SimSet::Logic).after(weapons::fire_weapons).run_if(loot::scavenge))
            .add_systems(Update, (loot::take_dropped_ammo.in_set(SimSet::Logic).after(weapons::fire_weapons), loot::drop_ammo.in_set(SimSet::Resolve).after(combat::resolve_hits)).run_if(loot::ammo_drops))
            .add_systems(Update, (breakables::collect_blasts, breakables::break_things, fire::tick, combat::resolve_hits, player::presentation_flags, versus::update_roster).chain().in_set(SimSet::Resolve))
            .add_systems(Update, replay::record.in_set(SimSet::Resolve).after(versus::update_roster))
            .add_systems(Update, spawning::mark_blasts.in_set(SimSet::Resolve).after(combat::resolve_hits))
            .add_systems(Update, (player::move_players, (net::smooth_remote, net::apply_observer_gear).chain()).after(SimSet::Receive).before(SimSet::Orders).run_if(in_state(Active)))
            .add_systems(Update, player::separate_robots.after(player::move_players).before(net::smooth_remote).before(SimSet::Orders).run_if(in_state(Active)))
            .add_systems(Update, (net::detect_warps.run_if(authority), net::sync_observers, net::host_send, net::client_send).chain().in_set(SimSet::Send).run_if(in_state(Active)))
            .add_systems(Update, combat::tick_smoke.run_if(in_state(Active)))
            .add_systems(OnExit(Active), (replay::archive::close, session::cleanup_match).chain());
        profile::install(app);
    }
}
