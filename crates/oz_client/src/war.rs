//! The battlefield as a player sees it (see `oz_sim::war`): vehicles and field works in the
//! world, the camera and controls of whoever crews one, and the screens to build, buy and
//! deploy from.

pub mod hud;
mod aircraft;
pub(crate) mod board;
mod chute;
pub mod machines;
pub mod menu;
mod ruts;
pub mod models;

use crate::{
    ClientSet,
    art::{Art, Baked},
    bindings::Action,
    fx::{PlaySfx, fragment},
    input::Controls,
    particles::Sparks,
    settings::Settings,
    stations::Placement,
    surfaces::Surfaces,
    ui::Screen,
    use_action::UseTarget,
    view::{ViewState, WorldCamera},
};
use bevy::{light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use oz_core::{
    particles::{Emitter, preset},
    synth::Sfx,
};
use oz_sim::{
    prelude::*,
    war::{
        WarOrder, WorkKind,
        vehicle::{EMPTY, Gun, Kind, VehicleBody, chase, viewpoint},
    },
};
use machines::{Mount, Role};
use std::f32::consts::{PI, TAU};

/// The seat the camera is in, if it is in one.
#[derive(Resource, Default, Clone, Debug)]
pub struct Riding {
    pub seat: Option<(u16, Kind, usize)>,
    /// It is our own seat, not somebody's we are watching.
    pub mine: bool,
    /// Looking at the vehicle from behind.
    pub chase: bool,
    /// Hands on the wheel or a mounted gun: no gun of our own up.
    pub crewing: bool,
    kick: f32,
    zoom: f32,
    /// Where the camera last was, and how far it still has to come from there into a new place.
    eye: Vec3,
    lag: Vec3,
    moved: f32,
    bow: Vec3,
    /// Moving over to another seat: the way our head goes, and where it set off from.
    over: Option<(board::Boarding, Vec3)>,
    was: Option<(u16, Kind, usize)>,
    /// The seat is one in a kill cam.
    past: bool,
}

/// Seconds a body takes to get from one seat of a vehicle to another, and a camera into one.
pub(crate) const CLIMB: f32 = 0.6;
const SETTLE: f32 = 0.85;

/// How a crew member holds themselves: turned with the vehicle or the gun, hands on it. In the
/// world.
pub(crate) struct Crew {
    pub frame: Quat,
    pub hands: Option<[Vec3; 2]>,
}

pub(crate) fn crew(body: &VehicleBody, place: &Transform, machine: Option<&Machine>, seat: usize, look: (f32, f32)) -> Option<Crew> {
    let spec = body.kind.spec().seats.get(seat)?;
    if spec.shut {
        return None;
    }
    let gun = place.transform_point(spec.pivot);
    // (The second gun goes by its own gunner's eyes.)
    let (yaw, pitch) = if body.kind.second_gun() == Some(seat) { (hold(body, seat, look.0), look.1) } else { (body.turret, body.pitch) };
    let aim = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    let turned = Quat::from_rotation_y(yaw);
    Some(match spec.gun {
        // The wheel, shuffled hand over hand.
        Gun::None => {
            let steer = machine.map_or(0.0, |m| m.steer * 4.5);
            let hub = Transform::from_translation(Vec3::from(machines::STEERING)).with_rotation(Quat::from_rotation_x(machines::RAKE));
            let hand = |side: f32| {
                let a = side * 1.25 - steer.clamp(-1.0, 1.0);
                place.transform_point(hub.transform_point(Vec3::new(a.sin() * 0.19, 0.03, -a.cos() * 0.19)))
            };
            Crew { frame: place.rotation, hands: Some([hand(-1.0), hand(1.0)]) }
        }
        Gun::Own => Crew { frame: place.rotation * aircraft::facing(body.kind, seat), hands: None },
        // The lever and the stick, which leans the way it goes.
        g if g.fixed() => {
            let lean = Vec3::new(-body.nose.y, 0.0, body.nose.x) * 0.16;
            Crew { frame: place.rotation, hands: Some([aircraft::LEVER, aircraft::STICK + lean].map(|h| place.transform_point(spec.at + h))) }
        }
        // One hand to each spade grip.
        Gun::MachineGun => Crew { frame: turned, hands: Some([-0.09, 0.09].map(|x| gun + aim * Vec3::new(x, 0.05, 0.44))) },
        // The laying wheels of a field gun: one hand turning, one on the cradle.
        _ => {
            let a = body.turret * 14.0 + body.pitch * 40.0;
            Crew { frame: turned, hands: Some([gun + turned * Vec3::new(-0.4, a.sin() * 0.12 - 0.12, 0.37 + a.cos() * 0.12), gun + turned * Vec3::new(-0.17, 0.12, 0.42)]) }
        }
    })
}

/// Which way a second gun points when its gunner looks along `yaw`: as far round as it goes.
fn hold(body: &VehicleBody, seat: usize, yaw: f32) -> f32 {
    let Some((middle, reach)) = body.kind.arc(seat) else { return yaw };
    let off = (yaw - body.yaw - middle + PI).rem_euclid(TAU) - PI;
    body.yaw + middle + off.clamp(-reach, reach)
}

impl Riding {
    /// The camera has only just left where it was; or is still on its way to our own eyes.
    pub fn leaving(&self) -> bool {
        self.moved < 0.22
    }

    pub fn arriving(&self) -> bool {
        self.seat.is_none() && self.lag != Vec3::ZERO && self.moved < SETTLE * 0.7
    }

    pub fn gun(&self) -> Option<Gun> {
        self.seat.map(|(_, kind, seat)| kind.spec().seats[seat].gun)
    }
}

pub struct WarPlugin;

impl Plugin for WarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Riding>()
            .init_resource::<Garage>()
            .init_resource::<ruts::Ruts>()
            .add_systems(OnEnter(MatchPhase::Active), (ruts::setup, |mut riding: ResMut<Riding>| *riding = Riding::default()))
            .add_systems(
                Update,
                (use_vehicles, raise_works)
                    .chain()
                    .in_set(ClientSet::Input)
                    .after(crate::stations::StationInput)
                    .after(crate::input::ReadDevices)
                    .before(crate::menu::MenuActions)
                    .run_if(in_state(MatchPhase::Active))
                    .run_if(oz_sim::war::motorised),
            )
            .add_systems(Update, reloading.in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)).run_if(oz_sim::war::motorised))
            .add_systems(Update, (dress_vehicles, move_parts, dress_works, ghost_look, chute::fly, ruts::press).chain().in_set(ClientSet::Present).after(crate::killcam::Rewind).run_if(in_state(MatchPhase::Active)).run_if(oz_sim::war::motorised))
            .add_plugins((hud::WarHudPlugin, menu::WarMenuPlugin));
    }
}

/// Whose eyes the camera has, and the seat they are in. First of the camera's systems.
pub(crate) fn note_seat(state: Res<MatchState>, players: Query<(&Player, &Health, Has<LocalPlayer>)>, subject: Res<crate::view::ViewSubject>, killcam: Res<crate::killcam::KillCam>, mut riding: ResMut<Riding>) {
    let pick = subject.0.and_then(|e| players.get(e).ok()).or_else(|| players.iter().find(|(.., local)| *local));
    let seat = pick.filter(|(_, h, _)| h.alive() && !killcam.playing()).and_then(|(p, _, local)| state.war.seat(p.id).map(|(v, seat)| (v.id, v.kind, seat, local)));
    // (A kill cam: the seat they were in then. It cuts there, it does not glide.)
    let past = killcam.pov.filter(|_| killcam.playing());
    let seat = seat.or(past.and_then(|p| p.ride).map(|(id, kind, seat)| (id, kind, seat, false)));
    let cut = past.is_some() != riding.past;
    riding.past = past.is_some();
    let was = riding.seat;
    riding.seat = seat.map(|(id, kind, seat, _)| (id, kind, seat));
    riding.mine = seat.is_some_and(|s| s.3);
    riding.chase = riding.seat.is_some_and(|(_, kind, seat)| chase(kind, seat));
    riding.crewing = riding.gun().is_some_and(|gun| gun != Gun::Own);
    if riding.seat != was {
        (riding.kick, riding.zoom) = (0.0, 0.0);
    }
    if cut {
        (riding.was, riding.over, riding.moved, riding.lag, riding.bow) = (riding.seat, None, SETTLE, Vec3::ZERO, Vec3::ZERO);
    }
}

/// The camera of a crew: over the vehicle from behind, or at the gun. Runs after the usual
/// first-person camera and puts it where the host will aim from.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ride_camera(
    time: Res<Time>,
    (map, statics, settings): (Res<Map>, Res<Statics>, Res<Settings>),
    mut riding: ResMut<Riding>,
    mut view: ResMut<ViewState>,
    players: Query<(&PlayerInput, &Player, Has<LocalPlayer>)>,
    subject: Res<crate::view::ViewSubject>,
    bodies: Query<(&VehicleBody, &Transform), Without<WorldCamera>>,
    mut cameras: Query<(&mut Transform, &mut Projection), (With<WorldCamera>, Without<VehicleBody>)>,
    killcam: Res<crate::killcam::KillCam>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok((mut camera, mut projection)) = cameras.single_mut() else { return };
    // Into a seat or out of one the camera climbs along, instead of jumping there.
    let ease = |riding: &mut Riding, camera: &mut Transform| {
        let to = camera.translation;
        if riding.was != riding.seat {
            let gap = riding.eye - to;
            (riding.lag, riding.moved) = if gap.length() < 16.0 { (gap, 0.0) } else { (Vec3::ZERO, SETTLE) };
            // Round the outside of it and over, not through it.
            riding.bow = riding.seat.or(riding.was).and_then(|(id, ..)| bodies.iter().find(|(b, _)| b.id == id)).filter(|_| riding.lag != Vec3::ZERO && riding.seat.is_some() != riding.was.is_some()).map_or(Vec3::ZERO, |(b, at)| {
                let between = to + gap * 0.5 - at.translation;
                let aside = at.rotation * Vec3::X;
                let side = if between.dot(aside) < 0.0 { -1.0 } else { 1.0 };
                aside * side * (b.kind.spec().half.x * 0.6 + 0.4) + Vec3::Y * 0.6
            });
            // From one seat we look out of to another: where our head goes, round what is between.
            riding.over = match (riding.was, riding.seat) {
                (Some((id, kind, a)), Some((to, _, b))) if id == to && !chase(kind, a) && !chase(kind, b) => {
                    bodies.iter().find(|(b, _)| b.id == id).and_then(|(body, at)| Some((board::Boarding::shift(id, kind, a, b, body.turret - body.yaw)?, at.compute_affine().inverse().transform_point3(riding.eye))))
                }
                _ => None,
            };
            if riding.over.is_none() && riding.lag != Vec3::ZERO && riding.seat.is_some() && riding.was.is_some() {
                riding.bow = Vec3::Y * 0.9;
            }
            riding.was = riding.seat;
        }
        if let Some((way, from)) = &mut riding.over {
            way.t += dt;
            if let Some((_, at)) = bodies.iter().find(|(b, _)| b.id == way.vehicle)
                && let Some(eyes) = way.eyes(false)
                && way.t < way.secs(false)
            {
                let (start, end) = (board::ease(way.t / 0.2), board::ease((way.secs(false) - way.t) / 0.3));
                camera.translation = to.lerp(at.transform_point(from.lerp(eyes, start)), end);
                (riding.eye, riding.moved) = (camera.translation, SETTLE);
                return;
            }
            riding.over = None;
        }
        riding.moved += dt;
        let k = (riding.moved / SETTLE).min(1.0);
        let k = k * k * k * (k * (6.0 * k - 15.0) + 10.0);
        camera.translation = to + riding.lag * (1.0 - k) + riding.bow * (4.0 * k * (1.0 - k));
        riding.eye = camera.translation;
    };
    let Some((id, _, seat)) = riding.seat else {
        ease(&mut riding, &mut camera);
        return;
    };
    let Some((body, place)) = bodies.iter().find(|(b, _)| b.id == id) else { return };
    let pick = subject.0.and_then(|e| players.get(e).ok()).or_else(|| players.iter().find(|(.., local)| *local));
    let then = killcam.pov.filter(|_| killcam.playing()).map(|p| p.look());
    let Some(input) = then.as_ref().or(pick.map(|p| p.0)) else { return };
    let t = time.elapsed_secs();
    camera.translation = viewpoint(&map, &statics, body, place, seat, input.yaw, input.pitch);
    ease(&mut riding, &mut camera);
    riding.kick *= (-dt * 7.0).exp();
    // The engine, the ground going by, and the gun.
    let rough = (body.speed.abs() / body.kind.spec().speed.max(1.0)).min(1.0) * if riding.chase { 0.0016 } else { 0.004 };
    let shake = (rough + riding.kick * 0.012 + view.shake * 0.01) * settings.camera_shake;
    camera.rotation = Quat::from_euler(EulerRot::YXZ, input.yaw + (t * 43.0).sin() * shake, input.pitch + (t * 57.0).cos() * shake + riding.kick * 0.02 * settings.camera_shake, (t * 31.0).sin() * shake * 0.7);
    if riding.crewing {
        let aim = f32::from(u8::from(input.held(buttons::AIM) && riding.gun() != Some(Gun::None)));
        riding.zoom += (aim - riding.zoom) * (1.0 - (-dt * 11.0).exp());
        // The sights belong to the gun we are not holding.
        (view.ads, view.scoped) = (0.0, 0.0);
        if let Projection::Perspective(lens) = &mut *projection {
            // (The faster, the wider; in the air more than on wheels.)
            let fast = if body.kind.spec().air.is_some() { (body.speed.abs() / 60.0).min(1.0) * 14.0 } else { (body.speed.abs() / 18.0).min(1.0) * 6.0 };
            let narrow = crate::view::lens(settings.fov, lens.aspect_ratio) / settings.fov.to_radians();
            lens.fov = ((settings.fov + fast) * (1.0 - 0.52 * riding.zoom)).to_radians() * narrow;
        }
    }
}

/// At the wheel the view comes round with the vehicle, and settles behind it again once the
/// player stops looking about; climbing in, it comes round to face where the seat faces.
pub(crate) fn follow_wheel(time: Res<Time>, riding: Res<Riding>, bodies: Query<&VehicleBody>, mut me: Query<&mut PlayerInput, With<LocalPlayer>>, mut held: Local<Option<(u16, usize, f32)>>, (mut left, mut settling, mut idle): (Local<Vec2>, Local<f32>, Local<f32>)) {
    let Ok(mut input) = me.single_mut() else { return };
    let body = riding.seat.filter(|_| riding.mine && riding.chase).and_then(|(id, _, seat)| bodies.iter().find(|b| b.id == id).map(|b| (b, seat)));
    let Some((body, seat)) = body else {
        *held = None;
        return;
    };
    let dt = time.delta_secs().min(0.05);
    let short = |a: f32| (a + PI).rem_euclid(TAU) - PI;
    let gunner = !matches!(body.kind.spec().seats[seat].gun, Gun::None);
    let same = held.filter(|(id, s, _)| (*id, *s) == (body.id, seat));
    if same.is_none() {
        (*settling, *idle) = (0.6, 0.0);
    } else if short(input.yaw - left.x).abs() > 0.0015 || (input.pitch - left.y).abs() > 0.0015 {
        (*settling, *idle) = (0.0, 0.0);
    }
    *settling -= dt;
    *idle += dt;
    let mut yaw = input.yaw;
    if !gunner && let Some((.., was)) = same {
        yaw += short(body.yaw - was);
    }
    let rate = if *settling > 0.0 { 8.0 } else if !gunner && !body.aloft && *idle > 1.6 && body.speed > 3.0 { 1.8 } else { 0.0 };
    let k = 1.0 - (-dt * rate).exp();
    yaw += short(if gunner { body.turret } else { body.yaw } - yaw) * k;
    input.yaw = yaw.rem_euclid(TAU);
    input.pitch += (-0.14 - input.pitch) * k;
    *left = Vec2::new(input.yaw, input.pitch);
    *held = Some((body.id, seat, body.yaw));
}

/// The next shell going in, heard by whoever fired the last one.
fn reloading(state: Res<MatchState>, riding: Res<Riding>, mut was: Local<f32>, mut sounds: MessageWriter<PlaySfx>) {
    let loaded = riding.seat.filter(|(_, kind, seat)| matches!(kind.spec().seats[*seat].gun, Gun::Cannon(..))).and_then(|(id, ..)| state.war.vehicle(id)).map_or(1.0, |v| v.loaded);
    if *was < 0.84 && loaded >= 0.84 {
        sounds.write(PlaySfx::new(Sfx::Breech, None).quiet(0.7));
    }
    *was = loaded;
}

/// Getting in, getting out, and moving over.
fn use_vehicles(controls: Res<Controls>, screen: Res<Screen>, me: Query<(&Player, &Health), With<LocalPlayer>>, state: Res<MatchState>, mut orders: MessageWriter<CommandEvent>, mut crouch: Local<bool>) {
    let pressed = controls.crouch_held && !*crouch;
    *crouch = controls.crouch_held;
    let Ok((me, health)) = me.single() else { return };
    if *screen != Screen::None || !health.alive() {
        return;
    }
    let mut order = |war: WarOrder| {
        orders.write(CommandEvent { player: me.id, command: PlayerCommand::War(war) });
    };
    match controls.use_target {
        UseTarget::Vehicle(id) if controls.interact => order(WarOrder::Enter(id)),
        UseTarget::GetOut if controls.interact => order(WarOrder::Leave),
        _ => {}
    }
    if pressed && state.war.seat(me.id).is_some_and(|(v, seat)| v.free_seat(seat + 1).is_some()) {
        order(WarOrder::Shift);
    }
}

/// The vehicle a player on foot would get into.
pub(crate) fn beside(state: &MatchState, me: &Player, feet: Vec3) -> Option<u16> {
    state
        .war
        .vehicles
        .iter()
        .filter(|v| v.hp > 0.0 && (v.team == me.team || !v.crewed()) && v.free_seat(0).is_some() && v.reachable(feet))
        .min_by(|a, b| a.pos.distance_squared(feet).total_cmp(&b.pos.distance_squared(feet)))
        .map(|v| v.id)
}

// ---------------------------------------------------------------------------------------------
// Vehicles in the world.

/// One baked piece of a vehicle.
#[derive(Clone)]
struct Made {
    role: Role,
    on: Mount,
    at: Vec3,
    rot: Quat,
    baked: Baked,
    /// The lit part, and plainer versions of it.
    lod: Option<crate::lod::Lod>,
}

/// Every vehicle's pieces, baked once per side (and once burnt out).
#[derive(Resource, Default)]
pub struct Garage {
    machines: HashMap<(Kind, u8, bool), std::sync::Arc<Vec<Made>>>,
    works: HashMap<(WorkKind, u8), Baked>,
}

impl Garage {
    fn vehicle(&mut self, art: &Art, meshes: &mut Assets<Mesh>, kind: Kind, team: u8, burnt: bool) -> std::sync::Arc<Vec<Made>> {
        self.machines
            .entry((kind, team, burnt))
            .or_insert_with(|| {
                let made = machines::pieces(kind, team).into_iter().filter(|p| !burnt || !matches!(p.role, Role::HeadLamp | Role::BrakeLamp | Role::Aerial)).map(|p| {
                    let model = if burnt { machines::charred(p.model) } else { p.model };
                    let baked = art.bake(&model, meshes);
                    let mut levels: Vec<(f32, Handle<Mesh>)> = baked.lit.iter().map(|m| (0.0, m.clone())).collect();
                    if !levels.is_empty() {
                        levels.extend([0.09, 0.26].into_iter().filter_map(|least| Some((least, art.bake_plain(&model, least, meshes)?))));
                    }
                    if p.on == Mount::Hull && p.at.y < 0.2 && matches!(p.role, Role::Fixed | Role::Run(_)) {
                        for (_, mesh) in &levels {
                            crate::art::muddy(&Baked { lit: Some(mesh.clone()), ..default() }, meshes);
                        }
                    }
                    let lod = (levels.len() > 1).then_some(crate::lod::Lod { levels, now: 0 });
                    Made { role: p.role, on: p.on, at: p.at, rot: p.rot, baked, lod }
                });
                std::sync::Arc::new(made.collect())
            })
            .clone()
    }

    fn work(&mut self, art: &Art, meshes: &mut Assets<Mesh>, kind: WorkKind, team: u8) -> Baked {
        self.works.entry((kind, team)).or_insert_with(|| art.bake(&models::work(kind, team), meshes)).clone()
    }
}

/// A piece in the world, and the last place it was put.
struct Moving {
    entity: Entity,
    role: Role,
    on: Mount,
    at: Vec3,
    rot: Quat,
    /// How far a hatch is open, or a wheel has sunk on its spring.
    way: f32,
}

/// The moving parts of a vehicle, and how they are moving.
#[derive(Component)]
pub struct Machine {
    look: (u8, bool),
    root: Entity,
    moving: Vec<Moving>,
    /// How far each side has rolled.
    rolled: [f32; 2],
    steer: f32,
    recoil: f32,
    shots: u8,
    roof_recoil: f32,
    roof_shots: u8,
    loaded: f32,
    yaw: f32,
    speed: f32,
    /// Flying: how far round the rotors are, how much of a jet hangs on its nozzles, how far its
    /// legs are up; and dust blown about.
    spin: [f32; 2],
    hang: f32,
    fold: f32,
    wash: f32,
    /// Leaning back under power, forward on the brakes; and out of a bend.
    squat: crate::dizzy::Jolt,
    lean: crate::dizzy::Jolt,
    whip: [crate::dizzy::Jolt; 2],
    /// Who sat where, how long each seat's hatch has to stay open, and which side they climb.
    seats: [u8; oz_sim::war::vehicle::SEATS],
    hatch: [f32; oz_sim::war::vehicle::SEATS],
    side: [f32; oz_sim::war::vehicle::SEATS],
    braking: f32,
    dust: f32,
    smoke: f32,
    puff: f32,
    /// What it had left last time, and how long ago its turret blew off.
    hp: f32,
    popped: f32,
}

/// Seconds a turret is in the air when the shells under it go up.
const POP: f32 = 2.5;

/// Puts a vehicle together under `entity`.
#[allow(clippy::too_many_arguments)]
pub fn assemble(commands: &mut Commands, art: &Art, surfaces: &Surfaces, meshes: &mut Assets<Mesh>, garage: &mut Garage, entity: Entity, kind: Kind, team: u8, burnt: bool) -> Machine {
    let pieces = garage.vehicle(art, meshes, kind, team, burnt);
    commands.entity(entity).insert(Visibility::Inherited);
    let root = commands.spawn((Transform::IDENTITY, Visibility::Inherited, ChildOf(entity))).id();
    let mut moving: Vec<Moving> = Vec::with_capacity(pieces.len());
    // The mounts first: the turret on the hull, the gun beside it, the roof gun on the turret.
    let order = |r: &Role| match r {
        Role::Turret => 0,
        Role::Gun => 1,
        Role::Roof => 2,
        _ => 3,
    };
    let mut sorted: Vec<&Made> = pieces.iter().collect();
    sorted.sort_by_key(|p| order(&p.role));
    for p in sorted {
        let parent = |role: Role| moving.iter().find(|m: &&Moving| m.role == role).map_or(root, |m| m.entity);
        let mount = match p.on {
            Mount::Hull => root,
            Mount::Turret => parent(Role::Turret),
            Mount::Gun => parent(Role::Gun),
            Mount::Roof => parent(Role::Roof),
        };
        let shown = if matches!(p.role, Role::HeadLamp | Role::BrakeLamp | Role::Beacon | Role::Flame) { Visibility::Hidden } else { Visibility::Inherited };
        let e = commands.spawn((Transform::from_translation(p.at).with_rotation(p.rot), Visibility::Inherited, ChildOf(mount))).id();
        // (The surfaces' material, for the camouflage, scratches and mud.)
        if let Some(mesh) = &p.baked.lit {
            let mut lit = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(surfaces.material.clone()), ChildOf(e)));
            if let Some(lod) = &p.lod {
                lit.insert(lod.clone());
            }
        }
        if let Some(mesh) = &p.baked.unlit {
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(art.unlit.clone()), NotShadowCaster, ChildOf(e)));
        }
        commands.entity(e).insert(shown);
        moving.push(Moving { entity: e, role: p.role, on: p.on, at: p.at, rot: p.rot, way: 0.0 });
    }
    Machine { look: (team, burnt), root, moving, rolled: [0.0; 2], steer: 0.0, recoil: 0.0, shots: 0, roof_recoil: 0.0, roof_shots: 0, loaded: 1.0, yaw: 0.0, speed: 0.0, spin: [0.0; 2], hang: 1.0, fold: 0.0, wash: 0.0, squat: default(), lean: default(), whip: default(), seats: [EMPTY; oz_sim::war::vehicle::SEATS], hatch: [0.0; oz_sim::war::vehicle::SEATS], side: [-1.0; oz_sim::war::vehicle::SEATS], braking: 0.0, dust: 0.0, smoke: 0.0, puff: 0.0, hp: f32::MIN, popped: f32::MAX }
}

fn dress_vehicles(mut commands: Commands, art: Res<Art>, surfaces: Res<Surfaces>, mut meshes: ResMut<Assets<Mesh>>, mut garage: ResMut<Garage>, state: Res<MatchState>, bodies: Query<(Entity, &VehicleBody, Option<&Machine>)>) {
    for (entity, body, has) in &bodies {
        let machine = has;
        // (Where everyone is on their own nobody has colours: as one that is anybody's.)
        let look = (body.team.min(oz_sim::objective::NEUTRAL), body.hp <= 0.0);
        if machine.is_some_and(|m| m.look == look) {
            continue;
        }
        if let Some(old) = machine {
            commands.entity(old.root).despawn();
        }
        let mut machine = assemble(&mut commands, &art, &surfaces, &mut meshes, &mut garage, entity, body.kind, look.0, look.1);
        (machine.yaw, machine.speed) = (body.yaw, body.speed);
        // It has just been knocked out (not one that was a wreck when we came).
        if look.1 && has.is_some_and(|m| !m.look.1) && body.kind.spec().air.is_none() {
            machine.popped = 0.0;
        }
        if let Some(v) = state.war.vehicle(body.id) {
            (machine.shots, machine.roof_shots, machine.seats) = (v.shots, v.roof_shots, v.seats);
        }
        commands.entity(entity).insert(machine);
    }
}

/// Rolling smoke, blacker the worse it is.
fn smoke(black: f32) -> Emitter {
    let c = 0.34 - 0.28 * black;
    Emitter { count: (1, 1), color: ([c, c, c * 1.04, 0.55], [c * 0.8, c * 0.8, c * 0.8, 0.0]), life: (1.4, 2.6), size: (0.5, 2.0), speed: (1.0, 2.2), cone: 0.4, gravity: 0.8, ..preset::SMOKE }
}

/// A burst from a heavy machine gun or an autocannon: fire at the muzzle, smoke now and then,
/// and the case thrown out of the side (`back` from the muzzle).
fn gunfire(sparks: &mut oz_core::particles::Particles, muzzle: Vec3, aim: Quat, back: f32, size: f32, shot: u8) {
    let along = aim * Vec3::NEG_Z;
    sparks.burst(&Emitter { cone: 0.22, spread: 0.03, speed: (2.0, 9.0), life: (0.04, 0.1), size: (0.2 * size, 0.06), count: (5, 7), ..preset::FIREBALL }, muzzle, along, 1.0, None);
    if shot % 3 == 0 {
        sparks.burst(&Emitter { speed: (0.6, 2.0), size: (0.1 * size, 0.5 * size), life: (0.4, 0.9), ..smoke(0.0) }, muzzle, along, 0.6, None);
    }
    let port = muzzle - along * back + aim * Vec3::new(0.1, 0.0, 0.0);
    let brass = ([0.75, 0.42, 0.13, 1.0], [0.6, 0.34, 0.1, 1.0]);
    sparks.burst(&Emitter { count: (1, 1), cone: 0.3, speed: (1.8, 3.2), life: (0.7, 1.1), size: (0.035 * size, 0.035 * size), color: brass, gravity: -11.0, drag: 0.2, spread: 0.0, bounce: true, ..preset::SCRAP }, port, aim * Vec3::new(1.0, 0.7, 0.1), 1.0, Some(port.y - 1.2));
}

/// Wheels roll, tracks run, turrets turn, barrels jump back, and everything smokes and throws
/// up dust as it should.
#[allow(clippy::too_many_arguments)]
fn move_parts(
    time: Res<Time>,
    state: Res<MatchState>,
    (mut riding, map, statics, mut view, settings): (ResMut<Riding>, Res<Map>, Res<Statics>, ResMut<ViewState>, Res<Settings>),
    players: Query<(&Player, &PlayerInput)>,
    mut machines: Query<(&VehicleBody, &Transform, &mut Machine)>,
    (mut parts, mut lamps): (Query<&mut Transform, (Without<VehicleBody>, Without<WorldCamera>)>, Query<&mut Visibility>),
    camera: Query<&Transform, (With<WorldCamera>, Without<VehicleBody>)>,
    climbers: Query<&crate::avatar::Rig>,
    mut sparks: ResMut<Sparks>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    let t = time.elapsed_secs();
    let eye = camera.single().map_or(Vec3::ZERO, |c| c.translation);
    let mut rumble = 0.0f32;
    for (body, place, mut m) in &mut machines {
        let far = eye.distance(place.translation);
        if far > if body.kind.flies() { 900.0 } else { 420.0 } {
            continue;
        }
        let spec = body.kind.spec();
        let turned = (body.yaw - m.yaw + PI).rem_euclid(TAU) - PI;
        m.yaw = body.yaw;
        let rate = turned / dt;
        let mut put = |e: Entity, to: Transform| {
            if let Ok(mut slot) = parts.get_mut(e) {
                *slot = to;
            }
        };
        let near = far < 90.0;
        let vehicle = state.war.vehicle(body.id);
        let driven = vehicle.is_some_and(|v| v.seats[0] != EMPTY) && body.hp > 0.0 && body.kind.mobile();
        // The body squats under power, nods on the brakes and leans out of bends; an engine
        // never quite sits still.
        let flies = spec.air;
        let push = if flies.is_some() { 0.0 } else { ((body.speed - m.speed) / dt).clamp(-14.0, 14.0) };
        let rate = if flies.is_some() { 0.0 } else { rate };
        m.speed = body.speed;
        let soft = if spec.tracks { 0.35 } else { 0.55 };
        m.squat.velocity += push * dt * soft;
        m.lean.velocity += (rate * body.speed).clamp(-16.0, 16.0) * dt * soft * 0.8;
        // It sinks a little under whoever hangs on its side, and rocks as they drop into it.
        let give = match body.kind {
            Kind::Jeep => 4.6,
            Kind::Scout => 2.6,
            Kind::Carrier | Kind::Transport | Kind::Gunship | Kind::Jet => 0.9,
            Kind::Tank => 0.35,
            _ => 0.0,
        };
        for board in climbers.iter().filter_map(|rig| rig.board.as_ref()).filter(|b| b.vehicle == body.id && !body.aloft) {
            if board.aboard(spec.seats[board.seat].shut) {
                m.lean.velocity -= board.side() * give * dt;
            }
        }
        // A hit rocks it on its springs, throws sparks off the plate and shakes whoever is inside.
        let lost = if m.hp > body.hp && body.hp > 0.0 { ((m.hp - body.hp) / (spec.hp * 0.14)).clamp(0.12, 1.0) } else { 0.0 };
        m.hp = body.hp;
        if lost > 0.0 {
            let way = Vec2::from_angle(t * 911.0);
            m.squat.velocity += way.x * lost * if spec.tracks { 0.5 } else { 0.8 };
            m.lean.velocity += way.y * lost * if spec.tracks { 0.5 } else { 0.8 };
            if riding.seat.is_some_and(|(id, ..)| id == body.id) {
                riding.kick = (riding.kick + 0.3 + 1.5 * lost).min(3.0);
            }
            if far < 160.0 {
                let toward = (place.rotation.inverse() * (eye - place.translation)).normalize_or(Vec3::Y);
                let at = place.transform_point(Vec3::new(toward.x * spec.half.x, spec.half.y * (0.9 + 0.5 * way.x), (toward.z * 0.7 + way.y * 0.4) * spec.half.z));
                sparks.0.burst(&preset::SPARKS, at, place.rotation * toward, 0.7 + lost, Some(place.translation.y));
            }
        }
        // The ground shakes as something heavy goes by.
        let heavy = match body.kind {
            Kind::Tank => 0.42,
            Kind::Carrier => 0.2,
            Kind::Transport if body.power > 0.6 => 0.16,
            _ => 0.0,
        };
        if heavy > 0.0 && driven && far < 24.0 && riding.seat.is_none() {
            let going = if flies.is_some() { 1.0 } else { (body.speed.abs() / 4.0).min(1.0) };
            rumble = rumble.max(heavy * going * (1.0 - far / 24.0).powi(2) * 1.6);
        }
        let squat = m.squat.update(90.0, 7.0, dt).clamp(-0.09, 0.09);
        let lean = m.lean.update(80.0, 8.0, dt).clamp(-0.08, 0.08);
        let run = (body.speed.abs() / spec.speed.max(1.0)).min(1.0);
        let buzz = if flies.is_some() { 0.0025 * body.power } else if driven { 0.0016 + 0.005 * run } else { 0.0 };
        let sway = Quat::from_euler(EulerRot::YXZ, 0.0, squat + (t * 37.0 + body.id as f32).sin() * buzz, lean + (t * 29.0).sin() * buzz);
        let bob = Vec3::Y * (t * 41.0).sin().abs() * buzz * 1.5;
        put(m.root, Transform::from_rotation(sway).with_translation(bob));

        // Who has got in or out: their hatch opens, and stays open a moment.
        if let Some(v) = vehicle {
            let before = m.seats;
            for seat in 0..m.seats.len() {
                if v.seats[seat] != m.seats[seat] {
                    // (Not for somebody who only moves over inside.)
                    let who = if v.seats[seat] == EMPTY { m.seats[seat] } else { v.seats[seat] };
                    if !(before.contains(&who) && v.seats.contains(&who)) {
                        m.hatch[seat] = 0.3;
                    }
                    m.seats[seat] = v.seats[seat];
                }
                m.hatch[seat] = (m.hatch[seat] - dt).max(0.0);
            }
            for board in climbers.iter().filter_map(|rig| rig.board.as_ref()).filter(|b| b.vehicle == body.id) {
                m.side[board.seat] = board.side();
                if board.open(spec.seats[board.seat].shut) {
                    m.hatch[board.seat] = m.hatch[board.seat].max(0.05);
                }
                if let Some(seat) = board.leaves_open() {
                    m.side[seat] = board.side();
                    m.hatch[seat] = m.hatch[seat].max(0.05);
                }
            }
        }
        // The big gun points truly, however the hull sits; the turret turns under it.
        let hull = place.rotation * sway;
        let spec_seat = &spec.seats[spec.turret];
        let pointing = hull.inverse() * Quat::from_euler(EulerRot::YXZ, body.turret, body.pitch, 0.0);
        let ring = Quat::from_rotation_y(body.turret - body.yaw);
        let shots = vehicle.map_or(m.shots, |v| v.shots);
        let big = matches!(spec_seat.gun, Gun::Cannon(..));
        if shots != m.shots {
            m.shots = shots;
            m.recoil = 1.0;
            if riding.seat.is_some_and(|(id, _, seat)| id == body.id && (big || seat == spec.turret)) {
                riding.kick = (riding.kick + if big { 2.4 } else { 0.25 }).min(3.0);
            }
            if big {
                // A cannon: fire and smoke out of the muzzle brake, and dust off the ground.
                let muzzle = body.muzzle(place, spec.turret, body.turret, body.pitch);
                let along = Quat::from_euler(EulerRot::YXZ, body.turret, body.pitch, 0.0) * Vec3::NEG_Z;
                sparks.0.burst(&Emitter { cone: 0.35, speed: (4.0, 13.0), life: (0.08, 0.22), size: (0.5, 0.15), count: (14, 18), ..preset::FIREBALL }, muzzle, along, 1.0, None);
                for side in [-1.0, 1.0] {
                    sparks.0.burst(&Emitter { cone: 0.3, speed: (3.0, 8.0), life: (0.06, 0.16), size: (0.35, 0.1), count: (6, 8), ..preset::FIREBALL }, muzzle, along.cross(Vec3::Y) * side, 1.0, None);
                }
                sparks.0.burst(&Emitter { cone: 0.7, speed: (1.5, 7.0), count: (9, 12), ..smoke(0.1) }, muzzle, along, 1.1, None);
                sparks.0.burst(&Emitter { count: (14, 18), spread: 1.8, speed: (1.0, 4.0), ..preset::DUST }, Vec3::new(muzzle.x, place.translation.y + 0.2, muzzle.z), Vec3::Y, 1.6, None);
                let turned = body.turret - body.yaw;
                m.squat.velocity += 0.6 * turned.cos();
                m.lean.velocity -= 0.6 * turned.sin();
            } else if spec.seats[0].gun.fixed() && (spec.turret == 0 || vehicle.is_some_and(|v| v.loaded != m.loaded)) {
                fixed_fire(&mut sparks.0, body, place, m.shots);
            } else {
                let aim = Quat::from_euler(EulerRot::YXZ, body.turret, body.pitch, 0.0);
                gunfire(&mut sparks.0, body.muzzle(place, spec.turret, body.turret, body.pitch), aim, spec_seat.muzzle.z.abs(), if spec_seat.gun == Gun::Autocannon { 1.7 } else { 1.0 }, m.shots);
            }
        }
        if let Some(v) = vehicle.filter(|v| v.roof_shots != m.roof_shots) {
            m.roof_shots = v.roof_shots;
            m.roof_recoil = 1.0;
            if riding.seat.is_some_and(|(id, _, seat)| id == body.id && Some(seat) == body.kind.second_gun()) {
                riding.kick = (riding.kick + 0.25).min(3.0);
            }
            if let Some((s, (_, i))) = body.kind.second_gun().and_then(|s| Some((s, players.iter().find(|(p, _)| p.id == v.seats[s])?))) {
                let aim = Quat::from_euler(EulerRot::YXZ, i.yaw, i.pitch, 0.0);
                gunfire(&mut sparks.0, body.muzzle(place, s, i.yaw, i.pitch), aim, 1.2, 1.0, v.roof_shots);
            }
        }
        m.loaded = vehicle.map_or(1.0, |v| v.loaded);
        m.roof_recoil *= (-dt * 22.0).exp();
        m.recoil *= (-dt * if big { 4.5 } else { 22.0 }).exp();

        // Wheels and tracks: each side covers its own ground.
        let sides = [body.speed + rate * spec.half.x, body.speed - rate * spec.half.x];
        for (rolled, speed) in m.rolled.iter_mut().zip(sides) {
            *rolled += speed * dt;
        }
        let bend = if body.speed.abs() > 0.4 { (rate * spec.half.z * 1.3 / body.speed).atan().clamp(-0.55, 0.55) } else { m.steer * 0.98 };
        m.steer += (bend - m.steer) * (1.0 - (-dt * 10.0).exp());
        let slowing = driven && push * body.speed.signum() < -2.5 && body.speed.abs() > 0.3;
        m.braking = if slowing { 0.25 } else { (m.braking - dt).max(0.0) };
        let whip = [push * 0.05 - squat * 4.0, -rate * body.speed * 0.03 + (t * 23.0).sin() * run * 0.4];
        let whip: [f32; 2] = std::array::from_fn(|i| {
            m.whip[i].velocity += whip[i] * dt * 9.0;
            m.whip[i].update(120.0, 2.2, dt).clamp(-0.5, 0.5)
        });
        if let Some(air) = flies {
            fly_parts(&mut m, body, place, &air, (&map, &statics), &mut sparks.0, t, dt, far);
        }
        let turned_by = Vec2::new(body.nose.x, body.nose.y);
        // The turret, off its ring: up, over, and down askew on the hull.
        if m.popped < POP {
            m.popped += dt;
            if m.popped >= POP {
                sparks.0.burst(&Emitter { count: (12, 16), spread: 1.6, speed: (1.0, 4.0), ..preset::DUST }, place.translation + Vec3::Y * 0.4, Vec3::Y, 1.5, None);
                sparks.0.burst(&preset::SPARKS, place.translation + Vec3::Y * 1.4, Vec3::Y, 1.4, Some(place.translation.y));
                (m.squat.velocity, m.lean.velocity) = (0.6, -0.5);
            }
        }
        let popped = Some(m.popped / POP).filter(|_| body.hp <= 0.0 && flies.is_none() && m.popped < f32::MAX).map(|k| k.min(1.0));
        let Machine { moving, rolled, steer, recoil, roof_recoil, hatch, side, braking, spin, hang, fold, .. } = &mut *m;
        for part in moving.iter_mut() {
            let rest = Transform::from_translation(part.at).with_rotation(part.rot);
            let to = match part.role {
                Role::Fixed => continue,
                Role::Turret => match popped {
                    Some(k) => {
                        let up = 4.0 * k * (1.0 - k) * if body.kind == Kind::Tank { 8.0 } else { 5.0 };
                        // (Out to one side, clear of the smoke that goes straight up.)
                        let to = Vec3::new(0.42, 0.1, 0.55) * k + Vec3::new((PI * k).sin() * 3.6, up, 0.0);
                        if k < 1.0 && far < 160.0 {
                            let at = place.transform_point(part.at + to);
                            sparks.0.burst(&smoke(1.0), at, Vec3::Y, 0.9, None);
                            sparks.0.burst(&Emitter { count: (1, 2), spread: 0.4, ..preset::FLAME }, at, Vec3::Y, 1.4, None);
                        }
                        let tumble = Quat::from_rotation_y(1.1 * k) * Quat::from_rotation_z(0.2 * k) * Quat::from_rotation_x(TAU * k + 0.12 * k);
                        Transform::from_translation(part.at + to).with_rotation(ring * tumble)
                    }
                    None => rest.with_rotation(ring),
                },
                Role::Gun => rest.with_rotation(pointing),
                Role::Roof => {
                    // It follows its own gunner, or rests pointing ahead.
                    let seat = body.kind.second_gun().unwrap_or(1);
                    let gunner = vehicle.map_or(EMPTY, |v| v.seats[seat]);
                    let ring = if part.on == Mount::Turret { ring } else { Quat::IDENTITY };
                    let look = players.iter().find(|(p, _)| p.id == gunner).map(|(_, i)| (hull * ring).inverse() * Quat::from_euler(EulerRot::YXZ, hold(body, seat, i.yaw), i.pitch.clamp(-0.5, 0.9), 0.0));
                    rest.with_rotation(look.unwrap_or(Quat::from_rotation_y(body.kind.arc(seat).map_or(0.0, |a| a.0))))
                }
                Role::Barrel(way) => Transform::from_translation(part.at + Vec3::Z * way * if part.on == Mount::Roof { *roof_recoil } else { *recoil }),
                Role::Wheel { radius, steer: lock, sprung } => {
                    if !near {
                        continue;
                    }
                    if sprung {
                        // Down to whatever is under it, as far as its spring lets it.
                        let foot = place.transform_point(part.at.with_y(0.0));
                        let ground = oz_sim::player::ground_under(&map, &statics, foot.x, foot.z, foot.y + 0.35);
                        let goal = (ground - foot.y).clamp(-0.13, 0.11);
                        part.way += (goal - part.way) * (1.0 - (-dt * 16.0).exp());
                    }
                    let spin = Quat::from_rotation_x(-rolled[usize::from(part.at.x > 0.0)] / radius);
                    Transform::from_translation(part.at + Vec3::Y * (part.way - bob.y)).with_rotation(sway.inverse() * Quat::from_rotation_y(*steer * lock) * spin)
                }
                Role::Run(step) if near => Transform::from_translation(part.at + step * (rolled[usize::from(track_right(part))] / machines::LINK).rem_euclid(1.0)),
                Role::Arc(step) if near => rest.with_rotation(Quat::from_rotation_x(step * (rolled[usize::from(track_right(part))] / machines::LINK).rem_euclid(1.0))),
                Role::Run(_) | Role::Arc(_) => continue,
                Role::Steering => rest.with_rotation(part.rot * Quat::from_rotation_y(*steer * 4.5)),
                Role::Hatch { open, seats } => {
                    let wanted = f32::from(u8::from((0..hatch.len()).any(|i| seats >> i & 1 == 1 && hatch[i] > 0.0)));
                    part.way = (part.way + (wanted - part.way).signum() * dt * 2.6).clamp(0.0, 1.0).min(if wanted == 0.0 && part.way < dt * 2.6 { 0.0 } else { 1.0 });
                    let k = part.way * part.way * (3.0 - 2.0 * part.way);
                    rest.with_rotation(part.rot * Quat::from_rotation_x(open * k))
                }
                Role::Canopy { wide, open, seat } => {
                    let wanted = f32::from(u8::from(hatch[seat] > 0.0));
                    part.way += (wanted - part.way).clamp(-dt * 2.4, dt * 2.4);
                    let k = part.way * part.way * (3.0 - 2.0 * part.way);
                    // It tips over away from whoever climbs in.
                    let hinge = Vec3::X * -side[seat] * wide;
                    let turn = Quat::from_rotation_z(open * side[seat] * k);
                    Transform::from_translation(part.at + hinge - turn * hinge).with_rotation(turn)
                }
                Role::Ladder { side: on, seat } => {
                    let wanted = f32::from(u8::from(hatch[seat] > 0.0 && side[seat] == on));
                    part.way += (wanted - part.way).clamp(-dt * 3.5, dt * 5.0);
                    if let Ok(mut shown) = lamps.get_mut(part.entity) {
                        shown.set_if_neq(if part.way > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
                    }
                    // Folded up against the side, then swung down.
                    rest.with_rotation(Quat::from_rotation_z(on * 2.2 * (1.0 - part.way))).with_scale(Vec3::splat(0.4 + 0.6 * part.way))
                }
                Role::Rotor { rate, tail } => {
                    let a = (spin[usize::from(tail)] * rate).rem_euclid(TAU);
                    rest.with_rotation(if tail { Quat::from_rotation_x(a) } else { Quat::from_rotation_y(a) })
                }
                Role::Nozzle => rest.with_rotation(Quat::from_rotation_x(1.5 * *hang)),
                Role::Leg(up) => rest.with_rotation(Quat::from_rotation_x(up * *fold)),
                Role::Flap { roll, pitch } => rest.with_rotation(Quat::from_rotation_x((roll * turned_by.y * 0.5 + pitch * turned_by.x * 0.6).clamp(-0.45, 0.45))),
                Role::Flame | Role::Beacon => {
                    let lit = if part.role == Role::Beacon { body.power > 0.1 && (t * 1.4 + body.id as f32 * 0.37).fract() < 0.16 } else { body.hp > 0.0 && body.speed > 50.0 };
                    if let Ok(mut shown) = lamps.get_mut(part.entity) {
                        shown.set_if_neq(if lit { Visibility::Inherited } else { Visibility::Hidden });
                    }
                    if !lit {
                        continue;
                    }
                    let k = if part.role == Role::Flame { ((body.speed - 44.0) / 28.0).clamp(0.2, 1.0) * (0.85 + 0.15 * (t * 61.0).sin()) } else { 1.0 };
                    rest.with_scale(Vec3::new(1.0, 1.0, k))
                }
                Role::Aerial => rest.with_rotation(Quat::from_euler(EulerRot::XYZ, whip[0], 0.0, whip[1])),
                Role::HeadLamp | Role::BrakeLamp => {
                    let on = if part.role == Role::HeadLamp { driven } else { driven && *braking > 0.0 };
                    if let Ok(mut shown) = lamps.get_mut(part.entity) {
                        shown.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
                    }
                    continue;
                }
            };
            put(part.entity, to);
        }

        // The exhaust: a puff now and then ticking over, black when it is made to work.
        if driven && far < 110.0 && flies.is_none() {
            let work = (push * body.speed.signum()).clamp(0.0, 6.0) / 6.0;
            m.puff += dt * (2.0 + 5.0 * run + 14.0 * work);
            while m.puff > 1.0 {
                m.puff -= 1.0;
                let pipes: &[Vec3] = match body.kind {
                    Kind::Jeep => &[Vec3::new(0.58, 0.44, 2.05)],
                    Kind::Tank => &[Vec3::new(0.55, 1.14, 3.1), Vec3::new(-0.55, 1.14, 3.1)],
                    _ => &[Vec3::new(1.36, 2.02, 0.46)],
                };
                for pipe in pipes {
                    let back = if body.kind == Kind::Carrier { Vec3::Y } else { place.rotation * Vec3::new(0.0, 0.35, 1.0) };
                    sparks.0.burst(&Emitter { life: (0.5, 1.0), size: (0.16, 0.6), speed: (0.6, 1.6), ..smoke(0.25 + 0.7 * work) }, place.transform_point(*pipe), back, 0.5 + 0.5 * work, None);
                }
            }
        }

        if far > 160.0 {
            continue;
        }
        // Dust off the back wheels.
        let ground = place.translation.y;
        let quick = sides[0].abs().max(sides[1].abs());
        m.dust += dt * if flies.is_some() { 0.0 } else { (quick / 7.0).min(1.6) } * if far > 60.0 { 5.0 } else { 14.0 };
        while m.dust > 1.0 {
            m.dust -= 1.0;
            let side = if (t * 977.0).fract() > 0.5 { 1.0 } else { -1.0 };
            let tail = place.transform_point(Vec3::new(side * spec.half.x * 0.85, 0.1, spec.half.z * 0.8 * body.speed.signum()));
            let wet = map.height(tail.x, tail.z) < map.water;
            let on_road = statics.support(tail.x, tail.z, tail.y + 0.4) > map.height(tail.x, tail.z) + 0.05;
            let puff = Emitter { count: (1, 2), speed: (0.4, 1.6), size: (0.35, 1.5), life: (0.7, 1.5), ..preset::DUST };
            let puff = if wet { Emitter { color: ([0.75, 0.82, 0.86, 0.6], [0.7, 0.78, 0.84, 0.0]), gravity: -6.0, speed: (2.0, 5.0), ..puff } } else { puff };
            sparks.0.burst(&puff, tail.with_y(tail.y.max(ground)), Vec3::Y - body_ahead(body) * body.speed.signum() * 0.6, if on_road { 0.35 } else { 1.0 } * (0.5 + run), None);
        }
        // Hurt, it smokes; badly hurt, it burns; and a wreck does both.
        let health = body.hp / spec.hp;
        let hurt = if body.hp <= 0.0 { 1.0 } else { ((0.55 - health) / 0.55).clamp(0.0, 1.0) };
        m.smoke += dt * hurt * 13.0;
        while m.smoke > 1.0 {
            m.smoke -= 1.0;
            let deck = place.transform_point(Vec3::new(((t * 611.0).fract() - 0.5) * spec.half.x, spec.half.y * 1.7, spec.half.z * 0.45));
            sparks.0.burst(&smoke(hurt), deck, Vec3::Y, 0.7 + hurt, None);
            if hurt > 0.62 {
                sparks.0.burst(&Emitter { count: (1, 2), spread: 0.5, ..preset::FLAME }, deck, Vec3::Y, 1.0 + hurt, None);
            }
        }
    }
    if rumble > 0.0 {
        view.shake = view.shake.max(rumble * settings.camera_shake.min(1.0));
    }
}
/// Fire from guns fixed to the airframe: a minigun each side turn about, rockets leaving their
/// pods, a jet's cannon under its belly.
fn fixed_fire(sparks: &mut oz_core::particles::Particles, body: &VehicleBody, place: &Transform, shot: u8) {
    let side = if shot % 2 == 0 { 1.0 } else { -1.0 };
    let aim = place.rotation;
    let ahead = aim * Vec3::NEG_Z;
    match body.kind.spec().seats[0].gun {
        Gun::Rockets => {
            let pod = Vec3::new(side * 1.4, 0.98, -0.1);
            sparks.burst(&Emitter { cone: 0.3, speed: (2.0, 7.0), life: (0.08, 0.2), size: (0.4, 0.12), count: (7, 9), ..preset::FIREBALL }, place.transform_point(pod), ahead, 1.0, None);
            // The blast comes out of the back.
            let back = place.transform_point(pod + Vec3::Z * 1.7);
            sparks.burst(&Emitter { cone: 0.3, speed: (5.0, 12.0), life: (0.1, 0.22), size: (0.4, 0.15), count: (6, 8), ..preset::FIREBALL }, back, -ahead, 1.0, None);
            sparks.burst(&Emitter { cone: 0.5, speed: (3.0, 9.0), count: (4, 6), ..smoke(0.0) }, back, -ahead, 0.9, None);
        }
        Gun::Strafe => gunfire(sparks, place.transform_point(Vec3::new(side * 0.36, 0.76, -1.9)), aim, 0.9, 1.6, shot),
        _ => gunfire(sparks, place.transform_point(Vec3::new(side * 0.95, 0.45, -2.0)), aim, 1.3, 1.0, shot),
    }
}

/// What only aircraft do: rotors up to speed, legs up, nozzles round, and the ground blown
/// about under them.
#[allow(clippy::too_many_arguments)]
fn fly_parts(m: &mut Machine, body: &VehicleBody, place: &Transform, air: &oz_sim::war::air::Air, (map, statics): (&Map, &Statics), sparks: &mut oz_core::particles::Particles, t: f32, dt: f32, far: f32) {
    let up = body.power * body.power * (3.0 - 2.0 * body.power);
    m.spin[0] += dt * up;
    // (A dead tail rotor is what sends it round.)
    m.spin[1] += dt * if body.hp > 0.0 { up } else { 0.0 };
    // (As many seconds as it takes the angles to go round whole at every rate.)
    m.spin = m.spin.map(|s| s.rem_euclid(TAU * 100.0));
    let at = place.translation;
    let ground = oz_sim::player::ground_under(map, statics, at.x, at.z, at.y + 0.5).max(map.water);
    let height = at.y - ground;
    let slow = 1.0 - ((body.speed - oz_sim::war::air::STALL * 0.5) / oz_sim::war::air::STALL).clamp(0.0, 1.0);
    m.hang += (slow - m.hang) * (1.0 - (-dt * 3.0).exp());
    let away = f32::from(u8::from(body.aloft && (height > 7.0 || body.speed > 30.0) && body.hp > 0.0));
    m.fold += (away - m.fold).clamp(-dt * 0.8, dt * 0.8);
    if far > 170.0 || body.hp <= 0.0 && !body.aloft {
        return;
    }
    // The wash: a ring of dust (or spray) rolling outwards, thicker the lower it is.
    let reach = if air.jet { 9.0 } else { 14.0 };
    let blow = (1.0 - height / reach).clamp(0.0, 1.0) * up * if air.jet { m.hang } else { 1.0 };
    m.wash += dt * blow * if far > 70.0 { 16.0 } else { 40.0 };
    let wet = map.height(at.x, at.z) < map.water;
    while m.wash > 1.0 {
        m.wash -= 1.0;
        let a = (t * 313.7 + m.wash * 91.0).rem_euclid(TAU);
        let out = Vec3::new(a.sin(), 0.0, a.cos());
        let foot = at + out * air.span * (0.55 + 0.4 * (t * 57.3).fract());
        let foot = foot.with_y(ground.max(map.height(foot.x, foot.z)) + 0.15);
        let puff = Emitter { count: (1, 1), cone: 0.25, speed: (5.0, 10.0), size: (0.5, 2.4), life: (0.6, 1.3), ..preset::DUST };
        let puff = if wet { Emitter { color: ([0.78, 0.84, 0.88, 0.5], [0.72, 0.8, 0.86, 0.0]), gravity: -3.0, ..puff } } else { puff };
        sparks.burst(&puff, foot, out + Vec3::Y * 0.12, 0.35 + 0.65 * blow, None);
    }
    // A jet pulling hard trails vapour from its wing tips; at full power it leaves haze.
    if air.jet && body.speed > 40.0 {
        m.puff += dt * 45.0 * (body.nose.y.abs() - 0.45).max(0.0).min(0.5) * 2.0;
        while m.puff > 1.0 {
            m.puff -= 1.0;
            for s in [-4.3, 4.3] {
                sparks.burst(&Emitter { count: (1, 1), color: ([0.92, 0.94, 0.96, 0.4], [0.92, 0.94, 0.96, 0.0]), speed: (0.0, 0.3), size: (0.18, 0.5), life: (0.5, 0.9), gravity: 0.0, ..smoke(0.0) }, place.transform_point(Vec3::new(s, 1.34, 2.0)), Vec3::Y, 0.8, None);
            }
        }
    }
}

/// Which side a run of track is on.
fn track_right(part: &Moving) -> bool {
    part.at.x > 0.0
}

fn body_ahead(body: &VehicleBody) -> Vec3 {
    oz_sim::war::vehicle::ahead(body.yaw)
}

// ---------------------------------------------------------------------------------------------
// Field works.

#[derive(Component)]
struct WorkModel {
    id: u16,
    kind: WorkKind,
    at: Vec3,
    built: f32,
    dust: f32,
    hp: u8,
    shiver: f32,
}

/// What a work is made of, for what flies off it.
fn stuff(kind: WorkKind) -> Paint {
    match kind {
        WorkKind::TankTrap | WorkKind::Wire => Paint::Iron,
        WorkKind::Crate | WorkKind::FieldGun => Paint::Olive,
        WorkKind::Bunker => Paint::Concrete,
        _ => Paint::Tan,
    }
}

/// Works rise out of the ground as they are built, shiver when hit and fall to pieces.
#[allow(clippy::too_many_arguments)]
fn dress_works(
    time: Res<Time>,
    mut commands: Commands,
    art: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut garage: ResMut<Garage>,
    state: Res<MatchState>,
    mut models: Query<(Entity, &mut WorkModel, &mut Transform), Without<WorldCamera>>,
    camera: Query<&Transform, With<WorldCamera>>,
    mut sparks: ResMut<Sparks>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    let eye = camera.single().map_or(Vec3::ZERO, |c| c.translation);
    let mut random = || {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    };
    let mut have: Vec<u16> = Vec::with_capacity(state.war.works.len());
    for (entity, mut model, mut place) in &mut models {
        let foot = model.kind.def().foot;
        let Some(work) = state.war.works.iter().find(|w| w.id == model.id) else {
            commands.entity(entity).despawn();
            if eye.distance(model.at) < 140.0 {
                let paint = stuff(model.kind);
                for k in 0..18 {
                    let off = place.rotation * Vec3::new(random() * foot.x, 0.0, random() * foot.y) + Vec3::Y * (0.3 + random().abs() * 1.1);
                    let size = 0.12 + random().abs() * 0.2;
                    fragment(&mut commands, &art, Shape::Cube, if k % 4 == 0 { Paint::Wood } else { paint }, model.at + off, Vec3::new(size * 1.6, size, size), Vec3::new(random() * 3.5, 2.5 + random() * 2.0, random() * 3.5), 2.6);
                }
                sparks.0.burst(&Emitter { count: (16, 22), spread: foot.max_element(), size: (0.5, 1.9), ..preset::DUST }, model.at + Vec3::Y * 0.5, Vec3::Y, 1.6, None);
            }
            continue;
        };
        have.push(work.id);
        let goal = work.built as f32 / 255.0;
        if model.built != goal || model.shiver > 0.0 || model.hp != work.hp {
            if work.hp < model.hp {
                model.shiver = 1.0;
                if eye.distance(model.at) < 90.0 {
                    let off = place.rotation * Vec3::new(random() * foot.x, 0.0, random() * foot.y) + Vec3::Y * 0.8;
                    sparks.0.burst(&Emitter { count: (2, 4), ..preset::DUST }, model.at + off, Vec3::Y, 0.7, None);
                }
            }
            model.hp = work.hp;
            model.shiver = (model.shiver - dt * 5.0).max(0.0);
            model.built += (goal - model.built).clamp(-dt * 2.0, dt * 1.2);
            let up = 1.0 - (1.0 - model.built).powi(2);
            place.scale.y = 0.1 + 0.9 * up;
            place.translation = model.at + Vec3::new((time.elapsed_secs() * 71.0).sin(), 0.0, (time.elapsed_secs() * 63.0).cos()) * 0.02 * model.shiver;
            if model.built < 1.0 {
                model.dust += dt * 16.0;
                while model.dust > 1.0 {
                    model.dust -= 1.0;
                    let off = place.rotation * Vec3::new(random() * foot.x, 0.1, random() * foot.y);
                    sparks.0.burst(&Emitter { count: (1, 1), ..preset::DUST }, model.at + off, Vec3::Y, 0.8, None);
                }
            }
        }
    }
    for work in state.war.works.iter().filter(|w| !have.contains(&w.id)) {
        let baked = garage.work(&art, &mut meshes, work.kind, work.team);
        let built = work.built as f32 / 255.0;
        let e = commands
            .spawn((
                MatchEntity,
                WorkModel { id: work.id, kind: work.kind, at: work.at, built: if work.ready() { 0.999 } else { built }, dust: 0.0, hp: work.hp, shiver: 0.0 },
                Transform::from_translation(work.at).with_rotation(Quat::from_rotation_y(work.yaw())).with_scale(Vec3::new(1.0, 0.1 + 0.9 * built, 1.0)),
            ))
            .id();
        art.spawn(&mut commands, e, &baked);
    }
}

// ---------------------------------------------------------------------------------------------
// Putting works up.

/// The see-through model of what is about to be built.
#[derive(Component)]
struct Blueprint(WorkKind);

/// Its two colours: it can go there, it cannot.
#[derive(Default)]
struct BluePaint([Option<Handle<StandardMaterial>>; 2]);

/// Follows the crosshair with the work picked in the menu, and orders it on a click.
#[allow(clippy::too_many_arguments)]
fn raise_works(
    controls: Res<Controls>,
    screen: Res<Screen>,
    (map, statics, state): (Res<Map>, Res<Statics>, Res<MatchState>),
    mut placing: ResMut<Placement>,
    me: Query<(&Player, &Transform, &PlayerInput, &Health), With<LocalPlayer>>,
    others: Query<(&Transform, &Health), With<Player>>,
    mut orders: MessageWriter<CommandEvent>,
    mut sounds: MessageWriter<PlaySfx>,
) {
    let Some(kind) = placing.work else { return };
    let Ok((me, feet, input, health)) = me.single() else { return };
    if *screen != Screen::None {
        return;
    }
    if controls.aim_pressed || controls.pause || controls.field || !health.alive() || state.war.seat(me.id).is_some() || state.over() {
        placing.work = None;
        placing.just_closed = true;
        return;
    }
    if controls.reload_pressed || controls.weapon_step != 0 {
        placing.spin += if controls.weapon_step < 0 { -PI / 8.0 } else { PI / 8.0 };
    }
    let feet = feet.translation;
    let foot = kind.def().foot;
    let look = input.aim_dir();
    let eye = feet + Vec3::Y * input.eye();
    let hit = map.raycast(eye, look, 12.0);
    let hit = statics.raycast(eye, look, hit).map_or(hit, |(d, _)| d);
    let (sin, cos) = placing.spin.sin_cos();
    let deep = foot.y * cos.abs() + foot.x * sin.abs();
    // As near as leaves room to stand, as far as the host allows.
    let away = ((look * hit).xz().length() + foot.y).clamp(deep + 0.9, (foot.y + 3.9).max(deep + 0.9));
    let ahead = oz_sim::war::vehicle::ahead(input.yaw);
    let at = feet.xz() + ahead.xz() * away;
    let yaw = input.yaw + placing.spin;
    // 256 directions, as they are sent.
    let turn = (yaw.rem_euclid(TAU) / TAU * 256.0).round() as i32 as u8;
    let yaw = turn as f32 / 256.0 * TAU;
    let site = oz_sim::war::site(kind, &map, &statics, &state.war, me.team.min(1), at, feet.y, yaw);
    let site = match site {
        Ok(spot) => {
            let ghost = oz_sim::war::Work { id: 0, kind, team: me.team, owner: me.id, at: spot, turn, hp: 255, built: 0 };
            if kind != WorkKind::Wire && others.iter().any(|(t, h)| h.alive() && ghost.covers(t.translation, 0.3)) {
                Err("SOMEBODY IS STANDING THERE")
            } else if state.war.funds(me.id) < kind.def().cost {
                Err("NOT ENOUGH SUPPLIES")
            } else {
                Ok(spot)
            }
        }
        Err(why) => Err(why),
    };
    placing.spot = Some((site.unwrap_or_else(|_| Vec3::new(at.x, oz_sim::player::ground_under(&map, &statics, at.x, at.y, feet.y + 0.8), at.y)), yaw));
    placing.why = site.err();
    if controls.fire_pressed {
        match site {
            Ok(at) => {
                orders.write(CommandEvent { player: me.id, command: PlayerCommand::War(WarOrder::Build { kind, at, turn }) });
            }
            Err(_) => {
                sounds.write(PlaySfx::ui(Sfx::UiDeny));
            }
        }
    }
}

fn ghost_look(
    mut commands: Commands,
    art: Res<Art>,
    screen: Res<Screen>,
    placing: Res<Placement>,
    (mut meshes, mut materials, mut garage): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Garage>),
    mut paint: Local<BluePaint>,
    me: Query<&Player, With<LocalPlayer>>,
    mut prints: Query<(Entity, &Blueprint, &mut Transform, &Children)>,
    mut skins: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let wanted = placing.work.zip(placing.spot).filter(|_| *screen == Screen::None);
    let Some((kind, (at, yaw))) = wanted else {
        for (e, ..) in &prints {
            commands.entity(e).despawn();
        }
        return;
    };
    let bad = usize::from(placing.why.is_some());
    let skin = paint.0[bad]
        .get_or_insert_with(|| {
            let color = if bad == 1 { Color::srgba(1.0, 0.25, 0.2, 0.42) } else { Color::srgba(0.35, 1.0, 0.75, 0.42) };
            materials.add(StandardMaterial { base_color: color, alpha_mode: AlphaMode::Blend, unlit: true, ..default() })
        })
        .clone();
    let pose = Transform::from_translation(at + Vec3::Y * 0.02).with_rotation(Quat::from_rotation_y(yaw));
    let mut found = false;
    for (e, print, mut place, children) in &mut prints {
        if print.0 != kind {
            commands.entity(e).despawn();
            continue;
        }
        found = true;
        *place = pose;
        for child in children.iter() {
            if let Ok(mut have) = skins.get_mut(child)
                && have.0 != skin
            {
                have.0 = skin.clone();
            }
        }
    }
    if !found {
        let team = me.single().map_or(0, |p| p.team.min(1));
        let baked = garage.work(&art, &mut meshes, kind, team);
        commands.spawn((MatchEntity, Blueprint(kind), pose, Visibility::Inherited)).with_children(|parent| {
            for mesh in [&baked.lit, &baked.unlit].into_iter().flatten() {
                parent.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(skin.clone()), NotShadowCaster));
            }
        });
    }
}

/// The key or button for the field menu, as it is called on the device in hand.
pub(crate) fn field_key(controls: &Controls, settings: &Settings) -> String {
    if controls.gamepad { controls.pad(GamepadButton::DPadUp) } else { settings.bindings.label(Action::Field) }
}
