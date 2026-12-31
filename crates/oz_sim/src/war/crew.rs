//! Bots in a battle: at the wheel, on the guns, putting up works, and going after armour.
//!
//! Runs after [`crate::bots::drive_bots`] and takes over the bots it has business with: whoever
//! sits in a vehicle, whoever is walking to one, and whoever has a launcher and a tank to use
//! it on. Everybody else is left to fight on foot.

use super::{
    WarOrder, WorkKind, site,
    vehicle::{EMPTY, Gun, Kind, Vehicle, VehicleBody, ahead, chase, loft, viewpoint},
};
use crate::{
    bots::Bot,
    combat::clear_shot,
    player::{Arsenal, Health, Player, PlayerInput, buttons},
    session::{Content, Map, Statics},
    sim_dt,
    state::{CommandEvent, MatchState, Phase, PlayerCommand, SimRng},
};
use bevy::{platform::collections::HashMap, prelude::*};
use oz_core::{arsenal::GunClass, collide::StaticWorld, worldgen::World as GameMap};
use std::{cmp::Reverse, collections::BinaryHeap, f32::consts::{PI, TAU}};

const CELL: f32 = 4.0;
const AROUND: [(i32, i32); 8] = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];

/// Where something as wide as a tank can go: a coarse grid, and which neighbours each cell can
/// be driven to from.
#[derive(Default)]
pub struct Roads {
    side: usize,
    half: f32,
    links: Vec<u8>,
    /// Cheaper to drive on.
    paved: Vec<bool>,
    /// Whether it belongs to the biggest stretch that hangs together.
    main: Vec<bool>,
    /// Every square on a bridge, and the spot on its middle line.
    decks: HashMap<usize, Vec2>,
    /// How high each square lies.
    high: Vec<f32>,
}

/// How far beyond a bridge's ends its road runs straight on (metres).
const BRIDGE_ENDS: f32 = 5.0;
/// How far from a bridge's middle line a square still counts as on its road: enough that the
/// squares join up whichever way it runs.
const BRIDGE_LANE: f32 = CELL * 0.75;

/// A grade no driver minds, and what a metre up or down beyond it costs, next to one along a road.
const GENTLE: f32 = 0.22;
const CLIMB: f32 = 30.0;

/// What a vehicle at `p` would stand on: the land, or a bridge over it.
fn deck(map: &GameMap, statics: &StaticWorld, p: Vec2) -> f32 {
    if let Some((_, _, deck)) = bridged(map, p) {
        return deck;
    }
    let land = map.height(p.x, p.y);
    let deck = statics.support(p.x, p.y, land.max(map.water) + 3.2);
    if deck > land && deck > map.water - 0.4 && deck - land.max(map.water) < 3.2 && deck < 4.0 { deck } else { land }
}

/// The great map's bridge at `p`: the spot on its middle line, how far that is, and its height.
fn bridged(map: &GameMap, p: Vec2) -> Option<(Vec2, f32, f32)> {
    map.war.iter().flat_map(|w| &w.bridges).find_map(|b| b.along(p, BRIDGE_ENDS).map(|(on, aside)| (on, aside, b.deck)))
}

fn clear_of(map: &GameMap, statics: &StaticWorld, p: Vec2, wide: f32) -> bool {
    // (Nothing stands on a bridge but its parapets, and nobody drives anywhere but down its
    // middle: see `Roads::route`.)
    if let Some((_, aside, _)) = bridged(map, p) {
        return aside < BRIDGE_LANE;
    }
    let y = deck(map, statics, p);
    y > map.water - 0.6 && map.molten(p).is_none_or(|top| y > top) && !statics.blocked(p.x, p.y, y + 0.25, 1.9, wide)
}

impl Roads {
    pub fn survey(map: &GameMap, statics: &StaticWorld) -> Self {
        const WIDE: f32 = 1.9;
        let half = map.recipe.half_extent - 14.0;
        let side = (2.0 * half / CELL) as usize;
        let at = |i: usize| Vec2::new(-half + ((i % side) as f32 + 0.5) * CELL, -half + ((i / side) as f32 + 0.5) * CELL);
        let ground = |p: Vec2| deck(map, statics, p);
        let free = |p: Vec2| clear_of(map, statics, p, WIDE);
        let open: Vec<bool> = oz_core::spread::spread(side * side, |i| free(at(i)));
        let links = oz_core::spread::spread(side * side, |i| {
                let mut bits = 0;
                for (k, (dx, dz)) in AROUND.iter().enumerate() {
                    let (x, z) = ((i % side) as i32 + dx, (i / side) as i32 + dz);
                    if !open[i] || x < 0 || z < 0 || x >= side as i32 || z >= side as i32 {
                        continue;
                    }
                    let j = z as usize * side + x as usize;
                    let (a, b) = (at(i), at(j));
                    let steps = 4;
                    let way = (0..steps).all(|s| {
                        let (p, q) = (a.lerp(b, s as f32 / steps as f32), a.lerp(b, (s + 1) as f32 / steps as f32));
                        (ground(q) - ground(p)).abs() < p.distance(q) * 0.62 && free(q)
                    });
                    if open[j] && way {
                        bits |= 1 << k;
                    }
                }
                bits
            });
        let mut paved = vec![false; side * side];
        for (_, t) in &map.paving {
            let c = (t[0] + t[1] + t[2]) / 3.0;
            let (x, z) = (((c.x + half) / CELL) as i32, ((c.z + half) / CELL) as i32);
            if x >= 0 && z >= 0 && x < side as i32 && z < side as i32 {
                paved[z as usize * side + x as usize] = true;
            }
        }
        let mut decks = HashMap::default();
        for bridge in map.war.iter().flat_map(|w| &w.bridges) {
            let (lo, hi) = (bridge.a.min(bridge.b) - bridge.width - BRIDGE_ENDS, bridge.a.max(bridge.b) + bridge.width + BRIDGE_ENDS);
            let square = |v: f32| ((v + half) / CELL).max(0.0) as usize;
            for i in (square(lo.y)..=square(hi.y).min(side - 1)).flat_map(|z| (square(lo.x)..=square(hi.x).min(side - 1)).map(move |x| z * side + x)) {
                if let Some((on, _)) = bridge.along(at(i), BRIDGE_ENDS) {
                    decks.insert(i, on);
                    paved[i] = true;
                }
            }
        }
        let main = mainland(side, &links);
        let high = oz_core::spread::spread(side * side, |i| ground(at(i)));
        Self { side, half, links, paved, main, decks, high }
    }

    fn center(&self, i: usize) -> Vec2 {
        Vec2::new(-self.half + ((i % self.side) as f32 + 0.5) * CELL, -self.half + ((i / self.side) as f32 + 0.5) * CELL)
    }

    fn nearest(&self, p: Vec2) -> Option<usize> {
        let (cx, cz) = (((p.x + self.half) / CELL) as i32, ((p.y + self.half) / CELL) as i32);
        const NEAR: i32 = 8;
        (-NEAR..=NEAR)
            .flat_map(|dz| (-NEAR..=NEAR).map(move |dx| (cx + dx, cz + dz)))
            .filter(|&(x, z)| x >= 0 && z >= 0 && x < self.side as i32 && z < self.side as i32)
            .map(|(x, z)| z as usize * self.side + x as usize)
            .filter(|i| self.links[*i] != 0)
            // (Not a walled yard nothing gets out of, if there is open country beside it.)
            .min_by(|a, b| self.main[*b].cmp(&self.main[*a]).then(self.center(*a).distance_squared(p).total_cmp(&self.center(*b).distance_squared(p))))
    }

    /// The way from `from` to near `to`, going round `closed` (middle, radius).
    pub fn route(&self, from: Vec2, to: Vec2, closed: &[(Vec2, f32)]) -> Option<Vec<Vec2>> {
        let (start, goal) = (self.nearest(from)?, self.nearest(to)?);
        let end = self.center(goal);
        let mut cost = vec![f32::MAX; self.links.len()];
        let mut came = vec![u32::MAX; self.links.len()];
        let mut open = BinaryHeap::new();
        cost[start] = 0.0;
        open.push(Reverse((0u32, start as u32)));
        while let Some(Reverse((_, i))) = open.pop() {
            let i = i as usize;
            if i == goal {
                break;
            }
            let here = self.center(i);
            for (k, (dx, dz)) in AROUND.iter().enumerate() {
                if self.links[i] & (1 << k) == 0 {
                    continue;
                }
                let j = (i as i32 + dz * self.side as i32 + dx) as usize;
                let there = self.center(j);
                if closed.iter().any(|(at, r)| there.distance_squared(*at) < r * r) {
                    continue;
                }
                // (Round a hill rather than straight up it, unless a road goes there.)
                let long = here.distance(there);
                let climb = ((self.high[j] - self.high[i]).abs() - long * GENTLE).max(0.0) * CLIMB;
                let total = cost[i] + here.distance(there) * if self.paved[j] { 1.0 } else { 1.6 } + climb;
                if total < cost[j] {
                    cost[j] = total;
                    came[j] = i as u32;
                    open.push(Reverse((((total + there.distance(end)) * 8.0) as u32, j as u32)));
                }
            }
        }
        if cost[goal] == f32::MAX {
            return None;
        }
        let mut path = vec![end];
        let mut i = goal;
        while i != start {
            i = came[i] as usize;
            path.push(self.decks.get(&i).copied().unwrap_or_else(|| self.center(i)));
        }
        path.reverse();
        Some(path)
    }
}

/// Which squares belong to the biggest stretch that hangs together.
fn mainland(side: usize, links: &[u8]) -> Vec<bool> {
    let mut group = vec![0u32; links.len()];
    let mut sizes = vec![0usize];
    let mut todo = Vec::new();
    for first in 0..links.len() {
        if group[first] != 0 || links[first] == 0 {
            continue;
        }
        let name = sizes.len() as u32;
        sizes.push(0);
        group[first] = name;
        todo.push(first);
        while let Some(i) = todo.pop() {
            sizes[name as usize] += 1;
            for (_, (dx, dz)) in AROUND.iter().enumerate().filter(|(k, _)| links[i] & (1 << k) != 0) {
                let j = (i as i32 + dz * side as i32 + dx) as usize;
                if group[j] == 0 {
                    group[j] = name;
                    todo.push(j);
                }
            }
        }
    }
    let biggest = (1..sizes.len()).max_by_key(|n| sizes[*n]).unwrap_or(0) as u32;
    group.into_iter().map(|g| g != 0 && g == biggest).collect()
}

/// How one vehicle's bot driver is getting on.
#[derive(Default)]
pub(super) struct Pilot {
    pub goal: Option<usize>,
    path: Vec<Vec2>,
    next: usize,
    pub think: f32,
    stuck: f32,
    reverse: f32,
    fails: u8,
    /// Seconds waited for company.
    pub waited: f32,
    /// Seconds a tank has stood shooting from one spot; below zero, it is moving up.
    stood: f32,
    /// Which way it faced last frame: turning on the spot against a wall is being stuck too.
    facing: f32,
    /// Flying: where to set down or turn round, and whether a jet is on its way out.
    pub spot: Option<Vec3>,
    pub away: bool,
}

/// What a bot in a battle is up to besides fighting on foot.
#[derive(Default, Clone)]
struct Errand {
    /// Walking to this vehicle.
    ride: Option<u16>,
    /// The way there, if it is some way off.
    way: Vec<Vec2>,
    since: f32,
    /// When it may next think of building, or of a gun nest.
    build_at: f32,
    /// Settling its aim: last target, and for how long.
    on: Option<Entity>,
    steady: f32,
    alone: f32,
}

#[derive(Default)]
pub struct Crews {
    roads: Option<(u64, Roads)>,
    pilots: HashMap<u16, Pilot>,
    errands: HashMap<u8, Errand>,
}

pub(super) fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

pub(super) fn yaw_pitch(dir: Vec3) -> (f32, f32) {
    ((-dir.x).atan2(-dir.z), dir.y.clamp(-1.0, 1.0).asin())
}

struct Foe {
    at: Vec3,
    velocity: Vec3,
    team: u8,
    /// A vehicle's size, or `None` for somebody on foot.
    armour: Option<f32>,
    /// Bullets do nothing to it.
    hard: bool,
    air: bool,
    entity: Entity,
}

/// How far it has to be to where a bot is going for a ride to be worth it, in metres.
const RIDE_FROM: f32 = 85.0;

#[allow(clippy::too_many_arguments)]
pub fn crew_bots(
    time: Res<Time>,
    (map, statics, content, rules): (Res<Map>, Res<Statics>, Res<Content>, Res<crate::state::Rules>),
    state: Res<MatchState>,
    mut rng: ResMut<SimRng>,
    bodies: Query<(Entity, &VehicleBody, &Transform), Without<Player>>,
    mut players: Query<(Entity, &Player, &Health, &Transform, &mut PlayerInput, &Arsenal, Option<&mut Bot>, &crate::player::Mover)>,
    solids: crate::around::Solids<(crate::combat::Barriers, Without<Player>)>,
    smokes: Query<(&Transform, &crate::combat::SmokeCloud), Without<Player>>,
    mut orders: MessageWriter<CommandEvent>,
    mut crews: Local<Crews>,
    mut loader: ResMut<crate::loader::WorldLoader>,
) {
    let dt = sim_dt(&time);
    let now = time.elapsed_secs();
    let key = std::sync::Arc::as_ptr(&map.0) as u64;
    if crews.roads.as_ref().is_none_or(|(k, _)| *k != key) {
        *crews = Crews { roads: Some((key, loader.take_roads(&map.0).unwrap_or_else(|| Roads::survey(&map, &statics)))), ..default() };
    }
    if state.phase != Phase::Live {
        crews.pilots.clear();
        crews.errands.clear();
        return;
    }
    let Crews { roads, pilots, errands } = &mut *crews;
    let Some((_, roads)) = roads else { return };
    let war = &state.war;
    let sheltered = |id: u8| war.seat(id).is_some_and(|(v, s)| v.spec().seats[s].shut);
    let mut foes: Vec<Foe> = players
        .iter()
        .filter(|(_, p, h, ..)| h.alive() && !state.is_downed(p.id) && !sheltered(p.id))
        .map(|(entity, p, _, t, input, _, _, mover)| Foe { at: t.translation + Vec3::Y * (input.eye() - 0.45), velocity: ahead(input.yaw) * mover.speed * input.movement.y.signum(), team: p.team, armour: None, hard: false, air: false, entity })
        .collect();
    foes.extend(bodies.iter().filter_map(|(entity, b, t)| {
        let v = war.vehicle(b.id).filter(|v| v.hp > 0.0 && v.crewed())?;
        Some(Foe { at: t.translation + Vec3::Y * v.spec().half.y * 1.1, velocity: if v.aloft { v.vel } else { v.forward() * v.speed }, team: v.team, armour: Some(v.spec().half.z), hard: v.spec().armour < 0.05, air: v.aloft, entity })
    }));
    let sees = |from: Vec3, foe: &Foe| {
        // (Up to the side of a vehicle, not its middle.)
        let to = foe.at - from;
        let short = foe.armour.map_or(0.0, |r| r + 0.4).min(to.length() * 0.5);
        clear_shot(&map, &statics, &solids, from, foe.at - to.normalize_or_zero() * short) && !crate::combat::smoke_between(&smokes, from, foe.at)
    };
    let bots: Vec<u8> = players.iter().filter(|(.., bot, _)| bot.is_some()).map(|(_, p, ..)| p.id).collect();
    let people: Vec<(u8, Vec3)> = players.iter().filter(|(_, p, .., bot, _)| bot.is_none() && war.seat(p.id).is_none()).map(|(_, p, _, t, ..)| (p.team, t.translation)).collect();
    let mut walking: Vec<u16> = errands.values().filter_map(|e| e.ride).collect();
    let mut order = |player: u8, order: WarOrder| {
        orders.write(CommandEvent { player, command: PlayerCommand::War(order) });
    };

    for (_, me, health, transform, mut input, arsenal, bot, _) in &mut players {
        let Some(mut bot) = bot else { continue };
        if !health.alive() || state.is_downed(me.id) {
            errands.remove(&me.id);
            continue;
        }
        let team = me.team;
        let errand = errands.entry(me.id).or_insert_with(|| Errand { build_at: now + rng.0.range(4.0, 14.0), ..default() });

        // ---- In a vehicle.
        if let Some((v, seat)) = war.seat(me.id) {
            errand.ride = None;
            bot.path.clear();
            let spec = v.spec();
            let gun = spec.seats[seat].gun;
            // Riders with their own guns fight on as they would on foot, sitting down.
            if gun != Gun::Own {
                input.buttons = 0;
            }
            input.movement = Vec2::ZERO;
            input.stance = 0;
            let Some((_, body, place)) = bodies.iter().find(|(_, b, _)| b.id == v.id) else { continue };
            // The gun.
            let mut engaged = false;
            let mut on = None;
            if !matches!(gun, Gun::None | Gun::Own) {
                let from = viewpoint(&map, &statics, body, place, seat, input.yaw, input.pitch);
                let muzzle = body.muzzle(place, seat, body.turret, body.pitch);
                let cannon = matches!(gun, Gun::Cannon(..));
                let reach = match gun {
                    Gun::Cannon(..) | Gun::Rockets => 150.0,
                    Gun::Strafe => 230.0,
                    Gun::Minigun => 115.0,
                    _ => 95.0,
                };
                let heavy = cannon || gun == Gun::Rockets;
                let mut near: Vec<(f32, &Foe)> = foes
                    .iter()
                    .filter(|f| f.team != me.team && f.at.distance(muzzle) < reach * if f.air { 1.35 } else { 1.0 } && !(cannon && f.air))
                    .map(|f| {
                        // Shells for armour first; bullets not for a tank at all.
                        let worth = match (heavy, f.armour) {
                            (true, Some(_)) => 0.4,
                            (true, None) => 1.0,
                            (false, Some(_)) if f.hard && matches!(gun, Gun::MachineGun | Gun::Minigun) => 9.0,
                            (false, Some(_)) => 0.8,
                            (false, None) => 1.0,
                        };
                        // Guns that point where the nose does: what is ahead, and not right below.
                        let bother = if gun.fixed() {
                            let (yaw, pitch) = yaw_pitch((f.at - muzzle).normalize_or_zero());
                            let steep = if v.kind == Kind::Jet { 0.4 } else { 0.55 };
                            (1.0 + wrap(yaw - body.yaw).abs() * 0.9) * if pitch < -steep { 20.0 } else { 1.0 }
                        } else {
                            1.0
                        };
                        (f.at.distance(muzzle) * worth * bother * if errand.on == Some(f.entity) { 0.6 } else { 1.0 }, f)
                    })
                    .filter(|(d, _)| *d < reach * 2.0)
                    .collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, foe)) = near.iter().take(4).find(|(_, f)| sees(muzzle, f)) {
                    engaged = true;
                    if errand.on != Some(foe.entity) {
                        errand.on = Some(foe.entity);
                        errand.steady = 0.0;
                    }
                    errand.steady += dt;
                    let far = foe.at.distance(muzzle);
                    let flight = match gun {
                        Gun::Cannon(..) => far / 95.0,
                        Gun::Rockets => far / 105.0,
                        Gun::Autocannon => far / 150.0,
                        Gun::Strafe => far / 260.0,
                        _ => 0.0,
                    };
                    let wobble = (0.05 / (1.0 + errand.steady * 1.4)) * far.min(60.0) * 0.35;
                    let sway = Vec3::new((now * 1.9 + me.id as f32).sin(), (now * 1.3 + me.id as f32 * 2.0).sin() * 0.5, (now * 1.6 + me.id as f32 * 3.0).cos()) * wobble;
                    // At their feet with a shell: the blast does the rest.
                    let low = if cannon && foe.armour.is_none() { Vec3::Y * 1.0 } else { Vec3::ZERO };
                    let aim = foe.at + foe.velocity * flight + sway - low;
                    let (yaw, pitch) = yaw_pitch((aim - if chase(v.kind, seat) { from } else { muzzle }).normalize_or_zero());
                    let step = 2.6 * dt;
                    input.yaw = (input.yaw + wrap(yaw - input.yaw).clamp(-step, step)).rem_euclid(TAU);
                    input.pitch += (pitch - input.pitch).clamp(-step, step);
                    let (yaw, pitch) = match gun {
                        Gun::Cannon(..) | Gun::Autocannon => (body.turret, body.pitch),
                        g if g.fixed() => super::air::fixed_aim(v.kind, body.yaw, body.nose, input.pitch),
                        _ => (input.yaw, input.pitch),
                    };
                    let along = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z;
                    let off = along.angle_between((aim + Vec3::Y * (loft(far).sin() * 0.0) - muzzle).normalize_or_zero());
                    on = Some(aim);
                    if off < if cannon { 0.05 } else if gun.fixed() { 0.16 } else { 0.10 } && errand.steady > if cannon { 0.8 } else { 0.35 } {
                        input.buttons |= buttons::FIRE;
                    }
                } else if gun.fixed() {
                    errand.on = None;
                } else {
                    errand.on = None;
                    // Along the road, or back and forth from behind a nest.
                    let yaw = if v.kind.mobile() { v.yaw + v.kind.arc(seat).map_or(0.0, |(middle, _)| middle) } else { v.yaw + (now * 0.5 + me.id as f32).sin() * 0.7 };
                    let step = 1.2 * dt;
                    input.yaw = (input.yaw + wrap(yaw - input.yaw).clamp(-step, step)).rem_euclid(TAU);
                    input.pitch += (0.0 - input.pitch).clamp(-step, step);
                }
            }
            errand.alone = if engaged { 0.0 } else { errand.alone + dt };
            // Get out: of a gun with nothing to shoot, a wreck in the making, or at the objective.
            if !v.kind.mobile() {
                if errand.alone > 24.0 {
                    errand.alone = 0.0;
                    errand.build_at = now + 20.0;
                    order(me.id, WarOrder::Leave);
                }
                continue;
            }
            if v.hp < spec.hp * 0.12 {
                order(me.id, WarOrder::Leave);
                continue;
            }
            let driver_bot = bots.contains(&v.seats[0]);
            // A gunner left on their own takes the wheel.
            if v.seats[0] == EMPTY {
                if seat != 0 {
                    order(me.id, WarOrder::Shift);
                }
                continue;
            }
            let pilot = pilots.entry(v.id).or_default();
            let goal = pilot.goal.and_then(|g| state.obj.points.get(g));
            if seat != 0 {
                // (With a person driving: anywhere there is something to take, once it stops.)
                let near = |g: &crate::objective::Point, more: f32| g.at.xz().distance(v.pos.xz()) < g.radius + more;
                let there = !v.aloft && if driver_bot { goal.is_some_and(|g| near(g, if v.kind.flies() { 50.0 } else { 14.0 })) } else { v.speed.abs() < 0.6 && state.obj.points.iter().any(|g| g.owner != team && near(g, 25.0)) };
                let gunning = !matches!(gun, Gun::None | Gun::Own);
                if there && !gunning && v.speed.abs() < 5.0 || v.speed.abs() < 0.6 && !v.aloft && errand.alone > 40.0 && !gunning {
                    errand.alone = 0.0;
                    order(me.id, WarOrder::Leave);
                }
                continue;
            }
            if v.kind.flies() {
                // Nobody wants a lift: back to the war on foot.
                if v.kind == Kind::Transport && !v.aloft && pilot.waited > 12.0 && !v.seats.iter().zip(spec.seats).any(|(s, seat)| *s != EMPTY && seat.gun == Gun::Own) {
                    pilots.remove(&v.id);
                    errand.since = now + 60.0;
                    order(me.id, WarOrder::Leave);
                    continue;
                }
                super::pilots::fly((&map, &statics), v, team, &mut input, pilot, &state, &mut rng, on, now, dt);
                // Something is after it: flares, as soon as they have understood.
                if v.aloft && v.flares == 0.0 && state.war.hunted.contains(&crate::homing::Prey::Vehicle(v.id)) && rng.0.chance(dt * 1.1) {
                    input.buttons |= buttons::MELEE;
                }
                continue;
            }
            if v.kind != Kind::Tank {
                errand.on = None;
            }
            drive((&map, &statics), v, me, &mut input, pilot, roads, &state, &mut rng, engaged, now, dt);
            let arrived = goal.is_some_and(|g| g.at.xz().distance(v.pos.xz()) < g.radius + 6.0);
            if v.kind == Kind::Jeep && arrived && v.speed.abs() < 3.0 || pilot.fails > 4 {
                pilots.remove(&v.id);
                errand.build_at = errand.build_at.max(now + 3.0);
                order(me.id, WarOrder::Leave);
            }
            continue;
        }

        // ---- On foot.
        let feet = transform.translation;
        let eye = feet + Vec3::Y * input.eye();
        // A launcher, and something worth a rocket.
        let launcher = content.weapons.iter().enumerate().position(|(i, w)| w.class == GunClass::Launcher && arsenal.owns(i) && arsenal.weapons[i].ammo as u32 + arsenal.weapons[i].reserve as u32 > 0);
        let seeker = launcher.is_some_and(|i| crate::homing::seeks(&content.weapons[i]));
        // (Not at anybody already within arm's reach of a rifle, when it has to stand there.)
        let calm = !seeker || !bot.under_fire(now, 2.0);
        if let Some(i) = launcher
            && calm
            && let Some(foe) = foes.iter().filter(|f| f.team != me.team && if seeker { f.air && f.at.distance(eye) < 260.0 } else { !f.air && f.armour.is_some_and(|r| r > 1.5) && f.at.distance(eye) < 85.0 }).min_by(|a, b| a.at.distance(eye).total_cmp(&b.at.distance(eye)))
            && sees(eye, foe)
        {
            input.weapon = i as u8;
            let far = foe.at.distance(eye);
            let aim = if seeker { foe.at } else { foe.at + foe.velocity * far / 60.0 };
            let (yaw, pitch) = yaw_pitch((aim - eye).normalize_or_zero());
            let step = 3.0 * dt;
            input.yaw = (input.yaw + wrap(yaw - input.yaw).clamp(-step, step)).rem_euclid(TAU);
            input.pitch += (pitch - input.pitch).clamp(-step, step);
            errand.steady += dt;
            let on = wrap(yaw - input.yaw).abs() < 0.03 && (pitch - input.pitch).abs() < 0.03;
            input.buttons = if on && errand.steady > 0.9 { buttons::FIRE } else { buttons::AIM };
            if seeker {
                // Held on it until it locks, then a moment more: nobody is that quick.
                let locked = state.war.locks.iter().any(|l| l.by == me.id && l.ready());
                input.buttons = buttons::AIM | if locked && errand.steady > 2.2 { buttons::FIRE } else { 0 };
                if locked && errand.steady > 2.4 {
                    errand.steady = 0.0;
                }
                input.movement *= 0.4;
                continue;
            }
            if on && errand.steady > 1.2 {
                errand.steady = 0.0;
            }
            input.movement *= 0.4;
            continue;
        }
        let busy = bot.target.is_some() || now < bot.engaged_until || bot.under_fire(now, 4.0) || input.interact;
        if busy {
            errand.ride = None;
            continue;
        }
        // A seat to somewhere far off.
        // (Where the way is long, a ride is worth a longer walk.)
        let walk = if map.recipe.layout.is_great() { 90.0 } else { 34.0 };
        // (On a small map a short way is worth it too.)
        let worth = RIDE_FROM.min(map.arena * 0.45);
        let farthest = state.obj.points.iter().filter(|p| p.owner != team).map(|p| p.at.xz().distance(feet.xz())).fold(f32::MAX, f32::min);
        if errand.ride.is_none() && now > errand.since {
            errand.since = now + rng.0.range(0.6, 1.4);
            let expected = |v: &Vehicle| v.seats.iter().filter(|s| **s != EMPTY).count();
            let ride = war
                .vehicles
                .iter()
                .filter(|v| v.hp > v.spec().hp * 0.3 && (v.team == team || !v.crewed()) && expected(v) < v.spec().seats.len())
                .filter(|v| {
                    let far = v.pos.distance(feet);
                    if v.kind.flies() {
                        // People first: whoever is about may want to fly it themselves.
                        let kept = !v.crewed() && people.iter().any(|(p, at)| *p == team && at.distance(v.pos) < 100.0);
                        let going = walking.iter().filter(|w| **w == v.id).count();
                        !v.aloft && far < 120.0 && !kept && farthest < f32::MAX && going + expected(v) < v.spec().seats.len()
                    } else if v.kind.mobile() {
                        farthest > worth && farthest < f32::MAX && v.speed.abs() < 1.5 && far < walk
                    } else {
                        v.team == team && !v.crewed() && far < 14.0 && now > errand.build_at
                    }
                })
                // (The ones with teeth are worth a longer walk.)
                .map(|v| (v, v.pos.distance(feet) - match v.kind { Kind::Gunship => 45.0, Kind::Jet => 40.0, _ => 0.0 }))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(v, _)| v);
            errand.ride = ride.map(|v| v.id);
            errand.way.clear();
            if let Some(v) = ride {
                walking.push(v.id);
                if v.pos.distance(feet) > 20.0 {
                    errand.way = roads.route(feet.xz(), v.pos.xz(), &[]).unwrap_or_default();
                }
                errand.steady = now;
            }
        }
        if let Some(v) = errand.ride.and_then(|id| war.vehicle(id)) {
            let full = v.free_seat(0).is_none() || v.crewed() && v.team != team || v.hp <= 0.0;
            if full || v.aloft || v.pos.distance(feet) > if v.kind.flies() { 140.0 } else { walk + 11.0 } || v.speed.abs() > 3.0 || now - errand.steady > if v.kind.flies() || walk > 34.0 { 28.0 } else { 12.0 } {
                errand.ride = None;
                errand.since = now + 4.0;
            } else if v.reachable(feet) {
                order(me.id, WarOrder::Enter(v.id));
                errand.ride = None;
                errand.alone = 0.0;
                errand.since = now + 3.0;
            } else {
                while errand.way.first().is_some_and(|p| p.distance(feet.xz()) < 2.6) || !errand.way.is_empty() && v.pos.distance(feet) < 9.0 {
                    errand.way.remove(0);
                }
                let to = errand.way.first().map_or(v.pos, |p| Vec3::new(p.x, feet.y, p.y)) - feet;
                let (yaw, _) = yaw_pitch(to.normalize_or_zero());
                input.yaw = (input.yaw + wrap(yaw - input.yaw).clamp(-6.0 * dt, 6.0 * dt)).rem_euclid(TAU);
                let ahead = Quat::from_rotation_y(-input.yaw) * to.normalize_or_zero();
                input.movement = Vec2::new(ahead.x, -ahead.z);
                input.buttons = buttons::SPRINT;
                input.stance = 0;
            }
            continue;
        }
        // Something to dig in with.
        if rules.battle && now > errand.build_at {
            errand.build_at = now + rng.0.range(9.0, 22.0);
            if let Some((kind, at, yaw)) = plan_work(me.id, team, feet, &map, &statics, &state, &mut rng) {
                order(me.id, WarOrder::Build { kind, at, turn: (yaw / TAU * 256.0).rem_euclid(256.0) as u8 });
            }
        }
    }
    pilots.retain(|id, _| war.vehicle(*id).is_some_and(|v| v.hp > 0.0 && v.crewed()));
}

/// What a bot standing at `feet` would put up, if anything.
fn plan_work(id: u8, team: u8, feet: Vec3, map: &GameMap, statics: &StaticWorld, state: &MatchState, rng: &mut SimRng) -> Option<(WorkKind, Vec3, f32)> {
    let funds = state.war.funds(id);
    let theirs = crate::player::base_centre(map, 1 - team)?;
    let home = crate::player::base_centre(map, team)?;
    if home.distance(feet.xz()) < 60.0 {
        return None;
    }
    let garrisons: Vec<Vec3> = state.war.works.iter().filter(|w| w.team == team && w.kind == WorkKind::Garrison).map(|w| w.at).collect();
    let point = state.obj.points.iter().min_by(|a, b| a.at.distance(feet).total_cmp(&b.at.distance(feet)))?;
    let off = point.at.xz().distance(feet.xz());
    let kind = if funds >= WorkKind::Garrison.def().cost && garrisons.len() < 2 && garrisons.iter().all(|g| g.distance(feet) > 80.0) && (20.0..80.0).contains(&off) {
        WorkKind::Garrison
    } else if point.owner == team && off < point.radius + 8.0 {
        *rng.0.pick(&[WorkKind::Sandbags, WorkKind::Sandbags, WorkKind::Wall, WorkKind::Nest, WorkKind::Wire, WorkKind::Crate, WorkKind::FieldGun, WorkKind::TankTrap])?
    } else {
        return None;
    };
    let crowd = state.war.works.iter().filter(|w| w.at.distance(feet) < 18.0);
    let (count, same) = crowd.fold((0, 0), |(n, s), w| (n + 1, s + usize::from(w.kind == kind)));
    if funds < kind.def().cost || count >= 9 || same >= if matches!(kind, WorkKind::Sandbags | WorkKind::Wall) { 4 } else { 1 } {
        return None;
    }
    // Facing where they come from.
    let toward = (theirs - point.at.xz()).normalize_or_zero();
    for k in 0..8 {
        let turn = (k as f32 * 0.5).ceil() * if k % 2 == 0 { 0.45 } else { -0.45 };
        let dir = Vec2::from_angle(turn).rotate(toward);
        let p = feet.xz() + dir * (kind.def().foot.y + super::PLACE_AHEAD + 0.4);
        let yaw = (-dir.x).atan2(-dir.y);
        if let Ok(at) = site(kind, map, statics, &state.war, team, p, feet.y, yaw) {
            return Some((kind, at, yaw));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn drive((map, statics): (&GameMap, &StaticWorld), v: &Vehicle, me: &Player, input: &mut PlayerInput, pilot: &mut Pilot, roads: &Roads, state: &MatchState, rng: &mut SimRng, engaged: bool, now: f32, dt: f32) {
    let points = &state.obj.points;
    pilot.waited += dt;
    // A few seconds for others to climb in.
    let room = v.free_seat(0).is_some();
    if room && pilot.waited < if v.kind == Kind::Carrier { 8.0 } else { 4.0 } {
        input.buttons |= buttons::JUMP;
        return;
    }
    pilot.think -= dt;
    let taken = |i: usize| points.get(i).is_some_and(|p| p.owner == me.team && !p.contested);
    if pilot.think <= 0.0 {
        pilot.think = rng.0.range(2.5, 4.0);
        let score = |i: usize| {
            let p = &points[i];
            let far = p.at.xz().distance(v.pos.xz());
            // Each vehicle leans its own way, so they do not all go to one place.
            far - crate::objective::drawn_to(i, points.len(), v.id as u8, now) + if (v.id as usize + i).is_multiple_of(3) { 0.0 } else { 40.0 } + if p.owner == me.team && !p.contested { 500.0 } else { 0.0 }
        };
        if pilot.goal.is_none_or(|g| taken(g) && points.iter().any(|p| p.owner != me.team)) {
            pilot.goal = (0..points.len()).min_by(|a, b| score(*a).total_cmp(&score(*b)));
            pilot.path.clear();
        }
        if pilot.path.is_empty()
            && let Some(goal) = pilot.goal
        {
            let closed: Vec<(Vec2, f32)> = state
                .war
                .works
                .iter()
                .filter(|w| w.kind != WorkKind::Wire && !(v.kind == Kind::Tank && matches!(w.kind, WorkKind::Sandbags | WorkKind::Wall | WorkKind::Nest)))
                .map(|w| (w.at.xz(), w.kind.def().foot.length() + 2.2))
                .chain(state.war.vehicles.iter().filter(|o| o.id != v.id && o.hp >= 0.0 && o.speed.abs() < 0.5).map(|o| (o.pos.xz(), 4.0)))
                .collect();
            pilot.path = roads.route(v.pos.xz(), points[goal].at.xz(), &closed).unwrap_or_default();
            pilot.next = 0;
            if pilot.path.is_empty() {
                // No way there: somewhere else, then.
                pilot.fails += 1;
                pilot.goal = Some(rng.0.below(points.len()));
            }
        }
    }
    if pilot.reverse > 0.0 {
        pilot.reverse -= dt;
        let side = if (v.id as u32 + pilot.fails as u32).is_multiple_of(2) { 1.0 } else { -1.0 };
        input.movement = Vec2::new(side * 0.8, -1.0);
        return;
    }
    let Some(goal) = pilot.goal.and_then(|g| points.get(g)) else {
        input.buttons |= buttons::JUMP;
        return;
    };
    // How near is near enough: armour stands off and shoots, jeeps go in.
    let hold = match v.kind {
        Kind::Tank => goal.radius * 0.7,
        Kind::Carrier => goal.radius + 9.0,
        _ => goal.radius * 0.6,
    };
    let left = goal.at.xz().distance(v.pos.xz());
    // (It fires from where it is for a while, then moves up: a parked tank is a dead one.)
    let shooting = v.kind == Kind::Tank && engaged && left < 90.0;
    pilot.stood = if pilot.stood < 0.0 { (pilot.stood + dt).min(0.0) } else if shooting && left >= hold { pilot.stood + dt } else { (pilot.stood - dt).max(0.0) };
    if pilot.stood > 16.0 {
        pilot.stood = -7.0;
    }
    if left < hold || shooting && pilot.stood >= 0.0 {
        input.buttons |= buttons::JUMP;
        pilot.stuck = 0.0;
        if left < hold && taken(pilot.goal.unwrap_or(0)) {
            pilot.path.clear();
        }
        return;
    }
    // Aim for a spot some way along the route, as far as the straight line there is open:
    // cutting a corner is fine, cutting it through a crate is not.
    let ahead_by = 7.0 + v.speed.abs() * 0.45;
    let here = v.pos.xz();
    let wide = v.spec().half.x + 0.25;
    while pilot.next + 1 < pilot.path.len() && pilot.path[pilot.next].distance(here) < ahead_by {
        let after = pilot.path[pilot.next + 1];
        let steps = (here.distance(after) / 1.2).ceil();
        let open = (2..=steps as usize).all(|k| clear_of(map, statics, here.lerp(after, k as f32 / steps), wide));
        if !open && pilot.path[pilot.next].distance(here) > 3.0 {
            break;
        }
        pilot.next += 1;
    }
    let Some(spot) = pilot.path.get(pilot.next) else { return };
    let to = *spot - v.pos.xz();
    if to.length() > 45.0 {
        pilot.path.clear();
        pilot.think = 0.0;
        return;
    }
    let turn = wrap((-to.x).atan2(-to.y) - v.yaw);
    let steer = (-turn * 2.2).clamp(-1.0, 1.0);
    let tight = turn.abs();
    let throttle = if v.spec().tracks && tight > 0.9 { 0.0 } else if tight > 0.5 { 0.42 } else if left < 30.0 { 0.55 } else { 1.0 };
    input.movement = Vec2::new(steer, throttle);
    let turned = wrap(v.yaw - pilot.facing).abs();
    pilot.facing = v.yaw;
    pilot.stuck = if v.speed.abs() < 0.8 && (throttle > 0.0 || turned < 0.12 * dt) { pilot.stuck + dt } else { (pilot.stuck - dt).max(0.0) };
    if pilot.stuck > 1.6 {
        pilot.stuck = 0.0;
        pilot.reverse = rng.0.range(1.0, 1.8);
        pilot.fails += 1;
        pilot.path.clear();
        pilot.think = pilot.reverse;
    }
}

/// Is this seat somewhere a bot (or anyone) can be shot at?
pub fn exposed(state: &MatchState, id: u8) -> bool {
    state.war.seat(id).is_none_or(|(v, s)| !v.spec().seats[s].shut)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{player::ground_under, war::vehicle};
    use oz_core::worldgen::{Biome, Layout, Weather, WorldRecipe};

    fn field() -> (GameMap, StaticWorld) {
        ground_of(Layout::Battlefield)
    }

    fn ground_of(layout: Layout) -> (GameMap, StaticWorld) {
        let map = GameMap::generate(WorldRecipe::war(layout, Biome::IronShoals, Weather::Clear));
        let statics = map.statics();
        (map, statics)
    }

    /// Spots wild driving once ended up wedged in: back and forth with the wheel over gets out.
    #[test]
    fn tight_corners_can_be_left() {
        let (map, statics) = field();
        let mut held = Vec::new();
        for (kind, x, y, z, yaw) in [
            (Kind::Carrier, -227.93518, 4.197194, -33.97355, 5.84),
            (Kind::Jeep, -195.12387, 4.57675, -45.43391, 4.60),
            (Kind::Jeep, 265.6998, 5.420585, 55.086075, 4.69),
            (Kind::Tank, 100.42725, 2.79443, -98.625946, 0.48),
            (Kind::Jeep, 108.84202, 5.1119366, 70.794106, 4.11),
        ] {
            let start = Vec3::new(x, y, z);
            let mut got = Vec::new();
            for steer in [-1.0, 1.0] {
                let mut v = Vehicle::new(1, kind, 0, start, yaw);
                // (By its own efforts: not by being put back.)
                v.roomy = [None; 2];
                let mut far = 0.0f32;
                for n in 0..(10.0 * 30.0) as i32 {
                    let back = n / 45 % 2 == 0;
                    v.drive(&map, &statics, &[], if back { -1.0 } else { 1.0 }, if back { steer } else { -steer }, false, 1.0 / 30.0);
                    far = far.max(v.pos.distance(start));
                }
                got.push(far);
            }
            eprintln!("{kind:?} at {start}: {got:.1?} m");
            if got.iter().all(|d| *d < 3.0) {
                held.push(start);
            }
        }
        // (A ring of sandbags with gaps only just wide enough, and between a fence and a corner:
        // there, being put back is the way out.)
        assert!(held.len() <= 2, "no way out of {held:?}");
    }

    /// A tank gets from either headquarters to every objective, and a jeep driven along the
    /// route by the bots' own driver really arrives.
    #[test]
    fn vehicles_reach_every_objective() {
        drive_everywhere(Layout::Battlefield, 110.0);
    }

    #[test]
    fn vehicles_reach_every_objective_on_the_coast() {
        drive_everywhere(Layout::BrokenCoast, 240.0);
    }

    /// Every pad of a great map leads to every objective, and what stands on it gets to one of
    /// them (all of them would take minutes).
    fn drive_the_country(layout: Layout) {
        drive_everywhere(layout, 480.0);
    }

    #[test]
    fn vehicles_reach_every_objective_in_the_snow() {
        drive_the_country(Layout::WhiteRidge);
    }

    #[test]
    fn vehicles_reach_every_objective_in_the_desert() {
        drive_the_country(Layout::DustBasin);
    }

    #[test]
    fn vehicles_reach_every_objective_round_the_volcano() {
        drive_the_country(Layout::CinderBay);
    }

    #[test]
    fn vehicles_reach_every_objective_on_the_atoll() {
        drive_the_country(Layout::CoralRing);
    }

    #[test]
    fn vehicles_reach_every_objective_between_the_cities() {
        drive_the_country(Layout::TwinCities);
    }

    fn drive_everywhere(layout: Layout, patience: f32) {
        let (map, statics) = ground_of(layout);
        let begun = std::time::Instant::now();
        let roads = Roads::survey(&map, &statics);
        eprintln!("surveyed in {:?}, {} cells", begun.elapsed(), roads.links.iter().filter(|l| **l != 0).count());
        let war = map.war.as_ref().unwrap();
        for pad in &war.pads {
            for (name, point) in &war.points {
                let path = roads.route(pad.at, *point, &[]).unwrap_or_else(|| panic!("no way from {} to {name}", pad.at));
                assert!(path.last().unwrap().distance(*point) < 26.0, "{name}: stops {} short", path.last().unwrap().distance(*point));
            }
        }
        let mut state = MatchState::default();
        state.obj.points = war.points.iter().map(|(_, p)| crate::objective::Point::wide(map.ground(p.x, p.y))).collect();
        let mut rng = SimRng(oz_core::rng::Rng::new(5));
        let mut stuck = Vec::new();
        for (n, pad) in war.pads.iter().enumerate().filter(|(_, p)| !Kind::from(p.kind).flies()) {
            for goal in (0..war.points.len()).filter(|g| !layout.is_great() || *g == n % war.points.len()) {
                let mut v = Vehicle::new(n as u16 + 1, pad.kind.into(), pad.team, map.ground(pad.at.x, pad.at.y), pad.yaw);
                let me = Player::new(crate::bots::FIRST_BOT_ID, "T", pad.team);
                let mut pilot = Pilot { goal: Some(goal), waited: 99.0, ..default() };
                let mut t = 0.0;
                while t < patience {
                    let mut input = PlayerInput::default();
                    drive((&map, &statics), &v, &me, &mut input, &mut pilot, &roads, &state, &mut rng, false, t, 1.0 / 30.0);
                    v.drive(&map, &statics, &[], input.movement.y, input.movement.x, input.held(buttons::JUMP), 1.0 / 30.0);
                    pilot.goal = Some(goal);
                    if std::env::var("DRIVE_DEBUG").is_ok() && t < 25.0 && (t * 30.0) as i32 % 15 == 0 {
                        let y = v.pos.y;
                        let near: Vec<_> = statics.boxes().iter().filter(|b| b.touches(v.pos.x, v.pos.z, 4.5) && b.top() > y + 0.25 && b.bottom() < y + 2.0).map(|b| (b.center, b.half)).take(3).collect();
                        eprintln!("{t:.1} {:.1} yaw {:.2} speed {:.1} in {:?} next {:?} fits {} near {near:?}", v.pos, v.yaw, v.speed, input.movement, pilot.path.get(pilot.next), v.fits(&map, &statics, &[], v.pos.xz(), v.yaw, v.pos.y));
                    }
                    t += 1.0 / 30.0;
                    if input.held(buttons::JUMP) && v.pos.xz().distance(war.points[goal].1) < 26.0 {
                        break;
                    }
                }
                let left = v.pos.xz().distance(war.points[goal].1);
                eprintln!("{:?} {} -> {}: {left:.0} m off after {t:.0} s, {} stops", v.kind, pad.at, war.points[goal].0, pilot.fails);
                // (The Red Fort's flag is inside its walls.)
                if left >= if layout.is_great() { 30.0 } else { 26.0 } {
                    let near: Vec<_> = statics.boxes().iter().filter(|b| b.touches(v.pos.x, v.pos.z, 4.5) && b.top() > v.pos.y + 0.25 && b.bottom() < v.pos.y + 2.0).map(|b| (b.center, b.half)).take(6).collect();
                    eprintln!("yaw {:.2}, next {:?}, near {near:?}", v.yaw, pilot.path.get(pilot.next));
                    stuck.push(format!("{:?} from {} never got to {} (stuck at {})", v.kind, pad.at, war.points[goal].0, v.pos));
                }
                let _ = ground_under(&map, &statics, v.pos.x, v.pos.z, v.pos.y);
            }
        }
        let _ = vehicle::SEATS;
        assert!(stuck.is_empty(), "{stuck:#?}");
    }
}
