//! The shelf: every game as a small lit scene of its own, side by side on a dark, glossy floor.

use oz_shell::fit::{DRAWN_FOR, fit, set_scale};
use crate::{
    games::GAMES,
    keeping::Settings,
    menu::{Cursor, EXTRAS, Extra, Hand, Happened, Item, Leaving, MenuPlugin},
    props::{Lamp, Props, PropsPlugin, Stocked},
};
use bevy::{
    camera::Hdr,
    core_pipeline::tonemapping::Tonemapping,
    input::gamepad::GamepadButton,
    light::ShadowFilteringMethod,
    log::LogPlugin,
    prelude::*,
    window::{CursorOptions, PrimaryWindow},
};
use oz_shell::{Leave, Place, ShellPlugin, typeface::TypefacePlugin};
use slipstone::look;
use std::sync::{Arc, Mutex};

/// Metres from one scene to the next.
const APART: f32 = 7.0;

/// How far the lit edge round a scene is from its middle.
const EDGE: f32 = 3.12;

/// How many games the shelf has room for: with few of them there are free places at its ends
/// rather than scenes so close that they reach into the title.
fn room() -> f32 {
    GAMES.len().max(3) as f32
}

/// How wide the camera sees, in radians. The height follows from the window, so every game is in
/// view on any screen.
const WIDE: f32 = 0.60;
/// How large a game's name is, and how much of its letters' height one is wide.
const TITLE: f32 = 30.0;
const LETTER: f32 = 0.61;

/// The size of the names: as large as they can be with a gap to the next one.
fn title_size() -> f32 {
    let longest = GAMES.iter().map(|g| g.title.len()).max().unwrap_or(1) as f32;
    TITLE.min(DRAWN_FOR.x / room() * 0.88 / (longest * LETTER))
}

/// How far the view leans to the outermost game, in metres. Less than there is room beside it, however many
/// games there are, or the last of them is cut off and the scenes stand beside their names.
const LEAN: f32 = 0.4;

/// How far it leans to this one.
fn lean_to(game: usize) -> f32 {
    LEAN * place(game) / place(GAMES.len() - 1).max(1.0)
}

/// How bright a scene is that is not the chosen one.
const ASIDE: f32 = 0.22;
/// Slipstone's night sky, which the floor and the glossy things reflect.
const SKY: u8 = 2;

const INK: Color = Color::srgb(0.93, 0.95, 1.0);
const DIM: Color = Color::srgb(0.62, 0.66, 0.76);
const WARN: Color = Color::srgb(1.0, 0.72, 0.35);
const PANEL: Color = Color::srgba(0.015, 0.018, 0.035, 0.78);

/// The game that stopped by itself, to be told about once.
static STOPPED: Mutex<Option<usize>> = Mutex::new(None);

/// The shelf as a place to come back to.
const HOME: Place = Place { id: "", title: "OPNIX ZONE", accent: [0.45, 0.88, 0.95], run: shelf };

/// Opens the window on the shelf. Every game picked there plays in the same window.
pub fn run(stopped: Option<usize>) {
    *STOPPED.lock().unwrap_or_else(|e| e.into_inner()) = stopped;
    oz_shell::frame::open_at(HOME);
    shelf();
}

fn shelf() {
    let stopped = STOPPED.lock().unwrap_or_else(|e| e.into_inner()).take();
    let settings = Settings::load();
    let mut app = App::new();
    // (The shooters' log, since the log can only be set up once.)
    app.add_plugins(oz_shell::frame::plugins(oz_shell::window("Opnix Zone"), LogPlugin { custom_layer: oz_client::debuglog::log_layer, ..default() }))
        .add_plugins((ShellPlugin, TypefacePlugin, PropsPlugin, MenuPlugin, oz_engine::swift::SwiftPlugin, oz_engine::frugal::FrugalPlugin, oz_engine::turns::TurnsPlugin))
        .insert_resource(ClearColor(Color::linear_rgb(0.004, 0.005, 0.012)))
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(Cursor::at(stopped.unwrap_or(settings.last)))
        .insert_resource(settings)
        .insert_resource(Notice(stopped.map(|game| format!("{} STOPPED UNEXPECTEDLY. YOU CAN START IT AGAIN.", GAMES[game].title))))
        .add_systems(Startup, ((build, floor).after(Stocked), write, reflect))
        .add_systems(Update, (light_up, frame, reflected, window, (paint, hints, leave).after(crate::menu::choose)));
    #[cfg(feature = "audio")]
    app.add_plugins(crate::sound::SoundPlugin);
    app.run();
}

#[derive(Resource)]
struct Notice(Option<String>);

/// A game's scene, and how much it is the chosen one, 0 to 1.
#[derive(Component)]
struct Scene {
    game: usize,
    chosen: f32,
}

#[derive(Component)]
struct Beam(f32);

#[derive(Component)]
struct Rim(Handle<StandardMaterial>);

/// Where a game stands, from the left.
fn place(game: usize) -> f32 {
    (game as f32 - (GAMES.len() as f32 - 1.0) * 0.5) * APART
}

fn accent(game: usize) -> Color {
    let [r, g, b] = GAMES[game].accent;
    Color::srgb(r, g, b)
}

fn build(mut props: Props, cursor: Res<Cursor>) {
    for (game, info) in GAMES.iter().enumerate() {
        let chosen = (cursor.game == game) as u8 as f32;
        let root = props.commands.spawn((Scene { game, chosen }, Transform::from_xyz(place(game), 0.0, 0.0), Visibility::default())).id();
        (info.scene)(&mut props, root);
        // What it stands on, with a glowing edge in the game's color.
        let foot = props.meshes.add(Cylinder::new(3.1, 0.3).mesh().resolution(72));
        let steel = props.materials.add(StandardMaterial { base_color: Color::linear_rgb(0.03, 0.035, 0.05), metallic: 0.85, perceptual_roughness: 0.32, ..default() });
        props.commands.spawn((Mesh3d(foot), MeshMaterial3d(steel), Transform::from_xyz(0.0, -0.15, 0.0), ChildOf(root)));
        let edge = props.meshes.add(Torus { minor_radius: 0.035, major_radius: EDGE }.mesh().minor_resolution(8).major_resolution(96));
        let glow = props.materials.add(StandardMaterial { base_color: Color::BLACK, ..default() });
        props.commands.spawn((Rim(glow.clone()), Mesh3d(edge), MeshMaterial3d(glow), Transform::from_xyz(0.0, -0.02, 0.0), ChildOf(root)));
        // A warm key from the front, and the game's own color from behind.
        let key = SpotLight { color: Color::linear_rgb(1.0, 0.93, 0.84), intensity: 0.0, range: 30.0, radius: 0.25, inner_angle: 0.22, outer_angle: 0.42, shadow_maps_enabled: true, ..default() };
        props.commands.spawn((Beam(2_600_000.0), key, Transform::from_xyz(-3.6, 8.5, 6.5).looking_at(Vec3::Y * 0.8, Vec3::Y), ChildOf(root)));
        let back = SpotLight { color: accent(game), intensity: 0.0, range: 30.0, radius: 0.25, inner_angle: 0.25, outer_angle: 0.5, ..default() };
        props.commands.spawn((Beam(3_200_000.0), back, Transform::from_xyz(3.2, 5.5, -6.0).looking_at(Vec3::Y * 0.9, Vec3::Y), ChildOf(root)));
    }
}

fn floor(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(200.0)))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::linear_rgb(0.010, 0.012, 0.022), metallic: 0.3, perceptual_roughness: 0.28, reflectance: 0.6, ..default() })),
        Transform::from_xyz(0.0, -0.5, 0.0),
    ));
    commands.spawn((
        Camera3d::default(),
        Hdr,
        (Msaa::Off, bevy::anti_alias::fxaa::Fxaa::default()),
        Tonemapping::AcesFitted,
        ShadowFilteringMethod::Gaussian,
        oz_engine::swift::glow(0.18),
        DistanceFog { color: Color::linear_rgb(0.006, 0.008, 0.020), falloff: FogFalloff::Linear { start: APART * room() * 1.4, end: APART * room() * 4.0 }, ..default() },
        Projection::Perspective(PerspectiveProjection::default()),
        Transform::default(),
    ));
}

#[derive(Resource)]
struct Sky(Arc<Mutex<Option<look::SkyMaps>>>);

/// The sky for reflections takes a moment to work out, so it is done on the side.
fn reflect(mut commands: Commands) {
    let desk = Arc::new(Mutex::new(None));
    commands.insert_resource(Sky(Arc::clone(&desk)));
    std::thread::spawn(move || {
        let maps = look::sky_maps(SKY, 16);
        *desk.lock().unwrap_or_else(|e| e.into_inner()) = Some(maps);
    });
}

fn reflected(mut commands: Commands, sky: Option<Res<Sky>>, mut images: ResMut<Assets<Image>>, mut cameras: Query<(Entity, Option<&mut EnvironmentMapLight>), With<Camera3d>>, time: Res<Time<Real>>) {
    const FULL: f32 = 420.0;
    let maps = sky.and_then(|sky| sky.0.try_lock().ok()?.take());
    let Ok((camera, light)) = cameras.single_mut() else { return };
    if let Some(maps) = maps {
        commands.entity(camera).insert(EnvironmentMapLight { diffuse_map: images.add(maps.diffuse), specular_map: images.add(maps.specular), intensity: 0.0, ..default() });
        commands.remove_resource::<Sky>();
    } else if let Some(mut light) = light
        && light.intensity < FULL
    {
        light.intensity = (light.intensity + FULL * time.delta_secs() / 0.6).min(FULL);
    }
}

/// The chosen game comes forward into the light; the others step back.
fn light_up(
    time: Res<Time>,
    cursor: Res<Cursor>,
    mut scenes: Query<(&mut Scene, &mut Transform, &Children)>,
    mut beams: Query<(&Beam, &mut SpotLight)>,
    mut lamps: Query<(&Lamp, &mut PointLight)>,
    rims: Query<&Rim>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (now, k) = (time.elapsed_secs(), 1.0 - (-time.delta_secs() * 6.0).exp());
    for (mut scene, mut at, children) in &mut scenes {
        let want = (scene.game == cursor.game) as u8 as f32;
        scene.chosen += (want - scene.chosen) * k;
        let chosen = scene.chosen;
        at.translation = Vec3::new(place(scene.game), 0.45 * chosen, 1.1 * chosen);
        at.scale = Vec3::splat(0.94 + 0.10 * chosen);
        at.rotation = Quat::from_rotation_y((now * 0.35 + scene.game as f32).sin() * (0.08 + 0.30 * chosen));
        let bright = ASIDE + (1.0 - ASIDE) * chosen;
        for child in children.iter() {
            if let Ok((beam, mut light)) = beams.get_mut(child) {
                light.intensity = beam.0 * bright;
            }
            if let Ok((lamp, mut light)) = lamps.get_mut(child) {
                light.intensity = lamp.0 * bright;
            }
            if let Ok(rim) = rims.get(child)
                && let Some(mut material) = materials.get_mut(&rim.0)
            {
                material.emissive = accent(scene.game).to_linear() * (0.4 + 7.0 * chosen);
            }
        }
    }
}

/// Every game in view whatever the shape of the window, leaning a little toward the chosen one.
fn frame(time: Res<Time>, cursor: Res<Cursor>, windows: Query<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>, mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>, mut lean: Local<f32>) {
    let (Ok(window), Ok((mut at, mut projection))) = (windows.single(), cameras.single_mut()) else { return };
    let size = window.size().max(Vec2::ONE);
    set_scale(&mut scale, fit(window, DRAWN_FOR));
    if let Projection::Perspective(lens) = &mut *projection {
        lens.fov = 2.0 * ((WIDE * 0.5).tan() * size.y / size.x).atan();
    }
    *lean += (lean_to(cursor.game) - *lean) * (1.0 - (-time.delta_secs() * 4.0).exp());
    let far = in_view() / (WIDE * 0.5).tan();
    let now = time.elapsed_secs();
    let eye = Vec3::new(*lean * 2.0 + (now * 0.21).sin() * 0.25, far * 0.24 + (now * 0.17).sin() * 0.12, far * 0.97);
    *at = Transform::from_translation(eye).looking_at(Vec3::new(*lean, -0.55, 0.0), Vec3::Y);
}

/// Metres that are seen to each side of what the camera looks at, where the scenes stand.
fn in_view() -> f32 {
    (APART * room() + 1.6) * 0.5
}

/// Fullscreen as set, and no mouse pointer while a controller is in hand.
fn window(settings: Res<Settings>, hand: Res<Hand>, mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>) {
    let Ok((mut window, mut pointer)) = windows.single_mut() else { return };
    let mode = oz_shell::frame::mode(settings.shared.fullscreen);
    if settings.is_changed() && window.mode != mode {
        window.mode = mode;
    }
    if pointer.visible == hand.device.is_pad() {
        pointer.visible = !hand.device.is_pad();
    }
}

// ---- Words ----------------------------------------------------------------------------------

#[derive(Component, Clone, Copy)]
enum Words {
    Title(usize),
    Blurb,
    Players,
    Extra(Extra),
    Hints,
}

/// The line under a chosen thing.
#[derive(Component)]
struct Underline(Item);

fn words(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color), TextLayout::justify(Justify::Center))
}

fn write(mut commands: Commands, notice: Res<Notice>) {
    commands.spawn(Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, ..default() }).with_children(|page| {
        page.spawn(Node { width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::top(px(26)), row_gap: px(10), ..default() }).with_children(|top| {
            top.spawn(words("OPNIX ZONE", 40.0, INK));
            if let Some(notice) = &notice.0 {
                top.spawn(words(notice, 16.0, WARN));
            }
        });
        // A column for each game: the whole of it, scene and all, belongs to the mouse.
        page.spawn(Node { width: percent(100.0 * GAMES.len() as f32 / room()), align_self: AlignSelf::Center, flex_grow: 1.0, ..default() }).with_children(|row| {
            for (game, info) in GAMES.iter().enumerate() {
                row.spawn((Item::Game(game), Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), height: percent(100), flex_direction: FlexDirection::Column, justify_content: JustifyContent::FlexEnd, align_items: AlignItems::Center, row_gap: px(8), padding: UiRect::bottom(px(16)), ..default() })).with_children(|column| {
                    column.spawn((Words::Title(game), words(info.title, title_size(), DIM)));
                    column.spawn((Underline(Item::Game(game)), Node { width: percent(88), max_width: px(190), height: px(4), ..default() }, BackgroundColor(Color::NONE)));
                });
            }
        });
        page.spawn((Node { width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(px(24), px(16)), row_gap: px(10), ..default() }, BackgroundColor(PANEL))).with_children(|foot| {
            foot.spawn((Words::Blurb, words("", 18.0, INK)));
            foot.spawn((Words::Players, words("", 15.0, DIM)));
            foot.spawn(Node { column_gap: px(16), margin: UiRect::top(px(8)), ..default() }).with_children(|row| {
                for extra in EXTRAS {
                    row.spawn((Item::Extra(extra), Node { width: px(230), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(6), padding: UiRect::axes(px(8), px(9)), ..default() }, BackgroundColor(Color::srgba(0.10, 0.12, 0.20, 0.75)))).with_children(|cell| {
                        cell.spawn((Words::Extra(extra), words("", 17.0, DIM)));
                        cell.spawn((Underline(Item::Extra(extra)), Node { width: px(120), height: px(3), ..default() }, BackgroundColor(Color::NONE)));
                    });
                }
            });
            foot.spawn((Words::Hints, words("", 15.0, DIM), Node { margin: UiRect::top(px(4)), ..default() }));
        });
    });
}

fn paint(cursor: Res<Cursor>, settings: Res<Settings>, mut texts: Query<(&Words, &mut Text, &mut TextColor)>, mut lines: Query<(&Underline, &mut BackgroundColor)>) {
    if !cursor.is_changed() && !settings.is_changed() {
        return;
    }
    let game = &GAMES[cursor.game];
    for (which, mut text, mut color) in &mut texts {
        match *which {
            Words::Title(g) => color.0 = if g == cursor.game { INK } else { DIM },
            Words::Blurb => text.0 = game.blurb.to_uppercase(),
            Words::Players => (text.0, color.0) = (game.players.into(), accent(cursor.game)),
            Words::Extra(extra) => {
                text.0 = match extra {
                    Extra::Volume if settings.shared.volume <= 0.0 => "SOUND  OFF".into(),
                    Extra::Volume => format!("SOUND  {}%", (settings.shared.volume * 100.0).round()),
                    Extra::Fullscreen => format!("FULLSCREEN  {}", if settings.shared.fullscreen { "ON" } else { "OFF" }),
                    Extra::Quit => "QUIT".into(),
                };
                color.0 = if cursor.on == Item::Extra(extra) { INK } else { DIM };
            }
            Words::Hints => {}
        }
    }
    for (line, mut color) in &mut lines {
        color.0 = if line.0 == cursor.on { accent(cursor.game) } else { Color::NONE };
    }
}

fn hints(hand: Res<Hand>, mut texts: Query<(&Words, &mut Text)>) {
    if !hand.is_changed() {
        return;
    }
    let line = if hand.device.is_pad() {
        format!("STICK OR D-PAD: CHOOSE     {}: START     {}: QUIT", hand.family.label(GamepadButton::South), hand.family.label(GamepadButton::East))
    } else {
        "MOUSE OR ARROWS: CHOOSE     CLICK OR ENTER: START     ESC: QUIT".into()
    };
    for (which, mut text) in &mut texts {
        if matches!(which, Words::Hints) {
            text.0.clone_from(&line);
        }
    }
}

/// Off to what was picked. The curtain does the rest.
fn leave(leaving: Res<Leaving>, mut leave: MessageWriter<Leave>) {
    if !leaving.is_changed() {
        return;
    }
    match leaving.0 {
        Some(Happened::Picked(game)) => {
            let game = &GAMES[game];
            leave.write(Leave::To(Place { id: game.id, title: game.title, accent: game.accent, run: game.play }));
        }
        Some(_) => {
            leave.write(Leave::Quit);
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_is_in_view_whichever_is_chosen() {
        for (chosen, game) in (0..GAMES.len()).flat_map(|c| (0..GAMES.len()).map(move |g| (c, g))) {
            let far_side = (place(game) - lean_to(chosen)).abs() + EDGE;
            assert!(far_side < in_view(), "{} is cut off while {} is chosen", GAMES[game].title, GAMES[chosen].title);
        }
    }
}
