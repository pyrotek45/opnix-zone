//! Front end: main menu, join screen, settings, pause and game over.
//!
//! The main menu only gets you into a game - PLAY SOLO, HOST GAME, JOIN GAME - and
//! holds what is yours (name, settings, the model viewer). Both PLAY SOLO and HOST
//! GAME open the lobby (see `lobby`), where the mode, map and every match setting
//! are chosen. A game with no versus mode has no lobby, so its main menu keeps a
//! small GAME section (mode, map, weather, threat) instead.

use oz_shell::fit::{fit, set_scale};
use crate::{
    ClientSet, GameTitle,
    input::Controls,
    settings::{Settings, sanitize},
    stations::Placement,
    ui::{self, Act, ActEvent, Field, Order, Screen, Setting, UiDirty},
};
use bevy::{
    input::keyboard::{Key, KeyboardInput},
    prelude::*,
    window::{PresentMode, PrimaryWindow},
};
use oz_shell::card::Card;
use oz_net::{DEFAULT_PORT, normalize_address};
use oz_sim::{
    net::{self, JoinStatus},
    prelude::*,
    session::end_match,
};

const THREATS: [(&str, f32); 4] = [("RECRUIT", 0.75), ("STANDARD", 1.0), ("VETERAN", 1.35), ("NIGHTMARE", 1.8)];

/// Keep the main menu focused on hosting or joining. A game opts in at startup.
#[derive(Resource)]
pub struct LobbyFirstMenu;

#[derive(Resource)]
pub struct MenuState {
    pub mode: usize,
    pub biome: usize,
    /// 0 = the map's own weather, then each `Weather` in turn.
    pub weather: usize,
    /// Versus: index into `Layout::VERSUS` (random town or a fixed map).
    pub layout: usize,
    pub threat: usize,
    pub team_size: u8,
    editing: Option<Field>,
    replace_address_on_type: bool,
    pub status: String,
    settings_back: Screen,
    lineup_back: Screen,
    /// Games answering on the local network, and the search in progress.
    found: Vec<oz_net::lan::Found>,
    searching: bool,
}

/// The LAN search socket lives outside `MenuState` so the state stays plain data.
#[derive(Resource)]
struct Search(oz_net::lan::Finder);

impl Default for MenuState {
    fn default() -> Self {
        Self {
            mode: 0, biome: 0, weather: 0, layout: 0, threat: 1, team_size: 2,
            editing: None, replace_address_on_type: false, status: String::new(), settings_back: Screen::Main, lineup_back: Screen::Main,
            found: Vec::new(), searching: false,
        }
    }
}

/// Label for the system that resets the screen when a match starts.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct EnterMatch;

/// Label for the menu's input systems; station input runs before them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuActions;

/// Label for the systems that rebuild screens.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct BuildScreens;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuState>()
            .init_resource::<JoinStatus>()
            .add_systems(Startup, choose_graphics)
            .add_systems(Startup, initialize_host_setup.run_if(resource_exists::<LobbyFirstMenu>))
            .add_systems(OnEnter(MatchPhase::Active), enter_match.in_set(EnterMatch))
            .add_systems(OnExit(MatchPhase::Active), |mut screen: ResMut<Screen>, pending: Res<PendingMatch>| {
                // A lobby reloading on new rules stays on screen; leaving goes back to the menu.
                if !pending.0.as_ref().is_some_and(|setup| setup.carry.is_some()) {
                    *screen = Screen::Main;
                }
            })
            .add_systems(Update, (type_text, toggle_pause, menu_actions, watch_match, apply_settings, size_interface, search_lan).chain().in_set(MenuActions).in_set(ClientSet::Input).after(crate::input::ReadDevices))
            .add_systems(
                Update,
                (
                    choose_stage,
                    ui::clear_screen,
                    build_menu,
                    crate::stations::build_station,
                    (crate::weapon_upgrades::build, crate::weapon_upgrades::build_mods, crate::war::menu::build),
                    crate::loadout::build_loadout,
                    crate::gunsmith::build_gunsmith,
                    crate::lobby::build_lobby,
                    crate::naming::build_name,
                    (crate::custom_ui::build_games, crate::custom_ui::build_rules, crate::custom_ui::explain),
                    (crate::forge::menus::build_props, crate::forge::menus::build_tune, crate::forge::menus::build_site, crate::forge::menus::build_maps),
                    crate::bindings::build_controls,
                    crate::theater::build,
                    ui::finish_rebuild,
                )
                    .chain()
                    .in_set(BuildScreens)
                    .in_set(ClientSet::Present),
            );
    }
}

/// First run on this machine: start on a preset it can hold, by the kind of graphics chip.
fn choose_graphics(adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>, mut settings: ResMut<Settings>) {
    let Some(adapter) = adapter.filter(|_| !settings.graphics_chosen) else { return };
    let preset = match Card::of(Some(&adapter)).0 {
        Card::Big => 2,
        Card::Small => 1,
        Card::Old | Card::None => 0,
    };
    settings.set_graphics(preset);
    settings.save();
}

fn initialize_host_setup(modes: Res<Modes>, mut menu: ResMut<MenuState>, mut settings: ResMut<Settings>) {
    if let Some(mode) = modes.0.get(menu.mode) {
        let biome = (mode.rules)(0).recipe.biome;
        menu.biome = Biome::ALL.iter().position(|candidate| *candidate == biome).unwrap_or(0);
    }
    if settings.last_address == "127.0.0.1" {
        settings.last_address.clear();
    }
}

/// A new match drops you into it; a relaunched lobby keeps you in the lobby, or wherever
/// you were in its menus (the armory, your name, settings).
fn enter_match(mut screen: ResMut<Screen>, relaunched: Res<Relaunched>, rules: Option<Res<Rules>>, mut dirty: ResMut<UiDirty>, focused: Res<ui::Focused>, mut request: ResMut<ui::FocusRequest>) {
    // A co-op match started from the lobby drops everyone into it.
    let coop = rules.as_ref().is_some_and(|rules| !rules.pvp);
    let forging = rules.is_some_and(|rules| rules.forging);
    if !relaunched.0 || coop || forging {
        *screen = Screen::None;
    } else if !screen.is_settings() && !matches!(*screen, Screen::Loadout | Screen::Gunsmith { .. } | Screen::Name | Screen::Games | Screen::RuleBook | Screen::Share | Screen::Inbox | Screen::Maps(_)) {
        *screen = Screen::Lobby;
        // The rows may shift (a hunt has no SWITCH TEAM); keep the cursor on the same one.
        request.0 = focused.0.clone();
    }
    dirty.0 = true;
}

pub(crate) fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64)
}

/// Does this game hold its matches in a lobby (it has a versus mode to hold one in)?
fn has_lobby(modes: &Modes) -> bool {
    !oz_sim::versus::versus_modes(modes).is_empty()
}

/// PLAY SOLO and HOST GAME open a lobby: on the mode and map this player last hosted, or
/// the first versus mode on the default map.
fn lobby_rules(modes: &Modes, settings: &Settings, custom: bool) -> Option<Rules> {
    use oz_sim::versus::{MAPS, map_recipe, map_size, team_cap, versus_modes};
    let choices = versus_modes(modes);
    let own = crate::custom_ui::modes_at(modes, false).filter(|_| custom).map(|m| m as u8);
    let mode = own.or_else(|| choices.iter().copied().find(|m| *m == settings.lobby_mode)).or_else(|| choices.first().copied())?;
    let seed = seed();
    let mut rules = (modes.0[mode as usize].rules)(seed);
    rules.mode = mode;
    if settings.lobby_map != 0 && settings.lobby_map < MAPS && rules.recipe.layout.is_town() && !rules.battle {
        rules.recipe = map_recipe(settings.lobby_map, seed, rules.recipe.biome);
        rules.map = if settings.lobby_map <= oz_core::worldgen::Theme::ALL.len() as u8 { settings.lobby_map } else { 0 };
        rules.team_size = rules.team_size.min(team_cap(map_size(&rules)));
    }
    // The game last played, alone or not, and the map it was on.
    if rules.custom.is_some()
        && let Some(last) = crate::forge::files::last_game()
    {
        oz_sim::share::put_on(last, &mut rules);
    }
    Some(rules)
}

/// The main menu's GAME section, for games without a lobby.
fn make_rules(modes: &Modes, menu: &MenuState) -> Option<Rules> {
    let mode = modes.0.get(menu.mode).filter(|mode| mode.playable)?;
    let mut rules = (mode.rules)(seed());
    rules.mode = menu.mode as u8;
    rules.recipe.biome = Biome::ALL[menu.biome % Biome::ALL.len()];
    let layout = oz_core::worldgen::Layout::VERSUS[menu.layout % oz_core::worldgen::Layout::VERSUS.len()];
    if rules.recipe.layout.is_town() && layout != oz_core::worldgen::Layout::Town {
        rules.recipe = oz_core::worldgen::WorldRecipe::preset(layout, rules.recipe.biome, rules.recipe.weather);
    }
    if rules.horde {
        // Horde maps keep their own look; the layout stepper picks the map, the squad its size.
        rules.recipe = oz_core::worldgen::WorldRecipe::horde(oz_core::worldgen::Layout::HORDE[menu.layout % oz_core::worldgen::Layout::HORDE.len()]);
        rules.team_size = menu.team_size;
        rules.difficulty *= THREATS[menu.threat % THREATS.len()].1;
        return Some(rules);
    }
    if menu.weather > 0 {
        rules.recipe.weather = oz_core::worldgen::Weather::ALL[(menu.weather - 1) % oz_core::worldgen::Weather::ALL.len()];
    }
    if rules.pvp {
        rules.team_size = menu.team_size;
    }
    rules.difficulty *= THREATS[menu.threat % THREATS.len()].1;
    Some(rules)
}

/// Typed characters go to whichever text field is being edited.
fn type_text(mut keys: MessageReader<KeyboardInput>, held: Res<ButtonInput<KeyCode>>, mut menu: ResMut<MenuState>, mut settings: ResMut<Settings>, mut dirty: ResMut<UiDirty>, screen: Res<Screen>, mut acts: MessageWriter<ActEvent>) {
    // Ctrl+V (Cmd+V) on the join screen pastes the code, editing the field or not.
    let ctrl = held.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
    if *screen == Screen::Join && ctrl && held.just_pressed(KeyCode::KeyV) {
        acts.write(ActEvent(Act::Paste));
        keys.clear();
        return;
    }
    let Some(field) = menu.editing.filter(|_| *screen == Screen::Join) else {
        keys.clear();
        menu.bypass_change_detection().editing = None;
        return;
    };
    for event in keys.read().filter(|event| event.state.is_pressed()) {
        let (text, max) = match field {
            Field::Address => (&mut settings.last_address, 64),
        };
        match &event.logical_key {
            Key::Character(typed) => {
                if std::mem::take(&mut menu.replace_address_on_type) {
                    text.clear();
                }
                *text = sanitize(&format!("{text}{typed}"), max);
            }
            Key::Backspace => {
                if std::mem::take(&mut menu.replace_address_on_type) {
                    text.clear();
                } else {
                    text.pop();
                }
            }
            Key::Enter | Key::Tab => menu.editing = None,
            _ => continue,
        }
        dirty.0 = true;
    }
}

fn toggle_pause(rules: Option<Res<Rules>>, controls: Res<Controls>, phase: Res<State<MatchPhase>>, placing: Res<Placement>, mut screen: ResMut<Screen>) {
    if controls.pause && *phase.get() == MatchPhase::Active && *screen == Screen::None && !placing.active() && !placing.just_closed {
        // Building has a menu of its own (and never stops the clock).
        *screen = if rules.is_some_and(|rules| rules.forging) { Screen::Site } else { Screen::Pause };
    }
}

/// Moves between lobby, match and game-over screens, and pauses time for single-player menus.
#[allow(clippy::too_many_arguments)]
fn watch_match(
    state: Option<Res<MatchState>>,
    role: Res<NetRole>,
    phase: Res<State<MatchPhase>>,
    mut screen: ResMut<Screen>,
    mut time: ResMut<Time<Virtual>>,
    join: Res<JoinStatus>,
    mut dirty: ResMut<UiDirty>,
    mut shown: Local<bool>,
    mut last_phase: Local<Option<Phase>>,
    mut last_second: Local<i32>,
) {
    if *screen == Screen::Theater {
        return;
    }
    let active = *phase.get() == MatchPhase::Active;
    let lost = active && state.as_ref().is_some_and(|state| state.over());
    // (With some other menu open at the end, as soon as that is closed.)
    if !lost {
        *shown = false;
    } else if !*shown && matches!(*screen, Screen::None | Screen::GameOver) {
        *screen = Screen::GameOver;
        *shown = true;
    }
    let now = state.as_ref().filter(|_| active).map(|state| state.phase);
    match now {
        // Versus: the lobby is home between matches.
        Some(Phase::Lobby) if matches!(*screen, Screen::None | Screen::GameOver) => *screen = Screen::Lobby,
        // The match started: everyone drops in, wherever they were in the menus.
        Some(Phase::Live | Phase::Night) if *last_phase == Some(Phase::Lobby) && *screen != Screen::Pause => *screen = Screen::None,
        _ => {}
    }
    *last_phase = now;
    // The results count down to the lobby: redraw them each second.
    if *screen == Screen::GameOver
        && let Some(state) = state.as_ref()
    {
        let seconds = (if state.phase == Phase::Won { state.timer.max(state.back_in) } else { state.back_in }).ceil() as i32;
        if *last_second != seconds {
            *last_second = seconds;
            dirty.0 = true;
        }
    }
    // Offline the menus pause the game; online it pauses when everyone has paused (the host
    // decides, see `oz_sim::player::everyone_paused`).
    let pause = active && ((*role == NetRole::Offline && (screen.is_settings() || matches!(*screen, Screen::Pause | Screen::Name | Screen::Help))) || state.as_ref().is_some_and(|state| state.paused));
    if pause != time.is_paused() {
        if pause { time.pause() } else { time.unpause() }
    }
    if join.is_changed() {
        dirty.0 = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn menu_actions(
    mut events: MessageReader<ActEvent>,
    mut screen: ResMut<Screen>,
    mut menu: ResMut<MenuState>,
    mut settings: ResMut<Settings>,
    mut dirty: ResMut<UiDirty>,
    modes: Res<Modes>,
    mut pending: ResMut<PendingMatch>,
    mut next: ResMut<NextState<MatchPhase>>,
    mut commands: Commands,
    mut exit: MessageWriter<oz_shell::Leave>,
    mut spectate: ResMut<crate::spectate::Spectate>,
    (lobby_first, mut help_back): (Option<Res<LobbyFirstMenu>>, ResMut<crate::help::HelpBack>),
    local: Query<&Player, With<LocalPlayer>>,
    mut orders: MessageWriter<CommandEvent>,
) {
    for ActEvent(act) in events.read() {
        let cycle = |value: usize, step: i32, len: usize| (value as i32 + step).rem_euclid(len as i32) as usize;
        match act {
            Act::Go(target) => {
                match target {
                    Screen::Join if lobby_first.is_none() => start_search(&mut commands, &mut menu),
                    Screen::Settings => menu.settings_back = screen.clone(),
                    Screen::Help => help_back.0 = screen.clone(),
                    // CHANGE KEYS on the help screen: back from the settings returns to where help was opened.
                    Screen::Controls if *screen == Screen::Help && !help_back.0.is_settings() => menu.settings_back = help_back.0.clone(),
                    Screen::Lineup => menu.lineup_back = screen.clone(),
                    _ => {}
                }
                *screen = target.clone();
                menu.status.clear();
            }
            Act::Back => match *screen {
                Screen::Join => {
                    commands.remove_resource::<net::Joining>();
                    commands.insert_resource(JoinStatus::Idle);
                    menu.editing = None;
                    *screen = Screen::Main;
                }
                Screen::Help => *screen = help_back.0.clone(),
                Screen::Lineup => *screen = menu.lineup_back.clone(),
                Screen::Settings => *screen = menu.settings_back.clone(),
                Screen::Controls | Screen::Aim | Screen::HudOptions | Screen::Display | Screen::Audio | Screen::Accessibility | Screen::WeaponHandling => *screen = Screen::Settings,
                Screen::Pause | Screen::Chat | Screen::Comms | Screen::Reforge | Screen::ModBench | Screen::Field { .. } => *screen = Screen::None,
                Screen::GameOver => *screen = Screen::None,
                Screen::CustomSetup => *screen = Screen::Main,
                _ => {}
            },
            Act::Tab(step) if screen.is_settings() && *screen != Screen::Settings => {
                let at = ui::SETTINGS_PAGES.iter().position(|(_, page)| *page == *screen).unwrap_or(0);
                *screen = ui::SETTINGS_PAGES[cycle(at, *step, ui::SETTINGS_PAGES.len())].1.clone();
            }
            Act::Mode(step) => {
                menu.mode = cycle(menu.mode, *step, modes.0.len());
                if modes.0.get(menu.mode).is_some_and(|mode| (mode.rules)(0).horde) {
                    menu.team_size = menu.team_size.min(4);
                }
            }
            Act::Biome(step) => menu.biome = cycle(menu.biome, *step, Biome::ALL.len()),
            Act::Weather(step) => menu.weather = cycle(menu.weather, *step, oz_core::worldgen::Weather::ALL.len() + 1),
            Act::Layout(step) => menu.layout = cycle(menu.layout, *step, oz_core::worldgen::Layout::VERSUS.len()),
            Act::Difficulty(step) => menu.threat = cycle(menu.threat, *step, THREATS.len()),
            Act::TeamSize(step) => {
                let max = if modes.0.get(menu.mode).is_some_and(|mode| (mode.rules)(0).pvp) { 6 } else { 4 };
                menu.team_size = cycle(menu.team_size as usize - 1, *step, max) as u8 + 1;
            }
            Act::Solo | Act::Host => {
                let rules = if has_lobby(&modes) { lobby_rules(&modes, &settings, *screen == Screen::CustomSetup) } else { make_rules(&modes, &menu) };
                let Some(mut rules) = rules else {
                    menu.status = "THAT MODE IS PLANNED BUT NOT PLAYABLE YET".into();
                    dirty.0 = true;
                    continue;
                };
                rules.lobby_all_modes = lobby_first.is_some();
                if *act == Act::Solo {
                    pending.0 = Some(MatchSetup::offline(rules, settings.callsign.clone()));
                } else {
                    match net::host_setup(rules, settings.callsign.clone(), &format!("0.0.0.0:{DEFAULT_PORT}"), false) {
                        Ok(setup) => pending.0 = Some(setup),
                        Err(error) => menu.status = format!("COULD NOT HOST ON PORT {DEFAULT_PORT}: {error}"),
                    }
                }
            }
            Act::FindGames => start_search(&mut commands, &mut menu),
            Act::JoinFound(index) => {
                if let Some(game) = menu.found.get(*index).cloned() {
                    settings.last_address = game.address.to_string();
                    settings.save();
                    net::join_as(&mut commands, &game.address.to_string(), settings.callsign.clone(), settings.token);
                }
            }
            Act::ToggleSpectate => {
                spectate.enabled = !spectate.enabled;
                *screen = Screen::None;
            }
            Act::Paste => match crate::clipboard::paste() {
                Some(text) => {
                    settings.last_address = sanitize(&text, 64);
                    menu.editing = None;
                    menu.status = "PASTED - PRESS CONNECT".into();
                }
                None => menu.status = "NOTHING TO PASTE".into(),
            },
            Act::Connect | Act::ConnectSpectator => {
                if lobby_first.is_some() && settings.last_address.trim().is_empty() {
                    menu.status = "ENTER THE CODE FROM YOUR HOST".into();
                    dirty.0 = true;
                    continue;
                }
                menu.status.clear();
                settings.save();
                let role = if *act == Act::Connect { net::JoinRole::Player } else { net::JoinRole::Spectator };
                if oz_net::rendezvous::normalize_code(&settings.last_address).is_some() {
                    net::join_code_role(&mut commands, &settings.last_address, settings.callsign.clone(), settings.token, role);
                } else {
                    net::join_as_role(&mut commands, &normalize_address(&settings.last_address), settings.callsign.clone(), settings.token, role);
                }
            }
            Act::Edit(field) => {
                menu.editing = if menu.editing == Some(*field) { None } else { Some(*field) };
                menu.replace_address_on_type = lobby_first.is_some() && menu.editing.is_some();
                menu.status.clear();
            }
            Act::Set(setting, step) => {
                let step = *step as f32;
                match setting {
                    Setting::Sensitivity => settings.sensitivity = (settings.sensitivity + 0.1 * step).clamp(0.2, 3.0),
                    Setting::AdsSensitivity => settings.ads_sensitivity = (settings.ads_sensitivity + 0.05 * step).clamp(0.2, 2.0),
                    Setting::Fov => settings.fov = (settings.fov + 5.0 * step).clamp(60.0, 100.0),
                    Setting::ViewArms => settings.view_arms = !settings.view_arms,
                    Setting::ShowControls => settings.show_controls = !settings.show_controls,
                    Setting::NetStats => settings.net_stats = !settings.net_stats,
                    Setting::InvertY => settings.invert_y = !settings.invert_y,
                    Setting::PixelSize => settings.pixel_size = (settings.pixel_size as i32 + step as i32 - 1).rem_euclid(6) as u32 + 1,
                    Setting::RenderScale => settings.render_scale = ((settings.render_scale * 20.0).round() + step).clamp(10.0, 20.0) / 20.0,
                    Setting::AutoResolution => settings.auto_resolution = !settings.auto_resolution,
                    Setting::Antialias => settings.antialias = !settings.antialias,
                    Setting::Dither => settings.dither = !settings.dither,
                    Setting::Shadows => settings.shadows = !settings.shadows,
                    Setting::Occlusion => settings.occlusion = !settings.occlusion,
                    Setting::HitStop => settings.hit_stop = !settings.hit_stop,
                    Setting::Graphics => {
                        let next = settings.graphics().map_or(1, |at| cycle(at, step as i32, Settings::GRAPHICS.len()));
                        settings.set_graphics(next);
                    }
                    Setting::Glow => settings.glow = !settings.glow,
                    Setting::Fullscreen => settings.fullscreen = !settings.fullscreen,
                    Setting::Vsync => settings.vsync = !settings.vsync,
                    Setting::Volume => settings.volume = (settings.volume + 0.1 * step).clamp(0.0, 1.0),
                    Setting::EffectsVolume => settings.effects_volume = (settings.effects_volume + 0.1 * step).clamp(0.0, 1.0),
                    Setting::AmbienceVolume => settings.ambience_volume = (settings.ambience_volume + 0.1 * step).clamp(0.0, 1.0),
                    Setting::AnnouncerVolume => settings.announcer_volume = (settings.announcer_volume + 0.1 * step).clamp(0.0, 1.0),
                    Setting::MusicVolume => settings.music_volume = (settings.music_volume + 0.1 * step).clamp(0.0, 1.0),
                    Setting::DynamicRange => settings.quiet_mix = !settings.quiet_mix,
                    Setting::SoundCaptions => settings.sound_captions = !settings.sound_captions,
                    Setting::Effects => settings.full_effects = !settings.full_effects,
                    Setting::CameraShake => settings.camera_shake = (settings.camera_shake + 0.25 * step).clamp(0.0, 1.0),
                    Setting::HeadBob => settings.head_bob = (settings.head_bob + 0.25 * step).clamp(0.0, 1.0),
                    Setting::DarkFlashbangs => settings.dark_flashbangs = !settings.dark_flashbangs,
                    Setting::AimAssist => settings.aim_assist = !settings.aim_assist,
                    Setting::AimCurve => settings.dynamic_curve = !settings.dynamic_curve,
                    Setting::MoveDeadzone => settings.move_deadzone = (settings.move_deadzone + 0.02 * step).clamp(0.04, 0.45),
                    Setting::LookDeadzone => settings.look_deadzone = (settings.look_deadzone + 0.02 * step).clamp(0.04, 0.45),
                    Setting::AimToggle => settings.toggle_aim = !settings.toggle_aim,
                    Setting::ReloadMode => {
                        settings.reload_mode = Settings::RELOAD_MODES[cycle(settings.reload_mode as usize, step as i32, Settings::RELOAD_MODES.len())].0;
                    }
                    Setting::AutoSwap => settings.auto_swap = !settings.auto_swap,
                    Setting::Vibration => settings.vibration = (settings.vibration + 0.2 * step).clamp(0.0, 1.0),
                    Setting::UiScale => settings.ui_scale = (settings.ui_scale + 0.05 * step).clamp(0.9, 1.25),
                    Setting::MinimapSize => settings.minimap_size = cycle(settings.minimap_size as usize, step as i32, 3) as u8,
                    Setting::MinimapZoom => settings.minimap_zoom = cycle(settings.minimap_zoom as usize, step as i32, 3) as u8,
                    Setting::Compass => settings.compass = !settings.compass,
                    Setting::MinimapHeading => settings.minimap_heading = !settings.minimap_heading,
                    Setting::HudInset => settings.hud_inset = (i32::from(settings.hud_inset) + 2 * step as i32).clamp(0, 8) as u8,
                    Setting::MarkerPalette => settings.blue_gold_markers = !settings.blue_gold_markers,
                    Setting::ReducedDebris => settings.reduced_debris = !settings.reduced_debris,
                    Setting::Undergrowth => settings.undergrowth = cycle(settings.undergrowth as usize, step as i32, Settings::UNDERGROWTH.len()) as u8,
                    Setting::Crosshair => settings.crosshair = cycle(settings.crosshair as usize, step as i32, Settings::CROSSHAIRS.len()) as u8,
                }
                settings.save();
            }
            Act::Leave => end_match(&mut next),
            Act::SelfDestruct => {
                if let Ok(me) = local.single() {
                    orders.write(CommandEvent { player: me.id, command: PlayerCommand::SelfDestruct });
                }
                *screen = Screen::None;
            }
            Act::Quit => {
                exit.write(oz_shell::Leave::Home);
            }
            _ => continue,
        }
        dirty.0 = true;
    }
}

/// Up to this size everything is as large as it was drawn; on larger screens it grows along.
const DRAWN_FOR: Vec2 = Vec2::new(1920.0, 1080.0);

/// The size of menus and HUD, by the window and the player's own setting.
fn size_interface(settings: Res<Settings>, windows: Query<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let Ok(window) = windows.single() else { return };
    set_scale(&mut scale, fit(window, DRAWN_FOR).max(1.0) * settings.ui_scale);
}

#[allow(clippy::type_complexity)]
fn apply_settings(
    mut commands: Commands,
    settings: Res<Settings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut cameras: Query<(&mut crate::retro::Retro, Has<bevy::post_process::bloom::Bloom>, Has<bevy::pbr::ScreenSpaceAmbientOcclusion>, Entity)>,
    card: Option<Res<bevy::render::renderer::RenderDevice>>,
) {
    // Also when a world camera is made, so it takes its glow.
    let fresh = cameras.iter_mut().any(|(retro, ..)| bevy::ecs::change_detection::DetectChanges::is_added(&retro));
    if !settings.is_changed() && !fresh {
        return;
    }
    if let Ok(mut window) = windows.single_mut() {
        let mode = oz_shell::frame::mode(settings.fullscreen);
        if window.mode != mode {
            window.mode = mode;
        }
        let present = if settings.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
        if window.present_mode != present {
            window.present_mode = present;
        }
    }
    for (mut retro, bloom, occluded, entity) in &mut cameras {
        // (Bevy leaves the shader for it out where a card has fewer than this.)
        let shades = settings.occlusion && card.as_ref().is_none_or(|c| c.limits().max_storage_textures_per_shader_stage >= 5);
        if shades != occluded {
            if shades {
                commands.entity(entity).insert(crate::lighting::occlusion());
            } else {
                commands.entity(entity).remove::<(bevy::pbr::ScreenSpaceAmbientOcclusion, bevy::core_pipeline::prepass::NormalPrepass)>();
            }
        }
        if settings.antialias {
            commands.entity(entity).insert_if_new(bevy::anti_alias::fxaa::Fxaa::default());
        } else {
            commands.entity(entity).remove::<bevy::anti_alias::fxaa::Fxaa>();
        }
        retro.enabled = settings.dither as u8 as f32;
        // Glow: an HDR camera with bloom (only the world camera has a retro pass).
        match (settings.glow, bloom) {
            (true, false) => {
                commands.entity(entity).insert(crate::view::glow());
            }
            (false, true) => {
                commands.entity(entity).remove::<(bevy::post_process::bloom::Bloom, bevy::camera::Hdr)>();
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_menu(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    menu: Res<MenuState>,
    settings: Res<Settings>,
    title: Res<GameTitle>,
    modes: Res<Modes>,
    join: Res<JoinStatus>,
    state: Option<Res<MatchState>>,
    link: Res<NetLink>,
    phase: Res<State<MatchPhase>>,
    spectate: Res<crate::spectate::Spectate>,
    reconnect: Res<crate::reconnect::Reconnect>,
    (controls, rules, killcam, lobby_first, content, local, shop_tab): (Res<Controls>, Option<Res<Rules>>, Res<crate::killcam::KillCam>, Option<Res<LobbyFirstMenu>>, Option<Res<oz_sim::session::Content>>, Query<&Player, With<LocalPlayer>>, Option<Res<crate::extraction_hud::ShopTab>>),
) {
    if !dirty.0 {
        return;
    }
    let mut order = Order::default();
    let order = &mut order;
    let on_off = |flag: bool| if flag { "ON" } else { "OFF" };
    match &*screen {
        Screen::Comms => crate::comms::build_wheel(&mut commands),
        Screen::Chat => {
            ui::root(&mut commands, 0.0).with_children(|root| ui::back_button(root, order));
        }
        Screen::Main if lobby_first.is_some() => {
            ui::root_left(&mut commands, 0.0).with_children(|root| {
                ui::label(root, title.0.clone(), 44.0, ui::TEXT);
                root.spawn(ui::panel(460.0)).with_children(|panel| {
                    ui::button(panel, order, "PLAY SOLO", Act::Solo);
                    ui::button(panel, order, "HOST ONLINE", Act::Host);
                    ui::button(panel, order, "JOIN A FRIEND", Act::Go(Screen::Join));
                    if reconnect.gave_up() {
                        ui::button(panel, order, "RECONNECT", Act::Reconnect);
                    }
                    if crate::custom_ui::modes_at(&modes, false).is_some() {
                        ui::button(panel, order, "CUSTOM GAMES", Act::Go(Screen::CustomSetup));
                    }
                    if crate::custom_ui::modes_at(&modes, true).is_some() {
                        ui::button(panel, order, "FORGE", Act::Go(Screen::Maps(ui::MapsFor::Build)));
                    }
                    panel.spawn(Node { height: Val::Px(6.0), ..default() });
                    ui::button(panel, order, "HOW TO PLAY", Act::Go(Screen::Help));
                    ui::button(panel, order, "SETTINGS", Act::Go(Screen::Settings));
                    ui::button(panel, order, format!("NAME     {}", settings.callsign), Act::EditName);
                    ui::button(panel, order, "MODEL VIEWER", Act::Go(Screen::Lineup));
                    ui::button(panel, order, oz_shell::quit_label(), Act::Quit);
                    ui::explain_line(panel);
                    if !menu.status.is_empty() {
                        ui::label(panel, menu.status.clone(), 14.0, ui::WARN);
                    } else if let Some(status) = reconnect.status() {
                        ui::label(panel, status, 14.0, ui::ACCENT);
                    } else if let JoinStatus::Failed(why) = &*join {
                        ui::label(panel, why.clone(), 14.0, ui::WARN);
                    }
                });
                ui::footer(root, controls.gamepad, &[("F1", "", "HOW TO PLAY")]);
            });
        }
        Screen::Main => {
            let mode = &modes.0[menu.mode % modes.0.len().max(1)];
            let lobby = has_lobby(&modes);
            ui::root_left(&mut commands, 0.0).with_children(|root| {
                ui::label(root, title.0.clone(), 44.0, ui::TEXT);
                root.spawn(ui::panel(560.0)).with_children(|panel| {
                    ui::button(panel, order, "PLAY SOLO", Act::Solo);
                    ui::button(panel, order, format!("HOST GAME   (PORT {DEFAULT_PORT})"), Act::Host);
                    ui::button(panel, order, "JOIN GAME", Act::Go(Screen::Join));
                    if lobby {
                        ui::label(panel, "SOLO AND HOST OPEN A LOBBY: MODES, MAPS AND MATCH SETTINGS ARE CHOSEN THERE.", 13.0, ui::DIM);
                    } else {
                        game_section(panel, order, &menu, mode);
                    }
                    ui::label(panel, "YOU", 14.0, ui::ACCENT);
                    ui::button(panel, order, format!("NAME     {}", settings.callsign), Act::EditName);
                    // (Side by side, so that all of it fits a screen 720 high.)
                    panel.spawn(ui::row(8.0)).with_children(|row| {
                        ui::sized_button(row, order, "SETTINGS", Act::Go(Screen::Settings), None, Val::Px(165.0));
                        ui::sized_button(row, order, "MODEL VIEWER", Act::Go(Screen::Lineup), None, Val::Px(165.0));
                        ui::sized_button(row, order, oz_shell::quit_label(), Act::Quit, None, Val::Px(165.0));
                    });
                    if !menu.status.is_empty() {
                        ui::label(panel, menu.status.clone(), 14.0, ui::WARN);
                    } else if let Some(status) = reconnect.status() {
                        ui::label(panel, status, 14.0, ui::ACCENT);
                    } else if let JoinStatus::Failed(why) = &*join {
                        ui::label(panel, format!("DISCONNECTED: {why}"), 14.0, ui::WARN);
                    }
                    if reconnect.gave_up() {
                        ui::button(panel, order, "RECONNECT", Act::Reconnect);
                    }
                });
                ui::footer(root, controls.gamepad, &[("F1", "", "HOW TO PLAY")]);
            });
        }
        Screen::CustomSetup => {
            ui::root_left(&mut commands, 0.0).with_children(|root| {
                ui::label(root, "CUSTOM GAMES", 44.0, ui::TEXT);
                root.spawn(ui::panel(460.0)).with_children(|panel| {
                    ui::label(panel, "PICK THE GAME, ITS MAP AND ITS RULES IN THE LOBBY.", 14.0, ui::DIM);
                    ui::button(panel, order, "PLAY SOLO", Act::Solo);
                    ui::button(panel, order, "HOST ONLINE", Act::Host);
                    ui::button(panel, order, "BACK", Act::Back);
                    if !menu.status.is_empty() {
                        ui::label(panel, menu.status.clone(), 14.0, ui::WARN);
                    }
                });
            });
        }
        Screen::Join => {
            let code_first = lobby_first.is_some();
            let field = |name: &str, value: &str, editing: bool| format!("{name:<10}{value}{}", if editing { "_" } else { "" });
            let status = match &*join {
                JoinStatus::Idle if !menu.status.is_empty() => (menu.status.clone(), ui::ACCENT),
                JoinStatus::Idle => ("CLICK A FIELD TO TYPE (CTRL+V PASTES), OR PASTE THE CODE, THEN CONNECT".to_string(), ui::DIM),
                JoinStatus::Connecting => ("CONNECTING...".to_string(), ui::ACCENT),
                JoinStatus::Finding(what) => (what.clone(), ui::ACCENT),
                JoinStatus::Failed(why) => (why.clone(), ui::WARN),
            };
            ui::root_left(&mut commands, 0.0).with_children(|root| {
                ui::label(root, if code_first { "JOIN LOBBY" } else { "JOIN GAME" }, 34.0, ui::TEXT);
                root.spawn(ui::panel(560.0)).with_children(|panel| {
                    ui::button(panel, order, field("NAME", &settings.callsign, false), Act::EditName);
                    // The code field with a PASTE button beside it (the lobby's code copies with a click).
                    panel.spawn(ui::row(8.0)).with_children(|row| {
                        ui::sized_button(row, order, field("CODE / IP", &settings.last_address, menu.editing == Some(Field::Address)), Act::Edit(Field::Address), None, Val::Px(384.0));
                        ui::sized_button(row, order, "PASTE", Act::Paste, None, Val::Px(120.0));
                    });
                    ui::label(panel, "THE JOIN CODE FROM THE HOST'S LOBBY (LIKE K7Q-4MZ), OR AN IP ADDRESS", 13.0, ui::DIM);
                    if code_first {
                        panel.spawn(ui::row(8.0)).with_children(|row| {
                            ui::sized_button(row, order, "CONNECT", Act::Connect, None, Val::Px(242.0));
                            ui::sized_button(row, order, "JOIN AS SPECTATOR", Act::ConnectSpectator, None, Val::Px(262.0));
                        });
                    } else {
                        ui::button(panel, order, "CONNECT", Act::Connect);
                    }
                    if !status.0.is_empty() {
                        ui::label(panel, status.0, 14.0, status.1);
                    }
                    if code_first && reconnect.gave_up() {
                        ui::button(panel, order, "RECONNECT", Act::Reconnect);
                    }
                    if !code_first {
                        ui::label(panel, "GAMES ON YOUR NETWORK", 15.0, ui::ACCENT);
                        if menu.found.is_empty() {
                            ui::label(panel, if menu.searching { "SEARCHING..." } else { "NONE FOUND. HOSTS ON OTHER NETWORKS: TYPE THEIR JOIN CODE ABOVE." }, 13.0, ui::DIM);
                        }
                        for (index, game) in menu.found.iter().enumerate() {
                            ui::button(panel, order, format!("{:<18} {:<16} {} PLAYER(S)", game.name, game.mode, game.players), Act::JoinFound(index));
                        }
                        ui::button(panel, order, "SEARCH AGAIN", Act::FindGames);
                    }
                });
                ui::back_button(root, order);
            });
        }
        Screen::Settings => {
            let mut root = if *phase.get() == MatchPhase::Active { ui::root(&mut commands, 0.75) } else { ui::root_left(&mut commands, 0.0) };
            root.with_children(|root| {
                ui::label(root, "SETTINGS", 34.0, ui::TEXT);
                root.spawn(ui::panel(510.0)).with_children(|panel| {
                    for (label, page) in [("DISPLAY AND GRAPHICS", Screen::Display), ("AIM: MOUSE AND CONTROLLER", Screen::Aim), ("KEY BINDINGS", Screen::Controls), ("AUDIO", Screen::Audio),
                        ("HUD AND MINIMAP", Screen::HudOptions), ("WEAPON HANDLING", Screen::WeaponHandling), ("ACCESSIBILITY", Screen::Accessibility)] {
                        ui::button(panel, order, label, Act::Go(page));
                    }
                    ui::button(panel, order, format!("NAME   {}", settings.callsign), Act::EditName);
                    ui::explain_line(panel);
                });
                ui::footer(root, controls.gamepad, &[]);
                ui::back_button(root, order);
            });
        }
        Screen::Aim | Screen::Display | Screen::HudOptions | Screen::Accessibility => {
            let (title, rows): (&str, Vec<(String, Setting)>) = match *screen {
                Screen::Aim => ("AIM: MOUSE AND CONTROLLER", vec![
                    (format!("LOOK SENSITIVITY  {:.1}", settings.sensitivity), Setting::Sensitivity),
                    (format!("AIMING SENSITIVITY  {:.2}", settings.ads_sensitivity), Setting::AdsSensitivity),
                    (format!("INVERT Y  {}", on_off(settings.invert_y)), Setting::InvertY),
                    (format!("AIM ASSIST (PAD)  {}", on_off(settings.aim_assist)), Setting::AimAssist),
                    (format!("STICK CURVE  {}", if settings.dynamic_curve { "DYNAMIC" } else { "STANDARD" }), Setting::AimCurve),
                    (format!("MOVE STICK DEADZONE  {:.0}%", settings.move_deadzone * 100.0), Setting::MoveDeadzone),
                    (format!("LOOK STICK DEADZONE  {:.0}%", settings.look_deadzone * 100.0), Setting::LookDeadzone),
                    (format!("AIM DOWN SIGHTS  {}", if settings.toggle_aim { "TOGGLE" } else { "HOLD" }), Setting::AimToggle),
                    (format!("CONTROLLER RUMBLE  {:.0}%", settings.vibration * 100.0), Setting::Vibration),
                ]),
                Screen::Display => ("DISPLAY AND GRAPHICS", vec![
                    (format!("GRAPHICS  {}", settings.graphics().map_or("CUSTOM", |at| Settings::GRAPHICS[at].0)), Setting::Graphics),
                    (format!("FIELD OF VIEW  {:.0}", settings.fov), Setting::Fov),
                    (format!("RENDER SCALE  {:.0}%", settings.render_scale * 100.0), Setting::RenderScale),
                    (format!("AUTO RESOLUTION  {}", on_off(settings.auto_resolution)), Setting::AutoResolution),
                    (format!("SMOOTH EDGES  {}", on_off(settings.antialias)), Setting::Antialias),
                    (format!("RETRO PIXELS  {}", if settings.pixel_size > 1 { format!("{}X", settings.pixel_size) } else { "OFF".into() }), Setting::PixelSize),
                    (format!("RETRO DITHER  {}", on_off(settings.dither)), Setting::Dither),
                    (format!("SHADOWS  {}", on_off(settings.shadows)), Setting::Shadows),
                    (format!("GRASS AND FERNS  {}", Settings::UNDERGROWTH[usize::from(settings.undergrowth) % Settings::UNDERGROWTH.len()]), Setting::Undergrowth),
                    (format!("SOFT CORNERS  {}", on_off(settings.occlusion)), Setting::Occlusion),
                    (format!("GLOW  {}", on_off(settings.glow)), Setting::Glow),
                    (format!("EFFECTS  {}", if settings.full_effects { "FULL" } else { "REDUCED" }), Setting::Effects),
                    (format!("KILL FREEZE  {}", on_off(settings.hit_stop)), Setting::HitStop),
                    (format!("FULLSCREEN  {}", on_off(settings.fullscreen)), Setting::Fullscreen),
                    (format!("VSYNC  {}", on_off(settings.vsync)), Setting::Vsync),
                ]),
                Screen::HudOptions => ("HUD AND MINIMAP", vec![
                    (format!("INTERFACE SIZE  {:.0}%", settings.ui_scale * 100.0), Setting::UiScale),
                    (format!("HUD SAFE AREA  {}%", settings.hud_inset), Setting::HudInset),
                    (format!("TEAM MARKERS  {}", if settings.blue_gold_markers { "BLUE / GOLD" } else { "STANDARD" }), Setting::MarkerPalette),
                    (format!("CROSSHAIR COLOR  {}", Settings::CROSSHAIRS[settings.crosshair as usize].0), Setting::Crosshair),
                    (format!("MINIMAP SIZE  {}", ["SMALL", "MEDIUM", "LARGE"][settings.minimap_size as usize]), Setting::MinimapSize),
                    (format!("MINIMAP ZOOM  {}", ["1X", "1.5X", "2X"][settings.minimap_zoom as usize]), Setting::MinimapZoom),
                    (format!("MINIMAP TOP  {}", if settings.minimap_heading { "PLAYER HEADING" } else { "NORTH" }), Setting::MinimapHeading),
                    (format!("COMPASS  {}", on_off(settings.compass)), Setting::Compass),
                    (format!("ARMS IN VIEW  {}", on_off(settings.view_arms)), Setting::ViewArms),
                    (format!("CONTROLS LIST  {}", on_off(settings.show_controls)), Setting::ShowControls),
                    (format!("FPS / PING  {}", on_off(settings.net_stats)), Setting::NetStats),
                ]),
                Screen::Accessibility => ("ACCESSIBILITY", vec![
                    (format!("CAMERA SHAKE  {:.0}%", settings.camera_shake * 100.0), Setting::CameraShake),
                    (format!("HEAD BOB  {:.0}%", settings.head_bob * 100.0), Setting::HeadBob),
                    (format!("FLASHBANG SCREEN  {}", if settings.dark_flashbangs { "DARK" } else { "LIGHT" }), Setting::DarkFlashbangs),
                    (format!("SOUND CAPTIONS  {}", on_off(settings.sound_captions)), Setting::SoundCaptions),
                    (format!("RAGDOLL EFFECTS  {}", if settings.reduced_debris { "REDUCED" } else { "FULL" }), Setting::ReducedDebris),
                ]),
                _ => unreachable!(),
            };
            let mut root = if *phase.get() == MatchPhase::Active { ui::root(&mut commands, 0.75) } else { ui::root_left(&mut commands, 0.0) };
            root.with_children(|root| {
                ui::label(root, title, 34.0, ui::TEXT);
                ui::settings_tabs(root, controls.gamepad, &screen);
                root.spawn(ui::panel(620.0)).with_children(|panel| {
                    for (label, setting) in rows {
                        let (name, value) = label.split_once("  ").unwrap_or((&label, ""));
                        ui::slim(panel, order, format!("{name:<21} < {} >", value.trim()), Act::Set(setting, 1), Some(Act::Set(setting, -1)), false, Val::Percent(100.0));
                    }
                    ui::explain_line(panel);
                });
                ui::footer(root, controls.gamepad, &[("LEFT / RIGHT", "D-PAD", "CHANGE")]);
                ui::back_button(root, order);
            });
        }
        Screen::Audio => {
            let mut root = if *phase.get() == MatchPhase::Active { ui::root(&mut commands, 0.75) } else { ui::root_left(&mut commands, 0.0) };
            root.with_children(|root| {
                ui::label(root, "AUDIO", 34.0, ui::TEXT);
                ui::settings_tabs(root, controls.gamepad, &screen);
                root.spawn(ui::panel(560.0)).with_children(|panel| {
                    for (label, gain, setting) in [
                        ("MASTER", settings.volume, Setting::Volume),
                        ("SOUND EFFECTS", settings.effects_volume, Setting::EffectsVolume),
                        ("AMBIENCE", settings.ambience_volume, Setting::AmbienceVolume),
                        ("MUSIC", settings.music_volume, Setting::MusicVolume),
                        ("ANNOUNCER", settings.announcer_volume, Setting::AnnouncerVolume),
                    ] {
                        ui::stepper(panel, order, format!("{label}   {:.0}%", gain * 100.0), Act::Set(setting, -1), Act::Set(setting, 1));
                    }
                    ui::stepper(panel, order, format!("DYNAMIC RANGE   {}", if settings.quiet_mix { "NIGHT" } else { "FULL" }),
                        Act::Set(Setting::DynamicRange, -1), Act::Set(Setting::DynamicRange, 1));
                    ui::explain_line(panel);
                });
                ui::footer(root, controls.gamepad, &[("LEFT / RIGHT", "D-PAD", "CHANGE")]);
                ui::back_button(root, order);
            });
        }
        Screen::WeaponHandling => {
            let in_match = *phase.get() == MatchPhase::Active;
            let mut root = if in_match { ui::root(&mut commands, 0.75) } else { ui::root_left(&mut commands, 0.0) };
            root.with_children(|root| {
                ui::label(root, "WEAPON HANDLING", 34.0, ui::TEXT);
                ui::settings_tabs(root, controls.gamepad, &screen);
                root.spawn(ui::panel(560.0)).with_children(|panel| {
                    let label = Settings::RELOAD_MODES[settings.reload_mode as usize].2;
                    ui::stepper(panel, order, format!("RELOAD             {label}"), Act::Set(Setting::ReloadMode, -1), Act::Set(Setting::ReloadMode, 1));
                    let help = match settings.reload_mode {
                        ReloadMode::OnEmpty => "RELOAD AS SOON AS THE MAGAZINE IS EMPTY.",
                        ReloadMode::OnTrigger => "PULL THE TRIGGER ON AN EMPTY MAGAZINE TO RELOAD.",
                        ReloadMode::Manual => "PRESS RELOAD TO REFILL THE MAGAZINE.",
                    };
                    ui::label(panel, help, 13.0, ui::DIM);
                    let swap = Setting::AutoSwap;
                    ui::stepper(panel, order, format!("AUTO SWITCH        {}", on_off(settings.auto_swap)), Act::Set(swap, -1), Act::Set(swap, 1));
                    ui::label(panel, "SWITCH WEAPONS WHEN BOTH MAGAZINE AND RESERVE ARE EMPTY.", 13.0, ui::DIM);
                });
                ui::footer(root, controls.gamepad, &[("LEFT / RIGHT", "D-PAD", "CHANGE")]);
                ui::back_button(root, order);
            });
        }
        Screen::Pause => {
            let net = match &*link {
                NetLink::Host(host) => format!("{} GUEST(S) CONNECTED\n{}", link.remote_guests(), crate::lobby::hosting_info(host)),
                NetLink::Client(_) => "CONNECTED TO A HOST - THE MATCH KEEPS RUNNING".into(),
                NetLink::None => "SOLO - TIME IS FROZEN".into(),
            };
            let versus = state.as_deref().is_some_and(|s| matches!(s.phase, Phase::Live | Phase::Lobby | Phase::Won));
            // The host ends a match for everyone: back to the same lobby.
            let host = !matches!(&*link, NetLink::Client(_));
            let end_versus = host && rules.as_deref().is_some_and(|r| r.pvp) && state.as_deref().is_some_and(|s| matches!(s.phase, Phase::Live | Phase::Won));
            let back_to_lobby = can_go_back_to_lobby(&modes, rules.as_deref(), &link);
            ui::root(&mut commands, 0.6).with_children(|root| {
                ui::label(root, "PAUSED", 34.0, ui::TEXT);
                root.spawn(ui::panel(420.0)).with_children(|panel| {
                    ui::button(panel, order, "BACK TO MATCH", Act::Back);
                    if versus && !rules.as_deref().is_some_and(|r| r.extract) {
                        ui::button(panel, order, "CHANGE CLASS", Act::Go(Screen::Loadout));
                    }
                    if rules.as_deref().is_none_or(|rules| !rules.ranked) {
                        ui::button(panel, order, if spectate.enabled { "STOP SPECTATING" } else { "SPECTATE" }, Act::ToggleSpectate);
                    }
                    ui::button(panel, order, "HOW TO PLAY", Act::Go(Screen::Help));
                    ui::button(panel, order, "SETTINGS", Act::Go(Screen::Settings));
                    if !local.is_empty() && !spectate.enabled {
                        ui::button(panel, order, "SELF-DESTRUCT (IF YOU ARE STUCK)", Act::SelfDestruct);
                    }
                    if end_versus || back_to_lobby {
                        ui::button(panel, order, "END MATCH - EVERYONE TO THE LOBBY", Act::Lobby(LobbyAction::EndMatch));
                    } else {
                        ui::button(panel, order, "DISCONNECT", Act::Leave);
                    }
                    if oz_shell::launched() {
                        ui::button(panel, order, oz_shell::quit_label(), Act::Quit);
                    }
                    ui::label(panel, net, 13.0, ui::DIM);
                });
                ui::footer(root, controls.gamepad, &[("F1", "", "HOW TO PLAY")]);
            });
        }
        Screen::GameOver if rules.as_deref().is_some_and(|r| r.extract) && state.as_deref().is_some_and(|s| s.extract.started) => {
            let state = state.as_deref().expect("extraction");
            let host = !matches!(&*link, NetLink::Client(_));
            let me = local.single().ok().map(|p| p.id);
            if let Some(content) = content.as_deref() {
                crate::extraction_hud::shop_screen(&mut commands, order, state, content, me, host, shop_tab.map_or(0, |t| t.0));
            }
        }
        Screen::GameOver => {
            let hunt = rules.as_deref().is_some_and(|r| r.hunt);
            let (headline, tint, summary) = match state.as_deref() {
                Some(state) if state.phase == Phase::Won && hunt => {
                    let kills: u16 = state.roster.iter().filter(|r| r.team == 0).map(|r| r.kills).sum();
                    if state.winner == 0 {
                        ("MAP CLEARED".to_string(), ui::GOOD, format!("{kills} HOSTILES DOWN   |   {} LIVES TO SPARE", state.lives))
                    } else {
                        ("MISSION FAILED".to_string(), ui::WARN, format!("{kills} HOSTILES DOWN   |   {} STILL STANDING", state.hostiles))
                    }
                }
                Some(state) if state.phase == Phase::Won && rules.as_deref().and_then(|r| r.custom.as_ref()).is_some_and(|v| v.tallied()) => crate::custom_hud::result(state, rules.as_deref().and_then(|r| r.custom.as_ref()), local.single().ok().map(|p| p.id)),
                Some(state) if state.phase == Phase::Won && state.winner < 2 && !state.roster.is_empty() => {
                    (format!("TEAM {} WINS", if state.winner == 0 { "TEAL" } else { "CORAL" }), ui::GOOD, format!("TEAL {}   |   CORAL {}", state.scores[0], state.scores[1]))
                }
                Some(state) if rules.as_deref().is_some_and(|r| r.horde) => {
                    let (headline, summary) = crate::zombies_hud::game_over(state);
                    (headline, ui::WARN, summary)
                }
                // Time ran out on level scores.
                Some(state) if state.phase == Phase::Won && !state.roster.is_empty() => ("DRAW".to_string(), ui::TEXT, format!("TEAL {}   |   CORAL {}", state.scores[0], state.scores[1])),
                Some(state) => ("THE LINE HAS FALLEN".to_string(), ui::WARN, format!("REACHED NIGHT {}   |   {} KILLS", state.day, state.kills)),
                None => (String::new(), ui::WARN, String::new()),
            };
            let versus = state.as_deref().is_some_and(|s| s.phase == Phase::Won);
            if versus && !hunt {
                let state = state.as_deref().expect("versus");
                let name = |id: u8| state.roster.iter().find(|r| r.id == id).map_or("?".to_string(), |r| r.name.clone());
                ui::root_left(&mut commands, 0.0).with_children(|root| {
                    root.spawn((
                        Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), padding: UiRect::all(Val::Px(16.0)), width: Val::Px(470.0), ..default() },
                        BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.85)),
                    ))
                    .with_children(|panel| {
                        ui::label(panel, headline, 38.0, tint);
                        ui::label(panel, summary, 18.0, ui::TEXT);
                        if let Some((id, title)) = killcam.best_play() {
                            // It plays behind this screen (see `killcam`).
                            ui::label(panel, format!("PLAY OF THE MATCH:  {}  -  {title}", name(id)), 15.0, ui::ACCENT);
                        }
                        ui::label(panel, "AWARDS", 20.0, ui::ACCENT);
                        let awards = killcam.awards();
                        if awards.is_empty() {
                            ui::label(panel, "NO AWARDS THIS TIME", 15.0, ui::DIM);
                        }
                        for (award, id, why) in awards {
                            panel.spawn(Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)), border: UiRect::left(Val::Px(3.0)), ..default() }).insert(BorderColor::all(ui::ACCENT)).with_children(|row| {
                                ui::label(row, format!("{award}   {}", name(id)), 17.0, ui::TEXT);
                                ui::label(row, why, 13.0, ui::DIM);
                            });
                        }
                        let seconds = state.timer.max(0.0).ceil();
                        ui::label(panel, format!("EVERYONE GOES BACK TO THE LOBBY IN {seconds}"), 15.0, ui::DIM);
                        if !matches!(&*link, NetLink::Client(_)) {
                            ui::button(panel, order, "BACK TO THE LOBBY NOW", Act::Lobby(LobbyAction::EndMatch));
                        } else {
                            ui::button(panel, order, "DISCONNECT", Act::Leave);
                        }
                    });
                    ui::back_button(root, order);
                });
            } else {
                ui::root(&mut commands, 0.7).with_children(|root| {
                    ui::label(root, headline, 40.0, tint);
                    ui::label(root, summary, 18.0, ui::TEXT);
                    // A co-op match from the lobby goes back to it too (see `versus::back_to_lobby`).
                    let coop_lobby = rules.as_deref().is_some_and(|r| !r.pvp) && has_lobby(&modes);
                    if versus || coop_lobby {
                        let seconds = state.as_deref().map_or(0.0, |s| if versus { s.timer } else { s.back_in }.max(0.0)).ceil();
                        ui::label(root, format!("EVERYONE GOES BACK TO THE LOBBY IN {seconds}"), 15.0, ui::DIM);
                    }
                    let host = !matches!(&*link, NetLink::Client(_));
                    root.spawn(ui::panel(420.0)).with_children(|panel| {
                        if host && (versus || coop_lobby) {
                            ui::button(panel, order, "BACK TO THE LOBBY NOW", Act::Lobby(LobbyAction::EndMatch));
                        } else {
                            ui::button(panel, order, "DISCONNECT", Act::Leave);
                        }
                        if !versus {
                            ui::button(panel, order, "KEEP WATCHING", Act::Go(Screen::None));
                        }
                    });
                    ui::back_button(root, order);
                });
            }
        }
        Screen::Lineup => {
            ui::root(&mut commands, 0.0).with_children(|root| {
                root.spawn(Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(24.0),
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|top| {
                    ui::label(top, "OPERATOR MODELS", 30.0, ui::TEXT);
                    ui::label(top, "IDLE  -  RUN  -  CROUCH  -  PRONE  -  AIM UP  -  RELOAD  -  DOWN", 14.0, ui::ACCENT);
                });
                root.spawn(Node { position_type: PositionType::Absolute, bottom: Val::Px(24.0), ..default() }).with_children(|bottom| {
                    ui::sized_button(bottom, order, "BACK", Act::Back, None, Val::Px(160.0));
                });
            });
        }
        Screen::None | Screen::Station { .. } | Screen::Field { .. } | Screen::Reforge | Screen::ModBench | Screen::Loadout | Screen::Lobby | Screen::Gunsmith { .. } | Screen::Controls | Screen::Name | Screen::Theater | Screen::Help | Screen::Props | Screen::Tune | Screen::Site | Screen::Maps(_) | Screen::Games | Screen::RuleBook | Screen::Share | Screen::Inbox => {}
    }
}

/// Picks what the showroom stage shows behind each screen.
fn choose_stage(screen: Res<Screen>, phase: Res<State<MatchPhase>>, state: Option<Res<MatchState>>, players: Query<(&Player, &Arsenal), With<LocalPlayer>>, mut stage: ResMut<crate::showroom::Stage>) {
    use crate::showroom::Stage;
    let in_match = *phase.get() == MatchPhase::Active;
    let me = players.single().ok();
    let team = me.map_or(0, |(p, _)| p.team);
    let wanted = match &*screen {
        // The gunsmith drives the stage itself (it previews parts).
        Screen::Gunsmith { .. } => return,
        Screen::Main | Screen::CustomSetup | Screen::Maps(ui::MapsFor::Build) | Screen::Help | Screen::Join if !in_match => Stage::Operator { team: 2, weapon: None },
        screen if screen.is_settings() && !in_match => Stage::Operator { team: 2, weapon: None },
        Screen::Lineup => Stage::Lineup,
        // (The screens opened from the lobby keep it behind them.)
        Screen::Lobby | Screen::Games | Screen::RuleBook | Screen::Share | Screen::Inbox | Screen::Maps(ui::MapsFor::Play) => {
            // Where everyone is alone, everyone who plays.
            let count = state.as_ref().map_or(1, |s| s.roster.iter().filter(|r| r.team == team || team >= oz_sim::custom::SOLO).count().max(1) as u8);
            Stage::Squad { team, count }
        }
        // The armory drives the stage itself (it previews what is under the cursor).
        Screen::Loadout => return,
        _ => Stage::Hidden,
    };
    if *stage != wanted {
        *stage = wanted;
    }
}

fn start_search(commands: &mut Commands, menu: &mut MenuState) {
    menu.found.clear();
    match oz_net::lan::Finder::start() {
        Ok(finder) => {
            commands.insert_resource(Search(finder));
            menu.searching = true;
        }
        Err(_) => menu.searching = false,
    }
}

/// Collects LAN replies while a search is running.
fn search_lan(mut commands: Commands, search: Option<ResMut<Search>>, mut menu: ResMut<MenuState>, mut dirty: ResMut<UiDirty>) {
    let Some(mut search) = search else { return };
    let running = search.0.poll();
    if search.0.found != menu.found {
        menu.found = search.0.found.clone();
        dirty.0 = true;
    }
    if !running {
        commands.remove_resource::<Search>();
        menu.searching = false;
        dirty.0 = true;
    }
}

/// The host (or a solo player) of a co-op match can take everyone back to the lobby.
fn can_go_back_to_lobby(modes: &Modes, rules: Option<&Rules>, link: &NetLink) -> bool {
    rules.is_some_and(|r| !r.pvp) && has_lobby(modes) && !matches!(link, NetLink::Client(_))
}

/// The main menu's GAME section, only for games with no lobby (no versus mode): the mode,
/// the map, the weather and the threat, chosen before starting.
fn game_section(panel: &mut bevy::ecs::hierarchy::ChildSpawnerCommands, order: &mut Order, menu: &MenuState, mode: &ModeDef) {
    use oz_core::worldgen::{Layout, Weather};
    ui::label(panel, "GAME", 14.0, ui::ACCENT);
    ui::stepper(panel, order, format!("MODE     <  {}  >", mode.name), Act::Mode(-1), Act::Mode(1));
    ui::label(panel, mode.blurb, 14.0, if mode.playable { ui::DIM } else { ui::WARN });
    ui::stepper(panel, order, format!("MAP      <  {}  >", Biome::ALL[menu.biome].look().title), Act::Biome(-1), Act::Biome(1));
    ui::label(panel, Biome::ALL[menu.biome].look().blurb, 14.0, ui::DIM);
    let weather = if menu.weather == 0 { "RANDOM".to_string() } else { Weather::ALL[(menu.weather - 1) % Weather::ALL.len()].name().to_string() };
    ui::stepper(panel, order, format!("WEATHER  <  {weather}  >"), Act::Weather(-1), Act::Weather(1));
    if mode.playable && (mode.rules)(0).horde {
        let layout = Layout::HORDE[menu.layout % Layout::HORDE.len()];
        ui::stepper(panel, order, format!("LAYOUT   <  {}  >", layout.title()), Act::Layout(-1), Act::Layout(1));
        ui::stepper(panel, order, format!("SQUAD    <  {}  >", menu.team_size), Act::TeamSize(-1), Act::TeamSize(1));
        ui::label(panel, "BOTS JOIN YOUR SQUAD FOR EVERY SEAT A HUMAN DOES NOT TAKE", 14.0, ui::DIM);
    }
    ui::stepper(panel, order, format!("THREAT   <  {}  >", THREATS[menu.threat].0), Act::Difficulty(-1), Act::Difficulty(1));
}
