//! Team-versus plumbing any mode can switch on with `Rules::pvp`:
//! a pre-match lobby, team balancing, bot backfill, the score limit, and
//! returning to the lobby for a rematch. Also keeps [`MatchState::roster`]
//! up to date for every mode, which is where names and scoreboards come from.

use crate::{
    bots::{Bot, FIRST_BOT_ID, LAST_BOT_ID, spawn_bot},
    net::NetIds,
    player::{Arsenal, Health, Player, PlayerInput, respawn},
    session::{Content, Map, ModeDef, Modes, Relaunch},
    sim_dt,
    state::{CommandEvent, CustomOrder, FxEvent, LobbyAction, MatchState, Phase, PlayerCommand, RosterEntry, Rules, SimRng},
};
use bevy::prelude::*;
use oz_core::{
    synth::Sfx,
    worldgen::{Biome, Layout, MapSize, Theme, Weather, WorldRecipe},
};

const COUNTDOWN: f32 = 5.0;
const POST_MATCH: f32 = 14.0;
pub const MAX_TEAM: u8 = 6;
/// A full day and night, in seconds.
const DAY_CYCLE: f32 = 480.0;
/// How light it is at dusk, of 1 by day.
const DUSK_LIGHT: f32 = 0.45;

oz_core::named_bytes! {
    /// The time of day a lobby has chosen.
    pub enum Hours { Day, Dusk, Night, /** It passes during the match. */ Cycle }
}

impl Hours {
    pub fn name(self) -> &'static str {
        match self {
            Hours::Day => "DAY",
            Hours::Dusk => "DUSK",
            Hours::Night => "NIGHT",
            Hours::Cycle => "DAY / NIGHT CYCLE",
        }
    }

    /// How light it is, 0..1, `clock` seconds into the match.
    fn light(self, clock: f32) -> f32 {
        match self {
            Hours::Day => 1.0,
            Hours::Dusk => DUSK_LIGHT,
            Hours::Night => 0.0,
            Hours::Cycle => (0.5 + 0.6 * (clock / DAY_CYCLE * std::f32::consts::TAU).cos()).clamp(0.0, 1.0),
        }
    }
}

oz_core::named_bytes! {
    /// The weather a lobby has chosen.
    pub enum Skies { /** As the map is made. */ Own, Clear, Overcast, Rain, Fog, /** It turns every minute or two. */ Fronts }
}

impl Skies {
    pub fn name(self) -> &'static str {
        match self {
            Skies::Own => "MAP'S OWN",
            Skies::Clear => "CLEAR",
            Skies::Overcast => "OVERCAST",
            Skies::Rain => "RAIN",
            Skies::Fog => "FOG",
            Skies::Fronts => "RANDOM FRONTS",
        }
    }

    /// The one weather it stays at, if it is one.
    pub fn fixed(self) -> Option<Weather> {
        match self {
            Skies::Own | Skies::Fronts => None,
            Skies::Clear => Some(Weather::Clear),
            Skies::Overcast => Some(Weather::Overcast),
            Skies::Rain => Some(Weather::Rain),
            Skies::Fog => Some(Weather::Fog),
        }
    }
}

/// Lobby setting steps. A score limit of 0 means none (a time limit or nothing ends the match).
pub const SCORE_LIMITS: [u32; 16] = [0, 10, 15, 20, 25, 30, 40, 50, 75, 100, 150, 200, 300, 450, 600, 900];
/// Time limits in seconds; 0 = none.
pub const TIME_LIMITS: [f32; 7] = [0.0, 180.0, 300.0, 480.0, 600.0, 900.0, 1200.0];
pub const RESPAWNS: [f32; 7] = [1.0, 2.0, 3.0, 4.0, 5.5, 8.0, 10.0];
/// Bot skill: a name and the `Rules::difficulty` it sets.
pub const BOT_SKILLS: [(&str, f32); 4] = [("RECRUIT", 0.75), ("STANDARD", 1.0), ("VETERAN", 1.35), ("NIGHTMARE", 1.8)];
/// How long the host's mode / map pick has to sit still before the lobby reloads on it.
pub const SETTLE: f32 = 0.9;
/// Longest player name.
pub const NAME_MAX: usize = 14;

/// Versus map choices: the random town (any theme), the town in each theme, then the other
/// layouts in [`Layout::VERSUS`] (the fixed maps and the small and medium random towns).
pub const MAPS: u8 = 1 + Theme::ALL.len() as u8 + (Layout::VERSUS.len() - 1) as u8;

/// The layout a map choice builds.
pub fn choice_layout(choice: u8) -> Layout {
    if is_extract_map(choice) {
        return Layout::EXTRACT[((choice - EXTRACT_MAP) as usize).min(Layout::EXTRACT.len() - 1)];
    }
    if is_battle_map(choice) {
        return Layout::WAR[((choice - BATTLE_MAP) as usize).min(Layout::WAR.len() - 1)];
    }
    let themes = Theme::ALL.len() as u8;
    if choice <= themes { Layout::Town } else { Layout::VERSUS[((choice - themes) as usize).min(Layout::VERSUS.len() - 1)] }
}

/// How big a map choice is: the themed towns are large, every other layout has its own size.
pub fn choice_size(choice: u8) -> MapSize {
    choice_layout(choice).size()
}

/// How big the map these rules play is (the lobby's MAP SIZE).
pub fn map_size(rules: &Rules) -> MapSize {
    rules.recipe.layout.size()
}

/// The map choices of one size, the random town of that size first.
pub fn maps_of_size(size: MapSize) -> Vec<u8> {
    let mut maps: Vec<u8> = (0..MAPS).filter(|c| choice_size(*c) == size).collect();
    maps.sort_by_key(|c| !(*c == 0 || choice_layout(*c).is_grid_town()));
    maps
}

/// The lobby's two kinds of map: a random town rolls new streets every seed (by size, and
/// for the large town by theme); a set map is hand-built and the same every time.
pub fn is_random_map(choice: u8) -> bool {
    rolls_streets(choice)
}

/// The random towns of one size: the large one in any theme first, then each theme.
pub fn random_maps_of_size(size: MapSize) -> Vec<u8> {
    maps_of_size(size).into_iter().filter(|c| is_random_map(*c)).collect()
}

/// Every set (hand-built) versus map, smallest first.
pub fn set_maps() -> Vec<u8> {
    let mut maps: Vec<u8> = (0..MAPS).filter(|c| !is_random_map(*c)).collect();
    maps.sort_by_key(|c| choice_size(*c));
    maps
}

/// The other kind of map at about the same size: a set map for a random town, the random
/// town of that size for a set map.
pub fn other_kind(choice: u8) -> u8 {
    let size = choice_size(choice);
    if is_random_map(choice) {
        let set = set_maps();
        set.iter().copied().find(|m| choice_size(*m) == size).unwrap_or(set[0])
    } else {
        random_maps_of_size(size)[0]
    }
}

/// The next map of the same kind: through the themes of the large random town, or through
/// the set maps.
pub fn step_map(choice: u8, step: i8) -> u8 {
    let maps = if is_random_map(choice) { random_maps_of_size(choice_size(choice)) } else { set_maps() };
    let at = maps.iter().position(|m| *m == choice).unwrap_or(0);
    maps[(at as i32 + step as i32).rem_euclid(maps.len() as i32) as usize]
}

/// The lobby's name for a large random town's theme.
pub fn theme_title(choice: u8) -> &'static str {
    match choice {
        0 => "ANY (ROLLED)",
        c => map_title(c),
    }
}

/// Most players a team should have on a map of this size (spawns and lanes stay sensible).
pub fn team_cap(size: MapSize) -> u8 {
    match size {
        MapSize::Small => 4,
        MapSize::Medium => 5,
        MapSize::Large => MAX_TEAM,
    }
}

/// Co-op modes in the lobby: at most this many in the squad.
pub const COOP_SQUAD: u8 = 4;

/// Battlefield has set maps of its own ([`Layout::WAR`], from this number on); they are not
/// among the versus [`MAPS`].
pub const BATTLE_MAP: u8 = 200;

pub fn is_battle_map(choice: u8) -> bool {
    (BATTLE_MAP..EXTRACT_MAP).contains(&choice)
}

/// Extraction's maps ([`Layout::EXTRACT`]) are counted from here on.
pub const EXTRACT_MAP: u8 = 230;

/// Whether a map choice is one of Extraction's.
pub fn is_extract_map(choice: u8) -> bool {
    choice >= EXTRACT_MAP
}

/// Most players a Battlefield team can have.
pub const BATTLE_TEAM: u8 = 64;

/// The sizes the lobby offers for a Battlefield team: one by one would take all evening.
const ARMIES: [u8; 15] = [1, 2, 3, 4, 6, 8, 10, 12, 16, 20, 24, 32, 40, 48, BATTLE_TEAM];

/// How large a team is by default on a Battlefield map: the larger the ground, the larger the
/// armies. (Not the most there can be: every bot costs the host's machine something.)
pub fn army(layout: Layout) -> u8 {
    match layout {
        Layout::Battlefield => 12,
        layout if layout.is_great() => 32,
        _ => 16,
    }
}

/// The team size `step` places on from `size`, up to `cap`.
fn step_size(battle: bool, size: u8, step: i8, cap: u8) -> u8 {
    if !battle {
        return (i32::from(size) + i32::from(step)).clamp(1, i32::from(cap)) as u8;
    }
    let next = if step > 0 { ARMIES.into_iter().find(|n| *n > size) } else { ARMIES.into_iter().rev().find(|n| *n < size) };
    next.unwrap_or(size).clamp(1, cap)
}

/// Most players a team should have under these rules.
pub fn seats(rules: &Rules) -> u8 {
    if rules.battle { BATTLE_TEAM } else { team_cap(map_size(rules)) }
}

/// Which of the [`MAPS`] these rules play.
pub fn map_choice(rules: &Rules) -> u8 {
    if rules.battle {
        return BATTLE_MAP + Layout::WAR.iter().position(|l| *l == rules.recipe.layout).unwrap_or(0) as u8;
    }
    if rules.extract {
        return EXTRACT_MAP + Layout::EXTRACT.iter().position(|l| *l == rules.recipe.layout).unwrap_or(0) as u8;
    }
    if rules.horde {
        return MAPS + Layout::HORDE.iter().position(|layout| *layout == rules.recipe.layout).unwrap_or(0) as u8;
    }
    let themes = Theme::ALL.len() as u8;
    match rules.recipe.layout {
        Layout::Town => rules.map.min(themes),
        layout => Layout::VERSUS.iter().position(|l| *l == layout).map_or(0, |i| themes + i as u8),
    }
}

pub fn map_title(choice: u8) -> &'static str {
    if is_battle_map(choice) || is_extract_map(choice) {
        return choice_layout(choice).title();
    }
    if choice >= MAPS {
        return Layout::HORDE.get((choice - MAPS) as usize).unwrap_or(&Layout::CinderWorks).title();
    }
    let themes = Theme::ALL.len() as u8;
    match choice {
        0 => "RANDOM TOWN",
        c if c <= themes => Theme::ALL[(c - 1) as usize].title(),
        c => choice_layout(c).title(),
    }
}

/// The world for a map choice. Towns roll their streets from `seed`; fixed maps only take
/// their weather from it.
pub fn map_recipe(choice: u8, seed: u64, biome: Biome) -> WorldRecipe {
    if is_extract_map(choice) {
        return WorldRecipe::extraction(choice_layout(choice), seed, Weather::from_seed(seed));
    }
    if is_battle_map(choice) {
        return WorldRecipe::war(choice_layout(choice), Biome::IronShoals, Weather::Clear);
    }
    if choice >= MAPS {
        let layout = Layout::HORDE.get((choice - MAPS) as usize).copied().unwrap_or(Layout::CinderWorks);
        return WorldRecipe::horde(layout);
    }
    let themes = Theme::ALL.len() as u8;
    // Kept well below the top so the themed search can never run off the end.
    let seed = seed & 0xFFFF_FFFF_FFFF;
    match choice {
        0 => WorldRecipe::town(seed, biome),
        c if c <= themes => WorldRecipe::themed(seed, biome, Theme::ALL[(c - 1) as usize]),
        c if choice_layout(c).is_grid_town() => WorldRecipe::grid_town(choice_layout(c), seed, biome),
        c => WorldRecipe::preset(choice_layout(c), biome, Weather::from_seed(seed)),
    }
}

/// Does this map choice roll new streets from its seed (the random towns)?
pub fn rolls_streets(choice: u8) -> bool {
    choice <= Theme::ALL.len() as u8 || choice_layout(choice).is_grid_town()
}

/// The name of the bot skill closest to `difficulty`.
pub fn skill_name(difficulty: f32) -> &'static str {
    BOT_SKILLS[skill_index(difficulty)].0
}

fn skill_index(difficulty: f32) -> usize {
    (0..BOT_SKILLS.len()).min_by(|a, b| (BOT_SKILLS[*a].1 - difficulty).abs().total_cmp(&(BOT_SKILLS[*b].1 - difficulty).abs())).unwrap_or(1)
}

/// Steps along a list of settings from the entry nearest `current`, stopping at the ends.
fn step_value<T: Copy + Into<f64>>(list: &[T], current: T, step: i8) -> T {
    let at = (0..list.len()).min_by(|a, b| (list[*a].into() - current.into()).abs().total_cmp(&(list[*b].into() - current.into()).abs())).unwrap_or(0);
    list[(at as i32 + step as i32).clamp(0, list.len() as i32 - 1) as usize]
}

/// A name as everyone will see it: upper case, letters, digits and a little punctuation,
/// single spaces, at most [`NAME_MAX`] characters.
pub fn clean_name(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars().map(|c| c.to_ascii_uppercase()) {
        if out.len() >= NAME_MAX {
            break;
        }
        if c.is_ascii_alphanumeric() || "-_.!?'#".contains(c) {
            out.push(c);
        } else if c.is_whitespace() && !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim_end().to_string()
}

/// `name`, or with a number on the end if someone already has it.
pub fn unique_name(name: &str, taken: &[&str]) -> String {
    if !taken.contains(&name) {
        return name.to_string();
    }
    for n in 2..100 {
        let suffix = n.to_string();
        let base: String = name.chars().take(NAME_MAX - suffix.len()).collect();
        let candidate = format!("{}{suffix}", base.trim_end());
        if !taken.contains(&candidate.as_str()) {
            return candidate;
        }
    }
    name.to_string()
}

/// The versus modes: the ones that play out in a lobby.
pub fn versus_modes(modes: &Modes) -> Vec<u8> {
    modes.0.iter().enumerate().filter(|(_, m)| m.playable && (m.rules)(0).pvp && !(m.rules)(0).forging).map(|(i, _)| i as u8).collect()
}

/// Every mode the lobby offers: the versus modes, then the co-op ones (which start straight
/// from the lobby and come back to it). Empty when the game has no versus mode to hold a
/// lobby in.
pub fn lobby_modes(modes: &Modes) -> Vec<u8> {
    let mut list = versus_modes(modes);
    if !list.is_empty() {
        list.extend(modes.0.iter().enumerate().filter(|(_, m)| m.playable && !(m.rules)(0).pvp).map(|(i, _)| i as u8));
    }
    list
}

/// A playable co-op mode: picked in the lobby, it starts its own match when the host starts.
pub fn coop_mode(modes: &Modes, mode: u8) -> Option<&ModeDef> {
    modes.0.get(mode as usize).filter(|m| m.playable && !(m.rules)(0).pvp)
}

/// Is this mode the Battlefield?
pub fn battle_mode(modes: &Modes, mode: u8) -> bool {
    modes.0.get(mode as usize).is_some_and(|m| (m.rules)(0).battle)
}

/// Is this mode Extraction?
pub fn extract_mode(modes: &Modes, mode: u8) -> bool {
    modes.0.get(mode as usize).is_some_and(|m| (m.rules)(0).extract)
}

/// Every human plays on one squad in this mode: co-op, or a terrorist hunt.
pub fn one_squad(modes: &Modes, mode: u8) -> bool {
    modes.0.get(mode as usize).is_some_and(|m| {
        let rules = (m.rules)(0);
        !rules.pvp || rules.hunt
    })
}

/// How many maps a co-op mode offers: its horde maps, or a biome for its islands.
pub fn coop_maps(def: &ModeDef) -> u8 {
    if (def.rules)(0).horde { Layout::HORDE.len() as u8 } else { Biome::ALL.len() as u8 }
}

pub fn coop_map_title(def: &ModeDef, choice: u8) -> &'static str {
    if (def.rules)(0).horde { Layout::HORDE[choice as usize % Layout::HORDE.len()].title() } else { Biome::ALL[choice as usize % Biome::ALL.len()].look().title }
}

/// The rules a co-op pick starts: the mode's own, on the chosen map, with the lobby's squad
/// size and its bot skill as the threat.
pub fn coop_rules(modes: &Modes, mode: u8, map: u8, squad: u8, threat: f32, seed: u64) -> Option<Rules> {
    let def = coop_mode(modes, mode)?;
    let mut rules = (def.rules)(seed);
    rules.mode = mode;
    if rules.horde {
        rules.recipe = WorldRecipe::horde(Layout::HORDE[map as usize % Layout::HORDE.len()]);
        rules.team_size = squad.clamp(1, COOP_SQUAD);
    } else {
        rules.recipe.biome = Biome::ALL[map as usize % Biome::ALL.len()];
    }
    rules.difficulty *= threat;
    Some(rules)
}

/// The lobby a co-op match was started from: its rules, the host's co-op pick (mode, map)
/// and every human's team, so everyone comes back to the same lobby.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedLobby {
    pub rules: Rules,
    pub pick: (u8, u8),
    pub teams: Vec<(u8, u8)>,
}

/// The authority keeps the lobby it left for a co-op match, to come back to afterwards.
#[derive(Resource, Default)]
pub struct LobbyReturn(pub Option<SavedLobby>);

/// Seconds the results of a co-op match stay up before everyone goes back to the lobby.
pub const COOP_RESULTS: f32 = 15.0;

/// The rules for switching the lobby to `mode`: that mode's own defaults, on the same map,
/// keeping the host's bot, time-limit choices, with room for every human already here.
pub fn rules_for_mode(modes: &Modes, mode: u8, current: &Rules, humans: [usize; 2]) -> Option<Rules> {
    let def = modes.0.get(mode as usize).filter(|m| m.playable)?;
    let mut rules = (def.rules)(current.recipe.seed);
    rules.mode = mode;
    if rules.battle && current.battle {
        rules.recipe = current.recipe;
    }
    if current.pvp && rules.pvp && !rules.extract && !current.extract && !rules.battle && !current.battle {
        // (A forged map only comes along to a mode that can be played on one.)
        if current.forge.is_none() || rules.takes_forge() {
            rules.recipe = current.recipe;
            rules.map = current.map;
            rules.forge = current.forge.clone();
        }
    }
    rules.lobby_all_modes = current.lobby_all_modes;
    rules.host_picks = current.host_picks;
    rules.difficulty = current.difficulty;
    rules.time_limit = current.time_limit;
    rules.no_bots = current.no_bots;
    rules.team_size = rules.team_size.max(humans_needed(&rules, humans));
    Some(rules)
}

/// Seats a team needs so every human here keeps one.
fn humans_needed(rules: &Rules, humans: [usize; 2]) -> u8 {
    let needed = if rules.hunt { humans[0] + humans[1] } else { humans[0].max(humans[1]) };
    needed.min(if rules.battle { BATTLE_TEAM } else { MAX_TEAM } as usize) as u8
}

/// Match choices that a host can revisit when switching lobby modes.
#[derive(Resource, Default)]
pub struct LobbyModeSettings(bevy::platform::collections::HashMap<u8, ModeSettings>);

struct ModeSettings {
    team_size: u8,
    score_limit: u32,
    respawn_seconds: f32,
    team_revives: bool,
}

impl LobbyModeSettings {
    fn remember(&mut self, rules: &Rules) {
        self.0.insert(rules.mode, ModeSettings {
            team_size: rules.team_size, score_limit: rules.score_limit,
            respawn_seconds: rules.respawn_seconds, team_revives: rules.team_revives,
        });
    }

    fn restore(&self, rules: &mut Rules, humans: [usize; 2]) {
        if let Some(saved) = self.0.get(&rules.mode) {
            rules.team_size = saved.team_size.max(humans_needed(rules, humans));
            rules.score_limit = saved.score_limit;
            rules.respawn_seconds = saved.respawn_seconds;
            rules.team_revives = saved.team_revives && crate::revival::supported(rules);
        }
    }
}

/// Terrorist hunt: how many hostiles hold the map for a squad of `squad`. Smaller outdoor
/// maps get fewer (the indoor ones stack their floors, so they keep the full count).
pub fn hunt_hostiles(rules: &Rules, squad: u8) -> usize {
    let room = if rules.recipe.layout.is_indoor() { 1.0 } else { (rules.recipe.arena() / 112.0).clamp(0.5, 1.0) };
    let city = if rules.extract { crate::extraction::hostile_scale(rules) } else { 1.0 };
    ((14.0 + 6.0 * squad as f32) * rules.difficulty * room * city).round().clamp(8.0, if rules.extract { 64.0 } else { 50.0 }) as usize
}

/// Terrorist hunt: the squad's base is a safe zone this wide (metres from its first
/// spawn). Hostiles never post, wander or chase into it and cannot target anyone in it,
/// so they cannot camp the respawn.
pub const HUNT_SAFE: f32 = 26.0;

/// Terrorist hunt: how many hostiles in every five guard a post indoors (the rest patrol).
pub const HUNT_GUARDS_OF_FIVE: u8 = 3;

/// The middle of the squad's safe zone.
pub fn hunt_base(map: &crate::session::Map) -> Vec2 {
    map.team_spawns[0].first().copied().unwrap_or(map.spawn)
}

/// Respawns the squad shares in a terrorist hunt.
pub const HUNT_LIVES: u16 = 5;

/// A guard post for a hostile: somewhere to stand on the far side of the map from the
/// squad's base - in the streets, in a building, or up on an upper floor.
/// `indoor`: a guard's post, under a roof if there is one to be found.
pub fn hunt_post(map: &crate::session::Map, statics: &oz_core::collide::StaticWorld, rng: &mut SimRng, indoor: bool) -> Vec3 {
    let base = map.team_spawns[0].first().copied().unwrap_or(map.spawn);
    let mut fallback = None;
    let mut outdoor = None;
    for _ in 0..160 {
        // Indoors, posts are near the map's waypoints (the rest of the ground is walled off).
        let (x, z) = if let Some(p) = rng.0.pick(&map.waypoints).copied() {
            (p.x + rng.0.range(-1.5, 1.5), p.z + rng.0.range(-1.5, 1.5))
        } else {
            let reach = map.arena * 0.95;
            (rng.0.range(-reach, reach), rng.0.range(-reach, reach))
        };
        if !map.in_bounds(x, z) {
            continue;
        }
        let ground = map.height(x, z);
        let level = rng.0.below(3) as f32;
        let y = crate::player::ground_under(map, statics, x, z, ground + level * 3.2 + 1.0);
        if y < map.water || statics.blocked(x, z, y, 1.8, 0.4) {
            continue;
        }
        let at = Vec3::new(x, y, z);
        if Vec2::new(x, z).distance(base) > HUNT_SAFE + 8.0 {
            // Under a roof: something solid overhead within a storey or two.
            let roofed = statics.raycast(at + Vec3::Y * 1.9, Vec3::Y, 7.0).is_some();
            if !indoor || roofed {
                return at;
            }
            outdoor.get_or_insert(at);
            continue;
        }
        fallback.get_or_insert(at);
    }
    outdoor.or(fallback).unwrap_or_else(|| crate::player::spawn_point(map, 0, Some(1)))
}

pub fn versus(rules: Option<Res<Rules>>) -> bool {
    rules.is_some_and(|rules| rules.pvp)
}

/// Authority: rebuilds the roster and hands out kill credits. Runs in every mode.
pub fn update_roster(
    content: Res<Content>,
    rules: Option<Res<Rules>>,
    mut state: ResMut<MatchState>,
    mut players: Query<(&mut Player, &mut Health, &mut Arsenal, Has<Bot>, Has<crate::session::Loading>)>,
    mut fx: MessageWriter<FxEvent>,
) {
    let pvp = rules.is_some_and(|r| r.pvp);
    let player_kills = std::mem::take(&mut state.credits).into_iter().map(|id| (id, true));
    let support_kills = std::mem::take(&mut state.support_credits).into_iter().map(|id| (id, false));
    for (id, earns_reward) in player_kills.chain(support_kills) {
        if let Some((mut player, mut health, mut arsenal, ..)) = players.iter_mut().find(|(p, ..)| p.id == id) {
            player.kills += 1;
            if pvp {
                player.streak = player.streak.saturating_add(1);
                if earns_reward && let Some(progress) = player.streak_progress.checked_add(1) {
                    player.streak_progress = progress;
                    let (streaks, hardline) = (player.streaks, crate::killstreak::hardline(&content, &player));
                    for def in crate::killstreak::earned_at(&streaks, progress, hardline) {
                        crate::killstreak::push(&mut player.rewards, def.id);
                        fx.write(FxEvent::Streak { player: id, reward: def.id });
                    }
                }
            }
            if let Some(oz_core::content::PerkEffect::KillHeal(back)) = crate::player::perk(&content, &player)
                && health.alive()
            {
                health.hp = health.hp.max((health.hp + back).min(crate::player::BASE_HEALTH));
            }
            // Scavengers pull spare rounds off whoever they drop.
            if matches!(crate::player::perk(&content, &player), Some(oz_core::content::PerkEffect::Scavenger)) {
                let index = arsenal.current as usize;
                if let (Some(state), Some(def)) = (arsenal.weapons.get_mut(index), content.weapons.get(index))
                    && !def.infinite_reserve
                {
                    state.reserve = state.reserve.saturating_add(def.mag.max(1));
                }
            }
        }
    }
    let mut roster: Vec<RosterEntry> = players
        .iter()
        .map(|(p, health, arsenal, bot, loading)| RosterEntry {
            loading,
            id: p.id,
            name: p.name.clone(),
            team: p.team,
            bot,
            ready: p.ready || bot,
            alive: health.alive(),
            kills: p.kills,
            deaths: p.deaths,
            ping: p.ping,
            weapon: arsenal.current,
            parts: arsenal.state().map_or([0; oz_core::arsenal::SLOT_COUNT], |w| w.equipped),
            perk: p.perk,
            weapon_appearance: arsenal.state().and_then(|w| w.progression).map_or(0, |p| p.appearance()),
            weapon_mods: arsenal.state().map_or([None; oz_core::arsenal::MOD_SLOTS], |w| w.mods),
        })
        .collect();
    roster.sort_by_key(|entry| (entry.team, entry.bot, entry.id));
    if state.roster != roster {
        state.roster = roster;
    }
}

/// Picks a team for a newly joining human: whichever has fewer humans.
pub fn team_for_newcomer(players: impl Iterator<Item = (u8, bool)>) -> u8 {
    let mut humans = [0; 2];
    for (team, bot) in players {
        if !bot {
            humans[(team as usize).min(1)] += 1;
        }
    }
    if humans[1] < humans[0] { 1 } else { 0 }
}

/// Authority: keeps each team at `team_size` by adding or removing bots.
#[allow(clippy::too_many_arguments)]
pub fn fill_teams(
    rules: Res<Rules>,
    content: Res<Content>,
    map: Res<Map>,
    state: Res<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    players: Query<(Entity, &Player, Has<Bot>)>,
    statics: Res<crate::session::Statics>,
) {
    // The lobby shows the mode the host has picked, even before the world is rebuilt for it.
    let selected = state.selected_rules(&rules);
    let squad = state.team_size.max(1);
    // Ids handed out this frame are not in the query yet, so track them too.
    let mut taken: Vec<u8> = players.iter().map(|(_, player, _)| player.id).collect();
    // Everyone for themselves, or one crowd: only how many there are counts.
    if selected.custom.as_ref().is_some_and(crate::custom::Variant::tallied) && !rules.forging {
        let humans = players.iter().filter(|(.., bot)| !bot).count();
        let wanted = if selected.no_bots { humans } else { squad as usize * 2 };
        let total = players.iter().count();
        if total < wanted {
            if let Some(id) = (FIRST_BOT_ID..=LAST_BOT_ID).find(|id| !taken.contains(id)) {
                spawn_bot(&mut commands, &mut ids, &content, &rules, &map, &mut rng, id, 0);
            }
        } else {
            for (bot, ..) in players.iter().filter(|(.., bot)| *bot).take(total - wanted) {
                commands.entity(bot).despawn();
            }
        }
        return;
    }
    for team in 0..2u8 {
        let members: Vec<_> = players.iter().filter(|(_, player, _)| player.team == team).collect();
        let humans = members.iter().filter(|(.., bot)| !bot).count();
        let wanted = if !selected.pvp && team == 1 {
            // Co-op: one squad, nobody on the other side.
            humans
        } else if selected.hunt && team == 1 {
            hunt_hostiles(selected, squad)
        } else if selected.no_bots {
            humans
        } else {
            squad as usize
        };
        if members.len() < wanted {
            if let Some(id) = (FIRST_BOT_ID..=LAST_BOT_ID).find(|id| !taken.contains(id)) {
                taken.push(id);
                let bot = spawn_bot(&mut commands, &mut ids, &content, &rules, &map, &mut rng, id, team);
                if rules.hunt && selected.hunt && team == 1 {
                    // A hostile at its own post: most guard a room indoors, the rest patrol.
                    let guard = (id % 5) < HUNT_GUARDS_OF_FIVE;
                    let post = hunt_post(&map, &statics, &mut rng, guard);
                    let yaw = rng.0.range(0.0, std::f32::consts::TAU);
                    let brain = Bot::sentry(post, guard);
                    commands.entity(bot).insert((brain, Transform::from_translation(post).with_rotation(Quat::from_rotation_y(yaw))));
                }
            }
        } else if members.len() > wanted {
            // Too many: release the bots over the count at once (humans are never kicked
            // to make room).
            for (bot, ..) in members.iter().rev().filter(|(_, _, is_bot)| *is_bot).take(members.len() - wanted) {
                commands.entity(*bot).despawn();
            }
        }
    }
}

/// Authority: lobby commands, the countdown, the score limit and the rematch.
#[allow(clippy::too_many_arguments)]
pub fn run_versus(
    time: Res<Time>,
    mut rules: ResMut<Rules>,
    content: Res<Content>,
    map: Res<Map>,
    mut state: ResMut<MatchState>,
    mut orders: MessageReader<CommandEvent>,
    mut players: Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput, Option<&Bot>)>,
    mut fx: MessageWriter<FxEvent>,
    loading: Query<(), With<crate::session::Loading>>,
    observer: Option<Res<crate::session::LocalObserver>>,
    (modes, mut rng, mut relaunch, mut back, mut mode_settings, forged): (Res<Modes>, ResMut<SimRng>, ResMut<Relaunch>, ResMut<LobbyReturn>, ResMut<LobbyModeSettings>, Option<Res<crate::forge::Forged>>),
) {
    let humans_now = |players: &Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput, Option<&Bot>)>| {
        let mut humans = [0; 2];
        for (player, .., bot) in players {
            if bot.is_none() {
                humans[(player.team as usize).min(1)] += 1;
            }
        }
        humans
    };
    let dt = sim_dt(&time);
    let planning = rules.lobby_all_modes && state.phase == Phase::Lobby;
    let mut selected = state.selected_rules(&rules).clone();
    // Time of day: fixed, or a cycle that runs through the match.
    if !rules.horde {
        state.clock += dt;
        state.daylight = state.time_mode.light(state.clock);
        // (Some places are never in full light.)
        state.daylight *= rules.recipe.layout.brightest();
    }
    for order in orders.read() {
        if let PlayerCommand::Custom(wish) = &order.command {
            if let CustomOrder::Bring(what) = wish {
                if state.phase != Phase::Lobby || state.countdown > 0.0 || relaunch.0.is_some() {
                    fx.write(FxEvent::tell(order.player, "NOT NOW: ONLY IN THE LOBBY, BEFORE THE COUNTDOWN"));
                    continue;
                }
                if order.player != 0 && (rules.ranked || selected.ranked) {
                    fx.write(FxEvent::tell(order.player, "NOT IN A RANKED MATCH"));
                    continue;
                }
                if order.player != 0 && selected.host_picks {
                    fx.write(FxEvent::tell(order.player, "THE HOST PICKS THE GAME HERE. SEND IT TO THEM INSTEAD."));
                    continue;
                }
                let was_squad = one_squad(&modes, state.next_mode);
                mode_settings.remember(&selected);
                let Some(title) = bring(what, &modes, &mut state, &mut selected, humans_now(&players)) else { continue };
                // (A co-op pick in between has rules that know nothing of this lobby.)
                selected.lobby_all_modes = rules.lobby_all_modes;
                deal_teams(false, was_squad, &map, &mut players);
                if !planning {
                    relaunch.0 = Some(selected.clone());
                }
                let who = state.roster.iter().find(|r| r.id == order.player).map_or("A SPECTATOR", |r| r.name.as_str());
                fx.write(FxEvent::notice(format!("{who} PICKED {title}")));
                continue;
            }
            if order.player == 0 && relaunch.0.is_none() && state.countdown <= 0.0 {
                relaunch.0 = custom_order(wish, &modes, &rules, &mut state, &mut selected, forged.as_deref());
            }
            continue;
        }
        let PlayerCommand::Lobby(action) = order.command else {
            continue;
        };
        if planning && state.countdown > 0.0 {
            continue;
        }
        let host = order.player == 0;
        // Picking one of the game's own maps puts a forged one away.
        let picks_map = matches!(action, LobbyAction::Map(_) | LobbyAction::MapKind | LobbyAction::MapSize(_) | LobbyAction::NewMap);
        if host && picks_map && selected.forge.is_some() && state.phase == Phase::Lobby && state.countdown <= 0.0 {
            selected.forge = None;
            state.reroll = true;
            state.change_in = SETTLE;
        }
        match action {
            LobbyAction::ToggleReady => {
                if let Some((mut player, ..)) = players.iter_mut().find(|(p, ..)| p.id == order.player) {
                    player.ready = !player.ready;
                }
            }
            LobbyAction::Start if host && state.phase == Phase::Lobby && state.countdown <= 0.0 && state.change_in <= 0.0 && relaunch.0.is_none() => {
                if observer.is_some() && selected.no_bots && humans_now(&players) == [0, 0] {
                    continue;
                }
                // Nobody is left behind: wait for every guest still building the world.
                state.countdown = COUNTDOWN;
                let loading: Vec<&str> = state.roster.iter().filter(|r| r.loading).map(|r| r.name.as_str()).collect();
                if loading.is_empty() {
                    fx.write(FxEvent::Sound { sfx: Sfx::UiAccept, at: None });
                } else {
                    fx.write(FxEvent::tell(0, format!("WAITING FOR {} TO LOAD IN", loading.join(", "))));
                }
            }
            LobbyAction::ReturnToLobby if host && (matches!(state.phase, Phase::Live | Phase::Won) || (rules.horde && matches!(state.phase, Phase::Night | Phase::Lost))) => {
                relaunch.0 = Some(lobby_rules(&rules));
            }
            LobbyAction::TeamRevives if host && state.phase == Phase::Lobby && crate::revival::supported(&selected) => {
                selected.team_revives = !selected.team_revives;
                state.team_revives = selected.team_revives;
            }
            LobbyAction::SwitchTeam if state.phase == Phase::Lobby && selected.pvp => {
                let humans_on = |team: u8, players: &Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput, Option<&Bot>)>| {
                    players.iter().filter(|(p, .., bot)| p.team == team && bot.is_none()).count()
                };
                if let Some(current) = players.iter().find(|(p, ..)| p.id == order.player).map(|(p, ..)| p.team).filter(|_| !selected.hunt) {
                    let other = 1 - current.min(1);
                    if humans_on(other, &players) < state.team_size as usize
                        && let Some((mut player, _, mut transform, ..)) = players.iter_mut().find(|(p, ..)| p.id == order.player)
                    {
                        player.team = other;
                        if rules.pvp {
                            transform.translation = crate::player::spawn_point(&map, player.id, Some(other));
                        }
                    }
                }
            }
            LobbyAction::TimeOfDay(step) if host && (state.phase == Phase::Lobby || rules.forging) => {
                state.time_mode = state.time_mode.step(step as i32);
                state.clock = 0.0;
            }
            LobbyAction::Weather(step) if host && (state.phase == Phase::Lobby || rules.forging) => {
                state.weather_mode = state.weather_mode.step(step as i32);
                state.weather = state.weather_mode.fixed().unwrap_or(selected.recipe.weather);
            }
            LobbyAction::TeamSize(step) if host && state.phase == Phase::Lobby => {
                // A co-op pick sizes its squad; versus teams fit the map (but every human keeps a seat).
                let cap = if coop_mode(&modes, state.next_mode).is_some() { COOP_SQUAD } else { seats(&selected).max(humans_needed(&selected, humans_now(&players))) };
                let size = step_size(selected.battle || is_battle_map(state.next_map), state.team_size, step, cap);
                state.team_size = size;
                selected.team_size = size;
            }
            LobbyAction::Mode(step) if host && state.phase == Phase::Lobby && state.countdown <= 0.0 => {
                let choices = lobby_modes(&modes);
                if !choices.is_empty() {
                    let was_coop = coop_mode(&modes, state.next_mode).is_some();
                    let was_squad = one_squad(&modes, state.next_mode);
                    mode_settings.remember(&selected);
                    let at = choices.iter().position(|m| *m == state.next_mode).unwrap_or(0);
                    state.next_mode = choices[(at as i32 + step as i32).rem_euclid(choices.len() as i32) as usize];
                    // Co-op picks choose from their own maps; back to versus, the lobby's map again.
                    match (was_coop, coop_mode(&modes, state.next_mode).is_some()) {
                        (false, true) => state.next_map = 0,
                        (true, false) => state.next_map = map_choice(&rules),
                        (true, true) => state.next_map = coop_mode(&modes, state.next_mode).map_or(0, |def| state.next_map % coop_maps(def)),
                        _ => {}
                    }
                    // Battlefield brings its own maps; past it, the lobby's map is back.
                    if battle_mode(&modes, state.next_mode) {
                        state.next_map = Some(map_choice(&rules)).filter(|map| is_battle_map(*map)).unwrap_or(BATTLE_MAP);
                    } else if extract_mode(&modes, state.next_mode) {
                        // (And so does Extraction.)
                        state.next_map = Some(map_choice(&rules)).filter(|map| is_extract_map(*map)).unwrap_or(EXTRACT_MAP);
                    } else if is_battle_map(state.next_map) || is_extract_map(state.next_map) {
                        state.next_map = Some(map_choice(&rules)).filter(|map| !is_battle_map(*map) && !is_extract_map(*map)).unwrap_or(0);
                    }
                    let coop_now = coop_mode(&modes, state.next_mode).is_some();
                    if coop_now {
                        state.team_size = state.team_size.min(COOP_SQUAD);
                        selected.team_size = state.team_size;
                    }
                    // The teams follow the mode at once: a co-op pick or a terrorist hunt puts
                    // every human on the squad, back to versus deals them out to both teams again.
                    deal_teams(one_squad(&modes, state.next_mode), was_squad, &map, &mut players);
                    state.change_in = SETTLE;
                }
            }
            LobbyAction::Map(step) if host && state.phase == Phase::Lobby && state.countdown <= 0.0 => {
                if battle_mode(&modes, state.next_mode) {
                    let maps = Layout::WAR.len() as i32;
                    state.next_map = BATTLE_MAP + (state.next_map.saturating_sub(BATTLE_MAP) as i32 + step as i32).rem_euclid(maps) as u8;
                } else if extract_mode(&modes, state.next_mode) {
                    let maps = Layout::EXTRACT.len() as i32;
                    state.next_map = EXTRACT_MAP + (state.next_map.saturating_sub(EXTRACT_MAP) as i32 + step as i32).rem_euclid(maps) as u8;
                } else if let Some(def) = coop_mode(&modes, state.next_mode) {
                    state.next_map = (state.next_map as i32 + step as i32).rem_euclid(coop_maps(def) as i32) as u8;
                } else {
                    // Through the maps of the same kind: the large town's themes, or the set maps.
                    state.next_map = step_map(state.next_map, step);
                }
                state.change_in = SETTLE;
            }
            LobbyAction::MapKind if host && !battle_mode(&modes, state.next_mode) && state.phase == Phase::Lobby && state.countdown <= 0.0 && coop_mode(&modes, state.next_mode).is_none() => {
                state.next_map = other_kind(state.next_map);
                state.change_in = SETTLE;
            }
            LobbyAction::MapSize(step) if host && !battle_mode(&modes, state.next_mode) && state.phase == Phase::Lobby && state.countdown <= 0.0 && coop_mode(&modes, state.next_mode).is_none() => {
                let at = MapSize::ALL.iter().position(|s| *s == choice_size(state.next_map)).unwrap_or(2);
                let size = MapSize::ALL[(at as i32 + step as i32).rem_euclid(MapSize::ALL.len() as i32) as usize];
                if is_random_map(state.next_map) {
                    state.next_map = random_maps_of_size(size)[0];
                    state.change_in = SETTLE;
                } else if let Some(layout) = choice_layout(state.next_map).transport_size(size)
                    && let Some(index) = Layout::VERSUS.iter().position(|candidate| *candidate == layout)
                {
                    state.next_map = Theme::ALL.len() as u8 + index as u8;
                    state.change_in = SETTLE;
                }
            }
            // A random town rolls new streets; a set map is the same every time.
            LobbyAction::NewMap if host && !battle_mode(&modes, state.next_mode) && state.phase == Phase::Lobby && state.countdown <= 0.0 && coop_mode(&modes, state.next_mode).is_none() && is_random_map(state.next_map) => {
                state.reroll = true;
                state.change_in = state.change_in.max(0.2);
            }
            LobbyAction::ScoreLimit(step) if host && state.phase == Phase::Lobby => {
                selected.score_limit = step_value(&SCORE_LIMITS, selected.score_limit, step);
            }
            LobbyAction::TimeLimit(step) if host && state.phase == Phase::Lobby => {
                selected.time_limit = step_value(&TIME_LIMITS, selected.time_limit, step);
            }
            LobbyAction::BotSkill(step) if host && state.phase == Phase::Lobby => {
                let at = (skill_index(selected.difficulty) as i32 + step as i32).clamp(0, BOT_SKILLS.len() as i32 - 1);
                selected.difficulty = BOT_SKILLS[at as usize].1;
            }
            LobbyAction::Bots if host && state.phase == Phase::Lobby => selected.no_bots = !selected.no_bots,
            LobbyAction::HostPicks if host && state.phase == Phase::Lobby => selected.host_picks = !selected.host_picks,
            LobbyAction::Respawn(step) if host && state.phase == Phase::Lobby => {
                selected.respawn_seconds = step_value(&RESPAWNS, selected.respawn_seconds, step);
            }
            // The host calls it: everyone back to the same lobby (as after the results, but now).
            LobbyAction::EndMatch if host && matches!(state.phase, Phase::Live | Phase::Won) && relaunch.0.is_none() => {
                relaunch.0 = Some(lobby_rules(&rules));
            }
            _ => {}
        }
    }

    // Menu-hosted private lobbies stage settings without tearing down the world.
    // Standalone scenario lobbies can still rebuild a selected map immediately.
    if !planning && *rules != selected {
        *rules = selected.clone();
    }
    if state.phase == Phase::Lobby && state.change_in > 0.0 {
        state.change_in = if planning { 0.0 } else { state.change_in - dt };
        if state.change_in <= 0.0 && coop_mode(&modes, state.next_mode).is_some() {
            state.change_in = 0.0;
            state.reroll = false;
            if planning && let Some(mut next) = coop_rules(&modes, state.next_mode, state.next_map, state.team_size, rules.difficulty, rules.recipe.seed) {
                mode_settings.restore(&mut next, humans_now(&players));
                next.team_size = next.team_size.min(COOP_SQUAD);
                next.no_bots = selected.no_bots;
                next.host_picks = selected.host_picks;
                selected = next;
            }
        } else if state.change_in <= 0.0 {
            state.change_in = 0.0;
            let humans = humans_now(&players);
            let base = if selected.pvp { &selected } else { &*rules };
            let mut next = if state.next_mode != base.mode {
                rules_for_mode(&modes, state.next_mode, base, humans).map(|mut next| {
                    mode_settings.restore(&mut next, humans);
                    next
                })
            } else {
                Some(base.clone())
            };
            if let Some(next) = next.as_mut().filter(|next| next.battle) {
                let was = next.recipe.layout;
                next.recipe = map_recipe(state.next_map.max(BATTLE_MAP), next.recipe.seed, next.recipe.biome);
                // The larger the ground, the larger the armies.
                if next.recipe.layout != was {
                    next.team_size = army(next.recipe.layout).max(humans_needed(next, humans));
                }
            }
            if let Some(next) = &mut next
                && !next.battle
                && (state.next_map != map_choice(next) || state.reroll)
            {
                let seed = rng.0.next_u64();
                // A fresh roll of a fixed map gets new colours instead of new streets.
                let fixed = !rolls_streets(state.next_map);
                let biome = if fixed && state.next_map == map_choice(&rules) { Biome::ALL[(seed % Biome::ALL.len() as u64) as usize] } else { next.recipe.biome };
                next.recipe = map_recipe(state.next_map, seed, biome);
                next.map = if state.next_map > Theme::ALL.len() as u8 { 0 } else { state.next_map };
                // A smaller map takes smaller teams (every human keeps a seat).
                if map_size(next) != map_size(&selected) {
                    let cap = team_cap(map_size(next)).max(humans_needed(next, humans));
                    next.team_size = next.team_size.min(cap);
                }
            }
            state.reroll = false;
            match next {
                Some(next) if planning => {
                    state.team_size = next.team_size;
                    selected = Rules { host_picks: selected.host_picks, ..next };
                }
                Some(next) if next != *rules => relaunch.0 = Some(next),
                _ => {
                    state.next_mode = rules.mode;
                    state.next_map = map_choice(&rules);
                }
            }
        }
    }

    // A custom game's own rules come before whatever else touched them.
    if let Some(variant) = selected.custom.clone().filter(|_| !selected.forging) {
        variant.apply(&mut selected);
        if !planning && *rules != selected {
            *rules = selected.clone();
        }
    }
    if planning {
        state.lobby_rules = (selected != *rules).then_some(selected.clone());
    }
    match state.phase {
        Phase::Lobby if rules.hunt && state.countdown <= 0.0 => {
            state.hostiles = players.iter().filter(|(p, ..)| p.team == 1).count() as u16;
            state.lives = HUNT_LIVES;
        }
        Phase::Lobby if state.countdown > 0.0 => {
            if !loading.is_empty() {
                return;
            }
            let before = state.countdown.ceil();
            state.countdown -= dt;
            if state.countdown.ceil() < before && state.countdown > 0.0 {
                fx.write(FxEvent::Sound { sfx: Sfx::UiMove, at: None });
            }
            if state.countdown <= 0.0 && coop_mode(&modes, state.next_mode).is_some() {
                // A co-op pick: its own match starts, and the lobby waits for everyone to come back.
                state.countdown = 0.0;
                let seed = rng.0.next_u64();
                let coop = if planning && !selected.pvp && selected.mode == state.next_mode {
                    Some(selected.clone())
                } else {
                    coop_rules(&modes, state.next_mode, state.next_map, state.team_size, selected.difficulty, seed)
                };
                if let Some(coop) = coop {
                    let teams = players.iter().filter(|(.., bot)| bot.is_none()).map(|(p, ..)| (p.id, p.team)).collect();
                    back.0 = Some(SavedLobby { rules: Rules { host_picks: selected.host_picks, ..rules.clone() }, pick: (state.next_mode, state.next_map), teams });
                    relaunch.0 = Some(coop);
                }
            } else if state.countdown <= 0.0 && planning && (selected.mode != rules.mode || selected.recipe != rules.recipe || selected.forge != rules.forge) {
                state.countdown = 0.05;
                relaunch.0 = Some(selected);
            } else if state.countdown <= 0.0 {
                if planning {
                    *rules = selected;
                    state.lobby_rules = None;
                }
                state.countdown = 0.0;
                state.phase = if rules.horde { Phase::Night } else { Phase::Live };
                state.scores = [0, 0];
                state.kills = 0;
                state.clock = 0.0;
                state.timer = 60.0;
                state.lives = HUNT_LIVES;
                state.time_left = rules.time_limit;
                for (mut player, mut health, mut transform, mut arsenal, mut input, bot) in &mut players {
                    player.kills = 0;
                    player.deaths = 0;
                    player.ready = false;
                    respawn(&content, &map, &rules, &state, &mut player, &mut health, &mut transform, &mut arsenal, &mut input);
                    // Hostiles start back at their posts.
                    if let Some(bot) = bot.filter(|b| b.sentry) {
                        transform.translation = bot.post;
                    }
                }
                let message = if rules.horde { "SURVIVE THE HORDE" } else if rules.extract { "FIND THE LOOT - GET TO A PICKUP" } else if rules.hunt { "CLEAR THE MAP" } else { "FIGHT" };
                fx.write(FxEvent::notice(message));
                fx.write(FxEvent::Sound { sfx: Sfx::Horn, at: None });
            }
        }
        Phase::Live if rules.extract => {
            // Extraction runs its own round (see `extraction`).
            state.hostiles = players.iter().filter(|(p, h, ..)| p.team == 1 && h.alive()).count() as u16;
        }
        Phase::Live if rules.hunt => {
            let hostiles = players.iter().filter(|(p, h, ..)| p.team == 1 && h.alive()).count();
            let posted = players.iter().filter(|(p, ..)| p.team == 1).count();
            let squad_up = players.iter().any(|(p, h, ..)| p.team == 0 && h.alive());
            state.hostiles = hostiles as u16;
            let out_of_time = rules.time_limit > 0.0 && {
                state.time_left -= dt;
                state.time_left <= 0.0
            };
            let outcome = if posted > 0 && hostiles == 0 {
                Some((0, "MAP CLEARED"))
            } else if state.lives == 0 && !squad_up {
                Some((1, "SQUAD LOST"))
            } else if out_of_time {
                Some((1, "OUT OF TIME"))
            } else {
                None
            };
            if let Some((winner, line)) = outcome {
                state.phase = Phase::Won;
                state.winner = winner;
                state.timer = POST_MATCH;
                fx.write(FxEvent::notice(line));
                fx.write(FxEvent::Sound { sfx: if winner == 0 { Sfx::Dawn } else { Sfx::Dusk }, at: None });
            }
        }
        Phase::Live => {
            // Random fronts: every couple of minutes the weather may turn.
            if state.weather_mode == Skies::Fronts {
                state.timer -= dt;
                if state.timer <= 0.0 {
                    let seed = (state.clock * 1000.0) as u64 ^ (state.scores[0] as u64 * 31) ^ (state.scores[1] as u64 * 97);
                    let next = oz_core::worldgen::Weather::ALL[(seed % 4) as usize];
                    state.timer = 70.0 + (seed % 80) as f32;
                    if next != state.weather {
                        state.weather = next;
                        let line = match next {
                            oz_core::worldgen::Weather::Clear => "THE SKY IS CLEARING",
                            oz_core::worldgen::Weather::Overcast => "CLOUDS ROLLING IN",
                            oz_core::worldgen::Weather::Rain => "RAIN IS COMING DOWN",
                            oz_core::worldgen::Weather::Fog => "FOG IS SETTLING IN",
                        };
                        fx.write(FxEvent::notice(line));
                    }
                }
            }
            // Time up: the higher score wins; level scores are a draw (winner 2).
            if rules.time_limit > 0.0 {
                state.time_left -= dt;
                if state.time_left <= 0.0 {
                    state.time_left = 0.0;
                    state.phase = Phase::Won;
                    state.timer = POST_MATCH;
                    let [teal, coral] = state.scores;
                    state.winner = if teal > coral { 0 } else if coral > teal { 1 } else { 2 };
                    fx.write(FxEvent::notice(match state.winner {
                        0 => "TIME - TEAM TEAL WINS",
                        1 => "TIME - TEAM CORAL WINS",
                        _ => "TIME - IT'S A DRAW",
                    }));
                    fx.write(FxEvent::Sound { sfx: Sfx::Dawn, at: None });
                }
            }
            for team in 0..2 {
                if state.phase != Phase::Live {
                    break;
                }
                if rules.score_limit > 0 && state.scores[team] >= rules.score_limit {
                    state.phase = Phase::Won;
                    state.winner = team as u8;
                    state.timer = POST_MATCH;
                    let name = ["TEAL", "CORAL"][team];
                    fx.write(FxEvent::notice(format!("TEAM {name} WINS")));
                    fx.write(FxEvent::Sound { sfx: Sfx::Dawn, at: None });
                    break;
                }
            }
        }
        Phase::Won if rules.extract => {}
        Phase::Won => {
            state.timer -= dt;
            if state.timer <= 0.0 && relaunch.0.is_none() {
                // Back to the lobby: the same rules on a freshly built copy of the map, so
                // nothing of the last match (scores, streaks, wreckage, loot, bots) carries over.
                relaunch.0 = Some(lobby_rules(&rules));
            }
        }
        _ => {}
    }
}

/// The teams follow the mode at once: a co-op pick or a terrorist hunt puts every human on the
/// squad, back to versus deals them out to both teams again.
fn deal_teams(squad: bool, was_squad: bool, map: &Map, players: &mut Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput, Option<&Bot>)>) {
    if squad == was_squad {
        return;
    }
    let mut humans: Vec<_> = players.iter_mut().filter(|(.., bot)| bot.is_none()).collect();
    humans.sort_by_key(|(p, ..)| p.id);
    for (index, (player, _, transform, ..)) in humans.iter_mut().enumerate() {
        let team = if squad { 0 } else { (index % 2) as u8 };
        if player.team != team {
            player.team = team;
            transform.translation = crate::player::spawn_point(map, player.id, Some(team));
        }
    }
}

/// Puts a lobby on someone's own game or map, whatever mode it was on. Says what was picked.
fn bring(what: &crate::share::Creation, modes: &Modes, state: &mut MatchState, selected: &mut Rules, humans: [usize; 2]) -> Option<String> {
    let what = what.clone().sane()?;
    let title = what.title();
    // (Only where the game has custom games at all.)
    let custom = modes.0.iter().position(|m| m.playable && (m.rules)(0).custom.is_some())?;
    // A map alone is played in the mode the lobby is on, if that can be.
    let stays = selected.mode == state.next_mode && if what.game.is_some() { selected.custom.is_some() } else { selected.takes_forge() };
    if !stays {
        *selected = rules_for_mode(modes, custom as u8, selected, humans)?;
    }
    crate::share::put_on(what, selected);
    state.next_mode = selected.mode;
    state.next_map = map_choice(selected);
    state.team_size = selected.team_size;
    state.team_revives = selected.team_revives;
    state.reroll = false;
    state.change_in = 0.0;
    Some(title)
}

/// Carries out what the host asked for with [`CustomOrder`]. Returns rules to go to at once.
fn custom_order(wish: &CustomOrder, modes: &Modes, rules: &Rules, state: &mut MatchState, selected: &mut Rules, forged: Option<&crate::forge::Forged>) -> Option<Rules> {
    let mode = |forging: bool| {
        modes.0.iter().position(|m| m.playable && {
            let r = (m.rules)(0);
            if forging { r.forging } else { r.custom.is_some() && !r.forging }
        })
    };
    let lobby = state.phase == Phase::Lobby;
    match wish {
        CustomOrder::Variant(variant) if lobby && selected.custom.is_some() => variant.clone().sane().apply(selected),
        CustomOrder::Map(Some(map)) if lobby && selected.takes_forge() => {
            let map = map.clone().sane();
            selected.recipe = map.recipe;
            selected.map = 0;
            state.next_map = map_choice(selected);
            state.reroll = false;
            selected.forge = Some(std::sync::Arc::new(map));
        }
        CustomOrder::Map(None) if lobby && selected.forge.is_some() => {
            selected.forge = None;
            state.reroll = true;
            state.change_in = SETTLE;
        }
        // Forge: another map (or an empty one), with the world it is built on.
        CustomOrder::Map(Some(map)) if rules.forging => {
            let map = map.clone().sane();
            return Some(Rules { recipe: map.recipe, forge: Some(std::sync::Arc::new(map)), ..rules.clone() });
        }
        CustomOrder::Edit if lobby => {
            let at = mode(true)?;
            let mut next = (modes.0[at].rules)(selected.recipe.seed);
            next.mode = at as u8;
            if let Some(map) = &selected.forge {
                next.recipe = map.recipe;
                next.forge = Some(map.clone());
            } else if oz_core::forge::base_allowed(selected.recipe.layout) {
                next.recipe = selected.recipe;
            }
            // Kept for the way back.
            next.custom = selected.custom.clone();
            next.lobby_all_modes = rules.lobby_all_modes;
            next.host_picks = rules.host_picks;
            return Some(next);
        }
        CustomOrder::Play if rules.forging => {
            let map = forged?.map.clone();
            let at = mode(false)?;
            let mut next = (modes.0[at].rules)(map.recipe.seed);
            next.mode = at as u8;
            next.recipe = map.recipe;
            next.forge = Some(std::sync::Arc::new(map));
            if let Some(variant) = &rules.custom {
                variant.apply(&mut next);
            }
            next.lobby_all_modes = rules.lobby_all_modes;
            next.host_picks = rules.host_picks;
            return Some(next);
        }
        _ => {}
    }
    None
}

/// The rules to go back to the lobby with: the same mode, but an extraction run starts over
/// (its progress would otherwise carry the next round straight in).
pub fn lobby_rules(rules: &Rules) -> Rules {
    let mut lobby = rules.clone();
    lobby.run = Default::default();
    lobby
}

/// Authority, co-op matches: the host takes everyone back to the lobby they left (or a fresh
/// one on the first versus mode), and when the match is lost (or won) everyone goes back on
/// their own once the results have been up for [`COOP_RESULTS`] seconds.
#[allow(clippy::too_many_arguments)]
pub fn back_to_lobby(
    time: Res<Time>,
    mut orders: MessageReader<CommandEvent>,
    rules: Res<Rules>,
    modes: Res<Modes>,
    mut state: ResMut<MatchState>,
    mut relaunch: ResMut<Relaunch>,
    back: Res<LobbyReturn>,
    mut armed: Local<bool>,
) {
    if rules.pvp || versus_modes(&modes).is_empty() {
        orders.clear();
        return;
    }
    let mut go = false;
    for order in orders.read() {
        go |= order.player == 0 && matches!(order.command, PlayerCommand::Lobby(LobbyAction::BackToLobby | LobbyAction::EndMatch | LobbyAction::ReturnToLobby));
    }
    if state.over() {
        if !*armed {
            *armed = true;
            state.back_in = COOP_RESULTS;
        }
        state.back_in = (state.back_in - sim_dt(&time)).max(0.0);
        go |= state.back_in <= 0.0;
    } else {
        *armed = false;
    }
    if !go || relaunch.0.is_some() {
        return;
    }
    // The saved lobby stays put until the relaunch has used it for the teams and the pick.
    relaunch.0 = back.0.as_ref().map(|saved| saved.rules.clone()).or_else(|| {
        let mode = *versus_modes(&modes).first()?;
        let mut lobby = (modes.0[mode as usize].rules)(rules.recipe.seed ^ 0x10bb);
        lobby.mode = mode;
        Some(lobby)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armies_grow_in_steps_that_reach_both_ends() {
        let mut size = 1;
        let mut presses = 0;
        while size < BATTLE_TEAM {
            size = step_size(true, size, 1, BATTLE_TEAM);
            presses += 1;
        }
        assert!(presses < 16, "{presses} presses to a full army");
        while size > 1 {
            size = step_size(true, size, -1, BATTLE_TEAM);
        }
        // A size between two steps finds its way back, and a small team goes one by one.
        assert_eq!((step_size(true, 33, -1, BATTLE_TEAM), step_size(true, 33, 1, BATTLE_TEAM)), (32, 40));
        assert_eq!((step_size(false, 3, 1, 6), step_size(false, 6, 1, 6), step_size(false, 1, -1, 6)), (4, 6, 1));
        assert!(Layout::WAR.into_iter().all(|l| army(l) <= BATTLE_TEAM));
    }

    #[test]
    fn newcomers_balance_the_humans() {
        assert_eq!(team_for_newcomer([(0, false)].into_iter()), 1);
        assert_eq!(team_for_newcomer([(0, false), (1, false)].into_iter()), 0);
        // Bots do not count: they make room.
        assert_eq!(team_for_newcomer([(0, false), (1, true), (1, true)].into_iter()), 1);
    }

    #[test]
    fn every_map_has_a_size_and_each_size_starts_on_its_random_town() {
        let mut seen = 0;
        for size in MapSize::ALL {
            let maps = maps_of_size(size);
            assert!(maps.len() >= 3, "{size:?}: {maps:?}");
            assert!(rolls_streets(maps[0]), "{size:?} starts on a random town");
            for choice in &maps {
                assert_eq!(map_recipe(*choice, 5, Biome::IronShoals).layout.size(), size);
            }
            seen += maps.len();
        }
        assert_eq!(seen, MAPS as usize, "every map choice is in exactly one size");
        assert_eq!(maps_of_size(MapSize::Large)[0], 0, "large starts on the themed random town (the default)");
        assert_eq!(choice_layout(maps_of_size(MapSize::Small)[0]), Layout::SmallTown);
        let a = map_recipe(maps_of_size(MapSize::Small)[0], 1, Biome::IronShoals);
        let b = map_recipe(maps_of_size(MapSize::Small)[0], 2, Biome::IronShoals);
        assert_ne!(a.seed, b.seed, "the small town rolls new streets");
    }
}
