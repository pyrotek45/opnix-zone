//! Resolve the shared use button once, when the press begins.
use crate::{input::Controls, props::DoorPrompt, stations::Nearby, ui::Screen, zombies_hud::Prompt};
use bevy::prelude::*;
use oz_sim::{loot::{Loot, Pickup}, objective, prelude::*, zombies::Interact};

pub const GIVE_UP_SECONDS: f32 = 2.0;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum UseTarget {
    #[default]
    None, Door(usize), Station(Entity), Horde(Interact), Reforge, ModBench,
    Help, Revive(u8), Bomb, Supply(u32), Pickup(Entity), Vehicle(u16), GetOut,
}
#[derive(Resource, Default)]
pub struct UseContext {
    pub player: Option<Entity>, pub target: UseTarget, pub injured: bool,
}

pub fn find(
    mut context: ResMut<UseContext>, screen: Res<Screen>, rules: Res<Rules>, state: Res<MatchState>,
    me: Query<(Entity, &Player, &Transform, &Health, &Arsenal), With<LocalPlayer>>,
    mates: Query<(&Player, &Transform), Without<LocalPlayer>>, items: Query<(Entity, &Transform, &Pickup, Option<&oz_sim::net::NetId>)>,
    door: Res<DoorPrompt>, station: Res<Nearby>, horde: Option<Res<Prompt>>, content: Res<Content>,
    placing: Res<crate::stations::Placement>, cam: Res<crate::killcam::KillCam>,
    map: Res<Map>, statics: Res<Statics>, solids: oz_sim::around::Solids,
) {
    *context = UseContext::default();
    let Ok((entity, player, body, hp, arsenal)) = me.single() else { return };
    if *screen != Screen::None || !hp.alive() || state.over() || state.phase == Phase::Lobby || cam.playing() { return; }
    context.player = Some(entity);
    let down = state.is_downed(player.id) || state.horde.is_down(player.id);
    context.injured = down || player.lost & oz_sim::player::limb::LEGS != 0;
    let feet = body.translation;
    let obj = &state.obj;
    context.target = if down { UseTarget::Help }
    else if !state.downed.is_empty() && let Some((mate, _)) = mates.iter().filter(|(mate, at)| mate.team == player.team
        && state.is_downed(mate.id) && oz_sim::revival::can_reach(&map, &statics, &solids, feet, at.translation))
        .min_by(|(a, at), (b, bt)| feet.distance_squared(at.translation).total_cmp(&feet.distance_squared(bt.translation)).then(a.id.cmp(&b.id))) { UseTarget::Revive(mate.id) }
    else if rules.horde && let Some(action) = horde.and_then(|prompt| prompt.0) {
        match action {
            Interact::Forge if oz_sim::zombies::is_upgraded(&content, arsenal.current as usize) => UseTarget::Reforge,
            Interact::Bench => UseTarget::Reforge,
            Interact::ModBench => UseTarget::ModBench,
            _ => UseTarget::Horde(action),
        }
    } else if obj.kind == objective::kind::BOMB && ((obj.bomb == objective::bomb::CARRIED
        && obj.carrier == player.id && obj.points.iter().any(|p| objective::in_site(p.at, feet)))
        || (obj.bomb == objective::bomb::PLANTED && player.team != obj.attackers && feet.distance(obj.bomb_at) < objective::DEFUSE_REACH)) { UseTarget::Bomb }
    else if placing.active() { UseTarget::None }
    else if state.war.seat(player.id).is_some() { UseTarget::GetOut }
    else if let Some(id) = crate::war::beside(&state, player, feet) { UseTarget::Vehicle(id) }
    else if let Some((e, _)) = station.0 { UseTarget::Station(e) }
    else if let Some((index, _)) = door.0 { UseTarget::Door(index) }
    else {
        let full = (rules.loot || rules.hunt) && arsenal.weapons.iter().filter(|w| w.owned).count() >= 2;
        items.iter().filter_map(|(item, at, pickup, net)| {
            let delta = at.translation - feet;
            let target = match pickup.loot {
                Loot::Supply { team, uses } if team == player.team && uses > 0 && delta.length_squared() < 2.2_f32.powi(2) => UseTarget::Supply(net?.0),
                Loot::Weapon { index, .. } if full && !arsenal.owns(index as usize) && delta.xz().length_squared() < 1.4_f32.powi(2) && delta.y.abs() < 1.6 => UseTarget::Pickup(item),
                _ => return None,
            };
            Some((delta.length_squared(), target))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(UseTarget::None, |(_, target)| target)
    };
}

#[derive(Clone, Copy, PartialEq)]
enum Action { Use(UseTarget), Reload, Zoom }

#[derive(Default)]
pub struct UsePress { active: Option<(Entity, Action, bool, f32)> }

impl UsePress {
    pub fn route(&mut self, held: bool, pressed: bool, context: &UseContext, pad: bool, zoom: bool, dt: f32, controls: &mut Controls) {
        let Some(player) = context.player else { self.active = None; return };
        if pressed {
            let action = if context.target != UseTarget::None { Action::Use(context.target) }
                else if pad && zoom { Action::Zoom } else if pad { Action::Reload } else { Action::Use(UseTarget::None) };
            // Keep essential hold interactions available to an injured rescuer or defuser.
            let other_hold = matches!(action, Action::Use(UseTarget::Revive(_) | UseTarget::Bomb))
                || matches!(action, Action::Use(UseTarget::Horde(value)) if value.held());
            self.active = Some((player, action, context.injured && !other_hold, 0.0));
        }
        let Some((owner, action, surrender, seconds)) = self.active.as_mut() else { return };
        if *owner != player || (*surrender && !context.injured) { self.active = None; return; }
        if *surrender && held {
            if !pressed { *seconds += dt; }
            controls.give_up_progress = (*seconds / GIVE_UP_SECONDS).min(1.0);
            if *seconds >= GIVE_UP_SECONDS { controls.give_up = true; self.active = None; }
            return;
        }
        let tap = if *surrender { !held } else { pressed };
        let use_held = !*surrender && held || tap;
        match *action {
            Action::Reload => { controls.reload |= use_held; controls.reload_pressed |= tap; }
            Action::Zoom => controls.zoom_pressed |= tap,
            Action::Use(target) if target == context.target => {
                controls.use_target = target;
                controls.interact |= tap;
                controls.interact_held |= use_held;
            }
            _ => { self.active = None; return; }
        }
        if !held { self.active = None; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(press: &mut UsePress, held: bool, fresh: bool, target: UseTarget, injured: bool, dt: f32) -> Controls {
        let mut c = Controls::default();
        press.route(held, fresh, &UseContext { player: Some(Entity::PLACEHOLDER), target, injured }, true, false, dt, &mut c);
        c
    }
    #[test]
    fn a_door_owns_the_whole_press_and_reload_requires_a_fresh_press() {
        let mut p = UsePress::default();
        let c = sample(&mut p, true, true, UseTarget::Door(1), false, 0.01);
        assert!(c.interact && !c.reload && !c.zoom_pressed);
        assert!(!sample(&mut p, true, false, UseTarget::None, false, 0.50).reload);
        sample(&mut p, false, false, UseTarget::None, false, 0.01);
        assert!(sample(&mut p, true, true, UseTarget::None, false, 0.01).reload_pressed);
    }
    #[test]
    fn giving_up_needs_two_uninterrupted_seconds_and_consumes_release() {
        let mut p = UsePress::default();
        let tap = |p: &mut UsePress, held, fresh, dt| sample(p, held, fresh, UseTarget::Door(2), true, dt);
        assert!(!tap(&mut p, true, true, 2.5).give_up);
        assert!(!tap(&mut p, true, false, 1.9).give_up);
        let short = tap(&mut p, false, false, 0.01);
        assert!(short.interact && !short.give_up);
        tap(&mut p, true, true, 0.01);
        assert_eq!(tap(&mut p, true, false, 1.0).give_up_progress, 0.5);
        let end = tap(&mut p, true, false, 1.0);
        assert!(end.give_up && !end.interact && !end.reload);
        assert!(!tap(&mut p, true, false, 3.0).give_up);
        assert!(!tap(&mut p, false, false, 0.01).interact);
    }
    #[test]
    fn an_injured_helper_can_hold_to_revive_and_losing_the_target_cancels() {
        let mut p = UsePress::default();
        assert!(sample(&mut p, true, true, UseTarget::Revive(7), true, 0.01).interact_held);
        let held = sample(&mut p, true, false, UseTarget::Revive(7), true, 3.0);
        assert!(held.interact_held && !held.give_up);
        assert!(!sample(&mut p, true, false, UseTarget::Revive(8), true, 0.01).interact_held);
        assert!(!sample(&mut p, true, false, UseTarget::None, true, 3.0).give_up);
    }
}
