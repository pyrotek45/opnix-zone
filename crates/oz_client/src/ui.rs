//! A tiny widget kit: panels, labels and buttons that work the same with a
//! mouse, a keyboard or a gamepad.
//!
//! Screens are rebuilt from scratch whenever [`Screen`] changes or
//! [`UiDirty`] is set, which keeps every screen a plain function of state.
//! Buttons carry an [`Act`]; activating one (click, Enter, or A) emits an
//! [`ActEvent`] that the owning module handles.

use crate::{ClientSet, fx::PlaySfx, input::Controls};
use bevy::{ecs::hierarchy::ChildSpawnerCommands, prelude::*};
use oz_sim::prelude::*;
use oz_sim::state::LobbyAction;

pub const TEXT: Color = Color::srgb(1.0, 0.92, 0.72);
pub const DIM: Color = Color::srgb(0.62, 0.69, 0.68);
pub const ACCENT: Color = Color::srgb(0.45, 0.88, 0.95);
pub const WARN: Color = Color::srgb(1.0, 0.50, 0.41);
pub const GOOD: Color = Color::srgb(0.55, 1.0, 0.65);
const PANEL: Color = Color::srgba(0.025, 0.05, 0.075, 0.95);
const BUTTON: Color = Color::srgba(0.08, 0.13, 0.17, 0.95);
const BUTTON_FOCUS: Color = Color::srgb(0.18, 0.24, 0.20);
const BORDER: Color = Color::srgb(0.30, 0.40, 0.42);
const BUTTON_EDIT: Color = Color::srgb(0.16, 0.34, 0.22);
const BORDER_FOCUS: Color = Color::srgb(1.0, 0.80, 0.40);

/// Something to press.
#[derive(Component)]
#[require(Node, Interaction, bevy::ui::FocusPolicy::Block)]
pub struct Button;

/// Which full-screen UI is open. `None` means "playing".
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum Screen {
    #[default]
    Main,
    /// How to play (see `help`).
    Help,
    Join,
    Settings,
    Display,
    Aim,
    HudOptions,
    Audio,
    Accessibility,
    WeaponHandling,
    /// Key bindings.
    Controls,
    None,
    Pause,
    Station {
        kind: u16,
        page: usize,
    },
    Reforge,
    /// Horde: the mod bench (fit and level up mods on the gun in hand).
    ModBench,
    /// Battlefield: build, buy, and the map to deploy from (see `war::menu`).
    Field {
        page: usize,
    },
    /// Versus class editor.
    Loadout,
    /// Versus pre-match lobby.
    Lobby,
    /// Weapon customisation with a 3D preview.
    Gunsmith {
        weapon: u8,
        slot: u8,
        from: Back,
    },
    /// Every robot pose side by side.
    Lineup,
    /// Typing a chat message (the game keeps running behind it).
    Chat,
    Comms,
    GameOver,
    Theater,
    /// Choosing your name: type it, or pick letters with the pad (see `naming`).
    Name,
    /// Forge's prop menu, the settings of what is looked at, and the map menu (see `forge`).
    Props,
    Tune,
    Site,
    /// Custom games, from the main menu: alone or online.
    CustomSetup,
    /// Forged maps to choose from.
    Maps(MapsFor),
    /// Custom games to choose from, and the rules of the one chosen (see `custom_ui`).
    Games,
    RuleBook,
    /// One game or map: play it, send it, keep it; and the list of what friends sent (see
    /// `share_ui`).
    Share,
    Inbox,
}

/// What a forged map is being chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapsFor {
    /// From the main menu: to start building.
    Build,
    /// In the lobby: to play on.
    Play,
    /// While building: to go on with another.
    Swap,
}

impl Screen {
    pub(crate) fn is_settings(&self) -> bool {
        matches!(self, Self::Settings | Self::Aim | Self::HudOptions | Self::Display | Self::Audio | Self::Accessibility | Self::WeaponHandling | Self::Controls)
    }
}

/// Where the gunsmith returns to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    Loadout,
    Station { kind: u16, page: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Sensitivity,
    AdsSensitivity,
    Fov,
    NetStats,
    ShowControls,
    ViewArms,
    InvertY,
    PixelSize,
    RenderScale,
    AutoResolution,
    Antialias,
    Dither,
    Shadows,
    Occlusion,
    HitStop,
    Graphics,
    Glow,
    Fullscreen,
    Vsync,
    Volume,
    EffectsVolume,
    AmbienceVolume,
    AnnouncerVolume,
    MusicVolume,
    DynamicRange,
    SoundCaptions,
    Effects,
    CameraShake,
    HeadBob,
    DarkFlashbangs,
    AimAssist,
    AimCurve,
    MoveDeadzone,
    LookDeadzone,
    AimToggle,
    ReloadMode,
    AutoSwap,
    Vibration,
    UiScale,
    HudInset,
    MarkerPalette,
    MinimapSize,
    MinimapZoom,
    MinimapHeading,
    ReducedDebris,
    Undergrowth,
    Crosshair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Address,
}

/// Everything a button can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Go(Screen),
    Back,
    /// Previous / next tab (bumpers, PageUp / PageDown).
    Tab(i32),
    // Front end.
    Solo,
    Host,
    Signal(oz_sim::comms::Signal),
    Connect,
    /// Battlefield: pick a field work to put up.
    Raise(oz_sim::war::WorkKind),
    ConnectSpectator,
    Mode(i32),
    Biome(i32),
    /// Weather choice (0 = the map's own).
    Weather(i32),
    /// Versus map layout choice.
    Layout(i32),
    Difficulty(i32),
    TeamSize(i32),
    Set(Setting, i32),
    Edit(Field),
    Quit,
    Leave,
    /// Pause menu: destroy your own robot (stuck in the map).
    SelfDestruct,
    // Stations.
    Order(PlayerCommand),
    Place(u16),
    Page(usize),
    Weapon(i32),
    // Loadout: which field (0 primary, 1 secondary, 2 perk, 3 gear) and the step.
    Class(u8, i32),
    Deploy,
    // Armory (class editor).
    /// Choose which of the five classes to edit (lobby) or spawn with (in a match).
    ClassPick(u8),
    /// Primary, secondary, perk or gear.
    ArmoryTab(u8),
    /// Open the guns of one kind (`GunClass` as a number) for the current gun slot.
    ArmoryKind(u8),
    /// Put this weapon / perk / gear (catalog index) in the current tab's slot.
    ArmoryItem(u8),
    /// Open the attachments of the primary (0) or the secondary (1).
    ArmoryParts(u8),
    /// Open the list of parts for this attachment slot.
    ArmorySlot(u8),
    /// Fit this part (slot, variant).
    ArmoryFit(u8, u8),
    /// Fit a whole ready-made build (see `loadout::BUILDS`).
    ArmoryBuild(u8),
    // Gunsmith.
    OpenGunsmith(u8, Back),
    GunSlot(u8),
    Part(u8, u8),
    // Lobby.
    Lobby(LobbyAction),
    /// Lobby page: 0 the main list, 1 the match settings.
    LobbyPage(u8),
    // Names.
    /// Open the name editor (from the menu, settings or the lobby).
    EditName,
    /// Name editor: add this character / delete the last / keep the name.
    NameKey(char),
    NameDel,
    NameDone,
    /// Join a game found on the local network (index into the finder's list).
    JoinFound(usize),
    FindGames,
    ToggleSpectate,
    /// Wait for a new key for this action (index into `bindings::Action::ALL`).
    Rebind(u8),
    ResetBindings,
    /// Controls screen: switch between keys and gamepad buttons.
    PadPage(bool),
    /// Wait for a new gamepad button for this job (index into `bindings::PAD_ROLES`).
    RebindPad(u8),
    SwapSticks,
    /// Try the host we lost again.
    Reconnect,
    /// Lobby: copy the join code to the clipboard.
    CopyCode,
    /// Join screen: fill the code / address field from the clipboard.
    Paste,
    Theater(crate::theater::TheaterAction),
    Forge(crate::forge::ForgeAct),
    Custom(crate::custom_ui::CustomAct),
    Share(crate::share_ui::ShareAct),
}

impl Act {
    /// One line on what this does, shown under the menu while it has focus.
    fn explain(&self) -> &'static str {
        match self {
            Act::Solo => "PLAY OFFLINE WITH BOTS. PICK THE MODE AND MAP IN THE LOBBY.",
            Act::Host => "OPEN A LOBBY YOUR FRIENDS CAN JOIN WITH A CODE.",
            Act::Go(Screen::Join) => "JOIN A FRIEND'S LOBBY WITH THEIR CODE.",
            Act::Go(Screen::CustomSetup) => "FLAGS, HILLS, INFECTION, RACES AND MORE, WITH RULES YOU CHANGE.",
            Act::Go(Screen::Maps(MapsFor::Build)) => "BUILD YOUR OWN MAP, FLYING, ALONE OR WITH FRIENDS.",
            Act::Go(Screen::Help) => "CONTROLS AND TIPS. F1 OPENS THIS ANY TIME.",
            Act::Go(Screen::Settings) => "GRAPHICS, MOUSE, KEYS, SOUND, HUD.",
            Act::Go(Screen::Lineup) => "LOOK AT THE ROBOTS UP CLOSE.",
            Act::Go(Screen::Display) => "GRAPHICS QUALITY, FIELD OF VIEW, FULLSCREEN.",
            Act::Go(Screen::Aim) => "MOUSE AND STICK SPEED, AIM ASSIST, RUMBLE.",
            Act::Go(Screen::Controls) => "CHANGE ANY KEY OR MOUSE BUTTON.",
            Act::Go(Screen::Audio) => "VOLUMES.",
            Act::Go(Screen::HudOptions) => "INTERFACE SIZE, MINIMAP, CROSSHAIR, FPS COUNTER.",
            Act::Go(Screen::WeaponHandling) => "WHEN TO RELOAD AND SWAP WEAPONS BY THEMSELVES.",
            Act::Go(Screen::Accessibility) => "CAMERA SHAKE, FLASHES, CAPTIONS.",
            Act::EditName => "THE NAME OTHER PLAYERS SEE.",
            Act::Quit => "CLOSE THE GAME.",
            Act::Set(setting, _) => setting.explain(),
            _ => " ",
        }
    }
}

impl Setting {
    fn explain(self) -> &'static str {
        match self {
            Setting::Graphics => "GAME FEELS SLOW? TRY LOW OR MEDIUM FIRST.",
            Setting::PixelSize => "RETRO LOOK: DRAWS THE WORLD IN BIG SQUARE PIXELS.",
            Setting::RenderScale => "LOWER RUNS FASTER AND LOOKS SOFTER. TEXT STAYS SHARP.",
            Setting::AutoResolution => "DRAWS THE WORLD A LITTLE SOFTER WHENEVER FRAMES COME TOO SLOWLY. BEST LEFT ON FOR ULTRAWIDE AND 4K.",
            Setting::Antialias => "SMOOTHS JAGGED EDGES. NEARLY FREE.",
            Setting::Dither => "THE GRAINY, LIMITED-COLOR LOOK.",
            Setting::Shadows => "SHADOWS FROM THE SUN AND LAMPS. COSTS THE MOST SPEED.",
            Setting::Occlusion => "SOFT DARKENING IN CORNERS. SLOW ON LAPTOPS.",
            Setting::Glow => "LAMPS AND EXPLOSIONS GLOW INTO THE AIR.",
            Setting::Effects => "HOW MANY SPARKS, SHELLS AND DEBRIS FLY AROUND.",
            Setting::HitStop => "THE PICTURE HOLDS FOR AN INSTANT ON A KILL.",
            Setting::Vsync => "ON: NO TEARING. OFF: LOWEST MOUSE DELAY.",
            Setting::Fov => "HOW WIDE YOU SEE. WIDER SHOWS MORE, SMALLER.",
            Setting::Fullscreen => "FILL THE SCREEN OR PLAY IN A WINDOW.",
            Setting::Sensitivity => "HOW FAR YOU TURN FOR EACH MOVE OF THE MOUSE OR STICK.",
            Setting::AdsSensitivity => "THE SAME WHILE AIMING, AS A SHARE OF LOOK SENSITIVITY.",
            Setting::InvertY => "PUSH FORWARD TO LOOK DOWN.",
            Setting::AimAssist => "SLOWS THE STICK OVER ENEMIES. NEVER AFFECTS THE MOUSE.",
            Setting::AimCurve => "DYNAMIC IS FINER NEAR THE CENTER.",
            Setting::MoveDeadzone | Setting::LookDeadzone => "RAISE THIS IF YOU DRIFT WITH THE STICK AT REST.",
            Setting::AimToggle => "HOLD THE AIM BUTTON, OR PRESS IT ONCE.",
            Setting::Vibration => "CONTROLLER RUMBLE STRENGTH.",
            Setting::UiScale => "SIZE OF MENUS AND THE HUD.",
            Setting::HudInset => "PULLS THE HUD IN FROM THE SCREEN EDGES.",
            Setting::MarkerPalette => "BLUE / GOLD IS EASIER TO TELL APART FOR COLOR-BLIND PLAYERS.",
            Setting::Crosshair => "COLOR OF THE CROSSHAIR.",
            Setting::MinimapSize | Setting::MinimapZoom => "THE MAP IN THE CORNER.",
            Setting::MinimapHeading => "THE MAP TURNS WITH YOU, OR KEEPS NORTH UP.",
            Setting::ViewArms => "SHOWS YOUR HANDS AND ARMS HOLDING THE GUN, OR JUST THE GUN.",
            Setting::ShowControls => "THE KEYS, LISTED AT THE START OF A MATCH. F2 HIDES THEM IN PLAY.",
            Setting::NetStats => "FRAME RATE AND PING IN THE CORNER.",
            Setting::CameraShake | Setting::HeadBob => "TURN DOWN IF MOTION MAKES YOU UNWELL.",
            Setting::DarkFlashbangs => "FLASHBANGS TURN THE SCREEN BLACK INSTEAD OF WHITE.",
            Setting::SoundCaptions => "SHOWS IMPORTANT SOUNDS AND WHERE THEY CAME FROM.",
            Setting::Undergrowth => "WHAT GROWS UNDERFOOT ON BATTLEFIELDS.",
            Setting::ReducedDebris => "FEWER LOOSE ROBOT PARTS.",
            Setting::MusicVolume => "MUSIC PLAYS IN THE MENUS AND THE LOBBY, NEVER IN A FIGHT.",
            Setting::DynamicRange => "NIGHT EVENS OUT LOUD AND QUIET SOUNDS.",
            _ => " ",
        }
    }
}

/// Ask for focus to land on the button with this action once it exists (screens use
/// it to move the cursor between columns, e.g. back to a list with B).
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct FocusRequest(pub Option<Act>);

/// Where a button sits on a screen's grid (column, row), for d-pad / arrow navigation.
#[derive(Component, Clone, Copy, Debug)]
pub struct GridPos(pub IVec2);

/// The value button being edited (its layout order), if any.
#[derive(Resource, Default)]
pub struct Editing(pub Option<u32>);

/// The action of the button that currently has focus (hover, keyboard or pad).
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct Focused(pub Option<Act>);

#[derive(Message, Clone, Debug)]
pub struct ActEvent(pub Act);

/// The order of a button that only the mouse reaches.
const NO_FOCUS: u32 = u32::MAX;

#[derive(Component)]
pub struct Clickable {
    pub act: Act,
    /// Action for the left arrow on a value button. The right arrow and the row use `act`.
    pub left: Option<Act>,
    order: u32,
}

/// The line under a menu that explains whatever has focus.
#[derive(Component)]
struct Explain;

/// The pages of the settings, in tab order.
pub const SETTINGS_PAGES: [(&str, Screen); 7] = [
    ("DISPLAY", Screen::Display),
    ("AIM", Screen::Aim),
    ("KEYS", Screen::Controls),
    ("AUDIO", Screen::Audio),
    ("HUD", Screen::HudOptions),
    ("WEAPONS", Screen::WeaponHandling),
    ("ACCESS", Screen::Accessibility),
];

#[derive(Component)]
pub struct ScreenRoot;

/// Label for the widget kit's focus and activation system; text entry runs before it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct UiInteract;

/// Set to rebuild the current screen next frame.
#[derive(Resource, Default)]
pub struct UiDirty(pub bool);

/// Index of the focused button, in layout order.
#[derive(Resource, Default)]
pub struct Focus(pub usize);

/// Hands out layout order to buttons as a screen is built.
#[derive(Default)]
pub struct Order(u32);

pub struct UiKitPlugin;

impl Plugin for UiKitPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Screen>()
            .init_resource::<Focus>()
            .init_resource::<Focused>()
            .init_resource::<FocusRequest>()
            .init_resource::<Editing>()
            .insert_resource(UiDirty(true))
            .add_message::<ActEvent>()
            .add_systems(Update, explain.in_set(ClientSet::Present).after(crate::menu::BuildScreens))
            .add_systems(Update, (mark_dirty, interact).chain().in_set(UiInteract).in_set(ClientSet::Input).after(crate::input::ReadDevices));
    }
}

fn mark_dirty(screen: Res<Screen>, controls: Res<Controls>, mut pad: Local<bool>, mut request: ResMut<FocusRequest>, mut dirty: ResMut<UiDirty>, mut focus: ResMut<Focus>, mut editing: ResMut<Editing>, mut last: Local<Option<Screen>>) {
    // Picking up the other device renames every key on screen.
    if *pad != controls.gamepad {
        *pad = controls.gamepad;
        dirty.0 |= *screen != Screen::None;
    }
    if screen.is_changed() {
        dirty.0 = true;
        // Moving between pages of a station keeps the cursor; a new screen resets it.
        let same_family = matches!((&*last, &*screen), (Some(Screen::Station { .. }), Screen::Station { .. }) | (Some(Screen::Field { .. }), Screen::Field { .. }));
        if !same_family && last.as_ref() != Some(&*screen) {
            if *screen == Screen::Settings && let Some(previous) = last.as_ref().filter(|page| page.is_settings()) { request.0 = Some(Act::Go(previous.clone())); }
            // Back from a page: the cursor lands on the button that opened it.
            if matches!(*screen, Screen::Main | Screen::Pause | Screen::Lobby)
                && let Some(previous) = last.as_ref().filter(|page| matches!(page, Screen::Join | Screen::Settings | Screen::Help | Screen::Lineup | Screen::Loadout))
                && !(*screen != Screen::Main && matches!(previous, Screen::Join | Screen::Lineup) || *screen == Screen::Lobby && *previous == Screen::Help)
            {
                request.0 = Some(Act::Go(previous.clone()));
            }
            focus.0 = 0;
            editing.0 = None;
        }
        *last = Some(screen.clone());
    }
}

/// Removes the old screen. Screen builders run right after this when dirty.
pub fn clear_screen(mut commands: Commands, dirty: Res<UiDirty>, roots: Query<Entity, With<ScreenRoot>>) {
    if dirty.0 {
        for root in &roots {
            commands.entity(root).despawn();
        }
    }
}

pub fn finish_rebuild(mut dirty: ResMut<UiDirty>) {
    dirty.0 = false;
}

/// Full-screen centred container. `dim` darkens the game behind it.
pub fn root<'a>(commands: &'a mut Commands, dim: f32) -> EntityCommands<'a> {
    commands.spawn((
        ScreenRoot,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(8.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.01, 0.02, dim)),
        GlobalZIndex(crate::layers::MENU),
    ))
}

/// Full-screen container with its content on the left, leaving the right for the showroom.
pub fn root_left<'a>(commands: &'a mut Commands, dim: f32) -> EntityCommands<'a> {
    commands.spawn((
        ScreenRoot,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            justify_content: JustifyContent::Center,
            padding: UiRect::left(Val::Percent(5.0)),
            row_gap: Val::Px(8.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.01, 0.02, dim)),
        GlobalZIndex(crate::layers::MENU),
    ))
}

pub fn panel(width: f32) -> impl Bundle {
    (
        Node {
            width: Val::Px(width),
            max_width: Val::Percent(96.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.0),
            padding: UiRect::all(Val::Px(18.0)),
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(BORDER),
    )
}

pub fn row(gap: f32) -> impl Bundle {
    Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(gap), align_items: AlignItems::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(gap), ..default() }
}

pub fn column(gap: f32) -> impl Bundle {
    Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(gap), align_items: AlignItems::Center, ..default() }
}

pub fn label(parent: &mut ChildSpawnerCommands, text: impl Into<String>, size: f32, color: Color) {
    parent.spawn((Text::new(text), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color)));
}

/// Whose names the pad in hand prints on its buttons (kept by `input::read_devices`).
pub(crate) static PAD_FAMILY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// What an Xbox pad's button is called on the pad in hand. Anything else stays as it is.
pub fn pad_key(xbox: &'static str) -> &'static str {
    use oz_input::pad::Family;
    let family = [Family::Xbox, Family::PlayStation, Family::Nintendo][PAD_FAMILY.load(std::sync::atomic::Ordering::Relaxed).min(2) as usize];
    let button = match xbox {
        "A" => GamepadButton::South,
        "B" => GamepadButton::East,
        "X" => GamepadButton::West,
        "Y" => GamepadButton::North,
        "LB" => GamepadButton::LeftTrigger,
        "RB" => GamepadButton::RightTrigger,
        "START" => GamepadButton::Start,
        other => return other,
    };
    family.label(button)
}

/// A key as it looks on the keyboard or pad, in a little cap.
pub fn keycap(parent: &mut ChildSpawnerCommands, key: &str, size: f32) {
    parent
        .spawn((
            Node { padding: UiRect::axes(Val::Px(7.0), Val::Px(2.0)), border: UiRect { bottom: Val::Px(3.0), ..UiRect::all(Val::Px(1.0)) }, justify_content: JustifyContent::Center, ..default() },
            BackgroundColor(Color::srgba(0.12, 0.17, 0.2, 0.95)),
            BorderColor::all(Color::srgb(0.48, 0.58, 0.58)),
        ))
        .with_children(|cap| label(cap, key, size, Color::WHITE));
}

/// How to work this screen, along the bottom edge: key caps for the device in use.
pub fn footer(root: &mut ChildSpawnerCommands, gamepad: bool, extra: &[(&'static str, &'static str, &'static str)]) {
    footer_at(root, gamepad, extra, false);
}

/// [`footer`], in the right corner where the left is taken.
pub fn footer_at(root: &mut ChildSpawnerCommands, gamepad: bool, extra: &[(&'static str, &'static str, &'static str)], cornered: bool) {
    let (left, right) = if cornered { (Val::Auto, Val::Px(24.0)) } else { (Val::Percent(5.0), Val::Auto) };
    let common = [("ARROWS", "D-PAD", "MOVE"), ("ENTER", "A", "SELECT"), ("ESC", "B", "BACK")];
    root.spawn((
        Node { position_type: PositionType::Absolute, left, right, bottom: Val::Px(14.0), padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() },
        BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.8)),
    ))
    .with_children(|bar| {
        for (key, button, what) in common.iter().chain(extra) {
            if gamepad && button.is_empty() {
                continue;
            }
            keycap(bar, if gamepad { pad_key(button) } else { key }, 13.0);
            bar.spawn(Node { margin: UiRect::right(Val::Px(12.0)), ..default() }).with_children(|cell| label(cell, *what, 13.0, TEXT));
        }
        // (There is less room in a corner.)
        if !gamepad && !cornered {
            label(bar, "OR USE THE MOUSE", 13.0, DIM);
        }
    });
}

/// An empty line that says what the focused button does (see [`Act::explain`]).
pub fn explain_line(parent: &mut ChildSpawnerCommands) {
    parent.spawn((Explain, Text::new(" "), TextFont { font_size: FontSize::Px(14.0), ..default() }, TextColor(ACCENT), Node { min_height: Val::Px(36.0), margin: UiRect::top(Val::Px(4.0)), ..default() }));
}

fn explain(focused: Res<Focused>, settings: Option<Res<crate::settings::Settings>>, mut lines: Query<(Ref<Explain>, &mut Text)>) {
    for (line, mut text) in &mut lines {
        if focused.is_changed() || line.is_added() || settings.as_ref().is_some_and(|s| s.is_changed()) {
            let wanted = focused.0.as_ref().map_or(" ", Act::explain);
            if text.0 != wanted {
                text.0 = wanted.into();
            }
        }
    }
}

/// The settings' tab bar. Tabs are for the mouse, Q / E and LB / RB; they take no focus.
pub fn settings_tabs(root: &mut ChildSpawnerCommands, gamepad: bool, here: &Screen) {
    root.spawn(Node { column_gap: Val::Px(4.0), align_items: AlignItems::Center, ..default() }).with_children(|bar| {
        keycap(bar, if gamepad { pad_key("LB") } else { "Q" }, 13.0);
        for (name, page) in SETTINGS_PAGES {
            let open = page == *here;
            bar.spawn((
                Button,
                Node { padding: UiRect::axes(Val::Px(11.0), Val::Px(6.0)), border: UiRect::bottom(Val::Px(3.0)), ..default() },
                BackgroundColor(if open { BUTTON_FOCUS } else { BUTTON }),
                BorderColor::all(if open { BORDER_FOCUS } else { BORDER }),
                Clickable { act: Act::Go(page), left: None, order: NO_FOCUS },
            ))
            .with_children(|tab| label(tab, name, 14.0, if open { TEXT } else { DIM }));
        }
        keycap(bar, if gamepad { pad_key("RB") } else { "E" }, 13.0);
    });
}

pub(crate) fn back_button(root: &mut ChildSpawnerCommands, order: &mut Order) {
    root.spawn(Node {
        position_type: PositionType::Absolute, right: Val::Px(24.0), bottom: Val::Px(14.0), ..default()
    }).with_children(|footer| sized_button(footer, order, "BACK", Act::Back, None, Val::Px(120.0)));
}

fn button_node(width: Val) -> impl Bundle {
    (Button, Node { width, padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)), border: UiRect::all(Val::Px(2.0)), align_items: AlignItems::Center, ..default() }, BackgroundColor(BUTTON), BorderColor::all(BORDER))
}

/// A full-width button.
pub fn button(parent: &mut ChildSpawnerCommands, order: &mut Order, text: impl Into<String>, act: Act) {
    sized_button(parent, order, text, act, None, Val::Percent(100.0));
}

/// A value row with separate mouse targets for both arrows and one controller focus stop.
pub fn stepper(parent: &mut ChildSpawnerCommands, order: &mut Order, text: impl Into<String>, left: Act, right: Act) {
    sized_button(parent, order, format!("<  {}  >", text.into()), right, Some(left), Val::Percent(100.0));
}

pub fn sized_button(parent: &mut ChildSpawnerCommands, order: &mut Order, text: impl Into<String>, act: Act, left: Option<Act>, width: Val) {
    order.0 += 1;
    let value = left.is_some();
    parent.spawn((button_node(width), Clickable { act, left, order: order.0 })).with_children(|button| fill(button, text.into(), 17.0, TEXT, value));
}

/// A big button holding a code to read out or copy: a small title, the code in large
/// high-contrast type, and a hint (e.g. "CLICK TO COPY") under it.
#[allow(clippy::too_many_arguments)]
pub fn code_button(parent: &mut ChildSpawnerCommands, order: &mut Order, act: Act, title: &str, code: &str, hint: &str, hint_color: Color, width: Val, cell: IVec2) {
    order.0 += 1;
    parent
        .spawn((
            Button,
            Node {
                width,
                padding: UiRect::axes(Val::Px(16.0), Val::Px(8.0)),
                border: UiRect::all(Val::Px(2.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                ..default()
            },
            BackgroundColor(BUTTON),
            BorderColor::all(BORDER),
            Clickable { act, left: None, order: order.0 },
            GridPos(cell),
        ))
        .with_children(|button| {
            label(button, title, 13.0, ACCENT);
            label(button, code, 40.0, Color::WHITE);
            label(button, hint, 13.0, hint_color);
        });
}

/// One of the two arrows on a value button: the mouse clicks `<` to step back and `>` to
/// step forward (clicking anywhere else on the row steps forward too).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepArrow {
    pub forward: bool,
}

const ARROW: Color = Color::srgba(0.14, 0.22, 0.26, 0.95);
const ARROW_HOVER: Color = Color::srgb(0.55, 0.45, 0.2);

/// A button's text. A value button written "NAME  <  VALUE  >" gets real arrows to click
/// either side of its value, with the value centred between them.
fn fill(button: &mut ChildSpawnerCommands, text: String, size: f32, color: Color, value: bool) {
    let parts = value.then(|| text.find('<').zip(text.rfind('>')).filter(|(lt, gt)| lt < gt)).flatten();
    let Some((lt, gt)) = parts else {
        return label(button, text, size, color);
    };
    let (name, shown, rest) = (&text[..lt], text[lt + 1..gt].trim(), text[gt + 1..].trim());
    let arrow = |button: &mut ChildSpawnerCommands, forward: bool| {
        button
            .spawn((
                Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(0.0)), border: UiRect::all(Val::Px(1.0)), justify_content: JustifyContent::Center, ..default() },
                BackgroundColor(ARROW),
                BorderColor::all(BORDER),
                Interaction::default(),
                bevy::ui::FocusPolicy::Pass,
                StepArrow { forward },
            ))
            .with_children(|arrow| label(arrow, if forward { ">" } else { "<" }, size, color));
    };
    if !name.is_empty() {
        // Names come padded to a common length: give them a common width too, so the arrows
        // of a column of settings line up whatever the letters.
        let width = name.chars().count() as f32 * size * 0.6;
        button.spawn(Node { width: Val::Px(width), flex_shrink: 0.0, ..default() }).with_children(|cell| label(cell, name.trim_end().to_string(), size, color));
    }
    arrow(button, false);
    button.spawn(Node { flex_grow: 1.0, justify_content: JustifyContent::Center, padding: UiRect::horizontal(Val::Px(6.0)), ..default() }).with_children(|middle| label(middle, shown.to_string(), size, color));
    arrow(button, true);
    if !rest.is_empty() {
        button.spawn(Node { margin: UiRect::left(Val::Px(6.0)), ..default() }).with_children(|tail| label(tail, rest.to_string(), size, color));
    }
}

/// A button that keeps its place in the focus order but paints itself as selected.
pub fn chip(parent: &mut ChildSpawnerCommands, order: &mut Order, text: impl Into<String>, act: Act, selected: bool, width: Val) {
    order.0 += 1;
    let color = if selected { GOOD } else { TEXT };
    parent.spawn((button_node(width), Clickable { act, left: None, order: order.0 })).with_children(|button| label(button, text, 15.0, color));
}

/// A row of a shop list: no box of its own, just a hairline under it, and the focus
/// highlight across its whole width. `build` lays out what it shows.
#[derive(Component)]
pub struct FlatRow;

/// The main button of a screen (see [`primary`]).
#[derive(Component)]
pub struct Primary;
const PRIMARY: Color = Color::srgb(0.10, 0.36, 0.26);
const PRIMARY_FOCUS: Color = Color::srgb(0.16, 0.56, 0.38);
const ROW: Color = Color::srgba(0.0, 0.0, 0.0, 0.0);
const ROW_EDGE: Color = Color::srgba(0.30, 0.40, 0.42, 0.25);

pub fn list_row(parent: &mut ChildSpawnerCommands, order: &mut Order, act: Act, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    flat_button(parent, order, act, Val::Percent(100.0), build);
}

/// A button drawn like a list row (no box until focused), `width` wide.
pub fn flat_button(parent: &mut ChildSpawnerCommands, order: &mut Order, act: Act, width: Val, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    order.0 += 1;
    parent
        .spawn((
            Button,
            Node {
                width,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                border: UiRect::bottom(Val::Px(1.0)),
                align_items: AlignItems::Center,
                column_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(ROW),
            BorderColor::all(ROW_EDGE),
            Clickable { act, left: None, order: order.0 },
            FlatRow,
        ))
        .with_children(build);
}

/// A place on a map, centred on (`left`, `top`): a small box with a word in it. With an action it
/// is a button for the mouse (the same choice is in a list for everyone else).
pub fn map_button(parent: &mut ChildSpawnerCommands, left: Val, top: Val, word: &str, color: Color, chosen: bool, act: Option<Act>) {
    let wide = 16.0 + 9.0 * word.len().saturating_sub(1) as f32;
    let mut e = parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            left,
            top,
            width: Val::Px(wide + 6.0),
            height: Val::Px(22.0),
            margin: UiRect::new(Val::Px(-wide * 0.5 - 3.0), Val::ZERO, Val::Px(-11.0), Val::ZERO),
            border: UiRect::all(Val::Px(if chosen { 3.0 } else { 2.0 })),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(if chosen { color.with_alpha(0.55) } else { Color::srgba(0.02, 0.04, 0.06, 0.8) }),
        BorderColor::all(if chosen { Color::WHITE } else { color }),
    ));
    e.with_children(|b| label(b, word, 13.0, if act.is_some() { Color::WHITE } else { DIM }));
    if let Some(act) = act {
        e.insert((Button, Clickable { act, left: None, order: NO_FOCUS }));
    }
}

/// The one button a screen is really for: larger, and lit even when the cursor is elsewhere.
pub fn primary(parent: &mut ChildSpawnerCommands, order: &mut Order, text: impl Into<String>, act: Act, width: Val, cell: IVec2) {
    order.0 += 1;
    parent
        .spawn((
            Button,
            Node { width, padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)), border: UiRect::left(Val::Px(6.0)), align_items: AlignItems::Center, ..default() },
            BackgroundColor(PRIMARY),
            BorderColor::all(GOOD),
            Clickable { act, left: None, order: order.0 },
            GridPos(cell),
            Primary,
        ))
        .with_children(|button| label(button, text, 23.0, Color::WHITE));
}

/// An action and the key it is on, for the key bindings.
pub fn key_row(parent: &mut ChildSpawnerCommands, order: &mut Order, name: &str, key: &str, act: Act, waiting: bool, width: Val) {
    order.0 += 1;
    parent
        .spawn((
            Button,
            Node { width, padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)), border: UiRect::all(Val::Px(2.0)), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() },
            BackgroundColor(BUTTON),
            BorderColor::all(BORDER),
            Clickable { act, left: None, order: order.0 },
        ))
        .with_children(|row| {
            label(row, name, 15.0, if waiting { GOOD } else { TEXT });
            keycap(row, key, 14.0);
        });
}

/// A boxed button that lays out its own content, as a column.
pub fn card(parent: &mut ChildSpawnerCommands, order: &mut Order, act: Act, width: Val, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    order.0 += 1;
    parent
        .spawn((
            Button,
            Node {
                width, padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), border: UiRect::all(Val::Px(2.0)),
                flex_direction: FlexDirection::Column, row_gap: Val::Px(1.0), flex_shrink: 0.0, ..default()
            },
            BackgroundColor(BUTTON),
            BorderColor::all(BORDER),
            Clickable { act, left: None, order: order.0 },
        ))
        .with_children(build);
}

/// A button at a place on the screen's grid (`col`, `row`): the d-pad moves along rows and
/// between them. `left` makes it a value button (A to edit, then left / right).
#[allow(clippy::too_many_arguments)]
pub fn grid_button(parent: &mut ChildSpawnerCommands, order: &mut Order, text: impl Into<String>, act: Act, left: Option<Act>, width: Val, col: i32, row: i32) {
    order.0 += 1;
    let value = left.is_some();
    parent.spawn((button_node(width), Clickable { act, left, order: order.0 }, GridPos(IVec2::new(col, row)))).with_children(|button| fill(button, text.into(), 17.0, TEXT, value));
}

/// A slim button for long lists (the armory): less padding, smaller type.
pub fn slim(parent: &mut ChildSpawnerCommands, order: &mut Order, text: impl Into<String>, act: Act, left: Option<Act>, selected: bool, width: Val) {
    slim_at(parent, order, text, act, left, selected, width, None);
}

/// [`slim`] at a place on the screen's grid (`col`, `row`).
#[allow(clippy::too_many_arguments)]
pub fn slim_at(parent: &mut ChildSpawnerCommands, order: &mut Order, text: impl Into<String>, act: Act, left: Option<Act>, selected: bool, width: Val, cell: Option<IVec2>) {
    order.0 += 1;
    let color = if selected { GOOD } else { TEXT };
    let value = left.is_some();
    let mut button = parent.spawn((
        Button,
        Node { width, padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), border: UiRect::all(Val::Px(2.0)), align_items: AlignItems::Center, ..default() },
        BackgroundColor(BUTTON),
        BorderColor::all(BORDER),
        Clickable { act, left, order: order.0 },
    ));
    if let Some(cell) = cell {
        button.insert(GridPos(cell));
    }
    button.with_children(|button| fill(button, text.into(), 16.0, color, value));
}

/// A greyed-out row that cannot be focused.
pub fn disabled(parent: &mut ChildSpawnerCommands, text: impl Into<String>, width: Val) {
    parent
        .spawn((Node { width, padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor::all(Color::srgba(0.3, 0.4, 0.42, 0.35))))
        .with_children(|row| label(row, text, 17.0, DIM));
}

/// The button whose centre lies furthest along `dir` from `from` with the least sideways
/// offset: what a d-pad press in that direction should move to.
fn neighbour(from: Vec2, dir: Vec2, others: impl Iterator<Item = (usize, Vec2)>) -> Option<usize> {
    others
        .filter_map(|(rank, at)| {
            let delta = at - from;
            let along = delta.dot(dir);
            (along > 4.0).then(|| (rank, along + delta.perp_dot(dir).abs() * 2.5))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(rank, _)| rank)
}

/// Focus, hover, click and gamepad / keyboard activation for every button on screen.
///
/// The d-pad, stick and arrow keys move focus to the nearest button in that direction,
/// so rows of buttons work left to right and columns up and down. Value buttons
/// (steppers) use left / right to change their value instead.
#[allow(clippy::too_many_arguments)]
fn interact(
    screen: Option<Res<Screen>>,
    controls: Res<Controls>,
    mut focus: ResMut<Focus>,
    mut buttons: Query<(&Interaction, &Clickable, &mut BackgroundColor, &mut BorderColor, &UiGlobalTransform, Option<&GridPos>, Has<FlatRow>, Has<Primary>)>,
    changed: Query<(Entity, &Interaction, &Clickable), Changed<Interaction>>,
    changed_arrows: Query<(&Interaction, &StepArrow, &ChildOf), Changed<Interaction>>,
    mut arrows: Query<(&Interaction, &StepArrow, &ChildOf, &mut BackgroundColor), Without<Clickable>>,
    scroll: Option<Res<bevy::input::mouse::AccumulatedMouseScroll>>,
    mut acts: MessageWriter<ActEvent>,
    mut sounds: MessageWriter<PlaySfx>,
    mut focused: ResMut<Focused>,
    mut request: ResMut<FocusRequest>,
    mut editing: ResMut<Editing>,
    (killcam, motion): (Option<Res<crate::killcam::KillCam>>, Option<Res<bevy::input::mouse::AccumulatedMouseMotion>>),
) {
    // A kill cam owns the screen; the play of the match behind the results screen does not.
    if killcam.is_some_and(|cam| cam.holds_input()) {
        return;
    }
    let mut orders: Vec<u32> = buttons.iter().map(|(_, clickable, ..)| clickable.order).filter(|order| *order != NO_FOCUS).collect();
    if orders.is_empty() {
        if focused.0.is_some() {
            focused.0 = None;
        }
        return;
    }
    orders.sort_unstable();
    let rank = |order: u32| orders.binary_search(&order).unwrap_or(0);
    let mut before = focus.0.min(orders.len() - 1);
    if let Some(wanted) = request.0.clone()
        && let Some((_, clickable, ..)) = buttons.iter().find(|(_, clickable, ..)| clickable.act == wanted)
    {
        before = rank(clickable.order);
        if editing.0.is_some() && focused.0.as_ref() == Some(&clickable.act) {
            editing.0 = Some(clickable.order);
        }
        request.0 = None;
    }
    let mut now = before;
    let mut fired = false;
    let clicked_arrow = changed_arrows.iter().find_map(|(interaction, arrow, parent)| {
        (*interaction == Interaction::Pressed).then_some((parent.parent(), arrow.forward))
    });
    if let Some((entity, forward)) = clicked_arrow
        && let Ok((_, clickable, ..)) = buttons.get(entity)
    {
        let act = if forward { Some(&clickable.act) } else { clickable.left.as_ref() };
        if let Some(act) = act {
            now = rank(clickable.order);
            acts.write(ActEvent(act.clone()));
            fired = true;
        }
    }

    for (entity, interaction, clickable) in &changed {
        match interaction {
            Interaction::Pressed if clicked_arrow.is_none_or(|(parent, _)| parent != entity) => {
                if clickable.order != NO_FOCUS {
                    now = rank(clickable.order);
                }
                acts.write(ActEvent(clickable.act.clone()));
                fired = true;
            }
            _ => {}
        }
    }
    let hovered = buttons.iter().find(|(interaction, clickable, ..)| **interaction == Interaction::Hovered && clickable.order != NO_FOCUS).map(|(_, clickable, ..)| (clickable.order, clickable.left.clone()));
    // Focus follows the mouse only while it moves: a screen redrawn under a resting mouse
    // must not take the cursor away from the keyboard.
    if let Some((order, _)) = &hovered
        && motion.is_none_or(|m| m.delta != Vec2::ZERO)
        && !controls.gamepad
    {
        now = rank(*order);
    }
    // The right button steps the value under the mouse back, and goes back anywhere else.
    let mut alt_back = false;
    if controls.ui.alt {
        match &hovered {
            Some((order, Some(left))) => {
                now = rank(*order);
                acts.write(ActEvent(left.clone()));
                fired = true;
            }
            _ => alt_back = true,
        }
    }
    // The mouse wheel over a value button steps it (up: forward, down: back).
    let wheel = scroll.map_or(0.0, |s| s.delta.y);
    if wheel != 0.0
        && let Some((_, clickable, ..)) = buttons.iter().find(|(i, c, ..)| **i == Interaction::Hovered && c.left.is_some())
    {
        let act = if wheel > 0.0 { clickable.act.clone() } else { clickable.left.clone().unwrap_or(clickable.act.clone()) };
        now = rank(clickable.order);
        acts.write(ActEvent(act));
        fired = true;
    }
    // The arrow under the mouse lights up.
    for (interaction, _, _, mut background) in &mut arrows {
        let fill = match interaction {
            Interaction::None => ARROW,
            _ => ARROW_HOVER,
        };
        if background.0 != fill {
            background.0 = fill;
        }
    }
    let nav = controls.ui;
    let current_order = orders[now];
    let focused_button = buttons.iter().find(|(_, clickable, ..)| clickable.order == current_order);
    let stepper = focused_button.is_some_and(|(_, clickable, ..)| clickable.left.is_some());
    // Editing a value: A started it, left / right change it, A or B (or moving off) ends it.
    if editing.0.is_some_and(|order| order != current_order) {
        editing.0 = None;
    }
    let mut swallow_back = false;
    let settings_list = screen.as_deref().is_some_and(|p| p.is_settings() && *p != Screen::Controls);
    if settings_list {
        editing.0 = None;
        if nav.up { now = now.saturating_sub(1); }
        else if nav.down { now = (now + 1).min(orders.len() - 1); }
        else if let Some((_, button, ..)) = focused_button {
            let action = if nav.left { button.left.as_ref() }
                else if nav.accept || nav.right && stepper { Some(&button.act) } else { None };
            if let Some(action) = action { acts.write(ActEvent(action.clone())); fired = true; }
        }
    } else if let Some(order) = editing.0 {
        if nav.accept || nav.back || nav.up || nav.down {
            editing.0 = None;
            swallow_back = nav.back;
            sounds.write(PlaySfx::ui(Sfx::UiMove));
        } else if let Some((_, clickable, ..)) = buttons.iter().find(|(_, c, ..)| c.order == order) {
            if nav.right {
                acts.write(ActEvent(clickable.act.clone()));
                fired = true;
            } else if nav.left
                && let Some(left) = &clickable.left
            {
                acts.write(ActEvent(left.clone()));
                fired = true;
            }
        }
    } else {
        // Moving: along a row / between rows of a grid when the buttons are laid out on one,
        // otherwise toward the nearest button on screen in that direction.
        let cells: Vec<(usize, IVec2)> = buttons.iter().filter_map(|(_, clickable, _, _, _, cell, ..)| cell.map(|c| (rank(clickable.order), c.0))).collect();
        let here_cell = cells.iter().find(|(r, _)| *r == now).map(|(_, c)| *c);
        let step = |dir: IVec2| -> Option<usize> {
            let here = here_cell?;
            cells
                .iter()
                .filter(|(r, c)| *r != now && (*c - here).dot(dir) > 0)
                .min_by_key(|(_, c)| {
                    let d = *c - here;
                    let along = d.dot(dir).abs();
                    let across = (d - dir * d.dot(dir)).abs();
                    // Sideways stays in its row while there is anything left in it.
                    (dir.x != 0 && across.y != 0, along, across.x + across.y)
                })
                .map(|(r, _)| *r)
        };
        let centres: Vec<(usize, Vec2)> = buttons.iter().filter(|(_, clickable, ..)| clickable.order != NO_FOCUS).map(|(_, clickable, _, _, at, ..)| (rank(clickable.order), at.translation)).collect();
        let here = centres.iter().find(|(r, _)| *r == now).map_or(Vec2::ZERO, |(_, at)| *at);
        let others = || centres.iter().copied().filter(|(r, _)| *r != now);
        if nav.down {
            now = step(IVec2::Y).or_else(|| neighbour(here, Vec2::Y, others())).unwrap_or((now + 1) % orders.len());
        } else if nav.up {
            now = step(IVec2::NEG_Y).or_else(|| neighbour(here, Vec2::NEG_Y, others())).unwrap_or((now + orders.len() - 1) % orders.len());
        } else if nav.left || nav.right {
            let (dir, flat) = if nav.right { (IVec2::X, Vec2::X) } else { (IVec2::NEG_X, Vec2::NEG_X) };
            // On a value with nothing beside it, left and right change it straight away.
            let beside = here_cell.is_some_and(|here| cells.iter().any(|(r, c)| *r != now && c.y == here.y && (c.x - here.x) * dir.x > 0));
            if let Some((_, clickable, ..)) = focused_button.filter(|_| stepper && !beside) {
                acts.write(ActEvent(if nav.right { clickable.act.clone() } else { clickable.left.clone().unwrap_or(clickable.act.clone()) }));
                fired = true;
            } else if let Some(next) = step(dir).or_else(|| neighbour(here, flat, others())) {
                now = next;
            }
        } else if nav.accept
            && let Some((_, clickable, ..)) = focused_button
        {
            if stepper {
                // A value: start editing it.
                editing.0 = Some(clickable.order);
                sounds.write(PlaySfx::ui(Sfx::UiAccept));
            } else {
                acts.write(ActEvent(clickable.act.clone()));
                fired = true;
            }
        }
    }
    if (nav.back || alt_back) && !swallow_back {
        acts.write(ActEvent(Act::Back));
    }
    if nav.tab_prev || nav.tab_next {
        acts.write(ActEvent(Act::Tab(nav.tab_next as i32 - nav.tab_prev as i32)));
    }
    if fired {
        sounds.write(PlaySfx::ui(Sfx::UiAccept));
    } else if now != before {
        sounds.write(PlaySfx::ui(Sfx::UiMove));
    }
    focus.0 = now;
    let current = buttons.iter().find(|(_, clickable, ..)| clickable.order == orders[now]).map(|(_, clickable, ..)| clickable.act.clone());
    if focused.0 != current {
        focused.0 = current;
    }

    for (_, clickable, mut background, mut border, _, _, flat, primary) in &mut buttons {
        if clickable.order == NO_FOCUS {
            continue;
        }
        let focused = clickable.order == orders[now];
        let (fill, edge) = if editing.0 == Some(clickable.order) {
            (BUTTON_EDIT, GOOD)
        } else if primary {
            if focused { (PRIMARY_FOCUS, BORDER_FOCUS) } else { (PRIMARY, GOOD) }
        } else if focused {
            (BUTTON_FOCUS, BORDER_FOCUS)
        } else if flat {
            (ROW, ROW_EDGE)
        } else {
            (BUTTON, BORDER)
        };
        if background.0 != fill {
            background.0 = fill;
            *border = BorderColor::all(edge);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_written_can_be_read() {
        use oz_core::legible::{LARGE, WRITING, contrast, contrast_on_glass};
        let of = |c: Color| c.to_srgba().to_vec3();
        for (name, ink) in [("TEXT", TEXT), ("DIM", DIM), ("ACCENT", ACCENT), ("WARN", WARN), ("GOOD", GOOD)] {
            for (ground, glass) in [("PANEL", PANEL), ("BUTTON", BUTTON), ("BUTTON_FOCUS", BUTTON_FOCUS)] {
                let found = contrast_on_glass(of(ink), of(glass), glass.alpha());
                assert!(found >= WRITING, "{name} on {ground}: {found:.1}");
            }
        }
        // What is chosen has an edge that shows, whoever can or cannot tell the fills apart.
        assert!(contrast(of(BORDER_FOCUS), of(PANEL)) >= LARGE);
    }
    use crate::input::UiNav;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<ActEvent>()
            .add_message::<PlaySfx>()
            .init_resource::<Controls>()
            .init_resource::<Focus>()
            .init_resource::<Focused>()
            .init_resource::<FocusRequest>()
            .init_resource::<Editing>()
            .add_systems(Update, interact);
        app
    }

    fn press(app: &mut App, nav: UiNav) -> Vec<Act> {
        app.world_mut().resource_mut::<Controls>().ui = nav;
        app.update();
        app.world_mut().resource_mut::<Controls>().ui = UiNav::default();
        app.world_mut().resource_mut::<Messages<ActEvent>>().drain().map(|e| e.0).collect()
    }

    #[test]
    fn settings_directions_step_the_focused_value_and_back_leaves_immediately() {
        let mut app = app();
        app.insert_resource(Screen::Aim);
        let mut order = Order::default();
        app.world_mut().commands().spawn(Node::default()).with_children(|panel| {
            for setting in [Setting::Sensitivity, Setting::AdsSensitivity] {
                stepper(panel, &mut order, "SENSITIVITY", Act::Set(setting, -1), Act::Set(setting, 1));
            }
        });
        app.update();
        press(&mut app, UiNav { up: true, ..default() });
        assert_eq!(app.world().resource::<Focused>().0, Some(Act::Set(Setting::Sensitivity, 1)));
        press(&mut app, UiNav { down: true, ..default() });
        assert_eq!(press(&mut app, UiNav { left: true, ..default() }), vec![Act::Set(Setting::AdsSensitivity, -1)]);
        assert_eq!(press(&mut app, UiNav { right: true, ..default() }), vec![Act::Set(Setting::AdsSensitivity, 1)]);
        assert_eq!(press(&mut app, UiNav { back: true, ..default() }), vec![Act::Back]);
    }

    #[test]
    fn mouse_arrows_change_the_value_without_extra_controller_focus_stops() {
        let mut app = app();
        let mut order = Order::default();
        app.world_mut().commands().spawn(Node::default()).with_children(|panel| {
            button(panel, &mut order, "HOST", Act::Host);
            stepper(panel, &mut order, "TEAM SIZE 2", Act::TeamSize(-1), Act::TeamSize(1));
            button(panel, &mut order, "BACK", Act::Back);
        });
        app.update();
        let arrows: Vec<_> = app.world_mut().query::<(Entity, &StepArrow)>().iter(app.world())
            .map(|(entity, side)| (entity, !side.forward)).collect();
        assert_eq!(arrows.len(), 2);
        for (entity, left) in arrows {
            let parent = app.world().get::<ChildOf>(entity).unwrap().parent();
            *app.world_mut().get_mut::<Interaction>(entity).unwrap() = Interaction::Pressed;
            if left {
                *app.world_mut().get_mut::<Interaction>(parent).unwrap() = Interaction::Pressed;
            }
            assert_eq!(press(&mut app, UiNav::default()), vec![Act::TeamSize(if left { -1 } else { 1 })]);
            *app.world_mut().get_mut::<Interaction>(entity).unwrap() = Interaction::None;
            *app.world_mut().get_mut::<Interaction>(parent).unwrap() = Interaction::None;
        }
        assert_eq!(app.world().resource::<Focused>().0, Some(Act::TeamSize(1)));
        press(&mut app, UiNav { down: true, ..default() });
        assert_eq!(app.world().resource::<Focused>().0, Some(Act::Back));
        press(&mut app, UiNav { up: true, ..default() });
        press(&mut app, UiNav { up: true, ..default() });
        assert_eq!(app.world().resource::<Focused>().0, Some(Act::Host));
    }

    /// A mouse resting on a button must not pull the cursor back to it, and the right button
    /// steps a value back or leaves.
    #[test]
    fn a_resting_mouse_leaves_the_keyboard_alone() {
        use bevy::input::mouse::AccumulatedMouseMotion;
        let mut app = app();
        app.init_resource::<AccumulatedMouseMotion>();
        let mut order = Order::default();
        app.world_mut().commands().spawn(Node::default()).with_children(|panel| {
            button(panel, &mut order, "HOST", Act::Host);
            stepper(panel, &mut order, "TEAM SIZE 2", Act::TeamSize(-1), Act::TeamSize(1));
        });
        app.update();
        let hover = |app: &mut App, order: u32| {
            for (mut interaction, clickable) in app.world_mut().query::<(&mut Interaction, &Clickable)>().iter_mut(app.world_mut()) {
                *interaction = if clickable.order == order { Interaction::Hovered } else { Interaction::None };
            }
        };
        hover(&mut app, 1);
        press(&mut app, UiNav { down: true, ..default() });
        assert_eq!(app.world().resource::<Focused>().0, Some(Act::TeamSize(1)));
        app.update();
        assert_eq!(app.world().resource::<Focused>().0, Some(Act::TeamSize(1)));
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ONE;
        app.update();
        assert_eq!(app.world().resource::<Focused>().0, Some(Act::Host));
        assert_eq!(press(&mut app, UiNav { alt: true, ..default() }), vec![Act::Back]);
        hover(&mut app, 2);
        assert_eq!(press(&mut app, UiNav { alt: true, ..default() }), vec![Act::TeamSize(-1)]);
    }

    #[test]
    fn the_dpad_walks_the_grid_and_values_edit_on_a() {
        let mut app = app();
        // Row 0: two buttons. Row 1: a value (team size) under the first.
        let mut spawn = |order: u32, act: Act, left: Option<Act>, cell: (i32, i32)| {
            app.world_mut().spawn((Interaction::None, Clickable { act, left, order }, BackgroundColor(BUTTON), BorderColor::all(BORDER), UiGlobalTransform::default(), GridPos(IVec2::new(cell.0, cell.1))));
        };
        spawn(1, Act::Solo, None, (0, 0));
        spawn(2, Act::Host, None, (1, 0));
        spawn(3, Act::TeamSize(1), Some(Act::TeamSize(-1)), (0, 1));
        app.update();
        let focused = |app: &App| app.world().resource::<Focused>().0.clone();
        assert_eq!(focused(&app), Some(Act::Solo));
        press(&mut app, UiNav { right: true, ..default() });
        assert_eq!(focused(&app), Some(Act::Host));
        press(&mut app, UiNav { left: true, ..default() });
        assert_eq!(focused(&app), Some(Act::Solo));
        press(&mut app, UiNav { down: true, ..default() });
        assert_eq!(focused(&app), Some(Act::TeamSize(1)));
        // On a value, A starts editing (and changes nothing by itself)...
        assert!(press(&mut app, UiNav { accept: true, ..default() }).is_empty());
        assert_eq!(press(&mut app, UiNav { right: true, ..default() }), vec![Act::TeamSize(1)]);
        assert_eq!(press(&mut app, UiNav { left: true, ..default() }), vec![Act::TeamSize(-1)]);
        // ...and B ends editing without leaving the screen.
        assert!(press(&mut app, UiNav { back: true, ..default() }).is_empty());
        // With nothing beside it, left and right change it without the A.
        assert_eq!(press(&mut app, UiNav { right: true, ..default() }), vec![Act::TeamSize(1)]);
        assert_eq!(focused(&app), Some(Act::TeamSize(1)));
        press(&mut app, UiNav { up: true, ..default() });
        assert_eq!(focused(&app), Some(Act::Solo));
    }

    #[test]
    fn sideways_stays_in_a_row_of_wide_buttons() {
        // As in the name editor: letters above, SPACE and DONE below, further apart.
        let mut app = app();
        let mut spawn = |order: u32, act: Act, cell: IVec2| {
            app.world_mut().spawn((Interaction::None, Clickable { act, left: None, order }, BackgroundColor(BUTTON), BorderColor::all(BORDER), UiGlobalTransform::default(), GridPos(cell)));
        };
        for col in 0..4 {
            spawn(1 + col as u32, Act::NameKey((b'0' + col as u8) as char), IVec2::new(col, 0));
        }
        spawn(5, Act::NameKey(' '), IVec2::new(0, 1));
        spawn(6, Act::NameDone, IVec2::new(6, 1));
        app.update();
        press(&mut app, UiNav { down: true, ..default() });
        press(&mut app, UiNav { right: true, ..default() });
        assert_eq!(app.world().resource::<Focused>().0, Some(Act::NameDone));
        press(&mut app, UiNav { left: true, ..default() });
        assert_eq!(app.world().resource::<Focused>().0, Some(Act::NameKey(' ')));
    }
}
