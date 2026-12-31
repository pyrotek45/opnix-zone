//! Runs the custom games: who is on which side, flags, hills, the core, infection, the
//! titan, lives and rounds, arms race guns, race gates, and who has won.
//!
//! Everything here is the authority's; clients draw [`CustomState`]. Rounds and points are
//! decided from [`Fallen`], which the one place that deals damage fills in.

use super::{Boost, CustomState, Fallen, Game, Law, Mark, Opt, SOLO, Variant, Weapons, boost, mark};
use crate::{
    bots::Bot,
    nav::{Nav, NavScratch},
    objective::{NEUTRAL, TEAM_NAMES},
    player::{Arsenal, Health, Player, PlayerInput, base_centre, respawn},
    session::{Content, Map, Statics},
    sim_dt,
    state::{FxEvent, MatchState, Phase, Rules, SimRng},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oz_core::{
    arsenal::{GunClass, resolve},
    content::Catalog,
    forge::Role,
    synth::Sfx,
    worldgen::World as GameMap,
};

/// How close a flag or the core is picked up from.
const REACH: f32 = 1.7;
/// Hills reach this far, at an object's full size.
pub const HILL_RADIUS: f32 = 5.0;
/// Half the way between the posts of a race gate, at full size.
pub const GATE_HALF: f32 = 3.4;
/// Pause between rounds.
const REST: f32 = 5.0;
/// Points for lasting an infection round.
const SURVIVED: i32 = 3;
/// Points for bringing the titan down.
const TITAN_KILL: i32 = 2;
/// A dropped core goes back to its stand after this long.
const CORE_RETURN: f32 = 20.0;
const POST_MATCH: f32 = 14.0;

pub fn custom(rules: Option<Res<Rules>>) -> bool {
    rules.is_some_and(|rules| rules.custom.is_some() && !rules.forging)
}

/// Every machine: keeps the rules of a hit next to the state that is hit with them.
pub fn read_law(rules: Res<Rules>, content: Res<Content>, mut state: ResMut<MatchState>) {
    let law = if rules.forging {
        Law { on: true, damage: 0.0, ..Law::default() }
    } else {
        rules.custom.as_ref().map_or_else(Law::default, Variant::law)
    };
    if state.custom.law != law {
        state.custom.law = law;
    }
    let rungs = if rules.custom.as_ref().is_some_and(|v| v.game == Game::ArmsRace) { ladder(&content).len() as u16 } else { 0 };
    if state.custom.rungs != rungs {
        state.custom.rungs = rungs;
    }
}

/// Puts everyone on the side the picked game wants: a team each, one squad, or two teams.
pub fn seat_players(rules: Res<Rules>, state: Res<MatchState>, mut players: Query<(&mut Player, Has<Bot>)>, mut was_one: Local<bool>) {
    let selected = state.selected_rules(&rules);
    if selected.hunt || !selected.pvp || rules.forging {
        // One squad: whoever had a side of their own joins it.
        for (mut player, _) in players.iter_mut().filter(|(p, _)| p.team >= SOLO) {
            player.team = 0;
        }
        return;
    }
    let custom = selected.custom.as_ref();
    if custom.is_some_and(Variant::solo) {
        *was_one = true;
        let mut taken: Vec<u8> = players.iter().filter(|(p, _)| p.team >= SOLO).map(|(p, _)| p.team).collect();
        for (mut player, _) in &mut players {
            if player.team < SOLO
                && let Some(free) = (SOLO..=255).find(|t| !taken.contains(t))
            {
                taken.push(free);
                player.team = free;
            }
        }
        return;
    }
    let pooled = custom.is_some_and(Variant::tallied);
    if pooled {
        *was_one = true;
        if state.phase == Phase::Lobby {
            for (mut player, _) in players.iter_mut().filter(|(p, _)| p.team != 0) {
                player.team = 0;
            }
        } else if custom.is_some_and(|v| v.game == Game::Titan) {
            // Whoever joins in the middle is one of the crowd.
            for (mut player, _) in &mut players {
                let team = (state.custom.titan == Some(player.id)) as u8;
                if player.team != team {
                    player.team = team;
                }
            }
        }
        return;
    }
    // Back to two teams: deal out whoever has no side of the two.
    if std::mem::take(&mut *was_one) || players.iter().any(|(p, _)| p.team >= SOLO) {
        let mut all: Vec<_> = players.iter_mut().collect();
        all.sort_by_key(|(p, bot)| (*bot, p.id));
        for (i, (player, _)) in all.iter_mut().enumerate() {
            player.team = (i % 2) as u8;
        }
    }
}

/// Where things go on this map for this game: forged objects first, else good spots found
/// the way the objective modes find theirs.
#[derive(Default)]
pub struct Places {
    key: Option<(usize, Game)>,
    flags: Vec<Vec3>,
    hills: Vec<(Vec3, f32)>,
    cores: Vec<Vec3>,
    gates: Vec<(Vec3, f32, f32)>,
}

impl Places {
    fn find(game: Game, rules: &Rules, map: &Map, statics: &Statics, nav: Option<&Nav>, scratch: &mut NavScratch) -> Self {
        let mut out = Places { key: Some((std::sync::Arc::as_ptr(&map.0) as usize, game)), ..default() };
        let forged = |role| rules.forge.iter().flat_map(move |f| f.with_role(role)).copied().collect::<Vec<_>>();
        let own_points = |scratch: &mut NavScratch| crate::objective::domination_points(map, statics, nav, scratch);
        match game {
            Game::Flag => {
                let stands = forged(Role::Flag);
                out.flags = (0..2u8)
                    .map(|team| {
                        stands.iter().find(|o| o.team == team).map(|o| o.position()).unwrap_or_else(|| {
                            let c = base_centre(map, team).unwrap_or(map.spawn);
                            if map.raised_spawns.is_empty() { crate::objective::bomb_home(map, statics, nav, scratch, team) } else { map.spawn_feet(map.team_spawns[team as usize].first().copied().unwrap_or(c)) }
                        })
                    })
                    .collect();
            }
            Game::Hill => {
                out.hills = forged(Role::Hill).iter().map(|o| (o.position(), HILL_RADIUS * o.scale())).collect();
                if out.hills.is_empty() {
                    // The middle one first.
                    let points = own_points(scratch);
                    out.hills = [1, 0, 2].into_iter().filter_map(|i| points.get(i)).map(|p| (*p, HILL_RADIUS)).collect();
                }
            }
            Game::Core => {
                out.cores = forged(Role::Core).iter().map(|o| o.position()).collect();
                if out.cores.is_empty() {
                    out.cores = own_points(scratch).get(1).copied().into_iter().collect();
                }
            }
            Game::Race => {
                let mut gates = forged(Role::Checkpoint);
                gates.sort_by_key(|o| (o.channel, o.id));
                out.gates = gates.iter().map(|o| (o.position(), GATE_HALF * o.scale(), o.yaw())).collect();
                if out.gates.len() < 2 {
                    let mut at: Vec<Vec3> = Vec::new();
                    let middle = (base_centre(map, 0).unwrap_or(map.spawn) + base_centre(map, 1).unwrap_or(map.spawn)) * 0.5;
                    for i in 0..6 {
                        let want = middle + Vec2::from_angle(i as f32 / 6.0 * std::f32::consts::TAU) * map.arena * 0.5;
                        let spot = crate::objective::spot(map, statics, nav, scratch, want, &at, false);
                        at.push(spot);
                    }
                    out.gates = (0..at.len())
                        .map(|i| {
                            let way = at[(i + 1) % at.len()] - at[(i + at.len() - 1) % at.len()];
                            (at[i], GATE_HALF, f32::atan2(-way.x, -way.z))
                        })
                        .collect();
                }
            }
            _ => {}
        }
        out
    }
}

/// The guns of an arms race, in order: a couple of each kind, sidearms last. After the last
/// one come bare hands.
pub fn ladder(content: &Catalog) -> Vec<u8> {
    let mut out = Vec::new();
    for class in [GunClass::Rifle, GunClass::Smg, GunClass::Shotgun, GunClass::Lmg, GunClass::Sniper, GunClass::Launcher, GunClass::Pistol] {
        let guns = content.weapons.iter().enumerate().filter(|(_, w)| w.class == class && w.frame.is_some()).map(|(i, _)| i as u8);
        out.extend(guns.take(2));
    }
    out
}

/// Gives a player what the rules say they carry. Called on every new life and class.
pub fn equip(rules: &Rules, state: &MatchState, content: &Catalog, player: &mut Player, arsenal: &mut Arsenal) {
    let Some(v) = rules.custom.as_ref().filter(|_| !rules.forging) else { return };
    let luck = |salt: u32| (player.id as u32 + 1).wrapping_mul(2_654_435_761).wrapping_add((player.deaths as u32 * 7 + salt).wrapping_mul(1_640_531_527)) >> 9;
    let guns = |class: GunClass| -> Vec<u8> { content.weapons.iter().enumerate().filter(|(_, w)| w.class == class && w.frame.is_some()).map(|(i, _)| i as u8).collect() };
    let any: Vec<u8> = content.weapons.iter().enumerate().filter(|(_, w)| w.frame.is_some()).map(|(i, _)| i as u8).collect();
    let claws = v.game == Game::Infection && player.team == 1 && state.custom.round > 0;
    let picked: Option<Vec<u8>> = match v.weapons() {
        _ if claws => Some(Vec::new()),
        Weapons::Own | Weapons::Scavenge => None,
        Weapons::Hands => Some(Vec::new()),
        Weapons::Only(class) => {
            let all = guns(class);
            // The one your class carries if it is of the kind, and another to switch to.
            let own = all.iter().copied().find(|i| arsenal.owns(*i as usize));
            let first = own.or_else(|| all.get(luck(1) as usize % all.len().max(1)).copied());
            let second = all.iter().copied().filter(|i| Some(*i) != first).nth(luck(2) as usize % all.len().saturating_sub(1).max(1));
            Some(first.into_iter().chain(second).collect())
        }
        Weapons::Random if any.is_empty() => None,
        Weapons::Random => Some(vec![any[luck(3) as usize % any.len()], any[luck(4) as usize % any.len()]]),
        Weapons::Ladder => Some(ladder(content).get(state.custom.points(player.id) as usize).copied().into_iter().collect()),
    };
    match picked {
        // Bare hands: whatever they carry is empty. (It fills up again on another life.)
        Some(picked) if picked.is_empty() => {
            for weapon in &mut arsenal.weapons {
                (weapon.ammo, weapon.reserve) = (0, 0);
            }
            if let Some(sidearm) = guns(GunClass::Pistol).into_iter().find(|i| arsenal.owns(*i as usize)) {
                arsenal.current = sidearm;
            }
            arsenal.reload = 0.0;
        }
        Some(picked) => {
            for (i, (weapon, def)) in arsenal.weapons.iter_mut().zip(&content.weapons).enumerate() {
                weapon.owned = picked.contains(&(i as u8));
                if weapon.owned {
                    weapon.ammo = resolve(def, weapon, &content.attachments).mag;
                    weapon.reserve = def.reserve;
                }
            }
            arsenal.current = picked[0];
            arsenal.reload = 0.0;
            arsenal.burst = 0;
        }
        None => {}
    }
    if v.value(Opt::Gear) == 0.0 || claws {
        player.gear_left = 0;
    }
}

/// Where a custom game brings a player back, unless anywhere will do (then `None`).
pub fn spawn_spot(rules: &Rules, state: &MatchState, map: &GameMap, player: &Player, enemies: &[Vec3], friends: &[Vec3]) -> Option<Vec3> {
    let v = rules.custom.as_ref()?;
    if v.game == Game::Race {
        // At the last gate they went through.
        let gates: Vec<&Mark> = state.custom.marks.iter().filter(|m| m.kind == mark::GATE).collect();
        let passed = state.custom.points(player.id) as usize;
        if passed > 0 && !gates.is_empty() {
            return Some(gates[(passed - 1) % gates.len()].at + Vec3::Y * 0.05);
        }
    }
    let own = !map.raised_spawns.is_empty();
    if !own && !matches!(v.game, Game::Flag) {
        return None;
    }
    if !v.solo() {
        return Some(crate::player::clear_spawn(map, player.team, player.id, enemies, friends));
    }
    // Everyone for themselves: any spawn of either side, the further from trouble the better.
    let best = |team: u8| crate::player::clear_spawn(map, team, player.id, enemies, friends);
    let room = |at: Vec3| enemies.iter().chain(friends).map(|e| e.distance(at)).fold(f32::MAX, f32::min);
    [best(0), best(1)].into_iter().max_by(|a, b| room(*a).total_cmp(&room(*b)))
}

/// May a downed player come back yet?
pub fn may_return(rules: &Rules, state: &MatchState, player: u8) -> bool {
    match &rules.custom {
        Some(v) if v.game == Game::LastStanding && state.phase == Phase::Live => state.custom.lives.iter().any(|(id, n)| *id == player && *n > 0),
        _ => true,
    }
}

/// Everything needed to put people somewhere.
#[derive(SystemParam)]
pub struct Field<'w, 's> {
    rules: Res<'w, Rules>,
    content: Res<'w, Content>,
    map: Res<'w, Map>,
    statics: Res<'w, Statics>,
    nav: Option<Res<'w, Nav>>,
    solids: crate::around::Solids<'w, 's, Without<Player>>,
    history: ResMut<'w, crate::spawning::SpawnHistory>,
    rng: ResMut<'w, SimRng>,
    scratch: ResMut<'w, NavScratch>,
}

type Fighters<'w, 's> = Query<'w, 's, (&'static mut Player, &'static mut Health, &'static mut Transform, &'static mut Arsenal, &'static mut PlayerInput)>;

impl Field<'_, '_> {
    /// A fresh life for everybody, spread out over the map.
    fn everyone_back(&mut self, state: &MatchState, players: &mut Fighters, now: f32) {
        let mut placed: Vec<crate::spawning::Fighter> = Vec::new();
        for (mut player, mut health, mut transform, mut arsenal, mut input) in players {
            respawn(&self.content, &self.map, &self.rules, state, &mut player, &mut health, &mut transform, &mut arsenal, &mut input);
            let (friends, enemies): (Vec<_>, Vec<_>) = placed.iter().partition(|f| f.team == player.team);
            let at = |list: Vec<&crate::spawning::Fighter>| list.iter().map(|f| f.at).collect::<Vec<_>>();
            if let Some(at) = spawn_spot(&self.rules, state, &self.map, &player, &at(enemies), &at(friends)) {
                transform.translation = at;
            } else if player.team >= SOLO
                && let Some(nav) = &self.nav
            {
                transform.translation = crate::spawning::position(&self.map, &self.statics, nav, &self.solids, player.team, &placed, state, &mut self.history, now, &mut self.rng);
            }
            player.protect = 2.5;
            placed.push(crate::spawning::Fighter { team: player.team, at: transform.translation, firing: false });
        }
    }
}

fn finish(state: &mut MatchState, fx: &mut MessageWriter<FxEvent>, winner: u8, champion: Option<u8>, line: String) {
    state.phase = Phase::Won;
    state.timer = POST_MATCH;
    state.winner = winner;
    state.custom.champion = champion;
    fx.write(FxEvent::notice(line));
    fx.write(FxEvent::Sound { sfx: Sfx::Dawn, at: None });
}

fn say(fx: &mut MessageWriter<FxEvent>, text: impl Into<String>, sfx: Sfx) {
    fx.write(FxEvent::notice(text.into()));
    fx.write(FxEvent::Sound { sfx, at: None });
}

/// A point for whoever is scoring: the player, or their team.
fn award(state: &mut MatchState, solo: bool, player: u8, team: u8, points: i32) {
    if solo {
        state.custom.add(player, points);
    } else if let Some(score) = state.scores.get_mut(team as usize) {
        *score = score.saturating_add_signed(points);
    }
}

/// Someone on the field, copied out so the rules can be worked out in peace.
#[derive(Clone, Copy)]
struct Who {
    id: u8,
    team: u8,
    at: Vec3,
    alive: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn run_games(
    time: Res<Time>,
    mut field: Field,
    mut state: ResMut<MatchState>,
    mut players: Fighters,
    mut fx: MessageWriter<FxEvent>,
    mut places: Local<Places>,
    mut second: Local<f32>,
) {
    let Some(v) = field.rules.custom.clone() else { return };
    let dt = sim_dt(&time);
    let state = &mut *state;
    let key = (std::sync::Arc::as_ptr(&field.map.0) as usize, v.game);
    if places.key != Some(key) {
        *places = Places::find(v.game, &field.rules, &field.map, &field.statics, field.nav.as_deref(), &mut field.scratch);
    }
    match state.phase {
        Phase::Lobby => {
            let fresh = CustomState { law: state.custom.law, ..default() };
            if state.custom != fresh {
                state.custom = fresh;
            }
            return;
        }
        Phase::Live => {}
        _ => return,
    }
    let now = time.elapsed_secs();
    let begin = state.custom.round == 0;
    let fallen = std::mem::take(&mut state.custom.fallen);
    let name = |state: &MatchState, id: u8| state.roster.iter().find(|r| r.id == id).map_or_else(|| "SOMEONE".to_string(), |r| r.name.clone());

    if begin {
        state.custom.round = 1;
        *second = 0.0;
        let mark = |kind, team, at: Vec3| Mark { kind, team, at, home: at, state: mark::HOME, holder: None, size: 0.0, yaw: 0.0 };
        state.custom.marks = match v.game {
            Game::Flag => places.flags.iter().enumerate().map(|(team, at)| mark(mark::FLAG, team as u8, *at)).collect(),
            Game::Hill => places.hills.first().map(|(at, size)| Mark { size: *size, ..mark(mark::HILL, NEUTRAL, *at) }).into_iter().collect(),
            Game::Core => places.cores.iter().map(|at| mark(mark::CORE, NEUTRAL, *at)).collect(),
            Game::Race => places.gates.iter().map(|(at, size, yaw)| Mark { size: *size, yaw: *yaw, ..mark(mark::GATE, NEUTRAL, *at) }).collect(),
            _ => Vec::new(),
        };
        state.custom.timer = v.value(Opt::HillMove);
        match v.game {
            Game::Infection | Game::LastStanding => begin_round(&v, &mut field, state, &mut players, &mut fx, now),
            _ => {
                field.everyone_back(state, &mut players, now);
                if v.game == Game::Titan {
                    let ids: Vec<u8> = players.iter().map(|(p, ..)| p.id).collect();
                    if let Some(id) = field.rng.0.pick(&ids).copied() {
                        crown(&v, &field, state, &mut players, id, &mut fx);
                    }
                }
            }
        }
        return;
    }

    let who: Vec<Who> = players.iter().map(|(p, h, t, ..)| Who { id: p.id, team: p.team, at: t.translation, alive: h.alive() }).collect();
    let person = |id: u8| who.iter().find(|w| w.id == id).copied();
    let solo = v.solo();
    *second += dt;
    let tick = *second >= 1.0;
    if tick {
        *second -= 1.0;
    }

    match v.game {
        Game::FreeForAll => {
            for f in &fallen {
                match f.by.filter(|by| *by != f.victim) {
                    Some(by) => state.custom.add(by, 1),
                    None => state.custom.add(f.victim, -1),
                }
            }
        }
        Game::Flag => {
            let need_home = v.is_on(Opt::FlagHome);
            let wait = v.value(Opt::FlagReturn);
            let water = field.map.water;
            for i in 0..state.custom.marks.len() {
                let mut flag = state.custom.marks[i];
                let stand = flag.home;
                let title = TEAM_NAMES[(flag.team as usize).min(1)];
                if flag.state == mark::CARRIED {
                    let holder = flag.holder.and_then(person);
                    match holder {
                        Some(h) if h.alive && h.team != flag.team => {
                            flag.at = h.at;
                            let own = state.custom.marks.iter().find(|m| m.team == h.team);
                            let own_home = own.is_none_or(|m| m.state == mark::HOME);
                            let base = own.map_or(stand, |m| m.home);
                            if h.at.distance(base) < REACH + 0.8 {
                                if own_home || !need_home {
                                    flag = Mark { at: stand, state: mark::HOME, holder: None, size: 0.0, ..flag };
                                    award(state, solo, h.id, h.team, 1);
                                    let line = format!("{} CAPTURED THE {title} FLAG", name(state, h.id));
                                    say(&mut fx, line, Sfx::Streak);
                                } else if tick {
                                    fx.write(FxEvent::tell(h.id, "YOUR OWN FLAG IS NOT HOME"));
                                }
                            }
                        }
                        gone => {
                            if let Some(h) = gone {
                                flag.at = h.at;
                            }
                            flag.state = mark::DROPPED;
                            flag.holder = None;
                            flag.size = if wait > 0.0 { wait } else { 30.0 };
                            say(&mut fx, format!("{title} FLAG DROPPED"), Sfx::Alarm);
                        }
                    }
                } else {
                    if flag.state == mark::DROPPED {
                        flag.size -= dt;
                        let touched = wait == 0.0 && who.iter().any(|w| w.alive && w.team == flag.team && w.at.distance(flag.at) < REACH);
                        if flag.size <= 0.0 || touched || flag.at.y < water - 0.2 {
                            flag = Mark { at: stand, state: mark::HOME, holder: None, size: 0.0, ..flag };
                            say(&mut fx, format!("{title} FLAG RETURNED"), Sfx::UiAccept);
                        }
                    }
                    if let Some(taker) = who.iter().find(|w| w.alive && w.team < 2 && w.team != flag.team && w.at.distance(flag.at) < REACH) {
                        flag.state = mark::CARRIED;
                        flag.holder = Some(taker.id);
                        let line = format!("{} HAS THE {title} FLAG", name(state, taker.id));
                        say(&mut fx, line, Sfx::Alarm);
                    }
                }
                state.custom.marks[i] = flag;
            }
        }
        Game::Hill => {
            let every = v.value(Opt::HillMove);
            if every > 0.0 && places.hills.len() > 1 {
                state.custom.timer -= dt;
                if state.custom.timer <= 0.0 {
                    state.custom.timer = every;
                    let here = state.custom.marks.first().map(|m| m.at);
                    let others: Vec<_> = places.hills.iter().filter(|(at, _)| Some(*at) != here).copied().collect();
                    if let (Some((at, size)), Some(hill)) = (field.rng.0.pick(&others).copied(), state.custom.marks.first_mut()) {
                        *hill = Mark { at, size, team: NEUTRAL, holder: None, state: mark::HOME, ..*hill };
                        say(&mut fx, "THE HILL HAS MOVED", Sfx::Horn);
                    }
                }
            }
            if let Some(mut hill) = state.custom.marks.first().copied() {
                let on: Vec<&Who> = who.iter().filter(|w| w.alive && on_hill(&hill, w.at)).collect();
                let mut sides: Vec<u8> = on.iter().map(|w| w.team).collect();
                sides.sort_unstable();
                sides.dedup();
                let before = (hill.team, hill.holder);
                hill.state = if sides.len() > 1 { mark::CONTESTED } else { mark::HOME };
                match (&sides[..], on.first()) {
                    ([side], Some(king)) => {
                        hill.team = if solo { NEUTRAL } else { *side };
                        hill.holder = solo.then_some(king.id);
                        if tick {
                            award(state, solo, king.id, king.team, 1);
                        }
                    }
                    ([], _) => (hill.team, hill.holder) = (NEUTRAL, None),
                    _ => {}
                }
                if before != (hill.team, hill.holder) && hill.state == mark::HOME && !on.is_empty() {
                    let line = match hill.holder {
                        Some(id) => format!("{} HOLDS THE HILL", name(state, id)),
                        None => format!("TEAM {} HOLDS THE HILL", TEAM_NAMES[(hill.team as usize).min(1)]),
                    };
                    say(&mut fx, line, Sfx::UiAccept);
                }
                state.custom.marks[0] = hill;
            }
        }
        Game::Core => {
            for i in 0..state.custom.marks.len() {
                let mut core = state.custom.marks[i];
                let stand = core.home;
                if core.state == mark::CARRIED {
                    match core.holder.and_then(person) {
                        Some(h) if h.alive => {
                            core.at = h.at;
                            if tick {
                                award(state, solo, h.id, h.team, 1);
                            }
                        }
                        gone => {
                            if let Some(h) = gone {
                                core.at = h.at;
                            }
                            core = Mark { state: mark::DROPPED, holder: None, team: NEUTRAL, size: CORE_RETURN, ..core };
                            say(&mut fx, "THE CORE IS LOOSE", Sfx::Alarm);
                        }
                    }
                } else {
                    if core.state == mark::DROPPED {
                        core.size -= dt;
                        if core.size <= 0.0 || core.at.y < field.map.water - 0.2 {
                            core = Mark { state: mark::HOME, at: stand, size: 0.0, ..core };
                            say(&mut fx, "THE CORE IS BACK ON ITS STAND", Sfx::UiAccept);
                        }
                    }
                    let busy = |id: u8| state.custom.carrying(id).is_some();
                    if let Some(taker) = who.iter().find(|w| w.alive && w.at.distance(core.at) < REACH && !busy(w.id)) {
                        core = Mark { state: mark::CARRIED, holder: Some(taker.id), team: if solo { NEUTRAL } else { taker.team }, ..core };
                        let line = format!("{} HAS THE CORE", name(state, taker.id));
                        say(&mut fx, line, Sfx::Streak);
                    }
                }
                state.custom.marks[i] = core;
            }
        }
        Game::Infection => infection(&v, &fallen, &who, &mut field, state, &mut players, &mut fx, dt, now),
        Game::ArmsRace => {
            let rungs = ladder(&field.content).len() as u16;
            let mut changed = Vec::new();
            for f in &fallen {
                let Some(by) = f.by.filter(|by| *by != f.victim) else { continue };
                if f.melee && v.is_on(Opt::Setback) && state.custom.points(f.victim) > 0 {
                    state.custom.add(f.victim, -1);
                    fx.write(FxEvent::tell(f.victim, "SET BACK A GUN"));
                }
                state.custom.add(by, 1);
                changed.push(by);
                let at = state.custom.points(by);
                if at > rungs {
                    let team = person(by).map_or(2, |w| w.team);
                    let line = format!("{} WINS THE ARMS RACE", name(state, by));
                    finish(state, &mut fx, team, Some(by), line);
                    return;
                }
                if at == rungs {
                    let line = format!("{} IS DOWN TO BARE HANDS", name(state, by));
                    say(&mut fx, line, Sfx::Alarm);
                }
            }
            for (mut player, health, _, mut arsenal, mut input) in &mut players {
                if changed.contains(&player.id) && health.alive() {
                    let gear = player.gear_left;
                    equip(&field.rules, state, &field.content, &mut player, &mut arsenal);
                    player.gear_left = gear.min(player.gear_left);
                    input.weapon = arsenal.current;
                    fx.write(FxEvent::Cue { to: player.id, sfx: Sfx::Buy });
                    let gun = if state.custom.points(player.id) >= rungs { "BARE HANDS" } else { field.content.weapons.get(arsenal.current as usize).map_or("", |w| w.name) };
                    fx.write(FxEvent::tell(player.id, format!("NEXT: {gun}")));
                }
            }
        }
        Game::Titan => {
            let mut next = None;
            for f in &fallen {
                let by = f.by.filter(|by| *by != f.victim);
                if state.custom.titan == Some(f.victim) {
                    if let Some(by) = by {
                        state.custom.add(by, TITAN_KILL);
                    }
                    next = Some(by);
                } else if let Some(by) = by.filter(|by| state.custom.titan == Some(*by)) {
                    state.custom.add(by, 1);
                }
            }
            // The titan left the match altogether.
            if state.custom.titan.is_none_or(|id| person(id).is_none()) {
                next = next.or(Some(None));
            }
            if let Some(by) = next {
                let ids: Vec<u8> = who.iter().filter(|w| w.alive).map(|w| w.id).collect();
                if let Some(id) = by.filter(|id| ids.contains(id)).or_else(|| field.rng.0.pick(&ids).copied()) {
                    crown(&v, &field, state, &mut players, id, &mut fx);
                }
            }
        }
        Game::LastStanding => last_standing(&v, &fallen, &who, &mut field, state, &mut players, &mut fx, dt, now),
        Game::Race => {
            let gates: Vec<Mark> = state.custom.marks.clone();
            let goal = (v.value(Opt::Laps) as usize * gates.len()) as u16;
            for w in who.iter().filter(|w| w.alive && !gates.is_empty()) {
                let passed = state.custom.points(w.id) as usize;
                let gate = &gates[passed % gates.len()];
                let offset = w.at - gate.at;
                if offset.xz().length() > gate.size || !(-1.5..4.5).contains(&offset.y) {
                    continue;
                }
                state.custom.add(w.id, 1);
                fx.write(FxEvent::Cue { to: w.id, sfx: Sfx::Medal });
                let done = state.custom.points(w.id);
                if done >= goal {
                    let line = format!("{} WINS THE RACE", name(state, w.id));
                    finish(state, &mut fx, w.team, Some(w.id), line);
                    return;
                }
                if (done as usize).is_multiple_of(gates.len()) {
                    let left = (goal - done) as usize / gates.len();
                    fx.write(FxEvent::tell(w.id, if left == 1 { "LAST LAP".to_string() } else { format!("{left} LAPS TO GO") }));
                }
            }
        }
        Game::TeamBattle | Game::Domination | Game::Demolition => {}
    }

    // Points that belong to players: the limit and the clock are settled here.
    if v.tallied() && state.phase == Phase::Live {
        let limit = v.score_limit();
        let side = |state: &MatchState, id: u8| state.roster.iter().find(|r| r.id == id).map_or(2, |r| r.team);
        if limit > 0
            && let Some((id, _)) = state.custom.leader().filter(|(_, n)| *n as u32 >= limit)
        {
            let (team, line) = (side(state, id), format!("{} WINS", name(state, id)));
            finish(state, &mut fx, team, Some(id), line);
            return;
        }
        if field.rules.time_limit > 0.0 {
            state.time_left -= dt;
            if state.time_left <= 0.0 {
                state.time_left = 0.0;
                settle(state, &mut fx, "TIME - ");
            }
        }
    }
}

/// The match is over: whoever has the most points wins, unless two have.
fn settle(state: &mut MatchState, fx: &mut MessageWriter<FxEvent>, why: &str) {
    let best = state.custom.leader();
    let alone = best.is_some_and(|(_, n)| state.custom.tally.iter().filter(|(_, m)| *m == n).count() == 1);
    match best.filter(|_| alone) {
        Some((id, _)) => {
            let entry = state.roster.iter().find(|r| r.id == id);
            let (team, line) = (entry.map_or(2, |r| r.team), format!("{why}{} WINS", entry.map_or("SOMEONE", |r| r.name.as_str())));
            finish(state, fx, team, Some(id), line);
        }
        None => finish(state, fx, 2, None, format!("{why}IT'S A DRAW")),
    }
}

/// Is someone at `feet` on the hill?
pub fn on_hill(hill: &Mark, feet: Vec3) -> bool {
    feet.xz().distance(hill.at.xz()) < hill.size && (-1.2..3.2).contains(&(feet.y - hill.at.y))
}

/// Makes `id` the titan and whoever was it one of the crowd again.
fn crown(v: &Variant, field: &Field, state: &mut MatchState, players: &mut Fighters, id: u8, fx: &mut MessageWriter<FxEvent>) {
    state.custom.titan = Some(id);
    for (mut player, mut health, ..) in players {
        let titan = player.id == id;
        player.team = titan as u8;
        if titan {
            let max = super::health(&field.rules, state, id, 1, crate::player::max_health(&field.content, state, &player));
            *health = Health::full(max);
            player.protect = 3.0;
            say(fx, format!("{} IS THE TITAN", player.name), Sfx::Horn);
            fx.write(FxEvent::tell(id, format!("YOU ARE THE TITAN - {} HEALTH", v.label(Opt::TitanHealth))));
        }
    }
}

fn begin_round(v: &Variant, field: &mut Field, state: &mut MatchState, players: &mut Fighters, fx: &mut MessageWriter<FxEvent>, now: f32) {
    state.custom.resting = false;
    let round = state.custom.round;
    let mut ids: Vec<u8> = players.iter().map(|(p, ..)| p.id).collect();
    match v.game {
        Game::Infection => {
            state.custom.timer = v.round_time();
            let count = match v.value(Opt::FirstInfected) {
                n if n < 0.0 => (ids.len() as f32 / -n).ceil() as usize,
                n => n as usize,
            }
            .clamp(1, ids.len().saturating_sub(1).max(1));
            let mut first = Vec::new();
            while first.len() < count && !ids.is_empty() {
                first.push(ids.swap_remove(field.rng.0.below(ids.len())));
            }
            for (mut player, ..) in players.iter_mut() {
                player.team = first.contains(&player.id) as u8;
            }
            field.everyone_back(state, players, now);
            for id in first {
                fx.write(FxEvent::tell(id, "YOU ARE INFECTED - CATCH THEM ALL"));
            }
            say(fx, format!("ROUND {round} - THE INFECTED ARE COMING"), Sfx::Alarm);
        }
        _ => {
            let lives = v.value(Opt::Lives) as u8;
            state.custom.lives = ids.iter().map(|id| (*id, lives)).collect();
            state.time_left = v.time_limit();
            field.everyone_back(state, players, now);
            say(fx, format!("ROUND {round} - {lives} {} EACH", if lives == 1 { "LIFE" } else { "LIVES" }), Sfx::Horn);
        }
    }
}

/// Counts down the pause after a round, then starts the next. True while resting.
fn rest(v: &Variant, field: &mut Field, state: &mut MatchState, players: &mut Fighters, fx: &mut MessageWriter<FxEvent>, dt: f32, now: f32) -> bool {
    if !state.custom.resting {
        return false;
    }
    state.custom.timer -= dt;
    if state.custom.timer <= 0.0 {
        state.custom.round = state.custom.round.saturating_add(1);
        begin_round(v, field, state, players, fx, now);
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn infection(v: &Variant, fallen: &[Fallen], who: &[Who], field: &mut Field, state: &mut MatchState, players: &mut Fighters, fx: &mut MessageWriter<FxEvent>, dt: f32, now: f32) {
    if rest(v, field, state, players, fx, dt, now) {
        return;
    }
    let mut caught = Vec::new();
    for f in fallen {
        if let Some(by) = f.by.filter(|by| *by != f.victim) {
            state.custom.add(by, 1);
        }
        if who.iter().any(|w| w.id == f.victim && w.team == 0) {
            caught.push(f.victim);
        }
    }
    for (mut player, ..) in players.iter_mut().filter(|(p, ..)| caught.contains(&p.id)) {
        player.team = 1;
        fx.write(FxEvent::tell(player.id, "YOU ARE INFECTED - CATCH THE REST"));
    }
    let left: Vec<u8> = who.iter().filter(|w| w.team == 0 && !caught.contains(&w.id)).map(|w| w.id).collect();
    if !caught.is_empty() && left.len() == 1 && who.len() > 2 {
        say(fx, format!("{} IS THE LAST ONE LEFT", state.roster.iter().find(|r| r.id == left[0]).map_or("SOMEONE", |r| r.name.as_str())), Sfx::Alarm);
    }
    // Nobody infected any more (they left): pick again.
    if who.len() > 1 && left.len() == who.len() {
        begin_round(v, field, state, players, fx, now);
        return;
    }
    if v.round_time() > 0.0 {
        state.custom.timer -= dt;
    }
    let survived = v.round_time() > 0.0 && state.custom.timer <= 0.0;
    if !left.is_empty() && !survived {
        return;
    }
    if survived {
        for id in &left {
            state.custom.add(*id, SURVIVED);
        }
    }
    if state.custom.round as f32 >= v.value(Opt::Rounds) {
        settle(state, fx, if survived { "THE SURVIVORS HELD OUT - " } else { "NOBODY LEFT - " });
        return;
    }
    say(fx, if survived { "THE SURVIVORS HELD OUT" } else { "EVERYONE IS INFECTED" }, if survived { Sfx::Dawn } else { Sfx::Alarm });
    state.custom.resting = true;
    state.custom.timer = REST;
}

#[allow(clippy::too_many_arguments)]
fn last_standing(v: &Variant, fallen: &[Fallen], who: &[Who], field: &mut Field, state: &mut MatchState, players: &mut Fighters, fx: &mut MessageWriter<FxEvent>, dt: f32, now: f32) {
    if rest(v, field, state, players, fx, dt, now) {
        return;
    }
    for f in fallen {
        if let Some((_, lives)) = state.custom.lives.iter_mut().find(|(id, _)| *id == f.victim) {
            *lives = lives.saturating_sub(1);
            fx.write(FxEvent::tell(f.victim, match *lives {
                0 => "OUT UNTIL THE NEXT ROUND".to_string(),
                1 => "LAST LIFE".to_string(),
                n => format!("{n} LIVES LEFT"),
            }));
        }
    }
    let lives = |id: u8| state.custom.lives.iter().find(|(i, _)| *i == id).map_or(0, |(_, n)| *n);
    let mut up: Vec<u8> = who.iter().filter(|w| lives(w.id) > 0).map(|w| w.team).collect();
    up.sort_unstable();
    up.dedup();
    let mut sides: Vec<u8> = who.iter().map(|w| w.team).collect();
    sides.sort_unstable();
    sides.dedup();
    let mut out_of_time = false;
    if v.time_limit() > 0.0 {
        state.time_left -= dt;
        out_of_time = state.time_left <= 0.0;
    }
    // Alone on the map there is nobody to outlast.
    if (up.len() > 1 || sides.len() < 2) && !out_of_time {
        return;
    }
    let goal = v.value(Opt::Rounds) as u16;
    let line = match up[..] {
        [side] if v.solo() => {
            let id = who.iter().find(|w| w.team == side).map_or(0, |w| w.id);
            state.custom.add(id, 1);
            let name = state.roster.iter().find(|r| r.id == id).map_or("SOMEONE", |r| r.name.as_str()).to_string();
            if state.custom.points(id) >= goal {
                finish(state, fx, side, Some(id), format!("{name} WINS"));
                return;
            }
            format!("{name} TAKES THE ROUND")
        }
        [side] => {
            let team = (side as usize).min(1);
            state.custom.wins[team] += 1;
            state.scores[team] = state.custom.wins[team] as u32;
            if state.custom.wins[team] as u16 >= goal {
                finish(state, fx, side, None, format!("TEAM {} WINS", TEAM_NAMES[team]));
                return;
            }
            format!("TEAM {} TAKES THE ROUND", TEAM_NAMES[team])
        }
        _ => "NOBODY TAKES THE ROUND".to_string(),
    };
    say(fx, line, Sfx::Streak);
    state.custom.resting = true;
    state.custom.timer = REST;
}

/// Every frame of a match: spares that never run out, repairs owed, boosts running down, the
/// radar as the rules want it, and what kills by being touched.
pub fn tend(
    time: Res<Time>,
    rules: Res<Rules>,
    content: Res<Content>,
    map: Res<Map>,
    pads: Option<Res<super::pads::Pads>>,
    mut state: ResMut<MatchState>,
    mut players: Query<(&mut Player, &mut Health, &Transform, &mut Arsenal)>,
    mut fx: MessageWriter<FxEvent>,
) {
    if state.phase != Phase::Live || rules.forging {
        return;
    }
    let dt = sim_dt(&time);
    let state = &mut *state;
    for b in &mut state.custom.boosts {
        b.left -= dt;
    }
    state.custom.boosts.retain(|b| b.left > 0.0);
    let owed = std::mem::take(&mut state.custom.owed);
    let (mut ammo, mut gear) = (0.0, 1.0);
    if let Some(v) = &rules.custom {
        (ammo, gear) = (v.value(Opt::Ammo), v.value(Opt::Gear));
        match v.value(Opt::Radar) {
            r if r > 0.0 => state.sweep = state.sweep.map(|s| s.max(0.5)),
            r if r < 0.0 => state.emp = state.emp.map(|s| s.max(0.5)),
            _ => {}
        }
        if v.value(Opt::Streaks) == 0.0 {
            for (mut player, ..) in &mut players {
                if player.rewards != [0; crate::killstreak::STACK] {
                    player.rewards = [0; crate::killstreak::STACK];
                }
            }
        }
    }
    for (mut player, mut health, transform, mut arsenal) in &mut players {
        if !health.alive() {
            state.custom.boosts.retain(|b| b.player != player.id);
            continue;
        }
        let gain: f32 = owed.iter().filter(|(id, _)| *id == player.id).map(|(_, n)| n).sum();
        if gain > 0.0 {
            health.hp = (health.hp + gain).min(health.max);
        }
        let armed = super::may_shoot(&rules, state, player.id, player.team) || state.custom.carrying(player.id).is_some();
        if ammo > 0.0 && armed {
            for (weapon, def) in arsenal.weapons.iter_mut().zip(&content.weapons).filter(|(w, _)| w.owned) {
                let full = resolve(def, weapon, &content.attachments).mag;
                if ammo > 1.0 && weapon.ammo < full {
                    weapon.ammo = full;
                }
                if weapon.reserve < def.reserve.max(full) {
                    weapon.reserve = def.reserve.max(full);
                }
            }
        }
        if gear > 1.0 {
            let full = crate::player::gear_count(&content, &player);
            if player.gear_left < full {
                player.gear_left = full;
            }
        }
        let feet = transform.translation;
        let drowned = map.recipe.layout.drowns() && feet.y < map.water - 0.25;
        if drowned || pads.as_ref().is_some_and(|p| p.kills(feet)) {
            player.protect = 0.0;
            // More than any setting lets someone take; the rules of a hit do not apply.
            let law = std::mem::replace(&mut state.custom.law.damage, 1.0);
            crate::player::damage_player(&mut health, &mut player, 1.0e6, None, state, &mut fx);
            state.custom.law.damage = law;
            fx.write(FxEvent::notice(format!("{} {}", player.name, if drowned { "FELL IN" } else { "TOUCHED A KILL FIELD" })));
        }
    }
}

/// Gives a player a boost, or starts the one they have over.
pub fn give_boost(state: &mut MatchState, player: u8, kind: u8, seconds: f32) {
    match state.custom.boosts.iter_mut().find(|b| b.player == player && b.kind == kind) {
        Some(b) => b.left = b.left.max(seconds),
        None => state.custom.boosts.push(Boost { player, kind, left: seconds }),
    }
}

/// How hard a player's hits count, and whether a hit counts at all.
pub fn hit_scale(state: &MatchState, attacker: Option<u8>, victim: u8, head: bool, bullet: bool) -> f32 {
    let law = &state.custom.law;
    let Some(by) = attacker else { return 1.0 };
    if by == victim {
        return 1.0;
    }
    if law.heads_only && bullet && !head {
        return 0.0;
    }
    let titan = if state.custom.titan == Some(by) { law.titan_damage } else { 1.0 };
    let power = if state.custom.boosted(by, boost::POWER) { 2.0 } else { 1.0 };
    law.damage * titan * power
}

/// Something for a bot to do for the game it is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Errand {
    pub at: Vec3,
    /// Close enough: hold here and look round.
    pub near: f32,
    /// Go right there, whatever the squad does.
    pub straight: bool,
}

/// What the game asks of a bot right now; `None` leaves it to hunt as in any match.
pub fn errand(rules: &Rules, state: &MatchState, me: &Player, feet: Vec3, enemies: &[Vec3]) -> Option<Errand> {
    let v = rules.custom.as_ref()?;
    if state.phase != Phase::Live {
        return None;
    }
    let custom = &state.custom;
    let to = |at: Vec3, near: f32, straight: bool| Some(Errand { at, near, straight });
    match v.game {
        Game::Flag => {
            let ours = custom.marks.iter().find(|m| m.kind == mark::FLAG && m.team == me.team)?;
            let theirs = custom.marks.iter().find(|m| m.kind == mark::FLAG && m.team != me.team)?;
            if theirs.holder == Some(me.id) {
                return to(ours.home, 0.4, true);
            }
            // One in four stays by the stand; the rest go and get theirs, or ours back.
            if ours.state != mark::HOME && (me.id.is_multiple_of(2) || ours.at.distance(feet) < 18.0) {
                return to(ours.at, 0.4, true);
            }
            if me.id % 4 == 3 && ours.state == mark::HOME {
                return to(ours.at, 7.0, false);
            }
            to(theirs.at, if theirs.state == mark::CARRIED { 5.0 } else { 0.4 }, theirs.state != mark::CARRIED)
        }
        Game::Hill => custom.marks.first().and_then(|m| to(m.at, (m.size * 0.55).max(1.0), true)),
        Game::Core => {
            if custom.carrying(me.id).is_some() {
                return None;
            }
            let core = custom.marks.iter().min_by(|a, b| a.at.distance(feet).total_cmp(&b.at.distance(feet)))?;
            let friend = core.state == mark::CARRIED && core.team == me.team;
            to(core.at, if friend { 6.0 } else { 0.4 }, !friend)
        }
        Game::Infection if me.team == 1 => nearest(feet, enemies).and_then(|at| to(at, 0.5, true)),
        Game::Race => {
            let gates: Vec<&Mark> = custom.marks.iter().filter(|m| m.kind == mark::GATE).collect();
            let gate = gates.get(custom.points(me.id) as usize % gates.len().max(1))?;
            to(gate.at, 0.4, true)
        }
        _ if v.weapons() == Weapons::Hands => nearest(feet, enemies).and_then(|at| to(at, 0.5, true)),
        _ => None,
    }
}

fn nearest(from: Vec3, all: &[Vec3]) -> Option<Vec3> {
    all.iter().copied().min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
}
