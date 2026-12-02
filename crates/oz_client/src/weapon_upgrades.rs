//! Horde's enhancement menu for a weapon that has passed through the reforge.

use crate::{input::Controls, ui::{self, Act, ActEvent, Order, Screen, UiDirty}};
use bevy::prelude::*;
use oz_core::{arsenal::{Resolved, resolve}, weapon_progression::UpgradeTrack};
use oz_sim::{prelude::*, zombies::{self, Interact}};

pub(crate) fn actions(
    controls: Res<Controls>,
    content: Res<Content>,
    state: Res<MatchState>,
    mut screen: ResMut<Screen>,
    mut dirty: ResMut<UiDirty>,
    players: Query<(&Player, &Arsenal, &Health), With<LocalPlayer>>,
    prompt: Res<crate::zombies_hud::Prompt>,
    mut events: EventReader<ActEvent>,
    mut orders: EventWriter<CommandEvent>,
    mut last: Local<Option<(u32, u8, oz_core::weapon_progression::WeaponProgression)>>,
) {
    let Ok((player, arsenal, health)) = players.single() else { return };
    let available = health.alive() && state.phase == Phase::Night && state.horde.power && !state.horde.is_down(player.id)
        && prompt.0 == Some(Interact::Forge) && zombies::is_upgraded(&content, arsenal.current as usize);
    if *screen != Screen::Reforge {
        *last = None;
        events.clear();
        if available && controls.interact && controls.use_target == crate::use_action::UseTarget::Reforge && *screen == Screen::None {
            *screen = Screen::Reforge;
            dirty.0 = true;
        }
        return;
    }
    if !available {
        *screen = if state.over() { Screen::GameOver } else { Screen::None };
        dirty.0 = true;
        events.clear();
        return;
    }
    let points = state.horde.survivor(player.id).map_or(0, |seat| seat.points);
    let progression = arsenal.state().and_then(|state| state.progression).unwrap_or_default();
    let signature = (points, arsenal.current, progression);
    if *last != Some(signature) {
        *last = Some(signature);
        dirty.0 = true;
    }
    for ActEvent(action) in events.read() {
        if let Act::Order(PlayerCommand::EnhanceWeapon { weapon, track, count }) = *action {
            orders.write(CommandEvent { player: player.id, command: PlayerCommand::EnhanceWeapon { weapon, track, count } });
        }
    }
}

fn stat(track: UpgradeTrack, values: Resolved) -> String {
    match track {
        UpgradeTrack::Firepower => format!("{:.0} DMG", values.damage),
        UpgradeTrack::Capacity => format!("{} RDS", values.mag),
        UpgradeTrack::Reload => format!("{:.2} S", values.reload),
        UpgradeTrack::Handling => format!("{:.2}X", values.handling),
        UpgradeTrack::Cadence => format!("{:.0} RPM", 60.0 / values.interval),
        UpgradeTrack::Accuracy => format!("{:.2}°", values.spread.to_degrees()),
    }
}

pub(crate) fn build(
    mut commands: Commands,
    screen: Res<Screen>,
    dirty: Res<UiDirty>,
    state: Option<Res<MatchState>>,
    content: Option<Res<Content>>,
    players: Query<(&Player, &Arsenal), With<LocalPlayer>>,
) {
    if *screen != Screen::Reforge || !dirty.0 {
        return;
    }
    let (Some(state), Some(content), Ok((player, arsenal))) = (state, content, players.single()) else { return };
    let Some((weapon, value)) = content.weapons.get(arsenal.current as usize).zip(arsenal.state()) else { return };
    let points = state.horde.survivor(player.id).map_or(0, |seat| seat.points);
    let upgrade = value.progression.unwrap_or_default();
    let mut order = Order::default();
    let before = resolve(weapon, value, &content.attachments);
    ui::root(&mut commands, 0.86).with_children(|root| {
        ui::label(root, format!("ENHANCE {}", weapon.name), 32.0, ui::TEXT);
        root.spawn(ui::panel(865.0)).with_children(|panel| {
            ui::label(panel, format!("LEVEL {}    {points} POINTS", upgrade.total()), 17.0, ui::ACCENT);
            for (i, track) in UpgradeTrack::ALL.into_iter().enumerate() {
                panel.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() }).with_children(|row| {
                    let stat_label = format!("{}  {}\n{}", track.name(), upgrade.level(track), stat(track, before));
                    row.spawn((Text::new(stat_label), TextFont { font_size: 14.0, ..default() }, TextColor(ui::TEXT), Node { width: Val::Px(165.0), ..default() }));
                    for (col, count) in [1, 5].into_iter().enumerate() {
                        let quote = upgrade.quote(track, count);
                        let caption = quote.map_or_else(|| "PRICE LIMIT".to_string(), |quote| {
                            let after = oz_core::arsenal::WeaponState { progression: Some(quote.after), ..*value };
                            let value = stat(track, resolve(weapon, &after, &content.attachments));
                            format!("+{count}   {value}    {} PTS", quote.cost)
                        });
                        let width = Val::Px(310.0);
                        if quote.is_some_and(|quote| quote.cost <= points) {
                            ui::grid_button(row, &mut order, caption, Act::Order(PlayerCommand::EnhanceWeapon { weapon: arsenal.current, track, count }), None, width, col as i32, i as i32);
                        } else {
                            ui::disabled(row, caption, width);
                        }
                    }
                });
            }
        });
        ui::back_button(root, &mut order);
    });
}
