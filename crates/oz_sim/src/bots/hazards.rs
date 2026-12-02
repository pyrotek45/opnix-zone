//! Choose a short, traversable escape when an immediate hazard overrides the current objective.
use crate::{combat::{self, Impact, Projectile}, objective, prelude::*};
use bevy::prelude::*;

#[derive(Clone, Copy)]
struct Hazard {
    center: Vec3,
    radius: f32,
    safe_team: Option<u8>,
    bomb: bool,
}

#[derive(Resource, Default)]
pub(crate) struct Avoidance {
    next: f32,
    hazards: Vec<Hazard>,
    routes: Vec<(Entity, Vec3)>,
}

fn clearance(at: Vec3, hazards: &[Hazard], team: u8, can_defuse: bool) -> f32 {
    hazards.iter().filter(|h| h.safe_team != Some(team) && !(h.bomb && can_defuse))
        .map(|h| at.distance(h.center) - h.radius).fold(f32::INFINITY, f32::min)
}

fn escape(feet: Vec3, hazards: &[Hazard], team: u8, can_defuse: bool, permitted: impl Fn(Vec3) -> Option<Vec3>) -> Option<Vec3> {
    let start = clearance(feet, hazards, team, can_defuse);
    if start > 0.0 { return None; }
    let mut best = None;
    let mut score = start;
    for index in 0..12 {
        let (x, z) = (index as f32 * std::f32::consts::TAU / 12.0).sin_cos();
        let direction = Vec3::new(x, 0.0, z);
        for distance in [6.0, 2.25] {
            let Some(end) = permitted(feet + direction * distance) else { continue };
            let middle = clearance(feet.lerp(end, 0.5), hazards, team, can_defuse);
            let safety = clearance(end, hazards, team, can_defuse);
            if middle >= start - 0.15 && safety > score + 0.02 {
                score = safety;
                best = Some(end);
            }
        }
    }
    best
}

pub(crate) fn evade(
    time: Res<Time>, state: Res<MatchState>, map: Res<Map>, statics: Res<Statics>,
    nav: Option<Res<crate::nav::Nav>>, horde_nav: Option<Res<crate::zombies::HordeNav>>,
    shots: Query<(&Projectile, &Transform)>, mut avoidance: ResMut<Avoidance>,
    mut bots: Query<(Entity, &Player, &Health, &Transform, &mut PlayerInput), With<Bot>>,
) {
    let cache = &mut *avoidance;
    if state.phase == Phase::Lobby || state.over() {
        cache.routes.clear();
        cache.next = 0.0;
        return;
    }
    let now = time.elapsed_secs();
    if now >= cache.next {
        cache.next = now + 0.16;
        cache.hazards.clear();
        cache.routes.clear();
        for (shot, at) in &shots {
            if !combat::bounces(shot) { continue; }
            let (radius, safe_team) = match shot.effect {
                Impact::Blast if shot.splash > 0.0 => (shot.splash, shot.owner.map(|_| shot.team)),
                Impact::Flash { radius, .. } => (radius, None),
                _ => continue,
            };
            let mut projected = *shot;
            let mut center = at.translation;
            let step = shot.life.clamp(0.0, 0.65) / 6.0;
            for _ in 0..6 { center = combat::bounce_step(&map, &statics, center, &mut projected, step); }
            cache.hazards.push(Hazard { center, radius: radius + 1.5, safe_team, bomb: false });
        }
        cache.hazards.extend(state.fires.iter().map(|f| Hazard { center: f.at, radius: 3.0, safe_team: None, bomb: false }));
        let obj = &state.obj;
        if obj.bomb == objective::bomb::PLANTED && obj.fuse < objective::DEFUSE_SECONDS + 1.0 {
            cache.hazards.push(Hazard { center: obj.bomb_at, radius: objective::BLAST_RADIUS + 2.0, safe_team: None, bomb: true });
        }
        if cache.hazards.is_empty() { return; }
        let Some(nav) = horde_nav.as_deref().map(|h| &h.nav).or(nav.as_deref()) else { return };
        for (entity, me, hp, at, _) in &bots {
            if !hp.alive() || state.is_downed(me.id) || state.horde.is_down(me.id) { continue; }
            let feet = at.translation;
            let defuse_left = objective::DEFUSE_SECONDS * if obj.actor == me.id { 1.0 - obj.progress } else { 1.0 };
            let can_defuse = me.team != obj.attackers && obj.fuse > defuse_left + (feet.distance(obj.bomb_at) - objective::DEFUSE_REACH).max(0.0) / 5.4;
            if let Some(goal) = escape(feet, &cache.hazards, me.team, can_defuse, |end| {
                let y = crate::player::ground_under(&map, &statics, end.x, end.z, feet.y + 0.5);
                let to = Vec3::new(end.x, y, end.z);
                (map.in_bounds(to.x, to.z) && nav.walkable(to) && nav.line_clear(feet, to)).then_some(to)
            }) { cache.routes.push((entity, goal)); }
        }
    }
    for &(entity, goal) in &cache.routes {
        let Ok((_, me, hp, at, mut input)) = bots.get_mut(entity) else { continue };
        if !hp.alive() || state.is_downed(me.id) || state.horde.is_down(me.id) { continue; }
        let dir = (goal - at.translation).xz().normalize_or_zero();
        if dir == Vec2::ZERO { continue; }
        input.yaw = super::turn(input.yaw, super::yaw_to(dir), 15.0 * sim_dt(&time));
        let forward = Vec2::new(-input.yaw.sin(), -input.yaw.cos());
        input.movement = Vec2::new(dir.dot(Vec2::new(input.yaw.cos(), -input.yaw.sin())), dir.dot(forward));
        let legs = me.lost & crate::player::limb::LEGS;
        input.stance = if legs == 0 { stance::STAND } else if legs == crate::player::limb::LEGS { stance::PRONE } else { stance::CROUCH };
        input.buttons = if legs == 0 { buttons::SPRINT } else { 0 };
        input.interact = false;
        input.cover = 0;
        input.lean = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escape_uses_a_walkable_exit_away_from_both_blasts() {
        let blasts = [Vec3::ZERO, Vec3::X * 6.0].map(|center| Hazard { center, radius: 8.0, safe_team: Some(1), bomb: false });
        let start = Vec3::X;
        let goal = escape(start, &blasts, 0, false, |p| (p.z < -0.5).then_some(p)).unwrap();
        assert!(goal.z < -3.0 && clearance(goal, &blasts, 0, false) > clearance(start, &blasts, 0, false));
        assert!(escape(start, &blasts, 1, false, Some).is_none());
        assert!(escape(start, &blasts, 0, false, |_| None).is_none());
    }
    #[test]
    fn a_possible_defuse_outweighs_the_bomb_but_never_a_nearby_grenade() {
        let h = Hazard { center: Vec3::ZERO, radius: 12.0, safe_team: None, bomb: true };
        assert!(escape(Vec3::ZERO, &[h], 1, true, Some).is_none());
        assert!(escape(Vec3::ZERO, &[h], 1, false, Some).is_some());
        assert!(escape(Vec3::ZERO, &[h, Hazard { bomb: false, ..h }], 1, true, Some).is_some());
    }
}
