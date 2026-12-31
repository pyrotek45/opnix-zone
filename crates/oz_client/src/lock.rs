//! What a seeker shows and sounds like: brackets closing on an aircraft for whoever is aiming
//! one, the warning for whoever is flying it, and the flares coming off.

use crate::{
    ClientSet,
    bindings::Action,
    fx::PlaySfx,
    input::Controls,
    particles::Sparks,
    settings::Settings,
    ui::{self, Screen},
    view::WorldCamera,
};
use bevy::prelude::*;
use oz_core::particles::{Emitter, preset};
use oz_sim::{
    homing::{Prey, seeks},
    prelude::*,
    war::vehicle::VehicleBody,
};

pub struct LockPlugin;

impl Plugin for LockPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MatchPhase::Active), spawn.run_if(oz_sim::versus::versus))
            .add_systems(Update, (show, flares).in_set(ClientSet::Present).after(crate::view::FollowPlayer).run_if(in_state(MatchPhase::Active)).run_if(oz_sim::versus::versus));
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Piece {
    Frame,
    Corner,
    Words,
    Warning,
    Hint,
}

const SEEN: Color = Color::srgb(1.0, 0.80, 0.36);
const LOCKED: Color = Color::srgb(1.0, 0.30, 0.24);
/// Pixels across: when it has just begun, and locked.
const SIZE: (f32, f32) = (104.0, 52.0);

fn spawn(mut commands: Commands) {
    let line = |size: f32, color: Color| (Text::new(""), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color), TextShadow::default());
    commands.spawn((MatchEntity, Piece::Frame, Visibility::Hidden, Node { position_type: PositionType::Absolute, ..default() }, GlobalZIndex(crate::layers::HUD))).with_children(|p| {
        for (left, top) in [(true, true), (false, true), (true, false), (false, false)] {
            let edge = |on: bool| if on { Val::Px(3.0) } else { Val::ZERO };
            let at = |on: bool| if on { Val::ZERO } else { Val::Auto };
            p.spawn((
                Piece::Corner,
                Node { position_type: PositionType::Absolute, width: Val::Percent(28.0), height: Val::Percent(28.0), left: at(left), right: at(!left), top: at(top), bottom: at(!top), border: UiRect { left: edge(left), right: edge(!left), top: edge(top), bottom: edge(!top) }, ..default() },
                BorderColor::all(SEEN),
            ));
        }
        p.spawn((Piece::Words, line(14.0, SEEN), TextLayout::no_wrap(), Node { position_type: PositionType::Absolute, top: Val::Percent(108.0), ..default() }));
    });
    commands
        .spawn((MatchEntity, Node { position_type: PositionType::Absolute, top: Val::Percent(27.0), width: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(4.0), ..default() }, GlobalZIndex(crate::layers::PROMPTS)))
        .with_children(|p| {
            p.spawn((Piece::Warning, line(27.0, LOCKED)));
            p.spawn((Piece::Hint, line(15.0, ui::TEXT)));
        });
}

#[allow(clippy::too_many_arguments)]
fn show(
    time: Res<Time>,
    state: Res<MatchState>,
    (screen, controls, settings, content): (Res<Screen>, Res<Controls>, Res<Settings>, Res<Content>),
    me: Query<(&Player, &Health, &Arsenal), With<LocalPlayer>>,
    bodies: Query<(&VehicleBody, &Transform)>,
    camera: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut pieces: Query<(&Piece, &mut Node, Option<&mut Text>, Option<&mut TextColor>, Option<&mut BorderColor>, Option<&mut Visibility>)>,
    mut sounds: MessageWriter<PlaySfx>,
    mut wait: Local<(f32, f32)>,
) {
    let dt = time.delta_secs();
    wait.0 -= dt;
    wait.1 -= dt;
    let playing = matches!(*screen, Screen::None | Screen::Chat) && state.phase == Phase::Live;
    let me = me.single().ok().filter(|(_, h, _)| playing && h.alive());
    let lock = me.and_then(|(p, _, arsenal)| content.weapons.get(arsenal.current as usize).is_some_and(seeks).then(|| state.war.locks.iter().find(|l| l.by == p.id)).flatten()).copied();
    let spot = lock.and_then(|l| {
        let (camera, eye) = camera.single().ok()?;
        let at = match l.on {
            Prey::Vehicle(id) => bodies.iter().find(|(b, _)| b.id == id).map_or(l.at, |(b, t)| t.translation + Vec3::Y * b.kind.spec().half.y),
            Prey::Craft(_) => l.at,
        };
        camera.world_to_ndc(eye, at).filter(|p| p.z > 0.0 && p.x.abs() < 1.0 && p.y.abs() < 1.0)
    });
    if let Some(l) = lock
        && wait.0 <= 0.0
    {
        // Ticks that come faster and faster, then one steady note.
        let (sfx, gap) = if l.ready() { (oz_core::synth::Sfx::SeekerLock, 0.21) } else { (oz_core::synth::Sfx::SeekerTick, 0.26 - 0.18 * l.t) };
        sounds.write(PlaySfx::ui(sfx));
        wait.0 = gap;
    }
    // The other end of it.
    let mine = me.and_then(|(p, ..)| state.war.seat(p.id)).filter(|(v, _)| v.kind.flies());
    let chased = mine.is_some_and(|(v, _)| state.war.hunted.contains(&Prey::Vehicle(v.id)));
    let watched = mine.is_some_and(|(v, _)| state.war.locks.iter().any(|l| l.on == Prey::Vehicle(v.id)));
    if (chased || watched) && wait.1 <= 0.0 {
        sounds.write(PlaySfx::ui(oz_core::synth::Sfx::LockWarning).quiet(if chased { 1.0 } else { 0.55 }));
        wait.1 = if chased { 0.3 } else { 0.75 };
    }
    let blink = time.elapsed_secs().rem_euclid(0.4) < 0.28;
    let ready = lock.is_some_and(|l| l.ready());
    let color = if ready { LOCKED } else { SEEN };
    for (piece, mut node, text, tint, border, shown) in &mut pieces {
        let words = match piece {
            Piece::Frame => {
                if let Some(mut shown) = shown {
                    shown.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
                }
                if let (Some(p), Some(l)) = (spot, lock) {
                    let size = SIZE.0 + (SIZE.1 - SIZE.0) * l.t;
                    (node.width, node.height) = (Val::Px(size), Val::Px(size));
                    (node.left, node.top) = (Val::Percent((p.x + 1.0) * 50.0), Val::Percent((1.0 - p.y) * 50.0));
                    node.margin = UiRect { left: Val::Px(-size * 0.5), top: Val::Px(-size * 0.5), ..default() };
                }
                continue;
            }
            Piece::Corner => {
                if let Some(mut border) = border {
                    border.set_if_neq(BorderColor::all(color));
                }
                continue;
            }
            Piece::Words => {
                if let Some(mut tint) = tint {
                    tint.set_if_neq(TextColor(color));
                }
                if ready { "LOCKED - FIRE" } else { "LOCKING" }.to_string()
            }
            Piece::Warning if chased && blink => "MISSILE!".into(),
            Piece::Warning if watched && !chased => "THEY ARE LOCKING ON".into(),
            Piece::Hint if chased || watched => match mine {
                Some((v, 0)) if v.flares == 0.0 => format!("{} FLARES", if controls.gamepad { controls.pad(GamepadButton::RightThumb) } else { settings.bindings.label(Action::Melee) }),
                Some((v, 0)) if v.flaring() => "FLARES OUT".into(),
                Some((v, 0)) => format!("FLARES IN {:.0}", v.flares.ceil()),
                _ => String::new(),
            },
            _ => String::new(),
        };
        if let Some(mut text) = text
            && text.0 != words
        {
            text.0 = words;
        }
    }
}

/// White fire falling away behind an aircraft that has just let its flares go.
fn flares(time: Res<Time>, state: Res<MatchState>, bodies: Query<(&VehicleBody, &Transform)>, mut sparks: ResMut<Sparks>, mut carry: Local<f32>) {
    *carry += time.delta_secs();
    if *carry < 1.0 / 30.0 {
        return;
    }
    *carry = 0.0;
    for v in state.war.vehicles.iter().filter(|v| v.flaring()) {
        // (Six go, one after another; each burns as it falls.)
        let age = oz_sim::homing::FLARE_WAIT - v.flares;
        let Some((_, place)) = bodies.iter().find(|(b, _)| b.id == v.id) else { continue };
        for k in 0..6 {
            let t = age - k as f32 * 0.09;
            if !(0.0..2.2).contains(&t) {
                continue;
            }
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let out = place.rotation * Vec3::new(side * (4.0 + k as f32), 1.0, 3.0);
            // Where it was let go, more or less: the aircraft has moved on since.
            let at = place.translation - v.vel * t * 0.75 + out * t * (1.0 - 0.18 * t) - Vec3::Y * 3.2 * t * t;
            sparks.0.burst(&Emitter { count: (7, 10), ..preset::FLAME }, at, Vec3::Y, 1.6, None);
            sparks.0.burst(&Emitter { count: (1, 2), life: (1.0, 1.8), ..preset::SMOKE }, at, Vec3::Y, 0.8, None);
        }
    }
}
