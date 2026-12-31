//! Forge's screens: the shelves of props, one object's settings, the map menu and the list of
//! maps (which the main menu and the lobby open too).

use super::{Editor, ForgeAct, Knob, SNAPS, Sure, TURN_STEPS, files::{Library, Source}, fresh, overlay::describe};
use crate::{
    custom_ui::modes_at,
    hud::Notices,
    input::Controls,
    menu::{LobbyFirstMenu, MenuState},
    naming::{NameEdit, Naming},
    settings::Settings,
    share_ui::{ShareAct, Sharing},
    ui::{self, Act, ActEvent, FocusRequest, MapsFor, Order, Screen, UiDirty},
};
use bevy::{ecs::hierarchy::ChildSpawnerCommands, prelude::*};
use oz_core::{
    forge::{BUDGET, CANVASES, CHANNELS, Category, FULL_SIZE, ForgeMap, ForgeObject, NEUTRAL, POWERS, QUARTER, Role, SIZES, TIMERS, TURNS, canvas, catalogue},
    model::Paint,
    worldgen::Layout,
};
use oz_net::DEFAULT_PORT;
use oz_sim::{
    forge::{ForgeOrder, Forged},
    net,
    prelude::*,
    share::Creation,
    state::CustomOrder,
    versus::map_recipe,
};

/// Lines of a list before it goes on to another page.
const PAGE: usize = 11;

/// The worlds a new map can start on: the empty ones, then every town and set map.
pub fn bases() -> Vec<Layout> {
    let sizes = [Layout::ShipyardSmall, Layout::ShipyardLarge, Layout::TrainStationSmall, Layout::TrainStationLarge];
    CANVASES.into_iter().chain(Layout::VERSUS.into_iter().filter(|l| !sizes.contains(l))).collect()
}

fn blank(base: Layout) -> ForgeMap {
    let recipe = if oz_core::forge::is_canvas(base) {
        canvas(base)
    } else {
        let choice = (0..oz_sim::versus::MAPS).find(|c| oz_sim::versus::choice_layout(*c) == base).unwrap_or(0);
        map_recipe(choice, crate::menu::seed(), oz_core::worldgen::Biome::EmberAtoll)
    };
    ForgeMap::blank("UNTITLED", recipe).sane()
}

/// The page of the map list that is open.
#[derive(Resource, Default)]
pub struct ListPage(pub usize);

pub fn gives(object: &ForgeObject, content: &Content) -> String {
    let guns = oz_sim::loot::pad_guns(content);
    guns.get(object.value as usize % guns.len().max(1)).and_then(|i| content.weapons.get(*i as usize)).map_or("NOTHING".into(), |w| w.name.to_string())
}

/// The settings an object has, in the order they are shown.
fn knobs(object: &ForgeObject) -> Vec<Knob> {
    let Some(prop) = object.prop() else { return Vec::new() };
    let role = prop.role;
    let mut out = Vec::new();
    if role.has_team() {
        out.push(Knob::Team);
    }
    if role.has_channel() {
        out.push(Knob::Channel);
    }
    if role == Role::Weapon {
        out.push(Knob::Gives);
    }
    if role.has_timer() {
        out.push(Knob::Timer);
    }
    if role.has_power() {
        out.push(Knob::Power);
    }
    out.push(Knob::Paint);
    // (What does something has the size it works at.)
    if (ForgeObject { size: FULL_SIZE + 1, ..*object }).sane().is_some_and(|o| o.size != FULL_SIZE) {
        out.push(Knob::Size);
    }
    out.extend([Knob::Turn, Knob::Side, Knob::Height, Knob::Depth]);
    out
}

fn knob_name(knob: Knob, object: &ForgeObject) -> &'static str {
    match knob {
        Knob::Paint => "COLOR",
        Knob::Size => "SIZE",
        Knob::Turn => "TURNED",
        Knob::Team => "TEAM",
        Knob::Channel if object.prop().is_some_and(|p| p.role == Role::Checkpoint) => "GATE NUMBER",
        Knob::Channel => "CHANNEL",
        Knob::Gives => "GIVES",
        Knob::Power => "STRENGTH",
        Knob::Timer => "COMES BACK",
        Knob::Side => "EAST / WEST",
        Knob::Height => "UP / DOWN",
        Knob::Depth => "NORTH / SOUTH",
    }
}

fn paint_name(setting: u8) -> String {
    let Some(paint) = oz_core::forge::paint_of(setting) else { return "AS IT COMES".into() };
    let name = match paint {
        Paint::Leaf => "DARK GREEN",
        Paint::LeafLight => "LIGHT GREEN",
        Paint::Lino => "SEA GREEN",
        Paint::Glow => "WARM LIGHT",
        Paint::Spark => "PALE LIGHT",
        Paint::Red => "RED LIGHT",
        Paint::Green => "GREEN LIGHT",
        Paint::Blue => "BLUE LIGHT",
        Paint::Violet => "VIOLET LIGHT",
        Paint::Aether => "MINT LIGHT",
        Paint::White => "WHITE LIGHT",
        other => return format!("{other:?}").to_uppercase(),
    };
    name.into()
}

fn knob_value(knob: Knob, o: &ForgeObject, content: &Content) -> String {
    let p = o.position();
    match knob {
        Knob::Paint => paint_name(o.paint),
        Knob::Size => format!("{:.0}%", o.scale() * 100.0),
        Knob::Turn => format!("{} DEGREES", o.turn as u32 * 360 / TURNS as u32),
        Knob::Team => ["TEAL", "CORAL", "ANYONE"][o.team.min(NEUTRAL) as usize].into(),
        Knob::Channel if o.prop().is_some_and(|p| p.role == Role::Checkpoint) => format!("{}", o.channel + 1),
        Knob::Channel => format!("{}", o.channel),
        Knob::Gives => gives(o, content),
        Knob::Power => format!("{:.0}%", POWERS[(o.value as usize).min(POWERS.len() - 1)] * 100.0),
        Knob::Timer => match TIMERS[(o.timer as usize).min(TIMERS.len() - 1)] {
            0.0 => "ONCE A ROUND".into(),
            s => format!("AFTER {s:.0} S"),
        },
        Knob::Side => format!("{:.2} M", p.x),
        Knob::Height => format!("{:.2} M", p.y),
        Knob::Depth => format!("{:.2} M", p.z),
    }
}

/// An object with one setting moved a step.
fn tuned(o: &ForgeObject, knob: Knob, step: i8, snap: f32, guns: usize) -> ForgeObject {
    let mut out = *o;
    let wrap = |value: u8, count: usize| (value as i32 + step as i32).rem_euclid(count.max(1) as i32) as u8;
    match knob {
        Knob::Paint => out.paint = wrap(o.paint, Paint::ALL.len() + 1),
        // Ends are ends: past the largest is not the smallest.
        Knob::Size => out.size = (o.size as i8 + step).clamp(0, SIZES.len() as i8 - 1) as u8,
        Knob::Turn => {
            let by = if o.prop().is_some_and(|p| p.square) { QUARTER as i32 } else { 1 };
            out.turn = (o.turn as i32 + step as i32 * by).rem_euclid(TURNS as i32) as u8;
        }
        Knob::Team => out.team = wrap(o.team, NEUTRAL as usize + 1),
        Knob::Channel => out.channel = wrap(o.channel, CHANNELS as usize),
        Knob::Gives => out.value = wrap(o.value, guns),
        Knob::Power => out.value = (o.value as i8 + step).clamp(0, POWERS.len() as i8 - 1) as u8,
        Knob::Timer => out.timer = wrap(o.timer, TIMERS.len()),
        Knob::Side | Knob::Height | Knob::Depth => {
            let axis = match knob {
                Knob::Side => Vec3::X,
                Knob::Height => Vec3::Y,
                _ => Vec3::Z,
            };
            out.place(o.position() + axis * snap * step as f32);
        }
    }
    out
}

/// What every button on these screens does.
#[allow(clippy::too_many_arguments)]
pub fn actions(
    mut events: MessageReader<ActEvent>,
    mut screen: ResMut<Screen>,
    mut editor: ResMut<Editor>,
    mut library: ResMut<Library>,
    mut dirty: ResMut<UiDirty>,
    mut notices: ResMut<Notices>,
    mut naming: ResMut<NameEdit>,
    (mut page, mut request): (ResMut<ListPage>, ResMut<FocusRequest>),
    (modes, settings, lobby_first): (Res<Modes>, Res<Settings>, Option<Res<LobbyFirstMenu>>),
    mut pending: ResMut<PendingMatch>,
    mut menu: ResMut<MenuState>,
    (forged, content): (Option<Res<Forged>>, Option<Res<Content>>),
    local: Query<&Player, With<LocalPlayer>>,
    observer: Option<Res<LocalObserver>>,
    mut orders: MessageWriter<CommandEvent>,
) {
    let me = local.single().ok().map(|p| p.id).or_else(|| observer.as_ref().map(|o| o.0.id)).unwrap_or(0);
    let mut send = |command: PlayerCommand| {
        orders.write(CommandEvent { player: me, command });
    };
    // A name was typed for the map.
    if let Some(name) = naming.finished(Naming::Map)
        && let Some(forged) = &forged
    {
        send(PlayerCommand::Forge(ForgeOrder::Rename(name.clone())));
        dirty.0 = true;
        if naming.save {
            let map = ForgeMap { name, ..forged.map.clone() };
            save(&map, &mut editor, &mut library, &mut notices);
        }
    }
    for ActEvent(act) in events.read() {
        let act = match act {
            Act::Back => {
                match *screen {
                    Screen::Props | Screen::Tune | Screen::Site => *screen = Screen::None,
                    Screen::Maps(MapsFor::Build) => *screen = Screen::Main,
                    Screen::Maps(MapsFor::Play) => {
                        *screen = Screen::Lobby;
                        request.0 = Some(Act::Go(Screen::Maps(MapsFor::Play)));
                    }
                    Screen::Maps(MapsFor::Swap) => {
                        *screen = Screen::Site;
                        request.0 = Some(Act::Go(Screen::Maps(MapsFor::Swap)));
                    }
                    _ => continue,
                }
                editor.sure = None;
                dirty.0 = true;
                continue;
            }
            Act::Tab(step) if *screen == Screen::Props => {
                editor.shelf = (editor.shelf as i32 + step).rem_euclid(Category::ALL.len() as i32) as usize;
                request.0 = Some(Act::Forge(ForgeAct::Shelf(editor.shelf as u8)));
                dirty.0 = true;
                continue;
            }
            Act::Go(Screen::Maps(_)) => {
                library.refresh();
                page.0 = 0;
                continue;
            }
            Act::Tab(step) if matches!(*screen, Screen::Maps(_)) => {
                let pages = library.maps.len().div_ceil(PAGE).max(1);
                page.0 = (page.0 as i32 + step).rem_euclid(pages as i32) as usize;
                dirty.0 = true;
                continue;
            }
            Act::Forge(act) => act,
            _ => continue,
        };
        dirty.0 = true;
        let sure = editor.sure.take();
        match act {
            ForgeAct::Shelf(shelf) => editor.shelf = *shelf as usize % Category::ALL.len(),
            ForgeAct::Pick(kind) => {
                // Another of the same keeps its settings; a new kind starts as it comes.
                let object = if editor.brush.kind == *kind { editor.brush } else { fresh(*kind) };
                editor.brush = object;
                editor.hold_new(vec![object]);
                *screen = Screen::None;
            }
            ForgeAct::Tune(knob, step) => {
                let (Some(forged), Some(content)) = (&forged, &content) else { continue };
                let guns = oz_sim::loot::pad_guns(content).len();
                let snap = SNAPS[editor.snap];
                let objects: Vec<ForgeObject> = editor.tuning.iter().filter_map(|id| forged.map.get(*id)).map(|o| tuned(o, *knob, *step, snap, guns)).collect();
                if let [one] = objects[..] {
                    editor.brush = one;
                }
                send(PlayerCommand::Forge(ForgeOrder::Change(objects)));
            }
            ForgeAct::Copy | ForgeAct::Move => {
                let Some(forged) = &forged else { continue };
                let objects: Vec<ForgeObject> = editor.tuning.iter().filter_map(|id| forged.map.get(*id)).copied().collect();
                if objects.is_empty() {
                    continue;
                }
                editor.hold_new(objects);
                if *act == ForgeAct::Move {
                    editor.hold_moving();
                }
                *screen = Screen::None;
            }
            ForgeAct::Delete => {
                send(PlayerCommand::Forge(ForgeOrder::Remove(std::mem::take(&mut editor.tuning))));
                editor.marked.clear();
                *screen = Screen::None;
            }
            ForgeAct::Unmark => {
                editor.marked.clear();
                *screen = Screen::None;
            }
            ForgeAct::Snap(step) => editor.snap = (editor.snap as i32 + *step as i32).rem_euclid(SNAPS.len() as i32) as usize,
            ForgeAct::TurnStep(step) => editor.turn_step = (editor.turn_step as i32 + *step as i32).rem_euclid(TURN_STEPS.len() as i32) as usize,
            ForgeAct::Undo => send(PlayerCommand::Forge(ForgeOrder::Undo)),
            ForgeAct::Redo => send(PlayerCommand::Forge(ForgeOrder::Redo)),
            ForgeAct::Clear if sure == Some(Sure::Clear) => {
                if let Some(forged) = &forged {
                    super::files::keep_last(&forged.map);
                }
                send(PlayerCommand::Forge(ForgeOrder::Clear));
            }
            ForgeAct::Clear => editor.sure = Some(Sure::Clear),
            ForgeAct::Save => {
                let Some(forged) = &forged else { continue };
                if forged.map.name == "UNTITLED" {
                    naming.begin(Naming::Map, "", &mut screen);
                    naming.save = true;
                } else if library.has_map(&forged.map.name) && editor.saved_as.as_ref() != Some(&forged.map.name) && sure != Some(Sure::Replace) {
                    editor.sure = Some(Sure::Replace);
                } else {
                    save(&forged.map, &mut editor, &mut library, &mut notices);
                }
            }
            ForgeAct::Rename => {
                let Some(forged) = &forged else { continue };
                let now = if forged.map.name == "UNTITLED" { "" } else { &forged.map.name };
                naming.begin(Naming::Map, now, &mut screen);
            }
            ForgeAct::Play => {
                if let Some(forged) = &forged {
                    super::files::keep_last(&forged.map);
                }
                send(PlayerCommand::Custom(CustomOrder::Play));
            }
            ForgeAct::Online => editor.online = !editor.online,
            ForgeAct::New(index) => {
                let bases = bases();
                let Some(base) = bases.get(*index as usize) else { continue };
                let map = blank(*base);
                match *screen {
                    Screen::Maps(MapsFor::Build) => start(map, editor.online, &modes, &settings, lobby_first.is_some(), &mut pending, &mut menu),
                    Screen::Maps(MapsFor::Swap) => {
                        if let Some(forged) = &forged {
                            super::files::keep_last(&forged.map);
                        }
                        send(PlayerCommand::Custom(CustomOrder::Map(Some(map))));
                    }
                    _ => {}
                }
            }
            ForgeAct::Open(index) => {
                let Some(saved) = library.maps.get(*index as usize) else { continue };
                let map = saved.map.clone();
                match *screen {
                    Screen::Maps(MapsFor::Build) => start(map, editor.online, &modes, &settings, lobby_first.is_some(), &mut pending, &mut menu),
                    Screen::Maps(MapsFor::Play) => {
                        send(PlayerCommand::Custom(CustomOrder::Bring(Creation::map(map))));
                        *screen = Screen::Lobby;
                        request.0 = Some(Act::Go(Screen::Maps(MapsFor::Play)));
                    }
                    Screen::Maps(MapsFor::Swap) => {
                        if let Some(forged) = &forged {
                            super::files::keep_last(&forged.map);
                        }
                        send(PlayerCommand::Custom(CustomOrder::Map(Some(map))));
                    }
                    _ => {}
                }
            }
            ForgeAct::NoMap => {
                send(PlayerCommand::Custom(CustomOrder::Map(None)));
                *screen = Screen::Lobby;
                request.0 = Some(Act::Go(Screen::Maps(MapsFor::Play)));
            }
            ForgeAct::Edit => send(PlayerCommand::Custom(CustomOrder::Edit)),
        }
    }
}

fn save(map: &ForgeMap, editor: &mut Editor, library: &mut Library, notices: &mut Notices) {
    match library.save_map(map) {
        Ok(()) => {
            editor.unsaved = false;
            editor.saved_as = Some(map.name.clone());
            notices.push(format!("SAVED AS {}", map.name));
        }
        Err(error) => notices.push(format!("COULD NOT SAVE: {error}").to_uppercase()),
    }
}

/// From the main menu straight into Forge.
fn start(map: ForgeMap, online: bool, modes: &Modes, settings: &Settings, all_modes: bool, pending: &mut PendingMatch, menu: &mut MenuState) {
    let Some(at) = modes_at(modes, true) else { return };
    let mut rules = (modes.0[at].rules)(map.recipe.seed);
    rules.mode = at as u8;
    rules.lobby_all_modes = all_modes;
    rules.recipe = map.recipe;
    rules.forge = Some(std::sync::Arc::new(map));
    if online {
        match net::host_setup(rules, settings.callsign.clone(), &format!("0.0.0.0:{DEFAULT_PORT}"), false) {
            Ok(setup) => pending.0 = Some(setup),
            Err(error) => menu.status = format!("COULD NOT HOST ON PORT {DEFAULT_PORT}: {error}"),
        }
    } else {
        pending.0 = Some(MatchSetup::offline(rules, settings.callsign.clone()));
    }
}

fn box_at(root: &mut ChildSpawnerCommands, top: f32, left: Option<f32>, right: Option<f32>, width: f32, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(top),
            left: left.map_or(Val::Auto, Val::Px),
            right: right.map_or(Val::Auto, Val::Px),
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            padding: UiRect::all(Val::Px(12.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.82)),
    ))
    .with_children(build);
}

fn title(root: &mut ChildSpawnerCommands, text: impl Into<String>, note: impl Into<String>) {
    let (text, note) = (text.into(), note.into());
    root.spawn(Node { position_type: PositionType::Absolute, top: Val::Px(14.0), left: Val::Px(24.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|top| {
        ui::label(top, text, 30.0, ui::TEXT);
        ui::label(top, note, 14.0, ui::ACCENT);
    });
}

fn foot(root: &mut ChildSpawnerCommands, text: String) {
    root.spawn(Node { position_type: PositionType::Absolute, bottom: Val::Px(10.0), left: Val::Px(24.0), ..default() }).with_children(|line| ui::label(line, text, 13.0, ui::TEXT));
}

const HALF: Val = Val::Percent(49.2);

pub fn build_props(mut commands: Commands, dirty: Res<UiDirty>, screen: Res<Screen>, editor: Res<Editor>, forged: Option<Res<Forged>>, controls: Res<Controls>, mut request: ResMut<FocusRequest>) {
    let (Screen::Props, true, Some(forged)) = (&*screen, dirty.0, forged) else { return };
    let mut order = Order::default();
    let order = &mut order;
    let shelf = Category::ALL[editor.shelf % Category::ALL.len()];
    let kinds: Vec<(u16, &oz_core::forge::Prop)> = catalogue().iter().enumerate().filter(|(_, p)| p.category == shelf).map(|(i, p)| (i as u16, p)).collect();
    if request.0.is_none() || request.0 == Some(Act::Forge(ForgeAct::Shelf(editor.shelf as u8))) {
        let here = kinds.iter().find(|(k, _)| *k == editor.brush.kind).or(kinds.first());
        request.0 = here.map(|(k, _)| Act::Forge(ForgeAct::Pick(*k)));
    }
    ui::root(&mut commands, 0.35).with_children(|root| {
        let left = BUDGET.saturating_sub(forged.map.spent());
        title(root, "PROPS", format!("{} KINDS    BUDGET LEFT {left}", catalogue().len()));
        root.spawn(Node { position_type: PositionType::Absolute, top: Val::Px(76.0), left: Val::Px(24.0), right: Val::Px(24.0), column_gap: Val::Px(5.0), ..default() }).with_children(|tabs| {
            for (i, category) in Category::ALL.into_iter().enumerate() {
                ui::slim_at(tabs, order, category.title(), Act::Forge(ForgeAct::Shelf(i as u8)), None, i == editor.shelf, Val::Percent(100.0 / Category::ALL.len() as f32 - 0.2), Some(IVec2::new(i as i32, 0)));
            }
        });
        box_at(root, 122.0, Some(24.0), None, 760.0, |list| {
            for (row, pair) in kinds.chunks(2).enumerate() {
                list.spawn(Node { column_gap: Val::Percent(1.6), ..default() }).with_children(|line| {
                    for (col, (kind, prop)) in pair.iter().enumerate() {
                        let text = format!("{}   ({})", prop.name, prop.cost);
                        // (There are a dozen tabs, and the list is two wide: its cells sit under the outer tabs.)
                        ui::slim_at(line, order, text, Act::Forge(ForgeAct::Pick(*kind)), None, *kind == editor.brush.kind, HALF, Some(IVec2::new(col as i32 * 5, row as i32 + 1)));
                    }
                });
            }
        });
        let hint = if controls.gamepad {
            format!("({}) TAKE IT    ({} / {}) OTHER SHELVES    ({}) BACK", controls.menu_pad(GamepadButton::South), controls.menu_pad(GamepadButton::LeftTrigger), controls.menu_pad(GamepadButton::RightTrigger), controls.menu_pad(GamepadButton::East))
        } else {
            "CLICK OR ENTER: TAKE IT    PAGE UP / PAGE DOWN: OTHER SHELVES    ESC OR RIGHT CLICK: BACK    THE NUMBER IS WHAT IT COSTS".into()
        };
        foot(root, hint);
    });
}

pub fn build_tune(mut commands: Commands, dirty: Res<UiDirty>, mut screen: ResMut<Screen>, editor: Res<Editor>, forged: Option<Res<Forged>>, content: Option<Res<Content>>, controls: Res<Controls>) {
    let (Screen::Tune, true, Some(forged), Some(content)) = (&*screen, dirty.0, forged, content) else { return };
    let objects: Vec<&ForgeObject> = editor.tuning.iter().filter_map(|id| forged.map.get(*id)).collect();
    let Some(first) = objects.first() else {
        // Someone deleted it while its settings were open.
        *screen = Screen::None;
        return;
    };
    let mut order = Order::default();
    let order = &mut order;
    ui::root(&mut commands, 0.0).with_children(|root| {
        let name = if objects.len() == 1 { describe(first, &content) } else { format!("{} OBJECTS", objects.len()) };
        title(root, "SETTINGS", name);
        box_at(root, 84.0, Some(24.0), None, 420.0, |list| {
            for knob in knobs(first) {
                // Only what all of them have.
                if !objects.iter().all(|o| knobs(o).contains(&knob)) {
                    continue;
                }
                let text = format!("{:<14}<  {}  >", knob_name(knob, first), knob_value(knob, first, &content));
                ui::slim(list, order, text, Act::Forge(ForgeAct::Tune(knob, 1)), Some(Act::Forge(ForgeAct::Tune(knob, -1))), false, Val::Percent(100.0));
            }
            ui::label(list, format!("MOVES IN STEPS OF THE GRID: {} M", SNAPS[editor.snap]), 12.0, ui::DIM);
            for (text, act) in [("MOVE", ForgeAct::Move), ("COPY", ForgeAct::Copy), ("UNDO", ForgeAct::Undo), ("DELETE", ForgeAct::Delete)] {
                ui::slim(list, order, text, Act::Forge(act), None, false, Val::Percent(100.0));
            }
            if !editor.marked.is_empty() {
                ui::slim(list, order, "UNMARK ALL", Act::Forge(ForgeAct::Unmark), None, false, Val::Percent(100.0));
            }
            ui::slim(list, order, "DONE", Act::Back, None, false, Val::Percent(100.0));
        });
        let hint = if controls.gamepad { format!("({0}) ON A SETTING, THEN LEFT / RIGHT    ({1}) DONE", controls.menu_pad(GamepadButton::South), controls.menu_pad(GamepadButton::East)) } else { "CLICK  <  >  OR USE THE WHEEL OVER A SETTING    ESC OR RIGHT CLICK: DONE".into() };
        foot(root, hint);
    });
}

#[allow(clippy::too_many_arguments)]
pub fn build_site(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    editor: Res<Editor>,
    forged: Option<Res<Forged>>,
    state: Option<Res<MatchState>>,
    link: Res<NetLink>,
    controls: Res<Controls>,
    (copied, sharing): (Res<crate::lobby::Copied>, Res<Sharing>),
) {
    let (Screen::Site, true, Some(forged), Some(state)) = (&*screen, dirty.0, forged, state) else { return };
    let host = !matches!(&*link, NetLink::Client(_));
    let mut order = Order::default();
    let order = &mut order;
    let full = Val::Percent(100.0);
    ui::root(&mut commands, 0.45).with_children(|root| {
        title(root, forged.map.name.clone(), format!("{} OBJECTS    BUDGET {} / {BUDGET}    ON {}", forged.map.objects.len(), forged.map.spent(), forged.map.recipe.layout.title()));
        box_at(root, 84.0, Some(24.0), None, 440.0, |list| {
            let mut item = |list: &mut ChildSpawnerCommands, text: &str, act: Act| ui::slim(list, order, text, act, None, false, full);
            item(list, "BACK TO BUILDING", Act::Back);
            if host {
                item(list, "PLAY THIS MAP", Act::Forge(ForgeAct::Play));
            }
            item(list, if editor.sure == Some(Sure::Replace) { "THAT NAME IS TAKEN: PRESS AGAIN TO REPLACE IT" } else { "SAVE" }, Act::Forge(ForgeAct::Save));
            item(list, "NAME", Act::Forge(ForgeAct::Rename));
            if host {
                item(list, "OPEN ANOTHER MAP", Act::Go(Screen::Maps(MapsFor::Swap)));
            }
            // Two to a line, so the whole menu fits a 720-line screen.
            let two = |list: &mut ChildSpawnerCommands, order: &mut Order, left: (&str, Act), right: (&str, Act)| {
                list.spawn(Node { column_gap: Val::Percent(1.6), ..default() }).with_children(|line| {
                    for (text, act) in [left, right] {
                        ui::slim(line, order, text, act, None, false, HALF);
                    }
                });
            };
            let share = Act::Share(ShareAct::Picked);
            if sharing.sent.is_empty() {
                ui::slim(list, order, "SEND OR COPY THIS MAP", share, None, false, full);
            } else {
                two(list, order, ("SEND OR COPY", share), (&format!("FROM FRIENDS ({})", sharing.sent.len()), Act::Share(ShareAct::Inbox)));
            }
            two(list, order, ("UNDO", Act::Forge(ForgeAct::Undo)), ("REDO", Act::Forge(ForgeAct::Redo)));
            let mut item = |list: &mut ChildSpawnerCommands, text: &str, act: Act| ui::slim(list, order, text, act, None, false, full);
            if host {
                item(list, if editor.sure == Some(Sure::Clear) { "PRESS AGAIN TO REMOVE EVERYTHING" } else { "REMOVE EVERYTHING" }, Act::Forge(ForgeAct::Clear));
            }
            let mut value = |list: &mut ChildSpawnerCommands, name: &str, shown: String, right: Act, left: Act| ui::slim(list, order, format!("{name:<13}<  {shown}  >"), right, Some(left), false, full);
            value(list, "GRID", format!("{} M", SNAPS[editor.snap]), Act::Forge(ForgeAct::Snap(1)), Act::Forge(ForgeAct::Snap(-1)));
            value(list, "TURN BY", format!("{} DEGREES", TURN_STEPS[editor.turn_step] as u32 * 360 / TURNS as u32), Act::Forge(ForgeAct::TurnStep(1)), Act::Forge(ForgeAct::TurnStep(-1)));
            if host {
                let time = state.time_mode.name();
                let weather = state.weather_mode.name();
                value(list, "TIME OF DAY", time.into(), Act::Lobby(LobbyAction::TimeOfDay(1)), Act::Lobby(LobbyAction::TimeOfDay(-1)));
                value(list, "WEATHER", weather.into(), Act::Lobby(LobbyAction::Weather(1)), Act::Lobby(LobbyAction::Weather(-1)));
            }
            let mut item = |list: &mut ChildSpawnerCommands, text: &str, act: Act| ui::slim(list, order, text, act, None, false, full);
            item(list, "SETTINGS", Act::Go(Screen::Settings));
            item(list, if host { "LEAVE FORGE" } else { "DISCONNECT" }, Act::Leave);
        });
        box_at(root, 84.0, None, Some(24.0), 480.0, |side| {
            if let Some(code) = crate::lobby::lobby_code(&link) {
                let (hint, tint) = crate::lobby::copy_hint(&copied);
                ui::code_button(side, order, Act::CopyCode, "BUILD TOGETHER: LOBBY CODE", &crate::lobby::spaced_code(&code), hint, tint, full, IVec2::new(1, 0));
            }
            ui::label(side, "WHAT THE MAP HAS", 14.0, ui::ACCENT);
            let count = |role| forged.map.with_role(role).count();
            for (text, role) in [("SPAWN POINTS", Role::Spawn), ("FLAG STANDS", Role::Flag), ("HILLS", Role::Hill), ("CORE STANDS", Role::Core), ("RACE GATES", Role::Checkpoint), ("BOMB SITES", Role::BombSite), ("WEAPON PADS", Role::Weapon)] {
                ui::label(side, format!("{text:<16}{}", count(role)), 15.0, if count(role) > 0 { ui::TEXT } else { ui::DIM });
            }
            let parked = forged.map.objects.iter().filter(|o| matches!(o.prop().map(|p| p.role), Some(Role::Vehicle(_)))).count();
            ui::label(side, format!("{:<16}{parked}", "VEHICLES"), 15.0, if parked > 0 { ui::TEXT } else { ui::DIM });
            let advice = forged.map.advice();
            if !advice.is_empty() {
                ui::label(side, "STILL TO DO", 14.0, ui::WARN);
                for line in advice.into_iter().take(5) {
                    ui::label(side, line, 14.0, ui::TEXT);
                }
            }
            ui::label(side, "GAMES WITHOUT THEIR OWN PLACES STILL WORK: THEY PICK SPOTS THEMSELVES.", 12.0, ui::DIM);
            if editor.unsaved {
                ui::label(side, "NOT SAVED YET. IF YOU LEAVE, IT IS KEPT AS LAST SESSION.", 13.0, ui::WARN);
            }
        });
        let hint = if controls.gamepad { format!("({}) SELECT    ({}) BACK TO BUILDING", controls.menu_pad(GamepadButton::South), controls.menu_pad(GamepadButton::East)) } else { "ESC OR RIGHT CLICK: BACK TO BUILDING".into() };
        foot(root, hint);
    });
}

#[allow(clippy::too_many_arguments)]
pub fn build_maps(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    editor: Res<Editor>,
    library: Res<Library>,
    (page, sharing, role): (Res<ListPage>, Res<Sharing>, Res<NetRole>),
    (focused, mut request): (Res<ui::Focused>, ResMut<FocusRequest>),
    controls: Res<Controls>,
    menu: Res<MenuState>,
    (rules, state): (Option<Res<Rules>>, Option<Res<MatchState>>),
    phase: Res<State<MatchPhase>>,
) {
    let (Screen::Maps(what), true) = (&*screen, dirty.0) else { return };
    // The cursor starts on the maps: that is what the list was opened for.
    if *what == MapsFor::Play && request.0.is_none() && !matches!(focused.0, Some(Act::Forge(_) | Act::Share(_))) {
        request.0 = Some(Act::Forge(ForgeAct::Open((page.0 * PAGE) as u16)));
    }
    let mut order = Order::default();
    let order = &mut order;
    let full = Val::Percent(100.0);
    let dim = if *phase.get() == MatchPhase::Active { 0.7 } else { 0.55 };
    ui::root(&mut commands, dim).with_children(|root| {
        let (head, note) = match what {
            MapsFor::Build => ("FORGE", "BUILD A MAP, ALONE OR WITH FRIENDS, AND PLAY ON IT."),
            MapsFor::Play => ("FORGED MAPS", "PICK THE MAP TO PLAY ON."),
            MapsFor::Swap => ("OPEN A MAP", "THE MAP YOU ARE ON IS KEPT AS LAST SESSION."),
        };
        title(root, head, note);
        box_at(root, 84.0, Some(24.0), None, 400.0, |list| {
            match what {
                MapsFor::Build => {
                    ui::slim(list, order, format!("FRIENDS CAN JOIN   <  {}  >", if editor.online { "YES" } else { "NO" }), Act::Forge(ForgeAct::Online), Some(Act::Forge(ForgeAct::Online)), false, full);
                }
                MapsFor::Play => {
                    let forged = rules.as_deref().zip(state.as_deref()).is_some_and(|(r, s)| s.selected_rules(r).forge.is_some());
                    let host = *role != NetRole::Client;
                    if forged && host {
                        ui::slim(list, order, "PLAY ON THE GAME'S OWN MAPS", Act::Forge(ForgeAct::NoMap), None, false, full);
                    }
                    if host {
                        ui::slim(list, order, if forged { "EDIT THIS MAP IN FORGE" } else { "BUILD ON THIS MAP IN FORGE" }, Act::Forge(ForgeAct::Edit), None, false, full);
                    }
                }
                MapsFor::Swap => {}
            }
            if *what != MapsFor::Play {
                // Empty places on lines of their own, the game's maps two to a line.
                let bases = bases();
                let mut lines = |heading: &str, from: usize, to: usize, across: usize| {
                    ui::label(list, heading, 14.0, ui::ACCENT);
                    let all: Vec<usize> = (from..to).collect();
                    for some in all.chunks(across) {
                        list.spawn(Node { column_gap: Val::Percent(1.0), ..default() }).with_children(|line| {
                            for i in some {
                                ui::slim(line, order, bases[*i].title(), Act::Forge(ForgeAct::New(*i as u8)), None, false, if across == 1 { full } else { Val::Percent(49.5) });
                            }
                        });
                    }
                };
                lines("A NEW MAP ON", 0, CANVASES.len(), 1);
                lines("OR WITH A MAP TO CHANGE", CANVASES.len(), bases.len(), 2);
            }
            if !menu.status.is_empty() {
                ui::label(list, menu.status.clone(), 13.0, ui::WARN);
            }
            if !sharing.note.is_empty() {
                ui::label(list, sharing.note.clone(), 13.0, ui::WARN);
            }
            if !sharing.sent.is_empty() {
                ui::slim(list, order, sharing.inbox_label(), Act::Share(ShareAct::Inbox), None, false, full);
            }
            ui::slim(list, order, "PASTE A CODE", Act::Share(ShareAct::Paste), None, false, full);
            ui::slim(list, order, "BACK", Act::Back, None, false, full);
        });
        box_at(root, 84.0, Some(448.0), None, 800.0, |list| {
            let pages = library.maps.len().div_ceil(PAGE).max(1);
            let page = page.0.min(pages - 1);
            ui::label(list, "SAVED AND READY-MADE MAPS", 14.0, ui::ACCENT);
            for (i, saved) in library.maps.iter().enumerate().skip(page * PAGE).take(PAGE) {
                let map = &saved.map;
                let from = match saved.from {
                    Source::LastTime => "LAST SESSION",
                    Source::Mine => "YOURS",
                    Source::Starter => "READY-MADE",
                };
                list.spawn(Node { column_gap: Val::Percent(1.0), ..default() }).with_children(|line| {
                    let text = format!("{}   -   {from}   {} OBJECTS   {}", map.name, map.objects.len(), map.recipe.layout.title());
                    ui::slim(line, order, text, Act::Forge(ForgeAct::Open(i as u16)), None, false, Val::Percent(84.0));
                    ui::slim(line, order, "MORE", Act::Share(ShareAct::Map(i as u16)), None, false, Val::Percent(15.0));
                });
            }
            if pages > 1 {
                ui::slim(list, order, format!("PAGE   <  {} OF {pages}  >", page + 1), Act::Tab(1), Some(Act::Tab(-1)), false, full);
            }
            ui::label(list, "MORE: SEND A MAP TO FRIENDS, COPY IT AS A CODE, DELETE IT.", 12.0, ui::DIM);
        });
        let hint = if controls.gamepad { format!("({}) OPEN    ({}) BACK", controls.menu_pad(GamepadButton::South), controls.menu_pad(GamepadButton::East)) } else { "CLICK OR ENTER: OPEN    ESC OR RIGHT CLICK: BACK".into() };
        foot(root, hint);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_prop_can_be_set_and_named() {
        for kind in 0..catalogue().len() as u16 {
            let object = ForgeObject::new(kind, Vec3::ZERO);
            let knobs = knobs(&object);
            assert!(knobs.contains(&Knob::Paint) && knobs.contains(&Knob::Turn));
            for knob in knobs {
                assert!(knob_name(knob, &object).len() < 14, "{}", knob_name(knob, &object));
                for step in [-1, 1] {
                    let out = tuned(&object, knob, step, 0.5, 9);
                    assert!(out.sane().is_some());
                    // Every setting shown does something, one way or the other.
                    let either = [-1, 1].iter().any(|s| tuned(&object, knob, *s, 0.5, 9).sane() != object.sane());
                    assert!(either, "{knob:?} on {}", catalogue()[kind as usize].name);
                }
            }
        }
        for setting in 0..=Paint::ALL.len() as u8 {
            assert!(!paint_name(setting).is_empty());
        }
        // Every shelf fits on the screen: two columns of at most this many rows.
        for shelf in Category::ALL {
            let n = catalogue().iter().filter(|p| p.category == shelf).count();
            assert!(n.div_ceil(2) <= 16, "{shelf:?}: {n}");
        }
    }
}
