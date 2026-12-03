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
    // The gun bench upgrades any gun in hand; the reforge press only reforged ones, with power.
    let at_bench = prompt.0 == Some(Interact::Bench) && arsenal.owns(arsenal.current as usize);
    let at_press = prompt.0 == Some(Interact::Forge) && state.horde.power && zombies::is_upgraded(&content, arsenal.current as usize);
    let available = health.alive() && state.phase == Phase::Night && !state.horde.is_down(player.id) && (at_bench || at_press);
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
                        // Always selectable (a controller always has somewhere to be); the
                        // bench turns down what you cannot afford, with a sound.
                        let caption = if quote.is_some_and(|quote| quote.cost > points) { format!("{caption}   (SHORT)") } else { caption };
                        ui::grid_button(row, &mut order, caption, Act::Order(PlayerCommand::EnhanceWeapon { weapon: arsenal.current, track, count }), None, width, col as i32, i as i32);
                    }
                });
            }
        });
        ui::back_button(root, &mut order);
    });
}

/// The mod bench menu: opens on Use at the bench, sends what is bought.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mod_actions(
    controls: Res<Controls>,
    state: Res<MatchState>,
    mut screen: ResMut<Screen>,
    mut dirty: ResMut<UiDirty>,
    players: Query<(&Player, &Arsenal, &Health), With<LocalPlayer>>,
    prompt: Res<crate::zombies_hud::Prompt>,
    mut events: EventReader<ActEvent>,
    mut orders: EventWriter<CommandEvent>,
    mut last: Local<Option<(u32, u8, [Option<(oz_core::arsenal::ModKind, u8)>; oz_core::arsenal::MOD_SLOTS])>>,
) {
    let Ok((player, arsenal, health)) = players.single() else { return };
    let available = health.alive() && state.phase == Phase::Night && !state.horde.is_down(player.id)
        && prompt.0 == Some(Interact::ModBench) && arsenal.owns(arsenal.current as usize);
    if *screen != Screen::ModBench {
        *last = None;
        if available && controls.interact && controls.use_target == crate::use_action::UseTarget::ModBench && *screen == Screen::None {
            *screen = Screen::ModBench;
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
    let mods = arsenal.state().map_or([None; oz_core::arsenal::MOD_SLOTS], |w| w.mods);
    let signature = (points, arsenal.current, mods);
    if *last != Some(signature) {
        *last = Some(signature);
        dirty.0 = true;
    }
    for ActEvent(action) in events.read() {
        if let Act::Order(PlayerCommand::FitMod { weapon, kind }) = *action {
            orders.write(CommandEvent { player: player.id, command: PlayerCommand::FitMod { weapon, kind } });
        }
    }
}

pub(crate) fn build_mods(
    mut commands: Commands,
    screen: Res<Screen>,
    dirty: Res<UiDirty>,
    state: Option<Res<MatchState>>,
    content: Option<Res<Content>>,
    players: Query<(&Player, &Arsenal), With<LocalPlayer>>,
) {
    use oz_core::arsenal::{MOD_MAX_LEVEL, MOD_SLOTS};
    if *screen != Screen::ModBench || !dirty.0 {
        return;
    }
    let (Some(state), Some(content), Ok((player, arsenal))) = (state, content, players.single()) else { return };
    let Some((weapon, value)) = content.weapons.get(arsenal.current as usize).zip(arsenal.state()) else { return };
    let points = state.horde.survivor(player.id).map_or(0, |seat| seat.points);
    let fitted = value.mods.iter().flatten().count();
    let mut order = Order::default();
    ui::root(&mut commands, 0.86).with_children(|root| {
        ui::label(root, format!("MODS FOR {}", weapon.name), 32.0, ui::TEXT);
        root.spawn(ui::panel(760.0)).with_children(|panel| {
            ui::label(panel, format!("{fitted} OF {MOD_SLOTS} SLOTS FITTED    {points} POINTS"), 17.0, ui::ACCENT);
            for (i, kind) in zombies::HORDE_MODS.into_iter().enumerate() {
                let level = value.mod_level(kind);
                let price = zombies::mod_price(level);
                let label = format!("{:<10} {}   {}", kind.name(), "*".repeat(level as usize) + &"-".repeat((MOD_MAX_LEVEL - level) as usize), kind.blurb());
                let caption = if level >= MOD_MAX_LEVEL {
                    format!("{label}   MAXED")
                } else if level == 0 && fitted >= MOD_SLOTS {
                    format!("{label}   SLOTS FULL")
                } else {
                    let short = if price > points { "   (SHORT)" } else { "" };
                    format!("{label}   {} {price} PTS{short}", if level == 0 { "FIT" } else { "LEVEL UP" })
                };
                // Every row is selectable, so a controller always has a cursor; the bench
                // turns down what cannot be bought, with a sound.
                ui::grid_button(panel, &mut order, caption, Act::Order(PlayerCommand::FitMod { weapon: arsenal.current, kind }), None, Val::Px(720.0), 0, i as i32);
            }
        });
        ui::back_button(root, &mut order);
    });
}
