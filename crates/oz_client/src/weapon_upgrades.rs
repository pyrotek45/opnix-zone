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
    // Developer photo switch: `OPNIX_FORCE_MENU=reforge` keeps this menu open anywhere.
    let forced = std::env::var("OPNIX_FORCE_MENU").is_ok_and(|m| m == "reforge") && state.phase == Phase::Night;
    let available = forced || health.alive() && state.phase == Phase::Night && !state.horde.is_down(player.id) && (at_bench || at_press);
    if forced && *screen == Screen::None {
        *screen = Screen::Reforge;
        dirty.0 = true;
    }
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
    let subtitle = format!("LEVEL {}   |   EVERY UPGRADE STAYS WITH THIS GUN", upgrade.total());
    crate::shop_ui::window(&mut commands, 820.0, &format!("ENHANCE {}", weapon.name), &subtitle, &format!("{points} PTS"), |body| {
        crate::shop_ui::section(body, "WHAT EACH UPGRADE DOES, AND WHAT IT COSTS");
        for track in UpgradeTrack::ALL {
            let level = upgrade.level(track);
            let now = stat(track, before);
            let mut choices = Vec::new();
            let mut detail = format!("NOW {now}");
            for count in [1, 5] {
                let act = Act::Order(PlayerCommand::EnhanceWeapon { weapon: arsenal.current, track, count });
                match upgrade.quote(track, count) {
                    Some(quote) => {
                        if count == 1 {
                            let after = oz_core::arsenal::WeaponState { progression: Some(quote.after), ..*value };
                            detail = format!("NOW {now}   ->   {}", stat(track, resolve(weapon, &after, &content.attachments)));
                        }
                        choices.push((format!("+{count}"), crate::shop_ui::Price::cost(quote.cost, "PTS", points), act));
                    }
                    // Always selectable (a controller always has somewhere to be); the bench
                    // turns down what cannot be bought, with a sound.
                    None => choices.push((format!("+{count}"), crate::shop_ui::Price::Tag("MAXED".into(), ui::DIM), act)),
                }
            }
            crate::shop_ui::choice_row(body, &mut order, &format!("{}   LEVEL {level}", track.name()), &detail, None, choices);
        }
        crate::shop_ui::note(body, "ESC / B TO CLOSE", ui::DIM);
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
    let forced = std::env::var("OPNIX_FORCE_MENU").is_ok_and(|m| m == "mods") && state.phase == Phase::Night;
    let available = forced || health.alive() && state.phase == Phase::Night && !state.horde.is_down(player.id)
        && prompt.0 == Some(Interact::ModBench) && arsenal.owns(arsenal.current as usize);
    if forced && *screen == Screen::None {
        *screen = Screen::ModBench;
        dirty.0 = true;
    }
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
    let subtitle = format!("{fitted} OF {MOD_SLOTS} SLOTS USED   |   FIT A MOD, THEN LEVEL IT UP");
    crate::shop_ui::window(&mut commands, 820.0, &format!("MODS FOR {}", weapon.name), &subtitle, &format!("{points} PTS"), |body| {
        use crate::shop_ui::{Item, Price};
        for kind in zombies::HORDE_MODS {
            let level = value.mod_level(kind);
            let price = zombies::mod_price(level);
            let (tag, cost) = if level >= MOD_MAX_LEVEL {
                ("", Price::Tag("MAXED".into(), ui::GOOD))
            } else if level == 0 && fitted >= MOD_SLOTS {
                ("", Price::Tag("SLOTS FULL".into(), ui::DIM))
            } else {
                (if level == 0 { "FIT" } else { "LEVEL UP" }, Price::cost(price, "PTS", points))
            };
            // Every row is selectable, so a controller always has a cursor; the bench
            // turns down what cannot be bought, with a sound.
            let item = Item::new(kind.name(), cost, Act::Order(PlayerCommand::FitMod { weapon: arsenal.current, kind })).tag(tag).detail(kind.blurb()).level(level, MOD_MAX_LEVEL);
            crate::shop_ui::row(body, &mut order, item);
        }
        crate::shop_ui::note(body, "ESC / B TO CLOSE", ui::DIM);
    });
}
