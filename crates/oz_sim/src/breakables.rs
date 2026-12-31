//! The parts of a map that change as you play: doors, glass and street
//! clutter.
//!
//! * **Doors** open and close (walk up and press Use; bots shoulder through
//!   them) and can be shot or blown off their hinges.
//! * **Windows** are glass: any bullet or blast through one shatters it - house windows and
//!   car windows alike (a car's glass goes with the car, too).
//! * **Clutter** - bins, benches, mailboxes, crate stacks, parked cars and
//!   barrels - is cover until it is shot apart; barrels and cars explode,
//!   and one blast can set off the next.
//!
//! The state of every piece lives in [`MatchState`] (`doors`, `panes`,
//! `clutter`), so every machine - and anyone joining late - agrees on it.
//! Each machine spawns the pieces from the map and keeps their collision in
//! step with that state; only the authority changes it.

use crate::{
    around::{Cells, SolidGrid, squares_of},
    combat::{Grid, Solid, blast_players, splash},
    player::{Health, Player},
    session::{Content, Map, MatchEntity},
    state::{CommandEvent, FxEvent, MatchState, PlayerCommand},
};
use bevy::prelude::*;
use oz_core::{collide::Aabb, synth::Sfx, worldgen::DoorSpec};

pub mod door {
    pub const CLOSED: u8 = 0;
    /// Swung open to the doorway's +across side.
    pub const OPEN: u8 = 1;
    pub const BROKEN: u8 = 2;
    /// Swung open the other way, to the -across side.
    pub const OPEN_BACK: u8 = 3;

    /// Open either way.
    pub fn is_open(status: u8) -> bool {
        status == OPEN || status == OPEN_BACK
    }
}

const DOOR_HEALTH: f32 = 110.0;
const DOOR_THICK: f32 = 0.06;
/// How close you must be to work a door.
pub const DOOR_REACH: f32 = 2.2;

#[derive(Component, Clone, Copy)]
pub struct Door {
    pub index: usize,
    pub hp: f32,
}

#[derive(Component, Clone, Copy)]
pub struct Pane {
    pub index: usize,
}

#[derive(Component, Clone, Copy)]
pub struct ClutterPiece {
    pub index: usize,
    pub hp: f32,
    /// Shot to pieces but still standing: burning down to the bang (seconds left, who did it).
    pub fuse: Option<(f32, u8)>,
}

/// The clutter state value that means "burning, about to blow" (see [`MatchState::clutter`]).
pub const BURNING: u8 = 1;
/// How long a wrecked car or barrel smokes and burns before it goes up.
pub const COOK_OFF: f32 = 3.5;

/// A bullet's path through the world, for breaking what it passes.
#[derive(Message, Clone, Copy, Debug)]
pub struct Trace {
    pub origin: Vec3,
    pub dir: Vec3,
    pub reach: f32,
    pub damage: f32,
    pub by: u8,
}

/// Where a door panel sits (bottom centre) and its half extents, closed or swung open.
///
/// (The panel is turned with the building it is in, by [`DoorSpec::yaw`].)
pub fn door_pose(spec: &DoorSpec, open: bool) -> (Vec3, Vec3) {
    let (at, half) = square_pose(spec, open);
    (spec.placed(at), half)
}

/// The same as if the building stood square to the world.
fn square_pose(spec: &DoorSpec, open: bool) -> (Vec3, Vec3) {
    let along = if spec.along_x { Vec3::X } else { Vec3::Z };
    let across = if spec.along_x { Vec3::Z } else { Vec3::X };
    let w = spec.width * 0.5;
    let h = spec.height * 0.5;
    if open {
        // Swung a quarter turn about the hinge at one end of the opening.
        let hinge = spec.center - along * w;
        (hinge + across * (w + DOOR_THICK) + along * DOOR_THICK, along * DOOR_THICK + across * w + Vec3::Y * h)
    } else {
        (spec.center, along * w + across * DOOR_THICK + Vec3::Y * h)
    }
}

/// Where a door panel sits and its half extents for a door state: closed across the doorway,
/// or swung a quarter turn to whichever side it opened to.
pub fn door_leaf(spec: &DoorSpec, status: u8) -> (Vec3, Vec3) {
    let (at, half) = square_leaf(spec, status);
    (spec.placed(at), half)
}

fn square_leaf(spec: &DoorSpec, status: u8) -> (Vec3, Vec3) {
    match status {
        door::OPEN_BACK => {
            let (at, half) = square_pose(spec, true);
            // The mirror image of the forward swing, through the doorway's centre line.
            let across = if spec.along_x { Vec3::Z } else { Vec3::X };
            let out = (at - spec.center).dot(across);
            (at - across * 2.0 * out, half)
        }
        status => square_pose(spec, status == door::OPEN),
    }
}

/// Does a body (feet at `feet`, `height` tall, `radius` round) overlap a box standing on
/// `bottom` (its bottom centre) with half extents `half`?
pub fn body_overlaps(feet: Vec3, height: f32, radius: f32, bottom: Vec3, half: Vec3) -> bool {
    let center = bottom + Vec3::Y * half.y;
    feet.y + height > center.y - half.y && feet.y + oz_core::collide::STEP < center.y + half.y && (feet.x - center.x).abs() < half.x + radius && (feet.z - center.z).abs() < half.z + radius
}

/// Which way a door should swing open: away from whoever opens it (`from`), unless that
/// would put the leaf into somebody - then the other way, if that side is clear. Bodies
/// left overlapping it anyway are pushed clear by the movement code (see
/// [`crate::player::move_players`]).
pub fn swing_for(spec: &DoorSpec, from: Vec3, bodies: &[Vec3]) -> u8 {
    let across = if spec.along_x { Vec3::Z } else { Vec3::X };
    let (from, bodies) = (spec.squared(from), bodies.iter().map(|b| spec.squared(*b)).collect::<Vec<_>>());
    let away = if (from - spec.center).dot(across) <= 0.0 { door::OPEN } else { door::OPEN_BACK };
    let other = if away == door::OPEN { door::OPEN_BACK } else { door::OPEN };
    let clear = |status: u8| {
        let (at, half) = square_leaf(spec, status);
        // A little margin: nobody should end up brushing the leaf either.
        !bodies.iter().any(|b| body_overlaps(*b, 1.8, crate::player::BODY_RADIUS + 0.1, at, half))
    };
    if clear(away) || !clear(other) { away } else { other }
}

/// Every machine: make the pieces from the map, and size the shared state for them.
pub fn spawn_breakables(mut commands: Commands, map: Res<Map>, mut state: ResMut<MatchState>) {
    if state.doors.len() != map.doors.len() {
        state.doors = vec![door::CLOSED; map.doors.len()];
    }
    if state.panes.len() != map.windows.len() {
        state.panes = vec![0; map.windows.len()];
    }
    if state.clutter.len() != map.clutter.len() {
        state.clutter = vec![255; map.clutter.len()];
    }
    for (index, spec) in map.doors.iter().enumerate() {
        let (at, half) = door_pose(spec, false);
        commands.spawn((MatchEntity, Door { index, hp: DOOR_HEALTH }, Solid { half, yaw: spec.yaw }, Transform::from_translation(at)));
    }
    for (index, spec) in map.windows.iter().enumerate() {
        commands.spawn((MatchEntity, Pane { index }, Transform::from_translation(spec.center)));
    }
    for (index, piece) in map.clutter.iter().enumerate() {
        commands.spawn((MatchEntity, ClutterPiece { index, hp: piece.kind.health(), fuse: None }, Solid { half: piece.half(), yaw: piece.yaw }, Transform::from_translation(piece.pos)));
    }
}

/// Every machine: keep collision in step with the shared state.
pub fn sync_breakables(
    mut commands: Commands,
    map: Res<Map>,
    state: Res<MatchState>,
    mut doors: Query<(Entity, &Door, &mut Transform, Option<&mut Solid>), Without<ClutterPiece>>,
    clutter: Query<(Entity, &ClutterPiece), With<Solid>>,
    added: Query<(), Or<(Added<Door>, Added<ClutterPiece>)>>,
    mut last: Local<(Vec<u8>, Vec<u8>)>,
) {
    // (A large map has thousands of them: only when one has changed.)
    if !state.is_changed() || added.is_empty() && last.0 == state.doors && last.1 == state.clutter {
        return;
    }
    last.0.clone_from(&state.doors);
    last.1.clone_from(&state.clutter);
    for (entity, door, mut transform, solid) in &mut doors {
        let Some(spec) = map.doors.get(door.index) else {
            continue;
        };
        match state.doors.get(door.index).copied().unwrap_or(door::CLOSED) {
            door::BROKEN => {
                if solid.is_some() {
                    commands.entity(entity).remove::<Solid>();
                }
            }
            status => {
                let (at, half) = door_leaf(spec, status);
                if transform.translation != at {
                    transform.translation = at;
                }
                match solid {
                    Some(mut solid) if solid.half != half => solid.half = half,
                    Some(_) => {}
                    None => {
                        commands.entity(entity).insert(Solid { half, yaw: spec.yaw });
                    }
                }
            }
        }
    }
    for (entity, piece) in &clutter {
        if state.clutter.get(piece.index).is_some_and(|hp| *hp == 0) {
            commands.entity(entity).remove::<Solid>();
        }
    }
}

/// The doors and windows of the map by where they are: neither ever moves.
#[derive(Default)]
pub struct Openings {
    source: usize,
    doors: Cells<u32>,
    panes: Cells<u32>,
}

impl Openings {
    /// Sorts them anew for another map.
    fn follow(&mut self, map: &Map) {
        let source = std::sync::Arc::as_ptr(&map.0) as usize;
        if self.source == source {
            return;
        }
        *self = Self { source, ..default() };
        for (i, d) in map.doors.iter().enumerate() {
            self.doors.insert(squares_of(&Aabb::new(d.center, Vec3::splat(d.width * 0.5)), 1.0), i as u32);
        }
        for (i, w) in map.windows.iter().enumerate() {
            let (at, half) = w.hit_box(&map.clutter);
            self.panes.insert(squares_of(&Aabb::new(at, half).turned(w.yaw), 0.0), i as u32);
        }
    }
}

/// Authority: Use on a door near you opens or closes it; bots push through closed doors.
pub fn work_doors(
    map: Res<Map>,
    mut state: ResMut<MatchState>,
    mut orders: MessageReader<CommandEvent>,
    players: Query<(&Player, &Transform, &Health, Has<crate::bots::Bot>)>,
    mut fx: MessageWriter<FxEvent>,
    mut openings: Local<Openings>,
) {
    openings.follow(&map);
    // Everyone standing, for picking the side a door swings to.
    let bodies: Vec<Vec3> = players.iter().filter(|(_, _, h, _)| h.alive()).map(|(_, t, ..)| t.translation).collect();
    let toggle = |index: usize, from: Vec3, state: &mut MatchState, fx: &mut MessageWriter<FxEvent>| {
        let Some(status) = state.doors.get_mut(index) else {
            return;
        };
        if *status == door::BROKEN {
            return;
        }
        let Some(spec) = map.doors.get(index) else {
            return;
        };
        *status = if door::is_open(*status) { door::CLOSED } else { swing_for(spec, from, &bodies) };
        if let Some(spec) = map.doors.get(index) {
            fx.write(FxEvent::Sound { sfx: Sfx::DoorOpen, at: Some(spec.center + Vec3::Y) });
        }
    };
    for order in orders.read() {
        let PlayerCommand::Door(index) = order.command else {
            continue;
        };
        let index = index as usize;
        let near = players.iter().find(|(p, t, h, _)| p.id == order.player && h.alive() && !state.is_downed(p.id) && map.doors.get(index).is_some_and(|d| d.center.distance(t.translation) < DOOR_REACH + 0.6));
        if let Some((_, from, ..)) = near {
            toggle(index, from.translation, &mut state, &mut fx);
        }
    }
    // Bots open any closed door they walk into.
    for (_, transform, health, bot) in &players {
        if !bot || !health.alive() {
            continue;
        }
        // Anywhere against the leaf, not just square in the middle of it: a bot pushing at
        // the edge of a closed door would otherwise stand there forever.
        let at = transform.translation;
        let close = openings.doors.near(at.xz(), 0.5).map(|i| i as usize).find(|&i| {
            let d = &map.doors[i];
            let (along, across) = d.ways();
            let off = at - d.center;
            state.doors.get(i) == Some(&door::CLOSED) && off.dot(across).abs() < 1.0 && off.dot(along).abs() < d.width * 0.5 + 0.35 && (d.center.y - at.y).abs() < 1.0
        });
        if let Some(index) = close {
            toggle(index, transform.translation, &mut state, &mut fx);
        }
    }
}

/// Explosions this frame, gathered for [`break_things`] (which also causes some).
#[derive(Resource, Default)]
pub struct Blasts(pub Vec<(Vec3, f32)>);

pub fn collect_blasts(mut events: MessageReader<FxEvent>, mut blasts: ResMut<Blasts>) {
    blasts.0.extend(events.read().filter_map(|e| if let FxEvent::Explosion { at, radius } = e { Some((*at, *radius)) } else { None }));
}

/// Authority: bullets break what they pass through or stop on; blasts break what is near.
#[allow(clippy::too_many_arguments)]
pub fn break_things(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<crate::session::Statics>,
    content: Res<Content>,
    grid: Res<Grid>,
    mut state: ResMut<MatchState>,
    mut traces: MessageReader<Trace>,
    mut pending: ResMut<Blasts>,
    mut doors: Query<(&mut Door, &Transform, &Solid), Without<ClutterPiece>>,
    mut clutter: Query<(&mut ClutterPiece, &Transform, &Solid), Without<Door>>,
    mut players: Query<(&Transform, &mut Health, &mut Player), (Without<crate::combat::Projectile>, Without<crate::structures::Structure>, Without<Door>, Without<ClutterPiece>)>,
    mut hits: MessageWriter<crate::combat::Hit>,
    mut fx: MessageWriter<FxEvent>,
    (solids, mut openings): (Res<SolidGrid>, Local<Openings>),
) {
    openings.follow(&map);
    let blasts = std::mem::take(&mut pending.0);
    let mut chain: Vec<(Vec3, f32, f32, u8)> = Vec::new();
    let hurt_clutter = |piece: &mut ClutterPiece, amount: f32, by: u8, state: &mut MatchState, fx: &mut MessageWriter<FxEvent>, _chain: &mut Vec<(Vec3, f32, f32, u8)>| {
        let Some(spec) = map.clutter.get(piece.index) else {
            return;
        };
        if state.clutter.get(piece.index).is_none_or(|hp| *hp == 0) || piece.fuse.is_some() {
            return;
        }
        piece.hp -= amount;
        let max = spec.kind.health();
        if piece.hp <= 0.0 && spec.kind.blast().is_some() {
            // Cars and barrels do not go at once: they pour smoke, catch fire, then blow.
            piece.fuse = Some((COOK_OFF + (piece.index % 5) as f32 * 0.15, by));
            state.clutter[piece.index] = BURNING;
            fx.write(FxEvent::Sound { sfx: Sfx::Debris, at: Some(spec.center()) });
            return;
        }
        // Above zero health never reads as "burning" or "wrecked".
        let left = if piece.hp <= 0.0 { 0 } else { (((piece.hp / max).clamp(0.0, 1.0) * 255.0).ceil() as u8).max(BURNING + 1) };
        state.clutter[piece.index] = left;
        if left == 0 {
            fx.write(FxEvent::Sound { sfx: Sfx::Debris, at: Some(spec.center()) });
        }
    };

    // Burning wrecks counting down: when the fire reaches the tank, it goes.
    for (mut piece, ..) in &mut clutter {
        let Some((left, by)) = piece.fuse else {
            continue;
        };
        let left = left - crate::sim_dt(&time);
        if left > 0.0 {
            piece.fuse = Some((left, by));
            continue;
        }
        piece.fuse = None;
        if let Some(spec) = map.clutter.get(piece.index) {
            state.clutter[piece.index] = 0;
            fx.write(FxEvent::Sound { sfx: Sfx::Debris, at: Some(spec.center()) });
            if let Some((damage, radius)) = spec.kind.blast() {
                chain.push((spec.center(), damage, radius, by));
            }
        }
    }

    // Bullets: shatter glass along the way, and damage the door or clutter they stop on.
    for trace in traces.read() {
        for index in openings.panes.along(trace.origin.xz(), trace.dir.xz(), trace.reach + 0.05).map(|i| i as usize) {
            let spec = &map.windows[index];
            if state.panes.get(index) != Some(&0) {
                continue;
            }
            let center = spec.center + Vec3::Y * spec.height * 0.5;
            let (at, half) = spec.hit_box(&map.clutter);
            if Aabb::new(at, half).turned(spec.yaw).ray(trace.origin, trace.dir, trace.reach + 0.05).is_some() {
                state.panes[index] = 1;
                fx.write(FxEvent::Sound { sfx: Sfx::Shatter, at: Some(center) });
            }
        }
        let end = trace.origin + trace.dir * trace.reach;
        let near_end = |b: Aabb| {
            b.ray(trace.origin, trace.dir, trace.reach + 0.1).is_some_and(|(d, _)| d >= trace.reach - 0.15) || b.touches(end.x, end.z, 0.1) && end.y > b.bottom() - 0.1 && end.y < b.top() + 0.1
        };
        let met = solids.along(trace.origin, trace.dir, trace.reach);
        for entity in &met {
            let Ok((mut door, transform, solid)) = doors.get_mut(*entity) else { continue };
            if state.doors.get(door.index) == Some(&door::BROKEN) || !near_end(solid.aabb(transform)) {
                continue;
            }
            door.hp -= trace.damage;
            if door.hp <= 0.0 {
                state.doors[door.index] = door::BROKEN;
                fx.write(FxEvent::Sound { sfx: Sfx::DoorBreak, at: Some(solid.center(transform)) });
            }
        }
        for entity in &met {
            let Ok((mut piece, transform, solid)) = clutter.get_mut(*entity) else { continue };
            if near_end(solid.aabb(transform)) {
                hurt_clutter(&mut piece, trace.damage, trace.by, &mut state, &mut fx, &mut chain);
            }
        }
    }

    // Bodies: vaulting through a window takes the glass with you.
    for (transform, health, _) in &players {
        if !health.alive() {
            continue;
        }
        let body = transform.translation + Vec3::Y * 0.5;
        for index in openings.panes.near(body.xz(), 0.5).map(|i| i as usize) {
            let spec = &map.windows[index];
            if state.panes.get(index) != Some(&0) || spec.vehicle.is_some() {
                continue;
            }
            let center = spec.center + Vec3::Y * spec.height * 0.5;
            let (along, across) = spec.ways();
            let off = body - center;
            if off.dot(along).abs() < spec.width * 0.5 && off.y.abs() < spec.height * 0.5 + 0.4 && off.dot(across).abs() < 0.35 {
                state.panes[index] = 1;
                fx.write(FxEvent::Sound { sfx: Sfx::Shatter, at: Some(center) });
            }
        }
    }

    // Blasts: everything in reach takes a beating; glass goes for metres around.
    for (at, radius) in blasts {
        for index in openings.panes.near(at.xz(), radius * 1.4).map(|i| i as usize) {
            let spec = &map.windows[index];
            if state.panes.get(index) == Some(&0) && (spec.center + Vec3::Y).distance(at) < radius * 1.4 {
                state.panes[index] = 1;
            }
        }
        // (Its middle may be further off than its nearest side.)
        const LONGEST: f32 = 6.0;
        let met = solids.near(at, radius + LONGEST);
        for entity in &met {
            let Ok((mut door, transform, solid)) = doors.get_mut(*entity) else { continue };
            let distance = solid.center(transform).distance(at);
            if distance < radius && state.doors.get(door.index) != Some(&door::BROKEN) {
                door.hp -= 160.0 * (1.0 - distance / radius);
                if door.hp <= 0.0 {
                    state.doors[door.index] = door::BROKEN;
                    fx.write(FxEvent::Sound { sfx: Sfx::DoorBreak, at: Some(solid.center(transform)) });
                }
            }
        }
        for entity in &met {
            let Ok((mut piece, transform, solid)) = clutter.get_mut(*entity) else { continue };
            let distance = solid.center(transform).distance(at);
            if distance < radius + solid.half.max_element() {
                hurt_clutter(&mut piece, 150.0 * (1.0 - (distance / (radius + 1.0)).min(1.0)), 255, &mut state, &mut fx, &mut chain);
            }
        }
    }

    // A car shot to pieces or burning loses whatever glass it had left.
    for (index, spec) in map.windows.iter().enumerate() {
        if let Some(car) = spec.vehicle
            && state.panes.get(index) == Some(&0)
            && state.clutter.get(car as usize).is_some_and(|hp| *hp <= BURNING)
        {
            state.panes[index] = 1;
        }
    }

    // Barrels and cars that just went up: a real explosion, which may set off the next one.
    for (at, damage, radius, by) in chain {
        fx.write(FxEvent::Explosion { at, radius });
        splash(&grid, &mut hits, at, radius, damage, (by != 255).then_some(by), None);
        if by != 255 {
            blast_players(&statics, &content, &mut state, &mut fx, &mut players, at, radius, damage, 255, by, None, false);
        } else {
            // Nobody to credit: it just hurts whoever is close.
            for (transform, mut health, mut player) in &mut players {
                let distance = (transform.translation + Vec3::Y).distance(at);
                if distance < radius && !crate::combat::sheltered(&statics, at, transform.translation) {
                    let amount = damage * (1.0 - 0.7 * distance / radius) * crate::combat::blast_scale(&content, &player);
                    player.last_hit = crate::player::part::BLAST;
                    crate::player::damage_player(&mut health, &mut player, amount, None, &mut state, &mut fx);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doors_swing_about_their_hinge() {
        let spec = DoorSpec { center: Vec3::new(10.0, 0.0, 5.0), along_x: true, width: 1.7, height: 2.35, yaw: 0.0 };
        let (closed, closed_half) = door_pose(&spec, false);
        let (open, open_half) = door_pose(&spec, true);
        assert_eq!(closed, spec.center);
        assert!(closed_half.x > closed_half.z && open_half.z > open_half.x);
        // The open panel sits beside the opening, at its hinge end.
        assert!(open.x < spec.center.x - 0.5 && (open.z - spec.center.z).abs() > 0.5);
        // The other way round: the same hinge, the other side of the wall.
        let (back, back_half) = door_leaf(&spec, door::OPEN_BACK);
        assert_eq!(back_half, open_half);
        assert!((back.x - open.x).abs() < 1e-5 && (back.z - spec.center.z) * (open.z - spec.center.z) < 0.0);
        assert_eq!(door_leaf(&spec, door::OPEN).0, open);
        assert!(door::is_open(door::OPEN) && door::is_open(door::OPEN_BACK) && !door::is_open(door::CLOSED));
    }

    #[test]
    fn doors_swing_away_from_the_opener_and_never_into_someone() {
        let spec = DoorSpec { center: Vec3::new(0.0, 0.0, 0.0), along_x: true, width: 1.7, height: 2.35, yaw: 0.0 };
        // Opened from the -z side with nobody about: it swings away, to +z.
        let opener = Vec3::new(0.0, 0.0, -0.8);
        assert_eq!(swing_for(&spec, opener, &[opener]), door::OPEN);
        // Somebody standing right where the leaf would land on the +z side: it swings back instead.
        let (leaf, _) = door_leaf(&spec, door::OPEN);
        let inside = Vec3::new(leaf.x + 0.1, 0.0, leaf.z);
        assert_eq!(swing_for(&spec, opener, &[opener, inside]), door::OPEN_BACK);
        let (back, back_half) = door_leaf(&spec, door::OPEN_BACK);
        assert!(!body_overlaps(opener, 1.8, crate::player::BODY_RADIUS, back, back_half));
        assert!(!body_overlaps(inside, 1.8, crate::player::BODY_RADIUS, back, back_half));
    }
}
