//! The versus lobby and the scoreboard.
//!
//! The lobby is where every game choice is made (the main menu only hosts, joins
//! and names you). The lobby code sits at the top right, big, a click to copy; under it
//! both teams side by side as roster cards. The list on the left starts with the MODE and
//! everything under it follows from it: the map type (a RANDOM TOWN by size and theme,
//! with NEW MAP to roll another, or a SET MAP by name; co-op modes play their own set
//! maps), the team size and a MATCH SETTINGS page with only the settings that mode uses.
//! Then your own rows: start (host) / ready (guests), class, team, name, leave. Guests see
//! the host's values read-only. A co-op pick (horde) starts its own match from here and
//! everyone comes back here afterwards, as after every match. Everything is a `LobbyAction` command,
//! so it works the same for the host, for guests and offline. Holding Tab
//! (Back on a pad) during a match shows the scoreboard.

use crate::{
    ClientSet,
    input::Controls,
    ui::{self, Act, ActEvent, FocusRequest, Order, Screen, UiDirty},
};
use bevy::{ecs::hierarchy::ChildSpawnerCommands, prelude::*};
use oz_sim::prelude::*;

/// What to tell friends: the LAN address, and the internet address if the router opened the port.
pub fn hosting_info(host: &oz_sim::net::HostLink) -> String {
    let code = host.join_code().map_or(String::new(), |code| format!("JOIN CODE  {}      ", oz_net::rendezvous::pretty_code(&code)));
    format!("{code}{}", host_address(host))
}

/// The host's addresses (the lobby shows its code on its own, big).
pub fn host_address(host: &oz_sim::net::HostLink) -> String {
    use oz_net::lan::{PortStatus, local_ip};
    let lan = local_ip().map_or("NO NETWORK".to_string(), |ip| format!("{ip}:{}", host.port));
    let internet = match (host.router_status(), host.public_addr()) {
        (Some(PortStatus::Open(ip)), _) => format!("DIRECT  {ip}:{}", host.port),
        (_, Some(public)) => format!("DIRECT  {public}"),
        (Some(PortStatus::Trying), None) => "FINDING INTERNET ADDRESS...".to_string(),
        (Some(_), None) => "NO INTERNET ADDRESS YET".to_string(),
        (None, None) => "LOCAL ONLY".to_string(),
    };
    format!("LAN  {lan}    {internet}")
}

pub const TEAM_NAMES: [&str; 2] = ["TEAL", "CORAL"];
pub const TEAM_COLORS: [Color; 2] = [Color::srgb(0.25, 0.8, 0.82), Color::srgb(0.95, 0.52, 0.42)];

#[derive(Component)]
struct Scoreboard;

/// Which page of the lobby is open: 0 the main list, 1 the match settings.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct LobbyPage(pub u8);

/// The last click on the lobby code: whether it reached the clipboard, and when.
#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub struct Copied(pub Option<(bool, f32)>);

/// How long "COPIED" shows after a click on the lobby code.
const COPIED_FOR: f32 = 2.5;

/// The code friends join this lobby with: the host's own, or the one a guest joined with.
pub fn lobby_code(link: &NetLink) -> Option<String> {
    match link {
        NetLink::Host(host) => host.join_code(),
        NetLink::Client(client) => client.code.clone(),
        NetLink::None => None,
    }
}

/// The host's join code as the lobby shows it: spaced out for reading aloud.
pub fn spaced_code(code: &str) -> String {
    let pretty = oz_net::rendezvous::pretty_code(code);
    let spaced: Vec<String> = pretty.split('-').map(|half| half.chars().map(String::from).collect::<Vec<_>>().join(" ")).collect();
    spaced.join("  -  ")
}

pub struct LobbyPlugin;

impl Plugin for LobbyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LobbyPage>()
            .init_resource::<Copied>()
            .add_systems(Update, remember_lobby.run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, lobby_actions.in_set(ClientSet::Input).after(ui::UiInteract).before(crate::input::DrivePlayer).before(crate::menu::MenuActions).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, (refresh_lobby.before(crate::menu::BuildScreens), scoreboard).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

#[allow(clippy::too_many_arguments)]
fn lobby_actions(
    mut events: MessageReader<ActEvent>,
    screen: Res<Screen>,
    role: Res<NetRole>,
    players: Query<&Player, With<LocalPlayer>>,
    observer: Option<Res<LocalObserver>>,
    mut orders: MessageWriter<CommandEvent>,
    mut page: ResMut<LobbyPage>,
    mut request: ResMut<FocusRequest>,
    mut dirty: ResMut<UiDirty>,
    (link, time, mut copied): (Res<NetLink>, Res<Time<Real>>, ResMut<Copied>),
) {
    // The pause menu and the results carry BACK TO LOBBY in a co-op match.
    if !matches!(*screen, Screen::Lobby | Screen::GameOver | Screen::Pause | Screen::Site) {
        return;
    }
    let Some(player) = players.single().ok().map(|player| player.id).or_else(|| observer.as_ref().map(|watch| watch.0.id)) else { return };
    for ActEvent(act) in events.read() {
        match act {
            Act::Lobby(action) => {
                orders.write(CommandEvent { player, command: PlayerCommand::Lobby(*action) });
            }
            Act::LobbyPage(to) if *screen == Screen::Lobby => {
                // Into the settings: the cursor lands on the first one. Back out: on the entry.
                request.0 = Some(match to {
                    1 if *role != NetRole::Client => Act::Lobby(LobbyAction::TeamSize(1)),
                    1 => Act::LobbyPage(0),
                    _ => Act::LobbyPage(1),
                });
                page.0 = *to;
                dirty.0 = true;
            }
            Act::CopyCode => {
                if let Some(code) = lobby_code(&link) {
                    copied.0 =Some((crate::clipboard::copy(&oz_net::rendezvous::pretty_code(&code)), time.elapsed_secs()));
                    dirty.0 = true;
                }
            }
            Act::Back if *screen == Screen::Lobby && page.0 != 0 => {
                request.0 = Some(Act::LobbyPage(1));
                page.0 = 0;
                dirty.0 = true;
            }
            _ => {}
        }
    }
}

/// The host's lobby choices (mode, map) are kept for the next PLAY SOLO or HOST GAME.
fn remember_lobby(rules: Res<Rules>, role: Res<NetRole>, mut settings: ResMut<crate::settings::Settings>) {
    if !rules.is_changed() || *role == NetRole::Client || !rules.pvp || rules.forging {
        return;
    }
    // (A forged map is no map of the lobby's own list.)
    let map = if rules.forge.is_some() { settings.lobby_map } else { oz_sim::versus::map_choice(&rules) };
    if settings.lobby_mode != rules.mode || settings.lobby_map != map {
        settings.lobby_mode = rules.mode;
        settings.lobby_map = map;
        settings.save();
    }
}

/// Rebuild the lobby whenever anything on it changes.
#[allow(clippy::type_complexity)]
fn refresh_lobby(
    screen: Res<Screen>,
    state: Res<MatchState>,
    rules: Res<Rules>,
    link: Res<NetLink>,
    mut dirty: ResMut<UiDirty>,
    mut page: ResMut<LobbyPage>,
    (mut copied, time): (ResMut<Copied>, Res<Time<Real>>),
    (focused, mut request): (Res<ui::Focused>, ResMut<FocusRequest>),
    observer: Option<Res<LocalObserver>>,
    (observers, notices): (Res<oz_sim::net::ObserverList>, Res<crate::hud::Notices>),
    mut last: Local<Option<(Vec<RosterEntry>, Vec<String>, u8, i32, Phase, String, (oz_sim::versus::Hours, oz_sim::versus::Skies), (Rules, u8, u8, bool), Option<String>)>>,
) {
    if *screen != Screen::Lobby {
        *last = None;
        if !screen.is_settings() && *screen != Screen::Name && page.0 != 0 {
            page.0 = 0;
        }
        return;
    }
    if copied.0.is_some_and(|(_, at)| time.elapsed_secs() - at > COPIED_FOR) {
        copied.0 = None;
        dirty.0 = true;
    }
    if observer.as_ref().is_some_and(|observer| observer.is_changed()) {
        dirty.0 = true;
        if request.0.is_none() {
            request.0 = focused.0.clone();
        }
    }
    let router = match &*link {
        NetLink::Host(host) => format!("{:?}", host.router_status()),
        _ => String::new(),
    };
    // Ping changes constantly; leave it out so the lobby does not rebuild every frame.
    let roster: Vec<RosterEntry> = state.roster.iter().map(|r| RosterEntry { ping: 0, weapon: 0, parts: Default::default(), weapon_appearance: 0, weapon_mods: Default::default(), ..r.clone() }).collect();
    let picking = (state.selected_rules(&rules).clone(), state.next_mode, state.next_map, state.change_in > 0.0);
    let signature = (roster, observers.0.clone(), state.team_size, state.countdown.ceil() as i32, state.phase, router, (state.time_mode, state.weather_mode), picking, notices.latest().map(String::from));
    if last.as_ref() != Some(&signature) {
        if last.is_some() {
            dirty.0 = true;
            if request.0.is_none() {
                request.0 = focused.0.clone();
            }
        }
        *last = Some(signature);
    }
}

/// The colour of a side: the two teams', or a player's own where everyone is alone.
pub fn side_color(team: u8) -> Color {
    match TEAM_COLORS.get(team as usize) {
        Some(color) => *color,
        None => {
            let [r, g, b] = oz_core::lighting::light_colour(crate::avatar::team_light(team));
            Color::srgb(r, g, b)
        }
    }
}

/// What the click on the code did.
pub fn copy_hint(copied: &Copied) -> (&'static str, Color) {
    match copied.0 {
        Some((true, _)) => ("COPIED - PASTE IT INTO JOIN", ui::GOOD),
        Some((false, _)) => ("COULD NOT COPY - READ IT OUT", ui::WARN),
        None => ("CLICK TO COPY", ui::DIM),
    }
}

fn card(parent: &mut ChildSpawnerCommands, entry: &RosterEntry, me: u8, show_score: bool, slim: bool) {
    let team = side_color(entry.team);
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(if slim { 3.0 } else { 7.0 })),
                column_gap: Val::Px(10.0),
                align_items: AlignItems::Center,
                border: UiRect::left(Val::Px(5.0)),
                ..default()
            },
            BackgroundColor(if entry.id == me { Color::srgba(0.2, 0.26, 0.22, 0.95) } else { Color::srgba(0.06, 0.1, 0.13, 0.92) }),
            BorderColor::all(team),
        ))
        .with_children(|row| {
            // A tiny TV-head badge in team colours.
            row.spawn((Node { width: Val::Px(18.0), height: Val::Px(14.0), padding: UiRect::all(Val::Px(3.0)), ..default() }, BackgroundColor(team))).with_children(|tv| {
                tv.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::srgb(0.05, 0.14, 0.19))));
            });
            row.spawn((Text::new(entry.name.clone()), TextFont { font_size: FontSize::Px(16.0), ..default() }, TextColor(ui::TEXT), Node { flex_grow: 1.0, ..default() }));
            let mut tag = |text: &str, color: Color| {
                row.spawn((Text::new(text), TextFont { font_size: FontSize::Px(12.0), ..default() }, TextColor(color)));
            };
            if entry.id == me {
                tag("YOU", ui::ACCENT);
            }
            if entry.id == 0 {
                tag("HOST", ui::TEXT);
            }
            if show_score {
                if !entry.bot && entry.id != 0 {
                    tag(&format!("{}MS", entry.ping), if entry.ping > 150 { ui::WARN } else { ui::DIM });
                }
                tag(&format!("{} / {}", entry.kills, entry.deaths), ui::TEXT);
            } else if entry.bot {
                tag("BOT", ui::DIM);
            } else if entry.id != 0 || entry.loading {
                if entry.loading {
                    tag("LOADING IN", ui::WARN);
                } else {
                    tag(if entry.ready { "READY" } else { "..." }, if entry.ready { ui::GOOD } else { ui::DIM });
                }
            }
        });
}

fn team_title(rules: &Rules, team: u8, attackers: u8) -> &'static str {
    if rules.horde || rules.hunt { "SQUAD" }
    else if rules.custom.as_ref().is_some_and(|v| v.tallied()) { "PLAYERS" }
    else if rules.bomb { if team == attackers { "ATTACKERS" } else { "DEFENDERS" } }
    else { TEAM_NAMES[usize::from(team.min(1))] }
}

fn roster_column(parent: &mut ChildSpawnerCommands, team: u8, title: &str, state: &MatchState, me: u8, show_score: bool, left: bool) {
    roster_panel(parent, team, title, state, me, show_score, Some(left), 300.0);
}

/// One team's list. `side` places it at the top left or right of the screen; `None` lets
/// the parent stack it.
fn roster_panel(parent: &mut ChildSpawnerCommands, team: u8, title: &str, state: &MatchState, me: u8, show_score: bool, side: Option<bool>, width: f32) {
    let mut node = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(110.0),
        width: Val::Px(300.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(5.0),
        padding: UiRect::all(Val::Px(10.0)),
        ..default()
    };
    match side {
        Some(true) => node.left = Val::Px(24.0),
        Some(false) => node.right = Val::Px(24.0),
        None => {
            node.position_type = PositionType::Relative;
            node.top = Val::Auto;
            node.width = Val::Px(width);
        }
    }
    // An army's list has to fit the screen as well as a squad's.
    let slim = (0..2).any(|side| state.roster.iter().filter(|r| r.team == side).count() > 10);
    if slim {
        node.row_gap = Val::Px(2.0);
    }
    parent.spawn((node, BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.8)))).with_children(|column| {
        column.spawn(ui::row(10.0)).with_children(|head| {
            head.spawn((Node { width: Val::Px(14.0), height: Val::Px(14.0), ..default() }, BackgroundColor(side_color(team))));
            ui::label(head, title, 20.0, side_color(team));
            if show_score {
                ui::label(head, state.scores[team as usize].to_string(), 20.0, ui::TEXT);
            }
        });
        let mut entries: Vec<&RosterEntry> = state.roster.iter().filter(|r| r.team == team || title == "SQUAD" && !r.bot || title == "PLAYERS").collect();
        if show_score {
            entries.sort_by_key(|r| std::cmp::Reverse(r.kills));
        }
        // Of a whole army only the first go on: people before bots until the match, the best in it.
        // Whoever looks always finds themselves. (In the lobby what the game is about has to fit
        // under the list, over the row of buttons.)
        const ROOM: usize = 18;
        const ROOM_IN_LOBBY: usize = 14;
        let room = if show_score { ROOM } else { ROOM_IN_LOBBY };
        if !show_score && entries.len() > room {
            entries.sort_by_key(|r| r.bot);
        }
        let more = entries.len().saturating_sub(room);
        if more > 0 && let Some(own) = entries.iter().position(|r| r.id == me).filter(|at| *at >= room) {
            entries.swap(room - 1, own);
        }
        for entry in entries.into_iter().take(room) {
            card(column, entry, me, show_score, slim);
        }
        if more > 0 {
            ui::label(column, format!("AND {more} MORE"), 14.0, ui::DIM);
        }
    });
}

/// Where the match is played, as the lobby names it.
fn place(rules: &Rules) -> String {
    use oz_core::worldgen::{Layout, Theme};
    if let Some(map) = &rules.forge {
        return map.name.clone();
    }
    if rules.extract {
        return rules.recipe.layout.title().to_string();
    }
    match rules.recipe.layout {
        Layout::Town => format!("{} {}", rules.recipe.biome.look().title, Theme::from_seed(rules.recipe.seed).title()),
        Layout::SmallTown | Layout::MediumTown => format!("{} {}", rules.recipe.biome.look().title, rules.recipe.layout.title()),
        layout if layout.is_war() => layout.title().to_string(),
        Layout::Archipelago => rules.recipe.biome.look().title.to_string(),
        layout => format!("{} {}", layout.title(), rules.recipe.biome.look().title),
    }
}

fn minutes(seconds: f32) -> String {
    if seconds <= 0.0 { "NONE".to_string() } else { format!("{} MIN", (seconds / 60.0).round()) }
}

/// One row of the lobby's list: a button, or for a guest a value they can only read.
struct List<'a> {
    order: &'a mut Order,
    at: i32,
    host: bool,
}

const WIDTH: f32 = 460.0;

impl List<'_> {
    /// A row of the list: a slim grid button, so the whole lobby fits a 720-line screen.
    fn button(&mut self, list: &mut ChildSpawnerCommands, text: String, act: Act, left: Option<Act>, width: f32, col: i32) {
        ui::slim_at(list, self.order, text, act, left, false, Val::Px(width), Some(IVec2::new(col, self.at)));
    }

    fn item(&mut self, list: &mut ChildSpawnerCommands, text: String, act: Act) {
        self.button(list, text, act, None, WIDTH, 0);
        self.at += 1;
    }

    /// What the lobby is for: start, or ready up.
    fn primary(&mut self, list: &mut ChildSpawnerCommands, text: String, act: Act) {
        ui::primary(list, self.order, text, act, Val::Px(WIDTH), IVec2::new(0, self.at));
        self.at += 1;
    }

    /// A setting only the host changes: A to edit, left / right to step it.
    fn value(&mut self, list: &mut ChildSpawnerCommands, name: &str, shown: String, step: fn(i8) -> LobbyAction) {
        if self.host {
            self.button(list, format!("{name:<13}<  {shown}  >"), Act::Lobby(step(1)), Some(Act::Lobby(step(-1))), WIDTH, 0);
            self.at += 1;
        } else {
            fixed(list, name, shown);
        }
    }

    /// A host's setting with a button beside it on the same row (the town size and NEW MAP).
    fn value_and(&mut self, list: &mut ChildSpawnerCommands, name: &str, shown: String, step: fn(i8) -> LobbyAction, side: &str, act: Act) {
        if !self.host {
            return self.value(list, name, shown, step);
        }
        const SIDE: f32 = 132.0;
        list.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|row| {
            self.button(row, format!("{name:<13}<  {shown}  >"), Act::Lobby(step(1)), Some(Act::Lobby(step(-1))), WIDTH - SIDE - 6.0, 0);
            self.button(row, side.to_string(), act, None, SIDE, 1);
        });
        self.at += 1;
    }

    /// MATCH SETTINGS, and beside it the way to the custom games where they are not on yet.
    fn settings(&mut self, list: &mut ChildSpawnerCommands, own_games: bool) {
        let text = if self.host { "MATCH SETTINGS" } else { "VIEW MATCH SETTINGS" }.to_string();
        if own_games {
            self.pair(list, text, Act::LobbyPage(1), "CUSTOM GAME", Act::Go(Screen::Games));
        } else {
            self.item(list, text, Act::LobbyPage(1));
        }
    }

    /// Two buttons on one row, the second a small one.
    fn pair(&mut self, list: &mut ChildSpawnerCommands, text: String, act: Act, side: &str, other: Act) {
        const SIDE: f32 = 132.0;
        list.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|row| {
            self.button(row, text, act, None, WIDTH - SIDE - 6.0, 0);
            self.button(row, side.to_string(), other, None, SIDE, 1);
        });
        self.at += 1;
    }
}

/// A value nobody can change from here (or only the host can): shown, not focusable.
fn fixed(list: &mut ChildSpawnerCommands, name: &str, shown: String) {
    list.spawn((Node { width: Val::Px(WIDTH), padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor::all(Color::srgba(0.3, 0.4, 0.42, 0.35))))
        .with_children(|row| ui::label(row, format!("{name:<13}{shown}"), 16.0, ui::DIM));
}

/// A small heading between the lobby's groups of rows.
fn heading(list: &mut ChildSpawnerCommands, text: &str) {
    list.spawn(Node { margin: UiRect::top(Val::Px(4.0)), ..default() }).with_children(|row| ui::label(row, text, 12.0, ui::ACCENT));
}

#[allow(clippy::too_many_arguments)]
pub fn build_lobby(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    controls: Res<Controls>,
    role: Res<NetRole>,
    link: Res<NetLink>,
    rules: Option<Res<Rules>>,
    state: Option<Res<MatchState>>,
    modes: Res<Modes>,
    players: Query<&Player, With<LocalPlayer>>,
    (observer, observers): (Option<Res<LocalObserver>>, Res<oz_sim::net::ObserverList>),
    (page, sharing, notices): (Res<LobbyPage>, Res<crate::share_ui::Sharing>, Res<crate::hud::Notices>),
    copied: Res<Copied>,
) {
    let (Screen::Lobby, true, Some(rules), Some(state)) = (&*screen, dirty.0, rules, state) else {
        return;
    };
    let watching = observer.is_some();
    let Some(me) = players.single().ok().map(|player| player.id)
        .or_else(|| observer.as_ref().map(|observer| observer.0.id)) else { return };
    use oz_sim::versus::{choice_size, coop_map_title, coop_mode, is_random_map, map_choice, map_title, random_maps_of_size, skill_name, theme_title};
    let host = *role != NetRole::Client;
    let rules = state.selected_rules(&rules);
    let mode_name = |index: u8| modes.0.get(index as usize).map_or("VERSUS", |m| m.name);
    // A co-op pick (horde) waits here until the host starts it.
    let coop = coop_mode(&modes, state.next_mode);
    // The host's pick shows at once; the lobby reloads on it a moment later.
    let switching = coop.is_none() && (state.next_mode != rules.mode || state.next_map != map_choice(rules) || state.reroll);
    let next_map_name = coop.map_or_else(|| map_title(state.next_map), |def| coop_map_title(def, state.next_map));
    let mut order = Order::default();
    let n = rules.team_size;
    let time = state.time_mode.name();
    let weather = state.weather_mode.name();
    let score = if rules.score_limit == 0 { "NONE".to_string() } else { rules.score_limit.to_string() };
    let bots = if rules.no_bots { "OFF - HUMANS ONLY" } else { "FILL EMPTY SLOTS" };
    let skill = skill_name(rules.difficulty);

    ui::root(&mut commands, 0.0).with_children(|root| {
        // Top left: what the match is.
        root.spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(18.0),
            left: Val::Px(24.0),
            width: Val::Px(560.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Start,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|top| {
            if let Some(def) = coop {
                ui::label(top, def.name, 36.0, ui::TEXT);
                ui::label(top, format!("CO-OP   |   {next_map_name}   |   SQUAD OF {n}   |   THREAT {skill}"), 15.0, ui::ACCENT);
                return;
            }
            ui::label(top, mode_name(state.next_mode), 36.0, ui::TEXT);
            if let Some(variant) = &rules.custom {
                let who = if variant.tallied() { format!("UP TO {} PLAYERS", n * 2) } else { format!("{n} V {n}") };
                ui::label(top, format!("{}   |   {}   |   {who}", variant.name, place(rules)), 15.0, ui::ACCENT);
                return;
            }
            let limits = match (rules.score_limit, rules.time_limit > 0.0) {
                _ if rules.horde => format!("CO-OP   |   SQUAD OF {n}"),
                _ if rules.extract => format!("SQUAD OF {n}   |   ENDLESS ROUNDS   |   3 PICKUPS"),
                _ if rules.hunt => format!("SQUAD OF {n}   |   {} HOSTILES   |   {} LIVES", oz_sim::versus::hunt_hostiles(rules, n), oz_sim::versus::HUNT_LIVES),
                _ if rules.bomb => format!("{n} V {n}   |   FIRST TO {} ROUNDS", rules.score_limit),
                _ if rules.domination => format!("{n} V {n}   |   FIRST TO {} POINTS", rules.score_limit),
                (0, false) => format!("{n} V {n}   |   NO LIMIT"),
                (0, true) => format!("{n} V {n}   |   {}", minutes(rules.time_limit)),
                (limit, false) => format!("{n} V {n}   |   FIRST TO {limit}"),
                (limit, true) => format!("{n} V {n}   |   FIRST TO {limit} IN {}", minutes(rules.time_limit)),
            };
            let timed = if rules.hunt && rules.time_limit > 0.0 { format!("   |   {}", minutes(rules.time_limit)) } else { String::new() };
            ui::label(top, format!("{}   |   {limits}{timed}", place(rules)), 15.0, ui::ACCENT);
        });
        root.spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(100.0),
            left: Val::Px(24.0),
            width: Val::Px(WIDTH),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Start,
            row_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|bottom| {
            let status = if switching {
                format!("LOADING {}  -  {}...", mode_name(state.next_mode), map_title(state.next_map))
            } else if state.countdown > 0.0 {
                format!("{} STARTS IN {}", if coop.is_some() { mode_name(state.next_mode) } else { "MATCH" }, state.countdown.ceil() as u32)
            } else if coop.is_some() {
                if host { "CO-OP: START TAKES EVERYONE IN. THE LOBBY WAITS FOR YOU.".to_string() } else { "CO-OP: WAITING FOR THE HOST TO START".to_string() }
            } else if page.0 == 1 {
                if host { "MATCH SETTINGS".to_string() } else { "MATCH SETTINGS  (THE HOST CHANGES THESE)".to_string() }
            } else if rules.extract && host {
                "FIND LOOT, GET TO A PICKUP TOGETHER, SHOP, GO AGAIN. STAY QUIET: THE ALERT CLIMBS.".to_string()
            } else if rules.hunt && host {
                "CLEAR THE TOWN. HOSTILES HOLD IT AND LISTEN FOR YOU: STAY QUIET, USE SUPPRESSORS.".to_string()
            } else if host {
                "START WHEN YOU ARE READY.".to_string()
            } else {
                "WAITING FOR THE HOST TO START".to_string()
            };
            // Who joined, picked or sent something takes the line for a moment.
            match notices.latest().filter(|_| !switching && state.countdown <= 0.0) {
                Some(news) => ui::label(bottom, news.to_string(), 18.0, ui::GOOD),
                None => ui::label(bottom, status, 18.0, if switching || state.countdown > 0.0 { ui::GOOD } else { ui::TEXT }),
            };
            // One list, the mode first: everything under it is what that mode plays on and
            // uses. Then what you do (start / ready, class, team, name). The match settings
            // are a page of their own. A on a setting starts editing it (left / right).
            bottom.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(5.0), ..default() }).with_children(|list| {
                let mut rows = List { order: &mut order, at: 0, host };
                // Anyone's own game, from whatever mode is on.
                let own_games = rules.custom.is_none() && crate::custom_ui::modes_at(&modes, false).is_some();
                if page.0 == 1 {
                    // Only the settings this mode uses.
                    let custom = rules.custom.as_ref();
                    let one_side = custom.is_some_and(|v| v.tallied());
                    let size = if one_side { format!("UP TO {}", n * 2) } else if rules.hunt { format!("{n}") } else { format!("{n} V {n}") };
                    rows.value(list, if one_side { "PLAYERS" } else if rules.hunt { "SQUAD" } else { "TEAMS" }, size, LobbyAction::TeamSize);
                    // (A custom game has its limits among its own rules.)
                    if !rules.hunt && custom.is_none() {
                        rows.value(list, if rules.bomb { "ROUNDS TO WIN" } else { "SCORE LIMIT" }, score, LobbyAction::ScoreLimit);
                    }
                    if custom.is_none() {
                        rows.value(list, "TIME LIMIT", minutes(rules.time_limit), LobbyAction::TimeLimit);
                    }
                    rows.value(list, if rules.hunt { "SQUAD BOTS" } else { "BOTS" }, bots.to_string(), |_| LobbyAction::Bots);
                    rows.value(list, "BOT SKILL", skill.to_string(), LobbyAction::BotSkill);
                    if !rules.bomb && custom.is_none() {
                        rows.value(list, "RESPAWN", format!("{} S", rules.respawn_seconds), LobbyAction::Respawn);
                    }
                    if crate::custom_ui::modes_at(&modes, false).is_some() && !matches!(&*link, NetLink::None) {
                        rows.value(list, "WHO PICKS", if rules.host_picks { "ONLY THE HOST" } else { "ANYONE, THEIR OWN GAMES TOO" }.to_string(), |_| LobbyAction::HostPicks);
                    }
                    rows.value(list, "TIME OF DAY", time.to_string(), LobbyAction::TimeOfDay);
                    rows.value(list, "WEATHER", weather.to_string(), LobbyAction::Weather);
                    if custom.is_some() {
                        rows.item(list, if host { "RULES OF THE GAME" } else { "VIEW THE RULES" }.to_string(), Act::Go(Screen::RuleBook));
                    } else if oz_sim::revival::supported(rules) {
                        rows.value(list, "TEAM REVIVES", if rules.team_revives { "ON" } else { "OFF" }.to_string(), |_| LobbyAction::TeamRevives);
                    }
                    rows.item(list, "PLAYER SETTINGS".to_string(), Act::Go(Screen::Settings));
                    return;
                }
                let n = rules.team_size;
                let ready = state.roster.iter().any(|r| r.id == me && r.ready);
                // Only the host starts, and not while a guest is still loading in.
                let loading = state.roster.iter().filter(|r| r.loading).count();
                let first = if host {
                    let start = if coop.is_some() { "START" } else { "START MATCH" };
                    (if loading > 0 { format!("{start}  (WAITING FOR {loading} TO LOAD)") } else { start.to_string() }, LobbyAction::Start)
                } else {
                    ((if ready { "NOT READY" } else { "READY UP" }).to_string(), LobbyAction::ToggleReady)
                };
                if host && watching && rules.no_bots && state.roster.iter().all(|entry| entry.bot) {
                    ui::label(list, "ENABLE BOTS OR INVITE A PLAYER", 16.0, ui::WARN);
                } else if host || !watching {
                    rows.primary(list, first.0, Act::Lobby(first.1));
                }
                heading(list, "GAME");
                rows.value(list, "MODE", mode_name(state.next_mode).to_string(), LobbyAction::Mode);
                if let Some(def) = coop {
                    // Co-op modes play on their own set maps.
                    fixed(list, "MAP TYPE", if (def.rules)(0).horde { "SET MAP  (HORDE MAPS)".to_string() } else { "SET MAP".to_string() });
                    rows.value(list, "MAP", next_map_name.to_string(), LobbyAction::Map);
                    rows.value(list, "SQUAD", format!("{n}"), LobbyAction::TeamSize);
                    rows.value(list, "THREAT", skill.to_string(), LobbyAction::BotSkill);
                } else if rules.extract {
                    // Where the run begins; after that every contract has a place of its own.
                    rows.value(list, "FIRST MAP", next_map_name.to_string(), LobbyAction::Map);
                    rows.value(list, "SQUAD", format!("{n}"), LobbyAction::TeamSize);
                    rows.settings(list, own_games);
                } else if rules.battle || oz_sim::versus::is_battle_map(state.next_map) {
                    let size = match oz_sim::versus::choice_layout(state.next_map) {
                        layout if layout.is_great() => "4 KM",
                        oz_core::worldgen::Layout::BrokenCoast => "1.5 KM",
                        _ => "600 M",
                    };
                    rows.value(list, "MAP", format!("{next_map_name}  -  {size}"), LobbyAction::Map);
                    rows.value(list, "TEAMS", format!("{n} V {n}"), LobbyAction::TeamSize);
                    rows.settings(list, own_games);
                } else {
                    let random = is_random_map(state.next_map);
                    if let Some(variant) = &rules.custom {
                        rows.pair(list, format!("{:<13}{}", "GAME", variant.name), Act::Go(Screen::Games), "RULES", Act::Go(Screen::RuleBook));
                    }
                    let maps = Act::Go(Screen::Maps(ui::MapsFor::Play));
                    let kind = if random { "RANDOM TOWN" } else { "SET MAP" }.to_string();
                    if let Some(map) = &rules.forge {
                        rows.item(list, format!("{:<13}{}", "FORGED MAP", map.name), maps);
                    } else if rules.custom.is_some() && !host {
                        rows.item(list, format!("{:<13}{kind}  (PLAY A FORGED MAP)", "MAP TYPE"), maps);
                    } else if rules.custom.is_some() {
                        rows.value_and(list, "MAP TYPE", kind, |_| LobbyAction::MapKind, "FORGED", maps);
                    } else {
                        rows.value(list, "MAP TYPE", kind, |_| LobbyAction::MapKind);
                    }
                    if rules.forge.is_some() {
                        // (Everything about it was chosen with it.)
                    } else if random {
                        // A random town: its size, a fresh roll, and for the large town a theme.
                        let size = choice_size(state.next_map);
                        rows.value_and(list, "TOWN SIZE", size.title().to_string(), LobbyAction::MapSize, "NEW MAP", Act::Lobby(LobbyAction::NewMap));
                        if random_maps_of_size(size).len() > 1 {
                            rows.value(list, "THEME", theme_title(state.next_map).to_string(), LobbyAction::Map);
                        }
                    } else {
                        let size = choice_size(state.next_map);
                        if oz_sim::versus::choice_layout(state.next_map).transport_size(size).is_some() {
                            rows.value(list, "MAP", next_map_name.to_string(), LobbyAction::Map);
                            rows.value(list, "MAP SIZE", size.title().to_string(), LobbyAction::MapSize);
                        } else {
                            rows.value(list, "MAP", format!("{}  -  {}", next_map_name, size.title()), LobbyAction::Map);
                        }
                    }
                    let one_side = rules.custom.as_ref().is_some_and(|v| v.tallied());
                    let size = if one_side { format!("UP TO {}", n * 2) } else if rules.hunt { format!("{n}") } else { format!("{n} V {n}") };
                    rows.value(list, if one_side { "PLAYERS" } else if rules.hunt { "SQUAD" } else { "TEAMS" }, size, LobbyAction::TeamSize);
                    rows.settings(list, own_games);
                }
                // (Co-op has no match settings to put it beside.)
                if coop.is_some() && own_games {
                    rows.item(list, "CUSTOM GAME".to_string(), Act::Go(Screen::Games));
                }
                heading(list, "YOU");
                if !watching {
                    rows.item(list, "ARMORY".to_string(), Act::Go(Screen::Loadout));
                    if !rules.hunt && coop.is_none() && !rules.custom.as_ref().is_some_and(|v| v.tallied()) {
                        rows.item(list, "SWITCH TEAM".to_string(), Act::Lobby(LobbyAction::SwitchTeam));
                    }
                }
                if oz_sim::net::spectators_allowed(rules) && state.countdown <= 0.0 {
                    let action = if watching { "TAKE A PLAYER SLOT" } else { "WATCH AS SPECTATOR" };
                    rows.item(list, action.to_string(), Act::Lobby(LobbyAction::Observe));
                }
                rows.item(list, "PERSONAL SETTINGS".to_string(), Act::Go(Screen::Settings));
                rows.item(list, if host { "CLOSE LOBBY" } else { "DISCONNECT" }.to_string(), Act::Leave);
            });
            if let NetLink::Host(host) = &*link {
                ui::label(bottom, host_address(host), 13.0, ui::ACCENT);
            }
        });
        ui::footer_at(root, controls.gamepad, &[("LEFT / RIGHT", "D-PAD", "CHANGE"), ("F1", "", "HOW TO PLAY")], true);
        // What the chosen mode and map are, under the teams.
        let about = |right: &mut ChildSpawnerCommands| {
            right
                .spawn((Node { width: Val::Px(612.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), padding: UiRect::all(Val::Px(14.0)), border: UiRect::left(Val::Px(3.0)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.82)), BorderColor::all(ui::ACCENT)))
                .with_children(|bottom| {
            if sharing.fresh > 0 {
                let way = if rules.custom.is_some() { "GAME" } else { "CUSTOM GAME" };
                ui::label(bottom, format!("{} NEW FROM FRIENDS: OPEN {way}, THEN SENT BY FRIENDS.", sharing.fresh), 14.0, ui::GOOD);
            }
            if page.0 == 1 {
                let note = if rules.hunt { "BOT SKILL SETS HOW WELL BOTS AIM AND REACT, AND HOW MANY HOSTILES HOLD THE TOWN." } else { "BOT SKILL SETS HOW WELL BOTS AIM AND REACT." };
                ui::label(bottom, note, 14.0, ui::TEXT);
            } else if let Some(mode) = modes.0.get(state.next_mode as usize) {
                ui::label(bottom, rules.custom.as_ref().map_or(mode.blurb, |v| v.game.blurb()), 14.0, ui::TEXT);
                let map = if rules.forge.is_some() {
                    "FORGED MAP: BUILT BY HAND, WITH EVERYTHING WHERE ITS MAKER PUT IT."
                } else if let Some(blurb) = Some(oz_sim::versus::choice_layout(state.next_map).blurb()).filter(|b| coop.is_none() && !b.is_empty()) {
                    blurb
                } else if coop.is_some() {
                    "A SET MAP BUILT FOR THIS MODE."
                } else if !is_random_map(state.next_map) {
                    "SET MAP: HAND-BUILT, THE SAME STREETS EVERY MATCH."
                } else if state.next_map == 0 {
                    "RANDOM TOWN: NEW STREETS AND A ROLLED THEME EVERY TIME."
                } else {
                    "RANDOM TOWN: NEW STREETS EVERY TIME."
                };
                ui::label(bottom, map, 13.0, ui::ACCENT);
            }
                });
        };
        // Right: the lobby code on top, big and a click to copy; under it everyone here, both
        // teams side by side (a co-op squad or a hunt's squad is one team).
        root.spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(14.0),
            right: Val::Px(24.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::End,
            row_gap: Val::Px(10.0),
            ..default()
        })
        .with_children(|right| {
            if let Some(code) = lobby_code(&link) {
                let (hint, tint) = copy_hint(&copied);
                ui::code_button(right, &mut order, Act::CopyCode, "LOBBY CODE", &spaced_code(&code), hint, tint, Val::Px(612.0), IVec2::new(0, -1));
            }
            right.spawn(Node { column_gap: Val::Px(12.0), align_items: AlignItems::Start, ..default() }).with_children(|teams| {
                let everyone = coop.is_none() && rules.custom.as_ref().is_some_and(|v| v.tallied());
                let one_team = rules.hunt || rules.horde || coop.is_some() || everyone;
                roster_panel(teams, 0, if one_team && !everyone { "SQUAD" } else { team_title(rules, 0, state.obj.attackers) }, &state, me, false, None, if one_team { 612.0 } else { 300.0 });
                if !one_team {
                    roster_panel(teams, 1, team_title(rules, 1, state.obj.attackers), &state, me, false, None, 300.0);
                }
            });
            about(right);
            if !observers.0.is_empty() {
                ui::label(right, format!("SPECTATORS   {}", observers.0.join("  /  ")), 16.0, ui::ACCENT);
            }
        });

    });
}

/// The in-match scoreboard while Tab / Back is held, and on the post-match screen.
fn scoreboard(
    mut commands: Commands,
    controls: Res<Controls>,
    screen: Res<Screen>,
    rules: Res<Rules>,
    state: Res<MatchState>,
    players: Query<&Player, With<LocalPlayer>>,
    existing: Query<Entity, With<Scoreboard>>,
    mut shown: Local<Option<(Vec<RosterEntry>, [u32; 2])>>,
) {
    // Where players score for themselves, the table is in `custom_hud`.
    let visible = rules.pvp && !rules.forging && !rules.custom.as_ref().is_some_and(|v| v.tallied()) && ((controls.scoreboard && *screen == Screen::None) || (*screen == Screen::GameOver && state.phase == Phase::Won && !rules.extract));
    if !visible {
        if shown.take().is_some() {
            for entity in &existing {
                commands.entity(entity).despawn();
            }
        }
        return;
    }
    if shown.as_ref().is_some_and(|(roster, scores)| roster == &state.roster && *scores == state.scores) {
        return;
    }
    *shown = Some((state.roster.clone(), state.scores));
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    let me = players.single().map_or(255, |p| p.id);
    let results = *screen == Screen::GameOver;
    commands.spawn((Scoreboard, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, GlobalZIndex(crate::layers::TABLE))).with_children(|root| {
        if results {
            // The results panel has the left: both teams stack on the right.
            root.spawn(Node { position_type: PositionType::Absolute, top: Val::Px(110.0), right: Val::Px(24.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), ..default() }).with_children(|teams| {
                roster_panel(teams, 0, team_title(&rules, 0, state.obj.attackers), &state, me, true, None, 340.0);
                if !rules.hunt {
                    roster_panel(teams, 1, team_title(&rules, 1, state.obj.attackers), &state, me, true, None, 340.0);
                }
            });
            return;
        }
        roster_column(root, 0, team_title(&rules, 0, state.obj.attackers), &state, me, true, true);
        if !rules.hunt {
            roster_column(root, 1, team_title(&rules, 1, state.obj.attackers), &state, me, true, false);
        }
    });
}
