//! Battlefield: supplies, field works, garrisons and vehicles, on top of the five wide points
//! of [`crate::objective`].
//!
//! * **Supplies** come from kills, captures and the ground your side holds, and are spent on
//!   what you put up in the field and on kit (plates, launchers, strikes).
//! * **Works** are sandbags, walls, wire, traps, crates, bunkers and garrisons. Anyone can put
//!   them up almost anywhere; bullets chip them, blasts wreck them. A **garrison** is a tent the
//!   team can come back at.
//! * **Vehicles** ([`vehicle`]) wait at each headquarters, and come back when lost. A machine
//!   gun nest or a field gun is a vehicle that never moves. Bots crew them ([`crew`]).
//!
//! Everything is in [`WarState`], sent with the rest of [`MatchState`]; every machine keeps the
//! same collision from it ([`sync_works`], [`vehicle::sync_vehicles`]).

pub mod air;
pub mod crew;
pub mod parking;
mod pilots;
pub mod vehicle;

use crate::{
    breakables::{Blasts, Trace},
    combat::Burst,
    nav::Nav,
    objective::NEUTRAL,
    player::{Arsenal, Health, Player, ground_under, in_enemy_base},
    session::{Content, Map, Statics},
    sim_dt,
    state::{CommandEvent, FxEvent, MatchState, Phase, PlayerCommand, Rules},
};
use bevy::prelude::*;
use oz_core::{
    arsenal::Warhead,
    collide::{Aabb, StaticWorld, turned},
    material::Material,
    synth::Sfx,
    worldgen::World as GameMap,
};
use serde::{Deserialize, Serialize};
pub use vehicle::Vehicle;

/// Something that can be put up in the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum WorkKind {
    Sandbags,
    Wall,
    Wire,
    TankTrap,
    Crate,
    Nest,
    FieldGun,
    Bunker,
    Garrison,
}

/// A solid box of a work: its middle (from the work's foot, before turning) and half extents.
pub type Part = (Vec3, Vec3);

pub struct WorkDef {
    pub kind: WorkKind,
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: u16,
    pub hp: f32,
    /// Seconds to go up.
    pub build: f32,
    /// Half the ground it takes up (across, along).
    pub foot: Vec2,
    pub parts: &'static [Part],
}

const fn part(x: f32, y: f32, z: f32, hx: f32, hy: f32, hz: f32) -> Part {
    (Vec3::new(x, y, z), Vec3::new(hx, hy, hz))
}

/// Every work, in menu order. A work faces -Z (the way its builder looked).
pub const WORKS: [WorkDef; 9] = [
    WorkDef { kind: WorkKind::Sandbags, name: "SANDBAGS", blurb: "Waist-high cover to crouch behind and vault over", cost: 20, hp: 320.0, build: 1.5, foot: Vec2::new(1.6, 0.45), parts: &[part(0.0, 0.3, 0.0, 1.6, 0.8, 0.42)] },
    WorkDef { kind: WorkKind::Wall, name: "SANDBAG WALL", blurb: "Head-high, with a firing slit in the middle", cost: 40, hp: 520.0, build: 2.5, foot: Vec2::new(1.9, 0.5), parts: &[part(0.0, 0.3, 0.0, 1.9, 0.85, 0.45), part(-1.2, 1.65, 0.0, 0.7, 0.55, 0.42), part(1.2, 1.65, 0.0, 0.7, 0.55, 0.42)] },
    WorkDef { kind: WorkKind::Wire, name: "BARBED WIRE", blurb: "Slows and cuts anyone wading through. Tanks flatten it", cost: 25, hp: 160.0, build: 1.5, foot: Vec2::new(2.4, 0.6), parts: &[] },
    WorkDef { kind: WorkKind::TankTrap, name: "TANK TRAP", blurb: "Steel hedgehog no vehicle gets past", cost: 30, hp: 900.0, build: 2.0, foot: Vec2::new(0.9, 0.9), parts: &[part(0.0, 0.5, 0.0, 0.75, 0.75, 0.75)] },
    WorkDef { kind: WorkKind::Crate, name: "SUPPLY CRATE", blurb: "Ammo, health and repairs for everyone near it", cost: 60, hp: 260.0, build: 2.0, foot: Vec2::new(0.8, 0.6), parts: &[part(0.0, 0.35, 0.0, 0.8, 0.55, 0.55)] },
    WorkDef { kind: WorkKind::Nest, name: "MACHINE GUN NEST", blurb: "A heavy gun behind sandbags: walk up and take it", cost: 80, hp: 420.0, build: 3.0, foot: Vec2::new(1.7, 1.5), parts: &[part(0.0, 0.25, -1.15, 1.6, 0.75, 0.35), part(-1.4, 0.25, -0.1, 0.32, 0.75, 0.8), part(1.4, 0.25, -0.1, 0.32, 0.75, 0.8)] },
    WorkDef { kind: WorkKind::FieldGun, name: "FIELD GUN", blurb: "An anti-tank gun with a shield: slow, and it hurts", cost: 160, hp: 420.0, build: 4.0, foot: Vec2::new(1.5, 1.6), parts: &[] },
    WorkDef { kind: WorkKind::Bunker, name: "BUNKER", blurb: "Four walls, a roof and slits to shoot from", cost: 130, hp: 1500.0, build: 5.0, foot: Vec2::new(2.7, 2.3), parts: &[
        // The front: a sill, a lintel and two pillars round the slit. Then the sides, the back
        // with its doorway, and the roof.
        part(0.0, 0.25, -2.05, 2.7, 0.85, 0.28), part(0.0, 1.95, -2.05, 2.7, 0.35, 0.28), part(-2.35, 1.3, -2.05, 0.35, 0.3, 0.28), part(2.35, 1.3, -2.05, 0.35, 0.3, 0.28),
        part(-2.45, 0.85, 0.1, 0.25, 1.45, 2.1), part(2.45, 0.85, 0.1, 0.25, 1.45, 2.1),
        part(-1.6, 0.85, 2.1, 0.95, 1.45, 0.25), part(1.6, 0.85, 2.1, 0.95, 1.45, 0.25),
        part(0.0, 2.42, 0.0, 2.8, 0.14, 2.45),
    ] },
    WorkDef { kind: WorkKind::Garrison, name: "GARRISON", blurb: "A field tent your whole team can deploy from", cost: 150, hp: 600.0, build: 5.0, foot: Vec2::new(2.1, 2.6), parts: &[part(-1.85, 0.6, 0.0, 0.2, 1.2, 2.4), part(1.85, 0.6, 0.0, 0.2, 1.2, 2.4), part(0.0, 2.3, 0.0, 2.05, 0.35, 2.5)] },
];

impl WorkKind {
    pub fn def(self) -> &'static WorkDef {
        &WORKS[self as usize]
    }
}

/// Works a team can have standing at once, and garrisons.
pub const TEAM_WORKS: usize = 28;
pub const TEAM_GARRISONS: usize = 3;
/// How far in front of you a work goes up.
pub const PLACE_AHEAD: f32 = 1.4;
/// Garrisons: this far from each other, and from the enemy's headquarters.
const GARRISON_GAP: f32 = 40.0;
const GARRISON_OUT: f32 = 90.0;
/// Enemies this close keep a garrison (or a carrier) from being used to deploy.
const OVERRUN: f32 = 16.0;
/// How far beside a friend one is set down.
const BESIDE: f32 = 1.8;
/// A supply crate looks after everyone this close.
pub const CRATE_REACH: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Work {
    pub id: u16,
    pub kind: WorkKind,
    pub team: u8,
    pub owner: u8,
    /// The middle of its foot.
    pub at: Vec3,
    /// 256 to the circle.
    pub turn: u8,
    /// 0..=255 of its health.
    pub hp: u8,
    /// 0..=255: how far up it is.
    pub built: u8,
}

impl Work {
    pub fn yaw(&self) -> f32 {
        self.turn as f32 / 256.0 * std::f32::consts::TAU
    }

    pub fn boxes(&self) -> impl Iterator<Item = Aabb> + '_ {
        boxes(self.kind, self.at, self.yaw())
    }

    pub fn ready(&self) -> bool {
        self.built == 255
    }

    /// Is a foot at `p` on the ground it covers?
    pub fn covers(&self, p: Vec3, margin: f32) -> bool {
        let foot = self.kind.def().foot + margin;
        let local = turned(p.xz() - self.at.xz(), -self.yaw());
        local.x.abs() < foot.x && local.y.abs() < foot.y && (p.y - self.at.y).abs() < 2.0
    }
}

pub fn boxes(kind: WorkKind, at: Vec3, yaw: f32) -> impl Iterator<Item = Aabb> {
    kind.def().parts.iter().map(move |(middle, half)| {
        let across = turned(middle.xz(), yaw);
        Aabb::new(at + Vec3::new(across.x, middle.y, across.y), *half).turned(yaw)
    })
}

/// Everything about the battle that is not a point or a player. Sent with every snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WarState {
    pub works: Vec<Work>,
    pub vehicles: Vec<Vehicle>,
    /// Supplies: (player, how many).
    pub funds: Vec<(u8, u16)>,
    /// Where players want to come back: (player, [`deploy`] choice).
    pub deploy: Vec<(u8, u16)>,
    /// Seekers being held on something, and what has a missile after it.
    pub locks: Vec<crate::homing::Lock>,
    pub hunted: Vec<crate::homing::Prey>,
    last_id: u16,
    /// Health and construction to the decimal, by work id (the authority's own).
    #[serde(skip)]
    pub exact: Vec<(u16, f32, f32)>,
    /// Who has just got out, and where to.
    #[serde(skip)]
    pub(crate) exits: Vec<(u8, Vec3)>,
    #[serde(skip)]
    income: f32,
    #[serde(skip)]
    owners: Vec<u8>,
}

/// The "team" of a tank shouldering its way through something: anybody's works give way to it.
pub const RAM: u8 = 254;

/// Deployment choices.
pub mod deploy {
    pub const AUTO: u16 = 0;
    pub const HQ: u16 = 1;
    /// Point `i` is `POINT + i`.
    pub const POINT: u16 = 10;
    /// Garrison (work id) and carrier (vehicle id).
    pub const GARRISON: u16 = 10_000;
    pub const CARRIER: u16 = 20_000;
    /// Beside a friend: `FRIEND + ` their player id.
    pub const FRIEND: u16 = 30_000;

    /// Whose side (literally) a choice is, if it is a friend's.
    pub fn friend(choice: u16) -> Option<u8> {
        choice.checked_sub(FRIEND).and_then(|id| u8::try_from(id).ok())
    }
}

/// Somebody who can be deployed beside: a person (not a bot) who is up.
#[derive(Clone, Copy, Debug)]
pub struct Mate {
    pub id: u8,
    pub team: u8,
    pub at: Vec3,
}

/// Where somebody comes back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub at: Vec3,
    /// Straight into this vehicle's seat, beside a friend who is in it.
    pub aboard: Option<(u16, usize)>,
    /// The friend they came back with.
    pub with: Option<u8>,
}

/// The people (not bots) on `team`, without `me`.
pub fn friends(state: &MatchState, team: u8, me: u8) -> impl Iterator<Item = &crate::state::RosterEntry> {
    state.roster.iter().filter(move |r| !r.bot && r.id != me && r.team.min(1) == team.min(1))
}

/// What supplies buy that is not a work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Kit {
    Ammo,
    Medkit,
    Plates,
    Repair,
    Launcher,
    AntiAir,
    Recon,
    Supply,
    Sentry,
    Artillery,
    Airstrike,
}

pub struct KitDef {
    pub kit: Kit,
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: u16,
}

pub const KITS: [KitDef; 11] = [
    KitDef { kit: Kit::Ammo, name: "AMMO AND GEAR", blurb: "Full magazines, full reserves, gear back", cost: 20 },
    KitDef { kit: Kit::Medkit, name: "FIELD REPAIR", blurb: "Full health and every limb back on", cost: 30 },
    KitDef { kit: Kit::Plates, name: "ARMOUR PLATES", blurb: "+50 health until it is shot through", cost: 60 },
    KitDef { kit: Kit::Repair, name: "VEHICLE REPAIR", blurb: "Patches up the vehicle you are in or beside", cost: 50 },
    KitDef { kit: Kit::Launcher, name: "ANTI-TANK RPG", blurb: "Two hits for a tank. Replaces the sidearm", cost: 90 },
    KitDef { kit: Kit::AntiAir, name: "ANTI-AIR LAUNCHER", blurb: "Locks onto aircraft. Replaces the sidearm", cost: 110 },
    KitDef { kit: Kit::Recon, name: "RECON UAV", blurb: "Every enemy on the map for half a minute", cost: 140 },
    KitDef { kit: Kit::Supply, name: "SUPPLY DROP", blurb: "A crate by parachute", cost: 160 },
    KitDef { kit: Kit::Sentry, name: "SENTRY GUN", blurb: "Set it down and it guards the spot", cost: 220 },
    KitDef { kit: Kit::Artillery, name: "ARTILLERY", blurb: "A barrage anywhere on the map", cost: 300 },
    KitDef { kit: Kit::Airstrike, name: "AIRSTRIKE", blurb: "Bombs along a line you choose", cost: 350 },
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum WarOrder {
    /// Put a work up at a spot, turned this way.
    Build { kind: WorkKind, at: Vec3, turn: u8 },
    Buy(Kit),
    /// Get into this vehicle.
    Enter(u16),
    Leave,
    /// Move to the next free seat.
    Shift,
    Deploy(u16),
    /// Take down a work of your own team's that you put up, for half its price.
    Salvage(u16),
}

pub const START_FUNDS: u16 = 100;
pub const MOST_FUNDS: u16 = 999;
const KILL_PAY: u16 = 25;
const CAPTURE_PAY: u16 = 60;
/// Every [`INCOME_EVERY`] seconds: this, and as much again for each point held.
const INCOME: u16 = 2;
const INCOME_EVERY: f32 = 5.0;

impl WarState {
    pub fn funds(&self, id: u8) -> u16 {
        self.funds.iter().find(|(p, _)| *p == id).map_or(0, |(_, n)| *n)
    }

    pub fn earn(&mut self, id: u8, amount: u16) {
        match self.funds.iter_mut().find(|(p, _)| *p == id) {
            Some((_, n)) => *n = (*n + amount).min(MOST_FUNDS),
            None => self.funds.push((id, (START_FUNDS + amount).min(MOST_FUNDS))),
        }
    }

    pub fn spend(&mut self, id: u8, amount: u16) -> bool {
        match self.funds.iter_mut().find(|(p, n)| *p == id && *n >= amount) {
            Some((_, n)) => {
                *n -= amount;
                true
            }
            None => false,
        }
    }

    /// The vehicle and seat `id` is in.
    pub fn seat(&self, id: u8) -> Option<(&Vehicle, usize)> {
        self.vehicles.iter().find_map(|v| v.seats.iter().position(|s| *s == id).map(|seat| (v, seat)))
    }

    pub fn vehicle(&self, id: u16) -> Option<&Vehicle> {
        self.vehicles.iter().find(|v| v.id == id)
    }

    pub fn deploy_choice(&self, id: u8) -> u16 {
        self.deploy.iter().find(|(p, _)| *p == id).map_or(deploy::AUTO, |(_, c)| *c)
    }

    pub fn next_id(&mut self) -> u16 {
        self.last_id = self.last_id.wrapping_add(1).max(1);
        self.last_id
    }

    /// Slowed by wire here?
    pub fn in_wire(&self, feet: Vec3) -> Option<&Work> {
        self.works.iter().find(|w| w.kind == WorkKind::Wire && w.built > 120 && w.covers(feet, 0.1))
    }

    fn put_up(&mut self, kind: WorkKind, team: u8, owner: u8, at: Vec3, turn: u8) {
        let id = self.next_id();
        self.works.push(Work { id, kind, team, owner, at, turn, hp: 255, built: 0 });
        self.exact.push((id, kind.def().hp, 0.0));
    }

    /// Takes `amount` off a work; true if that finished it.
    fn wreck(&mut self, id: u16, amount: f32) -> bool {
        let Some(work) = self.works.iter_mut().find(|w| w.id == id) else { return false };
        let most = work.kind.def().hp;
        let Some(exact) = self.exact.iter_mut().find(|e| e.0 == id) else { return false };
        // Half built is half as strong.
        exact.1 -= amount / (0.3 + 0.7 * work.built as f32 / 255.0);
        work.hp = (exact.1 / most * 255.0).ceil().clamp(0.0, 255.0) as u8;
        exact.1 <= 0.0
    }
}

/// Where a work would stand, or why it cannot: the same answer on the machine showing the ghost
/// and on the host.
pub fn site(kind: WorkKind, map: &GameMap, statics: &StaticWorld, war: &WarState, team: u8, at: Vec2, near: f32, yaw: f32) -> Result<Vec3, &'static str> {
    let def = kind.def();
    let middle = ground_under(map, statics, at.x, at.y, near + 0.6);
    let spot = Vec3::new(at.x, middle, at.y);
    if !map.in_bounds(at.x, at.y) || (middle - near).abs() > 1.6 {
        return Err("TOO STEEP HERE");
    }
    if map.height(at.x, at.y) < map.water - 0.25 && middle < map.water {
        return Err("NOT IN THE WATER");
    }
    if in_enemy_base(map, team, spot) {
        return Err("TOO CLOSE TO THEIR HEADQUARTERS");
    }
    let (mut low, mut high) = (middle, middle);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (0.0, 0.0)] {
        let p = at + turned(def.foot * Vec2::new(x, z), yaw);
        let y = ground_under(map, statics, p.x, p.y, middle + 0.6);
        low = low.min(y);
        high = high.max(y);
        if statics.blocked(p.x, p.y, y, 1.6, 0.12) {
            return Err("SOMETHING IS IN THE WAY");
        }
    }
    if high - low > 1.1 + def.foot.min_element() * 0.25 {
        return Err("TOO STEEP HERE");
    }
    let reach = def.foot.length();
    if war.works.iter().any(|w| {
        let gap = w.at.xz().distance(at);
        gap < (reach + w.kind.def().foot.length()) * 0.62 && (w.at.y - middle).abs() < 2.5 && {
            // Side by side is the point of sandbags: only their insides may not cross.
            let theirs = w.kind.def().foot;
            [(0.0, 0.0), (-0.8, 0.0), (0.8, 0.0), (0.0, -0.8), (0.0, 0.8)].iter().any(|(x, z)| w.covers(spot + { let p = turned(def.foot * Vec2::new(*x, *z), yaw); Vec3::new(p.x, 0.0, p.y) }, -0.1))
                || [(0.0, 0.0), (-0.8, 0.0), (0.8, 0.0)].iter().any(|(x, z)| { let p = turned(w.at.xz() + turned(theirs * Vec2::new(*x, *z), w.yaw()) - at, -yaw); p.x.abs() < def.foot.x - 0.1 && p.y.abs() < def.foot.y - 0.1 })
        }
    }) {
        return Err("SOMETHING IS IN THE WAY");
    }
    if war.vehicles.iter().any(|v| v.hp > 0.0 && v.pos.xz().distance(at) < reach + v.spec().half.z * 0.9) {
        return Err("A VEHICLE IS IN THE WAY");
    }
    if kind == WorkKind::Garrison {
        if war.works.iter().any(|w| w.kind == kind && w.team == team && w.at.distance(spot) < GARRISON_GAP) {
            return Err("ANOTHER GARRISON IS TOO CLOSE");
        }
        if crate::player::base_centre(map, 1 - team.min(1)).is_some_and(|c| c.distance(at) < GARRISON_OUT) {
            return Err("TOO CLOSE TO THEIR HEADQUARTERS");
        }
    }
    let mine = |k: Option<WorkKind>| war.works.iter().filter(|w| w.team == team && k.is_none_or(|k| w.kind == k)).count();
    if kind == WorkKind::Garrison && mine(Some(kind)) >= TEAM_GARRISONS {
        return Err("YOUR TEAM HAS ALL ITS GARRISONS UP");
    }
    if mine(None) >= TEAM_WORKS {
        return Err("YOUR TEAM HAS TOO MUCH BUILT");
    }
    Ok(spot)
}

/// Where a deployment choice puts a player down, if it can be used right now.
pub fn deploy_spot(choice: u16, map: &GameMap, statics: &StaticWorld, state: &MatchState, team: u8, id: u8, enemies: &[Vec3]) -> Option<Vec3> {
    let clear = |at: Vec3, reach: f32| enemies.iter().all(|e| e.distance(at) > reach);
    let round = |middle: Vec3, from: f32, turn: f32| {
        (0..12).find_map(|k| {
            let a = turn + id as f32 * 2.4 + k as f32 * 0.9;
            let r = from + (k / 6) as f32 * 1.4;
            let (x, z) = (middle.x + a.cos() * r, middle.z + a.sin() * r);
            let y = ground_under(map, statics, x, z, middle.y + 0.8);
            (map.in_bounds(x, z) && (y - middle.y).abs() < 1.2 && !statics.blocked(x, z, y + 0.05, 1.7, 0.45)).then_some(Vec3::new(x, y, z))
        })
    };
    match choice {
        deploy::HQ => Some(crate::player::clear_spawn(map, team, id, enemies, &[])),
        // (See [`deploy_beside`].)
        c if c >= deploy::FRIEND => None,
        c if c >= deploy::CARRIER => {
            let v = state.war.vehicle(c - deploy::CARRIER)?;
            (v.team == team && v.carries() && clear(v.pos, OVERRUN)).then(|| round(v.pos, 4.4, v.yaw)).flatten()
        }
        c if c >= deploy::GARRISON => {
            let w = state.war.works.iter().find(|w| w.id == c - deploy::GARRISON)?;
            (w.team == team && w.kind == WorkKind::Garrison && w.ready() && clear(w.at, OVERRUN)).then(|| round(w.at, 3.4, w.yaw())).flatten()
        }
        c if c >= deploy::POINT => {
            let p = state.obj.points.get((c - deploy::POINT) as usize)?;
            (p.owner == team && !p.contested && clear(p.at, OVERRUN)).then(|| round(p.at, 6.0, 0.0)).flatten()
        }
        _ => None,
    }
}

/// Beside a friend (or in a free seat of what they are in), if that can be done right now: nobody
/// of the other side on top of them, and firm ground to stand on.
pub fn deploy_beside(friend: Mate, map: &GameMap, statics: &StaticWorld, state: &MatchState, enemies: &[Vec3]) -> Option<Landing> {
    if state.is_downed(friend.id) || in_enemy_base(map, friend.team, friend.at) || enemies.iter().any(|e| e.distance(friend.at) < OVERRUN) {
        return None;
    }
    let landing = |at, aboard| Landing { at, aboard, with: Some(friend.id) };
    let mut from = BESIDE;
    if let Some((v, _)) = state.war.seat(friend.id) {
        if v.hp <= 0.0 {
            return None;
        }
        if let Some(seat) = v.free_seat(0) {
            return Some(landing(v.pos, Some((v.id, seat))));
        }
        from += v.spec().half.z;
    }
    let chest = friend.at + Vec3::Y * 1.2;
    (0..12).find_map(|k| {
        let r = from + (k / 6) as f32 * 1.4;
        let way = Vec2::from_angle(k as f32 * 1.05) * r;
        let (x, z) = (friend.at.x + way.x, friend.at.z + way.y);
        let y = ground_under(map, statics, x, z, friend.at.y + 0.8);
        let level = map.in_bounds(x, z) && (y - friend.at.y).abs() < 1.2 && !statics.blocked(x, z, y + 0.05, 1.7, 0.45);
        // (Never on the far side of a wall.)
        (level && statics.raycast(chest, Vec3::new(way.x, 0.0, way.y) / r, r).is_none()).then(|| landing(Vec3::new(x, y, z), None))
    })
}

/// Where a choice is, roughly.
fn choice_at(choice: u16, map: &GameMap, state: &MatchState, team: u8) -> Option<Vec2> {
    match choice {
        deploy::HQ => crate::player::base_centre(map, team),
        c if c >= deploy::CARRIER => state.war.vehicle(c - deploy::CARRIER).map(|v| v.pos.xz()),
        c if c >= deploy::GARRISON => state.war.works.iter().find(|w| w.id == c - deploy::GARRISON).map(|w| w.at.xz()),
        c if c >= deploy::POINT => state.obj.points.get((c - deploy::POINT) as usize).map(|p| p.at.xz()),
        _ => None,
    }
}

/// Every choice a team could have now, best (nearest the fighting) first.
pub fn deploy_choices(state: &MatchState, team: u8) -> Vec<u16> {
    let mut out: Vec<(f32, u16)> = Vec::new();
    // The front: the points that are not ours.
    let front: Vec<Vec3> = state.obj.points.iter().filter(|p| p.owner != team || p.contested).map(|p| p.at).collect();
    let far = |at: Vec3| front.iter().map(|f| f.distance(at)).fold(f32::MAX, f32::min);
    out.extend(state.obj.points.iter().enumerate().filter(|(_, p)| p.owner == team && !p.contested).map(|(i, p)| (far(p.at), deploy::POINT + i as u16)));
    out.extend(state.war.works.iter().filter(|w| w.team == team && w.kind == WorkKind::Garrison && w.ready()).map(|w| (far(w.at), deploy::GARRISON + w.id)));
    out.extend(state.war.vehicles.iter().filter(|v| v.team == team && v.carries() && v.crewed()).map(|v| (far(v.pos), deploy::CARRIER + v.id)));
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, c)| c).chain([deploy::HQ]).collect()
}

/// Where someone comes back: where they asked to, else as near the fighting as is safe. Who asked
/// for a friend that cannot be reached comes back with another one, else as near them as can be.
pub fn respawn_at(map: &GameMap, statics: &StaticWorld, state: &MatchState, team: u8, id: u8, enemies: &[Vec3], mates: &[Mate]) -> Landing {
    let wanted = state.war.deploy_choice(id);
    let mut choices = deploy_choices(state, team);
    if let Some(friend) = deploy::friend(wanted) {
        let ours = || mates.iter().filter(|m| m.id != id && m.team.min(1) == team);
        let first = ours().find(|m| m.id == friend);
        if let Some(landing) = first.into_iter().chain(ours()).find_map(|m| deploy_beside(*m, map, statics, state, enemies)) {
            return landing;
        }
        if let Some(near) = first.or_else(|| ours().next()) {
            let far = |c: &u16| choice_at(*c, map, state, team).map_or(f32::MAX, |at| at.distance(near.at.xz()));
            choices.sort_by(|a, b| far(a).total_cmp(&far(b)));
        }
    }
    // Bots share themselves out over the best few.
    if wanted == deploy::AUTO && id >= crate::bots::FIRST_BOT_ID && choices.len() > 2 {
        let turn = (id as usize / 2) % 2;
        choices[..2].rotate_left(turn);
    }
    let at = [wanted].into_iter().chain(choices).find_map(|c| deploy_spot(c, map, statics, state, team, id, enemies)).unwrap_or_else(|| crate::player::safest_spawn(map, team, enemies));
    Landing { at, aboard: None, with: None }
}

/// Run condition.
pub fn battle(rules: Option<Res<Rules>>) -> bool {
    rules.is_some_and(|r| r.battle)
}

/// Run condition: there may be vehicles in this match (every battle; elsewhere those the map
/// or the custom game brings).
pub fn motorised(motors: Res<parking::Motors>) -> bool {
    motors.any()
}

/// Authority: what players ask for.
#[allow(clippy::too_many_arguments)]
pub fn war_orders(
    mut orders: MessageReader<CommandEvent>,
    (map, statics, content, rules): (Res<Map>, Res<Statics>, Res<Content>, Res<Rules>),
    mut state: ResMut<MatchState>,
    mut players: Query<(&mut Player, &mut Health, &Transform, &mut Arsenal, &mut crate::player::PlayerInput, Has<crate::bots::Bot>)>,
    mut fx: MessageWriter<FxEvent>,
) {
    for order in orders.read() {
        let PlayerCommand::War(war) = order.command else { continue };
        let id = order.player;
        if state.phase != Phase::Live {
            continue;
        }
        if !rules.battle && !matches!(war, WarOrder::Enter(_) | WarOrder::Leave | WarOrder::Shift) {
            continue;
        }
        if let WarOrder::Deploy(choice) = war {
            state.war.deploy.retain(|(p, _)| *p != id);
            state.war.deploy.push((id, choice));
            continue;
        }
        let Some((team, at, alive, bot)) = players.iter().find(|(p, ..)| p.id == id).map(|(p, h, t, _, _, bot)| (p.team, t.translation, h.alive(), bot)) else { continue };
        // (Where everyone is on their own, so is whoever drives.)
        let own = team;
        let team = team.min(1);
        if !alive || state.is_downed(id) {
            continue;
        }
        let mut deny = |why: &str| {
            fx.write(FxEvent::tell(id, why));
            fx.write(FxEvent::Cue { to: id, sfx: Sfx::UiDeny });
        };
        let seated = state.war.seat(id).is_some();
        match war {
            WarOrder::Build { kind, at: spot, turn } => {
                let def = kind.def();
                if seated {
                    deny("GET OUT TO BUILD");
                    continue;
                }
                if !spot.is_finite() || spot.distance(at) > def.foot.y + PLACE_AHEAD + 3.0 {
                    continue;
                }
                let yaw = turn as f32 / 256.0 * std::f32::consts::TAU;
                let spot = match site(kind, &map, &statics, &state.war, team, spot.xz(), at.y, yaw) {
                    Ok(spot) => spot,
                    Err(why) => {
                        deny(why);
                        continue;
                    }
                };
                // Nobody gets walled in.
                let ghost = Work { id: 0, kind, team, owner: id, at: spot, turn, hp: 255, built: 0 };
                if kind != WorkKind::Wire && players.iter().any(|(_, h, t, ..)| h.alive() && ghost.covers(t.translation, 0.3)) {
                    deny("SOMEBODY IS STANDING THERE");
                    continue;
                }
                if !state.war.spend(id, def.cost) {
                    deny("NOT ENOUGH SUPPLIES");
                    continue;
                }
                state.war.put_up(kind, team, id, spot, turn);
                fx.write(FxEvent::Sound { sfx: Sfx::Build, at: Some(spot) });
                if kind == WorkKind::Garrison {
                    let name = state.roster.iter().find(|r| r.id == id).map_or("SOMEONE".into(), |r| r.name.clone());
                    for r in state.roster.iter().filter(|r| r.team == team && !r.bot) {
                        fx.write(FxEvent::tell(r.id, format!("{name} IS PUTTING UP A GARRISON")));
                    }
                }
            }
            WarOrder::Salvage(work) => {
                let Some(i) = state.war.works.iter().position(|w| w.id == work && w.owner == id && w.at.distance(at) < 6.0) else { continue };
                let gone = state.war.works.remove(i);
                state.war.vehicles.retain(|v| v.work != work);
                state.war.earn(id, gone.kind.def().cost / 2);
                fx.write(FxEvent::Sound { sfx: Sfx::Debris, at: Some(gone.at) });
            }
            WarOrder::Buy(kit) => {
                let def = &KITS[kit as usize];
                if state.war.funds(id) < def.cost {
                    deny("NOT ENOUGH SUPPLIES");
                    continue;
                }
                let Some((mut player, mut health, _, mut arsenal, mut input, _)) = players.iter_mut().find(|(p, ..)| p.id == id) else { continue };
                use crate::killstreak::reward;
                let strike = |r: u8, player: &mut Player| {
                    let free = player.rewards.contains(&0);
                    if free {
                        crate::killstreak::push(&mut player.rewards, r);
                    }
                    free
                };
                let done = match kit {
                    Kit::Ammo => {
                        crate::player::refill(&content, &mut player, &mut arsenal);
                        Ok(())
                    }
                    Kit::Medkit if health.hp >= health.max && player.lost == 0 => Err("NOTHING TO REPAIR"),
                    Kit::Medkit => {
                        health.hp = health.max;
                        player.lost = 0;
                        player.limb_hp = [crate::player::LIMB_HP; 4];
                        player.burn_time = 0.0;
                        Ok(())
                    }
                    Kit::Plates if health.max >= crate::player::BASE_HEALTH + 50.0 => Err("ALREADY PLATED"),
                    Kit::Plates => {
                        health.max = crate::player::BASE_HEALTH + 50.0;
                        health.hp = health.max;
                        Ok(())
                    }
                    Kit::Repair => {
                        let near = state.war.vehicles.iter_mut().filter(|v| v.hp > 0.0 && v.team == team && (v.seats.contains(&id) || v.pos.distance(at) < 7.0)).min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)));
                        match near {
                            Some(v) if v.hp < v.spec().hp => {
                                v.hp = (v.hp + v.spec().hp * 0.5).min(v.spec().hp);
                                v.burning = 0.0;
                                Ok(())
                            }
                            Some(_) => Err("IT IS IN ONE PIECE ALREADY"),
                            None => Err("NO FRIENDLY VEHICLE NEAR"),
                        }
                    }
                    Kit::Launcher | Kit::AntiAir => {
                        let load = if kit == Kit::AntiAir { Warhead::Seeker } else { Warhead::Shaped };
                        let launcher = content.weapons.iter().position(|w| w.warhead == load);
                        match launcher {
                            Some(i) if !arsenal.owns(i) => {
                                for (w, def) in arsenal.weapons.iter_mut().zip(&content.weapons) {
                                    if def.class.secondary() {
                                        w.owned = false;
                                    }
                                }
                                crate::weapons::grant_weapon(&mut arsenal, &content.weapons, i);
                                input.weapon = i as u8;
                                Ok(())
                            }
                            _ => Err("YOU CARRY ONE ALREADY"),
                        }
                    }
                    Kit::Recon | Kit::Supply | Kit::Sentry | Kit::Artillery | Kit::Airstrike => {
                        let r = match kit {
                            Kit::Recon => reward::UAV,
                            Kit::Supply => reward::SUPPLY,
                            Kit::Sentry => reward::SENTRY,
                            Kit::Artillery => reward::ARTILLERY,
                            _ => reward::AIRSTRIKE,
                        };
                        if strike(r, &mut player) { Ok(()) } else { Err("USE WHAT YOU HAVE FIRST") }
                    }
                };
                match done {
                    Ok(()) => {
                        state.war.spend(id, def.cost);
                        fx.write(FxEvent::Cue { to: id, sfx: Sfx::Buy });
                    }
                    Err(why) => {
                        fx.write(FxEvent::tell(id, why));
                        fx.write(FxEvent::Cue { to: id, sfx: Sfx::UiDeny });
                    }
                }
            }
            WarOrder::Enter(vehicle) if !seated => {
                let Some(v) = state.war.vehicles.iter_mut().find(|v| v.id == vehicle && v.hp > 0.0) else { continue };
                if !v.reachable(at) {
                    continue;
                }
                if v.crewed() && v.team != own {
                    deny("ENEMIES ARE IN IT");
                    continue;
                }
                // (Bots man the guns before they ride along.)
                let Some(seat) = (if bot { v.free_seat(0) } else { v.seat_beside(at) }) else {
                    deny("NO SEAT FREE");
                    continue;
                };
                v.seats[seat] = id;
                v.team = own;
                v.idle = 0.0;
                fx.write(FxEvent::Sound { sfx: if v.kind.mobile() { Sfx::Hatch } else { Sfx::Cloth }, at: Some(v.pos + Vec3::Y) });
            }
            WarOrder::Leave => {
                if let Some(v) = state.war.vehicles.iter_mut().find(|v| v.seats.contains(&id)) {
                    v.leaving.push(id);
                    fx.write(FxEvent::Sound { sfx: if v.kind.mobile() { Sfx::Hatch } else { Sfx::Cloth }, at: Some(v.pos + Vec3::Y) });
                }
            }
            WarOrder::Shift => {
                if let Some(v) = state.war.vehicles.iter_mut().find(|v| v.seats.contains(&id)) {
                    let from = v.seats.iter().position(|s| *s == id).unwrap_or(0);
                    if let Some(to) = v.free_seat(from + 1) {
                        v.seats[from] = vehicle::EMPTY;
                        v.seats[to] = id;
                    }
                }
            }
            _ => {}
        }
    }
}

/// What standing in lava costs in a second.
const LAVA_BURN: f32 = 70.0;

/// Authority: nobody stands in lava for long, on whatever map it runs.
pub fn burn(time: Res<Time>, map: Res<Map>, mut state: ResMut<MatchState>, mut players: Query<(&mut Player, &mut Health, &Transform)>, mut fx: MessageWriter<FxEvent>) {
    if state.phase == Phase::Lobby {
        return;
    }
    for (mut player, mut health, at) in &mut players {
        if health.alive() && map.molten(at.translation.xz()).is_some_and(|top| at.translation.y < top) {
            player.protect = 0.0;
            crate::player::damage_player(&mut health, &mut player, LAVA_BURN * sim_dt(&time), None, &mut state, &mut fx);
        }
    }
}

/// What a bullet does to a work, against what it does to a person.
const CHIP: f32 = 0.35;

/// Authority: works go up, are shot to pieces and look after people; supplies come in.
#[allow(clippy::too_many_arguments)]
pub fn run_war(
    time: Res<Time>,
    (content, rules, motors): (Res<Content>, Res<Rules>, Res<parking::Motors>),
    mut state: ResMut<MatchState>,
    mut traces: MessageReader<Trace>,
    mut bursts: MessageReader<Burst>,
    mut players: Query<(&mut Player, &mut Health, &Transform, &mut Arsenal, &crate::player::PlayerInput)>,
    mut fx: MessageWriter<FxEvent>,
    mut rested: Local<f32>,
) {
    let dt = sim_dt(&time);
    let state = &mut *state;
    // A new battle: nothing built, everything parked.
    if state.phase == Phase::Lobby || state.war.vehicles.is_empty() {
        if state.war.vehicles.len() != motors.places.len() || !state.war.works.is_empty() || !state.war.funds.is_empty() {
            state.war = WarState::default();
            for place in &motors.places {
                let id = state.war.next_id();
                state.war.vehicles.push(place.vehicle(id));
            }
        }
        traces.clear();
        bursts.clear();
        return;
    }
    // Whoever has left takes nothing up again in somebody else's name.
    let here: Vec<u8> = players.iter().map(|(p, ..)| p.id).collect();
    state.war.funds.retain(|(id, _)| here.contains(id));
    state.war.deploy.retain(|(id, _)| here.contains(id));
    for work in state.war.works.iter_mut().filter(|w| w.owner != vehicle::EMPTY && !here.contains(&w.owner)) {
        work.owner = vehicle::EMPTY;
    }
    for (player, ..) in &players {
        // (Supplies are for battles: elsewhere there is nothing to spend them on.)
        if rules.battle && !state.war.funds.iter().any(|(p, _)| *p == player.id) {
            state.war.funds.push((player.id, START_FUNDS));
        }
    }

    let engineers: Vec<u8> = players.iter().filter(|(p, ..)| matches!(crate::player::perk(&content, p), Some(oz_core::content::PerkEffect::Engineer))).map(|(p, ..)| p.id).collect();

    // Going up.
    let mut finished = Vec::new();
    for work in &mut state.war.works {
        if work.built < 255
            && let Some(exact) = state.war.exact.iter_mut().find(|e| e.0 == work.id)
        {
            exact.2 += dt / work.kind.def().build * if engineers.contains(&work.owner) { 2.0 } else { 1.0 };
            work.built = (exact.2 * 255.0).min(255.0) as u8;
            if work.built == 255 {
                finished.push(*work);
            }
        }
    }
    for work in finished {
        fx.write(FxEvent::Sound { sfx: Sfx::Build, at: Some(work.at) });
        let kind = match work.kind {
            WorkKind::Nest => vehicle::Kind::Nest,
            WorkKind::FieldGun => vehicle::Kind::FieldGun,
            _ => continue,
        };
        let id = state.war.next_id();
        let mut gun = Vehicle::new(id, kind, work.team, work.at, work.yaw());
        gun.work = work.id;
        state.war.vehicles.push(gun);
    }

    // Coming down.
    let mut lost: Vec<(u16, u8)> = Vec::new();
    for t in traces.read() {
        // (Nor with a stray bullet; it still stops there.)
        let side = state.roster.iter().find(|r| r.id == t.by).map(|r| r.team);
        let hit = state.war.works.iter().flat_map(|w| w.boxes().map(|b| (w.id, b)))
            .filter_map(|(id, b)| b.ray(t.origin, t.dir, t.reach + 0.3).map(|(d, _)| (d, id)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((d, id)) = hit
            && d > t.reach - 0.6
            && state.war.works.iter().any(|w| w.id == id && Some(w.team) != side)
            && state.war.wreck(id, t.damage * CHIP)
        {
            lost.push((id, t.by));
        }
    }
    for b in bursts.read() {
        for i in 0..state.war.works.len() {
            let work = state.war.works[i];
            // Nobody wrecks their own side's works with a stray grenade.
            if work.team == b.team {
                continue;
            }
            // Nor drives over one of their own guns with somebody at it.
            if b.team == RAM && state.war.vehicles.iter().any(|v| v.work == work.id && v.crewed()) && state.roster.iter().any(|r| r.id == b.by && r.team == work.team) {
                continue;
            }
            let gap = work.boxes().map(|x| (x.closest(b.at) - b.at).length()).fold(work.at.distance(b.at) - 1.0, f32::min).max(0.0);
            if gap < b.radius && state.war.wreck(work.id, b.damage * 1.6 * (1.0 - 0.7 * gap / b.radius)) {
                lost.push((work.id, b.by));
            }
        }
    }
    for v in state.war.vehicles.iter().filter(|v| v.hp <= 0.0 && v.work != 0) {
        lost.push((v.work, 255));
    }
    for (id, by) in lost {
        let Some(i) = state.war.works.iter().position(|w| w.id == id) else { continue };
        let work = state.war.works.remove(i);
        state.war.exact.retain(|e| e.0 != id);
        fx.write(FxEvent::StructureLost { at: work.at + Vec3::Y * 0.6 });
        fx.write(FxEvent::Sound { sfx: Sfx::Debris, at: Some(work.at) });
        // Its gun goes with it.
        for v in state.war.vehicles.iter_mut().filter(|v| v.work == id) {
            if v.hp > 0.0 && by != vehicle::EMPTY {
                v.hurt_by = by;
            }
            v.hp = 0.0;
        }
        let from = state.roster.iter().find(|r| r.id == by).map(|r| r.team);
        if from.is_some_and(|t| t != work.team) {
            state.war.earn(by, work.kind.def().cost / 3);
            fx.write(FxEvent::HitMarker { player: by, kill: true, head: false });
        }
        if work.kind == WorkKind::Garrison {
            for r in state.roster.iter().filter(|r| r.team == work.team && !r.bot) {
                fx.write(FxEvent::tell(r.id, "WE LOST A GARRISON"));
            }
        }
    }

    // Wire cuts; crates mend and restock, a little at a time.
    *rested += dt;
    let tick = *rested >= 0.5;
    if tick {
        *rested = 0.0;
    }
    // Engineers mend whatever of ours they ride in or stand beside.
    if tick {
        for (player, health, transform, ..) in players.iter().filter(|(p, h, ..)| h.alive() && engineers.contains(&p.id)) {
            let _ = health;
            for v in state.war.vehicles.iter_mut().filter(|v| v.team == player.team && v.hp > 0.0 && (v.seats.contains(&player.id) || v.pos.distance(transform.translation) < 6.0)) {
                v.hp = (v.hp + 5.0).min(v.spec().hp);
            }
        }
    }
    for (mut player, mut health, transform, mut arsenal, _) in &mut players {
        let at = transform.translation;
        if !health.alive() || state.war.seat(player.id).is_some() {
            continue;
        }
        if let Some(wire) = state.war.in_wire(at).filter(|w| w.team != player.team).copied() {
            let by = state.roster.iter().find(|r| r.id == wire.owner && r.team == wire.team).map(|r| (r.name.clone(), r.team, r.id));
            if tick {
                crate::player::damage_player(&mut health, &mut player, 5.0, by.as_ref().map(|(n, t, i)| (n.as_str(), *t, *i)), state, &mut fx);
            }
            continue;
        }
        if tick && state.war.works.iter().any(|w| w.kind == WorkKind::Crate && w.ready() && w.team == player.team && w.at.distance(at) < CRATE_REACH) {
            health.hp = (health.hp + 9.0).min(health.max);
            for (weapon, def) in arsenal.weapons.iter_mut().zip(&content.weapons) {
                if weapon.owned && weapon.reserve < def.reserve {
                    weapon.reserve = (weapon.reserve + def.reserve.div_ceil(12)).min(def.reserve);
                }
            }
        }
    }

    // Pay: kills (read before the roster takes them), captures, ground held.
    let front = |at: Vec3| state.obj.points.iter().any(|p| p.at.distance(at) < p.radius * 2.0);
    let near: Vec<(u8, bool)> = players.iter().map(|(p, _, t, ..)| (p.id, front(t.translation))).collect();
    for id in state.credits.iter().chain(&state.support_credits).copied().collect::<Vec<_>>() {
        let extra = near.iter().any(|(p, close)| *p == id && *close);
        state.war.earn(id, KILL_PAY + if extra { 10 } else { 0 });
    }
    let owners: Vec<u8> = state.obj.points.iter().map(|p| p.owner).collect();
    if state.war.owners.len() == owners.len() {
        for (i, (was, now)) in state.war.owners.clone().into_iter().zip(&owners).enumerate() {
            if was != *now && *now != NEUTRAL {
                let point = state.obj.points[i];
                for (player, health, transform, ..) in &players {
                    if health.alive() && player.team == *now && point.holds(transform.translation) {
                        state.war.earn(player.id, CAPTURE_PAY);
                    }
                }
            }
        }
    }
    state.war.owners = owners;
    if state.phase == Phase::Live {
        state.war.income += dt;
        if state.war.income >= INCOME_EVERY {
            state.war.income -= INCOME_EVERY;
            for (player, ..) in &players {
                let held = state.obj.points.iter().filter(|p| p.owner == player.team).count() as u16;
                state.war.earn(player.id, INCOME * (1 + held));
            }
        }
    }
}

/// How many of the map's own boxes come before the works in [`Statics`].
#[derive(Default)]
pub struct Raised {
    /// The world as this left it. Any other is a new one.
    world: Option<std::sync::Arc<oz_core::collide::StaticWorld>>,
    base: Option<usize>,
    works: Vec<(u16, bool)>,
}

/// Every machine: the works are part of the solid world, for walking on, hiding behind and
/// vaulting over like any wall; and (where there is one) of the bots' map of it.
pub fn sync_works(state: Res<MatchState>, mut statics: ResMut<Statics>, nav: Option<ResMut<Nav>>, mut raised: Local<Raised>) {
    // Another match brings another world, laid over the last one, which `is_added` says nothing of:
    // its walls past the old count would all be thrown away.
    if raised.world.as_ref().is_none_or(|w| !std::sync::Arc::ptr_eq(w, &statics.0)) {
        *raised = Raised { world: Some(statics.0.clone()), ..default() };
    }
    // Solid from about waist height up in its rise, so nobody is caught as it appears.
    let now: Vec<(u16, bool)> = state.war.works.iter().map(|w| (w.id, w.built > 70)).collect();
    if raised.works == now {
        return;
    }
    let base = *raised.base.get_or_insert(statics.0.len());
    raised.works = now;
    raised.world = None; // (Or it would be copied to be changed.)
    let world = std::sync::Arc::make_mut(&mut statics.0);
    world.truncate(base);
    let mut all = Vec::new();
    for work in state.war.works.iter().filter(|w| w.built > 70) {
        for b in work.boxes() {
            let material = if work.kind == WorkKind::TankTrap { Material::Armored } else { Material::Masonry };
            world.add_surface(b, material);
            all.push(b);
        }
        if work.kind == WorkKind::FieldGun {
            all.push(Aabb::new(work.at + Vec3::Y * 0.6, Vec3::new(1.3, 0.8, 1.5)).turned(work.yaw()));
        }
    }
    raised.world = Some(statics.0.clone());
    if let Some(mut nav) = nav {
        nav.shut_off(all);
    }
}

/// Keeps [`Blasts`] (what breaks doors and crates) told of tanks shouldering through things.
pub fn crush(state: Res<MatchState>, mut blasts: ResMut<Blasts>, mut since: Local<f32>, time: Res<Time>) {
    *since += sim_dt(&time);
    if *since < 0.15 {
        return;
    }
    *since = 0.0;
    for v in state.war.vehicles.iter().filter(|v| v.kind == vehicle::Kind::Tank && v.hp > 0.0 && v.crewed() && v.ramming != 0.0) {
        blasts.0.push((v.pos + v.forward() * (v.spec().half.z + 0.6) * v.ramming.signum() + Vec3::Y * 0.8, 1.7));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// A battle, and after it another on a map with more in it: none of that may go missing.
    #[test]
    fn the_next_battle_keeps_all_its_walls() {
        let world = |many: usize| {
            let mut w = oz_core::collide::StaticWorld::new(100.0);
            (0..many).for_each(|n| w.add(Aabb::new(Vec3::new(n as f32 * 3.0 - 60.0, 1.0, 0.0), Vec3::ONE)));
            Statics(Arc::new(w))
        };
        let work = Work { id: 1, kind: WorkKind::Crate, team: 0, owner: 0, at: Vec3::new(0.0, 0.0, 20.0), turn: 0, hp: 255, built: 100 };
        let mut app = App::new();
        app.insert_resource(world(10)).insert_resource(MatchState::default()).add_systems(Update, sync_works);
        app.world_mut().resource_mut::<MatchState>().war.works.push(work);
        app.update();
        let own = work.boxes().count();
        assert_eq!(app.world().resource::<Statics>().0.len(), 10 + own);
        for (many, works) in [(30, 0), (20, 1), (40, 1)] {
            app.insert_resource(world(many)).insert_resource(MatchState::default());
            for _ in 0..works {
                app.world_mut().resource_mut::<MatchState>().war.works.push(work);
            }
            app.update();
            app.update();
            assert_eq!(app.world().resource::<Statics>().0.len(), many + works * own, "{many} walls and {works} works");
        }
    }
}
