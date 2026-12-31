//! Shared match state, rules, commands and presentation events.

use bevy::prelude::*;
use oz_core::{arsenal::ModKind, economy::Stock, model::Paint, rng::Rng, synth::{Sfx, Voice}, worldgen::WorldRecipe};
use serde::{Deserialize, Serialize};

/// Who owns the simulation on this machine.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetRole {
    /// Single player: authority, no sockets.
    #[default]
    Offline,
    /// Authority that also accepts remote players.
    Host,
    /// Remote player: receives snapshots, sends input.
    Client,
}

#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MatchPhase {
    #[default]
    None,
    Active,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Calm: build, mine, shop.
    #[default]
    Day,
    /// Under attack.
    Night,
    Won,
    Lost,
    /// Versus: gathering in the lobby before a match.
    Lobby,
    /// Versus: the match is being played.
    Live,
}

/// Match configuration. Chosen in the menu, sent to joining clients verbatim.
#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    /// Index into the registered [`crate::session::Modes`].
    pub mode: u8,
    pub recipe: WorldRecipe,
    /// Length of the calm phase; 0 disables it (pure horde).
    pub day_seconds: f32,
    /// Hit points of the defended objective; 0 = no objective, only players can lose.
    pub objective_hp: f32,
    /// Spawn ore deposits and allow mining.
    pub mining: bool,
    /// Enemy health / damage / count multiplier.
    pub difficulty: f32,
    pub start_stock: Stock,
    /// Bitmask of catalog weapons every player starts with.
    pub starter_weapons: u32,
    pub respawn_seconds: f32,
    /// Team-versus-team: players damage the other team, bots fill empty slots.
    pub pvp: bool,
    /// Players per team in versus modes (humans first, bots for the rest).
    pub team_size: u8,
    /// Team score that wins a versus match.
    pub score_limit: u32,
    /// Terrorist hunt: team 0 clears a map held by a crowd of team-1 bots that
    /// do not respawn, see and hear like sentries, and react to noise.
    #[serde(default)]
    pub hunt: bool,
    /// Ranked playlist: wins and losses move each player's rank (kept on their own machine).
    #[serde(default)]
    pub ranked: bool,
    /// Scavenge: spawn with a pistol, find everything else on the map (see `loot`).
    #[serde(default)]
    pub loot: bool,
    /// Versus: seconds a match lasts before the higher score wins (0 = no time limit).
    #[serde(default)]
    pub time_limit: f32,
    /// Versus: no bots on the teams, only humans (terrorist hunt keeps its hostiles).
    #[serde(default)]
    pub no_bots: bool,
    /// Versus map choice for a random town: 0 any theme, 1.. one `Theme` (see `versus::MAPS`).
    /// Fixed layouts are known from the recipe.
    #[serde(default)]
    pub map: u8,
    /// Domination: three points (A, B, C) to take and hold; held points score over time.
    /// Kills score nothing (see [`crate::objective`]).
    #[serde(default)]
    pub domination: bool,
    /// Search and destroy: rounds, one life each, attackers plant a bomb at site A or B and
    /// defenders stop them; `score_limit` is rounds to win (see [`crate::objective`]).
    #[serde(default)]
    pub bomb: bool,
    /// Horde: round-based co-op survival against husks (see `zombies`).
    #[serde(default)]
    pub horde: bool,
    /// Casual team matches can let teammates revive incapacitated players.
    #[serde(default)]
    pub team_revives: bool,
    /// Allow the shared lobby to switch between versus and Horde modes.
    #[serde(default)]
    pub lobby_all_modes: bool,
    /// Extraction: a terrorist hunt in a neon city where the squad loots and gets out on a
    /// helicopter, round after round (see `extraction`). Set together with `hunt`.
    #[serde(default)]
    pub extract: bool,
    /// Battlefield: a very large map, big teams, five wide points, field works, vehicles and
    /// supplies to spend (see `war`). Set together with `domination`.
    #[serde(default)]
    pub battle: bool,
    /// Only the host picks the custom game or forged map; otherwise any guest can bring one of
    /// their own to the lobby.
    #[serde(default)]
    pub host_picks: bool,
    /// Extraction: the run so far, carried from round to round.
    #[serde(default)]
    pub run: crate::extraction::Run,
    /// The forged map these rules play on; its recipe is `recipe`. (Snapshots carry it without
    /// its objects: see `net::host_send`.)
    #[serde(default)]
    pub forge: Option<std::sync::Arc<oz_core::forge::ForgeMap>>,
    /// Forge: everyone builds, nobody fights (see [`crate::forge`]).
    #[serde(default)]
    pub forging: bool,
    /// A custom game (see [`crate::custom`]).
    #[serde(default)]
    pub custom: Option<crate::custom::Variant>,
}

impl Rules {
    /// Can this mode be played on a forged map?
    pub fn takes_forge(&self) -> bool {
        self.pvp && !self.battle && !self.hunt && !self.ranked && !self.extract
    }
}

/// Long lists of mostly the same number, sent as how many of each come after one another: a large
/// map has twenty thousand doors, windows and crates, nearly all of them as they were built.
mod runs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    /// More pieces than any map has: a longer list is nonsense.
    const MOST: usize = 200_000;

    pub fn serialize<S: Serializer>(list: &[u8], to: S) -> Result<S::Ok, S::Error> {
        let mut runs: Vec<(u8, u16)> = Vec::new();
        for value in list {
            match runs.last_mut() {
                Some((last, count)) if last == value && *count < u16::MAX => *count += 1,
                _ => runs.push((*value, 1)),
            }
        }
        runs.serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<u8>, D::Error> {
        let runs = Vec::<(u8, u16)>::deserialize(from)?;
        if runs.iter().map(|(_, count)| usize::from(*count)).sum::<usize>() > MOST {
            return Err(D::Error::custom("too many pieces for any map"));
        }
        Ok(runs.into_iter().flat_map(|(value, count)| std::iter::repeat_n(value, usize::from(count))).collect())
    }
}

/// The replicated heart of a match. Small enough to send with every snapshot.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MatchState {
    pub phase: Phase,
    /// 1-based day / wave counter.
    pub day: u32,
    /// Seconds left in the day, or seconds elapsed in the night.
    pub timer: f32,
    /// 1 = full daylight, 0 = deep night. Smoothed by the director; drives lighting.
    pub daylight: f32,
    pub enemies_left: u32,
    pub objective_hp: f32,
    pub objective_max: f32,
    pub stock: Stock,
    /// One level per `Catalog::upgrades` entry.
    pub upgrades: Vec<u8>,
    pub kills: u32,
    /// Team scores in versus modes.
    pub scores: [u32; 2],
    /// Winning team once `phase` is `Won`.
    pub winner: u8,
    /// Everyone in the match, for lobbies, scoreboards and names.
    pub roster: Vec<RosterEntry>,
    pub team_revives: bool,
    /// Everyone in the match has the pause menu open: the host stops the clock, and so does
    /// every guest when it hears.
    #[serde(default)]
    pub paused: bool,
    pub downed: Vec<crate::revival::Downed>,
    /// Versus: players per team (humans first, bots fill the rest).
    pub team_size: u8,
    /// Seconds until the lobby launches the match; 0 = not counting down.
    pub countdown: f32,
    /// Seconds of recon UAV left per team: everyone on the other team shows on radar.
    pub uav: [f32; 2],
    /// Seconds of advanced UAV left per team: every enemy shows, Ghost or not, facing and all.
    #[serde(default)]
    pub sweep: [f32; 2],
    /// Seconds each team's electronics stay jammed by the other team's EMP: no radar, no minimap.
    #[serde(default)]
    pub emp: [f32; 2],
    /// Seconds each team's radar stays blind under the other team's counter UAV (the map still works).
    #[serde(default)]
    pub jam: [f32; 2],
    /// A tactical nuke counting down.
    #[serde(default)]
    pub nuke: Option<crate::killstreak::Nuke>,
    /// Operators with a drone missile in flight.
    pub missile_guidance: Vec<u8>,
    /// The weather right now (it can change mid-match).
    pub weather: oz_core::worldgen::Weather,
    /// Versus lobby settings.
    pub time_mode: crate::versus::Hours,
    pub weather_mode: crate::versus::Skies,
    /// Seconds into the day/night cycle.
    pub clock: f32,
    /// Breakables (see `breakables`): each door's state, each window (0 intact, 1 shattered),
    /// and each piece of clutter's health (255 full, 0 wrecked).
    #[serde(with = "runs")]
    pub doors: Vec<u8>,
    #[serde(with = "runs")]
    pub panes: Vec<u8>,
    #[serde(with = "runs")]
    pub clutter: Vec<u8>,
    pub fires: Vec<crate::fire::FirePatch>,
    pub burning_players: Vec<u8>,
    /// Terrorist hunt: respawns the squad has left, and hostiles still standing.
    pub lives: u16,
    pub hostiles: u16,
    /// Versus: seconds left in a timed match.
    #[serde(default)]
    pub time_left: f32,
    /// The private lobby's selection while the current world stays loaded.
    pub lobby_rules: Option<Rules>,
    /// The mode and map picked by the host. Standalone lobbies apply the choice after `change_in`.
    #[serde(default)]
    pub next_mode: u8,
    #[serde(default)]
    pub next_map: u8,
    #[serde(default)]
    pub reroll: bool,
    #[serde(default)]
    pub change_in: f32,
    /// Co-op match from the lobby, once it is over: seconds until everyone goes back to it.
    #[serde(default)]
    pub back_in: f32,
    /// Domination points, or search and destroy's sites, bomb and rounds.
    #[serde(default)]
    pub obj: crate::objective::Objective,
    /// Horde mode: rounds, points, perks, doors, barricades, the crate (see `zombies`).
    #[serde(default)]
    pub horde: crate::zombies::HordeState,
    /// Extraction: the alert, the pickups, bags, abilities and the shop (see `extraction`).
    #[serde(default)]
    pub extract: crate::extraction::ExtractState,
    /// Custom games: flags, hills, points by player, rounds (see [`crate::custom`]).
    #[serde(default)]
    pub custom: crate::custom::CustomState,
    /// Battlefield: works, vehicles, supplies (see `war`).
    #[serde(default)]
    pub war: crate::war::WarState,
    /// Player ids owed a kill this frame. Authority bookkeeping, never sent.
    #[serde(skip)]
    pub credits: Vec<u8>,
    /// Reward kills count for the scoreboard, without awarding further streaks.
    #[serde(skip)]
    pub support_credits: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RosterEntry {
    pub id: u8,
    pub name: String,
    pub team: u8,
    pub bot: bool,
    pub ready: bool,
    pub alive: bool,
    pub kills: u16,
    pub deaths: u16,
    /// Round trip to the host in ms (0 for the host and bots).
    pub ping: u16,
    /// What they are holding, so everyone sees their real attachments.
    pub weapon: u8,
    pub parts: [u8; oz_core::arsenal::SLOT_COUNT],
    /// A guest still building the world after the lobby reloaded (see `session::Loading`).
    #[serde(default)]
    pub loading: bool,
    /// Their perk, so every machine can tell who is silent (Dead Silence) or off radar (Ghost).
    #[serde(default)]
    pub perk: u8,
    pub weapon_appearance: u8,
    /// The mods on the gun in hand, so everyone sees its hardware.
    #[serde(default)]
    pub weapon_mods: [Option<(oz_core::arsenal::ModKind, u8)>; oz_core::arsenal::MOD_SLOTS],
}

impl MatchState {
    pub fn selected_rules<'a>(&'a self, loaded: &'a Rules) -> &'a Rules {
        self.lobby_rules.as_ref().unwrap_or(loaded)
    }

    pub fn is_downed(&self, player: u8) -> bool {
        self.downed.iter().any(|downed| downed.player == player)
    }

    pub fn over(&self) -> bool {
        matches!(self.phase, Phase::Won | Phase::Lost)
    }

    pub fn damage_objective(&mut self, amount: f32) {
        self.objective_hp = (self.objective_hp - amount).max(0.0);
    }
}

/// Gameplay randomness (authority only). Presentation uses its own RNG.
#[derive(Resource)]
pub struct SimRng(pub Rng);

/// Everything a player can ask the authority to do. Validated in [`crate::orders`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlayerCommand {
    BuyWeapon(u8),
    BuyAmmo(u8),
    /// Buys (if needed) and equips an attachment.
    EquipPart {
        weapon: u8,
        slot: u8,
        variant: u8,
    },
    BuyMod {
        weapon: u8,
        kind: ModKind,
    },
    Build {
        kind: u16,
        x: f32,
        z: f32,
        yaw: f32,
    },
    Upgrade(u8),
    /// Versus modes: choose weapons, perk and gear for the next spawn.
    Loadout(crate::player::Loadout),
    /// Mode-specific action, interpreted by the mode's director (e.g. "call nightfall").
    Mode(u8),
    /// Versus lobby controls.
    Lobby(LobbyAction),
    /// A line of text chat.
    Chat(String),
    /// Versus: call in the oldest earned killstreak reward.
    UseStreak,
    /// Confirm the currently selected reward. Artillery also carries a point on the minimap.
    TargetStreak { reward: u8, at: Option<Vec2> },
    /// Purchase one or five levels for the equipped reforged weapon.
    EnhanceWeapon { weapon: u8, track: oz_core::weapon_progression::UpgradeTrack, count: u8 },
    /// Horde: fit (or level up) a mod on the gun in hand at the mod bench, for points.
    FitMod { weapon: u8, kind: oz_core::arsenal::ModKind },
    /// Open or close the door with this index (see `breakables`).
    Door(u16),
    /// Scavenge: swap the gun in hand for the one on the floor here.
    Pickup,
    /// Change your name (cleaned up and made unique by the authority).
    Rename(String),
    /// A guest has built the world of the host's relaunch `epoch` and is in (see `session::Loading`).
    Arrived(u32),
    /// Send a signal to the player's team, anchored by the authority.
    Signal(crate::comms::Signal),
    /// Confirm death from the incapacitated state.
    GiveUp,
    /// Confirm an airstrike and the flight path shown on the targeting map.
    TargetAirstrike { at: Vec2, direction: Vec2 },
    /// Open the supply crate selected when Use was pressed.
    Resupply(u32),
    /// Battlefield: build, buy, get in or out, choose where to deploy (see `war`).
    War(crate::war::WarOrder),
    /// Destroy your own robot, whatever state it is in: the way out when stuck in the map.
    SelfDestruct,
    /// Custom games and forged maps. The host's, but for [`CustomOrder::Bring`].
    Custom(CustomOrder),
    /// Give a custom game or a map to the others, or ask for theirs (see [`crate::share`]).
    Share(crate::share::ShareOrder),
    /// Forge: build something.
    Forge(crate::forge::ForgeOrder),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CustomOrder {
    /// In the lobby: play these rules.
    Variant(crate::custom::Variant),
    /// In the lobby: play on this forged map (`None`: back to the game's own maps).
    Map(Option<oz_core::forge::ForgeMap>),
    /// In any lobby: play this game, on this map, whichever of the two it has. Guests can too,
    /// unless [`Rules::host_picks`].
    Bring(crate::share::Creation),
    /// From the lobby into Forge, with the map that is picked.
    Edit,
    /// From Forge to the lobby, to play on what was built.
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LobbyAction {
    ToggleReady,
    /// Host only: launch the match.
    Start,
    SwitchTeam,
    /// Host only: change players per team.
    TeamSize(i8),
    /// Host only: step the time of day setting.
    TimeOfDay(i8),
    /// Host only: step the weather setting.
    Weather(i8),
    /// Host only: step the game mode.
    Mode(i8),
    /// Host only: step the map within its kind (the large random town's themes, or the set maps).
    Map(i8),
    /// Host only: a random town: step its size (small, medium, large).
    MapSize(i8),
    /// Host only: switch between a random town and a set (hand-built) map.
    MapKind,
    /// Host only: a random town rolls new streets.
    NewMap,
    /// Host only: step the score limit.
    ScoreLimit(i8),
    /// Host only: step the time limit.
    TimeLimit(i8),
    /// Host only: step how well bots aim and react.
    BotSkill(i8),
    /// Host only: bots fill the teams, or humans only.
    Bots,
    /// Host only: step the respawn delay.
    Respawn(i8),
    /// Host only, in a co-op match started from the lobby: everyone back to the lobby.
    BackToLobby,
    /// Host only, during any match started from the lobby: end it now and take everyone
    /// (guests and bots too) back to the same lobby.
    EndMatch,
    /// Host only: end the current versus match and keep the lobby open.
    ReturnToLobby,
    /// Host only: toggle teammate revives in a casual team match.
    TeamRevives,
    /// Host only: may guests pick a custom game or a map of their own?
    HostPicks,
    /// Local host only, in a casual lobby: switch between playing and observing.
    Observe,
}

#[derive(Message, Clone, Debug)]
pub struct CommandEvent {
    pub player: u8,
    pub command: PlayerCommand,
}

/// One-shot presentation cues. Emitted by the authority, replayed on every client.
#[derive(Message, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FxEvent {
    /// A shot or beam. `by` is a player id, or 255 for turrets.
    /// `local` marks a shot the client predicted itself; the host never sets it.
    Shot {
        by: u8,
        sound: Voice,
        from: Vec3,
        to: Vec3,
        beam: bool,
        tracer: Paint,
        quiet: bool,
        /// Visible muzzle flash size as a percentage of the bare muzzle.
        muzzle_flash: u8,
        local: bool,
    },
    /// `victim` was taken down by `by` (a player id).
    /// `head`: finished with a headshot. `blast`: finished by an explosion.
    Killed {
        victim: u8,
        by: u8,
        head: bool,
        blast: bool,
    },
    /// The nuke went off; nobody but `team` is left.
    Nuke { team: u8 },
    /// `player` reached a killstreak and earned `reward` (see `killstreak::reward`).
    Streak {
        player: u8,
        reward: u8,
    },
    /// Someone on `team` called in `reward`.
    StreakUsed {
        name: String,
        team: u8,
        reward: u8,
    },
    /// A jet screams over the map (airstrike).
    Flyby {
        from: Vec3,
        to: Vec3,
    },
    /// A smoke cloud appeared (clients build their own cloud from this).
    Smoke {
        at: Vec3,
        radius: f32,
        seconds: f32,
    },
    /// A flashbang went off; each machine blinds its own player if they saw it.
    Flash {
        at: Vec3,
        radius: f32,
        seconds: f32,
    },
    /// Grenade handling: 0 pin pulled (cooking), 1 thrown, 2 pin put back.
    Gear {
        by: u8,
        stage: u8,
    },
    /// A melee strike; `hit` if it connected.
    Melee {
        by: u8,
        hit: bool,
    },
    /// A line of chat from a player.
    Chat {
        name: String,
        text: String,
    },
    Explosion {
        at: Vec3,
        radius: f32,
    },
    EnemyDied {
        at: Vec3,
        kind: u16,
    },
    StructureLost {
        at: Vec3,
    },
    Arc {
        from: Vec3,
        to: Vec3,
    },
    Mined {
        at: Vec3,
        ore: u8,
    },
    /// `head`: the hit was a headshot (the marker says so).
    HitMarker {
        player: u8,
        kill: bool,
        head: bool,
    },
    /// A robot lost a limb (see `player::limb`); `by` shot it off.
    LimbLost {
        player: u8,
        limb: u8,
        by: u8,
    },
    Hurt {
        player: u8,
        /// Damage as a fraction of full health, in 0..=255.
        strength: u8,
    },
    Sound {
        sfx: Sfx,
        at: Option<Vec3>,
    },
    /// A UI sound for one player only.
    Cue {
        to: u8,
        sfx: Sfx,
    },
    /// `to` = one player id, or 255 for everyone.
    Notice {
        to: u8,
        text: String,
    },
    TeamSignal {
        team: u8,
        by: u8,
        signal: crate::comms::Signal,
        at: Vec3,
    },
}

impl FxEvent {
    pub(crate) fn hurt(player: u8, damage: f32, max_health: f32) -> Self {
        Self::Hurt { player, strength: (255.0 * (damage / max_health.max(1.0)).clamp(0.0, 1.0)).round() as u8 }
    }

    pub fn notice(text: impl Into<String>) -> Self {
        FxEvent::Notice { to: 255, text: text.into() }
    }

    pub fn tell(player: u8, text: impl Into<String>) -> Self {
        FxEvent::Notice { to: player, text: text.into() }
    }
}
