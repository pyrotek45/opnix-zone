//! Machines running in a level: rigid bodies, drivetrains, ropes, power, wind, water, triggers.
//!
//! One [`Sim`] is the whole truth of a run. It is stepped at a fixed rate and given the same
//! inputs it always does the same thing, which is what lets tests prove a level can be won.
//!
//! Gears and belts are not teeth and rubber rubbing together (no engine does that well at toy
//! scale). Each is an equation between turning speeds, solved with impulses between physics
//! steps, so torque really is multiplied and really does push back on the frame.

mod battle;
pub mod contest;
pub use battle::{Ending, Out, PATIENCE, toughness};

use crate::{
    build::{Build, PartId, RopeKind, Source, collide_mass, part_mass},
    control::{CHANNELS, Memory, Pad},
    grid::Orient,
    level::{Block, Form, Ground, Level, Sport},
    part::*,
};
use glam::{IVec3, Quat, Vec3, vec3};
use rapier3d::prelude::{
    ActiveHooks, CoefficientCombineRule, Collider, ColliderBuilder, ColliderHandle, ContactModificationContext, GenericJointBuilder, Group, ImpulseJointHandle, InteractionGroups,
    InteractionTestMode, JointAxesMask, JointAxis, MassProperties, MotorModel, PhysicsHooks, PhysicsWorld, Pose as RPose, QueryFilter, Ray, RigidBodyBuilder, RigidBodyHandle,
    Rotation, SharedShape, SpringCoefficients, Vector,
};
use std::collections::{HashMap, HashSet};

/// Studs per second squared: brisk, like something small.
pub const GRAVITY: f32 = 50.0;
/// Fastest a popper throws its halves apart, in studs a second.
const POP_SPEED: f32 = 60.0;
/// How fast something with a rocket on it may whirl (radians a second) before the push fades.
const WHIRL: f32 = 25.0;
/// How hard joints hold together, as the frequency (Hz) they would ring at: turning shafts, and
/// everything else.
const SHAFT_HOLD: f32 = 60.0;
const LINK_HOLD: f32 = 240.0;
/// How fast a swung fin can drive something (studs a second).
const FIN_SPEED: f32 = 14.0;
/// How much more a sail or fin catches in water than in air.
const SAIL_IN_WATER: f32 = 8.0;
/// Mass of a stud cube of water.
pub const WATER: f32 = 0.32;
/// Ticks a second; each is [`SUBSTEPS`] physics steps.
pub const RATE: f32 = 60.0;
const SUBSTEPS: usize = 4;
const DT: f32 = 1.0 / RATE;
/// Faster than this nothing moves (studs a second) or turns (radians a second).
const TOP_SPEED: f32 = 400.0;
const TOP_SPIN: f32 = 1000.0;
const SUB: f32 = DT / SUBSTEPS as f32;
/// Extra inertia of a turning shaft, and about its own axis when it has gears on it.
const SHAFT_WOBBLE: f32 = 0.8;
const GEARED_TURN: f32 = 0.05;
/// How much of its usual rubbing a shaft with gears keeps: a step up feels each bit many times over.
const GEARED_DRAG: f32 = 0.1;
/// Seconds the receiver must stay at the flag.
pub const HOLD: f32 = 0.6;

fn v(a: Vec3) -> Vector {
    Vector::new(a.x, a.y, a.z)
}
fn g(a: Vector) -> Vec3 {
    vec3(a.x, a.y, a.z)
}
fn q(a: Quat) -> Rotation {
    Rotation::from_xyzw(a.x, a.y, a.z, a.w)
}
fn gq(a: &Rotation) -> Quat {
    Quat::from_xyzw(a.x, a.y, a.z, a.w)
}

/// Position and rotation of a rigid body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Vec3,
    pub rot: Quat,
}

impl Pose {
    pub const IDENTITY: Pose = Pose { at: Vec3::ZERO, rot: Quat::IDENTITY };
    pub fn point(&self, local: Vec3) -> Vec3 {
        self.at + self.rot * local
    }
}

/// Things worth a sound or a spark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Hit { at: Vec3, force: f32, ground: Option<Ground> },
    Splash { at: Vec3 },
    Button { index: usize, down: bool },
    Finished { machine: usize },
    Fell { machine: usize },
    /// Drove through a checkpoint for the first time.
    Check { machine: usize, at: Vec3 },
    /// Was put back at its last checkpoint.
    Rescue { machine: usize, at: Vec3 },
    Coin { machine: usize, at: Vec3 },
    Grapple { at: Vec3, hit: bool },
    Rocket { at: Vec3 },
    Kick { at: Vec3 },
    Pop { at: Vec3 },
    /// Machines grinding on each other in a battle.
    Spark { at: Vec3, force: f32 },
    /// A part has come off.
    Break { machine: usize, at: Vec3 },
    /// A machine is out of the battle.
    Out { machine: usize, at: Vec3 },
    Shot { from: Vec3, to: Vec3, hit: bool },
    /// Once round the track, in so many seconds.
    Lap { machine: usize, at: Vec3, time: f32 },
    Boost { machine: usize, at: Vec3 },
    /// The ball is in; `team` gets the point.
    Goal { team: usize, at: Vec3 },
    /// A contest is over.
    Whistle,
    /// A jammer's lightning.
    Zap { from: Vec3, to: Vec3 },
}

/// One `factor * (turning speed of body relative to carrier about axis)` in a drivetrain equation.
struct Term {
    body: usize,
    carrier: Option<usize>,
    /// In build space (all bodies share it).
    axis: Vec3,
    factor: f32,
}

struct Coupling {
    terms: Vec<Term>,
    /// Belts slip above this torque at unit factor.
    limit: f32,
    /// How far the teeth have slipped so far.
    error: f32,
    /// How fast they were slipping after the last push.
    speed: f32,
    /// For gears: their middles in build space, and how far apart these must be to touch.
    mesh: Option<([Vec3; 2], f32)>,
}

/// A motor whose shaft turns gears, belts or a gearbox. It is worked out together with these: by
/// itself it would only feel its own light shaft, and leave most of its strength unused.
#[derive(Clone, Copy)]
struct Drive {
    /// The body it is fixed to, the one it turns, and about what (in build space).
    case: usize,
    shaft: usize,
    axis: Vec3,
    /// Relative speed it is after, how hard it tries for each radian a second short of that, and
    /// the most it can do.
    speed: f32,
    stiff: f32,
    torque: f32,
}

/// Teeth still reach each other when gears are this much too near or too far, in studs.
const TOOTH: f32 = 0.45;

/// A device's memory.
#[derive(Clone, Copy, Debug, Default)]
pub struct DeviceState {
    /// What it was told, after power loss, -1 to 1.
    pub input: f32,
    /// What it says (sensors and gates).
    pub output: f32,
    /// Servo angle or piston reach being asked for; fuel used; timer phase.
    pub at: f32,
    was_on: bool,
}

#[derive(Clone, Copy, Debug)]
enum End {
    Body(usize, Vec3),
    Other(RigidBodyHandle, Vec3),
    World(Vec3),
}

#[derive(Clone, Copy, Debug)]
struct RopeState {
    a: End,
    b: End,
    /// The parts it is tied to.
    tied: [Option<usize>; 2],
    length: f32,
    kind: RopeKind,
    /// Winches (part index) reeling it.
    winch: [Option<usize>; 2],
    /// Fired by this grapple.
    grapple: Option<usize>,
    pub tension: f32,
}

/// A rope as drawn: its two ends, its length and how hard it pulls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RopeView {
    pub a: Vec3,
    pub b: Vec3,
    pub length: f32,
    pub bungee: bool,
}

pub struct Machine {
    pub build: Build,
    pub pad: Pad,
    /// Where build space started in the world.
    pub spawn: Pose,
    pub finished: Option<f32>,
    pub fell: bool,
    /// Checkpoints passed, times it was put back, and gold studs picked up.
    pub check: usize,
    pub rescues: u32,
    pub coins: u32,
    pub states: Vec<DeviceState>,
    /// Body of each half of each part.
    pub body_of: Vec<Vec<usize>>,
    pub(crate) handles: Vec<RigidBodyHandle>,
    joints: HashMap<(usize, usize), ImpulseJointHandle>,
    /// Joints that let go on purpose.
    released: Vec<(usize, usize)>,
    /// Colliders of each part, in the order of its definition.
    shells: Vec<Vec<ColliderHandle>>,
    /// Still joined to the receiver, however far round.
    pub live: Vec<bool>,
    couplings: Vec<Coupling>,
    /// Bodies that a coupling turns, and the motors on them in this step.
    coupled: HashSet<usize>,
    drives: Vec<Drive>,
    ropes: Vec<RopeState>,
    /// As they were tied.
    tied: Vec<RopeState>,
    memory: [Memory; CHANNELS],
    channels: [f32; CHANNELS],
    treads: Vec<(usize, Vec<ColliderHandle>)>,
    pub(crate) receiver: Option<usize>,
    hold: f32,
    /// Share of the power asked for that the batteries can give.
    pub charge: f32,
    /// Volume and surface of water-relevant cells: (body, point, volume).
    wet: Vec<(usize, Vec3, f32)>,
    splashed: bool,
    pub wounds: battle::Wounds,
}

/// A solid thing beside the course: furniture, a mug, the floor of the room.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub prim: Prim,
    pub at: Vec3,
    pub rot: Quat,
    pub ground: Ground,
}

/// A gold stud is picked up when the middle of a part comes this close.
const COIN: f32 = 3.2;

/// As heavy as a loose thing gets: even a chair can be knocked over.
const LOOSE_MASS: f32 = 14.0;

impl Thing {
    fn volume(&self) -> f32 {
        match self.prim {
            Prim::Block(s) => s.x * s.y * s.z,
            Prim::Ramp(s) => s.x * s.y * s.z * 0.5,
            Prim::Ball(r) => 4.19 * r * r * r,
            Prim::Cone(r, l) => 1.05 * r * r * l,
            Prim::Disc(r, w) | Prim::Tyre(r, w, _) | Prim::Gear(r, w, _) | Prim::Pulley(r, w) | Prim::Coil(r, w) => std::f32::consts::PI * r * r * w,
            Prim::Holed(_) | Prim::Studs(..) => 0.0,
        }
    }

    fn collider(&self) -> Option<ColliderBuilder> {
        let along = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        let (shape, at, turn) = match self.prim {
            Prim::Block(s) => (SharedShape::cuboid(s.x * 0.5, s.y * 0.5, s.z * 0.5), Vec3::ZERO, Quat::IDENTITY),
            Prim::Ramp(s) => {
                let p = [[-1., -1., -1.], [-1., -1., 1.], [1., -1., -1.], [1., -1., 1.], [-1., 1., -1.], [-1., 1., 1.]].map(|c: [f32; 3]| v(s * 0.5 * Vec3::from_array(c)));
                (SharedShape::convex_hull(&p)?, Vec3::ZERO, Quat::IDENTITY)
            }
            Prim::Ball(r) => (SharedShape::ball(r), Vec3::ZERO, Quat::IDENTITY),
            // Drawn from its base along x; Rapier's stands on y around its middle.
            Prim::Cone(r, l) => (SharedShape::cone(l * 0.5, r), Vec3::X * l * 0.5, along),
            Prim::Disc(r, w) | Prim::Tyre(r, w, _) | Prim::Gear(r, w, _) | Prim::Pulley(r, w) => (SharedShape::cylinder(w * 0.5, r), Vec3::ZERO, along),
            Prim::Coil(r, l) => (SharedShape::cylinder(l * 0.5, r), Vec3::ZERO, Quat::IDENTITY),
            Prim::Holed(_) | Prim::Studs(..) => return None,
        };
        Some(ColliderBuilder::new(shape).position(RPose::from_parts(v(self.at + self.rot * at), q(self.rot * turn)))
            .friction(self.ground.friction()).friction_combine_rule(CoefficientCombineRule::Multiply)
            .restitution(if self.ground == Ground::Rubber { 0.6 } else { 0.1 }).user_data(if self.ground == Ground::Metal { STEEL } else { 0 })
            .collision_groups(groups(1, u32::MAX)))
    }
}

pub struct Sim {
    pub(crate) world: PhysicsWorld,
    pub level: Level,
    pub machines: Vec<Machine>,
    pub time: f32,
    pub events: Vec<Event>,
    pub pressed: Vec<bool>,
    /// Which gold studs are gone.
    pub taken: Vec<bool>,
    /// The level's own first, then whatever stands loose around it.
    props: Vec<RigidBodyHandle>,
    /// Loose things around the level that something has touched.
    stirred: Vec<bool>,
    /// Body, how far along its way, how far round.
    movers: Vec<(RigidBodyHandle, f32, f32)>,
    /// Conveyor belts in the level.
    flows: Vec<(ColliderHandle, f32)>,
    ground_of: HashMap<ColliderHandle, Ground>,
    speeds: HashMap<RigidBodyHandle, Vec3>,
    /// Machines pass through each other (races side by side) or bump.
    pub(crate) bump: bool,
    /// Machines can break each other.
    fight: Option<battle::Fight>,
    /// Laps, points and the clock of everything that is not about reaching a flag.
    pub contest: Option<contest::Contest>,
}

#[derive(Default)]
struct Belts(HashMap<ColliderHandle, (Vector, f32)>);

impl PhysicsHooks for Belts {
    fn modify_solver_contacts(&self, context: &mut ContactModificationContext) {
        for (handle, sign) in [(context.collider1, 1.0), (context.collider2, -1.0)] {
            let Some((side, speed)) = self.0.get(&handle).copied() else { continue };
            let Some(rigid) = context.rigid_mut() else { return };
            // The belt runs around `side`; the normal points out of collider 1.
            let out = *rigid.normal * sign;
            let along = out.cross(side) * speed * sign;
            for c in rigid.solver_contacts.iter_mut() {
                c.tangent_velocity = along;
            }
        }
    }
}

const STEEL: u128 = 1;

fn groups(member: u32, meets: u32) -> InteractionGroups {
    InteractionGroups::new(Group::from_bits_truncate(member), Group::from_bits_truncate(meets), InteractionTestMode::And)
}

fn block_shape(b: &Block) -> SharedShape {
    let h = b.size * 0.5;
    match b.form {
        Form::Box => SharedShape::cuboid(h.x, h.y, h.z),
        Form::Drum => SharedShape::cylinder(h.y, h.x),
        Form::Ball => SharedShape::ball(h.x),
        Form::Ramp => {
            let p = [[-1., -1., -1.], [-1., -1., 1.], [1., -1., -1.], [1., -1., 1.], [1., 1., -1.], [1., 1., 1.]].map(|c: [f32; 3]| v(h * Vec3::from_array(c)));
            SharedShape::convex_hull(&p).expect("a ramp is a solid")
        }
    }
}

fn block_collider(b: &Block) -> ColliderBuilder {
    ColliderBuilder::new(block_shape(b)).friction(if b.slick { 0.06 } else { b.ground.friction() }).friction_combine_rule(CoefficientCombineRule::Multiply)
        .restitution(if b.ground == Ground::Rubber { 0.6 } else if b.ground == Ground::Jelly { 1.15 } else { 0.1 }).restitution_combine_rule(if b.ground == Ground::Jelly { CoefficientCombineRule::Max } else { CoefficientCombineRule::Average }).user_data(if b.ground == Ground::Metal { STEEL } else { 0 })
}

fn solid_shape(s: Solid) -> SharedShape {
    // A hair smaller than the cell, so loose neighbours do not scrape.
    const GAP: f32 = 0.03;
    match s {
        Solid::Block(size) => {
            let h = size * 0.5 - GAP;
            SharedShape::round_cuboid(h.x - 0.05, h.y - 0.05, h.z - 0.05, 0.05)
        }
        Solid::Disc(r, w) => {
            let e = 0.08_f32.min(r * 0.3).min(w * 0.25);
            SharedShape::round_cylinder(w * 0.5 - e, r - e, e)
        }
        Solid::Ball(r) => SharedShape::ball(r),
        Solid::Ramp(size) => {
            let h = size * 0.5 - GAP;
            let p = [[-1., -1., -1.], [-1., -1., 1.], [1., -1., -1.], [1., -1., 1.], [-1., 1., -1.], [-1., 1., 1.]].map(|c: [f32; 3]| v(h * Vec3::from_array(c)));
            SharedShape::convex_hull(&p).expect("a ramp is a solid")
        }
    }
}

fn solid_volume(s: Solid) -> f32 {
    match s {
        Solid::Block(s) => s.x * s.y * s.z,
        Solid::Ramp(s) => s.x * s.y * s.z * 0.5,
        Solid::Disc(r, w) => std::f32::consts::PI * r * r * w,
        Solid::Ball(r) => 4.19 * r * r * r,
    }
}

impl Sim {
    pub fn new(level: Level) -> Self {
        let mut world = PhysicsWorld { gravity: Vector::new(0.0, -GRAVITY * level.gravity, 0.0), ..PhysicsWorld::default() };
        let p = &mut world.integration_parameters;
        p.dt = SUB;
        p.length_unit = 3.0;
        p.num_solver_iterations = 4;
        let mut sim = Self {
            world, machines: Vec::new(), time: 0.0, events: Vec::new(), pressed: vec![false; level.buttons.len()], taken: vec![false; level.coins.len()], props: Vec::new(), stirred: Vec::new(), movers: Vec::new(), flows: Vec::new(),
            ground_of: HashMap::new(), speeds: HashMap::new(), bump: true, fight: None, contest: None, level,
        };
        let everything = groups(1, u32::MAX);
        for b in sim.level.blocks.iter().filter(|b| !b.ghost) {
            let mut c = block_collider(b).translation(v(b.at)).rotation(q(b.rot).to_scaled_axis()).collision_groups(everything);
            if b.flow != 0.0 {
                c = c.active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
            }
            let h = sim.world.insert_collider(c, None);
            if b.flow != 0.0 {
                sim.flows.push((h, b.flow));
            }
            sim.ground_of.insert(h, b.ground);
        }
        for b in &sim.level.buttons {
            // The plate itself is just a low bump.
            let turn = Quat::from_rotation_arc(Vec3::Y, b.way);
            let c = ColliderBuilder::cuboid(b.size * 0.5, 0.1, b.size * 0.5).position(RPose::from_parts(v(b.at - b.way * 0.1), q(turn))).friction(0.9).friction_combine_rule(CoefficientCombineRule::Multiply).collision_groups(everything);
            sim.world.insert_collider(c, None);
        }
        for p in &sim.level.props {
            let b = &p.block;
            let body = sim.world.insert_body(RigidBodyBuilder::dynamic().translation(v(b.at)).rotation(q(b.rot).to_scaled_axis()).ccd_enabled(false));
            let h = sim.world.insert_collider(block_collider(b).density(p.density).collision_groups(everything), Some(body));
            sim.ground_of.insert(h, b.ground);
            sim.props.push(body);
        }
        for pin in &sim.level.pins {
            let anchor = match pin.a {
                Some(a) => sim.props[a],
                None => sim.world.insert_body(RigidBodyBuilder::fixed()),
            };
            let other = sim.props[pin.b];
            let local = |h: RigidBodyHandle, sim: &Self| {
                let pose = sim.pose(h);
                (pose.rot.inverse() * (pin.at - pose.at), pose.rot.inverse() * pin.axis)
            };
            let ((pa, xa), (pb, xb)) = (local(anchor, &sim), local(other, &sim));
            let joint = GenericJointBuilder::new(JointAxesMask::LOCKED_REVOLUTE_AXES).local_axis1(v(xa)).local_axis2(v(xb)).local_anchor1(v(pa)).local_anchor2(v(pb)).contacts_enabled(false);
            sim.world.insert_impulse_joint(anchor, other, joint.build());
        }
        for m in &sim.level.movers {
            let b = &m.block;
            let body = sim.world.insert_body(RigidBodyBuilder::kinematic_position_based().translation(v(b.at)).rotation(q(b.rot).to_scaled_axis()));
            let h = sim.world.insert_collider(block_collider(b).collision_groups(everything), Some(body));
            sim.ground_of.insert(h, b.ground);
            sim.movers.push((body, 0.0, 0.0));
        }
        sim
    }

    /// Makes the surroundings solid: `still` never moves, each of `loose` is one thing that can
    /// be knocked about. A loose thing's parts are placed around its `Pose`.
    pub fn surround(&mut self, still: impl IntoIterator<Item = Thing>, loose: impl IntoIterator<Item = (Pose, Vec<Thing>)>) {
        for t in still {
            let Some(c) = t.collider() else { continue };
            let h = self.world.insert_collider(c, None);
            self.ground_of.insert(h, t.ground);
        }
        for (pose, things) in loose {
            // Asleep until something bumps into it, so a full shelf costs nothing.
            let body = self.world.insert_body(RigidBodyBuilder::dynamic().translation(v(pose.at)).rotation(q(pose.rot).to_scaled_axis()).linear_damping(0.1).angular_damping(0.6).sleeping(true));
            let volume: f32 = things.iter().map(Thing::volume).sum();
            let density = 0.05_f32.min(LOOSE_MASS / volume.max(0.01));
            for t in &things {
                let Some(c) = t.collider() else { continue };
                let h = self.world.insert_collider(c.density(density), Some(body));
                self.ground_of.insert(h, t.ground);
            }
            self.props.push(body);
            self.stirred.push(false);
        }
    }

    /// Whether prop `i` may be somewhere else than where it began.
    pub fn prop_moved(&self, i: usize) -> bool {
        i.checked_sub(self.level.props.len()).and_then(|i| self.stirred.get(i)).copied().unwrap_or(true)
    }

    /// How far a straight look from `from` towards `to` gets before something solid that is
    /// not a machine: 1 = all the way.
    pub fn sight(&self, from: Vec3, to: Vec3) -> f32 {
        let ray = Ray::new(v(from), v(to - from));
        self.world.cast_ray(&ray, 1.0, true, QueryFilter::default().groups(groups(1, 1))).map_or(1.0, |(_, t)| t)
    }

    /// Whether machines added from now on bump into each other.
    pub fn set_bump(&mut self, bump: bool) {
        self.bump = bump;
    }

    fn pose(&self, h: RigidBodyHandle) -> Pose {
        let p = self.world.bodies[h].position();
        Pose { at: g(p.translation), rot: gq(&p.rotation) }
    }

    /// Where a build starts: centred on the start mat, standing on it, turned by nothing.
    pub fn spawn_pose(level: &Level, build: &Build, lane: f32) -> Pose {
        let (lo, hi) = build.bounds().unwrap_or((IVec3::ZERO, IVec3::ZERO));
        let mid = (lo + hi).as_vec3() * 0.5;
        Pose { at: level.start + vec3(-mid.x, 0.05 - build.floor(), lane - mid.z), rot: Quat::IDENTITY }
    }

    /// Puts a machine on the start mat, `lane` studs to the side. Returns its number.
    pub fn add_machine(&mut self, build: Build, lane: f32) -> usize {
        let spawn = Self::spawn_pose(&self.level, &build, lane);
        self.stand(build, spawn)
    }

    fn stand(&mut self, build: Build, spawn: Pose) -> usize {
        let index = self.machines.len();
        let member = 2u32 << (index % 24);
        let collide = groups(member, if self.bump { u32::MAX } else { 1 | member });
        let skeleton = build.skeleton();
        let mut handles = Vec::with_capacity(skeleton.bodies);
        // Spinning halves get a little extra inertia: it keeps geared shafts calm.
        // Most of it is against wobbling; about its own axis a shaft must stay easy to turn, or a
        // motor could never bring a high gear up to speed.
        let couplings = couplings(&build, &skeleton.body, &[]);
        let geared = geared(&couplings);
        let mut armature: Vec<Option<(Vec3, Vec3)>> = vec![None; skeleton.bodies];
        for (i, j) in &skeleton.joints {
            let p = &build.parts[*i];
            let d = build.joint(*i, *j);
            if matches!(d.kind, JointKind::Spin { .. } | JointKind::Universal) {
                armature[skeleton.body[*i][d.b as usize]] = Some((p.point(d.at), p.orient().applyf(d.axis).abs()));
            }
        }
        for b in 0..skeleton.bodies {
            let mut body = RigidBodyBuilder::dynamic().translation(v(spawn.at)).rotation(q(spawn.rot).to_scaled_axis()).can_sleep(false).allow_fast_rotation(true).additional_solver_iterations(4);
            if let Some((at, axis)) = armature[b] {
                let turn = if geared.contains(&b) { GEARED_TURN } else { SHAFT_WOBBLE };
                body = body.additional_mass_properties(MassProperties::new(v(at), 0.05, v(Vec3::splat(SHAFT_WOBBLE) + axis * (turn - SHAFT_WOBBLE))));
            }
            handles.push(self.world.insert_body(body));
        }
        let mut treads = Vec::new();
        let mut shells = Vec::new();
        for (i, p) in build.parts.iter().enumerate() {
            let d = p.def();
            let stuff = p.material.stuff();
            let steel = p.material == Material::Steel || matches!(p.def().family, Family::Weights) && p.def().density.is_some_and(|d| d > 2.0);
            let mut belt = Vec::new();
            for c in &d.collide {
                let mut col = ColliderBuilder::new(solid_shape(c.solid)).position(RPose::from_parts(v(p.point(c.at)), q(collide_turn(p.orient(), c.solid))))
                    .mass(collide_mass(p, c)).friction(c.friction.unwrap_or(stuff.friction)).friction_combine_rule(CoefficientCombineRule::Multiply)
                    .restitution(if d.bounce > 0.0 { d.bounce } else if c.friction.is_some() { 0.2 } else { stuff.bounce }).collision_groups(collide).user_data(if steel { STEEL } else { 0 });
                if matches!(d.device, Some(Device::Tread { .. })) {
                    col = col.active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
                }
                let h = self.world.insert_collider(col, Some(handles[skeleton.body[i][c.node as usize]]));
                belt.push(h);
            }
            if matches!(d.device, Some(Device::Tread { .. })) {
                treads.push((i, belt.clone()));
            }
            if let Some(f) = &mut self.fight { f.owner.extend(belt.iter().map(|h| (*h, (index, i)))) }
            shells.push(belt);
        }
        let wet = wet_cells(&build, &skeleton.body);
        let mut joints = HashMap::new();
        for (i, j) in &skeleton.joints {
            let d = build.joint(*i, *j);
            let (a, b) = (handles[skeleton.body[*i][d.a as usize]], handles[skeleton.body[*i][d.b as usize]]);
            joints.insert((*i, *j), self.world.insert_impulse_joint(a, b, joint_of(&build, *i, *j, ease(&geared, skeleton.body[*i][d.b as usize])).build()));
        }
        let end = |id: PartId| {
            let i = build.index(id)?;
            let p = &build.parts[i];
            Some((i, End::Body(skeleton.body[i][0], p.point(p.def().tie?))))
        };
        let ropes: Vec<RopeState> = build.ropes.iter().filter_map(|r| {
            let ((i, a), (j, b)) = (end(r.a)?, end(r.b)?);
            let far = match (a, b) { (End::Body(_, a), End::Body(_, b)) => a.distance(b), _ => 0.0 };
            let winch = [i, j].map(|k| matches!(build.parts[k].def().device, Some(Device::Winch { .. })).then_some(k));
            let length = if r.kind == RopeKind::Bungee { far * 0.85 } else { far };
            Some(RopeState { a, b, tied: [Some(i), Some(j)], length: (length + r.slack).max(0.3), kind: r.kind, winch, grapple: None, tension: 0.0 })
        }).collect();
        let receiver = build.parts.iter().position(|p| p.def().device == Some(Device::Receiver));
        self.machines.push(Machine {
            states: vec![DeviceState::default(); build.parts.len()],
            released: Vec::new(), live: vec![true; build.parts.len()], wounds: battle::Wounds::new(&build, spawn), shells,
            pad: Pad::default(), spawn, finished: None, fell: false, check: 0, rescues: 0, coins: 0, body_of: skeleton.body, handles, joints, coupled: coupled(&couplings), couplings, drives: Vec::new(), tied: ropes.clone(), ropes,
            memory: Default::default(), channels: [0.0; CHANNELS], treads, receiver, hold: 0.0, charge: 1.0, wet, splashed: false, build,
        });
        index
    }

    pub fn remove_all_machines(&mut self) {
        for m in self.machines.drain(..) {
            for h in m.handles {
                self.speeds.remove(&h);
                self.world.remove_body_with_colliders(h, true);
            }
        }
    }

    /// Things stuck deep inside each other push each other out harder and harder, until there are
    /// no numbers for it any more. Nothing in a toy box needs to be this fast.
    fn calm_down(&mut self) {
        // Only those are touched that need it: the engine looks again at every body that is.
        let fast: Vec<_> = self.world.bodies.iter().filter(|(_, b)| b.is_dynamic() && !(b.linvel().length_squared() <= TOP_SPEED * TOP_SPEED && b.angvel().length_squared() <= TOP_SPIN * TOP_SPIN)).map(|(h, _)| h).collect();
        for h in fast {
            let b = &mut self.world.bodies[h];
            let (v, w) = (b.linvel().clamp_length_max(TOP_SPEED), b.angvel().clamp_length_max(TOP_SPIN));
            b.set_linvel(if v.is_finite() { v } else { Vector::ZERO }, true);
            b.set_angvel(if w.is_finite() { w } else { Vector::ZERO }, true);
        }
    }

    /// One tick (1/60 s).
    pub fn step(&mut self) {
        self.time += DT;
        let mut belts = Belts::default();
        // The top of a conveyor moves the way a track's underside does not.
        belts.0.extend(self.flows.iter().map(|(h, speed)| (*h, (Vector::new(0.0, 0.0, 1.0), -speed))));
        for m in 0..self.machines.len() {
            self.think(m, &mut belts);
        }
        for _ in 0..SUBSTEPS {
            self.push_movers();
            for m in 0..self.machines.len() {
                self.forces(m);
            }
            self.float_props();
            self.world.step_with_events(&belts, &());
            self.calm_down();
            for m in 0..self.machines.len() {
                drivetrain(&mut self.world, &mut self.machines[m]);
            }
            self.clash();
        }
        let own = self.level.props.len();
        // New bodies wake in their first step whatever they are told: put them back to bed.
        let begun = self.time > DT * 2.5;
        for (h, stirred) in self.props[own..].iter().zip(&mut self.stirred) {
            let body = &mut self.world.bodies[*h];
            if begun { *stirred |= !body.is_sleeping() } else { body.sleep() }
        }
        self.listen();
        self.mend_and_break();
        self.judge();
    }

    /// How far apart the two ends of a joint are (studs).
    fn gap(&self, machine: usize, i: usize, j: usize) -> f32 {
        let m = &self.machines[machine];
        let (p, d) = (&m.build.parts[i], m.build.joint(i, j));
        let [a, b] = [d.a, d.b].map(|n| self.pose(m.handles[m.body_of[i][n as usize]]));
        let at = p.point(d.at);
        let mut gap = b.point(at) - a.point(at);
        if matches!(d.kind, JointKind::Slide { .. } | JointKind::Shock { .. }) {
            let rail = a.rot * p.orient().applyf(d.axis);
            gap -= rail * gap.dot(rail);
        }
        gap.length()
    }

    /// Runs until `seconds` have passed.
    pub fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * RATE).round() as usize {
            self.step();
        }
    }

    // ------------------------------------------------------------ signals and devices

    fn think(&mut self, index: usize, belts: &mut Belts) {
        let mut m = std::mem::replace(&mut self.machines[index], Machine::empty());
        let live = m.receiver.is_some() && m.wounds.out.is_none() && m.wounds.stun <= 0.0;
        m.wounds.stun -= DT;
        for c in 0..CHANNELS {
            if let Some(channel) = m.build.channels.get(c) {
                m.channels[c] = if live { m.memory[c].step(channel, &m.pad, DT) } else { 0.0 };
            }
        }
        // Sensors see the world, then gates see last tick's signals.
        for i in 0..m.build.parts.len() {
            let p = &m.build.parts[i];
            let Some(device) = p.def().device else { continue };
            if !live || !m.live[i] {
                // Out of power, or lying somewhere by itself.
                (m.states[i].input, m.states[i].output) = (0.0, 0.0);
                continue;
            }
            let read = |source: Source| match source {
                Source::Channel(c) => m.channels.get(c as usize).copied().unwrap_or(0.0),
                Source::Part(id) => m.build.index(id).map_or(0.0, |k| m.states[k].output),
            };
            let inputs: Vec<f32> = m.build.wires.iter().filter(|w| w.to == p.id).map(|w| read(w.from) * w.gain).collect();
            let sum = inputs.iter().sum::<f32>().clamp(-1.0, 1.0);
            let most = inputs.iter().fold(0.0_f32, |a, b| if b.abs() > a.abs() { *b } else { a });
            let look = |reach: f32| {
                let pose = self.pose(m.handles[m.body_of[i][0]]);
                let (from, dir) = (pose.point(p.point(vec3(0.5, 0.0, 0.0))), pose.rot * p.orient().applyf(Vec3::X));
                let own = &m.handles;
                let foreign = |_: ColliderHandle, c: &Collider| c.parent().is_none_or(|b| !own.contains(&b));
                self.world.cast_ray(&Ray::new(v(from), v(dir)), reach, true, QueryFilter::default().predicate(&foreign)).map(|(_, d)| d)
            };
            let output = match device {
                Device::Bumper => look(0.35).is_some() as u8 as f32,
                Device::Eye { .. } => look(p.tune).is_some() as u8 as f32,
                Device::Tilt => {
                    let nose = self.pose(m.handles[m.body_of[i][0]]).rot * Vec3::X;
                    (nose.y.asin() / std::f32::consts::FRAC_PI_4).clamp(-1.0, 1.0)
                }
                Device::Wobble => (self.time / p.tune.max(0.1) * std::f32::consts::TAU).sin(),
                Device::Toggle => {
                    let s = &mut m.states[i];
                    if sum > 0.5 && !s.was_on { s.at = 1.0 - s.at }
                    s.was_on = sum > 0.5;
                    s.at
                }
                Device::Dice => {
                    // The same run gives the same luck, so replays and friends agree.
                    let s = &mut m.states[i];
                    if sum > 0.5 && !s.was_on {
                        let mut x = (self.time * RATE) as u32 ^ (p.id.wrapping_mul(0x9E37_79B9));
                        for k in [13, 17, 5] { x ^= if k == 17 { x >> k } else { x << k } }
                        s.at = (x >> 8) as f32 / 8_388_608.0 - 1.0;
                    }
                    s.was_on = sum > 0.5;
                    s.at
                }
                Device::Speedo => {
                    let body = m.handles[m.body_of[i][0]];
                    let pose = self.pose(body);
                    (self.speed_at(Some(body), pose.point(p.centre())).dot(pose.rot * p.orient().applyf(Vec3::X)) / p.tune.max(1.0)).clamp(-1.0, 1.0)
                }
                Device::Timer => ((self.time / p.tune.max(0.1)).fract() < 0.5) as u8 as f32,
                Device::And => if inputs.is_empty() { 0.0 } else { inputs.iter().copied().fold(1.0, |a: f32, b| if b.abs() < a.abs() { b } else { a }) },
                Device::Or => most,
                Device::Not => 1.0 - most.abs().min(1.0),
                _ => 0.0,
            };
            m.states[i].output = output;
            m.states[i].input = sum;
        }
        // Everyone shares the batteries.
        let (mut need, mut have, mut batteries) = (0.0, 0.0, 0.0);
        for ((p, s), live) in m.build.parts.iter().zip(&m.states).zip(&m.live) {
            if *live && let Some(d) = p.def().device {
                need += d.draw() * s.input.abs() * if matches!(d.tuning(), Some(("Power", ..))) { p.tune } else { 1.0 };
                have += d.supply();
                if matches!(d, Device::Battery { .. }) { batteries += d.supply() }
            }
        }
        m.charge = crate::build::strength(need, have, batteries);
        m.drives.clear();
        for i in 0..m.build.parts.len() {
            self.act(&mut m, i, belts);
            self.strike(&mut m, index, i);
        }
        self.machines[index] = m;
    }

    fn act(&mut self, m: &mut Machine, i: usize, belts: &mut Belts) {
        let p = &m.build.parts[i];
        let Some(device) = p.def().device else { return };
        let charge = m.charge;
        let input = m.states[i].input;
        let body = m.handles[m.body_of[i][0]];
        let back = matches!(device, Device::Ratchet { .. }) && {
            let [a, b] = [0, 1].map(|n| g(self.world.bodies[m.handles[m.body_of[i][n]]].angvel()));
            (b - a).dot(self.pose(body).rot * p.orient().applyf(p.def().joints[0].axis)) < 0.05
        };
        let racing = self.contest.is_some() && matches!(device, Device::Motor { .. });
        let spin = if racing {
            let [a, b] = [0, 1].map(|n| g(self.world.bodies[m.handles[m.body_of[i][n]]].angvel()));
            (b - a).dot(self.pose(body).rot * p.orient().applyf(p.def().joints[0].axis))
        } else { 0.0 };
        // A motor on a drivetrain is left out here, and worked out with that.
        let ends = (p.def().nodes > 1).then(|| (m.body_of[i][0], m.body_of[i][1]));
        let train = ends.filter(|(a, b)| a != b && (m.coupled.contains(a) || m.coupled.contains(b)) && m.joints.contains_key(&(i, 0)));
        let axis = p.def().joints.first().map_or(Vec3::X, |d| p.orient().applyf(d.axis));
        let turned = train.map_or(0.0, |(a, b)| {
            let [a, b] = [a, b].map(|b| gq(self.world.bodies[m.handles[b]].rotation()));
            let q = a.inverse() * b;
            let half = q.xyz().dot(axis).atan2(q.w);
            // The short way round.
            (2.0 * half + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
        });
        let mut drives = Vec::new();
        let mut on_train = |speed: f32, stiff: f32, torque: f32| if let Some((case, shaft)) = train { drives.push(Drive { case, shaft, axis, speed, stiff, torque }) };
        let mut motor = |axis: JointAxis, set: &dyn Fn(&mut rapier3d::prelude::GenericJoint)| {
            if let Some(j) = m.joints.get(&(i, 0)).and_then(|h| self.world.impulse_joints.get_mut(*h, true)) {
                j.data.set_motor_model(axis, MotorModel::ForceBased);
                set(&mut j.data);
            }
        };
        match device {
            Device::Motor { torque, speed } => {
                let torque = torque * charge.max(0.05) * p.tune.max(0.1);
                // Full torque up to three quarters of top speed; at rest it is a brake.
                let stiff = if input.abs() < 0.02 { torque / speed * 40.0 } else { torque / speed * 4.0 };
                // In races and ball games a wheel that still spins rolls out and brakes softly: with
                // all its strength at once, letting go would throw a light machine on its nose.
                let torque = if racing && spin * input <= 0.0 { torque / charge.max(1.0) } else { torque };
                let torque = if racing && (input.abs() < 0.02 || spin * input < 0.0) && spin.abs() > speed * 0.12 { torque * if input.abs() < 0.02 { 0.22 } else { 0.5 } } else { torque };
                let speed = input * speed * charge.sqrt() * p.tune.max(0.1);
                on_train(speed, stiff, torque);
                motor(JointAxis::AngX, &|j| {
                    j.set_motor_velocity(JointAxis::AngX, speed, stiff);
                    j.set_motor_max_force(JointAxis::AngX, if train.is_some() { 0.0 } else { torque });
                });
            }
            Device::Servo { torque, speed, .. } => {
                let want = input * p.tune.to_radians();
                let torque = torque * charge.max(1.0);
                let s = &mut m.states[i];
                s.at += (want - s.at).clamp(-speed * charge * DT, speed * charge * DT);
                let at = s.at;
                let (spring, damping) = (torque * 9.0, torque * 0.35);
                // As a speed to be after, with the spring worked out for the end of the step.
                let stiff = damping + SUB * spring;
                on_train(spring * (at - turned) / stiff, stiff, torque);
                motor(JointAxis::AngX, &|j| {
                    j.set_motor_position(JointAxis::AngX, at, spring, damping);
                    j.set_motor_max_force(JointAxis::AngX, if train.is_some() { 0.0 } else { torque });
                });
            }
            Device::Piston { force, travel, speed, kicks } => {
                let force = force * charge.max(1.0);
                let want = if kicks { input.max(0.0) } else { input.max(0.0).max((input < 0.0) as u8 as f32 * 0.0) } * travel;
                let s = &mut m.states[i];
                let rate = if kicks && want < s.at { 3.0 } else { speed };
                s.at += (want - s.at).clamp(-rate * charge * DT, rate * charge * DT);
                let at = s.at;
                if kicks && input > 0.5 && !s.was_on {
                    self.events.push(Event::Kick { at: g(self.world.bodies[body].center_of_mass()) });
                }
                s.was_on = input > 0.5;
                motor(JointAxis::LinX, &|j| {
                    j.set_motor_position(JointAxis::LinX, at, force * 14.0, force * 0.5);
                    j.set_motor_max_force(JointAxis::LinX, force);
                });
            }
            Device::Ratchet { torque } => {
                let hold = if back { torque } else { 0.4 };
                on_train(0.0, torque * 20.0, hold);
                motor(JointAxis::AngX, &|j| {
                    j.set_motor_velocity(JointAxis::AngX, 0.0, torque * 20.0);
                    j.set_motor_max_force(JointAxis::AngX, if train.is_some() { 0.0 } else { hold });
                });
            }
            Device::Popper { force } if input > 0.5 => {
                if let Some(h) = m.joints.remove(&(i, 0)) {
                    m.released.push((i, 0));
                    self.world.impulse_joints.remove(h, true);
                    let pose = self.pose(body);
                    let (at, out) = (pose.point(p.point(p.def().joints[0].at)), pose.rot * p.orient().applyf(Vec3::X));
                    let other = m.handles[m.body_of[i][1]];
                    if other != body {
                        // A crumb is not shot off like a bullet: it would go through walls.
                        let force = force.min(POP_SPEED / (self.give(Some(body), at, out) + self.give(Some(other), at, out)).max(1e-6));
                        self.world.bodies[body].apply_impulse_at_point(v(-out * force), v(at), true);
                        self.world.bodies[other].apply_impulse_at_point(v(out * force), v(at), true);
                    }
                    m.states[i].output = 1.0;
                    self.events.push(Event::Pop { at });
                }
            }
            Device::Tread { speed, .. } => {
                let s = &mut m.states[i];
                let want = input * speed * charge * p.tune.max(0.1);
                s.at += (want - s.at).clamp(-30.0 * DT, 30.0 * DT);
                let side = self.pose(body).rot * p.orient().applyf(Vec3::Z);
                for (k, colliders) in &m.treads {
                    if *k == i {
                        belts.0.extend(colliders.iter().map(|c| (*c, (v(side), s.at))));
                    }
                }
            }
            Device::Rocket { burn, .. } => {
                let s = &mut m.states[i];
                if input > 0.5 && s.at == 0.0 {
                    self.events.push(Event::Rocket { at: g(self.world.bodies[body].center_of_mass()) });
                }
                if (input > 0.5 || s.at > 0.0) && s.at < burn {
                    s.at += DT;
                    s.output = 1.0;
                }
            }
            Device::Grapple { reach, .. } => {
                let have = m.ropes.iter().position(|r| r.grapple == Some(i));
                let fire = input > 0.5 && !m.states[i].was_on;
                m.states[i].was_on = input > 0.5;
                match have {
                    Some(k) if input < -0.5 => { m.ropes.remove(k); }
                    None if fire => {
                        let pose = self.pose(body);
                        let (from, dir) = (pose.point(p.point(vec3(1.6, 0.0, 0.0))), pose.rot * p.orient().applyf(Vec3::X));
                        let own = &m.handles;
                        let foreign = |_: ColliderHandle, c: &Collider| c.parent().is_none_or(|b| !own.contains(&b));
                        let hit = self.world.cast_ray(&Ray::new(v(from), v(dir)), reach, true, QueryFilter::default().predicate(&foreign));
                        let at = from + dir * hit.map_or(reach, |h| h.1);
                        self.events.push(Event::Grapple { at, hit: hit.is_some() });
                        if let Some((c, far)) = hit {
                            let end = match self.world.colliders[c].parent() {
                                Some(b) => { let pose = self.pose(b); End::Other(b, pose.rot.inverse() * (at - pose.at)) }
                                None => End::World(at),
                            };
                            let tie = p.point(p.def().tie.unwrap_or(Vec3::ZERO));
                            m.ropes.push(RopeState { a: End::Body(m.body_of[i][0], tie), b: end, tied: [Some(i), None], length: far + 0.2, kind: RopeKind::Rope, winch: [Some(i), None], grapple: Some(i), tension: 0.0 });
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        m.drives.extend(drives);
    }

    fn end(&self, m: &Machine, end: End) -> (Vec3, Option<RigidBodyHandle>) {
        match end {
            End::Body(b, local) => (self.pose(m.handles[b]).point(local), Some(m.handles[b])),
            End::Other(b, local) => (self.pose(b).point(local), Some(b)),
            End::World(at) => (at, None),
        }
    }

    fn push(&mut self, body: RigidBodyHandle, force: Vec3, at: Vec3) {
        self.world.bodies[body].apply_impulse_at_point(v(force * SUB), v(at), true);
    }

    /// How readily `body` gives way at `at` to a push along `dir`, in speed for a unit of impulse.
    fn give(&self, body: Option<RigidBodyHandle>, at: Vec3, dir: Vec3) -> f32 {
        body.map_or(0.0, |b| {
            let b = &self.world.bodies[b];
            if !b.is_dynamic() { return 0.0 }
            let lever = v((at - g(b.center_of_mass())).cross(dir));
            b.mass_properties().effective_inv_mass.x + lever.dot(b.mass_properties().effective_world_inv_inertia * lever)
        })
    }

    fn speed_at(&self, body: Option<RigidBodyHandle>, at: Vec3) -> Vec3 {
        body.map_or(Vec3::ZERO, |b| g(self.world.bodies[b].velocity_at_point(v(at))))
    }

    /// Everything that is a plain push: ropes, fans, magnets, water, wind.
    fn forces(&mut self, index: usize) {
        let mut m = std::mem::replace(&mut self.machines[index], Machine::empty());
        for r in 0..m.ropes.len() {
            let rope = m.ropes[r];
            let ((a, ba), (b, bb)) = (self.end(&m, rope.a), self.end(&m, rope.b));
            let mut length = rope.length;
            for i in rope.winch.into_iter().flatten() {
                let (force, speed) = match m.build.parts[i].def().device {
                    Some(Device::Winch { force, speed }) => (force * m.build.parts[i].tune, speed),
                    Some(Device::Grapple { force, speed, .. }) => (force, speed),
                    _ => continue,
                };
                let input = m.states[i].input;
                // It stalls when the load is too much, but never lets go.
                if input > 0.02 && rope.tension < force * m.charge {
                    length -= input * speed * m.charge * SUB;
                } else if input < -0.02 && rope.grapple.is_none() {
                    length -= input * speed * SUB;
                }
            }
            length = length.max(0.4);
            let line = b - a;
            let far = line.length().max(1e-4);
            let dir = line / far;
            let apart = (self.speed_at(bb, b) - self.speed_at(ba, a)).dot(dir);
            let (k, c) = if rope.kind == RopeKind::Bungee { (140.0, 4.0) } else { (3500.0, 70.0) };
            let stretch = far - length;
            // Worked out for the end of the step: a stiff rope would shake light parts to bits.
            let give = self.give(ba, a, dir) + self.give(bb, b, dir);
            let tension = if stretch > 0.0 { ((k * (stretch + apart * SUB) + c * apart) / (1.0 + (c + k * SUB) * SUB * give)).clamp(0.0, 9000.0) } else { 0.0 };
            if tension > 0.0 {
                if let Some(h) = ba { self.push(h, dir * tension, a); }
                if let Some(h) = bb { self.push(h, -dir * tension, b); }
            }
            m.ropes[r].length = length;
            m.ropes[r].tension = tension;
        }
        for i in 0..m.build.parts.len() {
            let p = &m.build.parts[i];
            let d = p.def();
            if d.device.is_none() && d.lift == 0.0 && d.sail == 0.0 && d.drag == 0.0 {
                continue;
            }
            let body = m.handles[m.body_of[i][0]];
            let pose = self.pose(body);
            let front = pose.rot * p.orient().applyf(Vec3::X);
            let centre = pose.point(p.centre());
            let input = m.states[i].input * m.charge;
            if d.lift > 0.0 {
                self.push(body, Vec3::Y * d.lift, pose.point(p.point(vec3(0.0, 2.0, 0.0))));
            }
            if d.sail > 0.0 || d.drag > 0.0 {
                let vel = self.speed_at(Some(body), centre);
                let n = if d.drag > 0.0 { vel.normalize_or_zero() } else { pose.rot * p.orient().applyf(vec3(d.pitch.sin(), d.pitch.cos(), 0.0)) };
                // Worked out for the end of the step: drag may stop a light part, never turn it round.
                let thick = if self.level.water.iter().any(|w| w.holds(centre)) { SAIL_IN_WATER } else { 1.0 };
                let c = 0.25 * (d.sail + d.drag) * vel.length() * thick;
                let give = self.give(Some(body), centre, n);
                let push = (-c * vel.dot(n) / (1.0 + c * SUB * give)).clamp(-6000.0, 6000.0);
                self.push(body, n * push, centre);
                if d.flex > 0.0 {
                    // It can only throw the water back so fast.
                    let ahead = self.speed_at(Some(body), centre).dot(front);
                    self.push(body, front * push.abs() * d.flex * (1.0 - ahead / FIN_SPEED).clamp(0.0, 1.0), centre);
                }
            }
            match d.device {
                Some(Device::Fan { force, water }) if input != 0.0 => {
                    let wet = self.level.water.iter().any(|w| w.holds(centre));
                    if wet == water {
                        // Wind can only push as fast as it blows.
                        let ahead = self.speed_at(Some(body), centre).dot(front * input.signum());
                        self.push(body, front * force * input * p.tune * (1.0 - ahead / 45.0).clamp(0.0, 1.2), centre);
                    }
                }
                Some(Device::Rocket { force, burn }) if m.states[i].at > 0.0 && m.states[i].at < burn => {
                    // A rocket on hardly anything only whirls about; past a point it stops adding to that.
                    let whirl = self.world.bodies[body].angvel().length();
                    self.push(body, front * force * (2.0 - whirl / WHIRL).clamp(0.0, 1.0), centre);
                }
                Some(Device::Magnet { force, reach }) if input > 0.05 => self.stick(&m, body, pose.point(p.point(vec3(0.5, 0.0, 0.0))), force * input, reach, true),
                Some(Device::Sticky { force }) if input > 0.05 => self.stick(&m, body, pose.point(p.point(vec3(0.5, 0.0, 0.0))), force * input, 0.4, false),
                Some(Device::Lifter { force }) if input > 0.02 => self.push(body, Vec3::Y * force * input * p.tune, centre),
                Some(Device::Repel { force, reach }) if input.abs() > 0.02 => {
                    let from = pose.point(p.point(vec3(0.5, 0.0, 0.0)));
                    let own = &m.handles;
                    let foreign = |_: ColliderHandle, c: &Collider| c.parent().is_none_or(|b| !own.contains(&b));
                    let hit = self.world.cast_ray(&Ray::new(v(from), v(front)), reach, true, QueryFilter::default().predicate(&foreign));
                    if let Some((c, far)) = hit {
                        let other = self.world.colliders[c].parent();
                        let away = (self.speed_at(Some(body), from) - self.speed_at(other, from)).dot(front);
                        // A soft cushion: firmer when close, and it swallows its own bouncing.
                        let push = ((1.0 - far / reach) * force + away * force * 0.06).clamp(0.0, force * 1.5) * input.abs() * p.tune;
                        self.push(body, -front * push, from);
                        if let Some(o) = other.filter(|o| self.world.bodies[*o].is_dynamic()) { self.push(o, front * push, from + front * far); }
                    }
                }
                Some(Device::Flywheel { torque }) if input != 0.0 => {
                    // It can only spin up so far, so it tips a machine but never whirls it.
                    let side = pose.rot * p.orient().applyf(Vec3::Z);
                    let spin = g(self.world.bodies[body].angvel()).dot(side) * input.signum();
                    self.world.bodies[body].apply_torque_impulse(v(side * input * torque * p.tune * (1.0 - spin / 7.0).clamp(0.0, 1.0) * SUB), true);
                }
                Some(Device::Gyro { torque }) if m.live[i] => {
                    let spin = g(self.world.bodies[body].angvel());
                    let up = pose.rot * Vec3::Y;
                    // Never more than stops the wobble: a light machine must not be shaken by it.
                    let tip = vec3(spin.x, 0.0, spin.z);
                    let turn = tip.normalize_or_zero();
                    let give = v(turn).dot(self.world.bodies[body].mass_properties().effective_world_inv_inertia * v(turn));
                    let hold = torque * 0.25;
                    let t = (up.cross(Vec3::Y) * torque * 2.5 - tip * hold) / (1.0 + (hold + torque * 2.5 * SUB) * SUB * give);
                    let t = t.clamp_length_max(torque);
                    self.world.bodies[body].apply_torque_impulse(v(t * SUB), true);
                }
                _ => {}
            }
        }
        if !self.level.winds.is_empty() {
            for (b, local, volume) in &m.wet {
                let h = m.handles[*b];
                let at = self.pose(h).point(*local);
                if let Some(w) = self.level.winds.iter().find(|w| w.zone.holds(at)) {
                    let push = (w.blow - self.speed_at(Some(h), at)).dot(w.blow.normalize_or_zero()).max(0.0) * 0.32 * volume.min(1.0);
                    self.push(h, w.blow.normalize_or_zero() * push, at);
                }
            }
        }
        if !self.level.water.is_empty() {
            let mut touching = false;
            for (b, local, volume) in &m.wet {
                let h = m.handles[*b];
                let at = self.pose(h).point(*local);
                if let Some(push) = self.buoyancy(h, at, *volume) {
                    touching = true;
                    self.push(h, push, at);
                }
            }
            if touching && !m.splashed {
                let at = self.pose(m.handles[0]).point(m.build.centre_guess());
                self.events.push(Event::Splash { at });
            }
            m.splashed = touching;
        }
        self.machines[index] = m;
    }

    /// Pulls a gripping face towards the nearest surface it can hold.
    fn stick(&mut self, m: &Machine, body: RigidBodyHandle, face: Vec3, force: f32, reach: f32, steel_only: bool) {
        let own = &m.handles;
        let ok = |_: ColliderHandle, c: &Collider| c.parent().is_none_or(|b| !own.contains(&b)) && (!steel_only || c.user_data & STEEL != 0);
        let Some((c, near)) = self.world.project_point(v(face), reach, true, QueryFilter::default().predicate(&ok)) else { return };
        let other = self.world.colliders[c].parent();
        let to = g(near.point) - face;
        let far = to.length();
        let normal = if far > 0.02 { to / far } else { return };
        let pull = normal * force * (1.0 - far / (reach * 1.1)).max(0.0);
        self.push(body, pull, face);
        // A held face does not slide either.
        if far < 0.3 {
            let slip = self.speed_at(Some(body), face) - self.speed_at(other, face);
            let side = slip - normal * slip.dot(normal);
            let give = self.give(Some(body), face, side.normalize_or_zero());
            let hold = force * 0.25;
            self.push(body, (-side * hold / (1.0 + hold * SUB * give)).clamp_length_max(force), face);
        }
        if let Some(o) = other.filter(|o| self.world.bodies[*o].is_dynamic()) {
            self.push(o, -pull, face);
        }
    }

    fn buoyancy(&self, body: RigidBodyHandle, at: Vec3, volume: f32) -> Option<Vec3> {
        let w = self.level.water.iter().find(|w| w.holds(at - Vec3::Y * 0.5))?;
        let under = (w.hi.y - at.y + 0.5).clamp(0.0, 1.0);
        let vel = self.speed_at(Some(body), at);
        Some((Vec3::Y * GRAVITY * self.level.gravity * WATER - vel * (0.35 + 0.05 * vel.length())) * volume * under)
    }

    fn float_props(&mut self) {
        if self.level.water.is_empty() {
            return;
        }
        for i in 0..self.level.props.len() {
            let (h, b) = (self.props[i], self.level.props[i].block);
            let pose = self.pose(h);
            let quarter = b.size * vec3(0.3, 0.0, 0.3);
            for s in [vec3(1., 0., 1.), vec3(-1., 0., 1.), vec3(1., 0., -1.), vec3(-1., 0., -1.)] {
                let at = pose.point(quarter * s);
                if let Some(push) = self.buoyancy(h, at, b.size.x * b.size.y * b.size.z * 0.25) {
                    self.push(h, push, at);
                }
            }
        }
    }

    // ------------------------------------------------------------ the level

    fn push_movers(&mut self) {
        for (i, (h, phase, round)) in self.movers.iter_mut().enumerate() {
            let m = &self.level.movers[i];
            let step = SUB / m.time.max(0.1);
            let along = match m.button {
                Some(b) => {
                    let on = self.pressed.get(b).copied().unwrap_or(false) && self.level.buttons[b].with.is_none_or(|w| self.pressed.get(w).copied().unwrap_or(false));
                    *phase = (*phase + if on { step } else { -step }).clamp(0.0, 1.0);
                    *phase
                }
                None => {
                    *phase = (*phase + step * 0.5).fract();
                    0.5 - 0.5 * (*phase * std::f32::consts::TAU).cos()
                }
            };
            if m.swing != Vec3::ZERO {
                *round += SUB;
                let turn = Quat::from_scaled_axis(m.spin * (*round * std::f32::consts::TAU / m.time.max(0.1)).sin());
                let body = &mut self.world.bodies[*h];
                body.set_next_kinematic_translation(v(m.block.at + m.swing - turn * m.swing));
                body.set_next_kinematic_rotation(q(turn * m.block.rot));
                continue;
            }
            let to = m.block.at + m.by * along;
            self.world.bodies[*h].set_next_kinematic_translation(v(to));
            if m.spin != Vec3::ZERO {
                *round += SUB;
                let turn = Quat::from_scaled_axis(m.spin * *round) * m.block.rot;
                self.world.bodies[*h].set_next_kinematic_rotation(q(turn));
            }
        }
    }

    fn judge(&mut self) {
        if self.fight.is_some() { return self.count_out() }
        if self.contest.is_some() { return self.referee() }
        let shots: Vec<Vec3> = self.events.iter().filter_map(|e| if let Event::Shot { to, hit: true, .. } = e { Some(*to) } else { None }).collect();
        let was = self.pressed.clone();
        for b in 0..self.level.buttons.len() {
            let button = self.level.buttons[b];
            // Two that belong together stay on once both were on.
            let kept = was[b] && button.latch && (button.shot || button.with.is_none_or(|w| was[w]));
            let pressed = kept || if button.shot { shots.iter().any(|p| button.holds(*p)) } else {
                self.props[..self.level.props.len()].iter().any(|h| button.holds(self.pose(*h).at))
                    || if button.with.is_none() && button.way.y > 0.9 {
                        self.machines.iter().any(|m| m.build.parts.iter().enumerate().any(|(i, p)| button.holds(self.pose(m.handles[m.body_of[i][0]]).point(p.centre()))))
                    // Reaching out counts: here every stud of a part, wherever it has swung to.
                    } else { self.machines.iter().any(|m| {
                        let near = |at: Vec3| at.distance_squared(button.at) < 40.0 * 40.0;
                        m.handles.iter().any(|h| near(self.pose(*h).point(m.build.centre_guess()))) && m.build.parts.iter().enumerate().any(|(i, p)| p.cells().any(|(c, node)| {
                            let body = m.body_of[i].get(node as usize).copied().unwrap_or(m.body_of[i][0]);
                            button.holds(self.pose(m.handles[body]).point(c.as_vec3()))
                        }))
                    }) }
            };
            if pressed != self.pressed[b] {
                self.pressed[b] = pressed;
                self.events.push(Event::Button { index: b, down: pressed });
            }
        }
        let cargo_home = self.level.props.iter().zip(&self.props).filter(|(p, _)| p.cargo).all(|(_, h)| self.level.goal.holds(self.pose(*h).at));
        let mut lost = Vec::new();
        for i in 0..self.machines.len() {
            let Some(at) = self.receiver_at(i) else { continue };
            let m = &mut self.machines[i];
            if m.finished.is_some() {
                continue;
            }
            if at.y < self.level.floor && !m.fell {
                if !self.level.checks.is_empty() { lost.push(i); continue }
                m.fell = true;
                self.events.push(Event::Fell { machine: i });
            }
            if let Some(k) = (m.check..self.level.checks.len()).rev().find(|k| self.level.checks[*k].holds(at)) {
                m.check = k + 1;
                self.events.push(Event::Check { machine: i, at });
            }
            self.pick_up(i, at);
            let m = &mut self.machines[i];
            if self.level.goal.holds(at) && cargo_home && !m.fell {
                m.hold += DT;
                if m.hold >= HOLD {
                    m.finished = Some(self.time);
                    self.events.push(Event::Finished { machine: i });
                }
            } else {
                m.hold = 0.0;
            }
        }
        for m in lost { self.rescue(m) }
        self.mind_the_cargo();
    }

    /// Gold studs this machine is touching.
    fn pick_up(&mut self, i: usize, at: Vec3) {
        let m = &mut self.machines[i];
        for (coin, taken) in self.level.coins.iter().zip(&mut self.taken).filter(|(c, taken)| !**taken && c.distance_squared(at) < 45.0 * 45.0) {
            // Any part of the machine will do.
            let mine = m.build.parts.iter().enumerate().any(|(k, p)| {
                let body = &self.world.bodies[m.handles[m.body_of[k][0]]];
                let c = Pose { at: g(body.translation()), rot: gq(body.rotation()) }.point(p.centre());
                c.distance_squared(*coin) < COIN * COIN
            });
            if mine {
                *taken = true;
                m.coins += 1;
                self.events.push(Event::Coin { machine: i, at: *coin });
            }
        }
    }

    /// On a course with checkpoints cargo comes back as well.
    fn mind_the_cargo(&mut self) {
        if self.level.checks.is_empty() { return }
        let on = self.machines.iter().map(|m| m.check).max().unwrap_or(0);
        for i in 0..self.level.props.len() {
            let p = &self.level.props[i];
            if !p.cargo || self.pose(self.props[i]).at.y > self.level.floor { continue }
            // In front of where the machine is put down.
            let to = on.checked_sub(1).map_or(p.block.at, |k| self.level.checks[k].at + vec3(self.level.room.x * 0.5 + p.block.size.x, p.block.size.y * 0.5 + 0.05, 0.0));
            let rot = p.block.rot;
            self.put_down(self.props[i], Pose { at: to, rot });
        }
    }

    fn put_down(&mut self, h: RigidBodyHandle, to: Pose) {
        let b = &mut self.world.bodies[h];
        b.set_translation(v(to.at), true);
        b.set_rotation(q(to.rot), true);
        b.set_linvel(Vector::ZERO, true);
        b.set_angvel(Vector::ZERO, true);
        self.speeds.insert(h, Vec3::ZERO);
    }

    /// Puts a machine back in one piece where it last drove through a checkpoint, or on the
    /// mat. The clock runs on.
    pub fn rescue(&mut self, machine: usize) {
        // Off the table is off the table.
        if self.fight.is_some() || self.level.sport == Sport::Sumo { return }
        let m = &mut self.machines[machine];
        if m.finished.is_some() || m.fell { return }
        m.rescues += 1;
        if let Some(r) = self.contest.as_mut().and_then(|c| c.runners.get_mut(machine)) { (r.lag, r.idle, r.tipped) = (0.0, 0.0, 0.0) }
        self.place(machine);
        let at = self.receiver_at(machine).unwrap_or(self.level.start);
        self.events.push(Event::Rescue { machine, at });
    }

    /// Starts from a checkpoint (1 = the first) instead of from the mat.
    pub fn skip_to(&mut self, machine: usize, check: usize) {
        self.machines[machine].check = check.min(self.level.checks.len());
        self.place(machine);
    }

    /// Everything as it was built, on the mat of its last checkpoint.
    fn place(&mut self, machine: usize) {
        let m = &mut self.machines[machine];
        let by = m.check.checked_sub(1).map_or(Vec3::ZERO, |k| self.level.checks[k].at - self.level.start);
        let to = Pose { at: m.spawn.at + by, rot: m.spawn.rot };
        let to = self.back_on(machine).unwrap_or(to);
        let m = &mut self.machines[machine];
        m.states.fill(DeviceState::default());
        (m.memory, m.channels, m.hold, m.splashed) = (Default::default(), [0.0; CHANNELS], 0.0, false);
        m.ropes.clone_from(&m.tied);
        for c in &mut m.couplings { c.error = 0.0 }
        let (gone, handles) = (std::mem::take(&mut m.released), m.handles.clone());
        for h in handles { self.put_down(h, to) }
        // What was let go on purpose is held again.
        for (i, j) in gone {
            let m = &mut self.machines[machine];
            let d = m.build.joint(i, j);
            let (a, b) = (m.handles[m.body_of[i][d.a as usize]], m.handles[m.body_of[i][d.b as usize]]);
            let joint = self.world.insert_impulse_joint(a, b, joint_of(&m.build, i, j, ease(&geared(&m.couplings), m.body_of[i][d.b as usize])).build());
            m.joints.insert((i, j), joint);
        }
    }

    /// Bumps, from sudden changes of speed.
    fn listen(&mut self) {
        for m in &self.machines {
            for h in &m.handles {
                let body = &self.world.bodies[*h];
                let now = g(body.linvel());
                let was = self.speeds.insert(*h, now).unwrap_or(now);
                let jolt = (now - was + Vec3::Y * GRAVITY * DT).length() - 2.5;
                if jolt > 0.0 && self.events.len() < 24 {
                    let at = g(body.center_of_mass());
                    let near = self.world.project_point(v(at), 6.0, true, QueryFilter::only_fixed());
                    let ground = near.and_then(|(c, _)| self.ground_of.get(&c).copied());
                    self.events.push(Event::Hit { at, force: jolt * body.mass().min(40.0), ground });
                }
            }
        }
    }

    // ------------------------------------------------------------ looking in

    /// Middle of the receiver: what counts as "the machine is here".
    pub fn receiver_at(&self, machine: usize) -> Option<Vec3> {
        let m = &self.machines[machine];
        let i = m.receiver?;
        Some(self.pose(m.handles[m.body_of[i][0]]).point(m.build.parts[i].centre()))
    }

    pub fn body_poses(&self, machine: usize) -> impl Iterator<Item = Pose> + '_ {
        self.machines[machine].handles.iter().map(|h| self.pose(*h))
    }

    pub fn prop_poses(&self) -> impl Iterator<Item = Pose> + '_ {
        self.props.iter().map(|h| self.pose(*h))
    }

    pub fn mover_poses(&self) -> impl Iterator<Item = Pose> + '_ {
        self.movers.iter().map(|m| self.pose(m.0))
    }

    pub fn rope_views(&self, machine: usize) -> impl Iterator<Item = RopeView> + '_ {
        let m = &self.machines[machine];
        m.ropes.iter().map(|r| RopeView { a: self.end(m, r.a).0, b: self.end(m, r.b).0, length: r.length, bungee: r.kind == RopeKind::Bungee })
    }

    /// How fast and which way the receiver is going.
    pub fn velocity(&self, machine: usize) -> Vec3 {
        let m = &self.machines[machine];
        m.receiver.map_or(Vec3::ZERO, |i| g(self.world.bodies[m.handles[m.body_of[i][0]]].linvel()))
    }

    /// Turning speed of a part's joint (for sounds and tests).
    pub fn joint_speed(&self, machine: usize, part: PartId, joint: usize) -> f32 {
        let m = &self.machines[machine];
        let Some(i) = m.build.index(part) else { return 0.0 };
        let p = &m.build.parts[i];
        let d = &p.def().joints[joint];
        let (a, b) = (m.handles[m.body_of[i][d.a as usize]], m.handles[m.body_of[i][d.b as usize]]);
        let axis = self.pose(a).rot * p.orient().applyf(d.axis);
        (g(self.world.bodies[b].angvel()) - g(self.world.bodies[a].angvel())).dot(axis)
    }

    /// How far the worst joint of a machine is pulled apart, in studs, and which part it is in.
    /// Sliding along a rail does not count. Sound machines stay well under half a stud.
    pub fn worst_gap(&self, machine: usize) -> (f32, Option<PartId>) {
        let m = &self.machines[machine];
        m.joints.keys().fold((0.0, None), |worst, (i, j)| {
            let gap = self.gap(machine, *i, *j);
            if gap > worst.0 { (gap, Some(m.build.parts[*i].id)) } else { worst }
        })
    }

    /// World position of a point given in a part's half.
    pub fn point_on(&self, machine: usize, part: PartId, node: Node, local: Vec3) -> Vec3 {
        let m = &self.machines[machine];
        let i = m.build.index(part).unwrap_or(0);
        self.pose(m.handles[m.body_of[i][node as usize]]).point(m.build.parts[i].point(local))
    }

    /// Dev tools: shove a machine.
    pub fn nudge(&mut self, machine: usize, by: Vec3) {
        for h in self.machines[machine].handles.clone() {
            let mass = self.world.bodies[h].mass();
            self.world.bodies[h].apply_impulse(v(by * mass), true);
        }
    }

    /// Dev tools: carry a machine somewhere, stopped.
    pub fn teleport(&mut self, machine: usize, by: Vec3) {
        for h in self.machines[machine].handles.clone() {
            let b = &mut self.world.bodies[h];
            let to = b.translation() + v(by);
            b.set_translation(to, true);
            b.set_linvel(Vector::ZERO, true);
            b.set_angvel(Vector::ZERO, true);
        }
    }

    pub fn is_finite(&self) -> bool {
        // The speed of a platform is worked out anew from its path in every step. In a crush the
        // engine may cut one so short that it divides by nothing, which harms nobody.
        self.world.rigid_bodies().all(|(_, b)| b.translation().is_finite() && b.rotation().is_finite() && (!b.is_dynamic() || b.linvel().is_finite() && b.angvel().is_finite()))
    }
}

impl Machine {
    fn empty() -> Self {
        Self {
            build: Build::default(), pad: Pad::default(), spawn: Pose::IDENTITY, finished: None, fell: false, check: 0, rescues: 0, coins: 0, tied: Vec::new(), states: Vec::new(), body_of: Vec::new(), handles: Vec::new(), joints: HashMap::new(), released: Vec::new(), shells: Vec::new(), live: Vec::new(), wounds: Default::default(),
            couplings: Vec::new(), coupled: HashSet::new(), drives: Vec::new(), ropes: Vec::new(), memory: Default::default(), channels: [0.0; CHANNELS], treads: Vec::new(), receiver: None, hold: 0.0, charge: 1.0, wet: Vec::new(), splashed: false,
        }
    }

    pub fn mass(&self) -> f32 {
        self.build.parts.iter().map(part_mass).sum()
    }

    pub fn channel(&self, c: usize) -> f32 {
        self.channels[c]
    }
}

impl Build {
    fn centre_guess(&self) -> Vec3 {
        self.bounds().map_or(Vec3::ZERO, |(a, b)| (a + b).as_vec3() * 0.5)
    }
}

/// Rapier's cylinders stand along y; ours lie along x.
fn collide_turn(o: Orient, s: Solid) -> Quat {
    match s {
        Solid::Disc(..) => o.quat() * Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
        _ => o.quat(),
    }
}

/// Bodies that turn with gears or pulleys, not counting frames they turn in.
fn geared(couplings: &[Coupling]) -> HashSet<usize> {
    couplings.iter().filter(|c| c.mesh.is_some()).flat_map(|c| c.terms.iter().map(|t| t.body)).collect()
}

/// Bodies that any gear, belt or gearbox turns.
fn coupled(couplings: &[Coupling]) -> HashSet<usize> {
    couplings.iter().flat_map(|c| c.terms.iter().map(|t| t.body)).collect()
}

/// How much of its rubbing the shaft `b` keeps.
fn ease(geared: &HashSet<usize>, b: usize) -> f32 {
    if geared.contains(&b) { GEARED_DRAG } else { 1.0 }
}

/// The joint as the physics engine wants it. All of a machine's bodies share build space.
fn joint_of(build: &Build, i: usize, j: usize, ease: f32) -> GenericJointBuilder {
    let p = &build.parts[i];
    let d = build.joint(i, j);
    let (at, axis) = (v(p.point(d.at)), v(p.orient().applyf(d.axis)));
    // Shafts are softer than Rapier's own setting, which throws heavy wheels off light frames.
    // Hinges, rails, springs and links are pulled about more, and must not stretch.
    let stiff = if matches!(d.kind, JointKind::Spin { .. }) { SHAFT_HOLD } else { LINK_HOLD };
    let base = |locked: JointAxesMask| GenericJointBuilder::new(locked).local_axis1(axis).local_axis2(axis).local_anchor1(at).local_anchor2(at).contacts_enabled(false).softness(SpringCoefficients::new(stiff, 1.0));
    match d.kind {
        JointKind::Spin { drag } => {
            let j = base(JointAxesMask::LOCKED_REVOLUTE_AXES);
            let drag = drag * ease;
            if drag > 0.0 { j.motor_model(JointAxis::AngX, MotorModel::ForceBased).motor_velocity(JointAxis::AngX, 0.0, 50.0 * drag).motor_max_force(JointAxis::AngX, drag) } else { j }
        }
        JointKind::Swing { min, max } => base(JointAxesMask::LOCKED_REVOLUTE_AXES).limits(JointAxis::AngX, [min, max]),
        JointKind::Slide { min, max } => base(JointAxesMask::LOCKED_PRISMATIC_AXES).limits(JointAxis::LinX, [min, max]),
        JointKind::Shock { min, max, stiffness, damping } => base(JointAxesMask::LOCKED_PRISMATIC_AXES).limits(JointAxis::LinX, [min, max])
            .motor_model(JointAxis::LinX, MotorModel::ForceBased).motor_position(JointAxis::LinX, 0.0, stiffness, damping),
        JointKind::Ball => base(JointAxesMask::LOCKED_SPHERICAL_AXES),
        JointKind::Clasp => base(JointAxesMask::LOCKED_FIXED_AXES),
        JointKind::Universal => base(JointAxesMask::LOCKED_SPHERICAL_AXES | JointAxesMask::ANG_X),
    }
}

/// Where water and wind take hold: one point for each cell.
fn wet_cells(build: &Build, body_of: &[Vec<usize>]) -> Vec<(usize, Vec3, f32)> {
    build.parts.iter().zip(body_of).flat_map(|(p, body)| {
        let d = p.def();
        let volume: f32 = d.collide.iter().map(|c| solid_volume(c.solid)).sum::<f32>() * 0.95 / d.cells.len() as f32;
        p.cells().map(move |(c, n)| (body[n as usize], c.as_vec3(), volume)).collect::<Vec<_>>()
    }).collect()
}

/// Every gear mesh, belt and gearbox as equations.
fn couplings(build: &Build, body_of: &[Vec<usize>], broken: &[bool]) -> Vec<Coupling> {
    let whole = |i: usize| broken.get(i) != Some(&true);
    // What a wheel turns against: the other side of a shaft joint on its own axis.
    let carrier = |part: usize| {
        let p = &build.parts[part];
        let (body, axis) = (body_of[part][0], p.orient().apply(IVec3::X).as_vec3());
        build.parts.iter().enumerate().find_map(|(i, q)| build.joints_of(i, body_of[i].len()).find_map(|d| {
            let (a, b) = (body_of[i][d.a as usize], body_of[i][d.b as usize]);
            if a == b || !matches!(d.kind, JointKind::Spin { .. } | JointKind::Swing { .. }) {
                return None;
            }
            let other = if a == body { b } else if b == body { a } else { return None };
            let line = q.orient().applyf(d.axis);
            let off = q.point(d.at) - p.at.as_vec3();
            (line.dot(axis).abs() > 0.99 && (off - axis * off.dot(axis)).length() < 0.05).then_some(other)
        }))
    };
    let mut out = Vec::new();
    let mut pair = |i: usize, j: usize, sign: f32, limit: f32| {
        let (p, q) = (&build.parts[i], &build.parts[j]);
        let r = |d: &PartDef| match d.rim { Some(Rim::Gear(r) | Rim::Pulley(r)) => r, None => 1.0 };
        let axis = p.orient().applyf(Vec3::X);
        let (ca, cb) = (carrier(i), carrier(j));
        let (ba, bb) = (body_of[i][0], body_of[j][0]);
        if ba == bb {
            return;
        }
        // Teeth cannot push an axle that nothing holds: it just falls aside.
        let held = |b: usize, c: Option<usize>, other: Option<usize>| c.is_some() || other == Some(b) || build.parts.iter().enumerate().any(|(k, _)| build.joints_of(k, body_of[k].len()).any(|d| {
            let (x, y) = (body_of[k][d.a as usize], body_of[k][d.b as usize]);
            x != y && (x == b || y == b)
        }));
        if !held(ba, ca, cb) || !held(bb, cb, ca) {
            return;
        }
        let mesh = matches!(p.def().rim, Some(Rim::Gear(_))).then(|| ([p.at.as_vec3(), q.at.as_vec3()], p.at.as_vec3().distance(q.at.as_vec3())));
        // A wheel fixed to the frame is itself the frame for the other one.
        let (ca, cb) = (ca.or(cb), cb.or(ca));
        out.push(Coupling { terms: vec![Term { body: ba, carrier: ca, axis, factor: r(p.def()) }, Term { body: bb, carrier: cb, axis, factor: r(q.def()) * sign }], limit, error: 0.0, speed: 0.0, mesh });
    };
    for (i, j) in build.meshes().into_iter().filter(|(i, j)| whole(*i) && whole(*j)) {
        pair(i, j, 1.0, f32::INFINITY);
    }
    for b in &build.belts {
        if let (Some(i), Some(j)) = (build.index(b.a), build.index(b.b)) && whole(i) && whole(j) {
            pair(i, j, -1.0, 900.0);
        }
    }
    for (i, p) in build.parts.iter().enumerate().filter(|(i, _)| whole(*i)) {
        for gearing in &p.def().gearing {
            let terms = gearing.0.iter().map(|(j, factor)| {
                let d = &p.def().joints[*j];
                Term { body: body_of[i][d.b as usize], carrier: Some(body_of[i][d.a as usize]), axis: p.orient().applyf(d.axis), factor: *factor }
            }).filter(|t| Some(t.body) != t.carrier).collect();
            out.push(Coupling { terms, limit: f32::INFINITY, error: 0.0, speed: 0.0, mesh: None });
        }
    }
    out
}

/// How far, in radians at a rim of one stud, teeth may lag before the pull is lost.
const LAG: f32 = 0.3;
/// Physics goes from the old speed to the new one in four little steps within a step, so what a
/// shaft turned lies this far between the two.
const RAMP: f32 = 0.625;
/// The share of that lag made good in one physics step.
const CATCH_UP: f32 = 0.15;
/// Gears in a ring say some things twice; this little give keeps that solvable.
const GIVE: f64 = 1e-11;

/// Solves the drivetrain equations by trading spin between the bodies in them. All at once, not
/// one after the other: only that carries a push through many gears, whatever their ratio.
fn drivetrain(world: &mut PhysicsWorld, m: &mut Machine) {
    if m.couplings.is_empty() {
        return;
    }
    struct Row {
        /// None for a motor.
        coupling: Option<usize>,
        /// Body, direction of the push, and the turning speed a unit of it gives.
        push: Vec<(usize, Vec3, Vec3)>,
        want: f64,
        limit: f64,
        /// How much it gives way to a push, for a motor.
        give: f64,
    }
    let mut rows: Vec<Row> = Vec::with_capacity(m.couplings.len());
    for (coupling, c) in m.couplings.iter_mut().enumerate() {
        if let Some((at, reach)) = c.mesh {
            let (p, q) = (&world.bodies[m.handles[c.terms[0].body]], &world.bodies[m.handles[c.terms[1].body]]);
            let (x, y) = (gq(p.rotation()) * c.terms[0].axis, gq(q.rotation()) * c.terms[1].axis);
            let apart = (g(q.translation()) + gq(q.rotation()) * at[1]) - (g(p.translation()) + gq(p.rotation()) * at[0]);
            let aside = apart.dot(x);
            if x.dot(y).abs() < 0.9 || aside.abs() > 0.8 || ((apart - x * aside).length() - reach).abs() > TOOTH {
                (c.error, c.speed) = (0.0, 0.0);
                continue;
            }
        }
        let mut push: Vec<(usize, Vec3, Vec3)> = Vec::new();
        let mut add = |b: usize, j: Vec3| match push.iter_mut().find(|p| p.0 == b) {
            Some(p) => p.1 += j,
            None => push.push((b, j, Vec3::ZERO)),
        };
        for t in &c.terms {
            let frame = t.carrier.unwrap_or(t.body);
            let axis = gq(world.bodies[m.handles[frame]].rotation()) * t.axis * t.factor;
            add(t.body, axis);
            if let Some(k) = t.carrier {
                add(k, -axis);
            }
        }
        for (b, j, turn) in &mut push { *turn = g(world.bodies[m.handles[*b]].mass_properties().effective_world_inv_inertia * v(*j)) }
        let speed: f32 = push.iter().map(|(b, j, _)| g(world.bodies[m.handles[*b]].angvel()).dot(*j)).sum();
        let moved = c.speed + (speed - c.speed) * RAMP;
        c.error = (c.error + moved * SUB).clamp(-LAG, LAG) * if c.limit.is_finite() { 0.98 } else { 1.0 };
        rows.push(Row { coupling: Some(coupling), push, want: -(speed + c.error * CATCH_UP / SUB) as f64, limit: (c.limit * SUB) as f64, give: 0.0 });
    }
    for d in &m.drives {
        let axis = gq(world.bodies[m.handles[d.case]].rotation()) * d.axis;
        let mut push = vec![(d.shaft, axis, Vec3::ZERO), (d.case, -axis, Vec3::ZERO)];
        for (b, j, turn) in &mut push { *turn = g(world.bodies[m.handles[*b]].mass_properties().effective_world_inv_inertia * v(*j)) }
        let speed: f32 = push.iter().map(|(b, j, _)| g(world.bodies[m.handles[*b]].angvel()).dot(*j)).sum();
        rows.push(Row { coupling: None, push, want: (d.speed - speed) as f64, limit: (d.torque * SUB) as f64, give: 1.0 / (d.stiff * SUB).max(1e-6) as f64 });
    }
    // How much a push on one equation changes each other one.
    let n = rows.len();
    let mut full = vec![0.0_f64; n * n];
    for a in 0..n {
        for b in a..n {
            let k: f64 = rows[a].push.iter().flat_map(|(x, j, _)| rows[b].push.iter().filter(move |p| p.0 == *x).map(move |p| j.as_dvec3().dot(p.2.as_dvec3()))).sum();
            (full[a * n + b], full[b * n + a]) = (k, k);
        }
    }
    // A belt that slips, or a motor that strains, pulls with all it has, and the others are
    // worked out again.
    let mut slips: Vec<Option<f64>> = vec![None; n];
    let mut force = vec![0.0; n];
    for _ in 0..n + 1 {
        let mut k = full.clone();
        force = rows.iter().map(|r| r.want).collect();
        for a in 0..n {
            k[a * n + a] = k[a * n + a] * (1.0 + GIVE) + 1e-12 + rows[a].give;
            if let Some(f) = slips[a] {
                k[a * n..(a + 1) * n].fill(0.0);
                k[a * n + a] = 1.0;
                force[a] = f;
            }
        }
        solve(&mut k, &mut force);
        let mut fresh = false;
        for a in 0..n {
            if slips[a].is_none() && force[a].abs() > rows[a].limit {
                slips[a] = Some(force[a].clamp(-rows[a].limit, rows[a].limit));
                fresh = true;
            }
        }
        if !fresh { break }
    }
    for (row, f) in rows.iter().zip(&force) {
        for (b, _, turn) in &row.push {
            let body = &mut world.bodies[m.handles[*b]];
            body.set_angvel(body.angvel() + v(*turn * *f as f32), true);
        }
    }
    for row in &rows {
        let Some(c) = row.coupling else { continue };
        m.couplings[c].speed = row.push.iter().map(|(b, j, _)| g(world.bodies[m.handles[*b]].angvel()).dot(*j)).sum();
    }
}

/// Solves `k * x = x0` in place, for a small square `k` in rows, largest pivot first.
fn solve(k: &mut [f64], x: &mut [f64]) {
    let n = x.len();
    for a in 0..n {
        let best = (a..n).max_by(|p, q| k[p * n + a].abs().total_cmp(&k[q * n + a].abs())).unwrap_or(a);
        if best != a {
            for c in 0..n { k.swap(a * n + c, best * n + c) }
            x.swap(a, best);
        }
        let pivot = k[a * n + a];
        if pivot.abs() < 1e-15 { continue }
        for r in a + 1..n {
            let f = k[r * n + a] / pivot;
            if f == 0.0 { continue }
            for c in a..n { k[r * n + c] -= f * k[a * n + c] }
            x[r] -= f * x[a];
        }
    }
    for a in (0..n).rev() {
        let rest: f64 = (a + 1..n).map(|c| k[a * n + c] * x[c]).sum();
        let pivot = k[a * n + a];
        x[a] = if pivot.abs() < 1e-15 { 0.0 } else { (x[a] - rest) / pivot };
    }
}
