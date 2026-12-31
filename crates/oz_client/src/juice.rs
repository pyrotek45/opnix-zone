//! Feel-good feedback on top of the plain effects: medal banners for your
//! kills (double kill, headshot, revenge, first blood...), killstreak
//! fanfares and call-in announcements, a heartbeat when you are nearly
//! dead, and a little punch of the view on every kill. Also sends the
//! killstreak call-in controls and targeting overlay.

use crate::{
    ClientSet,
    fx::{DeathInfo, PlaySfx},
    input::Controls,
    ui::{self, Screen},
    view::ViewState,
};
use crate::ui::Button;
use bevy::{prelude::*, ui::RelativeCursorPosition};
use oz_sim::{killstreak, prelude::*};
use std::collections::VecDeque;

/// Seconds between kills that still count as one multi-kill.
const CHAIN: f32 = 4.0;
const BANNER_SECONDS: f32 = 1.9;

#[derive(Resource, Default)]
pub struct Banners {
    queue: VecDeque<(String, String, Color)>,
    showing: Option<f32>,
}

impl Banners {
    pub fn push(&mut self, title: impl Into<String>, subtitle: impl Into<String>, color: Color) {
        // Never let a burst of medals back up for long.
        if self.queue.len() < 4 {
            self.queue.push_back((title.into(), subtitle.into(), color));
        }
    }
}

#[derive(Component)]
struct BannerRoot;
#[derive(Component)]
struct BannerTitle;
#[derive(Component)]
struct BannerSubtitle;

/// Your recent kill times, for multi-kills, and whether anyone has scored yet.
#[derive(Resource, Default)]
struct KillMemory {
    times: Vec<f32>,
    first_blood: bool,
    heartbeat: f32,
}

pub struct JuicePlugin;

#[derive(Resource, Default)]
pub(crate) struct StreakTarget {
    reward: Option<u8>,
    point: Vec2,
    direction: Vec2,
    block_trigger: bool,
}

impl StreakTarget {
    pub(crate) fn map_open(&self) -> bool {
        self.reward.is_some_and(killstreak::uses_target_map)
    }
}

#[derive(Component)]
struct TargetOverlay;

#[derive(Component)]
struct TargetLabel;

#[derive(Component)]
struct TargetAdvice;

#[derive(Component)]
struct TargetMap;

#[derive(Component)]
struct TargetContact(u8);

#[derive(Component)]
struct TargetArea(usize);

#[derive(Component)]
struct TargetCenter;

#[derive(Component)]
struct TargetOrigin;

#[derive(Clone, Copy, Component, PartialEq, Eq)]
enum TargetButton {
    Cancel,
    Deploy,
    Rotate(i8),
}

#[derive(Component)]
struct TargetPlacement;

/// A line for the announcer to say (see `announcer`; silent without a voice installed).
#[derive(Message, Clone, Debug)]
pub struct Announce(pub String);

impl Plugin for JuicePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Announce>()
            .init_resource::<Banners>()
            .init_resource::<KillMemory>()
            .init_resource::<StreakTarget>()
            .add_systems(
                OnEnter(MatchPhase::Active),
                (spawn_banner, spawn_target_overlay, |mut memory: ResMut<KillMemory>, mut banners: ResMut<Banners>, mut target: ResMut<StreakTarget>| {
                    *memory = KillMemory::default();
                    *banners = Banners::default();
                    *target = StreakTarget::default();
                }),
            )
            .add_systems(Update, call_in.in_set(ClientSet::Input).after(crate::input::ReadDevices).before(crate::input::DrivePlayer).before(crate::menu::MenuActions).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, (medals, heartbeat, show_banner, show_target_overlay, show_target_contacts, show_placement).chain().in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

fn call_in(
    time: Res<Time>,
    mut controls: ResMut<Controls>,
    screen: Res<Screen>,
    state: Res<MatchState>,
    map: Res<Map>,
    statics: Res<Statics>,
    players: Query<(&Player, &Health, &Transform, &PlayerInput), With<LocalPlayer>>,
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Query<&RelativeCursorPosition, With<TargetMap>>,
    map_texture: Query<&crate::tactical::MinimapImage>,
    buttons: Query<(&Interaction, &TargetButton), Changed<Interaction>>,
    spectate: Res<crate::spectate::Spectate>,
    mut target: ResMut<StreakTarget>,
    mut orders: MessageWriter<CommandEvent>,
    mut sounds: MessageWriter<PlaySfx>,
) {
    if !controls.fire {
        target.block_trigger = false;
    }
    if target.block_trigger {
        controls.fire = false;
        controls.fire_pressed = false;
    }
    let Ok((player, health, at, input)) = players.single() else { return };
    if *screen != Screen::None || spectate.enabled || !health.alive() || state.phase != Phase::Live || state.is_downed(player.id) {
        target.reward = None;
        return;
    }
    if controls.killstreak {
        controls.weapon_slot = None;
    }
    let limit = map.arena.min(map.recipe.half_extent.min(if map.war.is_some() { f32::MAX } else { 110.0 }) - 2.0);
    if let Some(reward) = target.reward {
        let map_open = killstreak::uses_target_map(reward);
        let clicked = |action| buttons.iter().any(|(interaction, button)| *interaction == Interaction::Pressed && *button == action);
        let confirm = controls.ui.accept || clicked(TargetButton::Deploy) || (controls.fire_pressed && (!map_open || controls.gamepad || !mouse.just_pressed(MouseButton::Left)));
        let cancel = clicked(TargetButton::Cancel) || controls.killstreak || controls.pause || controls.aim_pressed || controls.ui.back;
        target.block_trigger |= controls.fire;
        controls.fire = false;
        controls.fire_pressed = false;
        controls.pause = false;
        if map_open {
            let movement = Vec2::new(controls.movement.x, -controls.movement.y);
            let arrows = Vec2::new(i32::from(controls.ui.right) as f32 - i32::from(controls.ui.left) as f32,
                i32::from(controls.ui.down) as f32 - i32::from(controls.ui.up) as f32);
            let mouse_at = (!controls.gamepad && (controls.look != Vec2::ZERO || mouse.just_pressed(MouseButton::Left)))
                .then(|| cursor.single().ok().zip(map_texture.single().ok()))
                .flatten().and_then(|(cursor, texture)| {
                    cursor.normalized.filter(|_| cursor.cursor_over()).map(|at| at * 2.0 * texture.extent)
                });
            let change = if controls.gamepad { controls.look * 38.0 } else { Vec2::ZERO };
            target.point = mouse_at.unwrap_or(target.point + change + arrows * 3.0 + movement * (time.delta_secs() * 50.0))
                .clamp(Vec2::splat(-limit), Vec2::splat(limit));
            if killstreak::is_line(reward) {
                let step = i8::from(controls.ui.tab_next || clicked(TargetButton::Rotate(1)))
                    - i8::from(controls.ui.tab_prev || clicked(TargetButton::Rotate(-1)));
                if step != 0 {
                    target.direction = Vec2::from_angle(f32::from(step) * 15.0_f32.to_radians())
                        .rotate(target.direction).normalize_or(Vec2::NEG_Y);
                }
            }
            controls.look = Vec2::ZERO;
            controls.movement = Vec2::ZERO;
            controls.aim = false;
            controls.gear = false;
            controls.jump = false;
            controls.jump_pressed = false;
            controls.crouch_held = false;
            controls.weapon_step = 0;
            controls.weapon_slot = None;
        }
        if cancel || confirm {
            target.reward = None;
        }
        if confirm && !cancel {
            let command = if killstreak::is_line(reward) {
                PlayerCommand::TargetAirstrike { at: target.point, direction: target.direction }
            } else {
                PlayerCommand::TargetStreak { reward, at: map_open.then_some(target.point) }
            };
            orders.write(CommandEvent { player: player.id, command });
        }
    } else if controls.killstreak {
        if let Some(reward) = killstreak::next(&player.rewards) {
            target.reward = Some(reward.id);
            target.point = killstreak::aim_point(&map, &statics, at, input).xz().clamp(Vec2::splat(-limit), Vec2::splat(limit));
            target.direction = killstreak::line_direction(reward.id, input.aim_dir().xz());
            target.block_trigger |= controls.fire;
            controls.fire = false;
            controls.fire_pressed = false;
            sounds.write(PlaySfx::ui(Sfx::UiAccept));
        } else {
            sounds.write(PlaySfx::ui(Sfx::UiDeny));
        }
    }
}

fn spawn_target_overlay(mut commands: Commands) {
    commands.spawn((MatchEntity, TargetPlacement, Visibility::Hidden, GlobalZIndex(crate::layers::STRIKE),
        BorderColor::all(ui::ACCENT), BackgroundColor(Color::srgba(0.18, 0.8, 0.85, 0.22)),
        Node {
            border_radius: BorderRadius::all(Val::Percent(50.0)),
            position_type: PositionType::Absolute, width: Val::Px(22.0), height: Val::Px(22.0),
            margin: UiRect { top: Val::Px(-11.0), left: Val::Px(-11.0), ..default() },
            border: UiRect::all(Val::Px(2.0)), ..default()
        }));
    commands.spawn((
        MatchEntity, TargetOverlay, Visibility::Hidden, GlobalZIndex(crate::layers::STRIKE_WORDS),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            bottom: Val::Percent(9.0),
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0),
            ..default()
        },
    )).with_children(|overlay| {
        overlay.spawn((BackgroundColor(Color::srgba(0.035, 0.055, 0.08, 0.97)), BorderColor::all(ui::ACCENT), Node {
            flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(8.0),
            border: UiRect::all(Val::Px(1.0)), padding: UiRect::all(Val::Px(14.0)), max_width: Val::Percent(92.0), ..default()
        })).with_children(|panel| {
            panel.spawn((TargetLabel, Text::new(""), TextFont { font_size: FontSize::Px(22.0), ..default() }, TextColor(ui::TEXT)));
            panel.spawn((
                TargetMap, ImageNode::default(), Interaction::None, RelativeCursorPosition::default(),
                BackgroundColor(Color::srgb(0.04, 0.07, 0.09)),
                Node { width: Val::VMin(52.0), height: Val::VMin(52.0), overflow: Overflow::clip(), ..default() },
            )).with_children(|map| {
                for slot in 0..64 {
                    map.spawn((TargetContact(slot), BorderColor::all(Color::BLACK),
                        BackgroundColor(ui::WARN), Node { border_radius: BorderRadius::all(Val::Percent(50.0)), position_type: PositionType::Absolute, display: Display::None,
                            width: Val::Px(8.0), height: Val::Px(8.0), margin: UiRect { left: Val::Px(-4.0), top: Val::Px(-4.0), ..default() },
                            border: UiRect::all(Val::Px(1.0)), ..default() }));
                }
                for index in 0..killstreak::MAX_FOOTPRINTS {
                    map.spawn((
                        TargetArea(index), BorderColor::all(ui::WARN),
                        BackgroundColor(Color::srgba(1.0, 0.45, 0.2, 0.12)),
                        Node { border_radius: BorderRadius::all(Val::Percent(50.0)), position_type: PositionType::Absolute, border: UiRect::all(Val::Px(1.0)), ..default() },
                    ));
                }
                map.spawn((TargetOrigin, BackgroundColor(ui::ACCENT), BorderColor::all(Color::BLACK), Node {
                        border_radius: BorderRadius::all(Val::Percent(50.0)),
                        position_type: PositionType::Absolute, width: Val::Px(10.0), height: Val::Px(10.0),
                        margin: UiRect { top: Val::Px(-5.0), left: Val::Px(-5.0), ..default() },
                        border: UiRect::all(Val::Px(2.0)), ..default()
                    }));
                map.spawn((TargetCenter, Text::new("+"), TextFont { font_size: FontSize::Px(21.0), ..default() }, TextColor(Color::WHITE),
                    TextShadow::default(), Node {
                        position_type: PositionType::Absolute,
                        margin: UiRect { top: Val::Px(-12.0), left: Val::Px(-6.0), ..default() }, ..default()
                    }));
            });
            panel.spawn((TargetAdvice, Text::new(""), TextFont { font_size: FontSize::Px(14.0), ..default() }, TextColor(ui::TEXT),
                TextLayout::justify(Justify::Center), Node { max_width: Val::Px(540.0), ..default() }));
            panel.spawn(ui::row(10.0)).with_children(|row| {
                for (action, label) in [(TargetButton::Cancel, "CANCEL"), (TargetButton::Rotate(-1), "< ROTATE"), (TargetButton::Rotate(1), "ROTATE >"), (TargetButton::Deploy, "DEPLOY")] {
                    let color = if action == TargetButton::Deploy { ui::ACCENT } else { ui::TEXT };
                    row.spawn((action, Button, BorderColor::all(color), BackgroundColor(Color::srgb(0.12, 0.18, 0.24)),
                        Node { padding: UiRect::axes(Val::Px(16.0), Val::Px(7.0)), border: UiRect::all(Val::Px(1.0)), ..default() }))
                        .with_children(|button| ui::label(button, label, 15.0, color));
                }
            });
        });
    });
}

fn show_target_contacts(
    target: Res<StreakTarget>, state: Res<MatchState>, settings: Res<crate::settings::Settings>,
    source: Query<&crate::tactical::MinimapImage>, me: Query<&Player, With<LocalPlayer>>,
    players: Query<(&Player, &Health, &Transform), Without<LocalPlayer>>, enemies: Query<(&Health, &Transform), With<Enemy>>,
    mut dots: Query<(&TargetContact, &mut Node, &mut BackgroundColor)>,
) {
    if !target.map_open() { return; }
    let (Ok(me), Ok(source)) = (me.single(), source.single()) else { return };
    let mut contacts = [Vec2::ZERO; 64];
    let mut count = 0;
    if state.emp[usize::from(me.team.min(1))] <= 0.0 {
        let opponents = players.iter().filter(|(p, hp, _)| p.team != me.team && hp.alive()).map(|(_, _, at)| at)
            .chain(enemies.iter().filter(|(hp, _)| hp.alive()).map(|(_, at)| at));
        for at in opponents.take(contacts.len()) {
            contacts[count] = Vec2::splat(50.0) + at.translation.xz() * (50.0 / source.extent);
            count += 1;
        }
    }
    for (slot, mut node, mut color) in &mut dots {
        let index = usize::from(slot.0);
        let display = if index < count { Display::Flex } else { Display::None };
        if node.display != display { node.display = display; }
        if index < count {
            let pos = contacts[index];
            node.left = Val::Percent(pos.x);
            node.top = Val::Percent(pos.y);
            let tint = if settings.blue_gold_markers { Color::srgb(1.0, 0.82, 0.23) } else { Color::srgb(1.0, 0.25, 0.28) };
            if color.0 != tint { color.0 = tint; }
        }
    }
}

fn show_target_overlay(
    target: Res<StreakTarget>,
    controls: Res<Controls>,
    settings: Res<crate::settings::Settings>,
    player: Query<&Transform, With<LocalPlayer>>,
    minimap: Query<(&crate::tactical::MinimapImage, &ImageNode), Without<TargetMap>>,
    mut overlay: Query<&mut Visibility, With<TargetOverlay>>,
    mut texts: Query<(&mut Text, Has<TargetAdvice>), Or<(With<TargetLabel>, With<TargetAdvice>)>>,
    mut map: Query<(&mut ImageNode, &mut Node), With<TargetMap>>,
    mut marks: Query<(&mut Node, Option<&TargetArea>, Has<TargetCenter>), (Without<TargetMap>, Or<(With<TargetArea>, With<TargetCenter>, With<TargetOrigin>)>)>,
    mut buttons: Query<(&TargetButton, &Interaction, &mut BackgroundColor, &mut Node), (Without<TargetMap>, Without<TargetArea>, Without<TargetCenter>, Without<TargetOrigin>)>,
) {
    let Ok(mut visibility) = overlay.single_mut() else { return };
    let wanted = if target.reward.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    if *visibility != wanted {
        *visibility = wanted;
    }
    let Some(reward) = target.reward else { return };
    let map_open = killstreak::uses_target_map(reward);
    for (mut label, advice) in &mut texts {
        let text = if advice && map_open {
            let purpose = match reward {
                line if killstreak::is_line(line) && controls.gamepad => format!("{} and {} rotate the marked line.", controls.menu_pad(GamepadButton::LeftTrigger), controls.menu_pad(GamepadButton::RightTrigger)),
                line if killstreak::is_line(line) => "Rotate the line with the buttons or Page Up and Page Down.".into(),
                killstreak::reward::DRONE_STRIKE => "The drone can follow an enemy near your mark.".into(),
                killstreak::reward::HELICOPTER => "It circles this spot and shoots what it can see.".into(),
                _ => "Shells land within the marked area.".into(),
            };
            let inputs = if controls.gamepad { format!("Stick to aim  ·  {} or {} to deploy  ·  {} to cancel", controls.menu_pad(GamepadButton::South), controls.pad(GamepadButton::RightTrigger2), controls.menu_pad(GamepadButton::East)) }
                else { "Mouse or arrows to aim  ·  Enter to deploy  ·  Esc to cancel".into() };
            format!("{purpose}\n{inputs}")
        } else if advice {
            let confirm = if controls.gamepad { format!("{} or {}", controls.menu_pad(GamepadButton::South), controls.pad(GamepadButton::RightTrigger2)) } else { settings.bindings.label(crate::bindings::Action::Fire) };
            let cancel = if controls.gamepad { controls.menu_pad(GamepadButton::East) } else { "Esc" };
            let blurb = killstreak::def(reward).map_or("", |def| def.blurb);
            format!("{blurb}\n{confirm} to deploy  ·  {cancel} to cancel")
        } else {
            killstreak::name(reward).to_owned()
        };
        if label.0 != text {
            label.0 = text;
        }
    }
    for (action, interaction, mut color, mut node) in &mut buttons {
        let show = map_open && (!matches!(action, TargetButton::Rotate(_)) || killstreak::is_line(reward));
        node.display = if show { Display::Flex } else { Display::None };
        color.0 = match interaction {
            Interaction::Pressed => Color::srgb(0.16, 0.36, 0.38),
            Interaction::Hovered => Color::srgb(0.18, 0.27, 0.33),
            _ => Color::srgb(0.12, 0.18, 0.24),
        };
    }
    let Ok((mut image, mut map_node)) = map.single_mut() else { return };
    let display = if map_open { Display::Flex } else { Display::None };
    if map_node.display != display {
        map_node.display = display;
    }
    if map_open && let Ok((source, texture)) = minimap.single() {
        if image.image != texture.image {
            image.image = texture.image.clone();
        }
        let project = |point: Vec2| Vec2::splat(50.0) + point * (50.0 / source.extent);
        for (mut node, footprint, center) in &mut marks {
            let point = if let Some(footprint) = footprint {
                let Some((offset, radius)) = killstreak::target_footprints(reward).nth(footprint.0) else {
                    node.display = Display::None;
                    continue;
                };
                let radius = radius * 50.0 / source.extent;
                node.width = Val::Percent(radius * 2.0);
                node.height = Val::Percent(radius * 2.0);
                project(target.point + target.direction * offset) - Vec2::splat(radius)
            } else if center {
                project(target.point)
            } else {
                project(player.single().map_or(Vec2::ZERO, |at| at.translation.xz()))
            };
            node.display = Display::Flex;
            node.left = Val::Percent(point.x);
            node.top = Val::Percent(point.y);
        }
    }
}

fn show_placement(
    target: Res<StreakTarget>, map: Res<Map>, statics: Res<Statics>,
    player: Query<(&Transform, &PlayerInput), With<LocalPlayer>>,
    cameras: Query<(&Camera, &GlobalTransform), With<crate::view::WorldCamera>>,
    mut marker: Query<(&mut Node, &mut Visibility), With<TargetPlacement>>,
) {
    let Ok((mut node, mut visibility)) = marker.single_mut() else { return };
    let position = target.reward.and_then(|reward| {
        let (at, input) = player.single().ok()?;
        let ground = killstreak::placement(reward, &map, &statics, at.translation, input.yaw)?;
        let (camera, pose) = cameras.single().ok()?;
        let size = camera.logical_viewport_size()?;
        let screen = camera.world_to_viewport(pose, ground + Vec3::Y * 0.15).ok()?;
        let uv = screen / size;
        (uv.min_element() >= 0.0 && uv.max_element() <= 1.0).then_some(uv)
    });
    let Some(position) = position else {
        *visibility = Visibility::Hidden;
        return;
    };
    *visibility = Visibility::Inherited;
    node.left = Val::Percent(position.x * 100.0);
    node.top = Val::Percent(position.y * 100.0);
}

fn spawn_banner(mut commands: Commands) {
    commands
        .spawn((
            MatchEntity,
            BannerRoot,
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), top: Val::Percent(31.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() },
            Visibility::Hidden,
            GlobalZIndex(crate::layers::BANNER),
        ))
        .with_children(|root| {
            root.spawn((BannerTitle, Text::new(""), TextFont { font_size: FontSize::Px(40.0), ..default() }, TextColor(ui::TEXT), TextShadow::default()));
            root.spawn((BannerSubtitle, Text::new(""), TextFont { font_size: FontSize::Px(17.0), ..default() }, TextColor(ui::ACCENT), TextShadow::default()));
        });
}

#[allow(clippy::too_many_arguments)]
fn medals(
    time: Res<Time>,
    mut events: MessageReader<FxEvent>,
    state: Res<MatchState>,
    rules: Res<Rules>,
    death: Res<DeathInfo>,
    mut memory: ResMut<KillMemory>,
    mut banners: ResMut<Banners>,
    mut view: ResMut<ViewState>,
    mut sounds: MessageWriter<PlaySfx>,
    mut notices: ResMut<crate::hud::Notices>,
    local: Query<&Player, With<LocalPlayer>>,
    mut announce: MessageWriter<Announce>,
    bodies: Query<(&Player, &Transform)>,
    content: Res<oz_sim::session::Content>,
) {
    let Ok(me) = local.single() else {
        events.clear();
        return;
    };
    let now = time.elapsed_secs();
    let name_of = |id: u8| state.roster.iter().find(|r| r.id == id).map_or("SOMEONE".to_string(), |r| r.name.clone());
    for event in events.read() {
        match event {
            FxEvent::Killed { victim, by, head, .. } => {
                let first = !memory.first_blood;
                memory.first_blood = true;
                if *by != me.id || *victim == me.id {
                    continue;
                }
                view.punch = 1.0;
                memory.times.retain(|t| now - t < CHAIN);
                memory.times.push(now);
                let chain = memory.times.len();
                let mut titles: Vec<&str> = Vec::new();
                match chain {
                    2 => titles.push("DOUBLE KILL"),
                    3 => titles.push("TRIPLE KILL"),
                    4 => titles.push("QUAD KILL"),
                    5 => titles.push("PENTA KILL"),
                    n if n >= 6 => titles.push("RAMPAGE"),
                    _ => {}
                }
                if *head {
                    titles.push("HEADSHOT");
                    sounds.write(PlaySfx::new(Sfx::Headshot, None));
                }
                // How far the shot carried.
                let at = |id: u8| bodies.iter().find(|(p, _)| p.id == id).map(|(_, t)| t.translation);
                match at(*victim).zip(at(me.id)).map(|(a, b)| a.distance(b)) {
                    Some(range) if range > 45.0 => titles.push("LONGSHOT"),
                    Some(range) if range < 3.0 => titles.push("POINT BLANK"),
                    _ => {}
                }
                if death.killer == Some(*victim) {
                    titles.push("REVENGE");
                }
                if first && rules.pvp {
                    titles.push("FIRST BLOOD");
                }
                let subtitle = format!("{}  +{}", name_of(*victim), 100 + 50 * titles.len());
                if let Some((title, rest)) = titles.split_first() {
                    let more = rest.join("  +  ");
                    // Bigger chains burn hotter: gold, orange, then red.
                    let color = match chain {
                        0 | 1 => ui::GOOD,
                        2 => Color::srgb(1.0, 0.85, 0.3),
                        3 => Color::srgb(1.0, 0.6, 0.25),
                        _ => Color::srgb(1.0, 0.32, 0.35),
                    };
                    banners.push(*title, if more.is_empty() { subtitle } else { format!("{more}   {subtitle}") }, color);
                    sounds.write(PlaySfx::new(Sfx::Medal, None));
                } else {
                    banners.push("", subtitle, ui::TEXT);
                }
            }
            FxEvent::LimbLost { player, limb, .. } if *player == me.id => {
                use oz_sim::player::limb as l;
                let (what, effect) = match *limb {
                    l::LEFT_ARM => ("LEFT ARM", "AIM UNSTEADY"),
                    l::RIGHT_ARM => ("RIGHT ARM", "AIM UNSTEADY"),
                    l::LEFT_LEG => ("LEFT LEG", "MOVING SLOWER"),
                    _ => ("RIGHT LEG", "MOVING SLOWER"),
                };
                banners.push(format!("{what} DESTROYED"), effect, Color::srgb(1.0, 0.45, 0.3));
                sounds.write(PlaySfx::new(Sfx::Alarm, None));
            }
            FxEvent::Streak { player, reward } if *player == me.id => {
                let hardline = matches!(oz_sim::player::perk(&content, me), Some(oz_core::content::PerkEffect::Hardline));
                let kills = killstreak::def(*reward).map_or(me.streak, |d| killstreak::kills_needed(d, hardline));
                banners.push(format!("{kills} KILL STREAK"), format!("{} READY", killstreak::name(*reward)), Color::srgb(1.0, 0.8, 0.35));
                sounds.write(PlaySfx::new(Sfx::Streak, None));
            }
            FxEvent::StreakUsed { name, team, reward } => {
                let ours = *team == me.team;
                let what = killstreak::name(*reward);
                if ours {
                    notices.push(format!("{name}: {what} INCOMING"));
                    sounds.write(PlaySfx::new(if *reward == killstreak::reward::UAV { Sfx::Radar } else { Sfx::UiAccept }, None));
                    let line = match *reward {
                        killstreak::reward::UAV => "Radar plane is up.",
                        killstreak::reward::AIRSTRIKE => "Airstrike inbound.",
                        killstreak::reward::ARTILLERY => "Artillery on the way.",
                        killstreak::reward::SUPPLY => "Supply drop. Rearm.",
                        killstreak::reward::DRONE_STRIKE => "Drone strike inbound.",
                        killstreak::reward::SENTRY => "Sentry gun up.",
                        killstreak::reward::EMP => "E M P. Their radar is down.",
                        killstreak::reward::ADVANCED_UAV => "Advanced U A V online.",
                        killstreak::reward::SMOKE => "Smoke going down.",
                        killstreak::reward::MORTAR => "Mortars firing.",
                        killstreak::reward::COUNTER_UAV => "Their radar is jammed.",
                        killstreak::reward::ARMOR => "Heavy armor on.",
                        killstreak::reward::NAPALM => "Napalm inbound.",
                        killstreak::reward::STEALTH => "Stealth bomber inbound.",
                        killstreak::reward::HELICOPTER => "Attack helicopter on station.",
                        killstreak::reward::SWARM => "Drone swarm released.",
                        killstreak::reward::NUKE => "Tactical nuke inbound. Ten seconds.",
                        _ => "Attack drone deployed.",
                    };
                    announce.write(Announce(line.into()));
                } else if *reward != killstreak::reward::STEALTH {
                    // (Nobody is told about a stealth bomber.) What is coming, and what to do about it: aircraft can be shot down.
                    let (warning, advice, line) = match *reward {
                        killstreak::reward::UAV => ("ENEMY RADAR PLANE SPOTTED", "SHOOT IT DOWN TO GO DARK ON THEIR RADAR", "Enemy radar plane spotted."),
                        killstreak::reward::AIRSTRIKE => ("ENEMY BOMBER INBOUND", "SHOOT IT DOWN OR GET UNDER COVER", "Enemy bomber inbound."),
                        killstreak::reward::ARTILLERY => ("INCOMING ARTILLERY", "GET INDOORS", "Incoming artillery. Get indoors."),
                        killstreak::reward::SUPPLY => ("ENEMY SUPPLY DROP", "THEY JUST REARMED", "Enemy supply drop."),
                        killstreak::reward::DRONE_STRIKE => ("ENEMY DRONE STRIKE", "KEEP MOVING - GET UNDER A ROOF", "Enemy drone strike. Keep moving."),
                        killstreak::reward::SENTRY => ("ENEMY SENTRY GUN", "FLANK IT OR SHOOT IT DOWN", "Enemy sentry gun deployed."),
                        killstreak::reward::EMP => ("EMP - SYSTEMS DOWN", "NO RADAR OR MAP FOR 20 SECONDS", "E M P. Our radar is down."),
                        killstreak::reward::ADVANCED_UAV => ("ENEMY ADVANCED UAV", "THEY SEE EVERYONE - TOO HIGH TO SHOOT EASILY", "Enemy advanced U A V overhead."),
                        killstreak::reward::SMOKE => ("ENEMY SMOKE", "THEY ARE MOVING BEHIND IT", "Enemy smoke."),
                        killstreak::reward::MORTAR => ("INCOMING MORTARS", "GET INDOORS", "Incoming mortars."),
                        killstreak::reward::COUNTER_UAV => ("RADAR JAMMED", "SHOOT DOWN THEIR PLANE TO GET IT BACK", "Our radar is jammed."),
                        killstreak::reward::ARMOR => ("ENEMY IN HEAVY ARMOR", "150 POINTS OF PLATE - SHOOT TOGETHER", "Enemy in heavy armor."),
                        killstreak::reward::NAPALM => ("NAPALM INBOUND", "GET OUT OF THE OPEN AND STAY OUT OF THE FIRE", "Napalm inbound."),
                        killstreak::reward::HELICOPTER => ("ENEMY ATTACK HELICOPTER", "GET INDOORS OR SHOOT IT DOWN", "Enemy attack helicopter."),
                        killstreak::reward::SWARM => ("ENEMY DRONE SWARM", "GET UNDER A ROOF", "Enemy drone swarm. Get under a roof."),
                        killstreak::reward::NUKE => ("ENEMY TACTICAL NUKE", "TEN SECONDS", "Enemy tactical nuke. Ten seconds."),
                        _ => ("ENEMY ATTACK DRONE", "SHOOT IT DOWN", "Enemy attack drone. Shoot it down."),
                    };
                    // The banner (and the announcer, if installed) is warning enough: no alarm tone,
                    // which grated with bots calling in streaks all match.
                    banners.push(warning, advice, Color::srgb(1.0, 0.35, 0.3));
                    announce.write(Announce(line.into()));
                }
            }
            _ => {}
        }
    }
}

/// Thump thump when you are nearly dead.
fn heartbeat(time: Res<Time>, mut memory: ResMut<KillMemory>, players: Query<&Health, With<LocalPlayer>>, mut sounds: MessageWriter<PlaySfx>) {
    let Ok(health) = players.single() else { return };
    memory.heartbeat -= time.delta_secs();
    if health.alive() && health.fraction() < 0.3 && memory.heartbeat <= 0.0 {
        // Faster the closer to death.
        memory.heartbeat = 0.6 + health.fraction() * 1.5;
        sounds.write(PlaySfx { volume: 0.8, ..PlaySfx::new(Sfx::Heartbeat, None) });
    }
}

#[allow(clippy::type_complexity)]
fn show_banner(
    time: Res<Time>,
    mut banners: ResMut<Banners>,
    mut root: Query<(&mut Visibility, &mut UiTransform), With<BannerRoot>>,
    mut title: Query<(&mut Text, &mut TextColor), (With<BannerTitle>, Without<BannerSubtitle>)>,
    mut subtitle: Query<&mut Text, (With<BannerSubtitle>, Without<BannerTitle>)>,
    killcam: Res<crate::killcam::KillCam>,
) {
    let (Ok((mut visibility, mut transform)), Ok((mut title_text, mut title_color)), Ok(mut subtitle_text)) = (root.single_mut(), title.single_mut(), subtitle.single_mut()) else {
        return;
    };
    // A kill cam is the killer's screen: our banners (the limb we lost to the killing shot,
    // say) are old news by the time it ends, so they are dropped.
    if killcam.playing() {
        banners.queue.clear();
        banners.showing = None;
        if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
        return;
    }
    let dt = time.delta_secs();
    match banners.showing {
        Some(age) if age < BANNER_SECONDS => {
            let age = age + dt;
            banners.showing = Some(age);
            // Slam in big, settle, then fade away.
            // ...with a little bounce and a wobble as it lands.
            let slam = if age < 0.14 {
                1.0 + 0.9 * (1.0 - age / 0.14).powi(2)
            } else {
                let t = age - 0.14;
                1.0 - 0.08 * (-t * 12.0).exp() * (t * 34.0).sin()
            };
            transform.scale = Vec2::splat(slam);
            transform.rotation = Rot2::radians(0.05 * (-age * 9.0).exp() * (age * 38.0).sin());
            let fade = ((BANNER_SECONDS - age) / 0.35).clamp(0.0, 1.0);
            title_color.0 = title_color.0.with_alpha(fade);
        }
        _ => {
            let Some((title, sub, color)) = banners.queue.pop_front() else {
                banners.showing = None;
                if *visibility != Visibility::Hidden {
                    *visibility = Visibility::Hidden;
                }
                return;
            };
            title_text.0 = title;
            title_color.0 = color;
            subtitle_text.0 = sub;
            banners.showing = Some(0.0);
            *visibility = Visibility::Inherited;
        }
    }
}
