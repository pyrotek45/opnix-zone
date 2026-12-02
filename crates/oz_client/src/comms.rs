//! Team ping input, communication wheel and markers.

use crate::{ClientSet, input::{Controls, ReadDevices}, ui::{self, Act, ActEvent, Screen}, view::WorldCamera};
use bevy::prelude::*;
use oz_sim::{comms::Signal, prelude::*};

const HOLD_TIME: f32 = 0.32;
const MARKER_TIME: f32 = 5.0;

pub struct CommsPlugin;

impl Plugin for CommsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (read_signal, downed_actions).chain().in_set(ClientSet::Input).after(ReadDevices).before(ui::UiInteract).run_if(in_state(MatchPhase::Active)),
        )
        .add_systems(
            Update,
            choose_signal.in_set(ClientSet::Input).after(ui::UiInteract).before(crate::menu::MenuActions).run_if(in_state(MatchPhase::Active)),
        )
        .add_systems(
            Update,
            (spawn_markers, update_markers, show_downed).chain().in_set(ClientSet::Present)
                .after(crate::spectate::Spectating).run_if(in_state(MatchPhase::Active)),
        )
        .add_systems(OnEnter(MatchPhase::Active), spawn_downed_message);
    }
}

fn downed_actions(
    controls: Res<Controls>,
    state: Res<MatchState>, local: Query<&Player, With<LocalPlayer>>, mut commands: EventWriter<CommandEvent>,
) {
    let Ok(me) = local.single() else { return };
    let order = if controls.give_up { PlayerCommand::GiveUp }
        else if controls.interact && let crate::use_action::UseTarget::Supply(id) = controls.use_target {
            PlayerCommand::Resupply(id)
        }
        else if controls.interact && controls.use_target == crate::use_action::UseTarget::Help {
            if state.horde.is_down(me.id) { PlayerCommand::Mode(oz_sim::zombies::act::USE) } else { PlayerCommand::Signal(Signal::Revive) }
        } else { return };
    commands.write(CommandEvent { player: me.id, command: order });
}

#[derive(Component)]
struct DownedMessage;

fn spawn_downed_message(mut commands: Commands) {
    commands.spawn((
        MatchEntity,
        DownedMessage,
        Text::new(""),
        TextColor(ui::WARN),
        TextFont { font_size: 19.0, ..default() },
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, left: Val::Px(24.0), bottom: Val::Px(155.0), ..default() },
        Visibility::Hidden,
    ));
}

fn show_downed(
    state: Res<MatchState>,
    screen: Res<Screen>,
    settings: Res<crate::settings::Settings>,
    controls: Res<Controls>,
    context: Res<crate::use_action::UseContext>, local: Query<&Player, With<LocalPlayer>>,
    mut message: Query<(&mut Text, &mut Visibility), With<DownedMessage>>,
) {
    let Ok((mut text, mut visibility)) = message.single_mut() else { return };
    let key = if controls.gamepad { "X".into() } else { settings.bindings.label(crate::bindings::Action::Interact) };
    let next = if *screen != Screen::None || context.player.is_none() { None }
    else if let crate::use_action::UseTarget::Revive(id) = context.target {
        let pct = state.downed.iter().find(|p| p.player == id).map_or(0.0, |p| p.progress * 100.0);
        let name = state.roster.iter().find(|p| p.id == id).map_or("TEAMMATE", |p| p.name.as_str());
        Some(format!("HOLD [{key}] TO REVIVE {name}   {pct:.0}%"))
    } else if context.injured && context.target != crate::use_action::UseTarget::Bomb && !matches!(context.target, crate::use_action::UseTarget::Horde(a) if a.held()) {
        let seconds = crate::use_action::GIVE_UP_SECONDS * (1.0 - controls.give_up_progress);
        let prefix = if context.target == crate::use_action::UseTarget::Help {
            let downed = local.single().ok().and_then(|me| state.downed.iter().find(|p| p.player == me.id));
            match downed {
                Some(downed) if downed.progress > 0.0 => format!("REVIVING  {:.0}%", downed.progress * 100.0),
                Some(downed) => format!("SYSTEMS FAILING  {:.0} S   |   TAP [{key}] TO CALL FOR HELP", downed.seconds.max(0.0).ceil()),
                None => format!("TAP [{key}] TO CALL FOR HELP"),
            }
        } else { "LEG DAMAGED".into() };
        Some(format!("{prefix}   |   HOLD [{key}] TO GIVE UP   {seconds:.1} S"))
    } else { None };
    let Some(next) = next else { *visibility = Visibility::Hidden; return };
    if text.0 != next {
        text.0 = next;
    }
    *visibility = Visibility::Inherited;
}

fn read_signal(
    controls: Res<Controls>,
    time: Res<Time<Real>>,
    mut screen: ResMut<Screen>,
    local: Query<(&Player, &Health), With<LocalPlayer>>,
    mut held: Local<Option<f32>>,
    mut commands: EventWriter<CommandEvent>,
) {
    let Ok((player, health)) = local.single() else { return };
    if *screen != Screen::None || !health.alive() {
        *held = None;
        return;
    }
    if controls.comms_pressed {
        *held = Some(0.0);
    }
    let Some(seconds) = &mut *held else { return };
    if controls.comms_held {
        *seconds += time.delta_secs();
        if *seconds >= HOLD_TIME {
            *screen = Screen::Comms;
            *held = None;
        }
    } else {
        commands.write(CommandEvent { player: player.id, command: PlayerCommand::Signal(Signal::Ping) });
        *held = None;
    }
}

fn choose_signal(
    mut screen: ResMut<Screen>,
    local: Query<(&Player, &Health), With<LocalPlayer>>,
    mut acts: EventReader<ActEvent>,
    mut commands: EventWriter<CommandEvent>,
) {
    if *screen != Screen::Comms {
        acts.clear();
        return;
    }
    let Ok((player, health)) = local.single() else { return };
    if !health.alive() {
        *screen = Screen::None;
        return;
    }
    for ActEvent(act) in acts.read() {
        if let Act::Signal(signal) = act {
            commands.write(CommandEvent { player: player.id, command: PlayerCommand::Signal(*signal) });
            *screen = Screen::None;
            break;
        }
    }
}

pub fn build_wheel(commands: &mut Commands) {
    let order = &mut ui::Order::default();
    ui::root(commands, 0.5).with_children(|root| {
        ui::label(root, "TEAM COMMS", 28.0, ui::TEXT);
        for (index, signal) in Signal::WHEEL.into_iter().enumerate() {
            let angle = (index as f32 * std::f32::consts::FRAC_PI_4) - std::f32::consts::FRAC_PI_2;
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0 + angle.cos() * 22.0),
                top: Val::Percent(50.0 + angle.sin() * 25.0),
                width: Val::Px(196.0),
                margin: UiRect { left: Val::Px(-98.0), top: Val::Px(-20.0), ..default() },
                ..default()
            }).with_children(|cell| {
                ui::button(cell, order, signal.label(), Act::Signal(signal));
            });
        }
        ui::back_button(root, order);
    });
}

#[derive(Component)]
struct Marker {
    by: u8,
    at: Vec3,
    expires: f32,
}

fn spawn_markers(
    mut effects: EventReader<FxEvent>,
    local: Query<&Player, With<LocalPlayer>>,
    time: Res<Time<Real>>,
    mut commands: Commands,
    old: Query<(Entity, &Marker)>,
) {
    let Ok(player) = local.single() else { return };
    for event in effects.read() {
        let FxEvent::TeamSignal { team, by, signal, at } = *event else { continue };
        if team != player.team {
            continue;
        }
        for (entity, marker) in &old {
            if marker.by == by {
                commands.entity(entity).try_despawn();
            }
        }
        commands.spawn((
            MatchEntity,
            Marker { by, at, expires: time.elapsed_secs() + MARKER_TIME },
            Text::new(format!("<> {}", signal.label())),
            TextFont { font_size: 16.0, ..default() },
            TextColor(ui::ACCENT),
            TextShadow::default(),
            Node { position_type: PositionType::Absolute, ..default() },
            Visibility::Hidden,
        ));
    }
}

fn update_markers(
    time: Res<Time<Real>>,
    screen: Res<Screen>,
    cameras: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut markers: Query<(Entity, &Marker, &mut Node, &mut Visibility)>,
    mut commands: Commands,
) {
    let now = time.elapsed_secs();
    let camera = cameras.single().ok().filter(|_| *screen == Screen::None);
    for (entity, marker, mut node, mut visibility) in &mut markers {
        if marker.expires <= now {
            commands.entity(entity).try_despawn();
            continue;
        }
        let point = camera.and_then(|(camera, view)| camera.world_to_ndc(view, marker.at))
            .filter(|point| point.z > 0.0 && point.z < 1.0);
        if let Some(point) = point {
            *visibility = Visibility::Inherited;
            node.left = Val::Percent((point.x + 1.0).mul_add(50.0, 1.0).clamp(2.0, 83.0));
            node.top = Val::Percent(((1.0 - point.y) * 50.0).clamp(3.0, 91.0));
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}
