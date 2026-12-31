//! Tactical HUD and hand state.
//!
//! * The killstreak stack (bottom right, above the ammo): up to three earned
//!   rewards, newest on top - that is the one the call-in button uses - and
//!   how many more kills the next one needs.
//! * The grenade in your hand: a fuse meter while it cooks, with the keys to
//!   throw it or put the pin back. The same state drives the first-person
//!   throwing arm (`view`).
//! * The scope's stabilizer (servo lock) meter.
//! * A vault prompt when there is a wall, sill or crate in front to go over.
//! * Terrorist hunt: hostiles left and the squad's lives.

use crate::{
    ClientSet,
    bindings::Action,
    input::{Controls, Steady},
    settings::Settings,
    ui::{self, Screen},
};
use bevy::prelude::*;
use oz_sim::{
    killstreak::{self, STACK},
    prelude::*,
};

/// What the local player's hands are doing besides holding the gun.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Hands {
    /// Seconds the grenade in hand has been cooking, and its fuse.
    pub cooking: Option<f32>,
    pub fuse: f32,
    /// Whether the held gear goes off when the fuse runs out (frags do, knives do not).
    pub live: bool,
    /// Seconds since the last throw, pin-back or melee (for the arm animations).
    pub since_throw: f32,
    pub since_cancel: f32,
    pub since_melee: f32,
}

#[derive(Component)]
pub(crate) struct RadarFrame;

/// The map scrolls and rotates around the center of the radar.
#[derive(Component)]
pub struct MinimapPivot;

/// Your marker in the middle of the radar, turned to where you face.
#[derive(Component)]
pub struct RadarArrow;

#[derive(Component)]
pub(crate) struct MinimapImage {
    pub(crate) extent: f32,
}

pub(crate) struct RadarLayout {
    pub size: f32,
    pub range: f32,
    pub rotation: f32,
}

impl RadarLayout {
    /// `wide`: a very large map, seen from further up.
    pub fn new(settings: &Settings, yaw: f32, wide: bool) -> Self {
        let size = [190.0, crate::hud::RADAR, 310.0][usize::from(settings.minimap_size.min(2))];
        let zoom = [1.0, 1.5, 2.0][usize::from(settings.minimap_zoom.min(2))];
        Self { size, range: crate::hud::RADAR_RANGE * if wide { 1.5 } else { 1.0 } / zoom, rotation: if settings.minimap_heading { yaw } else { 0.0 } }
    }

    pub fn center(&self) -> f32 {
        self.size * 0.5 - 2.0
    }

    pub fn pixels_per_meter(&self) -> f32 {
        (self.center() - 2.0) / self.range
    }

    pub fn project(&self, offset: Vec2) -> Vec2 {
        Vec2::from_angle(self.rotation).rotate(offset) * self.pixels_per_meter()
    }
}

#[derive(Component)]
struct StreakSlot(usize);

#[derive(Component)]
struct StreakText;

#[derive(Component)]
struct StreakPanel;

#[derive(Component)]
struct HandMeter;

#[derive(Component)]
struct HandFill;

#[derive(Component)]
struct HandText;

#[derive(Component)]
struct HuntText;

/// The chevron that hangs over a ledge you can vault right now.
#[derive(Component)]
struct LedgeArrow;

/// Where the vault chevron goes this frame (top of the ledge ahead).
#[derive(Resource, Default)]
struct Ledge(Option<Vec3>);

#[derive(Component)]
struct SoundCaptions;

#[derive(Component)]
struct ObjectFocusLabel;

#[derive(Component)]
struct ObjectFocusOutline;

struct FocusCandidate<'a> {
    at: Vec3,
    label: &'a str,
    tint: Color,
    reach: f32,
    clearance: f32,
}

struct Caption {
    sound: &'static str,
    direction: &'static str,
    starts: f32,
    ends: f32,
}

pub struct TacticalPlugin;

impl Plugin for TacticalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hands>()
            .init_resource::<PickupModels>()
            .init_resource::<Lamp>()
            .init_resource::<Ledge>()
            .add_systems(Update, (toggles, share_lamp).chain().in_set(ClientSet::Input).after(crate::input::ReadDevices).run_if(in_state(MatchPhase::Active)))
            .add_systems(OnEnter(MatchPhase::Active), (spawn, |mut hands: ResMut<Hands>| *hands = Hands { since_throw: 9.0, since_cancel: 9.0, since_melee: 9.0, ..default() }))
            .add_systems(Update, track_hands.in_set(ClientSet::Input).after(crate::input::DrivePlayer).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, show_sound_captions.in_set(ClientSet::Present).after(crate::fx::GameSounds).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, ((update, loot_prompt, supply_prompt, point_at_ledge).chain(), minimap, dress_loot, focus_objects, spin_loot, sway_chutes, crate_state).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

/// The fuse of the local player's gear, if it is something thrown and held.
pub fn held_gear(content: &Content, player: &Player) -> Option<(f32, bool)> {
    let gear = content.gear.get(player.gear as usize)?;
    let (_, shot) = oz_sim::combat::throw(&gear.kind, Vec3::NEG_Z)?;
    let knife = matches!(gear.kind, GearKind::Knife { .. });
    Some((shot.life, !knife && matches!(shot.effect, oz_sim::combat::Impact::Blast)))
}

/// Mirrors the authority's grenade rules locally so the hand and meter react at once online.
fn track_hands(
    time: Res<Time>,
    controls: Res<Controls>,
    screen: Res<Screen>,
    content: Res<Content>,
    state: Res<MatchState>,
    mut hands: ResMut<Hands>,
    players: Query<(&Player, &PlayerInput, &Health), With<LocalPlayer>>,
    mut was_held: Local<bool>,
) {
    let dt = time.delta_secs();
    hands.since_throw += dt;
    hands.since_cancel += dt;
    hands.since_melee += dt;
    let Ok((player, input, health)) = players.single() else {
        return;
    };
    let held = input.held(buttons::GEAR) && *screen == Screen::None && health.alive();
    let pressed = held && !*was_held;
    *was_held = held;
    if input.held(buttons::MELEE) && hands.cooking.is_none() && hands.since_melee > 0.7 {
        hands.since_melee = 0.0;
    }
    if !health.alive() || state.phase == Phase::Lobby {
        hands.cooking = None;
        return;
    }
    if pressed
        && hands.cooking.is_none()
        && player.gear_left > 0
        && let Some((fuse, live)) = held_gear(&content, player)
    {
        hands.cooking = Some(0.0);
        hands.fuse = fuse;
        hands.live = live;
    }
    if let Some(cooked) = hands.cooking {
        if controls.reload_pressed {
            hands.cooking = None;
            hands.since_cancel = 0.0;
        } else if !held || (hands.live && cooked + dt >= hands.fuse) {
            hands.cooking = None;
            hands.since_throw = 0.0;
        } else {
            hands.cooking = Some(cooked + dt);
        }
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        MatchEntity, ObjectFocusLabel, Visibility::Hidden, GlobalZIndex(crate::layers::FOCUS_NAME),
        Text::new(""), TextFont { font_size: FontSize::Px(15.0), ..default() }, TextColor(ui::TEXT), TextShadow::default(),
        TextLayout::justify(Justify::Center),
        Node {
            position_type: PositionType::Absolute, width: Val::Px(240.0),
            margin: UiRect { top: Val::Px(-32.0), left: Val::Px(-120.0), ..default() },
            ..default()
        },
    ));
    commands.spawn((
        MatchEntity, ObjectFocusOutline, Visibility::Hidden, GlobalZIndex(crate::layers::FOCUS_FRAME), BorderColor::all(ui::ACCENT),
        Node {
            position_type: PositionType::Absolute, width: Val::Px(18.0), height: Val::Px(18.0),
            margin: UiRect { top: Val::Px(-9.0), left: Val::Px(-9.0), ..default() },
            border: UiRect::all(Val::Px(1.0)), ..default()
        },
    ));
    commands.spawn((MatchEntity, Visibility::Inherited, Node {
        position_type: PositionType::Absolute, width: Val::Percent(100.0), bottom: Val::Percent(22.0),
        justify_content: JustifyContent::Center, ..default()
    })).with_children(|root| {
        root.spawn((SoundCaptions, Visibility::Hidden, Text::new(""), TextFont { font_size: FontSize::Px(16.0), ..default() },
            TextColor(ui::TEXT), TextLayout::justify(Justify::Center),
            BackgroundColor(Color::srgba(0.025, 0.04, 0.06, 0.92)),
            Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), ..default() }));
    });
    // Killstreaks: bottom right, above the ammo counter.
    commands
        .spawn((
            MatchEntity,
            StreakPanel,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(20.0),
                bottom: Val::Px(200.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                row_gap: Val::Px(3.0),
                ..default()
            },
            GlobalZIndex(crate::layers::MODE),
            Visibility::Hidden,
        ))
        .with_children(|panel| {
            for slot in 0..STACK {
                panel
                    .spawn((
                        StreakSlot(slot),
                        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), border: UiRect::left(Val::Px(3.0)), min_width: Val::Px(170.0), justify_content: JustifyContent::End, ..default() },
                        BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.7)),
                        BorderColor::all(Color::srgba(0.3, 0.4, 0.42, 0.5)),
                    ))
                    .with_children(|row| {
                        row.spawn((Text::new(""), TextFont { font_size: FontSize::Px(13.0), ..default() }, TextColor(ui::TEXT)));
                    });
            }
            panel.spawn((StreakText, Text::new(""), TextFont { font_size: FontSize::Px(11.0), ..default() }, TextColor(ui::DIM), TextLayout::justify(Justify::Right)));
        });

    // The meter under the crosshair: grenade fuse or scope stabilizer.
    commands
        .spawn((
            MatchEntity,
            HandMeter,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                top: Val::Percent(56.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                ..default()
            },
            GlobalZIndex(crate::layers::PROMPTS),
            Visibility::Hidden,
        ))
        .with_children(|meter| {
            meter.spawn((Node { width: Val::Px(90.0), height: Val::Px(4.0), ..default() }, BackgroundColor(Color::srgba(0.1, 0.14, 0.17, 0.85)))).with_children(|track| {
                track.spawn((HandFill, Node { height: Val::Percent(100.0), width: Val::Percent(0.0), ..default() }, BackgroundColor(ui::TEXT)));
            });
            meter.spawn((HandText, Text::new(""), TextFont { font_size: FontSize::Px(12.0), ..default() }, TextColor(ui::TEXT), TextShadow::default()));
        });

    // Terrorist hunt status, under the score bar.
    commands.spawn((
        MatchEntity,
        HuntText,
        Text::new(""),
        TextFont { font_size: FontSize::Px(15.0), ..default() },
        TextColor(ui::TEXT),
        TextShadow::default(),
        TextLayout::justify(Justify::Center),
        Node { position_type: PositionType::Absolute, top: Val::Px(50.0), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() },
        GlobalZIndex(crate::layers::PROMPTS),
    ));
}

#[allow(clippy::too_many_arguments)]
fn focus_objects(
    screen: Res<Screen>, content: Res<Content>, map: Res<Map>, statics: Res<Statics>,
    cam: Res<crate::killcam::KillCam>, spectate: Res<crate::spectate::Spectate>,
    local: Query<&Health, With<LocalPlayer>>,
    camera: Query<(&Camera, &GlobalTransform), With<crate::view::WorldCamera>>,
    pickups: Query<(&Transform, &oz_sim::loot::Pickup)>,
    (nearby, stations): (Res<crate::stations::Nearby>, Query<&Transform, With<Station>>),
    door: Res<crate::props::DoorPrompt>,
    mut labels: Query<(&mut Node, &mut Text, &mut Visibility), (With<ObjectFocusLabel>, Without<ObjectFocusOutline>)>,
    mut outlines: Query<(&mut Node, &mut BorderColor, &mut Visibility), (With<ObjectFocusOutline>, Without<ObjectFocusLabel>)>,
) {
    use oz_sim::loot::Loot;
    let (Ok((mut label_node, mut text, mut label_visibility)), Ok((mut outline_node, mut border, mut outline_visibility))) =
        (labels.single_mut(), outlines.single_mut()) else { return };
    let target = (|| {
        if *screen != Screen::None || cam.playing() || spectate.enabled || !local.single().ok()?.alive() {
            return None;
        }
        let (camera, pose) = camera.single().ok()?;
        let eye = pose.translation();
        let facing = pose.forward();
        let pickups = pickups.iter().filter_map(|(at, pickup)| {
            let label = match pickup.loot {
                Loot::Weapon { index, .. } => content.weapons.get(index as usize)?.name,
                Loot::Gear(index) => content.gear.get(index as usize)?.name,
                Loot::Ammo => "AMMUNITION",
                Loot::Armor => "ARMOR",
                Loot::Supply { uses: 0, .. } => "EMPTY SUPPLY CRATE",
                Loot::Supply { .. } => "SUPPLY CRATE",
                Loot::Valuable { kind, .. } => oz_sim::extraction::valuable::NAMES.get(kind as usize).copied().unwrap_or("LOOT"),
                Loot::Health => "REPAIR KIT",
                Loot::Boost { kind: oz_sim::custom::boost::POWER, .. } => "DOUBLE DAMAGE",
                Loot::Boost { .. } => "OVERDRIVE",
            };
            let tint = match pickup.loot {
                Loot::Weapon { .. } | Loot::Armor => ui::ACCENT,
                Loot::Gear(_) | Loot::Ammo | Loot::Supply { .. } | Loot::Health => ui::GOOD,
                Loot::Valuable { .. } | Loot::Boost { .. } => ui::WARN,
            };
            Some(FocusCandidate { at: at.translation + Vec3::Y * 0.32, label, tint, reach: 5.5, clearance: 0.25 })
        });
        let station = nearby.0.and_then(|(entity, kind)| {
            let at = stations.get(entity).ok()?.translation + Vec3::Y * 1.0;
            let label = content.stations.get(kind as usize)?.name;
            Some(FocusCandidate { at, label, tint: ui::ACCENT, reach: 4.0, clearance: 0.55 })
        });
        let door = door.0.and_then(|(index, _)| map.doors.get(index)).map(|door| FocusCandidate {
            at: door.center + Vec3::Y * 1.0, label: "DOOR", tint: ui::ACCENT, reach: 4.0, clearance: 0.25,
        });
        let mut best = None;
        for candidate in pickups.chain(station).chain(door) {
            let delta = candidate.at - eye;
            let distance_squared = delta.length_squared();
            if !(0.01..=candidate.reach * candidate.reach).contains(&distance_squared) {
                continue;
            }
            let distance = distance_squared.sqrt();
            let ray = delta / distance;
            let alignment = facing.dot(ray);
            let score = alignment - distance_squared * 0.0005;
            if alignment < 0.977 || best.as_ref().is_some_and(|(_, _, _, previous)| *previous >= score) {
                continue;
            }
            let reach = distance - candidate.clearance;
            if reach > 0.0 && (map.raycast(eye, ray, reach) < reach || statics.raycast(eye, ray, reach).is_some()) {
                continue;
            }
            let Some(uv) = camera.world_to_viewport(pose, candidate.at).ok().zip(camera.logical_viewport_size()).map(|(pixel, size)| pixel / size) else { continue };
            if uv.min_element() >= 0.0 && uv.max_element() <= 1.0 {
                best = Some((uv, candidate.label, candidate.tint, score));
            }
        }
        best
    })();
    let Some((uv, name, tint, _)) = target else {
        *label_visibility = Visibility::Hidden;
        *outline_visibility = Visibility::Hidden;
        return;
    };
    *label_visibility = Visibility::Inherited;
    *outline_visibility = Visibility::Inherited;
    for node in [&mut *label_node, &mut *outline_node] {
        node.left = Val::Percent(uv.x * 100.0);
        node.top = Val::Percent(uv.y * 100.0);
    }
    *border = BorderColor::all(tint);
    if text.0 != name {
        text.0 = name.to_owned();
    }
}

fn show_sound_captions(
    time: Res<Time<Real>>, settings: Res<Settings>, screen: Res<Screen>, state: Res<MatchState>,
    local: Query<(&Player, &PlayerInput, &Transform, &Health), With<LocalPlayer>>,
    mut sounds: MessageReader<crate::fx::PlaySfx>,
    mut recent: Local<std::collections::VecDeque<Caption>>,
    mut caption: Query<(&mut Text, &mut Visibility), With<SoundCaptions>>,
) {
    let Ok((mut text, mut visibility)) = caption.single_mut() else { return };
    let player = local.single().ok().filter(|(_, _, _, health)| health.alive());
    let enabled = settings.sound_captions && state.phase != Phase::Lobby && matches!(*screen, Screen::None | Screen::Chat);
    let Some((player, input, pose, _)) = player.filter(|_| enabled) else {
        recent.clear();
        sounds.clear();
        *visibility = Visibility::Hidden;
        return;
    };
    let now = time.elapsed_secs();
    recent.retain(|cue| cue.ends > now);
    for event in sounds.read() {
        if event.shooter == Some(player.id) || event.volume < 0.08 {
            continue;
        }
        let (sound, range) = match event.sfx {
            Sfx::Shot(_) | Sfx::ShotQuiet(_) | Sfx::EnemyShot | Sfx::CannonShot => ("Gunfire", 72.0),
            Sfx::Explosion | Sfx::Rumble | Sfx::Crack => ("Explosion", 85.0),
            Sfx::StepSoft | Sfx::Crawl => ("Footsteps", 6.0),
            sfx if sfx.footfall() => ("Footsteps", 14.0),
            Sfx::Growl => ("Husk growl", 26.0),
            Sfx::Clink => ("Grenade landing", 24.0),
            Sfx::DoorOpen | Sfx::DoorBreak => ("Door", 20.0),
            Sfx::Jet => ("Aircraft", 120.0),
            Sfx::Alarm => ("Alarm", 85.0),
            _ => continue,
        };
        let direction = if let Some(at) = event.at {
            let offset = at - pose.translation;
            if offset.length_squared() > range * range {
                continue;
            }
            let local = (Quat::from_rotation_y(-input.yaw) * offset).xz();
            if local.length_squared() < 0.6 * 0.6 {
                ""
            } else if local.x.abs() > local.y.abs() {
                if local.x > 0.0 { "right" } else { "left" }
            } else if local.y > 0.0 {
                "behind"
            } else {
                "ahead"
            }
        } else {
            ""
        };
        let starts = now + event.delay;
        let ends = starts + 1.7;
        if let Some(cue) = recent.iter_mut().find(|cue| cue.sound == sound && cue.direction == direction) {
            cue.ends = ends;
        } else {
            if recent.len() >= 3 {
                recent.pop_front();
            }
            recent.push_back(Caption { sound, direction, starts, ends });
        }
    }
    let caption = recent.iter().filter(|cue| cue.starts <= now).map(|cue| {
        if cue.direction.is_empty() { cue.sound.to_owned() } else { format!("{}  ·  {}", cue.sound, cue.direction) }
    }).collect::<Vec<_>>().join("\n");
    let shown = if caption.is_empty() { Visibility::Hidden } else { Visibility::Inherited };
    if *visibility != shown {
        *visibility = shown;
    }
    if text.0 != caption {
        text.0 = caption;
    }
}

#[allow(clippy::too_many_arguments)]
fn update(
    controls: Res<Controls>,
    settings: Res<Settings>,
    screen: Res<Screen>,
    rules: Res<Rules>,
    state: Res<MatchState>,
    hands: Res<Hands>,
    steady: Res<Steady>,
    view: Res<crate::view::ViewState>,
    (map, statics, content): (Res<Map>, Res<Statics>, Res<oz_sim::session::Content>),
    players: Query<(&Player, &Transform, &PlayerInput, &Health, &Mover), With<LocalPlayer>>,
    mut panel: Query<&mut Visibility, (With<StreakPanel>, Without<HandMeter>)>,
    mut slots: Query<(&StreakSlot, &Children, &mut BackgroundColor, &mut BorderColor)>,
    mut texts: Query<&mut Text, (Without<StreakText>, Without<HandText>, Without<HuntText>)>,
    mut streak_text: Query<&mut Text, (With<StreakText>, Without<HandText>, Without<HuntText>)>,
    (mut actions, mut ledge): (ResMut<crate::hud::HandActions>, ResMut<Ledge>),
    (mut meter, mut fill, mut hand_text, mut hunt_text): (
        Query<&mut Visibility, (With<HandMeter>, Without<StreakPanel>)>,
        Query<(&mut Node, &mut BackgroundColor), (With<HandFill>, Without<StreakSlot>)>,
        Query<&mut Text, (With<HandText>, Without<StreakText>, Without<HuntText>)>,
        Query<&mut Text, (With<HuntText>, Without<StreakText>, Without<HandText>)>,
    ),
) {
    let Ok((player, transform, input, health, mover)) = players.single() else {
        return;
    };
    let playing = *screen == Screen::None && health.alive();
    let key = |action: Action| settings.bindings.label(action);
    let set = |text: &mut Text, value: String| {
        if text.0 != value {
            text.0 = value;
        }
    };

    // Killstreaks.
    let show_streaks = rules.pvp && !rules.forging && playing && state.phase == Phase::Live;
    if let Ok(mut visibility) = panel.single_mut() {
        let wanted = if show_streaks { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
    if show_streaks {
        // Newest on top: that is the one the button calls in.
        let stack: Vec<u8> = player.rewards.iter().rev().copied().filter(|r| *r != 0).collect();
        let call = if controls.gamepad { controls.pad(GamepadButton::DPadRight) } else { key(Action::Killstreak) };
        for (slot, children, mut background, mut border) in &mut slots {
            let entry = stack.get(slot.0).copied();
            let line = match entry {
                Some(id) if slot.0 == 0 => format!("[{call}]  {}", killstreak::name(id)),
                Some(id) => killstreak::name(id).to_string(),
                None => "-".to_string(),
            };
            if let Some(mut text) = children.first().and_then(|c| texts.get_mut(*c).ok()) {
                set(&mut text, line);
            }
            let (fill, edge) = match entry {
                Some(_) if slot.0 == 0 => (Color::srgba(0.35, 0.28, 0.08, 0.9), Color::srgb(1.0, 0.8, 0.35)),
                Some(_) => (Color::srgba(0.06, 0.1, 0.13, 0.85), ui::ACCENT),
                None => (Color::srgba(0.02, 0.04, 0.06, 0.5), Color::srgba(0.3, 0.4, 0.42, 0.4)),
            };
            if background.0 != fill {
                background.0 = fill;
                *border = BorderColor::all(edge);
            }
        }
        let hardline = killstreak::hardline(&content, player);
        let next = killstreak::next_reward(&player.streaks, player.streak_progress, hardline);
        let mut progress = match next {
            Some((def, kills)) => format!("STREAK {}   NEXT: {} IN {}", player.streak, def.name, kills),
            None => format!("STREAK {}", player.streak),
        };
        // What the eyes in the sky are doing for (or against) your team right now.
        let (ours, theirs) = ((player.team as usize).min(1), 1 - (player.team as usize).min(1));
        for (seconds, what) in [
            (state.emp[ours], "EMP - RADAR DOWN"),
            (state.jam[ours], "RADAR JAMMED"),
            (state.nuke.map_or(0.0, |n| n.seconds), "TACTICAL NUKE"),
            (state.sweep[ours], "ADVANCED UAV"),
            (state.uav[ours], "UAV"),
            (state.emp[theirs], "ENEMY JAMMED"),
            (state.jam[theirs], "THEIR RADAR JAMMED"),
            (state.sweep[theirs], "ENEMY ADVANCED UAV"),
        ] {
            if seconds > 0.0 {
                progress.push_str(&format!("\n{what}  {:.0}s", seconds.ceil()));
            }
        }
        if let Ok(mut text) = streak_text.single_mut() {
            set(&mut text, progress);
        }
    }

    // The meter under the crosshair: just the gauge and a word. What the buttons do goes in
    // the strip bottom left, and a vault shows as a chevron over the ledge itself.
    let pin_key = if controls.gamepad { controls.pad(GamepadButton::West) } else { key(Action::Reload) };
    let mut offered: Vec<(String, String)> = Vec::new();
    let mut over = None;
    let (shown, fraction, color, line) = if let Some(cooked) = hands.cooking.filter(|_| playing) {
        let left = (hands.fuse - cooked).max(0.0);
        let fraction = if hands.live { left / hands.fuse.max(0.01) } else { 1.0 };
        let color = if hands.live && left < 0.6 { ui::WARN } else { Color::srgb(1.0, 0.8, 0.35) };
        let gear_key = if controls.gamepad { controls.pad(GamepadButton::RightTrigger) } else { key(Action::Gear) };
        offered.push((gear_key, "RELEASE TO THROW".into()));
        offered.push((pin_key, if hands.live { "PIN BACK".into() } else { "PUT AWAY".into() }));
        (true, fraction, color, if hands.live { format!("{left:.1}") } else { String::new() })
    } else if view.scoped > 0.5 && playing {
        let stab = if controls.gamepad { controls.pad(GamepadButton::LeftThumb) } else { key(Action::Sprint) };
        if steady.left > 0.0 {
            (true, steady.left / steady.total.max(0.01), ui::GOOD, "STEADY".to_string())
        } else if steady.cooldown > 0.0 {
            (true, 1.0 - steady.cooldown / 2.0, ui::DIM, String::new())
        } else {
            offered.push((stab, format!("HOLD BREATH  {:.0}s", Steady::duration(input.stance))));
            (false, 1.0, ui::ACCENT, String::new())
        }
    } else {
        if playing && mover.grounded && input.stance != stance::PRONE && mover.vault.is_none() {
            // Something low ahead to go over?
            let wish = Quat::from_rotation_y(input.yaw) * Vec3::new(controls.movement.x, 0.0, -controls.movement.y);
            let dir = if wish.length() > 0.2 { wish } else { Quat::from_rotation_y(input.yaw) * Vec3::NEG_Z };
            let flat = Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero();
            if let Some((_, top)) = oz_sim::player::vault_target(&map, &statics, transform.translation, dir)
                && let Some((d, _)) = statics.raycast(transform.translation + Vec3::Y * 0.35, flat, 0.9)
            {
                let at = transform.translation + flat * (d + 0.1);
                over = Some(Vec3::new(at.x, top, at.z));
                offered.push((if controls.gamepad { controls.pad(GamepadButton::South) } else { key(Action::Jump) }, "VAULT".into()));
            }
        }
        (false, 0.0, ui::TEXT, String::new())
    };
    if playing && state.missile_guidance.contains(&player.id) {
        offered.push((if controls.gamepad { controls.pad(GamepadButton::LeftTrigger2) } else { key(Action::Aim) }, "AIM TO GUIDE DRONE MISSILE".into()));
    }
    if actions.0 != offered {
        actions.0 = offered;
    }
    ledge.0 = over;
    if let Ok(mut visibility) = meter.single_mut() {
        let wanted = if shown { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
    if let Ok((mut node, mut background)) = fill.single_mut() {
        let width = Val::Percent(fraction.clamp(0.0, 1.0) * 100.0);
        if node.width != width {
            node.width = width;
        }
        if background.0 != color {
            background.0 = color;
        }
    }
    if let Ok(mut text) = hand_text.single_mut() {
        set(&mut text, line);
    }

    // Terrorist hunt status, and the clock in a timed match.
    if let Ok(mut text) = hunt_text.single_mut() {
        let live = matches!(state.phase, Phase::Live);
        let mut parts = Vec::new();
        if rules.hunt && live {
            parts.push(format!("HOSTILES  {}      SQUAD LIVES  {}", state.hostiles, state.lives));
        }
        if rules.pvp && live && rules.time_limit > 0.0 {
            let left = state.time_left.max(0.0).ceil() as u32;
            parts.push(format!("TIME  {}:{:02}", left / 60, left % 60));
        }
        set(&mut text, parts.join("      "));
    }
}

/// Pixels per metre in the baked map image.
const MAP_RES: f32 = 2.0;

/// Draws the map from above once per match: building footprints, walls and tall solids,
/// low cover, team bases and ladders.
fn bake_minimap(map: &oz_core::worldgen::World) -> (Image, f32) {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let extent = map.recipe.half_extent.max(1.0);
    let size = ((extent * 2.0 * MAP_RES) as usize).clamp(4, if map.war.is_some() { 1800 } else { 640 });
    let pixels_per_meter = size as f32 / (extent * 2.0);
    let mut pixels = vec![0u8; size * size * 4];
    // Ground cut out of cliffs: what is open is drawn, and the water round it.
    if map.land.is_some() {
        for v in 0..size {
            for u in 0..size {
                let p = Vec2::new((u as f32 + 0.5) / pixels_per_meter - extent, (v as f32 + 0.5) / pixels_per_meter - extent);
                let color = if !map.cut_off(p) {
                    if map.height(p.x, p.y) < map.water { [22, 52, 70, 220] } else { [48, 58, 58, 230] }
                } else if map.rock(p) < 1.6 {
                    [118, 126, 116, 235]
                } else {
                    continue;
                };
                let i = (v * size + u) * 4;
                pixels[i..i + 4].copy_from_slice(&color);
            }
        }
    }
    // Open country: the lie of the land (slopes shaded, lit from the north-west), the river and
    // the roads.
    if map.land.is_none() && (map.war.is_some() || !map.paving.is_empty()) {
        let rows = oz_core::spread::spread(size, |v| {
            let mut row = Vec::with_capacity(size * 4);
            for u in 0..size {
                let (x, z) = ((u as f32 + 0.5) / pixels_per_meter - extent, (v as f32 + 0.5) / pixels_per_meter - extent);
                let y = map.height(x, z);
                let color = if y < map.water {
                    // (Paler over the shallows: where the island ends.)
                    let deep = ((map.water - y) / 5.0).clamp(0.0, 1.0);
                    let c = |shallow: f32, open: f32| (shallow + (open - shallow) * deep.sqrt()) as u8;
                    [c(48.0, 18.0), c(110.0, 48.0), c(128.0, 70.0), 235]
                } else {
                    let slope = (y - map.height(x - 1.5, z - 1.5)).clamp(-1.6, 1.6) * 16.0;
                    let high = (y * 1.1).clamp(-6.0, 34.0);
                    let c = |base: f32| (base + slope + high).clamp(10.0, 200.0) as u8;
                    [c(50.0), c(62.0), c(50.0), 235]
                };
                row.extend(color);
            }
            row
        });
        pixels = rows.concat();
        for (paint, corners) in &map.paving {
            let color = if matches!(paint, Paint::Dark | Paint::Slate | Paint::Concrete) { [122, 122, 116, 245] } else { [134, 118, 86, 245] };
            let [a, b, c] = corners.map(|p| (p.xz() + extent) * pixels_per_meter);
            let (low, high) = (a.min(b).min(c).floor().max(Vec2::ZERO), a.max(b).max(c).ceil().min(Vec2::splat(size as f32)));
            let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
            for v in low.y as usize..high.y as usize {
                for u in low.x as usize..high.x as usize {
                    let p = Vec2::new(u as f32 + 0.5, v as f32 + 0.5);
                    let (d, e, f) = (side(a, b, p), side(b, c, p), side(c, a, p));
                    if (d >= -0.5 && e >= -0.5 && f >= -0.5) || (d <= 0.5 && e <= 0.5 && f <= 0.5) {
                        let i = (v * size + u) * 4;
                        pixels[i..i + 4].copy_from_slice(&color);
                    }
                }
            }
        }
    }
    // Blocks may stand at an angle: every pixel of their extent whose middle is in them.
    let turned = |b: &oz_core::collide::Aabb, pixels: &mut [u8], color: [u8; 4]| {
        let (sin, cos) = b.yaw.sin_cos();
        let reach = b.half.x.max(b.half.z) * std::f32::consts::SQRT_2;
        let to = |v: f32| (((v + extent) * pixels_per_meter).floor().max(0.0) as usize).min(size - 1);
        let slack = 0.5 / pixels_per_meter;
        for v in to(b.center.z - reach)..=to(b.center.z + reach) {
            for u in to(b.center.x - reach)..=to(b.center.x + reach) {
                let (x, z) = ((u as f32 + 0.5) / pixels_per_meter - extent - b.center.x, (v as f32 + 0.5) / pixels_per_meter - extent - b.center.z);
                if (x * cos - z * sin).abs() <= b.half.x + slack && (x * sin + z * cos).abs() <= b.half.z + slack {
                    let i = (v * size + u) * 4;
                    pixels[i..i + 4].copy_from_slice(&color);
                }
            }
        }
    };
    const SHADES: [[u8; 4]; 3] = [[40, 54, 60, 235], [92, 108, 98, 230], [150, 172, 172, 255]];
    let shade = |b: &oz_core::collide::Aabb| {
        let rise = b.top() - map.height(b.center.x, b.center.z);
        if b.half.x > 1.5 && b.half.z > 1.5 && rise < 0.5 { Some(0) } else if rise > 1.6 { Some(2) } else if rise > 0.5 { Some(1) } else { None }
    };
    for layer in 0..3 {
        for b in map.blocks.iter().filter(|b| b.solid && b.aabb.yaw != 0.0).map(|b| &b.aabb) {
            if shade(b) == Some(layer) {
                turned(b, &mut pixels, SHADES[layer]);
            }
        }
    }
    let mut fill = |x0: f32, z0: f32, x1: f32, z1: f32, color: [u8; 4]| {
        let to = |v: f32| (((v + extent) * pixels_per_meter).floor().max(0.0) as usize).min(size - 1);
        for v in to(z0)..=to(z1) {
            for u in to(x0)..=to(x1) {
                let i = (v * size + u) * 4;
                pixels[i..i + 4].copy_from_slice(&color);
            }
        }
    };
    // Floors first (foundations and slabs), then low cover, then anything tall on top.
    let mut layers: [Vec<(f32, f32, f32, f32)>; 3] = Default::default();
    for b in map.blocks.iter().filter(|b| b.solid && b.aabb.yaw == 0.0).map(|b| &b.aabb) {
        if let Some(layer) = shade(b) {
            layers[layer].push((b.center.x - b.half.x, b.center.z - b.half.z, b.center.x + b.half.x, b.center.z + b.half.z));
        }
    }
    for prop in &map.props {
        // Tree trunks and posts would only speckle a map this large.
        if let Some(half) = prop.solid_half().filter(|h| map.war.is_none() || h.x.max(h.z) > 0.7) {
            layers[if half.y * 2.0 > 1.6 { 2 } else { 1 }].push((prop.pos.x - half.x, prop.pos.z - half.z, prop.pos.x + half.x, prop.pos.z + half.z));
        }
    }
    for clutter in &map.clutter {
        let (c, h) = (clutter.pos, clutter.half());
        layers[1].push((c.x - h.x, c.z - h.z, c.x + h.x, c.z + h.z));
    }
    for (layer, color) in layers.iter().zip(SHADES) {
        for &(x0, z0, x1, z1) in layer {
            fill(x0, z0, x1, z1, color);
        }
    }
    // Points of interest: team bases and the ladders up to the roofs.
    for (team, color) in [(0usize, [64u8, 204, 209, 255]), (1, [242, 133, 107, 255])] {
        for p in map.team_spawns[team].iter().filter(|_| map.war.is_none()) {
            fill(p.x - 1.2, p.y - 1.2, p.x + 1.2, p.y + 1.2, color);
        }
    }
    for ladder in &map.ladders {
        fill(ladder.foot.x - 0.6, ladder.foot.z - 0.6, ladder.foot.x + 0.6, ladder.foot.z + 0.6, [255, 204, 102, 255]);
    }
    let image = Image::new(
        Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    );
    (image, extent)
}

#[cfg(test)]
mod radar_tests {
    use super::*;

    #[test]
    fn minimap_zoom_and_heading_apply_to_world_offsets() {
        let mut settings = Settings::default();
        let yaw_west = std::f32::consts::FRAC_PI_2;
        let west = Vec2::new(-10.0, 0.0);
        let north_up = RadarLayout::new(&settings, yaw_west, false);
        assert_eq!(north_up.project(west), Vec2::new(-10.0 * north_up.pixels_per_meter(), 0.0));

        settings.minimap_zoom = 2;
        settings.minimap_heading = true;
        let heading_up = RadarLayout::new(&settings, yaw_west, false);
        assert_eq!(heading_up.range, north_up.range * 0.5);
        let ahead = heading_up.project(west);
        assert!(ahead.x.abs() < 0.0001);
        assert!((ahead.y + north_up.project(west).length() * 2.0).abs() < 0.0001);
    }
}

/// Keeps world geometry aligned with the radar's contacts and player arrow.
fn minimap(
    mut commands: Commands,
    map: Res<Map>,
    mut images: ResMut<Assets<Image>>,
    players: Query<(&Transform, &PlayerInput, &Player, Has<LocalPlayer>), (Without<MinimapPivot>, Without<RadarArrow>)>,
    mut pivots: Query<(Entity, Option<&Children>, &mut UiTransform), (With<MinimapPivot>, Without<RadarArrow>)>,
    mut arrows: Query<&mut UiTransform, (With<RadarArrow>, Without<MinimapPivot>)>,
    mut layers: Query<(&MinimapImage, &mut Node)>,
    mut frames: Query<&mut Node, (With<RadarFrame>, Without<MinimapImage>)>,
    (state, rules): (Res<MatchState>, Res<Rules>),
    (settings, spectate, subject): (Res<Settings>, Res<crate::spectate::Spectate>, Res<crate::view::ViewSubject>),
) {
    let Ok((pivot, children, mut pivot_pose)) = pivots.single_mut() else { return };
    let target = subject.0.or_else(|| spectate.enabled.then_some(spectate.target).flatten());
    let pick = target.and_then(|entity| players.get(entity).ok()).or_else(|| players.iter().find(|(.., local)| *local));
    let Some((me, input, player, _)) = pick else { return };
    let radar = RadarLayout::new(&settings, input.yaw, map.war.is_some());
    if let Ok(mut frame) = frames.single_mut() {
        crate::hud::set(&mut frame.width, Val::Px(radar.size));
        crate::hud::set(&mut frame.height, Val::Px(radar.size));
    }
    // An enemy EMP blanks the map under the radar too.
    let jammed = rules.pvp && state.emp[(player.team as usize).min(1)] > 0.0;
    let shown = if jammed { Display::None } else { Display::Flex };
    let scale = radar.pixels_per_meter();
    crate::hud::set(&mut pivot_pose.rotation, Rot2::radians(radar.rotation));
    if children.is_none_or(|c| c.is_empty()) {
        let (image, extent) = bake_minimap(&map.0);
        let handle = images.add(image);
        let side = extent * 2.0 * scale;
        commands.spawn((
            MinimapImage { extent },
            ImageNode::new(handle),
            Node { position_type: PositionType::Absolute, width: Val::Px(side), height: Val::Px(side), ..default() },
            ChildOf(pivot),
        ));
        return;
    }
    for mut arrow in &mut arrows {
        crate::hud::set(&mut arrow.rotation, Rot2::radians(radar.rotation - input.yaw));
    }
    for (layer, mut node) in &mut layers {
        if node.display != shown {
            node.display = shown;
        }
        let side = Val::Px(layer.extent * 2.0 * scale);
        crate::hud::set(&mut node.width, side);
        crate::hud::set(&mut node.height, side);
        let left = Val::Px(-(me.translation.x + layer.extent) * scale);
        let top = Val::Px(-(me.translation.z + layer.extent) * scale);
        if node.left != left || node.top != top {
            node.left = left;
            node.top = top;
        }
    }
}

/// Turns a loot pickup's model slowly (the pickup itself is placed by the network).
#[derive(Component)]
pub struct LootSpin;

#[derive(Resource, Default)]
pub(crate) struct PickupModels(std::collections::HashMap<GearAppearance, crate::art::Baked>);

impl PickupModels {
    pub(crate) fn get(&mut self, gear: GearAppearance, art: &crate::art::Art, meshes: &mut Assets<Mesh>) -> &crate::art::Baked {
        self.0.entry(gear).or_insert_with(|| art.bake(&gear.model(), meshes))
    }
}

fn ammo_case() -> BlockModel {
    let mut model = BlockModel::new()
        .cube(Paint::Dark, [0.0, 0.07, 0.0], [0.61, 0.14, 0.4])
        .cube(Paint::Green, [0.0, 0.15, 0.178], [0.61, 0.15, 0.048])
        .cube(Paint::Green, [0.0, 0.15, -0.178], [0.61, 0.15, 0.048])
        .cube(Paint::Iron, [-0.285, 0.15, 0.0], [0.045, 0.17, 0.39])
        .cube(Paint::Iron, [0.285, 0.15, 0.0], [0.045, 0.17, 0.39])
        .cube(Paint::Dark, [0.0, 0.12, 0.23], [0.16, 0.065, 0.09])
        .cube(Paint::Gold, [0.0, 0.08, 0.0], [0.39, 0.055, 0.414])
        .cube(Paint::Gold, [0.0, 0.16, -0.205], [0.32, 0.065, 0.016]);
    for x in [-0.19, -0.065, 0.065, 0.19] {
        model = model.cylinder(Paint::Gold, [x, 0.18, 0.02], [0.095, 0.25, 0.095]).rotated([90.0, 0.0, 0.0])
            .cone(Paint::Copper, [x, 0.18, -0.135], [0.092, 0.10, 0.092]).rotated([-90.0, 0.0, 0.0]);
    }
    model
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum GearAppearance {
    Frag,
    Smoke,
    Flash,
    Mine,
    Stim,
    Knife,
    Ammo,
    Armor,
}

impl From<&GearKind> for GearAppearance {
    fn from(kind: &GearKind) -> Self {
        match kind {
            GearKind::Frag { .. } => Self::Frag,
            GearKind::Smoke { .. } => Self::Smoke,
            GearKind::Flash { .. } => Self::Flash,
            GearKind::Mine { .. } => Self::Mine,
            GearKind::Stim { .. } => Self::Stim,
            GearKind::Knife { .. } => Self::Knife,
            GearKind::Ammo { .. } => Self::Ammo,
        }
    }
}

impl GearAppearance {
    fn model(self) -> BlockModel {
        let body = BlockModel::new();
        match self {
            Self::Frag => {
                let mut frag = body.cylinder(Paint::Dark, [0.0, 0.20, 0.0], [0.29, 0.31, 0.29]);
                for (y, width) in [(0.095, 0.30), (0.18, 0.35), (0.265, 0.34), (0.34, 0.26)] {
                    frag = frag.cylinder(Paint::Shell, [0.0, y, 0.0], [width, 0.068, width]);
                }
                frag.cylinder(Paint::Iron, [0.0, 0.405, 0.0], [0.14, 0.105, 0.14])
                    .cube(Paint::Steel, [0.055, 0.458, 0.0], [0.24, 0.045, 0.072])
                    .segment(Paint::Steel, [0.16, 0.45, 0.0], [0.214, 0.17, 0.0], 0.046)
                    .segment(Paint::Gold, [-0.058, 0.43, 0.013], [-0.164, 0.45, 0.013], 0.025)
                    .segment(Paint::Gold, [-0.164, 0.45, 0.013], [-0.199, 0.396, 0.013], 0.026)
                    .segment(Paint::Gold, [-0.199, 0.396, 0.013], [-0.14, 0.365, 0.013], 0.026)
                    .segment(Paint::Gold, [-0.14, 0.365, 0.013], [-0.11, 0.41, 0.013], 0.026)
            }
            Self::Smoke | Self::Flash => {
                let (paint, band) = if self == Self::Smoke { (Paint::Teal, Paint::White) } else { (Paint::Steel, Paint::Gold) };
                body.cylinder(paint, [0.0, 0.24, 0.0], [0.24, 0.43, 0.24])
                    .cylinder(band, [0.0, 0.31, 0.0], [0.247, 0.055, 0.247])
                    .cylinder(band, [0.0, 0.168, 0.0], [0.247, 0.024, 0.247])
                    .cylinder(Paint::Dark, [0.0, 0.065, 0.0], [0.25, 0.07, 0.25])
                    .cylinder(Paint::Dark, [0.0, 0.444, 0.0], [0.25, 0.065, 0.25])
                    .segment(Paint::Iron, [0.02, 0.48, 0.0], [0.143, 0.33, 0.0], 0.04)
            }
            Self::Mine => body
                .cylinder(Paint::Iron, [0.0, 0.075, 0.0], [0.59, 0.14, 0.59])
                .cylinder(Paint::Teal, [0.0, 0.158, 0.0], [0.49, 0.045, 0.49])
                .cylinder(Paint::Dark, [0.0, 0.19, 0.0], [0.21, 0.055, 0.21])
                .cylinder(Paint::Red, [0.0, 0.232, 0.0], [0.10, 0.025, 0.10]),
            Self::Stim => body
                .cylinder(Paint::Aether, [0.0, 0.18, 0.0], [0.17, 0.28, 0.17]).rotated([0.0, 0.0, -27.0])
                .segment(Paint::Steel, [-0.105, 0.0, 0.0], [-0.034, 0.24, 0.0], 0.042)
                .cylinder(Paint::White, [0.066, 0.31, 0.0], [0.17, 0.05, 0.17]).rotated([0.0, 0.0, -27.0])
                .cylinder(Paint::Iron, [-0.07, 0.055, 0.0], [0.16, 0.05, 0.16]).rotated([0.0, 0.0, -27.0]),
            Self::Knife => body
                .cube(Paint::Dark, [-0.18, 0.10, 0.0], [0.22, 0.08, 0.10])
                .cube(Paint::Iron, [-0.045, 0.10, 0.0], [0.046, 0.075, 0.16])
                .cube(Paint::Metal, [0.083, 0.10, 0.0], [0.24, 0.039, 0.101])
                .shard(Paint::Bone, [0.221, 0.10, 0.0], [0.185, 0.04, 0.103]),
            Self::Ammo => ammo_case(),
            Self::Armor => body
                .cube(Paint::Dark, [0.0, 0.24, 0.0], [0.55, 0.42, 0.15])
                .shard(Paint::Steel, [0.0, 0.27, -0.07], [0.53, 0.50, 0.14])
                .cube(Paint::Iron, [-0.16, 0.448, 0.0], [0.13, 0.13, 0.17])
                .cube(Paint::Iron, [0.16, 0.448, 0.0], [0.13, 0.13, 0.17])
                .cube(Paint::Blue, [0.0, 0.32, -0.14], [0.22, 0.046, 0.014])
                .cube(Paint::Blue, [0.0, 0.23, -0.14], [0.14, 0.038, 0.014]),
        }
    }
}

/// Extraction's valuables: a data shard, a cash case, a gold ingot, a neural chip, a
/// prototype core, or a fallen robot's loot bag.
fn valuable_model(kind: u8) -> BlockModel {
    use oz_sim::extraction::valuable;
    let body = BlockModel::new();
    match kind {
        valuable::SHARD => body
            .cube(Paint::Screen, [0.0, 0.08, 0.0], [0.22, 0.04, 0.32])
            .cube(Paint::Aether, [0.0, 0.105, 0.0], [0.16, 0.012, 0.24])
            .cube(Paint::Gold, [0.0, 0.08, 0.17], [0.12, 0.03, 0.04]),
        valuable::CASH => body
            .cube(Paint::Dark, [0.0, 0.2, 0.0], [0.62, 0.36, 0.16])
            .cube(Paint::Iron, [0.0, 0.2, 0.0], [0.64, 0.05, 0.17])
            .cube(Paint::Iron, [0.0, 0.41, 0.0], [0.2, 0.06, 0.05])
            .cube(Paint::Green, [0.22, 0.28, -0.085], [0.06, 0.04, 0.01]),
        valuable::GOLD => body
            .cube(Paint::Gold, [-0.13, 0.07, 0.0], [0.22, 0.12, 0.42])
            .cube(Paint::Gold, [0.13, 0.07, 0.0], [0.22, 0.12, 0.42])
            .cube(Paint::Glow, [0.0, 0.19, 0.0], [0.22, 0.12, 0.42]),
        valuable::CHIP => body
            .cube(Paint::Dark, [0.0, 0.06, 0.0], [0.3, 0.05, 0.3])
            .cube(Paint::Violet, [0.0, 0.09, 0.0], [0.18, 0.02, 0.18])
            .cube(Paint::Gold, [0.0, 0.06, 0.0], [0.36, 0.02, 0.06])
            .cube(Paint::Gold, [0.0, 0.06, 0.0], [0.06, 0.02, 0.36]),
        valuable::CORE => body
            .cylinder(Paint::Steel, [0.0, 0.1, 0.0], [0.42, 0.2, 0.42])
            .cylinder(Paint::Aether, [0.0, 0.34, 0.0], [0.26, 0.3, 0.26])
            .cylinder(Paint::Steel, [0.0, 0.52, 0.0], [0.42, 0.08, 0.42]),
        _ => body
            .cube(Paint::Navy, [0.0, 0.22, 0.0], [0.56, 0.42, 0.34])
            .cube(Paint::Dark, [0.0, 0.45, 0.0], [0.3, 0.06, 0.1])
            .cube(Paint::Glow, [0.0, 0.3, -0.175], [0.2, 0.08, 0.01]),
    }
}

/// A white case with a green cross that glows.
fn repair_model() -> BlockModel {
    BlockModel::new()
        .cube(Paint::White, [0.0, 0.0, 0.0], [0.46, 0.32, 0.2])
        .cube(Paint::Dark, [0.0, 0.19, 0.0], [0.18, 0.05, 0.06])
        .cube(Paint::Green, [0.0, 0.0, 0.0], [0.22, 0.07, 0.24])
        .cube(Paint::Green, [0.0, 0.0, 0.0], [0.07, 0.22, 0.24])
}

/// A caged cell: red for damage, violet for speed.
fn boost_model(kind: u8) -> BlockModel {
    let glow = if kind == oz_sim::custom::boost::POWER { Paint::Red } else { Paint::Violet };
    BlockModel::new()
        .shard(glow, [0.0, 0.0, 0.0], [0.34, 0.34, 0.34])
        .cube(Paint::Dark, [0.0, 0.2, 0.0], [0.3, 0.05, 0.3])
        .cube(Paint::Dark, [0.0, -0.2, 0.0], [0.3, 0.05, 0.3])
        .cube(Paint::Metal, [0.17, 0.0, 0.0], [0.04, 0.4, 0.04])
        .cube(Paint::Metal, [-0.17, 0.0, 0.0], [0.04, 0.4, 0.04])
        .cube(Paint::Metal, [0.0, 0.0, 0.17], [0.04, 0.4, 0.04])
        .cube(Paint::Metal, [0.0, 0.0, -0.17], [0.04, 0.4, 0.04])
}

/// Models for weapons and gear left on the ground.
fn dress_loot(
    mut commands: Commands,
    art: Res<crate::art::Art>,
    content: Res<Content>,
    mut guns: ResMut<crate::avatar::GunCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut models: ResMut<PickupModels>,
    added: Query<(Entity, &oz_sim::loot::Pickup), Added<oz_sim::loot::Pickup>>,
) {
    use oz_sim::loot::Loot;
    for (entity, pickup) in &added {
        let baked = match pickup.loot {
            Loot::Weapon { index, parts, .. } => guns.get(&art, &mut meshes, &content, index, parts),
            Loot::Ammo => Some(models.get(GearAppearance::Ammo, &art, &mut meshes).clone()),
            Loot::Armor => Some(models.get(GearAppearance::Armor, &art, &mut meshes).clone()),
            Loot::Gear(index) => content.gear.get(index as usize).map(|gear| models.get(GearAppearance::from(&gear.kind), &art, &mut meshes).clone()),
            Loot::Valuable { kind, .. } => Some(art.bake(&valuable_model(kind), &mut meshes)),
            Loot::Health => Some(art.bake(&repair_model(), &mut meshes)),
            Loot::Boost { kind, .. } => Some(art.bake(&boost_model(kind), &mut meshes)),
            Loot::Supply { .. } => {
                // A banded wooden crate with a medical cross, and a parachute over it while it falls.
                // An open-topped box (dark inside), a lid that comes off once it is empty, and
                // a light on the side for each resupply left in it.
                let body = BlockModel::new()
                    .cube(Paint::Dark, [0.0, 0.42, 0.0], [0.9, 0.78, 0.7])
                    .cube(Paint::Wood, [0.0, 0.06, 0.0], [1.0, 0.12, 0.8])
                    .cube(Paint::Wood, [0.0, 0.42, -0.375], [1.0, 0.84, 0.05])
                    .cube(Paint::Wood, [0.0, 0.42, 0.375], [1.0, 0.84, 0.05])
                    .cube(Paint::Wood, [-0.475, 0.42, 0.0], [0.05, 0.84, 0.8])
                    .cube(Paint::Wood, [0.475, 0.42, 0.0], [0.05, 0.84, 0.8])
                    .cube(Paint::Iron, [0.0, 0.2, 0.0], [1.02, 0.07, 0.82])
                    .cube(Paint::Iron, [0.0, 0.66, 0.0], [1.02, 0.07, 0.82])
                    .cube(Paint::Bone, [0.0, 0.42, -0.406], [0.34, 0.1, 0.01])
                    .cube(Paint::Bone, [0.0, 0.42, -0.406], [0.1, 0.34, 0.01]);
                let lid = BlockModel::new().cube(Paint::Wood, [0.0, 0.87, 0.0], [1.04, 0.06, 0.84]).cube(Paint::Iron, [0.0, 0.905, 0.0], [0.2, 0.02, 0.84]);
                let chute = BlockModel::new()
                    .cone(Paint::Coral, [0.0, 4.2, 0.0], [3.4, 1.3, 3.4])
                    .cylinder(Paint::Bone, [0.0, 3.62, 0.0], [3.3, 0.06, 3.3]);
                commands.entity(entity).insert(Visibility::Inherited);
                let crate_root = commands.spawn((Transform::default(), Visibility::Inherited, ChildOf(entity))).id();
                art.spawn(&mut commands, crate_root, &art.bake(&body, &mut meshes));
                let lid_root = commands.spawn((CrateLid, Transform::default(), Visibility::Inherited, ChildOf(entity))).id();
                art.spawn(&mut commands, lid_root, &art.bake(&lid, &mut meshes));
                for i in 0..oz_sim::killstreak::CRATE_USES {
                    commands.spawn((
                        CrateCell(i),
                        Mesh3d(art.primitive(Shape::Cube)),
                        MeshMaterial3d(art.paint(Paint::Green)),
                        Transform::from_xyz(0.51, 0.58 - i as f32 * 0.2, 0.0).with_scale(Vec3::new(0.02, 0.12, 0.3)),
                        bevy::light::NotShadowCaster,
                        ChildOf(entity),
                    ));
                }
                let canopy = commands.spawn((Parachute, Transform::default(), Visibility::Inherited, ChildOf(entity))).id();
                art.spawn(&mut commands, canopy, &art.bake(&chute, &mut meshes));
                for (x, z) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                    commands.spawn((
                        ChuteRope { crate_anchor: Vec3::new(x * 0.45, 0.84, z * 0.35), canopy_anchor: Vec3::new(x * 1.10, 3.61, z * 1.10) },
                        Mesh3d(art.primitive(Shape::Cube)),
                        MeshMaterial3d(art.paint(Paint::Bone)),
                        Transform::default(),
                        Visibility::Hidden,
                        bevy::light::NotShadowCaster,
                        ChildOf(entity),
                    ));
                }
                continue;
            }
        };
        commands.entity(entity).insert(Visibility::Inherited);
        let lift = if matches!(pickup.loot, Loot::Weapon { .. }) { 0.55 } else { 0.05 };
        let spin = commands.spawn((LootSpin, Transform::from_xyz(0.0, lift, 0.0), Visibility::Inherited, ChildOf(entity))).id();
        if let Some(baked) = baked {
            art.spawn(&mut commands, spin, &baked);
        }
        let paint = match pickup.loot {
            Loot::Weapon { .. } => Paint::Glow,
            Loot::Ammo => Paint::Spark,
            Loot::Armor => Paint::Blue,
            Loot::Valuable { .. } => Paint::Violet,
            _ => Paint::Aether,
        };
        commands.spawn((
            Mesh3d(art.primitive(Shape::Cylinder)),
            MeshMaterial3d(art.paint(paint)),
            Transform::from_xyz(0.0, 0.02, 0.0).with_scale(Vec3::new(0.44, 0.02, 0.44)),
            bevy::light::NotShadowCaster,
            ChildOf(entity),
        ));
    }
}

/// A falling supply crate's canopy: swaying on the way down, packed away once it lands.
#[derive(Component)]
struct Parachute;

#[derive(Component)]
struct ChuteRope {
    crate_anchor: Vec3,
    canopy_anchor: Vec3,
}

/// A supply crate's lid (off once it is empty) and its lights, one per resupply left.
#[derive(Component)]
struct CrateLid;

#[derive(Component)]
struct CrateCell(u8);

/// Lights and lid follow how many resupplies are left in each crate.
fn crate_state(crates: Query<(&oz_sim::loot::Pickup, &Children)>, mut lids: Query<&mut Visibility, (With<CrateLid>, Without<CrateCell>)>, mut cells: Query<(&CrateCell, &mut Visibility), Without<CrateLid>>) {
    for (pickup, children) in &crates {
        let oz_sim::loot::Loot::Supply { uses, .. } = pickup.loot else { continue };
        for child in children.iter() {
            if let Ok(mut lid) = lids.get_mut(child) {
                let wanted = if uses > 0 { Visibility::Inherited } else { Visibility::Hidden };
                if *lid != wanted {
                    *lid = wanted;
                }
            }
            if let Ok((cell, mut shown)) = cells.get_mut(child) {
                let wanted = if cell.0 < uses { Visibility::Inherited } else { Visibility::Hidden };
                if *shown != wanted {
                    *shown = wanted;
                }
            }
        }
    }
}

/// Next to one of your team's crates with something left in it: the prompt to open it.
fn supply_prompt(
    controls: Res<Controls>,
    settings: Res<Settings>,
    players: Query<(&Player, &Transform, &Health), With<LocalPlayer>>,
    crates: Query<(&Transform, &oz_sim::loot::Pickup)>,
    mut actions: ResMut<crate::hud::HandActions>,
) {
    let Ok((me, at, health)) = players.single() else { return };
    if !health.alive() {
        return;
    }
    let near = crates.iter().find_map(|(t, p)| match p.loot {
        oz_sim::loot::Loot::Supply { team, uses } if team == me.team && uses > 0 && t.translation.distance(at.translation) < 2.2 => Some(uses),
        _ => None,
    });
    if let Some(uses) = near {
        let key = if controls.gamepad { controls.pad(GamepadButton::West) } else { settings.bindings.label(Action::Interact) };
        actions.0.insert(0, (key, format!("RESUPPLY  ({uses} LEFT)")));
    }
}

fn sway_chutes(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<oz_sim::session::Statics>,
    crates: Query<(&Transform, &Children), (With<oz_sim::loot::Pickup>, Without<Parachute>, Without<ChuteRope>)>,
    mut chutes: Query<(&mut Transform, &mut Visibility), (With<Parachute>, Without<ChuteRope>)>,
    mut ropes: Query<(&ChuteRope, &mut Transform, &mut Visibility), Without<Parachute>>,
) {
    let t = time.elapsed_secs();
    let rotation = Quat::from_rotation_z((t * 1.3).sin() * 0.08) * Quat::from_rotation_x((t * 0.9).cos() * 0.06);
    for (at, children) in &crates {
        let p = at.translation;
        let ground = map.height(p.x, p.z).max(statics.support(p.x, p.z, p.y + 0.3));
        let falling = p.y - ground > 0.15;
        let wanted = if falling { Visibility::Inherited } else { Visibility::Hidden };
        for child in children.iter() {
            if let Ok((mut transform, mut visibility)) = chutes.get_mut(child) {
                if *visibility != wanted {
                    *visibility = wanted;
                }
                transform.rotation = rotation;
            }
            if let Ok((rope, mut transform, mut visibility)) = ropes.get_mut(child) {
                if *visibility != wanted {
                    *visibility = wanted;
                }
                if falling {
                    let top = rotation * rope.canopy_anchor;
                    let line = top - rope.crate_anchor;
                    transform.translation = rope.crate_anchor + line * 0.5;
                    transform.rotation = Quat::from_rotation_arc(Vec3::Y, line.normalize());
                    transform.scale = Vec3::new(0.023, line.length(), 0.023);
                }
            }
        }
    }
}

fn spin_loot(time: Res<Time>, mut spins: Query<&mut Transform, With<LootSpin>>) {
    let t = time.elapsed_secs();
    for mut transform in &mut spins {
        transform.rotation = Quat::from_rotation_y(t * 1.2);
    }
}

/// Scavenge: near a gun with both hands full, Use swaps for it.
fn loot_prompt(
    controls: Res<Controls>,
    settings: Res<Settings>,
    screen: Res<Screen>,
    content: Res<Content>,
    rules: Res<Rules>,
    players: Query<(&Player, &Transform, &Arsenal, &Health), With<LocalPlayer>>,
    pickups: Query<(&Transform, &oz_sim::loot::Pickup)>,
    mut orders: MessageWriter<CommandEvent>,
    mut actions: ResMut<crate::hud::HandActions>,
) {
    use oz_sim::loot::Loot;
    let Ok((me, transform, arsenal, health)) = players.single() else { return };
    if !(rules.loot || rules.hunt) || !health.alive() || *screen != Screen::None {
        return;
    }
    let owned = (0..arsenal.weapons.len()).filter(|i| arsenal.owns(*i)).count();
    let near = pickups
        .iter()
        .filter(|(at, _)| (at.translation - transform.translation).xz().length() < 1.4 && (at.translation.y - transform.translation.y).abs() < 1.6)
        .find_map(|(_, p)| match p.loot {
            Loot::Weapon { index, .. } if owned >= 2 && !arsenal.owns(index as usize) => content.weapons.get(index as usize).map(|d| d.name),
            _ => None,
        });
    let Some(name) = near else { return };
    if controls.interact && matches!(controls.use_target, crate::use_action::UseTarget::Pickup(_)) {
        orders.write(CommandEvent { player: me.id, command: PlayerCommand::Pickup });
    }
    let key = if controls.gamepad { controls.pad(GamepadButton::West) } else { settings.bindings.label(Action::Interact) };
    actions.0.insert(0, (key, format!("SWAP FOR {name}")));
}

/// A flat up-pointing chevron in the XY plane (seen from both sides): `width` across the
/// tips, `height` from tips to point, arms `thick` deep.
fn chevron_mesh(width: f32, height: f32, thick: f32) -> Mesh {
    use bevy::{asset::RenderAssetUsages, mesh::{Indices, PrimitiveTopology}};
    let half = width / 2.0;
    let inner = half * (height - thick) / height;
    let base = -height / 2.0;
    let outline = [[0.0, height / 2.0], [half, base], [inner, base], [0.0, height / 2.0 - thick], [-inner, base], [-half, base]];
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    for normal in [Vec3::Z, Vec3::NEG_Z] {
        for [x, y] in outline {
            positions.push([x, y, 0.0]);
            normals.push(normal.to_array());
        }
    }
    // A fan from the point, once facing each way.
    let mut indices = Vec::new();
    for i in 1..5u32 {
        indices.extend([0, i + 1, i]);
        indices.extend([6, 6 + i, 6 + i + 1]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
}

/// A glowing chevron bobbing over the ledge ahead: "you can go over this".
fn point_at_ledge(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<crate::art::Art>,
    ledge: Res<Ledge>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<&GlobalTransform, With<crate::view::WorldCamera>>,
    mut arrow: Query<(&mut Transform, &mut Visibility), With<LedgeArrow>>,
) {
    let Ok((mut transform, mut visibility)) = arrow.single_mut() else {
        // One flat chevron, pointing up, with a clean sharp tip.
        commands.spawn((
            MatchEntity,
            LedgeArrow,
            Mesh3d(meshes.add(chevron_mesh(0.13, 0.075, 0.03))),
            MeshMaterial3d(art.paint(Paint::Glow)),
            Transform::default(),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
        ));
        return;
    };
    let wanted = if ledge.0.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    if *visibility != wanted {
        *visibility = wanted;
    }
    let Some(at) = ledge.0 else { return };
    let bob = (time.elapsed_secs() * 4.0).sin() * 0.05;
    transform.translation = at + Vec3::Y * (0.3 + bob);
    // Always faces the camera.
    if let Ok(eye) = camera.single() {
        let to = eye.translation() - transform.translation;
        transform.rotation = Quat::from_rotation_y(to.x.atan2(to.z));
    }
}

/// The helmet flashlight: on by default (it only matters in the dark).
#[derive(Resource, Clone, Copy, Debug)]
pub struct Lamp {
    pub on: bool,
}

impl Default for Lamp {
    fn default() -> Self {
        Self { on: true }
    }
}

/// The lamp's state rides your input to the host, so everyone else sees your beam (and
/// the bots notice it).
fn share_lamp(lamp: Res<Lamp>, mut players: Query<(&mut PlayerInput, &Health), With<LocalPlayer>>) {
    for (mut input, health) in &mut players {
        let on = lamp.on && health.alive();
        if input.light != on {
            input.light = on;
        }
    }
}

/// D-pad up screws the suppressor on or off (if the gun came with one); D-pad down switches
/// the flashlight. U and H on a keyboard.
#[allow(clippy::too_many_arguments)]
fn toggles(
    controls: Res<Controls>,
    screen: Res<Screen>,
    content: Res<Content>,
    players: Query<(&Player, &Arsenal, &PlayerInput, &Health), With<LocalPlayer>>,
    mut lamp: ResMut<Lamp>,
    mut orders: MessageWriter<CommandEvent>,
    mut notices: ResMut<crate::hud::Notices>,
    mut sounds: MessageWriter<crate::fx::PlaySfx>,
    mut unscrewed: Local<std::collections::HashSet<u8>>,
) {
    use oz_core::arsenal::slot;
    let Ok((me, arsenal, input, health)) = players.single() else { return };
    if *screen != Screen::None || !health.alive() {
        return;
    }
    if controls.flashlight {
        lamp.on = !lamp.on;
        notices.push(if lamp.on { "FLASHLIGHT ON".into() } else { "FLASHLIGHT OFF".into() });
        sounds.write(crate::fx::PlaySfx::ui(Sfx::UiMove));
    }
    if !controls.suppressor {
        return;
    }
    let weapon = crate::view::held_weapon(input, arsenal);
    let (Some(def), Some(state)) = (content.weapons.get(weapon as usize), arsenal.weapons.get(weapon as usize)) else { return };
    let choices = options(def, &content.attachments, slot::MUZZLE);
    let Some(suppressor) = choices.iter().find(|(_, name, ..)| name.contains("SUPPRESS")).map(|(i, ..)| *i as u8) else {
        notices.push("THIS GUN TAKES NO SUPPRESSOR".into());
        return;
    };
    let fitted = state.equipped[slot::MUZZLE];
    let variant = if fitted == suppressor {
        // Off: back to the bare muzzle.
        unscrewed.insert(weapon);
        let bare = if def.defaults[slot::MUZZLE] != suppressor { def.defaults[slot::MUZZLE] } else { choices.iter().map(|(i, ..)| *i as u8).find(|i| *i != suppressor).unwrap_or(0) };
        notices.push("SUPPRESSOR OFF".into());
        bare
    } else if unscrewed.remove(&weapon) {
        notices.push("SUPPRESSOR ON".into());
        suppressor
    } else {
        notices.push("NO SUPPRESSOR FOR THIS GUN - FIT ONE IN THE ARMORY".into());
        return;
    };
    orders.write(CommandEvent { player: me.id, command: PlayerCommand::EquipPart { weapon, slot: slot::MUZZLE as u8, variant } });
    sounds.write(crate::fx::PlaySfx::new(Sfx::Bolt, None).quiet(0.7));
}
