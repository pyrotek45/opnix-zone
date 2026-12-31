//! Vehicles: jeeps, tanks and troop carriers, and the guns that never move.
//!
//! The host drives them from their crews' ordinary [`PlayerInput`] (forward and back, steer,
//! aim, fire); the whole set travels in [`super::WarState`]. Every machine keeps one
//! [`VehicleBody`] entity per vehicle, moved smoothly and solid to everything else. The guest
//! at the wheel runs the same driving code on its own copy and is eased towards the host's, so
//! steering answers at once.

use oz_core::synth::Voice;
use crate::{
    breakables::Trace,
    combat::{Burst, Impact, Projectile, Solid, blast_players, ray_sphere, spawn_projectile},
    lagcomp::{LagHistory, ViewTime},
    net::{NetIds, Remote},
    player::{Health, LocalPlayer, Mover, Player, PlayerInput, buttons, damage_player, ground_under, part, stance},
    session::{Content, Map, MatchEntity, Statics},
    sim_dt,
    state::{FxEvent, MatchState, NetRole, Phase, SimRng},
};
use bevy::prelude::*;
use oz_core::{
    collide::{Aabb, StaticWorld, turned},
    content::ShotLook,
    model::Paint,
    synth::Sfx,
    worldgen::{World as GameMap, battlefield::VehicleKind},
};
use serde::{Deserialize, Serialize};
use std::f32::consts::FRAC_PI_2;
use super::air::{Air, Stick, attitude as bank, fixed_aim};

/// Nobody in the seat.
pub const EMPTY: u8 = 255;
pub const SEATS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Kind {
    Jeep,
    Tank,
    Carrier,
    Nest,
    FieldGun,
    /// A small open helicopter: a pilot with miniguns, three riding along.
    Scout,
    /// A gunship: rockets for the pilot, an autocannon under the chin for the gunner.
    Gunship,
    /// A big one: a gun at each door and five more seats.
    Transport,
    /// A jump jet.
    Jet,
}

impl From<VehicleKind> for Kind {
    fn from(kind: VehicleKind) -> Self {
        match kind {
            VehicleKind::Jeep => Kind::Jeep,
            VehicleKind::Tank => Kind::Tank,
            VehicleKind::Carrier => Kind::Carrier,
            VehicleKind::Scout => Kind::Scout,
            VehicleKind::Gunship => Kind::Gunship,
            VehicleKind::Transport => Kind::Transport,
            VehicleKind::Jet => Kind::Jet,
        }
    }
}

/// What a seat fires.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gun {
    /// Nothing at all.
    None,
    /// The rider's own weapon.
    Own,
    MachineGun,
    Autocannon,
    /// A shell: damage, seconds to load.
    Cannon(f32, f32),
    /// Fixed to point where the nose does: miniguns, rockets by the dozen, a jet's cannon (and
    /// its bombs, let go with the grenade key).
    Minigun,
    Rockets,
    Strafe,
}

impl Gun {
    pub fn fixed(self) -> bool {
        matches!(self, Gun::Minigun | Gun::Rockets | Gun::Strafe)
    }

    /// How many it fires before it has to be loaded again, and how long that takes.
    pub fn magazine(self) -> Option<(u8, f32)> {
        match self {
            Gun::Rockets => Some((14, 6.0)),
            // (The bombs.)
            Gun::Strafe => Some((2, 9.0)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Seat {
    /// The sitter's feet, from the middle of the vehicle's foot (x right, -z ahead).
    pub at: Vec3,
    /// Behind armour: out of sight, and nothing small gets in.
    pub shut: bool,
    pub gun: Gun,
    /// Where that gun's barrel ends, turned with it: (from the pivot) and the pivot itself.
    pub muzzle: Vec3,
    pub pivot: Vec3,
    pub name: &'static str,
}

pub struct Spec {
    pub name: &'static str,
    pub half: Vec3,
    pub hp: f32,
    pub speed: f32,
    pub reverse: f32,
    pub accel: f32,
    /// Radians a second at the wheel.
    pub turn: f32,
    /// Turns on the spot.
    pub tracks: bool,
    /// What gets through of a bullet.
    pub armour: f32,
    /// Which seat swings the turret, and how fast (radians a second).
    pub turret: usize,
    pub swing: f32,
    /// Lowest and highest the gun points.
    pub elevation: (f32, f32),
    pub seats: &'static [Seat],
    /// Seconds until a lost one is replaced.
    pub replace: f32,
    /// Supplies for destroying one.
    pub bounty: u16,
    /// For what flies.
    pub air: Option<super::air::Air>,
}

const fn seat(x: f32, y: f32, z: f32, shut: bool, gun: Gun, name: &'static str) -> Seat {
    Seat { at: Vec3::new(x, y, z), shut, gun, muzzle: Vec3::ZERO, pivot: Vec3::ZERO, name }
}

const fn gunner(at: Vec3, shut: bool, gun: Gun, pivot: Vec3, muzzle: Vec3, name: &'static str) -> Seat {
    Seat { at, shut, gun, muzzle, pivot, name }
}

static SPECS: [Spec; 9] = [
    Spec {
        name: "JEEP", half: Vec3::new(1.0, 0.55, 2.0), hp: 320.0, speed: 18.0, reverse: 6.0, accel: 9.0, turn: 1.7, tracks: false, armour: 0.25,
        turret: 1, swing: 7.0, elevation: (-0.5, 0.9),
        seats: &[
            seat(-0.42, 0.42, -0.1, false, Gun::None, "DRIVER"),
            gunner(Vec3::new(0.0, 0.72, 1.6), false, Gun::MachineGun, Vec3::new(0.0, 2.05, 0.95), Vec3::new(0.0, 0.05, -1.25), "GUNNER"),
            seat(0.42, 0.42, -0.1, false, Gun::Own, "PASSENGER"),
        ],
        replace: 25.0, bounty: 50, air: None,
    },
    Spec {
        name: "TANK", half: Vec3::new(1.65, 1.0, 3.1), hp: 620.0, speed: 9.5, reverse: 5.0, accel: 4.5, turn: 0.95, tracks: true, armour: 0.0,
        turret: 0, swing: 1.5, elevation: (-0.16, 0.42),
        seats: &[
            gunner(Vec3::new(0.0, 0.3, 0.2), true, Gun::Cannon(330.0, 3.4), Vec3::new(0.0, 2.1, 0.1), Vec3::new(0.0, 0.0, -4.6), "COMMANDER"),
            gunner(Vec3::new(0.5, 0.4, 0.8), true, Gun::MachineGun, Vec3::new(0.55, 2.95, 0.5), Vec3::new(0.0, 0.0, -1.2), "MACHINE GUNNER"),
        ],
        replace: 80.0, bounty: 120, air: None,
    },
    Spec {
        name: "TROOP CARRIER", half: Vec3::new(1.45, 1.05, 3.0), hp: 460.0, speed: 14.0, reverse: 5.0, accel: 6.0, turn: 1.15, tracks: false, armour: 0.05,
        turret: 1, swing: 3.4, elevation: (-0.3, 0.7),
        seats: &[
            seat(-0.5, 0.4, -1.6, true, Gun::None, "DRIVER"),
            gunner(Vec3::new(0.0, 0.5, 0.0), true, Gun::Autocannon, Vec3::new(0.0, 2.5, -0.1), Vec3::new(0.0, 0.0, -1.9), "GUNNER"),
            seat(-0.7, 0.4, 0.9, true, Gun::None, "PASSENGER"),
            seat(0.7, 0.4, 0.9, true, Gun::None, "PASSENGER"),
            seat(-0.7, 0.4, 1.9, true, Gun::None, "PASSENGER"),
            seat(0.7, 0.4, 1.9, true, Gun::None, "PASSENGER"),
        ],
        replace: 50.0, bounty: 80, air: None,
    },
    Spec {
        name: "MACHINE GUN", half: Vec3::new(0.3, 0.45, 0.3), hp: 260.0, speed: 0.0, reverse: 0.0, accel: 0.0, turn: 0.0, tracks: false, armour: 0.12,
        turret: 0, swing: 7.0, elevation: (-0.45, 0.8),
        seats: &[gunner(Vec3::new(0.0, 0.0, 0.48), false, Gun::MachineGun, Vec3::new(0.0, 1.32, -0.25), Vec3::new(0.0, 0.05, -1.25), "GUNNER")],
        replace: 0.0, bounty: 20, air: None,
    },
    Spec {
        name: "FIELD GUN", half: Vec3::new(1.2, 0.7, 1.0), hp: 340.0, speed: 0.0, reverse: 0.0, accel: 0.0, turn: 0.0, tracks: false, armour: 0.12,
        turret: 0, swing: 0.9, elevation: (-0.18, 0.45),
        seats: &[gunner(Vec3::new(-0.6, 0.0, 0.72), false, Gun::Cannon(260.0, 2.8), Vec3::new(0.0, 1.1, 0.0), Vec3::new(0.0, 0.0, -3.0), "GUNNER")],
        replace: 0.0, bounty: 40, air: None,
    },
    Spec {
        name: "SCOUT HELICOPTER", half: Vec3::new(0.95, 1.05, 2.0), hp: 300.0, speed: 33.0, reverse: 14.0, accel: 13.0, turn: 1.9, tracks: false, armour: 0.3,
        turret: 0, swing: 9.0, elevation: (-0.9, 0.6),
        seats: &[
            gunner(Vec3::new(-0.34, 0.54, -0.75), false, Gun::Minigun, Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.0, 0.0, -2.2), "PILOT"),
            seat(0.34, 0.54, -0.75, false, Gun::Own, "CO-PILOT"),
            seat(-0.92, 0.2, 0.3, false, Gun::Own, "LEFT BENCH"),
            seat(0.92, 0.2, 0.3, false, Gun::Own, "RIGHT BENCH"),
        ],
        replace: 45.0, bounty: 80,
        air: Some(Air { climb: 11.0, slide: 15.0, span: 4.2, high: 2.65, jet: false }),
    },
    Spec {
        name: "ATTACK HELICOPTER", half: Vec3::new(0.95, 1.35, 3.0), hp: 520.0, speed: 27.0, reverse: 11.0, accel: 9.5, turn: 1.45, tracks: false, armour: 0.12,
        turret: 1, swing: 3.6, elevation: (-1.1, 0.25),
        seats: &[
            gunner(Vec3::new(0.0, 0.9, 0.1), true, Gun::Rockets, Vec3::new(0.0, 1.2, -0.2), Vec3::new(0.0, 0.0, -3.4), "PILOT"),
            gunner(Vec3::new(0.0, 0.6, -1.3), true, Gun::Autocannon, Vec3::new(0.0, 0.62, -2.35), Vec3::new(0.0, 0.0, -1.35), "GUNNER"),
        ],
        replace: 75.0, bounty: 120,
        air: Some(Air { climb: 9.0, slide: 12.0, span: 5.6, high: 3.45, jet: false }),
    },
    Spec {
        name: "TRANSPORT HELICOPTER", half: Vec3::new(1.35, 1.4, 3.9), hp: 640.0, speed: 26.0, reverse: 9.0, accel: 7.5, turn: 1.1, tracks: false, armour: 0.12,
        turret: 1, swing: 7.0, elevation: (-1.1, 0.5),
        seats: &[
            seat(-0.5, 0.85, -2.5, true, Gun::None, "PILOT"),
            gunner(Vec3::new(-0.72, 0.75, -1.05), false, Gun::MachineGun, Vec3::new(-1.38, 1.75, -1.05), Vec3::new(0.0, 0.05, -1.25), "LEFT GUNNER"),
            gunner(Vec3::new(0.72, 0.75, -1.05), false, Gun::MachineGun, Vec3::new(1.38, 1.75, -1.05), Vec3::new(0.0, 0.05, -1.25), "RIGHT GUNNER"),
            seat(-0.98, 0.34, 0.25, false, Gun::Own, "LEFT DOOR"),
            seat(0.98, 0.34, 0.25, false, Gun::Own, "RIGHT DOOR"),
            seat(-0.98, 0.34, 1.05, false, Gun::Own, "LEFT DOOR"),
            seat(0.98, 0.34, 1.05, false, Gun::Own, "RIGHT DOOR"),
            seat(0.5, 0.85, -2.5, true, Gun::None, "CO-PILOT"),
        ],
        replace: 70.0, bounty: 110,
        air: Some(Air { climb: 9.0, slide: 10.0, span: 6.6, high: 3.75, jet: false }),
    },
    Spec {
        name: "JET", half: Vec3::new(1.1, 1.1, 5.0), hp: 420.0, speed: 72.0, reverse: 0.0, accel: 17.0, turn: 1.2, tracks: false, armour: 0.2,
        turret: 0, swing: 9.0, elevation: (-1.1, 0.9),
        seats: &[gunner(Vec3::new(0.0, 1.0, -2.6), true, Gun::Strafe, Vec3::new(0.0, 1.1, -1.0), Vec3::new(0.0, 0.0, -4.8), "PILOT")],
        replace: 80.0, bounty: 140,
        air: Some(Air { climb: 9.0, slide: 9.0, span: 4.4, high: 1.35, jet: true }),
    },
];

impl Kind {
    pub fn spec(self) -> &'static Spec {
        &SPECS[self as usize]
    }

    pub fn flies(self) -> bool {
        self.spec().air.is_some()
    }

    /// The seat of a second gun with its own mount: on a tank's roof, at the other door.
    pub fn second_gun(self) -> Option<usize> {
        match self {
            Kind::Tank => Some(1),
            Kind::Transport => Some(2),
            _ => None,
        }
    }

    /// How far a seat's gun swings: the middle (from straight ahead) and how far either way.
    pub fn arc(self, seat: usize) -> Option<(f32, f32)> {
        match (self, seat) {
            (Kind::Transport, 1) => Some((FRAC_PI_2, 1.15)),
            (Kind::Transport, 2) => Some((-FRAC_PI_2, 1.15)),
            (Kind::Gunship, 1) => Some((0.0, 1.9)),
            _ => None,
        }
    }

    pub fn mobile(self) -> bool {
        !matches!(self, Kind::Nest | Kind::FieldGun)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vehicle {
    pub id: u16,
    pub kind: Kind,
    pub team: u8,
    /// The middle of its foot, on the ground.
    pub pos: Vec3,
    pub yaw: f32,
    pub speed: f32,
    /// Where its gun points: yaw (in the world) and pitch.
    pub turret: f32,
    pub pitch: f32,
    /// Below zero: gone, waiting to be replaced. Zero: a burning wreck.
    pub hp: f32,
    pub seats: [u8; SEATS],
    /// Shots its main gun has fired, for the recoil, and those of a second gun on the roof.
    pub shots: u8,
    pub roof_shots: u8,
    /// The work it belongs to (a nest, a field gun); 0 for one that drives.
    pub work: u16,
    /// 0..=1: how ready the big gun is (or how much is left of what it fires by the dozen).
    pub loaded: f32,
    /// Flying: metres a second, nose up and roll, off the ground, how far the rotor has run up.
    pub vel: Vec3,
    pub nose: Vec2,
    pub aloft: bool,
    pub power: f32,
    /// Seconds until it has flares again (see [`crate::homing`]).
    pub flares: f32,
    /// What flying into something has cost, not taken off yet.
    #[serde(skip)]
    pub crash: f32,
    #[serde(skip)]
    pub rounds: u8,
    #[serde(skip)]
    pub cooldown: [f32; SEATS],
    /// Seconds with nobody in it, burning down, or since it was lost.
    #[serde(skip)]
    pub idle: f32,
    #[serde(skip)]
    pub burning: f32,
    #[serde(skip)]
    pub calm: f32,
    /// Seconds more it counts as pushing at something: ahead (above zero) or behind (below).
    #[serde(skip)]
    pub ramming: f32,
    /// How long it has been struggling to get away from `stood`, and the last two places it had
    /// all the room it needed.
    #[serde(skip)]
    pub jam: f32,
    #[serde(skip)]
    pub stood: Vec3,
    #[serde(skip)]
    pub roomy: [Option<(Vec3, f32)>; 2],
    #[serde(skip)]
    pub fall: f32,
    #[serde(skip)]
    pub hurt_by: u8,
    #[serde(skip)]
    pub leaving: Vec<u8>,
    #[serde(skip)]
    pub home: Option<(Vec3, f32, u8)>,
    /// The objective it goes with: whoever holds that has it.
    #[serde(skip)]
    pub post: Option<u8>,
    /// Anybody's while nobody is in it: one parked for no team.
    #[serde(skip)]
    pub open: bool,
    /// Seconds from its end until another stands in its place.
    #[serde(skip)]
    pub again: f32,
}

impl Vehicle {
    /// Is there nothing about it that others have to be told of, since it was like `self`?
    pub(crate) fn looks_like(&self, now: &Vehicle) -> bool {
        let of = |v: &Vehicle| (v.id, v.kind, v.team, v.seats, v.shots, v.roof_shots, v.work, v.aloft);
        let how = |v: &Vehicle| ([v.pos, v.vel], v.nose, [v.yaw, v.speed, v.turret, v.pitch, v.hp, v.loaded, v.power, v.flares]);
        of(self) == of(now) && how(self) == how(now)
    }
}

pub fn ahead(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}

pub(super) fn wrap(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// How a vehicle standing at `pos` sits on the ground.
pub fn attitude(map: &GameMap, statics: &StaticWorld, half: Vec3, pos: Vec3, yaw: f32) -> Quat {
    let y = |x: f32, z: f32| {
        let p = pos.xz() + turned(Vec2::new(x, z), yaw);
        ground_under(map, statics, p.x, p.y, pos.y + STEP_UP).clamp(pos.y - 1.4, pos.y + 1.4)
    };
    let (front, back) = (y(0.0, -half.z * 0.8), y(0.0, half.z * 0.8));
    let (left, right) = (y(-half.x * 0.9, 0.0), y(half.x * 0.9, 0.0));
    let pitch = ((front - back) / (half.z * 1.6)).atan();
    let roll = ((right - left) / (half.x * 1.8)).atan();
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll)
}

/// What is under foot in the middle of a vehicle at `p`: the mean of its two axles, so it rides
/// over a ditch narrower than itself, but never lower than what is under its belly: on a crest
/// or half over the edge of a deck it does not sink into it.
fn ride(map: &GameMap, statics: &StaticWorld, spec: &Spec, p: Vec2, yaw: f32, near: f32) -> (f32, f32) {
    let y = |z: f32| {
        let q = p + turned(Vec2::new(0.0, z), yaw);
        ground_under(map, statics, q.x, q.y, near + STEP_UP)
    };
    let (front, back) = (y(-spec.half.z * 0.75), y(spec.half.z * 0.75));
    (((front + back) * 0.5).max(y(0.0)), (front - back) / (spec.half.z * 1.5))
}

/// How near its own spot a vehicle still counts as parked at its post (metres).
const AT_POST: f32 = 12.0;
/// How much of itself a vehicle standing in lava loses in a second.
const MELTING: f32 = 0.22;

/// The steepest anything drives up (rise over run).
const STEEPEST: f32 = 0.85;
/// ...and the tallest kerb.
const STEP_UP: f32 = 0.6;

/// How much of its true width a machine is taken to have: against what is built, and against
/// other machines and loose things.
type Squeeze = [f32; 2];

/// How much of a machine's width is solid: it brushes past things with the rest.
const SKIN: f32 = 0.92;

impl Vehicle {
    pub fn new(id: u16, kind: Kind, team: u8, pos: Vec3, yaw: f32) -> Self {
        Self {
            id, kind, team, pos, yaw, speed: 0.0, turret: yaw, pitch: 0.0, hp: kind.spec().hp, seats: [EMPTY; SEATS], shots: 0, roof_shots: 0, work: 0, loaded: 1.0, vel: Vec3::ZERO, nose: Vec2::ZERO, aloft: false, power: 0.0, flares: 0.0, crash: 0.0, rounds: kind.spec().seats[0].gun.magazine().map_or(0, |m| m.0),
            cooldown: [0.0; SEATS], idle: 0.0, burning: 0.0, calm: 99.0, ramming: 0.0, jam: 0.0, stood: pos, roomy: [Some((pos, yaw)), None], fall: 0.0, hurt_by: EMPTY, leaving: Vec::new(), home: Some((pos, yaw, team)), post: None, open: false, again: kind.spec().replace,
        }
    }

    /// The same one as new, back where it belongs.
    fn renewed(&self) -> Option<Self> {
        let (home, yaw, team) = self.home?;
        Some(Self { post: self.post, open: self.open, again: self.again, ..Self::new(self.id, self.kind, team, home, yaw) })
    }

    pub fn spec(&self) -> &'static Spec {
        self.kind.spec()
    }

    pub fn forward(&self) -> Vec3 {
        ahead(self.yaw)
    }

    pub fn crewed(&self) -> bool {
        self.seats.iter().any(|s| *s != EMPTY)
    }

    pub fn solid(&self) -> Aabb {
        let half = self.spec().half;
        Aabb::new(self.pos + Vec3::Y * half.y, half).turned(self.yaw)
    }

    /// Close enough to climb in?
    pub fn reachable(&self, feet: Vec3) -> bool {
        let gap = self.solid().closest(feet + Vec3::Y * 0.5).xz().distance(feet.xz());
        gap < 2.4 && (feet.y - self.pos.y).abs() < 2.5
    }

    /// The next free seat from `from` on, going round.
    pub fn free_seat(&self, from: usize) -> Option<usize> {
        let n = self.spec().seats.len();
        (0..n).map(|k| (from + k) % n).find(|s| self.seats[*s] == EMPTY)
    }

    /// The seat somebody standing at `feet` gets into: the wheel if nobody has it, else whatever
    /// is free nearest to them.
    pub fn seat_beside(&self, feet: Vec3) -> Option<usize> {
        if self.seats[0] == EMPTY {
            return Some(0);
        }
        let from = turned(feet.xz() - self.pos.xz(), -self.yaw);
        let seats = self.spec().seats;
        (0..seats.len()).filter(|s| self.seats[*s] == EMPTY).min_by(|a, b| seats[*a].at.xz().distance(from).total_cmp(&seats[*b].at.xz().distance(from)))
    }

    /// Its body as a row of circles, one in the very middle, close enough together that no post
    /// slips in between two of them.
    fn circles(spec: &Spec) -> impl Iterator<Item = f32> {
        let n = (spec.half.z / spec.half.x).ceil() as usize * 2 + 1;
        let reach = spec.half.z - spec.half.x;
        (0..n).map(move |k| -reach + 2.0 * reach * k as f32 / (n - 1) as f32)
    }

    /// Ground it could stand on at `p`: in the map, not out in the river, no step up too tall.
    fn footing(&self, map: &GameMap, statics: &StaticWorld, p: Vec2, yaw: f32, y: f32) -> bool {
        self.dry(map, statics, p, yaw, y) && self.level(map, statics, p, yaw, y)
    }

    /// In the map, and not out in the river.
    fn dry(&self, map: &GameMap, statics: &StaticWorld, p: Vec2, yaw: f32, y: f32) -> bool {
        let edge = map.recipe.half_extent - 15.0;
        Self::circles(self.spec()).all(|z| {
            let q = p + turned(Vec2::new(0.0, z), yaw);
            q.abs().max_element() < edge && map.height(q.x, q.y).max(statics.support(q.x, q.y, y + STEP_UP)) > map.water - 0.9
        })
    }

    /// No step up under it too tall to take.
    fn level(&self, map: &GameMap, statics: &StaticWorld, p: Vec2, yaw: f32, y: f32) -> bool {
        Self::circles(self.spec()).all(|z| {
            let q = p + turned(Vec2::new(0.0, z), yaw);
            ground_under(map, statics, q.x, q.y, y + STEP_UP) - y < 1.5
        })
    }

    /// Nothing solid in the way of its body there, taken as `squeeze` of its true width: for what
    /// is built, and for other machines and loose things. (One each, or being bumped by another
    /// machine would let it be pushed into a wall.)
    fn clear(&self, map: &GameMap, statics: &StaticWorld, others: &[Aabb], p: Vec2, yaw: f32, y: f32, squeeze: Squeeze) -> bool {
        let spec = self.spec();
        let wide = spec.half.x * SKIN * squeeze[0];
        // Up to its roof, or its riders' heads.
        let tall = (spec.half.y * 2.0).max(2.0);
        Self::circles(spec).all(|z| {
            let q = p + turned(Vec2::new(0.0, z), yaw);
            let ground = ground_under(map, statics, q.x, q.y, y + STEP_UP).max(y - 1.0);
            let feet = ground + 0.05;
            !statics.blocked(q.x, q.y, feet, ground.max(y) + tall - feet, wide)
        }) && self.apart(others, p, yaw, y, squeeze[1])
    }

    /// The part of [`Self::clear`] about other machines and loose things.
    fn apart(&self, others: &[Aabb], p: Vec2, yaw: f32, y: f32, squeeze: f32) -> bool {
        let spec = self.spec();
        let wide = spec.half.x * SKIN * squeeze;
        others.is_empty() || Self::circles(spec).all(|z| {
            let q = p + turned(Vec2::new(0.0, z), yaw);
            !others.iter().any(|b| b.touches(q.x, q.y, wide) && b.bottom() < y + 1.5 && b.top() > y + 0.5)
        })
    }

    /// Coming off an edge or a slope at `p` it drops: is there room for it down there as well?
    /// Up here it may still be over the top of what it would come down into.
    fn lands_clear(&self, map: &GameMap, statics: &StaticWorld, others: &[Aabb], p: Vec2, yaw: f32, squeeze: Squeeze) -> bool {
        /// A drop smaller than this changes nothing (metres).
        const DROP: f32 = 0.05;
        let (ground, _) = ride(map, statics, self.spec(), p, yaw, self.pos.y);
        ground > self.pos.y - DROP || self.clear(map, statics, others, p, yaw, ground, squeeze)
    }

    /// Could it stand there?
    pub(super) fn fits(&self, map: &GameMap, statics: &StaticWorld, others: &[Aabb], p: Vec2, yaw: f32, y: f32) -> bool {
        self.footing(map, statics, p, yaw, y) && self.clear(map, statics, others, p, yaw, y, [1.0; 2])
    }

    /// One step of driving. Runs on the host, and on the machine of the guest at the wheel.
    pub fn drive(&mut self, map: &GameMap, statics: &StaticWorld, others: &[Aabb], throttle: f32, steer: f32, brake: bool, dt: f32) {
        let spec = self.spec();
        self.ramming -= self.ramming.clamp(-dt, dt);
        let wade = if map.height(self.pos.x, self.pos.z) < map.water - 0.2 && self.pos.y < map.water { 0.45 } else { 1.0 };
        let wanted = if brake { 0.0 } else if throttle >= 0.0 { throttle * spec.speed * wade } else { throttle * spec.reverse * wade };
        // Which way it is pushing: a bounce does not count.
        let push = if throttle < 0.0 || throttle == 0.0 && self.speed < 0.0 { -1.0 } else { 1.0 };
        let turning_round = wanted * self.speed < 0.0;
        let rate = if brake || turning_round { spec.accel * 2.6 } else if throttle.abs() < 0.05 { spec.accel * 0.8 } else { spec.accel };
        self.speed += (wanted - self.speed).clamp(-rate * dt, rate * dt);
        // Wheels only turn a vehicle that rolls; tracks turn it anywhere. Backing up, the wheel
        // works the way it does in a car.
        // (Wedged, wheels still shuffle it round a little at a time.)
        let roll = if self.ramming != 0.0 && throttle.abs() > 0.1 { self.speed.abs().max(1.6) } else { self.speed.abs() };
        let grip = if spec.tracks { 1.0 - 0.35 * (self.speed.abs() / spec.speed) } else { (roll / 5.0).min(1.0) * (1.0 - 0.45 * (self.speed.abs() / spec.speed).min(1.0)) };
        let way = if self.speed < -0.3 && !spec.tracks { -1.0 } else { 1.0 };
        let yaw = self.yaw - steer.clamp(-1.0, 1.0) * way * spec.turn * grip * dt;
        // Overlapping something already (a fence it slid down against, a wall that has just gone
        // up): it may move, but never further in, and it is eased back out.
        const SQUEEZE: [f32; 6] = [1.0, 0.85, 0.7, 0.5, 0.3, 0.1];
        let tight = |v: &Self, p: Vec2| {
            let built = SQUEEZE.iter().position(|k| v.clear(map, statics, &[], p, v.yaw, v.pos.y, [*k; 2]));
            let loose = SQUEEZE.iter().position(|k| v.apart(others, p, v.yaw, v.pos.y, *k));
            [built, loose].map(|d| d.unwrap_or(SQUEEZE.len()))
        };
        let worst = |d: [usize; 2]| (d[0].max(d[1]), d[0] + d[1]);
        let mut depth = tight(self, self.pos.xz());
        if worst(depth).0 > 0 {
            let out = (0..8).map(|k| self.pos.xz() + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * (0.12 + 1.5 * dt)).map(|p| (tight(self, p), p)).min_by_key(|(d, _)| worst(*d));
            if let Some((less, p)) = out.filter(|(d, p)| worst(*d) < worst(depth) && d[0] <= depth[0] && self.footing(map, statics, *p, self.yaw, self.pos.y)) {
                (self.pos.x, self.pos.z) = (p.x, p.y);
                depth = less;
            }
        }
        // Struggling in a corner: it is let scrape by a little closer than it looks, and if even
        // that does not free it, it is put back where it last had room.
        if self.pos.distance(self.stood) > 2.5 {
            (self.stood, self.jam) = (self.pos, 0.0);
            let far = self.roomy[0].is_none_or(|(p, _)| p.distance(self.pos) > 5.0);
            if far && depth == [0, 0] && self.fall == 0.0 && self.footing(map, statics, self.pos.xz(), self.yaw, self.pos.y) {
                self.roomy = [Some((self.pos, self.yaw)), self.roomy[0]];
            }
        } else if throttle.abs() > 0.1 {
            self.jam += dt;
        }
        if self.jam > 9.0 {
            self.jam = 3.0;
            let free = |(p, yaw): (Vec3, f32)| p.distance(self.pos) > 2.5 && p.distance(self.pos) < 40.0 && self.clear(map, statics, others, p.xz(), yaw, p.y, [1.0; 2]);
            if let Some((p, yaw)) = self.roomy.into_iter().flatten().find(|spot| free(*spot)) {
                (self.pos, self.yaw, self.speed, self.jam) = (p, yaw, 0.0, 0.0);
                return;
            }
        }
        let squeeze = depth.map(|d| SQUEEZE.get(d).copied().unwrap_or(0.0).min(if self.jam > 3.0 { 0.72 } else { 1.0 }));
        // Somewhere it could not have driven to, it may drive out of. (One does not excuse the
        // other: off a steep bank is no way into the river.)
        let (sunk, steep) = (!self.dry(map, statics, self.pos.xz(), self.yaw, self.pos.y), !self.level(map, statics, self.pos.xz(), self.yaw, self.pos.y));
        let fits = |v: &Self, p: Vec2, yaw: f32| (sunk || v.dry(map, statics, p, yaw, v.pos.y)) && (steep || v.level(map, statics, p, yaw, v.pos.y)) && v.clear(map, statics, others, p, yaw, v.pos.y, squeeze) && v.lands_clear(map, statics, others, p, yaw, squeeze);
        // A turn that swings a corner into something edges over to make room for it.
        let give = 1.5 * dt;
        if yaw != self.yaw {
            let edge = [Vec2::ZERO, Vec2::new(give, 0.0), Vec2::new(-give, 0.0), Vec2::new(0.0, give), Vec2::new(0.0, -give)];
            if let Some(d) = edge.into_iter().map(|d| turned(d, yaw)).find(|d| fits(self, self.pos.xz() + *d, yaw)) {
                self.pos.x += d.x;
                self.pos.z += d.y;
                self.yaw = yaw.rem_euclid(std::f32::consts::TAU);
            } else if spec.tracks || self.speed.abs() > 2.0 {
                self.ramming = 0.2 * push;
            }
        }
        let step = ahead(self.yaw).xz() * self.speed * dt;
        let to = self.pos.xz() + step;
        let (ground, grade) = ride(map, statics, spec, to, self.yaw, self.pos.y);
        let climbing = grade * self.speed.signum();
        let hit = !fits(self, to, self.yaw);
        // A corner caught on something: it scrapes past if there is room beside it.
        let right = Vec2::new(self.yaw.cos(), -self.yaw.sin());
        let past = hit.then(|| [0.7, -0.7].map(|side| self.pos.xz() + step * 0.35 + right * side * step.length())).and_then(|spots| spots.into_iter().find(|p| fits(self, *p, self.yaw)));
        if let Some(p) = past {
            self.pos.x = p.x;
            self.pos.z = p.y;
            self.speed *= 1.0 - 2.5 * dt;
            self.ramming = 0.2 * push;
        } else if hit || climbing > STEEPEST {
            if hit && self.speed.abs() > 0.5 {
                self.ramming = 0.2 * push;
            }
            // Armour leans into it; anything lighter bounces off.
            self.speed *= match (hit, self.kind) {
                (true, Kind::Tank) => 0.35,
                (true, _) => -0.12,
                _ => 0.5,
            };
        } else {
            self.pos.x = to.x;
            self.pos.z = to.y;
            // Hills cost speed one way and give a little back the other.
            self.speed -= grade * self.speed.signum() * 3.2 * dt * f32::from(self.speed.abs() > 0.5);
        }
        let (ground, _) = if hit || climbing > STEEPEST { ride(map, statics, spec, self.pos.xz(), self.yaw, self.pos.y) } else { (ground, 0.0) };
        if self.pos.y > ground + 0.05 {
            self.fall += 15.0 * dt;
            self.pos.y = (self.pos.y - self.fall * dt).max(ground);
        } else {
            self.fall = 0.0;
            self.pos.y += (ground - self.pos.y) * (1.0 - (-dt * 16.0).exp());
        }
    }

    /// Swings the gun towards where its gunner looks.
    pub fn swing(&mut self, yaw: f32, pitch: f32, dt: f32) {
        let spec = self.spec();
        let step = spec.swing * dt;
        let yaw = match self.kind.arc(spec.turret) {
            // (Round the front, never through the tail.)
            Some((middle, reach)) => {
                let have = wrap(self.turret - self.yaw - middle).clamp(-reach, reach);
                self.turret = self.yaw + middle + have;
                self.turret + wrap(yaw - self.yaw - middle).clamp(-reach, reach) - have
            }
            None => self.turret + wrap(yaw - self.turret),
        };
        self.turret = (self.turret + (yaw - self.turret).clamp(-step, step)).rem_euclid(std::f32::consts::TAU);
        let pitch = pitch.clamp(spec.elevation.0, spec.elevation.1);
        self.pitch += (pitch - self.pitch).clamp(-step, step);
    }
}

/// A vehicle as this machine shows it, and as things bump into it: exact on the host, smoothed
/// on guests. The entity's [`Transform`] is the vehicle's foot and how it sits on the ground.
#[derive(Component, Clone, Copy, Debug)]
pub struct VehicleBody {
    pub id: u16,
    pub kind: Kind,
    pub team: u8,
    pub yaw: f32,
    pub speed: f32,
    pub turret: f32,
    pub pitch: f32,
    pub hp: f32,
    pub vel: Vec3,
    pub nose: Vec2,
    pub aloft: bool,
    pub power: f32,
    /// Guests: seconds since the host's word on it changed.
    age: f32,
    said: (Vec3, f32),
}

impl VehicleBody {
    pub fn seat(&self, transform: &Transform, seat: usize) -> Vec3 {
        let Some(seat) = self.kind.spec().seats.get(seat) else { return transform.translation };
        let mut at = seat.at;
        if !seat.shut && matches!(seat.gun, Gun::MachineGun | Gun::Cannon(..)) && !self.kind.flies() {
            // Standing behind a gun, and going round with it as it turns.
            let round = seat.pivot.xz() + turned(seat.at.xz() - seat.pivot.xz(), self.turret - self.yaw);
            (at.x, at.z) = (round.x, round.y);
        }
        transform.transform_point(at)
    }

    /// Where a seat's gun fires from, pointing along (yaw, pitch).
    pub fn muzzle(&self, transform: &Transform, seat: usize, yaw: f32, pitch: f32) -> Vec3 {
        let Some(seat) = self.kind.spec().seats.get(seat) else { return transform.translation };
        // The cupola gun rides round on the turret.
        let pivot = if self.kind == Kind::Tank && seat.gun == Gun::MachineGun { Quat::from_rotation_y(self.turret - self.yaw) * seat.pivot } else { seat.pivot };
        transform.transform_point(pivot) + Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * seat.muzzle
    }
}

/// Does this seat look at its vehicle from behind and above it?
pub fn chase(kind: Kind, seat: usize) -> bool {
    kind.mobile() && kind.spec().seats.get(seat).is_some_and(|s| s.shut || seat == 0)
}

/// Where a crew member looks from: over the vehicle from behind for those inside or at the
/// wheel, else from their own eyes. Shared with the host, so that a shot goes where the
/// crosshair was.
pub fn viewpoint(map: &GameMap, statics: &StaticWorld, body: &VehicleBody, transform: &Transform, seat: usize, yaw: f32, pitch: f32) -> Vec3 {
    if !chase(body.kind, seat) {
        // Behind the sights of a mounted machine gun, wherever it is swung.
        if let Some(gun) = body.kind.spec().seats.get(seat).filter(|s| s.gun == Gun::MachineGun) {
            return transform.transform_point(gun.pivot) + Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::new(0.0, 0.29, 0.66);
        }
        // Over the shield of a field gun.
        if let Some(gun) = body.kind.spec().seats.get(seat).filter(|s| matches!(s.gun, Gun::Cannon(..))) {
            return transform.transform_point(gun.pivot) + Quat::from_rotation_y(yaw) * Vec3::new(-0.3, 0.86, 0.95);
        }
        return body.seat(transform, seat) + Vec3::Y * if body.kind.mobile() && body.kind.spec().seats[seat].gun == Gun::Own { 1.25 } else { crate::player::EYE };
    }
    let spec = body.kind.spec();
    let pivot = transform.translation + Vec3::Y * (spec.half.y * 2.0 + 1.5);
    let back = Quat::from_euler(EulerRot::YXZ, yaw, pitch.clamp(-1.1, 0.6), 0.0) * Vec3::new(0.0, 0.06, 1.0).normalize();
    // (Further back the faster it flies.)
    let far = spec.half.z * 2.0 + if spec.air.is_some() { 5.0 + 3.0 * (body.speed.abs() / 60.0).min(1.0) } else { 2.4 };
    let clear = statics.raycast(pivot, back, far + 0.4).map_or(far, |(d, _)| (d - 0.4).max(0.5)).min(far);
    let clear = (map.raycast(pivot, back, clear + 0.4) - 0.4).clamp(0.5, clear);
    let at = pivot + back * clear;
    Vec3::new(at.x, at.y.max(map.height(at.x, at.z) + 0.4), at.z)
}

/// Everything loose a vehicle bumps into.
pub type Loose = Or<(With<crate::breakables::Door>, With<crate::breakables::ClutterPiece>)>;

/// Every machine: vehicles move, their bodies follow, and their crews go with them.
#[allow(clippy::too_many_arguments)]
pub fn drive_vehicles(
    time: Res<Time>,
    role: Res<NetRole>,
    (map, statics): (Res<Map>, Res<Statics>),
    mut state: ResMut<MatchState>,
    mut commands: Commands,
    mut bodies: Query<(Entity, &mut VehicleBody, &mut Transform, &mut Solid), Without<Player>>,
    mut players: Query<(&mut Player, &Health, &mut Transform, &mut PlayerInput, Option<&mut Mover>, Option<&mut Remote>, Has<LocalPlayer>, Has<crate::bots::Bot>)>,
    loose: crate::around::Solids<(Loose, Without<VehicleBody>, Without<Player>)>,
) {
    let dt = sim_dt(&time);
    let host = *role != NetRole::Client;
    let state = state.bypass_change_detection();
    let inputs: Vec<(u8, PlayerInput, bool)> = players.iter().map(|(p, h, _, i, _, _, local, _)| (p.id, if h.alive() { *i } else { PlayerInput { yaw: i.yaw, ..default() } }, local)).collect();
    let input = |id: u8| inputs.iter().find(|(p, ..)| *p == id).map(|(_, i, local)| (i, *local));
    let moving: Vec<usize> = (0..state.war.vehicles.len()).filter(|i| state.war.vehicles[*i].hp > 0.0 || state.war.vehicles[*i].hp == 0.0 && state.war.vehicles[*i].aloft).collect();
    let around = |vehicles: &[Vehicle], i: usize| -> Vec<Aabb> {
        let me = &vehicles[i];
        let reach = me.spec().half.z + 4.0;
        let mut out: Vec<Aabb> = vehicles.iter().enumerate().filter(|(k, v)| *k != i && v.hp >= 0.0 && v.pos.distance(me.pos) < reach + v.spec().half.z).map(|(_, v)| v.solid()).collect();
        out.extend(loose.near(me.pos.xz(), reach + 3.0).filter(|b| b.center.xz().distance(me.pos.xz()) < reach + 3.0));
        out
    };
    if host && !state.paused {
        for i in moving {
            let others = if state.war.vehicles[i].kind.mobile() && (state.war.vehicles[i].aloft || state.war.vehicles[i].seats[0] != EMPTY || state.war.vehicles[i].speed != 0.0) { around(&state.war.vehicles, i) } else { Vec::new() };
            let v = &mut state.war.vehicles[i];
            let driver = input(v.seats[0]).map(|(i, _)| *i);
            if v.kind.flies() {
                if driver.is_some() || v.aloft || v.power > 0.0 {
                    v.fly(&map, &statics, &others, driver.as_ref().map(Stick::from_input), dt);
                }
                // (Its fixed guns point where it does.)
                if v.spec().turret == 0 {
                    (v.turret, v.pitch) = (v.yaw, v.nose.x);
                }
            } else if v.kind.mobile() && (driver.is_some() || v.speed.abs() > 0.05 || v.fall > 0.0) {
                let (throttle, steer, brake) = driver.map_or((0.0, 0.0, true), |i| (i.movement.y, i.movement.x, i.held(buttons::JUMP)));
                v.drive(&map, &statics, &others, throttle, steer, brake, dt);
                if driver.is_none() && v.speed.abs() < 0.1 {
                    v.speed = 0.0;
                }
            }
            if let Some((gunner, _)) = input(v.seats[v.spec().turret]).filter(|_| !v.spec().seats[v.spec().turret].gun.fixed()) {
                v.swing(gunner.yaw, gunner.pitch, dt);
            }
        }
    }

    // One body for each vehicle there is.
    let mut seen: Vec<u16> = Vec::with_capacity(state.war.vehicles.len());
    for (entity, mut body, mut transform, mut solid) in &mut bodies {
        let Some(i) = state.war.vehicles.iter().position(|v| v.id == body.id && v.kind == body.kind && v.hp >= 0.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        seen.push(body.id);
        let v = &state.war.vehicles[i];
        body.hp = v.hp;
        body.team = v.team;
        body.aloft = v.aloft;
        if host {
            (body.yaw, body.speed, body.turret, body.pitch) = (v.yaw, v.speed, v.turret, v.pitch);
            (body.vel, body.nose, body.power) = (v.vel, v.nose, v.power);
            transform.translation = v.pos;
        } else {
            body.age = if body.said == (v.pos, v.yaw) { body.age + dt } else { 0.0 };
            body.said = (v.pos, v.yaw);
            // Where it is by now, at the speed it had.
            let going = if v.kind.flies() { v.vel } else { v.forward() * v.speed };
            let target = v.pos + going * (body.age + 0.05).min(0.3);
            let mine = input(v.seats[0]).filter(|(_, local)| *local && v.kind.mobile());
            let ease = if let Some((wheel, _)) = mine {
                let mut copy = Vehicle { pos: transform.translation, yaw: body.yaw, speed: body.speed, turret: body.turret, pitch: body.pitch, ..v.clone() };
                let near = around(&state.war.vehicles, i);
                if v.kind.flies() {
                    (copy.vel, copy.nose) = (body.vel, body.nose);
                    copy.fly(&map, &statics, &near, Some(Stick::from_input(wheel)), dt);
                    (body.vel, body.nose, body.power) = (copy.vel, copy.nose, copy.power);
                } else {
                    copy.drive(&map, &statics, &near, wheel.movement.y, wheel.movement.x, wheel.held(buttons::JUMP), dt);
                }
                (transform.translation, body.yaw, body.speed) = (copy.pos, copy.yaw, copy.speed);
                2.2
            } else {
                body.speed = v.speed;
                (body.vel, body.power) = (v.vel, v.power);
                body.nose = body.nose.lerp(v.nose, 1.0 - (-dt * 10.0).exp());
                12.0
            };
            let k = if transform.translation.distance(target) > if v.kind == Kind::Jet { 30.0 } else { 7.0 } { 1.0 } else { 1.0 - (-dt * ease).exp() };
            transform.translation = transform.translation.lerp(target, k);
            body.yaw += wrap(v.yaw - body.yaw) * k;
            // The gun this machine points answers at once too.
            match input(v.seats[v.spec().turret]).filter(|(_, local)| *local) {
                Some(_) if v.spec().seats[v.spec().turret].gun.fixed() => (body.turret, body.pitch) = (body.yaw, body.nose.x),
                Some((gunner, _)) => {
                    let mut copy = Vehicle { yaw: body.yaw, turret: body.turret, pitch: body.pitch, ..v.clone() };
                    copy.swing(gunner.yaw, gunner.pitch, dt);
                    (body.turret, body.pitch) = (copy.turret, copy.pitch);
                }
                None => {
                    let k = 1.0 - (-dt * 14.0).exp();
                    body.turret += wrap(v.turret - body.turret) * k;
                    body.pitch += (v.pitch - body.pitch) * k;
                }
            }
        }
        let sits = if body.aloft { bank(body.yaw, body.nose) } else { attitude(&map, &statics, v.spec().half, transform.translation, body.yaw) };
        transform.rotation = if body.aloft {
            // (Already smooth; just the moment of leaving or touching the ground is eased.)
            transform.rotation.slerp(sits, 1.0 - (-dt * 22.0).exp())
        } else if v.kind.mobile() { transform.rotation.slerp(sits, 1.0 - (-dt * 10.0).exp()) } else { Quat::from_rotation_y(body.yaw) };
        // (Yaw exactly: only the tilt is eased.)
        if v.kind.mobile() {
            let have = transform.rotation.to_euler(EulerRot::YXZ);
            transform.rotation = Quat::from_euler(EulerRot::YXZ, body.yaw, have.1, have.2);
        }
        if solid.yaw != body.yaw {
            solid.yaw = body.yaw;
        }
    }
    for v in state.war.vehicles.iter().filter(|v| v.hp >= 0.0 && !seen.contains(&v.id)) {
        let sits = attitude(&map, &statics, v.spec().half, v.pos, v.yaw);
        commands.spawn((
            MatchEntity,
            VehicleBody { id: v.id, kind: v.kind, team: v.team, yaw: v.yaw, speed: v.speed, turret: v.turret, pitch: v.pitch, hp: v.hp, vel: v.vel, nose: v.nose, aloft: v.aloft, power: v.power, age: 0.0, said: (v.pos, v.yaw) },
            Solid { half: v.spec().half, yaw: v.yaw },
            Transform::from_translation(v.pos).with_rotation(sits),
        ));
    }

    // The crews.
    for (mut player, health, mut transform, mut input, mover, remote, local, bot) in &mut players {
        let Some((v, seat)) = state.war.seat(player.id) else {
            // On foot: pushed out of the way of whatever drives into them.
            if health.alive() && (local || bot) {
                let feet = transform.translation;
                for v in state.war.vehicles.iter().filter(|v| v.hp >= 0.0 && v.pos.distance_squared(feet) < 36.0) {
                    let b = v.solid();
                    if !b.touches(feet.x, feet.z, 0.32) || feet.y > b.top() - 0.1 || feet.y + 1.7 < b.bottom() {
                        continue;
                    }
                    let local = turned(feet.xz() - b.center.xz(), -b.yaw);
                    let room = b.half.xz() + 0.36 - local.abs();
                    let out = if room.x < room.y { Vec2::new(room.x.max(0.0) * local.x.signum(), 0.0) } else { Vec2::new(0.0, room.y.max(0.0) * local.y.signum()) };
                    let shove = turned(out, b.yaw).clamp_length_max(14.0 * dt);
                    let to = feet.xz() + shove;
                    if !statics.blocked(to.x, to.y, feet.y + 0.1, 1.2, 0.25) {
                        transform.translation.x = to.x;
                        transform.translation.z = to.y;
                    }
                }
            }
            continue;
        };
        let Some((_, body, place, _)) = bodies.iter().find(|(_, b, ..)| b.id == v.id) else { continue };
        let at = body.seat(place, seat);
        transform.translation = at;
        transform.rotation = Quat::from_rotation_y(input.yaw);
        input.stance = stance::STAND;
        input.lean = 0;
        input.cover = 0;
        if let Some(mut mover) = mover {
            mover.speed = 0.0;
            mover.vertical = 0.0;
            mover.grounded = true;
            mover.chute = false;
            mover.vault = None;
            mover.climbing = false;
            mover.last = at;
            mover.last_at = at;
        }
        if let Some(mut remote) = remote
            && host
        {
            remote.placed = Some(at);
        }
        if host && v.spec().seats[seat].shut {
            player.protect = player.protect.max(0.25);
        }
    }
}

/// Nothing between the middle of a vehicle and somebody standing at `p` (the far side of a wall
/// is no place to get out).
fn way_clear(statics: &StaticWorld, v: &Vehicle, p: Vec3) -> bool {
    let from = v.pos + Vec3::Y * v.spec().half.y.max(1.1);
    let way = p + Vec3::Y * 1.2 - from;
    let far = way.length();
    statics.raycast(from, way / far.max(1e-3), far).is_none()
}

/// Somewhere to stand beside a vehicle.
fn step_out(map: &GameMap, statics: &StaticWorld, vehicles: &[Vehicle], v: &Vehicle, seat: usize) -> Vec3 {
    let half = v.spec().half;
    let side = if v.spec().seats[seat].at.x > 0.0 { 1.0 } else { -1.0 };
    // Out of something flying: clear of it, into the air (a parachute does the rest).
    if v.aloft() && v.pos.y > ground_under(map, statics, v.pos.x, v.pos.z, v.pos.y) + 2.0 {
        let edge = map.recipe.half_extent - 4.0;
        let beside = |x: f32, y: f32, z: f32| (v.pos + Quat::from_rotation_y(v.yaw) * Vec3::new(x, y, z)).clamp(Vec3::new(-edge, f32::MIN, -edge), Vec3::new(edge, f32::MAX, edge));
        let (x, z) = (half.x + 1.3, half.z + 1.3);
        return [beside(side * x, -0.8, 0.0), beside(-side * x, -0.8, 0.0), beside(0.0, -2.2, 0.0), beside(0.0, -0.8, z), beside(0.0, -0.8, -z)]
            .into_iter()
            .find(|p| !statics.blocked(p.x, p.z, p.y, 1.8, 0.4) && way_clear(statics, v, *p))
            .unwrap_or(beside(0.0, half.y * 2.0 + 0.3, 0.0));
    }
    let (x, z) = (half.x + 0.7, half.z + 0.7);
    // Down the ramp from the back of a carrier.
    let first = if v.kind == Kind::Carrier && v.spec().seats[seat].at.z > 0.5 { (side * 0.5, z + 0.5) } else { (side * x, (v.spec().seats[seat].at.z).clamp(-half.z, half.z)) };
    [first, (side * x, 0.0), (-side * x, 0.0), (side * x, half.z * 0.7), (-side * x, half.z * 0.7), (0.0, z), (side * x, -half.z * 0.7), (-side * x, -half.z * 0.7), (0.0, -z), (side * (x + 1.0), 0.0), (0.0, z + 1.5)]
        .into_iter()
        .map(|(x, z)| {
            let p = v.pos.xz() + turned(Vec2::new(x, z), v.yaw);
            Vec3::new(p.x, ground_under(map, statics, p.x, p.y, v.pos.y + 1.0), p.y)
        })
        .find(|p| map.in_bounds(p.x, p.z) && !statics.blocked(p.x, p.z, p.y + 0.05, 1.6, 0.35) && (p.y - v.pos.y).abs() < 2.0 && way_clear(statics, v, *p) && !vehicles.iter().any(|o| o.id != v.id && o.hp >= 0.0 && o.solid().touches(p.x, p.z, 0.35)))
        .unwrap_or(v.pos + Vec3::Y * (half.y * 2.0 + 0.1))
}

/// Authority: getting out, being shot at, blowing up, running people over, coming back.
#[allow(clippy::too_many_arguments)]
pub fn wear_vehicles(
    time: Res<Time>,
    (map, statics, content): (Res<Map>, Res<Statics>, Res<Content>),
    mut state: ResMut<MatchState>,
    mut traces: MessageReader<Trace>,
    (mut bursts, mut rams): (ParamSet<(MessageReader<Burst>, MessageWriter<Burst>)>, Local<Vec<Burst>>),
    mut players: Query<(&Transform, &mut Health, &mut Player), (Without<Projectile>, Without<crate::structures::Structure>)>,
    mut moves: Local<Vec<(u8, Vec3)>>,
    mut fx: MessageWriter<FxEvent>,
) {
    let dt = sim_dt(&time);
    let state = &mut *state;
    let team_of = |state: &MatchState, id: u8| state.roster.iter().find(|r| r.id == id).map(|r| r.team);
    moves.clear();

    // Out they get: by choice, or because they are dead.
    for i in 0..state.war.vehicles.len() {
        let leaving = std::mem::take(&mut state.war.vehicles[i].leaving);
        for seat in 0..SEATS {
            let id = state.war.vehicles[i].seats[seat];
            if id == EMPTY {
                continue;
            }
            let here = players.iter().find(|(_, _, p)| p.id == id).map(|(_, h, _)| h.alive());
            if here != Some(true) {
                state.war.vehicles[i].seats[seat] = EMPTY;
            } else if leaving.contains(&id) || state.is_downed(id) {
                let at = step_out(&map, &statics, &state.war.vehicles, &state.war.vehicles[i], seat);
                state.war.vehicles[i].seats[seat] = EMPTY;
                moves.push((id, at));
            }
        }
    }

    // Shot at.
    for t in traces.read() {
        let from = team_of(state, t.by);
        for v in state.war.vehicles.iter_mut().filter(|v| v.hp > 0.0 && Some(v.team) != from && v.spec().armour > 0.0) {
            if v.solid().ray(t.origin, t.dir, t.reach + 0.3).is_some_and(|(d, _)| d > t.reach - 0.7) {
                v.hp -= t.damage * v.spec().armour;
                v.calm = 0.0;
                v.hurt_by = t.by;
                fx.write(FxEvent::HitMarker { player: t.by, kill: false, head: false });
            }
        }
    }
    let struck: Vec<Burst> = bursts.p0().read().copied().collect();
    for b in &struck {
        for v in state.war.vehicles.iter_mut().filter(|v| v.hp > 0.0 && v.team != b.team && b.team != super::RAM) {
            let gap = v.solid().closest(b.at).distance(b.at);
            if gap < b.radius {
                // Full on is what counts: armour shrugs most of a near miss off.
                // (A launcher's round that went off against whoever sits in it hit it all the same.)
                let full = if matches!(b.look, ShotLook::Warhead | ShotLook::Missile) { 1.4 } else { 0.6 };
                let k = if gap < full { 1.0 } else { 0.45 * (1.0 - gap / b.radius) };
                v.hp -= b.damage * k * b.look.against_vehicle(v.aloft);
                v.calm = 0.0;
                v.hurt_by = b.by;
                if b.by != EMPTY {
                    fx.write(FxEvent::HitMarker { player: b.by, kill: false, head: false });
                }
            }
        }
    }

    // Mending, burning, going up, being replaced.
    let crates: Vec<(Vec3, u8)> = state.war.works.iter().filter(|w| w.kind == super::WorkKind::Crate && w.ready()).map(|w| (w.at, w.team)).collect();
    let mut booms: Vec<(Vec3, u8, u8, u8)> = Vec::new();
    let mut downed: Vec<(Vec3, u8)> = Vec::new();
    for i in 0..state.war.vehicles.len() {
        let v = &mut state.war.vehicles[i];
        let spec = v.spec();
        v.calm += dt;
        let crash = std::mem::take(&mut v.crash);
        if v.hp > 0.0 && crash > 0.0 {
            // (Whoever shot at it just before gets the credit for a crash.)
            if v.calm > 9.0 {
                v.hurt_by = EMPTY;
            }
            v.hp -= crash;
            v.calm = 0.0;
        } else if v.hp == 0.0 && v.burning > 0.0 && crash > 0.0 {
            // A wreck out of the sky.
            downed.push((v.pos, v.team));
        }
        if v.burning == 0.0 {
            let tended = crates.iter().any(|(at, team)| *team == v.team && at.distance(v.pos) < super::CRATE_REACH + 4.0) || crate::player::base_centre(&map, v.team).is_some_and(|c| c.distance(v.pos.xz()) < 26.0) || v.home.is_some_and(|h| h.0.distance(v.pos) < 14.0);
            if v.hp <= 0.0 {
                // Gone, and about to go up.
            } else if tended && v.calm > 3.0 && v.hp < spec.hp {
                v.hp = (v.hp + spec.hp * 0.05 * dt).min(spec.hp);
            } else if v.hp < spec.hp * 0.16 {
                // Holed: it burns unless somebody sees to it.
                v.hp -= spec.hp * 0.012 * dt;
            }
            if v.hp > 0.0 && map.molten(v.pos.xz()).is_some_and(|top| v.pos.y < top) {
                v.hp -= spec.hp * MELTING * dt;
                v.calm = 0.0;
            }
            v.idle = if v.crewed() { 0.0 } else { v.idle + dt };
            if v.open && !v.crewed() {
                v.team = crate::objective::NEUTRAL;
            }
            // One at a post belongs to whoever holds the post, until it is driven off.
            if let Some(owner) = v.post.and_then(|p| state.obj.points.get(usize::from(p))).map(|p| p.owner)
                && let Some((home, yaw, _)) = v.home
            {
                v.home = Some((home, yaw, owner));
                if v.team != owner && !v.crewed() && v.pos.distance(home) < AT_POST {
                    v.team = owner;
                }
            }
            if let Some((home, ..)) = v.home
                && let Some(new) = v.renewed()
                && v.kind.mobile()
                && v.idle > 90.0
                && v.pos.distance(home) > 12.0
            {
                *v = new;
            }
            if v.hp > 0.0 {
                continue;
            }
            v.hp = 0.0;
            v.burning = 1.0;
            v.speed = 0.0;
            v.idle = 0.0;
            v.power = 0.0;
            booms.push((v.pos, v.team, v.hurt_by, i as u8));
            continue;
        }
        // (Wherever it is: one caught up on something must not hang there for good.)
        v.idle += dt;
        if v.hp == 0.0 && v.idle > 14.0 {
            v.hp = -1.0;
            (v.aloft, v.vel) = (false, Vec3::ZERO);
        }
        if v.hp < 0.0
            && v.kind.mobile()
            && v.idle > v.again
            && let Some((home, ..)) = v.home
            && let Some(new) = v.renewed()
        {
            let blocked = state.war.vehicles.iter().any(|o| o.hp >= 0.0 && o.pos.distance(home) < 4.5);
            if !blocked {
                state.war.vehicles[i] = new;
            }
        }
    }
    for (at, team) in downed {
        fx.write(FxEvent::Explosion { at: at + Vec3::Y, radius: 8.0 });
        blast_players(&statics, &content, state, &mut fx, &mut players, at + Vec3::Y, 6.0, 110.0, team, EMPTY, None, false);
    }
    for (at, team, by, i) in booms {
        let v = &state.war.vehicles[i as usize];
        let (spec, crew) = (v.spec(), v.seats);
        state.war.vehicles[i as usize].seats = [EMPTY; SEATS];
        let credit = state.roster.iter().find(|r| r.id == by && r.team != team).map(|r| (r.name.clone(), r.team, r.id));
        fx.write(FxEvent::Explosion { at: at + Vec3::Y, radius: 7.0 });
        for (_, mut health, mut player) in &mut players {
            if crew.contains(&player.id) {
                player.protect = 0.0;
                player.last_hit = part::BLAST;
                damage_player(&mut health, &mut player, 1000.0, credit.as_ref().map(|(n, t, i)| (n.as_str(), *t, *i)), state, &mut fx);
            }
        }
        if let Some((name, side, id)) = credit {
            state.war.earn(id, spec.bounty);
            fx.write(FxEvent::HitMarker { player: id, kill: true, head: false });
            if spec.speed > 0.0 {
                fx.write(FxEvent::notice(format!("{name} DESTROYED A {}", spec.name)));
            }
            blast_players(&statics, &content, state, &mut fx, &mut players, at + Vec3::Y, 6.0, 110.0, side, id, None, false);
        }
    }
    state.war.vehicles.retain(|v| v.kind.mobile() || v.burning == 0.0 || v.idle < 0.5);

    // Under the wheels.
    rams.clear();
    for i in 0..state.war.vehicles.len() {
        let v = state.war.vehicles[i].clone();
        if v.hp <= 0.0 || v.speed.abs() < 3.5 && v.ramming == 0.0 {
            continue;
        }
        let nose = v.pos + v.forward() * v.speed.signum() * v.spec().half.z;
        if v.speed.abs() > 3.5 {
            let b = v.solid();
            let driver = state.roster.iter().find(|r| r.id == v.seats[0]).map(|r| (r.name.clone(), r.team, r.id));
            for (transform, mut health, mut player) in &mut players {
                let feet = transform.translation;
                if player.team == v.team || !health.alive() || !b.touches(feet.x, feet.z, 0.45) || (feet.y - v.pos.y).abs() > 1.6 || (feet - nose).xz().dot(v.forward().xz()) * v.speed.signum() < -v.spec().half.z {
                    continue;
                }
                let amount = if v.speed.abs() > 8.0 || v.kind == Kind::Tank { 400.0 } else { v.speed.abs() * 9.0 };
                damage_player(&mut health, &mut player, amount, driver.as_ref().map(|(n, t, i)| (n.as_str(), *t, *i)), state, &mut fx);
            }
            for wire in state.war.works.iter().filter(|w| w.kind == super::WorkKind::Wire && w.covers(v.pos, 1.2)) {
                rams.push(Burst { at: wire.at + Vec3::Y * 0.3, radius: 1.0, damage: 400.0, by: v.seats[0], team: super::RAM, look: ShotLook::Bomb });
            }
        }
        if v.kind == Kind::Tank && v.ramming != 0.0 {
            rams.push(Burst { at: v.pos + v.forward() * v.ramming.signum() * (v.spec().half.z + 0.5) + Vec3::Y * 0.6, radius: 1.8, damage: 900.0 * dt, by: v.seats[0], team: super::RAM, look: ShotLook::Bomb });
        }
    }
    for ram in rams.drain(..) {
        bursts.p1().write(ram);
    }
    state.war.exits = std::mem::take(&mut *moves);
}

/// Puts down whoever just got out.
pub fn set_down(mut state: ResMut<MatchState>, mut players: Query<(&mut Player, &mut Transform, Option<&mut Mover>)>) {
    if state.war.exits.is_empty() {
        return;
    }
    for (id, at) in std::mem::take(&mut state.war.exits) {
        if let Some((mut player, mut transform, mover)) = players.iter_mut().find(|(p, ..)| p.id == id) {
            transform.translation = at;
            player.protect = player.protect.min(0.3);
            if let Some(mut mover) = mover {
                mover.last = at;
                mover.last_at = at;
                mover.safe = Some(at);
                mover.vertical = 0.0;
            }
        }
    }
}

const SHELL_SPEED: f32 = 95.0;
const SHELL_DROP: f32 = 7.0;
/// How fast a bomb picks up speed on its way down.
pub const BOMB_DROP: f32 = 14.0;
const MACHINE_GUN: (f32, f32, f32) = (17.0, 0.095, 0.012);
const MINIGUN: (f32, f32, f32) = (12.0, 0.055, 0.017);
const AUTOCANNON: (f32, f32) = (34.0, 0.22);
/// The sound of a mounted machine gun.
const MG_SOUND: Voice = Voice::HeavyMachineGun;
const AUTOCANNON_SOUND: Voice = Voice::Autocannon;
const ROCKET_SOUND: Voice = Voice::Missile;

/// How far to raise a shell to land `far` metres away.
pub fn loft(far: f32) -> f32 {
    ((SHELL_DROP * far / (SHELL_SPEED * SHELL_SPEED)).clamp(-1.0, 1.0).asin() * 0.5).max(0.0)
}

/// Authority: mounted guns.
#[allow(clippy::too_many_arguments)]
pub fn fire_guns(
    time: Res<Time>,
    (map, statics): (Res<Map>, Res<Statics>),
    history: Res<LagHistory>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    (mut ids, mut commands): (ResMut<NetIds>, Commands),
    bodies: Query<(&VehicleBody, &Transform), Without<Player>>,
    mut players: Query<(Entity, &mut Player, &mut Health, &Transform, &PlayerInput, Option<&ViewTime>)>,
    solids: crate::around::Solids<(crate::combat::Barriers, Without<Player>)>,
    mut noises: ResMut<crate::bots::Noises>,
    (mut traces, mut fx): (MessageWriter<Trace>, MessageWriter<FxEvent>),
) {
    let dt = sim_dt(&time);
    let now = time.elapsed_secs();
    let state = &mut *state;
    let live = state.phase == Phase::Live;
    let mut hits: Vec<(u8, f32, u8, u8, u8)> = Vec::new();
    for i in 0..state.war.vehicles.len() {
        let v = &mut state.war.vehicles[i];
        let spec = v.spec();
        for c in &mut v.cooldown {
            *c = (*c - dt).max(0.0);
        }
        if let Some((full, load)) = spec.seats[0].gun.magazine() {
            // By the dozen: the bar is what is left, then how far the loading has got.
            const LOADER: usize = SEATS - 1;
            if v.rounds == 0 && v.cooldown[LOADER] == 0.0 {
                v.rounds = full;
            }
            v.loaded = if v.rounds > 0 { f32::from(v.rounds) / f32::from(full) } else { 1.0 - v.cooldown[LOADER] / load };
        }
        if let Some((s, Gun::Cannon(_, load))) = spec.seats.iter().enumerate().find_map(|(s, seat)| matches!(seat.gun, Gun::Cannon(..)).then_some((s, seat.gun))) {
            v.loaded = 1.0 - v.cooldown[s] / load;
        }
        if v.hp <= 0.0 || !live {
            continue;
        }
        let Some((body, place)) = bodies.iter().find(|(b, _)| b.id == v.id) else { continue };
        for (s, seat) in spec.seats.iter().enumerate() {
            if v.seats[s] == EMPTY || v.cooldown[s] > 0.0 || matches!(seat.gun, Gun::None | Gun::Own) {
                continue;
            }
            let Some((_, player, _, _, input, view)) = players.iter().find(|(_, p, ..)| p.id == v.seats[s]) else { continue };
            let (id, team) = (player.id, player.team);
            // Loading up before it is empty.
            if input.held(buttons::RELOAD)
                && let Some((full, load)) = seat.gun.magazine()
                && v.rounds > 0
                && v.rounds < full
            {
                v.cooldown[SEATS - 1] = load * (1.0 - 0.6 * f32::from(v.rounds) / f32::from(full));
                v.rounds = 0;
            }
            // Bombs away.
            if seat.gun == Gun::Strafe && input.held(buttons::GEAR) && v.rounds > 0 && v.aloft && v.cooldown[SEATS - 2] == 0.0 {
                v.rounds -= 1;
                v.cooldown[SEATS - 2] = 0.35;
                if v.rounds == 0 {
                    v.cooldown[SEATS - 1] = seat.gun.magazine().map_or(0.0, |m| m.1);
                }
                let side = if v.rounds % 2 == 0 { 1.0 } else { -1.0 };
                let at = place.transform_point(Vec3::new(side * 1.6, -0.6, 0.4));
                let bomb = Projectile { velocity: v.vel, gravity: BOMB_DROP, damage: 420.0, splash: 9.0, look: ShotLook::Bomb, owner: Some(id), team, life: 12.0, effect: Impact::Blast };
                spawn_projectile(&mut commands, &mut ids, at, bomb);
                fx.write(FxEvent::Sound { sfx: Sfx::Hatch, at: Some(at) });
            }
            if !input.held(buttons::FIRE) {
                continue;
            }
            // Not through its own bodywork.
            if v.kind.arc(s).is_some_and(|(middle, reach)| s != spec.turret && wrap(input.yaw - v.yaw - middle).abs() > reach + 0.05) {
                continue;
            }
            if seat.gun == Gun::Rockets && v.rounds == 0 || seat.gun.fixed() && !v.aloft && v.power < 0.5 {
                continue;
            }
            // What the crosshair is on, then from the barrel towards it.
            let from = viewpoint(&map, &statics, body, place, s, input.yaw, input.pitch);
            let look = input.aim_dir();
            let skip = if chase(v.kind, s) { spec.half.z + 3.0 } else { 0.0 };
            let mut far = map.raycast(from + look * skip, look, 400.0);
            far = statics.raycast(from + look * skip, look, far).map_or(far, |(d, _)| d);
            for (b, t) in bodies.iter().filter(|(b, _)| b.id != v.id) {
                far = Solid { half: b.kind.spec().half, yaw: b.yaw }.aabb(t).ray(from + look * skip, look, far).map_or(far, |(d, _)| d);
            }
            // (Somebody in the crosshair counts, not the hillside behind them.)
            for (_, p, h, t, ..) in players.iter().filter(|(_, p, h, ..)| p.team != team && h.alive()) {
                let _ = (p, h);
                for (up, wide) in [(0.45, 0.4), (1.2, 0.4)] {
                    far = ray_sphere(from + look * skip, look, t.translation + Vec3::Y * up, wide).map_or(far, |d| far.min(d));
                }
            }
            let target = from + look * (skip + far);
            // The big guns point where they have got to, not where they are wanted.
            let slow = s == spec.turret && matches!(seat.gun, Gun::Cannon(..) | Gun::Autocannon) || seat.gun.fixed();
            let (yaw, pitch) = if seat.gun.fixed() { fixed_aim(v.kind, body.yaw, body.nose, input.pitch) } else if slow { (body.turret, body.pitch) } else { (input.yaw, input.pitch) };
            let muzzle = body.muzzle(place, s, yaw, pitch);
            let to = (target - muzzle).normalize_or(look);
            let along = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z;
            // (Fixed guns are harmonised on the crosshair, as far as they give.)
            let dir = if slow && along.angle_between(to) > if seat.gun.fixed() { 0.24 } else { 0.12 } { along } else { to };
            match seat.gun {
                Gun::Cannon(damage, load) => {
                    v.cooldown[s] = load;
                    v.shots = v.shots.wrapping_add(1);
                    let dir = (dir + Vec3::Y * loft((target - muzzle).length())).normalize();
                    let shot = Projectile { velocity: dir * SHELL_SPEED, gravity: SHELL_DROP, damage, splash: 5.5, look: ShotLook::Rocket, owner: Some(id), team, life: 6.0, effect: Impact::Blast };
                    spawn_projectile(&mut commands, &mut ids, muzzle, shot);
                    fx.write(FxEvent::Sound { sfx: Sfx::CannonShot, at: Some(muzzle) });
                    fx.write(FxEvent::Shot { by: EMPTY, sound: MG_SOUND, from: muzzle, to: muzzle + dir * 2.0, beam: false, tracer: Paint::Gold, quiet: true, muzzle_flash: 255, local: false });
                    noises.0.push(crate::bots::Noise { at: muzzle, radius: 120.0, team, shout: false });
                }
                Gun::Rockets => {
                    v.cooldown[s] = 0.17;
                    v.shots = v.shots.wrapping_add(1);
                    v.rounds -= 1;
                    if v.rounds == 0 {
                        v.cooldown[SEATS - 1] = seat.gun.magazine().map_or(0.0, |m| m.1);
                    }
                    // From one pod and then the other.
                    let side = if v.shots % 2 == 0 { 1.0 } else { -1.0 };
                    let from = muzzle + place.rotation * Vec3::new(side * 1.55, -0.1, 0.9);
                    let dir = (target - from).normalize_or(dir);
                    let dir = if along.angle_between(dir) > 0.26 { along } else { dir };
                    let dir = (dir + Vec3::new(rng.0.range(-0.012, 0.012), rng.0.range(-0.01, 0.01), rng.0.range(-0.012, 0.012))).normalize();
                    let shot = Projectile { velocity: dir * 105.0 + v.vel * 0.5, gravity: 1.5, damage: 95.0, splash: 4.2, look: ShotLook::Rocket, owner: Some(id), team, life: 4.0, effect: Impact::Blast };
                    spawn_projectile(&mut commands, &mut ids, from, shot);
                    fx.write(FxEvent::Shot { by: EMPTY, sound: ROCKET_SOUND, from, to: from + dir * 2.0, beam: false, tracer: Paint::Gold, quiet: false, muzzle_flash: 200, local: false });
                    noises.0.push(crate::bots::Noise { at: from, radius: 90.0, team, shout: false });
                }
                Gun::Strafe => {
                    v.cooldown[s] = 0.075;
                    v.shots = v.shots.wrapping_add(1);
                    let dir = (dir + Vec3::new(rng.0.range(-0.009, 0.009), rng.0.range(-0.009, 0.009), rng.0.range(-0.009, 0.009))).normalize();
                    let shot = Projectile { velocity: dir * 260.0, gravity: 2.0, damage: 30.0, splash: 1.6, look: ShotLook::Bolt, owner: Some(id), team, life: 1.6, effect: Impact::Blast };
                    spawn_projectile(&mut commands, &mut ids, muzzle, shot);
                    fx.write(FxEvent::Shot { by: EMPTY, sound: AUTOCANNON_SOUND, from: muzzle, to: muzzle + dir * 2.0, beam: false, tracer: Paint::Gold, quiet: false, muzzle_flash: 200, local: false });
                    noises.0.push(crate::bots::Noise { at: muzzle, radius: 90.0, team, shout: false });
                }
                Gun::Autocannon => {
                    v.cooldown[s] = AUTOCANNON.1;
                    v.shots = v.shots.wrapping_add(1);
                    let dir = (dir + Vec3::new(rng.0.range(-0.008, 0.008), rng.0.range(-0.006, 0.006), rng.0.range(-0.008, 0.008))).normalize();
                    let shot = Projectile { velocity: dir * 150.0, gravity: 3.0, damage: AUTOCANNON.0, splash: 1.8, look: ShotLook::Bolt, owner: Some(id), team, life: 2.5, effect: Impact::Blast };
                    spawn_projectile(&mut commands, &mut ids, muzzle, shot);
                    fx.write(FxEvent::Shot { by: EMPTY, sound: AUTOCANNON_SOUND, from: muzzle, to: muzzle + dir * 2.0, beam: false, tracer: Paint::Gold, quiet: false, muzzle_flash: 200, local: false });
                    noises.0.push(crate::bots::Noise { at: muzzle, radius: 70.0, team, shout: false });
                }
                _ => {
                    let (damage, interval, spread) = if seat.gun == Gun::Minigun { MINIGUN } else { MACHINE_GUN };
                    // Miniguns: one on each side, turn about.
                    let muzzle = if seat.gun == Gun::Minigun { muzzle + place.rotation * Vec3::X * if v.shots % 2 == 0 { 0.95 } else { -0.95 } } else { muzzle };
                    let dir = if seat.gun == Gun::Minigun && dir != along { (target - muzzle).normalize_or(dir) } else { dir };
                    v.cooldown[s] = interval;
                    let fired = if s == spec.turret { &mut v.shots } else { &mut v.roof_shots };
                    *fired = fired.wrapping_add(1);
                    let jitter = Vec3::new(rng.0.range(-spread, spread), rng.0.range(-spread, spread), rng.0.range(-spread, spread));
                    let dir = (dir + jitter).normalize();
                    let mut reach = map.raycast(muzzle, dir, 320.0);
                    reach = statics.raycast(muzzle, dir, reach).map_or(reach, |(d, _)| d);
                    for solid in solids.along(muzzle, dir, reach) {
                        // (Its own bodywork is under the barrel, not in the way.)
                        if solid.center.xz() == place.translation.xz() {
                            continue;
                        }
                        reach = solid.ray(muzzle, dir, reach).map_or(reach, |(d, _)| d);
                    }
                    let rewind = view.filter(|_| !history.is_empty()).map(|view| history.clamp(now, view.0));
                    let victim = players
                        .iter()
                        .filter(|(_, p, h, ..)| h.alive() && p.team != team)
                        .filter_map(|(e, p, _, t, input, _)| {
                            let feet = rewind.and_then(|at| history.pose_at(at, e)).map_or(t.translation, |pose| pose.feet);
                            let eye = input.eye();
                            let head = ray_sphere(muzzle, dir, feet + Vec3::Y * (eye - 0.06), 0.24).map(|d| (d, part::HEAD));
                            let torso = ray_sphere(muzzle, dir, feet + Vec3::Y * eye * 0.62, 0.42).map(|d| (d, part::TORSO));
                            let legs = ray_sphere(muzzle, dir, feet + Vec3::Y * eye * 0.25, 0.3).map(|d| (d, part::LEFT_LEG));
                            head.into_iter().chain(torso).chain(legs).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(d, part)| (d, part, p.id))
                        })
                        .filter(|(d, ..)| *d < reach)
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((d, part, victim)) = victim {
                        reach = d;
                        hits.push((victim, damage * part::multiplier(part).min(1.8), part, id, team));
                    }
                    traces.write(Trace { origin: muzzle, dir, reach, damage, by: id });
                    fx.write(FxEvent::Shot { by: EMPTY, sound: MG_SOUND, from: muzzle, to: muzzle + dir * reach, beam: false, tracer: Paint::Gold, quiet: false, muzzle_flash: 130, local: false });
                    noises.0.push(crate::bots::Noise { at: muzzle, radius: 70.0, team, shout: false });
                }
            }
        }
    }
    for (victim, damage, part, by, team) in hits {
        let name = state.roster.iter().find(|r| r.id == by).map_or(String::new(), |r| r.name.clone());
        if let Some((_, mut player, mut health, ..)) = players.iter_mut().find(|(_, p, ..)| p.id == victim) {
            player.last_hit = part;
            damage_player(&mut health, &mut player, damage, Some((&name, team, by)), state, &mut fx);
            player.last_hit = part::TORSO;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_core::{rng::Rng, worldgen::{Biome, Layout, Weather, WorldRecipe}};

    /// Decks to drive off, with boulders lying just beyond their edges: whatever is at the wheel,
    /// nothing comes down into one. (From up there it is over the top of them.)
    #[test]
    fn nothing_comes_down_into_a_boulder() {
        const DT: f32 = 1.0 / 30.0;
        let map = GameMap::generate(WorldRecipe::preset(Layout::ProvingField, Biome::IronShoals, Weather::Clear));
        let ground = map.ground(0.0, 0.0);
        let deck = Aabb::new(ground + Vec3::Y * 0.6, Vec3::new(7.0, 0.6, 7.0));
        let mut rng = Rng::new(9);
        for kind in [Kind::Jeep, Kind::Carrier, Kind::Tank] {
            for turn in 0..40 {
                let mut statics = StaticWorld::new(map.recipe.half_extent);
                statics.add(deck);
                for _ in 0..26 {
                    let half = Vec3::new(rng.range(0.25, 0.8), rng.range(0.55, 0.88), rng.range(0.25, 0.8));
                    let (side, along) = (rng.range(7.9, 12.0), rng.range(-8.0, 8.0));
                    let at = turned(Vec2::new(side, along), (rng.range(0.0, 4.0).floor()) * std::f32::consts::FRAC_PI_2);
                    statics.add(Aabb::new(ground + Vec3::new(at.x, half.y, at.y), half));
                }
                let mut v = Vehicle::new(1, kind, 0, ground + Vec3::Y * 1.2, turn as f32 * 0.7);
                let (mut throttle, mut steer) = (1.0, 0.0);
                for step in 0..240 {
                    if step % 40 == 39 {
                        (throttle, steer) = (if rng.chance(0.7) { 1.0 } else { -1.0 }, rng.range(-1.0, 1.0));
                    }
                    v.drive(&map, &statics, &[], throttle, steer, false, DT);
                    let inside = Vehicle::circles(v.spec()).any(|z| {
                        let q = v.pos.xz() + turned(Vec2::new(0.0, z), v.yaw);
                        statics.blocked(q.x, q.y, v.pos.y + 0.9, 0.8, v.spec().half.x * 0.5)
                    });
                    assert!(!inside, "{kind:?} is in a boulder at {} (yaw {:.2}, start {turn}, step {step})", v.pos, v.yaw);
                }
            }
        }
    }
}
