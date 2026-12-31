//! Robot operators with television heads.
//!
//! Every player is a jointed robot: hips, two-part legs, torso, an aiming
//! rig carrying arms and the gun, and a boxy CRT head whose screen shows a
//! face. The rig is animated procedurally from a [`Pose`] - run cycles,
//! crouching, going prone, looking up and down, reloading, sprinting and
//! falling over - and the face changes with what the robot is doing.
//!
//! The same rig is used in the world (other players and bots) and in the
//! showroom (menus, lobby, model lineup).

use crate::{
    ClientSet,
    art::{Art, Baked},
};
use bevy::{light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use oz_core::{arsenal::{SLOT_COUNT, assemble_enhanced}, spring::Spring};
pub use oz_core::robot::{HIP, face, look_of, team_light, team_paint};
use oz_core::robot::{AERIAL, GRIP, LOOKS, NECK, SHOULDER, THIGH, aerial_model, arm_model, face_model, head_model, shin_model, thigh_model, torso_model};
use oz_sim::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Knee to ankle, and ankle to the sole of the foot.
const CALF: f32 = 0.4;
const ANKLE: f32 = 0.08;
/// Whoever gets out of something faster than this (m/s) has to roll with it, for so long.
const BAIL: f32 = 4.5;
const TUMBLE: f32 = 0.8;
/// Shoulder to elbow and elbow to palm.
const UPPER_ARM: f32 = 0.34;
const FOREARM: f32 = 0.36;
/// The shoulders, seen from the aiming joint (right; mirrored for the left).
const SHOULDER_JOINT: Vec3 = Vec3::new(0.27, 0.02, 0.0);
/// Where the off hand holds a long gun, from the aiming joint.
const SUPPORT: Vec3 = Vec3::new(0.06, -0.1, -0.58);
/// Where a rocket tube's grip sits: raised so the tube lies on top of the shoulder.
const SHOULDER_GRIP: Vec3 = Vec3::new(0.06, 0.12, -0.18);
/// How high above the feet a gun held up blind over low cover sits (the shots leave from
/// about here, see `oz_sim::player::shot_origin`).
const BLIND_GUN_HEIGHT: f32 = 1.5;

/// Everything a robot looks like, for one team colour.
pub(crate) struct RobotMeshes {
    pub(crate) hips: Baked,
    pub(crate) thigh: Baked,
    pub(crate) shin: Baked,
    /// The shin again in two pieces, bending at the ankle.
    calf: Baked,
    foot: Baked,
    pub(crate) torso: Baked,
    pub(crate) head: Baked,
    aerial: Baked,
    /// Left and right arm, separately so either can be shot off.
    pub(crate) arms: [Baked; 2],
    /// The same arm in two pieces, bending at the elbow.
    upper_arm: Baked,
    forearm: Baked,
    /// The magazine in the off hand during a reload.
    magazine: Baked,
    pub(crate) faces: Vec<Baked>,
    pub(crate) star: Baked,
}

#[derive(Resource)]
pub struct RobotParts {
    pub(crate) teams: Vec<RobotMeshes>,
}

/// What a robot should be doing. Filled from gameplay for players, or set directly in the showroom.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Pose {
    /// Signed ground speed along the facing direction, m/s.
    pub speed: f32,
    /// Ground speed sideways, m/s (right is positive).
    pub strafe: f32,
    /// Off the ground, and how fast it is rising or falling (m/s).
    pub airborne: bool,
    pub rise: f32,
    /// How fast the body turns on the spot (radians a second, left is positive).
    pub turning: f32,
    /// How long the gun in its hands takes to reload, in seconds (0: unknown).
    pub reload_time: f32,
    pub stance: u8,
    pub pitch: f32,
    pub aiming: bool,
    pub reloading: bool,
    pub sprinting: bool,
    /// On a ladder, and how fast it is climbing (m/s).
    pub climbing: bool,
    pub climb_rate: f32,
    pub dead: bool,
    /// Leaning around cover, -1 (left) to 1 (right), smoothed.
    pub lean: f32,
    /// In cover: how far to turn the body (radians, relative to where the player looks)
    /// so its back is to the wall.
    pub cover: Option<f32>,
    /// Firing blind from cover: the gun held up over the top (or round the edge).
    pub blind: bool,
    /// Force a face (showroom); otherwise the face follows events.
    pub face: Option<usize>,
    /// In a vehicle: 1 sitting in it, 2 standing at its gun; and both hands busy with it.
    pub seated: u8,
    pub unarmed: bool,
    /// Where the boots of somebody sitting are, over their seat's foot.
    pub sole: Option<f32>,
    /// Under a roof too low for antennae (or on the way there).
    pub low: bool,
    /// Which way the vehicle or its gun turns the body, and where it wants the hands: both from
    /// this robot's feet, facing where it looks.
    pub frame: Option<Quat>,
    pub hands: Option<[Vec3; 2]>,
    /// How far the body still is from where it belongs, on its way into or out of a seat.
    pub hop: Vec3,
    /// On the way there hand over hand (with `frame` and `hands`): the soles, how far it leans
    /// forward, and the hips from the body's origin.
    pub climb: Option<Climb>,
    /// Walking somewhere: which way the body faces, from where the player looks.
    pub heading: Option<f32>,
    /// The gun hangs on its back.
    pub slung: bool,
    /// Holding a rocket tube: carried up on the shoulder instead of at the hip.
    pub shoulder: bool,
}

/// See [`Pose::climb`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Climb {
    pub feet: [Vec3; 2],
    pub lean: f32,
    pub hips: Vec3,
    /// How far the knees point out to the sides.
    pub splay: f32,
}

/// Joint handles and animation state for one robot.
#[derive(Component)]
pub struct Rig {
    /// Going from seat to seat: where from, and for how long; and the seat it is in.
    hop: Vec3,
    hopping: f32,
    pub(crate) ride: Option<(u16, usize)>,
    /// On the way into a vehicle or out of it.
    pub(crate) board: Option<crate::war::board::Boarding>,
    /// How long it has hung under a parachute (0: not at all), and has been falling like one.
    pub(crate) chute: f32,
    /// How long since they threw themselves out of something moving, and which way it went.
    pub(crate) bail: (f32, Vec3),
    /// The last foothold heard.
    heard: usize,
    fallen: f32,
    /// Where it stood before it was last moved a long way at once, and how long ago that was.
    stood: (Vec3, f32),
    /// How long its body has gone with a vehicle.
    crewed: f32,
    pub(crate) body: Entity,
    pub(crate) hips: Entity,
    pub(crate) thighs: [Entity; 2],
    pub(crate) shins: [Entity; 2],
    feet: [Entity; 2],
    /// Upper arm and forearm (left, right), under each arm's joint.
    limbs: [[Entity; 2]; 2],
    magazine: Entity,
    pub(crate) torso: Entity,
    pub(crate) head: Entity,
    aerial: Entity,
    pub(crate) aim: Entity,
    pub(crate) arms: [Entity; 2],
    pub(crate) gun: Entity,
    pub(crate) team: u8,
    /// Parts not drawn: limbs shot off, or blown away on death (see `HIDE_*`).
    pub hidden: u8,
    pub(crate) faces: [Entity; face::COUNT],
    /// The ring of stars over its head, and seconds left seeing them (a flash).
    pub(crate) stars: Entity,
    pub dazed: f32,
    pub(crate) phase: f32,
    pub(crate) dead_for: f32,
    pub(crate) blink: f32,
    pub angry: f32,
    pub hurt: f32,
    flinch: f32,
    pub(crate) last_hp: f32,
    pub(crate) last_pos: Vec3,
    last_yaw: f32,
    /// The weapon (index, parts) currently in its hands.
    pub(crate) held: Option<(u8, [u8; SLOT_COUNT], u8, Mods)>,
    /// Smoothed stance weights (0..1) and how much it is moving: everything blends.
    pub(crate) crouch: f32,
    pub(crate) prone: f32,
    pub(crate) moving: f32,
    /// Hip height on a spring, so dropping and popping up have a little weight to them.
    pub(crate) hip: Spring,
    /// Gun recoil on a spring: each shot kicks it, it settles with a slight bounce.
    pub(crate) kick: Spring,
    /// Seconds into the current reload; the magazine slap kicks once.
    pub(crate) reload_t: f32,
    pub(crate) slapped: bool,
    pub(crate) reload: f32,
    /// Which way it falls when it dies (robot-local, x right / z back) and how hard.
    pub(crate) fall: Vec3,
    pub(crate) knockback_travel: f32,
    /// How it dies (see [`death`]), set by `wreck` from the killing blow.
    pub(crate) death: u8,
    /// Footfalls so far, so each new one can be heard.
    pub(crate) steps: i32,
    /// Holding a grenade with the pin out, seconds since it was thrown, and since a melee strike.
    pub(crate) cook: bool,
    /// Ladder: how much of the climbing pose is showing, and where in the hand-over-hand cycle.
    pub(crate) climb: f32,
    /// Hunkered behind cover (0..1), and arms up for blind fire (0..1).
    pub(crate) hunker: f32,
    pub(crate) blind: f32,
    pub(crate) climb_phase: f32,
    /// The body's current turn away from the view (cover), eased.
    pub(crate) turn: f32,
    /// Which way the body is turning (sign) while it turns, so half turns pick a side and keep it.
    pub(crate) spin: f32,
    pub(crate) throw_t: f32,
    pub(crate) melee_t: f32,
    /// Ground velocity (x right, y back) as the body feels it: smoothed, and how hard it is
    /// speeding up or slowing down, for leaning into it.
    drift: Vec2,
    lean_into: [Spring; 2],
    /// How far the hips turn into the way it walks, and how far the feet still trail a turn
    /// on the spot.
    hip_yaw: f32,
    trail: f32,
    shuffling: bool,
    /// 0..1: off the ground, sprinting, aiming; and seconds since the gun was drawn.
    air: f32,
    sprint: f32,
    aim_k: f32,
    drawn: f32,
    was_airborne: bool,
    fell: f32,
    /// Where the off hand holds this gun, from the aiming joint.
    support: Vec3,
    /// A little offset in time so a line of robots does not breathe as one.
    beat: f32,
}

/// Marks a robot that belongs to a player in the world.
#[derive(Component)]
pub struct PlayerRobot;

pub struct AvatarPlugin;

/// Label for the system that poses every robot.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct AnimateRigs;

impl Plugin for AvatarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GunCache>()
            .add_systems(Startup, bake_robots)
            .add_systems(OnEnter(MatchPhase::Active), |mut cache: ResMut<GunCache>| cache.clear())
            .add_systems(First, |mut commands: Commands, old: Query<Entity, With<Outgrown>>| old.iter().for_each(|body| commands.entity(body).try_despawn()))
            .add_systems(
                Update,
                ((attach_to_players, change_colors, pose_players, react_to_shots, daze_robots, hold_weapons, hide_viewer_body, shine_torches).run_if(in_state(MatchPhase::Active)), animate_rigs.in_set(AnimateRigs)).chain().in_set(ClientSet::Present),
            );
    }
}


fn calf_model(light: Paint) -> BlockModel {
    BlockModel::new()
        .cube(Paint::Dark, [0.0, -0.2, 0.0], [0.14, 0.38, 0.16])
        .cube(Paint::Steel, [0.0, -0.03, -0.075], [0.12, 0.09, 0.03])
        .cube(light, [0.0, -0.2, -0.081], [0.05, 0.22, 0.006])
}

/// A boot, hinged at the ankle.
fn foot_model() -> BlockModel {
    BlockModel::new()
        .cube(Paint::Dark, [0.0, 0.0, 0.0], [0.11, 0.08, 0.12])
        .cube(Paint::Steel, [0.0, -0.045, -0.02], [0.17, 0.07, 0.21])
        .cube(Paint::Steel, [0.0, -0.055, -0.155], [0.16, 0.05, 0.08])
}

/// Limb pieces hang down from their joint.
fn upper_arm_model(team: Paint, light: Paint) -> BlockModel {
    BlockModel::new()
        .cube(team, [0.0, -UPPER_ARM * 0.5, 0.0], [0.105, UPPER_ARM + 0.02, 0.105])
        .shard(light, [0.0, -UPPER_ARM, 0.0], [0.075, 0.075, 0.075])
}

fn forearm_model(light: Paint) -> BlockModel {
    BlockModel::new()
        .cube(Paint::Dark, [0.0, -FOREARM * 0.5, 0.0], [0.085, FOREARM - 0.04, 0.085])
        .cube(Paint::Steel, [0.0, -FOREARM * 0.62, 0.0], [0.096, 0.1, 0.096])
        .cube(light, [0.0, -FOREARM * 0.62, 0.0], [0.1, 0.018, 0.1])
        .cube(Paint::Dark, [0.0, -FOREARM, 0.0], [0.09, 0.09, 0.09])
}

/// Makes [`RobotParts`]. For robots outside a match, add this at startup and [`animate_rigs`] every frame.
pub fn bake_robots(mut commands: Commands, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>) {
    let teams = (0..LOOKS as u8)
        .map(|team| {
            let paint = team_paint(team);
            let light = team_light(team);
            RobotMeshes {
                hips: art.bake(&BlockModel::new().cube(Paint::Dark, [0.0, 0.0, 0.0], [0.36, 0.16, 0.22]).cube(light, [0.0, 0.0, -0.112], [0.3, 0.03, 0.006]), &mut meshes),
                thigh: art.bake(&thigh_model(paint), &mut meshes),
                shin: art.bake(&shin_model(light), &mut meshes),
                calf: art.bake(&calf_model(light), &mut meshes),
                foot: art.bake(&foot_model(), &mut meshes),
                upper_arm: art.bake(&upper_arm_model(paint, light), &mut meshes),
                forearm: art.bake(&forearm_model(light), &mut meshes),
                magazine: art.bake(&BlockModel::new().cube(Paint::Dark, [0.0, 0.05, -0.02], [0.035, 0.17, 0.07]).cube(Paint::Gold, [0.0, 0.14, -0.02], [0.022, 0.015, 0.05]), &mut meshes),
                torso: art.bake(&torso_model(paint, light), &mut meshes),
                head: art.bake(&head_model(paint, light), &mut meshes),
                aerial: art.bake(&aerial_model(light), &mut meshes),
                arms: [art.bake(&arm_model(paint, light, false), &mut meshes), art.bake(&arm_model(paint, light, true), &mut meshes)],
                faces: (0..face::COUNT).map(|f| art.bake(&face_model(f), &mut meshes)).collect(),
                star: art.bake(&crate::dizzy::star_model(), &mut meshes),
            }
        })
        .collect();
    commands.insert_resource(RobotParts { teams });
}

fn meshes_of(art: &Art, baked: &Baked) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>, bool)> {
    let mut out = Vec::new();
    if let Some(mesh) = &baked.lit {
        out.push((mesh.clone(), art.lit.clone(), false));
    }
    if let Some(mesh) = &baked.unlit {
        out.push((mesh.clone(), art.unlit.clone(), true));
    }
    out
}

fn joint(commands: &mut Commands, art: &Art, parent: Entity, at: Vec3, baked: Option<&Baked>) -> Entity {
    let entity = commands.spawn((Transform::from_translation(at), Visibility::Inherited, ChildOf(parent))).id();
    if let Some(baked) = baked {
        for (mesh, material, unlit) in meshes_of(art, baked) {
            let mut part = commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), ChildOf(entity)));
            if unlit {
                part.insert(NotShadowCaster);
            }
        }
    }
    entity
}

/// Builds a robot under `root` and returns its rig. `gun` is placed in its hands.
pub fn spawn_robot(commands: &mut Commands, art: &Art, parts: &RobotParts, root: Entity, team: u8, gun: Option<&Baked>) -> Rig {
    let m = &parts.teams[look_of(team)];
    commands.entity(root).insert(Visibility::Inherited);
    let body = joint(commands, art, root, Vec3::ZERO, None);
    let hips = joint(commands, art, body, Vec3::Y * HIP, Some(&m.hips));
    let mut thighs = [Entity::PLACEHOLDER; 2];
    let mut shins = [Entity::PLACEHOLDER; 2];
    let mut feet = [Entity::PLACEHOLDER; 2];
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        thighs[i] = joint(commands, art, hips, Vec3::new(0.12 * side, -0.02, 0.0), Some(&m.thigh));
        shins[i] = joint(commands, art, thighs[i], Vec3::new(0.0, -THIGH, 0.0), Some(&m.calf));
        feet[i] = joint(commands, art, shins[i], Vec3::new(0.0, -CALF, 0.0), Some(&m.foot));
    }
    let torso = joint(commands, art, hips, Vec3::Y * 0.06, Some(&m.torso));
    let head = joint(commands, art, torso, Vec3::Y * NECK, Some(&m.head));
    let aerial = joint(commands, art, head, AERIAL, Some(&m.aerial));
    let faces: [Entity; face::COUNT] = std::array::from_fn(|f| {
        let entity = joint(commands, art, head, Vec3::ZERO, Some(&m.faces[f]));
        commands.entity(entity).insert(if f == face::SMILE { Visibility::Inherited } else { Visibility::Hidden });
        entity
    });
    let stars = crate::dizzy::spawn_stars(commands, art, &m.star, head, 0.5);
    let aim = joint(commands, art, torso, Vec3::Y * SHOULDER, None);
    let arms = [joint(commands, art, aim, Vec3::ZERO, None), joint(commands, art, aim, Vec3::ZERO, None)];
    let limbs = arms.map(|arm| [joint(commands, art, arm, Vec3::ZERO, Some(&m.upper_arm)), joint(commands, art, arm, Vec3::ZERO, Some(&m.forearm))]);
    let magazine = joint(commands, art, limbs[0][1], Vec3::new(0.0, -FOREARM - 0.05, 0.0), Some(&m.magazine));
    commands.entity(magazine).insert(Visibility::Hidden);
    let gun_root = joint(commands, art, aim, GRIP, gun);
    Rig {
        hop: Vec3::ZERO,
        hopping: 9.0,
        aerial,
        ride: None,
        board: None,
        chute: 0.0,
        heard: 0,
        bail: (9.0, Vec3::ZERO),
        fallen: 0.0,
        stood: (Vec3::ZERO, 9.0),
        crewed: 0.0,
        body,
        hips,
        thighs,
        shins,
        feet,
        limbs,
        magazine,
        torso,
        head,
        aim,
        arms,
        gun: gun_root,
        faces,
        stars,
        dazed: 0.0,
        team,
        hidden: 0,
        phase: 0.0,
        dead_for: 0.0,
        blink: 2.0,
        angry: 0.0,
        hurt: 0.0,
        flinch: 0.0,
        last_hp: 0.0,
        last_pos: Vec3::NAN,
        last_yaw: f32::NAN,
        held: None,
        crouch: 0.0,
        prone: 0.0,
        moving: 0.0,
        hip: Spring { value: HIP, velocity: 0.0 },
        kick: Spring::default(),
        reload_t: 0.0,
        slapped: false,
        reload: 0.0,
        fall: Vec3::Z,
        knockback_travel: 0.0,
        death: death::CRUMPLE,
        steps: 0,
        cook: false,
        throw_t: 9.0,
        melee_t: 9.0,
        drift: Vec2::ZERO,
        lean_into: [Spring::default(); 2],
        hip_yaw: 0.0,
        trail: 0.0,
        shuffling: false,
        air: 0.0,
        sprint: 0.0,
        aim_k: 0.0,
        drawn: 10.0,
        was_airborne: false,
        fell: 0.0,
        support: SUPPORT,
        beat: (root.index_u32() % 17) as f32 * 0.61,
        turn: 0.0,
        spin: 0.0,
        climb: 0.0,
        climb_phase: 0.0,
        hunker: 0.0,
        blind: 0.0,
    }
}

/// The mods on a gun (see `oz_core::arsenal::mod_dressing`).
pub(crate) type Mods = [Option<(oz_core::arsenal::ModKind, u8)>; oz_core::arsenal::MOD_SLOTS];

/// Third-person gun meshes, baked once per (weapon, parts) combination.
#[derive(Resource, Default)]
pub struct GunCache(HashMap<(u8, [u8; SLOT_COUNT], u8, Mods), Baked>);

impl GunCache {
    pub fn get(&mut self, art: &Art, meshes: &mut Assets<Mesh>, content: &Content, weapon: u8, parts: [u8; SLOT_COUNT]) -> Option<Baked> {
        self.enhanced(art, meshes, content, weapon, parts, 0, [None; oz_core::arsenal::MOD_SLOTS])
    }

    #[allow(clippy::too_many_arguments)]
    fn enhanced(&mut self, art: &Art, meshes: &mut Assets<Mesh>, content: &Content, weapon: u8, parts: [u8; SLOT_COUNT], appearance: u8, mods: Mods) -> Option<Baked> {
        let def = content.weapons.get(weapon as usize)?;
        let appearance = appearance.min(oz_core::weapon_progression::MAX_APPEARANCE);
        Some(self.0.entry((weapon, parts, appearance, mods)).or_insert_with(|| art.bake(&oz_core::arsenal::mod_dressing(assemble_enhanced(def, &parts, appearance), def, &parts, &mods), meshes)).clone())
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

fn attach_to_players(
    mut commands: Commands,
    art: Res<Art>,
    parts: Res<RobotParts>,
    added: Query<(Entity, &Player, &Transform), Added<Player>>,
) {
    for (entity, player, transform) in &added {
        let mut rig = spawn_robot(&mut commands, &art, &parts, entity, player.team, None);
        rig.last_pos = transform.translation;
        commands.entity(entity).insert((rig, Pose::default(), PlayerRobot));
    }
}

/// A body someone has changed out of.
#[derive(Component)]
struct Outgrown;

/// Someone changed sides in the middle of a match (the infected do): a body in the new colour.
fn change_colors(mut commands: Commands, art: Res<Art>, parts: Res<RobotParts>, players: Query<(Entity, &Player, &Transform, &Rig), (With<PlayerRobot>, Changed<Player>)>) {
    for (entity, player, transform, rig) in &players {
        if rig.team != player.team {
            // Others may still be busy with the old one this frame: it goes at the next.
            commands.entity(rig.body).insert((Outgrown, Visibility::Hidden));
            let mut fresh = spawn_robot(&mut commands, &art, &parts, entity, player.team, None);
            fresh.last_pos = transform.translation;
            commands.entity(entity).insert(fresh);
        }
    }
}

/// Whoever the camera is inside of stays hidden: your own body in first person (it shows
/// over the shoulder in cover), and the player you spectate through their own eyes.
/// Everyone else shows. A kill cam hides the live robots itself while it plays.
fn hide_viewer_body(
    view: Res<crate::view::ViewState>,
    subject: Res<crate::view::ViewSubject>,
    (killcam, riding, state): (Res<crate::killcam::KillCam>, Res<crate::war::Riding>, Res<MatchState>),
    mut robots: Query<(Entity, &mut Visibility, &Player, &Rig, Has<LocalPlayer>), With<PlayerRobot>>,
) {
    if killcam.playing() {
        return;
    }
    for (entity, mut visibility, player, rig, local) in &mut robots {
        let inside = match subject.0 {
            Some(watched) => watched == entity && !riding.chase,
            None => local && (view.third < 0.4 && !riding.chase || riding.leaving() && riding.seat.is_some()),
        };
        // Crews behind armour are not on show at all, once they have climbed in.
        let inside = inside || rig.board.is_none() && state.war.seat(player.id).is_some_and(|(v, seat)| rig.ride == Some((v.id, seat)) && v.spec().seats[seat].shut);
        let wanted = if inside { Visibility::Hidden } else { Visibility::Inherited };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

/// A robot's shoulder lamp: the beam other players see coming round a corner at night.
#[derive(Component)]
pub struct Torch {
    owner: Entity,
}

/// Switches every other robot's lamp to follow its owner's flashlight toggle. Lights only
/// show in the dark; in daylight nobody would notice.
fn shine_torches(
    mut commands: Commands,
    art: Res<Art>,
    state: Res<MatchState>,
    added: Query<(Entity, &Rig), (Added<Rig>, With<PlayerRobot>, Without<LocalPlayer>)>,
    owners: Query<(&PlayerInput, &Health)>,
    mut torches: Query<(&Torch, Option<&mut SpotLight>, &mut Visibility, &GlobalTransform)>,
    statics: Res<Statics>,
) {
    for (owner, rig) in &added {
        commands.spawn((
            Torch { owner },
            SpotLight { color: Color::srgb(1.0, 0.93, 0.8), intensity: 0.0, range: 40.0, outer_angle: 0.45, inner_angle: 0.25, shadow_maps_enabled: false, ..default() },
            Transform::from_xyz(0.16, 0.06, -0.12),
            Visibility::Hidden,
            ChildOf(rig.aim),
        ));
        // The lens: a bright dot that gives the light away even when the beam points elsewhere.
        commands.spawn((
            Torch { owner },
            Mesh3d(art.primitive(Shape::Cube)),
            MeshMaterial3d(art.paint(Paint::Glow)),
            Transform::from_xyz(0.16, 0.06, -0.13).with_scale(Vec3::new(0.05, 0.05, 0.02)),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
            ChildOf(rig.aim),
        ));
    }
    let night = (1.0 - state.daylight.clamp(0.0, 1.0) * 2.0).clamp(0.0, 1.0);
    for (torch, light, mut visibility, at) in &mut torches {
        let on = night > 0.0 && owners.get(torch.owner).is_ok_and(|(input, health)| input.light && health.alive());
        let wanted = if on { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != wanted {
            *visibility = wanted;
        }
        if let Some(mut light) = light {
            // Turned down with a wall in its face, like the player's own lamp.
            let near = if on { statics.0.raycast(at.translation(), at.forward().as_vec3(), 16.0).map_or(16.0, |(d, _)| d) } else { 16.0 };
            light.intensity = if on { 500_000.0 * night * oz_core::lighting::torch_scale(near) } else { 0.0 };
        }
    }
}

/// Puts the right weapon in each robot's hands.
fn hold_weapons(
    mut commands: Commands,
    art: Res<Art>,
    content: Res<Content>,
    mut cache: ResMut<GunCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut robots: Query<(&mut Rig, &PlayerInput, &Player, Option<&Arsenal>), With<PlayerRobot>>,
    state: Res<MatchState>,
) {
    for (mut rig, input, player, arsenal) in &mut robots {
        let weapon = arsenal.map_or(input.weapon, |arsenal| arsenal.current);
        // The host knows real attachments; clients learn them from the roster.
        let roster = state.roster.iter().find(|r| r.id == player.id && r.weapon == weapon);
        let state = arsenal.and_then(|a| a.weapons.get(weapon as usize));
        let parts = state
            .map(|w| w.equipped)
            .or_else(|| roster.map(|entry| entry.parts))
            .or_else(|| content.weapons.get(weapon as usize).map(|d| d.defaults))
            .unwrap_or([0; SLOT_COUNT]);
        let appearance = state.map_or_else(|| roster.map_or(0, |r| r.weapon_appearance), |w| w.progression.map_or(0, |p| p.appearance()));
        let mods = state.map_or_else(|| roster.map_or([None; oz_core::arsenal::MOD_SLOTS], |r| r.weapon_mods), |w| w.mods);
        equip_rig(&mut commands, &art, &content, &mut cache, &mut meshes, &mut rig, (weapon, parts, appearance, mods));
    }
}

pub(crate) fn equip_rig(
    commands: &mut Commands,
    art: &Art,
    content: &Content,
    cache: &mut GunCache,
    meshes: &mut Assets<Mesh>,
    rig: &mut Rig,
    (weapon, parts, appearance, mods): (u8, [u8; SLOT_COUNT], u8, Mods),
) {
    let wanted = Some((weapon, parts, appearance, mods));
    if rig.held == wanted {
        return;
    }
    // A new gun in the hands is brought up; the first one is just there.
    if rig.held.is_some_and(|(was, ..)| was != weapon) {
        rig.drawn = 0.0;
    }
    rig.held = wanted;
    // A pistol is held in both hands; short guns closer in than long ones.
    use oz_core::arsenal::GunClass;
    rig.support = match content.weapons.get(weapon as usize).map(|def| def.class) {
        Some(GunClass::Pistol) => GRIP + Vec3::new(-0.05, -0.03, 0.0),
        Some(GunClass::Launcher) if content.weapons[weapon as usize].shoulder_fired() => GRIP + Vec3::new(0.0, -0.11, -0.3),
        Some(GunClass::Smg) => SUPPORT + Vec3::Z * 0.1,
        _ => SUPPORT,
    };
    commands.entity(rig.gun).despawn_related::<Children>();
    if let Some(baked) = cache.enhanced(art, meshes, content, weapon, parts, appearance, mods) {
        for (mesh, material, _) in meshes_of(art, &baked) {
            commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), ChildOf(rig.gun)));
        }
    }
}

fn pose_players(
    time: Res<Time>,
    mut robots: Query<(&mut Rig, &mut Pose, &Transform, &Player, &PlayerInput, &Health, Has<LocalPlayer>, Option<&Mover>), With<PlayerRobot>>,
    mut sounds: MessageWriter<crate::fx::PlaySfx>,
    (map, statics): (Res<Map>, Res<Statics>),
    (state, content): (Res<MatchState>, Res<oz_sim::session::Content>),
    machines: Query<(&oz_sim::war::vehicle::VehicleBody, &Transform, Option<&crate::war::Machine>), Without<PlayerRobot>>,
    mut slow: Local<Option<f32>>,
    killcam: Res<crate::killcam::KillCam>,
) {
    if killcam.playing() {
        // (Out of sight, and the vehicles are where they were a while ago: see `killcam`.)
        for (mut rig, ..) in &mut robots {
            rig.last_pos = Vec3::NAN;
        }
        return;
    }
    let slow = *slow.get_or_insert_with(|| std::env::var("OPNIX_BOARD").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0));
    let dt = time.delta_secs().max(1e-4);
    for (mut rig, mut pose, transform, player, input, health, local, mover) in &mut robots {
        // Everyone else's feet are heard where they fall: listen for people coming.
        let footfalls = (rig.phase / PI).floor() as i32;
        if footfalls != rig.steps {
            rig.steps = footfalls;
            if !local && health.alive() && !pose.airborne && Vec2::new(pose.speed, pose.strafe).length() > 0.8 {
                // Loud enough to place: sprinters carry far, crouch-walkers barely at all.
                let (sfx, volume) = match pose.stance {
                    stance::PRONE => (Sfx::Crawl, 0.5),
                    stance::CROUCH => (Sfx::StepSoft, 0.6),
                    _ => (crate::underfoot::underfoot(&map, &statics, transform.translation), if pose.sprinting { 2.0 } else { 1.4 }),
                };
                // Dead Silence: barely a whisper.
                let perk = state.roster.iter().find(|r| r.id == player.id).map_or(player.perk, |r| r.perk);
                let hush = oz_sim::player::footstep_volume(&content, perk);
                sounds.write(crate::fx::PlaySfx::new(sfx, Some(transform.translation)).quiet(volume * hush));
                if pose.sprinting && pose.stance == stance::STAND {
                    sounds.write(crate::fx::PlaySfx::new(Sfx::StepHeavy, Some(transform.translation)).quiet(1.3 * hush));
                }
            }
        }
        let moved = if rig.last_pos.is_finite() { transform.translation - rig.last_pos } else { Vec3::ZERO };
        rig.last_pos = transform.translation;
        // Climbing: known for our own body; for others, rising steadily right at a ladder.
        let rising = moved.y / dt;
        let at = transform.translation;
        let on_ladder = map.ladders.iter().any(|l| (Vec2::new(at.x, at.z) - (Vec2::new(l.foot.x, l.foot.z) + l.out * 0.45)).length() < 0.7 && at.y > l.foot.y - 0.2 && at.y < l.top);
        pose.climbing = health.alive() && if local { mover.is_some_and(|m| m.climbing) } else { on_ladder && rising > 0.5 };
        pose.climb_rate += (rising.max(0.0) - pose.climb_rate) * (1.0 - (-dt * 8.0).exp());
        let forward = transform.rotation * Vec3::NEG_Z;
        let speed = moved.xz().length() / dt;
        // Smooth jittery network movement into a steady gait, forwards and sideways.
        let ride = state.war.seat(player.id).map(|(v, seat)| (v.kind, seat, v.spec().seats[seat].gun)).filter(|_| health.alive());
        pose.seated = match ride {
            Some((kind, seat, _)) if crate::war::board::sits(kind, seat) => 1,
            Some(_) => 2,
            None => 0,
        };
        pose.sole = ride.and_then(|(kind, seat, _)| crate::war::board::sole(kind, seat));
        pose.unarmed = ride.is_some_and(|(.., gun)| gun != oz_sim::war::vehicle::Gun::Own);
        pose.low = ride.is_some_and(|(kind, seat, _)| crate::war::board::low(kind, seat));
        // Climbing in and out: the body goes there from where it was, up over the side.
        let sat = state.war.seat(player.id).filter(|_| health.alive()).map(|(v, seat)| (v.id, seat));
        let world_from = transform.rotation;
        rig.stood.1 += dt;
        if moved.length() > 0.6 {
            rig.stood = (transform.translation - moved, 0.0);
        }
        let hull = |id: u16| machines.iter().find(|(b, ..)| b.id == id);
        if sat != rig.ride {
            let (from, alive) = (std::mem::replace(&mut rig.ride, sat), health.alive());
            // (The seat may be known a moment before or after the body is moved there.)
            let before = if rig.stood.1 < 0.25 { rig.stood.0 } else { transform.translation - moved };
            // Somebody halfway in (or out) turns round where they are.
            let midway = rig.board.take();
            rig.board = match (from, sat) {
                (None, Some((id, seat))) => Some((id, seat, before, true)),
                (Some((id, seat)), None) => Some((id, seat, transform.translation, false)),
                _ => None,
            }
            .filter(|_| alive)
            .and_then(|(id, seat, feet, into)| {
                let (body, place, _) = hull(id)?;
                // (Nobody climbs out of anything in the air: they jump.)
                let grounded = !body.aloft || place.translation.y - map.height(place.translation.x, place.translation.z) < 2.0;
                let mut feet = place.compute_affine().inverse().transform_point3(feet);
                if slow != 1.0 && feet.length() > 12.0 {
                    // (Developer pictures: put straight into it from the other side of the map.)
                    feet = Vec3::new(-body.kind.spec().half.x - 1.3, 0.0, 1.0);
                }
                if !into && !body.aloft && body.speed.abs() > BAIL {
                    rig.bail = (0.0, Quat::from_rotation_y(body.yaw) * Vec3::NEG_Z * body.speed.signum());
                    return None;
                }
                if let Some(back) = midway.clone().filter(|b| !b.shift && (b.vehicle, b.seat, b.into) == (id, seat, !into)).filter(|_| body.hp > 0.0).and_then(|b| b.back(body.kind.spec().seats[seat].shut, feet)) {
                    return Some(back);
                }
                (body.hp > 0.0 && grounded && feet.length() < 12.0).then(|| crate::war::board::Boarding::new(id, body.kind, seat, body.turret - body.yaw, feet, into)).map(|new| if let Some(b) = midway.as_ref().filter(|_| !into) { new.from_midway(b) } else { new })
            });
            // From seat to seat: hand over hand, where there is anything to see of it.
            if let (Some((id, a)), Some((to, b)), true) = (from, sat, alive)
                && id == to
            {
                rig.board = hull(id).and_then(|(body, ..)| crate::war::board::Boarding::shift(id, body.kind, a, b, body.turret - body.yaw)).map(|new| if let Some(b) = &midway { new.from_midway(b) } else { new });
            }
            (rig.hop, rig.hopping) = (Vec3::ZERO, if alive && rig.board.is_none() { 0.0 } else { 9.0 });
        }
        let first = rig.hopping == 0.0;
        rig.hopping += dt.min(0.05);
        if (first || rig.hopping < 0.25 && moved.length() > 0.6) && moved.length() < 9.0 {
            rig.hop -= moved;
        }
        let k = (rig.hopping / crate::war::CLIMB).min(1.0);
        pose.hop = world_from.inverse() * (rig.hop * (1.0 - k * k * (3.0 - 2.0 * k))) + Vec3::Y * (k * PI).sin() * 0.45 * f32::from(u8::from(rig.hop != Vec3::ZERO));
        let crew = sat.and_then(|(id, seat)| machines.iter().find(|(b, ..)| b.id == id).and_then(|(body, place, machine)| crate::war::crew(body, place, machine, seat, (input.yaw, input.pitch))));
        pose.frame = crew.as_ref().map(|c| world_from.inverse() * c.frame);
        pose.hands = crew.and_then(|c| c.hands).map(|hands| hands.map(|h| world_from.inverse() * (h - transform.translation)));
        let going = if ride.is_some() { Vec2::ZERO } else if speed > 0.05 { moved.xz() / dt * (speed.min(9.0) / speed) } else { Vec2::ZERO };
        let right = Vec2::new(-forward.z, forward.x);
        let steady = 1.0 - (-dt * 12.0).exp();
        pose.speed += (going.dot(forward.xz()) - pose.speed) * steady;
        pose.strafe += (going.dot(right) - pose.strafe) * steady;
        // In the air: known for our own body, seen from the rise and fall of the others
        // (stairs and slopes go up and down with the ground covered; a jump does not).
        pose.rise += (rising.clamp(-20.0, 20.0) - pose.rise) * (1.0 - (-dt * 20.0).exp());
        pose.airborne = health.alive() && ride.is_none() && !pose.climbing && match mover.filter(|_| local) {
            Some(mover) => !mover.grounded,
            None if pose.airborne => pose.rise.abs() > 0.4,
            None => pose.rise > 3.2 || pose.rise < -4.5,
        };
        pose.airborne |= rig.hopping < crate::war::CLIMB * 0.8;
        // Under a parachute: known for our own body, seen from how steadily the others come down.
        let steady_fall = pose.rise < -4.2 && pose.rise > -8.4 && transform.translation.y - map.height(transform.translation.x, transform.translation.z) > 1.2;
        rig.fallen = if pose.airborne && steady_fall { rig.fallen + dt } else { 0.0 };
        let hanging = health.alive() && ride.is_none() && rig.board.is_none() && !state.war.vehicles.is_empty() && match mover.filter(|_| local) {
            Some(mover) => mover.chute,
            None => rig.fallen > if rig.chute > 0.0 { 0.0 } else { 0.4 },
        };
        rig.chute = if hanging { rig.chute + dt } else { 0.0 };
        let yaw = transform.rotation.to_euler(EulerRot::YXZ).0;
        let turned = if rig.last_yaw.is_finite() { (yaw - rig.last_yaw + PI).rem_euclid(TAU) - PI } else { 0.0 };
        rig.last_yaw = yaw;
        pose.turning = turned / dt;
        pose.stance = input.stance.max(player.flags & flags::STANCE);
        pose.pitch = input.pitch;
        pose.aiming = player.flags & flags::AIMING != 0;
        pose.reloading = player.flags & flags::RELOADING != 0;
        pose.sprinting = player.flags & flags::SPRINTING != 0;
        pose.dead = !health.alive();
        let lean = if input.lean != 0 { input.lean } else { flags::lean(player.flags) };
        let lean = if pose.stance == stance::PRONE || pose.dead { 0.0 } else { lean as f32 };
        pose.lean += (lean - pose.lean) * (1.0 - (-dt * 12.0).exp());
        pose.cover = oz_sim::player::cover_yaw(input.cover).filter(|_| !pose.dead).map(|wall| (wall - yaw + PI).rem_euclid(TAU) - PI);
        pose.blind = input.held(oz_sim::player::buttons::BLIND) && !pose.dead;
        (pose.climb, pose.heading, pose.slung) = (None, None, false);
        if let Some(board) = &mut rig.board {
            board.t += dt.min(0.05) * slow;
        }
        let mut boot = None;
        let going = rig.board.as_ref().filter(|_| health.alive()).and_then(|b| hull(b.vehicle).map(|(body, place, _)| (b, body.kind.spec().seats[b.seat].shut, body, place)));
        let going = going.filter(|(b, shut, body, _)| body.hp > 0.0 && b.t < b.secs(*shut));
        if let Some((board, shut, body, place)) = going {
            let here = transform.translation;
            let back = world_from.inverse();
            match board.stage(shut) {
                crate::war::board::Stage::Walk(at, way) => {
                    let way = place.rotation * way;
                    pose.hop = back * (place.transform_point(at) - here);
                    (pose.frame, pose.hands, pose.seated, pose.unarmed) = (None, None, 0, false);
                    (pose.speed, pose.strafe, pose.pitch, pose.sprinting, pose.aiming) = (way.length(), 0.0, 0.0, way.length() > 5.5, false);
                    if way.length() > 0.1 {
                        pose.heading = Some(((-way.x).atan2(-way.z) - yaw + PI).rem_euclid(TAU) - PI);
                    }
                }
                crate::war::board::Stage::Climb(hold, share) => {
                    let turn = place.rotation * Quat::from_rotation_y(hold.yaw);
                    let sat = if crate::war::board::sits(body.kind, board.seat) { crate::war::board::SAT } else { crate::war::board::STOOD };
                    let hips = crate::war::board::STOOD.lerp(sat, share);
                    let from_here = |p: Vec3| back * (place.transform_point(p) - here);
                    pose.hop = from_here(hold.hips) - back * turn * hips;
                    pose.frame = Some(back * turn);
                    pose.hands = Some(hold.hands.map(from_here));
                    pose.climb = Some(Climb { feet: hold.feet.map(from_here), lean: hold.lean, hips, splay: hold.splay });
                    (pose.speed, pose.strafe, pose.unarmed, pose.slung, pose.airborne) = (0.0, 0.0, false, true, false);
                    // Boots on steel, hold after hold.
                    boot = Some((hold.step, place.transform_point(hold.hips)));
                }
                crate::war::board::Stage::Off(beside, left) => pose.hop = back * ((place.transform_point(beside) - here) * left),
            }
        } else if slow != 1.0 && local && let Some((id, seat)) = sat {
            // (Developer pictures: in and out, over and over.)
            let into = rig.board.as_ref().is_some_and(|b| !b.into);
            rig.board = hull(id).map(|(body, ..)| crate::war::board::Boarding::new(id, body.kind, seat, body.turret - body.yaw, Vec3::new(-body.kind.spec().half.x - 1.3, 0.0, 1.0), into));
        } else {
            if rig.board.take().is_some_and(|b| b.into && hull(b.vehicle).is_some_and(|(body, ..)| body.kind.spec().seats[b.seat].shut)) {
                // The hatch comes down behind them.
                sounds.write(crate::fx::PlaySfx::new(Sfx::Hatch, Some(transform.translation + Vec3::Y)).quiet(0.7));
            }
        }
        if let Some((step, at)) = boot && rig.heard != step {
            rig.heard = step;
            sounds.write(crate::fx::PlaySfx::new(Sfx::StepMetal, Some(at)).quiet(1.2));
        }
        // Out of something moving: over the shoulder, knees in, and up again running.
        rig.bail.0 += dt.min(0.05);
        if rig.bail.0 < TUMBLE && health.alive() && ride.is_none() {
            let k = rig.bail.0 / TUMBLE;
            let along = world_from.inverse() * rig.bail.1;
            let over = Quat::from_axis_angle(Vec3::Y.cross(along).normalize_or(Vec3::NEG_X), TAU * crate::war::board::ease(((k - 0.08) / 0.84).clamp(0.0, 1.0)));
            // Tight in the middle of it, stretched out at both ends.
            let tuck = (k * PI).sin().clamp(0.0, 1.0).sqrt();
            let middle = pose.hop + Vec3::Y * (0.9 - 0.45 * tuck);
            pose.frame = Some(over);
            pose.hop = middle - over * crate::war::board::STOOD;
            let from = |p: Vec3| middle + over * p;
            pose.climb = Some(Climb { feet: [-1.0f32, 1.0].map(|s| from(Vec3::new(s * 0.13, -0.88 + 0.5 * tuck, -0.34 * tuck + s * 0.06))), lean: 0.95 * tuck, hips: crate::war::board::STOOD, splay: 0.0 });
            pose.hands = Some([-1.0f32, 1.0].map(|s| from(Vec3::new(s * (0.32 - 0.08 * tuck), 0.05 - 0.1 * tuck, -0.2 - 0.25 * tuck))));
            (pose.slung, pose.airborne, pose.seated, pose.unarmed) = (true, false, 0, false);
        }
        if rig.chute > 0.0 && !pose.aiming && !pose.reloading && rig.angry <= 0.0 {
            // Hands up on the risers, legs swinging.
            let t = rig.chute;
            let swing = (t * 1.5).sin() * 0.1;
            pose.frame = Some(Quat::from_rotation_z(swing * 0.7) * Quat::from_rotation_x((t * 1.1).cos() * 0.05));
            pose.hands = Some([Vec3::new(-0.25, 2.0, -0.1), Vec3::new(0.25, 2.0, -0.1)]);
            let foot = |side: f32| Vec3::new(side * 0.12 - swing, 0.1 + 0.05 * side * (t * 2.3).sin(), 0.12 + 0.12 * (t * 2.3 + side).sin());
            pose.climb = Some(Climb { feet: [foot(-1.0), foot(1.0)], lean: -0.08, hips: crate::war::board::STOOD, splay: 0.0 });
            (pose.slung, pose.airborne, pose.seated) = (true, false, 2);
        }
        let gun = content.weapons.get(input.weapon as usize);
        pose.shoulder = gun.is_some_and(|def| def.shoulder_fired());
        pose.reload_time = gun.map_or(0.0, |def| def.reload);
        if health.hp < rig.last_hp - 0.5 {
            rig.hurt = 0.6;
        }
        rig.last_hp = health.hp;
    }
}

/// A flash in front of a robot leaves it seeing stars (the same rule the server uses to
/// stun bots, worked out here so every screen shows them over the same heads).
fn daze_robots(mut events: MessageReader<FxEvent>, mut sounds: MessageWriter<crate::fx::PlaySfx>, statics: Res<Statics>, mut robots: Query<(&mut Rig, &Transform, &PlayerInput, &Health)>) {
    for event in events.read() {
        let FxEvent::Flash { at, radius, seconds } = *event else { continue };
        for (mut rig, transform, input, health) in &mut robots {
            if !health.alive() {
                continue;
            }
            let eye = transform.translation + Vec3::Y * input.eye();
            if let Some(dazed) = crate::dizzy::flash_daze(eye, input.aim_dir(), at, radius, seconds, &statics) {
                if dazed > 0.6 {
                    sounds.write(crate::fx::PlaySfx::new(Sfx::Dizzy, Some(eye + Vec3::Y * 0.3)).quiet(0.7).later(0.5));
                }
                rig.dazed = rig.dazed.max(dazed);
            }
        }
    }
}

/// Robots scowl while shooting, wind up and throw grenades, and swing their guns in melee.
fn react_to_shots(mut events: MessageReader<FxEvent>, mut robots: Query<(&mut Rig, &Player)>) {
    for event in events.read() {
        let by = match event {
            FxEvent::Shot { by, .. } | FxEvent::Gear { by, .. } | FxEvent::Melee { by, .. } => *by,
            FxEvent::Hurt { player, .. } => *player,
            _ => continue,
        };
        let Some((mut rig, _)) = robots.iter_mut().find(|(_, player)| player.id == by) else {
            continue;
        };
        match event {
            FxEvent::Shot { .. } => {
                rig.angry = 1.2;
                // Shove the gun back; the spring brings it home.
                rig.kick.velocity += 7.0;
            }
            FxEvent::Gear { stage, .. } => {
                rig.cook = *stage == 0;
                if *stage == 1 {
                    rig.throw_t = 0.0;
                }
            }
            FxEvent::Melee { .. } => {
                rig.melee_t = 0.0;
                rig.angry = 1.0;
            }
            FxEvent::Hurt { strength, .. } => {
                rig.flinch = rig.flinch.max(crate::fx::hit_weight(*strength));
            }
            _ => {}
        }
    }
}

fn set(transforms: &mut Query<&mut Transform, Without<Rig>>, entity: Entity, translation: Vec3, rotation: Quat, blend: f32) {
    if let Ok(mut t) = transforms.get_mut(entity) {
        t.translation = t.translation.lerp(translation, blend);
        t.rotation = t.rotation.slerp(rotation, blend);
    }
}

impl Rig {
    /// Starts it part of the way (0..1) through its stride and reload (developer pictures).
    pub(crate) fn at(mut self, share: f32) -> Self {
        self.phase = share * TAU;
        self.reload_t = share * 2.0;
        self
    }
}

/// Drives every joint from the pose.
///
/// Everything is procedural: stance changes blend through weights that ease
/// in, the hips ride a spring so crouching and popping up have weight, gait
/// cycles scale with speed, the reload is a sequence of offsets driven by a
/// timer, and recoil is an impulse on a bouncy spring.
pub fn animate_rigs(time: Res<Time>, mut trace: Local<Option<bool>>, mut rigs: Query<(&mut Rig, &Pose)>, mut transforms: Query<&mut Transform, Without<Rig>>, mut visibility: Query<&mut Visibility, Without<Rig>>) {
    let dt = time.delta_secs().min(0.05);
    let elapsed = time.elapsed_secs();
    let blend = 1.0 - (-dt * 22.0).exp();
    let rot = |x: f32| Quat::from_rotation_x(x);
    let ease = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for (mut rig, pose) in &mut rigs {
        // Into a death the joints ease over from wherever they were, not snap.
        let blend = if pose.dead && rig.dead_for < 0.3 { 1.0 - (-dt * (8.0 + 50.0 * rig.dead_for)).exp() } else { blend };
        // Gait: the feet go where the body goes, forwards, backwards and sideways. One full
        // cycle (two steps) covers more ground the faster it moves.
        let velocity = Vec2::new(pose.strafe, -pose.speed);
        let ground_speed = velocity.length();
        let k = (ground_speed / WALK).min(1.6);
        let cycle = match pose.stance {
            stance::PRONE => 1.3,
            stance::CROUCH => 0.75 + 0.24 * ground_speed,
            _ => 0.85 + 0.31 * ground_speed,
        };
        // Turning on the spot shuffles the feet round after the body instead of spinning them.
        let still = 1.0 - (ground_speed / 0.8).min(1.0);
        rig.trail = (rig.trail - pose.turning * dt).clamp(-1.1, 1.1);
        let catch_up = if rig.trail.abs() > 0.45 || rig.shuffling { 7.0 } else { 0.0 };
        rig.shuffling = still > 0.0 && (rig.trail.abs() > 0.45 || (rig.shuffling && rig.trail.abs() > 0.05));
        rig.trail *= (-dt * (catch_up + 14.0 * (1.0 - still))).exp();
        rig.phase += (ground_speed / cycle * TAU + if rig.shuffling { 9.0 } else { 0.0 }) * dt;
        rig.drawn += dt;
        rig.throw_t += dt;
        rig.melee_t += dt;
        rig.climb += ((pose.climbing as u8 as f32) - rig.climb) * (1.0 - (-dt * 10.0).exp());
        rig.climb_phase += pose.climb_rate * dt * 5.5;
        let p = rig.phase;
        // The moment it dies: anything already lying down dies lying down, so a downed
        // robot never stands back up to fall over.
        if pose.dead && rig.dead_for == 0.0 && rig.prone > 0.4 {
            rig.death = death::PRONE;
        }
        rig.dead_for = if pose.dead { rig.dead_for + dt } else { 0.0 };
        rig.angry = (rig.angry - dt).max(0.0);
        rig.hurt = (rig.hurt - dt).max(0.0);
        rig.dazed = if pose.dead { 0.0 } else { (rig.dazed - dt).max(0.0) };
        rig.flinch = (rig.flinch - 4.6 * dt).max(0.0);
        rig.blink -= dt;
        if rig.blink < -0.12 {
            rig.blink = 2.0 + (p * 7.3).sin().abs() * 2.5;
        }

        // Stance weights ease toward the target over about a fifth of a second.
        let towards = |current: f32, target: f32, rate: f32| current + (target - current) * (1.0 - (-dt * rate).exp());
        rig.crouch = towards(rig.crouch, (pose.stance == stance::CROUCH) as u8 as f32, 11.0);
        rig.prone = towards(rig.prone, (pose.stance == stance::PRONE) as u8 as f32, 7.0);
        rig.moving = towards(rig.moving, (k * 3.0).min(1.0), 8.0);
        let (c, pr) = (rig.crouch, rig.prone);
        let st = (1.0 - c - pr).max(0.0);
        let moving = rig.moving;

        // Whole body: prone lies forward, dead falls backward.
        // Dying: a procedural fall picked by the killing blow (see `death_pose`).
        let dying = pose.dead.then(|| death_pose(rig.death, rig.fall, rig.knockback_travel, rig.dead_for));
        let (body_at, body_rot) = if let Some(d) = &dying {
            (d.body_at, d.body_rot)
        } else {
            (Vec3::new(0.0, 0.2, 1.08) * pr, Quat::IDENTITY.slerp(rot(-FRAC_PI_2), pr))
        };
        // Cover: back to the wall while waiting; turn out to face the shot when aiming or firing.
        // Blind fire keeps the back to the wall too: only the gun arm goes up and over.
        let over_top = pose.blind && pose.lean.abs() < 0.3;
        let wanted_turn = match pose.cover {
            // In cover only going to the sights turns the body out; shooting blind (or having
            // just shot) leaves the back to the wall.
            Some(turn) if !pose.aiming || pose.blind => turn,
            _ => pose.heading.unwrap_or(0.0),
        };
        // Half a turn either way is the same distance: keep going the way it already is, so
        // popping up to aim over a wall never flips back and forth or spins right round.
        let mut gap = (wanted_turn - rig.turn + PI).rem_euclid(TAU) - PI;
        if gap.abs() > 2.6 && rig.spin != 0.0 && gap.signum() != rig.spin.signum() {
            gap += TAU * rig.spin.signum();
        }
        rig.spin = if gap.abs() > 0.05 { gap } else { 0.0 };
        rig.turn += gap * (1.0 - (-dt * 10.0).exp());
        rig.turn = (rig.turn + PI).rem_euclid(TAU) - PI;
        // With a vehicle, or a hand and a foot on it already: eased into, then exactly.
        rig.crewed = if pose.frame.is_some() && dying.is_none() { rig.crewed + dt } else { 0.0 };
        let crewed = ease(rig.crewed / 0.18);
        let own = Quat::from_rotation_y(rig.turn) * body_rot;
        let body_rot = pose.frame.filter(|_| dying.is_none()).map_or(own, |frame| own.slerp(frame, crewed));
        if let Some(frame) = pose.frame.filter(|_| pose.climb.is_some()) {
            // (So that it steps off facing the way it climbed.)
            rig.turn = if crewed < 1.0 { rig.turn } else { let f = frame * Vec3::NEG_Z; (-f.x).atan2(-f.z) };
        }
        let body_at = body_at + pose.hop;
        set(&mut transforms, rig.body, body_at, body_rot, if pose.climb.is_some() || pose.heading.is_some() { 1.0 } else { blend });

        // Hunkered down behind cover: lower and folded over, so the head stays under the top
        // of a waist-high wall (the hit spheres in `weapons` drop the same way).
        let hunker_target = if pose.cover.is_some() && pose.stance == stance::CROUCH && !pose.aiming && !pose.dead { 1.0 } else { 0.0 };
        rig.hunker = towards(rig.hunker, hunker_target, 9.0);
        let hunker = rig.hunker * c;
        // How the body carries its speed: it leans into a start, back against a stop, and
        // over into a turn, on a spring that settles.
        let before = rig.drift;
        rig.drift += (velocity - before) * (1.0 - (-dt * 9.0).exp());
        let push = (velocity - before).clamp_length_max(4.0) * (1.0 - pr) * (1.0 - rig.climb);
        let lean_fwd = rig.lean_into[0].update(-velocity.y * 0.012 - push.y * 0.05, 90.0, 0.6, dt);
        let lean_side = rig.lean_into[1].update(velocity.x * 0.018 + push.x * 0.05, 90.0, 0.6, dt);
        // The hips turn part of the way into the direction of travel (walking backwards they
        // turn the other way), and the chest turns back to keep the gun on the target.
        let heading = if ground_speed > 0.4 {
            let angle = (-velocity.x).atan2(-velocity.y);
            if angle.abs() > 1.75 { angle - PI * angle.signum() } else { angle }
        } else {
            0.0
        };
        let hip_goal = heading.clamp(-1.2, 1.2) * 0.62 * (1.0 - pr) * (ground_speed / 1.5).min(1.0);
        rig.hip_yaw = towards(rig.hip_yaw, hip_goal, 9.0);
        rig.sprint = towards(rig.sprint, (pose.sprinting && !pose.aiming && !pose.dead) as u8 as f32, 8.0);
        rig.aim_k = towards(rig.aim_k, pose.aiming as u8 as f32, 14.0);
        rig.air = towards(rig.air, pose.airborne as u8 as f32, if pose.airborne { 12.0 } else { 16.0 });
        if pose.airborne {
            rig.fell = rig.fell.min(pose.rise);
        } else {
            // Landing: the legs take it, the deeper the harder it comes down.
            if rig.was_airborne {
                rig.hip.velocity += (rig.fell * 0.42).max(-4.5);
            }
            rig.fell = 0.0;
        }
        rig.was_airborne = pose.airborne;
        let breath = (elapsed * 1.7 + rig.beat).sin();
        let shift = (elapsed * 0.43 + rig.beat * 2.0).sin() * (1.0 - moving) * st * (1.0 - rig.aim_k);

        // Hips: standing bobs with the stride; crouch-walking stays low and level; kneeling is lowest.
        let run = (k * 1.1).min(1.0);
        // Highest as one leg passes under the body, lowest just after each footfall.
        let bounce = -(2.0 * p - 0.7).cos();
        let stand_hip = HIP - 0.018 - 0.055 * run - 0.05 * rig.sprint + bounce * (0.012 + 0.022 * run) * moving + breath * 0.004 * (1.0 - moving);
        let crouch_hip = 0.5 + 0.06 * moving - p.cos().abs() * 0.02 * k - 0.18 * rig.hunker;
        let hip_target = st * stand_hip + c * crouch_hip + pr * HIP;
        let hip_y = rig.hip.update(hip_target, 260.0, 0.62, dt);
        let sway = -p.sin() * 0.022 * moving * (1.0 - pr) + shift * 0.025;
        let pelvis = Quat::from_rotation_y(rig.hip_yaw + rig.trail * st - p.cos() * 0.13 * run * (st + 0.6 * c)) * Quat::from_rotation_z(-p.sin() * 0.035 * moving * st - shift * 0.03);
        set(&mut transforms, rig.hips, Vec3::new(sway, hip_y, 0.0), pelvis, 1.0);

        // Feet: planted while they carry the body, then lifted through to the next step.
        let way = if ground_speed > 0.05 { velocity / ground_speed } else { Vec2::NEG_Y };
        let legs_yaw = Quat::from_rotation_y(rig.hip_yaw + rig.trail * st);
        for side in 0..2 {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let out = -sign;
            let hip_joint = Vec3::new(-0.12 * sign, -0.02, 0.0);
            let foot = footfall(p / TAU + side as f32 * 0.5, ground_speed, cycle);
            let shuffle = if rig.shuffling { (p + side as f32 * PI).sin().max(0.0) * 0.07 } else { 0.0 };
            // Standing square with the off foot forward, narrower at a run.
            let stance_at = legs_yaw * Vec3::new(out * (0.135 - 0.055 * run), 0.0, if side == 0 { -0.09 } else { 0.1 } * (1.0 - moving));
            let step = Vec3::new(way.x, 0.0, way.y) * foot.along * moving;
            let ankle = stance_at + step + Vec3::Y * (ANKLE + foot.lift * moving + shuffle);
            // In the air: one knee tucked, the other leg trailing, both reaching down to land.
            let reach_down = (-pose.rise * 0.16).clamp(0.0, 1.0);
            let tucked = Vec3::new(out * 0.12, if side == 0 { 0.4 } else { 0.24 }, if side == 0 { -0.2 } else { 0.24 });
            let landing = Vec3::new(out * 0.16, 0.14, if side == 0 { -0.12 } else { 0.06 });
            let ankle = ankle.lerp(tucked.lerp(landing, reach_down), rig.air);
            let pitch = foot.pitch * moving * (1.0 - rig.air) - 0.5 * rig.air * (1.0 - reach_down);
            // From the body's frame into the pelvis's.
            let local = pelvis.inverse() * (ankle - Vec3::new(sway, hip_y, 0.0)) - hip_joint;
            let walk = leg(local, pelvis.inverse() * legs_yaw * Quat::from_rotation_y(-out * 0.16 * (1.0 - moving)) * rot(pitch));
            // Kneeling: worked out from the hip height so the front foot is flat on the
            // ground and the back knee rests on it (no sinking into the floor).
            let kneel = kneel_leg(rig.hip.value, side == 0);
            let kneel = [rot(kneel.0), rot(kneel.1), rot(if side == 0 { -kneel.0 - kneel.1 } else { -0.9 })];
            // Prone: legs out straight and a little apart; crawling, a knee is drawn up and
            // out to the side and pushes off.
            let push = (p + side as f32 * PI).sin().max(0.0) * k.mul_add(2.5, 0.0).min(1.0);
            let prone = [Quat::from_rotation_z(out * (0.1 + 0.55 * push)) * rot(0.45 * push), rot(-1.1 * push), rot(-1.1)];
            // On a ladder: knees come up one after the other, in time with the hands.
            let up = (rig.climb_phase + side as f32 * PI).sin();
            let ladder = [rot(0.75 + 0.55 * up), rot(-1.0 - 0.5 * up.max(0.0)), rot(0.25)];
            let kneeling = c * (1.0 - moving) * (1.0 - rig.air);
            let pose_leg = |i: usize| walk[i].slerp(kneel[i], kneeling).slerp(prone[i], pr).slerp(ladder[i], rig.climb);
            let quick = 1.0 - (-dt * 40.0).exp();
            set(&mut transforms, rig.thighs[side], hip_joint, pose_leg(0), quick);
            set(&mut transforms, rig.shins[side], Vec3::new(0.0, -THIGH, 0.0), pose_leg(1), quick);
            set(&mut transforms, rig.feet[side], Vec3::new(0.0, -CALF, 0.0), pose_leg(2), quick);
        }

        // Reload: tip the gun in, drop the magazine, slap a fresh one home, bring it back up.
        let reload_time = if pose.reload_time > 0.1 { pose.reload_time } else { 2.0 };
        if pose.reloading {
            rig.reload_t += dt;
            if rig.reload_t > 0.68 * reload_time && !rig.slapped {
                rig.slapped = true;
                rig.kick.velocity -= 5.0;
            }
        } else {
            rig.reload_t = 0.0;
            rig.slapped = false;
        }
        rig.reload = towards(rig.reload, pose.reloading as u8 as f32, 9.0);
        let r = rig.reload;
        // How far through it is; shells go in one after another, each its own little reload.
        let reload_p = (rig.reload_t / reload_time).fract();
        let fumble = r * (0.02 * (reload_p * 21.0).sin() * hump(reload_p, 0.1, 0.62) + 0.035 * hump(reload_p, 0.62, 0.76));
        let kick = rig.kick.update(0.0, 420.0, 0.35, dt);

        // Upper body: lean into the run, peek out of cover, aim where the player looks.
        let prone = pr > 0.5 && !pose.dead;
        let torso_lean = st * (-0.035 - 0.05 * k - 0.16 * rig.sprint - 0.05 * rig.aim_k) + c * (-0.24 - 0.1 * moving) - 0.45 * hunker - lean_fwd * (1.0 - pr) - 0.12 * rig.air + breath * 0.008 * (1.0 - moving);
        // Leaning out to aim rolls the whole torso; blind fire (leaning without aiming) keeps
        // the body in and only pushes the gun round the corner.
        // Blind fire over the top leans a little away from the raised arm, head tucked down.
        rig.blind = towards(rig.blind, over_top as u8 as f32, 14.0);
        let b = rig.blind;
        if pose.cover.is_some() && *trace.get_or_insert_with(|| std::env::var_os("OPNIX_POSE_TRACE").is_some()) {
            info!("pose trace: blind {} lean {:.2} over_top {over_top} b {b:.2} turn {:.2} aiming {} stance {} cover {:?}", pose.blind, pose.lean, rig.turn, pose.aiming, pose.stance, pose.cover);
        }
        let roll = Quat::from_rotation_z(-pose.lean * (0.06 + 0.24 * rig.aim_k) + 0.12 * b - lean_side * (1.0 - pr));
        // The chest turns against the hips with each stride, more at a sprint.
        let twist = Quat::from_rotation_y((p.cos() * (0.07 + 0.13 * rig.sprint) * run * (1.0 - 0.7 * rig.aim_k) + rig.hip_yaw * 0.25) * (1.0 - pr) - 0.12 * st * (1.0 - rig.sprint));
        let impact = rig.flinch * (1.0 - 0.75 * pr);
        let torso_rot = roll * rot(torso_lean) * twist;
        // Never in time with the shot that hit it: the chest is knocked back on top.
        set(&mut transforms, rig.torso, Vec3::Y * 0.06 + Vec3::Z * 0.04 * impact, pelvis.inverse() * roll * rot(torso_lean + 0.22 * impact) * twist, blend);
        // Changing guns: the old one is already gone, the new one comes up from below.
        let stow = 1.0 - ease(rig.drawn / 0.42);
        let slung = rig.sprint * (1.0 - r);
        let carry = -0.42 * slung - 0.32 * r - 1.0 * stow - 0.12 * rig.air + breath * 0.006 * (1.0 - moving);
        let correction = pr * FRAC_PI_2 - (1.0 - pr) * torso_lean;
        let aim_pitch = if pose.dead { -0.9 } else { (pose.pitch + carry).clamp(-1.3, 1.3) + correction + kick * 0.12 };
        let aim_pitch = aim_pitch + (-1.35 - aim_pitch) * rig.climb;
        // Running flat out the gun is carried across the chest and swings with the strides.
        let across = Quat::from_rotation_y(0.85 * slung + p.cos() * 0.1 * slung);
        let tilt = across * Quat::from_rotation_z(0.38 * r + fumble * 2.0 - 0.25 * slung + 0.2 * stow);
        let melee = if rig.melee_t < 0.42 { (rig.melee_t / 0.42 * PI).sin() } else { 0.0 };
        let aim_at = Vec3::Y * SHOULDER
            + Vec3::new(pose.lean * 0.4, 0.0, 0.0).lerp(Vec3::new(-0.04, 0.03, -0.04), rig.aim_k) * (1.0 - b)
            + Vec3::new(p.cos() * 0.03, -0.03 + (2.0 * p).sin().abs() * 0.025, 0.05) * slung
            + Vec3::new(0.0, (2.0 * p - 0.4).cos() * 0.008 * run, 0.0)
            + Vec3::new(0.0, 0.05, -0.3) * melee
            + Vec3::new(0.0, -0.05 * r + fumble, 0.07 * kick.max(0.0) - 0.03 * kick.min(0.0));
        // Firing blind the gun arm swings round to point exactly where the player looks, over
        // the top or round the edge, while the body stays turned to the wall: undo the body's
        // turn and the torso's hunch, then aim with the look itself.
        let body_frame = Quat::from_rotation_y(rig.turn) * torso_rot;
        let look = rot(pose.pitch.clamp(-1.2, 1.2));
        // Over the top: the right arm swings up from its shoulder and back over the wall, angled
        // up, and the hand holds the gun level, pointing where the player looks.
        let raise = 1.3 + 0.1 * kick;
        let shoulder = Vec3::new(0.27, SHOULDER + 0.02, 0.0);
        let (aim_at, aim_rot) = if over_top {
            let arm_rot = body_frame.inverse() * look * rot(raise);
            let at = shoulder - arm_rot * Vec3::new(0.27, 0.02, 0.0);
            // Where that puts the gun, above the feet: then reach up (the arm slides out of
            // its shoulder) until it is clear over waist-high cover, where the shots come from.
            let grip = |at: Vec3| hip_y + 0.06 + (body_frame * (at + arm_rot * GRIP)).y;
            let reach = (BLIND_GUN_HEIGHT - grip(at)).clamp(0.0, 0.45);
            let at = at + body_frame.inverse() * Vec3::Y * reach;
            (aim_at.lerp(at, b), arm_rot)
        } else if pose.blind {
            (aim_at, body_frame.inverse() * look)
        } else {
            // Level and on target whatever the chest is doing (the correction already took the
            // chest's lean out of the pitch; this takes the twist out).
            let steady = Quat::IDENTITY.slerp(twist.inverse(), (1.0 - pr) * (1.0 - rig.climb));
            (aim_at, steady * rot(aim_pitch + 0.4 * melee) * Quat::from_rotation_y(0.5 * melee) * tilt)
        };
        set(&mut transforms, rig.aim, aim_at, aim_rot, if prone { blend } else { 1.0 - (-dt * 30.0).exp() });
        let wrist = if over_top { rot(-raise) } else { Quat::IDENTITY };
        // A rocket tube rides up on the shoulder; nothing else does.
        let grip = if pose.shoulder && !over_top && !pose.dead { SHOULDER_GRIP } else { GRIP };
        // Both hands needed: it hangs across the back.
        let (grip, wrist) = if pose.slung { (Vec3::new(0.16, -0.12, 0.24), Quat::from_rotation_z(0.6) * rot(FRAC_PI_2)) } else { (grip, wrist) };
        set(&mut transforms, rig.gun, grip, wrist, 1.0 - (-dt * 30.0).exp());
        // The left arm: wound back over the shoulder while a grenade cooks, then an overarm throw.
        let arm = if rig.cook {
            rot(2.2) * Quat::from_rotation_z(0.3)
        } else if rig.throw_t < 0.45 {
            let k = ease(rig.throw_t / 0.45);
            rot(2.2 - 3.0 * k) * Quat::from_rotation_z(0.3 * (1.0 - k))
        } else {
            Quat::IDENTITY
        };
        let throwing = rig.cook || rig.throw_t < 0.45;
        // On a ladder both hands reach up rung over rung; the gun hangs on its sling.
        let reach = |side: f32| rot(2.5 + 0.45 * (rig.climb_phase + side * PI).sin());
        let arm = arm.slerp(reach(0.0), rig.climb);
        // One-handed blind fire: the off hand stays down behind cover, braced on the wall at
        // its side, and stays at the shoulder while the gun arm goes up.
        let braced = pose.blind && !pose.dead && !rig.cook && rig.throw_t >= 0.45;
        let arm = if braced { (body_frame * aim_rot).inverse() * Quat::from_rotation_y(rig.turn) * Quat::from_rotation_y(-0.35) * rot(-0.6) } else { arm };
        // Arms swing from the shoulder; braced, back at the left shoulder while the gun is away.
        let left = SHOULDER_JOINT * Vec3::new(-1.0, 1.0, 1.0);
        let arm_at = if braced { aim_rot.inverse() * (Vec3::Y * SHOULDER - aim_at) } else { left - arm * left };
        set(&mut transforms, rig.arms[0], arm_at, arm, blend);
        let right = Quat::IDENTITY.slerp(reach(1.0), rig.climb);
        set(&mut transforms, rig.arms[1], SHOULDER_JOINT - right * SHOULDER_JOINT, right, blend);
        // The hands: the right one stays on the grip; the left holds the gun up, and in a
        // reload goes down to the magazine, away with it, and back up with a fresh one.
        let held = grip - GRIP;
        let grip_hand = grip + Vec3::Z * 0.03;
        let (off_hand, magazine) = if throwing || rig.climb > 0.5 || braced {
            (Vec3::new(-0.2, -0.06, -0.55), false)
        } else {
            let (hand, magazine) = if pose.reloading { reload_hand(rig.support, reload_p) } else { (rig.support, false) };
            (hand + held, magazine)
        };
        for (side, hand) in [off_hand, grip_hand].into_iter().enumerate() {
            let out = side as f32 * 2.0 - 1.0;
            let shoulder = SHOULDER_JOINT * Vec3::new(out, 1.0, 1.0);
            let [(at_upper, upper), (at_fore, fore)] = arm_joints(shoulder, hand, Vec3::new(out * 0.55, -1.0, 0.25));
            let follow = 1.0 - (-dt * 26.0).exp();
            set(&mut transforms, rig.limbs[side][0], at_upper, upper, follow);
            set(&mut transforms, rig.limbs[side][1], at_fore, fore, follow);
        }
        if let Ok(mut v) = visibility.get_mut(rig.magazine) {
            v.set_if_neq(if magazine && pose.reloading { Visibility::Inherited } else { Visibility::Hidden });
        }
        // The head follows the aim, and glances down at the gun while reloading.
        let head_pitch = if pose.dead { 0.0 } else { pose.pitch * 0.8 + correction - 0.35 * r - 0.5 * hunker };
        // The head stays level and on the target while the chest twists and leans under it, and
        // looks about a little with nothing to do.
        let look_about = (elapsed * 0.31 + rig.beat).sin() * (elapsed * 0.83 + rig.beat).sin() * 0.3 * (1.0 - moving) * (1.0 - rig.aim_k) * st;
        let level = twist.inverse() * Quat::from_rotation_z(lean_side * 0.7 * (1.0 - pr)) * Quat::from_rotation_y(look_about * (rig.angry <= 0.0) as u8 as f32);
        // Seeing stars: the head lolls round in slow circles.
        let woozy = rig.dazed.min(1.0);
        let lolly = Quat::from_rotation_z((elapsed * 3.4).sin() * 0.28 * woozy) * rot((elapsed * 3.4).cos() * 0.18 * woozy);
        set(&mut transforms, rig.head, Vec3::Y * NECK, level * rot(head_pitch) * lolly, blend);
        crate::dizzy::spin_stars(rig.stars, rig.dazed, elapsed, &mut transforms, &mut visibility);
        // Crewing something: the body goes with the vehicle or its gun, the head still looks where
        // the player does, and the hands are on the wheel or the grips.
        if let Some(frame) = pose.frame.filter(|_| dying.is_none()) {
            let sitting = pose.seated == 1;
            let hips_at = match pose.climb {
                Some(climb) => climb.hips,
                None if sitting => crate::war::board::SAT,
                None => Vec3::new(0.0, hip_y, 0.0),
            };
            set(&mut transforms, rig.hips, hips_at, Quat::IDENTITY, crewed);
            if let Some(climb) = pose.climb {
                // Feet on what they stand on, knees where that leaves them.
                let back = (Transform::from_translation(pose.hop).with_rotation(frame) * Transform::from_translation(hips_at)).compute_affine().inverse();
                for side in 0..2 {
                    let joint = Vec3::new(if side == 0 { -0.12 } else { 0.12 }, -0.02, 0.0);
                    let sole = back.transform_point3(climb.feet[side]) + Vec3::Y * ANKLE;
                    let [thigh, shin, foot] = splayed(sole - joint, if side == 0 { climb.splay } else { -climb.splay });
                    set(&mut transforms, rig.thighs[side], joint, thigh, crewed);
                    set(&mut transforms, rig.shins[side], Vec3::new(0.0, -THIGH, 0.0), shin, crewed);
                    set(&mut transforms, rig.feet[side], Vec3::new(0.0, -CALF, 0.0), foot, crewed);
                }
            } else if let Some(sole) = pose.sole.filter(|_| sitting) {
                // Boots on the floor of the cab.
                for side in 0..2 {
                    let joint = Vec3::new(if side == 0 { -0.12 } else { 0.12 }, -0.02, 0.0);
                    let at = Vec3::new(if side == 0 { -0.14 } else { 0.14 }, sole + ANKLE, -0.46) - hips_at;
                    let [thigh, shin, foot] = splayed(at - joint, 0.0);
                    set(&mut transforms, rig.thighs[side], joint, thigh, crewed);
                    set(&mut transforms, rig.shins[side], Vec3::new(0.0, -THIGH, 0.0), shin, crewed);
                    set(&mut transforms, rig.feet[side], Vec3::new(0.0, -CALF, 0.0), foot, crewed);
                }
            } else if sitting {
                // Knees up and feet flat on the floor.
                for side in 0..2 {
                    let sign = if side == 0 { 1.0 } else { -1.0 };
                    set(&mut transforms, rig.thighs[side], Vec3::new(-0.12 * sign, -0.02, 0.0), Quat::from_rotation_z(-0.12 * sign) * rot(1.32), 1.0);
                    set(&mut transforms, rig.shins[side], Vec3::new(0.0, -THIGH, 0.0), rot(-1.02), 1.0);
                    set(&mut transforms, rig.feet[side], Vec3::new(0.0, -CALF, 0.0), rot(-0.3), 1.0);
                }
            }
            let look = frame.inverse() * rot(pose.pitch * 0.8);
            let chest = match pose.hands {
                _ if let Some(climb) = pose.climb => rot(-climb.lean),
                // Shoulders behind the gun and shaken by it; relaxed at the wheel.
                Some(_) if sitting => rot(-0.06 + breath * 0.01),
                Some(_) => rot(-0.2 + 0.05 * kick),
                // Their own gun: the chest turns right round to aim it.
                None => frame.inverse() * torso_rot,
            };
            set(&mut transforms, rig.torso, Vec3::Y * 0.06, chest, crewed);
            let to_head = if let Some(climb) = pose.climb {
                // Eyes on where they are going.
                rot(climb.lean * 0.7)
            } else if pose.hands.is_some() { Quat::IDENTITY.rotate_towards(chest.inverse() * look, 1.35) } else { rot(pose.pitch * 0.8 - torso_lean) };
            set(&mut transforms, rig.head, Vec3::Y * NECK, to_head, crewed);
            if let Some(hands) = pose.hands {
                set(&mut transforms, rig.aim, Vec3::Y * SHOULDER, Quat::IDENTITY, crewed);
                let chain = Transform::from_translation(pose.hop).with_rotation(frame) * Transform::from_translation(hips_at) * Transform::from_translation(Vec3::Y * 0.06).with_rotation(chest) * Transform::from_translation(Vec3::Y * SHOULDER);
                let back = chain.compute_affine().inverse();
                // Reaching for it on the way over.
                let reach = ease(rig.hopping / crate::war::CLIMB);
                for (side, hand) in hands.into_iter().enumerate() {
                    let out = side as f32 * 2.0 - 1.0;
                    set(&mut transforms, rig.arms[side], Vec3::ZERO, Quat::IDENTITY, crewed);
                    let hand = Vec3::new(out * 0.3, -0.35, -0.2).lerp(back.transform_point3(hand), reach);
                    let shoulder = SHOULDER_JOINT * Vec3::new(out, 1.0, 1.0);
                    let [(at_upper, upper), (at_fore, fore)] = arm_joints(shoulder, hand, Vec3::new(out * 0.8, -1.0, 0.3));
                    set(&mut transforms, rig.limbs[side][0], at_upper, upper, crewed);
                    set(&mut transforms, rig.limbs[side][1], at_fore, fore, crewed);
                }
            }
        }
        if let Ok(mut aerial) = transforms.get_mut(rig.aerial) {
            let long = if pose.low { 0.12 } else { 1.0 };
            if aerial.scale.y != long {
                let near = aerial.scale.y + (long - aerial.scale.y) * (1.0 - (-dt * if pose.low { 11.0 } else { 4.0 }).exp());
                aerial.scale = Vec3::new(1.0, if (near - long).abs() < 0.01 { long } else { near }, 1.0);
            }
        }
        if let Ok(mut v) = visibility.get_mut(rig.gun) {
            v.set_if_neq(if pose.unarmed { Visibility::Hidden } else { Visibility::Inherited });
        }
        // A dying robot's joints go limp and follow the fall instead.
        if let Some(d) = &dying {
            set(&mut transforms, rig.hips, Vec3::Y * d.hip, Quat::IDENTITY, blend);
            for side in 0..2 {
                let sign = if side == 0 { 1.0 } else { -1.0 };
                set(&mut transforms, rig.thighs[side], Vec3::new(-0.12 * sign, -0.02, 0.0), rot(d.legs[side].0), blend);
                set(&mut transforms, rig.shins[side], Vec3::new(0.0, -THIGH, 0.0), rot(d.legs[side].1), blend);
                set(&mut transforms, rig.feet[side], Vec3::new(0.0, -CALF, 0.0), rot(-0.35), blend);
                // Limp arms hang from their shoulders.
                let shoulder = SHOULDER_JOINT * Vec3::new(-sign, 1.0, 1.0);
                set(&mut transforms, rig.arms[side], shoulder - d.arms[side] * shoulder, d.arms[side], blend);
            }
            set(&mut transforms, rig.torso, Vec3::Y * 0.06, d.torso, blend);
            set(&mut transforms, rig.head, Vec3::Y * NECK, d.head, blend);
        }

        // Face: dead > hurt > angry > blink > smile.
        let current = pose.face.unwrap_or(if pose.dead {
            face::DEAD
        } else if rig.dazed > 0.0 {
            face::DIZZY
        } else if rig.hurt > 0.0 {
            face::HURT
        } else if rig.angry > 0.0 || pose.aiming {
            face::ANGRY
        } else if rig.blink < 0.0 {
            face::BLINK
        } else {
            face::SMILE
        });
        for (index, entity) in rig.faces.iter().enumerate() {
            if let Ok(mut v) = visibility.get_mut(*entity) {
                let wanted = if index == current { Visibility::Inherited } else { Visibility::Hidden };
                if *v != wanted {
                    *v = wanted;
                }
            }
        }
    }
}

/// Where one foot is in its stride.
struct Footfall {
    /// Ahead of (positive) or behind the hips along the way it moves, in metres.
    along: f32,
    lift: f32,
    /// Toe up is positive.
    pitch: f32,
}

/// One foot `phase` cycles into its stride (it lands at 0), at this speed, a full cycle
/// covering `cycle` metres: on the ground it moves back exactly as fast as the body moves
/// on, so it does not slide; then it swings through, higher and later the faster it goes.
fn footfall(phase: f32, speed: f32, cycle: f32) -> Footfall {
    let t = phase.rem_euclid(1.0);
    let duty = (0.62 - 0.055 * speed).clamp(0.3, 0.62);
    let stride = duty * cycle;
    // A runner lands nearly under the body and pushes off well behind it.
    let (front, back) = (stride * (0.5 - 0.02 * speed), -stride * (0.5 + 0.02 * speed));
    let smooth = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    if t < duty {
        let u = t / duty;
        // The heel comes up as the foot falls behind: the ankle rises over the toes.
        let heel = smooth((u - 0.55) / 0.45);
        Footfall { along: front + (back - front) * u, lift: 0.1 * heel, pitch: 0.22 * (1.0 - smooth(u / 0.18)) - 0.75 * heel }
    } else {
        let u = (t - duty) / (1.0 - duty);
        let height = 0.05 + 0.055 * speed.min(7.0);
        let arc = (PI * u.powf(0.75)).sin();
        Footfall { along: back + (front - back) * smooth(u), lift: 0.1 * (1.0 - smooth(u / 0.5)) + height * arc, pitch: -0.75 * (1.0 - smooth(u / 0.6)) + 0.22 * smooth((u - 0.5) / 0.5) }
    }
}

/// The bend of a two-part limb: angles off the straight line at its root and at its joint.
fn bend(a: f32, b: f32, reach: f32) -> (f32, f32) {
    let d = reach.clamp((a - b).abs() + 0.02, a + b - 2e-3);
    let root = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0).acos();
    let joint = PI - ((a * a + b * b - d * d) / (2.0 * a * b)).clamp(-1.0, 1.0).acos();
    (root, joint)
}

/// Thigh, shin and foot rotations that put the ankle at `ankle` (from the hip joint) with the
/// knee forward and the foot turned to `foot`.
fn leg(ankle: Vec3, foot: Quat) -> [Quat; 3] {
    let (root, joint) = bend(THIGH, CALF, ankle.length());
    // Forwards and backwards first, then out to the side: the knee keeps facing ahead.
    let side = (ankle.x / ankle.length().max(0.05)).clamp(-0.9, 0.9).asin();
    let ahead = (-ankle.z).atan2(-ankle.y);
    let thigh = Quat::from_rotation_x(ahead) * Quat::from_rotation_z(side) * Quat::from_rotation_x(root);
    let shin = Quat::from_rotation_x(-joint);
    [thigh, shin, (thigh * shin).inverse() * foot]
}

/// The same, flat-footed, with the knee swung this far round to the left.
fn splayed(ankle: Vec3, splay: f32) -> [Quat; 3] {
    let [thigh, shin, _] = leg(ankle, Quat::IDENTITY);
    let thigh = Quat::from_axis_angle(-ankle.normalize_or(Vec3::NEG_Y), splay) * thigh;
    [thigh, shin, (thigh * shin).inverse() * Quat::from_rotation_y(splay * 0.5)]
}

/// Where the knee of a leg from `hip` to `ankle` is, on somebody turned like `frame`.
#[cfg(test)]
pub(crate) fn knee(hip: Vec3, ankle: Vec3, frame: Quat, splay: f32) -> Vec3 {
    let [thigh, ..] = splayed(frame.inverse() * (ankle - hip), splay);
    hip + frame * thigh * Vec3::new(0.0, -THIGH, 0.0)
}

/// Upper arm and forearm, placed so the palm is at `hand` with the elbow toward `elbow`.
fn arm_joints(shoulder: Vec3, hand: Vec3, elbow: Vec3) -> [(Vec3, Quat); 2] {
    let to = hand - shoulder;
    let line = to.normalize_or(Vec3::NEG_Z);
    let (root, _) = bend(UPPER_ARM, FOREARM, to.length());
    let away = (elbow - line * elbow.dot(line)).normalize_or(Vec3::NEG_Y);
    let joint = shoulder + (line * root.cos() + away * root.sin()) * UPPER_ARM;
    let hang = |dir: Vec3| Quat::from_rotation_arc(Vec3::NEG_Y, dir.normalize_or(Vec3::NEG_Y));
    [(shoulder, hang(joint - shoulder)), (joint, hang(hand - joint))]
}

/// 0, up to 1 and back to 0 over `[a, b]`.
fn hump(t: f32, a: f32, b: f32) -> f32 {
    if t <= a || t >= b { 0.0 } else { ((t - a) / (b - a) * PI).sin() }
}

/// The off hand `t` (0..1) through a reload, from the aiming joint, and whether it carries
/// the fresh magazine.
fn reload_hand(support: Vec3, t: f32) -> (Vec3, bool) {
    let magazine = GRIP + Vec3::new(-0.01, -0.17, -0.12);
    let pouch = Vec3::new(-0.2, -0.46, -0.12);
    let bolt = GRIP + Vec3::new(-0.05, 0.09, -0.02);
    let keys = [(0.0, support), (0.1, magazine), (0.16, magazine), (0.34, pouch), (0.44, pouch), (0.6, magazine - Vec3::Y * 0.09), (0.68, magazine), (0.74, magazine), (0.84, bolt), (0.9, bolt + Vec3::Z * 0.09), (1.0, support)];
    let i = keys.iter().rposition(|key| key.0 <= t).unwrap_or(0).min(keys.len() - 2);
    let u = ((t - keys[i].0) / (keys[i + 1].0 - keys[i].0)).clamp(0.0, 1.0);
    (keys[i].1.lerp(keys[i + 1].1, u * u * (3.0 - 2.0 * u)), t > 0.4 && t < 0.68)
}

/// The ways a robot can go down.
pub mod death {
    /// Body shot: the knees buckle, then it pitches forward onto its face.
    pub const CRUMPLE: u8 = 0;
    /// Headshot: a stiff jolt, knees go, then it slumps over the way it was hit.
    pub const SLUMP: u8 = 1;
    /// Close-range blast or shotgun: thrown back off its feet, twisting as it goes.
    pub const KNOCKBACK: u8 = 2;
    /// Already down on the ground (downed, or shot while prone): a last shudder, then it
    /// rolls half over and goes still. It never gets up first.
    pub const PRONE: u8 = 3;
    /// Body shot from the side: spun round by the hit, staggers a step and topples sideways.
    pub const SPIN: u8 = 4;
    /// Stumbles back two steps, arms flailing, and lands flat on its back.
    pub const STAGGER: u8 = 5;
}

/// Where every joint of a dying robot is, `t` seconds into its fall.
struct Death {
    body_at: Vec3,
    body_rot: Quat,
    hip: f32,
    /// (thigh, shin) for left and right.
    legs: [(f32, f32); 2],
    arms: [Quat; 2],
    torso: Quat,
    head: Quat,
}

/// A procedural, rag-doll-ish fall: phases eased into each other, limbs that
/// flop on decaying wobbles, and a little bounce when it hits the ground.
fn death_pose(kind: u8, fall: Vec3, travel: f32, t: f32) -> Death {
    let smooth = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    // Accelerating into the ground, like a real fall.
    let drop = |x: f32| x.clamp(0.0, 1.0).powi(2);
    let rot = |x: f32| Quat::from_rotation_x(x);
    let push = Vec3::new(fall.x, 0.0, fall.z).normalize_or(Vec3::Z);
    // Tips the top of the body toward `dir` by `angle`.
    let tilt = |dir: Vec3, angle: f32| Quat::from_axis_angle(Vec3::Y.cross(dir).normalize_or(Vec3::X), angle);
    // The bounce after landing at `t0`.
    let settle = |t0: f32, amount: f32| if t > t0 { amount * (-(t - t0) * 8.0).exp() * ((t - t0) * 24.0).sin() } else { 0.0 };
    // Loose limbs swinging on a dying wobble from `t0`.
    let flop = |t0: f32, phase: f32| if t > t0 { ((t - t0) * 14.0 + phase).sin() * (-(t - t0) * 4.0).exp() } else { 0.0 };
    let limp = |out: f32, forward: f32, side: f32| rot(forward) * Quat::from_rotation_z(out * side);
    match kind {
        death::PRONE => {
            // Face down already: a shudder through the frame, then it rolls half onto its side.
            let shudder = if t < 0.5 { (t * 38.0).sin() * 0.06 * (1.0 - t / 0.5) } else { 0.0 };
            let roll = smooth((t - 0.35) / 0.6);
            let side = if fall.x >= 0.0 { 1.0 } else { -1.0 };
            let land = flop(0.95, 0.0);
            Death {
                body_at: Vec3::new(0.0, 0.2 + 0.08 * roll, 1.08) + Vec3::X * side * 0.2 * roll,
                body_rot: Quat::from_rotation_z(side * (1.1 * roll + settle(0.95, 0.08))) * rot(-FRAC_PI_2 + shudder),
                hip: HIP,
                legs: [(0.15 + 0.45 * roll, -0.2 - 0.6 * roll), (-0.05 + 0.1 * roll, -0.1 - 0.2 * roll)],
                arms: [limp(0.4 + 0.5 * roll, 2.6 - 1.6 * roll + 0.3 * land, 1.0), limp(0.3, 2.4 - 0.4 * roll - 0.2 * land, -1.0)],
                torso: rot(shudder * 2.0) * Quat::from_rotation_z(0.2 * roll * side),
                head: rot(0.5 + 0.4 * roll) * Quat::from_rotation_y(0.7 * roll * side),
            }
        }
        death::SPIN => {
            // Twisted round by the hit, one staggering step, then over sideways.
            let side = if fall.x >= 0.0 { 1.0 } else { -1.0 };
            let twist = smooth(t / 0.35);
            let knees = smooth((t - 0.2) / 0.3);
            let over = drop((t - 0.35) / 0.45);
            let hip = HIP + (0.62 - HIP) * knees;
            let dir = Vec3::new(side, 0.0, 0.25).normalize();
            let land = flop(0.8, 1.0);
            Death {
                body_at: dir * 0.45 * smooth(t / 0.8),
                body_rot: Quat::from_rotation_y(side * 1.9 * twist) * tilt(dir, 1.5 * over + settle(0.8, 0.12)),
                hip,
                legs: [(0.6 * knees - 0.3 * over, -0.9 * knees * (1.0 - 0.5 * over)), (-0.3 * knees + 0.5 * over, -0.3 * knees)],
                arms: [limp(0.3 + 1.1 * twist * (1.0 - 0.5 * over), 0.4 * over + 0.5 * land, 1.0), limp(0.2 + 0.4 * twist, 0.9 * twist - 0.3 * land, -1.0)],
                torso: Quat::from_rotation_y(side * 0.5 * twist) * rot(-0.2 * knees),
                head: rot(-0.3 * knees) * Quat::from_rotation_y(side * 0.6 * twist),
            }
        }
        death::STAGGER => {
            // Two stumbling steps back, arms windmilling, then flat on its back.
            let step = smooth(t / 0.7);
            let over = drop((t - 0.55) / 0.4);
            let wind = if t < 0.8 { (t * 16.0).sin() } else { 0.0 };
            let land = flop(0.95, 0.0);
            let stride = (t * 11.0).sin() * (1.0 - over);
            Death {
                body_at: push * 0.9 * step + Vec3::Y * 0.12 * over,
                body_rot: tilt(push, 1.55 * over + 0.12 * step + settle(0.95, 0.12)),
                hip: HIP - 0.08 * step,
                legs: [(0.5 * stride + 0.9 * over, -0.4 * stride.max(0.0) - 0.3 * over), (-0.5 * stride + 0.6 * over, -0.4 * (-stride).max(0.0) - 0.5 * over)],
                arms: [limp(0.6 + 0.3 * wind, 1.6 + 0.9 * wind + 0.5 * land, 1.0), limp(0.6 - 0.3 * wind, 1.6 - 0.9 * wind - 0.4 * land, -1.0)],
                torso: rot(0.3 * step),
                head: rot(0.5 * step - 0.3 * over),
            }
        }
        death::KNOCKBACK => {
            let k = drop(t / 0.42);
            let spin = Quat::from_rotation_y(if fall.x >= 0.0 { 1.0 } else { -1.0 } * 1.2 * smooth(t / 0.55));
            let lift = if t < 0.42 { (t / 0.42 * std::f32::consts::PI).sin() * 0.4 } else { 0.0 };
            let angle = FRAC_PI_2 * k + settle(0.42, 0.14);
            let thrown = push * travel * smooth(t / 0.5);
            let land = flop(0.42, 0.0);
            Death {
                body_at: thrown + Vec3::Y * (lift + 0.14 * k),
                body_rot: spin * tilt(push, angle),
                hip: HIP,
                legs: [(1.0 * smooth(t / 0.25) - 0.6 * k + 0.3 * land, -0.5 * smooth(t / 0.25)), (0.5 * smooth(t / 0.3) - 0.3 * k - 0.3 * land, -0.9 * smooth(t / 0.3))],
                arms: [limp(0.9 * smooth(t / 0.2), 2.0 * smooth(t / 0.3) - 0.8 * k + 0.5 * land, 1.0), limp(0.7 * smooth(t / 0.25), 1.6 * smooth(t / 0.3) - 0.6 * k - 0.4 * land, -1.0)],
                torso: rot(0.35 * smooth(t / 0.3)),
                head: rot(0.6 * smooth(t / 0.25) - 0.4 * k),
            }
        }
        death::SLUMP => {
            // Stiff for a beat, then down to the knees, then over sideways.
            let jolt = if t < 0.18 { (t / 0.18 * std::f32::consts::PI).sin() * 0.18 } else { 0.0 };
            let knees = smooth((t - 0.12) / 0.35);
            let over = drop((t - 0.5) / 0.5);
            let hip = HIP + (0.48 - HIP) * knees;
            let dir = (push + Vec3::new(0.35, 0.0, 0.0)).normalize_or(push);
            let angle = 1.5 * over + settle(1.0, 0.1) + jolt;
            let land = flop(1.0, 0.0);
            let kneel = [kneel_leg(hip, true), kneel_leg(hip, false)];
            Death {
                body_at: dir * 0.3 * over,
                body_rot: tilt(dir, angle),
                hip,
                legs: [(kneel[0].0 * knees * (1.0 - 0.6 * over), kneel[0].1 * knees * (1.0 - 0.5 * over)), (kneel[1].0 * knees, kneel[1].1 * knees * (1.0 - 0.3 * over))],
                arms: [limp(0.15 + 0.5 * over, -0.2 * knees + 0.6 * over + 0.4 * land, 1.0), limp(0.15 + 0.3 * over, -0.2 * knees + 0.3 * over - 0.3 * land, -1.0)],
                torso: rot(-0.45 * knees + 0.2 * over) * Quat::from_rotation_z(0.25 * knees),
                head: rot(-0.7 * knees),
            }
        }
        _ => {
            // The knees buckle under it, then it pitches forward, mostly face-down.
            let knees = smooth(t / 0.3);
            let over = drop((t - 0.28) / 0.42);
            let hip = HIP + (0.5 - HIP) * knees;
            let dir = (Vec3::NEG_Z * 0.75 + push * 0.4).normalize_or(Vec3::NEG_Z);
            let angle = 1.42 * over + settle(0.7, 0.12);
            let land = flop(0.7, 0.0);
            let kneel = [kneel_leg(hip, true), kneel_leg(hip, false)];
            Death {
                body_at: dir * 0.35 * over,
                body_rot: tilt(dir, angle),
                hip,
                legs: [(kneel[0].0 * knees * (1.0 - 0.7 * over), kneel[0].1 * knees * (1.0 - 0.4 * over)), (kneel[1].0 * knees * (1.0 - 0.5 * over), kneel[1].1 * knees)],
                arms: [limp(0.2 + 0.4 * over, 0.3 * knees + 1.1 * over + 0.5 * land, 1.0), limp(0.25 + 0.3 * over, 0.2 * knees + 0.9 * over - 0.4 * land, -1.0)],
                torso: rot(-0.4 * knees + 0.25 * over),
                head: rot(-0.6 * knees + 0.3 * over),
            }
        }
    }
}

/// Thigh and knee angles for a kneel at hip height `hip`: the front leg (`front`) puts
/// its foot flat on the ground a little ahead; the back leg rests its knee on the ground
/// with the shin lying back along it. Two-bone IK in the leg's own plane.
fn kneel_leg(hip: f32, front: bool) -> (f32, f32) {
    const SHIN: f32 = 0.46;
    // The thigh joint sits just under the hips.
    let drop = (hip - 0.02).max(0.2);
    if front {
        // Foot (sole) on the ground, a little forward of the hip.
        let (x, y) = (0.3f32, drop);
        let d = (x * x + y * y).sqrt().clamp(0.05, THIGH + SHIN - 1e-3);
        let toward = x.atan2(y);
        let at_hip = ((THIGH * THIGH + d * d - SHIN * SHIN) / (2.0 * THIGH * d)).clamp(-1.0, 1.0).acos();
        let at_foot = ((SHIN * SHIN + d * d - THIGH * THIGH) / (2.0 * SHIN * d)).clamp(-1.0, 1.0).acos();
        let thigh = toward + at_hip;
        let shin = toward - at_foot;
        (thigh, shin - thigh)
    } else {
        // Knee on the ground (its pad is ~0.06 thick), shin flat behind.
        let thigh = -((drop - 0.06) / THIGH).clamp(-1.0, 1.0).acos();
        (thigh, -FRAC_PI_2 - thigh)
    }
}

const WALK: f32 = 5.4;

#[cfg(test)]
mod tests {
    use super::*;

    /// Joint positions of a posed leg: knee, ankle, sole.
    fn chain(q: [Quat; 3]) -> [Vec3; 3] {
        let knee = q[0] * Vec3::NEG_Y * THIGH;
        let ankle = knee + q[0] * q[1] * Vec3::NEG_Y * CALF;
        [knee, ankle, ankle + q[0] * q[1] * q[2] * Vec3::NEG_Y * ANKLE]
    }

    #[test]
    fn a_leg_puts_its_foot_where_it_is_told_with_the_knee_in_front() {
        for (x, y, z) in [(0.0, -0.7, 0.0), (0.1, -0.6, -0.35), (-0.15, -0.65, 0.4), (0.3, -0.5, 0.1), (0.0, -0.45, -0.2)] {
            let target = Vec3::new(x, y, z);
            let [knee, ankle, sole] = chain(leg(target, Quat::IDENTITY));
            assert!(ankle.distance(target) < 1e-3, "{target}: {ankle}");
            assert!(sole.distance(target - Vec3::Y * ANKLE) < 1e-3, "the foot is flat");
            assert!(knee.z < target.z * THIGH / (THIGH + CALF) + 1e-3, "{target}: the knee bends forward, {knee}");
        }
    }

    #[test]
    fn an_arm_reaches_the_gun() {
        for hand in [SUPPORT, GRIP, Vec3::new(-0.2, -0.46, -0.12)] {
            for out in [-1.0, 1.0] {
                let shoulder = SHOULDER_JOINT * Vec3::new(out, 1.0, 1.0);
                let [(at, upper), (elbow, fore)] = arm_joints(shoulder, hand, Vec3::NEG_Y);
                assert!((at + upper * Vec3::NEG_Y * UPPER_ARM).distance(elbow) < 1e-3);
                assert!((elbow + fore * Vec3::NEG_Y * FOREARM).distance(hand) < 0.03, "{hand} from {shoulder}");
            }
        }
    }

    /// While a foot carries the body it stays where it was put down.
    #[test]
    fn planted_feet_do_not_slide_and_strides_join_up() {
        for speed in [1.0f32, 2.5, 4.0, 5.4, 7.0] {
            let cycle = 0.85 + 0.31 * speed;
            let duty = (0.62 - 0.055 * speed).clamp(0.3, 0.62);
            let mut last = footfall(0.0, speed, cycle);
            for i in 1..=400 {
                let t = i as f32 / 400.0;
                let now = footfall(t, speed, cycle);
                if t < duty {
                    // Metres the body went on since, less the metres the foot went back.
                    let slid = (now.along - last.along) + cycle / 400.0;
                    assert!(slid.abs() < 1e-4, "at {speed} m/s the planted foot slides {slid}");
                }
                assert!((now.along - last.along).abs() < 0.03 && (now.lift - last.lift).abs() < 0.03 && (now.pitch - last.pitch).abs() < 0.08, "a jump at {t}, {speed} m/s");
                last = now;
            }
        }
    }
}
