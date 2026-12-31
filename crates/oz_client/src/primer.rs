//! The controls card: for the first moments of a match, the few keys (or pad buttons) that
//! matter most, as small key caps down the left side. F2 turns it off for good (and back
//! on), as does CONTROLS LIST in the HUD settings; F1 opens the full page any time.

use crate::{ClientSet, bindings::Action, input::Controls, settings::Settings, ui};
use bevy::prelude::*;
use oz_sim::prelude::*;

/// Seconds the card stays up once the match is on, and how long it takes to fade.
const SHOWN: f32 = 14.0;
const FADE: f32 = 1.5;

#[derive(Component)]
struct Card;

#[derive(Resource, Default)]
struct Primer {
    age: f32,
    /// What the card on screen was built for.
    built: Option<(bool, Vec<(String, &'static str)>)>,
}

pub struct PrimerPlugin;

impl Plugin for PrimerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Primer>()
            .add_systems(OnEnter(MatchPhase::Active), |mut primer: ResMut<Primer>| *primer = Primer::default())
            .add_systems(Update, show.in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

fn lines(controls: &Controls, settings: &Settings) -> Vec<(String, &'static str)> {
    let key = |action| settings.bindings.label(action);
    if controls.gamepad {
        use GamepadButton as B;
        return [(B::LeftTrigger2, "AIM"), (B::West, "RELOAD / USE"), (B::LeftThumb, "SPRINT"), (B::East, "CROUCH"), (B::LeftTrigger, "TAKE COVER"), (B::RightTrigger, "THROW GEAR"), (B::Start, "ALL CONTROLS")].map(|(button, what)| (controls.pad(button), what)).to_vec();
    }
    vec![
        (key(Action::Aim), "AIM"),
        (key(Action::Reload), "RELOAD"),
        (key(Action::Interact), "USE"),
        (key(Action::Sprint), "SPRINT"),
        (key(Action::Crouch), "CROUCH"),
        (key(Action::Cover), "TAKE COVER"),
        (key(Action::Gear), "THROW GEAR"),
        ("F1".into(), "ALL CONTROLS"),
        ("F2".into(), "HIDE THIS"),
    ]
}

#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut primer: ResMut<Primer>,
    (mut settings, keys, controls, state, screen, spectate): (ResMut<Settings>, Res<ButtonInput<KeyCode>>, Res<Controls>, Res<MatchState>, Res<ui::Screen>, Res<crate::spectate::Spectate>),
    cards: Query<Entity, With<Card>>,
    mut texts: Query<&mut TextColor>,
    mut panels: Query<(&mut BackgroundColor, Option<&mut BorderColor>)>,
    children: Query<&Children>,
) {
    let playing = *screen == ui::Screen::None && !spectate.enabled && state.phase != Phase::Lobby;
    if playing && keys.just_pressed(KeyCode::F2) {
        // On screen: gone, for this match and the next. Not on screen: back again.
        let showing = settings.show_controls && primer.age <= SHOWN;
        settings.show_controls = !showing;
        settings.save();
        primer.age = 0.0;
    }
    if playing {
        primer.age += time.delta_secs();
    }
    if !playing || !settings.show_controls || primer.age > SHOWN {
        for card in &cards {
            commands.entity(card).despawn();
        }
        primer.built = None;
        return;
    }
    let wanted = (controls.gamepad, lines(&controls, &settings));
    if primer.built.as_ref() != Some(&wanted) || cards.is_empty() {
        for card in &cards {
            commands.entity(card).despawn();
        }
        commands
            .spawn((
                MatchEntity,
                Card,
                Node { position_type: PositionType::Absolute, left: Val::Px(20.0), top: Val::Percent(11.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), padding: UiRect::all(Val::Px(8.0)), border: UiRect::left(Val::Px(3.0)), ..default() },
                BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.45)),
                BorderColor::all(ui::ACCENT),
                GlobalZIndex(crate::layers::LESSONS),
            ))
            .with_children(|card| {
                for (key, what) in &wanted.1 {
                    card.spawn(Node { column_gap: Val::Px(9.0), align_items: AlignItems::Center, ..default() }).with_children(|line| {
                        line.spawn(Node { width: Val::Px(70.0), justify_content: JustifyContent::End, ..default() }).with_children(|cell| ui::keycap(cell, key, 11.0));
                        ui::label(line, *what, 12.0, ui::TEXT);
                    });
                }
            });
        primer.built = Some(wanted);
        return;
    }
    // Fading out at the end.
    let left = SHOWN - primer.age;
    if left < FADE {
        let keep = (1.0 - time.delta_secs() / left.max(0.02)).clamp(0.0, 1.0);
        for entity in cards.iter().flat_map(|card| std::iter::once(card).chain(children.iter_descendants(card))) {
            if let Ok(mut color) = texts.get_mut(entity) {
                let a = color.0.alpha();
                color.0.set_alpha(a * keep);
            }
            if let Ok((mut back, border)) = panels.get_mut(entity) {
                let a = back.0.alpha();
                back.0.set_alpha(a * keep);
                if let Some(mut border) = border {
                    let a = border.top.alpha();
                    let faded = border.top.with_alpha(a * keep);
                    *border = BorderColor::all(faded);
                }
            }
        }
    }
}
